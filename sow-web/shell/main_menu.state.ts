// Shape of the menu state published by sow-client/src/web_menu.rs (menu_payload).
// Types only: nothing here is emitted into the bundle. The Rust serializer is the
// source of truth; only the fields the menu reads are described.

export type LocalizedText = string | { key: string; values?: Record<string, unknown> };

export interface MenuLeader {
    id: string;
    slug: string;
    art_slug?: string;
    name?: string;
    civilization?: string;
    civilization_key?: string;
    perk_key?: string;
    region?: string;
    free_rotation?: boolean;
    permanently_free?: boolean;
    owned?: boolean;
    available?: boolean;
    cost_crowns?: number;
    cost_gems?: number;
    rarity?: "common" | "rare" | "epic" | "legendary";
    gender?: "female" | "male" | null;
    xp?: number;
    stats?: HeroCareerStats;
}

export interface HeroCareerStats {
    matches_played?: number;
    wins?: number;
    verified_wins?: number;
    kills?: number;
    deaths?: number;
    assists?: number;
    xp?: number;
}

export interface HeroBioSource {
    title: string;
    url: string;
}

export interface HeroBioSection {
    title: string;
    paragraphs: string[];
    evidence?: string;
    sources?: HeroBioSource[];
}

export interface HeroBioEntry {
    lang?: string;
    isSaga?: boolean;
    shortArticle?: boolean;
    highlight?: string;
    highlightLabel?: string;
    intro?: string[];
    sections?: HeroBioSection[];
    sourceNote?: string;
    evidenceLabel?: string;
    chapterSourcesLabel?: string;
    sources?: HeroBioSource[];
    title?: string;
    url?: string;
}

export interface MenuLobby {
    id: number;
    num_players: number;
    max_players: number;
    is_counting_down: boolean;
    timer_secs: number;
    map_name: string;
    game_mode: string;
    players: MenuLobbyPlayer[];
    has_password: boolean;
    host_name: string;
    bot_count: number;
    nation_count: number;
    global_speed_multiplier?: number;
    kind?: string;
    is_private?: boolean;
    bot_difficulty?: string;
    title?: string | null;
}

export interface MenuLobbyPlayer {
    name: string;
    is_ready: boolean;
    download_progress: number;
    leader: string | null;
    player_id: number;
    team: string | null;
}

export interface MenuCampaignEpisode {
    id: string;
    map_name?: string;
    hero_slug?: string | null;
    hero_name?: string | null;
    title: LocalizedText;
    subtitle: LocalizedText;
    completed: boolean;
    unlocked: boolean;
    replayable: boolean;
}

export interface MenuCampaign {
    tutorial_completed: boolean;
    tactics_completed?: boolean;
    advanced_tactics_completed?: boolean;
    advanced_tactics_hero_claimed?: string | null;
    hero_choice_pool?: string[];
    intro_hero_draft_episode?: string;
    intro_hero_draft_pool?: string[];
    reward_skin_id?: string | null;
    conquest_streak?: number;
    best_conquest_streak?: number;
    supercharger_tier?: number;
    episodes: MenuCampaignEpisode[];
    continue_episode: string | null;
}

type MenuConfigValue =
    string | number | boolean | null | MenuConfigValue[] | { [key: string]: MenuConfigValue };

export interface MenuCustomGameConfig {
    [field: string]: MenuConfigValue | undefined;
    max_players: number;
    bot_count: number;
    nation_count: number;
    team_count: number;
    bot_difficulty: string;
    seed: number;
    map_name: string;
    map_roster_preset: string | null;
    game_mode: string;
    map_width: number;
    map_height: number;
    random_spawn: boolean;
    global_speed_multiplier: number;
    auto_start_when_full?: boolean;
}

export interface MenuGameSpeedPreset {
    key: string;
    value: number;
}

export interface MenuRewardReceipt {
    id: string;
    match_id: string;
    xp: number;
    leader_xp: number;
    crowns: number;
    laurels: number;
    gems?: number;
    unlocked_leaders: string[];
    unlocked_skin?: string;
    unlocked_achievements?: string[];
    goal_advances?: MenuGoalAdvance[];
    created_at?: number;
    level_before?: number | null;
    level_after?: number | null;
    status: string;
    presented_at?: number | null;
    verification_status?: string;
}

export interface MenuGoalAdvance {
    chain_id: string;
    achievement_id: string;
    before: number;
    after: number;
    previous: number;
    target: number;
}

export interface MenuReturn {
    account_id: string;
    cycle_id: number;
    source: string;
    match_id: string;
    requested_screen: string | null;
    status: string;
    receipt_ids: string[];
    ranked_result?: RankedResult | null;
    ranked_result_presented?: boolean;
}

export interface RankedStep {
    score: number;
    tier: string;
    division: string | null;
}

export interface RankedLadder {
    steps: RankedStep[];
    max_score: number;
}

export interface RankedResult {
    ladder?: RankedLadder | null;
    queue?: string;
    placement?: number;
    total_contenders?: number;
    score_before: number;
    score_after: number;
    rating_delta: number;
    tier_before: string;
    tier_after: string;
    division_before: string | null;
    division_after: string | null;
    games_played: number;
    placements_complete: boolean;
    points_breakdown?: RankedPointsBreakdown | null;
}

export interface RankedPointsBreakdown {
    base: number;
    opponent: number;
    league: number;
    streak: number;
    protection: number;
    limit: number;
    protected_loss: boolean;
}

export interface MenuLeaderOffer {
    id: string;
    owned: boolean;
    free_rotation: boolean;
    permanently_free: boolean;
    available: boolean;
    cost_crowns: number;
    cost_gems: number;
}

export interface MenuSkinOffer {
    id: string;
    name: string;
    owned: boolean;
    cost_gems: number;
    cost_crowns: number;
    asset_path: string;
}

// sow-data commerce::StoreOffer: a daily or weekly discount priced by the server.
export interface MenuStoreOffer {
    id: string;
    cadence: "daily" | "weekly";
    kind: "leader" | "skin";
    item_id: string;
    currency: "gems" | "crowns";
    base_cost: number;
    cost: number;
    discount_percent: number;
    ends_at: number;
}

export interface MenuStoreBundleOffer {
    id: string;
    theme_key: string;
    title: string;
    subtitle: string;
    kind: "leader" | "skin";
    item_ids: string[];
    discount_percent: number;
    base_crowns: number;
    cost_crowns: number;
    base_gems: number;
    cost_gems: number;
    ends_at: number;
}

export interface MenuGemBundle {
    id: string;
    product_id: string;
    gems: number;
    asset_path: string;
    bonus_percent: number;
}

export interface MenuStore {
    crowns: number;
    gems: number;
    rotation_period: number;
    free_leaders: string[];
    leaders: MenuLeaderOffer[];
    skins: MenuSkinOffer[];
    gem_bundles: MenuGemBundle[];
    offers?: MenuStoreOffer[];
    bundles?: MenuStoreBundleOffer[];
}

export interface MenuSettings {
    mute_all: boolean;
    music_volume: number;
    sfx_volume: number;
    reduced_motion: boolean;
    free_zoom_out: boolean;
    graphics_quality?: "low" | "medium" | "high";
    graphics_textures_pending?: boolean;
    terrain_relief: boolean;
    auto_place_districts: boolean;
    show_fps_ping: boolean;
    show_match_clock: boolean;
    haptics: boolean;
    show_dev_tools: boolean;
    show_dev_tools_available: boolean;
}

export interface MenuMap {
    key: string;
    display_name: string;
    width: number;
    height: number;
    default_roster?: string | null;
    roster_presets?: { id: string; name: string }[];
}

export interface MenuMissionRecord {
    id: string;
    progress: number;
    completed: boolean;
    claimed: boolean;
    claimed_at?: number | null;
}

export interface MenuMission {
    id: string;
    category: "onboarding" | "daily" | "weekly";
    title_key: string;
    description_key: string;
    target: number;
    progress: number;
    completed: boolean;
    claimed: boolean;
    crowns_reward: number;
    gems_reward: number;
    reward_skin_id?: string | null;
    icon: string;
    order: number;
    locked?: boolean;
    unlock_level?: number;
    axis?: string;
    tag?: string;
    action_target?: string;
    swappable?: boolean;
}

export interface MenuProfileStats {
    wins: number;
    matches_played: number;
    players_defeated: number;
    empires_defeated: number;
    tribes_defeated: number;
    kills: number;
    deaths: number;
    assists: number;
    ranked_matches?: number;
    ranked_wins?: number;
    total_structures_built?: number;
    random_matches_played?: number;
    random_verified_wins?: number;
    leader_xp: number | Record<string, number>;
    leader_stats?: Record<string, HeroCareerStats>;
}

export interface MenuState {
    phase: string;
    loader_cycle_id: number;
    loader_job: string;
    loader_leader: string | null;
    loader_info_leader: string;
    loader_show_hero_briefing: boolean;
    loader_progress: number;
    loader_done: boolean;
    boot_campaign: string | null;
    intro_draft_prewarm?: boolean;
    intro_draft_ready?: boolean;
    first_run_onboarding_enabled?: boolean;
    connected: boolean;
    connecting: boolean;
    waiting: boolean;
    ranked_matchup?: MenuLobby | null;
    ranked_search_active?: boolean;
    ranked_ffa_search_active?: boolean;
    ranked_search_remaining_secs?: number;
    match_preparing: boolean;
    player_name: string;
    selected_leader: string;
    selected_leader_name: string;
    selected_civilization: string;
    prefer_random_leader: boolean;
    show_browser: boolean;
    show_create: boolean;
    join_lobby_code: string;
    joined_lobby_id: number | null;
    pending_lobby_id: number | null;
    is_lobby_host: boolean;
    my_player_id: number | null;
    downloading_map: boolean;
    map_download_progress: number;
    map_download_error: boolean;
    lobbies: MenuLobby[];
    error: LocalizedText | null;
    notice: string | null;
    level: number;
    xp: number;
    crowns: number;
    laurels: number;
    gems: number;
    reward_receipts: MenuRewardReceipt[];
    menu_return: MenuReturn | null;
    profile_ready: boolean;
    menu_guides: unknown;
    name_save_pending: boolean;
    quick_match_revision: number;
    menu_guide_save_pending: boolean;
    achievements: unknown;
    claimed_achievements?: string[];
    claimable_achievements?: string[];
    campaign: MenuCampaign;
    selected_skin: string | null;
    store_busy: boolean;
    store: MenuStore;
    native_purchase_scheme: string;
    native_restore_scheme: string;
    account_id: string | null;
    profile_stats: MenuProfileStats;
    leaders: MenuLeader[];
    map_catalog: MenuMap[];
    custom_game_config: MenuCustomGameConfig;
    game_speed_presets: MenuGameSpeedPreset[];
    bot_limits: { tribes: number; nations: number };
    custom_game_is_private: boolean;
    custom_game_is_sp: boolean;
    settings: MenuSettings;
    menu_tips_disabled?: boolean;
    missions?: MenuMission[];
    missions_progress?: Record<string, MenuMissionRecord>;
    daily_swaps_used?: number;
    weekly_swaps_used?: number;
    daily_free_swaps_left?: number;
    ad_grants_left?: number;
    daily_total_swaps_left?: number;
    weekly_free_swaps_left?: number;
    weekly_total_swaps_left?: number;
    mission_claim_result?: {
        id: number;
        mission_id: string;
        doubled_by_ad: boolean;
        success: boolean;
    } | null;
}

export interface HudAvatarIdentity {
    kind: "portrait" | "wilderness" | "fallback";
    slug?: string;
    player_id?: number;
    expression?: "happy" | "calm" | "fear" | "angry";
    transition?: HudAvatarTransition | null;
}

export interface HudAvatarTransition {
    id: number;
    from: "happy" | "calm" | "fear" | "angry";
    to: "happy" | "calm" | "fear" | "angry";
    stage: "exit" | "enter";
}

export interface HudLeaderboardPlayer {
    id: number;
    name: string;
    troops: number;
    gold?: number;
    troop_rate?: number;
    gold_rate?: number;
    max_troops: number;
    tile_count: number;
    centroid_x: number;
    centroid_y: number;
    territory_pct: number;
    is_alive: boolean;
    is_me: boolean;
    is_bot?: boolean;
    is_human?: boolean;
    /** Allies and teammates only: the server accepts resource moves with this player. */
    can_trade?: boolean;
    leader: string;
    avatar: string | null;
    /** Portrait and ability-icon key: the campaign avatar, else the hero's art slug. */
    avatar_slug?: string | null;
    avatar_expression?: "happy" | "calm" | "fear" | "angry" | null;
    avatar_transition?: HudAvatarTransition | null;
    manual_emote_active?: boolean;
    team: string | null;
    /** Team's map color as 0-255 RGB; null without a team. */
    team_rgb?: [number, number, number] | null;
    active_emote: { kind: string; pinned: boolean; scripted: boolean; message?: string } | null;
    disconnected: boolean;
    traitor: boolean;
    kills: number;
    deaths: number;
    assists: number;
    rank?: number;
    cities?: number;
    trading_posts?: number;
    ports?: number;
    towers?: number;
    military_camps?: number;
    campaign_faction_id?: string;
}

/** One window of the rankings, already sorted and filtered by the engine. */
export interface HudLeaderboard {
    rows: HudLeaderboardPlayer[];
    /** Position of `rows[0]` among the `total` matching players. */
    first: number;
    total: number;
    is_1v1: boolean;
    has_teams: boolean;
    teams: HudLeaderboardTeam[];
}

export interface HudLeaderboardTeam {
    team: string;
    /** Team's map color as 0-255 RGB. */
    team_rgb?: [number, number, number] | null;
    tile_count: number;
    territory_pct: number;
    members: number;
}

export interface HudMapMenuItem {
    action: string;
    cost: number | null;
    level: number | null;
    disabled: boolean;
    reason_key: string | null;
    reason_level: number | null;
    reason_seconds: number | null;
    reason_troops: number | null;
}

export interface HudBuildingChip {
    icon: string;
    label: string;
    gain?: string;
    stat_key?: string;
}

export interface HudBuildingHoverPreview {
    kind: string;
    current_level: number;
    level: number;
    is_upgrade: boolean;
    metrics: HudBuildingChip[];
}

export interface HudBuildingUpgradeOffer {
    next_level: number;
    cost: number;
    seconds: number;
    affordable?: boolean;
    enabled: boolean;
    max?: {
        target_level: number;
        cost: number;
        seconds: number;
        is_cap_max: boolean;
    } | null;
}

export interface HudBuildingConstruction {
    kind: string;
    active_level: number;
    target_level: number;
    remaining_seconds: number;
    progress: number;
    is_city_foundation: boolean;
}

export interface HudWarshipQueueItem {
    index: number;
    remaining_seconds: number;
    progress: number;
    paid_gold: number;
}

export interface HudBuildingProduction {
    warship?: {
        campaign_unlocked: boolean;
        capacity_ok: boolean;
        queue_len?: number;
        queue_max?: number;
        queue_full?: boolean;
        queue?: HudWarshipQueueItem[];
        max_count?: number;
        max_cost?: number;
        cost: number;
        seconds: number;
        affordable: boolean;
        enabled: boolean;
    };
    nuke?: {
        campaign_unlocked: boolean;
        ready: boolean;
        selected: boolean;
        cost: number;
        seconds: number;
        affordable: boolean;
        can_build: boolean;
        can_launch: boolean;
    };
}

export interface HudCityDistrictOption {
    kind: string;
    cost: number;
    foundation_level?: number;
    count?: number;
    limit?: number;
    at_limit?: boolean;
    pending?: boolean;
    unlocked: boolean;
    coast_required: boolean;
    affordable?: boolean;
    enabled: boolean;
}

export interface HudCityDistrictItem {
    building_id: number;
    tile_idx: number;
    kind: string;
    level: number;
    target_level?: number;
    max_level: number;
    city_capped?: boolean;
    under_construction: boolean;
    remaining_seconds?: number | null;
    progress?: number | null;
    upgrade?: {
        next_level: number;
        cost: number;
        seconds: number;
        affordable?: boolean;
        enabled: boolean;
        max?: {
            target_level: number;
            cost: number;
            seconds: number;
            is_cap_max: boolean;
        } | null;
    } | null;
}

/** An "Upgrade all" button: buildings raised now and their price, and the price of taking
 * everything in scope to its maximum. */
export interface HudUpgradeAll {
    count: number;
    upgradable_count: number;
    cost: number;
    next_cost?: number;
    full_cost: number;
    enabled: boolean;
}

export interface HudMapMenuBuilding {
    building_id?: number;
    tile_idx?: number;
    kind: string;
    level: number;
    visual_level?: number;
    max_level?: number;
    under_construction?: boolean;
    city_foundation?: boolean;
    coastal?: boolean;
    railway_connected?: boolean;
    sam_active?: boolean;
    nuclear_tier?: "atom" | "hydrogen" | "mirv" | null;
    city_radius?: number | null;
    district_options?: HudCityDistrictOption[];
    districts?: HudCityDistrictItem[];
    /** "Upgrade all in range" for this City. */
    upgrade_all_max?: HudUpgradeAll | null;
    /** MAX ALL: every City and building the player owns. */
    upgrade_all_global?: HudUpgradeAll | null;
    anchor_x?: number;
    anchor_y?: number;
    anchor_radius?: number;
    remaining_seconds?: number | null;
    progress?: number | null;
    construction?: HudBuildingConstruction | null;
    chips?: HudBuildingChip[];
    upgrade?: HudBuildingUpgradeOffer | null;
    production?: HudBuildingProduction | null;
}

export interface HudCitySiteTraits {
    coastal: boolean;
    mountain_bonus: boolean;
    forest_bonus: boolean;
    too_close_to_city: boolean;
    initial_radius: number;
}

export interface HudBuildingPlacement {
    pending: boolean;
    can_confirm: boolean;
    kind?: string;
    city_id?: number | null;
    site_traits?: HudCitySiteTraits | null;
    level?: number;
    tile_idx?: number;
    anchor_x?: number;
    anchor_y?: number;
    arrows?: {
        up: [number, number];
        right: [number, number];
        down: [number, number];
        left: [number, number];
    };
    cost?: number;
    reason?: string | null;
}

export interface HudBuildingCelebrationItem {
    tile_idx: number;
    kind: string;
    level: number;
    screen_x: number;
    screen_y: number;
    age_ms: number;
    visible?: boolean;
}

export interface HudMapMenu {
    open?: boolean;
    view?: "building_details" | "radial";
    x?: number;
    y?: number;
    tile_idx?: number;
    target_player_id?: number;
    session?: number;
    actions?: string[];
    items?: HudMapMenuItem[];
    alliance_state?: string | null;
    alliance_remaining_seconds?: number | null;
    relation?: string | null;
    target_name?: string | null;
    target_avatar?: HudAvatarIdentity | null;
    target_info?: {
        territory_pct: number;
        troops: number;
        gold: number;
        era_index?: number | null;
        era_key?: string | null;
    } | null;
    building?: HudMapMenuBuilding | null;
}

export interface HudNotification {
    id: number;
    key: string | null;
    values: Record<string, string> | null;
    avatars: (HudAvatarIdentity | null)[];
    priority: number;
    group: string | null;
    sum_values: boolean;
    fleet_id?: number | null;
    fleet_available?: boolean;
    age_ms: number;
}

export interface HudMapFeedback {
    id: number;
    key: string | null;
    values: Record<string, string> | null;
    x: number;
    y: number;
    age_ms: number;
    avatars?: never;
}

export interface HudInboxRequest {
    kind: "alliance" | "resources" | "help";
    call_id?: number;
    requester_id: number;
    name: string;
    avatar: HudAvatarIdentity;
    active: boolean;
    is_renewal?: boolean;
    remaining_seconds?: number;
    ttl_seconds?: number;
    gold?: number;
    troops?: number;
    /** A trade's price: what the requester gives in return. */
    pay_gold?: number;
    pay_troops?: number;
}

export interface HudEraOffer {
  id: number;
  era: string;
  index: number;
  /** Level the player's best City reached, which opened this era. */
  level: number;
  cards: string[];
  /** Whether each offered card pays once instead of a permanent bonus. */
  once: boolean[];
  /** Whether each offered card's one-time payout was already collected this match. */
  claimed?: boolean[];
  /** Exact gold each offered card will advance at the current income rate. */
  gold_amounts?: Array<number | null>;
  safe_slot: number;
  remaining_ms: number;
  total_ms: number;
}

export interface HudEra {
  era: string;
  index: number;
  cards: { era: string; card: string }[];
  has_automation: boolean;
  /** Council settings byte: economy bits 0–1, attack bits 2–3, gold rhythm bits 4–5. */
  council_mask: number;
  /** Era index each economy and attack level unlocks at, by level (0 = Off). */
  council_unlock_eras?: { economy: number[]; attack: number[] } | null;
  /** Eras entered. */
  points: number;
  offer: HudEraOffer | null;
}

export interface HudCombatOperation {
    kind: "attack" | "fleet";
    id: number;
    direction: "incoming" | "outgoing";
    player_id: number;
    name: string | null;
    avatar: HudAvatarIdentity;
    neutral: boolean;
    troops: number;
    eta_seconds: number | null;
    retreating: boolean;
    focus_x: number | null;
    focus_y: number | null;
    focus_fleet_id?: number | null;
    incoming_troops?: number;
}

export interface HudDevParameter {
    id: string;
    label: string;
    section: string;
    kind: "number" | "bool" | "color" | "vector" | "select";
    unit: string;
    alpha: boolean;
    min: number;
    max: number;
    step: number;
    default: boolean | number | number[];
    options: { label: string; value: number }[];
}

export interface HudDevTools {
    open: boolean;
    config?: Record<string, boolean | number | number[]>;
    schema?: HudDevParameter[];
    groups?: { name: string; sections: { name: string; preview: number | null }[] }[];
    perf?: { name: string; state: "on" | "off" | "mixed" }[];
    preview?: {
        target: number | null;
        phase: number;
        paused: boolean;
        repeat: boolean;
        active: boolean;
        playing: boolean;
    };
}

export interface HudTutorial {
    active: boolean;
    episode_id?: string;
    campaign_session_id?: number;
    effective_unlocks?: { buildings: Record<string, number>; actions: string[] };
    tick?: number;
    pointer?: { x: number; y: number; [key: string]: number | boolean | undefined } | null;
}

export type HudBuildingLodKey =
  | "city"
  | "farm"
  | "factory"
  | "trading_post"
  | "port"
  | "tower"
  | "sam"
  | "military_camp"
  | "missile_silo";

export interface MenuHudPayload {
  match_id?: string | null;
  match_analytics?: unknown;
  nuclear_unlocked?: boolean[];
  nuclear_prices?: number[];
    camera_zoom_state: { current: number; floor: number; ceiling: number };
    gold: number;
    troops: number;
    max_troops: number;
    troop_rate: number;
    gold_rate: number;
    hero_income_rate?: number;
    attack_ratio: number;
    operations: HudCombatOperation[];
    spawn_timer_secs: number | null;
    spawn_duration_secs?: number;
    has_spawned?: boolean;
    selected_building: string | null;
    building_placement: HudBuildingPlacement | null;
    building_celebrations?: HudBuildingCelebrationItem[];
    selected_nuke: string | null;
    fleet_control?: {
        selected_count: number;
        mode: "patrolling" | "holding" | "retreating" | "docked" | "mixed";
        move_targeting: boolean;
    } | null;
    fleet_panel: {
        trade_ships: number;
        transport_ships: number;
        warships: number;
        trade_capacity: number;
        port_levels: number;
        city_level: number;
        trade_required_port_level: number;
        warship_required_port_level: number;
        warship_cost: number;
        nuke_cost: number;
        nuke_available: boolean;
        nuke_city_ready: boolean;
        nuke_cooldown_ticks: number;
        military_used: number;
        military_capacity: number;
    };
    building_costs: Record<string, number>;
    building_levels?: number[];
    deploy_locate?: { team?: string; player_id?: number; enabled: boolean } | null;
    help_cooldown_seconds?: number;
    emote_cooldown_seconds?: number;
    emote_locked?: boolean;
    era?: HudEra | null;
    fps: number | null;
    ping: number | null;
    inbox_count: number;
    alliance_inbox_count?: number;
    leaderboard_open?: boolean;
    match_over: boolean;
    is_spectating: boolean;
    can_continue_observing?: boolean;
    tutorial: HudTutorial;
    notifications: HudNotification[];
    map_feedback: HudMapFeedback | null;
    map_menu: HudMapMenu | null;
    dev_tools: HudDevTools;
    is_winner: boolean;
    winner_name: string;
    winning_team?: string | null;
    ffa_placement_mode?: boolean;
    ranked_ffa?: boolean;
    player_placement?: number;
    exit_placement?: number;
    total_contenders?: number;
    player_alive?: boolean;
    featured_skin: { id: string; name: string; asset_path: string; cost_gems: number } | null;
    player_leader: string | null;
    /** The local hero's art slug (portrait and ability icon files are named by it, not by the hero id). */
    player_art_slug?: string | null;
    player_avatar_expression?: HudAvatarIdentity["expression"] | null;
    player_avatar_transition?: HudAvatarTransition | null;
    player_name: string;
    player_endgame_stats?: {
        kills?: number;
        assists?: number;
        max_territory?: number;
        gold_received?: number;
        troops_received?: number;
    };
    players?: HudLeaderboardPlayer[];
    territory_goal?: number;
    local_team?: string | null;
    match_clock_seconds?: number;
    endgame_reason?: string;
    inbox?: HudInboxRequest[];
    transfer?: {
        target_id: number;
        target_name: string;
        target_avatar: HudAvatarIdentity;
        target_alive: boolean;
        can_move_resources?: boolean;
        target_gold: number;
        target_troops: number;
        target_max_troops: number;
        confirm_pending: boolean;
        /** The radial's pick; null when the panel was opened from the leaderboard. */
        mode: "send" | "request" | null;
        /** Set when the panel addresses every ally at once (the self-click); the ally count. */
        all_allies?: number;
    } | null;
    betrayal?: {
        ally_id: number;
        ally_name: string;
        ally_avatar: HudAvatarIdentity;
        is_teammate?: boolean;
        is_fleet?: boolean;
    } | null;
    sync?: { [key: string]: string | number | boolean | null } | null;
    hovered?:
        | (HudLeaderboardPlayer & {
              gold?: number;
              color?: string;
              is_allied?: boolean;
              era_index?: number | null;
              era_key?: string | null;
              troops_per_second?: number;
              gold_per_second?: number;
              attack_multiplier?: number;
              defense_multiplier?: number;
              city_levels?: number;
              farm_levels?: number;
              factory_levels?: number;
              trading_post_levels?: number;
              port_levels?: number;
              tower_levels?: number;
              sam_levels?: number;
              military_camp_levels?: number;
              missile_silo_levels?: number;
              building_art_levels?: Partial<Record<HudBuildingLodKey, number>>;
              building_preview?: HudBuildingHoverPreview;
              cities?: number;
              farms?: number;
              factories?: number;
              trading_posts?: number;
              ports?: number;
              towers?: number;
              sams?: number;
              military_camps?: number;
              missile_silos?: number;
          })
        | null;
}

export type HudStatePayload = MenuHudPayload;

export interface HudStateEnvelope {
    phase: string;
    hud?: MenuHudPayload | null;
    settings?: MenuSettings;
    selected_leader?: string;
    selected_skin?: string | null;
    leaders?: MenuLeader[];
}
