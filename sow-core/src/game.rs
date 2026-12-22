use crate::config;
use crate::geo_entities::Ability;
use crate::map::GameMap;
use crate::player::{Leader, Player, PlayerId};
use serde::{Deserialize, Serialize};

pub const DEPLOYMENT_PHASE_DURATION_MS: f32 = 15_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TerritoryChange {
    pub x: u32,
    pub y: u32,
    pub old_owner: u16,
    pub new_owner: u16,
}

pub fn deployment_phase_end_tick(tick_rate_ms: f32) -> u64 {
    let tick_rate_ms = if tick_rate_ms.is_finite() && tick_rate_ms > 0.0 {
        tick_rate_ms
    } else {
        100.0
    };
    (DEPLOYMENT_PHASE_DURATION_MS / tick_rate_ms) as u64
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum GamePhase {
    Lobby,
    Spawning { end_tick: u64 },
    Playing,
    GameOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum BuildingKind {
    City,
    Tower,
    #[serde(rename = "TradingPost")]
    TradingPost,
    Port,
    #[serde(rename = "MilitaryCamp")]
    MilitaryCamp,
    SAM,
    MissileSilo,
    Farm,
    Factory,
}

impl BuildingKind {
    pub const ALL: [BuildingKind; 9] = [
        BuildingKind::City,
        BuildingKind::Tower,
        BuildingKind::TradingPost,
        BuildingKind::Port,
        BuildingKind::MilitaryCamp,
        BuildingKind::SAM,
        BuildingKind::MissileSilo,
        BuildingKind::Farm,
        BuildingKind::Factory,
    ];
    pub const NON_CITY: [BuildingKind; 8] = [
        BuildingKind::Tower,
        BuildingKind::TradingPost,
        BuildingKind::Port,
        BuildingKind::MilitaryCamp,
        BuildingKind::SAM,
        BuildingKind::MissileSilo,
        BuildingKind::Farm,
        BuildingKind::Factory,
    ];
    pub const ACTIVE_DISTRICTS: [BuildingKind; 6] = [
        BuildingKind::Farm,
        BuildingKind::Factory,
        BuildingKind::TradingPost,
        BuildingKind::Port,
        BuildingKind::Tower,
        BuildingKind::MilitaryCamp,
    ];
    #[inline]
    pub const fn is_non_city(self) -> bool {
        !matches!(self, BuildingKind::City)
    }
    #[inline]
    pub const fn grants_building_troop_capacity(self) -> bool {
        matches!(self, BuildingKind::Port | BuildingKind::MilitaryCamp)
    }
    #[inline]
    pub fn as_str(self) -> &'static str {
        match self {
            BuildingKind::City => "City",
            BuildingKind::Tower => "Tower",
            BuildingKind::TradingPost => "TradingPost",
            BuildingKind::Port => "Port",
            BuildingKind::MilitaryCamp => "MilitaryCamp",
            BuildingKind::SAM => "SAM",
            BuildingKind::MissileSilo => "MissileSilo",
            BuildingKind::Farm => "Farm",
            BuildingKind::Factory => "Factory",
        }
    }

    /// Whether this structure can currently be built, upgraded, or placed in matches.
    /// Legacy `SAM` and `MissileSilo` remain disabled: their capabilities now unlock
    /// at [`Self::STRATEGIC_LEVEL`] on `Tower` and `MilitaryCamp`.
    #[inline]
    pub const fn is_enabled(self) -> bool {
        !matches!(self, Self::SAM | Self::MissileSilo)
    }

    /// Level at which a Tower becomes a SAM battery and a MilitaryCamp a missile silo.
    pub const STRATEGIC_LEVEL: u8 = 6;

    /// SAM or silo tier of a Tower or MilitaryCamp at `level`: 1 at
    /// [`Self::STRATEGIC_LEVEL`], one more per level above it, 0 below it.
    #[inline]
    pub const fn strategic_tier(level: u8) -> u8 {
        level.saturating_sub(Self::STRATEGIC_LEVEL - 1)
    }

    pub const fn max_level(self) -> u8 {
        match self {
            Self::SAM | Self::MissileSilo => 4,
            _ => 8,
        }
    }

    /// District ceiling from the local City, or fixed founding level from the best owned City.
    pub fn foundation_level(self, city_level: u8) -> u8 {
        if !self.is_enabled() {
            return 0;
        }
        if self == Self::City {
            city_level.saturating_sub(2).clamp(1, self.max_level())
        } else {
            city_level.max(1).min(self.max_level())
        }
    }

    pub fn construction_duration_ticks(self) -> u32 {
        match self {
            BuildingKind::City => 20,
            BuildingKind::Tower => 50,
            BuildingKind::TradingPost => 35,
            BuildingKind::Port => 30,
            BuildingKind::MilitaryCamp => 30,
            BuildingKind::Farm => 25,
            BuildingKind::Factory => 35,
            BuildingKind::SAM => 90,
            BuildingKind::MissileSilo => 100,
        }
    }
}

pub const BUILDING_KIND_COUNT: usize = BuildingKind::ALL.len();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum UnitType {
    TransportShip,
    TradeShip,
    Warship,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum NukeKind {
    AtomBomb,
    HydrogenBomb,
    MIRV,
}

impl NukeKind {
    pub const DEFAULT_ATOM_BOMB_COST: f64 = 10_000.0;

    pub const fn required_military_camp_level(self) -> u8 {
        match self {
            Self::AtomBomb => BuildingKind::STRATEGIC_LEVEL,
            Self::HydrogenBomb => BuildingKind::STRATEGIC_LEVEL + 1,
            Self::MIRV => BuildingKind::STRATEGIC_LEVEL + 2,
        }
    }

    /// Each launch adds half the base price, and the price stops rising at this multiple.
    pub const MAX_PRICE_MULTIPLIER: f64 = 5.0;

    pub fn gold_cost(self, previous_launches: u32) -> f64 {
        let base = match self {
            Self::AtomBomb => Self::DEFAULT_ATOM_BOMB_COST,
            Self::HydrogenBomb => Self::DEFAULT_ATOM_BOMB_COST * 5.0,
            Self::MIRV => Self::DEFAULT_ATOM_BOMB_COST * 20.0,
        };
        let multiplier =
            (1.0 + 0.5 * f64::from(previous_launches)).min(Self::MAX_PRICE_MULTIPLIER);
        base * multiplier
    }
}

/// Strategic production queued at an eligible Port, TradingPost, or Tower.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum CityArsenalKind {
    Warship,
    Nuke,
    AntiNuke,
}

impl CityArsenalKind {
    pub const ALL: [Self; 3] = [Self::Warship, Self::Nuke, Self::AntiNuke];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Warship => "Warship",
            Self::Nuke => "Nuke",
            Self::AntiNuke => "Anti-Nuke",
        }
    }

    /// Construction duration in simulation ticks.
    pub const fn duration_ticks(self) -> u32 {
        match self {
            Self::Warship => 30,
            Self::Nuke => 90,
            Self::AntiNuke => 90,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProjectileKind {
    Nuke { level: u8 },
    SAMMissile,
    Shell,
}

/// Tiles cleared to wilderness (ownership wipe + building destruction).
/// Projectile levels: 1 Atom, 2 Hydrogen, 3 MIRV carrier, 4 MIRV warhead.
pub fn nuke_inner_radius(level: u8) -> u32 {
    if level == 2 { 30 } else { 12 }
}

/// Tiles receiving troop damage only (ownership unchanged). Each bomb's outer radius fits
/// inside the intercept range of the SAM tier unlocked at the same level
/// (`crate::execution::sam::sam_range`), so a SAM can cover everything a same-tier bomb hits.
pub fn nuke_outer_radius(level: u8) -> u32 {
    match level {
        2 => 40,
        4 => 18,
        _ => 30,
    }
}

pub const MIRV_SPREAD_RADIUS: u32 = 240;

pub fn nuke_damage_radius(base_radius: u32, multiplier: f64) -> u32 {
    (f64::from(base_radius) * multiplier).round() as u32
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Projectile {
    pub id: u64,
    pub kind: ProjectileKind,
    pub owner_id: u16,
    pub src_tile: u32,
    pub dst_tile: u32,
    pub path: std::sync::Arc<Vec<u32>>,
    pub path_cursor: usize,
    pub steps_per_tick: u8,
    pub active: bool,
    #[serde(default)]
    pub source_fleet_id: Option<u64>,
    #[serde(default)]
    pub target_fleet_id: Option<u64>,
    #[serde(default)]
    pub damage: f64,
    #[serde(default)]
    pub expires_at_tick: u64,
}

impl UnitType {
    pub const fn naval_bounty_gold(self) -> f64 {
        match self {
            UnitType::TransportShip => 5.0,
            UnitType::TradeShip => 10.0,
            UnitType::Warship => 20.0,
        }
    }

    pub const fn required_port_level(self) -> u8 {
        match self {
            UnitType::TransportShip => 1,
            UnitType::TradeShip => 1,
            UnitType::Warship => 1,
        }
    }

    pub const fn uses_military_capacity(self) -> bool {
        !matches!(self, UnitType::TradeShip)
    }

    pub fn gold_cost(self) -> f64 {
        match self {
            UnitType::TransportShip => 0.0, // Free, converted from land troops
            UnitType::TradeShip => 250.0,
            UnitType::Warship => 200.0,
        }
    }

    pub fn gold_cost_with_owned_count(self, owned_count: u32) -> f64 {
        match self {
            UnitType::Warship => (self.gold_cost() * 1.1_f64.powi(owned_count.min(25) as i32))
                .min(self.gold_cost() * 10.0),
            _ => self.gold_cost(),
        }
    }

    pub fn gold_cost_with_owned_count_for_leader(self, owned_count: u32, leader: Leader) -> f64 {
        let cost = self.gold_cost_with_owned_count(owned_count);
        match (self, leader.ability()) {
            (UnitType::Warship, crate::geo_entities::Ability::WarshipCost { percent }) => {
                cost * (1.0 - f64::from(percent.min(100)) / 100.0)
            }
            _ => cost,
        }
    }

    pub fn max_health(self) -> f64 {
        match self {
            UnitType::TransportShip => 50.0,
            UnitType::TradeShip => 100.0,
            UnitType::Warship => 1000.0,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllianceRequestStatus {
    Submitted,
    Rejected,
    Expired,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavalActionFailure {
    InvalidTarget,
    TargetNotWater,
    NoPort,
    NoConnectedPort,
    NoWaterPath,
    InsufficientGold,
    CapacityFull,
    QueueFull,
    CampaignLocked,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum NuclearActionFailure {
    CityRequirement,
    NoReadySilo,
    InsufficientGold,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum GameEvent {
    TileExpanded {
        x: u32,
        y: u32,
        owner: u16,
    },
    TileCaptured {
        x: u32,
        y: u32,
        new_owner: u16,
        #[serde(default)]
        previous_owner: u16,
        #[serde(default)]
        troops: f64,
    },
    TileCaptureBatch {
        last_x: u32,
        last_y: u32,
        new_owner: u16,
        previous_owner: u16,
        tile_count: u32,
        #[serde(default)]
        coastal_tiles: Vec<u32>,
    },
    PlayerEliminated {
        player_id: u16,
        conqueror_id: u16,
        gold_bounty: u32,
        elimination_x: u32,
        elimination_y: u32,
        #[serde(default)]
        assists: Vec<(u16, u32)>,
        #[serde(default)]
        by_nuke: bool,
    },
    GameOver {
        winner_id: u16,
        winning_team: Option<crate::protocol::Team>,
    },
    AllianceRequestLifecycle {
        proposer_id: u16,
        target_id: u16,
        status: AllianceRequestStatus,
    },
    StructureSpawned {
        id: u64,
        owner_id: u16,
        tile_idx: u32,
        kind: BuildingKind,
        level: u8,
    },
    StructureReady {
        id: u64,
        tile_idx: u32,
        kind: BuildingKind,
    },
    StructureUpgraded {
        id: u64,
        tile_idx: u32,
        kind: BuildingKind,
        level: u8,
    },
    NukeDetonated {
        tile_x: u32,
        tile_y: u32,
        inner_radius: u32,
        outer_radius: u32,
        owner_id: u16,
    },
    ResourceRequestSubmitted {
        proposer_id: u16,
        target_id: u16,
        is_trade: bool,
    },
    ResourceTransferred {
        sender_id: u16,
        receiver_id: u16,
        gold: f64,
        troops: f64,
    },
    ResourceRequestRejected {
        rejector_id: u16,
        requester_id: u16,
    },
    ResourceTransferRejected {
        sender_id: u16,
        receiver_id: u16,
    },
    HelpCallSubmitted {
        caller_id: u16,
    },
    HelpCallDeclined {
        responder_id: u16,
        caller_id: u16,
    },
    TransportShipLanded {
        owner_id: u16,
        x: u32,
        y: u32,
    },
    WarshipSpawned {
        owner_id: u16,
        fleet_id: u64,
        tile: u32,
    },
    NavalActionRejected {
        player_id: u16,
        reason: NavalActionFailure,
    },
    NavalImpact {
        owner_id: u16,
        target_owner: u16,
        #[serde(default)]
        source_fleet_id: Option<u64>,
        #[serde(default)]
        target_fleet_id: u64,
        tile: u32,
        target_type: UnitType,
        #[serde(default)]
        damage: f64,
        #[serde(default)]
        health_before: f64,
        #[serde(default)]
        health_after: f64,
        #[serde(default)]
        troops_lost: f64,
        sunk: bool,
        #[serde(default)]
        captured: bool,
    },
    NavalShot {
        owner_id: u16,
        #[serde(default)]
        target_owner: u16,
        #[serde(default)]
        source_fleet_id: u64,
        #[serde(default)]
        target_fleet_id: u64,
        tile: u32,
        #[serde(default)]
        target_tile: u32,
        #[serde(default)]
        damage: f64,
    },
    TradeShipCaptured {
        owner_id: u16,
        #[serde(default)]
        target_owner: u16,
        #[serde(default)]
        source_fleet_id: u64,
        fleet_id: u64,
        tile: u32,
    },
    TradeShipDelivered {
        owner_id: u16,
        fleet_id: u64,
        tile: u32,
        gold: f64,
    },
    LandTradeDelivered {
        owner_id: u16,
        tile: u32,
        gold: f64,
    },
    /// A hero ability changed what happened in a situation. The effect is shown
    /// at `tile`, or as a notice alone when the action has no place on the map.
    /// `affected` names the other players the change hit, so each client shows
    /// the cue only to the owner and to them.
    AbilityTriggered {
        owner_id: u16,
        tile: Option<(u32, u32)>,
        #[serde(default)]
        affected: Vec<u16>,
    },
    StructureCaptured {
        building_id: u64,
        kind: BuildingKind,
        level: u8,
        new_owner: u16,
        old_owner: u16,
        tile_idx: u32,
    },
    TacticalSurge {
        player_id: u16,
        tile_x: u32,
        tile_y: u32,
        bonus_troops: u32,
        chain_step: u8,
    },
    NuclearActionRejected {
        player_id: u16,
        reason: NuclearActionFailure,
        cost: f64,
    },
    FleetNuked {
        fleet_id: u64,
        owner_id: u16,
        target_owner: u16,
        unit_type: UnitType,
        tile: u32,
        troops_lost: f64,
    },
    AirdropStatus {
        owner_id: u16,
        target_owner: u16,
        target_tile: u32,
        status: AirdropStatus,
    },
    TroopsReturned {
        owner_id: u16,
        tile_x: u32,
        tile_y: u32,
        /// Troops actually credited to `owner_id` (capped by `max_troops`).
        returned: f64,
        /// Troops lost to retreat penalty (`0.0` when unpenalized).
        lost: f64,
        /// `true` when an era perk or hero ability reduced or waived the penalty.
        mitigated: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AirdropStatus {
    Incoming,
    Landed,
    Canceled,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileCaptureSummary {
    pub new_owner: u16,
    pub previous_owner: u16,
    pub tile_count: u32,
    pub last_x: u32,
    pub last_y: u32,
}

impl GameEvent {
    pub fn tile_capture_summary(&self) -> Option<TileCaptureSummary> {
        match self {
            Self::TileCaptured {
                x,
                y,
                new_owner,
                previous_owner,
                ..
            } => Some(TileCaptureSummary {
                new_owner: *new_owner,
                previous_owner: *previous_owner,
                tile_count: 1,
                last_x: *x,
                last_y: *y,
            }),
            Self::TileCaptureBatch {
                last_x,
                last_y,
                new_owner,
                previous_owner,
                tile_count,
                ..
            } => Some(TileCaptureSummary {
                new_owner: *new_owner,
                previous_owner: *previous_owner,
                tile_count: *tile_count,
                last_x: *last_x,
                last_y: *last_y,
            }),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct GameState {
    pub seed: u64,
    pub config: crate::game_config::GameConfig,
    pub phase: GamePhase,
    pub map: GameMap,
    pub players: Vec<Player>,
    #[serde(skip)]
    pub player_lookup: Vec<Option<usize>>,
    pub tick: u64,
    pub winner: Option<u16>,
    #[serde(default)]
    pub winning_team: Option<crate::protocol::Team>,
    pub events: Vec<GameEvent>,
    #[serde(default = "default_one")]
    pub next_fleet_id: u64,
    #[serde(default = "default_one")]
    pub next_building_id: u64,
    #[serde(default = "default_one")]
    pub next_attack_id: u64,
    #[serde(default = "default_one")]
    pub next_projectile_id: u64,
    #[serde(default)]
    pub total_land_tiles: u32,
    #[serde(default)]
    pub sea_lanes: std::sync::Arc<Vec<crate::sea_lane::SeaLane>>,
    /// City-state spawn anchors from the loaded `map.bin` (not serialized over the wire).
    #[serde(skip)]
    pub map_spawns: Vec<crate::map_file::MapSpawn>,
    /// Map-authored identity rosters parsed from the active map.bin.
    #[serde(skip)]
    /// Only the selected map roster is carried into simulation initialization.
    pub map_rosters: Vec<crate::map_file::MapRosterPreset>,
    /// Geographic bounds from the loaded `map.bin` (v2), None on fictional maps.
    #[serde(skip)]
    pub geo_bounds: Option<crate::map_file::GeoBounds>,
}
fn default_one() -> u64 {
    1
}

/// Pure FFA competition placement (`1, 2, 2, 4...`) over contenders `(id, alive, tile_count, eliminated_tick)`.
/// Returns `(placement, tie_count, total_contenders)` for `target_id`.
pub fn ffa_placement_for_contenders(
    winner: Option<u16>,
    contenders: &[(u16, bool, u32, Option<u64>)],
    target_id: u16,
) -> Option<(u16, usize, u16)> {
    let total = contenders.len().min(usize::from(u16::MAX)) as u16;
    if total == 0 || !contenders.iter().any(|&(id, _, _, _)| id == target_id) {
        return None;
    }
    let mut ranked: Vec<(u16, u8, u64)> = contenders
        .iter()
        .map(|&(id, alive, tile_count, eliminated_tick)| {
            let (group, value) = if winner == Some(id) {
                (0_u8, 0_u64)
            } else if alive {
                (1_u8, u64::from(tile_count))
            } else {
                (2_u8, eliminated_tick.unwrap_or(0))
            };
            (id, group, value)
        })
        .collect();
    ranked.sort_unstable_by(|a, b| {
        a.1.cmp(&b.1)
            .then_with(|| b.2.cmp(&a.2))
            .then_with(|| a.0.cmp(&b.0))
    });
    let mut index = 0usize;
    while index < ranked.len() {
        let (_, group, value) = ranked[index];
        let end = ranked[index..]
            .iter()
            .position(|entry| entry.1 != group || entry.2 != value)
            .map_or(ranked.len(), |offset| index + offset);
        let tie_count = end - index;
        if ranked[index..end].iter().any(|&(id, _, _)| id == target_id) {
            let placement = index.saturating_add(1).min(usize::from(u16::MAX)) as u16;
            return Some((placement, tie_count, total));
        }
        index = end;
    }
    None
}

/// Selects FFA contenders (`PlayerType::Human`, or `Human | Nation` in solo-vs-Nations non-ranked FFA)
/// and returns `(placement, tie_count, total_contenders)` for `target_id`.
pub fn ffa_contender_placement_iter(
    winner: Option<u16>,
    ranked_ffa: bool,
    players: impl Iterator<Item = (u16, crate::player::PlayerType, bool, u32, Option<u64>)>,
    target_id: u16,
) -> Option<(u16, usize, u16)> {
    let mut humans = Vec::new();
    let mut all_candidates = Vec::new();
    for (id, player_type, alive, tile_count, eliminated_tick) in players {
        match player_type {
            crate::player::PlayerType::Human => {
                let row = (id, alive, tile_count, eliminated_tick);
                humans.push(row);
                all_candidates.push(row);
            }
            crate::player::PlayerType::Nation if !ranked_ffa => {
                all_candidates.push((id, alive, tile_count, eliminated_tick));
            }
            _ => {}
        }
    }
    let selected = if ranked_ffa || humans.len() >= 2 {
        &humans
    } else {
        &all_candidates
    };
    ffa_placement_for_contenders(winner, selected, target_id)
}

/// Canonical FFA placement `(place, tie_count, total_contenders)` if `target_id` resigns now.
pub fn ffa_exit_placement_iter(
    winner: Option<u16>,
    ranked_ffa: bool,
    tick: u64,
    players: impl Iterator<Item = (u16, crate::player::PlayerType, bool, u32, Option<u64>)>,
    target_id: u16,
) -> Option<(u16, usize, u16)> {
    let exit_tick = tick.saturating_add(1);
    ffa_contender_placement_iter(
        winner,
        ranked_ffa,
        players.map(|(id, player_type, alive, tile_count, eliminated_tick)| {
            let resigning_alive = id == target_id && alive && winner != Some(target_id);
            (
                id,
                player_type,
                if resigning_alive { false } else { alive },
                tile_count,
                if resigning_alive {
                    Some(exit_tick)
                } else {
                    eliminated_tick
                },
            )
        }),
        target_id,
    )
}

impl GameState {
    /// Canonical FFA placement `(place, tie_count, total_contenders)` for `player_id`.
    pub fn ffa_contender_placement(
        &self,
        player_id: u16,
        ranked_ffa: bool,
    ) -> Option<(u16, usize, u16)> {
        ffa_contender_placement_iter(
            self.winner,
            ranked_ffa,
            self.players.iter().map(|p| {
                (
                    p.id,
                    p.player_type,
                    p.alive,
                    p.tile_count,
                    p.eliminated_tick,
                )
            }),
            player_id,
        )
    }

    /// Shows a hero ability's visible effect. The mark belongs to the owner and
    /// to the players the effect hit, so bots fighting each other show nothing,
    /// while a bot hero that hits a human still announces to that human. One
    /// event per owner per tick (each owner has one hero, so one ability), so a
    /// long fight shows one mark, not one per tile.
    pub(crate) fn announce_ability(
        &mut self,
        owner_id: u16,
        affected: &[u16],
        tile: Option<(u32, u32)>,
    ) {
        let owner_is_human = self
            .player(owner_id)
            .is_some_and(|p| p.player_type == crate::player::PlayerType::Human);
        let affected_is_human = affected.iter().any(|&id| {
            self.player(id)
                .is_some_and(|p| p.player_type == crate::player::PlayerType::Human)
        });
        if !owner_is_human && !affected_is_human {
            return;
        }
        let mut viewers = Vec::with_capacity(affected.len());
        for &id in affected {
            if id != 0 && id != owner_id && !viewers.contains(&id) {
                viewers.push(id);
            }
        }
        let already_shown = self.events.iter().position(|event| {
            matches!(event, GameEvent::AbilityTriggered { owner_id: o, .. } if *o == owner_id)
        });
        if let Some(index) = already_shown {
            if let GameEvent::AbilityTriggered {
                affected: shown, ..
            } = &mut self.events[index]
            {
                for id in viewers {
                    if !shown.contains(&id) {
                        shown.push(id);
                    }
                }
            }
        } else {
            self.events.push(GameEvent::AbilityTriggered {
                owner_id,
                tile,
                affected: viewers,
            });
        }
    }

    /// Announces the ability of `owner_id`'s own hero, for effects that fired on its behalf.
    pub(crate) fn announce_leader_ability(&mut self, owner_id: u16, tile: Option<(u32, u32)>) {
        self.announce_ability(owner_id, &[], tile);
    }

    /// Announces the ability of `owner_id`'s hero to the other players it hit.
    pub(crate) fn announce_leader_ability_to(
        &mut self,
        owner_id: u16,
        affected: &[u16],
        tile: Option<(u32, u32)>,
    ) {
        self.announce_ability(owner_id, affected, tile);
    }

    pub fn new(seed: u64, width: u32, height: u32, config: crate::game_config::GameConfig) -> Self {
        let phase = if !config.random_spawn {
            let ticks = deployment_phase_end_tick(config.tick_rate_ms);
            GamePhase::Spawning { end_tick: ticks }
        } else {
            GamePhase::Playing
        };
        Self {
            seed,
            config,
            phase,
            map: GameMap::new(width, height),
            players: Vec::new(),
            player_lookup: Vec::new(),
            tick: 0,
            winner: None,
            winning_team: None,
            events: Vec::new(),
            next_fleet_id: 1,
            next_building_id: 1,
            next_attack_id: 1,
            next_projectile_id: 1,
            total_land_tiles: 0,
            sea_lanes: std::sync::Arc::new(Vec::new()),
            map_spawns: Vec::new(),
            map_rosters: Vec::new(),
            geo_bounds: None,
        }
    }
    pub fn register_player(&mut self, player: Player) {
        let pid = player.id;
        assert!(
            !self.players.iter().any(|existing| existing.id == pid),
            "duplicate player id {pid}"
        );
        let index = self.players.len();
        self.players.push(player);
        let pid_usize = pid as usize;
        if pid_usize >= self.player_lookup.len() {
            self.player_lookup.resize(pid_usize + 1, None);
        }
        self.player_lookup[pid_usize] = Some(index);
    }

    /// Allocate the next deterministic ID after every player already present.
    /// The map stores owners in 12 bits, so never hand out an unrepresentable ID.
    pub fn next_free_player_id(&self) -> Option<PlayerId> {
        let mut candidate = self
            .players
            .iter()
            .map(|player| player.id)
            .max()
            .unwrap_or(0) as u32
            + 1;
        while candidate <= GameMap::PLAYER_ID_MASK as u32 {
            let id = candidate as PlayerId;
            if !self.players.iter().any(|player| player.id == id) {
                return Some(id);
            }
            candidate += 1;
        }
        None
    }

    /// Radius (in tiles) of this match's deployment spawn footprint.
    pub fn spawn_radius(&self) -> i32 {
        config::SPAWN_RADIUS as i32
    }

    /// Euclidean pixel-center circle (`r + 0.5`): eliminates 1-tile cardinal spikes while keeping
    /// the same `(2r + 1) x (2r + 1)` bounding box.
    #[inline]
    pub const fn spawn_footprint_contains(dx: i32, dy: i32, radius: i32) -> bool {
        dx * dx + dy * dy <= radius * radius + radius
    }

    pub fn place_spawn(&mut self, pid: u16, cx: u32, cy: u32) {
        let r = self.spawn_radius();
        for dy in -r..=r {
            for dx in -r..=r {
                if !Self::spawn_footprint_contains(dx, dy, r) {
                    continue;
                }
                let nx = cx as i32 + dx;
                let ny = cy as i32 + dy;
                if self.map.is_valid_coord(nx, ny) {
                    let (ux, uy) = (nx as u32, ny as u32);
                    if self.map.owner_id(ux, uy) == 0
                        && self.map.terrain[self.map.ref_id(ux, uy)].is_land()
                    {
                        self.set_tile_owner(ux, uy, pid);
                    }
                }
            }
        }
        if let Some(p) = self.player_mut(pid) {
            p.has_spawned = true;
            p.home = Some((cx, cy));
        }
    }

    pub fn spawn_player(&mut self, player: Player, cx: u32, cy: u32) {
        let pid = player.id;
        self.register_player(player);
        self.place_spawn(pid, cx, cy);
    }
    pub fn tick(&mut self) {
        if self.phase != GamePhase::Playing {
            return;
        }
        self.tick += 1;
    }
    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        let i = id as usize;
        if i < self.player_lookup.len() {
            self.player_lookup[i].and_then(|idx| self.players.get(idx))
        } else {
            None
        }
    }
    pub fn player_mut(&mut self, id: PlayerId) -> Option<&mut Player> {
        let i = id as usize;
        if i < self.player_lookup.len() {
            self.player_lookup[i].and_then(|idx| self.players.get_mut(idx))
        } else {
            None
        }
    }
    pub fn set_tile_owner(&mut self, x: u32, y: u32, new_owner: u16) {
        self.set_tile_owner_inner(x, y, new_owner, None, true);
    }

    /// Hands every tile owned by `pid` back to nobody.
    pub(crate) fn clear_player_tiles(&mut self, pid: u16) {
        // During deployment, a player's territory is confined to its spawn footprint.
        // Clear that bounded area instead of scanning every tile on the map on each move.
        if matches!(&self.phase, GamePhase::Spawning { .. })
            && let Some((cx, cy, expected_tiles)) = self
                .player(pid)
                .map(|player| (player.home, player.tile_count as usize))
                .and_then(|(home, count)| home.map(|(x, y)| (x, y, count)))
        {
            if expected_tiles == 0 {
                return;
            }
            let radius = self.spawn_radius();
            let side = (radius * 2 + 1) as usize;
            let mut owned = Vec::with_capacity(side * side);
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if !Self::spawn_footprint_contains(dx, dy, radius) {
                        continue;
                    }
                    let nx = cx as i32 + dx;
                    let ny = cy as i32 + dy;
                    if self.map.is_valid_coord(nx, ny) {
                        let (x, y) = (nx as u32, ny as u32);
                        if self.map.owner_id(x, y) == pid {
                            owned.push((x, y));
                        }
                    }
                }
            }
            if owned.len() == expected_tiles {
                for (x, y) in owned {
                    self.set_tile_owner(x, y, 0);
                }
                return;
            }
        }

        // Keep the exact fallback for any territory that is not a normal deploy footprint.
        let w = self.map.width;
        let owned: Vec<u32> = self
            .map
            .owner_states()
            .iter()
            .enumerate()
            .filter_map(|(i, &owner)| (owner == pid).then_some(i as u32))
            .collect();
        for i in owned {
            self.set_tile_owner(i % w, i / w, 0);
        }
    }

    pub(crate) fn set_tile_owner_for_execution(
        &mut self,
        x: u32,
        y: u32,
        new_owner: u16,
    ) -> (Vec<(u16, u32, u32)>, Option<TerritoryChange>) {
        let old_owner = self.map.owner_id(x, y);
        if old_owner == new_owner {
            return (Vec::new(), None);
        }
        let mut eliminated = Vec::new();
        self.set_tile_owner_inner(x, y, new_owner, Some(&mut eliminated), true);
        (
            eliminated,
            Some(TerritoryChange {
                x,
                y,
                old_owner,
                new_owner,
            }),
        )
    }

    pub(crate) fn capture_enclosed_component(
        &mut self,
        captor_id: u16,
        victim_id: u16,
        start: u32,
        component: &mut Vec<u32>,
        border_stamps: &mut [u32],
        border_stamp: u32,
        capture_boundary: &mut Vec<u32>,
        component_is_precomputed: bool,
    ) -> Vec<(u16, u32, u32)> {
        if self.map.width == 0
            || start as usize >= self.map.terrain.len()
            || captor_id == victim_id
            || !self.player(captor_id).is_some_and(|player| player.alive)
            || !self.player(victim_id).is_some_and(|player| player.alive)
        {
            return Vec::new();
        }
        let captor = self.player(captor_id).unwrap();
        let victim = self.player(victim_id).unwrap();
        let victim_tile_count = victim.tile_count as usize;
        let victim_sum_x = victim.sum_x;
        let victim_sum_y = victim.sum_y;
        if captor.alliances.contains(&victim_id)
            || victim.alliances.contains(&captor_id)
            || (captor.team.is_some() && captor.team == victim.team)
            || self
                .map
                .owner_id(start % self.map.width, start / self.map.width)
                != victim_id
        {
            return Vec::new();
        }

        let width = self.map.width;
        let mut eliminated = Vec::new();
        let has_coastal_founding = self
            .player(captor_id)
            .is_some_and(|player| player.leader.ability() == Ability::CoastalFounding);
        let mut captured_sum_x = 0u64;
        let mut captured_sum_y = 0u64;
        if component_is_precomputed {
            debug_assert_eq!(component.first().copied(), Some(start));
            if component.len() == victim_tile_count {
                // When the batch eliminates the whole player, its stored coordinate sums
                // already describe this component; skip another full tile pass.
                captured_sum_x = victim_sum_x;
                captured_sum_y = victim_sum_y;
            } else {
                for &tile in component.iter() {
                    captured_sum_x += u64::from(tile % width);
                    captured_sum_y += u64::from(tile / width);
                }
            }
        } else {
            // Discover first so ownership indexes and event storage can be updated in batches.
            component.clear();
            component.reserve(victim_tile_count);
            border_stamps[start as usize] = border_stamp;
            component.push(start);
            let mut cursor = 0;
            while cursor < component.len() {
                let tile = component[cursor];
                cursor += 1;
                captured_sum_x += u64::from(tile % width);
                captured_sum_y += u64::from(tile / width);
                let mut neighbors = [(0, 0); 4];
                let mut neighbor_count = 0;
                self.map
                    .for_each_neighbor4(tile % width, tile / width, |nx, ny| {
                        neighbors[neighbor_count] = (nx, ny);
                        neighbor_count += 1;
                    });
                for &(nx, ny) in neighbors.iter().take(neighbor_count) {
                    let neighbor = ny * width + nx;
                    if self.map.owner_id(nx, ny) != victim_id
                        || border_stamps[neighbor as usize] == border_stamp
                    {
                        continue;
                    }
                    border_stamps[neighbor as usize] = border_stamp;
                    component.push(neighbor);
                }
            }
        }

        let captured_count = component.len() as u32;
        self.map.dirty_tiles.reserve(component.len());
        let eliminates_victim = self
            .player(victim_id)
            .is_some_and(|player| player.alive && player.tile_count == captured_count);
        capture_boundary.clear();
        let victim_borders = &self.player(victim_id).unwrap().border_tiles;
        // Large enclosed components usually have a much smaller exposed perimeter.
        if component.len() >= 128 && victim_borders.count_ones() < component.len() {
            for tile in victim_borders.ones() {
                if border_stamps
                    .get(tile as usize)
                    .is_some_and(|&marked| marked == border_stamp)
                {
                    capture_boundary.push(tile);
                }
            }
        } else {
            for &tile in component.iter() {
                if victim_borders.contains(tile) {
                    capture_boundary.push(tile);
                }
            }
        }
        let mut coastal_tiles = Vec::new();
        self.map.set_owner_ids_batch(
            component,
            capture_boundary,
            victim_id,
            captor_id,
            border_stamps,
            border_stamp,
        );
        if has_coastal_founding {
            for &tile in component.iter() {
                let terrain = self.map.terrain[tile as usize];
                if terrain.is_land() && terrain.is_shoreline() {
                    coastal_tiles.push(tile);
                }
            }
        }
        if component.len() == 1 {
            let tile = component[0];
            self.events.push(GameEvent::TileCaptured {
                x: tile % width,
                y: tile / width,
                new_owner: captor_id,
                previous_owner: victim_id,
                troops: 0.0,
            });
        } else if let Some(&last_tile) = component.last() {
            self.events.push(GameEvent::TileCaptureBatch {
                last_x: last_tile % width,
                last_y: last_tile / width,
                new_owner: captor_id,
                previous_owner: victim_id,
                tile_count: captured_count,
                coastal_tiles,
            });
        }
        {
            let victim = self.player_mut(victim_id).unwrap();
            victim.sum_x = victim.sum_x.saturating_sub(captured_sum_x);
            victim.sum_y = victim.sum_y.saturating_sub(captured_sum_y);
            victim.tile_count = victim.tile_count.saturating_sub(captured_count);
        }
        {
            let captor = self.player_mut(captor_id).unwrap();
            captor.sum_x += captured_sum_x;
            captor.sum_y += captured_sum_y;
            captor.tile_count += captured_count;
            captor.max_tile_count = captor.max_tile_count.max(captor.tile_count);
            *captor.tile_conquests.entry(victim_id).or_insert(0) += captured_count;
        }
        if eliminates_victim && let Some(&last_tile) = component.last() {
            eliminated.push((victim_id, last_tile % width, last_tile / width));
        }

        // Only captured tiles that bordered their old owner can become a border after
        // annexation. Interior tiles had all eight neighbors in this four-connected
        // component, so they remain interior for the captor too.
        for &tile in capture_boundary.iter() {
            self.player_mut(victim_id).unwrap().border_remove(tile);
            let x = tile % width;
            let y = tile / width;
            let mut captor_is_border = false;
            let mut neighbors = [(0, 0); 8];
            let mut neighbor_count = 0;
            self.map.for_each_neighbor(x, y, |nx, ny| {
                neighbors[neighbor_count] = (nx, ny);
                neighbor_count += 1;
            });
            for &(nx, ny) in neighbors.iter().take(neighbor_count) {
                let neighbor = ny * width + nx;
                let neighbor_owner = self.map.owner_id(nx, ny);
                if neighbor_owner != captor_id {
                    captor_is_border = true;
                }
                match neighbor_owner {
                    owner if owner == victim_id => {
                        self.player_mut(victim_id).unwrap().border_insert(neighbor);
                    }
                    owner
                        if owner == captor_id
                            && border_stamps[neighbor as usize] != border_stamp =>
                    {
                        border_stamps[neighbor as usize] = border_stamp;
                        let is_border = self.map.is_border_tile(nx, ny, captor_id);
                        let captor = self.player_mut(captor_id).unwrap();
                        if is_border {
                            captor.border_insert(neighbor);
                        } else {
                            captor.border_remove(neighbor);
                        }
                    }
                    _ => {}
                }
            }
            let captor = self.player_mut(captor_id).unwrap();
            if captor_is_border {
                captor.border_insert(tile);
            } else {
                captor.border_remove(tile);
            }
        }
        eliminated
    }

    /// Transfers a small, prevalidated set of tiles through the same ownership and event path
    /// used by enclosed-component captures. The sorted index/owner input is deterministic.
    pub(crate) fn capture_tiles_for_execution(
        &mut self,
        previous_owner: u16,
        transfers: &[(u32, u16)],
    ) -> bool {
        if previous_owner == 0 || self.map.width == 0 || transfers.is_empty() {
            return false;
        }
        for (index, &(tile, new_owner)) in transfers.iter().enumerate() {
            if tile as usize >= self.map.terrain.len()
                || new_owner == 0
                || new_owner == previous_owner
                || self
                    .map
                    .owner_id(tile % self.map.width, tile / self.map.width)
                    != previous_owner
                || !self.player(new_owner).is_some_and(|player| player.alive)
                || transfers[..index].iter().any(|&(other, _)| other == tile)
            {
                return false;
            }
        }
        for &(tile, new_owner) in transfers {
            self.capture_tile_for_execution(previous_owner, tile, new_owner, 0.0, None, true);
        }
        true
    }

    fn capture_tile_for_execution(
        &mut self,
        previous_owner: u16,
        tile: u32,
        new_owner: u16,
        troops: f64,
        mut eliminated: Option<&mut Vec<(u16, u32, u32)>>,
        update_borders: bool,
    ) -> bool {
        if self.map.width == 0
            || tile as usize >= self.map.terrain.len()
            || self
                .map
                .owner_id(tile % self.map.width, tile / self.map.width)
                != previous_owner
        {
            return false;
        }
        let x = tile % self.map.width;
        let y = tile / self.map.width;
        self.events.push(GameEvent::TileCaptured {
            x,
            y,
            new_owner,
            previous_owner,
            troops,
        });
        self.set_tile_owner_inner(x, y, new_owner, eliminated.as_deref_mut(), update_borders);
        true
    }

    fn set_tile_owner_inner(
        &mut self,
        x: u32,
        y: u32,
        new_owner: u16,
        mut eliminated: Option<&mut Vec<(u16, u32, u32)>>,
        update_borders: bool,
    ) {
        let old_owner = self.map.owner_id(x, y);
        if old_owner == new_owner {
            return;
        }
        let eliminates_old_owner = new_owner != 0
            && old_owner != 0
            && self
                .player(old_owner)
                .is_some_and(|player| player.alive && player.tile_count == 1);
        let linear_idx = y * self.map.width + x;
        if old_owner != 0
            && let Some(p) = self.player_mut(old_owner)
        {
            p.sum_x = p.sum_x.saturating_sub(x as u64);
            p.sum_y = p.sum_y.saturating_sub(y as u64);
            p.tile_count = p.tile_count.saturating_sub(1);
            if update_borders {
                p.border_remove(linear_idx);
            }
        }
        if new_owner != 0
            && let Some(p) = self.player_mut(new_owner)
        {
            p.sum_x += x as u64;
            p.sum_y += y as u64;
            p.tile_count += 1;
            p.max_tile_count = p.max_tile_count.max(p.tile_count);
            if old_owner != 0 && old_owner != new_owner {
                *p.tile_conquests.entry(old_owner).or_insert(0) += 1;
            }
        }
        self.map.set_owner_id(x, y, new_owner);
        if eliminates_old_owner && let Some(eliminated) = eliminated.as_deref_mut() {
            eliminated.push((old_owner, x, y));
        }
        if !update_borders {
            return;
        }
        if new_owner != 0 {
            let is_border = self.map.is_border_tile(x, y, new_owner);
            if is_border && let Some(p) = self.player_mut(new_owner) {
                p.border_insert(linear_idx);
            }
        }

        let mut neighbors = [(0, 0); 8];
        let mut n_count = 0;
        self.map.for_each_neighbor(x, y, |nx, ny| {
            neighbors[n_count] = (nx, ny);
            n_count += 1;
        });

        for &(nx, ny) in neighbors.iter().take(n_count) {
            let n_owner = self.map.owner_id(nx, ny);
            let n_idx = ny * self.map.width + nx;
            if n_owner == old_owner && old_owner != 0 {
                if let Some(p) = self.player_mut(old_owner) {
                    p.border_insert(n_idx);
                }
            } else if n_owner == new_owner && new_owner != 0 {
                let ib = self.map.is_border_tile(nx, ny, new_owner);
                if !ib && let Some(p) = self.player_mut(new_owner) {
                    p.border_remove(n_idx);
                }
            }
        }
    }
}

#[cfg(test)]
mod naval_requirement_tests {
    use super::UnitType;

    #[test]
    fn naval_builds_unlock_at_the_first_port_level() {
        assert_eq!(UnitType::TradeShip.required_port_level(), 1);
        assert_eq!(UnitType::Warship.required_port_level(), 1);
    }

    #[test]
    fn trade_ships_do_not_use_military_capacity() {
        assert!(!UnitType::TradeShip.uses_military_capacity());
        assert!(UnitType::Warship.uses_military_capacity());
        assert!(UnitType::TransportShip.uses_military_capacity());
    }
}

#[cfg(test)]
mod match_summary_stats_tests {
    use super::{GameState, ffa_placement_for_contenders};
    use crate::game_config::GameConfig;
    use crate::player::Player;

    #[test]
    fn max_territory_keeps_the_high_water_mark_after_tiles_are_lost() {
        let config = GameConfig::default();
        let mut state = GameState::new(1, 5, 3, config.clone());
        state.map.terrain.fill(crate::map::MapTile::from_byte(0));
        state.register_player(Player::new_human(1, "One".into(), [1.0; 3], &config));
        state.register_player(Player::new_human(2, "Two".into(), [0.5; 3], &config));

        state.set_tile_owner(1, 1, 1);
        state.set_tile_owner(2, 1, 1);
        state.set_tile_owner(3, 1, 1);
        assert_eq!(state.player(1).unwrap().max_tile_count, 3);

        state.set_tile_owner(2, 1, 2);
        assert_eq!(state.player(1).unwrap().tile_count, 2);
        assert_eq!(state.player(1).unwrap().max_tile_count, 3);
        assert_eq!(state.player(2).unwrap().max_tile_count, 1);
    }

    #[test]
    fn ffa_placement_ranks_winner_then_live_tiles_then_eliminated_tick_with_exact_ties() {
        let contenders = vec![
            (1, true, 900, None),     // winner #1
            (2, true, 400, None),     // #2 living
            (3, true, 120, None),     // #3 living
            (4, false, 0, Some(350)), // #4 eliminated latest
            (5, false, 0, Some(200)), // #5 tied at tick 200
            (6, false, 0, Some(200)), // #5 tied at tick 200
            (7, false, 0, Some(100)), // #7 eliminated earliest
        ];
        assert_eq!(
            ffa_placement_for_contenders(Some(1), &contenders, 1),
            Some((1, 1, 7))
        );
        assert_eq!(
            ffa_placement_for_contenders(Some(1), &contenders, 2),
            Some((2, 1, 7))
        );
        assert_eq!(
            ffa_placement_for_contenders(Some(1), &contenders, 3),
            Some((3, 1, 7))
        );
        // Dead player's placement at tick 350 is immutable even before winner is declared
        assert_eq!(
            ffa_placement_for_contenders(None, &contenders, 4),
            Some((4, 1, 7))
        );
        assert_eq!(
            ffa_placement_for_contenders(Some(1), &contenders, 4),
            Some((4, 1, 7))
        );
        assert_eq!(
            ffa_placement_for_contenders(Some(1), &contenders, 5),
            Some((5, 2, 7))
        );
        assert_eq!(
            ffa_placement_for_contenders(Some(1), &contenders, 6),
            Some((5, 2, 7))
        );
        assert_eq!(
            ffa_placement_for_contenders(Some(1), &contenders, 7),
            Some((7, 1, 7))
        );
    }

    #[test]
    fn ffa_exit_placement_ranks_behind_remaining_living_contenders_and_updates_when_others_drop() {
        use super::ffa_exit_placement_iter;
        use crate::player::PlayerType;

        // 8 human contenders at tick 400: 6 alive (#1 has most tiles), 2 already eliminated.
        let initial = [
            (1, PlayerType::Human, true, 900, None), // leaving player currently leads tiles
            (2, PlayerType::Human, true, 700, None),
            (3, PlayerType::Human, true, 500, None),
            (4, PlayerType::Human, true, 400, None),
            (5, PlayerType::Human, true, 300, None),
            (6, PlayerType::Human, true, 100, None),
            (7, PlayerType::Human, false, 0, Some(300)),
            (8, PlayerType::Human, false, 0, Some(150)),
        ];
        // Leaving while 6 are alive drops you behind the 5 remaining survivors -> #6 of 8.
        assert_eq!(
            ffa_exit_placement_iter(None, true, 400, initial.iter().copied(), 1),
            Some((6, 1, 8))
        );

        // One second later player 6 resigns/is eliminated at tick 410 -> leaving player climbs to #5 of 8.
        let after_one_left = [
            (1, PlayerType::Human, true, 900, None),
            (2, PlayerType::Human, true, 700, None),
            (3, PlayerType::Human, true, 500, None),
            (4, PlayerType::Human, true, 400, None),
            (5, PlayerType::Human, true, 300, None),
            (6, PlayerType::Human, false, 0, Some(410)),
            (7, PlayerType::Human, false, 0, Some(300)),
            (8, PlayerType::Human, false, 0, Some(150)),
        ];
        assert_eq!(
            ffa_exit_placement_iter(None, true, 410, after_one_left.iter().copied(), 1),
            Some((5, 1, 8))
        );

        // Already-eliminated player keeps locked placement (#7 of 8), and winner keeps #1.
        assert_eq!(
            ffa_exit_placement_iter(None, true, 410, after_one_left.iter().copied(), 7),
            Some((7, 1, 8))
        );
        assert_eq!(
            ffa_exit_placement_iter(Some(1), true, 410, after_one_left.iter().copied(), 1),
            Some((1, 1, 8))
        );
    }
}

#[cfg(test)]
mod enclosed_component_benchmarks {
    use super::{GameEvent, GamePhase, GameState, Leader};
    use crate::engine::SowEngine;
    use crate::game_config::GameConfig;
    use crate::map::MapTile;
    use crate::player::Player;
    use crate::water_components::WaterComponents;
    use std::collections::HashSet;
    use std::hint::black_box;
    use std::time::Instant;

    const CAPTOR: u16 = 1;
    const VICTIM: u16 = 2;

    fn enclosure_fixture(side: u32, leave_gap: bool) -> (GameState, u32, (u32, u32)) {
        let width = side + 4;
        let config = GameConfig::default();
        let mut state = GameState::new(7, width, width, config.clone());
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x80));
        state.register_player(Player::new_human(
            CAPTOR,
            "Captor".into(),
            [1.0; 3],
            &config,
        ));
        state.register_player(Player::new_human(
            VICTIM,
            "Victim".into(),
            [0.5; 3],
            &config,
        ));

        for y in 1..=side + 2 {
            for x in 1..=side + 2 {
                let is_victim = (2..side + 2).contains(&x) && (2..side + 2).contains(&y);
                if is_victim {
                    state.set_tile_owner(x, y, VICTIM);
                } else if !leave_gap || (x, y) != (2, 1) {
                    state.set_tile_owner(x, y, CAPTOR);
                }
            }
        }
        state.map.dirty_tiles.clear();
        (state, 2 * width + 2, (2, 1))
    }

    #[test]
    fn enclosed_capture_batch_keeps_coastal_founding_tiles() {
        let (mut state, start, _) = enclosure_fixture(4, false);
        state.player_mut(CAPTOR).unwrap().leader = Leader::of("peter_the_great");
        let water = state.map.ref_id(1, 1);
        state.map.terrain[water] = MapTile::from_byte(0x20);
        state.map.compute_shorelines();

        let coastal_tile = state.map.ref_id(2, 2);
        assert!(state.map.terrain[coastal_tile as usize].is_shoreline());
        let mut component = Vec::new();
        let mut stamps = vec![0; state.map.terrain.len()];
        let mut capture_boundary = Vec::new();
        state.capture_enclosed_component(
            CAPTOR,
            VICTIM,
            start,
            &mut component,
            &mut stamps,
            1,
            &mut capture_boundary,
            false,
        );

        let batch = state.events.iter().find_map(|event| match event {
            GameEvent::TileCaptureBatch {
                tile_count,
                coastal_tiles,
                ..
            } => Some((*tile_count, coastal_tiles)),
            _ => None,
        });
        let (tile_count, coastal_tiles) = batch.unwrap();
        assert_eq!(tile_count, 16);
        assert_eq!(coastal_tiles.as_slice(), &[coastal_tile as u32]);
    }

    fn legacy_capture_enclosed_component(
        state: &mut GameState,
        captor_id: u16,
        victim_id: u16,
        start: u32,
    ) -> Vec<(u16, u32, u32)> {
        let width = state.map.width;
        if width == 0
            || start as usize >= state.map.terrain.len()
            || captor_id == victim_id
            || !state.player(captor_id).is_some_and(|player| player.alive)
            || !state.player(victim_id).is_some_and(|player| player.alive)
        {
            return Vec::new();
        }
        let captor = state.player(captor_id).unwrap();
        let victim = state.player(victim_id).unwrap();
        if captor.alliances.contains(&victim_id)
            || victim.alliances.contains(&captor_id)
            || (captor.team.is_some() && captor.team == victim.team)
            || state.map.owner_id(start % width, start / width) != victim_id
        {
            return Vec::new();
        }

        let mut component = vec![start];
        let mut seen = HashSet::from([start]);
        let mut cursor = 0;
        while cursor < component.len() {
            let tile = component[cursor];
            cursor += 1;
            state
                .map
                .for_each_neighbor4(tile % width, tile / width, |nx, ny| {
                    let neighbor = ny * width + nx;
                    if state.map.owner_id(nx, ny) == victim_id && seen.insert(neighbor) {
                        component.push(neighbor);
                    }
                });
        }

        let mut eliminated = Vec::new();
        for tile in component {
            state.capture_tile_for_execution(
                victim_id,
                tile,
                captor_id,
                0.0,
                Some(&mut eliminated),
                true,
            );
        }
        eliminated
    }

    fn assert_capture_results_match(
        old: &mut GameState,
        new: &mut GameState,
        old_eliminated: &[(u16, u32, u32)],
        new_eliminated: &[(u16, u32, u32)],
    ) {
        assert_eq!(old_eliminated, new_eliminated);
        let capture_summary = |events: &[GameEvent]| {
            let mut tile_count = 0u32;
            let mut last_capture = None;
            let mut other_events = Vec::new();
            for event in events {
                if let Some(summary) = event.tile_capture_summary() {
                    tile_count += summary.tile_count;
                    last_capture = Some((
                        summary.new_owner,
                        summary.previous_owner,
                        summary.last_x,
                        summary.last_y,
                    ));
                } else {
                    other_events.push(event.clone());
                }
            }
            (tile_count, last_capture, other_events)
        };
        let old_capture = capture_summary(&old.events);
        let new_capture = capture_summary(&new.events);
        assert_eq!(old_capture.0, new_capture.0);
        assert_eq!(old_capture.1, new_capture.1);
        assert_eq!(old_capture.2, new_capture.2);
        assert_eq!(old.map.owner_states(), new.map.owner_states());
        assert_eq!(old.map.dirty_tiles, new.map.dirty_tiles);
        for player_id in [CAPTOR, VICTIM] {
            let old_neighbors = old.map.neighbor_entries(player_id).to_vec();
            let new_neighbors = new.map.neighbor_entries(player_id).to_vec();
            assert_eq!(old_neighbors, new_neighbors);
            let old_player = old.player(player_id).unwrap();
            let new_player = new.player(player_id).unwrap();
            assert_eq!(old_player.tile_count, new_player.tile_count);
            assert_eq!(old_player.sum_x, new_player.sum_x);
            assert_eq!(old_player.sum_y, new_player.sum_y);
            assert_eq!(old_player.border_tiles, new_player.border_tiles);
            assert_eq!(old_player.tile_conquests, new_player.tile_conquests);
        }
    }

    fn median_and_p95(values: &mut [u128]) -> (u128, u128) {
        values.sort_unstable();
        let p95 = (values.len() * 95).div_ceil(100).saturating_sub(1);
        (values[values.len() / 2], values[p95])
    }

    fn captured_tile_count(events: &[GameEvent]) -> u32 {
        events
            .iter()
            .filter_map(GameEvent::tile_capture_summary)
            .map(|summary| summary.tile_count)
            .sum()
    }

    #[test]
    #[ignore = "release wall-clock benchmark; run with cargo test --release -p sow-core --lib enclosed_component_capture_benchmark -- --ignored --nocapture --test-threads=1"]
    fn enclosed_component_capture_benchmark() {
        const WARMUP: usize = 5;
        const SAMPLES: usize = 41;

        for side in [32, 128, 256, 448] {
            let (template, start, _) = enclosure_fixture(side, false);
            let tile_count = side as usize * side as usize;

            let mut old = template.clone();
            let mut new = template.clone();
            old.events.reserve(tile_count);
            old.map.dirty_tiles.reserve(tile_count);
            new.events.reserve(tile_count);
            new.map.dirty_tiles.reserve(tile_count);
            let mut scratch = Vec::with_capacity(tile_count);
            let mut border_stamps = vec![0; template.map.terrain.len()];
            let mut capture_boundary = Vec::new();
            let old_eliminated = legacy_capture_enclosed_component(&mut old, CAPTOR, VICTIM, start);
            let new_eliminated = new.capture_enclosed_component(
                CAPTOR,
                VICTIM,
                start,
                &mut scratch,
                &mut border_stamps,
                1,
                &mut capture_boundary,
                false,
            );
            assert_capture_results_match(&mut old, &mut new, &old_eliminated, &new_eliminated);

            let mut old_samples = Vec::with_capacity(SAMPLES);
            let mut new_samples = Vec::with_capacity(SAMPLES);
            let mut capture_boundary = Vec::new();
            for sample in 0..WARMUP + SAMPLES {
                let mut old_state = template.clone();
                let mut new_state = template.clone();
                old_state.events.reserve(tile_count);
                old_state.map.dirty_tiles.reserve(tile_count);
                new_state.events.reserve(tile_count);
                new_state.map.dirty_tiles.reserve(tile_count);
                let mut queue = Vec::with_capacity(tile_count);
                let mut border_stamps = vec![0; template.map.terrain.len()];

                let (old_elapsed, new_elapsed) = if sample % 2 == 0 {
                    let started = Instant::now();
                    let eliminated =
                        legacy_capture_enclosed_component(&mut old_state, CAPTOR, VICTIM, start);
                    let old_elapsed = started.elapsed().as_nanos();
                    black_box((&old_state, eliminated));

                    let started = Instant::now();
                    let eliminated = new_state.capture_enclosed_component(
                        CAPTOR,
                        VICTIM,
                        start,
                        &mut queue,
                        &mut border_stamps,
                        1,
                        &mut capture_boundary,
                        false,
                    );
                    let new_elapsed = started.elapsed().as_nanos();
                    black_box((&new_state, eliminated));
                    (old_elapsed, new_elapsed)
                } else {
                    let started = Instant::now();
                    let eliminated = new_state.capture_enclosed_component(
                        CAPTOR,
                        VICTIM,
                        start,
                        &mut queue,
                        &mut border_stamps,
                        1,
                        &mut capture_boundary,
                        false,
                    );
                    let new_elapsed = started.elapsed().as_nanos();
                    black_box((&new_state, eliminated));

                    let started = Instant::now();
                    let eliminated =
                        legacy_capture_enclosed_component(&mut old_state, CAPTOR, VICTIM, start);
                    let old_elapsed = started.elapsed().as_nanos();
                    black_box((&old_state, eliminated));
                    (old_elapsed, new_elapsed)
                };

                assert_eq!(old_state.player(VICTIM).unwrap().tile_count, 0);
                assert_eq!(new_state.player(VICTIM).unwrap().tile_count, 0);
                if sample >= WARMUP {
                    old_samples.push(old_elapsed);
                    new_samples.push(new_elapsed);
                }
            }

            let (old_median, old_p95) = median_and_p95(&mut old_samples);
            let (new_median, new_p95) = median_and_p95(&mut new_samples);
            println!(
                "enclosed capture side={side} tiles={tile_count}: legacy median={}ns p95={}ns; reused-scratch median={}ns p95={}ns",
                old_median, old_p95, new_median, new_p95
            );
        }
    }

    #[test]
    #[ignore = "release wall-clock benchmark; run with cargo test --release -p sow-core --lib surrounded_annexation_end_to_end_benchmark -- --ignored --nocapture --test-threads=1"]
    fn surrounded_annexation_end_to_end_benchmark() {
        const WARMUP: usize = 5;
        const SAMPLES: usize = 41;

        for side in [32, 128, 256, 448] {
            let (mut state, _, gap) = enclosure_fixture(side, true);
            let (_, change) = state.set_tile_owner_for_execution(gap.0, gap.1, CAPTOR);
            let change = change.unwrap();
            let mut template = SowEngine::new(state, WaterComponents::default());
            template.state.tick = 8;
            template.state.map.dirty_tiles.clear();
            let map_len = template.state.map.terrain.len();
            let tile_count = side as usize * side as usize;
            template.enclosure_scratch.ensure_len(map_len);

            let mut samples = Vec::with_capacity(SAMPLES);
            for sample in 0..WARMUP + SAMPLES {
                let mut engine = template.clone();
                engine.enclosure_scratch.ensure_len(map_len);
                engine.state.map.dirty_tiles.reserve(tile_count);
                let started = Instant::now();
                let eliminated = engine.annex_enclosed_components(vec![change]);
                let elapsed = started.elapsed().as_nanos();
                assert_eq!(eliminated.len(), 1);
                black_box((&engine, eliminated));
                assert_eq!(engine.state.player(VICTIM).unwrap().tile_count, 0);
                assert_eq!(captured_tile_count(&engine.state.events), tile_count as u32);
                if sample >= WARMUP {
                    samples.push(elapsed);
                }
            }
            let (median, p95) = median_and_p95(&mut samples);
            println!(
                "surrounded annex side={side} tiles={tile_count}: median={median}ns p95={p95}ns"
            );
        }
    }
}
