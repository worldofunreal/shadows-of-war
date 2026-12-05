use crate::app::SowApp;
use web_time::Instant;

#[derive(Clone, Copy, Default)]
pub(crate) struct PlayerIncomeRates {
    pub troops_per_second: f64,
    pub gold_per_second: f64,
    pub hero_gold_per_second: f64,
}

pub(crate) fn player_income_rates(
    engine: &sow_core::engine::SowEngine,
    player_id: u16,
    trade_ships: u32,
) -> Option<PlayerIncomeRates> {
    let player = engine.state.player(player_id)?;
    if !player.alive || player.tile_count == 0 {
        return Some(PlayerIncomeRates::default());
    }

    let config = &engine.state.config;
    let aggregate = engine
        .building_aggregates
        .get(player_id as usize)
        .copied()
        .unwrap_or_default();
    let (_, standards_troops) = sow_core::execution::income_rates::imperial_standard_income(
        aggregate,
        player.leader,
        config,
    );
    let council_multiplier = sow_core::execution::income_rates::tafaifa_council_multiplier(
        player.leader,
        sow_core::execution::hero_effects::living_allies(&engine.state, player_id),
    );
    let bot_income_multiplier = if player.player_type == sow_core::player::PlayerType::Bot {
        0.75
    } else {
        1.0
    };
    let (era_gold, era_troops) = (player.era_bonus.gold, player.era_bonus.troops);
    let troop_rate = (sow_core::execution::income_rates::troop_income_per_second_with_era_bonus(
        player.tile_count,
        aggregate,
        player.leader,
        config,
        &player.era_bonus,
    ) * council_multiplier
        + sow_core::execution::income_rates::alliance_troops_per_second(
            player.alliances.len(),
            player.leader,
            config,
        )
        + standards_troops)
        * bot_income_multiplier
        * era_troops
        + sow_core::execution::income_rates::trade_troops_per_second(
            trade_ships,
            player.leader,
            config,
        );
    let troop_rate = troop_rate * config.global_speed_multiplier;

    let hero_gold_rate = engine.hero_gold_per_second(player_id);
    let gold_rate = (sow_core::execution::income_rates::gold_income_per_second(
        player.tile_count,
        aggregate,
        player.leader,
        config,
    ) * council_multiplier
        + sow_core::execution::income_rates::alliance_gold_per_second(
            player.alliances.len(),
            player.leader,
            config,
        ))
        * bot_income_multiplier
        * era_gold
        + sow_core::execution::income_rates::trade_income_per_second(
            trade_ships,
            player.leader,
            config,
        )
        + hero_gold_rate;
    Some(PlayerIncomeRates {
        troops_per_second: troop_rate,
        gold_per_second: gold_rate * config.global_speed_multiplier,
        hero_gold_per_second: hero_gold_rate * config.global_speed_multiplier,
    })
}

impl SowApp {
    pub(crate) fn current_player_gold(&self) -> f64 {
        let player_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        self.sim
            .current_snapshot
            .as_ref()
            .and_then(|snapshot| {
                snapshot
                    .players
                    .iter()
                    .find(|player| player.id == player_id)
            })
            .map(|player| player.gold)
            .unwrap_or(self.ui.app.hud_state.gold)
    }

    /// Applies a relay turn once. A reconnect resends turns the engine already ran;
    /// running them again repeats every order in them and splits the local game from the match.
    pub(crate) fn apply_relay_turn(&mut self, turn: sow_core::protocol::Turn) {
        if self
            .sim
            .last_turn_number
            .is_some_and(|last| turn.turn_number <= last)
        {
            return;
        }
        self.sim.last_turn_number = Some(turn.turn_number);
        self.dispatch_sim_command(sow_core::protocol::SimCommand::Turn(turn));
    }

    pub fn update_sim(&mut self, now: Instant) {
        if let Some(snap) = &self.sim.current_snapshot {
            if let Some(target_secs) = snap.spawn_timer_secs {
                if let Some(ref mut current) = self.ui.app.hud_state.spawn_timer_secs {
                    if (*current - target_secs).abs() >= 0.1 {
                        *current = target_secs;
                    }
                } else {
                    self.ui.app.hud_state.spawn_timer_secs = Some(target_secs);
                }
            } else {
                self.ui.app.hud_state.spawn_timer_secs = None;
            }
        } else {
            self.ui.app.hud_state.spawn_timer_secs = None;
        }
        let is_playing_or_loading = self.ui.app.phase == crate::ClientPhase::Playing
            || (self.ui.app.phase == crate::ClientPhase::Splash
                && self.ui.app.splash_state.job == crate::ui::loading_screen::SplashJob::EnterGame);

        if is_playing_or_loading {
            if self.net.client.is_some() {
                // Multiplayer: lockstep execution dictated by server
                if self.sim.engine.is_some() {
                    let mut ticks_processed = 0;
                    while let Some(turn) = self.sim.turn_queue.pop_front() {
                        ticks_processed += 1;
                        self.apply_relay_turn(turn);

                        // NOTE(2026-08-22): sim-tick perf instrumentation added to
                        // diagnose the F-Stack relay lag report (sow-dist/prod.rs
                        // era). Forensics exonerated BOTH the relay and the sim —
                        // p50=9ms @ 558 players, 3 anomalous ticks in ~16k — the
                        // only real cost was Chrome stack-capturing these very
                        // console.warn lines when DevTools was open. Disabled so
                        // the console stays free. Re-enable via `crate::diag` if a
                        // regression ever needs measuring:
                        //   let tick_start = Instant::now();
                        //   ... dispatch ...
                        //   crate::diag::record_tick((Instant::now() - tick_start).as_micros() as u64);

                        self.process_resource_notifications();

                        if ticks_processed >= 10 {
                            break;
                        }
                    }
                    if ticks_processed > 0 {
                        // Sync HUD counters and building costs once after catchup settles.
                        self.sync_hud_player_state();
                        self.sync_building_costs();
                        // NOTE(2026-08-22): [SIM PERF]/[DIAG SIM TICK] reporting
                        // disabled — added to diagnose the F-Stack relay lag
                        // report; forensics exonerated relay and sim (p50=9ms @
                        // 558 players), and each console.warn line made DevTools
                        // stack-capture a 12-frame wasm trace, which was the only
                        // measurable lag. See `crate::diag` to re-enable.
                    }
                }
            } else {
                // Singleplayer: pace ticks from wall clock + lobby tick_rate_ms (same as relay).
                const MAX_OFFLINE_TICKS_PER_FRAME: u32 = 10;
                const MAX_OFFLINE_CATCHUP_SECS: f32 = 0.25;

                let tick_secs = (self.sim.config.tick_rate_ms / 1000.0).max(0.001);
                let dt = now
                    .duration_since(self.sim.offline_last_update)
                    .as_secs_f32()
                    .min(MAX_OFFLINE_CATCHUP_SECS);
                self.sim.offline_last_update = now;
                self.sim.offline_tick_timer += dt;

                // Pause: stop advancing the sim (nobody moves) but keep rendering.
                if self.sim.paused {
                    self.sim.offline_tick_timer = 0.0;
                }

                let mut ticks_this_frame = 0u32;
                while self.sim.offline_tick_timer >= tick_secs
                    && ticks_this_frame < MAX_OFFLINE_TICKS_PER_FRAME
                {
                    self.sim.offline_tick_timer -= tick_secs;
                    ticks_this_frame += 1;

                    let raw_intents = std::mem::take(&mut self.sim.offline_intents);
                    let mut stamped_intents = Vec::with_capacity(raw_intents.len());
                    for intent in raw_intents {
                        stamped_intents.push(sow_core::protocol::StampedIntent {
                            player_id: self.sim.my_player_id.unwrap_or(1),
                            intent,
                        });
                    }

                    let turn = sow_core::protocol::Turn {
                        turn_number: 0, // Ignored by client simulation
                        intents: stamped_intents,
                    };
                    self.dispatch_sim_command(sow_core::protocol::SimCommand::Turn(turn));
                }

                if ticks_this_frame > 0 {
                    self.sync_hud_player_state();
                    self.process_resource_notifications();
                    self.sync_building_costs();
                }
            }
        }
        if self.ui.app.phase == crate::ClientPhase::Playing
            && !self.input.has_snapped_camera_to_spawn
            && let Some(pid) = self.sim.my_player_id
            && let Some(snap) = &self.sim.current_snapshot
            && let Some(player) = snap.players.iter().find(|p| p.id == pid)
        {
            let is_playing = matches!(snap.phase, sow_core::game::GamePhase::Playing);
            if player.tile_count > 0 && player.alive && is_playing {
                // If user is panning/zooming during the animation, abort the animation
                if self.input.is_pointer_gesture_active() {
                    self.input.has_snapped_camera_to_spawn = true;
                } else {
                    let player_focus = (player.centroid_x + 0.5, player.centroid_y + 0.5);
                    let (target_world_cx, target_world_cy, target_zoom) =
                        if let Some(((x, y), zoom)) = crate::campaign::tutorial_camera_frame(
                            self.ui.tutorial_campaign,
                            &self.sim.config,
                            self.input.screen_w,
                            self.input.screen_h,
                        ) {
                            (x, y, zoom)
                        } else {
                            (
                                player_focus.0,
                                player_focus.1,
                                if self.input.tutorial_camera_focus {
                                    45.0
                                } else {
                                    20.0
                                },
                            )
                        };

                    let [current_world_cx, current_world_cy] = self
                        .input
                        .screen_to_world([self.input.screen_w * 0.5, self.input.screen_h * 0.5]);

                    let speed = if self.input.tutorial_camera_focus {
                        0.04
                    } else {
                        0.01
                    };
                    let next_world_cx =
                        current_world_cx + (target_world_cx - current_world_cx) * speed;
                    let next_world_cy =
                        current_world_cy + (target_world_cy - current_world_cy) * speed;
                    let next_zoom =
                        self.input.camera_zoom + (target_zoom - self.input.camera_zoom) * speed;

                    self.input.camera_zoom = next_zoom;
                    self.input.target_zoom = next_zoom;
                    let [board_x, board_y] =
                        self.input.project_board([next_world_cx, next_world_cy]);
                    self.input.camera_x = self.input.screen_w * 0.5 - board_x * next_zoom;
                    self.input.camera_y = self.input.screen_h * 0.5 - board_y * next_zoom;
                    self.clamp_camera_to_map();

                    if (target_zoom - next_zoom).abs() < 0.2
                        && (target_world_cx - next_world_cx).abs() < 0.1
                        && (target_world_cy - next_world_cy).abs() < 0.1
                    {
                        self.input.camera_zoom = target_zoom;
                        self.input.target_zoom = target_zoom;
                        let [board_x, board_y] =
                            self.input.project_board([target_world_cx, target_world_cy]);
                        self.input.camera_x = self.input.screen_w * 0.5 - board_x * target_zoom;
                        self.input.camera_y = self.input.screen_h * 0.5 - board_y * target_zoom;
                        self.clamp_camera_to_map();
                        self.input.has_snapped_camera_to_spawn = true;
                        log::info!(
                            "Game started! Camera smoothly arrived at opening frame at ({}, {}), zoom={}",
                            target_world_cx,
                            target_world_cy,
                            self.input.camera_zoom
                        );
                    }
                }
            }
        }
    }

    pub(in crate::sim) fn sync_building_costs(&mut self) {
        let snap_tick = self.sim.current_snapshot.as_ref().map(|s| s.tick);
        if snap_tick.is_some() && snap_tick == self.sim.last_synced_cost_tick {
            return;
        }
        self.sim.last_synced_cost_tick = snap_tick;

        let my_player_id = self.sim.my_player_id.unwrap_or(1);
        use sow_core::game::BuildingKind;
        let mut counts = [0u32; BuildingKind::ALL.len()];
        let mut city_level = 0;
        let mut player_gold = 0.0;
        let mut city_counts = [0u32; 9];
        if let Some(snapshot) = self.sim.current_snapshot.as_ref() {
            if let Some(player) = snapshot.players.iter().find(|p| p.id == my_player_id) {
                counts = player.structure_build_counts;
                player_gold = player.gold;
            }
            for building in snapshot
                .buildings
                .iter()
                .filter(|b| b.owner_id == my_player_id)
            {
                if building.kind == BuildingKind::City {
                    city_level = city_level.max(building.active_level());
                }
            }
            city_counts = sow_core::building::count_city_levels(
                snapshot
                    .buildings
                    .iter()
                    .filter(|b| b.owner_id == my_player_id && b.kind == BuildingKind::City)
                    .map(|b| b.level.max(b.upgrade_target_level)),
            );
        }

        let campaign = self
            .sim
            .engine
            .as_ref()
            .and_then(|engine| engine.campaign_unlocks.as_ref());
        let legacy = self
            .sim
            .engine
            .as_ref()
            .is_some_and(|engine| engine.legacy_building_rules);
        for kind in BuildingKind::ALL {
            let level_cap = if campaign.is_some() {
                1
            } else {
                kind.max_level()
            };
            let quote = sow_core::building::cost::structure_foundation_quote_for_budget(
                kind,
                if kind == BuildingKind::City && (campaign.is_some() || legacy) {
                    0
                } else {
                    city_level
                },
                level_cap,
                counts[kind as usize],
                &self.sim.config,
                &city_counts,
                player_gold,
            );
            self.ui.app.hud_state.building_foundation_levels[kind as usize] =
                quote.map_or(0, |(level, _, _)| level);
            self.ui.app.hud_state.building_costs[kind as usize] =
                quote.map_or(f64::INFINITY, |(_, cost, _)| cost);
        }
    }

    fn process_resource_notifications(&mut self) {
        let Some(snapshot) = self.sim.current_snapshot.as_ref() else {
            return;
        };
        if self.ui.last_resource_notice_tick == Some(snapshot.tick) {
            return;
        }
        self.ui.last_resource_notice_tick = Some(snapshot.tick);

        let my_id = self.sim.my_player_id.unwrap_or(1);
        let mut notifications = Vec::new();

        for transfer in &snapshot.resource_transfers {
            if transfer.sender_id == my_id {
                let other_id = transfer.receiver_id;
                let name = snapshot
                    .players
                    .iter()
                    .find(|player| player.id == other_id)
                    .map(|player| player.name.as_str())
                    .unwrap_or("Ally");
                let text = match (transfer.gold > 0.0, transfer.troops > 0.0) {
                    (true, true) => crate::ui::UiText::new("hud.resource_sent_both")
                        .with("gold", crate::utils::format_number(transfer.gold))
                        .with("troops", crate::utils::format_number(transfer.troops))
                        .with("name", name),
                    (true, false) => crate::ui::UiText::new("hud.resource_sent_gold")
                        .with("gold", crate::utils::format_number(transfer.gold))
                        .with("name", name),
                    (false, true) => crate::ui::UiText::new("hud.resource_sent_troops")
                        .with("troops", crate::utils::format_number(transfer.troops))
                        .with("name", name),
                    _ => continue,
                };
                notifications.push((
                    text,
                    [Some(my_id), Some(other_id)],
                    3,
                    format!("resource:sent:{other_id}"),
                ));
            }
            if transfer.receiver_id != my_id {
                continue;
            }
            let other_id = transfer.sender_id;
            let players = [Some(transfer.sender_id), Some(my_id)];
            let name = snapshot
                .players
                .iter()
                .find(|player| player.id == other_id)
                .map(|player| player.name.as_str())
                .unwrap_or("Ally");
            let text = match (transfer.gold > 0.0, transfer.troops > 0.0) {
                (true, true) => crate::ui::UiText::new("hud.resource_received_both")
                    .with("gold", crate::utils::format_number(transfer.gold))
                    .with("troops", crate::utils::format_number(transfer.troops))
                    .with("name", name),
                (true, false) => crate::ui::UiText::new("hud.resource_received_gold")
                    .with("gold", crate::utils::format_number(transfer.gold))
                    .with("name", name),
                (false, true) => crate::ui::UiText::new("hud.resource_received_troops")
                    .with("troops", crate::utils::format_number(transfer.troops))
                    .with("name", name),
                _ => continue,
            };
            notifications.push((text, players, 3, format!("resource:received:{other_id}")));
        }

        for rejection in &snapshot.resource_rejections {
            if rejection.requester_id != my_id {
                continue;
            }
            let name = snapshot
                .players
                .iter()
                .find(|player| player.id == rejection.rejector_id)
                .map(|player| player.name.as_str())
                .unwrap_or("Ally");
            notifications.push((
                crate::ui::UiText::new("hud.resource_request_declined").with("name", name),
                [Some(rejection.rejector_id), Some(my_id)],
                2,
                format!("resource-rejected:{}", rejection.rejector_id),
            ));
        }

        for rejection in &snapshot.help_call_rejections {
            if rejection.requester_id != my_id {
                continue;
            }
            let name = snapshot
                .players
                .iter()
                .find(|player| player.id == rejection.rejector_id)
                .map(|player| player.name.as_str())
                .unwrap_or("Ally");
            notifications.push((
                crate::ui::UiText::new("hud.help_call_declined").with("name", name),
                [Some(rejection.rejector_id), Some(my_id)],
                2,
                format!("help-declined:{}", rejection.rejector_id),
            ));
        }

        for rejection in &snapshot.resource_transfer_rejections {
            if rejection.sender_id != my_id {
                continue;
            }
            let name = snapshot
                .players
                .iter()
                .find(|player| player.id == rejection.receiver_id)
                .map(|player| player.name.as_str())
                .unwrap_or("Ally");
            notifications.push((
                crate::ui::UiText::new("hud.resource_send_failed").with("name", name),
                [Some(my_id), Some(rejection.receiver_id)],
                2,
                format!("resource:send-failed:{}", rejection.receiver_id),
            ));
        }

        for (text, players, priority, group) in notifications {
            self.ui.app.hud_state.push_notification_for_players(
                text,
                players,
                priority,
                Some(group),
                true,
            );
        }
    }

    pub(crate) fn sync_hud_player_state(&mut self) {
        let sync_key = self
            .sim
            .current_snapshot
            .as_ref()
            .map(|s| (s.tick, self.sim.my_player_id));
        if sync_key.is_some() && sync_key == self.sim.last_synced_hud_key {
            return;
        }
        self.sim.last_synced_hud_key = sync_key;

        if let Some(player) = self.sim.current_snapshot.as_ref().and_then(|s| {
            s.players
                .iter()
                .find(|p| p.id == self.sim.my_player_id.unwrap_or(1))
        }) {
            self.ui.app.hud_state.gold = player.gold;
            self.ui.app.hud_state.troops = player.troops;
            self.ui.app.hud_state.max_troops = player.max_troops;
            self.ui.observing = !player.alive && player.has_spawned;

            self.ui.app.hud_state.hero_income_rate = 0.0;
            if let Some(e) = &self.sim.engine {
                let my_pid = self.sim.my_player_id.unwrap_or(1);
                let trade_ships = e
                    .fleets
                    .iter()
                    .filter(|fleet| {
                        fleet.owner_id == my_pid
                            && fleet.unit_type == sow_core::game::UnitType::TradeShip
                            && fleet.captured_trade_return.is_none()
                    })
                    .count() as u32;
                if let Some(rates) = player_income_rates(e, my_pid, trade_ships) {
                    self.ui.app.hud_state.troop_rate = rates.troops_per_second;
                    self.ui.app.hud_state.gold_rate = rates.gold_per_second;
                    self.ui.app.hud_state.hero_income_rate = rates.hero_gold_per_second;
                }
            }
        }
    }
}
