//! Encirclement: a sealed pocket changes hands at once and the ring closes on it in fire.
//! Score: docs/annex-vfx.md.
use super::{AttackFx, BlastScene, Instant, Particle, lerp2, secs, smooth01, timing};
use sow_core::era::Era;
use sow_core::protocol::DirtyTile;
use sow_render::{
    BLAST_KIND_ANNEX_PILLAR, BLAST_KIND_ATTACK_EMBER, BLAST_KIND_ATTACK_FIRE,
    BLAST_KIND_ATTACK_FLAME, BLAST_KIND_ATTACK_SMOKE, BLAST_KIND_ATTACK_STRIKE,
};
use std::collections::{HashMap, VecDeque};

const MAX_ANNEXES: usize = 3;
/// Particles of a map-sized pocket by quality tier; a two-tile one casts a third.
const COUNT: [f32; 3] = [70.0, 170.0, 270.0];
const POOL: [usize; 3] = [90, 220, 340];
/// The ground keeps burning this long after the pillar (map.wgsl, 128 ticks).
const TAIL: f32 = 2.2;
const PILLAR_LIFE: f32 = 0.95;
/// The final column is off until its art holds up (docs/annex-vfx.md).
const PILLAR: bool = false;

#[derive(Clone, Copy)]
pub(super) struct Annex {
    pub(super) start: Instant,
    /// When the fuse meets itself and when the wave converges, in seconds.
    fuse: f32,
    close: f32,
    /// 0 for a couple of tiles, 1 from about a thousand up.
    size: f32,
    center: [f32; 2],
    /// Mean radius of the pocket in tiles.
    reach: f32,
    pub(super) seed: f32,
}

impl Annex {
    pub(super) fn alive(&self, now: Instant) -> bool {
        secs(now, self.start) < self.close + TAIL
    }

    /// Light under the ring: gathers with the wave, bursts with the pillar, dies with it.
    pub(super) fn glow(&self, now: Instant) -> Option<([f32; 2], f32, f32)> {
        let t = secs(now, self.start);
        let gather = 0.55 * smooth01((t - self.fuse * 0.5) / (self.close - self.fuse * 0.5));
        let burst = 0.9 * (-(t - self.close).max(0.0) * 4.5).exp() * f32::from(t >= self.close);
        let alpha = if t < self.close { gather } else { burst };
        (alpha > 0.01).then_some((self.center, alpha, self.reach))
    }

    /// A tap as the fuse closes, the real kick with the pillar.
    pub(super) fn shake(&self, now: Instant) -> [f32; 2] {
        let t = secs(now, self.start);
        let kick = |at: f32, amp: f32, len: f32| {
            let x = (t - at) / len;
            if (0.0..1.0).contains(&x) {
                amp * (1.0 - x) * (1.0 - x)
            } else {
                0.0
            }
        };
        let amp = kick(self.fuse, 0.7 + 0.6 * self.size, 0.09)
            + kick(self.close, 1.4 + 2.4 * self.size, 0.26);
        [amp * 0.6 * (t * 120.0).sin(), amp * (t * 97.0).cos()]
    }
}

/// Where and when each tile of a pocket catches fire.
struct Plan {
    /// Edge tiles in the order the fuse reaches them, with their time.
    edge: Vec<(u32, f32)>,
    /// Every tile with its time and the edge tile the fire came in from.
    tiles: Vec<(u32, f32, u32)>,
    knot: u32,
    core: u32,
}

/// The pocket's tiles are this tick's gains connected to `last`. The fuse runs along the edge
/// both ways from the tile nearest `from`; the wave then burns inward from wherever it passed.
fn plan(
    dirty: &[DirtyTile],
    captor: u16,
    last: u32,
    map_w: u32,
    from: [f32; 2],
    times: impl Fn(usize) -> (f32, f32),
) -> Option<(Plan, f32, f32)> {
    let mask = sow_core::map::GameMap::PLAYER_ID_MASK;
    /// Not in the pocket yet, then its index in `tiles`.
    const LOOSE: usize = usize::MAX;
    let mut index: HashMap<u32, usize> = dirty
        .iter()
        .filter(|tile| tile.new_owner & mask == captor)
        .map(|tile| (tile.index, LOOSE))
        .collect();
    let beside = |tile: u32, dx: i64, dy: i64| -> Option<u32> {
        let x = i64::from(tile % map_w) + dx;
        let y = i64::from(tile / map_w) + dy;
        (x >= 0 && x < i64::from(map_w) && y >= 0).then(|| (y * i64::from(map_w) + x) as u32)
    };
    const SIDES: [(i64, i64); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    *index.get_mut(&last)? = 0;
    let mut tiles = vec![last];
    let mut cursor = 0;
    while cursor < tiles.len() {
        let tile = tiles[cursor];
        cursor += 1;
        for (dx, dy) in SIDES {
            if let Some(next) = beside(tile, dx, dy)
                && let Some(slot) = index.get_mut(&next)
                && *slot == LOOSE
            {
                *slot = tiles.len();
                tiles.push(next);
            }
        }
    }
    let slot = |tile: Option<u32>| -> Option<usize> {
        tile.and_then(|t| index.get(&t))
            .copied()
            .filter(|&i| i != LOOSE)
    };
    let (fuse, close) = times(tiles.len());
    let is_edge: Vec<bool> = tiles
        .iter()
        .map(|&t| {
            SIDES
                .iter()
                .any(|&(dx, dy)| slot(beside(t, dx, dy)).is_none())
        })
        .collect();
    let away = |tile: u32| {
        ((tile % map_w) as f32 + 0.5 - from[0]).hypot((tile / map_w) as f32 + 0.5 - from[1])
    };

    // Fuse: steps along the edge. A hole's rim is not joined to the outer one and lights last.
    let first = (0..tiles.len())
        .filter(|&i| is_edge[i])
        .min_by(|&a, &b| away(tiles[a]).total_cmp(&away(tiles[b])))?;
    let mut steps = vec![u32::MAX; tiles.len()];
    let mut order = VecDeque::from([first]);
    steps[first] = 0;
    let mut edge = Vec::new();
    while let Some(i) = order.pop_front() {
        edge.push(i);
        for dy in -1..=1 {
            for dx in -1..=1 {
                if let Some(n) = slot(beside(tiles[i], dx, dy))
                    && is_edge[n]
                    && steps[n] == u32::MAX
                {
                    steps[n] = steps[i] + 1;
                    order.push_back(n);
                }
            }
        }
    }
    let knot = *edge.last()?;
    let far = steps[knot].max(1) as f32;
    for i in 0..tiles.len() {
        if is_edge[i] && steps[i] == u32::MAX {
            steps[i] = steps[knot];
            edge.push(i);
        }
    }
    let lit = |i: usize| fuse * steps[i] as f32 / far;

    // Wave: depth from the edge, remembering the edge tile each fire came from.
    let mut depth = vec![(u32::MAX, 0usize); tiles.len()];
    let mut wave: VecDeque<usize> = edge.iter().copied().collect();
    for &i in &edge {
        depth[i] = (0, i);
    }
    let mut deepest = 0;
    while let Some(i) = wave.pop_front() {
        deepest = deepest.max(depth[i].0);
        for (dx, dy) in SIDES {
            if let Some(n) = slot(beside(tiles[i], dx, dy))
                && depth[n].0 == u32::MAX
            {
                depth[n] = (depth[i].0 + 1, depth[i].1);
                wave.push_back(n);
            }
        }
    }
    let mean = tiles.iter().fold([0.0f64; 2], |m, &t| {
        [m[0] + f64::from(t % map_w), m[1] + f64::from(t / map_w)]
    });
    let mean = mean.map(|v| (v / tiles.len() as f64) as f32);
    let core = (0..tiles.len())
        .filter(|&i| depth[i].0 == deepest)
        .min_by(|&a, &b| {
            let off = |i: usize| {
                ((tiles[i] % map_w) as f32 - mean[0]).hypot((tiles[i] / map_w) as f32 - mean[1])
            };
            off(a).total_cmp(&off(b))
        })?;
    let burn = |i: usize| {
        let (d, source) = depth[i];
        let inward = (d as f32 / deepest.max(1) as f32).powf(0.8);
        lit(source) + (close - lit(source)) * inward
    };
    let plan = Plan {
        edge: edge.iter().map(|&i| (tiles[i], lit(i))).collect(),
        tiles: (0..tiles.len())
            .map(|i| (tiles[i], burn(i), tiles[depth[i].1]))
            .collect(),
        knot: tiles[knot],
        core: tiles[core],
    };
    Some((plan, fuse, close))
}

impl AttackFx {
    #[allow(clippy::too_many_arguments)]
    fn cast(
        &mut self,
        kind: f32,
        world: [f32; 2],
        now: Instant,
        at: f32,
        life_scale: f32,
        angle: f32,
        speed: f32,
        heat: f32,
    ) {
        let (a, b) = (self.rand(), self.rand());
        let (delay, life) = timing(kind, a, b);
        let seed = self.rand();
        let cap = POOL[self.tier()];
        while self.ring.len() >= cap {
            self.ring.pop_front();
        }
        self.ring.push_back(Particle {
            kind,
            world,
            born: now,
            delay: at + delay,
            life: life * life_scale,
            seed,
            angle,
            speed,
            heat,
        });
    }
}

impl BlastScene {
    /// The core annexed the sealed pocket that holds `last`. Returns how long each of its tiles
    /// waits before it changes colour (`MapRenderer::stage_capture_wave`).
    pub(crate) fn spawn_annex(
        &mut self,
        dirty: &[DirtyTile],
        captor: u16,
        last: u32,
        map_w: u32,
        captor_home: Option<[f32; 2]>,
        era: Era,
        now: Instant,
    ) -> Vec<(u32, f32)> {
        if map_w == 0 {
            return Vec::new();
        }
        let fx = &mut self.attack;
        let at = |tile: u32| [(tile % map_w) as f32 + 0.5, (tile / map_w) as f32 + 0.5];
        // The push that closed the ring lights the fuse; without one, the captor's own side.
        let last_at = at(last);
        let from = fx
            .fires
            .iter()
            .filter(|f| f.feeding(now))
            .map(|f| f.head(now))
            .min_by(|a, b| {
                let off = |p: &[f32; 2]| (p[0] - last_at[0]).hypot(p[1] - last_at[1]);
                off(a).total_cmp(&off(b))
            })
            .or(captor_home)
            .unwrap_or(last_at);
        let size_of = |n: usize| (((n as f32).log2() - 1.0) / 9.0).clamp(0.0, 1.0);
        let Some((plan, fuse, close)) = plan(dirty, captor, last, map_w, from, |n| {
            let s = size_of(n);
            (0.14 + 0.32 * s, 0.3 + 0.75 * s)
        }) else {
            return Vec::new();
        };
        let size = size_of(plan.tiles.len());
        let core = at(plan.core);
        let seed = fx.rand();
        fx.annexes.retain(|a| a.alive(now));
        if fx.annexes.len() >= MAX_ANNEXES {
            fx.annexes.remove(0);
        }
        fx.annexes.push(Annex {
            start: now,
            fuse,
            close,
            size,
            center: core,
            reach: (plan.tiles.len() as f32 / std::f32::consts::PI).sqrt(),
            seed,
        });
        let waits = plan.tiles.iter().map(|&(t, wait, _)| (t, wait)).collect();
        // The live fires must not chase these tiles: the ring has its own.
        fx.annexed.extend(plan.tiles.iter().map(|t| t.0));

        let tier = fx.tier();
        let total = COUNT[tier] * (0.35 + 0.65 * size);
        let share = |part: f32| (total * part).ceil() as usize;
        let toward = |p: [f32; 2], q: [f32; 2]| (q[1] - p[1]).atan2(q[0] - p[0]);
        let jitter = |fx: &mut AttackFx, p: [f32; 2]| {
            [
                p[0] + (fx.rand() - 0.5) * 0.9,
                p[1] + (fx.rand() - 0.5) * 0.9,
            ]
        };
        // 1. Fuse: tongues and sparks along the edge, evenly spread, in the order it burns.
        let n = share(0.24);
        for i in 0..n {
            let (tile, wait) = plan.edge[i * plan.edge.len() / n];
            let p = jitter(fx, at(tile));
            let speed = 0.4 * fx.rand();
            fx.cast(
                BLAST_KIND_ATTACK_FLAME,
                p,
                now,
                wait,
                1.25,
                toward(p, core),
                speed,
                1.35,
            );
            if i % 2 == 0 {
                let (angle, speed) = (std::f32::consts::TAU * fx.rand(), 0.8 + 1.6 * fx.rand());
                fx.cast(
                    BLAST_KIND_ATTACK_EMBER,
                    p,
                    now,
                    wait,
                    1.0,
                    angle,
                    speed,
                    1.2,
                );
            }
        }
        // 3 + 5. Wave: fireballs drawn to the core and low smoke left behind.
        let n = share(0.34);
        for i in 0..n {
            let pick = ((i as f32 + fx.rand()) / n as f32 * plan.tiles.len() as f32) as usize;
            let (tile, wait, _) = plan.tiles[pick.min(plan.tiles.len() - 1)];
            let p = jitter(fx, at(tile));
            let speed = 0.7 + 1.5 * fx.rand();
            let angle = toward(p, core) + (fx.rand() - 0.5) * 0.7;
            fx.cast(BLAST_KIND_ATTACK_FIRE, p, now, wait, 1.2, angle, speed, 1.3);
            if i % 5 == 0 {
                fx.cast(
                    BLAST_KIND_ATTACK_SMOKE,
                    p,
                    now,
                    wait + 0.1,
                    0.8,
                    angle,
                    0.0,
                    1.2,
                );
            }
        }
        // 6 + 8. Pillar, the crown it throws, and the smoke that stays.
        for i in 0..share(0.12) {
            let angle = std::f32::consts::TAU * fx.rand();
            let speed = 1.0 + 2.6 * fx.rand();
            fx.cast(
                BLAST_KIND_ATTACK_EMBER,
                core,
                now,
                close,
                1.7,
                angle,
                speed,
                1.6,
            );
            if i % 2 == 0 {
                fx.cast(
                    BLAST_KIND_ATTACK_FIRE,
                    core,
                    now,
                    close,
                    1.3,
                    angle,
                    speed * 0.7,
                    1.6,
                );
            }
            if i % 4 == 0 {
                fx.cast(
                    BLAST_KIND_ATTACK_SMOKE,
                    core,
                    now,
                    close + 0.15,
                    1.0,
                    angle,
                    0.0,
                    1.6,
                );
            }
        }
        let pillar = Particle {
            kind: BLAST_KIND_ANNEX_PILLAR,
            world: core,
            born: now,
            delay: close,
            life: PILLAR_LIFE,
            seed,
            angle: 0.0,
            speed: 0.62 + 0.85 * size,
            heat: 1.6,
        };
        // 2. The knot: the strike's flash where both ends of the fuse meet.
        let knot = at(plan.knot);
        let flash = Particle {
            kind: BLAST_KIND_ATTACK_STRIKE,
            world: knot,
            delay: fuse,
            life: super::STRIKE_LIFE,
            angle: toward(knot, core),
            speed: 1.0,
            heat: 1.0,
            ..pillar
        };
        fx.ring.push_back(flash);
        if PILLAR {
            fx.ring.push_back(pillar);
        }

        // The Era's weapon closes in with the wave.
        let shots = [4.0, 9.0, 14.0][tier] * (0.3 + 0.7 * size);
        let salvo: Vec<_> = (0..shots.ceil() as usize)
            .map(|_| {
                let pick = (fx.rand() * plan.tiles.len() as f32) as usize;
                let (tile, wait, rim) = plan.tiles[pick.min(plan.tiles.len() - 1)];
                // A tile on the rim is shot from outside the pocket, never from itself.
                let target = if tile == rim {
                    lerp2(at(tile), core, 0.6)
                } else {
                    at(tile)
                };
                let edge = at(rim);
                let (dx, dy) = (target[0] - edge[0], target[1] - edge[1]);
                let len = dx.hypot(dy).max(0.01);
                let back = (1.3 * fx.radius - len).max(0.0);
                let start = [edge[0] - dx / len * back, edge[1] - dy / len * back];
                (start, target, wait)
            })
            .collect();
        fx.annex_salvo(era, salvo, now);
        waits
    }
}
