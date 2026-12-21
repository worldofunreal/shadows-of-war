//! Particle layers over the nuclear blasts (docs/nuke-vfx.md, docs/sam-vfx.md). Same engine as
//! the attack and defense effects: absolute-clock analytic particles in a ring pool per
//! quality, each one a `BlastInstanceGpu` whose motion and look come from its age in the shader.
//! It holds the detonation (fireball and mushroom) and the SAM launch, flight and intercept.

use super::{BlastInstanceGpu, BlastPackParams, Instant, NukeBomb, SAM_AIRBURST_MIN_SCREEN_PX};
use crate::ui::settings::GraphicsQuality;
use sow_render::{
    BLAST_KIND_NUKE_CAP, BLAST_KIND_NUKE_COLUMN, BLAST_KIND_NUKE_FIREBALL,
    BLAST_KIND_SAM_BACKBLAST, BLAST_KIND_SAM_DEBRIS, BLAST_KIND_SAM_FIREBALL,
    BLAST_KIND_SAM_NOZZLE, BLAST_KIND_SAM_SMOKE, BLAST_KIND_SAM_SPARK, BLAST_KIND_SAM_VAPOR,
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

#[derive(Default)]
pub(super) struct NukeFx {
    blast: VecDeque<Particle>,
    sam: VecDeque<Particle>,
    recent_mirv: VecDeque<Instant>,
    exhaust_at: Option<Instant>,
    /// A kick waiting for the next pack to measure how close it is to the screen centre.
    kick_at: Option<([f32; 2], [f32; 2], f32, Instant)>,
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
        !self.sam.is_empty() || !self.blast.is_empty()
    }

    /// Fireball, mushroom column and cap over a detonation (docs/nuke-vfx.md § Capas). Particles
    /// carry the bomb in `code` (0 Atom, 1 Hydrogen, 2 MIRV, plus 0.99·intensity), and in
    /// `angle` the fireball's direction, the column puff's birth time or the cap puff's place on
    /// the ring.
    pub(super) fn detonate(
        &mut self,
        bomb: NukeBomb,
        world: [f32; 2],
        inner: f32,
        owner: u16,
        tile: u32,
        now: Instant,
    ) {
        let q = self.tier();
        let base = f32::from(bomb.index());
        let inner = inner.max(1.0);
        for layer in nuke_layers(bomb) {
            let count = layer.count[q];
            for i in 0..count {
                let (a, b, c, d, e) = (
                    self.rand(),
                    self.rand(),
                    self.rand(),
                    self.rand(),
                    self.rand(),
                );
                let delay = layer.delay[0] + layer.delay[1] * a;
                let angle = if layer.kind == BLAST_KIND_NUKE_COLUMN {
                    delay
                } else if layer.kind == BLAST_KIND_NUKE_CAP {
                    (i as f32 + 0.6 * c) / count as f32 * std::f32::consts::TAU
                } else {
                    c * std::f32::consts::TAU
                };
                let speed = layer.speed[0] + layer.speed[1] * d;
                let particle = Particle {
                    kind: layer.kind,
                    world,
                    height: None,
                    radius: inner,
                    min_px: 0.0,
                    owner,
                    tile,
                    born: now,
                    delay,
                    life: layer.life[0] + layer.life[1] * b * b,
                    angle,
                    speed: if layer.kind == BLAST_KIND_NUKE_FIREBALL {
                        speed / inner
                    } else {
                        speed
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
            self.kick_at = Some((world, amp, dur, now));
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
        self.blast.retain(|p| secs(now, p.born) < p.delay + p.life);
        self.recent_mirv.retain(|&t| secs(now, t) < SALVO_WINDOW);
        // Same proximity falloff as the nuke's own shake: nothing past 85 % of the diagonal.
        if let Some((world, [far, near], dur, at)) = self.kick_at.take()
            && !params.reduced_motion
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
        // Column under the cap, the rising fireball over both. Reduced motion: only the cap,
        // standing at its height, fading out in `STILL_CAP_SECS`.
        for kind in [
            BLAST_KIND_NUKE_COLUMN,
            BLAST_KIND_NUKE_CAP,
            BLAST_KIND_NUKE_FIREBALL,
        ] {
            if params.reduced_motion && kind != BLAST_KIND_NUKE_CAP {
                continue;
            }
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
                    true,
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
