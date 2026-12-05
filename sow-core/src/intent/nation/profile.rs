use crate::game_config::{AiTuning, BotDifficulty};
use crate::player::PlayerType;
use crate::protocol::GameplayIntent;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum BotDecisionKind {
    Build = 0,
    Attack = 1,
}

#[derive(Clone, Debug)]
pub(super) struct BotDecision {
    pub(super) bot_id: u16,
    pub(super) kind: BotDecisionKind,
    pub(super) intent: GameplayIntent,
}

// ──────────────────────────────────────────────────────────────────────────
// AI TIER — the single source of truth for "what is this entity".
//
// Before this refactor, personality was keyed on `bot_id % N` arithmetic
// left over from when `Bot` was the only AI type. That produced accidental
// élites (e.g. tribe id 400 → IQ 130-181, élite profile, no income handicap)
// and accidental fools ( ghosts with small ids → bottom-tier profile), which
// inverted the entire food chain (tribes eating nations/ghosts).
//
// Tier is now derived from `(player_type, is_ai_controlled)` — the real
// discriminators. bot_id survives only as RNG seed for *intra-tier*
// variety (cadence jitter, profile sub-pick), never as a tier switch.
//
// Food chain (per design):
//   Ghost/Human = TOP    (the goats; pro teammate / the player)
//   Nation      = NEXT   (mid-game food)
//   Tribe       = LOWEST (free-land first; reluctant AI-player initiation on Vanilla)
// ──────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AiTier {
    /// `Human` + `is_ai_controlled` — top-IQ pro teammate ("ghost").
    Ghost,
    /// `Nation` — smart, mid-game challengers.
    Nation,
    /// `Bot` aka tribes — lowest IQ, free-land growth and opportunistic AI wars.
    Tribe,
}

/// Resolve the AI tier for an entity. Returns `None` for real humans (no AI brain).
///
/// This is the ONE function that says what kind of AI something is. Every
// other site (cadence, combat profile, income handicap, send-cost, structure
// targets) must read from this — never re-derive from `bot_id` again.
pub fn ai_tier(player_type: PlayerType, is_ai_controlled: bool) -> Option<AiTier> {
    match (player_type, is_ai_controlled) {
        (PlayerType::Human, false) => None, // real human, no AI
        (PlayerType::Human, true) => Some(AiTier::Ghost),
        (PlayerType::Nation, _) => Some(AiTier::Nation),
        (PlayerType::Bot, _) => Some(AiTier::Tribe),
    }
}

/// Combat/expand posture for an AI entity. One lookup by tier — no bot_id arithmetic.
#[derive(Clone, Copy, Debug)]
pub(super) struct BotAiProfile {
    pub(super) trigger_ratio: f64,
    pub(super) reserve_ratio: f64,
    pub(super) expand_ratio: f64,
    pub(super) refuse_human_chance: i32,
    /// Whether this AI can initiate attacks against player-owned territory.
    pub(super) attacks_players: bool,
}

/// Posture for a tier from the match's tuning. Human targets still pass the
/// shared grace/refusal rules; Vanilla tribes may also fight other AI tiers.
pub(super) fn ai_profile_for(
    ai: &AiTuning,
    tier: AiTier,
    difficulty: BotDifficulty,
) -> BotAiProfile {
    let (posture, attacks_players) = match (tier, difficulty) {
        (AiTier::Ghost, _) => (ai.ghost, true),
        (AiTier::Nation, _) => (ai.nation, true),
        (AiTier::Tribe, BotDifficulty::Vanilla) => (ai.tribe_vanilla, true),
        (AiTier::Tribe, BotDifficulty::Terminator) => (ai.tribe_terminator, true),
    };
    BotAiProfile {
        trigger_ratio: posture.trigger,
        reserve_ratio: posture.reserve,
        expand_ratio: posture.expand,
        refuse_human_chance: posture.refuse_human_chance,
        attacks_players,
    }
}

/// IQ 60..=180 as 0..=1.
fn iq_skill(iq: u32) -> f64 {
    (f64::from(iq.clamp(60, 180)) - 60.0) / 120.0
}

impl BotAiProfile {
    /// Ghosts and nations: the tier posture is the IQ 120 posture; lower IQ waits for more
    /// troops and keeps more home, higher IQ commits earlier. Each ratio follows a linear
    /// curve (`a - b * skill`) normalised to 1 at IQ 120, so IQ 180 is ~0.2x and IQ 60 ~1.8x.
    pub(super) fn with_iq(mut self, iq: u32) -> Self {
        let skill = iq_skill(iq);
        let scale =
            |ratio: f64, a: f64, b: f64| (ratio * (a - b * skill) / (a - b * 0.5)).clamp(0.0, 1.0);
        self.trigger_ratio = scale(self.trigger_ratio, 0.50, 0.45);
        self.reserve_ratio = scale(self.reserve_ratio, 0.35, 0.33);
        self.expand_ratio = scale(self.expand_ratio, 0.15, 0.13);
        self
    }
}

/// Ghost/nation think window for its IQ: the tier window at IQ 180, twice as long at IQ 60.
pub(super) fn iq_think_window((min, max): (u64, u64), iq: u32) -> (u64, u64) {
    let stretch = |ticks: u64| ticks * u64::from(300 - iq.clamp(60, 180)) / 120;
    (stretch(min).max(1), stretch(max).max(1))
}

/// Spawn IQ for a ghost or nation. Ranked 1v1 uses the reserved rival's IQ, Ranked FFA
/// centres every ghost on the lobby's league (`ranked_bot_iq` ± 20), the campaign keeps its
/// elite band, and every other match draws from `ai.iq_mix`.
pub(crate) fn roll_ai_iq(config: &crate::game_config::GameConfig, rng: &mut wyrand::WyRand) -> u32 {
    use crate::rng::NextIntExt;
    if config.ranked_1v1 {
        return config.ranked_bot_iq.unwrap_or(100).clamp(60, 180);
    }
    if let Some(center) = config.ranked_bot_iq {
        return (center as i32 + rng.next_int(-20, 21)).clamp(60, 180) as u32;
    }
    if config.tutorial {
        return rng.next_int(160, 181) as u32;
    }
    let total: u32 = config.ai.iq_mix.iter().map(|band| band.weight).sum();
    let mut roll = rng.next_int(0, total.max(1) as i32) as u32;
    for band in config.ai.iq_mix {
        if roll < band.weight {
            return rng.next_int(band.min as i32, band.max as i32 + 1) as u32;
        }
        roll -= band.weight;
    }
    120
}

/// IQ roll for human-like ghosts. The public trial is per match, so each ghost
/// still gets a deterministic, independent IQ draw on every lockstep client.
pub(crate) fn roll_ghost_iq(
    config: &crate::game_config::GameConfig,
    rng: &mut wyrand::WyRand,
) -> u32 {
    use crate::rng::NextIntExt;
    if config.public_ghost_iq_test == Some(true)
        && !config.ranked_1v1
        && !config.ranked_ffa
        && config.ranked_bot_iq.is_none()
        && !config.tutorial
    {
        return rng.next_int(60, 101) as u32;
    }
    roll_ai_iq(config, rng)
}

/// `Ghost` (human-like top tier), `Nation` (Bot Hero), and `Tribe` (standard bot).
/// Adjusting one field here lets Bot Heroes and Ghosts diverge cleanly without
/// affecting Tribes or leaking side effects across shared IQ gates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct AiBehaviorPolicy {
    /// Use delayed, proportional counterattacks when attacked instead of synchronous largest-attack defense.
    pub(super) uses_retaliation_ai: bool,
    /// Use Ghost probabilistic alliance acceptance and proposals instead of hard 0.8x/0.5x ratios.
    pub(super) uses_probabilistic_diplomacy: bool,
    /// Ghosts may opportunistically strike a neighboring Tribe below `trigger_ratio` (1-in-3 roll).
    pub(super) uses_tribe_bypass: bool,
    /// May betray bordering human allies under `maybe_betray_for_attack` (unless campaign-pinned).
    pub(super) betrays_human_allies: bool,
    /// Prioritize City/TradingPost/MilitaryCamp construction before Towers while economy targets are unmet.
    pub(super) prioritizes_economy_buildings: bool,
    /// Prioritize initial Tower defenses before building out economy (Tribes).
    pub(super) prefers_towers_first: bool,
    /// Use regional `nation_bot_attack_order` + Terminator `walled_in_bot_targets` probe before Ghost attack loop.
    pub(super) uses_regional_nation_planning: bool,
    /// Launch nuclear strikes (`maybe_launch_nuke`, still gated by `bot_iq >= 100`).
    pub(super) launches_nukes: bool,
    /// Hold half of standard `reserve_ratio` when actively defending territory.
    pub(super) desperate_defense_half_reserve: bool,
}

impl AiBehaviorPolicy {
    pub(super) const fn for_tier(tier: AiTier) -> Self {
        match tier {
            AiTier::Ghost => Self {
                uses_retaliation_ai: true,
                uses_probabilistic_diplomacy: true,
                uses_tribe_bypass: true,
                betrays_human_allies: true,
                prioritizes_economy_buildings: true,
                prefers_towers_first: false,
                uses_regional_nation_planning: false,
                launches_nukes: true,
                desperate_defense_half_reserve: true,
            },
            AiTier::Nation => Self {
                uses_retaliation_ai: true,
                uses_probabilistic_diplomacy: true,
                uses_tribe_bypass: false,
                betrays_human_allies: false,
                prioritizes_economy_buildings: true,
                prefers_towers_first: false,
                uses_regional_nation_planning: false,
                launches_nukes: true,
                desperate_defense_half_reserve: true,
            },
            AiTier::Tribe => Self {
                uses_retaliation_ai: false,
                uses_probabilistic_diplomacy: false,
                uses_tribe_bypass: false,
                betrays_human_allies: false,
                prioritizes_economy_buildings: true,
                prefers_towers_first: true,
                uses_regional_nation_planning: false,
                launches_nukes: false,
                desperate_defense_half_reserve: false,
            },
        }
    }
}

/// Tunable weights driving Pro AI macro (ROI), timing, and spatial tactics.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AiStrategyWeights {
    pub(super) gold_value_weight: f64,
    pub(super) troop_value_weight: f64,
    pub(super) troop_cap_bonus_weight: f64,
    pub(super) city_reserve_bonus: f64,
    pub(super) port_naval_slot_bonus: f64,
    pub(super) upgrade_multi_level_bias: f64,
    pub(super) lookahead_seconds: f64,
    pub(super) overcap_expand_ratio: f64,
    pub(super) punish_depletion_threshold: f64,
    pub(super) punish_depletion_mult: f64,
    pub(super) tower_defense_priority: f64,
    pub(super) nuclear_city_push_bonus: f64,
    pub(super) warship_target_per_port: u32,
}

impl AiStrategyWeights {
    pub(super) const PRO: Self = Self {
        gold_value_weight: 28.0,
        troop_value_weight: 0.08,
        troop_cap_bonus_weight: 0.0025,
        city_reserve_bonus: 35.0,
        port_naval_slot_bonus: 24.0,
        upgrade_multi_level_bias: 1.15,
        lookahead_seconds: 8.0,
        overcap_expand_ratio: 0.82,
        punish_depletion_threshold: 0.40,
        punish_depletion_mult: 2.2,
        tower_defense_priority: 2.6,
        nuclear_city_push_bonus: 3.5,
        warship_target_per_port: 3,
    };
}

#[inline]
pub(super) fn is_pro_slot(
    tier: AiTier,
    bot_iq: u32,
    difficulty: crate::game_config::BotDifficulty,
    ranked_1v1: bool,
) -> bool {
    match tier {
        AiTier::Ghost => !ranked_1v1 && bot_iq >= 140 || (ranked_1v1 && bot_iq >= 150),
        AiTier::Nation => difficulty == crate::game_config::BotDifficulty::Terminator,
        AiTier::Tribe => false,
    }
}

/// Describes which behaviours an AI entity should run this tick.
pub(super) struct AiSlot {
    pub(super) bot_id: u16,
    pub(super) tier: AiTier,
    pub(super) do_attack: bool,
    pub(super) do_structures: bool,
    pub(super) is_under_attack: bool,
    pub(super) ghost_retaliation: Option<GhostRetaliation>,
    pub(super) profile: BotAiProfile,
}

impl AiSlot {
    #[inline]
    pub(super) const fn policy(&self) -> AiBehaviorPolicy {
        AiBehaviorPolicy::for_tier(self.tier)
    }

    #[inline]
    pub(super) fn is_pro(
        &self,
        bot_iq: u32,
        difficulty: crate::game_config::BotDifficulty,
        ranked_1v1: bool,
    ) -> bool {
        is_pro_slot(self.tier, bot_iq, difficulty, ranked_1v1)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct GhostRetaliation {
    pub(super) attack_id: u64,
    pub(super) attacker_id: u16,
    pub(super) incoming_troops: f64,
    pub(super) ready_tick: u64,
}

impl GhostRetaliation {
    pub(super) fn is_ready_at(self, tick: u64) -> bool {
        tick >= self.ready_tick
    }
}

#[cfg(test)]
mod tests {
    use super::{roll_ai_iq, roll_ghost_iq};
    use crate::game_config::GameConfig;

    #[test]
    fn spawn_iq_follows_the_match_kind() {
        let rolls = |config: &GameConfig| -> Vec<u32> {
            (0..400u64)
                .map(|seed| roll_ai_iq(config, &mut wyrand::WyRand::new(seed)))
                .collect()
        };
        let mix = GameConfig::default();
        let iqs = rolls(&mix);
        for band in mix.ai.iq_mix {
            assert!(iqs.iter().any(|iq| (band.min..=band.max).contains(iq)));
        }
        assert!(iqs.iter().all(|iq| (60..=180).contains(iq)));

        let ranked_ffa = GameConfig {
            ranked_bot_iq: Some(170),
            ..GameConfig::default()
        };
        assert!(rolls(&ranked_ffa).iter().all(|iq| (150..=180).contains(iq)));

        let ranked_1v1 = GameConfig {
            ranked_1v1: true,
            ..ranked_ffa
        };
        assert!(rolls(&ranked_1v1).iter().all(|&iq| iq == 170));
    }

    #[test]
    fn public_ghost_trial_is_low_and_ranked_rolls_stay_unchanged() {
        let trial = GameConfig {
            public_ghost_iq_test: Some(true),
            ..GameConfig::default()
        };
        let rolls = (0..500u64)
            .map(|seed| roll_ghost_iq(&trial, &mut wyrand::WyRand::new(seed)))
            .collect::<Vec<_>>();
        assert!(rolls.iter().all(|iq| (60..=100).contains(iq)));
        assert!(rolls.iter().any(|iq| *iq == 100));
        assert!(rolls.iter().any(|iq| *iq < 100));

        let ranked_1v1 = GameConfig {
            public_ghost_iq_test: Some(true),
            ranked_1v1: true,
            ranked_bot_iq: Some(170),
            ..GameConfig::default()
        };
        assert!(
            (0..64)
                .all(|seed| { roll_ghost_iq(&ranked_1v1, &mut wyrand::WyRand::new(seed)) == 170 })
        );

        let ranked_ffa = GameConfig {
            public_ghost_iq_test: Some(true),
            ranked_ffa: true,
            ranked_bot_iq: Some(170),
            ..GameConfig::default()
        };
        assert!((0..64).all(|seed| {
            (150..=180).contains(&roll_ghost_iq(&ranked_ffa, &mut wyrand::WyRand::new(seed)))
        }));
    }
}
