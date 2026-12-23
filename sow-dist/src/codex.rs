//! Player-facing numbers for the game wiki, computed by the engine from the rules the site's
//! servers run. The website generator and the in-game shell both read this one table.
//!
//! It lives here, not in `sow-core`, because core sources feed `SOW_SIMULATION_RULES_ID`.

use serde_json::{Value, json};
use sow_core::{
    building::{self, CityLevelCounts},
    execution::{self, nukes, sam},
    game::{self, BuildingKind, CityArsenalKind, NukeKind, UnitType},
    game_config::{self, GameConfig},
    warp_fleet,
};
use std::collections::BTreeMap;

pub(crate) fn game_codex(config: &GameConfig) -> Value {
    json!({
        "landTrade": config.railways_enabled,
        "buildingPrices": per_level(|kind, level| json!(price(kind, level, config))),
        "buildingAlternatives": per_level(|kind, level| json!(alternatives(kind, level, config))),
        "buildingEffects": per_level(|kind, level| effects(kind, level, config)),
        "buildingDurations": per_level(|kind, level| json!(duration_seconds(kind, level, config))),
        "buildingMeta": kinds().map(|kind| (kind.as_str(), json!({
            "cartBonusPct": (building::cart_stop_multiplier(kind) * 100.0).round(),
            "isDistrict": kind != BuildingKind::City,
            "coastalOnly": kind == BuildingKind::Port,
            "maxLevel": kind.max_level(),
        }))).collect::<BTreeMap<_, _>>(),
        "cityFoundations": {
            "baseRadius": building::city_construction_radius(1, config),
            "maxRadius": building::city_construction_radius(BuildingKind::City.max_level(), config),
            "radiusStep": config.city_radius_per_level,
            "citySpacing": building::CITY_MIN_SPACING,
            "districtCaps": (1..=BuildingKind::City.max_level())
                .map(building::city_district_kind_limit)
                .collect::<Vec<_>>(),
        },
        "bombs": bombs(config),
        "sam": sam_numbers(config),
        "ships": ships(config),
        "conquest": conquest(config),
    })
}

const COMBAT_TILES: &str = include_str!("../../sow-core/src/execution/combat_tiles.rs");
const COMBAT_FLEETS: &str = include_str!("../../sow-core/src/execution/combat_fleets.rs");
const NUKES: &str = include_str!("../../sow-core/src/execution/nukes.rs");
const SAM: &str = include_str!("../../sow-core/src/execution/sam.rs");

/// A number the engine keeps private, read from its source right after `marker`. Making it
/// `pub` instead would change `SOW_SIMULATION_RULES_ID`. When the marker is gone the number is
/// `None`, and the wiki leaves out the sentences and rows that need it.
fn private_number(source: &str, marker: &str) -> Option<f64> {
    let number = source.split_once(marker).and_then(|(_, rest)| {
        let end = rest.find(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | '_'))?;
        rest[..end].replace('_', "").parse().ok()
    });
    if number.is_none() {
        eprintln!("wiki: no number after `{marker}`");
    }
    number
}

fn seconds(ticks: f64, config: &GameConfig) -> f64 {
    ticks * f64::from(config.tick_rate_ms) / 1000.0
}

fn per_second(per_tick: f64, config: &GameConfig) -> f64 {
    per_tick * 1000.0 / f64::from(config.tick_rate_ms)
}

/// Tiles a blast of `inner` radius clears, and the most troops its outer ring can take.
fn blast(inner: u32, outer: u32) -> (u32, f64) {
    let (inner_sq, outer_sq) = (i64::from(inner).pow(2), i64::from(outer).pow(2));
    let reach = i64::from(outer);
    let mut cleared = 0;
    let mut troops = 0.0;
    for distance_sq in (-reach..=reach).flat_map(|x| (-reach..=reach).map(move |y| x * x + y * y)) {
        if distance_sq <= inner_sq {
            cleared += 1;
        } else if distance_sq <= outer_sq {
            troops += (1.0 - distance_sq as f64 / outer_sq as f64) * 5.0;
        }
    }
    (cleared, troops.round())
}

fn bombs(config: &GameConfig) -> Value {
    let warheads = private_number(NUKES, "const MAX_MIRV_WARHEADS: usize = ");
    let price = |kind: NukeKind, launches: u32| {
        kind.gold_cost(launches) * config.nuke_cost / NukeKind::DEFAULT_ATOM_BOMB_COST
    };
    // The MIRV itself never explodes: its warheads are projectile level 4.
    let bomb = |kind: NukeKind, projectile: u8| {
        let (inner, outer) = (
            game::nuke_inner_radius(projectile),
            game::nuke_outer_radius(projectile),
        );
        let (cleared, troops) = blast(inner, outer);
        json!({
            "campLevel": kind.required_military_camp_level(),
            "price": price(kind, 0),
            "maxPrice": price(kind, 0) * NukeKind::MAX_PRICE_MULTIPLIER,
            "prices": (0..=8).map(|launches| price(kind, launches)).collect::<Vec<_>>(),
            "inner": inner,
            "outer": outer,
            "cleared": cleared,
            "troops": troops,
        })
    };
    json!({
        "atom": bomb(NukeKind::AtomBomb, 1),
        "hydrogen": bomb(NukeKind::HydrogenBomb, 2),
        "mirv": bomb(NukeKind::MIRV, 4),
        "warheads": warheads,
        "spread": game::MIRV_SPREAD_RADIUS,
        "warheadGap": private_number(NUKES, "const MIN_SPREAD: u32 = "),
        "reload": seconds(f64::from(nukes::SILO_COOLDOWN_TICKS), config),
        "speed": per_second(
            f64::from(sow_core::era::EraBonus::default().nuke_steps_per_tick()),
            config,
        ),
        "priceStep": (price(NukeKind::AtomBomb, 1) / price(NukeKind::AtomBomb, 0) - 1.0) * 100.0,
        "maxPriceMultiplier": NukeKind::MAX_PRICE_MULTIPLIER,
        "charges": (BuildingKind::STRATEGIC_LEVEL..=BuildingKind::MilitaryCamp.max_level())
            .map(|level| json!({ "level": level, "charges": BuildingKind::strategic_tier(level) }))
            .collect::<Vec<_>>(),
    })
}

fn sam_numbers(config: &GameConfig) -> Value {
    json!({
        "level": BuildingKind::STRATEGIC_LEVEL,
        "reload": seconds(f64::from(sam::sam_cooldown_ticks(1, config)), config),
        "speed": private_number(SAM, "const SAM_STEPS_PER_TICK: u8 = ")
            .map(|steps| per_second(steps, config)),
        "tiers": (BuildingKind::STRATEGIC_LEVEL..=BuildingKind::Tower.max_level())
            .map(|level| json!({
                "level": level,
                "range": sam::tower_sam_range(level, 1.0),
                "charges": sam::sam_salvo_size(BuildingKind::strategic_tier(level)),
            }))
            .collect::<Vec<_>>(),
    })
}

fn ships(config: &GameConfig) -> Value {
    let warship = warp_fleet::WarshipState::new(0);
    let mut veteran = warship.clone();
    veteran.record_progress(u16::MAX);
    let full_speed = private_number(COMBAT_FLEETS, "const WARSHIP_BASE_STEPS_PER_TICK: f64 = ");
    let fleet_sizes = [0, 1, 2, 3, 5, 10, 15, 20, 25];
    let port_levels = 1..=BuildingKind::Port.max_level();
    json!({
        "baseSlots": building::player_fleet_capacity_from_port_slots(0),
        "reserveMin": warp_fleet::transport_slot_reserve(0),
        "reserveMax": warp_fleet::transport_slot_reserve(u32::MAX),
        "maxSpeedBonus": building::boat_speed_bonus_from_port_levels(u32::MAX) * 100.0,
        "speedPerPortLevel": building::boat_speed_bonus_from_port_levels(1) * 100.0,
        "transport": {
            "speed": warp_fleet::TRANSPORT_BASE_SPEED_TILES_PER_SECOND,
            "retreatLoss": warp_fleet::FLEET_RETREAT_SHORE_MALUS * 100.0,
            "bounty": UnitType::TransportShip.naval_bounty_gold(),
        },
        "warship": {
            "price": UnitType::Warship.gold_cost(),
            "priceStep": (UnitType::Warship.gold_cost_with_owned_count(1)
                / UnitType::Warship.gold_cost()
                - 1.0)
                * 100.0,
            "prices": fleet_sizes.map(|owned| json!({
                "owned": owned,
                "price": UnitType::Warship.gold_cost_with_owned_count(owned).round(),
            })),
            "queue": building::MAX_WARSHIP_QUEUE,
            "build": seconds(f64::from(CityArsenalKind::Warship.duration_ticks()), config),
            "health": warship.max_health(),
            "damage": private_number(COMBAT_FLEETS, "let damage = "),
            "reload": private_number(COMBAT_FLEETS, "const WARSHIP_RELOAD_TICKS: u32 = ")
                .map(|ticks| seconds(ticks, config)),
            "ranks": veteran.veterancy,
            "rankBonus": (veteran.max_health() / warship.max_health() - 1.0) * 100.0
                / f64::from(veteran.veterancy.max(1)),
            "sight": warp_fleet::WARSHIP_TARGET_RANGE,
            "patrol": private_number(COMBAT_FLEETS, "const WARSHIP_PATROL_RANGE: u32 = "),
            "retreatHealth": private_number(
                COMBAT_FLEETS,
                "const WARSHIP_RETREAT_HEALTH_PERCENT: f64 = ",
            ),
            "bounty": UnitType::Warship.naval_bounty_gold(),
            "levels": (0..8).map(|index| json!({
                "level": index + 1,
                "range": warp_fleet::WARSHIP_ATTACK_RANGE_BY_PORT_LEVEL[index],
                "speed": full_speed.map(|steps| {
                    per_second(steps, config) * warp_fleet::WARSHIP_SPEED_SHARE_BY_PORT_LEVEL[index]
                }),
            })).collect::<Vec<_>>(),
        },
        "trade": {
            "gold": config.trade_ship_gold_income * config.global_speed_multiplier * 60.0,
            "bounty": UnitType::TradeShip.naval_bounty_gold(),
            "speed": private_number(COMBAT_FLEETS, "crate::game::UnitType::TradeShip => ")
                .map(|steps| per_second(steps, config)),
        },
        "ports": port_levels.map(|level| json!({
            "level": level,
            "slots": building::port_fleet_slots(level),
            "trade": level,
            "repair": port_repair(level, config),
        })).collect::<Vec<_>>(),
    })
}

/// Hull a Port gives back per real second, shared by the ships docked in it.
fn port_repair(level: u8, config: &GameConfig) -> f64 {
    building::port_repair_per_second(level) * config.global_speed_multiplier
}

fn conquest(config: &GameConfig) -> Value {
    let number = |marker: &str| private_number(COMBAT_TILES, marker);
    let (plains, hills, mountains) = (
        number("TerrainType::Land => "),
        number("TerrainType::Highland => "),
        number("TerrainType::Mountain => "),
    );
    let slower = |terrain: Option<f64>| Some((terrain? / plains? - 1.0) * 100.0);
    let cheapest = number("const CHEAPEST_DEFENDER_RATIO: f64 = ");
    let costliest = number("const COSTLIEST_DEFENDER_RATIO: f64 = ");
    let density_loss = number("const ATTACKER_LOSS_PER_DEFENDER_DENSITY: f64 = ");
    // Troops an attack loses per plains tile, by defender troops per tile.
    let loss = |ratio: Option<f64>, density: f64| {
        Some(config.attack_cost_enemy * ratio? * (1.0 + density_loss? * density))
    };
    // Tile cost grows with defender troops per attacking troop, from the first number to the second.
    let slowest_ratio = number("let ratio_clamp = ratio.clamp(0.2, ")
        .and_then(|slowest| Some(slowest / number("let ratio_clamp = ratio.clamp(")?));
    let attack_sizes = [25_000.0, 100_000.0, 1_000_000.0, 10_000_000.0];
    let densities = [1.0, 5.0, 10.0, 25.0];
    json!({
        "winShare": f64::from(config.map_control_win_percentage) * 100.0,
        "retreatLoss": execution::RETREAT_PENALTY_VS_PLAYER * 100.0,
        "minFront": number("const MIN_PLAYER_FRONT: f64 = "),
        "neutralSpeed": number("const NEUTRAL_CAPTURE_SPEED_MULTIPLIER: f64 = "),
        "finishStart": number("const FINISHING_TILES_AT_START: u32 = "),
        "finishMax": number("const FINISHING_TILES_MAX: u32 = "),
        "cheapestRatio": cheapest,
        "costliestRatio": costliest,
        "smallDefenderSpeed": number("const MAX_MULTIPLIER: f64 = "),
        "smallDefenderFull": number("const FULL_BONUS_TILES: f64 = "),
        "smallDefenderNone": number("const NO_BONUS_TILES: f64 = "),
        "slowestRatio": slowest_ratio,
        "neutralLoss": config.attack_cost_neutral,
        "terrain": {
            "hillsSlower": slower(hills),
            "mountainsSlower": slower(mountains),
            "hillsLoss": config.terrain_multiplier_highland,
            "mountainsLoss": config.terrain_multiplier_mountain,
        },
        "caps": attack_sizes.map(|troops| json!({
            "troops": troops,
            "relative": game_config::max_tiles_cap_for_troops(troops, config)
                / game_config::max_tiles_cap_for_troops(25_000.0, config),
        })),
        "losses": densities.map(|density| json!({
            "density": density,
            "weak": loss(cheapest, density),
            "even": loss(Some(1.0), density),
            "strong": loss(costliest, density),
        })),
    })
}

fn kinds() -> impl Iterator<Item = BuildingKind> {
    BuildingKind::ALL
        .into_iter()
        .filter(|kind| kind.is_enabled())
}

fn per_level(value: impl Fn(BuildingKind, u8) -> Value) -> BTreeMap<&'static str, Vec<Value>> {
    kinds()
        .map(|kind| {
            let levels = (1..=kind.max_level())
                .map(|level| value(kind, level))
                .collect();
            (kind.as_str(), levels)
        })
        .collect()
}

/// Price of a player's first building of `kind` to reach `level`. Later Cities pay less.
fn price(kind: BuildingKind, level: u8, config: &GameConfig) -> f64 {
    if level == 1 {
        building::structure_build_cost_gold(kind, 0, config)
    } else {
        building::structure_upgrade_cost_gold_owned(kind, level, &CityLevelCounts::default())
    }
}

/// How many new level 1 buildings the same upgrade gold buys, for a player who owns only the
/// building being upgraded.
fn alternatives(kind: BuildingKind, level: u8, config: &GameConfig) -> u32 {
    if level == 1 {
        return 0;
    }
    let mut remaining = price(kind, level, config);
    let mut count = 0;
    loop {
        let cost = building::structure_build_cost_gold(kind, count + 1, config);
        if cost > remaining + 1e-9 {
            return count;
        }
        remaining -= cost;
        count += 1;
    }
}

fn duration_seconds(kind: BuildingKind, level: u8, config: &GameConfig) -> f64 {
    let ticks = if level == 1 {
        building::structure_build_duration_ticks(kind)
    } else {
        building::structure_upgrade_duration_ticks(kind, level)
    };
    ((f64::from(ticks) * f64::from(config.tick_rate_ms) / 1000.0) * 10.0).round() / 10.0
}

fn effects(kind: BuildingKind, level: u8, config: &GameConfig) -> Value {
    let rate = |contribution: f64| contribution * config.global_speed_multiplier;
    let troop_capacity = if kind.grants_building_troop_capacity() {
        config.district_max_troops * building::district_capacity_weight_for_kind(kind, level)
    } else {
        0.0
    };
    match kind {
        BuildingKind::City => json!({
            "reserve": config.city_max_troops * building::city_capacity_level_weight(level),
            "troops": rate(config.city_troop_income * building::city_income_level_weight(level)),
            "gold": rate(config.city_gold_income * building::city_gold_level_weight(level)),
            "radius": building::city_construction_radius(level, config),
            "district_limit": building::city_district_kind_limit(level),
            "reinforcements": building::city_upgrade_reinforcements(level, config.city_max_troops),
        }),
        BuildingKind::MilitaryCamp => json!({
            "troops": rate(config.military_camp_troop_income * building::military_camp_troop_level_weight(level)),
            "gold": rate(config.military_camp_gold_income * building::military_camp_gold_level_weight(level)),
            "capture": (building::camp_conquest_multiplier(config.camp_capture_base_points.max(0.0) * building::camp_capture_level_weight(level)) - 1.0) * 100.0,
            "charges": BuildingKind::strategic_tier(level),
            "reserve": troop_capacity,
        }),
        BuildingKind::Farm => json!({
            "troops": rate(config.farm_troop_income * building::farm_troop_level_weight(level)),
            "reserve": config.city_max_troops * building::city_capacity_level_weight(level) * building::FARM_CITY_CAPACITY_SHARE,
        }),
        BuildingKind::Factory => json!({
            "gold": rate(config.factory_gold_income * building::gold_building_level_weight(level)),
        }),
        BuildingKind::TradingPost => json!({
            "travel": if config.railways_enabled { building::trading_post_speed_multiplier(level) } else { 0.0 },
            "gold": rate(config.trading_post_gold_income * building::gold_building_level_weight(level)),
            "reserve": troop_capacity,
        }),
        BuildingKind::Tower => json!({
            "range": building::tower_range_for_level(level, config, 1.0),
            "resistance": building::tower_capture_weight(level),
            "defense": (building::tower_defense_weight(level, config) * config.tower_strength).clamp(0.0, 0.50) * 100.0,
            "charges": BuildingKind::strategic_tier(level),
            "reserve": troop_capacity,
        }),
        BuildingKind::Port => json!({
            "fleet": building::port_fleet_slots(level),
            "docks": building::port_dock_capacity(level),
            "repair": port_repair(level, config),
            "speed": building::boat_speed_bonus_from_port_levels(u32::from(level)) * 100.0,
            "gold": rate(config.port_gold_income * building::port_income_level_weight(level)),
            "troops": rate(config.port_troop_income * building::port_income_level_weight(level)),
            "reserve": troop_capacity,
        }),
        BuildingKind::SAM | BuildingKind::MissileSilo => Value::Null,
    }
}
