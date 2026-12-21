use crate::app::SowApp;
use crate::app::{TutorialObservation, TutorialPausedAction};
use sow_core::protocol::GameplayIntent;

fn is_tutorial_control_intent(intent: &GameplayIntent) -> bool {
    matches!(
        intent,
        GameplayIntent::Resign
            | GameplayIntent::ResolveCampaignDiplomacy { .. }
            | GameplayIntent::SetCouncilMask { .. }
    )
}

fn is_emote_intent(intent: &GameplayIntent) -> bool {
    matches!(
        intent,
        GameplayIntent::ExpressEmote { .. }
            | GameplayIntent::ClearEmote
            | GameplayIntent::SetEmotePinned { .. }
    )
}

fn paused_tutorial_intent_allowed(
    action: Option<TutorialPausedAction>,
    marker_player_id: Option<u16>,
    intent: &GameplayIntent,
) -> bool {
    is_tutorial_control_intent(intent)
        || match action {
            // Expanding and attacking are one action: any tap outside the
            // border counts, whoever owns the land.
            Some(TutorialPausedAction::ExpandOnceThenResume) => {
                matches!(intent, GameplayIntent::Attack(_))
            }
            Some(TutorialPausedAction::AttackOnceThenResume) => marker_player_id.is_some_and(|target| {
                matches!(intent, GameplayIntent::Attack(attack) if attack.target_owner == target)
            }),
            Some(TutorialPausedAction::SendResourcesStayPaused) => {
                matches!(intent, GameplayIntent::SendResources { .. })
            }
            Some(TutorialPausedAction::RequestResourcesStayPaused) => {
                matches!(intent, GameplayIntent::RequestResources { .. })
            }
            Some(TutorialPausedAction::RequestAllianceStayPaused) => {
                matches!(intent, GameplayIntent::ProposeAlliance { .. })
            }
            Some(TutorialPausedAction::AttackRatioOnly) => false,
            Some(TutorialPausedAction::BuildUntilStarted) => match intent {
                GameplayIntent::BuildStructure { kind, .. } => matches!(
                    *kind,
                    sow_core::game::BuildingKind::City
                        | sow_core::game::BuildingKind::MilitaryCamp
                        | sow_core::game::BuildingKind::Farm
                        | sow_core::game::BuildingKind::Factory
                        | sow_core::game::BuildingKind::TradingPost
                        | sow_core::game::BuildingKind::Port
                        | sow_core::game::BuildingKind::Tower
                        | sow_core::game::BuildingKind::SAM
                ),
                _ => false,
            },
            Some(TutorialPausedAction::UpgradeUntilStarted) => {
                matches!(
                    intent,
                    GameplayIntent::UpgradeStructure { .. }
                        | GameplayIntent::UpgradeStructureTo { .. }
                )
            }
            Some(TutorialPausedAction::TransportFleetUntilLaunched) => {
                matches!(intent, GameplayIntent::LaunchFleet { .. })
            }
            Some(TutorialPausedAction::QueueWarshipUntilStarted) => matches!(
                intent,
                GameplayIntent::BuildingProduction {
                    kind: sow_core::game::CityArsenalKind::Warship,
                    ..
                } | GameplayIntent::BuildingProductionMax {
                    kind: sow_core::game::CityArsenalKind::Warship,
                    ..
                }
            ),
            Some(TutorialPausedAction::QueueNukeUntilStarted) => matches!(
                intent,
                GameplayIntent::BuildingProduction {
                    kind: sow_core::game::CityArsenalKind::Nuke,
                    ..
                }
            ),
            Some(TutorialPausedAction::LaunchNukeUntilFired) => {
                matches!(intent, GameplayIntent::LaunchNuke { .. })
            }
            Some(TutorialPausedAction::SpawnStayPaused) => {
                matches!(intent, GameplayIntent::Spawn { .. })
            }
            Some(TutorialPausedAction::EraOfferStayPaused) => {
                matches!(intent, GameplayIntent::ChooseEraCard { .. })
            }
            Some(TutorialPausedAction::CancelAttackThenResume) => {
                matches!(intent, GameplayIntent::CancelAttack { .. })
            }
            Some(TutorialPausedAction::AcceptAllianceThenResume) => {
                matches!(intent, GameplayIntent::AcceptAlliance { .. })
            }
            Some(TutorialPausedAction::ResolveResourceRequestThenResume) => {
                matches!(
                    intent,
                    GameplayIntent::AcceptResourceRequest { .. }
                        | GameplayIntent::RejectResourceRequest { .. }
                )
            }
            Some(TutorialPausedAction::PatrolWarshipsThenResume) => {
                matches!(intent, GameplayIntent::PatrolWarships { .. })
            }
            None => false,
        }
}

fn paused_tutorial_progress(
    observation: &TutorialObservation,
    intent: &GameplayIntent,
) -> Option<u64> {
    match intent {
        GameplayIntent::Attack(attack) if attack.target_owner == 0 => {
            Some(observation.wilderness_orders_accepted)
        }
        // Accepted orders, not new attacks: a tap that joins a live attack on the same
        // faction starts no new execution, so attacks_by_faction_id would miss it.
        GameplayIntent::Attack(_) => Some(u64::from(observation.manual_attacks)),
        GameplayIntent::SendResources { .. } => Some(observation.resource_transfers),
        GameplayIntent::RequestResources { .. } | GameplayIntent::OfferToAllies { .. } => {
            Some(observation.resource_requests)
        }
        GameplayIntent::ProposeAlliance { .. } => Some(observation.alliance_requests_submitted),
        GameplayIntent::BuildStructure { kind, .. } => {
            let key = match *kind {
                sow_core::game::BuildingKind::City => "cities",
                sow_core::game::BuildingKind::MilitaryCamp => "military_camps",
                sow_core::game::BuildingKind::Farm => "farms",
                sow_core::game::BuildingKind::Factory => "factories",
                sow_core::game::BuildingKind::TradingPost => "trading_posts",
                sow_core::game::BuildingKind::Port => "ports",
                sow_core::game::BuildingKind::Tower => "towers",
                sow_core::game::BuildingKind::SAM => "sams",
                sow_core::game::BuildingKind::MissileSilo => "missile_silos",
            };
            Some(
                observation
                    .seen_buildings_by_kind
                    .get(key)
                    .map_or(0, |buildings| buildings.len() as u64),
            )
        }
        GameplayIntent::UpgradeStructure { .. } | GameplayIntent::UpgradeStructureTo { .. } => {
            Some(observation.structure_upgrades)
        }
        GameplayIntent::LaunchFleet { .. } => Some(observation.seen_fleets.len() as u64),
        GameplayIntent::BuildingProduction {
            kind: sow_core::game::CityArsenalKind::Warship,
            ..
        }
        | GameplayIntent::BuildingProductionMax {
            kind: sow_core::game::CityArsenalKind::Warship,
            ..
        } => Some(observation.warship_queues_started),
        GameplayIntent::BuildingProduction {
            kind: sow_core::game::CityArsenalKind::Nuke,
            ..
        } => Some(observation.nuke_queues_started),
        GameplayIntent::LaunchNuke { .. } => Some(observation.seen_nukes.len() as u64),
        GameplayIntent::AcceptAlliance { .. } => Some(observation.alliances_formed),
        GameplayIntent::AcceptResourceRequest { .. }
        | GameplayIntent::RejectResourceRequest { .. } => Some(
            (observation.resource_requests_accepted_faction_ids.len()
                + observation.resource_requests_rejected_faction_ids.len()) as u64,
        ),
        _ => None,
    }
}

fn paused_tutorial_action_accepted(before: Option<u64>, after: Option<u64>) -> bool {
    matches!((before, after), (Some(before), Some(after)) if after > before)
}

impl SowApp {
    /// Applies a tutorial emote in its own turn. The offline queue is not safe for emotes: pause
    /// commands clear it, which silently dropped the step emote that arrived just before a pause.
    fn apply_tutorial_emote(&mut self, intent: sow_core::protocol::GameplayIntent) -> bool {
        let Some(player_id) = self.sim.my_player_id else {
            return false;
        };
        if self.sim.paused {
            self.apply_paused_tutorial_intent(intent);
            return true;
        }
        self.dispatch_sim_command(sow_core::protocol::SimCommand::Turn(
            sow_core::protocol::Turn {
                turn_number: 0,
                intents: vec![sow_core::protocol::StampedIntent { player_id, intent }],
            },
        ));
        true
    }

    pub(crate) fn send_intent(&mut self, intent: sow_core::protocol::GameplayIntent) -> bool {
        // TEMP tap-debug: remove with the other [tap-debug] lines.
        if self.ui.tutorial_active {
            let label: String = format!("{intent:?}").chars().take(110).collect();
            log::warn!(
                "[tap-debug] send paused={} action={:?} camera_only={} offline={} intent={label}",
                self.sim.paused,
                self.ui.tutorial_paused_action,
                self.ui.tutorial_camera_only,
                self.net.is_offline
            );
        }
        if self.ui.tutorial_active && self.net.is_offline && is_emote_intent(&intent) {
            return self.apply_tutorial_emote(intent);
        }
        let tutorial_control = is_tutorial_control_intent(&intent);
        if self.ui.tutorial_camera_only && !tutorial_control {
            return false;
        }
        let paused_tutorial = self.ui.tutorial_active && self.net.is_offline && self.sim.paused;
        if paused_tutorial
            && self.ui.tutorial_paused_action
                == Some(TutorialPausedAction::RequestAllianceStayPaused)
            && matches!(&intent, GameplayIntent::ProposeAlliance { target_player } if Some(*target_player) != self.ui.tutorial_marker_player_id)
        {
            return false;
        }
        if paused_tutorial
            && !paused_tutorial_intent_allowed(
                self.ui.tutorial_paused_action,
                self.ui.tutorial_marker_player_id,
                &intent,
            )
        {
            // TEMP tap-debug: remove with the other [tap-debug] lines.
            log::warn!("[tap-debug] gate-drop (silent) action={:?}", self.ui.tutorial_paused_action);
            return false;
        }
        if matches!(&intent, sow_core::protocol::GameplayIntent::Spawn { .. })
            && !paused_tutorial
            && let Some(snapshot) = self.sim.current_snapshot.as_ref()
            && matches!(snapshot.phase, sow_core::game::GamePhase::Spawning { .. })
            && !self
                .input
                .spawn_intent_rate
                .admit_at_tick(snapshot.tick, self.sim.config.tick_rate_ms)
        {
            self.ui.app.hud_state.push_map_feedback(
                crate::ui::UiText::new("hud.spawn_rate_limited"),
                [
                    self.input.last_mouse_x as f32,
                    self.input.last_mouse_y as f32,
                ],
            );
            self.sfx.play_action_error(web_time::Instant::now());
            return false;
        }
        let manual_tile = match &intent {
            GameplayIntent::BuildStructure { target_tile, .. } => Some(*target_tile),
            GameplayIntent::UpgradeStructure { building_id }
            | GameplayIntent::UpgradeStructureTo { building_id, .. } => self
                .sim
                .current_snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.buildings.iter().find(|b| b.id == *building_id))
                .map(|building| building.tile_idx),
            _ => None,
        };
        if let Some(tile) = manual_tile {
            self.ui.manual_build_tiles.insert(tile);
        }
        match &intent {
            sow_core::protocol::GameplayIntent::LaunchFleet {
                target_tile,
                troops,
            } => {
                let wx = (*target_tile % self.sim.map_w) as f32 + 0.5;
                let wy = (*target_tile / self.sim.map_w) as f32 + 0.5;
                let now = web_time::Instant::now();
                if self.ui.click_markers.len() >= 24 {
                    self.ui.click_markers.remove(0);
                }
                self.ui.click_markers.push(crate::app::ClickMarker {
                    world_x: wx,
                    world_y: wy,
                    origin_world: None,
                    start_time: now,
                    kind: crate::app::ClickMarkerKind::TransportOrder,
                });
                if let Some(sent) = troops.filter(|t| t.is_finite() && *t > 0.0) {
                    self.ui.push_order_confirmation([wx, wy], sent, None, now);
                }
                self.sfx
                    .play_transport_launch(now, self.spatial_sound_params(wx, wy));
            }
            sow_core::protocol::GameplayIntent::CancelAttack { attack_id } => {
                let my_id = self
                    .sim
                    .my_player_id
                    .unwrap_or(self.ui.app.hud_state.my_player_id);
                if let Some(snapshot) = self.sim.current_snapshot.as_ref()
                    && let Some(target_owner) = snapshot
                        .attacks
                        .iter()
                        .find(|active| active.id == *attack_id && active.owner_id == my_id)
                        .map(|active| active.target_owner)
                    && !snapshot.attacks.iter().any(|active| {
                        active.id != *attack_id
                            && active.owner_id == my_id
                            && active.target_owner == target_owner
                            && !active.retreating
                    })
                {
                    self.ui.combat_streaks.reset_advance_for(target_owner);
                    self.ui
                        .blast_scene
                        .cease_attack(target_owner, web_time::Instant::now());
                }
                self.sfx.play_attack_cancelled();
            }
            sow_core::protocol::GameplayIntent::RecallFleet { .. } => {
                self.sfx.play_fleet_recall_or_scuttle(false);
            }
            sow_core::protocol::GameplayIntent::ScuttleFleet { .. } => {
                self.sfx.play_fleet_recall_or_scuttle(true);
            }
            sow_core::protocol::GameplayIntent::MoveWarships {
                unit_ids,
                target_tile,
            } => {
                let map_w = self.sim.map_w.max(1);
                let wx = (*target_tile % map_w) as f32 + 0.5;
                let wy = (*target_tile / map_w) as f32 + 0.5;
                let now = web_time::Instant::now();
                let origin_world = self.sim.current_snapshot.as_ref().and_then(|snap| {
                    let mut sum_x = 0.0_f32;
                    let mut sum_y = 0.0_f32;
                    let mut count = 0_u32;
                    for fleet in snap.fleets.iter().filter(|f| unit_ids.contains(&f.id)) {
                        sum_x += (fleet.current_tile % map_w) as f32 + 0.5;
                        sum_y += (fleet.current_tile / map_w) as f32 + 0.5;
                        count += 1;
                    }
                    (count > 0).then(|| [sum_x / count as f32, sum_y / count as f32])
                });
                if self.ui.click_markers.len() >= 24 {
                    self.ui.click_markers.remove(0);
                }
                self.ui.click_markers.push(crate::app::ClickMarker {
                    world_x: wx,
                    world_y: wy,
                    origin_world,
                    start_time: now,
                    kind: crate::app::ClickMarkerKind::WarshipMove,
                });
                self.sfx
                    .play_fleet_order(now, false, Some(self.spatial_sound_params(wx, wy)));
            }
            sow_core::protocol::GameplayIntent::PatrolWarships { .. } => {
                self.sfx
                    .play_fleet_order(web_time::Instant::now(), true, None);
            }
            sow_core::protocol::GameplayIntent::BuildingProduction { kind, .. }
            | sow_core::protocol::GameplayIntent::BuildingProductionMax { kind, .. } => {
                let audio_kind = match kind {
                    sow_core::game::CityArsenalKind::Warship => {
                        crate::app::audio::ArsenalSoundKind::QueueWarship
                    }
                    sow_core::game::CityArsenalKind::Nuke => {
                        crate::app::audio::ArsenalSoundKind::QueueNuke
                    }
                    sow_core::game::CityArsenalKind::AntiNuke => {
                        crate::app::audio::ArsenalSoundKind::QueueAntiNuke
                    }
                };
                self.sfx
                    .play_arsenal_queued(web_time::Instant::now(), audio_kind);
            }
            sow_core::protocol::GameplayIntent::CancelWarshipQueue { .. } => {
                self.sfx.play_arsenal_queued(
                    web_time::Instant::now(),
                    crate::app::audio::ArsenalSoundKind::Cancel,
                );
            }
            sow_core::protocol::GameplayIntent::ExpressEmote { kind, .. } => {
                self.sfx.play_emote(
                    web_time::Instant::now(),
                    crate::app::audio::emote_sound_code(*kind),
                    None,
                );
            }
            sow_core::protocol::GameplayIntent::Spawn { x, y } => {
                let wx = *x as f32 + 0.5;
                let wy = *y as f32 + 0.5;
                let now = web_time::Instant::now();
                if crate::theme::dev_config::DevConfig::with(|dev| dev.vfx_blasts) {
                    self.ui.blast_scene.spawn_deploy([wx, wy], now);
                } else {
                    if self.ui.click_markers.len() >= 24 {
                        self.ui.click_markers.remove(0);
                    }
                    self.ui.click_markers.push(crate::app::ClickMarker {
                        world_x: wx,
                        world_y: wy,
                        origin_world: None,
                        start_time: now,
                        kind: crate::app::ClickMarkerKind::Generic,
                    });
                }
                self.sfx.play_deploy(now, self.spatial_sound_params(wx, wy));
            }
            sow_core::protocol::GameplayIntent::Attack(attack) => {
                let now = web_time::Instant::now();
                let my_id = self
                    .sim
                    .my_player_id
                    .unwrap_or(self.ui.app.hud_state.my_player_id);
                let attack_already_active =
                    self.sim.current_snapshot.as_ref().is_some_and(|snap| {
                        snap.attacks.iter().any(|active| {
                            active.owner_id == my_id
                                && active.target_owner == attack.target_owner
                                && !active.retreating
                        })
                    });
                if !attack_already_active {
                    self.ui
                        .combat_streaks
                        .reset_advance_for(attack.target_owner);
                }
                let cursor_world = self.input.screen_to_world([
                    self.input.last_mouse_x as f32,
                    self.input.last_mouse_y as f32,
                ]);
                let (wx, wy) = if let Some(tile) = attack.target_tile
                    && self.sim.map_w > 0
                {
                    let map_w = self.sim.map_w;
                    ((tile % map_w) as f32 + 0.5, (tile / map_w) as f32 + 0.5)
                } else {
                    (cursor_world[0], cursor_world[1])
                };
                self.ui
                    .show_troop_order(attack.target_owner, [wx, wy], None, None, now);
                if crate::theme::dev_config::DevConfig::with(|dev| dev.vfx_blasts) {
                    let from = self.sim.current_snapshot.as_ref().and_then(|snap| {
                        snap.players
                            .iter()
                            .find(|p| p.id == my_id && (p.centroid_x != 0.0 || p.centroid_y != 0.0))
                            .map(|p| [p.centroid_x, p.centroid_y])
                    });
                    let era = self
                        .sim
                        .engine
                        .as_ref()
                        .and_then(|engine| engine.eras.player(my_id))
                        .map_or(sow_core::era::Era::Ancient, |cards| cards.era());
                    let theme = crate::render::world::blasts::AttackTheme::pick(
                        attack.target_owner,
                        era,
                    );
                    self.ui.blast_scene.spawn_attack(
                        attack.target_owner,
                        [wx, wy],
                        from,
                        theme,
                        now,
                    );
                }
                if attack.target_owner != 0 {
                    let flash = crate::app::BorderFlashInstance {
                        player_id: attack.target_owner,
                        start_time: now,
                        attacker_count: 1,
                    };
                    if let Some(active) = self.ui.border_flashes.iter_mut().find(|active| {
                        active.player_id == attack.target_owner
                    }) {
                        *active = flash;
                    } else {
                        self.ui.border_flashes.push(flash);
                    }
                }
                let commitment = self.ui.app.hud_state.attack_ratio.clamp(0.01, 1.0);
                let target_archetype = if attack.target_owner == 0 {
                    0
                } else {
                    match self
                        .sim
                        .current_snapshot
                        .as_ref()
                        .and_then(|snap| snap.players.iter().find(|p| p.id == attack.target_owner))
                        .map(|p| p.player_type)
                    {
                        Some(sow_core::player::PlayerType::Nation) => 2,
                        Some(sow_core::player::PlayerType::Human) => 3,
                        Some(sow_core::player::PlayerType::Bot) | None => 1,
                    }
                };
                self.sfx.play_attack_order(
                    now,
                    commitment,
                    target_archetype,
                    attack.target_owner,
                    self.spatial_sound_params(wx, wy),
                );
                let my_id = self
                    .sim
                    .my_player_id
                    .unwrap_or(self.ui.app.hud_state.my_player_id);
                self.ui.nameplates.trigger_local_attack_angry(
                    my_id,
                    attack.target_owner != 0,
                    now,
                    self.ui.app.settings_state.reduced_motion,
                );
                self.ui
                    .nameplates
                    .trigger_attack_confirmation(attack.target_owner, now);
            }
            sow_core::protocol::GameplayIntent::UpgradeStructure { building_id }
            | sow_core::protocol::GameplayIntent::UpgradeStructureTo { building_id, .. } => {
                if self.sim.map_w > 0
                    && let Some((tile_idx, kind)) = self
                        .sim
                        .current_snapshot
                        .as_ref()
                        .and_then(|s| s.buildings.iter().find(|b| b.id == *building_id))
                        .map(|b| (b.tile_idx, b.kind))
                {
                    let now = web_time::Instant::now();
                    self.ui.building_action_pulses.insert(tile_idx, now);
                    let wx = (tile_idx % self.sim.map_w) as f32 + 0.5;
                    let wy = (tile_idx / self.sim.map_w) as f32 + 0.5;
                    self.sfx.play_upgrade_start(
                        now,
                        crate::building_sound_kind(kind),
                        self.spatial_sound_params(wx, wy),
                    );
                }
            }
            _ => {}
        }

        // A dialogue can pause immediately after sending its outcome, clearing the
        // offline queue. Apply campaign diplomacy without waiting for a world tick.
        let campaign_diplomacy = self.ui.tutorial_active
            && self.net.is_offline
            && matches!(&intent, GameplayIntent::ResolveCampaignDiplomacy { .. });
        if paused_tutorial || campaign_diplomacy {
            if tutorial_control {
                self.apply_paused_tutorial_intent(intent);
                return true;
            }
            let cancel_attack_was_live = match &intent {
                GameplayIntent::CancelAttack { attack_id } => {
                    let my_id = self
                        .sim
                        .my_player_id
                        .unwrap_or(self.ui.app.hud_state.my_player_id);
                    self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                        snapshot.attacks.iter().any(|attack| {
                            attack.id == *attack_id && attack.owner_id == my_id && !attack.retreating
                        })
                    })
                }
                _ => false,
            };
            let patrol_units_non_empty = matches!(
                &intent,
                GameplayIntent::PatrolWarships { unit_ids } if !unit_ids.is_empty()
            );
            let before = paused_tutorial_progress(&self.sim.tutorial_observation, &intent);
            self.apply_paused_tutorial_intent(intent.clone());
            let after = paused_tutorial_progress(&self.sim.tutorial_observation, &intent);
            let accepted = match &intent {
                GameplayIntent::CancelAttack { attack_id } => {
                    cancel_attack_was_live
                        && !self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                            snapshot
                                .attacks
                                .iter()
                                .any(|attack| attack.id == *attack_id && !attack.retreating)
                        })
                }
                GameplayIntent::PatrolWarships { .. } => patrol_units_non_empty,
                _ => paused_tutorial_action_accepted(before, after),
            };
            if accepted {
                let resume_after_attack = matches!(
                    self.ui.tutorial_paused_action,
                    Some(
                        TutorialPausedAction::ExpandOnceThenResume
                            | TutorialPausedAction::AttackOnceThenResume
                            | TutorialPausedAction::TransportFleetUntilLaunched
                            | TutorialPausedAction::QueueWarshipUntilStarted
                            | TutorialPausedAction::QueueNukeUntilStarted
                            | TutorialPausedAction::LaunchNukeUntilFired
                            | TutorialPausedAction::CancelAttackThenResume
                            | TutorialPausedAction::AcceptAllianceThenResume
                            | TutorialPausedAction::ResolveResourceRequestThenResume
                            | TutorialPausedAction::PatrolWarshipsThenResume
                    )
                );
                self.ui.tutorial_paused_action = None;
                if resume_after_attack {
                    self.sim.paused = false;
                    self.sim.offline_tick_timer = 0.0;
                }
            }
            return accepted;
        }

        if let Some(c) = self.net.client.as_ref() {
            let msg = sow_core::protocol::ClientMessage::Gameplay {
                intent: intent.clone(),
            };
            if let Ok(json) = bincode::serialize(&msg) {
                c.send(json);
                true
            } else {
                false
            }
        } else {
            self.sim.offline_intents.push(intent);
            true
        }
    }
}
