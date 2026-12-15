use crate::app::SowApp;
use crate::render::world::movers::world_to_tile;
use crate::{camera_zoom_lower_bound, camera_zoom_upper_bound};
use blade_graphics as gpu;

pub(crate) fn clamp_camera_offset(screen_size: f32, map_size: f32, offset: f32) -> f32 {
    if map_size <= screen_size {
        (screen_size - map_size) * 0.5
    } else {
        offset.clamp(screen_size - map_size, 0.0)
    }
}

impl SowApp {
    pub(crate) fn record_tutorial_zoom(&mut self, zoom_delta: f32) {
        if !self.ui.tutorial_active || !self.net.is_offline || zoom_delta.abs() < f32::EPSILON {
            return;
        }
        let count = if zoom_delta > 0.0 {
            &mut self.input.tutorial_zoom_in_events
        } else {
            &mut self.input.tutorial_zoom_out_events
        };
        *count = count.saturating_add(1);
    }

    pub(crate) fn record_tutorial_camera_drag(&mut self) {
        if self.ui.tutorial_active && self.ui.tutorial_camera_only && self.net.is_offline {
            self.input.tutorial_camera_drag_events =
                self.input.tutorial_camera_drag_events.saturating_add(1);
        }
    }

    pub(crate) fn record_tutorial_camera_key_pan(&mut self) {
        if self.ui.tutorial_active && self.ui.tutorial_camera_only && self.net.is_offline {
            self.input.tutorial_camera_key_pan_events =
                self.input.tutorial_camera_key_pan_events.saturating_add(1);
        }
    }

    pub(crate) fn sync_tabletop_view(&mut self, draw_world: bool) {
        let enabled = draw_world && self.ui.app.settings_state.terrain_relief;
        let projection = if enabled
            && let Some(renderer) = self.gfx.map_renderer.as_mut()
            && !renderer.loading_preview()
            && let Some(context) = self.gfx.render_ctx.as_ref()
        {
            Some(renderer.tabletop_projection(&context.context))
        } else {
            None
        };
        if self.input.tabletop.is_some() == projection.is_some() {
            self.input.tabletop = projection;
            return;
        }
        let center = [self.input.screen_w * 0.5, self.input.screen_h * 0.5];
        let world = self.input.screen_to_world(center);
        self.input.tabletop = projection;
        let [x, y] = self.input.project_board(world);
        self.input.camera_zoom = self.input.camera_zoom.max(self.zoom_floor());
        self.input.target_zoom = self.input.camera_zoom;
        self.input.camera_x = center[0] - x * self.input.camera_zoom;
        self.input.camera_y = center[1] - y * self.input.camera_zoom;
        self.clamp_camera_to_map();
        if let Some(shot) = self.input.camera_shot.as_mut() {
            shot.left_at = (
                self.input.camera_x,
                self.input.camera_y,
                self.input.camera_zoom,
            );
        }
    }

    pub(crate) fn mouse_to_tile(&self, x: f64, y: f64) -> Option<(i32, i32)> {
        let [world_x, world_y] = self.input.screen_to_world([x as f32, y as f32]);

        let (col, row) = world_to_tile(world_x, world_y);

        if col >= 0 && row >= 0 && col < self.sim.map_w as i32 && row < self.sim.map_h as i32 {
            Some((col, row))
        } else {
            None
        }
    }

    /// The tile under a desktop mouse and who owns it; `(u32::MAX, 0)` when there is none.
    pub(crate) fn hovered_tile_owner(&self) -> (u32, u16) {
        #[cfg(target_arch = "wasm32")]
        if !crate::web_canvas::supports_desktop_hover() {
            return (u32::MAX, 0);
        }
        if !matches!(self.input.hover_pointer, crate::app::HoverPointer::Mouse)
            || !self.input.camera_zoom.is_finite()
            || self.input.camera_zoom <= 0.0
        {
            return (u32::MAX, 0);
        }
        let Some((col, row)) = self.mouse_to_tile(self.input.last_mouse_x, self.input.last_mouse_y)
        else {
            return (u32::MAX, 0);
        };
        let idx = (row * self.sim.map_w as i32 + col) as usize;
        (idx as u32, self.drawn_tile_owner(idx))
    }

    /// Who the player is pointing at: the owner of the open map menu's tile, else of the
    /// hovered one. Zero for neutral ground, water or nothing.
    pub(crate) fn pointed_territory_owner(&self) -> u16 {
        match self.input.map_context_menu {
            Some(menu) => self.drawn_tile_owner(menu.tile_idx as usize),
            None => self.hovered_tile_owner().1,
        }
    }

    fn drawn_tile_owner(&self, idx: usize) -> u16 {
        self.gfx
            .map_renderer
            .as_ref()
            .and_then(|renderer| renderer.owners.get(idx).copied())
            .unwrap_or(0)
    }

    pub(crate) fn apply_graphics_quality_live(&mut self, old_sf: f32) {
        self.sync_tabletop_view(self.should_draw_world());
        #[cfg(target_arch = "wasm32")]
        {
            let (pw, ph) = crate::web_canvas::physical_viewport_size();
            let sf = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
            let dpr_changed = (sf - old_sf).abs() > 0.001;
            if dpr_changed {
                let ratio = sf / old_sf.max(0.01);
                self.input.camera_x *= ratio;
                self.input.camera_y *= ratio;
                self.input.camera_zoom *= ratio;
                self.input.target_zoom *= ratio;
            }
            if pw > 0
                && ph > 0
                && (pw != self.gfx.configured_physical.width
                    || ph != self.gfx.configured_physical.height
                    || dpr_changed)
            {
                self.apply_surface_resize(winit::dpi::PhysicalSize::new(pw, ph), true);
            }
            if let Some(win) = self.gfx.window.as_ref() {
                win.request_redraw();
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = old_sf;
    }

    pub(crate) fn graphics_textures_pending(&self) -> bool {
        let Some(mr) = self.gfx.map_renderer.as_ref() else {
            return false;
        };
        let quality = self.ui.app.settings_state.graphics_quality;
        (quality.surface_detail_enabled() && !mr.surface_detail_enabled())
            || (quality.capture_ramp_enabled() && !mr.capture_ramp_enabled())
    }

    pub(crate) fn apply_surface_resize(
        &mut self,
        physical_size: winit::dpi::PhysicalSize<u32>,
        force_reconfigure: bool,
    ) {
        if physical_size.width == 0 || physical_size.height == 0 {
            return;
        }
        // Bypass winit's initial 1.0 scale factor to avoid a zoom mismatch.
        let sf = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
        let vp = crate::viewport::Viewport {
            physical: physical_size,
            scale_factor: sf,
        };
        let needs_reconfigure = vp.wants_reconfigure(self) || force_reconfigure;

        if needs_reconfigure && let Some(render_ctx) = self.gfx.render_ctx.as_mut() {
            if let Some(sp) = self.gfx.prev_sync_point.take() {
                let _ = render_ctx.context.wait_for(&sp, !0);
            }
            if let Some(ref mut s) = self.gfx.surface {
                crate::web_canvas::set_canvas_backing_store_size(
                    physical_size.width,
                    physical_size.height,
                );
                render_ctx.context.reconfigure_surface(
                    s,
                    gpu::SurfaceConfig {
                        size: gpu::Extent {
                            width: physical_size.width,
                            height: physical_size.height,
                            depth: 1,
                        },
                        usage: gpu::TextureUsage::TARGET,
                        display_sync: gpu::DisplaySync::Tear,
                        color_space: gpu::ColorSpace::Linear,
                        ..Default::default()
                    },
                );
            }
        }

        if needs_reconfigure {
            self.gfx.configured_physical = physical_size;
        }

        let prev_world_center = (self.sim.map_w > 0
            && self.sim.map_h > 0
            && self.input.screen_w > 0.0
            && self.input.screen_h > 0.0
            && self.input.camera_zoom > 0.0)
            .then(|| {
                self.input
                    .screen_to_world([self.input.screen_w * 0.5, self.input.screen_h * 0.5])
            });

        crate::viewport::Viewport::from_configured(self, sf).sync_to_app(self);
        let (zmin, zmax) = self.camera_zoom_bounds();
        self.input.camera_zoom = self.input.camera_zoom.clamp(zmin, zmax);
        self.input.target_zoom = self.input.target_zoom.clamp(zmin, zmax);
        if let Some(center) = prev_world_center {
            let [bx, by] = self.input.project_board(center);
            self.input.camera_x = self.input.screen_w * 0.5 - bx * self.input.camera_zoom;
            self.input.camera_y = self.input.screen_h * 0.5 - by * self.input.camera_zoom;
        }
        self.clamp_camera_to_map();

        if needs_reconfigure && let Some(win) = self.gfx.window.as_ref() {
            win.request_redraw();
        }
    }
    /// Zoom floor: fit the full map in free mode, or keep it covering the viewport.
    pub(crate) fn zoom_floor(&self) -> f32 {
        if self.ui.app.settings_state.free_zoom_out {
            if self.sim.map_w == 0 || self.sim.map_h == 0 {
                return crate::CAMERA_MIN_ZOOM;
            }
            let fit_w = self.input.screen_w / self.sim.map_w as f32;
            let fit_h = self.input.screen_h / (self.sim.map_h as f32 * self.input.board_y_scale());
            // Leave breathing room around large maps and keep zoom math away from zero.
            return (fit_w.min(fit_h) * 0.9).clamp(0.01, crate::CAMERA_MIN_ZOOM);
        }
        camera_zoom_lower_bound(
            self.input.screen_w,
            self.input.screen_h / self.input.board_y_scale(),
            self.sim.map_w,
            self.sim.map_h,
        )
    }

    fn camera_zoom_bounds(&self) -> (f32, f32) {
        let min = self.zoom_floor();
        (
            min,
            camera_zoom_upper_bound(self.input.screen_w, self.input.screen_h).max(min),
        )
    }

    pub(crate) fn process_camera_zoom(&mut self, zoom_factor: f32, cx: f32, cy: f32) {
        let old_zoom = self.input.camera_zoom;
        let (zmin, zmax) = self.camera_zoom_bounds();
        self.input.camera_zoom *= zoom_factor;
        self.input.camera_zoom = self.input.camera_zoom.clamp(zmin, zmax);
        self.input.target_zoom = self.input.camera_zoom;
        let map_x = (cx - self.input.camera_x) / old_zoom;
        let map_y = (cy - self.input.camera_y) / old_zoom;
        self.input.camera_x = cx - map_x * self.input.camera_zoom;
        self.input.camera_y = cy - map_y * self.input.camera_zoom;
        self.clamp_camera_to_map();
        self.record_tutorial_zoom(zoom_factor - 1.0);
    }

    /// Keep the visible rect inside `[0,map_w]x[0,map_h]` so void is never shown,
    /// unless the free zoom-out setting is on (then only the zoom bounds apply).
    /// If the map is smaller than the viewport at current zoom, center it.
    /// All coords are physical px: `screen = world*zoom + camera`.
    /// Also enforces zoom in `[lower,upper]` so the map always covers the viewport.
    pub(crate) fn clamp_camera_to_map(&mut self) {
        if self.sim.map_w == 0 || self.sim.map_h == 0 {
            return;
        }
        let (zmin, zmax) = self.camera_zoom_bounds();
        self.input.camera_zoom = self.input.camera_zoom.clamp(zmin, zmax);
        self.input.target_zoom = self.input.target_zoom.clamp(zmin, zmax);
        let z = self.input.camera_zoom;
        let mw = self.sim.map_w as f32 * z;
        let mh = self.sim.map_h as f32 * z * self.input.board_y_scale();
        let sw = self.input.screen_w;
        let sh = self.input.screen_h;
        if self.ui.app.settings_state.free_zoom_out {
            // Once the whole map fits, recenter it without stealing the zoom anchor on the way out.
            if z <= zmin + 0.001 && self.input.target_zoom <= zmin + 0.001 {
                self.input.camera_x = (sw - mw) * 0.5;
                self.input.camera_y = (sh - mh) * 0.5;
            }
            return;
        }
        self.input.camera_x = clamp_camera_offset(sw, mw, self.input.camera_x);
        self.input.camera_y = clamp_camera_offset(sh, mh, self.input.camera_y);
    }
}
