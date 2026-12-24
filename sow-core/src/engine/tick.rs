use crate::engine::SowEngine;

/// Per-phase microsecond breakdown of [`SowEngine::execute_ai_think`] captured by [`SowEngine::tick_profiled`].
#[derive(Clone, Copy, Debug, Default)]
pub struct AiThinkProfile {
    pub schedule_us: u64,
    pub emotes_us: u64,
    pub cache_refresh_us: u64,
    pub diplomacy_index_us: u64,
    pub council_build_us: u64,
    pub council_combat_us: u64,
    pub bot_build_us: u64,
    pub bot_combat_us: u64,
    pub bot_diplomacy_us: u64,
    pub bot_fleets_us: u64,
    pub apply_intents_us: u64,
    pub slots_total: u32,
    pub slots_council: u32,
    pub slots_ghost: u32,
    pub slots_nation: u32,
    pub slots_tribe: u32,
    pub decisions_applied: u32,
    pub active_emotes: u32,
}

/// Per-phase microsecond breakdown and live entity counts captured by [`SowEngine::tick_profiled`].
/// Pure POD struct so `sow-core` remains clock-free and 100% deterministic.
#[derive(Clone, Copy, Debug, Default)]
pub struct TickProfile {
    pub tick: u64,
    pub total_us: u64,
    pub income_us: u64,
    pub ai_think_us: u64,
    pub ai: AiThinkProfile,
    pub construction_us: u64,
    pub projectiles_us: u64,
    pub sam_us: u64,
    pub combat_us: u64,
    pub sync_buildings_us: u64,
    pub trade_ships_us: u64,
    pub fleets_us: u64,
    pub auto_emotes_us: u64,
    pub check_winner_us: u64,
    pub telemetry_us: u64,
    pub alliances_decay_us: u64,
    pub snapshot_us: u64,
    pub alive_players: u32,
    pub buildings: u32,
    pub ports: u32,
    pub trade_ships: u32,
    pub warships: u32,
    pub transports: u32,
    pub attacks: u32,
    pub total_border_tiles: u32,
    /// Owner updates emitted in the snapshot produced immediately after this tick.
    pub dirty_tile_updates: u32,
}

impl SowEngine {
    pub(crate) fn sync_building_ownership(&mut self) {
        if self.state.map.dirty_tiles.is_empty() {
            return;
        }
        let mut transfers = Vec::new();
        for (idx, b) in self.buildings.iter_mut().enumerate() {
            let col = b.tile_idx % self.state.map.width;
            let row = b.tile_idx / self.state.map.width;
            let tile_owner = self.state.map.owner_id(col, row);

            // Only transfer if the tile has a new valid owner
            if tile_owner != 0 && tile_owner != b.owner_id {
                let old_owner = b.owner_id;
                let new_owner = tile_owner;
                let kind = b.kind;

                // Transfer ownership and drop any prepaid queued follow-up upgrades.
                b.owner_id = new_owner;
                if b.active_level() != 0 {
                    self.upgrade_targets.remove(&b.id);
                }
                let level = b.level.max(1);
                if let Some(captured) = self
                    .captured_buildings
                    .get(&b.id)
                    .copied()
                    .filter(|captured| captured.builder_id == new_owner)
                {
                    // Its builder is back: the levels they paid for count again, at full output.
                    b.base_level = captured.builder_base.min(level);
                    self.captured_buildings.remove(&b.id);
                } else {
                    // The capturer paid for none of its levels, so all of them fall off.
                    let captured = self.captured_buildings.entry(b.id).or_insert(
                        crate::building::CapturedBuilding {
                            builder_id: old_owner,
                            builder_base: b.base_level,
                            inherited_work: false,
                            since_tick: 0,
                        },
                    );
                    captured.since_tick = self.state.tick;
                    captured.inherited_work = b.under_construction;
                    b.base_level = level;
                }
                transfers.push((idx, *b, old_owner));
                self.building_aggregates_dirty = true;
                if kind == crate::game::BuildingKind::Port {
                    self.sea_lanes_dirty = true;
                }
                if kind == crate::game::BuildingKind::Tower {
                    self.defense_grid_dirty = true;
                    self.bot_sam_tiles_cache = None;
                }
                if kind == crate::game::BuildingKind::City {
                    self.defense_grid_dirty = true;
                    self.render_defense_dirty = true;
                    self.bot_sam_tiles_cache = None;
                }
                if kind == crate::game::BuildingKind::SAM {
                    self.bot_sam_tiles_cache = None;
                }

                // Update player counts if necessary
                if kind == crate::game::BuildingKind::City {
                    if old_owner != 0
                        && let Some(p) = self.state.player_mut(old_owner)
                    {
                        p.cities = p.cities.saturating_sub(1);
                    }
                    if new_owner != 0
                        && let Some(p) = self.state.player_mut(new_owner)
                    {
                        p.cities += 1;
                    }
                }
            }
        }

        for (idx, building, old_owner) in transfers {
            self.record_building_owner_changed_in_ai_cache(idx, building, old_owner);
            if let Some(state) = self.building_productions.get_mut(&building.id) {
                state.arsenal_build = None;
                state.warship_queue.clear();
            }
            self.state
                .events
                .push(crate::game::GameEvent::StructureCaptured {
                    building_id: building.id,
                    kind: building.kind,
                    level: building.level,
                    new_owner: building.owner_id,
                    old_owner,
                    tile_idx: building.tile_idx,
                });
            if self.state.config.tutorial
                && !building.under_construction
                && self.state.player(building.owner_id).is_some_and(|p| {
                    p.player_type == crate::player::PlayerType::Human && !p.is_ai_controlled
                })
            {
                let bonus_troops = f64::from(building.level.max(1)) * 120.0;
                let bonus_gold = f64::from(building.level.max(1)) * 30.0;
                if let Some(attack) = self.attacks.iter_mut().find(|a| {
                    a.owner_id == building.owner_id
                        && !a.retreating
                        && a.target_owner == old_owner
                        && a.troops > 0.0
                }) {
                    attack.troops += bonus_troops;
                } else if let Some(player) = self.state.player_mut(building.owner_id) {
                    player.credit_troops_capped(bonus_troops, player.max_troops);
                }
                if let Some(player) = self.state.player_mut(building.owner_id) {
                    player.credit_gold(bonus_gold);
                }
                self.record_blitz_cascade_tick();
            }
            self.hero_structure_transferred(building, old_owner);
        }
    }

    pub fn tick(&mut self) {
        let _ = self.tick_inner(None::<&mut fn() -> u64>);
    }

    /// Runs one simulation tick identically to [`Self::tick`] while measuring each subsystem
    /// with the caller-provided microsecond monotonic clock.
    pub fn tick_profiled(&mut self, mut now_us: impl FnMut() -> u64) -> TickProfile {
        self.tick_inner(Some(&mut now_us)).unwrap_or_default()
    }

    fn tick_inner<F: FnMut() -> u64>(&mut self, mut clock: Option<&mut F>) -> Option<TickProfile> {
        let t_start = clock.as_mut().map(|c| c());
        if let crate::game::GamePhase::Spawning { end_tick } = self.state.phase {
            self.state.tick += 1;

            // ── Stagger ghost (is_ai_controlled) spawns across the deploy window ──
            // Each unspawned ghost has a deterministic spawn moment, uniformly and
            // independently placed in [1, end_tick-1] via WyRand(seed ^ pid). When
            // the current tick reaches that moment, the ghost is placed via the
            // same find_valid_spawn + place_spawn path used by the safety net
            // below. This avoids both a continuous scatter-storm and a mass-pop
            // at the end of the deploy window.
            // Each ghost fires AT MOST once; any that miss (no valid tile) are
            // caught by the safety net at the phase transition. Deterministic →
            // lockstep-safe across all clients (same seed, same pid → same moment).
            if end_tick >= 2 {
                use crate::rng::NextIntExt;
                use wyrand::WyRand;
                let now = self.state.tick;
                let seed = self.state.seed;
                // Collect due ghosts in ascending pid order for deterministic
                // tile ownership progression (find_valid_spawn sees prior spawns).
                let due: Vec<u16> = self
                    .state
                    .players
                    .iter()
                    .filter(|p| {
                        p.is_ai_controlled && !p.has_spawned && {
                            let mut m = WyRand::new(seed.wrapping_add(p.id as u64));
                            m.next_int(1, (end_tick as i32) - 1) as u64 == now
                        }
                    })
                    .map(|p| p.id)
                    .collect();
                for pid in due {
                    let mut rng = WyRand::new(seed.wrapping_add(pid as u64).wrapping_add(now));
                    // Team ghosts land anywhere in their team's zone; other
                    // players take any free land. (The world-map path lands
                    // here: random_spawn=false, so spawn_human never places
                    // anyone.)
                    let team = self
                        .state
                        .players
                        .iter()
                        .find(|p| p.id == pid)
                        .and_then(|p| p.team);
                    let spawn_point = match team {
                        Some(t) => self.team_member_spawn(&mut rng, &t),
                        None => self.find_valid_spawn(&mut rng),
                    };
                    if let Some((sx, sy)) = spawn_point {
                        self.state.place_spawn(pid, sx, sy);
                    }
                }
            }

            self.ghost_deploy_moves(self.state.tick, end_tick);

            if self.state.tick >= end_tick {
                self.state.phase = crate::game::GamePhase::Playing;
                // Auto-spawn players who missed the window
                let unspawned: Vec<u16> = self
                    .state
                    .players
                    .iter()
                    .filter(|p| !p.has_spawned)
                    .map(|p| p.id)
                    .collect();

                for pid in unspawned {
                    use wyrand::WyRand;
                    let mut rng = WyRand::new(self.state.seed.wrapping_add(pid as u64));
                    // Teamed stragglers (incl. real humans) land with their
                    // team too — the team must not split at spawn.
                    let team = self
                        .state
                        .players
                        .iter()
                        .find(|p| p.id == pid)
                        .and_then(|p| p.team);
                    let spawn_point = match team {
                        Some(t) => self.team_member_spawn(&mut rng, &t),
                        None => self.find_valid_spawn(&mut rng),
                    };
                    if let Some((sx, sy)) = spawn_point {
                        self.state.place_spawn(pid, sx, sy);
                        log::info!("Auto-spawned missing player {} at {}, {}", pid, sx, sy);
                    }
                }
                self.bind_campaign_factions();
            }
            if self.state.config.ranked_1v1 {
                self.check_winner();
            }
            return t_start.map(|s| TickProfile {
                tick: self.state.tick,
                total_us: clock.as_mut().map_or(0, |c| c().saturating_sub(s)),
                ..TickProfile::default()
            });
        }

        if self.state.phase != crate::game::GamePhase::Playing {
            return t_start.map(|s| TickProfile {
                tick: self.state.tick,
                total_us: clock.as_mut().map_or(0, |c| c().saturating_sub(s)),
                ..TickProfile::default()
            });
        }
        self.state.events.clear(); // Prevent unbounded memory leak (was growing infinitely on tile capture)
        #[cfg(target_arch = "wasm32")]
        self.match_combat_by_pair.clear();
        self.state.tick();

        macro_rules! measure_phase {
            ($body:expr) => {{
                let phase_start = clock.as_mut().map(|c| c());
                $body;
                match (phase_start, clock.as_mut()) {
                    (Some(s), Some(c)) => c().saturating_sub(s),
                    _ => 0,
                }
            }};
        }

        let income_us = measure_phase!({
            self.execute_income();
            self.prune_alliance_diplomacy();
        });
        let (ai_think_us, mut ai_profile) = {
            let phase_start = clock.as_mut().map(|c| c());
            let profile = self.execute_ai_think_inner(clock.as_deref_mut());
            let elapsed = match (phase_start, clock.as_mut()) {
                (Some(s), Some(c)) => c().saturating_sub(s),
                _ => 0,
            };
            (elapsed, profile)
        };
        let construction_us = measure_phase!({
            self.execute_construction();
            self.execute_eras();
        });
        let projectiles_us = measure_phase!(self.execute_projectiles());
        let sam_us = measure_phase!(self.execute_sam());
        let combat_us = measure_phase!({
            self.execute_airdrops();
            self.execute_combat();
            self.apply_campaign_support();
            self.update_campaign_assault();
        });
        let sync_buildings_us = measure_phase!(self.sync_building_ownership());
        let trade_ships_us = measure_phase!(self.execute_trade_ships());
        let fleets_us = measure_phase!(self.execute_fleets());
        let auto_emotes_us = measure_phase!(self.auto_emote_tile_capture_reactions());
        let check_winner_us = measure_phase!(self.check_winner());
        let telemetry_us = measure_phase!(self.update_match_telemetry());

        let alliances_decay_us = measure_phase!({
            let mut expired_alliances = Vec::new();
            for player in &mut self.state.players {
                let pid = player.id;
                player.betrayal_retaliation_ticks =
                    player.betrayal_retaliation_ticks.saturating_sub(1);
                player.recapture_ticks = player.recapture_ticks.saturating_sub(1);
                if !player.alive
                    || player.active_emote.is_some_and(|event| {
                        event.expired(self.state.tick, self.state.config.tick_rate_ms)
                    })
                {
                    player.active_emote = None;
                }

                // Decay alliance timers
                let mut expired_for_player = Vec::new();
                for (&ally_id, timer) in &mut player.alliance_timers {
                    if *timer > 0 {
                        *timer -= 1;
                        if *timer == 0 {
                            expired_for_player.push(ally_id);
                        }
                    }
                }
                for ally_id in expired_for_player {
                    player.alliances.retain(|&id| id != ally_id);
                    player.alliance_timers.remove(&ally_id);
                    expired_alliances.push((pid, ally_id));
                }
            }

            // Mutual expiration enforcement
            let had_expired = !expired_alliances.is_empty();
            for (a, b) in expired_alliances {
                if let Some(p_b) = self.state.player_mut(b) {
                    p_b.alliances.retain(|&id| id != a);
                    p_b.alliance_timers.remove(&a);
                }
            }
            if had_expired {
                self.building_aggregates_dirty = true;
            }
        });

        t_start.map(|s| {
            let total_us = clock.as_mut().map_or(0, |c| c().saturating_sub(s));
            let mut alive_players = 0u32;
            let mut active_emotes = 0u32;
            let mut total_border_tiles = 0u32;
            for p in &self.state.players {
                if p.alive {
                    alive_players += 1;
                    if p.active_emote.is_some() {
                        active_emotes += 1;
                    }
                    total_border_tiles =
                        total_border_tiles.saturating_add(p.border_tiles.count_ones() as u32);
                }
            }
            ai_profile.active_emotes = active_emotes;
            let ports = self
                .buildings
                .iter()
                .filter(|b| b.kind == crate::game::BuildingKind::Port)
                .count() as u32;
            let mut trade_ships = 0u32;
            let mut warships = 0u32;
            let mut transports = 0u32;
            for f in &self.fleets {
                match f.unit_type {
                    crate::game::UnitType::TradeShip => trade_ships += 1,
                    crate::game::UnitType::Warship => warships += 1,
                    crate::game::UnitType::TransportShip => transports += 1,
                }
            }
            TickProfile {
                tick: self.state.tick,
                total_us,
                income_us,
                ai_think_us,
                ai: ai_profile,
                construction_us,
                projectiles_us,
                sam_us,
                combat_us,
                sync_buildings_us,
                trade_ships_us,
                fleets_us,
                auto_emotes_us,
                check_winner_us,
                telemetry_us,
                alliances_decay_us,
                snapshot_us: 0,
                alive_players,
                buildings: self.buildings.len() as u32,
                ports,
                trade_ships,
                warships,
                transports,
                attacks: self.attacks.len() as u32,
                total_border_tiles,
                dirty_tile_updates: 0,
            }
        })
    }

    fn auto_emote_tile_capture_reactions(&mut self) {
        let mut helping_players = std::collections::BTreeSet::new();
        for event in &self.state.events {
            let Some(capture) = event.tile_capture_summary() else {
                continue;
            };
            let new_owner = capture.new_owner;
            let previous_owner = capture.previous_owner;
            if previous_owner == 0 || previous_owner == new_owner {
                continue;
            }
            if new_owner != 0
                && crate::execution::hero_effects::allied(&self.state, new_owner, previous_owner)
            {
                continue;
            }
            if self
                .state
                .player(previous_owner)
                .is_some_and(|player| player.is_live_human())
            {
                helping_players.insert(previous_owner);
            }
        }

        for defender in helping_players {
            self.trigger_auto_emote(
                defender,
                crate::emote::AutoEmoteEvent::TerritoryLost,
                None,
            );
        }
    }

    fn apply_campaign_support(&mut self) {
        let Some(support) = self.state.config.campaign_support.clone() else {
            return;
        };
        let immediate_on_contact = support.after_defeated.is_empty()
            || support.after_defeated.eq_ignore_ascii_case("immediate");
        if !immediate_on_contact
            && !self
                .state
                .players
                .iter()
                .any(|player| player.name == support.after_defeated && !player.alive)
        {
            return;
        }
        let contact_check_ticks = (1000.0 / self.state.config.tick_rate_ms.max(1.0)).ceil() as u64;
        let immediate_support_due = self
            .campaign_support_next_tick
            .values()
            .any(|&next_tick| next_tick <= self.state.tick);
        if !immediate_support_due && self.state.tick % contact_check_ticks.max(1) != 0 {
            return;
        }
        let Some(receiver) =
            self.state.players.iter().find(|player| {
                player.player_type == crate::player::PlayerType::Human && player.alive
            })
        else {
            return;
        };
        let receiver_id = receiver.id;
        let allied_ids = receiver.alliances.clone();
        let map_w = self.state.map.width;
        let mut contacted = std::collections::HashSet::new();
        for tile in receiver.border_tiles.ones() {
            let x = tile % map_w;
            let y = tile / map_w;
            self.state.map.for_each_neighbor(x, y, |nx, ny| {
                let other_id = self.state.map.owner_id(nx, ny);
                if other_id != 0 && other_id != receiver_id {
                    contacted.insert(other_id);
                }
            });
        }
        let eligible: Vec<(u16, u32)> = self
            .state
            .players
            .iter()
            .filter(|player| {
                player.id != receiver_id
                    && player.player_type != crate::player::PlayerType::Human
                    && player.alive
                    && self.campaign_support_intervals.contains_key(&player.id)
                    && !self.campaign_halted_ids.contains(&player.id)
                    && self.campaign_relations.get(&player.id)
                        == Some(&crate::protocol::CampaignRelation::Allied)
                    && contacted.contains(&player.id)
                    && player.alliances.contains(&receiver_id)
                    && allied_ids.contains(&player.id)
            })
            .map(|player| {
                (
                    player.id,
                    self.campaign_support_intervals
                        .get(&player.id)
                        .copied()
                        .unwrap_or(30),
                )
            })
            .collect();
        let eligible_ids: std::collections::HashSet<u16> =
            eligible.iter().map(|(id, _)| *id).collect();
        self.campaign_support_next_tick
            .retain(|id, _| eligible_ids.contains(id));
        let share = f64::from(support.share_percent) / 100.0;
        for (ally_id, interval_seconds) in eligible {
            let interval_ticks = (u64::from(interval_seconds) * 1000
                / u64::from(self.state.config.tick_rate_ms.max(1.0) as u32))
            .max(1);
            let Some(next_tick) = self.campaign_support_next_tick.get(&ally_id).copied() else {
                let first_delay = if immediate_on_contact {
                    1
                } else {
                    interval_ticks
                };
                self.campaign_support_next_tick
                    .insert(ally_id, self.state.tick.saturating_add(first_delay));
                continue;
            };
            if self.state.tick < next_tick {
                continue;
            }
            self.campaign_support_next_tick
                .insert(ally_id, self.state.tick.saturating_add(interval_ticks));
            let Some(sender) = self.state.player(ally_id) else {
                continue;
            };
            let gold = sender.gold * share;
            let receiver_troop_capacity = self
                .state
                .player(receiver_id)
                .map(|player| (player.max_troops - player.troops).max(0.0))
                .unwrap_or(0.0);
            let troops = (sender.troops * share)
                .min((sender.troops - 1.0).max(0.0))
                .min(receiver_troop_capacity);
            if gold <= 0.0 && troops <= 0.0 {
                continue;
            }
            self.apply_intents(&[crate::protocol::StampedIntent {
                player_id: ally_id,
                intent: crate::protocol::GameplayIntent::SendResources {
                    target_player: receiver_id,
                    gold,
                    troops,
                },
            }]);
        }
    }

    fn check_winner(&mut self) {
        // Campaign objectives decide tutorial completion; the client still handles player death.
        if self.state.config.tutorial || self.state.winner.is_some() {
            return;
        }

        if self.state.total_land_tiles == 0 {
            self.state.total_land_tiles = self
                .state
                .map
                .terrain
                .iter()
                .filter(|t| t.is_land())
                .count() as u32;
            if self.state.total_land_tiles == 0 {
                self.state.total_land_tiles = 1; // Prevent division by zero
            }
        }

        let win_threshold = (self.state.total_land_tiles as f32
            * self.state.config.map_control_win_percentage)
            .ceil() as u32;

        if self.state.config.ranked_1v1 {
            self.check_ranked_duel_winner(win_threshold);
        } else if self.state.config.game_mode == "Teams"
            || crate::game_config::is_coop_game_mode(&self.state.config.game_mode)
        {
            self.check_team_winner(win_threshold);
        } else {
            self.check_ffa_winner(win_threshold);
        }
    }

    fn check_ranked_duel_winner(&mut self, win_threshold: u32) {
        let contenders: Vec<_> = self.state.players.iter().filter(|p| p.is_human()).collect();
        if contenders.len() != 2 {
            return;
        }
        let winner = contenders
            .iter()
            .filter(|p| p.alive && p.tile_count > 0)
            .filter(|p| p.tile_count >= win_threshold)
            .max_by_key(|p| (p.tile_count, std::cmp::Reverse(p.id)))
            .map(|p| p.id);
        let alive: Vec<_> = contenders.iter().filter(|p| p.alive).collect();
        if let Some(id) = winner.or_else(|| (alive.len() == 1).then(|| alive[0].id)) {
            self.end_game(id, None);
        } else if alive.is_empty() {
            self.state.phase = crate::game::GamePhase::GameOver;
        }
    }

    fn check_ffa_winner(&mut self, win_threshold: u32) {
        let mut alive_players = 0;
        let mut last_alive_id = None;
        let mut map_control_winner: Option<(u32, u16)> = None;

        for p in &self.state.players {
            if p.alive && p.tile_count > 0 {
                alive_players += 1;
                last_alive_id = Some(p.id);
                if p.tile_count >= win_threshold
                    && map_control_winner.is_none_or(|(tiles, id)| {
                        p.tile_count > tiles || (p.tile_count == tiles && p.id < id)
                    })
                {
                    map_control_winner = Some((p.tile_count, p.id));
                }
            }
        }

        if let Some((_, wid)) = map_control_winner {
            self.end_game(wid, None);
        } else if alive_players == 1 {
            if let Some(wid) = last_alive_id {
                self.end_game(wid, None);
            }
        } else if alive_players == 0 && !self.state.players.is_empty() {
            self.state.phase = crate::game::GamePhase::GameOver;
        }
    }

    pub(crate) fn check_team_winner(&mut self, win_threshold: u32) {
        use crate::protocol::Team;
        use std::collections::BTreeMap;

        let mut team_tiles: BTreeMap<Team, u32> = BTreeMap::new();
        let mut best_player_on_team: BTreeMap<Team, (u16, u32)> = BTreeMap::new();
        let mut unaffiliated_with_land = 0;

        for p in &self.state.players {
            if !p.alive || p.tile_count == 0 {
                continue;
            }
            let Some(team) = p.team else {
                unaffiliated_with_land += 1;
                continue;
            };
            *team_tiles.entry(team).or_insert(0) += p.tile_count;
            best_player_on_team
                .entry(team)
                .and_modify(|(best_id, best_tiles)| {
                    if p.tile_count > *best_tiles
                        || (p.tile_count == *best_tiles && p.id < *best_id)
                    {
                        *best_id = p.id;
                        *best_tiles = p.tile_count;
                    }
                })
                .or_insert((p.id, p.tile_count));
        }

        let mut map_control_team: Option<(u32, Team)> = None;
        let mut teams_with_land = 0;
        let mut last_team_with_land = None;

        for (&team, &tiles) in &team_tiles {
            if tiles == 0 {
                continue;
            }
            teams_with_land += 1;
            last_team_with_land = Some(team);
            if tiles >= win_threshold
                && map_control_team.is_none_or(|(best_tiles, best_team)| {
                    tiles > best_tiles || (tiles == best_tiles && team < best_team)
                })
            {
                map_control_team = Some((tiles, team));
            }
        }

        if let Some((_, team)) = map_control_team {
            if let Some(&(wid, _)) = best_player_on_team.get(&team) {
                self.end_game(wid, Some(team));
            }
        } else if teams_with_land == 1 && unaffiliated_with_land == 0 {
            if let Some(team) = last_team_with_land
                && let Some(&(wid, _)) = best_player_on_team.get(&team)
            {
                self.end_game(wid, Some(team));
            }
        } else if teams_with_land == 0
            && unaffiliated_with_land == 0
            && !self.state.players.is_empty()
        {
            self.state.phase = crate::game::GamePhase::GameOver;
        }
    }

    fn end_game(&mut self, winner_id: u16, winning_team: Option<crate::protocol::Team>) {
        // Personality celebration while the phase is still Playing (express_ai gates on it).
        self.ai_emote_victory(winner_id, winning_team);
        self.state.winner = Some(winner_id);
        self.state.winning_team = winning_team;
        self.state.phase = crate::game::GamePhase::GameOver;
        if let Some(winner) = self.state.player_mut(winner_id)
            && winner.has_spawned
        {
            winner.peak_territory_rank = Some(1);
        }
        self.state.events.push(crate::game::GameEvent::GameOver {
            winner_id,
            winning_team,
        });
    }

    fn update_match_telemetry(&mut self) {
        if self.state.config.tutorial {
            return;
        }
        self.playing_ticks = self.playing_ticks.saturating_add(1);
        for player in &mut self.state.players {
            if player.has_spawned && player.alive && player.tile_count > 0 && !player.disconnected {
                player.alive_ticks = player.alive_ticks.saturating_add(1);
            }
        }
        let tps =
            ((1000.0 / f64::from(self.state.config.tick_rate_ms.max(1.0))).round() as u32).max(1);
        let winner_declared = self.state.winner.is_some();
        let settling_complete = self.playing_ticks >= 10 * tps;
        if !winner_declared && (!settling_complete || self.playing_ticks % tps != 0) {
            return;
        }
        let alive_tiles: Vec<(u16, u32)> = self
            .state
            .players
            .iter()
            .filter(|p| p.has_spawned && p.alive && p.tile_count > 0)
            .map(|p| (p.id, p.tile_count))
            .collect();
        if alive_tiles.len() < 2 {
            return;
        }
        let Some(min_tiles) = alive_tiles.iter().map(|(_, t)| *t).min() else {
            return;
        };
        let Some(max_tiles) = alive_tiles.iter().map(|(_, t)| *t).max() else {
            return;
        };
        if max_tiles <= min_tiles {
            return;
        }
        let top_tie_count = alive_tiles.iter().filter(|(_, t)| *t == max_tiles).count();
        for player in &mut self.state.players {
            if !player.has_spawned || !player.alive || player.tile_count == 0 {
                continue;
            }
            let strictly_ahead = alive_tiles
                .iter()
                .filter(|(_, tc)| *tc > player.tile_count)
                .count() as u16;
            if strictly_ahead == 0 && top_tie_count > 1 && self.state.winner != Some(player.id) {
                continue;
            }
            let rank = 1_u16.saturating_add(strictly_ahead);
            player.peak_territory_rank = Some(
                player
                    .peak_territory_rank
                    .map_or(rank, |prev| prev.min(rank)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SowEngine;
    use crate::game::{GameEvent, GamePhase, GameState};
    use crate::game_config::{CampaignSupport, GameConfig};
    use crate::player::{Player, PlayerType};
    use crate::protocol::{GameplayIntent, StampedIntent, Team};
    use crate::water_components::WaterComponents;

    #[test]
    fn structure_capture_event_is_emitted_in_regular_matches() {
        let config = GameConfig::default();
        let mut state = GameState::new(1, 5, 5, config.clone());
        state.phase = GamePhase::Playing;
        state.register_player(Player::new_human(1, "Local".into(), [1.0; 3], &config));
        state.register_player(Player::new_human(2, "Enemy".into(), [0.0; 3], &config));
        state.map.set_owner_id(2, 2, 2);

        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine.buildings.push(crate::building::Building {
            id: 100,
            owner_id: 1,
            tile_idx: 12,
            kind: crate::game::BuildingKind::Farm,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });

        engine.sync_building_ownership();

        assert!(engine.state.events.iter().any(|event| matches!(
            event,
            GameEvent::StructureCaptured {
                building_id: 100,
                new_owner: 2,
                old_owner: 1,
                kind: crate::game::BuildingKind::Farm,
                tile_idx: 12,
                ..
            }
        )));
    }

    #[test]
    fn campaign_support_waits_for_defeat_and_contact_then_sends_half_each_interval() {
        let milestone = "The Iceni Despoilers";
        let config = GameConfig {
            tick_rate_ms: 1000.0,
            campaign_support: Some(CampaignSupport {
                after_defeated: milestone.to_string(),
                share_percent: 50,
            }),
            ..GameConfig::default()
        };
        let mut state = GameState::new(1, 5, 5, config.clone());
        state.phase = GamePhase::Playing;

        let mut human = Player::new_human(1, "Boudica".into(), [1.0; 3], &config);
        human.alliances.push(2);
        human.gold = 0.0;
        human.troops = 0.0;
        human.max_troops = 500.0;
        human.border_tiles.insert(6); // (1, 1), beside (0, 1)
        state.register_player(human);

        let mut ally = Player::new_human(2, "Snettisham".into(), [1.0; 3], &config);
        ally.player_type = PlayerType::Bot;
        ally.alliances.push(1);
        ally.gold = 500.0;
        ally.troops = 500.0;
        state.register_player(ally);

        let mut roman = Player::new_human(3, milestone.into(), [1.0; 3], &config);
        roman.team = Some(Team::BLUE);
        state.register_player(roman);

        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine
            .campaign_relations
            .insert(2, crate::protocol::CampaignRelation::Allied);
        engine.campaign_support_intervals.insert(2, 8);
        engine.state.tick = 1;
        engine.apply_campaign_support();
        assert!(
            !engine
                .state
                .events
                .iter()
                .any(|event| matches!(event, GameEvent::ResourceTransferred { .. }))
        );

        engine.state.player_mut(3).unwrap().alive = false;
        engine.apply_campaign_support();
        assert!(
            !engine
                .state
                .events
                .iter()
                .any(|event| matches!(event, GameEvent::ResourceTransferred { .. }))
        );

        engine.state.map.set_owner_id(0, 1, 2);
        engine.apply_campaign_support();
        assert_eq!(engine.state.player(1).unwrap().gold, 0.0);
        assert_eq!(engine.state.player(2).unwrap().gold, 500.0);

        engine.state.events.clear();
        engine.state.tick = 8;
        engine.apply_campaign_support();
        assert!(
            !engine
                .state
                .events
                .iter()
                .any(|event| matches!(event, GameEvent::ResourceTransferred { .. }))
        );

        engine.state.tick = 9;
        engine.apply_campaign_support();
        assert_eq!(engine.state.player(1).unwrap().gold, 250.0);
        assert_eq!(engine.state.player(1).unwrap().troops, 250.0);
        assert_eq!(engine.state.player(2).unwrap().gold, 250.0);
        assert_eq!(engine.state.player(2).unwrap().troops, 250.0);

        engine.state.events.clear();
        engine.state.tick = 16;
        engine.apply_campaign_support();
        assert!(
            !engine
                .state
                .events
                .iter()
                .any(|event| matches!(event, GameEvent::ResourceTransferred { .. }))
        );

        engine.state.tick = 17;
        engine.apply_campaign_support();
        assert_eq!(engine.state.player(1).unwrap().gold, 375.0);
        assert_eq!(engine.state.player(1).unwrap().troops, 375.0);
        assert_eq!(engine.state.player(2).unwrap().gold, 125.0);
        assert_eq!(engine.state.player(2).unwrap().troops, 125.0);
    }

    #[test]
    fn newly_allied_faction_sends_first_support_on_the_next_tick_then_waits_for_interval() {
        let milestone = "The Iceni Despoilers";
        let config = GameConfig {
            tick_rate_ms: 100.0,
            campaign_support: Some(CampaignSupport {
                after_defeated: milestone.to_string(),
                share_percent: 50,
            }),
            ..GameConfig::default()
        };
        let mut state = GameState::new(9, 5, 5, config.clone());
        state.phase = GamePhase::Playing;

        let mut human = Player::new_human(1, "Boudica".into(), [1.0; 3], &config);
        human.gold = 100.0;
        human.troops = 0.0;
        human.max_troops = 1000.0;
        human.border_tiles.insert(6); // (1, 1), adjacent to (0, 1)
        state.register_player(human);

        let mut ally = Player::new_human(2, "Snettisham".into(), [0.5; 3], &config);
        ally.player_type = PlayerType::Bot;
        ally.gold = 500.0;
        ally.troops = 500.0;
        state.register_player(ally);

        let mut roman = Player::new_human(3, milestone.into(), [0.0; 3], &config);
        roman.alive = false;
        state.register_player(roman);
        state.map.set_owner_id(0, 1, 2);

        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine
            .campaign_relations
            .insert(2, crate::protocol::CampaignRelation::Neutral);
        engine.campaign_support_intervals.insert(2, 8);
        engine.apply_intents(&[StampedIntent {
            player_id: 1,
            intent: GameplayIntent::ResolveCampaignDiplomacy {
                target_player: 2,
                relation: crate::protocol::CampaignRelation::Allied,
                gold_cost: 0.0,
            },
        }]);

        engine.state.tick = 1;
        engine.apply_campaign_support();
        assert_eq!(engine.state.player(1).unwrap().gold, 350.0);
        assert_eq!(engine.state.player(1).unwrap().troops, 250.0);
        assert_eq!(engine.state.player(2).unwrap().gold, 250.0);
        assert_eq!(engine.state.player(2).unwrap().troops, 250.0);
        assert!(engine.state.events.iter().any(|event| matches!(
            event,
            GameEvent::ResourceTransferred {
                sender_id: 2,
                receiver_id: 1,
                gold: 250.0,
                troops: 250.0
            }
        )));

        engine.state.tick = 2;
        engine.apply_campaign_support();
        assert_eq!(engine.state.player(1).unwrap().gold, 350.0);
        assert_eq!(engine.state.player(2).unwrap().gold, 250.0);
    }

    #[test]
    fn campaign_support_requires_each_allied_faction_to_be_contacted_directly() {
        let config = GameConfig {
            tick_rate_ms: 1000.0,
            campaign_support: Some(CampaignSupport {
                after_defeated: "Rome".into(),
                share_percent: 50,
            }),
            ..GameConfig::default()
        };
        let mut state = GameState::new(2, 6, 6, config.clone());
        state.phase = GamePhase::Playing;

        let mut human = Player::new_human(1, "Boudica".into(), [1.0; 3], &config);
        human.gold = 0.0;
        human.troops = 0.0;
        human.max_troops = 1000.0;
        human.alliances = vec![2, 3];
        human.border_tiles.insert(7); // (1, 1), beside faction 2 at (0, 1)
        state.register_player(human);

        for id in [2, 3] {
            let mut ally = Player::new_human(id, format!("Tribe {id}"), [0.5; 3], &config);
            ally.player_type = PlayerType::Bot;
            ally.gold = 200.0;
            ally.troops = 200.0;
            ally.alliances.push(1);
            state.register_player(ally);
        }

        let mut rome = Player::new_human(4, "Rome".into(), [0.0; 3], &config);
        rome.alive = false;
        state.register_player(rome);

        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine.state.map.set_owner_id(0, 1, 2);
        engine
            .campaign_relations
            .insert(2, crate::protocol::CampaignRelation::Allied);
        engine
            .campaign_relations
            .insert(3, crate::protocol::CampaignRelation::Allied);
        engine
            .campaign_alliance_groups
            .insert(2, "trinovantes".into());
        engine
            .campaign_alliance_groups
            .insert(3, "trinovantes".into());
        engine.campaign_support_intervals.insert(2, 5);
        engine.campaign_support_intervals.insert(3, 5);
        engine.state.tick = 1;
        engine.apply_campaign_support();
        engine.state.tick = 6;
        engine.apply_campaign_support();

        assert_eq!(engine.state.player(1).unwrap().gold, 100.0);
        assert_eq!(engine.state.player(1).unwrap().troops, 100.0);
        assert_eq!(engine.state.player(2).unwrap().gold, 100.0);
        assert_eq!(engine.state.player(3).unwrap().gold, 200.0);
        assert_eq!(
            engine
                .state
                .events
                .iter()
                .filter(|event| matches!(
                    event,
                    GameEvent::ResourceTransferred { receiver_id: 1, .. }
                ))
                .count(),
            1
        );
    }

    #[test]
    fn campaign_pact_forms_for_every_member_and_breaks_as_a_bloc() {
        let config = GameConfig::default();
        let mut state = GameState::new(3, 6, 6, config.clone());
        state.phase = GamePhase::Playing;
        state.register_player(Player::new_human(1, "Boudica".into(), [1.0; 3], &config));
        for id in [2, 3] {
            let mut ally = Player::new_human(id, format!("Tribe {id}"), [0.5; 3], &config);
            ally.player_type = PlayerType::Bot;
            state.register_player(ally);
        }
        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine
            .campaign_alliance_groups
            .insert(2, "trinovantes".into());
        engine
            .campaign_alliance_groups
            .insert(3, "trinovantes".into());
        engine.push_alliance_proposal(1, 2);
        engine.apply_intents(&[StampedIntent {
            player_id: 2,
            intent: GameplayIntent::AcceptAlliance { target_player: 1 },
        }]);
        assert!(engine.state.player(1).unwrap().alliances.contains(&2));
        assert!(engine.state.player(1).unwrap().alliances.contains(&3));
        assert!(engine.state.player(2).unwrap().alliances.contains(&1));
        assert!(engine.state.player(3).unwrap().alliances.contains(&1));

        engine.campaign_support_next_tick.insert(2, 100);
        engine.campaign_support_next_tick.insert(3, 100);
        engine.apply_intents(&[StampedIntent {
            player_id: 1,
            intent: GameplayIntent::BreakAlliance { target_player: 2 },
        }]);
        assert!(engine.state.player(1).unwrap().alliances.is_empty());
        assert!(engine.state.player(2).unwrap().alliances.is_empty());
        assert!(engine.state.player(3).unwrap().alliances.is_empty());
        assert!(!engine.campaign_support_next_tick.contains_key(&2));
        assert!(!engine.campaign_support_next_tick.contains_key(&3));
    }

    #[test]
    fn simultaneous_victory_candidates_have_a_stable_winner() {
        for mode in ["FFA", "Teams", "Coop"] {
            for reverse in [false, true] {
                let config = GameConfig {
                    game_mode: mode.into(),
                    map_control_win_percentage: 0.5,
                    ..Default::default()
                };
                let mut state = GameState::new(42, 10, 10, config);
                state.total_land_tiles = 100;
                for (id, team, tiles) in
                    [(1, Team::BLUE, 50), (3, Team::RED, 25), (2, Team::RED, 25)]
                {
                    let mut player =
                        Player::new_human(id, format!("P{id}"), [1.0; 3], &state.config);
                    player.team = Some(team);
                    player.tile_count = tiles;
                    player.alive = true;
                    player.has_spawned = true;
                    state.register_player(player);
                }
                if reverse {
                    state.players.reverse();
                }
                let mut engine = SowEngine::new(state, WaterComponents::default());
                engine.check_winner();
                assert_eq!(engine.state.winner, Some(if mode == "FFA" { 1 } else { 2 }));
                assert_eq!(
                    engine.state.winning_team,
                    (mode != "FFA").then_some(Team::RED)
                );
            }
        }
    }

    #[test]
    fn territory_victory_requires_at_least_75_percent_across_match_modes() {
        assert_eq!(GameConfig::default().map_control_win_percentage, 0.75);

        for (mode, ranked_1v1) in [
            ("FFA", false),
            ("Teams", false),
            ("Coop", false),
            ("FFA", true),
        ] {
            for (leading_tiles, expected_winner) in [(74, None), (75, Some(1))] {
                let config = GameConfig {
                    game_mode: mode.into(),
                    ranked_1v1,
                    map_control_win_percentage: 0.75,
                    ..Default::default()
                };
                let mut state = GameState::new(42, 10, 10, config.clone());
                state.total_land_tiles = 99;

                if mode == "Teams" || crate::game_config::is_coop_game_mode(mode) {
                    for (id, team, tiles) in [
                        (1, Team::RED, 40),
                        (3, Team::RED, leading_tiles - 40),
                        (2, Team::BLUE, 99 - leading_tiles),
                    ] {
                        let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &config);
                        player.team = Some(team);
                        player.tile_count = tiles;
                        player.alive = true;
                        player.has_spawned = true;
                        state.register_player(player);
                    }
                } else {
                    for (id, tiles) in [(1, leading_tiles), (2, 99 - leading_tiles)] {
                        let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &config);
                        player.tile_count = tiles;
                        player.alive = true;
                        player.has_spawned = true;
                        state.register_player(player);
                    }
                }

                let mut engine = SowEngine::new(state, WaterComponents::default());
                engine.check_winner();
                assert_eq!(
                    engine.state.winner, expected_winner,
                    "mode={mode}, ranked={ranked_1v1}, land={leading_tiles}"
                );
                if mode == "Teams" || crate::game_config::is_coop_game_mode(mode) {
                    assert_eq!(
                        engine.state.winning_team,
                        expected_winner.map(|_| Team::RED)
                    );
                }
            }
        }
    }

    #[test]
    fn ranked_duel_ends_when_a_contender_is_eliminated_even_with_tribes_alive() {
        let config = GameConfig {
            ranked_1v1: true,
            ..Default::default()
        };
        let mut state = GameState::new(42, 10, 10, config.clone());
        state.total_land_tiles = 100;
        for (id, tiles, kind) in [
            (1, 10, PlayerType::Human),
            (2, 0, PlayerType::Human),
            (3, 10, PlayerType::Bot),
        ] {
            let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &config);
            player.player_type = kind;
            player.tile_count = tiles;
            player.alive = tiles > 0;
            player.has_spawned = true;
            state.register_player(player);
        }
        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine.check_winner();
        assert_eq!(engine.state.winner, Some(1));
        assert_eq!(engine.state.phase, GamePhase::GameOver);
    }

    #[test]
    fn ranked_duel_awards_win_to_living_player_without_territory_after_forfeit() {
        let config = GameConfig {
            ranked_1v1: true,
            ..Default::default()
        };
        let mut state = GameState::new(42, 10, 10, config.clone());
        state.total_land_tiles = 100;
        for (id, alive) in [(1, false), (2, true)] {
            let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &config);
            player.alive = alive;
            player.has_spawned = true;
            state.register_player(player);
        }
        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine.tick();
        assert_eq!(engine.state.winner, Some(2));
        assert_eq!(engine.state.phase, GamePhase::GameOver);
    }

    #[test]
    fn tutorial_skips_automatic_victory_without_changing_normal_games() {
        for game_mode in ["FFA", "Teams", "Coop"] {
            // Map-control victory with an opponent, then last player/team below the threshold.
            for (red_tiles, blue_tiles) in [(70, 10), (10, 0)] {
                for tutorial in [false, true] {
                    let config = GameConfig {
                        game_mode: game_mode.into(),
                        tutorial,
                        random_spawn: true,
                        map_control_win_percentage: 0.60,
                        ..Default::default()
                    };
                    let mut state = GameState::new(42, 10, 10, config);
                    state.total_land_tiles = 100;
                    for (id, team, tiles) in
                        [(1, Team::RED, red_tiles), (2, Team::BLUE, blue_tiles)]
                    {
                        let mut player =
                            Player::new_human(id, format!("P{id}"), [1.0; 3], &state.config);
                        player.team = Some(team);
                        player.tile_count = tiles;
                        player.alive = tiles > 0;
                        player.has_spawned = true;
                        state.register_player(player);
                    }
                    let mut engine = SowEngine::new(state, WaterComponents::default());
                    engine.check_winner();

                    assert_eq!(
                        engine.state.phase,
                        if tutorial {
                            GamePhase::Playing
                        } else {
                            GamePhase::GameOver
                        },
                        "{game_mode}, tutorial={tutorial}, tiles={red_tiles}/{blue_tiles}"
                    );
                    assert_eq!(engine.state.winner, (!tutorial).then_some(1));
                    assert_eq!(
                        engine.state.winning_team,
                        (!tutorial && game_mode != "FFA").then_some(Team::RED)
                    );
                    assert_eq!(
                        engine
                            .state
                            .events
                            .iter()
                            .any(|event| matches!(event, GameEvent::GameOver { .. })),
                        !tutorial
                    );
                }
            }
        }
    }

    #[test]
    fn match_telemetry_tracks_alive_ticks_peak_rank_with_settling_guard_and_structures() {
        let config = GameConfig {
            game_mode: "FFA".into(),
            tick_rate_ms: 100.0,
            random_spawn: true,
            ..Default::default()
        };
        let mut state = GameState::new(7, 32, 32, config.clone());
        state.phase = GamePhase::Playing;
        state.total_land_tiles = 1000;

        for (id, tiles) in [(1, 30), (2, 30), (3, 10)] {
            let mut p = Player::new_human(id, format!("P{id}"), [1.0; 3], &config);
            p.has_spawned = true;
            p.alive = true;
            p.tile_count = tiles;
            state.register_player(p);
        }
        let mut engine = SowEngine::new(state, WaterComponents::default());

        // Settling period (first 99 ticks < 10s @ 100ms): no peak rank recorded even with spread.
        for _ in 0..99 {
            engine.update_match_telemetry();
        }
        assert_eq!(engine.state.player(1).unwrap().alive_ticks, 99);
        assert_eq!(engine.state.player(1).unwrap().peak_territory_rank, None);

        // At tick 100 (10.0s): P1 and P2 are tied at top (30 tiles each), P3 is rank 3 (10 tiles).
        // Solo-#1 guard blocks awarding rank 1 on a top tie; P3 gets rank 3.
        engine.update_match_telemetry();
        assert_eq!(engine.playing_ticks, 100);
        assert_eq!(engine.state.player(1).unwrap().peak_territory_rank, None);
        assert_eq!(engine.state.player(2).unwrap().peak_territory_rank, None);
        assert_eq!(engine.state.player(3).unwrap().peak_territory_rank, Some(3));

        // Break the tie cleanly for P1 -> next 1s sample (tick 110) records peak #1 for P1 and #2 for P2.
        engine.state.player_mut(1).unwrap().tile_count = 45;
        engine.state.player_mut(2).unwrap().disconnected = true;
        for _ in 0..10 {
            engine.update_match_telemetry();
        }
        assert_eq!(engine.state.player(1).unwrap().peak_territory_rank, Some(1));
        assert_eq!(engine.state.player(2).unwrap().peak_territory_rank, Some(2));
        // P2 was disconnected for those 10 ticks, so alive_ticks stayed at 100.
        assert_eq!(engine.state.player(1).unwrap().alive_ticks, 110);
        assert_eq!(engine.state.player(2).unwrap().alive_ticks, 100);
    }

    #[test]
    fn conquest_blitz_tutorial_rules_apply_supercharger_and_cascades() {
        use crate::game_config::ScriptedSpawn;
        use crate::player::{Leader, PlayerType};
        use crate::protocol::{CampaignRelation, PlayerInfo, Team};

        let mut cfg = GameConfig::default();
        cfg.map_width = 24;
        cfg.map_height = 24;
        cfg.tutorial = true;
        cfg.campaign_streak_tier = 3;
        cfg.campaign_revive_boost = true;
        cfg.starting_troops = 1000.0;
        cfg.starting_gold = 100.0;
        cfg.scripted_spawns = vec![ScriptedSpawn {
            name: "Pinata".into(),
            x: 16,
            y: 12,
            color: [0.85, 0.33, 0.31],
            team: Some(Team::RED),
            leader: Leader::of("ragnar"),
            troops: Some(400.0),
            iq: Some(60),
            campaign_avatar: None,
            campaign_support_interval_seconds: None,
            campaign_gold_loot_bonus: Some(50),
            campaign_gold_loot_override: None,
            campaign_alliance_group: None,
            campaign_relation: Some(CampaignRelation::Enemy),
            campaign_faction_id: Some("pinata".into()),
            campaign_can_request_alliance: Some(false),
            campaign_can_attack_player: Some(false),
            campaign_assault_force: false,
            campaign_hold_structures_until_contact: false,
            campaign_answers_requests: false,
            player_type: None,
            campaign_troop_loot_bonus: Some(900),
            prebuilt_buildings: vec![(crate::game::BuildingKind::MilitaryCamp, 1)],
        }];
        cfg.player_spawn = Some((8, 12));
        let engine = crate::engine::initialize_match_engine_with_water(
            cfg,
            42,
            &[],
            vec![PlayerInfo {
                id: 1,
                name: "Human".into(),
                player_type: PlayerType::Human,
                color: [0.94, 0.55, 0.16],
                team: None,
                spawn_x: 8,
                spawn_y: 12,
                leader: Leader::of("caesar"),
                skin_style: 0,
                is_ai_controlled: false,
            }],
            vec![],
            None,
            vec![],
            24 * 24,
            None,
        );
        let me = engine.state.player(1).expect("human spawned");
        // Tier 3 (+35%) * revive (+50%) => 1000 * 1.35 * 1.5 = 2025 troops
        assert_eq!(me.troops, 2025.0);
        // Tier 3 (+250) + revive (+150) + base 100 = 500 gold
        assert_eq!(me.gold, 500.0);
        assert!(
            engine
                .buildings
                .iter()
                .any(|b| b.owner_id == 1 && b.kind == crate::game::BuildingKind::City)
        );
        assert!(
            engine
                .buildings
                .iter()
                .any(|b| b.owner_id == 1 && b.kind == crate::game::BuildingKind::Tower)
        );
        assert!(
            engine
                .buildings
                .iter()
                .any(|b| b.owner_id == 2 && b.kind == crate::game::BuildingKind::MilitaryCamp)
        );
    }
}
