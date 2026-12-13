//! The one max-upgrade planner. A City's "Upgrade all", the global MAX ALL and the Council
//! all call it, so a click and an automated turn spend gold the same way.
//!
//! Cost: one pass over the buildings, at most seven step prices per candidate, then a heap.
//! A thousand buildings plan and apply in one tick without re-pricing anything.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::building::cost::{CityLevelCounts, structure_multi_upgrade_cost_and_ticks};
use crate::building::{CityAnchor, city_covers_coord, owning_city_for_coord};
use crate::engine::SowEngine;
use crate::game::{BuildingKind, GamePhase};

/// Which buildings an upgrade-all raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpgradeScope {
    /// The City and every building of its owner inside its range, whichever City owns them.
    City(u64),
    /// Every City and building the player owns.
    All,
}

/// What an upgrade-all would do with a given amount of gold.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpgradeAllPlan {
    /// `(building index, target level, gold)` for every building the plan raises.
    pub steps: Vec<(usize, u8, f64)>,
    /// Gold the plan spends.
    pub cost: f64,
    /// Gold for one immediate upgrade step on every currently-upgradable building in scope.
    pub next_cost: f64,
    /// Gold to take every building in scope to its maximum level, with each City in scope
    /// at its maximum first: the price of the whole job, which may take several presses
    /// because a building never passes the level of the City that owns it.
    pub full_cost: f64,
    /// Buildings in scope that can go up right now.
    pub upgradable: u32,
}

struct Candidate {
    index: usize,
    id: u64,
    /// Cities go first: their level is what lets the rest of their district climb.
    city: bool,
    from: u8,
    level: u8,
    /// Highest level reachable now.
    cap: u8,
    /// `step[l]`: price of the level-`l` step (`l` in `from + 1 ..= 8`), 0 when out of range.
    step: [f64; 9],
    spent: f64,
}

impl SowEngine {
    /// Plans raising `scope` for `owner` with `pool` gold: Cities first, then the cheapest step
    /// of the lowest level. `kind_cap` limits each kind (the Council's caps, or
    /// `BuildingKind::max_level`; 0 leaves a kind out).
    pub fn plan_upgrade_all(
        &self,
        owner: u16,
        scope: UpgradeScope,
        pool: f64,
        kind_cap: impl Fn(BuildingKind) -> u8,
    ) -> UpgradeAllPlan {
        let width = self.state.map.width;
        if width == 0 || self.state.phase != GamePhase::Playing {
            return UpgradeAllPlan::default();
        }
        let cfg = &self.state.config;
        let cities: Vec<CityAnchor> = self
            .buildings
            .iter()
            .filter(|b| b.owner_id == owner)
            .filter_map(|b| CityAnchor::from_building(b, width))
            .collect();
        let anchor = match scope {
            UpgradeScope::City(id) => {
                match cities.iter().find(|c| c.id == id && c.active_level >= 1) {
                    Some(&city) => Some(city),
                    None => return UpgradeAllPlan::default(),
                }
            }
            UpgradeScope::All => None,
        };
        // Only the manual estimate prices districts against the Cities' future levels.
        let city_final = |city: &CityAnchor| {
            if anchor.is_none_or(|a| a.id == city.id) {
                self.reachable_level(BuildingKind::City, city.active_level, &kind_cap)
                    .max(city.active_level)
            } else {
                city.active_level
            }
        };
        let placements = self.buildings.iter().enumerate().filter_map(|(index, b)| {
            if b.owner_id != owner || kind_cap(b.kind) == 0 {
                return None;
            }
            let city = b.kind == BuildingKind::City;
            let (x, y) = (b.tile_idx % width, b.tile_idx / width);
            if anchor.is_some_and(|a| b.id != a.id && (city || !city_covers_coord(a, x, y, cfg))) {
                return None;
            }
            let (cap, final_cap) = if city || self.legacy_building_rules {
                (b.kind.max_level(), b.kind.max_level())
            } else {
                let owning = owning_city_for_coord(owner, x, y, &cities, cfg);
                (
                    owning.map_or(0, |c| c.active_level),
                    owning.as_ref().map_or(0, city_final),
                )
            };
            Some((index, cap, final_cap))
        });
        let city_counts =
            crate::building::cost::count_city_levels(cities.iter().map(|c| c.active_level));
        self.plan_upgrade_candidates(owner, pool, &kind_cap, &city_counts, placements)
    }

    /// Uses the same prices and allocation as Upgrade All. The Council already has the
    /// City's active coverage for each building in the AI index.
    pub(crate) fn plan_upgrade_candidates(
        &self,
        owner: u16,
        pool: f64,
        kind_cap: impl Fn(BuildingKind) -> u8,
        city_counts: &CityLevelCounts,
        placements: impl Iterator<Item = (usize, u8, u8)>,
    ) -> UpgradeAllPlan {
        let free_lv2 = self.tutorial_city_upgrade_free_available(owner);
        let tutorial = self.state.config.tutorial;
        let mut full_cost = 0.0;
        let mut candidates = Vec::new();
        for (index, cap, final_cap) in placements {
            let b = self.buildings[index];
            if !b.kind.is_enabled() || b.active_level() < 1 {
                continue;
            }
            let from = self.building_reserved_level(b);
            let kind_top = self.reachable_level(b.kind, from, &kind_cap);
            let final_cap = final_cap.min(kind_top);
            if final_cap <= from
                || self
                    .building_productions
                    .get(&b.id)
                    .is_some_and(|state| state.arsenal_build.is_some())
            {
                continue;
            }
            let discount = self.upgrade_discount_pct(b);
            let mut step = [0.0; 9];
            let mut priced = from;
            for level in from + 1..=final_cap {
                let Some((price, _, _)) = structure_multi_upgrade_cost_and_ticks(
                    b.kind,
                    level - 1,
                    level,
                    free_lv2,
                    discount,
                    tutorial,
                    city_counts,
                ) else {
                    break;
                };
                step[usize::from(level)] = price;
                full_cost += price;
                priced = level;
            }
            let cap = cap.min(priced);
            if cap > from {
                candidates.push(Candidate {
                    index,
                    id: b.id,
                    city: b.kind == BuildingKind::City,
                    from,
                    level: from,
                    cap,
                    step,
                    spent: 0.0,
                });
            }
        }

        let upgradable = candidates.len() as u32;
        let next_cost: f64 = candidates
            .iter()
            .map(|c| c.step[usize::from(c.from + 1)])
            .sum();
        if pool >= full_cost {
            // When everything fits, there is no contention to resolve in a heap.
            let steps: Vec<_> = candidates
                .into_iter()
                .map(|c| {
                    let cost = c.step[usize::from(c.from + 1)..=usize::from(c.cap)]
                        .iter()
                        .sum();
                    (c.index, c.cap, cost)
                })
                .collect();
            let cost = steps.iter().map(|step| step.2).sum();
            return UpgradeAllPlan {
                steps,
                cost,
                next_cost,
                full_cost,
                upgradable,
            };
        }
        // Cities first, then lowest level, then cheapest step, then id. Gold only goes down,
        // so a step that does not fit now never will.
        let key = |c: &Candidate, i: usize| {
            let price = c.step[usize::from(c.level + 1)];
            Reverse((!c.city, c.level, price.to_bits(), c.id, i))
        };
        let mut heap: BinaryHeap<_> = candidates
            .iter()
            .enumerate()
            .map(|(i, c)| key(c, i))
            .collect();
        let mut pool = pool.max(0.0);
        let mut cost = 0.0;
        while let Some(Reverse((_, _, _, _, i))) = heap.pop() {
            let c = &mut candidates[i];
            let price = c.step[usize::from(c.level + 1)];
            if pool + 1e-6 < price {
                continue;
            }
            c.level += 1;
            c.spent += price;
            pool = (pool - price).max(0.0);
            cost += price;
            if c.level < c.cap {
                heap.push(key(c, i));
            }
        }
        let steps = candidates
            .into_iter()
            .filter(|c| c.level > c.from)
            .map(|c| (c.index, c.level, c.spent))
            .collect();
        UpgradeAllPlan {
            steps,
            cost,
            next_cost,
            full_cost,
            upgradable,
        }
    }

    /// Highest level `kind` may reach from `from` under `kind_cap` and the campaign.
    fn reachable_level(
        &self,
        kind: BuildingKind,
        from: u8,
        kind_cap: impl Fn(BuildingKind) -> u8,
    ) -> u8 {
        let mut cap = kind.max_level().min(kind_cap(kind));
        while cap > from && !self.campaign_allows_building(kind, cap) {
            cap -= 1;
        }
        cap
    }

    /// Gold `player_id` can put into an upgrade-all: none unless they are alive and buildings
    /// are on.
    pub(crate) fn upgrade_all_gold(&self, player_id: u16) -> f64 {
        if !self.state.config.buildings_enabled {
            return 0.0;
        }
        self.state
            .player(player_id)
            .filter(|player| player.alive)
            .map_or(0.0, |player| player.gold.max(0.0))
    }

    /// Starts every upgrade in `plan`. Returns the gold spent.
    pub(crate) fn commit_upgrade_plan(&mut self, player_id: u16, plan: UpgradeAllPlan) -> f64 {
        let mut spent = 0.0;
        for (index, target, price) in plan.steps {
            if self.commit_structure_upgrade(player_id, index, target, price) {
                spent += price;
            }
        }
        spent
    }

    /// A player's "Upgrade all": a City's range, or everything they own.
    pub(super) fn apply_upgrade_all_intent(&mut self, player_id: u16, city_id: Option<u64>) {
        let scope = city_id.map_or(UpgradeScope::All, UpgradeScope::City);
        let gold = self.upgrade_all_gold(player_id);
        let plan = self.plan_upgrade_all(player_id, scope, gold, &BuildingKind::max_level);
        self.commit_upgrade_plan(player_id, plan);
    }
}
