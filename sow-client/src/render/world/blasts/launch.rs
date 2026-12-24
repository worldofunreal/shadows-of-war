//! Hulls meeting the water: a finished Warship, and troop boats setting out and landing.
//! Score: docs/warship-launch-vfx.md.
use super::{BlastInstanceGpu, BlastPackParams, BlastScene, Instant};
use crate::ui::settings::GraphicsQuality;
use sow_render::{BLAST_KIND_LAUNCH_DROP, BLAST_KIND_LAUNCH_FOAM, BLAST_KIND_LAUNCH_SPLASH};

/// Launches alive at once; a fleet finishing together keeps the newest.
const MAX_LIVE: usize = 12;
const DROP_SECS: f32 = 0.62;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Splash {
    Warship,
    BoatOut,
    BoatIn,
}

/// One hull's numbers. Boats are a lighter take on the Warship's launch.
struct Score {
    /// Radius in tiles, held between these screen sizes.
    tiles: f32,
    px: [f32; 2],
    foam_secs: f32,
    splash_secs: f32,
    /// Height of the crown and the drops.
    height: f32,
    drops: [usize; 3],
}

impl Splash {
    fn score(self) -> &'static Score {
        match self {
            Self::Warship => &Score {
                tiles: 2.0,
                px: [46.0, 116.0],
                foam_secs: 1.7,
                splash_secs: 0.7,
                height: 1.0,
                drops: [6, 12, 20],
            },
            Self::BoatOut => &Score {
                tiles: 1.3,
                px: [32.0, 78.0],
                foam_secs: 1.1,
                splash_secs: 0.5,
                height: 0.7,
                drops: [3, 6, 10],
            },
            // Runs aground: wider and lower, the wave breaking on the beach.
            Self::BoatIn => &Score {
                tiles: 1.6,
                px: [38.0, 94.0],
                foam_secs: 1.4,
                splash_secs: 0.6,
                height: 0.8,
                drops: [4, 8, 14],
            },
        }
    }
}

/// Where a hull at `tile` meets the water: a shore tile leans towards the water around it.
pub(crate) fn waterline(map: &sow_core::map::GameMap, tile: u32) -> [f32; 2] {
    let width = map.width.max(1);
    let (x, y) = ((tile % width) as i32, (tile / width) as i32);
    let water = |x: i32, y: i32| {
        x >= 0
            && y >= 0
            && (x as u32) < map.width
            && (y as u32) < map.height
            && !map.terrain[(y as u32 * width + x as u32) as usize].is_land()
    };
    let center = [x as f32 + 0.5, y as f32 + 0.5];
    if water(x, y) {
        return center;
    }
    let (mut dx, mut dy) = (0.0f32, 0.0f32);
    for (nx, ny) in (-1..=1).flat_map(|ny| (-1..=1).map(move |nx| (nx, ny))) {
        if water(x + nx, y + ny) {
            dx += nx as f32;
            dy += ny as f32;
        }
    }
    let len = dx.hypot(dy);
    if len < 0.01 {
        return center;
    }
    [center[0] + dx / len * 0.8, center[1] + dy / len * 0.8]
}

struct Launch {
    splash: Splash,
    world: [f32; 2],
    start: Instant,
    seed: f32,
}

#[derive(Default)]
pub(super) struct LaunchFx {
    live: Vec<Launch>,
}

impl BlastScene {
    pub(crate) fn spawn_splash(&mut self, splash: Splash, world: [f32; 2], now: Instant) {
        let seed = self.alloc_seed();
        if self.launch.live.len() >= MAX_LIVE {
            self.launch.live.remove(0);
        }
        self.launch.live.push(Launch {
            splash,
            world,
            start: now,
            seed,
        });
    }
}

impl LaunchFx {
    pub(super) fn active(&self) -> bool {
        !self.live.is_empty()
    }

    pub(super) fn pack(
        &mut self,
        p: &BlastPackParams<'_>,
        push: &mut impl FnMut(bool, BlastInstanceGpu),
    ) {
        let age = |launch: &Launch| p.now.saturating_duration_since(launch.start).as_secs_f32();
        self.live
            .retain(|launch| !p.reduced_motion && age(launch) < launch.splash.score().foam_secs);
        let zoom = p.camera_zoom.max(0.0001);
        let tier = match p.graphics_quality {
            GraphicsQuality::Low => 0,
            GraphicsQuality::Medium => 1,
            GraphicsQuality::High => 2,
        };
        for launch in &self.live {
            let score = launch.splash.score();
            // Follows the ship, which never draws below its minimum size on screen.
            let radius = (score.tiles * zoom).clamp(score.px[0], score.px[1]);
            let [x, y] = p.world_to_screen(launch.world);
            if x < -radius
                || x > p.screen_w + radius
                || y < -radius
                || y > p.screen_h + 1.5 * radius
            {
                continue;
            }
            let age = age(launch);
            let foam = BlastInstanceGpu {
                world_pos: launch.world,
                bound_radius: radius / zoom,
                inner_radius: 0.0,
                outer_radius: score.height,
                age_secs: age,
                expand_dur: score.foam_secs,
                lifetime_secs: 1.0,
                kind: BLAST_KIND_LAUNCH_FOAM,
                seed: launch.seed,
                lift: 0.0,
            };
            push(false, foam);
            if age < score.splash_secs {
                for front in [false, true] {
                    push(
                        front,
                        BlastInstanceGpu {
                            kind: BLAST_KIND_LAUNCH_SPLASH,
                            inner_radius: f32::from(front),
                            expand_dur: score.splash_secs,
                            ..foam
                        },
                    );
                }
            }
            for i in 0..score.drops[tier] {
                let h = |k: f32| (launch.seed * 91.7 + i as f32 * 0.618_034 * k).fract();
                let life = DROP_SECS * (0.7 + 0.6 * h(3.0));
                let t = age - 0.05 * h(5.0);
                if !(0.0..life).contains(&t) {
                    continue;
                }
                push(
                    true,
                    BlastInstanceGpu {
                        kind: BLAST_KIND_LAUNCH_DROP,
                        inner_radius: std::f32::consts::TAU * h(1.0),
                        age_secs: t,
                        expand_dur: life,
                        // Reach in composition radii.
                        lifetime_secs: 0.4 + 0.5 * h(7.0),
                        seed: h(11.0),
                        ..foam
                    },
                );
            }
        }
    }
}
