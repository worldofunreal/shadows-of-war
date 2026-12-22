//! Particle layers over the nuclear blasts (docs/nuke-vfx.md, docs/sam-vfx.md). Same engine as
//! the attack and defense effects: absolute-clock analytic particles in a ring pool per
//! quality, each one a `BlastInstanceGpu` whose motion and look come from its age in the shader.
//! It holds the detonation (fireball and mushroom) and the SAM launch, flight and intercept.

use super::{BlastInstanceGpu, BlastPackParams, Instant, NukeBomb, SAM_AIRBURST_MIN_SCREEN_PX};
use crate::ui::settings::GraphicsQuality;
use sow_render::{
    BLAST_KIND_ATTACK_EMBER, BLAST_KIND_ATTACK_FLAME, BLAST_KIND_ATTACK_SMOKE,
    BLAST_KIND_CITY_CHUNK, BLAST_KIND_CITY_DUST, BLAST_KIND_CITY_RUIN, BLAST_KIND_NUKE_ASH,
    BLAST_KIND_NUKE_CAP, BLAST_KIND_NUKE_COLLAR, BLAST_KIND_NUKE_COLUMN, BLAST_KIND_NUKE_DEBRIS,
    BLAST_KIND_NUKE_DUST, BLAST_KIND_NUKE_FIREBALL, BLAST_KIND_NUKE_HEAT, BLAST_KIND_SAM_BACKBLAST,
    BLAST_KIND_SAM_DEBRIS, BLAST_KIND_SAM_FIREBALL, BLAST_KIND_SAM_NOZZLE, BLAST_KIND_SAM_SMOKE,
    BLAST_KIND_SAM_SPARK, BLAST_KIND_SAM_VAPOR,
};
use std::collections::VecDeque;

/// Own pool for the detonation layers (docs/nuke-vfx.md § Motor).
const NUKE_POOL: [usize; 3] = [96, 220, 400];
/// Under reduced motion the cap stands still and fades out in this long.
const STILL_CAP_SECS: f32 = 1.5;

/// Mushroom of a bomb, in inner radii: final cap height above the epicentre, ring radius, and
/// when the cap forms. MIRV warheads have none of their own.
fn mushroom(bomb: NukeBomb) -> Option<(f32, f32, f32)> {
    match bomb {
        NukeBomb::Atom => Some((3.0, 0.45, 0.35)),
        NukeBomb::Hydrogen => Some((3.4, 0.55, 0.45)),
        NukeBomb::MirvWarhead => None,
    }
}

/// Cap height `t` s after the detonation, in inner radii: it climbs fast and settles. Same
/// curve as `nuke_cap_height` in blast.wgsl.
fn cap_height(height: f32, t: f32) -> f32 {
    height * (0.25 + 0.75 * (1.0 - (-t).exp()))
}

/// Top of the cap `t` s after the detonation, in inner radii above the epicentre.
pub(super) fn cap_top(bomb: NukeBomb, t: f32) -> Option<f32> {
    mushroom(bomb).map(|(height, ring, _)| cap_height(height, t) + ring * 1.3)
}

/// Ground layers: heat light and the dust skirt the wave raises. Dust is born where the wave
/// front is at its delay, so its `delay` comes from `nuke_wave_time`, not from the layer.
/// `speed` in tiles/s.
fn ground_layers(bomb: NukeBomb) -> [Layer; 2] {
    let (heat, dust) = match bomb {
        NukeBomb::Hydrogen => (([1, 1, 1], [0.9, 1.1]), ([14, 26, 44], [0.8, 1.6])),
        NukeBomb::Atom => (([1, 1, 1], [0.6, 0.8]), ([10, 18, 32], [0.6, 1.2])),
        NukeBomb::MirvWarhead => (([0, 0, 0], [0.6, 0.8]), ([4, 8, 12], [0.6, 1.2])),
    };
    [
        Layer {
            kind: BLAST_KIND_NUKE_HEAT,
            count: heat.0,
            delay: [0.0, 0.0],
            life: heat.1,
            speed: [0.0, 0.0],
        },
        Layer {
            kind: BLAST_KIND_NUKE_DUST,
            count: dust.0,
            delay: [0.0, 0.0],
            life: dust.1,
            speed: [0.4, 0.8],
        },
    ]
}

/// Ash falling from the cap (all over the outer radius for Hydrogen) and the Hydrogen's
/// condensation collar around the column. MIRV warheads get neither of their own.
fn sky_layers(bomb: NukeBomb) -> [Layer; 2] {
    let none = [0, 0, 0];
    let (ash, ash_delay, ash_life) = match bomb {
        NukeBomb::Hydrogen => ([6, 18, 32], [1.0, 2.5], [1.6, 1.8]),
        NukeBomb::Atom => ([0, 8, 16], [0.8, 1.6], [1.2, 1.4]),
        NukeBomb::MirvWarhead => (none, [0.8, 1.6], [1.2, 1.4]),
    };
    [
        Layer {
            kind: BLAST_KIND_NUKE_ASH,
            count: ash,
            delay: ash_delay,
            life: ash_life,
            speed: [0.0, 0.0],
        },
        Layer {
            kind: BLAST_KIND_NUKE_COLLAR,
            count: if bomb == NukeBomb::Hydrogen {
                [0, 6, 10]
            } else {
                none
            },
            delay: [COLLAR_BORN, 0.0],
            life: [1.0, 0.8],
            speed: [1.0, 0.0],
        },
    ]
}

/// When the Hydrogen's collar forms. Same as `nuke_offset` in blast.wgsl.
const COLLAR_BORN: f32 = 0.9;

/// The Hydrogen's second camera kick, when its wave reaches the outer radius.
const RUMBLE: ([f32; 2], f32) = ([1.2, 2.4], 0.3);

/// Glowing debris thrown out of the crater, in tiles/s.
fn debris_layer(bomb: NukeBomb) -> Layer {
    let (count, delay, life, speed) = match bomb {
        NukeBomb::Hydrogen => ([10, 20, 36], [0.03, 0.17], [0.5, 1.1], [5.0, 8.0]),
        NukeBomb::Atom => ([8, 16, 28], [0.03, 0.12], [0.4, 0.9], [3.0, 6.0]),
        NukeBomb::MirvWarhead => ([3, 6, 10], [0.03, 0.12], [0.4, 0.9], [3.0, 6.0]),
    };
    Layer {
        kind: BLAST_KIND_NUKE_DEBRIS,
        count,
        delay,
        life,
        speed,
    }
}

/// Fireball, column and cap of a detonation. `speed` is in tiles/s for the fireball (divided by
/// the inner radius at spawn) and a moving flag (1) for the column and cap.
fn nuke_layers(bomb: NukeBomb) -> [Layer; 3] {
    let none = [0, 0, 0];
    let has_mushroom = bomb != NukeBomb::MirvWarhead;
    let (fire, column, cap) = match bomb {
        NukeBomb::Hydrogen => (
            ([8, 16, 28], [0.02, 0.28], [0.8, 1.4], [1.5, 1.3]),
            ([8, 14, 22], [0.3, 0.9], [2.4, 1.8]),
            ([10, 18, 30], [3.0, 2.0]),
        ),
        _ => (
            (
                if has_mushroom {
                    [6, 12, 20]
                } else {
                    [3, 6, 10]
                },
                [0.02, 0.18],
                [0.5, 1.1],
                [1.2, 1.0],
            ),
            ([6, 10, 16], [0.25, 0.65], [1.6, 1.6]),
            ([8, 14, 22], [2.2, 1.4]),
        ),
    };
    let cap_born = self::mushroom(bomb).map_or(0.0, |(_, _, born)| born);
    [
        Layer {
            kind: BLAST_KIND_NUKE_FIREBALL,
            count: fire.0,
            delay: fire.1,
            life: fire.2,
            speed: fire.3,
        },
        Layer {
            kind: BLAST_KIND_NUKE_COLUMN,
            count: if has_mushroom { column.0 } else { none },
            delay: column.1,
            life: column.2,
            speed: [1.0, 0.0],
        },
        Layer {
            kind: BLAST_KIND_NUKE_CAP,
            count: if has_mushroom { cap.0 } else { none },
            delay: [cap_born, 0.0],
            life: cap.1,
            speed: [1.0, 0.0],
        },
    ]
}

/// Own pool for intercept particles, so a rain of intercepts never eats a nuke that landed.
const SAM_POOL: [usize; 3] = [48, 120, 220];
/// MIRV salvos: past this many intercepts inside `SALVO_WINDOW`, smoke and debris are shared.
const SALVO_SHARE: usize = 6;
const SALVO_WINDOW: f32 = 0.5;
/// Launch effects around a battery: radius in tiles and on-screen floor.
const LAUNCH_RADIUS: f32 = 2.0;
const LAUNCH_MIN_PX: f32 = 16.0;
/// Flashes of one battery's salvo follow each other by this much.
const SALVO_STAGGER: f32 = 0.07;
const BACKBLAST: [usize; 3] = [3, 6, 10];
const LAUNCH_SPARKS: [usize; 3] = [2, 5, 8];
/// Sparks a flying interceptor sheds per second, and the cap per frame across all of them.
const EXHAUST_RATE: [f32; 3] = [0.0, 20.0, 40.0];
const EXHAUST_FRAME_CAP: [usize; 3] = [4, 6, 8];

/// Intercept sparks and the Hydrogen vapor ring, on top of `layers`. MIRV warheads get neither.
fn finale(bomb: NukeBomb) -> [Layer; 2] {
    let none = [0, 0, 0];
    [
        Layer {
            kind: BLAST_KIND_SAM_SPARK,
            count: if bomb == NukeBomb::MirvWarhead {
                none
            } else {
                [4, 10, 18]
            },
            delay: [0.0, 0.05],
            life: [0.15, 0.35],
            speed: [0.3, 0.35],
        },
        Layer {
            kind: BLAST_KIND_SAM_VAPOR,
            count: if bomb == NukeBomb::Hydrogen {
                [1, 1, 1]
            } else {
                none
            },
            delay: [0.05, 0.0],
            life: [0.5, 0.4],
            speed: [0.0, 0.0],
        },
    ]
}

/// Camera kick of a caught bomb: amplitude in screen px (far, near) and length.
fn kick(bomb: NukeBomb) -> Option<([f32; 2], f32)> {
    match bomb {
        NukeBomb::Atom => Some(([1.2, 2.4], 0.2)),
        NukeBomb::Hydrogen => Some(([1.8, 3.2], 0.28)),
        NukeBomb::MirvWarhead => None,
    }
}

fn secs(now: Instant, then: Instant) -> f32 {
    now.saturating_duration_since(then).as_secs_f32()
}

fn hash(mut h: u32) -> f32 {
    h = h.wrapping_mul(0x9E37_79B9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    (h & 0x00FF_FFFF) as f32 * (1.0 / 16_777_215.0)
}

/// One layer of a burst: how many by quality, when it starts and how long it lives
/// (`min + range·b²`, short lives with a wide spread), and its outward speed in R/s.
#[derive(Clone, Copy)]
struct Layer {
    kind: f32,
    count: [usize; 3],
    delay: [f32; 2],
    life: [f32; 2],
    speed: [f32; 2],
}

/// docs/sam-vfx.md § Estallido: fireball, smoke and warhead debris for each bomb.
fn layers(bomb: NukeBomb) -> [Layer; 3] {
    match bomb {
        NukeBomb::Atom => [
            Layer {
                kind: BLAST_KIND_SAM_SMOKE,
                count: [3, 6, 10],
                delay: [0.15, 0.25],
                life: [1.2, 1.4],
                speed: [0.25, 0.2],
            },
            Layer {
                kind: BLAST_KIND_SAM_FIREBALL,
                count: [4, 8, 12],
                delay: [0.0, 0.06],
                life: [0.35, 0.65],
                speed: [0.2, 0.2],
            },
            Layer {
                kind: BLAST_KIND_SAM_DEBRIS,
                count: [3, 6, 10],
                delay: [0.02, 0.08],
                life: [0.8, 1.0],
                speed: [0.25, 0.5],
            },
        ],
        NukeBomb::Hydrogen => [
            Layer {
                kind: BLAST_KIND_SAM_SMOKE,
                count: [4, 8, 12],
                delay: [0.2, 0.3],
                life: [1.6, 1.6],
                speed: [0.2, 0.2],
            },
            Layer {
                kind: BLAST_KIND_SAM_FIREBALL,
                count: [6, 12, 18],
                delay: [0.0, 0.12],
                life: [0.5, 0.9],
                speed: [0.15, 0.2],
            },
            Layer {
                kind: BLAST_KIND_SAM_DEBRIS,
                count: [5, 9, 14],
                delay: [0.02, 0.13],
                life: [1.0, 1.4],
                speed: [0.3, 0.55],
            },
        ],
        NukeBomb::MirvWarhead => [
            Layer {
                kind: BLAST_KIND_SAM_SMOKE,
                count: [1, 2, 3],
                delay: [0.12, 0.2],
                life: [0.9, 1.0],
                speed: [0.25, 0.2],
            },
            Layer {
                kind: BLAST_KIND_SAM_FIREBALL,
                count: [2, 3, 5],
                delay: [0.0, 0.05],
                life: [0.3, 0.45],
                speed: [0.2, 0.2],
            },
            Layer {
                kind: BLAST_KIND_SAM_DEBRIS,
                count: [1, 2, 3],
                delay: [0.02, 0.06],
                life: [0.6, 0.8],
                speed: [0.25, 0.45],
            },
        ],
    }
}

#[derive(Clone, Copy)]
struct Particle {
    kind: f32,
    world: [f32; 2],
    /// Board height of the intercept (tabletop only), so the burst stays in the air.
    height: Option<f32>,
    /// Burst radius in world tiles (the core's radius for this bomb, or the launch radius).
    radius: f32,
    /// The radius never draws smaller than this many screen pixels.
    min_px: f32,
    /// Fog: a launch shows only where its battery is visible. Intercepts use owner 0 (always),
    /// like the core burst.
    owner: u16,
    tile: u32,
    born: Instant,
    delay: f32,
    life: f32,
    angle: f32,
    speed: f32,
    code: f32,
    seed: f32,
}

/// Own pool for falling buildings, so a big city never takes the mushroom (docs/city-wipe-vfx.md).
const RUIN_POOL: [usize; 3] = [64, 160, 320];
/// Material chunks and collapse dust of a City (tier 2), by quality.
const CHUNKS: [usize; 3] = [6, 12, 20];
const COLLAPSE_DUST: [usize; 3] = [3, 6, 10];
/// Fire foci on the ruin of a City, the flames each one emits over `FOCUS_BURN_SECS` (fewer
/// as it dies down) and the thin smoke columns over them. Attack kinds 18, 19 and 20.
const FOCI: [usize; 3] = [1, 2, 4];
const FOCUS_FLAMES: [usize; 3] = [2, 3, 4];
const FOCUS_BURN_SECS: f32 = 2.5;
const RUIN_SMOKE: [usize; 3] = [0, 4, 7];
/// Only the first buildings the wave reaches inside `FIRE_WINDOW_SECS` burn (by quality); the
/// rest fall with chunks and dust alone, so a Hydrogen over a whole region stays readable.
const FIRE_BUILDINGS: [usize; 3] = [4, 8, 12];
const FIRE_WINDOW_SECS: f32 = 1.5;
/// Fire and smoke draw at this share of the building's radius: foci, not a blaze.
const FIRE_SCALE: f32 = 0.6;
const SMOKE_SCALE: f32 = 0.45;
/// Heat that turns the attack ember (19) into a cold cyan spark: Future ruins don't burn.
const COLD_SPARK_HEAT: f32 = 9.0;
/// The rubble patch left on the ground (kind 44), in its own small pool so the long-lived
/// ruins never evict the falling particles. It lands as the dust settles, lasts `RUIN_LIFE`
/// and spills a little past the footprint.
const RUBBLE_POOL: [usize; 3] = [16, 32, 64];
const RUIN_DELAY: f32 = 0.4;
const RUIN_LIFE: [f32; 2] = [6.0, 2.0];
const RUIN_SPILL: f32 = 1.35;

/// A building the wave (or a demolition) just brought down.
pub(in crate::render::world) struct Collapse {
    pub world: [f32; 2],
    /// Demolition radius in tiles (`building_demolition_tier_and_radius`).
    pub radius: f32,
    /// Half the drawn footprint in tiles: where fire foci sit and how big the ruin is.
    pub footprint: f32,
    /// 0 Ancient … 7 Future, from the building's level.
    pub era: u8,
    /// 0 small, 1 mid, 2 City or Silo.
    pub tier: f32,
    /// Outward from the epicentre; `None` for a demolition without a nuke.
    pub blast_dir: Option<[f32; 2]>,
    pub owner: u16,
    pub tile: u32,
}

/// The shared cloud's radius: a warhead's (12) for one, a Hydrogen's (30) for eight or more.
fn salvo_inner(count: u32) -> f32 {
    let size = (count.saturating_sub(1) as f32 / 7.0).min(1.0);
    12.0 + (30.0 - 12.0) * size
}

/// A MIRV warhead salvo gathering for its shared cloud.
#[derive(Clone, Copy)]
struct Salvo {
    first: Instant,
    origin: [f32; 2],
    sum: [f32; 2],
    count: u32,
    min: [f32; 2],
    max: [f32; 2],
    owner: u16,
    tile: u32,
    spawned: bool,
}

/// Warheads landing this long after a salvo's first one still count for its centroid.
const SALVO_GATHER_SECS: f32 = 0.5;
/// Warheads this long after the first one join the salvo without a cloud of their own.
const SALVO_JOIN_SECS: f32 = 1.5;

/// Where and how big one detonation's layers are.
struct Burst {
    /// Bomb index for the shader's look (0 Atom, 1 Hydrogen, 2 MIRV).
    base: f32,
    world: [f32; 2],
    inner: f32,
    outer: f32,
    expand_dur: f32,
    owner: u16,
    tile: u32,
    /// Ash spread around the centre, in inner radii.
    spread: f32,
}

#[derive(Default)]
pub(super) struct NukeFx {
    salvos: Vec<Salvo>,
    ruin: VecDeque<Particle>,
    /// When each recent building caught fire (`FIRE_BUILDINGS`).
    fires: VecDeque<Instant>,
    rubble: VecDeque<Particle>,
    blast: VecDeque<Particle>,
    sam: VecDeque<Particle>,
    recent_mirv: VecDeque<Instant>,
    exhaust_at: Option<Instant>,
    /// A kick waiting for the next pack to measure how close it is to the screen centre.
    /// Kicks waiting for their time and for a pack to measure how close they are to the
    /// screen centre: world, amplitude (far, near) in px, length, start.
    kicks: Vec<([f32; 2], [f32; 2], f32, Instant)>,
    /// Running kick: start, amplitude in px, length.
    shake: Option<(Instant, f32, f32)>,
    exhaust_debt: f32,
    rng: u32,
    quality: Option<GraphicsQuality>,
}

impl NukeFx {
    fn rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_add(1);
        hash(self.rng ^ 0x5A3B_0C1D)
    }

    fn tier(&self) -> usize {
        match self.quality {
            Some(GraphicsQuality::Low) => 0,
            Some(GraphicsQuality::High) => 2,
            _ => 1,
        }
    }

    pub(super) fn active(&self) -> bool {
        !self.sam.is_empty()
            || !self.blast.is_empty()
            || !self.ruin.is_empty()
            || !self.rubble.is_empty()
            || !self.kicks.is_empty()
            || !self.salvos.is_empty()
    }

    /// Fireball, mushroom column and cap over a detonation (docs/nuke-vfx.md § Capas). Particles
    /// carry the bomb in `code` (0 Atom, 1 Hydrogen, 2 MIRV, plus 0.99·intensity), and in
    /// `angle` the fireball's direction, the column puff's birth time or the cap puff's place on
    /// the ring.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn detonate(
        &mut self,
        bomb: NukeBomb,
        world: [f32; 2],
        [inner, outer]: [f32; 2],
        expand_dur: f32,
        owner: u16,
        tile: u32,
        now: Instant,
    ) {
        let base = f32::from(bomb.index());
        let inner = inner.max(1.0);
        let outer = outer.max(inner);
        if bomb == NukeBomb::Hydrogen && expand_dur > 0.0 {
            let wave_end = super::nuke_wave_time(1.0, expand_dur);
            self.kicks.push((
                world,
                RUMBLE.0,
                RUMBLE.1,
                now + std::time::Duration::from_secs_f32(wave_end),
            ));
        }
        let spread = if bomb == NukeBomb::Hydrogen {
            0.85 * outer / inner
        } else {
            0.75
        };
        if bomb == NukeBomb::MirvWarhead {
            self.join_salvo(world, owner, tile, now);
        }
        let layers: Vec<Layer> = ground_layers(bomb)
            .into_iter()
            .chain(nuke_layers(bomb))
            .chain(sky_layers(bomb))
            .chain([debris_layer(bomb)])
            .collect();
        let burst = Burst {
            base,
            world,
            inner,
            outer,
            expand_dur,
            owner,
            tile,
            spread,
        };
        self.emit(&layers, &burst, now);
    }

    /// Material chunks thrown in a ±50° cone along the wave and a low dust cloud from the base
    /// (docs/city-wipe-vfx.md § Capas). Tier 1 gets ×0.6 and tier 0 ×0.35 of a City; a
    /// demolition without a nuke half, all around. Particles carry `era + 0.99·tier/2`.
    pub(in crate::render::world) fn collapse(&mut self, fall: Collapse, now: Instant) {
        let q = self.tier();
        let scale = match fall.tier {
            t if t >= 1.5 => 1.0,
            t if t >= 0.5 => 0.6,
            _ => 0.35,
        } * if fall.blast_dir.is_some() { 1.0 } else { 0.5 };
        let count = |base: usize| ((base as f32 * scale).round() as usize).max(1);
        let radius = fall.radius.max(1.0);
        let code = f32::from(fall.era.min(7)) + 0.99 * (fall.tier / 2.0).clamp(0.0, 1.0);
        let (dir, cone) = match fall.blast_dir {
            Some([x, y]) if x.hypot(y) > 0.01 => (y.atan2(x), 50f32.to_radians()),
            _ => (self.rand() * std::f32::consts::TAU, std::f32::consts::PI),
        };
        let layers = [
            (
                BLAST_KIND_CITY_CHUNK,
                count(CHUNKS[q]),
                [0.0, 0.08],
                [0.5, 0.9],
                [2.0, 5.0],
                cone,
            ),
            (
                BLAST_KIND_CITY_DUST,
                count(COLLAPSE_DUST[q]),
                [0.1, 0.3],
                [0.8, 1.4],
                [0.6, 0.0],
                0.4,
            ),
        ];
        for (kind, n, delay, life, speed, spread) in layers {
            for _ in 0..n {
                let (a, b, c, d) = (self.rand(), self.rand(), self.rand(), self.rand());
                let particle = Particle {
                    kind,
                    world: fall.world,
                    height: None,
                    radius,
                    min_px: 0.0,
                    owner: fall.owner,
                    tile: fall.tile,
                    born: now,
                    delay: delay[0] + delay[1] * a,
                    life: life[0] + life[1] * b * b,
                    angle: dir + (c * 2.0 - 1.0) * spread,
                    speed: (speed[0] + speed[1] * d) / radius,
                    code,
                    seed: self.rand(),
                };
                self.push_ruin(particle, q);
            }
        }
        // The ruin, fire foci and smoke: nuke falls only (a demolished building still stands).
        if fall.blast_dir.is_none() {
            return;
        }
        let footprint = fall.footprint.max(0.5);
        let rubble = Particle {
            kind: BLAST_KIND_CITY_RUIN,
            world: fall.world,
            height: None,
            radius: footprint * RUIN_SPILL,
            min_px: 0.0,
            owner: fall.owner,
            tile: fall.tile,
            born: now,
            delay: RUIN_DELAY,
            life: RUIN_LIFE[0] + RUIN_LIFE[1] * self.rand(),
            angle: dir,
            speed: 0.0,
            code,
            seed: self.rand(),
        };
        if self.rubble.len() >= RUBBLE_POOL[q] {
            self.rubble.pop_front();
        }
        self.rubble.push_back(rubble);
        // Only the first buildings of a wave burn.
        self.fires.retain(|&t| secs(now, t) < FIRE_WINDOW_SECS);
        if self.fires.len() >= FIRE_BUILDINGS[q] {
            return;
        }
        self.fires.push_back(now);
        let future = fall.era >= 7;
        // Smoke leans downwind: the attack smoke drifts against its angle.
        let upwind = dir + std::f32::consts::PI;
        let mut spots = Vec::with_capacity(FOCI[2]);
        for _ in 0..count(FOCI[q]) {
            let (a, b) = (
                self.rand() * std::f32::consts::TAU,
                self.rand().sqrt() * 0.8 * footprint,
            );
            let spot = [fall.world[0] + a.cos() * b, fall.world[1] + a.sin() * b];
            spots.push(spot);
            let start = 0.3 + 0.3 * self.rand();
            for _ in 0..FOCUS_FLAMES[q] {
                let (c, d, e) = (self.rand(), self.rand(), self.rand());
                // Most flames early, a few late: the focus dies down.
                let burn = FOCUS_BURN_SECS * c * c;
                let cool = burn / FOCUS_BURN_SECS;
                let (kind, angle, speed, heat) = if future {
                    (
                        BLAST_KIND_ATTACK_EMBER,
                        e * std::f32::consts::TAU,
                        1.0 + 2.0 * e,
                        COLD_SPARK_HEAT,
                    )
                } else {
                    (BLAST_KIND_ATTACK_FLAME, upwind, 0.15, 1.25 - 0.6 * cool)
                };
                let particle = Particle {
                    kind,
                    world: spot,
                    height: None,
                    radius: radius * FIRE_SCALE,
                    min_px: 0.0,
                    owner: fall.owner,
                    tile: fall.tile,
                    born: now,
                    delay: start + burn,
                    life: 0.6 + 1.2 * d * d,
                    angle,
                    speed,
                    code: heat,
                    seed: self.rand(),
                };
                self.push_ruin(particle, q);
            }
        }
        if future {
            return;
        }
        let smoke = if RUIN_SMOKE[q] == 0 {
            0
        } else {
            count(RUIN_SMOKE[q])
        };
        for i in 0..smoke {
            let (c, d) = (self.rand(), self.rand());
            let particle = Particle {
                kind: BLAST_KIND_ATTACK_SMOKE,
                world: spots[i % spots.len()],
                height: None,
                radius: radius * SMOKE_SCALE,
                min_px: 0.0,
                owner: fall.owner,
                tile: fall.tile,
                born: now,
                delay: 0.5 + 2.5 * c,
                life: 1.0 + 1.8 * d * d,
                angle: upwind,
                speed: 0.0,
                code: 1.0,
                seed: self.rand(),
            };
            self.push_ruin(particle, q);
        }
    }

    /// Rubble patches on the ground, after the craters so they lie on the scorch. Shown with
    /// reduced motion too: they don't move.
    pub(super) fn pack_ruins(
        &mut self,
        params: &BlastPackParams<'_>,
        push: &mut impl FnMut(bool, BlastInstanceGpu),
    ) {
        let now = params.now;
        self.rubble.retain(|p| secs(now, p.born) < p.delay + p.life);
        for p in &self.rubble {
            let age = secs(now, p.born) - p.delay;
            if age < 0.0
                || (params.fog_of_war
                    && p.owner != 0
                    && p.owner != params.my_player_id
                    && !params.fog_visible.contains(p.tile))
            {
                continue;
            }
            let [sx, sy] = params.world_to_screen(p.world);
            let reach = p.radius * params.camera_zoom.max(0.01);
            if sx + reach < 0.0
                || sx - reach > params.screen_w
                || sy + reach < 0.0
                || sy - reach > params.screen_h
            {
                continue;
            }
            push(
                false,
                BlastInstanceGpu {
                    world_pos: p.world,
                    bound_radius: p.radius,
                    inner_radius: p.angle,
                    outer_radius: p.code,
                    age_secs: age,
                    expand_dur: p.life,
                    lifetime_secs: 0.0,
                    kind: BLAST_KIND_CITY_RUIN,
                    seed: p.seed,
                    lift: 0.0,
                },
            );
        }
    }

    fn push_ruin(&mut self, particle: Particle, q: usize) {
        if self.ruin.len() >= RUIN_POOL[q] {
            self.ruin.pop_front();
        }
        self.ruin.push_back(particle);
    }

    /// A MIRV warhead joins the open salvo of its owner (inside `SALVO_JOIN_SECS` of its first
    /// warhead and within twice `MIRV_SPREAD_RADIUS`), or opens one.
    fn join_salvo(&mut self, world: [f32; 2], owner: u16, tile: u32, now: Instant) {
        let reach = 2.0 * sow_core::game::MIRV_SPREAD_RADIUS as f32;
        if let Some(salvo) = self.salvos.iter_mut().find(|salvo| {
            salvo.owner == owner
                && secs(now, salvo.first) < SALVO_JOIN_SECS
                && (salvo.origin[0] - world[0]).hypot(salvo.origin[1] - world[1]) <= reach
        }) {
            if !salvo.spawned {
                salvo.sum = [salvo.sum[0] + world[0], salvo.sum[1] + world[1]];
                salvo.count += 1;
                salvo.min = [salvo.min[0].min(world[0]), salvo.min[1].min(world[1])];
                salvo.max = [salvo.max[0].max(world[0]), salvo.max[1].max(world[1])];
            }
            return;
        }
        self.salvos.push(Salvo {
            first: now,
            origin: world,
            sum: world,
            count: 1,
            min: world,
            max: world,
            owner,
            tile,
            spawned: false,
        });
    }

    /// Where and in how many seconds the ovation of `owner`'s MIRV salvo nearest `world`
    /// shows: above its shared cap once that has climbed as long as an Atom's
    /// (docs/nuke-vfx.md § Texto). `None` without an open salvo.
    pub(super) fn salvo_callout(
        &self,
        owner: u16,
        world: [f32; 2],
        settle: f32,
        now: Instant,
    ) -> Option<([f32; 2], f32)> {
        let reach = 2.0 * sow_core::game::MIRV_SPREAD_RADIUS as f32;
        let salvo = self
            .salvos
            .iter()
            .filter(|salvo| salvo.owner == owner && secs(now, salvo.first) < SALVO_JOIN_SECS)
            .map(|salvo| {
                let d = (salvo.origin[0] - world[0]).hypot(salvo.origin[1] - world[1]);
                (salvo, d)
            })
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))?
            .0;
        let n = salvo.count as f32;
        let top = cap_top(NukeBomb::Atom, settle)?;
        let centre = [
            salvo.sum[0] / n,
            salvo.sum[1] / n - salvo_inner(salvo.count) * top,
        ];
        Some((
            centre,
            (SALVO_GATHER_SECS + settle - secs(now, salvo.first)).max(0.0),
        ))
    }

    /// One mushroom and one ash fall for a whole MIRV salvo, over its centroid, once its first
    /// warheads are in (docs/nuke-vfx.md § Ojiva MIRV). It grows from a warhead's size to a
    /// Hydrogen's with the number of warheads, and wears the Atom's look.
    fn spawn_salvo_clouds(&mut self, now: Instant) {
        let mut due = Vec::new();
        for salvo in &mut self.salvos {
            if !salvo.spawned && secs(now, salvo.first) >= SALVO_GATHER_SECS {
                salvo.spawned = true;
                due.push(*salvo);
            }
        }
        self.salvos
            .retain(|salvo| !salvo.spawned || secs(now, salvo.first) < SALVO_JOIN_SECS);
        let [column, cap] = {
            let [_, column, cap] = nuke_layers(NukeBomb::Hydrogen);
            [column, cap]
        };
        let atom_cap_born = mushroom(NukeBomb::Atom).map_or(0.35, |(_, _, born)| born);
        let cap = Layer {
            delay: [atom_cap_born, 0.0],
            ..cap
        };
        let [ash, _] = sky_layers(NukeBomb::Hydrogen);
        for salvo in due {
            let n = salvo.count as f32;
            let inner = salvo_inner(salvo.count);
            let extent = (salvo.max[0] - salvo.min[0]).hypot(salvo.max[1] - salvo.min[1]) * 0.5;
            let burst = Burst {
                base: f32::from(NukeBomb::Atom.index()),
                world: [salvo.sum[0] / n, salvo.sum[1] / n],
                inner,
                outer: inner,
                expand_dur: 0.0,
                owner: salvo.owner,
                tile: salvo.tile,
                spread: (extent / inner).clamp(0.75, 4.0),
            };
            self.emit(&[column, cap, ash], &burst, now);
        }
    }

    fn emit(&mut self, layers: &[Layer], burst: &Burst, now: Instant) {
        let q = self.tier();
        let &Burst {
            base,
            world,
            inner,
            outer,
            expand_dur,
            owner,
            tile,
            spread,
        } = burst;
        // One wind per burst for its ash, in R/s (never exactly 0: 0 means "standing").
        let wind = (self.rand() - 0.5) * 0.3 + 0.001;
        for layer in layers {
            let count = layer.count[q];
            for i in 0..count {
                let (a, b, c, d, e) = (
                    self.rand(),
                    self.rand(),
                    self.rand(),
                    self.rand(),
                    self.rand(),
                );
                let mut delay = layer.delay[0] + layer.delay[1] * a;
                let mut at = world;
                if layer.kind == BLAST_KIND_NUKE_DUST {
                    // On the wave front, between the crater's rim and 95 % of the outer radius.
                    let frac = inner / outer + (0.95 - inner / outer).max(0.0) * a.sqrt();
                    delay = super::nuke_wave_time(frac, expand_dur);
                    let theta = c * std::f32::consts::TAU;
                    at = [
                        world[0] + theta.cos() * frac * outer,
                        world[1] + theta.sin() * frac * outer,
                    ];
                }
                if layer.kind == BLAST_KIND_NUKE_ASH {
                    // Over the cap (Atom) or the whole outer radius (Hydrogen), seen from above.
                    let x = (c * 2.0 - 1.0) * spread * inner;
                    let y = (d * 2.0 - 1.0) * spread * inner * 0.38;
                    at = [world[0] + x, world[1] + y];
                }
                let angle = if layer.kind == BLAST_KIND_NUKE_COLUMN
                    || layer.kind == BLAST_KIND_NUKE_ASH
                {
                    delay
                } else if layer.kind == BLAST_KIND_NUKE_CAP || layer.kind == BLAST_KIND_NUKE_COLLAR
                {
                    (i as f32 + 0.6 * c) / count as f32 * std::f32::consts::TAU
                } else {
                    c * std::f32::consts::TAU
                };
                let speed = layer.speed[0] + layer.speed[1] * d;
                let particle = Particle {
                    kind: layer.kind,
                    world: at,
                    height: None,
                    radius: inner,
                    min_px: 0.0,
                    owner,
                    tile,
                    born: now,
                    delay,
                    life: layer.life[0] + layer.life[1] * b * b,
                    angle,
                    // Fireball, dust and debris speeds are in tiles/s; the shader works in R.
                    speed: if layer.kind == BLAST_KIND_NUKE_ASH {
                        wind
                    } else if layer.kind == BLAST_KIND_NUKE_COLUMN
                        || layer.kind == BLAST_KIND_NUKE_CAP
                        || layer.kind == BLAST_KIND_NUKE_COLLAR
                    {
                        speed
                    } else {
                        speed / inner
                    },
                    code: base + 0.99 * e,
                    seed: self.rand(),
                };
                if self.blast.len() >= NUKE_POOL[q] {
                    self.blast.pop_front();
                }
                self.blast.push_back(particle);
            }
        }
    }

    /// The burst around a caught bomb. `tier` is the battery's SAM tier (1–3).
    pub(super) fn intercept(
        &mut self,
        world: [f32; 2],
        height: Option<f32>,
        bomb: NukeBomb,
        tier: u8,
        now: Instant,
    ) {
        let q = self.tier();
        let shared = bomb == NukeBomb::MirvWarhead && {
            self.recent_mirv.retain(|&t| secs(now, t) < SALVO_WINDOW);
            self.recent_mirv.push_back(now);
            self.recent_mirv.len() > SALVO_SHARE
        };
        let radius = bomb.radius();
        // Particles carry `bomb·4 + tier − 1`, plus a per-particle intensity in the fraction.
        let base_code = bomb.code(tier) - 1.0;
        if let Some((amp, dur)) = kick(bomb) {
            self.kicks.push((world, amp, dur, now));
        }
        for layer in layers(bomb).into_iter().chain(finale(bomb)) {
            if shared && layer.kind != BLAST_KIND_SAM_FIREBALL {
                continue;
            }
            for _ in 0..layer.count[q] {
                let (a, b, c, d, e) = (
                    self.rand(),
                    self.rand(),
                    self.rand(),
                    self.rand(),
                    self.rand(),
                );
                let particle = Particle {
                    kind: layer.kind,
                    world,
                    height,
                    radius,
                    min_px: SAM_AIRBURST_MIN_SCREEN_PX,
                    owner: 0,
                    tile: 0,
                    born: now,
                    delay: layer.delay[0] + layer.delay[1] * a,
                    life: layer.life[0] + layer.life[1] * b * b,
                    angle: c * std::f32::consts::TAU,
                    speed: layer.speed[0] + layer.speed[1] * d,
                    code: base_code + 0.99 * e,
                    seed: self.rand(),
                };
                self.push(particle, q);
            }
        }
    }

    pub(super) fn shake(&self, now: Instant) -> [f32; 2] {
        let Some((at, amp, dur)) = self.shake else {
            return [0.0; 2];
        };
        let t = secs(now, at);
        if t >= dur {
            return [0.0; 2];
        }
        let amp = amp * (1.0 - t / dur).powi(2);
        [amp * (t * 71.0).sin(), amp * 0.8 * (t * 59.0).cos()]
    }

    fn push(&mut self, particle: Particle, q: usize) {
        if self.sam.len() >= SAM_POOL[q] {
            self.sam.pop_front();
        }
        self.sam.push_back(particle);
    }

    /// Nozzle flash toward the flight, backblast smoke out the back and to the sides along the
    /// ground (none for Future interceptors) and launch sparks (docs/sam-vfx.md § Tobera).
    pub(super) fn launch(&mut self, launch: super::super::movers::SamLaunch, now: Instant) {
        let q = self.tier();
        let tier = launch.tier.clamp(1, 3);
        let base = SALVO_STAGGER * f32::from(launch.salvo_index.min(8));
        let dir = (launch.to[1] - launch.from[1]).atan2(launch.to[0] - launch.from[0]);
        let back = dir + std::f32::consts::PI;
        let code = f32::from(tier - 1);
        let smoke = if tier == 3 { 0 } else { BACKBLAST[q] };
        let layers = [
            (
                BLAST_KIND_SAM_NOZZLE,
                1,
                0.0,
                [0.12, 0.08],
                [0.0, 0.0],
                dir,
                0.0,
            ),
            (
                BLAST_KIND_SAM_BACKBLAST,
                smoke,
                0.1,
                [0.6, 1.0],
                [0.4, 0.6],
                back,
                2.4,
            ),
            (
                BLAST_KIND_SAM_SPARK,
                LAUNCH_SPARKS[q],
                0.08,
                [0.15, 0.3],
                [1.0, 1.5],
                back,
                1.2,
            ),
        ];
        for (kind, count, delay, life, speed, angle, spread) in layers {
            for _ in 0..count {
                let (a, b, c, d, e) = (
                    self.rand(),
                    self.rand(),
                    self.rand(),
                    self.rand(),
                    self.rand(),
                );
                let particle = Particle {
                    kind,
                    world: launch.from,
                    height: None,
                    radius: LAUNCH_RADIUS,
                    min_px: LAUNCH_MIN_PX,
                    owner: launch.owner_id,
                    tile: launch.battery,
                    born: now,
                    delay: base + delay * a,
                    life: life[0] + life[1] * b * b,
                    angle: angle + (c - 0.5) * spread,
                    speed: speed[0] + speed[1] * d,
                    code: code + 0.99 * e,
                    seed: self.rand(),
                };
                self.push(particle, q);
            }
        }
    }

    /// Sparks shed at the nozzles of the interceptors in flight, at `EXHAUST_RATE` each, never
    /// more than `EXHAUST_FRAME_CAP` per frame between all of them.
    pub(super) fn exhaust(&mut self, nozzles: &[super::super::movers::SamExhaust], now: Instant) {
        let q = self.tier();
        if nozzles.is_empty() || EXHAUST_RATE[q] <= 0.0 {
            self.exhaust_at = None;
            self.exhaust_debt = 0.0;
            return;
        }
        let dt = self.exhaust_at.map_or(0.0, |t| secs(now, t).min(0.1));
        self.exhaust_at = Some(now);
        let cap = EXHAUST_FRAME_CAP[q];
        self.exhaust_debt =
            (self.exhaust_debt + EXHAUST_RATE[q] * dt * nozzles.len() as f32).min(cap as f32 * 2.0);
        let count = (self.exhaust_debt as usize).min(cap);
        self.exhaust_debt -= count as f32;
        for _ in 0..count {
            let pick = ((self.rand() * nozzles.len() as f32) as usize).min(nozzles.len() - 1);
            let nozzle = nozzles[pick];
            let (b, c, d, e) = (self.rand(), self.rand(), self.rand(), self.rand());
            let particle = Particle {
                kind: BLAST_KIND_SAM_SPARK,
                world: nozzle.world,
                height: nozzle.height,
                radius: LAUNCH_RADIUS,
                min_px: LAUNCH_MIN_PX,
                owner: 0,
                tile: 0,
                born: now,
                delay: 0.0,
                life: 0.12 + 0.23 * b * b,
                angle: nozzle.angle + std::f32::consts::PI + (c - 0.5) * 1.0,
                speed: 0.8 + 0.8 * d,
                code: f32::from(nozzle.tier.clamp(1, 3) - 1) + 0.99 * e,
                seed: self.rand(),
            };
            self.push(particle, q);
        }
    }

    /// Backblast on the ground; in the air plumes first, then fire, debris, flash and sparks on
    /// top. Reduced motion keeps only the smoke, standing still (its drift speed goes to 0), and
    /// the nozzle flash.
    pub(super) fn pack(
        &mut self,
        params: &BlastPackParams<'_>,
        push: &mut impl FnMut(bool, BlastInstanceGpu),
    ) {
        let now = params.now;
        self.quality = Some(params.graphics_quality);
        self.sam.retain(|p| secs(now, p.born) < p.delay + p.life);
        self.spawn_salvo_clouds(now);
        self.blast.retain(|p| secs(now, p.born) < p.delay + p.life);
        self.ruin.retain(|p| secs(now, p.born) < p.delay + p.life);
        // Falling buildings: dust, then the ruin's smoke and fire, chunks and sparks on top.
        // Reduced motion: none of them.
        if !params.reduced_motion {
            for kind in [
                BLAST_KIND_CITY_DUST,
                BLAST_KIND_ATTACK_SMOKE,
                BLAST_KIND_ATTACK_FLAME,
                BLAST_KIND_CITY_CHUNK,
                BLAST_KIND_ATTACK_EMBER,
            ] {
                for p in self.ruin.iter().filter(|p| p.kind == kind) {
                    let age = secs(now, p.born) - p.delay;
                    if age < 0.0
                        || (params.fog_of_war
                            && p.owner != 0
                            && p.owner != params.my_player_id
                            && !params.fog_visible.contains(p.tile))
                    {
                        continue;
                    }
                    let [sx, sy] = params.world_to_screen(p.world);
                    let reach = p.radius * 3.0 * params.camera_zoom.max(0.01);
                    if sx + reach < 0.0
                        || sx - reach > params.screen_w
                        || sy + reach < 0.0
                        || sy - reach > params.screen_h
                    {
                        continue;
                    }
                    push(
                        true,
                        BlastInstanceGpu {
                            world_pos: p.world,
                            bound_radius: p.radius,
                            inner_radius: p.angle,
                            outer_radius: p.code,
                            age_secs: age,
                            expand_dur: p.life,
                            lifetime_secs: p.speed,
                            kind,
                            seed: p.seed,
                            lift: 0.0,
                        },
                    );
                }
            }
        }
        self.recent_mirv.retain(|&t| secs(now, t) < SALVO_WINDOW);
        // Same proximity falloff as the nuke's own shake: nothing past 85 % of the diagonal.
        if params.reduced_motion {
            self.kicks.clear();
        }
        let due = self.kicks.iter().position(|kick| kick.3 <= now);
        if let Some((world, [far, near], dur, at)) = due.map(|i| self.kicks.swap_remove(i))
            && params.screen_w > 1.0
            && params.screen_h > 1.0
        {
            let [sx, sy] = params.world_to_screen(world);
            let dist = (sx - params.screen_w * 0.5).hypot(sy - params.screen_h * 0.5);
            let near_frac = 1.0 - dist / (params.screen_w.hypot(params.screen_h) * 0.85);
            let running = self.shake.map_or(0.0, |(start, amp, len)| {
                let t = secs(now, start);
                if t < len { amp * (1.0 - t / len) } else { 0.0 }
            });
            let amp = far + (near - far) * near_frac.clamp(0.0, 1.0);
            if near_frac > 0.02 && amp >= running {
                self.shake = Some((at, amp, dur));
            }
        }
        let zoom = params.camera_zoom.max(0.01);
        // On the ground the heat light under the dust; in the air the column under the cap,
        // the rising fireball over both and debris on top. Reduced motion: only the cap,
        // standing at its height, fading out in `STILL_CAP_SECS`.
        for kind in [
            BLAST_KIND_NUKE_HEAT,
            BLAST_KIND_NUKE_DUST,
            BLAST_KIND_NUKE_COLUMN,
            BLAST_KIND_NUKE_COLLAR,
            BLAST_KIND_NUKE_CAP,
            BLAST_KIND_NUKE_FIREBALL,
            BLAST_KIND_NUKE_DEBRIS,
            BLAST_KIND_NUKE_ASH,
        ] {
            if params.reduced_motion && kind != BLAST_KIND_NUKE_CAP {
                continue;
            }
            let air = kind != BLAST_KIND_NUKE_HEAT && kind != BLAST_KIND_NUKE_DUST;
            for p in self.blast.iter().filter(|p| p.kind == kind) {
                let age = secs(now, p.born) - p.delay;
                if age < 0.0 || (params.reduced_motion && age >= STILL_CAP_SECS) {
                    continue;
                }
                if params.fog_of_war
                    && p.owner != 0
                    && p.owner != params.my_player_id
                    && !params.fog_visible.contains(p.tile)
                {
                    continue;
                }
                // The cap rises up to ~4 inner radii above the epicentre.
                let [sx, sy] = params.world_to_screen(p.world);
                let reach = p.radius * 5.0 * zoom;
                if sx + reach < 0.0
                    || sx - reach > params.screen_w
                    || sy + reach < 0.0
                    || sy - reach > params.screen_h
                {
                    continue;
                }
                let (life, speed) = if params.reduced_motion {
                    (STILL_CAP_SECS, 0.0)
                } else {
                    (p.life, p.speed)
                };
                push(
                    air,
                    BlastInstanceGpu {
                        world_pos: p.world,
                        bound_radius: p.radius,
                        inner_radius: p.angle,
                        outer_radius: p.code,
                        age_secs: age,
                        expand_dur: life,
                        lifetime_secs: speed,
                        kind,
                        seed: p.seed,
                        lift: 0.0,
                    },
                );
            }
        }
        if self.sam.is_empty() {
            return;
        }
        for kind in [
            BLAST_KIND_SAM_BACKBLAST,
            BLAST_KIND_SAM_SMOKE,
            BLAST_KIND_SAM_FIREBALL,
            BLAST_KIND_SAM_VAPOR,
            BLAST_KIND_SAM_DEBRIS,
            BLAST_KIND_SAM_NOZZLE,
            BLAST_KIND_SAM_SPARK,
        ] {
            if params.reduced_motion
                && kind != BLAST_KIND_SAM_SMOKE
                && kind != BLAST_KIND_SAM_NOZZLE
            {
                continue;
            }
            let air = kind != BLAST_KIND_SAM_BACKBLAST;
            for p in self.sam.iter().filter(|p| p.kind == kind) {
                if params.fog_of_war
                    && p.owner != 0
                    && p.owner != params.my_player_id
                    && !params.fog_visible.contains(p.tile)
                {
                    continue;
                }
                let age = secs(now, p.born) - p.delay;
                if age < 0.0 {
                    continue;
                }
                // Same on-screen floor as the core burst, so particles stay with it zoomed out.
                let bound = p.radius * (p.min_px / zoom / p.radius.max(0.01)).max(1.0);
                let [sx, sy] = params.world_to_screen(p.world);
                let reach = bound * 3.0 * zoom;
                if sx + reach < 0.0
                    || sx - reach > params.screen_w
                    || sy + reach < 0.0
                    || sy - reach > params.screen_h
                {
                    continue;
                }
                let lift = params
                    .tabletop
                    .zip(p.height)
                    .map_or(0.0, |(table, h)| h - table.ground_height(p.world));
                let speed = if params.reduced_motion { 0.0 } else { p.speed };
                push(
                    air,
                    BlastInstanceGpu {
                        world_pos: p.world,
                        bound_radius: bound,
                        inner_radius: p.angle,
                        outer_radius: p.code,
                        age_secs: age,
                        expand_dur: p.life,
                        lifetime_secs: speed,
                        kind,
                        seed: p.seed,
                        lift,
                    },
                );
            }
        }
    }
}
