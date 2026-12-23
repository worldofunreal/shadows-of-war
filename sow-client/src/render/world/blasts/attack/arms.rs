//! The attacker's Era weapon: extra layers over the attack fire, which never lose a flame to
//! them (their own pool). Score per Era: docs/attack-themes.md.
use super::{AttackFx, Instant, Particle};
use sow_core::era::Era;
use sow_render::{BLAST_KIND_ARMS_HIT, BLAST_KIND_ARMS_SHOT, BLAST_KIND_ARMS_UNIT};

/// Live weapon particles by quality tier, apart from the fire's own pool.
const POOL: [usize; 3] = [24, 60, 110];
/// The front has to be this alive to bring the weapons up.
const MIN_INTENSITY: f32 = 0.25;

/// How an Era fires. Distances in composition radii, times in seconds.
struct Arm {
    /// Seconds between volleys and shots per volley by quality tier.
    every: f32,
    volley: [usize; 3],
    /// Where the shot leaves from: this far behind the target, spread this wide.
    reach: f32,
    width: f32,
    /// Flight time of one shot, ±20 %.
    flight: f32,
    hit_life: f32,
    unit: Option<Unit>,
}

/// What fires it: a muzzle in place, a tank that rolls, a drone that closes in.
struct Unit {
    life: f32,
    speed: f32,
    /// From its birth to its shot. The tank's matches `ARMS_TANK_FIRE` in blast.wgsl.
    lag: f32,
    /// Barrel length ahead of its centre.
    muzzle: f32,
}

const fn muzzle(life: f32, muzzle: f32) -> Option<Unit> {
    Some(Unit {
        life,
        speed: 0.0,
        lag: 0.0,
        muzzle,
    })
}

/// Ancient attacks with the fire alone.
fn arm(era: Era) -> Option<&'static Arm> {
    const CLASSICAL: Arm = Arm {
        every: 0.5,
        volley: [3, 5, 8],
        reach: 3.2,
        width: 2.2,
        flight: 0.55,
        hit_life: 0.55,
        unit: None,
    };
    const MEDIEVAL: Arm = Arm {
        every: 0.75,
        volley: [1, 2, 3],
        reach: 3.4,
        width: 1.8,
        flight: 0.75,
        hit_life: 0.8,
        unit: None,
    };
    const RENAISSANCE: Arm = Arm {
        every: 0.6,
        volley: [3, 5, 7],
        reach: 1.7,
        width: 2.8,
        flight: 0.12,
        hit_life: 0.35,
        unit: muzzle(0.95, 0.2),
    };
    const INDUSTRIAL: Arm = Arm {
        every: 0.6,
        volley: [1, 2, 3],
        reach: 3.0,
        width: 2.2,
        flight: 0.42,
        hit_life: 0.75,
        unit: muzzle(1.1, 0.3),
    };
    const ATOMIC: Arm = Arm {
        every: 0.95,
        volley: [1, 2, 2],
        reach: 2.0,
        width: 2.4,
        flight: 0.13,
        hit_life: 0.7,
        unit: Some(Unit {
            life: 1.7,
            speed: 0.6,
            lag: 0.5,
            muzzle: 0.45,
        }),
    };
    const MODERN: Arm = Arm {
        every: 1.0,
        volley: [2, 3, 4],
        reach: 2.2,
        width: 2.6,
        flight: 0.28,
        hit_life: 0.55,
        unit: Some(Unit {
            life: 1.6,
            speed: 0.7,
            lag: 0.6,
            muzzle: 0.1,
        }),
    };
    const FUTURE: Arm = Arm {
        every: 0.32,
        volley: [1, 1, 2],
        reach: 3.0,
        width: 2.0,
        flight: 0.34,
        hit_life: 0.45,
        unit: None,
    };
    match era {
        Era::Ancient => None,
        Era::Classical => Some(&CLASSICAL),
        Era::Medieval => Some(&MEDIEVAL),
        Era::Renaissance => Some(&RENAISSANCE),
        Era::Industrial => Some(&INDUSTRIAL),
        Era::Atomic => Some(&ATOMIC),
        Era::Modern => Some(&MODERN),
        Era::Future => Some(&FUTURE),
    }
}

impl AttackFx {
    #[allow(clippy::too_many_arguments)]
    fn push_arm(
        &mut self,
        kind: f32,
        era: Era,
        world: [f32; 2],
        now: Instant,
        delay: f32,
        life: f32,
        angle: f32,
        speed: f32,
    ) {
        let cap = POOL[self.tier()];
        while self.arms.len() >= cap {
            self.arms.pop_front();
        }
        let seed = self.rand();
        self.arms.push_back(Particle {
            kind,
            world,
            born: now,
            delay,
            life,
            seed,
            angle,
            speed,
            heat: era as u8 as f32,
        });
    }

    /// One shot from `start` that lands on `target` `lands` seconds from now (or as soon as
    /// the weapon allows), with whatever fires it and its impact.
    fn fire_arm(&mut self, era: Era, start: [f32; 2], target: [f32; 2], lands: f32, now: Instant) {
        let Some(arm) = arm(era) else {
            return;
        };
        let r = self.radius;
        let flight = arm.flight * (0.8 + 0.4 * self.rand());
        let (dx, dy) = (target[0] - start[0], target[1] - start[1]);
        let dist = dx.hypot(dy).max(0.001);
        let (dir, angle) = ([dx / dist, dy / dist], dy.atan2(dx));
        let mut leave = (lands - flight).max(0.0);
        let mut from = start;
        if let Some(unit) = &arm.unit {
            let born = (leave - unit.lag).max(0.0);
            leave = born + unit.lag;
            // Never past the target: a short shot leaves from closer.
            let ahead = (r * (unit.muzzle + unit.speed * unit.lag)).min(dist * 0.7);
            from = [start[0] + dir[0] * ahead, start[1] + dir[1] * ahead];
            self.push_arm(
                BLAST_KIND_ARMS_UNIT,
                era,
                start,
                now,
                born,
                unit.life,
                angle,
                unit.speed,
            );
        }
        // Shots carry their distance in tiles; `pack` turns it into radii at the live zoom.
        let reach = (target[0] - from[0]).hypot(target[1] - from[1]);
        self.push_arm(
            BLAST_KIND_ARMS_SHOT,
            era,
            from,
            now,
            leave,
            flight,
            angle,
            reach,
        );
        // The laser burns its target while it fires; anything else has to get there.
        let hit = if era == Era::Future { 0.2 } else { 1.0 };
        let life = arm.hit_life * (0.8 + 0.4 * self.rand());
        self.push_arm(
            BLAST_KIND_ARMS_HIT,
            era,
            target,
            now,
            leave + flight * hit,
            life,
            angle,
            0.0,
        );
    }

    /// Volleys of every live push, at its Era's cadence and hurried by its heat.
    pub(super) fn fire_volleys(&mut self, now: Instant) {
        for i in 0..self.fires.len() {
            let fire = self.fires[i];
            let Some((era, arm)) = fire.era.and_then(|era| Some((era, arm(era)?))) else {
                continue;
            };
            if now < fire.next_volley || fire.intensity(now) < MIN_INTENSITY {
                continue;
            }
            let wait = arm.every * (0.8 + 0.4 * self.rand()) / fire.heat(now);
            self.fires[i].next_volley = now + web_time::Duration::from_secs_f32(wait);
            let r = self.radius;
            let count = arm.volley[self.tier()];
            for shot in 0..count {
                let target = if fire.front_len > 0 {
                    fire.front[(self.rand() * fire.front_len as f32) as usize % fire.front_len]
                } else {
                    fire.head(now)
                };
                // The line stands across the push and never behind the border it started from.
                let origin = fire.origin.unwrap_or(target);
                let gone =
                    (target[0] - origin[0]) * fire.dir[0] + (target[1] - origin[1]) * fire.dir[1];
                let back =
                    (arm.reach * (0.85 + 0.3 * self.rand()) * r).min(gone.max(0.0) + 0.9 * r);
                let slot = (shot as f32 + self.rand()) / count as f32 - 0.5;
                let side = slot * arm.width * r;
                let start = [
                    target[0] - fire.dir[0] * back - fire.dir[1] * side,
                    target[1] - fire.dir[1] * back + fire.dir[0] * side,
                ];
                let ragged = 0.16 * self.rand();
                self.fire_arm(era, start, target, arm.flight + ragged, now);
            }
        }
    }

    /// The closing ring's salvo: from its edge inward, each shot landing as the fire gets there.
    pub(super) fn annex_salvo(
        &mut self,
        era: Era,
        shots: impl IntoIterator<Item = ([f32; 2], [f32; 2], f32)>,
        now: Instant,
    ) {
        for (start, target, lands) in shots {
            self.fire_arm(era, start, target, lands, now);
        }
    }
}
