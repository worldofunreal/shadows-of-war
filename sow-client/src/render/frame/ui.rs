use crate::ClientPhase;
use crate::app::SowApp;
use crate::input::surface::clamp_camera_offset;
use web_time::{Duration, Instant};

fn focus_camera_step(
    camera: (f32, f32),
    camera_zoom: f32,
    target_zoom: f32,
    focus: (f32, f32),
    screen: (f32, f32),
    map: (f32, f32),
    amount: f32,
) -> ((f32, f32), f32, (f32, f32)) {
    let zoom = camera_zoom + (target_zoom - camera_zoom) * amount;
    let target = (
        clamp_camera_offset(screen.0, map.0 * zoom, screen.0 * 0.5 - focus.0 * zoom),
        clamp_camera_offset(screen.1, map.1 * zoom, screen.1 * 0.5 - focus.1 * zoom),
    );
    let current_center = (
        (screen.0 * 0.5 - camera.0) / camera_zoom,
        (screen.1 * 0.5 - camera.1) / camera_zoom,
    );
    let target_center = (
        (screen.0 * 0.5 - target.0) / zoom,
        (screen.1 * 0.5 - target.1) / zoom,
    );
    let center = (
        current_center.0 + (target_center.0 - current_center.0) * amount,
        current_center.1 + (target_center.1 - current_center.1) * amount,
    );
    (
        (
            screen.0 * 0.5 - center.0 * zoom,
            screen.1 * 0.5 - center.1 * zoom,
        ),
        zoom,
        target,
    )
}

type CameraKey = ((f32, f32), f32);

/// Nuke follow zoom, in zoom floors: room to move the view without leaving the map.
const NUKE_FOLLOW_ZOOM: f32 = 2.2;

/// Unity's `SmoothDamp`: a critically damped spring from `current` to `target` that reaches it
/// in about `smooth_time` seconds, with a continuous velocity.
fn smooth_damp(current: f32, target: f32, velocity: &mut f32, smooth_time: f32, dt: f32) -> f32 {
    let omega = 2.0 / smooth_time.max(0.0001);
    let x = omega * dt;
    let decay = 1.0 / (1.0 + x + 0.48 * x * x + 0.235 * x * x * x);
    let change = current - target;
    let temp = (*velocity + omega * change) * dt;
    *velocity = (*velocity - omega * temp) * decay;
    target + (change + temp) * decay
}

/// Camera center and zoom at `progress` (0..1) through a shot. One ease in and out spans every
/// waypoint at an even pace, so the move never stops between legs.
fn camera_shot_frame(keys: &[CameraKey], progress: f32, screen: (f32, f32)) -> CameraKey {
    let view = screen.0.min(screen.1).max(1.0);
    // Leg length in screens panned plus zoom doublings, so pans and zooms share one pace.
    let legs: Vec<f32> = keys
        .windows(2)
        .map(|leg| {
            let ((a, za), (b, zb)) = (leg[0], leg[1]);
            (b.0 - a.0).hypot(b.1 - a.1) * za.min(zb) / view + (zb / za).ln().abs()
        })
        .collect();
    let total: f32 = legs.iter().sum();
    let t = progress.clamp(0.0, 1.0);
    let mut distance = t * t * t * (t * (t * 6.0 - 15.0) + 10.0) * total;
    for (leg, length) in keys.windows(2).zip(&legs) {
        if distance <= *length && *length > 0.0 {
            return camera_shot_leg(leg[0], leg[1], distance / length);
        }
        distance -= length;
    }
    keys[keys.len() - 1]
}

/// One leg of a shot. Zooming legs scale around their fixed point, so the frame grows or
/// shrinks as one piece instead of swinging the subject off screen mid-move.
fn camera_shot_leg((a, za): CameraKey, (b, zb): CameraKey, u: f32) -> CameraKey {
    let zoom = za * (zb / za).powf(u);
    if (zb / za).ln().abs() < 0.05 {
        return ((a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u), zoom);
    }
    let anchor = (
        (b.0 * zb - a.0 * za) / (zb - za),
        (b.1 * zb - a.1 * za) / (zb - za),
    );
    let scale = za / zoom;
    (
        (
            anchor.0 - (anchor.0 - a.0) * scale,
            anchor.1 - (anchor.1 - a.1) * scale,
        ),
        zoom,
    )
}

/// Player camera input ends a narration shot. Machinima moves are code-directed and never end that way.
fn machinima_move_taken_over(machinima: bool, player_moved_camera: bool) -> bool {
    !machinima && player_moved_camera
}

impl SowApp {
    /// Film `keys` after the current view over `seconds`; any player camera input ends the shot.
    pub(crate) fn start_camera_shot(
        &mut self,
        keys: Vec<CameraKey>,
        seconds: f32,
        machinima: bool,
    ) {
        let zoom = self.input.camera_zoom;
        let [world_x, world_y] = self
            .input
            .screen_to_world([self.input.screen_w * 0.5, self.input.screen_h * 0.5]);
        let current = ((world_x, world_y), zoom);
        self.input.has_snapped_camera_to_spawn = true;
        self.input.camera_focus_target = None;
        self.input.camera_focus_waiting_for_input_release = false;
        self.input.tutorial_camera_focus = false;
        self.input.touch_pan_residual = (0.0, 0.0);
        self.input.target_zoom = zoom;
        self.input.camera_shot = Some(crate::app::CameraShot {
            keys: std::iter::once(current).chain(keys).collect(),
            seconds,
            elapsed: 0.0,
            left_at: (self.input.camera_x, self.input.camera_y, zoom),
            machinima,
            follow: false,
        });
    }

    /// True while a code-directed camera move owns the view and player camera input is ignored.
    pub(crate) fn machinima_camera_active(&self) -> bool {
        self.input
            .camera_shot
            .as_ref()
            .is_some_and(|shot| shot.machinima)
    }

    /// True while a finite system camera move owns the view: camera input and map taps are
    /// ignored until it lands. Ship follow has no end, so it never locks.
    pub(crate) fn camera_input_locked(&self) -> bool {
        if self.machinima_camera_active() {
            return true;
        }
        if !(self.ui.tutorial_active && self.net.is_offline) {
            return false;
        }
        let glide = self.input.camera_focus_target.is_some()
            && (self.input.tutorial_camera_focus || self.input.home_camera_glide)
            && self.sim.tutorial_observation.guide_follow.is_none();
        glide
            || self
                .input
                .camera_shot
                .as_ref()
                .is_some_and(|shot| !shot.follow)
    }

    fn follow_tutorial_mover(&mut self, dt: f32) {
        let previous = self.sim.tutorial_observation.guide_follow.take();
        let focus = self.sim.tutorial_observation.guide_focus.as_str();
        let boat = focus == "navigation";
        let ship = boat || matches!(focus, "fleet" | "fleet_move");
        if !ship {
            self.sim.tutorial_observation.guide_rig = None;
        }
        let follow = if self.ui.tutorial_active && self.net.is_offline {
            crate::web_menu::tutorial_follow_point(self)
        } else {
            None
        };
        // Released only now: while our own target is set, the follow's zoom easing is not
        // mistaken for the player using the camera.
        if let Some((_, old)) = previous
            && self.input.camera_focus_target == Some(old)
        {
            self.input.camera_focus_target = None;
        }
        let Some((id, world)) = follow else {
            if let Some(rig) = self.sim.tutorial_observation.guide_rig.as_mut() {
                rig.tracking = false;
            }
            return;
        };
        let point = if ship {
            self.ship_follow_point(boat, id, world, dt)
        } else {
            // At the zoom floor the map edges pin the view, so a nuke can't be followed there.
            self.input.target_zoom = self
                .input
                .target_zoom
                .max(self.zoom_floor() * NUKE_FOLLOW_ZOOM);
            Some(world)
        };
        if let Some([x, y]) = point {
            self.input.camera_focus_target = Some((x, y));
            self.sim.tutorial_observation.guide_follow = Some((id, (x, y)));
        }
    }

    /// Cinemachine-style follow for a ship (warship or transport boat), which moves one tile per
    /// simulation tick: the camera chases a damped copy of its interpolated position plus a
    /// look-ahead along its heading, rests while that point stays inside a dead zone around the
    /// center, and eases in with a short shot when the ship is outside the frame. The first shot
    /// of a lesson also pulls the zoom out a little, relative to where the player had it.
    fn ship_follow_point(
        &mut self,
        boat: bool,
        id: u64,
        ship: [f32; 2],
        dt: f32,
    ) -> Option<[f32; 2]> {
        // Seconds for the damped subject to catch up with the ship.
        const SMOOTH_TIME: f32 = 0.35;
        // Look ahead where the ship will be this many seconds from now...
        const LOOK_AHEAD_SECONDS: f32 = 0.8;
        // ...but never further than this share of the shorter screen side.
        const LOOK_AHEAD_MAX: f32 = 0.16;
        // Half-size of the resting zone, as a share of the shorter screen side.
        const DEAD_ZONE: f32 = 0.07;
        // Beyond this share of each screen side from the center the ship is reframed by a shot.
        const HARD_ZONE: f32 = 0.38;
        // The lesson's one zoom-out: a small step from the current zoom, never a jump to a preset.
        const ZOOM_OUT: f32 = 0.85;
        // The zoom-out stops here so the ship stays readable; it never zooms in.
        const MIN_SHIP_ZOOM: f32 = 8.5;
        let observation = &mut self.sim.tutorial_observation;
        let previous = observation.guide_rig.filter(|rig| rig.boat == boat);
        let fresh = previous.is_none_or(|rig| rig.id != id || !rig.tracking);
        let mut rig = previous.unwrap_or(crate::app::GuideRig {
            boat,
            id,
            subject: ship,
            velocity: [0.0; 2],
            tracking: true,
            framed: false,
        });
        if fresh {
            rig = crate::app::GuideRig {
                id,
                subject: ship,
                velocity: [0.0; 2],
                tracking: true,
                ..rig
            };
        } else {
            for axis in 0..2 {
                rig.subject[axis] = smooth_damp(
                    rig.subject[axis],
                    ship[axis],
                    &mut rig.velocity[axis],
                    SMOOTH_TIME,
                    dt,
                );
            }
        }
        let (width, height) = (self.input.screen_w.max(1.0), self.input.screen_h.max(1.0));
        let short = width.min(height);
        let mut ahead = rig.velocity.map(|v| v * LOOK_AHEAD_SECONDS);
        let ahead_px = ahead[0].hypot(ahead[1]) * self.input.camera_zoom.max(0.01);
        if ahead_px > short * LOOK_AHEAD_MAX {
            let scale = short * LOOK_AHEAD_MAX / ahead_px;
            ahead = ahead.map(|v| v * scale);
        }
        let look = [rig.subject[0] + ahead[0], rig.subject[1] + ahead[1]];
        let [screen_x, screen_y] = self.input.world_to_screen(look);
        let (dx, dy) = (screen_x - width * 0.5, screen_y - height * 0.5);
        let lost = dx.abs() > width * HARD_ZONE || dy.abs() > height * HARD_ZONE;
        if !rig.framed || lost {
            let zoom = if rig.framed {
                self.input.target_zoom
            } else {
                let floor = self.zoom_floor();
                let ceiling = crate::camera_zoom_upper_bound(width, height).max(floor);
                let zoom = self.input.target_zoom;
                (zoom * ZOOM_OUT)
                    .max(MIN_SHIP_ZOOM.min(zoom))
                    .clamp(floor, ceiling)
            };
            let screens = (dx / width).hypot(dy / height);
            rig.framed = true;
            rig.tracking = false;
            self.sim.tutorial_observation.guide_rig = Some(rig);
            self.start_camera_shot(
                vec![((look[0], look[1]), zoom)],
                (0.9 + screens * 0.6).min(2.2),
                false,
            );
            if let Some(shot) = self.input.camera_shot.as_mut() {
                shot.follow = true;
            }
            return None;
        }
        self.sim.tutorial_observation.guide_rig = Some(rig);
        let dead = short * DEAD_ZONE;
        let (excess_x, excess_y) = (dx - dx.clamp(-dead, dead), dy - dy.clamp(-dead, dead));
        if excess_x == 0.0 && excess_y == 0.0 {
            return None;
        }
        Some(
            self.input
                .screen_to_world([width * 0.5 + excess_x, height * 0.5 + excess_y]),
        )
    }

    pub(super) fn advance_camera(&mut self, dt: f32) {
        if self.ui.app.phase == ClientPhase::Playing && !self.input.input_focused {
            let dx = self.input.key_pan_left as i32 as f32 - self.input.key_pan_right as i32 as f32;
            let dy = self.input.key_pan_up as i32 as f32 - self.input.key_pan_down as i32 as f32;
            if (dx != 0.0 || dy != 0.0) && !self.camera_input_locked() {
                let pan = 1000.0 * dt;
                self.input.camera_x += dx * pan;
                self.input.camera_y += dy * pan;
                self.clamp_camera_to_map();
            }
        }
        self.follow_tutorial_mover(dt);
        // A held finger or button takes the camera only when no system move owns it.
        let pointer_gesture_active =
            !self.camera_input_locked() && self.input.is_pointer_gesture_active();
        if let Some(mut shot) = self.input.camera_shot.take() {
            let (x, y, zoom) = shot.left_at;
            let player_moved_camera = self.input.camera_focus_target.is_some()
                || pointer_gesture_active
                || self.input.camera_x != x
                || self.input.camera_y != y
                || self.input.camera_zoom != zoom
                || self.input.target_zoom != zoom;
            let taken_over = machinima_move_taken_over(shot.machinima, player_moved_camera);
            if !taken_over {
                shot.elapsed += dt;
                let progress = shot.elapsed / shot.seconds;
                let screen = (self.input.screen_w, self.input.screen_h);
                let (center, zoom) = camera_shot_frame(&shot.keys, progress, screen);
                let [board_x, board_y] = self.input.project_board([center.0, center.1]);
                self.input.camera_zoom = zoom;
                self.input.target_zoom = zoom;
                self.input.camera_x = screen.0 * 0.5 - board_x * zoom;
                self.input.camera_y = screen.1 * 0.5 - board_y * zoom;
                self.clamp_camera_to_map();
                if progress < 1.0 {
                    shot.left_at = (
                        self.input.camera_x,
                        self.input.camera_y,
                        self.input.camera_zoom,
                    );
                    self.input.camera_shot = Some(shot);
                }
                return;
            }
        }
        if self.ui.app.hud_state.building_placement.is_some() {
            let (remaining_x, remaining_y) = self.input.touch_pan_residual;
            if remaining_x.abs() > 0.01 || remaining_y.abs() > 0.01 {
                let amount = (1.0 - f32::exp(-8.0 * dt)).clamp(0.0, 1.0);
                let (step_x, step_y) = (remaining_x * amount, remaining_y * amount);
                let (before_x, before_y) = (self.input.camera_x, self.input.camera_y);
                self.input.camera_x += step_x;
                self.input.camera_y += step_y;
                self.clamp_camera_to_map();
                self.input.touch_pan_residual = (
                    if (self.input.camera_x - before_x - step_x).abs() > 0.01 {
                        0.0
                    } else {
                        remaining_x - step_x
                    },
                    if (self.input.camera_y - before_y - step_y).abs() > 0.01 {
                        0.0
                    } else {
                        remaining_y - step_y
                    },
                );
            } else {
                self.input.touch_pan_residual = (0.0, 0.0);
            }
        } else {
            self.input.touch_pan_residual = (0.0, 0.0);
        }
        if self.input.camera_focus_target.is_none() {
            self.input.home_camera_glide = false;
        }
        let is_building_drag = self.input.building_drag.is_some();
        if pointer_gesture_active
            && !self.input.camera_focus_waiting_for_input_release
            && !is_building_drag
        {
            self.input.camera_focus_target = None;
            self.input.tutorial_camera_focus = false;
        }
        if (!pointer_gesture_active || is_building_drag)
            && let Some((world_x, world_y)) = self.input.camera_focus_target
        {
            self.input.camera_focus_waiting_for_input_release = false;
            let rate = if self.input.home_camera_glide {
                12.0
            } else if self.ui.tutorial_active && self.net.is_offline {
                4.5
            } else if self.ui.app.hud_state.building_placement.is_some()
                && crate::web_canvas::has_mobile_pointer()
            {
                5.5
            } else {
                12.0
            };
            let [board_x, board_y] = self.input.project_board([world_x, world_y]);
            // Same map size as `clamp_camera_to_map`, or a glide at an edge never arrives.
            let board = (
                self.sim.map_w as f32,
                self.sim.map_h as f32 * self.input.board_y_scale(),
            );
            let lerp = (1.0 - f32::exp(-rate * dt)).clamp(0.0, 1.0);
            let (camera, zoom, target) = focus_camera_step(
                (self.input.camera_x, self.input.camera_y),
                self.input.camera_zoom,
                self.input.target_zoom,
                (board_x, board_y),
                (self.input.screen_w, self.input.screen_h),
                board,
                lerp,
            );
            self.input.camera_x = camera.0;
            self.input.camera_y = camera.1;
            self.input.camera_zoom = zoom;
            self.clamp_camera_to_map();
            let target_x = target.0;
            let target_y = target.1;
            if (target_x - self.input.camera_x).abs() < 0.5
                && (target_y - self.input.camera_y).abs() < 0.5
                && (self.input.target_zoom - self.input.camera_zoom).abs() < 0.001
            {
                let (camera, zoom, _) = focus_camera_step(
                    (self.input.camera_x, self.input.camera_y),
                    self.input.camera_zoom,
                    self.input.target_zoom,
                    (board_x, board_y),
                    (self.input.screen_w, self.input.screen_h),
                    board,
                    1.0,
                );
                self.input.camera_zoom = zoom;
                self.input.camera_x = camera.0;
                self.input.camera_y = camera.1;
                self.clamp_camera_to_map();
                self.input.camera_focus_target = None;
                self.input.camera_focus_waiting_for_input_release = false;
                if self.input.tutorial_camera_focus {
                    self.input.tutorial_camera_focus = false;
                    self.input.has_snapped_camera_to_spawn = true;
                }
            }
        } else {
            let diff = self.input.target_zoom - self.input.camera_zoom;
            if diff.abs() > 0.0001 {
                let lerp = (1.0 - f32::exp(-12.0 * dt)).clamp(0.0, 1.0);
                let cx = self.input.last_mouse_x as f32;
                let cy = self.input.last_mouse_y as f32;
                let old_zoom = self.input.camera_zoom;
                self.input.camera_zoom += diff * lerp;
                let map_x = (cx - self.input.camera_x) / old_zoom;
                let map_y = (cy - self.input.camera_y) / old_zoom;
                self.input.camera_x = cx - map_x * self.input.camera_zoom;
                self.input.camera_y = cy - map_y * self.input.camera_zoom;
                self.clamp_camera_to_map();
            }
        }
    }

    pub(crate) fn start_endgame_home(
        &mut self,
        snapshot: &sow_core::protocol::SimSnapshot,
        player_id: u16,
    ) {
        let home = [Some(snapshot), self.sim.current_snapshot.as_ref()]
            .into_iter()
            .flatten()
            .find_map(|snapshot| {
                snapshot
                    .players
                    .iter()
                    .find(|player| player.id == player_id && player.alive && player.tile_count > 0)
            })
            .map(|player| (player.centroid_x, player.centroid_y));
        let home = self
            .ui
            .nameplates
            .anchor_for(player_id)
            .map(|[x, y]| (x, y))
            .or(home)
            .or_else(|| {
                self.sim
                    .latest_local_spawn
                    .map(|(_, x, y)| (x as f32 + 0.5, y as f32 + 0.5))
            });
        let Some(home) = home else { return };
        self.start_camera_shot(
            vec![(home, 10.0)],
            crate::app::ENDGAME_REVEAL_DELAY_SECS,
            true,
        );
        if self.ui.app.settings_state.reduced_motion {
            self.advance_camera(crate::app::ENDGAME_REVEAL_DELAY_SECS);
        }
    }

    pub(super) fn advance_endgame_sequence(&mut self, now: Instant) {
        if self.ui.is_spectating {
            self.ui.endgame_sequence = None;
            return;
        }
        let Some(seq) = self.ui.endgame_sequence.as_mut() else {
            return;
        };
        if seq.revealed {
            return;
        }
        if now.duration_since(seq.started_at).as_secs_f32() >= crate::app::ENDGAME_REVEAL_DELAY_SECS
        {
            seq.revealed = true;
            let won = seq.won;
            let placement = seq.placement;
            let ffa_placement_mode = seq.ffa_placement_mode;
            if !self.sim.config.tutorial && self.machinima_camera_active() {
                self.advance_camera(crate::app::ENDGAME_REVEAL_DELAY_SECS);
            }
            if ffa_placement_mode {
                self.sfx.play_ffa_placement(if won { 1 } else { placement });
            } else {
                self.sfx.play_result(won);
            }
            self.sfx.flush_frame();
            if won {
                self.ui
                    .trigger_viewport_alert(crate::app::ViewportAlertKind::Victory);
            } else if !ffa_placement_mode {
                self.ui
                    .trigger_viewport_alert(crate::app::ViewportAlertKind::Defeat);
            }
        }
    }

    pub(super) fn render_frame_ui_and_present(
        &mut self,
        sf: f32,
        frame: blade_graphics::Frame,
        dt: f32,
    ) {
        self.ui.app.splash_state.frames_drawn =
            self.ui.app.splash_state.frames_drawn.saturating_add(1);
        let now = Instant::now();
        self.ui.app.main_menu_state.wait_timer_secs =
            (self.ui.app.main_menu_state.wait_timer_secs - dt).max(0.0);
        if !self.sim.paused
            && let Some(timer) = &mut self.ui.app.hud_state.spawn_timer_secs
        {
            *timer = (*timer - dt).max(0.0);
        }
        if let Some(sync) = &mut self.ui.app.hud_state.sync_state {
            sync.time_remaining = (sync.time_remaining - dt).max(0.0);
        }
        if self.ui.app.phase == ClientPhase::Playing {
            self.sync_hud_player_state();
        }

        let placement_can_confirm = self.building_placement_can_confirm();
        // Also true behind the hero draft, so the first pass over names and faces is paid there.
        let draw_overlays = self.should_draw_world();
        let mut foreground_text_start = None;
        if let Some(text) = &mut self.gfx.text_renderer {
            text.begin_frame();
            text.set_time(if self.ui.app.settings_state.reduced_motion {
                0.0
            } else {
                crate::render::world::movers::trail_clock()
            });
            if let Some(render_ctx) = &self.gfx.render_ctx {
                self.gfx.avatars.sync_atlas(text, &render_ctx.context);
            }
            // Ground art (roads, junctions) shades with the terrain's relief light.
            if let Some(mr) = &mut self.gfx.map_renderer {
                if let Some(render_ctx) = &mut self.gfx.render_ctx {
                    mr.upload_relief(&mut render_ctx.command_encoder);
                }
                let (base, gain, relief_on) = crate::theme::dev_config::DevConfig::with(|dev| {
                    (
                        sow_render::shader_params::number_value(
                            &dev.shader_params,
                            "land.relief_base",
                        ),
                        sow_render::shader_params::number_value(
                            &dev.shader_params,
                            "land.relief_gain",
                        ),
                        sow_render::shader_params::number_value(
                            &dev.shader_params,
                            "lighting.relief.enabled",
                        ) > 0.5,
                    )
                });
                text.set_terrain_view(
                    mr.terrain_view,
                    mr.relief_view(),
                    [mr.width as f32, mr.height as f32],
                    [base, gain],
                    self.input.tabletop.is_some() && relief_on,
                );
            }
            if draw_overlays {
                let overlays_started_at = crate::diag::startup_perf_timer();
                foreground_text_start = crate::render::world::render_overlays(
                    text,
                    &self.gfx.avatars,
                    &self.sim,
                    &mut self.ui,
                    &self.input,
                    sf,
                    now,
                    self.time.interp.linear_alpha(now),
                    placement_can_confirm,
                );
                if let Some(started_at) = overlays_started_at {
                    crate::diag::record_startup_perf(
                        crate::diag::StartupMetric::WorldOverlays,
                        started_at,
                    );
                }
            }
        }
        let menu_publish_started_at = crate::diag::startup_perf_timer();
        if self.ui.app.phase == ClientPhase::Playing {
            crate::web_menu::publish_state(self);
            crate::web_menu::publish_diagnostics(self);
            crate::web_menu::publish_hover_card(self);
            crate::web_menu::publish_world_anchors(self);
            crate::web_menu::publish_leaderboard(self);
            crate::web_menu::publish_tutorial_pointer(self);
        }
        if let Some(started_at) = menu_publish_started_at {
            crate::diag::record_startup_perf(crate::diag::StartupMetric::MenuPublish, started_at);
        }

        let Some(mut render_ctx) = self.gfx.render_ctx.take() else {
            return;
        };
        let deferred_nuke_trails = self
            .gfx
            .mover_renderer
            .as_ref()
            .is_some_and(crate::render::gpu::MoverRenderer::has_deferred_nukes);
        let mut nuke_trails_drawn = false;
        if let Some(text) = &mut self.gfx.text_renderer {
            let text_draw_started_at = crate::diag::startup_perf_timer();
            crate::theme::dev_config::DevConfig::with(|dev| {
                let screen_size = [self.input.screen_w, self.input.screen_h];
                if deferred_nuke_trails && let Some(foreground_start) = foreground_text_start {
                    let text_count = text.instance_count();
                    text.prepare_draw(&render_ctx.context);
                    text.draw_range(
                        &mut render_ctx.command_encoder,
                        frame.texture_view(),
                        screen_size,
                        &dev.shader_params,
                        0..foreground_start,
                    );
                    text.draw_range(
                        &mut render_ctx.command_encoder,
                        frame.texture_view(),
                        screen_size,
                        &dev.shader_params,
                        foreground_start..text_count,
                    );
                    // Nuke warheads + exhaust stay above the avatar/troop nameplate row.
                    if let Some(movers) = self.gfx.mover_renderer.as_ref() {
                        let globals = crate::render::gpu::MoverGlobals {
                            camera_pos: [self.input.camera_x, self.input.camera_y],
                            zoom: self.input.camera_zoom,
                            sprite_count: 0,
                            screen_size,
                            trail_count: 0,
                            time: crate::render::world::movers::trail_clock(),
                            shader_params: dev.shader_params,
                        };
                        movers.draw_deferred_nukes(
                            &mut render_ctx.command_encoder,
                            frame.texture_view(),
                            globals,
                        );
                        nuke_trails_drawn = true;
                    }
                } else {
                    text.draw(
                        &mut render_ctx.command_encoder,
                        frame.texture_view(),
                        screen_size,
                        &dev.shader_params,
                        &render_ctx.context,
                    );
                }
            });
            if let Some(started_at) = text_draw_started_at {
                crate::diag::record_startup_perf(crate::diag::StartupMetric::TextDraw, started_at);
            }
        }
        if deferred_nuke_trails && !nuke_trails_drawn {
            crate::theme::dev_config::DevConfig::with(|dev| {
                if let Some(movers) = self.gfx.mover_renderer.as_ref() {
                    let globals = crate::render::gpu::MoverGlobals {
                        camera_pos: [self.input.camera_x, self.input.camera_y],
                        zoom: self.input.camera_zoom,
                        sprite_count: 0,
                        screen_size: [self.input.screen_w, self.input.screen_h],
                        trail_count: 0,
                        time: crate::render::world::movers::trail_clock(),
                        shader_params: dev.shader_params,
                    };
                    movers.draw_deferred_nukes(
                        &mut render_ctx.command_encoder,
                        frame.texture_view(),
                        globals,
                    );
                }
            });
        }
        if crate::diag::perf_capture_enabled() {
            let map_stats = self
                .gfx
                .map_renderer
                .as_ref()
                .map_or_else(Default::default, |mr| mr.last_update_stats());
            let (text_instances, text_bytes) =
                self.gfx.text_renderer.as_ref().map_or((0, 0), |t| {
                    (
                        t.instance_count().min(u32::MAX as usize) as u32,
                        t.upload_bytes(),
                    )
                });
            let (mover_sprites, mover_trails, nuke_sprites, nuke_trails) =
                self.gfx.mover_renderer.as_ref().map_or((0, 0, 0, 0), |m| {
                    (
                        m.sprite_count(),
                        m.trail_count(),
                        m.nuke_sprite_count(),
                        m.nuke_trail_count(),
                    )
                });
            let (blast_ground, blast_air) = self
                .gfx
                .blast_renderer
                .as_ref()
                .map_or((0, 0), |b| (b.ground_count(), b.air_count()));
            let draw_passes = 1
                + u32::from(blast_ground > 0)
                + u32::from(blast_air > 0)
                + u32::from(mover_sprites > 0 || mover_trails > 0)
                + if deferred_nuke_trails && foreground_text_start.is_some() {
                    2
                } else if text_instances > 0 {
                    1
                } else {
                    0
                }
                + u32::from(deferred_nuke_trails);
            crate::diag::record_gpu_frame_stats(crate::diag::GpuFrameStats {
                text_instances,
                text_bytes,
                building_rendered: self
                    .ui
                    .building_render_cache
                    .rendered_count()
                    .min(u32::MAX as usize) as u32,
                mover_sprites,
                mover_trails,
                nuke_sprites,
                nuke_trails,
                blast_ground,
                blast_air,
                map_owner_chunks: map_stats.owner_chunks,
                map_clock_chunks: map_stats.clock_chunks,
                map_capture_chunks: map_stats.capture_chunks,
                map_full_upload: map_stats.full_upload,
                capture_ramps: map_stats.active_capture_ramps,
                draw_passes,
                camera_zoom: self.input.camera_zoom,
            });
        }
        render_ctx.command_encoder.present(frame);
        let submit_started_at = crate::diag::startup_perf_timer();
        let sync_point = render_ctx.context.submit(&mut render_ctx.command_encoder);
        if let Some(started_at) = submit_started_at {
            crate::diag::record_startup_perf(crate::diag::StartupMetric::GpuSubmit, started_at);
        }
        self.net.load_telemetry.mark_gpu_upload_submitted();
        self.gfx.prev_sync_point = Some(sync_point);
        self.gfx.render_ctx = Some(render_ctx);

        self.time.frame_count = self.time.frame_count.saturating_add(1);
        let metrics_now = Instant::now();
        if metrics_now.duration_since(self.time.last_fps_time) >= Duration::from_secs(1) {
            self.time.current_fps = self.time.frame_count;
            self.time.frame_count = 0;
            self.time.last_fps_time = metrics_now;
        }
    }
}
