use crate::engine::SowEngine;
use crate::protocol::StampedIntent;
use crate::rng::NextIntExt;
use wyrand::WyRand;

mod build;
mod combat;
mod diplomacy;
mod emote_personality;
mod pro_ai;
pub(crate) mod profile;
mod structures;

use profile::{AiSlot, BotDecision, ai_profile_for, ai_tier};
use structures::{cheapest_gold_cost, think_window_ticks};

const AI_MAX_SLOTS_PER_TICK: usize = 24;
const AI_CACHE_FP_INIT: u64 = 0x9e37_79b9_7f4a_7c15;

#[inline]
fn ai_cache_mix_fp(h: u64, v: u64) -> u64 {
    let mut x = h ^ v;
    x = x.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x ^ (x >> 30)
}

#[inline]
fn ai_cache_nonzero_fp(fp: u64) -> u64 {
    if fp == 0 { 1 } else { fp }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct BlockedSeaLane {
    pub(super) component: u32,
    pub(super) blocker_tile: u32,
    pub(super) hostile_warships: u32,
}

#[derive(Default, Clone)]
pub(crate) struct AiTickShared {
    pub(crate) populated: bool,
    pub(super) silo_owners: Vec<u16>,
    pub(super) city_owners: Vec<u16>,
    pub(super) alive_homes: Vec<(u16, u32, u32)>,
    pub(super) prey_by_comp: crate::fast_hash::FxHashMap<u32, Vec<(u64, u16, u32, bool)>>,
    pub(super) enemy_warships_by_comp: crate::fast_hash::FxHashMap<u32, Vec<(u64, u16, u32)>>,
    pub(super) warships_count_by_owner: Vec<u32>,
    pub(super) incoming_transports_by_target:
        crate::fast_hash::FxHashMap<u16, Vec<(u64, u16, u32, u32)>>,
    pub(super) active_transports_by_owner: Vec<Vec<(u16, u32)>>,
    pub(crate) buildings_by_owner: Vec<Vec<usize>>,
    pub(crate) all_cities: Vec<crate::building::CityAnchor>,
    pub(crate) cities_by_owner: Vec<Vec<crate::building::CityAnchor>>,
    pub(super) city_district_counts_by_owner: Vec<Vec<[u16; crate::game::BUILDING_KIND_COUNT]>>,
    pub(super) building_covering_level_by_owner: Vec<Vec<u8>>,
    pub(super) warships_by_owner: Vec<Vec<usize>>,
    pub(super) global_fp: u64,
    pub(super) map_w: u32,
    pub(super) cfg_fp: u64,
    pub(super) legacy: bool,
    pub(super) owner_fps: Vec<u64>,
    pub(super) owner_counts_fp: Vec<u64>,
    pub(super) next_owner_fps: Vec<u64>,
    pub(super) building_count: usize,
}

impl SowEngine {
    fn rebuild_ai_attack_index(&mut self) {
        if !self.ai_attack_index_dirty
            && self.ai_attack_index.len() == self.state.player_lookup.len()
        {
            return;
        }
        self.ai_attack_index
            .resize_with(self.state.player_lookup.len(), Vec::new);
        for attacks in &mut self.ai_attack_index {
            attacks.clear();
        }
        for (attack_index, attack) in self.attacks.iter().enumerate() {
            if let Some(attacks) = self.ai_attack_index.get_mut(attack.target_owner as usize) {
                attacks.push(attack_index);
            }
        }
        self.ai_attack_index_dirty = false;
    }

    fn ai_is_under_attack(&self, bot_id: u16) -> (bool, u64) {
        let Some(player) = self.state.player(bot_id) else {
            return (false, 0);
        };
        let under_attack = self
            .ai_attack_index
            .get(bot_id as usize)
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .any(|&attack_index| {
                self.attacks
                    .get(attack_index)
                    .is_some_and(|attack| !player.alliances.contains(&attack.owner_id))
            });
        (under_attack, 0)
    }

    /// Unified AI pipeline for both Tribes (`Bot`) and Nations.
    ///
    /// - Builds one combined schedule of all AI entities.
    /// - Every scheduled bot acts each tick (no global budget cap).
    /// - Each bot self-throttles via `think_window_ticks` keyed on tier.
    /// - Uses `placement_scratch.border_scratch` for zero-allocation border scanning.
    pub fn execute_ai_think(&mut self) {
        let _ = self.execute_ai_think_inner(None::<&mut fn() -> u64>);
    }

    pub(crate) fn execute_ai_think_inner<F: FnMut() -> u64>(
        &mut self,
        mut clock: Option<&mut F>,
    ) -> crate::engine::AiThinkProfile {
        let mut prof = crate::engine::AiThinkProfile::default();
        if self.state.phase != crate::game::GamePhase::Playing {
            return prof;
        }

        macro_rules! measure_ai {
            ($body:expr) => {{
                let start = clock.as_mut().map(|c| c());
                let res = $body;
                let elapsed = match (start, clock.as_mut()) {
                    (Some(s), Some(c)) => c().saturating_sub(s),
                    _ => 0,
                };
                (elapsed, res)
            }};
        }

        #[cfg(test)]
        self.test_last_ai_intents.clear();

        let tick = self.state.tick;
        self.bot_work = Default::default();
        self.bot_route_cache.clear();
        self.bot_crown_leader = None;

        // Council actions are deterministic tick gates. Most human-only ticks do not schedule
        // an action, so avoid rebuilding attack indexes and allocating the AI schedule then.
        let (sched_us, schedule_opt) = measure_ai!({
            let has_scheduled_ai = self.state.players.iter().any(|p| {
                if !p.alive || self.campaign_halted_ids.contains(&p.id) {
                    return false;
                }
                if ai_tier(p.player_type, p.is_ai_controlled).is_some() {
                    return true;
                }
                if !self.council_enabled() || !self.eras.council_active(p.id) {
                    return false;
                }
                let Some(cards) = self.eras.player(p.id) else {
                    return false;
                };
                let has_fresh_landing = self.attacks.iter().any(|attack| {
                    attack.landed && !attack.retreating && attack.created_tick.saturating_add(1) == tick
                });
                (crate::era::council_attack_turn(
                    tick,
                    p.id,
                    cards.council_military_ticks(),
                ) && self.eras.council_acts(p.id))
                    || (has_fresh_landing && self.eras.council_acts(p.id))
                    || (crate::era::council_gold_turn(tick, p.id, cards.council_gold_ticks())
                        && self.state.config.buildings_enabled
                        && self.council_enabled()
                        && self.eras.council_builds(p.id)
                        && p.gold > 0.0)
            });
            if !has_scheduled_ai {
                self.ai_attack_index.clear();
                None
            } else {
                self.rebuild_ai_attack_index();

                // Fresh beachhead landings from last tick's `execute_fleets` trigger an immediate
                // follow-up land push on the very next tick instead of waiting out the think window.
                let mut landing_followup_owners = crate::fast_hash::FxHashSet::<u16>::default();
                for attack in &self.attacks {
                    if attack.landed
                        && !attack.retreating
                        && attack.created_tick.saturating_add(1) == tick
                    {
                        landing_followup_owners.insert(attack.owner_id);
                    }
                }

                // ── Build unified schedule ──────────────────────────────────────────
                let mut schedule: Vec<AiSlot> = Vec::new();

                for p in self.state.players.iter() {
                    // A human gets a slot only while their Council is on; `council_intent` keeps
                    // only the decisions their economy and attack settings cover.
                    let (tier, human) = match ai_tier(p.player_type, p.is_ai_controlled) {
                        Some(tier) => (tier, false),
                        None if self.council_enabled() && self.eras.council_active(p.id) => {
                            (profile::AiTier::Ghost, true)
                        }
                        None => continue,
                    };
                    if !p.alive || self.campaign_halted_ids.contains(&p.id) {
                        continue;
                    }
                    // Council military checks and spending have independent rhythms, both staged
                    // by player id.
                    if human {
                        let Some(cards) = self.eras.player(p.id) else {
                            continue;
                        };
                        let do_attack = (crate::era::council_attack_turn(
                            tick,
                            p.id,
                            cards.council_military_ticks(),
                        ) || landing_followup_owners.contains(&p.id))
                            && self.eras.council_acts(p.id);
                        let do_structures = crate::era::council_gold_turn(
                            tick,
                            p.id,
                            cards.council_gold_ticks(),
                        ) && self.state.config.buildings_enabled
                            && self.council_enabled()
                            && self.eras.council_builds(p.id)
                            && p.gold > 0.0;
                        if !do_attack && !do_structures {
                            continue;
                        }
                        let is_under_attack = do_attack && self.ai_is_under_attack(p.id).0;
                        // Every active attack posture may answer an incoming troop attack after the
                        // Ghost brain's deterministic retaliation delay.
                        let ghost_retaliation = (do_attack
                            && (cards.council_attack() != crate::era::CouncilAttack::Off
                                || cards.council_defense_enabled()))
                            .then(|| self.ghost_retaliation_for(p.id, tick).0)
                            .flatten();
                        let mut profile = ai_profile_for(
                            &self.state.config.ai,
                            tier,
                            self.state.config.bot_difficulty,
                        )
                        .with_iq(crate::era::COUNCIL_IQ);
                        if self.eras.council_rank(p.id, crate::era::Skill::HuntTribes) >= 2 {
                            // Hunt tribes rank 2 commits earlier and keeps less at home.
                            profile.trigger_ratio *= 0.7;
                            profile.reserve_ratio *= 0.7;
                        }
                        schedule.push(AiSlot {
                            bot_id: p.id,
                            tier,
                            do_attack,
                            do_structures,
                            is_under_attack,
                            ghost_retaliation,
                            profile,
                        });
                        continue;
                    }
                    let bot_id = p.id;
                    let iq = p.iq;
                    // Ghosts and nations play to their own IQ; tribes keep their fixed posture.
                    let iq_scaled = tier != profile::AiTier::Tribe;
                    let profile = ai_profile_for(
                        &self.state.config.ai,
                        tier,
                        self.state.config.bot_difficulty,
                    );
                    let profile = if iq_scaled {
                        profile.with_iq(iq)
                    } else {
                        profile
                    };

                    // Unified metronomic scheduler for Nations, Tribes, AND ghost
                    // (is_ai_controlled) Humans. Tier is resolved once by
                    // `ai_tier(player_type, is_ai_controlled)` — the single source of
                    // truth. IQ (assigned per-tier at spawn) drives cadence; RNG is
                    // WyRand(seed, bot_id, interval) → lockstep-safe across clients.
                    let policy = profile::AiBehaviorPolicy::for_tier(tier);
                    let (is_under_attack, ghost_retaliation, _attack_entries_examined) =
                        if policy.uses_retaliation_ai {
                            let (retaliation, examined) = self.ghost_retaliation_for(bot_id, tick);
                            (retaliation.is_some(), retaliation, examined)
                        } else {
                            let (under_attack, examined) = self.ai_is_under_attack(bot_id);
                            (under_attack, None, examined)
                        };
                    let reacts_to_attack = iq >= 100 && is_under_attack;

                    let window = think_window_ticks(&self.state.config.ai, tier, reacts_to_attack);
                    let (min_interval, max_interval) = if iq_scaled && !reacts_to_attack {
                        profile::iq_think_window(window, iq)
                    } else {
                        window
                    };

                    let mut sched_rng = WyRand::new(
                        self.state
                            .seed
                            .wrapping_add(bot_id as u64)
                            .wrapping_add(min_interval),
                    );
                    let interval = sched_rng
                        .next_int(min_interval as i32, max_interval as i32 + 1)
                        .max(1) as u64;
                    let offset = sched_rng.next_int(0, interval as i32) as u64;

                    let phase = tick % interval;
                    let scheduled_attack = phase == offset;
                    let retaliation_due =
                        ghost_retaliation.is_some_and(|retaliation| retaliation.is_ready_at(tick));
                    let landing_due = tier != profile::AiTier::Tribe
                        && landing_followup_owners.contains(&bot_id);
                    // A campaign ally answers on a fixed beat, not on its random think rhythm.
                    let campaign_reply_due = self.campaign_alliance_reply_due(bot_id);
                    let do_attack =
                        scheduled_attack || retaliation_due || landing_due || campaign_reply_due;

                    let do_structures = !self.campaign_structures_held(bot_id)
                        && if iq >= 100 {
                            let one_third = (offset + interval / 3) % interval;
                            let two_thirds = (offset + (interval * 2) / 3) % interval;
                            scheduled_attack || phase == one_third || phase == two_thirds
                        } else {
                            scheduled_attack
                        };

                    let cheapest_gold = cheapest_gold_cost(&self.state.config);
                    let can_build = do_structures && p.gold >= cheapest_gold;
                    if !do_attack && !can_build {
                        continue; // Nothing to do this tick for this entity
                    }

                    schedule.push(AiSlot {
                        bot_id,
                        tier,
                        do_attack,
                        do_structures: can_build,
                        is_under_attack,
                        ghost_retaliation,
                        profile,
                    });
                }

                Some(self.cap_ai_schedule(schedule))
            }
        });
        prof.schedule_us = sched_us;
        let Some(schedule) = schedule_opt else {
            return prof;
        };

        // Personality emotes (Ghosts/Nations) run on their own per-bot cadence, independent
        // of the combat/build schedule and even when no bot acts this tick.
        let (emotes_us, _) = measure_ai!(self.ai_emote_personality_pass());
        prof.emotes_us = emotes_us;

        if schedule.is_empty() {
            return prof;
        }

        // ── Refresh shared building/boat counts once for this AI update ────
        let any_structures = schedule.iter().any(|slot| slot.do_structures);
        let any_attacks = schedule.iter().any(|slot| slot.do_attack);
        let mut alive_warships_by_player: Vec<bool> = Vec::new();
        let mut owned_warships_by_player: Vec<u32> = Vec::new();
        let mut queued_warships_by_player: Vec<u32> = Vec::new();
        let (cache_refresh_us, _) = measure_ai!({
            if any_structures {
                self.refresh_building_grid();
            }
            if any_structures || any_attacks {
                self.refresh_building_counts_only();
                self.refresh_ai_building_cache();
            }
            let num_lookup = self.state.player_lookup.len();
            let map_w = self.state.map.width;
            if any_structures && map_w > 0 {
                for slot in &schedule {
                    if !slot.do_structures {
                        continue;
                    }
                    self.ensure_owner_city_district_counts(slot.bot_id, map_w);
                }
            }
            if any_structures || any_attacks {
                let mut shared = std::mem::take(&mut self.ai_building_cache);
                shared.populated = true;
                if any_structures {
                    shared.alive_homes.clear();
                    for p in &self.state.players {
                        if p.alive
                            && let Some((hx, hy)) = p.home
                        {
                            shared.alive_homes.push((p.id, hx, hy));
                        }
                    }
                }
                if any_attacks {
                    for slot_vec in &mut shared.warships_by_owner {
                        slot_vec.clear();
                    }
                    if shared.warships_by_owner.len() < num_lookup {
                        shared.warships_by_owner.resize_with(num_lookup, Vec::new);
                    } else {
                        shared.warships_by_owner.truncate(num_lookup);
                    }
                    for list in shared.prey_by_comp.values_mut() {
                        list.clear();
                    }
                    for list in shared.enemy_warships_by_comp.values_mut() {
                        list.clear();
                    }
                    for list in shared.incoming_transports_by_target.values_mut() {
                        list.clear();
                    }
                    shared.warships_count_by_owner.clear();
                    shared.warships_count_by_owner.resize(num_lookup, 0);
                    for slot_vec in &mut shared.active_transports_by_owner {
                        slot_vec.clear();
                    }
                    if shared.active_transports_by_owner.len() < num_lookup {
                        shared
                            .active_transports_by_owner
                            .resize_with(num_lookup, Vec::new);
                    } else {
                        shared.active_transports_by_owner.truncate(num_lookup);
                    }

                    queued_warships_by_player.resize(num_lookup, 0);
                    for (&bid, state) in &self.building_productions {
                        let queued = state.warship_queue_len() as u32;
                        if queued > 0
                            && let Ok(idx) = self.buildings.binary_search_by_key(&bid, |b| b.id)
                        {
                            let pid = usize::from(self.buildings[idx].owner_id);
                            if pid < num_lookup {
                                queued_warships_by_player[pid] =
                                    queued_warships_by_player[pid].saturating_add(queued);
                            }
                        }
                    }

                    self.refresh_bot_naval_slots_used();
                    self.bot_naval_cursors
                        .resize(num_lookup, Default::default());

                    alive_warships_by_player.resize(num_lookup, false);
                    owned_warships_by_player.resize(num_lookup, 0);
                    for (fleet_idx, fleet) in self.fleets.iter().enumerate() {
                        if fleet.unit_type == crate::game::UnitType::Warship {
                            let pid = usize::from(fleet.owner_id);
                            if pid < num_lookup {
                                owned_warships_by_player[pid] =
                                    owned_warships_by_player[pid].saturating_add(1);
                                if fleet.troops > 0.0 {
                                    alive_warships_by_player[pid] = true;
                                    shared.warships_by_owner[pid].push(fleet_idx);
                                    shared.warships_count_by_owner[pid] =
                                        shared.warships_count_by_owner[pid].saturating_add(1);
                                    let is_docked = fleet.warship.as_ref().is_some_and(|w| {
                                        w.mode == crate::warp_fleet::WarshipMode::Docked
                                    });
                                    if !is_docked {
                                        let comp = self.water.component_of(fleet.current_tile);
                                        if comp != 0 {
                                            shared
                                                .enemy_warships_by_comp
                                                .entry(comp)
                                                .or_default()
                                                .push((fleet.id, fleet.owner_id, fleet.current_tile));
                                        }
                                    }
                                }
                            }
                        } else if fleet.troops > 0.0
                            && matches!(
                                fleet.unit_type,
                                crate::game::UnitType::TradeShip
                                    | crate::game::UnitType::TransportShip
                            )
                        {
                            let comp = self.water.component_of(fleet.current_tile);
                            if comp != 0 {
                                shared.prey_by_comp.entry(comp).or_default().push((
                                    fleet.id,
                                    fleet.owner_id,
                                    fleet.current_tile,
                                    fleet.unit_type == crate::game::UnitType::TransportShip,
                                ));
                            }
                            if fleet.unit_type == crate::game::UnitType::TransportShip
                                && !fleet.retreating
                            {
                                let pid = usize::from(fleet.owner_id);
                                if pid < num_lookup {
                                    shared.active_transports_by_owner[pid]
                                        .push((fleet.target_owner, comp));
                                }
                                if fleet.target_owner != 0 && comp != 0 {
                                    shared
                                        .incoming_transports_by_target
                                        .entry(fleet.target_owner)
                                        .or_default()
                                        .push((
                                            fleet.id,
                                            fleet.owner_id,
                                            fleet.current_tile,
                                            comp,
                                        ));
                                }
                            }
                        }
                    }
                }
                self.ai_building_cache = shared;
            }
        });
        prof.cache_refresh_us = cache_refresh_us;

        let shared = std::mem::take(&mut self.ai_building_cache);

        // ── Process capped scheduled bots ───────────────────────────────────
        let (diplomacy_index_us, diplomacy_index) =
            measure_ai!(any_attacks.then(|| self.build_ai_diplomacy_index()));
        prof.diplomacy_index_us = diplomacy_index_us;
        let mut decisions: Vec<BotDecision> = Vec::new();

        for slot in &schedule {
            let bot_id = slot.bot_id;

            let (bot_iq, is_council) = {
                let Some(player) = self.state.player(bot_id) else {
                    continue;
                };
                if ai_tier(player.player_type, player.is_ai_controlled).is_none() {
                    (crate::era::COUNCIL_IQ, true)
                } else {
                    (player.iq, false)
                }
            };
            prof.slots_total = prof.slots_total.saturating_add(1);
            if is_council {
                prof.slots_council = prof.slots_council.saturating_add(1);
            } else {
                match slot.tier {
                    profile::AiTier::Ghost => prof.slots_ghost = prof.slots_ghost.saturating_add(1),
                    profile::AiTier::Nation => {
                        prof.slots_nation = prof.slots_nation.saturating_add(1)
                    }
                    profile::AiTier::Tribe => prof.slots_tribe = prof.slots_tribe.saturating_add(1),
                }
            }

            // Smarter AIs act for half the cost. Below IQ 100 a send costs more than the
            // 500-point cap, so those bots never send troops or gold.
            let (attack_cost, build_cost, alliance_cost, send_cost) = if bot_iq >= 100 {
                (5.0, 5.0, 5.0, 5.0)
            } else {
                (10.0, 10.0, 10.0, 999.0)
            };

            let mut blocked_sea_lane: Option<BlockedSeaLane> = None;
            if slot.do_attack {
                let (dip_us, (neighbor_players, has_neutral)) = measure_ai!({
                    let (neighbor_players, has_neutral) = self.nation_scan_neighbors(bot_id);

                    self.nation_run_diplomacy_for_slot_indexed(
                        (bot_id, bot_iq),
                        (alliance_cost, send_cost),
                        &neighbor_players,
                        has_neutral,
                        slot.is_under_attack,
                        diplomacy_index.as_ref(),
                        &mut decisions,
                    );
                    (neighbor_players, has_neutral)
                });
                if is_council {
                    prof.council_combat_us = prof.council_combat_us.saturating_add(dip_us);
                } else {
                    prof.bot_diplomacy_us = prof.bot_diplomacy_us.saturating_add(dip_us);
                }

                let (bld_us, _) = measure_ai!(self.nation_run_structure_build_for_slot(
                    slot,
                    bot_id,
                    bot_iq,
                    build_cost,
                    &shared,
                    &mut decisions,
                ));
                if is_council {
                    prof.council_build_us = prof.council_build_us.saturating_add(bld_us);
                } else {
                    prof.bot_build_us = prof.bot_build_us.saturating_add(bld_us);
                }

                let (cmb_us, lane_blocker) = measure_ai!(self.nation_run_combat_for_slot_with_shared(
                    slot,
                    (bot_id, bot_iq),
                    (attack_cost, alliance_cost),
                    &neighbor_players,
                    has_neutral,
                    Some(&shared),
                    &mut decisions,
                ));
                blocked_sea_lane = lane_blocker;
                if is_council {
                    prof.council_combat_us = prof.council_combat_us.saturating_add(cmb_us);
                } else {
                    prof.bot_combat_us = prof.bot_combat_us.saturating_add(cmb_us);
                }

                self.placement_scratch.neighbor_scratch = neighbor_players;
            } else {
                let (bld_us, _) = measure_ai!(self.nation_run_structure_build_for_slot(
                    slot,
                    bot_id,
                    bot_iq,
                    build_cost,
                    &shared,
                    &mut decisions,
                ));
                if is_council {
                    prof.council_build_us = prof.council_build_us.saturating_add(bld_us);
                } else {
                    prof.bot_build_us = prof.bot_build_us.saturating_add(bld_us);
                }
            }

            let (flt_us, _) = measure_ai!({
                let is_pro = slot.is_pro(
                    bot_iq,
                    self.state.config.bot_difficulty,
                    self.state.config.ranked_1v1,
                );
                let ghost_warships_allowed = if slot.tier == profile::AiTier::Ghost
                    && !self.state.config.ranked_1v1
                    && self
                        .state
                        .player(bot_id)
                        .is_some_and(|player| player.is_ai_controlled)
                    && self.campaign_relations.get(&bot_id).is_none()
                {
                    crate::era::CouncilAttack::for_ghost(self.state.seed, bot_id)
                        != crate::era::CouncilAttack::Passive
                        || blocked_sea_lane.is_some()
                        || shared.incoming_transports_by_target.contains_key(&bot_id)
                } else {
                    true
                };
                if slot.do_attack
                    && ghost_warships_allowed
                    && (is_pro
                        || (!self.legacy_building_rules && slot.tier != profile::AiTier::Tribe))
                {
                    let pid = usize::from(bot_id);
                    let owned_warships = owned_warships_by_player.get(pid).copied().unwrap_or(0);
                    let queued_warships = queued_warships_by_player.get(pid).copied().unwrap_or(0);
                    let used_slots = self.bot_naval_slots_used.get(pid).copied().unwrap_or(0);
                    self.pro_fleet_decisions_with_lane(
                        bot_id,
                        is_pro,
                        bot_iq,
                        owned_warships,
                        queued_warships,
                        used_slots,
                        blocked_sea_lane,
                        &shared,
                        &mut decisions,
                    );
                } else if slot.do_attack
                    && ghost_warships_allowed
                    && (self.legacy_building_rules
                        || !structures::has_pending_build(&decisions, bot_id))
                    && !alive_warships_by_player
                        .get(usize::from(bot_id))
                        .copied()
                        .unwrap_or(false)
                    && self.state.player(bot_id).is_some_and(|player| {
                        let pid = usize::from(bot_id);
                        let owned_warships =
                            owned_warships_by_player.get(pid).copied().unwrap_or(0);
                        let queued_warships =
                            queued_warships_by_player.get(pid).copied().unwrap_or(0);
                        let cost = if self.legacy_building_rules {
                            crate::game::UnitType::Warship
                                .gold_cost_with_owned_count_for_leader(
                                    owned_warships,
                                    player.leader,
                                )
                        } else {
                            crate::building::city_arsenal_cost_gold(
                                crate::game::CityArsenalKind::Warship,
                                owned_warships.saturating_add(queued_warships),
                                player.leader,
                                &player.era_bonus,
                                &self.state.config,
                            )
                        };
                        let used_slots = self.bot_naval_slots_used.get(pid).copied().unwrap_or(0);
                        let cap = crate::building::cost::player_fleet_capacity_from_port_slots(
                            self.building_aggregates
                                .get(pid)
                                .map_or(0, |agg| agg.port_fleet_slots),
                        );
                        player.gold >= cost && used_slots.saturating_add(queued_warships) < cap
                    })
                    && self.campaign_allows_action(crate::campaign::CampaignAction::Warship)
                {
                    if !self.legacy_building_rules {
                        if let Some(port_id) = self.ai_warship_port_id(bot_id, &shared) {
                            decisions.push(BotDecision {
                                bot_id,
                                kind: profile::BotDecisionKind::Build,
                                intent: crate::protocol::GameplayIntent::BuildingProduction {
                                    building_id: port_id,
                                    kind: crate::game::CityArsenalKind::Warship,
                                },
                            });
                        }
                    } else if let Some(target_tile) = self.ai_warship_patrol_target(bot_id) {
                        decisions.push(BotDecision {
                            bot_id,
                            kind: profile::BotDecisionKind::Build,
                            intent: crate::protocol::GameplayIntent::BuildShip {
                                target_tile,
                                kind: crate::game::UnitType::Warship,
                            },
                        });
                    }
                }
            });
            prof.bot_fleets_us = prof.bot_fleets_us.saturating_add(flt_us);
        }

        self.ai_building_cache = shared;

        let (apply_us, applied_count) = measure_ai!({
            // Only combat and fleets go through the Council intent filter. Its construction
            // already ran in priority order against the live gold and the indexed sites.
            decisions.retain(|d| {
                self.state.player(d.bot_id).is_none_or(|p| {
                    ai_tier(p.player_type, p.is_ai_controlled).is_some()
                        || self.council_allows_intent(d.bot_id, &d.intent)
                })
            });

            // ── Apply decisions deterministically ───────────────────────────────
            decisions.sort_by_key(|d| (d.bot_id, d.kind));
            #[cfg(test)]
            {
                self.test_last_ai_intents = decisions
                    .iter()
                    .map(|d| StampedIntent {
                        player_id: d.bot_id,
                        intent: d.intent.clone(),
                    })
                    .collect();
            }
            let count = decisions.len() as u32;
            for (intent_index, d) in decisions.into_iter().enumerate() {
                // Personality action hooks (attack/betrayal Threat) at the single launch point.
                self.ai_emote_on_action(d.bot_id, &d.intent);
                let fleet = match &d.intent {
                    crate::protocol::GameplayIntent::LaunchFleet {
                        target_tile,
                        troops,
                    } => Some((*target_tile, *troops)),
                    _ => None,
                };
                let route =
                    fleet.and_then(|(target_tile, _)| self.take_bot_route(d.bot_id, target_tile));
                let stamped = StampedIntent {
                    player_id: d.bot_id,
                    intent: d.intent,
                };
                if let Some(route) = route {
                    self.apply_stamped_intent_with_fleet_route(&stamped, route, intent_index as u32);
                } else {
                    self.apply_stamped_intent(&stamped, intent_index as u32);
                }
            }
            count
        });
        prof.apply_intents_us = apply_us;
        prof.decisions_applied = applied_count;
        prof
    }

    fn ai_warship_port_id(&self, owner_id: u16, shared: &AiTickShared) -> Option<u64> {
        let mut fallback: Option<u64> = None;
        let owner_indices = shared
            .buildings_by_owner
            .get(usize::from(owner_id))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for port in owner_indices
            .iter()
            .filter_map(|&idx| self.buildings.get(idx))
            .filter(|port| {
                port.owner_id == owner_id
                    && port.kind == crate::game::BuildingKind::Port
                    && port.active_level() >= 1
                    && self
                        .building_productions
                        .get(&port.id)
                        .is_none_or(|state| !state.is_building())
            })
        {
            let Some(spawn_tile) = crate::warp_fleet::coastal_warship_spawn_tile(
                &self.state.map,
                &self.water,
                port.tile_idx,
            ) else {
                continue;
            };
            let spawn_component = self.water.component_of(spawn_tile);
            let touches_enemy_fleet = self.fleets.iter().any(|fleet| {
                fleet.troops > 0.0
                    && fleet.owner_id != owner_id
                    && self.naval_target_allowed(owner_id, fleet.owner_id)
                    && self.water.component_of(fleet.current_tile) == spawn_component
            });
            if touches_enemy_fleet {
                return Some(port.id);
            }
            if fallback.is_none() {
                fallback = Some(port.id);
            }
        }
        fallback
    }

    fn ai_warship_patrol_target(&self, owner_id: u16) -> Option<u32> {
        if self.state.map.width == 0 {
            return None;
        }
        let mut connected_components = std::collections::HashSet::new();
        let mut first_shore: Option<u32> = None;
        for port in self.buildings.iter().filter(|port| {
            port.owner_id == owner_id
                && port.kind == crate::game::BuildingKind::Port
                && port.active_level() >= 1
        }) {
            crate::building::for_each_structure_coastal_water_tile(
                &self.state.map,
                crate::game::BuildingKind::Port,
                port.tile_idx,
                |tile| {
                    let component = self.water.component_of(tile);
                    if component != 0 {
                        connected_components.insert(component);
                        first_shore = Some(first_shore.map_or(tile, |cur| cur.min(tile)));
                    }
                },
            );
        }
        self.fleets
            .iter()
            .filter(|fleet| {
                fleet.troops > 0.0
                    && fleet.owner_id != owner_id
                    && self.naval_target_allowed(owner_id, fleet.owner_id)
                    && connected_components.contains(&self.water.component_of(fleet.current_tile))
            })
            .min_by_key(|fleet| {
                let priority = match fleet.unit_type {
                    crate::game::UnitType::TransportShip => 0,
                    crate::game::UnitType::Warship => 1,
                    crate::game::UnitType::TradeShip => 2,
                };
                (priority, fleet.id)
            })
            .map(|fleet| fleet.current_tile)
            .or(first_shore)
    }

    /// Bounds AI work per tick. Bots under attack or retaliating go first; the
    /// rest are served round-robin by bot id, so every bot gets its turn.
    fn cap_ai_schedule(&mut self, schedule: Vec<AiSlot>) -> Vec<AiSlot> {
        // Players' own Councils are never throttled by the bot cap.
        let (mut kept, bots): (Vec<AiSlot>, Vec<AiSlot>) = schedule.into_iter().partition(|slot| {
            self.state
                .player(slot.bot_id)
                .is_some_and(|p| ai_tier(p.player_type, p.is_ai_controlled).is_none())
        });
        kept.extend(self.cap_bot_schedule(bots));
        kept.sort_unstable_by_key(|s| s.bot_id);
        kept
    }

    fn cap_bot_schedule(&mut self, mut schedule: Vec<AiSlot>) -> Vec<AiSlot> {
        schedule.sort_unstable_by_key(|s| s.bot_id);
        let n = schedule.len();
        if n <= AI_MAX_SLOTS_PER_TICK {
            return schedule;
        }
        let start = schedule.partition_point(|s| s.bot_id < self.ai_schedule_cursor) % n;
        let mut picked = vec![false; n];
        let mut count = 0usize;
        for offset in 0..n {
            if count >= AI_MAX_SLOTS_PER_TICK {
                break;
            }
            let idx = (start + offset) % n;
            let slot = &schedule[idx];
            if slot.is_under_attack || slot.ghost_retaliation.is_some() {
                picked[idx] = true;
                count += 1;
            }
        }
        for offset in 0..n {
            if count >= AI_MAX_SLOTS_PER_TICK {
                break;
            }
            let idx = (start + offset) % n;
            if !picked[idx] {
                picked[idx] = true;
                count += 1;
                self.ai_schedule_cursor = schedule[idx].bot_id.wrapping_add(1);
            }
        }
        let mut i = 0;
        schedule.retain(|_| {
            let keep = picked[i];
            i += 1;
            keep
        });
        schedule
    }

    pub(crate) fn record_building_inserted_in_ai_cache(
        &mut self,
        pos: usize,
        b: crate::building::Building,
    ) {
        if self.ai_building_cache_dirty {
            return;
        }
        let num_lookup = self.state.player_lookup.len();
        let map_w = self.state.map.width;
        let pid = usize::from(b.owner_id);
        let cache = &mut self.ai_building_cache;
        if !cache.populated
            || pos != self.buildings.len().saturating_sub(1)
            || cache.building_count.saturating_add(1) != self.buildings.len()
            || cache.map_w != map_w
            || cache.legacy != self.legacy_building_rules
            || cache.buildings_by_owner.len() != num_lookup
            || cache.cities_by_owner.len() != num_lookup
            || cache.owner_fps.len() != num_lookup
            || cache.owner_counts_fp.len() != num_lookup
            || pid >= num_lookup
        {
            self.ai_building_cache_dirty = true;
            return;
        }
        cache.buildings_by_owner[pid].push(pos);
        if b.kind == crate::game::BuildingKind::City && !cache.city_owners.contains(&b.owner_id) {
            cache.city_owners.push(b.owner_id);
        }
        if let Some(anchor) = crate::building::CityAnchor::from_building(&b, map_w) {
            upsert_city_anchor_sorted(&mut cache.all_cities, anchor);
            upsert_city_anchor_sorted(&mut cache.cities_by_owner[pid], anchor);
        }
        if is_nuke_ready_building(&b, cache.legacy) && !cache.silo_owners.contains(&b.owner_id) {
            cache.silo_owners.push(b.owner_id);
        }
        cache.owner_fps[pid] = ai_cache_nonzero_fp(ai_cache_mix_fp(cache.owner_fps[pid], b.id));
        cache.owner_counts_fp[pid] = 0;
        cache.building_count = self.buildings.len();
    }

    pub(crate) fn record_building_owner_changed_in_ai_cache(
        &mut self,
        pos: usize,
        b: crate::building::Building,
        old_owner: u16,
    ) {
        if self.ai_building_cache_dirty {
            return;
        }
        let num_lookup = self.state.player_lookup.len();
        let map_w = self.state.map.width;
        let old_pid = usize::from(old_owner);
        let new_pid = usize::from(b.owner_id);
        if !self.ai_cache_layout_ready(pos, old_pid) || new_pid >= num_lookup {
            self.ai_building_cache_dirty = true;
            return;
        }
        let legacy = self.legacy_building_rules;
        {
            let cache = &mut self.ai_building_cache;
            if let Ok(rm_idx) = cache.buildings_by_owner[old_pid].binary_search(&pos) {
                cache.buildings_by_owner[old_pid].remove(rm_idx);
            }
            if let Err(ins_idx) = cache.buildings_by_owner[new_pid].binary_search(&pos) {
                cache.buildings_by_owner[new_pid].insert(ins_idx, pos);
            }
            if b.kind == crate::game::BuildingKind::City {
                if let Some(pos_city) = cache.cities_by_owner[old_pid]
                    .iter()
                    .position(|c| c.id == b.id)
                {
                    cache.cities_by_owner[old_pid].remove(pos_city);
                }
                if !cache.city_owners.contains(&b.owner_id) {
                    cache.city_owners.push(b.owner_id);
                }
                if let Some(anchor) = crate::building::CityAnchor::from_building(&b, map_w) {
                    upsert_city_anchor_sorted(&mut cache.all_cities, anchor);
                    upsert_city_anchor_sorted(&mut cache.cities_by_owner[new_pid], anchor);
                } else if let Some(pos_city) = cache.all_cities.iter().position(|c| c.id == b.id) {
                    cache.all_cities.remove(pos_city);
                }
            }
        }
        if b.kind == crate::game::BuildingKind::City {
            let old_still_has_city = self.ai_building_cache.buildings_by_owner[old_pid]
                .iter()
                .any(|&idx| {
                    self.buildings
                        .get(idx)
                        .is_some_and(|ob| ob.kind == crate::game::BuildingKind::City)
                });
            if !old_still_has_city {
                self.ai_building_cache
                    .city_owners
                    .retain(|&id| id != old_owner);
            }
        }
        if b.kind == crate::game::BuildingKind::MilitaryCamp
            || (legacy && b.kind == crate::game::BuildingKind::MissileSilo)
        {
            self.sync_owner_silo_in_ai_cache(b.owner_id, new_pid, legacy);
            self.sync_owner_silo_in_ai_cache(old_owner, old_pid, legacy);
        }
        let cache = &mut self.ai_building_cache;
        let delta = b.id ^ (u64::from(b.owner_id) << 32) ^ (u64::from(b.level) << 8);
        cache.owner_fps[old_pid] =
            ai_cache_nonzero_fp(ai_cache_mix_fp(cache.owner_fps[old_pid], delta));
        cache.owner_fps[new_pid] =
            ai_cache_nonzero_fp(ai_cache_mix_fp(cache.owner_fps[new_pid], delta));
        cache.owner_counts_fp[old_pid] = 0;
        cache.owner_counts_fp[new_pid] = 0;
        cache.global_fp = 0;
    }

    pub(crate) fn record_building_updated_in_ai_cache(
        &mut self,
        pos: usize,
        b: crate::building::Building,
    ) {
        if self.ai_building_cache_dirty {
            return;
        }
        let map_w = self.state.map.width;
        let pid = usize::from(b.owner_id);
        if !self.ai_cache_layout_ready(pos, pid) {
            self.ai_building_cache_dirty = true;
            return;
        }
        let legacy = self.legacy_building_rules;
        {
            let cache = &mut self.ai_building_cache;
            if b.kind == crate::game::BuildingKind::City && !cache.city_owners.contains(&b.owner_id)
            {
                cache.city_owners.push(b.owner_id);
            }
            if let Some(anchor) = crate::building::CityAnchor::from_building(&b, map_w) {
                upsert_city_anchor_sorted(&mut cache.all_cities, anchor);
                upsert_city_anchor_sorted(&mut cache.cities_by_owner[pid], anchor);
            }
        }
        if b.kind == crate::game::BuildingKind::MilitaryCamp
            || (legacy && b.kind == crate::game::BuildingKind::MissileSilo)
        {
            self.sync_owner_silo_in_ai_cache(b.owner_id, pid, legacy);
        }
        let cache = &mut self.ai_building_cache;
        let delta = b.id ^ (u64::from(b.level) << 8) ^ (u64::from(b.under_construction) << 16);
        cache.owner_fps[pid] = ai_cache_nonzero_fp(ai_cache_mix_fp(cache.owner_fps[pid], delta));
        cache.owner_counts_fp[pid] = 0;
        cache.global_fp = 0;
    }

    fn ai_cache_layout_ready(&self, pos: usize, pid: usize) -> bool {
        let num_lookup = self.state.player_lookup.len();
        let map_w = self.state.map.width;
        let cache = &self.ai_building_cache;
        cache.populated
            && pos < self.buildings.len()
            && cache.building_count == self.buildings.len()
            && cache.map_w == map_w
            && cache.legacy == self.legacy_building_rules
            && cache.buildings_by_owner.len() == num_lookup
            && cache.cities_by_owner.len() == num_lookup
            && cache.owner_fps.len() == num_lookup
            && cache.owner_counts_fp.len() == num_lookup
            && pid < num_lookup
    }

    fn sync_owner_silo_in_ai_cache(&mut self, owner_id: u16, pid: usize, legacy: bool) {
        let has_silo = self.ai_building_cache.buildings_by_owner[pid]
            .iter()
            .any(|&idx| {
                self.buildings
                    .get(idx)
                    .is_some_and(|b| is_nuke_ready_building(b, legacy))
            });
        let silo_owners = &mut self.ai_building_cache.silo_owners;
        if has_silo {
            if !silo_owners.contains(&owner_id) {
                silo_owners.push(owner_id);
            }
        } else {
            silo_owners.retain(|&id| id != owner_id);
        }
    }

    pub(crate) fn refresh_ai_building_cache(&mut self) {
        let num_lookup = self.state.player_lookup.len();
        let map_w = self.state.map.width;
        let cfg = &self.state.config;
        let cfg_fp = ai_cache_mix_fp(
            u64::from(cfg.city_base_radius),
            u64::from(cfg.city_radius_per_level),
        );
        let legacy = self.legacy_building_rules;
        let cache = &mut self.ai_building_cache;
        let same_layout = cache.populated
            && cache.map_w == map_w
            && cache.cfg_fp == cfg_fp
            && cache.legacy == legacy
            && cache.buildings_by_owner.len() == num_lookup
            && cache.cities_by_owner.len() == num_lookup
            && cache.city_district_counts_by_owner.len() == num_lookup
            && cache.building_covering_level_by_owner.len() == num_lookup
            && cache.owner_fps.len() == num_lookup
            && cache.owner_counts_fp.len() == num_lookup;
        if same_layout && !self.ai_building_cache_dirty && cache.building_count == self.buildings.len()
        {
            return;
        }
        let owners = self.state.map.owner_states();
        let buildings = &self.buildings;

        cache.next_owner_fps.resize(num_lookup, AI_CACHE_FP_INIT);
        cache.next_owner_fps.fill(AI_CACHE_FP_INIT);

        let mut global_fp = AI_CACHE_FP_INIT;
        global_fp = ai_cache_mix_fp(global_fp, buildings.len() as u64);
        global_fp = ai_cache_mix_fp(global_fp, u64::from(map_w));
        global_fp = ai_cache_mix_fp(global_fp, num_lookup as u64);
        global_fp = ai_cache_mix_fp(global_fp, cfg_fp);
        global_fp = ai_cache_mix_fp(global_fp, u64::from(legacy));

        for b in buildings {
            let tile_owner = owners
                .get(b.tile_idx as usize)
                .map_or(0, |raw| raw & crate::map::GameMap::PLAYER_ID_MASK);
            let packed_meta = (u64::from(b.owner_id) << 32)
                | (u64::from(b.kind as u8) << 16)
                | (u64::from(b.level) << 8)
                | u64::from(b.under_construction);
            let b_fp = ai_cache_mix_fp(
                ai_cache_mix_fp(ai_cache_mix_fp(b.id, packed_meta), u64::from(b.tile_idx)),
                u64::from(tile_owner),
            );
            global_fp = ai_cache_mix_fp(global_fp, b_fp);
            let pid = usize::from(b.owner_id);
            if let Some(slot) = cache.next_owner_fps.get_mut(pid) {
                *slot = ai_cache_mix_fp(*slot, b_fp);
            }
        }
        let global_fp = ai_cache_nonzero_fp(global_fp);

        if same_layout && cache.global_fp == global_fp {
            cache.building_count = buildings.len();
            self.ai_building_cache_dirty = false;
            return;
        }

        let invalidate_all_counts =
            !cache.populated || cache.map_w != map_w || cache.cfg_fp != cfg_fp;

        cache.silo_owners.clear();
        cache.city_owners.clear();
        cache.all_cities.clear();
        for v in &mut cache.buildings_by_owner {
            v.clear();
        }
        cache.buildings_by_owner.resize_with(num_lookup, Vec::new);
        for v in &mut cache.cities_by_owner {
            v.clear();
        }
        cache.cities_by_owner.resize_with(num_lookup, Vec::new);
        cache
            .city_district_counts_by_owner
            .resize_with(num_lookup, Vec::new);
        cache
            .building_covering_level_by_owner
            .resize_with(num_lookup, Vec::new);
        cache.owner_fps.resize(num_lookup, 0);
        cache.owner_counts_fp.resize(num_lookup, 0);

        if invalidate_all_counts {
            cache.owner_counts_fp.fill(0);
        }
        for pid in 0..num_lookup {
            let next_fp = ai_cache_nonzero_fp(cache.next_owner_fps[pid]);
            if cache.owner_fps[pid] != next_fp {
                cache.owner_fps[pid] = next_fp;
                cache.owner_counts_fp[pid] = 0;
            }
        }

        let mut seen_silo = crate::fast_hash::FxHashSet::default();
        let mut seen_city = crate::fast_hash::FxHashSet::default();
        for (idx, b) in buildings.iter().enumerate() {
            let pid = usize::from(b.owner_id);
            if pid < num_lookup {
                cache.buildings_by_owner[pid].push(idx);
            }
            if let Some(anchor) = crate::building::CityAnchor::from_building(b, map_w) {
                cache.all_cities.push(anchor);
                if pid < num_lookup {
                    cache.cities_by_owner[pid].push(anchor);
                }
            }
            let is_nuke_ready = !b.under_construction
                && ((b.kind == crate::game::BuildingKind::MilitaryCamp
                    && b.active_level() >= crate::game::BuildingKind::STRATEGIC_LEVEL)
                    || (legacy
                        && b.kind == crate::game::BuildingKind::MissileSilo
                        && b.active_level() > 0));
            if is_nuke_ready && seen_silo.insert(b.owner_id) {
                cache.silo_owners.push(b.owner_id);
            } else if b.kind == crate::game::BuildingKind::City && seen_city.insert(b.owner_id) {
                cache.city_owners.push(b.owner_id);
            }
        }

        cache.global_fp = global_fp;
        cache.map_w = map_w;
        cache.cfg_fp = cfg_fp;
        cache.legacy = legacy;
        cache.building_count = buildings.len();
        cache.populated = true;
        self.ai_building_cache_dirty = false;
    }

    pub(crate) fn ensure_owner_city_district_counts(&mut self, bot_id: u16, map_w: u32) {
        let pid = usize::from(bot_id);
        let cache = &self.ai_building_cache;
        if pid >= cache.owner_fps.len() || pid >= cache.owner_counts_fp.len() {
            return;
        }
        let fp = cache.owner_fps[pid];
        if fp != 0 && cache.owner_counts_fp[pid] == fp {
            return;
        }
        let mut shared = std::mem::take(&mut self.ai_building_cache);
        self.populate_city_district_counts_for_owner(&mut shared, bot_id, map_w);
        if pid < shared.owner_counts_fp.len() {
            shared.owner_counts_fp[pid] = fp;
        }
        self.ai_building_cache = shared;
    }

    fn populate_city_district_counts_for_owner(
        &self,
        shared: &mut AiTickShared,
        bot_id: u16,
        map_w: u32,
    ) {
        let pid = usize::from(bot_id);
        let Some(owned_cities) = shared.cities_by_owner.get(pid) else {
            return;
        };
        let owner_indices = shared
            .buildings_by_owner
            .get(pid)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if owned_cities.is_empty() {
            if let Some(slot) = shared.building_covering_level_by_owner.get_mut(pid) {
                slot.resize(owner_indices.len(), 0);
            }
            return;
        }
        let mut counts = vec![[0u16; crate::game::BUILDING_KIND_COUNT]; owned_cities.len()];
        let mut covering = vec![0u8; owner_indices.len()];
        let mut active_cities: Vec<(u32, u32, u32, u64, u8, usize, u64)> = Vec::new();
        let mut max_r = 0u32;
        for (orig_ci, &city) in owned_cities.iter().enumerate() {
            if city.active_level < 1 {
                continue;
            }
            let r =
                crate::building::city_construction_radius(city.active_level, &self.state.config);
            max_r = max_r.max(r);
            active_cities.push((
                city.x,
                city.y,
                r,
                u64::from(r) * u64::from(r),
                city.active_level,
                orig_ci,
                city.id,
            ));
        }
        if active_cities.is_empty() {
            shared.city_district_counts_by_owner[pid] = counts;
            shared.building_covering_level_by_owner[pid] = covering;
            return;
        }
        active_cities.sort_unstable_by_key(|c| c.0);
        let owners = self.state.map.owner_states();
        for (local_i, &b_idx) in owner_indices.iter().enumerate() {
            let b = self.buildings[b_idx];
            if !b.kind.is_non_city() {
                continue;
            }
            let tile_owner = owners
                .get(b.tile_idx as usize)
                .map_or(0, |raw| raw & crate::map::GameMap::PLAYER_ID_MASK);
            let owner_matches = tile_owner == bot_id;
            let bx = b.tile_idx % map_w;
            let by = b.tile_idx / map_w;
            let kind_idx = b.kind as usize;
            let x_limit = bx.saturating_add(max_r);
            let start = active_cities.partition_point(|c| c.0 < bx.saturating_sub(max_r));
            let mut best_owner: Option<(u64, std::cmp::Reverse<u8>, u64, usize, u8)> = None;
            for &(cx, cy, r, r_sq, active_level, orig_ci, city_id) in &active_cities[start..] {
                if cx > x_limit {
                    break;
                }
                if cx.saturating_add(r) < bx || by.abs_diff(cy) > r {
                    continue;
                }
                let dx = u64::from(bx.abs_diff(cx));
                let dy = u64::from(by.abs_diff(cy));
                let dist_sq = dx * dx + dy * dy;
                if dist_sq <= r_sq {
                    let key = (dist_sq, std::cmp::Reverse(active_level), city_id);
                    if best_owner.is_none_or(|(bd, bl, bid, _, _)| key < (bd, bl, bid)) {
                        best_owner = Some((
                            dist_sq,
                            std::cmp::Reverse(active_level),
                            city_id,
                            orig_ci,
                            active_level,
                        ));
                    }
                }
            }
            if let Some((_, _, _, orig_ci, best_level)) = best_owner {
                if owner_matches {
                    counts[orig_ci][kind_idx] = counts[orig_ci][kind_idx].saturating_add(1);
                }
                covering[local_i] = best_level;
            }
        }
        shared.city_district_counts_by_owner[pid] = counts;
        shared.building_covering_level_by_owner[pid] = covering;
    }

    /// Fallback snapshot for unit tests invoking `nation_run_structure_build_for_slot` directly.
    pub(super) fn build_single_structure_shared(&mut self, bot_id: u16) -> AiTickShared {
        self.refresh_building_grid();
        self.refresh_building_aggregates();
        let num_lookup = self.state.player_lookup.len();
        let map_w = self.state.map.width;
        let mut shared = AiTickShared {
            populated: true,
            silo_owners: Vec::new(),
            city_owners: Vec::new(),
            alive_homes: Vec::new(),
            prey_by_comp: Default::default(),
            buildings_by_owner: vec![Vec::new(); num_lookup],
            all_cities: Vec::new(),
            cities_by_owner: vec![Vec::new(); num_lookup],
            city_district_counts_by_owner: vec![Vec::new(); num_lookup],
            building_covering_level_by_owner: vec![Vec::new(); num_lookup],
            warships_by_owner: Vec::new(),
            ..Default::default()
        };
        let mut seen_silo = std::collections::HashSet::new();
        let mut seen_city = std::collections::HashSet::new();
        for (idx, b) in self.buildings.iter().enumerate() {
            let pid = usize::from(b.owner_id);
            if pid < num_lookup {
                shared.buildings_by_owner[pid].push(idx);
            }
            if let Some(anchor) = crate::building::CityAnchor::from_building(b, map_w) {
                shared.all_cities.push(anchor);
                if pid < num_lookup {
                    shared.cities_by_owner[pid].push(anchor);
                }
            }
            let is_nuke_ready = !b.under_construction
                && ((b.kind == crate::game::BuildingKind::MilitaryCamp
                    && b.active_level() >= crate::game::BuildingKind::STRATEGIC_LEVEL)
                    || (self.legacy_building_rules
                        && b.kind == crate::game::BuildingKind::MissileSilo
                        && b.active_level() > 0));
            if is_nuke_ready && seen_silo.insert(b.owner_id) {
                shared.silo_owners.push(b.owner_id);
            } else if b.kind == crate::game::BuildingKind::City && seen_city.insert(b.owner_id) {
                shared.city_owners.push(b.owner_id);
            }
        }
        if map_w > 0 {
            self.populate_city_district_counts_for_owner(&mut shared, bot_id, map_w);
        }
        for p in &self.state.players {
            if p.alive
                && let Some((hx, hy)) = p.home
            {
                shared.alive_homes.push((p.id, hx, hy));
            }
        }
        shared
    }
}

fn is_nuke_ready_building(b: &crate::building::Building, legacy: bool) -> bool {
    !b.under_construction
        && ((b.kind == crate::game::BuildingKind::MilitaryCamp
            && b.active_level() >= crate::game::BuildingKind::STRATEGIC_LEVEL)
            || (legacy
                && b.kind == crate::game::BuildingKind::MissileSilo
                && b.active_level() > 0))
}

fn upsert_city_anchor_sorted(
    vec: &mut Vec<crate::building::CityAnchor>,
    anchor: crate::building::CityAnchor,
) {
    let idx = vec.partition_point(|c| c.id < anchor.id);
    if vec.get(idx).is_some_and(|c| c.id == anchor.id) {
        vec[idx] = anchor;
    } else {
        vec.insert(idx, anchor);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "bot_lab.rs"]
mod bot_lab;
