use crate::building::{
    CITY_MIN_SPACING, CityAnchor, city_construction_radius, city_district_kind_limit,
    city_has_coastal_water_in_range, count_district_kind_in_city, find_structure_site_near,
    nearest_match_structure_site_in_bounds, nearest_site_in_city_bounds, structure_build_cost_gold,
    validate_city_spacing, validate_structure_site,
};
use crate::engine::SowEngine;

use crate::game::BuildingKind;
use crate::protocol::GameplayIntent;

use super::profile::{AiTier, BotDecision, BotDecisionKind};

pub(super) fn bot_structure_target_count(
    kind: BuildingKind,
    city_equivalent: u32,
    bot_iq: u32,
) -> u32 {
    if !kind.is_enabled() {
        return 0;
    }
    let factor = if bot_iq >= 130 {
        1.0
    } else if bot_iq >= 100 {
        0.5
    } else {
        0.4
    };

    match kind {
        BuildingKind::Tower => {
            let val = ((city_equivalent as f64) * 0.35 * factor).floor() as u32;
            if bot_iq < 100 { val.max(1) } else { val }
        }
        BuildingKind::City => {
            let base = (city_equivalent.saturating_add(2) as f64) * factor;
            (base.floor() as u32).max(1)
        }
        BuildingKind::TradingPost => {
            let val = ((city_equivalent as f64) * 0.55 * factor).floor() as u32;
            if factor >= 0.4 { val.max(1) } else { val }
        }
        BuildingKind::Farm | BuildingKind::Factory => {
            let val = ((city_equivalent as f64) * 0.55 * factor).floor() as u32;
            if factor >= 0.4 { val.max(1) } else { val }
        }
        BuildingKind::Port => {
            let val = ((city_equivalent as f64) * 0.30 * factor).floor() as u32;
            if factor >= 0.4 { val.max(1) } else { val }
        }
        BuildingKind::MilitaryCamp => {
            let val = ((city_equivalent as f64) * 0.40 * factor).floor() as u32;
            if factor >= 0.4 { val.max(1) } else { val }
        }
        BuildingKind::SAM | BuildingKind::MissileSilo => 0,
    }
}

pub(super) fn bot_structure_target_counts(
    city_equivalent: u32,
    bot_iq: u32,
    cities: &[CityAnchor],
) -> [u32; crate::game::BUILDING_KIND_COUNT] {
    let mut targets = std::array::from_fn(|index| {
        bot_structure_target_count(BuildingKind::ALL[index], city_equivalent, bot_iq)
    });
    let city_capacity = cities
        .iter()
        .map(|city| city_district_kind_limit(city.active_level))
        .sum();
    for kind in BuildingKind::ACTIVE_DISTRICTS {
        targets[kind as usize] = targets[kind as usize].max(city_capacity);
    }
    targets
}

#[derive(Clone, Copy)]
pub(super) struct BotCityExpansion {
    pub(super) can_found: bool,
    pub(super) prefer_first_district: bool,
}

impl BotCityExpansion {
    pub(super) fn new(
        agg: &crate::building::BuildingAggregate,
        city_equivalent: u32,
        bot_iq: u32,
    ) -> Self {
        Self {
            can_found: agg.count_city == agg.ready_city_count
                && agg.count_city
                    < bot_structure_target_count(BuildingKind::City, city_equivalent, bot_iq),
            prefer_first_district: agg.ready_city_count > 0
                && agg.count_farm == 0
                && agg.count_trading_post == 0
                && agg.count_port == 0
                && agg.count_military_camp == 0
                && agg.count_tower == 0,
        }
    }
}

/// One construction or arsenal order per bot decision cycle avoids competing for a city queue.
pub(super) fn has_pending_build(decisions: &[BotDecision], bot_id: u16) -> bool {
    decisions
        .iter()
        .rev()
        .take_while(|decision| decision.bot_id == bot_id)
        .any(|decision| decision.kind == BotDecisionKind::Build)
}

/// Decision window per tier from the match's tuning, in ticks, inclusive.
/// `under_attack` only applies to tiers that react (Nation, Ghost).
pub(super) fn think_window_ticks(
    ai: &crate::game_config::AiTuning,
    tier: AiTier,
    under_attack: bool,
) -> (u64, u64) {
    let [min, max] = match (tier, under_attack) {
        (AiTier::Tribe, _) => ai.think_tribe,
        (AiTier::Nation, false) => ai.think_nation,
        (AiTier::Nation, true) => ai.think_nation_attacked,
        (AiTier::Ghost, false) => ai.think_ghost,
        (AiTier::Ghost, true) => ai.think_ghost_attacked,
    };
    (min, max)
}

pub(super) fn stack_build_decision(
    engine: &SowEngine,
    bot_id: u16,
    kind: BuildingKind,
    player_gold: f64,
    max_level: u8,
    shared: Option<&super::AiTickShared>,
) -> Option<BotDecision> {
    let mut best: Option<(u8, u64, crate::building::Building)> = None;
    let pid = usize::from(bot_id);
    let consider = |best: &mut Option<(u8, u64, crate::building::Building)>,
                    b: crate::building::Building,
                    cap: u8| {
        if b.owner_id != bot_id
            || b.kind != kind
            || b.under_construction
            || b.level >= cap
            || engine
                .building_productions
                .get(&b.id)
                .is_some_and(|state| state.is_building())
        {
            return;
        }
        let cand = (b.level, b.id, b);
        if best.is_none_or(|(bl, bid, _)| b.level < bl || (b.level == bl && b.id < bid)) {
            *best = Some(cand);
        }
    };
    if let Some(shared) = shared.filter(|s| s.populated) {
        let owner_indices = shared
            .buildings_by_owner
            .get(pid)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let owned_cities = shared
            .cities_by_owner
            .get(pid)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for (local_i, &idx) in owner_indices.iter().enumerate() {
            if let Some(&b) = engine.buildings.get(idx) {
                let covering_cap = if b.kind == BuildingKind::City || engine.legacy_building_rules {
                    b.kind.max_level()
                } else if let Some(cov) = shared
                    .building_covering_level_by_owner
                    .get(pid)
                    .and_then(|v| v.get(local_i))
                    .copied()
                {
                    b.kind.max_level().min(cov)
                } else {
                    engine.building_upgrade_level_cap_with_cities(b, owned_cities)
                };
                let cap = max_level.min(covering_cap);
                consider(&mut best, b, cap);
            }
        }
    } else {
        for &b in &engine.buildings {
            if b.owner_id != bot_id || b.kind != kind || b.under_construction {
                continue;
            }
            let cap = max_level.min(engine.building_upgrade_level_cap(b));
            consider(&mut best, b, cap);
        }
    }
    let building = best?.2;
    let (cost, _) = engine.paid_structure_upgrade_quote(building);
    if player_gold < cost {
        return None;
    }
    Some(BotDecision {
        bot_id,
        kind: BotDecisionKind::Build,
        intent: GameplayIntent::UpgradeStructure {
            building_id: building.id,
        },
    })
}

/// Fast O(owned_cities) pre-check before site scoring so full cities skip spatial scans.
#[inline]
pub(super) fn has_district_capacity_in_owned_cities(
    shared: &super::AiTickShared,
    bot_id: u16,
    kind: BuildingKind,
) -> bool {
    let pid = usize::from(bot_id);
    let owned_cities = shared
        .cities_by_owner
        .get(pid)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let owned_counts = shared
        .city_district_counts_by_owner
        .get(pid)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let kind_idx = kind as usize;
    owned_cities.iter().enumerate().any(|(ci, city)| {
        city.active_level >= 1
            && owned_counts.get(ci).is_none_or(|counts| {
                u32::from(counts[kind_idx]) < city_district_kind_limit(city.active_level)
            })
    })
}

/// Finds a valid district placement inside an owned active City's construction radius,
/// preferring the City closest to `preferred_probe` (or any owned City if `None`).
pub(super) fn find_district_site_in_owned_cities(
    engine: &mut SowEngine,
    bot_id: u16,
    kind: BuildingKind,
    preferred_probe: Option<u32>,
    shared: &super::AiTickShared,
) -> Option<u32> {
    let w = engine.state.map.width;
    let h = engine.state.map.height;
    if w == 0 || h == 0 || !kind.is_non_city() {
        return None;
    }
    let pid = usize::from(bot_id);
    let owned_cities = shared
        .cities_by_owner
        .get(pid)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if owned_cities.is_empty() {
        return None;
    }
    let owned_counts = shared
        .city_district_counts_by_owner
        .get(pid)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let player_gold = engine.state.player(bot_id).map_or(0.0, |p| p.gold);
    let kind_idx = kind as usize;
    let mut affordable_by_city_level = [None::<bool>; 9];
    let mut eligible: Vec<CityAnchor> = Vec::new();
    for (ci, &city) in owned_cities.iter().enumerate() {
        if city.active_level < 1 {
            continue;
        }
        if !engine.legacy_building_rules {
            let slot = &mut affordable_by_city_level[usize::from(city.active_level.min(8))];
            let affordable = *slot.get_or_insert_with(|| {
                engine
                    .foundation_quote_with_limits_and_counts(
                        bot_id,
                        kind,
                        city.active_level,
                        player_gold,
                        kind.max_level(),
                        None,
                    )
                    .is_some_and(|(_, cost, _)| cost.is_finite() && player_gold + 1e-6 >= cost)
            });
            if !affordable {
                continue;
            }
        }
        let count = owned_counts.get(ci).map_or_else(
            || {
                count_district_kind_in_city(
                    &engine.state.map,
                    bot_id,
                    kind,
                    &engine.building_grid,
                    city,
                    owned_cities,
                    &engine.state.config,
                )
            },
            |counts| u32::from(counts[kind_idx]),
        );
        if count >= city_district_kind_limit(city.active_level) {
            continue;
        }
        if kind == BuildingKind::Port {
            let radius = city_construction_radius(city.active_level, &engine.state.config);
            if !engine.city_has_coastal_access(city.y * w + city.x, radius) {
                continue;
            }
        }
        eligible.push(city);
    }
    if eligible.is_empty() {
        return None;
    }
    if eligible.len() > 1
        && let Some(probe) = preferred_probe
    {
        let px = probe % w;
        let py = probe / w;
        eligible.sort_by_key(|c| {
            let dx = c.x.abs_diff(px);
            let dy = c.y.abs_diff(py);
            (dx * dx + dy * dy, c.id)
        });
    }
    let cfg = &engine.state.config;
    let total = eligible.len();
    let max_cities = total.min(6);
    let start = if preferred_probe.is_none() {
        (engine.state.tick as usize + usize::from(bot_id)) % total
    } else {
        0
    };
    for step in 0..max_cities {
        let city = eligible[(start + step) % total];
        let radius = city_construction_radius(city.active_level, cfg) as i32;
        let (ax, ay) = preferred_probe
            .map(|p| ((p % w) as i32, (p / w) as i32))
            .filter(|&(px, py)| {
                let dx = i64::from(px) - i64::from(city.x as i32);
                let dy = i64::from(py) - i64::from(city.y as i32);
                dx * dx + dy * dy <= i64::from(radius) * i64::from(radius)
            })
            .unwrap_or((city.x as i32, city.y as i32));
        if let Some(site) = find_site_for_district(engine, bot_id, kind, city, owned_cities, ax, ay)
        {
            return Some(site);
        }
    }
    None
}

/// Both the Ghost and the Council use the same local footprint and City ownership search.
pub(super) fn find_site_for_district(
    engine: &SowEngine,
    owner: u16,
    kind: BuildingKind,
    city: CityAnchor,
    cities: &[CityAnchor],
    x: i32,
    y: i32,
) -> Option<u32> {
    let config = &engine.state.config;
    let radius = city_construction_radius(city.active_level, config) as i32;
    let (cx, cy) = (city.x as i32, city.y as i32);
    nearest_site_in_city_bounds(
        &engine.state.map,
        owner,
        kind,
        x,
        y,
        radius * 2,
        &engine.building_grid,
        city,
        cities,
        config,
        (cx - radius, cy - radius, cx + radius, cy + radius),
    )
}

fn collect_nearby_cities_for_probe(
    city_entries: &[CityAnchor],
    px: i32,
    py: i32,
    radius: i32,
    map_w: i32,
    map_h: i32,
    nearby: &mut Vec<CityAnchor>,
) -> bool {
    nearby.clear();
    let x_min = (px - radius).max(0) as i64;
    let y_min = (py - radius).max(0) as i64;
    let x_max = (px + radius).min(map_w - 1) as i64;
    let y_max = (py + radius).min(map_h - 1) as i64;
    if x_min > x_max || y_min > y_max {
        return false;
    }
    let exclusion = i64::from(CITY_MIN_SPACING);
    let excl_sq = exclusion.pow(2);
    let x_lo = x_min - exclusion;
    let x_hi = x_max + exclusion;
    let start = city_entries.partition_point(|city| i64::from(city.x) < x_lo);
    for &city in &city_entries[start..] {
        let (cx, cy) = (i64::from(city.x), i64::from(city.y));
        if cx > x_hi {
            break;
        }
        let max_dx = (cx - x_min).abs().max((cx - x_max).abs());
        let max_dy = (cy - y_min).abs().max((cy - y_max).abs());
        if max_dx * max_dx + max_dy * max_dy < excl_sq {
            return false;
        }
        let min_dx = if cx < x_min {
            x_min - cx
        } else if cx > x_max {
            cx - x_max
        } else {
            0
        };
        let min_dy = if cy < y_min {
            y_min - cy
        } else if cy > y_max {
            cy - y_max
        } else {
            0
        };
        if min_dx * min_dx + min_dy * min_dy < excl_sq {
            nearby.push(city);
        }
    }
    true
}

pub(super) fn find_city_site_from_candidates(
    engine: &SowEngine,
    bot_id: u16,
    candidates: StructureCandidates<'_>,
    owned_cities: &[CityAnchor],
    density_radius: u32,
) -> Option<u32> {
    let map = &engine.state.map;
    let w = map.width;
    if w == 0 || map.height == 0 {
        return None;
    }
    let map_w = w as i32;
    let map_h = map.height as i32;
    let bounds = (0, 0, map_w - 1, map_h - 1);
    let cfg = &engine.state.config;
    // If no owned City can host a Port, prefer a coastal site from the same bounded sample.
    let prefer_coast = !owned_cities.iter().any(|city| {
        city.active_level > 0
            && city_has_coastal_water_in_range(
                map,
                city.x,
                city.y,
                city_construction_radius(city.active_level, cfg),
            )
    });
    let coastal_city_radius = city_construction_radius(1, cfg);
    let mut city_entries = owned_cities.to_vec();
    city_entries.sort_unstable_by_key(|city| city.x);
    let mut nearby = Vec::new();
    let mut best: Option<(usize, bool, u32)> = None;
    let mut inland_fallback = None;
    // Keep the same interior then border sample order. If the capital's area is dense,
    // compare the same bounded set of probes for a site with fewer neighbors.
    let probes = candidates
        .interior
        .iter()
        .map(|&(x, y)| (x, y, true))
        .chain(
            candidates
                .border
                .iter()
                .map(|&tile| ((tile % w) as i32, (tile / w) as i32, false)),
        );
    for (x, y, interior) in probes {
        if !map.is_valid_coord(x, y)
            || !collect_nearby_cities_for_probe(&city_entries, x, y, 8, map_w, map_h, &mut nearby)
        {
            continue;
        }
        if interior && density_radius == 0 {
            let (ux, uy) = (x as u32, y as u32);
            let tile = uy * w + ux;
            if validate_city_spacing(bot_id, ux, uy, &nearby).is_ok()
                && validate_structure_site(
                    map,
                    bot_id,
                    BuildingKind::City,
                    tile,
                    &engine.building_grid,
                )
                .is_ok()
            {
                let coastal = city_has_coastal_water_in_range(map, ux, uy, coastal_city_radius);
                if !prefer_coast || coastal {
                    return Some(tile);
                }
                inland_fallback.get_or_insert(tile);
            }
        }
        let Some(site) = nearest_match_structure_site_in_bounds(
            map,
            bot_id,
            BuildingKind::City,
            x,
            y,
            8,
            &engine.building_grid,
            &nearby,
            None,
            cfg,
            bounds,
        ) else {
            continue;
        };
        let (sx, sy) = (site % w, site / w);
        let coastal = city_has_coastal_water_in_range(map, sx, sy, coastal_city_radius);
        if density_radius == 0 {
            if !prefer_coast || coastal {
                return Some(site);
            }
            inland_fallback.get_or_insert(site);
            continue;
        }
        let left = city_entries.partition_point(|c| c.x < sx.saturating_sub(density_radius));
        let density = city_entries[left..]
            .iter()
            .take_while(|c| c.x <= sx.saturating_add(density_radius))
            .filter(|c| city_within_radius(**c, sx, sy, density_radius))
            .count();
        if density == 0 && (!prefer_coast || coastal) {
            return Some(site);
        }
        if best.is_none_or(|(best_density, best_coastal, _)| {
            let coastal_priority = prefer_coast && coastal;
            let best_coastal_priority = prefer_coast && best_coastal;
            if coastal_priority != best_coastal_priority {
                coastal_priority
            } else {
                density < best_density
            }
        }) {
            best = Some((density, coastal, site));
        }
    }
    best.map(|(_, _, site)| site).or(inland_fallback)
}

pub(super) fn city_within_radius(city: CityAnchor, x: u32, y: u32, radius: u32) -> bool {
    let dx = u64::from(city.x.abs_diff(x));
    let dy = u64::from(city.y.abs_diff(y));
    dx * dx + dy * dy <= u64::from(radius).pow(2)
}

pub(super) const PLACEMENT_ATTEMPTS: i32 = 8;

pub(super) struct StructureCandidates<'a> {
    pub(super) border: &'a [u32],
    pub(super) interior: &'a [(i32, i32)],
}

pub(super) fn resolve_structure_from_candidates(
    map: &crate::map::GameMap,
    owner_id: u16,
    kind: BuildingKind,
    candidates: StructureCandidates<'_>,
    existing: &crate::building::BuildingGrid,
    scratch: &mut crate::engine::PlacementScratch,
    legacy: bool,
) -> Option<u32> {
    let map_w = map.width;
    for &idx in candidates.border {
        if let Some(spawn) =
            find_structure_site_near(map, owner_id, idx, kind, existing, scratch, legacy)
        {
            return Some(spawn);
        }
    }
    for &(nx, ny) in candidates.interior {
        if !map.is_valid_coord(nx, ny) {
            continue;
        }
        let (ux, uy) = (nx as u32, ny as u32);
        if map.owner_id(ux, uy) != owner_id {
            continue;
        }
        let idx = uy * map_w + ux;
        if let Some(spawn) =
            find_structure_site_near(map, owner_id, idx, kind, existing, scratch, legacy)
        {
            return Some(spawn);
        }
    }
    None
}

pub(super) fn resolve_military_camp_from_candidates(
    map: &crate::map::GameMap,
    owner_id: u16,
    candidates: StructureCandidates<'_>,
    buildings: &[crate::building::Building],
    existing: &crate::building::BuildingGrid,
    legacy: bool,
) -> Option<u32> {
    let suitable = |idx: u32| {
        if !legacy {
            return crate::building::validate_structure_site(
                map,
                owner_id,
                BuildingKind::MilitaryCamp,
                idx,
                existing,
            )
            .is_ok();
        }
        let x = idx % map.width;
        let y = idx / map.width;
        map.owner_id(x, y) == owner_id
            && map.terrain_type(x, y) == crate::map::TerrainType::Land
            && !buildings.iter().any(|building| building.tile_idx == idx)
    };

    candidates
        .border
        .iter()
        .copied()
        .find(|&idx| suitable(idx))
        .or_else(|| {
            candidates.interior.iter().find_map(|&(x, y)| {
                map.is_valid_coord(x, y)
                    .then(|| y as u32 * map.width + x as u32)
                    .filter(|&idx| suitable(idx))
            })
        })
}

/// Cheapest possible gold cost for a building.
#[inline]
pub(super) fn cheapest_gold_cost(cfg: &crate::game_config::GameConfig) -> f64 {
    BuildingKind::ALL
        .into_iter()
        .filter(|&kind| kind.is_enabled() && kind != BuildingKind::SAM)
        .map(|kind| structure_build_cost_gold(kind, 0, cfg))
        .fold(f64::INFINITY, f64::min)
}
