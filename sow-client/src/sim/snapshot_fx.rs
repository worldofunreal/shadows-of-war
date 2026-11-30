use crate::app::SowApp;
use sow_core::{
    game::GamePhase,
    protocol::{GameplayIntent, SimSnapshot, StampedIntent},
};
use std::collections::{HashMap, HashSet};

impl SowApp {
    pub(crate) fn apply_snapshot_fx(
        &mut self,
        snap: &mut SimSnapshot,
        my_id: u16,
        intents: &[StampedIntent],
    ) {
        let mut being_attacked_triggered = false;
        let mut under_attack_sound_triggered = false;
        let now = web_time::Instant::now();
        if let Some(mut existing) = self.sim.current_snapshot.take() {
            for [a, b] in new_mutual_alliances(&existing.players, &snap.players, my_id) {
                self.ui.trigger_alliance_celebration(a, b, now);
            }
            self.ui
                .local_betrayal_owners
                .extend(newly_local_betrayal_owners(
                    &existing.players,
                    &snap.players,
                    my_id,
                ));
            let old_attack_troops: HashMap<u64, f64> = existing
                .attacks
                .iter()
                .map(|attack| (attack.id, attack.troops))
                .collect();
            let mut old_buildings: HashMap<u64, (u16, bool, u8)> = existing
                .buildings
                .iter()
                .map(|building| {
                    (
                        building.id,
                        (
                            building.owner_id,
                            building.under_construction,
                            building.active_level(),
                        ),
                    )
                })
                .collect();
            let old_attackers: HashSet<u16> = existing
                .attacks
                .iter()
                .filter(|attack| attack.target_owner == my_id && attack.troops > 0.0)
                .map(|attack| attack.owner_id)
                .collect();
            let new_attackers: HashSet<u16> = snap
                .attacks
                .iter()
                .filter(|attack| attack.target_owner == my_id && attack.troops > 0.0)
                .map(|attack| attack.owner_id)
                .collect();
            let mut notifications = Vec::new();
            if my_id != 0 {
                if let Some(attacker_id) = new_attackers.difference(&old_attackers).copied().min() {
                    notifications.push((
                        crate::ui::UiText::new("hud.attack_incoming")
                            .with("count", new_attackers.len().to_string()),
                        [Some(attacker_id), Some(my_id)],
                        4,
                        format!("incoming-attack:{my_id}"),
                        false,
                    ));
                }
                // 1. Detect incoming attacks (UnderAttack)
                for attack in &snap.attacks {
                    if attack.target_owner == my_id && attack.troops > 0.0 {
                        let is_new_or_increased = old_attack_troops
                            .get(&attack.id)
                            .is_none_or(|old_troops| attack.troops > *old_troops);
                        if is_new_or_increased {
                            being_attacked_triggered = true;
                        }
                    }
                }
                under_attack_sound_triggered = new_attackers
                    .iter()
                    .any(|attacker| !old_attackers.contains(attacker));

                // 2. Trigger viewport alert on new alliance requests targeting us.
                // Interactive request toasts for both alliance and resource requests are rendered directly from `hud.inbox`.
                if let Some(my_info_new) = snap.players.iter().find(|p| p.id == my_id)
                    && let Some(my_info_old) = existing.players.iter().find(|p| p.id == my_id)
                {
                    for req in &my_info_new.alliance_requests {
                        if !my_info_old.alliance_requests.contains(req) {
                            self.ui.trigger_viewport_alert(
                                crate::app::ViewportAlertKind::AllianceRequest,
                            );
                            self.sfx.play_alliance_request(now);
                        }
                    }
                    for ally_id in &my_info_new.alliances {
                        let Some(old_ally) = my_info_old.alliances.iter().find(|id| *id == ally_id)
                        else {
                            self.sfx.play_alliance_formed(now);
                            if let Some(ally) = snap.players.iter().find(|p| p.id == *ally_id) {
                                notifications.push((
                                    crate::ui::UiText::new("hud.alliance_formed").with(
                                        "name",
                                        sow_core::player::display_name(
                                            ally.id,
                                            &ally.name,
                                            ally.player_type,
                                        ),
                                    ),
                                    [Some(my_id), Some(*ally_id)],
                                    4,
                                    format!("alliance-formed:{ally_id}"),
                                    false,
                                ));
                            }
                            continue;
                        };
                        let old_timer = my_info_old
                            .alliance_timers
                            .get(old_ally)
                            .copied()
                            .unwrap_or_default();
                        let new_timer = my_info_new
                            .alliance_timers
                            .get(ally_id)
                            .copied()
                            .unwrap_or_default();
                        if old_timer <= 300
                            && new_timer > old_timer
                            && new_timer > 300
                            && let Some(ally) = snap.players.iter().find(|p| p.id == *ally_id)
                        {
                            notifications.push((
                                crate::ui::UiText::new("hud.alliance_renewed").with(
                                    "name",
                                    sow_core::player::display_name(
                                        ally.id,
                                        &ally.name,
                                        ally.player_type,
                                    ),
                                ),
                                [Some(my_id), Some(*ally_id)],
                                4,
                                format!("alliance-renewed:{ally_id}"),
                                false,
                            ));
                        }
                    }
                }

                // 3. Detect betrayals (ally breaks alliance and is marked traitor)
                if let Some(my_info_new) = snap.players.iter().find(|p| p.id == my_id)
                    && let Some(my_info_old) = existing.players.iter().find(|p| p.id == my_id)
                {
                    for ally_id in &my_info_old.alliances {
                        if !my_info_new.alliances.contains(ally_id)
                            && let Some(other_player) =
                                snap.players.iter().find(|p| p.id == *ally_id)
                            && other_player.traitor
                        {
                            self.ui
                                .trigger_viewport_alert(crate::app::ViewportAlertKind::Betrayal);
                            self.sfx.play_betrayal();
                            notifications.push((
                                crate::ui::UiText::new("hud.betrayal").with(
                                    "name",
                                    sow_core::player::display_name(
                                        other_player.id,
                                        &other_player.name,
                                        other_player.player_type,
                                    ),
                                ),
                                [Some(*ally_id), Some(my_id)],
                                4,
                                format!("betrayal:{ally_id}"),
                                false,
                            ));
                        } else if !my_info_new.alliances.contains(ally_id)
                            && let Some(other_player) =
                                snap.players.iter().find(|p| p.id == *ally_id)
                        {
                            self.sfx.play_alliance_ended(now);
                            notifications.push((
                                crate::ui::UiText::new("hud.alliance_ended").with(
                                    "name",
                                    sow_core::player::display_name(
                                        other_player.id,
                                        &other_player.name,
                                        other_player.player_type,
                                    ),
                                ),
                                [Some(*ally_id), Some(my_id)],
                                3,
                                format!("alliance-ended:{ally_id}"),
                                false,
                            ));
                        }
                    }
                }
            }
            for player in &snap.players {
                let Some(event) = player.active_emote else {
                    continue;
                };
                if !player.alive
                    || event.age_seconds(snap.tick, self.sim.config.tick_rate_ms)
                        >= sow_core::emote::EMOTE_DURATION_SECS
                    || !sow_core::emote::is_visible(&snap.players, player, my_id)
                    || (event.kind == sow_core::emote::EmoteKind::Help
                        && !event.scripted
                        && player.id != my_id)
                    || existing
                        .players
                        .iter()
                        .find(|old| old.id == player.id)
                        .and_then(|old| old.active_emote)
                        .is_some_and(|old| old.event_id == event.event_id)
                {
                    continue;
                }
                notifications.push((
                    crate::ui::UiText::emote_notice(event.kind).with(
                        "name",
                        sow_core::player::display_name(player.id, &player.name, player.player_type),
                    ),
                    [Some(player.id), None],
                    1,
                    format!("emote:{}", player.id),
                    false,
                ));
            }
            for (text, players, priority, group, sum_values) in notifications {
                self.ui.app.hud_state.push_notification_for_players(
                    text,
                    players,
                    priority,
                    Some(group),
                    sum_values,
                );
            }
            // Count unique attackers targeting us in the new snapshot
            let unique_attackers = new_attackers.len();
            let my_troops = snap
                .players
                .iter()
                .find(|p| p.id == my_id)
                .map_or(100.0, |p| p.troops.max(100.0)) as f32;
            let total_incoming_troops: f32 = snap
                .attacks
                .iter()
                .filter(|attack| attack.target_owner == my_id && attack.troops > 0.0)
                .map(|attack| attack.troops as f32)
                .sum();
            let under_attack_severity = if unique_attackers > 0 {
                ((total_incoming_troops / my_troops) * 0.7
                    + (unique_attackers.saturating_sub(1) as f32) * 0.25)
                    .clamp(0.15, 1.0)
            } else {
                0.0
            };
            let first_incoming = snap
                .attacks
                .iter()
                .find(|attack| attack.target_owner == my_id && attack.troops > 0.0);
            let under_attack_spatial = first_incoming
                .map(|attack| self.spatial_sound_params(attack.front_cx, attack.front_cy));

            if unique_attackers > 0 {
                let should_flash = self
                    .ui
                    .last_player_attack_flash_time
                    .get(&my_id)
                    .copied()
                    .map(|last| now.duration_since(last).as_secs_f32() >= 1.0)
                    .unwrap_or(true);

                if should_flash || being_attacked_triggered {
                    self.ui
                        .border_flashes
                        .push(crate::app::BorderFlashInstance {
                            player_id: my_id,
                            start_time: now,
                            attacker_count: unique_attackers as u32,
                        });
                    self.ui.last_player_attack_flash_time.insert(my_id, now);
                }
            } else {
                self.ui.last_player_attack_flash_time.remove(&my_id);
            }

            if being_attacked_triggered {
                self.ui
                    .trigger_viewport_alert(crate::app::ViewportAlertKind::UnderAttack);
            }
            self.sfx.update_under_attack(
                now,
                unique_attackers > 0,
                under_attack_sound_triggered,
                under_attack_severity,
                under_attack_spatial,
            );

            // Detect major local attacks that stalled / stopped cold against a living enemy.
            if my_id != 0
                && snap.tick > existing.tick
                && existing.phase == GamePhase::Playing
                && snap.phase == GamePhase::Playing
            {
                for old_attack in &existing.attacks {
                    if old_attack.owner_id != my_id
                        || old_attack.target_owner == 0
                        || old_attack.retreating
                        || old_attack.troops < 500.0_f64.max((my_troops as f64) * 0.15)
                        || !old_attack.front_cx.is_finite()
                        || !old_attack.front_cy.is_finite()
                        || (old_attack.front_cx == 0.0 && old_attack.front_cy == 0.0)
                    {
                        continue;
                    }
                    // Snapshots preserve the engine's attack ID order.
                    let still_active = snap
                        .attacks
                        .binary_search_by_key(&old_attack.id, |a| a.id)
                        .is_ok_and(|index| snap.attacks[index].troops > 0.0);
                    if still_active || intents.iter().any(|stamped| {
                        stamped.player_id == my_id && matches!(stamped.intent,
                            GameplayIntent::CancelAttack { attack_id } if attack_id == old_attack.id)
                    }) {
                        continue;
                    }
                    if snap
                        .players
                        .iter()
                        .any(|p| p.id == old_attack.target_owner && p.alive)
                    {
                        let world = [old_attack.front_cx + 0.5, old_attack.front_cy + 0.5];
                        let severity = ((old_attack.troops as f32) / my_troops).clamp(0.2, 1.0);
                        if self.ui.push_attack_stalled(world, now) {
                            self.sfx.play_attack_stalled(
                                severity,
                                self.spatial_sound_params(world[0], world[1]),
                            );
                        }
                        break;
                    }
                }
            }

            // Play completion feedback for local structures and detect captured enemy structures in regular games.
            let mut best_captured: Option<(sow_core::game::BuildingKind, u32)> = None;
            let map_w = self.sim.map_w.max(1);
            let vfx_blasts = crate::theme::dev_config::DevConfig::with(|dev| dev.vfx_blasts);
            let allow_demolition_vfx = vfx_blasts
                && existing.phase == sow_core::game::GamePhase::Playing
                && !self.ui.app.settings_state.reduced_motion;
            for b_new in &snap.buildings {
                if let Some((old_owner, old_under_construction, old_active_level)) =
                    old_buildings.remove(&b_new.id)
                {
                    // Queued levels stay under construction while active_level advances.
                    if old_under_construction
                        && (!b_new.under_construction || b_new.active_level() > old_active_level)
                        && b_new.owner_id == my_id
                        && my_id != 0
                    {
                        let wx = (b_new.tile_idx % map_w) as f32 + 0.5;
                        let wy = (b_new.tile_idx / map_w) as f32 + 0.5;
                        self.sfx.play_completion(
                            now,
                            crate::building_sound_kind(b_new.kind),
                            self.spatial_sound_params(wx, wy),
                        );
                    }
                    if allow_demolition_vfx && b_new.active_level() < old_active_level {
                        self.ui
                            .blast_scene
                            .spawn_building_demolition(b_new, self.sim.map_w, now);
                        let wx = (b_new.tile_idx % map_w) as f32 + 0.5;
                        let wy = (b_new.tile_idx / map_w) as f32 + 0.5;
                        self.sfx
                            .play_building_demolished(now, self.spatial_sound_params(wx, wy));
                    }
                    if !self.sim.config.tutorial
                        && my_id != 0
                        && old_owner != 0
                        && old_owner != my_id
                        && b_new.owner_id == my_id
                    {
                        let replace = best_captured.is_none_or(|(best_kind, _)| {
                            crate::app::structure_capture_priority(b_new.kind)
                                > crate::app::structure_capture_priority(best_kind)
                        });
                        if replace {
                            best_captured = Some((b_new.kind, b_new.tile_idx));
                        }
                    }
                }
            }
            if let Some((kind, tile_idx)) = best_captured {
                let wx = (tile_idx % map_w) as f32 + 0.5;
                let wy = (tile_idx / map_w) as f32 + 0.5;
                let step = self.ui.push_cascade_callout(
                    wx,
                    wy,
                    "CAPTURED".to_string(),
                    None,
                    crate::app::CascadeCalloutKind::Capture,
                    Some(crate::app::CascadeIcon::Building(kind)),
                    18.0,
                    now,
                );
                self.sfx
                    .play_cascade(step, self.spatial_sound_params(wx, wy));
            }

            if self.ui.blast_scene.has_pending_nuked_fleets() {
                self.ui.blast_scene.register_dying_ships(
                    &existing.fleets,
                    &snap.players,
                    self.sim.map_w,
                );
            }

            if !old_buildings.is_empty()
                && (self.ui.blast_scene.has_recent_detonations() || allow_demolition_vfx)
            {
                let mut vanished = Vec::with_capacity(old_buildings.len());
                for building in &existing.buildings {
                    if !old_buildings.contains_key(&building.id) {
                        continue;
                    }
                    if building.kind != sow_core::game::BuildingKind::City
                        && snap.buildings.iter().any(|surviving| {
                            surviving.kind == sow_core::game::BuildingKind::City
                                && surviving.tile_idx == building.tile_idx
                        })
                    {
                        if allow_demolition_vfx && !self.ui.blast_scene.has_recent_detonations() {
                            self.ui.blast_scene.spawn_building_demolition(
                                building,
                                self.sim.map_w,
                                now,
                            );
                        }
                        continue;
                    }
                    vanished.push(building.clone());
                }
                self.ui.blast_scene.register_dying_buildings(
                    &vanished,
                    self.sim.map_w,
                    now,
                    allow_demolition_vfx,
                );
            } else if self.ui.blast_scene.has_recent_detonations() {
                self.ui
                    .blast_scene
                    .register_dying_buildings(&[], self.sim.map_w, now, false);
            }

            if !existing.dirty_tiles.is_empty() {
                existing.dirty_tiles.append(&mut snap.dirty_tiles);
                snap.dirty_tiles = existing.dirty_tiles;
            }
        }
        self.ui.blast_scene.clear_pending_nuked_fleets();
        let team_betrayal_enabled = self.sim.config.game_mode == "Teams"
            && self
                .sim
                .engine
                .as_ref()
                .is_some_and(|engine| engine.campaign_unlocks.is_none());
        retain_active_local_betrayal_owners(
            &mut self.ui.local_betrayal_owners,
            &snap.players,
            my_id,
            team_betrayal_enabled,
        );
        if my_id != 0
            && snap.players.iter().any(|player| {
                player.id == my_id
                    && if team_betrayal_enabled {
                        player.can_retaliate
                    } else {
                        player.traitor
                    }
            })
        {
            self.ui.local_betrayal_owners.insert(my_id);
        }
        if team_betrayal_enabled
            && let Some(team) = snap
                .players
                .iter()
                .find(|player| player.id == my_id)
                .and_then(|player| player.team)
        {
            self.ui.local_betrayal_owners.extend(
                snap.players
                    .iter()
                    .filter(|player| player.team == Some(team) && player.can_retaliate)
                    .map(|player| player.id),
            );
        }
    }

    pub(crate) fn process_nuke_alerts(&mut self, snap: &SimSnapshot) {
        // Process nuke alerts into HUD notifications
        let my_id = self.sim.my_player_id.unwrap_or(0);
        for alert in &snap.nuke_alerts {
            let attacker_name = snap
                .players
                .iter()
                .find(|p| p.id == alert.owner_id)
                .map(|p| sow_core::player::display_name(p.id, &p.name, p.player_type))
                .unwrap_or_else(|| format!("Player {}", alert.owner_id));

            // Determine victim from tile ownership in previous snapshot state
            let tile_idx = alert.tile_y * self.sim.map_w + alert.tile_x;
            let victim_id = self
                .gfx
                .map_renderer
                .as_ref()
                .and_then(|mr| mr.owners.get(tile_idx as usize).copied())
                .unwrap_or(0);
            if !nuke_alert_targets_player(alert.owner_id, victim_id, my_id) {
                continue;
            }
            let victim_name = if victim_id == 0 {
                format!("({}, {})", alert.tile_x, alert.tile_y)
            } else {
                snap.players
                    .iter()
                    .find(|p| p.id == victim_id)
                    .map(|p| sow_core::player::display_name(p.id, &p.name, p.player_type))
                    .unwrap_or_else(|| format!("Player {}", victim_id))
            };

            let text = crate::ui::UiText::new("hud.nuke_struck")
                .with("attacker", attacker_name)
                .with("victim", victim_name);
            let priority = if victim_id == my_id && my_id != 0 {
                4
            } else if alert.owner_id == my_id {
                3
            } else {
                2
            };
            self.ui.app.hud_state.push_notification_for_players(
                text,
                [Some(alert.owner_id), (victim_id != 0).then_some(victim_id)],
                priority,
                Some(format!("nuke:{}:{victim_id}", alert.owner_id)),
                false,
            );
        }
    }

    /// Emits a single cozy artisan work tick while one or more local upgrades are active.
    pub(crate) fn update_upgrade_progress_sfx(&mut self, now: web_time::Instant) {
        if self.ui.app.phase != crate::ClientPhase::Playing
            || self.sim.paused
            || self.ui.observing
            || self.sim.map_w == 0
        {
            return;
        }
        let Some(my_id) = self.sim.my_player_id.filter(|id| *id != 0) else {
            return;
        };
        let Some(snap) = self.sim.current_snapshot.as_ref() else {
            return;
        };
        if !matches!(snap.phase, sow_core::game::GamePhase::Playing) {
            return;
        }
        let zoom = self.input.camera_zoom.max(0.001);
        let center_wx = (self.input.screen_w * 0.5 - self.input.camera_x) / zoom;
        let center_wy = (self.input.screen_h * 0.5 - self.input.camera_y) / zoom;
        let map_w = self.sim.map_w;

        let mut best: Option<(f32, sow_core::game::BuildingKind, f32, f32)> = None;
        for b in &snap.buildings {
            if b.owner_id != my_id || !b.under_construction || b.level <= 1 {
                continue;
            }
            let wx = (b.tile_idx % map_w) as f32 + 0.5;
            let wy = (b.tile_idx / map_w) as f32 + 0.5;
            let [px, py] = self.input.project_board([wx, wy]);
            let dx = px - center_wx;
            let dy = py - center_wy;
            let dist_sq = dx * dx + dy * dy;
            if best.is_none_or(|(best_dist, ..)| dist_sq < best_dist) {
                best = Some((dist_sq, b.kind, wx, wy));
            }
        }
        if let Some((_, kind, wx, wy)) = best {
            let spatial = self.spatial_sound_params(wx, wy);
            self.sfx
                .update_upgrade_progress(now, Some((crate::building_sound_kind(kind), spatial)));
        }
    }
}

fn new_mutual_alliances(
    old: &[sow_core::protocol::PlayerSnapshot],
    new: &[sow_core::protocol::PlayerSnapshot],
    my_id: u16,
) -> Vec<[u16; 2]> {
    if my_id == 0 {
        return Vec::new();
    }
    let old_by_id: HashMap<u16, &sow_core::protocol::PlayerSnapshot> =
        old.iter().map(|player| (player.id, player)).collect();
    let new_by_id: HashMap<u16, &sow_core::protocol::PlayerSnapshot> =
        new.iter().map(|player| (player.id, player)).collect();
    let mut pairs = Vec::new();
    for player in new {
        if player.id == 0 {
            continue;
        }
        for &other_id in &player.alliances {
            if other_id == 0
                || player.id >= other_id
                || (player.id != my_id && other_id != my_id)
                || !new_by_id
                    .get(&other_id)
                    .is_some_and(|other| other.alliances.contains(&player.id))
            {
                continue;
            }
            let was_mutual = old_by_id
                .get(&player.id)
                .is_some_and(|previous| previous.alliances.contains(&other_id))
                && old_by_id
                    .get(&other_id)
                    .is_some_and(|previous| previous.alliances.contains(&player.id));
            if !was_mutual {
                pairs.push([player.id, other_id]);
            }
        }
    }
    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

fn newly_local_betrayal_owners(
    old: &[sow_core::protocol::PlayerSnapshot],
    new: &[sow_core::protocol::PlayerSnapshot],
    my_id: u16,
) -> Vec<u16> {
    if my_id == 0 {
        return Vec::new();
    }
    let Some(old_me) = old.iter().find(|player| player.id == my_id) else {
        return Vec::new();
    };
    let Some(new_me) = new.iter().find(|player| player.id == my_id) else {
        return Vec::new();
    };
    let mut owners = Vec::new();
    if new_me.traitor {
        owners.push(my_id);
    }
    owners.extend(
        old_me
            .alliances
            .iter()
            .filter(|ally_id| !new_me.alliances.contains(*ally_id))
            .filter(|ally_id| {
                new.iter()
                    .any(|player| player.id == **ally_id && player.traitor)
            })
            .copied(),
    );
    owners
}

fn retain_active_local_betrayal_owners(
    owners: &mut std::collections::BTreeSet<u16>,
    players: &[sow_core::protocol::PlayerSnapshot],
    my_id: u16,
    retaliation_only: bool,
) {
    if my_id == 0 {
        owners.clear();
        return;
    }
    owners.retain(|owner_id| {
        players.iter().any(|player| {
            player.id == *owner_id
                && if retaliation_only {
                    player.can_retaliate
                } else {
                    player.traitor
                }
        })
    });
}

fn nuke_alert_targets_player(attacker_id: u16, victim_id: u16, my_id: u16) -> bool {
    my_id != 0 && (attacker_id == my_id || victim_id == my_id)
}
