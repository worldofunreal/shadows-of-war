use crate::app::SowApp;

pub(crate) struct SimInitOpts {
    pub config: Box<sow_core::game_config::GameConfig>,
    pub seed: u64,
    pub map_bytes: Vec<u8>,
    pub players: Vec<sow_core::protocol::PlayerInfo>,
    pub map_spawns: Vec<sow_core::map_file::MapSpawn>,
    pub geo_bounds: Option<sow_core::map_file::GeoBounds>,
    pub map_rosters: Vec<sow_core::map_file::MapRosterPreset>,
    pub num_land_tiles: u32,
    pub precomputed_water: Option<sow_core::water_components::WaterComponents>,
}

impl SowApp {
    pub(crate) fn handle_sim_init(&mut self, opts: SimInitOpts) {
        let config = opts.config;
        let seed = opts.seed;
        let map_bytes = opts.map_bytes;
        let players = opts.players;
        let map_spawns = opts.map_spawns;
        let geo_bounds = opts.geo_bounds;
        let map_rosters = opts.map_rosters;
        let num_land_tiles = opts.num_land_tiles;
        let precomputed_water = opts.precomputed_water;
        self.reset_progress_session();
        self.ui.app.hud_state.attack_ratio = crate::ui::hud::state::DEFAULT_ATTACK_RATIO;
        self.sim.config = (*config).clone();
        let map_w = config.map_width;
        let map_h = config.map_height;
        let mut new_engine = sow_core::engine::initialize_match_engine_with_water(
            (*config).clone(),
            seed,
            &map_bytes,
            players,
            map_spawns,
            geo_bounds,
            map_rosters,
            num_land_tiles,
            precomputed_water,
        );
        if self.net.is_offline
            && config.tutorial
            && self.ui.tutorial_campaign.episode_id() == "six_sky_modern"
            && let Some(player_id) = self.sim.my_player_id
        {
            use sow_core::game::BuildingKind::{City, MilitaryCamp, Tower};
            new_engine.seed_campaign_buildings(player_id, &[(City, 6), (Tower, 5), (MilitaryCamp, 6)]);
        }
        #[cfg(target_arch = "wasm32")]
        {
            new_engine.match_analytics_enabled = true;
            let match_id = self
                .sim
                .my_lobby_id
                .map_or_else(|| "local".to_string(), |id| id.to_string());
            self.sim.match_analytics = Some(crate::sim::analytics::MatchAnalyticsCollector::new(
                match_id,
                &new_engine,
            ));
        }
        let council_mask = (new_engine.eras_enabled()
            && !new_engine.state.config.tutorial
            && !self.ui.observing
            && !self.ui.is_spectating)
        .then(|| self.progress.council_mask)
        .flatten()
        .filter(|mask| mask & !sow_core::era::COUNCIL_MASK_BITS == 0);
        if self.net.is_offline && new_engine.state.config.tutorial {
            self.sim.tutorial_observation.reset();
            self.sim
                .tutorial_observation
                .observe_sim(&new_engine, self.sim.my_player_id.unwrap_or(0));
        }
        let snap = new_engine.build_snapshot();
        let phase = snap.phase.clone();
        self.sim.current_snapshot = Some(snap);
        self.ui.railway_render_state.reset();
        self.sim.latest_local_spawn = None;
        self.input.spawn_intent_rate.reset();
        self.ui.building_placement_cache = Default::default();
        self.ui.app.hud_state.building_placement = None;
        self.ui.app.hud_state.automatic_district_order = None;
        self.input.building_drag = None;
        self.sim.engine = Some(new_engine);
        if let Some(mask) = council_mask {
            let intent = sow_core::protocol::GameplayIntent::SetCouncilMask { mask };
            if self.net.is_offline {
                self.sim.offline_intents.push(intent);
            } else {
                self.send_intent(intent);
            }
        }
        self.time
            .interp
            .set_tick_dur_ms(self.sim.config.tick_rate_ms);
        self.time.interp.stamp_applied(web_time::Instant::now());
        self.sim.offline_tick_timer = 0.0;
        self.sim.offline_last_update = web_time::Instant::now();
        self.ui.mover_scene = crate::render::world::movers::MoverScene::new();

        self.sim.map_w = map_w;
        self.sim.map_h = map_h;

        // A team match zooms in on the team's whole deploy zone.
        let zone_frame = config
            .player_spawn
            .is_none()
            .then(|| self.my_zone_frame())
            .flatten();
        let spawn_focus = config
            .player_spawn
            .map_or((map_w as f32 * 0.5, map_h as f32 * 0.5), |(x, y)| {
                (x as f32 + 0.5, y as f32 + 0.5)
            });
        // A tutorial FFA deployment opens on the whole world: the player chooses where to land.
        // Center northeast of (0.5, 0.5) on the world map so narrow portrait viewports frame
        // Mediterranean/Eurasian land instead of Gulf of Guinea ocean.
        let whole_world = (config.tutorial && config.player_spawn.is_none() && zone_frame.is_none())
            .then(|| {
                let focus = if map_w == 1600 && map_h == 800 {
                    (map_w as f32 * 0.54, map_h as f32 * 0.36)
                } else {
                    (map_w as f32 * 0.5, map_h as f32 * 0.5)
                };
                (focus, self.zoom_floor())
            });
        let opening_frame = whole_world
            .or_else(|| {
                crate::campaign::tutorial_camera_frame(
                    self.ui.tutorial_campaign,
                    &config,
                    self.input.screen_w,
                    self.input.screen_h,
                )
            })
            .or(zone_frame);
        let focus = opening_frame.map_or(spawn_focus, |frame| frame.0);
        let target_zoom =
            opening_frame.map_or(if config.tutorial { 8.0 } else { 0.5 }, |frame| frame.1);
        let is_whole_world = whole_world.is_some();
        self.input.camera_zoom = if is_whole_world {
            target_zoom
        } else {
            opening_frame.map_or(0.5, |frame| (frame.1 * 0.65).max(0.5))
        };
        self.input.target_zoom = target_zoom;
        let [focus_bx, focus_by] = self.input.project_board([focus.0, focus.1]);
        self.input.camera_x = self.input.screen_w * 0.5 - focus_bx * self.input.camera_zoom;
        self.input.camera_y = self.input.screen_h * 0.5 - focus_by * self.input.camera_zoom;
        self.clamp_camera_to_map();
        let arm_tutorial_focus = config.tutorial && !is_whole_world;
        self.input.has_snapped_camera_to_spawn = false;
        self.input.tutorial_camera_focus = arm_tutorial_focus;
        self.input.tutorial_zoom_in_events = 0;
        self.input.tutorial_zoom_out_events = 0;
        self.input.camera_focus_target = arm_tutorial_focus.then_some(focus);
        self.input.camera_focus_waiting_for_input_release = false;
        self.input.camera_shot = None;
        self.ui.is_spectating = false;
        self.ui.observing = false;
        self.ui.endgame_cache = None;
        self.ui.endgame_sequence = None;
        self.ui.reset_combat_feedback();
        self.sim.last_synced_cost_tick = None;
        self.sim.last_synced_hud_key = None;
        self.sim.fog_dirty = true;
        self.gfx.player_palette_cache = None;
        self.sfx.reset_for_match();
        self.sfx.sync_server_phase(&phase);
    }
}
