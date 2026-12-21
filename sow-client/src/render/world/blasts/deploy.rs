//! Local tap feedback. See docs/deploy-vfx.md for timing and instance fields.
use super::{BlastInstanceGpu, BlastPackParams, BlastScene, Instant};
use crate::ui::settings::GraphicsQuality;
use sow_render::{
    BLAST_KIND_DEPLOY_BEAM, BLAST_KIND_DEPLOY_FIGURE, BLAST_KIND_DEPLOY_GROUND,
    BLAST_KIND_DEPLOY_ROCK, BLAST_KIND_DEPLOY_SHADOW,
};

#[derive(Clone, Copy)]
struct DropFx {
    world: [f32; 2],
    start: Instant,
    seed: f32,
    fall: f32,
    // Resolved home and reveal start (seconds from the tap).
    home: Option<([f32; 2], f32)>,
}

impl DropFx {
    fn age(self, now: Instant) -> f32 {
        now.saturating_duration_since(self.start).as_secs_f32()
    }
}

#[derive(Default)]
pub(super) struct DeployFx {
    current: Option<DropFx>,
    tail: Option<(DropFx, Instant)>,
}

impl BlastScene {
    pub fn spawn_deploy(&mut self, world: [f32; 2], now: Instant) {
        let seed = self.alloc_seed();
        let previous = self.deploy.current.take();
        let interrupted = previous.is_some_and(|d| d.age(now) < d.fall);
        self.deploy.tail = previous.map(|d| (d, now));
        self.deploy.current = Some(DropFx {
            world,
            start: now,
            seed,
            home: None,
            fall: if interrupted { 0.19 } else { 0.34 } + 0.06 * seed,
        });
    }

    /// Ignore a prior tap arriving after a newer one. The core may snap to land.
    pub(crate) fn resolve_deploy(&mut self, tap: [u32; 2], home: (u32, u32), now: Instant) {
        let Some(d) = self.deploy.current.as_mut() else {
            return;
        };
        if d.home.is_some() || d.world != tap.map(|v| v as f32 + 0.5) {
            return;
        }
        let center = [home.0 as f32 + 0.5, home.1 as f32 + 0.5];
        let age = d.age(now);
        if age <= d.fall {
            d.world = center;
        }
        if age < d.fall + 0.55 {
            d.home = Some((center, d.fall.max(age)));
        }
    }

    /// Both render passes use this clock. Never keep the map hidden on a lost order.
    fn deploy_reveal(&self, now: Instant) -> Option<([f32; 2], f32, f32)> {
        let d = self.deploy.current?;
        let age = d.age(now);
        let Some((center, start)) = d.home else {
            return (age < d.fall + 0.55).then_some((d.world, -1.0, d.seed));
        };
        let t = age - start;
        (t < 0.46).then_some((center, t, d.seed))
    }

    pub(crate) fn deploy_map(&self, now: Instant) -> [f32; 4] {
        let Some(([x, y], t, seed)) = self.deploy_reveal(now) else {
            return [0.0; 4];
        };
        let u = (t / 0.39).clamp(0.0, 1.0);
        // Include diagonal tile corners and the outer antialias fringe.
        let radius = (sow_core::config::SPAWN_RADIUS as f32 + 2.7) * u * (2.0 - u);
        [x, y, radius, seed + 1.0]
    }

    pub(crate) fn deploy_plate_progress(&self, now: Instant) -> f32 {
        self.deploy_reveal(now)
            .map_or(1.0, |(_, t, _)| ((t - 0.14) / 0.32).clamp(0.0, 1.0))
    }
}

impl DeployFx {
    pub(super) fn active(&self) -> bool {
        self.current.is_some()
    }

    pub(super) fn shake(&self, now: Instant) -> [f32; 2] {
        let Some(d) = self.current else {
            return [0.0; 2];
        };
        let t = d.age(now) - d.fall;
        if !(0.0..0.12).contains(&t) {
            return [0.0; 2];
        }
        let amp = (2.6 + d.seed) * (1.0 - t / 0.12).powi(2);
        [amp * 0.42 * (t * 101.0).sin(), amp * (t * 88.0).cos()]
    }

    pub(super) fn pack(
        &mut self,
        p: &BlastPackParams<'_>,
        push: &mut impl FnMut(bool, BlastInstanceGpu),
    ) {
        if let Some((old, cut)) = self.tail {
            let cancelled = old.age(cut) < old.fall;
            let fade = 1.0
                - p.now.saturating_duration_since(cut).as_secs_f32()
                    / if cancelled { 0.10 } else { 0.22 };
            if p.reduced_motion || fade <= 0.0 || old.age(p.now) >= old.fall + 1.2 {
                self.tail = None;
            } else {
                old.pack(
                    p,
                    if cancelled {
                        old.age(cut)
                    } else {
                        old.age(p.now)
                    },
                    fade,
                    true,
                    push,
                );
            }
        }
        if let Some(d) = self.current {
            let age = d.age(p.now);
            if age >= if p.reduced_motion { 0.42 } else { d.fall + 1.2 } {
                self.current = None;
            } else {
                d.pack(p, age, 1.0, false, push);
            }
        }
    }
}

impl DropFx {
    fn pack(
        self,
        p: &BlastPackParams<'_>,
        age: f32,
        fade: f32,
        tail: bool,
        push: &mut impl FnMut(bool, BlastInstanceGpu),
    ) {
        let zoom = p.camera_zoom.max(0.0001);
        let radius = (10.0 * zoom).clamp(62.0, 118.0) * (0.94 + 0.12 * (self.seed * 7.0).fract());
        let [x, y] = p.world_to_screen(self.world);
        if x < -radius || x > p.screen_w + radius || y < -radius || y > p.screen_h + 4.0 * radius {
            return;
        }
        let t = age - self.fall;
        let mut inst = BlastInstanceGpu {
            world_pos: self.world,
            bound_radius: radius / zoom,
            inner_radius: 0.0,
            outer_radius: if p.reduced_motion { -1.0 } else { 0.0 },
            age_secs: age,
            expand_dur: self.fall,
            lifetime_secs: fade,
            kind: BLAST_KIND_DEPLOY_GROUND,
            seed: self.seed,
            lift: 0.0,
        };
        if !tail || t >= 0.0 {
            push(false, inst);
        }
        if p.reduced_motion {
            return;
        }
        if t < 0.16 {
            inst.kind = BLAST_KIND_DEPLOY_BEAM;
            push(true, inst);
        }
        if !tail && t < 0.12 {
            inst.kind = BLAST_KIND_DEPLOY_FIGURE;
            push(true, inst);
        }
        if (0.0..0.76).contains(&t) {
            let count = match p.graphics_quality {
                GraphicsQuality::Low => 6,
                GraphicsQuality::Medium => 10,
                _ => 16,
            };
            for i in 0..count {
                inst.inner_radius = i as f32 / count as f32;
                inst.outer_radius = i as f32 + 1.0;
                inst.kind = BLAST_KIND_DEPLOY_SHADOW;
                push(false, inst);
                inst.kind = BLAST_KIND_DEPLOY_ROCK;
                push(true, inst);
            }
        }
    }
}
