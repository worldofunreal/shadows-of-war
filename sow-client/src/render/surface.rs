use crate::app::SowApp;
use crate::camera_zoom_upper_bound;

impl SowApp {
    pub fn check_surface(&mut self) {
        if !self.ensure_render_ctx() {
            return;
        }
        if self.gfx.surface.is_none()
            && let Some(ref win) = self.gfx.window
        {
            let (pw, ph) = crate::web_canvas::physical_viewport_size();
            let sz = winit::dpi::PhysicalSize::new(pw.max(1), ph.max(1));

            let Some(render_ctx) = self.gfx.render_ctx.take() else {
                return;
            };

            crate::web_canvas::set_canvas_backing_store_size(sz.width, sz.height);

            match render_ctx.create_surface(win, sz.width, sz.height) {
                Ok(s) => {
                    self.gfx.configured_physical = sz;
                    // winit's initial scale factor can be 1.0 on web; query the browser directly.
                    let sf = crate::web_canvas::device_pixel_ratio() as f32;

                    let vp = crate::viewport::Viewport::from_configured(self, sf);
                    vp.sync_to_app(self);
                    let zmin = self.zoom_floor();
                    let zmax =
                        camera_zoom_upper_bound(self.input.screen_w, self.input.screen_h).max(zmin);
                    self.input.camera_zoom = self.input.camera_zoom.clamp(zmin, zmax);
                    self.input.target_zoom = self.input.target_zoom.clamp(zmin, zmax);
                    self.clamp_camera_to_map();
                    let format = s.info().format;

                    if let Some(sp) = self.gfx.prev_sync_point.take() {
                        let _ = render_ctx.context.wait_for(&sp, !0);
                    }
                    if let Some(mut old_mr) = self.gfx.map_renderer.take() {
                        let old_terrain = old_mr.terrain.clone();
                        let terrain_bake = old_mr.terrain_bake_copy();
                        let loading_preview = old_mr.loading_preview();
                        let quality = self.ui.app.settings_state.graphics_quality;
                        let enable_capture_ramp =
                            old_mr.capture_ramp_enabled() || quality.capture_ramp_enabled();
                        let enable_surface_detail =
                            old_mr.surface_detail_enabled() || quality.surface_detail_enabled();
                        old_mr.destroy(&render_ctx);
                        let mut new_mr = crate::render::gpu::MapRenderer::new(
                            &render_ctx.context,
                            self.sim.map_w,
                            self.sim.map_h,
                            format,
                            &old_terrain,
                            terrain_bake,
                            enable_surface_detail,
                            old_mr.lower_midlands,
                            enable_capture_ramp,
                            old_mr.terrain_profile,
                        );
                        if self.ui.app.settings_state.terrain_relief && !loading_preview {
                            new_mr.tabletop_projection(&render_ctx.context);
                        } else {
                            new_mr.ensure_flat_pipeline(&render_ctx.context);
                        }
                        self.gfx.map_renderer = Some(new_mr);
                        self.gfx.needs_first_upload = true;
                    }
                    if let Some(mut old_blast) = self.gfx.blast_renderer.take() {
                        old_blast.destroy(&render_ctx);
                    }
                    self.gfx.blast_renderer = Some(crate::render::gpu::BlastRenderer::new(
                        &render_ctx.context,
                        format,
                    ));
                    if let Some(mut old_mover) = self.gfx.mover_renderer.take() {
                        old_mover.destroy(&render_ctx);
                    }
                    self.gfx.mover_renderer = Some(crate::render::gpu::MoverRenderer::new(
                        &render_ctx.context,
                        format,
                    ));
                    self.gfx.mover_atlas_uploaded = false;
                    if let Some(mut old_text) = self.gfx.text_renderer.take() {
                        old_text.destroy(&render_ctx);
                    }
                    // Without its atlases yet, the frame loop creates it once they arrive.
                    self.gfx.text_renderer = super::text_atlases::get().map(|atlases| {
                        crate::render::gpu::TextRenderer::new(&render_ctx.context, format, &atlases)
                    });
                    self.gfx.text_atlas_uploaded = false;
                    self.gfx.surface = Some(s);
                    self.gfx.render_ctx = Some(render_ctx);
                    log::info!("Successfully created surface on retry.");
                }
                Err(e) => {
                    self.gfx.render_ctx = Some(render_ctx);
                    log::warn!("Surface creation failed: {:?}", e);
                }
            }
        }
    }
}
