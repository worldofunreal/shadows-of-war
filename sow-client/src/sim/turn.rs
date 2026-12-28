use crate::app::{InputState, SowApp, TutorialObservation, UiState};
use sow_core::engine::SowEngine;
use sow_core::game::GameEvent;
use sow_core::protocol::Turn;

fn apply_intents_with_local_feedback(
    mut manual: Option<&mut TutorialObservation>,
    engine: &mut SowEngine,
    ui: &mut UiState,
    input: &InputState,
    intents: &[sow_core::protocol::StampedIntent],
    my_id: u16,
) -> f64 {
    let map_w = engine.state.map.width.max(1);
    let sim_ms = engine.state.tick as f64 * f64::from(engine.state.config.tick_rate_ms);
    let tick_secs = engine.state.config.tick_rate_ms as f32 / 1000.0;
    let mut turn_time = None;
    let mut expanded = 0;
    let mut attacked = 0;
    let mut expand_tile = None;
    let previous_emote_event = engine
        .state
        .player(my_id)
        .and_then(|player| player.active_emote.map(|emote| emote.event_id));
    let campaign_resource_request = manual
        .as_ref()
        .and_then(|observation| observation.campaign_resource_request);
    let accepted_resource_targets: std::collections::HashSet<u16> = intents
        .iter()
        .filter(|order| order.player_id == my_id)
        .filter_map(|order| match &order.intent {
            sow_core::protocol::GameplayIntent::AcceptResourceRequest { target_player }
                if campaign_resource_request.is_some_and(|(proposer, target, created_tick)| {
                    proposer == *target_player
                        && target == my_id
                        && engine.resource_requests_proposed.iter().any(|request| {
                            request.proposer == proposer
                                && request.target == target
                                && request.created_tick == created_tick
                                && !request.is_trade()
                        })
                }) =>
            {
                Some(target_player)
            }
            _ => None,
        })
        .map(|target_player| *target_player)
        .collect();
    let rejected_resource_targets: std::collections::HashSet<u16> = intents
        .iter()
        .filter(|order| order.player_id == my_id)
        .filter_map(|order| match &order.intent {
            sow_core::protocol::GameplayIntent::RejectResourceRequest { target_player }
                if campaign_resource_request.is_some_and(|(proposer, target, created_tick)| {
                    proposer == *target_player
                        && target == my_id
                        && engine.resource_requests_proposed.iter().any(|request| {
                            request.proposer == proposer
                                && request.target == target
                                && request.created_tick == created_tick
                                && !request.is_trade()
                        })
                }) =>
            {
                Some(target_player)
            }
            _ => None,
        })
        .map(|target_player| *target_player)
        .collect();
    let spent = engine.apply_intents_with_troop_feedback(intents, Some(my_id), |attack| {
        if attack.target_owner == 0 {
            expanded += 1;
            expand_tile = attack.target_tile.or(expand_tile);
        } else {
            attacked += 1;
            // Joining a running attack is still a deliberate order against that owner.
            if let Some(obs) = manual.as_deref_mut() {
                *obs.manual_attacks_by_owner
                    .entry(attack.target_owner)
                    .or_default() += 1;
                obs.last_attack_owner = Some(attack.target_owner);
            }
        }
        let world = if let Some(tile) = attack.target_tile {
            [(tile % map_w) as f32 + 0.5, (tile / map_w) as f32 + 0.5]
        } else {
            input.screen_to_world([input.last_mouse_x as f32, input.last_mouse_y as f32])
        };
        let now = *turn_time.get_or_insert_with(web_time::Instant::now);
        ui.blast_scene
            .resolve_attack(attack.target_owner, attack.origin_world, tick_secs, now);
        ui.confirm_troop_order(attack, world, now, sim_ms);
    });
    if ui.blast_scene.has_active()
        && matches!(
            engine.state.phase,
            sow_core::game::GamePhase::Spawning { .. }
        )
        && let Some(tap) = intents.iter().rev().find_map(|order| match order.intent {
            sow_core::protocol::GameplayIntent::Spawn { x, y } if order.player_id == my_id => {
                Some([x, y])
            }
            _ => None,
        })
        && let Some(home) = engine.state.player(my_id).and_then(|p| p.home)
    {
        ui.blast_scene
            .resolve_deploy(tap, home, web_time::Instant::now());
    }
    if let Some(manual) = manual {
        manual.manual_expansions += expanded;
        manual.manual_attacks += attacked;
        if expand_tile.is_some() {
            manual.last_expand_tile = expand_tile;
        }
        for order in intents.iter().filter(|order| order.player_id == my_id) {
            use sow_core::protocol::GameplayIntent;
            match &order.intent {
                GameplayIntent::BuildStructure { kind, target_tile } => {
                    if engine.state.events.iter().any(|event| {
                        matches!(event,
                            GameEvent::StructureSpawned { owner_id, kind: built, tile_idx, .. }
                                if *owner_id == my_id && built == kind && tile_idx == target_tile
                        )
                    }) {
                        manual.manual_builds += 1;
                    }
                }
                GameplayIntent::LaunchFleet { .. } => {
                    if engine.fleets.iter().any(|fleet| {
                        fleet.owner_id == my_id
                            && fleet.unit_type == sow_core::game::UnitType::TransportShip
                            && !manual.seen_fleets.contains(&fleet.id)
                    }) {
                        manual.manual_transports += 1;
                    }
                }
                GameplayIntent::LaunchNuke { .. } => {
                    for projectile in engine.projectiles.iter().filter(|p| {
                        p.owner_id == my_id && p.active && !manual.seen_nukes.contains(&p.id)
                    }) {
                        let kind = match projectile.kind {
                            sow_core::game::ProjectileKind::Nuke { level: 1 } => "AtomBomb",
                            sow_core::game::ProjectileKind::Nuke { level: 2 } => "HydrogenBomb",
                            sow_core::game::ProjectileKind::Nuke { level: 3 } => "MIRV",
                            _ => continue,
                        };
                        manual.manual_nukes.insert(kind.to_string());
                    }
                }
                GameplayIntent::ExpressEmote { .. } => {
                    if let Some(emote) = engine
                        .state
                        .player(my_id)
                        .and_then(|player| player.active_emote)
                        .filter(|emote| {
                            !emote.scripted && Some(emote.event_id) != previous_emote_event
                        })
                    {
                        let count = manual
                            .manual_emotes_by_kind
                            .entry(emote.kind.id().to_string())
                            .or_default();
                        *count = count.saturating_add(1);
                    }
                }
                GameplayIntent::AcceptResourceRequest { target_player }
                    if accepted_resource_targets.contains(target_player)
                        && (engine.state.events.iter().any(|event| {
                            matches!(event,
                                GameEvent::ResourceTransferred { sender_id, receiver_id, .. }
                                    if *sender_id == my_id && receiver_id == target_player
                            )
                        }) || !engine.resource_requests_proposed.iter().any(|request| {
                            request.proposer == *target_player
                                && request.target == my_id
                                && !request.is_trade()
                        })) =>
                {
                    if let Some(faction_id) = engine.campaign_faction_ids.get(target_player) {
                        manual
                            .resource_requests_accepted_faction_ids
                            .insert(faction_id.clone());
                        manual.campaign_resource_request = None;
                    }
                }
                GameplayIntent::RejectResourceRequest { target_player }
                    if rejected_resource_targets.contains(target_player)
                        && engine.state.events.iter().any(|event| {
                            matches!(event,
                                GameEvent::ResourceRequestRejected { rejector_id, requester_id }
                                    if *rejector_id == my_id && requester_id == target_player
                            )
                        }) =>
                {
                    if let Some(faction_id) = engine.campaign_faction_ids.get(target_player) {
                        manual
                            .resource_requests_rejected_faction_ids
                            .insert(faction_id.clone());
                        manual.campaign_resource_request = None;
                    }
                }
                GameplayIntent::BreakAlliance { target_player }
                    if engine
                        .state
                        .player(my_id)
                        .is_some_and(|player| !player.alliances.contains(target_player)) =>
                {
                    if let Some(faction_id) = engine.campaign_faction_ids.get(target_player) {
                        manual
                            .alliances_broken_faction_ids
                            .insert(faction_id.clone());
                    }
                }
                _ => {}
            }
        }
    }
    spent
}

fn building_confirmation_result(
    placement: Option<crate::ui::hud::state::BuildingPlacement>,
    my_id: u16,
    intents: &[sow_core::protocol::StampedIntent],
    events: &[GameEvent],
) -> Option<bool> {
    let placement = placement?;
    intents.iter().any(|stamped| stamped.player_id == my_id && matches!(
        stamped.intent, sow_core::protocol::GameplayIntent::BuildStructure { kind, target_tile }
            if kind == placement.kind && target_tile == placement.tile_idx
    )).then(|| events.iter().any(|event| matches!(event,
        GameEvent::StructureSpawned { owner_id, kind, tile_idx, .. }
            if *owner_id == my_id && *kind == placement.kind && *tile_idx == placement.tile_idx
    )))
}

fn take_alliance_request_lifecycle_events(events: &mut Vec<GameEvent>) -> Vec<GameEvent> {
    let mut lifecycle_events = Vec::new();
    events.retain(|event| {
        if matches!(event, GameEvent::AllianceRequestLifecycle { .. }) {
            lifecycle_events.push(event.clone());
            false
        } else {
            true
        }
    });
    lifecycle_events
}

fn take_ability_events(events: &mut Vec<GameEvent>) -> Vec<GameEvent> {
    let mut ability_events = Vec::new();
    events.retain(|event| {
        if matches!(event, GameEvent::AbilityTriggered { .. }) {
            ability_events.push(event.clone());
            false
        } else {
            true
        }
    });
    ability_events
}

fn take_resource_transfer_events(events: &mut Vec<GameEvent>) -> Vec<GameEvent> {
    let mut transfer_events = Vec::new();
    events.retain(|event| {
        if matches!(
            event,
            GameEvent::ResourceRequestSubmitted { .. }
                | GameEvent::ResourceTransferred { .. }
                | GameEvent::ResourceTransferRejected { .. }
        ) {
            transfer_events.push(event.clone());
            false
        } else {
            true
        }
    });
    transfer_events
}

// Scripted roles include tribes and cover only a few of the heroes in an FFA.
fn tutorial_nuke_rival(me: &sow_core::player::Player, other: &sow_core::player::Player) -> bool {
    other.id != me.id
        && other.player_type == sow_core::player::PlayerType::Nation
        && other.alive
        && other.tile_count > 0
        && !me.alliances.contains(&other.id)
        && !other.alliances.contains(&me.id)
        && !(me.team.is_some() && me.team == other.team)
}

fn tutorial_nuke_target_player_id(engine: &SowEngine, my_id: u16) -> Option<u16> {
    let me = engine.state.player(my_id)?;
    let map = &engine.state.map;
    if map.width == 0 || map.height == 0 {
        return None;
    }

    let home = me.home.unwrap_or_else(|| {
        if me.tile_count == 0 {
            (0, 0)
        } else {
            (
                (me.sum_x / u64::from(me.tile_count)) as u32,
                (me.sum_y / u64::from(me.tile_count)) as u32,
            )
        }
    });
    let mut bordering = std::collections::HashSet::new();
    for tile in me.border_tiles.ones() {
        if tile >= map.width.saturating_mul(map.height) {
            continue;
        }
        let (x, y) = (tile % map.width, tile / map.width);
        if map.owner_id(x, y) != my_id || !map.terrain[tile as usize].is_land() {
            continue;
        }
        map.for_each_neighbor(x, y, |nx, ny| {
            let neighbor_tile = map.ref_id(nx, ny);
            let owner = map.owner_id(nx, ny);
            if owner != 0 && owner != my_id && map.terrain[neighbor_tile].is_land() {
                bordering.insert(owner);
            }
        });
    }

    let centroid_distance = |player: &sow_core::player::Player| {
        let count = u64::from(player.tile_count.max(1));
        let x = (player.sum_x / count) as i64;
        let y = (player.sum_y / count) as i64;
        let dx = x - i64::from(home.0);
        let dy = y - i64::from(home.1);
        (dx * dx + dy * dy) as u64
    };
    // Prefer territory on the border, distance from home across water.
    let priority = |player: &sow_core::player::Player| {
        let remote = !bordering.contains(&player.id);
        let distance = centroid_distance(player);
        let size = u64::from(u32::MAX - player.tile_count);
        if remote {
            (true, distance, size)
        } else {
            (false, size, distance)
        }
    };
    engine
        .state
        .players
        .iter()
        .filter(|player| tutorial_nuke_rival(me, player))
        .min_by(|a, b| {
            priority(a)
                .cmp(&priority(b))
                .then_with(|| b.troops.total_cmp(&a.troops))
                .then_with(|| a.id.cmp(&b.id))
        })
        .map(|player| player.id)
}

/// Land on the open sea. A lake shore has nowhere to land and no fleet to fight.
pub(crate) fn is_sea_shore(map: &sow_core::map::GameMap, x: u32, y: u32) -> bool {
    let mut sea = false;
    if sow_core::building::is_shore_land_tile(map, x, y) {
        map.for_each_neighbor(x, y, |nx, ny| {
            let tile = map.terrain[map.ref_id(nx, ny)];
            sea |= tile.is_water() && tile.is_ocean();
        });
    }
    sea
}

impl TutorialObservation {
    pub(crate) fn select_tutorial_nuke_target(&mut self, engine: &SowEngine, my_id: u16) {
        self.nuke_target_player_id = tutorial_nuke_target_player_id(engine, my_id);
    }

    pub(crate) fn observe_sim(&mut self, engine: &SowEngine, my_id: u16) {
        if my_id == 0 {
            return;
        }
        if self.guide_focus == "strike_neighbor" {
            let target_is_live = self
                .nuke_target_player_id
                .and_then(|id| engine.state.player(id))
                .zip(engine.state.player(my_id))
                .is_some_and(|(target, me)| tutorial_nuke_rival(me, target));
            if !target_is_live {
                self.select_tutorial_nuke_target(engine, my_id);
            }
        } else {
            self.nuke_target_player_id = None;
        }
        self.pre_defeat_faction_ids.clear();
        if let Some(faction_id) = engine.campaign_pre_defeat_faction_id() {
            self.pre_defeat_faction_ids.insert(faction_id.to_owned());
        }
        for attack in &engine.attacks {
            if attack.target_owner == my_id
                && let Some(faction_id) = engine.campaign_faction_ids.get(&attack.owner_id)
                && !self.incoming_attack_faction_ids.contains(faction_id)
            {
                self.incoming_attack_faction_ids.insert(faction_id.clone());
            }
            if attack.owner_id == my_id
                && self.seen_attacks.insert(attack.id)
                && let Some(target) = engine.state.player(attack.target_owner)
                && let Some(faction_id) = engine.campaign_faction_ids.get(&target.id)
            {
                let count = self
                    .attacks_by_faction_id
                    .entry(faction_id.clone())
                    .or_default();
                *count = count.saturating_add(1);
            }
        }
        for fleet in engine.fleets.iter().filter(|fleet| fleet.owner_id == my_id) {
            if !self.seen_fleets.insert(fleet.id) {
                continue;
            }
            let kind = match fleet.unit_type {
                sow_core::game::UnitType::TransportShip => "TransportShip",
                sow_core::game::UnitType::TradeShip => "TradeShip",
                sow_core::game::UnitType::Warship => "Warship",
            };
            let count = self
                .seen_fleets_by_type
                .entry(kind.to_string())
                .or_default();
            *count = count.saturating_add(1);
            if fleet.unit_type == sow_core::game::UnitType::TransportShip {
                self.boat_origin = Some(fleet.src_tile);
                self.boat_sunk = None;
            }
            if fleet.unit_type == sow_core::game::UnitType::TransportShip
                && fleet.target_owner != 0
                && fleet.target_owner != my_id
            {
                // The crossing lesson keeps pointing at whoever the boats sail at.
                self.boat_target = Some(fleet.target_owner);
            }
            if fleet.unit_type == sow_core::game::UnitType::TransportShip
                && let Some(target) = engine.state.player(fleet.target_owner)
                && let Some(faction_id) = engine.campaign_faction_ids.get(&target.id)
            {
                let count = self
                    .seen_transport_fleets_by_faction_id
                    .entry(faction_id.clone())
                    .or_default();
                *count = count.saturating_add(1);
            }
        }
        // Only the top two matter, so one pass instead of sorting every player each tick.
        // `behind(a, b)`: `a` ranks after `b` (more tiles, then more troops, then lower id lead).
        let behind = |a: &&sow_core::player::Player, b: &&sow_core::player::Player| {
            b.tile_count
                .cmp(&a.tile_count)
                .then_with(|| b.troops.total_cmp(&a.troops))
                .then_with(|| a.id.cmp(&b.id))
                .is_gt()
        };
        let mut top: [Option<&sow_core::player::Player>; 2] = [None, None];
        for player in engine.state.players.iter().filter(|player| player.alive) {
            if top[0].is_none_or(|first| behind(&first, &player)) {
                top = [Some(player), top[0]];
            } else if top[1].is_none_or(|second| behind(&second, &player)) {
                top[1] = Some(player);
            }
        }
        let rank_target = top[1]
            .filter(|player| player.id != my_id)
            .or_else(|| top[0].filter(|player| player.id != my_id))
            .map(|player| player.id);
        self.rank_target_player_id = rank_target;
        for projectile in engine.projectiles.iter().filter(|projectile| {
            projectile.owner_id == my_id
                && projectile.active
                && matches!(projectile.kind, sow_core::game::ProjectileKind::Nuke { .. })
        }) {
            if !self.seen_nukes.insert(projectile.id) {
                continue;
            }
            let kind = match projectile.kind {
                sow_core::game::ProjectileKind::Nuke { level: 1 } => "AtomBomb",
                sow_core::game::ProjectileKind::Nuke { level: 2 } => "HydrogenBomb",
                sow_core::game::ProjectileKind::Nuke { level: 3 } => "MIRV",
                _ => continue,
            };
            let launched = self.seen_nukes_by_kind.entry(kind.to_string()).or_default();
            *launched = launched.saturating_add(1);
        }
        // One pass over all buildings per tick: the player's own, plus bound factions' levels.
        self.owned_structures.clear();
        self.owned_structure_kinds.clear();
        let mut queued_warships = 0u64;
        let mut nukes_armed_now = 0u64;
        let mut nukes_queued_now = 0u64;
        let mut levels = [0u64; 9];
        for building in &engine.buildings {
            let level = u64::from(building.active_level());
            let (plural, singular) = match building.kind {
                sow_core::game::BuildingKind::City => ("cities", "city"),
                sow_core::game::BuildingKind::Tower => ("towers", "tower"),
                sow_core::game::BuildingKind::TradingPost => ("trading_posts", "trading_post"),
                sow_core::game::BuildingKind::Port => ("ports", "port"),
                sow_core::game::BuildingKind::MilitaryCamp => ("military_camps", "military_camp"),
                sow_core::game::BuildingKind::Farm => ("farms", "farm"),
                sow_core::game::BuildingKind::Factory => ("factories", "factory"),
                sow_core::game::BuildingKind::SAM => ("sams", "sam"),
                sow_core::game::BuildingKind::MissileSilo => ("missile_silos", "missile_silo"),
            };
            if building.owner_id != my_id {
                if let Some(faction_id) = engine.campaign_faction_ids.get(&building.owner_id) {
                    let faction = match self.faction_structure_levels.get_mut(faction_id) {
                        Some(faction) => faction,
                        None => self
                            .faction_structure_levels
                            .entry(faction_id.clone())
                            .or_default(),
                    };
                    match faction.get_mut(singular) {
                        Some(current) => *current = (*current).max(level),
                        None => {
                            faction.insert(singular.to_string(), level);
                        }
                    }
                }
                continue;
            }
            self.owned_structures.insert(building.id);
            self.owned_structure_kinds
                .insert(building.id, building.kind);
            // Campaign build objectives mean "placement accepted", not
            // "construction completed". The authoritative snapshot contains
            // the new building (including level-0 construction) as soon as the
            // server accepts the intent.
            if self.seen_structures.insert(building.id) {
                self.seen_buildings_by_kind
                    .entry(plural.to_string())
                    .or_default()
                    .insert(building.id);
                if building.kind == sow_core::game::BuildingKind::City {
                    self.seen_cities.insert(building.id);
                }
            }
            if let Some(slot) = sow_core::game::BuildingKind::ALL
                .iter()
                .position(|kind| *kind == building.kind)
            {
                levels[slot] = levels[slot].max(level);
            }
            if let Some(production) = engine.building_productions.get(&building.id) {
                // Ports queue warships in `warship_queue`, so a click counts once queued.
                queued_warships += production.warship_queue_len() as u64;
                nukes_armed_now += u64::from(production.nuke_ready);
                nukes_queued_now += u64::from(
                    production
                        .arsenal_build
                        .is_some_and(|build| build.kind == sow_core::game::CityArsenalKind::Nuke),
                );
            }
        }
        let warships_total = queued_warships.saturating_add(
            self.seen_fleets_by_type
                .get("Warship")
                .copied()
                .unwrap_or(0),
        );
        self.warship_queues_started = self.warship_queues_started.max(warships_total);
        self.nukes_armed = self.nukes_armed.max(nukes_armed_now);
        self.nuke_queues_started = self.nuke_queues_started.max(
            nukes_queued_now
                .saturating_add(nukes_armed_now)
                .saturating_add(self.seen_nukes.len() as u64),
        );
        for (kind, level) in sow_core::game::BuildingKind::ALL.iter().zip(levels) {
            let key = match kind {
                sow_core::game::BuildingKind::City => "city",
                sow_core::game::BuildingKind::MilitaryCamp => "military_camp",
                sow_core::game::BuildingKind::Farm => "farm",
                sow_core::game::BuildingKind::Factory => "factory",
                sow_core::game::BuildingKind::TradingPost => "trading_post",
                sow_core::game::BuildingKind::Tower => "tower",
                sow_core::game::BuildingKind::Port => "port",
                sow_core::game::BuildingKind::SAM => "sam",
                sow_core::game::BuildingKind::MissileSilo => "missile_silo",
            };
            match self.structure_levels.get_mut(key) {
                Some(current) => *current = (*current).max(level),
                None => {
                    self.structure_levels.insert(key.to_string(), level);
                }
            }
            match kind {
                sow_core::game::BuildingKind::City => {
                    self.city_levels = self.city_levels.max(level)
                }
                sow_core::game::BuildingKind::Port => {
                    self.port_levels = self.port_levels.max(level)
                }
                _ => {}
            }
        }
        let Some(me) = engine.state.player(my_id) else {
            return;
        };
        for ally_id in &me.alliances {
            if self.seen_alliances.insert(*ally_id) && self.alliances_initialized {
                self.alliances_formed = self.alliances_formed.saturating_add(1);
            }
            if let Some(ally) = engine.state.player(*ally_id) {
                if let Some(faction_id) = engine.campaign_faction_ids.get(&ally.id) {
                    self.seen_alliance_faction_ids.insert(faction_id.clone());
                }
            }
        }
        self.alliances_initialized = true;
        if me.has_spawned {
            if let Some(previous) = self.previous_tiles.replace(me.tile_count) {
                self.tiles_gained = self
                    .tiles_gained
                    .saturating_add(u64::from(me.tile_count.saturating_sub(previous)));
            }
        }
        let map = &engine.state.map;
        if !me.alive || map.width == 0 {
            return;
        }
        self.has_shore = false;
        self.free_land = false;
        for tile in me.border_tiles.ones() {
            let (x, y) = (tile % map.width, tile / map.width);
            if y >= map.height
                || map.owner_id(x, y) != my_id
                || !map.terrain[tile as usize].is_land()
            {
                continue;
            }
            self.has_shore |= is_sea_shore(map, x, y);
            // Match the simulation's land adjacency, including diagonal neighbors.
            map.for_each_neighbor(x, y, |nx, ny| {
                let owner = map.owner_id(nx, ny);
                if owner == 0 && map.terrain[map.ref_id(nx, ny)].is_land() {
                    self.free_land = true;
                }
                if owner != 0
                    && owner != my_id
                    && map.terrain[map.ref_id(nx, ny)].is_land()
                    && let Some(other) = engine.state.player(owner)
                    && other.alive
                    && self.seen_contacts.insert(owner)
                {
                    if let Some(faction_id) = engine.campaign_faction_ids.get(&other.id) {
                        self.seen_contact_faction_ids.insert(faction_id.clone());
                    }
                }
            });
        }
    }

    pub(crate) fn observe_events(&mut self, engine: &SowEngine, my_id: u16) {
        for event in &engine.state.events {
            if matches!(event, GameEvent::TransportShipLanded { owner_id, .. } if *owner_id == my_id)
            {
                self.transport_landings = self.transport_landings.saturating_add(1);
                self.boat_sunk = None;
            }
            if let GameEvent::NavalImpact {
                target_owner,
                target_type: sow_core::game::UnitType::TransportShip,
                tile,
                sunk,
                captured,
                ..
            } = event
                && *target_owner == my_id
                && (*sunk || *captured)
            {
                self.boat_sunk = Some((self.boat_origin.unwrap_or(*tile), *tile));
            }
            // A rejected resource request is recorded from the event itself, whoever answered:
            // the player turning down an ally's ask or an ally turning down the player's.
            if let GameEvent::ResourceRequestRejected {
                rejector_id,
                requester_id,
            } = event
            {
                let other = if *requester_id == my_id {
                    Some(rejector_id)
                } else if *rejector_id == my_id {
                    Some(requester_id)
                } else {
                    None
                };
                if let Some(faction_id) = other.and_then(|id| engine.campaign_faction_ids.get(id)) {
                    self.resource_requests_rejected_faction_ids
                        .insert(faction_id.clone());
                }
            }
            if matches!(event, GameEvent::AllianceRequestLifecycle { proposer_id, status: sow_core::game::AllianceRequestStatus::Submitted, .. } if *proposer_id == my_id)
            {
                self.alliance_requests_submitted =
                    self.alliance_requests_submitted.saturating_add(1);
            }
            if let GameEvent::ResourceRequestSubmitted {
                proposer_id,
                target_id,
                is_trade: false,
            } = event
                && *proposer_id == my_id
            {
                self.resource_requests = self.resource_requests.saturating_add(1);
                if let Some(target) = engine.state.player(*target_id)
                    && let Some(faction_id) = engine.campaign_faction_ids.get(&target.id)
                {
                    let count = self
                        .resource_requests_by_target_faction_id
                        .entry(faction_id.clone())
                        .or_insert(0);
                    *count = count.saturating_add(1);
                    if let Some(request) =
                        engine.resource_requests_proposed.iter().find(|request| {
                            request.proposer == *proposer_id
                                && request.target == *target_id
                                && !request.is_trade()
                        })
                    {
                        let counts = self
                            .resource_requests_by_target_resources
                            .entry(faction_id.clone())
                            .or_default();
                        counts.total = counts.total.saturating_add(1);
                        if request.gold > 0.0 {
                            counts.gold = counts.gold.saturating_add(1);
                        }
                        if request.troops > 0.0 {
                            counts.troops = counts.troops.saturating_add(1);
                        }
                        if request.gold > 0.0 && request.troops > 0.0 {
                            counts.gold_troops = counts.gold_troops.saturating_add(1);
                        }
                    }
                }
            }
            if let GameEvent::ResourceTransferred {
                sender_id,
                receiver_id,
                gold,
                troops,
            } = event
            {
                if *sender_id == my_id {
                    self.resource_transfers = self.resource_transfers.saturating_add(1);
                    if let Some(receiver) = engine.state.player(*receiver_id) {
                        if let Some(faction_id) = engine.campaign_faction_ids.get(&receiver.id) {
                            let counts = self
                                .resource_transfers_by_recipient_faction_id
                                .entry(faction_id.clone())
                                .or_default();
                            counts.total = counts.total.saturating_add(1);
                            if *gold > 0.0 {
                                counts.gold = counts.gold.saturating_add(1);
                            }
                            if *troops > 0.0 {
                                counts.troops = counts.troops.saturating_add(1);
                            }
                            if *gold > 0.0 && *troops > 0.0 {
                                counts.gold_troops = counts.gold_troops.saturating_add(1);
                            }
                        }
                    }
                }
                if *receiver_id == my_id
                    && let (Some(sender), Some(receiver)) = (
                        engine.state.player(*sender_id),
                        engine.state.player(*receiver_id),
                    )
                    && ((sender.team.is_some() && sender.team == receiver.team)
                        || sender.alliances.contains(receiver_id))
                {
                    self.ally_support_deliveries = self.ally_support_deliveries.saturating_add(1);
                    if let Some(faction_id) = engine.campaign_faction_ids.get(&sender.id) {
                        let receipt = self
                            .support_deliveries_by_faction_id
                            .entry(faction_id.clone())
                            .or_default();
                        if receipt.deliveries == 0 {
                            receipt.first_tick = engine.state.tick;
                        }
                        receipt.deliveries = receipt.deliveries.saturating_add(1);
                        receipt.gold += (*gold).max(0.0);
                        receipt.troops += (*troops).max(0.0);
                    }
                }
            }
            // Construction runs before combat. Keep a completion even if the building
            // is destroyed or captured later in this tick, using its pre-tick owner.
            if let GameEvent::StructureReady { id, .. } = event
                && self.owned_structures.contains(id)
            {
                self.seen_structures.insert(*id);
                if let Some(kind) = self.owned_structure_kinds.get(id).copied() {
                    let key = match kind {
                        sow_core::game::BuildingKind::City => "cities",
                        sow_core::game::BuildingKind::Tower => "towers",
                        sow_core::game::BuildingKind::TradingPost => "trading_posts",
                        sow_core::game::BuildingKind::Port => "ports",
                        sow_core::game::BuildingKind::MilitaryCamp => "military_camps",
                        sow_core::game::BuildingKind::Farm => "farms",
                        sow_core::game::BuildingKind::Factory => "factories",
                        sow_core::game::BuildingKind::SAM => "sams",
                        sow_core::game::BuildingKind::MissileSilo => "missile_silos",
                    };
                    self.seen_buildings_by_kind
                        .entry(key.to_string())
                        .or_default()
                        .insert(*id);
                }
            }
            if let GameEvent::StructureUpgraded { id, kind, .. } = event
                && self.owned_structures.contains(id)
            {
                self.structure_upgrades = self.structure_upgrades.saturating_add(1);
                match kind {
                    sow_core::game::BuildingKind::City => {
                        self.city_upgrades = self.city_upgrades.saturating_add(1);
                    }
                    sow_core::game::BuildingKind::Port => {
                        self.port_upgrades = self.port_upgrades.saturating_add(1);
                    }
                    _ => {}
                }
            }
            if let GameEvent::PlayerEliminated {
                player_id,
                conqueror_id,
                assists,
                ..
            } = event
                && let Some(player) = engine.state.player(*player_id)
            {
                if player.id == my_id {
                    self.eliminated_faction_ids.insert("player".to_string());
                } else if let Some(faction_id) = engine.campaign_faction_ids.get(&player.id) {
                    self.eliminated_faction_ids.insert(faction_id.clone());
                } else {
                    // A hero outside the roster can still be the boats' target: it needs a name to be waited on.
                    self.eliminated_faction_ids
                        .insert(format!("player_{}", player.id));
                }
                if *conqueror_id == my_id
                    || assists.iter().any(|(player_id, _)| *player_id == my_id)
                {
                    self.seen_defeated.insert(*player_id);
                    if let Some(faction_id) = engine.campaign_faction_ids.get(&player.id) {
                        self.seen_defeated_faction_ids.insert(faction_id.clone());
                    }
                }
            }
        }
    }
}

impl SowApp {
    pub(crate) fn apply_paused_tutorial_intent(
        &mut self,
        intent: sow_core::protocol::GameplayIntent,
    ) {
        self.apply_paused_tutorial_intent_as(self.sim.my_player_id.unwrap_or(0), intent);
    }

    /// A paused change (an action, a gold loan) leaves the snapshot tick as it was, so every HUD
    /// and cost cache keyed by tick must be dropped or the panels keep the values from before it.
    pub(crate) fn invalidate_paused_hud_state(&mut self) {
        crate::web_menu::invalidate_paused_hud_caches();
        self.sim.last_synced_cost_tick = None;
        self.sim.last_synced_hud_key = None;
    }

    pub(crate) fn apply_paused_tutorial_intent_as(
        &mut self,
        actor_id: u16,
        intent: sow_core::protocol::GameplayIntent,
    ) {
        let my_id = self.sim.my_player_id.unwrap_or(0);
        let observe_tutorial = self.net.is_offline
            && self.ui.tutorial_active
            && self.sim.config.tutorial
            && my_id != 0;
        let pending = self.ui.app.hud_state.pending_building_confirmation();
        let intents = [sow_core::protocol::StampedIntent {
            player_id: actor_id,
            intent,
        }];
        let (mut snap, events, placement_result, troops_spent) = {
            let Some(engine) = self.sim.engine.as_mut() else {
                return;
            };
            let neutral_attack_troops_before = match &intents[0].intent {
                sow_core::protocol::GameplayIntent::Attack(attack) if attack.target_owner == 0 => {
                    Some(
                        engine
                            .attacks
                            .iter()
                            .filter(|execution| {
                                execution.owner_id == my_id && execution.target_owner == 0
                            })
                            .map(|execution| execution.troops)
                            .sum::<f64>(),
                    )
                }
                _ => None,
            };
            let troops_spent = apply_intents_with_local_feedback(
                observe_tutorial.then_some(&mut self.sim.tutorial_observation),
                engine,
                &mut self.ui,
                &self.input,
                &intents,
                my_id,
            );
            let placement_result =
                building_confirmation_result(pending, my_id, &intents, &engine.state.events);
            if let Some(before) = neutral_attack_troops_before {
                let after = engine
                    .attacks
                    .iter()
                    .filter(|execution| execution.owner_id == my_id && execution.target_owner == 0)
                    .map(|execution| execution.troops)
                    .sum::<f64>();
                if after > before {
                    self.sim.tutorial_observation.wilderness_orders_accepted = self
                        .sim
                        .tutorial_observation
                        .wilderness_orders_accepted
                        .saturating_add(1);
                }
            }
            if observe_tutorial {
                self.sim.tutorial_observation.observe_events(engine, my_id);
                self.sim.tutorial_observation.observe_sim(engine, my_id);
            }
            let snap = engine.build_snapshot();
            let events = std::mem::take(&mut engine.state.events);
            (snap, events, placement_result, troops_spent)
        };
        self.ui
            .nameplates
            .animate_troop_change(my_id, -troops_spent, web_time::Instant::now());
        self.process_tick_events(events, &snap, my_id);
        self.apply_snapshot_fx(&mut snap, my_id, &intents);
        self.sim.current_snapshot = Some(snap);
        // Paused actions replace the snapshot without advancing its tick.
        self.ui.building_render_cache = Default::default();
        self.invalidate_paused_hud_state();
        self.ui.railway_render_state.invalidate_snapshot();
        if let Some(cache) = self.gfx.player_palette_cache.as_mut() {
            cache.dirty = true;
        }
        let fog_needed = crate::theme::dev_config::DevConfig::with(|dev| dev.fog_of_war)
            || (self.sim.map_w > 0
                && self.sim.map_h > 0
                && self.sim.fog_visible.blocks.len()
                    != ((self.sim.map_w as usize * self.sim.map_h as usize) + 63) / 64);
        if fog_needed {
            self.sim.fog_dirty = true;
        }
        self.sync_hud_player_state();
        self.sync_building_costs();
        if let Some(accepted) = placement_result {
            self.finish_building_confirmation(accepted);
        }
    }

    pub(crate) fn handle_sim_turn(&mut self, turn: Turn) {
        let my_id = self.sim.my_player_id.unwrap_or(0);
        let observe_tutorial = self.net.is_offline && self.sim.config.tutorial && my_id != 0;
        let pending = self.ui.app.hud_state.pending_building_confirmation();
        let remote_spawn_intents = turn
            .intents
            .iter()
            .filter_map(|stamped| match &stamped.intent {
                sow_core::protocol::GameplayIntent::Spawn { x, y }
                    if stamped.player_id != my_id =>
                {
                    Some((stamped.player_id, (*x, *y)))
                }
                _ => None,
            })
            .collect::<std::collections::HashMap<_, _>>();
        let track_remote_deploys = self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
            matches!(snapshot.phase, sow_core::game::GamePhase::Spawning { .. })
        });
        let (
            mut snap,
            events,
            local_spawn_target,
            remote_spawn_targets,
            placement_result,
            troops_spent,
        ) = {
            let Some(e) = self.sim.engine.as_mut() else {
                return;
            };
            let remote_homes_before = track_remote_deploys.then(|| {
                e.state
                    .players
                    .iter()
                    .filter(|player| player.id != my_id)
                    .map(|player| (player.id, (player.has_spawned, player.home)))
                    .collect::<std::collections::HashMap<_, _>>()
            });
            // The core moves a spawn to the nearest valid spot, so the local anchor is
            // read from the placed home after the turn applies, not from the click.
            let local_spawn_sent =
                matches!(e.state.phase, sow_core::game::GamePhase::Spawning { .. })
                    && turn.intents.iter().any(|stamped| {
                        stamped.player_id == my_id
                            && matches!(
                                stamped.intent,
                                sow_core::protocol::GameplayIntent::Spawn { .. }
                            )
                    });
            let apply_intents_started_at = crate::diag::startup_perf_timer();
            let troops_spent = apply_intents_with_local_feedback(
                observe_tutorial.then_some(&mut self.sim.tutorial_observation),
                e,
                &mut self.ui,
                &self.input,
                &turn.intents,
                my_id,
            );
            if let Some(started_at) = apply_intents_started_at {
                crate::diag::record_startup_perf(
                    crate::diag::StartupMetric::SimApplyIntents,
                    started_at,
                );
            }
            let placement_result =
                building_confirmation_result(pending, my_id, &turn.intents, &e.state.events);
            if observe_tutorial {
                // Capture accepted actions before tick() clears their events.
                self.sim.tutorial_observation.observe_events(e, my_id);
                // Accepted launches can finish and disappear in their first tick.
                if turn.intents.iter().any(|intent| intent.player_id == my_id) {
                    self.sim.tutorial_observation.observe_sim(e, my_id);
                }
            }
            let mut lifecycle_events = take_alliance_request_lifecycle_events(&mut e.state.events);
            // Hero cards of launched attacks are announced while intents apply.
            let mut ability_events = take_ability_events(&mut e.state.events);
            let transfer_events = take_resource_transfer_events(&mut e.state.events);
            let mut tick_profile = if crate::diag::perf_capture_enabled() {
                let clock_origin = web_time::Instant::now();
                Some(e.tick_profiled(|| clock_origin.elapsed().as_micros() as u64))
            } else {
                e.tick();
                None
            };
            #[cfg(target_arch = "wasm32")]
            if let Some(analytics) = self.sim.match_analytics.as_mut() {
                let analytics_started_at = crate::diag::startup_perf_timer();
                analytics.collect_turn(e, &turn);
                if let Some(started_at) = analytics_started_at {
                    crate::diag::record_startup_perf(
                        crate::diag::StartupMetric::SimAnalytics,
                        started_at,
                    );
                }
            }
            self.sim.config.buildings_enabled = e.state.config.buildings_enabled;
            if observe_tutorial {
                let observation = &mut self.sim.tutorial_observation;
                // Manual build intents were observed before tick(); these spawns are from the Council.
                if e.council_enabled() {
                    for event in &e.state.events {
                        match event {
                            GameEvent::StructureSpawned {
                                id,
                                owner_id,
                                kind: sow_core::game::BuildingKind::City,
                                ..
                            } if *owner_id == my_id
                                && !observation.seen_structures.contains(id) =>
                            {
                                observation.council_cities_building.insert(*id);
                            }
                            GameEvent::StructureReady { id, .. }
                                if observation.council_cities_building.remove(id) =>
                            {
                                observation.council_cities_ready += 1;
                            }
                            _ => {}
                        }
                    }
                }
                observation.observe_events(e, my_id);
                observation.observe_sim(e, my_id);
            }
            e.state.events.extend(transfer_events);
            let snap = if let Some(profile) = tick_profile.as_mut() {
                let snap_start = web_time::Instant::now();
                let snap = e.build_snapshot();
                profile.snapshot_us = snap_start.elapsed().as_micros() as u64;
                profile.dirty_tile_updates = snap.dirty_tiles.len().min(u32::MAX as usize) as u32;
                crate::diag::record_tick_profile(*profile);
                snap
            } else {
                e.build_snapshot()
            };
            let local_spawn_target = local_spawn_sent
                .then(|| e.state.player(my_id).and_then(|player| player.home))
                .flatten();
            let remote_spawn_targets = remote_homes_before
                .as_ref()
                .map(|homes_before| {
                    snap.players
                        .iter()
                        .filter(|player| player.id != my_id && player.has_spawned)
                        .filter_map(|player| {
                            e.state.player(player.id).and_then(|state| {
                                let home = state.home?;
                                let changed = homes_before
                                    .get(&player.id)
                                    .map_or(true, |before| !before.0 || before.1 != Some(home))
                                    || remote_spawn_intents.get(&player.id) == Some(&home);
                                changed.then_some((
                                    player.id,
                                    [home.0 as f32 + 0.5, home.1 as f32 + 0.5],
                                ))
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let mut events = std::mem::take(&mut e.state.events);
            events.append(&mut lifecycle_events);
            events.append(&mut ability_events);
            (
                snap,
                events,
                local_spawn_target,
                remote_spawn_targets,
                placement_result,
                troops_spent,
            )
        };

        if !remote_spawn_targets.is_empty()
            && crate::theme::dev_config::DevConfig::with(|dev| dev.vfx_blasts)
        {
            let now = web_time::Instant::now();
            for (player_id, world) in remote_spawn_targets {
                self.ui
                    .blast_scene
                    .spawn_remote_deploy(player_id, world, &self.input, now);
            }
        }

        let events_fx_started_at = crate::diag::startup_perf_timer();
        self.ui
            .nameplates
            .animate_troop_change(my_id, -troops_spent, web_time::Instant::now());

        let turn_defeats = self.process_tick_events(events, &snap, my_id);

        self.progress_session_defeats.players = self
            .progress_session_defeats
            .players
            .saturating_add(turn_defeats.players);
        self.progress_session_defeats.empires = self
            .progress_session_defeats
            .empires
            .saturating_add(turn_defeats.empires);
        self.progress_session_defeats.tribes = self
            .progress_session_defeats
            .tribes
            .saturating_add(turn_defeats.tribes);

        self.apply_snapshot_fx(&mut snap, my_id, &turn.intents);
        self.process_nuke_alerts(&snap);
        if let Some(started_at) = events_fx_started_at {
            crate::diag::record_startup_perf(crate::diag::StartupMetric::SimEventsFx, started_at);
        }

        let my_team = snap
            .players
            .iter()
            .find(|p| p.id == my_id)
            .and_then(|p| p.team);
        self.maybe_record_match_progress(&snap, snap.winner, snap.winning_team, my_team);

        // Delayed endgame reveal: wait 1.25s for the death animation and elimination SFX
        // before opening the Victory/Defeat panel, fanfare, and viewport alert.
        if !self.ui.is_spectating {
            let me = snap.players.iter().find(|p| p.id == my_id);
            let eliminated = me.is_some_and(|p| !p.alive && p.has_spawned);
            if snap.winner.is_some() || snap.winning_team.is_some() || eliminated {
                let won = if let Some(team) = snap.winning_team {
                    my_team == Some(team)
                } else if let Some(winner) = snap.winner {
                    winner == my_id
                } else {
                    false
                };
                let ffa_placement_mode = self.sim.config.is_ffa_placement_mode();
                let placement = if ffa_placement_mode {
                    snap.ffa_contender_placement(my_id, self.sim.config.ranked_ffa)
                        .map_or(0, |(place, _, _)| place)
                } else {
                    0
                };
                match &mut self.ui.endgame_sequence {
                    Some(seq) if !seq.revealed => {
                        seq.won = won;
                        seq.placement = placement;
                        seq.ffa_placement_mode = ffa_placement_mode;
                    }
                    None => {
                        if !self.sim.config.tutorial {
                            self.start_endgame_home(&snap, my_id);
                        }
                        self.ui.endgame_sequence = Some(crate::app::EndgameSequence {
                            started_at: web_time::Instant::now(),
                            won,
                            placement,
                            ffa_placement_mode,
                            revealed: false,
                        });
                    }
                    Some(_) => {}
                }
            }
        }

        if let Some((x, y)) = local_spawn_target {
            self.sim.latest_local_spawn = Some((snap.tick, x, y));
        }
        let district_order_expired = self
            .ui
            .app
            .hud_state
            .automatic_district_order
            .is_some_and(|(_, expires_at)| snap.tick >= expires_at);
        self.sim.current_snapshot = Some(snap);
        self.sim.last_synced_hud_key = None;
        if let Some(cache) = self.gfx.player_palette_cache.as_mut() {
            cache.dirty = true;
        }
        if let Some(accepted) = placement_result.or(district_order_expired.then_some(false)) {
            self.finish_building_confirmation(accepted);
        }

        // Recompute Fog of War once before rendering instead of per catchup tick.
        if crate::theme::dev_config::DevConfig::with(|dev| dev.fog_of_war)
            || (self.sim.map_w > 0
                && self.sim.map_h > 0
                && self.sim.fog_visible.blocks.len()
                    != ((self.sim.map_w as usize * self.sim.map_h as usize) + 63) / 64)
        {
            self.sim.fog_dirty = true;
        }

        self.time.interp.stamp_applied(web_time::Instant::now());
    }
}
