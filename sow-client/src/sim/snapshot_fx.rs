use crate::app::{RoutineFeedback, SowApp};
use crate::render::world::UpgradeBurst;
use sow_core::{
    game::{BuildingKind, GamePhase},
    protocol::{BuildingSnapshot, GameplayIntent, SimSnapshot, StampedIntent},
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
        // This tick's own gains, before they merge with an unconsumed snapshot below.
        self.ui
            .blast_scene
            .feed_attack_gains(&snap.dirty_tiles, my_id, self.sim.map_w, now);
        if crate::theme::dev_config::DevConfig::with(|dev| dev.vfx_blasts)
            && let Some(engine) = self.sim.engine.as_ref()
        {
            self.ui
                .blast_scene
                .feed_defense(engine, &snap.attacks, &snap.dirty_tiles, my_id, now);
        }
        // One defense sound per snapshot: raises queued last tick are heard here too.
        if let Some(sound) = self.ui.blast_scene.take_defense_sound() {
            let spatial = self.spatial_sound_params(sound.world[0], sound.world[1]);
            self.sfx
                .play_defense(now, sound.era, sound.kind as u8, spatial);
        }
        let live_upgrades = my_id != 0
            && self.ui.app.phase == crate::ClientPhase::Playing
            && !self.ui.is_spectating
            && !self.ui.observing
            && self.ui.app.hud_state.sync_state.is_none()
            && snap.phase == GamePhase::Playing
            && self.sim.current_snapshot.as_ref().is_some_and(|previous| {
                previous.phase == GamePhase::Playing
                    && snap.tick >= previous.tick
                    && snap.tick <= previous.tick.saturating_add(1)
            });
        if !live_upgrades {
            self.ui.upgrade_feedback.clear();
        }
        if let Some(mut existing) = self.sim.current_snapshot.take() {
            if !self.ui.is_spectating && !self.ui.observing {
                for ally_id in new_personal_allies(&existing.players, &snap.players, my_id) {
                    self.ui.trigger_alliance_celebration(ally_id, now);
                }
            }
            self.ui
                .local_betrayal_owners
                .extend(newly_local_betrayal_owners(
                    &existing.players,
                    &snap.players,
                    my_id,
                ));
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
                        let is_new_or_increased = existing
                            .attacks
                            .binary_search_by_key(&attack.id, |old| old.id)
                            .map_or(true, |index| attack.troops > existing.attacks[index].troops);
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
                            self.sfx.play_betrayal(true);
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
                                now,
                                severity,
                                self.spatial_sound_params(world[0], world[1]),
                            );
                        }
                        break;
                    }
                }
            }

            // Play completion feedback for local structures; capture feedback is driven by the
            // authoritative StructureCaptured event so streaks count every captured building.
            let mut completion = None;
            let mut upgrade_burst = None;
            let mut local_demolished_count: u32 = 0;
            let mut demolished_wx_sum: f32 = 0.0;
            let mut demolished_wy_sum: f32 = 0.0;
            // Highest level among them (its Era picks the material) and whether a City fell.
            let mut demolished_level: u8 = 1;
            let mut demolished_city = false;
            let map_w = self.sim.map_w.max(1);
            let vfx_blasts = crate::theme::dev_config::DevConfig::with(|dev| dev.vfx_blasts);
            let allow_demolition_vfx = vfx_blasts
                && existing.phase == sow_core::game::GamePhase::Playing
                && !self.ui.app.settings_state.reduced_motion;
            let detonated = self.ui.blast_scene.has_recent_detonations();
            let mut vanished = Vec::new();
            let automating_builds = crate::era_automates_builds(self.sim.engine.as_ref(), my_id);
            for (b_old, current) in previous_buildings(&existing.buildings, &snap.buildings) {
                let Some(b_new) = current else {
                    if detonated || allow_demolition_vfx {
                        vanished.push(b_old);
                    }
                    continue;
                };
                let old_owner = b_old.owner_id;
                if old_owner == b_new.owner_id
                    && b_old.level == b_new.level
                    && b_old.under_construction == b_new.under_construction
                {
                    continue;
                }
                if vfx_blasts && let Some(engine) = self.sim.engine.as_ref() {
                    self.ui
                        .blast_scene
                        .raise_defense(engine, b_old, b_new, my_id, now);
                }
                if live_upgrades
                    && old_owner == my_id
                    && b_new.owner_id == my_id
                    && b_new.under_construction
                    && b_new.level > 1
                    && (!b_old.under_construction || b_new.level > b_old.level)
                {
                    upgrade_burst
                        .get_or_insert_with(|| UpgradeBurst::new(&self.input, map_w, now))
                        .record(&mut self.ui.upgrade_feedback, b_new, snap, &self.input);
                }
                // Queued levels stay under construction while active_level advances.
                if completion.is_none()
                    && my_id != 0
                    && b_new.owner_id == my_id
                    && (!automating_builds || self.ui.manual_build_tiles.contains(&b_new.tile_idx))
                    && b_old.under_construction
                    && (!b_new.under_construction || b_new.active_level() > b_old.active_level())
                {
                    completion = Some(RoutineFeedback::BuildingReady {
                        tile: b_new.tile_idx,
                        kind: b_new.kind,
                    });
                }
                if allow_demolition_vfx && b_new.active_level() < b_old.active_level() {
                    self.ui
                        .blast_scene
                        .spawn_building_demolition(b_new, self.sim.map_w, now);
                }
                if my_id != 0
                    && b_new.owner_id == my_id
                    && existing.phase == sow_core::game::GamePhase::Playing
                    && b_new.active_level() < b_old.active_level()
                {
                    local_demolished_count += 1;
                    demolished_level = demolished_level.max(b_old.active_level());
                    demolished_wx_sum += (b_new.tile_idx % map_w) as f32 + 0.5;
                    demolished_wy_sum += (b_new.tile_idx / map_w) as f32 + 0.5;
                }
            }
            if let Some(completion) = completion {
                self.ui.routine_feedback.submit(completion, now);
            }

            if self.ui.blast_scene.has_pending_nuked_fleets() {
                self.ui.blast_scene.register_dying_ships(
                    &existing.fleets,
                    &snap.players,
                    self.sim.map_w,
                );
            }

            if detonated && !std::sync::Arc::ptr_eq(&existing.railway_links, &snap.railway_links) {
                self.ui.blast_scene.register_nuked_carts(
                    &existing.railway_links,
                    &snap.railway_links,
                    snap.tick,
                    self.sim.map_w,
                );
            }

            if vanished.iter().any(|b| b.kind != BuildingKind::City) {
                let surviving_cities: HashSet<u32> = snap
                    .buildings
                    .iter()
                    .filter(|b| b.kind == BuildingKind::City)
                    .map(|b| b.tile_idx)
                    .collect();
                vanished.retain(|building| {
                    if building.kind == BuildingKind::City
                        || !surviving_cities.contains(&building.tile_idx)
                    {
                        return true;
                    }
                    if allow_demolition_vfx && !detonated {
                        self.ui.blast_scene.spawn_building_demolition(
                            building,
                            self.sim.map_w,
                            now,
                        );
                    }
                    false
                });
            }
            if my_id != 0 && existing.phase == sow_core::game::GamePhase::Playing {
                for building in &vanished {
                    if building.owner_id == my_id {
                        local_demolished_count += 1;
                        demolished_level = demolished_level.max(building.active_level());
                        demolished_city |= building.kind == sow_core::game::BuildingKind::City;
                        demolished_wx_sum += (building.tile_idx % map_w) as f32 + 0.5;
                        demolished_wy_sum += (building.tile_idx / map_w) as f32 + 0.5;
                    }
                }
            }
            if local_demolished_count > 0 {
                let count_f = local_demolished_count as f32;
                let avg_wx = demolished_wx_sum / count_f;
                let avg_wy = demolished_wy_sum / count_f;
                self.sfx.play_building_demolished(
                    now,
                    local_demolished_count,
                    demolished_level.clamp(1, 8) - 1,
                    demolished_city,
                    self.spatial_sound_params(avg_wx, avg_wy),
                );
            }
            if detonated || !vanished.is_empty() {
                self.ui.blast_scene.register_dying_buildings(
                    vanished.iter().copied(),
                    self.sim.map_w,
                    now,
                    allow_demolition_vfx,
                );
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
        if !self.sfx.take_upgrade_progress_sample(now) {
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
                .play_upgrade_progress(crate::building_sound_kind(kind), spatial);
        }
    }
}

/// The engine keeps buildings sorted by ID, so matching snapshots needs one forward pass.
fn previous_buildings<'a>(
    before: &'a [BuildingSnapshot],
    mut after: &'a [BuildingSnapshot],
) -> impl Iterator<Item = (&'a BuildingSnapshot, Option<&'a BuildingSnapshot>)> {
    before.iter().map(move |old| {
        while let [current, rest @ ..] = after {
            match current.id.cmp(&old.id) {
                std::cmp::Ordering::Less => after = rest,
                std::cmp::Ordering::Equal => {
                    after = rest;
                    return (old, Some(current));
                }
                std::cmp::Ordering::Greater => break,
            }
        }
        (old, None)
    })
}

fn new_personal_allies(
    old: &[sow_core::protocol::PlayerSnapshot],
    new: &[sow_core::protocol::PlayerSnapshot],
    my_id: u16,
) -> Vec<u16> {
    if my_id == 0 {
        return Vec::new();
    }
    let Some(new_me) = new.iter().find(|player| player.id == my_id) else {
        return Vec::new();
    };
    if new_me.alliances.is_empty() {
        return Vec::new();
    }
    let old_me = old.iter().find(|player| player.id == my_id);
    let new_by_id: HashMap<u16, &sow_core::protocol::PlayerSnapshot> =
        new.iter().map(|player| (player.id, player)).collect();
    let old_by_id: HashMap<u16, &sow_core::protocol::PlayerSnapshot> =
        old.iter().map(|player| (player.id, player)).collect();

    let mut allies = Vec::new();
    for &ally_id in &new_me.alliances {
        if ally_id == 0
            || ally_id == my_id
            || !new_by_id
                .get(&ally_id)
                .is_some_and(|ally| ally.alliances.contains(&my_id))
        {
            continue;
        }
        let was_mutual = old_me.is_some_and(|me| me.alliances.contains(&ally_id))
            && old_by_id
                .get(&ally_id)
                .is_some_and(|ally| ally.alliances.contains(&my_id));
        if !was_mutual {
            allies.push(ally_id);
        }
    }
    allies.sort_unstable();
    allies.dedup();
    allies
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
