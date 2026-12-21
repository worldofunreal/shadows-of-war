//! Defense posts shown in the Era of the building that defends, only on the stretch of border
//! where an attack meets their cover. Score: docs/defense-vfx.md.
use super::{BlastInstanceGpu, BlastPackParams, BlastScene, Instant};
use crate::ui::settings::GraphicsQuality;
use sow_core::building::{hex_distance, tower_range_for_level};
use sow_core::engine::SowEngine;
use sow_core::game::BuildingKind;
use sow_core::protocol::{AttackSnapshot, BuildingSnapshot, DirtyTile};
use sow_render::{
    BLAST_KIND_DEFENSE_HIT, BLAST_KIND_DEFENSE_MARK, BLAST_KIND_DEFENSE_SHARD,
    BLAST_KIND_DEFENSE_SHOT, BLAST_KIND_DEFENSE_WALL, BLAST_KIND_DEFENSE_WAVE,
};
use std::collections::VecDeque;
use web_time::Duration;

const MAX_CLASHES: usize = 4;
const MAX_FIRING: usize = 6;
const SEGMENTS: usize = 8;
/// Half-width of the sampled stretch, in tiles, either side of the front anchor.
const SPAN: i32 = 6;
const CLASH_LINGER: f32 = 0.3;
const WALL_IN: f32 = 0.12;
const WALL_OUT: f32 = 0.3;
const MARK_LIFE: f32 = 0.9;
const WAVE_LIFE: f32 = 0.7;
const RAISE_FLASH: f32 = 0.5;
const MAX_WAVES: usize = 6;
const WAVE_GAP: f32 = 0.09;
const BREACH_GAP: f32 = 0.8;
const POOL: [usize; 3] = [64, 128, 192];
const RAISE_SEGMENTS: [usize; 3] = [10, 16, 24];
const SHARDS: [usize; 3] = [6, 10, 14];
const SHOT_MULT: [usize; 3] = [1, 2, 3];

/// How one Era's post fires. The look lives in blast.wgsl, keyed by the same era index.
struct Volley {
    /// Tiles per second.
    speed: f32,
    /// Seconds between volleys from one post, before the seeded jitter.
    cadence: [f32; 2],
    /// Seconds between the shots of one volley.
    stagger: f32,
}

/// Ancient … Future, indexed by `building level − 1` (`Era::level`).
const VOLLEYS: [Volley; 8] = [
    Volley {
        speed: 14.0,
        cadence: [0.6, 0.3],
        stagger: 0.08,
    },
    Volley {
        speed: 18.0,
        cadence: [0.7, 0.3],
        stagger: 0.03,
    },
    Volley {
        speed: 34.0,
        cadence: [0.55, 0.3],
        stagger: 0.06,
    },
    Volley {
        speed: 22.0,
        cadence: [0.8, 0.3],
        stagger: 0.12,
    },
    Volley {
        speed: 60.0,
        cadence: [0.5, 0.2],
        stagger: 0.04,
    },
    Volley {
        speed: 30.0,
        cadence: [0.7, 0.3],
        stagger: 0.1,
    },
    Volley {
        speed: 48.0,
        cadence: [0.5, 0.3],
        stagger: 0.05,
    },
    Volley {
        speed: 90.0,
        cadence: [0.5, 0.25],
        stagger: 0.05,
    },
];

fn era_of(level: u8) -> u8 {
    level.clamp(1, 8) - 1
}

fn secs(now: Instant, then: Instant) -> f32 {
    now.saturating_duration_since(then).as_secs_f32()
}

fn after(t: Instant, s: f32) -> Instant {
    t + Duration::from_secs_f32(s.max(0.0))
}

fn hash(mut h: u32) -> f32 {
    h = h.wrapping_mul(0x9E37_79B9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    (h & 0x00FF_FFFF) as f32 * (1.0 / 16_777_215.0)
}

fn center(tile: u32, w: u32) -> [f32; 2] {
    [(tile % w) as f32 + 0.5, (tile / w) as f32 + 0.5]
}

/// `outer_radius`: the era index in the integer part, the strength in the fraction.
fn code(era: u8, strength: f32) -> f32 {
    f32::from(era) + 0.99 * strength.clamp(0.0, 1.0)
}

#[derive(Clone, Copy)]
struct Segment {
    tile: u32,
    world: [f32; 2],
    born: Instant,
}

#[derive(Clone, Copy)]
struct Clash {
    attacker: u16,
    target: u16,
    era: u8,
    strength: f32,
    /// Neither side is the local player: half-strength wall and no volleys.
    third: bool,
    post: [f32; 2],
    post_tile: u32,
    /// World angle from the wall toward the attacker.
    facing: f32,
    segs: [Option<Segment>; SEGMENTS],
    seen: Instant,
    next_volley: Instant,
}

impl Clash {
    fn opacity(&self, now: Instant) -> f32 {
        let gone = secs(now, self.seen);
        (1.0 - (gone - CLASH_LINGER).max(0.0) / WALL_OUT).clamp(0.0, 1.0)
    }

    fn alive(&self, now: Instant) -> bool {
        secs(now, self.seen) < CLASH_LINGER + WALL_OUT
    }
}

#[derive(Clone, Copy)]
enum Size {
    /// Times the composition radius R.
    R(f32),
    /// World units.
    World(f32),
}

/// One timed instance: marks, raise flashes, shots, hits and shards.
#[derive(Clone, Copy)]
struct Fx {
    kind: f32,
    world: [f32; 2],
    tile: u32,
    born: Instant,
    delay: f32,
    life: f32,
    size: Size,
    angle: f32,
    code: f32,
    /// Opacity for marks, flashes and hits; speed (R/s) for shards; world distance for shots.
    value: f32,
    seed: f32,
}

#[derive(Default)]
pub(super) struct DefenseFx {
    clashes: Vec<Clash>,
    fx: VecDeque<Fx>,
    /// Owners whose Cities already defend (Hold the Line), to wave once when it is taken.
    city_posts: Vec<u16>,
    rng: u32,
    quality: Option<GraphicsQuality>,
    shake: Option<(Instant, f32)>,
    last_breach_shake: Option<Instant>,
    reduced: bool,
    /// The loudest local defense moment since the last [`BlastScene::take_defense_sound`].
    sound: Option<DefenseSound>,
}

/// What the defense just did, for the Era's sound school (`AudioCue::Defense`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DefenseSound {
    pub era: u8,
    pub kind: DefenseSoundKind,
    pub world: [f32; 2],
}

/// The sound's subtype code; a louder moment replaces a quieter one in the same snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum DefenseSoundKind {
    Raise = 0,
    Volley = 1,
    Breach = 2,
}

impl DefenseSoundKind {
    fn rank(self) -> u8 {
        match self {
            Self::Volley => 0,
            Self::Raise => 1,
            Self::Breach => 2,
        }
    }
}

impl DefenseFx {
    fn rand(&mut self) -> f32 {
        self.rng = self.rng.wrapping_add(1);
        hash(self.rng ^ 0xDEF3_7A11)
    }

    fn tier(&self) -> usize {
        match self.quality {
            Some(GraphicsQuality::Low) => 0,
            Some(GraphicsQuality::High) => 2,
            _ => 1,
        }
    }

    fn hear(&mut self, era: u8, kind: DefenseSoundKind, world: [f32; 2]) {
        if self.sound.is_none_or(|s| kind.rank() >= s.kind.rank()) {
            self.sound = Some(DefenseSound { era, kind, world });
        }
    }

    fn push(&mut self, fx: Fx) {
        while self.fx.len() >= POOL[self.tier()] {
            self.fx.pop_front();
        }
        self.fx.push_back(fx);
    }

    pub(super) fn active(&self) -> bool {
        !self.clashes.is_empty() || !self.fx.is_empty()
    }

    /// Wall tiles the attack fire should crash against (`capture_multiplier > 1.2`).
    pub(super) fn walls(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.clashes
            .iter()
            .filter(|c| c.strength > 0.25)
            .flat_map(|c| c.segs.iter().flatten().map(|s| s.world))
    }

    pub(super) fn shake(&self, now: Instant) -> [f32; 2] {
        let Some((at, amp)) = self.shake else {
            return [0.0; 2];
        };
        let t = secs(now, at);
        if t >= 0.12 {
            return [0.0; 2];
        }
        let amp = amp * (1.0 - t / 0.12).powi(2);
        [amp * (t * 110.0).sin(), amp * 0.7 * (t * 93.0).cos()]
    }

    /// The post's own border inside its reach lights up in its wall, nearest first.
    #[allow(clippy::too_many_arguments)]
    fn raise(
        &mut self,
        engine: &SowEngine,
        owner: u16,
        tile: u32,
        level: u8,
        range: i32,
        delay: f32,
        now: Instant,
    ) {
        let map = &engine.state.map;
        let (w, h) = (map.width, map.height);
        if w == 0 {
            return;
        }
        let era = era_of(level);
        let (px, py) = ((tile % w) as i32, (tile / w) as i32);
        let post = center(tile, w);
        let seed = self.rand();
        self.push(Fx {
            kind: BLAST_KIND_DEFENSE_MARK,
            world: post,
            tile,
            born: now,
            delay,
            life: MARK_LIFE,
            size: Size::R(0.8),
            angle: 0.0,
            code: code(era, 1.0),
            value: 1.0,
            seed,
        });
        if self.tier() > 0 && range > 0 {
            let seed = self.rand();
            self.push(Fx {
                kind: BLAST_KIND_DEFENSE_WAVE,
                world: post,
                tile,
                born: now,
                delay,
                life: WAVE_LIFE,
                size: Size::World(range as f32),
                angle: 0.0,
                code: code(era, 1.0),
                value: 1.0,
                seed,
            });
        }
        // Rank border tiles by a hash so the chosen ones spread evenly, without allocation churn.
        let keep = RAISE_SEGMENTS[self.tier()];
        let salt = self.rng.rotate_left(11);
        let mut best: Vec<(f32, u32, i32)> = Vec::with_capacity(keep + 1);
        for y in (py - range).max(0)..=(py + range).min(h as i32 - 1) {
            for x in (px - range).max(0)..=(px + range).min(w as i32 - 1) {
                let d = hex_distance(x, y, px, py);
                if d > range || map.owner_id(x as u32, y as u32) != owner {
                    continue;
                }
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
                    let (nx, ny) = (x + dx, y + dy);
                    nx < 0
                        || ny < 0
                        || nx >= w as i32
                        || ny >= h as i32
                        || map.owner_id(nx as u32, ny as u32) != owner
                });
                if !edge {
                    continue;
                }
                let idx = y as u32 * w + x as u32;
                let rank = hash(idx ^ salt);
                if best.len() < keep || rank < best[keep - 1].0 {
                    let at = best.partition_point(|b| b.0 < rank);
                    best.insert(at, (rank, idx, d));
                    best.truncate(keep);
                }
            }
        }
        for (_, idx, d) in best {
            let at = center(idx, w);
            let facing = (at[1] - post[1]).atan2(at[0] - post[0]);
            self.push(Fx {
                kind: BLAST_KIND_DEFENSE_WALL,
                world: at,
                tile: idx,
                born: now,
                delay: delay + WAVE_LIFE * d as f32 / range.max(1) as f32,
                life: RAISE_FLASH,
                size: Size::R(0.6),
                angle: facing,
                code: code(era, 0.4),
                value: 0.4,
                seed: hash(idx),
            });
        }
    }

    fn volley(&mut self, i: usize, now: Instant) {
        let c = self.clashes[i];
        let segs: Vec<Segment> = c.segs.iter().flatten().copied().collect();
        if segs.is_empty() {
            return;
        }
        let v = &VOLLEYS[usize::from(c.era)];
        let shots = (1 + (3.0 * c.strength).round() as usize) * SHOT_MULT[self.tier()];
        for k in 0..shots {
            let seg = segs[(self.rand() * segs.len() as f32) as usize % segs.len()];
            let jitter = [self.rand() - 0.5, self.rand() - 0.5];
            let hit = [seg.world[0] + jitter[0], seg.world[1] + jitter[1]];
            let dx = hit[0] - c.post[0];
            let dy = hit[1] - c.post[1];
            let dist = dx.hypot(dy).max(0.5);
            let flight = (dist / v.speed).clamp(0.2, 1.2);
            let delay = k as f32 * v.stagger;
            let code = code(c.era, c.strength);
            let seed = self.rand();
            self.push(Fx {
                kind: BLAST_KIND_DEFENSE_SHOT,
                world: c.post,
                tile: c.post_tile,
                born: now,
                delay,
                life: flight,
                size: Size::R(0.12),
                angle: dy.atan2(dx),
                code,
                value: dist,
                seed,
            });
            self.push(Fx {
                kind: BLAST_KIND_DEFENSE_HIT,
                world: hit,
                tile: seg.tile,
                born: now,
                delay: delay + flight,
                life: 0.3 + 0.35 * seed * seed,
                size: Size::R(0.45),
                angle: c.facing,
                code,
                value: 1.0,
                seed,
            });
        }
        let gap = v.cadence[0] + v.cadence[1] * self.rand();
        self.clashes[i].next_volley = after(now, gap);
        self.hear(c.era, DefenseSoundKind::Volley, segs[0].world);
    }

    fn breach(&mut self, c: Clash, tile: u32, w: u32, my_id: u16, now: Instant) {
        let at = center(tile, w);
        let code = code(c.era, c.strength);
        let seed = self.rand();
        self.push(Fx {
            kind: BLAST_KIND_DEFENSE_HIT,
            world: at,
            tile,
            born: now,
            delay: 0.0,
            life: 0.45,
            size: Size::R(0.55),
            angle: c.facing,
            code,
            value: 1.0,
            seed,
        });
        for _ in 0..SHARDS[self.tier()] {
            let b = self.rand();
            let angle = c.facing + (self.rand() - 0.5) * 2.4;
            let speed = 0.8 + 1.8 * self.rand();
            let seed = self.rand();
            self.push(Fx {
                kind: BLAST_KIND_DEFENSE_SHARD,
                world: at,
                tile,
                born: now,
                delay: 0.0,
                life: 0.3 + 0.6 * b * b,
                size: Size::R(1.0),
                angle,
                code,
                value: speed,
                seed,
            });
        }
        if c.attacker == my_id || c.target == my_id {
            self.hear(c.era, DefenseSoundKind::Breach, at);
        }
        if c.target == my_id
            && self
                .last_breach_shake
                .is_none_or(|t| secs(now, t) >= BREACH_GAP)
        {
            self.shake = Some((now, 0.5));
            self.last_breach_shake = Some(now);
        }
    }
}

/// Reach of a defense post with its owner's hero and Era multipliers, as `overlays.rs` shows it.
fn post_range(engine: &SowEngine, owner: u16, level: u8) -> i32 {
    let mult = engine.state.player(owner).map_or(1.0, |p| {
        p.leader.tower_range_multiplier() * p.era_bonus.tower_range_multiplier
    });
    tower_range_for_level(level, &engine.state.config, mult)
}

fn city_posts(engine: &SowEngine, owner: u16) -> bool {
    engine
        .state
        .player(owner)
        .is_some_and(|p| p.era_bonus.city_tower_defense)
}

impl BlastScene {
    pub(crate) fn take_defense_sound(&mut self) -> Option<DefenseSound> {
        self.defense.sound.take()
    }

    /// A post finished, levelled up, or a City became a post: its wall greets its border.
    pub(crate) fn raise_defense(
        &mut self,
        engine: &SowEngine,
        before: &BuildingSnapshot,
        after: &BuildingSnapshot,
        my_id: u16,
        now: Instant,
    ) {
        let post = after.kind == BuildingKind::Tower
            || (after.kind == BuildingKind::City && city_posts(engine, after.owner_id));
        if !post
            || before.owner_id != after.owner_id
            || after.active_level() <= before.active_level()
        {
            return;
        }
        let level = after.active_level();
        let range = post_range(engine, after.owner_id, level);
        if after.owner_id == my_id {
            let w = engine.state.map.width.max(1);
            self.defense.hear(
                era_of(level),
                DefenseSoundKind::Raise,
                center(after.tile_idx, w),
            );
        }
        self.defense.raise(
            engine,
            after.owner_id,
            after.tile_idx,
            level,
            range,
            0.0,
            now,
        );
    }

    /// Per snapshot: Hold the Line waves, clashes at attack fronts inside cover, and breaches.
    pub(crate) fn feed_defense(
        &mut self,
        engine: &SowEngine,
        attacks: &[AttackSnapshot],
        dirty: &[DirtyTile],
        my_id: u16,
        now: Instant,
    ) {
        let fx = &mut self.defense;
        let map = &engine.state.map;
        let w = map.width;
        if w == 0 {
            return;
        }

        // Hold the Line: every City of that owner becomes a post at once.
        for player in engine.state.players.iter().filter(|p| p.alive) {
            let id = player.id;
            let has = player.era_bonus.city_tower_defense;
            let known = fx.city_posts.contains(&id);
            if has && !known {
                fx.city_posts.push(id);
                let mut cities: Vec<(u32, u8)> = engine
                    .buildings
                    .iter()
                    .filter(|b| b.owner_id == id && b.kind == BuildingKind::City)
                    .map(|b| (b.tile_idx, b.active_level()))
                    .filter(|&(_, level)| level > 0)
                    .collect();
                let Some(&(capital, _)) = cities.iter().max_by_key(|c| c.1) else {
                    continue;
                };
                let cap = center(capital, w);
                cities.sort_by(|a, b| {
                    let da = center(a.0, w);
                    let db = center(b.0, w);
                    let da = (da[0] - cap[0]).hypot(da[1] - cap[1]);
                    let db = (db[0] - cap[0]).hypot(db[1] - cap[1]);
                    da.total_cmp(&db)
                });
                for (i, &(tile, level)) in cities.iter().enumerate() {
                    let range = if i < MAX_WAVES {
                        post_range(engine, id, level)
                    } else {
                        0
                    };
                    fx.raise(engine, id, tile, level, range, i as f32 * WAVE_GAP, now);
                    if id == my_id && i == 0 {
                        fx.hear(era_of(level), DefenseSoundKind::Raise, center(tile, w));
                    }
                }
            } else if !has && known {
                fx.city_posts.retain(|&p| p != id);
            }
        }

        // Clashes: attack fronts inside a defender's cover.
        let grid = &engine.defense_grid;
        let seed = engine.state.seed;
        let cfg = &engine.state.config;
        for attack in attacks {
            if attack.retreating
                || attack.target_owner == 0
                || (attack.front_cx == 0.0 && attack.front_cy == 0.0)
            {
                continue;
            }
            let (ax, ay) = (attack.front_cx.floor(), attack.front_cy.floor());
            if ax < 0.0 || ay < 0.0 || ax >= w as f32 || ay >= map.height as f32 {
                continue;
            }
            let (fx_t, fy_t) = (ax as u32, ay as u32);
            let target = attack.target_owner;
            let influence = grid.influence(fx_t, fy_t, w, target, attack.owner_id, seed, cfg);
            if influence.attacker_loss_multiplier <= 1.0 {
                continue;
            }
            let Some(post) = grid.strongest_post(fx_t, fy_t, target) else {
                continue;
            };
            let strength = ((influence.attacker_loss_multiplier - 1.0) / 0.5) as f32;
            let dir = [attack.dir_x, attack.dir_y];
            let dir = if dir[0].hypot(dir[1]) > 1e-3 {
                dir
            } else {
                let p = [post.x as f32 + 0.5, post.y as f32 + 0.5];
                let v = [p[0] - attack.front_cx, p[1] - attack.front_cy];
                let len = v[0].hypot(v[1]).max(1e-3);
                [v[0] / len, v[1] / len]
            };
            let n = [-dir[1], dir[0]];
            // Sample the stretch across the push and snap each sample onto the target's land.
            let mut tiles = [0u32; SEGMENTS];
            let mut count = 0;
            let step = (2 * SPAN) as f32 / (SEGMENTS - 1) as f32;
            for i in 0..SEGMENTS {
                let k = -SPAN as f32 + i as f32 * step;
                let mut p = [attack.front_cx + n[0] * k, attack.front_cy + n[1] * k];
                for _ in 0..4 {
                    let (x, y) = (p[0].floor(), p[1].floor());
                    if x >= 0.0 && y >= 0.0 && x < w as f32 && y < map.height as f32 {
                        let (x, y) = (x as u32, y as u32);
                        if map.owner_id(x, y) == target {
                            let covered = grid
                                .influence(x, y, w, target, attack.owner_id, seed, cfg)
                                .attacker_loss_multiplier
                                > 1.0;
                            if covered {
                                tiles[count] = y * w + x;
                                count += 1;
                            }
                            break;
                        }
                    }
                    p = [p[0] + dir[0], p[1] + dir[1]];
                }
            }
            let third = attack.owner_id != my_id && target != my_id;
            let facing = (-dir[1]).atan2(-dir[0]);
            let post_tile = post.y * w + post.x;
            let slot = fx
                .clashes
                .iter()
                .position(|c| c.attacker == attack.owner_id && c.target == target);
            let slot = match slot {
                Some(i) => i,
                None => {
                    if fx.clashes.len() >= MAX_CLASHES {
                        continue;
                    }
                    let seed = fx.rand();
                    fx.clashes.push(Clash {
                        attacker: attack.owner_id,
                        target,
                        era: 0,
                        strength: 0.0,
                        third,
                        post: [0.0; 2],
                        post_tile,
                        facing,
                        segs: [None; SEGMENTS],
                        seen: now,
                        next_volley: after(now, 0.15 + 0.3 * seed),
                    });
                    fx.clashes.len() - 1
                }
            };
            let c = &mut fx.clashes[slot];
            c.era = era_of(post.active_level);
            c.strength = strength.clamp(0.0, 1.0);
            c.third = third;
            c.post = [post.x as f32 + 0.5, post.y as f32 + 0.5];
            c.post_tile = post_tile;
            c.facing = facing;
            c.seen = now;
            // A wall already standing on a tile keeps its age; new tiles rise.
            let previous = c.segs;
            c.segs = [None; SEGMENTS];
            for (i, &tile) in tiles[..count].iter().enumerate() {
                let born = previous
                    .iter()
                    .flatten()
                    .find(|s| s.tile == tile)
                    .map_or(now, |s| s.born);
                c.segs[i] = Some(Segment {
                    tile,
                    world: center(tile, w),
                    born,
                });
            }
        }

        // Breaches: a covered tile the attacker just took from the defender near the wall.
        let mask = sow_core::map::GameMap::PLAYER_ID_MASK;
        let mut breaks = [0u8; MAX_CLASHES];
        for tile in dirty {
            let owner = tile.new_owner & mask;
            let Some(i) = fx.clashes.iter().position(|c| c.attacker == owner) else {
                continue;
            };
            if breaks[i] >= 3 {
                continue;
            }
            let c = fx.clashes[i];
            let at = center(tile.index, w);
            let near = c
                .segs
                .iter()
                .flatten()
                .any(|s| (s.world[0] - at[0]).hypot(s.world[1] - at[1]) < 3.0);
            let (x, y) = (tile.index % w, tile.index / w);
            if near
                && grid
                    .influence(x, y, w, c.target, owner, seed, cfg)
                    .attacker_loss_multiplier
                    > 1.0
            {
                breaks[i] += 1;
                fx.breach(c, tile.index, w, my_id, now);
            }
        }
        // Volleys run on the snapshot clock so each one can be heard.
        if !fx.reduced {
            let mut firing = 0;
            for i in 0..fx.clashes.len() {
                let c = fx.clashes[i];
                let live = secs(now, c.seen) < CLASH_LINGER;
                if !c.third && live && c.strength > 0.15 && firing < MAX_FIRING {
                    firing += 1;
                    if now >= c.next_volley {
                        fx.volley(i, now);
                    }
                }
            }
        }
        let walls: Vec<[f32; 2]> = self.defense.walls().collect();
        self.attack.set_walls(walls);
    }
}

impl DefenseFx {
    pub(super) fn pack(
        &mut self,
        p: &BlastPackParams<'_>,
        push: &mut impl FnMut(bool, BlastInstanceGpu),
    ) {
        let now = p.now;
        self.quality = Some(p.graphics_quality);
        self.clashes.retain(|c| c.alive(now));
        if p.reduced_motion {
            self.fx.retain(|f| f.kind == BLAST_KIND_DEFENSE_MARK);
        }
        self.fx.retain(|f| secs(now, f.born) < f.delay + f.life);
        self.reduced = p.reduced_motion;

        let zoom = p.camera_zoom.max(0.0001);
        let r = (4.0 * zoom).clamp(26.0, 64.0) / zoom;
        let shown = |tile: u32, world: [f32; 2], extent: f32| {
            if p.fog_of_war && !p.fog_visible.contains(tile) {
                return false;
            }
            let [x, y] = p.world_to_screen(world);
            let m = extent * zoom;
            x > -m && x < p.screen_w + m && y > -m && y < p.screen_h + m
        };
        let reduced = if p.reduced_motion { -1.0 } else { 1.0 };

        for c in &self.clashes {
            let fade = c.opacity(now) * if c.third { 0.5 } else { 1.0 };
            let base = if p.reduced_motion {
                0.6
            } else {
                0.35 + 0.65 * c.strength
            };
            for s in c.segs.iter().flatten() {
                if !shown(s.tile, s.world, r) {
                    continue;
                }
                let age = secs(now, s.born);
                let fade_in = if p.reduced_motion {
                    1.0
                } else {
                    (age / WALL_IN).min(1.0)
                };
                push(
                    true,
                    BlastInstanceGpu {
                        world_pos: s.world,
                        bound_radius: r * 0.6,
                        inner_radius: c.facing,
                        outer_radius: code(c.era, c.strength),
                        age_secs: age,
                        expand_dur: reduced,
                        lifetime_secs: base * fade * fade_in,
                        kind: BLAST_KIND_DEFENSE_WALL,
                        seed: hash(s.tile),
                        lift: 0.0,
                    },
                );
            }
        }
        for f in &self.fx {
            let age = secs(now, f.born) - f.delay;
            if age < 0.0 {
                continue;
            }
            let bound = match f.size {
                Size::R(k) => r * k,
                Size::World(world) => world,
            };
            let extent = if f.kind == BLAST_KIND_DEFENSE_SHOT {
                f.value + r
            } else {
                bound.max(r)
            };
            if !shown(f.tile, f.world, extent) {
                continue;
            }
            let value = if f.kind == BLAST_KIND_DEFENSE_SHOT {
                // The shader runs the shot this many of its own radii.
                f.value / bound
            } else if f.kind == BLAST_KIND_DEFENSE_WALL {
                // A raise flash fades in and out over its life.
                f.value * (age / f.life * std::f32::consts::PI).sin()
            } else {
                f.value
            };
            push(
                f.kind != BLAST_KIND_DEFENSE_WAVE,
                BlastInstanceGpu {
                    world_pos: f.world,
                    bound_radius: bound,
                    inner_radius: f.angle,
                    outer_radius: f.code,
                    age_secs: age,
                    expand_dur: if f.kind == BLAST_KIND_DEFENSE_WALL
                        || f.kind == BLAST_KIND_DEFENSE_MARK
                    {
                        reduced
                    } else {
                        f.life
                    },
                    lifetime_secs: value,
                    kind: f.kind,
                    seed: f.seed,
                    lift: 0.0,
                },
            );
        }
    }
}
