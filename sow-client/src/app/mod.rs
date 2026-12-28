pub(crate) mod ability_burst;
mod account;
pub(crate) mod audio;
mod bootstrap;
mod gpu;
mod progress;
pub(crate) mod sfx;
mod state;
pub(crate) mod streaks;

pub use state::*;

impl SowApp {
    pub fn update(&mut self, _event_loop: &dyn winit::event_loop::ActiveEventLoop) {
        self.check_surface();

        let now = web_time::Instant::now();
        self.ui.naval_fx_left = NAVAL_FX_PER_UPDATE;
        self.sfx
            .set_client_active(self.ui.app.phase == crate::ClientPhase::Playing);
        #[cfg(target_arch = "wasm32")]
        self.process_web_menu_commands();
        self.update_net(now);
        self.update_assets();
        self.update_loader();
        if self.ui.app.phase == crate::ClientPhase::Playing {
            self.send_game_ready_if_needed();
        }
        self.poll_reward_profile_sync(now);
        self.poll_identity_profile_retry(now);
        self.poll_profile_actions(now);
        self.poll_pointer_hold();
        let sim_started_at = crate::diag::startup_perf_timer();
        self.update_sim(now);
        if let Some(started_at) = sim_started_at {
            crate::diag::record_startup_perf(crate::diag::StartupMetric::UpdateSim, started_at);
        }
        crate::diag::finish_startup_perf_window_if_due(now);
        if self.ui.app.phase != crate::ClientPhase::Playing {
            crate::web_menu::publish_state(self);
        }
        self.update_upgrade_progress_sfx(now);
        self.play_due_cascade_sound(now);
        self.present_routine_feedback(now);
        self.sfx.flush_frame();
    }

    fn present_routine_feedback(&mut self, now: web_time::Instant) {
        if self.ui.app.phase != crate::ClientPhase::Playing {
            return;
        }
        let Some(feedback) = self.ui.routine_feedback.pop_ready(now) else {
            return;
        };
        let tile = match feedback {
            RoutineFeedback::Trade { tile, .. } | RoutineFeedback::BuildingReady { tile, .. } => {
                tile
            }
        };
        let map_w = self.sim.map_w.max(1);
        let world = [(tile % map_w) as f32 + 0.5, (tile / map_w) as f32 + 0.5];
        let spatial = self.spatial_sound_params(world[0], world[1]);
        match feedback {
            RoutineFeedback::Trade {
                gold, from_cart, ..
            } => {
                self.sfx
                    .play_trade_delivered(now, gold as f32, from_cart, spatial);
            }
            RoutineFeedback::BuildingReady { kind, .. } => {
                self.sfx
                    .play_completion(now, crate::building_sound_kind(kind), spatial);
            }
        }
    }

    fn play_due_cascade_sound(&mut self, now: web_time::Instant) {
        if self.ui.app.phase != crate::ClientPhase::Playing || self.sim.paused {
            return;
        }
        let Some(callout) = self
            .ui
            .world_feedback
            .iter_mut()
            .find_map(|notice| match notice {
                WorldFeedback::Callout(c) if c.sound_pending && now >= c.start_time => Some(c),
                _ => None,
            })
        else {
            return;
        };
        callout.sound_pending = false;
        if now.duration_since(callout.start_time).as_secs_f32() < 0.30 {
            let [wx, wy] = callout.world;
            let step = callout.chain_step;
            let kind = callout.kind;
            let milestone = callout.milestone;
            let is_defense_combo = callout
                .attack_combo
                .is_some_and(|combo| combo.posture.is_defense());
            let spatial = self.spatial_sound_params(wx, wy);
            if kind.is_kill_streak() {
                self.sfx.play_kill_streak(now, step, spatial);
            } else if kind == CascadeCalloutKind::NavalStreak {
                self.sfx.play_streak_stinger(
                    now,
                    crate::app::audio::StreakStingerKind::Naval,
                    step,
                    spatial,
                );
            } else if kind == CascadeCalloutKind::NuclearStreak {
                self.sfx.play_streak_stinger(
                    now,
                    crate::app::audio::StreakStingerKind::Nuclear,
                    step,
                    spatial,
                );
            } else if kind == CascadeCalloutKind::UpgradeStreak {
                self.sfx.play_streak_stinger(
                    now,
                    crate::app::audio::StreakStingerKind::Upgrade,
                    step,
                    spatial,
                );
            } else if kind == CascadeCalloutKind::StructureCaptureStreak {
                self.sfx.play_streak_stinger(
                    now,
                    crate::app::audio::StreakStingerKind::Capture,
                    step,
                    spatial,
                );
            } else if kind == CascadeCalloutKind::LandingStreak {
                self.sfx.play_streak_stinger(
                    now,
                    crate::app::audio::StreakStingerKind::Landing,
                    step,
                    spatial,
                );
            } else if kind == CascadeCalloutKind::AttackCombo {
                let stinger = if is_defense_combo {
                    crate::app::audio::StreakStingerKind::ComboDefense
                } else {
                    crate::app::audio::StreakStingerKind::ComboOffense
                };
                self.sfx.play_streak_stinger(now, stinger, step, spatial);
            } else if kind == CascadeCalloutKind::Advance {
                if milestone {
                    self.sfx.play_streak_stinger(
                        now,
                        crate::app::audio::StreakStingerKind::TerritoryAdvance,
                        step,
                        spatial,
                    );
                } else {
                    let coastal = self.is_coastal_world_pos(wx, wy);
                    self.sfx.play_land_expand(now, coastal, spatial);
                }
            } else {
                self.sfx.play_cascade(now, step, spatial);
            }
            if kind == CascadeCalloutKind::Surge {
                self.ui
                    .trigger_viewport_alert(ViewportAlertKind::ConquerPlayer);
            }
        }
    }

    pub(crate) fn send_game_ready_if_needed(&mut self) {
        if self.net.is_offline
            || !self.ws_on_relay()
            || !self.ui.app.main_menu_state.is_connected
            || self.net.game_ready_sent
        {
            return;
        }
        let (Some(client), Some(lobby_id), Some(player_id)) = (
            self.net.client.as_ref(),
            self.sim.my_lobby_id,
            self.sim.my_player_id,
        ) else {
            return;
        };
        let message = sow_core::protocol::ClientMessage::GameReady {};
        if let Ok(frame) = bincode::serialize(&message) {
            client.send(frame);
            self.net.game_ready_sent = true;
            if self.sim.last_turn_number.is_none() && self.sim.turn_queue.is_empty() {
                self.wait_for_relay_response((sow_data::MATCH_ENTRY_GRACE_SECS + 2) * 1_000);
            }
            log::info!(
                "[CLIENT NET] Game load complete; waiting for relay turn lobby={lobby_id} player={player_id}"
            );
        }
    }

    fn is_coastal_world_pos(&self, wx: f32, wy: f32) -> bool {
        let Some(engine) = self.sim.engine.as_ref() else {
            return false;
        };
        let map = &engine.state.map;
        let w = map.width as i32;
        let h = map.height as i32;
        if w <= 0 || h <= 0 {
            return false;
        }
        let cx = (wx.floor() as i32).clamp(0, w - 1);
        let cy = (wy.floor() as i32).clamp(0, h - 1);
        for dy in [-3, 0, 3] {
            let ny = cy + dy;
            if ny < 0 || ny >= h {
                continue;
            }
            for dx in [-3, 0, 3] {
                let nx = cx + dx;
                if nx < 0 || nx >= w {
                    continue;
                }
                let idx = (ny as usize) * (w as usize) + (nx as usize);
                if let Some(tile) = map.terrain.get(idx) {
                    if tile.is_shoreline() || tile.is_water() {
                        return true;
                    }
                }
            }
        }
        false
    }
}
