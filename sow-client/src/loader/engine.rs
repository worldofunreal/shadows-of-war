use super::helpers::*;
use crate::ClientPhase;
use crate::EngineInitEvent;
use crate::app::SowApp;
use crate::render::gpu::map_renderer::MapTerrainProfile;
use sow_core::protocol::SimCommand;

/// Frames spent waiting for match readiness before the loader reports a stall.
const ENTER_GAME_STALL_FRAMES: u32 = 600;

impl SowApp {
    pub(crate) fn abort_engine_init(&mut self) {
        while self.tasks.engine_init_rx.try_recv().is_ok() {}
        self.tasks.engine_init_queued_msg = None;
        self.tasks.pending_engine_init_data = None;
    }

    fn release_client_game_gpu(&mut self) {
        self.gfx.avatars.end_match();
        self.release_skin_preview();
        if let Some(render_ctx) = self.gfx.render_ctx.as_mut() {
            if let Some(sp) = self.gfx.prev_sync_point.take() {
                let _ = render_ctx.context.wait_for(&sp, !0);
            }
            if let Some(mut mr) = self.gfx.map_renderer.take() {
                mr.destroy(render_ctx);
            }
            if let Some(text) = self.gfx.text_renderer.as_mut() {
                text.clear_terrain_view();
            }
            render_ctx.reset_command_encoder();
        }
    }

    pub(crate) fn reset_game_session(&mut self) {
        self.intro_draft_prewarm = None;
        self.abort_engine_init();
        self.sim.turn_queue.clear();
        self.sim.last_turn_number = None;
        self.sim.offline_intents.clear();
        self.sim.latest_local_spawn = None;
        self.input.spawn_intent_rate.reset();
        self.sim.last_synced_cost_tick = None;
        self.sim.last_synced_hud_key = None;
        self.sim.fog_dirty = true;
        self.gfx.player_palette_cache = None;
        self.sim.my_lobby_id = None;
        self.sim.my_player_id = None;
        self.sim.relay_ticket = None;
        self.sim.relay_reconnect_ticket = None;
        self.ui.app.hud_state.spawn_timer_secs = None;
        self.ui.app.hud_state.sync_state = None;
        self.ui.app.hud_state.clear_notifications();
        self.ui.app.main_menu_state.wait_timer_secs = 0.0;
        self.ui.app.main_menu_state.cached_map = None;
        self.ui.app.main_menu_state.cached_map_key = None;
        self.ui.last_projectiles.clear();
        self.ui.last_projectile_snapshot_tick = None;
        self.ui.border_flash_intensities.clear();
        self.ui.app.hud_state.building_placement = None;
        self.input.building_drag = None;
        self.ui.building_placement_cache = Default::default();
        self.ui.click_markers.clear();
        self.ui.transport_target_markers.clear();
        self.ui.transport_target_seen.clear();
        self.ui.transport_target_snapshot_tick = None;
        self.ui.reset_combat_feedback();
        self.ui.attack_badge_labels.clear();
        self.ui.attack_badge_motion.clear();
        self.ui.attack_badge_style_key = None;
        self.ui.attack_badge_cache_tick = None;
        self.ui.attack_badge_active_ids.clear();
        self.ui.nameplates.reset();
        self.ui.building_render_cache = Default::default();
        self.ui.upgrade_feedback.clear();
        self.ui.hovered_building = None;
        self.ui.prev_hovered_building = None;
        self.ui.railway_render_state.reset();
        self.ui.show_leaderboard = false;
        self.ui.show_dev_sidebar = false;
        self.ui.app.hud_state.show_alliance_inbox = false;
        self.ui.leaderboard_top_three = [None; 3];
        self.ui.leaderboard_refresh_at = None;
        self.ui.leaderboard_publish_pending = false;
        self.ui.last_resource_notice_tick = None;
        self.ui.tutorial_active = false;
        self.ui.tutorial_camera_only = false;
        self.ui.tutorial_paused_action = None;
        self.ui.tutorial_marker_player_id = None;
        self.ui.tutorial_marker_action = None;
        self.ui.tutorial_building_glow = None;

        self.dispatch_sim_command(SimCommand::Shutdown);
        self.gfx.needs_first_upload = true;
        self.release_client_game_gpu();
    }

    fn map_bytes_for_start(&mut self, map_name: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self.ui.app.asset_loader.take_map(map_name) {
            return Some(bytes);
        }
        if self.ui.app.main_menu_state.downloading_map_name.as_deref() == Some(map_name) {
            return self.ui.app.main_menu_state.cached_map.take();
        }
        None
    }

    pub fn update_loader(&mut self) {
        // Leave the browser event loop available for WebSocket admission before
        // initializing a downloaded map. The map download may run in parallel.
        if (self.net.is_offline || self.ui.app.main_menu_state.is_connected)
            && let Some(start_msg) = self.tasks.engine_init_queued_msg.take()
        {
            let map_name = start_msg.config.map_name.clone();
            let has_map = self.ui.app.asset_loader.restore_cached_map(&map_name)
                || self.ui.app.main_menu_state.cached_map.is_some();

            if !has_map {
                self.tasks.engine_init_queued_msg = Some(start_msg);

                let pct = self.ui.app.main_menu_state.map_download_progress;
                log::debug!("Map download progress: {pct}%");
                splash_show_loading_progress(&mut self.ui.app.splash_state, pct as f32 / 100.0);
            } else {
                let cached_map = self.map_bytes_for_start(&map_name);
                log::info!(
                    "Map '{}' ready, computing heavy init in background",
                    map_name
                );

                splash_show_loading_progress(&mut self.ui.app.splash_state, 0.05);

                let mut start_msg_clone = start_msg.clone();

                let tx = self.tasks.engine_init_tx.clone();

                let init_logic = move || {
                    let parsed_map = cached_map.as_ref().and_then(|bytes| {
                        sow_core::maps::load_map_from_payload(bytes)
                            .map_err(|e| {
                                log::error!("Failed to parse map.bin: {e}");
                                e
                            })
                            .ok()
                    });

                    if cached_map.is_none() {
                        log::error!("Cached map data not found! Terrain will be empty.");
                    }

                    let (w, h) = if let Some(ref m) = parsed_map {
                        (m.width, m.height)
                    } else {
                        (
                            start_msg_clone.config.map_width,
                            start_msg_clone.config.map_height,
                        )
                    };
                    start_msg_clone.config.map_width = w;
                    start_msg_clone.config.map_height = h;

                    let mut state = sow_core::game::GameState::new(
                        start_msg_clone.seed,
                        w,
                        h,
                        start_msg_clone.config.clone(),
                    );

                    let mut bake = None;
                    if let Some(map_file) = parsed_map {
                        state.total_land_tiles = map_file.num_land_tiles;
                        state.map_spawns = map_file.spawns;
                        state.geo_bounds = map_file.geo_bounds;
                        let selected_roster = state.config.map_roster_preset.clone();
                        state.map_rosters = map_file
                            .rosters
                            .into_iter()
                            .filter(|preset| selected_roster.as_deref() == Some(preset.id.as_str()))
                            .collect();
                        if map_file.terrain.len() == state.map.terrain.len() {
                            let dest_ptr = state.map.terrain.as_mut_ptr() as *mut u8;
                            unsafe {
                                std::ptr::copy_nonoverlapping(
                                    map_file.terrain.as_ptr(),
                                    dest_ptr,
                                    map_file.terrain.len(),
                                );
                            }
                        } else {
                            log::error!(
                                "Terrain length mismatch: expected {}, got {}",
                                state.map.terrain.len(),
                                map_file.terrain.len()
                            );
                        }
                        bake = map_file.bake;
                    }

                    let bake = bake.unwrap_or_else(|| {
                        let terrain = state
                            .map
                            .terrain
                            .iter()
                            .map(|tile| tile.as_byte())
                            .collect::<Vec<_>>();
                        sow_core::map_bake::MapBake::compute(w, h, &terrain)
                    });

                    let _ = tx.send(EngineInitEvent::Complete(
                        Box::new(state),
                        bake,
                        Box::new(start_msg_clone),
                    ));
                };

                init_logic();

                self.sim.current_snapshot = None;
                self.sim.latest_local_spawn = None;
                self.gfx.needs_first_upload = true;
            }
        }
        // Poll engine init channel
        if self.ui.app.phase == crate::ClientPhase::Splash {
            match self.ui.app.splash_state.job {
                crate::ui::loading_screen::SplashJob::Boot => {
                    #[cfg(target_arch = "wasm32")]
                    {
                        // loader.js owns the boot presentation. Rust only publishes the phase
                        // and waits for identity/bootstrap work before exposing the menu.
                        splash_show_loading_progress(&mut self.ui.app.splash_state, 0.95);
                        if !self.boot_db_settled || self.waiting_menu_return() {
                            return;
                        }
                        if self.should_portal_auto_intro() {
                            if self.boot_db_settled {
                                self.finish_boot_route();
                            }
                        } else {
                            self.finish_boot_to_main_menu();
                        }
                    }
                }
                crate::ui::loading_screen::SplashJob::ExitGame => {
                    let step = self.ui.app.splash_state.gpu_load_step;
                    if step == 0 {
                        log::info!("Exit game splash: reconnecting to orchestrator");
                        self.ui.app.splash_state.progress = 0.0;
                        self.ui.app.splash_state.gpu_load_step = 1;
                        self.ui.app.splash_state.frames_drawn = 0;
                    } else if step == 1 {
                        let p = self.ui.app.splash_state.progress;
                        if p < 0.99 {
                            let inc = ((0.99 - p) * 0.03).clamp(0.001, 0.04);
                            splash_show_loading_progress(
                                &mut self.ui.app.splash_state,
                                (p + inc).min(0.99),
                            );
                        }

                        let reward_receipt_ready = !self.waiting_menu_return();
                        if self.net.client.is_some() && reward_receipt_ready {
                            log::info!(
                                "Exit game splash: menu dependencies ready, transitioning to main menu"
                            );
                            self.ui.app.splash_state.progress = 1.0;
                            self.ui.app.splash_state.gpu_load_step = 2;
                            self.ui.app.splash_state.frames_drawn = 0;
                        }
                    } else if step == 2 && self.ui.app.splash_state.frames_drawn > 1 {
                        self.reset_game_session();
                        self.ui.app.splash_state.done = true;
                        if self.ui.app.splash_state.target_phase.is_none() {
                            self.ui.app.splash_state.target_phase = Some(ClientPhase::MainMenu);
                        }
                    }
                }
                crate::ui::loading_screen::SplashJob::EnterGame => {
                    while let Ok(event) = self.tasks.engine_init_rx.try_recv() {
                        match event {
                            EngineInitEvent::Complete(state, bake, start_msg) => {
                                if self.ui.app.splash_state.job
                                    != crate::ui::loading_screen::SplashJob::EnterGame
                                {
                                    continue;
                                }
                                log::info!("Engine initialization complete; allocating GPU memory");
                                self.net.load_telemetry.mark_engine_init_complete();
                                splash_show_loading_progress(&mut self.ui.app.splash_state, 0.55);
                                self.ui.app.splash_state.frames_drawn = 0;
                                self.ui.app.splash_state.gpu_load_step = 1;
                                self.tasks.pending_engine_init_data =
                                    Some((*state, Some(bake), *start_msg));
                            }
                        }
                    }
                }
            }

            if self.ui.app.splash_state.job == crate::ui::loading_screen::SplashJob::EnterGame
                && self.tasks.pending_engine_init_data.is_some()
            {
                let step = self.ui.app.splash_state.gpu_load_step;
                // The text renderer holds the avatar atlas that the first-face gate waits on, so a slow
                // atlas request holds the loader. The frame loop creates the renderer when the atlases
                // arrive, and a failed request is retried.
                let text_atlases = if step == 1 {
                    crate::render::text_atlases::get()
                } else {
                    None
                };
                if step == 1 && self.ui.app.splash_state.frames_drawn > 1 {
                    // Step 1: Allocate GPU Memory & Send Init Command
                    if let Some((state, bake, start_msg)) =
                        self.tasks.pending_engine_init_data.take()
                    {
                        let bake = bake.expect("map bake must survive until GPU initialization");
                        let sow_core::map_bake::MapBake { terrain, water } = bake;
                        let map_bytes: Vec<u8> =
                            state.map.terrain.iter().map(|t| t.as_byte()).collect();

                        self.sim.current_snapshot = None; // MANDATORY: Clear old snapshot so Step 3 waits for the new one!
                        self.sim.last_turn_number = None;

                        self.handle_sim_init(crate::sim::init::SimInitOpts {
                            config: Box::new(start_msg.config.clone()),
                            seed: start_msg.seed,
                            map_bytes: map_bytes.clone(),
                            players: start_msg.players.clone(),
                            // map_bytes above is raw terrain; anchors/bounds
                            // from the parsed map file must ride explicitly.
                            map_spawns: state.map_spawns.clone(),
                            geo_bounds: state.geo_bounds,
                            map_rosters: state.map_rosters.clone(),
                            num_land_tiles: state.total_land_tiles,
                            precomputed_water: Some(water),
                        });

                        // POKA-YOKE — the single match-init chokepoint that EVERY match (offline,
                        // tutorial, multiplayer) funnels through. The tutorial UI is *derived* here
                        // from THIS match's config, never retained across matches: a normal skirmish
                        // and any server-sent multiplayer config have `tutorial == false`, so the
                        // tutorial can't leak onto them. This is the ONLY writer of `tutorial_active`
                        // after startup; the render gate additionally requires `is_offline`.
                        self.ui.tutorial_active = start_msg.config.tutorial;
                        self.ui.tutorial_camera_only = false;
                        self.ui.tutorial_paused_action = None;
                        self.input.tutorial_camera_drag_recorded = false;

                        for turn in &start_msg.missed_turns {
                            self.apply_relay_turn(turn.clone());
                        }

                        self.sim.map_w = start_msg.config.map_width;
                        self.sim.map_h = start_msg.config.map_height;
                        self.sim.fog_explored = sow_core::bitset::DenseBitSet::new();
                        self.sim.fog_visible = sow_core::bitset::DenseBitSet::new();
                        self.sim.fog_dirty = true;
                        self.sim.force_fog_upload = true;
                        self.input.tabletop = None;
                        self.release_client_game_gpu();
                        if let Some(render_ctx) = self.gfx.render_ctx.as_mut()
                            && let Some(ref s) = self.gfx.surface
                        {
                            let format = s.info().format;
                            let quality = self.ui.app.settings_state.graphics_quality;
                            let enable_surface_detail = quality.surface_detail_enabled();
                            let enable_capture_ramp = quality.capture_ramp_enabled();
                            let baked_peten_tutorial = self.net.is_offline
                                && start_msg.config.tutorial
                                && start_msg.config.map_name == "peten_clearing";
                            // The first-visit /play/ shell sets this before WASM starts so even
                            // the first render-frame asset poll can defer the text/nameplate
                            // atlases. Clear it for every other match to avoid leaking the gate.
                            let loading_preview = baked_peten_tutorial
                                && crate::asset_config::AssetConfig::js_global_bool(
                                    "SOW_TUTORIAL_FAST_BOOT",
                                );
                            crate::asset_config::AssetConfig::set_js_global_bool(
                                "SOW_TUTORIAL_FAST_BOOT",
                                loading_preview,
                            );
                            let terrain_profile = if baked_peten_tutorial {
                                // Campaign factions use stock colors. Only the humans (including
                                // AI-controlled humans) can bring a territory skin into this match.
                                let territory_skins = start_msg.players.iter().any(|player| {
                                    player.skin_style != 0 || player.is_ai_controlled
                                });
                                MapTerrainProfile::Baked {
                                    territory_skins,
                                    loading_preview,
                                }
                            } else {
                                MapTerrainProfile::Procedural
                            };
                            let mut map_renderer =
                                crate::render::gpu::map_renderer::MapRenderer::new(
                                    &render_ctx.context,
                                    self.sim.map_w,
                                    self.sim.map_h,
                                    format,
                                    &map_bytes,
                                    terrain,
                                    enable_surface_detail,
                                    crate::ui::theme::dev_config::DevConfig::with(|dev| {
                                        dev.value("relief.terrain.lower_midlands")[0] > 0.5
                                    }),
                                    enable_capture_ramp,
                                    terrain_profile,
                                );
                            if self.ui.app.settings_state.terrain_relief
                                && !map_renderer.loading_preview()
                            {
                                map_renderer.tabletop_projection(&render_ctx.context);
                            } else {
                                map_renderer.ensure_flat_pipeline(&render_ctx.context);
                            }
                            self.gfx.map_renderer = Some(map_renderer);
                            if self.gfx.mover_renderer.is_none() {
                                self.gfx.mover_renderer =
                                    Some(crate::render::gpu::MoverRenderer::new(
                                        &render_ctx.context,
                                        format,
                                    ));
                                self.gfx.mover_atlas_uploaded = false;
                            }
                            if self.gfx.text_renderer.is_none() {
                                self.gfx.text_renderer = text_atlases.map(|atlases| {
                                    crate::render::gpu::TextRenderer::new(
                                        &render_ctx.context,
                                        format,
                                        &atlases,
                                    )
                                });
                                self.gfx.text_atlas_uploaded = false;
                            }
                            self.gfx.needs_first_upload = true;
                        }

                        // Move to step 2: Texture uploading happens automatically next frame
                        self.ui.app.splash_state.gpu_load_step = 2;
                        self.ui.app.splash_state.frames_drawn = 0;
                        log::info!("Enter game splash: uploading map texture");
                        splash_show_loading_progress(&mut self.ui.app.splash_state, 0.70);

                        // Re-insert pending data so we stay in this block until Step 4
                        self.tasks.pending_engine_init_data = Some((state, None, start_msg));
                    }
                } else if step == 2 && !self.gfx.needs_first_upload {
                    // Step 2 Finished: GPU Texture is uploaded!
                    self.ui.app.splash_state.gpu_load_step = 3;
                    splash_show_loading_progress(&mut self.ui.app.splash_state, 0.80);
                } else if step == 3 && self.sim.current_snapshot.is_some() {
                    self.net.load_telemetry.mark_snapshot_available();
                    let land_cache_ready =
                        match (self.sim.engine.as_ref(), self.sim.current_snapshot.as_ref()) {
                            (Some(engine), Some(snapshot)) => {
                                self.ui.nameplates.prepare_land_cache(
                                    &engine.state.map,
                                    snapshot.tick,
                                    &snapshot.players,
                                )
                            }
                            _ => false,
                        };
                    if land_cache_ready {
                        self.send_game_ready_if_needed();
                    }
                    let ready_to_release = land_cache_ready
                        && (self.net.is_offline
                            || (self.ui.app.main_menu_state.is_connected
                                && self.ws_on_relay()
                                && self.sim.last_turn_number.is_some()
                                && self.sim.turn_queue.is_empty()));

                    if ready_to_release {
                        self.net.load_telemetry.mark_loader_ready();
                        self.ui.app.splash_state.gpu_load_step = 4;
                        self.ui.app.splash_state.progress = 1.0;
                        self.ui.app.splash_state.done = true;
                        crate::diag::start_startup_perf_window(
                            self.ui.nameplates.take_land_cache_build_stats(),
                        );
                        // Loading ends when the loader fades out, also when the Hero Draft
                        // modal opens first (portals require it before the first input).
                        crate::store_portals::load_stop();
                        if self.intro_draft_prewarm.is_some() {
                            // Keep phase in Splash (`EnterGame` + `done`) while the simulation
                            // remains paused at tick 0 behind the Hero Draft modal until committed.
                            self.sim.paused = true;
                            self.ui.app.splash_state.frames_drawn = 0;
                        } else if self.ui.app.splash_state.target_phase.is_none() {
                            self.ui.app.splash_state.target_phase =
                                Some(crate::ClientPhase::Playing);
                            self.portal_match_started_at = Some(web_time::Instant::now());
                            crate::store_portals::gameplay_start();
                            crate::store_portals::track_product_event_with(
                                "match_started_client",
                                &serde_json::json!({ "mode": self.portal_match_mode }),
                            );
                        }

                        // Clear pending init data to completely finish EnterGame phase
                        self.tasks.pending_engine_init_data = None;
                        log::info!("EnterGame load complete; fading out loader");
                    } else {
                        let p = self.ui.app.splash_state.progress;
                        if p < 0.95 {
                            let inc = ((0.95 - p) * 0.03).clamp(0.001, 0.02);
                            splash_show_loading_progress(&mut self.ui.app.splash_state, p + inc);
                        }
                        // Keep one warning for a true startup stall; portrait downloads continue in the background.
                        if self.ui.app.splash_state.frames_drawn == ENTER_GAME_STALL_FRAMES {
                            log::warn!(
                                "[LOADER] Enter-game readiness still pending after {ENTER_GAME_STALL_FRAMES} frames: land_cache_ready={}, is_connected={}, has_client={}, on_relay={}, queued_turns={}, my_lobby_id={:?}, my_player_id={:?}, phase={:?}",
                                land_cache_ready,
                                self.ui.app.main_menu_state.is_connected,
                                self.net.client.is_some(),
                                self.ws_on_relay(),
                                self.sim.turn_queue.len(),
                                self.sim.my_lobby_id,
                                self.sim.my_player_id,
                                self.ui.app.phase
                            );
                        }
                    }
                }
            }

            #[cfg(target_arch = "wasm32")]
            if let Some(target_phase) = self.ui.app.splash_state.target_phase.take() {
                self.ui.app.phase = target_phase;
            }
        }
    }
}
