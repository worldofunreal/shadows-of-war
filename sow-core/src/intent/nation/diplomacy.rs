use crate::diplomacy::{
    alliance_can_renew, alliance_propose_roll_cap, is_valid_alliance_target,
    roll_ai_emergency_help_ask, should_reject_traitor_request,
};
use crate::engine::SowEngine;
use crate::player::PlayerType;
use crate::protocol::GameplayIntent;
use crate::rng::NextIntExt;
use wyrand::WyRand;

use super::profile::{AiBehaviorPolicy, AiTier, BotDecision, BotDecisionKind, ai_tier};

const GHOST_ALLIANCE_CHOICE_SALT: u64 = 0x4748_414c_0000_0001;

/// Per-tick reverse index built once before the AI loop to avoid O(Bots * Proposals) scans.
#[derive(Default)]
pub(super) struct AiDiplomacyIndex {
    alliances_by_target: crate::fast_hash::FxHashMap<u16, Vec<u16>>,
    help_calls_by_target: crate::fast_hash::FxHashMap<u16, Vec<usize>>,
    resource_reqs_by_target: crate::fast_hash::FxHashMap<u16, Vec<usize>>,
    pending_ai_alliances_by_target: crate::fast_hash::FxHashMap<u16, usize>,
    pending_ai_requests_by_target: crate::fast_hash::FxHashMap<u16, usize>,
    active_help_callers: crate::fast_hash::FxHashSet<u16>,
    active_resource_proposers: crate::fast_hash::FxHashSet<u16>,
}

impl SowEngine {
    pub(super) fn build_ai_diplomacy_index(&self) -> AiDiplomacyIndex {
        let mut index = AiDiplomacyIndex::default();
        for prop in &self.alliances_proposed {
            index
                .alliances_by_target
                .entry(prop.target)
                .or_default()
                .push(prop.proposer);
            if self
                .state
                .player(prop.proposer)
                .is_some_and(|player| !player.is_live_human())
            {
                *index
                    .pending_ai_alliances_by_target
                    .entry(prop.target)
                    .or_default() += 1;
            }
        }
        for (idx, h) in self.help_calls_proposed.iter().enumerate() {
            index
                .help_calls_by_target
                .entry(h.target)
                .or_default()
                .push(idx);
            index.active_help_callers.insert(h.caller);
            if self
                .state
                .player(h.caller)
                .is_some_and(|player| !player.is_live_human())
            {
                *index
                    .pending_ai_requests_by_target
                    .entry(h.target)
                    .or_default() += 1;
            }
        }
        for (idx, req) in self.resource_requests_proposed.iter().enumerate() {
            index
                .resource_reqs_by_target
                .entry(req.target)
                .or_default()
                .push(idx);
            index.active_resource_proposers.insert(req.proposer);
            if !req.is_trade()
                && self
                    .state
                    .player(req.proposer)
                    .is_some_and(|player| !player.is_live_human())
            {
                *index
                    .pending_ai_requests_by_target
                    .entry(req.target)
                    .or_default() += 1;
            }
        }
        index
    }
}

#[inline]
fn ghost_alliance_rng(seed: u64, ghost_id: u16, other_id: u16, tick: u64) -> WyRand {
    WyRand::new(
        seed ^ u64::from(ghost_id).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ u64::from(other_id).wrapping_mul(0xD6E8_FEB8_6659_FD93)
            ^ tick.wrapping_mul(0xA076_1D64_78BD_642F)
            ^ GHOST_ALLIANCE_CHOICE_SALT,
    )
}

pub(super) fn ghost_alliance_probability(
    my_troops: f64,
    my_tiles: u32,
    other_troops: f64,
    other_tiles: u32,
) -> i32 {
    let my_troops = my_troops.max(1.0);
    let my_tiles = my_tiles.max(1) as f64;
    if other_troops >= my_troops && f64::from(other_tiles) >= my_tiles {
        100
    } else if other_troops >= my_troops * 0.8
        || (f64::from(other_tiles) >= my_tiles * 0.8 && other_troops >= my_troops * 0.5)
    {
        75
    } else {
        25
    }
}

impl SowEngine {
    pub(super) fn nation_scan_neighbors(&mut self, bot_id: u16) -> (Vec<u16>, bool) {
        let mut neighbor_players = std::mem::take(&mut self.placement_scratch.neighbor_scratch);
        neighbor_players.clear();
        let mut has_neutral = false;

        for &(owner, _) in self.state.map.neighbor_entries(bot_id) {
            if owner == 0 {
                has_neutral = true;
            } else {
                neighbor_players.push(owner);
            }
        }

        (neighbor_players, has_neutral)
    }

    #[cfg(test)]
    pub(super) fn nation_run_diplomacy_for_slot(
        &mut self,
        bot: (u16, u32),
        costs: (f64, f64),
        neighbor_players: &[u16],
        has_neutral: bool,
        is_under_attack: bool,
        decisions: &mut Vec<BotDecision>,
    ) {
        self.nation_run_diplomacy_for_slot_indexed(
            bot,
            costs,
            neighbor_players,
            has_neutral,
            is_under_attack,
            None,
            decisions,
        );
    }

    /// Milliseconds a campaign ally takes to answer an alliance request.
    const CAMPAIGN_ALLIANCE_REPLY_MS: f64 = 3000.0;

    fn campaign_alliance_reply_due_for(&self, bot_id: u16, proposer: u16) -> bool {
        let tick_ms = f64::from(self.state.config.tick_rate_ms.max(1.0));
        let wait = (Self::CAMPAIGN_ALLIANCE_REPLY_MS / tick_ms).ceil() as u32;
        let now = self.current_tick_u32();
        self.alliances_proposed.iter().any(|prop| {
            prop.target == bot_id
                && prop.proposer == proposer
                && now >= prop.created_tick.saturating_add(wait)
        })
    }

    /// True once any request to this campaign ally has waited out the reply time.
    pub(super) fn campaign_alliance_reply_due(&self, bot_id: u16) -> bool {
        self.campaign_accepts_alliance_requests_ids.contains(&bot_id)
            && self.alliances_proposed.iter().any(|prop| {
                prop.target == bot_id && self.campaign_alliance_reply_due_for(bot_id, prop.proposer)
            })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn nation_run_diplomacy_for_slot_indexed(
        &mut self,
        bot: (u16, u32),
        costs: (f64, f64),
        neighbor_players: &[u16],
        has_neutral: bool,
        is_under_attack: bool,
        diplomacy_index: Option<&AiDiplomacyIndex>,
        decisions: &mut Vec<BotDecision>,
    ) {
        let (bot_id, bot_iq) = bot;
        let (alliance_cost, send_cost) = costs;
        let uses_probabilistic_diplomacy = self.state.player(bot_id).is_some_and(|player| {
            ai_tier(player.player_type, player.is_ai_controlled)
                .is_some_and(|tier| AiBehaviorPolicy::for_tier(tier).uses_probabilistic_diplomacy)
        });
        // ── Alliance Proposal Evaluation ───────────────────────────────
        let mut proposals_to_accept = Vec::new();
        // (proposer, accepted) pairs for the private personality reaction, fired after
        // the loop because the reaction needs `&mut self` while the loop borrows proposals.
        let mut alliance_reactions: Vec<(u16, bool)> = Vec::new();
        let alliance_proposers: Vec<u16> = match diplomacy_index {
            Some(idx) => idx
                .alliances_by_target
                .get(&bot_id)
                .cloned()
                .unwrap_or_default(),
            None => self
                .alliances_proposed
                .iter()
                .filter(|prop| prop.target == bot_id)
                .map(|prop| prop.proposer)
                .collect(),
        };
        for proposer in alliance_proposers {
            let proposer_ok = self
                .state
                .player(proposer)
                .map(|p| p.alive)
                .unwrap_or(false);
            if proposer_ok {
                let is_teammate = {
                    let p_me = self.state.player(bot_id).unwrap();
                    let p_prop = self.state.player(proposer).unwrap();
                    p_me.team.is_some() && p_me.team == p_prop.team
                };
                if is_teammate {
                    continue;
                }
                if self
                    .campaign_accepts_alliance_requests_ids
                    .contains(&bot_id)
                {
                    if self.campaign_alliance_reply_due_for(bot_id, proposer) {
                        proposals_to_accept.push(proposer);
                    }
                    continue;
                }
                let current_points = self.state.player(bot_id).unwrap().iq_points;
                if current_points >= alliance_cost {
                    let tick = self.current_tick_u32();
                    let mut rng = uses_probabilistic_diplomacy.then(|| {
                        ghost_alliance_rng(self.state.seed, bot_id, proposer, u64::from(tick))
                    });
                    let traitor_roll = if let Some(rng) = rng.as_mut() {
                        rng.next_int(0, 100)
                    } else {
                        self.state
                            .player_mut(bot_id)
                            .unwrap()
                            .bot_rng
                            .next_int(0, 100)
                    };
                    let accept = match (self.state.player(bot_id), self.state.player(proposer)) {
                        (Some(p_me), Some(p_prop))
                            if !should_reject_traitor_request(p_prop, tick, traitor_roll) =>
                        {
                            if uses_probabilistic_diplomacy {
                                let chance = ghost_alliance_probability(
                                    p_me.troops,
                                    p_me.tile_count,
                                    p_prop.troops,
                                    p_prop.tile_count,
                                );
                                rng.as_mut()
                                    .is_some_and(|rng| rng.next_int(0, 100) < chance)
                            } else if bot_iq >= 130 {
                                p_prop.troops >= p_me.troops.max(1.0) * 0.8
                                    && p_prop.tile_count
                                        >= (p_me.tile_count.max(1) as f64 * 0.8) as u32
                            } else if bot_iq >= 100 {
                                p_prop.troops >= p_me.troops.max(1.0) * 0.5
                                    && p_prop.tile_count
                                        >= (p_me.tile_count.max(1) as f64 * 0.5) as u32
                            } else {
                                true
                            }
                        }
                        _ => false,
                    };

                    if accept {
                        proposals_to_accept.push(proposer);
                        if let Some(p_me) = self.state.player_mut(bot_id) {
                            p_me.iq_points -= alliance_cost;
                        }
                    }
                    alliance_reactions.push((proposer, accept));
                }
            }
        }
        for proposer in proposals_to_accept {
            decisions.push(BotDecision {
                bot_id,
                kind: BotDecisionKind::Build,
                intent: GameplayIntent::AcceptAlliance {
                    target_player: proposer,
                },
            });
        }
        for (proposer, accepted) in alliance_reactions {
            self.ai_emote_alliance_request_response(bot_id, proposer, accepted);
        }

        // ── Respond to Emote Help Calls ──────────────────────────
        let help_indices: std::borrow::Cow<'_, [usize]> = match diplomacy_index {
            Some(idx) => idx
                .help_calls_by_target
                .get(&bot_id)
                .map(|v| std::borrow::Cow::Borrowed(v.as_slice()))
                .unwrap_or(std::borrow::Cow::Borrowed(&[])),
            None => std::borrow::Cow::Owned(
                self.help_calls_proposed
                    .iter()
                    .enumerate()
                    .filter_map(|(i, h)| (h.target == bot_id).then_some(i))
                    .collect(),
            ),
        };
        for &idx in help_indices.iter() {
            let Some(h) = self.help_calls_proposed.get(idx) else {
                continue;
            };
            let (caller, target, created_tick, call_id, ghost_decided) = (
                h.caller,
                h.target,
                h.created_tick,
                h.call_id,
                h.ghost_decided,
            );
            if target != bot_id || !self.resources_can_move(bot_id, caller) {
                continue;
            }
            let campaign_auto_accept = self
                .campaign_accepts_alliance_requests_ids
                .contains(&bot_id)
                || (self.state.config.tutorial
                    && self.campaign_relations.get(&bot_id)
                        == Some(&crate::protocol::CampaignRelation::Allied));
            if campaign_auto_accept {
                decisions.push(BotDecision {
                    bot_id,
                    kind: BotDecisionKind::Build,
                    intent: GameplayIntent::AcceptHelpCall {
                        target_player: caller,
                    },
                });
                continue;
            }
            let help_cost = send_cost.min(10.0);
            if uses_probabilistic_diplomacy {
                if ghost_decided {
                    continue;
                }
                let delay = crate::diplomacy::ghost_think_delay_ticks(
                    self.state.seed,
                    bot_id,
                    caller,
                    created_tick,
                    0x4845_4C50,
                );
                let tick = self.current_tick_u32();
                if tick < created_tick.saturating_add(delay) {
                    continue;
                }
                self.help_calls_proposed[idx].ghost_decided = true;
                let caller_under_attack = self.is_player_under_attack(caller);
                let outcome = match (self.state.player(bot_id), self.state.player(caller)) {
                    (Some(p_me), Some(p_caller)) => crate::diplomacy::roll_ghost_help_outcome(
                        self.state.seed,
                        bot_id,
                        caller,
                        call_id,
                        p_me,
                        p_caller,
                        is_under_attack,
                        caller_under_attack,
                        tick,
                    ),
                    _ => crate::diplomacy::GhostHelpOutcome::Ignore,
                };
                match outcome {
                    crate::diplomacy::GhostHelpOutcome::Help => {
                        let current_points = self.state.player(bot_id).map_or(0.0, |p| p.iq_points);
                        if current_points >= help_cost {
                            if let Some(p_me) = self.state.player_mut(bot_id) {
                                p_me.iq_points -= help_cost;
                            }
                            decisions.push(BotDecision {
                                bot_id,
                                kind: BotDecisionKind::Build,
                                intent: GameplayIntent::AcceptHelpCall {
                                    target_player: caller,
                                },
                            });
                        }
                    }
                    crate::diplomacy::GhostHelpOutcome::Ignore => {}
                    crate::diplomacy::GhostHelpOutcome::Decline => {
                        decisions.push(BotDecision {
                            bot_id,
                            kind: BotDecisionKind::Build,
                            intent: GameplayIntent::IgnoreHelpCall {
                                target_player: caller,
                            },
                        });
                    }
                }
            } else {
                let tick = self.current_tick_u32();
                let caller_under_attack = self.is_player_under_attack(caller);
                let help_yes = match (self.state.player(bot_id), self.state.player(caller)) {
                    (Some(p_me), Some(p_caller)) => crate::diplomacy::roll_bot_help_decision(
                        self.state.seed,
                        bot_id,
                        caller,
                        call_id,
                        p_me,
                        p_caller,
                        is_under_attack,
                        caller_under_attack,
                        tick,
                    ),
                    _ => false,
                };
                let current_points = self.state.player(bot_id).map_or(0.0, |p| p.iq_points);
                if help_yes && current_points >= help_cost {
                    if let Some(p_me) = self.state.player_mut(bot_id) {
                        p_me.iq_points -= help_cost;
                    }
                    decisions.push(BotDecision {
                        bot_id,
                        kind: BotDecisionKind::Build,
                        intent: GameplayIntent::AcceptHelpCall {
                            target_player: caller,
                        },
                    });
                } else {
                    decisions.push(BotDecision {
                        bot_id,
                        kind: BotDecisionKind::Build,
                        intent: GameplayIntent::IgnoreHelpCall {
                            target_player: caller,
                        },
                    });
                }
            }
        }

        // ── Respond to Resource Requests ─────────────────────────
        // Ghosts pause briefly like human players before deciding and may ignore;
        // regular Bots answer immediately on their turn.
        {
            let req_indices: std::borrow::Cow<'_, [usize]> = match diplomacy_index {
                Some(idx) => idx
                    .resource_reqs_by_target
                    .get(&bot_id)
                    .map(|v| std::borrow::Cow::Borrowed(v.as_slice()))
                    .unwrap_or(std::borrow::Cow::Borrowed(&[])),
                None => std::borrow::Cow::Owned(
                    self.resource_requests_proposed
                        .iter()
                        .enumerate()
                        .filter_map(|(i, r)| (r.target == bot_id).then_some(i))
                        .collect(),
                ),
            };
            for &idx in req_indices.iter() {
                let Some(req) = self.resource_requests_proposed.get(idx) else {
                    continue;
                };
                if req.target != bot_id {
                    continue;
                }
                let requester = req.proposer;
                let is_friendly = self
                    .state
                    .player(bot_id)
                    .map(|p| {
                        p.alliances.contains(&requester)
                            || (p.team.is_some()
                                && p.team == self.state.player(requester).and_then(|r| r.team))
                    })
                    .unwrap_or(false);
                if !is_friendly {
                    continue;
                }

                let campaign_auto_accept = !req.is_trade()
                    && (self
                        .campaign_accepts_alliance_requests_ids
                        .contains(&bot_id)
                        || (self.state.config.tutorial
                            && self.campaign_relations.get(&bot_id)
                                == Some(&crate::protocol::CampaignRelation::Allied)));
                if !campaign_auto_accept
                    && uses_probabilistic_diplomacy
                    && !(req.is_trade() && !self.trade_settles(req))
                {
                    if self.ghost_resource_request_ignored.contains(&(
                        requester,
                        bot_id,
                        req.created_tick,
                    )) {
                        continue;
                    }
                    let delay = crate::diplomacy::ghost_think_delay_ticks(
                        self.state.seed,
                        bot_id,
                        requester,
                        req.created_tick,
                        0x5245_5155,
                    );
                    if self.current_tick_u32() < req.created_tick.saturating_add(delay) {
                        continue;
                    }
                    let outcome = match (self.state.player(bot_id), self.state.player(requester)) {
                        (Some(p_me), Some(p_req)) => {
                            crate::diplomacy::roll_ghost_resource_request_outcome(
                                self.state.seed,
                                bot_id,
                                requester,
                                req.created_tick,
                                p_me,
                                p_req,
                                req.troops,
                                is_under_attack,
                            )
                        }
                        _ => crate::diplomacy::GhostHelpOutcome::Ignore,
                    };
                    match outcome {
                        crate::diplomacy::GhostHelpOutcome::Help => {
                            let current_points = self.state.player(bot_id).unwrap().iq_points;
                            if current_points >= send_cost {
                                if let Some(p_me) = self.state.player_mut(bot_id) {
                                    p_me.iq_points -= send_cost;
                                }
                                decisions.push(BotDecision {
                                    bot_id,
                                    kind: BotDecisionKind::Build,
                                    intent: GameplayIntent::AcceptResourceRequest {
                                        target_player: requester,
                                    },
                                });
                            }
                        }
                        crate::diplomacy::GhostHelpOutcome::Ignore => {
                            self.ghost_resource_request_ignored.insert((
                                requester,
                                bot_id,
                                req.created_tick,
                            ));
                        }
                        crate::diplomacy::GhostHelpOutcome::Decline => {
                            decisions.push(BotDecision {
                                bot_id,
                                kind: BotDecisionKind::Build,
                                intent: GameplayIntent::RejectResourceRequest {
                                    target_player: requester,
                                },
                            });
                        }
                    }
                    break;
                }
                // A trade the bot cannot settle now is declined instead of retried forever.
                let accept = if campaign_auto_accept {
                    true
                } else if req.is_trade() && !self.trade_settles(req) {
                    false
                } else if bot_iq >= 130 {
                    if let (Some(p_me), Some(p_req)) =
                        (self.state.player(bot_id), self.state.player(requester))
                    {
                        p_me.troops >= p_req.troops * 2.0
                    } else {
                        false
                    }
                } else if bot_iq >= 100 {
                    self.state
                        .player(bot_id)
                        .map(|p| p.troops > p.max_troops * 0.4 || p.gold > 100_000.0)
                        .unwrap_or(false)
                } else {
                    // Low IQ: always accept
                    true
                };

                if accept {
                    let current_points = self.state.player(bot_id).unwrap().iq_points;
                    if campaign_auto_accept {
                        decisions.push(BotDecision {
                            bot_id,
                            kind: BotDecisionKind::Build,
                            intent: GameplayIntent::AcceptResourceRequest {
                                target_player: requester,
                            },
                        });
                    } else if current_points >= send_cost {
                        if let Some(p_me) = self.state.player_mut(bot_id) {
                            p_me.iq_points -= send_cost;
                        }
                        decisions.push(BotDecision {
                            bot_id,
                            kind: BotDecisionKind::Build,
                            intent: GameplayIntent::AcceptResourceRequest {
                                target_player: requester,
                            },
                        });
                    }
                } else {
                    decisions.push(BotDecision {
                        bot_id,
                        kind: BotDecisionKind::Build,
                        intent: GameplayIntent::RejectResourceRequest {
                            target_player: requester,
                        },
                    });
                }
                break;
            }
        }

        // ── Proactive Emergency Aid (extreme emergencies only, strict 30s AI cooldown, 30% roll) ──
        let has_active_help_call = diplomacy_index
            .map(|idx| idx.active_help_callers.contains(&bot_id))
            .unwrap_or_else(|| self.help_calls_proposed.iter().any(|h| h.caller == bot_id));
        let has_active_resource_req = diplomacy_index
            .map(|idx| idx.active_resource_proposers.contains(&bot_id))
            .unwrap_or_else(|| {
                self.resource_requests_proposed
                    .iter()
                    .any(|r| r.proposer == bot_id)
            });
        if self.playing_ticks >= 450
            && self.can_ai_ask_for_help(bot_id)
            && !has_active_help_call
            && !has_active_resource_req
            && let Some(p_me) = self.state.player(bot_id)
            && p_me.alive
            && p_me.has_spawned
            && p_me.max_troops > 0.0
        {
            let troop_ratio = p_me.troops / p_me.max_troops;
            let has_hostile_neighbor = neighbor_players.iter().any(|&nid| {
                !self.resources_can_move(bot_id, nid) && !p_me.alliances.contains(&nid)
            });
            // Ghosts/Nations also cry for help when incoming troops overwhelm them (>=3x),
            // reusing this same emergency path and its unified 30s ask cooldown.
            let personality_tier = matches!(
                ai_tier(p_me.player_type, p_me.is_ai_controlled),
                Some(AiTier::Ghost | AiTier::Nation)
            );
            let overwhelmed = personality_tier && {
                let incoming: f64 = self
                    .ai_attack_index
                    .get(bot_id as usize)
                    .map(|indices| {
                        indices
                            .iter()
                            .filter_map(|&i| self.attacks.get(i))
                            .filter(|a| {
                                !a.retreating
                                    && !p_me.alliances.contains(&a.owner_id)
                                    // Tribe pressure never triggers personality emotes.
                                    && self.state.player(a.owner_id).is_some_and(|o| {
                                        !matches!(
                                            ai_tier(o.player_type, o.is_ai_controlled),
                                            Some(AiTier::Tribe)
                                        )
                                    })
                            })
                            .map(|a| a.troops)
                            .sum()
                    })
                    .unwrap_or(0.0);
                incoming > 0.0 && incoming >= p_me.troops * 3.0
            };
            let extreme_emergency = (is_under_attack && troop_ratio < 0.35)
                || (troop_ratio < 0.12 && has_hostile_neighbor)
                || overwhelmed;

            if extreme_emergency {
                let can_send_help_call = self.can_trigger_help_call(bot_id)
                    && crate::emote::can_ai_express(p_me, &self.state.phase)
                    && p_me.active_emote.is_none()
                    && self.state.players.iter().any(|other| {
                        other.is_live_human()
                            && other.alive
                            && self.resources_can_move(other.id, bot_id)
                            && self.ai_human_recipient_ready_with_pending_count(
                                other.id,
                                diplomacy_index.map(|index| {
                                    index
                                        .pending_ai_requests_by_target
                                        .get(&other.id)
                                        .copied()
                                        .unwrap_or(0)
                                }),
                            )
                    });

                let mut resource_request_target: Option<(u16, f64, f64)> = None;
                if !can_send_help_call && !p_me.alliances.is_empty() {
                    // Prioritize live human allies ready to receive another aid ask.
                    for &ally_id in &p_me.alliances {
                        if let Some(p_ally) = self.state.player(ally_id)
                            && p_ally.alive
                            && p_ally.is_live_human()
                            && self.resources_can_move(bot_id, ally_id)
                            && self.can_send_resource_request(bot_id, ally_id)
                            && self.ai_human_recipient_ready_with_pending_count(
                                ally_id,
                                diplomacy_index.map(|index| {
                                    index
                                        .pending_ai_requests_by_target
                                        .get(&ally_id)
                                        .copied()
                                        .unwrap_or(0)
                                }),
                            )
                        {
                            let ask_gold = (p_ally.gold * 0.10).floor().max(0.0);
                            let ask_troops = (p_ally.troops * 0.10).floor().max(0.0);
                            if ask_gold > 0.0 || ask_troops > 0.0 {
                                resource_request_target = Some((ally_id, ask_gold, ask_troops));
                                break;
                            }
                        }
                    }
                    // Fallback to AI allies.
                    if resource_request_target.is_none() {
                        for &ally_id in &p_me.alliances {
                            if let Some(p_ally) = self.state.player(ally_id)
                                && p_ally.alive
                                && !p_ally.is_live_human()
                                && self.resources_can_move(bot_id, ally_id)
                                && self.can_send_resource_request(bot_id, ally_id)
                            {
                                let ask_gold = (p_ally.gold * 0.10).floor().max(0.0);
                                let ask_troops = (p_ally.troops * 0.10).floor().max(0.0);
                                if ask_gold > 0.0 || ask_troops > 0.0 {
                                    resource_request_target = Some((ally_id, ask_gold, ask_troops));
                                    break;
                                }
                            }
                        }
                    }
                }

                if can_send_help_call || resource_request_target.is_some() {
                    let tick_u32 = self.current_tick_u32();
                    if roll_ai_emergency_help_ask(self.state.seed, bot_id, tick_u32) {
                        if can_send_help_call {
                            self.trigger_help_call(bot_id);
                            if self.help_calls_proposed.iter().any(|h| h.caller == bot_id) {
                                // Public personality emote via express_ai; the unified 30s ask
                                // cooldown above already paces it (soft cooldown bypassed).
                                self.ai_emote_emit(bot_id, crate::emote::EmoteKind::Help, false);
                            }
                        } else if let Some((target, ask_gold, ask_troops)) = resource_request_target
                        {
                            decisions.push(BotDecision {
                                bot_id,
                                kind: BotDecisionKind::Build,
                                intent: GameplayIntent::RequestResources {
                                    target_player: target,
                                    gold: ask_gold,
                                    troops: ask_troops,
                                },
                            });
                        }
                    } else {
                        // Stay silent this emergency cycle and respect the full 30s AI cooldown.
                        self.mark_ai_help_ask_cooldown(bot_id);
                    }
                } else {
                    // Stagger retries when all recipients are cooling down/full/depleted so bots
                    // do not pool behind the gate and stampede in lockstep when a slot frees up.
                    let tick_u32 = self.current_tick_u32();
                    let backoff_ticks = crate::diplomacy::roll_ai_pacing_ticks(
                        self.state.seed,
                        bot_id,
                        0,
                        tick_u32,
                        crate::diplomacy::AI_THROTTLED_RETRY_MIN_TICKS,
                        crate::diplomacy::AI_THROTTLED_RETRY_MAX_TICKS,
                        0x5448_524F_5454_4C45,
                    );
                    self.extend_ai_ask_cooldown(bot_id, None, backoff_ticks);
                }
            }
        }

        // ── Proactive Resource Sharing (IQ 120+, every 20-60s) ────
        if bot_iq >= 120 {
            let share_interval = {
                let mut rng = WyRand::new(
                    self.state
                        .seed
                        .wrapping_add(bot_id as u64)
                        .wrapping_add(7919),
                );
                rng.next_int(400, 1200) as u64
            };
            if self.state.tick > share_interval && self.state.tick.is_multiple_of(share_interval) {
                let share_chance = (60i32 - bot_iq as i32 / 3).clamp(10, 50);
                let roll = self
                    .state
                    .player_mut(bot_id)
                    .unwrap()
                    .bot_rng
                    .next_int(0, 100);
                if roll < share_chance {
                    let current_points = self.state.player(bot_id).unwrap().iq_points;
                    if current_points >= send_cost {
                        let mut ally_to_help = None;
                        if let Some(p_me) = self.state.player(bot_id) {
                            let has_surplus =
                                p_me.gold > 100_000.0 || p_me.troops > p_me.max_troops * 0.4;
                            if has_surplus {
                                for &ally_id in &p_me.alliances {
                                    if let Some(p_ally) = self.state.player(ally_id)
                                        && p_ally.alive
                                        && (p_ally.troops < p_ally.max_troops * 0.3
                                            || p_ally.troops <= 500.0)
                                    {
                                        ally_to_help = Some(ally_id);
                                        break;
                                    }
                                }
                            }
                        }
                        if let Some(ally_id) = ally_to_help {
                            // Random % of troops (5-15%) and gold (10-25%)
                            let p_me = self.state.player_mut(bot_id).unwrap();
                            let troop_pct = p_me.bot_rng.next_int(5, 15) as f64 / 100.0;
                            let gold_pct = p_me.bot_rng.next_int(10, 25) as f64 / 100.0;
                            let troops_avail = p_me.troops;
                            let gold_avail = p_me.gold;
                            p_me.iq_points -= send_cost;
                            let send_troops = (troops_avail * troop_pct).floor().max(50.0);
                            let send_gold = (gold_avail * gold_pct).floor();
                            decisions.push(BotDecision {
                                bot_id,
                                kind: BotDecisionKind::Build,
                                intent: GameplayIntent::SendResources {
                                    target_player: ally_id,
                                    gold: send_gold,
                                    troops: send_troops,
                                },
                            });
                        }
                    }
                }
            }
        }

        // ── Propose Alliances ──────────────────────────────────────────
        let current_points = self.state.player(bot_id).unwrap().iq_points;
        let expand_first = has_neutral && !is_under_attack;
        let has_live_human_neighbor = neighbor_players.iter().any(|&neighbor| {
            self.state
                .player(neighbor)
                .is_some_and(|player| player.is_live_human())
        });

        if self
            .campaign_can_request_alliance
            .get(&bot_id)
            .copied()
            .unwrap_or(true)
            && current_points >= alliance_cost
            && !neighbor_players.is_empty()
            && (!expand_first || has_live_human_neighbor)
        {
            let mut proposed_target = None;
            let (me_alliances, me_troops, me_tile_count) = {
                let p_me = self.state.player(bot_id).unwrap();
                (p_me.alliances.clone(), p_me.troops, p_me.tile_count)
            };

            let max_alliances = if bot_iq >= 130 {
                1
            } else if bot_iq >= 100 {
                3
            } else {
                5
            };

            let mut rng = uses_probabilistic_diplomacy
                .then(|| ghost_alliance_rng(self.state.seed, bot_id, bot_id, self.state.tick));
            let start_index = rng
                .as_mut()
                .map(|rng| rng.next_int(0, neighbor_players.len() as i32) as usize)
                .unwrap_or(0);

            for visit_index in 0..neighbor_players.len() {
                let neighbor =
                    neighbor_players[(start_index + visit_index) % neighbor_players.len()];
                let (neigh_alive, neigh_troops, neigh_tile_count, neigh_is_live_human) =
                    match self.state.player(neighbor) {
                        Some(pn) => (pn.alive, pn.troops, pn.tile_count, pn.is_live_human()),
                        None => continue,
                    };
                if neigh_alive {
                    if expand_first && !neigh_is_live_human {
                        continue;
                    }
                    let is_teammate = {
                        let p_me = self.state.player(bot_id).unwrap();
                        let p_neigh = self.state.player(neighbor).unwrap();
                        p_me.team.is_some() && p_me.team == p_neigh.team
                    };
                    let (is_allied, can_renew) = {
                        let p_me = self.state.player(bot_id).unwrap();
                        let allied = p_me.alliances.contains(&neighbor);
                        let remaining_ticks = p_me.alliance_timers.get(&neighbor).copied();
                        (allied, alliance_can_renew(allied, remaining_ticks))
                    };
                    let neigh_type = self
                        .state
                        .player(neighbor)
                        .map(|p| p.player_type)
                        .unwrap_or(PlayerType::Bot);
                    let valid_target = is_valid_alliance_target(bot_id, neighbor, neigh_type);
                    let can_send = self.can_send_alliance_request(bot_id, neighbor)
                        && (!neigh_is_live_human
                            || self.campaign_unlocks.is_some()
                            || self.state.config.tutorial
                            || self.ai_human_alliance_recipient_ready_with_pending_count(
                                neighbor,
                                diplomacy_index.map(|index| {
                                    index
                                        .pending_ai_alliances_by_target
                                        .get(&neighbor)
                                        .copied()
                                        .unwrap_or(0)
                                }),
                            ));

                    let has_room = me_alliances.len() < max_alliances;
                    let should_propose = (has_room && !is_allied && !is_teammate) || can_renew;

                    if should_propose && valid_target && can_send {
                        let roll = if let Some(rng) = rng.as_mut() {
                            rng.next_int(0, 100)
                        } else {
                            let p_me = self.state.player_mut(bot_id).unwrap();
                            p_me.bot_rng.next_int(0, 100)
                        };
                        let roll_cap = alliance_propose_roll_cap(bot_id, bot_iq, can_renew);

                        let meets_threshold = if can_renew {
                            roll < roll_cap
                        } else if uses_probabilistic_diplomacy {
                            let chance = ghost_alliance_probability(
                                me_troops,
                                me_tile_count,
                                neigh_troops,
                                neigh_tile_count,
                            );
                            roll < roll_cap * chance / 100
                        } else if bot_iq >= 130 {
                            let me_troops_val = me_troops.max(1.0);
                            let me_tiles_val = me_tile_count.max(1);
                            roll < roll_cap
                                && neigh_troops >= me_troops_val * 0.8
                                && neigh_tile_count >= (me_tiles_val as f64 * 0.8) as u32
                        } else if bot_iq >= 100 {
                            let me_troops_val = me_troops.max(1.0);
                            let me_tiles_val = me_tile_count.max(1);
                            roll < roll_cap
                                && neigh_troops >= me_troops_val * 0.5
                                && neigh_tile_count >= (me_tiles_val as f64 * 0.5) as u32
                        } else {
                            roll < roll_cap
                        };

                        if meets_threshold {
                            proposed_target = Some(neighbor);
                            break;
                        }
                    }
                }
            }

            if let Some(neighbor) = proposed_target {
                if let Some(p_me) = self.state.player_mut(bot_id) {
                    p_me.iq_points -= alliance_cost;
                }
                decisions.push(BotDecision {
                    bot_id,
                    kind: BotDecisionKind::Build,
                    intent: GameplayIntent::ProposeAlliance {
                        target_player: neighbor,
                    },
                });
            }
        }
    }
}
