//! Attack tap fire that follows the conquered front. See docs/attack-vfx.md.
use super::{BlastInstanceGpu, BlastPackParams, BlastScene, Instant};
use crate::ui::settings::GraphicsQuality;
use sow_core::protocol::DirtyTile;
use sow_render::{
    BLAST_KIND_ATTACK_EMBER, BLAST_KIND_ATTACK_FIRE, BLAST_KIND_ATTACK_FLAME,
    BLAST_KIND_ATTACK_GLOW, BLAST_KIND_ATTACK_SMOKE, BLAST_KIND_ATTACK_STRIKE,
};
use std::collections::VecDeque;

const STRIKE_LIFE: f32 = 0.62;
const REDUCED_STRIKE_LIFE: f32 = 0.42;
const RESOLVE_WAIT: f32 = 0.9;
const SPREAD_TAIL: f32 = 1.4;
/// Mirrors the `attack_burn` decay in map.wgsl.
const BURN_SECS: f32 = 3.0;
/// The head glides between ticks instead of snapping to each new tip.
const HEAD_EASE: f32 = 0.3;
const RETIRE_FADE: f32 = 0.25;
const RESTRIKE_GAP: f32 = 0.07;
const MAX_FIRES: usize = 3;
const MAX_STRIKES: usize = 4;
const LEAD: usize = 6;
const SAMPLE: usize = 12;
const FRONT: usize = 12;
/// Stream emission per second for one fire, by quality tier, before heat.
const STREAM_RATE: [f32; 3] = [45.0, 90.0, 160.0];
const POOL: [usize; 3] = [140, 280, 480];

/// Seconds until `tick * 4` catches the full angular penalty of `directional_bias`.
fn directional_secs(tick_secs: f32) -> f32 {
    (2 * sow_core::execution::DIRECTIONAL_ATTACK_WEIGHT / 4) as f32 * tick_secs
}

fn secs(now: Instant, then: Instant) -> f32 {
    now.saturating_duration_since(then).as_secs_f32()
}

fn unit(v: [f32; 2]) -> Option<[f32; 2]> {
    let len = v[0].hypot(v[1]);
    (len > 1e-3).then(|| [v[0] / len, v[1] / len])
}

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn smooth01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(mut h: u32) -> f32 {
    h = h.wrapping_mul(0x9E37_79B9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    (h & 0x00FF_FFFF) as f32 * (1.0 / 16_777_215.0)
}

#[derive(Clone, Copy)]
struct Strike {
    world: [f32; 2],
    angle: f32,
    start: Instant,
    seed: f32,
}

#[derive(Clone, Copy)]
struct Fire {
    target: u16,
    tap: [f32; 2],
    /// Latest tap: the core restarts its directional wave on each one.
    start: Instant,
    seed: f32,
    dir: [f32; 2],
    origin: Option<[f32; 2]>,
    /// First resolution, the burn window's start.
    ignited: Option<Instant>,
    /// A tap waiting for its turn to resolve.
    pending: Option<Instant>,
    head_from: [f32; 2],
    head_to: [f32; 2],
    head_at: Instant,
    /// The most recently taken tiles: the stream is born along all of them.
    front: [[f32; 2]; FRONT],
    front_len: usize,
    /// Stream emission already paid up to here.
    emitted: Instant,
    last_gain: Instant,
    extra_heat: f32,
    heat_at: Instant,
    dir_secs: f32,
    retired: Option<Instant>,
}

impl Fire {
    fn heat(&self, now: Instant) -> f32 {
        1.0 + self.extra_heat * (-secs(now, self.heat_at) / 1.4).exp()
    }

    fn head(&self, now: Instant) -> [f32; 2] {
        lerp2(
            self.head_from,
            self.head_to,
            smooth01(secs(now, self.head_at) / HEAD_EASE),
        )
    }

    fn angle(&self) -> f32 {
        self.dir[1].atan2(self.dir[0])
    }

    fn window_end(&self) -> Instant {
        self.retired.unwrap_or_else(|| {
            self.start + web_time::Duration::from_secs_f32(self.dir_secs + SPREAD_TAIL)
        })
    }

    fn feeding(&self, now: Instant) -> bool {
        self.retired.is_none() && self.origin.is_some() && now < self.window_end()
    }

    fn alive(&self, now: Instant) -> bool {
        if self.ignited.is_none() {
            return self.pending.is_some_and(|at| secs(now, at) < RESOLVE_WAIT);
        }
        secs(now, self.window_end()) < BURN_SECS
    }

    /// Strength of the burning front: 0 once gains stop, the push widens or the fire retires.
    fn intensity(&self, now: Instant) -> f32 {
        let Some(ignited) = self.ignited else {
            return 0.0;
        };
        let retire = self
            .retired
            .map_or(1.0, |at| 1.0 - secs(now, at) / RETIRE_FADE);
        retire.max(0.0)
            * smooth01(secs(now, ignited) / 0.12)
            * (1.0 - smooth01((secs(now, self.last_gain) - 0.45) / 0.25))
            * (1.0 - 0.55 * smooth01((secs(now, self.start) - self.dir_secs) / 0.9))
    }
}

#[derive(Clone, Copy)]
struct Particle {
    kind: f32,
    world: [f32; 2],
    born: Instant,
    delay: f32,
    life: f32,
    seed: f32,
    angle: f32,
    speed: f32,
    heat: f32,
}

#[derive(Default)]
pub(super) struct AttackFx {
    fires: Vec<Fire>,
    strikes: VecDeque<Strike>,
    particles: VecDeque<Particle>,
    rng: u32,
    quality: Option<GraphicsQuality>,
    last_jet: Option<Instant>,
    shake: Option<(Instant, f32)>,
}

impl AttackFx {
    fn rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_add(1);
        hash(self.rng ^ 0xA77A_C4E5)
    }

    fn tier(&self) -> usize {
        match self.quality {
            Some(GraphicsQuality::Low) => 0,
            Some(GraphicsQuality::High) => 2,
            _ => 1,
        }
    }

    /// `speed` is in composition radii per second; `spread` widens the angle in radians.
    #[allow(clippy::too_many_arguments)]
    fn emit(
        &mut self,
        kind: f32,
        world: [f32; 2],
        now: Instant,
        angle: f32,
        spread: f32,
        speed: f32,
        heat: f32,
    ) {
        let (a, b) = (self.rand(), self.rand());
        let (delay, life) = if kind == BLAST_KIND_ATTACK_SMOKE {
            (0.15 + 0.3 * a, 2.2 + 1.4 * b)
        } else if kind == BLAST_KIND_ATTACK_EMBER {
            (0.1 * a, 0.45 + 0.45 * b)
        } else if kind == BLAST_KIND_ATTACK_FIRE {
            (0.0, 0.4 + 0.35 * b)
        } else {
            (0.1 * a, 0.5 + 0.4 * b)
        };
        let angle = angle + (self.rand() - 0.5) * spread;
        let seed = self.rand();
        let cap = POOL[self.tier()];
        while self.particles.len() >= cap {
            self.particles.pop_front();
        }
        self.particles.push_back(Particle {
            kind,
            world,
            born: now,
            delay,
            life,
            seed,
            angle,
            speed,
            heat,
        });
    }

    /// Continuous flamethrower stream from the burning front, paid from an absolute clock.
    fn emit_streams(&mut self, now: Instant) {
        let rate = STREAM_RATE[self.tier()];
        for i in 0..self.fires.len() {
            let fire = self.fires[i];
            let strength = fire.intensity(now);
            let owed = secs(now, fire.emitted);
            let per_sec = rate * strength * (0.7 + 0.5 * (fire.heat(now) - 1.0));
            // An idle fire or a suspended tab never pays a backlog.
            if owed > 0.25 || per_sec <= 0.0 {
                self.fires[i].emitted = now;
                continue;
            }
            let count = (owed * per_sec).floor() as usize;
            if count == 0 {
                continue;
            }
            self.fires[i].emitted =
                fire.emitted + web_time::Duration::from_secs_f32(count as f32 / per_sec);
            let head = fire.head(now);
            let angle = fire.angle();
            let heat = fire.heat(now);
            for _ in 0..count.min(16) {
                let pick = self.rand();
                let at = if fire.front_len > 0 && pick < 0.6 {
                    fire.front[(self.rand() * fire.front_len as f32) as usize % fire.front_len]
                } else {
                    let j = (self.rand() - 0.5) * 1.6;
                    [head[0] - fire.dir[1] * j, head[1] + fire.dir[0] * j]
                };
                let speed = 0.4 + 0.9 * self.rand();
                self.emit(BLAST_KIND_ATTACK_FIRE, at, now, angle, 0.8, speed, heat);
            }
        }
    }

    pub(super) fn active(&self) -> bool {
        !self.fires.is_empty() || !self.strikes.is_empty() || !self.particles.is_empty()
    }

    pub(super) fn shake(&self, now: Instant) -> [f32; 2] {
        let Some((at, amp)) = self.shake else {
            return [0.0; 2];
        };
        let t = secs(now, at);
        if t >= 0.09 {
            return [0.0; 2];
        }
        let amp = amp * (1.0 - t / 0.09).powi(2);
        [amp * 0.6 * (t * 120.0).sin(), amp * (t * 97.0).cos()]
    }
}

impl BlastScene {
    /// `from` is the attacker's centroid: a provisional direction for the match strike.
    pub fn spawn_attack(
        &mut self,
        target: u16,
        tap: [f32; 2],
        from: Option<[f32; 2]>,
        now: Instant,
    ) {
        let seed = self.alloc_seed();
        let fx = &mut self.attack;
        fx.fires.retain(|f| f.alive(now));
        let guess = from.and_then(|f| unit([tap[0] - f[0], tap[1] - f[1]]));
        let restrike;
        let angle;
        if let Some(fire) = fx
            .fires
            .iter_mut()
            .find(|f| f.target == target && f.retired.is_none())
        {
            restrike = secs(now, fire.start) >= RESTRIKE_GAP;
            fire.extra_heat = (fire.heat(now) - 1.0 + 0.3).min(0.6);
            fire.heat_at = now;
            fire.start = now;
            fire.tap = tap;
            fire.pending = Some(now);
            if fire.origin.is_none()
                && let Some(dir) = guess
            {
                fire.dir = dir;
            }
            angle = fire.angle();
        } else {
            if fx.fires.iter().filter(|f| f.retired.is_none()).count() >= MAX_FIRES
                && let Some(oldest) = fx
                    .fires
                    .iter_mut()
                    .filter(|f| f.retired.is_none())
                    .min_by_key(|f| f.start)
            {
                oldest.retired = Some(now);
            }
            let dir = guess.unwrap_or([1.0, 0.0]);
            fx.fires.push(Fire {
                target,
                tap,
                start: now,
                seed,
                dir,
                origin: None,
                ignited: None,
                pending: Some(now),
                head_from: tap,
                head_to: tap,
                head_at: now,
                front: [[0.0; 2]; FRONT],
                front_len: 0,
                emitted: now,
                last_gain: now,
                extra_heat: 0.0,
                heat_at: now,
                dir_secs: directional_secs(0.1),
                retired: None,
            });
            restrike = true;
            angle = dir[1].atan2(dir[0]);
        }
        if !restrike {
            return;
        }
        if fx.strikes.len() >= MAX_STRIKES {
            fx.strikes.pop_front();
        }
        fx.strikes.push_back(Strike {
            world: tap,
            angle,
            start: now,
            seed,
        });
        for _ in 0..[6, 10, 14][fx.tier()] {
            let speed = 1.2 + 1.2 * fx.rand();
            fx.emit(BLAST_KIND_ATTACK_EMBER, tap, now, angle, 1.8, speed, 0.8);
        }
    }

    /// The turn applied the order: aim the fire from the border tile the core chose.
    pub(crate) fn resolve_attack(
        &mut self,
        target: u16,
        origin: Option<[f32; 2]>,
        tick_secs: f32,
        now: Instant,
    ) {
        let fx = &mut self.attack;
        let Some(fire) = fx
            .fires
            .iter_mut()
            .find(|f| f.target == target && f.retired.is_none() && f.pending.is_some())
        else {
            return;
        };
        fire.pending = None;
        fire.dir_secs = directional_secs(tick_secs);
        let previous = fire.origin;
        let origin = origin.or(previous).unwrap_or(fire.tap);
        if let Some(dir) = unit([fire.tap[0] - origin[0], fire.tap[1] - origin[1]]) {
            fire.dir = dir;
        }
        fire.origin = Some(origin);
        fire.last_gain = now;
        let moved = previous.is_none_or(|p| (p[0] - origin[0]).hypot(p[1] - origin[1]) > 3.0);
        if !moved {
            return;
        }
        fire.head_from = if previous.is_some() {
            fire.head(now)
        } else {
            origin
        };
        fire.head_to = origin;
        fire.head_at = now;
        fire.emitted = now;
        fire.ignited.get_or_insert(now);
        let (seed, angle, heat) = (fire.seed, fire.angle(), fire.heat(now));
        // Flamethrower burst: a fast cone of fireballs out of the border.
        for _ in 0..[10, 18, 28][fx.tier()] {
            let speed = 2.2 + 1.6 * fx.rand();
            fx.emit(BLAST_KIND_ATTACK_FIRE, origin, now, angle, 0.7, speed, heat);
        }
        if fx.last_jet.is_none_or(|at| secs(now, at) >= 0.6) {
            fx.shake = Some((now, 1.3 + 0.6 * seed));
        }
        fx.last_jet = Some(now);
    }

    /// Feed each live fire with the tiles the local player took this tick.
    pub(crate) fn feed_attack_gains(
        &mut self,
        dirty: &[DirtyTile],
        my_id: u16,
        map_w: u32,
        now: Instant,
    ) {
        let fx = &mut self.attack;
        if my_id == 0 || map_w == 0 || !fx.fires.iter().any(|f| f.feeding(now)) {
            return;
        }
        #[derive(Clone, Copy)]
        struct Gains {
            n: usize,
            lead: [(f32, [f32; 2]); LEAD],
            sample: [(f32, [f32; 2]); SAMPLE],
        }
        let mut gains = [Gains {
            n: 0,
            lead: [(f32::NEG_INFINITY, [0.0; 2]); LEAD],
            sample: [(f32::INFINITY, [0.0; 2]); SAMPLE],
        }; MAX_FIRES * 2];
        let heads: Vec<(usize, [f32; 2], [f32; 2], [f32; 2])> = fx
            .fires
            .iter()
            .enumerate()
            .filter(|(_, f)| f.feeding(now))
            .take(gains.len())
            .map(|(i, f)| (i, f.head_to, f.origin.unwrap_or(f.tap), f.dir))
            .collect();
        let mask = sow_core::map::GameMap::PLAYER_ID_MASK;
        let salt = fx.rng.rotate_left(7);
        for tile in dirty {
            if tile.new_owner & mask != my_id {
                continue;
            }
            let p = [
                (tile.index % map_w) as f32 + 0.5,
                (tile.index / map_w) as f32 + 0.5,
            ];
            let Some((slot, &(_, _, origin, dir))) = heads.iter().enumerate().min_by(|a, b| {
                let da = (a.1.1[0] - p[0]).hypot(a.1.1[1] - p[1]);
                let db = (b.1.1[0] - p[0]).hypot(b.1.1[1] - p[1]);
                da.total_cmp(&db)
            }) else {
                return;
            };
            let g = &mut gains[slot];
            g.n += 1;
            let proj = (p[0] - origin[0]) * dir[0] + (p[1] - origin[1]) * dir[1];
            if let Some(i) = g.lead.iter().position(|l| proj > l.0) {
                g.lead.copy_within(i..LEAD - 1, i + 1);
                g.lead[i] = (proj, p);
            }
            let rank = hash(tile.index ^ salt);
            if let Some(i) = g.sample.iter().position(|s| rank < s.0) {
                g.sample.copy_within(i..SAMPLE - 1, i + 1);
                g.sample[i] = (rank, p);
            }
        }
        let tier = fx.tier();
        for (slot, &(index, ..)) in heads.iter().enumerate() {
            let g = gains[slot];
            if g.n == 0 {
                continue;
            }
            let leads: Vec<[f32; 2]> = g
                .lead
                .iter()
                .filter(|l| l.0.is_finite())
                .map(|l| l.1)
                .collect();
            let samples: Vec<[f32; 2]> = g
                .sample
                .iter()
                .filter(|s| s.0.is_finite())
                .map(|s| s.1)
                .collect();
            let fire = &mut fx.fires[index];
            let mean = leads
                .iter()
                .fold([0.0, 0.0], |a, p| [a[0] + p[0], a[1] + p[1]]);
            fire.head_from = fire.head(now);
            fire.head_to = [mean[0] / leads.len() as f32, mean[1] / leads.len() as f32];
            fire.head_at = now;
            fire.last_gain = now;
            fire.front_len = 0;
            for &p in leads.iter().chain(&samples).take(FRONT) {
                fire.front[fire.front_len] = p;
                fire.front_len += 1;
            }
            let heat = fire.heat(now);
            let angle = fire.angle();
            let spread = secs(now, fire.start) > fire.dir_secs;
            let rate = |n: usize| if spread { n.div_ceil(2) } else { n };
            let licks = rate([5, 9, 14][tier] + 2 * usize::from(heat > 1.3));
            for &spot in leads.iter().chain(&samples).take(licks) {
                fx.emit(BLAST_KIND_ATTACK_FLAME, spot, now, angle, 0.0, 0.0, heat);
            }
            for &spot in samples.iter().take(rate([2, 3, 5][tier])) {
                fx.emit(BLAST_KIND_ATTACK_SMOKE, spot, now, angle, 0.0, 0.0, heat);
            }
            if !spread {
                for &spot in leads.iter().cycle().take([3, 5, 8][tier]) {
                    let speed = 1.6 + 1.4 * fx.rand();
                    fx.emit(BLAST_KIND_ATTACK_EMBER, spot, now, angle, 1.8, speed, heat);
                }
            }
        }
    }

    /// `[start_ago, end_ago, seed + 1, heat]` in 64 Hz ticks for map.wgsl's burn.
    pub(crate) fn attack_map(&self, now: Instant) -> [f32; 4] {
        let mut window: Option<(Instant, Instant, f32, f32)> = None;
        for fire in &self.attack.fires {
            let Some(start) = fire.ignited else {
                continue;
            };
            let end = fire.window_end();
            let heat = fire.heat(now);
            window = Some(match window {
                None => (start, end, fire.seed, heat),
                Some((s, e, seed, h)) => (
                    s.min(start),
                    e.max(end),
                    if end > e { fire.seed } else { seed },
                    h.max(heat),
                ),
            });
        }
        let Some((start, end, seed, heat)) = window else {
            return [0.0; 4];
        };
        if secs(now, end) >= BURN_SECS {
            return [0.0; 4];
        }
        let end_ago = secs(now, end) - secs(end, now);
        [
            secs(now, start) * 64.0 + 1.0,
            end_ago * 64.0 - 1.0,
            seed + 1.0,
            heat,
        ]
    }
}

impl AttackFx {
    pub(super) fn pack(
        &mut self,
        p: &BlastPackParams<'_>,
        push: &mut impl FnMut(bool, BlastInstanceGpu),
    ) {
        let now = p.now;
        self.quality = Some(p.graphics_quality);
        self.fires.retain(|f| f.alive(now));
        let strike_life = if p.reduced_motion {
            REDUCED_STRIKE_LIFE
        } else {
            STRIKE_LIFE
        };
        self.strikes.retain(|s| secs(now, s.start) < strike_life);
        if p.reduced_motion {
            self.particles.clear();
        } else {
            self.emit_streams(now);
            self.particles
                .retain(|q| secs(now, q.born) < q.delay + q.life);
        }

        let zoom = p.camera_zoom.max(0.0001);
        // Composition radius R in world units; particles size themselves in R in the shader.
        let r = (4.0 * zoom).clamp(26.0, 64.0) / zoom;
        let visible = |world: [f32; 2], extent: f32| {
            let [x, y] = p.world_to_screen(world);
            let m = extent * zoom;
            x > -m && x < p.screen_w + m && y > -m && y < p.screen_h + m
        };
        let inst = |kind: f32,
                    world: [f32; 2],
                    age: f32,
                    life: f32,
                    fade: f32,
                    angle: f32,
                    heat: f32,
                    seed: f32| {
            BlastInstanceGpu {
                world_pos: world,
                bound_radius: r,
                inner_radius: angle,
                outer_radius: heat,
                age_secs: age,
                expand_dur: life,
                lifetime_secs: fade,
                kind,
                seed,
            }
        };

        if !p.reduced_motion {
            for fire in &self.fires {
                let alpha = fire.intensity(now);
                let head = fire.head(now);
                if alpha > 0.01 && visible(head, r * 1.8) {
                    let age = fire.ignited.map_or(0.0, |at| secs(now, at));
                    let mut glow = inst(
                        BLAST_KIND_ATTACK_GLOW,
                        head,
                        age,
                        0.0,
                        alpha,
                        fire.angle(),
                        fire.heat(now),
                        fire.seed,
                    );
                    glow.bound_radius = r * (1.5 + 0.4 * (fire.heat(now) - 1.0));
                    push(false, glow);
                }
            }
        }
        // Smoke first so the fire stays on top of it in the aerial batch.
        for smoke in [true, false] {
            for q in &self.particles {
                if (q.kind == BLAST_KIND_ATTACK_SMOKE) != smoke {
                    continue;
                }
                let age = secs(now, q.born) - q.delay;
                if age > 0.0 && visible(q.world, r * 4.0) {
                    push(
                        true,
                        inst(
                            q.kind, q.world, age, q.life, q.speed, q.angle, q.heat, q.seed,
                        ),
                    );
                }
            }
        }
        for s in &self.strikes {
            let age = secs(now, s.start);
            if visible(s.world, r) {
                let reduced = if p.reduced_motion { -1.0 } else { 1.0 };
                let mut strike = inst(
                    BLAST_KIND_ATTACK_STRIKE,
                    s.world,
                    age,
                    strike_life,
                    1.0,
                    s.angle,
                    reduced,
                    s.seed,
                );
                strike.bound_radius = r * 0.55;
                push(true, strike);
            }
        }
    }
}
