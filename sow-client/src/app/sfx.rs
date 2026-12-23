//! Gameplay SFX Director — Cooldown Gating, Priority Selection & Zero-Copy Frame Batching.
//!
//! Rather than synthesizing or mixing audio inside WASM, `SfxDirector` acts as a
//! deterministic gatekeeper for gameplay events:
//!   1. Filters events by client/server phase and per-cue cooldowns.
//!   2. Projects spatial events into `(pan, gain)` using camera & tabletop transforms.
//!   3. Appends compact 6-float records (`[cue_id, subtype, pan, gain, intensity, seed]`)
//!      into a reusable `pending: Vec<f32>` buffer.
//!   4. Flushes the entire frame's cues in a single zero-copy FFI call (`flush_frame`).

use sow_core::game::GamePhase;
use web_time::{Duration, Instant};

use super::ability_burst::AbilityBurstGate;
use crate::app::audio::{
    AUDIO_EVENT_STRIDE, ArsenalSoundKind, AudioCue, BuildingSoundKind, GoldFlowSoundKind,
    PlayerSoundType, ResourceSoundKind, SpatialSoundParams, StreakStingerKind, flush_audio_batch,
    spatial_pan_gain,
};

const DEPLOY_GAP: Duration = Duration::from_millis(160);
const ATTACK_ORDER_GAP: Duration = Duration::from_millis(130);
const DEFENSE_GAP: Duration = Duration::from_millis(280);
const ATTACK_STALLED_GAP: Duration = Duration::from_millis(550);
const CASCADE_GAP: Duration = Duration::from_millis(95);
const LAND_EXPAND_GAP: Duration = Duration::from_millis(1400);
const KILL_STREAK_GAP: Duration = Duration::from_millis(450);
const PLACEMENT_GAP: Duration = Duration::from_millis(180);
const UPGRADE_PROGRESS_GAP: Duration = Duration::from_millis(950);
const BUILDING_SELECT_GAP: Duration = Duration::from_millis(100);
const COMPLETION_GAP: Duration = Duration::from_millis(320);
const UNDER_ATTACK_GAP: Duration = Duration::from_secs(7);
const ELIMINATION_GAP: Duration = Duration::from_millis(550);
const NUKE_GAP: Duration = Duration::from_millis(320);
const ERROR_GAP: Duration = Duration::from_millis(220);
const IDLE_TAP_GAP: Duration = Duration::from_millis(90);
const FLEET_GAP: Duration = Duration::from_millis(180);
const NAVAL_SINK_GAP: Duration = Duration::from_millis(380);
const TRADE_GAP: Duration = Duration::from_millis(850);
const TRADE_CAPTURE_GAP: Duration = Duration::from_millis(300);
const GOLD_SPEND_GAP: Duration = Duration::from_millis(160);
const GOLD_EARN_GAP: Duration = Duration::from_millis(240);
const DIPLOMACY_GAP: Duration = Duration::from_millis(350);
const EMOTE_GAP: Duration = Duration::from_millis(320);

#[derive(Clone, Copy)]
struct PendingElimination {
    player_type: PlayerSoundType,
    paid_gold: bool,
    seed: u32,
    spatial: SpatialSoundParams,
    delay: Duration,
}

struct PendingNavalSink {
    time: Instant,
    bounty: bool,
    new_receipt: bool,
    gain: f32,
    seed: u32,
    spatial: SpatialSoundParams,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TrackedPhase {
    Lobby,
    Spawning,
    Playing,
    GameOver,
}

impl From<&GamePhase> for TrackedPhase {
    fn from(value: &GamePhase) -> Self {
        match value {
            GamePhase::Lobby => Self::Lobby,
            GamePhase::Spawning { .. } => Self::Spawning,
            GamePhase::Playing => Self::Playing,
            GamePhase::GameOver => Self::GameOver,
        }
    }
}

pub(crate) struct SfxDirector {
    client_active: bool,
    phase: TrackedPhase,
    phase_initialized: bool,
    pending: Vec<f32>,
    seed_seq: u32,
    last_deploy: Option<Instant>,
    last_attack_order: Option<Instant>,
    last_defense: Option<Instant>,
    last_attack_stalled: Option<Instant>,
    last_cascade: Option<Instant>,
    last_kill_streak: Option<Instant>,
    last_placement: Option<Instant>,
    last_upgrade_progress: Option<Instant>,
    last_building_select: Option<Instant>,
    last_completion: Option<Instant>,
    last_demolition: Option<Instant>,
    last_under_attack: Option<Instant>,
    last_elimination: Option<Instant>,
    last_nuke_launch: Option<Instant>,
    last_nuke_impact: Option<Instant>,
    last_mirv_split: Option<Instant>,
    last_sam_intercept: Option<Instant>,
    last_sam_launch: Option<Instant>,
    last_fleet: Option<Instant>,
    last_naval_shot: Option<Instant>,
    last_naval_impact: Option<Instant>,
    last_naval_sink: Option<Instant>,
    last_trade: Option<Instant>,
    last_trade_captured: Option<Instant>,
    last_land_expand: Option<Instant>,
    last_gold_spend: Option<Instant>,
    last_gold_earn: Option<Instant>,
    last_diplomacy: Option<Instant>,
    last_emote: Option<Instant>,
    ability_burst: AbilityBurstGate,
    last_error: Option<Instant>,
    last_idle_tap: Option<Instant>,
    pending_elimination: Option<PendingElimination>,
    /// Admitted elimination waiting for the climax of its nameplate PRE.
    due_elimination: Option<(Instant, PendingElimination)>,
    pending_naval_sink: Option<PendingNavalSink>,
    under_attack_active: bool,
    result_played: bool,
}

impl Default for SfxDirector {
    fn default() -> Self {
        Self {
            client_active: false,
            phase: TrackedPhase::Lobby,
            phase_initialized: false,
            pending: Vec::with_capacity(64 * AUDIO_EVENT_STRIDE),
            seed_seq: 0x534f_5701,
            last_deploy: None,
            last_attack_order: None,
            last_defense: None,
            last_attack_stalled: None,
            last_cascade: None,
            last_kill_streak: None,
            last_placement: None,
            last_upgrade_progress: None,
            last_building_select: None,
            last_completion: None,
            last_demolition: None,
            last_under_attack: None,
            last_elimination: None,
            last_nuke_launch: None,
            last_nuke_impact: None,
            last_mirv_split: None,
            last_sam_intercept: None,
            last_sam_launch: None,
            last_fleet: None,
            last_naval_shot: None,
            last_naval_impact: None,
            last_naval_sink: None,
            last_trade: None,
            last_trade_captured: None,
            last_land_expand: None,
            last_gold_spend: None,
            last_gold_earn: None,
            last_diplomacy: None,
            last_emote: None,
            ability_burst: AbilityBurstGate::default(),
            last_error: None,
            last_idle_tap: None,
            pending_elimination: None,
            due_elimination: None,
            pending_naval_sink: None,
            under_attack_active: false,
            result_played: false,
        }
    }
}

impl SfxDirector {
    pub(crate) fn reset_for_match(&mut self) {
        let mut fresh = Self::default();
        std::mem::swap(&mut fresh.pending, &mut self.pending);
        fresh.pending.clear();
        *self = fresh;
    }

    pub(crate) fn set_client_active(&mut self, active: bool) {
        self.client_active = active;
        if !active {
            self.under_attack_active = false;
            self.ability_burst.clear();
            self.pending.clear();
            self.pending_naval_sink = None;
        }
    }

    pub(crate) fn sync_server_phase(&mut self, phase: &GamePhase) {
        let next = TrackedPhase::from(phase);
        let prev = self.phase;
        self.phase = next;
        if next != TrackedPhase::Playing {
            self.under_attack_active = false;
            self.ability_burst.clear();
        }
        if !self.phase_initialized {
            self.phase_initialized = true;
            if self.client_active && next == TrackedPhase::Spawning {
                self.push_ui(AudioCue::MatchPhaseStart, 0, 0.7, None);
            }
            return;
        }
        if self.client_active && prev != next {
            match next {
                TrackedPhase::Spawning => self.push_ui(AudioCue::MatchPhaseStart, 0, 0.7, None),
                TrackedPhase::Playing => self.push_ui(AudioCue::MatchPhaseStart, 1, 1.0, None),
                _ => {}
            }
        }
    }

    pub(crate) fn begin_tick(&mut self) {
        self.pending_elimination = None;
    }

    pub(crate) fn flush_tick(&mut self, now: Instant) {
        let Some(pending) = self.pending_elimination.take() else {
            return;
        };
        if !self.client_active
            || self.result_played
            || !Self::open_gap(&mut self.last_elimination, now, ELIMINATION_GAP)
        {
            return;
        }
        // The PRE is shorter than `ELIMINATION_GAP`, so this slot is free by now.
        self.due_elimination = Some((now + pending.delay, pending));
        self.flush_due_elimination(now);
    }

    fn flush_due_elimination(&mut self, now: Instant) {
        let Some((_, pending)) = self.due_elimination.take_if(|(due, _)| *due <= now) else {
            return;
        };
        if !self.client_active || self.result_played {
            return;
        }
        self.push_spatial(
            AudioCue::PlayerEliminated,
            pending.player_type as u8 | (u8::from(pending.paid_gold) << 2),
            pending.spatial,
            1.0,
            Some(pending.seed),
        );
        if pending.paid_gold {
            self.play_gold_earn(now, true, 0.85, pending.spatial);
        }
    }

    /// Flushes all queued cues for the current frame into TypeScript in one FFI call.
    pub(crate) fn flush_frame(&mut self) {
        if self.due_elimination.is_some() {
            self.flush_due_elimination(Instant::now());
        }
        if let Some(sink) = self.pending_naval_sink.take() {
            self.last_naval_sink = Some(sink.time);
            self.push_spatial(
                AudioCue::NavalSink,
                u8::from(sink.new_receipt),
                sink.spatial,
                1.0,
                Some(sink.seed),
            );
            if sink.new_receipt {
                self.play_gold_earn(sink.time, true, 0.85, sink.spatial);
            }
        }
        if self.pending.is_empty() {
            return;
        }
        flush_audio_batch(&self.pending);
        self.pending.clear();
    }

    // ── Combat & Territory ─────────────────────────────────────────────

    /// Allowed during BOTH `Spawning` and `Playing` (fixes legacy silent spawn bug).
    pub(crate) fn play_deploy(&mut self, now: Instant, spatial: SpatialSoundParams) {
        if !self.client_active
            || self.result_played
            || !matches!(self.phase, TrackedPhase::Spawning | TrackedPhase::Playing)
            || !Self::open_gap(&mut self.last_deploy, now, DEPLOY_GAP)
        {
            return;
        }
        self.push_spatial(AudioCue::DeployTroops, 0, spatial, 0.8, None);
    }

    pub(crate) fn play_attack_order(
        &mut self,
        now: Instant,
        commitment: f32,
        target_archetype: u8,
        target_owner: u16,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed()
            || !Self::open_gap(&mut self.last_attack_order, now, ATTACK_ORDER_GAP)
        {
            return;
        }
        let archetype = target_archetype & 0x03;
        let target_variant = if target_owner == 0 {
            ((self.seed_seq >> 3) & 0x07) as u8
        } else {
            (target_owner.wrapping_mul(5) & 0x07) as u8
        };
        let packed_subtype = (target_variant << 2) | archetype;
        self.push_spatial(
            AudioCue::AttackOrder,
            packed_subtype,
            spatial,
            commitment.clamp(0.01, 1.0),
            None,
        );
    }

    /// A defense post in its Era's sound school: `moment` 0 raise, 1 volley, 2 breach.
    pub(crate) fn play_defense(
        &mut self,
        now: Instant,
        era: u8,
        moment: u8,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_defense, now, DEFENSE_GAP) {
            return;
        }
        let variant = ((self.seed_seq >> 5) & 0x03) as u8;
        let subtype = (era & 0x07) | ((moment & 0x03) << 3) | (variant << 5);
        self.push_spatial(AudioCue::Defense, subtype, spatial, 0.8, None);
    }

    pub(crate) fn play_attack_stalled(
        &mut self,
        now: Instant,
        severity: f32,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed()
            || !Self::open_gap(&mut self.last_attack_stalled, now, ATTACK_STALLED_GAP)
        {
            return;
        }
        self.push_spatial(
            AudioCue::AttackStalled,
            0,
            spatial,
            severity.clamp(0.15, 1.0),
            None,
        );
    }

    pub(crate) fn play_counter_attack(&mut self) {
        if !self.playing_allowed() {
            return;
        }
        self.push_ui(AudioCue::CounterAttack, 0, 0.9, None);
    }

    pub(crate) fn play_attack_cancelled(&mut self) {
        if !self.playing_allowed() {
            return;
        }
        self.push_ui(AudioCue::AttackCancelled, 0, 0.6, None);
    }

    pub(crate) fn update_under_attack(
        &mut self,
        now: Instant,
        active: bool,
        newly_relevant: bool,
        severity: f32,
        spatial: Option<SpatialSoundParams>,
    ) {
        if !active {
            self.under_attack_active = false;
            return;
        }
        let entered = !self.under_attack_active;
        self.under_attack_active = true;
        let Some(spatial) = spatial else {
            return;
        };
        if !self.playing_allowed()
            || (!entered && !newly_relevant)
            || !Self::open_gap(&mut self.last_under_attack, now, UNDER_ATTACK_GAP)
        {
            return;
        }
        self.push_spatial(
            AudioCue::UnderAttack,
            0,
            spatial,
            severity.clamp(0.15, 1.0),
            None,
        );
    }

    /// Plays one hero ability cue per continuous stream of triggers from an owner.
    /// Repeated procs keep the burst alive and only re-arm the cue after a quiet gap.
    pub(crate) fn play_hero_ability(
        &mut self,
        now: Instant,
        owner_id: u16,
        family: u8,
        spatial: Option<SpatialSoundParams>,
    ) {
        if !self.playing_allowed() || !self.ability_burst.should_play(owner_id, now) {
            return;
        }

        if let Some(spatial) = spatial {
            self.push_spatial(AudioCue::HeroAbility, family, spatial, 0.85, None);
        } else {
            self.push_ui(AudioCue::HeroAbility, family, 0.85, None);
        }
    }

    pub(crate) fn queue_elimination(
        &mut self,
        player_type: PlayerSoundType,
        paid_gold: bool,
        seed: u32,
        spatial: SpatialSoundParams,
        delay: Duration,
    ) {
        if !self.client_active || self.result_played {
            return;
        }
        let replace = self.pending_elimination.is_none_or(|pending| {
            (player_type as u8, paid_gold) > (pending.player_type as u8, pending.paid_gold)
        });
        if replace {
            self.pending_elimination = Some(PendingElimination {
                player_type,
                paid_gold,
                seed,
                spatial,
                delay,
            });
        }
    }

    /// Terrain-aware territorial foley (`0` = forest/nature leaves, `1` = coastal beach surf).
    pub(crate) fn play_land_expand(
        &mut self,
        now: Instant,
        coastal: bool,
        spatial: SpatialSoundParams,
    ) {
        if !self.client_active
            || self.result_played
            || !Self::open_gap(&mut self.last_land_expand, now, LAND_EXPAND_GAP)
        {
            return;
        }
        self.push_spatial(
            AudioCue::LandExpand,
            u8::from(coastal),
            spatial,
            if coastal { 0.8 } else { 0.72 },
            None,
        );
    }

    pub(crate) fn play_cascade(
        &mut self,
        now: Instant,
        chain_step: u8,
        spatial: SpatialSoundParams,
    ) {
        if !self.client_active
            || self.result_played
            || !Self::open_gap(&mut self.last_cascade, now, CASCADE_GAP)
        {
            return;
        }
        let step = chain_step.clamp(1, 8);
        self.push_spatial(
            AudioCue::CascadeStep,
            step,
            spatial,
            f32::from(step) / 8.0,
            None,
        );
    }

    pub(crate) fn play_kill_streak(
        &mut self,
        now: Instant,
        chain_step: u8,
        spatial: SpatialSoundParams,
    ) {
        if !self.client_active
            || self.result_played
            || !Self::open_gap(&mut self.last_kill_streak, now, KILL_STREAK_GAP)
        {
            return;
        }
        let step = chain_step.clamp(2, 8);
        self.push_spatial(
            AudioCue::KillStreak,
            step,
            spatial,
            f32::from(step) / 8.0,
            None,
        );
    }

    pub(crate) fn play_streak_stinger(
        &mut self,
        now: Instant,
        kind: StreakStingerKind,
        chain_step: u8,
        spatial: SpatialSoundParams,
    ) {
        if !self.client_active
            || self.result_played
            || !Self::open_gap(&mut self.last_cascade, now, CASCADE_GAP)
        {
            return;
        }
        let step = chain_step.clamp(1, 8);
        let packed = ((step & 0x0F) << 4) | (kind as u8 & 0x0F);
        self.push_spatial(
            AudioCue::StreakStinger,
            packed,
            spatial,
            0.35 + (f32::from(step) / 8.0) * 0.65,
            None,
        );
    }

    // ── Naval & Trade ──────────────────────────────────────────────────

    pub(crate) fn play_transport_launch(&mut self, now: Instant, spatial: SpatialSoundParams) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_fleet, now, FLEET_GAP) {
            return;
        }
        self.push_spatial(AudioCue::TransportLaunch, 0, spatial, 0.8, None);
    }

    pub(crate) fn play_transport_landed(&mut self, now: Instant, spatial: SpatialSoundParams) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_fleet, now, FLEET_GAP) {
            return;
        }
        self.push_spatial(AudioCue::TransportLanded, 0, spatial, 0.8, None);
    }

    pub(crate) fn play_fleet_order(
        &mut self,
        now: Instant,
        patrol: bool,
        spatial: Option<SpatialSoundParams>,
    ) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_fleet, now, FLEET_GAP) {
            return;
        }
        if let Some(s) = spatial {
            self.push_spatial(AudioCue::FleetOrder, u8::from(patrol), s, 0.8, None);
        } else {
            self.push_ui(AudioCue::FleetOrder, u8::from(patrol), 0.8, None);
        }
    }

    pub(crate) fn play_fleet_recall_or_scuttle(&mut self, scuttle: bool) {
        if !self.playing_allowed() {
            return;
        }
        self.push_ui(AudioCue::FleetRecallOrScuttle, u8::from(scuttle), 0.8, None);
    }

    pub(crate) fn play_warship_spawned(&mut self, now: Instant, spatial: SpatialSoundParams) {
        if !self.playing_allowed()
            || !Self::open_gap(&mut self.last_completion, now, COMPLETION_GAP)
        {
            return;
        }
        self.push_spatial(AudioCue::WarshipSpawned, 0, spatial, 0.9, None);
    }

    pub(crate) fn play_naval_shot(&mut self, now: Instant, seed: u32, spatial: SpatialSoundParams) {
        if !self.playing_allowed()
            || !Self::open_gap(&mut self.last_naval_shot, now, Duration::from_millis(140))
        {
            return;
        }
        self.push_spatial(AudioCue::NavalShot, 0, spatial, 0.75, Some(seed));
    }

    pub(crate) fn play_naval_impact(
        &mut self,
        now: Instant,
        sunk: bool,
        bounty: bool,
        new_receipt: bool,
        seed: u32,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed() {
            return;
        }
        if sunk {
            if self
                .last_naval_sink
                .is_some_and(|last| now.duration_since(last) < NAVAL_SINK_GAP)
                || (!bounty
                    && self
                        .pending_naval_sink
                        .as_ref()
                        .is_some_and(|best| best.bounty))
            {
                return;
            }
            let (_, gain) = spatial_pan_gain(spatial);
            // Pick one audible sink for the frame, with local bounties first across catch-up ticks.
            if gain > 0.02
                && self.pending_naval_sink.as_ref().is_none_or(|best| {
                    (bounty, new_receipt, gain) > (best.bounty, best.new_receipt, best.gain)
                })
            {
                self.pending_naval_sink = Some(PendingNavalSink {
                    time: now,
                    bounty,
                    new_receipt,
                    gain,
                    seed,
                    spatial,
                });
            }
        } else {
            if !Self::open_gap(&mut self.last_naval_impact, now, Duration::from_millis(170)) {
                return;
            }
            self.push_spatial(AudioCue::NavalImpact, 0, spatial, 0.8, Some(seed));
        }
    }

    pub(crate) fn play_trade_delivered(
        &mut self,
        now: Instant,
        gold: f32,
        from_cart: bool,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed()
            || spatial_pan_gain(spatial).1 <= 0.02
            || !Self::open_gap(&mut self.last_trade, now, TRADE_GAP)
        {
            return;
        }
        let richness = (gold / 1500.0).clamp(0.2, 1.0);
        self.push_spatial(
            AudioCue::TradeDelivered,
            u8::from(from_cart),
            spatial,
            richness,
            None,
        );
    }

    pub(crate) fn play_trade_captured(
        &mut self,
        now: Instant,
        won_prize: bool,
        new_receipt: bool,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed()
            || !Self::open_gap(&mut self.last_trade_captured, now, TRADE_CAPTURE_GAP)
        {
            return;
        }
        self.push_spatial(
            AudioCue::TradeCaptured,
            if new_receipt {
                1
            } else if won_prize {
                2
            } else {
                0
            },
            spatial,
            0.8,
            None,
        );
        if new_receipt {
            self.play_gold_earn(now, true, 0.85, spatial);
        }
    }

    // ── Composable Economy Channel ─────────────────────────────────────

    pub(crate) fn play_gold_spend(&mut self, now: Instant, spatial: Option<SpatialSoundParams>) {
        if !self.playing_allowed()
            || !Self::open_gap(&mut self.last_gold_spend, now, GOLD_SPEND_GAP)
        {
            return;
        }
        if let Some(s) = spatial {
            self.push_spatial(
                AudioCue::GoldFlow,
                GoldFlowSoundKind::Spend as u8,
                s,
                0.7,
                None,
            );
        } else {
            self.push_ui(
                AudioCue::GoldFlow,
                GoldFlowSoundKind::Spend as u8,
                0.7,
                None,
            );
        }
    }

    pub(crate) fn play_gold_earn(
        &mut self,
        now: Instant,
        bounty: bool,
        intensity: f32,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_gold_earn, now, GOLD_EARN_GAP)
        {
            return;
        }
        let kind = if bounty {
            GoldFlowSoundKind::Bounty
        } else {
            GoldFlowSoundKind::Earn
        };
        self.push_spatial(
            AudioCue::GoldFlow,
            kind as u8,
            spatial,
            intensity.clamp(0.2, 1.0),
            None,
        );
    }

    // ── Buildings & Economy ────────────────────────────────────────────

    pub(crate) fn play_placement(
        &mut self,
        now: Instant,
        kind: BuildingSoundKind,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_placement, now, PLACEMENT_GAP)
        {
            return;
        }
        self.push_spatial(AudioCue::BuildingPlace, kind as u8, spatial, 0.85, None);
        self.play_gold_spend(now, Some(spatial));
    }

    pub(crate) fn play_upgrade_start(
        &mut self,
        now: Instant,
        kind: BuildingSoundKind,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_placement, now, PLACEMENT_GAP)
        {
            return;
        }
        self.last_upgrade_progress = Some(now);
        self.push_spatial(AudioCue::BuildingUpgrade, kind as u8, spatial, 0.85, None);
        self.play_gold_spend(now, Some(spatial));
    }

    pub(crate) fn take_upgrade_progress_sample(&mut self, now: Instant) -> bool {
        self.playing_allowed()
            && Self::open_gap(&mut self.last_upgrade_progress, now, UPGRADE_PROGRESS_GAP)
    }

    pub(crate) fn play_upgrade_progress(
        &mut self,
        kind: BuildingSoundKind,
        spatial: SpatialSoundParams,
    ) {
        self.push_spatial(
            AudioCue::BuildingUpgradeProgress,
            kind as u8,
            spatial,
            0.7,
            None,
        );
    }

    pub(crate) fn play_building_mode(&mut self, subtype: u8) {
        if self.playing_allowed() {
            self.push_ui(AudioCue::BuildingModeEnter, subtype, 0.85, None);
        }
    }

    pub(crate) fn play_building_select(
        &mut self,
        now: Instant,
        kind: BuildingSoundKind,
        spatial: SpatialSoundParams,
    ) {
        if self.playing_allowed()
            && Self::open_gap(&mut self.last_building_select, now, BUILDING_SELECT_GAP)
        {
            self.push_spatial(AudioCue::BuildingSelect, kind as u8, spatial, 0.85, None);
        }
    }

    pub(crate) fn play_completion(
        &mut self,
        now: Instant,
        kind: BuildingSoundKind,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed()
            || !Self::open_gap(&mut self.last_completion, now, COMPLETION_GAP)
        {
            return;
        }
        self.push_spatial(AudioCue::BuildingComplete, kind as u8, spatial, 0.9, None);
    }

    pub(crate) fn play_arsenal_queued(&mut self, now: Instant, kind: ArsenalSoundKind) {
        if !self.playing_allowed() {
            return;
        }
        self.push_ui(AudioCue::ArsenalQueued, kind as u8, 0.8, None);
        if kind != ArsenalSoundKind::Cancel {
            self.play_gold_spend(now, None);
        }
    }

    /// Emits a single batched demolition cue scaled cleanly from 1 building to 100+ nuke collapses.
    /// Subtype: size tier (bits 0–1), material of the Era `era` (bits 2–3: wood, stone, metal,
    /// glass) and a heavy collapse when a City fell (bit 4) (docs/city-wipe-vfx.md § Sonido).
    pub(crate) fn play_building_demolished(
        &mut self,
        now: Instant,
        count: u32,
        era: u8,
        city: bool,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed() || count == 0 {
            return;
        }
        // Duck small single-building collapses right on top of a fresh NukeImpact boom.
        if count < 4
            && self
                .last_nuke_impact
                .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(280))
        {
            return;
        }
        if !Self::open_gap(&mut self.last_demolition, now, Duration::from_millis(280)) {
            return;
        }
        let (subtype, intensity) = if count >= 7 {
            let scaled = 0.78 + ((count as f32).ln() / 5.0) * 0.22;
            (2u8, scaled.clamp(0.78, 1.0))
        } else if count >= 2 {
            (1u8, 0.85)
        } else {
            (0u8, 0.74)
        };
        let material = [0u8, 1, 1, 1, 2, 2, 3, 2][usize::from(era.min(7))];
        let subtype = subtype | material << 2 | u8::from(city) << 4;
        self.push_spatial(
            AudioCue::BuildingDemolished,
            subtype,
            spatial,
            intensity,
            None,
        );
    }

    // ── Nuclear & SAM Defense ──────────────────────────────────────────

    pub(crate) fn play_nuke_armed(&mut self, level: u8) {
        if !self.playing_allowed() {
            return;
        }
        self.push_ui(AudioCue::NukeArmed, level, 0.9, None);
    }

    pub(crate) fn play_nuke_launch(
        &mut self,
        now: Instant,
        level: u8,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_nuke_launch, now, NUKE_GAP) {
            return;
        }
        self.push_spatial(AudioCue::NukeLaunch, level, spatial, 1.0, None);
    }

    pub(crate) fn play_mirv_split(&mut self, now: Instant, spatial: SpatialSoundParams) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_mirv_split, now, NUKE_GAP) {
            return;
        }
        self.push_spatial(AudioCue::MirvSplit, 3, spatial, 1.0, None);
    }

    /// `bomb`: 0 Atom, 1 Hydrogen, 2 MIRV warhead (docs/sam-vfx.md § Sonido).
    pub(crate) fn play_sam_intercept(
        &mut self,
        now: Instant,
        bomb: u8,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed()
            || !Self::open_gap(
                &mut self.last_sam_intercept,
                now,
                Duration::from_millis(180),
            )
        {
            return;
        }
        self.push_spatial(AudioCue::SamIntercept, bomb.min(2), spatial, 0.9, None);
    }

    /// One battery firing `missiles` interceptors at once: one sound, with a grain per missile
    /// (up to 3). `tier` 1 Atomic, 2 Modern, 3 Future.
    pub(crate) fn play_sam_launch(
        &mut self,
        now: Instant,
        tier: u8,
        missiles: usize,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed()
            || !Self::open_gap(&mut self.last_sam_launch, now, Duration::from_millis(120))
        {
            return;
        }
        let grains = missiles.clamp(1, 3) as u8 - 1;
        let subtype = (tier.clamp(1, 3) - 1) | (grains << 2);
        self.push_spatial(AudioCue::SamLaunch, subtype, spatial, 0.75, None);
    }

    pub(crate) fn play_nuke_impact(
        &mut self,
        now: Instant,
        level: u8,
        spatial: SpatialSoundParams,
    ) {
        if !self.playing_allowed()
            || !Self::open_gap(&mut self.last_nuke_impact, now, Duration::from_millis(220))
        {
            return;
        }
        let intensity = match level {
            2 => 1.0,
            1 => 0.85,
            _ => 0.72,
        };
        self.push_spatial(AudioCue::NukeImpact, level, spatial, intensity, None);
    }

    // ── Diplomacy, Abilities & Emotes ──────────────────────────────────

    pub(crate) fn play_alliance_request(&mut self, now: Instant) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_diplomacy, now, DIPLOMACY_GAP)
        {
            return;
        }
        self.push_ui(AudioCue::AllianceRequest, 0, 0.85, None);
    }

    pub(crate) fn play_alliance_formed(&mut self, now: Instant) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_diplomacy, now, DIPLOMACY_GAP)
        {
            return;
        }
        self.push_ui(AudioCue::AllianceFormed, 0, 0.95, None);
    }

    pub(crate) fn play_alliance_ended(&mut self, now: Instant) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_diplomacy, now, DIPLOMACY_GAP)
        {
            return;
        }
        self.push_ui(AudioCue::AllianceEnded, 0, 0.75, None);
    }

    pub(crate) fn play_betrayal(&mut self, victim: bool) {
        if !self.playing_allowed() {
            return;
        }
        self.push_ui(AudioCue::Betrayal, if victim { 1 } else { 0 }, 1.0, None);
    }

    pub(crate) fn play_resource_transfer(&mut self, now: Instant, kind: ResourceSoundKind) {
        if !self.playing_allowed()
            || !Self::open_gap(&mut self.last_diplomacy, now, Duration::from_millis(220))
        {
            return;
        }
        self.push_ui(AudioCue::ResourceTransfer, kind as u8, 0.8, None);
    }

    pub(crate) fn play_emote(
        &mut self,
        now: Instant,
        kind: u8,
        spatial: Option<SpatialSoundParams>,
    ) {
        if !self.playing_allowed() || !Self::open_gap(&mut self.last_emote, now, EMOTE_GAP) {
            return;
        }
        if let Some(s) = spatial {
            self.push_spatial(AudioCue::Emote, kind, s, 0.8, None);
        } else {
            self.push_ui(AudioCue::Emote, kind, 0.8, None);
        }
    }

    // ── Errors & Match Outcome ─────────────────────────────────────────

    pub(crate) fn play_action_error(&mut self, now: Instant) {
        if !self.client_active || !Self::open_gap(&mut self.last_error, now, ERROR_GAP) {
            return;
        }
        self.push_ui(AudioCue::ActionError, 0, 0.75, None);
    }

    /// A map tap the game heard but has nothing to do with: your own land, or a target with no
    /// land border and no sea route. One soft neutral tap, never the error sound or a message.
    pub(crate) fn play_tap_idle(&mut self, now: Instant) {
        if !self.client_active || !Self::open_gap(&mut self.last_idle_tap, now, IDLE_TAP_GAP) {
            return;
        }
        self.push_ui(AudioCue::UiClick, 0, 0.6, None);
    }

    pub(crate) fn play_result(&mut self, won: bool) {
        if !self.client_active || self.result_played {
            return;
        }
        self.result_played = true;
        self.push_ui(
            if won {
                AudioCue::Victory
            } else {
                AudioCue::Defeat
            },
            0,
            1.0,
            None,
        );
    }

    pub(crate) fn play_ffa_placement(&mut self, placement: u16) {
        if !self.client_active || self.result_played {
            return;
        }
        self.result_played = true;
        match placement {
            1 => self.push_ui(AudioCue::Victory, 0, 1.0, None),
            2..=4 => self.push_ui(AudioCue::Defeat, 1, 1.0, None),
            _ => self.push_ui(AudioCue::Defeat, 2, 1.0, None),
        }
    }

    // ── Internal Helpers ───────────────────────────────────────────────

    fn playing_allowed(&self) -> bool {
        self.client_active && self.phase == TrackedPhase::Playing && !self.result_played
    }

    fn next_seed(&mut self, explicit: Option<u32>) -> u32 {
        if let Some(s) = explicit {
            return s & 0x00FF_FFFF;
        }
        self.seed_seq = self.seed_seq.wrapping_mul(1664525).wrapping_add(1013904223);
        self.seed_seq & 0x00FF_FFFF
    }

    fn has_pending_cue(&self, cue: AudioCue, subtype: u8) -> bool {
        let cue_id = cue as u16 as f32;
        let sub = f32::from(subtype);
        self.pending
            .chunks_exact(AUDIO_EVENT_STRIDE)
            .any(|slot| slot[0] == cue_id && slot[1] == sub)
    }

    fn push_spatial(
        &mut self,
        cue: AudioCue,
        subtype: u8,
        spatial: SpatialSoundParams,
        intensity: f32,
        seed: Option<u32>,
    ) {
        if self.has_pending_cue(cue, subtype) {
            return;
        }
        let (pan, gain) = spatial_pan_gain(spatial);
        if gain <= 0.02 {
            return;
        }
        let s = self.next_seed(seed);
        self.pending.extend_from_slice(&[
            cue as u16 as f32,
            f32::from(subtype),
            pan,
            gain,
            intensity.clamp(0.0, 1.0),
            s as f32,
        ]);
    }

    fn push_ui(&mut self, cue: AudioCue, subtype: u8, intensity: f32, seed: Option<u32>) {
        if self.has_pending_cue(cue, subtype) {
            return;
        }
        let s = self.next_seed(seed);
        self.pending.extend_from_slice(&[
            cue as u16 as f32,
            f32::from(subtype),
            0.0,
            1.0,
            intensity.clamp(0.0, 1.0),
            s as f32,
        ]);
    }

    fn open_gap(last: &mut Option<Instant>, now: Instant, gap: Duration) -> bool {
        if last.is_some_and(|previous| now.duration_since(previous) < gap) {
            return false;
        }
        *last = Some(now);
        true
    }
}
