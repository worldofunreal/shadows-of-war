use crate::building::cost::{
    count_city_levels, structure_foundation_quote, structure_foundation_quote_for_budget,
};
use crate::building::{
    city_construction_radius, city_district_kind_limit, find_structure_site_near,
    structure_build_cost_gold,
};
use crate::engine::SowEngine;
use crate::era::{CouncilEconomy, Skill};
use crate::game::BuildingKind;
use crate::protocol::GameplayIntent;
use crate::rng::NextIntExt;

use super::profile::{AiSlot, AiTier, BotDecision, BotDecisionKind};
use super::structures::{
    BotCityExpansion, PLACEMENT_ATTEMPTS, StructureCandidates, bot_structure_target_count,
    bot_structure_target_counts, cheapest_gold_cost, city_within_radius,
    find_city_site_from_candidates, find_district_site_in_owned_cities, find_site_for_district,
    resolve_military_camp_from_candidates, resolve_structure_from_candidates, stack_build_decision,
};

fn council_primary_buildings(economy: CouncilEconomy) -> &'static [BuildingKind] {
    use BuildingKind as B;
    match economy {
        CouncilEconomy::Off => &[],
        CouncilEconomy::Balanced => &[B::Factory, B::Farm, B::TradingPost, B::MilitaryCamp],
        CouncilEconomy::Gold => &[B::Factory, B::TradingPost],
        CouncilEconomy::Troops => &[B::Farm, B::MilitaryCamp],
    }
}

impl SowEngine {
    /// Campaign cap, or the kind's normal maximum for autonomous bots.
    fn ai_build_level_cap(&self, kind: BuildingKind) -> u8 {
        self.campaign_unlocks
            .as_ref()
            .map_or(kind.max_level(), |unlocks| unlocks.building_level(kind))
    }

    fn council_update_city_reserve(
        &mut self,
        owner: u16,
        gold: f64,
        next_step_cost: Option<f64>,
    ) -> f64 {
        let Some(cards) = self.eras.players.get_mut(&owner) else {
            return 0.0;
        };
        let (tick, rate) = self.state.player(owner).map_or((0, 0.0), |player| {
            (self.state.tick, player.gold_per_tick.max(0.0))
        });
        let Some(next_step_cost) = next_step_cost else {
            cards.council_city_reserve = 0.0;
            cards.council_budget_initialized = false;
            cards.council_budget_tick = tick;
            cards.council_budget_rate = rate;
            return 0.0;
        };
        if cards.council_budget_initialized {
            let elapsed = tick.saturating_sub(cards.council_budget_tick) as f64;
            cards.council_city_reserve +=
                cards.council_budget_rate * elapsed * crate::era::COUNCIL_CITY_RESERVE_SHARE;
        } else {
            // Protect up to the next City step from the match's existing bank. New income is
            // split 60/40 across future Council cycles.
            cards.council_city_reserve = gold.min(next_step_cost);
            cards.council_budget_initialized = true;
        }
        cards.council_budget_tick = tick;
        cards.council_budget_rate = rate;
        cards.council_city_reserve = cards
            .council_city_reserve
            .min(gold)
            .min(next_step_cost)
            .max(0.0);
        cards.council_city_reserve
    }

    fn council_run_structure_build(&mut self, owner: u16, shared: &super::AiTickShared) {
        let Some(cards) = self.eras.player(owner) else {
            return;
        };
        let mut caps = [0; crate::game::BUILDING_KIND_COUNT];
        for skill in Skill::ALL {
            if let Some((kind, levels)) = skill.building()
                && let Some(&level) = levels.get(usize::from(cards.rank(skill)).wrapping_sub(1))
            {
                caps[kind as usize] = caps[kind as usize].max(level);
            }
        }
        let can_build_cities = cards.rank(Skill::Cities) > 0;
        let gold_ticks = cards.council_gold_ticks();
        let turn = (self.state.tick + u64::from(owner)) / gold_ticks;
        let economy = cards.council_economy();
        let pid = usize::from(owner);
        let indices = shared.buildings_by_owner[pid].as_slice();
        let cities = shared.cities_by_owner[pid].as_slice();
        let counts = &shared.city_district_counts_by_owner[pid];
        let covering = &shared.building_covering_level_by_owner[pid];
        let primary_kinds = council_primary_buildings(economy);
        let ports_enabled = caps[BuildingKind::Port as usize] > 0;
        let is_primary_kind =
            |kind| primary_kinds.contains(&kind) || (ports_enabled && kind == BuildingKind::Port);
        let district_kinds = [
            BuildingKind::Port,
            BuildingKind::Factory,
            BuildingKind::Farm,
            BuildingKind::TradingPost,
            BuildingKind::MilitaryCamp,
            BuildingKind::Tower,
        ];
        let capital = indices
            .iter()
            .copied()
            .filter_map(|index| {
                let b = self.buildings[index];
                (b.kind == BuildingKind::City).then(|| (index, self.building_reserved_level(b)))
            })
            .max_by_key(|&(index, level)| (level, std::cmp::Reverse(index)));

        let gold = self.upgrade_all_gold(owner);
        let first_claim_step = if can_build_cities {
            capital.and_then(|(index, _)| {
                let city_counts = count_city_levels(cities.iter().map(|c| c.active_level));
                self.council_next_step_with_shared(index, &city_counts, indices, covering)
            })
        } else {
            None
        };
        let mut reserve = self.council_update_city_reserve(
            owner,
            gold,
            first_claim_step.map(|(_, step, _)| step.cost),
        );
        let mut gold = gold;
        let mut district_gold = (gold - reserve).max(0.0);
        if let Some((step_index, step, discounted)) = first_claim_step
            && reserve + 1e-6 >= step.cost
            && self.commit_structure_upgrade(owner, step_index, step.target_level, step.cost)
        {
            reserve = (reserve - step.cost).max(0.0);
            gold = self.upgrade_all_gold(owner);
            reserve = reserve.min(gold);
            district_gold = (gold - reserve).max(0.0);
            if let Some(cards) = self.eras.players.get_mut(&owner) {
                cards.council_city_reserve = reserve;
            }
            if discounted {
                let w = self.state.map.width;
                let tile = self.buildings[step_index].tile_idx;
                self.state
                    .announce_leader_ability(owner, Some((tile % w, tile / w)));
            }
        }
        let highest_active = cities
            .iter()
            .map(|city| city.active_level)
            .max()
            .unwrap_or(0);
        // A level-one start advances its first City before opening district construction.
        let primary_foundation_pending = highest_active >= 2
            && district_kinds
                .iter()
                .copied()
                .filter(|&kind| is_primary_kind(kind))
                .any(|kind| {
                    let kind_index = kind as usize;
                    caps[kind_index] > 0
                        && cities.iter().enumerate().any(|(ci, city)| {
                            city.active_level == highest_active
                                && counts.get(ci).is_some_and(|counts| {
                                    u32::from(counts[kind_index])
                                        < city_district_kind_limit(city.active_level)
                                })
                        })
                });
        let primary_build_pending = indices.iter().any(|&index| {
            let building = self.buildings[index];
            building.under_construction && is_primary_kind(building.kind)
        });
        if primary_build_pending {
            return;
        }

        // A strategy fills its core buildings in the most advanced Cities first.
        // Site probes stay bounded; the shared counts avoid rescanning the map.
        let mut primary_site_available = false;
        let mut primary_waiting_for_gold = false;
        let mut founded_primary = false;
        if primary_foundation_pending && !cities.is_empty() {
            for kind in std::iter::once(BuildingKind::Port)
                .filter(|_| ports_enabled)
                .chain(primary_kinds.iter().copied())
            {
                let kind_index = kind as usize;
                let cap = caps[kind_index];
                if cap == 0 {
                    continue;
                }
                let start = (turn as usize + kind_index) % cities.len();
                let mut probes = 0;
                for offset in 0..cities.len() {
                    let ci = (start + offset) % cities.len();
                    let city = cities[ci];
                    if city.active_level != highest_active
                        || counts.get(ci).is_some_and(|counts| {
                            u32::from(counts[kind_index])
                                >= city_district_kind_limit(city.active_level)
                        })
                    {
                        continue;
                    }
                    if probes == 6 {
                        break;
                    }
                    probes += 1;
                    let Some(site) = find_site_for_district(
                        self,
                        owner,
                        kind,
                        city,
                        cities,
                        city.x as i32,
                        city.y as i32,
                    ) else {
                        continue;
                    };
                    primary_site_available = true;
                    let Some(quote) = structure_foundation_quote_for_budget(
                        kind,
                        city.active_level,
                        cap,
                        0,
                        &self.state.config,
                        &[0; 9],
                        district_gold,
                    ) else {
                        primary_waiting_for_gold = true;
                        continue;
                    };
                    if district_gold + 1e-6 < quote.1 {
                        primary_waiting_for_gold = true;
                        break;
                    }
                    if self.commit_structure_foundation(owner, kind, site, quote) {
                        district_gold = (district_gold - quote.1).max(0.0);
                        founded_primary = true;
                    }
                    break;
                }
            }
        }
        if founded_primary {
            return;
        }
        let primary_blocks_city = primary_waiting_for_gold && primary_site_available;

        // When the leader is saving, the 40% district share may still raise lagging Cities.
        if !primary_blocks_city
            && can_build_cities
            && highest_active > 0
            && cities.iter().any(|city| city.active_level < highest_active)
        {
            let city_counts = count_city_levels(cities.iter().map(|c| c.active_level));
            let plan = self.plan_upgrade_candidates(
                owner,
                district_gold,
                |kind| {
                    if kind == BuildingKind::City {
                        highest_active
                    } else {
                        0
                    }
                },
                &city_counts,
                indices
                    .iter()
                    .copied()
                    .filter(|&i| self.buildings[i].kind == BuildingKind::City)
                    .map(|i| {
                        let next = self.buildings[i]
                            .active_level()
                            .saturating_add(1)
                            .min(highest_active);
                        (i, next, next)
                    }),
            );
            let spent = self.commit_upgrade_plan(owner, plan);
            if spent > 0.0 {
                return;
            }
        }

        // Cities are capped for now: build one remaining district per turn in a stable
        // economy-first order. Ports and Towers stay last instead of rotating to the front.
        let mut founded_district = false;
        if !cities.is_empty() {
            'kinds: for kind in district_kinds {
                let kind_index = kind as usize;
                let cap = caps[kind_index];
                if cap == 0 {
                    continue;
                }
                let start = (turn as usize + kind_index) % cities.len();
                let mut city_order: Vec<_> = (0..cities.len()).collect();
                city_order.sort_by_key(|&ci| {
                    (
                        std::cmp::Reverse(cities[ci].active_level),
                        (ci + cities.len() - start) % cities.len(),
                    )
                });
                let mut probes = 0;
                for ci in city_order {
                    let city = cities[ci];
                    if city.active_level == 0
                        || counts.get(ci).is_some_and(|counts| {
                            u32::from(counts[kind_index])
                                >= city_district_kind_limit(city.active_level)
                        })
                    {
                        continue;
                    }
                    if probes == 6 {
                        break;
                    }
                    probes += 1;
                    if kind == BuildingKind::Port
                        && !self.city_has_coastal_access(
                            city.y * self.state.map.width + city.x,
                            city_construction_radius(city.active_level, &self.state.config),
                        )
                    {
                        continue;
                    }
                    let Some(site) = find_site_for_district(
                        self,
                        owner,
                        kind,
                        city,
                        cities,
                        city.x as i32,
                        city.y as i32,
                    ) else {
                        continue;
                    };
                    let Some(quote) = structure_foundation_quote_for_budget(
                        kind,
                        city.active_level,
                        cap,
                        0,
                        &self.state.config,
                        &[0; 9],
                        district_gold,
                    ) else {
                        continue;
                    };
                    if district_gold + 1e-6 < quote.1 {
                        return;
                    }
                    founded_district = self.commit_structure_foundation(owner, kind, site, quote);
                    if founded_district {
                        break 'kinds;
                    }
                    break;
                }
            }
        }
        if founded_district {
            return;
        }

        // The cached coverage stays valid until a City upgrade finishes. Paid
        // upgrades and the districts just founded already have their levels reserved.
        let district_plan = self.plan_upgrade_candidates(
            owner,
            district_gold,
            |kind| caps[kind as usize],
            &[0; 9],
            indices
                .iter()
                .copied()
                .zip(covering.iter().copied())
                .filter(|&(i, cap)| cap > 0 && self.buildings[i].kind.is_non_city())
                .map(|(i, cap)| (i, cap, cap)),
        );
        let full_cost = district_plan.full_cost;
        let spent = self.commit_upgrade_plan(owner, district_plan);

        // 4. Found at most one City per gold turn. Wait for the first foundation to
        // finish before expanding from it. An existing City need not finish paid upgrades.
        if !can_build_cities || spent + 1e-6 < full_cost {
            return;
        }
        let highest_active = cities
            .iter()
            .map(|city| city.active_level)
            .max()
            .unwrap_or(0);
        if highest_active == 0 && capital.is_some() {
            return;
        }
        let kind = BuildingKind::City;
        let gold = (district_gold - spent).max(0.0);
        if gold < structure_build_cost_gold(kind, 0, &self.state.config) {
            return;
        }
        let city_counts = count_city_levels(indices.iter().filter_map(|&index| {
            let b = self.buildings[index];
            (b.kind == kind).then(|| self.building_reserved_level(b))
        }));
        let level = kind.foundation_level(highest_active);
        let Some((cost, duration)) =
            structure_foundation_quote(kind, level, 0, &self.state.config, &city_counts)
        else {
            return;
        };
        if gold < cost {
            return;
        }
        // 5. Once four Cities share the capital's area, prefer a less dense site.
        // Keep the original near-home preference when starting out.
        let mut density_radius = 0;
        if cities.len() >= 4
            && let Some((index, _)) = capital
        {
            let capital = self.buildings[index];
            let w = self.state.map.width;
            let radius = city_construction_radius(capital.active_level(), &self.state.config)
                .saturating_mul(2);
            if cities
                .iter()
                .copied()
                .filter(|&city| {
                    city_within_radius(city, capital.tile_idx % w, capital.tile_idx / w, radius)
                })
                .take(4)
                .count()
                == 4
            {
                density_radius = radius;
            }
        }
        if let Some(site) = self.pro_find_city_site(owner, shared, density_radius) {
            self.commit_structure_foundation(owner, kind, site, (level, cost, duration));
        }
    }

    pub(super) fn nation_run_structure_build_for_slot(
        &mut self,
        slot: &AiSlot,
        bot_id: u16,
        bot_iq: u32,
        build_cost: f64,
        shared: &super::AiTickShared,
        decisions: &mut Vec<BotDecision>,
    ) {
        // ── Structure building (IQ-scaled, all bots) ─────────────────
        if slot.do_structures {
            {
                let Some(player) = self.state.player(bot_id) else {
                    return;
                };
                if super::profile::ai_tier(player.player_type, player.is_ai_controlled).is_none() {
                    self.council_run_structure_build(bot_id, shared);
                    return;
                }
                let (player_gold, player_tile_count) = (player.gold, player.tile_count);
                // Each Ghost keeps one economy focus; ranked rivals and other tiers build all.
                let focus = if slot.tier == AiTier::Ghost && !self.state.config.ranked_1v1 {
                    CouncilEconomy::for_ghost(self.state.seed, bot_id)
                } else {
                    CouncilEconomy::Balanced
                };
                if player_gold >= cheapest_gold_cost(&self.state.config) {
                    let fallback_shared =
                        (!shared.populated).then(|| self.build_single_structure_shared(bot_id));
                    let shared = fallback_shared.as_ref().unwrap_or(shared);
                    let agg = self
                        .building_aggregates
                        .get(bot_id as usize)
                        .copied()
                        .unwrap_or_default();
                    let city_equivalent = (player_tile_count / 1000).max(1);
                    let city_expansion = (!self.legacy_building_rules)
                        .then(|| BotCityExpansion::new(&agg, city_equivalent, bot_iq));
                    let can_found_city = city_expansion.is_none_or(|policy| policy.can_found);
                    let prefer_first_district =
                        city_expansion.is_some_and(|policy| policy.prefer_first_district);
                    if !can_found_city && agg.ready_city_count == 0 {
                        return;
                    }

                    let has_enemy_nuclear_capability = shared.silo_owners.iter().any(|&owner_id| {
                        owner_id != bot_id
                            && !crate::execution::hero_effects::allied(
                                &self.state,
                                bot_id,
                                owner_id,
                            )
                    });
                    let sam_defense_enabled = bot_iq >= 100
                        && has_enemy_nuclear_capability
                        && self.ai_build_level_cap(BuildingKind::Tower)
                            >= BuildingKind::STRATEGIC_LEVEL
                        && self.campaign_allows_building(
                            BuildingKind::Tower,
                            BuildingKind::STRATEGIC_LEVEL,
                        );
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
                    let structure_targets = if self.legacy_building_rules {
                        std::array::from_fn(|index| {
                            bot_structure_target_count(
                                BuildingKind::ALL[index],
                                city_equivalent,
                                bot_iq,
                            )
                        })
                    } else {
                        bot_structure_target_counts(city_equivalent, bot_iq, owned_cities)
                    };
                    let district_counts = shared
                        .city_district_counts_by_owner
                        .get(pid)
                        .map(Vec::as_slice)
                        .unwrap_or(&[]);
                    let has_coastal_port_city =
                        owned_cities.iter().enumerate().any(|(ci, city)| {
                            city.active_level > 0
                                && district_counts.get(ci).is_none_or(|counts| {
                                    u32::from(counts[BuildingKind::Port as usize])
                                        < city_district_kind_limit(city.active_level)
                                })
                                && self.city_has_coastal_access(
                                    city.y * self.state.map.width + city.x,
                                    city_construction_radius(city.active_level, &self.state.config),
                                )
                        });
                    let mut all_owned_buildings_covered = false;
                    if sam_defense_enabled && !self.legacy_building_rules {
                        let width = self.state.map.width.max(1);
                        let sam_range_multiplier = self
                            .state
                            .player(bot_id)
                            .map_or(1.0, |player| player.era_bonus.sam_range_multiplier);
                        let sams: Vec<_> = owner_indices
                            .iter()
                            .filter_map(|&idx| self.buildings.get(idx))
                            .filter(|t| {
                                t.kind == BuildingKind::Tower
                                    && t.active_level() >= BuildingKind::STRATEGIC_LEVEL
                            })
                            .map(|t| {
                                let range = crate::execution::sam::tower_sam_range(
                                    t.active_level(),
                                    sam_range_multiplier,
                                );
                                (t.tile_idx, range)
                            })
                            .collect();
                        all_owned_buildings_covered = true;
                        let mut uncovered_tile = None;
                        for building in owner_indices
                            .iter()
                            .filter_map(|&idx| self.buildings.get(idx))
                        {
                            let covered = sams.iter().any(|&(tile, range)| {
                                crate::execution::sam::sam_tile_distance(
                                    tile,
                                    building.tile_idx,
                                    width,
                                ) <= range
                            });
                            if !covered {
                                all_owned_buildings_covered = false;
                                uncovered_tile = Some(building.tile_idx);
                                break;
                            }
                        }
                        if let Some(target) = uncovered_tile {
                            if let Some(upgrade_tower) = owner_indices
                                .iter()
                                .filter_map(|&idx| self.buildings.get(idx))
                                .filter(|b| {
                                    b.kind == BuildingKind::Tower
                                        && !b.under_construction
                                        && b.level < BuildingKind::STRATEGIC_LEVEL
                                })
                                .min_by_key(|b| {
                                    crate::execution::sam::sam_tile_distance(
                                        b.tile_idx, target, width,
                                    )
                                })
                                .copied()
                            {
                                let cap = self.building_upgrade_level_cap_with_cities(
                                    upgrade_tower,
                                    owned_cities,
                                );
                                if upgrade_tower.level < cap {
                                    let (cost, _) =
                                        self.paid_structure_upgrade_quote(upgrade_tower);
                                    if player_gold >= cost {
                                        if let Some(player) = self.state.player_mut(bot_id) {
                                            player.iq_points =
                                                (player.iq_points - build_cost).max(0.0);
                                        }
                                        decisions.push(BotDecision {
                                            bot_id,
                                            kind: BotDecisionKind::Build,
                                            intent: GameplayIntent::UpgradeStructure {
                                                building_id: upgrade_tower.id,
                                            },
                                        });
                                        return;
                                    }
                                } else if let Some(city) = owner_indices
                                    .iter()
                                    .filter_map(|&idx| self.buildings.get(idx))
                                    .filter(|c| {
                                        c.kind == BuildingKind::City
                                            && !c.under_construction
                                            && c.level < BuildingKind::STRATEGIC_LEVEL
                                    })
                                    .min_by_key(|c| {
                                        crate::execution::sam::sam_tile_distance(
                                            c.tile_idx,
                                            upgrade_tower.tile_idx,
                                            width,
                                        )
                                    })
                                    .copied()
                                {
                                    let (cost, _) = self.paid_structure_upgrade_quote(city);
                                    if player_gold >= cost {
                                        if let Some(player) = self.state.player_mut(bot_id) {
                                            player.iq_points =
                                                (player.iq_points - build_cost).max(0.0);
                                        }
                                        decisions.push(BotDecision {
                                            bot_id,
                                            kind: BotDecisionKind::Build,
                                            intent: GameplayIntent::UpgradeStructure {
                                                building_id: city.id,
                                            },
                                        });
                                        return;
                                    }
                                }
                            } else if let Some((_, cost, _)) = self.foundation_quote_with_cities(
                                bot_id,
                                BuildingKind::Tower,
                                owned_cities,
                                None,
                            )
                                && player_gold >= cost
                                && let Some(site) = find_district_site_in_owned_cities(
                                    self,
                                    bot_id,
                                    BuildingKind::Tower,
                                    Some(target),
                                    shared,
                                )
                            {
                                if let Some(player) = self.state.player_mut(bot_id) {
                                    player.iq_points = (player.iq_points - build_cost).max(0.0);
                                }
                                decisions.push(BotDecision {
                                    bot_id,
                                    kind: BotDecisionKind::Build,
                                    intent: GameplayIntent::BuildStructure {
                                        kind: BuildingKind::Tower,
                                        target_tile: site,
                                    },
                                });
                                return;
                            }
                        }
                    }
                    let wants_nuclear_progression =
                        matches!(slot.tier, AiTier::Ghost | AiTier::Nation)
                            && bot_iq >= 100
                            && agg.highest_city_level >= BuildingKind::STRATEGIC_LEVEL - 1
                            && self.ai_build_level_cap(BuildingKind::City)
                                >= BuildingKind::STRATEGIC_LEVEL
                            && self.ai_build_level_cap(BuildingKind::MilitaryCamp)
                                >= BuildingKind::STRATEGIC_LEVEL
                            && self.campaign_allows_building(
                                BuildingKind::MilitaryCamp,
                                BuildingKind::STRATEGIC_LEVEL,
                            )
                            && self.campaign_allows_building(
                                BuildingKind::City,
                                BuildingKind::STRATEGIC_LEVEL,
                            )
                            && shared
                                .city_owners
                                .iter()
                                .any(|&owner_id| self.naval_target_allowed(bot_id, owner_id));
                    if wants_nuclear_progression
                        && agg.highest_city_level < BuildingKind::STRATEGIC_LEVEL
                        && !super::structures::has_pending_build(decisions, bot_id)
                        && let Some(upgrade) = stack_build_decision(
                            self,
                            bot_id,
                            BuildingKind::City,
                            player_gold,
                            BuildingKind::STRATEGIC_LEVEL,
                            Some(shared),
                        )
                    {
                        if let Some(player) = self.state.player_mut(bot_id) {
                            player.iq_points = (player.iq_points - build_cost).max(0.0);
                        }
                        decisions.push(upgrade);
                        return;
                    }
                    if wants_nuclear_progression
                        && agg.silo_levels == 0
                        && agg.highest_city_level >= BuildingKind::STRATEGIC_LEVEL
                        && !super::structures::has_pending_build(decisions, bot_id)
                    {
                        if let Some(upgrade) = stack_build_decision(
                            self,
                            bot_id,
                            BuildingKind::MilitaryCamp,
                            player_gold,
                            BuildingKind::STRATEGIC_LEVEL,
                            Some(shared),
                        ) {
                            if let Some(player) = self.state.player_mut(bot_id) {
                                player.iq_points = (player.iq_points - build_cost).max(0.0);
                            }
                            decisions.push(upgrade);
                            return;
                        }
                    }
                    let is_campaign_faction = self.campaign_unlocks.is_some()
                        || self.campaign_contact_resolved.contains(&bot_id)
                        || self.campaign_structure_hold_ids.contains(&bot_id);
                    if !is_campaign_faction
                        && !self.legacy_building_rules
                        && slot.is_pro(
                            bot_iq,
                            self.state.config.bot_difficulty,
                            self.state.config.ranked_1v1,
                        )
                    {
                        if let Some(decision) = self.pro_decide_structure_action(
                            bot_id,
                            bot_iq,
                            focus,
                            player_gold,
                            player_tile_count,
                            agg,
                            city_expansion,
                            slot.is_under_attack,
                            shared,
                        ) {
                            if let Some(player) = self.state.player_mut(bot_id) {
                                player.iq_points = (player.iq_points - build_cost).max(0.0);
                            }
                            decisions.push(decision);
                        }
                        return;
                    }
                    let all_structures = agg.count_city
                        + agg.count_tower
                        + agg.count_trading_post
                        + agg.count_port
                        + agg.count_military_camp
                        + agg.count_farm
                        + agg.count_factory;
                    let prefers_towers_first = slot.policy().prefers_towers_first
                        && !is_campaign_faction
                        && agg.count_tower == 0;
                    let economy_priority_gap = slot.policy().prioritizes_economy_buildings
                        && [
                            BuildingKind::City,
                            BuildingKind::Farm,
                            BuildingKind::Factory,
                            BuildingKind::TradingPost,
                            BuildingKind::MilitaryCamp,
                            BuildingKind::Port,
                        ]
                        .into_iter()
                        .any(|kind| {
                            kind.is_enabled()
                                && focus.builds(kind)
                                && (kind != BuildingKind::City || can_found_city)
                                && (kind != BuildingKind::TradingPost || all_structures > 0)
                                && (kind != BuildingKind::Port || has_coastal_port_city)
                                && agg.total_structures_of_kind(kind)
                                    < structure_targets[kind as usize]
                        });
                    let mut build_order = [
                        BuildingKind::City,
                        BuildingKind::Farm,
                        BuildingKind::Factory,
                        BuildingKind::TradingPost,
                        BuildingKind::Port,
                        BuildingKind::MilitaryCamp,
                        BuildingKind::Tower,
                    ];
                    let port_target_count = structure_targets[BuildingKind::Port as usize];
                    let prioritize_ports =
                        has_coastal_port_city && agg.count_port < port_target_count;
                    let reserved_city_counts =
                        (can_found_city || self.legacy_building_rules)
                            .then(|| self.city_level_counts_from_indices(owner_indices));
                    let mut sort_costs = [f64::INFINITY; crate::game::BUILDING_KIND_COUNT];
                    for kind in build_order {
                        if kind == BuildingKind::City && !can_found_city {
                            continue;
                        }
                        let mut level_cap = if self.campaign_unlocks.is_some() {
                            1
                        } else {
                            self.ai_build_level_cap(kind)
                        };
                        if kind == BuildingKind::City
                            && level_cap > 0
                            && self.campaign_unlocks.is_none()
                        {
                            level_cap = kind.max_level();
                        }
                        sort_costs[kind as usize] = self
                            .foundation_quote_with_limits_and_counts(
                                bot_id,
                                kind,
                                agg.highest_city_level,
                                player_gold,
                                level_cap,
                                reserved_city_counts.as_ref(),
                            )
                            .map_or(f64::INFINITY, |(_, cost, _)| cost);
                    }
                    build_order.sort_by(|&a, &b| {
                        if prefer_first_district
                            && (a == BuildingKind::City) != (b == BuildingKind::City)
                        {
                            return (a == BuildingKind::City).cmp(&(b == BuildingKind::City));
                        }
                        if prefers_towers_first
                            && (a == BuildingKind::Tower) != (b == BuildingKind::Tower)
                        {
                            return if a == BuildingKind::Tower {
                                std::cmp::Ordering::Less
                            } else {
                                std::cmp::Ordering::Greater
                            };
                        }
                        if agg.count_city == 0
                            && (a == BuildingKind::City) != (b == BuildingKind::City)
                        {
                            return if a == BuildingKind::City {
                                std::cmp::Ordering::Less
                            } else {
                                std::cmp::Ordering::Greater
                            };
                        }
                        if economy_priority_gap {
                            let is_unmet_econ = |k: BuildingKind| {
                                k.is_enabled()
                                    && focus.builds(k)
                                    && (k != BuildingKind::City || can_found_city)
                                    && matches!(
                                        k,
                                        BuildingKind::City
                                            | BuildingKind::Factory
                                            | BuildingKind::TradingPost
                                            | BuildingKind::MilitaryCamp
                                            | BuildingKind::Port
                                    )
                                    && (k != BuildingKind::TradingPost || all_structures > 0)
                                    && (k != BuildingKind::Port
                                        || all_structures >= 1 && has_coastal_port_city)
                                    && agg.total_structures_of_kind(k)
                                        < structure_targets[k as usize]
                            };
                            let a_unmet_economy = is_unmet_econ(a);
                            let b_unmet_economy = is_unmet_econ(b);
                            if a_unmet_economy != b_unmet_economy {
                                return b_unmet_economy.cmp(&a_unmet_economy);
                            }
                            if a_unmet_economy && b_unmet_economy {
                                let count_cmp = agg
                                    .total_structures_of_kind(a)
                                    .cmp(&agg.total_structures_of_kind(b));
                                if count_cmp != std::cmp::Ordering::Equal {
                                    return count_cmp;
                                }
                            }
                        }
                        if prioritize_ports
                            && (a == BuildingKind::Port) != (b == BuildingKind::Port)
                        {
                            return if a == BuildingKind::Port {
                                std::cmp::Ordering::Less
                            } else {
                                std::cmp::Ordering::Greater
                            };
                        }
                        let (cost_a, cost_b) = (sort_costs[a as usize], sort_costs[b as usize]);
                        cost_a
                            .partial_cmp(&cost_b)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    let decisions_before_building = decisions.len();
                    for kind in build_order {
                        if !kind.is_enabled()
                            || !focus.builds(kind)
                            || self.ai_build_level_cap(kind) == 0
                        {
                            continue;
                        }
                        if kind == BuildingKind::Tower
                            && economy_priority_gap
                            && !prefers_towers_first
                            && !prefer_first_district
                        {
                            continue;
                        }
                        let Some((_, cost, _)) = self.foundation_quote_with_cities(
                            bot_id,
                            kind,
                            owned_cities,
                            reserved_city_counts.as_ref(),
                        ) else {
                            continue;
                        };
                        let owned = agg.total_structures_of_kind(kind);
                        let mut target_count = structure_targets[kind as usize];
                        if kind == BuildingKind::Tower && bot_iq >= 110 {
                            let under_attack = self
                                .ai_attack_index
                                .get(bot_id as usize)
                                .is_some_and(|attacks| !attacks.is_empty());
                            if under_attack && !economy_priority_gap {
                                target_count += 3;
                            }
                        }
                        let all_structures = agg.count_city
                            + agg.count_tower
                            + agg.count_trading_post
                            + agg.count_port
                            + agg.count_military_camp
                            + agg.count_farm;
                        let density = all_structures as f32 / player_tile_count.max(1) as f32;
                        let is_density_high = bot_iq >= 110 && density > 1.0 / 600.0;
                        let structure_floor = player_tile_count / 800;
                        let under_structure_floor = all_structures < structure_floor;
                        let wants_new = (kind != BuildingKind::City || can_found_city)
                            && (owned < target_count || under_structure_floor);

                        if !wants_new || is_density_high {
                            if let Some(d) = stack_build_decision(
                                self,
                                bot_id,
                                kind,
                                player_gold,
                                self.ai_build_level_cap(kind),
                                Some(shared),
                            ) {
                                if let Some(p_me) = self.state.player_mut(bot_id) {
                                    p_me.iq_points = (p_me.iq_points - build_cost).max(0.0);
                                }
                                decisions.push(d);
                                break;
                            }
                            if !wants_new {
                                continue;
                            }
                        }

                        if !wants_new {
                            continue;
                        }
                        if player_gold < cheapest_gold_cost(&self.state.config) {
                            continue;
                        }
                        if self.state.player(bot_id).is_none_or(|p| p.gold < cost) {
                            if let Some(d) = stack_build_decision(
                                self,
                                bot_id,
                                kind,
                                player_gold,
                                self.ai_build_level_cap(kind),
                                Some(shared),
                            ) {
                                if let Some(p_me) = self.state.player_mut(bot_id) {
                                    p_me.iq_points = (p_me.iq_points - build_cost).max(0.0);
                                }
                                decisions.push(d);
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
                        let backed_off = self.bot_build_fail_until.get(&fail_key).is_some_and(
                            |&(until, tiles, blds)| {
                                self.state.tick < until && (tiles, blds) == fail_sig
                            },
                        );
                        let mut target_tile = if backed_off {
                            None
                        } else if !self.legacy_building_rules && kind.is_non_city() {
                            find_district_site_in_owned_cities(self, bot_id, kind, None, shared)
                        } else if kind == BuildingKind::TradingPost {
                            let anchor = self
                                .buildings
                                .iter()
                                .filter(|b| b.owner_id == bot_id && b.kind == BuildingKind::City)
                                .chain(self.buildings.iter().filter(|b| b.owner_id == bot_id))
                                .map(|b| b.tile_idx)
                                .next();
                            anchor.and_then(|tile_idx| {
                                find_structure_site_near(
                                    &self.state.map,
                                    bot_id,
                                    tile_idx,
                                    BuildingKind::TradingPost,
                                    &self.building_grid,
                                    &mut self.placement_scratch,
                                    self.legacy_building_rules,
                                )
                            })
                        } else {
                            None
                        };
                        if target_tile.is_none()
                            && !backed_off
                            && (self.legacy_building_rules || kind == BuildingKind::City)
                        {
                            target_tile = {
                                let (_blocks_examined, _directory_words_examined) = {
                                    let (state, scratch) =
                                        (&mut self.state, &mut self.placement_scratch);
                                    let p = state.player_mut(bot_id).unwrap();
                                    scratch.border_scratch.clear();
                                    scratch.interior_scratch.clear();
                                    let placement_attempts = if kind == BuildingKind::City {
                                        PLACEMENT_ATTEMPTS * 2
                                    } else {
                                        PLACEMENT_ATTEMPTS
                                    };
                                    let blocks_examined = {
                                        p.border_tiles.sample_ones(
                                            p.bot_rng.rand() as u32,
                                            placement_attempts as usize,
                                            &mut scratch.border_scratch,
                                        );
                                        (0, 0)
                                    };
                                    if p.tile_count > 0 {
                                        if let Some((hx, hy)) = p.home {
                                            scratch.interior_scratch.push((hx as i32, hy as i32));
                                        }
                                        let cx = (p.sum_x / p.tile_count as u64) as i32;
                                        let cy = (p.sum_y / p.tile_count as u64) as i32;
                                        let radius = if p.tile_count > 500 { 41 } else { 13 };
                                        for _ in 0..placement_attempts {
                                            let dx = p.bot_rng.next_int(-radius + 1, radius);
                                            let dy = p.bot_rng.next_int(-radius + 1, radius);
                                            scratch.interior_scratch.push((cx + dx, cy + dy));
                                        }
                                    }
                                    blocks_examined
                                };
                                let border_candidates =
                                    std::mem::take(&mut self.placement_scratch.border_scratch);
                                let interior_candidates =
                                    std::mem::take(&mut self.placement_scratch.interior_scratch);
                                let candidates = StructureCandidates {
                                    border: &border_candidates,
                                    interior: &interior_candidates,
                                };
                                let resolved =
                                    if !self.legacy_building_rules && kind == BuildingKind::City {
                                        find_city_site_from_candidates(
                                            self,
                                            bot_id,
                                            candidates,
                                            owned_cities,
                                            0,
                                        )
                                    } else if kind == BuildingKind::MilitaryCamp
                                        && self.legacy_building_rules
                                    {
                                        resolve_military_camp_from_candidates(
                                            &self.state.map,
                                            bot_id,
                                            candidates,
                                            &self.buildings,
                                            &self.building_grid,
                                            self.legacy_building_rules,
                                        )
                                    } else {
                                        resolve_structure_from_candidates(
                                            &self.state.map,
                                            bot_id,
                                            kind,
                                            candidates,
                                            &self.building_grid,
                                            &mut self.placement_scratch,
                                            self.legacy_building_rules,
                                        )
                                    };
                                self.placement_scratch.border_scratch = border_candidates;
                                self.placement_scratch.interior_scratch = interior_candidates;
                                resolved
                            };
                        }
                        if target_tile.is_none() && !backed_off {
                            self.bot_build_fail_until.insert(
                                fail_key,
                                (self.state.tick.saturating_add(30), fail_sig.0, fail_sig.1),
                            );
                        } else if target_tile.is_some() {
                            self.bot_build_fail_until.remove(&fail_key);
                        }
                        if let Some(target_tile) = target_tile {
                            if let Some(p_me) = self.state.player_mut(bot_id) {
                                p_me.iq_points = (p_me.iq_points - build_cost).max(0.0);
                            }
                            decisions.push(BotDecision {
                                bot_id,
                                kind: BotDecisionKind::Build,
                                intent: GameplayIntent::BuildStructure { kind, target_tile },
                            });
                            break;
                        }

                        // Boxed in: stack on existing (player rules via apply_build_structure_intent)
                        if let Some(d) = stack_build_decision(
                            self,
                            bot_id,
                            kind,
                            player_gold,
                            self.ai_build_level_cap(kind),
                            Some(shared),
                        ) {
                            if let Some(p_me) = self.state.player_mut(bot_id) {
                                p_me.iq_points = (p_me.iq_points - build_cost).max(0.0);
                            }
                            decisions.push(d);
                            break;
                        }
                    }
                    if decisions.len() == decisions_before_building
                        && sam_defense_enabled
                        && all_owned_buildings_covered
                        && self.campaign_allows_building(BuildingKind::Tower, 6)
                    {
                        if let Some(decision) = stack_build_decision(
                            self,
                            bot_id,
                            BuildingKind::Tower,
                            player_gold,
                            self.ai_build_level_cap(BuildingKind::Tower),
                            Some(shared),
                        ) {
                            if let Some(player) = self.state.player_mut(bot_id) {
                                player.iq_points = (player.iq_points - build_cost).max(0.0);
                            }
                            decisions.push(decision);
                        }
                    }
                }
            }
        }
    }
}
