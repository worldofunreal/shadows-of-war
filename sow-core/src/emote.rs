//! Fixed player communication.

use serde::{Deserialize, Serialize};

pub const EMOTE_DURATION_SECS: f32 = 3.0;
pub const EMOTE_SEND_COOLDOWN_SECS: f32 = 1.0;
pub const EMOTE_CYCLE_TIMEOUT_SECS: f32 = 10.0;
pub const EMOTE_CYCLE_SIZE: u8 = 6;
pub const EMOTE_VARIANT_COUNT: usize = 3;

/// Order matches the four cells of every hero sheet, read left-to-right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(usize)]
pub enum AvatarExpression {
    Happy,
    Calm,
    Fear,
    Angry,
}

impl AvatarExpression {
    pub const ALL: [Self; 4] = [Self::Happy, Self::Calm, Self::Fear, Self::Angry];

    /// File-name form, the same name the web shell receives through serde.
    pub fn id(self) -> &'static str {
        match self {
            Self::Happy => "happy",
            Self::Calm => "calm",
            Self::Fear => "fear",
            Self::Angry => "angry",
        }
    }
}

/// Published path of a hero face, relative to the asset root. Calm is the static portrait; the
/// publisher crops every face from the hero sheet, and the radial and nameplates load these files.
pub fn hero_portrait_path(art_slug: &str, expression: AvatarExpression) -> String {
    match expression {
        AvatarExpression::Calm => format!("gameplay/avatars/{art_slug}.webp"),
        _ => format!(
            "gameplay/avatars/expressions/{art_slug}_{}.webp",
            expression.id()
        ),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(usize)]
pub enum EmoteKind {
    Greet,
    Help,
    Threat,
    Celebrate,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct EmoteDefinition {
    pub kind: EmoteKind,
    pub expression: AvatarExpression,
    pub menu_key: &'static str,
    pub bubble_key: &'static str,
    pub notice_key: &'static str,
    pub fallback: &'static str,
}

pub const EMOTES: [EmoteDefinition; 4] = [
    EmoteDefinition {
        kind: EmoteKind::Greet,
        expression: AvatarExpression::Calm,
        menu_key: "hud.emote_greet",
        bubble_key: "hud.emote_greet_message",
        notice_key: "hud.emote_greet_notice",
        fallback: "Greetings!",
    },
    EmoteDefinition {
        kind: EmoteKind::Help,
        expression: AvatarExpression::Fear,
        menu_key: "hud.emote_help",
        bubble_key: "hud.emote_help_message",
        notice_key: "hud.emote_help_notice",
        fallback: "Help!",
    },
    EmoteDefinition {
        kind: EmoteKind::Threat,
        expression: AvatarExpression::Angry,
        menu_key: "hud.emote_threat",
        bubble_key: "hud.emote_threat_message",
        notice_key: "hud.emote_threat_notice",
        fallback: "Prepare yourself!",
    },
    EmoteDefinition {
        kind: EmoteKind::Celebrate,
        expression: AvatarExpression::Happy,
        menu_key: "hud.emote_celebrate",
        bubble_key: "hud.emote_celebrate_message",
        notice_key: "hud.emote_celebrate_notice",
        fallback: "Victory!",
    },
];

impl EmoteKind {
    pub const fn definition(self) -> &'static EmoteDefinition {
        &EMOTES[self as usize]
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Greet => "greet",
            Self::Help => "help",
            Self::Threat => "threat",
            Self::Celebrate => "celebrate",
        }
    }
}

/// Per-player, serialized emote cooldown and independent shuffled line cycles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum AutoEmoteEvent {
    /// Player clicked/tapped to attack another player or tribe (not wilderness).
    AttackOrdered = 0,
    /// Player lost territory tiles to a non-allied enemy.
    TerritoryLost = 1,
    /// Two players formed an alliance.
    AllianceFormed = 2,
    /// A player accepted a resource request (private Celebrate to the pair).
    AidAccepted = 3,
    /// A player rejected a resource request (private Threat to the pair).
    AidRejected = 4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoEmoteRule {
    pub event: AutoEmoteEvent,
    pub emote: EmoteKind,
    /// Higher priority may replace a lower-priority active automatic emote.
    pub priority: u8,
    /// Minimum seconds before the same event can re-trigger for this player.
    pub cooldown_secs: f32,
    /// Whether the emote records `directed_to`.
    pub directed: bool,
    /// If true, only the speaker and `directed_to` see the emote (never third-party allies/team).
    pub only_directed: bool,
    /// If true (unit-bark style), repeated clicks rotate hero lines and escalate to annoyed lines.
    pub escalates_on_repeat: bool,
}

pub const AUTO_EMOTE_RULES: [AutoEmoteRule; 5] = [
    AutoEmoteRule {
        event: AutoEmoteEvent::AttackOrdered,
        emote: EmoteKind::Threat,
        priority: 2,
        cooldown_secs: 0.9,
        directed: true,
        only_directed: false,
        escalates_on_repeat: true,
    },
    AutoEmoteRule {
        event: AutoEmoteEvent::TerritoryLost,
        emote: EmoteKind::Help,
        priority: 3,
        cooldown_secs: 6.0,
        directed: false,
        only_directed: false,
        escalates_on_repeat: false,
    },
    AutoEmoteRule {
        event: AutoEmoteEvent::AllianceFormed,
        emote: EmoteKind::Celebrate,
        priority: 4,
        cooldown_secs: 1.0,
        directed: true,
        only_directed: true,
        escalates_on_repeat: false,
    },
    AutoEmoteRule {
        event: AutoEmoteEvent::AidAccepted,
        emote: EmoteKind::Celebrate,
        priority: 4,
        cooldown_secs: 1.0,
        directed: true,
        only_directed: true,
        escalates_on_repeat: false,
    },
    AutoEmoteRule {
        event: AutoEmoteEvent::AidRejected,
        emote: EmoteKind::Threat,
        priority: 4,
        cooldown_secs: 1.0,
        directed: true,
        only_directed: true,
        escalates_on_repeat: false,
    },
];

pub const fn auto_emote_rule(event: AutoEmoteEvent) -> &'static AutoEmoteRule {
    &AUTO_EMOTE_RULES[event as usize]
}

const AUTO_EMOTE_BURST_WINDOW_SECS: f32 = 6.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmotePlayerState {
    pub cooldown_until_tick: u64,
    pub sends_in_cycle: u8,
    variant_order: [[u8; EMOTE_VARIANT_COUNT]; 4],
    variant_cursor: [u8; 4],
    variant_cycle: [u32; 4],
    auto_last_tick: [u64; 5],
    auto_priority: u8,
    auto_burst_count: u8,
}

impl Default for EmotePlayerState {
    fn default() -> Self {
        Self {
            cooldown_until_tick: 0,
            sends_in_cycle: 0,
            variant_order: [[0, 1, 2]; 4],
            variant_cursor: [EMOTE_VARIANT_COUNT as u8; 4],
            variant_cycle: [0; 4],
            auto_last_tick: [0; 5],
            auto_priority: 0,
            auto_burst_count: 0,
        }
    }
}

impl EmotePlayerState {
    fn next_variant(&mut self, kind: EmoteKind, seed: u64) -> u8 {
        let index = kind as usize;
        if self.variant_cursor[index] as usize >= EMOTE_VARIANT_COUNT {
            let mut order = [0, 1, 2];
            let mut random = seed
                ^ (index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
                ^ u64::from(self.variant_cycle[index]).rotate_left(29);
            for position in (1..EMOTE_VARIANT_COUNT).rev() {
                let value = splitmix64(&mut random);
                let other = (value % (position as u64 + 1)) as usize;
                order.swap(position, other);
            }
            self.variant_order[index] = order;
            self.variant_cursor[index] = 0;
            self.variant_cycle[index] = self.variant_cycle[index].wrapping_add(1);
        }
        let cursor = self.variant_cursor[index] as usize;
        self.variant_cursor[index] += 1;
        self.variant_order[index][cursor]
    }

    pub fn cooldown_ticks_remaining(&self, tick: u64) -> u32 {
        self.cooldown_until_tick
            .saturating_sub(tick)
            .min(u64::from(u32::MAX)) as u32
    }
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut value = *state;
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveEmote {
    pub kind: EmoteKind,
    /// The next line in this speaker's shuffled cycle for this emote kind.
    #[serde(default)]
    pub variant: u8,
    /// The player's escalating repeat-selection line, after three regular emotes.
    #[serde(default)]
    pub annoyed_variant: Option<u8>,
    pub pinned: bool,
    /// Campaign lines speak to the player even when the speaker is an enemy.
    #[serde(default)]
    pub scripted: bool,
    /// Broadcast AI personality emotes: every viewer of the nameplate sees them.
    #[serde(default)]
    pub public: bool,
    /// Who the emote answers (`None` = nobody in particular). Limits visibility when `only_directed`.
    #[serde(default)]
    pub directed_to: Option<u16>,
    /// If true, only the speaker and `directed_to` see the emote/expression (private pair event).
    #[serde(default)]
    pub only_directed: bool,
    pub started_tick: u64,
    pub event_id: u64,
}

impl ActiveEmote {
    pub fn age_seconds(self, tick: u64, tick_rate_ms: f32) -> f32 {
        tick.saturating_sub(self.started_tick) as f32 * tick_rate_ms / 1000.0
    }

    pub fn expired(self, tick: u64, tick_rate_ms: f32) -> bool {
        !self.pinned && self.age_seconds(tick, tick_rate_ms) >= EMOTE_DURATION_SECS
    }
}

/// Starts `kind` over `player`, replacing any current emote; `None` clears it.
pub fn express(
    player: &mut crate::player::Player,
    kind: Option<EmoteKind>,
    pinned: bool,
    scripted: bool,
    tick: u64,
) {
    let seed = u64::from(player.id).rotate_left(32) ^ tick ^ player.emote_event_id;
    express_with_seed(player, kind, pinned, scripted, tick, seed);
}

fn express_with_seed(
    player: &mut crate::player::Player,
    kind: Option<EmoteKind>,
    pinned: bool,
    scripted: bool,
    tick: u64,
    seed: u64,
) {
    player.active_emote = match kind {
        Some(kind) => {
            player.emote_event_id = player.emote_event_id.wrapping_add(1);
            let variant = if scripted {
                0
            } else {
                player
                    .emote_state
                    .next_variant(kind, seed ^ u64::from(player.id))
            };
            Some(ActiveEmote {
                kind,
                variant,
                annoyed_variant: None,
                pinned,
                scripted,
                public: false,
                directed_to: None,
                only_directed: false,
                started_tick: tick,
                event_id: player.emote_event_id,
            })
        }
        None => None,
    };
}

/// Applies the server-authoritative cadence for a human emote and starts it if available.
pub fn express_human(
    player: &mut crate::player::Player,
    kind: EmoteKind,
    pinned: bool,
    phase: &crate::game::GamePhase,
    tick: u64,
    tick_rate_ms: f32,
    seed: u64,
) -> bool {
    if !can_express(player, phase) || tick < player.emote_state.cooldown_until_tick {
        return false;
    }
    if player.emote_state.sends_in_cycle >= EMOTE_CYCLE_SIZE {
        player.emote_state.sends_in_cycle = 0;
    }
    let annoyed_variant = player
        .emote_state
        .sends_in_cycle
        .checked_sub(EMOTE_VARIANT_COUNT as u8)
        .filter(|variant| *variant < EMOTE_VARIANT_COUNT as u8);
    let variant_seed = seed ^ u64::from(player.id).rotate_left(32) ^ tick ^ player.emote_event_id;
    express_with_seed(player, Some(kind), pinned, false, tick, variant_seed);
    if let Some(active) = player.active_emote.as_mut() {
        active.annoyed_variant = annoyed_variant;
    }
    player.emote_state.sends_in_cycle += 1;
    let seconds = if player.emote_state.sends_in_cycle >= EMOTE_CYCLE_SIZE {
        EMOTE_CYCLE_TIMEOUT_SECS
    } else {
        EMOTE_SEND_COOLDOWN_SECS
    };
    let tick_rate_ms = if tick_rate_ms.is_finite() && tick_rate_ms > 0.0 {
        f64::from(tick_rate_ms)
    } else {
        100.0
    };
    let cooldown_ticks = (f64::from(seconds) * 1000.0 / tick_rate_ms).ceil().max(1.0) as u64;
    player.emote_state.cooldown_until_tick = tick.saturating_add(cooldown_ticks);
    player.emote_state.auto_priority = 0;
    true
}

/// Evaluates the centralized auto-emote rule table for a human player event.
/// Preserves pinned/scripted campaign lines and manual emotes, rotates the hero's
/// three unique variants, and escalates to annoyed lines on rapid repeated orders.
pub fn express_auto_rule(
    player: &mut crate::player::Player,
    event: AutoEmoteEvent,
    directed_to: Option<u16>,
    phase: &crate::game::GamePhase,
    tick: u64,
    tick_rate_ms: f32,
    seed: u64,
) -> bool {
    if !can_express(player, phase) {
        return false;
    }
    let rule = auto_emote_rule(event);
    let idx = event as usize;
    let tick_ms = if tick_rate_ms.is_finite() && tick_rate_ms > 0.0 {
        tick_rate_ms
    } else {
        100.0
    };
    let last_tick = player.emote_state.auto_last_tick[idx];
    let elapsed_secs = tick.saturating_sub(last_tick) as f32 * tick_ms / 1000.0;
    if last_tick > 0 && elapsed_secs < rule.cooldown_secs {
        return false;
    }
    if let Some(active) = player.active_emote {
        if active.pinned || active.scripted {
            return false;
        }
        if !active.expired(tick, tick_ms) {
            let current_priority = player.emote_state.auto_priority;
            if current_priority == 0 || rule.priority < current_priority {
                return false;
            }
            if rule.priority == current_priority && !rule.escalates_on_repeat {
                return false;
            }
        }
    }
    let annoyed_variant = if rule.escalates_on_repeat {
        if last_tick > 0 && elapsed_secs <= AUTO_EMOTE_BURST_WINDOW_SECS {
            player.emote_state.auto_burst_count =
                (player.emote_state.auto_burst_count + 1) % EMOTE_CYCLE_SIZE;
        } else {
            player.emote_state.auto_burst_count = 0;
        }
        player
            .emote_state
            .auto_burst_count
            .checked_sub(EMOTE_VARIANT_COUNT as u8)
            .filter(|variant| *variant < EMOTE_VARIANT_COUNT as u8)
    } else {
        None
    };
    let variant_seed = seed ^ u64::from(player.id).rotate_left(32) ^ tick ^ player.emote_event_id;
    express_with_seed(player, Some(rule.emote), false, false, tick, variant_seed);
    if let Some(active) = player.active_emote.as_mut() {
        active.directed_to = if rule.directed { directed_to } else { None };
        active.only_directed = rule.only_directed && active.directed_to.is_some();
        active.annoyed_variant = annoyed_variant;
    }
    player.emote_state.auto_last_tick[idx] = tick;
    player.emote_state.auto_priority = rule.priority;
    true
}

/// Starts an event-driven human emote without consuming the player's manual-send cooldown.
/// Automatic reactions use the same shuffled three-line cycle and stay visible to the
/// recipient and the speaker's existing allies/team.
pub fn express_automatic_human(
    player: &mut crate::player::Player,
    kind: EmoteKind,
    directed_to: Option<u16>,
    phase: &crate::game::GamePhase,
    tick: u64,
    tick_rate_ms: f32,
    seed: u64,
) -> bool {
    if !can_express(player, phase)
        || player
            .active_emote
            .is_some_and(|active| active.pinned || !active.expired(tick, tick_rate_ms))
    {
        return false;
    }
    let variant_seed = seed ^ u64::from(player.id).rotate_left(32) ^ tick ^ player.emote_event_id;
    express_with_seed(player, Some(kind), false, false, tick, variant_seed);
    if let Some(active) = player.active_emote.as_mut() {
        active.directed_to = directed_to;
    }
    true
}

pub fn can_express(player: &crate::player::Player, phase: &crate::game::GamePhase) -> bool {
    matches!(phase, crate::game::GamePhase::Playing)
        && player.player_type == crate::player::PlayerType::Human
        && player.alive
        && player.has_spawned
        && !player.is_ai_controlled
}

/// Whether an AI-controlled player (Ghost, Nation, or Tribe) can express an autonomous emote.
pub fn can_ai_express(player: &crate::player::Player, phase: &crate::game::GamePhase) -> bool {
    matches!(phase, crate::game::GamePhase::Playing)
        && player.alive
        && player.has_spawned
        && (player.is_ai_controlled || player.player_type != crate::player::PlayerType::Human)
}

/// Starts an autonomous personality emote for an AI-controlled player (Ghost, Nation, Tribe).
/// The bubble is public: anyone who sees the nameplate sees it, enemies included.
/// Human emotes keep their ally/team privacy because `express` leaves `public = false`.
pub fn express_ai(
    player: &mut crate::player::Player,
    kind: EmoteKind,
    phase: &crate::game::GamePhase,
    tick: u64,
    seed: u64,
) {
    if !can_ai_express(player, phase) {
        return;
    }
    express_with_seed(player, Some(kind), false, false, tick, seed);
    if let Some(emote) = player.active_emote.as_mut() {
        emote.public = true;
    }
}

/// Starts a personality emote for an AI-controlled player aimed at `target`. It is as public
/// as any AI emote: `directed_to` only records who it answers, never who may see it. The
/// caller must verify `target` is a live human (this function only sees the sender);
/// interpersonal AI emotes never target bots.
pub fn express_ai_directed(
    player: &mut crate::player::Player,
    kind: EmoteKind,
    target: u16,
    phase: &crate::game::GamePhase,
    tick: u64,
    seed: u64,
) {
    if !can_ai_express(player, phase) {
        return;
    }
    express_with_seed(player, Some(kind), false, false, tick, seed);
    if let Some(emote) = player.active_emote.as_mut() {
        emote.public = true;
        emote.directed_to = Some(target);
        emote.only_directed = false;
    }
}

/// Starts a private AI emote visible solely to the AI sender and `target` (e.g. a newly
/// formed alliance). Neither third-party players nor spectators see the bubble or face change.
pub fn express_ai_private(
    player: &mut crate::player::Player,
    kind: EmoteKind,
    target: u16,
    phase: &crate::game::GamePhase,
    tick: u64,
    seed: u64,
) {
    if !can_ai_express(player, phase) {
        return;
    }
    express_with_seed(player, Some(kind), false, false, tick, seed);
    if let Some(emote) = player.active_emote.as_mut() {
        emote.public = false;
        emote.directed_to = Some(target);
        emote.only_directed = true;
    }
}

/// The same audience is used by map bubbles, avatar expressions, and HUD notices; camera visibility is separate.
/// Whether `viewer` sees `sender`'s emote: scripted campaign lines and broadcast AI emotes
/// are for everyone; `only_directed` emotes (e.g. alliance celebrations) are strictly for the
/// speaker and `directed_to`; other human emotes are for allies, team, and `directed_to`.
pub fn is_visible(
    players: &[crate::protocol::PlayerSnapshot],
    sender: &crate::protocol::PlayerSnapshot,
    viewer: u16,
) -> bool {
    let Some(emote) = sender.active_emote else {
        return is_recipient(players, sender.id, viewer);
    };
    if emote.scripted || emote.public {
        return true;
    }
    if emote.only_directed {
        return viewer != 0 && (sender.id == viewer || emote.directed_to == Some(viewer));
    }
    emote.directed_to == Some(viewer) || is_recipient(players, sender.id, viewer)
}

pub fn is_recipient(players: &[crate::protocol::PlayerSnapshot], sender: u16, viewer: u16) -> bool {
    if viewer == 0 {
        return false;
    }
    if sender == viewer {
        return true;
    }
    let Some(me) = players.iter().find(|p| p.id == viewer) else {
        return false;
    };
    let Some(other) = players.iter().find(|p| p.id == sender) else {
        return false;
    };
    me.alliances.contains(&sender) || (me.team.is_some() && me.team == other.team)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> crate::engine::SowEngine {
        let config = crate::game_config::GameConfig::default();
        let mut state = crate::game::GameState::new(7, 4, 4, config.clone());
        state.phase = crate::game::GamePhase::Playing;
        let mut player = crate::player::Player::new_human(1, "Hero".into(), [1.0; 3], &config);
        player.has_spawned = true;
        state.register_player(player);
        crate::engine::SowEngine::new(state, crate::water_components::WaterComponents::default())
    }

    #[test]
    fn only_live_spawned_humans_can_emit_and_unknown_codes_are_rejected() {
        let mut engine = engine();
        for condition in 0..6 {
            let phase = if condition == 4 {
                crate::game::GamePhase::Spawning { end_tick: 30 }
            } else {
                crate::game::GamePhase::Playing
            };
            engine.state.phase = phase;
            let player = engine.state.player_mut(1).unwrap();
            player.alive = condition != 0;
            player.has_spawned = condition != 1;
            player.is_ai_controlled = condition == 2;
            player.player_type = if condition == 3 {
                crate::player::PlayerType::Bot
            } else {
                crate::player::PlayerType::Human
            };
            engine.apply_intents(&[crate::protocol::StampedIntent {
                player_id: 1,
                intent: crate::protocol::GameplayIntent::ExpressEmote {
                    kind: EmoteKind::Help,
                    pinned: true,
                },
            }]);
            assert_eq!(
                engine.state.player(1).unwrap().active_emote.is_some(),
                condition == 5
            );
        }
        assert!(serde_json::from_str::<EmoteKind>("\"custom text\"").is_err());
    }

    #[test]
    fn repetition_pin_clear_and_betrayal_have_independent_owners() {
        let mut engine = engine();
        for definition in EMOTES {
            engine.apply_intents(&[crate::protocol::StampedIntent {
                player_id: 1,
                intent: crate::protocol::GameplayIntent::ExpressEmote {
                    kind: definition.kind,
                    pinned: true,
                },
            }]);
            let first = engine.state.player(1).unwrap().active_emote.unwrap();
            engine.apply_intents(&[crate::protocol::StampedIntent {
                player_id: 1,
                intent: crate::protocol::GameplayIntent::ExpressEmote {
                    kind: definition.kind,
                    pinned: true,
                },
            }]);
            assert!(
                engine
                    .state
                    .player(1)
                    .unwrap()
                    .active_emote
                    .unwrap()
                    .event_id
                    > first.event_id
            );
            engine.apply_intents(&[crate::protocol::StampedIntent {
                player_id: 1,
                intent: crate::protocol::GameplayIntent::BreakAlliance { target_player: 2 },
            }]);
            let player = engine.state.player(1).unwrap();
            assert_eq!(
                player.betrayal_retaliation_ticks,
                crate::diplomacy::HUMAN_BETRAYAL_RETALIATION_TICKS
            );
            assert_eq!(player.active_emote.unwrap().kind, definition.kind);
            engine.apply_intents(&[crate::protocol::StampedIntent {
                player_id: 1,
                intent: crate::protocol::GameplayIntent::ClearEmote,
            }]);
            assert!(engine.state.player(1).unwrap().active_emote.is_none());
            assert!(crate::diplomacy::can_retaliate_against(
                engine.state.player(1).unwrap()
            ));
        }
    }

    #[test]
    fn definitions_are_exhaustive_and_duration_does_not_extend_pinned_bubbles() {
        for (index, definition) in EMOTES.iter().enumerate() {
            assert_eq!(definition.kind as usize, index);
            assert_eq!(
                definition.kind.definition().expression,
                definition.expression
            );
            let mut event = ActiveEmote {
                kind: definition.kind,
                variant: 0,
                annoyed_variant: None,
                pinned: false,
                scripted: false,
                public: false,
                directed_to: None,
                only_directed: false,
                started_tick: 5,
                event_id: 1,
            };
            assert!(!event.expired(34, 100.0));
            assert!(event.expired(35, 100.0));
            event.pinned = true;
            assert!(!event.expired(1000, 100.0));
            assert!(event.age_seconds(1000, 100.0) > EMOTE_DURATION_SECS);
        }
    }

    #[test]
    fn live_wire_identity_and_message_audience_are_explicit() {
        let mut engine = engine();
        let config = engine.state.config.clone();
        for id in 2..=4 {
            let mut player =
                crate::player::Player::new_human(id, format!("Hero {id}"), [1.0; 3], &config);
            player.has_spawned = true;
            engine.state.register_player(player);
        }
        engine.state.player_mut(1).unwrap().alliances.push(2);
        engine.state.player_mut(1).unwrap().team = Some(crate::protocol::Team::RED);
        engine.state.player_mut(3).unwrap().team = Some(crate::protocol::Team::RED);
        let snapshot = engine.build_snapshot();
        assert!(is_recipient(&snapshot.players, 1, 1));
        assert!(is_recipient(&snapshot.players, 2, 1));
        assert!(is_recipient(&snapshot.players, 3, 1));
        assert!(!is_recipient(&snapshot.players, 4, 1));
        assert!(!is_recipient(&snapshot.players, 1, 0));
    }

    #[test]
    fn alliance_celebrate_is_only_visible_to_the_two_parties() {
        let mut engine = engine();
        let config = engine.state.config.clone();
        for id in 2..=4 {
            let mut player =
                crate::player::Player::new_human(id, format!("Hero {id}"), [1.0; 3], &config);
            player.has_spawned = true;
            engine.state.register_player(player);
        }
        // 1 is allied to 2 AND shares a team with 3; 4 is a stranger.
        engine.state.player_mut(1).unwrap().alliances.push(2);
        engine.state.player_mut(1).unwrap().team = Some(crate::protocol::Team::RED);
        engine.state.player_mut(3).unwrap().team = Some(crate::protocol::Team::RED);
        let phase = crate::game::GamePhase::Playing;
        let emitted = express_auto_rule(
            engine.state.player_mut(1).unwrap(),
            AutoEmoteEvent::AllianceFormed,
            Some(2),
            &phase,
            10,
            100.0,
            7,
        );
        assert!(emitted);
        let snapshot = engine.build_snapshot();
        let sender = snapshot.players.iter().find(|p| p.id == 1).unwrap();
        assert!(is_visible(&snapshot.players, sender, 1));
        assert!(is_visible(&snapshot.players, sender, 2));
        assert!(!is_visible(&snapshot.players, sender, 3));
        assert!(!is_visible(&snapshot.players, sender, 4));
        assert!(!is_visible(&snapshot.players, sender, 0));
    }

    #[test]
    fn aid_accept_and_reject_are_private_to_the_pair() {
        let phase = crate::game::GamePhase::Playing;
        for (event, expected_kind) in [
            (AutoEmoteEvent::AidAccepted, EmoteKind::Celebrate),
            (AutoEmoteEvent::AidRejected, EmoteKind::Threat),
        ] {
            let mut engine = engine();
            let config = engine.state.config.clone();
            for id in 2..=4 {
                let mut player =
                    crate::player::Player::new_human(id, format!("Hero {id}"), [1.0; 3], &config);
                player.has_spawned = true;
                engine.state.register_player(player);
            }
            engine.state.player_mut(1).unwrap().alliances.push(2);
            engine.state.player_mut(1).unwrap().team = Some(crate::protocol::Team::RED);
            engine.state.player_mut(3).unwrap().team = Some(crate::protocol::Team::RED);
            assert!(express_auto_rule(
                engine.state.player_mut(1).unwrap(),
                event,
                Some(2),
                &phase,
                10,
                100.0,
                7,
            ));
            let snapshot = engine.build_snapshot();
            let sender = snapshot.players.iter().find(|p| p.id == 1).unwrap();
            assert_eq!(sender.active_emote.unwrap().kind, expected_kind);
            assert!(is_visible(&snapshot.players, sender, 1));
            assert!(is_visible(&snapshot.players, sender, 2));
            assert!(!is_visible(&snapshot.players, sender, 3));
            assert!(!is_visible(&snapshot.players, sender, 4));
            assert!(!is_visible(&snapshot.players, sender, 0));
        }
    }
}
