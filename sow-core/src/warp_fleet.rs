//! Transport ship execution as `WarpFleet` (water path + landing).
//!
//! The launch decision is gated by [`WaterComponents`]: a boat is only viable when
//! the sender owns a shoreline tile on the **same connected water body** as the
//! target's shoreline. Uses connected-component queries to handle lakes, rivers,
//! and disjoint oceans instead of relying on an arbitrary Manhattan radius.

use std::fmt;

use crate::map::{GameMap, TerrainType};
use crate::pathfinding::WaterPathfinderScratch;
use crate::water_components::WaterComponents;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WarshipMode {
    Patrolling,
    Retreating,
    Docked,
    Holding,
}

/// Authoritative warship lifecycle state. `troops` remains health for warships,
/// while it continues to mean transported troops for transports.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WarshipState {
    /// Active Port building that owns this ship's patrol assignment.
    #[serde(default)]
    pub home_port_id: Option<u64>,
    pub patrol_tile: u32,
    pub patrol_target: Option<u32>,
    pub target_fleet: Option<u64>,
    pub mode: WarshipMode,
    pub retreat_port_id: Option<u64>,
    pub reload_ticks: u32,
    pub veterancy: u8,
    /// 250 points per rank; transport kills grant 25, trade captures grant 10.
    pub veterancy_progress: u16,
    pub manual_order_tick: u64,
    pub docked_ticks: u32,
    pub patrol_cycle: u32,
    /// Owner's highest active City level; sets this ship's speed and firing range
    /// (0 counts as 1). Name kept as `port_level` for snapshot compatibility.
    #[serde(default)]
    pub port_level: u8,
}

impl WarshipState {
    pub fn new(patrol_tile: u32) -> Self {
        Self {
            home_port_id: None,
            patrol_tile,
            patrol_target: None,
            target_fleet: None,
            mode: WarshipMode::Patrolling,
            retreat_port_id: None,
            reload_ticks: 0,
            veterancy: 0,
            veterancy_progress: 0,
            manual_order_tick: 0,
            docked_ticks: 0,
            patrol_cycle: 0,
            port_level: 1,
        }
    }

    fn port_level_index(&self) -> usize {
        usize::from(self.port_level.clamp(1, 8) - 1)
    }

    /// Euclidean tiles from which this warship fires.
    pub fn attack_range(&self) -> u32 {
        WARSHIP_ATTACK_RANGE_BY_PORT_LEVEL[self.port_level_index()]
    }

    /// Share of the full warship speed this ship sails at.
    pub fn speed_share(&self) -> f64 {
        WARSHIP_SPEED_SHARE_BY_PORT_LEVEL[self.port_level_index()]
    }

    pub fn max_health(&self) -> f64 {
        1_000.0 * (1.0 + f64::from(self.veterancy) * 0.2)
    }

    pub fn record_progress(&mut self, points: u16) {
        if self.veterancy >= 3 {
            return;
        }
        self.veterancy_progress = self.veterancy_progress.saturating_add(points);
        while self.veterancy_progress >= 250 && self.veterancy < 3 {
            self.veterancy_progress -= 250;
            self.veterancy += 1;
        }
        if self.veterancy >= 3 {
            self.veterancy_progress = 0;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarshipLaunchError {
    InvalidTile,
    TargetNotWater,
    NoPort,
    NoConnectedPort,
    NoWaterPath,
}

/// Resolves one shared port-to-patrol route for UI preflight and authoritative launch.
pub fn resolve_warship_route(
    map: &GameMap,
    water: &WaterComponents,
    path_scratch: &mut WaterPathfinderScratch,
    buildings: &[crate::building::Building],
    owner_id: u16,
    target_tile: u32,
) -> Result<WarshipRoute, WarshipLaunchError> {
    let area = map.width.saturating_mul(map.height);
    if map.width == 0 || target_tile >= area {
        return Err(WarshipLaunchError::InvalidTile);
    }
    if !map.terrain[target_tile as usize].is_water() {
        return Err(WarshipLaunchError::TargetNotWater);
    }
    let component = water.component_of(target_tile);
    if component == 0 {
        return Err(WarshipLaunchError::NoConnectedPort);
    }

    let mut sources = Vec::new();
    let mut has_ready_port = false;
    for port in buildings.iter().filter(|building| {
        building.owner_id == owner_id
            && building.kind == crate::game::BuildingKind::Port
            && building.active_level() >= 1
    }) {
        has_ready_port = true;
        let mut port_sources = Vec::new();
        crate::building::for_each_structure_coastal_water_tile(
            map,
            crate::game::BuildingKind::Port,
            port.tile_idx,
            |tile| {
                if water.component_of(tile) == component {
                    port_sources.push((tile, port.id, port.tile_idx));
                }
            },
        );
        port_sources.sort_unstable();
        port_sources.dedup();
        sources.extend(port_sources);
    }
    if !has_ready_port {
        return Err(WarshipLaunchError::NoPort);
    }
    if sources.is_empty() {
        return Err(WarshipLaunchError::NoConnectedPort);
    }
    sources.sort_unstable_by_key(|&(shore, port_id, _)| {
        let (sx, sy) = (shore % map.width, shore / map.width);
        let (tx, ty) = (target_tile % map.width, target_tile / map.width);
        (sx.abs_diff(tx) + sy.abs_diff(ty), port_id, shore)
    });
    let shore_tiles: Vec<_> = sources.iter().map(|&(shore, _, _)| shore).collect();
    let path = path_scratch
        .astar
        .find_path(map, &shore_tiles, target_tile)
        .ok_or(WarshipLaunchError::NoWaterPath)?;
    let src_tile = *path.first().ok_or(WarshipLaunchError::NoWaterPath)?;
    let port_id = sources
        .iter()
        .find_map(|&(shore, port_id, _)| (shore == src_tile).then_some(port_id))
        .ok_or(WarshipLaunchError::NoWaterPath)?;
    Ok(WarshipRoute {
        port_id,
        src_tile,
        landing_tile: target_tile,
        path,
    })
}

/// Picks a deterministic water tile adjacent to the Port tile
/// for launching a newly constructed Warship.
pub fn coastal_warship_spawn_tile(
    map: &GameMap,
    water: &WaterComponents,
    port_tile: u32,
) -> Option<u32> {
    if map.width == 0 || port_tile >= map.width.saturating_mul(map.height) {
        return None;
    }
    let cx = port_tile % map.width;
    let cy = port_tile / map.width;
    let mut best_connected: Option<(u32, u32)> = None;
    let mut best_any: Option<(u32, u32)> = None;
    crate::building::for_each_structure_coastal_water_tile(
        map,
        crate::game::BuildingKind::Port,
        port_tile,
        |tile| {
            let tx = tile % map.width;
            let ty = tile / map.width;
            let key = (tx.abs_diff(cx) + ty.abs_diff(cy), tile);
            if best_any.is_none_or(|cur| key < cur) {
                best_any = Some(key);
            }
            if water.component_of(tile) != 0 && best_connected.is_none_or(|cur| key < cur) {
                best_connected = Some(key);
            }
        },
    );
    best_connected.or(best_any).map(|(_, tile)| tile)
}

/// Resolved route from an active Port building to a warship's initial patrol tile.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WarshipRoute {
    pub port_id: u64,
    pub src_tile: u32,
    pub landing_tile: u32,
    pub path: Vec<u32>,
}

/// Resolved water-only route for a transport launch (spawn shore → landing shore).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FleetRoute {
    pub src_tile: u32,
    pub landing_tile: u32,
    pub path: Vec<u32>,
}

/// Typed failure for fleet routing (client preflight + sim must share this).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FleetLaunchError {
    /// `target_tile` out of map bounds.
    InvalidTile,
    /// `target_owner == player_id`.
    SelfTarget,
    /// Launcher has no shoreline on any water component.
    NoWaterAccess,
    /// Enemy/neutral target requires a player row that is missing.
    TargetPlayerNotFound { target_owner: u16 },
    /// No landing shoreline reachable on shared water components.
    NoLandingShore,
    /// No owned launch shore on the landing tile's water component.
    NoLaunchShore { component: u32 },
    /// Water A* found no path between `src_tile` and `landing_tile`.
    NoWaterPath,
}

impl fmt::Display for FleetLaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FleetLaunchError::InvalidTile => write!(f, "invalid target tile"),
            FleetLaunchError::SelfTarget => write!(f, "cannot boat to own tile"),
            FleetLaunchError::NoWaterAccess => write!(f, "no shoreline water access"),
            FleetLaunchError::TargetPlayerNotFound { target_owner } => {
                write!(f, "target player {target_owner} not found")
            }
            FleetLaunchError::NoLandingShore => {
                write!(f, "no landing shore on shared water body")
            }
            FleetLaunchError::NoLaunchShore { component } => {
                write!(f, "no launch shore on water component {component}")
            }
            FleetLaunchError::NoWaterPath => write!(f, "no water path to landing"),
        }
    }
}

fn validate_fleet_target(
    map: &GameMap,
    player_id: u16,
    target: (u16, u32),
) -> Result<(), FleetLaunchError> {
    let map_area = map.width.saturating_mul(map.height);
    if map_area == 0 || target.1 >= map_area {
        return Err(FleetLaunchError::InvalidTile);
    }
    if target.0 == player_id {
        return Err(FleetLaunchError::SelfTarget);
    }
    Ok(())
}

fn resolve_landing_shore(
    map: &GameMap,
    water_components: &WaterComponents,
    target: (u16, u32),
    my_comps: &[u32],
    target_border: Option<&crate::bitset::DenseBitSet>,
) -> Result<u32, FleetLaunchError> {
    let (target_owner, target_tile) = target;
    let landing = if target_owner != 0 {
        let border =
            target_border.ok_or(FleetLaunchError::TargetPlayerNotFound { target_owner })?;
        closest_target_shore_for_player(
            map,
            water_components,
            my_comps,
            target_owner,
            border,
            target_tile,
        )
    } else {
        closest_neutral_shore_on_components(map, water_components, my_comps, (target_tile, 200))
    };
    landing.ok_or(FleetLaunchError::NoLandingShore)
}

/// Shared route resolution for `LaunchFleet`.
///
/// `target_border`: required when `target_owner != 0` (enemy player's `border_tiles`);
/// ignored for neutral (`target_owner == 0`).
pub fn resolve_fleet_route(
    map: &GameMap,
    water_components: &WaterComponents,
    path_scratch: &mut WaterPathfinderScratch,
    player_id: u16,
    target: (u16, u32),
    border_tiles: &crate::bitset::DenseBitSet,
    target_border: Option<&crate::bitset::DenseBitSet>,
) -> Result<FleetRoute, FleetLaunchError> {
    validate_fleet_target(map, player_id, target)?;
    let mut source_shores = Vec::new();
    let mut my_comps = Vec::new();
    for idx in border_tiles.ones() {
        let x = idx % map.width;
        let y = idx / map.width;
        let terrain = map.terrain[idx as usize];
        if map.owner_id(x, y) != player_id || !terrain.is_land() || !terrain.is_shoreline() {
            continue;
        }
        let component = water_components.component_of(idx);
        if component == 0 {
            continue;
        }
        source_shores.push((idx, component));
        if !my_comps.contains(&component) {
            my_comps.push(component);
        }
    }
    if source_shores.is_empty() {
        return Err(FleetLaunchError::NoWaterAccess);
    }
    my_comps.sort_unstable();
    let landing = resolve_landing_shore(map, water_components, target, &my_comps, target_border)?;
    let landing_component = water_components.component_of(landing);
    let starts: Vec<u32> = source_shores
        .into_iter()
        .filter_map(|(idx, component)| (component == landing_component).then_some(idx))
        .collect();
    if starts.is_empty() {
        return Err(FleetLaunchError::NoLaunchShore {
            component: landing_component,
        });
    }
    let path = path_scratch
        .astar
        .find_path(map, &starts, landing)
        .ok_or(FleetLaunchError::NoWaterPath)?;
    let src = *path.first().ok_or(FleetLaunchError::NoWaterPath)?;

    Ok(FleetRoute {
        src_tile: src,
        landing_tile: landing,
        path,
    })
}

/// Route between already validated shores. AI scans can bound candidate work,
/// then share the exact same water pathfinder as ordinary fleet launches.
pub(crate) fn resolve_fleet_route_between_shores(
    map: &GameMap,
    path_scratch: &mut WaterPathfinderScratch,
    sources: &[u32],
    landing: u32,
) -> Result<FleetRoute, FleetLaunchError> {
    let area = map.width.saturating_mul(map.height);
    if sources.is_empty() || sources.iter().any(|&src| src >= area) || landing >= area {
        return Err(FleetLaunchError::InvalidTile);
    }
    let path = path_scratch
        .astar
        .find_path(map, sources, landing)
        .ok_or(FleetLaunchError::NoWaterPath)?;
    let src = *path.first().ok_or(FleetLaunchError::NoWaterPath)?;

    Ok(FleetRoute {
        src_tile: src,
        landing_tile: landing,
        path,
    })
}

/// Shore and water-component check for menus; launch still resolves the full path.
pub fn resolve_fleet_endpoints(
    map: &GameMap,
    water_components: &WaterComponents,
    player_id: u16,
    target: (u16, u32),
    border_tiles: &crate::bitset::DenseBitSet,
    target_border: Option<&crate::bitset::DenseBitSet>,
) -> Result<(u32, u32), FleetLaunchError> {
    validate_fleet_target(map, player_id, target)?;

    let my_comps = player_water_components(map, water_components, player_id, border_tiles);
    if my_comps.is_empty() {
        return Err(FleetLaunchError::NoWaterAccess);
    }

    let landing = resolve_landing_shore(map, water_components, target, &my_comps, target_border)?;

    let landing_comp = water_components.component_of(landing);
    let src = best_shore_spawn_for_transport(
        map,
        player_id,
        border_tiles,
        landing,
        Some((water_components, landing_comp)),
    )
    .ok_or(FleetLaunchError::NoLaunchShore {
        component: landing_comp,
    })?;

    Ok((src, landing))
}

/// Diagnostic variant used by bot profiling builds; it calls the production resolver
/// unchanged and counts the shore entries that its selection loop visits.

/// Collect the set of water components this player can launch from (deduplicated,
/// sorted ascending for determinism). Empty iff the player owns no shore adjacent
/// to any water tile — the "cannot build transport" condition.
pub fn player_water_components(
    map: &GameMap,
    components: &WaterComponents,
    player_id: u16,
    border_tiles: &crate::bitset::DenseBitSet,
) -> Vec<u32> {
    let w = map.width;
    let mut out: Vec<u32> = Vec::new();
    for idx in border_tiles.ones() {
        let x = idx % w;
        let y = idx / w;
        if map.owner_id(x, y) != player_id {
            continue;
        }
        let t = map.terrain[idx as usize];
        if !t.is_land() || !t.is_shoreline() {
            continue;
        }
        let c = components.component_of(idx);
        if c == 0 {
            continue;
        }
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out.sort_unstable();
    out
}

#[inline]
fn manhattan_idx(w: u32, a: u32, b: u32) -> u32 {
    let ax = a % w;
    let ay = a / w;
    let bx = b % w;
    let by = b / w;
    ax.abs_diff(bx) + ay.abs_diff(by)
}

#[inline]
fn components_match(my_comps: &[u32], c: u32) -> bool {
    if c == 0 {
        return false;
    }
    my_comps.binary_search(&c).is_ok()
}

/// Resolve the landing tile for a player-owned target (component check;
/// no arbitrary Manhattan radius — connectivity is the gate).
///
/// Iterates the target player's cached `border_tiles` (O(perimeter)), keeps only
/// shoreline tiles on a water component the caller can reach, returns the one
/// closest (Manhattan) to `click_tile`. Deterministic tie-break: smallest index.
pub fn closest_target_shore_for_player(
    map: &GameMap,
    components: &WaterComponents,
    my_water_comps: &[u32],
    target_owner: u16,
    target_border_tiles: &crate::bitset::DenseBitSet,
    click_tile: u32,
) -> Option<u32> {
    if my_water_comps.is_empty() {
        return None;
    }
    let w = map.width;
    let mut best: Option<(u32, u32)> = None;
    for idx in target_border_tiles.ones() {
        let x = idx % w;
        let y = idx / w;
        if map.owner_id(x, y) != target_owner {
            continue;
        }
        let t = map.terrain[idx as usize];
        if !t.is_land() || !t.is_shoreline() {
            continue;
        }
        let c = components.component_of(idx);
        if !components_match(my_water_comps, c) {
            continue;
        }
        let d = manhattan_idx(w, idx, click_tile);
        match best {
            None => best = Some((d, idx)),
            Some((bd, bi)) => {
                if d < bd || (d == bd && idx < bi) {
                    best = Some((d, idx));
                }
            }
        }
    }
    best.map(|(_, i)| i)
}

/// Resolve the landing tile for a neutral-owned target from the static shoreline index.
/// The component and Manhattan-distance filters match the old bounded BFS, including
/// its smallest-index tie-break.
pub fn closest_neutral_shore_on_components(
    map: &GameMap,
    components: &WaterComponents,
    my_water_comps: &[u32],
    target_params: (u32, u32),
) -> Option<u32> {
    let (click_tile, max_dist) = target_params;
    if my_water_comps.is_empty() {
        return None;
    }
    let w = map.width;
    let h = map.height;
    if w == 0 || h == 0 {
        return None;
    }
    let area = w * h;
    if click_tile >= area {
        return None;
    }

    let cx = click_tile % w;
    let cy = click_tile / w;
    let mut best: Option<(u32, u32)> = None;

    for &component in my_water_comps {
        let Some(shores) = components.shoreline_tiles.get(component as usize) else {
            continue;
        };
        for &idx in shores {
            let x = idx % w;
            let y = idx / w;
            if map.owner_id(x, y) != 0 || cx.abs_diff(x) + cy.abs_diff(y) > max_dist {
                continue;
            }
            let d = cx.abs_diff(x) + cy.abs_diff(y);
            match best {
                None => best = Some((d, idx)),
                Some((bd, bi)) if d < bd || (d == bd && idx < bi) => {
                    best = Some((d, idx));
                }
                Some(_) => {}
            }
        }
    }

    best.map(|(_, i)| i)
}

/// Troop loss fraction when a fleet returns to own shore (`malusForRetreat = 25`).
pub const FLEET_RETREAT_SHORE_MALUS: f64 = 0.25;

/// Best owned shoreline tile, closest (Manhattan) to `reference_idx`, **and**
/// restricted to the same water component as `reference_idx` when
/// `components` is provided.
/// `SpatialQuery.closestShoreByWater`: a TransportShip can only launch from one
/// of my shores that actually touches the same water body as the landing.
///
/// Passing `components=None` falls back to the pure "touches water" check and
/// is only kept for the retreat path, where we want the nearest friendly shore
/// regardless of which component — a fleet can rebase on any of our coasts.
pub fn best_shore_spawn_for_transport(
    map: &GameMap,
    player_id: u16,
    border_tiles: &crate::bitset::DenseBitSet,
    reference_idx: u32,
    components: Option<(&WaterComponents, u32)>,
) -> Option<u32> {
    let w = map.width;
    let rx = reference_idx % w;
    let ry = reference_idx / w;

    let mut best: Option<(u32, u32)> = None;

    for idx in border_tiles.ones() {
        let x = idx % w;
        let y = idx / w;
        if map.owner_id(x, y) != player_id {
            continue;
        }
        let t = map.terrain[idx as usize];
        if !t.is_land() || !t.is_shoreline() {
            continue;
        }

        match components {
            Some((comps, target_comp)) => {
                if comps.component_of(idx) != target_comp {
                    continue;
                }
            }
            None => {
                let mut touches_water = false;
                map.for_each_neighbor(x, y, |nx, ny| {
                    let tt = map.terrain_type(nx, ny);
                    if tt == TerrainType::Water || tt == TerrainType::Lake {
                        touches_water = true;
                    }
                });
                if !touches_water {
                    continue;
                }
            }
        }

        let dist = rx.abs_diff(x) + ry.abs_diff(y);
        match best {
            None => best = Some((dist, idx)),
            Some((bd, bi)) => {
                if dist < bd || (dist == bd && idx < bi) {
                    best = Some((dist, idx));
                }
            }
        }
    }

    best.map(|(_, i)| i)
}

/// Effective transport speed in real seconds, independent of the global game-speed multiplier.
/// Euclidean tiles within which a warship spots enemy fleets and goes after them.
pub const WARSHIP_TARGET_RANGE: u32 = 64;

/// Firing range by warship level 1–8 (the owner's highest active City level): close
/// quarters at level 1, the full spotting range at level 8.
pub const WARSHIP_ATTACK_RANGE_BY_PORT_LEVEL: [u32; 8] = [4, 6, 9, 13, 20, 29, 43, 64];

/// Share of the full warship speed by warship level 1–8 (the owner's highest active City
/// level). Level 1 (5.2 tiles/s at the default tick) still outruns a transport (4.7 tiles/s)
/// with the same Port bonus; level 8 is the full speed.
pub const WARSHIP_SPEED_SHARE_BY_PORT_LEVEL: [f64; 8] =
    [0.65, 0.70, 0.75, 0.80, 0.85, 0.90, 0.95, 1.0];

pub const TRANSPORT_BASE_SPEED_TILES_PER_SECOND: f64 = 4.7;

#[inline]
pub fn transport_base_steps_per_tick(tick_rate_ms: f32) -> f64 {
    TRANSPORT_BASE_SPEED_TILES_PER_SECOND * (f64::from(tick_rate_ms) / 1000.0)
}

/// Military boat slots reserved for TransportShips at a given fleet capacity: warship
/// production may only fill `capacity - reserve`, while transports keep the full capacity.
/// Same reserve the Pro bots use, applied to every player.
#[inline]
pub fn transport_slot_reserve(capacity: u32) -> u32 {
    (capacity / 3).clamp(2, 6)
}

/// Moving fleet over water.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WarpFleet {
    pub id: u64,
    pub owner_id: u16,
    pub target_owner: u16,
    pub unit_type: crate::game::UnitType,
    pub troops: f64,
    pub src_tile: u32,
    pub dst_tile: u32,
    pub retreat_dst: Option<u32>,
    pub path: std::sync::Arc<Vec<u32>>,
    /// Next route tile to enter. Transport paths begin with their current tile already consumed.
    pub path_cursor: usize,
    /// Fraction of a route edge already traversed, kept in `[0, 1)`.
    pub movement_progress: f64,
    /// Sum of active passive speed bonuses for this fleet (`0.2` means +20%).
    pub speed_bonus_percent: f64,
    eta_seconds_remaining: Option<f64>,
    pub current_tile: u32,
    pub retreating: bool,
    pub flow_target: Option<u32>,
    #[serde(default)]
    pub warship: Option<WarshipState>,
    /// Captured merchants are routed home once and delivered exactly once.
    #[serde(default)]
    pub captured_trade_return: Option<u64>,
    #[serde(default)]
    pub piracy_safe_until: u64,
}

impl WarpFleet {
    pub fn new(
        id: u64,
        owner_id: u16,
        target_owner: u16,
        unit_type: crate::game::UnitType,
        troops: f64,
        endpoints: (u32, u32),
        path: Vec<u32>,
    ) -> Self {
        Self::new_with_shared_path(
            id,
            owner_id,
            target_owner,
            unit_type,
            troops,
            endpoints,
            std::sync::Arc::new(path),
        )
    }

    pub fn new_with_shared_path(
        id: u64,
        owner_id: u16,
        target_owner: u16,
        unit_type: crate::game::UnitType,
        troops: f64,
        endpoints: (u32, u32),
        path: std::sync::Arc<Vec<u32>>,
    ) -> Self {
        let (src_tile, dst_tile) = endpoints;
        let current_tile = path.first().copied().unwrap_or(src_tile);
        let path_cursor = if matches!(
            unit_type,
            crate::game::UnitType::TransportShip
                | crate::game::UnitType::Warship
                | crate::game::UnitType::TradeShip
        ) && !path.is_empty()
        {
            1
        } else {
            0
        };
        Self {
            id,
            owner_id,
            target_owner,
            unit_type,
            troops,
            src_tile,
            dst_tile,
            retreat_dst: None,
            path,
            path_cursor,
            movement_progress: 0.0,
            speed_bonus_percent: 0.0,
            eta_seconds_remaining: None,
            current_tile,
            retreating: false,
            flow_target: None,
            warship: (unit_type == crate::game::UnitType::Warship)
                .then(|| WarshipState::new(dst_tile)),
            captured_trade_return: None,
            piracy_safe_until: 0,
        }
    }

    /// Replace a route and discard fractional progress from the previous one.
    pub fn replace_path(&mut self, path: Vec<u32>) {
        self.replace_path_arc(std::sync::Arc::new(path));
    }

    /// Replace a route with a shared `Arc<Vec<u32>>` without copying tile indices.
    pub fn replace_path_arc(&mut self, path: std::sync::Arc<Vec<u32>>) {
        if let Some(&start) = path.first() {
            self.current_tile = start;
        }
        self.path_cursor = if matches!(
            self.unit_type,
            crate::game::UnitType::TransportShip
                | crate::game::UnitType::Warship
                | crate::game::UnitType::TradeShip
        ) && !path.is_empty()
        {
            1
        } else {
            0
        };
        self.movement_progress = 0.0;
        self.path = path;
        self.eta_seconds_remaining = None;
    }

    pub fn set_speed_bonus_percent(&mut self, speed_bonus_percent: f64) {
        if self.speed_bonus_percent != speed_bonus_percent {
            self.speed_bonus_percent = speed_bonus_percent;
            self.eta_seconds_remaining = None;
        }
    }

    #[inline]
    pub fn movement_steps_per_tick(&self, base_steps_per_tick: f64) -> f64 {
        let bonus = if self.speed_bonus_percent.is_finite() {
            self.speed_bonus_percent
        } else {
            0.0
        };
        let speed = base_steps_per_tick * (1.0 + bonus).max(0.0);
        if speed.is_finite() {
            speed.max(0.0)
        } else {
            0.0
        }
    }

    /// Fleets whose arrival time the owner sees on the destination beacon.
    fn tracks_eta(&self) -> bool {
        matches!(
            self.unit_type,
            crate::game::UnitType::TransportShip | crate::game::UnitType::Warship
        )
    }

    pub fn recalculate_eta(&mut self, base_steps_per_tick: f64, tick_rate_ms: f32) {
        if !self.tracks_eta() || self.path_cursor >= self.path.len() {
            self.eta_seconds_remaining = None;
            return;
        }

        let steps_per_tick = self.movement_steps_per_tick(base_steps_per_tick);
        if steps_per_tick <= 0.0 {
            self.eta_seconds_remaining = None;
            return;
        }

        let remaining_steps = self.path.len().saturating_sub(self.path_cursor) as f64
            - self.movement_progress.clamp(0.0, 1.0);
        let seconds =
            remaining_steps.max(0.0) / steps_per_tick * (f64::from(tick_rate_ms).max(0.0) / 1000.0);
        self.eta_seconds_remaining = seconds.is_finite().then_some(seconds);
    }

    pub fn update_eta_after_tick(&mut self, base_steps_per_tick: f64, tick_rate_ms: f32) {
        if !self.tracks_eta() || self.path_cursor >= self.path.len() {
            self.eta_seconds_remaining = None;
            return;
        }

        if self.eta_seconds_remaining.is_none() {
            self.recalculate_eta(base_steps_per_tick, tick_rate_ms);
            return;
        }

        let tick_seconds = f64::from(tick_rate_ms).max(0.0) / 1000.0;
        if tick_seconds.is_finite() && tick_seconds > 0.0 {
            self.eta_seconds_remaining = self
                .eta_seconds_remaining
                .map(|seconds| (seconds - tick_seconds).max(0.0));
        } else {
            self.eta_seconds_remaining = None;
        }
    }

    pub fn remaining_eta_seconds(&self) -> Option<f32> {
        if !self.tracks_eta() || self.path_cursor >= self.path.len() {
            return None;
        }

        self.eta_seconds_remaining
            .filter(|seconds| seconds.is_finite())
            .map(|seconds| seconds as f32)
    }
}

#[cfg(test)]
mod movement_tests {
    use super::{TRANSPORT_BASE_SPEED_TILES_PER_SECOND, WarpFleet};
    use crate::game::UnitType;
    use crate::game_config::GameConfig;

    fn transport() -> WarpFleet {
        WarpFleet::new(
            1,
            1,
            2,
            UnitType::TransportShip,
            10.0,
            (0, 10),
            (0..=10).collect(),
        )
    }

    #[test]
    fn transport_ten_tiles_eta_matches_base_speed_at_one_x() {
        let mut config = GameConfig::default();
        config.global_speed_multiplier = 1.0;
        let mut fleet = transport();
        fleet.recalculate_eta(
            config.per_tick(TRANSPORT_BASE_SPEED_TILES_PER_SECOND),
            config.tick_rate_ms,
        );
        let eta = fleet
            .remaining_eta_seconds()
            .expect("moving transport has an ETA");

        // The base speed is a balance value; the ETA must follow it exactly.
        assert!((eta - (10.0 / TRANSPORT_BASE_SPEED_TILES_PER_SECOND) as f32).abs() < 1e-5);
    }

    #[test]
    fn transport_eta_recalculates_when_speed_bonus_changes() {
        let mut fleet = transport();
        fleet.movement_progress = 0.5;
        fleet.recalculate_eta(0.2, 100.0);
        assert!((fleet.remaining_eta_seconds().unwrap() - 4.75).abs() < 1e-5);

        fleet.set_speed_bonus_percent(0.25);
        assert_eq!(fleet.remaining_eta_seconds(), None);

        let steps_per_tick = fleet.movement_steps_per_tick(0.2);
        fleet.update_eta_after_tick(0.2, 100.0);
        let eta = fleet.remaining_eta_seconds().unwrap();

        assert!((steps_per_tick - 0.25).abs() < 1e-5);
        assert!((eta - 3.8).abs() < 1e-5);
        assert!((fleet.movement_progress - 0.5).abs() < 1e-5);
    }

    #[test]
    fn transport_eta_recalculates_when_route_changes() {
        let mut fleet = transport();
        fleet.recalculate_eta(0.2, 100.0);
        fleet.replace_path(vec![20, 21, 22, 23]);

        assert_eq!(fleet.remaining_eta_seconds(), None);
        fleet.update_eta_after_tick(0.2, 100.0);

        assert!((fleet.remaining_eta_seconds().unwrap() - 1.5).abs() < 1e-5);
    }

    #[test]
    fn transport_eta_is_absent_after_arrival_and_available_on_return_routes() {
        let mut arrived = transport();
        arrived.recalculate_eta(0.2, 100.0);
        arrived.path_cursor = arrived.path.len();
        arrived.update_eta_after_tick(0.2, 100.0);
        assert_eq!(arrived.remaining_eta_seconds(), None);

        let mut returning = transport();
        returning.retreating = true;
        returning.replace_path(vec![20, 21, 22, 23]);
        returning.update_eta_after_tick(0.2, 100.0);
        assert!((returning.remaining_eta_seconds().unwrap() - 1.5).abs() < 1e-5);

        returning.replace_path(Vec::new());
        returning.update_eta_after_tick(0.2, 100.0);
        assert_eq!(returning.remaining_eta_seconds(), None);
    }

    #[test]
    fn transport_eta_counts_down_by_simulation_ticks() {
        let mut fleet = transport();
        fleet.recalculate_eta(0.2, 100.0);
        fleet.update_eta_after_tick(0.2, 100.0);

        assert!((fleet.remaining_eta_seconds().unwrap() - 4.9).abs() < 1e-5);
    }
}

#[cfg(test)]
mod route_selection_tests {
    use super::{resolve_fleet_endpoints, resolve_fleet_route, resolve_fleet_route_between_shores};
    use crate::bitset::DenseBitSet;
    use crate::map::{GameMap, MapTile};
    use crate::pathfinding::WaterPathfinderScratch;
    use crate::water_components::WaterComponents;

    fn tile(width: u32, x: u32, y: u32) -> u32 {
        y * width + x
    }

    #[test]
    fn route_chooses_navigably_closer_source_and_keeps_near_landing() {
        let mut map = GameMap::new(24, 16);
        map.terrain.fill(MapTile::from_byte(0x20));

        // This island wall makes the geometrically nearer west shore require a detour.
        for y in 2..=12 {
            map.terrain[tile(map.width, 10, y) as usize] = MapTile::from_byte(0x80);
        }

        let source_west = tile(map.width, 9, 7);
        let source_east = tile(map.width, 12, 12);
        map.terrain[source_west as usize] = MapTile::from_byte(0x80);
        map.terrain[source_east as usize] = MapTile::from_byte(0x80);
        map.set_owner_id(9, 7, 1);
        map.set_owner_id(12, 12, 1);

        // The selected inland tile is equally close to several shores; the
        // existing deterministic tie-break keeps the upper shore as landing.
        let click = tile(map.width, 17, 7);
        let mut target_border = DenseBitSet::new();
        for y in 5..=9 {
            for x in 15..=20 {
                map.terrain[tile(map.width, x, y) as usize] = MapTile::from_byte(0x80);
                map.set_owner_id(x, y, 2);
                target_border.insert(tile(map.width, x, y));
            }
        }
        map.compute_shorelines();

        let mut my_border = DenseBitSet::new();
        my_border.insert(source_west);
        my_border.insert(source_east);
        let water = WaterComponents::compute(&map, |_| {});
        let (geometric_source, expected_landing) = resolve_fleet_endpoints(
            &map,
            &water,
            1,
            (2, click),
            &my_border,
            Some(&target_border),
        )
        .unwrap();
        assert_eq!(geometric_source, source_west);
        assert_eq!(expected_landing, tile(map.width, 17, 5));

        let mut geometric_scratch = WaterPathfinderScratch::default();
        let geometric_route = resolve_fleet_route_between_shores(
            &map,
            &mut geometric_scratch,
            &[geometric_source],
            expected_landing,
        )
        .unwrap();

        let mut scratch = WaterPathfinderScratch::default();
        let route = resolve_fleet_route(
            &map,
            &water,
            &mut scratch,
            1,
            (2, click),
            &my_border,
            Some(&target_border),
        )
        .unwrap();

        assert_eq!(route.src_tile, source_east);
        assert_eq!(route.landing_tile, expected_landing);
        assert!(route.path.len() < geometric_route.path.len());
        for pair in route.path.windows(2) {
            let distance = (pair[0] % map.width).abs_diff(pair[1] % map.width)
                + (pair[0] / map.width).abs_diff(pair[1] / map.width);
            assert_eq!(distance, 1);
        }
        assert!(
            route.path[1..route.path.len() - 1]
                .iter()
                .all(|&idx| !map.terrain[idx as usize].is_land())
        );

        let mut repeat_scratch = WaterPathfinderScratch::default();
        assert_eq!(
            route,
            resolve_fleet_route(
                &map,
                &water,
                &mut repeat_scratch,
                1,
                (2, click),
                &my_border,
                Some(&target_border),
            )
            .unwrap()
        );
    }
}
