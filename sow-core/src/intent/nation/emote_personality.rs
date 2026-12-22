//! Autonomous personality emotes for Ghosts and Nations (never Tribes, never live humans).
//!
//! Maps the openfrontio `NationEmojiBehavior` feel onto SoW's four emotes: periodic
//! probabilistic checks plus hooks on the bot's own actions, reactions to player
//! actions (alliance proposals, donations, insults) and reciprocity to fresh human
//! emotes. Interpersonal emotes are always bot→human (aimed at one human, public like
//! every AI emote); unaimed ones are the bot's own moments
//! (brag, victory, idle, overwhelmed). Every roll is seeded from
//! `engine.seed + bot_id + tick` (replay-safe) and both anti-spam cooldowns live in
//! the serialized engine state, never in per-think scratch. Emotes only: no relation,
//! diplomacy or balance side effects.

use crate::emote::EmoteKind;
use crate::engine::{SowEngine, TutorialBeat};
use crate::game::GamePhase;
use crate::game_config::AiEmoteTuning;
use crate::protocol::GameplayIntent;
use crate::rng::NextIntExt;
use wyrand::WyRand;

use super::profile::{AiTier, ai_tier};

/// Cadence salt keeps the personality interval independent of the think scheduler.
const EMOTE_CADENCE_SALT: u64 = 0x454D_4F54_455F_4341;
const SALT_BRAG: u64 = 0x4252_4147_0000_0001;
const SALT_MOCK: u64 = 0x4D4F_434B_0000_0002;
const SALT_GREET: u64 = 0x4752_4545_5400_0003;
const SALT_CHARM: u64 = 0x4348_4152_4D00_0004;
const SALT_IDLE: u64 = 0x4944_4C45_0000_0005;
const SALT_THREAT: u64 = 0x5448_5245_4154_0006;
const SALT_VICTORY: u64 = 0x5649_4354_4F52_0007;
const SALT_ALLIANCE_MOCK: u64 = 0x414C_4D4F_434B_0008;
const SALT_ALLIANCE_FEAR: u64 = 0x414C_4645_4152_0009;
const SALT_AID: u64 = 0x4149_4400_0000_000A;

/// Deterministic `1 in n` roll (`n <= 1` always fires), seeded like `roll_ai_emergency_help_ask`.
fn emote_roll_one_in(seed: u64, bot_id: u16, tick: u64, salt: u64, n: u32) -> bool {
    if n <= 1 {
        return true;
    }
    let mut rng = WyRand::new(
        seed ^ u64::from(bot_id).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ tick.wrapping_mul(0xD6E8_FEB8_6659_FD93)
            ^ salt,
    );
    rng.next_int(0, n as i32) == 0
}

/// Deterministic percent roll (`pct >= 100` always fires, `0` never).
fn emote_roll_pct(seed: u64, bot_id: u16, tick: u64, salt: u64, pct: u32) -> bool {
    if pct >= 100 {
        return true;
    }
    if pct == 0 {
        return false;
    }
    let mut rng = WyRand::new(
        seed ^ u64::from(bot_id).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ tick.wrapping_mul(0xD6E8_FEB8_6659_FD93)
            ^ salt,
    );
    rng.next_int(0, 100) < pct as i32
}

impl SowEngine {
    /// Personality is for Ghosts and Nations only: never Tribes, never live humans.
    fn ai_emote_tier_ok(&self, bot_id: u16) -> bool {
        self.state.player(bot_id).is_some_and(|p| {
            matches!(
                ai_tier(p.player_type, p.is_ai_controlled),
                Some(AiTier::Ghost | AiTier::Nation)
            ) && p.alive
                && !self.campaign_halted_ids.contains(&p.id)
        })
    }

    /// Interpersonal emotes are always bot→human: only live humans are valid
    /// targets, never other Ghosts/Nations and never Tribes (openfrontio rule).
    fn ai_emote_target_ok(&self, target: u16) -> bool {
        self.state
            .player(target)
            .is_some_and(|p| p.alive && p.is_live_human())
    }

    /// Starts one personality emote and marks both anti-spam layers, without checking
    /// any cooldown (the caller gates). `private = true` keeps the emote strictly between
    /// `bot_id` and `directed_to` (e.g. alliance celebrations).
    fn ai_emote_start(&mut self, bot_id: u16, kind: EmoteKind, directed_to: Option<u16>) -> bool {
        self.ai_emote_start_inner(bot_id, kind, directed_to, false)
    }

    fn ai_emote_start_inner(
        &mut self,
        bot_id: u16,
        kind: EmoteKind,
        directed_to: Option<u16>,
        private: bool,
    ) -> bool {
        if let Some(target) = directed_to
            && !self
                .state
                .player(target)
                .is_some_and(|p| p.alive && p.is_live_human())
        {
            return false;
        }
        let cfg = self.state.config.ai.emote;
        let tick = self.state.tick;
        let seed = self.state.seed;
        let tick_u32 = self.current_tick_u32();
        let phase = self.state.phase.clone();
        let Some(player) = self.state.player_mut(bot_id) else {
            return false;
        };
        if !crate::emote::can_ai_express(player, &phase) {
            return false;
        }
        match (directed_to, private) {
            (Some(target), true) => {
                crate::emote::express_ai_private(player, kind, target, &phase, tick, seed)
            }
            (Some(target), false) => {
                crate::emote::express_ai_directed(player, kind, target, &phase, tick, seed)
            }
            (None, _) => crate::emote::express_ai(player, kind, &phase, tick, seed),
        }
        self.ai_emote_window_until
            .insert(bot_id, tick_u32.saturating_add(cfg.hard_window_ticks));
        self.ai_emote_cooldown_until
            .insert(bot_id, tick_u32.saturating_add(cfg.soft_cooldown_ticks));
        true
    }

    /// Emits one broadcast personality emote (a bot's own moment). The hard ~5s window
    /// always applies; `soft_gate` also applies the per-bot cooldown. Returns whether
    /// an emote was started.
    pub(crate) fn ai_emote_emit(&mut self, bot_id: u16, kind: EmoteKind, soft_gate: bool) -> bool {
        self.ai_emote_emit_inner(bot_id, kind, None, soft_gate, false)
    }

    /// Emits one personality emote aimed at a live human. Public like any AI emote.
    /// Same anti-spam layers as the broadcast path.
    pub(crate) fn ai_emote_emit_directed(
        &mut self,
        bot_id: u16,
        kind: EmoteKind,
        target: u16,
        soft_gate: bool,
    ) -> bool {
        self.ai_emote_emit_inner(bot_id, kind, Some(target), soft_gate, false)
    }

    fn ai_emote_emit_private(
        &mut self,
        bot_id: u16,
        kind: EmoteKind,
        target: u16,
        soft_gate: bool,
    ) -> bool {
        self.ai_emote_emit_inner(bot_id, kind, Some(target), soft_gate, true)
    }

    fn ai_emote_emit_inner(
        &mut self,
        bot_id: u16,
        kind: EmoteKind,
        directed_to: Option<u16>,
        soft_gate: bool,
        private: bool,
    ) -> bool {
        let tick_u32 = self.current_tick_u32();
        if self
            .ai_emote_window_until
            .get(&bot_id)
            .is_some_and(|&until| until > tick_u32)
        {
            return false;
        }
        if soft_gate
            && self
                .ai_emote_cooldown_until
                .get(&bot_id)
                .is_some_and(|&until| until > tick_u32)
        {
            return false;
        }
        self.ai_emote_start_inner(bot_id, kind, directed_to, private)
    }

    /// Periodic personality sweep, invoked from `execute_ai_think` with its own per-bot
    /// cadence (independent of the combat/build think schedule, runs even when no bot acts).
    pub(super) fn ai_emote_personality_pass(&mut self) {
        let cfg = self.state.config.ai.emote;
        if !cfg.enabled || self.state.phase != GamePhase::Playing {
            return;
        }
        let tick = self.state.tick;
        let tick_u32 = self.current_tick_u32();
        if self.state.config.tutorial {
            self.ai_emote_tutorial_pass();
        }
        let fresh = u64::from(cfg.reciprocate_fresh_ticks);
        let min = cfg.check_window[0].max(1);
        let max = cfg.check_window[1].max(min);
        let mut due: Vec<u16> = Vec::new();
        let mut fresh_human_emotes: Vec<(u16, EmoteKind, Option<crate::protocol::Team>)> =
            Vec::new();
        let mut active_human_traitors: Vec<u16> = Vec::new();
        for p in &self.state.players {
            if p.is_live_human() {
                if p.alive && p.has_spawned {
                    if fresh > 0
                        && let Some(emote) = p.active_emote
                        && !emote.scripted
                        && tick.saturating_sub(emote.started_tick) <= fresh
                    {
                        fresh_human_emotes.push((p.id, emote.kind, p.team));
                    }
                    if crate::diplomacy::is_traitor_active(p, tick_u32) {
                        active_human_traitors.push(p.id);
                    }
                }
                continue;
            }
            if !matches!(
                ai_tier(p.player_type, p.is_ai_controlled),
                Some(AiTier::Ghost | AiTier::Nation)
            ) {
                continue;
            }
            if !p.alive || !p.has_spawned || self.campaign_halted_ids.contains(&p.id) {
                continue;
            }
            let mut rng = WyRand::new(
                self.state
                    .seed
                    .wrapping_add(u64::from(p.id))
                    .wrapping_add(EMOTE_CADENCE_SALT),
            );
            let interval = rng.next_int(min as i32, max as i32 + 1).max(1) as u64;
            let offset = rng.next_int(0, interval as i32) as u64;
            if tick % interval == offset {
                due.push(p.id);
            }
        }
        for bot_id in due {
            self.ai_emote_personality_check(
                bot_id,
                cfg,
                &fresh_human_emotes,
                &active_human_traitors,
            );
        }
    }

    /// One bot's probabilistic situation check. First matching trigger wins (the hard
    /// window allows a single emote per check).
    fn ai_emote_personality_check(
        &mut self,
        bot_id: u16,
        cfg: AiEmoteTuning,
        fresh_human_emotes: &[(u16, EmoteKind, Option<crate::protocol::Team>)],
        active_human_traitors: &[u16],
    ) {
        let tick = self.state.tick;
        let tick_u32 = self.current_tick_u32();
        if self
            .ai_emote_window_until
            .get(&bot_id)
            .is_some_and(|&until| until > tick_u32)
        {
            return;
        }
        let soft_ready = self
            .ai_emote_cooldown_until
            .get(&bot_id)
            .is_none_or(|&until| until <= tick_u32);

        // Reciprocity answers fresh human emotes even inside the soft cooldown.
        if let Some((kind, human_id)) =
            self.ai_emote_reciprocity(bot_id, fresh_human_emotes)
        {
            self.ai_emote_emit_directed(bot_id, kind, human_id, false);
            return;
        }
        if !soft_ready {
            return;
        }

        // Brag: #1 in tiles (low probability). Own moment → public broadcast.
        if emote_roll_one_in(self.state.seed, bot_id, tick, SALT_BRAG, cfg.brag_chance)
            && self.ai_emote_is_tile_leader(bot_id)
            && self.ai_emote_emit(bot_id, EmoteKind::Celebrate, true)
        {
            return;
        }

        // Mock a human traitor — only the most hostile bot, no pile-on. Aimed at that human.
        if !active_human_traitors.is_empty()
            && emote_roll_one_in(
                self.state.seed,
                bot_id,
                tick,
                SALT_MOCK,
                cfg.traitor_mock_chance,
            )
            && let Some(traitor_id) =
                self.ai_emote_traitor_mock_target(bot_id, active_human_traitors)
            && self.ai_emote_emit_directed(bot_id, EmoteKind::Threat, traitor_id, true)
        {
            return;
        }

        // Early-game greeting to a nearby human. Aimed at that human.
        if self.playing_ticks <= cfg.early_greet_ticks
            && emote_roll_one_in(self.state.seed, bot_id, tick, SALT_GREET, cfg.greet_chance)
            && let Some(neighbor_id) = self.ai_emote_nearby_human(bot_id)
            && self.ai_emote_emit_directed(bot_id, EmoteKind::Greet, neighbor_id, true)
        {
            return;
        }

        // Charm a human ally. Aimed at that human.
        if emote_roll_one_in(self.state.seed, bot_id, tick, SALT_CHARM, cfg.charm_chance)
            && let Some(ally_id) = self.ai_emote_human_ally(bot_id)
            && self.ai_emote_emit_directed(bot_id, EmoteKind::Greet, ally_id, true)
        {
            return;
        }

        // Spontaneous friendly idle.
        if emote_roll_one_in(
            self.state.seed,
            bot_id,
            tick,
            SALT_IDLE,
            cfg.idle_greet_chance,
        ) {
            self.ai_emote_emit(bot_id, EmoteKind::Greet, true);
        }
    }

    /// Answers a fresh emote from a nearby or allied live human aimed
    /// back at that human: Threat→Threat, Greet→Greet, Celebrate→Celebrate, Help→Greet.
    /// Emote only, no relation changes. The freshness window (< hard window) guarantees
    /// one answer per human emote event.
    fn ai_emote_reciprocity(
        &mut self,
        bot_id: u16,
        fresh_human_emotes: &[(u16, EmoteKind, Option<crate::protocol::Team>)],
    ) -> Option<(EmoteKind, u16)> {
        if fresh_human_emotes.is_empty() {
            return None;
        }
        for &(human_id, kind, human_team) in fresh_human_emotes {
            let allied_or_team = {
                let Some(me) = self.state.player(bot_id) else {
                    return None;
                };
                me.alliances.contains(&human_id)
                    || (me.team.is_some() && me.team == human_team)
            };
            if !allied_or_team
                && !self
                    .state
                    .map
                    .neighbor_entries(bot_id)
                    .iter()
                    .any(|&(id, _)| id == human_id)
            {
                continue;
            }
            return Some((
                match kind {
                    EmoteKind::Threat => EmoteKind::Threat,
                    EmoteKind::Greet => EmoteKind::Greet,
                    EmoteKind::Celebrate => EmoteKind::Celebrate,
                    EmoteKind::Help => EmoteKind::Greet,
                },
                human_id,
            ));
        }
        None
    }

    /// Strict tile leader (ties broken by lowest id, matching the winner tie-break).
    fn ai_emote_is_tile_leader(&self, bot_id: u16) -> bool {
        let Some(me) = self.state.player(bot_id) else {
            return false;
        };
        me.tile_count > 0
            && !self.state.players.iter().any(|p| {
                p.id != bot_id
                    && (p.tile_count > me.tile_count
                        || (p.tile_count == me.tile_count && p.id < bot_id))
            })
    }

    /// Only the most hostile Ghost/Nation mocks each human traitor (openfrontio avoids
    /// pile-on). Hostility proxy without relation scores: bordering the traitor first,
    /// then largest territory, then lowest id. Returns the traitor this bot mocks.
    fn ai_emote_traitor_mock_target(
        &mut self,
        bot_id: u16,
        traitors: &[u16],
    ) -> Option<u16> {
        if traitors.is_empty() {
            return None;
        }
        for &traitor_id in traitors {
            let traitor_team = self.state.player(traitor_id).and_then(|p| p.team);
            let candidates: Vec<u16> = self
                .state
                .players
                .iter()
                .filter(|p| {
                    matches!(
                        ai_tier(p.player_type, p.is_ai_controlled),
                        Some(AiTier::Ghost | AiTier::Nation)
                    ) && p.alive
                        && !self.campaign_halted_ids.contains(&p.id)
                        && !p.alliances.contains(&traitor_id)
                        && !(p.team.is_some() && p.team == traitor_team)
                })
                .map(|p| p.id)
                .collect();
            let mut best: Option<(u16, bool, u32)> = None;
            for cid in candidates {
                let borders = self
                    .state
                    .map
                    .neighbor_entries(cid)
                    .iter()
                    .any(|&(id, _)| id == traitor_id);
                let tiles = self.state.player(cid).map_or(0, |p| p.tile_count);
                let better = match best {
                    None => true,
                    Some((bid, bb, bt)) => {
                        (borders, tiles, std::cmp::Reverse(cid)) > (bb, bt, std::cmp::Reverse(bid))
                    }
                };
                if better {
                    best = Some((cid, borders, tiles));
                }
            }
            if best.is_some_and(|(id, _, _)| id == bot_id) {
                return Some(traitor_id);
            }
        }
        None
    }

    fn ai_emote_nearby_human(&mut self, bot_id: u16) -> Option<u16> {
        let neighbors: Vec<u16> = self
            .state
            .map
            .neighbor_entries(bot_id)
            .iter()
            .map(|&(id, _)| id)
            .collect();
        neighbors.into_iter().find(|&id| {
            self.state
                .player(id)
                .is_some_and(|p| p.is_live_human() && p.alive)
        })
    }

    fn ai_emote_human_ally(&self, bot_id: u16) -> Option<u16> {
        let me = self.state.player(bot_id)?;
        me.alliances.iter().copied().find(|&id| {
            self.state
                .player(id)
                .is_some_and(|p| p.is_live_human() && p.alive)
        })
    }

    /// Action hooks at the single decision-apply choke point of `execute_ai_think`:
    /// attacking a live human Threatens them (unprovoked more often than
    /// retaliation); betraying a human ally Threatens them, otherwise the
    /// bot's own betrayal moment broadcasts. Alliance formation Greets from
    /// `form_campaign_alliance`.
    pub(crate) fn ai_emote_on_action(&mut self, bot_id: u16, intent: &GameplayIntent) {
        let cfg = self.state.config.ai.emote;
        if !cfg.enabled || !self.ai_emote_tier_ok(bot_id) {
            return;
        }
        let tick = self.state.tick;
        match intent {
            GameplayIntent::Attack(attack) => {
                let target = attack.target_owner;
                if target != 0 && target != bot_id && self.ai_emote_target_ok(target) {
                    self.ai_emote_threat_attack(bot_id, target, cfg, tick);
                }
            }
            GameplayIntent::LaunchFleet { target_tile, .. } => {
                let w = self.state.map.width;
                if w == 0 {
                    return;
                }
                let target = self.state.map.owner_id(target_tile % w, target_tile / w);
                if target != 0 && target != bot_id && self.ai_emote_target_ok(target) {
                    self.ai_emote_threat_attack(bot_id, target, cfg, tick);
                }
            }
            GameplayIntent::BreakAlliance { target_player } => {
                let target = *target_player;
                if self.ai_emote_target_ok(target) {
                    if self.state.config.tutorial {
                        self.ai_emote_start(bot_id, EmoteKind::Threat, Some(target));
                    } else {
                        self.ai_emote_emit_directed(bot_id, EmoteKind::Threat, target, true);
                    }
                } else {
                    self.ai_emote_emit(bot_id, EmoteKind::Threat, true);
                }
            }
            _ => {}
        }
    }

    fn ai_emote_threat_attack(&mut self, bot_id: u16, target: u16, cfg: AiEmoteTuning, tick: u64) {
        // Retaliation when the target is actively attacking us; otherwise unprovoked.
        let retaliating = self
            .ai_attack_index
            .get(bot_id as usize)
            .is_some_and(|indices| {
                indices.iter().any(|&i| {
                    self.attacks
                        .get(i)
                        .is_some_and(|a| a.owner_id == target && !a.retreating)
                })
            });
        let pct = if retaliating {
            cfg.threat_retaliation_pct
        } else {
            cfg.threat_attack_pct
        };
        if emote_roll_pct(self.state.seed, bot_id, tick, SALT_THREAT, pct) {
            // Hard window only: attack Threats must not set the soft cooldown, or they
            // starve the periodic variety (brag/greet/charm) and only Threat ever shows.
            self.ai_emote_emit_directed(bot_id, EmoteKind::Threat, target, false);
        }
    }

    /// Tutorial-only: a map hero (Ghost/Nation, never Tribes) answers the player once per
    /// `beat` with the emote that fits it, aimed at that player. Same emote, text and
    /// avatar face as the normal game; no roll, so every lesson action gets its reaction.
    /// Returns whether the beat is settled.
    pub(crate) fn ai_emote_tutorial_react(
        &mut self,
        bot_id: u16,
        human_id: u16,
        beat: TutorialBeat,
    ) -> bool {
        if !self.state.config.tutorial
            || !self.state.config.ai.emote.enabled
            || !self.ai_emote_tier_ok(bot_id)
            || !self.ai_emote_target_ok(human_id)
            || self.tutorial_reacted.contains(&(human_id, bot_id, beat))
        {
            return false;
        }
        let (kind, private) = match beat {
            TutorialBeat::Contact | TutorialBeat::Request => (EmoteKind::Greet, false),
            TutorialBeat::Attacked | TutorialBeat::Betrayal => (EmoteKind::Threat, false),
            TutorialBeat::Eaten => (EmoteKind::Help, false),
            TutorialBeat::AidAccepted => (EmoteKind::Celebrate, true),
            TutorialBeat::AidRejected => (EmoteKind::Threat, true),
        };
        let tick = self.state.tick;
        let tick_rate_ms = self.state.config.tick_rate_ms;
        // A scripted lesson exchange owns the hero's face; the beat is settled without a second emote.
        let scripted_active = self.state.player(bot_id).is_some_and(|p| {
            p.active_emote
                .is_some_and(|e| e.scripted && !e.expired(tick, tick_rate_ms))
        });
        if scripted_active || self.ai_emote_start_inner(bot_id, kind, Some(human_id), private) {
            self.tutorial_reacted.insert((human_id, bot_id, beat));
            return true;
        }
        false
    }

    /// Tutorial-only periodic beats: first border contact, and a hero losing land to the
    /// player's attack. Both are cheap scans (neighbor entries, the live attack list).
    fn ai_emote_tutorial_pass(&mut self) {
        let humans: Vec<u16> = self
            .state
            .players
            .iter()
            .filter(|p| p.is_live_human() && p.alive && p.has_spawned)
            .map(|p| p.id)
            .collect();
        for human_id in humans {
            let neighbors: Vec<u16> = self
                .state
                .map
                .neighbor_entries(human_id)
                .iter()
                .map(|&(id, _)| id)
                .filter(|&id| id != 0)
                .collect();
            for bot_id in neighbors {
                self.ai_emote_tutorial_react(bot_id, human_id, TutorialBeat::Contact);
            }
        }
        // Eaten: a live attack by the player against a hero that already lost a tenth of its peak land.
        let eaten: Vec<(u16, u16)> = self
            .attacks
            .iter()
            .filter(|a| a.troops > 0.0 && !a.retreating)
            .filter_map(|a| {
                let hero = self.state.player(a.target_owner)?;
                (hero.max_tile_count > 0 && hero.tile_count * 10 <= hero.max_tile_count * 9)
                    .then_some((a.target_owner, a.owner_id))
            })
            .collect();
        for (bot_id, human_id) in eaten {
            self.ai_emote_tutorial_react(bot_id, human_id, TutorialBeat::Eaten);
        }
    }

    /// Private alliance-formed reaction (canonical formation point, both directions):
    /// visible only to the two parties involved (never public, never shown to third parties).
    /// In tutorial matches, map heroes celebrate (`EmoteKind::Celebrate`) without being
    /// gated by prior greeting cooldowns. Bot↔bot alliances stay silent.
    pub(crate) fn ai_emote_alliance_formed(&mut self, a: u16, b: u16) {
        if !self.state.config.ai.emote.enabled {
            return;
        }
        let tutorial = self.state.config.tutorial;
        for (bot_id, other) in [(a, b), (b, a)] {
            if self.ai_emote_tier_ok(bot_id)
                && self
                    .state
                    .player(other)
                    .is_some_and(|p| p.alive && p.is_live_human())
            {
                if tutorial {
                    self.ai_emote_start_inner(bot_id, EmoteKind::Celebrate, Some(other), true);
                } else {
                    self.ai_emote_emit_private(bot_id, EmoteKind::Greet, other, true);
                }
            }
        }
    }

    /// R3: react to a live human's alliance proposal at the bot's accept/reject decision
    /// point, aimed at the proposer. Rejection (traitor or too weak relative to us)
    /// mocks with a Threat; accepting a proposer who is attacking us or dwarfs us cries
    /// Help. Friendly acceptance Greets at formation (`ai_emote_alliance_formed`).
    /// Emote only: no relation, diplomacy or balance side effects.
    pub(crate) fn ai_emote_alliance_request_response(
        &mut self,
        bot_id: u16,
        proposer: u16,
        accepted: bool,
    ) {
        let cfg = self.state.config.ai.emote;
        if !cfg.enabled || !self.ai_emote_tier_ok(bot_id) {
            return;
        }
        if !self
            .state
            .player(proposer)
            .is_some_and(|p| p.alive && p.is_live_human())
        {
            return;
        }
        let tick = self.state.tick;
        if !accepted {
            if emote_roll_pct(
                self.state.seed,
                bot_id,
                tick,
                SALT_ALLIANCE_MOCK,
                cfg.alliance_mock_pct,
            ) {
                self.ai_emote_emit_directed(bot_id, EmoteKind::Threat, proposer, true);
            }
            return;
        }
        // Fear proxy from existing diplomatic signals: the proposer is attacking us,
        // or is at least twice our troop strength.
        let threatened = self.attacks.iter().any(|a| {
            a.owner_id == proposer && a.target_owner == bot_id && a.troops > 0.0 && !a.retreating
        }) || self
            .fleets
            .iter()
            .any(|f| f.owner_id == proposer && f.target_owner == bot_id && f.troops > 0.0)
            || self
                .state
                .player(bot_id)
                .zip(self.state.player(proposer))
                .is_some_and(|(me, other)| other.troops >= me.troops.max(1.0) * 2.0);
        if threatened
            && emote_roll_pct(
                self.state.seed,
                bot_id,
                tick,
                SALT_ALLIANCE_FEAR,
                cfg.alliance_fear_pct,
            )
        {
            self.ai_emote_emit_directed(bot_id, EmoteKind::Help, proposer, true);
        }
    }

    /// R3: thank (or mock) a live human's donation/assist, aimed at the giver.
    /// Generous aid Celebrates, ordinary aid Greets, a laughable amount Threatens.
    /// Emote only: no relation, diplomacy or balance side effects.
    pub(crate) fn ai_emote_on_human_aid(
        &mut self,
        bot_id: u16,
        human_id: u16,
        gold: f64,
        troops: f64,
    ) {
        let cfg = self.state.config.ai.emote;
        if !cfg.enabled || !self.ai_emote_tier_ok(bot_id) {
            return;
        }
        if gold <= 0.0 && troops <= 0.0 {
            return;
        }
        if !self
            .state
            .player(human_id)
            .is_some_and(|p| p.alive && p.is_live_human())
        {
            return;
        }
        let max_troops = self
            .state
            .player(bot_id)
            .map_or(0.0, |p| p.max_troops)
            .max(1.0);
        let (kind, pct) = if troops < max_troops * 0.01 && gold < 100.0 {
            (EmoteKind::Threat, cfg.aid_mock_pct)
        } else if troops >= max_troops * 0.10 || gold >= 1000.0 {
            (EmoteKind::Celebrate, cfg.aid_thanks_pct)
        } else {
            (EmoteKind::Greet, cfg.aid_thanks_pct)
        };
        if emote_roll_pct(self.state.seed, bot_id, self.state.tick, SALT_AID, pct) {
            self.ai_emote_emit_private(bot_id, kind, human_id, true);
        }
    }

    /// Private reaction from a Ghost/Nation requester when a live human accepts or rejects
    /// its resource request. Guaranteed (no roll, bypasses soft cooldown) in tutorials, and
    /// reliable (normal anti-spam window only) in multiplayer/normal matches.
    pub(crate) fn ai_emote_on_resource_request_response(
        &mut self,
        bot_id: u16,
        human_id: u16,
        accepted: bool,
    ) {
        if self.state.config.tutorial {
            let beat = if accepted {
                TutorialBeat::AidAccepted
            } else {
                TutorialBeat::AidRejected
            };
            self.ai_emote_tutorial_react(bot_id, human_id, beat);
            return;
        }
        let cfg = self.state.config.ai.emote;
        if !cfg.enabled || !self.ai_emote_tier_ok(bot_id) || !self.ai_emote_target_ok(human_id) {
            return;
        }
        let kind = if accepted {
            EmoteKind::Celebrate
        } else {
            EmoteKind::Threat
        };
        self.ai_emote_emit_private(bot_id, kind, human_id, true);
    }

    /// Victory confirmation (`end_game`, phase still Playing): the winning bot celebrates,
    /// and a human winner is congratulated — in FFA only by the largest Ghost/Nation, in
    /// Teams by every surviving one (openfrontio pattern). Bypasses the spam cooldowns:
    /// this is the terminal moment of the match.
    pub(crate) fn ai_emote_victory(
        &mut self,
        winner_id: u16,
        winning_team: Option<crate::protocol::Team>,
    ) {
        let cfg = self.state.config.ai.emote;
        if !cfg.enabled {
            return;
        }
        let tick = self.state.tick;
        let winner_is_human = self
            .state
            .player(winner_id)
            .is_some_and(|p| p.is_live_human());
        let team_game = self.state.config.game_mode != "FFA";
        let bots: Vec<u16> = self
            .state
            .players
            .iter()
            .filter(|p| {
                matches!(
                    ai_tier(p.player_type, p.is_ai_controlled),
                    Some(AiTier::Ghost | AiTier::Nation)
                ) && p.alive
                    && !self.campaign_halted_ids.contains(&p.id)
            })
            .map(|p| p.id)
            .collect();
        let mut largest: Option<(u16, u32)> = None;
        for &id in &bots {
            let tiles = self.state.player(id).map_or(0, |p| p.tile_count);
            if largest.is_none_or(|(lid, lt)| tiles > lt || (tiles == lt && id < lid)) {
                largest = Some((id, tiles));
            }
        }
        for bot_id in bots {
            let me_team = self.state.player(bot_id).and_then(|p| p.team);
            let won = bot_id == winner_id || (winning_team.is_some() && me_team == winning_team);
            if won {
                if emote_roll_pct(
                    self.state.seed,
                    bot_id,
                    tick,
                    SALT_VICTORY,
                    cfg.victory_celebrate_pct,
                ) {
                    // Own victory moment → public broadcast.
                    self.ai_emote_start(bot_id, EmoteKind::Celebrate, None);
                }
            } else if winner_is_human {
                let congratulate = team_game || largest.is_some_and(|(id, _)| id == bot_id);
                if congratulate {
                    // Interpersonal congratulations → aimed at the human winner.
                    self.ai_emote_start(bot_id, EmoteKind::Celebrate, Some(winner_id));
                }
            }
        }
    }
}
