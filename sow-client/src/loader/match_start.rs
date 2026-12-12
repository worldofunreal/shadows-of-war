use crate::app::SowApp;
use sow_core::game_config::GameConfig;

#[cfg(target_arch = "wasm32")]
use crate::ClientPhase;

impl SowApp {
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn finish_boot_to_main_menu(&mut self) {
        self.ui.app.splash_state.done = true;
        self.ui.app.phase = ClientPhase::MainMenu;
        crate::store_portals::load_stop();
        crate::store_portals::gameplay_stop();
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn finish_boot_route(&mut self) {
        if self.progress.is_first_game() && self.boot_campaign_pending.is_some() {
            return;
        }
        if !self.progress.is_first_game() {
            log::info!("Portal boot: returning player -> main menu");
            crate::store_portals::load_stop();
            crate::store_portals::gameplay_stop();
            crate::store_portals::track_product_event_with(
                "boot_route_decision",
                &serde_json::json!({ "route": "menu" }),
            );
            self.ui.app.splash_state.done = true;
            self.ui.app.phase = ClientPhase::MainMenu;
        } else {
            log::info!("Portal boot: new player -> JavaScript campaign bootstrap");
            crate::store_portals::track_product_event_with(
                "boot_route_decision",
                &serde_json::json!({ "route": "intro" }),
            );
            self.ui.app.main_menu_state.host_private_pending = false;
            let campaign = crate::campaign::CampaignId::intro();
            self.boot_campaign_pending = Some(campaign.episode_id().to_string());
            self.begin_enter_game_loader(campaign.advisor());
            let map_id = campaign.map_id();
            if !self.ui.app.asset_loader.has_map(map_id) {
                self.start_map_download(map_id.to_string());
            }
            crate::store_portals::gameplay_stop();
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn start_campaign_episode_from_web(
        &mut self,
        campaign: crate::campaign::CampaignId,
        roster: serde_json::Value,
        match_config: serde_json::Value,
    ) -> Result<(), String> {
        let expected_map = campaign.map_id();
        if roster.get("map").and_then(serde_json::Value::as_str) != Some(expected_map) {
            return Err("Campaign roster references the wrong map.".into());
        }
        let roster_text = serde_json::to_string(&roster)
            .map_err(|_| "Campaign roster could not be read.".to_string())?;
        let (factions, player_spawn, player_color) = crate::campaign::parse_roster(&roster_text)
            .ok_or_else(|| "Campaign roster is invalid.".to_string())?;
        let (map_width, map_height) = campaign.map_dimensions();
        if player_spawn.0 >= map_width
            || player_spawn.1 >= map_height
            || factions
                .iter()
                .any(|faction| faction.x >= map_width || faction.y >= map_height)
        {
            return Err("Campaign roster contains an out-of-bounds spawn.".into());
        }
        let options = match_config
            .as_object()
            .ok_or_else(|| "Campaign settings are invalid.".to_string())?;
        for key in options.keys() {
            if !matches!(
                key.as_str(),
                "starting_troops"
                    | "starting_gold"
                    | "nuke_cost"
                    | "campaign_support"
                    | "revive_boost"
                    | "council_enabled"
                    | "deployment_practice"
            ) {
                return Err(format!("Campaign setting is not allowed: {key}"));
            }
        }
        let deployment_practice = options
            .get("deployment_practice")
            .map(|value| {
                value
                    .as_str()
                    .ok_or_else(|| "Campaign deployment_practice is invalid.".to_string())
            })
            .transpose()?;
        let deployment_mode = match (campaign.episode_id(), deployment_practice) {
            ("deploy_ffa", Some("ffa")) => Some("FFA"),
            ("deploy_tvt", Some("teams")) => Some("Teams"),
            ("deploy_ffa" | "deploy_tvt", _) | (_, Some(_)) => {
                return Err("Campaign deployment_practice does not match this episode.".into());
            }
            (_, None) => None,
        };
        let revive_boost = options
            .get("revive_boost")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let campaign_council_enabled = options
            .get("council_enabled")
            .map(|value| {
                value
                    .as_bool()
                    .ok_or_else(|| "Campaign council_enabled is invalid.".to_string())
            })
            .transpose()?
            .unwrap_or(false);
        let starting_troops = options
            .get("starting_troops")
            .and_then(serde_json::Value::as_f64)
            .filter(|value| value.is_finite() && (1.0..=100_000.0).contains(value))
            .ok_or_else(|| "Campaign starting_troops is invalid.".to_string())?;
        let starting_gold = options
            .get("starting_gold")
            .map(|value| {
                value
                    .as_f64()
                    .filter(|value| value.is_finite() && (0.0..=20_000_000.0).contains(value))
                    .ok_or_else(|| "Campaign starting_gold is invalid.".to_string())
            })
            .transpose()?
            .unwrap_or_else(|| GameConfig::default().starting_gold);
        let nuke_cost = options
            .get("nuke_cost")
            .map(|value| {
                value
                    .as_f64()
                    .filter(|value| value.is_finite() && (1.0..=100_000_000.0).contains(value))
                    .ok_or_else(|| "Campaign nuke_cost is invalid.".to_string())
            })
            .transpose()?
            .unwrap_or_else(|| GameConfig::default().nuke_cost);
        let resolve_faction_display_name = |reference: &str| {
            factions
                .iter()
                .find(|faction| faction.id == reference || faction.name == reference)
                .map(|faction| faction.name.clone())
        };
        let campaign_support = options
            .get("campaign_support")
            .map(|value| {
                let support = value
                    .as_object()
                    .ok_or_else(|| "Campaign support settings are invalid.".to_string())?;
                if support
                    .keys()
                    .any(|key| !matches!(key.as_str(), "after_defeated" | "share_percent"))
                {
                    return Err("Campaign support contains an unknown setting.".to_string());
                }
                let after_defeated = match support
                    .get("after_defeated")
                    .and_then(serde_json::Value::as_str)
                {
                    Some(s) if s.is_empty() || s.eq_ignore_ascii_case("immediate") => s.to_string(),
                    Some(s) => resolve_faction_display_name(s)
                        .ok_or_else(|| "Campaign support milestone is invalid.".to_string())?,
                    None => return Err("Campaign support milestone is invalid.".to_string()),
                };
                let share_percent = support
                    .get("share_percent")
                    .and_then(serde_json::Value::as_u64)
                    .filter(|value| (1..=100).contains(value))
                    .ok_or_else(|| "Campaign support share must be 1–100 percent.".to_string())?
                    as u8;
                Ok(sow_core::game_config::CampaignSupport {
                    after_defeated,
                    share_percent,
                })
            })
            .transpose()?;
        let seed = web_time::SystemTime::now()
            .duration_since(web_time::SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let leader = campaign.advisor();
        self.ui.tutorial_campaign = campaign;
        self.portal_match_mode = if campaign.is_server_owned_tutorial() {
            "tutorial"
        } else {
            "campaign"
        };
        let campaign_streak_tier = match campaign.episode_id() {
            // These lessons verify specific buildings and actions from a fixed starting state.
            "six_sky_peten"
            | "six_sky_tikal"
            | "six_sky_modern"
            | "six_sky_council"
            | "deploy_ffa"
            | "deploy_tvt" => 0,
            _ => self.progress.supercharger_tier(),
        };
        crate::campaign::log_plan_for(
            campaign.menu_title(),
            campaign.menu_subtitle(),
            player_spawn,
            &factions,
        );
        self.start_offline_match(
            GameConfig {
                map_name: expected_map.to_string(),
                game_mode: deployment_mode.unwrap_or("FFA").to_string(),
                team_count: if deployment_mode == Some("Teams") {
                    2
                } else if deployment_mode.is_some() {
                    1
                } else {
                    GameConfig::default().team_count
                },
                bot_count: 0,
                nation_count: 0,
                seed,
                random_spawn: deployment_mode.is_none(),
                player_leader: leader,
                scripted_spawns: crate::campaign::to_scripted(&factions),
                player_spawn: deployment_mode.is_none().then_some(player_spawn),
                player_team: (deployment_mode == Some("Teams"))
                    .then_some(sow_core::protocol::Team::RED),
                campaign_player_color: Some(player_color),
                starting_troops,
                starting_gold,
                nuke_cost,
                buildings_enabled: true,
                campaign_support,
                campaign_streak_tier,
                campaign_revive_boost: revive_boost,
                campaign_council_enabled,
                ..Default::default()
            },
            true,
        );
        Ok(())
    }

    pub(crate) fn start_offline_match(&mut self, mut config: GameConfig, tutorial: bool) {
        if !tutorial {
            self.portal_match_mode = "single_player";
        }
        let leader = if tutorial {
            config.player_leader
        } else if self.ui.app.main_menu_state.prefer_random_leader {
            let rotation = self
                .ui
                .app
                .main_menu_state
                .store_catalog
                .free_leaders
                .iter()
                .filter_map(|id| sow_data::commerce::leader_from_id(id))
                .collect::<Vec<_>>();
            let available =
                sow_data::commerce::available_leaders(&self.progress.owned_leaders, &rotation);
            if available.is_empty() {
                self.ui.app.main_menu_state.selected_leader
            } else {
                let time = web_time::SystemTime::now()
                    .duration_since(web_time::SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos() as u64;
                let index = (config.seed ^ time.rotate_left(17)) as usize % available.len();
                available[index]
            }
        } else {
            self.ui.app.main_menu_state.selected_leader
        };
        config.player_leader = leader;
        self.net.is_offline = true;
        self.ui.campaign_session_id = self.ui.campaign_session_id.wrapping_add(1).max(1);
        self.sim.offline_tick_timer = 0.0;
        self.sim.offline_last_update = web_time::Instant::now();
        self.ui.tutorial_paused_action = None;
        self.ui.tutorial_marker_action = None;
        self.sim.paused = false;
        self.sim.tutorial_observation.reset();
        // An idle orchestrator socket waits out the offline match for the menu return;
        // relay and lobby sockets close as before.
        let idle_socket = !self.ws_on_relay() && !self.menu_has_lobby_intent();
        if let Some(client) = self.net.client.take() {
            self.net.parked_client = idle_socket.then_some(client);
        }
        self.net.current_ping_ms = None;
        self.begin_enter_game_loader(leader);
        self.ui.app.splash_state.show_hero_briefing = !tutorial;
        self.ui.app.splash_state.use_random_art =
            !tutorial && self.ui.app.main_menu_state.prefer_random_leader;
        self.sim.my_player_id = Some(1);
        self.sim.my_lobby_id = Some(0);
        // Ride the tutorial signal in the match config. Engine initialization derives the active
        // mode from this single flag, while the browser owns the step state and presentation.
        config.tutorial = tutorial;
        if tutorial {
            log::info!(
                "tutorial: {} started (map={})",
                self.ui.tutorial_campaign.episode_id(),
                config.map_name
            );
        }

        let map_id = crate::ui::asset_loader::AssetLoader::map_key(&config.map_name);
        self.ui.app.main_menu_state.downloading_map_name = Some(map_id.clone());

        config.map_name = map_id.clone();
        if let Some(catalog) = &self.ui.app.asset_loader.map_catalog {
            if let Some(entry) = sow_core::maps::catalog_lookup(catalog, &map_id) {
                config.map_width = entry.width;
                config.map_height = entry.height;
                config.map_name = entry.key.clone();
            } else {
                log::debug!("Map '{}' not in catalog.bin", map_id);
            }
        }
        if let Some(payload) =
            sow_core::maps::load_map_br_payload(&map_id, crate::map_cache::load(&map_id))
            && let Ok(map_file) = sow_core::maps::load_map_from_payload(&payload)
        {
            config.map_width = map_file.width;
            config.map_height = map_file.height;
            self.ui
                .app
                .asset_loader
                .maps
                .insert(map_id.clone(), payload);
        }
        self.ui.app.asset_loader.terrain_art_in_flight = false;
        if tutorial
            && (self.ui.tutorial_campaign.has_local_peten_map()
                || matches!(config.map_name.as_str(), "peten_clearing" | "bital_pass"))
        {
            let cached_for_map = self
                .ui
                .app
                .asset_loader
                .terrain_art
                .as_ref()
                .is_some_and(|(key, _)| key == &config.map_name);
            if !cached_for_map {
                self.ui.app.asset_loader.terrain_art = None;
                self.ui.app.asset_loader.terrain_art_in_flight = true;
                self.start_terrain_art_download(
                    config.map_name.clone(),
                    (config.map_width * 8, config.map_height * 8),
                );
            }
        } else {
            self.ui.app.asset_loader.terrain_art = None;
        }
        let assets = &mut self.ui.app.asset_loader;
        assets.terrain_tiles_pending = None;
        if tutorial && matches!(config.map_name.as_str(), "peten_clearing" | "bital_pass") {
            if !assets
                .terrain_tiles
                .as_ref()
                .is_some_and(|(key, _)| key == &config.map_name)
            {
                assets.terrain_tiles = None;
                assets.terrain_tiles_pending = Some(config.map_name.clone());
            }
        } else {
            assets.terrain_tiles = None;
        }

        let start_msg = sow_core::protocol::ServerStartMessage {
            lobby_id: None,
            config: config.clone(),
            my_player_id: Some(1),
            seed: config.seed,
            players: vec![sow_core::protocol::PlayerInfo {
                id: 1,
                name: {
                    if tutorial {
                        leader.display_name().to_string()
                    } else {
                        let name = &self.ui.app.main_menu_state.player_name;
                        let tag = &self.ui.app.main_menu_state.clan_tag;
                        if tag.is_empty() {
                            name.clone()
                        } else {
                            format!("[{}] {}", tag, name)
                        }
                    }
                },
                color: leader.filler_rgb(),
                player_type: sow_core::player::PlayerType::Human,
                team: config.player_team.or(match config.game_mode.as_str() {
                    "Teams" => Some(sow_core::protocol::Team::RED),
                    mode if sow_core::game_config::is_coop_game_mode(mode) => {
                        Some(sow_core::protocol::Team::RED)
                    }
                    _ => None,
                }),
                spawn_x: 0,
                spawn_y: 0,
                leader,
                skin_style: sow_data::commerce::skin_style_for_profile(
                    &self.progress.owned_skins,
                    self.progress.selected_skin.as_deref(),
                ),
                is_ai_controlled: false,
            }],
            missed_turns: vec![],
            relay_port: None,
            relay_host: None,
        };
        self.tasks.engine_init_queued_msg = Some(start_msg);

        if self.ui.app.asset_loader.has_map(&map_id) {
            self.ui.app.main_menu_state.cached_map = self.ui.app.asset_loader.take_map(&map_id);
            self.ui.app.main_menu_state.cached_map_key = Some(map_id.clone());
            self.ui.app.main_menu_state.is_downloading_map = false;
            self.ui.app.main_menu_state.map_download_progress = 100;
            self.ui.app.main_menu_state.map_download_error = None;
        } else {
            self.start_map_download(map_id);
        }
    }
}
