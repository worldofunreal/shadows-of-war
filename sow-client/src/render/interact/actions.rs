use crate::UiAction;
use crate::app::{MapContextMenuView, SowApp};
use crate::spawn_sow_client_connect;

impl SowApp {
    pub(crate) fn process_ui_actions(&mut self, action: Option<crate::UiAction>) {
        if let Some(action) = action {
            match action {
                UiAction::StartSinglePlayer(config) => {
                    self.start_offline_match(*config, false);
                }
                UiAction::ConnectToServer(addr) => {
                    self.ui.app.main_menu_state.is_connecting = true;
                    let url = addr.clone();
                    spawn_sow_client_connect(url, &self.net.connect_tx, None);
                }
                UiAction::RetryConnection => {
                    self.ui.app.main_menu_state.error_message = None;
                    self.ui.app.main_menu_state.notice = None;
                    self.ui.app.main_menu_state.is_connecting = true;
                    let url = self.ui.app.main_menu_state.server_address.clone();
                    spawn_sow_client_connect(url, &self.net.connect_tx, None);
                }
                UiAction::JoinLobby(id) => {
                    if self.ui.app.main_menu_state.is_waiting {
                        return;
                    }
                    self.request_join(Some(id), false, None, None);
                    self.ui.app.main_menu_state.go_home();
                }
                UiAction::HostPrivateLobby => {
                    self.request_join(None, true, None, None);
                }
                UiAction::OpenCreateGame => {
                    self.ui
                        .app
                        .main_menu_state
                        .open_route(crate::ui::main_menu::MainMenuRoute::Create);
                    self.ui.app.main_menu_state.custom_game_is_sp = false;
                    self.ui.app.main_menu_state.error_message = None;
                    // Maps published since the last fetch must appear in the custom-game list.
                    self.ui.app.asset_loader.map_catalog = None;
                }
                UiAction::OpenJoinBrowser => {
                    self.ui
                        .app
                        .main_menu_state
                        .open_route(crate::ui::main_menu::MainMenuRoute::Browser);
                    self.ui.app.main_menu_state.error_message = None;
                }
                UiAction::CloseOverlay => {
                    self.ui.app.main_menu_state.go_home();
                }
                UiAction::CreateGame {
                    config,
                    is_private,
                    auto_start_when_full,
                    password,
                } => {
                    self.ui
                        .app
                        .main_menu_state
                        .custom_game_auto_start_when_full = auto_start_when_full;
                    self.request_join(None, is_private, Some(config), password);
                    self.ui.app.main_menu_state.go_home();
                }
                UiAction::JoinWithCode => {
                    let code = self
                        .ui
                        .app
                        .main_menu_state
                        .join_lobby_code
                        .trim()
                        .to_string();
                    if let Ok(lobby_id) = code.parse::<u64>() {
                        self.request_join(Some(lobby_id), false, None, None);
                        self.ui.app.main_menu_state.go_home();
                    } else {
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("menu.invalid_lobby_code"));
                    }
                }
                UiAction::JoinWithPassword(lobby_id) => {
                    let password = self.ui.app.main_menu_state.join_password_input.clone();
                    let pw = if password.is_empty() {
                        None
                    } else {
                        Some(password)
                    };
                    self.request_join(Some(lobby_id), false, None, pw);
                    self.ui.app.main_menu_state.go_home();
                    self.ui.app.main_menu_state.join_password_for_lobby = None;
                    self.ui.app.main_menu_state.join_password_input.clear();
                }
                UiAction::LeaveLobby => {
                    self.input.camera_x = 0.0;
                    self.input.camera_y = 0.0;
                    self.input.camera_zoom = 2.0;
                    self.input.target_zoom = 2.0;
                    self.leave_lobby_to_main_menu();
                }
                UiAction::ReturnToMenu => {
                    self.input.camera_x = 0.0;
                    self.input.camera_y = 0.0;
                    self.input.camera_zoom = 2.0;
                    self.input.target_zoom = 2.0;
                    self.begin_exit_to_main_menu();
                }
                UiAction::SetAttackRatio(r) => {
                    self.ui.app.hud_state.attack_ratio = r;
                }
                UiAction::CenterCamera => {
                    let pid = self.sim.my_player_id.unwrap_or(1);
                    let player_anchor = self
                        .sim
                        .current_snapshot
                        .as_ref()
                        .and_then(|snapshot| {
                            snapshot.players.iter().find(|player| {
                                player.id == pid && player.tile_count > 0 && player.alive
                            })
                        })
                        .map(|player| [player.centroid_x, player.centroid_y]);
                    let own_land = self
                        .ui
                        .nameplates
                        .anchor_for(pid)
                        .filter(|_| player_anchor.is_some())
                        .or(player_anchor);
                    if let Some([world_x, world_y]) = own_land {
                        self.focus_camera_on_world(world_x, world_y, 10.0);
                    } else if let Some(((world_x, world_y), zoom)) = self.my_zone_frame() {
                        // Not deployed yet: home frames the team's whole deploy zone.
                        self.focus_camera_on_world(world_x, world_y, zoom);
                    }
                    self.input.home_camera_glide = self.input.camera_focus_target.is_some();
                }
                UiAction::FocusTile(col, row) => {
                    self.input.camera_focus_target = None;
                    self.input.camera_focus_waiting_for_input_release = false;
                    self.input.tutorial_camera_focus = false;
                    let [board_x, board_y] = self.input.project_board([col + 0.5, row + 0.5]);

                    // Zoom in to a comfortable battle-focus level
                    let target_zoom = 3.0_f32.max(self.input.camera_zoom);
                    self.input.camera_zoom = target_zoom;
                    self.input.target_zoom = target_zoom;
                    self.input.camera_x = self.input.screen_w * 0.5 - board_x * target_zoom;
                    self.input.camera_y = self.input.screen_h * 0.5 - board_y * target_zoom;
                    self.clamp_camera_to_map();
                }
                UiAction::ToggleDevSidebar => {
                    self.ui.show_dev_sidebar = !self.ui.show_dev_sidebar;
                    if self.ui.show_dev_sidebar {
                        self.ui.show_leaderboard = false;
                    }
                }
                UiAction::ToggleSettings => {
                    // Handle settings toggle if it's there
                }
                UiAction::ToggleCredits => {
                    self.ui.app.is_credits_open = !self.ui.app.is_credits_open;
                }
                UiAction::TogglePrivacy => {
                    self.ui.app.is_privacy_open = !self.ui.app.is_privacy_open;
                }
                UiAction::ToggleTerms => {
                    self.ui.app.is_terms_open = !self.ui.app.is_terms_open;
                }
                UiAction::ToggleShowcase => {
                    self.ui.app.is_showcase_open = !self.ui.app.is_showcase_open;
                }
                UiAction::OpenStorePage => {
                    self.ui
                        .app
                        .main_menu_state
                        .open_route(crate::ui::main_menu::MainMenuRoute::Store);
                    self.ui.app.main_menu_state.error_message = None;
                }
                UiAction::OpenProfilePage => {
                    self.ui
                        .app
                        .main_menu_state
                        .open_route(crate::ui::main_menu::MainMenuRoute::Profile);
                    self.ui.app.main_menu_state.profile.account_id =
                        self.profile_account_id.clone();
                    self.ui.app.main_menu_state.profile.error = None;
                    self.ui.app.main_menu_state.profile.view = None;
                    self.ui.app.main_menu_state.profile.history.clear();
                    self.ui.app.main_menu_state.profile.search_results.clear();
                    self.ui.app.main_menu_state.profile.history_cursor = 0;
                    self.ui.app.main_menu_state.profile.history_has_next = false;
                    self.ui.app.main_menu_state.profile.match_detail = None;
                    self.ui.app.main_menu_state.profile.loading = false;
                }
                UiAction::LoadOwnProfile => {
                    self.load_profile();
                }
                UiAction::OpenPublicProfilePage(account_id) => {
                    self.ui
                        .app
                        .main_menu_state
                        .open_route(crate::ui::main_menu::MainMenuRoute::Profile);
                    self.ui.app.main_menu_state.profile.account_id = Some(account_id);
                    self.ui.app.main_menu_state.profile.view = None;
                    self.ui.app.main_menu_state.profile.history.clear();
                    self.ui.app.main_menu_state.profile.history_cursor = 0;
                    self.ui.app.main_menu_state.profile.history_has_next = false;
                    self.ui.app.main_menu_state.profile.match_detail = None;
                    self.ui.app.main_menu_state.profile.error = None;
                    self.ui.app.main_menu_state.profile.loading = false;
                }
                UiAction::LoadProfileHistory => {
                    self.load_profile_history();
                }
                UiAction::SearchProfiles(query) => {
                    self.search_profiles(query);
                }
                UiAction::LoadMatchDetail(match_id) => {
                    self.load_match_detail(match_id);
                }
                UiAction::CloseMatchDetail => {
                    self.ui.app.main_menu_state.profile.match_detail = None;
                }
                UiAction::UnlockLeader {
                    leader_id,
                    currency,
                    offer_id,
                } => {
                    self.unlock_leader(leader_id, currency, offer_id);
                }
                UiAction::UnlockSkin {
                    skin_id,
                    currency,
                    offer_id,
                } => {
                    self.unlock_skin(skin_id, currency, offer_id);
                }
                UiAction::UnlockBundle {
                    bundle_id,
                    currency,
                } => {
                    self.unlock_bundle(bundle_id, currency);
                }
                UiAction::EquipSkin(skin_id) => {
                    self.equip_skin(skin_id);
                }
                UiAction::ZoomIn => {
                    self.close_screen_anchored_ui();
                    self.process_camera_zoom(
                        1.25,
                        self.input.screen_w * 0.5,
                        self.input.screen_h * 0.5,
                    );
                }
                UiAction::ZoomOut => {
                    self.close_screen_anchored_ui();
                    self.process_camera_zoom(
                        0.8,
                        self.input.screen_w * 0.5,
                        self.input.screen_h * 0.5,
                    );
                }
                UiAction::StartPrivateLobby(lobby_id) => {
                    if let (Some(c), Some(player_id)) =
                        (self.net.client.as_ref(), self.sim.my_player_id)
                    {
                        let msg = sow_core::protocol::ClientMessage::ForceStart {
                            lobby_id,
                            player_id,
                        };
                        if let Ok(json) = bincode::serialize(&msg) {
                            c.send(json);
                        }
                    }
                }
                UiAction::KickPlayer {
                    lobby_id,
                    target_player_id,
                } => {
                    if let Some(c) = self.net.client.as_ref() {
                        let msg = sow_core::protocol::ClientMessage::Kick {
                            lobby_id,
                            target_player_id,
                        };
                        if let Ok(json) = bincode::serialize(&msg) {
                            c.send(json);
                        }
                    }
                }
                UiAction::BanPlayer {
                    lobby_id,
                    target_player_id,
                } => {
                    if let Some(c) = self.net.client.as_ref() {
                        let msg = sow_core::protocol::ClientMessage::Ban {
                            lobby_id,
                            target_player_id,
                        };
                        if let Ok(json) = bincode::serialize(&msg) {
                            c.send(json);
                        }
                    }
                }
                UiAction::MovePlayerTeam {
                    lobby_id,
                    target_player_id,
                } => {
                    if let Some(c) = self.net.client.as_ref() {
                        let msg = sow_core::protocol::ClientMessage::SetPlayerTeam {
                            lobby_id,
                            target_player_id,
                        };
                        if let Ok(json) = bincode::serialize(&msg) {
                            c.send(json);
                        }
                    }
                }
                UiAction::PortalShowAuthPrompt => {
                    crate::store_portals::show_auth_prompt();
                }
                UiAction::SaveDisplayName(display_name) => {
                    self.save_display_name(display_name);
                }
            }
        }
    }

    /// Eases the camera onto a world point at the requested zoom.
    pub(crate) fn focus_camera_on_world(&mut self, world_x: f32, world_y: f32, zoom: f32) {
        self.input.has_snapped_camera_to_spawn = true;
        self.input.camera_focus_target = Some((world_x, world_y));
        self.input.camera_focus_waiting_for_input_release = false;
        self.input.target_zoom = zoom;
    }

    /// Tile where a team gathers: its spawned humans, else its pack center.
    /// `None` when the team has no zone.
    pub(crate) fn team_home_tile(&self, team: sow_core::protocol::Team) -> Option<(u32, u32)> {
        let engine = self.sim.engine.as_ref()?;
        let (x, y, w, h) = engine.team_spawn_area(&team);
        if w == 0 || h == 0 {
            return None;
        }
        Some(engine.team_anchor(&team).unwrap_or((x + w / 2, y + h / 2)))
    }

    /// Eases the camera onto a tile at the zoom the HUD's center buttons use.
    fn center_camera_on(&mut self, tile_x: f32, tile_y: f32) {
        self.focus_camera_on_world(tile_x + 0.5, tile_y + 0.5, 10.0);
    }

    /// Center and zoom that show the local player's whole deploy zone with a margin.
    /// `None` outside zoned team matches.
    pub(crate) fn my_zone_frame(&self) -> Option<((f32, f32), f32)> {
        let pid = self.sim.my_player_id?;
        let (x, y, w, h) = self.sim.engine.as_ref()?.player_spawn_zone(pid)?;
        if w == 0 || h == 0 {
            return None;
        }
        let [x0, y0] = self.input.project_board([x as f32, y as f32]);
        let [x1, y1] = self.input.project_board([(x + w) as f32, (y + h) as f32]);
        let zoom = (self.input.screen_w / (x1 - x0).abs().max(1.0))
            .min(self.input.screen_h / (y1 - y0).abs().max(1.0))
            * 0.85;
        Some(((x as f32 + w as f32 * 0.5, y as f32 + h as f32 * 0.5), zoom))
    }

    /// The radial's center: recenters on the owning entity's nameplate. Unowned land
    /// recenters on the selected tile.
    pub(crate) fn center_radial_home(&mut self) {
        let Some(menu) = self
            .input
            .map_context_menu
            .filter(|menu| menu.view == MapContextMenuView::Radial)
        else {
            return;
        };
        let (owner, col, row) = {
            let Some(engine) = self.sim.engine.as_ref() else {
                return;
            };
            let map = &engine.state.map;
            let (col, row) = (menu.tile_idx % map.width, menu.tile_idx / map.width);
            (map.owner_id(col, row), col, row)
        };
        if owner == 0 {
            self.center_camera_on(col as f32, row as f32);
        } else if let Some([world_x, world_y]) = self.ui.nameplates.anchor_for(owner) {
            self.focus_camera_on_world(world_x, world_y, 10.0);
        }
    }

    pub(crate) fn request_public_matchmaking(&mut self) {
        self.request_join_inner(None, false, None, None, true, false);
    }

    pub(crate) fn request_ranked_ffa(&mut self) {
        self.request_join_inner(None, false, None, None, false, true);
    }

    pub(crate) fn request_join(
        &mut self,
        lobby_id: Option<u64>,
        is_private: bool,
        config: Option<Box<sow_core::game_config::GameConfig>>,
        password: Option<String>,
    ) {
        self.request_join_inner(lobby_id, is_private, config, password, false, false);
    }

    fn request_join_inner(
        &mut self,
        lobby_id: Option<u64>,
        is_private: bool,
        config: Option<Box<sow_core::game_config::GameConfig>>,
        password: Option<String>,
        public_matchmaking: bool,
        ranked_ffa: bool,
    ) {
        self.ui.app.main_menu_state.error_message = None;
        self.ui.app.main_menu_state.notice = None;
        let matchmaking_join = !ranked_ffa
            && !public_matchmaking
            && lobby_id.is_none()
            && !is_private
            && config.is_none();
        self.join_matchmaking = matchmaking_join;
        self.join_public_matchmaking = public_matchmaking;
        self.join_ranked_ffa = ranked_ffa;
        self.portal_match_mode = if ranked_ffa {
            "ranked_ffa"
        } else if matchmaking_join {
            "ranked_1v1"
        } else if public_matchmaking {
            "matchmaking"
        } else {
            "custom"
        };
        self.portal_join_started_at = Some(web_time::Instant::now());
        self.ui.app.main_menu_state.ranked_search_active = matchmaking_join || ranked_ffa;
        self.ui.app.main_menu_state.ranked_ffa_search_active = ranked_ffa;
        self.ui.app.main_menu_state.ranked_search_remaining_secs = 0;
        self.ui.app.main_menu_state.ranked_matchup = None;
        if let Some(cfg) = config {
            self.ui.app.main_menu_state.custom_game_config = cfg;
        }
        let selected_leader = self.ui.app.main_menu_state.selected_leader;
        self.ui
            .app
            .main_menu_state
            .set_selected_leader(selected_leader, false);
        self.ui.app.main_menu_state.custom_game_is_private = is_private;
        self.ui.app.main_menu_state.custom_game_password = password.clone().unwrap_or_default();
        self.ui.app.main_menu_state.pending_join_lobby_id = lobby_id;
        self.ui.app.main_menu_state.is_waiting = true;
        self.ui.app.main_menu_state.is_lobby_host = if lobby_id.is_some() {
            false
        } else {
            !self.join_matchmaking && !self.join_public_matchmaking && !self.join_ranked_ffa
        };
        let identity_ready = self.progress_account_id.is_some() || self.net.is_offline;
        self.join_waiting_for_identity = !identity_ready || self.net.client.is_none();

        if let Some(c) = self.net.client.as_ref() {
            if identity_ready {
                let config_opt = (!self.join_matchmaking
                    && !self.join_public_matchmaking
                    && !self.join_ranked_ffa)
                    .then(|| self.ui.app.main_menu_state.custom_game_config.clone());
                let join_msg = self.make_join_message(lobby_id, is_private, config_opt, password);
                if let Some(join_msg) = join_msg
                    && let Ok(json) = bincode::serialize(&join_msg)
                {
                    c.send(json);
                    self.join_waiting_for_identity = false;
                } else {
                    self.join_waiting_for_identity = true;
                    log::info!("Queueing Join until the identity proof is ready");
                }
            } else {
                // Identity must settle before Join; otherwise the server sees a
                // second anonymous player on every refresh/race.
                log::info!("Queueing Join until the canonical account is loaded");
            }
        } else {
            log::info!(
                "No active connection, spawning lazy connection to {}",
                self.net.ws_url
            );
            self.ui.app.main_menu_state.is_connecting = true;
            let url = self.net.ws_url.clone();
            spawn_sow_client_connect(url, &self.net.connect_tx, None);
        }
    }
}
