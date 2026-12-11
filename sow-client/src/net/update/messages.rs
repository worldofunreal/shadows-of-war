use crate::ClientPhase;
use crate::MapDownloadEvent;
use crate::app::SowApp;
use crate::net::lobby::{
    apply_lobbies_broadcast, apply_lobby_sync_state, clear_lobby_snapshot, seed_joined_lobby_entry,
};

pub(super) struct ProcessWsResult {
    pub(super) ws_disconnected: bool,
    pub(super) switch_to_relay: Option<(u16, Option<String>)>,
    pub(super) exit_to_menu_after_net: bool,
    pub(super) lobby_exit_to_menu: bool,
    pub(super) relay_session_resumed: bool,
    pub(super) relay_history_gap: bool,
}

impl SowApp {
    pub(super) fn process_ws_messages(&mut self) -> ProcessWsResult {
        let mut ws_disconnected = false;
        #[cfg(target_arch = "wasm32")]
        if let Some(c) = self.net.client.as_ref() {
            if c.is_socket_closed() {
                ws_disconnected = true;
            }
        }

        let mut switch_to_relay: Option<(u16, Option<String>)> = None;
        let mut exit_to_menu_after_net = false;
        let mut lobby_exit_to_menu = false;
        let mut relay_session_resumed = false;
        let mut relay_history_gap = false;
        let mut natural_closure = None;
        let mut natural_finish = None;
        let mut map_download_to_start = None;

        // Parked sockets only keep the session alive; their traffic is discarded.
        if let Some(parked) = self.net.parked_client.as_ref() {
            while parked.rx.try_recv().is_ok() {}
        }

        // Process network messages
        if let Some(c) = self.net.client.as_ref() {
            loop {
                let msg = match c.rx.try_recv() {
                    Ok(msg) => msg,
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        ws_disconnected = true;
                        break;
                    }
                };

                use sow_core::protocol::ServerMessage;
                let server_msg = match bincode::deserialize::<ServerMessage>(&msg) {
                    Ok(m) => m,
                    Err(e) => {
                        log::warn!(
                            "[DIAG NET ERROR] Failed to deserialize server message ({} bytes): {}",
                            msg.len(),
                            e
                        );
                        continue;
                    }
                };

                match server_msg {
                    ServerMessage::ExitRecorded {
                        account_id,
                        match_id,
                        closure_turn,
                        reason,
                    } => {
                        if self.sim.my_lobby_id == Some(match_id)
                            && self.progress_account_id.as_deref() == Some(account_id.as_str())
                        {
                            natural_closure = Some((closure_turn, reason));
                        }
                    }
                    ServerMessage::MatchFinished {
                        match_id,
                        terminal_turn,
                    } => {
                        if self.sim.my_lobby_id == Some(match_id) {
                            natural_finish = Some(terminal_turn);
                            if self.ui.app.phase == ClientPhase::Splash
                                && self.ui.app.splash_state.job
                                    == crate::ui::loading_screen::SplashJob::EnterGame
                            {
                                exit_to_menu_after_net = true;
                            }
                        }
                    }
                    ServerMessage::RelayTicket {
                        lobby_id,
                        player_id,
                        ticket,
                    } => {
                        if !self.ws_on_relay() {
                            // The orchestrator sends the ticket before Start sets the match IDs.
                            self.sim.relay_ticket = Some((lobby_id, player_id, ticket));
                        }
                    }
                    ServerMessage::RelayReconnectTicket {
                        lobby_id,
                        player_id,
                        ticket,
                    } => {
                        if self.ws_on_relay()
                            && self.sim.my_lobby_id == Some(lobby_id)
                            && self.sim.my_player_id == Some(player_id)
                        {
                            self.sim.relay_reconnect_ticket = Some(ticket);
                            self.ui.app.main_menu_state.is_connected = true;
                            relay_session_resumed = true;
                        }
                    }
                    ServerMessage::Start(start_msg) => {
                        if !start_msg.config.ranked_1v1 {
                            self.ui.app.main_menu_state.ranked_matchup = None;
                        } else if let Some(matchup) =
                            self.ui.app.main_menu_state.ranked_matchup.as_mut()
                        {
                            for player in &mut matchup.players {
                                if let Some(confirmed) = start_msg
                                    .players
                                    .iter()
                                    .find(|item| item.id == player.player_id)
                                {
                                    player.name = confirmed.name.clone();
                                    player.leader = Some(confirmed.leader);
                                }
                            }
                        }
                        crate::store_portals::track_product_event("match_loading_start");
                        log::info!(
                            "[CLIENT NET] Received ServerStartMessage! lobby_id={:?}, player_id={:?}, relay_port={:?}, relay_host={:?}",
                            start_msg.lobby_id,
                            start_msg.my_player_id,
                            start_msg.relay_port,
                            start_msg.relay_host
                        );
                        self.sync_portal_room(false);
                        let loader_leader = start_msg
                            .my_player_id
                            .and_then(|player_id| {
                                start_msg
                                    .players
                                    .iter()
                                    .find(|player| player.id == player_id)
                            })
                            .map(|player| player.leader);
                        let not_splash = self.ui.app.phase != crate::ClientPhase::Splash;
                        let wrong_job = self.ui.app.splash_state.job
                            != crate::ui::loading_screen::SplashJob::EnterGame;

                        if not_splash || wrong_job {
                            self.ui.app.phase = crate::ClientPhase::Splash;
                            self.ui
                                .app
                                .splash_state
                                .reset_anim(crate::ui::loading_screen::SplashJob::EnterGame);
                        }
                        self.ui.app.splash_state.loader_leader = loader_leader;
                        self.ui.app.splash_state.show_hero_briefing = !start_msg.config.tutorial;
                        self.ui.app.splash_state.use_random_art = !start_msg.config.tutorial
                            && self.ui.app.main_menu_state.prefer_random_leader;
                        self.ui.app.main_menu_state.is_waiting = false;
                        self.ui.app.main_menu_state.pending_join_lobby_id = None;
                        self.ui.app.main_menu_state.joined_lobby_id = None;
                        self.ui.app.main_menu_state.wait_timer_secs = 0.0;
                        self.ui.app.hud_state.sync_state = None;
                        self.net.game_ready_sent = false;
                        self.sim.relay_reconnect_ticket = None;
                        if start_msg.my_player_id.is_some() {
                            self.sim.my_player_id = start_msg.my_player_id;
                        }
                        self.sim.my_lobby_id = start_msg.lobby_id;

                        if let Some(relay_port) = start_msg.relay_port {
                            switch_to_relay = Some((relay_port, start_msg.relay_host.clone()));
                        }

                        self.tasks.engine_init_queued_msg = Some(*start_msg);
                        if switch_to_relay.is_some() {
                            break;
                        }
                    }
                    ServerMessage::Turn(turn_msg) => {
                        if self.ws_on_relay() {
                            if !self.ui.app.main_menu_state.is_connected {
                                continue;
                            }
                            let expected = self.sim.turn_queue.back()
                                .map(|turn| turn.turn_number)
                                .or(self.sim.last_turn_number)
                                .map_or(0, |turn| turn + 1);
                            let received = turn_msg.turn.turn_number;
                            if received < expected {
                                continue; // Reconnect can replay already queued or applied turns.
                            }
                            if received > expected {
                                log::warn!(
                                    "[CLIENT NET] relay history incomplete lobby={:?} expected_turn={expected} received_turn={received}",
                                    self.sim.my_lobby_id,
                                );
                                relay_history_gap = true;
                                break;
                            }
                        }
                        // NOTE(2026-08-22): per-turn [DIAG NET] logging
                        // disabled — added to diagnose the F-Stack relay
                        // lag report; at 10 Hz it logged EVERY turn and
                        // Chrome's console made DevTools-open sessions
                        // noticeably slower. Relay forensics exonerated
                        // the delivery path. Re-enable behind
                        // `crate::diag::enabled()` if needed.
                        self.sim.turn_queue.push_back(turn_msg.turn);
                        self.net.relay_response_due = None;
                        self.ui.app.hud_state.sync_state = None;
                    }
                    ServerMessage::SyncState(sync_msg) => {
                        self.ui.app.hud_state.sync_state = Some(sync_msg.clone());
                        if self.ui.app.main_menu_state.is_waiting {
                            self.ui.app.main_menu_state.wait_timer_secs = sync_msg.time_remaining;

                            if sync_msg.is_starting {
                                log::info!("[LOBBY] Server preparing match; waiting for Start");
                            }

                            // Update lobby player list in UI
                            let key = self
                                .sim
                                .my_lobby_id
                                .or(self.ui.app.main_menu_state.joined_lobby_id)
                                .or(self.ui.app.main_menu_state.pending_join_lobby_id);
                            if let Some(id) = key {
                                let kind = if self.ui.app.main_menu_state.in_private_match {
                                    sow_core::protocol::LobbyKind::Custom
                                } else {
                                    sow_core::protocol::LobbyKind::Matchmaking
                                };
                                apply_lobby_sync_state(
                                    &mut self.ui.app.main_menu_state,
                                    id,
                                    kind,
                                    &sync_msg,
                                );
                            }
                        }
                    }
                    ServerMessage::Pong { client_time } => {
                        let rtt = self.time.start_time.elapsed().as_secs_f64() - client_time;
                        self.net.current_ping_ms = Some((rtt * 1000.0) as u32);
                    }
                    ServerMessage::LobbiesBroadcast(broadcast) => {
                        if self.ws_on_relay() {
                            continue;
                        }
                        // Keep broadcasts out of match-loading splashes, but accept the initial
                        // snapshot during web ExitGame so the menu is ready before it appears.
                        let exiting_to_web_menu = self.ui.app.phase == ClientPhase::Splash
                            && self.ui.app.splash_state.job
                                == crate::ui::loading_screen::SplashJob::ExitGame;
                        if self.ui.app.phase != ClientPhase::Splash || exiting_to_web_menu {
                            apply_lobbies_broadcast(&mut self.ui.app.main_menu_state, &broadcast);
                        }

                        let maps_base = self.asset_config.maps_base.clone();
                        let maps_to_fetch = self
                            .ui
                            .app
                            .asset_loader
                            .get_assets_to_fetch(&self.ui.app.main_menu_state.lobbies);

                        for map_name in maps_to_fetch {
                            let url = crate::map_cache::download_url(&maps_base, &map_name);
                            let tx = self.tasks.map_tx.clone();
                            let map_name_for_closure = map_name.clone();
                            let request = ehttp::Request::get(&url);
                            let accumulated =
                                std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
                            let total_bytes = std::sync::Arc::new(std::sync::Mutex::new(0usize));
                            ehttp::streaming::fetch(
                                request,
                                move |result: ehttp::Result<ehttp::streaming::Part>| match result {
                                    Ok(ehttp::streaming::Part::Response(res)) => {
                                        if !res.ok {
                                            log::warn!(
                                                "Prefetch failed for {}",
                                                map_name_for_closure
                                            );
                                            let _ = tx.send(MapDownloadEvent::Error {
                                                map_name: map_name_for_closure.clone(),
                                                reason: format!("HTTP {}", res.status),
                                            });
                                            return std::ops::ControlFlow::Break(());
                                        }
                                        if let Some(length) = res
                                            .headers
                                            .get("content-length")
                                            .or_else(|| res.headers.get("Content-Length"))
                                            .and_then(|value| value.parse::<usize>().ok())
                                        {
                                            *total_bytes.lock().unwrap() = length;
                                        }
                                        std::ops::ControlFlow::Continue(())
                                    }
                                    Ok(ehttp::streaming::Part::Chunk(chunk)) => {
                                        if chunk.is_empty() {
                                            let final_bytes =
                                                std::mem::take(&mut *accumulated.lock().unwrap());
                                            let _ = tx.send(MapDownloadEvent::MapReady(
                                                map_name_for_closure.clone(),
                                                final_bytes,
                                            ));
                                            return std::ops::ControlFlow::Break(());
                                        }
                                        let mut bytes = accumulated.lock().unwrap();
                                        bytes.extend_from_slice(&chunk);
                                        let total = *total_bytes.lock().unwrap();
                                        if total > 0 {
                                            let progress =
                                                ((bytes.len() as f64 / total as f64) * 100.0) as u8;
                                            let _ = tx.send(MapDownloadEvent::Progress(
                                                map_name_for_closure.clone(),
                                                progress.min(99),
                                            ));
                                        }
                                        std::ops::ControlFlow::Continue(())
                                    }
                                    Err(error) => {
                                        let _ = tx.send(MapDownloadEvent::Error {
                                            map_name: map_name_for_closure.clone(),
                                            reason: error.to_string(),
                                        });
                                        std::ops::ControlFlow::Break(())
                                    }
                                },
                            );
                        }

                        if self.ui.app.main_menu_state.is_waiting {
                            let key = self
                                .sim
                                .my_lobby_id
                                .or(self.ui.app.main_menu_state.joined_lobby_id)
                                .or(self.ui.app.main_menu_state.pending_join_lobby_id);
                            if let Some(l_id) = key
                                && let Some(lobby) = broadcast.lobbies.iter().find(|l| l.id == l_id)
                                && lobby.is_counting_down
                            {
                                self.ui.app.main_menu_state.wait_timer_secs = lobby.timer_secs;
                            }
                        }
                    }
                    ServerMessage::VersionUpdate { version } => {
                        // Portal builds (CrazyGames and others) cannot update on demand.
                        // Detection is logged; the player keeps this client.
                        log::warn!(
                            "[VERSION] Server announced version {version}; keeping this client"
                        );
                    }
                    ServerMessage::RankedSearching { remaining_secs } => {
                        self.ui.app.main_menu_state.ranked_matchup = None;
                        self.ui.app.main_menu_state.ranked_search_active = true;
                        self.ui.app.main_menu_state.ranked_ffa_search_active = false;
                        self.ui.app.main_menu_state.ranked_search_remaining_secs = remaining_secs;
                    }
                    ServerMessage::ServerOwner {
                        release_id,
                        gameplay_identity,
                        reconnect_url,
                        maps_url,
                    } => {
                        self.net.lobby_owner_release_id = Some(release_id);
                        self.net.lobby_owner_ws_url = url::Url::parse(&reconnect_url)
                            .ok()
                            .filter(|url| matches!(url.scheme(), "ws" | "wss"))
                            .map(|url| url.to_string())
                            .filter(|url| !url.is_empty());
                        if !self.asset_config.local_map_preview
                            && let Ok(url) = url::Url::parse(&maps_url)
                            && matches!(url.scheme(), "http" | "https")
                        {
                            self.asset_config.maps_base = url.to_string();
                        }
                        let local_identity = crate::get_build_version();
                        if gameplay_identity != local_identity {
                            log::warn!(
                                "[VERSION] Server gameplay {gameplay_identity} differs from client \
                                 {local_identity}; online joins will be refused, local play continues"
                            );
                        }
                    }
                    ServerMessage::LobbyClosed(closed) => {
                        if self.sim.my_lobby_id != Some(closed.lobby_id)
                            && self.ui.app.main_menu_state.joined_lobby_id != Some(closed.lobby_id)
                        {
                            continue;
                        }
                        log::warn!("Lobby {} closed: {}", closed.lobby_id, closed.reason);
                        self.ui.app.hud_state.sync_state = None;
                        // Preserve the registered match identity until the common
                        // return owner captures it for the server receipt.
                        if closed.reason == "RANKED_CANCELLED" {
                            clear_lobby_snapshot(&mut self.ui.app.main_menu_state);
                            let menu = &mut self.ui.app.main_menu_state;
                            menu.joined_lobby_id = None;
                            menu.pending_join_lobby_id = None;
                            menu.in_private_match = false;
                            menu.is_lobby_host = false;
                            menu.my_player_id = None;
                            menu.ranked_search_active = false;
                            menu.ranked_ffa_search_active = false;
                            menu.ranked_search_remaining_secs = 0;
                            menu.is_waiting = false;
                            self.ui.app.phase = ClientPhase::MainMenu;
                            self.sim.my_lobby_id = None;
                            self.sim.my_player_id = None;
                            self.sim.relay_ticket = None;
                            self.join_matchmaking = false;
                            self.net.relay_handoff_done = false;
                        } else if closed.reason == "RANKED_REQUEUE" {
                            clear_lobby_snapshot(&mut self.ui.app.main_menu_state);
                            let menu = &mut self.ui.app.main_menu_state;
                            menu.joined_lobby_id = None;
                            menu.pending_join_lobby_id = None;
                            menu.in_private_match = false;
                            menu.is_lobby_host = false;
                            menu.my_player_id = None;
                            menu.ranked_search_active = true;
                            menu.ranked_ffa_search_active = false;
                            menu.ranked_search_remaining_secs = 0;
                            menu.is_waiting = true;
                            self.ui.app.phase = ClientPhase::MainMenu;
                            self.sim.my_lobby_id = None;
                            self.sim.my_player_id = None;
                            self.sim.relay_ticket = None;
                            self.net.relay_handoff_done = false;
                        } else if closed.reason.contains("Requeueing") {
                            log::info!("Auto-requeueing to a new lobby...");
                            clear_lobby_snapshot(&mut self.ui.app.main_menu_state);
                            self.ui.app.main_menu_state.joined_lobby_id = None;
                            self.ui.app.main_menu_state.pending_join_lobby_id = None;
                            self.ui.app.main_menu_state.in_private_match = false;
                            self.ui.app.main_menu_state.is_lobby_host = false;
                            self.ui.app.main_menu_state.my_player_id = None;
                            self.ui.app.phase = ClientPhase::MainMenu;
                            self.ui.app.main_menu_state.is_waiting = true;
                            let join_msg = self.make_join_message(None, false, None, None);
                            if let Some(join_msg) = join_msg
                                && let Ok(data) = bincode::serialize(&join_msg)
                            {
                                c.send(data);
                                self.join_waiting_for_identity = false;
                            } else {
                                self.join_waiting_for_identity = true;
                            }
                        } else if matches!(
                            closed.reason.as_str(),
                            "HOST_LEFT" | "KICKED" | "BANNED"
                        ) {
                            let preserve_lobby_socket = self.ui.app.phase == ClientPhase::MainMenu;
                            let mm = &mut self.ui.app.main_menu_state;
                            mm.notice = Some(match closed.reason.as_str() {
                                "KICKED" => crate::LobbyNotice::Kicked,
                                "BANNED" => crate::LobbyNotice::Banned,
                                _ => crate::LobbyNotice::HostLeft,
                            });
                            mm.notice_at = None;
                            if preserve_lobby_socket {
                                lobby_exit_to_menu = true;
                            } else {
                                exit_to_menu_after_net = true;
                            }
                        } else {
                            if self.ui.app.phase == ClientPhase::MainMenu {
                                lobby_exit_to_menu = true;
                            } else {
                                exit_to_menu_after_net = true;
                            }
                        }
                    }
                    ServerMessage::JoinFailed(fail) => {
                        if fail.reason == "SERVER_DRAINING" {
                            log::info!(
                                "[LOBBY] Owner generation drained; retrying the request at the active server"
                            );
                            self.net.ws_url = self.net.orchestrator_url.clone();
                            self.ui.app.main_menu_state.server_address = self.net.ws_url.clone();
                            self.ui.app.main_menu_state.is_connected = false;
                            self.ui.app.main_menu_state.is_connecting = false;
                            self.ui.app.main_menu_state.error_message = None;
                            self.net.client = None;
                            self.net.lobby_owner_release_id = None;
                            self.net.lobby_owner_ws_url = None;
                            self.net.lobby_owner_reconnect_failures = 0;
                            self.net.ws_connect_fail_backoff_ms = 400;
                            self.net.ws_connect_failure_count = 0;
                            self.net.ws_last_connect_error = None;
                            self.net.ws_last_connect_log_at = None;
                            self.net.ws_connect_not_before =
                                web_time::Instant::now() + web_time::Duration::from_millis(500);
                            self.join_waiting_for_identity = true;
                            crate::web_menu::wake_event_loop_after(500);
                            break;
                        }
                        let reconnect_failed = self.ui.app.main_menu_state.is_waiting
                            && self.ui.app.main_menu_state.pending_join_lobby_id.is_some();
                        self.ui.app.main_menu_state.ranked_matchup = None;
                        let reason_category = match fail.reason.as_str() {
                            "VERSION_MISMATCH" => "version_mismatch",
                            "IDENTITY_OR_LEADER_UNAVAILABLE" => "identity_unavailable",
                            "RANKED_ACCOUNT_REQUIRED" => "account_required",
                            "INVALID_RANKED_REQUEST" => "invalid_request",
                            "RANKED_QUEUE_UNAVAILABLE" | "RANKED_MATCH_PREPARATION_FAILED" => {
                                "matchmaking_unavailable"
                            }
                            "BANNED" => "access_denied",
                            "Wrong password" => "wrong_password",
                            "Lobby is full" => "lobby_full",
                            "Unsupported custom game mode"
                            | "Cannot host private room with a target lobby" => "invalid_request",
                            _ => "lobby_unavailable",
                        };
                        crate::store_portals::track_product_event_with(
                            "lobby_join_failed",
                            &serde_json::json!({
                                "mode": self.portal_match_mode,
                                "wait_bucket": crate::store_portals::wait_bucket(self.portal_join_started_at.take()),
                                "reason_category": reason_category,
                            }),
                        );
                        log::warn!("[JOIN] Failed: {}", fail.reason);
                        crate::store_portals::left_room();
                        self.join_matchmaking = false;
                        self.join_public_matchmaking = false;
                        self.join_ranked_ffa = false;
                        self.join_waiting_for_identity = false;
                        let menu = &mut self.ui.app.main_menu_state;
                        menu.is_waiting = false;
                        menu.ranked_search_active = false;
                        menu.ranked_ffa_search_active = false;
                        menu.ranked_search_remaining_secs = 0;
                        menu.pending_join_lobby_id = None;
                        menu.joined_lobby_id = None;
                        menu.is_lobby_host = false;
                        menu.my_player_id = None;
                        menu.in_private_match = false;
                        if reconnect_failed {
                            menu.error_message = None;
                            menu.notice = Some(crate::LobbyNotice::HostLeft);
                            menu.notice_at = None;
                            self.net.ws_url = self.net.orchestrator_url.clone();
                            menu.server_address = self.net.ws_url.clone();
                            self.net.lobby_owner_release_id = None;
                            self.net.lobby_owner_ws_url = None;
                            self.net.lobby_owner_reconnect_failures = 0;
                            self.net.client = None;
                            menu.is_connected = false;
                            break;
                        } else if fail.reason == "BANNED" {
                            menu.error_message = None;
                            menu.notice = Some(crate::LobbyNotice::Banned);
                            menu.notice_at = None;
                        } else {
                            menu.error_message = Some(crate::ui::UiText::new("menu.join_failed"));
                            menu.notice = None;
                        }
                    }
                    ServerMessage::JoinAck(ack) => {
                        self.ui.app.main_menu_state.ranked_search_active = false;
                        self.ui.app.main_menu_state.ranked_ffa_search_active = false;
                        self.ui.app.main_menu_state.ranked_search_remaining_secs = 0;
                        let wait_bucket =
                            crate::store_portals::wait_bucket(self.portal_join_started_at.take());
                        let mode = self.portal_match_mode;
                        if self.join_matchmaking
                            || self.join_public_matchmaking
                            || self.join_ranked_ffa
                        {
                            crate::store_portals::track_product_event_with(
                                "matchmaking_joined",
                                &serde_json::json!({ "mode": mode, "wait_bucket": wait_bucket }),
                            );
                        }
                        self.join_public_matchmaking = false;
                        self.join_ranked_ffa = false;
                        crate::store_portals::track_product_event_with(
                            "lobby_joined",
                            &serde_json::json!({ "mode": mode, "wait_bucket": wait_bucket }),
                        );
                        log::info!(
                            "[LOBBY] Joined lobby {} as player {} (map: {})",
                            ack.lobby_id,
                            ack.player_id,
                            ack.map_name
                        );
                        if self.ui.app.main_menu_state.is_lobby_host
                            && ack.lobby_info.kind == sow_core::protocol::LobbyKind::Custom
                        {
                            let auto_start = sow_core::protocol::ClientMessage::SetCustomLobbyAutoStartWhenFull {
                                lobby_id: ack.lobby_id,
                                player_id: ack.player_id,
                                enabled: self
                                    .ui
                                    .app
                                    .main_menu_state
                                    .custom_game_auto_start_when_full,
                            };
                            if let Ok(bytes) = bincode::serialize(&auto_start) {
                                c.send(bytes);
                            }
                        }
                        self.sim.my_lobby_id = Some(ack.lobby_id);
                        self.sim.my_player_id = Some(ack.player_id);
                        self.ui.app.main_menu_state.my_player_id = Some(ack.player_id);
                        self.ui.app.main_menu_state.joined_lobby_id = Some(ack.lobby_id);
                        self.ui.app.main_menu_state.pending_join_lobby_id = None;
                        self.ui.app.main_menu_state.is_waiting = true;
                        self.ui.app.main_menu_state.go_home();
                        self.ui.app.main_menu_state.in_private_match = ack.is_private;
                        seed_joined_lobby_entry(&mut self.ui.app.main_menu_state, &ack);
                        self.sync_portal_room(true);

                        let map_name = crate::ui::asset_loader::AssetLoader::map_key(&ack.map_name);
                        self.ui.app.main_menu_state.downloading_map_name = Some(map_name.clone());

                        if self.ui.app.asset_loader.restore_cached_map(&map_name) {
                            log::info!("Map already cached, skipping download.");
                            self.ui.app.main_menu_state.cached_map =
                                self.ui.app.asset_loader.take_map(&map_name);
                            self.ui.app.main_menu_state.is_downloading_map = false;
                            self.ui.app.main_menu_state.map_download_progress = 100;
                            self.ui.app.main_menu_state.map_download_error = None;
                            c.send(
                                bincode::serialize(
                                    &sow_core::protocol::ClientMessage::MapDownloadProgress {
                                        lobby_id: ack.lobby_id,
                                        player_id: ack.player_id,
                                        progress: 100,
                                    },
                                )
                                .unwrap(),
                            );
                            let ready = sow_core::protocol::ClientMessage::LobbyReady {
                                lobby_id: ack.lobby_id,
                                player_id: ack.player_id,
                            };
                            c.send(bincode::serialize(&ready).unwrap());
                        } else {
                            map_download_to_start = Some(map_name);
                        }
                    }
                }
            } // end loop
        } // end if !ws_disconnected
        // end if let Some(c)

        if let Some(map_name) = map_download_to_start {
            self.start_map_download(map_name);
        }

        self.handle_result_notifications(natural_closure, natural_finish);
        ProcessWsResult {
            ws_disconnected,
            switch_to_relay,
            exit_to_menu_after_net,
            lobby_exit_to_menu,
            relay_session_resumed,
            relay_history_gap,
        }
    }

    pub(crate) fn handle_result_notifications(
        &mut self,
        natural_closure: Option<(u64, sow_core::protocol::ExitReason)>,
        natural_finish: Option<u64>,
    ) {
        if natural_closure.is_some() || natural_finish.is_some() {
            if !self
                .menu_return
                .as_ref()
                .is_some_and(|c| c.preparation_only)
            {
                self.prepare_match_result(natural_finish.unwrap_or(0));
            }
            if let Some(context) = &mut self.menu_return {
                context.exit_recorded = true;
                context.match_finished |= natural_finish.is_some();
            }
            self.save_menu_return_context();
            if let Some((turn, reason)) = natural_closure {
                log::info!("[exit-timing] natural closure turn={turn} reason={reason:?}");
            }
            if let Some(turn) = natural_finish {
                log::info!("[exit-timing] match finished turn={turn}; retaining endgame panel");
            }
        }
    }
}
