mod attack;
mod defense;
mod deploy;
pub(crate) mod launch;
mod nuke;

pub(crate) use attack::AttackTheme;

use sow_core::bitset::DenseBitSet;
use sow_core::building::RailwayLink;
use sow_core::game::{BuildingKind, UnitType};
use sow_core::protocol::{BuildingSnapshot, FleetSnapshot, PlayerSnapshot};
use sow_render::{
    BLAST_KIND_BUILDING_POP, BLAST_KIND_ENTITY_DEATH, BLAST_KIND_GROUND_SCORCH,
    BLAST_KIND_NUKE_AIR, BLAST_KIND_SAM_AIRBURST, BlastInstanceGpu, BlastRenderer,
    MAX_BLAST_INSTANCES, crater_front_fraction,
};
use std::collections::{HashMap, HashSet, VecDeque};
use web_time::{Duration, Instant};

const GROUND_SCORCH_LIFETIME_SECS: f32 = 5.5;
/// How long a nuke's flash bleaches the buildings it is about to bring down
/// (docs/city-wipe-vfx.md § Quemadura).
const FLASH_BURN_SECS: f32 = 0.15;
const NUKE_AIR_LIFETIME_SECS: f32 = 2.35;
const SAM_AIRBURST_LIFETIME_SECS: f32 = 0.9;
/// Full-size airburst radius never drops below this many screen pixels, so a zoomed-out
/// camera still sees an interception (the world radius is only a few pixels there).
const SAM_AIRBURST_MIN_SCREEN_PX: f32 = 34.0;
const BUILDING_POP_LIFETIME_SECS: f32 = 0.72;
pub const BUILDING_COLLAPSE_SECS: f32 = 0.62;
pub const SHIP_COLLAPSE_SECS: f32 = 0.68;
/// Burst of a trade cart caught by a nuke, in tiles: smaller than a trade ship's.
const CART_POP_RADIUS: f32 = 3.2;
const ENTITY_DEATH_LIFETIME_SECS: f32 = 0.88;
const CAMERA_SHAKE_DURATION_SECS: f32 = 0.30;
/// The Hydrogen's detonation kick lasts longer (docs/nuke-vfx.md § Hidrógeno).
const HYDROGEN_SHAKE_DURATION_SECS: f32 = 0.45;
/// One sprite each, in batches that already draw them alive. Past the cap what is off screen
/// goes first (`make_room`).
const MAX_DYING_BUILDINGS: usize = 1024;
const MAX_DYING_SHIPS: usize = 2048;
/// Falls this close on screen and in time share one burst, so a packed harbour of thousands
/// costs what fits on the screen (docs/city-wipe-vfx.md § Calidad y movimiento).
const POP_CELL_PX: f32 = 18.0;
const POP_CELL_SECS: f32 = 0.15;

/// Where and when the local nuke ovation appears: above the cloud once it has settled, so no
/// text covers the explosion (docs/nuke-vfx.md § Texto). Hydrogen bombs (inner ≥ 24) linger
/// longer. The cloud top is the smoke torus edge of `shade_nuke_air` (≈ 1.7 × inner).
pub fn nuke_callout_anchor(
    epicenter: [f32; 2],
    inner_radius: u32,
    outer_radius: u32,
) -> ([f32; 2], f32) {
    let inner = inner_radius.max(1) as f32;
    let bomb = NukeBomb::from_radii(inner_radius, outer_radius);
    let delay = nuke_callout_delay(bomb);
    // Above the mushroom cap once it has climbed (MIRV warheads have none: above the smoke).
    let top = nuke::cap_top(bomb, delay).unwrap_or(1.7);
    ([epicenter[0], epicenter[1] - inner * top], delay)
}

/// How long the ovation waits after a detonation: until the cap has done most of its climb.
/// A MIRV salvo's shared cloud waits as long as an Atom's, counted from its birth.
fn nuke_callout_delay(bomb: NukeBomb) -> f32 {
    if bomb == NukeBomb::Hydrogen { 3.2 } else { 2.4 }
}

/// Which nuke it is: sets the SAM burst (docs/sam-vfx.md § Estallido) and the detonation's
/// layers (docs/nuke-vfx.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NukeBomb {
    Atom,
    Hydrogen,
    MirvWarhead,
}

impl NukeBomb {
    /// 0 Atom, 1 Hydrogen, 2 MIRV warhead: the `SamIntercept` sound subtype and the bomb the
    /// detonation particles carry.
    pub(crate) fn index(self) -> u8 {
        match self {
            Self::Atom => 0,
            Self::Hydrogen => 1,
            Self::MirvWarhead => 2,
        }
    }

    /// `NukeDetonated` carries no level: Hydrogen has the big inner radius (30), and a MIRV
    /// warhead the short outer one (18, or 21.6 with Overpressure, against the Atom's 30).
    pub fn from_radii(inner: u32, outer: u32) -> Self {
        if inner >= 24 {
            Self::Hydrogen
        } else if outer < 26 {
            Self::MirvWarhead
        } else {
            Self::Atom
        }
    }

    pub fn from_level(level: u8) -> Self {
        match level {
            2 => Self::Hydrogen,
            4 => Self::MirvWarhead,
            _ => Self::Atom,
        }
    }

    fn radius(self) -> f32 {
        match self {
            Self::Atom => 8.0,
            Self::Hydrogen => 13.0,
            Self::MirvWarhead => 5.0,
        }
    }

    /// `expand_dur` code for `shade_sam_airburst`: bomb × 4 + battery tier (1–3).
    fn code(self, tier: u8) -> f32 {
        let bomb = match self {
            Self::Atom => 0.0,
            Self::Hydrogen => 1.0,
            Self::MirvWarhead => 2.0,
        };
        bomb * 4.0 + f32::from(tier.clamp(1, 3))
    }
}

/// SAM tier of the battery at `tile`: a SAM's level, or the strategic tier of a Tower or City.
pub fn sam_battery_tier(buildings: &[BuildingSnapshot], tile: u32) -> u8 {
    buildings
        .iter()
        .find(|b| b.tile_idx == tile)
        .map_or(3, |b| {
            let level = b.active_level();
            match b.kind {
                BuildingKind::SAM => level,
                _ => BuildingKind::strategic_tier(level),
            }
        })
        .clamp(1, 3)
}

#[inline]
pub fn pack_rgb_f32(rgb: [f32; 3]) -> f32 {
    let r = (rgb[0].clamp(0.0, 1.0) * 63.0).round() as u32;
    let g = (rgb[1].clamp(0.0, 1.0) * 63.0).round() as u32;
    let b = (rgb[2].clamp(0.0, 1.0) * 63.0).round() as u32;
    ((r << 12) | (g << 6) | b) as f32
}

#[inline]
fn building_demolition_tier_and_radius(kind: BuildingKind, level: u8) -> (f32, f32) {
    let lvl = level.max(1) as f32;
    match kind {
        BuildingKind::City | BuildingKind::MissileSilo => (2.0, (6.8 + lvl * 0.85).min(10.5)),
        BuildingKind::Port
        | BuildingKind::SAM
        | BuildingKind::TradingPost
        | BuildingKind::Factory => (1.0, (5.6 + lvl * 0.65).min(8.5)),
        BuildingKind::Tower | BuildingKind::MilitaryCamp | BuildingKind::Farm => {
            (0.0, (4.6 + lvl * 0.50).min(6.8))
        }
    }
}

/// Half the drawn footprint of a building in tiles, grown with its level like its sprite.
fn ruin_footprint(kind: BuildingKind, level: u8) -> f32 {
    let (w, h) = kind.footprint_dimensions();
    let grow = [1.0, 1.15, 1.3, 1.5][usize::from(level.clamp(1, 4) - 1)];
    0.5 * w.max(h) as f32 * 0.9 * grow
}

#[inline]
fn ship_demolition_tier_and_radius(unit_type: UnitType) -> (f32, f32) {
    match unit_type {
        UnitType::Warship => (1.0, 6.2),
        UnitType::TradeShip => (0.0, 4.6),
        UnitType::TransportShip => (0.0, 4.0),
    }
}

#[inline]
/// When the nuke's shock wave reaches `frac` of the outer radius, in seconds after the
/// detonation. Same curve as `shade_nuke_air`'s Mach ring: `outer · (1 − (1 − t/W)^2.6)`, with
/// `W = max(expand + 0.45, 0.72)`.
pub(super) fn nuke_wave_time(frac: f32, expand_dur: f32) -> f32 {
    let wave_dur = (expand_dur.max(0.28) + 0.45).max(0.72);
    (1.0 - (1.0 - frac.clamp(0.0, 1.0)).powf(1.0 / 2.6)) * wave_dur
}

fn match_nuke_wave_hit(
    recent_detonations: &[RecentNukeDetonation],
    tile_x: u32,
    tile_y: u32,
    world_x: f32,
    world_y: f32,
    use_outer_radius: bool,
) -> Option<(Instant, Instant, u16, [f32; 2])> {
    let mut best_hit: Option<(Instant, Instant, u16, [f32; 2])> = None;
    for det in recent_detonations {
        let dx = tile_x as i64 - det.tile_x as i64;
        let dy = tile_y as i64 - det.tile_y as i64;
        let dist_sq = dx * dx + dy * dy;
        let radius = if use_outer_radius {
            det.outer_radius
        } else {
            det.inner_radius
        };
        let reach = i64::from(radius) + 2;
        if dist_sq > reach * reach {
            continue;
        }
        let dist = (dist_sq as f32).sqrt();
        let trigger_at = if use_outer_radius && dist > det.inner_radius as f32 {
            let frac = dist / det.outer_radius.max(1) as f32;
            det.start_time
                + Duration::from_secs_f32(nuke_wave_time(frac, det.expand_dur).max(det.expand_dur))
        } else {
            building_wave_hit_time(
                det.start_time,
                det.expand_dur,
                dist,
                det.inner_radius as f32,
            )
        };
        if best_hit.is_none_or(|(prev, _, _, _)| trigger_at < prev) {
            let vx = world_x - (det.tile_x as f32 + 0.5);
            let vy = world_y - (det.tile_y as f32 + 0.5);
            let vlen = vx.hypot(vy);
            let dir = if vlen > 0.05 {
                [vx / vlen, vy / vlen]
            } else {
                [0.0, -1.0]
            };
            best_hit = Some((trigger_at, det.start_time, det.owner_id, dir));
        }
    }
    best_hit
}

#[inline]
fn collapse_phase(
    spawn_time: Instant,
    trigger_at: Instant,
    collapse_secs: f32,
    now: Instant,
) -> Option<DyingBuildingPhase> {
    if now < trigger_at {
        let total_wait = trigger_at
            .saturating_duration_since(spawn_time)
            .as_secs_f32()
            .max(0.001);
        let elapsed = now.saturating_duration_since(spawn_time).as_secs_f32();
        Some(DyingBuildingPhase::PreWave(
            (elapsed / total_wait).clamp(0.0, 1.0),
        ))
    } else {
        let collapse_age = now.saturating_duration_since(trigger_at).as_secs_f32();
        (collapse_age < collapse_secs)
            .then(|| DyingBuildingPhase::Collapsing((collapse_age / collapse_secs).clamp(0.0, 1.0)))
    }
}

#[inline]
fn building_footprint_world_center(kind: BuildingKind, tile_x: u32, tile_y: u32) -> (f32, f32) {
    let fp = sow_core::building::BuildingFootprint::at(kind, tile_x, tile_y);
    (
        fp.left as f32 + fp.width as f32 * 0.5,
        fp.top as f32 + fp.height as f32 * 0.5,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlastKind {
    GroundScorch,
    NukeAir,
    SamAirburst,
    BuildingPop,
    Launch,
    Split,
    EntityDeath,
}

impl BlastKind {
    #[inline]
    fn gpu_code(self) -> f32 {
        match self {
            Self::GroundScorch => BLAST_KIND_GROUND_SCORCH,
            Self::NukeAir => BLAST_KIND_NUKE_AIR,
            Self::SamAirburst => BLAST_KIND_SAM_AIRBURST,
            Self::Launch => sow_render::BLAST_KIND_NUKE_LAUNCH,
            Self::Split => sow_render::BLAST_KIND_MIRV_SPLIT,
            Self::BuildingPop => BLAST_KIND_BUILDING_POP,
            Self::EntityDeath => BLAST_KIND_ENTITY_DEATH,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct ActiveBlast {
    world_x: f32,
    world_y: f32,
    tile_idx: u32,
    owner_id: u16,
    inner_radius: f32,
    outer_radius: f32,
    start_time: Instant,
    expand_dur: f32,
    lifetime_secs: f32,
    kind: BlastKind,
    seed: f32,
    /// Board height of an effect drawn in the air (tabletop only); `None` sits on the ground.
    height: Option<f32>,
}

impl ActiveBlast {
    fn bound_radius(&self, age: f32) -> f32 {
        match self.kind {
            BlastKind::GroundScorch => {
                let hole_frac = if self.expand_dur > 0.001 {
                    crater_front_fraction(age / self.expand_dur)
                } else {
                    1.0
                };
                (self.inner_radius * hole_frac + 2.8).min(self.inner_radius + 3.0)
            }
            BlastKind::NukeAir => {
                let eff_expand = self.expand_dur.max(0.28);
                let wave_dur = (eff_expand + 0.45).max(0.72);
                let core_bound = self.inner_radius * 1.52 + 3.0;
                if age < wave_dur {
                    let wt = (age / wave_dur).clamp(0.0, 1.0);
                    let wave_r = self.outer_radius * (1.0 - (1.0 - wt).powf(2.6));
                    let wave_pad = (self.outer_radius * 0.14).max(3.5);
                    core_bound.max(wave_r + wave_pad)
                } else {
                    core_bound
                }
            }
            BlastKind::SamAirburst => {
                let t = (age / self.lifetime_secs.max(0.001)).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t) * (1.0 - t);
                self.outer_radius * (0.35 + 0.65 * ease)
            }
            BlastKind::Launch | BlastKind::Split => self.outer_radius,
            BlastKind::BuildingPop | BlastKind::EntityDeath => {
                let t = (age / self.lifetime_secs.max(0.001)).clamp(0.0, 1.0);
                let ease = 1.0 - (1.0 - t) * (1.0 - t);
                self.outer_radius * (0.38 + 0.62 * ease)
            }
        }
    }
}

/// Snapshot metadata for a nuke detonation that occurred during the current tick,
/// consumed in `apply_snapshot_fx` to match destroyed buildings and fleets for wave-synced pops.
#[derive(Clone, Copy, Debug)]
pub struct RecentNukeDetonation {
    pub tile_x: u32,
    pub tile_y: u32,
    pub inner_radius: u32,
    pub outer_radius: u32,
    pub owner_id: u16,
    pub start_time: Instant,
    pub expand_dur: f32,
}

/// A naval fleet destroyed by a nuclear detonation, kept visible until the shockwave front
/// reaches its position, then animated through thermal flash, capsize/sinking, and shatter.
/// Stored with pre-resolved color and coordinates so low-end devices avoid per-frame lookups.
#[derive(Clone, Copy, Debug)]
pub struct DyingShip {
    pub world_x: f32,
    pub world_y: f32,
    pub tile_idx: u32,
    pub owner_id: u16,
    pub unit_type: UnitType,
    pub rgb: [f32; 3],
    pub blast_dir: [f32; 2],
    pub spawn_time: Instant,
    pub trigger_at: Instant,
    pub popped: bool,
    pub seed: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct DyingShipRender {
    pub world_x: f32,
    pub world_y: f32,
    pub tile_idx: u32,
    pub owner_id: u16,
    pub unit_type: UnitType,
    pub rgb: [f32; 3],
    pub blast_dir: [f32; 2],
    pub seed: f32,
    pub phase: DyingBuildingPhase,
}

/// A building destroyed by a nuke or combat demolition, kept visible until the outward-expanding
/// shockwave front reaches its footprint, then animated through an impact flash, squash-stretch,
/// ballistic shard shatter, and structural collapse.
#[derive(Clone, Debug)]
pub struct DyingBuilding {
    pub building: BuildingSnapshot,
    pub world_x: f32,
    pub world_y: f32,
    pub owner_id: u16,
    pub blast_dir: [f32; 2],
    pub spawn_time: Instant,
    pub trigger_at: Instant,
    pub popped: bool,
    pub seed: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum DyingBuildingPhase {
    /// Shockwave is approaching; `0.0..1.0` proximity factor drives pre-impact seismic tremor.
    PreWave(f32),
    /// Shockwave has struck; `0.0..1.0` progress through the 620ms impact flash, shatter & collapse.
    Collapsing(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct DyingBuildingRender<'a> {
    pub building: &'a BuildingSnapshot,
    pub world_x: f32,
    pub world_y: f32,
    pub blast_dir: [f32; 2],
    pub seed: f32,
    pub phase: DyingBuildingPhase,
    /// 1 → 0 over `FLASH_BURN_SECS` after the detonation: the flash bleaches the sprite white.
    /// Always 0 for a demolition without a nuke.
    pub burn: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct CameraShakeState {
    start_time: Option<Instant>,
    amplitude_px: f32,
    duration_secs: f32,
    seed: f32,
}

pub struct BlastPackParams<'a> {
    pub tabletop: Option<&'a sow_render::map_renderer::Tabletop>,
    pub camera_x: f32,
    pub camera_y: f32,
    pub camera_zoom: f32,
    pub screen_w: f32,
    pub screen_h: f32,
    pub fog_of_war: bool,
    pub reduced_motion: bool,
    pub my_player_id: u16,
    pub fog_visible: &'a DenseBitSet,
    pub now: Instant,
    pub graphics_quality: crate::ui::settings::GraphicsQuality,
}

impl BlastPackParams<'_> {
    fn world_to_screen(&self, world: [f32; 2]) -> [f32; 2] {
        let [x, y] = self.tabletop.map_or(world, |table| table.project(world));
        [
            self.camera_x + x * self.camera_zoom,
            self.camera_y + y * self.camera_zoom,
        ]
    }
}

#[derive(Default)]
pub struct BlastScene {
    attack: attack::AttackFx,
    defense: defense::DefenseFx,
    deploy: deploy::DeployFx,
    launch: launch::LaunchFx,
    nuke: nuke::NukeFx,
    ground_blasts: Vec<ActiveBlast>,
    air_blasts: Vec<ActiveBlast>,
    dying_buildings: VecDeque<DyingBuilding>,
    dying_ships: VecDeque<DyingShip>,
    pending_nuked_fleets: Vec<u64>,
    /// World bounds (min x, max x, min y, max y) and zoom of the last frame drawn.
    view: Option<([f32; 4], f32)>,
    /// When each patch of map last popped (`pop_allowed`).
    pop_cells: HashMap<(i32, i32), Instant>,
    recent_detonations: Vec<RecentNukeDetonation>,
    /// Death plates of nuked players wait until this: the latest mushroom cap has stopped
    /// climbing, which is after its buildings finished falling (docs/city-wipe-vfx.md § Texto).
    nuke_text_hold: Option<Instant>,
    shake: CameraShakeState,
    next_seed: u32,
}

impl BlastScene {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.attack = Default::default();
        self.defense = Default::default();
        self.deploy = Default::default();
        self.launch = Default::default();
        self.nuke = Default::default();
        self.ground_blasts.clear();
        self.air_blasts.clear();
        self.nuke_text_hold = None;
        self.dying_buildings.clear();
        self.dying_ships.clear();
        self.pending_nuked_fleets.clear();
        self.pop_cells.clear();
        self.recent_detonations.clear();
        self.shake = CameraShakeState::default();
    }

    #[inline]
    pub fn has_active(&self) -> bool {
        self.deploy.active()
            || self.launch.active()
            || self.attack.active()
            || self.defense.active()
            || self.nuke.active()
            || !self.ground_blasts.is_empty()
            || !self.air_blasts.is_empty()
            || !self.dying_buildings.is_empty()
            || !self.dying_ships.is_empty()
    }

    #[inline]
    pub fn push_pending_nuked_fleet(&mut self, fleet_id: u64) {
        self.pending_nuked_fleets.push(fleet_id);
    }

    #[inline]
    pub fn has_pending_nuked_fleets(&self) -> bool {
        !self.pending_nuked_fleets.is_empty()
    }

    #[inline]
    pub fn clear_pending_nuked_fleets(&mut self) {
        self.pending_nuked_fleets.clear();
    }

    #[inline]
    pub fn has_recent_detonations(&self) -> bool {
        !self.recent_detonations.is_empty()
    }

    /// Room for one more fall at `world`: a full list drops what is off screen before what the
    /// player is watching.
    fn make_room<T>(
        list: &mut VecDeque<T>,
        cap: usize,
        view: Option<([f32; 4], f32)>,
        world: [f32; 2],
    ) -> bool {
        if list.len() < cap {
            return true;
        }
        let seen = view.is_none_or(|([min_x, max_x, min_y, max_y], _)| {
            (min_x..=max_x).contains(&world[0]) && (min_y..=max_y).contains(&world[1])
        });
        if seen {
            list.pop_front();
        }
        seen
    }

    /// Whether a fall at `world` gets its own burst at `at`, or shares its neighbour's.
    fn pop_allowed(&mut self, world: [f32; 2], at: Instant) -> bool {
        // Half the pool stays free for the detonations themselves.
        if self.air_blasts.len() >= MAX_BLAST_INSTANCES / 2 {
            return false;
        }
        let zoom = self.view.map_or(1.0, |(_, zoom)| zoom);
        let cell = (POP_CELL_PX / zoom.max(0.01)).max(4.0);
        let key = (
            (world[0] / cell).floor() as i32,
            (world[1] / cell).floor() as i32,
        );
        let apart = |last: Instant| {
            let gap = at
                .saturating_duration_since(last)
                .max(last.saturating_duration_since(at));
            gap.as_secs_f32() >= POP_CELL_SECS
        };
        if self.pop_cells.get(&key).is_some_and(|&last| !apart(last)) {
            return false;
        }
        self.pop_cells.insert(key, at);
        true
    }

    fn alloc_seed(&mut self) -> f32 {
        self.next_seed = self.next_seed.wrapping_add(1);
        let mut h = self.next_seed.wrapping_mul(0x9E37_79B9);
        h ^= h >> 15;
        h = h.wrapping_mul(0x85EB_CA6B);
        h ^= h >> 13;
        (h & 0x00FF_FFFF) as f32 * (1.0 / 16_777_215.0)
    }

    /// Spawn a nuke detonation's visual layers (ground scorch + aerial fireball/shockwave/embers)
    /// and trigger a subtle proximity-scaled camera impulse if visible and motion is allowed.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_nuke_detonation(
        &mut self,
        tile_x: u32,
        tile_y: u32,
        inner_radius: u32,
        outer_radius: u32,
        owner_id: u16,
        map_w: u32,
        expand_dur: f32,
        now: Instant,
        reduced_motion: bool,
        camera: (f32, f32, f32),
        screen: (f32, f32),
        sf: f32,
    ) {
        let world_x = tile_x as f32 + 0.5;
        let world_y = tile_y as f32 + 0.5;
        let tile_idx = tile_y.saturating_mul(map_w).saturating_add(tile_x);
        let inner_f = inner_radius.max(1) as f32;
        let outer_f = outer_radius.max(inner_radius.saturating_add(4)) as f32;
        let seed = self.alloc_seed();
        self.nuke.detonate(
            NukeBomb::from_radii(inner_radius, outer_radius),
            [world_x, world_y],
            [inner_f, outer_f],
            expand_dur,
            owner_id,
            tile_idx,
            now,
        );
        let (_, settle) = self.nuke_callout(
            [world_x, world_y],
            inner_radius,
            outer_radius,
            owner_id,
            now,
        );
        let settle = now + Duration::from_secs_f32(settle);
        self.nuke_text_hold = Some(self.nuke_text_hold.map_or(settle, |hold| hold.max(settle)));

        Self::push_capped(
            &mut self.ground_blasts,
            ActiveBlast {
                world_x,
                world_y,
                tile_idx,
                owner_id,
                inner_radius: inner_f,
                outer_radius: outer_f,
                start_time: now,
                expand_dur,
                lifetime_secs: GROUND_SCORCH_LIFETIME_SECS,
                kind: BlastKind::GroundScorch,
                seed,
                height: None,
            },
        );

        Self::push_capped(
            &mut self.air_blasts,
            ActiveBlast {
                world_x,
                world_y,
                tile_idx,
                owner_id,
                inner_radius: inner_f,
                outer_radius: outer_f,
                start_time: now,
                expand_dur,
                lifetime_secs: NUKE_AIR_LIFETIME_SECS,
                kind: BlastKind::NukeAir,
                seed,
                height: None,
            },
        );

        if expand_dur > 0.0 && !reduced_motion {
            self.recent_detonations.push(RecentNukeDetonation {
                tile_x,
                tile_y,
                inner_radius,
                outer_radius,
                owner_id,
                start_time: now,
                expand_dur,
            });
            self.trigger_camera_shake(world_x, world_y, inner_f, now, camera, screen, sf);
        }
    }

    /// Nozzle flash, backblast and sparks at a battery that just fired (docs/sam-vfx.md § Tobera).
    pub(crate) fn sam_launch(&mut self, launch: super::movers::SamLaunch, now: Instant) {
        self.nuke.launch(launch, now);
    }

    /// Exhaust sparks shed by the interceptors in flight (docs/sam-vfx.md § Misil).
    pub(crate) fn sam_exhaust(&mut self, nozzles: &[super::movers::SamExhaust], now: Instant) {
        self.nuke.exhaust(nozzles, now);
    }

    /// Spawn a mid-air SAM interception burst where the intercepted nuke is drawn, sized by
    /// the bomb it caught and styled by the battery's tier (docs/sam-vfx.md).
    pub fn spawn_sam_airburst(
        &mut self,
        world: [f32; 2],
        height: Option<f32>,
        tile_idx: u32,
        bomb: NukeBomb,
        tier: u8,
        now: Instant,
    ) {
        let [world_x, world_y] = world;
        self.nuke.intercept(world, height, bomb, tier, now);
        // A Hydrogen bomb comes apart in two beats: a smaller first charge, then the full one.
        let cores: &[(f32, f32)] = if bomb == NukeBomb::Hydrogen {
            &[(0.0, 0.65), (0.1, 1.0)]
        } else {
            &[(0.0, 1.0)]
        };
        for &(delay, scale) in cores {
            let radius = bomb.radius() * scale;
            let seed = self.alloc_seed();
            Self::push_capped(
                &mut self.air_blasts,
                ActiveBlast {
                    world_x,
                    world_y,
                    tile_idx,
                    owner_id: 0,
                    inner_radius: radius * 0.5,
                    outer_radius: radius,
                    start_time: now + std::time::Duration::from_secs_f32(delay),
                    expand_dur: bomb.code(tier),
                    lifetime_secs: SAM_AIRBURST_LIFETIME_SECS,
                    kind: BlastKind::SamAirburst,
                    seed,
                    height,
                },
            );
        }
    }

    pub fn spawn_staging(&mut self, tile: u32, width: u32, owner: u16, split: bool, now: Instant) {
        let w = width.max(1);
        let world_x = (tile % w) as f32 + 0.5;
        let world_y = (tile / w) as f32 + 0.5;
        self.spawn_staging_world([world_x, world_y], tile, owner, split, now);
    }

    pub fn spawn_staging_world(
        &mut self,
        world_pos: [f32; 2],
        tile: u32,
        owner: u16,
        split: bool,
        now: Instant,
    ) {
        let seed = self.alloc_seed();
        Self::push_capped(
            &mut self.air_blasts,
            ActiveBlast {
                world_x: world_pos[0],
                world_y: world_pos[1],
                tile_idx: tile,
                owner_id: owner,
                inner_radius: 1.0,
                outer_radius: if split { 16.0 } else { 10.0 },
                start_time: now,
                expand_dur: 0.0,
                lifetime_secs: if split { 0.55 } else { 0.42 },
                kind: if split {
                    BlastKind::Split
                } else {
                    BlastKind::Launch
                },
                seed,
                height: None,
            },
        );
    }

    /// Spawn a localized demolition shockwave & debris burst on an existing building (e.g. CityDenial downgrade).
    pub fn spawn_building_demolition(
        &mut self,
        building: &BuildingSnapshot,
        map_w: u32,
        now: Instant,
    ) {
        if map_w == 0 {
            return;
        }
        let bx = building.tile_idx % map_w;
        let by = building.tile_idx / map_w;
        let (world_x, world_y) = building_footprint_world_center(building.kind, bx, by);
        let level = building.active_level().max(1);
        let (tier, outer_radius) = building_demolition_tier_and_radius(building.kind, level);
        // No wave here: half the material and dust, thrown all around.
        self.nuke.collapse(
            nuke::Collapse {
                world: [world_x, world_y],
                radius: outer_radius,
                footprint: ruin_footprint(building.kind, level),
                era: level.clamp(1, 8) - 1,
                tier,
                blast_dir: None,
                owner: building.owner_id,
                tile: building.tile_idx,
            },
            now,
        );
        let seed = self.alloc_seed();
        Self::push_capped(
            &mut self.air_blasts,
            ActiveBlast {
                world_x,
                world_y,
                tile_idx: building.tile_idx,
                owner_id: building.owner_id,
                inner_radius: outer_radius * 0.48,
                outer_radius,
                start_time: now,
                expand_dur: tier,
                lifetime_secs: BUILDING_POP_LIFETIME_SECS,
                kind: BlastKind::BuildingPop,
                seed,
                height: None,
            },
        );
    }

    /// Spawn an entity elimination / sovereign collapse or naval sinking burst in the air pass.
    /// `mode`: `0.0` = Tribe/Bot, `1.0` = Sovereign Player/Empire, `2.0` = Nuclear Kill, `3.0` = Naval Sunk.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn_entity_death(
        &mut self,
        world_x: f32,
        world_y: f32,
        tile_idx: u32,
        owner_id: u16,
        rgb: [f32; 3],
        mode: f32,
        now: Instant,
    ) {
        let outer_radius = if mode > 2.5 {
            8.0
        } else if mode > 1.5 {
            15.5
        } else if mode > 0.5 {
            13.5
        } else {
            9.5
        };
        let seed = self.alloc_seed();
        Self::push_capped(
            &mut self.air_blasts,
            ActiveBlast {
                world_x,
                world_y,
                tile_idx,
                owner_id,
                inner_radius: pack_rgb_f32(rgb),
                outer_radius,
                start_time: now,
                expand_dur: mode,
                lifetime_secs: ENTITY_DEATH_LIFETIME_SECS,
                kind: BlastKind::EntityDeath,
                seed,
                height: None,
            },
        );
    }

    /// Match fleets sunk by nuclear detonations against this tick's detonations so they remain
    /// intact until the outward shockwave front crosses them, then animate destruction/sinking.
    /// Must run before `register_dying_buildings` (which clears `recent_detonations`).
    pub fn register_dying_ships(
        &mut self,
        prev_fleets: &[FleetSnapshot],
        players: &[PlayerSnapshot],
        map_w: u32,
    ) {
        if self.pending_nuked_fleets.is_empty() {
            return;
        }
        if map_w == 0 || self.recent_detonations.is_empty() {
            self.pending_nuked_fleets.clear();
            return;
        }
        let mut fleet_ids = std::mem::take(&mut self.pending_nuked_fleets);
        let mut owner_rgb: HashMap<u16, [f32; 3]> = HashMap::new();
        for fleet_id in fleet_ids.drain(..) {
            // Fleet snapshots keep the engine's ID order.
            let Ok(index) = prev_fleets.binary_search_by_key(&fleet_id, |fleet| fleet.id) else {
                continue;
            };
            let fleet = &prev_fleets[index];
            let tile_x = fleet.current_tile % map_w;
            let tile_y = fleet.current_tile / map_w;
            let (world_x, world_y) = super::movers::fleet_world_pos(fleet, map_w);
            let Some((trigger_at, spawn_time, _, blast_dir)) = match_nuke_wave_hit(
                &self.recent_detonations,
                tile_x,
                tile_y,
                world_x,
                world_y,
                true,
            ) else {
                continue;
            };
            if !Self::make_room(
                &mut self.dying_ships,
                MAX_DYING_SHIPS,
                self.view,
                [world_x, world_y],
            ) {
                continue;
            }
            let rgb = *owner_rgb.entry(fleet.owner_id).or_insert_with(|| {
                players
                    .iter()
                    .find(|p| p.id == fleet.owner_id)
                    .map(|p| {
                        sow_core::player::player_territory_rgb(
                            p.player_type,
                            p.team,
                            p.color,
                            p.is_campaign_faction,
                        )
                    })
                    .unwrap_or([0.5, 0.5, 0.5])
            });
            let seed = self.alloc_seed();
            self.dying_ships.push_back(DyingShip {
                world_x,
                world_y,
                tile_idx: fleet.current_tile,
                owner_id: fleet.owner_id,
                unit_type: fleet.unit_type,
                rgb,
                blast_dir,
                spawn_time,
                trigger_at,
                popped: false,
                seed,
            });
        }
        self.pending_nuked_fleets = fleet_ids;
    }

    /// Trade carts caught in this tick's detonations: their trip ended (the link is gone or
    /// started over), so each one bursts on the road when the wave reaches it.
    /// Must run before `register_dying_buildings` (which clears `recent_detonations`).
    pub fn register_nuked_carts(
        &mut self,
        previous: &[RailwayLink],
        current: &[RailwayLink],
        tick: u64,
        map_w: u32,
    ) {
        if map_w == 0 || self.recent_detonations.is_empty() || previous.is_empty() {
            return;
        }
        let trips: HashMap<u64, u64> = current
            .iter()
            .map(|link| (link.from_building_id, link.opened_at))
            .collect();
        for link in previous {
            if link.period_ticks == 0 || trips.get(&link.from_building_id) == Some(&link.opened_at)
            {
                continue;
            }
            let Some(tile) = sow_core::building::cart_tile_at_tick(link, tick, map_w) else {
                continue;
            };
            let (tile_x, tile_y) = (tile % map_w, tile / map_w);
            let (world_x, world_y) = (tile_x as f32 + 0.5, tile_y as f32 + 0.5);
            let Some((trigger_at, ..)) = match_nuke_wave_hit(
                &self.recent_detonations,
                tile_x,
                tile_y,
                world_x,
                world_y,
                true,
            ) else {
                continue;
            };
            if !self.pop_allowed([world_x, world_y], trigger_at) {
                continue;
            }
            let seed = self.alloc_seed();
            Self::push_capped(
                &mut self.air_blasts,
                ActiveBlast {
                    world_x,
                    world_y,
                    tile_idx: tile,
                    owner_id: link.owner_id,
                    inner_radius: CART_POP_RADIUS * 0.48,
                    outer_radius: CART_POP_RADIUS,
                    start_time: trigger_at,
                    expand_dur: 0.0,
                    lifetime_secs: BUILDING_POP_LIFETIME_SECS,
                    kind: BlastKind::BuildingPop,
                    seed,
                    height: None,
                },
            );
        }
    }

    /// Match vanished buildings against this tick's nuke detonations (or direct combat demolition)
    /// so they remain intact until the shockwave crosses their footprint, then animate through
    /// impact flash, squash-stretch, shard shatter, and structural collapse.
    pub fn register_dying_buildings<'a>(
        &mut self,
        vanished: impl IntoIterator<Item = &'a BuildingSnapshot> + Clone,
        map_w: u32,
        now: Instant,
        allow_non_nuke: bool,
    ) {
        if map_w == 0 || (self.recent_detonations.is_empty() && !allow_non_nuke) {
            self.recent_detonations.clear();
            return;
        }
        let vanished_cities: HashSet<u32> = vanished
            .clone()
            .into_iter()
            .filter(|b| b.kind == BuildingKind::City)
            .map(|b| b.tile_idx)
            .collect();
        for b in vanished {
            if b.kind != BuildingKind::City && vanished_cities.contains(&b.tile_idx) {
                continue;
            }
            let bx = b.tile_idx % map_w;
            let by = b.tile_idx / map_w;
            let (world_x, world_y) = building_footprint_world_center(b.kind, bx, by);
            let best_hit =
                match_nuke_wave_hit(&self.recent_detonations, bx, by, world_x, world_y, false);
            let resolved = best_hit.or_else(|| {
                allow_non_nuke.then(|| {
                    let ang = ((b.id as u32).wrapping_mul(2654435761) as f32)
                        * (std::f32::consts::TAU / 4_294_967_295.0);
                    (now, now, b.owner_id, [ang.cos(), ang.sin()])
                })
            });
            if let Some((trigger_at, spawn_time, owner_id, blast_dir)) = resolved {
                if !Self::make_room(
                    &mut self.dying_buildings,
                    MAX_DYING_BUILDINGS,
                    self.view,
                    [world_x, world_y],
                ) {
                    continue;
                }
                let seed = self.alloc_seed();
                self.dying_buildings.push_back(DyingBuilding {
                    building: b.clone(),
                    world_x,
                    world_y,
                    owner_id,
                    blast_dir,
                    spawn_time,
                    trigger_at,
                    popped: false,
                    seed,
                });
            }
        }
        self.recent_detonations.clear();
    }

    /// Active dying ships for `MoverScene::pack_dying_ships` through pre-wave tremor and sinking.
    pub fn dying_ships_for_render(
        &self,
        now: Instant,
    ) -> impl Iterator<Item = DyingShipRender> + '_ {
        self.dying_ships.iter().filter_map(move |ds| {
            collapse_phase(ds.spawn_time, ds.trigger_at, SHIP_COLLAPSE_SECS, now).map(|phase| {
                DyingShipRender {
                    world_x: ds.world_x,
                    world_y: ds.world_y,
                    tile_idx: ds.tile_idx,
                    owner_id: ds.owner_id,
                    unit_type: ds.unit_type,
                    rgb: ds.rgb,
                    blast_dir: ds.blast_dir,
                    seed: ds.seed,
                    phase,
                }
            })
        })
    }

    /// Active dying buildings for `overlays.rs` to draw through pre-wave tremor and post-impact collapse.
    pub fn dying_buildings_for_render(
        &self,
        now: Instant,
    ) -> impl Iterator<Item = DyingBuildingRender<'_>> {
        self.dying_buildings.iter().filter_map(move |db| {
            collapse_phase(db.spawn_time, db.trigger_at, BUILDING_COLLAPSE_SECS, now).map(|phase| {
                DyingBuildingRender {
                    building: &db.building,
                    world_x: db.world_x,
                    world_y: db.world_y,
                    blast_dir: db.blast_dir,
                    seed: db.seed,
                    phase,
                    burn: if db.trigger_at > db.spawn_time {
                        let t = now.saturating_duration_since(db.spawn_time).as_secs_f32();
                        (1.0 - t / FLASH_BURN_SECS).max(0.0)
                    } else {
                        0.0
                    },
                }
            })
        })
    }

    /// Where the nuclear ovation sits and how long it waits (`nuke_callout_anchor`). A MIRV
    /// warhead's goes above its salvo's shared cloud once one is gathering, so the whole salvo
    /// gets one ovation there. Call after `spawn_nuke_detonation` for this detonation.
    pub fn nuke_callout(
        &self,
        epicenter: [f32; 2],
        inner_radius: u32,
        outer_radius: u32,
        owner_id: u16,
        now: Instant,
    ) -> ([f32; 2], f32) {
        let bomb = NukeBomb::from_radii(inner_radius, outer_radius);
        (bomb == NukeBomb::MirvWarhead)
            .then(|| {
                self.nuke.salvo_callout(
                    owner_id,
                    epicenter,
                    nuke_callout_delay(NukeBomb::Atom),
                    now,
                )
            })
            .flatten()
            .unwrap_or_else(|| nuke_callout_anchor(epicenter, inner_radius, outer_radius))
    }

    /// When a nuke's death plates may show, if a mushroom is still rising.
    pub fn nuke_text_hold(&self, now: Instant) -> Option<Instant> {
        self.nuke_text_hold.filter(|&hold| hold > now)
    }

    /// A screen kick that is not tied to a world position (the viewer's own elimination).
    /// Never stronger than a running shake; `camera_shake_offset` mutes it for reduced motion.
    pub fn kick_camera(&mut self, amplitude_px: f32, now: Instant) {
        let seed = self.alloc_seed();
        let running = self.shake.start_time.is_some_and(|start| {
            now.saturating_duration_since(start).as_secs_f32() < self.shake.duration_secs
                && self.shake.amplitude_px >= amplitude_px
        });
        if !running {
            self.shake = CameraShakeState {
                start_time: Some(now),
                amplitude_px,
                duration_secs: CAMERA_SHAKE_DURATION_SECS * 1.6,
                seed,
            };
        }
    }

    /// Render-only camera shake offset in physical pixels (never mutates persistent camera state).
    pub fn camera_shake_offset(&mut self, now: Instant, reduced_motion: bool) -> [f32; 2] {
        if reduced_motion {
            self.shake.start_time = None;
            return [0.0, 0.0];
        }
        let Some(start) = self.shake.start_time else {
            let [dx, dy] = self.deploy.shake(now);
            let [ax, ay] = self.attack.shake(now);
            let [fx, fy] = self.defense.shake(now);
            let [nx, ny] = self.nuke.shake(now);
            return [dx + ax + fx + nx, dy + ay + fy + ny];
        };
        let elapsed = now.saturating_duration_since(start).as_secs_f32();
        let duration = self.shake.duration_secs.max(0.01);
        if elapsed >= duration {
            self.shake.start_time = None;
            return [0.0, 0.0];
        }
        // The decay stretches with the length, so a longer kick also rings longer.
        let decay = (-11.0 * CAMERA_SHAKE_DURATION_SECS / duration * elapsed).exp()
            * (1.0 - elapsed / duration);
        let amp = self.shake.amplitude_px * decay;
        let phase = self.shake.seed * std::f32::consts::TAU;
        [
            (elapsed * 58.0 + phase).sin() * amp,
            (elapsed * 67.0 - phase * 1.3).cos() * amp,
        ]
    }

    /// Advance timers, trigger wave-synced building pops, frustum-cull, and upload active
    /// ground & aerial blast instances into `renderer`.
    pub fn pack_gpu(&mut self, params: &BlastPackParams<'_>, renderer: &mut BlastRenderer) {
        self.pack_instances(params, |air, inst| {
            if air {
                renderer.push_air(inst);
            } else {
                renderer.push_ground(inst);
            }
        });
    }

    fn pack_instances(
        &mut self,
        params: &BlastPackParams<'_>,
        mut push: impl FnMut(bool, BlastInstanceGpu),
    ) {
        let zoom = params.camera_zoom.max(0.0001);
        let view_min_x = -params.camera_x / zoom;
        let view_max_x = (params.screen_w - params.camera_x) / zoom;
        let y_bounds = [
            -params.camera_y / zoom,
            (params.screen_h - params.camera_y) / zoom,
        ];
        let [view_min_y, view_max_y] = params
            .tabletop
            .map_or(y_bounds, |table| table.unproject_y_bounds(y_bounds));
        self.view = Some(([view_min_x, view_max_x, view_min_y, view_max_y], zoom));
        self.pop_cells.retain(|_, last| {
            params.now.saturating_duration_since(*last).as_secs_f32() < POP_CELL_SECS
        });

        self.deploy.pack(params, &mut push);
        self.launch.pack(params, &mut push);
        self.attack.pack(params, &mut push);
        self.defense.pack(params, &mut push);
        // Under the core burst, whose flash and ring stay on top.
        self.nuke.pack(params, &mut push);
        self.advance_dying_buildings(params.now);
        self.advance_dying_ships(params.now);

        self.ground_blasts.retain(|b| {
            params
                .now
                .saturating_duration_since(b.start_time)
                .as_secs_f32()
                < b.lifetime_secs
        });
        self.air_blasts.retain(|b| {
            params
                .now
                .saturating_duration_since(b.start_time)
                .as_secs_f32()
                < b.lifetime_secs
        });

        if self.ground_blasts.is_empty() && self.air_blasts.is_empty() {
            self.nuke.pack_ruins(params, &mut push);
            return;
        }

        let view = (view_min_x, view_max_x, view_min_y, view_max_y);
        let viewport_area = params.screen_w * params.screen_h;
        let quality = params.graphics_quality;
        let is_low = quality == crate::ui::settings::GraphicsQuality::Low;
        let is_mid = quality == crate::ui::settings::GraphicsQuality::Medium;

        // 1. Ground pass: scorched craters & cooling magma fissures.
        // Keep full craters up to a tactical salvo (40); only downgrade to ThermalGlint under
        // extreme multi-MIRV saturation, while switching shader to fast_lod above 10 for GPU speed.
        {
            let fast_lod = !matches!(quality, crate::ui::settings::GraphicsQuality::High)
                || self.ground_blasts.len() > 10;
            let dense = if is_low {
                self.ground_blasts.len() > 8
            } else if is_mid {
                self.ground_blasts.len() > 20
            } else {
                self.ground_blasts.len() > 40
            };
            let mut budget = viewport_area
                * if is_low {
                    0.25
                } else if is_mid {
                    0.35
                } else {
                    0.70
                };
            let mut occupied = [0u32; 24];
            for b in self.ground_blasts.iter().rev() {
                let Some(mut inst) = Self::build_gpu_instance(b, params, view) else {
                    continue;
                };
                if fast_lod || params.reduced_motion {
                    inst.seed += 2.0;
                }
                if dense
                    && !Self::filter_dense_glint(
                        &mut inst,
                        &mut budget,
                        &mut occupied,
                        params,
                        viewport_area,
                        10.0 / zoom,
                        0.0,
                    )
                {
                    continue;
                }
                push(false, inst);
            }
        }
        // Rubble lies on the scorch.
        self.nuke.pack_ruins(params, &mut push);

        // 2. Air pass: separate primary nuke blasts from secondary building/SAM pops and entity
        //    deaths so building pops never starve or overwrite NukeAir fireballs, and draw
        //    building pops + entity deaths ON TOP of NukeAir smoke.
        if !self.air_blasts.is_empty() {
            let mut nuke_count = 0usize;
            let mut pop_count = 0usize;
            let mut death_count = 0usize;
            for b in &self.air_blasts {
                match b.kind {
                    BlastKind::NukeAir | BlastKind::Launch | BlastKind::Split => nuke_count += 1,
                    BlastKind::BuildingPop | BlastKind::SamAirburst => pop_count += 1,
                    BlastKind::EntityDeath => death_count += 1,
                    BlastKind::GroundScorch => {}
                }
            }

            // 2a. Primary nuke fireballs, shockwaves, launches & MIRV splits (base air layer).
            let nuke_fast_lod =
                !matches!(quality, crate::ui::settings::GraphicsQuality::High) || nuke_count > 10;
            let nuke_dense = if is_low {
                nuke_count > 12
            } else if is_mid {
                nuke_count > 20
            } else {
                nuke_count > 40
            };
            let mut nuke_budget = viewport_area
                * if is_low {
                    0.25
                } else if is_mid {
                    0.35
                } else {
                    0.70
                };
            let mut nuke_occupied = [0u32; 24];
            for b in self.air_blasts.iter().rev() {
                if !matches!(
                    b.kind,
                    BlastKind::NukeAir | BlastKind::Launch | BlastKind::Split
                ) {
                    continue;
                }
                let Some(mut inst) = Self::build_gpu_instance(b, params, view) else {
                    continue;
                };
                if nuke_fast_lod || params.reduced_motion {
                    inst.seed += 2.0;
                }
                if nuke_dense
                    && b.kind == BlastKind::NukeAir
                    && !Self::filter_dense_glint(
                        &mut inst,
                        &mut nuke_budget,
                        &mut nuke_occupied,
                        params,
                        viewport_area,
                        15.0 / zoom,
                        1.0,
                    )
                {
                    continue;
                }
                push(true, inst);
            }

            // 2b. Wave-synced building demolition pops & SAM airbursts (drawn over NukeAir).
            // Low skips passive BuildingPop bursts to keep SAM airbursts crisp at lower GPU cost.
            let pop_dense =
                !matches!(quality, crate::ui::settings::GraphicsQuality::High) || pop_count > 24;
            let pop_limit = if is_mid { 24 } else { 48 };
            let mut pop_budget = viewport_area * if is_mid { 0.03 } else { 0.06 };
            let mut pop_occupied = [0u32; 24];
            for b in self.air_blasts.iter().rev() {
                if is_low {
                    if b.kind != BlastKind::SamAirburst {
                        continue;
                    }
                } else if !matches!(b.kind, BlastKind::BuildingPop | BlastKind::SamAirburst) {
                    continue;
                }
                let Some(mut inst) = Self::build_gpu_instance(b, params, view) else {
                    continue;
                };
                if pop_dense || params.reduced_motion {
                    inst.seed += 2.0;
                }
                if pop_count > pop_limit {
                    let area = (inst.bound_radius * zoom * 2.0).powi(2).min(viewport_area);
                    if area > pop_budget {
                        let [x, y] = params.world_to_screen(inst.world_pos);
                        let col = ((x * 32.0 / params.screen_w.max(1.0)) as usize).min(31);
                        let row = ((y * 24.0 / params.screen_h.max(1.0)) as usize).min(23);
                        if pop_occupied[row] & (1 << col) != 0 {
                            continue;
                        }
                        pop_occupied[row] |= 1 << col;
                        inst.bound_radius = inst.bound_radius.min(16.0 / zoom);
                    } else {
                        pop_budget -= area;
                    }
                }
                push(true, inst);
            }

            // 2c. Sovereign entity elimination & naval sinking bursts (top air layer).
            let death_dense =
                !matches!(quality, crate::ui::settings::GraphicsQuality::High) || death_count > 12;
            let mut low_deaths_left = 6usize;
            for b in self.air_blasts.iter().rev() {
                if b.kind != BlastKind::EntityDeath {
                    continue;
                }
                if is_low {
                    if low_deaths_left == 0 {
                        break;
                    }
                    low_deaths_left -= 1;
                }
                let Some(mut inst) = Self::build_gpu_instance(b, params, view) else {
                    continue;
                };
                if death_dense || params.reduced_motion {
                    inst.seed += 2.0;
                }
                if is_low {
                    inst.bound_radius = inst.bound_radius.min(18.0 / zoom);
                } else if death_dense {
                    inst.bound_radius = inst.bound_radius.min(22.0 / zoom);
                }
                push(true, inst);
            }
        }
    }

    fn advance_dying_buildings(&mut self, now: Instant) {
        if self.dying_buildings.is_empty() {
            return;
        }
        let mut newly_popped = Vec::new();
        for db in &mut self.dying_buildings {
            if !db.popped && now >= db.trigger_at {
                db.popped = true;
                newly_popped.push((
                    db.world_x,
                    db.world_y,
                    db.building.tile_idx,
                    db.owner_id,
                    db.building.kind,
                    db.building.active_level().max(1),
                    db.blast_dir,
                ));
            }
        }
        for (world_x, world_y, tile_idx, owner_id, kind, level, blast_dir) in newly_popped {
            let (tier, outer_radius) = building_demolition_tier_and_radius(kind, level);
            self.nuke.collapse(
                nuke::Collapse {
                    world: [world_x, world_y],
                    radius: outer_radius,
                    footprint: ruin_footprint(kind, level),
                    era: level.clamp(1, 8) - 1,
                    tier,
                    blast_dir: Some(blast_dir),
                    owner: owner_id,
                    tile: tile_idx,
                },
                now,
            );
            // Cities and silos fall in material and dust instead of the pop.
            if tier >= 2.0 || !self.pop_allowed([world_x, world_y], now) {
                continue;
            }
            let seed = self.alloc_seed();
            Self::push_capped(
                &mut self.air_blasts,
                ActiveBlast {
                    world_x,
                    world_y,
                    tile_idx,
                    owner_id,
                    inner_radius: outer_radius * 0.48,
                    outer_radius,
                    start_time: now,
                    expand_dur: tier,
                    lifetime_secs: BUILDING_POP_LIFETIME_SECS,
                    kind: BlastKind::BuildingPop,
                    seed,
                    height: None,
                },
            );
        }
        self.dying_buildings.retain(|db| {
            now < db.trigger_at
                || now.saturating_duration_since(db.trigger_at).as_secs_f32()
                    < BUILDING_COLLAPSE_SECS
        });
    }

    fn advance_dying_ships(&mut self, now: Instant) {
        let mut i = self.dying_ships.len();
        while i > 0 {
            i -= 1;
            let (pop_event, expired) = {
                let ds = &mut self.dying_ships[i];
                let pop_event = if !ds.popped && now >= ds.trigger_at {
                    ds.popped = true;
                    Some((
                        ds.world_x,
                        ds.world_y,
                        ds.tile_idx,
                        ds.owner_id,
                        ds.unit_type,
                        ds.rgb,
                    ))
                } else {
                    None
                };
                let expired = now >= ds.trigger_at
                    && now.saturating_duration_since(ds.trigger_at).as_secs_f32()
                        >= SHIP_COLLAPSE_SECS;
                (pop_event, expired)
            };
            if let Some((world_x, world_y, tile_idx, owner_id, unit_type, rgb)) = pop_event
                && self.pop_allowed([world_x, world_y], now)
            {
                let (tier, outer_radius) = ship_demolition_tier_and_radius(unit_type);
                let seed = self.alloc_seed();
                Self::push_capped(
                    &mut self.air_blasts,
                    ActiveBlast {
                        world_x,
                        world_y,
                        tile_idx,
                        owner_id,
                        inner_radius: outer_radius * 0.48,
                        outer_radius,
                        start_time: now,
                        expand_dur: tier,
                        lifetime_secs: BUILDING_POP_LIFETIME_SECS,
                        kind: BlastKind::BuildingPop,
                        seed,
                        height: None,
                    },
                );
                self.spawn_entity_death(world_x, world_y, tile_idx, owner_id, rgb, 3.0, now);
            }
            if expired {
                self.dying_ships.swap_remove_back(i);
            }
        }
    }

    fn build_gpu_instance(
        b: &ActiveBlast,
        params: &BlastPackParams<'_>,
        view_bounds: (f32, f32, f32, f32),
    ) -> Option<BlastInstanceGpu> {
        if params.fog_of_war
            && b.owner_id != 0
            && b.owner_id != params.my_player_id
            && !params.fog_visible.contains(b.tile_idx)
        {
            return None;
        }
        let age = params
            .now
            .saturating_duration_since(b.start_time)
            .as_secs_f32();
        if age >= b.lifetime_secs || b.start_time > params.now {
            return None;
        }
        let zoom = params.camera_zoom.max(0.01);
        let bound_radius = match b.kind {
            BlastKind::EntityDeath => b
                .bound_radius(age)
                .max((26.0 / zoom).min(b.outer_radius * 3.2)),
            BlastKind::BuildingPop => b
                .bound_radius(age)
                .max((13.0 / zoom).min(b.outer_radius * 2.2)),
            BlastKind::SamAirburst => {
                b.bound_radius(age)
                    * (SAM_AIRBURST_MIN_SCREEN_PX / zoom / b.outer_radius.max(0.01)).max(1.0)
            }
            _ => b.bound_radius(age),
        };
        let (min_x, max_x, min_y, max_y) = view_bounds;
        if b.world_x + bound_radius < min_x
            || b.world_x - bound_radius > max_x
            || b.world_y + bound_radius < min_y
            || b.world_y - bound_radius > max_y
        {
            return None;
        }
        Some(BlastInstanceGpu {
            world_pos: [b.world_x, b.world_y],
            bound_radius,
            inner_radius: b.inner_radius,
            outer_radius: b.outer_radius,
            age_secs: age,
            expand_dur: b.expand_dur,
            lifetime_secs: b.lifetime_secs,
            kind: b.kind.gpu_code(),
            seed: b.seed,
            lift: params.tabletop.zip(b.height).map_or(0.0, |(table, h)| {
                h - table.ground_height([b.world_x, b.world_y])
            }),
        })
    }

    fn trigger_camera_shake(
        &mut self,
        world_x: f32,
        world_y: f32,
        inner_radius: f32,
        now: Instant,
        camera: (f32, f32, f32),
        screen: (f32, f32),
        sf: f32,
    ) {
        let (cam_x, cam_y, zoom) = camera;
        let (screen_w, screen_h) = screen;
        if screen_w <= 1.0 || screen_h <= 1.0 {
            return;
        }
        let sx = world_x * zoom + cam_x;
        let sy = world_y * zoom + cam_y;
        let dist_px = (sx - screen_w * 0.5).hypot(sy - screen_h * 0.5);
        let diag = screen_w.hypot(screen_h).max(1.0);
        let proximity = (1.0 - dist_px / (diag * 0.85)).clamp(0.0, 1.0);
        if proximity <= 0.02 {
            return;
        }
        let base_css_px = (2.8 + (inner_radius - 12.0).max(0.0) * 0.11).clamp(2.8, 6.2);
        let amp = base_css_px * sf.max(1.0) * proximity;
        let current_amp = self.shake.start_time.map_or(0.0, |start| {
            let elapsed = now.saturating_duration_since(start).as_secs_f32();
            if elapsed >= self.shake.duration_secs {
                0.0
            } else {
                self.shake.amplitude_px * (1.0 - elapsed / self.shake.duration_secs.max(0.01))
            }
        });
        if amp >= current_amp * 0.75 {
            self.shake = CameraShakeState {
                start_time: Some(now),
                amplitude_px: amp.max(current_amp),
                duration_secs: if inner_radius >= 24.0 {
                    HYDROGEN_SHAKE_DURATION_SECS
                } else {
                    CAMERA_SHAKE_DURATION_SECS
                },
                seed: self.alloc_seed(),
            };
        }
    }

    fn filter_dense_glint(
        inst: &mut BlastInstanceGpu,
        budget: &mut f32,
        occupied: &mut [u32; 24],
        params: &BlastPackParams<'_>,
        viewport_area: f32,
        glint_max_radius: f32,
        expand_dur: f32,
    ) -> bool {
        let zoom = params.camera_zoom.max(0.01);
        let area = (inst.bound_radius * zoom * 2.0).powi(2).min(viewport_area);
        if area <= *budget {
            *budget -= area;
            return true;
        }
        let [x, y] = params.world_to_screen(inst.world_pos);
        let col = ((x * 32.0 / params.screen_w.max(1.0)) as usize).min(31);
        let row = ((y * 24.0 / params.screen_h.max(1.0)) as usize).min(23);
        if occupied[row] & (1 << col) != 0 {
            return false;
        }
        occupied[row] |= 1 << col;
        inst.bound_radius = inst.bound_radius.min(glint_max_radius);
        inst.kind = sow_render::BLAST_KIND_THERMAL_GLINT;
        inst.expand_dur = expand_dur;
        true
    }

    fn push_capped(list: &mut Vec<ActiveBlast>, blast: ActiveBlast) {
        if list.len() >= MAX_BLAST_INSTANCES {
            // Prefer evicting secondary pops/airbursts before dropping a fresh primary nuke blast.
            if let Some(pos) = list
                .iter()
                .position(|b| matches!(b.kind, BlastKind::BuildingPop | BlastKind::SamAirburst))
            {
                list.remove(pos);
            } else {
                list.remove(0);
            }
        }
        list.push(blast);
    }
}

/// Exact inverse of `crater_front_fraction(t) = 1 - (1 - t)^2.2`:
/// computes the timestamp when the outward shockwave front reaches distance `dist`.
pub fn building_wave_hit_time(
    start_time: Instant,
    expand_dur: f32,
    dist: f32,
    inner_radius: f32,
) -> Instant {
    if expand_dur <= 0.0 || inner_radius <= 0.0 {
        return start_time;
    }
    let frac = (dist / inner_radius).clamp(0.0, 1.0);
    let t_hit = 1.0 - (1.0 - frac).powf(1.0 / 2.2);
    start_time + Duration::from_secs_f32((t_hit * expand_dur).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_hit_time_matches_crater_front_fraction_inverse() {
        let t0 = Instant::now();
        let dur = 0.5;
        let inner = 20.0;
        let hit = building_wave_hit_time(t0, dur, 10.0, inner);
        let elapsed = hit.duration_since(t0).as_secs_f32();
        let front = inner * crater_front_fraction(elapsed / dur);
        assert!((front - 10.0).abs() < 0.05, "front={front}");

        let packed = pack_rgb_f32([1.0, 0.5, 0.0]);
        let p = packed.round() as u32;
        assert_eq!(p >> 12, 63);
        assert_eq!((p >> 6) & 63, 32);
        assert_eq!(p & 63, 0);
    }

    #[test]
    fn reduced_motion_suppresses_camera_shake_and_dying_buildings() {
        let mut scene = BlastScene::new();
        let t0 = Instant::now();
        scene.spawn_nuke_detonation(
            50,
            50,
            22,
            55,
            1,
            200,
            0.0,
            t0,
            true,
            (0.0, 0.0, 2.0),
            (1280.0, 720.0),
            1.0,
        );
        assert_eq!(
            scene.camera_shake_offset(t0 + Duration::from_millis(50), true),
            [0.0, 0.0]
        );
        assert!(!scene.has_recent_detonations());

        // When motion is allowed, vanished buildings register wave-synced PreWave -> Collapsing phases
        // and deduplicate non-City sub-buildings sharing a City's tile.
        scene.spawn_nuke_detonation(
            50,
            50,
            22,
            55,
            1,
            200,
            0.45,
            t0,
            false,
            (0.0, 0.0, 2.0),
            (1280.0, 720.0),
            1.0,
        );
        let city_tile = 50 * 200 + 60;
        let vanished = vec![
            BuildingSnapshot {
                id: 1,
                kind: BuildingKind::City,
                tile_idx: city_tile,
                owner_id: 2,
                level: 2,
                under_construction: false,
                ticks_until_complete: 0,
                has_anti_nuke: false,
                nuke_ready: false,
                arsenal_build: None,
                warship_queue: Vec::new(),
                sam_cooldown_ticks: 0,
                upgrade_target_level: 0,
                base_level: 1,
            },
            BuildingSnapshot {
                id: 2,
                kind: BuildingKind::TradingPost,
                tile_idx: city_tile,
                owner_id: 2,
                level: 1,
                under_construction: false,
                ticks_until_complete: 0,
                has_anti_nuke: false,
                nuke_ready: false,
                arsenal_build: None,
                warship_queue: Vec::new(),
                sam_cooldown_ticks: 0,
                upgrade_target_level: 0,
                base_level: 1,
            },
        ];
        scene.register_dying_buildings(&vanished, 200, t0, true);
        let pre: Vec<_> = scene.dying_buildings_for_render(t0).collect();
        assert_eq!(pre.len(), 1);
        assert!(matches!(pre[0].phase, DyingBuildingPhase::PreWave(_)));
        let mid: Vec<_> = scene
            .dying_buildings_for_render(t0 + Duration::from_millis(350))
            .collect();
        assert_eq!(mid.len(), 1);
        assert!(matches!(mid[0].phase, DyingBuildingPhase::Collapsing(_)));
    }

    #[test]
    fn cap_evicts_secondary_pops_before_primary_nuke_blasts() {
        let mut scene = BlastScene::new();
        let t0 = Instant::now();
        scene.spawn_nuke_detonation(
            10,
            10,
            12,
            30,
            1,
            100,
            0.4,
            t0,
            false,
            (0.0, 0.0, 2.0),
            (800.0, 600.0),
            1.0,
        );
        scene.spawn_entity_death(20.5, 20.5, 2020, 1, [0.9, 0.2, 0.2], 1.0, t0);
        for i in 0..(MAX_BLAST_INSTANCES + 8) {
            scene.spawn_sam_airburst(
                [(i % 100) as f32 + 0.5, (i / 100) as f32 + 0.5],
                None,
                i as u32,
                NukeBomb::Atom,
                3,
                t0,
            );
        }
        assert_eq!(scene.air_blasts.len(), MAX_BLAST_INSTANCES);
        assert!(
            scene
                .air_blasts
                .iter()
                .any(|b| b.kind == BlastKind::NukeAir),
            "primary nuke blast should survive SAM burst overflow"
        );
        assert!(
            scene
                .air_blasts
                .iter()
                .any(|b| b.kind == BlastKind::EntityDeath),
            "entity death blast should survive SAM burst overflow"
        );
    }

    #[test]
    fn frustum_culling_skips_offscreen_blasts() {
        let t0 = Instant::now();
        let blast = ActiveBlast {
            world_x: 500.0,
            world_y: 500.0,
            tile_idx: 0,
            owner_id: 1,
            inner_radius: 12.0,
            outer_radius: 30.0,
            start_time: t0,
            expand_dur: 0.45,
            lifetime_secs: NUKE_AIR_LIFETIME_SECS,
            kind: BlastKind::NukeAir,
            seed: 0.5,
            height: None,
        };
        let fog = DenseBitSet::new();
        let params = BlastPackParams {
            tabletop: None,
            camera_x: 0.0,
            camera_y: 0.0,
            camera_zoom: 2.0,
            screen_w: 400.0,
            screen_h: 400.0,
            reduced_motion: false,
            fog_of_war: false,
            my_player_id: 1,
            fog_visible: &fog,
            now: t0 + Duration::from_millis(50),
            graphics_quality: crate::ui::settings::GraphicsQuality::High,
        };
        let offscreen = BlastScene::build_gpu_instance(&blast, &params, (0.0, 200.0, 0.0, 200.0));
        assert!(offscreen.is_none());
        let onscreen =
            BlastScene::build_gpu_instance(&blast, &params, (450.0, 550.0, 450.0, 550.0));
        assert!(onscreen.is_some());

        // Far-zoom EntityDeath and direct non-nuke demolition building pops stay legible and advance cleanly.
        let mut scene = BlastScene::new();
        let tower = BuildingSnapshot {
            id: 7,
            kind: BuildingKind::Tower,
            tile_idx: 2050,
            owner_id: 2,
            level: 3,
            under_construction: false,
            ticks_until_complete: 0,
            has_anti_nuke: false,
            nuke_ready: false,
            arsenal_build: None,
            warship_queue: Vec::new(),
            sam_cooldown_ticks: 0,
            upgrade_target_level: 0,
            base_level: 1,
        };
        scene.register_dying_buildings(&[tower.clone()], 100, t0, true);
        let immediate: Vec<_> = scene.dying_buildings_for_render(t0).collect();
        assert_eq!(immediate.len(), 1);
        assert!(matches!(
            immediate[0].phase,
            DyingBuildingPhase::Collapsing(_)
        ));
        scene.advance_dying_buildings(t0);
        assert_eq!(scene.air_blasts.len(), 1);
        assert_eq!(scene.air_blasts[0].kind, BlastKind::BuildingPop);

        scene.spawn_building_demolition(&tower, 100, t0);
        assert_eq!(scene.air_blasts.len(), 2);

        scene.spawn_entity_death(50.5, 20.5, 2050, 2, [0.2, 0.8, 0.4], 1.0, t0);
        let far_params = BlastPackParams {
            camera_zoom: 0.25,
            ..params
        };
        let death_inst = BlastScene::build_gpu_instance(
            scene.air_blasts.last().unwrap(),
            &far_params,
            (0.0, 200.0, 0.0, 200.0),
        )
        .expect("onscreen entity death instance");
        assert_eq!(death_inst.kind, BLAST_KIND_ENTITY_DEATH);
        assert!(death_inst.bound_radius >= 13.5);

        // Single nuke destroying 16 buildings must keep full NukeAir fireball at base of air layer
        // and draw BuildingPop + EntityDeath instances on top without downgrading to ThermalGlint.
        let mut strike_scene = BlastScene::new();
        strike_scene.spawn_nuke_detonation(
            50,
            50,
            22,
            55,
            1,
            100,
            0.35,
            t0,
            false,
            (0.0, 0.0, 4.0),
            (1280.0, 720.0),
            1.0,
        );
        for i in 0..16u32 {
            let mut b = tower.clone();
            b.id = 100 + u64::from(i);
            b.tile_idx = (46 + (i / 4) * 2) * 100 + (46 + (i % 4) * 2);
            strike_scene.spawn_building_demolition(&b, 100, t0);
        }
        strike_scene.spawn_entity_death(52.5, 52.5, 5252, 2, [0.9, 0.2, 0.1], 2.0, t0);
        let strike_params = BlastPackParams {
            tabletop: None,
            camera_x: 400.0,
            camera_y: 160.0,
            camera_zoom: 4.0,
            screen_w: 1280.0,
            screen_h: 720.0,
            reduced_motion: false,
            fog_of_war: false,
            my_player_id: 1,
            fog_visible: &fog,
            now: t0 + Duration::from_millis(120),
            graphics_quality: crate::ui::settings::GraphicsQuality::High,
        };
        let mut ground_out = Vec::new();
        let mut air_out = Vec::new();
        strike_scene.pack_instances(&strike_params, |air, inst| {
            if air {
                air_out.push(inst);
            } else {
                ground_out.push(inst);
            }
        });
        assert_eq!(ground_out.len(), 1);
        assert_eq!(ground_out[0].kind, BLAST_KIND_GROUND_SCORCH);
        assert_eq!(air_out.len(), 18);
        assert_eq!(air_out[0].kind, BLAST_KIND_NUKE_AIR);
        assert!(air_out[0].bound_radius > 20.0);
        assert!(
            air_out[0].seed < 1.5,
            "single nuke should not be forced to fast_lod"
        );
        assert!(
            air_out[1..17]
                .iter()
                .all(|inst| inst.kind == BLAST_KIND_BUILDING_POP),
            "building pops must render as BLAST_KIND_BUILDING_POP over NukeAir"
        );
        assert_eq!(air_out[17].kind, BLAST_KIND_ENTITY_DEATH);

        // Dense MIRV saturation: 12 nukes + 100 buildings + 15 entity deaths stay bounded and
        // preserve distinct BuildingPop and EntityDeath kinds on top of NukeAir/ThermalGlint.
        let mut mirv_scene = BlastScene::new();
        for i in 0..12u32 {
            mirv_scene.spawn_nuke_detonation(
                20 + (i % 4) * 18,
                20 + (i / 4) * 18,
                22,
                55,
                1,
                100,
                0.35,
                t0,
                false,
                (0.0, 0.0, 4.0),
                (1280.0, 720.0),
                1.0,
            );
        }
        for i in 0..100u32 {
            let mut b = tower.clone();
            b.id = 1000 + u64::from(i);
            b.tile_idx = (10 + (i / 10) * 6) * 100 + (10 + (i % 10) * 6);
            mirv_scene.spawn_building_demolition(&b, 100, t0);
        }
        for i in 0..15u32 {
            let tx = 15 + (i % 5) * 12;
            let ty = 15 + (i / 5) * 12;
            mirv_scene.spawn_entity_death(
                tx as f32 + 0.5,
                ty as f32 + 0.5,
                ty * 100 + tx,
                2,
                [0.8, 0.3, 0.2],
                2.0,
                t0,
            );
        }
        ground_out.clear();
        air_out.clear();
        mirv_scene.pack_instances(&strike_params, |air, inst| {
            if air {
                air_out.push(inst);
            } else {
                ground_out.push(inst);
            }
        });
        assert!(
            air_out.iter().any(|inst| inst.kind == BLAST_KIND_NUKE_AIR),
            "at least one full NukeAir shockwave must render under MIRV saturation"
        );
        let pop_instances: Vec<_> = air_out
            .iter()
            .filter(|inst| inst.kind == BLAST_KIND_BUILDING_POP)
            .collect();
        assert!(!pop_instances.is_empty() && pop_instances.len() < 100);
        assert!(pop_instances.iter().all(|inst| inst.seed >= 1.5));
        let death_instances: Vec<_> = air_out
            .iter()
            .filter(|inst| inst.kind == BLAST_KIND_ENTITY_DEATH)
            .collect();
        assert_eq!(death_instances.len(), 15);
        assert!(death_instances.iter().all(|inst| inst.seed >= 1.5));
    }

    #[test]
    fn register_dying_ships_defers_wave_pop_until_shockwave_arrival() {
        let mut scene = BlastScene::new();
        let t0 = Instant::now();
        scene.spawn_nuke_detonation(
            50,
            50,
            12,
            30,
            1,
            200,
            0.40,
            t0,
            false,
            (0.0, 0.0, 2.0),
            (800.0, 600.0),
            1.0,
        );
        scene.push_pending_nuked_fleet(42);
        let fleet = FleetSnapshot {
            id: 42,
            owner_id: 2,
            unit_type: UnitType::Warship,
            troops: 0.0,
            current_tile: 50 * 200 + 62, // right at inner_radius = 12
            path: std::sync::Arc::new(Vec::new()),
            path_cursor: 0,
            movement_progress: 0.0,
            eta_seconds: None,
            retreating: false,
            max_health: 1000.0,
            warship: None,
            captured_trade_return: false,
        };
        scene.register_dying_ships(&[fleet], &[], 200);
        assert!(!scene.has_pending_nuked_fleets());

        // Right after detonation, distant ship is still in PreWave (tremor before shockwave).
        let pre: Vec<_> = scene.dying_ships_for_render(t0).collect();
        assert_eq!(pre.len(), 1);
        assert!(matches!(pre[0].phase, DyingBuildingPhase::PreWave(_)));

        // Once the shockwave hits (~400ms), ship enters Collapsing and emits BuildingPop + splash.
        let hit_time = t0 + Duration::from_millis(450);
        scene.advance_dying_ships(hit_time);
        assert!(
            scene
                .air_blasts
                .iter()
                .any(|b| b.kind == BlastKind::BuildingPop && b.tile_idx == 50 * 200 + 62)
        );
        let collapsing: Vec<_> = scene.dying_ships_for_render(hit_time).collect();
        assert_eq!(collapsing.len(), 1);
        assert!(matches!(
            collapsing[0].phase,
            DyingBuildingPhase::Collapsing(_)
        ));

        // After collapse duration elapses, ship is swap-removed in O(1).
        scene.advance_dying_ships(hit_time + Duration::from_secs_f32(SHIP_COLLAPSE_SECS + 0.05));
        assert!(scene.dying_ships_for_render(hit_time).next().is_none());
        assert!(scene.dying_ships.is_empty());
    }
}
