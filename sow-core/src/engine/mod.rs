use crate::building::{
    Building, BuildingAggregate, BuildingGrid, DefenseGrid, aggregate_buildings_per_player,
};
use crate::diplomacy::{
    ALLIANCE_REQUEST_COOLDOWN_TICKS, ALLIANCE_REQUEST_TTL_TICKS, AllianceProposal,
    BETRAYAL_COOLDOWN_TICKS, RESOURCE_REQUEST_COOLDOWN_TICKS,
};
use crate::execution::AttackExecution;
use crate::game::GameState;
use crate::pathfinding::WaterPathfinderScratch;
use crate::player::PlayerId;
use crate::warp_fleet::WarpFleet;
use crate::water_components::WaterComponents;
use serde::{Deserialize, Serialize};

const CAMPAIGN_ASSAULT_PHASES: u8 = 4;

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, Default)]
pub struct CombatAnalyticsAccumulator {
    pub attack_multiplier_total: f64,
    pub defense_multiplier_total: f64,
    pub troops_committed_total: f64,
    pub attacker_troops_lost: f64,
    pub defender_troops_lost: f64,
    pub tiles_captured: u32,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CampaignAssaultState {
    pub root_target: PlayerId,
    pub team: crate::protocol::Team,
    pub include_allies: bool,
    pub preserve_relation: bool,
    pub hold_last_tile: bool,
    pub capacity_ratio: f64,
    pub interval_ticks: u64,
    pub next_tick: u64,
    /// Current phase in the four-phase troop release window (0 before first launch).
    pub phase_index: u8,
    pub attacker_ids: Vec<PlayerId>,
    pub target_ids: Vec<PlayerId>,
    /// Scheduled wave number used to rotate equal-pressure targets deterministically.
    pub wave_index: u64,
    /// Troops already launched by each force during the current 12-second window.
    pub cycle_released_troops: std::collections::HashMap<PlayerId, f64>,
    /// Last wave that successfully dispatched troops to each live target.
    pub target_last_dispatched_wave: std::collections::HashMap<PlayerId, u64>,
    /// Primary target selected by the latest coordinated wave for each Roman force.
    pub focus_targets: std::collections::HashMap<PlayerId, PlayerId>,
    pub reserve_spawned: bool,
}

struct CampaignAssaultRouteCandidate {
    target_id: PlayerId,
    target_tile: u32,
    route: Option<crate::warp_fleet::FleetRoute>,
    committed_troops: f64,
    defense_capacity: f64,
    tie_rank: usize,
}

fn allocate_campaign_assault_shares(
    available: f64,
    min_attack: f64,
    targets: &[(f64, f64)],
) -> Vec<f64> {
    let count = targets.len();
    if count == 0 || !available.is_finite() || !min_attack.is_finite() || min_attack <= 0.0 {
        return Vec::new();
    }
    let minimum_total = min_attack * count as f64;
    if available < minimum_total {
        return Vec::new();
    }

    // Water-fill each legal minimum attack until projected pressure is balanced.
    let mut breakpoints: Vec<(f64, usize)> = targets
        .iter()
        .enumerate()
        .map(|(index, (committed, capacity))| {
            let committed = if committed.is_nan() {
                0.0
            } else {
                committed.max(0.0).min(f64::MAX / 4.0)
            };
            let capacity = if capacity.is_finite() {
                capacity.max(min_attack)
            } else {
                min_attack
            };
            ((committed + min_attack) / capacity, index)
        })
        .collect();
    breakpoints.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    let mut active_capacity = 0.0;
    let mut next = 0;
    let mut level = breakpoints[0].0;
    while next < count && breakpoints[next].0 == level {
        let index = breakpoints[next].1;
        active_capacity += targets[index].1.max(min_attack);
        next += 1;
    }

    let mut remaining = (available - minimum_total).max(0.0);
    while remaining > 0.0 && next < count {
        let next_level = breakpoints[next].0;
        let cost = (next_level - level).max(0.0) * active_capacity;
        if remaining <= cost {
            level += remaining / active_capacity;
            remaining = 0.0;
            break;
        }
        remaining -= cost;
        level = next_level;
        while next < count && breakpoints[next].0 == level {
            let index = breakpoints[next].1;
            active_capacity += targets[index].1.max(min_attack);
            next += 1;
        }
    }
    if remaining > 0.0 {
        level += remaining / active_capacity;
    }

    targets
        .iter()
        .map(|(committed, capacity)| {
            let committed = if committed.is_nan() {
                0.0
            } else {
                committed.max(0.0).min(f64::MAX / 4.0)
            };
            let capacity = if capacity.is_finite() {
                capacity.max(min_attack)
            } else {
                min_attack
            };
            (level * capacity - committed).max(min_attack)
        })
        .collect()
}

fn prioritize_campaign_assault_targets(
    mut reachable: Vec<CampaignAssaultRouteCandidate>,
    limit: usize,
    wave_index: u64,
    last_dispatched_wave: &std::collections::HashMap<PlayerId, u64>,
) -> Vec<CampaignAssaultRouteCandidate> {
    if reachable.is_empty() || limit == 0 {
        return Vec::new();
    }
    let count = reachable.len();
    let tie_start = (wave_index % count as u64) as usize;
    for (index, candidate) in reachable.iter_mut().enumerate() {
        candidate.tie_rank = (index + count - tie_start) % count;
    }
    reachable.sort_by(|a, b| {
        match (
            last_dispatched_wave.get(&a.target_id),
            last_dispatched_wave.get(&b.target_id),
        ) {
            (None, Some(_)) => std::cmp::Ordering::Less,
            (Some(_), None) => std::cmp::Ordering::Greater,
            (Some(a), Some(b)) => a.cmp(b),
            (None, None) => std::cmp::Ordering::Equal,
        }
        .then_with(|| {
            (a.committed_troops / a.defense_capacity)
                .total_cmp(&(b.committed_troops / b.defense_capacity))
        })
        .then_with(|| a.tie_rank.cmp(&b.tie_rank))
        .then_with(|| a.target_id.cmp(&b.target_id))
    });
    reachable.truncate(limit.min(count));
    reachable
}

fn aggregate_campaign_assault_incoming(
    attacker_ids: &std::collections::HashSet<PlayerId>,
    target_ids: &std::collections::HashSet<PlayerId>,
    commitments: impl IntoIterator<Item = (PlayerId, PlayerId, f64, bool)>,
) -> std::collections::HashMap<PlayerId, f64> {
    let mut incoming: std::collections::HashMap<PlayerId, f64> = target_ids
        .iter()
        .copied()
        .map(|target_id| (target_id, 0.0))
        .collect();
    for (attacker_id, target_id, troops, retreating) in commitments {
        if !retreating
            && attacker_ids.contains(&attacker_id)
            && troops.is_finite()
            && let Some(projected) = incoming.get_mut(&target_id)
        {
            let total = *projected + troops.max(0.0);
            *projected = if total.is_finite() {
                total
            } else {
                f64::MAX / 4.0
            };
        }
    }
    incoming
}

/// Build the deterministic match state used by lockstep clients and replay verification.
pub fn initialize_match_engine(
    config: crate::game_config::GameConfig,
    seed: u64,
    map_bytes: &[u8],
    players: Vec<crate::protocol::PlayerInfo>,
    fallback_spawns: Vec<crate::map_file::MapSpawn>,
    fallback_geo_bounds: Option<crate::map_file::GeoBounds>,
    fallback_rosters: Vec<crate::map_file::MapRosterPreset>,
    fallback_land_tiles: u32,
) -> SowEngine {
    initialize_match_engine_with_water(
        config,
        seed,
        map_bytes,
        players,
        fallback_spawns,
        fallback_geo_bounds,
        fallback_rosters,
        fallback_land_tiles,
        None,
    )
}

/// Same as [`initialize_match_engine`], reusing precomputed water components when provided.
pub fn initialize_match_engine_with_water(
    config: crate::game_config::GameConfig,
    seed: u64,
    map_bytes: &[u8],
    players: Vec<crate::protocol::PlayerInfo>,
    fallback_spawns: Vec<crate::map_file::MapSpawn>,
    fallback_geo_bounds: Option<crate::map_file::GeoBounds>,
    fallback_rosters: Vec<crate::map_file::MapRosterPreset>,
    fallback_land_tiles: u32,
    precomputed_water: Option<WaterComponents>,
) -> SowEngine {
    let mut state = GameState::new(seed, config.map_width, config.map_height, config);
    state.map_spawns = fallback_spawns;
    state.geo_bounds = fallback_geo_bounds;
    let selected_roster = state.config.map_roster_preset.clone();
    state.map_rosters = fallback_rosters
        .into_iter()
        .filter(|preset| selected_roster.as_deref() == Some(preset.id.as_str()))
        .collect();
    state.total_land_tiles = fallback_land_tiles;
    let mut precomputed_water = precomputed_water;

    if let Ok(map_file) = crate::maps::load_map_from_payload(map_bytes) {
        state.total_land_tiles = map_file.num_land_tiles;
        state.map_spawns = map_file.spawns;
        state.geo_bounds = map_file.geo_bounds;
        state.map_rosters = map_file
            .rosters
            .into_iter()
            .filter(|preset| selected_roster.as_deref() == Some(preset.id.as_str()))
            .collect();
        if map_file.terrain.len() == state.map.terrain.len() {
            for (tile, byte) in state
                .map
                .terrain
                .iter_mut()
                .zip(map_file.terrain.iter().copied())
            {
                *tile = crate::map::MapTile::from_byte(byte);
            }
        }
        if precomputed_water.is_none() {
            precomputed_water = map_file.bake.map(|bake| bake.water);
        }
    } else if map_bytes.len() == state.map.terrain.len() {
        for (tile, byte) in state.map.terrain.iter_mut().zip(map_bytes.iter().copied()) {
            *tile = crate::map::MapTile::from_byte(byte);
        }
    }

    let water = precomputed_water.unwrap_or_else(|| WaterComponents::compute(&state.map, |_| {}));
    let mut engine = SowEngine::new(state, water);
    for player in players {
        if player.player_type == crate::player::PlayerType::Human {
            engine.spawn_human(crate::engine::HumanSpawn {
                player_id: player.id,
                name: player.name,
                color: player.color,
                team: player.team,
                leader: player.leader,
                skin_style: player.skin_style,
                is_ai_controlled: player.is_ai_controlled,
            });
        }
    }
    engine.spawn_scripted();
    engine.spawn_ai(
        engine.state.config.nation_count,
        engine.state.config.bot_count,
    );
    engine.campaign_starting_tile_counts = engine
        .campaign_faction_ids
        .keys()
        .filter_map(|&player_id| {
            engine
                .state
                .player(player_id)
                .map(|player| (player_id, player.tile_count))
        })
        .collect();
    engine.campaign_starting_troops = engine
        .campaign_faction_ids
        .keys()
        .filter_map(|&player_id| {
            engine
                .state
                .player(player_id)
                .map(|player| (player_id, player.troops))
        })
        .collect();
    engine
}

#[derive(Clone)]
pub struct PlacementScratch {
    pub visited_stamp: [u32; 1024],
    pub stamp: u32,
    pub queue: Vec<u32>,
    pub border_scratch: Vec<u32>,
    pub interior_scratch: Vec<(i32, i32)>,
    pub neighbor_scratch: Vec<u16>,
}

impl Default for PlacementScratch {
    fn default() -> Self {
        Self {
            visited_stamp: [0; 1024],
            stamp: 0,
            queue: Vec::new(),
            border_scratch: Vec::new(),
            interior_scratch: Vec::new(),
            neighbor_scratch: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ResourceRequestProposed {
    pub proposer: crate::player::PlayerId,
    pub target: crate::player::PlayerId,
    pub gold: f64,
    pub troops: f64,
    /// The price the proposer pays on accept; zero for a plain request.
    #[serde(default)]
    pub pay_gold: f64,
    #[serde(default)]
    pub pay_troops: f64,
    /// When it was made; it lapses `RESOURCE_REQUEST_TTL_TICKS` later.
    #[serde(default)]
    pub created_tick: u32,
}

impl ResourceRequestProposed {
    pub fn is_trade(&self) -> bool {
        self.pay_gold > 0.0 || self.pay_troops > 0.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HelpCallProposed {
    pub caller: PlayerId,
    pub target: PlayerId,
    #[serde(default)]
    pub created_tick: u32,
    #[serde(default)]
    pub call_id: u64,
    #[serde(default)]
    pub ghost_decided: bool,
}

pub(crate) fn players_can_move_resources(
    state: &GameState,
    payer: PlayerId,
    receiver: PlayerId,
) -> bool {
    let (Some(payer_player), Some(receiver_player)) = (state.player(payer), state.player(receiver))
    else {
        return false;
    };
    payer != receiver
        && payer_player.alive
        && receiver_player.alive
        && (payer_player.alliances.contains(&receiver)
            || (payer_player.team.is_some() && payer_player.team == receiver_player.team))
}

pub type SeaLaneCalcState = (usize, Vec<crate::sea_lane::SeaLane>, Vec<(u64, u32, u32)>);

#[derive(Clone, Copy, Debug)]
pub(crate) struct IndexedTradePort {
    pub id: u64,
    pub owner_id: u16,
    pub tile_idx: u32,
    pub active_level: u8,
    pub water_tile: u32,
    pub water_component: u32,
    pub x: u32,
    pub y: u32,
}

/// Merchant sea routes between port pairs. A route is a pure function of `state.sea_lanes`
/// and the two port ids, so it is kept across ticks and dropped only when that Arc is replaced.
/// ponytail: every owned-port × rival-port pair is memoized (P² paths). Fine at ~100 ports;
/// add an LRU if memory shows up in a WASM heap profile.
#[derive(Clone, Debug, Default)]
pub(crate) struct LaneRouteMemo {
    pub(crate) lanes: Option<std::sync::Arc<Vec<crate::sea_lane::SeaLane>>>,
    pub(crate) adjacency: crate::sea_lane::SeaLaneAdjacency,
    pub(crate) routes: crate::fast_hash::FxHashMap<(u64, u64), Option<std::sync::Arc<Vec<u32>>>>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PortTopologyCache {
    pub valid: bool,
    pub fingerprint: u64,
    pub ready_ports: Vec<IndexedTradePort>,
    pub by_tile: crate::fast_hash::FxHashMap<u32, usize>,
    pub by_component: crate::fast_hash::FxHashMap<u32, Vec<usize>>,
    /// Per water component: `0` when 2+ distinct owners have ready ports; `owner_id` when only one owner does.
    pub component_unique_owner: crate::fast_hash::FxHashMap<u32, u16>,
    /// Exact active port levels per player (matches `player_port_levels`, including upgrading ports).
    pub port_levels_by_owner: crate::fast_hash::FxHashMap<u16, u32>,
}

#[derive(Clone, Debug)]
pub(crate) struct CachedNavalPort {
    pub id: u64,
    pub owner_id: u16,
    pub tile_idx: u32,
    pub active_level: u8,
    pub water_tiles: Vec<u32>,
    pub water_components: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ActiveNavalPortsCache {
    pub valid: bool,
    pub fingerprint: u64,
    pub ports: std::sync::Arc<Vec<CachedNavalPort>>,
    pub ports_by_owner: std::sync::Arc<crate::fast_hash::FxHashMap<u16, Vec<usize>>>,
}

/// Reusable generation-stamped scratch buffers for territory enclosure checks (replaces per-tick HashSets).
#[derive(Clone, Debug, Default)]
pub(crate) struct EnclosureScratch {
    pub tile_stamp: Vec<u32>,
    pub current_tile_stamp: u32,
    pub comp_stamp: Vec<u32>,
    pub comp_id: Vec<u32>,
    pub current_comp_stamp: u32,
    pub queue: Vec<u32>,
    pub capture_boundary: Vec<u32>,
}

impl EnclosureScratch {
    pub(crate) fn ensure_len(&mut self, len: usize) {
        if self.tile_stamp.len() != len {
            self.tile_stamp.resize(len, 0);
            self.tile_stamp.fill(0);
            self.current_tile_stamp = 0;
        }
        if self.comp_stamp.len() != len {
            self.comp_stamp.resize(len, 0);
            self.comp_stamp.fill(0);
            self.comp_id.resize(len, 0);
            self.current_comp_stamp = 0;
        }
    }

    pub(crate) fn next_tile_stamp(&mut self) -> u32 {
        self.current_tile_stamp = self.current_tile_stamp.wrapping_add(1);
        if self.current_tile_stamp == 0 {
            self.tile_stamp.fill(0);
            self.current_tile_stamp = 1;
        }
        self.current_tile_stamp
    }

    pub(crate) fn next_comp_stamp(&mut self) -> u32 {
        self.current_comp_stamp = self.current_comp_stamp.wrapping_add(1);
        if self.current_comp_stamp == 0 {
            self.comp_stamp.fill(0);
            self.current_comp_stamp = 1;
        }
        self.current_comp_stamp
    }
}

/// Cheap deterministic fingerprint over all Port buildings (O(buildings), ~1µs) so port caches
/// stay valid even after direct test mutations or checkpoint restores without false invalidations
/// from City/MilitaryCamp/TradingPost/Tower/SAM upgrades.
pub(crate) fn compute_port_fingerprint(
    buildings: &[Building],
    map_width: u32,
    water_tile_count: usize,
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325
        ^ u64::from(map_width).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (water_tile_count as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    for b in buildings {
        if b.kind != crate::game::BuildingKind::Port {
            continue;
        }
        let packed = (u64::from(b.owner_id) << 48)
            | (u64::from(b.level) << 40)
            | (u64::from(b.under_construction) << 39)
            | u64::from(b.tile_idx);
        h = (h ^ b.id).wrapping_mul(0x1000_0000_01b3);
        h = (h ^ packed).wrapping_mul(0x1000_0000_01b3);
    }
    h
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BotWorkCounters {
    #[cfg(test)]
    pub naval_routes_calculated: u64,
    #[cfg(test)]
    pub shoreline_candidates_examined: u64,
    #[cfg(test)]
    pub naval_border_candidates_examined: u64,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct BotNavalCursor {
    pub source_cursor: u32,
    pub next_component: usize,
    pub components: Vec<BotNavalComponentCursor>,
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct BotNavalComponentCursor {
    pub water_component: u32,
    pub source_tile: u32,
    pub shoreline_cursor: usize,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct SowEngine {
    #[serde(with = "checkpoint::state")]
    pub state: GameState,
    /// Browser-client match analytics; excluded from simulation checkpoints and server builds.
    #[cfg(target_arch = "wasm32")]
    #[serde(skip)]
    pub match_analytics_enabled: bool,
    #[cfg(target_arch = "wasm32")]
    #[serde(skip)]
    pub match_combat_by_pair: std::collections::BTreeMap<(u16, u16), CombatAnalyticsAccumulator>,
    pub attacks: Vec<AttackExecution>,
    pub fleets: Vec<WarpFleet>,
    pub buildings: Vec<Building>,
    pub water: WaterComponents,
    #[serde(skip)]
    pub path_scratch: WaterPathfinderScratch,
    pub flow_field_cache: crate::pathfinding::FlowFieldCache,
    #[serde(skip)]
    pub placement_scratch: PlacementScratch,
    pub defense_grid: DefenseGrid,
    pub defense_grid_dirty: bool,
    pub render_defense_dirty: bool,
    pub building_grid: BuildingGrid,
    /// Enabled only by the trusted reader of pre-v3 recordings.
    pub legacy_building_rules: bool,
    pub building_aggregates: Vec<BuildingAggregate>,
    pub building_aggregates_dirty: bool,
    #[serde(default)]
    pub railway_links: std::sync::Arc<Vec<crate::building::RailwayLink>>,
    #[serde(default)]
    pub railway_tracks: std::sync::Arc<Vec<crate::building::RailwayTrack>>,
    #[serde(default)]
    pub(crate) trade_route_progress: Vec<crate::building::TradeRouteProgress>,
    #[serde(default)]
    pub(crate) trade_route_pending: Vec<crate::building::PendingTradeRoute>,
    #[serde(default)]
    railway_network_initialized: bool,
    #[serde(default)]
    pub(crate) railway_routes_dirty: bool,
    #[serde(skip)]
    pub(crate) railway_sync_dirty: bool,
    #[serde(skip)]
    pub(crate) nuked_interrupted_posts: Vec<u64>,
    /// Trading Posts whose best route may change after track damage; replanned on the next sync.
    #[serde(default)]
    pub(crate) railway_dirty_posts: Vec<u64>,
    #[serde(skip)]
    pub(crate) railway_cache: crate::building::RailwayRuntimeCache,
    #[serde(default)]
    pub(crate) trade_stations: Vec<Building>,
    #[serde(default)]
    pub(crate) trade_delivery_queue: std::collections::BinaryHeap<std::cmp::Reverse<(u64, usize)>>,
    /// Claims survive checkpoints; a recaptured city cannot mint another reward.
    #[serde(default)]
    pub(crate) hero_claims: std::collections::BTreeSet<(PlayerId, u64, u8)>,
    /// Continuous economy cues fire on entry, rather than every income tick.
    #[serde(default)]
    pub(crate) hero_income_active: std::collections::BTreeSet<PlayerId>,
    pub sea_lanes_dirty: bool,
    pub sea_lane_calc: Option<SeaLaneCalcState>,

    pub alliances_proposed: Vec<AllianceProposal>,
    /// `(proposer, target)` → tick when another outgoing request is allowed.
    pub alliance_request_cooldown_until: std::collections::HashMap<(PlayerId, PlayerId), u32>,
    /// Bot id → tick when another betrayal is allowed.
    pub alliance_betray_cooldown_until: std::collections::HashMap<PlayerId, u32>,
    pub resource_requests_proposed: Vec<ResourceRequestProposed>,
    /// `(proposer, target)` → tick when another resource request is allowed.
    pub resource_request_cooldown_until: std::collections::HashMap<(PlayerId, PlayerId), u32>,
    /// Emote-triggered Help Calls routed to eligible allies/teammates (expire after `HELP_CALL_TTL_TICKS`).
    #[serde(default)]
    pub help_calls_proposed: Vec<HelpCallProposed>,
    /// Caller id → tick when another Help Call may be emitted via `EmoteKind::Help`.
    #[serde(default)]
    pub help_call_cooldown_until: std::collections::HashMap<PlayerId, u32>,
    /// AI id → tick when another Help Call or proactive Resource Request is allowed (~30s).
    #[serde(default)]
    pub ai_help_ask_cooldown_until: std::collections::HashMap<PlayerId, u32>,
    /// Live human id → tick when another AI-originated Help Call or plain Resource Request may arrive.
    #[serde(default)]
    pub ai_recipient_ask_cooldown_until: std::collections::HashMap<PlayerId, u32>,
    /// Live human id → tick when another AI-originated alliance proposal may arrive.
    #[serde(default)]
    pub ai_human_alliance_cooldown_until: std::collections::HashMap<PlayerId, u32>,
    /// Proposer id → max tick until its outgoing resource request cooldown expires (O(1) `can_ai_ask_for_help`).
    #[serde(default)]
    ai_resource_ask_cooldown_until: std::collections::HashMap<PlayerId, u32>,
    /// AI id → tick when another spontaneous/action personality emote is allowed (~30s soft).
    #[serde(default)]
    pub(crate) ai_emote_cooldown_until: std::collections::HashMap<PlayerId, u32>,
    /// AI id → tick when the hard one-emote-per-window limit (~5s) lifts.
    #[serde(default)]
    pub(crate) ai_emote_window_until: std::collections::HashMap<PlayerId, u32>,
    #[serde(default)]
    pub next_help_call_id: u64,
    /// `(proposer, target, created_tick)` resource requests silently ignored by a Ghost.
    #[serde(default)]
    pub ghost_resource_request_ignored: std::collections::BTreeSet<(PlayerId, PlayerId, u32)>,
    /// Campaign progression is episode-local and absent from every other match.
    pub campaign_unlocks: Option<crate::campaign::CampaignUnlocks>,
    pub campaign_unlock_revision: u64,
    /// Scripted roster portrait slugs, kept out of Player so ordinary matches stay unchanged.
    pub campaign_avatars: std::collections::HashMap<PlayerId, String>,
    /// Scripted campaign membership, kept out of Player and ordinary matches.
    pub campaign_support_intervals: std::collections::HashMap<PlayerId, u32>,
    /// Optional fixed bonus loot per scripted campaign faction.
    pub campaign_gold_loot_bonus: std::collections::HashMap<PlayerId, u32>,
    /// Optional fixed final bounty per scripted campaign faction.
    pub campaign_gold_loot_override: std::collections::HashMap<PlayerId, u32>,
    pub campaign_alliance_groups: std::collections::HashMap<PlayerId, String>,
    pub campaign_relations: std::collections::HashMap<PlayerId, crate::protocol::CampaignRelation>,
    /// Explicit per-faction override for autonomous attacks against the human.
    pub campaign_can_attack_player: std::collections::HashMap<PlayerId, bool>,
    pub campaign_faction_ids: std::collections::HashMap<PlayerId, String>,
    /// Starting territory per scripted campaign faction, retained across checkpoints.
    #[serde(default)]
    pub campaign_starting_tile_counts: std::collections::HashMap<PlayerId, u32>,
    /// Starting troops per scripted campaign faction, used for near-miss calibration.
    #[serde(default)]
    pub campaign_starting_troops: std::collections::HashMap<PlayerId, f64>,
    /// Optional troop bounty injected when a scripted campaign faction is defeated.
    #[serde(default)]
    pub campaign_troop_loot_bonus: std::collections::HashMap<PlayerId, u32>,
    /// Single-player Blitz cascade chain counter and tick anchor.
    #[serde(default)]
    pub blitz_cascade_count: u8,
    #[serde(default)]
    pub blitz_last_cascade_tick: u64,
    #[serde(default)]
    pub campaign_near_miss_applied: bool,
    /// Scripted campaign attackers and the live factions they are ordered to pursue.
    pub campaign_assault_targets: std::collections::HashMap<PlayerId, Vec<PlayerId>>,
    /// Factions marked as eligible for a configured campaign assault in their roster.
    pub campaign_assault_force_ids: std::collections::HashSet<PlayerId>,
    /// Final-assault standing-army caps, excluding troops already deployed in combat.
    pub campaign_assault_troop_caps: std::collections::HashMap<PlayerId, f64>,
    pub campaign_assault: Option<CampaignAssaultState>,
    pub campaign_can_request_alliance: std::collections::HashMap<PlayerId, bool>,
    pub campaign_contact_resolved: std::collections::HashSet<PlayerId>,
    /// Campaign factions that build nothing until their contact response is decided.
    pub campaign_structure_hold_ids: std::collections::HashSet<PlayerId>,
    /// Campaign factions that accept every alliance request from the human (scripted, no AI thresholds).
    pub campaign_accepts_alliance_requests_ids: std::collections::HashSet<PlayerId>,
    /// Next campaign-support send tick for each eligible ally.
    pub campaign_support_next_tick: std::collections::HashMap<PlayerId, u64>,
    /// Campaign factions that stop all AI actions and support for the rest of the match.
    pub campaign_halted_ids: std::collections::HashSet<PlayerId>,
    /// Objectives currently allowed to pause the last capture of a campaign faction.
    #[serde(skip)]
    pub campaign_pre_defeat_targets: std::collections::HashSet<PlayerId>,
    /// Faction whose final capture is waiting for its authored campaign line.
    #[serde(skip)]
    pub campaign_pre_defeat_pending: Option<PlayerId>,
    /// Tick when the pending final capture started waiting.
    #[serde(skip)]
    pub campaign_pre_defeat_since: u64,
    pub projectiles: Vec<crate::game::Projectile>,
    #[serde(default)]
    pub nuclear_reload: std::collections::BTreeMap<u64, Vec<u64>>,
    pub silo_cooldowns: std::collections::HashMap<u64, u32>,
    /// Per-producer queues and armed nukes. The alias loads saved city-keyed queues.
    #[serde(default, alias = "city_arsenals")]
    pub building_productions: std::collections::BTreeMap<u64, crate::building::CityArsenalState>,
    /// Queued multi-level upgrade destination per `building_id` (already paid upfront).
    #[serde(default)]
    pub upgrade_targets: std::collections::BTreeMap<u64, u8>,
    #[serde(default, alias = "mirv_launches")]
    pub nuke_launches: std::collections::HashMap<u16, u32>,
    /// Latest attacker that launched a nuclear strike at each player, with launch tick.
    #[serde(default)]
    pub recent_nuke_attacks: std::collections::HashMap<u16, (u16, u64)>,
    /// Match era, era offers and every player's era cards.
    #[serde(default)]
    pub eras: crate::era::EraState,
    /// Launch count by `(target player, tile)`; lookup-only during scoring.
    pub recent_nuke_targets: std::collections::HashMap<(u16, u32), u64>,
    pub mirv_cooldown_targets: std::collections::HashMap<u16, u64>,
    pub(crate) bot_route_cache: Vec<(PlayerId, u32, crate::warp_fleet::FleetRoute)>,
    pub(crate) bot_sam_tiles_cache: Option<Vec<(u32, u16, u32, u64, u8)>>,
    pub(crate) bot_crown_leader: Option<u16>,
    pub(crate) ai_attack_index: Vec<Vec<usize>>,
    pub(crate) ai_attack_index_dirty: bool,
    pub(crate) bot_naval_cursors: Vec<BotNavalCursor>,
    pub(crate) bot_naval_shore_sample: Vec<u32>,
    pub(crate) bot_naval_slots_used: Vec<u32>,
    #[serde(default)]
    pub playing_ticks: u32,
    /// Derived from the simulation clock and shared by combat phases within one tick.
    #[serde(skip)]
    pub(crate) finish_threshold_cache: Option<(u64, u32, u32)>,
    #[serde(skip)]
    pub(crate) port_topology_cache: PortTopologyCache,
    #[serde(skip)]
    pub(crate) lane_routes: LaneRouteMemo,
    #[serde(skip)]
    pub(crate) active_naval_ports_cache: ActiveNavalPortsCache,
    /// Team spawn zones, cut from terrain on first use (`team_spawn_area`).
    #[serde(skip)]
    pub(crate) team_zone_cache: std::sync::OnceLock<Vec<(u32, u32, u32, u32)>>,
    #[serde(skip)]
    pub(crate) city_coastal_access_cache: std::collections::HashMap<(u32, u32), bool>,
    #[serde(skip)]
    pub(crate) ai_building_cache: crate::intent::nation::AiTickShared,
    #[serde(skip)]
    pub(crate) ai_building_cache_dirty: bool,
    #[serde(default)]
    pub(crate) bot_build_fail_until: std::collections::HashMap<(PlayerId, u8), (u64, u32, usize)>,
    #[serde(default)]
    pub(crate) bot_naval_empty_until: std::collections::HashMap<(PlayerId, u32), u64>,
    #[serde(default)]
    pub(crate) ai_schedule_cursor: u16,
    #[serde(skip)]
    pub(crate) enclosure_scratch: EnclosureScratch,
    /// Large-empire victims (`tile_count >= 100`) queued for their staggered enclosure check.
    #[serde(default)]
    pub(crate) pending_enclosure_victims: crate::bitset::DenseBitSet,
    #[serde(skip)]
    pub(crate) bot_work: BotWorkCounters,
    #[cfg(test)]
    #[serde(skip)]
    pub(crate) test_last_ai_intents: Vec<crate::protocol::StampedIntent>,
    #[cfg(test)]
    #[serde(skip)]
    pub(crate) test_pro_weights_by_player:
        std::collections::HashMap<PlayerId, crate::intent::nation::profile::AiStrategyWeights>,
}

/// O(N) diff between two `id`-sorted station slices:
/// returns `(topology_changed, changed_stations, changed_tps)`.
fn diff_sorted_stations(
    prev: &[Building],
    next: &[Building],
) -> (bool, Vec<Building>, Vec<Building>) {
    let mut topology_changed = prev.len() != next.len();
    let mut changed_stations = Vec::new();
    let mut changed_tps = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < prev.len() && j < next.len() {
        let a = prev[i];
        let b = next[j];
        if a.id == b.id {
            if a.kind != b.kind || a.tile_idx != b.tile_idx {
                topology_changed = true;
            } else if a != b {
                changed_stations.push(b);
                if b.kind == crate::game::BuildingKind::TradingPost {
                    changed_tps.push(b);
                }
            }
            i += 1;
            j += 1;
        } else if a.id < b.id {
            topology_changed = true;
            i += 1;
        } else {
            topology_changed = true;
            if b.kind == crate::game::BuildingKind::TradingPost {
                changed_tps.push(b);
            }
            j += 1;
        }
    }
    if i < prev.len() {
        topology_changed = true;
    }
    while j < next.len() {
        topology_changed = true;
        if next[j].kind == crate::game::BuildingKind::TradingPost {
            changed_tps.push(next[j]);
        }
        j += 1;
    }
    (topology_changed, changed_stations, changed_tps)
}

impl SowEngine {
    /// Refreshes per-player building counts, caps, and income weights. Defers railway sync via
    /// `railway_sync_dirty` for the once-per-tick sync points (`execute_income`, `build_snapshot`,
    /// or `refresh_building_aggregates`).
    pub(crate) fn refresh_building_counts_only(&mut self) {
        if !self.building_aggregates_dirty {
            return;
        }
        let max_pid = self
            .state
            .players
            .iter()
            .map(|player| player.id as usize)
            .max()
            .unwrap_or(0);
        self.rebuild_building_aggregates(max_pid);
        self.railway_sync_dirty = true;
        self.building_aggregates_dirty = false;
    }

    pub(crate) fn refresh_building_aggregates(&mut self) {
        if !self.state.config.railways_enabled {
            self.railway_sync_dirty = false;
            self.railway_routes_dirty = false;
            self.nuked_interrupted_posts.clear();
            self.railway_dirty_posts.clear();
            if self.building_aggregates_dirty || self.building_aggregates.is_empty() {
                let max_pid = self
                    .state
                    .players
                    .iter()
                    .map(|player| player.id as usize)
                    .max()
                    .unwrap_or(0);
                self.rebuild_building_aggregates(max_pid);
                self.building_aggregates_dirty = false;
            }
            return;
        }
        let needs_railway_sync = !self.railway_network_initialized
            || self.building_aggregates_dirty
            || self.railway_sync_dirty
            || self.railway_routes_dirty
            || !self.nuked_interrupted_posts.is_empty()
            || !self.railway_dirty_posts.is_empty();
        if !needs_railway_sync {
            return;
        }
        self.sync_railway_network();
        if self.building_aggregates_dirty || self.building_aggregates.is_empty() {
            let max_pid = self
                .state
                .players
                .iter()
                .map(|player| player.id as usize)
                .max()
                .unwrap_or(0);
            self.rebuild_building_aggregates(max_pid);
        }
        self.railway_sync_dirty = false;
        self.building_aggregates_dirty = false;
    }

    fn rebuild_building_aggregates(&mut self, max_pid: usize) {
        self.building_aggregates =
            aggregate_buildings_per_player(self.buildings.iter().copied(), max_pid);
    }

    /// Incrementally synchronizes railway tracks, trading post routes, and active cart schedules.
    fn sync_railway_network(&mut self) {
        if !self.state.config.railways_enabled {
            self.railway_sync_dirty = false;
            self.railway_routes_dirty = false;
            self.nuked_interrupted_posts.clear();
            self.railway_dirty_posts.clear();
            return;
        }
        let mut stations: Vec<_> = self
            .buildings
            .iter()
            .filter(|building| crate::building::is_railway_station(building))
            .map(|building| Building {
                level: if building.kind == crate::game::BuildingKind::TradingPost {
                    building.active_level()
                } else {
                    1
                },
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
                ..*building
            })
            .collect();
        stations.sort_unstable_by_key(|station| station.id);

        if self.railway_network_initialized && !self.railway_cache.ready {
            self.railway_cache.hydrate(
                &self.trade_stations,
                &self.railway_tracks,
                &self.railway_links,
                self.state.map.width,
                self.state.map.height,
            );
        }

        let nuked_posts: std::collections::HashSet<u64> =
            self.nuked_interrupted_posts.drain(..).collect();
        let mut dirty_posts = std::mem::take(&mut self.railway_dirty_posts);
        if self.railway_network_initialized
            && !self.railway_routes_dirty
            && nuked_posts.is_empty()
            && dirty_posts.is_empty()
            && stations == self.trade_stations
        {
            return;
        }

        // O(N) two-pointer merge diff over ID-sorted station slices (zero HashMap allocs).
        let (station_topology_changed, changed_stations, mut tp_meta_changed) =
            diff_sorted_stations(&self.trade_stations, &stations);

        // A captured post starts a new trip with the current route and stop count.
        dirty_posts.extend(tp_meta_changed.iter().filter_map(|post| {
            let &index = self.railway_cache.link_index_by_post.get(&post.id)?;
            let link = self.railway_links.get(index)?;
            let pending = self.trade_route_pending.get(index)?;
            (link.owner_id != post.owner_id && pending.changed).then_some(post.id)
        }));

        // Fast Path A: Only City/Port ownership changed (no TP/topology/nuke/route dirtiness).
        if self.railway_network_initialized
            && !station_topology_changed
            && tp_meta_changed.is_empty()
            && !self.railway_routes_dirty
            && nuked_posts.is_empty()
            && dirty_posts.is_empty()
        {
            self.trade_stations = stations;
            if !changed_stations.is_empty() {
                self.railway_cache.sync_station_metadata(&changed_stations);
            }
            return;
        }

        // Fast Path B: Only TradingPost owner/level changed (no topology/nuke/global dirty).
        if self.railway_network_initialized
            && !station_topology_changed
            && !self.railway_routes_dirty
            && nuked_posts.is_empty()
            && dirty_posts.is_empty()
        {
            self.trade_stations = stations;
            if !changed_stations.is_empty() {
                self.railway_cache.sync_station_metadata(&changed_stations);
            }
            self.apply_tp_metadata_updates_in_place(&tp_meta_changed);
            return;
        }

        // Incremental topology / delta routing path.
        let delta = self.railway_cache.apply_topology_delta(
            &stations,
            &self.state,
            &self.railway_links,
            &self.trade_route_pending,
            !self.railway_network_initialized && self.railway_tracks.is_empty(),
        );
        if delta.tracks_mutated
            || (!self.railway_network_initialized && self.railway_tracks.is_empty())
        {
            let tracks = self.railway_cache.tracks_vec();
            if self.railway_tracks.as_ref() != &tracks {
                self.railway_tracks = std::sync::Arc::new(tracks);
            }
        }

        let full_route_recompute = !self.railway_network_initialized || self.railway_routes_dirty;
        let mut target_post_ids: std::collections::HashSet<u64> = if full_route_recompute {
            stations
                .iter()
                .filter(|s| s.kind == crate::game::BuildingKind::TradingPost)
                .map(|s| s.id)
                .collect()
        } else {
            let affected_list = if delta.only_non_commercial_splits {
                self.railway_cache
                    .affected_posts_for_edges(&delta.split_edge_keys)
            } else {
                self.railway_cache
                    .collect_affected_trading_posts(&delta.dirty_nodes)
            };
            let mut set: std::collections::HashSet<u64> = affected_list.into_iter().collect();
            for &id in nuked_posts.iter().chain(&dirty_posts) {
                set.insert(id);
            }
            if !delta.removed_station_ids.is_empty() {
                let removed_set: std::collections::HashSet<u64> =
                    delta.removed_station_ids.iter().copied().collect();
                for link in self.railway_links.iter() {
                    if removed_set.contains(&link.to_building_id) {
                        set.insert(link.from_building_id);
                    }
                }
            }
            for post in &tp_meta_changed {
                let has_active_link = self
                    .railway_cache
                    .link_index_by_post
                    .get(&post.id)
                    .and_then(|&idx| self.railway_links.get(idx))
                    .is_some_and(|l| l.period_ticks > 0);
                if !has_active_link {
                    set.insert(post.id);
                }
            }
            set
        };

        // Any TP metadata changes NOT in `target_post_ids` get updated in O(1) first.
        tp_meta_changed.retain(|post| !target_post_ids.contains(&post.id));
        self.apply_tp_metadata_updates_in_place(&tp_meta_changed);

        let old_links = self.railway_links.as_slice();
        let tp_count = stations
            .iter()
            .filter(|s| s.kind == crate::game::BuildingKind::TradingPost)
            .count();

        let post_membership_changed = station_topology_changed || !self.railway_network_initialized;
        if !post_membership_changed
            && nuked_posts.is_empty()
            && target_post_ids.is_empty()
            && !full_route_recompute
        {
            self.railway_routes_dirty = false;
            self.trade_stations = stations;
            self.railway_network_initialized = true;
            return;
        }

        let mut planned_by_post: std::collections::HashMap<u64, crate::building::RailwayLink> =
            std::collections::HashMap::with_capacity(target_post_ids.len());
        for post in stations.iter().filter(|s| {
            s.kind == crate::game::BuildingKind::TradingPost && target_post_ids.contains(&s.id)
        }) {
            let prev = self
                .railway_cache
                .link_index_by_post
                .get(&post.id)
                .and_then(|&idx| old_links.get(idx));
            if let Some(link) =
                self.railway_cache
                    .plan_single_trading_post_route(*post, &self.state, prev)
            {
                planned_by_post.insert(post.id, link);
            }
        }

        // Fast Delta Update: if we don't need a full rebuild (`!full_route_recompute`), check if the
        // set of active link post IDs matches `old_by_post` (no TP link added or removed). When
        // membership is unchanged, update only the ~few dirty slots in place (0 clones of
        // unchanged links and O(changed) queue updates).
        if self.railway_network_initialized && !full_route_recompute {
            let mut membership_changed = false;
            let mut slot_updates: Vec<(
                usize,
                crate::building::RailwayLink,
                crate::building::TradeRouteProgress,
                crate::building::PendingTradeRoute,
            )> = Vec::new();
            let station_by_id = |id: u64| {
                stations
                    .binary_search_by_key(&id, |s| s.id)
                    .ok()
                    .map(|pos| stations[pos])
            };
            for &post_id in &target_post_ids {
                let Some(post) = station_by_id(post_id) else {
                    if self.railway_cache.link_index_by_post.contains_key(&post_id) {
                        membership_changed = true;
                        break;
                    }
                    continue;
                };
                if post.kind != crate::game::BuildingKind::TradingPost {
                    continue;
                }
                let planned = planned_by_post.get(&post_id).cloned();
                let old_index = self.railway_cache.link_index_by_post.get(&post_id).copied();
                let was_nuked = nuked_posts.contains(&post_id);
                match (old_index, planned) {
                    (None, None) => {}
                    (None, Some(_)) | (Some(_), None) => {
                        membership_changed = true;
                        break;
                    }
                    (Some(old_idx), Some(mut next)) => {
                        let old = &old_links[old_idx];
                        let old_progress = self
                            .trade_route_progress
                            .get(old_idx)
                            .copied()
                            .unwrap_or_default();
                        if was_nuked {
                            next.opened_at = self
                                .state
                                .tick
                                .saturating_add(crate::building::NUKED_CART_RESPAWN_TICKS);
                            let mut next_progress = crate::building::initial_trade_route_progress(
                                &self.state,
                                &next,
                                &stations,
                            );
                            next_progress.next_arrival_tick = next_progress
                                .next_arrival_tick
                                .saturating_add(crate::building::NUKED_CART_RESPAWN_TICKS);
                            slot_updates.push((old_idx, next, next_progress, Default::default()));
                        } else if old.period_ticks == 0 || old.owner_id != post.owner_id {
                            let next_progress = crate::building::initial_trade_route_progress(
                                &self.state,
                                &next,
                                &stations,
                            );
                            slot_updates.push((old_idx, next, next_progress, Default::default()));
                        } else if crate::building::same_route(old, &next) {
                            let next_progress = if old.level != next.level
                                || old.period_ticks != next.period_ticks
                            {
                                crate::building::reschedule_trade_route_progress(
                                    &self.state,
                                    &next,
                                    old_progress,
                                )
                            } else {
                                old_progress
                            };
                            slot_updates.push((old_idx, next, next_progress, Default::default()));
                        } else {
                            slot_updates.push((
                                old_idx,
                                old.clone(),
                                old_progress,
                                crate::building::PendingTradeRoute {
                                    changed: true,
                                    route: Some(next),
                                },
                            ));
                        }
                    }
                }
            }
            if !membership_changed {
                let mut any_link_differs = false;
                let touched: Vec<(usize, u64)> = slot_updates
                    .iter()
                    .map(|(idx, link, _, _)| (*idx, link.from_building_id))
                    .collect();
                for (idx, link, prog, pend) in &slot_updates {
                    if self.railway_links[*idx] != *link {
                        any_link_differs = true;
                    }
                    if let Some(old_p) = self.trade_route_progress.get_mut(*idx) {
                        if old_p.next_arrival_tick != prog.next_arrival_tick
                            && link.period_ticks > 0
                        {
                            self.trade_delivery_queue
                                .push(std::cmp::Reverse((prog.next_arrival_tick, *idx)));
                        }
                        *old_p = *prog;
                    }
                    if let Some(old_pend) = self.trade_route_pending.get_mut(*idx) {
                        *old_pend = pend.clone();
                    }
                }
                if any_link_differs {
                    let links_mut = std::sync::Arc::make_mut(&mut self.railway_links);
                    for (idx, link, _, _) in slot_updates {
                        if links_mut[idx] != link {
                            links_mut[idx] = link;
                        }
                    }
                }
                for &(idx, post_id) in &touched {
                    self.railway_cache.reindex_post(
                        post_id,
                        [
                            self.railway_links.get(idx),
                            self.trade_route_pending
                                .get(idx)
                                .and_then(|p| p.route.as_ref()),
                        ],
                    );
                }
                self.railway_routes_dirty = false;
                self.trade_stations = stations;
                return;
            }
        }
        let old_by_post = &self.railway_cache.link_index_by_post;

        let mut links = Vec::with_capacity(tp_count);
        let mut progress = Vec::with_capacity(tp_count);
        let mut pending = Vec::with_capacity(tp_count);
        let mut queue = std::collections::BinaryHeap::with_capacity(tp_count);

        for post in stations
            .iter()
            .filter(|station| station.kind == crate::game::BuildingKind::TradingPost)
        {
            let old_index = old_by_post.get(&post.id).copied();
            let was_nuked = nuked_posts.contains(&post.id);
            let recomputed = target_post_ids.remove(&post.id);

            let (current, current_progress, current_pending) = if !recomputed && !was_nuked {
                if let Some(old_idx) = old_index {
                    let old_link = &old_links[old_idx];
                    if old_link.period_ticks == 0 && old_link.owner_id != post.owner_id {
                        continue;
                    }
                    (
                        old_link.clone(),
                        self.trade_route_progress
                            .get(old_idx)
                            .copied()
                            .unwrap_or_default(),
                        self.trade_route_pending
                            .get(old_idx)
                            .cloned()
                            .unwrap_or_default(),
                    )
                } else {
                    continue;
                }
            } else {
                let planned = planned_by_post.remove(&post.id);
                if was_nuked {
                    if let Some(mut next) = planned {
                        next.opened_at = self
                            .state
                            .tick
                            .saturating_add(crate::building::NUKED_CART_RESPAWN_TICKS);
                        let mut next_progress = crate::building::initial_trade_route_progress(
                            &self.state,
                            &next,
                            &stations,
                        );
                        next_progress.next_arrival_tick = next_progress
                            .next_arrival_tick
                            .saturating_add(crate::building::NUKED_CART_RESPAWN_TICKS);
                        (next, next_progress, Default::default())
                    } else {
                        continue;
                    }
                } else if let Some(old_index) = old_index {
                    let old = &old_links[old_index];
                    let old_progress = self
                        .trade_route_progress
                        .get(old_index)
                        .copied()
                        .unwrap_or_default();
                    if old.period_ticks == 0 || old.owner_id != post.owner_id {
                        if let Some(next) = planned {
                            let next_progress = crate::building::initial_trade_route_progress(
                                &self.state,
                                &next,
                                &stations,
                            );
                            (next, next_progress, Default::default())
                        } else {
                            continue;
                        }
                    } else if planned
                        .as_ref()
                        .is_some_and(|next| crate::building::same_route(old, next))
                    {
                        let next = planned.expect("route checked");
                        let next_progress =
                            if old.level != next.level || old.period_ticks != next.period_ticks {
                                crate::building::reschedule_trade_route_progress(
                                    &self.state,
                                    &next,
                                    old_progress,
                                )
                            } else {
                                old_progress
                            };
                        (next, next_progress, Default::default())
                    } else {
                        (
                            old.clone(),
                            old_progress,
                            crate::building::PendingTradeRoute {
                                changed: true,
                                route: planned,
                            },
                        )
                    }
                } else if let Some(next) = planned {
                    let next_progress = crate::building::initial_trade_route_progress(
                        &self.state,
                        &next,
                        &stations,
                    );
                    (next, next_progress, Default::default())
                } else {
                    continue;
                }
            };

            let index = links.len();
            if current.period_ticks > 0 {
                queue.push(std::cmp::Reverse((
                    current_progress.next_arrival_tick,
                    index,
                )));
            }
            links.push(current);
            progress.push(current_progress);
            pending.push(current_pending);
        }

        if self.railway_links.as_ref() != &links {
            self.reindex_changed_links(&links, &pending);
            self.railway_links = std::sync::Arc::new(links);
        } else if pending.iter().any(|p| p.changed) {
            self.reindex_changed_links(&links, &pending);
        }
        self.trade_route_progress = progress;
        self.trade_route_pending = pending;
        self.railway_routes_dirty = false;
        self.trade_delivery_queue = queue;
        self.trade_stations = stations;
        self.railway_network_initialized = true;
    }

    /// Points the railway index at `links`, re-filing only posts whose route or pending route
    /// changed; unchanged posts keep their entries. Same result as `rebuild_link_index`.
    fn reindex_changed_links(
        &mut self,
        links: &[crate::building::RailwayLink],
        pending: &[crate::building::PendingTradeRoute],
    ) {
        let old_index = std::mem::take(&mut self.railway_cache.link_index_by_post);
        for (idx, link) in links.iter().enumerate() {
            let post_id = link.from_building_id;
            self.railway_cache.link_index_by_post.insert(post_id, idx);
            let new_pending = pending.get(idx).and_then(|p| p.route.as_ref());
            let unchanged = old_index.get(&post_id).is_some_and(|&old_idx| {
                self.railway_links.get(old_idx) == Some(link)
                    && self
                        .trade_route_pending
                        .get(old_idx)
                        .and_then(|p| p.route.as_ref())
                        == new_pending
            });
            if !unchanged {
                self.railway_cache
                    .reindex_post(post_id, [Some(link), new_pending]);
            }
        }
        for &post_id in old_index.keys() {
            if !self.railway_cache.link_index_by_post.contains_key(&post_id) {
                self.railway_cache.reindex_post(post_id, [None, None]);
            }
        }
    }

    fn apply_tp_metadata_updates_in_place(&mut self, changed_tps: &[Building]) {
        for &post in changed_tps {
            let Some(&idx) = self.railway_cache.link_index_by_post.get(&post.id) else {
                continue;
            };
            let current = match self.railway_links.get(idx) {
                Some(l) if l.period_ticks > 0 => l,
                _ => continue,
            };
            if current.owner_id == post.owner_id && current.level == post.level {
                continue;
            }
            let links = std::sync::Arc::make_mut(&mut self.railway_links);
            let link = &mut links[idx];
            let owner_changed = link.owner_id != post.owner_id;
            let new_period = crate::building::trading_post_period_ticks(
                link.distance,
                post.level,
                &self.state.config,
            );
            if owner_changed {
                link.owner_id = post.owner_id;
                link.level = post.level;
                link.period_ticks = new_period;
                link.opened_at = self.state.tick;
                let next_progress = crate::building::initial_trade_route_progress(
                    &self.state,
                    link,
                    &self.trade_stations,
                );
                if let Some(slot) = self.trade_route_progress.get_mut(idx) {
                    if slot.next_arrival_tick != next_progress.next_arrival_tick {
                        self.trade_delivery_queue
                            .push(std::cmp::Reverse((next_progress.next_arrival_tick, idx)));
                    }
                    *slot = next_progress;
                }
                if let Some(slot) = self.trade_route_pending.get_mut(idx) {
                    *slot = Default::default();
                }
            } else {
                link.opened_at = crate::building::phase_continuous_opened_at(
                    self.state.tick,
                    link.opened_at,
                    link.period_ticks,
                    new_period,
                );
                link.level = post.level;
                link.period_ticks = new_period;
                if let Some(old_progress) = self.trade_route_progress.get(idx).copied() {
                    let next_progress = crate::building::reschedule_trade_route_progress(
                        &self.state,
                        link,
                        old_progress,
                    );
                    if old_progress.next_arrival_tick != next_progress.next_arrival_tick {
                        self.trade_delivery_queue
                            .push(std::cmp::Reverse((next_progress.next_arrival_tick, idx)));
                    }
                    self.trade_route_progress[idx] = next_progress;
                }
                if let Some(pending) = self.trade_route_pending.get_mut(idx)
                    && let Some(ref mut pending_route) = pending.route
                {
                    pending_route.level = post.level;
                    pending_route.period_ticks = crate::building::trading_post_period_ticks(
                        pending_route.distance,
                        post.level,
                        &self.state.config,
                    );
                }
            }
            self.railway_cache.reindex_post(
                post.id,
                [
                    self.railway_links.get(idx),
                    self.trade_route_pending
                        .get(idx)
                        .and_then(|p| p.route.as_ref()),
                ],
            );
        }
    }

    pub fn new(mut state: GameState, water: WaterComponents) -> Self {
        let campaign_unlocks = state
            .config
            .tutorial
            .then(crate::campaign::CampaignUnlocks::default);
        let mut eras = crate::era::EraState::default();
        if state.config.tutorial && state.config.campaign_council_enabled {
            let cards = if !state.config.random_spawn && state.config.player_spawn.is_none() {
                crate::era::PlayerEraCards::for_deploy_ffa_practice()
            } else {
                crate::era::PlayerEraCards::for_campaign_practice()
            };
            for player in state.players.iter().filter(|player| {
                player.player_type == crate::player::PlayerType::Human && !player.is_ai_controlled
            }) {
                eras.players.insert(player.id, cards.clone());
            }
        }
        state.map.compute_shorelines();
        let w = state.map.width;
        let h = state.map.height;

        let mut path_scratch = WaterPathfinderScratch::default();
        if w > 0 && h > 0 {
            path_scratch.astar.ensure_capacity(&state.map);
        }

        let mut placement_scratch = PlacementScratch::default();
        placement_scratch.queue.reserve(1024);
        placement_scratch.border_scratch.reserve(256);
        placement_scratch.interior_scratch.reserve(8);
        placement_scratch.neighbor_scratch.reserve(64);

        Self {
            state,
            #[cfg(target_arch = "wasm32")]
            match_analytics_enabled: false,
            #[cfg(target_arch = "wasm32")]
            match_combat_by_pair: std::collections::BTreeMap::new(),
            attacks: Vec::with_capacity(1024),
            fleets: Vec::with_capacity(256),
            buildings: Vec::with_capacity(4096),
            water,
            path_scratch,
            flow_field_cache: crate::pathfinding::FlowFieldCache::default(),
            placement_scratch,
            defense_grid: DefenseGrid::default(),
            defense_grid_dirty: true,
            render_defense_dirty: true,
            building_grid: BuildingGrid::default(),
            legacy_building_rules: false,
            building_aggregates: Vec::with_capacity(256),
            building_aggregates_dirty: true,
            railway_links: std::sync::Arc::new(Vec::new()),
            railway_tracks: std::sync::Arc::new(Vec::new()),
            trade_route_progress: Vec::new(),
            trade_route_pending: Vec::new(),
            railway_routes_dirty: false,
            railway_dirty_posts: Vec::new(),
            railway_sync_dirty: false,
            railway_network_initialized: false,
            nuked_interrupted_posts: Vec::new(),
            railway_cache: crate::building::RailwayRuntimeCache::default(),
            trade_stations: Vec::new(),
            trade_delivery_queue: std::collections::BinaryHeap::new(),
            hero_claims: Default::default(),
            hero_income_active: Default::default(),
            sea_lanes_dirty: true,
            sea_lane_calc: None,

            alliances_proposed: Vec::new(),
            alliance_request_cooldown_until: std::collections::HashMap::new(),
            alliance_betray_cooldown_until: std::collections::HashMap::new(),
            resource_requests_proposed: Vec::new(),
            resource_request_cooldown_until: std::collections::HashMap::new(),
            help_calls_proposed: Vec::new(),
            help_call_cooldown_until: std::collections::HashMap::new(),
            ai_help_ask_cooldown_until: std::collections::HashMap::new(),
            ai_recipient_ask_cooldown_until: std::collections::HashMap::new(),
            ai_human_alliance_cooldown_until: std::collections::HashMap::new(),
            ai_resource_ask_cooldown_until: std::collections::HashMap::new(),
            ai_emote_cooldown_until: std::collections::HashMap::new(),
            ai_emote_window_until: std::collections::HashMap::new(),
            next_help_call_id: 1,
            ghost_resource_request_ignored: std::collections::BTreeSet::new(),
            campaign_unlocks,
            campaign_unlock_revision: 0,
            campaign_avatars: std::collections::HashMap::new(),
            campaign_support_intervals: std::collections::HashMap::new(),
            campaign_gold_loot_bonus: std::collections::HashMap::new(),
            campaign_gold_loot_override: std::collections::HashMap::new(),
            campaign_alliance_groups: std::collections::HashMap::new(),
            campaign_relations: std::collections::HashMap::new(),
            campaign_can_attack_player: std::collections::HashMap::new(),
            campaign_faction_ids: std::collections::HashMap::new(),
            campaign_starting_tile_counts: std::collections::HashMap::new(),
            campaign_starting_troops: std::collections::HashMap::new(),
            campaign_troop_loot_bonus: std::collections::HashMap::new(),
            blitz_cascade_count: 0,
            blitz_last_cascade_tick: 0,
            campaign_near_miss_applied: false,
            campaign_assault_targets: std::collections::HashMap::new(),
            campaign_assault_force_ids: std::collections::HashSet::new(),
            campaign_assault_troop_caps: std::collections::HashMap::new(),
            campaign_assault: None,
            campaign_can_request_alliance: std::collections::HashMap::new(),
            campaign_contact_resolved: std::collections::HashSet::new(),
            campaign_structure_hold_ids: std::collections::HashSet::new(),
            campaign_accepts_alliance_requests_ids: std::collections::HashSet::new(),
            campaign_support_next_tick: std::collections::HashMap::new(),
            campaign_halted_ids: std::collections::HashSet::new(),
            campaign_pre_defeat_targets: std::collections::HashSet::new(),
            campaign_pre_defeat_pending: None,
            campaign_pre_defeat_since: 0,
            projectiles: Vec::new(),
            nuclear_reload: Default::default(),
            silo_cooldowns: std::collections::HashMap::new(),
            building_productions: std::collections::BTreeMap::new(),
            upgrade_targets: std::collections::BTreeMap::new(),
            nuke_launches: std::collections::HashMap::new(),
            recent_nuke_attacks: std::collections::HashMap::new(),
            eras,
            recent_nuke_targets: std::collections::HashMap::new(),
            mirv_cooldown_targets: std::collections::HashMap::new(),
            bot_route_cache: Vec::with_capacity(16),
            bot_sam_tiles_cache: None,
            bot_crown_leader: None,
            ai_attack_index: Vec::new(),
            ai_attack_index_dirty: true,
            bot_naval_cursors: Vec::new(),
            bot_naval_shore_sample: Vec::with_capacity(256),
            bot_naval_slots_used: Vec::new(),
            playing_ticks: 0,
            finish_threshold_cache: None,
            port_topology_cache: PortTopologyCache::default(),
            lane_routes: LaneRouteMemo::default(),
            active_naval_ports_cache: ActiveNavalPortsCache::default(),
            team_zone_cache: std::sync::OnceLock::new(),
            city_coastal_access_cache: std::collections::HashMap::new(),
            ai_building_cache: crate::intent::nation::AiTickShared::default(),
            ai_building_cache_dirty: true,
            bot_build_fail_until: std::collections::HashMap::new(),
            bot_naval_empty_until: std::collections::HashMap::new(),
            ai_schedule_cursor: 0,
            enclosure_scratch: EnclosureScratch::default(),
            pending_enclosure_victims: crate::bitset::DenseBitSet::new(),
            bot_work: BotWorkCounters::default(),
            #[cfg(test)]
            test_last_ai_intents: Vec::new(),
            #[cfg(test)]
            test_pro_weights_by_player: std::collections::HashMap::new(),
        }
    }

    /// True while a held campaign faction still waits for the player's contact decision.
    #[inline]
    pub fn campaign_structures_held(&self, player_id: PlayerId) -> bool {
        self.campaign_structure_hold_ids.contains(&player_id)
            && !self.campaign_contact_resolved.contains(&player_id)
    }

    pub(crate) fn record_blitz_cascade_tick(&mut self) -> u8 {
        let window_ticks =
            ((4500.0 / f64::from(self.state.config.tick_rate_ms.max(1.0))).round() as u64).max(1);
        if self.blitz_last_cascade_tick > 0
            && self.state.tick.saturating_sub(self.blitz_last_cascade_tick) <= window_ticks
        {
            self.blitz_cascade_count = self.blitz_cascade_count.saturating_add(1).min(8);
        } else {
            self.blitz_cascade_count = 1;
        }
        self.blitz_last_cascade_tick = self.state.tick;
        self.blitz_cascade_count
    }

    #[inline]
    pub fn campaign_allows_building(&self, kind: crate::game::BuildingKind, level: u8) -> bool {
        kind.is_enabled()
            && self
                .campaign_unlocks
                .as_ref()
                .is_none_or(|unlocks| unlocks.allows_building(kind, level))
    }

    #[inline]
    pub fn campaign_allows_action(&self, action: crate::campaign::CampaignAction) -> bool {
        self.campaign_unlocks
            .as_ref()
            .is_none_or(|unlocks| unlocks.allows_action(action))
    }

    /// Accept only valid, cumulative updates from the active local campaign runtime.
    pub fn set_campaign_unlocks(&mut self, unlocks: crate::campaign::CampaignUnlocks) -> bool {
        let Some(current) = self.campaign_unlocks.as_ref() else {
            return false;
        };
        if !unlocks.extends(current) {
            return false;
        }
        if unlocks != *current {
            self.campaign_unlocks = Some(unlocks);
            self.campaign_unlock_revision = self.campaign_unlock_revision.wrapping_add(1);
        }
        true
    }

    /// Change autonomous attack permission for one enemy in the active local campaign.
    pub fn set_campaign_attack_permission(
        &mut self,
        faction_id: &str,
        can_attack_player: bool,
    ) -> bool {
        let Some((&player_id, _)) = self
            .campaign_faction_ids
            .iter()
            .find(|(_, id)| id.as_str() == faction_id)
        else {
            return false;
        };
        if self.campaign_relations.get(&player_id)
            != Some(&crate::protocol::CampaignRelation::Enemy)
        {
            return false;
        }
        self.campaign_can_attack_player
            .insert(player_id, can_attack_player);
        true
    }

    pub fn campaign_player_id(&self, faction_id: &str) -> Option<PlayerId> {
        self.campaign_faction_ids
            .iter()
            .find(|(_, id)| id.as_str() == faction_id)
            .map(|(&player_id, _)| player_id)
    }

    /// Halt one campaign faction for the rest of the match: no AI actions, no support.
    pub fn halt_campaign_faction(&mut self, faction_id: &str) -> bool {
        let Some(player_id) = self.campaign_player_id(faction_id) else {
            return false;
        };
        self.campaign_halted_ids.insert(player_id);
        self.campaign_support_next_tick.remove(&player_id);
        true
    }

    /// Campaign directive: a campaign faction shows (or clears) an emote over its own nameplate.
    /// Bots never send emote intents, so the story drives theirs here.
    pub fn campaign_faction_emote(
        &mut self,
        faction_id: &str,
        kind: Option<crate::emote::EmoteKind>,
        pinned: bool,
    ) -> bool {
        let tick = self.state.tick;
        let Some(player) = self
            .campaign_player_id(faction_id)
            .and_then(|player_id| self.state.player_mut(player_id))
            .filter(|player| player.alive)
        else {
            return false;
        };
        crate::emote::express(player, kind, pinned, true, tick);
        true
    }

    /// Ticks a final capture may wait for its last line before it resolves without a reply (10 ticks per second).
    pub(crate) const PRE_DEFEAT_HOLD_TICKS: u64 = 600;

    /// Whether this owner's final capture is part of an active pre-defeat watch.
    pub(crate) fn pre_defeat_watches(
        targets: &std::collections::HashSet<PlayerId>,
        pending: Option<PlayerId>,
        owner: PlayerId,
    ) -> bool {
        targets.contains(&owner) || pending == Some(owner)
    }

    /// Whether a watched faction has lost one tile from its starting territory.
    pub(crate) fn pre_defeat_reached(
        starting_tile_counts: &std::collections::HashMap<PlayerId, u32>,
        player_id: PlayerId,
        player: &crate::player::Player,
    ) -> bool {
        let threshold = starting_tile_counts
            .get(&player_id)
            .map_or(1, |starting| starting.saturating_sub(1).max(1));
        player.tile_count <= threshold
    }

    /// Lets a waiting final capture resolve when its last line never finishes.
    pub(crate) fn release_expired_pre_defeat_hold(&mut self) {
        let Some(owner) = self.campaign_pre_defeat_pending else {
            return;
        };
        if self
            .state
            .tick
            .saturating_sub(self.campaign_pre_defeat_since)
            < Self::PRE_DEFEAT_HOLD_TICKS
        {
            return;
        }
        self.campaign_pre_defeat_pending = None;
        self.campaign_pre_defeat_targets.remove(&owner);
    }

    /// Limit pre-defeat holds to the campaign targets in the currently active objective.
    pub fn set_campaign_pre_defeat_targets(&mut self, faction_ids: &[String]) {
        self.campaign_pre_defeat_targets = faction_ids
            .iter()
            .filter_map(|faction_id| self.campaign_player_id(faction_id))
            .collect();
        if self
            .campaign_pre_defeat_pending
            .is_some_and(|player_id| !self.campaign_pre_defeat_targets.contains(&player_id))
        {
            self.campaign_pre_defeat_pending = None;
        }
    }

    /// Campaign faction whose final territory is currently held for its last line.
    pub fn campaign_pre_defeat_faction_id(&self) -> Option<&str> {
        self.campaign_pre_defeat_pending
            .and_then(|player_id| self.campaign_faction_ids.get(&player_id))
            .map(String::as_str)
    }

    /// Resume exactly the final capture that was waiting for this faction's exchange.
    pub fn continue_campaign_pre_defeat(&mut self, faction_id: &str) -> bool {
        let Some(player_id) = self.campaign_player_id(faction_id) else {
            return false;
        };
        if self.campaign_pre_defeat_pending != Some(player_id) {
            return false;
        }
        self.campaign_pre_defeat_pending = None;
        self.campaign_pre_defeat_targets.remove(&player_id);
        true
    }

    #[inline]
    pub fn current_tick_u32(&self) -> u32 {
        self.state.tick as u32
    }

    /// Expire stale proposals, cooldown entries, traitor flags, and emoji timers run elsewhere.
    pub fn prune_alliance_diplomacy(&mut self) {
        let tick = self.current_tick_u32();
        let mut expired = Vec::new();
        self.alliances_proposed.retain(|p| {
            let alive = tick.saturating_sub(p.created_tick) <= ALLIANCE_REQUEST_TTL_TICKS;
            if !alive {
                expired.push(*p);
            }
            alive
        });
        for p in expired {
            self.record_alliance_request_lifecycle(
                p.proposer,
                p.target,
                crate::game::AllianceRequestStatus::Expired,
            );
            self.mark_alliance_request_cooldown(p.proposer, p.target);
        }
        self.alliance_request_cooldown_until
            .retain(|_, until| *until > tick);
        self.alliance_betray_cooldown_until
            .retain(|_, until| *until > tick);
        self.resource_request_cooldown_until
            .retain(|_, until| *until > tick);
        self.help_call_cooldown_until
            .retain(|_, until| *until > tick);
        self.ai_help_ask_cooldown_until
            .retain(|_, until| *until > tick);
        self.ai_recipient_ask_cooldown_until
            .retain(|_, until| *until > tick);
        self.ai_human_alliance_cooldown_until
            .retain(|_, until| *until > tick);
        self.ai_resource_ask_cooldown_until
            .retain(|_, until| *until > tick);
        self.ai_emote_cooldown_until
            .retain(|_, until| *until > tick);
        self.ai_emote_window_until
            .retain(|_, until| *until > tick);
        // Unanswered resource requests and trade offers lapse, so a stale price cannot be taken later.
        self.resource_requests_proposed.retain(|r| {
            tick.saturating_sub(r.created_tick) <= crate::diplomacy::RESOURCE_REQUEST_TTL_TICKS
        });
        {
            let state = &self.state;
            self.help_calls_proposed.retain(|h| {
                tick.saturating_sub(h.created_tick) <= crate::diplomacy::HELP_CALL_TTL_TICKS
                    && players_can_move_resources(state, h.target, h.caller)
            });
        }
        if !self.ghost_resource_request_ignored.is_empty() {
            if self.resource_requests_proposed.is_empty() {
                self.ghost_resource_request_ignored.clear();
            } else {
                let live_set: crate::fast_hash::FxHashSet<(PlayerId, PlayerId, u32)> = self
                    .resource_requests_proposed
                    .iter()
                    .map(|r| (r.proposer, r.target, r.created_tick))
                    .collect();
                self.ghost_resource_request_ignored
                    .retain(|entry| live_set.contains(entry));
            }
        }
        for player in &mut self.state.players {
            if player.traitor && player.traitor_tick > 0 && tick >= player.traitor_tick {
                player.traitor = false;
                player.traitor_tick = 0;
            }
        }
    }

    #[inline]
    pub fn has_alliance_proposal(&self, proposer: PlayerId, target: PlayerId) -> bool {
        self.alliances_proposed
            .iter()
            .any(|p| p.proposer == proposer && p.target == target)
    }

    #[inline]
    pub fn can_send_alliance_request(&self, proposer: PlayerId, target: PlayerId) -> bool {
        if self.has_alliance_proposal(proposer, target) {
            return false;
        }
        let tick = self.current_tick_u32();
        self.alliance_request_cooldown_until
            .get(&(proposer, target))
            .is_none_or(|until| *until <= tick)
    }

    pub fn mark_alliance_request_cooldown(&mut self, proposer: PlayerId, target: PlayerId) {
        let until = self
            .current_tick_u32()
            .saturating_add(ALLIANCE_REQUEST_COOLDOWN_TICKS);
        self.alliance_request_cooldown_until
            .insert((proposer, target), until);
    }

    pub fn mark_betrayal_cooldown(&mut self, bot_id: PlayerId) {
        let until = self
            .current_tick_u32()
            .saturating_add(BETRAYAL_COOLDOWN_TICKS);
        self.alliance_betray_cooldown_until.insert(bot_id, until);
    }

    #[inline]
    pub fn can_send_resource_request(&self, proposer: PlayerId, target: PlayerId) -> bool {
        let tick = self.current_tick_u32();
        self.resource_request_cooldown_until
            .get(&(proposer, target))
            .is_none_or(|until| *until <= tick)
    }

    pub fn mark_resource_request_cooldown(&mut self, proposer: PlayerId, target: PlayerId) {
        let until = self
            .current_tick_u32()
            .saturating_add(RESOURCE_REQUEST_COOLDOWN_TICKS);
        self.resource_request_cooldown_until
            .insert((proposer, target), until);
        self.ai_resource_ask_cooldown_until
            .entry(proposer)
            .and_modify(|existing| *existing = (*existing).max(until))
            .or_insert(until);
    }

    #[inline]
    pub fn can_trigger_help_call(&self, caller: PlayerId) -> bool {
        let tick = self.current_tick_u32();
        self.help_call_cooldown_until
            .get(&caller)
            .is_none_or(|until| *until <= tick)
    }

    #[inline]
    pub fn help_call_cooldown_remaining(&self, caller: PlayerId) -> u32 {
        let tick = self.current_tick_u32();
        self.help_call_cooldown_until
            .get(&caller)
            .copied()
            .unwrap_or(0)
            .saturating_sub(tick)
    }

    pub fn mark_help_call_cooldown(&mut self, caller: PlayerId) {
        let until = self
            .current_tick_u32()
            .saturating_add(crate::diplomacy::HELP_CALL_COOLDOWN_TICKS);
        self.help_call_cooldown_until.insert(caller, until);
    }

    /// True when an AI player has cleared its unified 30s ask cooldown across both Help Calls
    /// and proactive Resource Requests.
    #[inline]
    pub fn can_ai_ask_for_help(&self, ai_id: PlayerId) -> bool {
        let tick = self.current_tick_u32();
        self.can_trigger_help_call(ai_id)
            && self
                .ai_help_ask_cooldown_until
                .get(&ai_id)
                .is_none_or(|until| *until <= tick)
            && self
                .ai_resource_ask_cooldown_until
                .get(&ai_id)
                .is_none_or(|until| *until <= tick)
    }

    pub fn mark_ai_help_ask_cooldown(&mut self, ai_id: PlayerId) {
        self.extend_ai_ask_cooldown(ai_id, None, crate::diplomacy::HELP_CALL_COOLDOWN_TICKS);
    }

    /// Monotonically pushes an AI player's ask cooldown forward by at least `ticks`.
    pub fn extend_ai_ask_cooldown(
        &mut self,
        ai_id: PlayerId,
        target_human: Option<PlayerId>,
        ticks: u32,
    ) {
        let until = self.current_tick_u32().saturating_add(ticks);
        self.ai_help_ask_cooldown_until
            .entry(ai_id)
            .and_modify(|existing| *existing = (*existing).max(until))
            .or_insert(until);
        if let Some(target_id) = target_human {
            self.resource_request_cooldown_until
                .entry((ai_id, target_id))
                .and_modify(|existing| *existing = (*existing).max(until))
                .or_insert(until);
            self.ai_resource_ask_cooldown_until
                .entry(ai_id)
                .and_modify(|existing| *existing = (*existing).max(until))
                .or_insert(until);
        }
    }

    /// Monotonically extends the quiet/pacing cooldown before another AI may ask `human_id`.
    pub fn extend_ai_recipient_cooldown(&mut self, human_id: PlayerId, ticks: u32) {
        let until = self.current_tick_u32().saturating_add(ticks);
        self.ai_recipient_ask_cooldown_until
            .entry(human_id)
            .and_modify(|existing| *existing = (*existing).max(until))
            .or_insert(until);
    }

    /// Pending AI-originated Help Calls and non-trade Resource Requests targeting `human_id`.
    pub fn ai_pending_requests_to_human(&self, human_id: PlayerId) -> usize {
        let help_count = self
            .help_calls_proposed
            .iter()
            .filter(|h| {
                h.target == human_id
                    && self
                        .state
                        .player(h.caller)
                        .is_some_and(|p| !p.is_live_human())
            })
            .count();
        let req_count = self
            .resource_requests_proposed
            .iter()
            .filter(|r| {
                r.target == human_id
                    && !r.is_trade()
                    && self
                        .state
                        .player(r.proposer)
                        .is_some_and(|p| !p.is_live_human())
            })
            .count();
        help_count + req_count
    }

    #[inline]
    pub fn ai_human_recipient_has_capacity(&self, target_id: PlayerId) -> bool {
        self.ai_human_recipient_has_capacity_with_pending_count(target_id, None)
    }

    #[inline]
    pub fn ai_human_recipient_has_capacity_with_pending_count(
        &self,
        target_id: PlayerId,
        pending_ai_requests: Option<usize>,
    ) -> bool {
        let is_live_human = self
            .state
            .player(target_id)
            .is_some_and(|p| p.is_live_human());
        !is_live_human
            || pending_ai_requests.unwrap_or_else(|| self.ai_pending_requests_to_human(target_id))
                < crate::diplomacy::AI_MAX_PENDING_REQUESTS_PER_HUMAN
    }

    /// True when a live human has healthy reserves and is not under active attack.
    #[inline]
    pub fn human_can_spare_emergency_aid(&self, human_id: PlayerId) -> bool {
        let Some(player) = self.state.player(human_id) else {
            return false;
        };
        player.alive
            && player.max_troops > 0.0
            && !self.is_player_under_attack(human_id)
            && (player.troops / player.max_troops) >= crate::diplomacy::AI_ASK_HUMAN_MIN_TROOP_RATIO
    }

    /// True when `target_id` is ready to receive a new AI emergency ask (respects capacity,
    /// intake/post-response pacing, and human troop affordability).
    #[inline]
    pub fn ai_human_recipient_ready(&self, target_id: PlayerId) -> bool {
        self.ai_human_recipient_ready_with_pending_count(target_id, None)
    }

    #[inline]
    pub fn ai_human_recipient_ready_with_pending_count(
        &self,
        target_id: PlayerId,
        pending_ai_requests: Option<usize>,
    ) -> bool {
        let is_live_human = self
            .state
            .player(target_id)
            .is_some_and(|p| p.is_live_human());
        if !is_live_human {
            return true;
        }
        let tick = self.current_tick_u32();
        self.ai_human_recipient_has_capacity_with_pending_count(target_id, pending_ai_requests)
            && self.human_can_spare_emergency_aid(target_id)
            && self
                .ai_recipient_ask_cooldown_until
                .get(&target_id)
                .is_none_or(|until| *until <= tick)
    }

    #[inline]
    pub fn ai_human_alliance_recipient_ready_with_pending_count(
        &self,
        target_id: PlayerId,
        pending_ai_proposals: Option<usize>,
    ) -> bool {
        let is_live_human = self
            .state
            .player(target_id)
            .is_some_and(|p| p.is_live_human());
        if !is_live_human {
            return true;
        }
        let tick = self.current_tick_u32();
        if self
            .ai_human_alliance_cooldown_until
            .get(&target_id)
            .is_some_and(|until| *until > tick)
        {
            return false;
        }
        let pending_ai = pending_ai_proposals.unwrap_or_else(|| {
            self.alliances_proposed
                .iter()
                .filter(|p| {
                    p.target == target_id
                        && self
                            .state
                            .player(p.proposer)
                            .is_some_and(|proposer| !proposer.is_live_human())
                })
                .count()
        });
        pending_ai < crate::diplomacy::AI_MAX_PENDING_ALLIANCE_REQUESTS_PER_HUMAN
    }

    #[inline]
    pub(crate) fn is_player_under_attack(&self, player_id: PlayerId) -> bool {
        let Some(player) = self.state.player(player_id) else {
            return false;
        };
        let under_land_attack = if !self.ai_attack_index_dirty
            && self.ai_attack_index.len() == self.state.player_lookup.len()
        {
            self.ai_attack_index
                .get(player_id as usize)
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .any(|&idx| {
                    self.attacks.get(idx).is_some_and(|attack| {
                        attack.troops > 0.0 && !player.alliances.contains(&attack.owner_id)
                    })
                })
        } else {
            self.attacks.iter().any(|attack| {
                attack.target_owner == player_id
                    && attack.troops > 0.0
                    && !player.alliances.contains(&attack.owner_id)
            })
        };
        under_land_attack
            || self.fleets.iter().any(|fleet| {
                fleet.target_owner == player_id
                    && fleet.troops > 0.0
                    && !player.alliances.contains(&fleet.owner_id)
            })
    }

    pub(crate) fn record_alliance_request_lifecycle(
        &mut self,
        proposer_id: PlayerId,
        target_id: PlayerId,
        status: crate::game::AllianceRequestStatus,
    ) {
        if self
            .state
            .player(proposer_id)
            .is_some_and(|player| player.player_type == crate::player::PlayerType::Human)
        {
            self.state
                .events
                .push(crate::game::GameEvent::AllianceRequestLifecycle {
                    proposer_id,
                    target_id,
                    status,
                });
        }
    }

    pub fn push_alliance_proposal(&mut self, proposer: PlayerId, target: PlayerId) {
        if self.has_alliance_proposal(proposer, target) {
            return;
        }
        let tick = self.current_tick_u32();
        self.alliances_proposed.push(AllianceProposal {
            proposer,
            target,
            created_tick: tick,
        });
        let ai_to_live_human = self
            .state
            .player(proposer)
            .is_some_and(|p| !p.is_live_human())
            && self
                .state
                .player(target)
                .is_some_and(|p| p.is_live_human());
        if ai_to_live_human {
            let until = tick.saturating_add(crate::diplomacy::AI_ALLIANCE_INTAKE_COOLDOWN_TICKS);
            self.ai_human_alliance_cooldown_until
                .entry(target)
                .and_modify(|existing| *existing = (*existing).max(until))
                .or_insert(until);
        }
        self.record_alliance_request_lifecycle(
            proposer,
            target,
            crate::game::AllianceRequestStatus::Submitted,
        );
    }

    pub fn refresh_building_grid(&mut self) {
        if !self.building_grid.dirty && self.building_grid.grid_w > 0 {
            return;
        }
        let w = self.state.map.width;
        let h = self.state.map.height;
        self.building_grid.rebuild(self.buildings.iter(), w, h);
    }

    pub(crate) fn city_has_coastal_access(&mut self, city_tile: u32, radius: u32) -> bool {
        let w = self.state.map.width;
        if w == 0 || city_tile >= w.saturating_mul(self.state.map.height) {
            return false;
        }
        let map = &self.state.map;
        *self
            .city_coastal_access_cache
            .entry((city_tile, radius))
            .or_insert_with(|| {
                crate::building::city_has_coastal_water_in_range(
                    map,
                    city_tile % w,
                    city_tile / w,
                    radius,
                )
            })
    }

    pub(crate) fn refresh_defense_grid(&mut self) {
        if !self.defense_grid_dirty && self.defense_grid.grid_w > 0 {
            return;
        }
        let players = &self.state;
        self.defense_grid.rebuild_with_policy(
            &self.buildings,
            self.state.map.width,
            self.state.map.height,
            crate::building::DEFENSE_GRID_CELL_SIZE,
            &self.state.config,
            |owner| {
                players.player(owner).map_or(1.0, |player| {
                    player.leader.tower_range_multiplier() * player.era_bonus.tower_range_multiplier
                })
            },
            |owner| {
                players
                    .player(owner)
                    .map_or(1.0, |player| player.era_bonus.tower_defense_multiplier)
            },
            |owner| {
                players
                    .player(owner)
                    .is_some_and(|player| player.era_bonus.city_tower_defense)
            },
        );
        self.defense_grid_dirty = false;
    }

    pub fn kill_player(&mut self, player_id: u16) {
        let tick = self.state.tick;
        if let Some(player) = self.state.player_mut(player_id) {
            player.alive = false;
            player.eliminated_tick.get_or_insert(tick);
            player.active_emote = None;
        }
        let mut to_clear = Vec::new();
        for (i, &owner) in self.state.map.owner_states().iter().enumerate() {
            if owner == player_id {
                let x = (i % self.state.map.width as usize) as u32;
                let y = (i / self.state.map.width as usize) as u32;
                to_clear.push((x, y));
            }
        }
        for (x, y) in to_clear {
            self.state.set_tile_owner(x, y, 0);
        }
        self.attacks.retain(|a| a.owner_id != player_id);
        self.ai_attack_index_dirty = true;
        self.fleets.retain(|f| f.owner_id != player_id);
        self.help_calls_proposed
            .retain(|h| h.caller != player_id && h.target != player_id);
        self.help_call_cooldown_until.remove(&player_id);
        self.ai_help_ask_cooldown_until.remove(&player_id);
        self.ai_recipient_ask_cooldown_until.remove(&player_id);
        self.ai_human_alliance_cooldown_until.remove(&player_id);
        self.ai_resource_ask_cooldown_until.remove(&player_id);
        self.ai_emote_cooldown_until.remove(&player_id);
        self.ai_emote_window_until.remove(&player_id);
        self.clear_campaign_assaults_for(player_id);
    }

    pub fn eliminate_player(
        &mut self,
        victim_id: u16,
        conqueror_id: u16,
        ex: u32,
        ey: u32,
        by_nuke: bool,
    ) {
        self.eliminate_player_with_assists(victim_id, conqueror_id, ex, ey, by_nuke, &[]);
    }

    pub(crate) fn eliminate_player_with_assists(
        &mut self,
        victim_id: u16,
        conqueror_id: u16,
        ex: u32,
        ey: u32,
        by_nuke: bool,
        active_attackers: &[u16],
    ) {
        let Some(victim) = self.state.player(victim_id).filter(|player| player.alive) else {
            return;
        };
        // The bounty is everything the victim holds. A scripted campaign faction can add a
        // fixed bonus on top, or replace the bounty with a fixed amount.
        let bounty = match self.campaign_gold_loot_override.get(&victim_id) {
            Some(gold) => f64::from(*gold),
            None => {
                victim.gold.max(0.0)
                    + f64::from(
                        self.campaign_gold_loot_bonus
                            .get(&victim_id)
                            .copied()
                            .unwrap_or(0),
                    )
            }
        };

        // Each living contributor's weight is the tiles it took from the victim; active
        // attackers without captures weigh one tile, and the conqueror always counts.
        let mut contributors: Vec<(u16, u32)> = self
            .state
            .players
            .iter()
            .filter(|player| player.alive && player.id != victim_id)
            .filter_map(|player| {
                let tiles = player.tile_conquests.get(&victim_id).copied().unwrap_or(0);
                let weight = if player.id == conqueror_id || active_attackers.contains(&player.id) {
                    tiles.max(1)
                } else {
                    tiles
                };
                (weight > 0).then_some((player.id, weight))
            })
            .collect();
        contributors.sort_unstable_by_key(|(id, _)| *id);
        let total_weight: f64 = contributors
            .iter()
            .map(|(_, weight)| f64::from(*weight))
            .sum();
        // The bounty splits in proportion to tiles taken. Civilizing Mission multiplies each
        // contributor's share for any eliminated faction, not only tribes.
        let share_of = |id: u16, weight: u32| {
            let elimination_bonus = self.state.player(id).map_or(1.0, |player| {
                player.era_bonus.elimination_gold_multiplier
            });
            if total_weight > 0.0 {
                bounty * f64::from(weight) / total_weight * elimination_bonus
            } else {
                0.0
            }
        };
        let killer_gold = contributors
            .iter()
            .find(|(id, _)| *id == conqueror_id)
            .map_or(0.0, |(id, weight)| share_of(*id, *weight));
        let assist_rewards: Vec<(u16, f64)> = contributors
            .iter()
            .filter(|(id, _)| *id != conqueror_id)
            .map(|(id, weight)| (*id, share_of(*id, *weight)))
            .collect();

        // 1. Zero out defeated player and award death
        let elimination_tick = self.state.tick;
        if let Some(target_player) = self.state.player_mut(victim_id) {
            target_player.gold = 0.0;
            target_player.alive = false;
            target_player
                .eliminated_tick
                .get_or_insert(elimination_tick);
            target_player.deaths += 1;
        }
        self.clear_campaign_assaults_for(victim_id);

        // 2. Transfer gold and award kill/assists (hero elimination-gold ability).
        let killer_multiplier = self.state.player(conqueror_id).map_or(1.0, |player| {
            player.leader.resource_bonus_multiplier(
                crate::geo_entities::Source::Elimination,
                crate::geo_entities::Resource::Gold,
            )
        });
        let troop_bounty = self.state.player(conqueror_id).map_or(0.0, |player| {
            crate::execution::income_rates::elimination_troop_bounty(
                player.leader,
                &self.state.config,
            )
        });
        let campaign_troop_loot = if self.state.config.tutorial {
            f64::from(
                self.campaign_troop_loot_bonus
                    .remove(&victim_id)
                    .unwrap_or(0),
            )
        } else {
            0.0
        };
        if killer_multiplier != 1.0 || troop_bounty > 0.0 {
            self.state.announce_leader_ability(conqueror_id, None);
        }
        let killer_final_gold = killer_gold * killer_multiplier;
        if let Some(attacker) = self.state.player_mut(conqueror_id) {
            attacker.credit_gold(killer_final_gold);
            attacker.credit_troops_capped(troop_bounty + campaign_troop_loot, attacker.max_troops);
            attacker.kills += 1;
        }
        if self.state.config.tutorial
            && self
                .state
                .player(conqueror_id)
                .is_some_and(|p| p.player_type == crate::player::PlayerType::Human)
        {
            self.record_blitz_cascade_tick();
        }

        let mut assist_event_rewards = Vec::new();
        for (assist_id, share) in &assist_rewards {
            if let Some(p) = self.state.player_mut(*assist_id) {
                p.credit_gold(*share);
                p.assists += 1;
                assist_event_rewards.push((*assist_id, *share as u32));
            }
        }

        // Clear conquest tallies for this victim
        for p in &mut self.state.players {
            p.tile_conquests.remove(&victim_id);
        }

        // 3. Emit elimination event
        self.state
            .events
            .push(crate::game::GameEvent::PlayerEliminated {
                player_id: victim_id,
                conqueror_id,
                gold_bounty: killer_final_gold as u32,
                elimination_x: ex,
                elimination_y: ey,
                assists: assist_event_rewards,
                by_nuke,
            });
    }

    #[inline]
    pub fn add_building(&mut self, b: Building) {
        let city_defense_enabled = self
            .state
            .player(b.owner_id)
            .is_some_and(|player| player.era_bonus.city_tower_defense);
        let is_ready_defense = !b.under_construction
            && (b.kind == crate::game::BuildingKind::Tower
                || (b.kind == crate::game::BuildingKind::City && city_defense_enabled));
        let pos = self.buildings.partition_point(|x| x.id < b.id);
        self.buildings.insert(pos, b);
        self.building_grid.insert(
            b.tile_idx,
            b.kind,
            self.state.map.width,
            self.state.map.height,
        );
        if !self.building_aggregates_dirty
            && let Some(agg) = self.building_aggregates.get_mut(usize::from(b.owner_id))
        {
            agg.add_building(b);
            if crate::building::is_railway_station(&b) {
                self.railway_sync_dirty = true;
            }
        } else {
            self.building_aggregates_dirty = true;
        }
        if (b.kind == crate::game::BuildingKind::Tower
            && b.active_level() >= crate::game::BuildingKind::STRATEGIC_LEVEL)
            || (b.kind == crate::game::BuildingKind::City
                && city_defense_enabled
                && b.active_level() >= crate::game::BuildingKind::STRATEGIC_LEVEL)
            || (b.kind == crate::game::BuildingKind::SAM && b.active_level() > 0)
        {
            self.bot_sam_tiles_cache = None;
        }
        if !b.under_construction && b.kind == crate::game::BuildingKind::Port {
            self.sea_lanes_dirty = true;
        }
        if is_ready_defense {
            self.defense_grid_dirty = true;
            self.render_defense_dirty = true;
        }
        self.record_building_inserted_in_ai_cache(pos, b);
    }

    /// Set a campaign target, optionally beginning a live-alliance assault with scheduled reinforcements.
    pub fn activate_campaign_assault(
        &mut self,
        team: crate::protocol::Team,
        target_id: PlayerId,
        preserve_relation: bool,
        include_allies: bool,
        reinforcement: Option<(f64, u32)>,
        hold_last_tile: bool,
    ) -> usize {
        let Some(target) = self.state.player(target_id) else {
            return 0;
        };
        if !target.alive || target.tile_count == 0 || target.team == Some(team) {
            return 0;
        }
        if hold_last_tile && reinforcement.is_none() {
            log::warn!("[CAMPAIGN] holding a final tile requires scheduled reinforcement settings");
            return 0;
        }

        if let Some((ratio, seconds)) = reinforcement {
            if !ratio.is_finite() || !(1.0..=10.0).contains(&ratio) || !(1..=600).contains(&seconds)
            {
                log::warn!("[CAMPAIGN] rejected invalid assault reinforcement settings");
                return 0;
            }
            if let Some(assault) = self
                .campaign_assault
                .as_mut()
                .filter(|assault| assault.root_target == target_id && assault.team == team)
            {
                assault.hold_last_tile = hold_last_tile;
                return assault.attacker_ids.len();
            }
        } else if include_allies {
            log::warn!("[CAMPAIGN] ally-wide assault requires reinforcement settings");
            return 0;
        }

        let mut attackers: Vec<PlayerId> = if reinforcement.is_some() {
            self.campaign_assault_force_ids
                .iter()
                .copied()
                .filter(|id| {
                    self.state.player(*id).is_some_and(|player| {
                        player.alive && player.tile_count > 0 && player.team == Some(team)
                    })
                })
                .collect()
        } else {
            self.state
                .players
                .iter()
                .filter(|player| {
                    player.alive
                        && player.tile_count > 0
                        && player.id != target_id
                        && player.team == Some(team)
                        && self.campaign_faction_ids.contains_key(&player.id)
                })
                .map(|player| player.id)
                .collect()
        };
        attackers.sort_unstable();
        let mut reserve_spawned = false;
        if attackers.is_empty() && reinforcement.is_some() {
            if let Some(reserve_id) = self.spawn_campaign_assault_reserve(team, target_id) {
                attackers.push(reserve_id);
                reserve_spawned = true;
            }
        }
        if attackers.is_empty() {
            return 0;
        }

        let targets = self.resolve_campaign_assault_targets(target_id, include_allies);
        if targets.is_empty() {
            return 0;
        }
        self.break_campaign_assault_alliances(&attackers, &targets, preserve_relation);
        for attacker_id in &attackers {
            self.campaign_assault_targets
                .insert(*attacker_id, targets.clone());
        }

        if let Some((capacity_ratio, interval_seconds)) = reinforcement {
            let interval_ticks = (f64::from(interval_seconds) * 1000.0
                / f64::from(self.state.config.tick_rate_ms.max(1.0)))
            .ceil()
            .max(1.0) as u64;
            self.campaign_assault = Some(CampaignAssaultState {
                root_target: target_id,
                team,
                include_allies,
                preserve_relation,
                hold_last_tile,
                capacity_ratio,
                interval_ticks,
                next_tick: self.state.tick.saturating_add(interval_ticks),
                phase_index: 0,
                attacker_ids: attackers.clone(),
                target_ids: targets,
                wave_index: 0,
                cycle_released_troops: std::collections::HashMap::new(),
                target_last_dispatched_wave: std::collections::HashMap::new(),
                focus_targets: std::collections::HashMap::new(),
                reserve_spawned,
            });
            self.advance_campaign_assault_phase();
            self.run_campaign_assault_cycle(true);
        }
        attackers.len()
    }

    fn resolve_campaign_assault_targets(
        &self,
        root_id: PlayerId,
        include_allies: bool,
    ) -> Vec<PlayerId> {
        let Some(root) = self.state.player(root_id) else {
            return Vec::new();
        };
        if !root.alive || root.tile_count == 0 {
            return Vec::new();
        }
        let mut targets = vec![root_id];
        if include_allies {
            for ally in self
                .state
                .players
                .iter()
                .filter(|ally| ally.id != root_id && ally.alive && ally.tile_count > 0)
            {
                let root_lists_ally = root.alliances.contains(&ally.id);
                let ally_lists_root = ally.alliances.contains(&root_id);
                let relation = self.campaign_relations.get(&ally.id);
                let mutual_alliance = root_lists_ally && ally_lists_root;
                let is_ally = match relation {
                    Some(relation) => *relation == crate::protocol::CampaignRelation::Allied,
                    None => mutual_alliance,
                };
                if relation.is_some() && mutual_alliance != is_ally {
                    log::debug!(
                        "[CAMPAIGN_ASSAULT] faction {} campaign relation/alliance mismatch with {} (relation={:?}, mutual={}); using campaign relation",
                        ally.id,
                        root_id,
                        relation,
                        mutual_alliance
                    );
                } else if relation.is_none() && root_lists_ally != ally_lists_root {
                    log::debug!(
                        "[CAMPAIGN_ASSAULT] non-campaign faction {} has a one-sided alliance with {}; excluding",
                        ally.id,
                        root_id
                    );
                }
                if is_ally {
                    targets.push(ally.id);
                }
            }
        }
        targets.sort_unstable();
        targets.dedup();
        targets
    }

    fn break_campaign_assault_alliances(
        &mut self,
        attackers: &[PlayerId],
        targets: &[PlayerId],
        preserve_relation: bool,
    ) {
        self.alliances_proposed.retain(|proposal| {
            !((attackers.contains(&proposal.proposer) && targets.contains(&proposal.target))
                || (targets.contains(&proposal.proposer) && attackers.contains(&proposal.target)))
        });
        let traitor_until = self
            .current_tick_u32()
            .saturating_add(crate::diplomacy::TRAITOR_STATUS_TICKS);
        for attacker_id in attackers {
            if !preserve_relation {
                self.campaign_relations
                    .insert(*attacker_id, crate::protocol::CampaignRelation::Enemy);
                self.campaign_support_next_tick.remove(attacker_id);
            }
            for target_id in targets {
                let mut betrayed = false;
                if let Some(attacker) = self.state.player_mut(*attacker_id) {
                    if attacker.alliances.contains(target_id) {
                        betrayed = true;
                        attacker.alliances.retain(|id| id != target_id);
                    }
                    attacker.alliance_timers.remove(target_id);
                    if !preserve_relation && betrayed {
                        attacker.traitor = true;
                        attacker.traitor_tick = traitor_until;
                    }
                }
                if let Some(target) = self.state.player_mut(*target_id) {
                    target.alliances.retain(|id| id != attacker_id);
                    target.alliance_timers.remove(attacker_id);
                }
            }
        }
        self.building_aggregates_dirty = true;
    }

    fn spawn_campaign_assault_reserve(
        &mut self,
        team: crate::protocol::Team,
        target_id: PlayerId,
    ) -> Option<PlayerId> {
        use crate::player::Player;
        use wyrand::WyRand;

        let id = self.state.next_free_player_id()?;
        let (cx, cy) = self.state.player(target_id).map_or(
            (self.state.map.width / 2, self.state.map.height / 2),
            |target| {
                if target.tile_count == 0 {
                    (self.state.map.width / 2, self.state.map.height / 2)
                } else {
                    (
                        (target.sum_x / u64::from(target.tile_count)) as u32,
                        (target.sum_y / u64::from(target.tile_count)) as u32,
                    )
                }
            },
        );
        let spawn = self
            .nearest_free_land(cx, cy)
            .or_else(|| self.find_valid_spawn(&mut WyRand::new(self.state.seed ^ u64::from(id))))?;
        let (name, color) = if team == crate::protocol::Team::RED {
            ("Roman Reserve", [0.85, 0.12, 0.12])
        } else {
            ("Campaign Reserve", [0.18, 0.42, 0.82])
        };
        let mut reserve = Player::new_bot(id, name.to_string(), color, &self.state.config);
        reserve.team = Some(team);
        self.state.spawn_player(reserve, spawn.0, spawn.1);

        let mut faction_id = "roman_reserve".to_string();
        let mut suffix = 2;
        while self
            .campaign_faction_ids
            .values()
            .any(|value| value == &faction_id)
        {
            faction_id = format!("roman_reserve_{suffix}");
            suffix += 1;
        }
        self.campaign_faction_ids.insert(id, faction_id);
        self.campaign_assault_force_ids.insert(id);
        self.campaign_relations
            .insert(id, crate::protocol::CampaignRelation::Enemy);
        self.campaign_avatars
            .insert(id, "roman_reserve".to_string());
        log::info!("[CAMPAIGN] summoned {name} for the final assault");
        Some(id)
    }

    fn update_campaign_assault_targets(&mut self) -> bool {
        let Some(assault) = self.campaign_assault.clone() else {
            return false;
        };
        let targets =
            self.resolve_campaign_assault_targets(assault.root_target, assault.include_allies);
        if targets.is_empty() {
            self.clear_campaign_assault();
            return false;
        }

        let mut attackers: Vec<PlayerId> = assault
            .attacker_ids
            .iter()
            .copied()
            .filter(|id| {
                self.state.player(*id).is_some_and(|player| {
                    player.alive && player.tile_count > 0 && player.team == Some(assault.team)
                })
            })
            .collect();
        attackers.sort_unstable();
        let mut reserve_spawned = assault.reserve_spawned;
        if attackers.is_empty() && !reserve_spawned {
            if let Some(id) = self.spawn_campaign_assault_reserve(assault.team, assault.root_target)
            {
                attackers.push(id);
                reserve_spawned = true;
            }
        }
        if attackers.is_empty() {
            return false;
        }

        self.break_campaign_assault_alliances(&attackers, &targets, assault.preserve_relation);
        for old_id in &assault.attacker_ids {
            self.campaign_assault_targets.remove(old_id);
        }
        for attacker_id in &attackers {
            self.campaign_assault_targets
                .insert(*attacker_id, targets.clone());
        }
        let live_attacker_ids: std::collections::HashSet<_> = attackers.iter().copied().collect();
        let live_target_ids: std::collections::HashSet<_> = targets.iter().copied().collect();
        if let Some(active) = &mut self.campaign_assault {
            active.attacker_ids = attackers;
            active.target_ids = targets;
            active.reserve_spawned = reserve_spawned;
            active
                .cycle_released_troops
                .retain(|id, _| live_attacker_ids.contains(id));
            active
                .target_last_dispatched_wave
                .retain(|id, _| live_target_ids.contains(id));
        }
        true
    }

    fn advance_campaign_assault_phase(&mut self) {
        if let Some(assault) = &mut self.campaign_assault {
            if assault.phase_index >= CAMPAIGN_ASSAULT_PHASES {
                assault.phase_index = 1;
                assault.cycle_released_troops.clear();
            } else {
                assault.phase_index = assault.phase_index.saturating_add(1);
            }
        }
    }

    fn update_campaign_assault_force_caps(&mut self, refill: bool) {
        let Some(assault) = self.campaign_assault.clone() else {
            return;
        };
        let enemy_capacity: f64 = assault
            .target_ids
            .iter()
            .filter_map(|id| self.state.player(*id))
            .filter(|player| player.alive && player.tile_count > 0)
            .map(|player| player.max_troops.max(0.0))
            .sum();
        let forces: Vec<PlayerId> = assault
            .attacker_ids
            .iter()
            .copied()
            .filter(|id| {
                self.state.player(*id).is_some_and(|player| {
                    player.alive && player.tile_count > 0 && player.team == Some(assault.team)
                })
            })
            .collect();
        if forces.is_empty() {
            return;
        }
        let per_force = enemy_capacity * assault.capacity_ratio / forces.len() as f64;
        for id in &forces {
            let deployed = self
                .attacks
                .iter()
                .filter(|attack| attack.owner_id == *id && attack.troops.is_finite())
                .map(|attack| attack.troops.max(0.0))
                .sum::<f64>()
                + self
                    .fleets
                    .iter()
                    .filter(|fleet| fleet.owner_id == *id && fleet.troops.is_finite())
                    .map(|fleet| fleet.troops.max(0.0))
                    .sum::<f64>();
            // Launched troops are committed; a smaller live target set only reduces reserves.
            let standing_cap = (per_force - deployed).max(0.0);
            self.campaign_assault_troop_caps.insert(*id, standing_cap);
            if let Some(player) = self.state.player_mut(*id) {
                player.max_troops = standing_cap;
                player.troops = if refill {
                    let received = (standing_cap - player.troops).max(0.0);
                    if received.is_finite() {
                        player.troops_received += received;
                    }
                    standing_cap
                } else {
                    player.troops.min(standing_cap)
                };
            }
        }
    }

    fn has_campaign_land_front(&self, attacker_id: PlayerId, target_id: PlayerId) -> bool {
        let Some(attacker) = self.state.player(attacker_id) else {
            return false;
        };
        let map = &self.state.map;
        let width = map.width;
        attacker.border_tiles.ones().any(|tile| {
            let (x, y) = (tile % width, tile / width);
            let mut found = false;
            map.for_each_neighbor(x, y, |nx, ny| {
                if map.owner_id(nx, ny) == target_id && map.terrain[map.ref_id(nx, ny)].is_land() {
                    found = true;
                }
            });
            found
        })
    }

    fn dispatch_campaign_assault_wave(&mut self) {
        let Some(assault) = self.campaign_assault.clone() else {
            return;
        };
        let min_attack = self.state.config.attack_cost_neutral;
        if !min_attack.is_finite() || min_attack <= 0.0 {
            return;
        }

        let target_snapshots: Vec<_> = assault
            .target_ids
            .iter()
            .filter_map(|target_id| {
                let target = self.state.player(*target_id)?;
                (target.alive && target.tile_count > 0).then(|| {
                    (
                        *target_id,
                        target.tile_count,
                        if target.max_troops.is_finite() {
                            target.max_troops.max(min_attack)
                        } else {
                            min_attack
                        },
                        target.border_tiles.clone(),
                    )
                })
            })
            .collect();
        let target_ids: std::collections::HashSet<_> =
            target_snapshots.iter().map(|(id, _, _, _)| *id).collect();
        let attacker_ids: std::collections::HashSet<_> =
            assault.attacker_ids.iter().copied().collect();
        let commitments = self
            .attacks
            .iter()
            .map(|attack| {
                (
                    attack.owner_id,
                    attack.target_owner,
                    attack.troops,
                    attack.retreating,
                )
            })
            .chain(self.fleets.iter().map(|fleet| {
                (
                    fleet.owner_id,
                    fleet.target_owner,
                    fleet.troops,
                    fleet.retreating,
                )
            }));
        let mut projected_incoming =
            aggregate_campaign_assault_incoming(&attacker_ids, &target_ids, commitments);

        let force_count = assault
            .attacker_ids
            .iter()
            .filter(|id| {
                self.state.player(**id).is_some_and(|player| {
                    player.alive && player.tile_count > 0 && player.team == Some(assault.team)
                })
            })
            .count();
        if force_count == 0 {
            return;
        }
        let enemy_capacity: f64 = target_snapshots
            .iter()
            .filter_map(|(id, _, _, _)| self.state.player(*id))
            .map(|player| player.max_troops.max(0.0))
            .sum();
        let per_force = enemy_capacity * assault.capacity_ratio / force_count as f64;
        if !per_force.is_finite() || per_force <= 0.0 {
            return;
        }
        let phase = assault.phase_index.clamp(1, CAMPAIGN_ASSAULT_PHASES);
        let phase_release_limit =
            per_force * (f64::from(phase) / f64::from(CAMPAIGN_ASSAULT_PHASES));
        let mut cycle_released_troops = assault.cycle_released_troops.clone();
        cycle_released_troops.retain(|id, _| attacker_ids.contains(id));
        let mut target_last_dispatched_wave = assault.target_last_dispatched_wave.clone();
        target_last_dispatched_wave.retain(|id, _| target_ids.contains(id));

        let mut routeable_targets = std::collections::HashSet::new();
        let mut eligible_targets = std::collections::HashSet::new();
        let mut attempted_targets = std::collections::HashSet::new();
        let mut dispatched_targets = std::collections::HashSet::new();
        let mut held_targets = std::collections::HashSet::new();

        let mut intent_index = 0u32;
        let mut focus_targets =
            std::collections::HashMap::with_capacity(assault.attacker_ids.len());
        for attacker_id in &assault.attacker_ids {
            let Some((standing_troops, attacker_border)) = self
                .state
                .player(*attacker_id)
                .filter(|player| player.alive && player.tile_count > 0)
                .map(|player| (player.troops.max(0.0), player.border_tiles.clone()))
            else {
                continue;
            };
            let remaining_phase_budget = (phase_release_limit
                - cycle_released_troops
                    .get(attacker_id)
                    .copied()
                    .unwrap_or_default())
            .max(0.0);
            let available = standing_troops.min(remaining_phase_budget);
            let mut reachable = Vec::new();
            for (target_id, tile_count, defense_capacity, target_border) in &target_snapshots {
                if assault.hold_last_tile && *target_id == assault.root_target && *tile_count <= 1 {
                    held_targets.insert(*target_id);
                    continue;
                }
                if *target_id == *attacker_id {
                    continue;
                }
                let Some(target_tile) = target_border
                    .first_one_from(self.state.tick.wrapping_add(u64::from(*attacker_id)) as u32)
                else {
                    continue;
                };
                let route = if self.has_campaign_land_front(*attacker_id, *target_id) {
                    None
                } else {
                    match crate::warp_fleet::resolve_fleet_route(
                        &self.state.map,
                        &self.water,
                        &mut self.path_scratch,
                        *attacker_id,
                        (*target_id, target_tile),
                        &attacker_border,
                        Some(target_border),
                    ) {
                        Ok(route) => Some(route),
                        Err(_) => continue,
                    }
                };
                routeable_targets.insert(*target_id);
                reachable.push(CampaignAssaultRouteCandidate {
                    target_id: *target_id,
                    target_tile,
                    route,
                    committed_troops: projected_incoming
                        .get(target_id)
                        .copied()
                        .unwrap_or_default(),
                    defense_capacity: *defense_capacity,
                    tie_rank: 0,
                });
            }
            if !available.is_finite() || available < min_attack {
                continue;
            }
            for candidate in &reachable {
                eligible_targets.insert(candidate.target_id);
            }
            if reachable.is_empty() {
                continue;
            }

            let affordable = (available / min_attack).floor() as usize;
            let reachable = prioritize_campaign_assault_targets(
                reachable,
                affordable,
                assault.wave_index,
                &target_last_dispatched_wave,
            );
            if reachable.is_empty() {
                continue;
            }
            let allocation_inputs: Vec<_> = reachable
                .iter()
                .map(|candidate| (candidate.committed_troops, candidate.defense_capacity))
                .collect();
            let shares =
                allocate_campaign_assault_shares(available, min_attack, &allocation_inputs);
            if shares.len() != reachable.len() {
                continue;
            }

            let mut remaining = available;
            let mut assigned_targets = Vec::with_capacity(reachable.len());
            let last_index = reachable.len() - 1;
            for (index, (candidate, planned_share)) in reachable.into_iter().zip(shares).enumerate()
            {
                let share = if index == last_index {
                    remaining
                } else {
                    planned_share.min(remaining)
                };
                remaining = (remaining - share).max(0.0);
                if share < min_attack {
                    continue;
                }

                let troops_before = self
                    .state
                    .player(*attacker_id)
                    .map_or(0.0, |player| player.troops);
                attempted_targets.insert(candidate.target_id);
                if let Some(route) = candidate.route {
                    self.apply_campaign_assault_fleet_with_route(
                        *attacker_id,
                        candidate.target_tile,
                        Some(share),
                        route,
                    );
                } else {
                    self.apply_campaign_assault_attack(
                        *attacker_id,
                        &crate::protocol::AttackIntent {
                            target_owner: candidate.target_id,
                            troops: Some(share),
                            target_tile: None,
                        },
                        intent_index,
                    );
                }
                intent_index = intent_index.wrapping_add(1);
                let troops_after = self
                    .state
                    .player(*attacker_id)
                    .map_or(troops_before, |player| player.troops);
                let launched = (troops_before - troops_after).max(0.0);
                if launched <= 0.0 {
                    continue;
                }
                *cycle_released_troops.entry(*attacker_id).or_default() += launched;
                target_last_dispatched_wave.insert(candidate.target_id, assault.wave_index);
                dispatched_targets.insert(candidate.target_id);
                let projected = projected_incoming.entry(candidate.target_id).or_default();
                *projected = (*projected + launched).min(f64::MAX / 4.0);
                assigned_targets.push((
                    candidate.target_id,
                    *projected / candidate.defense_capacity,
                    candidate.tie_rank,
                ));
            }
            let focus = assigned_targets.into_iter().min_by(|a, b| {
                a.1.total_cmp(&b.1)
                    .then_with(|| a.2.cmp(&b.2))
                    .then_with(|| a.0.cmp(&b.0))
            });
            if let Some((target_id, _, _)) = focus {
                focus_targets.insert(*attacker_id, target_id);
            }
        }

        for (target_id, _, _, _) in &target_snapshots {
            if dispatched_targets.contains(target_id) {
                continue;
            }
            let reason = if held_targets.contains(target_id) {
                "the final tile is held until the player chooses resistance"
            } else if !routeable_targets.contains(target_id) {
                "no legal land or sea route"
            } else if !eligible_targets.contains(target_id) {
                "every force is below its current phase minimum"
            } else if attempted_targets.contains(target_id) {
                "launch was rejected before troops left the force"
            } else {
                "deferred by the phase budget or fair target rotation"
            };
            log::debug!(
                "[CAMPAIGN_ASSAULT] wave={} phase={}/{} target={} omitted: {}; it remains eligible next phase",
                assault.wave_index,
                phase,
                CAMPAIGN_ASSAULT_PHASES,
                target_id,
                reason
            );
        }

        if let Some(active) = &mut self.campaign_assault {
            active.focus_targets = focus_targets;
            active.cycle_released_troops = cycle_released_troops;
            active.target_last_dispatched_wave = target_last_dispatched_wave;
            active.wave_index = active.wave_index.wrapping_add(1);
        }
    }

    fn run_campaign_assault_cycle(&mut self, launch_wave: bool) {
        if !self.update_campaign_assault_targets() {
            return;
        }
        self.update_campaign_assault_force_caps(true);
        if launch_wave {
            self.dispatch_campaign_assault_wave();
            self.update_campaign_assault_force_caps(false);
        }
    }

    pub(crate) fn update_campaign_assault(&mut self) {
        let Some(assault) = self.campaign_assault.as_ref() else {
            return;
        };
        if self.state.tick < assault.next_tick {
            return;
        }
        let interval = assault.interval_ticks.max(1);
        if let Some(active) = &mut self.campaign_assault {
            active.next_tick = self.state.tick.saturating_add(interval);
        }
        self.advance_campaign_assault_phase();
        self.run_campaign_assault_cycle(true);
    }

    fn clear_campaign_assault(&mut self) {
        if let Some(assault) = self.campaign_assault.take() {
            for attacker_id in assault.attacker_ids {
                self.campaign_assault_targets.remove(&attacker_id);
                self.campaign_assault_troop_caps.remove(&attacker_id);
            }
        }
    }

    fn clear_campaign_assaults_for(&mut self, player_id: PlayerId) {
        if self
            .campaign_assault
            .as_ref()
            .is_some_and(|assault| assault.root_target == player_id)
        {
            self.clear_campaign_assault();
        }
        self.campaign_assault_troop_caps.remove(&player_id);
        self.campaign_assault_targets
            .retain(|attacker_id, target_ids| {
                if *attacker_id == player_id {
                    return false;
                }
                target_ids.retain(|target_id| *target_id != player_id);
                !target_ids.is_empty()
            });
    }

    #[inline]
    pub fn add_attack(&mut self, a: AttackExecution) {
        let pos = self.attacks.partition_point(|x| x.id < a.id);
        self.attacks.insert(pos, a);
        self.ai_attack_index_dirty = true;
    }

    pub(crate) fn cache_bot_route(
        &mut self,
        player_id: PlayerId,
        target_tile: u32,
        route: crate::warp_fleet::FleetRoute,
    ) {
        self.bot_route_cache.push((player_id, target_tile, route));
    }

    pub(crate) fn take_bot_route(
        &mut self,
        player_id: PlayerId,
        target_tile: u32,
    ) -> Option<crate::warp_fleet::FleetRoute> {
        let index = self
            .bot_route_cache
            .iter()
            .position(|(pid, tile, _)| *pid == player_id && *tile == target_tile)?;
        Some(self.bot_route_cache.swap_remove(index).2)
    }

    #[inline]
    pub fn add_fleet(&mut self, f: WarpFleet) {
        let pos = self.fleets.partition_point(|x| x.id < f.id);
        self.fleets.insert(pos, f);
    }
}

mod snapshot;
mod spawn;
pub use spawn::HumanSpawn;
mod tick;
pub use tick::{AiThinkProfile, TickProfile};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{GameEvent, GameState};
    use crate::game_config::GameConfig;
    use crate::player::{Player, PlayerType};
    use crate::water_components::WaterComponents;

    #[test]
    fn campaign_building_policy_is_closed_only_for_tutorial_matches() {
        let mut custom_state = GameState::new(1, 4, 4, GameConfig::default());
        custom_state.config.tutorial = false;
        let mut custom = SowEngine::new(custom_state, WaterComponents::default());
        assert!(custom.campaign_unlocks.is_none());
        assert!(
            crate::campaign::CampaignAction::ALL
                .into_iter()
                .all(|action| custom.campaign_allows_action(action))
        );
        assert!(
            crate::game::BuildingKind::ALL
                .into_iter()
                .filter(|kind| kind.is_enabled())
                .all(|kind| custom.campaign_allows_building(kind, 1))
        );
        assert!(!custom.campaign_allows_building(crate::game::BuildingKind::SAM, 1));
        assert!(!custom.campaign_allows_building(crate::game::BuildingKind::MissileSilo, 1));
        assert!(!custom.set_campaign_unlocks(crate::campaign::CampaignUnlocks::default()));

        let mut tutorial_state = GameState::new(1, 4, 4, GameConfig::default());
        tutorial_state.config.tutorial = true;
        let mut tutorial = SowEngine::new(tutorial_state, WaterComponents::default());
        assert!(!tutorial.campaign_allows_building(crate::game::BuildingKind::City, 1));
        assert!(!tutorial.campaign_allows_action(crate::campaign::CampaignAction::TransportFleet));

        let first_grant = crate::campaign::CampaignUnlocks {
            buildings: std::collections::HashMap::from([(crate::game::BuildingKind::City, 1)]),
            actions: vec![],
        };
        assert!(tutorial.set_campaign_unlocks(first_grant));
        assert!(tutorial.campaign_allows_building(crate::game::BuildingKind::City, 1));
        assert!(!tutorial.campaign_allows_building(crate::game::BuildingKind::TradingPost, 1));

        let attempted_revoke = crate::campaign::CampaignUnlocks::default();
        assert!(!tutorial.set_campaign_unlocks(attempted_revoke));
        assert!(tutorial.campaign_allows_building(crate::game::BuildingKind::City, 1));
    }

    #[test]
    fn pre_defeat_hold_is_scoped_to_a_known_faction_and_resumes_only_that_capture() {
        let mut state = GameState::new(1, 4, 4, GameConfig::default());
        state.config.tutorial = true;
        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine
            .campaign_faction_ids
            .insert(7, "colonia_veterans".into());
        engine.set_campaign_pre_defeat_targets(&["colonia_veterans".into(), "unknown".into()]);
        assert_eq!(
            engine.campaign_pre_defeat_targets,
            std::collections::HashSet::from([7])
        );

        engine.campaign_pre_defeat_pending = Some(7);
        assert_eq!(
            engine.campaign_pre_defeat_faction_id(),
            Some("colonia_veterans")
        );
        assert!(!engine.continue_campaign_pre_defeat("tax_collectors"));
        assert_eq!(engine.campaign_pre_defeat_pending, Some(7));
        assert!(engine.continue_campaign_pre_defeat("colonia_veterans"));
        assert_eq!(engine.campaign_pre_defeat_pending, None);
        assert!(!engine.campaign_pre_defeat_targets.contains(&7));

        engine.set_campaign_pre_defeat_targets(&["colonia_veterans".into()]);
        engine.campaign_pre_defeat_pending = Some(7);
        engine.set_campaign_pre_defeat_targets(&[]);
        assert_eq!(
            engine.campaign_pre_defeat_pending, None,
            "removing the active story hold releases a stale final capture"
        );
    }

    #[test]
    fn pre_defeat_hold_resolves_on_its_own_after_the_limit() {
        let mut state = GameState::new(1, 4, 4, GameConfig::default());
        state.config.tutorial = true;
        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine
            .campaign_faction_ids
            .insert(7, "colonia_veterans".into());
        engine.set_campaign_pre_defeat_targets(&["colonia_veterans".into()]);
        engine.campaign_pre_defeat_pending = Some(7);
        engine.campaign_pre_defeat_since = 10;

        engine.state.tick = 10 + SowEngine::PRE_DEFEAT_HOLD_TICKS - 1;
        engine.release_expired_pre_defeat_hold();
        assert_eq!(engine.campaign_pre_defeat_pending, Some(7));

        engine.state.tick = 10 + SowEngine::PRE_DEFEAT_HOLD_TICKS;
        engine.release_expired_pre_defeat_hold();
        assert_eq!(engine.campaign_pre_defeat_pending, None);
        assert!(!engine.campaign_pre_defeat_targets.contains(&7));
    }

    fn assault_candidate(
        target_id: PlayerId,
        committed_troops: f64,
    ) -> CampaignAssaultRouteCandidate {
        CampaignAssaultRouteCandidate {
            target_id,
            target_tile: target_id as u32,
            route: None,
            committed_troops,
            defense_capacity: 1_000.0,
            tie_rank: 0,
        }
    }

    #[test]
    fn campaign_assault_prioritizes_low_pressure_and_rotates_equal_targets() {
        let selected = prioritize_campaign_assault_targets(
            vec![
                assault_candidate(1, 0.0),
                assault_candidate(2, 500.0),
                assault_candidate(3, 250.0),
            ],
            2,
            0,
            &std::collections::HashMap::new(),
        );
        assert_eq!(
            selected
                .iter()
                .map(|target| target.target_id)
                .collect::<Vec<_>>(),
            vec![1, 3]
        );

        let equal_targets = || {
            vec![
                assault_candidate(1, 0.0),
                assault_candidate(2, 0.0),
                assault_candidate(3, 0.0),
            ]
        };
        let rotated: Vec<_> = (0..3)
            .map(|wave| {
                prioritize_campaign_assault_targets(
                    equal_targets(),
                    1,
                    wave,
                    &std::collections::HashMap::new(),
                )
                .first()
                .unwrap()
                .target_id
            })
            .collect();
        assert_eq!(rotated, vec![1, 2, 3]);

        let mut served = std::collections::HashMap::from([(1, 7), (2, 4)]);
        let waiting = prioritize_campaign_assault_targets(equal_targets(), 1, 8, &served);
        assert_eq!(
            waiting[0].target_id, 3,
            "never-served allies get first turn"
        );
        served.insert(3, 8);
        let waiting = prioritize_campaign_assault_targets(equal_targets(), 1, 9, &served);
        assert_eq!(
            waiting[0].target_id, 2,
            "the least-recently-served ally rotates next"
        );
    }

    #[test]
    fn boudica_assault_uses_the_authored_alliance_and_east_anglia_map() {
        use crate::game::{GamePhase, GameState};
        use crate::game_config::{GameConfig, ScriptedSpawn};
        use crate::map::MapTile;
        use crate::player::Player;
        use crate::protocol::{CampaignRelation, Team};
        use crate::water_components::WaterComponents;
        use serde::Deserialize;

        #[derive(Deserialize)]
        struct BoudicaRoster {
            map: String,
            player_spawn: [u32; 2],
            factions: Vec<RosterFaction>,
        }

        #[derive(Deserialize)]
        struct RosterFaction {
            id: String,
            name: String,
            x: u32,
            y: u32,
            starting_troops: f64,
            relation: String,
            #[serde(default)]
            team: Option<String>,
            #[serde(default)]
            can_request_alliance: bool,
            #[serde(default)]
            accepts_alliance_requests: bool,
            #[serde(default)]
            can_attack_player: Option<bool>,
            #[serde(default)]
            assault_force: bool,
            #[serde(default)]
            iq: Option<u32>,
            #[serde(default)]
            leader: Option<String>,
        }

        let roster: BoudicaRoster =
            serde_json::from_slice(include_bytes!("../../../assets/campaign/boudica.json"))
                .expect("authored Boudica campaign roster");
        assert_eq!(roster.map, "eastanglia");
        let map = crate::map_file::parse(include_bytes!("../../../assets/maps/eastanglia/map.bin"))
            .expect("packaged East Anglia terrain");

        let selected = [
            "trinovantes",
            "roman_outpost",
            "legio_ii_augusta",
            "legio_xiv_gemina",
            "legio_xx_valeria",
            "suetonius_paulinus",
            "suetonius_auxilia",
        ];
        let assault_factions = [
            "legio_xiv_gemina",
            "legio_xx_valeria",
            "suetonius_paulinus",
            "suetonius_auxilia",
        ];
        let mut config = GameConfig::default();
        config.map_width = map.width;
        config.map_height = map.height;
        config.tick_rate_ms = 100.0;
        config.attack_cost_neutral = 1.0;
        config.scripted_spawns = roster
            .factions
            .into_iter()
            .filter(|faction| selected.contains(&faction.id.as_str()))
            .map(|faction| ScriptedSpawn {
                name: faction.name,
                x: faction.x,
                y: faction.y,
                color: [0.8, 0.2, 0.2],
                team: match faction.team.as_deref() {
                    Some("Red") => Some(Team::RED),
                    Some("Blue") => Some(Team::BLUE),
                    _ => None,
                },
                leader: faction
                    .leader
                    .as_deref()
                    .and_then(sow_data::commerce::leader_from_id)
                    .unwrap_or_default(),
                troops: Some(faction.starting_troops),
                iq: faction.iq,
                campaign_avatar: None,
                campaign_support_interval_seconds: None,
                campaign_gold_loot_bonus: None,
                campaign_gold_loot_override: None,
                campaign_alliance_group: None,
                campaign_relation: Some(match faction.relation.as_str() {
                    "allied" => CampaignRelation::Allied,
                    "enemy" => CampaignRelation::Enemy,
                    _ => CampaignRelation::Neutral,
                }),
                campaign_faction_id: Some(faction.id),
                campaign_can_request_alliance: Some(faction.can_request_alliance),
                campaign_can_attack_player: faction.can_attack_player,
                campaign_assault_force: faction.assault_force,
                campaign_hold_structures_until_contact: false,
                campaign_accepts_alliance_requests: faction.accepts_alliance_requests,
                player_type: None,
                campaign_troop_loot_bonus: None,
                prebuilt_buildings: Vec::new(),
            })
            .collect();
        assert_eq!(config.scripted_spawns.len(), selected.len());

        let mut state = GameState::new(20261009, map.width, map.height, config.clone());
        state.phase = GamePhase::Playing;
        state.map.terrain = map.terrain.into_iter().map(MapTile::from_byte).collect();
        let boudica = Player::new_human(1, "Boudica".into(), [0.2, 0.5, 1.0], &config);
        state.spawn_player(boudica, roster.player_spawn[0], roster.player_spawn[1]);
        let water = WaterComponents::compute(&state.map, |_| {});
        let mut engine = SowEngine::new(state, water);
        engine.spawn_scripted();

        let faction_id = |name: &str| {
            *engine
                .campaign_faction_ids
                .iter()
                .find_map(|(id, faction)| (faction == name).then_some(id))
                .expect("campaign faction spawned")
        };
        let trinovantes = faction_id("trinovantes");
        let roman_forces: Vec<_> = assault_factions.iter().map(|id| faction_id(id)).collect();
        assert_eq!(roman_forces.len(), 4);
        for id in ["roman_outpost", "legio_ii_augusta", "legio_xiv_gemina"] {
            assert_eq!(
                engine.campaign_can_attack_player.get(&faction_id(id)),
                Some(&false)
            );
        }
        let legio_ii = faction_id("legio_ii_augusta");
        assert!(engine.set_campaign_attack_permission("legio_ii_augusta", true));
        assert_eq!(
            engine.campaign_can_attack_player.get(&legio_ii),
            Some(&true)
        );
        assert_eq!(
            engine.campaign_relations.get(&legio_ii),
            Some(&CampaignRelation::Enemy)
        );
        // Trinovantes start neutral: the story teaches the player to request the alliance.
        assert_eq!(
            engine.campaign_relations.get(&trinovantes),
            Some(&CampaignRelation::Neutral)
        );
        assert!(
            !engine
                .state
                .player(1)
                .unwrap()
                .alliances
                .contains(&trinovantes)
        );
        assert!(
            !engine
                .state
                .player(trinovantes)
                .unwrap()
                .alliances
                .contains(&1)
        );
        // The tutorial request: Boudica proposes, Trinovantes accepts. The rest of this test runs on the allied state.
        engine.apply_stamped_intent(
            &crate::protocol::StampedIntent {
                player_id: 1,
                intent: crate::protocol::GameplayIntent::ProposeAlliance {
                    target_player: trinovantes,
                },
            },
            0,
        );
        assert!(engine.has_alliance_proposal(1, trinovantes));
        engine.apply_stamped_intent(
            &crate::protocol::StampedIntent {
                player_id: trinovantes,
                intent: crate::protocol::GameplayIntent::AcceptAlliance { target_player: 1 },
            },
            1,
        );
        assert_eq!(
            engine.campaign_relations.get(&trinovantes),
            Some(&CampaignRelation::Allied)
        );
        assert!(
            engine
                .state
                .player(1)
                .unwrap()
                .alliances
                .contains(&trinovantes)
        );
        assert!(
            engine
                .state
                .player(trinovantes)
                .unwrap()
                .alliances
                .contains(&1)
        );

        assert!(!engine.campaign_faction_emote(
            "missing_faction",
            Some(crate::emote::EmoteKind::Greet),
            false
        ));
        assert!(engine.campaign_faction_emote(
            "trinovantes",
            Some(crate::emote::EmoteKind::Greet),
            false
        ));
        assert_eq!(
            engine
                .state
                .player(trinovantes)
                .unwrap()
                .active_emote
                .map(|emote| emote.kind),
            Some(crate::emote::EmoteKind::Greet)
        );
        assert!(
            engine
                .state
                .player(trinovantes)
                .unwrap()
                .active_emote
                .is_some_and(|emote| emote.scripted)
        );
        assert!(engine.campaign_faction_emote("trinovantes", None, false));
        assert!(
            engine
                .state
                .player(trinovantes)
                .unwrap()
                .active_emote
                .is_none()
        );

        assert!(!engine.halt_campaign_faction("missing_faction"));
        engine.campaign_support_next_tick.insert(trinovantes, 100);
        assert!(engine.halt_campaign_faction("trinovantes"));
        assert!(engine.campaign_halted_ids.contains(&trinovantes));
        assert!(!engine.campaign_support_next_tick.contains_key(&trinovantes));
        assert_eq!(
            engine.campaign_assault_force_ids,
            roman_forces.iter().copied().collect()
        );
        assert_eq!(
            engine.activate_campaign_assault(Team::RED, 1, false, true, Some((2.0, 3)), false,),
            4
        );
        let targets = &engine.campaign_assault.as_ref().unwrap().target_ids;
        assert_eq!(targets, &vec![1, trinovantes]);
        let routes: Vec<_> = roman_forces
            .iter()
            .map(|attacker_id| {
                let attacker = engine.state.player(*attacker_id).unwrap();
                if engine.has_campaign_land_front(*attacker_id, trinovantes) {
                    return (*attacker_id, "land front".to_string());
                }
                let target = engine.state.player(trinovantes).unwrap();
                let tile = target.border_tiles.first_one_from(0).unwrap();
                let route = crate::warp_fleet::resolve_fleet_route(
                    &engine.state.map,
                    &engine.water,
                    &mut engine.path_scratch,
                    *attacker_id,
                    (trinovantes, tile),
                    &attacker.border_tiles,
                    Some(&target.border_tiles),
                );
                (
                    *attacker_id,
                    route.map_or_else(|error| error.to_string(), |_| "sea route".into()),
                )
            })
            .collect();
        let has_route = routes
            .iter()
            .any(|(_, route)| route == "land front" || route == "sea route");
        let dispatched = engine
            .attacks
            .iter()
            .any(|attack| attack.target_owner == trinovantes)
            || engine
                .fleets
                .iter()
                .any(|fleet| fleet.target_owner == trinovantes);
        assert_eq!(
            dispatched, has_route,
            "the authored ally must be hit whenever a launch route exists; routes={routes:?}"
        );
    }

    #[test]
    fn campaign_assault_pressure_counts_attacks_and_fleets_but_not_retreats() {
        let attackers = std::collections::HashSet::from([1]);
        let targets = std::collections::HashSet::from([8, 9]);
        let incoming = aggregate_campaign_assault_incoming(
            &attackers,
            &targets,
            [
                (1, 8, 250.0, false),
                (1, 8, 500.0, true),
                (1, 9, 300.0, false),
                (2, 8, 900.0, false),
            ],
        );

        assert_eq!(incoming.get(&8), Some(&250.0));
        assert_eq!(incoming.get(&9), Some(&300.0));
    }

    #[test]
    fn campaign_assault_shares_equalize_projected_defense_pressure() {
        let shares =
            allocate_campaign_assault_shares(500.0, 100.0, &[(100.0, 1_000.0), (300.0, 1_000.0)]);

        assert_eq!(shares.len(), 2);
        assert!((shares[0] - 350.0).abs() < 0.01);
        assert!((shares[1] - 150.0).abs() < 0.01);
        assert!(((100.0 + shares[0]) / 1_000.0 - (300.0 + shares[1]) / 1_000.0).abs() < 0.0001);
    }

    #[test]
    fn campaign_assault_shares_weight_targets_by_defense_capacity() {
        let shares =
            allocate_campaign_assault_shares(1_000.0, 100.0, &[(0.0, 1_000.0), (0.0, 500.0)]);

        assert_eq!(shares.len(), 2);
        assert!((shares.iter().sum::<f64>() - 1_000.0).abs() < 0.01);
        assert!((shares[0] / 1_000.0 - shares[1] / 500.0).abs() < 0.0001);
    }

    #[test]
    fn elimination_bounty_is_the_victims_gold_plus_campaign_loot() {
        let reward = |victim_gold: f64, loot_bonus: Option<u32>, loot_override: Option<u32>| {
            let config = GameConfig::default();
            let mut state = GameState::new(1, 4, 4, config.clone());
            let mut human = Player::new_human(1, "Boudica".into(), [1.0; 3], &config);
            human.gold = 100.0;
            let received_before = human.gold_received;
            state.register_player(human);
            let mut victim = Player::new_human(2, "Outpost".into(), [0.5; 3], &config);
            victim.player_type = PlayerType::Bot;
            victim.gold = victim_gold;
            state.register_player(victim);
            let mut engine = SowEngine::new(state, WaterComponents::default());
            if let Some(bonus) = loot_bonus {
                engine.campaign_gold_loot_bonus.insert(2, bonus);
            }
            if let Some(override_gold) = loot_override {
                engine.campaign_gold_loot_override.insert(2, override_gold);
            }
            engine.eliminate_player(2, 1, 0, 0, false);
            let killer = engine.state.player(1).unwrap();
            assert_eq!(engine.state.player(2).unwrap().gold, 0.0);
            killer.gold_received - received_before
        };

        assert_eq!(reward(0.0, None, None), 0.0);
        assert_eq!(reward(1_234.5, None, None), 1_234.5);
        assert_eq!(reward(300.0, Some(125), None), 425.0);
        assert_eq!(reward(300.0, Some(125), Some(200)), 200.0);
    }

    #[test]
    fn elimination_gold_splits_in_proportion_to_tiles_taken() {
        let config = GameConfig::default();
        let mut state = GameState::new(1, 4, 4, config.clone());
        for id in 1..=5 {
            let mut player = Player::new_human(id, format!("Player {id}"), [1.0; 3], &config);
            player.gold = 0.0;
            state.register_player(player);
        }
        state.player_mut(1).unwrap().tile_conquests.insert(4, 5);
        state.player_mut(2).unwrap().tile_conquests.insert(4, 1);
        state.player_mut(3).unwrap().tile_conquests.insert(4, 1);
        state.player_mut(4).unwrap().gold = 70.0;
        state.player_mut(5).unwrap().alive = false;
        state
            .player_mut(5)
            .unwrap()
            .tile_conquests
            .insert(4, 10_000);
        let mut engine = SowEngine::new(state, WaterComponents::default());

        engine.eliminate_player(4, 1, 0, 0, false);

        let gold = |id| engine.state.player(id).unwrap().gold;
        assert_eq!(
            (gold(1), gold(2), gold(3), gold(4), gold(5)),
            (50.0, 10.0, 10.0, 0.0, 0.0)
        );
        assert!(matches!(
            engine.state.events.last(),
            Some(GameEvent::PlayerEliminated {
                gold_bounty: 50,
                assists,
                ..
            }) if assists == &vec![(2, 10), (3, 10)]
        ));
    }

    fn all_land_state(seed: u64, map_name: &str) -> GameState {
        let config = GameConfig {
            map_name: map_name.to_string(),
            map_width: 1000,
            map_height: 800,
            ..Default::default()
        };
        let mut state = GameState::new(seed, 1000, 800, config);
        for t in &mut state.map.terrain {
            *t = crate::map::MapTile::from_byte(0b1000_0000);
        }
        state
    }

    #[test]
    fn test_spawn_ai_nations() {
        let mut engine = SowEngine::new(all_land_state(42, "pangaea"), WaterComponents::default());
        engine.spawn_ai(0, 0);
        assert_eq!(engine.state.players.len(), 0);

        let mut engine = SowEngine::new(all_land_state(42, "pangaea"), WaterComponents::default());
        engine.spawn_ai(3, 0);
        assert_eq!(engine.state.players.len(), 3);
        for player in &engine.state.players {
            assert_eq!(player.player_type, PlayerType::Nation);
            assert_eq!(player.name, player.leader.display_name());
            assert!(!engine.campaign_avatars.contains_key(&player.id));
        }
    }

    fn exercise_roster_on_map(bytes: &[u8], map_name: &str) -> Vec<(String, (u32, u32))> {
        use crate::map_file::{MapRosterEntry, MapRosterPreset, MapRosterRole};

        let mut map = crate::map_file::parse(bytes).unwrap();
        let picks: Vec<_> = crate::geo_entities::bots(crate::geo_entities::Role::Nation)
            .take(2)
            .map(|character| (character, MapRosterRole::Nation))
            .chain(
                crate::geo_entities::bots(crate::geo_entities::Role::Tribe)
                    .take(2)
                    .map(|character| (character, MapRosterRole::Tribe)),
            )
            .collect();
        let mut positions: Vec<(u32, u32)> = Vec::new();
        'tiles: for y in (0..map.height).step_by(13) {
            for x in (0..map.width).step_by(13) {
                let tile = (y * map.width + x) as usize;
                if crate::map::MapTile::from_byte(map.terrain[tile]).is_land() {
                    positions.push((x, y));
                    if positions.len() == picks.len() {
                        break 'tiles;
                    }
                }
            }
        }
        assert_eq!(
            positions.len(),
            picks.len(),
            "{map_name} needs spaced land tiles"
        );
        let entries: Vec<_> = picks
            .iter()
            .zip(&positions)
            .map(|((character, role), &(x, y))| MapRosterEntry {
                entity_id: character.id.clone(),
                role: *role,
                x,
                y,
                legacy_anchor: None,
            })
            .collect();

        let original_anchors = map.spawns.clone();
        map.default_roster = Some("historical".into());
        map.rosters = vec![MapRosterPreset {
            id: "historical".into(),
            name: "Historical".into(),
            entries: entries.clone(),
        }];
        crate::map_file::validate_rosters(&map, true).unwrap();
        let map_bytes = crate::map_file::encode(&map);
        assert_eq!(
            crate::map_file::parse(&map_bytes).unwrap().spawns,
            original_anchors
        );

        let config = GameConfig {
            map_name: map_name.into(),
            map_width: map.width,
            map_height: map.height,
            map_roster_preset: Some("historical".into()),
            nation_count: 2,
            bot_count: 2,
            ..Default::default()
        };
        let engine = initialize_match_engine(
            config,
            0x51_16_2026,
            &map_bytes,
            Vec::new(),
            Vec::new(),
            None,
            Vec::new(),
            map.num_land_tiles,
        );
        assert_eq!(engine.state.players.len(), 4, "{map_name}");
        let mut spawned = Vec::new();
        for player in &engine.state.players {
            let character = crate::geo_entities::by_name(&player.name).expect("catalog character");
            let placed = entries
                .iter()
                .find(|entry| entry.entity_id == character.id)
                .unwrap();
            assert_eq!(
                engine.state.map.owner_id(placed.x, placed.y),
                player.id,
                "{map_name}: {} must start at its authored tile",
                player.name
            );
            assert_eq!(
                player.player_type == crate::player::PlayerType::Bot,
                placed.role == MapRosterRole::Tribe
            );
            spawned.push((player.name.clone(), (placed.x, placed.y)));
        }
        spawned
    }

    #[test]
    fn world_and_regional_map_bins_spawn_map_roster_entries() {
        let world = exercise_roster_on_map(
            include_bytes!("../../../assets/maps/world/map.bin"),
            "world",
        );
        let europe = exercise_roster_on_map(
            include_bytes!("../../../assets/maps/europe/map.bin"),
            "europe",
        );
        assert_eq!(world.len(), 4);
        assert_eq!(europe.len(), 4);
    }

    #[test]
    fn map_roster_selection_is_seeded_unique_and_uses_saved_tiles() {
        fn run(seed: u64) -> Vec<(String, (u32, u32))> {
            let entry = |id: &str, role, x| crate::map_file::MapRosterEntry {
                entity_id: id.into(),
                role,
                x,
                y: 15,
                legacy_anchor: None,
            };
            use crate::map_file::MapRosterRole::{Nation, Tribe};
            let preset = crate::map_file::MapRosterPreset {
                id: "historical".into(),
                name: "Historical".into(),
                entries: vec![
                    entry("nation_amanitore", Nation, 15),
                    entry("nation_sundiata_keita", Nation, 45),
                    entry("nation_amanirenas", Nation, 75),
                    entry("tribe_cherusci", Tribe, 115),
                    entry("tribe_marcomanni", Tribe, 145),
                    entry("tribe_suebi", Tribe, 175),
                ],
            };
            let width = 220;
            let height = 100;
            let config = GameConfig {
                map_name: "world".into(),
                map_width: width,
                map_height: height,
                map_roster_preset: Some("historical".into()),
                nation_count: 4,
                bot_count: 2,
                ..Default::default()
            };
            let map = crate::map_file::MapFile {
                display_name: "World test".into(),
                width,
                height,
                num_land_tiles: width * height,
                spawns: Vec::new(),
                geo_bounds: None,
                default_roster: Some("historical".into()),
                rosters: vec![preset.clone()],
                terrain: vec![0x80; (width * height) as usize],
                bake: None,
            };
            let map_bytes = crate::map_file::encode(&map);
            let engine = initialize_match_engine(
                config,
                seed,
                &map_bytes,
                Vec::new(),
                Vec::new(),
                None,
                Vec::new(),
                width * height,
            );
            assert_eq!(engine.state.players.len(), 6);
            let names: std::collections::HashSet<_> = engine
                .state
                .players
                .iter()
                .map(|player| player.name.as_str())
                .collect();
            assert_eq!(names.len(), 6, "bots must not repeat");
            engine
                .state
                .players
                .iter()
                .map(|player| {
                    let character = crate::geo_entities::by_name(&player.name).unwrap();
                    let position = match preset
                        .entries
                        .iter()
                        .find(|entry| entry.entity_id == character.id)
                    {
                        Some(placed) => {
                            assert_eq!(engine.state.map.owner_id(placed.x, placed.y), player.id);
                            (placed.x, placed.y)
                        }
                        // The fourth nation is not in the roster: it spreads like any bot.
                        None => {
                            assert_eq!(player.player_type, crate::player::PlayerType::Nation);
                            (u32::MAX, u32::MAX)
                        }
                    };
                    (player.name.clone(), position)
                })
                .collect()
        }

        assert_eq!(run(1234), run(1234));
    }

    #[test]
    fn test_ai_ids_follow_a_256_player_human_roster() {
        use crate::player::{Player, PlayerType};

        let config = GameConfig {
            map_name: crate::maps::DEFAULT_MAP_KEY.to_string(),
            map_width: 1000,
            map_height: 800,
            ..Default::default()
        };
        let mut state = GameState::new(42, 1000, 800, config.clone());
        for tile in &mut state.map.terrain {
            *tile = crate::map::MapTile::from_byte(0b1000_0000);
        }
        for id in 1..=256u16 {
            state.register_player(Player::new_human(
                id,
                format!("Human{id}"),
                [1.0, 1.0, 1.0],
                &config,
            ));
        }

        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine.spawn_ai(2, 2);

        let ids: std::collections::HashSet<u16> = engine
            .state
            .players
            .iter()
            .map(|player| player.id)
            .collect();
        assert_eq!(ids.len(), 260);
        assert!(
            engine.state.players[256..]
                .iter()
                .all(|player| player.id > 256)
        );
        assert!(
            engine.state.players[256..]
                .iter()
                .any(|player| player.player_type == PlayerType::Nation)
        );
        assert_eq!(engine.state.player(256).map(|player| player.id), Some(256));
    }

    /// Regression: nations must NEVER carry a team in "Teams" mode (teams are
    /// human-only), and must be Blue in "Coop". The old code force-
    /// assigned Red/Blue to nations alternating by index — that bug must not
    /// return.
    #[test]
    fn test_nation_team_assignment_per_mode() {
        use crate::player::PlayerType;

        fn spawn_nations(mode: &str) -> Vec<crate::player::Player> {
            let config = GameConfig {
                map_name: crate::maps::DEFAULT_MAP_KEY.to_string(),
                map_width: 1000,
                map_height: 800,
                game_mode: mode.to_string(),
                ..Default::default()
            };
            let mut state = GameState::new(7, 1000, 800, config);
            for t in &mut state.map.terrain {
                *t = crate::map::MapTile::from_byte(0b1000_0000);
            }
            let mut engine = SowEngine::new(state, WaterComponents::default());
            engine.spawn_ai(4, 0);
            engine
                .state
                .players
                .iter()
                .filter(|p| p.player_type == PlayerType::Nation)
                .cloned()
                .collect()
        }

        // FFA: no teams anywhere.
        for p in spawn_nations("FFA") {
            assert!(
                p.team.is_none(),
                "FFA nation {} has a team {:?}",
                p.id,
                p.team
            );
        }
        // Teams: nations are wild (human-only teams).
        for p in spawn_nations("Teams") {
            assert!(
                p.team.is_none(),
                "Teams nation {} has a team {:?}",
                p.id,
                p.team
            );
        }
        // Co-op: every nation is Blue.
        for p in spawn_nations("Coop") {
            assert_eq!(
                p.team,
                Some(crate::protocol::Team::BLUE),
                "Co-op nation {} wrong team {:?}",
                p.id,
                p.team
            );
        }
    }

    /// All-land 1000x800 state with the (approx) europe bbox stamped.
    fn geo_test_state(seed: u64) -> GameState {
        let mut state = all_land_state(seed, "europe_test");
        state.geo_bounds = Some(crate::map_file::GeoBounds::from_degrees(
            -25.47, 29.00, 47.75, 72.56,
        ));
        state
    }

    fn spawn_centroid(player: &crate::player::Player) -> (u32, u32) {
        let tiles = (player.tile_count as u64).max(1);
        ((player.sum_x / tiles) as u32, (player.sum_y / tiles) as u32)
    }

    #[test]
    fn world_bots_fill_every_continent_including_empty_history_regions() {
        let map =
            crate::map_file::parse(include_bytes!("../../../assets/maps/world/map.bin")).unwrap();
        let bounds = map.geo_bounds.expect("world map has geography");
        let roster = (GameConfig::max_nation_bots() + GameConfig::max_tribe_bots()) as usize;
        let config = GameConfig {
            map_name: "world".into(),
            map_width: map.width,
            map_height: map.height,
            nation_count: GameConfig::max_nation_bots(),
            bot_count: GameConfig::max_tribe_bots(),
            ..Default::default()
        };
        let engine = initialize_match_engine(
            config,
            77,
            include_bytes!("../../../assets/maps/world/map.bin"),
            Vec::new(),
            Vec::new(),
            None,
            Vec::new(),
            map.num_land_tiles,
        );
        assert_eq!(engine.state.players.len(), roster);
        let homes: Vec<(f64, f64)> = engine
            .state
            .players
            .iter()
            .map(|player| {
                let (x, y) = spawn_centroid(player);
                bounds.unproject(x, y, map.width, map.height)
            })
            .collect();
        let count = |lat: (f64, f64), lon: (f64, f64)| {
            homes
                .iter()
                .filter(|(la, lo)| (lat.0..lat.1).contains(la) && (lon.0..lon.1).contains(lo))
                .count()
        };
        assert!(count((55.0, 75.0), (60.0, 180.0)) >= 5, "Siberia is empty");
        assert!(
            count((-40.0, -12.0), (113.0, 154.0)) >= 3,
            "Australia is empty"
        );
        assert!(count((15.0, 30.0), (-10.0, 30.0)) >= 3, "Sahara is empty");
        let identities: std::collections::HashSet<_> = engine
            .state
            .players
            .iter()
            .map(|player| (format!("{:?}", player.player_type), &player.name))
            .collect();
        assert_eq!(
            identities.len(),
            roster,
            "bots must never repeat a character"
        );
    }

    #[test]
    fn closest_character_is_a_free_bot() {
        let engine = SowEngine::new(geo_test_state(5), WaterComponents::default());
        let bounds = engine.state.geo_bounds.unwrap();
        // Boudica's home (Norfolk) projected onto the test map.
        let norfolk = bounds.project(52.63, 1.0, 1000, 800).unwrap();
        let tribe = crate::geo_entities::Role::Tribe;
        let mut rng = wyrand::WyRand::new(1);
        let none = std::collections::HashSet::new();
        let closest = |used: &_, rng: &mut _| {
            engine
                .closest_free_character(tribe, norfolk, used, rng)
                .map(|character| character.id.as_str())
        };
        let nearest = closest(&none, &mut rng).expect("a free tribe");
        assert!(crate::geo_entities::bots(tribe).any(|bot| bot.id == nearest));
        assert_ne!(nearest, "boudica", "a playable hero is never a bot");
        let all: std::collections::HashSet<&'static str> = crate::geo_entities::bots(tribe)
            .map(|character| character.id.as_str())
            .collect();
        assert_eq!(
            closest(&all, &mut rng),
            None,
            "two bots never share a character"
        );
    }

    #[test]
    fn bot_count_beyond_the_catalog_stops_instead_of_inventing_names() {
        let tribes = crate::geo_entities::bots(crate::geo_entities::Role::Tribe).count();
        let mut engine = SowEngine::new(all_land_state(9, "pangaea"), WaterComponents::default());
        engine.spawn_ai(0, tribes as u32 + 5);
        assert_eq!(engine.state.players.len(), tribes);
        let mut seen = std::collections::HashSet::new();
        for player in &engine.state.players {
            assert!(
                seen.insert(player.name.clone()),
                "duplicate {}",
                player.name
            );
            assert!(crate::geo_entities::by_name(&player.name).is_some());
        }
    }

    #[test]
    fn test_spawn_ai_geo_deterministic() {
        let spawns = |seed: u64| {
            let mut engine = SowEngine::new(geo_test_state(seed), WaterComponents::default());
            engine.spawn_ai(15, 25);
            engine
                .state
                .players
                .iter()
                .map(|p| {
                    (
                        p.name.clone(),
                        p.sum_x,
                        p.sum_y,
                        engine.campaign_avatars.get(&p.id).cloned(),
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            spawns(1234),
            spawns(1234),
            "same seed must give same spawns"
        );
        assert_ne!(spawns(1234), spawns(5678), "different seed should differ");
    }

    #[test]
    fn test_team_map_control_winner() {
        use crate::protocol::Team;

        let config = GameConfig {
            game_mode: "Teams".to_string(),
            map_control_win_percentage: 0.50,
            ..Default::default()
        };
        let mut state = GameState::new(42, 10, 10, config);
        for t in &mut state.map.terrain {
            *t = crate::map::MapTile::from_byte(0b1000_0000);
        }
        state.total_land_tiles = 100;

        let mut red =
            crate::player::Player::new_human(1, "Red".into(), [1.0, 0.2, 0.2], &state.config);
        red.team = Some(Team::RED);
        red.tile_count = 55;
        red.alive = true;

        let mut blue =
            crate::player::Player::new_human(2, "Blue".into(), [0.2, 0.5, 1.0], &state.config);
        blue.team = Some(Team::BLUE);
        blue.tile_count = 10;
        blue.alive = true;

        state.register_player(red);
        state.register_player(blue);

        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine.check_team_winner(50);

        assert_eq!(engine.state.winning_team, Some(Team::RED));
        assert_eq!(engine.state.winner, Some(1));
    }
}

mod checkpoint;
