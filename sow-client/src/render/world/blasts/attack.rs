//! Attack tap VFX that follows the conquered front, in one of several themes.
//! Shared engine: docs/attack-vfx.md. Themes and Era weapons: docs/attack-themes.md.
mod annex;
mod arms;

use super::{BlastInstanceGpu, BlastPackParams, BlastScene, Instant};
use crate::ui::settings::GraphicsQuality;
use sow_core::era::Era;
use sow_core::protocol::DirtyTile;
use sow_render::{
    BLAST_KIND_ARMS_SHOT, BLAST_KIND_ARMS_UNIT, BLAST_KIND_ATTACK_EMBER, BLAST_KIND_ATTACK_FIRE,
    BLAST_KIND_ATTACK_FLAME, BLAST_KIND_ATTACK_GLOW, BLAST_KIND_ATTACK_SMOKE,
    BLAST_KIND_ATTACK_SNUFF, BLAST_KIND_ATTACK_STRIKE, BLAST_KIND_FORAGE_DUST,
    BLAST_KIND_FORAGE_HUSH, BLAST_KIND_FORAGE_LEAF, BLAST_KIND_FORAGE_RUSTLE,
    BLAST_KIND_FORAGE_TWIG,
};
use std::collections::{HashSet, VecDeque};

const STRIKE_LIFE: f32 = 0.62;
const REDUCED_STRIKE_LIFE: f32 = 0.42;
const RESOLVE_WAIT: f32 = 0.9;
const SPREAD_TAIL: f32 = 1.0;
/// Mirrors the `attack_burn` decay in map.wgsl.
const BURN_SECS: f32 = 2.0;
/// The head glides between ticks instead of snapping to each new tip.
const HEAD_EASE: f32 = 0.3;
const RETIRE_FADE: f32 = 0.25;
const RESTRIKE_GAP: f32 = 0.07;
const MAX_FIRES: usize = 3;
const SNUFF_LIFE: f32 = 1.0;
/// Cease fire: the farewell bloom lives this much longer than the push's own particles.
const FAREWELL_LIFE: f32 = 1.4;
const MAX_CEASES: usize = 3;
const MAX_STRIKES: usize = 4;
const LEAD: usize = 6;
const SAMPLE: usize = 12;
const FRONT: usize = 12;
/// Stream emission per second for one push, by quality tier, before heat and the theme's rate.
const STREAM_RATE: [f32; 3] = [30.0, 90.0, 160.0];
/// Live particles by tier. Low also halves the per-frame stream cap and the shader drops
/// noise octaves (`BlastGlobals::detail`).
const POOL: [usize; 3] = [96, 280, 480];
const STREAM_FRAME_CAP: [usize; 3] = [8, 12, 16];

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

/// What an attack looks like. Swap a theme by giving it its own [`Look`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackTheme {
    /// Wilderness: troops search through brush, leaves and dirt tracks.
    Forage,
    /// A rival, in every era: a struck match, then a flamethrower front. The era adds its
    /// weapon on top (`arms.rs`) and never takes a layer away.
    Fire,
}

impl AttackTheme {
    pub fn pick(target_owner: u16) -> Self {
        if target_owner == 0 {
            Self::Forage
        } else {
            Self::Fire
        }
    }

    fn look(self) -> &'static Look {
        match self {
            Self::Forage => &FORAGE,
            Self::Fire => &FIRE,
        }
    }
}

/// The particle kinds a theme casts in each role of the score, and its ground and camera.
struct Look {
    strike: f32,
    /// Cease-fire mark at the head when the player recalls the troops.
    snuff: f32,
    /// Sprayed from the tap with the strike.
    spray: f32,
    /// Continuous stream along the front: kind, rate against [`STREAM_RATE`], speed range.
    stream: f32,
    stream_rate: f32,
    stream_speed: [f32; 2],
    /// Cone out of the border when the order resolves, and its speed range.
    burst: f32,
    burst_speed: [f32; 2],
    /// At each fresh tile, in place.
    lick: f32,
    /// Ballistic flecks off the lead while the push is directional.
    spark: f32,
    /// Slow plume over the fresh ground.
    smoke: Option<f32>,
    /// Light pool under the head.
    glow: bool,
    /// Scorches the fresh ground in map.wgsl.
    burns: bool,
    /// Camera kick on the burst, px.
    shake: f32,
}

const FIRE: Look = Look {
    strike: BLAST_KIND_ATTACK_STRIKE,
    snuff: BLAST_KIND_ATTACK_SNUFF,
    spray: BLAST_KIND_ATTACK_EMBER,
    stream: BLAST_KIND_ATTACK_FIRE,
    stream_rate: 1.0,
    stream_speed: [0.3, 1.2],
    burst: BLAST_KIND_ATTACK_FIRE,
    burst_speed: [1.8, 2.4],
    lick: BLAST_KIND_ATTACK_FLAME,
    spark: BLAST_KIND_ATTACK_EMBER,
    smoke: Some(BLAST_KIND_ATTACK_SMOKE),
    glow: true,
    burns: true,
    shake: 1.3,
};

const FORAGE: Look = Look {
    strike: BLAST_KIND_FORAGE_RUSTLE,
    snuff: BLAST_KIND_FORAGE_HUSH,
    spray: BLAST_KIND_FORAGE_LEAF,
    stream: BLAST_KIND_FORAGE_DUST,
    stream_rate: 0.3,
    stream_speed: [0.15, 0.7],
    burst: BLAST_KIND_FORAGE_LEAF,
    burst_speed: [1.2, 1.6],
    lick: BLAST_KIND_FORAGE_LEAF,
    spark: BLAST_KIND_FORAGE_TWIG,
    smoke: None,
    glow: false,
    burns: false,
    shake: 0.0,
};

/// `(delay, life)` in seconds from two uniforms. Squaring `b` keeps most particles brief and
/// lets a few linger, so the same kind never reads as one beat.
fn timing(kind: f32, a: f32, b: f32) -> (f32, f32) {
    let b2 = b * b;
    if kind == BLAST_KIND_ATTACK_SMOKE {
        (0.08 + 0.3 * a, 0.9 + 2.0 * b2)
    } else if kind == BLAST_KIND_ATTACK_EMBER {
        (0.08 * a, 0.15 + 0.65 * b2)
    } else if kind == BLAST_KIND_ATTACK_FIRE {
        (0.0, 0.16 + 0.5 * b2)
    } else if kind == BLAST_KIND_FORAGE_LEAF {
        (0.1 * a, 0.45 + 1.1 * b2)
    } else if kind == BLAST_KIND_FORAGE_DUST {
        (0.05 * a, 0.35 + 0.9 * b2)
    } else if kind == BLAST_KIND_FORAGE_TWIG {
        (0.06 * a, 0.25 + 0.5 * b2)
    } else {
        (0.08 * a, 0.2 + 0.5 * b2)
    }
}

#[derive(Clone, Copy)]
struct Strike {
    kind: f32,
    /// Seed of the push that struck it.
    from: f32,
    world: [f32; 2],
    angle: f32,
    start: Instant,
    seed: f32,
}

#[derive(Clone, Copy)]
struct Fire {
    target: u16,
    theme: AttackTheme,
    /// Whose weapon rides on the fire; none in the wilderness.
    era: Option<Era>,
    next_volley: Instant,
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
    /// The player recalled the troops: the push stops dead.
    ceased: bool,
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
        if self.ceased {
            return 0.0;
        }
        let retire = self
            .retired
            .map_or(1.0, |at| 1.0 - secs(now, at) / RETIRE_FADE);
        retire.max(0.0)
            * smooth01(secs(now, ignited) / 0.12)
            * (1.0 - smooth01((secs(now, self.last_gain) - 0.3) / 0.2))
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

/// A recalled push's snuff mark at its head.
#[derive(Clone, Copy)]
struct Cease {
    kind: f32,
    world: [f32; 2],
    angle: f32,
    start: Instant,
    seed: f32,
}

fn plume(kind: f32) -> bool {
    kind == BLAST_KIND_ATTACK_SMOKE || kind == BLAST_KIND_FORAGE_DUST
}

#[derive(Default)]
pub(super) struct AttackFx {
    fires: Vec<Fire>,
    strikes: VecDeque<Strike>,
    ceases: VecDeque<Cease>,
    particles: VecDeque<Particle>,
    rng: u32,
    quality: Option<GraphicsQuality>,
    last_jet: Option<Instant>,
    shake: Option<(Instant, f32)>,
    /// Defense walls in the way: particles born near one move at half speed.
    walls: Vec<[f32; 2]>,
    /// Era weapons, apart from the fire so neither evicts the other.
    arms: VecDeque<Particle>,
    annexes: Vec<annex::Annex>,
    /// Particles of the closing rings, scheduled whole when the ring closes.
    ring: VecDeque<Particle>,
    /// Tiles annexed this tick, already burning on their own.
    annexed: HashSet<u32>,
    /// Composition radius in tiles at the last drawn zoom.
    radius: f32,
}

impl AttackFx {
    fn rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_add(1);
        hash(self.rng ^ 0xA77A_C4E5)
    }

    pub(super) fn set_walls(&mut self, walls: Vec<[f32; 2]>) {
        self.walls = walls;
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
        let (delay, life) = timing(kind, a, b);
        let blocked = self
            .walls
            .iter()
            .any(|w| (w[0] - world[0]).powi(2) + (w[1] - world[1]).powi(2) < 2.25);
        let speed = if blocked { speed * 0.5 } else { speed };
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

    /// Cease-fire farewell: every particle kind of the theme blooms once from the front, in all
    /// directions, a little hotter and longer-lived than the push itself.
    fn farewell(&mut self, look: &Look, spots: &[[f32; 2]], now: Instant, angle: f32, heat: f32) {
        let tier = self.tier();
        let mut roles = vec![
            (look.stream, [10, 18, 28][tier], look.stream_speed),
            (look.lick, [8, 12, 18][tier], [0.0, 0.8]),
            (look.spark, [6, 10, 16][tier], [1.0, 2.2]),
        ];
        if let Some(smoke) = look.smoke {
            roles.insert(0, (smoke, [3, 5, 8][tier], [0.0, 0.0]));
        }
        for (kind, count, speed) in roles {
            for i in 0..count {
                let at = spots[i % spots.len()];
                let v = speed[0] + speed[1] * self.rand();
                self.emit(kind, at, now, angle, std::f32::consts::TAU, v, heat);
                if let Some(q) = self.particles.back_mut() {
                    q.life *= FAREWELL_LIFE;
                }
            }
        }
    }

    /// Continuous stream from the live front, paid from an absolute clock.
    fn emit_streams(&mut self, now: Instant) {
        let rate = STREAM_RATE[self.tier()];
        for i in 0..self.fires.len() {
            let fire = self.fires[i];
            let look = fire.theme.look();
            let strength = fire.intensity(now);
            let owed = secs(now, fire.emitted);
            let per_sec = rate * look.stream_rate * strength * (0.7 + 0.5 * (fire.heat(now) - 1.0));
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
            for _ in 0..count.min(STREAM_FRAME_CAP[self.tier()]) {
                let pick = self.rand();
                let at = if fire.front_len > 0 && pick < 0.6 {
                    fire.front[(self.rand() * fire.front_len as f32) as usize % fire.front_len]
                } else {
                    let j = (self.rand() - 0.5) * 1.6;
                    [head[0] - fire.dir[1] * j, head[1] + fire.dir[0] * j]
                };
                let speed = look.stream_speed[0] + look.stream_speed[1] * self.rand();
                self.emit(look.stream, at, now, angle, 0.8, speed, heat);
            }
        }
    }

    pub(super) fn active(&self) -> bool {
        !self.fires.is_empty()
            || !self.strikes.is_empty()
            || !self.particles.is_empty()
            || !self.ceases.is_empty()
            || !self.arms.is_empty()
            || !self.annexes.is_empty()
    }

    pub(super) fn shake(&self, now: Instant) -> [f32; 2] {
        let mut sum = [0.0; 2];
        for annex in &self.annexes {
            let [x, y] = annex.shake(now);
            sum = [sum[0] + x, sum[1] + y];
        }
        if let Some((at, amp)) = self.shake {
            let t = secs(now, at);
            if t < 0.09 {
                let amp = amp * (1.0 - t / 0.09).powi(2);
                sum[0] += amp * 0.6 * (t * 120.0).sin();
                sum[1] += amp * (t * 97.0).cos();
            }
        }
        sum
    }
}

impl BlastScene {
    /// `from` is the attacker's centroid: a provisional direction for the match strike.
    pub fn spawn_attack(
        &mut self,
        target: u16,
        tap: [f32; 2],
        from: Option<[f32; 2]>,
        theme: AttackTheme,
        era: Era,
        now: Instant,
    ) {
        let era = (theme == AttackTheme::Fire).then_some(era);
        let seed = self.alloc_seed();
        let fx = &mut self.attack;
        fx.fires.retain(|f| f.alive(now));
        let guess = from.and_then(|f| unit([tap[0] - f[0], tap[1] - f[1]]));
        let restrike;
        let angle;
        let push_seed;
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
            fire.theme = theme;
            fire.era = era;
            fire.pending = Some(now);
            if fire.origin.is_none()
                && let Some(dir) = guess
            {
                fire.dir = dir;
            }
            angle = fire.angle();
            push_seed = fire.seed;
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
                theme,
                era,
                next_volley: now,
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
                ceased: false,
            });
            push_seed = seed;
            restrike = true;
            angle = dir[1].atan2(dir[0]);
        }
        if !restrike {
            return;
        }
        if fx.strikes.len() >= MAX_STRIKES {
            fx.strikes.pop_front();
        }
        let look = theme.look();
        fx.strikes.push_back(Strike {
            kind: look.strike,
            from: push_seed,
            world: tap,
            angle,
            start: now,
            seed,
        });
        for _ in 0..[6, 10, 14][fx.tier()] {
            let speed = 0.9 + 1.7 * fx.rand();
            fx.emit(look.spray, tap, now, angle, 1.8, speed, 0.8);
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
        fire.next_volley = now;
        let (seed, angle, heat) = (fire.seed, fire.angle(), fire.heat(now));
        let look = fire.theme.look();
        // A fast cone out of the border: the flamethrower's first breath, a spray of leaves.
        for _ in 0..[10, 18, 28][fx.tier()] {
            let speed = look.burst_speed[0] + look.burst_speed[1] * fx.rand();
            fx.emit(look.burst, origin, now, angle, 0.7, speed, heat);
        }
        if look.shake > 0.0 && fx.last_jet.is_none_or(|at| secs(now, at) >= 0.6) {
            fx.shake = Some((now, look.shake + 0.6 * seed));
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
        let annexed = std::mem::take(&mut fx.annexed);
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
            if tile.new_owner & mask != my_id || annexed.contains(&tile.index) {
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
            let look = fire.theme.look();
            let spread = secs(now, fire.start) > fire.dir_secs;
            let rate = |n: usize| if spread { n.div_ceil(2) } else { n };
            let licks = rate([5, 9, 14][tier] + 2 * usize::from(heat > 1.3));
            for &spot in leads.iter().chain(&samples).take(licks) {
                let speed = 0.6 * fx.rand();
                fx.emit(look.lick, spot, now, angle, 2.4, speed, heat);
            }
            if let Some(smoke) = look.smoke {
                for &spot in samples.iter().take(rate([2, 3, 5][tier])) {
                    fx.emit(smoke, spot, now, angle, 0.0, 0.0, heat);
                }
            }
            if !spread {
                for &spot in leads.iter().cycle().take([3, 5, 8][tier]) {
                    let speed = 1.2 + 2.0 * fx.rand();
                    fx.emit(look.spark, spot, now, angle, 1.8, speed, heat);
                }
            }
        }
    }

    /// The player recalled the troops sent at `target`: the push stops feeding at once and
    /// signs off with a farewell bloom of all its particle kinds and a snuff mark at the head.
    pub(crate) fn cease_attack(&mut self, target: u16, now: Instant) {
        let fx = &mut self.attack;
        let Some(fire) = fx
            .fires
            .iter_mut()
            .filter(|f| f.target == target && !f.ceased && f.retired.is_none())
            .max_by_key(|f| f.start)
        else {
            return;
        };
        fire.ceased = true;
        fire.retired = Some(now);
        fire.pending = None;
        let look = fire.theme.look();
        let from = fire.seed;
        let head = if fire.ignited.is_some() {
            fire.head(now)
        } else {
            fire.tap
        };
        let mut spots = vec![head];
        spots.extend_from_slice(&fire.front[..fire.front_len]);
        let (angle, heat) = (fire.angle(), fire.heat(now) + 0.3);
        let shake = look.shake * 0.6;
        let kind = look.snuff;
        fx.strikes.retain(|s| s.from != from);
        if fx.ceases.len() >= MAX_CEASES {
            fx.ceases.pop_front();
        }
        let seed = fx.rand();
        fx.ceases.push_back(Cease {
            kind,
            world: head,
            angle,
            start: now,
            seed,
        });
        fx.farewell(look, &spots, now, angle, heat);
        if shake > 0.0 {
            fx.shake = Some((now, shake));
        }
    }

    /// `[start_ago, end_ago, seed + 1, heat]` in 64 Hz ticks for map.wgsl's burn.
    pub(crate) fn attack_map(&self, now: Instant) -> [f32; 4] {
        let mut window: Option<(Instant, Instant, f32, f32)> = None;
        for fire in self.attack.fires.iter().filter(|f| f.theme.look().burns) {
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
        // Annexed tiles burn by their own mark, so they only need the seed and the heat.
        let ring = self.attack.annexes.iter().rfind(|a| a.alive(now));
        let idle = ring.map_or([0.0; 4], |a| [-1.0, 0.0, a.seed + 1.0, 1.3]);
        let Some((start, end, seed, heat)) = window else {
            return idle;
        };
        if secs(now, end) >= BURN_SECS {
            return idle;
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
        self.ceases.retain(|c| secs(now, c.start) < SNUFF_LIFE);
        self.annexes.retain(|a| a.alive(now));
        let zoom = p.camera_zoom.max(0.0001);
        // Composition radius R in world units; particles size themselves in R in the shader.
        let r = (4.0 * zoom).clamp(26.0, 64.0) / zoom;
        self.radius = r;
        if p.reduced_motion {
            self.particles.clear();
            self.arms.clear();
            self.ring.clear();
        } else {
            self.emit_streams(now);
            self.fire_volleys(now);
            for pool in [&mut self.particles, &mut self.arms, &mut self.ring] {
                pool.retain(|q| secs(now, q.born) < q.delay + q.life);
            }
        }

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
                lift: 0.0,
            }
        };

        if !p.reduced_motion {
            for fire in &self.fires {
                let alpha = fire.intensity(now);
                let head = fire.head(now);
                if fire.theme.look().glow && alpha > 0.01 && visible(head, r * 1.8) {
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
        if !p.reduced_motion {
            for a in &self.annexes {
                let Some((center, alpha, reach)) = a.glow(now) else {
                    continue;
                };
                let radius = r.max(reach * 1.3) * 1.5;
                if visible(center, radius) {
                    let age = secs(now, a.start);
                    let mut glow = inst(
                        BLAST_KIND_ATTACK_GLOW,
                        center,
                        age,
                        0.0,
                        alpha,
                        0.0,
                        1.3,
                        a.seed,
                    );
                    glow.bound_radius = radius;
                    push(false, glow);
                }
            }
        }
        // Plumes first so the bright particles stay on top of them in the aerial batch.
        for smoke in [true, false] {
            for q in self.ring.iter().chain(&self.particles) {
                if plume(q.kind) != smoke {
                    continue;
                }
                let age = secs(now, q.born) - q.delay;
                if age > 0.0 && visible(q.world, r * 4.0) {
                    let mut puff = inst(
                        q.kind, q.world, age, q.life, q.speed, q.angle, q.heat, q.seed,
                    );
                    if q.kind == BLAST_KIND_ATTACK_STRIKE {
                        puff.bound_radius = r * 0.9;
                    }
                    push(true, puff);
                }
            }
        }
        // Weapons over the fire: the unit or muzzle under its shots and impacts.
        for unit in [true, false] {
            for q in &self.arms {
                if (q.kind == BLAST_KIND_ARMS_UNIT) != unit {
                    continue;
                }
                let age = secs(now, q.born) - q.delay;
                let shot = q.kind == BLAST_KIND_ARMS_SHOT;
                let speed = if shot { q.speed / r } else { q.speed };
                if age > 0.0 && visible(q.world, r * (1.5 + if shot { speed } else { 0.0 })) {
                    push(
                        true,
                        inst(q.kind, q.world, age, q.life, speed, q.angle, q.heat, q.seed),
                    );
                }
            }
        }
        for s in &self.strikes {
            let age = secs(now, s.start);
            if visible(s.world, r) {
                let reduced = if p.reduced_motion { -1.0 } else { 1.0 };
                let mut strike = inst(
                    s.kind,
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
        for c in &self.ceases {
            let age = secs(now, c.start);
            let reduced = if p.reduced_motion { -1.0 } else { 1.0 };
            if visible(c.world, r) {
                let mut snuff = inst(
                    c.kind, c.world, age, SNUFF_LIFE, 1.0, c.angle, reduced, c.seed,
                );
                snuff.bound_radius = r * 0.8;
                push(true, snuff);
            }
        }
    }
}
