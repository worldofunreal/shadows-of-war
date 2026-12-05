use super::core::Building;
use crate::game::BuildingKind;
use crate::game_config::GameConfig;

/// Gold price for a new structure. Building stays cheap and flat however many the player
/// owns; upgrades carry the cost. `_built` is kept for callers that still pass the count.
#[inline]
pub fn structure_build_cost_gold(kind: BuildingKind, _built: u32, cfg: &GameConfig) -> f64 {
    match kind {
        BuildingKind::City => cfg.cost_city,
        BuildingKind::Tower => cfg.cost_tower,
        BuildingKind::TradingPost => cfg.cost_trading_post,
        BuildingKind::Port => cfg.cost_port,
        BuildingKind::MilitaryCamp => cfg.cost_military_camp,
        BuildingKind::Farm => cfg.cost_farm,
        BuildingKind::Factory => cfg.cost_factory,
        BuildingKind::SAM => cfg.cost_sam,
        BuildingKind::MissileSilo => 375.0,
    }
}

/// Tier upgrade price for one structure. Cities double through Lv4, then grow by 2.5x
/// per tier; ownership discounts are applied in [`structure_upgrade_cost_gold_owned`].
#[inline]
pub fn structure_upgrade_cost_gold(kind: BuildingKind, target_level: u8) -> f64 {
    if !(2..=kind.max_level()).contains(&target_level) {
        return f64::INFINITY;
    }
    let first_upgrade_cost = match kind {
        BuildingKind::City
        | BuildingKind::MilitaryCamp
        | BuildingKind::TradingPost
        | BuildingKind::Factory => 165.0,
        BuildingKind::Farm => 150.0,
        BuildingKind::Port => 180.0,
        BuildingKind::Tower => 120.0,
        BuildingKind::SAM => 1_050.0,
        BuildingKind::MissileSilo => 1_125.0,
    };
    if kind == BuildingKind::City && target_level >= 5 {
        first_upgrade_cost * 4.0 * 2.5_f64.powi(i32::from(target_level - 4))
    } else {
        first_upgrade_cost * 2.0_f64.powi(i32::from(target_level - 2))
    }
}

/// How many of a player's Cities stand at each level or higher (`[level]`), captured ones
/// included. Only City upgrades read it.
pub type CityLevelCounts = [u32; 9];

pub fn count_city_levels(levels: impl Iterator<Item = u8>) -> CityLevelCounts {
    let mut counts = [0; 9];
    for level in levels {
        for count in &mut counts[..=usize::from(level.min(8))] {
            *count += 1;
        }
    }
    counts
}

/// The first City a player takes to a level pays this share of the tier price ("new tech").
const CITY_FIRST_UPGRADE_SHARE: f64 = 1.75;
/// Each City already at that level takes this share of the previous price…
const CITY_PEER_UPGRADE_STEP: f64 = 0.85;
/// …down to this share of the tier price.
const CITY_UPGRADE_FLOOR_SHARE: f64 = 0.9;

/// Upgrade price to `target_level`. Cities price like technology: expensive for the first
/// City to reach a level, then cheaper for each City already there, down to a floor. Every
/// other kind pays its tier price.
#[inline]
pub fn structure_upgrade_cost_gold_owned(
    kind: BuildingKind,
    target_level: u8,
    cities: &CityLevelCounts,
) -> f64 {
    let base = structure_upgrade_cost_gold(kind, target_level);
    if kind != BuildingKind::City || !base.is_finite() {
        return base;
    }
    let peers = cities.get(usize::from(target_level)).copied().unwrap_or(0);
    // Plain multiplication (not `powi`) so every platform and the replay agree bit for bit.
    let mut share = CITY_FIRST_UPGRADE_SHARE;
    for _ in 0..peers.min(8) {
        share *= CITY_PEER_UPGRADE_STEP;
    }
    (base * share.max(CITY_UPGRADE_FLOOR_SHARE)).round()
}

#[inline]
pub(crate) fn paid_structure_upgrade_cost(
    kind: BuildingKind,
    target_level: u8,
    cities: &CityLevelCounts,
    discount_pct: u32,
) -> (f64, bool) {
    let cost = structure_upgrade_cost_gold_owned(kind, target_level, cities);
    if discount_pct > 0 && cost.is_finite() && cost > 0.0 {
        (cost * f64::from(100 - discount_pct) / 100.0, true)
    } else {
        (cost, false)
    }
}

#[inline]
pub fn structure_build_duration_ticks(kind: BuildingKind) -> u32 {
    kind.construction_duration_ticks().max(1)
}

/// Total build time of a foundation placed straight at `target_level`: the foundation plus
/// every bundled upgrade step, halved per step in the tutorial. Matches the ticks a
/// multi-level foundation counts down from, so progress bars can use it as the denominator.
pub fn structure_foundation_duration_ticks(
    kind: BuildingKind,
    target_level: u8,
    tutorial: bool,
) -> u32 {
    let base = structure_build_duration_ticks(kind);
    let mut ticks = if tutorial { (base / 2).max(1) } else { base };
    if target_level > 1
        && let Some((_, upgrade_ticks, _)) = structure_multi_upgrade_cost_and_ticks(
            kind,
            1,
            target_level,
            false,
            0,
            tutorial,
            &[0; 9],
        )
    {
        ticks = ticks.saturating_add(upgrade_ticks);
    }
    ticks
}

pub fn structure_foundation_quote(
    kind: BuildingKind,
    level: u8,
    built: u32,
    cfg: &GameConfig,
    cities: &CityLevelCounts,
) -> Option<(f64, u32)> {
    if !(1..=kind.max_level()).contains(&level) {
        return None;
    }
    let mut cost = structure_build_cost_gold(kind, built, cfg);
    let base_ticks = structure_build_duration_ticks(kind);
    let mut ticks = if cfg.tutorial {
        (base_ticks / 2).max(1)
    } else {
        base_ticks
    };
    if level > 1 {
        let (upgrade_cost, upgrade_ticks, _) =
            structure_multi_upgrade_cost_and_ticks(kind, 1, level, false, 0, cfg.tutorial, cities)?;
        cost += upgrade_cost;
        ticks = ticks.saturating_add(upgrade_ticks);
    }
    cost.is_finite().then_some((cost, ticks))
}

/// Prices a new structure at the highest level `gold` can pay, up to its rule-determined
/// starting level (`foundation_level` capped by `level_cap`). Every quote carries the full
/// cumulative cost of the level it names. When nothing is affordable it falls back to the
/// level 1 quote so the dock still shows a price and the build intent rejects for gold.
pub fn structure_foundation_quote_for_budget(
    kind: BuildingKind,
    city_level: u8,
    level_cap: u8,
    built: u32,
    cfg: &GameConfig,
    cities: &CityLevelCounts,
    gold: f64,
) -> Option<(u8, f64, u32)> {
    let foundation_level = kind.foundation_level(city_level);
    let target_level = if kind == BuildingKind::City {
        if foundation_level > level_cap {
            return None;
        }
        foundation_level
    } else {
        let clamped = foundation_level.min(level_cap);
        if clamped == 0 {
            return None;
        }
        clamped
    };
    let mut level_one = None;
    for level in (1..=target_level).rev() {
        let Some((cost, ticks)) = structure_foundation_quote(kind, level, built, cfg, cities)
        else {
            continue;
        };
        if level == 1 {
            level_one = Some((level, cost, ticks));
        }
        if cost.is_finite() && gold + 1e-6 >= cost {
            return Some((level, cost, ticks));
        }
    }
    level_one
}

#[inline]
pub fn structure_upgrade_duration_ticks(kind: BuildingKind, target_level: u8) -> u32 {
    crate::building::core::upgrade_duration_ticks(kind, target_level)
}

/// Cumulative cost and duration for upgrading one structure from `from_level` through
/// `target_level` (inclusive), priced for a player whose Cities stand at `cities`.
pub fn structure_multi_upgrade_cost_and_ticks(
    kind: BuildingKind,
    from_level: u8,
    target_level: u8,
    free_lv2_tutorial: bool,
    discount_pct: u32,
    tutorial_half_time: bool,
    cities: &CityLevelCounts,
) -> Option<(f64, u32, bool)> {
    if target_level <= from_level || target_level > kind.max_level() {
        return None;
    }
    let discount_pct = discount_pct.min(100);
    let mut total_cost = 0.0;
    let mut total_ticks = 0u32;
    let mut any_discounted = false;
    for lvl in from_level.saturating_add(1)..=target_level {
        let base_ticks = structure_upgrade_duration_ticks(kind, lvl);
        let step_ticks = if tutorial_half_time {
            (base_ticks / 2).max(1)
        } else {
            base_ticks
        };
        total_ticks = total_ticks.saturating_add(step_ticks);

        if free_lv2_tutorial && kind == BuildingKind::City && lvl == 2 {
            continue;
        }
        let (step_cost, discounted) = paid_structure_upgrade_cost(kind, lvl, cities, discount_pct);
        if !step_cost.is_finite() {
            return None;
        }
        any_discounted |= discounted;
        total_cost += step_cost;
    }
    Some((total_cost, total_ticks, any_discounted))
}

/// Highest target level in `(from_level + 1)..=max_allowed_level` affordable with `gold`,
/// returning `(target_level, cumulative_cost, total_ticks)`.
#[allow(clippy::too_many_arguments)]
pub fn structure_max_affordable_upgrade(
    kind: BuildingKind,
    from_level: u8,
    max_allowed_level: u8,
    free_lv2_tutorial: bool,
    discount_pct: u32,
    tutorial_half_time: bool,
    cities: &CityLevelCounts,
    gold: f64,
) -> Option<(u8, f64, u32)> {
    let cap = max_allowed_level.min(kind.max_level());
    if cap <= from_level || !gold.is_finite() {
        return None;
    }
    let mut best: Option<(u8, f64, u32)> = None;
    for target in from_level.saturating_add(1)..=cap {
        let Some((cost, ticks, _)) = structure_multi_upgrade_cost_and_ticks(
            kind,
            from_level,
            target,
            free_lv2_tutorial,
            discount_pct,
            tutorial_half_time,
            cities,
        ) else {
            break;
        };
        if cost.is_finite() && gold + 1e-6 >= cost {
            best = Some((target, cost, ticks));
        } else {
            break;
        }
    }
    best
}

pub fn player_fleet_capacity(buildings: &[Building], player_id: u16) -> u32 {
    let slots = buildings
        .iter()
        .filter(|building| building.owner_id == player_id && building.kind == BuildingKind::Port)
        .map(|building| port_fleet_slots(building.active_level()))
        .sum();
    player_fleet_capacity_from_port_slots(slots)
}

#[inline]
pub fn player_fleet_capacity_from_port_slots(port_slots: u32) -> u32 {
    3 + port_slots
}

pub fn port_fleet_slots(active_level: u8) -> u32 {
    [0, 1, 3, 6, 11, 20, 40, 80, 120][usize::from(active_level.min(8))]
}

pub fn port_dock_capacity(active_level: u8) -> u32 {
    [0, 1, 2, 3, 4, 6, 10, 16, 24][usize::from(active_level.min(8))]
}

pub fn port_repair_per_second(active_level: u8) -> f64 {
    [
        0.0, 50.0, 100.0, 150.0, 200.0, 400.0, 800.0, 1_600.0, 3_200.0,
    ][usize::from(active_level.min(8))]
}

#[inline]
pub fn player_trade_ship_capacity(buildings: &[Building], player_id: u16) -> u32 {
    player_port_levels(buildings, player_id)
}

pub fn player_port_levels(buildings: &[Building], player_id: u16) -> u32 {
    buildings
        .iter()
        .filter(|b| b.owner_id == player_id && b.kind == BuildingKind::Port)
        .map(|b| u32::from(b.active_level()))
        .sum()
}

#[inline]
pub fn player_boat_speed_bonus(buildings: &[Building], player_id: u16) -> f64 {
    boat_speed_bonus_from_port_levels(player_port_levels(buildings, player_id))
}

#[inline]
pub fn boat_speed_bonus_from_port_levels(port_levels: u32) -> f64 {
    (port_levels as f64 * 0.01).min(0.30)
}

/// Canonical gold cost for a queued strategic product. `era` is the buyer's card bonus.
#[inline]
pub fn city_arsenal_cost_gold(
    kind: crate::game::CityArsenalKind,
    owned_warships: u32,
    leader: crate::player::Leader,
    era: &crate::era::EraBonus,
    cfg: &crate::game_config::GameConfig,
) -> f64 {
    match kind {
        crate::game::CityArsenalKind::Warship => {
            crate::game::UnitType::Warship
                .gold_cost_with_owned_count_for_leader(owned_warships, leader)
                * era.warship_cost
        }
        crate::game::CityArsenalKind::Nuke | crate::game::CityArsenalKind::AntiNuke => {
            cfg.nuke_cost
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(id: u64, level: u8, under_construction: bool) -> Building {
        Building {
            id,
            owner_id: 7,
            tile_idx: id as u32,
            kind: BuildingKind::Port,
            level,
            under_construction,
            ticks_until_complete: 0,
            base_level: 1,
        }
    }

    #[test]
    fn foundation_duration_includes_bundled_upgrades_so_progress_bars_fill() {
        let cfg = crate::game_config::GameConfig::default();
        let mut tutorial_cfg = cfg.clone();
        tutorial_cfg.tutorial = true;
        for kind in [
            BuildingKind::City,
            BuildingKind::Factory,
            BuildingKind::Port,
        ] {
            for target in [1u8, 2, 4, 8] {
                let (_, quote_ticks) =
                    structure_foundation_quote(kind, target, 0, &cfg, &[0; 9]).unwrap();
                assert_eq!(
                    structure_foundation_duration_ticks(kind, target, false),
                    quote_ticks,
                    "{kind:?} lv{target} bar denominator must match the sim countdown"
                );
                let (_, tutorial_ticks) =
                    structure_foundation_quote(kind, target, 0, &tutorial_cfg, &[0; 9]).unwrap();
                assert_eq!(
                    structure_foundation_duration_ticks(kind, target, true),
                    tutorial_ticks
                );
            }
        }
        // A multi-level foundation counts down more than the bare foundation time; using the
        // bare time as the denominator pinned the progress bar at zero.
        assert!(
            structure_foundation_duration_ticks(BuildingKind::City, 4, false)
                > BuildingKind::City.construction_duration_ticks()
        );
    }

    #[test]
    fn level_one_ports_add_one_slot_each_to_the_base_capacity() {
        assert_eq!(player_fleet_capacity(&[], 7), 3);
        assert_eq!(player_trade_ship_capacity(&[], 7), 0);

        let ports: Vec<_> = (0..400).map(|id| port(id, 1, false)).collect();
        assert_eq!(player_fleet_capacity(&ports, 7), 403);
        assert_eq!(player_trade_ship_capacity(&ports, 7), 400);
        assert_eq!(player_boat_speed_bonus(&ports, 7), 0.30);

        let unfinished = [port(1, 1, true)];
        assert_eq!(player_fleet_capacity(&unfinished, 7), 3);
        assert_eq!(player_boat_speed_bonus(&unfinished, 7), 0.0);

        let upgrading = [port(2, 4, true)];
        assert_eq!(player_fleet_capacity(&upgrading, 7), 9);
        assert_eq!(player_boat_speed_bonus(&upgrading, 7), 0.03);
    }

    #[test]
    fn boat_capacity_tracks_port_completion_upgrade_and_removal() {
        let mut ports = [port(1, 1, true)];
        assert_eq!(player_fleet_capacity(&ports, 7), 3);

        ports[0].under_construction = false;
        assert_eq!(player_fleet_capacity(&ports, 7), 4);

        ports[0].level = 2;
        ports[0].under_construction = true;
        assert_eq!(player_fleet_capacity(&ports, 7), 4);
        ports[0].under_construction = false;
        assert_eq!(player_fleet_capacity(&ports, 7), 6);

        assert_eq!(player_fleet_capacity(&[], 7), 3);
    }

    #[test]
    fn building_lines_have_eight_levels_and_nuclear_structures_have_four() {
        for kind in [
            BuildingKind::City,
            BuildingKind::Tower,
            BuildingKind::Port,
            BuildingKind::MilitaryCamp,
            BuildingKind::TradingPost,
        ] {
            assert_eq!(kind.max_level(), 8);
        }
        for kind in [BuildingKind::SAM, BuildingKind::MissileSilo] {
            assert_eq!(kind.max_level(), 4);
        }
    }

    #[test]
    fn initial_building_prices_match_the_balance_table() {
        let cfg = crate::game_config::GameConfig::default();
        for (kind, expected) in [
            (BuildingKind::City, 80.0),
            (BuildingKind::Tower, 50.0),
            (BuildingKind::TradingPost, 75.0),
            (BuildingKind::Port, 90.0),
            (BuildingKind::MilitaryCamp, 85.0),
            (BuildingKind::SAM, 350.0),
            (BuildingKind::MissileSilo, 375.0),
        ] {
            assert_eq!(structure_build_cost_gold(kind, 0, &cfg), expected);
        }
    }

    #[test]
    fn every_upgrade_level_is_priced_by_its_tier_alone() {
        for (kind, expected) in [
            (
                BuildingKind::City,
                vec![165.0, 330.0, 660.0, 1_650.0, 4_125.0, 10_312.5, 25_781.25],
            ),
            (
                BuildingKind::MilitaryCamp,
                vec![165.0, 330.0, 660.0, 1_320.0, 2_640.0, 5_280.0, 10_560.0],
            ),
            (
                BuildingKind::TradingPost,
                vec![165.0, 330.0, 660.0, 1_320.0, 2_640.0, 5_280.0, 10_560.0],
            ),
            (
                BuildingKind::Port,
                vec![180.0, 360.0, 720.0, 1_440.0, 2_880.0, 5_760.0, 11_520.0],
            ),
            (
                BuildingKind::Tower,
                vec![120.0, 240.0, 480.0, 960.0, 1_920.0, 3_840.0, 7_680.0],
            ),
            (BuildingKind::SAM, vec![1_050.0, 2_100.0, 4_200.0]),
            (BuildingKind::MissileSilo, vec![1_125.0, 2_250.0, 4_500.0]),
        ] {
            for target_level in 2..=kind.max_level() {
                assert_eq!(
                    structure_upgrade_cost_gold(kind, target_level),
                    expected[usize::from(target_level - 2)]
                );
            }
        }
    }

    #[test]
    fn only_city_upgrades_price_like_technology() {
        let mut cities = [0; 9];
        assert_eq!(
            structure_upgrade_cost_gold_owned(BuildingKind::City, 2, &cities),
            289.0
        );
        cities[2] = 1;
        assert_eq!(
            structure_upgrade_cost_gold_owned(BuildingKind::City, 2, &cities),
            245.0
        );
        cities[2] = 9;
        assert_eq!(
            structure_upgrade_cost_gold_owned(BuildingKind::City, 2, &cities),
            149.0
        );
        for kind in [
            BuildingKind::MilitaryCamp,
            BuildingKind::TradingPost,
            BuildingKind::Port,
            BuildingKind::Tower,
        ] {
            assert_eq!(
                structure_upgrade_cost_gold_owned(kind, 2, &cities),
                structure_upgrade_cost_gold(kind, 2)
            );
        }
    }
}
