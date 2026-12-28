//! Web menu bridge.
//!
//! The browser/WebView owns presentation and input for the main menu. Rust remains the
//! source of truth for connection state, lobby state, identity, and match transitions.
//! Commands cross this boundary as small JSON messages; the existing UiAction and network
//! paths execute them unchanged.

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, VecDeque};

use serde::Deserialize;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_time::{Duration, Instant};

use crate::UiAction;
use crate::app::{
    HoverPointer, LeaderboardPlayers, LeaderboardSort, LeaderboardView, MapContextMenuView, SowApp,
    TutorialMarkerAction,
};
use crate::campaign::CampaignId;

const TUTORIAL_MAX_ZOOM: f32 = 10.0;

fn default_auto_start_when_full() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct CampaignAssaultReinforcement {
    capacity_ratio: f64,
    interval_seconds: u32,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WebMenuCommand {
    QuickMatch,
    QuickMatchFfa,
    JoinMatchmaking,
    JoinLobby {
        lobby_id: u64,
    },
    JoinWithPassword {
        lobby_id: u64,
        password: String,
    },
    JoinCode {
        code: String,
    },
    StartSinglePlayer {
        config: serde_json::Value,
    },
    StartCampaignEpisode {
        episode_id: String,
        roster: serde_json::Value,
        #[serde(rename = "match")]
        match_config: serde_json::Value,
    },
    RestartCampaignEpisode {
        episode_id: String,
        roster: serde_json::Value,
        #[serde(rename = "match")]
        match_config: serde_json::Value,
        #[serde(default)]
        revive_boost: bool,
    },
    ResetConquestStreak,
    ActivateCampaignAssault {
        #[serde(default)]
        attacker_team: Option<sow_core::protocol::Team>,
        #[serde(default)]
        attacker_faction_id: Option<String>,
        target_faction_id: String,
        #[serde(default)]
        preserve_relation: bool,
        #[serde(default)]
        reinforcement: Option<CampaignAssaultReinforcement>,
        #[serde(default)]
        hold_last_tile: bool,
    },
    /// Script: `attacker_faction_id` fires one Atom bomb at the player (`covered`: a City under
    /// their SAM; else a decoy City away from the best one).
    ActivateCampaignNuke {
        attacker_faction_id: String,
        #[serde(default)]
        covered: bool,
    },
    AnswerCampaignRequest {
        faction_id: String,
        /// `alliance` or `resource`: which of the human's pending requests the faction answers.
        kind: String,
        accept: bool,
        campaign_session_id: u32,
    },
    OfferCampaignAlliance {
        faction_id: String,
        campaign_session_id: u32,
    },
    OfferCampaignResourceRequest {
        faction_id: String,
        campaign_session_id: u32,
    },
    GrantCampaignGold {
        #[serde(default)]
        amount: f64,
        nuclear_kind: Option<sow_core::game::NukeKind>,
        #[serde(default)]
        building_kind: Option<sow_core::game::BuildingKind>,
        #[serde(default)]
        upgrade_kind: Option<sow_core::game::BuildingKind>,
        #[serde(default)]
        target_level: Option<u8>,
        /// The price the player's screen shows, when the loan must cover that exact figure.
        #[serde(default)]
        price: Option<f64>,
        campaign_session_id: u32,
    },
    RefillCampaignTroops {
        campaign_session_id: u32,
    },
    SetTutorialPaused {
        paused: bool,
        #[serde(default)]
        camera_only: bool,
        #[serde(default)]
        paused_action: Option<crate::app::TutorialPausedAction>,
    },
    SetCampaignUnlocks {
        campaign_session_id: u32,
        unlocks: sow_core::campaign::CampaignUnlocks,
    },
    SetCampaignAttackPermission {
        faction_id: String,
        can_attack_player: bool,
    },
    HaltCampaignFaction {
        faction_id: String,
    },
    SetTutorialMarker {
        #[serde(default)]
        focus: String,
        #[serde(default)]
        player_id: Option<u16>,
        #[serde(default)]
        action: Option<TutorialMarkerAction>,
    },
    /// The tutorial hand pressed the map at this CSS point: show the order ping there.
    TutorialTapPing {
        x: f32,
        y: f32,
        style: String,
    },
    /// The building the tutorial hand asks to tap; it glows on the map.
    SetTutorialBuildingGlow {
        #[serde(default)]
        building_id: Option<u64>,
    },
    SetDialogBorderHighlight {
        #[serde(default)]
        player_id: Option<u16>,
    },
    ResolveCampaignDiplomacy {
        target_player_id: u16,
        relation: sow_core::protocol::CampaignRelation,
        gold_cost: f64,
    },
    MapMenuAction {
        session: u64,
        tile_idx: u32,
        action: crate::input::map_click::MapMenuAction,
    },
    CloseMapContextMenu,
    CompleteCampaignEpisode {
        episode_id: String,
        #[serde(default)]
        stay_in_campaign: bool,
    },
    CreateGame {
        config: serde_json::Value,
        #[serde(default)]
        is_private: bool,
        #[serde(default = "default_auto_start_when_full")]
        auto_start_when_full: bool,
        #[serde(default)]
        password: Option<String>,
    },
    SetLeader {
        leader_id: String,
    },
    SetRandomLeader,
    SyncFreeRotation {
        rotation_period: u64,
        free_leaders: Vec<String>,
    },
    UnlockLeader {
        leader_id: String,
        currency: String,
        #[serde(default)]
        offer_id: Option<String>,
    },
    UnlockSkin {
        skin_id: String,
        #[serde(default)]
        currency: String,
        #[serde(default)]
        offer_id: Option<String>,
    },
    UnlockBundle {
        bundle_id: String,
        #[serde(default)]
        currency: String,
    },
    EquipSkin {
        skin_id: String,
    },
    /// Show a skin on the shop's territory in the skin's own color, inside a window of the
    /// canvas given as fractions (left, top, width, height); no id hides it.
    PreviewSkin {
        #[serde(default)]
        skin_id: Option<String>,
        #[serde(default)]
        stage: [f32; 4],
        #[serde(default)]
        color: [f32; 3],
    },
    SaveDisplayName {
        name: String,
    },
    AcknowledgeRewardReceipts {
        account_id: String,
        receipt_ids: Vec<String>,
    },
    /// Sent only after the portal reports a finished rewarded video.
    DoubleMatchReward {
        account_id: String,
        match_id: String,
    },
    ClaimMissionReward {
        mission_id: String,
        #[serde(default)]
        doubled_by_ad: bool,
    },
    ClaimAchievementReward {
        achievement_id: String,
    },
    SwapMission {
        mission_id: String,
        #[serde(default)]
        ad_funded: bool,
    },
    SaveMenuGuideProgress {
        guide_id: String,
        completed_steps: Vec<String>,
        #[serde(default)]
        current_step: Option<String>,
        status: sow_data::profile::MenuGuideStatus,
        #[serde(default)]
        selected_leader: Option<String>,
        #[serde(default)]
        menu_tips_disabled: Option<bool>,
    },
    OpenBrowser,
    OpenCreate,
    CloseOverlay,
    LeaveLobby,
    RetryMapDownload,
    PrefetchWorldMap,
    PrewarmIntroEpisode {
        episode_id: String,
        roster: serde_json::Value,
        #[serde(rename = "match")]
        match_config: serde_json::Value,
    },
    CommitIntroDraftHero {
        episode_id: String,
        player_leader: String,
    },
    CancelIntroDraft,
    StartPrivate {
        lobby_id: u64,
    },
    KickPlayer {
        lobby_id: u64,
        target_player_id: u16,
    },
    BanPlayer {
        lobby_id: u64,
        target_player_id: u16,
    },
    MovePlayerTeam {
        lobby_id: u64,
        target_player_id: u16,
    },
    RefreshProfile,
    SignIn,
    SignOut,
    SetMute {
        value: bool,
    },
    SetMusicVolume {
        value: f32,
    },
    SetSfxVolume {
        value: f32,
    },
    SetReducedMotion {
        value: bool,
    },
    SetGraphicsQuality {
        value: String,
    },
    SetTerrainRelief {
        value: bool,
    },
    SetAutoPlaceDistricts {
        value: bool,
    },
    SetFreeZoomOut {
        value: bool,
    },
    SetAttackRatio {
        ratio: f32,
    },
    SpawnTroops,
    SelectBuilding {
        kind: sow_core::game::BuildingKind,
    },
    SelectDistrict {
        kind: sow_core::game::BuildingKind,
        city_id: u64,
    },
    UpgradeBuilding {
        building_id: u64,
    },
    UpgradeBuildingMax {
        building_id: u64,
    },
    UpgradeCityAllMax {
        city_id: u64,
    },
    UpgradeAllMaxGlobal,
    SelectNextCity {
        #[serde(default)]
        reverse: bool,
    },
    /// `era` is the era key the HUD shows (`"classical"`).
    ChooseEraCard {
        era: String,
        slot: u8,
    },
    /// Swap `era`'s kept policy for card `slot` of its deal, for gold.
    SwapEraPolicy {
        era: String,
        slot: u8,
    },
    SetEraAutomationPaused {
        paused: bool,
    },
    SetCouncilMask {
        mask: u16,
    },
    ConfirmBuildingPlacement,
    ClearPlacement,
    NudgePlacement {
        direction: String,
    },
    BuildOrUpgradeBuilding {
        tile_idx: u32,
        kind: sow_core::game::BuildingKind,
    },
    BuildingProduction {
        building_id: u64,
        kind: sow_core::game::CityArsenalKind,
    },
    BuildingProductionMax {
        building_id: u64,
        kind: sow_core::game::CityArsenalKind,
    },
    CancelWarshipQueue {
        building_id: u64,
        index: u8,
    },
    WarshipOrderMove,
    WarshipOrderPatrol,
    WarshipClearSelection,
    SelectNuke {
        kind: Option<sow_core::game::NukeKind>,
    },
    ToggleInbox {
        #[serde(default)]
        open: Option<bool>,
    },
    AcceptAlliance {
        target_player_id: u16,
    },
    RejectAlliance {
        target_player_id: u16,
    },
    OpenTransfer {
        target_player_id: u16,
    },
    CloseTransfer,
    SendResources {
        target_player_id: u16,
        gold: f64,
        troops: f64,
    },
    RequestResources {
        target_player_id: u16,
        gold: f64,
        troops: f64,
    },
    OfferTrade {
        target_player_id: u16,
        gold: f64,
        troops: f64,
        pay_gold: f64,
        pay_troops: f64,
    },
    /// The self-click panel: the same request or trade sent to every ally and teammate.
    OfferToAllies {
        gold: f64,
        troops: f64,
        pay_gold: f64,
        pay_troops: f64,
    },
    AcceptResourceRequest {
        target_player_id: u16,
    },
    RejectResourceRequest {
        target_player_id: u16,
    },
    AcceptHelpCall {
        target_player_id: u16,
    },
    RejectHelpCall {
        target_player_id: u16,
    },
    ConfirmBetrayal,
    CancelBetrayal,
    CancelAttack {
        attack_id: u64,
    },
    RecallFleet {
        fleet_id: u64,
    },
    ScuttleFleet {
        fleet_id: u64,
    },
    CounterAttack {
        target_player_id: u16,
    },
    ToggleLeaderboard {
        #[serde(default)]
        open: Option<bool>,
    },
    SetLeaderboardView {
        view: LeaderboardView,
    },
    ToggleDevSidebar,
    SetDevConfig {
        field: String,
        value: serde_json::Value,
    },
    SetDevVfxPreview {
        #[serde(default)]
        target: Option<u8>,
        #[serde(default)]
        phase: Option<f32>,
        #[serde(default)]
        paused: Option<bool>,
        #[serde(default)]
        repeat: Option<bool>,
    },
    ReplayDevVfxPreview,
    ResetDevConfig {
        #[serde(default)]
        section: Option<String>,
        #[serde(default)]
        field: Option<String>,
    },
    DevVfxAll {
        on: bool,
    },
    DevVfxGroup {
        group: String,
        on: bool,
    },
    SetShowFpsPing {
        value: bool,
    },
    SetShowMatchClock {
        value: bool,
    },
    SetHaptics {
        value: bool,
    },
    SetShowDevTools {
        value: bool,
    },
    ReturnToMenu {
        #[serde(default)]
        destination: Option<String>,
    },
    DismissRankedResult,
    RequestEndgameStats,
    ClearEndgameStats,
    ContinueObserving,
    CancelTutorialCameraMove,
    ZoomIn,
    ZoomOut,
    CenterCamera,
    CenterRadialHome,
    ExpressEmote {
        session: u64,
        tile_idx: u32,
        kind: sow_core::emote::EmoteKind,
    },
    TutorialEmote {
        kind: Option<sow_core::emote::EmoteKind>,
        #[serde(default)]
        pinned: bool,
        /// Campaign faction that emotes; `None` is the player.
        #[serde(default)]
        faction_id: Option<String>,
        #[serde(default)]
        token: Option<String>,
        #[serde(default)]
        campaign_session_id: Option<u32>,
        #[serde(default)]
        message: Option<String>,
    },
    SetCampaignAvatarExpressions {
        expressions: HashMap<String, sow_core::emote::AvatarExpression>,
        campaign_session_id: u32,
    },
    SetCampaignPreDefeatTargets {
        faction_ids: Vec<String>,
        campaign_session_id: u32,
    },
    ContinueCampaignPreDefeat {
        faction_id: String,
        campaign_session_id: u32,
    },
    SetEmoteTexts {
        texts: [String; 4],
        #[serde(default)]
        hero_texts: HashMap<String, HashMap<String, [String; 3]>>,
        #[serde(default)]
        safe_area: [f32; 4],
    },
    FocusPlayer {
        player_id: u16,
    },
    LocateTeam {
        team: String,
    },
    FocusWorld {
        x: f32,
        y: f32,
        #[serde(default)]
        fleet_id: Option<u64>,
        #[serde(default)]
        shot: Option<CameraShotRequest>,
        #[serde(default)]
        require_owned_fleet: bool,
        /// Glide like Home and zoom in to its scale if farther out (a tile to tap).
        #[serde(default)]
        readable: bool,
        #[serde(default)]
        tutorial_zoom: Option<f32>,
    },
}

/// Campaign narration shot that ends on the focused world point.
#[derive(Debug, Deserialize)]
struct CameraShotRequest {
    kind: CameraShotKind,
    from_x: f32,
    from_y: f32,
    seconds: f32,
    /// Code-directed move: the player cannot break it with drag, zoom or key pan.
    #[serde(default)]
    machinima: bool,
    /// Hard duration ceiling: skip the offline distance stretch (the 1 s home return).
    #[serde(default)]
    swift: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum CameraShotKind {
    /// Glide toward the speaker and the target together, easing back a little.
    Reveal,
    /// Glide onto the target, easing in a little.
    #[serde(alias = "threat")]
    Approach,
    /// Restore a readable tutorial framing after a close-up.
    TutorialAction,
    /// Glide onto the target at the current zoom.
    Link,
}

#[cfg(any(feature = "dev", debug_assertions))]
fn decode_dev_config_value(field: &str, raw: &serde_json::Value) -> Option<[f32; 4]> {
    use sow_render::shader_params::{self, ParamKind};
    let def = shader_params::definition(field)?;
    let mut values = [0.0; 4];
    match def.kind {
        ParamKind::Bool => {
            values[0] = if raw.as_bool()? { 1.0 } else { 0.0 };
        }
        ParamKind::Number | ParamKind::Select => {
            let value = raw.as_f64()? as f32;
            if !value.is_finite() {
                return None;
            }
            values[0] = if def.kind == ParamKind::Select {
                def.options
                    .iter()
                    .min_by(|a, b| (a.value - value).abs().total_cmp(&(b.value - value).abs()))?
                    .value
            } else {
                value
            };
        }
        ParamKind::Color | ParamKind::Vector => {
            let input = raw.as_array()?;
            if input.len() < 3 {
                return None;
            }
            for i in 0..3 {
                let value = input[i].as_f64()? as f32;
                if !value.is_finite() {
                    return None;
                }
                values[i] = value;
            }
            values[3] = if def.kind == ParamKind::Color {
                input
                    .get(3)
                    .and_then(serde_json::Value::as_f64)
                    .unwrap_or(1.0) as f32
            } else {
                0.0
            };
            if !values[3].is_finite() {
                return None;
            }
            if def.kind == ParamKind::Color {
                values[3] = values[3].clamp(0.0, 1.0);
            }
        }
    }
    Some(values)
}

thread_local! {
    static COMMANDS: RefCell<VecDeque<WebMenuCommand>> = RefCell::new(VecDeque::new());
    static EVENT_LOOP_WAKE: RefCell<Option<winit::event_loop::EventLoopProxy>> =
        const { RefCell::new(None) };
    /// Last payload handed to JS. publish_state runs every frame; without this
    /// guard each frame allocates a fresh JSON string plus a JS-side copy.
    static LAST_PUBLISHED: RefCell<String> = RefCell::new(String::new());
    /// Inputs behind the last menu payload. An idle menu (mouse moves, no state change)
    /// skips the payload rebuild while these still match.
    static LAST_MENU_INPUTS: RefCell<Option<MenuInputs>> = const { RefCell::new(None) };
    /// Cheap fingerprint for the small, hot in-match HUD payload. Heavy cold panels are
    /// represented by the snapshot tick only while a panel that needs them is open.
    static LAST_HUD_KEY: RefCell<Option<LastHudKey>> = const { RefCell::new(None) };
    /// Player-derived hot values are cached by snapshot tick so the player list is not scanned
    /// on every publish attempt.
    static LAST_MY_PLAYER: RefCell<Option<(u64, u16, Option<MyPlayerSummary>)>> =
        const { RefCell::new(None) };
    /// Per-snapshot tick summary of fleets and attacks so per-frame HUD checks do not
    /// rescan snapshots or fleets 60+ times per second.
    static LAST_HUD_TICK_SUMMARY: Cell<Option<HudTickSummaryKey>> = const { Cell::new(None) };
    /// WASM nameplates need the same rank cache for the top-three laurels/medals.
    /// Refreshing is keyed by the authoritative snapshot tick, not the render/publish cadence.
    static LAST_WEB_TOP_THREE_TICK: Cell<Option<u64>> = const { Cell::new(None) };
    static LAST_WEB_HOVER_PAYLOAD:
        RefCell<Option<(u64, u16, u16, Option<u8>, serde_json::Value)>> = const { RefCell::new(None) };
    /// Last inputs for the hover card, checked before touching JSON or scanning players.
    static LAST_HOVER_INPUT: Cell<Option<HoverInputKey>> = const { Cell::new(None) };
    /// Last diagnostics tuple `(show_fps_ping, fps, ping_ms)` sent via `SOW_diagnostics_update`.
    static LAST_DIAGNOSTICS: Cell<Option<DiagnosticsKey>> = const { Cell::new(None) };
    /// Last hover card JSON handed to JS. The hover card is published every frame, so it dedupes here.
    static LAST_HOVER_CARD: RefCell<String> = RefCell::new(String::new());
    /// Last tutorial pointer JSON handed to JS. The pointer follows the mouse, so it dedupes here.
    static LAST_TUTORIAL_POINTER: RefCell<String> = RefCell::new(String::new());
    static EMOTE_CATALOG_SENT: Cell<bool> = const { Cell::new(false) };
    /// Last rankings window handed to JS.
    static LAST_LEADERBOARD: RefCell<String> = RefCell::new(String::new());
    /// Last placement and radial positions handed to JS.
    static LAST_WORLD_ANCHORS: RefCell<String> = RefCell::new(String::new());
    static LAST_WEB_INBOX_PAYLOAD:
        RefCell<Option<(u64, u16, bool, u64, serde_json::Value)>> = const { RefCell::new(None) };
    static LAST_WEB_BUILDING_DETAIL:
        RefCell<Option<(BuildingDetailCacheKey, serde_json::Value)>> = const { RefCell::new(None) };
    /// Tracks `(my_pid, inbox_open, active_signature, avatar_revision, had_rows)` so `publish_state`
    /// only emits `hud["inbox"]` on actual request deltas instead of every troop/gold frame.
    static LAST_PUBLISHED_INBOX: Cell<Option<(u16, bool, u64, u64, bool)>> =
        const { Cell::new(None) };

}

const HOVER_REFRESH_MS: f32 = 500.0;
/// Economy numbers drift every tick; on their own they redraw the HUD at most this often.
const HUD_NUMBERS_REFRESH: Duration = Duration::from_millis(200);
const BUILDING_DETAIL_REFRESH_MS: f32 = 400.0;

type HudTickSummaryKey = ((u64, u16, bool, usize, usize), HudTickSummary);
/// Combat operations tick, then my warships, trade ships, transports and attacks.
type HudTickSummary = (Option<u64>, u32, u32, u32, u32);
type HoverInputKey = Option<(u64, u16, u16, u64, Option<u8>, Option<u32>)>;
type DiagnosticsKey = (bool, Option<u32>, Option<u32>);
#[derive(PartialEq, Eq)]
struct BuildingDetailCacheKey {
    refresh_bucket: u64,
    session: u64,
    tile_idx: u32,
    my_pid: u16,
    building_id: u64,
    level: u8,
    upgrade_target_level: u8,
    under_construction: bool,
    warship_queue_len: usize,
    has_arsenal_build: bool,
    snapshot_buildings_len: usize,
    automatic_district_order: bool,
    selected_nuke_kind: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HudEraKey {
    points: u8,
    mask: u16,
    paid: u32,
    slots: [Option<sow_core::era::Card>; 8],
    offer: Option<(u64, [Option<i64>; 3])>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HudScalarKey {
    gold: i64,
    troops: (i64, u16),
    max_troops: i64,
    troop_rate: i64,
    gold_rate: (i64, i8),
    hero_income_rate: (i64, i8),
    attack_ratio: u32,
    spawn_timer_tenths: i32,
    has_spawned: bool,
    selected_building: Option<crate::ui::hud::state::BuildingPlacement>,
    district_order_pending: bool,
    /// Fleet panel state (selected warship ids hash, Move targeting): a paused tutorial step
    /// leaves the tick still, so this is what republishes the HUD after a fleet order click.
    fleet_order: (u64, bool),
    warship_count: u32,
    trade_ship_count: u32,
    transport_ship_count: u32,
    attack_count: u32,
    selected_nuke: u8,
    nuclear_unlocked: [bool; 3],
    building_costs: [u64; sow_core::game::BUILDING_KIND_COUNT],
    settings_mute: bool,
    settings_music_volume: u32,
    settings_sfx_volume: u32,
    settings_reduced_motion: bool,
    settings_free_zoom_out: bool,
    settings_graphics_quality: crate::ui::settings::GraphicsQuality,
    settings_graphics_textures_pending: bool,
    settings_terrain_relief: bool,
    settings_auto_place_districts: bool,
    settings_show_fps_ping: bool,
    settings_show_match_clock: bool,
    settings_haptics: bool,
    match_status_second: u64,
    match_clock_seconds: Option<u64>,
    settings_show_dev_tools: bool,
    leaderboard_open: bool,
    avatar_revision: u64,
    tutorial_active: bool,
    campaign_session_id: u32,
    campaign_unlock_revision: u64,
    dev_sidebar_open: bool,
    dev_preview: Option<(u8, u8, bool, bool, bool)>,
    inbox_open: bool,
    transfer_target: Option<u16>,
    betrayal_open: bool,
    sync_open: bool,
    inbox_count: usize,
    inbox_signature: u64,
    alliance_inbox_count: usize,
    help_cooldown_seconds: u32,
    emote_cooldown_seconds: u32,
    emote_locked: bool,
    era: Option<HudEraKey>,
    notification_revision: u64,
    launch_notice_tick: u64,
    is_spectating: bool,
    endgame_active: bool,
    can_continue_observing: bool,
    endgame_winner: Option<u16>,
    endgame_team: Option<sow_core::protocol::Team>,
    ffa_placement_mode: bool,
    ranked_ffa: bool,
    player_placement: u16,
    exit_placement: u16,
    total_contenders: u16,
    player_alive: bool,
    manual_exit_second: u64,
    player_endgame_stats: Option<[u64; 5]>,
    snapshot_tick: u64,
    combat_operations_tick: Option<u64>,
    at_zoom_floor: bool,
    at_zoom_ceiling: bool,
    tutorial_camera_zoom_hundredths: i32,
    tutorial_target_zoom_hundredths: i32,
    tutorial_marker_player_id: Option<u16>,
    tutorial_marker_action: Option<TutorialMarkerAction>,
    tutorial_target_hovered: bool,
    tutorial_camera_motion_active: bool,
    tutorial_camera_user_interacting: bool,
    tutorial_camera_home: bool,
    tutorial_camera_viewport: Option<(u32, u32, u32, u32)>,
    tutorial_event_hash: u64,
    map_menu_view: Option<MapContextMenuView>,
    map_menu_session: u64,
    map_menu_tile: u32,
    building_celebration_count: usize,
}

#[derive(Default)]
struct LastHudKey {
    scalar: Option<HudScalarKey>,
    dev_config: Vec<u32>,
    tutorial_emote_tokens: Vec<String>,
    published_at: Option<Instant>,
}

/// The same open card offer with newer gold values, which follow my territory.
fn repriced_era(previous: Option<HudEraKey>, next: Option<HudEraKey>) -> Option<HudEraKey> {
    let mut era = previous?;
    if let (Some((open, _)), Some((same, gold))) = (era.offer, next.and_then(|next| next.offer))
        && open == same
    {
        era.offer = Some((same, gold));
    }
    Some(era)
}

/// True when `next` differs from `previous` only in running totals: no event, no player input.
fn only_numbers_changed(previous: HudScalarKey, next: HudScalarKey) -> bool {
    let ticking = |before: Option<u64>, after: Option<u64>| {
        if before.is_some() == after.is_some() {
            after
        } else {
            before
        }
    };
    HudScalarKey {
        gold: next.gold,
        troops: next.troops,
        max_troops: next.max_troops,
        troop_rate: next.troop_rate,
        gold_rate: next.gold_rate,
        hero_income_rate: next.hero_income_rate,
        combat_operations_tick: ticking(
            previous.combat_operations_tick,
            next.combat_operations_tick,
        ),
        launch_notice_tick: if previous.launch_notice_tick != 0 && next.launch_notice_tick != 0 {
            next.launch_notice_tick
        } else {
            previous.launch_notice_tick
        },
        era: repriced_era(previous.era, next.era),
        ..previous
    } == next
}

#[derive(Clone, Copy)]
struct MyPlayerSummary {
    gold: f64,
    troops: f64,
    max_troops: f64,
    alive: bool,
    has_spawned: bool,
    team: Option<sow_core::protocol::Team>,
    leader: sow_core::player::Leader,
    inbox_count: usize,
    inbox_signature: u64,
    alliance_inbox_count: usize,
    alliance_inbox_signature: u64,
    help_cooldown_seconds: u32,
    nuke_available: bool,
    nuke_cooldown_ticks: u32,
    boats_in_use: u32,
    boat_capacity: u32,
    emote_cooldown_seconds: u32,
    emote_locked: bool,
    /// Scans every building, so it is answered once per tick rather than once per frame.
    nuclear_unlocked: [bool; 3],
}

fn hash_alliance_requests(
    player: &sow_core::protocol::PlayerSnapshot,
    hasher: &mut impl std::hash::Hasher,
) {
    use std::hash::Hash;
    player.alliance_requests.len().hash(hasher);
    for requester_id in &player.alliance_requests {
        requester_id.hash(hasher);
        player.alliances.contains(requester_id).hash(hasher);
    }
}

fn player_alliance_inbox_signature(player: &sow_core::protocol::PlayerSnapshot) -> u64 {
    use std::hash::Hasher;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    hash_alliance_requests(player, &mut hasher);
    hasher.finish()
}

fn player_inbox_signature(player: &sow_core::protocol::PlayerSnapshot) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    hash_alliance_requests(player, &mut hasher);
    player.resource_requests.len().hash(&mut hasher);
    for request in &player.resource_requests {
        request.requester.hash(&mut hasher);
        request.gold.to_bits().hash(&mut hasher);
        request.troops.to_bits().hash(&mut hasher);
        request.pay_gold.to_bits().hash(&mut hasher);
        request.pay_troops.to_bits().hash(&mut hasher);
    }
    player.help_calls.len().hash(&mut hasher);
    for call in &player.help_calls {
        call.caller.hash(&mut hasher);
        call.call_id.hash(&mut hasher);
        // Quantize live suggested amounts so ticking gold/troops don't force 10Hz inbox JSON rebuilds.
        ((call.suggested_gold.max(0.0) / 250.0).floor() as u64).hash(&mut hasher);
        ((call.suggested_troops.max(0.0) / 100.0).floor() as u64).hash(&mut hasher);
    }
    hasher.finish()
}

fn my_player_summary(app: &SowApp, snapshot_tick: u64, my_pid: u16) -> Option<MyPlayerSummary> {
    let tick_ms = if app.sim.config.tick_rate_ms.is_finite() && app.sim.config.tick_rate_ms > 0.0 {
        f64::from(app.sim.config.tick_rate_ms)
    } else {
        100.0
    };
    LAST_MY_PLAYER.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((cached_tick, cached_pid, summary)) = *cache {
            if cached_tick == snapshot_tick && cached_pid == my_pid {
                return summary;
            }
        }
        let summary = app
            .sim
            .current_snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.players.iter().find(|player| player.id == my_pid))
            .map(|player| {
                let help_cooldown_seconds = if player.help_cooldown_ticks > 0 {
                    (f64::from(player.help_cooldown_ticks) * tick_ms / 1000.0).ceil() as u32
                } else {
                    0
                };
                let emote_cooldown_seconds = if player.emote_cooldown_ticks > 0 {
                    (f64::from(player.emote_cooldown_ticks) * tick_ms / 1000.0).ceil() as u32
                } else {
                    0
                };
                MyPlayerSummary {
                    gold: player.gold,
                    troops: player.troops,
                    max_troops: player.max_troops,
                    alive: player.alive,
                    has_spawned: player.has_spawned,
                    team: player.team,
                    leader: player.leader,
                    inbox_count: player.alliance_requests.len()
                        + player.resource_requests.len()
                        + player.help_calls.len(),
                    inbox_signature: player_inbox_signature(player),
                    alliance_inbox_count: player.alliance_requests.len(),
                    alliance_inbox_signature: player_alliance_inbox_signature(player),
                    nuke_available: player.nuke_available,
                    nuke_cooldown_ticks: player.nuke_cooldown_ticks,
                    boats_in_use: player.boats_in_use,
                    boat_capacity: player.boat_capacity,
                    emote_cooldown_seconds,
                    emote_locked: player.emote_locked,
                    help_cooldown_seconds,
                    nuclear_unlocked: app.player_nuclear_unlocked(my_pid),
                }
            });
        *cache = Some((snapshot_tick, my_pid, summary));
        summary
    })
}

fn refresh_web_leaderboard_cache(app: &mut SowApp) {
    let Some(snapshot) = app.sim.current_snapshot.as_ref() else {
        LAST_WEB_TOP_THREE_TICK.with(|tick| tick.set(None));
        app.ui.leaderboard_top_three = [None; 3];
        return;
    };

    let snapshot_tick = snapshot.tick;
    let changed = LAST_WEB_TOP_THREE_TICK.with(|tick| {
        if tick.get() == Some(snapshot_tick) {
            false
        } else {
            tick.set(Some(snapshot_tick));
            true
        }
    });
    if !changed {
        return;
    }

    let mut rankings: Vec<&sow_core::protocol::PlayerSnapshot> = snapshot
        .players
        .iter()
        .filter(|player| player.alive)
        .collect();
    if rankings.len() > 3 {
        rankings.select_nth_unstable_by(2, leaderboard_cmp);
        rankings.truncate(3);
    }
    rankings.sort_unstable_by(leaderboard_cmp);
    app.ui.leaderboard_top_three =
        std::array::from_fn(|index| rankings.get(index).map(|player| player.id));
}

#[inline]
fn leaderboard_cmp(
    a: &&sow_core::protocol::PlayerSnapshot,
    b: &&sow_core::protocol::PlayerSnapshot,
) -> Ordering {
    b.tile_count
        .cmp(&a.tile_count)
        .then_with(|| b.troops.total_cmp(&a.troops))
        .then_with(|| a.id.cmp(&b.id))
}

/// A paused action changes the snapshot without advancing its tick, so every per-tick HUD cache
/// must be dropped or the Inbox keeps the rows it had before the action.
pub(crate) fn invalidate_paused_hud_caches() {
    LAST_HUD_KEY.with(|last| *last.borrow_mut() = None);
    LAST_MY_PLAYER.with(|cache| *cache.borrow_mut() = None);
    LAST_HUD_TICK_SUMMARY.with(|cache| cache.set(None));
    LAST_WEB_INBOX_PAYLOAD.with(|cache| *cache.borrow_mut() = None);
    LAST_PUBLISHED_INBOX.with(|last| last.set(None));
}

pub(crate) fn register_event_loop_wake(proxy: winit::event_loop::EventLoopProxy) {
    EVENT_LOOP_WAKE.with(|wake| *wake.borrow_mut() = Some(proxy));
}

pub(crate) fn wake_event_loop() {
    EVENT_LOOP_WAKE.with(|wake| {
        if let Some(proxy) = wake.borrow().as_ref() {
            proxy.wake_up();
        }
    });
}

pub(crate) fn wake_event_loop_after(delay_ms: u64) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let callback = Closure::once_into_js(wake_event_loop);
    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
        callback.unchecked_ref(),
        delay_ms.min(i32::MAX as u64) as i32,
    );
}

/// Wake the Rust event loop after a browser-side command or async result is queued.
#[wasm_bindgen(js_name = SOW_wake_event_loop)]
pub fn sow_wake_event_loop() {
    wake_event_loop();
}

/// Returns rolling frame and simulation timings (p50/p95/max ms), entity counts, and recent dirty
/// tile update counts for diagnosing late-game performance without console spam.
#[wasm_bindgen(js_name = SOW_perf_report)]
pub fn sow_perf_report() -> String {
    crate::diag::format_perf_report_json()
}

/// Enable or disable rolling performance capture at runtime (active by default in dev / `?diag=1` / `?perf=1`).
#[wasm_bindgen(js_name = SOW_perf_capture)]
pub fn sow_perf_capture(enabled: bool) {
    crate::diag::set_perf_capture(enabled);
}

/// Clear rolling performance rings and top spikes without disabling capture.
#[wasm_bindgen(js_name = SOW_perf_reset)]
pub fn sow_perf_reset() {
    crate::diag::reset_perf_capture();
}

/// Called by the vanilla shell after the WASM module has initialized.
#[wasm_bindgen]
pub fn sow_menu_command(json: String) {
    match serde_json::from_str::<WebMenuCommand>(&json) {
        Ok(command) => {
            COMMANDS.with(|commands| commands.borrow_mut().push_back(command));
            wake_event_loop();
        }
        Err(error) => log::warn!("[WEB MENU] invalid command: {error}"),
    }
}

fn take_commands() -> Vec<WebMenuCommand> {
    COMMANDS.with(|commands| commands.borrow_mut().drain(..).collect())
}

impl SowApp {
    pub(crate) fn process_web_menu_commands(&mut self) {
        for command in take_commands() {
            match command {
                WebMenuCommand::QuickMatch => {
                    crate::store_portals::track_product_event("menu_quick_match");
                    self.request_join(None, false, None, None);
                    if self.join_matchmaking && self.ui.app.main_menu_state.is_waiting {
                        self.quick_match_revision = self.quick_match_revision.wrapping_add(1);
                    }
                }
                WebMenuCommand::QuickMatchFfa => {
                    crate::store_portals::track_product_event("menu_ranked_ffa");
                    self.request_ranked_ffa();
                }
                WebMenuCommand::JoinMatchmaking => {
                    if !self.ui.app.main_menu_state.is_waiting {
                        crate::store_portals::track_product_event("menu_join_attempt");
                        self.request_public_matchmaking();
                    }
                }
                WebMenuCommand::JoinLobby { lobby_id } => {
                    crate::store_portals::track_product_event("menu_join_attempt");
                    self.process_ui_actions(Some(UiAction::JoinLobby(lobby_id)));
                }
                WebMenuCommand::JoinWithPassword { lobby_id, password } => {
                    crate::store_portals::track_product_event("menu_password_join_attempt");
                    self.ui.app.main_menu_state.join_password_input = password;
                    self.ui.app.main_menu_state.join_password_for_lobby = Some(lobby_id);
                    self.process_ui_actions(Some(UiAction::JoinWithPassword(lobby_id)));
                }
                WebMenuCommand::JoinCode { code } => {
                    crate::store_portals::track_product_event("menu_code_join_attempt");
                    self.ui.app.main_menu_state.join_lobby_code = code;
                    self.process_ui_actions(Some(UiAction::JoinWithCode));
                }
                WebMenuCommand::CreateGame {
                    config,
                    is_private,
                    auto_start_when_full,
                    password,
                } => match serde_json::from_value::<sow_core::game_config::GameConfig>(config) {
                    Ok(config) => {
                        crate::store_portals::track_product_event("menu_custom_create");
                        self.process_ui_actions(Some(UiAction::CreateGame {
                            config: Box::new(config),
                            is_private,
                            auto_start_when_full,
                            password,
                        }))
                    }
                    Err(error) => {
                        log::warn!("[WEB MENU] invalid create-game config: {error}");
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("menu.invalid_game_configuration"));
                    }
                },
                WebMenuCommand::StartSinglePlayer { config } => {
                    match serde_json::from_value::<sow_core::game_config::GameConfig>(config) {
                        Ok(config) => {
                            crate::store_portals::track_product_event("menu_single_player_start");
                            self.process_ui_actions(Some(UiAction::StartSinglePlayer(Box::new(
                                config,
                            ))))
                        }
                        Err(error) => {
                            log::warn!("[WEB MENU] invalid single-player config: {error}");
                            self.ui.app.main_menu_state.error_message =
                                Some(crate::ui::UiText::new("menu.invalid_game_configuration"));
                        }
                    }
                }
                WebMenuCommand::StartCampaignEpisode {
                    episode_id,
                    roster,
                    match_config,
                } => {
                    let Some(campaign) = CampaignId::from_episode_id(&episode_id) else {
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("tutorial.unavailable"));
                        continue;
                    };
                    if !campaign.is_unlocked(&self.progress) {
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("menu.campaign_episode_locked"));
                        continue;
                    }
                    crate::store_portals::track_product_event("menu_campaign_start");
                    if self.ui.app.phase != crate::ClientPhase::MainMenu {
                        self.pending_campaign_exit = None;
                        self.reset_game_session();
                    }
                    self.ui.tutorial_marker_player_id = None;
                    self.ui.tutorial_marker_action = None;
                    self.ui.dialog_border_highlight = None;
                    self.ui.observing = false;
                    self.ui.is_spectating = false;
                    self.ui.endgame_cache = None;
                    self.ui.endgame_sequence = None;
                    let from_boot = self.boot_campaign_pending.take().is_some();
                    if let Err(error) =
                        self.start_campaign_episode_from_web(campaign, roster, match_config)
                    {
                        if from_boot {
                            self.finish_boot_to_main_menu();
                        }
                        log::warn!("[WEB MENU] invalid campaign episode: {error}");
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("tutorial.invalid"));
                    }
                }
                WebMenuCommand::RestartCampaignEpisode {
                    episode_id,
                    roster,
                    mut match_config,
                    revive_boost,
                } => {
                    let Some(campaign) = CampaignId::from_episode_id(&episode_id) else {
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("tutorial.unavailable"));
                        continue;
                    };
                    if !campaign.is_unlocked(&self.progress) {
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("menu.campaign_episode_locked"));
                        continue;
                    }
                    if revive_boost && let Some(obj) = match_config.as_object_mut() {
                        obj.insert("revive_boost".to_string(), serde_json::Value::Bool(true));
                    }
                    crate::store_portals::track_product_event("menu_campaign_restart");
                    self.ui.tutorial_marker_player_id = None;
                    self.ui.tutorial_marker_action = None;
                    self.ui.dialog_border_highlight = None;
                    self.ui.observing = false;
                    self.ui.is_spectating = false;
                    self.ui.endgame_cache = None;
                    self.ui.endgame_sequence = None;
                    self.sim.offline_intents.clear();
                    self.boot_campaign_pending = None;
                    if let Err(error) =
                        self.start_campaign_episode_from_web(campaign, roster, match_config)
                    {
                        log::warn!("[WEB MENU] invalid campaign restart: {error}");
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("tutorial.invalid"));
                    }
                }
                WebMenuCommand::ResetConquestStreak => {
                    if self.progress.reset_campaign_streak() {
                        self.save_local_progress();
                    }
                }
                WebMenuCommand::SetTutorialPaused {
                    paused,
                    camera_only,
                    paused_action,
                } => {
                    if self.ui.tutorial_active && self.net.is_offline {
                        self.sim.paused = paused;
                        self.ui.tutorial_camera_only = paused && camera_only;
                        self.ui.tutorial_paused_action = if paused && !camera_only {
                            paused_action
                        } else {
                            None
                        };
                        self.input.tutorial_camera_drag_recorded = false;
                        if paused && !camera_only {
                            self.sim.offline_intents.clear();
                        }
                        if self.ui.tutorial_camera_only {
                            self.clear_placement();
                            self.close_map_context_menu();
                        }
                    }
                }
                WebMenuCommand::SetCampaignUnlocks {
                    campaign_session_id,
                    unlocks,
                } => {
                    if self.ui.tutorial_active
                        && self.net.is_offline
                        && campaign_session_id == self.ui.campaign_session_id
                        && let Some(engine) = self.sim.engine.as_mut()
                        && engine.state.config.tutorial
                    {
                        engine.set_campaign_unlocks(unlocks);
                        // Unlocks change under pause too: the open card must not keep its old locked buttons.
                        self.invalidate_paused_hud_state();
                    }
                }
                WebMenuCommand::SetCampaignAttackPermission {
                    faction_id,
                    can_attack_player,
                } => {
                    if self.ui.tutorial_active
                        && self.net.is_offline
                        && let Some(engine) = self.sim.engine.as_mut()
                        && engine.state.config.tutorial
                        && !engine.set_campaign_attack_permission(&faction_id, can_attack_player)
                    {
                        log::warn!(
                            "[CAMPAIGN] attack permission target is missing or not an enemy: {faction_id}"
                        );
                    }
                }
                WebMenuCommand::HaltCampaignFaction { faction_id } => {
                    if self.ui.tutorial_active
                        && self.net.is_offline
                        && let Some(engine) = self.sim.engine.as_mut()
                        && engine.state.config.tutorial
                        && !engine.halt_campaign_faction(&faction_id)
                    {
                        log::warn!("[CAMPAIGN] halt target is missing: {faction_id}");
                    }
                }
                WebMenuCommand::AnswerCampaignRequest {
                    faction_id,
                    kind,
                    accept,
                    campaign_session_id,
                } => {
                    if !self.ui.tutorial_active
                        || !self.net.is_offline
                        || campaign_session_id != self.ui.campaign_session_id
                    {
                        continue;
                    }
                    let Some(human) = self.sim.my_player_id else {
                        continue;
                    };
                    let actor = self.sim.engine.as_ref().and_then(|engine| {
                        engine
                            .state
                            .config
                            .tutorial
                            .then(|| engine.campaign_player_id(&faction_id))
                            .flatten()
                    });
                    let Some(actor) = actor else {
                        continue;
                    };
                    use sow_core::protocol::GameplayIntent as Intent;
                    let intent = match (kind.as_str(), accept) {
                        ("alliance", true)
                            if self.sim.engine.as_ref().is_some_and(|engine| {
                                engine.has_alliance_proposal(human, actor)
                            }) =>
                        {
                            Intent::AcceptAlliance {
                                target_player: human,
                            }
                        }
                        ("resource", true) => Intent::AcceptResourceRequest {
                            target_player: human,
                        },
                        ("resource", false) => Intent::RejectResourceRequest {
                            target_player: human,
                        },
                        _ => continue,
                    };
                    self.apply_paused_tutorial_intent_as(actor, intent);
                }
                WebMenuCommand::OfferCampaignAlliance {
                    faction_id,
                    campaign_session_id,
                } => {
                    if !self.ui.tutorial_active
                        || !self.net.is_offline
                        || campaign_session_id != self.ui.campaign_session_id
                    {
                        continue;
                    }
                    let Some(human) = self.sim.my_player_id else {
                        continue;
                    };
                    // The faction asks the player; an expired request is asked again.
                    let actor = self.sim.engine.as_mut().and_then(|engine| {
                        let actor = engine.campaign_player_id(&faction_id)?;
                        let allied = engine
                            .state
                            .player(actor)
                            .is_some_and(|player| player.alliances.contains(&human));
                        if !engine.state.config.tutorial || allied {
                            return None;
                        }
                        if engine.has_alliance_proposal(actor, human) {
                            return Some((actor, false));
                        }
                        engine
                            .alliance_request_cooldown_until
                            .remove(&(actor, human));
                        Some((actor, true))
                    });
                    if let Some((actor, should_send)) = actor {
                        if should_send {
                            self.apply_paused_tutorial_intent_as(
                                actor,
                                sow_core::protocol::GameplayIntent::ProposeAlliance {
                                    target_player: human,
                                },
                            );
                        }
                        self.sim.last_synced_hud_key = None;
                    }
                }
                WebMenuCommand::OfferCampaignResourceRequest {
                    faction_id,
                    campaign_session_id,
                } => {
                    if !self.ui.tutorial_active
                        || !self.net.is_offline
                        || campaign_session_id != self.ui.campaign_session_id
                    {
                        continue;
                    }
                    let Some(human) = self.sim.my_player_id else {
                        continue;
                    };
                    // An ally asks the player for gold and troops; a dismissed toast is asked again.
                    let request = self.sim.engine.as_mut().and_then(|engine| {
                        let actor = engine.campaign_player_id(&faction_id)?;
                        let allied = engine
                            .state
                            .player(actor)
                            .is_some_and(|player| player.alliances.contains(&human));
                        if !engine.state.config.tutorial || !allied {
                            return None;
                        }
                        if engine.resource_requests_proposed.iter().any(|req| {
                            req.proposer == actor && req.target == human && !req.is_trade()
                        }) {
                            return Some((actor, None));
                        }
                        let (human_gold, human_troops) = engine
                            .state
                            .player(human)
                            .map_or((0.0, 0.0), |p| (p.gold, p.troops));
                        let gold = (human_gold * 0.15)
                            .floor()
                            .max(100.0)
                            .min(human_gold.max(0.0));
                        let troops = (human_troops * 0.15)
                            .floor()
                            .max(200.0)
                            .min((human_troops - 1.0).max(0.0));
                        if gold <= 0.0 && troops <= 0.0 {
                            return None;
                        }
                        engine
                            .resource_request_cooldown_until
                            .remove(&(actor, human));
                        engine.ai_help_ask_cooldown_until.remove(&actor);
                        engine.help_call_cooldown_until.remove(&actor);
                        engine.ai_recipient_ask_cooldown_until.remove(&human);
                        Some((actor, Some((gold, troops))))
                    });
                    if let Some((actor, new_amounts)) = request {
                        if let Some((gold, troops)) = new_amounts {
                            self.apply_paused_tutorial_intent_as(
                                actor,
                                sow_core::protocol::GameplayIntent::RequestResources {
                                    target_player: human,
                                    gold,
                                    troops,
                                },
                            );
                            // Scripted aid bypasses AI throttling but uses the normal request lifetime.
                            if let Some(engine) = self.sim.engine.as_mut() {
                                let tick = engine.current_tick_u32();
                                if !engine.resource_requests_proposed.iter().any(|req| {
                                    req.proposer == actor && req.target == human && !req.is_trade()
                                }) {
                                    engine.resource_requests_proposed.push(
                                        sow_core::engine::ResourceRequestProposed {
                                            proposer: actor,
                                            target: human,
                                            gold,
                                            troops,
                                            pay_gold: 0.0,
                                            pay_troops: 0.0,
                                            created_tick: tick,
                                        },
                                    );
                                    self.sim.current_snapshot = Some(engine.build_snapshot());
                                    self.invalidate_paused_hud_state();
                                    self.sync_hud_player_state();
                                }
                            }
                        }
                        self.sim.tutorial_observation.campaign_resource_request =
                            self.sim.engine.as_ref().and_then(|engine| {
                                engine
                                    .resource_requests_proposed
                                    .iter()
                                    .find_map(|request| {
                                        (request.proposer == actor
                                            && request.target == human
                                            && !request.is_trade())
                                        .then_some((
                                            request.proposer,
                                            request.target,
                                            request.created_tick,
                                        ))
                                    })
                            });
                    }
                }
                WebMenuCommand::GrantCampaignGold {
                    amount,
                    nuclear_kind,
                    building_kind,
                    upgrade_kind,
                    target_level,
                    price: shown_price,
                    campaign_session_id,
                } => {
                    let dynamic_loan =
                        nuclear_kind.is_some() || building_kind.is_some() || upgrade_kind.is_some();
                    if !self.ui.tutorial_active
                        || !self.net.is_offline
                        || campaign_session_id != self.ui.campaign_session_id
                        || if dynamic_loan {
                            self.ui.tutorial_campaign.episode_id() != "deploy_ffa"
                        } else {
                            !(1.0..=20_000_000.0).contains(&amount)
                        }
                    {
                        continue;
                    }
                    let Some(human) = self.sim.my_player_id else {
                        continue;
                    };
                    let required_gold = if let Some(kind) = nuclear_kind {
                        self.sim
                            .engine
                            .as_ref()
                            .map(|engine| engine.nuclear_price(human, kind))
                    } else if let Some(kind) = building_kind {
                        let placement_cost = self
                            .ui
                            .app
                            .hud_state
                            .building_placement
                            .filter(|placement| placement.kind == kind)
                            .and_then(|placement| {
                                self.building_foundation_quote_at(kind, placement.tile_idx)
                                    .map(|(_, cost)| cost)
                            });
                        Some(
                            placement_cost
                                .unwrap_or(self.ui.app.hud_state.building_costs[kind as usize]),
                        )
                    } else if let Some(kind) = upgrade_kind {
                        let guided = self.sim.tutorial_observation.guide_buildings;
                        self.sim.engine.as_ref().and_then(|engine| {
                            let target = engine
                                .buildings
                                .iter()
                                .filter(|b| b.owner_id == human && b.kind == kind)
                                .filter(|b| target_level.is_none_or(|lvl| b.level < lvl))
                                .max_by_key(|b| {
                                    (
                                        guided.iter().flatten().any(|kept| kept.id == b.id),
                                        !b.under_construction,
                                        b.level,
                                        b.id,
                                    )
                                })?;
                            if let Some(lvl) = target_level {
                                engine
                                    .structure_upgrade_to_quote(target.id, lvl)
                                    .map(|(cost, _, _)| cost)
                            } else {
                                engine
                                    .structure_upgrade_quote(target.id)
                                    .map(|(cost, _)| cost)
                            }
                        })
                    } else {
                        None
                    };
                    // The loan covers what the player's screen asks, even when the engine quotes less.
                    let shown_price = shown_price.filter(|price| price.is_finite() && *price > 0.0);
                    let required_gold = match (required_gold, shown_price) {
                        (Some(quote), Some(shown)) => Some(quote.max(shown)),
                        (None, Some(shown)) if dynamic_loan => Some(shown),
                        (quote, _) => quote,
                    };
                    if dynamic_loan && required_gold.is_none() {
                        continue;
                    }
                    let Some(engine) = self.sim.engine.as_mut() else {
                        continue;
                    };
                    if let Some(player) = engine.state.player_mut(human) {
                        let previous_gold = player.gold;
                        let new_gold = match required_gold {
                            Some(price)
                                if price.is_finite() && price > 0.0 && player.gold < price =>
                            {
                                (price * 1.15).ceil().min(20_000_000.0)
                            }
                            Some(_) => continue,
                            None => (player.gold + amount).min(20_000_000.0),
                        };
                        let lent = (new_gold - previous_gold).max(0.0);
                        player.gold = new_gold;
                        self.ui.app.hud_state.gold = new_gold;
                        if let Some(snapshot) = self.sim.current_snapshot.as_mut()
                            && let Some(snap_player) =
                                snapshot.players.iter_mut().find(|p| p.id == human)
                        {
                            snap_player.gold = new_gold;
                        }
                        if dynamic_loan && lent >= 1.0 {
                            self.ui.campaign_gold_loan_seq =
                                self.ui.campaign_gold_loan_seq.wrapping_add(1);
                            self.ui.campaign_gold_loan_amount = lent;
                        }
                        // The game is often paused here: without this the panel keeps the old gold.
                        self.invalidate_paused_hud_state();
                    }
                }
                WebMenuCommand::RefillCampaignTroops {
                    campaign_session_id,
                } => {
                    if !self.ui.tutorial_active
                        || !self.net.is_offline
                        || campaign_session_id != self.ui.campaign_session_id
                    {
                        continue;
                    }
                    let Some(human) = self.sim.my_player_id else {
                        continue;
                    };
                    let Some(engine) = self.sim.engine.as_mut() else {
                        continue;
                    };
                    let Some(player) = engine.state.player_mut(human) else {
                        continue;
                    };
                    let capacity = player.max_troops;
                    if !capacity.is_finite()
                        || capacity <= 0.0
                        || !player.troops.is_finite()
                        || player.troops >= capacity
                    {
                        continue;
                    }
                    player.credit_troops_capped(capacity - player.troops, capacity);
                    let troops = player.troops;
                    let max_troops = player.max_troops;
                    self.ui.app.hud_state.troops = troops;
                    self.ui.app.hud_state.max_troops = max_troops;
                    if let Some(snapshot) = self.sim.current_snapshot.as_mut()
                        && let Some(snap_player) =
                            snapshot.players.iter_mut().find(|p| p.id == human)
                    {
                        snap_player.troops = troops;
                        snap_player.max_troops = max_troops;
                    }
                    self.invalidate_paused_hud_state();
                }
                WebMenuCommand::ActivateCampaignAssault {
                    attacker_team,
                    attacker_faction_id,
                    target_faction_id,
                    preserve_relation,
                    reinforcement,
                    hold_last_tile,
                } => {
                    if self.ui.tutorial_active && self.net.is_offline {
                        let target_allies = target_faction_id == "player_and_allies";
                        let target_player_id = if target_faction_id == "player" || target_allies {
                            self.sim.my_player_id
                        } else {
                            self.sim.engine.as_ref().and_then(|engine| {
                                engine
                                    .campaign_faction_ids
                                    .iter()
                                    .find_map(|(player_id, id)| {
                                        (id == &target_faction_id).then_some(*player_id)
                                    })
                            })
                        };
                        if let (Some(target_player_id), Some(engine)) =
                            (target_player_id, self.sim.engine.as_mut())
                        {
                            let reinforcement = reinforcement.map(|settings| {
                                (settings.capacity_ratio, settings.interval_seconds)
                            });
                            let attackers = if let Some(faction_id) = attacker_faction_id.as_deref()
                            {
                                if target_allies || reinforcement.is_some() || hold_last_tile {
                                    0
                                } else {
                                    engine.activate_campaign_faction_assault(
                                        faction_id,
                                        target_player_id,
                                        preserve_relation,
                                    )
                                }
                            } else if let Some(team) = attacker_team {
                                engine.activate_campaign_assault(
                                    team,
                                    target_player_id,
                                    preserve_relation,
                                    target_allies,
                                    reinforcement,
                                    hold_last_tile,
                                )
                            } else {
                                0
                            };
                            if attackers > 0 {
                                // The threat scene pauses ticks. Publish the broken pact and emote now.
                                let mut snapshot = engine.build_snapshot();
                                self.apply_snapshot_fx(
                                    &mut snapshot,
                                    self.sim.my_player_id.unwrap_or(0),
                                    &[],
                                );
                                self.sim.current_snapshot = Some(snapshot);
                                self.invalidate_paused_hud_state();
                                self.sync_hud_player_state();
                            } else {
                                log::warn!(
                                    "[CAMPAIGN] assault had no valid scripted attackers or target"
                                );
                            }
                        } else {
                            log::warn!("[CAMPAIGN] assault target not found: {target_faction_id}");
                        }
                    }
                }
                WebMenuCommand::ActivateCampaignNuke {
                    attacker_faction_id,
                    covered,
                } => {
                    if self.ui.tutorial_active && self.net.is_offline {
                        let victim = self.sim.my_player_id;
                        let launched =
                            self.sim
                                .engine
                                .as_mut()
                                .zip(victim)
                                .is_some_and(|(engine, victim)| {
                                    let attacker = engine.campaign_faction_ids.iter().find_map(
                                        |(id, faction)| {
                                            (faction == &attacker_faction_id).then_some(*id)
                                        },
                                    );
                                    attacker.is_some_and(|attacker| {
                                        engine.launch_campaign_nuke(attacker, victim, covered)
                                    })
                                });
                        if !launched {
                            log::warn!("[CAMPAIGN] scripted nuke had no attacker or target");
                        }
                    }
                }
                WebMenuCommand::SetTutorialBuildingGlow { building_id } => {
                    if self.ui.tutorial_building_glow.map(|(id, _)| id) != building_id {
                        self.ui.tutorial_building_glow =
                            building_id.map(|id| (id, web_time::Instant::now()));
                    }
                }
                WebMenuCommand::TutorialTapPing { x, y, style } => {
                    if self.ui.tutorial_active {
                        let sf = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
                        let [world_x, world_y] = self.input.screen_to_world([x * sf, y * sf]);
                        self.ui.click_markers.push(crate::app::ClickMarker {
                            world_x,
                            world_y,
                            origin_world: None,
                            start_time: web_time::Instant::now(),
                            kind: match style.as_str() {
                                "attack" => crate::app::ClickMarkerKind::TroopOrder {
                                    target_owner: u16::MAX,
                                    strength: 1.0,
                                },
                                "move" => crate::app::ClickMarkerKind::WarshipMove,
                                _ => crate::app::ClickMarkerKind::TroopOrder {
                                    target_owner: 0,
                                    strength: 0.0,
                                },
                            },
                        });
                    }
                }
                WebMenuCommand::SetTutorialMarker {
                    player_id,
                    action,
                    focus,
                } => {
                    if self.ui.tutorial_active && self.net.is_offline {
                        if self.sim.tutorial_observation.guide_focus != focus {
                            self.sim.tutorial_observation.guide_focus = focus.clone();
                            self.sim.tutorial_observation.guide_buildings = [None; 2];
                            self.sim.tutorial_observation.guide_build_site_kind = None;
                            self.sim.last_synced_hud_key = None;
                            if focus == "strike_neighbor" {
                                let my_id = self
                                    .sim
                                    .my_player_id
                                    .unwrap_or(self.ui.app.hud_state.my_player_id);
                                if let Some(engine) = self.sim.engine.as_ref() {
                                    self.sim
                                        .tutorial_observation
                                        .select_tutorial_nuke_target(engine, my_id);
                                }
                            } else {
                                self.sim.tutorial_observation.nuke_target_player_id = None;
                            }
                        }
                        self.ui.tutorial_marker_player_id = player_id.filter(|player_id| {
                            self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                                snapshot
                                    .players
                                    .iter()
                                    .any(|player| player.id == *player_id)
                            })
                        });
                        self.ui.tutorial_marker_action =
                            self.ui.tutorial_marker_player_id.and(action);
                    }
                }
                WebMenuCommand::SetDialogBorderHighlight { player_id } => {
                    if self.ui.tutorial_active && self.net.is_offline {
                        self.ui.dialog_border_highlight = player_id
                            .filter(|player_id| {
                                self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                                    snapshot
                                        .players
                                        .iter()
                                        .any(|player| player.id == *player_id)
                                })
                            })
                            .map(|player_id| crate::app::DialogBorderHighlight {
                                player_id,
                                start_time: Instant::now(),
                            });
                    }
                }
                WebMenuCommand::ResolveCampaignDiplomacy {
                    target_player_id,
                    relation,
                    gold_cost,
                } => {
                    if self.ui.tutorial_active
                        && self.net.is_offline
                        && gold_cost.is_finite()
                        && (0.0..=1_000_000.0).contains(&gold_cost)
                        && self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                            snapshot
                                .players
                                .iter()
                                .any(|player| player.id == target_player_id)
                        })
                    {
                        self.send_intent(
                            sow_core::protocol::GameplayIntent::ResolveCampaignDiplomacy {
                                target_player: target_player_id,
                                relation,
                                gold_cost,
                            },
                        );
                    }
                }
                WebMenuCommand::MapMenuAction {
                    session,
                    tile_idx,
                    action,
                } => {
                    log::info!(
                        "[MAP MENU TRACE] command session={session} tile={tile_idx} action={action:?}"
                    );
                    if !self.ui.tutorial_camera_only {
                        self.handle_map_menu_action(session, tile_idx, action);
                    }
                }
                WebMenuCommand::CloseMapContextMenu => self.close_map_context_menu(),
                WebMenuCommand::CompleteCampaignEpisode {
                    episode_id,
                    stay_in_campaign,
                } => {
                    let Some(campaign) = CampaignId::from_episode_id(&episode_id) else {
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("tutorial.unavailable"));
                        continue;
                    };
                    if !self.ui.tutorial_active
                        || !self.net.is_offline
                        || self.ui.tutorial_campaign != campaign
                    {
                        log::warn!(
                            "[WEB MENU] campaign completion rejected outside active episode"
                        );
                        continue;
                    }
                    if !sow_data::campaign::episode_is_published(campaign.episode_id()) {
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("tutorial.unavailable"));
                        continue;
                    }
                    let already_completed = campaign.is_completed(&self.progress);
                    self.record_campaign_completion(campaign);
                    self.pending_campaign_exit = None;
                    if already_completed {
                        self.complete_campaign_replay(campaign.episode_id());
                        if !stay_in_campaign {
                            self.begin_exit_to_main_menu();
                        }
                    } else if self
                        .progress
                        .pending_campaign_completions
                        .contains(campaign.episode_id())
                    {
                        if !stay_in_campaign {
                            self.pending_campaign_exit = Some(campaign.episode_id().to_string());
                        }
                        self.profile_action_retry_at = Some(web_time::Instant::now());
                        self.poll_profile_actions(web_time::Instant::now());
                    } else if !stay_in_campaign {
                        self.begin_exit_to_main_menu();
                    }
                }
                WebMenuCommand::SetLeader { leader_id } => {
                    let value = serde_json::Value::String(leader_id);
                    match serde_json::from_value::<sow_core::player::Leader>(value) {
                        Ok(leader) if leader.is_enabled() => {
                            self.ui
                                .app
                                .main_menu_state
                                .set_selected_leader(leader, true);
                            self.progress.preferred_leader = Some(leader);
                            self.progress.prefer_random_leader = false;
                            self.progress.leader_selection_pending = true;
                            self.save_local_progress();
                            self.persist_leader_selection();
                        }
                        Ok(_) => log::warn!("[WEB MENU] disabled leader selection rejected"),
                        Err(error) => log::warn!("[WEB MENU] invalid leader: {error}"),
                    }
                }
                WebMenuCommand::SetRandomLeader => {
                    self.ui.app.main_menu_state.set_random_leader(true, true);
                    self.progress.prefer_random_leader = true;
                    self.progress.leader_selection_pending = true;
                    self.save_local_progress();
                    self.persist_leader_selection();
                }
                WebMenuCommand::SyncFreeRotation {
                    rotation_period,
                    free_leaders,
                } => {
                    let current_period = sow_data::commerce::current_rotation_period();
                    let mut rotation = free_leaders
                        .iter()
                        .filter_map(|id| sow_data::commerce::leader_from_id(id))
                        .collect::<Vec<_>>();
                    rotation.sort_unstable();
                    rotation.dedup();
                    if rotation_period < current_period
                        || free_leaders.len() != sow_data::commerce::FREE_ROTATION_SIZE
                        || rotation.len() != sow_data::commerce::FREE_ROTATION_SIZE
                        || rotation.iter().any(|leader| leader.always_free())
                    {
                        log::warn!("[WEB MENU] rejected stale or invalid free hero rotation");
                        continue;
                    }
                    let store = &mut self.ui.app.main_menu_state.store_catalog;
                    store.rotation_period = rotation_period;
                    store.free_leaders = rotation
                        .iter()
                        .map(|leader| sow_data::commerce::leader_id(*leader).to_string())
                        .collect();
                    for offer in &mut store.leaders {
                        offer.free_rotation = sow_data::commerce::leader_from_id(&offer.id)
                            .is_some_and(|leader| rotation.contains(&leader));
                        offer.available =
                            offer.permanently_free || offer.owned || offer.free_rotation;
                    }
                }
                WebMenuCommand::UnlockLeader {
                    leader_id,
                    currency,
                    offer_id,
                } => {
                    self.process_ui_actions(Some(UiAction::UnlockLeader {
                        leader_id,
                        currency,
                        offer_id,
                    }));
                }
                WebMenuCommand::UnlockSkin {
                    skin_id,
                    currency,
                    offer_id,
                } => {
                    self.process_ui_actions(Some(UiAction::UnlockSkin {
                        skin_id,
                        currency,
                        offer_id,
                    }));
                }
                WebMenuCommand::UnlockBundle {
                    bundle_id,
                    currency,
                } => {
                    self.process_ui_actions(Some(UiAction::UnlockBundle {
                        bundle_id,
                        currency,
                    }));
                }
                WebMenuCommand::EquipSkin { skin_id } => {
                    self.process_ui_actions(Some(UiAction::EquipSkin(skin_id)));
                }
                WebMenuCommand::PreviewSkin {
                    skin_id,
                    stage,
                    color,
                } => {
                    self.set_skin_preview(skin_id.as_deref(), stage, color);
                }
                WebMenuCommand::SaveDisplayName { name } => {
                    self.process_ui_actions(Some(UiAction::SaveDisplayName(name)));
                }
                WebMenuCommand::AcknowledgeRewardReceipts {
                    account_id,
                    receipt_ids,
                } => {
                    if self.progress_account_id.as_deref() == Some(account_id.as_str()) {
                        self.acknowledge_reward_receipts(receipt_ids);
                    }
                }
                WebMenuCommand::DoubleMatchReward {
                    account_id,
                    match_id,
                } => {
                    if self.progress_account_id.as_deref() == Some(account_id.as_str()) {
                        self.double_match_reward(match_id);
                    }
                }
                WebMenuCommand::ClaimMissionReward {
                    mission_id,
                    doubled_by_ad,
                } => {
                    self.claim_mission_reward(&mission_id, doubled_by_ad);
                }
                WebMenuCommand::ClaimAchievementReward { achievement_id } => {
                    self.claim_achievement_reward(&achievement_id);
                }
                WebMenuCommand::SwapMission {
                    mission_id,
                    ad_funded,
                } => {
                    self.swap_mission(&mission_id, ad_funded);
                }
                WebMenuCommand::SaveMenuGuideProgress {
                    guide_id,
                    completed_steps,
                    current_step,
                    status,
                    selected_leader,
                    menu_tips_disabled,
                } => {
                    self.save_menu_guide_progress(
                        guide_id,
                        completed_steps,
                        current_step,
                        status,
                        selected_leader,
                        menu_tips_disabled,
                    );
                }
                WebMenuCommand::OpenBrowser => {
                    self.process_ui_actions(Some(UiAction::OpenJoinBrowser));
                }
                WebMenuCommand::OpenCreate => {
                    self.process_ui_actions(Some(UiAction::OpenCreateGame));
                }
                WebMenuCommand::CloseOverlay => {
                    self.process_ui_actions(Some(UiAction::CloseOverlay));
                }
                WebMenuCommand::LeaveLobby => {
                    self.process_ui_actions(Some(UiAction::LeaveLobby));
                }
                WebMenuCommand::RetryMapDownload => self.retry_map_download(),
                WebMenuCommand::PrefetchWorldMap => self.prefetch_world_map(),
                WebMenuCommand::PrewarmIntroEpisode {
                    episode_id,
                    roster,
                    match_config,
                } => {
                    if episode_id != sow_data::campaign::INTRO_EPISODE_ID {
                        log::warn!(
                            "[WEB MENU] ignoring prewarm for non-intro episode {episode_id}"
                        );
                        continue;
                    }
                    let Some(campaign) = CampaignId::from_episode_id(&episode_id) else {
                        continue;
                    };
                    if !campaign.is_unlocked(&self.progress) {
                        continue;
                    }
                    if self.intro_draft_prewarm.as_deref() == Some(episode_id.as_str()) {
                        continue;
                    }
                    if self.ui.app.phase != crate::ClientPhase::MainMenu {
                        self.pending_campaign_exit = None;
                        self.reset_game_session();
                    }
                    self.ui.tutorial_marker_player_id = None;
                    self.ui.tutorial_marker_action = None;
                    self.ui.dialog_border_highlight = None;
                    self.ui.observing = false;
                    self.ui.is_spectating = false;
                    self.ui.endgame_cache = None;
                    self.ui.endgame_sequence = None;
                    self.intro_draft_prewarm = Some(episode_id);
                    if let Err(error) =
                        self.start_campaign_episode_from_web(campaign, roster, match_config)
                    {
                        self.intro_draft_prewarm = None;
                        log::warn!("[WEB MENU] invalid intro prewarm episode: {error}");
                    }
                }
                WebMenuCommand::CommitIntroDraftHero {
                    episode_id,
                    player_leader,
                } => {
                    if let Err(error) = self.commit_intro_draft_hero(&episode_id, &player_leader) {
                        log::warn!("[WEB MENU] invalid intro draft commit: {error}");
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("tutorial.invalid"));
                    }
                }
                WebMenuCommand::CancelIntroDraft => {
                    let was_prewarming = self.intro_draft_prewarm.is_some();
                    if was_prewarming {
                        self.reset_game_session();
                    }
                    if self.boot_campaign_pending.take().is_some() {
                        self.finish_boot_to_main_menu();
                    } else if was_prewarming {
                        self.ui.app.splash_state.done = true;
                        self.ui.app.phase = crate::ClientPhase::MainMenu;
                    }
                }
                WebMenuCommand::StartPrivate { lobby_id } => {
                    self.process_ui_actions(Some(UiAction::StartPrivateLobby(lobby_id)));
                }
                WebMenuCommand::KickPlayer {
                    lobby_id,
                    target_player_id,
                } => {
                    self.process_ui_actions(Some(UiAction::KickPlayer {
                        lobby_id,
                        target_player_id,
                    }));
                }
                WebMenuCommand::BanPlayer {
                    lobby_id,
                    target_player_id,
                } => {
                    self.process_ui_actions(Some(UiAction::BanPlayer {
                        lobby_id,
                        target_player_id,
                    }));
                }
                WebMenuCommand::MovePlayerTeam {
                    lobby_id,
                    target_player_id,
                } => {
                    self.process_ui_actions(Some(UiAction::MovePlayerTeam {
                        lobby_id,
                        target_player_id,
                    }));
                }
                WebMenuCommand::RefreshProfile => {
                    self.fetch_cloud_progress();
                }
                WebMenuCommand::SignIn => {
                    crate::store_portals::show_auth_prompt();
                }
                WebMenuCommand::SignOut => {
                    crate::store_portals::sign_out();
                }
                WebMenuCommand::SetMute { value } => {
                    self.ui.app.settings_state.mute_all = value;
                    self.ui.app.settings_state.persist_local();
                }
                WebMenuCommand::SetMusicVolume { value } => {
                    let volume = value.clamp(0.0, 1.0);
                    self.ui.app.settings_state.music_volume = volume;
                    self.ui.app.settings_state.persist_local();
                }
                WebMenuCommand::SetSfxVolume { value } => {
                    let volume = value.clamp(0.0, 1.0);
                    self.ui.app.settings_state.sfx_volume = volume;
                    self.ui.app.settings_state.persist_local();
                }
                WebMenuCommand::SetReducedMotion { value } => {
                    self.ui.app.settings_state.set_reduced_motion(value);
                    self.ui.app.settings_state.persist_local();
                }
                WebMenuCommand::SetGraphicsQuality { value } => {
                    if let Some(quality) = crate::ui::settings::GraphicsQuality::parse(&value) {
                        let old_sf = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
                        self.ui.app.settings_state.set_graphics_quality(quality);
                        self.ui.app.settings_state.persist_local();
                        self.apply_graphics_quality_live(old_sf);
                    }
                }
                WebMenuCommand::SetTerrainRelief { value } => {
                    let old_sf = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
                    self.ui.app.settings_state.set_terrain_relief(value);
                    self.ui.app.settings_state.persist_local();
                    self.apply_graphics_quality_live(old_sf);
                }
                WebMenuCommand::SetAutoPlaceDistricts { value } => {
                    self.ui.app.settings_state.auto_place_districts = value;
                    self.ui.app.settings_state.persist_local();
                }
                WebMenuCommand::SetFreeZoomOut { value } => {
                    self.ui.app.settings_state.free_zoom_out = value;
                    self.ui.app.settings_state.persist_local();
                    self.clamp_camera_to_map();
                }
                WebMenuCommand::SetAttackRatio { ratio } => {
                    self.ui.app.hud_state.attack_ratio = ratio.clamp(0.01, 1.0);
                }
                WebMenuCommand::SpawnTroops => {
                    if let Some(player_id) = self.sim.my_player_id {
                        if let Some(player) = self
                            .sim
                            .current_snapshot
                            .as_ref()
                            .and_then(|s| s.players.iter().find(|p| p.id == player_id))
                        {
                            let (cap_x, cap_y) =
                                (player.centroid_x as u32, player.centroid_y as u32);
                            self.send_intent(sow_core::protocol::GameplayIntent::Spawn {
                                x: cap_x,
                                y: cap_y,
                            });
                        }
                    }
                }
                WebMenuCommand::SelectBuilding { kind } => {
                    if !self.ui.tutorial_camera_only {
                        self.select_building_kind(kind);
                    }
                }
                WebMenuCommand::SelectDistrict { kind, city_id } => {
                    if !self.ui.tutorial_camera_only {
                        self.select_district_kind(kind, city_id);
                    }
                }
                // Every upgrade order closes the panel, so the map shows it happen.
                WebMenuCommand::UpgradeBuilding { building_id } => {
                    if self.upgrade_building_by_id(building_id) {
                        self.close_map_context_menu();
                    }
                }
                WebMenuCommand::UpgradeBuildingMax { building_id } => {
                    if self.upgrade_building_max_by_id(building_id) {
                        self.close_map_context_menu();
                    }
                }
                WebMenuCommand::UpgradeCityAllMax { city_id } => {
                    if self.upgrade_all(Some(city_id)) {
                        self.close_map_context_menu();
                    }
                }
                WebMenuCommand::UpgradeAllMaxGlobal => {
                    if self.upgrade_all(None) {
                        self.close_map_context_menu();
                    }
                }
                WebMenuCommand::SelectNextCity { reverse } => {
                    if !self.ui.tutorial_camera_only {
                        self.select_next_city(reverse);
                    }
                }
                WebMenuCommand::ChooseEraCard { era, slot } => {
                    if let Some(era) = sow_core::era::Era::from_key(&era)
                        && !self.ui.observing
                        && !self.ui.is_spectating
                    {
                        if self.sim.paused
                            && self.ui.tutorial_active
                            && self.net.is_offline
                            && let (Some(my_pid), Some(engine)) =
                                (self.sim.my_player_id, self.sim.engine.as_mut())
                        {
                            engine.apply_choose_era_card(my_pid, era, slot);
                        } else {
                            self.send_intent(sow_core::protocol::GameplayIntent::ChooseEraCard {
                                era,
                                slot,
                            });
                        }
                    }
                }
                WebMenuCommand::SwapEraPolicy { era, slot } => {
                    if let Some(era) = sow_core::era::Era::from_key(&era)
                        && !self.ui.observing
                        && !self.ui.is_spectating
                    {
                        self.send_intent(sow_core::protocol::GameplayIntent::SwapEraPolicy {
                            era,
                            slot,
                        });
                    }
                }
                WebMenuCommand::SetEraAutomationPaused { paused } => {
                    if !self.ui.observing && !self.ui.is_spectating {
                        self.send_intent(
                            sow_core::protocol::GameplayIntent::SetEraAutomationPaused { paused },
                        );
                    }
                }
                WebMenuCommand::SetCouncilMask { mask } => {
                    if mask & !sow_core::era::COUNCIL_MASK_BITS == 0
                        && !self.ui.observing
                        && !self.ui.is_spectating
                        && self
                            .sim
                            .engine
                            .as_ref()
                            .is_some_and(sow_core::engine::SowEngine::council_enabled)
                    {
                        if !self.ui.tutorial_active {
                            self.progress.council_mask = Some(mask);
                            self.progress.council_mask_pending = true;
                            self.save_local_progress();
                            self.persist_council_mask();
                        }
                        self.send_intent(sow_core::protocol::GameplayIntent::SetCouncilMask {
                            mask,
                        });
                    }
                }
                WebMenuCommand::ConfirmBuildingPlacement => {
                    if !self.ui.tutorial_camera_only {
                        self.confirm_building_placement();
                    }
                }
                WebMenuCommand::ClearPlacement => {
                    if !self.ui.tutorial_camera_only {
                        let city_id = if self.ui.tutorial_active && self.net.is_offline {
                            self.ui
                                .app
                                .hud_state
                                .building_placement
                                .filter(|placement| !placement.pending)
                                .and_then(|placement| placement.city_id)
                        } else {
                            None
                        };
                        self.clear_placement();
                        if let Some(city_id) = city_id {
                            self.open_city_panel_by_id(city_id);
                        }
                    }
                }
                WebMenuCommand::NudgePlacement { direction } => {
                    if !self.ui.tutorial_camera_only {
                        let dir = match direction.as_str() {
                            "up" => crate::input::placement::PlacementDirection::Up,
                            "right" => crate::input::placement::PlacementDirection::Right,
                            "down" => crate::input::placement::PlacementDirection::Down,
                            "left" => crate::input::placement::PlacementDirection::Left,
                            _ => return,
                        };
                        self.nudge_building_placement(dir);
                    }
                }
                WebMenuCommand::BuildOrUpgradeBuilding { tile_idx, kind } => {
                    if !self.ui.tutorial_camera_only {
                        self.build_or_upgrade_building(tile_idx, kind);
                    }
                }
                WebMenuCommand::BuildingProduction { building_id, kind } => {
                    if !self.ui.tutorial_camera_only {
                        self.queue_building_production(building_id, kind);
                    }
                }
                WebMenuCommand::BuildingProductionMax { building_id, kind } => {
                    if !self.ui.tutorial_camera_only {
                        self.queue_building_production_max(building_id, kind);
                    }
                }
                WebMenuCommand::CancelWarshipQueue { building_id, index } => {
                    if !self.ui.tutorial_camera_only {
                        self.cancel_warship_queue(building_id, index);
                    }
                }
                WebMenuCommand::WarshipOrderMove => {
                    if !self.ui.tutorial_camera_only {
                        self.toggle_warship_move_targeting();
                    }
                }
                WebMenuCommand::WarshipOrderPatrol => {
                    if !self.ui.tutorial_camera_only {
                        self.patrol_selected_warships();
                    }
                }
                WebMenuCommand::WarshipClearSelection => {
                    self.clear_warship_selection();
                }
                WebMenuCommand::SelectNuke { kind } => {
                    if !self.ui.tutorial_camera_only {
                        self.select_nuke_kind(kind.unwrap_or(sow_core::game::NukeKind::AtomBomb));
                    }
                }
                WebMenuCommand::ToggleInbox { open } => {
                    self.ui.app.hud_state.show_alliance_inbox =
                        open.unwrap_or(!self.ui.app.hud_state.show_alliance_inbox);
                }
                WebMenuCommand::AcceptAlliance { target_player_id } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::AcceptAlliance {
                        target_player: target_player_id,
                    });
                }
                WebMenuCommand::RejectAlliance { target_player_id } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::RejectAlliance {
                        target_player: target_player_id,
                    });
                }
                WebMenuCommand::OpenTransfer { target_player_id } => {
                    self.ui.app.hud_state.show_ask_panel = Some(target_player_id);
                    self.ui.app.hud_state.transfer_mode = None;
                    self.ui.app.hud_state.transfer_confirm_pending = false;
                }
                WebMenuCommand::CloseTransfer => {
                    self.ui.app.hud_state.show_ask_panel = None;
                    self.ui.app.hud_state.transfer_confirm_pending = false;
                }
                WebMenuCommand::SendResources {
                    target_player_id,
                    gold,
                    troops,
                } => {
                    let accepted =
                        self.send_intent(sow_core::protocol::GameplayIntent::SendResources {
                            target_player: target_player_id,
                            gold: gold.max(0.0),
                            troops: troops.max(0.0),
                        });
                    if accepted {
                        self.ui.app.hud_state.show_ask_panel = None;
                        self.ui.app.hud_state.transfer_confirm_pending = false;
                    }
                }
                WebMenuCommand::RequestResources {
                    target_player_id,
                    gold,
                    troops,
                } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::RequestResources {
                        target_player: target_player_id,
                        gold: gold.max(0.0),
                        troops: troops.max(0.0),
                    });
                    self.ui.app.hud_state.show_ask_panel = None;
                    self.ui.app.hud_state.transfer_confirm_pending = false;
                }
                WebMenuCommand::OfferTrade {
                    target_player_id,
                    gold,
                    troops,
                    pay_gold,
                    pay_troops,
                } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::OfferTrade {
                        target_player: target_player_id,
                        gold: gold.max(0.0),
                        troops: troops.max(0.0),
                        pay_gold: pay_gold.max(0.0),
                        pay_troops: pay_troops.max(0.0),
                    });
                    self.ui.app.hud_state.show_ask_panel = None;
                    self.ui.app.hud_state.transfer_confirm_pending = false;
                }
                WebMenuCommand::OfferToAllies {
                    gold,
                    troops,
                    pay_gold,
                    pay_troops,
                } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::OfferToAllies {
                        gold: gold.max(0.0),
                        troops: troops.max(0.0),
                        pay_gold: pay_gold.max(0.0),
                        pay_troops: pay_troops.max(0.0),
                    });
                    self.ui.app.hud_state.show_ask_panel = None;
                    self.ui.app.hud_state.transfer_confirm_pending = false;
                }
                WebMenuCommand::AcceptResourceRequest { target_player_id } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::AcceptResourceRequest {
                        target_player: target_player_id,
                    });
                }
                WebMenuCommand::RejectResourceRequest { target_player_id } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::RejectResourceRequest {
                        target_player: target_player_id,
                    });
                }
                WebMenuCommand::AcceptHelpCall { target_player_id } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::AcceptHelpCall {
                        target_player: target_player_id,
                    });
                }
                WebMenuCommand::RejectHelpCall { target_player_id } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::IgnoreHelpCall {
                        target_player: target_player_id,
                    });
                }
                WebMenuCommand::ConfirmBetrayal => {
                    let warning = self.ui.app.hud_state.show_betrayal_warning.or(self
                        .ui
                        .app
                        .hud_state
                        .betrayal_warning_cached);
                    // Only declares it: attacking is the player's next order.
                    if let Some(ally_id) = warning
                        && self.send_intent(sow_core::protocol::GameplayIntent::BreakAlliance {
                            target_player: ally_id,
                        })
                    {
                        self.sfx.play_betrayal(false);
                    }
                    self.ui.app.hud_state.show_betrayal_warning = None;
                    self.ui.app.hud_state.betrayal_warning_cached = None;
                }
                WebMenuCommand::CancelBetrayal => {
                    self.ui.app.hud_state.show_betrayal_warning = None;
                    self.ui.app.hud_state.betrayal_warning_cached = None;
                }
                WebMenuCommand::CancelAttack { attack_id } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::CancelAttack {
                        attack_id,
                    });
                }
                WebMenuCommand::RecallFleet { fleet_id } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::RecallFleet { fleet_id });
                }
                WebMenuCommand::ScuttleFleet { fleet_id } => {
                    self.send_intent(sow_core::protocol::GameplayIntent::ScuttleFleet { fleet_id });
                }
                WebMenuCommand::CounterAttack { target_player_id } => {
                    let counter_attack =
                        self.sim.current_snapshot.as_ref().and_then(|snapshot| {
                            let my_player_id = self.sim.my_player_id?;
                            if target_player_id == 0 || target_player_id == my_player_id {
                                return None;
                            }
                            let me = snapshot
                                .players
                                .iter()
                                .find(|player| player.id == my_player_id)?;
                            let target = snapshot
                                .players
                                .iter()
                                .find(|player| player.id == target_player_id)?;
                            let same_team = me.team.is_some() && me.team == target.team;
                            let team_betrayal_open =
                                sow_core::diplomacy::same_team_betrayal_allows_combat(
                                    self.sim.config.game_mode == "Teams"
                                        && self.sim.engine.as_ref().is_some_and(|engine| {
                                            engine.campaign_unlocks.is_none()
                                        }),
                                    same_team,
                                    me.can_retaliate,
                                    target.can_retaliate,
                                );
                            if same_team && !team_betrayal_open {
                                return None;
                            }
                            let incoming_troops = incoming_combat_troops(
                                snapshot,
                                self.sim.engine.as_ref(),
                                target_player_id,
                                my_player_id,
                            );
                            if !incoming_troops.is_finite() || incoming_troops <= 0.0 {
                                return None;
                            }
                            let troops = selected_counterattack_troops(
                                me.troops,
                                self.ui.app.hud_state.attack_ratio,
                                self.sim.config.attack_cost_neutral,
                            )?;
                            Some((
                                sow_core::protocol::GameplayIntent::Attack(
                                    sow_core::protocol::AttackIntent {
                                        target_owner: target_player_id,
                                        troops: Some(troops),
                                        target_tile: None,
                                    },
                                ),
                                me.alliances.contains(&target_player_id) && !target.can_retaliate,
                            ))
                        });
                    if let Some((intent, allied)) = counter_attack {
                        if allied {
                            self.ui.app.hud_state.show_betrayal_warning = Some(target_player_id);
                        } else if self.send_intent(intent) {
                            self.sfx.play_counter_attack();
                        }
                    }
                }
                WebMenuCommand::ToggleLeaderboard { open } => {
                    self.ui.show_leaderboard = open.unwrap_or(!self.ui.show_leaderboard);
                    if self.ui.show_leaderboard {
                        self.ui.leaderboard_refresh_at = None;
                        self.ui.leaderboard_publish_pending = true;
                        #[cfg(any(feature = "dev", debug_assertions))]
                        {
                            self.ui.show_dev_sidebar = false;
                        }
                    } else {
                        self.ui.leaderboard_publish_pending = false;
                    }
                }
                WebMenuCommand::SetLeaderboardView { view } => {
                    self.ui.leaderboard_view = view;
                    self.ui.leaderboard_publish_pending = true;
                }
                WebMenuCommand::ReturnToMenu { destination } => {
                    self.process_ui_actions(Some(UiAction::ReturnToMenu));
                    self.ui.manual_endgame_stats = None;
                    if let Some(context) = &mut self.menu_return {
                        context.requested_screen = destination.filter(|value| value == "store");
                    }
                    self.save_menu_return_context();
                }
                WebMenuCommand::DismissRankedResult => {
                    let dismissed = self.menu_return.as_mut().is_some_and(|context| {
                        if context.ranked_result.is_some() {
                            context.ranked_result_presented = true;
                            true
                        } else {
                            false
                        }
                    });
                    if dismissed {
                        self.save_menu_return_context();
                    }
                }
                WebMenuCommand::RequestEndgameStats => {
                    let tutorial_active = self.ui.tutorial_active && self.net.is_offline;
                    let stats = if self.ui.app.phase == crate::ClientPhase::Playing
                        && !self.ui.is_spectating
                        && !tutorial_active
                    {
                        let my_pid = self
                            .sim
                            .my_player_id
                            .unwrap_or(self.ui.app.hud_state.my_player_id);
                        endgame_stats_snapshot(self, my_pid)
                    } else {
                        None
                    };
                    self.ui.manual_endgame_stats = stats;
                }
                WebMenuCommand::ClearEndgameStats => {
                    self.ui.manual_endgame_stats = None;
                }
                WebMenuCommand::ContinueObserving => {
                    self.ui.is_spectating = true;
                    self.ui.endgame_cache = None;
                    self.ui.endgame_sequence = None;
                    self.ui.manual_endgame_stats = None;
                    self.ui.viewport_alert = None;
                }
                WebMenuCommand::ZoomIn => {
                    self.process_ui_actions(Some(UiAction::ZoomIn));
                }
                WebMenuCommand::ZoomOut => {
                    self.process_ui_actions(Some(UiAction::ZoomOut));
                }
                WebMenuCommand::CenterCamera => {
                    // Space reaches here from anywhere: a system camera move is not interrupted.
                    if !self.camera_input_locked() {
                        self.process_ui_actions(Some(UiAction::CenterCamera));
                    }
                }
                WebMenuCommand::CenterRadialHome => self.center_radial_home(),
                WebMenuCommand::ToggleDevSidebar => {
                    #[cfg(any(feature = "dev", debug_assertions))]
                    {
                        self.ui.show_dev_sidebar = !self.ui.show_dev_sidebar;
                        if self.ui.show_dev_sidebar {
                            self.ui.show_leaderboard = false;
                        }
                    }
                }
                WebMenuCommand::SetDevConfig { field, value } => {
                    #[cfg(any(feature = "dev", debug_assertions))]
                    {
                        if self.ui.show_dev_sidebar
                            && let Some(value) = decode_dev_config_value(&field, &value)
                        {
                            crate::theme::dev_config::DevConfig::update(|config| {
                                config.assign(&field, value);
                            });
                        }
                    }
                    #[cfg(not(any(feature = "dev", debug_assertions)))]
                    let _ = (field, value);
                }
                WebMenuCommand::SetDevVfxPreview {
                    target,
                    phase,
                    paused,
                    repeat,
                } => {
                    #[cfg(any(feature = "dev", debug_assertions))]
                    {
                        if self.ui.show_dev_sidebar {
                            let now = Instant::now();
                            let duration = crate::theme::dev_config::DevConfig::with(|config| {
                                self.ui.dev_vfx_preview.duration(config)
                            });
                            self.ui.dev_vfx_preview.advance(now, duration);
                            if let Some(target) = target {
                                self.ui.dev_vfx_preview.set_target(target, now);
                            }
                            if let Some(phase) = phase {
                                self.ui.dev_vfx_preview.set_phase(phase, now);
                            }
                            if let Some(repeat) = repeat {
                                self.ui.dev_vfx_preview.repeat = repeat;
                            }
                            if let Some(paused) = paused {
                                self.ui.dev_vfx_preview.set_paused(paused, now);
                            }
                        }
                    }
                    #[cfg(not(any(feature = "dev", debug_assertions)))]
                    let _ = (target, phase, paused, repeat);
                }
                WebMenuCommand::ReplayDevVfxPreview =>
                {
                    #[cfg(any(feature = "dev", debug_assertions))]
                    if self.ui.show_dev_sidebar {
                        self.ui.dev_vfx_preview.replay(Instant::now());
                    }
                }
                WebMenuCommand::DevVfxAll { on } => {
                    #[cfg(any(feature = "dev", debug_assertions))]
                    {
                        crate::theme::dev_config::DevConfig::update(|config| {
                            config.vfx_conquer = on;
                            config.vfx_border_breathe = on;
                            config.vfx_energy_flow = on;
                            config.vfx_heartbeat = on;
                            config.fog_of_war = on;
                            config.vfx_ambient_grade = on;
                            config.vfx_screen_vignette = on;
                            config.vfx_holo_grid = on;
                            config.vfx_movers = on;
                            config.vfx_tutorial_highlight = on;
                            config.vfx_mover_trails = on;
                            config.vfx_click_markers = on;
                            config.vfx_attack_badges = on;
                            config.vfx_world_buildings = on;
                            config.vfx_bot_avatars = on;
                            config.vfx_nameplate_names = on;
                            config.vfx_nameplate_troops = on;
                            for param in sow_render::shader_params::PARAMS.iter().filter(|param| {
                                param.kind == sow_render::shader_params::ParamKind::Bool
                            }) {
                                config
                                    .assign(param.id, [if on { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0]);
                            }
                        });
                    }
                    #[cfg(not(any(feature = "dev", debug_assertions)))]
                    let _ = on;
                }
                WebMenuCommand::DevVfxGroup { group, on } => {
                    #[cfg(any(feature = "dev", debug_assertions))]
                    crate::theme::dev_config::DevConfig::update(|config| {
                        config.set_switch_group(&group, on);
                    });
                    #[cfg(not(any(feature = "dev", debug_assertions)))]
                    let _ = (group, on);
                }
                WebMenuCommand::ResetDevConfig { section, field } => {
                    #[cfg(any(feature = "dev", debug_assertions))]
                    {
                        if let Some(field) = field
                            .filter(|field| sow_render::shader_params::definition(field).is_some())
                        {
                            crate::theme::dev_config::DevConfig::update(|config| {
                                config.reset_field(&field);
                            });
                        } else if let Some(section) =
                            section.filter(|section| !section.is_empty() && section != "all")
                        {
                            crate::theme::dev_config::DevConfig::update(|config| {
                                config.reset_section(&section);
                            });
                        } else {
                            crate::theme::dev_config::DevConfig::set(
                                crate::theme::dev_config::DevConfig::default(),
                            );
                        }
                    }
                    #[cfg(not(any(feature = "dev", debug_assertions)))]
                    let _ = (section, field);
                }
                WebMenuCommand::SetShowDevTools { value } => {
                    self.ui.app.settings_state.show_dev_tools = value;
                    self.ui.app.settings_state.persist_local();
                    if !value {
                        self.ui.show_dev_sidebar = false;
                    }
                }
                WebMenuCommand::SetShowFpsPing { value } => {
                    self.ui.app.settings_state.show_fps_ping = value;
                    self.ui.app.settings_state.persist_local();
                }
                WebMenuCommand::SetShowMatchClock { value } => {
                    self.ui.app.settings_state.show_match_clock = value;
                    self.ui.app.settings_state.persist_local();
                }
                WebMenuCommand::SetHaptics { value } => {
                    self.ui.app.settings_state.haptics = value;
                    self.ui.app.settings_state.persist_local();
                }
                WebMenuCommand::SetCampaignAvatarExpressions {
                    expressions,
                    campaign_session_id,
                } => {
                    if !self.ui.tutorial_active
                        || !self.net.is_offline
                        || self.ui.campaign_session_id == 0
                        || self.ui.campaign_session_id != campaign_session_id
                        || expressions.len() > 16
                    {
                        continue;
                    }
                    let Some(engine) = self.sim.engine.as_ref() else {
                        continue;
                    };
                    let resolved = expressions
                        .into_iter()
                        .filter_map(|(faction, expression)| {
                            let id = if faction == "player" {
                                self.sim.my_player_id
                            } else {
                                engine.campaign_player_id(&faction)
                            };
                            id.map(|id| (id, expression))
                        })
                        .collect();
                    self.ui.nameplates.set_campaign_base_expressions(resolved);
                }
                WebMenuCommand::TutorialEmote {
                    kind,
                    pinned,
                    faction_id,
                    token,
                    campaign_session_id,
                    message,
                } => {
                    let has_scripted_line = token.is_some() || message.is_some();
                    if kind.is_none()
                        && message.is_none()
                        && let Some(token) = token.as_deref()
                    {
                        if !self.net.is_offline {
                            continue;
                        }
                        if let Some((player_id, event_id)) =
                            self.ui.nameplates.clear_campaign_emote_token(token)
                            && let Some(engine) = self.sim.engine.as_mut()
                        {
                            let tick = engine.state.tick;
                            if let Some(player) = engine.state.player_mut(player_id)
                                && player.active_emote.is_some_and(|event| {
                                    event.scripted && event.event_id == event_id
                                })
                            {
                                sow_core::emote::express(player, None, false, true, tick);
                                let mut snapshot = engine.build_snapshot();
                                self.apply_snapshot_fx(
                                    &mut snapshot,
                                    self.sim.my_player_id.unwrap_or(0),
                                    &[],
                                );
                                self.sim.current_snapshot = Some(snapshot);
                            }
                        }
                        continue;
                    }
                    if !self.ui.tutorial_active
                        || !self.net.is_offline
                        || (has_scripted_line
                            && (self.ui.campaign_session_id == 0
                                || campaign_session_id != Some(self.ui.campaign_session_id)))
                        || token.as_ref().is_some_and(|value| value.len() > 192)
                        || message.as_ref().is_some_and(|value| {
                            let trimmed = value.trim();
                            trimmed.is_empty()
                                || trimmed.chars().count() > 160
                                || trimmed.chars().any(char::is_control)
                        })
                        || (message.is_some() && token.is_none())
                        || (token.is_some() && kind.is_some() && message.is_none())
                        || (token.is_some() && kind.is_none() && message.is_some())
                    {
                        continue;
                    }
                    let Some(engine) = self
                        .sim
                        .engine
                        .as_mut()
                        .filter(|engine| engine.state.config.tutorial)
                    else {
                        continue;
                    };
                    let player_id = faction_id
                        .as_deref()
                        .and_then(|id| engine.campaign_player_id(id))
                        .or_else(|| {
                            faction_id
                                .is_none()
                                .then_some(self.sim.my_player_id)
                                .flatten()
                        });
                    let Some(player_id) = player_id else {
                        log::warn!("[CAMPAIGN] emote speaker is missing: {faction_id:?}");
                        continue;
                    };
                    if let Some(token) = token.as_deref()
                        && kind.is_none()
                        && !self.ui.nameplates.campaign_emote_matches(token, player_id)
                    {
                        continue;
                    }
                    let tick = engine.state.tick;
                    let tick_rate_ms = engine.state.config.tick_rate_ms;
                    let Some(player) = engine
                        .state
                        .player_mut(player_id)
                        .filter(|player| player.alive)
                    else {
                        continue;
                    };
                    // A story cleanup can release only a story emote, never the player's manual expression.
                    if kind.is_none() && !player.active_emote.is_some_and(|event| event.scripted) {
                        continue;
                    }
                    if kind.is_some()
                        && self
                            .ui
                            .nameplates
                            .manual_emote_active(player, tick, tick_rate_ms)
                    {
                        continue;
                    }
                    sow_core::emote::express(player, kind, pinned, true, tick);
                    if let (Some(token), Some(message), Some(event)) =
                        (token.as_ref(), message, player.active_emote)
                    {
                        if !self.ui.nameplates.set_campaign_emote(
                            player_id,
                            event.event_id,
                            token.clone(),
                            message,
                        ) {
                            log::warn!("[CAMPAIGN] invalid authored emote line rejected");
                            continue;
                        }
                    } else {
                        self.ui
                            .nameplates
                            .clear_campaign_emote(token.as_deref(), player_id);
                    }
                    // Story commands publish immediately, including while the simulation is paused.
                    let mut snapshot = engine.build_snapshot();
                    self.apply_snapshot_fx(&mut snapshot, self.sim.my_player_id.unwrap_or(0), &[]);
                    self.sim.current_snapshot = Some(snapshot);
                }
                WebMenuCommand::SetCampaignPreDefeatTargets {
                    faction_ids,
                    campaign_session_id,
                } => {
                    if !self.ui.tutorial_active
                        || !self.net.is_offline
                        || self.ui.campaign_session_id == 0
                        || campaign_session_id != self.ui.campaign_session_id
                        || faction_ids.len() > 16
                    {
                        continue;
                    }
                    let mut unique = std::collections::HashSet::new();
                    if faction_ids.iter().any(|id| !unique.insert(id.as_str())) {
                        continue;
                    }
                    let Some(engine) = self
                        .sim
                        .engine
                        .as_mut()
                        .filter(|engine| engine.state.config.tutorial)
                    else {
                        continue;
                    };
                    if faction_ids
                        .iter()
                        .any(|id| engine.campaign_player_id(id).is_none())
                    {
                        log::warn!("[CAMPAIGN] pre-defeat watch references an unknown faction");
                        continue;
                    }
                    engine.set_campaign_pre_defeat_targets(&faction_ids);
                }
                WebMenuCommand::ContinueCampaignPreDefeat {
                    faction_id,
                    campaign_session_id,
                } => {
                    if !self.ui.tutorial_active
                        || !self.net.is_offline
                        || self.ui.campaign_session_id == 0
                        || campaign_session_id != self.ui.campaign_session_id
                    {
                        continue;
                    }
                    let Some(engine) = self
                        .sim
                        .engine
                        .as_mut()
                        .filter(|engine| engine.state.config.tutorial)
                    else {
                        continue;
                    };
                    if !engine.continue_campaign_pre_defeat(&faction_id) {
                        log::warn!(
                            "[CAMPAIGN] ignored pre-defeat continuation without a matching held faction"
                        );
                    }
                }
                WebMenuCommand::ExpressEmote {
                    session,
                    tile_idx,
                    kind,
                } => {
                    let matches_menu = self
                        .input
                        .map_context_menu
                        .is_some_and(|menu| menu.session == session && menu.tile_idx == tile_idx);
                    if matches_menu
                        && self
                            .map_menu_actions(tile_idx)
                            .contains(&crate::input::map_click::MapMenuAction::Emote)
                    {
                        self.send_intent(sow_core::protocol::GameplayIntent::ExpressEmote {
                            kind,
                            pinned: false,
                        });
                    }
                }
                WebMenuCommand::SetEmoteTexts {
                    texts,
                    hero_texts,
                    safe_area,
                } => {
                    self.ui
                        .nameplates
                        .set_emote_texts(texts, hero_texts, safe_area);
                }
                WebMenuCommand::FocusPlayer { player_id } => {
                    let has_land = self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                        snapshot.players.iter().any(|player| {
                            player.id == player_id && player.tile_count > 0 && player.alive
                        })
                    });
                    if has_land
                        && let Some([world_x, world_y]) = self.ui.nameplates.anchor_for(player_id)
                    {
                        self.input.tutorial_camera_focus = false;
                        self.focus_camera_on_world(world_x, world_y, 8.0);
                    }
                }
                WebMenuCommand::LocateTeam { team } => {
                    let target = sow_core::protocol::Team::parse(&team)
                        .and_then(|team_id| self.team_home_tile(team_id));
                    if let Some((tile_x, tile_y)) = target {
                        self.input.tutorial_camera_focus = false;
                        self.focus_camera_on_world(tile_x as f32 + 0.5, tile_y as f32 + 0.5, 10.0);
                    }
                }
                WebMenuCommand::CancelTutorialCameraMove => {
                    if self.ui.tutorial_active && self.net.is_offline {
                        self.input.camera_focus_target = None;
                        self.input.camera_focus_waiting_for_input_release = false;
                        self.input.tutorial_camera_focus = false;
                        if self
                            .input
                            .camera_shot
                            .as_ref()
                            .is_some_and(|shot| !shot.machinima)
                        {
                            self.input.camera_shot = None;
                        }
                        self.input.target_zoom = self.input.camera_zoom;
                    }
                }
                WebMenuCommand::FocusWorld {
                    mut x,
                    mut y,
                    shot,
                    fleet_id,
                    require_owned_fleet,
                    readable,
                    tutorial_zoom,
                } => {
                    let on_map = |x: f32, y: f32| {
                        x.is_finite()
                            && y.is_finite()
                            && x >= 0.0
                            && y >= 0.0
                            && x < self.sim.map_w as f32
                            && y < self.sim.map_h as f32
                    };
                    if !on_map(x, y) || (require_owned_fleet && fleet_id.is_none()) {
                        continue;
                    }
                    if let Some(fleet_id) = fleet_id {
                        let my_id = self.sim.my_player_id.unwrap_or(0);
                        let fleet =
                            self.sim.current_snapshot.as_ref().and_then(|snapshot| {
                                snapshot.fleets.iter().find(|f| f.id == fleet_id)
                            });
                        let visible = fleet.is_some_and(|fleet| {
                            fleet.owner_id == my_id
                                || !crate::theme::dev_config::DevConfig::with(|dev| dev.fog_of_war)
                                || self.sim.fog_visible.contains(fleet.current_tile)
                        });
                        if require_owned_fleet
                            && !fleet.is_some_and(|fleet| {
                                my_id != 0
                                    && fleet.owner_id == my_id
                                    && fleet.unit_type == sow_core::game::UnitType::Warship
                            })
                        {
                            continue;
                        }
                        if visible && let Some(fleet) = fleet {
                            self.ui.mover_scene.highlight_fleet(fleet_id);
                            if self.sim.map_w > 0 {
                                x = (fleet.current_tile % self.sim.map_w) as f32 + 0.5;
                                y = (fleet.current_tile / self.sim.map_w) as f32 + 0.5;
                            }
                        }
                    }
                    if let Some(shot) = shot
                        .filter(|shot| on_map(shot.from_x, shot.from_y) && shot.seconds.is_finite())
                    {
                        let screen = (self.input.screen_w, self.input.screen_h);
                        let map = (self.sim.map_w, self.sim.map_h);
                        let (from, to) = ((shot.from_x, shot.from_y), (x, y));
                        // Keep tutorial camera shots subtle and within the normal camera ceiling.
                        let zoom = self.input.camera_zoom;
                        let zoom_ceiling =
                            crate::camera_zoom_upper_bound(screen.0, screen.1).max(0.01);
                        let ease = |(center, z): ((f32, f32), f32), lo: f32, hi: f32| {
                            let min_zoom = (zoom * lo).min(zoom_ceiling);
                            let max_zoom = (zoom * hi).min(zoom_ceiling).max(min_zoom);
                            (center, z.clamp(min_zoom, max_zoom))
                        };
                        let key = match shot.kind {
                            CameraShotKind::Reveal => ease(
                                crate::campaign::camera_frame(from, to, screen, map, 0.0),
                                0.75,
                                1.0,
                            ),
                            CameraShotKind::Approach => ease(
                                crate::campaign::camera_frame(
                                    to,
                                    to,
                                    screen,
                                    map,
                                    crate::campaign::TUTORIAL_MIN_TILE_CSS,
                                ),
                                1.0,
                                1.1,
                            ),
                            CameraShotKind::TutorialAction => {
                                let (_, opening_zoom) = crate::campaign::tutorial_camera_frame(
                                    self.ui.tutorial_campaign,
                                    &self.sim.config,
                                    screen.0,
                                    screen.1,
                                )
                                .unwrap_or((to, zoom));
                                (to, zoom.min(opening_zoom).max(self.zoom_floor()))
                            }
                            CameraShotKind::Link if readable => {
                                // A build or upgrade target: close enough that districts draw.
                                (to, zoom.max(tutorial_build_zoom(self)))
                            }
                            CameraShotKind::Link => (to, zoom),
                        };
                        let key = if let Some(scale) = tutorial_zoom.filter(|z| {
                            z.is_finite() && self.ui.tutorial_active && self.net.is_offline
                        }) {
                            (key.0, scale.min(zoom_ceiling).max(self.zoom_floor()))
                        } else {
                            key
                        };
                        let mut seconds = shot.seconds.clamp(1.0, 5.0);
                        if !shot.machinima
                            && !shot.swift
                            && self.ui.tutorial_active
                            && self.net.is_offline
                        {
                            let ((world_x, world_y), _) = key;
                            let [x, y] = self.input.world_to_screen([world_x, world_y]);
                            let screens = ((x - screen.0 * 0.5) / screen.0.max(1.0))
                                .hypot((y - screen.1 * 0.5) / screen.1.max(1.0));
                            // Brisk, with more time for long pans to ease in and out.
                            seconds = (seconds * 0.7).max((0.8 + screens * 0.5).min(2.0));
                        }
                        self.start_camera_shot(vec![key], seconds, shot.machinima);
                    } else if readable {
                        // Home's glide, at least at Home's scale.
                        self.input.tutorial_camera_focus = false;
                        self.focus_camera_on_world(x, y, self.input.camera_zoom.max(10.0));
                    } else {
                        let tutorial_focus = self.ui.tutorial_active && self.net.is_offline;
                        self.input.has_snapped_camera_to_spawn = true;
                        self.input.target_zoom = if require_owned_fleet {
                            self.input.camera_zoom.max(10.0)
                        } else {
                            self.input.camera_zoom
                        };
                        self.input.camera_focus_target = Some((x, y));
                        self.input.tutorial_camera_focus = tutorial_focus;
                        self.input.camera_focus_waiting_for_input_release =
                            tutorial_focus && self.input.is_pointer_gesture_active();
                    }
                    // Runs after the camera shot branch: `on_map` borrows `self.sim` until then.
                    if require_owned_fleet && let Some(fleet_id) = fleet_id {
                        // LOCATE also selects the ship, so its move and patrol controls open.
                        self.select_warship_alone(fleet_id);
                    }
                }
            }
        }
    }
}

fn phase_name(phase: crate::ClientPhase) -> &'static str {
    match phase {
        crate::ClientPhase::Splash => "Splash",
        crate::ClientPhase::MainMenu => "MainMenu",
        crate::ClientPhase::Playing => "Playing",
    }
}

fn combat_operations_snapshot_tick(
    snapshot: &sow_core::protocol::SimSnapshot,
    my_player_id: u16,
    engine: Option<&sow_core::engine::SowEngine>,
) -> Option<u64> {
    let has_attack = snapshot.attacks.iter().any(|attack| {
        attack.owner_id == my_player_id
            || (attack.owner_id != my_player_id && attack.target_owner == my_player_id)
    });
    if has_attack {
        return Some(snapshot.tick);
    }
    let has_outgoing_transport = snapshot.fleets.iter().any(|fleet| {
        fleet.unit_type == sow_core::game::UnitType::TransportShip && fleet.owner_id == my_player_id
    });
    if has_outgoing_transport {
        return Some(snapshot.tick);
    }
    let has_incoming_transport = engine.is_some_and(|engine| {
        crate::input::hud_rules::has_incoming_transport(
            my_player_id,
            snapshot
                .fleets
                .iter()
                .filter(|fleet| fleet.unit_type == sow_core::game::UnitType::TransportShip)
                .map(|fleet| fleet.id),
            engine
                .fleets
                .iter()
                .filter(|fleet| fleet.unit_type == sow_core::game::UnitType::TransportShip)
                .map(|fleet| (fleet.id, fleet.owner_id, fleet.target_owner)),
        )
    });
    has_incoming_transport.then_some(snapshot.tick)
}

fn hud_tick_summary(
    snapshot: Option<&sow_core::protocol::SimSnapshot>,
    my_pid: u16,
    engine: Option<&sow_core::engine::SowEngine>,
) -> HudTickSummary {
    let Some(snapshot) = snapshot else {
        return (None, 0, 0, 0, 0);
    };
    let key = (
        snapshot.tick,
        my_pid,
        engine.is_some(),
        snapshot.fleets.len(),
        snapshot.attacks.len(),
    );
    LAST_HUD_TICK_SUMMARY.with(|cache| {
        if let Some((cached_key, summary)) = cache.get()
            && cached_key == key
        {
            return summary;
        }
        let combat_operations_tick = combat_operations_snapshot_tick(snapshot, my_pid, engine);
        let (warship_count, trade_ship_count, transport_ship_count) =
            snapshot
                .fleets
                .iter()
                .fold((0, 0, 0), |(warships, trade_ships, transports), fleet| {
                    if fleet.owner_id != my_pid {
                        return (warships, trade_ships, transports);
                    }
                    match fleet.unit_type {
                        sow_core::game::UnitType::Warship => {
                            (warships + 1, trade_ships, transports)
                        }
                        sow_core::game::UnitType::TradeShip if fleet.troops > 0.0 => {
                            (warships, trade_ships + 1, transports)
                        }
                        sow_core::game::UnitType::TransportShip if fleet.troops > 0.0 => {
                            (warships, trade_ships, transports + 1)
                        }
                        _ => (warships, trade_ships, transports),
                    }
                });
        let summary = (
            combat_operations_tick,
            warship_count,
            trade_ship_count,
            transport_ship_count,
            snapshot
                .attacks
                .iter()
                .filter(|attack| attack.owner_id == my_pid || attack.target_owner == my_pid)
                .count() as u32,
        );
        cache.set(Some((key, summary)));
        summary
    })
}

#[inline]
fn quantize_floor_i64(value: f64) -> i64 {
    if !value.is_finite() {
        return 0;
    }
    value.floor().clamp(i64::MIN as f64, i64::MAX as f64) as i64
}

#[inline]
fn quantize_tenths_i64(value: f64) -> (i64, i8) {
    if !value.is_finite() {
        return (0, 0);
    }
    let tenths = (value * 10.0)
        .round()
        .clamp(i64::MIN as f64, i64::MAX as f64) as i64;
    let sign = if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    };
    (tenths, sign)
}

/// The local player's visible Era state. The HUD runs the countdown between publishes.
fn hud_era_key(app: &SowApp, my_pid: u16) -> Option<HudEraKey> {
    let engine = app
        .sim
        .engine
        .as_ref()
        .filter(|engine| engine.council_enabled())?;
    let default = sow_core::era::PlayerEraCards::default();
    let mine = engine.eras.player(my_pid).unwrap_or(&default);
    Some(HudEraKey {
        points: mine.points,
        mask: mine.council_mask(),
        paid: mine.paid,
        slots: mine.slots,
        offer: hud_era_offer(app, engine, my_pid, mine).map(|(offer, _, gold)| {
            (
                offer.opened_tick,
                gold.map(|amount| amount.map(|amount| (amount * 100.0).round() as i64)),
            )
        }),
    })
}

fn hud_era_offer(
    app: &SowApp,
    engine: &sow_core::engine::SowEngine,
    my_pid: u16,
    mine: &sow_core::era::PlayerEraCards,
) -> Option<(
    sow_core::era::EraOffer,
    [sow_core::era::Card; 3],
    [Option<f64>; 3],
)> {
    let (offer, offered) = mine.offer.zip(mine.offered)?;
    let player = engine.state.player(my_pid)?;
    // Spectators and eliminated players keep the badge but never see the cards.
    if !player.alive || app.ui.observing || app.ui.is_spectating {
        return None;
    }
    let tick_rate_ms = f64::from(engine.state.config.tick_rate_ms.max(1.0));
    let gold = offered.map(|card| {
        card.payout()
            .and_then(|payout| payout.gold_amount(player.gold_per_tick, tick_rate_ms))
    });
    Some((offer, offered, gold))
}

/// Builds the Era badge, open offer, and Council automation settings for the HUD.
fn era_payload(app: &SowApp, my_pid: u16) -> serde_json::Value {
    use sow_core::era::{Card, CouncilAttack, CouncilEconomy, Era, OFFER_SECONDS, SAFE_SLOT};
    let Some(engine) = app
        .sim
        .engine
        .as_ref()
        .filter(|engine| engine.council_enabled())
    else {
        return serde_json::Value::Null;
    };
    let default = sow_core::era::PlayerEraCards::default();
    let mine = engine.eras.player(my_pid).unwrap_or(&default);
    let current = mine.era();
    let mask = mine.council_mask();
    let tick_ms = f64::from(app.sim.config.tick_rate_ms.max(1.0));
    // One-time payouts already collected this match; mirrors Card::bit() on the
    // PlayerEraCards::paid bitmask so the shell can mark bundles as claimed.
    let claimed = |card: Card| mine.paid & (1u32 << (card as u8)) != 0;
    let offer = hud_era_offer(app, engine, my_pid, mine).map(|(offer, offered, gold_amounts)| {
        let remaining_ticks = offer.deadline_tick.saturating_sub(engine.state.tick);
        serde_json::json!({
            "id": offer.opened_tick,
            "era": offer.era.key(),
            "index": offer.era as u8,
            "level": offer.level,
            "cards": offered.map(|card| card.key()),
            "once": offered.map(|card| card.payout().is_some()),
            "claimed": offered.map(|card| claimed(card)),
            "gold_amounts": gold_amounts,
            "safe_slot": SAFE_SLOT,
            "remaining_ms": remaining_ticks as f64 * tick_ms,
            "total_ms": OFFER_SECONDS as f64 * 1000.0,
            // The offer's clock is the simulation's; a paused game holds it.
            "paused": app.sim.paused,
        })
    });
    let unlock_eras = serde_json::json!({
        "economy": CouncilEconomy::ALL.map(|option| option.unlock_era() as u8),
        "attack": CouncilAttack::ALL.map(|option| option.unlock_era() as u8),
    });
    let held: Vec<serde_json::Value> = Era::ALL
        .into_iter()
        .zip(mine.slots)
        .filter_map(|(era, card)| {
            Some(serde_json::json!({ "era": era.key(), "card": card?.key() }))
        })
        .collect();
    serde_json::json!({
        "era": current.key(),
        "index": current as u8,
        "cards": held,
        "has_automation": engine.eras.council_active(my_pid),
        "council_mask": mask,
        "council_unlock_eras": unlock_eras,
        "points": mine.points,
        "offer": offer,
    })
}

fn hud_ffa_placement(
    app: &SowApp,
    snapshot: Option<&sow_core::protocol::SimSnapshot>,
    my_pid: u16,
) -> (bool, u16, u16, u16) {
    let ffa_placement_mode = app.sim.config.ranked_ffa || app.sim.config.is_ffa_placement_mode();
    if !ffa_placement_mode {
        return (false, 0, 0, 0);
    }
    let ranked_ffa = app.sim.config.ranked_ffa;
    let (placement, total) = snapshot
        .and_then(|snap| snap.ffa_contender_placement(my_pid, ranked_ffa))
        .map_or((0, 0), |(place, _tied, total)| (place, total));
    let exit_placement = snapshot
        .and_then(|snap| snap.ffa_exit_placement(my_pid, ranked_ffa))
        .map_or(0, |(place, _tied, _total)| place);
    (true, placement, exit_placement, total)
}

fn endgame_active_for_player(
    app: &SowApp,
    snapshot: Option<&sow_core::protocol::SimSnapshot>,
    me: Option<MyPlayerSummary>,
) -> bool {
    !app.ui.is_spectating
        && app.ui.endgame_revealed()
        && snapshot.is_some_and(|snapshot| {
            snapshot.winner.is_some()
                || snapshot.winning_team.is_some()
                || me.is_some_and(|player| !player.alive && player.has_spawned)
        })
}

fn can_player_continue_observing(
    app: &SowApp,
    snapshot: Option<&sow_core::protocol::SimSnapshot>,
    me: Option<MyPlayerSummary>,
    endgame_active: bool,
) -> bool {
    endgame_active
        && !app.sim.config.ranked_1v1
        && snapshot.is_some_and(|snapshot| {
            snapshot.phase == sow_core::game::GamePhase::Playing
                && snapshot.winner.is_none()
                && snapshot.winning_team.is_none()
                && me.is_some_and(|player| !player.alive && player.has_spawned)
        })
}

fn endgame_stats_snapshot(app: &SowApp, player_id: u16) -> Option<[u64; 5]> {
    app.sim
        .engine
        .as_ref()
        .and_then(|engine| engine.state.player(player_id))
        .map(|player| {
            [
                u64::from(player.kills),
                u64::from(player.assists),
                u64::from(player.max_tile_count),
                player.gold_received.to_bits(),
                player.troops_received.to_bits(),
            ]
        })
}

fn match_clock_seconds(app: &SowApp, snapshot: &sow_core::protocol::SimSnapshot) -> Option<u64> {
    let config = &app.sim.config;
    if config.tutorial
        || !app.ui.app.settings_state.show_match_clock
        || matches!(snapshot.phase, sow_core::game::GamePhase::Spawning { .. })
    {
        return None;
    }

    let deployment_ticks = if config.random_spawn {
        0
    } else {
        sow_core::game::deployment_phase_end_tick(config.tick_rate_ms)
    };
    let playing_ticks = snapshot.tick.saturating_sub(deployment_ticks);
    Some((playing_ticks as f64 * f64::from(config.tick_rate_ms) / 1000.0) as u64)
}

fn hud_changed_and_update(app: &SowApp) -> Option<bool> {
    let hud = &app.ui.app.hud_state;
    let tutorial_active = app.ui.tutorial_active && app.net.is_offline;
    let map_menu = app.input.map_context_menu;
    let dev_sidebar_open = app.ui.show_dev_sidebar;
    let dev_preview = dev_sidebar_open.then(|| {
        let preview = &app.ui.dev_vfx_preview;
        (
            preview.target,
            (preview.phase.clamp(0.0, 1.0) * 100.0).round() as u8,
            preview.paused,
            preview.repeat,
            preview.active,
        )
    });
    let snapshot = app.sim.current_snapshot.as_ref();
    let snapshot_tick = snapshot.map(|snapshot| snapshot.tick).unwrap_or(0);
    let my_pid = app.sim.my_player_id.unwrap_or(hud.my_player_id);
    let me = my_player_summary(app, snapshot_tick, my_pid);
    let (
        combat_operations_tick,
        warship_count,
        trade_ship_count,
        transport_ship_count,
        attack_count,
    ) = hud_tick_summary(snapshot, my_pid, app.sim.engine.as_ref());
    let cold_open = hud.building_placement.is_some()
        || hud.show_alliance_inbox
        || hud.show_ask_panel.is_some()
        || hud.show_betrayal_warning.is_some()
        || hud.sync_state.is_some()
        || map_menu.is_some();
    let map_menu_only_open = map_menu.is_some()
        && hud.building_placement.is_none()
        && !hud.show_alliance_inbox
        && hud.show_ask_panel.is_none()
        && hud.show_betrayal_warning.is_none()
        && hud.sync_state.is_none();
    // Keep open building/radial timers fresh at bounded cadence without rebuilding
    // heavy payloads on every simulation tick or camera pan.
    let refresh_ms =
        if map_menu.is_some_and(|menu| menu.view == MapContextMenuView::BuildingDetails) {
            BUILDING_DETAIL_REFRESH_MS
        } else {
            100.0
        };
    let map_menu_refresh_ticks =
        ((refresh_ms / app.sim.config.tick_rate_ms.max(1.0)).ceil() as u64).max(1);
    let map_menu_snapshot_tick = snapshot_tick / map_menu_refresh_ticks;
    let tutorial_refresh_ticks = (((HUD_NUMBERS_REFRESH.as_secs_f32() * 1000.0)
        / app.sim.config.tick_rate_ms.max(1.0))
    .ceil() as u64)
        .max(1);
    let tutorial_event_hash = if tutorial_active {
        use std::hash::{Hash, Hasher};
        let obs = &app.sim.tutorial_observation;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        obs.manual_builds.hash(&mut h);
        obs.manual_attacks.hash(&mut h);
        obs.manual_expansions.hash(&mut h);
        obs.manual_transports.hash(&mut h);
        obs.manual_nukes.len().hash(&mut h);
        obs.alliances_formed.hash(&mut h);
        obs.alliance_requests_submitted.hash(&mut h);
        obs.transport_landings.hash(&mut h);
        obs.boat_sunk.hash(&mut h);
        obs.warship_move_orders.hash(&mut h);
        obs.warship_moves_settled.hash(&mut h);
        obs.warship_patrol_orders.hash(&mut h);
        obs.warship_queues_started.hash(&mut h);
        obs.nuke_queues_started.hash(&mut h);
        obs.nukes_armed.hash(&mut h);
        obs.structure_upgrades.hash(&mut h);
        obs.seen_structures.len().hash(&mut h);
        obs.seen_attacks.len().hash(&mut h);
        obs.seen_fleets.len().hash(&mut h);
        obs.seen_nukes.len().hash(&mut h);
        obs.seen_contacts.len().hash(&mut h);
        obs.seen_defeated.len().hash(&mut h);
        obs.guide_focus.hash(&mut h);
        (obs.nuke_aimed && app.input.active_touches.is_empty()).hash(&mut h);
        app.sim.paused.hash(&mut h);
        snapshot
            .map(|s| {
                (
                    s.buildings.len(),
                    s.fleets.len(),
                    matches!(s.phase, sow_core::game::GamePhase::Spawning { .. }),
                )
            })
            .hash(&mut h);
        h.finish()
    } else {
        0
    };
    let endgame_active = endgame_active_for_player(app, snapshot, me);
    let can_continue_observing = can_player_continue_observing(app, snapshot, me, endgame_active);
    let player_endgame_stats = if endgame_active {
        endgame_stats_snapshot(app, my_pid)
    } else {
        app.ui.manual_endgame_stats
    };
    let inbox_count = me.map(|player| player.inbox_count).unwrap_or(0);
    let alliance_inbox_count = me.map(|player| player.alliance_inbox_count).unwrap_or(0);
    let inbox_signature = me
        .map(|player| {
            if hud.show_alliance_inbox {
                player.inbox_signature
            } else {
                player.alliance_inbox_signature
            }
        })
        .unwrap_or(0);
    let help_cooldown_seconds = me.map(|player| player.help_cooldown_seconds).unwrap_or(0);
    let emote_cooldown_seconds = me.map(|player| player.emote_cooldown_seconds).unwrap_or(0);
    let zoom_floor = app.zoom_floor();
    let zoom_ceiling =
        crate::camera_zoom_upper_bound(app.input.screen_w, app.input.screen_h).max(zoom_floor);
    let zoom = app.input.camera_zoom;
    let (ffa_placement_mode, player_placement, exit_placement, total_contenders) =
        hud_ffa_placement(app, snapshot, my_pid);
    let troops = quantize_floor_i64(hud.troops);
    let max_troops = quantize_floor_i64(hud.max_troops);
    // The idle plate shows compact counts and a 0.1% bar; open panels retain exact values for previews.
    let troops_key = if cold_open {
        (troops, 0)
    } else {
        (
            crate::input::hud_rules::compact_troop_count_key(troops),
            crate::input::hud_rules::troop_bar_tenths_key(troops, max_troops),
        )
    };
    let scalar = HudScalarKey {
        gold: quantize_floor_i64(hud.gold),
        troops: troops_key,
        max_troops: if cold_open {
            max_troops
        } else {
            crate::input::hud_rules::compact_troop_count_key(max_troops)
        },
        troop_rate: quantize_floor_i64(hud.troop_rate),
        gold_rate: quantize_tenths_i64(hud.gold_rate),
        hero_income_rate: quantize_tenths_i64(hud.hero_income_rate),
        attack_ratio: hud.attack_ratio.to_bits(),
        spawn_timer_tenths: hud
            .spawn_timer_secs
            .map(|secs| (secs.max(0.0) * 10.0).round() as i32)
            .unwrap_or(-1),
        has_spawned: me.is_some_and(|player| player.has_spawned),
        selected_building: hud.building_placement,
        district_order_pending: hud.automatic_district_order.is_some(),
        fleet_order: {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            hud.selected_warship_ids.hash(&mut h);
            (h.finish(), hud.warship_move_targeting)
        },
        warship_count,
        trade_ship_count,
        transport_ship_count,
        attack_count,
        selected_nuke: hud
            .selected_nuke_kind
            .map(|kind| kind as u8)
            .unwrap_or(u8::MAX),
        nuclear_unlocked: me.map(|player| player.nuclear_unlocked).unwrap_or_default(),
        building_costs: std::array::from_fn(|index| hud.building_costs[index].to_bits()),
        settings_mute: app.ui.app.settings_state.mute_all,
        settings_music_volume: app.ui.app.settings_state.music_volume.to_bits(),
        settings_sfx_volume: app.ui.app.settings_state.sfx_volume.to_bits(),
        settings_reduced_motion: app.ui.app.settings_state.reduced_motion,
        settings_free_zoom_out: app.ui.app.settings_state.free_zoom_out,
        settings_graphics_quality: app.ui.app.settings_state.graphics_quality,
        settings_graphics_textures_pending: app.graphics_textures_pending(),
        settings_terrain_relief: app.ui.app.settings_state.terrain_relief,
        settings_auto_place_districts: app.ui.app.settings_state.auto_place_districts,
        settings_show_fps_ping: app.ui.app.settings_state.show_fps_ping,
        settings_show_match_clock: app.ui.app.settings_state.show_match_clock,
        settings_haptics: app.ui.app.settings_state.haptics,
        match_clock_seconds: snapshot.and_then(|snapshot| match_clock_seconds(app, snapshot)),
        match_status_second: if app.sim.config.game_mode == "Teams"
            || sow_core::game_config::is_coop_game_mode(&app.sim.config.game_mode)
        {
            (snapshot_tick as f64 * f64::from(app.sim.config.tick_rate_ms) / 1000.0) as u64
        } else {
            0
        },
        settings_show_dev_tools: app.ui.app.settings_state.show_dev_tools,
        leaderboard_open: app.ui.show_leaderboard,
        avatar_revision: app.ui.nameplates.avatar_revision,
        inbox_open: hud.show_alliance_inbox,
        transfer_target: hud.show_ask_panel,
        betrayal_open: hud.show_betrayal_warning.is_some(),
        sync_open: hud.sync_state.is_some(),
        inbox_count,
        inbox_signature,
        alliance_inbox_count,
        help_cooldown_seconds,
        emote_cooldown_seconds,
        emote_locked: me.is_some_and(|player| player.emote_locked),
        era: hud_era_key(app, my_pid),
        notification_revision: hud.notification_revision,
        launch_notice_tick: if hud.hud_notifications.iter().any(|notice| {
            notice.fleet_id.is_some() && notice.spawned_at.elapsed().as_secs_f32() < 3.6
        }) {
            snapshot_tick
        } else {
            0
        },
        is_spectating: app.ui.is_spectating,
        endgame_active,
        can_continue_observing,
        endgame_winner: snapshot.and_then(|snapshot| snapshot.winner),
        endgame_team: snapshot.and_then(|snapshot| snapshot.winning_team),
        ffa_placement_mode,
        ranked_ffa: app.sim.config.ranked_ffa,
        player_placement,
        exit_placement,
        total_contenders,
        player_alive: me.is_some_and(|player| player.alive),
        manual_exit_second: if app.ui.manual_endgame_stats.is_some() {
            (snapshot_tick as f64 * f64::from(app.sim.config.tick_rate_ms) / 1000.0) as u64
        } else {
            0
        },
        player_endgame_stats,
        tutorial_active,
        campaign_session_id: if tutorial_active {
            app.ui.campaign_session_id
        } else {
            0
        },
        campaign_unlock_revision: if tutorial_active {
            app.sim
                .engine
                .as_ref()
                .map_or(0, |engine| engine.campaign_unlock_revision)
        } else {
            0
        },
        at_zoom_floor: zoom.is_finite() && zoom <= zoom_floor + 0.02,
        at_zoom_ceiling: zoom.is_finite() && zoom >= zoom_ceiling - 0.02,
        tutorial_camera_zoom_hundredths: if tutorial_active {
            (app.input.camera_zoom * 100.0).round() as i32
        } else {
            0
        },
        tutorial_target_zoom_hundredths: if tutorial_active {
            (app.input.target_zoom * 100.0).round() as i32
        } else {
            0
        },
        tutorial_marker_player_id: if tutorial_active {
            app.ui.tutorial_marker_player_id
        } else {
            None
        },
        tutorial_marker_action: if tutorial_active {
            app.ui.tutorial_marker_action
        } else {
            None
        },
        tutorial_target_hovered: tutorial_active
            && tutorial_target_under_pointer(
                app,
                app.ui.tutorial_marker_player_id.unwrap_or(my_pid),
            ),
        tutorial_camera_motion_active: tutorial_active
            && (app.input.camera_shot.is_some() || app.input.camera_focus_target.is_some()),
        tutorial_camera_user_interacting: tutorial_active && tutorial_camera_user_interacting(app),
        tutorial_camera_home: tutorial_active && tutorial_camera_is_home(app, my_pid, snapshot),
        tutorial_camera_viewport: tutorial_active.then_some((
            app.input.camera_x.to_bits(),
            app.input.camera_y.to_bits(),
            app.input.screen_w.to_bits(),
            app.input.screen_h.to_bits(),
        )),
        tutorial_event_hash,
        dev_sidebar_open,
        dev_preview,
        snapshot_tick: if cold_open {
            if map_menu_only_open {
                map_menu_snapshot_tick
            } else {
                snapshot_tick
            }
        } else if tutorial_active {
            snapshot_tick / tutorial_refresh_ticks
        } else {
            0
        },
        combat_operations_tick,
        map_menu_view: map_menu.map(|menu| menu.view),
        map_menu_session: map_menu.map(|menu| menu.session).unwrap_or(0),
        map_menu_tile: map_menu.map(|menu| menu.tile_idx).unwrap_or(u32::MAX),
        building_celebration_count: app.ui.building_celebrations.len(),
    };

    let has_combat_operations = combat_operations_tick.is_some();
    LAST_HUD_KEY.with(|last| {
        let mut last = last.borrow_mut();
        let entry = last.get_or_insert_with(LastHudKey::default);
        let (_, new_dev_config) = if dev_sidebar_open {
            dev_config_key(app)
        } else {
            (false, Vec::new())
        };
        let new_emote_tokens = if tutorial_active {
            app.ui.nameplates.campaign_emote_ready_tokens()
        } else {
            Vec::new()
        };
        if entry.scalar.as_ref() == Some(&scalar)
            && entry.dev_config == new_dev_config
            && entry.tutorial_emote_tokens == new_emote_tokens
        {
            return None;
        }
        // Open panels preview exact values, so only the idle HUD is paced.
        let now = Instant::now();
        if !cold_open
            && entry.dev_config == new_dev_config
            && entry
                .scalar
                .is_some_and(|previous| only_numbers_changed(previous, scalar))
            && entry
                .published_at
                .is_some_and(|at| now.duration_since(at) < HUD_NUMBERS_REFRESH)
        {
            return None;
        }
        entry.published_at = Some(now);
        entry.scalar = Some(scalar);
        entry.dev_config = new_dev_config;
        entry.tutorial_emote_tokens = new_emote_tokens;
        Some(has_combat_operations)
    })
}

#[cfg(any(feature = "dev", debug_assertions))]
fn dev_config_key(app: &SowApp) -> (bool, Vec<u32>) {
    if !app.ui.show_dev_sidebar {
        return (false, Vec::new());
    }
    (
        true,
        crate::theme::dev_config::DevConfig::with(|config| config.fingerprint()),
    )
}

#[cfg(not(any(feature = "dev", debug_assertions)))]
fn dev_config_key(_app: &SowApp) -> (bool, Vec<u32>) {
    (false, Vec::new())
}

#[cfg(any(feature = "dev", debug_assertions))]
fn dev_tools_payload(app: &SowApp) -> serde_json::Value {
    let open = app.ui.show_dev_sidebar;
    let mut payload = serde_json::json!({
        "open": open,
    });
    if open {
        use sow_render::shader_params::{self, ParamKind};
        crate::theme::dev_config::DevConfig::with(|config| {
            let defaults = crate::theme::dev_config::DevConfig::default();
            let mut values = serde_json::Map::new();
            let schema = shader_params::PARAMS
                .iter()
                .map(|param| {
                    let value = config.value(param.id);
                    values.insert(param.id.to_owned(), setting_value(param.kind, value));
                    serde_json::json!({
                        "id": param.id,
                        "label": param.label,
                        "section": param.section,
                        "kind": match param.kind {
                            ParamKind::Number => "number",
                            ParamKind::Bool => "bool",
                            ParamKind::Color => "color",
                            ParamKind::Vector => "vector",
                            ParamKind::Select => "select",
                        },
                        "unit": param.unit,
                        "alpha": param.alpha,
                        "min": param.min,
                        "max": param.max,
                        "step": param.step,
                        "default": setting_value(param.kind, defaults.value(param.id)),
                        "options": param.options.iter().map(|option| serde_json::json!({
                            "label": option.label,
                            "value": option.value,
                        })).collect::<Vec<_>>(),
                    })
                })
                .collect::<Vec<_>>();
            payload["config"] = serde_json::Value::Object(values);
            payload["schema"] = serde_json::Value::Array(schema);
            payload["groups"] = shader_params::SECTION_GROUPS
                .iter()
                .map(|(name, sections)| {
                    serde_json::json!({
                        "name": name,
                        "sections": sections.iter().map(|section| serde_json::json!({
                            "name": section,
                            "preview": shader_params::SECTION_PREVIEWS
                                .iter()
                                .find(|(owner, _)| owner == section)
                                .map(|(_, target)| *target),
                        })).collect::<Vec<_>>(),
                    })
                })
                .collect::<Vec<_>>()
                .into();
            payload["perf"] = shader_params::PERF_SWITCHES
                .iter()
                .map(|(name, _)| serde_json::json!({ "name": name, "state": config.switch_group_state(name) }))
                .collect::<Vec<_>>()
                .into();
        });
        let preview = &app.ui.dev_vfx_preview;
        payload["preview"] = serde_json::json!({
            "target": preview.target,
            "phase": preview.phase,
            "paused": preview.paused,
            "repeat": preview.repeat,
            "active": preview.active,
            "playing": preview.playing,
        });
    }
    payload
}

#[cfg(any(feature = "dev", debug_assertions))]
fn setting_value(kind: sow_render::shader_params::ParamKind, value: [f32; 4]) -> serde_json::Value {
    use sow_render::shader_params::ParamKind;
    match kind {
        ParamKind::Bool => serde_json::json!(value[0] != 0.0),
        ParamKind::Number | ParamKind::Select => serde_json::json!(value[0]),
        ParamKind::Color => serde_json::json!(value),
        ParamKind::Vector => serde_json::json!([value[0], value[1], value[2]]),
    }
}

#[cfg(not(any(feature = "dev", debug_assertions)))]
fn dev_tools_payload(_app: &SowApp) -> serde_json::Value {
    serde_json::json!({
        "open": false,
    })
}

fn tutorial_owner_is_attackable(
    owner: u16,
    my_pid: u16,
    me: &sow_core::protocol::PlayerSnapshot,
    players: &[sow_core::protocol::PlayerSnapshot],
) -> bool {
    if owner == 0 {
        return true;
    }
    let Some(other) = players
        .iter()
        .find(|player| player.id == owner && player.alive && player.tile_count > 0)
    else {
        return false;
    };
    let teammate = me.team.is_some() && me.team == other.team;
    let allied = me.alliances.contains(&owner) && !other.can_retaliate;
    owner != my_pid && !teammate && !allied
}

#[derive(Default)]
struct TutorialTargetActionTiles {
    attack: Option<u32>,
    approach: Option<u32>,
    general: Option<u32>,
}

/// Where the neutral expansion tile is aimed. The first tap sits next to home; the five-tap
/// lesson keeps pushing the way the last tap went; the next lesson aims away from it.
#[derive(Clone, Copy)]
enum ExpandAim {
    Home,
    AwayFrom(u32),
    FollowFrom(u32),
}

#[derive(Default)]
struct TutorialBorderActionTiles {
    expand: Option<u32>,
    assault: Option<u32>,
    target: TutorialTargetActionTiles,
}

fn tutorial_action_target(
    tiles: &TutorialTargetActionTiles,
    action: Option<TutorialMarkerAction>,
    attack_ready: bool,
    fallback_expand: Option<u32>,
) -> (Option<u32>, Option<&'static str>) {
    // Free land first; when other players wall the target off, the one in the way is attacked.
    let toward_target = || {
        tiles
            .approach
            .map(|tile| (tile, "expand"))
            .or_else(|| {
                tiles
                    .general
                    .filter(|_| attack_ready)
                    .map(|tile| (tile, "attack_path"))
            })
            .or_else(|| fallback_expand.map(|tile| (tile, "expand")))
    };
    let picked = match action {
        Some(TutorialMarkerAction::Attack) if attack_ready => tiles
            .attack
            .map(|tile| (tile, "attack"))
            .or_else(toward_target),
        Some(_) => toward_target(),
        None => return (tiles.general, None),
    };
    (picked.map(|(tile, _)| tile), picked.map(|(_, mode)| mode))
}

fn tutorial_border_action_tiles(
    owners: &[u16],
    terrain: &[u8],
    map_w: u32,
    map_h: u32,
    border_tiles: &sow_core::bitset::DenseBitSet,
    my_pid: u16,
    target_owner: u16,
    held_victim: u16,
    me: &sow_core::protocol::PlayerSnapshot,
    players: &[sow_core::protocol::PlayerSnapshot],
    expand_aim: ExpandAim,
    camera_center: Option<(i32, i32)>,
    attack_intent: bool,
) -> TutorialBorderActionTiles {
    if map_w == 0 || map_w.checked_mul(map_h).is_none() {
        return TutorialBorderActionTiles::default();
    }
    let (Ok(width), Ok(height)) = (i32::try_from(map_w), i32::try_from(map_h)) else {
        return TutorialBorderActionTiles::default();
    };
    let target = players.iter().find(|player| {
        player.id == target_owner && player.id != my_pid && player.alive && player.tile_count > 0
    });
    let target_is_attackable =
        target.is_some_and(|_| tutorial_owner_is_attackable(target_owner, my_pid, me, players));
    let (goal_x, goal_y) = target
        .map(|target| (target.centroid_x as i32, target.centroid_y as i32))
        .unwrap_or((0, 0));
    // Victory lessons recommend from wherever the player is looking, not from home.
    let (center_x, center_y) =
        camera_center.unwrap_or((me.centroid_x as i32, me.centroid_y as i32));
    // The way the last tap went, measured from the territory's centre.
    let (centroid_x, centroid_y) = (me.centroid_x as i32, me.centroid_y as i32);
    let follow = match expand_aim {
        ExpandAim::FollowFrom(tile) => (
            i64::from(tile % map_w) - i64::from(centroid_x),
            i64::from(tile / map_w) - i64::from(centroid_y),
        ),
        _ => (0, 0),
    };
    let mut expand: Option<(i64, u32)> = None;
    let mut assault_tribe: Option<(i64, u32)> = None;
    let mut assault_hero: Option<(i64, u32)> = None;
    let mut assault_target: Option<(i64, u32)> = None;
    let mut assault_held: Option<(i64, u32)> = None;
    let mut attack = None;
    let mut approach: Option<(i64, u32)> = None;
    let mut general_tribe: Option<(i64, u32)> = None;
    let mut general_hero: Option<(i64, u32)> = None;
    for border_idx in border_tiles.ones() {
        if border_idx / map_w >= map_h || owners.get(border_idx as usize).copied() != Some(my_pid) {
            continue;
        }
        let (col, row) = ((border_idx % map_w) as i32, (border_idx / map_w) as i32);
        for (dc, dr) in crate::input::map_click::LAND_BORDER_NEIGHBORS {
            let (next_col, next_row) = (col + dc, row + dr);
            if next_col < 0 || next_col >= width || next_row < 0 || next_row >= height {
                continue;
            }
            let next = (next_row as u32 * map_w + next_col as u32) as usize;
            let Some(&owner) = owners.get(next) else {
                continue;
            };
            if !terrain.get(next).is_some_and(|value| value & 0x80 != 0) {
                continue;
            }

            if owner == 0 {
                // The first tap sits next to home. The five-tap lesson keeps pushing the way
                // the last tap went; the next lesson aims away from it.
                let distance = match expand_aim {
                    ExpandAim::AwayFrom(tile) => {
                        let dx = i64::from(next_col) - i64::from(tile % map_w);
                        let dy = i64::from(next_row) - i64::from(tile / map_w);
                        -(dx * dx + dy * dy)
                    }
                    ExpandAim::FollowFrom(_) if follow != (0, 0) => {
                        // Furthest along that way, so the tip moves on as each tap lands.
                        let dx = i64::from(next_col - centroid_x);
                        let dy = i64::from(next_row - centroid_y);
                        -(dx * follow.0 + dy * follow.1)
                    }
                    _ => {
                        let dx = i64::from(next_col - center_x);
                        let dy = i64::from(next_row - center_y);
                        dx * dx + dy * dy
                    }
                };
                if expand.is_none_or(|(best_distance, _)| distance < best_distance) {
                    expand = Some((distance, next as u32));
                }
            } else if tutorial_owner_is_attackable(owner, my_pid, me, players) {
                let is_tribe = players.iter().any(|player| {
                    player.id == owner && player.player_type == sow_core::player::PlayerType::Bot
                });
                let dx = i64::from(next_col - center_x);
                let dy = i64::from(next_row - center_y);
                let distance = dx * dx + dy * dy;
                let slot = if owner == held_victim {
                    &mut assault_held
                } else if owner == target_owner {
                    &mut assault_target
                } else if is_tribe {
                    &mut assault_tribe
                } else {
                    &mut assault_hero
                };
                if slot.is_none_or(|(best_distance, _)| distance < best_distance) {
                    *slot = Some((distance, next as u32));
                }
            }

            let Some(target) = target else {
                continue;
            };
            if owner == target.id {
                if target_is_attackable {
                    attack.get_or_insert(next as u32);
                }
                continue;
            }

            let source_dx = i64::from(col - goal_x);
            let source_dy = i64::from(row - goal_y);
            let next_dx = i64::from(next_col - goal_x);
            let next_dy = i64::from(next_row - goal_y);
            let source_distance = source_dx * source_dx + source_dy * source_dy;
            let next_distance = next_dx * next_dx + next_dy * next_dy;
            if next_distance >= source_distance {
                continue;
            }
            if owner == 0 && approach.is_none_or(|(best_distance, _)| next_distance < best_distance)
            {
                approach = Some((next_distance, next as u32));
            }
            // An ally is not attackable yet, but a lesson that asks to attack it still has to
            // clear whoever stands in the way (tribes, rivals); other lessons only cross free land.
            let legal_general = if target_is_attackable || attack_intent {
                tutorial_owner_is_attackable(owner, my_pid, me, players)
            } else {
                owner == 0
            };
            if legal_general {
                let is_tribe = owner != 0
                    && players.iter().any(|player| {
                        player.id == owner
                            && player.player_type == sow_core::player::PlayerType::Bot
                    });
                let slot = if is_tribe {
                    &mut general_tribe
                } else {
                    &mut general_hero
                };
                if slot.is_none_or(|(best_distance, _)| next_distance < best_distance) {
                    *slot = Some((next_distance, next as u32));
                }
            }
        }
    }
    // The held victim first, so the hand never hops to another on its own.
    let assault = assault_held
        .or(assault_target)
        .or(assault_tribe)
        .or(assault_hero);
    let general = general_tribe.or(general_hero);
    TutorialBorderActionTiles {
        expand: expand.map(|(_, tile)| tile),
        assault: assault.map(|(_, tile)| tile),
        target: TutorialTargetActionTiles {
            attack,
            approach: approach.map(|(_, tile)| tile),
            general: attack.or_else(|| general.map(|(_, tile)| tile)),
        },
    }
}

fn tutorial_maritime_target_tile(
    app: &SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    my_pid: u16,
    me: &sow_core::protocol::PlayerSnapshot,
    map_w: u32,
    map_h: u32,
) -> Option<u32> {
    if map_w == 0 || map_h == 0 {
        return None;
    }
    let map_area = map_w.checked_mul(map_h)?;
    let owns_port = snapshot.buildings.iter().any(|building| {
        building.owner_id == my_pid && building.kind == sow_core::game::BuildingKind::Port
    });
    let owned_warships: Vec<(f32, f32)> = snapshot
        .fleets
        .iter()
        .filter(|fleet| {
            fleet.owner_id == my_pid
                && fleet.unit_type == sow_core::game::UnitType::Warship
                && fleet.troops > 0.0
                && fleet.current_tile < map_area
        })
        .map(|fleet| {
            (
                (fleet.current_tile % map_w) as f32 + 0.5,
                (fleet.current_tile / map_w) as f32 + 0.5,
            )
        })
        .collect();
    if owns_port || !owned_warships.is_empty() {
        const WARSHIP_THREAT_RADIUS_SQ: f32 = 90.0 * 90.0;
        let mut best_enemy_ship: Option<(f32, u32)> = None;
        for fleet in snapshot.fleets.iter().filter(|fleet| {
            fleet.owner_id != my_pid
                && fleet.unit_type == sow_core::game::UnitType::Warship
                && fleet.troops > 0.0
                && fleet.current_tile < map_area
                && tutorial_owner_is_attackable(fleet.owner_id, my_pid, me, &snapshot.players)
        }) {
            let fx = (fleet.current_tile % map_w) as f32 + 0.5;
            let fy = (fleet.current_tile / map_w) as f32 + 0.5;
            let home_dist = (fx - me.centroid_x).powi(2) + (fy - me.centroid_y).powi(2);
            let min_ship_dist = owned_warships
                .iter()
                .map(|&(wx, wy)| (fx - wx).powi(2) + (fy - wy).powi(2))
                .min_by(f32::total_cmp)
                .unwrap_or(f32::INFINITY);
            let dist = home_dist.min(min_ship_dist);
            if dist <= WARSHIP_THREAT_RADIUS_SQ
                && best_enemy_ship.is_none_or(|(best_dist, _)| dist < best_dist)
            {
                best_enemy_ship = Some((dist, fleet.current_tile));
            }
        }
        if let Some((_, tile)) = best_enemy_ship {
            return Some(tile);
        }
    }

    let _ = app;
    let mut best_tribe: Option<(f32, u32)> = None;
    let mut best_hero: Option<(f32, u32)> = None;
    for other in snapshot.players.iter().filter(|other| {
        other.id != my_pid
            && other.alive
            && other.tile_count > 0
            && tutorial_owner_is_attackable(other.id, my_pid, me, &snapshot.players)
    }) {
        let tx = other
            .centroid_x
            .floor()
            .clamp(0.0, map_w.saturating_sub(1) as f32) as u32;
        let ty = other
            .centroid_y
            .floor()
            .clamp(0.0, map_h.saturating_sub(1) as f32) as u32;
        let tile = ty * map_w + tx;
        let dist =
            (other.centroid_x - me.centroid_x).powi(2) + (other.centroid_y - me.centroid_y).powi(2);
        let slot = if other.player_type == sow_core::player::PlayerType::Bot {
            &mut best_tribe
        } else {
            &mut best_hero
        };
        if slot.is_none_or(|(best_dist, _)| dist < best_dist) {
            *slot = Some((dist, tile));
        }
    }
    best_tribe.or(best_hero).map(|(_, tile)| tile)
}

fn tutorial_screen_point_visible(point: [f32; 2], width: f32, height: f32) -> bool {
    point[0].is_finite()
        && point[1].is_finite()
        && point[0] >= 0.0
        && point[1] >= 0.0
        && point[0] <= width
        && point[1] <= height
}

fn tutorial_screen_anchor(point: [f32; 2], width: f32, height: f32) -> Option<([f32; 2], bool)> {
    if !point[0].is_finite() || !point[1].is_finite() || width <= 0.0 || height <= 0.0 {
        return None;
    }
    let margin = width.min(height).min(32.0).max(12.0);
    let max_x = (width - margin).max(margin);
    let max_y = (height - margin).max(margin);
    if tutorial_screen_point_visible(point, width, height) {
        return Some((point, false));
    }
    Some((
        [point[0].clamp(margin, max_x), point[1].clamp(margin, max_y)],
        true,
    ))
}

fn tutorial_rank_build_site_candidates(candidates: &mut [(bool, u32, u32, u32)]) {
    candidates.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| b.1.min(b.2).cmp(&a.1.min(a.2)))
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| a.3.cmp(&b.3))
    });
}

/// Each tile's distance to the player's nearest border tile, capped at `max_depth`, searched
/// only inside `bounds` (inclusive), the build-site disc plus that depth, never the whole map.
fn tutorial_border_distance_window(
    map: &sow_core::map::GameMap,
    owners: &[u16],
    terrain: &[u8],
    border_tiles: Option<&sow_core::bitset::DenseBitSet>,
    my_pid: u16,
    (x0, y0, x1, y1): (u32, u32, u32, u32),
    max_depth: u32,
) -> impl Fn(u32) -> u32 {
    let map_w = map.width;
    let width = x1.saturating_sub(x0) + 1;
    let height = y1.saturating_sub(y0) + 1;
    let local = move |col: u32, row: u32| ((row - y0) * width + (col - x0)) as usize;
    let owned_land = |idx: usize| {
        owners.get(idx).copied() == Some(my_pid)
            && terrain.get(idx).copied().unwrap_or(0) & 0x80 != 0
    };
    let mut depths = vec![u32::MAX; (width * height) as usize];
    let mut queue = VecDeque::new();
    if let Some(border_tiles) = border_tiles.filter(|_| max_depth > 0) {
        for row in y0..=y1 {
            for col in x0..=x1 {
                let idx = row * map_w + col;
                if border_tiles.contains(idx) && owned_land(idx as usize) {
                    depths[local(col, row)] = 0;
                    queue.push_back((col, row));
                }
            }
        }
    }
    while let Some((col, row)) = queue.pop_front() {
        let depth = depths[local(col, row)];
        if depth >= max_depth {
            continue;
        }
        map.for_each_neighbor(col, row, |next_col, next_row| {
            if !(x0..=x1).contains(&next_col) || !(y0..=y1).contains(&next_row) {
                return;
            }
            let next = local(next_col, next_row);
            if depths[next] != u32::MAX || !owned_land((next_row * map_w + next_col) as usize) {
                return;
            }
            depths[next] = depth + 1;
            queue.push_back((next_col, next_row));
        });
    }
    move |idx: u32| {
        let (col, row) = (idx % map_w.max(1), idx / map_w.max(1));
        if (x0..=x1).contains(&col) && (y0..=y1).contains(&row) {
            depths[local(col, row)].min(max_depth)
        } else {
            max_depth
        }
    }
}

fn tutorial_visible_build_site_candidate(
    candidates: &[(bool, u32, u32, u32)],
    mut is_visible: impl FnMut(u32) -> bool,
) -> Option<u32> {
    candidates
        .iter()
        .find_map(|&(_, _, _, tile)| is_visible(tile).then_some(tile))
}

fn tutorial_tile_world(tile: Option<u32>, map_w: u32, map_h: u32) -> Option<[f32; 2]> {
    let tile = tile?;
    if map_w == 0 || tile >= map_w.checked_mul(map_h)? {
        return None;
    }
    Some([(tile % map_w) as f32 + 0.5, (tile / map_w) as f32 + 0.5])
}

fn tutorial_project_tile(
    tile: Option<u32>,
    map_w: u32,
    map_h: u32,
    input: &crate::app::InputState,
    sf: f32,
) -> Option<[f32; 2]> {
    let [x, y] = tutorial_tile_world(tile, map_w, map_h)?;
    Some(crate::render::world::overlays::world_to_screen(
        x, y, input, sf,
    ))
}

/// Center of the lesson's strike, in world tiles: where an armed bomb starts aiming on touch.
pub(crate) fn tutorial_strike_world(app: &SowApp) -> Option<[f32; 2]> {
    let target = app.sim.tutorial_observation.nuke_target_player_id?;
    tutorial_tile_world(
        tutorial_strike_tile(app, target),
        app.sim.map_w,
        app.sim.map_h,
    )
}

fn tutorial_strike_tile(app: &SowApp, player_id: u16) -> Option<u32> {
    let engine = app.sim.engine.as_ref()?;
    let map = &engine.state.map;
    if map.width == 0 || map.height == 0 {
        return None;
    }

    // Aim at the center of the densest city group that fits inside an Atom
    // Bomb's full damage radius. This gives the player a useful target even
    // when the rival has built several cities, instead of always picking the
    // single highest-level City.
    let radius = sow_core::game::nuke_outer_radius(1).max(1);
    let radius_sq = u64::from(radius) * u64::from(radius);
    let cities: Vec<_> = engine
        .buildings
        .iter()
        .filter_map(|building| {
            if building.owner_id != player_id
                || building.kind != sow_core::game::BuildingKind::City
                || building.active_level() == 0
                || building.tile_idx >= map.width * map.height
                || map.owner_id(building.tile_idx % map.width, building.tile_idx / map.width)
                    != player_id
            {
                return None;
            }
            Some((
                building.tile_idx,
                building.tile_idx % map.width,
                building.tile_idx / map.width,
                building.active_level(),
            ))
        })
        .collect();

    let cell_size = radius;
    let mut city_cells: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (index, city) in cities.iter().enumerate() {
        city_cells
            .entry((city.1 / cell_size, city.2 / cell_size))
            .or_default()
            .push(index);
    }

    let mut best_cluster: Option<(usize, u64, u8, u32)> = None;
    let mut best_tile = None;
    for city in &cities {
        let (tile, x, y, _) = *city;
        let cell_x = x / cell_size;
        let cell_y = y / cell_size;
        let mut members = Vec::new();
        let mut total_levels = 0u64;
        let mut sum_x = 0u64;
        let mut sum_y = 0u64;

        for dy in -1i64..=1 {
            for dx in -1i64..=1 {
                let cx = i64::from(cell_x) + dx;
                let cy = i64::from(cell_y) + dy;
                if cx < 0 || cy < 0 {
                    continue;
                }
                let Some(bucket) = city_cells.get(&(cx as u32, cy as u32)) else {
                    continue;
                };
                for &member_index in bucket {
                    let member = cities[member_index];
                    let dx = i64::from(member.1) - i64::from(x);
                    let dy = i64::from(member.2) - i64::from(y);
                    if (dx * dx + dy * dy) as u64 > radius_sq {
                        continue;
                    }
                    members.push(member_index);
                    total_levels += u64::from(member.3);
                    sum_x += u64::from(member.1);
                    sum_y += u64::from(member.2);
                }
            }
        }

        let candidate_score = (members.len(), total_levels, city.3, u32::MAX - tile);
        let is_better = best_cluster.is_none_or(|best| {
            candidate_score.0 > best.0
                || (candidate_score.0 == best.0 && candidate_score.1 > best.1)
                || (candidate_score.0 == best.0
                    && candidate_score.1 == best.1
                    && candidate_score.2 > best.2)
                || (candidate_score.0 == best.0
                    && candidate_score.1 == best.1
                    && candidate_score.2 == best.2
                    && candidate_score.3 > best.3)
        });
        if !is_better {
            continue;
        }

        let center_x = sum_x / members.len() as u64;
        let center_y = sum_y / members.len() as u64;
        let representative = members
            .into_iter()
            .min_by(|&a, &b| {
                let a = cities[a];
                let b = cities[b];
                let dist = |city: (u32, u32, u32, u8)| {
                    let dx = i64::from(city.1) - center_x as i64;
                    let dy = i64::from(city.2) - center_y as i64;
                    (dx * dx + dy * dy) as u64
                };
                dist(a)
                    .cmp(&dist(b))
                    .then_with(|| b.3.cmp(&a.3))
                    .then_with(|| a.0.cmp(&b.0))
            })
            .map(|index| cities[index].0);
        best_cluster = Some(candidate_score);
        best_tile = representative;
    }

    best_tile.or_else(|| {
        let player = engine.state.player(player_id)?;
        if player.tile_count == 0 {
            return None;
        }
        let x = (player.sum_x / u64::from(player.tile_count)) as u32;
        let y = (player.sum_y / u64::from(player.tile_count)) as u32;
        if x < map.width && y < map.height && map.owner_id(x, y) == player_id {
            return Some(map.ref_id(x, y) as u32);
        }
        // A crescent or island chain can have its centroid in water or another realm.
        player
            .border_tiles
            .ones()
            .filter(|&tile| {
                tile / map.width < map.height
                    && map.owner_id(tile % map.width, tile / map.width) == player_id
                    && map.terrain[tile as usize].is_land()
            })
            .min_by_key(|&tile| (tile % map.width).abs_diff(x) + (tile / map.width).abs_diff(y))
    })
}

fn tutorial_warship_guide_tiles(app: &SowApp, my_pid: u16) -> (Option<u32>, Option<u32>) {
    let Some(engine) = app.sim.engine.as_ref() else {
        return (None, None);
    };
    let selected = &app.ui.app.hud_state.selected_warship_ids;
    let owned_warships = |fleet: &&sow_core::warp_fleet::WarpFleet| {
        fleet.owner_id == my_pid
            && fleet.unit_type == sow_core::game::UnitType::Warship
            && fleet.troops > 0.0
    };
    let fleet = engine
        .fleets
        .iter()
        .filter(owned_warships)
        .find(|fleet| selected.contains(&fleet.id))
        .or_else(|| engine.fleets.iter().find(owned_warships));
    let Some(fleet) = fleet else {
        return (None, None);
    };
    if app.ui.tutorial_campaign.episode_id() == "deploy_ffa"
        && app.sim.tutorial_observation.guide_focus != "fleet_move"
    {
        return (Some(fleet.current_tile), None);
    }
    let map = &engine.state.map;
    if map.width == 0 || fleet.current_tile >= map.width.saturating_mul(map.height) {
        return (Some(fleet.current_tile), None);
    }
    let (x, y) = (
        fleet.current_tile % map.width,
        fleet.current_tile / map.width,
    );
    let destination = (-1i32..=1)
        .flat_map(|dy| (-1i32..=1).map(move |dx| (dx, dy)))
        .filter(|(dx, dy)| *dx != 0 || *dy != 0)
        .find_map(|(dx, dy)| {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            (map.is_valid_coord(nx, ny)
                && matches!(
                    map.terrain_type(nx as u32, ny as u32),
                    sow_core::map::TerrainType::Water | sow_core::map::TerrainType::Lake
                ))
            .then(|| map.ref_id(nx as u32, ny as u32) as u32)
        });
    (Some(fleet.current_tile), destination)
}

/// Where the warship must go to escort the player's next boat: the water where an enemy ship sank
/// the last one, while the move lesson asks for a destination and this ship can sail there.
fn tutorial_escort_tile(app: &SowApp, ship_tile: u32) -> Option<u32> {
    let observation = &app.sim.tutorial_observation;
    let (_, sunk_tile) = observation.boat_sunk?;
    if observation.guide_focus != "fleet_move" || !app.ui.app.hud_state.warship_move_targeting {
        return None;
    }
    let water = &app.sim.engine.as_ref()?.water;
    let sea = water.component_of(ship_tile);
    (sea != 0 && sea == water.component_of(sunk_tile)).then_some(sunk_tile)
}

/// Up to four on-screen water points the selected warship can sail to in a straight line,
/// or only the point where the player's boat was sunk (see `tutorial_escort_tile`).
fn tutorial_warship_spots(
    app: &SowApp,
    ship_tile: u32,
    viewport_w: f32,
    viewport_h: f32,
    sf: f32,
) -> Vec<serde_json::Value> {
    let Some(map) = app.sim.engine.as_ref().map(|engine| &engine.state.map) else {
        return Vec::new();
    };
    if map.width == 0 || ship_tile >= map.width.saturating_mul(map.height) {
        return Vec::new();
    }
    if let Some([x, y]) =
        tutorial_tile_world(tutorial_escort_tile(app, ship_tile), map.width, map.height)
    {
        return vec![serde_json::json!({ "world_x": x, "world_y": y })];
    }
    let ship = [
        (ship_tile % map.width) as f32 + 0.5,
        (ship_tile / map.width) as f32 + 0.5,
    ];
    let is_water = |[x, y]: [f32; 2]| {
        let (col, row) = (x.floor() as i32, y.floor() as i32);
        map.is_valid_coord(col, row)
            && matches!(
                map.terrain_type(col as u32, row as u32),
                sow_core::map::TerrainType::Water | sow_core::map::TerrainType::Lake
            )
    };
    let open_water_from_ship = |to: [f32; 2]| {
        let (dx, dy) = (to[0] - ship[0], to[1] - ship[1]);
        let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as u32;
        (1..=steps).all(|i| {
            let t = i as f32 / steps as f32;
            is_water([ship[0] + dx * t, ship[1] + dy * t])
        })
    };
    let ship_screen = app.input.world_to_screen(ship).map(|v| v / sf);
    let mut chosen: Vec<[f32; 2]> = vec![ship_screen];
    let mut spots = Vec::new();
    for fy in [0.40f32, 0.54, 0.30, 0.64] {
        for fx in [0.64f32, 0.36, 0.52, 0.76, 0.24] {
            let (sx, sy) = (fx * viewport_w, fy * viewport_h);
            if spots.len() >= 4
                || chosen
                    .iter()
                    .any(|&[cx, cy]| (cx - sx).hypot(cy - sy) < 90.0)
            {
                continue;
            }
            let world = app.input.screen_to_world([sx * sf, sy * sf]);
            if open_water_from_ship(world) {
                chosen.push([sx, sy]);
                spots.push(serde_json::json!({ "world_x": world[0], "world_y": world[1] }));
            }
        }
    }
    spots
}

/// The bomb and SAM lessons take any Camp or Tower whose City lets it reach the level they
/// unlocked. The lesson keeps one: the best at first, then whichever the player opens.
fn tutorial_guide_buildings(
    app: &SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    my_pid: u16,
    map_w: u32,
    focus: &str,
) -> [Option<crate::app::GuideBuilding>; 2] {
    use crate::app::GuideBuilding;
    use sow_core::game::BuildingKind;
    if focus != "nuclear" || map_w == 0 {
        return [None; 2];
    }
    let cities: Vec<_> =
        sow_core::building::city_anchors_from_snapshots(&snapshot.buildings, map_w)
            .into_iter()
            .filter(|city| city.owner_id == my_pid)
            .collect();
    let kept = app.sim.tutorial_observation.guide_buildings;
    let opened = app
        .input
        .map_context_menu
        .filter(|menu| menu.view == MapContextMenuView::BuildingDetails)
        .and_then(|menu| app.owned_building_on_tile(menu.tile_idx))
        .map(|building| building.id);
    [BuildingKind::Tower, BuildingKind::MilitaryCamp].map(|kind| {
        let goal = app.campaign_building_max_level(kind);
        if goal < BuildingKind::STRATEGIC_LEVEL {
            return None;
        }
        // Everything that can reach the goal, ranked: one already rising still counts.
        let able: Vec<_> = snapshot
            .buildings
            .iter()
            .filter(|building| building.owner_id == my_pid && building.kind == kind)
            .filter_map(|building| {
                let cap = sow_core::building::owning_city_for_coord(
                    my_pid,
                    building.tile_idx % map_w,
                    building.tile_idx / map_w,
                    &cities,
                    &app.sim.config,
                )?
                .active_level;
                (cap >= goal).then_some((cap, building))
            })
            .collect();
        let rising = |id: u64| {
            able.iter()
                .any(|(_, building)| building.id == id && building.under_construction)
        };
        let is_able = |id: u64| able.iter().any(|(_, building)| building.id == id);
        let kept = kept
            .into_iter()
            .flatten()
            .find(|kept| kept.kind == kind && is_able(kept.id));
        // The player's own pick keeps the lesson while its order runs.
        if kept.is_some_and(|kept| kept.opened && rising(kept.id)) {
            return kept;
        }
        opened
            .filter(|id| is_able(*id))
            .map(|id| GuideBuilding {
                kind,
                id,
                opened: true,
            })
            .or(kept)
            .or_else(|| {
                able.iter()
                    .max_by_key(|(cap, building)| {
                        (
                            *cap,
                            building.reserved_level(),
                            !building.under_construction,
                            std::cmp::Reverse(building.id),
                        )
                    })
                    .map(|(_, building)| GuideBuilding {
                        kind,
                        id: building.id,
                        opened: false,
                    })
            })
    })
}

fn tutorial_collect_building_anchors(
    snapshot: &sow_core::protocol::SimSnapshot,
    cities: &[sow_core::building::CityAnchor],
    my_pid: u16,
    map_w: u32,
    under_construction: bool,
    guide_buildings: [Option<crate::app::GuideBuilding>; 2],
    cfg: &sow_core::game_config::GameConfig,
) -> Vec<(sow_core::game::BuildingKind, u32, u64, u8, u8, bool)> {
    if map_w == 0 {
        return Vec::new();
    }
    let kinds = sow_core::game::BuildingKind::ALL;
    type Candidate<'a> = (
        (bool, u8, u8, std::cmp::Reverse<u64>),
        &'a sow_core::protocol::BuildingSnapshot,
    );
    let mut best: [Option<Candidate<'_>>; sow_core::game::BuildingKind::ALL.len()] =
        [None; sow_core::game::BuildingKind::ALL.len()];
    for building in snapshot.buildings.iter().filter(|building| {
        building.owner_id == my_pid
            && building.under_construction == under_construction
            && guide_buildings
                .iter()
                .flatten()
                .all(|kept| kept.kind != building.kind || kept.id == building.id)
    }) {
        let Some(slot) = kinds.iter().position(|kind| *kind == building.kind) else {
            continue;
        };
        let (x, y) = (building.tile_idx % map_w, building.tile_idx / map_w);
        // Upgrade lessons rank a district by the level of the City that covers it: that level is
        // its upgrade ceiling, so the lesson lands on the one that can reach the asked level.
        let cap = if matches!(
            building.kind,
            sow_core::game::BuildingKind::MilitaryCamp
                | sow_core::game::BuildingKind::Tower
                | sow_core::game::BuildingKind::Factory
        ) {
            sow_core::building::owning_city_for_coord(my_pid, x, y, cities, cfg)
                .map_or(0, |city| city.active_level)
        } else {
            building.active_level()
        };
        let rank = (
            !building.warship_queue.is_empty(),
            cap,
            building.active_level(),
            std::cmp::Reverse(building.id),
        );
        if best[slot].is_none_or(|(current, _)| rank > current) {
            best[slot] = Some((rank, building));
        }
    }
    kinds
        .iter()
        .zip(best)
        .filter_map(|(kind, best)| {
            let ((queued, cap, level, _), building) = best?;
            let tile_idx = building.tile_idx;
            let footprint = sow_core::building::BuildingFootprint::at(
                *kind,
                tile_idx % map_w,
                tile_idx / map_w,
            );
            let center_tile = (footprint.left + footprint.width as i32 / 2) as u32
                + (footprint.top + footprint.height as i32 / 2) as u32 * map_w;
            Some((*kind, center_tile, building.id, level, cap, queued))
        })
        .collect()
}

fn tutorial_project_building_anchors(
    entries: &[(sow_core::game::BuildingKind, u32, u64, u8, u8, bool)],
    map_w: u32,
    map_h: u32,
    input: &crate::app::InputState,
    sf: f32,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    if map_w == 0 {
        return std::collections::BTreeMap::new();
    }
    let viewport_w = input.screen_w / sf;
    let viewport_h = input.screen_h / sf;
    entries
        .iter()
        .filter_map(|&(kind, center_tile, id, level, cap, queued)| {
            let world_x = (center_tile % map_w) as f32 + 0.5;
            let world_y = (center_tile / map_w) as f32 + 0.5;
            tutorial_project_tile(Some(center_tile), map_w, map_h, input, sf)
                .and_then(|point| tutorial_screen_anchor(point, viewport_w, viewport_h))
                .map(|([x, y], offscreen)| {
                    (
                        kind.as_str().to_string(),
                        serde_json::json!({
                            "x": x,
                            "y": y,
                            "offscreen": offscreen,
                            "world_x": world_x,
                            "world_y": world_y,
                            "id": id,
                            "building_id": id,
                            "level": level,
                            "cap": cap,
                            "queued": queued,
                        }),
                    )
                })
        })
        .collect()
}

/// The latest warship move has settled: every ship reached its target, or the player kept
/// re-ordering and 5 s passed since the last order, or the engine never took the order.
fn tutorial_warship_move_settled(
    app: &mut SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
) -> bool {
    let observation = &mut app.sim.tutorial_observation;
    if observation.warship_move_orders == 0 {
        return false;
    }
    if observation.warship_moves_settled >= observation.warship_move_orders {
        return true;
    }
    let Some((units, target, ordered_at)) = observation.warship_move_last.as_ref() else {
        return false;
    };
    let ships = snapshot
        .fleets
        .iter()
        .filter(|fleet| units.contains(&fleet.id))
        .collect::<Vec<_>>();
    let applied = |fleet: &sow_core::protocol::FleetSnapshot| {
        fleet.warship.as_ref().is_some_and(|warship| {
            warship.mode == sow_core::warp_fleet::WarshipMode::Holding
                && warship.patrol_tile == *target
        })
    };
    let arrived = ships.iter().all(|fleet| {
        fleet.current_tile == *target || (applied(fleet) && fleet.path_cursor >= fleet.path.len())
    });
    let waited = ordered_at.elapsed() >= std::time::Duration::from_secs(5)
        && (observation.warship_move_streak >= 2 || !ships.iter().any(|fleet| applied(fleet)));
    if arrived || waited {
        observation.warship_moves_settled = observation.warship_move_orders;
        observation.warship_move_streak = 0;
    }
    arrived || waited
}

// A tap on a land neighbour attacks by land. Only offer reachable, non-adjacent
// coastal territory whose real sea route takes <= 15s (ideal <= 10s), so the crossing lesson
// never strands the player on a 200-second voyage.
fn tutorial_transport_destination(
    app: &mut SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    my_pid: u16,
) -> Option<u32> {
    const MAX_TUTORIAL_BOAT_ETA_SECS: f64 = 15.0;
    const IDEAL_TUTORIAL_BOAT_ETA_SECS: f64 = 10.0;
    let me = snapshot.players.iter().find(|p| p.id == my_pid)?;
    if me.boats_in_use >= me.boat_capacity {
        return None;
    }
    let Some(engine) = app.sim.engine.as_mut() else {
        return None;
    };
    if engine.state.map.width == 0 || engine.state.map.height == 0 {
        return None;
    }
    // Later boats chase the entity the first boat sailed at, while it lives.
    let sticky_target = app.sim.tutorial_observation.boat_target.filter(|id| {
        *id != 0
            && !me.alliances.contains(id)
            && tutorial_owner_is_attackable(*id, my_pid, me, &snapshot.players)
    });
    if let Some((tick, result)) = app.sim.tutorial_observation.guide_landing
        && snapshot.tick.saturating_sub(tick) < 10
        && result.is_none_or(|tile| {
            let owner = engine
                .state
                .map
                .owner_id(tile % engine.state.map.width, tile / engine.state.map.width);
            owner != 0
                && sticky_target.is_none_or(|target| owner == target)
                && tutorial_owner_is_attackable(owner, my_pid, me, &snapshot.players)
        })
    {
        return result;
    }
    let speed_bonus = sow_core::building::player_boat_speed_bonus(&engine.buildings, my_pid);
    let speed_tiles_per_sec = sow_core::warp_fleet::TRANSPORT_BASE_SPEED_TILES_PER_SECOND
        * (1.0 + speed_bonus / 100.0).max(0.1);
    let max_sea_steps = (speed_tiles_per_sec * MAX_TUTORIAL_BOAT_ETA_SECS)
        .floor()
        .max(1.0) as usize;
    let ideal_sea_steps = (speed_tiles_per_sec * IDEAL_TUTORIAL_BOAT_ETA_SECS)
        .floor()
        .max(1.0) as usize;

    let state = &engine.state;
    let map = &state.map;
    let water = &engine.water;
    let scratch = &mut engine.path_scratch;
    let border = &state.player(my_pid)?.border_tiles;
    let components = sow_core::warp_fleet::player_water_components(map, water, my_pid, border);
    let mut best: Option<(usize, u32)> = None;
    if !components.is_empty() {
        let mut neighbours = std::collections::HashSet::new();
        for tile in border.ones() {
            map.for_each_neighbor(tile % map.width, tile / map.width, |x, y| {
                neighbours.insert(map.owner_id(x, y));
            });
        }
        let center = (me.centroid_y as u32).min(map.height - 1) * map.width
            + (me.centroid_x as u32).min(map.width - 1);
        let mut candidates: Vec<_> = snapshot
            .players
            .iter()
            .filter(|other| {
                other.id != my_pid
                    && other.alive
                    && other.tile_count > 0
                    && match sticky_target {
                        Some(target) => other.id == target,
                        None => {
                            !neighbours.contains(&other.id) && !me.alliances.contains(&other.id)
                        }
                    }
            })
            .collect();
        candidates.sort_by_key(|other| {
            (
                ((me.centroid_x - other.centroid_x).powi(2)
                    + (me.centroid_y - other.centroid_y).powi(2)) as u32,
                other.player_type != sow_core::player::PlayerType::Bot,
                other.id,
            )
        });
        let mut checked = 0usize;
        for other in candidates {
            let Some(other_player) = state.player(other.id) else {
                continue;
            };
            let Some(shore_tile) = sow_core::warp_fleet::closest_target_shore_for_player(
                map,
                water,
                &components,
                other.id,
                &other_player.border_tiles,
                center,
            ) else {
                continue;
            };
            checked += 1;
            if let Ok(route) = sow_core::warp_fleet::resolve_fleet_route(
                map,
                water,
                scratch,
                my_pid,
                (other.id, shore_tile),
                border,
                Some(&other_player.border_tiles),
            ) {
                let steps = route.path.len().saturating_sub(1);
                if (sticky_target.is_some() || steps <= max_sea_steps)
                    && best.is_none_or(|(best_steps, _)| steps < best_steps)
                {
                    best = Some((steps, route.landing_tile));
                    if steps <= ideal_sea_steps {
                        break;
                    }
                }
            }
            if checked >= 12 {
                break;
            }
        }
    }
    let best_tile = best.map(|(_, tile)| tile);
    app.sim.tutorial_observation.guide_landing = Some((snapshot.tick, best_tile));
    best_tile
}

/// Where a new Port can go: the highest finished City with a legal Port site in its own coverage,
/// or, when no City has one, the owned shore tile nearest the player for a new coastal City.
/// While a sunk boat needs an escort, both are measured from the shore that boat left instead.
/// Never conflates an existing Port's owner City with a City that can take another Port.
fn tutorial_port_sites(
    app: &mut SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    my_pid: u16,
) -> (Option<u64>, Option<u32>) {
    let tile_count = snapshot
        .players
        .iter()
        .find(|player| player.id == my_pid)
        .map_or(0, |player| player.tile_count);
    let finished_cities = snapshot
        .buildings
        .iter()
        .filter(|building| {
            building.owner_id == my_pid
                && building.kind == sow_core::game::BuildingKind::City
                && building.active_level() > 0
        })
        .fold((0, 0), |(count, level), building| {
            (count + 1, level.max(building.active_level()))
        });
    if let Some((tick, bcount, tiles, cities, city, coast)) =
        app.sim.tutorial_observation.port_sites
        && snapshot.tick.saturating_sub(tick) < 10
        && bcount == snapshot.buildings.len()
        && tiles == tile_count
        && cities == finished_cities
    {
        return (city, coast);
    }
    let (map_w, map_h) = (app.sim.map_w, app.sim.map_h);
    let (Some(engine), Some(renderer)) = (app.sim.engine.as_ref(), app.gfx.map_renderer.as_ref())
    else {
        return (None, None);
    };
    let map = &engine.state.map;
    let (owners, terrain) = (&renderer.owners, &renderer.terrain);
    let placement_cache = &mut app.ui.building_placement_cache;
    let mut cities = snapshot
        .buildings
        .iter()
        .filter(|building| {
            building.owner_id == my_pid
                && building.kind == sow_core::game::BuildingKind::City
                && building.active_level() > 0
        })
        .collect::<Vec<_>>();
    let escort_shore = app
        .sim
        .tutorial_observation
        .boat_sunk
        .filter(|_| map_w > 0)
        .map(|(shore, _)| (shore % map_w, shore / map_w));
    cities.sort_by_key(|city| {
        let distance = escort_shore.map_or(0, |(x, y)| {
            let dx = u64::from((city.tile_idx % map_w).abs_diff(x));
            let dy = u64::from((city.tile_idx / map_w).abs_diff(y));
            dx * dx + dy * dy
        });
        (distance, std::cmp::Reverse(city.active_level()), city.id)
    });
    let has_city = !cities.is_empty();
    let port_city = cities.into_iter().find(|city| {
        if map_w == 0 {
            return false;
        }
        let (cx, cy) = (city.tile_idx % map_w, city.tile_idx / map_w);
        let radius =
            sow_core::building::city_construction_radius(city.active_level(), &app.sim.config);
        if !sow_core::building::city_has_coastal_water_in_range(map, cx, cy, radius) {
            return false;
        }
        let reach = radius as i32;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let (x, y) = (cx as i32 + dx, cy as i32 + dy);
                if dx * dx + dy * dy > reach * reach
                    || x < 0
                    || y < 0
                    || x >= map_w as i32
                    || y >= map_h as i32
                {
                    continue;
                }
                let idx = y as u32 * map_w + x as u32;
                if owners.get(idx as usize).copied() != Some(my_pid)
                    || !crate::sim::turn::is_sea_shore(map, x as u32, y as u32)
                {
                    continue;
                }
                let query = crate::input::placement::PlacementQuery {
                    kind: sow_core::game::BuildingKind::Port,
                    click_x: x,
                    click_y: y,
                    map_w,
                    map_h,
                    owners,
                    terrain,
                    my_id: my_pid,
                    buildings: &snapshot.buildings,
                    city_id: Some(city.id),
                    config: &app.sim.config,
                };
                if placement_cache.is_legal_site(snapshot.tick, &query, idx) {
                    return true;
                }
            }
        }
        false
    });
    let port_city = port_city.map(|city| city.id);
    // The first City keeps its usual site; the coast matters once Cities exist and none fits.
    let coast = if port_city.is_some() || !has_city {
        None
    } else {
        let me = snapshot.players.iter().find(|player| player.id == my_pid);
        engine
            .state
            .player(my_pid)
            .zip(me)
            .and_then(|(player, me)| {
                player
                    .border_tiles
                    .ones()
                    .filter(|&idx| {
                        map_w > 0
                            && idx / map_w < map_h
                            && owners.get(idx as usize).copied() == Some(my_pid)
                            && crate::sim::turn::is_sea_shore(map, idx % map_w, idx / map_w)
                    })
                    .min_by(|&a, &b| {
                        let (from_x, from_y) = escort_shore
                            .map_or((me.centroid_x, me.centroid_y), |(x, y)| {
                                (x as f32 + 0.5, y as f32 + 0.5)
                            });
                        let distance = |idx: u32| {
                            ((idx % map_w) as f32 + 0.5 - from_x)
                                .hypot((idx / map_w) as f32 + 0.5 - from_y)
                        };
                        distance(a).total_cmp(&distance(b))
                    })
            })
    };
    app.sim.tutorial_observation.port_sites = Some((
        snapshot.tick,
        snapshot.buildings.len(),
        tile_count,
        finished_cities,
        port_city,
        coast,
    ));
    (port_city, coast)
}

/// A new City is going up within reach of the sea. An upgrade of any other City is not one.
fn tutorial_coast_city_building(
    app: &SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    my_pid: u16,
) -> bool {
    let Some(map) = app.sim.engine.as_ref().map(|engine| &engine.state.map) else {
        return false;
    };
    let reach = sow_core::building::city_construction_radius(1, &app.sim.config);
    map.width > 0
        && snapshot.buildings.iter().any(|building| {
            let (cx, cy) = (building.tile_idx % map.width, building.tile_idx / map.width);
            building.owner_id == my_pid
                && building.kind == sow_core::game::BuildingKind::City
                && building.active_level() == 0
                && (cy.saturating_sub(reach)..=(cy + reach).min(map.height - 1)).any(|y| {
                    (cx.saturating_sub(reach)..=(cx + reach).min(map.width - 1)).any(|x| {
                        x.abs_diff(cx).pow(2) + y.abs_diff(cy).pow(2) <= reach * reach
                            && map.owner_id(x, y) == my_pid
                            && crate::sim::turn::is_sea_shore(map, x, y)
                    })
                })
        })
}

/// First tile outside the border on the easiest land way to the sea: free land before tribes,
/// tribes before heroes. `None` when allies or water close every way.
fn tutorial_sea_route_tile(
    map: &sow_core::map::GameMap,
    border_tiles: &sow_core::bitset::DenseBitSet,
    my_pid: u16,
    me: &sow_core::protocol::PlayerSnapshot,
    players: &[sow_core::protocol::PlayerSnapshot],
) -> Option<u32> {
    use std::cmp::Reverse;
    let toll = players
        .iter()
        .filter(|player| tutorial_owner_is_attackable(player.id, my_pid, me, players))
        .map(|player| {
            let tribe = player.player_type == sow_core::player::PlayerType::Bot;
            (player.id, if tribe { 2 } else { 4 })
        })
        .chain(std::iter::once((0, 1)))
        .collect::<std::collections::HashMap<u16, u32>>();
    let step = |x: u32, y: u32| {
        toll.get(&map.owner_id(x, y))
            .filter(|_| map.terrain[map.ref_id(x, y)].is_land())
            .copied()
    };
    let mut best = vec![u32::MAX; map.terrain.len()];
    let mut open = std::collections::BinaryHeap::new();
    for tile in border_tiles.ones() {
        let (x, y) = (tile % map.width, tile / map.width);
        if y >= map.height || map.owner_id(x, y) != my_pid {
            continue;
        }
        map.for_each_neighbor(x, y, |nx, ny| {
            let next = map.ref_id(nx, ny) as u32;
            if let Some(cost) = step(nx, ny)
                && best[next as usize] == u32::MAX
            {
                best[next as usize] = cost;
                open.push(Reverse((cost, next, next)));
            }
        });
    }
    while let Some(Reverse((cost, tile, first))) = open.pop() {
        if best[tile as usize] < cost {
            continue;
        }
        let (x, y) = (tile % map.width, tile / map.width);
        if crate::sim::turn::is_sea_shore(map, x, y) {
            return Some(first);
        }
        map.for_each_neighbor(x, y, |nx, ny| {
            let next = map.ref_id(nx, ny) as u32;
            if let Some(toll) = step(nx, ny)
                && cost + toll < best[next as usize]
            {
                best[next as usize] = cost + toll;
                open.push(Reverse((cost + toll, next, first)));
            }
        });
    }
    None
}

/// Canonical per-district buildability state for tutorial guidance.
/// Uses the same `owning_city_for_coord` and `city_district_kind_limit` rules as placement.
fn tutorial_district_sites(
    snapshot: &sow_core::protocol::SimSnapshot,
    my_pid: u16,
    map_w: u32,
    port_city_id: Option<u64>,
    owned_coast_tile: Option<u32>,
    cfg: &sow_core::game_config::GameConfig,
    city_anchor: &impl Fn(&sow_core::protocol::BuildingSnapshot) -> Option<serde_json::Value>,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    use sow_core::game::BuildingKind;
    let mut out = std::collections::BTreeMap::new();
    if map_w == 0 {
        return out;
    }
    let cities = sow_core::building::city_anchors_from_snapshots(&snapshot.buildings, map_w);
    // A City that is upgrading keeps its finished level, so it still takes districts.
    let mut finished_cities: Vec<_> = snapshot
        .buildings
        .iter()
        .filter(|b| b.owner_id == my_pid && b.kind == BuildingKind::City && b.active_level() > 0)
        .collect();
    finished_cities.sort_by_key(|c| (std::cmp::Reverse(c.active_level()), c.id));
    let has_building_city = snapshot
        .buildings
        .iter()
        .any(|b| b.owner_id == my_pid && b.kind == BuildingKind::City && b.under_construction);

    for kind in BuildingKind::ACTIVE_DISTRICTS {
        let (status, city_value) = if kind == BuildingKind::Port {
            if let Some(id) = port_city_id {
                let anchor = snapshot
                    .buildings
                    .iter()
                    .find(|b| b.id == id)
                    .and_then(city_anchor)
                    .unwrap_or(serde_json::Value::Null);
                ("ready", anchor)
            } else if owned_coast_tile.is_some() {
                ("needs_coast_city", serde_json::Value::Null)
            } else if has_building_city {
                ("city_building", serde_json::Value::Null)
            } else if finished_cities.is_empty() {
                ("no_city", serde_json::Value::Null)
            } else {
                ("no_site", serde_json::Value::Null)
            }
        } else {
            let room_city = finished_cities.iter().copied().find(|city| {
                let limit = sow_core::building::city_district_kind_limit(city.active_level());
                let count = snapshot
                    .buildings
                    .iter()
                    .filter(|d| {
                        d.id != city.id
                            && d.owner_id == my_pid
                            && d.kind == kind
                            && sow_core::building::owning_city_for_coord(
                                my_pid,
                                d.tile_idx % map_w,
                                d.tile_idx / map_w,
                                &cities,
                                cfg,
                            )
                            .is_some_and(|owner| owner.id == city.id)
                    })
                    .count() as u32;
                count < limit
            });
            if let Some(city) = room_city {
                (
                    "ready",
                    city_anchor(city).unwrap_or(serde_json::Value::Null),
                )
            } else if let Some(top_city) = finished_cities.first() {
                (
                    "at_limit",
                    city_anchor(top_city).unwrap_or(serde_json::Value::Null),
                )
            } else if has_building_city {
                ("city_building", serde_json::Value::Null)
            } else {
                ("no_city", serde_json::Value::Null)
            }
        };
        out.insert(
            kind.as_str().to_string(),
            serde_json::json!({
                "status": status,
                "city": city_value,
            }),
        );
    }
    out
}

/// Tutorial hand anchors, as tile indices cached per snapshot tick.
/// `expand` is neutral land touching the player's border (where to tap to grow);
/// `assault` and named-target candidates share one border pass. `target_action` is legal
/// land toward a named faction: neutral land to approach allies, or neutral/enemy land to
/// approach or attack an enemy; `build_site` prefers visible,
/// buildable land far from both the player's nameplate and its border.
fn tutorial_guide_tiles(
    app: &mut SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    my_pid: u16,
    target_owner: u16,
    coast_city_tile: Option<u32>,
) -> (
    Option<u32>,
    Option<u32>,
    Option<u32>,
    Option<u32>,
    Option<&'static str>,
) {
    let (map_w, map_h) = (app.sim.map_w, app.sim.map_h);
    if map_w == 0 || map_h == 0 {
        return (None, None, None, None, None);
    }
    let (build_kind, build_city_id) = app
        .ui
        .app
        .hud_state
        .building_placement
        .map_or((sow_core::game::BuildingKind::City, None), |placement| {
            (placement.kind, placement.city_id)
        });
    let Some(me) = snapshot
        .players
        .iter()
        .find(|player| player.id == my_pid && player.alive && player.tile_count > 0)
    else {
        return (None, None, None, None, None);
    };
    let nameplate_anchor = app
        .ui
        .nameplates
        .anchor_for(my_pid)
        .filter(|[x, y]| x.is_finite() && y.is_finite())
        .unwrap_or([me.centroid_x, me.centroid_y]);
    let nameplate_tile = (
        nameplate_anchor[0]
            .floor()
            .clamp(0.0, map_w.saturating_sub(1) as f32) as i32,
        nameplate_anchor[1]
            .floor()
            .clamp(0.0, map_h.saturating_sub(1) as f32) as i32,
    );
    // Build sites matter only while placing, or to open the first City's placement.
    let needs_build_sites = app.ui.app.hud_state.building_placement.is_some()
        || (app.ui.tutorial_campaign.episode_id() != "deploy_ffa"
            && !snapshot.buildings.iter().any(|building| {
                building.owner_id == my_pid && building.kind == sow_core::game::BuildingKind::City
            }));
    // The conquest finale ranks targets from the current view, so panning re-ranks.
    let camera_tile = if app.ui.tutorial_campaign.episode_id() == "deploy_ffa"
        && app.sim.tutorial_observation.guide_focus == "victory"
    {
        let [wx, wy] = app
            .input
            .screen_to_world([app.input.screen_w * 0.5, app.input.screen_h * 0.5]);
        Some((
            wx.floor().clamp(0.0, map_w.saturating_sub(1) as f32) as i32,
            wy.floor().clamp(0.0, map_h.saturating_sub(1) as f32) as i32,
        ))
    } else {
        None
    };
    let cache_hit = {
        let observation = &app.sim.tutorial_observation;
        let tick_fresh = if needs_build_sites {
            observation.guide_tick == snapshot.tick
        } else {
            snapshot.tick.saturating_sub(observation.guide_tick) < 5
        };
        observation.guide_build_sites_needed == needs_build_sites
            && tick_fresh
            && observation.last_attack_owner.is_none()
            && observation.guide_target_owner == target_owner
            && observation.guide_assault.is_none_or(|tile| {
                app.gfx.map_renderer.as_ref().is_none_or(|renderer| {
                    renderer.owners.get(tile as usize).copied() != Some(my_pid)
                })
            })
            && observation.guide_build_site_kind == Some(build_kind)
            && observation.guide_build_site_city_id == build_city_id
            && observation.guide_build_site_nameplate_tile == Some(nameplate_tile)
            && observation.guide_camera_tile == camera_tile
    };
    if !cache_hit {
        {
            let observation = &mut app.sim.tutorial_observation;
            observation.guide_tick = snapshot.tick;
            observation.guide_build_sites_needed = needs_build_sites;
            observation.guide_target_owner = target_owner;
            observation.guide_build_site_kind = Some(build_kind);
            observation.guide_build_site_city_id = build_city_id;
            observation.guide_build_site_nameplate_tile = Some(nameplate_tile);
            observation.guide_camera_tile = camera_tile;
            observation.guide_expand = None;
            observation.guide_assault = None;
            observation.guide_target_action = None;
            observation.guide_target_attack = None;
            observation.guide_target_approach = None;
            observation.guide_build_site_candidates.clear();
        }
        let Some(renderer) = app.gfx.map_renderer.as_ref() else {
            return (None, None, None, None, None);
        };
        let (owners, terrain) = (&renderer.owners, &renderer.terrain);
        let (cx, cy) = (me.centroid_x as i32, me.centroid_y as i32);

        let border_tiles = app
            .sim
            .engine
            .as_ref()
            .and_then(|engine| engine.state.player(my_pid))
            .map(|player| &player.border_tiles);
        let ffa = app.ui.tutorial_campaign.episode_id() == "deploy_ffa";
        let is_tribe = |id: u16| {
            snapshot.players.iter().any(|player| {
                player.id == id && player.player_type == sow_core::player::PlayerType::Bot
            })
        };
        // Nothing is held where the lesson names the target (the crossing) or where looking
        // elsewhere is choosing (the finale). The tribe lessons hold tribes only.
        let free_hand = matches!(
            app.sim.tutorial_observation.guide_focus.as_str(),
            "victory" | "navigation" | "sea"
        );
        let tribes_only = app.sim.tutorial_observation.guide_focus == "tribes";
        let observation = &mut app.sim.tutorial_observation;
        if let Some(attacked) = observation.last_attack_owner.take()
            && (!tribes_only || is_tribe(attacked))
        {
            observation.held_victim = attacked;
        }
        let held_victim = if free_hand || (tribes_only && !is_tribe(observation.held_victim)) {
            0
        } else {
            observation.held_victim
        };
        let focus = app.sim.tutorial_observation.guide_focus.as_str();
        let expand_aim = match (app.sim.tutorial_observation.last_expand_tile, focus) {
            (Some(tile), "expansion") if ffa => ExpandAim::AwayFrom(tile),
            (Some(tile), "expansion_follow") if ffa => ExpandAim::FollowFrom(tile),
            _ => ExpandAim::Home,
        };
        let border_actions = border_tiles
            .filter(|_| {
                !ffa || matches!(
                    focus,
                    "expansion"
                        | "expansion_follow"
                        | "combat"
                        | "tribes"
                        | "diplomacy"
                        | "nuclear"
                        | "victory"
                )
            })
            .map(|border_tiles| {
                tutorial_border_action_tiles(
                    owners,
                    terrain,
                    map_w,
                    map_h,
                    border_tiles,
                    my_pid,
                    target_owner,
                    held_victim,
                    me,
                    &snapshot.players,
                    expand_aim,
                    camera_tile,
                    app.ui.tutorial_marker_action == Some(TutorialMarkerAction::Attack),
                )
            })
            .unwrap_or_default();
        // Landlocked: the hand opens the way to the sea, through free land or whoever holds it.
        let (sea_land, sea_enemy) = app
            .sim
            .engine
            .as_ref()
            .filter(|_| focus == "sea")
            .zip(border_tiles)
            .and_then(|(engine, border)| {
                let map = &engine.state.map;
                tutorial_sea_route_tile(map, border, my_pid, me, &snapshot.players)
                    .map(|tile| (tile, map.owner_id(tile % map.width, tile / map.width)))
            })
            .map_or((None, None), |(tile, owner)| {
                if owner == 0 {
                    (Some(tile), None)
                } else {
                    (None, Some(tile))
                }
            });
        let expand = border_actions.expand.or(sea_land);
        let assault = border_actions.assault.or(sea_enemy).or_else(|| {
            if !ffa || focus == "victory" {
                tutorial_maritime_target_tile(app, snapshot, my_pid, me, map_w, map_h)
            } else {
                None
            }
        });
        let target_actions = border_actions.target;
        // With no City able to take a Port, deploy_ffa's next City goes where the coast is.
        let coast_city = coast_city_tile
            .filter(|_| {
                build_kind == sow_core::game::BuildingKind::City
                    && app.ui.tutorial_campaign.episode_id() == "deploy_ffa"
            })
            .map(|tile| ((tile % map_w) as i32, (tile / map_w) as i32));
        let (build_x, build_y) = build_city_id
            .and_then(|id| snapshot.buildings.iter().find(|building| building.id == id))
            .map_or(coast_city.unwrap_or((cx, cy)), |building| {
                (
                    (building.tile_idx % map_w) as i32,
                    (building.tile_idx / map_w) as i32,
                )
            });
        let (anchor_x, anchor_y) = if build_city_id.is_some() {
            (build_x, build_y)
        } else {
            nameplate_tile
        };
        let radius = 48_i32.min(map_w.min(map_h) as i32);
        let map_area = map_w.checked_mul(map_h).unwrap_or(0);
        let mut build_site_candidates = Vec::new();
        let mut max_nameplate_distance = 0;
        let placement_cache = &mut app.ui.building_placement_cache;
        let mut consider_build_site = |idx: u32, is_border: bool| {
            if idx >= map_area {
                return;
            }
            let (col, row) = ((idx % map_w) as i32, (idx / map_w) as i32);
            let (dx, dy) = (col - build_x, row - build_y);
            let terrain_byte = terrain.get(idx as usize).copied().unwrap_or(0);
            if dx * dx + dy * dy > radius * radius
                || owners.get(idx as usize).copied() != Some(my_pid)
                || terrain_byte & 0x80 == 0
            {
                return;
            }
            let query = crate::input::placement::PlacementQuery {
                kind: build_kind,
                click_x: col,
                click_y: row,
                map_w,
                map_h,
                owners,
                terrain,
                my_id: my_pid,
                buildings: &snapshot.buildings,
                city_id: build_city_id,
                config: &app.sim.config,
            };
            if !placement_cache.is_legal_site(snapshot.tick, &query, idx) {
                return;
            }
            let nameplate_distance =
                sow_core::building::hex_distance(anchor_x, anchor_y, col, row) as u32;
            max_nameplate_distance = max_nameplate_distance.max(nameplate_distance);
            build_site_candidates.push((is_border, nameplate_distance, 0, idx));
        };
        for dy in (-radius..=radius).filter(|_| needs_build_sites) {
            for dx in -radius..=radius {
                let (col, row) = (build_x + dx, build_y + dy);
                if dx * dx + dy * dy > radius * radius
                    || col < 0
                    || row < 0
                    || col >= map_w as i32
                    || row >= map_h as i32
                {
                    continue;
                }
                let idx = row as u32 * map_w + col as u32;
                consider_build_site(idx, border_tiles.is_some_and(|tiles| tiles.contains(idx)));
            }
        }
        let map = app.sim.engine.as_ref().map(|engine| &engine.state.map);
        // Sites deeper than the scan radius rank alike, so the search stops there.
        let depth_cap = max_nameplate_distance.min(radius.max(0) as u32);
        let reach = radius + depth_cap as i32;
        let bounds = (
            (build_x - reach).clamp(0, map_w as i32 - 1) as u32,
            (build_y - reach).clamp(0, map_h as i32 - 1) as u32,
            (build_x + reach).clamp(0, map_w as i32 - 1) as u32,
            (build_y + reach).clamp(0, map_h as i32 - 1) as u32,
        );
        let border_distance = map
            .filter(|_| !build_site_candidates.is_empty())
            .map(|map| {
                tutorial_border_distance_window(
                    map,
                    owners,
                    terrain,
                    border_tiles,
                    my_pid,
                    bounds,
                    depth_cap,
                )
            });
        for candidate in &mut build_site_candidates {
            candidate.2 = border_distance
                .as_ref()
                .map_or(max_nameplate_distance, |distance| distance(candidate.3));
        }
        // deploy_ffa later builds a Port district, which needs owned shore inside the City's
        // Lv2 radius: when the territory has coast, only suggest City sites that reach it.
        if build_kind == sow_core::game::BuildingKind::City
            && !build_site_candidates.is_empty()
            && app.ui.tutorial_campaign.episode_id() == "deploy_ffa"
            && let Some(map) = map
        {
            // A coastal City must reach the shore at Lv1, since its Port comes right after.
            let reach_level = if coast_city.is_some() { 1 } else { 2 };
            let reach =
                sow_core::building::city_construction_radius(reach_level, &app.sim.config) as i32;
            let span = radius + reach;
            let side = 2 * span + 1;
            let mut near_shore = vec![false; (side * side) as usize];
            for dy in -span..=span {
                for dx in -span..=span {
                    let (col, row) = (build_x + dx, build_y + dy);
                    if col < 0 || row < 0 || col >= map_w as i32 || row >= map_h as i32 {
                        continue;
                    }
                    let idx = (row as u32 * map_w + col as u32) as usize;
                    if owners.get(idx).copied() != Some(my_pid)
                        || !crate::sim::turn::is_sea_shore(map, col as u32, row as u32)
                    {
                        continue;
                    }
                    for ry in -reach..=reach {
                        for rx in -reach..=reach {
                            let (lx, ly) = (dx + rx + span, dy + ry + span);
                            if rx * rx + ry * ry <= reach * reach
                                && (0..side).contains(&lx)
                                && (0..side).contains(&ly)
                            {
                                near_shore[(ly * side + lx) as usize] = true;
                            }
                        }
                    }
                }
            }
            let reaches_shore = |idx: u32| {
                let lx = (idx % map_w) as i32 - build_x + span;
                let ly = (idx / map_w) as i32 - build_y + span;
                (0..side).contains(&lx)
                    && (0..side).contains(&ly)
                    && near_shore[(ly * side + lx) as usize]
            };
            if build_site_candidates
                .iter()
                .any(|candidate| reaches_shore(candidate.3))
            {
                build_site_candidates.retain(|candidate| reaches_shore(candidate.3));
            }
        }
        tutorial_rank_build_site_candidates(&mut build_site_candidates);
        let observation = &mut app.sim.tutorial_observation;
        observation.guide_expand = expand;
        observation.guide_assault = assault;
        // What the hand found is what it holds next, so a lost border hands over once.
        if !free_hand
            && let Some(owner) = border_actions
                .assault
                .and_then(|tile| owners.get(tile as usize))
            && *owner != 0
            && *owner != my_pid
        {
            observation.held_victim = *owner;
        }
        observation.guide_target_action = target_actions.general;
        observation.guide_target_attack = target_actions.attack;
        observation.guide_target_approach = target_actions.approach;
        observation.guide_build_site_candidates = build_site_candidates;
    }
    let sf = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
    let viewport_w = app.input.screen_w / sf;
    let viewport_h = app.input.screen_h / sf;
    let build_site = tutorial_visible_build_site_candidate(
        &app.sim.tutorial_observation.guide_build_site_candidates,
        |tile| {
            tutorial_project_tile(Some(tile), map_w, map_h, &app.input, sf)
                .is_some_and(|point| tutorial_screen_point_visible(point, viewport_w, viewport_h))
        },
    )
    .or_else(|| {
        // The coast can be off screen; its best site still gives the hand a direction.
        let placing_city = app
            .ui
            .app
            .hud_state
            .building_placement
            .is_some_and(|placement| placement.kind == sow_core::game::BuildingKind::City);
        coast_city_tile.filter(|_| placing_city).and_then(|_| {
            app.sim
                .tutorial_observation
                .guide_build_site_candidates
                .first()
                .map(|candidate| candidate.3)
        })
    });
    let hud = &app.ui.app.hud_state;
    let attack_troops = hud.troops * f64::from(hud.attack_ratio);
    let attack_ready = attack_troops > 0.0
        && crate::input::map_click::attack_troops_meet_minimum(
            attack_troops,
            app.sim.config.attack_cost_neutral,
        );
    let observation = &app.sim.tutorial_observation;
    let (mut target_action, mut target_action_mode) = tutorial_action_target(
        &TutorialTargetActionTiles {
            attack: observation.guide_target_attack,
            approach: observation.guide_target_approach,
            general: observation.guide_target_action,
        },
        app.ui.tutorial_marker_action,
        attack_ready,
        observation.guide_expand,
    );
    if target_action.is_none()
        && let Some(maritime) = observation.guide_assault
    {
        target_action = Some(maritime);
        target_action_mode.get_or_insert("attack_path");
    }
    let expand = if target_owner != my_pid {
        target_action.or(observation.guide_expand)
    } else {
        observation.guide_expand
    };
    (
        expand,
        observation.guide_assault,
        target_action,
        build_site,
        target_action_mode,
    )
}

/// The mouse, or a single touch, drives the tutorial pointer. Other input does not.
fn tutorial_pointer_active(app: &SowApp) -> bool {
    match app.input.hover_pointer {
        HoverPointer::Mouse => true,
        HoverPointer::Touch => app.input.active_touches.len() == 1,
        HoverPointer::None => false,
    }
}

fn tutorial_target_under_pointer(app: &SowApp, marker_player_id: u16) -> bool {
    tutorial_pointer_active(app)
        && app.ui.nameplates.tutorial_target_contains(
            marker_player_id,
            app.input.last_mouse_x,
            app.input.last_mouse_y,
        )
}

fn tutorial_camera_is_home(
    app: &SowApp,
    my_pid: u16,
    snapshot: Option<&sow_core::protocol::SimSnapshot>,
) -> bool {
    let Some(snapshot) = snapshot else {
        return false;
    };
    let Some(player) = snapshot.players.iter().find(|player| player.id == my_pid) else {
        return false;
    };
    if !player.alive || player.tile_count == 0 || app.sim.map_w == 0 || app.sim.map_h == 0 {
        return false;
    }
    let [world_x, world_y] = app
        .ui
        .nameplates
        .anchor_for(my_pid)
        .unwrap_or([player.centroid_x, player.centroid_y]);
    let [focus_x, focus_y] = app.input.project_board([world_x, world_y]);
    let zoom_floor = app.zoom_floor();
    let home_zoom = 10.0_f32.clamp(
        zoom_floor,
        crate::camera_zoom_upper_bound(app.input.screen_w, app.input.screen_h).max(zoom_floor),
    );
    let board_height = (app.sim.map_h as f32 * app.input.board_y_scale()).ceil();
    let (target_x, target_y) =
        if app.ui.app.settings_state.free_zoom_out && home_zoom <= zoom_floor + 0.001 {
            (
                (app.input.screen_w - app.sim.map_w as f32 * home_zoom) * 0.5,
                (app.input.screen_h - board_height * home_zoom) * 0.5,
            )
        } else {
            (
                crate::input::surface::clamp_camera_offset(
                    app.input.screen_w,
                    app.sim.map_w as f32 * home_zoom,
                    app.input.screen_w * 0.5 - focus_x * home_zoom,
                ),
                crate::input::surface::clamp_camera_offset(
                    app.input.screen_h,
                    board_height * home_zoom,
                    app.input.screen_h * 0.5 - focus_y * home_zoom,
                ),
            )
        };
    (app.input.camera_x - target_x).abs() < 3.0
        && (app.input.camera_y - target_y).abs() < 3.0
        && (app.input.camera_zoom - home_zoom).abs() < 0.05
        && (app.input.target_zoom - home_zoom).abs() < 0.05
        && app.input.camera_shot.is_none()
}

// Both the shot and the guide use the same district visibility threshold.
fn tutorial_build_zoom(app: &SowApp) -> f32 {
    let quality = app.ui.app.settings_state.graphics_quality;
    let dpr = crate::web_canvas::device_pixel_ratio() as f32;
    let districts = crate::theme::dev_config::DevConfig::with(|dev| {
        crate::render::world::overlays::district_camera_zoom(&app.input, dpr, dev, quality)
    });
    (districts * 1.1)
        .max(crate::campaign::TUTORIAL_BUILD_CLOSEUP_TILE_CSS * dpr)
        .min(crate::camera_zoom_upper_bound(
            app.input.screen_w,
            app.input.screen_h,
        ))
}

pub(crate) fn tutorial_camera_user_interacting(app: &SowApp) -> bool {
    // Input ignored by a system camera move is not the player using the camera.
    if app.camera_input_locked() {
        return false;
    }
    let input = &app.input;
    input.is_pointer_gesture_active()
        || input.key_pan_up
        || input.key_pan_down
        || input.key_pan_left
        || input.key_pan_right
        || (input.camera_shot.is_none()
            && input.camera_focus_target.is_none()
            && (input.target_zoom - input.camera_zoom).abs() > 0.01)
}

/// Tutorial pointer in CSS pixels. It has its own channel, see publish_tutorial_pointer.
fn tutorial_pointer_screen(app: &SowApp) -> Option<(f64, f64)> {
    if !tutorial_pointer_active(app) {
        return None;
    }
    let sf = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
    Some((
        app.input.last_mouse_x / f64::from(sf),
        app.input.last_mouse_y / f64::from(sf),
    ))
}

fn tutorial_payload(app: &mut SowApp, my_pid: u16) -> serde_json::Value {
    let campaign_unlocks = app
        .sim
        .engine
        .as_ref()
        .and_then(|engine| engine.campaign_unlocks.as_ref())
        .cloned()
        .unwrap_or_default();
    // Lent out and put back, never cloned: the HUD rebuilds this on every camera frame.
    let Some(snapshot) = app.sim.current_snapshot.take() else {
        return serde_json::json!({
            "active": true,
            "episode_id": app.ui.tutorial_campaign.episode_id(),
            "campaign_session_id": app.ui.campaign_session_id,
            "effective_unlocks": campaign_unlocks,
            "tick": 0
        });
    };
    let payload = tutorial_snapshot_payload(app, my_pid, &snapshot, campaign_unlocks);
    app.sim.current_snapshot = Some(snapshot);
    payload
}

/// The camera lesson pans to the nearest rival about one screen away at lesson zoom, so the
/// drag has a destination and a distance.
fn tutorial_pan_target_player_id(
    app: &SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    me: Option<&sow_core::protocol::PlayerSnapshot>,
    my_pid: u16,
    zoom_in_target: f32,
) -> Option<u16> {
    let me = me?;
    let pan_reach = app.input.screen_w.min(app.input.screen_h) / zoom_in_target.max(0.01);
    snapshot
        .players
        .iter()
        .filter(|player| player.id != my_pid && player.alive && player.tile_count > 0)
        .map(|player| {
            let distance =
                (player.centroid_x - me.centroid_x).hypot(player.centroid_y - me.centroid_y);
            (distance, player.id)
        })
        .filter(|(distance, _)| *distance >= pan_reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

fn tutorial_snapshot_payload(
    app: &mut SowApp,
    my_pid: u16,
    snapshot: &sow_core::protocol::SimSnapshot,
    campaign_unlocks: sow_core::campaign::CampaignUnlocks,
) -> serde_json::Value {
    let marker_player_id = app.ui.tutorial_marker_player_id.unwrap_or(my_pid);
    let ffa = app.ui.tutorial_campaign.episode_id() == "deploy_ffa";
    let focus = app.sim.tutorial_observation.guide_focus.clone();
    let front = !ffa
        || matches!(
            focus.as_str(),
            "expansion"
                | "expansion_follow"
                | "combat"
                | "tribes"
                | "diplomacy"
                | "nuclear"
                | "victory"
                | "sea"
        );
    let has_port = snapshot
        .buildings
        .iter()
        .any(|b| b.owner_id == my_pid && b.kind == sow_core::game::BuildingKind::Port);
    // Keep port site readiness fresh across school handoffs (e.g. navigation -> br_has_port)
    // so a stale focus never skips Port straight to City Lv 8.
    let (port_city_id, owned_coast_tile) = if ffa
        && !has_port
        && !matches!(
            focus.as_str(),
            "" | "deployment" | "camera" | "pan" | "victory"
        ) {
        tutorial_port_sites(app, snapshot, my_pid)
    } else {
        (None, None)
    };
    let landing = if ffa && focus == "navigation" {
        tutorial_transport_destination(app, snapshot, my_pid)
    } else {
        None
    };
    let (expand_tile, assault_tile, target_tile, build_site_tile, target_action_mode) =
        if front || app.ui.app.hud_state.building_placement.is_some() {
            tutorial_guide_tiles(app, snapshot, my_pid, marker_player_id, owned_coast_tile)
        } else {
            (None, None, None, None, None)
        };
    let sf = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
    let (map_w, map_h) = (app.sim.map_w, app.sim.map_h);
    let viewport_w = app.input.screen_w / sf;
    let viewport_h = app.input.screen_h / sf;
    let linear_alpha = app.time.interp.linear_alpha(web_time::Instant::now());
    // The snapshot is lent out of `app.sim` while this payload builds, so it is passed in.
    let (active_nuke_world, warship_world, active_boat_world) =
        tutorial_mover_world_positions(app, snapshot, linear_alpha);
    let project_world_anchor = |(id, world): (u64, [f32; 2])| {
        let point =
            crate::render::world::overlays::world_to_screen(world[0], world[1], &app.input, sf);
        let ([x, y], offscreen) = tutorial_screen_anchor(point, viewport_w, viewport_h)?;
        Some(serde_json::json!({
            "x": x,
            "y": y,
            "offscreen": offscreen,
            "id": id, "world_x": world[0],
            "world_y": world[1],
        }))
    };
    let project_tile_with_world = |tile: Option<u32>| {
        let [world_x, world_y] = tutorial_tile_world(tile, map_w, map_h)?;
        let point = tutorial_project_tile(tile, map_w, map_h, &app.input, sf)?;
        let ([x, y], offscreen) = tutorial_screen_anchor(point, viewport_w, viewport_h)?;
        Some((x, y, offscreen, world_x, world_y))
    };
    let active_nuke_screen = active_nuke_world
        .and_then(|(id, world, board)| {
            // The hand rides the drawn nuke at its air height, not the relief under it.
            let point = board.map_or_else(
                || {
                    crate::render::world::overlays::world_to_screen(
                        world[0], world[1], &app.input, sf,
                    )
                },
                |board| {
                    let [x, y] = app.input.board_to_screen(board);
                    [x / sf, y / sf]
                },
            );
            let ([x, y], offscreen) = tutorial_screen_anchor(point, viewport_w, viewport_h)?;
            Some(serde_json::json!({
                "x": x,
                "y": y,
                "offscreen": offscreen,
                "id": id, "world_x": world[0],
                "world_y": world[1],
            }))
        })
        .unwrap_or(serde_json::Value::Null);
    let active_boat_screen = active_boat_world
        .and_then(project_world_anchor)
        .unwrap_or(serde_json::Value::Null);
    let nuke_target_city = app
        .sim
        .tutorial_observation
        .nuke_target_player_id
        .filter(|_| focus == "strike_neighbor")
        .and_then(|owner| {
            let tile = tutorial_strike_tile(app, owner)?;
            let (x, y, offscreen, world_x, world_y) = project_tile_with_world(Some(tile))?;
            let [bx, by] = app.input.project_board([world_x, world_y]);
            let plate = app.ui.nameplates.anchor_for(owner).map(|point| {
                let [px, py] = app.input.project_board(point);
                [(px - bx).abs(), (py - by).abs()]
            });
            Some(serde_json::json!({
                "owner_id": owner, "tile_idx": tile, "x": x, "y": y, "offscreen": offscreen,
                "world_x": world_x, "world_y": world_y, "plate_distance": plate,
                "edge_distance": [
                    bx.min(map_w as f32 - bx),
                    by.min(map_h as f32 * app.input.board_y_scale() - by)
                ]
            }))
        })
        .unwrap_or(serde_json::Value::Null);
    let (warship_tile, warship_destination_tile) =
        if !ffa || matches!(focus.as_str(), "fleet" | "fleet_move") {
            tutorial_warship_guide_tiles(app, my_pid)
        } else {
            (None, None)
        };
    let warship_spots = match warship_tile {
        Some(tile) if app.ui.app.hud_state.warship_move_targeting => {
            tutorial_warship_spots(app, tile, viewport_w, viewport_h, sf)
        }
        _ => Vec::new(),
    };
    let warship_screen = warship_world
        .and_then(project_world_anchor)
        .or_else(|| {
            project_tile_with_world(warship_tile).map(|(x, y, offscreen, world_x, world_y)| {
                serde_json::json!({ "x": x, "y": y, "offscreen": offscreen, "world_x": world_x, "world_y": world_y })
            })
        })
        .unwrap_or(serde_json::Value::Null);
    let warship_destination_screen = project_tile_with_world(warship_destination_tile)
        .map(|(x, y, offscreen, world_x, world_y)| {
            serde_json::json!({ "fleet_id": warship_world.map(|(id, _)| id), "tile_idx": warship_destination_tile, "x": x, "y": y, "offscreen": offscreen, "world_x": world_x, "world_y": world_y })
        })
        .unwrap_or(serde_json::Value::Null);
    let nameplate_world = app.ui.nameplates.anchor_for(marker_player_id);
    let nameplate_position = nameplate_world
        .map(|[x, y]| crate::render::world::overlays::world_to_screen(x, y, &app.input, sf));
    let nameplate_screen = nameplate_position
        .filter(|point| tutorial_screen_point_visible(*point, viewport_w, viewport_h))
        .map(|[x, y]| serde_json::json!({ "x": x, "y": y }))
        .unwrap_or(serde_json::Value::Null);
    // Relocating is allowed for the whole deployment clock (the server re-spawns on each tap),
    // so the hand keeps offering free land after the first landing.
    let deploy_spots = if ffa
        && matches!(snapshot.phase, sow_core::game::GamePhase::Spawning { .. })
        && map_w > 0
        && map_h > 0
        && let Some(renderer) = app.gfx.map_renderer.as_ref()
    {
        let is_open_land_tile = |col: i32, row: i32| -> bool {
            if col < 0 || row < 0 || (col as u32) >= map_w || (row as u32) >= map_h {
                return false;
            }
            let idx = (row as u32 * map_w + col as u32) as usize;
            renderer.owners.get(idx).copied() == Some(0)
                && renderer.terrain.get(idx).is_some_and(|v| v & 0x80 != 0)
        };
        let is_open_land_patch = |col: i32, row: i32| -> bool {
            [(0, 0), (-6, 0), (6, 0), (0, -6), (0, 6)]
                .into_iter()
                .all(|(dx, dy)| is_open_land_tile(col + dx, row + dy))
        };
        let mut spots = Vec::new();
        let mut chosen_coords: Vec<[f32; 2]> = Vec::new();
        let x_fracs = [0.52f32, 0.38, 0.66, 0.24, 0.76];
        let y_fracs = [0.40f32, 0.52, 0.28, 0.64];
        'grid: for fy in y_fracs {
            for fx in x_fracs {
                let sx = fx * viewport_w;
                let sy = fy * viewport_h;
                if chosen_coords
                    .iter()
                    .any(|&[cx, cy]| (cx - sx).hypot(cy - sy) < 80.0)
                {
                    continue;
                }
                let [wx, wy] = app.input.screen_to_world([sx * sf, sy * sf]);
                let col = wx.floor() as i32;
                let row = wy.floor() as i32;
                if is_open_land_patch(col, row) {
                    chosen_coords.push([sx, sy]);
                    spots.push(serde_json::json!({
                        "x": sx,
                        "y": sy,
                        "offscreen": false,
                        "world_x": wx,
                        "world_y": wy,
                    }));
                    if spots.len() >= 4 {
                        break 'grid;
                    }
                }
            }
        }
        if spots.is_empty() {
            let [center_wx, center_wy] = app
                .input
                .screen_to_world([viewport_w * 0.5 * sf, viewport_h * 0.5 * sf]);
            let mut best: Option<(f32, f32, f32)> = None;
            let step = 16i32;
            let mut row = 6i32;
            while (row as u32) < map_h.saturating_sub(6) {
                let mut col = 6i32;
                while (col as u32) < map_w.saturating_sub(6) {
                    if is_open_land_patch(col, row) {
                        let wx = col as f32 + 0.5;
                        let wy = row as f32 + 0.5;
                        let dist_sq = (wx - center_wx).powi(2) + (wy - center_wy).powi(2);
                        if best.is_none_or(|(best_d, _, _)| dist_sq < best_d) {
                            best = Some((dist_sq, wx, wy));
                        }
                    }
                    col += step;
                }
                row += step;
            }
            if let Some((_, wx, wy)) = best {
                let point = crate::render::world::overlays::world_to_screen(wx, wy, &app.input, sf);
                if let Some(([x, y], offscreen)) =
                    tutorial_screen_anchor(point, viewport_w, viewport_h)
                {
                    spots.push(serde_json::json!({
                        "x": x,
                        "y": y,
                        "offscreen": offscreen,
                        "world_x": wx,
                        "world_y": wy,
                    }));
                }
            }
        }
        spots
    } else {
        Vec::new()
    };
    let target_nameplate = nameplate_world
        .zip(nameplate_position)
        .and_then(|([world_x, world_y], point)| {
            tutorial_screen_anchor(point, viewport_w, viewport_h).map(|(clamped, offscreen)| {
                let [x, y] = clamped;
                serde_json::json!({
                    "x": x,
                    "y": y,
                    "offscreen": offscreen,
                    "world_x": world_x,
                    "world_y": world_y,
                    "player_id": marker_player_id,
                })
            })
        })
        .unwrap_or(serde_json::Value::Null);
    let zoom_floor = app.zoom_floor();
    let zoom_out_target = (zoom_floor * 1.45).max(zoom_floor + 0.35);
    let zoom_out_complete = app.input.camera_zoom <= zoom_out_target + 0.02
        && app.input.target_zoom <= zoom_out_target + 0.02;
    let opening_zoom = crate::campaign::tutorial_camera_frame(
        app.ui.tutorial_campaign,
        &app.sim.config,
        app.input.screen_w,
        app.input.screen_h,
    )
    .map(|(_, zoom)| zoom.max(zoom_floor))
    .unwrap_or(app.input.target_zoom.max(zoom_floor));
    let zoom_ceiling =
        crate::camera_zoom_upper_bound(app.input.screen_w, app.input.screen_h).max(zoom_floor);
    let zoom_in_target = TUTORIAL_MAX_ZOOM.clamp(zoom_floor, zoom_ceiling);
    let zoom_in_complete =
        app.input.camera_zoom.is_finite() && app.input.camera_zoom >= zoom_in_target;
    let tutorial_target_hovered = tutorial_target_under_pointer(app, marker_player_id);
    // The drag goal is a share of the view, not a tile count: the same finger movement counts
    // the same on a phone and a desktop, at any zoom. Tiles are reported at the current zoom.
    const DEPLOY_FFA_PAN_GOAL_VIEWS: f64 = 1.5;
    let pan_view_px = f64::from(app.input.screen_w.min(app.input.screen_h).max(1.0));
    let pan_zoom = f64::from(app.input.camera_zoom.max(0.001));
    let pan_tiles_per_view = pan_view_px / pan_zoom;
    let camera_center = if app.input.camera_zoom > 0.0 {
        Some(
            app.input
                .screen_to_world([app.input.screen_w * 0.5, app.input.screen_h * 0.5]),
        )
    } else {
        None
    };
    let free_pan_mode = ffa && focus == "pan" && app.ui.tutorial_camera_only;
    {
        let observation = &mut app.sim.tutorial_observation;
        if !free_pan_mode {
            observation.camera_pan_views = 0.0;
            observation.camera_pan_last_center = camera_center;
            observation.camera_pan_last_zoom = app.input.camera_zoom;
            observation.camera_pan_marker_id = None;
        } else if observation.camera_pan_marker_id != Some(marker_player_id) {
            observation.camera_pan_views = 0.0;
            observation.camera_pan_last_center = camera_center;
            observation.camera_pan_last_zoom = app.input.camera_zoom;
            observation.camera_pan_marker_id = Some(marker_player_id);
        } else {
            let zoom_changed =
                (app.input.camera_zoom - observation.camera_pan_last_zoom).abs() >= 0.001;
            if zoom_changed
                || app.input.camera_shot.is_some()
                || app.input.camera_focus_target.is_some()
            {
                observation.camera_pan_last_center = camera_center;
                observation.camera_pan_last_zoom = app.input.camera_zoom;
            } else if let (Some([cx, cy]), Some([lx, ly])) =
                (camera_center, observation.camera_pan_last_center)
            {
                let delta = f64::from((cx - lx).hypot(cy - ly));
                // A whole view in one step is a focus jump, not a drag.
                if delta >= pan_tiles_per_view {
                    observation.camera_pan_last_center = camera_center;
                    observation.camera_pan_last_zoom = app.input.camera_zoom;
                } else if delta >= 0.05 {
                    observation.camera_pan_views = (observation.camera_pan_views
                        + delta * pan_zoom / pan_view_px)
                        .min(DEPLOY_FFA_PAN_GOAL_VIEWS);
                    observation.camera_pan_last_center = camera_center;
                    observation.camera_pan_last_zoom = app.input.camera_zoom;
                }
            } else {
                observation.camera_pan_last_center = camera_center;
                observation.camera_pan_last_zoom = app.input.camera_zoom;
            }
        }
    }
    let mut camera_target_distance = snapshot
        .players
        .iter()
        .find(|player| player.id == marker_player_id && player.alive && player.tile_count > 0)
        .and_then(|player| {
            camera_center.map(|[x, y]| (player.centroid_x - x).hypot(player.centroid_y - y))
        });
    let mut camera_target_radius =
        (app.input.screen_w.min(app.input.screen_h) / app.input.camera_zoom.max(0.01) * 0.24)
            .max(12.0);
    if free_pan_mode {
        camera_target_distance = Some(
            ((DEPLOY_FFA_PAN_GOAL_VIEWS - app.sim.tutorial_observation.camera_pan_views).max(0.0)
                * pan_tiles_per_view) as f32,
        );
        camera_target_radius = 1.0_f32;
    }
    let camera_target_complete =
        camera_target_distance.is_some_and(|distance| distance <= camera_target_radius);
    // Bind the first attack to the same reachable opponent as the border probe.
    // The marker enables both nameplate hit-testing and the actual attack tile.
    let assault_owner = assault_tile.and_then(|tile| {
        let renderer = app.gfx.map_renderer.as_ref()?;
        renderer
            .owners
            .get(tile as usize)
            .copied()
            .filter(|id| *id != 0 && *id != my_pid)
    });
    let guide_screen = |tile: Option<u32>| {
        project_tile_with_world(tile)
            .map(|(x, y, offscreen, world_x, world_y)| {
                serde_json::json!({
                    "x": x,
                    "y": y,
                    "tile_idx": tile,
                    "offscreen": offscreen,
                    "world_x": world_x,
                    "world_y": world_y,
                })
            })
            .unwrap_or(serde_json::Value::Null)
    };
    let target_action_screen =
        tutorial_tile_world(target_tile, map_w, map_h).and_then(|[world_x, world_y]| {
            let [x, y] =
                crate::render::world::overlays::world_to_screen(world_x, world_y, &app.input, sf);
            if !x.is_finite() || !y.is_finite() {
                return None;
            }
            Some(serde_json::json!({
                "x": x,
                "y": y,
                "tile_idx": target_tile,
                "world_x": world_x,
                "world_y": world_y,
                "offscreen": x < 48.0 || y < 48.0 || x > viewport_w - 48.0 || y > viewport_h - 48.0,
            }))
        });
    let expand_target = tutorial_tile_world(expand_tile, map_w, map_h)
        .map(|[x, y]| serde_json::json!({ "x": x, "y": y }))
        .unwrap_or(serde_json::Value::Null);
    let build_site_screen = project_tile_with_world(build_site_tile)
        .map(|(x, y, offscreen, world_x, world_y)| {
            serde_json::json!({"x":x,"y":y,"offscreen":offscreen,"world_x":world_x,"world_y":world_y,
                "tile_idx":build_site_tile,"city_id":app.ui.app.hud_state.building_placement.and_then(|p| p.city_id)})
        })
        .unwrap_or(serde_json::Value::Null);
    let player_screen = snapshot
        .players
        .iter()
        .find(|player| player.id == marker_player_id && player.alive && player.tile_count > 0)
        .and_then(|player| {
            let point = crate::render::world::overlays::world_to_screen(
                player.centroid_x,
                player.centroid_y,
                &app.input,
                sf,
            );
            tutorial_screen_anchor(point, viewport_w, viewport_h).map(|([x, y], offscreen)| {
                serde_json::json!({
                    "x": x,
                    "y": y,
                    "offscreen": offscreen,
                    "world_x": player.centroid_x,
                    "world_y": player.centroid_y,
                })
            })
        })
        .unwrap_or(serde_json::Value::Null);
    let need_buildings = !ffa
        || !matches!(
            focus.as_str(),
            "" | "deployment" | "camera" | "pan" | "expansion" | "expansion_follow" | "victory"
        );
    let guide_buildings = tutorial_guide_buildings(app, snapshot, my_pid, map_w, &focus);
    app.sim.tutorial_observation.guide_buildings = guide_buildings;
    let cache_key = (
        snapshot.tick,
        my_pid,
        snapshot.buildings.len(),
        guide_buildings,
    );
    let (upgrade_buildings, upgrading_buildings, top_city_military_camps) = if need_buildings {
        if app.sim.tutorial_observation.building_anchors_cache_key != Some(cache_key) {
            let cities =
                sow_core::building::city_anchors_from_snapshots(&snapshot.buildings, map_w)
                    .into_iter()
                    .filter(|city| city.owner_id == my_pid)
                    .collect::<Vec<_>>();
            let ready_entries = tutorial_collect_building_anchors(
                snapshot,
                &cities,
                my_pid,
                map_w,
                false,
                guide_buildings,
                &app.sim.config,
            );
            let busy_entries = tutorial_collect_building_anchors(
                snapshot,
                &cities,
                my_pid,
                map_w,
                true,
                guide_buildings,
                &app.sim.config,
            );
            let top_city_id = ready_entries
                .iter()
                .find(|(kind, ..)| *kind == sow_core::game::BuildingKind::City)
                .map(|(_, _, id, ..)| *id);
            let camps = top_city_id
                .filter(|_| !ffa && map_w > 0)
                .map_or(0, |city_id| {
                    snapshot
                        .buildings
                        .iter()
                        .filter(|building| {
                            building.owner_id == my_pid
                                && building.kind == sow_core::game::BuildingKind::MilitaryCamp
                                && sow_core::building::owning_city_for_coord(
                                    my_pid,
                                    building.tile_idx % map_w,
                                    building.tile_idx / map_w,
                                    &cities,
                                    &app.sim.config,
                                )
                                .is_some_and(|owner| owner.id == city_id)
                        })
                        .count()
                });
            let obs = &mut app.sim.tutorial_observation;
            obs.building_anchors_cache_key = Some(cache_key);
            obs.cached_upgrade_buildings = ready_entries;
            obs.cached_upgrading_buildings = busy_entries;
            obs.cached_top_city_military_camps = camps;
        }
        let obs = &app.sim.tutorial_observation;
        let mut busy = tutorial_project_building_anchors(
            &obs.cached_upgrading_buildings,
            map_w,
            map_h,
            &app.input,
            sf,
        );
        // Same number the construction bar draws: the wait lines follow it.
        for anchor in busy.values_mut() {
            let id = anchor["id"].as_u64();
            let ordered = snapshot
                .buildings
                .iter()
                .find(|building| Some(building.id) == id);
            // The level the order in flight ends at (a Max order chains several).
            anchor["reserved_level"] =
                serde_json::json!(ordered.map(|building| building.reserved_level()));
            let progress = ordered.and_then(|building| {
                crate::render::world::overlays::construction_progress(
                    building.kind,
                    building.active_level(),
                    building.reserved_level(),
                    building.ticks_until_complete,
                    app.sim.config.tutorial,
                )
            });
            anchor["progress"] = serde_json::json!(progress);
        }
        (
            tutorial_project_building_anchors(
                &obs.cached_upgrade_buildings,
                map_w,
                map_h,
                &app.input,
                sf,
            ),
            busy,
            obs.cached_top_city_military_camps,
        )
    } else {
        (Default::default(), Default::default(), 0)
    };
    let city_anchor = |building: &sow_core::protocol::BuildingSnapshot| {
        let footprint = sow_core::building::BuildingFootprint::at(
            building.kind,
            building.tile_idx % map_w,
            building.tile_idx / map_w,
        );
        let center_tile = (footprint.left + footprint.width as i32 / 2) as u32
            + (footprint.top + footprint.height as i32 / 2) as u32 * map_w;
        let world_x = (center_tile % map_w) as f32 + 0.5;
        let world_y = (center_tile / map_w) as f32 + 0.5;
        tutorial_project_tile(Some(center_tile), map_w, map_h, &app.input, sf)
            .and_then(|point| tutorial_screen_anchor(point, viewport_w, viewport_h))
            .map(|([x, y], offscreen)| {
                serde_json::json!({
                    "x": x,
                    "y": y,
                    "offscreen": offscreen,
                    "world_x": world_x,
                    "world_y": world_y,
                    "id": building.id,
                    "building_id": building.id,
                })
            })
    };
    // Districts cap at their City's level, so expose canonical per-district city readiness.
    let district_sites = if ffa && need_buildings {
        tutorial_district_sites(
            snapshot,
            my_pid,
            map_w,
            port_city_id,
            owned_coast_tile,
            &app.sim.config,
            &city_anchor,
        )
    } else {
        Default::default()
    };
    let district_city = upgrade_buildings
        .get("City")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    // A Port goes strictly to a City whose coverage can accept a NEW legal coastal Port.
    let port_city = port_city_id
        .and_then(|id| snapshot.buildings.iter().find(|building| building.id == id))
        .and_then(city_anchor)
        .unwrap_or(serde_json::Value::Null);
    let campaign_assault_ready_faction_ids = if ffa {
        let (engine, observation) = (&mut app.sim.engine, &mut app.sim.tutorial_observation);
        if observation.campaign_assault_readiness_tick != Some(snapshot.tick) {
            let mut ready = std::collections::BTreeSet::new();
            if let Some(engine) = engine.as_mut() {
                for faction_id in ["requested_ally", "offering_ally"] {
                    if engine.campaign_faction_can_assault(faction_id, my_pid) {
                        ready.insert(faction_id.to_string());
                    }
                }
            }
            observation.campaign_assault_ready_faction_ids = ready;
            observation.campaign_assault_readiness_tick = Some(snapshot.tick);
        }
        observation.campaign_assault_ready_faction_ids.clone()
    } else {
        std::collections::BTreeSet::new()
    };
    let observation = &app.sim.tutorial_observation;
    let attacks_by_faction_id = observation
        .attacks_by_faction_id
        .iter()
        .map(|(faction_id, count)| (faction_id.clone(), count))
        .collect::<std::collections::BTreeMap<_, _>>();
    let transport_fleets_by_faction_id = observation
        .seen_transport_fleets_by_faction_id
        .iter()
        .map(|(faction_id, count)| (faction_id.clone(), count))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut alliance_faction_ids = observation
        .seen_alliance_faction_ids
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    alliance_faction_ids.sort_unstable();
    let me = snapshot.players.iter().find(|player| player.id == my_pid);
    let camera_home = tutorial_camera_is_home(app, my_pid, Some(snapshot));
    let campaign_faction_ids = app
        .sim
        .engine
        .as_ref()
        .map(|engine| &engine.campaign_faction_ids);
    // The guide only looks players up as the player, a campaign role or a picked target, so
    // the rest of a crowded world map stays out of this per-frame payload.
    let pan_target_player_id = if !ffa {
        tutorial_pan_target_player_id(app, snapshot, me, my_pid, zoom_in_target)
    } else {
        None
    };
    let players = snapshot
        .players
        .iter()
        .filter_map(|player| {
            let faction_id = campaign_faction_ids.and_then(|ids| ids.get(&player.id));
            let picked = player.id == my_pid
                || player.id == marker_player_id
                || Some(player.id) == observation.rank_target_player_id
                || Some(player.id) == observation.nuke_target_player_id
                || Some(player.id) == pan_target_player_id;
            if faction_id.is_none() && !picked {
                return None;
            }
            let mut value = player_json(player, my_pid, snapshot.total_land_tiles, None);
            if let Some(faction_id) = faction_id {
                value["campaign_faction_id"] = serde_json::json!(faction_id);
            }
            Some(value)
        })
        .collect::<Vec<_>>();
    let fleets_by_type = observation
        .seen_fleets_by_type
        .iter()
        .map(|(kind, count)| (kind.clone(), count))
        .collect::<std::collections::BTreeMap<_, _>>();
    let support_deliveries_by_faction_id = observation
        .support_deliveries_by_faction_id
        .iter()
        .map(|(faction_id, receipt)| {
            (
                faction_id.clone(),
                serde_json::json!({
                    "deliveries": receipt.deliveries,
                    "gold": receipt.gold,
                    "troops": receipt.troops,
                    "first_tick": receipt.first_tick,
                }),
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    let resource_transfers_by_recipient_faction_id = observation
        .resource_transfers_by_recipient_faction_id
        .iter()
        .map(|(faction_id, counts)| {
            (
                faction_id.clone(),
                serde_json::json!({
                    "total": counts.total,
                    "gold": counts.gold,
                    "troops": counts.troops,
                    "gold_troops": counts.gold_troops,
                }),
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    let resource_requests_by_target_resources = observation
        .resource_requests_by_target_resources
        .iter()
        .map(|(faction_id, counts)| {
            (
                faction_id.clone(),
                serde_json::json!({
                    "total": counts.total,
                    "gold": counts.gold,
                    "troops": counts.troops,
                    "gold_troops": counts.gold_troops,
                }),
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    let alliance_request_faction_ids: Vec<String> = app
        .sim
        .engine
        .as_ref()
        .map(|engine| {
            engine
                .alliances_proposed
                .iter()
                .filter(|proposal| proposal.proposer == my_pid)
                .filter_map(|proposal| engine.campaign_faction_ids.get(&proposal.target).cloned())
                .collect()
        })
        .unwrap_or_default();
    let hostile_faction_ids: Vec<String> = app
        .sim
        .engine
        .as_ref()
        .map(|engine| {
            engine
                .campaign_relations
                .iter()
                .filter(|(_, relation)| **relation == sow_core::protocol::CampaignRelation::Enemy)
                .filter_map(|(id, _)| engine.campaign_faction_ids.get(id).cloned())
                .collect()
        })
        .unwrap_or_default();
    let mut payload = serde_json::json!({
        "active": true,
        "episode_id": app.ui.tutorial_campaign.episode_id(),
        "campaign_session_id": app.ui.campaign_session_id,
        "conquest_streak": app.progress.conquest_streak,
        "supercharger_tier": app.progress.supercharger_tier(),
        "effective_unlocks": campaign_unlocks,
        "tick": snapshot.tick,
        "expand": guide_screen(expand_tile),
        "expand_target": expand_target,
        "assault": guide_screen(assault_tile),
        "assault_owner": assault_owner,
        "target_action": guide_screen(target_tile),
        "target_action_mode": target_action_mode,
        "build_site": build_site_screen,
        "active_nuke": active_nuke_screen,
        "active_boat": active_boat_screen,
        "nuke_target_city": nuke_target_city,
        "warship": warship_screen,
        "warship_destination": warship_destination_screen,
        "warship_spots": warship_spots,
        "upgrade_structure": app
            .building_panel_layout()
            .filter(|(panel, _)| panel.upgrade.is_some())
            .map(|(_, layout)| serde_json::json!({
                "x": layout.button_center[0] / sf,
                "y": layout.button_center[1] / sf,
            }))
            .unwrap_or(serde_json::Value::Null),
        "upgrade_buildings": upgrade_buildings,
        "upgrading_buildings": upgrading_buildings,
        "district_city": district_city,
        "district_sites": district_sites,
        "port_city": port_city,
        "nameplate": nameplate_screen,
        "target_nameplate": target_nameplate,
        "deploy_spots": deploy_spots,
        "marker_player_id": marker_player_id,
        "emote_tokens": app.ui.nameplates.campaign_emote_ready_tokens(),
        "gold_loan_seq": app.ui.campaign_gold_loan_seq,
        "gold_loan_amount": app.ui.campaign_gold_loan_amount,
        "player": player_screen,
        "camera": {
            "world_center": camera_center,
            "x": app.input.camera_x,
            "y": app.input.camera_y,
            "zoom": app.input.camera_zoom,
            "build_zoom": tutorial_build_zoom(app),
            "width": app.input.screen_w,
            "height": app.input.screen_h,
            "scale": sf,
            "board_y_scale": app.input.board_y_scale(),
            "motion_active": app.input.camera_shot.is_some() || app.input.camera_focus_target.is_some(),
            "user_interacting": tutorial_camera_user_interacting(app),
        },
        "facts": {
            "alliance_request_faction_ids": alliance_request_faction_ids,
            "hostile_faction_ids": hostile_faction_ids,
            "alliance_requests_submitted": observation.alliance_requests_submitted,
            "tutorial_target_hovered": tutorial_target_hovered,
            "tiles": me.map(|player| player.tile_count).unwrap_or(0),
            "tiles_gained": observation.tiles_gained,
            "territory_percent": me
                .map(|player| {
                    let pct = (f64::from(player.tile_count)
                        / f64::from(snapshot.total_land_tiles.max(1)))
                        * 100.0;
                    (pct * 100.0).floor() / 100.0
                })
                .unwrap_or(0.0),
            "wilderness_orders_accepted": observation.wilderness_orders_accepted,
            "zoom_in_events": app.input.tutorial_zoom_in_events,
            "zoom_out_events": app.input.tutorial_zoom_out_events,
            "zoom_out_complete": zoom_out_complete,
            "zoom_in_complete": zoom_in_complete,
            "camera_zoom": app.input.camera_zoom,
            "camera_zoom_start": opening_zoom,
            "camera_zoom_floor": zoom_floor,
            "camera_zoom_target": zoom_in_target,
            "camera_zoom_ceiling": zoom_ceiling,
            "camera_target": camera_target_complete,
            "camera_target_distance": camera_target_distance,
            "camera_target_radius": camera_target_radius,
            "camera_home": camera_home,
            "camera_drag_events": app.input.tutorial_camera_drag_events,
            "camera_key_pan_events": app.input.tutorial_camera_key_pan_events,
            "troops": me.map(|player| player.troops).unwrap_or(0.0),
            "kills": me.map(|player| player.kills).unwrap_or(0),
            "defeated": observation.seen_defeated.len(),
            "defeated_faction_ids": observation.seen_defeated_faction_ids,
            "eliminated_faction_ids": observation.eliminated_faction_ids,
            "pre_defeat_faction_ids": observation.pre_defeat_faction_ids,
            "contacts": observation.seen_contacts.len(),
            "contact_faction_ids": observation.seen_contact_faction_ids,
            "attacks": observation.seen_attacks.len(),
            "attacks_by_faction_id": attacks_by_faction_id,
            "buildings": observation.seen_structures.len(),
            "cities": observation.seen_cities.len(),
            "farms": observation.seen_buildings_by_kind.get("farms").map_or(0, |ids| ids.len()),
            "factories": observation.seen_buildings_by_kind.get("factories").map_or(0, |ids| ids.len()),
            "military_camps": observation.seen_buildings_by_kind.get("military_camps").map_or(0, |ids| ids.len()),
            "trading_posts": observation.seen_buildings_by_kind.get("trading_posts").map_or(0, |ids| ids.len()),
            "ports": observation.seen_buildings_by_kind.get("ports").map_or(0, |ids| ids.len()),
            "towers": observation.seen_buildings_by_kind.get("towers").map_or(0, |ids| ids.len()),
            "sams": observation.seen_buildings_by_kind.get("sams").map_or(0, |ids| ids.len()),
            "ally_support_deliveries": observation.ally_support_deliveries,
            "support_deliveries_by_faction_id": support_deliveries_by_faction_id,
            "structure_upgrades": observation.structure_upgrades,
            "structure_levels": observation.structure_levels,
            "faction_structure_levels": observation.faction_structure_levels,
            "machinima_active": app.machinima_camera_active(),
            "city_upgrades": observation.city_upgrades,
            "city_levels": observation.city_levels,
            "port_upgrades": observation.port_upgrades,
            "port_levels": observation.port_levels,
            "resource_transfers": observation.resource_transfers,
            "resource_transfers_by_recipient_faction_id": resource_transfers_by_recipient_faction_id,
            "resource_requests": observation.resource_requests,
            "resource_requests_by_target_faction_id": observation.resource_requests_by_target_faction_id,
            "resource_requests_by_target_resources": resource_requests_by_target_resources,
            "deployed": me.is_some_and(|player| player.has_spawned),
            "match_end": snapshot.winner.is_some() || snapshot.winning_team.is_some(),
            "alliances_formed": observation.alliances_formed,
            "alliance_faction_ids": alliance_faction_ids,
            "fleets": observation.seen_fleets.len(),
            "fleets_by_type": fleets_by_type,
            "transport_fleets_by_faction_id": transport_fleets_by_faction_id,
            "nukes": observation.seen_nukes.len(),
            "elapsed_ticks": snapshot.tick,
            "elapsed_seconds": snapshot.tick as f64 * f64::from(app.sim.config.tick_rate_ms) / 1000.0,
        },
        "players": players,
    });
    // Append separately to keep the large HUD macro below its recursion limit.
    if ffa {
        payload["landing"] = guide_screen(landing);
        let live_allies: Vec<_> = me
            .into_iter()
            .flat_map(|me| me.alliances.iter())
            .filter_map(|id| {
                campaign_faction_ids?.get(id).cloned().or_else(|| {
                    (observation.boat_target == Some(*id)).then(|| format!("player_{id}"))
                })
            })
            .collect();
        // Any tribe on the border, scripted or not.
        let mut tribe_on_border = false;
        let bordering_faction_ids: Vec<_> = (|| {
            let engine = app.sim.engine.as_ref()?;
            let player = engine.state.player(my_pid)?;
            let map = &engine.state.map;
            let mut ids = std::collections::BTreeSet::new();
            for tile in player.border_tiles.ones() {
                map.for_each_neighbor(tile % map.width, tile / map.width, |nx, ny| {
                    let owner = map.owner_id(nx, ny);
                    if owner != 0 && owner != my_pid {
                        tribe_on_border = tribe_on_border
                            || engine.state.player(owner).is_some_and(|other| {
                                other.player_type == sow_core::player::PlayerType::Bot
                            });
                        if let Some(faction_id) = engine.campaign_faction_ids.get(&owner) {
                            ids.insert(faction_id.clone());
                        } else if observation.boat_target == Some(owner) {
                            ids.insert(format!("player_{owner}"));
                        }
                    }
                });
            }
            Some(ids.into_iter().collect::<Vec<_>>())
        })()
        .unwrap_or_default();
        let facts = &mut payload["facts"];
        let era_offer_open = app
            .sim
            .engine
            .as_ref()
            .and_then(|engine| engine.eras.player(my_pid))
            .is_some_and(|mine| mine.offer.is_some() && mine.offered.is_some());
        facts["era_offer_open"] = serde_json::json!(era_offer_open);
        facts["captured_building_recovering"] =
            serde_json::json!(app.sim.engine.as_ref().is_some_and(|engine| {
                engine.buildings.iter().any(|building| {
                    building.owner_id == my_pid && engine.recovering_building(building.id).is_some()
                })
            }));
        facts["era_offers_pending"] = serde_json::json!(
            app.sim
                .engine
                .as_ref()
                .map_or(0, |engine| engine.pending_era_offers(my_pid))
        );
        // Aimed once the finger lifts: the hand keeps asking for the aim while it moves.
        facts["nuke_aimed"] = serde_json::json!(
            app.sim.tutorial_observation.nuke_aimed && app.input.active_touches.is_empty()
        );
        facts["building_panel_open"] = serde_json::json!(
            app.input
                .map_context_menu
                .is_some_and(|menu| menu.view == MapContextMenuView::BuildingDetails)
        );
        facts["guide_focus"] = serde_json::json!(focus);
        // Only the way-to-the-sea lesson computes the route.
        facts["sea_route"] =
            serde_json::json!(focus == "sea" && (expand_tile.is_some() || assault_tile.is_some()));
        facts["building_anchors_ready"] = serde_json::json!(need_buildings);
        facts["boat_capacity_full"] =
            serde_json::json!(me.is_some_and(|p| p.boats_in_use >= p.boat_capacity));
        facts["camera_pan_tiles"] =
            serde_json::json!(observation.camera_pan_views * pan_tiles_per_view);
        facts["camera_pan_goal_tiles"] =
            serde_json::json!(DEPLOY_FFA_PAN_GOAL_VIEWS * pan_tiles_per_view);
        facts["free_land"] = serde_json::json!(observation.free_land);
        facts["live_allies"] = serde_json::json!(live_allies);
        facts["campaign_assault_ready_faction_ids"] =
            serde_json::json!(campaign_assault_ready_faction_ids);
        let alliance_offer_faction_ids: Vec<String> = app
            .sim
            .engine
            .as_ref()
            .map(|engine| {
                engine
                    .alliances_proposed
                    .iter()
                    .filter(|proposal| proposal.target == my_pid)
                    .filter_map(|proposal| {
                        engine.campaign_faction_ids.get(&proposal.proposer).cloned()
                    })
                    .collect()
            })
            .unwrap_or_default();
        facts["alliance_offer_faction_ids"] = serde_json::json!(alliance_offer_faction_ids);
        let resource_offer_faction_ids: Vec<String> = app
            .sim
            .engine
            .as_ref()
            .map(|engine| {
                engine
                    .resource_requests_proposed
                    .iter()
                    .filter(|req| req.target == my_pid && !req.is_trade())
                    .filter_map(|req| engine.campaign_faction_ids.get(&req.proposer).cloned())
                    .collect()
            })
            .unwrap_or_default();
        facts["resource_offer_faction_ids"] = serde_json::json!(resource_offer_faction_ids);
        facts["resource_requests_rejected_faction_ids"] =
            serde_json::json!(observation.resource_requests_rejected_faction_ids);
        facts["resource_requests_accepted_faction_ids"] =
            serde_json::json!(observation.resource_requests_accepted_faction_ids);
        facts["alliances_broken_faction_ids"] =
            serde_json::json!(observation.alliances_broken_faction_ids);
        facts["manual_emotes_by_kind"] = serde_json::json!(observation.manual_emotes_by_kind);
        facts["bordering_faction_ids"] = serde_json::json!(bordering_faction_ids);
        facts["tribe_on_border"] = serde_json::json!(tribe_on_border);
        facts["tribes_eaten"] = serde_json::json!(app.progress_session_defeats.tribes);
        facts["any_allies_count"] = serde_json::json!(me.map_or(0, |me| me.alliances.len()));
        facts["manual_builds"] = serde_json::json!(observation.manual_builds);
        facts["manual_expansions"] = serde_json::json!(observation.manual_expansions);
        facts["manual_attacks"] = serde_json::json!(observation.manual_attacks);
        facts["manual_attacks_by_faction"] = serde_json::json!(
            observation
                .manual_attacks_by_owner
                .iter()
                .filter_map(|(owner, count)| {
                    campaign_faction_ids?.get(owner).map(|role| (role, count))
                })
                .collect::<std::collections::BTreeMap<_, _>>()
        );
        let boats_in_flight = snapshot
            .fleets
            .iter()
            .filter(|fleet| {
                fleet.unit_type == sow_core::game::UnitType::TransportShip
                    && fleet.owner_id == my_pid
            })
            .count();
        facts["boats_in_flight"] = serde_json::json!(boats_in_flight);
        facts["boat_sunk"] =
            serde_json::json!(boats_in_flight == 0 && observation.boat_sunk.is_some());
        // Boats sail at one entity; it stays the lesson's target after they land.
        let boat_target = app.sim.tutorial_observation.boat_target;
        facts["boat_target_player_id"] = serde_json::json!(boat_target);
        // Boats may sail at a hero outside the roster: the lesson still waits for that one to fall.
        facts["boat_target_faction_id"] = serde_json::json!(boat_target.map(|id| {
            app.sim
                .engine
                .as_ref()
                .and_then(|engine| engine.campaign_faction_ids.get(&id).cloned())
                .unwrap_or_else(|| format!("player_{id}"))
        }));
        // Seconds until the soonest own boat lands, so the hand can say how long the wait is.
        let boat_eta_seconds = snapshot
            .fleets
            .iter()
            .filter(|fleet| {
                fleet.unit_type == sow_core::game::UnitType::TransportShip
                    && fleet.owner_id == my_pid
            })
            .filter_map(|fleet| fleet.eta_seconds)
            .fold(None, |best: Option<f32>, eta| {
                Some(best.map_or(eta, |b| b.min(eta)))
            });
        facts["boat_eta_seconds"] =
            serde_json::json!(boat_eta_seconds.map(|eta| eta.ceil() as u32));
        facts["manual_transports"] = serde_json::json!(observation.manual_transports);
        facts["manual_nukes"] = serde_json::json!(observation.manual_nukes);
        facts["has_shore"] = serde_json::json!(observation.has_shore);
    }
    payload["target_action_precise"] = target_action_screen.unwrap_or(serde_json::Value::Null);
    if let Some(facts) = payload.get_mut("facts").and_then(|v| v.as_object_mut()) {
        facts.insert(
            "incoming_attack_faction_ids".to_string(),
            serde_json::json!(observation.incoming_attack_faction_ids),
        );
        facts.insert(
            "landings".to_string(),
            serde_json::json!(observation.transport_landings),
        );
        facts.insert(
            "council_cities".to_string(),
            serde_json::json!(observation.council_cities_ready),
        );
        facts.insert(
            "warship_queues".to_string(),
            serde_json::json!(observation.warship_queues_started),
        );
        facts.insert(
            "nuke_queues".to_string(),
            serde_json::json!(observation.nuke_queues_started),
        );
        facts.insert(
            "nukes_armed".to_string(),
            serde_json::json!(observation.nukes_armed),
        );
        facts.insert(
            "nukes_by_kind".to_string(),
            serde_json::json!(observation.seen_nukes_by_kind),
        );
        facts.insert(
            "rank_target_player_id".to_string(),
            serde_json::json!(observation.rank_target_player_id),
        );
        facts.insert(
            "nuke_target_player_id".to_string(),
            serde_json::json!(observation.nuke_target_player_id),
        );
        facts.insert(
            "pan_target_player_id".to_string(),
            serde_json::json!(pan_target_player_id),
        );
        facts.insert(
            "warships_selected".to_string(),
            serde_json::json!(
                snapshot
                    .fleets
                    .iter()
                    .filter(|fleet| {
                        fleet.owner_id == my_pid
                            && fleet.unit_type == sow_core::game::UnitType::Warship
                            && fleet.troops > 0.0
                            && app
                                .ui
                                .app
                                .hud_state
                                .selected_warship_ids
                                .contains(&fleet.id)
                    })
                    .count()
            ),
        );
        facts.insert(
            "warship_move_targeting".to_string(),
            serde_json::json!(app.ui.app.hud_state.warship_move_targeting),
        );
        facts.insert(
            "warship_move_orders".to_string(),
            serde_json::json!(observation.warship_move_orders),
        );
        facts.insert(
            "warship_patrol_orders".to_string(),
            serde_json::json!(observation.warship_patrol_orders),
        );
        // Nukes other players have fired: how many are still flying, how many have landed or been
        // shot down, and whether a scripted decoy City exists to take a hit.
        let (incoming_in_flight, incoming_launched) =
            app.sim.engine.as_ref().map_or((0, 0), |engine| {
                (
                    engine
                        .projectiles
                        .iter()
                        .filter(|p| {
                            p.owner_id != my_pid
                                && p.active
                                && matches!(p.kind, sow_core::game::ProjectileKind::Nuke { .. })
                        })
                        .count() as u32,
                    engine
                        .nuke_launches
                        .iter()
                        .filter(|(id, _)| **id != my_pid)
                        .map(|(_, n)| *n)
                        .sum::<u32>(),
                )
            });
        facts.insert(
            "incoming_nukes_resolved".to_string(),
            serde_json::json!(incoming_launched.saturating_sub(incoming_in_flight)),
        );
        facts.insert(
            "decoy_city_available".to_string(),
            serde_json::json!(
                app.sim
                    .engine
                    .as_ref()
                    .is_some_and(|engine| engine.campaign_decoy_city(my_pid).is_some())
            ),
        );
        facts.insert(
            "nukes_in_flight".to_string(),
            serde_json::json!(app.sim.engine.as_ref().map_or(0, |engine| {
                engine
                    .projectiles
                    .iter()
                    .filter(|projectile| {
                        projectile.owner_id == my_pid
                            && projectile.active
                            && matches!(
                                projectile.kind,
                                sow_core::game::ProjectileKind::Nuke { .. }
                            )
                    })
                    .count()
            })),
        );
        facts.insert(
            "warship_move_settled".to_string(),
            serde_json::json!(u8::from(tutorial_warship_move_settled(app, &snapshot))),
        );
        facts.insert(
            "top_city_military_camps".to_string(),
            serde_json::json!(top_city_military_camps),
        );
        facts.insert(
            "port_site_ready".to_string(),
            serde_json::json!(u8::from(port_city_id.is_some())),
        );
        facts.insert(
            "coast_city_needed".to_string(),
            serde_json::json!(u8::from(owned_coast_tile.is_some())),
        );
        facts.insert(
            "coast_city_building".to_string(),
            serde_json::json!(tutorial_coast_city_building(app, &snapshot, my_pid)),
        );
        facts.insert(
            "deployment_active".to_string(),
            serde_json::json!(matches!(
                snapshot.phase,
                sow_core::game::GamePhase::Spawning { .. }
            )),
        );
        facts.insert(
            "leaderboard_open".to_string(),
            serde_json::json!(app.ui.show_leaderboard),
        );
        facts.insert(
            "warships_owned".to_string(),
            serde_json::json!(
                snapshot
                    .fleets
                    .iter()
                    .filter(|fleet| {
                        fleet.owner_id == my_pid
                            && fleet.unit_type == sow_core::game::UnitType::Warship
                            && fleet.troops > 0.0
                    })
                    .count()
            ),
        );
    }
    payload
}

fn player_json(
    player: &sow_core::protocol::PlayerSnapshot,
    my_pid: u16,
    total_land_tiles: u32,
    rank: Option<usize>,
) -> serde_json::Value {
    let territory_pct = (player.tile_count as f32 / total_land_tiles.max(1) as f32).clamp(0.0, 1.0);
    let mut payload = serde_json::json!({
        "id": player.id,
        "name": &player.name,
        "troops": player.troops,
        "gold": player.gold,
        "max_troops": player.max_troops,
        "tile_count": player.tile_count,
        "centroid_x": player.centroid_x,
        "centroid_y": player.centroid_y,
        "territory_pct": territory_pct,
        "is_alive": player.alive,
        "is_me": player.id == my_pid,
        "is_bot": player.player_type != sow_core::player::PlayerType::Human,
        "is_human": player.player_type == sow_core::player::PlayerType::Human,
        "leader": leader_id(player.leader),
        "avatar": &player.campaign_avatar,
        "avatar_slug": player.campaign_avatar.as_deref().filter(|slug| !slug.is_empty()).unwrap_or(player.leader.art_slug()),
                "team": player.team,
        "team_rgb": player.team.map(team_rgb_json),
        "active_emote": player.active_emote,
        "disconnected": player.disconnected,
        "traitor": player.traitor,
        "kills": player.kills,
        "deaths": player.deaths,
        "assists": player.assists,
    });
    if let Some(rank) = rank {
        payload["rank"] = serde_json::json!(rank);
    }
    payload
}

/// A-Z order that ignores case and the usual Latin accents.
fn alpha_key(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// One window of the rankings: sorted and filtered here, so the page only draws rows.
fn build_leaderboard(
    app: &SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    my_pid: u16,
) -> serde_json::Value {
    use sow_core::protocol::PlayerSnapshot;
    let view = &app.ui.leaderboard_view;
    let engine = app.sim.engine.as_ref();
    let mut trade_ships = HashMap::<u16, u32>::new();
    if let Some(engine) = engine {
        for fleet in engine.fleets.iter().filter(|fleet| {
            fleet.unit_type == sow_core::game::UnitType::TradeShip
                && fleet.captured_trade_return.is_none()
        }) {
            *trade_ships.entry(fleet.owner_id).or_default() += 1;
        }
    }
    let rates = |player_id: u16| {
        engine.and_then(|engine| {
            crate::sim::player_income_rates(
                engine,
                player_id,
                trade_ships.get(&player_id).copied().unwrap_or_default(),
            )
        })
    };
    let is_bot =
        |player: &PlayerSnapshot| player.player_type != sow_core::player::PlayerType::Human;
    let is_1v1 = snapshot
        .players
        .iter()
        .filter(|player| !is_bot(player))
        .count()
        == 2;

    // The sorts below are stable, so ties keep the territory order.
    let mut players: Vec<&PlayerSnapshot> = snapshot.players.iter().collect();
    players.sort_unstable_by(leaderboard_cmp);
    match view.sort {
        LeaderboardSort::Rank => {}
        LeaderboardSort::Troops => players.sort_by(|a, b| b.troops.total_cmp(&a.troops)),
        LeaderboardSort::Gold => players.sort_by(|a, b| b.gold.total_cmp(&a.gold)),
        LeaderboardSort::Kills => players.sort_by(|a, b| b.kills.cmp(&a.kills)),
        LeaderboardSort::Alpha => players.sort_by_cached_key(|player| alpha_key(&player.name)),
        LeaderboardSort::TroopRate | LeaderboardSort::GoldRate => {
            let by_id: HashMap<u16, f64> = players
                .iter()
                .map(|player| {
                    let rate = rates(player.id).map_or(0.0, |rates| {
                        if view.sort == LeaderboardSort::TroopRate {
                            rates.troops_per_second
                        } else {
                            rates.gold_per_second
                        }
                    });
                    (player.id, rate)
                })
                .collect();
            players.sort_by(|a, b| by_id[&b.id].total_cmp(&by_id[&a.id]));
        }
    }
    if is_1v1 {
        players.sort_by_key(|player| is_bot(player));
    }

    let query = view.query.to_lowercase();
    let matching: Vec<(usize, &PlayerSnapshot)> = players
        .into_iter()
        .enumerate()
        .filter(|&(position, player)| {
            view.team.is_none_or(|team| player.team == Some(team))
                && match view.players {
                    LeaderboardPlayers::All => true,
                    LeaderboardPlayers::Humans => !is_bot(player),
                    LeaderboardPlayers::Bots => is_bot(player),
                }
                && (query.is_empty()
                    || player.name.to_lowercase().contains(&query)
                    || format!("#{}", position + 1).contains(&query))
        })
        .collect();
    let count = view.count.min(100);
    let first = view.first.min(matching.len().saturating_sub(count));

    let my_player = snapshot.players.iter().find(|player| player.id == my_pid);
    let rows: Vec<serde_json::Value> = matching
        .iter()
        .skip(first)
        .take(count)
        .map(|&(position, player)| {
            let mut row = player_json(
                player,
                my_pid,
                snapshot.total_land_tiles,
                Some(position + 1),
            );
            // The trade button is offered only where the server would accept the transfer.
            row["can_trade"] =
                serde_json::json!(my_player.is_some_and(|me| me.can_trade_with(player)));
            if let Some(rates) = rates(player.id) {
                row["troop_rate"] = serde_json::json!(rates.troops_per_second);
                row["gold_rate"] = serde_json::json!(rates.gold_per_second);
            }
            decorate_player_avatar(&mut row, player, app);
            row
        })
        .collect();

    let team_mode = !app.sim.config.tutorial
        && (app.sim.config.game_mode == "Teams"
            || sow_core::game_config::is_coop_game_mode(&app.sim.config.game_mode));
    serde_json::json!({
        "rows": rows,
        "first": first,
        "total": matching.len(),
        "is_1v1": is_1v1,
        "has_teams": snapshot.players.iter().any(|player| player.team.is_some()),
        "teams": if team_mode { build_team_leaderboard(snapshot) } else { serde_json::json!([]) },
    })
}

/// The rankings travel alone: once a second, and at once when the panel opens or its view changes.
pub(crate) fn publish_leaderboard(app: &mut SowApp) {
    if !app.ui.show_leaderboard {
        LAST_LEADERBOARD.with(|last| last.borrow_mut().clear());
        return;
    }
    let Some(snapshot) = app.sim.current_snapshot.as_ref() else {
        return;
    };
    let now = Instant::now();
    if app.ui.leaderboard_publish_pending {
        // The page asked, so answer even when nothing moved.
        LAST_LEADERBOARD.with(|last| last.borrow_mut().clear());
    } else if app
        .ui
        .leaderboard_refresh_at
        .is_some_and(|last| now.duration_since(last) < Duration::from_secs(1))
    {
        return;
    }
    app.ui.leaderboard_refresh_at = Some(now);
    app.ui.leaderboard_publish_pending = false;
    let my_pid = app
        .sim
        .my_player_id
        .unwrap_or(app.ui.app.hud_state.my_player_id);
    let board = build_leaderboard(app, snapshot, my_pid);
    publish_json_channel(&LAST_LEADERBOARD, "SOW_leaderboard_update", &board);
}

/// Whom the deploy-phase locate button points at: my team, else the only other human (a 1v1).
fn deploy_locate(snapshot: &sow_core::protocol::SimSnapshot, my_pid: u16) -> serde_json::Value {
    let Some(me) = snapshot.players.iter().find(|player| player.id == my_pid) else {
        return serde_json::Value::Null;
    };
    if let Some(team) = me.team {
        return serde_json::json!({ "team": team, "enabled": true });
    }
    let mut rivals = snapshot.players.iter().filter(|player| {
        player.id != my_pid && player.player_type == sow_core::player::PlayerType::Human
    });
    match (rivals.next(), rivals.next()) {
        (Some(rival), None) => {
            serde_json::json!({ "player_id": rival.id, "enabled": rival.tile_count > 0 })
        }
        _ => serde_json::Value::Null,
    }
}

/// A team's map color as 0-255 RGB, the tint the HUD shows for that team.
fn team_rgb_json(team: sow_core::protocol::Team) -> serde_json::Value {
    let [r, g, b] = sow_core::player::team_territory_rgb(team);
    let channel = |value: f32| (value * 255.0).round() as u8;
    serde_json::json!([channel(r), channel(g), channel(b)])
}

fn build_team_leaderboard(snapshot: &sow_core::protocol::SimSnapshot) -> serde_json::Value {
    let mut teams: BTreeMap<sow_core::protocol::Team, (u32, u32)> = BTreeMap::new();
    for player in &snapshot.players {
        let Some(team) = player.team else {
            continue;
        };
        let totals = teams.entry(team).or_default();
        totals.1 = totals.1.saturating_add(1);
        if player.alive && player.tile_count > 0 {
            totals.0 = totals.0.saturating_add(player.tile_count);
        }
    }

    let mut teams: Vec<_> = teams.into_iter().collect();
    teams.sort_unstable_by(|(team_a, (tiles_a, _)), (team_b, (tiles_b, _))| {
        tiles_b.cmp(tiles_a).then_with(|| team_a.cmp(team_b))
    });

    serde_json::Value::Array(
        teams
            .into_iter()
            .map(|(team, (tile_count, members))| {
                serde_json::json!({
                    "team": team,
                    "team_rgb": team_rgb_json(team),
                    "tile_count": tile_count,
                    "territory_pct": (tile_count as f32 / snapshot.total_land_tiles.max(1) as f32).clamp(0.0, 1.0),
                    "members": members,
                })
            })
            .collect(),
    )
}

fn hover_combat_multiplier(
    engine: &sow_core::engine::SowEngine,
    attacker_id: u16,
    defender_id: u16,
    fallback_army: f64,
    calculate: fn(&sow_core::game::GameState, u16, u16, f64) -> f64,
) -> f64 {
    let (mut weighted_total, mut army_total) = (0.0, 0.0);
    for attack in engine.attacks.iter().filter(|attack| {
        attack.owner_id == attacker_id && attack.target_owner == defender_id && !attack.retreating
    }) {
        let army = attack.troops;
        if !army.is_finite() || army <= 0.0 {
            continue;
        }
        weighted_total += calculate(&engine.state, attacker_id, defender_id, army) * army;
        army_total += army;
    }
    if army_total > 0.0 {
        weighted_total / army_total
    } else {
        calculate(
            &engine.state,
            attacker_id,
            defender_id,
            fallback_army.max(0.0),
        )
    }
}

fn build_hover_payload(
    snapshot: &sow_core::protocol::SimSnapshot,
    engine: &sow_core::engine::SowEngine,
    owner_id: u16,
    my_pid: u16,
    era: Option<(u8, &'static str)>,
) -> serde_json::Value {
    let Some(player) = snapshot.players.iter().find(|player| player.id == owner_id) else {
        return serde_json::Value::Null;
    };
    let me = snapshot.players.iter().find(|player| player.id == my_pid);
    let mut city_levels = 0u32;
    let mut trading_post_levels = 0u32;
    let mut port_levels = 0u32;
    let mut tower_levels = 0u32;
    let mut military_camp_levels = 0u32;
    let mut farm_levels = 0u32;
    let mut factory_levels = 0u32;
    let mut sam_levels = 0u32;
    let mut missile_silo_levels = 0u32;
    let mut city_art_level = 1u8;
    let mut trading_post_art_level = 1u8;
    let mut port_art_level = 1u8;
    let mut tower_art_level = 1u8;
    let mut military_camp_art_level = 1u8;
    let mut farm_art_level = 1u8;
    let mut factory_art_level = 1u8;
    let mut sam_art_level = 1u8;
    let mut missile_silo_art_level = 1u8;
    for building in &snapshot.buildings {
        if building.owner_id != owner_id {
            continue;
        }
        let active_level = building.active_level();
        let levels = u32::from(active_level.max(1));
        let art_level = active_level.max(1);
        match building.kind {
            sow_core::game::BuildingKind::City => {
                city_levels += levels;
                city_art_level = city_art_level.max(art_level);
            }
            sow_core::game::BuildingKind::TradingPost => {
                trading_post_levels += levels;
                trading_post_art_level = trading_post_art_level.max(art_level);
            }
            sow_core::game::BuildingKind::Port => {
                port_levels += levels;
                port_art_level = port_art_level.max(art_level);
            }
            sow_core::game::BuildingKind::Tower => {
                if active_level >= sow_core::game::BuildingKind::STRATEGIC_LEVEL {
                    sam_levels += levels;
                    sam_art_level =
                        sam_art_level.max(sow_core::game::BuildingKind::strategic_tier(art_level));
                } else {
                    tower_levels += levels;
                    tower_art_level = tower_art_level.max(art_level);
                }
            }
            sow_core::game::BuildingKind::MilitaryCamp => {
                if active_level >= sow_core::game::BuildingKind::STRATEGIC_LEVEL {
                    missile_silo_levels += levels;
                    missile_silo_art_level = missile_silo_art_level
                        .max(sow_core::game::BuildingKind::strategic_tier(art_level));
                } else {
                    military_camp_levels += levels;
                    military_camp_art_level = military_camp_art_level.max(art_level);
                }
            }
            sow_core::game::BuildingKind::Farm => {
                farm_levels += levels;
                farm_art_level = farm_art_level.max(art_level);
            }
            sow_core::game::BuildingKind::Factory => {
                factory_levels += levels;
                factory_art_level = factory_art_level.max(art_level);
            }
            sow_core::game::BuildingKind::SAM => {
                sam_levels += levels;
                sam_art_level = sam_art_level.max(art_level);
            }
            sow_core::game::BuildingKind::MissileSilo => {
                missile_silo_levels += levels;
                missile_silo_art_level = missile_silo_art_level.max(art_level);
            }
        }
    }
    let mut payload = player_json(player, my_pid, snapshot.total_land_tiles, None);
    payload["color"] = serde_json::json!(format!(
        "rgb({}, {}, {})",
        (player.color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (player.color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (player.color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
    ));
    payload["is_allied"] = serde_json::json!(me.is_some_and(|me| {
        owner_id != my_pid
            && (me.alliances.contains(&owner_id) || (me.team.is_some() && me.team == player.team))
    }));
    payload["city_levels"] = serde_json::json!(city_levels);
    payload["farm_levels"] = serde_json::json!(farm_levels);
    payload["factory_levels"] = serde_json::json!(factory_levels);
    payload["trading_post_levels"] = serde_json::json!(trading_post_levels);
    payload["port_levels"] = serde_json::json!(port_levels);
    payload["tower_levels"] = serde_json::json!(tower_levels);
    payload["sam_levels"] = serde_json::json!(sam_levels);
    payload["military_camp_levels"] = serde_json::json!(military_camp_levels);
    payload["missile_silo_levels"] = serde_json::json!(missile_silo_levels);
    payload["building_art_levels"] = serde_json::json!({
        "city": city_art_level,
        "farm": farm_art_level,
        "factory": factory_art_level,
        "trading_post": trading_post_art_level,
        "port": port_art_level,
        "tower": tower_art_level,
        "sam": sam_art_level,
        "military_camp": military_camp_art_level,
        "missile_silo": missile_silo_art_level,
    });
    let trade_ships = engine
        .fleets
        .iter()
        .filter(|fleet| {
            fleet.owner_id == owner_id
                && fleet.unit_type == sow_core::game::UnitType::TradeShip
                && fleet.captured_trade_return.is_none()
        })
        .count()
        .min(u32::MAX as usize) as u32;
    if let Some(rates) =
        sow_core::execution::income_rates::player_income_rates(engine, owner_id, trade_ships)
    {
        payload["troops_per_second"] = serde_json::json!(rates.troops_per_second);
        payload["gold_per_second"] = serde_json::json!(rates.gold_per_second);
    }
    if let Some(owner) = engine.state.player(owner_id) {
        let is_enemy = |candidate: &sow_core::player::Player| {
            candidate.id != owner_id
                && candidate.alive
                && candidate.tile_count > 0
                && !(owner.team.is_some() && owner.team == candidate.team)
                && !owner.alliances.contains(&candidate.id)
                && !candidate.alliances.contains(&owner_id)
        };
        let matchup = engine
            .state
            .player(my_pid)
            .filter(|candidate| is_enemy(candidate))
            .or_else(|| {
                engine
                    .state
                    .players
                    .iter()
                    .filter(|candidate| is_enemy(candidate))
                    .max_by(|a, b| a.troops.total_cmp(&b.troops))
            });
        if let Some(matchup) = matchup {
            payload["attack_multiplier"] = serde_json::json!(hover_combat_multiplier(
                engine,
                owner_id,
                matchup.id,
                owner.troops,
                sow_core::execution::combat::attack_strength,
            ));
            payload["defense_multiplier"] = serde_json::json!(hover_combat_multiplier(
                engine,
                matchup.id,
                owner_id,
                matchup.troops,
                sow_core::execution::combat::defense_strength,
            ));
        }
    }
    if let Some((era_index, era_key)) = era {
        payload["era_index"] = serde_json::json!(era_index);
        payload["era_key"] = serde_json::json!(era_key);
    }
    payload
}

fn cached_hover_payload(
    snapshot: &sow_core::protocol::SimSnapshot,
    engine: &sow_core::engine::SowEngine,
    hover_bucket: u64,
    owner_id: u16,
    my_pid: u16,
    era: Option<(u8, &'static str)>,
) -> serde_json::Value {
    if owner_id == 0 {
        return serde_json::Value::Null;
    }
    let era_idx = era.map(|(index, _)| index);
    LAST_WEB_HOVER_PAYLOAD.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((bucket, cached_owner, cached_pid, cached_era, payload)) = cache.as_ref() {
            if *bucket == hover_bucket
                && *cached_owner == owner_id
                && *cached_pid == my_pid
                && *cached_era == era_idx
            {
                return payload.clone();
            }
        }
        let payload = build_hover_payload(snapshot, engine, owner_id, my_pid, era);
        *cache = Some((hover_bucket, owner_id, my_pid, era_idx, payload.clone()));
        payload
    })
}

fn cached_inbox_payload(
    app: &SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    my_pid: u16,
    tick_rate_ms: f64,
    alliance_only: bool,
) -> serde_json::Value {
    let avatar_rev = app.ui.nameplates.avatar_revision;
    LAST_WEB_INBOX_PAYLOAD.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((tick, cached_pid, cached_alliance_only, cached_avatar_rev, payload)) =
            cache.as_ref()
        {
            if *tick == snapshot.tick
                && *cached_pid == my_pid
                && *cached_alliance_only == alliance_only
                && *cached_avatar_rev == avatar_rev
            {
                return payload.clone();
            }
        }
        let payload = build_inbox(app, snapshot, my_pid, tick_rate_ms, alliance_only);
        *cache = Some((
            snapshot.tick,
            my_pid,
            alliance_only,
            avatar_rev,
            payload.clone(),
        ));
        payload
    })
}

fn build_inbox(
    app: &SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    my_pid: u16,
    tick_rate_ms: f64,
    alliance_only: bool,
) -> serde_json::Value {
    const MAX_CLOSED_INBOX_PAYLOAD: usize = 8;
    const MAX_OPEN_INBOX_PAYLOAD: usize = 48;

    let Some(me) = snapshot.players.iter().find(|player| player.id == my_pid) else {
        return serde_json::Value::Array(Vec::new());
    };
    let tick_ms = if tick_rate_ms.is_finite() && tick_rate_ms > 0.0 {
        tick_rate_ms
    } else {
        100.0
    };
    let alliance_ttl_seconds =
        f64::from(sow_core::diplomacy::ALLIANCE_REQUEST_TTL_TICKS) * tick_ms / 1000.0;
    let total_items = me.alliance_requests.len()
        + if alliance_only {
            0
        } else {
            me.resource_requests.len() + me.help_calls.len()
        };
    if total_items == 0 {
        return serde_json::Value::Array(Vec::new());
    }
    let payload_cap = if alliance_only {
        MAX_CLOSED_INBOX_PAYLOAD
    } else {
        MAX_OPEN_INBOX_PAYLOAD
    };
    let players_by_id: Option<HashMap<u16, &sow_core::protocol::PlayerSnapshot>> =
        (total_items > 4).then(|| {
            snapshot
                .players
                .iter()
                .map(|player| (player.id, player))
                .collect()
        });
    let find_player = |id: u16| -> Option<&sow_core::protocol::PlayerSnapshot> {
        if let Some(map) = &players_by_id {
            map.get(&id).copied()
        } else {
            snapshot.players.iter().find(|player| player.id == id)
        }
    };

    let mut alliance_entries: Vec<(&sow_core::protocol::PlayerSnapshot, u32)> =
        Vec::with_capacity(me.alliance_requests.len());
    for requester_id in &me.alliance_requests {
        if let Some(requester) = find_player(*requester_id) {
            let remaining_ticks = me
                .alliance_request_timers
                .get(requester_id)
                .copied()
                .unwrap_or(sow_core::diplomacy::ALLIANCE_REQUEST_TTL_TICKS);
            alliance_entries.push((requester, remaining_ticks));
        }
    }
    if alliance_entries.len() > payload_cap {
        alliance_entries.sort_by(|a, b| {
            b.0.can_express_emote
                .cmp(&a.0.can_express_emote)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.0.id.cmp(&b.0.id))
        });
    }

    let mut requests = Vec::with_capacity(total_items.min(payload_cap));
    let alliance_limit = if alliance_only {
        payload_cap
    } else if me.resource_requests.is_empty() && me.help_calls.is_empty() {
        payload_cap
    } else {
        // Reserve room for aid requests when the drawer is open and both categories are present.
        payload_cap / 2
    };
    for (requester, remaining_ticks) in alliance_entries.iter().take(alliance_limit.max(1)) {
        let remaining_seconds = f64::from(*remaining_ticks) * tick_ms / 1000.0;
        let mut row = serde_json::json!({
            "kind": "alliance",
            "requester_id": requester.id,
            "name": &requester.name,
            "avatar": sow_core::player::avatar_identity(requester),
            "active": requester.alive,
            "is_renewal": me.alliances.contains(&requester.id),
            "remaining_seconds": remaining_seconds,
            "ttl_seconds": alliance_ttl_seconds,
        });
        decorate_player_avatar(&mut row, requester, app);
        requests.push(row);
    }
    if !alliance_only && requests.len() < payload_cap {
        let resource_ttl_seconds =
            f64::from(sow_core::diplomacy::RESOURCE_REQUEST_TTL_TICKS) * tick_ms / 1000.0;
        let help_ttl_seconds =
            f64::from(sow_core::diplomacy::HELP_CALL_TTL_TICKS) * tick_ms / 1000.0;
        let mut aid_items: Vec<(bool, u32, u16, bool, usize)> =
            Vec::with_capacity(me.resource_requests.len() + me.help_calls.len());
        for (index, request) in me.resource_requests.iter().enumerate() {
            if let Some(requester) = find_player(request.requester) {
                aid_items.push((
                    requester.can_express_emote,
                    request.remaining_ticks,
                    requester.id,
                    false,
                    index,
                ));
            }
        }
        for (index, call) in me.help_calls.iter().enumerate() {
            if let Some(caller) = find_player(call.caller) {
                aid_items.push((
                    caller.can_express_emote,
                    call.remaining_ticks,
                    caller.id,
                    true,
                    index,
                ));
            }
        }
        let aid_remaining = payload_cap - requests.len();
        if aid_items.len() > aid_remaining {
            aid_items.sort_by(|a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.2.cmp(&b.2))
            });
        }
        for (_, _, _, is_help, index) in aid_items.into_iter().take(aid_remaining) {
            if is_help {
                let call = &me.help_calls[index];
                let Some(caller) = find_player(call.caller) else {
                    continue;
                };
                let remaining_seconds = f64::from(call.remaining_ticks) * tick_ms / 1000.0;
                let mut avatar = serde_json::to_value(sow_core::player::avatar_identity(caller))
                    .unwrap_or_else(|_| serde_json::json!({ "kind": "fallback" }));
                if let serde_json::Value::Object(ref mut map) = avatar {
                    map.insert(
                        "expression".into(),
                        serde_json::json!(sow_core::emote::AvatarExpression::Fear),
                    );
                }
                let mut row = serde_json::json!({
                    "kind": "help",
                    "call_id": call.call_id,
                    "requester_id": caller.id,
                    "name": &caller.name,
                    "avatar": avatar,
                    "active": caller.alive,
                    "remaining_seconds": remaining_seconds,
                    "ttl_seconds": help_ttl_seconds,
                    "gold": call.suggested_gold,
                    "troops": call.suggested_troops,
                    "pay_gold": 0.0,
                    "pay_troops": 0.0,
                });
                decorate_player_avatar(&mut row, caller, app);
                requests.push(row);
            } else {
                let request = &me.resource_requests[index];
                let Some(requester) = find_player(request.requester) else {
                    continue;
                };
                let remaining_seconds = f64::from(request.remaining_ticks) * tick_ms / 1000.0;
                let mut row = serde_json::json!({
                    "kind": "resources",
                    "requester_id": requester.id,
                    "name": &requester.name,
                    "avatar": sow_core::player::avatar_identity(requester),
                    "active": requester.alive,
                    "remaining_seconds": remaining_seconds,
                    "ttl_seconds": resource_ttl_seconds,
                    "gold": request.gold,
                    "troops": request.troops,
                    "pay_gold": request.pay_gold,
                    "pay_troops": request.pay_troops,
                });
                decorate_player_avatar(&mut row, requester, app);
                requests.push(row);
            }
        }
        // If aid didn't fill the remaining budget, top up with any extra alliance rows.
        if requests.len() < payload_cap && alliance_entries.len() > alliance_limit {
            let extra = payload_cap - requests.len();
            for (requester, remaining_ticks) in
                alliance_entries.iter().skip(alliance_limit).take(extra)
            {
                let remaining_seconds = f64::from(*remaining_ticks) * tick_ms / 1000.0;
                let mut row = serde_json::json!({
                    "kind": "alliance",
                    "requester_id": requester.id,
                    "name": &requester.name,
                    "avatar": sow_core::player::avatar_identity(requester),
                    "active": requester.alive,
                    "is_renewal": me.alliances.contains(&requester.id),
                    "remaining_seconds": remaining_seconds,
                    "ttl_seconds": alliance_ttl_seconds,
                });
                decorate_player_avatar(&mut row, requester, app);
                requests.push(row);
            }
        }
    }
    serde_json::Value::Array(requests)
}

fn arsenal_kind_str(kind: sow_core::game::CityArsenalKind) -> &'static str {
    match kind {
        sow_core::game::CityArsenalKind::Warship => "Warship",
        sow_core::game::CityArsenalKind::Nuke => "Nuke",
        sow_core::game::CityArsenalKind::AntiNuke => "AntiNuke",
    }
}

fn building_metric_stat_key(
    kind: sow_core::game::BuildingKind,
    metric: &crate::ui::building_panel::BuildingMetric,
) -> &'static str {
    use sow_core::game::BuildingKind;

    let icon = metric.icon_name();
    let unit = metric.unit;
    match (icon, unit) {
        ("gold", "/s") => "gold",
        ("gold", " / trip") => "cart_stop_bonus",
        ("troops", "/s") => "troops",
        ("troops", " cap") => "reserve",
        ("troops", "") if kind == BuildingKind::City => "reinforcements",
        ("boat", " docks") => "docks",
        ("boat", "") => "fleet",
        ("speed", "%") => match kind {
            BuildingKind::TradingPost => "travel",
            BuildingKind::MilitaryCamp => "capture",
            _ => "speed",
        },
        ("shield", " heal/s") => "repair",
        ("shield", "/min") => "fire_rate",
        ("shield", "% tower defense" | "%") => "defense",
        ("shield", "")
            if matches!(kind, BuildingKind::City | BuildingKind::Tower) && metric.prefix == "×" =>
        {
            "resistance"
        }
        ("shield", "") => "charges",
        ("range", _) => "range",
        ("radiation", "") => "charges",
        _ => "",
    }
}

fn merged_metrics_json(
    kind: sow_core::game::BuildingKind,
    current: &[crate::ui::building_panel::BuildingMetric],
    gains: Option<&[crate::ui::building_panel::BuildingMetric]>,
) -> Vec<serde_json::Value> {
    let gains = gains.unwrap_or(&[]);
    let mut used = vec![false; gains.len()];
    let mut out = Vec::with_capacity(current.len() + gains.len());

    for metric in current {
        let matched_gain = gains
            .iter()
            .enumerate()
            .find(|&(idx, candidate)| {
                !used[idx] && candidate.icon == metric.icon && candidate.unit == metric.unit
            })
            .map(|(idx, candidate)| {
                used[idx] = true;
                candidate.label()
            })
            .filter(|label| !label.is_empty());
        let mut item = serde_json::json!({
            "icon": metric.icon_name(),
            "label": metric.label(),
            "stat_key": building_metric_stat_key(kind, metric),
        });
        if let Some(gain) = matched_gain {
            item["gain"] = serde_json::Value::String(gain);
        }
        out.push(item);
    }

    for (idx, gain) in gains.iter().enumerate() {
        if used[idx] {
            continue;
        }
        let label = gain.label();
        if label.is_empty() {
            continue;
        }
        out.push(serde_json::json!({
            "icon": gain.icon_name(),
            "label": "",
            "gain": label,
            "stat_key": building_metric_stat_key(kind, gain),
        }));
    }

    out
}

fn hovered_building_preview_payload(
    app: &SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    tile_idx: u32,
    my_pid: u16,
) -> Option<serde_json::Value> {
    let building_details_tile = app
        .input
        .map_context_menu
        .filter(|menu| menu.view == MapContextMenuView::BuildingDetails)
        .map(|menu| menu.tile_idx);
    if building_details_tile == Some(tile_idx) {
        return None;
    }

    let building = snapshot
        .buildings
        .iter()
        .find(|building| {
            building.tile_idx == tile_idx
                && building.owner_id == my_pid
                && building.kind == sow_core::game::BuildingKind::City
        })
        .or_else(|| {
            snapshot
                .buildings
                .iter()
                .find(|building| building.tile_idx == tile_idx && building.owner_id == my_pid)
        })?;
    let panel = app.building_panel_at_tile(tile_idx)?;
    if panel.current_chips.is_empty() && panel.chips.is_empty() {
        return None;
    }
    let current_level = building.active_level();
    let is_upgrade = panel.upgrade.is_some();
    let level = panel
        .upgrade
        .map_or(current_level, |offer| offer.next_level);
    let gains = panel.upgrade.is_some().then_some(panel.chips.as_slice());
    Some(serde_json::json!({
        "kind": panel.kind.as_str(),
        "current_level": current_level,
        "level": level,
        "is_upgrade": is_upgrade,
        "metrics": merged_metrics_json(panel.kind, &panel.current_chips, gains),
    }))
}

/// "Upgrade all" button state: buildings raised now, their price, and the price of taking
/// everything in scope to its maximum. `None` when nothing in scope can go up.
fn upgrade_all_payload(
    plan: &sow_core::intent::upgrade_all::UpgradeAllPlan,
) -> Option<serde_json::Value> {
    (plan.upgradable > 0 && plan.next_cost > 0.0).then(|| {
        serde_json::json!({
            "count": plan.steps.len(),
            "upgradable_count": plan.upgradable,
            "cost": plan.cost,
            "next_cost": plan.next_cost,
            "full_cost": plan.full_cost,
            "enabled": !plan.steps.is_empty(),
        })
    })
}

fn building_detail_payload(
    app: &SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    building: &sow_core::protocol::BuildingSnapshot,
    screen_scale: f32,
) -> serde_json::Value {
    use sow_core::game::{BuildingKind, CityArsenalKind};

    let ([anchor_x, anchor_y], anchor_radius) =
        crate::render::world::overlays::building_screen_anchor_and_radius(
            building.kind,
            building.tile_idx,
            app.sim.map_w,
            &app.input,
            screen_scale,
        );
    let panel = app
        .building_panel()
        .filter(|panel| panel.tile_idx == building.tile_idx);
    let mut chips = panel
        .as_ref()
        .map(|panel| {
            let gains = panel.upgrade.is_some().then_some(panel.chips.as_slice());
            merged_metrics_json(panel.kind, &panel.current_chips, gains)
        })
        .unwrap_or_default();
    let level = building.active_level();
    let sam_card_charges = app
        .sim
        .engine
        .as_ref()
        .and_then(|engine| engine.state.player(building.owner_id))
        .map_or(0, |player| player.era_bonus.sam_charges);
    let charge_cap = match building.kind {
        BuildingKind::MissileSilo | BuildingKind::SAM => level,
        BuildingKind::Tower => match BuildingKind::strategic_tier(level) {
            0 => 0,
            tier => tier.saturating_add(sam_card_charges),
        },
        BuildingKind::MilitaryCamp => BuildingKind::strategic_tier(level),
        _ => 0,
    };
    if charge_cap > 0
        && let Some(engine) = app.sim.engine.as_ref()
    {
        let charges = engine.nuclear_charges(building.id, charge_cap);
        chips.push(serde_json::json!({
            "icon": "radiation",
            "label": format!("{charges}/{charge_cap}"),
            "stat_key": "charges",
        }));
        let wait = engine.nuclear_wait_ticks(building.id);
        if wait > 0 {
            chips.push(serde_json::json!({
                "icon": "clock",
                "label": format!("{:.1}s", f64::from(wait) * f64::from(app.sim.config.tick_rate_ms) / 1000.0),
                "stat_key": "build_time",
            }));
        }
    }
    let upgrade = panel.as_ref().and_then(|panel| panel.upgrade).map(|offer| {
        serde_json::json!({
            "next_level": offer.next_level,
            "cost": offer.cost,
            "seconds": offer.seconds,
            "affordable": offer.affordable,
            "enabled": offer.enabled,
            "max": offer.max_offer.map(|max| serde_json::json!({
                "target_level": max.target_level,
                "cost": max.cost,
                "seconds": max.seconds,
                "is_cap_max": max.is_cap_max,
            })),
        })
    });
    let tick_ms = f64::from(app.sim.config.tick_rate_ms);
    let my_id = building.owner_id;
    let player = snapshot.players.iter().find(|p| p.id == my_id);
    let gold = player.map_or(0.0, |p| p.gold);
    let leader = player.map_or_default(|p| p.leader);
    let construction = if building.under_construction {
        let is_city_foundation =
            building.kind == BuildingKind::City && building.active_level() == 0;
        let rem_secs = (f64::from(building.ticks_until_complete) * tick_ms / 1000.0).max(0.0);
        let prog = crate::render::world::overlays::construction_progress(
            building.kind,
            building.active_level(),
            building.reserved_level(),
            building.ticks_until_complete,
            app.sim.config.tutorial,
        )
        .unwrap_or(0.0);
        Some(serde_json::json!({
            "kind": building.kind.as_str(),
            "active_level": building.active_level(),
            "target_level": if is_city_foundation { building.reserved_level() } else { building.level.max(1) },
            "remaining_seconds": rem_secs,
            "progress": prog,
            "is_city_foundation": is_city_foundation,
        }))
    } else if let Some(arsenal) = building.arsenal_build {
        let total = arsenal.total_ticks.max(1);
        let rem_secs = (f64::from(arsenal.ticks_until_complete) * tick_ms / 1000.0).max(0.0);
        let prog =
            (1.0 - f64::from(arsenal.ticks_until_complete) / f64::from(total)).clamp(0.0, 1.0);
        Some(serde_json::json!({
            "kind": arsenal_kind_str(arsenal.kind),
            "active_level": 0,
            "target_level": 1,
            "remaining_seconds": rem_secs,
            "progress": prog,
            "is_city_foundation": false,
        }))
    } else {
        None
    };

    let remaining_seconds = construction
        .as_ref()
        .and_then(|c| c.get("remaining_seconds").and_then(|v| v.as_f64()))
        .or_else(|| panel.as_ref().and_then(|panel| panel.remaining_seconds));
    let progress = construction
        .as_ref()
        .and_then(|c| c.get("progress").and_then(|v| v.as_f64()))
        .or_else(|| {
            panel
                .as_ref()
                .and_then(|panel| panel.progress.map(f64::from))
        });
    let under_construction = building.under_construction || construction.is_some();

    let coastal = building.kind == BuildingKind::Port
        && app.structure_touches_water(BuildingKind::Port, building.tile_idx);
    let railway_connected = snapshot
        .railway_tracks
        .iter()
        .any(|track| track.from_node_id == building.id || track.to_node_id == building.id);
    let visual_level = crate::render::world::overlays::building_visual_level(building);

    let production = match building.kind {
        BuildingKind::Port if building.active_level() >= 1 => {
            let queued_warships: u32 = snapshot
                .buildings
                .iter()
                .filter(|candidate| candidate.owner_id == my_id)
                .map(|candidate| {
                    candidate.warship_queue.len().max(usize::from(
                        candidate
                            .arsenal_build
                            .is_some_and(|build| build.kind == CityArsenalKind::Warship),
                    )) as u32
                })
                .sum();
            let owned_warships = snapshot
                .fleets
                .iter()
                .filter(|fleet| {
                    fleet.owner_id == my_id && fleet.unit_type == sow_core::game::UnitType::Warship
                })
                .count() as u32
                + queued_warships;
            let era_bonus = app
                .sim
                .engine
                .as_ref()
                .and_then(|engine| engine.state.player(my_id))
                .map(|player| player.era_bonus)
                .unwrap_or_default();
            let cost = sow_core::building::city_arsenal_cost_gold(
                CityArsenalKind::Warship,
                owned_warships,
                leader,
                &era_bonus,
                &app.sim.config,
            );
            let seconds = (f64::from(CityArsenalKind::Warship.duration_ticks()) * tick_ms / 1000.0)
                .ceil() as u32;
            let campaign_unlocked =
                app.campaign_action_unlocked(sow_core::campaign::CampaignAction::Warship);
            let capacity_ok = player.is_some_and(|p| {
                p.boats_in_use.saturating_add(queued_warships)
                    < p.boat_capacity
                        .saturating_sub(sow_core::warp_fleet::transport_slot_reserve(
                            p.boat_capacity,
                        ))
            });
            let queue_items: Vec<serde_json::Value> = if !building.warship_queue.is_empty() {
                building
                    .warship_queue
                    .iter()
                    .enumerate()
                    .map(|(idx, item)| {
                        let total = item.total_ticks.max(1);
                        let rem_secs =
                            (f64::from(item.ticks_until_complete) * tick_ms / 1000.0).max(0.0);
                        let prog = (1.0 - f64::from(item.ticks_until_complete) / f64::from(total))
                            .clamp(0.0, 1.0);
                        serde_json::json!({
                            "index": idx,
                            "remaining_seconds": rem_secs,
                            "progress": prog,
                            "paid_gold": item.paid_gold(),
                        })
                    })
                    .collect()
            } else if let Some(item) = building
                .arsenal_build
                .filter(|b| b.kind == CityArsenalKind::Warship)
            {
                let total = item.total_ticks.max(1);
                let rem_secs = (f64::from(item.ticks_until_complete) * tick_ms / 1000.0).max(0.0);
                let prog =
                    (1.0 - f64::from(item.ticks_until_complete) / f64::from(total)).clamp(0.0, 1.0);
                vec![serde_json::json!({
                    "index": 0,
                    "remaining_seconds": rem_secs,
                    "progress": prog,
                    "paid_gold": item.paid_gold(),
                })]
            } else {
                Vec::new()
            };
            let queue_len = queue_items.len();
            let queue_max = sow_core::building::MAX_WARSHIP_QUEUE;
            let queue_full = queue_len >= queue_max;
            let (max_count, max_cost) = app
                .sim
                .engine
                .as_ref()
                .and_then(|engine| engine.max_affordable_warships(my_id, building.id, gold))
                .unwrap_or((0, 0.0));
            let affordable = cost.is_finite() && gold >= cost;
            Some(serde_json::json!({
                "warship": {
                    "campaign_unlocked": campaign_unlocked,
                    "capacity_ok": capacity_ok,
                    "queue_len": queue_len,
                    "queue_max": queue_max,
                    "queue_full": queue_full,
                    "queue": queue_items,
                    "max_count": max_count,
                    "max_cost": max_cost,
                    "cost": cost,
                    "seconds": seconds,
                    "affordable": affordable,
                    "enabled": campaign_unlocked && capacity_ok && !queue_full && affordable,
                }
            }))
        }
        _ => None,
    };

    let (city_radius, district_options, districts, upgrade_all_max) = if building.kind
        == BuildingKind::City
    {
        let map_w = app.sim.map_w.max(1);
        let city_level = building.active_level();
        let radius = if city_level > 0 {
            sow_core::building::city_construction_radius(city_level, &app.sim.config)
        } else {
            0
        };
        let cx = building.tile_idx % map_w;
        let cy = building.tile_idx / map_w;
        let all_cities =
            sow_core::building::city_anchors_from_snapshots(&snapshot.buildings, map_w);
        let has_coastal_site = if city_level > 0 {
            app.sim.engine.as_ref().is_some_and(|engine| {
                let map = &engine.state.map;
                let min_x = cx.saturating_sub(radius);
                let max_x = (cx + radius).min(map.width.saturating_sub(1));
                let min_y = cy.saturating_sub(radius);
                let max_y = (cy + radius).min(map.height.saturating_sub(1));
                (min_y..=max_y).any(|y| {
                    (min_x..=max_x).any(|x| {
                        sow_core::building::owning_city_for_coord(
                            my_id,
                            x,
                            y,
                            &all_cities,
                            &app.sim.config,
                        )
                        .is_some_and(|owner_city| owner_city.id == building.id)
                            && map.owner_id(x, y) == my_id
                            && sow_core::building::structure_footprint_touches_water(
                                BuildingKind::Port,
                                x,
                                y,
                                map.width,
                                map.height,
                                |fx, fy| map.terrain[(fy * map.width + fx) as usize].as_byte(),
                            )
                    })
                })
            })
        } else {
            false
        };
        let kind_limit = sow_core::building::city_district_kind_limit(city_level);
        // Unlimited per-kind caps are reported as limit 0 so the shell hides the counter.
        let limit = if kind_limit == u32::MAX {
            0
        } else {
            kind_limit
        };
        let options: Vec<serde_json::Value> = BuildingKind::ACTIVE_DISTRICTS
            .iter()
            .map(|&kind| {
                let count = if city_level > 0 {
                    snapshot
                        .buildings
                        .iter()
                        .filter(|d| {
                            d.id != building.id
                                && d.owner_id == my_id
                                && d.kind == kind
                                && sow_core::building::owning_city_for_coord(
                                    my_id,
                                    d.tile_idx % map_w,
                                    d.tile_idx / map_w,
                                    &all_cities,
                                    &app.sim.config,
                                )
                                .is_some_and(|owner_city| owner_city.id == building.id)
                        })
                        .count() as u32
                } else {
                    0
                };
                let at_limit = city_level >= 1 && kind_limit != u32::MAX && count >= kind_limit;
                let (foundation_level, cost) = app
                    .building_foundation_quote_at(kind, building.tile_idx)
                    .unwrap_or((
                        app.building_foundation_level(kind),
                        app.ui.app.hud_state.building_costs[kind as usize],
                    ));
                let unlocked = app.campaign_building_max_level(kind) >= 1;
                let coastal_ok = kind != BuildingKind::Port || has_coastal_site;
                let affordable = cost.is_finite() && gold >= cost;
                serde_json::json!({
                    "kind": kind.as_str(),
                    "cost": cost,
                    "foundation_level": foundation_level,
                    "count": count,
                    "limit": limit,
                    "at_limit": at_limit,
                    "pending": app.ui.app.hud_state.automatic_district_order
                        .is_some_and(|(order, _)| order.city_id == Some(building.id) && order.kind == kind),
                    "unlocked": unlocked,
                    "coast_required": kind == BuildingKind::Port && !has_coastal_site,
                    "affordable": affordable,
                    "enabled": app.ui.app.hud_state.automatic_district_order.is_none()
                        && city_level >= 1 && !at_limit && unlocked && coastal_ok && affordable,
                })
            })
            .collect();
        let covered_districts: Vec<serde_json::Value> = if city_level > 0 {
            snapshot
                .buildings
                .iter()
                .filter(|d| {
                    d.id != building.id
                        && d.owner_id == my_id
                        && d.kind.is_non_city()
                        && d.kind.is_enabled()
                        && sow_core::building::owning_city_for_coord(
                            my_id,
                            d.tile_idx % map_w,
                            d.tile_idx / map_w,
                            &all_cities,
                            &app.sim.config,
                        )
                        .is_some_and(|owner_city| owner_city.id == building.id)
                })
                .map(|d| {
                    let d_level = d.active_level();
                    let reserved = d.level.max(d.upgrade_target_level);
                    let next_level = reserved.saturating_add(1);
                    let max_lvl = d.kind.max_level();
                    let city_cap = app.sim.engine.as_ref().map_or(city_level, |engine| {
                        engine
                            .buildings
                            .iter()
                            .find(|sb| sb.id == d.id)
                            .map_or(city_level, |sb| engine.building_upgrade_level_cap(*sb))
                    });
                    let campaign_max = app.campaign_building_max_level(d.kind);
                    let cap = max_lvl.min(city_cap).min(campaign_max);
                    let upgrade_ticks = {
                        let ticks = sow_core::building::structure_upgrade_duration_ticks(
                            d.kind, next_level,
                        );
                        if app.sim.config.tutorial {
                            (ticks / 2).max(1)
                        } else {
                            ticks
                        }
                    };
                    let d_upgrade = if !d.under_construction
                        && d.arsenal_build.is_none()
                        && next_level <= cap
                        && app.campaign_building_max_level(d.kind) >= next_level
                    {
                        app.sim.engine.as_ref().and_then(|engine| {
                            let (cost, _) = engine.structure_upgrade_quote(d.id)?;
                            let max_offer = engine
                                .max_affordable_upgrade_level(d.id, gold, cap)
                                .filter(|(target, _, _)| *target > next_level)
                                .map(|(target, total_cost, max_ticks)| {
                                    serde_json::json!({
                                        "target_level": target,
                                        "cost": total_cost,
                                        "seconds": (f64::from(max_ticks) * tick_ms / 1000.0).ceil(),
                                        "is_cap_max": target >= cap,
                                    })
                                });
                            let affordable = cost.is_finite() && gold >= cost;
                            Some(serde_json::json!({
                                "next_level": next_level,
                                "cost": cost,
                                "seconds": (f64::from(upgrade_ticks) * tick_ms / 1000.0).ceil(),
                                "affordable": affordable,
                                "enabled": affordable,
                                "max": max_offer,
                            }))
                        })
                    } else {
                        None
                    };
                    let d_rem = d
                        .under_construction
                        .then_some((f64::from(d.ticks_until_complete) * tick_ms / 1000.0).max(0.0));
                    let d_target = if d_level == 0 {
                        d.reserved_level().max(1)
                    } else {
                        d.level.max(1)
                    };
                    let d_prog = d
                        .under_construction
                        .then(|| {
                            crate::render::world::overlays::construction_progress(
                                d.kind,
                                d_level,
                                d_target,
                                d.ticks_until_complete,
                                app.sim.config.tutorial,
                            )
                        })
                        .flatten();
                    serde_json::json!({
                        "building_id": d.id,
                        "tile_idx": d.tile_idx,
                        "kind": d.kind.as_str(),
                        "level": d_level,
                        "target_level": d_target,
                        "max_level": max_lvl,
                        "city_capped": d_level >= city_cap && d_level < max_lvl,
                        "under_construction": d.under_construction,
                        "remaining_seconds": d_rem,
                        "progress": d_prog,
                        "upgrade": d_upgrade,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let upgrade_all_max = (city_level > 0)
            .then(|| upgrade_all_payload(&app.plan_upgrade_all(Some(building.id))))
            .flatten();
        (Some(radius), options, covered_districts, upgrade_all_max)
    } else {
        (None, Vec::new(), Vec::new(), None)
    };
    let active_level = building.active_level();
    let sam_active =
        building.kind == BuildingKind::Tower && active_level >= BuildingKind::STRATEGIC_LEVEL;
    let nuclear_tier = if building.kind == BuildingKind::MilitaryCamp {
        match BuildingKind::strategic_tier(active_level) {
            3.. => Some("mirv"),
            2 => Some("hydrogen"),
            1 => Some("atom"),
            _ => None,
        }
    } else {
        None
    };

    serde_json::json!({
        "building_id": building.id,
        "tile_idx": building.tile_idx,
        "kind": building.kind.as_str(),
        "level": active_level,
        "visual_level": visual_level,
        "max_level": building.kind.max_level(),
        "under_construction": under_construction,
        "city_foundation": building.under_construction
            && building.kind == BuildingKind::City
            && building.active_level() == 0,
        "coastal": coastal,
        "railway_connected": railway_connected,
        "sam_active": sam_active,
        "nuclear_tier": nuclear_tier,
        "city_radius": city_radius,
        "district_options": district_options,
        "districts": districts,
        "upgrade_all_max": upgrade_all_max,
        "upgrade_all_global": (building.kind == BuildingKind::City)
            .then(|| upgrade_all_payload(&app.plan_upgrade_all(None)))
            .flatten(),
        "construction": construction,
        "production": production,
        "anchor_x": anchor_x,
        "anchor_y": anchor_y,
        "anchor_radius": anchor_radius,
        "remaining_seconds": remaining_seconds,
        "progress": progress,
        "chips": chips,
        "upgrade": upgrade,
    })
}

fn selected_counterattack_troops(
    available_troops: f64,
    ratio: f32,
    minimum_troops: f64,
) -> Option<f64> {
    if !ratio.is_finite() || !available_troops.is_finite() {
        return None;
    }
    let troops = available_troops.max(0.0) * f64::from(ratio.clamp(0.01, 1.0));
    (troops.is_finite() && troops >= minimum_troops).then_some(troops)
}

fn incoming_combat_troops(
    snapshot: &sow_core::protocol::SimSnapshot,
    engine: Option<&sow_core::engine::SowEngine>,
    attacker_id: u16,
    target_id: u16,
) -> f64 {
    let local_fleets: HashMap<_, _> = engine
        .into_iter()
        .flat_map(|engine| engine.fleets.iter())
        .map(|fleet| (fleet.id, fleet))
        .collect();
    let attack_troops = snapshot
        .attacks
        .iter()
        .filter(|attack| {
            attack.owner_id == attacker_id && attack.target_owner == target_id && !attack.retreating
        })
        .map(|attack| attack.troops.max(0.0))
        .sum::<f64>();
    let transport_troops = snapshot
        .fleets
        .iter()
        .filter(|fleet| {
            fleet.owner_id == attacker_id
                && fleet.unit_type == sow_core::game::UnitType::TransportShip
                && !fleet.retreating
                && local_fleets
                    .get(&fleet.id)
                    .is_some_and(|fleet| fleet.target_owner == target_id)
        })
        .map(|fleet| fleet.troops.max(0.0))
        .sum::<f64>();
    attack_troops + transport_troops
}

fn build_combat_operations_payload(
    snapshot: &sow_core::protocol::SimSnapshot,
    my_player_id: u16,
    engine: Option<&sow_core::engine::SowEngine>,
    map_width: u32,
    fog_of_war_enabled: bool,
    fog_visible: &sow_core::bitset::DenseBitSet,
) -> Vec<serde_json::Value> {
    let players: HashMap<_, _> = snapshot
        .players
        .iter()
        .map(|player| (player.id, player))
        .collect();
    let local_fleets: HashMap<_, _> = engine
        .into_iter()
        .flat_map(|engine| engine.fleets.iter())
        .filter(|fleet| fleet.unit_type == sow_core::game::UnitType::TransportShip)
        .map(|fleet| (fleet.id, fleet))
        .collect();
    let player_identity = |player_id: u16| {
        players.get(&player_id).map(|player| {
            (
                player.name.as_str(),
                sow_core::player::avatar_identity(player),
            )
        })
    };
    let mut operations = Vec::new();

    for incoming in [true, false] {
        for attack in snapshot.attacks.iter().filter(|attack| {
            let is_incoming =
                attack.owner_id != my_player_id && attack.target_owner == my_player_id;
            let is_outgoing = attack.owner_id == my_player_id;
            if incoming { is_incoming } else { is_outgoing }
        }) {
            let neutral = !incoming && attack.target_owner == 0;
            let subject_id = if incoming {
                attack.owner_id
            } else {
                attack.target_owner
            };
            let (name, avatar) = if neutral {
                (None, sow_core::player::AvatarIdentity::Wilderness)
            } else {
                player_identity(subject_id)
                    .map(|(name, avatar)| (Some(name), avatar))
                    .unwrap_or((None, sow_core::player::AvatarIdentity::Fallback))
            };
            let focus = (attack.front_cx.is_finite()
                && attack.front_cy.is_finite()
                && (attack.front_cx != 0.0 || attack.front_cy != 0.0))
                .then_some((attack.front_cx + 0.5, attack.front_cy + 0.5));
            operations.push(serde_json::json!({
                "kind": "attack",
                "id": attack.id,
                "direction": if incoming { "incoming" } else { "outgoing" },
                "player_id": subject_id,
                "name": name,
                "avatar": avatar,
                "neutral": neutral,
                "troops": attack.troops.max(0.0),
                "retreating": attack.retreating,
                "focus_x": focus.map(|point| point.0),
                "focus_y": focus.map(|point| point.1),
            }));
        }
    }

    for incoming in [true, false] {
        for fleet in snapshot
            .fleets
            .iter()
            .filter(|fleet| fleet.unit_type == sow_core::game::UnitType::TransportShip)
        {
            let target_owner = local_fleets.get(&fleet.id).map(|fleet| fleet.target_owner);
            let is_incoming = fleet.owner_id != my_player_id && target_owner == Some(my_player_id);
            let is_outgoing = fleet.owner_id == my_player_id;
            if (if incoming { is_incoming } else { is_outgoing }) == false {
                continue;
            }
            let neutral = !incoming && target_owner == Some(0);
            let subject_id = if incoming {
                fleet.owner_id
            } else {
                target_owner.unwrap_or(0)
            };
            let (name, avatar) = if neutral {
                (None, sow_core::player::AvatarIdentity::Wilderness)
            } else {
                player_identity(subject_id)
                    .map(|(name, avatar)| (Some(name), avatar))
                    .unwrap_or((None, sow_core::player::AvatarIdentity::Fallback))
            };
            let visible = fleet.owner_id == my_player_id
                || !fog_of_war_enabled
                || fog_visible.contains(fleet.current_tile);
            let focus = (map_width > 0 && visible).then_some((
                (fleet.current_tile % map_width) as f32 + 0.5,
                (fleet.current_tile / map_width) as f32 + 0.5,
            ));
            operations.push(serde_json::json!({
                "kind": "fleet",
                "id": fleet.id,
                "direction": if incoming { "incoming" } else { "outgoing" },
                "player_id": subject_id,
                "name": name,
                "avatar": avatar,
                "neutral": neutral,
                "troops": fleet.troops.max(0.0),
                "eta_seconds": if is_outgoing { fleet.eta_seconds } else { None },
                "retreating": fleet.retreating,
                "focus_x": focus.map(|point| point.0),
                "focus_y": focus.map(|point| point.1),
                "focus_fleet_id": focus.map(|_| fleet.id),
            }));
        }
    }
    operations
}

fn build_hud_payload(app: &mut SowApp, has_combat_operations: bool) -> serde_json::Value {
    if app.ui.app.phase != crate::ClientPhase::Playing {
        return serde_json::Value::Null;
    }

    let screen_scale = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
    let placement_can_confirm = app.building_placement_can_confirm();
    let placement_reason = app.building_placement_reason().map(|r| r.key);
    let placement_payload = app.ui.app.hud_state.building_placement.map(|placement| {
        let screen = placement_screen_anchors(app, placement, screen_scale);
        let foundation_quote = app.building_foundation_quote_at(
            placement.kind,
            placement.tile_idx,
        );
        let level = foundation_quote
            .map_or(app.building_foundation_level(placement.kind), |(level, _)| level);
        let cost = foundation_quote.map_or(
            app.ui.app.hud_state.building_costs[placement.kind as usize],
            |(_, cost)| cost,
        );
        let site_traits = if placement.kind == sow_core::game::BuildingKind::City {
            app.sim.engine.as_ref().and_then(|engine| {
                let w = engine.state.map.width;
                if w == 0 || placement.tile_idx >= w.saturating_mul(engine.state.map.height) {
                    return None;
                }
                let cities = sow_core::building::city_anchors_from_buildings(
                    &engine.buildings,
                    w,
                );
                let traits = sow_core::building::evaluate_city_site_traits(
                    &engine.state.map,
                    app.sim
                        .my_player_id
                        .unwrap_or(app.ui.app.hud_state.my_player_id),
                    placement.tile_idx % w,
                    placement.tile_idx / w,
                    level,
                    &cities,
                    &engine.state.config,
                );
                Some(serde_json::json!({
                    "coastal": traits.has_coastal_port_access,
                    "mountain_bonus": traits.highland_tiles > 0 || traits.mountain_tiles > 0,
                    "forest_bonus": false,
                    "too_close_to_city": traits.blocked_by_city_spacing,
                    "initial_radius": sow_core::building::city_construction_radius(level, &engine.state.config),
                }))
            })
        } else {
            None
        };
        let (world_x, world_y) = if app.sim.map_w > 0 {
            (
                (placement.tile_idx % app.sim.map_w) as f32 + 0.5,
                (placement.tile_idx / app.sim.map_w) as f32 + 0.5,
            )
        } else {
            (0.0, 0.0)
        };
        serde_json::json!({
            "pending": placement.pending,
            "can_confirm": placement_can_confirm,
            "kind": placement.kind.as_str(),
            "city_id": placement.city_id,
            "site_traits": site_traits,
            "level": level,
            "tile_idx": placement.tile_idx,
            "world_x": world_x,
            "world_y": world_y,
            "anchor_x": screen["anchor_x"],
            "anchor_y": screen["anchor_y"],
            "arrows": screen["arrows"],
            "cost": cost,
            "reason": placement_reason,
        })
    });
    let tutorial_pid = app
        .sim
        .my_player_id
        .unwrap_or(app.ui.app.hud_state.my_player_id);
    let mut tutorial_state = if app.ui.tutorial_active && app.net.is_offline {
        tutorial_payload(app, tutorial_pid)
    } else {
        serde_json::json!({ "active": false })
    };
    let tutorial_players = tutorial_state
        .as_object_mut()
        .and_then(|tutorial| tutorial.remove("players"));
    let map_menu =
        app.input
            .map_context_menu
            .and_then(|menu| {
                let items = app.map_menu_items(menu.tile_idx);
                if menu.view == MapContextMenuView::Radial && items.is_empty() {
                    app.close_map_context_menu();
                    return None;
                }
                Some((menu, items))
            })
            .map(|(menu, items)| {
                let target_player_id = app
                    .gfx
                    .map_renderer
                    .as_ref()
                    .and_then(|renderer| renderer.owners.get(menu.tile_idx as usize).copied())
                    .unwrap_or(0);
                let snapshot = app.sim.current_snapshot.as_ref();
                let target_player = snapshot.and_then(|snapshot| {
                    snapshot
                        .players
                        .iter()
                        .find(|player| target_player_id != 0 && player.id == target_player_id)
                });
                let (target_name, target_avatar) = target_player
                    .map(|player| {
                        (
                            player.name.clone(),
                            sow_core::player::avatar_identity(player),
                        )
                    })
                    .unzip();
                let target_info = if menu.view == MapContextMenuView::Radial {
                    target_player.map(|player| {
                        let era = app
                            .sim
                            .engine
                            .as_ref()
                            .filter(|engine| engine.eras_enabled())
                            .map(|engine| {
                                let era = engine.eras.era_of(target_player_id);
                                (era as u8, era.key())
                            });
                        serde_json::json!({
                            "territory_pct": (player.tile_count as f32
                                / snapshot.map_or(1, |snapshot| snapshot.total_land_tiles.max(1)) as f32)
                                .clamp(0.0, 1.0),
                            "troops": player.troops,
                            "gold": player.gold,
                            "era_index": era.map(|(index, _)| index),
                            "era_key": era.map(|(_, key)| key),
                        })
                    })
                } else {
                    None
                };
                let alliance_state = app
                    .map_menu_alliance_state(menu.tile_idx)
                    .map(sow_core::diplomacy::AllianceActionState::as_str);
                let relation = app.map_menu_relation(menu.tile_idx);
                let pending_request = alliance_state == Some("pending") && relation != Some("ally");
                let alliance_remaining_seconds = if pending_request || relation == Some("ally") {
                    let my_id = app
                        .sim
                        .my_player_id
                        .unwrap_or(app.ui.app.hud_state.my_player_id);
                    app.sim
                        .current_snapshot
                        .as_ref()
                        .and_then(|snapshot| {
                            let player = |id: u16| snapshot.players.iter().find(|p| p.id == id);
                            if pending_request {
                                // Our request sits in the target's incoming request timers.
                                player(target_player_id)?
                                    .alliance_request_timers
                                    .get(&my_id)
                                    .copied()
                            } else {
                                player(my_id)?
                                    .alliance_timers
                                    .get(&target_player_id)
                                    .copied()
                            }
                        })
                        .map(|ticks| {
                            (f64::from(ticks) * f64::from(app.sim.config.tick_rate_ms) / 1000.0)
                                .ceil() as u32
                        })
                } else {
                    None
                };
                let items = items
                    .into_iter()
                    .map(|item| {
                        serde_json::json!({
                            "action": item.action.name(),
                            "cost": item.cost,
                            "level": item.level,
                            "disabled": item.disabled,
                            "reason_key": item.reason_key,
                            "reason_level": item.reason_level,
                            "reason_seconds": item.reason_seconds,
                            "reason_troops": item.reason_troops,
                        })
                    })
                    .collect::<Vec<_>>();
                let actions = items
                    .iter()
                    .filter_map(|item| item.get("action").and_then(|action| action.as_str()))
                    .collect::<Vec<_>>();
                let building = if menu.view == MapContextMenuView::BuildingDetails {
                    app.sim.current_snapshot.as_ref().and_then(|snapshot| {
                        let b = snapshot
                            .buildings
                            .iter()
                            .find(|building| {
                                building.tile_idx == menu.tile_idx
                                    && building.kind == sow_core::game::BuildingKind::City
                            })
                            .or_else(|| {
                                snapshot
                                    .buildings
                                    .iter()
                                    .find(|building| building.tile_idx == menu.tile_idx)
                            })?;
                        let refresh_ticks = ((BUILDING_DETAIL_REFRESH_MS
                            / app.sim.config.tick_rate_ms.max(1.0))
                        .ceil() as u64)
                            .max(1);
                        let key = BuildingDetailCacheKey {
                            refresh_bucket: snapshot.tick / refresh_ticks,
                            session: menu.session,
                            tile_idx: b.tile_idx,
                            my_pid: tutorial_pid,
                            building_id: b.id,
                            level: b.level,
                            upgrade_target_level: b.upgrade_target_level,
                            under_construction: b.under_construction,
                            warship_queue_len: b.warship_queue.len(),
                            has_arsenal_build: b.arsenal_build.is_some(),
                            snapshot_buildings_len: snapshot.buildings.len(),
                            automatic_district_order: app
                                .ui
                                .app
                                .hud_state
                                .automatic_district_order
                                .is_some(),
                            selected_nuke_kind: app
                                .ui
                                .app
                                .hud_state
                                .selected_nuke_kind
                                .map(|kind| kind as u8),
                        };
                        Some(LAST_WEB_BUILDING_DETAIL.with(|cache| {
                            let mut cache = cache.borrow_mut();
                            if let Some((cached_key, payload)) = cache.as_ref()
                                && *cached_key == key
                            {
                                return payload.clone();
                            }
                            let payload = building_detail_payload(app, snapshot, b, screen_scale);
                            *cache = Some((key, payload.clone()));
                            payload
                        }))
                    })
                } else {
                    None
                };
                serde_json::json!({
                    "open": true,
                    "view": match menu.view {
                        MapContextMenuView::BuildingDetails => "building_details",
                        MapContextMenuView::Radial => "radial",
                    },
                    "x": menu.x / screen_scale,
                    "y": menu.y / screen_scale,
                    "tile_idx": menu.tile_idx,
                    "target_player_id": target_player_id,
                    "session": menu.session,
                    "actions": actions,
                    "items": items,
                    "alliance_state": alliance_state,
                    "alliance_remaining_seconds": alliance_remaining_seconds,
                    "relation": relation,
                    "target_name": target_name,
                    "target_avatar": target_avatar,
                    "target_info": target_info,
                    "building": building,
                })
            })
            .unwrap_or(serde_json::Value::Null);
    let hud = &app.ui.app.hud_state;
    let my_pid = app.sim.my_player_id.unwrap_or(hud.my_player_id);
    let snapshot = app.sim.current_snapshot.as_ref();
    let snapshot_tick = snapshot.map(|snapshot| snapshot.tick).unwrap_or(0);
    let me = my_player_summary(app, snapshot_tick, my_pid);
    let operations = if has_combat_operations {
        snapshot
            .map(|snapshot| {
                build_combat_operations_payload(
                    snapshot,
                    my_pid,
                    app.sim.engine.as_ref(),
                    app.sim.map_w,
                    crate::theme::dev_config::DevConfig::with(|dev| dev.fog_of_war),
                    &app.sim.fog_visible,
                )
            })
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let match_over = endgame_active_for_player(app, snapshot, me);
    let is_winner = snapshot.is_some_and(|snapshot| {
        if let Some(team) = snapshot.winning_team {
            me.and_then(|player| player.team) == Some(team)
        } else {
            snapshot.winner == Some(my_pid)
        }
    });
    let winner_name = snapshot
        .and_then(|snapshot| {
            snapshot.winner.and_then(|winner_id| {
                snapshot
                    .players
                    .iter()
                    .find(|player| player.id == winner_id)
            })
        })
        .map(|player| player.name.clone())
        .unwrap_or_default();
    // The store is only shown after a match. Keep its catalog out of the hot HUD path,
    // and use the browser clock because SystemTime::now() panics on wasm32.
    let featured_skin = if match_over {
        let rotation_period =
            sow_data::commerce::rotation_period((js_sys::Date::now().max(0.0) / 1000.0) as u64);
        sow_data::commerce::catalog_for_profile(
            &app.progress.owned_leaders,
            &app.progress.owned_skins,
            app.progress.crowns,
            app.progress.gems,
            rotation_period,
            &[],
        )
        .skins
        .into_iter()
        .find(|skin| !skin.owned)
    } else {
        None
    };
    let selected_building = hud
        .building_placement
        .map(|placement| placement.kind.as_str());
    let selected_nuke = hud.selected_nuke_kind.map(|kind| match kind {
        sow_core::game::NukeKind::AtomBomb => "AtomBomb",
        sow_core::game::NukeKind::HydrogenBomb => "HydrogenBomb",
        sow_core::game::NukeKind::MIRV => "MIRV",
    });
    let costs = &hud.building_costs;
    let (port_levels, city_level, trade_ships, transport_ships, warship_count) = snapshot
        .map(|snapshot| {
            let port_levels = snapshot
                .buildings
                .iter()
                .filter(|building| {
                    building.owner_id == my_pid
                        && building.kind == sow_core::game::BuildingKind::Port
                })
                .map(|building| u32::from(building.active_level()))
                .sum::<u32>();
            let city_level = snapshot
                .buildings
                .iter()
                .filter(|building| {
                    building.owner_id == my_pid
                        && building.kind == sow_core::game::BuildingKind::City
                })
                .map(|building| building.active_level())
                .max()
                .unwrap_or(0);
            let trade_ships = snapshot
                .fleets
                .iter()
                .filter(|fleet| {
                    fleet.owner_id == my_pid
                        && fleet.troops > 0.0
                        && fleet.unit_type == sow_core::game::UnitType::TradeShip
                })
                .count() as u32;
            let transport_ships = snapshot
                .fleets
                .iter()
                .filter(|fleet| {
                    fleet.owner_id == my_pid
                        && fleet.troops > 0.0
                        && fleet.unit_type == sow_core::game::UnitType::TransportShip
                })
                .count() as u32;
            let warship_count = snapshot
                .fleets
                .iter()
                .filter(|fleet| {
                    fleet.owner_id == my_pid && fleet.unit_type == sow_core::game::UnitType::Warship
                })
                .count() as u32;
            (
                port_levels,
                city_level,
                trade_ships,
                transport_ships,
                warship_count,
            )
        })
        .unwrap_or_default();
    let trade_ship = sow_core::game::UnitType::TradeShip;
    let warship = sow_core::game::UnitType::Warship;
    let notifications = hud
        .hud_notifications
        .iter()
        .filter(|notification| {
            notification.spawned_at.elapsed() < crate::ui::hud::state::HUD_NOTIFICATION_TTL
        })
        .map(|notification| {
            let text = localized_text_payload(&notification.text);
            let players = snapshot
                .map(|snapshot| snapshot.players.as_slice())
                .unwrap_or(&[]);
            let avatars: Vec<_> = sow_core::player::notification_avatar_identities(
                players,
                notification.players,
            )
                .into_iter()
                .enumerate()
                .map(|(index, avatar)| {
                    avatar.map(|avatar| {
                        let mut identity = serde_json::to_value(avatar)
                            .unwrap_or_else(|_| serde_json::json!({ "kind": "fallback" }));
                        if let Some(player_id) = notification.players[index] {
                            identity["player_id"] = serde_json::json!(player_id);
                        }
                        if let Some(player) = notification.players[index]
                            .and_then(|id| players.iter().find(|player| player.id == id))
                            && let Some(expression) = player_avatar_expression(player, app)
                        {
                            identity["expression"] = serde_json::json!(expression);
                            identity["transition"] = avatar_transition_value(
                                app.ui.nameplates.avatar_presentation(player.id).transition,
                            );
                        }
                        identity
                    })
                })
                .collect();
            serde_json::json!({
                "id": notification.id,
                "key": text.get("key").cloned().unwrap_or(serde_json::Value::Null),
                "values": text.get("values").cloned().unwrap_or(serde_json::Value::Null),
                "avatars": avatars,
                "priority": notification.priority,
                "group": &notification.group,
                "sum_values": notification.sum_values,
                "fleet_id": notification.fleet_id,
                "fleet_available": notification.fleet_id.is_some_and(|id| {
                    my_pid != 0 && snapshot.is_some_and(|snap| snap.fleets.iter().any(|fleet| {
                        fleet.id == id && fleet.owner_id == my_pid
                            && fleet.unit_type == sow_core::game::UnitType::Warship
                    }))
                }),
                "age_ms": notification.spawned_at.elapsed().as_millis().min(u64::MAX as u128) as u64,
            })
        })
        .collect::<Vec<_>>();
    let map_feedback = hud.map_feedback.as_ref().map(|feedback| {
        let text = localized_text_payload(&feedback.text);
        serde_json::json!({
            "id": feedback.id,
            "key": text.get("key").cloned().unwrap_or(serde_json::Value::Null),
            "values": text.get("values").cloned().unwrap_or(serde_json::Value::Null),
            "x": feedback.position[0] / screen_scale,
            "y": feedback.position[1] / screen_scale,
            "age_ms": feedback.spawned_at.elapsed().as_millis().min(u64::MAX as u128) as u64,
        })
    });
    let viewport_w = app.input.screen_w / screen_scale;
    let viewport_h = app.input.screen_h / screen_scale;
    let building_celebrations: Vec<serde_json::Value> = snapshot
        .map(|_| {
            let now = web_time::Instant::now();
            app.ui
                .building_celebrations
                .iter()
                .filter_map(|(&tile_idx, &(kind, level, started))| {
                    let elapsed = now.duration_since(started).as_millis() as u64;
                    if elapsed >= 1600 {
                        return None;
                    }
                    let map_w = app.sim.map_w;
                    if map_w == 0 {
                        return None;
                    }
                    let [bx, by] = crate::render::world::overlays::building_world_center(
                        kind, tile_idx, map_w,
                    );
                    let [screen_x, screen_y] =
                        crate::render::world::overlays::building_screen_anchor_bottom(
                            bx,
                            by,
                            kind,
                            level,
                            &app.input,
                            screen_scale,
                        );
                    let visible = screen_x >= -120.0
                        && screen_x <= viewport_w + 120.0
                        && screen_y >= -60.0
                        && screen_y <= viewport_h + 100.0;
                    Some(serde_json::json!({
                        "tile_idx": tile_idx,
                        "kind": kind.as_str(),
                        "level": level,
                        "screen_x": screen_x,
                        "screen_y": screen_y,
                        "age_ms": elapsed,
                        "visible": visible,
                    }))
                })
                .collect()
        })
        .unwrap_or_default();

    let fleet_control = snapshot.and_then(|snap| {
        if hud.selected_warship_ids.is_empty() {
            return None;
        }
        let selected: Vec<&sow_core::protocol::FleetSnapshot> = snap
            .fleets
            .iter()
            .filter(|f| {
                f.owner_id == my_pid
                    && f.unit_type == sow_core::game::UnitType::Warship
                    && f.troops > 0.0
                    && hud.selected_warship_ids.contains(&f.id)
            })
            .collect();
        if selected.is_empty() {
            return None;
        }
        let mut mode_label: Option<&'static str> = None;
        for f in &selected {
            let m = match f
                .warship
                .as_ref()
                .map_or(sow_core::warp_fleet::WarshipMode::Patrolling, |w| w.mode)
            {
                sow_core::warp_fleet::WarshipMode::Patrolling => "patrolling",
                sow_core::warp_fleet::WarshipMode::Holding => "holding",
                sow_core::warp_fleet::WarshipMode::Retreating => "retreating",
                sow_core::warp_fleet::WarshipMode::Docked => "docked",
            };
            match mode_label {
                None => mode_label = Some(m),
                Some(prev) if prev != m => {
                    mode_label = Some("mixed");
                    break;
                }
                _ => {}
            }
        }
        Some(serde_json::json!({
            "selected_count": selected.len(),
            "mode": mode_label.unwrap_or("patrolling"),
            "move_targeting": hud.warship_move_targeting,
        }))
    });
    let (ffa_placement_mode, player_placement, exit_placement, total_contenders) =
        hud_ffa_placement(app, snapshot, my_pid);
    #[cfg(target_arch = "wasm32")]
    let match_analytics = {
        let (collector, engine) = (&mut app.sim.match_analytics, &app.sim.engine);
        match (collector.as_mut(), engine.as_ref()) {
            (Some(collector), Some(engine)) => collector
                .take_final_report(engine)
                .and_then(|report| serde_json::to_value(report).ok())
                .unwrap_or(serde_json::Value::Null),
            _ => serde_json::Value::Null,
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    let match_analytics = serde_json::Value::Null;
    let mut payload = serde_json::json!({
        "match_id": app.sim.my_lobby_id.map(|id| id.to_string()),
        "match_analytics": match_analytics,
        "camera_zoom_state": {
            "current": app.input.camera_zoom,
            "floor": app.zoom_floor(),
            "ceiling": crate::camera_zoom_upper_bound(app.input.screen_w, app.input.screen_h).max(app.zoom_floor()),
        },
        "gold": me.map(|player| player.gold).unwrap_or(hud.gold),
        "troops": me.map(|player| player.troops).unwrap_or(hud.troops),
        "max_troops": me.map(|player| player.max_troops).unwrap_or(hud.max_troops),
        "troop_rate": hud.troop_rate,
        "gold_rate": hud.gold_rate,
        "hero_income_rate": hud.hero_income_rate,
        "attack_ratio": hud.attack_ratio,
        "operations": operations,
        "spawn_timer_secs": hud.spawn_timer_secs,
        "spawn_duration_secs": sow_core::game::DEPLOYMENT_PHASE_DURATION_MS / 1000.0,
        "has_spawned": me.is_some_and(|player| player.has_spawned),
        "selected_building": selected_building,
        "building_placement": placement_payload,
        "building_celebrations": building_celebrations,
        "selected_nuke": selected_nuke,
        "fleet_control": fleet_control,
        "fleet_panel": {
            "trade_ships": trade_ships,
            "transport_ships": transport_ships,
            "warships": app.sim.current_snapshot.as_ref().map_or(0, |snapshot| {
                snapshot.fleets.iter().filter(|fleet| {
                    fleet.owner_id == my_pid && fleet.unit_type == sow_core::game::UnitType::Warship
                }).count()
            }),
            "trade_capacity": port_levels,
            "port_levels": port_levels,
            "city_level": city_level,
            "trade_required_port_level": trade_ship.required_port_level(),
            "warship_required_port_level": 1,
            "warship_cost": me.map_or(warship.gold_cost_with_owned_count(warship_count), |player| {
                warship.gold_cost_with_owned_count_for_leader(warship_count, player.leader)
            }),
            "nuke_cost": app.sim.config.nuke_cost,
            "nuke_available": me.map(|player| player.nuke_available).unwrap_or(false),
            "nuke_city_ready": app.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                sow_core::building::snapshot_has_nuclear_launch_city(
                    &snapshot.buildings,
                    my_pid,
                    app.sim.config.tutorial,
                )
            }),
            "nuke_cooldown_ticks": me.map(|player| player.nuke_cooldown_ticks).unwrap_or(0),
            "military_used": me.map(|player| player.boats_in_use).unwrap_or(0),
            "military_capacity": me.map(|player| player.boat_capacity).unwrap_or(0),
        },
        "building_levels": hud.building_foundation_levels,
        "nuclear_unlocked": me.map(|player| player.nuclear_unlocked).unwrap_or_default(),
        "nuclear_prices": ([
            sow_core::game::NukeKind::AtomBomb,
            sow_core::game::NukeKind::HydrogenBomb,
            sow_core::game::NukeKind::MIRV
        ].map(|kind| app.sim.engine.as_ref().map_or_else(|| kind.gold_cost(0), |engine| engine.nuclear_price(my_pid, kind)))),
        "building_costs": {
            "city": costs[0],
            "tower": costs[1],
            "trading_post": costs[2],
            "port": costs[3],
            "military_camp": costs[4],
            "sam": costs[5],
            "missilesilo": costs[6],
            "farm": costs[7],
            "factory": costs[8],
        },
        "emote_cooldown_seconds": me.map(|player| player.emote_cooldown_seconds).unwrap_or(0),
        "emote_locked": me.is_some_and(|player| player.emote_locked),
        "help_cooldown_seconds": me.map(|player| player.help_cooldown_seconds).unwrap_or(0),
        "era": era_payload(app, my_pid),
        "fps": (app.time.current_fps > 0).then_some(app.time.current_fps),
        "ping": app.net.current_ping_ms,
        "inbox_count": me.map(|player| player.inbox_count).unwrap_or(0),
        "alliance_inbox_count": me.map(|player| player.alliance_inbox_count).unwrap_or(0),
        "leaderboard_open": app.ui.show_leaderboard,
        "match_over": match_over,
        "is_spectating": app.ui.is_spectating,
        "can_continue_observing":
            can_player_continue_observing(app, snapshot, me, match_over),
        "tutorial": tutorial_state,
        "notifications": notifications,
        "map_feedback": map_feedback,
        "map_menu": map_menu,
        "dev_tools": dev_tools_payload(app),
        "is_winner": is_winner,
        "winner_name": winner_name,
        "winning_team": snapshot.and_then(|snapshot| snapshot.winning_team),
        "ffa_placement_mode": ffa_placement_mode,
        "ranked_ffa": app.sim.config.ranked_ffa,
        "player_placement": player_placement,
        "exit_placement": exit_placement,
        "total_contenders": total_contenders,
        "player_alive": me.is_some_and(|player| player.alive),
        "featured_skin": featured_skin.map(|skin| serde_json::json!({
            "id": skin.id,
            "name": skin.name,
            "asset_path": skin.asset_path,
            "cost_gems": skin.cost_gems,
        })).unwrap_or(serde_json::Value::Null),
        "player_leader": me.map(|player| player.leader.id()),
        "player_art_slug": me.map(|player| player.leader.art_slug()),
        "player_avatar_expression": snapshot
            .and_then(|snapshot| snapshot.players.iter().find(|player| player.id == my_pid))
            .and_then(|player| player_avatar_expression(player, app)),
        "player_avatar_transition": snapshot
            .and_then(|snapshot| snapshot.players.iter().find(|player| player.id == my_pid))
            .filter(|player| player_avatar_expression(player, app).is_some())
            .map(|player| avatar_transition_value(app.ui.nameplates.avatar_presentation(player.id).transition))
            .unwrap_or(serde_json::Value::Null),
        "player_name": snapshot
            .and_then(|snapshot| snapshot.players.iter().find(|player| player.id == my_pid))
            .map(|player| player.name.as_str())
            .unwrap_or_default(),
    });
    if match_over && !app.sim.config.tutorial {
        if let Some(snapshot) = snapshot {
            let reason = if let Some(winner) = snapshot.winner {
                let winning_tiles: u32 = snapshot
                    .players
                    .iter()
                    .filter(|player| {
                        player.alive
                            && snapshot
                                .winning_team
                                .map_or(player.id == winner, |team| player.team == Some(team))
                    })
                    .map(|player| player.tile_count)
                    .sum();
                let threshold = (snapshot.total_land_tiles.max(1) as f32
                    * app.sim.config.map_control_win_percentage)
                    .ceil() as u32;
                if winning_tiles >= threshold {
                    "territory"
                } else if app.sim.config.ranked_1v1 {
                    "duel"
                } else if snapshot.winning_team.is_some() {
                    "last_team"
                } else {
                    "last_player"
                }
            } else if matches!(snapshot.phase, sow_core::game::GamePhase::GameOver) {
                "no_winner"
            } else {
                "eliminated"
            };
            payload["endgame_reason"] = serde_json::json!(reason);
        }
    }
    let endgame_stats = if match_over || app.ui.manual_endgame_stats.is_some() {
        endgame_stats_snapshot(app, my_pid).or(app.ui.manual_endgame_stats)
    } else {
        None
    };
    if let Some(
        [
            kills,
            assists,
            max_territory,
            gold_received,
            troops_received,
        ],
    ) = endgame_stats
    {
        payload["player_endgame_stats"] = serde_json::json!({
            "kills": kills,
            "assists": assists,
            "max_territory": max_territory,
            "gold_received": f64::from_bits(gold_received),
            "troops_received": f64::from_bits(troops_received),
        });
    }
    if let Some(players) = tutorial_players {
        payload["players"] = players;
    }

    if let Some(snapshot) = snapshot {
        // The button shows while deploying, whether or not the rankings were ever opened.
        if hud.spawn_timer_secs.is_some() {
            payload["deploy_locate"] = deploy_locate(snapshot, my_pid);
        }
        if !app.sim.config.tutorial
            && (app.sim.config.game_mode == "Teams"
                || sow_core::game_config::is_coop_game_mode(&app.sim.config.game_mode))
        {
            payload["territory_goal"] =
                serde_json::json!(app.sim.config.map_control_win_percentage);
            payload["local_team"] = serde_json::json!(
                snapshot
                    .players
                    .iter()
                    .find(|player| player.id == my_pid)
                    .and_then(|player| player.team)
            );
        }
        if let Some(seconds) = match_clock_seconds(app, snapshot) {
            payload["match_clock_seconds"] = serde_json::json!(seconds);
        }
        let alliance_only = !hud.show_alliance_inbox;
        let has_rows = me.is_some_and(|player| {
            if alliance_only {
                player.alliance_inbox_count > 0
            } else {
                player.inbox_count > 0
            }
        });
        let active_sig = me.map_or(0, |player| {
            if alliance_only {
                player.alliance_inbox_signature
            } else {
                player.inbox_signature
            }
        });
        let inbox_key = (
            my_pid,
            hud.show_alliance_inbox,
            active_sig,
            app.ui.nameplates.avatar_revision,
            has_rows,
        );
        if LAST_PUBLISHED_INBOX.with(|last| last.get() != Some(inbox_key)) {
            if has_rows {
                payload["inbox"] = cached_inbox_payload(
                    app,
                    snapshot,
                    my_pid,
                    f64::from(app.sim.config.tick_rate_ms),
                    alliance_only,
                );
            } else {
                payload["inbox"] = serde_json::json!([]);
            }
            LAST_PUBLISHED_INBOX.with(|last| last.set(Some(inbox_key)));
        }
    }
    let team_betrayal_enabled = app.sim.config.game_mode == "Teams"
        && app
            .sim
            .engine
            .as_ref()
            .is_some_and(|engine| engine.campaign_unlocks.is_none());
    append_player_dialog_payloads(&mut payload, snapshot, hud, my_pid, team_betrayal_enabled);
    if let Some(snapshot) = snapshot {
        let needs_map = payload["players"].as_array().is_some_and(|a| a.len() > 4)
            || payload["operations"]
                .as_array()
                .is_some_and(|a| a.len() > 4);
        let players_by_id: Option<HashMap<u16, &sow_core::protocol::PlayerSnapshot>> = needs_map
            .then(|| {
                snapshot
                    .players
                    .iter()
                    .map(|player| (player.id, player))
                    .collect()
            });
        let find_player = |id: u64| -> Option<&sow_core::protocol::PlayerSnapshot> {
            let id_u16 = u16::try_from(id).ok()?;
            if let Some(map) = &players_by_id {
                map.get(&id_u16).copied()
            } else {
                snapshot.players.iter().find(|p| p.id == id_u16)
            }
        };
        for (field, id_field) in [("players", "id"), ("operations", "player_id")] {
            if let Some(rows) = payload[field].as_array_mut() {
                for row in rows {
                    if let Some(player) = row[id_field].as_u64().and_then(find_player) {
                        decorate_player_avatar(row, player, app);
                    }
                }
            }
        }
        for (field, id_field) in [
            ("hovered", "id"),
            ("map_menu", "target_player_id"),
            ("transfer", "target_id"),
            ("betrayal", "ally_id"),
        ] {
            if let Some(player) = payload[field][id_field].as_u64().and_then(find_player) {
                decorate_player_avatar(&mut payload[field], player, app);
            }
        }
    }
    if let Some(sync) = &hud.sync_state {
        payload["sync"] = serde_json::to_value(sync).unwrap_or(serde_json::Value::Null);
    }
    payload
}

fn player_avatar_expression(
    player: &sow_core::protocol::PlayerSnapshot,
    app: &SowApp,
) -> Option<sow_core::emote::AvatarExpression> {
    // Expression files exist for hero art slugs (humans, ghosts, and Bot Heroes).
    let has_expression_art = match player.campaign_avatar.as_deref() {
        Some(slug) => sow_data::leaders::leader_from_art_slug(slug).is_some(),
        None => matches!(
            player.player_type,
            sow_core::player::PlayerType::Human | sow_core::player::PlayerType::Nation
        ),
    };
    has_expression_art.then(|| app.ui.nameplates.avatar_presentation(player.id).expression)
}

fn avatar_transition_value(
    transition: Option<crate::render::world::nameplates::AvatarTransitionPresentation>,
) -> serde_json::Value {
    transition.map_or(serde_json::Value::Null, |transition| {
        serde_json::json!({
            "id": transition.id,
            "from": transition.from,
            "to": transition.to,
            "stage": match transition.stage {
                crate::render::world::nameplates::AvatarTransitionStage::Exit => "exit",
                crate::render::world::nameplates::AvatarTransitionStage::Enter => "enter",
            },
        })
    })
}

/// Presentation only: never write expression state into player identity or replay snapshots.
fn decorate_player_avatar(
    value: &mut serde_json::Value,
    player: &sow_core::protocol::PlayerSnapshot,
    app: &SowApp,
) {
    let presentation = app.ui.nameplates.avatar_presentation(player.id);
    let expression = player_avatar_expression(player, app);
    value["avatar_expression"] = serde_json::json!(expression);
    value["avatar_transition"] = if expression.is_some() {
        avatar_transition_value(presentation.transition)
    } else {
        serde_json::Value::Null
    };
    value["manual_emote_active"] = serde_json::json!(presentation.manual_emote_active);
    for field in ["avatar", "target_avatar", "ally_avatar"] {
        if let Some(identity) = value[field].as_object_mut() {
            if let Some(expression) = expression {
                identity.insert("expression".into(), serde_json::json!(expression));
                identity.insert(
                    "transition".into(),
                    avatar_transition_value(presentation.transition),
                );
            }
        }
    }
}

fn append_player_dialog_payloads(
    payload: &mut serde_json::Value,
    snapshot: Option<&sow_core::protocol::SimSnapshot>,
    hud: &crate::ui::hud::HudState,
    my_pid: u16,
    team_betrayal_enabled: bool,
) {
    let players = snapshot
        .map(|snapshot| snapshot.players.as_slice())
        .unwrap_or_default();
    let target = hud
        .show_ask_panel
        .and_then(|id| players.iter().find(|player| player.id == id));
    if let Some(me) = target.filter(|target| target.id == my_pid) {
        // Our own id stands for every ally. The richest one sizes the Ask presets and the
        // roomiest one the Give presets; the server still caps each copy for its ally.
        let partners: Vec<_> = me.trade_partners(players).collect();
        let most = |value: fn(&sow_core::protocol::PlayerSnapshot) -> f64| {
            partners
                .iter()
                .map(|player| value(player))
                .fold(0.0, f64::max)
        };
        let troops = most(|player| player.troops);
        payload["transfer"] = serde_json::json!({
            "target_id": me.id,
            "target_name": "",
            "target_avatar": sow_core::player::avatar_identity(me),
            "target_alive": !partners.is_empty(),
            "can_move_resources": !partners.is_empty(),
            "target_gold": most(|player| player.gold),
            "target_troops": troops,
            "target_max_troops": troops + most(|player| (player.max_troops - player.troops).max(0.0)),
            "confirm_pending": hud.transfer_confirm_pending,
            "mode": hud.transfer_mode.map(crate::ui::hud::state::TransferMode::as_str),
            "all_allies": partners.len(),
        });
    } else if let Some(target) = target {
        let can_move_resources = players
            .iter()
            .find(|player| player.id == my_pid)
            .is_some_and(|me| {
                me.alive
                    && target.alive
                    && (me.alliances.contains(&target.id)
                        || (me.team.is_some() && me.team == target.team))
            });
        payload["transfer"] = serde_json::json!({
            "target_id": target.id,
            "target_name": &target.name,
            "target_avatar": sow_core::player::avatar_identity(target),
            "target_alive": target.alive,
            "can_move_resources": can_move_resources,
            "target_gold": target.gold,
            "target_troops": target.troops,
            "target_max_troops": target.max_troops,
            "confirm_pending": hud.transfer_confirm_pending,
            "mode": hud.transfer_mode.map(crate::ui::hud::state::TransferMode::as_str),
        });
    }
    if let Some(ally_id) = hud.show_betrayal_warning.or(hud.betrayal_warning_cached) {
        let is_teammate = team_betrayal_enabled
            && players
                .iter()
                .find(|player| player.id == my_pid)
                .zip(players.iter().find(|player| player.id == ally_id))
                .is_some_and(|(me, target)| me.team.is_some() && me.team == target.team);
        payload["betrayal"] = serde_json::json!({
            "ally_id": ally_id,
            "ally_name": players.iter().find(|player| player.id == ally_id).map(|player| player.name.as_str()).unwrap_or_default(),
            "ally_avatar": sow_core::player::avatar_identity_for_player_id(players, ally_id),
            "is_teammate": is_teammate,
        });
    }
}

fn localized_text_payload(text: &crate::ui::UiText) -> serde_json::Value {
    let values = text
        .values
        .iter()
        .map(|(key, value)| ((*key).to_string(), serde_json::Value::String(value.clone())))
        .collect::<serde_json::Map<_, _>>();
    serde_json::json!({ "key": text.key, "values": values })
}

fn splash_job_name(job: &crate::ui::loading_screen::SplashJob) -> &'static str {
    match job {
        crate::ui::loading_screen::SplashJob::Boot => "Boot",
        crate::ui::loading_screen::SplashJob::EnterGame => "EnterGame",
        crate::ui::loading_screen::SplashJob::ExitGame => "ExitGame",
    }
}

fn leader_id(leader: sow_core::player::Leader) -> String {
    leader.wire_id().to_string()
}

fn loader_leader_id(splash: &crate::ui::loading_screen::SplashState) -> Option<String> {
    if splash.use_random_art {
        Some("random".to_string())
    } else {
        splash.loader_leader.map(leader_id)
    }
}

fn notice_name(notice: Option<crate::LobbyNotice>) -> Option<&'static str> {
    match notice {
        Some(crate::LobbyNotice::HostLeft) => Some("host_left"),
        Some(crate::LobbyNotice::Kicked) => Some("kicked"),
        Some(crate::LobbyNotice::Banned) => Some("banned"),
        None => None,
    }
}

fn campaign_payload(progress: &crate::player_progress::PlayerProgress) -> serde_json::Value {
    let episodes: Vec<serde_json::Value> = CampaignId::all()
        .into_iter()
        .filter(|episode| sow_data::campaign::episode_is_published(episode.episode_id()))
        .map(|episode| {
            let completed = episode.is_completed(progress);
            let unlocked = episode.is_unlocked(progress);
            serde_json::json!({
                "id": episode.episode_id(),
                "map_name": episode.map_id(),
                "hero_slug": episode.featured_hero_slug(),
                "hero_name": episode.featured_hero_name(),
                "title": localized_text_payload(&episode.menu_title_text()),
                "subtitle": localized_text_payload(&episode.menu_subtitle_text()),
                "completed": completed,
                "unlocked": unlocked,
                "replayable": unlocked,
            })
        })
        .collect();
    let continue_episode = CampaignId::all().into_iter().find(|episode| {
        sow_data::campaign::episode_is_published(episode.episode_id())
            && episode.is_unlocked(progress)
            && !episode.is_completed(progress)
    });
    serde_json::json!({
        "tutorial_completed": CampaignId::intro_completed(progress),
        "tutorial_skipped": progress.tutorial_skipped,
        "intro_completion_pending": progress.pending_campaign_completions.contains(sow_data::campaign::INTRO_EPISODE_ID),
        "tactics_completed": sow_data::campaign::tactics_completed(&progress.completed_episodes),
        "intro_hero_draft_episode": sow_data::campaign::INTRO_EPISODE_ID,
        "intro_hero_draft_pool": sow_data::campaign::INTRO_HERO_DRAFT_POOL,
        "conquest_streak": progress.conquest_streak,
        "best_conquest_streak": progress.best_conquest_streak,
        "supercharger_tier": progress.supercharger_tier(),
        "episodes": episodes,
        "continue_episode": continue_episode.map(CampaignId::episode_id),
    })
}

/// The hover card and the tutorial pointer each have their own channel. Both follow the mouse, so
/// folding them into the HUD payload rebuilt and re-parsed the whole HUD on every move.
fn publish_json_channel(
    last: &'static std::thread::LocalKey<RefCell<String>>,
    channel: &str,
    value: &serde_json::Value,
) {
    let Ok(serialized) = serde_json::to_string(value) else {
        return;
    };
    let unchanged = last.with(|last| last.borrow().as_str() == serialized.as_str());
    if unchanged {
        return;
    }
    let Some(window) = web_sys::window() else {
        last.with(|last| *last.borrow_mut() = serialized);
        return;
    };
    let js_str = JsValue::from_str(&serialized);
    last.with(|last| *last.borrow_mut() = serialized);
    let Ok(function) = js_sys::Reflect::get(window.as_ref(), &JsValue::from_str(channel)) else {
        return;
    };
    let Ok(update) = function.dyn_into::<js_sys::Function>() else {
        return;
    };
    if let Err(error) = update.call1(window.as_ref(), &js_str) {
        web_sys::console::error_2(
            &JsValue::from_str(&format!("[WEB MENU] {channel} failed")),
            &error,
        );
    }
}

pub(crate) fn publish_hover_card(app: &SowApp) {
    // Aiming a nuke needs the whole map in view: the territory card stays away until it is fired or cancelled.
    let hovered_owner = if app.ui.app.hud_state.selected_nuke_kind.is_some() {
        0
    } else {
        app.hovered_tile_owner().1
    };
    let my_pid = app
        .sim
        .my_player_id
        .unwrap_or(app.ui.app.hud_state.my_player_id);
    let hovered_building_tile = if hovered_owner == my_pid {
        app.ui.hovered_building.map(|(tile_idx, _)| tile_idx)
    } else {
        None
    };
    let snapshot = app.sim.current_snapshot.as_ref();
    let engine = app.sim.engine.as_ref();
    let hovered_era = if hovered_owner != 0 {
        engine.filter(|engine| engine.eras_enabled()).map(|engine| {
            let era = engine.eras.era_of(hovered_owner);
            (era as u8, era.key())
        })
    } else {
        None
    };
    let era_idx = hovered_era.map(|(index, _)| index);
    let hover_refresh_ticks =
        ((HOVER_REFRESH_MS / app.sim.config.tick_rate_ms.max(1.0)).ceil() as u64).max(1);
    let hover_bucket = snapshot
        .filter(|_| hovered_owner != 0)
        .map(|s| s.tick / hover_refresh_ticks);
    let hover_input = hover_bucket.map(|bucket| {
        (
            bucket,
            hovered_owner,
            my_pid,
            app.ui.nameplates.avatar_revision,
            era_idx,
            hovered_building_tile,
        )
    });
    let unchanged_input = LAST_HOVER_INPUT.with(|last| {
        if last.get() == Some(hover_input) {
            true
        } else {
            last.set(Some(hover_input));
            false
        }
    });
    if unchanged_input {
        return;
    }
    let hover_started_at = crate::diag::startup_perf_timer();
    let mut hovered = match (snapshot, engine, hover_bucket) {
        (Some(snapshot), Some(engine), Some(bucket)) if hovered_owner != 0 => {
            cached_hover_payload(snapshot, engine, bucket, hovered_owner, my_pid, hovered_era)
        }
        _ => serde_json::Value::Null,
    };
    if let (Some(snapshot), Some(tile_idx)) = (snapshot, hovered_building_tile)
        && let Some(preview) = hovered_building_preview_payload(app, snapshot, tile_idx, my_pid)
    {
        hovered["building_preview"] = preview;
    }
    if let Some(player) = snapshot.and_then(|snapshot| {
        snapshot
            .players
            .iter()
            .find(|player| player.id == hovered_owner)
    }) {
        decorate_player_avatar(&mut hovered, player, app);
    }
    publish_json_channel(&LAST_HOVER_CARD, "SOW_hover_card_update", &hovered);
    if let Some(started_at) = hover_started_at {
        crate::diag::record_startup_perf(crate::diag::StartupMetric::HoverPublish, started_at);
    }
}

pub(crate) fn publish_tutorial_pointer(app: &SowApp) {
    let pointer = if app.ui.tutorial_active && app.net.is_offline {
        tutorial_pointer_screen(app)
    } else {
        None
    };
    if pointer.is_none() && LAST_TUTORIAL_POINTER.with(|last| last.borrow().as_str() == "null") {
        return;
    }
    let value = match pointer {
        Some((x, y)) => serde_json::json!({ "x": x, "y": y }),
        None => serde_json::Value::Null,
    };
    publish_json_channel(
        &LAST_TUTORIAL_POINTER,
        "SOW_tutorial_pointer_update",
        &value,
    );
}

/// Screen positions of the placement controls, in CSS pixels.
fn placement_screen_anchors(
    app: &SowApp,
    placement: crate::ui::hud::state::BuildingPlacement,
    screen_scale: f32,
) -> serde_json::Value {
    let controls = crate::input::placement::placement_controls(
        placement.kind,
        placement.tile_idx,
        app.sim.map_w,
        &app.input,
        screen_scale,
    );
    let css = |point: [f32; 2]| [point[0] / screen_scale, point[1] / screen_scale];
    let center = css(controls.center);
    serde_json::json!({
        "anchor_x": center[0],
        "anchor_y": center[1],
        "arrows": {
            "up": css(controls.arrows[0].1),
            "right": css(controls.arrows[1].1),
            "down": css(controls.arrows[2].1),
            "left": css(controls.arrows[3].1),
        },
    })
}

/// The tracked nuke as `(projectile ID, world point, board point)`: the board point carries its air height.
type TutorialNukePosition = (u64, [f32; 2], Option<[f32; 2]>);

fn tutorial_mover_world_positions(
    app: &SowApp,
    snapshot: &sow_core::protocol::SimSnapshot,
    linear_alpha: f32,
) -> (
    Option<TutorialNukePosition>,
    Option<(u64, [f32; 2])>,
    Option<(u64, [f32; 2])>,
) {
    if !app.ui.tutorial_active || !app.net.is_offline {
        return (None, None, None);
    }
    let my_pid = app
        .sim
        .my_player_id
        .unwrap_or(app.ui.app.hud_state.my_player_id);
    let ffa = app.ui.tutorial_campaign.episode_id() == "deploy_ffa";
    let focus = app.sim.tutorial_observation.guide_focus.as_str();
    let (map_w, map_h) = (app.sim.map_w, app.sim.map_h);

    let active_nuke_world = if !ffa
        || matches!(focus, "strike" | "strike_neighbor" | "incoming_nuke")
    {
        app.sim.engine.as_ref().and_then(|engine| {
            engine
                .projectiles
                .iter()
                .find(|projectile| {
                    (projectile.owner_id == my_pid) != (focus == "incoming_nuke")
                        && projectile.active
                        && matches!(projectile.kind, sow_core::game::ProjectileKind::Nuke { .. })
                })
                .and_then(|projectile| {
                    let world = app
                        .ui
                        .mover_scene
                        .interpolated_nuke_world(projectile.id, linear_alpha)
                        .or_else(|| {
                            tutorial_tile_world(
                                projectile.path.get(projectile.path_cursor).copied(),
                                map_w,
                                map_h,
                            )
                        })?;
                    let board = app.ui.mover_scene.nuke_board_world(
                        projectile.id,
                        linear_alpha,
                        app.input.tabletop.as_deref(),
                    );
                    Some((projectile.id, world, board))
                })
        })
    } else {
        None
    };

    let warship_world = if !ffa || matches!(focus, "fleet" | "fleet_move") {
        let selected = &app.ui.app.hud_state.selected_warship_ids;
        let owned_warship = |fleet: &&sow_core::protocol::FleetSnapshot| {
            fleet.owner_id == my_pid
                && fleet.unit_type == sow_core::game::UnitType::Warship
                && fleet.troops > 0.0
        };
        snapshot
            .fleets
            .iter()
            .filter(owned_warship)
            .find(|fleet| selected.contains(&fleet.id))
            .or_else(|| snapshot.fleets.iter().find(owned_warship))
            .and_then(|fleet| {
                app.ui
                    .mover_scene
                    .interpolated_fleet_world(fleet.id, linear_alpha)
                    .or_else(|| tutorial_tile_world(Some(fleet.current_tile), map_w, map_h))
                    .map(|world| (fleet.id, world))
            })
    } else {
        None
    };

    let active_boat_world = if focus == "navigation" {
        snapshot
            .fleets
            .iter()
            .find(|fleet| {
                fleet.owner_id == my_pid
                    && fleet.unit_type == sow_core::game::UnitType::TransportShip
            })
            .and_then(|fleet| {
                app.ui
                    .mover_scene
                    .interpolated_fleet_world(fleet.id, linear_alpha)
                    .or_else(|| tutorial_tile_world(Some(fleet.current_tile), map_w, map_h))
                    .map(|world| (fleet.id, world))
            })
    } else {
        None
    };

    (active_nuke_world, warship_world, active_boat_world)
}

/// Camera and HUD follow the same interpolated entity, including when a second
/// transport replaces the first. UI orders and manual gestures always take priority.
pub(crate) fn tutorial_follow_point(app: &SowApp) -> Option<(u64, [f32; 2])> {
    let focus = app.sim.tutorial_observation.guide_focus.as_str();
    if !matches!(
        focus,
        "navigation" | "strike" | "strike_neighbor" | "incoming_nuke" | "fleet" | "fleet_move"
    ) || tutorial_camera_user_interacting(app)
        || app.input.camera_shot.is_some()
        || app.input.map_context_menu.is_some()
        || app.ui.app.hud_state.show_ask_panel.is_some()
        || app.ui.app.hud_state.building_placement.is_some()
    {
        return None;
    }
    let snapshot = app.sim.current_snapshot.as_ref()?;
    let alpha = app.time.interp.linear_alpha(web_time::Instant::now());
    let (missile, warship, boat) = tutorial_mover_world_positions(app, snapshot, alpha);
    match focus {
        "navigation" => boat,
        "fleet" | "fleet_move" => {
            // Show where the escort is needed while the player picks a destination, then the ship.
            let my_pid = app
                .sim
                .my_player_id
                .unwrap_or(app.ui.app.hud_state.my_player_id);
            tutorial_warship_guide_tiles(app, my_pid)
                .0
                .and_then(|ship_tile| tutorial_escort_tile(app, ship_tile))
                .and_then(|tile| {
                    tutorial_tile_world(Some(tile), app.sim.map_w, app.sim.map_h)
                        .map(|world| (u64::MAX - u64::from(tile), world))
                })
                .or(warship)
        }
        _ => missile.map(|(id, world, _)| (id, world)),
    }
}

/// Positions of the open placement controls, radial menu, and tracked tutorial movers. They move
/// every frame while panning or flying, so they travel alone instead of rebuilding the whole HUD.
pub(crate) fn publish_world_anchors(app: &SowApp) {
    let screen_scale = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
    let placement = app
        .ui
        .app
        .hud_state
        .building_placement
        .map(|placement| placement_screen_anchors(app, placement, screen_scale));
    let ring = app
        .input
        .map_context_menu
        .filter(|menu| menu.view == MapContextMenuView::Radial)
        .map(|menu| serde_json::json!({ "x": menu.x / screen_scale, "y": menu.y / screen_scale }));
    let tutorial_movers = if app.ui.tutorial_active && app.net.is_offline {
        let viewport_w = app.input.screen_w / screen_scale;
        let viewport_h = app.input.screen_h / screen_scale;
        let linear_alpha = app.time.interp.linear_alpha(web_time::Instant::now());
        let (nuke_world, warship_world, boat_world) = app
            .sim
            .current_snapshot
            .as_ref()
            .map_or((None, None, None), |snapshot| {
                tutorial_mover_world_positions(app, snapshot, linear_alpha)
            });
        let project = |world_opt: Option<(u64, [f32; 2])>| {
            let (id, world) = world_opt?;
            let point = crate::render::world::overlays::world_to_screen(
                world[0],
                world[1],
                &app.input,
                screen_scale,
            );
            let ([x, y], offscreen) = tutorial_screen_anchor(point, viewport_w, viewport_h)?;
            Some(serde_json::json!({
                "x": x,
                "y": y,
                "offscreen": offscreen,
                "id": id, "world_x": world[0],
                "world_y": world[1],
            }))
        };
        let active_nuke = nuke_world.and_then(|(id, world, board)| {
            let point = board.map_or_else(
                || {
                    crate::render::world::overlays::world_to_screen(
                        world[0],
                        world[1],
                        &app.input,
                        screen_scale,
                    )
                },
                |board| {
                    let [x, y] = app.input.board_to_screen(board);
                    [x / screen_scale, y / screen_scale]
                },
            );
            let ([x, y], offscreen) = tutorial_screen_anchor(point, viewport_w, viewport_h)?;
            Some(serde_json::json!({
                "x": x,
                "y": y,
                "offscreen": offscreen,
                "id": id, "world_x": world[0],
                "world_y": world[1],
            }))
        });
        let warship = project(warship_world);
        let active_boat = project(boat_world);
        (active_nuke.is_some() || warship.is_some() || active_boat.is_some()).then(|| {
            serde_json::json!({
                "active_nuke": active_nuke,
                "warship": warship,
                "active_boat": active_boat,
            })
        })
    } else {
        None
    };
    if placement.is_none() && ring.is_none() && tutorial_movers.is_none() {
        LAST_WORLD_ANCHORS.with(|last| last.borrow_mut().clear());
        return;
    }
    publish_json_channel(
        &LAST_WORLD_ANCHORS,
        "SOW_world_anchor_update",
        &serde_json::json!({
            "placement": placement,
            "ring": ring,
            "tutorial_movers": tutorial_movers,
        }),
    );
}

pub(crate) fn publish_diagnostics(app: &SowApp) {
    let show = app.ui.app.settings_state.show_fps_ping;
    let fps = (show && app.time.current_fps > 0).then_some(app.time.current_fps);
    let ping = if show { app.net.current_ping_ms } else { None };
    let key = (show, fps, ping);
    let changed = LAST_DIAGNOSTICS.with(|last| {
        if last.get() == Some(key) {
            false
        } else {
            last.set(Some(key));
            true
        }
    });
    if !changed {
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(function) = js_sys::Reflect::get(
        window.as_ref(),
        &JsValue::from_str("SOW_diagnostics_update"),
    ) else {
        return;
    };
    let Ok(update) = function.dyn_into::<js_sys::Function>() else {
        return;
    };
    let fps_val = fps.map_or(JsValue::NULL, |v| JsValue::from_f64(f64::from(v)));
    let ping_val = ping.map_or(JsValue::NULL, |v| JsValue::from_f64(f64::from(v)));
    let _ = update.call2(window.as_ref(), &fps_val, &ping_val);
}

/// Emote definitions and hero voices never change, so the page gets them once, not per update.
fn publish_emote_catalog() {
    if EMOTE_CATALOG_SENT.get() {
        return;
    }
    let catalog = serde_json::json!({
        "emotes": sow_core::emote::EMOTES,
        "hero_voices": sow_core::player::Leader::all_known()
            .filter_map(|leader| {
                sow_i18n::hero_emote_profiles()
                    .get(leader.id())
                    .map(|voice| (leader.id(), voice.as_str()))
            })
            .collect::<BTreeMap<_, _>>(),
        "hero_custom_ids": sow_i18n::hero_emote_custom_ids(),
    });
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(catalog) = js_sys::JSON::parse(&catalog.to_string()) else {
        return;
    };
    if js_sys::Reflect::set(
        window.as_ref(),
        &JsValue::from_str("SOW_EMOTE_CATALOG"),
        &catalog,
    )
    .is_ok()
    {
        EMOTE_CATALOG_SENT.set(true);
    }
}

/// DOM never receives transient textures, map bytes, or internal auth/session material.
pub(crate) fn publish_state(app: &mut SowApp) {
    let rust_build_started_at = crate::diag::startup_perf_timer();
    refresh_web_leaderboard_cache(app);

    let loader_progress = loader_progress_percent(&app.ui.app.splash_state);

    let payload = if app.ui.app.phase == crate::ClientPhase::Playing {
        LAST_MENU_INPUTS.with(|last| *last.borrow_mut() = None);
        publish_emote_catalog();
        let Some(has_combat_operations) = hud_changed_and_update(app) else {
            return;
        };
        let hud_payload = build_hud_payload(app, has_combat_operations);
        serde_json::json!({
            "phase": "Playing",
            "account_id": app.progress_account_id,
            "loader_cycle_id": app.ui.app.splash_state.cycle_id,
            "loader_job": splash_job_name(&app.ui.app.splash_state.job),
            "loader_leader": loader_leader_id(&app.ui.app.splash_state),
            "loader_progress": loader_progress,
            "loader_done": app.ui.app.splash_state.done,
            "hud": hud_payload,
            "settings": settings_payload(app),
        })
    } else {
        LAST_HUD_KEY.with(|last| *last.borrow_mut() = None);
        LAST_MY_PLAYER.with(|cache| *cache.borrow_mut() = None);
        LAST_HUD_TICK_SUMMARY.with(|cache| cache.set(None));
        LAST_WEB_TOP_THREE_TICK.with(|tick| tick.set(None));
        LAST_WEB_HOVER_PAYLOAD.with(|cache| *cache.borrow_mut() = None);
        LAST_WEB_BUILDING_DETAIL.with(|cache| *cache.borrow_mut() = None);
        LAST_HOVER_INPUT.with(|last| last.set(None));
        LAST_DIAGNOSTICS.with(|last| last.set(None));
        LAST_HOVER_CARD.with(|last| last.borrow_mut().clear());
        LAST_TUTORIAL_POINTER.with(|last| last.borrow_mut().clear());
        LAST_WORLD_ANCHORS.with(|last| last.borrow_mut().clear());
        LAST_LEADERBOARD.with(|last| last.borrow_mut().clear());
        LAST_WEB_INBOX_PAYLOAD.with(|cache| *cache.borrow_mut() = None);
        LAST_PUBLISHED_INBOX.with(|last| last.set(None));
        app.ui.show_leaderboard = false;
        app.ui.show_dev_sidebar = false;
        app.ui.app.hud_state.show_alliance_inbox = false;
        app.ui.leaderboard_top_three = [None; 3];
        app.ui.leaderboard_refresh_at = None;
        app.ui.leaderboard_publish_pending = false;

        let inputs = menu_inputs(app);
        if LAST_MENU_INPUTS.with(|last| last.borrow().as_ref() == Some(&inputs)) {
            return;
        }
        let payload = menu_payload(&inputs);
        LAST_MENU_INPUTS.with(|last| *last.borrow_mut() = Some(inputs));
        payload
    };

    let Ok(serialized) = serde_json::to_string(&payload) else {
        log::warn!("[WEB MENU] failed to serialize state");
        LAST_MENU_INPUTS.with(|last| *last.borrow_mut() = None);
        return;
    };

    let unchanged = LAST_PUBLISHED.with(|last| last.borrow().as_str() == serialized.as_str());
    if unchanged {
        return;
    }
    if let Some(started_at) = rust_build_started_at {
        crate::diag::record_startup_perf(crate::diag::StartupMetric::MenuRustBuild, started_at);
    }
    crate::diag::record_menu_payload_bytes(serialized.len());
    let Some(window) = web_sys::window() else {
        LAST_PUBLISHED.with(|last| *last.borrow_mut() = serialized);
        return;
    };
    let js_str = JsValue::from_str(&serialized);
    LAST_PUBLISHED.with(|last| *last.borrow_mut() = serialized);
    let _ = js_sys::Reflect::set(
        window.as_ref(),
        &JsValue::from_str("SOW_MENU_STATE"),
        &js_str,
    );
    if let Ok(func_val) =
        js_sys::Reflect::get(window.as_ref(), &JsValue::from_str("SOW_onStateUpdate"))
    {
        if let Ok(func) = func_val.dyn_into::<js_sys::Function>() {
            let js_call_started_at = crate::diag::startup_perf_timer();
            if let Err(error) = func.call1(window.as_ref(), &js_str) {
                web_sys::console::error_2(
                    &JsValue::from_str("[WEB MENU] state update failed"),
                    &error,
                );
            }
            if let Some(started_at) = js_call_started_at {
                crate::diag::record_startup_perf(
                    crate::diag::StartupMetric::MenuJsCall,
                    started_at,
                );
            }
        }
    }
}

/// Whole percent: the loader bar shows no finer step, and a steady value lets the dedupe
/// in `publish_state` skip the JS side while the loader creeps forward.
fn loader_progress_percent(splash: &crate::ui::loading_screen::SplashState) -> f32 {
    (splash.progress.clamp(0.0, 1.0) * 100.0).round() / 100.0
}

fn settings_payload(app: &SowApp) -> serde_json::Value {
    let settings = &app.ui.app.settings_state;
    serde_json::json!({
        "mute_all": settings.mute_all,
        "music_volume": settings.music_volume,
        "sfx_volume": settings.sfx_volume,
        "reduced_motion": settings.reduced_motion,
        "free_zoom_out": settings.free_zoom_out,
        "graphics_quality": settings.graphics_quality.as_str(),
        "graphics_textures_pending": app.graphics_textures_pending(),
        "terrain_relief": settings.terrain_relief,
        "auto_place_districts": settings.auto_place_districts,
        "show_fps_ping": settings.show_fps_ping,
        "show_match_clock": settings.show_match_clock,
        "haptics": settings.haptics,
        "show_dev_tools": settings.show_dev_tools,
        "show_dev_tools_available": cfg!(any(feature = "dev", debug_assertions)),
    })
}

/// Every value the non-Playing menu payload reads, owned. `publish_state` compares it with the
/// last published set and skips the rebuild when nothing changed. `menu_payload` takes only this
/// struct, so no payload value can come from live state that `menu_inputs` does not capture.
#[derive(PartialEq)]
struct MenuInputs {
    phase: crate::ClientPhase,
    loader_cycle_id: u32,
    loader_job: crate::ui::loading_screen::SplashJob,
    loader_leader: Option<String>,
    loader_progress: f32,
    loader_done: bool,
    boot_campaign: Option<String>,
    intro_draft_prewarm: bool,
    first_run_onboarding_enabled: bool,
    connected: bool,
    connecting: bool,
    waiting: bool,
    ranked_search_active: bool,
    ranked_ffa_search_active: bool,
    ranked_search_remaining_secs: u32,
    ranked_matchup: Option<sow_core::protocol::LobbyInfo>,
    match_preparing: bool,
    player_name: String,
    selected_leader: sow_core::player::Leader,
    prefer_random_leader: bool,
    show_browser: bool,
    show_create: bool,
    join_lobby_code: String,
    joined_lobby_id: Option<u64>,
    pending_lobby_id: Option<u64>,
    is_lobby_host: bool,
    my_player_id: Option<u16>,
    downloading_map: bool,
    map_download_progress: u8,
    map_download_error: bool,
    lobbies: Vec<sow_core::protocol::LobbyInfo>,
    error: Option<serde_json::Value>,
    notice: Option<crate::LobbyNotice>,
    custom_game_config: Box<sow_core::game_config::GameConfig>,
    custom_game_is_private: bool,
    custom_game_is_sp: bool,
    store_busy: bool,
    progress: crate::player_progress::PlayerProgress,
    rotation_period: u64,
    /// The daily offers change with it, so the payload has to follow.
    offer_day: u64,
    free_leaders: Vec<String>,
    account_id: Option<String>,
    profile_ready: bool,
    name_save_pending: bool,
    quick_match_revision: u64,
    menu_guide_save_pending: bool,
    mission_claim_result: Option<crate::ui::main_menu::MissionClaimResult>,
    menu_return: Option<crate::app::MenuReturnContext>,
    map_catalog: Option<Vec<sow_core::maps::MapCatalogEntry>>,
    settings: serde_json::Value,
}

fn menu_inputs(app: &SowApp) -> MenuInputs {
    let state = &app.ui.app.main_menu_state;
    let splash = &app.ui.app.splash_state;
    let selected_leader = state.selected_leader;
    let now_secs = (js_sys::Date::now().max(0.0) / 1000.0) as u64;
    let rotation_period = sow_data::commerce::rotation_period(now_secs);
    let visible_route = state.visible_route();
    let identity = crate::store_portals::load_identity(&state.player_name);
    let account_id = if identity.provider == "sow" {
        identity
            .external_id
            .filter(|id| !id.is_empty())
            .or_else(|| app.progress_account_id.clone())
    } else {
        app.progress_account_id.clone()
    };
    MenuInputs {
        phase: app.ui.app.phase,
        loader_cycle_id: splash.cycle_id,
        loader_job: splash.job,
        loader_leader: loader_leader_id(splash),
        loader_progress: loader_progress_percent(splash),
        loader_done: splash.done,
        boot_campaign: app.boot_campaign_pending.clone(),
        intro_draft_prewarm: app.intro_draft_prewarm.is_some(),
        first_run_onboarding_enabled: crate::campaign::FIRST_RUN_ONBOARDING_ENABLED,
        connected: state.is_connected,
        connecting: state.is_connecting,
        waiting: state.is_waiting,
        ranked_search_active: state.ranked_search_active,
        ranked_ffa_search_active: state.ranked_ffa_search_active,
        ranked_search_remaining_secs: state.ranked_search_remaining_secs,
        ranked_matchup: if (app.ui.app.phase == crate::ClientPhase::MainMenu && state.is_waiting)
            || (app.ui.app.phase == crate::ClientPhase::Splash
                && splash.job == crate::ui::loading_screen::SplashJob::EnterGame)
        {
            state.ranked_matchup.clone()
        } else {
            None
        },
        match_preparing: app
            .ui
            .app
            .hud_state
            .sync_state
            .as_ref()
            .is_some_and(|sync| sync.is_starting),
        player_name: state.player_name.clone(),
        selected_leader,
        prefer_random_leader: state.prefer_random_leader,
        show_browser: matches!(visible_route, crate::ui::main_menu::MainMenuRoute::Browser),
        show_create: matches!(visible_route, crate::ui::main_menu::MainMenuRoute::Create),
        join_lobby_code: state.join_lobby_code.clone(),
        joined_lobby_id: state.joined_lobby_id,
        pending_lobby_id: state.pending_join_lobby_id,
        is_lobby_host: state.is_lobby_host,
        my_player_id: state.my_player_id,
        downloading_map: state.is_downloading_map,
        map_download_progress: state.map_download_progress,
        map_download_error: state.map_download_error.is_some(),
        lobbies: state.lobbies.clone(),
        error: state.error_message.as_ref().map(localized_text_payload),
        notice: state.notice,
        custom_game_config: state.custom_game_config.clone(),
        custom_game_is_private: state.custom_game_is_private,
        custom_game_is_sp: state.custom_game_is_sp,
        store_busy: state.store_busy,
        progress: app.progress.clone(),
        rotation_period,
        offer_day: sow_data::commerce::offer_day(now_secs),
        free_leaders: if state.store_catalog.rotation_period == rotation_period {
            state.store_catalog.free_leaders.clone()
        } else {
            Vec::new()
        },
        account_id,
        profile_ready: app.profile_last_applied_request > 0,
        name_save_pending: app.pending_display_name.is_some(),
        quick_match_revision: app.quick_match_revision,
        menu_guide_save_pending: app.menu_guide_save_pending,
        mission_claim_result: state.mission_claim_result.clone(),
        menu_return: app.menu_return.clone(),
        map_catalog: app.ui.app.asset_loader.map_catalog.clone(),
        settings: settings_payload(app),
    }
}

fn menu_payload(inputs: &MenuInputs) -> serde_json::Value {
    let progress = &inputs.progress;
    let free_leaders = inputs
        .free_leaders
        .iter()
        .filter_map(|id| sow_data::commerce::leader_from_id(id))
        .collect::<Vec<_>>();
    let now_secs = (js_sys::Date::now().max(0.0) / 1000.0) as u64;
    let mut store_catalog = sow_data::commerce::catalog_for_profile(
        &progress.owned_leaders,
        &progress.owned_skins,
        progress.crowns,
        progress.gems,
        inputs.rotation_period,
        &free_leaders,
    );
    store_catalog.offers = sow_data::commerce::store_offers(now_secs);
    store_catalog.bundles = sow_data::commerce::store_bundles(now_secs);
    let leaders: Vec<serde_json::Value> = sow_core::player::Leader::all()
        .map(|leader| {
            let slug = leader.id();
            let offer = store_catalog
                .leaders
                .iter()
                .find(|offer| offer.id.as_str() == slug)
                .expect("leader catalog must contain every leader");
            let stats = progress
                .leader_stats
                .get(leader.name())
                .or_else(|| progress.leader_stats.get(slug))
                .cloned()
                .unwrap_or_default();
            let leader_xp = progress
                .leader_xp
                .get(leader.name())
                .or_else(|| progress.leader_xp.get(slug))
                .copied()
                .unwrap_or(0);
            serde_json::json!({
                "id": leader_id(leader),
                "name": leader.display_name(),
                "civilization": leader.civilization(),
                "civilization_key": format!("heroes.leader_{slug}_civilization"),
                "perk_key": format!("site.leader_{slug}_description"),
                "region": leader.character().region,
                "gender": leader.character().gender,
                "slug": slug,
                "art_slug": leader.art_slug(),
                "free_rotation": offer.free_rotation,
                "permanently_free": offer.permanently_free,
                "owned": offer.owned,
                "available": offer.available,
                "cost_crowns": offer.cost_crowns,
                "cost_gems": offer.cost_gems,
                "rarity": leader.rarity(),
                "xp": leader_xp,
                "stats": stats,
            })
        })
        .collect();
    let map_catalog: Vec<serde_json::Value> = inputs
        .map_catalog
        .as_ref()
        .map(|entries| {
            entries
                .iter()
                .map(|entry| {
                    serde_json::json!({
                        "key": &entry.key,
                        "display_name": &entry.display_name,
                        "width": entry.width,
                        "height": entry.height,
                        "default_roster": &entry.default_roster,
                        "roster_presets": &entry.roster_presets,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let now_secs = (js_sys::Date::now().max(0.0) / 1000.0) as u64;
    let epoch_day = now_secs / 86_400;
    let rotation_period = sow_data::commerce::rotation_period(now_secs);
    let mut period_records = progress.missions_progress.clone();
    let mut daily_day = progress.daily_missions_day;
    let mut weekly_period = progress.weekly_missions_period;
    let mut daily_mission_ids = progress.daily_mission_ids.clone();
    let mut weekly_mission_ids = progress.weekly_mission_ids.clone();
    let mut daily_swaps_used = progress.daily_swaps_used;
    let mut weekly_swaps_used = progress.weekly_swaps_used;
    let mut daily_swapped_out_ids = progress.daily_swapped_out_ids.clone();
    let mut weekly_swapped_out_ids = progress.weekly_swapped_out_ids.clone();
    let playability = sow_data::missions::PlayabilityContext {
        owned_leaders: &progress.owned_leaders,
        free_rotation: &free_leaders,
        crowns: progress.crowns,
        gems: progress.gems,
    };
    let deal_salt =
        sow_data::missions::account_deal_salt(inputs.account_id.as_deref().unwrap_or(""));
    let tactics_completed = sow_data::campaign::tactics_completed(&progress.completed_episodes);
    sow_data::missions::sync_hands_for_periods(
        sow_data::missions::HandSyncState {
            records: &mut period_records,
            daily_day: &mut daily_day,
            daily_mission_ids: &mut daily_mission_ids,
            daily_swaps_used: &mut daily_swaps_used,
            daily_swapped_out_ids: &mut daily_swapped_out_ids,
            weekly_period: &mut weekly_period,
            weekly_mission_ids: &mut weekly_mission_ids,
            weekly_swaps_used: &mut weekly_swaps_used,
            weekly_swapped_out_ids: &mut weekly_swapped_out_ids,
        },
        epoch_day,
        rotation_period,
        tactics_completed,
        deal_salt,
        Some(&playability),
    );
    let mission_stats = sow_data::missions::MissionStats {
        player_level: progress.level.max(1),
        tutorial_completed: CampaignId::intro_completed(progress),
        tactics_completed,
        total_structures_built: progress.total_structures_built,
        matches_played: progress.matches_played,
        kills: progress.kills,
        ranked_matches: progress.ranked_matches,
        ranked_wins: progress.ranked_wins,
        empires_defeated: progress.empires_defeated,
        ..Default::default()
    };
    let missions = sow_data::missions::build_all_missions_view_with_hands(
        &mission_stats,
        &period_records,
        epoch_day,
        &daily_mission_ids,
        &weekly_mission_ids,
        deal_salt,
        Some(&playability),
    );

    // Unlocked achievements with an extra reward still waiting to be claimed.
    // The shell uses this for the profile "rewards ready" guidance marker.
    let claimable_achievements: Vec<String> = progress
        .unlocked_achievements
        .iter()
        .filter(|id| {
            let id = id.as_str();
            !progress.claimed_achievements.contains(id)
                && sow_data::rewards::achievement_rewards(id).is_some()
        })
        .cloned()
        .collect();

    serde_json::json!({
        "phase": phase_name(inputs.phase),
        "loader_cycle_id": inputs.loader_cycle_id,
        "loader_job": splash_job_name(&inputs.loader_job),
        "loader_leader": inputs.loader_leader,
        "loader_progress": inputs.loader_progress,
        "loader_done": inputs.loader_done,
        "boot_campaign": inputs.boot_campaign,
        "intro_draft_prewarm": inputs.intro_draft_prewarm,
        "first_run_onboarding_enabled": inputs.first_run_onboarding_enabled,
        "connected": inputs.connected,
        "connecting": inputs.connecting,
        "waiting": inputs.waiting,
        "ranked_search_active": inputs.ranked_search_active,
        "ranked_ffa_search_active": inputs.ranked_ffa_search_active,
        "ranked_search_remaining_secs": inputs.ranked_search_remaining_secs,
        "ranked_matchup": inputs.ranked_matchup,
        "match_preparing": inputs.match_preparing,
        "player_name": inputs.player_name,
        "generated_player_name": sow_data::ANIMAL_NAMES.iter().any(|animal| {
            inputs.player_name.strip_prefix(animal).is_some_and(|suffix| {
                suffix.len() == 4 && suffix.bytes().all(|byte| byte.is_ascii_digit())
            })
        }),
        "selected_leader": leader_id(inputs.selected_leader),
        "selected_leader_name": inputs.selected_leader.display_name(),
        "selected_civilization": inputs.selected_leader.civilization(),
        "prefer_random_leader": inputs.prefer_random_leader,
        "show_browser": inputs.show_browser,
        "show_create": inputs.show_create,
        "join_lobby_code": inputs.join_lobby_code,
        "joined_lobby_id": inputs.joined_lobby_id,
        "pending_lobby_id": inputs.pending_lobby_id,
        "is_lobby_host": inputs.is_lobby_host,
        "my_player_id": inputs.my_player_id,
        "downloading_map": inputs.downloading_map,
        "map_download_progress": inputs.map_download_progress,
        "map_download_error": inputs.map_download_error,
        "lobbies": inputs.lobbies,
        "error": inputs.error,
        "notice": notice_name(inputs.notice),
        "level": progress.level,
        "xp": progress.xp,
        "crowns": progress.crowns,
        "laurels": progress.laurels,
        "gems": progress.gems,
        "reward_receipts": progress.reward_receipts.values().collect::<Vec<_>>(),
        "menu_return": inputs.menu_return,
        "profile_ready": inputs.profile_ready,
        "menu_guides": progress.menu_guides,
        "menu_tips_disabled": progress.menu_tips_disabled,
        "name_save_pending": inputs.name_save_pending,
        "quick_match_revision": inputs.quick_match_revision,
        "menu_guide_save_pending": inputs.menu_guide_save_pending,
        "achievements": progress.unlocked_achievements,
        "claimed_achievements": progress.claimed_achievements,
        "claimable_achievements": claimable_achievements,
        "missions": missions,
        "missions_progress": progress.missions_progress,
        "daily_swaps_used": daily_swaps_used,
        "weekly_swaps_used": weekly_swaps_used,
        "daily_free_swaps_left": sow_data::missions::MAX_FREE_SWAPS_PER_PERIOD.saturating_sub(daily_swaps_used),
        "daily_total_swaps_left": sow_data::missions::MAX_TOTAL_SWAPS_PER_PERIOD.saturating_sub(daily_swaps_used),
        "weekly_free_swaps_left": sow_data::missions::MAX_FREE_SWAPS_PER_PERIOD.saturating_sub(weekly_swaps_used),
        "weekly_total_swaps_left": sow_data::missions::MAX_TOTAL_SWAPS_PER_PERIOD.saturating_sub(weekly_swaps_used),
        "ad_grants_left": sow_data::profile::ad_grants_left(progress.ad_double_day, progress.ad_doubles_today, now_secs),
        "campaign": campaign_payload(progress),
        "selected_skin": progress.selected_skin,
        "store_busy": inputs.store_busy,
        "mission_claim_result": inputs.mission_claim_result,
        "store": store_catalog,
        "native_purchase_scheme": "sow://purchase",
        "native_restore_scheme": "sow://restore",
        "account_id": inputs.account_id,
        "profile_stats": {
            "wins": progress.wins,
            "matches_played": progress.matches_played,
            "players_defeated": progress.players_defeated,
            "empires_defeated": progress.empires_defeated,
            "tribes_defeated": progress.tribes_defeated,
            "kills": progress.kills,
            "deaths": progress.deaths,
            "assists": progress.assists,
            "ranked_matches": progress.ranked_matches,
            "ranked_wins": progress.ranked_wins,
            "total_structures_built": progress.total_structures_built,
            "leader_xp": progress.leader_xp,
            "leader_stats": progress.leader_stats,
            "random_matches_played": progress.random_matches_played,
            "random_verified_wins": progress.random_verified_wins,
        },
        "leaders": leaders,
        "map_catalog": map_catalog,
        "custom_game_config": inputs.custom_game_config,
        "game_speed_presets": sow_core::game_config::GAME_SPEED_PRESETS
            .iter()
            .map(|(key, value)| serde_json::json!({ "key": key, "value": value }))
            .collect::<Vec<_>>(),
        "bot_limits": {
            "tribes": sow_core::game_config::GameConfig::max_tribe_bots(),
            "nations": sow_core::game_config::GameConfig::max_nation_bots(),
        },
        "custom_game_is_private": inputs.custom_game_is_private,
        "custom_game_is_sp": inputs.custom_game_is_sp,
        "hud": serde_json::Value::Null,
        "settings": inputs.settings,
    })
}
