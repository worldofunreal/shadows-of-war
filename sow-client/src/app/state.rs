pub use crate::death_nameplate::{DeathNameplateAnimation, DeathNameplateReward};
pub(crate) use crate::death_nameplate::{elimination_visible_to_viewer, local_gold_reward};
use sow_render::text::{NameplateStatusSprite, PreparedText};
use std::collections::{HashMap, VecDeque};
use web_time::{Duration, Instant};

/// Subset of [`sow_core::protocol::ProjectileSnapshot`] for detonation / launch detection.
#[derive(Clone, Copy, Debug)]
pub struct TrackedProjectile {
    pub kind: sow_core::game::ProjectileKind,
    pub dst_tile: u32,
    pub current_tile: u32,
    pub split_tile: u32,
    pub owner_id: u16,
    pub path_cursor: usize,
    pub steps_per_tick: u8,
    pub path_len: usize,
}

impl TrackedProjectile {
    pub fn from_snapshot(proj: &sow_core::protocol::ProjectileSnapshot) -> Self {
        let current_tile = proj
            .path
            .get(proj.path_cursor.min(proj.path.len().saturating_sub(1)))
            .copied()
            .unwrap_or(proj.dst_tile);
        Self {
            kind: proj.kind,
            dst_tile: proj.dst_tile,
            current_tile,
            split_tile: proj
                .path
                .get(
                    (proj.path.len() / 2).next_multiple_of(usize::from(proj.steps_per_tick.max(1))),
                )
                .copied()
                .unwrap_or(proj.dst_tile),
            owner_id: proj.owner_id,
            path_cursor: proj.path_cursor,
            steps_per_tick: proj.steps_per_tick,
            path_len: proj.path.len(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PlayerPaletteCacheKey {
    pub tick: u64,
    pub blend_mode_bits: u32,
    pub tribe_blend_mode_bits: u32,
    pub my_player_id: u16,
    pub player_count: usize,
}

pub struct PlayerPaletteCache {
    pub key: PlayerPaletteCacheKey,
    pub dirty: bool,
    pub colors: Box<crate::render::gpu::PlayerColors>,
    pub skin_styles: Box<crate::render::gpu::PlayerSkinStyles>,
}

pub struct GraphicsState {
    pub window: Option<Box<dyn winit::window::Window>>,
    pub surface: Option<blade_graphics::Surface>,
    pub render_ctx: Option<crate::render::gpu::RenderContext>,
    pub map_renderer: Option<crate::render::gpu::MapRenderer>,
    /// The shop's PREVIEW; made on first use and released when a match loads.
    pub(crate) skin_preview: Option<Box<crate::render::SkinPreview>>,
    pub blast_renderer: Option<crate::render::gpu::BlastRenderer>,
    pub mover_renderer: Option<crate::render::gpu::MoverRenderer>,
    pub text_renderer: Option<crate::render::gpu::TextRenderer>,
    /// The portrait each avatar atlas slot holds this match.
    pub avatars: crate::render::avatars::AvatarSlots,
    pub prev_sync_point: Option<blade_graphics::SyncPoint>,
    pub needs_first_upload: bool,
    pub text_atlas_uploaded: bool,
    pub mover_atlas_uploaded: bool,
    pub configured_physical: winit::dpi::PhysicalSize<u32>,
    pub player_palette_cache: Option<PlayerPaletteCache>,
}

/// One-shot timings for a multiplayer match handoff and loader. These events are
/// intentionally client-local: they do not alter the wire protocol or gate
/// relay admission.
/// The timestamps let us separate relay connection time from local engine/GPU work.
#[derive(Default)]
pub struct LoadTelemetry {
    pub started_at: Option<web_time::Instant>,
    pub relay_connected_at: Option<web_time::Instant>,
    pub engine_init_complete_at: Option<web_time::Instant>,
    pub gpu_upload_submitted_at: Option<web_time::Instant>,
    pub snapshot_available_at: Option<web_time::Instant>,
    pub ready_sent_at: Option<web_time::Instant>,
    pub loader_ready_at: Option<web_time::Instant>,
}

/// The follow camera's view of a ship (warship or transport boat): a critically damped copy of
/// its interpolated position, whose velocity gives the look-ahead along its heading.
#[derive(Clone, Copy, Debug)]
pub struct GuideRig {
    /// The lesson focus this rig belongs to; a new focus starts a new rig.
    pub boat: bool,
    pub id: u64,
    pub subject: [f32; 2],
    pub velocity: [f32; 2],
    /// False after a frame without follow (a gesture, a menu, a shot): resume from the ship.
    pub tracking: bool,
    /// The one small zoom-out of this lesson already happened; later ships keep the player's zoom.
    pub framed: bool,
}

#[derive(Default)]
pub struct TutorialObservation {
    // Only accepted player orders, before the Council runs in tick().
    pub has_shore: bool,
    /// Neutral land touches the player's border (found in the same pass as contacts, any lesson).
    pub free_land: bool,
    pub manual_builds: u32,
    pub manual_attacks: u32,
    pub manual_attacks_by_owner: std::collections::BTreeMap<u16, u32>,
    /// Whom the player just ordered an attack on, until the hand picks it up.
    pub last_attack_owner: Option<u16>,
    /// The opponent the hand holds. Only the player's own attack moves it, or losing its border.
    pub held_victim: u16,
    pub manual_expansions: u32,
    /// The last wilderness tile the player tapped. The five-tap lesson pushes on that way; the next lesson aims away.
    pub last_expand_tile: Option<u32>,
    pub manual_transports: u32,
    pub manual_nukes: std::collections::BTreeSet<String>,
    pub manual_emotes_by_kind: std::collections::BTreeMap<String, u64>,
    pub guide_focus: String,
    /// Only release a glide if it still belongs to this mover.
    pub guide_follow: Option<(u64, (f32, f32))>,
    /// Smoothed subject of the ship follow camera; see `follow_tutorial_mover`.
    pub guide_rig: Option<GuideRig>,
    pub guide_landing: Option<(u64, Option<u32>)>,
    /// The entity the crossing lesson's boats last sailed at; later boats keep aiming at it until it falls.
    pub boat_target: Option<u16>,
    pub seen_attacks: std::collections::HashSet<u64>,
    pub attacks_by_faction_id: std::collections::BTreeMap<String, u64>,
    pub incoming_attack_faction_ids: std::collections::BTreeSet<String>,
    pub seen_fleets: std::collections::HashSet<u64>,
    pub transport_landings: u64,
    pub council_cities_building: std::collections::HashSet<u64>,
    pub council_cities_ready: u64,
    pub seen_fleets_by_type: std::collections::BTreeMap<String, u64>,
    pub seen_transport_fleets_by_faction_id: std::collections::BTreeMap<String, u64>,
    pub warship_queues_started: u64,
    pub nuke_queues_started: u64,
    pub nukes_armed: u64,
    pub seen_structures: std::collections::HashSet<u64>,
    pub seen_buildings_by_kind: std::collections::BTreeMap<String, std::collections::HashSet<u64>>,
    pub owned_structures: std::collections::HashSet<u64>,
    pub owned_structure_kinds: std::collections::HashMap<u64, sow_core::game::BuildingKind>,
    pub seen_cities: std::collections::HashSet<u64>,
    pub seen_defeated: std::collections::HashSet<u16>,
    pub seen_defeated_faction_ids: std::collections::HashSet<String>,
    pub eliminated_faction_ids: std::collections::BTreeSet<String>,
    pub pre_defeat_faction_ids: std::collections::BTreeSet<String>,
    pub seen_contacts: std::collections::HashSet<u16>,
    pub seen_contact_faction_ids: std::collections::HashSet<String>,
    pub seen_nukes: std::collections::HashSet<u64>,
    pub seen_nukes_by_kind: std::collections::BTreeMap<String, u64>,
    pub rank_target_player_id: Option<u16>,
    pub nuke_target_player_id: Option<u16>,
    pub warship_move_orders: u64,
    /// The latest move: its ships, target tile and time. Orders since the last settle.
    pub warship_move_last: Option<(Vec<u64>, u32, web_time::Instant)>,
    pub warship_move_streak: u32,
    /// `warship_move_orders` once the latest move settled (arrived, or 5 s after a re-order).
    pub warship_moves_settled: u64,
    pub warship_patrol_orders: u64,
    pub ally_support_deliveries: u64,
    pub support_deliveries_by_faction_id:
        std::collections::BTreeMap<String, CampaignSupportReceipt>,
    pub structure_upgrades: u64,
    pub structure_levels: std::collections::BTreeMap<String, u64>,
    /// Highest level per campaign faction id and building kind, for faction-scoped structure triggers.
    pub faction_structure_levels:
        std::collections::BTreeMap<String, std::collections::BTreeMap<String, u64>>,
    pub city_upgrades: u64,
    pub city_levels: u64,
    pub port_upgrades: u64,
    pub port_levels: u64,
    pub resource_transfers: u64,
    pub resource_requests: u64,
    pub alliance_requests_submitted: u64,
    pub resource_transfers_by_recipient_faction_id:
        std::collections::BTreeMap<String, ResourceTransferCounts>,
    pub resource_requests_by_target_faction_id: std::collections::BTreeMap<String, u64>,
    pub resource_requests_by_target_resources:
        std::collections::BTreeMap<String, ResourceRequestCounts>,
    pub resource_requests_rejected_faction_ids: std::collections::BTreeSet<String>,
    pub resource_requests_accepted_faction_ids: std::collections::BTreeSet<String>,
    /// The exact scripted incoming request the deploy_ffa lesson is waiting for.
    pub campaign_resource_request: Option<(u16, u16, u32)>,
    /// Faction-specific campaign assault readiness cached once per simulation tick.
    pub campaign_assault_readiness_tick: Option<u64>,
    pub campaign_assault_ready_faction_ids: std::collections::BTreeSet<String>,
    pub alliances_broken_faction_ids: std::collections::BTreeSet<String>,
    pub seen_alliances: std::collections::HashSet<u16>,
    pub seen_alliance_faction_ids: std::collections::HashSet<String>,
    pub alliances_formed: u64,
    pub alliances_initialized: bool,
    /// Sum of positive per-update territory changes, excluding the initial spawn.
    pub tiles_gained: u64,
    /// Accepted neutral-land attack orders, independent of when territory is captured.
    pub wilderness_orders_accepted: u64,
    pub previous_tiles: Option<u32>,
    pub guide_tick: u64,
    pub guide_target_owner: u16,
    pub guide_expand: Option<u32>,
    pub guide_assault: Option<u32>,
    pub guide_target_action: Option<u32>,
    pub guide_target_attack: Option<u32>,
    pub guide_target_approach: Option<u32>,
    /// Legal building tiles ranked by nameplate and border clearance for this tutorial tick.
    pub guide_build_site_candidates: Vec<(bool, u32, u32, u32)>,
    pub guide_build_sites_needed: bool,
    pub guide_build_site_kind: Option<sow_core::game::BuildingKind>,
    pub guide_build_site_city_id: Option<u64>,
    pub guide_build_site_nameplate_tile: Option<(i32, i32)>,
    /// Viewport center tile ranking victory-focus targets; panning re-ranks them.
    pub guide_camera_tile: Option<(i32, i32)>,
    /// Per tick (tick, building count, tile count, finished city count and max level): finished City with a legal new Port site, else owned shore.
    pub port_sites: Option<(u64, usize, u32, (usize, u8), Option<u64>, Option<u32>)>,
    /// Cumulative drag during the direction-agnostic camera move lesson, in views (the shorter side).
    pub camera_pan_views: f64,
    pub camera_pan_last_center: Option<[f32; 2]>,
    pub camera_pan_last_zoom: f32,
    pub camera_pan_marker_id: Option<u16>,
    /// Per-tick cache of resolved upgrade/upgrading building anchors so camera pans only re-project.
    pub building_anchors_cache_key: Option<(u64, u16, usize)>,
    pub cached_upgrade_buildings: Vec<(sow_core::game::BuildingKind, u32, u64, u8, u8, bool)>,
    pub cached_upgrading_buildings: Vec<(sow_core::game::BuildingKind, u32, u64, u8, u8, bool)>,
    pub cached_top_city_military_camps: usize,
}

#[derive(Clone, Copy, Debug, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TutorialPausedAction {
    ExpandOnceThenResume,
    AttackOnceThenResume,
    AttackRatioOnly,
    SendResourcesStayPaused,
    RequestResourcesStayPaused,
    RequestAllianceStayPaused,
    BuildUntilStarted,
    UpgradeUntilStarted,
    TransportFleetUntilLaunched,
    QueueWarshipUntilStarted,
    QueueNukeUntilStarted,
    LaunchNukeUntilFired,
    /// Deploy while the countdown stays frozen; redeploying is allowed until the step ends.
    SpawnStayPaused,
    /// Holds the game while the era card offer is open; choosing a card is the only action.
    EraOfferStayPaused,
    /// Recalls an outgoing attack/expansion while paused, then resumes so troops march home.
    CancelAttackThenResume,
    /// Accepts an incoming alliance offer while paused, then resumes for the sealed beat.
    AcceptAllianceThenResume,
    /// Accepts or rejects an incoming resource request while paused, then resumes.
    ResolveResourceRequestThenResume,
    /// Switches selected warships to patrol while paused, then resumes.
    PatrolWarshipsThenResume,
}

#[derive(Default)]
pub struct CampaignSupportReceipt {
    pub deliveries: u64,
    pub gold: f64,
    pub troops: f64,
    pub first_tick: u64,
}

#[derive(Default)]
pub struct ResourceTransferCounts {
    pub total: u64,
    pub gold: u64,
    pub troops: u64,
    pub gold_troops: u64,
}

#[derive(Default)]
pub struct ResourceRequestCounts {
    pub total: u64,
    pub gold: u64,
    pub troops: u64,
    pub gold_troops: u64,
}

impl TutorialObservation {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

impl LoadTelemetry {
    pub fn reset_for_relay_handoff(&mut self) {
        *self = Self::default();
        let now = web_time::Instant::now();
        self.started_at = Some(now);
        Self::log_phase("relay_connect_start", None, now);
    }

    pub fn mark_relay_connected(&mut self) {
        self.mark_once("relay_connect_complete", |s| &mut s.relay_connected_at);
    }

    pub fn mark_engine_init_complete(&mut self) {
        self.mark_once("engine_init_complete", |s| &mut s.engine_init_complete_at);
    }

    pub fn mark_gpu_upload_submitted(&mut self) {
        self.mark_once("gpu_upload_submitted", |s| &mut s.gpu_upload_submitted_at);
    }

    pub fn mark_snapshot_available(&mut self) {
        self.mark_once("snapshot_available", |s| &mut s.snapshot_available_at);
    }

    pub fn mark_ready_sent(&mut self) {
        self.mark_once("ready_sent", |s| &mut s.ready_sent_at);
    }

    pub fn mark_loader_ready(&mut self) {
        self.mark_once("loader_ready", |s| &mut s.loader_ready_at);
    }

    fn mark_once<F>(&mut self, phase: &'static str, slot: F)
    where
        F: FnOnce(&mut Self) -> &mut Option<web_time::Instant>,
    {
        let target = slot(self);
        if target.is_some() {
            return;
        }
        let now = web_time::Instant::now();
        *target = Some(now);
        Self::log_phase(phase, self.started_at, now);
        crate::store_portals::track_product_event_with(
            "load_stage",
            &serde_json::json!({ "stage": phase }),
        );
    }

    fn log_phase(
        phase: &'static str,
        started_at: Option<web_time::Instant>,
        now: web_time::Instant,
    ) {
        let elapsed_ms = started_at
            .map(|start| now.duration_since(start).as_millis())
            .unwrap_or(0);
        log::info!(
            "[CLIENT TELEMETRY] phase={} elapsed_ms={}",
            phase,
            elapsed_ms
        );
    }
}

pub struct NetState {
    pub client: Option<sow_net::client::SowClient>,
    /// Only receives durable exit acknowledgment; never reconnects for rewards.
    pub closing_game: Option<sow_net::client::SowClient>,
    pub connect_tx: WakeSender<(String, Result<sow_net::client::SowClient, String>)>,
    pub connect_rx:
        crossbeam_channel::Receiver<(String, Result<sow_net::client::SowClient, String>)>,
    pub ws_url: String,
    pub orchestrator_url: String,
    /// Owner pinned by the last orchestrator handshake for the current lobby.
    pub lobby_owner_release_id: Option<String>,
    pub lobby_owner_ws_url: Option<String>,
    pub lobby_owner_reconnect_failures: u8,
    pub is_offline: bool,
    /// Idle orchestrator socket kept through an offline match; the menu return takes it back.
    pub parked_client: Option<sow_net::client::SowClient>,
    pub ws_connect_fail_backoff_ms: u64,
    /// Consecutive socket loss / failed reconnect events in the current outage.
    pub ws_connect_failure_count: u32,
    /// Normalized cause last written to the console, to suppress repeated identical errors.
    pub ws_last_connect_error: Option<String>,
    pub ws_last_connect_log_at: Option<web_time::Instant>,
    pub ws_connect_not_before: web_time::Instant,
    pub ws_reconnect_after_resume: bool,
    pub current_ping_ms: Option<u32>,
    pub last_ping_time: web_time::Instant,
    pub load_telemetry: LoadTelemetry,
    /// Set when the orchestrator handed us off to a game relay (Start carried
    /// relay_host). The loader uses this instead of string-matching ws_url.
    pub relay_handoff_done: bool,
    /// Cancels an in-flight socket open before it can send an obsolete admission ticket.
    pub pending_relay_connect: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// Total time allowed for the current handoff or reconnect.
    pub relay_retry_until: Option<web_time::Instant>,
    /// Deadline for the admission acknowledgment or for the first turn after GameReady.
    pub relay_response_due: Option<web_time::Instant>,
    /// Prevents sending the match-load completion frame more than once.
    pub game_ready_sent: bool,
}

pub struct SimState {
    pub engine: Option<sow_core::engine::SowEngine>,
    #[cfg(target_arch = "wasm32")]
    pub(crate) match_analytics: Option<crate::sim::analytics::MatchAnalyticsCollector>,
    pub current_snapshot: Option<sow_core::protocol::SimSnapshot>,
    pub turn_queue: std::collections::VecDeque<sow_core::protocol::Turn>,
    /// Last relay turn applied to the engine. A reconnect replays the relay's recent
    /// history, and turns at or below this number were already applied.
    pub last_turn_number: Option<u64>,
    pub latest_local_spawn: Option<(u64, u32, u32)>,
    pub my_player_id: Option<u16>,
    pub my_lobby_id: Option<u64>,
    /// Short-lived capability used only for the direct relay Ready frame.
    pub relay_ticket: Option<(u64, u16, String)>,
    /// Rotating capability returned by the relay for the next reconnect.
    pub relay_reconnect_ticket: Option<String>,
    pub map_w: u32,
    pub map_h: u32,
    pub offline_tick_timer: f32,
    /// Wall-clock anchor for offline sim pacing (decoupled from render interp).
    pub offline_last_update: web_time::Instant,
    pub offline_intents: Vec<sow_core::protocol::GameplayIntent>,
    pub last_synced_cost_tick: Option<u64>,
    pub last_synced_hud_key: Option<(u64, Option<u16>)>,
    pub config: sow_core::game_config::GameConfig,
    pub paused: bool,
    pub tutorial_observation: TutorialObservation,
    pub fog_explored: sow_core::bitset::DenseBitSet,
    pub fog_visible: sow_core::bitset::DenseBitSet,
    pub fog_dirty: bool,
    pub force_fog_upload: bool,
}

pub struct InputState {
    pub tabletop: Option<std::sync::Arc<sow_render::map_renderer::Tabletop>>,
    pub camera_x: f32,
    pub camera_y: f32,
    pub camera_zoom: f32,
    pub target_zoom: f32,
    pub screen_w: f32,
    pub screen_h: f32,
    pub dragging: bool,
    pub last_mouse_x: f64,
    pub last_mouse_y: f64,
    pub hover_pointer: HoverPointer,
    pub active_touches: std::collections::HashMap<u64, (f64, f64)>,
    pub map_pointer_start: Option<MapPointerStart>,
    pub last_pinch_state: Option<(f64, f64, f64)>,
    /// Touch pan distance still owed to the camera during building placement.
    pub touch_pan_residual: (f32, f32),
    pub map_context_menu: Option<MapContextMenu>,
    pub map_context_menu_session: u64,
    pub last_selected_city_id: Option<u64>,
    /// Time of the last accepted right press; a repeat inside the lockout is ignored.
    pub last_right_press: Option<web_time::Instant>,
    pub building_drag: Option<BuildingDrag>,
    pub shift_pressed: bool,
    pub has_snapped_camera_to_spawn: bool,
    pub spawn_intent_rate: sow_core::spawn_rate_limit::SpawnIntentRateLimit,
    pub key_pan_up: bool,
    pub key_pan_down: bool,
    pub key_pan_left: bool,
    pub key_pan_right: bool,
    pub camera_focus_target: Option<(f32, f32)>,
    pub camera_focus_waiting_for_input_release: bool,
    pub tutorial_camera_focus: bool,
    /// The HUD Home glide in progress: it keeps its quick rate inside the tutorial too.
    pub home_camera_glide: bool,
    pub camera_shot: Option<CameraShot>,
    pub tutorial_zoom_in_events: u64,
    pub tutorial_zoom_out_events: u64,
    pub tutorial_camera_drag_events: u64,
    pub tutorial_camera_key_pan_events: u64,
    pub tutorial_camera_drag_recorded: bool,
    pub input_focused: bool,
}

impl InputState {
    pub fn project_board(&self, point: [f32; 2]) -> [f32; 2] {
        self.tabletop
            .as_ref()
            .map_or(point, |table| table.project(point))
    }

    pub fn world_to_screen(&self, point: [f32; 2]) -> [f32; 2] {
        self.board_to_screen(self.project_board(point))
    }

    /// A point already projected onto the board (airborne things carry their own height).
    pub fn board_to_screen(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [
            self.camera_x + x * self.camera_zoom,
            self.camera_y + y * self.camera_zoom,
        ]
    }

    pub fn screen_to_world(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let point = [
            (x - self.camera_x) / self.camera_zoom,
            (y - self.camera_y) / self.camera_zoom,
        ];
        self.tabletop
            .as_ref()
            .map_or(point, |table| table.unproject(point))
    }

    pub fn world_bounds_for_screen(
        &self,
        [left, top]: [f32; 2],
        [right, bottom]: [f32; 2],
    ) -> ([f32; 2], [f32; 2]) {
        let ys = [
            (top - self.camera_y) / self.camera_zoom,
            (bottom - self.camera_y) / self.camera_zoom,
        ];
        let [min_y, max_y] = self
            .tabletop
            .as_deref()
            .map_or(ys, |table| table.unproject_y_bounds(ys));
        (
            [(left - self.camera_x) / self.camera_zoom, min_y],
            [(right - self.camera_x) / self.camera_zoom, max_y],
        )
    }

    pub fn world_rect_visible(&self, [x0, y0, x1, y1]: [f32; 4], margin: f32) -> bool {
        let ([left, top], [right, bottom]) = self.world_bounds_for_screen(
            [-margin, -margin],
            [self.screen_w + margin, self.screen_h + margin],
        );
        x1 >= left && x0 <= right && y1 >= top && y0 <= bottom
    }

    pub fn board_y_scale(&self) -> f32 {
        if self.tabletop.is_some() {
            sow_render::map_renderer::TABLETOP_Y_SCALE
        } else {
            1.0
        }
    }

    pub fn is_pointer_gesture_active(&self) -> bool {
        self.dragging
            || self.building_drag.is_some()
            || self.last_pinch_state.is_some()
            || !self.active_touches.is_empty()
    }
}

/// Scripted campaign camera move: waypoints of (world center, zoom) played over `seconds`.
pub struct CameraShot {
    pub keys: Vec<((f32, f32), f32)>,
    pub seconds: f32,
    pub elapsed: f32,
    /// Camera (x, y, zoom) as the shot last left it. Any other change means the player took over.
    pub left_at: (f32, f32, f32),
    /// Machinima moves are code-directed: player drag, zoom and key pan are ignored until they land.
    pub machinima: bool,
    /// Catches up with a moving ship: the player keeps giving orders while it runs.
    pub follow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverPointer {
    None,
    Mouse,
    Touch,
}

#[derive(Clone, Copy)]
pub struct BuildingDrag {
    pub offset: (f32, f32),
    pub mobile_touch: bool,
}

pub struct MapPointerStart {
    pub started_at: web_time::Instant,
    pub x: f64,
    pub y: f64,
    pub is_touch: bool,
    pub action_sent: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct MapContextMenu {
    pub x: f32,
    pub y: f32,
    pub tile_idx: u32,
    pub session: u64,
    pub view: MapContextMenuView,
    pub building_kind: Option<sow_core::game::BuildingKind>,
    pub building_level: u8,
    pub building_under_construction: bool,
    pub opened_at: web_time::Instant,
}

/// What the web rankings panel is looking at. Rust sorts, filters and sends only that window.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct LeaderboardView {
    pub sort: LeaderboardSort,
    pub team: Option<sow_core::protocol::Team>,
    pub players: LeaderboardPlayers,
    pub query: String,
    /// Position of the first row wanted among the matching players, and how many.
    pub first: usize,
    pub count: usize,
}

impl Default for LeaderboardView {
    fn default() -> Self {
        Self {
            sort: LeaderboardSort::default(),
            team: None,
            players: LeaderboardPlayers::default(),
            query: String::new(),
            first: 0,
            count: 30,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaderboardSort {
    #[default]
    Rank,
    Troops,
    Gold,
    TroopRate,
    GoldRate,
    Kills,
    Alpha,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaderboardPlayers {
    #[default]
    All,
    Humans,
    Bots,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapContextMenuView {
    BuildingDetails,
    Radial,
}

impl MapContextMenuView {
    /// True when the view re-anchors to its world position every frame, so camera moves
    /// (pan, pinch, wheel zoom, LOD changes) must keep it open. Decide for every new view.
    pub fn follows_camera(self) -> bool {
        match self {
            Self::BuildingDetails => true,
            // Drawn around the fixed screen point that opened it.
            Self::Radial => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ClickMarker {
    pub world_x: f32,
    pub world_y: f32,
    pub origin_world: Option<[f32; 2]>,
    pub start_time: web_time::Instant,
    pub kind: ClickMarkerKind,
}

#[derive(Clone, Copy, Debug)]
pub enum ClickMarkerKind {
    Generic,
    TroopOrder { target_owner: u16, strength: f32 },
    TransportOrder,
    WarshipMove,
}

#[derive(Clone, Debug)]
pub(crate) struct TradeGoldPopup {
    pub amount: f64,
    pub world: [f32; 2],
    pub start_time: Instant,
    pub prepared_amount: Option<(u32, PreparedText)>,
}

pub(crate) struct TroopReturnPopup {
    pub amount: f64,
    pub penalized: bool,
    pub avatar: sow_core::player::AvatarIdentity,
    pub world: [f32; 2],
    pub start_time: Instant,
    pub prepared_amount: Option<(u32, PreparedText)>,
}

#[derive(Clone, Debug)]
pub struct TransportTargetMarker {
    pub tile_idx: u32,
    pub eta_seconds: Option<u32>,
    pub eta_text: String,
    pub is_warship: bool,
    /// A nuke's epicenter: same ETA readout, its own beacon colour and pulse.
    pub is_nuke: bool,
    pub start_time: web_time::Instant,
    pub fade_out_at: Option<web_time::Instant>,
}

#[derive(Clone, Debug)]
pub(crate) struct WorldImpact {
    pub tile_x: u32,
    pub tile_y: u32,
    pub color: [f32; 3],
    /// The colour of the hero ability behind this impact, drawn as an outer ring.
    /// `None` for impacts that are not an ability.
    pub cue_color: Option<[f32; 3]>,
    pub start_time: web_time::Instant,
}

/// The colour of an ability family's visual cue. Each family has its own colour, so
/// the effect is recognisable on the map.
pub fn ability_cue_rgb(cue: sow_core::geo_entities::Cue) -> [f32; 3] {
    use sow_core::geo_entities::Cue;
    match cue {
        Cue::Strength => [0.86, 0.15, 0.15],
        Cue::Conquest => [0.98, 0.45, 0.09],
        Cue::Income => [0.98, 0.80, 0.08],
        Cue::Tower => [0.58, 0.64, 0.72],
        Cue::City => [0.91, 0.47, 0.98],
        Cue::Losses => [0.13, 0.77, 0.37],
        Cue::Alliance => [0.18, 0.83, 0.75],
        Cue::Retreat => [0.51, 0.55, 0.97],
        Cue::Naval => [0.08, 0.48, 0.92],
    }
}

pub const MAX_ALLIANCE_CELEBRATIONS: usize = 4;

pub struct AllianceCelebration {
    pub ally_id: u16,
    pub start_time: web_time::Instant,
}

fn queue_alliance_celebration(
    celebrations: &mut std::collections::VecDeque<AllianceCelebration>,
    ally_id: u16,
    now: web_time::Instant,
) {
    if ally_id == 0 {
        return;
    }
    if let Some(index) = celebrations
        .iter()
        .position(|effect| effect.ally_id == ally_id)
    {
        let _ = celebrations.remove(index);
    }
    while celebrations.len() >= MAX_ALLIANCE_CELEBRATIONS {
        celebrations.pop_front();
    }
    celebrations.push_back(AllianceCelebration {
        ally_id,
        start_time: now,
    });
}

pub(crate) fn alliance_celebration_age(
    start_time: web_time::Instant,
    now: web_time::Instant,
    duration: f32,
) -> Option<f32> {
    let elapsed = now.duration_since(start_time).as_secs_f32();
    (duration > 0.0 && elapsed < duration).then_some(elapsed / duration)
}

/// Entity requesting terms in the open tutorial dialog: its territory border
/// glows gold until the dialog is resolved.
pub struct DialogBorderHighlight {
    pub player_id: u16,
    pub start_time: web_time::Instant,
}

pub struct DevVfxPreview {
    pub target: u8,
    pub phase: f32,
    pub paused: bool,
    pub repeat: bool,
    pub active: bool,
    pub playing: bool,
    last_update: web_time::Instant,
}

impl DevVfxPreview {
    pub const ATTACK_FLASH: u8 = 1;
    pub const CONQUEST: u8 = 2;
    pub const ALLIANCE: u8 = 3;
    pub const DIALOG: u8 = 7;
    pub const ALERT: u8 = 8;

    pub fn new(now: web_time::Instant) -> Self {
        Self {
            target: Self::ATTACK_FLASH,
            phase: 0.0,
            paused: true,
            repeat: true,
            active: false,
            playing: false,
            last_update: now,
        }
    }

    pub fn duration(&self, config: &crate::theme::dev_config::DevConfig) -> f32 {
        match self.target {
            Self::ATTACK_FLASH => config.value("attack.flash.duration")[0],
            Self::CONQUEST => config.conquest_duration,
            Self::ALLIANCE => config.value("alliance.duration")[0],
            Self::ALERT => config.value("alert.duration")[0],
            _ => 3.0,
        }
    }

    pub fn advance(&mut self, now: web_time::Instant, duration: f32) -> f32 {
        let elapsed = now.duration_since(self.last_update).as_secs_f32();
        self.last_update = now;
        if self.active && self.playing && !self.paused {
            if duration <= 0.0 {
                self.phase = 1.0;
                self.playing = false;
                self.paused = true;
            } else {
                self.phase += elapsed / duration;
                if self.phase >= 1.0 {
                    if self.repeat {
                        self.phase = self.phase.fract();
                    } else {
                        self.phase = 1.0;
                        self.playing = false;
                        self.paused = true;
                    }
                }
            }
        }
        self.phase
    }

    pub fn set_target(&mut self, target: u8, now: web_time::Instant) {
        if matches!(
            target,
            Self::ATTACK_FLASH | Self::CONQUEST | Self::ALLIANCE | Self::DIALOG | Self::ALERT
        ) {
            self.target = target;
            self.phase = 0.0;
            self.active = false;
            self.playing = false;
            self.paused = true;
            self.last_update = now;
        }
    }

    pub fn set_phase(&mut self, phase: f32, now: web_time::Instant) {
        if phase.is_finite() {
            self.phase = phase.clamp(0.0, 1.0);
            self.active = true;
            self.playing = false;
            self.paused = true;
            self.last_update = now;
        }
    }

    pub fn set_paused(&mut self, paused: bool, now: web_time::Instant) {
        self.paused = paused;
        self.playing = self.active && !paused;
        self.last_update = now;
    }

    pub fn replay(&mut self, now: web_time::Instant) {
        self.phase = 0.0;
        self.active = true;
        self.playing = true;
        self.paused = false;
        self.last_update = now;
    }
}

#[derive(Clone, Debug)]
pub struct AttackBadgeLabel {
    pub troops: f64,
    /// Troop count the next troop-gain pop is measured from. Set when a pop starts and lowered
    /// when troops fall, so gains that arrive inside the spacing window add up into one pop.
    pub observed_troops: f64,
    pub text: String,
    pub prepared: sow_render::text::PreparedText,
    pub width: f32,
    pub height: f32,
    pub last_update: web_time::Instant,
    pub bump_at: Option<web_time::Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CascadeCalloutKind {
    Advance,
    Capture,
    Surge,
    KillStreak,
    MultiKill,
    NavalStreak,
    NuclearStreak,
    UpgradeStreak,
    StructureCaptureStreak,
    LandingStreak,
    AttackStalled,
    AttackOrder,
    AttackCombo,
}

impl CascadeCalloutKind {
    pub(crate) fn is_streak(self) -> bool {
        matches!(
            self,
            Self::KillStreak
                | Self::MultiKill
                | Self::NavalStreak
                | Self::NuclearStreak
                | Self::UpgradeStreak
                | Self::StructureCaptureStreak
                | Self::LandingStreak
                | Self::AttackCombo
        )
    }

    /// How hard a streak callout burns at `step`: 0 (no fire) to 1. A first kill has none; kills
    /// climb to step 8, the other streaks have three milestones, and combos stay below both.
    pub(crate) fn streak_heat(self, step: u8) -> f32 {
        let step = f32::from(step);
        let heat = match self {
            Self::KillStreak | Self::MultiKill => (step - 1.0) / 7.0,
            Self::NuclearStreak => 0.45 * step,
            Self::NavalStreak
            | Self::UpgradeStreak
            | Self::StructureCaptureStreak
            | Self::LandingStreak => 0.3 * step,
            Self::AttackCombo => 0.15 + 0.12 * (step - 1.0),
            _ => 0.0,
        };
        heat.clamp(0.0, 1.0)
    }

    pub(crate) fn is_kill_streak(self) -> bool {
        matches!(self, Self::KillStreak | Self::MultiKill)
    }

    fn cascade_priority(self) -> u8 {
        match self {
            Self::KillStreak
            | Self::MultiKill
            | Self::NavalStreak
            | Self::NuclearStreak
            | Self::UpgradeStreak
            | Self::StructureCaptureStreak
            | Self::LandingStreak => 4,
            Self::Surge => 3,
            Self::Capture => 2,
            Self::Advance => 1,
            Self::AttackStalled | Self::AttackOrder | Self::AttackCombo => 0,
        }
    }

    pub(crate) fn duration(self) -> f32 {
        match self {
            Self::AttackStalled => 0.95,
            Self::AttackOrder => 1.15,
            Self::AttackCombo => 1.5,
            _ => 1.65,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StreakCategory {
    HumanElimination,
    TribeElimination,
    NationElimination,
    NavalSink,
    NuclearDetonation,
    BuildingUpgrade,
    BuildingCapture,
    TransportLanding,
}

impl StreakCategory {
    pub(crate) fn for_victim_type(player_type: sow_core::player::PlayerType) -> Self {
        match player_type {
            sow_core::player::PlayerType::Human => Self::HumanElimination,
            sow_core::player::PlayerType::Bot => Self::TribeElimination,
            sow_core::player::PlayerType::Nation => Self::NationElimination,
        }
    }

    fn initial_activity_milestones(self) -> &'static [u32] {
        match self {
            Self::NavalSink | Self::BuildingCapture | Self::TransportLanding => &[3, 6, 10],
            Self::NuclearDetonation => &[2, 4],
            Self::BuildingUpgrade => &[5, 15, 30],
            _ => &[],
        }
    }

    fn first_repeating_activity_milestone(self) -> u32 {
        // Reserve streak callouts for intentional milestones instead of repeating every 8 actions.
        u32::MAX
    }

    fn activity_step(self, milestone: u32) -> u8 {
        let milestones = self.initial_activity_milestones();
        let step = milestones
            .iter()
            .position(|&candidate| candidate == milestone)
            .map_or_else(
                || {
                    milestones.len() as u32
                        + (milestone - self.first_repeating_activity_milestone()) / 8
                        + 1
                },
                |index| index as u32 + 1,
            );
        step.min(8) as u8
    }

    fn activity_title(self, milestone: u32) -> &'static str {
        const INDUSTRIAL_OVATIONS: [&str; 4] = [
            "SKYSCRAPER FEVER!",
            "CONCRETE EMPIRE!",
            "TAXES WELL SPENT!",
            "ARCHITECT GONE WILD!",
        ];
        const AMPHIBIOUS_OVATIONS: [&str; 4] = [
            "AMPHIBIOUS OVERLORD!",
            "COASTLINE CONQUEROR!",
            "WATERWAY TYRANT!",
            "THE SEA IS YOURS!",
        ];
        match (self, milestone) {
            (Self::NavalSink, 1) => "FLEET HUNTER!",
            (Self::NavalSink, 2) => "DOUBLE SINK!",
            (Self::NavalSink, 3) => "TRIPLE SINK!",
            (Self::NavalSink, 5) => "FLEET WRECKER!",
            (Self::NavalSink, _) => "ADMIRAL!",
            (Self::NuclearDetonation, 1) => "NUCLEAR STRIKE!",
            (Self::NuclearDetonation, 2) => "DOUBLE DETONATION!",
            (Self::NuclearDetonation, _) => "ARMAGEDDON!",
            (Self::BuildingUpgrade, 1) => "BUILDER!",
            (Self::BuildingUpgrade, 5) => "INDUSTRIAL RUSH!",
            (Self::BuildingUpgrade, 10) => "MASTER BUILDER!",
            (Self::BuildingUpgrade, 20) => "INDUSTRIAL TYCOON!",
            (Self::BuildingUpgrade, milestone) if milestone >= 58 => {
                INDUSTRIAL_OVATIONS[((milestone - 58) / 8) as usize % INDUSTRIAL_OVATIONS.len()]
            }
            (Self::BuildingUpgrade, _) => "MEGAPROJECT!",
            (Self::BuildingCapture, 1) => "CONQUEROR!",
            (Self::BuildingCapture, 2) => "DOUBLE CAPTURE!",
            (Self::BuildingCapture, 3) => "TRIPLE CAPTURE!",
            (Self::BuildingCapture, 5) => "DOMINATOR!",
            (Self::BuildingCapture, _) => "EMPIRE BREAKER!",
            (Self::TransportLanding, 1) => "BEACHHEAD!",
            (Self::TransportLanding, 2) => "TWO-FRONT INVASION!",
            (Self::TransportLanding, 3) => "INVASION FORCE!",
            (Self::TransportLanding, 5) => "AMPHIBIOUS DOMINANCE!",
            (Self::TransportLanding, milestone) if milestone >= 8 => {
                AMPHIBIOUS_OVATIONS[((milestone - 8) / 8) as usize % AMPHIBIOUS_OVATIONS.len()]
            }
            _ => "",
        }
    }

    fn activity_callout_kind(self) -> Option<CascadeCalloutKind> {
        match self {
            Self::NavalSink => Some(CascadeCalloutKind::NavalStreak),
            Self::NuclearDetonation => Some(CascadeCalloutKind::NuclearStreak),
            Self::BuildingUpgrade => Some(CascadeCalloutKind::UpgradeStreak),
            Self::BuildingCapture => Some(CascadeCalloutKind::StructureCaptureStreak),
            Self::TransportLanding => Some(CascadeCalloutKind::LandingStreak),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CascadeIcon {
    Status(sow_render::text::NameplateStatusSprite),
    Building(sow_core::game::BuildingKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AttackComboPosture {
    Offense,
    Defense,
    HeavyDefense,
}

impl AttackComboPosture {
    pub(crate) fn is_defense(self) -> bool {
        matches!(self, Self::Defense | Self::HeavyDefense)
    }

    pub(crate) fn icon(self) -> CascadeIcon {
        if self.is_defense() {
            CascadeIcon::Status(NameplateStatusSprite::Shield)
        } else {
            CascadeIcon::Status(NameplateStatusSprite::Troops)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AttackComboFeedback {
    pub target_owner: u16,
    pub orders: u32,
    pub troops: f64,
    pub posture: AttackComboPosture,
    pub last_at: Instant,
}

#[derive(Clone, Debug)]
pub struct CascadeCallout {
    pub world: [f32; 2],
    pub label: String,
    pub chain_step: u8,
    pub kind: CascadeCalloutKind,
    pub streak_category: Option<StreakCategory>,
    pub icon: Option<CascadeIcon>,
    pub ring_radius: f32,
    pub screen_offset_y: f32,
    pub start_time: Instant,
    pub sound_pending: bool,
    pub milestone: bool,
    pub advance_target_owner: Option<u16>,
    pub accumulated_amount: Option<f64>,
    pub order_target: Option<u16>,
    pub(crate) attack_combo: Option<AttackComboFeedback>,
    pub prepared_label: Option<(u32, PreparedText)>,
}

impl CascadeCallout {
    pub(crate) fn new(
        world: [f32; 2],
        label: String,
        kind: CascadeCalloutKind,
        icon: Option<CascadeIcon>,
        start_time: Instant,
    ) -> Self {
        Self {
            world,
            label,
            kind,
            streak_category: None,
            icon,
            start_time,
            chain_step: 1,
            ring_radius: 0.0,
            screen_offset_y: -22.0,
            sound_pending: kind.cascade_priority() != 0,
            milestone: false,
            advance_target_owner: None,
            accumulated_amount: None,
            order_target: None,
            attack_combo: None,
            prepared_label: None,
        }
    }
}

const MAX_WORLD_FEEDBACK: usize = 32;
pub(crate) const NAVAL_FX_PER_UPDATE: u8 = 8;
pub(crate) const TRADE_POPUP_DURATION: f32 = 2.2;
pub(crate) const WORLD_IMPACT_DURATION: f32 = 0.62;

#[derive(Clone, Copy)]
pub(crate) enum RoutineFeedback {
    Trade {
        tile: u32,
        gold: f64,
        from_cart: bool,
    },
    BuildingReady {
        tile: u32,
        kind: sow_core::game::BuildingKind,
    },
}

const ROUTINE_QUEUE_CAPACITY: usize = 8;
const ROUTINE_FEEDBACK_INTERVAL: Duration = Duration::from_millis(125);
const TRADE_FEEDBACK_INTERVAL: Duration = Duration::from_millis(350);
const ROUTINE_FEEDBACK_MAX_AGE: Duration = Duration::from_secs(1);
const GOLD_COALESCE_WINDOW: Duration = Duration::from_millis(450);
const MAX_TRADE_POPUPS: usize = 12;
const TRADE_COALESCE_RADIUS_SQ: f32 = 16.0 * 16.0;

/// Submit compact receipts on a sim tick and present one at a time on the update loop.
#[derive(Default)]
pub(crate) struct RoutineFeedbackQueue {
    pending: VecDeque<(Instant, RoutineFeedback)>,
    next_release: Option<Instant>,
}

impl RoutineFeedbackQueue {
    pub(crate) fn submit(&mut self, feedback: RoutineFeedback, now: Instant) {
        if let RoutineFeedback::Trade {
            tile,
            gold,
            from_cart,
        } = feedback
        {
            for (submitted, pending) in &mut self.pending {
                if let RoutineFeedback::Trade {
                    tile: stop,
                    gold: total,
                    from_cart: all_carts,
                } = pending
                    && *stop == tile
                    && now.saturating_duration_since(*submitted) < GOLD_COALESCE_WINDOW
                {
                    *total += gold;
                    *all_carts &= from_cart;
                    return;
                }
            }
        }
        if self.pending.len() == ROUTINE_QUEUE_CAPACITY {
            // Drop the oldest receipt under load. Gold and its popup were already shown.
            self.pending.pop_front();
        }
        self.pending.push_back((now, feedback));
    }

    pub(crate) fn pop_ready(&mut self, now: Instant) -> Option<RoutineFeedback> {
        if self.next_release.is_some_and(|next| now < next) {
            return None;
        }
        while let Some((submitted, feedback)) = self.pending.pop_front() {
            if now.saturating_duration_since(submitted) < ROUTINE_FEEDBACK_MAX_AGE {
                let interval = if matches!(feedback, RoutineFeedback::Trade { .. }) {
                    TRADE_FEEDBACK_INTERVAL
                } else {
                    ROUTINE_FEEDBACK_INTERVAL
                };
                self.next_release = Some(now + interval);
                return Some(feedback);
            }
        }
        None
    }

    pub(crate) fn clear(&mut self) {
        self.pending.clear();
        self.next_release = None;
    }
}

pub(crate) enum WorldFeedback {
    Death(DeathNameplateAnimation),
    Callout(CascadeCallout),
    Trade(TradeGoldPopup),
    TroopReturn(TroopReturnPopup),
    Impact(WorldImpact),
}

impl WorldFeedback {
    fn priority(&self) -> u8 {
        match self {
            Self::Callout(c) if c.kind == CascadeCalloutKind::AttackCombo => 4,
            Self::Callout(c) if c.kind.is_streak() => 8,
            Self::Death(d) if d.reward.is_some() => 7,
            Self::Death(d) if d.involves_local_player => 6,
            Self::TroopReturn(_) => 6,
            Self::Callout(c) if c.kind == CascadeCalloutKind::AttackStalled => 5,
            Self::Death(_) => 4,
            Self::Callout(c) => match c.kind {
                CascadeCalloutKind::Capture | CascadeCalloutKind::Surge => 4,
                _ => 2,
            },
            Self::Impact(i) if i.cue_color.is_some() => 3,
            Self::Trade(_) => 8,
            Self::Impact(_) => 0,
        }
    }

    pub(crate) fn expired(&self, now: Instant) -> bool {
        let (start, duration) = match self {
            Self::Death(d) => (d.start_time, d.duration()),
            Self::Callout(c) => (
                c.attack_combo.map_or(c.start_time, |combo| combo.last_at),
                c.kind.duration(),
            ),
            Self::Trade(t) => (t.start_time, TRADE_POPUP_DURATION),
            Self::TroopReturn(r) => (r.start_time, TRADE_POPUP_DURATION),
            Self::Impact(i) => (i.start_time, WORLD_IMPACT_DURATION),
        };
        now.saturating_duration_since(start).as_secs_f32() >= duration
    }
}

#[derive(Clone, Debug, Default)]
struct KillStreakState {
    count: u16,
    multi_kill_count: u8,
    last_kill_at: Option<web_time::Instant>,
    rampage_announced: bool,
}

#[derive(Clone, Debug, Default)]
struct TimedActivityStreak {
    count: u32,
    last_at: Option<web_time::Instant>,
}

#[derive(Clone, Debug)]
pub struct CombatStreakTracker {
    kills: KillStreakState,
    activities: HashMap<(StreakCategory, u16), TimedActivityStreak>,
    advance_by_owner: HashMap<u16, TileAdvanceStreak>,
    attack_by_owner: HashMap<u16, AttackOrderStreak>,
}

#[derive(Clone, Debug)]
struct AttackOrderStreak {
    initial_reserve: f64,
    troops: f64,
    orders: u32,
    peak_incoming: f64,
    posture: AttackComboPosture,
    last_at: Instant,
    last_sim_ms: f64,
}

#[derive(Clone, Debug)]
struct TileAdvanceStreak {
    tiles: u32,
    next_milestone: u32,
    last_at: Option<web_time::Instant>,
}

const MULTI_KILL_WINDOW_SECS: f32 = 6.5;
const ACTIVITY_STREAK_WINDOW_SECS: f32 = 15.0;
const ADVANCE_STREAK_WINDOW_SECS: f32 = 4.5;
const INITIAL_ADVANCE_MILESTONE: u32 = 50;
pub(crate) const ATTACK_COMBO_WINDOW: Duration = Duration::from_millis(850);

impl Default for CombatStreakTracker {
    fn default() -> Self {
        Self {
            kills: KillStreakState::default(),
            activities: HashMap::new(),
            advance_by_owner: HashMap::new(),
            attack_by_owner: HashMap::new(),
        }
    }
}

impl Default for TileAdvanceStreak {
    fn default() -> Self {
        Self {
            tiles: 0,
            next_milestone: INITIAL_ADVANCE_MILESTONE,
            last_at: None,
        }
    }
}

pub(crate) fn structure_capture_priority(kind: sow_core::game::BuildingKind) -> u8 {
    use sow_core::game::BuildingKind;
    match kind {
        BuildingKind::City => 6,
        BuildingKind::Port => 5,
        BuildingKind::TradingPost | BuildingKind::Factory => 4,
        BuildingKind::SAM | BuildingKind::MissileSilo => 3,
        BuildingKind::Tower => 2,
        BuildingKind::MilitaryCamp | BuildingKind::Farm => 1,
    }
}

const ATTACK_COMBO_MILESTONES: [u32; 2] = [6, 12];

/// Tap-streak milestones: only celebrate sustained commits (6 and 12 orders).
fn attack_combo_tier(orders: u32) -> Option<usize> {
    ATTACK_COMBO_MILESTONES.iter().position(|&m| m == orders)
}

fn attack_combo_tier_index(orders: u32) -> usize {
    ATTACK_COMBO_MILESTONES
        .iter()
        .rposition(|&m| orders >= m)
        .unwrap_or(0)
}

/// Title for the highest milestone reached; the copy adapts to offense vs defense pressure.
pub(crate) fn attack_combo_title(orders: u32, posture: AttackComboPosture) -> &'static str {
    let tier = attack_combo_tier_index(orders);
    match posture {
        AttackComboPosture::Offense => ["BARRAGE!", "STAMPEDE!"][tier],
        AttackComboPosture::Defense => ["HOLD THE LINE!", "NOT ONE STEP BACK!"][tier],
        AttackComboPosture::HeavyDefense => ["BRACE FOR IMPACT!", "LAST STAND!"][tier],
    }
}

fn multi_conquest_callout(count: u8) -> Option<(&'static str, u8)> {
    match count {
        0 | 1 => None,
        2 => Some(("DOUBLE KILL!", 2)),
        3 => Some(("TRIPLE KILL!", 4)),
        4 => Some(("QUADRA KILL!", 6)),
        5 => Some(("PENTA KILL!", 8)),
        _ => Some(("RAMPAGE!", 8)),
    }
}

fn conquest_streak_callout(
    streak: u16,
    _gender: Option<sow_data::geo_entities::Gender>,
) -> Option<(&'static str, u8)> {
    match streak {
        0 => None,
        1 => Some(("KILL!", 1)),
        2 => Some(("KILLING SPREE!", 2)),
        3 => Some(("RAMPAGE!", 3)),
        4 => Some(("UNSTOPPABLE!", 4)),
        5 => Some(("MONSTER KILL!", 5)),
        6 => Some(("GODLIKE!", 6)),
        7 => Some(("LEGENDARY!", 7)),
        _ => Some(("BEYOND GODLIKE!", 8)),
    }
}

fn next_advance_milestone(current: u32) -> u32 {
    match current {
        0..50 => 50,
        50..100 => 100,
        100..250 => 250,
        250..500 => 500,
        500..1000 => 1000,
        // Keep large-map celebrations at a fixed, linear interval.
        m => m.saturating_add(1000),
    }
}

impl CombatStreakTracker {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn reset_kills(&mut self) {
        self.kills = KillStreakState::default();
    }

    pub fn kill_streak(&self, _player_type: sow_core::player::PlayerType) -> u16 {
        self.kills.count
    }

    pub fn multi_kill_count(&self, _player_type: sow_core::player::PlayerType) -> u8 {
        self.kills.multi_kill_count
    }

    pub fn record_kill(
        &mut self,
        victim_type: sow_core::player::PlayerType,
        gender: Option<sow_data::geo_entities::Gender>,
        now: web_time::Instant,
    ) -> Option<(&'static str, u8, CascadeCalloutKind, StreakCategory)> {
        let category = StreakCategory::for_victim_type(victim_type);
        let streak = &mut self.kills;
        streak.count = streak.count.saturating_add(1);
        let within_multi = streak
            .last_kill_at
            .is_some_and(|last| now.duration_since(last).as_secs_f32() <= MULTI_KILL_WINDOW_SECS);
        streak.multi_kill_count = if within_multi {
            streak.multi_kill_count.saturating_add(1)
        } else {
            1
        };
        streak.last_kill_at = Some(now);

        if let Some((label, min_step)) = multi_conquest_callout(streak.multi_kill_count)
            && (label != "RAMPAGE!" || !streak.rampage_announced)
        {
            streak.rampage_announced |= label == "RAMPAGE!";
            return Some((label, min_step, CascadeCalloutKind::MultiKill, category));
        }
        let (label, min_step) = conquest_streak_callout(streak.count, gender)?;
        streak.rampage_announced |= label == "RAMPAGE!";
        Some((label, min_step, CascadeCalloutKind::KillStreak, category))
    }

    /// Each (category, owner) keeps its own count and 30 s window. Streaks not tied to a
    /// player (naval, nuclear, upgrades, landings) pass owner 0.
    pub fn record_activity(
        &mut self,
        category: StreakCategory,
        owner: u16,
        amount: u32,
        now: web_time::Instant,
    ) -> Option<(&'static str, u8)> {
        let milestones = category.initial_activity_milestones();
        if amount == 0 || milestones.is_empty() {
            return None;
        }
        let streak = self.activities.entry((category, owner)).or_default();
        if streak.last_at.is_some_and(|last| {
            now.saturating_duration_since(last).as_secs_f32() >= ACTIVITY_STREAK_WINDOW_SECS
        }) {
            *streak = TimedActivityStreak::default();
        }
        let previous = streak.count;
        streak.count = streak.count.saturating_add(amount);
        streak.last_at = Some(now);

        let crossed = milestones
            .iter()
            .enumerate()
            .filter(|(_, milestone)| previous < **milestone && **milestone <= streak.count)
            .map(|(_, milestone)| *milestone)
            .last()
            .map(|milestone| (milestone, category.activity_step(milestone)));
        let repeat_start = category.first_repeating_activity_milestone();
        let repeated = (streak.count >= repeat_start)
            .then(|| repeat_start + ((streak.count - repeat_start) / 8) * 8)
            .filter(|&milestone| previous < milestone)
            .map(|milestone| (milestone, category.activity_step(milestone)));
        let (milestone, step) = match (crossed, repeated) {
            (Some(first), Some(second)) => {
                if first.0 >= second.0 {
                    first
                } else {
                    second
                }
            }
            (Some(crossed), None) | (None, Some(crossed)) => crossed,
            (None, None) => return None,
        };
        Some((category.activity_title(milestone), step))
    }

    pub fn record_advance(
        &mut self,
        target_owner: u16,
        tiles_gained: u32,
        now: web_time::Instant,
    ) -> Option<u32> {
        if tiles_gained == 0 {
            return None;
        }
        let streak = self.advance_by_owner.entry(target_owner).or_default();
        let expired = streak
            .last_at
            .is_none_or(|last| now.duration_since(last).as_secs_f32() > ADVANCE_STREAK_WINDOW_SECS);
        if expired {
            *streak = TileAdvanceStreak::default();
        }
        streak.tiles = streak.tiles.saturating_add(tiles_gained);
        streak.last_at = Some(now);

        if streak.next_milestone == 0 {
            streak.next_milestone = INITIAL_ADVANCE_MILESTONE;
        }
        let mut crossed: Option<u32> = None;
        while streak.tiles >= streak.next_milestone {
            crossed = Some(streak.next_milestone);
            streak.next_milestone = next_advance_milestone(streak.next_milestone);
        }
        crossed
    }

    pub fn reset_advance_for(&mut self, target_owner: u16) {
        self.advance_by_owner.remove(&target_owner);
    }

    fn record_attack_order(
        &mut self,
        attack: &sow_core::intent::AttackCommitment,
        now: Instant,
        sim_ms: f64,
    ) -> (&AttackOrderStreak, bool) {
        let fresh = || AttackOrderStreak {
            initial_reserve: attack.reserve_before,
            troops: 0.0,
            orders: 0,
            peak_incoming: 0.0,
            posture: AttackComboPosture::Offense,
            last_at: now,
            last_sim_ms: sim_ms,
        };
        let streak = self
            .attack_by_owner
            .entry(attack.target_owner)
            .or_insert_with(fresh);
        let reset = now.saturating_duration_since(streak.last_at) > ATTACK_COMBO_WINDOW
            || sim_ms - streak.last_sim_ms > ATTACK_COMBO_WINDOW.as_millis() as f64;
        if reset {
            *streak = fresh();
        }
        let prev_posture = streak.posture;
        streak.troops += attack.troops;
        streak.orders = streak.orders.saturating_add(1);
        streak.last_at = now;
        streak.last_sim_ms = sim_ms;
        let defending = attack.incoming_before > attack.outgoing_before
            && attack.incoming_before >= attack.troops * 0.25;
        if defending {
            streak.peak_incoming = streak.peak_incoming.max(attack.incoming_before);
            let heavy = streak.peak_incoming >= streak.initial_reserve * 0.50
                || attack.incoming_before >= attack.troops * 1.5;
            streak.posture = if heavy {
                AttackComboPosture::HeavyDefense
            } else {
                AttackComboPosture::Defense
            };
        } else {
            streak.posture = AttackComboPosture::Offense;
        }
        let posture_changed = !reset && streak.orders > 1 && streak.posture != prev_posture;
        (streak, posture_changed)
    }
}

pub struct UiState {
    pub app: crate::ClientApp,
    /// True during an offline scripted tutorial or campaign match.
    pub tutorial_active: bool,
    /// Monotonic local campaign generation; delayed JS commands from prior episodes are ignored.
    pub campaign_session_id: u32,
    /// Bumped whenever the tutorial lends gold to cover a build, upgrade, or nuke shortfall.
    pub campaign_gold_loan_seq: u32,
    pub campaign_gold_loan_amount: f64,
    pub tutorial_camera_only: bool,
    pub tutorial_paused_action: Option<TutorialPausedAction>,
    /// Which scripted campaign the running tutorial match belongs to.
    pub tutorial_campaign: crate::campaign::CampaignId,
    /// Player whose avatar the current tutorial step points at; None points to the local player.
    pub tutorial_marker_player_id: Option<u16>,
    pub tutorial_marker_action: Option<TutorialMarkerAction>,
    /// Building the tutorial hand asks to tap, lit on the map, and since when.
    pub tutorial_building_glow: Option<(u64, web_time::Instant)>,
    /// Entity requesting terms in the open tutorial dialog; its border glows until resolved.
    pub dialog_border_highlight: Option<DialogBorderHighlight>,
    /// Territory the player is pointing at, lit on the map, and since when.
    pub territory_focus: Option<DialogBorderHighlight>,
    pub show_leaderboard: bool,
    pub leaderboard_top_three: [Option<u16>; 3],
    pub leaderboard_refresh_at: Option<web_time::Instant>,
    pub leaderboard_publish_pending: bool,
    pub leaderboard_view: LeaderboardView,
    pub show_dev_sidebar: bool,
    pub dev_vfx_preview: DevVfxPreview,
    pub is_spectating: bool,
    /// Cached once per turn from the snapshot: true when my player is dead or otherwise observing.
    pub observing: bool,
    pub indicators: crate::render::world::indicators::TargetIndicators,
    pub current_projectiles: std::collections::HashMap<u64, TrackedProjectile>,
    pub last_projectiles: std::collections::HashMap<u64, TrackedProjectile>,
    pub last_projectile_snapshot_tick: Option<u64>,
    /// Cached endgame copy for panel fade-out (is_victory, title, subtitle).
    pub endgame_cache: Option<(bool, String, String)>,
    /// Delayed endgame reveal sequence (waits 1.25s for death animation before panel + result SFX).
    pub endgame_sequence: Option<EndgameSequence>,
    /// One-time match-stat snapshot shown while confirming a manual exit.
    pub manual_endgame_stats: Option<[u64; 5]>,

    pub mover_scene: crate::render::world::movers::MoverScene,
    pub blast_scene: crate::render::world::blasts::BlastScene,
    pub click_markers: Vec<ClickMarker>,
    pub transport_target_markers: std::collections::HashMap<u64, TransportTargetMarker>,
    pub transport_target_seen: std::collections::HashSet<u64>,
    pub transport_target_snapshot_tick: Option<u64>,
    pub(crate) world_feedback: Vec<WorldFeedback>,
    pub(crate) routine_feedback: RoutineFeedbackQueue,
    pub(crate) naval_fx_left: u8,
    pub attack_badge_labels: std::collections::HashMap<u64, AttackBadgeLabel>,
    pub attack_badge_style_key: Option<[u32; 2]>,
    pub attack_badge_cache_tick: Option<u64>,
    pub attack_badge_active_ids: std::collections::HashSet<u64>,
    pub(crate) attack_badge_motion:
        std::collections::HashMap<u64, crate::render::motion::AttackBadgeMotion>,
    pub(crate) nameplates: crate::render::world::nameplates::NameplateSystem,
    pub(crate) building_render_cache: crate::render::world::BuildingRenderCache,
    pub(crate) upgrade_feedback: crate::render::world::UpgradeFeedback,
    pub(crate) railway_render_state: crate::render::world::RailwayRenderState,
    pub(crate) building_placement_cache: crate::input::placement::BuildingPlacementCache,
    pub building_levels_seen: std::collections::HashMap<u32, u8>,
    pub building_upgrade_flashes: std::collections::HashMap<u32, web_time::Instant>,
    pub building_action_pulses: std::collections::HashMap<u32, web_time::Instant>,
    pub hovered_building: Option<(u32, web_time::Instant)>,
    pub prev_hovered_building: Option<(u32, web_time::Instant)>,
    pub building_celebrations:
        std::collections::HashMap<u32, (sow_core::game::BuildingKind, u8, web_time::Instant)>,
    /// Tiles this player built or upgraded by hand; while era cards automate building,
    /// only these get completion sound and celebration (automation stays quiet).
    pub manual_build_tiles: std::collections::HashSet<u32>,
    pub last_resource_notice_tick: Option<u64>,
    pub border_flashes: Vec<BorderFlashInstance>,
    pub alliance_celebrations: std::collections::VecDeque<AllianceCelebration>,
    /// Active betrayal borders that involve the local player.
    pub local_betrayal_owners: std::collections::BTreeSet<u16>,
    pub border_flash_intensities: std::collections::HashMap<u16, f32>,
    pub last_player_attack_flash_time: std::collections::HashMap<u16, web_time::Instant>,
    /// Screen vignette alert state.
    pub viewport_alert: Option<ViewportAlertState>,
    /// Active cascade combo streak and floating world callouts across all modes.
    pub cascade_streak: u8,
    pub cascade_last_at: Option<web_time::Instant>,
    pub combat_streaks: CombatStreakTracker,
}

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TutorialMarkerAction {
    Expand,
    Attack,
}

#[derive(Clone, Debug)]
pub struct BorderFlashInstance {
    pub player_id: u16,
    pub start_time: web_time::Instant,
    pub attacker_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewportAlertKind {
    UnderAttack,
    AllianceRequest,
    Betrayal,
    ConquerPlayer,
    Victory,
    Defeat,
}

pub struct ViewportAlertState {
    pub kind: ViewportAlertKind,
    pub start_time: web_time::Instant,
}

/// Shared flash duration for all one-shot visual feedback (border flash + vignette).
pub const FLASH_DURATION: f32 = 1.0;

pub fn easeout_flash_with_duration(elapsed: f32, duration: f32) -> Option<f32> {
    if duration <= 0.0 || elapsed >= duration {
        None
    } else {
        let t = 1.0 - elapsed / duration;
        Some(t * t)
    }
}

/// Delay before revealing the Victory/Defeat panel so the death animation and elimination SFX play cleanly.
pub const ENDGAME_REVEAL_DELAY_SECS: f32 = 1.25;

#[derive(Clone, Copy, Debug)]
pub struct EndgameSequence {
    pub started_at: web_time::Instant,
    pub won: bool,
    pub placement: u16,
    pub ffa_placement_mode: bool,
    pub revealed: bool,
}

impl UiState {
    pub(crate) fn endgame_revealed(&self) -> bool {
        self.endgame_sequence
            .as_ref()
            .is_some_and(|seq| seq.revealed)
    }

    pub(crate) fn trigger_alliance_celebration(&mut self, ally_id: u16, now: web_time::Instant) {
        queue_alliance_celebration(&mut self.alliance_celebrations, ally_id, now);
    }

    pub(crate) fn reset_combat_feedback(&mut self) {
        self.cascade_streak = 0;
        self.cascade_last_at = None;
        self.world_feedback.clear();
        self.routine_feedback.clear();
        self.alliance_celebrations.clear();
        self.combat_streaks.reset();
        self.border_flashes.clear();
        self.blast_scene.clear();
    }

    pub(crate) fn push_world_feedback(&mut self, notice: WorldFeedback, now: Instant) -> bool {
        let priority = notice.priority();
        let queue = &mut self.world_feedback;
        if let WorldFeedback::Impact(impact) = &notice
            && queue.iter().any(|queued| matches!(queued, WorldFeedback::Impact(previous)
                if previous.tile_x == impact.tile_x && previous.tile_y == impact.tile_y
                    && previous.cue_color == impact.cue_color
                    && now.saturating_duration_since(previous.start_time) < Duration::from_millis(120)))
        {
            return false;
        }
        if queue.len() == MAX_WORLD_FEEDBACK {
            queue.retain(|queued| !queued.expired(now));
            if queue.len() == MAX_WORLD_FEEDBACK {
                if queue.last().is_some_and(|last| last.priority() > priority) {
                    return false;
                }
                queue.pop();
            }
        }
        let index = queue.partition_point(|queued| queued.priority() > priority);
        queue.insert(index, notice);
        true
    }

    pub(crate) fn show_troop_order(
        &mut self,
        target_owner: u16,
        world: [f32; 2],
        origin_world: Option<[f32; 2]>,
        confirmed_strength: Option<f32>,
        now: Instant,
    ) {
        if let Some(marker) = self.click_markers.iter_mut().find(|marker| {
            matches!(marker.kind, ClickMarkerKind::TroopOrder { target_owner: owner, .. } if owner == target_owner)
        }) {
            // Keep the latest tap's location while older orders from the same front resolve.
            if confirmed_strength.is_none() {
                marker.world_x = world[0];
                marker.world_y = world[1];
            }
            if origin_world.is_some() {
                marker.origin_world = origin_world;
            }
            const RESTART_GAP: Duration = Duration::from_millis(80);
            let restart = now.saturating_duration_since(marker.start_time) >= RESTART_GAP;
            if restart {
                marker.start_time = now;
            }
            if let ClickMarkerKind::TroopOrder { strength, .. } = &mut marker.kind {
                let next = confirmed_strength.unwrap_or(0.0);
                *strength = if restart { next } else { (*strength).max(next) };
            }
            return;
        }
        if self.click_markers.len() >= 24 {
            self.click_markers.remove(0);
        }
        self.click_markers.push(ClickMarker {
            world_x: world[0],
            world_y: world[1],
            origin_world,
            start_time: now,
            kind: ClickMarkerKind::TroopOrder {
                target_owner,
                strength: confirmed_strength.unwrap_or(0.0),
            },
        });
    }

    pub(crate) fn confirm_troop_order(
        &mut self,
        attack: sow_core::intent::AttackCommitment,
        world: [f32; 2],
        now: Instant,
        sim_ms: f64,
    ) {
        self.push_order_confirmation(world, attack.troops, Some(attack.target_owner), now);
        if attack.target_owner == 0 {
            if attack.origin_world.is_some() {
                let strength =
                    (attack.troops / attack.reserve_before.max(1.0)).clamp(0.0, 1.0) as f32;
                self.show_troop_order(0, world, attack.origin_world, Some(strength), now);
            }
            return;
        }
        if !attack.reserve_before.is_finite() || attack.reserve_before <= 0.0 {
            return;
        }
        let (streak, posture_changed) = self
            .combat_streaks
            .record_attack_order(&attack, now, sim_ms);
        let orders = streak.orders;
        let posture = streak.posture;
        let contribution = (attack.troops / streak.initial_reserve).clamp(0.0, 1.0) as f32;
        let total = streak.troops;
        let intensity = (total / streak.initial_reserve).clamp(0.0, 1.0) as f32;
        self.show_troop_order(
            attack.target_owner,
            world,
            attack.origin_world,
            Some(contribution),
            now,
        );
        let combo = AttackComboFeedback {
            target_owner: attack.target_owner,
            orders,
            troops: total,
            posture,
            last_at: now,
        };
        let milestone_tier = attack_combo_tier(orders);
        if milestone_tier.is_none() && !(posture_changed && orders >= 3) {
            if let Some(index) = self.world_feedback.iter().position(|notice| {
                matches!(notice, WorldFeedback::Callout(c) if c.attack_combo.is_some_and(|active| active.target_owner == combo.target_owner))
            }) {
                if orders < 3 {
                    self.world_feedback.remove(index);
                } else if let WorldFeedback::Callout(callout) = &mut self.world_feedback[index] {
                    callout.attack_combo = Some(combo);
                    callout.icon = Some(posture.icon());
                    callout.prepared_label = None;
                }
            }
            return;
        }
        let tier = milestone_tier.unwrap_or_else(|| attack_combo_tier_index(orders));

        self.world_feedback.retain(|notice| {
            !matches!(notice, WorldFeedback::Callout(c) if c.attack_combo.is_some_and(|active| active.target_owner == combo.target_owner))
        });
        let mut callout = CascadeCallout::new(
            world,
            String::new(),
            CascadeCalloutKind::AttackCombo,
            Some(posture.icon()),
            now,
        );
        callout.chain_step = [1, 2, 4, 6, 7, 8][tier];
        callout.ring_radius = 20.0 + 22.0 * intensity;
        callout.screen_offset_y = -68.0;
        callout.sound_pending = true;
        callout.attack_combo = Some(combo);
        self.push_world_feedback(WorldFeedback::Callout(callout), now);
    }

    pub(crate) fn push_order_confirmation(
        &mut self,
        world: [f32; 2],
        troops: f64,
        target_owner: Option<u16>,
        now: Instant,
    ) {
        if !troops.is_finite() || troops <= 0.0 {
            return;
        }
        if let Some(prev) = self.world_feedback.iter_mut().find_map(|notice| {
            let WorldFeedback::Callout(callout) = notice else {
                return None;
            };
            if callout.kind != CascadeCalloutKind::AttackOrder
                || callout.order_target != target_owner
            {
                return None;
            }
            if now.saturating_duration_since(callout.start_time) > ATTACK_COMBO_WINDOW {
                return None;
            }
            if target_owner.is_some_and(|owner| owner != 0) {
                return Some(callout);
            }
            let dx = callout.world[0] - world[0];
            let dy = callout.world[1] - world[1];
            (dx * dx + dy * dy <= 14.0 * 14.0).then_some(callout)
        }) {
            *prev.accumulated_amount.get_or_insert(0.0) += troops;
            prev.world = world;
            prev.prepared_label = None;
            prev.chain_step = prev.chain_step.saturating_add(1);
            prev.start_time = now;
            return;
        }
        let mut callout = CascadeCallout::new(
            world,
            String::new(),
            CascadeCalloutKind::AttackOrder,
            Some(CascadeIcon::Status(
                sow_render::text::NameplateStatusSprite::Troops,
            )),
            now,
        );
        callout.accumulated_amount = Some(troops);
        callout.order_target = target_owner;
        callout.screen_offset_y = -30.0;
        self.push_world_feedback(WorldFeedback::Callout(callout), now);
    }

    pub(crate) fn push_trade_payout(&mut self, world: [f32; 2], gold: f64, now: Instant) {
        // Nearby arrivals share a total and the first arrival's lifetime; past the live
        // cap, overflow sums into the nearest popup instead of churning new ones.
        let mut trade_count = 0;
        let mut fresh_nearby = None;
        let mut nearest = None;
        let mut nearest_dist = f32::INFINITY;
        for (index, notice) in self.world_feedback.iter().enumerate() {
            let WorldFeedback::Trade(popup) = notice else {
                continue;
            };
            trade_count += 1;
            let dx = popup.world[0] - world[0];
            let dy = popup.world[1] - world[1];
            let dist = dx * dx + dy * dy;
            if dist < nearest_dist {
                nearest_dist = dist;
                nearest = Some(index);
            }
            if fresh_nearby.is_none()
                && dist <= TRADE_COALESCE_RADIUS_SQ
                && now.saturating_duration_since(popup.start_time) < GOLD_COALESCE_WINDOW
            {
                fresh_nearby = Some(index);
            }
        }
        let target = fresh_nearby.or(if trade_count >= MAX_TRADE_POPUPS {
            nearest
        } else {
            None
        });
        if let Some(index) = target
            && let WorldFeedback::Trade(popup) = &mut self.world_feedback[index]
        {
            popup.amount += gold;
            popup.prepared_amount = None;
        } else {
            self.push_world_feedback(
                WorldFeedback::Trade(TradeGoldPopup {
                    amount: gold,
                    world,
                    start_time: now,
                    prepared_amount: None,
                }),
                now,
            );
        }
    }

    pub(crate) fn push_troop_return(
        &mut self,
        amount: f64,
        penalized: bool,
        avatar: sow_core::player::AvatarIdentity,
        world: [f32; 2],
        now: Instant,
    ) {
        if !amount.is_finite() || amount < 1.0 {
            return;
        }
        // Coalesce nearby returns sharing the same penalty color so rapid neutral taps sum cleanly.
        let mut return_count = 0;
        let mut fresh_nearby = None;
        let mut nearest = None;
        let mut nearest_dist = f32::INFINITY;
        for (index, notice) in self.world_feedback.iter().enumerate() {
            let WorldFeedback::TroopReturn(popup) = notice else {
                continue;
            };
            if popup.penalized != penalized {
                continue;
            }
            return_count += 1;
            let dx = popup.world[0] - world[0];
            let dy = popup.world[1] - world[1];
            let dist = dx * dx + dy * dy;
            if dist < nearest_dist {
                nearest_dist = dist;
                nearest = Some(index);
            }
            if fresh_nearby.is_none()
                && dist <= TRADE_COALESCE_RADIUS_SQ
                && now.saturating_duration_since(popup.start_time) < GOLD_COALESCE_WINDOW
            {
                fresh_nearby = Some(index);
            }
        }
        let target = fresh_nearby.or(if return_count >= MAX_TRADE_POPUPS {
            nearest
        } else {
            None
        });
        if let Some(index) = target
            && let WorldFeedback::TroopReturn(popup) = &mut self.world_feedback[index]
        {
            popup.amount += amount;
            popup.prepared_amount = None;
        } else {
            self.push_world_feedback(
                WorldFeedback::TroopReturn(TroopReturnPopup {
                    amount,
                    penalized,
                    avatar,
                    world,
                    start_time: now,
                    prepared_amount: None,
                }),
                now,
            );
        }
    }

    pub(crate) fn push_death_feedback(
        &mut self,
        mut death: DeathNameplateAnimation,
        now: Instant,
    ) -> bool {
        if let Some(credit) = death.reward.as_ref()
            && let Some((reward, cached)) = self.world_feedback.iter_mut().find_map(|notice| {
                let WorldFeedback::Death(previous) = notice else {
                    return None;
                };
                let dx = previous.world[0] - death.world[0];
                let dy = previous.world[1] - death.world[1];
                if now.saturating_duration_since(previous.start_time) >= GOLD_COALESCE_WINDOW
                    || dx * dx + dy * dy > 16.0 * 16.0
                {
                    return None;
                }
                Some((previous.reward.as_mut()?, &mut previous.prepared_reward))
            })
        {
            reward.amount += credit.amount;
            reward.is_assist &= credit.is_assist;
            *cached = None;
            death.reward = None;
        }
        let new_receipt = death.reward.is_some();
        self.push_world_feedback(WorldFeedback::Death(death), now) && new_receipt
    }

    /// Delay this tick's radiation death plates (nuke eliminations) until `hold`.
    pub(crate) fn hold_nuke_deaths(&mut self, now: Instant, hold: Instant) {
        for notice in &mut self.world_feedback {
            if let WorldFeedback::Death(death) = notice
                && death.icon == NameplateStatusSprite::Radiation
                && death.start_time >= now
                && death.start_time < hold
            {
                death.start_time = hold;
            }
        }
    }

    pub(crate) fn push_attack_stalled(&mut self, world: [f32; 2], now: Instant) -> bool {
        if self.world_feedback.iter().any(|notice| {
            matches!(notice,
            WorldFeedback::Callout(c) if c.kind == CascadeCalloutKind::AttackStalled
                && now.saturating_duration_since(c.start_time) < Duration::from_millis(600))
        }) {
            return false;
        }
        let mut callout = CascadeCallout::new(
            world,
            String::new(),
            CascadeCalloutKind::AttackStalled,
            Some(CascadeIcon::Status(NameplateStatusSprite::Shield)),
            now,
        );
        callout.ring_radius = 24.0;
        callout.screen_offset_y = -12.0;
        self.push_world_feedback(WorldFeedback::Callout(callout), now)
    }

    pub(crate) fn reset_kill_streaks(&mut self) {
        self.combat_streaks.reset_kills();
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push_cascade_callout(
        &mut self,
        world: [f32; 2],
        label: impl FnOnce() -> String,
        chain_override: Option<u8>,
        kind: CascadeCalloutKind,
        icon: Option<CascadeIcon>,
        ring_radius: f32,
        now: web_time::Instant,
    ) {
        let mut callout = CascadeCallout::new(world, String::new(), kind, icon, now);
        callout.chain_step = self.advance_cascade(chain_override, now);
        callout.ring_radius = ring_radius;
        self.stage_cascade_callout(callout, now, label);
    }

    fn stage_cascade_callout(
        &mut self,
        mut next: CascadeCallout,
        now: Instant,
        label: impl FnOnce() -> String,
    ) -> bool {
        let priority = next.kind.cascade_priority();
        let next_is_side = matches!(
            next.kind,
            CascadeCalloutKind::Capture | CascadeCalloutKind::Advance
        );
        let mut waiting = None;
        let mut free_at = now;
        for (index, notice) in self.world_feedback.iter().enumerate() {
            let WorldFeedback::Callout(current) = notice else {
                continue;
            };
            let current_priority = current.kind.cascade_priority();
            if current_priority == 0 || notice.expired(now) {
                continue;
            }
            let current_is_side = matches!(
                current.kind,
                CascadeCalloutKind::Capture | CascadeCalloutKind::Advance
            );
            // Side popups (captures, tile counter) coexist with the streak cascade and with
            // each other; they only coalesce with their own kind so a burst never hides them.
            if next_is_side {
                let same_advance_owner = next.kind != CascadeCalloutKind::Advance
                    || current.advance_target_owner == next.advance_target_owner;
                if current.kind == next.kind && same_advance_owner {
                    waiting = Some(index);
                    // In-place refreshes of the tile counter stay silent; only the first
                    // advance of a burst and milestones earn a cue.
                    if next.kind == CascadeCalloutKind::Advance && !next.milestone {
                        next.sound_pending = false;
                    }
                }
                continue;
            }
            if current_is_side {
                continue;
            }
            if next.kind.is_streak() && current.kind.is_streak() {
                if next.streak_category == current.streak_category {
                    // Keep one callout per category and replace its text with the newest tier.
                    waiting = Some(index);
                    next.chain_step = next.chain_step.max(current.chain_step);
                    if current.start_time > now {
                        // Not shown yet (a held nuke ovation): the newest event sets when and where.
                        next.start_time = next.start_time.max(current.start_time);
                    } else {
                        next.start_time = current.start_time;
                        next.world = current.world;
                        next.screen_offset_y = current.screen_offset_y;
                    }
                } else {
                    // Independent streak categories wait their turn instead of hiding one another.
                    free_at = free_at
                        .max(current.start_time + Duration::from_secs_f32(current.kind.duration()));
                }
                continue;
            }
            if !current.sound_pending {
                free_at = free_at
                    .max(current.start_time + Duration::from_secs_f32(current.kind.duration()));
                continue;
            }
            if current_priority > priority {
                return false;
            }
            if current_priority == priority {
                if next.kind.is_streak() {
                    // Upgrade in place: keep the higher tier and restart the reveal so a
                    // sustained kill burst always shows the current best title instead of
                    // being dropped.
                    next.chain_step = next.chain_step.max(current.chain_step);
                    next.start_time = now;
                    next.world = current.world;
                    next.screen_offset_y = current.screen_offset_y;
                } else {
                    // Upgrades share the first reveal time so a sustained burst cannot defer it forever.
                    next.start_time = current.start_time;
                }
            }
            waiting = Some(index);
        }
        if let Some(index) = waiting {
            self.world_feedback.remove(index);
        }
        if !next.kind.is_streak() || waiting.is_none() {
            next.start_time = next.start_time.max(free_at);
        }
        next.label = label();
        self.push_world_feedback(WorldFeedback::Callout(next), now)
    }

    fn advance_cascade(&mut self, chain_override: Option<u8>, now: Instant) -> u8 {
        let within_window = self
            .cascade_last_at
            .is_some_and(|last| now.duration_since(last).as_secs_f32() <= 4.5);
        let step = if within_window {
            self.cascade_streak.saturating_add(1)
        } else {
            1
        };
        let step = chain_override.map_or(step, |c| step.max(c)).clamp(1, 8);
        self.cascade_streak = step;
        self.cascade_last_at = Some(now);
        step
    }

    pub(crate) fn record_kill_callout(
        &mut self,
        wx: f32,
        wy: f32,
        victim_type: sow_core::player::PlayerType,
        gender: Option<sow_data::geo_entities::Gender>,
        has_gold_reward: bool,
        pre_secs: f32,
        now: web_time::Instant,
    ) -> Option<(&'static str, bool, u16, u8)> {
        let (label, min_step, kind, _) =
            self.combat_streaks.record_kill(victim_type, gender, now)?;
        let streak = self.combat_streaks.kill_streak(victim_type);
        let multi_kill = self.combat_streaks.multi_kill_count(victim_type);
        let delay = Duration::from_secs_f32(
            pre_secs + crate::death_nameplate::streak_callout_delay(has_gold_reward),
        );
        let icon = if min_step >= 6 {
            NameplateStatusSprite::Rank1
        } else {
            NameplateStatusSprite::Troops
        };
        let mut callout = CascadeCallout::new(
            [wx, wy],
            String::new(),
            kind,
            Some(CascadeIcon::Status(icon)),
            now + delay,
        );
        self.advance_cascade(Some(min_step), now);
        callout.chain_step = min_step;
        callout.ring_radius = 27.0 + 4.0 * f32::from(min_step.min(5));
        callout.screen_offset_y = if has_gold_reward { 62.0 } else { 25.0 };
        let staged = self.stage_cascade_callout(callout, now, || label.to_string());
        Some((label, staged, streak, multi_kill))
    }

    pub(crate) fn push_streak_callout(
        &mut self,
        category: StreakCategory,
        label: impl Into<String>,
        chain_step: u8,
        world: [f32; 2],
        icon: CascadeIcon,
        start: web_time::Instant,
        now: web_time::Instant,
    ) -> bool {
        let Some(kind) = category.activity_callout_kind() else {
            return false;
        };
        let mut callout = CascadeCallout::new(world, String::new(), kind, Some(icon), start);
        callout.streak_category = Some(category);
        callout.chain_step = chain_step;
        callout.ring_radius = 27.0 + 4.0 * f32::from(chain_step.min(5));
        self.advance_cascade(Some(chain_step), now);
        let label = label.into();
        self.stage_cascade_callout(callout, now, move || label)
    }

    pub(crate) fn record_territory_advance(
        &mut self,
        target_owner: u16,
        tiles_gained: u32,
        wx: f32,
        wy: f32,
        now: web_time::Instant,
    ) {
        if tiles_gained == 0 {
            return;
        }
        let Some(milestone) = self
            .combat_streaks
            .record_advance(target_owner, tiles_gained, now)
        else {
            return;
        };
        let mut callout = CascadeCallout::new(
            [wx, wy],
            String::new(),
            CascadeCalloutKind::Advance,
            Some(CascadeIcon::Status(
                sow_render::text::NameplateStatusSprite::ArrowUp,
            )),
            now,
        );
        callout.advance_target_owner = Some(target_owner);
        callout.chain_step = self.advance_cascade(None, now);
        callout.ring_radius = 26.0;
        callout.milestone = true;
        self.stage_cascade_callout(callout, now, || format!("+{milestone} TILES"));
    }

    pub(crate) fn trigger_viewport_alert(&mut self, kind: ViewportAlertKind) {
        let priority = |k: ViewportAlertKind| match k {
            ViewportAlertKind::Victory | ViewportAlertKind::Defeat => 4,
            ViewportAlertKind::Betrayal => 3,
            ViewportAlertKind::ConquerPlayer => 2,
            ViewportAlertKind::AllianceRequest => 1,
            ViewportAlertKind::UnderAttack => 0,
        };

        let should_replace = if let Some(ref current) = self.viewport_alert {
            if current.kind == kind {
                // Do not reset the timer for persistent alerts that are already active
                kind != ViewportAlertKind::UnderAttack
                    && kind != ViewportAlertKind::Victory
                    && kind != ViewportAlertKind::Defeat
                    && kind != ViewportAlertKind::ConquerPlayer
            } else {
                priority(kind) >= priority(current.kind)
            }
        } else {
            true
        };

        if should_replace {
            self.viewport_alert = Some(ViewportAlertState {
                kind,
                start_time: web_time::Instant::now(),
            });
        }
    }
}

/// Wall-clock anchor for render-behind-by-one-tick interpolation between sim snapshots.
pub struct InterpClock {
    pub last_applied_at: web_time::Instant,
    pub tick_dur: Duration,
}

impl InterpClock {
    #[inline]
    pub fn linear_alpha(&self, now: Instant) -> f32 {
        let elapsed = now.duration_since(self.last_applied_at).as_secs_f32();
        let dur = self.tick_dur.as_secs_f32().max(0.001);
        (elapsed / dur).clamp(0.0, 1.0)
    }

    pub fn stamp_applied(&mut self, now: Instant) {
        self.last_applied_at = now;
    }

    pub fn set_tick_dur_ms(&mut self, tick_rate_ms: f32) {
        self.tick_dur = Duration::from_secs_f32((tick_rate_ms / 1000.0).max(0.001));
    }
}

pub struct TimeState {
    pub interp: InterpClock,
    pub start_time: web_time::Instant,
    pub frame_count: u32,
    pub last_fps_time: web_time::Instant,
    pub current_fps: u32,
    pub last_frame_time: web_time::Instant,
}

/// Cross-thread task results wake the single UI event loop after enqueueing.
/// This keeps idle menu phases asleep without delaying network or asset results.
pub struct WakeSender<T> {
    sender: crossbeam_channel::Sender<T>,
}

impl<T> Clone for WakeSender<T> {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
        }
    }
}

impl<T> WakeSender<T> {
    pub fn new(sender: crossbeam_channel::Sender<T>) -> Self {
        Self { sender }
    }

    pub fn send(&self, value: T) -> Result<(), crossbeam_channel::SendError<T>> {
        let result = self.sender.send(value);
        if result.is_ok() {
            crate::web_menu::wake_event_loop();
        }
        result
    }
}

pub struct TaskState {
    pub map_tx: WakeSender<crate::MapDownloadEvent>,
    pub map_rx: crossbeam_channel::Receiver<crate::MapDownloadEvent>,
    pub engine_init_tx: WakeSender<crate::EngineInitEvent>,
    pub engine_init_rx: crossbeam_channel::Receiver<crate::EngineInitEvent>,
    pub db_tx: WakeSender<crate::player_progress::DbEvent>,
    pub db_rx: crossbeam_channel::Receiver<crate::player_progress::DbEvent>,
    pub pending_engine_init_data: Option<(
        sow_core::game::GameState,
        Option<sow_core::map_bake::MapBake>,
        sow_core::protocol::ServerStartMessage,
    )>,
    pub engine_init_queued_msg: Option<sow_core::protocol::ServerStartMessage>,
}

/// The durable handoff consumed by main_menu.flow.ts. An empty receipt list
/// never means a reward-bearing return has finished.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct MenuReturnContext {
    pub account_id: Option<String>,
    pub cycle_id: u32,
    pub source: String,
    pub match_id: Option<String>,
    pub receipt_ids: Vec<String>,
    pub status: String,
    pub requested_screen: Option<String>,
    /// None is the isolated reader for older persisted explicit exits.
    #[serde(default)]
    pub voluntary_exit: Option<bool>,
    /// Preparation records progress without leaving the active match.
    #[serde(default)]
    pub preparation_only: bool,
    /// Client-side timing only; persists across the later menu exit.
    #[serde(default)]
    pub preparation_started_at_ms: Option<u64>,
    #[serde(default)]
    pub match_finished: bool,
    #[serde(default)]
    pub exit_recorded: bool,
    #[serde(default)]
    pub server_state: Option<sow_data::profile::MatchExitState>,
    #[serde(default)]
    pub ranked_result: Option<sow_data::profile::RankedResultPresentation>,
    #[serde(default)]
    pub ranked_result_presented: bool,
    #[serde(skip)]
    pub result_request_id: Option<u64>,
    #[serde(skip)]
    pub started_at: Option<web_time::Instant>,
}

pub struct SowApp {
    pub gfx: GraphicsState,
    pub net: NetState,
    pub sim: SimState,
    pub input: InputState,
    pub ui: UiState,
    pub(crate) sfx: crate::app::sfx::SfxDirector,
    pub time: TimeState,
    pub tasks: TaskState,

    #[cfg(target_arch = "wasm32")]
    pub wasm_doc_was_visible: bool,
    pub asset_config: crate::AssetConfig,
    /// Set when Blade/Vulkan init fails; event loop exits on next tick.
    pub gpu_init_failed: bool,
    pub progress: crate::player_progress::PlayerProgress,
    pub(crate) menu_return: Option<MenuReturnContext>,
    pub progress_account_id: Option<String>,
    pub profile_account_id: Option<String>,
    pub progress_provider: String,
    /// Last requested name, kept until the canonical profile acknowledges it.
    pub pending_display_name: Option<String>,
    pub display_name_save_request_id: Option<u64>,
    pub(crate) quick_match_revision: u64,
    pub(crate) menu_guide_save_pending: bool,
    pub(crate) council_mask_request_in_flight: bool,
    /// Prevents a profile refresh from racing an in-flight rename.
    pub profile_request_in_flight: bool,
    pub profile_refresh_pending: bool,
    pub identity_profile_verified: bool,
    pub identity_profile_retry_at: Option<Instant>,
    pub identity_profile_retry_delay: Duration,
    /// Receipts still being fetched before their menu presentation.
    pub pending_reward_receipt_ids: std::collections::BTreeSet<String>,
    pub reward_profile_retry_at: Option<Instant>,
    pub profile_action_retry_at: Option<Instant>,
    pub(crate) profile_action_request_seq: u64,
    pub(crate) profile_action_in_flight: Option<ProfileActionInFlight>,
    pub(crate) pending_mission_claims: VecDeque<crate::player_progress::PendingMissionClaim>,
    pub pending_campaign_exit: Option<String>,
    /// Monotonic identity request sequence; used to reject stale async responses.
    pub identity_request_seq: u64,
    pub profile_last_applied_request: u64,
    /// A Join request held until the canonical account ID is available.
    pub join_waiting_for_identity: bool,
    /// A queued join with no target/config enters the server matchmaking pool.
    pub join_matchmaking: bool,
    /// A queued join targeting a public rotating matchmaking lobby (non-ranked).
    pub join_public_matchmaking: bool,
    /// A join using the shared ranked FFA lobby and bot-fill pipeline.
    pub join_ranked_ffa: bool,
    /// Coarse, consented funnel timing only; never sent to the match server.
    pub portal_join_started_at: Option<web_time::Instant>,
    pub portal_match_started_at: Option<web_time::Instant>,
    /// Closed analytics enum shared with the web event allowlist.
    pub portal_match_mode: &'static str,
    pub progress_match_recorded: bool,
    pub progress_session_defeats: crate::player_progress::SessionDefeats,
    #[cfg(target_arch = "wasm32")]
    pub boot_db_settled: bool,
    pub boot_campaign_pending: Option<String>,
    pub intro_draft_prewarm: Option<String>,
}

pub(crate) struct ProfileActionInFlight {
    pub request_id: u64,
    pub started_at: Instant,
    pub operation: String,
    pub mission_claim: Option<crate::player_progress::PendingMissionClaim>,
}

#[cfg(test)]
mod cascade_tests {
    use super::*;
    use web_time::Duration;

    #[test]
    fn kill_streak_and_multikill_escalate_cleanly() {
        use sow_core::player::PlayerType;
        use sow_data::geo_entities::Gender;
        let mut tracker = CombatStreakTracker::default();
        let t0 = web_time::Instant::now();

        // Early kills celebrate individually; the top title repeats at eight-kill intervals.
        assert_eq!(
            tracker.record_kill(PlayerType::Human, Some(Gender::Female), t0),
            Some((
                "KILL!",
                1,
                CascadeCalloutKind::KillStreak,
                StreakCategory::HumanElimination
            ))
        );
        assert_eq!(
            tracker.record_kill(
                PlayerType::Human,
                Some(Gender::Female),
                t0 + Duration::from_secs(2)
            ),
            Some((
                "DOUBLE KILL!",
                2,
                CascadeCalloutKind::MultiKill,
                StreakCategory::HumanElimination
            ))
        );
        assert_eq!(
            tracker.record_kill(
                PlayerType::Human,
                Some(Gender::Female),
                t0 + Duration::from_secs(4)
            ),
            Some((
                "TRIPLE KILL!",
                4,
                CascadeCalloutKind::MultiKill,
                StreakCategory::HumanElimination
            ))
        );
        assert_eq!(
            tracker.record_kill(
                PlayerType::Human,
                Some(Gender::Female),
                t0 + Duration::from_secs(5)
            ),
            Some((
                "QUADRA KILL!",
                6,
                CascadeCalloutKind::MultiKill,
                StreakCategory::HumanElimination
            ))
        );
        assert_eq!(
            tracker.record_kill(
                PlayerType::Human,
                Some(Gender::Female),
                t0 + Duration::from_secs(6)
            ),
            Some((
                "PENTA KILL!",
                8,
                CascadeCalloutKind::MultiKill,
                StreakCategory::HumanElimination
            ))
        );

        // Spaced kills beyond multi-conquest window fall back to streak ladder.
        // The monster title stays MONSTER KILL! regardless of leader gender.
        assert_eq!(
            conquest_streak_callout(5, Some(Gender::Male)),
            Some(("MONSTER KILL!", 5))
        );
        assert_eq!(
            conquest_streak_callout(5, Some(Gender::Female)),
            Some(("MONSTER KILL!", 5))
        );
        assert_eq!(conquest_streak_callout(5, None), Some(("MONSTER KILL!", 5)));

        assert_eq!(
            tracker.record_kill(
                PlayerType::Human,
                Some(Gender::Female),
                t0 + Duration::from_secs(20)
            ),
            Some((
                "GODLIKE!",
                6,
                CascadeCalloutKind::KillStreak,
                StreakCategory::HumanElimination
            ))
        );
        assert_eq!(
            tracker.record_kill(
                PlayerType::Human,
                Some(Gender::Female),
                t0 + Duration::from_secs(35)
            ),
            Some((
                "LEGENDARY!",
                7,
                CascadeCalloutKind::KillStreak,
                StreakCategory::HumanElimination
            ))
        );
        assert_eq!(
            tracker.record_kill(
                PlayerType::Human,
                Some(Gender::Female),
                t0 + Duration::from_secs(50)
            ),
            Some((
                "BEYOND GODLIKE!",
                8,
                CascadeCalloutKind::KillStreak,
                StreakCategory::HumanElimination
            ))
        );
        assert_eq!(
            tracker.record_kill(
                PlayerType::Human,
                Some(Gender::Female),
                t0 + Duration::from_secs(65)
            ),
            Some((
                "BEYOND GODLIKE!",
                8,
                CascadeCalloutKind::KillStreak,
                StreakCategory::HumanElimination
            ))
        );

        tracker.reset();
        assert_eq!(
            tracker.record_kill(
                PlayerType::Human,
                Some(Gender::Male),
                t0 + Duration::from_secs(90)
            ),
            Some((
                "KILL!",
                1,
                CascadeCalloutKind::KillStreak,
                StreakCategory::HumanElimination
            ))
        );
    }

    #[test]
    fn kills_across_victim_types_share_one_cumulative_streak() {
        use sow_core::player::PlayerType;
        let mut tracker = CombatStreakTracker::default();
        let t0 = web_time::Instant::now();

        tracker.record_kill(PlayerType::Human, None, t0);
        assert_eq!(
            tracker.record_kill(PlayerType::Bot, None, t0 + Duration::from_secs(2)),
            Some((
                "DOUBLE KILL!",
                2,
                CascadeCalloutKind::MultiKill,
                StreakCategory::TribeElimination
            ))
        );
        assert_eq!(
            tracker.record_kill(PlayerType::Nation, None, t0 + Duration::from_secs(3)),
            Some((
                "TRIPLE KILL!",
                4,
                CascadeCalloutKind::MultiKill,
                StreakCategory::NationElimination
            ))
        );
        assert_eq!(tracker.kill_streak(PlayerType::Human), 3);
        assert_eq!(tracker.kill_streak(PlayerType::Bot), 3);
        assert_eq!(tracker.multi_kill_count(PlayerType::Nation), 3);

        // Kills past 30 seconds keep climbing the match streak until reset.
        assert_eq!(
            tracker.record_kill(PlayerType::Human, None, t0 + Duration::from_secs(45)),
            Some((
                "UNSTOPPABLE!",
                4,
                CascadeCalloutKind::KillStreak,
                StreakCategory::HumanElimination
            ))
        );
        assert_eq!(tracker.kill_streak(PlayerType::Human), 4);
        assert_eq!(tracker.multi_kill_count(PlayerType::Human), 1);
    }

    #[test]
    fn activity_streaks_use_their_own_milestones_and_idle_windows() {
        let mut tracker = CombatStreakTracker::default();
        let t0 = web_time::Instant::now();

        // Single actions no longer fire streak banners.
        assert_eq!(
            tracker.record_activity(StreakCategory::NavalSink, 0, 1, t0),
            None
        );
        assert_eq!(
            tracker.record_activity(StreakCategory::NavalSink, 0, 2, t0 + Duration::from_secs(5)),
            Some(("TRIPLE SINK!", 1))
        );
        assert_eq!(
            tracker.record_activity(
                StreakCategory::BuildingUpgrade,
                0,
                5,
                t0 + Duration::from_secs(1)
            ),
            Some(("INDUSTRIAL RUSH!", 1))
        );
        // Idle gap beyond 15 s resets the activity window.
        assert_eq!(
            tracker.record_activity(
                StreakCategory::BuildingUpgrade,
                0,
                1,
                t0 + Duration::from_secs(17)
            ),
            None
        );
        assert_eq!(
            tracker.record_activity(
                StreakCategory::NavalSink,
                0,
                1,
                t0 + Duration::from_secs(22)
            ),
            None
        );
        assert_eq!(
            tracker.record_activity(StreakCategory::NuclearDetonation, 0, 1, t0),
            None
        );
        assert_eq!(
            tracker.record_activity(
                StreakCategory::NuclearDetonation,
                0,
                1,
                t0 + Duration::from_secs(2)
            ),
            Some(("DOUBLE DETONATION!", 1))
        );
    }

    #[test]
    fn advance_milestones_batch_single_tick_jumps_and_reset_after_idle() {
        let mut tracker = CombatStreakTracker::default();
        let t0 = web_time::Instant::now();

        assert_eq!(tracker.record_advance(1, 4, t0), None);
        assert_eq!(
            tracker.record_advance(1, 46, t0 + Duration::from_secs(1)),
            Some(50)
        );
        // Crossing multiple thresholds in a single tick emits only the highest crossed milestone.
        assert_eq!(
            tracker.record_advance(1, 90, t0 + Duration::from_secs(2)),
            Some(100)
        );
        assert_eq!(
            tracker.record_advance(1, 150, t0 + Duration::from_secs(3)),
            Some(250)
        );

        // Idle gap beyond the 4.5 s window resets the push back to the first milestone.
        assert_eq!(
            tracker.record_advance(1, 49, t0 + Duration::from_secs(10)),
            None
        );
        assert_eq!(
            tracker.record_advance(1, 1, t0 + Duration::from_secs(11)),
            Some(50)
        );

        tracker.reset_kills();
        assert_eq!(tracker.kill_streak(sow_core::player::PlayerType::Human), 0);
    }

    #[test]
    fn structure_labels_and_priorities_are_english_and_ordered() {
        use sow_core::game::BuildingKind;
        assert!(
            structure_capture_priority(BuildingKind::City)
                > structure_capture_priority(BuildingKind::Port)
        );
        assert!(
            structure_capture_priority(BuildingKind::Port)
                > structure_capture_priority(BuildingKind::TradingPost)
        );
        assert!(
            structure_capture_priority(BuildingKind::TradingPost)
                > structure_capture_priority(BuildingKind::MilitaryCamp)
        );
    }
}
