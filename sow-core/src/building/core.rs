use super::placement::{BuildingFootprint, hex_distance};
use crate::game::{BuildingKind, CityArsenalKind};
use crate::rng::stable_tile_sample;
use serde::{Deserialize, Serialize};

/// Maximum Euclidean tile distance used when connecting railway stations.
pub const RAILWAY_LINK_DISTANCE: u32 = 72;
/// ponytail: cap station candidates per station at 64; keep nearest candidates when a cell is dense.
pub const RAILWAY_MAX_CANDIDATES_PER_STATION: usize = 64;
/// Maximum rail path length for an edge or a Trading Post delivery route.
pub const RAILWAY_MAX_ROUTE_DISTANCE: u32 = 102;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RailwayLink {
    pub from_building_id: u64,
    pub to_building_id: u64,
    pub from_tile: u32,
    pub owner_id: u16,
    pub level: u8,
    #[serde(default)]
    pub distance: u32,
    /// Building and junction node IDs from this Trading Post to the destination.
    #[serde(default)]
    pub station_path: std::sync::Arc<[u64]>,
    /// Turn points for the complete trip, retained if the network is rebuilt mid-trip.
    #[serde(default)]
    pub route_path: std::sync::Arc<[u32]>,
    /// Lengths of the rail segments between consecutive station_path nodes.
    #[serde(default)]
    pub station_path_edge_distances: std::sync::Arc<[u16]>,
    /// Active buildings counted at departure, including the origin stop on return.
    #[serde(default)]
    pub station_stop_count: u16,
    pub period_ticks: u32,
    pub opened_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RailwayTrack {
    pub from_node_id: u64,
    pub to_node_id: u64,
    /// Turn points along a land path. Endpoints are included. Shared so publishing the
    /// network to snapshots copies pointers, not tiles; serializes like a `Vec<u32>`.
    pub path: std::sync::Arc<[u32]>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeRouteProgress {
    /// Last arrived stop, or route endpoint from which the current leg departed.
    #[serde(default)]
    pub from_station_index: u16,
    pub next_station_index: u16,
    pub returning: bool,
    /// The cart must reach an active destination to pay its origin on return.
    #[serde(default)]
    pub reached_destination: bool,
    pub next_arrival_tick: u64,
    /// Fractional tick carry keeps many stop arrivals aligned to the trip period.
    #[serde(default)]
    pub tick_remainder_micros: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingTradeRoute {
    /// `true` distinguishes a pending removal (`route == None`) from no change.
    #[serde(default)]
    pub changed: bool,
    #[serde(default)]
    pub route: Option<RailwayLink>,
}

/// Maximum number of warships that can be queued at a single Port.
pub const MAX_WARSHIP_QUEUE: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityArsenalBuild {
    pub kind: CityArsenalKind,
    pub ticks_until_complete: u32,
    pub total_ticks: u32,
    #[serde(default)]
    pub warship_source_tile: Option<u32>,
    #[serde(default)]
    pub warship_target_tile: Option<u32>,
    #[serde(default)]
    pub paid_gold_bits: u64,
}

impl CityArsenalBuild {
    #[inline]
    pub fn paid_gold(self) -> f64 {
        f64::from_bits(self.paid_gold_bits)
    }

    #[inline]
    pub fn set_paid_gold(&mut self, gold: f64) {
        self.paid_gold_bits = gold.to_bits();
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityArsenalState {
    pub has_anti_nuke: bool,
    pub nuke_ready: bool,
    pub arsenal_build: Option<CityArsenalBuild>,
    #[serde(default)]
    pub warship_queue: Vec<CityArsenalBuild>,
}

impl CityArsenalState {
    #[inline]
    pub fn is_building(&self) -> bool {
        self.arsenal_build.is_some() || !self.warship_queue.is_empty()
    }

    #[inline]
    pub fn warship_queue_len(&self) -> usize {
        self.warship_queue.len()
            + usize::from(
                self.arsenal_build
                    .is_some_and(|b| b.kind == CityArsenalKind::Warship),
            )
    }

    #[inline]
    pub fn active_warship_build(&self) -> Option<CityArsenalBuild> {
        self.warship_queue.first().copied().or_else(|| {
            self.arsenal_build
                .filter(|b| b.kind == CityArsenalKind::Warship)
        })
    }

    /// Migrates a legacy single-slot `arsenal_build` Warship into `warship_queue[0]`.
    #[inline]
    pub fn normalize_legacy_warship(&mut self) {
        if let Some(build) = self.arsenal_build
            && build.kind == CityArsenalKind::Warship
        {
            self.arsenal_build = None;
            self.warship_queue.insert(0, build);
        }
    }
}

fn compute_city_visual_level(
    items: impl Iterator<Item = (u32, BuildingKind, u8)>,
    tile_idx: u32,
) -> u8 {
    items
        .filter(|(tile, kind, _)| *tile == tile_idx && *kind == BuildingKind::City)
        .map(|(_, _, level)| level)
        .max()
        .unwrap_or(0)
}

/// City map art uses its completed tier; levels above four reuse the level-four sprite.
#[inline]
pub fn city_visual_level(buildings: &[Building], tile_idx: u32) -> u8 {
    compute_city_visual_level(
        buildings
            .iter()
            .map(|b| (b.tile_idx, b.kind, b.active_level())),
        tile_idx,
    )
}

#[inline]
/// Upgrade time grows in a straight line from level 2 to level 8: a City takes 10 s to 30 s,
/// every other kind 8 s to 24 s (100 ms ticks). Foundations keep their own build time.
pub fn upgrade_duration_ticks(kind: BuildingKind, target_level: u8) -> u32 {
    let (first, last) = if kind == BuildingKind::City {
        (100, 300)
    } else {
        (80, 240)
    };
    let step = u32::from(target_level.clamp(2, 8) - 2);
    first + (last - first) * step / 6
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Building {
    pub id: u64,
    pub owner_id: u16,
    /// Linear index `y * width + x`.
    pub tile_idx: u32,
    pub kind: BuildingKind,
    pub level: u8,
    pub under_construction: bool,
    pub ticks_until_complete: u32,
    /// Levels the current owner received without separate upgrades: the founding, capture or
    /// grant level. Only this base falls off with buildings owned;
    /// levels above it were paid for and always pay in full.
    pub base_level: u8,
}

impl Building {
    #[inline]
    pub fn active_level(&self) -> u8 {
        if self.under_construction {
            self.level.saturating_sub(1)
        } else {
            self.level
        }
    }

    #[inline]
    pub fn defense_range_cfg(&self, cfg: &crate::game_config::GameConfig) -> i32 {
        if self.kind == BuildingKind::Tower && !self.under_construction {
            tower_range_for_level(self.active_level(), cfg, 1.0)
        } else {
            0
        }
    }
}

/// Tower range uses the same base, level increments, and owner multipliers in
/// combat and every client range display.
/// Widest reach: 28 base tiles × 1.5 from the strongest hero × 1.5 from the Era perk.
pub(crate) const MAX_TOWER_REACH: u32 = 63;

#[inline]
pub fn tower_range_for_level(
    level: u8,
    cfg: &crate::game_config::GameConfig,
    range_multiplier: f64,
) -> i32 {
    if level == 0 {
        return 0;
    }
    let base = cfg.tower_range.round().clamp(0.0, 20.0) as i32;
    let through_level_four = i32::from(level.saturating_sub(1).min(3)) * 2;
    let late_upgrade_bonus = i32::from(level.saturating_sub(4)) * 4;
    let range = (base + through_level_four + late_upgrade_bonus).min(28);
    (f64::from(range) * range_multiplier).round() as i32
}

/// Gold curve shared by the Factory's steady income and the Trading Post's cart cargo.
pub fn gold_building_level_weight(level: u8) -> f64 {
    [0.0, 1.0, 3.75, 8.25, 17.25, 65.25, 161.25, 353.25, 737.25][usize::from(level.min(8))]
}

/// Staged cart/train travel speed multiplier per TradingPost level (`1..=8`).
pub fn trading_post_speed_multiplier(level: u8) -> f64 {
    [1.0, 1.0, 1.15, 1.32, 1.52, 1.75, 2.05, 2.45, 2.90][usize::from(level.min(8))]
}

pub const fn cart_stop_multiplier(kind: BuildingKind) -> f64 {
    match kind {
        BuildingKind::TradingPost | BuildingKind::Factory => 1.50,
        BuildingKind::Port => 1.25,
        BuildingKind::City => 1.00,
        BuildingKind::Farm => 0.75,
        BuildingKind::MilitaryCamp => 0.50,
        BuildingKind::Tower => 0.25,
        BuildingKind::SAM | BuildingKind::MissileSilo => 0.0,
    }
}

/// Linear premium from 1x at zero distance to almost 2x at the legal L-route maximum.
pub fn railway_distance_bonus(distance: u32) -> f64 {
    let max_route_distance = (f64::from(RAILWAY_LINK_DISTANCE) * std::f64::consts::SQRT_2).ceil();
    1.0 + (f64::from(distance) / max_route_distance).clamp(0.0, 1.0)
}

/// Gold a cart leaves at one stop. Each trip carries the Trading Post's rate for the whole
/// round trip, scaled by its level and route length, split across its stops and weighted by
/// the stop's kind. Faster carts pay the same gold per second in more frequent bursts.
pub fn cart_stop_gold(
    kind: BuildingKind,
    link: &RailwayLink,
    cfg: &crate::game_config::GameConfig,
) -> f64 {
    if link.station_stop_count == 0 || link.period_ticks == 0 {
        return 0.0;
    }
    let cargo = cfg.per_tick(f64::from(link.period_ticks))
        * cfg.trading_post_gold_income
        * gold_building_level_weight(link.level)
        * railway_distance_bonus(link.distance);
    cargo / f64::from(link.station_stop_count) * cart_stop_multiplier(kind)
}

pub fn military_camp_troop_level_weight(level: u8) -> f64 {
    [0.0, 1.0, 3.5, 8.0, 17.0, 53.0, 125.0, 269.0, 557.0][usize::from(level.min(8))]
}

pub fn farm_troop_level_weight(level: u8) -> f64 {
    [0.0, 1.0, 3.0, 6.5, 13.5, 38.0, 88.0, 188.0, 388.0][usize::from(level.min(8))]
}

pub fn port_income_level_weight(level: u8) -> f64 {
    [0.0, 1.0, 3.5, 8.0, 17.0, 49.0, 141.0, 353.0, 777.0][usize::from(level.min(8))]
}

/// City capacity weights use stronger marginal gains than city income so upgrades
/// keep the City's reserve advantage over newly built level-one structures.
pub fn city_capacity_level_weight(level: u8) -> f64 {
    [0.0, 1.0, 3.5, 7.25, 13.25, 43.25, 103.25, 223.25, 463.25][usize::from(level.min(8))]
}

pub fn city_upgrade_reinforcements(level: u8, base_capacity: f64) -> f64 {
    match level {
        5 => return 100_000.0,
        6 => return 350_000.0,
        7 => return 1_000_000.0,
        8 => return 2_000_000.0,
        _ => {}
    }
    let share = match level {
        2 => 0.20,
        3 => 0.30,
        4 => 0.40,
        _ => return 0.0,
    };
    let capacity_added = city_capacity_level_weight(level) - city_capacity_level_weight(level - 1);
    share * capacity_added * base_capacity
}

pub fn tower_capture_weight(level: u8) -> f64 {
    [0.0, 0.5, 0.8, 1.1, 1.5, 2.0, 2.6, 3.3, 4.0][usize::from(level.min(8))]
}

/// Cap on tower priority deferral in priority points (~40 ticks of +4 aging,
/// ≈4 s at the default 100 ms tick): diversion delays seconds, not minutes.
const TOWER_PRIORITY_DEFERRAL_CAP: f64 = 160.0;

pub const NUCLEAR_CITY_LEVEL: u8 = 6;

pub fn nuclear_city_level(campaign: bool) -> u8 {
    if campaign { 4 } else { NUCLEAR_CITY_LEVEL }
}

pub fn camp_capture_level_weight(level: u8) -> f64 {
    [0.0, 2.0, 4.0, 6.5, 9.5, 13.0, 16.5, 20.5, 25.0][usize::from(level.min(8))]
}

pub fn camp_conquest_multiplier(points: f64) -> f64 {
    1.0 + points.max(0.0) / 300.0
}

pub fn player_has_nuclear_launch_city(
    buildings: &[Building],
    owner_id: u16,
    campaign: bool,
) -> bool {
    has_nuclear_launch_city(
        buildings
            .iter()
            .map(|building| (building.owner_id, building.kind, building.active_level())),
        owner_id,
        campaign,
    )
}

pub fn snapshot_has_nuclear_launch_city(
    buildings: &[crate::protocol::BuildingSnapshot],
    owner_id: u16,
    campaign: bool,
) -> bool {
    has_nuclear_launch_city(
        buildings
            .iter()
            .map(|building| (building.owner_id, building.kind, building.active_level())),
        owner_id,
        campaign,
    )
}

fn has_nuclear_launch_city(
    buildings: impl Iterator<Item = (u16, BuildingKind, u8)>,
    owner_id: u16,
    _campaign: bool,
) -> bool {
    buildings.into_iter().any(|(owner, kind, level)| {
        owner == owner_id
            && ((kind == BuildingKind::MilitaryCamp && level >= BuildingKind::STRATEGIC_LEVEL)
                || (kind == BuildingKind::MissileSilo && level > 0))
    })
}

pub fn city_income_level_weight(level: u8) -> f64 {
    [0.0, 1.0, 2.5, 4.75, 8.125, 14.875, 28.375, 55.375, 109.375][usize::from(level.min(8))]
}

/// Gold progression keeps N2 at its current weight, then grows 2.2x per upgrade
/// so a higher-tier City beats two buildings of the previous tier for gold output.
pub fn city_gold_level_weight(level: u8) -> f64 {
    gold_upgrade_level_weight(level)
}

/// The Camp's secondary gold income follows the same upgrade curve as City gold.
pub fn military_camp_gold_level_weight(level: u8) -> f64 {
    gold_upgrade_level_weight(level)
}

/// A Farm houses this share of a same-level City's troop capacity: Farms are population.
pub const FARM_CITY_CAPACITY_SHARE: f64 = 0.25;

fn gold_upgrade_level_weight(level: u8) -> f64 {
    match level.min(8) {
        0 => 0.0,
        1 => 1.0,
        2 => 2.5,
        level => 2.5 * 2.2_f64.powi(i32::from(level - 2)),
    }
}

pub fn income_level_weight(level: u8) -> f64 {
    (0..level).map(|n| 1.5_f64.powi(i32::from(n))).sum()
}

pub fn tower_defense_weight(level: u8, cfg: &crate::game_config::GameConfig) -> f64 {
    if cfg.progressive_defense_upgrades {
        income_level_weight(level)
    } else {
        f64::from(level)
    }
}

/// Capacity starts with a non-City building's first completed upgrade, not its foundation.
pub fn district_capacity_level_weight(level: u8) -> f64 {
    income_level_weight(level.saturating_sub(1))
}

/// Role-weighted troop capacity multiplier for districts that house troops.
pub fn district_capacity_weight_for_kind(kind: BuildingKind, level: u8) -> f64 {
    let base = income_level_weight(level);
    match kind {
        BuildingKind::MilitaryCamp => base * 2.0,
        BuildingKind::Port => base * 0.5,
        _ => 0.0,
    }
}

/// Rank `r` (1-based, largest base first) keeps `1/√r` of a building's base value.
/// Returns the summed share of ranks `1..=n`.
fn rank_share_sum(n: u32) -> f64 {
    // Prefix sums built in the same order as summing `1..=n`, so lookups are bit-identical.
    static EXACT: std::sync::LazyLock<[f64; 65]> = std::sync::LazyLock::new(|| {
        let mut sums = [0.0; 65];
        for rank in 1..=64u32 {
            sums[rank as usize] = sums[rank as usize - 1] + 1.0 / f64::from(rank).sqrt();
        }
        sums
    });
    if n <= 64 {
        return EXACT[n as usize];
    }
    // Euler-Maclaurin tail; differs from the exact sum by under 1e-6 at n = 65.
    const ZETA_HALF: f64 = -1.460_354_508_809_586_8;
    let root = f64::from(n).sqrt();
    2.0 * root + ZETA_HALF + 0.5 / root - 1.0 / (24.0 * f64::from(n) * root)
}

/// Summed rank share of every base-level group, largest base first.
fn base_group_shares(counts: &[u16; 9]) -> [f64; 9] {
    let mut shares = [0.0; 9];
    let mut ranked = 0u32;
    let mut before = 0.0;
    for level in (1..=8).rev() {
        if counts[level] == 0 {
            continue;
        }
        ranked += u32::from(counts[level]);
        let after = rank_share_sum(ranked);
        shares[level] = after - before;
        before = after;
    }
    shares
}

/// How much of one building's unpaid base still pays, given the owner's other buildings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BaseFalloff {
    pub base_level: u8,
    /// Average rank share of the buildings in this base-level group, `0..=1`.
    pub share: f64,
    /// Share of the whole output paid while a captured building recovers, `0..=1`.
    pub recovery: f64,
}

impl BaseFalloff {
    pub const FULL: Self = Self {
        base_level: 1,
        share: 1.0,
        recovery: 1.0,
    };

    /// `weight(level)` with the base part scaled by its rank share and paid levels in full.
    #[inline]
    pub fn weight(self, level: u8, weight: impl Fn(u8) -> f64) -> f64 {
        if level == 0 {
            return 0.0;
        }
        let base = self.base_level.clamp(1, level);
        (weight(level) - weight(base) * (1.0 - self.share)) * self.recovery
    }
}

/// A building held by someone other than its builder, the last player to found or upgrade it.
/// Its output starts at `CAPTURE_START_SHARE` and climbs back to full over one minute, or at
/// once when the captor finishes an upgrade (which drops this record). See
/// `docs/building-yield.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapturedBuilding {
    pub builder_id: u16,
    /// The builder's own unpaid base, given back if they retake it.
    pub builder_base: u8,
    /// Construction the previous owner paid for is still running; finishing it proves nothing.
    pub inherited_work: bool,
    pub since_tick: u64,
}

/// Share of its normal output a building pays the moment it is captured.
const CAPTURE_START_SHARE: f64 = 0.3;
/// Recovery moves once per beat (one second), at the same ticks for every building, so many
/// captures share one refresh of the building totals.
pub(crate) const CAPTURE_BEAT_TICKS: u64 = 10;
const CAPTURE_RECOVERY_BEATS: u64 = 60;

impl CapturedBuilding {
    fn beats(&self, tick: u64) -> u64 {
        (tick / CAPTURE_BEAT_TICKS)
            .saturating_sub(self.since_tick / CAPTURE_BEAT_TICKS)
            .min(CAPTURE_RECOVERY_BEATS)
    }

    /// Whole seconds until full output; 0 once recovered.
    pub fn seconds_left(&self, tick: u64) -> u32 {
        (CAPTURE_RECOVERY_BEATS - self.beats(tick)) as u32
    }

    /// Progress towards full output, `0..=1`.
    pub fn progress(&self, tick: u64) -> f64 {
        self.beats(tick) as f64 / CAPTURE_RECOVERY_BEATS as f64
    }

    /// Share of its normal output the building pays at `tick`.
    pub fn recovery(&self, tick: u64) -> f64 {
        if self.seconds_left(tick) == 0 {
            1.0
        } else {
            CAPTURE_START_SHARE + (1.0 - CAPTURE_START_SHARE) * self.progress(tick)
        }
    }
}

/// Per-player totals for income / fleet gates (only **ready** structures count).
/// Weight fields hold effective values: paid levels in full plus each base at its rank share.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BuildingAggregate {
    pub highest_city_level: u8,
    pub camp_conquest_weight: f64,
    pub city_levels: u32,
    pub tower_levels: u32,
    pub trading_post_levels: u32,
    pub port_levels: u32,
    pub port_fleet_slots: u32,
    pub military_camp_levels: u32,
    pub farm_levels: u32,
    pub factory_levels: u32,
    pub sam_levels: u32,
    pub silo_levels: u32,
    pub military_camp_troop_level_weight: f64,
    pub military_camp_gold_level_weight: f64,
    pub farm_troop_level_weight: f64,
    /// Farm troop capacity, in City capacity weight.
    pub farm_capacity_level_weight: f64,
    pub factory_gold_level_weight: f64,
    pub port_income_level_weight: f64,
    /// Trading Post gold weight.
    pub trading_post_income_level_weight: f64,
    /// City troop income weight.
    pub city_income_level_weight: f64,
    /// City gold weight, kept separate from troop production.
    pub city_gold_level_weight: f64,
    /// City troop capacity continues growing beyond the level-four income cap.
    pub city_capacity_level_weight: f64,
    /// Port levels used by hero-only income bonuses, capped at level four each.
    pub port_hero_level_weight: f64,
    /// Trading Post levels used by hero-only troop income.
    pub trading_post_hero_level_weight: f64,
    /// Ready buildings per kind by `base_level`, the input to the rank falloff.
    pub base_level_counts: [[u16; 9]; crate::game::BUILDING_KIND_COUNT],
    /// Shared small capacity bonus from completed non-City upgrades.
    pub district_capacity_level_weight: f64,
    pub has_completed_port: bool,
    /// Ready Cities, retained for AI and railway calculations.
    pub ready_city_count: u32,
    /// Ready trading_posts only.
    pub ready_trading_post_count: u32,
    /// Total instances per kind, **including** under construction (for bot build quotas).
    pub count_city: u32,
    pub count_tower: u32,
    pub count_trading_post: u32,
    pub count_port: u32,
    pub count_military_camp: u32,
    pub count_farm: u32,
    pub count_factory: u32,
    pub count_sam: u32,
    pub count_silo: u32,
}

impl BuildingAggregate {
    #[inline]
    pub fn total_structures_of_kind(self, kind: BuildingKind) -> u32 {
        match kind {
            BuildingKind::City => self.count_city,
            BuildingKind::Tower => self.count_tower,
            BuildingKind::TradingPost => self.count_trading_post,
            BuildingKind::Port => self.count_port,
            BuildingKind::MilitaryCamp => self.count_military_camp,
            BuildingKind::Farm => self.count_farm,
            BuildingKind::Factory => self.count_factory,
            BuildingKind::SAM => self.count_sam,
            BuildingKind::MissileSilo => self.count_silo,
        }
    }

}

impl BuildingAggregate {
    /// Falloff for one ready building of `kind` whose unpaid base is `base_level`.
    pub fn base_falloff(&self, kind: BuildingKind, base_level: u8) -> BaseFalloff {
        let counts = &self.base_level_counts[kind as usize];
        let base_level = base_level.clamp(1, 8);
        let count = counts[usize::from(base_level)];
        if count == 0 {
            return BaseFalloff::FULL;
        }
        BaseFalloff {
            base_level,
            share: base_group_shares(counts)[usize::from(base_level)] / f64::from(count),
            recovery: 1.0,
        }
    }

    /// Takes back what a recovering captured building does not pay yet. Call it once every
    /// building is counted, so the building already has its final rank share.
    pub(crate) fn hold_back_captured(&mut self, b: &Building, recovery: f64) {
        let level = b.active_level();
        if level == 0 {
            return;
        }
        let falloff = self.base_falloff(b.kind, b.base_level.clamp(1, level));
        self.add_weights(b.kind, &|weight| {
            falloff.weight(level, weight) * (recovery - 1.0)
        });
    }

    /// Incrementally folds a single `Building` into this owner's aggregate summary.
    pub fn add_building(&mut self, b: Building) {
        let Some((kind, base, active_lvl)) = self.add_building_counts(b) else {
            return;
        };
        // Paid levels add in full; the unpaid base joins its kind's rank falloff, which
        // re-ranks only that kind's base groups. Adding a building never lowers a total.
        let counts = &mut self.base_level_counts[kind as usize];
        let before = base_group_shares(counts);
        counts[usize::from(base)] = counts[usize::from(base)].saturating_add(1);
        let after = base_group_shares(counts);
        // Only the touched group and those ranked after it move; unchanged levels add exactly 0.
        self.add_weights(kind, &|weight| {
            weight(active_lvl) - weight(base)
                + (1..=8u8)
                    .filter(|&level| after[usize::from(level)] != before[usize::from(level)])
                    .map(|level| {
                        weight(level) * (after[usize::from(level)] - before[usize::from(level)])
                    })
                    .sum::<f64>()
        });
    }

    /// Counts, levels and flags for one building. Returns `(kind, base, active level)` when it
    /// is ready, so the caller can add its weights.
    fn add_building_counts(&mut self, b: Building) -> Option<(BuildingKind, u8, u8)> {
        match b.kind {
            BuildingKind::City => self.count_city += 1,
            BuildingKind::Tower => self.count_tower += 1,
            BuildingKind::TradingPost => self.count_trading_post += 1,
            BuildingKind::Port => self.count_port += 1,
            BuildingKind::MilitaryCamp => self.count_military_camp += 1,
            BuildingKind::Farm => self.count_farm += 1,
            BuildingKind::Factory => self.count_factory += 1,
            BuildingKind::SAM => self.count_sam += 1,
            BuildingKind::MissileSilo => self.count_silo += 1,
        }
        let active_lvl = b.active_level();
        if active_lvl == 0 {
            return None;
        }
        let kind = b.kind;
        match kind {
            BuildingKind::City => {
                self.highest_city_level = self.highest_city_level.max(active_lvl);
                self.city_levels += active_lvl as u32;
                self.ready_city_count += 1;
            }
            BuildingKind::Tower => {
                self.tower_levels += active_lvl as u32;
                if active_lvl >= BuildingKind::STRATEGIC_LEVEL {
                    self.sam_levels += u32::from(BuildingKind::strategic_tier(active_lvl));
                    self.count_sam += 1;
                }
            }
            BuildingKind::TradingPost => {
                self.trading_post_levels += active_lvl as u32;
                self.ready_trading_post_count += 1;
            }
            BuildingKind::Port => {
                self.port_levels += active_lvl as u32;
                self.port_fleet_slots += super::cost::port_fleet_slots(active_lvl);
                self.has_completed_port = true;
            }
            BuildingKind::MilitaryCamp => {
                self.military_camp_levels += active_lvl as u32;
                if active_lvl >= BuildingKind::STRATEGIC_LEVEL {
                    self.silo_levels += u32::from(BuildingKind::strategic_tier(active_lvl));
                    self.count_silo += 1;
                }
            }
            BuildingKind::Farm => self.farm_levels += active_lvl as u32,
            BuildingKind::Factory => self.factory_levels += active_lvl as u32,
            BuildingKind::SAM => self.sam_levels += u32::from(active_lvl),
            BuildingKind::MissileSilo => self.silo_levels += u32::from(active_lvl),
        }
        Some((kind, b.base_level.clamp(1, active_lvl), active_lvl))
    }

    /// Adds `gain(weight)` to every weight field `kind` feeds.
    fn add_weights(&mut self, kind: BuildingKind, gain: &dyn Fn(&dyn Fn(u8) -> f64) -> f64) {
        if kind.grants_building_troop_capacity() {
            self.district_capacity_level_weight +=
                gain(&|level| district_capacity_weight_for_kind(kind, level));
        }
        match kind {
            BuildingKind::City => {
                self.city_income_level_weight += gain(&city_income_level_weight);
                self.city_gold_level_weight += gain(&city_gold_level_weight);
                self.city_capacity_level_weight += gain(&city_capacity_level_weight);
            }
            BuildingKind::TradingPost => {
                self.trading_post_income_level_weight += gain(&gold_building_level_weight);
                self.trading_post_hero_level_weight += gain(&|level| f64::from(level));
            }
            BuildingKind::Port => {
                self.port_income_level_weight += gain(&port_income_level_weight);
                self.port_hero_level_weight += gain(&|level| f64::from(level.min(4)));
            }
            BuildingKind::MilitaryCamp => {
                self.camp_conquest_weight += gain(&camp_capture_level_weight);
                self.military_camp_troop_level_weight += gain(&military_camp_troop_level_weight);
                self.military_camp_gold_level_weight += gain(&military_camp_gold_level_weight);
            }
            BuildingKind::Farm => {
                self.farm_troop_level_weight += gain(&farm_troop_level_weight);
                self.farm_capacity_level_weight +=
                    gain(&|level| city_capacity_level_weight(level) * FARM_CITY_CAPACITY_SHARE);
            }
            BuildingKind::Factory => {
                self.factory_gold_level_weight += gain(&gold_building_level_weight);
            }
            BuildingKind::Tower | BuildingKind::SAM | BuildingKind::MissileSilo => {}
        }
    }
}

/// `out[v]` is aggregate for owner id `v` (resize to `max_player_id + 1`).
///
/// Same totals as folding each building with `add_building`, in two passes: paid levels and
/// counts per building, then each kind's base groups at their final rank shares once.
pub fn aggregate_buildings_per_player(
    buildings: impl Iterator<Item = Building>,
    max_player_id: usize,
) -> Vec<BuildingAggregate> {
    let mut out = vec![BuildingAggregate::default(); max_player_id.saturating_add(1)];
    for b in buildings {
        let i = b.owner_id as usize;
        let Some(agg) = out.get_mut(i) else {
            continue;
        };
        if let Some((kind, base, active_lvl)) = agg.add_building_counts(b) {
            let count = &mut agg.base_level_counts[kind as usize][usize::from(base)];
            *count = count.saturating_add(1);
            agg.add_weights(kind, &|weight| weight(active_lvl) - weight(base));
        }
    }
    for agg in &mut out {
        for kind in BuildingKind::ALL {
            let counts = &agg.base_level_counts[kind as usize];
            if counts.iter().all(|&count| count == 0) {
                continue;
            }
            let shares = base_group_shares(counts);
            agg.add_weights(kind, &|weight| {
                (1..=8u8)
                    .filter(|&level| shares[usize::from(level)] != 0.0)
                    .map(|level| weight(level) * shares[usize::from(level)])
                    .sum::<f64>()
            });
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DefenseInfluence {
    pub capture_multiplier: f64,
    pub priority_bonus: f64,
    pub attacker_loss_multiplier: f64,
}

/// The defense post that covers a tile most, for presentation (`docs/defense-vfx.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DefensePost {
    pub x: u32,
    pub y: u32,
    pub active_level: u8,
    pub range: i32,
    /// 1 inside three quarters of the range, falling to 0 at its edge.
    pub coverage: f64,
}

impl DefenseInfluence {
    pub(crate) const NONE: Self = Self {
        capture_multiplier: 1.0,
        priority_bonus: 0.0,
        attacker_loss_multiplier: 1.0,
    };
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct DefenseTower {
    owner_id: u16,
    x: u32,
    y: u32,
    active_level: u8,
    defense_weight: f64,
    capture_weight: f64,
    range: i32,
}

/// A spatial grid that limits defense queries to nearby cells.
#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct DefenseGrid {
    cells: Vec<Vec<DefenseTower>>,
    #[serde(skip)]
    owner_max_range: Vec<u32>,
    #[serde(default)]
    owner_defense_multiplier: Vec<f64>,
    pub grid_w: u32,
    pub grid_h: u32,
    pub cell_size: u32,
}

pub const DEFENSE_GRID_CELL_SIZE: u32 = 16;
const DEFENSE_OWNER_INDEX_THRESHOLD: usize = 8;

#[inline]
fn defense_sample(match_seed: u64, attacker_id: u16, target_owner: u16, tile_idx: u64) -> f64 {
    stable_tile_sample(match_seed, attacker_id, target_owner, tile_idx, 0)
}

impl DefenseGrid {
    /// Rebuild the grid with the specified player's defense posts.
    /// This is allocation-free after the first few calls because the `cells` array
    /// simply clears its internal `Vec`s without dropping capacity.
    pub fn rebuild(
        &mut self,
        buildings: &[Building],
        map_width: u32,
        map_height: u32,
        cell_size: u32,
        cfg: &crate::game_config::GameConfig,
    ) {
        self.rebuild_with_range(buildings, map_width, map_height, cell_size, cfg, |_| 1.0);
    }

    /// Like [`Self::rebuild`], scaling tower range by the owner's tower-range hero bonus.
    pub fn rebuild_with_range(
        &mut self,
        buildings: &[Building],
        map_width: u32,
        map_height: u32,
        cell_size: u32,
        cfg: &crate::game_config::GameConfig,
        range_multiplier: impl Fn(u16) -> f64,
    ) {
        self.rebuild_with_policy(
            buildings,
            map_width,
            map_height,
            cell_size,
            cfg,
            range_multiplier,
            |_| 1.0,
            |_| false,
        );
    }

    /// Rebuild tower defense, optionally treating Cities as defense posts for their owner.
    /// `defense_multiplier` scales the attacker-loss component before the shared cap.
    pub fn rebuild_with_policy(
        &mut self,
        buildings: &[Building],
        map_width: u32,
        map_height: u32,
        cell_size: u32,
        cfg: &crate::game_config::GameConfig,
        range_multiplier: impl Fn(u16) -> f64,
        defense_multiplier: impl Fn(u16) -> f64,
        city_defense_post: impl Fn(u16) -> bool,
    ) {
        let grid_w = map_width.div_ceil(cell_size);
        let grid_h = map_height.div_ceil(cell_size);

        self.grid_w = grid_w;
        self.grid_h = grid_h;
        self.cell_size = cell_size;

        let num_cells = (grid_w * grid_h) as usize;
        if self.cells.len() < num_cells {
            self.cells.resize(num_cells, Vec::new());
        }
        for cell in self.cells.iter_mut() {
            cell.clear();
        }
        self.owner_max_range.clear();
        self.owner_defense_multiplier.clear();

        for &b in buildings {
            let is_defense_post = b.kind == BuildingKind::Tower
                || (b.kind == BuildingKind::City && city_defense_post(b.owner_id));
            if is_defense_post && b.active_level() > 0 {
                let bx = b.tile_idx % map_width;
                let by = b.tile_idx / map_width;
                let cx = bx / cell_size;
                let cy = by / cell_size;
                let active_level = b.active_level();
                let range = tower_range_for_level(active_level, cfg, range_multiplier(b.owner_id));
                if range > 0 && cx < grid_w && cy < grid_h {
                    let oid = usize::from(b.owner_id);
                    if self.owner_max_range.len() <= oid {
                        self.owner_max_range.resize(oid + 1, 0);
                    }
                    self.owner_max_range[oid] = self.owner_max_range[oid].max(range as u32);
                    if self.owner_defense_multiplier.len() <= oid {
                        self.owner_defense_multiplier.resize_with(oid + 1, || 1.0);
                    }
                    self.owner_defense_multiplier[oid] = defense_multiplier(b.owner_id);
                    self.cells[(cy * grid_w + cx) as usize].push(DefenseTower {
                        owner_id: b.owner_id,
                        x: bx,
                        y: by,
                        active_level,
                        defense_weight: tower_defense_weight(active_level, cfg),
                        capture_weight: tower_capture_weight(active_level),
                        range,
                    });
                }
            }
        }

        for cell in &mut self.cells[..num_cells] {
            cell.sort_unstable_by_key(|tower| {
                (
                    tower.owner_id,
                    tower.x,
                    tower.y,
                    tower.active_level,
                    tower.range,
                )
            });
        }
    }

    /// Full inside three quarters of the range, linear to 0 at its edge; `None` outside.
    #[inline]
    fn tower_coverage(tower: &DefenseTower, tile_x: u32, tile_y: u32) -> Option<f64> {
        let distance = hex_distance(tile_x as i32, tile_y as i32, tower.x as i32, tower.y as i32);
        (tower.range > 0 && distance <= tower.range).then(|| {
            if distance * 4 <= tower.range * 3 {
                1.0
            } else {
                (4 * (tower.range - distance)) as f64 / tower.range as f64
            }
        })
    }

    #[inline]
    fn add_weighted_coverage<const NEED_CAPTURE_FALLOFF: bool>(
        tower: &DefenseTower,
        tile_x: u32,
        tile_y: u32,
        weighted_levels: &mut f64,
        strongest_coverage: &mut f64,
    ) {
        if let Some(coverage) = Self::tower_coverage(tower, tile_x, tile_y) {
            *weighted_levels += coverage * tower.defense_weight;
            if NEED_CAPTURE_FALLOFF {
                *strongest_coverage = strongest_coverage.max(coverage * tower.capture_weight);
            }
        }
    }

    #[inline]
    fn weighted_coverage<const NEED_CAPTURE_FALLOFF: bool>(
        &self,
        tile_x: u32,
        tile_y: u32,
        map_width: u32,
        target_owner: u16,
    ) -> (f64, f64) {
        if target_owner == 0 || map_width == 0 || self.cell_size == 0 || self.grid_w == 0 {
            return (0.0, 0.0);
        }

        let max_range = if !self.owner_max_range.is_empty() {
            let r = self
                .owner_max_range
                .get(usize::from(target_owner))
                .copied()
                .unwrap_or(0);
            if r == 0 {
                return (0.0, 0.0);
            }
            r
        } else {
            MAX_TOWER_REACH
        };
        let cx_min = tile_x.saturating_sub(max_range) / self.cell_size;
        let cx_max = ((tile_x + max_range) / self.cell_size).min(self.grid_w - 1);
        let cy_min = tile_y.saturating_sub(max_range) / self.cell_size;
        let cy_max = ((tile_y + max_range) / self.cell_size).min(self.grid_h - 1);

        let mut weighted_levels = 0.0;
        let mut strongest_coverage: f64 = 0.0;
        for cy in cy_min..=cy_max {
            for cx in cx_min..=cx_max {
                let cell = &self.cells[(cy * self.grid_w + cx) as usize];
                if cell.is_empty() {
                    continue;
                }
                if cell.len() < DEFENSE_OWNER_INDEX_THRESHOLD {
                    for tower in cell {
                        if tower.owner_id == target_owner {
                            Self::add_weighted_coverage::<NEED_CAPTURE_FALLOFF>(
                                tower,
                                tile_x,
                                tile_y,
                                &mut weighted_levels,
                                &mut strongest_coverage,
                            );
                        }
                    }
                } else {
                    let owner_start = cell.partition_point(|tower| tower.owner_id < target_owner);
                    for tower in cell[owner_start..]
                        .iter()
                        .take_while(|tower| tower.owner_id == target_owner)
                    {
                        Self::add_weighted_coverage::<NEED_CAPTURE_FALLOFF>(
                            tower,
                            tile_x,
                            tile_y,
                            &mut weighted_levels,
                            &mut strongest_coverage,
                        );
                    }
                }
            }
        }

        (weighted_levels, strongest_coverage)
    }

    /// `target_owner`'s post that covers the tile most (coverage × defense weight). Read-only,
    /// for presentation; combat uses [`Self::influence`].
    pub fn strongest_post(
        &self,
        tile_x: u32,
        tile_y: u32,
        target_owner: u16,
    ) -> Option<DefensePost> {
        if target_owner == 0 || self.cell_size == 0 || self.grid_w == 0 {
            return None;
        }
        let reach = self
            .owner_max_range
            .get(usize::from(target_owner))
            .copied()
            .unwrap_or(MAX_TOWER_REACH);
        let cx_min = tile_x.saturating_sub(reach) / self.cell_size;
        let cx_max = ((tile_x + reach) / self.cell_size).min(self.grid_w - 1);
        let cy_min = tile_y.saturating_sub(reach) / self.cell_size;
        let cy_max = ((tile_y + reach) / self.cell_size).min(self.grid_h - 1);
        let mut best: Option<(f64, DefensePost)> = None;
        for cy in cy_min..=cy_max {
            for cx in cx_min..=cx_max {
                let cell = &self.cells[(cy * self.grid_w + cx) as usize];
                for tower in cell.iter().filter(|t| t.owner_id == target_owner) {
                    let Some(coverage) = Self::tower_coverage(tower, tile_x, tile_y) else {
                        continue;
                    };
                    let score = coverage * tower.defense_weight;
                    if best.is_none_or(|(b, _)| score > b) {
                        best = Some((
                            score,
                            DefensePost {
                                x: tower.x,
                                y: tower.y,
                                active_level: tower.active_level,
                                range: tower.range,
                                coverage,
                            },
                        ));
                    }
                }
            }
        }
        best.map(|(_, post)| post)
    }

    /// Calculate only the defense contribution needed to order a frontier tile.
    #[inline]
    pub fn priority_bonus(
        &self,
        tile_x: u32,
        tile_y: u32,
        map_width: u32,
        target_owner: u16,
        attacker_id: u16,
        match_seed: u64,
        cfg: &crate::game_config::GameConfig,
    ) -> f64 {
        let (weighted_levels, _) =
            self.weighted_coverage::<false>(tile_x, tile_y, map_width, target_owner);
        if weighted_levels == 0.0 {
            return 0.0;
        }

        let tile_idx = u64::from(tile_y) * u64::from(map_width) + u64::from(tile_x);
        let sample = defense_sample(match_seed, attacker_id, target_owner, tile_idx);
        (cfg.tower_priority * weighted_levels * (0.5 + sample)).min(TOWER_PRIORITY_DEFERRAL_CAP)
    }

    /// Calculate one deterministic, distance-weighted defense sample for a tile.
    #[inline]
    pub fn influence(
        &self,
        tile_x: u32,
        tile_y: u32,
        map_width: u32,
        target_owner: u16,
        attacker_id: u16,
        match_seed: u64,
        cfg: &crate::game_config::GameConfig,
    ) -> DefenseInfluence {
        let (weighted_levels, strongest_coverage) =
            self.weighted_coverage::<true>(tile_x, tile_y, map_width, target_owner);

        if weighted_levels == 0.0 {
            return DefenseInfluence::NONE;
        }

        let tile_idx = u64::from(tile_y) * u64::from(map_width) + u64::from(tile_x);
        let sample = defense_sample(match_seed, attacker_id, target_owner, tile_idx);

        DefenseInfluence {
            capture_multiplier: 1.0 + strongest_coverage * sample,
            priority_bonus: (cfg.tower_priority * weighted_levels * (0.5 + sample))
                .min(TOWER_PRIORITY_DEFERRAL_CAP),
            attacker_loss_multiplier: 1.0
                + (cfg.tower_strength
                    * weighted_levels
                    * (0.5 + sample)
                    * self
                        .owner_defense_multiplier
                        .get(usize::from(target_owner))
                        .copied()
                        .unwrap_or(1.0))
                .clamp(0.0, 0.50),
        }
    }
}

/// Spatial index cell size. This is not a minimum construction distance.
pub const BUILDING_GRID_CELL_SIZE: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BuildingGridEntry {
    pub x: u32,
    pub y: u32,
    pub kind: BuildingKind,
}

/// Spatial grid of structure tile coordinates `(x, y)` for O(local) minimum-distance checks during placement.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct BuildingGrid {
    /// City positions, kept separate because cities use the larger spacing rule.
    pub cells: Vec<Vec<BuildingGridEntry>>,
    /// Non-city positions, which share the smaller spacing rule.
    pub non_city_cells: Vec<Vec<BuildingGridEntry>>,
    pub grid_w: u32,
    pub grid_h: u32,
    pub cell_size: u32,
    /// When false and `grid_w > 0`, [`DarkRiftEngine::refresh_building_grid`] may skip work.
    pub dirty: bool,
}

impl Default for BuildingGrid {
    fn default() -> Self {
        Self {
            cells: Vec::new(),
            non_city_cells: Vec::new(),
            grid_w: 0,
            grid_h: 0,
            cell_size: BUILDING_GRID_CELL_SIZE,
            dirty: true,
        }
    }
}

impl BuildingGrid {
    /// Grid with no buildings: dimensions and cells initialized, [`Self::dirty`] false.
    pub fn rebuild_empty(map_w: u32, map_h: u32) -> Self {
        let mut g = Self::default();
        g.rebuild_from_pairs(map_w, map_h, &[]);
        g
    }

    #[inline]
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Fill grid from all buildings, including those under construction.
    pub fn rebuild<'a>(
        &mut self,
        buildings: impl Iterator<Item = &'a Building>,
        map_w: u32,
        map_h: u32,
    ) {
        let cell_size = BUILDING_GRID_CELL_SIZE;
        let grid_w = map_w.div_ceil(cell_size);
        let grid_h = map_h.div_ceil(cell_size);

        self.grid_w = grid_w;
        self.grid_h = grid_h;
        self.cell_size = cell_size;

        let num_cells = (grid_w * grid_h) as usize;
        if self.cells.len() < num_cells {
            self.cells.resize(num_cells, Vec::new());
        }
        if self.non_city_cells.len() < num_cells {
            self.non_city_cells.resize(num_cells, Vec::new());
        }
        for cell in self.cells.iter_mut() {
            cell.clear();
        }
        for cell in self.non_city_cells.iter_mut() {
            cell.clear();
        }

        for b in buildings {
            let bx = b.tile_idx % map_w;
            let by = b.tile_idx / map_w;
            let cx = bx / cell_size;
            let cy = by / cell_size;
            if cx < grid_w && cy < grid_h {
                let cells = if b.kind == BuildingKind::City {
                    &mut self.cells
                } else {
                    &mut self.non_city_cells
                };
                cells[(cy * grid_w + cx) as usize].push(BuildingGridEntry {
                    x: bx,
                    y: by,
                    kind: b.kind,
                });
            }
        }
        self.dirty = false;
    }

    pub fn insert(&mut self, tile_idx: u32, kind: BuildingKind, map_w: u32, map_h: u32) {
        let grid_w = map_w.div_ceil(self.cell_size);
        let grid_h = map_h.div_ceil(self.cell_size);
        if self.dirty
            || self.grid_w != grid_w
            || self.grid_h != grid_h
            || map_w == 0
            || tile_idx >= map_w.saturating_mul(map_h)
        {
            self.mark_dirty();
            return;
        }

        let x = tile_idx % map_w;
        let y = tile_idx / map_w;
        let cells = if kind == BuildingKind::City {
            &mut self.cells
        } else {
            &mut self.non_city_cells
        };
        cells[((y / self.cell_size) * grid_w + x / self.cell_size) as usize]
            .push(BuildingGridEntry { x, y, kind });
    }

    /// Rebuild from raw tile coordinates (tests / tooling; no `Building` structs).
    pub fn rebuild_from_pairs(&mut self, map_w: u32, map_h: u32, pairs: &[(u32, u32)]) {
        let cell_size = BUILDING_GRID_CELL_SIZE;
        let grid_w = map_w.div_ceil(cell_size);
        let grid_h = map_h.div_ceil(cell_size);
        self.grid_w = grid_w;
        self.grid_h = grid_h;
        self.cell_size = cell_size;
        let num_cells = (grid_w * grid_h) as usize;
        if self.cells.len() < num_cells {
            self.cells.resize(num_cells, Vec::new());
        }
        if self.non_city_cells.len() < num_cells {
            self.non_city_cells.resize(num_cells, Vec::new());
        }
        for cell in self.cells.iter_mut() {
            cell.clear();
        }
        for cell in self.non_city_cells.iter_mut() {
            cell.clear();
        }
        for &(bx, by) in pairs {
            let cx = bx / cell_size;
            let cy = by / cell_size;
            if cx < grid_w && cy < grid_h {
                self.cells[(cy * grid_w + cx) as usize].push(BuildingGridEntry {
                    x: bx,
                    y: by,
                    kind: BuildingKind::City,
                });
            }
        }
        self.dirty = false;
    }

    /// All stored structure positions in cells overlapping the Euclidean disk of radius `range` around `(tile_x, tile_y)`.
    pub fn iter_in_range(
        &self,
        tile_x: u32,
        tile_y: u32,
        range: u32,
    ) -> impl Iterator<Item = BuildingGridEntry> + '_ {
        let cx_min = tile_x.saturating_sub(range) / self.cell_size;
        let cx_max = (tile_x + range) / self.cell_size;
        let cy_min = tile_y.saturating_sub(range) / self.cell_size;
        let cy_max = (tile_y + range) / self.cell_size;
        let cx_max = cx_max.min(self.grid_w.saturating_sub(1));
        let cy_max = cy_max.min(self.grid_h.saturating_sub(1));

        (cy_min..=cy_max).flat_map(move |cy| {
            (cx_min..=cx_max).flat_map(move |cx| {
                let idx = (cy * self.grid_w + cx) as usize;
                self.cells[idx].iter().copied()
            })
        })
    }

    /// All stored non-city positions in cells overlapping the Euclidean disk.
    pub fn iter_non_city_in_range(
        &self,
        tile_x: u32,
        tile_y: u32,
        range: u32,
    ) -> impl Iterator<Item = BuildingGridEntry> + '_ {
        let cx_min = tile_x.saturating_sub(range) / self.cell_size;
        let cx_max = (tile_x + range) / self.cell_size;
        let cy_min = tile_y.saturating_sub(range) / self.cell_size;
        let cy_max = (tile_y + range) / self.cell_size;
        let cx_max = cx_max.min(self.grid_w.saturating_sub(1));
        let cy_max = cy_max.min(self.grid_h.saturating_sub(1));

        (cy_min..=cy_max).flat_map(move |cy| {
            (cx_min..=cx_max).flat_map(move |cx| {
                let idx = (cy * self.grid_w + cx) as usize;
                self.non_city_cells[idx].iter().copied()
            })
        })
    }

    pub fn iter_all_in_range(
        &self,
        tile_x: u32,
        tile_y: u32,
        range: u32,
    ) -> impl Iterator<Item = BuildingGridEntry> + '_ {
        self.iter_in_range(tile_x, tile_y, range)
            .chain(self.iter_non_city_in_range(tile_x, tile_y, range))
    }

    /// Whether a city's footprint covers this tile. The grid must be refreshed first.
    pub fn city_covers_tile(&self, tile_x: u32, tile_y: u32) -> bool {
        self.iter_in_range(tile_x, tile_y, 2).any(|city| {
            BuildingFootprint::at(BuildingKind::City, city.x, city.y)
                .contains(tile_x as i32, tile_y as i32)
        })
    }
}

#[cfg(test)]
mod defense_influence_tests {
    use super::*;

    #[test]
    fn every_tower_reach_fits_the_search_window() {
        for hero in crate::player::Leader::all() {
            let reach = 20.0 * hero.tower_range_multiplier();
            assert!(
                reach <= f64::from(MAX_TOWER_REACH),
                "{hero:?} reaches {reach} tiles, past the search window"
            );
        }
    }

    fn tower(x: u32, y: u32, width: u32, owner_id: u16, level: u8) -> Building {
        Building {
            id: 1,
            owner_id,
            tile_idx: y * width + x,
            kind: BuildingKind::Tower,
            level,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        }
    }

    #[test]
    fn influence_matches_weighted_formula_and_stays_repeatable() {
        let width = 64;
        let target_tower = tower(32, 32, width, 2, 2);
        let other_owners = [tower(32, 32, width, 1, 4), tower(32, 32, width, 3, 4)];
        let cfg = crate::game_config::GameConfig::default();
        assert_eq!(target_tower.defense_range_cfg(&cfg), 8);
        let mut grid = DefenseGrid::default();
        grid.rebuild(
            &[target_tower, other_owners[0], other_owners[1]],
            width,
            width,
            DEFENSE_GRID_CELL_SIZE,
            &cfg,
        );

        let seed = 0x1234_5678;
        let center = grid.influence(32, 32, width, 2, 1, seed, &cfg);
        assert_eq!(center, grid.influence(32, 32, width, 2, 1, seed, &cfg));
        let center_sample = defense_sample(seed, 1, 2, 32 * width as u64 + 32);
        assert_eq!(center.capture_multiplier, 1.0 + 0.8 * center_sample);
        assert_eq!(
            center.priority_bonus,
            (cfg.tower_priority * 2.5 * (0.5 + center_sample)).min(160.0)
        );
        assert_eq!(
            center.priority_bonus,
            grid.priority_bonus(32, 32, width, 2, 1, seed, &cfg)
        );
        assert_eq!(
            center.attacker_loss_multiplier,
            1.0 + (cfg.tower_strength * 2.5 * (0.5 + center_sample)).clamp(0.0, 0.50)
        );
        assert!((1.0..=1.8).contains(&center.capture_multiplier));

        let at_three_quarters = grid.influence(38, 32, width, 2, 1, seed, &cfg);
        let sample = defense_sample(seed, 1, 2, 32 * width as u64 + 38);
        assert_eq!(at_three_quarters.capture_multiplier, 1.0 + 0.8 * sample);

        let fading = grid.influence(39, 32, width, 2, 1, seed, &cfg);
        let sample = defense_sample(seed, 1, 2, 32 * width as u64 + 39);
        assert_eq!(fading.capture_multiplier, 1.0 + (0.5 * 0.8) * sample);
        assert_eq!(
            fading.priority_bonus,
            (cfg.tower_priority * 1.25 * (0.5 + sample)).min(160.0)
        );
        assert_eq!(
            fading.attacker_loss_multiplier,
            1.0 + (cfg.tower_strength * 1.25 * (0.5 + sample)).clamp(0.0, 0.50)
        );

        let edge = grid.influence(40, 32, width, 2, 1, seed, &cfg);
        assert_eq!(edge, DefenseInfluence::NONE);
        let outside = grid.influence(41, 32, width, 2, 1, seed, &cfg);
        assert_eq!(outside, DefenseInfluence::NONE);

        let mut no_towers = DefenseGrid::default();
        no_towers.rebuild(&[], width, width, DEFENSE_GRID_CELL_SIZE, &cfg);
        assert_eq!(
            no_towers.influence(32, 32, width, 2, 1, seed, &cfg),
            DefenseInfluence::NONE
        );
        assert_eq!(
            grid.influence(32, 32, width, 4, 1, seed, &cfg),
            DefenseInfluence::NONE
        );
    }

    #[test]
    fn tower_range_uses_base_level_increments_and_hero_bonus() {
        let cfg = crate::game_config::GameConfig::default();
        assert_eq!(tower_range_for_level(0, &cfg, 1.0), 0);
        assert_eq!(
            (1..=4)
                .map(|level| tower_range_for_level(level, &cfg, 1.0))
                .collect::<Vec<_>>(),
            [6, 8, 10, 12]
        );
        assert_eq!(
            (1..=4)
                .map(|level| tower_range_for_level(level, &cfg, 1.5))
                .collect::<Vec<_>>(),
            [9, 12, 15, 18]
        );
    }
}

#[cfg(test)]
mod trading_post_route_tests {
    use super::*;
    use std::collections::HashMap;
    use crate::game::GameState;
    use crate::game_config::GameConfig;
    use crate::map::MapTile;

    fn land_state(w: u32, h: u32) -> GameState {
        let mut state = GameState::new(1, w, h, GameConfig::default());
        for y in 0..h {
            for x in 0..w {
                state.map.set_owner_id(x, y, 1);
                let ref_id = state.map.ref_id(x, y);
                state.map.terrain[ref_id] = MapTile::from_byte(0b1000_0000);
            }
        }
        state
    }

    fn station(id: u64, kind: BuildingKind, x: u32, y: u32, w: u32, level: u8) -> Building {
        Building {
            id,
            owner_id: 1,
            tile_idx: y * w + x,
            kind,
            level,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        }
    }

    fn build_test_routes(stations: &[Building], state: &GameState) -> Vec<RailwayLink> {
        let mut track_index = HashMap::new();
        let mut index_ready = false;
        let tracks = crate::building::populate_railway_network(
            stations,
            &[],
            state,
            &[],
            &mut track_index,
            &mut index_ready,
        );
        crate::building::populate_trading_post_routes(stations, &tracks, state, &[])
    }

    #[test]
    fn trading_post_routes_use_cities_ports_and_fallback_posts() {
        let state = land_state(32, 32);
        for target_kind in [
            BuildingKind::City,
            BuildingKind::Port,
            BuildingKind::TradingPost,
        ] {
            let stations = [
                station(10, BuildingKind::TradingPost, 8, 8, 32, 1),
                station(20, target_kind, 18, 8, 32, 1),
            ];
            let links = build_test_routes(&stations, &state);
            let link = links
                .iter()
                .find(|link| link.from_building_id == 10)
                .unwrap_or_else(|| panic!("expected link from TradingPost to {target_kind:?}"));
            assert_eq!(link.to_building_id, 20);
        }

        let mut coast = land_state(32, 20);
        for y in 7..=13 {
            let tile = coast.map.ref_id(13, y);
            coast.map.terrain[tile] = MapTile::from_byte(0);
        }
        let stations = [
            station(10, BuildingKind::TradingPost, 4, 10, 32, 1),
            station(20, BuildingKind::City, 24, 10, 32, 1),
        ];
        let link = build_test_routes(&stations, &coast)
            .into_iter()
            .find(|link| link.from_building_id == 10)
            .unwrap();
        assert!(
            link.distance > 20,
            "the shared route should go around the water barrier"
        );

        let prebuilt = [
            station(20, BuildingKind::City, 18, 8, 32, 1),
            station(30, BuildingKind::Port, 26, 8, 32, 1),
        ];
        let mut track_index = HashMap::new();
        let mut index_ready = false;
        let existing_tracks = crate::building::populate_railway_network(
            &prebuilt,
            &[],
            &state,
            &[],
            &mut track_index,
            &mut index_ready,
        );
        let all_stations = [
            station(10, BuildingKind::TradingPost, 8, 8, 32, 1),
            prebuilt[0],
            prebuilt[1],
        ];
        let connected_tracks = crate::building::populate_railway_network(
            &all_stations,
            &prebuilt,
            &state,
            &existing_tracks,
            &mut track_index,
            &mut index_ready,
        );
        let link = crate::building::populate_trading_post_routes(
            &all_stations,
            &connected_tracks,
            &state,
            &[],
        )
        .into_iter()
        .find(|link| link.from_building_id == 10)
        .expect("new Trading Post should activate prebuilt stations");
        assert_eq!(link.to_building_id, 30);
        assert_eq!(*link.station_path, [10, 20, 30]);
    }

    #[test]
    fn trading_post_prefers_commercial_stations_over_sibling_posts() {
        let state = land_state(32, 32);
        let stations = [
            station(1, BuildingKind::TradingPost, 8, 8, 32, 1),
            station(2, BuildingKind::TradingPost, 12, 8, 32, 1),
            station(3, BuildingKind::City, 18, 8, 32, 1),
        ];
        let links = build_test_routes(&stations, &state);
        let post1 = links
            .iter()
            .find(|link| link.from_building_id == 1)
            .unwrap();
        assert_eq!(post1.to_building_id, 3);
    }

    #[test]
    fn trading_post_levels_speed_carts_and_raise_gold_per_second() {
        let state = land_state(32, 32);
        let mut prev_period = u32::MAX;
        let mut prev_rate = 0.0;
        for level in 1..=8 {
            let stations = [
                station(1, BuildingKind::TradingPost, 8, 8, 32, level),
                station(2, BuildingKind::City, 18, 8, 32, 1),
            ];
            let links = build_test_routes(&stations, &state);
            assert_eq!(links.len(), 1);
            let link = &links[0];
            assert!(
                link.period_ticks < prev_period,
                "level {level} period {} must be faster than previous {prev_period}",
                link.period_ticks
            );
            prev_period = link.period_ticks;
            assert_eq!(link.station_stop_count, 2);
            let trip_gold = cart_stop_gold(BuildingKind::TradingPost, link, &state.config)
                + cart_stop_gold(BuildingKind::City, link, &state.config);
            let rate = trip_gold / f64::from(link.period_ticks);
            assert!(
                rate > prev_rate,
                "level {level} must pay more gold per second"
            );
            prev_rate = rate;
        }
        assert!(prev_period >= 60);
    }

    #[test]
    fn military_camp_capture_scales_per_tier_and_stacks_without_cap() {
        let default_points = crate::game_config::GameConfig::default().camp_capture_base_points;
        assert_eq!(default_points, 0.0);
        for level in 1..=8 {
            assert_eq!(
                camp_conquest_multiplier(camp_capture_level_weight(level) * default_points),
                1.0
            );
        }

        // Explicitly configured games retain the camp capture scaling behavior.
        let base_points = 3.0;
        let expected_pcts = [2.0, 4.0, 6.5, 9.5, 13.0, 16.5, 20.5, 25.0];
        let mut prev_mult = 1.0;
        for (idx, expected_pct) in expected_pcts.iter().enumerate() {
            let level = (idx + 1) as u8;
            let mult = camp_conquest_multiplier(camp_capture_level_weight(level) * base_points);
            assert!(
                mult > prev_mult,
                "level {level} multiplier {mult} must exceed previous {prev_mult}"
            );
            prev_mult = mult;
            let pct = (mult - 1.0) * 100.0;
            assert!(
                (pct - expected_pct).abs() < 1e-9,
                "level {level}: expected +{expected_pct}%, got +{pct}%"
            );
        }
        // Multiple N8 camps stack linearly with no ceiling.
        let two_n8 = camp_conquest_multiplier(2.0 * camp_capture_level_weight(8) * base_points);
        let four_n8 = camp_conquest_multiplier(4.0 * camp_capture_level_weight(8) * base_points);
        assert!((two_n8 - 1.50).abs() < 1e-9);
        assert!((four_n8 - 2.00).abs() < 1e-9);
    }
}
