use crate::ClientPhase;
use crate::app::SowApp;
use crate::spawn_sow_client_connect;
use web_time::{Duration, Instant};

mod messages;

const RELAY_RECOVERY_MS: u64 = 10_000;
const RELAY_ENTRY_MS: u64 = sow_data::MATCH_ENTRY_GRACE_SECS * 1_000;
const RELAY_ADMISSION_ACK_MS: u64 = 4_000;

impl SowApp {
    pub fn update_net(&mut self, now: Instant) {
        self.poll_portal_intents();

        #[cfg(target_arch = "wasm32")]
        {
            let doc_visible = web_sys::window()
                .and_then(|w| w.document())
                .map(|d| d.visibility_state() == web_sys::VisibilityState::Visible)
                .unwrap_or(true);
            if doc_visible && !self.wasm_doc_was_visible {
                self.net.ws_reconnect_after_resume = true;
                if self.ui.app.phase == crate::ClientPhase::MainMenu
                    && !self.pending_reward_receipt_ids.is_empty()
                {
                    self.reward_profile_retry_at = Some(now);
                    self.fetch_cloud_progress();
                }
            }
            self.wasm_doc_was_visible = doc_visible;
        }

        if self.net.ws_reconnect_after_resume {
            self.net.ws_reconnect_after_resume = false;
            self.net.ws_connect_not_before = self.net.ws_connect_not_before.min(now);
        }

        if matches!(
            self.ui.app.phase,
            crate::ClientPhase::MainMenu | crate::ClientPhase::Splash
        ) {
            self.fetch_map_catalog_if_needed();
        }

        // No fake map download simulation! Progress is real!

        while let Ok((url, res)) = self.net.connect_rx.try_recv() {
            // A connection started before leaving may finish after the target
            // changed. Its result must never replace the menu connection.
            if url != self.ui.app.main_menu_state.server_address {
                continue;
            }
            self.net.pending_relay_connect = None;
            match res {
                Ok(client) => {
                    if self.net.is_offline {
                        log::info!(
                            "[CLIENT NET] Closing connection that finished during an offline match"
                        );
                        self.ui.app.main_menu_state.is_connecting = false;
                        continue;
                    }
                    self.ui.app.main_menu_state.is_connected = !self.ws_on_relay();
                    self.ui.app.main_menu_state.is_connecting = false;
                    if !self.ws_on_relay() {
                        self.reset_ws_reconnect("orchestrator");
                    }
                    if self.net.lobby_owner_ws_url.as_deref() == Some(url.as_str()) {
                        self.net.lobby_owner_reconnect_failures = 0;
                    }
                    if self.ws_on_relay() {
                        self.net.load_telemetry.mark_relay_connected();
                        self.net.load_telemetry.mark_ready_sent();
                        self.wait_for_relay_response(RELAY_ADMISSION_ACK_MS);
                    } else {
                        if let Ok(bytes) = bincode::serialize(
                            &sow_core::protocol::ClientMessage::RequestServerOwner,
                        ) {
                            client.send(bytes);
                        }
                        if self.ui.app.phase == crate::ClientPhase::Playing {
                            log::info!(
                                "Orchestrator reconnected while the relay session is active"
                            );
                        } else if self.ui.app.main_menu_state.host_private_pending {
                            log::info!("Hosting private lobby from portal instant");
                            let join_msg = self.make_join_message(None, true, None, None);
                            if let Some(join_msg) = join_msg
                                && let Ok(json) = bincode::serialize(&join_msg)
                            {
                                client.send(json);
                                self.ui.app.main_menu_state.host_private_pending = false;
                                self.ui.app.main_menu_state.is_waiting = true;
                            } else {
                                self.join_waiting_for_identity = true;
                            }
                        } else if let Some(id) = self.ui.app.main_menu_state.pending_join_lobby_id {
                            if self.ui.app.main_menu_state.is_waiting
                                && self.ui.app.main_menu_state.joined_lobby_id.is_none()
                                && (self.progress_account_id.is_some() || self.net.is_offline)
                            {
                                log::info!("Joining lobby {} from portal invite", id);
                                let password =
                                    Some(self.ui.app.main_menu_state.custom_game_password.clone())
                                        .filter(|password| !password.is_empty());
                                let join_msg =
                                    self.make_join_message(Some(id), false, None, password);
                                if let Some(join_msg) = join_msg
                                    && let Ok(json) = bincode::serialize(&join_msg)
                                {
                                    client.send(json);
                                    self.join_waiting_for_identity = false;
                                } else {
                                    self.join_waiting_for_identity = true;
                                }
                            }
                        } else if self.join_waiting_for_identity
                            && self.ui.app.main_menu_state.is_waiting
                            && self.ui.app.main_menu_state.joined_lobby_id.is_none()
                            && (self.progress_account_id.is_some() || self.net.is_offline)
                        {
                            let join_msg = self.make_join_message(
                                None,
                                self.ui.app.main_menu_state.custom_game_is_private,
                                (!self.join_matchmaking && !self.join_public_matchmaking).then(
                                    || self.ui.app.main_menu_state.custom_game_config.clone(),
                                ),
                                Some(self.ui.app.main_menu_state.custom_game_password.clone())
                                    .filter(|password| !password.is_empty()),
                            );
                            if let Some(join_msg) = join_msg
                                && let Ok(json) = bincode::serialize(&join_msg)
                            {
                                client.send(json);
                                self.join_waiting_for_identity = false;
                            } else {
                                self.join_waiting_for_identity = true;
                            }
                        }
                    }
                    self.net.client = Some(client);
                }
                Err(e) => {
                    let attempt_on_relay = self.ws_on_relay();
                    self.ui.app.main_menu_state.is_connected = false;
                    self.ui.app.main_menu_state.is_connecting = false;
                    if attempt_on_relay && !self.net.is_offline {
                        // Transport retries cannot decide that a player abandoned.
                        self.observe_disconnected_match();
                    } else {
                        if self.net.lobby_owner_ws_url.as_deref() == Some(url.as_str())
                            && self.ui.app.main_menu_state.pending_join_lobby_id.is_some()
                        {
                            self.net.lobby_owner_reconnect_failures =
                                self.net.lobby_owner_reconnect_failures.saturating_add(1);
                            if self.net.lobby_owner_reconnect_failures >= 5 {
                                log::warn!(
                                    "[LOBBY] Owner release unreachable; checking active server for lobby closure"
                                );
                                self.net.ws_url = self.net.orchestrator_url.clone();
                                self.ui.app.main_menu_state.server_address =
                                    self.net.ws_url.clone();
                                self.net.lobby_owner_reconnect_failures = 0;
                            }
                        }
                    }
                    self.schedule_ws_reconnect(now, &format!("connect failed: {e}"), &url);
                }
            }
        }

        let messages::ProcessWsResult {
            mut ws_disconnected,
            switch_to_relay,
            exit_to_menu_after_net,
            lobby_exit_to_menu,
            relay_session_resumed,
            relay_history_gap,
        } = self.process_ws_messages();

        if relay_history_gap {
            self.return_from_relay_failure("menu.connection_lost");
            return;
        }

        if self.finished_relay_match() {
            ws_disconnected = false;
            self.net.client = None;
            self.ui.app.main_menu_state.is_connecting = false;
        }

        if relay_session_resumed && !ws_disconnected {
            self.net.relay_retry_until = None;
            self.net.relay_response_due = None;
            self.reset_ws_reconnect("relay ticket");
            self.clear_disconnect_observation();
        }

        if lobby_exit_to_menu {
            self.finish_lobby_exit_to_main_menu();
        }

        if exit_to_menu_after_net {
            if self.ws_on_relay() {
                self.return_from_relay_failure("menu.match_ended");
            } else {
                self.begin_relay_closed_return();
            }
            return;
        }

        if let Some((relay_port, relay_host)) = switch_to_relay {
            self.net.relay_handoff_done = true;
            self.net.load_telemetry.reset_for_relay_handoff();
            self.reset_ws_reconnect("relay handoff");
            self.start_relay_recovery_window(now);
            log::info!(
                "[CLIENT NET] Handoff from Master Orchestrator -> Game Relay on port {} (host {:?})",
                relay_port,
                relay_host
            );

            if let Some(url) = url::Url::parse(&self.net.orchestrator_url)
                .ok()
                .and_then(|url| sow_net::relay_url(&url, relay_host.as_deref(), relay_port))
            {
                self.net.ws_url = url.into();
            } else {
                self.return_from_relay_failure("menu.connection_lost");
                return;
            }

            log::info!("[CLIENT NET] Handoff URL resolved to: {}", self.net.ws_url);
            self.net.client = None; // Drop orchestrator connection
            self.net.current_ping_ms = None;
            self.ui.app.main_menu_state.is_connected = false;
            self.ui.app.main_menu_state.is_connecting = false;
            self.ui.app.main_menu_state.server_address = self.net.ws_url.clone();
            ws_disconnected = false;

            // Clear stale connections
            while self.net.connect_rx.try_recv().is_ok() {
                log::info!("Purged stale connection from channel during handoff to relay");
            }

            self.net.ws_connect_not_before = now; // Ensure no backoff delays are active for retries
        }

        let response_overdue = self
            .net
            .relay_response_due
            .is_some_and(|deadline| now >= deadline);
        if !ws_disconnected && response_overdue && self.ui.app.main_menu_state.is_connected {
            log::warn!(
                "[CLIENT NET] relay sent no first turn lobby={:?}",
                self.sim.my_lobby_id
            );
            self.return_from_relay_failure("menu.connection_lost");
            return;
        }
        if ws_disconnected || response_overdue {
            let failed_endpoint = self.ui.app.main_menu_state.server_address.clone();
            let closed_on_relay = self.ws_on_relay();
            let close_info = self
                .net
                .client
                .as_ref()
                .and_then(|client| client.close_info());
            let cause = close_info
                .as_ref()
                .map(|close| format!("WebSocket closed: {}", close.describe()))
                .unwrap_or_else(|| {
                    if response_overdue {
                        "relay did not confirm admission".into()
                    } else {
                        "WebSocket receive channel closed without CloseEvent".into()
                    }
                });
            self.net.client = None;
            self.net.current_ping_ms = None;
            self.net.relay_response_due = None;
            self.ui.app.main_menu_state.is_connected = false;
            self.ui.app.main_menu_state.is_connecting = false;

            if closed_on_relay && !self.net.is_offline {
                if let Some(close) = close_info.as_ref() {
                    let match_ended = matches!(
                        close.reason.as_str(),
                        "relay match finalized" | "lobby no longer registered"
                    );
                    if match_ended || close.code == 1008 {
                        log::warn!(
                            "[CLIENT NET] relay closed lobby={:?} cause={cause}",
                            self.sim.my_lobby_id
                        );
                        let notice = if match_ended {
                            "menu.match_ended"
                        } else {
                            "menu.connection_lost"
                        };
                        self.return_from_relay_failure(notice);
                        return;
                    }
                }
                self.net.game_ready_sent = false;
                self.start_relay_recovery_window(now);
                self.observe_disconnected_match();
            } else if self.ui.app.main_menu_state.is_waiting
                && let Some(lobby_id) = self.ui.app.main_menu_state.joined_lobby_id
                && !self.net.relay_handoff_done
            {
                log::info!("[LOBBY] Reconnecting to owner of waiting lobby {lobby_id}");
                self.ui.app.main_menu_state.pending_join_lobby_id = Some(lobby_id);
                self.ui.app.main_menu_state.joined_lobby_id = None;
                self.ui.app.main_menu_state.my_player_id = None;
                self.sim.my_lobby_id = None;
                self.sim.my_player_id = None;
                self.join_waiting_for_identity = true;
                self.net.lobby_owner_reconnect_failures = 0;
                self.net.ws_url = self
                    .net
                    .lobby_owner_ws_url
                    .clone()
                    .unwrap_or_else(|| self.net.orchestrator_url.clone());
                self.ui.app.main_menu_state.server_address = self.net.ws_url.clone();
            } else if self.ui.app.phase != ClientPhase::Splash {
                log::info!("[CLIENT NET] Disconnected outside match; reconnecting to orchestrator");
                self.net.ws_url = self.net.orchestrator_url.clone();
                self.ui.app.main_menu_state.server_address = self.net.ws_url.clone();
            }
            if !self.net.is_offline {
                self.schedule_ws_reconnect(now, &cause, &failed_endpoint);
            }
        }

        if self
            .net
            .relay_retry_until
            .is_some_and(|deadline| now >= deadline)
        {
            log::warn!(
                "[CLIENT NET] relay recovery expired lobby={:?}",
                self.sim.my_lobby_id
            );
            self.return_from_relay_failure("menu.connection_lost");
            return;
        }

        if self.ui.app.main_menu_state.is_connected
            && (relay_session_resumed
                || (self.ui.app.phase == crate::ClientPhase::Playing
                    && now.duration_since(self.net.last_ping_time) >= Duration::from_secs(1)))
        {
            if let Some(client) = self.net.client.as_ref() {
                let ping = sow_core::protocol::ClientMessage::Ping {
                    client_time: self.time.start_time.elapsed().as_secs_f64(),
                };
                if let Ok(data) = bincode::serialize(&ping) {
                    client.send(data);
                    self.net.last_ping_time = now;
                }
            }
        }

        let allow_ws_spawn = self.wasm_doc_was_visible;

        if allow_ws_spawn
            && !self.finished_relay_match()
            && self.net.client.is_none()
            && !self.ui.app.main_menu_state.is_connecting
            && now >= self.net.ws_connect_not_before
            && !self.net.is_offline
        {
            let on_relay = self.ws_on_relay();
            let admission = if on_relay {
                let Some(admission) = self.relay_admission() else {
                    log::warn!(
                        "[CLIENT NET] missing relay ticket lobby={:?}",
                        self.sim.my_lobby_id
                    );
                    self.return_from_relay_failure("menu.connection_lost");
                    return;
                };
                Some(admission)
            } else {
                None
            };
            self.ui.app.main_menu_state.is_connecting = true;
            let url = self.ui.app.main_menu_state.server_address.clone();
            let attempt = spawn_sow_client_connect(url, &self.net.connect_tx, admission);
            self.net.pending_relay_connect = on_relay.then_some(attempt);
        }
    }

    pub(crate) fn wait_for_relay_response(&mut self, timeout_ms: u64) {
        self.net.relay_response_due = Some(Instant::now() + Duration::from_millis(timeout_ms));
        crate::web_menu::wake_event_loop_after(timeout_ms);
    }

    fn start_relay_recovery_window(&mut self, now: Instant) {
        if self.net.relay_retry_until.is_none() {
            let timeout_ms = if self.sim.relay_reconnect_ticket.is_some() {
                RELAY_RECOVERY_MS
            } else {
                RELAY_ENTRY_MS
            };
            self.net.relay_retry_until = Some(now + Duration::from_millis(timeout_ms));
            crate::web_menu::wake_event_loop_after(timeout_ms);
        }
    }

    fn schedule_ws_reconnect(&mut self, now: Instant, cause: &str, failed_endpoint: &str) {
        let cap_ms = if self.ws_on_relay() { 1_500 } else { 30_000 };
        let retry_in_ms = self.net.ws_connect_fail_backoff_ms.clamp(250, cap_ms);
        self.net.ws_connect_fail_backoff_ms = retry_in_ms.saturating_mul(2).min(cap_ms);
        self.net.ws_connect_failure_count = self.net.ws_connect_failure_count.saturating_add(1);

        let reason_key = cause
            .find("code=")
            .map(|index| {
                cause[index..]
                    .split(" connection_ms=")
                    .next()
                    .unwrap_or(&cause[index..])
            })
            .unwrap_or(cause);
        let reason_changed = self.net.ws_last_connect_error.as_deref() != Some(reason_key);
        let log_due = self.net.ws_last_connect_log_at.map_or(true, |last| {
            now.duration_since(last) >= Duration::from_secs(30)
        });
        if self.net.ws_connect_failure_count == 1 || reason_changed || log_due {
            log::warn!(
                "[CLIENT NET] reconnect pending from={} retry_endpoint={} phase={:?} lobby={:?} ping_ms={:?} attempt={} retry_in_ms={} cause={:?}",
                failed_endpoint,
                self.ui.app.main_menu_state.server_address,
                self.ui.app.phase,
                self.sim.my_lobby_id,
                self.net.current_ping_ms,
                self.net.ws_connect_failure_count,
                retry_in_ms,
                cause
            );
            self.net.ws_last_connect_error = Some(reason_key.to_owned());
            self.net.ws_last_connect_log_at = Some(now);
        }

        self.net.ws_connect_not_before = now + Duration::from_millis(retry_in_ms);
        crate::web_menu::wake_event_loop_after(retry_in_ms);
    }

    fn reset_ws_reconnect(&mut self, via: &str) {
        if self.net.ws_connect_failure_count > 0 {
            log::info!(
                "[CLIENT NET] connection recovered via={} lobby={:?} after {} failed attempts",
                via,
                self.sim.my_lobby_id,
                self.net.ws_connect_failure_count
            );
        }
        self.net.ws_connect_fail_backoff_ms = 400;
        self.net.ws_connect_failure_count = 0;
        self.net.ws_last_connect_error = None;
        self.net.ws_last_connect_log_at = None;
    }
}
