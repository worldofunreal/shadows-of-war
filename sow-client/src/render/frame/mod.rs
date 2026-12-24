use crate::app::SowApp;
use crate::render::gpu::MapGlobals;
use crate::render::world::blasts::launch::{Splash, waterline};
use blade_graphics as gpu;

mod skin_scene;
mod skin_preview;
mod ui;
pub(crate) use skin_preview::SkinPreview;

/// Frames the prewarmed match draws behind the hero draft before it goes idle.
const DRAFT_WARMUP_FRAMES: u32 = 180;

fn territory_blend_mode(
    player_type: sow_core::player::PlayerType,
    is_campaign_faction: bool,
    global_mode: f32,
    tribe_mode: f32,
) -> f32 {
    if player_type == sow_core::player::PlayerType::Bot && !is_campaign_faction {
        tribe_mode
    } else {
        global_mode
    }
}

/// Dev Tools zoom cutoffs are CSS px per tile; the map shader compares device px per tile.
fn map_shader_params(
    params: &[[f32; 4]; sow_render::shader_params::PARAM_CAPACITY],
    sf: f32,
    has_terrain_art: bool,
    has_terrain_tiles: bool,
    quality: crate::ui::settings::GraphicsQuality,
) -> [[f32; 4]; sow_render::shader_params::PARAM_CAPACITY] {
    let mut params = *params;
    if let Some(slot) = sow_render::shader_params::shader_slot("border.tribe_zoom_cutoff") {
        params[slot][0] *= sf.max(0.01);
    }
    if let Some(slot) = sow_render::shader_params::shader_slot("land.peten_canopy") {
        params[slot][0] = if has_terrain_art { 1.0 } else { 0.0 };
        params[slot][1] = if has_terrain_tiles { 1.0 } else { 0.0 };
    }
    if !quality.surface_detail_enabled()
        && let Some(slot) = sow_render::shader_params::shader_slot("relief.terrain.surface_detail")
    {
        params[slot][0] = 0.0;
    }
    if let Some(slot) = sow_render::shader_params::shader_slot("alliance.intensity") {
        params[slot][1] = sf.max(0.5);
    }
    if let Some(slot) = sow_render::shader_params::shader_slot("lighting.direction") {
        let dir = params[slot];
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if len > 0.0001 {
            params[slot][0] = dir[0] / len;
            params[slot][1] = dir[1] / len;
            params[slot][2] = dir[2] / len;
        } else {
            params[slot][0] = 0.0;
            params[slot][1] = 0.0;
            params[slot][2] = 1.0;
        }
    }
    params
}

fn pack_player_territory_color(rgb: [f32; 3], blend_mode: f32) -> u32 {
    // RGB uses the low 24 bits; the free high byte stores this owner's blend mode.
    let packed_rgb = rgb.iter().enumerate().fold(0u32, |packed, (i, channel)| {
        packed | ((((*channel).clamp(0.0, 1.0) * 255.0).round() as u32) << (i * 8))
    });
    packed_rgb | ((blend_mode.round().clamp(0.0, 3.0) as u32) << 24)
}

impl SowApp {
    pub fn render_frame(&mut self, _event_loop: &dyn winit::event_loop::ActiveEventLoop) {
        // Behind the opaque hero draft the match only needs to warm up. Leave the GPU to the cards.
        if self.intro_draft_prewarm.is_some()
            && self.ui.app.splash_state.done
            && self.ui.app.splash_state.frames_drawn >= DRAFT_WARMUP_FRAMES
        {
            return;
        }

        #[cfg(target_arch = "wasm32")]
        if crate::asset_config::AssetConfig::js_global_bool("SOW_TUTORIAL_RENDERER_UPGRADE_READY")
            && let (Some(renderer), Some(render_ctx)) =
                (self.gfx.map_renderer.as_mut(), self.gfx.render_ctx.as_ref())
        {
            renderer.finish_loading_preview(
                &render_ctx.context,
                self.ui.app.settings_state.terrain_relief,
            );
        }

        #[cfg(target_arch = "wasm32")]
        if let Some(win) = self.gfx.window.as_ref() {
            crate::viewport::sync_wasm_window(self, win.as_ref());
        }

        let wanted = self
            .gfx
            .window
            .as_ref()
            .map(|w| crate::viewport::Viewport::measure(w.as_ref()));

        if let Some(ref vp) = wanted
            && vp.wants_reconfigure(self)
        {
            self.apply_surface_resize(vp.physical, false);
        }

        let draw_world = self.should_draw_world();
        self.sync_tabletop_view(draw_world);
        let spatial_audio = self.spatial_audio_ctx();

        if let Some(win) = self.gfx.window.as_ref() {
            win.pre_present_notify();
        }
        let acquire_started_at = crate::diag::startup_perf_timer();
        let acquired = self.gfx.surface.as_mut().map(|s| s.acquire_frame());
        if let Some(started_at) = acquire_started_at {
            crate::diag::record_startup_perf(
                crate::diag::StartupMetric::SurfaceAcquire,
                started_at,
            );
        }
        let Some(frame) = acquired else {
            return;
        };

        let configured = self.gfx.configured_physical;
        let window_ahead = wanted.as_ref().is_some_and(|vp| {
            vp.physical.width != configured.width || vp.physical.height != configured.height
        });
        if window_ahead {
            if let Some(vp) = wanted {
                self.apply_surface_resize(vp.physical, false);
            }
            if let Some(win) = self.gfx.window.as_ref() {
                win.request_redraw();
            }
            return;
        }

        if let Some(mover_renderer) = self.gfx.mover_renderer.as_mut() {
            mover_renderer.begin_frame();
        }
        if let Some(blast_renderer) = self.gfx.blast_renderer.as_mut() {
            blast_renderer.begin_frame();
        }

        let sf = wanted.as_ref().map(|v| v.scale_factor).unwrap_or(1.0);
        crate::viewport::Viewport::from_configured(self, sf).sync_to_app(self);

        if self.skin_preview_shown() {
            self.draw_skin_preview(frame, sf);
            return;
        }

        // Camera, map grid, world sprites and DOM anchors use one frame transform.
        let now = web_time::Instant::now();
        let dt = now
            .duration_since(self.time.last_frame_time)
            .as_secs_f32()
            .min(0.1);
        self.time.last_frame_time = now;
        self.advance_camera(dt);
        if self.ui.app.phase == crate::ClientPhase::Playing {
            self.advance_endgame_sequence(now);
        }

        if self
            .ui
            .app
            .hud_state
            .building_placement
            .is_some_and(|p| !p.pending)
            && let Some(engine) = self.sim.engine.as_mut()
        {
            // The preview renderer reads the grid immutably.
            engine.refresh_building_grid();
        }

        // Asked here: the surface borrow below keeps `self` from being read as a whole.
        let pointed = Some(self.pointed_territory_owner()).filter(|id| *id > 0);

        if let Some(ref mut s) = self.gfx.surface {
            let mut render_ctx = match self.gfx.render_ctx.take() {
                Some(ctx) => ctx,
                None => return,
            };

            if let Some(sp) = self.gfx.prev_sync_point.take() {
                let wait_started_at = crate::diag::startup_perf_timer();
                let _ = render_ctx.context.wait_for(&sp, !0);
                if let Some(started_at) = wait_started_at {
                    crate::diag::record_startup_perf(
                        crate::diag::StartupMetric::GpuWait,
                        started_at,
                    );
                }
            }

            render_ctx.command_encoder.start();
            render_ctx.command_encoder.init_texture(frame.texture());

            let world_render_started_at = if draw_world {
                crate::diag::startup_perf_timer()
            } else {
                None
            };
            let orig_camera = (self.input.camera_x, self.input.camera_y);
            let mut map_drawn = false;
            if self.gfx.map_renderer.is_some() {
                // Upload map state on first frame or after each tick (runs during splash for loader step 2).
                if self.gfx.needs_first_upload {
                    if let Some(ref mr) = self.gfx.map_renderer {
                        render_ctx.command_encoder.init_texture(mr.terrain_texture);
                        render_ctx.command_encoder.init_texture(mr.owner_texture);
                        if !self.gfx.text_atlas_uploaded
                            && let Some(ref tr) = self.gfx.text_renderer
                        {
                            tr.init_textures(&mut render_ctx.command_encoder);
                            tr.upload_atlas(&mut render_ctx.command_encoder, &render_ctx.context);
                            self.gfx.text_atlas_uploaded = true;
                        }
                        if !self.gfx.mover_atlas_uploaded
                            && let Some(ref mover) = self.gfx.mover_renderer
                        {
                            mover
                                .upload_atlas(&mut render_ctx.command_encoder, &render_ctx.context);
                            self.gfx.mover_atlas_uploaded = true;
                        }
                        self.gfx.needs_first_upload = false;
                        mr.upload_terrain(&mut render_ctx.command_encoder);
                    }
                }

                // The avatar atlas lives in the text renderer, and the match loader waits for the first
                // faces, so the renderer is made as soon as its atlases arrive, during the splash too.
                if self.gfx.text_renderer.is_none()
                    && let Some(atlases) = crate::render::text_atlases::get()
                {
                    let surface_format = s.info().format;
                    let tr = crate::render::gpu::TextRenderer::new(
                        &render_ctx.context,
                        surface_format,
                        &atlases,
                    );
                    tr.init_textures(&mut render_ctx.command_encoder);
                    tr.upload_atlas(&mut render_ctx.command_encoder, &render_ctx.context);
                    self.gfx.text_renderer = Some(tr);
                    self.gfx.text_atlas_uploaded = true;
                }

                #[cfg(target_arch = "wasm32")]
                if let Some(text) = self.gfx.text_renderer.as_mut() {
                    text.poll_pipeline(&render_ctx.context);
                }

                if draw_world {
                    let current_time = web_time::Instant::now();
                    if let Some(snap) = &self.sim.current_snapshot
                        && self.ui.last_projectile_snapshot_tick != Some(snap.tick)
                    {
                        use sow_core::game::ProjectileKind::Nuke;
                        let effects =
                            crate::theme::dev_config::DevConfig::with(|dev| dev.vfx_blasts);
                        let width = self.sim.map_w.max(1);
                        let elapsed_ticks = self
                            .ui
                            .last_projectile_snapshot_tick
                            .map_or(1, |tick| snap.tick.saturating_sub(tick).max(1));
                        self.ui.current_projectiles.clear();
                        for p in &snap.projectiles {
                            let Nuke { level } = p.kind else { continue };
                            let new = self.ui.last_projectiles.remove(&p.id).is_none();
                            if new
                                && level != 4
                                && (p.path_cursor as u64)
                                    <= u64::from(p.steps_per_tick).saturating_mul(elapsed_ticks)
                            {
                                if effects {
                                    self.ui.blast_scene.spawn_staging(
                                        p.src_tile,
                                        width,
                                        p.owner_id,
                                        false,
                                        current_time,
                                    );
                                }
                                let (x, y) =
                                    crate::render::world::movers::tile_to_world(p.src_tile, width);
                                let [px, py] = self.input.project_board([x, y]);
                                self.sfx.play_nuke_launch(
                                    current_time,
                                    level,
                                    spatial_audio.params(px, py),
                                );
                            }
                            self.ui
                                .current_projectiles
                                .insert(p.id, crate::app::TrackedProjectile::from_snapshot(p));
                        }
                        let impacts: std::collections::HashSet<_> = snap
                            .nuke_alerts
                            .iter()
                            .map(|a| (a.owner_id, a.tile_x, a.tile_y))
                            .collect();
                        for (&nuke_id, prev) in &self.ui.last_projectiles {
                            let Nuke { level } = prev.kind else { continue };
                            if level == 3 {
                                let split_world = self
                                    .ui
                                    .mover_scene
                                    .mirv_split_world(prev.owner_id, prev.split_tile);
                                if effects {
                                    self.ui.blast_scene.spawn_staging_world(
                                        split_world,
                                        prev.split_tile,
                                        prev.owner_id,
                                        true,
                                        current_time,
                                    );
                                }
                                let [px, py] = self.input.project_board(split_world);
                                self.sfx
                                    .play_mirv_split(current_time, spatial_audio.params(px, py));
                                continue;
                            }
                            let x = prev.dst_tile % width;
                            let y = prev.dst_tile / width;
                            let could_have_arrived = prev.path_cursor.saturating_add(
                                (prev.steps_per_tick as usize)
                                    .saturating_mul(elapsed_ticks as usize),
                            ) >= prev.path_len;
                            if impacts.contains(&(prev.owner_id, x, y))
                                || (elapsed_ticks > 1 && could_have_arrived)
                            {
                                let [px, py] =
                                    self.input.project_board([x as f32 + 0.5, y as f32 + 0.5]);
                                self.sfx.play_nuke_impact(
                                    current_time,
                                    level,
                                    spatial_audio.params(px, py),
                                );
                            } else {
                                // The mover scene still holds the previous tick, where the
                                // interceptor was aimed at the drawn (arcing) nuke.
                                let point = self.ui.mover_scene.intercept_point(nuke_id);
                                let world = point.map_or_else(
                                    || {
                                        let (x, y) = crate::render::world::movers::tile_to_world(
                                            prev.current_tile,
                                            width,
                                        );
                                        [x, y]
                                    },
                                    |point| point.world,
                                );
                                let bomb =
                                    crate::render::world::blasts::NukeBomb::from_level(level);
                                if effects {
                                    use crate::render::world::blasts::sam_battery_tier;
                                    let tier = point
                                        .and_then(|point| point.battery)
                                        .map_or(3, |tile| sam_battery_tier(&snap.buildings, tile));
                                    self.ui.blast_scene.spawn_sam_airburst(
                                        world,
                                        point.and_then(|point| point.height),
                                        prev.current_tile,
                                        bomb,
                                        tier,
                                        current_time,
                                    );
                                }
                                let [px, py] = self.input.project_board(world);
                                self.sfx.play_sam_intercept(
                                    current_time,
                                    bomb.index(),
                                    spatial_audio.params(px, py),
                                );
                            }
                        }
                        std::mem::swap(
                            &mut self.ui.current_projectiles,
                            &mut self.ui.last_projectiles,
                        );
                        self.ui.last_projectile_snapshot_tick = Some(snap.tick);
                        self.sfx.flush_frame();
                    }

                    crate::theme::dev_config::DevConfig::with(|dev| {
                        let border_thickness = dev.thickness;
                        let border_darkness = dev.darkness;
                        let shore_thickness = dev.shore_thickness;
                        let shore_darkness = dev.shore_darkness;
                        let territory_opacity = dev.territory_opacity;
                        let blend_mode = dev.blend_mode;
                        let tribe_blend_mode = dev.tribe_blend_mode;
                        let conquest_duration = dev.conquest_duration;
                        let current_time = web_time::Instant::now();
                        let preview_duration = self.ui.dev_vfx_preview.duration(dev);
                        let preview_phase = self
                            .ui
                            .dev_vfx_preview
                            .advance(current_time, preview_duration);
                        let preview_effect = if self.ui.dev_vfx_preview.active {
                            self.ui.dev_vfx_preview.target
                        } else {
                            0
                        };
                        let preview_time = preview_phase * preview_duration.max(0.0);
                        let preview_player_id = self.sim.my_player_id.unwrap_or(0);

                        let my_id = self.sim.my_player_id.unwrap_or(0);
                        thread_local! {
                            static LAST_FOG_OF_WAR_TOGGLE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
                        }
                        let mut force_fog_upload = self.sim.force_fog_upload;
                        self.sim.force_fog_upload = false;
                        let toggle_changed = LAST_FOG_OF_WAR_TOGGLE.with(|cell| {
                            let prev = cell.get();
                            if prev != Some(dev.fog_of_war) {
                                cell.set(Some(dev.fog_of_war));
                                true
                            } else {
                                false
                            }
                        });
                        if toggle_changed {
                            force_fog_upload = true;
                        }
                        // A snapshot only contains ownership deltas since the previous snapshot.
                        // A fresh renderer (including after surface recreation) needs the complete
                        // board before visibility and frontier packing, even if those deltas are gone.
                        if let Some(mr) = self.gfx.map_renderer.as_mut()
                            && mr.last_update.is_none()
                            && let Some(engine) = self.sim.engine.as_ref()
                            && (mr.width, mr.height)
                                == (engine.state.map.width, engine.state.map.height)
                        {
                            let states = engine.state.map.owner_states();
                            for (owner, &state) in mr.owners.iter_mut().zip(states) {
                                *owner = state & sow_core::map::GameMap::PLAYER_ID_MASK;
                            }
                            // These changes are already in the baseline, not new conquests.
                            if let Some(snap) = &mut self.sim.current_snapshot {
                                snap.dirty_tiles.clear();
                            }
                            self.sim.fog_dirty = true;
                            force_fog_upload = true;
                        }
                        if self.sim.fog_dirty || toggle_changed {
                            if let (Some(snap_ref), Some(mr_ref)) = (
                                self.sim.current_snapshot.as_ref(),
                                self.gfx.map_renderer.as_ref(),
                            ) {
                                let fog_started_at = crate::diag::startup_perf_timer();
                                crate::sim::visibility::compute_visibility(
                                    (self.sim.map_w, self.sim.map_h),
                                    my_id,
                                    mr_ref.owners.as_slice(),
                                    snap_ref,
                                    &mut self.sim.fog_explored,
                                    &mut self.sim.fog_visible,
                                    dev.fog_of_war,
                                );
                                if let Some(started_at) = fog_started_at {
                                    crate::diag::record_startup_perf(
                                        crate::diag::StartupMetric::FogVisibility,
                                        started_at,
                                    );
                                }
                                self.sim.fog_dirty = false;
                            }
                        }

                        let dirty = self
                            .sim
                            .current_snapshot
                            .as_ref()
                            .map(|s| s.dirty_tiles.as_slice())
                            .unwrap_or(&[]);

                        let quality = self.ui.app.settings_state.graphics_quality;
                        let map_update_started_at = crate::diag::startup_perf_timer();
                        if let Some(ref mut mr) = self.gfx.map_renderer {
                            mr.update(
                                &mut render_ctx.command_encoder,
                                &render_ctx.context,
                                dirty,
                                conquest_duration,
                                self.sim.config.tick_rate_ms / 1000.0,
                                my_id,
                                &self.sim.fog_visible,
                                force_fog_upload,
                                self.input.camera_zoom,
                                quality.capture_ramp_min_zoom(),
                            );
                        }
                        if let Some(started_at) = map_update_started_at {
                            crate::diag::record_map_update_perf(started_at, dirty.len());
                        }
                        if let Some(snap) = &mut self.sim.current_snapshot {
                            snap.dirty_tiles.clear();
                        }

                        let (snap_tick, player_count) = self
                            .sim
                            .current_snapshot
                            .as_ref()
                            .map(|s| (s.tick, s.players.len()))
                            .unwrap_or((u64::MAX, 0));
                        let palette_key = crate::app::PlayerPaletteCacheKey {
                            tick: snap_tick,
                            blend_mode_bits: blend_mode.to_bits(),
                            tribe_blend_mode_bits: tribe_blend_mode.to_bits(),
                            my_player_id: my_id,
                            player_count,
                        };
                        let cache_hit = self
                            .gfx
                            .player_palette_cache
                            .as_ref()
                            .is_some_and(|c| !c.dirty && c.key == palette_key);
                        if !cache_hit {
                            let default_player_color = pack_player_territory_color(
                                sow_core::player::TRIBE_TERRITORY_RGB,
                                blend_mode,
                            );
                            let cache = self.gfx.player_palette_cache.get_or_insert_with(|| {
                                crate::app::PlayerPaletteCache {
                                    key: palette_key,
                                    dirty: true,
                                    colors: Box::new(crate::render::gpu::PlayerColors {
                                        colors: [[default_player_color; 4];
                                            crate::render::gpu::PLAYER_COLOR_SLOTS / 4],
                                    }),
                                    skin_styles: Box::new(crate::render::gpu::PlayerSkinStyles {
                                        styles: [[0.0f32; 4]; 256],
                                    }),
                                }
                            });
                            cache.colors.colors.fill([default_player_color; 4]);
                            cache.skin_styles.styles.fill([0.0f32; 4]);
                            if let Some(snap) = &self.sim.current_snapshot {
                                for p in &snap.players {
                                    if (p.id as usize) < crate::render::gpu::PLAYER_COLOR_SLOTS {
                                        let rgb = sow_core::player::player_territory_rgb(
                                            p.player_type,
                                            p.team,
                                            p.color,
                                            p.is_campaign_faction,
                                        );
                                        let owner_blend_mode = territory_blend_mode(
                                            p.player_type,
                                            p.is_campaign_faction,
                                            blend_mode,
                                            tribe_blend_mode,
                                        );
                                        let packed =
                                            pack_player_territory_color(rgb, owner_blend_mode);
                                        let id = p.id as usize;
                                        cache.colors.colors[id / 4][id % 4] = packed;
                                    }
                                    if (p.id as usize) < cache.skin_styles.styles.len() {
                                        cache.skin_styles.styles[p.id as usize] =
                                            tile_effect_styles(
                                                p.skin_style,
                                                p.leader,
                                                p.empowered_attack,
                                                my_id != 0 && p.id == my_id,
                                            );
                                    }
                                }
                            }
                            cache.key = palette_key;
                            cache.dirty = false;
                        }
                        let palette_cache = self
                            .gfx
                            .player_palette_cache
                            .as_ref()
                            .expect("player_palette_cache populated");
                        let colors_struct = *palette_cache.colors;
                        let skin_styles_struct = *palette_cache.skin_styles;

                        let alliance_enabled = dev.value("vfx.alliance_celebration")[0] > 0.5;
                        let mut alliance_celebration_slots = [[0.0f32; 4]; 4];
                        let mut alliance_celebration_radii = [0.0f32; 4];
                        let snapshot = self.sim.current_snapshot.as_ref();
                        let mut slot = 0usize;
                        let alliance_duration = dev.value("alliance.duration")[0];
                        let reduced_sign = if self.ui.app.settings_state.reduced_motion {
                            -1.0f32
                        } else {
                            1.0f32
                        };
                        let pack_ally_radius = |tile_count: u32| {
                            ((tile_count as f32 / std::f32::consts::PI).sqrt() * 1.55)
                                .clamp(7.0, 260.0)
                                * reduced_sign
                        };
                        self.ui.alliance_celebrations.retain(|effect| {
                            let Some(age) = crate::app::alliance_celebration_age(
                                effect.start_time,
                                current_time,
                                alliance_duration,
                            ) else {
                                return false;
                            };
                            let Some(snapshot) = snapshot else {
                                return true;
                            };
                            if my_id != 0
                                && snapshot
                                    .players
                                    .iter()
                                    .find(|p| p.id == my_id)
                                    .is_some_and(|me| !me.alliances.contains(&effect.ally_id))
                            {
                                return false;
                            }
                            let Some(player) = snapshot
                                .players
                                .iter()
                                .find(|p| p.id == effect.ally_id && p.alive && p.tile_count > 0)
                            else {
                                return false;
                            };
                            if alliance_enabled && slot < crate::app::MAX_ALLIANCE_CELEBRATIONS {
                                let anchor = self
                                    .ui
                                    .nameplates
                                    .anchor_for(player.id)
                                    .unwrap_or([player.centroid_x, player.centroid_y]);
                                alliance_celebration_slots[slot] =
                                    [player.id as f32, anchor[0], anchor[1], age];
                                alliance_celebration_radii[slot] =
                                    pack_ally_radius(player.tile_count);
                                slot += 1;
                            }
                            true
                        });
                        let mut alliance_count = if alliance_enabled {
                            slot.min(crate::app::MAX_ALLIANCE_CELEBRATIONS) as f32
                        } else {
                            0.0
                        };
                        if alliance_enabled
                            && preview_effect == crate::app::DevVfxPreview::ALLIANCE
                            && let Some(snapshot) = snapshot
                        {
                            let my_allies = snapshot
                                .players
                                .iter()
                                .find(|player| player.id == preview_player_id)
                                .map(|player| player.alliances.as_slice())
                                .unwrap_or(&[]);
                            let target = snapshot
                                .players
                                .iter()
                                .find(|player| {
                                    player.id != preview_player_id
                                        && my_allies.contains(&player.id)
                                        && player.alive
                                        && player.tile_count > 0
                                })
                                .or_else(|| {
                                    snapshot.players.iter().find(|player| {
                                        player.id != preview_player_id
                                            && player.alive
                                            && player.tile_count > 0
                                    })
                                })
                                .or_else(|| {
                                    snapshot
                                        .players
                                        .iter()
                                        .find(|player| player.alive && player.tile_count > 0)
                                });
                            if let Some(player) = target {
                                let anchor = self
                                    .ui
                                    .nameplates
                                    .anchor_for(player.id)
                                    .unwrap_or([player.centroid_x, player.centroid_y]);
                                alliance_celebration_slots = [[0.0f32; 4]; 4];
                                alliance_celebration_radii = [0.0f32; 4];
                                alliance_celebration_slots[0] =
                                    [player.id as f32, anchor[0], anchor[1], preview_phase];
                                alliance_celebration_radii[0] = pack_ally_radius(player.tile_count);
                                alliance_count = 1.0;
                            }
                        }

                        // ── Dialog Terms Border Highlight ──
                        let mut dialog_border = match (&self.ui.dialog_border_highlight, snapshot) {
                            (Some(effect), Some(snapshot))
                                if snapshot
                                    .players
                                    .iter()
                                    .any(|player| player.id == effect.player_id) =>
                            {
                                [
                                    effect.player_id as f32,
                                    current_time.duration_since(effect.start_time).as_secs_f32(),
                                    0.0,
                                    0.0,
                                ]
                            }
                            _ => [0.0f32; 4],
                        };
                        if preview_effect == crate::app::DevVfxPreview::DIALOG
                            && preview_player_id > 0
                        {
                            dialog_border = [preview_player_id as f32, preview_time, 0.0, 0.0];
                        }

                        // ── Territory focus: light up whoever the player is pointing at ──
                        if self
                            .ui
                            .territory_focus
                            .as_ref()
                            .map(|focus| focus.player_id)
                            != pointed
                        {
                            self.ui.territory_focus =
                                pointed.map(|player_id| crate::app::DialogBorderHighlight {
                                    player_id,
                                    start_time: current_time,
                                });
                        }
                        if let Some(focus) = &self.ui.territory_focus {
                            // The age drives a short flash on entry, which calm settings skip.
                            let calm = self.ui.app.settings_state.reduced_motion
                                || self.ui.app.settings_state.graphics_quality
                                    == crate::ui::settings::GraphicsQuality::Low;
                            dialog_border[2] = f32::from(focus.player_id);
                            dialog_border[3] = if calm {
                                1.0
                            } else {
                                current_time.duration_since(focus.start_time).as_secs_f32()
                            };
                        }

                        // Traitor borders are limited to breakups involving the local player.
                        let mut betrayal_owners = [0.0f32; 4];
                        if let Some(snapshot) = snapshot {
                            for (slot, traitor) in snapshot
                                .players
                                .iter()
                                .filter(|p| {
                                    p.traitor && self.ui.local_betrayal_owners.contains(&p.id)
                                })
                                .take(4)
                                .enumerate()
                            {
                                betrayal_owners[slot] = traitor.id as f32;
                            }
                        }

                        // Deployment: the local team's spawn zone, tinted in its color.
                        let (deploy_zone, deploy_zone_color) = snapshot
                            .filter(|snapshot| {
                                matches!(snapshot.phase, sow_core::game::GamePhase::Spawning { .. })
                            })
                            .and_then(|_| {
                                let engine = self.sim.engine.as_ref()?;
                                let pid = self.sim.my_player_id?;
                                let (x, y, w, h) = engine.player_spawn_zone(pid)?;
                                let team = engine.state.player(pid)?.team?;
                                let [r, g, b] = sow_core::player::team_territory_rgb(team);
                                let motion = if self.ui.app.settings_state.reduced_motion {
                                    0.0
                                } else {
                                    self.time.start_time.elapsed().as_secs_f32() % 1000.0
                                };
                                Some(([x as f32, y as f32, w as f32, h as f32], [r, g, b, motion]))
                            })
                            .unwrap_or_default();

                        // ── Attack Border Flash ──
                        let (attack_flash_target, attack_flash_t) = {
                            self.ui.border_flash_intensities.clear();
                            let intensities = &mut self.ui.border_flash_intensities;
                            let duration = dev.value("attack.flash.duration")[0];
                            let base = dev.value("attack.flash.base")[0];
                            let per_attacker = dev.value("attack.flash.per_attacker")[0];
                            let max_intensity = dev.value("attack.flash.max")[0].max(0.0);
                            self.ui.border_flashes.retain(|flash| {
                                let elapsed =
                                    current_time.duration_since(flash.start_time).as_secs_f32();
                                if let Some(t) =
                                    crate::app::easeout_flash_with_duration(elapsed, duration)
                                {
                                    let intensity = (base
                                        + flash.attacker_count.saturating_sub(1) as f32
                                            * per_attacker)
                                        .max(0.0)
                                        .min(max_intensity);
                                    let entry = intensities.entry(flash.player_id).or_insert(0.0);
                                    *entry += t * intensity;
                                    true
                                } else {
                                    false
                                }
                            });

                            intensities
                                .iter()
                                .max_by(|a, b| {
                                    a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)
                                })
                                .map(|(&id, &t)| (id as f32, t.min(max_intensity)))
                                .unwrap_or((0.0, 0.0))
                        };
                        let (attack_flash_target, attack_flash_t) = if preview_effect
                            == crate::app::DevVfxPreview::ATTACK_FLASH
                            && preview_player_id > 0
                        {
                            (preview_player_id as f32, (1.0 - preview_phase).powi(2))
                        } else {
                            (attack_flash_target, attack_flash_t)
                        };

                        // ── Viewport Alert Vignette ──
                        let currently_under_attack = if let Some(snap) = &self.sim.current_snapshot
                        {
                            let my_id = self.sim.my_player_id.unwrap_or(0);
                            my_id != 0
                                && snap
                                    .attacks
                                    .iter()
                                    .any(|a| a.target_owner == my_id && a.troops > 0.0)
                        } else {
                            false
                        };

                        if currently_under_attack {
                            self.ui
                                .trigger_viewport_alert(crate::app::ViewportAlertKind::UnderAttack);
                        } else if let Some(ref current) = self.ui.viewport_alert
                            && current.kind == crate::app::ViewportAlertKind::UnderAttack
                        {
                            self.ui.viewport_alert = None;
                        }

                        let (mut alert_color, mut alert_intensity) = if let Some(ref alert) =
                            self.ui.viewport_alert
                        {
                            let kind = alert.kind;
                            let elapsed =
                                current_time.duration_since(alert.start_time).as_secs_f32();
                            let duration = dev.value("alert.duration")[0];
                            let persistent = kind == crate::app::ViewportAlertKind::UnderAttack
                                || kind == crate::app::ViewportAlertKind::Victory
                                || kind == crate::app::ViewportAlertKind::Defeat;

                            let intensity = if persistent {
                                if duration <= 0.0 {
                                    1.0
                                } else {
                                    (elapsed / duration).min(1.0)
                                }
                            } else {
                                crate::app::easeout_flash_with_duration(elapsed, duration)
                                    .unwrap_or(0.0)
                            };

                            let color_id = match kind {
                                crate::app::ViewportAlertKind::UnderAttack => {
                                    "alert.under_attack.color"
                                }
                                crate::app::ViewportAlertKind::Victory => "alert.victory.color",
                                crate::app::ViewportAlertKind::Defeat => "alert.defeat.color",
                                crate::app::ViewportAlertKind::ConquerPlayer => {
                                    "alert.conquer.color"
                                }
                                crate::app::ViewportAlertKind::AllianceRequest => {
                                    "alert.alliance.color"
                                }
                                crate::app::ViewportAlertKind::Betrayal => "alert.betrayal.color",
                            };
                            let mut color = dev.value(color_id);
                            let tint = dev.value("alert.color");
                            for channel in 0..4 {
                                color[channel] *= tint[channel];
                            }
                            (color, intensity)
                        } else {
                            ([0.0f32; 4], 0.0f32)
                        };
                        if preview_effect == crate::app::DevVfxPreview::ALERT {
                            alert_color = dev.value("alert.under_attack.color");
                            let tint = dev.value("alert.color");
                            for channel in 0..4 {
                                alert_color[channel] *= tint[channel];
                            }
                            alert_intensity = 1.0 - preview_phase;
                        }
                        // Clear expired one-shot alerts
                        if preview_effect != crate::app::DevVfxPreview::ALERT
                            && alert_intensity <= 0.0
                        {
                            self.ui.viewport_alert = None;
                        }

                        if dev.vfx_blasts {
                            let shake = self.ui.blast_scene.camera_shake_offset(
                                current_time,
                                self.ui.app.settings_state.reduced_motion,
                            );
                            self.input.camera_x += shake[0];
                            self.input.camera_y += shake[1];
                        }

                        let terrain_art = self
                            .ui
                            .app
                            .asset_loader
                            .terrain_art
                            .as_ref()
                            .filter(|(key, _)| key == &self.sim.config.map_name)
                            .map(|(_, image)| image)
                            .filter(|_| dev.value("land.peten_canopy")[0] > 0.5);
                        let terrain_tiles = self
                            .ui
                            .app
                            .asset_loader
                            .terrain_tiles
                            .as_ref()
                            .filter(|(key, _)| {
                                self.ui.tutorial_active && key == &self.sim.config.map_name
                            })
                            .map(|(_, tiles)| tiles);
                        let mut detail_ready = false;
                        if let Some(renderer) = self.gfx.map_renderer.as_mut() {
                            if let Some(art) = terrain_art {
                                renderer.load_terrain_art(
                                    &render_ctx.context,
                                    &mut render_ctx.command_encoder,
                                    &self.sim.config.map_name,
                                    art,
                                );
                            }
                            if let Some(tiles) = terrain_tiles {
                                detail_ready = renderer.load_terrain_tiles(
                                    &render_ctx.context,
                                    &mut render_ctx.command_encoder,
                                    &self.sim.config.map_name,
                                    tiles,
                                );
                            } else {
                                renderer.clear_terrain_tiles(&render_ctx.context);
                            }
                        }
                        // Visual clocks the fragment shader uses to fade conquest flashes
                        // and the fog of war without a per-frame CPU pass over tiles.
                        let (flash_now_tick, flash_duration_ticks, capture_now) = self
                            .gfx
                            .map_renderer
                            .as_ref()
                            .map(|mr| {
                                (
                                    mr.flash_now_tick as f32,
                                    mr.flash_duration_ticks,
                                    mr.capture_now,
                                )
                            })
                            .unwrap_or((0.0, 1.0, 0.0));
                        let high_gfx = quality == crate::ui::settings::GraphicsQuality::High;
                        let low_gfx = quality == crate::ui::settings::GraphicsQuality::Low;
                        let globals = MapGlobals {
                            camera_pos: [self.input.camera_x, self.input.camera_y],
                            zoom: self.input.camera_zoom,
                            time: self.time.start_time.elapsed().as_secs_f32() % 1000.0,
                            screen_size: [self.input.screen_w, self.input.screen_h],
                            map_size: [self.sim.map_w as f32, self.sim.map_h as f32],
                            border_thickness,
                            border_darkness,
                            shore_thickness,
                            shore_darkness,
                            alliance_celebration_slots,
                            alliance_celebration_radii,
                            effect_shockwave: if dev.vfx_conquer && !low_gfx {
                                1.0
                            } else {
                                0.0
                            },
                            effect_breathe: if dev.vfx_border_breathe && !low_gfx {
                                1.0
                            } else {
                                0.0
                            },
                            effect_energy_flow: if dev.vfx_energy_flow && high_gfx {
                                1.0
                            } else {
                                0.0
                            },
                            my_player_id: self.sim.my_player_id.unwrap_or(0) as f32,
                            placement_scale: if self
                                .ui
                                .app
                                .hud_state
                                .building_placement
                                .is_some_and(|placement| !placement.pending && self.sim.map_w > 0)
                            {
                                sf.max(0.01)
                            } else {
                                0.0
                            },
                            territory_opacity,
                            blend_mode,
                            effect_heartbeat: if dev.vfx_heartbeat && !low_gfx {
                                1.0
                            } else {
                                0.0
                            },
                            alliance_count,
                            flash_now_tick,
                            effect_golden_hour: if dev.vfx_ambient_grade && high_gfx {
                                1.0
                            } else {
                                0.0
                            },
                            effect_holo_grid: if dev.vfx_holo_grid { 1.0 } else { 0.0 },
                            attack_flash_target,
                            attack_flash_t,
                            alert_intensity,
                            fog_of_war: if dev.fog_of_war { 1.0 } else { 0.0 },
                            tutorial_target_player: if self.ui.tutorial_active
                                && dev.vfx_tutorial_highlight
                            {
                                self.ui.tutorial_marker_player_id.unwrap_or(0) as f32
                            } else {
                                0.0
                            },
                            flash_duration_ticks,
                            capture_now,
                            relief_water_time: if self.ui.app.settings_state.reduced_motion
                                || !high_gfx
                            {
                                0.0
                            } else {
                                // Seconds; water noise drifts with it, so it cannot wrap per wave.
                                self.time.start_time.elapsed().as_secs_f32() % 1000.0
                            },
                            alert_color,
                            dialog_border: if dev.vfx_dialog_border {
                                dialog_border
                            } else {
                                [0.0; 4]
                            },
                            betrayal_owners,
                            deploy_zone,
                            deploy_zone_color,
                            deploy_reveal: if dev.vfx_blasts
                                && my_id != 0
                                && !self.ui.app.settings_state.reduced_motion
                            {
                                self.ui.blast_scene.deploy_map(current_time)
                            } else {
                                [0.0; 4]
                            },
                            attack_burn: if dev.vfx_blasts
                                && my_id != 0
                                && !self.ui.app.settings_state.reduced_motion
                            {
                                self.ui.blast_scene.attack_map(current_time)
                            } else {
                                [0.0; 4]
                            },
                            effect_vignette: if dev.vfx_screen_vignette && high_gfx {
                                1.0
                            } else {
                                0.0
                            },
                            preview_effect: preview_effect as f32,
                            preview_phase,
                            preview_time,
                            shader_params: map_shader_params(
                                &dev.shader_params,
                                sf,
                                terrain_art.is_some() || detail_ready,
                                detail_ready,
                                quality,
                            ),
                        };
                        if let Some(mr) = self.gfx.map_renderer.as_mut() {
                            let map_draw_started_at = crate::diag::startup_perf_timer();
                            mr.draw(
                                &render_ctx.context,
                                &mut render_ctx.command_encoder,
                                frame.texture_view(),
                                globals,
                                colors_struct,
                                skin_styles_struct,
                                self.input.tabletop.is_some(),
                            );
                            if let Some(started_at) = map_draw_started_at {
                                crate::diag::record_startup_perf(
                                    crate::diag::StartupMetric::MapDraw,
                                    started_at,
                                );
                            }
                            map_drawn = true;
                        }

                        // ── GPU-instanced localized blasts and threat indicators ──
                        let blast_globals = crate::render::gpu::BlastGlobals {
                            camera_pos: [self.input.camera_x, self.input.camera_y],
                            zoom: self.input.camera_zoom,
                            time: self.time.start_time.elapsed().as_secs_f32() % 1000.0,
                            screen_size: [self.input.screen_w, self.input.screen_h],
                            board_y_scale: 1.0,
                            detail: if quality == crate::ui::settings::GraphicsQuality::Low {
                                0.0
                            } else {
                                1.0
                            },
                        };
                        let reduced = self.ui.app.settings_state.reduced_motion;
                        let selected = self.ui.app.hud_state.selected_nuke_kind;
                        let dial_phase = self
                            .ui
                            .indicators
                            .pointer_phase(&self.input, selected.is_some());
                        let aim = selected.and_then(|kind| {
                            crate::render::world::indicators::Aim::at_pointer(
                                kind,
                                &self.sim,
                                &self.input,
                                reduced,
                                dev.fog_of_war,
                                dev.value("mover.nuke.arc_height")[0],
                                dial_phase,
                            )
                        });
                        let indicators = aim.is_some()
                            || self
                                .sim
                                .current_snapshot
                                .as_ref()
                                .is_some_and(|snapshot| !snapshot.projectiles.is_empty());
                        let active_blasts = dev.vfx_blasts && self.ui.blast_scene.has_active();
                        // Arming a weapon can start the shader before the pointer reaches the map.
                        let prepare_deploy = dev.vfx_blasts
                            && self.gfx.blast_renderer.is_none()
                            && snapshot.is_some_and(|s| {
                                matches!(s.phase, sow_core::game::GamePhase::Spawning { .. })
                            });
                        let needs_blast_renderer =
                            prepare_deploy || active_blasts || indicators || selected.is_some();
                        let mut blasts_render_us = 0u64;
                        if needs_blast_renderer {
                            let blasts_started_at = crate::diag::startup_perf_timer();
                            if self.gfx.blast_renderer.is_none() {
                                let surface_format = s.info().format;
                                self.gfx.blast_renderer =
                                    Some(crate::render::gpu::BlastRenderer::new(
                                        &render_ctx.context,
                                        surface_format,
                                    ));
                            }
                            if let Some(blast_r) = self.gfx.blast_renderer.as_mut() {
                                if active_blasts {
                                    let blast_pack =
                                        crate::render::world::blasts::BlastPackParams {
                                            tabletop: self.input.tabletop.as_deref(),
                                            camera_x: self.input.camera_x,
                                            camera_y: self.input.camera_y,
                                            camera_zoom: self.input.camera_zoom,
                                            screen_w: self.input.screen_w,
                                            screen_h: self.input.screen_h,
                                            fog_of_war: dev.fog_of_war,
                                            reduced_motion: reduced,
                                            my_player_id: my_id,
                                            fog_visible: &self.sim.fog_visible,
                                            now: current_time,
                                            graphics_quality: quality,
                                        };
                                    self.ui.blast_scene.pack_gpu(&blast_pack, blast_r);
                                }
                                if let Some(snapshot) = &self.sim.current_snapshot {
                                    self.ui.indicators.pack(
                                        &self.sim,
                                        snapshot,
                                        &self.input,
                                        dev.fog_of_war,
                                        reduced,
                                        self.time.interp.linear_alpha(current_time),
                                        blast_r,
                                    );
                                }
                                if let Some(aim) = &aim {
                                    aim.ground(blast_r);
                                }
                                if let Some(tabletop) = self.input.tabletop.as_deref() {
                                    blast_r.project_tabletop(tabletop);
                                }
                                blast_r.draw_ground(
                                    &mut render_ctx.command_encoder,
                                    frame.texture_view(),
                                    crate::render::gpu::BlastGlobals {
                                        board_y_scale: self.input.board_y_scale(),
                                        ..blast_globals
                                    },
                                    &render_ctx.context,
                                );
                            }
                            if let Some(started_at) = blasts_started_at {
                                blasts_render_us = started_at.elapsed().as_micros() as u64;
                            }
                        }

                        crate::render::text_atlases::poll_arabic_font();

                        // ── GPU-instanced movers (boats, nukes, SAM) ─────────────
                        if dev.vfx_movers || dev.vfx_mover_trails || aim.is_some() {
                            let movers_started_at = crate::diag::startup_perf_timer();
                            if self.gfx.mover_renderer.is_none() {
                                let surface_format = s.info().format;
                                self.gfx.mover_renderer =
                                    Some(crate::render::gpu::MoverRenderer::new(
                                        &render_ctx.context,
                                        surface_format,
                                    ));
                                if let Some(ref mr_mover) = self.gfx.mover_renderer {
                                    mr_mover.upload_atlas(
                                        &mut render_ctx.command_encoder,
                                        &render_ctx.context,
                                    );
                                }
                            }
                            if let (Some(mover_r), Some(snap)) =
                                (&mut self.gfx.mover_renderer, &self.sim.current_snapshot)
                            {
                                let now = web_time::Instant::now();
                                let linear_alpha = self.time.interp.linear_alpha(now);
                                let pack = crate::render::world::movers::MoverPackParams {
                                    input: &self.input,
                                    zoom_scaled: (self.input.camera_zoom / sf.max(0.01))
                                        * crate::render::world::overlays::macro_lod_boost(
                                            &self.input,
                                            sf,
                                        ),
                                    linear_alpha,
                                    shader_params: &dev.shader_params,
                                    sprites_enabled: dev.vfx_movers,
                                    trails_enabled: dev.vfx_mover_trails,
                                    graphics_quality: quality,
                                    reduced_motion: reduced,
                                };
                                self.ui.mover_scene.on_snapshot(
                                    snap,
                                    self.sim.map_w,
                                    self.sim.map_h,
                                    dev.fog_of_war,
                                    self.sim.my_player_id.unwrap_or(0),
                                    &self.sim.fog_visible,
                                    &dev.shader_params,
                                );
                                for (fleet_id, tile) in self.ui.mover_scene.take_boat_departures() {
                                    if dev.vfx_blasts
                                        && !reduced
                                        && let Some(engine) = self.sim.engine.as_ref()
                                    {
                                        self.ui.mover_scene.hull_born(fleet_id, now);
                                        self.ui.blast_scene.spawn_splash(
                                            Splash::BoatOut,
                                            waterline(&engine.state.map, tile),
                                            now,
                                        );
                                    }
                                }
                                let launches = self.ui.mover_scene.take_sam_launches();
                                for launch in &launches {
                                    if dev.vfx_blasts {
                                        self.ui.blast_scene.sam_launch(*launch, now);
                                    }
                                    // One sound per battery salvo, voiced by its first missile.
                                    if launch.salvo_index == 0 {
                                        let missiles = launches
                                            .iter()
                                            .filter(|other| other.battery == launch.battery)
                                            .count();
                                        let [px, py] = self.input.project_board(launch.from);
                                        let spatial = spatial_audio.params(px, py);
                                        self.sfx.play_sam_launch(
                                            now,
                                            launch.tier,
                                            missiles,
                                            spatial,
                                        );
                                    }
                                }
                                self.ui.mover_scene.pack_gpu(&pack, mover_r);
                                let exhausts = self.ui.mover_scene.take_sam_exhausts();
                                if dev.vfx_blasts {
                                    self.ui.blast_scene.sam_exhaust(&exhausts, now);
                                }
                                if dev.vfx_blasts && self.ui.blast_scene.has_active() {
                                    self.ui.mover_scene.pack_dying_ships(
                                        self.ui.blast_scene.dying_ships_for_render(now),
                                        &pack,
                                        dev.fog_of_war,
                                        my_id,
                                        &self.sim.fog_visible,
                                        reduced,
                                        mover_r,
                                    );
                                }
                                if let Some(aim) = &aim {
                                    aim.trajectory(mover_r);
                                }
                                if let Some(tabletop) = self.input.tabletop.as_deref() {
                                    mover_r.project_tabletop(tabletop);
                                }
                                let mover_globals = crate::render::gpu::MoverGlobals {
                                    camera_pos: [self.input.camera_x, self.input.camera_y],
                                    zoom: self.input.camera_zoom,
                                    sprite_count: 0,
                                    screen_size: [self.input.screen_w, self.input.screen_h],
                                    trail_count: 0,
                                    time: crate::render::world::movers::trail_clock(),
                                    shader_params: dev.shader_params,
                                };
                                mover_r.draw(
                                    &mut render_ctx.command_encoder,
                                    frame.texture_view(),
                                    mover_globals,
                                    &render_ctx.context,
                                );
                            }
                            if let Some(started_at) = movers_started_at {
                                crate::diag::record_startup_perf(
                                    crate::diag::StartupMetric::MoversRender,
                                    started_at,
                                );
                            }
                        }

                        // Layer 2: thermal flash, fireball front, Mach shockwave, embers, smoke &
                        // SAM airbursts OVER movers and UNDER world nameplates.
                        if active_blasts && let Some(blast_r) = self.gfx.blast_renderer.as_mut() {
                            let air_started_at = crate::diag::startup_perf_timer();
                            blast_r.draw_air(
                                &mut render_ctx.command_encoder,
                                frame.texture_view(),
                                blast_globals,
                                &render_ctx.context,
                            );
                            if let Some(started_at) = air_started_at {
                                blasts_render_us = blasts_render_us
                                    .saturating_add(started_at.elapsed().as_micros() as u64);
                            }
                        }
                        if crate::diag::perf_capture_enabled() && needs_blast_renderer {
                            crate::diag::record_duration_us(
                                crate::diag::StartupMetric::BlastsRender,
                                blasts_render_us,
                            );
                        }
                    });
                }
            }

            if !map_drawn {
                let pass = render_ctx.command_encoder.render(
                    "clear_pass",
                    gpu::RenderTargetSet {
                        colors: &[gpu::RenderTarget {
                            view: frame.texture_view(),
                            init_op: gpu::InitOp::Clear(gpu::TextureColor::OpaqueBlack),
                            finish_op: gpu::FinishOp::Store,
                        }],
                        depth_stencil: None,
                    },
                );
                drop(pass);
            }

            if let Some(started_at) = world_render_started_at {
                crate::diag::record_startup_perf(
                    crate::diag::StartupMetric::WorldRender,
                    started_at,
                );
            }

            // Restore the context so UI-action handlers (e.g. opening the map
            // editor) can take ownership of it during `run_ui` below. The
            // command encoder stays mid-frame on the same object across the
            // put/re-take, so UI painting continues recording into it.
            self.gfx.render_ctx = Some(render_ctx);

            let ui_render_started_at = crate::diag::startup_perf_timer();
            self.render_frame_ui_and_present(sf, frame, dt);
            // Give the baked map and its overview a playable frame before fetching detail.
            if map_drawn
                && self.ui.app.phase == crate::ClientPhase::Playing
                && self.ui.tutorial_active
                && !self.ui.app.asset_loader.terrain_art_in_flight
                && let Some(map) = self.ui.app.asset_loader.terrain_tiles_pending.take()
            {
                self.start_campaign_terrain_tiles_download(map);
            }
            self.input.camera_x = orig_camera.0;
            self.input.camera_y = orig_camera.1;
            if let Some(started_at) = ui_render_started_at {
                crate::diag::record_startup_perf(crate::diag::StartupMetric::UiRender, started_at);
            }
        }
    }
}

/// Per-owner style row the map shader reads: `.x` skin, `.y` 1 while the owner's attack
/// is "against the odds" (inverted conquest flash), `.z` 1 for a mountain-cost hero
/// (amber mountain conquest flash). Hero tints are private: they stay zero for every
/// owner except the local player, so an ability is never announced to the whole map.
/// Derived from the same snapshot the combat uses.
fn tile_effect_styles(
    skin_style: u8,
    leader: sow_core::player::Leader,
    empowered_attack: bool,
    hero_effects_visible: bool,
) -> [f32; 4] {
    let visible = u8::from(hero_effects_visible);
    [
        f32::from(skin_style),
        f32::from(u8::from(empowered_attack) * visible),
        f32::from(
            u8::from(leader.has_attacker_loss(sow_core::geo_entities::LossWhen::Mountain))
                * visible,
        ),
        0.0,
    ]
}
