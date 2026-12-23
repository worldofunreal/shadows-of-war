use crate::diplomacy::maybe_betray_for_attack;
use crate::engine::SowEngine;
use crate::game::{BuildingKind, NukeKind};
use crate::protocol::{AttackIntent, GameplayIntent};
use crate::rng::NextIntExt;
use std::collections::{BTreeSet, HashMap};
use wyrand::WyRand;

use super::profile::{AiSlot, AiTier, BotDecision, BotDecisionKind, GhostRetaliation};

const GHOST_RETALIATION_DELAY_SALT: u64 = 0x4752_4459_0000_0001;
const GHOST_RETALIATION_FORCE_SALT: u64 = 0x4752_4643_0000_0002;
const BOT_NAVAL_CANDIDATE_BUDGET: usize = 256;
const BOT_NAVAL_LOCAL_BUDGET: usize = 192;
const BOT_NAVAL_LOCAL_RADIUS: u32 = 220;
const BOT_NAVAL_CHANCE_SALT: u64 = 0x4E41_5641_4C00_0003;
const BOT_NAVAL_SOURCE_SALT: u64 = 0x4E41_5653_5243_0001;
const VANILLA_TRIBE_TARGET_SALT: u64 = 0x5452_4942_455F_0001;
const HUMAN_ATTACK_GRACE_MS: f64 = 120_000.0;
// A Passive posture keeps 15% of its standing troops home when it hits a tribe.
const PASSIVE_TRIBE_ATTACK_CAP: f64 = 0.85;

struct NavalDecisionContext<'a> {
    attacks_players: bool,
    campaign_target: Option<u16>,
    defender_target: Option<u16>,
    land_neighbors: &'a [u16],
    has_land_move: bool,
    has_neutral: bool,
    force_naval: bool,
    has_hostile_neighbors: bool,
    ghost_tribe_bypass: bool,
    vanilla_tribe: bool,
}

struct BotSurroundings {
    borders_actor: bool,
    open: bool,
    bots: BTreeSet<u16>,
}

#[inline]
fn ghost_attack_rng(seed: u64, ghost_id: u16, attack_id: u64, salt: u64) -> WyRand {
    let ghost_key = u64::from(ghost_id).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let attack_key = attack_id.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    WyRand::new(seed ^ ghost_key ^ attack_key ^ salt)
}

pub(super) fn retaliation_delay_ticks_for_tier(
    ai: &crate::game_config::AiTuning,
    tier: AiTier,
    seed: u64,
    actor_id: u16,
    attack_id: u64,
) -> u64 {
    let (min, max) = super::structures::think_window_ticks(ai, tier, true);
    let mut rng = ghost_attack_rng(seed, actor_id, attack_id, GHOST_RETALIATION_DELAY_SALT);
    rng.next_int(min as i32, max as i32 + 1) as u64
}

#[cfg(test)]
pub(super) fn ghost_retaliation_delay_ticks(
    ai: &crate::game_config::AiTuning,
    seed: u64,
    ghost_id: u16,
    attack_id: u64,
) -> u64 {
    retaliation_delay_ticks_for_tier(ai, AiTier::Ghost, seed, ghost_id, attack_id)
}

pub(super) fn ranked_ghost_retaliation_delay_ticks(
    seed: u64,
    ghost_id: u16,
    attack_id: u64,
    iq: u32,
) -> u64 {
    let skill_gap = 180 - iq.clamp(60, 180);
    let min_delay = 1 + u64::from(skill_gap * 2 / 120);
    let max_delay = 3 + u64::from(skill_gap * 9 / 120);
    let mut rng = ghost_attack_rng(seed, ghost_id, attack_id, GHOST_RETALIATION_DELAY_SALT);
    let roll = rng.next_int(0, 100) as u64;
    min_delay + roll * (max_delay - min_delay + 1) / 100
}

pub(super) fn ghost_retaliation_send_troops(
    seed: u64,
    ghost_id: u16,
    retaliation: GhostRetaliation,
    troops: f64,
    max_troops: f64,
    reserve_ratio: f64,
) -> f64 {
    let mut rng = ghost_attack_rng(
        seed,
        ghost_id,
        retaliation.attack_id,
        GHOST_RETALIATION_FORCE_SALT,
    );
    let force_ratio = rng.next_int(75, 126) as f64 / 100.0;
    let defensive_reserve = (max_troops * reserve_ratio * 0.5).max(0.0);
    let available = (troops - defensive_reserve).max(0.0);
    (retaliation.incoming_troops.max(0.0) * force_ratio).min(available)
}

#[inline]
fn is_real_human(player: &crate::player::Player) -> bool {
    player.is_human() && !player.is_ai_controlled
}

#[inline]
fn vanilla_tribe_reluctant_target(player: &crate::player::Player) -> bool {
    is_real_human(player)
        || player.player_type == crate::player::PlayerType::Nation
        || (player.player_type == crate::player::PlayerType::Human && player.is_ai_controlled)
}

#[inline]
fn vanilla_tribe_skips_target(
    seed: u64,
    tribe_id: u16,
    target_id: u16,
    tick: u64,
    chance: i32,
) -> bool {
    let mut rng = WyRand::new(
        seed ^ u64::from(tribe_id).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ u64::from(target_id).wrapping_mul(0xD6E8_FEB8_6659_FD93)
            ^ tick.wrapping_mul(0xA076_1D64_78BD_642F)
            ^ VANILLA_TRIBE_TARGET_SALT,
    );
    rng.next_int(0, 100) < chance
}

#[inline]
fn human_betrayal_allowed(
    allows_human_betrayal: bool,
    relation: Option<crate::protocol::CampaignRelation>,
) -> bool {
    match relation {
        Some(_) => false,
        None => allows_human_betrayal,
    }
}

#[inline]
fn campaign_attacks_players(
    relation: Option<crate::protocol::CampaignRelation>,
    campaign_override: Option<bool>,
    profile_default: bool,
) -> bool {
    match relation {
        Some(crate::protocol::CampaignRelation::Enemy) => campaign_override.unwrap_or(true),
        Some(
            crate::protocol::CampaignRelation::Allied | crate::protocol::CampaignRelation::Neutral,
        ) => false,
        None => profile_default,
    }
}

impl SowEngine {
    /// O(1) zero-allocation prize & defense estimate from pre-aggregated buildings.
    #[inline(always)]
    fn ai_capturable_structure_prize(&self, target_id: u16) -> (f64, u32) {
        let Some(agg) = self.building_aggregates.get(usize::from(target_id)) else {
            return (0.0, 0);
        };
        let prize = 45.0 * f64::from(agg.count_city)
            + 25.0 * f64::from(agg.city_levels)
            + 35.0 * f64::from(agg.count_trading_post)
            + 20.0 * f64::from(agg.trading_post_levels)
            + 30.0 * f64::from(agg.count_port)
            + 15.0 * f64::from(agg.port_levels)
            + 20.0 * f64::from(agg.count_military_camp)
            + 10.0 * f64::from(agg.military_camp_levels);
        (prize, agg.tower_levels)
    }

    /// O(1) zero-allocation prey score: prioritizes high tile+building yield per
    /// effective defending troop, tribes as map food, and depleted/disconnected targets.
    #[inline(always)]
    fn ai_target_prey_score(&self, attacker_troops: f64, target_id: u16) -> f64 {
        let Some(target) = self.state.player(target_id) else {
            return -1.0;
        };
        let (prize_tiles, tower_levels) = self.ai_capturable_structure_prize(target_id);
        let target_troops = target.troops.max(0.0);
        let effective_troops = target_troops.max(25.0) * (1.0 + 0.15 * f64::from(tower_levels));
        let base_yield = (f64::from(target.tile_count.max(1)) + prize_tiles) / effective_troops;
        let depletion = (1.0 - (target_troops / target.max_troops.max(1.0))).clamp(0.0, 1.0);
        let mut mult = 1.0 + depletion;
        if target.player_type == crate::player::PlayerType::Bot {
            mult *= 2.25;
        } else if prize_tiles == 0.0 || target_troops > attacker_troops * 0.65 {
            mult *= 0.25;
        }
        if target.disconnected {
            mult *= 1.35;
        }
        base_yield * mult
    }

    pub(crate) fn naval_target_allowed(&self, attacker_id: u16, target_id: u16) -> bool {
        if attacker_id == target_id {
            return false;
        }
        let respect_human_attack_grace = !self.state.player(attacker_id).is_some_and(is_real_human);
        self.ai_target_allowed_with_grace(attacker_id, target_id, None, respect_human_attack_grace)
            && !self.players_friendly(attacker_id, target_id)
            && self
                .state
                .player(target_id)
                .is_some_and(|player| player.alive)
    }

    fn human_attack_grace_elapsed(&self) -> bool {
        let tick_rate_ms =
            if self.state.config.tick_rate_ms.is_finite() && self.state.config.tick_rate_ms > 0.0 {
                self.state.config.tick_rate_ms
            } else {
                100.0
            };
        let playing_start_tick = if self.state.config.random_spawn {
            0
        } else {
            crate::game::deployment_phase_end_tick(tick_rate_ms)
        };
        let elapsed_ticks = self.state.tick.saturating_sub(playing_start_tick);
        (elapsed_ticks as f64 * f64::from(tick_rate_ms)) >= HUMAN_ATTACK_GRACE_MS
    }

    fn is_attacked_by(&self, defender_id: u16, attacker_id: u16) -> bool {
        self.ai_attack_index
            .get(defender_id as usize)
            .is_some_and(|indices| {
                indices.iter().any(|&attack_index| {
                    self.attacks.get(attack_index).is_some_and(|attack| {
                        attack.owner_id == attacker_id
                            && attack.target_owner == defender_id
                            && !attack.retreating
                    })
                })
            })
    }

    /// Real humans are protected during the opening grace period, except in
    /// Co-op and while disconnected. Campaign relations remain the
    /// authority for scripted factions, and retaliation is always eligible.
    fn ai_target_allowed(
        &self,
        attacker_id: u16,
        target_id: u16,
        defender_target: Option<u16>,
    ) -> bool {
        self.ai_target_allowed_with_grace(attacker_id, target_id, defender_target, true)
    }

    fn ai_target_allowed_with_grace(
        &self,
        attacker_id: u16,
        target_id: u16,
        defender_target: Option<u16>,
        respect_human_attack_grace: bool,
    ) -> bool {
        if defender_target == Some(target_id) || self.is_attacked_by(attacker_id, target_id) {
            return true;
        }
        let Some(target) = self.state.player(target_id) else {
            return false;
        };
        if !is_real_human(target) {
            return true;
        }

        if self.campaign_relations.contains_key(&attacker_id) {
            let relation = self.campaign_relations.get(&attacker_id).copied();
            let override_attack = self.campaign_can_attack_player.get(&attacker_id).copied();
            return campaign_attacks_players(relation, override_attack, true);
        }

        (crate::game_config::is_coop_game_mode(&self.state.config.game_mode)
            && self
                .state
                .player(attacker_id)
                .is_some_and(|attacker| attacker.player_type == crate::player::PlayerType::Nation))
            || target.disconnected
            || !respect_human_attack_grace
            || self.human_attack_grace_elapsed()
    }

    pub(super) fn ghost_retaliation_for(
        &self,
        ghost_id: u16,
        tick: u64,
    ) -> (Option<GhostRetaliation>, u64) {
        let Some(defender) = self.state.player(ghost_id) else {
            return (None, 0);
        };
        let tier = super::profile::ai_tier(defender.player_type, defender.is_ai_controlled)
            .unwrap_or(AiTier::Ghost);
        let Some(inbound_attacks) = self.ai_attack_index.get(ghost_id as usize) else {
            return (None, 0);
        };
        let mut largest_ready: Option<GhostRetaliation> = None;
        let mut largest_waiting: Option<GhostRetaliation> = None;

        for &attack_index in inbound_attacks {
            let Some(attack) = self.attacks.get(attack_index) else {
                continue;
            };
            if attack.target_owner != ghost_id || attack.owner_id == ghost_id || attack.retreating {
                continue;
            }
            let Some(attacker) = self.state.player(attack.owner_id) else {
                continue;
            };
            let is_friendly = defender.alliances.contains(&attack.owner_id)
                || (defender.team.is_some() && defender.team == attacker.team);
            if !attacker.alive || is_friendly {
                continue;
            }
            let already_counterattacking = self
                .ai_attack_index
                .get(attack.owner_id as usize)
                .is_some_and(|outgoing_attacks| {
                    outgoing_attacks.iter().any(|&outgoing_index| {
                        self.attacks.get(outgoing_index).is_some_and(|outgoing| {
                            outgoing.owner_id == ghost_id
                                && outgoing.target_owner == attack.owner_id
                                && !outgoing.retreating
                        })
                    })
                });
            if already_counterattacking {
                continue;
            }

            let delay = if self.state.config.ranked_1v1 {
                ranked_ghost_retaliation_delay_ticks(
                    self.state.seed,
                    ghost_id,
                    attack.id,
                    defender.iq,
                )
            } else {
                retaliation_delay_ticks_for_tier(
                    &self.state.config.ai,
                    tier,
                    self.state.seed,
                    ghost_id,
                    attack.id,
                )
            };
            let retaliation = GhostRetaliation {
                attack_id: attack.id,
                attacker_id: attack.owner_id,
                incoming_troops: attack.troops,
                ready_tick: attack.created_tick.saturating_add(delay),
            };
            let chosen = if retaliation.is_ready_at(tick) {
                &mut largest_ready
            } else {
                &mut largest_waiting
            };
            if chosen.is_none_or(|current| retaliation.incoming_troops > current.incoming_troops) {
                *chosen = Some(retaliation);
            }
        }

        let retaliation = largest_ready.or(largest_waiting);
        (retaliation, 0)
    }

    fn nation_launch_campaign_assault_fleet(
        &mut self,
        bot_id: u16,
        target_id: u16,
        troops: f64,
        decisions: &mut Vec<BotDecision>,
    ) -> bool {
        if !self.campaign_allows_action(crate::campaign::CampaignAction::TransportFleet) {
            return false;
        }
        use crate::warp_fleet::resolve_fleet_route;

        if troops < self.state.config.attack_cost_neutral {
            return false;
        }
        let routed_target = {
            let Some(target) = self.state.player(target_id) else {
                return false;
            };
            if !target.alive || target.border_tiles.is_empty() {
                return false;
            }
            let start = self.state.tick.wrapping_add(bot_id as u64) as u32;
            let Some(target_tile) = target.border_tiles.first_one_from(start) else {
                return false;
            };
            let border_tiles = &self.state.player(bot_id).unwrap().border_tiles;
            #[cfg(test)]
            {
                self.bot_work.naval_routes_calculated += 1;
            }
            let route = resolve_fleet_route(
                &self.state.map,
                &self.water,
                &mut self.path_scratch,
                bot_id,
                (target_id, target_tile),
                border_tiles,
                Some(&target.border_tiles),
            );
            route.ok().map(|route| (target_tile, route))
        };
        let Some((target_tile, route)) = routed_target else {
            return false;
        };
        self.cache_bot_route(bot_id, target_tile, route);
        decisions.push(BotDecision {
            bot_id,
            kind: BotDecisionKind::Attack,
            intent: GameplayIntent::LaunchFleet {
                target_tile,
                troops: Some(troops),
            },
        });
        true
    }

    fn scan_bot_surroundings(
        &self,
        actor_id: u16,
        bot_id: u16,
        closed_only: bool,
        within: Option<&BTreeSet<u16>>,
    ) -> Option<BotSurroundings> {
        let map = &self.state.map;
        let bot = self.state.player(bot_id)?;
        if map.width == 0 {
            return None;
        }
        let mut result = BotSurroundings {
            borders_actor: false,
            open: false,
            bots: BTreeSet::new(),
        };
        let mut gave_up = false;
        for (x, y) in bot.border_coords(map.width) {
            if gave_up {
                break;
            }
            if x == 0
                || y == 0
                || x + 1 == map.width
                || y + 1 == map.height
                || map.terrain[map.ref_id(x, y)].is_shoreline()
            {
                result.open = true;
                gave_up = closed_only;
                continue;
            }
            map.for_each_neighbor4(x, y, |nx, ny| {
                if gave_up {
                    return;
                }
                let owner_id = map.owner_id(nx, ny);
                if owner_id == bot_id {
                    return;
                }
                if owner_id == actor_id {
                    result.borders_actor = true;
                    return;
                }
                let attackable_bot = self.state.player(owner_id).is_some_and(|owner| {
                    owner.player_type == crate::player::PlayerType::Bot
                        && !self.players_friendly(actor_id, owner_id)
                });
                if !attackable_bot {
                    result.open = true;
                    gave_up = closed_only;
                } else if within.is_some_and(|within| !within.contains(&owner_id)) {
                    gave_up = true;
                } else {
                    result.bots.insert(owner_id);
                }
            });
        }
        (!gave_up).then_some(result)
    }

    pub(crate) fn players_friendly(&self, first_id: u16, second_id: u16) -> bool {
        let (Some(first), Some(second)) =
            (self.state.player(first_id), self.state.player(second_id))
        else {
            return false;
        };
        first.alliances.contains(&second_id)
            || second.alliances.contains(&first_id)
            || (first.team.is_some() && first.team == second.team)
    }

    fn bot_is_attacked_by(&self, actor_id: u16, target_id: u16) -> bool {
        self.attacks
            .iter()
            .any(|attack| attack.owner_id == actor_id && attack.target_owner == target_id)
    }

    fn bot_has_structures(&self, bot_id: u16) -> bool {
        self.buildings
            .iter()
            .any(|building| building.owner_id == bot_id)
    }

    fn walled_in_bot_targets(&self, actor_id: u16, bots: &[u16]) -> Vec<u16> {
        let no_other_bots = BTreeSet::new();
        bots.iter()
            .copied()
            .filter(|&bot_id| !self.bot_is_attacked_by(actor_id, bot_id))
            .filter(|&bot_id| {
                self.scan_bot_surroundings(actor_id, bot_id, true, Some(&no_other_bots))
                    .is_some_and(|surroundings| surroundings.borders_actor)
            })
            .collect()
    }

    fn plan_bot_attacks(&self, actor_id: u16, bots: &[u16]) -> Vec<u16> {
        let mut region = HashMap::new();
        for &bot_id in bots {
            if let Some(surroundings) = self.scan_bot_surroundings(actor_id, bot_id, false, None) {
                region.insert(bot_id, surroundings);
            }
        }
        let front: Vec<u16> = bots
            .iter()
            .copied()
            .filter(|bot_id| {
                region
                    .get(bot_id)
                    .is_some_and(|surroundings: &BotSurroundings| surroundings.borders_actor)
            })
            .collect();
        let mut behind = BTreeSet::new();
        for &bot_id in &front {
            let others = region
                .get(&bot_id)
                .map(|surroundings| surroundings.bots.iter().copied().collect::<Vec<_>>())
                .unwrap_or_default();
            for other_id in others {
                if region.contains_key(&other_id) || !behind.insert(other_id) {
                    continue;
                }
                if let Some(surroundings) =
                    self.scan_bot_surroundings(actor_id, other_id, true, None)
                {
                    region.insert(other_id, surroundings);
                }
            }
        }

        let mut candidates: Vec<u16> = region
            .iter()
            .filter_map(|(&bot_id, surroundings)| {
                (!surroundings.open
                    && !surroundings.bots.is_empty()
                    && !self.bot_is_attacked_by(actor_id, bot_id)
                    && !self.bot_has_structures(bot_id))
                .then_some(bot_id)
            })
            .collect();
        candidates.sort_by(|a, b| {
            let a_tiles = self.state.player(*a).map_or(0, |player| player.tile_count);
            let b_tiles = self.state.player(*b).map_or(0, |player| player.tile_count);
            b_tiles.cmp(&a_tiles).then_with(|| a.cmp(b))
        });

        let mut kept = BTreeSet::new();
        let mut next_to_kept = BTreeSet::new();
        let mut walled_in = HashMap::<u16, f64>::new();
        for bot_id in candidates {
            if next_to_kept.contains(&bot_id) {
                continue;
            }
            kept.insert(bot_id);
            let surroundings = &region[&bot_id];
            let tile_count = self
                .state
                .player(bot_id)
                .map_or(0, |player| player.tile_count);
            let share = tile_count as f64 / surroundings.bots.len() as f64;
            for &other_id in &surroundings.bots {
                next_to_kept.insert(other_id);
                *walled_in.entry(other_id).or_default() += share;
            }
        }

        let value = |bot_id: u16| {
            let player = self.state.player(bot_id);
            let tiles = player.map_or(0, |player| player.tile_count) as f64;
            let troops = player.map_or(0.0, |player| player.troops).max(1.0);
            (tiles + walled_in.get(&bot_id).copied().unwrap_or(0.0)) / troops
        };
        let mut targets: Vec<u16> = bots
            .iter()
            .copied()
            .filter(|bot_id| {
                let Some(surroundings) = region.get(bot_id) else {
                    return false;
                };
                let walled = surroundings.borders_actor
                    && !surroundings.open
                    && surroundings.bots.is_empty();
                !kept.contains(bot_id) && !walled
            })
            .collect();
        targets.sort_by(|a, b| value(*b).total_cmp(&value(*a)).then_with(|| a.cmp(b)));
        if !targets.iter().any(|bot_id| {
            region
                .get(bot_id)
                .is_some_and(|surroundings| surroundings.borders_actor)
        }) {
            let mut fallback: Vec<u16> = front
                .into_iter()
                .filter(|bot_id| kept.contains(bot_id))
                .collect();
            fallback.sort_by(|a, b| value(*b).total_cmp(&value(*a)).then_with(|| a.cmp(b)));
            targets.extend(fallback);
        }
        targets
    }

    pub(super) fn nation_bot_attack_order(&self, actor_id: u16, targets: &[u16]) -> Vec<u16> {
        let mut bots: Vec<u16> = targets
            .iter()
            .copied()
            .filter(|target_id| {
                self.state
                    .player(*target_id)
                    .is_some_and(|player| player.player_type == crate::player::PlayerType::Bot)
            })
            .collect();
        if bots.is_empty() {
            return bots;
        }
        if self.state.config.bot_difficulty == crate::game_config::BotDifficulty::Terminator {
            bots = self.plan_bot_attacks(actor_id, &bots);
        } else {
            bots.sort_by(|a, b| {
                let density = |id| {
                    self.state.player(id).map_or(f64::INFINITY, |player| {
                        player.troops.max(0.0) / f64::from(player.tile_count.max(1))
                    })
                };
                density(*a).total_cmp(&density(*b)).then_with(|| a.cmp(b))
            });
        }
        bots.sort_by(|a, b| {
            self.bot_has_structures(*b)
                .cmp(&self.bot_has_structures(*a))
        });
        bots
    }

    #[cfg(test)]
    pub(super) fn nation_run_combat_for_slot(
        &mut self,
        slot: &AiSlot,
        bot: (u16, u32),
        costs: (f64, f64),
        neighbor_players: &[u16],
        has_neutral: bool,
        decisions: &mut Vec<BotDecision>,
    ) {
        let _ = self.nation_run_combat_for_slot_with_shared(
            slot,
            bot,
            costs,
            neighbor_players,
            has_neutral,
            None,
            decisions,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn nation_run_combat_for_slot_with_shared(
        &mut self,
        slot: &AiSlot,
        bot: (u16, u32),
        costs: (f64, f64),
        neighbor_players: &[u16],
        has_neutral: bool,
        shared: Option<&super::AiTickShared>,
        decisions: &mut Vec<BotDecision>,
    ) -> Option<super::BlockedSeaLane> {
        let mut blocked_sea_lane: Option<super::BlockedSeaLane> = None;
        let (bot_id, bot_iq) = bot;
        let (attack_cost, alliance_cost) = costs;
        let policy = slot.policy();
        let campaign_relation = self.campaign_relations.get(&bot_id).copied();
        let vanilla_tribe = slot.tier == AiTier::Tribe
            && self.state.config.bot_difficulty == crate::game_config::BotDifficulty::Vanilla
            && campaign_relation.is_none();
        let attacks_players = campaign_attacks_players(
            campaign_relation,
            self.campaign_can_attack_player.get(&bot_id).copied(),
            slot.profile.attacks_players,
        );
        let assault_controls_attacks = self
            .campaign_assault
            .as_ref()
            .is_some_and(|assault| assault.attacker_ids.contains(&bot_id));
        let attack_style = self.state.player(bot_id).and_then(|player| {
            (slot.tier == AiTier::Ghost
                && player.player_type == crate::player::PlayerType::Human
                && (!player.is_ai_controlled || !self.state.config.ranked_1v1)
                && campaign_relation.is_none())
            .then(|| {
                if player.is_ai_controlled {
                    crate::era::CouncilAttack::for_ghost(self.state.seed, bot_id)
                } else {
                    self.eras.player(bot_id).map_or(
                        crate::era::CouncilAttack::Off,
                        |cards| cards.council_attack(),
                    )
                }
            })
        });
        let council_nuke_retaliation = self.state.player(bot_id).is_some_and(|player| {
            slot.tier == AiTier::Ghost
                && player.player_type == crate::player::PlayerType::Human
                && (player.is_ai_controlled
                    || self.eras.player(bot_id).is_some_and(|cards| {
                        cards.council_nukes_enabled()
                    }))
        });
        let nuke_retaliation_target = council_nuke_retaliation
            .then(|| self.recent_nuke_attacker_for(bot_id))
            .flatten();
        // ── Attack logic (both Bots and Nations) ────────────────────
        if slot.do_attack {
            let campaign_target = if assault_controls_attacks {
                None
            } else if let Some(assault) = &self.campaign_assault {
                assault.focus_targets.get(&bot_id).copied()
            } else {
                self.campaign_assault_targets
                    .get(&bot_id)
                    .and_then(|targets| {
                        (!targets.is_empty()).then(|| {
                            let index = (self.state.tick.wrapping_add(u64::from(bot_id))
                                % targets.len() as u64)
                                as usize;
                            targets[index]
                        })
                    })
            };
            let ready_retaliation = (!assault_controls_attacks)
                .then_some(slot.ghost_retaliation)
                .flatten()
                .filter(|retaliation| retaliation.is_ready_at(self.state.tick));
            let mut campaign_route_attempted = false;
            if let Some(target_id) = campaign_target
                && ready_retaliation.is_none()
            {
                let can_pursue = self.state.player(target_id).is_some_and(|target| {
                    target.alive
                        && !self.state.player(bot_id).is_some_and(|attacker| {
                            attacker.alliances.contains(&target_id)
                                || (attacker.team.is_some() && attacker.team == target.team)
                        })
                });
                if can_pursue {
                    if neighbor_players.contains(&target_id) {
                        let available = self
                            .state
                            .player(bot_id)
                            .map_or(0.0, |player| player.troops);
                        if available >= self.state.config.attack_cost_neutral {
                            if let Some(attacker) = self.state.player_mut(bot_id) {
                                attacker.iq_points = (attacker.iq_points - attack_cost).max(0.0);
                            }
                            decisions.push(BotDecision {
                                bot_id,
                                kind: BotDecisionKind::Attack,
                                intent: GameplayIntent::Attack(AttackIntent {
                                    target_owner: target_id,
                                    troops: Some(available),
                                    target_tile: None,
                                }),
                            });
                        }
                        return None;
                    }
                    let available = self
                        .state
                        .player(bot_id)
                        .map_or(0.0, |player| player.troops);
                    campaign_route_attempted = available >= self.state.config.attack_cost_neutral;
                    if self.nation_launch_campaign_assault_fleet(
                        bot_id, target_id, available, decisions,
                    ) {
                        if let Some(attacker) = self.state.player_mut(bot_id) {
                            attacker.iq_points = (attacker.iq_points - attack_cost).max(0.0);
                        }
                        return None;
                    }
                }
            }
            // War still spends iq_points (clamped at zero below); growth and
            // defense never freeze for lack of budget.
            {
                let mut betray_then_attack: Option<u16> = None;
                if !assault_controls_attacks
                    && attack_style
                        .is_none_or(|style| style == crate::era::CouncilAttack::Aggressive)
                    && !(self.state.config.tutorial
                        && self.state.player(bot_id).is_some_and(|p| {
                            p.player_type == crate::player::PlayerType::Human
                                && !p.is_ai_controlled
                        }))
                {
                    let tick = self.current_tick_u32();
                    let betray_cd = self.alliance_betray_cooldown_until.get(&bot_id).copied();
                    let bordering_count = neighbor_players.len();
                    let allied_on_border: Vec<u16> = {
                        let p_me = self.state.player(bot_id).unwrap();
                        p_me.alliances
                            .iter()
                            .copied()
                            .filter(|id| neighbor_players.contains(id))
                            .collect()
                    };
                    for ally_id in allied_on_border {
                        let should_betray = {
                            let p_me = self.state.player(bot_id).unwrap();
                            let Some(p_ally) = self.state.player(ally_id) else {
                                continue;
                            };
                            if is_real_human(p_ally)
                                && !self.ai_target_allowed(bot_id, ally_id, None)
                            {
                                continue;
                            }
                            if p_ally.is_human()
                                && !human_betrayal_allowed(
                                    policy.betrays_human_allies,
                                    campaign_relation,
                                )
                            {
                                continue;
                            }
                            let mut rng = WyRand::new(
                                self.state
                                    .seed
                                    .wrapping_add(bot_id as u64)
                                    .wrapping_add(ally_id as u64)
                                    .wrapping_add(tick as u64),
                            );
                            maybe_betray_for_attack(
                                p_me,
                                p_ally,
                                bordering_count,
                                tick,
                                betray_cd,
                                &mut rng,
                            )
                        };
                        if should_betray {
                            betray_then_attack = Some(ally_id);
                            break;
                        }
                    }
                    if let Some(ally_id) = betray_then_attack {
                        if let Some(p_me) = self.state.player_mut(bot_id)
                            && p_me.iq_points >= alliance_cost
                        {
                            p_me.iq_points -= alliance_cost;
                        }
                        decisions.push(BotDecision {
                            bot_id,
                            kind: BotDecisionKind::Build,
                            intent: GameplayIntent::BreakAlliance {
                                target_player: ally_id,
                            },
                        });
                    }
                }

                let vanilla_tribe_defense = vanilla_tribe;
                let defensive_player_attackers = if campaign_relation
                    == Some(crate::protocol::CampaignRelation::Neutral)
                    || (vanilla_tribe_defense && slot.is_under_attack)
                {
                    let mut attackers = std::collections::HashSet::new();
                    if let (Some(defender), Some(inbound_attacks)) = (
                        self.state.player(bot_id),
                        self.ai_attack_index.get(bot_id as usize),
                    ) {
                        for &attack_index in inbound_attacks {
                            let Some(attack) = self.attacks.get(attack_index) else {
                                continue;
                            };
                            if attack.target_owner != bot_id || attack.retreating {
                                continue;
                            }
                            let Some(attacker) = self.state.player(attack.owner_id) else {
                                continue;
                            };
                            if !attacker.alive
                                || (campaign_relation
                                    == Some(crate::protocol::CampaignRelation::Neutral)
                                    && !neighbor_players.contains(&attack.owner_id))
                            {
                                continue;
                            }
                            let is_friendly = defender.alliances.contains(&attack.owner_id)
                                || (defender.team.is_some() && defender.team == attacker.team);
                            if !is_friendly && (vanilla_tribe_defense || is_real_human(attacker)) {
                                attackers.insert(attack.owner_id);
                            }
                        }
                    }
                    attackers
                } else {
                    std::collections::HashSet::new()
                };
                let trigger_ratio = slot.profile.trigger_ratio;
                let reserve_ratio = slot.profile.reserve_ratio;
                let expand_ratio = slot.profile.expand_ratio;
                let refuse_human_chance = slot.profile.refuse_human_chance;

                let (troops, max_troops) = {
                    let player = self.state.player(bot_id).unwrap();
                    (player.troops, player.max_troops)
                };

                // Build candidate targets. Exclude allies AND teammates so a
                // bot never wastes its (rare) action deciding to hit a friend —
                // `apply_attack_intent` would silently block it anyway.
                // Neutral campaign factions target a human only to answer an
                // attack already launched against them.
                let mut targets: Vec<u16> = if assault_controls_attacks {
                    Vec::new()
                } else {
                    neighbor_players
                        .iter()
                        .copied()
                        .filter(|&id| {
                            if policy.uses_retaliation_ai
                                && slot.ghost_retaliation.is_some_and(|retaliation| {
                                    id == retaliation.attacker_id
                                        && !retaliation.is_ready_at(self.state.tick)
                                })
                            {
                                return false;
                            }
                            if ready_retaliation
                                .is_none_or(|retaliation| id != retaliation.attacker_id)
                                && let Some(target_id) = campaign_target
                                && (!neighbor_players.contains(&target_id) || id != target_id)
                            {
                                return false;
                            }
                            let human_target_allowed =
                                self.state.player(id).is_some_and(is_real_human)
                                    && (defensive_player_attackers.contains(&id)
                                        || nuke_retaliation_target == Some(id)
                                        || ready_retaliation.is_some_and(|retaliation| {
                                            retaliation.attacker_id == id
                                                && retaliation.is_ready_at(self.state.tick)
                                        })
                                        || self.ai_target_allowed(bot_id, id, None));
                            let is_tribe_target = id == 0
                                || self.state.player(id).is_some_and(|target| {
                                    target.player_type == crate::player::PlayerType::Bot
                                });
                            if self.state.player(id).is_some_and(is_real_human)
                                && !human_target_allowed
                            {
                                return false;
                            }
                            if betray_then_attack == Some(id) {
                                return true;
                            }
                            if let Some(p_me) = self.state.player(bot_id) {
                                let is_ally = p_me.alliances.contains(&id);
                                let is_teammate = p_me.team.is_some()
                                    && p_me.team == self.state.player(id).and_then(|t| t.team);
                                if is_ally || is_teammate {
                                    return false;
                                }
                                let is_defensive_target = defensive_player_attackers.contains(&id)
                                    || nuke_retaliation_target == Some(id)
                                    || ready_retaliation.is_some_and(|retaliation| {
                                        retaliation.attacker_id == id
                                            && retaliation.is_ready_at(self.state.tick)
                                    });
                                let ghost_style_allows = match attack_style {
                                    // The player's Council leaves tribes to Balanced; AI
                                    // Ghosts still farm them.
                                    Some(crate::era::CouncilAttack::Passive) => {
                                        is_defensive_target
                                            || is_tribe_target && (id == 0 || p_me.is_ai_controlled)
                                    }
                                    Some(crate::era::CouncilAttack::Balanced) => {
                                        is_tribe_target
                                            || is_defensive_target
                                            || self
                                                .state
                                                .player(bot_id)
                                                .zip(self.state.player(id))
                                                .is_some_and(|(me, them)| {
                                                    them.troops < me.troops * 0.75
                                                        && them.tile_count < me.tile_count
                                                })
                                    }
                                    Some(crate::era::CouncilAttack::Aggressive) | None => true,
                                    Some(crate::era::CouncilAttack::Off) => false,
                                };
                                if !ghost_style_allows {
                                    return false;
                                }
                                if !attacks_players
                                    && let Some(t) = self.state.player(id)
                                    && t.player_type != crate::player::PlayerType::Bot
                                    && !defensive_player_attackers.contains(&id)
                                    && !human_target_allowed
                                {
                                    return false;
                                }
                                true
                            } else {
                                true
                            }
                        })
                        .collect()
                };

                if let Some(retaliation) = ready_retaliation
                    && !targets.contains(&retaliation.attacker_id)
                    && self
                        .state
                        .player(retaliation.attacker_id)
                        .is_some_and(|attacker| {
                            attacker.alive
                                && !self.state.player(bot_id).is_some_and(|defender| {
                                    defender.alliances.contains(&retaliation.attacker_id)
                                        || (defender.team.is_some()
                                            && defender.team == attacker.team)
                                })
                        })
                {
                    targets.push(retaliation.attacker_id);
                }

                let human_council = self.state.player(bot_id).is_some_and(|player| {
                    player.player_type == crate::player::PlayerType::Human
                        && !player.is_ai_controlled
                        && self.eras.player(bot_id).is_some()
                });
                let can_fleet_base = !assault_controls_attacks
                    && (!human_council
                        || attack_style == Some(crate::era::CouncilAttack::Aggressive))
                    && self.campaign_allows_action(crate::campaign::CampaignAction::TransportFleet);
                let council_nukes_enabled = self.eras.player(bot_id).is_some_and(|cards| {
                    cards.council_nukes_enabled()
                        && cards.era() >= crate::era::COUNCIL_NUKE_ERA
                });
                let can_launch_nukes = if human_council {
                    council_nukes_enabled
                } else {
                    policy.launches_nukes
                        && attack_style
                            .is_none_or(|style| style != crate::era::CouncilAttack::Off)
                };
                let has_tribe_target = policy.uses_regional_nation_planning
                    && targets.iter().any(|&target_id| {
                        self.state
                            .player(target_id)
                            .is_some_and(|p| p.player_type == crate::player::PlayerType::Bot)
                    });

                let mut defender_target = nuke_retaliation_target
                    .filter(|target_id| {
                        self.state
                            .player(*target_id)
                            .is_some_and(|target| target.alive)
                    })
                    .or_else(|| {
                        ready_retaliation
                            .filter(|retaliation| targets.contains(&retaliation.attacker_id))
                            .map(|retaliation| retaliation.attacker_id)
                    });
                if !policy.uses_retaliation_ai
                    && (bot_iq >= 100 || !defensive_player_attackers.is_empty())
                {
                    let mut largest_attack = 0.0;
                    let inbound_attacks = self
                        .ai_attack_index
                        .get(bot_id as usize)
                        .map(Vec::as_slice)
                        .unwrap_or(&[]);
                    for &attack_index in inbound_attacks {
                        let Some(att) = self.attacks.get(attack_index) else {
                            continue;
                        };
                        if att.target_owner == bot_id
                            && !att.retreating
                            && (targets.contains(&att.owner_id)
                                || defensive_player_attackers.contains(&att.owner_id))
                            && self
                                .state
                                .player(att.owner_id)
                                .is_some_and(|attacker| attacker.alive)
                            && att.troops > largest_attack
                        {
                            largest_attack = att.troops;
                            defender_target = Some(att.owner_id);
                        }
                    }
                }
                if let Some(defender_id) = defender_target
                    && (defensive_player_attackers.contains(&defender_id)
                        || nuke_retaliation_target == Some(defender_id))
                    && !targets.contains(&defender_id)
                {
                    targets.push(defender_id);
                }

                // Real humans still pass the grace rule; Vanilla tribes can
                // also target other AI tiers after neutral land is exhausted.
                let attackable_targets: Vec<u16> = targets
                    .iter()
                    .copied()
                    .filter(|&target_id| {
                        self.state.player(target_id).is_some_and(|target| {
                            if is_real_human(target) {
                                defensive_player_attackers.contains(&target_id)
                                    || nuke_retaliation_target == Some(target_id)
                                    || self.ai_target_allowed(bot_id, target_id, defender_target)
                            } else {
                                attacks_players
                            }
                        })
                    })
                    .collect();

                let is_pro = slot.is_pro(
                    bot_iq,
                    self.state.config.bot_difficulty,
                    self.state.config.ranked_1v1,
                ) && !self.legacy_building_rules;
                let pro_weights = is_pro.then(|| self.pro_weights_for(bot_id));
                let pro_punish_ready = pro_weights.is_some_and(|w| {
                    attackable_targets.iter().any(|&tid| {
                        self.state.player(tid).is_some_and(|t| {
                            t.troops < troops * 0.45
                                && t.troops < t.max_troops * w.punish_depletion_threshold
                        })
                    })
                });
                let trigger_cap = pro_weights
                    .map_or(trigger_ratio, |w| trigger_ratio.min(w.overcap_expand_ratio));
                let trigger_met = troops >= max_troops * trigger_cap || pro_punish_ready;
                let ghost_tribe_bypass = policy.uses_tribe_bypass
                    && !trigger_met
                    && defender_target.is_none()
                    && slot.ghost_retaliation.is_none()
                    && campaign_target.is_none()
                    && !assault_controls_attacks
                    && (can_fleet_base
                        || attackable_targets.iter().any(|target_id| {
                            self.state.player(*target_id).is_some_and(|target| {
                                target.player_type == crate::player::PlayerType::Bot
                            })
                        }))
                    && self
                        .state
                        .player_mut(bot_id)
                        .unwrap()
                        .bot_rng
                        .next_int(0, 3)
                        == 0;
                let ghost_tribe_target = if ghost_tribe_bypass {
                    let mut best: Option<(u16, f64)> = None;
                    for &target_id in &attackable_targets {
                        if self.state.player(target_id).is_some_and(|target| {
                            target.player_type == crate::player::PlayerType::Bot
                        }) {
                            let score = self.ai_target_prey_score(troops, target_id);
                            if best.is_none_or(|(bid, bscore)| {
                                score > bscore || (score == bscore && target_id < bid)
                            }) {
                                best = Some((target_id, score));
                            }
                        }
                    }
                    best.map(|(id, _)| id)
                } else if policy.uses_tribe_bypass
                    && !trigger_met
                    && defender_target.is_none()
                    && slot.ghost_retaliation.is_none()
                    && campaign_target.is_none()
                    && !assault_controls_attacks
                {
                    let mut best: Option<(u16, f64)> = None;
                    for &target_id in &attackable_targets {
                        let (prize_tiles, _) = self.ai_capturable_structure_prize(target_id);
                        if prize_tiles > 0.0
                            && self
                                .state
                                .player(target_id)
                                .is_some_and(|target| target.troops.max(0.0) <= troops * 0.25)
                        {
                            let score = self.ai_target_prey_score(troops, target_id);
                            if best.is_none_or(|(bid, bscore)| {
                                score > bscore || (score == bscore && target_id < bid)
                            }) {
                                best = Some((target_id, score));
                            }
                        }
                    }
                    best.map(|(id, _)| id)
                } else {
                    None
                };
                let vanilla_tribe_target =
                    if vanilla_tribe && !has_neutral && trigger_met && defender_target.is_none() {
                        let mut chosen = None;
                        if !attackable_targets.is_empty() {
                            let start = self
                                .state
                                .player_mut(bot_id)
                                .unwrap()
                                .bot_rng
                                .next_int(0, attackable_targets.len() as i32)
                                as usize;
                            for offset in 0..attackable_targets.len() {
                                let target_id =
                                    attackable_targets[(start + offset) % attackable_targets.len()];
                                let defensive_target = defender_target == Some(target_id)
                                    || defensive_player_attackers.contains(&target_id)
                                    || self.is_attacked_by(bot_id, target_id);
                                let reluctant = self
                                    .state
                                    .player(target_id)
                                    .is_some_and(vanilla_tribe_reluctant_target);
                                if reluctant
                                    && !defensive_target
                                    && vanilla_tribe_skips_target(
                                        self.state.seed,
                                        bot_id,
                                        target_id,
                                        self.state.tick,
                                        refuse_human_chance,
                                    )
                                {
                                    continue;
                                }
                                chosen = Some(target_id);
                                break;
                            }
                        }
                        chosen
                    } else {
                        None
                    };

                let nation_bot_order = if policy.uses_regional_nation_planning {
                    self.nation_bot_attack_order(bot_id, &targets)
                } else {
                    Vec::new()
                };
                if policy.uses_regional_nation_planning
                    && self.state.config.bot_difficulty
                        == crate::game_config::BotDifficulty::Terminator
                    && !assault_controls_attacks
                    && campaign_target.is_none()
                    && defender_target.is_none()
                {
                    let neighboring_bots: Vec<u16> = targets
                        .iter()
                        .copied()
                        .filter(|target_id| {
                            self.state.player(*target_id).is_some_and(|player| {
                                player.player_type == crate::player::PlayerType::Bot
                            })
                        })
                        .collect();
                    let probe_troops = (troops / 100.0).floor();
                    if probe_troops >= 1.0 {
                        for target_owner in self.walled_in_bot_targets(bot_id, &neighboring_bots) {
                            decisions.push(BotDecision {
                                bot_id,
                                kind: BotDecisionKind::Attack,
                                intent: GameplayIntent::Attack(AttackIntent {
                                    target_owner,
                                    troops: Some(probe_troops),
                                    target_tile: None,
                                }),
                            });
                        }
                    }
                }

                let is_team_game = self.state.config.game_mode != "FFA";
                let has_land_attack =
                    !attackable_targets.is_empty() && (trigger_met || ghost_tribe_target.is_some());
                let local_defense =
                    defender_target.is_some_and(|target| neighbor_players.contains(&target));
                let has_land_move = has_neutral || has_land_attack || local_defense;

                // OpenFront-style beachhead follow-up: on the tick after a naval landing plants
                // territory next to the target, immediately reinforce from home reserves.
                if slot.tier != AiTier::Tribe
                    && !self.legacy_building_rules
                    && !assault_controls_attacks
                    && !local_defense
                    && ready_retaliation.is_none()
                    && let Some(landing_target) = self.attacks.iter().rev().find_map(|attack| {
                        (attack.owner_id == bot_id
                            && attack.landed
                            && !attack.retreating
                            && attack.created_tick.saturating_add(1) == self.state.tick
                            && attack.target_owner != 0
                            && attackable_targets.contains(&attack.target_owner))
                        .then_some(attack.target_owner)
                    })
                {
                    let follow_send = (troops - max_troops * reserve_ratio).max(0.0);
                    let target_ok = self.state.player(landing_target).is_some_and(|t| {
                        t.alive
                            && (is_team_game
                                || t.player_type == crate::player::PlayerType::Bot
                                || (follow_send >= t.troops.max(0.0) * 0.20
                                    && t.troops < troops * 1.2))
                    });
                    if target_ok && follow_send >= self.state.config.attack_cost_neutral {
                        if let Some(p_me) = self.state.player_mut(bot_id) {
                            p_me.iq_points = (p_me.iq_points - attack_cost).max(0.0);
                        }
                        let target_tile = if is_pro {
                            self.pro_choose_attack_target_tile(
                                bot_id,
                                landing_target,
                                false,
                                shared,
                            )
                        } else {
                            None
                        };
                        decisions.push(BotDecision {
                            bot_id,
                            kind: BotDecisionKind::Attack,
                            intent: GameplayIntent::Attack(AttackIntent {
                                target_owner: landing_target,
                                troops: Some(follow_send),
                                target_tile,
                            }),
                        });
                        return None;
                    }
                }

                let stalled_land_only = !self.legacy_building_rules
                    && slot.tier != AiTier::Tribe
                    && !has_neutral
                    && !local_defense
                    && has_land_attack
                    && trigger_met
                    && ghost_tribe_target.is_none()
                    && max_troops > 0.0
                    && troops >= max_troops * 0.65
                    && {
                        let affordable = troops * (1.0 - slot.profile.reserve_ratio);
                        !attackable_targets.iter().any(|&tid| {
                            self.state.player(tid).is_some_and(|t| {
                                let tt = t.troops.max(0.0);
                                t.player_type == crate::player::PlayerType::Bot
                                    || (!is_team_game && affordable >= tt * 0.20 && tt < troops)
                            })
                        })
                    };
                let late_cap_sea_push = !self.legacy_building_rules
                    && slot.tier != AiTier::Tribe
                    && !has_neutral
                    && !local_defense
                    && max_troops > 0.0
                    && troops >= max_troops * 0.88;
                let force_naval = !has_land_move
                    || stalled_land_only
                    || late_cap_sea_push
                    || defender_target.is_some_and(|target| !neighbor_players.contains(&target));
                // Human Council obeys the exact card style gate (Aggressive only). AI Ghosts use
                // their rolled style on land, while Balanced/Passive still break out by sea when
                // stalled or isolated on a landmass.
                let can_fleet = can_fleet_base
                    && (human_council
                        || match attack_style {
                            None | Some(crate::era::CouncilAttack::Aggressive) => true,
                            Some(crate::era::CouncilAttack::Balanced) => {
                                !has_land_move
                                    || stalled_land_only
                                    || late_cap_sea_push
                                    || defender_target.is_some()
                                    || (max_troops > 0.0 && troops >= max_troops * 0.65)
                            }
                            Some(crate::era::CouncilAttack::Passive) => {
                                !has_land_move && !has_neutral
                                    || defender_target
                                        .is_some_and(|target| !neighbor_players.contains(&target))
                            }
                            Some(crate::era::CouncilAttack::Off) => false,
                        });
                if can_fleet
                    && !(vanilla_tribe && has_neutral)
                    && !local_defense
                    && !campaign_route_attempted
                {
                    let (launched, lane_blocker) = self.try_naval_move(
                        slot,
                        bot_id,
                        bot_iq,
                        attack_cost,
                        NavalDecisionContext {
                            attacks_players,
                            campaign_target,
                            defender_target,
                            land_neighbors: neighbor_players,
                            has_land_move,
                            has_neutral,
                            force_naval,
                            has_hostile_neighbors: !attackable_targets.is_empty(),
                            ghost_tribe_bypass,
                            vanilla_tribe,
                        },
                        shared,
                        decisions,
                    );
                    if lane_blocker.is_some() {
                        blocked_sea_lane = lane_blocker;
                    }
                    if launched {
                        return blocked_sea_lane;
                    }
                }

                // Target precedence: Vanilla tribes expand into free land;
                // other decisions defend first, then apply their tier policy.
                let land_defender_target =
                    defender_target.filter(|target| neighbor_players.contains(target));
                if slot.tier == AiTier::Tribe
                    && let Some(remote_defender) =
                        defender_target.filter(|target| !neighbor_players.contains(target))
                {
                    targets.retain(|target| *target != remote_defender);
                }

                let (target_owner, is_neutral) = if vanilla_tribe && has_neutral {
                    (0, true)
                } else if let Some(attacker_id) = land_defender_target {
                    (attacker_id, false)
                } else if let Some(tribe_id) = ghost_tribe_target {
                    (tribe_id, false)
                } else if vanilla_tribe {
                    let Some(target_id) = vanilla_tribe_target else {
                        return blocked_sea_lane;
                    };
                    (target_id, false)
                } else if policy.uses_regional_nation_planning
                    && trigger_met
                    && !targets.is_empty()
                    && (!has_neutral || has_tribe_target)
                {
                    let mut chosen_target = has_tribe_target
                        .then(|| {
                            nation_bot_order
                                .iter()
                                .copied()
                                .find(|target| attackable_targets.contains(target))
                        })
                        .flatten();
                    if chosen_target.is_none()
                        && (!has_tribe_target
                            || self.state.config.bot_difficulty
                                == crate::game_config::BotDifficulty::Terminator)
                    {
                        chosen_target = attackable_targets
                            .iter()
                            .copied()
                            .filter(|target_id| {
                                (!has_tribe_target
                                    || self.state.player(*target_id).is_some_and(|target| {
                                        target.player_type != crate::player::PlayerType::Bot
                                    }))
                                    && self.ai_target_allowed(bot_id, *target_id, defender_target)
                            })
                            .min_by(|a, b| {
                                let a_troops = self.state.player(*a).map_or(f64::MAX, |p| p.troops);
                                let b_troops = self.state.player(*b).map_or(f64::MAX, |p| p.troops);
                                a_troops.total_cmp(&b_troops).then_with(|| a.cmp(b))
                            });
                    }
                    if let Some(chosen_target) = chosen_target {
                        let is_defensive_target = defender_target == Some(chosen_target)
                            || self.is_attacked_by(bot_id, chosen_target);
                        let is_target_human =
                            self.state.player(chosen_target).is_some_and(is_real_human);
                        if is_target_human && !is_defensive_target {
                            let refuse_roll = self
                                .state
                                .player_mut(bot_id)
                                .unwrap()
                                .bot_rng
                                .next_int(0, 100);
                            if refuse_roll < refuse_human_chance {
                                return blocked_sea_lane;
                            }
                        }
                        (chosen_target, false)
                    } else if has_neutral {
                        (0, true)
                    } else {
                        return blocked_sea_lane;
                    }
                } else if policy.uses_regional_nation_planning && has_neutral {
                    (0, true)
                } else if !attackable_targets.is_empty() && trigger_met {
                    let tribe_targets: Vec<u16> = if policy.uses_tribe_bypass
                        && defender_target.is_none()
                        && slot.ghost_retaliation.is_none()
                        && campaign_target.is_none()
                    {
                        attackable_targets
                            .iter()
                            .copied()
                            .filter(|&tid| {
                                self.state.player(tid).is_some_and(|t| {
                                    t.player_type == crate::player::PlayerType::Bot
                                })
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    let candidate_targets = if tribe_targets.is_empty() {
                        &attackable_targets
                    } else {
                        &tribe_targets
                    };
                    let target_owner = if bot_iq >= 130 {
                        let pro_score = |t_id: u16| {
                            let mut s = self.ai_target_prey_score(troops, t_id);
                            if let Some(w) = pro_weights
                                && let Some(target) = self.state.player(t_id)
                            {
                                if target.troops < target.max_troops * w.punish_depletion_threshold
                                {
                                    s *= w.punish_depletion_mult;
                                }
                                let distracted = self.attacks.iter().any(|a| {
                                    a.owner_id == t_id && a.target_owner != bot_id && !a.retreating
                                });
                                if distracted {
                                    s *= 1.35;
                                }
                            }
                            s
                        };
                        let mut best_target = candidate_targets[0];
                        let mut best_score = pro_score(best_target);
                        for &t_id in &candidate_targets[1..] {
                            let score = pro_score(t_id);
                            if score > best_score {
                                best_score = score;
                                best_target = t_id;
                            }
                        }
                        best_target
                    } else if bot_iq >= 100 {
                        let mut weakest = candidate_targets[0];
                        for &t_id in candidate_targets {
                            if let (Some(p_t), Some(p_w)) =
                                (self.state.player(t_id), self.state.player(weakest))
                                && p_t.troops < p_w.troops
                            {
                                weakest = t_id;
                            }
                        }
                        weakest
                    } else {
                        let p_mut = self.state.player_mut(bot_id).unwrap();
                        let roll =
                            p_mut.bot_rng.next_int(0, candidate_targets.len() as i32) as usize;
                        candidate_targets[roll]
                    };

                    // Keep the historical random stream for active non-Nation
                    // target choices, including AI opponents. Only apply the
                    // refusal decision to eligible proactive human targets.
                    let refuse_roll = self
                        .state
                        .player_mut(bot_id)
                        .unwrap()
                        .bot_rng
                        .next_int(0, 100);
                    let is_defensive_target = defender_target == Some(target_owner)
                        || self.is_attacked_by(bot_id, target_owner);
                    let is_target_human =
                        self.state.player(target_owner).is_some_and(is_real_human);
                    if is_target_human && !is_defensive_target && refuse_roll < refuse_human_chance
                    {
                        return blocked_sea_lane;
                    }

                    (target_owner, false)
                } else if has_neutral {
                    (0, true)
                } else if targets.is_empty() {
                    if can_launch_nukes {
                        self.maybe_launch_nuke_with_shared(
                            bot_id,
                            decisions,
                            bot_iq,
                            &targets,
                            defender_target,
                            shared,
                        );
                    }
                    return blocked_sea_lane;
                } else {
                    // Below trigger, enemy neighbors only, no neutral left:
                    // bank this tick and keep accumulating for the war push.
                    return blocked_sea_lane;
                };

                let is_defending =
                    land_defender_target.is_some() && (slot.tier != AiTier::Tribe || trigger_met);
                let is_tribe_target = self.state.player(target_owner).is_some_and(|target| {
                    target.player_type == crate::player::PlayerType::Bot
                });
                let target_is_real_human =
                    self.state.player(target_owner).is_some_and(is_real_human);
                let can_initiate = !assault_controls_attacks
                    && (attacks_players
                        || (target_is_real_human
                            && self.ai_target_allowed(bot_id, target_owner, defender_target)));
                let (mut target_owner, mut is_neutral) = (target_owner, is_neutral);

                // OF odds discipline (AiAttackBehavior parity) — initiation
                // only; defense and retaliation stay exempt:
                //   · vs tribes: aim for 4× the tribe's troops; Passive keeps
                //     at least 15% of its standing army home when farming.
                //   · vs real players (`isAttackTooWeak`): never initiate with
                //     less than 20% of the target's troops; bleeding into a
                //     prepared defense (tile cost scales with the defender's
                //     TOTAL troops) only feeds the pile-on.
                //   · blocked with free land adjacent: grow instead (OF
                //     expansions precede wars) — never frozen.
                // Affordability keys on the STANDING ARMY, not max_troops:
                // max grows with territory while troops trail it for most of
                // the match, so a max-based reserve zeroes out every war
                // decision mid-expansion (OF can key on max — its armies sit
                // near cap).
                let mut odds_send: Option<f64> = None;
                // Team games are exempt from the PLAYER-target odds gates —
                // OF parity: troopSendCap/isAttackTooWeak return
                // Infinity/false when teammates back the attack. The tribe
                // window applies everywhere (tribes are the map's food).
                let ghost_tribe_subtrigger_attack = policy.uses_tribe_bypass
                    && ghost_tribe_target.is_some_and(|id| id == target_owner);
                if !is_neutral
                    && !is_defending
                    && bot_iq >= 130
                    && (trigger_met || ghost_tribe_subtrigger_attack)
                {
                    let (target_troops, target_is_tribe) = self
                        .state
                        .player(target_owner)
                        .map(|p| {
                            (
                                p.troops.max(0.0),
                                p.player_type == crate::player::PlayerType::Bot,
                            )
                        })
                        .unwrap_or((0.0, false));
                    // Tribe targets: NO affordability floor. Tribes sit AT
                    // their troop cap (they never spend) while nations sit
                    // far below theirs (sweeps drain troops and every
                    // conquest raises max), so any troops-ratio window — OF's
                    // 2× included — structurally favors the tribe and
                    // re-freezes the map mid-game. The 4× sizing caps the
                    // send; the conquest math (5:1 → max power at 1×) makes
                    // even parity waves grind territory. FFA discipline stays
                    // for PLAYER targets only, and team games are exempt
                    // (OF: troopSendCap/isAttackTooWeak are FFA-only).
                    let affordable = troops * (1.0 - slot.profile.reserve_ratio);
                    let committed =
                        if target_is_tribe {
                            Some((target_troops * 4.0).max(troops * 0.10).min(affordable))
                        } else if is_team_game
                            || (affordable >= target_troops * 0.20 && target_troops < troops)
                        {
                            Some(affordable)
                        } else if let Some(tribe_alt) = {
                            let mut best: Option<(u16, f64)> = None;
                            for &id in &targets {
                                if self.state.player(id).is_some_and(|p| {
                                    p.player_type == crate::player::PlayerType::Bot
                                }) {
                                    let score = self.ai_target_prey_score(troops, id);
                                    if best.is_none_or(|(_, bscore)| score > bscore) {
                                        best = Some((id, score));
                                    }
                                }
                            }
                            best.map(|(id, _)| id)
                        } {
                            // Odds-locked player target (FFA): swing at a tribe
                            // neighbor instead of banking — the attrition war on
                            // tribes is always open, and picking a locked target
                            // used to stall the whole AI while an attackable
                            // tribe sat on the same border.
                            let tt = self
                                .state
                                .player(tribe_alt)
                                .map(|p| p.troops.max(0.0))
                                .unwrap_or(0.0);
                            target_owner = tribe_alt;
                            Some((tt * 4.0).max(troops * 0.10).min(affordable))
                        } else {
                            None
                        };
                    match committed {
                        Some(s) => odds_send = Some(s),
                        None if has_neutral => {
                            target_owner = 0;
                            is_neutral = true;
                        }
                        None => return blocked_sea_lane, // bank and accumulate for the real push
                    }
                }

                // A committed odds decision IS the war trigger — the classic
                // trigger ratio keys on max_troops, which explodes with
                // territory while troops trail it, so mid-expansion nations
                // could never pass it (they only wared true-late).
                let odds_committed = odds_send.is_some();
                if is_neutral
                    || is_defending
                    || odds_committed
                    || (can_initiate && troops >= max_troops * trigger_ratio)
                {
                    let reserve = max_troops
                        * if is_neutral {
                            expand_ratio
                        } else if is_defending && policy.desperate_defense_half_reserve {
                            // Desperate defense: keep only half of standard reserve ratio
                            reserve_ratio * 0.5
                        } else {
                            reserve_ratio
                        };
                    let is_standard_bot = slot.tier == AiTier::Tribe;
                    let mut p_send = if is_standard_bot && !is_neutral && !is_defending {
                        (troops / 4.0).max(0.0)
                    } else {
                        (troops - reserve).max(0.0)
                    };
                    if let Some(s) = odds_send {
                        p_send = s;
                    }
                    let is_retaliating = ready_retaliation.is_some_and(|retaliation| {
                        !is_neutral && target_owner == retaliation.attacker_id
                    });
                    if let Some(retaliation) = ready_retaliation.filter(|retaliation| {
                        !is_neutral && target_owner == retaliation.attacker_id
                    }) {
                        p_send = ghost_retaliation_send_troops(
                            self.state.seed,
                            bot_id,
                            retaliation,
                            troops,
                            max_troops,
                            reserve_ratio,
                        );
                    }
                    if !is_neutral
                        && !is_defending
                        && !is_retaliating
                        && is_tribe_target
                        && attack_style == Some(crate::era::CouncilAttack::Passive)
                    {
                        p_send = p_send.min(troops * PASSIVE_TRIBE_ATTACK_CAP);
                    }
                    if p_send >= self.state.config.attack_cost_neutral {
                        // Neutral expansion is GROWTH, not war: it must stay
                        // free of the iq budget, or a high-cadence bot drains
                        // its points on contested frontiers and permanently
                        // freezes mid-game (bankruptcy = zero actions, troops
                        // piling at cap while free land sits next door).
                        if !is_neutral && let Some(p_me) = self.state.player_mut(bot_id) {
                            p_me.iq_points = (p_me.iq_points - attack_cost).max(0.0);
                        }
                        let target_tile = if is_pro {
                            self.pro_choose_attack_target_tile(
                                bot_id,
                                target_owner,
                                is_defending,
                                shared,
                            )
                        } else {
                            None
                        };
                        decisions.push(BotDecision {
                            bot_id,
                            kind: BotDecisionKind::Attack,
                            intent: GameplayIntent::Attack(AttackIntent {
                                target_owner,
                                troops: Some(p_send),
                                target_tile,
                            }),
                        });
                    }
                }
                if can_launch_nukes && !assault_controls_attacks {
                    self.maybe_launch_nuke_with_shared(
                        bot_id,
                        decisions,
                        bot_iq,
                        &targets,
                        defender_target,
                        shared,
                    );
                }
            }
        }
        blocked_sea_lane
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate_naval_player_target(
        &self,
        slot: &AiSlot,
        bot_id: u16,
        target_owner: u16,
        troops: f64,
        max_troops: f64,
        trigger_met: bool,
        capped_breakout: bool,
        team_game: bool,
        context: &NavalDecisionContext<'_>,
        bot_alliances: &[u16],
        bot_team: Option<crate::protocol::Team>,
    ) -> Option<(u8, f64)> {
        let target = self.state.player(target_owner)?;
        if !target.alive
            || target.id == bot_id
            || context.defender_target.is_some_and(|id| id != target_owner)
            || context.campaign_target.is_some_and(|id| {
                id != target_owner && context.defender_target.is_none()
            })
        {
            return None;
        }
        if bot_alliances.contains(&target_owner)
            || (bot_team.is_some() && bot_team == target.team)
        {
            return None;
        }
        if is_real_human(target)
            && !self.ai_target_allowed(bot_id, target_owner, context.defender_target)
        {
            return None;
        }
        let is_defending = context.defender_target == Some(target_owner);
        if context.vanilla_tribe
            && !is_defending
            && vanilla_tribe_reluctant_target(target)
            && vanilla_tribe_skips_target(
                self.state.seed,
                bot_id,
                target_owner,
                self.state.tick,
                slot.profile.refuse_human_chance,
            )
        {
            return None;
        }
        let policy = slot.policy();
        if policy.uses_retaliation_ai
            && slot.ghost_retaliation.is_some_and(|retaliation| {
                target_owner == retaliation.attacker_id
                    && !retaliation.is_ready_at(self.state.tick)
            })
        {
            return None;
        }
        let can_attack_player = context.attacks_players || is_real_human(target);
        let ghost_tribe_subtrigger_attack = policy.uses_tribe_bypass
            && context.ghost_tribe_bypass
            && target.player_type == crate::player::PlayerType::Bot;
        if slot.tier == AiTier::Tribe && is_defending && !trigger_met {
            return None;
        }
        if !is_defending
            && (!can_attack_player || (!trigger_met && !ghost_tribe_subtrigger_attack))
        {
            return None;
        }

        let overseas_breakout = !self.legacy_building_rules
            && context.force_naval
            && !context.land_neighbors.contains(&target_owner);
        let reserve_ratio = slot.profile.reserve_ratio;
        let full_spare = (troops - max_troops * reserve_ratio).max(0.0);

        let send = if let Some(retaliation) = slot.ghost_retaliation.filter(|retaliation| {
            is_defending
                && target_owner == retaliation.attacker_id
                && retaliation.is_ready_at(self.state.tick)
        }) {
            ghost_retaliation_send_troops(
                self.state.seed,
                bot_id,
                retaliation,
                troops,
                max_troops,
                reserve_ratio,
            )
        } else if is_defending {
            let reserve = if policy.desperate_defense_half_reserve {
                reserve_ratio * 0.5
            } else {
                reserve_ratio
            };
            (troops - max_troops * reserve).max(0.0).min(troops * 0.20)
        } else if target.player_type != crate::player::PlayerType::Bot
            && slot.tier != AiTier::Tribe
            && !self.legacy_building_rules
            && !capped_breakout
        {
            // Mid/late-game OpenFront beachhead: land a cheap 5% bridgehead and follow up from home.
            (troops * 0.05)
                .max(self.state.config.attack_cost_neutral)
                .min(full_spare)
        } else {
            let max_wave_pct = if capped_breakout
                && overseas_breakout
                && target.player_type != crate::player::PlayerType::Bot
            {
                0.45
            } else {
                0.20
            };
            full_spare.min(troops * max_wave_pct)
        };
        if send < self.state.config.attack_cost_neutral {
            return None;
        }

        let follow_up_power = if target.player_type != crate::player::PlayerType::Bot
            && slot.tier != AiTier::Tribe
            && !self.legacy_building_rules
            && !is_defending
            && !capped_breakout
        {
            full_spare.max(send)
        } else {
            send
        };
        let odds_ok = is_defending
            || team_game
            || (target.troops < troops && follow_up_power >= target.troops.max(0.0) * 0.20)
            || (overseas_breakout
                && ((capped_breakout && follow_up_power >= target.troops.max(0.0) * 0.20)
                    || (max_troops > 0.0
                        && troops >= max_troops * 0.92
                        && target.troops <= troops * 2.0)));
        if !odds_ok {
            return None;
        }
        let category = u8::from(target.player_type != crate::player::PlayerType::Bot);
        Some((category, send))
    }

    fn warship_threat_on_crossing(
        &self,
        bot_id: u16,
        comp: u32,
        src_tile: u32,
        dst_tile: u32,
        shared: Option<&super::AiTickShared>,
    ) -> Option<(u32, u32)> {
        let w = i64::from(self.state.map.width.max(1));
        let (sx, sy) = (i64::from(src_tile) % w, i64::from(src_tile) / w);
        let (tx, ty) = (i64::from(dst_tile) % w, i64::from(dst_tile) / w);
        let dx = tx - sx;
        let dy = ty - sy;
        let len_sq = dx * dx + dy * dy;
        let manhattan = sx.abs_diff(tx) + sy.abs_diff(ty);
        let range = i64::from(crate::warp_fleet::WARSHIP_TARGET_RANGE);
        let threat_r_sq = if manhattan <= 12 { 20 * 20 } else { range * range };
        let cluster_r_sq = (range * 2) * (range * 2);

        let mut threats: Vec<u32> = Vec::new();
        let mut best_blocker: Option<(i64, u32)> = None;
        let mut inspect = |owner_id: u16, wtile: u32| {
            if owner_id == bot_id || !self.naval_target_allowed(bot_id, owner_id) {
                return;
            }
            let (wx, wy) = (i64::from(wtile) % w, i64::from(wtile) / w);
            let dst_d2 = (wx - tx) * (wx - tx) + (wy - ty) * (wy - ty);
            let near_crossing = if dst_d2 <= threat_r_sq {
                true
            } else if len_sq == 0 {
                false
            } else {
                let wx_s = wx - sx;
                let wy_s = wy - sy;
                let dot = wx_s * dx + wy_s * dy;
                if dot >= 0 && dot <= len_sq {
                    let cross = wx_s * dy - wy_s * dx;
                    cross.abs() as u128 * cross.abs() as u128
                        <= (threat_r_sq as u128) * (len_sq as u128)
                } else {
                    false
                }
            };
            if near_crossing {
                threats.push(wtile);
                if best_blocker.is_none_or(|(bd, _)| dst_d2 < bd) {
                    best_blocker = Some((dst_d2, wtile));
                }
            }
        };

        if let Some(ships) = shared.and_then(|s| s.enemy_warships_by_comp.get(&comp)) {
            for &(_, owner_id, wtile) in ships {
                inspect(owner_id, wtile);
            }
        } else {
            for fleet in &self.fleets {
                if fleet.unit_type == crate::game::UnitType::Warship
                    && fleet.troops > 0.0
                    && !fleet
                        .warship
                        .as_ref()
                        .is_some_and(|w| w.mode == crate::warp_fleet::WarshipMode::Docked)
                    && self.water.component_of(fleet.current_tile) == comp
                {
                    inspect(fleet.owner_id, fleet.current_tile);
                }
            }
        }

        let (_, blocker_tile) = best_blocker?;
        let (bx, by) = (i64::from(blocker_tile) % w, i64::from(blocker_tile) / w);
        let cluster_count = threats
            .iter()
            .filter(|&&wt| {
                let (wx, wy) = (i64::from(wt) % w, i64::from(wt) / w);
                (wx - bx) * (wx - bx) + (wy - by) * (wy - by) <= cluster_r_sq
            })
            .count() as u32;
        Some((blocker_tile, cluster_count.max(1)))
    }

    #[allow(clippy::too_many_arguments)]
    fn find_overseas_player_naval_candidate(
        &self,
        slot: &AiSlot,
        bot_id: u16,
        troops: f64,
        max_troops: f64,
        trigger_met: bool,
        capped_breakout: bool,
        team_game: bool,
        context: &NavalDecisionContext<'_>,
        bot_alliances: &[u16],
        bot_team: Option<crate::protocol::Team>,
        shared: Option<&super::AiTickShared>,
    ) -> (Option<(u32, u32, u16, f64)>, Option<super::BlockedSeaLane>) {
        let w = self.state.map.width.max(1);
        let player_index = usize::from(bot_id);
        let Some(cursor) = self.bot_naval_cursors.get(player_index) else {
            return (None, None);
        };
        if cursor.components.is_empty() {
            return (None, None);
        }
        let default_src = cursor.components[0].source_tile;
        let (ref_x, ref_y) = self
            .state
            .player(bot_id)
            .and_then(|p| p.home)
            .unwrap_or((default_src % w, default_src / w));

        let mut ranked_players: Vec<(u8, u64, f64, u16, f64)> = Vec::new();
        for p in &self.state.players {
            if !p.alive || p.id == bot_id || p.tile_count == 0 {
                continue;
            }
            let Some((category, send)) = self.evaluate_naval_player_target(
                slot,
                bot_id,
                p.id,
                troops,
                max_troops,
                trigger_met,
                capped_breakout,
                team_game,
                context,
                bot_alliances,
                bot_team,
            ) else {
                continue;
            };
            let (tx, ty) = p.home.unwrap_or_else(|| {
                let t = p.border_tiles.first_one_from(0).unwrap_or(0);
                (t % w, t / w)
            });
            let dist_sq = u64::from(tx.abs_diff(ref_x)).pow(2)
                + u64::from(ty.abs_diff(ref_y)).pow(2);
            let dist_band = dist_sq / (64 * 64);
            let prey = self.ai_target_prey_score(troops, p.id);
            ranked_players.push((category, dist_band, -prey, p.id, send));
        }
        ranked_players.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.total_cmp(&b.2))
                .then_with(|| a.3.cmp(&b.3))
        });

        let mut blocked_fallback: Option<(u32, u32, u16, f64, super::BlockedSeaLane)> = None;
        for &(_, _, _, target_id, send) in ranked_players.iter().take(6) {
            let Some(target) = self.state.player(target_id) else {
                continue;
            };
            // Gather up to 4 candidate landings per reachable water component (closest + cardinal extremes)
            // so a camped Warship on the nearest cape doesn't deadlock an entire ocean crossing.
            let mut best_closest: Option<(u32, u32, u32, u32)> = None; // (dist, tile, comp, src)
            let mut ext_min_x: Option<(u32, u32, u32, u32)> = None;
            let mut ext_max_x: Option<(u32, u32, u32, u32)> = None;
            let mut ext_min_y: Option<(u32, u32, u32, u32)> = None;
            let mut ext_max_y: Option<(u32, u32, u32, u32)> = None;

            let border_ones = target.border_tiles.count_ones();
            let step = (border_ones / 256).max(1);
            let mut seen = 0usize;
            for idx in target.border_tiles.ones() {
                if seen % step != 0 {
                    seen += 1;
                    continue;
                }
                seen += 1;
                let tx = idx % w;
                let ty = idx / w;
                if self.state.map.owner_id(tx, ty) != target_id
                    || !self.state.map.terrain[idx as usize].is_land()
                    || !self.state.map.terrain[idx as usize].is_shoreline()
                {
                    continue;
                }
                let comp = self.water.component_of(idx);
                if comp == 0 {
                    continue;
                }
                let Some(comp_cursor) = cursor
                    .components
                    .iter()
                    .find(|c| c.water_component == comp)
                else {
                    continue;
                };
                let src = comp_cursor.source_tile;
                let d = tx.abs_diff(src % w) + ty.abs_diff(src / w);
                if best_closest.is_none_or(|(bd, bt, _, _)| (d, idx) < (bd, bt)) {
                    best_closest = Some((d, idx, comp, src));
                }
                if ext_min_x.is_none_or(|(bx, _, _, _)| tx < bx) {
                    ext_min_x = Some((tx, idx, comp, src));
                }
                if ext_max_x.is_none_or(|(bx, _, _, _)| tx > bx) {
                    ext_max_x = Some((tx, idx, comp, src));
                }
                if ext_min_y.is_none_or(|(by, _, _, _)| ty < by) {
                    ext_min_y = Some((ty, idx, comp, src));
                }
                if ext_max_y.is_none_or(|(by, _, _, _)| ty > by) {
                    ext_max_y = Some((ty, idx, comp, src));
                }
            }

            let mut candidate_landings: Vec<(u32, u32, u32)> = Vec::with_capacity(5);
            for slot_opt in [best_closest, ext_min_x, ext_max_x, ext_min_y, ext_max_y] {
                if let Some((_, tile, comp, src)) = slot_opt
                    && !candidate_landings.iter().any(|&(_, t, _)| t == tile)
                {
                    candidate_landings.push((comp, tile, src));
                }
            }

            for (comp, landing_tile, src_tile) in candidate_landings {
                match self.warship_threat_on_crossing(bot_id, comp, src_tile, landing_tile, shared)
                {
                    None => {
                        return (Some((comp, landing_tile, target_id, send)), None);
                    }
                    Some((blocker_tile, hostile_warships)) => {
                        if blocked_fallback.is_none() {
                            blocked_fallback = Some((
                                comp,
                                landing_tile,
                                target_id,
                                send,
                                super::BlockedSeaLane {
                                    component: comp,
                                    blocker_tile,
                                    hostile_warships,
                                },
                            ));
                        }
                    }
                }
            }
        }

        if let Some((comp, landing_tile, target_id, send, blocker)) = blocked_fallback {
            // Only send a tiny cheap probe if no active transport is already sailing there
            // AND at most 1 warship guards it; otherwise hold boats and clear the sea lane first.
            let already_sailing = shared.is_some_and(|s| {
                s.active_transports_by_owner
                    .get(player_index)
                    .is_some_and(|list| list.contains(&(target_id, comp)))
            });
            if !already_sailing && blocker.hostile_warships <= 1 {
                let probe = (troops * 0.02)
                    .max(self.state.config.attack_cost_neutral)
                    .min(send);
                return (
                    Some((comp, landing_tile, target_id, probe)),
                    Some(blocker),
                );
            }
            return (None, Some(blocker));
        }

        (None, None)
    }

    /// Shared, bounded naval search for every AI tier. It samples cached shores,
    /// then runs the normal water pathfinder once for the selected landing.
    #[allow(clippy::too_many_arguments)]
    fn try_naval_move(
        &mut self,
        slot: &AiSlot,
        bot_id: u16,
        bot_iq: u32,
        attack_cost: f64,
        context: NavalDecisionContext<'_>,
        shared: Option<&super::AiTickShared>,
        decisions: &mut Vec<BotDecision>,
    ) -> (bool, Option<super::BlockedSeaLane>) {
        if !self.campaign_allows_action(crate::campaign::CampaignAction::TransportFleet) {
            return (false, None);
        }
        let player_index = bot_id as usize;
        let Some(player) = self.state.player(bot_id) else {
            return (false, None);
        };
        if !player.alive {
            return (false, None);
        }
        let Some(used) = self.bot_naval_slots_used.get(player_index).copied() else {
            return (false, None);
        };
        let port_slots = self
            .building_aggregates
            .get(player_index)
            .map_or(0, |aggregate| aggregate.port_fleet_slots);
        if used >= crate::building::cost::player_fleet_capacity_from_port_slots(port_slots) {
            return (false, None);
        }
        if self.state.map.width == 0 || self.state.map.height == 0 {
            return (false, None);
        }

        let (troops, max_troops) = (player.troops, player.max_troops);
        if troops < self.state.config.attack_cost_neutral {
            return (false, None);
        }

        if context.has_land_move && !context.force_naval {
            let odds = if self.state.config.ranked_1v1 {
                if context.has_hostile_neighbors { 5 } else { 3 }
            } else if slot.tier != AiTier::Tribe && bot_iq >= 120 && !context.has_neutral {
                4
            } else if context.has_hostile_neighbors {
                10
            } else {
                5
            };
            let mut rng = WyRand::new(
                self.state.seed
                    ^ u64::from(bot_id).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ self.state.tick.wrapping_mul(0xD6E8_FEB8_6659_FD93)
                    ^ BOT_NAVAL_CHANCE_SALT,
            );
            if rng.next_int(0, odds) != 0 {
                return (false, None);
            }
        }

        let map_area = self.state.map.width.saturating_mul(self.state.map.height);
        let Some(cursor) = self.bot_naval_cursors.get_mut(player_index) else {
            return (false, None);
        };
        let Some(player) = self.state.player(bot_id) else {
            return (false, None);
        };
        player.border_tiles.sample_ones(
            cursor.source_cursor,
            BOT_NAVAL_CANDIDATE_BUDGET,
            &mut self.bot_naval_shore_sample,
        );
        if self.bot_naval_shore_sample.is_empty() || map_area == 0 {
            return (false, None);
        }

        #[cfg(test)]
        {
            self.bot_work.naval_border_candidates_examined +=
                self.bot_naval_shore_sample.len() as u64;
        }
        cursor.source_cursor = self
            .bot_naval_shore_sample
            .last()
            .copied()
            .unwrap_or_default()
            .wrapping_add(1)
            % map_area;

        for &source_tile in &self.bot_naval_shore_sample {
            let source_index = source_tile as usize;
            if self.state.map.owner_id(
                source_tile % self.state.map.width,
                source_tile / self.state.map.width,
            ) != bot_id
                || !self.state.map.terrain[source_index].is_land()
                || !self.state.map.terrain[source_index].is_shoreline()
            {
                continue;
            }
            let water_component = self.water.component_of(source_tile);
            if water_component == 0 {
                continue;
            }
            let Some(component_cursor) = cursor
                .components
                .iter_mut()
                .find(|candidate| candidate.water_component == water_component)
            else {
                cursor
                    .components
                    .push(crate::engine::BotNavalComponentCursor {
                        water_component,
                        source_tile,
                        shoreline_cursor: 0,
                    });
                continue;
            };
            let source_still_owned = self.state.map.owner_id(
                component_cursor.source_tile % self.state.map.width,
                component_cursor.source_tile / self.state.map.width,
            ) == bot_id;
            if !source_still_owned {
                component_cursor.source_tile = source_tile;
            }
        }

        if self.bot_naval_cursors[player_index].components.is_empty() {
            return (false, None);
        }
        let w = self.state.map.width;
        let (bot_team, bot_alliances) = self
            .state
            .player(bot_id)
            .map(|p| (p.team, p.alliances.clone()))
            .unwrap_or((None, Vec::new()));
        let num_lookup = self.state.player_lookup.len();
        let mut hostile_lut = vec![false; num_lookup];
        if num_lookup > 0 {
            hostile_lut[0] = context.defender_target.is_none() && context.campaign_target.is_none();
        }
        for (o_idx, hostile) in hostile_lut.iter_mut().enumerate().skip(1) {
            let owner = o_idx as u16;
            if owner == bot_id {
                continue;
            }
            *hostile = !bot_alliances.contains(&owner)
                && (bot_team.is_none()
                    || self.state.player(owner).is_none_or(|p| p.team != bot_team));
        }
        let expand_ratio = slot.profile.expand_ratio;
        let trigger_met = troops >= max_troops * slot.profile.trigger_ratio;
        let capped_breakout = max_troops > 0.0 && troops >= max_troops * 0.85;
        let team_game = self.state.config.game_mode != "FFA";
        let components_to_try = self.bot_naval_cursors[player_index].components.len();
        let mut remaining_budget = BOT_NAVAL_CANDIDATE_BUDGET;
        let mut attempts = 0usize;
        let mut chosen: Option<(u32, Vec<u32>, u32, u16, f64)> = None;
        let mut blocked_sea_lane: Option<super::BlockedSeaLane> = None;

        // Phase 1: fast local shoreline scan around sampled coast for immediate straits & nearby islands.
        while attempts < components_to_try && remaining_budget > 0 && chosen.is_none() {
            attempts += 1;
            let cur_len = self.bot_naval_cursors[player_index].components.len();
            if cur_len == 0 {
                break;
            }
            let component_index = self.bot_naval_cursors[player_index].next_component % cur_len;
            let component =
                self.bot_naval_cursors[player_index].components[component_index].water_component;

            if context.defender_target.is_none()
                && context.campaign_target.is_none()
                && self
                    .bot_naval_empty_until
                    .get(&(bot_id, component))
                    .is_some_and(|&until| self.state.tick < until)
            {
                self.bot_naval_cursors[player_index].next_component =
                    (component_index + 1) % cur_len;
                continue;
            }

            let mut sources: Vec<u32> = self
                .bot_naval_shore_sample
                .iter()
                .copied()
                .filter(|&tile| {
                    self.state.map.owner_id(tile % w, tile / w) == bot_id
                        && self.state.map.terrain[tile as usize].is_land()
                        && self.state.map.terrain[tile as usize].is_shoreline()
                        && self.water.component_of(tile) == component
                })
                .collect();
            if !sources.is_empty() {
                let mut rng = WyRand::new(
                    self.state.seed
                        ^ u64::from(bot_id).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                        ^ self.state.tick.wrapping_mul(0xD6E8_FEB8_6659_FD93)
                        ^ BOT_NAVAL_SOURCE_SALT
                        ^ u64::from(component),
                );
                self.bot_naval_cursors[player_index].components[component_index].source_tile =
                    sources[rng.next_int(0, sources.len() as i32) as usize];
            }
            let source_tile =
                self.bot_naval_cursors[player_index].components[component_index].source_tile;
            let source_is_valid = self.state.map.owner_id(source_tile % w, source_tile / w)
                == bot_id
                && self
                    .state
                    .map
                    .terrain
                    .get(source_tile as usize)
                    .is_some_and(|tile| tile.is_land() && tile.is_shoreline())
                && self.water.component_of(source_tile) == component;
            let shoreline_empty = self
                .water
                .shoreline_tiles
                .get(component as usize)
                .is_none_or(Vec::is_empty);
            if !source_is_valid || shoreline_empty {
                self.bot_naval_cursors[player_index]
                    .components
                    .remove(component_index);
                let new_len = self.bot_naval_cursors[player_index].components.len();
                self.bot_naval_cursors[player_index].next_component = if new_len > 0 {
                    component_index % new_len
                } else {
                    0
                };
                continue;
            }
            if sources.is_empty() {
                sources.push(source_tile);
            }

            let owners = self.state.map.owner_states();
            let local_candidates = self.water.nearby_shores_filtered(
                &self.state.map,
                component,
                source_tile,
                BOT_NAVAL_LOCAL_RADIUS,
                BOT_NAVAL_LOCAL_BUDGET.min(remaining_budget),
                4_096,
                |tile| {
                    let owner =
                        (owners[tile as usize] & crate::map::GameMap::PLAYER_ID_MASK) as usize;
                    hostile_lut.get(owner).copied().unwrap_or(false)
                },
            );
            let local_count = local_candidates.len();
            remaining_budget = remaining_budget.saturating_sub(local_count);
            #[cfg(test)]
            {
                self.bot_work.shoreline_candidates_examined += local_count as u64;
            }

            let mut comp_chosen: Option<(u8, u32, f64, u32, u16, f64)> = None;
            for &target_tile in &local_candidates {
                let target_owner = self.state.map.owner_id(target_tile % w, target_tile / w);
                if target_owner == bot_id {
                    continue;
                }
                if target_owner == 0
                    && (context.defender_target.is_some() || context.campaign_target.is_some())
                {
                    continue;
                }
                let (category, send) = if target_owner == 0 {
                    let send = (troops * 0.20).min((troops - max_troops * expand_ratio).max(0.0));
                    if send < self.state.config.attack_cost_neutral {
                        continue;
                    }
                    (0, send)
                } else {
                    let Some((cat, send)) = self.evaluate_naval_player_target(
                        slot,
                        bot_id,
                        target_owner,
                        troops,
                        max_troops,
                        trigger_met,
                        capped_breakout,
                        team_game,
                        &context,
                        &bot_alliances,
                        bot_team,
                    ) else {
                        continue;
                    };
                    (cat, send)
                };
                let neg_prey_score = if target_owner == 0 {
                    0.0
                } else {
                    -self.ai_target_prey_score(troops, target_owner)
                };
                let distance = (source_tile % w).abs_diff(target_tile % w)
                    + (source_tile / w).abs_diff(target_tile / w);
                let distance_band = distance / 8;
                let is_better = comp_chosen.is_none_or(
                    |(best_category, best_band, best_neg_score, best_tile, _, _)| {
                        category < best_category
                            || (category == best_category
                                && (distance_band < best_band
                                    || (distance_band == best_band
                                        && (neg_prey_score.total_cmp(&best_neg_score).is_lt()
                                            || (neg_prey_score == best_neg_score
                                                && target_tile < best_tile)))))
                    },
                );
                if is_better {
                    comp_chosen = Some((
                        category,
                        distance_band,
                        neg_prey_score,
                        target_tile,
                        target_owner,
                        send,
                    ));
                }
            }

            if comp_chosen.is_none() && local_count == 0 {
                // Prune small enclosed domestic lakes immediately before trying the next water body.
                let shoreline_len = self.water.shoreline_tiles[component as usize].len();
                if shoreline_len <= 128 && shoreline_len <= remaining_budget {
                    let start = self.bot_naval_cursors[player_index].components[component_index]
                        .shoreline_cursor
                        % shoreline_len;
                    self.bot_naval_cursors[player_index].components[component_index]
                        .shoreline_cursor = (start + shoreline_len) % shoreline_len;
                    remaining_budget = remaining_budget.saturating_sub(shoreline_len);
                    #[cfg(test)]
                    {
                        self.bot_work.shoreline_candidates_examined += shoreline_len as u64;
                    }
                    let saw_foreign = self.water.shoreline_tiles[component as usize].iter().any(|&t| {
                        let owner = self.state.map.owner_id(t % w, t / w);
                        owner != bot_id
                            && (owner == 0
                                || self
                                    .state
                                    .player(owner)
                                    .is_some_and(|p| bot_team.is_none() || bot_team != p.team))
                    });
                    if !saw_foreign {
                        self.bot_naval_cursors[player_index]
                            .components
                            .remove(component_index);
                        let new_len = self.bot_naval_cursors[player_index].components.len();
                        self.bot_naval_cursors[player_index].next_component = if new_len > 0 {
                            component_index % new_len
                        } else {
                            0
                        };
                        continue;
                    }
                }
            }

            if let Some((_, _, _, target_tile, target_owner, mut send)) = comp_chosen {
                let mut launch_ok = true;
                if slot.tier != AiTier::Tribe
                    && target_owner != 0
                    && let Some(blocker) =
                        self.warship_threat_on_crossing(bot_id, component, source_tile, target_tile, shared)
                {
                    blocked_sea_lane = Some(super::BlockedSeaLane {
                        component,
                        blocker_tile: blocker.0,
                        hostile_warships: blocker.1,
                    });
                    // Avoid dumping a full wave straight into a local Warship; let Phase 2 find
                    // alternate beaches / send a cheap probe or signal Warships to clear the lane.
                    launch_ok = false;
                }
                if launch_ok {
                    self.bot_naval_cursors[player_index].next_component =
                        (component_index + 1) % cur_len;
                    chosen = Some((component, sources, target_tile, target_owner, send));
                } else {
                    let _ = &mut send;
                    self.bot_naval_cursors[player_index].next_component =
                        (component_index + 1) % cur_len;
                }
            } else {
                self.bot_naval_cursors[player_index].next_component =
                    (component_index + 1) % cur_len;
            }
        }

        // Phase 2: Player-targeted overseas search across shared water bodies for Ghosts & Nations,
        // avoiding Warships by sampling alternative beaches and reporting blocked sea lanes.
        if chosen.is_none() && slot.tier != AiTier::Tribe {
            let (player_pick, lane_blocker) = self.find_overseas_player_naval_candidate(
                slot,
                bot_id,
                troops,
                max_troops,
                trigger_met,
                capped_breakout,
                team_game,
                &context,
                &bot_alliances,
                bot_team,
                shared,
            );
            if lane_blocker.is_some() {
                blocked_sea_lane = lane_blocker;
            }
            if let Some((comp, target_tile, target_owner, send)) = player_pick {
                let mut srcs: Vec<u32> = self
                    .bot_naval_shore_sample
                    .iter()
                    .copied()
                    .filter(|&tile| {
                        self.state.map.owner_id(tile % w, tile / w) == bot_id
                            && self.state.map.terrain[tile as usize].is_land()
                            && self.state.map.terrain[tile as usize].is_shoreline()
                            && self.water.component_of(tile) == comp
                    })
                    .collect();
                if srcs.is_empty()
                    && let Some(c) = self.bot_naval_cursors[player_index]
                        .components
                        .iter()
                        .find(|c| c.water_component == comp)
                {
                    srcs.push(c.source_tile);
                }
                if !srcs.is_empty() {
                    chosen = Some((comp, srcs, target_tile, target_owner, send));
                }
            }
        }

        // Phase 3: Bounded global shoreline cursor scan (catches distant neutral islands and acts as
        // fallback for Tribes or when no overseas player target matched).
        if chosen.is_none() && blocked_sea_lane.is_none() && remaining_budget > 0 {
            let cur_len = self.bot_naval_cursors[player_index].components.len();
            if cur_len > 0 {
                let component_index = self.bot_naval_cursors[player_index].next_component % cur_len;
                let component = self.bot_naval_cursors[player_index].components[component_index]
                    .water_component;
                let source_tile = self.bot_naval_cursors[player_index].components[component_index]
                    .source_tile;
                let skip_empty = context.defender_target.is_none()
                    && context.campaign_target.is_none()
                    && self
                        .bot_naval_empty_until
                        .get(&(bot_id, component))
                        .is_some_and(|&until| self.state.tick < until);
                let shoreline_len = self
                    .water
                    .shoreline_tiles
                    .get(component as usize)
                    .map_or(0, Vec::len);
                if !skip_empty && shoreline_len > 0 {
                    let start = self.bot_naval_cursors[player_index].components[component_index]
                        .shoreline_cursor
                        % shoreline_len;
                    let examined = shoreline_len.min(remaining_budget);
                    let scanned_full_shoreline = examined >= shoreline_len;
                    self.bot_naval_cursors[player_index].components[component_index]
                        .shoreline_cursor = (start + examined) % shoreline_len;
                    #[cfg(test)]
                    {
                        self.bot_work.shoreline_candidates_examined += examined as u64;
                    }
                    let mut saw_foreign_coast = false;
                    let mut comp_chosen: Option<(u8, u32, f64, u32, u16, f64)> = None;
                    for offset in 0..examined {
                        let target_tile = self.water.shoreline_tiles[component as usize]
                            [(start + offset) % shoreline_len];
                        let target_owner =
                            self.state.map.owner_id(target_tile % w, target_tile / w);
                        if target_owner == bot_id {
                            continue;
                        }
                        if target_owner == 0 {
                            saw_foreign_coast = true;
                            if context.defender_target.is_some()
                                || context.campaign_target.is_some()
                            {
                                continue;
                            }
                        } else if let Some(target) = self.state.player(target_owner)
                            && (bot_team.is_none() || bot_team != target.team)
                        {
                            saw_foreign_coast = true;
                        }
                        let (category, send) = if target_owner == 0 {
                            let send = (troops * 0.20)
                                .min((troops - max_troops * expand_ratio).max(0.0));
                            if send < self.state.config.attack_cost_neutral {
                                continue;
                            }
                            (0, send)
                        } else {
                            let Some((cat, send)) = self.evaluate_naval_player_target(
                                slot,
                                bot_id,
                                target_owner,
                                troops,
                                max_troops,
                                trigger_met,
                                capped_breakout,
                                team_game,
                                &context,
                                &bot_alliances,
                                bot_team,
                            ) else {
                                continue;
                            };
                            (cat, send)
                        };
                        let neg_prey_score = if target_owner == 0 {
                            0.0
                        } else {
                            -self.ai_target_prey_score(troops, target_owner)
                        };
                        let distance = (source_tile % w).abs_diff(target_tile % w)
                            + (source_tile / w).abs_diff(target_tile / w);
                        let distance_band = distance / 8;
                        let is_better = comp_chosen.is_none_or(
                            |(best_category, best_band, best_neg_score, best_tile, _, _)| {
                                category < best_category
                                    || (category == best_category
                                        && (distance_band < best_band
                                            || (distance_band == best_band
                                                && (neg_prey_score
                                                    .total_cmp(&best_neg_score)
                                                    .is_lt()
                                                    || (neg_prey_score == best_neg_score
                                                        && target_tile < best_tile)))))
                            },
                        );
                        if is_better {
                            comp_chosen = Some((
                                category,
                                distance_band,
                                neg_prey_score,
                                target_tile,
                                target_owner,
                                send,
                            ));
                        }
                    }
                    if let Some((_, _, _, target_tile, target_owner, send)) = comp_chosen {
                        self.bot_naval_cursors[player_index].next_component =
                            (component_index + 1) % cur_len;
                        chosen = Some((component, vec![source_tile], target_tile, target_owner, send));
                    } else if scanned_full_shoreline && !saw_foreign_coast {
                        self.bot_naval_cursors[player_index]
                            .components
                            .remove(component_index);
                        let new_len = self.bot_naval_cursors[player_index].components.len();
                        self.bot_naval_cursors[player_index].next_component = if new_len > 0 {
                            component_index % new_len
                        } else {
                            0
                        };
                    } else {
                        if context.defender_target.is_none()
                            && context.campaign_target.is_none()
                            && scanned_full_shoreline
                            && !saw_foreign_coast
                        {
                            self.bot_naval_empty_until
                                .insert((bot_id, component), self.state.tick.saturating_add(30));
                        }
                        self.bot_naval_cursors[player_index].next_component =
                            (component_index + 1) % cur_len;
                    }
                }
            }
        }

        let Some((chosen_component, mut chosen_sources, target_tile, target_owner, send)) = chosen
        else {
            return (false, blocked_sea_lane);
        };
        let closer_sources = self.water.nearby_shores_filtered(
            &self.state.map,
            chosen_component,
            target_tile,
            BOT_NAVAL_LOCAL_RADIUS,
            8,
            2_048,
            |tile| self.state.map.owner_id(tile % w, tile / w) == bot_id,
        );
        for tile in closer_sources {
            if !chosen_sources.contains(&tile) {
                chosen_sources.push(tile);
            }
        }
        #[cfg(test)]
        {
            self.bot_work.naval_routes_calculated += 1;
        }
        let Ok(route) = crate::warp_fleet::resolve_fleet_route_between_shores(
            &self.state.map,
            &mut self.path_scratch,
            &chosen_sources,
            target_tile,
        ) else {
            return (false, blocked_sea_lane);
        };

        if target_owner != 0
            && let Some(attacker) = self.state.player_mut(bot_id)
        {
            attacker.iq_points = (attacker.iq_points - attack_cost).max(0.0);
        }
        if let Some(slots) = self.bot_naval_slots_used.get_mut(player_index) {
            *slots = slots.saturating_add(1);
        }
        self.cache_bot_route(bot_id, target_tile, route);
        decisions.push(BotDecision {
            bot_id,
            kind: BotDecisionKind::Attack,
            intent: GameplayIntent::LaunchFleet {
                target_tile,
                troops: Some(send),
            },
        });
        (true, blocked_sea_lane)
    }

    #[cfg(test)]
    pub(super) fn maybe_launch_nuke(
        &mut self,
        bot_id: u16,
        decisions: &mut Vec<BotDecision>,
        bot_iq: u32,
        targets: &[u16],
        defender_target: Option<u16>,
    ) {
        self.maybe_launch_nuke_with_shared(
            bot_id,
            decisions,
            bot_iq,
            targets,
            defender_target,
            None,
        );
    }

    pub(super) fn maybe_launch_nuke_with_shared(
        &mut self,
        bot_id: u16,
        decisions: &mut Vec<BotDecision>,
        bot_iq: u32,
        targets: &[u16],
        defender_target: Option<u16>,
        shared: Option<&super::AiTickShared>,
    ) {
        if !self.campaign_allows_action(crate::campaign::CampaignAction::Nuke) {
            return;
        }
        if bot_iq < 100 {
            return;
        }
        let has_launch_city = if shared.is_some_and(|s| s.populated) && !self.building_aggregates_dirty
        {
            self.building_aggregates
                .get(usize::from(bot_id))
                .is_some_and(|agg| agg.silo_levels > 0)
        } else {
            crate::building::player_has_nuclear_launch_city(
                &self.buildings,
                bot_id,
                self.campaign_unlocks.is_some(),
            )
        };
        if !has_launch_city {
            return;
        }

        let legal_targets: Vec<u16> = targets
            .iter()
            .copied()
            .filter(|&target_id| {
                self.state.player(target_id).is_some()
                    && self.ai_target_allowed(bot_id, target_id, defender_target)
            })
            .collect();
        let has_legal_target = defender_target
            .is_some_and(|target_id| targets.contains(&target_id))
            || !legal_targets.is_empty();
        if !has_legal_target {
            return;
        }

        if self.building_aggregates_dirty {
            self.bot_sam_tiles_cache = None;
            self.refresh_building_counts_only();
        }

        let Some(player) = self.state.player(bot_id) else {
            return;
        };
        let gold = player.gold;
        let player_home = player.home;
        let nuke_cost = self.nuclear_price(bot_id, NukeKind::AtomBomb);
        self.refresh_building_grid();
        let silos: Vec<_> = if let Some(shared_data) = shared.filter(|s| s.populated) {
            shared_data
                .buildings_by_owner
                .get(usize::from(bot_id))
                .map(|indices| {
                    indices
                        .iter()
                        .filter_map(|&idx| self.buildings.get(idx).copied())
                        .filter(|b| {
                            (b.kind == BuildingKind::MilitaryCamp
                                && b.active_level() >= BuildingKind::STRATEGIC_LEVEL)
                                || (self.legacy_building_rules
                                    && b.kind == BuildingKind::MissileSilo
                                    && b.active_level() > 0)
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            self.buildings
                .iter()
                .copied()
                .filter(|b| {
                    b.owner_id == bot_id
                        && ((b.kind == BuildingKind::MilitaryCamp
                            && b.active_level() >= BuildingKind::STRATEGIC_LEVEL)
                            || (self.legacy_building_rules
                                && b.kind == BuildingKind::MissileSilo
                                && b.active_level() > 0))
                })
                .collect()
        };
        if silos.is_empty() {
            if self.legacy_building_rules {
                let silo_cost = self
                    .foundation_quote(bot_id, BuildingKind::MissileSilo)
                    .map_or(f64::INFINITY, |(_, cost, _)| cost);
                if gold >= silo_cost + nuke_cost
                    && self.campaign_allows_building(BuildingKind::MissileSilo, 1)
                    && !super::structures::has_pending_build(decisions, bot_id)
                    && let Some((x, y)) = player_home
                {
                    if let Some(target_tile) = crate::building::find_structure_site_near(
                        &self.state.map,
                        bot_id,
                        y * self.state.map.width + x,
                        BuildingKind::MissileSilo,
                        &self.building_grid,
                        &mut self.placement_scratch,
                        true,
                    ) {
                        decisions.push(BotDecision {
                            bot_id,
                            kind: BotDecisionKind::Build,
                            intent: GameplayIntent::BuildStructure {
                                kind: BuildingKind::MissileSilo,
                                target_tile,
                            },
                        });
                    }
                }
            }
            return;
        }
        let silo_charges = |b: &crate::building::Building| -> u8 {
            if b.kind == BuildingKind::MilitaryCamp {
                b.active_level().saturating_sub(4)
            } else {
                b.active_level()
            }
        };
        let max_camp_level = silos.iter().map(|b| b.active_level()).max().unwrap_or(0);
        let charges: usize = silos
            .iter()
            .map(|b| usize::from(self.nuclear_charges(b.id, silo_charges(b))))
            .sum();
        if charges == 0 || gold < nuke_cost {
            return;
        }

        let leader = if let Some(leader) = self.bot_crown_leader {
            leader
        } else {
            let mut leader = 0;
            let mut leader_tiles = 0;
            for p in &self.state.players {
                if p.alive && p.tile_count > leader_tiles {
                    leader = p.id;
                    leader_tiles = p.tile_count;
                }
            }
            self.bot_crown_leader = Some(leader);
            leader
        };

        let primary_target = defender_target
            .filter(|target_id| targets.contains(target_id))
            .or_else(|| {
                if legal_targets.contains(&leader) {
                    Some(leader)
                } else {
                    legal_targets.first().copied()
                }
            });
        let Some(primary_target) = primary_target else {
            return;
        };

        let bot_alliances = self
            .state
            .player(bot_id)
            .map(|p| p.alliances.clone())
            .unwrap_or_default();
        let width = self.state.map.width.max(1);
        self.ensure_sam_tiles_cache();
        let mut enemy_sams: Vec<(u32, u32, u32, usize)> = self
            .bot_sam_tiles_cache
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter_map(|&(sam_tile, sam_owner, range, id, level)| {
                if sam_owner == bot_id || bot_alliances.contains(&sam_owner) {
                    return None;
                }
                let ch = usize::from(self.nuclear_charges(id, level));
                (ch > 0).then_some((sam_tile % width, sam_tile / width, range, ch))
            })
            .collect();
        enemy_sams.sort_unstable_by_key(|&(sx, _, _, _)| sx);
        let max_sam_range = enemy_sams.iter().map(|&(_, _, r, _)| r).max().unwrap_or(0);

        let mut ready_silos: Vec<(u32, u8, usize, u32, u32)> = Vec::new();
        let mut eligible_by_min_lvl = [0usize; 9];
        let mut silo_capacity: usize = 0;
        for silo in &silos {
            let cap = usize::from(silo_charges(silo));
            silo_capacity += cap;
            let ready = usize::from(self.nuclear_charges(silo.id, cap as u8));
            let active_lvl = silo.active_level();
            for (lvl, slot) in eligible_by_min_lvl.iter_mut().enumerate() {
                if self.legacy_building_rules || active_lvl >= lvl as u8 {
                    *slot += ready;
                }
            }
            if ready > 0 {
                ready_silos.push((
                    silo.tile_idx,
                    active_lvl,
                    ready,
                    silo.tile_idx % width,
                    silo.tile_idx / width,
                ));
            }
        }
        let mut launchers: Vec<(u32, u32, u32, usize)> = Vec::with_capacity(ready_silos.len());

        // Find best structure to nuke
        let mut best_score = -1.0;
        let mut best_tile = 0;
        let mut best_kind = NukeKind::AtomBomb;
        let mut best_shots = 1;
        let mut needs_more_charges = false;

        let mirv_in_flight = self.projectiles.iter().any(|p| {
            p.active
                && p.owner_id == bot_id
                && matches!(p.kind, crate::game::ProjectileKind::Nuke { level: 3 | 4 })
        });
        let mirv_price = self.nuclear_price(bot_id, NukeKind::MIRV);
        let can_mirv = self.legacy_building_rules
            || max_camp_level >= NukeKind::MIRV.required_military_camp_level();
        let can_hydro = self.legacy_building_rules
            || max_camp_level >= NukeKind::HydrogenBomb.required_military_camp_level();

        let target_buildings: Vec<crate::building::Building> =
            if let Some(shared_data) = shared.filter(|s| s.populated) {
                shared_data
                    .buildings_by_owner
                    .get(usize::from(primary_target))
                    .map(|indices| {
                        indices
                            .iter()
                            .filter_map(|&idx| self.buildings.get(idx).copied())
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                self.buildings
                    .iter()
                    .copied()
                    .filter(|b| b.owner_id == primary_target)
                    .collect()
            };
        let owners = self.state.map.owner_states();
        let mut target_coords: Vec<(u32, u32)> = target_buildings
            .iter()
            .filter(|b| {
                owners.get(b.tile_idx as usize).is_some_and(|raw| {
                    (raw & crate::map::GameMap::PLAYER_ID_MASK) == primary_target
                })
            })
            .map(|b| (b.tile_idx % width, b.tile_idx / width))
            .collect();
        target_coords.sort_unstable_by_key(|&(ox, _)| ox);

        for b in target_buildings {
            if b.owner_id != primary_target || b.under_construction {
                continue;
            }
            let mut score = match b.kind {
                BuildingKind::City => 25000.0 + 10000.0 * (b.active_level() as f64),
                BuildingKind::Tower => 5000.0 * (b.level as f64),
                BuildingKind::TradingPost => 15000.0 * (b.level as f64),
                BuildingKind::Port => 10000.0 * (b.level as f64),
                BuildingKind::MilitaryCamp => {
                    7000.0 * (b.level as f64)
                        + if b.level >= BuildingKind::STRATEGIC_LEVEL {
                            15000.0
                        } else {
                            0.0
                        }
                }
                BuildingKind::Farm => 9000.0 * (b.level as f64),
                BuildingKind::Factory => 12000.0 * (b.level as f64),
                BuildingKind::SAM | BuildingKind::MissileSilo => 4500.0 * (b.level as f64),
            };

            let bx = b.tile_idx % width;
            let by = b.tile_idx / width;

            // SAM avoidance (X-sorted slice scan)
            let mut covering = 0usize;
            if max_sam_range > 0 {
                let sam_start = enemy_sams
                    .partition_point(|&(sx, _, _, _)| sx < bx.saturating_sub(max_sam_range));
                let sam_x_max = bx.saturating_add(max_sam_range);
                for &(sx, sy, range, ch) in &enemy_sams[sam_start..] {
                    if sx > sam_x_max {
                        break;
                    }
                    if bx.abs_diff(sx).max(by.abs_diff(sy)) <= range {
                        covering += ch;
                    }
                }
            }

            let mut nearby = 0usize;
            let coord_start = target_coords.partition_point(|&(ox, _)| ox < bx.saturating_sub(80));
            let coord_x_max = bx.saturating_add(80);
            for &(ox, oy) in &target_coords[coord_start..] {
                if ox > coord_x_max {
                    break;
                }
                let dy = oy.abs_diff(by);
                if dy <= 80 {
                    let dx = ox.abs_diff(bx);
                    if dx * dx + dy * dy <= 80 * 80 {
                        nearby += 1;
                        if nearby >= 8 {
                            break;
                        }
                    }
                }
            }

            let mut kind = NukeKind::AtomBomb;
            let mut shots = covering + 1;
            let mut salvo_cost = self.nuclear_salvo_price(bot_id, NukeKind::AtomBomb, shots);
            if can_mirv
                && !mirv_in_flight
                && covering >= 2
                && nearby >= 7
                && gold >= mirv_price * 1.4
            {
                kind = NukeKind::MIRV;
                shots = 1;
                salvo_cost = mirv_price;
            } else if can_hydro && nearby >= 3 {
                let hydro_cost = self.nuclear_salvo_price(bot_id, NukeKind::HydrogenBomb, shots);
                if gold >= hydro_cost {
                    kind = NukeKind::HydrogenBomb;
                    salvo_cost = hydro_cost;
                }
            }
            if gold < salvo_cost {
                continue;
            }
            let min_lvl = kind.required_military_camp_level();
            let eligible_charges = eligible_by_min_lvl[usize::from(min_lvl).min(8)];
            if eligible_charges < shots {
                needs_more_charges |= shots > silo_capacity;
                continue;
            }
            score += 3000.0 * nearby as f64;
            if let Some(&count) = self.recent_nuke_targets.get(&(primary_target, b.tile_idx)) {
                score -= 50_000.0 * count as f64;
            }
            if best_score > 0.0 && score <= best_score {
                continue;
            }
            if shots > 1 {
                launchers.clear();
                for &(silo_tile, active_lvl, ready, sx, sy) in &ready_silos {
                    if !self.legacy_building_rules && active_lvl < min_lvl {
                        continue;
                    }
                    launchers.push((
                        sx.abs_diff(bx) + sy.abs_diff(by),
                        silo_tile,
                        crate::execution::sam::sam_tile_distance(silo_tile, b.tile_idx, width)
                            .div_ceil(2),
                        ready,
                    ));
                }
                launchers.sort_unstable();
                let mut available = 0;
                let mut earliest = u32::MAX;
                let mut latest = 0;
                for &(_, _, eta, ready) in &launchers {
                    available += ready;
                    earliest = earliest.min(eta);
                    latest = latest.max(eta);
                    if available >= shots {
                        break;
                    }
                }
                if latest.saturating_sub(earliest) > crate::execution::sam::SAM_COOLDOWN_TICKS / 2 {
                    needs_more_charges = true;
                    continue;
                }
            }

            if score > best_score {
                best_score = score;
                best_tile = b.tile_idx;
                best_kind = kind;
                best_shots = shots;
            }
        }

        if best_score > 0.0 {
            *self
                .recent_nuke_targets
                .entry((primary_target, best_tile))
                .or_default() += 1;
            for _ in 0..best_shots {
                decisions.push(BotDecision {
                    bot_id,
                    kind: BotDecisionKind::Attack,
                    intent: GameplayIntent::LaunchNuke {
                        kind: best_kind,
                        target_tile: best_tile,
                    },
                });
            }
            let p_me = self.state.player_mut(bot_id).unwrap();
            p_me.iq_points -= 15.0; // Assume 15 points
        } else if needs_more_charges
            && !super::structures::has_pending_build(decisions, bot_id)
            && let Some(upgrade) = super::structures::stack_build_decision(
                self,
                bot_id,
                if self.legacy_building_rules {
                    BuildingKind::MissileSilo
                } else {
                    BuildingKind::MilitaryCamp
                },
                gold - nuke_cost,
                if self.legacy_building_rules {
                    BuildingKind::MissileSilo.max_level()
                } else {
                    BuildingKind::MilitaryCamp.max_level()
                },
                shared,
            )
        {
            decisions.push(upgrade);
        }
    }
}

#[cfg(test)]
mod campaign_relationship_tests {
    use super::{campaign_attacks_players, human_betrayal_allowed};
    use crate::protocol::CampaignRelation;

    #[test]
    fn campaign_relation_alone_controls_player_attack_permission() {
        assert!(campaign_attacks_players(
            Some(CampaignRelation::Enemy),
            None,
            false
        ));
        assert!(!campaign_attacks_players(
            Some(CampaignRelation::Enemy),
            Some(false),
            true
        ));
        assert!(campaign_attacks_players(
            Some(CampaignRelation::Enemy),
            Some(true),
            false
        ));
        assert!(!campaign_attacks_players(
            Some(CampaignRelation::Neutral),
            Some(true),
            true
        ));
        assert!(!campaign_attacks_players(
            Some(CampaignRelation::Allied),
            Some(true),
            true
        ));
        assert!(campaign_attacks_players(None, None, true));
        assert!(!campaign_attacks_players(None, None, false));
    }

    #[test]
    fn campaign_allies_never_betray_humans_but_other_bot_rules_stay_intact() {
        assert!(!human_betrayal_allowed(
            true,
            Some(CampaignRelation::Allied)
        ));
        assert!(!human_betrayal_allowed(
            true,
            Some(CampaignRelation::Neutral)
        ));
        assert!(!human_betrayal_allowed(true, Some(CampaignRelation::Enemy)));
        assert!(!human_betrayal_allowed(false, None));
        assert!(human_betrayal_allowed(true, None));
    }
}
