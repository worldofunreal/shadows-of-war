use super::profile::{AiStrategyWeights, BotDecision, BotDecisionKind};
use super::structures::{
    BotCityExpansion, PLACEMENT_ATTEMPTS, StructureCandidates, bot_structure_target_counts,
    find_city_site_from_candidates, find_district_site_in_owned_cities,
    has_district_capacity_in_owned_cities,
};
use crate::building::cost::{count_city_levels, paid_structure_upgrade_cost};
use crate::building::{
    Building, BuildingAggregate, FARM_CITY_CAPACITY_SHARE, MAX_WARSHIP_QUEUE,
    city_capacity_level_weight, city_district_kind_limit, city_gold_level_weight,
    city_income_level_weight, farm_troop_level_weight, gold_building_level_weight,
    military_camp_troop_level_weight, port_income_level_weight, railway_distance_bonus,
    structure_max_affordable_upgrade,
};
use crate::engine::SowEngine;
use crate::execution::income_rates::gold_income_per_second;
use crate::game::{BuildingKind, CityArsenalKind, UnitType};
use crate::geo_entities::{District, Resource, Source};
use crate::protocol::GameplayIntent;
use crate::rng::NextIntExt;
use crate::warp_fleet::WarshipMode;

#[derive(Clone, Debug)]
enum CandidateAction {
    Build { kind: BuildingKind, site: u32 },
    UpgradeSingle { building_id: u64 },
    UpgradeTo { building_id: u64, target_level: u8 },
}

#[derive(Clone)]
struct EvaluatedCandidate {
    action: CandidateAction,
    cost: f64,
    roi_score: f64,
}

impl SowEngine {
    /// Returns the effective Pro strategy weights for `bot_id` (allowing test tournaments to
    /// compare weight sets headlessly while keeping live builds deterministic on `PRO`).
    #[inline]
    pub(super) fn pro_weights_for(&self, _bot_id: u16) -> AiStrategyWeights {
        #[cfg(test)]
        if let Some(weights) = self.test_pro_weights_by_player.get(&_bot_id) {
            return *weights;
        }
        AiStrategyWeights::PRO
    }

    /// Finds the best valid site for `kind` inside owned City radii (for districts) or
    /// respecting spacing from its own Cities and terrain traits (for founding new Cities).
    fn pro_find_site_for_kind(
        &mut self,
        bot_id: u16,
        kind: BuildingKind,
        shared: &super::AiTickShared,
        hostile_cache: &mut Option<Vec<(u32, u32)>>,
    ) -> Option<u32> {
        let alive_homes = &shared.alive_homes;
        let pid = usize::from(bot_id);
        let owner_indices = shared
            .buildings_by_owner
            .get(pid)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let w = self.state.map.width;
        let h = self.state.map.height;
        if w == 0 || h == 0 {
            return None;
        }

        if kind.is_non_city() {
            if !has_district_capacity_in_owned_cities(shared, bot_id, kind) {
                return None;
            }

            if kind == BuildingKind::Port {
                return find_district_site_in_owned_cities(
                    self,
                    bot_id,
                    BuildingKind::Port,
                    None,
                    shared,
                );
            }

            let owned_cities = shared
                .cities_by_owner
                .get(pid)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            if kind != BuildingKind::Tower && owned_cities.len() <= 1 {
                let probe = owned_cities.first().map(|c| c.y * w + c.x);
                return find_district_site_in_owned_cities(self, bot_id, kind, probe, shared);
            }

            let hostile_coords = hostile_cache.get_or_insert_with(|| {
                let num_lookup = self.state.player_lookup.len();
                let mut friendly_lut = vec![false; num_lookup];
                if num_lookup > 0 {
                    friendly_lut[0] = true;
                }
                if pid < num_lookup {
                    friendly_lut[pid] = true;
                }
                for p in &self.state.players {
                    let opid = usize::from(p.id);
                    if p.alive
                        && opid < num_lookup
                        && p.id != bot_id
                        && crate::execution::hero_effects::allied(&self.state, bot_id, p.id)
                    {
                        friendly_lut[opid] = true;
                    }
                }
                let mut coords: Vec<(u32, u32)> =
                    Vec::with_capacity(shared.all_cities.len() + alive_homes.len());
                for city in &shared.all_cities {
                    let opid = usize::from(city.owner_id);
                    if opid < num_lookup && !friendly_lut[opid] {
                        coords.push((city.x, city.y));
                    }
                }
                for &(owner, ax, ay) in alive_homes {
                    let opid = usize::from(owner);
                    if opid < num_lookup && !friendly_lut[opid] {
                        coords.push((ax, ay));
                    }
                }
                coords.sort_unstable_by_key(|&(hx, _)| hx);
                coords
            });
            let safety_score = |tx: u32, ty: u32| -> u64 {
                if hostile_coords.is_empty() {
                    return 1;
                }
                let mid = hostile_coords.partition_point(|&(hx, _)| hx < tx);
                let mut min_dist_sq = u64::MAX;
                for &(hx, hy) in &hostile_coords[mid..] {
                    let dx = u64::from(hx - tx);
                    let dx_sq = dx * dx;
                    if dx_sq >= min_dist_sq {
                        break;
                    }
                    let dy = u64::from(ty.abs_diff(hy));
                    min_dist_sq = min_dist_sq.min(dx_sq + dy * dy);
                }
                for &(hx, hy) in hostile_coords[..mid].iter().rev() {
                    let dx = u64::from(tx - hx);
                    let dx_sq = dx * dx;
                    if dx_sq >= min_dist_sq {
                        break;
                    }
                    let dy = u64::from(ty.abs_diff(hy));
                    min_dist_sq = min_dist_sq.min(dx_sq + dy * dy);
                }
                if min_dist_sq == u64::MAX {
                    1
                } else {
                    min_dist_sq
                }
            };

            if kind == BuildingKind::Tower && !alive_homes.is_empty() {
                let mut best_anchor_tile: Option<(u64, u32)> = None;
                for &idx in owner_indices {
                    let b = &self.buildings[idx];
                    if !matches!(
                        b.kind,
                        BuildingKind::City | BuildingKind::TradingPost | BuildingKind::Port
                    ) {
                        continue;
                    }
                    let dist_sq = safety_score(b.tile_idx % w, b.tile_idx / w);
                    if best_anchor_tile.is_none_or(|(best_d, _)| dist_sq < best_d) {
                        best_anchor_tile = Some((dist_sq, b.tile_idx));
                    }
                }
                if let Some((_, protect_tile)) = best_anchor_tile
                    && let Some(site) = find_district_site_in_owned_cities(
                        self,
                        bot_id,
                        kind,
                        Some(protect_tile),
                        shared,
                    )
                {
                    return Some(site);
                }
            }

            let owned_counts = shared
                .city_district_counts_by_owner
                .get(pid)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let kind_idx = kind as usize;
            let mut best_city: Option<(u64, u32)> = None;
            for (ci, &city) in owned_cities.iter().enumerate() {
                if city.active_level < 1
                    || owned_counts.get(ci).is_some_and(|counts| {
                        u32::from(counts[kind_idx]) >= city_district_kind_limit(city.active_level)
                    })
                {
                    continue;
                }
                let city_tile = city.y * w + city.x;
                let safety = safety_score(city.x, city.y);
                if best_city.is_none_or(|(best_s, _)| safety > best_s) {
                    best_city = Some((safety, city_tile));
                }
            }
            return find_district_site_in_owned_cities(
                self,
                bot_id,
                kind,
                best_city.map(|(_, t)| t),
                shared,
            );
        }

        self.pro_find_city_site(bot_id, shared, 0)
    }

    pub(super) fn pro_find_city_site(
        &mut self,
        bot_id: u16,
        shared: &super::AiTickShared,
        density_radius: u32,
    ) -> Option<u32> {
        // General candidate pool (borders + home + interior samples) for founding a new City.
        {
            let (state, scratch) = (&mut self.state, &mut self.placement_scratch);
            let p = state.player_mut(bot_id)?;
            scratch.border_scratch.clear();
            scratch.interior_scratch.clear();
            let city_placement_attempts = PLACEMENT_ATTEMPTS * 2;
            p.border_tiles.sample_ones(
                p.bot_rng.rand() as u32,
                city_placement_attempts as usize,
                &mut scratch.border_scratch,
            );
            if p.tile_count > 0 {
                if let Some((hx, hy)) = p.home {
                    scratch.interior_scratch.push((hx as i32, hy as i32));
                }
                let cx = (p.sum_x / p.tile_count as u64) as i32;
                let cy = (p.sum_y / p.tile_count as u64) as i32;
                scratch.interior_scratch.push((cx, cy));
                let radius = if p.tile_count > 500 { 41 } else { 13 };
                for _ in 0..city_placement_attempts {
                    let dx = p.bot_rng.next_int(-radius + 1, radius);
                    let dy = p.bot_rng.next_int(-radius + 1, radius);
                    scratch.interior_scratch.push((cx + dx, cy + dy));
                }
            }
        }

        let border_candidates = std::mem::take(&mut self.placement_scratch.border_scratch);
        let interior_candidates = std::mem::take(&mut self.placement_scratch.interior_scratch);
        let candidates = StructureCandidates {
            border: &border_candidates,
            interior: &interior_candidates,
        };
        let owned_cities = shared
            .cities_by_owner
            .get(usize::from(bot_id))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let resolved =
            find_city_site_from_candidates(self, bot_id, candidates, owned_cities, density_radius);
        self.placement_scratch.border_scratch = border_candidates;
        self.placement_scratch.interior_scratch = interior_candidates;
        resolved
    }

    fn marginal_value_for_upgrade(
        &self,
        kind: BuildingKind,
        from_lvl: u8,
        to_lvl: u8,
        leader: crate::player::Leader,
        trade_route: Option<(u32, u16)>,
        is_under_attack: bool,
        weights: AiStrategyWeights,
        city_before_foundation: Option<&BuildingAggregate>,
    ) -> f64 {
        let cfg = &self.state.config;
        let hero_gold = |d| leader.resource_bonus_multiplier(Source::District(d), Resource::Gold);
        let hero_troop =
            |d| leader.resource_bonus_multiplier(Source::District(d), Resource::Troops);
        let hero_city_bonus = leader
            .resource_bonus_hero_bonus(Source::District(District::City), Resource::Gold)
            .unwrap_or(0.0);

        match kind {
            BuildingKind::City => {
                let (gold_weight, troop_weight, capacity_weight) = if let Some(before) =
                    city_before_foundation
                {
                    let mut after = *before;
                    after.add_building(Building {
                        id: 0,
                        owner_id: 0,
                        tile_idx: 0,
                        kind,
                        level: to_lvl,
                        under_construction: false,
                        ticks_until_complete: 0,
                        base_level: to_lvl,
                    });
                    (
                        after.city_gold_level_weight - before.city_gold_level_weight,
                        after.city_income_level_weight - before.city_income_level_weight,
                        after.city_capacity_level_weight - before.city_capacity_level_weight,
                    )
                } else {
                    (
                        city_gold_level_weight(to_lvl) - city_gold_level_weight(from_lvl),
                        city_income_level_weight(to_lvl) - city_income_level_weight(from_lvl),
                        city_capacity_level_weight(to_lvl) - city_capacity_level_weight(from_lvl),
                    )
                };
                let d_gold = gold_weight
                    * (cfg.city_gold_income * hero_gold(District::City)
                        + cfg.hero_city_gold_income * hero_city_bonus);
                let d_troop = troop_weight * cfg.city_troop_income * hero_troop(District::City);
                let d_cap =
                    capacity_weight * cfg.city_max_troops * leader.city_troop_capacity_multiplier();
                let nuke_bonus = if from_lvl >= BuildingKind::STRATEGIC_LEVEL - 2
                    && to_lvl <= BuildingKind::STRATEGIC_LEVEL + 1
                {
                    weights.city_reserve_bonus * weights.nuclear_city_push_bonus
                } else {
                    weights.city_reserve_bonus
                };
                d_gold * weights.gold_value_weight
                    + d_troop * weights.troop_value_weight
                    + d_cap * weights.troop_cap_bonus_weight
                    + nuke_bonus
            }
            BuildingKind::TradingPost => {
                let Some((distance, _)) = trade_route else {
                    return 0.0;
                };
                let d_gold = (gold_building_level_weight(to_lvl)
                    - gold_building_level_weight(from_lvl))
                    * cfg.trading_post_gold_income
                    * railway_distance_bonus(distance)
                    * hero_gold(District::TradingPost);
                d_gold * weights.gold_value_weight
            }
            BuildingKind::Factory => {
                let d_gold = (gold_building_level_weight(to_lvl)
                    - gold_building_level_weight(from_lvl))
                    * cfg.factory_gold_income;
                d_gold * weights.gold_value_weight + 8.0
            }
            BuildingKind::MilitaryCamp => {
                let d_troop = (military_camp_troop_level_weight(to_lvl)
                    - military_camp_troop_level_weight(from_lvl))
                    * cfg.military_camp_troop_income
                    * hero_troop(District::MilitaryCamp);
                let silo_unlock = if from_lvl < BuildingKind::STRATEGIC_LEVEL
                    && to_lvl >= BuildingKind::STRATEGIC_LEVEL
                {
                    60.0
                } else {
                    0.0
                };
                d_troop * weights.troop_value_weight + 16.0 + silo_unlock
            }
            BuildingKind::Farm => {
                let d_troop = (farm_troop_level_weight(to_lvl) - farm_troop_level_weight(from_lvl))
                    * cfg.farm_troop_income
                    * hero_troop(District::Farm);
                let d_cap = (city_capacity_level_weight(to_lvl)
                    - city_capacity_level_weight(from_lvl))
                    * FARM_CITY_CAPACITY_SHARE
                    * cfg.city_max_troops;
                d_troop * weights.troop_value_weight + d_cap * weights.troop_cap_bonus_weight + 8.0
            }
            BuildingKind::Port => {
                let d_weight =
                    port_income_level_weight(to_lvl) - port_income_level_weight(from_lvl);
                let d_gold = d_weight * cfg.port_gold_income * hero_gold(District::Port);
                let d_troop = d_weight * cfg.port_troop_income * hero_troop(District::Port);
                d_gold * weights.gold_value_weight
                    + d_troop * weights.troop_value_weight
                    + weights.port_naval_slot_bonus
            }
            BuildingKind::Tower => {
                let sam_bonus = if from_lvl < BuildingKind::STRATEGIC_LEVEL
                    && to_lvl >= BuildingKind::STRATEGIC_LEVEL
                {
                    45.0
                } else {
                    0.0
                };
                if is_under_attack {
                    18.0 * weights.tower_defense_priority * f64::from(to_lvl - from_lvl) + sam_bonus
                } else {
                    2.5 * weights.tower_defense_priority * f64::from(to_lvl - from_lvl) + sam_bonus
                }
            }
            _ => 0.0,
        }
    }

    /// Evaluates build orders, ROI of new structures vs single/multi-level upgrades, and strategic
    /// site placement for Pro-tier bots (`Ghost` / `Terminator`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pro_decide_structure_action(
        &mut self,
        bot_id: u16,
        bot_iq: u32,
        focus: crate::era::CouncilEconomy,
        player_gold: f64,
        player_tile_count: u32,
        agg: BuildingAggregate,
        city_expansion: Option<BotCityExpansion>,
        is_under_attack: bool,
        shared: &super::AiTickShared,
    ) -> Option<BotDecision> {
        let weights = self.pro_weights_for(bot_id);
        let player = self.state.player(bot_id)?;
        let leader = player.leader;
        let all_structures = agg.count_city
            + agg.count_tower
            + agg.count_trading_post
            + agg.count_port
            + agg.count_military_camp
            + agg.count_farm;

        let pid = usize::from(bot_id);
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

        // 1. Always establish an opening City first.
        if agg.count_city == 0
            && let Some((_, cost, _)) = self.foundation_quote_with_cities(
                bot_id,
                BuildingKind::City,
                owned_cities,
                Some(&[0; 9]),
            )
        {
            if player_gold >= cost
                && let Some(site) =
                    self.pro_find_site_for_kind(bot_id, BuildingKind::City, shared, &mut None)
            {
                return Some(BotDecision {
                    bot_id,
                    kind: BotDecisionKind::Build,
                    intent: GameplayIntent::BuildStructure {
                        kind: BuildingKind::City,
                        target_tile: site,
                    },
                });
            }
            return None;
        }

        let current_gold_ps =
            gold_income_per_second(player_tile_count, agg, leader, &self.state.config)
                * self.state.config.global_speed_multiplier
                / crate::game_config::NORMAL_GAME_SPEED;
        let lookahead_budget = player_gold + current_gold_ps.max(0.5) * weights.lookahead_seconds;
        let city_equivalent = (player_tile_count / 1000).max(1);
        let has_rail_partner = all_structures > 0;
        let prefer_first_district =
            city_expansion.is_some_and(|policy| policy.prefer_first_district);
        let structure_targets = bot_structure_target_counts(city_equivalent, bot_iq, owned_cities);
        let district_counts = shared
            .city_district_counts_by_owner
            .get(pid)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut missing_district_capacity = [false; crate::game::BUILDING_KIND_COUNT];
        for kind in BuildingKind::ACTIVE_DISTRICTS {
            if !focus.builds(kind)
                || agg.total_structures_of_kind(kind) >= structure_targets[kind as usize]
            {
                continue;
            }
            missing_district_capacity[kind as usize] = if kind == BuildingKind::Port {
                owned_cities.iter().enumerate().any(|(city_index, city)| {
                    city.active_level > 0
                        && district_counts.get(city_index).is_none_or(|counts| {
                            u32::from(counts[kind as usize])
                                < city_district_kind_limit(city.active_level)
                        })
                        && self.city_has_coastal_access(
                            city.y * self.state.map.width + city.x,
                            crate::building::city_construction_radius(
                                city.active_level,
                                &self.state.config,
                            ),
                        )
                })
            } else {
                has_district_capacity_in_owned_cities(shared, bot_id, kind)
            };
        }
        let district_capacity_gap = missing_district_capacity.iter().any(|&missing| missing);

        let mut best_affordable: Option<EvaluatedCandidate> = None;
        let mut best_overall: Option<EvaluatedCandidate> = None;
        let mut best_affordable_district: Option<EvaluatedCandidate> = None;
        let mut best_affordable_missing_district: Option<EvaluatedCandidate> = None;

        // 2. Evaluate upgrades first using the preindexed owner list.
        let city_levels = count_city_levels(owned_cities.iter().map(|city| city.active_level));
        let has_tp_discount = matches!(
            leader.ability(),
            crate::geo_entities::Ability::TradingPostCityUpgradeDiscount { .. }
        );
        let mut seen_non_tp = [[0u16; 9]; crate::game::BUILDING_KIND_COUNT];

        for (local_i, &idx) in owner_indices.iter().enumerate() {
            let Some(&b) = self.buildings.get(idx) else {
                continue;
            };
            if b.under_construction
                || !focus.builds(b.kind)
                || b.level >= b.kind.max_level()
                || self
                    .building_productions
                    .get(&b.id)
                    .is_some_and(|state| state.is_building())
            {
                continue;
            }
            let covering_cap = if b.kind == BuildingKind::City || self.legacy_building_rules {
                b.kind.max_level()
            } else if let Some(cov) = shared
                .building_covering_level_by_owner
                .get(pid)
                .and_then(|v| v.get(local_i))
                .copied()
            {
                b.kind.max_level().min(cov)
            } else {
                self.building_upgrade_level_cap_with_cities(b, owned_cities)
            };
            let max_allowed = self
                .campaign_unlocks
                .as_ref()
                .map_or(b.kind.max_level(), |unlocks| unlocks.building_level(b.kind))
                .min(covering_cap);
            if b.level >= max_allowed {
                continue;
            }
            if !has_tp_discount && b.kind != BuildingKind::TradingPost {
                let mask = 1u16 << max_allowed.min(8);
                let slot = &mut seen_non_tp[b.kind as usize][usize::from(b.level.min(8))];
                if (*slot & mask) != 0 {
                    continue;
                }
                *slot |= mask;
            }
            let trade_route = if b.kind == BuildingKind::TradingPost {
                self.railway_links
                    .binary_search_by_key(&b.id, |route| route.from_building_id)
                    .ok()
                    .map(|index| &self.railway_links[index])
                    .filter(|route| route.period_ticks > 0)
                    .map(|route| (route.distance, route.station_stop_count))
            } else {
                None
            };
            let discount = self.upgrade_discount_pct(b);
            let (single_cost, _) =
                paid_structure_upgrade_cost(b.kind, b.level + 1, &city_levels, discount);
            if single_cost.is_finite() && single_cost <= lookahead_budget {
                let value = self.marginal_value_for_upgrade(
                    b.kind,
                    b.level,
                    b.level + 1,
                    leader,
                    trade_route,
                    is_under_attack,
                    weights,
                    None,
                );
                let roi_score = value / single_cost.max(1.0);
                if best_overall
                    .as_ref()
                    .is_none_or(|best| roi_score > best.roi_score)
                {
                    best_overall = Some(EvaluatedCandidate {
                        action: CandidateAction::UpgradeSingle { building_id: b.id },
                        cost: single_cost,
                        roi_score,
                    });
                }
                if single_cost <= player_gold
                    && best_affordable
                        .as_ref()
                        .is_none_or(|best| roi_score > best.roi_score)
                {
                    best_affordable = Some(EvaluatedCandidate {
                        action: CandidateAction::UpgradeSingle { building_id: b.id },
                        cost: single_cost,
                        roi_score,
                    });
                }
                if b.kind.is_non_city()
                    && single_cost <= player_gold
                    && best_affordable_district
                        .as_ref()
                        .is_none_or(|best| roi_score > best.roi_score)
                {
                    best_affordable_district = Some(EvaluatedCandidate {
                        action: CandidateAction::UpgradeSingle { building_id: b.id },
                        cost: single_cost,
                        roi_score,
                    });
                }
            }

            // Evaluate atomic multi-level jump via UpgradeStructureTo when gold covers 2+ levels.
            if max_allowed >= b.level + 2
                && single_cost <= player_gold + 1e-6
                && let Some((target_lvl, multi_cost, _)) = structure_max_affordable_upgrade(
                    b.kind,
                    b.level,
                    max_allowed,
                    false,
                    discount,
                    self.state.config.tutorial,
                    &city_levels,
                    player_gold,
                )
                && target_lvl >= b.level + 2
            {
                let value = self.marginal_value_for_upgrade(
                    b.kind,
                    b.level,
                    target_lvl,
                    leader,
                    trade_route,
                    is_under_attack,
                    weights,
                    None,
                ) * weights.upgrade_multi_level_bias;
                let roi_score = value / multi_cost.max(1.0);
                if best_affordable
                    .as_ref()
                    .is_none_or(|best| roi_score > best.roi_score)
                {
                    best_affordable = Some(EvaluatedCandidate {
                        action: CandidateAction::UpgradeTo {
                            building_id: b.id,
                            target_level: target_lvl,
                        },
                        cost: multi_cost,
                        roi_score,
                    });
                }
                if b.kind.is_non_city()
                    && best_affordable_district
                        .as_ref()
                        .is_none_or(|best| roi_score > best.roi_score)
                {
                    best_affordable_district = Some(EvaluatedCandidate {
                        action: CandidateAction::UpgradeTo {
                            building_id: b.id,
                            target_level: target_lvl,
                        },
                        cost: multi_cost,
                        roi_score,
                    });
                }
            }
        }

        // 3. Score foundations by ROI, but try open district slots before City foundations.
        //    Placement stays lazy and only runs for candidates that can be selected.
        let can_found_city = city_expansion.is_none_or(|policy| policy.can_found);
        let reserved_city_counts = (can_found_city || self.legacy_building_rules)
            .then(|| self.city_level_counts_from_indices(owner_indices));
        let mut foundation_ranked = [(0usize, BuildingKind::City, 0.0f64, 0.0f64); 7];
        let mut ranked_len = 0usize;
        for (order_idx, kind) in [
            BuildingKind::TradingPost,
            BuildingKind::Factory,
            BuildingKind::Farm,
            BuildingKind::City,
            BuildingKind::MilitaryCamp,
            BuildingKind::Port,
            BuildingKind::Tower,
        ]
        .into_iter()
        .enumerate()
        {
            if !focus.builds(kind) || kind == BuildingKind::TradingPost && !has_rail_partner {
                continue;
            }
            if kind == BuildingKind::City && !can_found_city {
                continue;
            }
            let Some((level, cost, _)) = self.foundation_quote_with_cities(
                bot_id,
                kind,
                owned_cities,
                reserved_city_counts.as_ref(),
            ) else {
                continue;
            };
            if cost > lookahead_budget || !cost.is_finite() {
                continue;
            }
            let target_count = structure_targets[kind as usize].max(1);
            let owned = agg.total_structures_of_kind(kind);
            if kind == BuildingKind::Tower && !is_under_attack && owned >= target_count {
                continue;
            }
            let mut value = self.marginal_value_for_upgrade(
                kind,
                0,
                level,
                leader,
                (kind == BuildingKind::TradingPost).then_some((20, 2)),
                is_under_attack,
                weights,
                (kind == BuildingKind::City && city_expansion.is_some()).then_some(&agg),
            );
            if owned == 0 && kind != BuildingKind::Tower {
                value *= 1.45;
            } else if owned >= target_count {
                value *= 0.55;
            }
            let roi_score = value / cost.max(1.0);
            foundation_ranked[ranked_len] = (order_idx, kind, cost, roi_score);
            ranked_len += 1;
        }
        let prioritize_district_foundations = prefer_first_district || district_capacity_gap;
        foundation_ranked[..ranked_len].sort_unstable_by(|a, b| {
            (prioritize_district_foundations && a.1 == BuildingKind::City)
                .cmp(&(prioritize_district_foundations && b.1 == BuildingKind::City))
                .then_with(|| b.3.total_cmp(&a.3))
                .then_with(|| a.0.cmp(&b.0))
        });

        let mut hostile_cache: Option<Vec<(u32, u32)>> = None;
        for &(_, kind, cost, roi_score) in &foundation_ranked[..ranked_len] {
            let missing_district = missing_district_capacity[kind as usize]
                && agg.total_structures_of_kind(kind) < structure_targets[kind as usize];
            if prioritize_district_foundations
                && kind == BuildingKind::City
                && best_affordable.is_some()
            {
                continue;
            }
            let affordable = cost <= player_gold;
            let beats_affordable = affordable
                && (missing_district
                    || best_affordable
                        .as_ref()
                        .is_none_or(|best| roi_score > best.roi_score));
            let beats_overall = best_overall
                .as_ref()
                .is_none_or(|best| roi_score > best.roi_score);
            let needed_for_lookahead = beats_overall
                && !affordable
                && !is_under_attack
                && best_affordable
                    .as_ref()
                    .is_none_or(|aff| roi_score > aff.roi_score * 1.25);

            if !beats_affordable && !needed_for_lookahead {
                if !beats_overall
                    && best_affordable
                        .as_ref()
                        .is_some_and(|best| roi_score <= best.roi_score)
                {
                    break;
                }
                continue;
            }

            let fail_key = (bot_id, kind as u8);
            let fail_sig = (
                self.state.player(bot_id).map_or(0, |p| p.tile_count as u32),
                shared
                    .buildings_by_owner
                    .get(usize::from(bot_id))
                    .map_or(0, Vec::len),
            );
            if self
                .bot_build_fail_until
                .get(&fail_key)
                .is_some_and(|&(until, tiles, blds)| {
                    self.state.tick < until && (tiles, blds) == fail_sig
                })
            {
                continue;
            }
            let Some(site) =
                self.pro_find_site_for_kind(bot_id, kind, shared, &mut hostile_cache)
            else {
                self.bot_build_fail_until.insert(
                    fail_key,
                    (self.state.tick.saturating_add(30), fail_sig.0, fail_sig.1),
                );
                continue;
            };
            self.bot_build_fail_until.remove(&fail_key);
            if beats_overall {
                best_overall = Some(EvaluatedCandidate {
                    action: CandidateAction::Build { kind, site },
                    cost,
                    roi_score,
                });
            }
            if beats_affordable {
                let candidate = EvaluatedCandidate {
                    action: CandidateAction::Build { kind, site },
                    cost,
                    roi_score,
                };
                if kind.is_non_city()
                    && best_affordable_district
                        .as_ref()
                        .is_none_or(|best| roi_score > best.roi_score)
                {
                    best_affordable_district = Some(candidate.clone());
                }
                if missing_district {
                    best_affordable_missing_district = Some(candidate.clone());
                }
                best_affordable = Some(candidate);
                // Open district slots are deliberately allowed to beat City ROI while affordable.
                break;
            }
        }

        // Lookahead discipline: if saving ~8s unlocks a >25% higher-ROI play, wait instead of wasting gold.
        let prioritized_district_action = best_affordable_missing_district
            .as_ref()
            .or(best_affordable_district.as_ref());
        if let (Some(overall), Some(aff)) = (&best_overall, &best_affordable)
            && overall.cost > player_gold
            && overall.roi_score > aff.roi_score * 1.25
            && !is_under_attack
            && !(district_capacity_gap && prioritized_district_action.is_some())
        {
            return None;
        }

        let chosen = if district_capacity_gap {
            prioritized_district_action.or(best_affordable.as_ref())
        } else {
            best_affordable.as_ref()
        }?;
        let intent = match chosen.action {
            CandidateAction::Build { kind, site } => GameplayIntent::BuildStructure {
                kind,
                target_tile: site,
            },
            CandidateAction::UpgradeSingle { building_id } => {
                GameplayIntent::UpgradeStructure { building_id }
            }
            CandidateAction::UpgradeTo {
                building_id,
                target_level,
            } => GameplayIntent::UpgradeStructureTo {
                building_id,
                target_level,
            },
        };
        Some(BotDecision {
            bot_id,
            kind: BotDecisionKind::Build,
            intent,
        })
    }

    /// Selects a tactical `target_tile` for `AttackIntent` (undefended high-value buildings on
    /// offense; spearhead front on defense).
    pub(super) fn pro_choose_attack_target_tile(
        &self,
        bot_id: u16,
        target_owner: u16,
        is_defending: bool,
        shared: Option<&super::AiTickShared>,
    ) -> Option<u32> {
        if target_owner == 0 || self.state.map.width == 0 {
            return None;
        }
        let w = self.state.map.width;
        if is_defending
            && let Some(spearhead) = self
                .attacks
                .iter()
                .filter(|a| a.owner_id == target_owner && a.target_owner == bot_id && !a.retreating)
                .max_by(|a, b| a.troops.total_cmp(&b.troops))
                .and_then(|a| a.to_conquer.peek())
        {
            return Some(spearhead.y * w + spearhead.x);
        }

        let (ox, oy) = self
            .state
            .player(bot_id)
            .and_then(|p| {
                p.home.or_else(|| {
                    (p.tile_count > 0).then(|| {
                        (
                            (p.sum_x / p.tile_count as u64) as u32,
                            (p.sum_y / p.tile_count as u64) as u32,
                        )
                    })
                })
            })
            .unwrap_or((w / 2, self.state.map.height / 2));

        let mut best: Option<(f64, u32)> = None;
        let mut consider_building = |b: &crate::building::Building| {
            if b.owner_id != target_owner {
                return;
            }
            let base_val = match b.kind {
                BuildingKind::MissileSilo => 140.0,
                BuildingKind::City => 110.0 + 25.0 * f64::from(b.level),
                BuildingKind::TradingPost => 95.0 + 20.0 * f64::from(b.level),
                BuildingKind::Port => 80.0 + 18.0 * f64::from(b.level),
                BuildingKind::Farm => 75.0 + 16.0 * f64::from(b.level),
                BuildingKind::Factory => 90.0 + 20.0 * f64::from(b.level),
                BuildingKind::MilitaryCamp => 70.0 + 18.0 * f64::from(b.level),
                BuildingKind::SAM => 60.0 + 12.0 * f64::from(b.level),
                BuildingKind::Tower => {
                    12.0 * f64::from(b.level)
                        + if b.level >= BuildingKind::STRATEGIC_LEVEL {
                            45.0
                        } else {
                            0.0
                        }
                }
            };
            let bx = b.tile_idx % w;
            let by = b.tile_idx / w;
            let dist = ((bx.abs_diff(ox).pow(2) + by.abs_diff(oy).pow(2)) as f64).sqrt();
            let defense_penalty = 1.0
                + 0.25
                    * f64::from(
                        self.building_grid
                            .iter_all_in_range(bx, by, 10)
                            .filter(|other| {
                                other.kind == BuildingKind::Tower
                                    && self.state.map.owner_id(other.x, other.y) == target_owner
                            })
                            .count() as u32,
                    );
            let score = base_val / ((1.0 + dist * 0.035) * defense_penalty);
            if best.is_none_or(|(best_score, _)| score > best_score) {
                best = Some((score, b.tile_idx));
            }
        };
        if let Some(target_indices) =
            shared.and_then(|s| s.buildings_by_owner.get(usize::from(target_owner)))
        {
            for &idx in target_indices {
                if let Some(b) = self.buildings.get(idx) {
                    consider_building(b);
                }
            }
        } else {
            for b in &self.buildings {
                consider_building(b);
            }
        }
        best.map(|(_, tile)| tile)
    }

    /// Active Warship production scaling and naval interception/patrol micro for AI bots.
    #[cfg(test)]
    pub(super) fn pro_fleet_decisions(
        &self,
        bot_id: u16,
        owned_warships: u32,
        queued_warships: u32,
        used_slots: u32,
        shared: &super::AiTickShared,
        decisions: &mut Vec<BotDecision>,
    ) {
        self.pro_fleet_decisions_with_lane(
            bot_id,
            true,
            175,
            owned_warships,
            queued_warships,
            used_slots,
            None,
            shared,
            decisions,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn pro_fleet_decisions_with_lane(
        &self,
        bot_id: u16,
        is_pro: bool,
        bot_iq: u32,
        owned_warships: u32,
        queued_warships: u32,
        used_slots: u32,
        blocked_lane: Option<super::BlockedSeaLane>,
        shared: &super::AiTickShared,
        decisions: &mut Vec<BotDecision>,
    ) {
        if !self.campaign_allows_action(crate::campaign::CampaignAction::Warship) {
            return;
        }
        let weights = self.pro_weights_for(bot_id);
        let Some(player) = self.state.player(bot_id) else {
            return;
        };
        let pid = usize::from(bot_id);
        let agg = self
            .building_aggregates
            .get(pid)
            .copied()
            .unwrap_or_default();
        let cap =
            crate::building::cost::player_fleet_capacity_from_port_slots(agg.port_fleet_slots);
        let transport_reserve =
            crate::warp_fleet::transport_slot_reserve(cap).min(cap.saturating_sub(1));

        let owner_indices = shared
            .buildings_by_owner
            .get(pid)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        // Inspect friendly coastal port components and hostile warship presence across our seas.
        let mut our_port_comps: Vec<u32> = Vec::new();
        for port in owner_indices
            .iter()
            .filter_map(|&idx| self.buildings.get(idx))
            .filter(|p| {
                p.kind == BuildingKind::Port && !p.under_construction && p.active_level() >= 1
            })
        {
            if let Some(spawn_tile) =
                crate::warp_fleet::coastal_warship_spawn_tile(&self.state.map, &self.water, port.tile_idx)
            {
                let comp = self.water.component_of(spawn_tile);
                if comp != 0 && !our_port_comps.contains(&comp) {
                    our_port_comps.push(comp);
                }
            }
        }
        let mut max_rival_warships_in_sea = 0u32;
        let mut naval_allowed_lut = vec![0u8; self.state.player_lookup.len()];
        let mut check_naval_allowed = |owner_id: u16| -> bool {
            match naval_allowed_lut.get(usize::from(owner_id)).copied() {
                Some(2) => true,
                Some(1) => false,
                Some(_) => {
                    let ok = self.naval_target_allowed(bot_id, owner_id);
                    naval_allowed_lut[usize::from(owner_id)] = if ok { 2 } else { 1 };
                    ok
                }
                None => self.naval_target_allowed(bot_id, owner_id),
            }
        };
        for &comp in &our_port_comps {
            if let Some(ships) = shared.enemy_warships_by_comp.get(&comp) {
                let mut counts = crate::fast_hash::FxHashMap::<u16, u32>::default();
                for &(_, owner_id, _) in ships {
                    if owner_id != bot_id && check_naval_allowed(owner_id) {
                        let entry = counts.entry(owner_id).or_default();
                        *entry = entry.saturating_add(1);
                        max_rival_warships_in_sea = max_rival_warships_in_sea.max(*entry);
                    }
                }
            }
        }

        let incoming_comps = shared.incoming_transports_by_target.get(&bot_id);
        let base_desired = if is_pro || bot_iq >= 130 {
            agg.count_port
                .min(4)
                .saturating_mul(weights.warship_target_per_port)
        } else {
            agg.count_port.min(2).max(u32::from(agg.count_port > 0))
        };
        let contested_need = if let Some(lane) = blocked_lane {
            lane.hostile_warships.saturating_add(1)
        } else if max_rival_warships_in_sea >= 4 {
            max_rival_warships_in_sea.saturating_add(1)
        } else if incoming_comps.is_some_and(|v| !v.is_empty()) {
            2
        } else {
            0
        };
        let desired_warships = base_desired.max(contested_need).min(cap);
        let max_warships = desired_warships.min(cap.saturating_sub(transport_reserve));

        // 1. Scale Warships up to desired target while reserving boat slots for TransportShips.
        if !self.legacy_building_rules
            && !super::structures::has_pending_build(decisions, bot_id)
            && owned_warships.saturating_add(queued_warships) < max_warships
            && used_slots
                .saturating_add(queued_warships)
                .saturating_add(transport_reserve)
                < cap
        {
            let preferred_comp = blocked_lane.map(|l| l.component).or_else(|| {
                incoming_comps.and_then(|v| v.first().map(|&(_, _, _, comp)| comp))
            });
            let mut chosen_port: Option<u64> = None;
            let mut port_queued = 0u32;
            let mut best_priority = 2u8;
            for port in owner_indices
                .iter()
                .filter_map(|&idx| self.buildings.get(idx))
                .filter(|p| {
                    p.kind == BuildingKind::Port && !p.under_construction && p.active_level() >= 1
                })
            {
                let q_len = self
                    .building_productions
                    .get(&port.id)
                    .map_or(0, |s| s.warship_queue_len());
                if q_len < MAX_WARSHIP_QUEUE
                    && let Some(spawn_tile) = crate::warp_fleet::coastal_warship_spawn_tile(
                        &self.state.map,
                        &self.water,
                        port.tile_idx,
                    )
                {
                    let comp = self.water.component_of(spawn_tile);
                    let prio = if preferred_comp == Some(comp) {
                        0
                    } else if comp != 0 {
                        1
                    } else {
                        2
                    };
                    if prio < best_priority {
                        best_priority = prio;
                        chosen_port = Some(port.id);
                        port_queued = q_len as u32;
                        if prio == 0 {
                            break;
                        }
                    }
                }
            }
            if let Some(port_id) = chosen_port {
                let first_cost = crate::building::city_arsenal_cost_gold(
                    CityArsenalKind::Warship,
                    owned_warships.saturating_add(queued_warships),
                    player.leader,
                    &player.era_bonus,
                    &self.state.config,
                );
                let second_cost = first_cost
                    + crate::building::city_arsenal_cost_gold(
                        CityArsenalKind::Warship,
                        owned_warships
                            .saturating_add(queued_warships)
                            .saturating_add(1),
                        player.leader,
                        &player.era_bonus,
                        &self.state.config,
                    );
                let batch_count = (MAX_WARSHIP_QUEUE as u32)
                    .saturating_sub(port_queued)
                    .min(cap.saturating_sub(used_slots.saturating_add(queued_warships)));
                if player.gold >= second_cost
                    && batch_count >= 2
                    && owned_warships + queued_warships + batch_count <= max_warships
                    && used_slots + queued_warships + batch_count + transport_reserve <= cap
                {
                    decisions.push(BotDecision {
                        bot_id,
                        kind: BotDecisionKind::Build,
                        intent: GameplayIntent::BuildingProductionMax {
                            building_id: port_id,
                            kind: CityArsenalKind::Warship,
                        },
                    });
                } else if player.gold >= first_cost {
                    decisions.push(BotDecision {
                        bot_id,
                        kind: BotDecisionKind::Build,
                        intent: GameplayIntent::BuildingProduction {
                            building_id: port_id,
                            kind: CityArsenalKind::Warship,
                        },
                    });
                }
            }
        }

        // 2. Micro active Warships: coast defense -> clear blocked sea lane -> hunt enemy ships -> patrol.
        let tick = self.state.tick;
        let w = self.state.map.width.max(1);
        let warship_indices = shared
            .warships_by_owner
            .get(pid)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if warship_indices.is_empty() {
            return;
        }

        let mut friendly_by_comp = crate::fast_hash::FxHashMap::<u32, u32>::default();
        let mut covering_blocked_lane = 0u32;
        for &fleet_idx in warship_indices {
            let Some(fleet) = self.fleets.get(fleet_idx) else {
                continue;
            };
            if fleet.owner_id != bot_id
                || fleet.unit_type != UnitType::Warship
                || fleet.troops <= 0.0
                || fleet.retreating
                || fleet.warship.as_ref().is_some_and(|ws| ws.mode == WarshipMode::Docked)
            {
                continue;
            }
            let comp = self.water.component_of(fleet.current_tile);
            if comp == 0 {
                continue;
            }
            *friendly_by_comp.entry(comp).or_default() += 1;
            if let Some(lane) = blocked_lane
                && comp == lane.component
            {
                let cur_d = (fleet.current_tile % w).abs_diff(lane.blocker_tile % w)
                    + (fleet.current_tile / w).abs_diff(lane.blocker_tile / w);
                let dst_d = (fleet.dst_tile % w).abs_diff(lane.blocker_tile % w)
                    + (fleet.dst_tile / w).abs_diff(lane.blocker_tile / w);
                if cur_d <= 80 || dst_d <= 48 {
                    covering_blocked_lane += 1;
                }
            }
        }

        for &fleet_idx in warship_indices {
            let Some(fleet) = self.fleets.get(fleet_idx) else {
                continue;
            };
            if fleet.owner_id != bot_id
                || fleet.unit_type != UnitType::Warship
                || fleet.troops <= 0.0
                || fleet.retreating
            {
                continue;
            }
            let Some(ref ws) = fleet.warship else {
                continue;
            };
            if ws.mode == WarshipMode::Docked || tick.saturating_sub(ws.manual_order_tick) < 20 {
                continue;
            }
            let comp = self.water.component_of(fleet.current_tile);
            if comp == 0 {
                continue;
            }
            let fx = fleet.current_tile % w;
            let fy = fleet.current_tile / w;
            let our_comp_count = friendly_by_comp.get(&comp).copied().unwrap_or(1);

            // A. Intercept incoming hostile TransportShips heading to our shore.
            let mut order_tile: Option<u32> = incoming_comps.and_then(|ships| {
                ships
                    .iter()
                    .filter(|&&(_, attacker_id, _, s_comp)| {
                        s_comp == comp && check_naval_allowed(attacker_id)
                    })
                    .min_by_key(|&&(fid, _, tile, _)| {
                        let d = (tile % w).abs_diff(fx) + (tile / w).abs_diff(fy);
                        (d, fid)
                    })
                    .map(|&(_, _, tile, _)| tile)
            });

            // B. Rally free warships together as a squad to clear a blocked sea lane.
            if order_tile.is_none()
                && let Some(lane) = blocked_lane
                && lane.component == comp
                && covering_blocked_lane <= lane.hostile_warships
                && (our_comp_count >= lane.hostile_warships || lane.hostile_warships <= 1)
            {
                order_tile = Some(lane.blocker_tile);
                covering_blocked_lane += 1;
            }

            // C. Hunt closest enemy TransportShip (0), Warship (1), or TradeShip (2) in same sea.
            if order_tile.is_none() {
                let mut best: Option<((u32, u32, u64), u32)> = None;
                if let Some(ships) = shared.prey_by_comp.get(&comp) {
                    for &(fleet_id, owner_id, current_tile, is_transport) in ships {
                        if owner_id == bot_id || !check_naval_allowed(owner_id) {
                            continue;
                        }
                        let priority = if is_transport { 0 } else { 2 };
                        let dist = (current_tile % w).abs_diff(fx) + (current_tile / w).abs_diff(fy);
                        let key = (priority, dist, fleet_id);
                        if best.is_none_or(|(best_k, _)| key < best_k) {
                            best = Some((key, current_tile));
                        }
                    }
                }
                if let Some(warships) = shared.enemy_warships_by_comp.get(&comp) {
                    for &(fleet_id, owner_id, current_tile) in warships {
                        if owner_id == bot_id || !check_naval_allowed(owner_id) {
                            continue;
                        }
                        let dist = (current_tile % w).abs_diff(fx) + (current_tile / w).abs_diff(fy);
                        if dist > 360 {
                            continue;
                        }
                        // Avoid sending 1 warship solo into an enemy swarm unless we have parity.
                        let local_enemies = warships
                            .iter()
                            .filter(|&&(_, e_owner, e_tile)| {
                                e_owner == owner_id
                                    && (e_tile % w).abs_diff(current_tile % w)
                                        + (e_tile / w).abs_diff(current_tile / w)
                                        <= 90
                            })
                            .count() as u32;
                        if local_enemies > our_comp_count.saturating_add(1) && our_comp_count < 2 {
                            continue;
                        }
                        let key = (1u32, dist, fleet_id);
                        if best.is_none_or(|(best_k, _)| key < best_k) {
                            best = Some((key, current_tile));
                        }
                    }
                }
                order_tile = best.map(|(_, tile)| tile);
            }

            if let Some(target_tile) = order_tile {
                let dst_dist = (target_tile % w).abs_diff(fleet.dst_tile % w)
                    + (target_tile / w).abs_diff(fleet.dst_tile / w);
                if dst_dist > 12 {
                    decisions.push(BotDecision {
                        bot_id,
                        kind: BotDecisionKind::Attack,
                        intent: GameplayIntent::MoveWarships {
                            unit_ids: vec![fleet.id],
                            target_tile,
                        },
                    });
                }
            } else if ws.mode == WarshipMode::Holding && fleet.path_cursor >= fleet.path.len() {
                decisions.push(BotDecision {
                    bot_id,
                    kind: BotDecisionKind::Attack,
                    intent: GameplayIntent::PatrolWarships {
                        unit_ids: vec![fleet.id],
                    },
                });
            }
        }
    }
}
