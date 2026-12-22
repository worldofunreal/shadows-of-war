use crate::engine::SowEngine;
use crate::execution::refund_fleet_troops_to_player;
use crate::game::{GameEvent, GamePhase};
use crate::geo_entities::LossWhen;
use crate::warp_fleet::{WARSHIP_TARGET_RANGE, best_shore_spawn_for_transport};

/// Full warship speed (level 8), before the Port speed bonus every boat gets.
const WARSHIP_BASE_STEPS_PER_TICK: f64 = 0.8;

/// A warship's speed before the Port speed bonus: its level's share of full speed.
fn warship_base_steps_per_tick(fleet: &crate::warp_fleet::WarpFleet) -> f64 {
    WARSHIP_BASE_STEPS_PER_TICK
        * fleet
            .warship
            .as_ref()
            .map_or(1.0, crate::warp_fleet::WarshipState::speed_share)
}

impl SowEngine {
    /// Fleet movement, retreat, landing, and naval combat.
    pub fn execute_fleets(&mut self) {
        if self.state.phase != GamePhase::Playing || self.fleets.is_empty() {
            return;
        }
        let w = self.state.map.width;
        let finish_threshold = self.current_finish_threshold();
        self.refresh_building_counts_only();

        let held_target = self
            .campaign_assault
            .as_ref()
            .filter(|assault| assault.hold_last_tile)
            .map(|assault| assault.root_target);
        let pre_defeat_targets = self.campaign_pre_defeat_targets.clone();
        let pre_defeat_starting_tile_counts = self.campaign_starting_tile_counts.clone();
        let mut pre_defeat_pending = self.campaign_pre_defeat_pending;
        // fleets are sorted on insertion
        let mut to_remove = Vec::new();
        let mut elimination_candidates = Vec::new();
        let mut territory_changes = Vec::new();
        let mut finish_candidates = crate::bitset::DenseBitSet::new();
        let mut finishing_victims = crate::bitset::DenseBitSet::new();
        let tick_rate_ms = self.state.config.tick_rate_ms;
        let transport_base_steps_per_tick =
            crate::warp_fleet::transport_base_steps_per_tick(tick_rate_ms);

        for i in 0..self.fleets.len() {
            let owner_id = self.fleets[i].owner_id;
            let target_owner = self.fleets[i].target_owner;
            if finishing_victims.contains(u32::from(owner_id))
                || finishing_victims.contains(u32::from(target_owner))
            {
                continue;
            }
            let fleet = &mut self.fleets[i];

            if fleet.troops <= 0.0 {
                to_remove.push(i);
                continue;
            }

            if fleet.unit_type != crate::game::UnitType::TradeShip {
                let port_levels = self
                    .building_aggregates
                    .get(fleet.owner_id as usize)
                    .map(|aggregate| aggregate.port_levels)
                    .unwrap_or_default();
                fleet.set_speed_bonus_percent(
                    crate::building::cost::boat_speed_bonus_from_port_levels(port_levels),
                );
            }

            if fleet.retreating && fleet.retreat_dst.is_none() {
                if let Some(player) = self.state.player(fleet.owner_id) {
                    let here_comp = self.water.component_of(fleet.current_tile);
                    let comp_filter = if here_comp == 0 {
                        None
                    } else {
                        Some((&self.water, here_comp))
                    };
                    if let Some(r_dst) = best_shore_spawn_for_transport(
                        &self.state.map,
                        fleet.owner_id,
                        &player.border_tiles,
                        fleet.current_tile,
                        comp_filter,
                    ) {
                        fleet.retreat_dst = Some(r_dst);
                        if let Some(path) = self.path_scratch.astar.find_path(
                            &self.state.map,
                            &[fleet.current_tile],
                            r_dst,
                        ) {
                            fleet.replace_path(path);
                        } else {
                            refund_fleet_troops_to_player(
                                &mut self.state,
                                fleet.owner_id,
                                fleet.troops,
                            );
                            to_remove.push(i);
                            continue;
                        }
                    } else {
                        refund_fleet_troops_to_player(
                            &mut self.state,
                            fleet.owner_id,
                            fleet.troops,
                        );
                        to_remove.push(i);
                        continue;
                    }
                } else {
                    to_remove.push(i);
                    continue;
                }
            }

            if fleet.unit_type == crate::game::UnitType::TransportShip
                && fleet.flow_target.is_none()
                && fleet.path.is_empty()
            {
                refund_fleet_troops_to_player(&mut self.state, fleet.owner_id, fleet.troops);
                to_remove.push(i);
                continue;
            }

            if let Some(target) = fleet.flow_target {
                let map = &self.state.map;
                let flow_field = self.flow_field_cache.get_or_compute(target, map);
                let dir = flow_field.directions[fleet.current_tile as usize];
                if dir < 8 {
                    let w = map.width;
                    let cx = fleet.current_tile % w;
                    let cy = fleet.current_tile / w;
                    let dx = [0, 1, 1, 1, 0, -1, -1, -1];
                    let dy = [-1, -1, 0, 1, 1, 1, 0, -1];
                    let nx = cx as i32 + dx[dir as usize];
                    let ny = cy as i32 + dy[dir as usize];
                    fleet.current_tile = ny as u32 * w + nx as u32;
                } else if dir == 8 {
                    // Reached destination!
                    fleet.replace_path(Vec::new());
                } else {
                    // Unreachable via FlowField
                    refund_fleet_troops_to_player(&mut self.state, fleet.owner_id, fleet.troops);
                    to_remove.push(i);
                    continue;
                }
            } else if fleet.path_cursor < fleet.path.len() {
                let speed = match fleet.unit_type {
                    crate::game::UnitType::TransportShip => {
                        fleet.movement_steps_per_tick(transport_base_steps_per_tick)
                    }
                    crate::game::UnitType::Warship => {
                        fleet.movement_steps_per_tick(warship_base_steps_per_tick(fleet))
                    }
                    crate::game::UnitType::TradeShip => 0.1,
                };
                let progress = fleet.movement_progress + speed;
                let remaining = fleet.path.len() - fleet.path_cursor;
                if !progress.is_finite() {
                    fleet.movement_progress = 0.0;
                } else {
                    let advance = (progress + f64::EPSILON).floor().min(remaining as f64) as usize;
                    if advance > 0 {
                        fleet.path_cursor += advance;
                        fleet.current_tile = fleet.path[fleet.path_cursor - 1];
                        fleet.movement_progress = if fleet.path_cursor >= fleet.path.len() {
                            0.0
                        } else {
                            (progress - advance as f64).clamp(0.0, 1.0)
                        };
                    } else {
                        fleet.movement_progress = progress.max(0.0);
                    }
                }
            }

            let eta_base_steps = if fleet.unit_type == crate::game::UnitType::Warship {
                warship_base_steps_per_tick(fleet)
            } else {
                transport_base_steps_per_tick
            };
            fleet.update_eta_after_tick(eta_base_steps, tick_rate_ms);

            if fleet.unit_type == crate::game::UnitType::TradeShip {
                if let Some(port_id) = fleet.captured_trade_return
                    && fleet.path_cursor >= fleet.path.len()
                    && let Ok(port_idx) = self.buildings.binary_search_by_key(&port_id, |b| b.id)
                    && let Some(port) = Some(&self.buildings[port_idx]).filter(|port| {
                        port.owner_id == fleet.owner_id
                            && port.kind == crate::game::BuildingKind::Port
                            && !port.under_construction
                            && port.active_level() >= 1
                    })
                    && (port.tile_idx % w)
                        .abs_diff(fleet.current_tile % w)
                        .max((port.tile_idx / w).abs_diff(fleet.current_tile / w))
                        <= WARSHIP_DOCKING_RANGE
                {
                    let owner_id = fleet.owner_id;
                    let fleet_id = fleet.id;
                    let tile = fleet.current_tile;
                    let payout = self.state.player(owner_id).map(|player| {
                        let seconds = 21.0;
                        (
                            crate::execution::income_rates::trade_income_per_second(
                                1,
                                player.leader,
                                &self.state.config,
                            ) * seconds,
                            crate::execution::income_rates::trade_troops_per_second(
                                1,
                                player.leader,
                                &self.state.config,
                            ) * seconds,
                        )
                    });
                    let mut gold_paid = 0.0;
                    if let Some((gold, troops)) = payout
                        && let Some(player) = self.state.player_mut(owner_id)
                    {
                        gold_paid = gold;
                        player.credit_gold(gold);
                        player.credit_troops_capped(troops, player.max_troops);
                    }
                    self.state.events.push(GameEvent::TradeShipDelivered {
                        owner_id,
                        fleet_id,
                        tile,
                        gold: gold_paid,
                    });
                    fleet.captured_trade_return = None;
                    fleet.piracy_safe_until = self.state.tick.saturating_add(50);
                    fleet.path = std::sync::Arc::new(Vec::new());
                    fleet.path_cursor = 1;
                    continue;
                }
                if fleet.path_cursor >= fleet.path.len() && !fleet.path.is_empty() {
                    // Let the passive trade scheduler choose the next destination
                    // on the following tick instead of reversing the same lane.
                    fleet.path = std::sync::Arc::new(Vec::new());
                }
                continue;
            }

            if fleet.unit_type == crate::game::UnitType::Warship {
                // Stop at destination
                if fleet.path_cursor >= fleet.path.len() {
                    fleet.replace_path(Vec::new());
                }
                continue;
            }

            if fleet.path_cursor < fleet.path.len() {
                continue;
            }

            let w = self.state.map.width;
            let lx = fleet.current_tile % w;
            let ly = fleet.current_tile / w;
            let owner_here = self.state.map.owner_id(lx, ly);

            if fleet.retreating {
                if owner_here == fleet.owner_id {
                    let deaths = fleet.troops * crate::warp_fleet::FLEET_RETREAT_SHORE_MALUS;
                    let result = self.state.player_mut(fleet.owner_id).map(|p| {
                        let loss_multiplier =
                            p.leader.attacker_loss_multiplier(LossWhen::SeaRetreat);
                        let lost = (deaths * loss_multiplier).max(0.0);
                        let before = p.troops;
                        let ordinary_return =
                            (p.troops + (fleet.troops - deaths)).min(p.max_troops);
                        p.credit_troops_capped(fleet.troops - lost, p.max_troops);
                        let returned = p.troops - before;
                        let announce = loss_multiplier < 1.0 && p.troops > ordinary_return;
                        (returned, lost, loss_multiplier < 1.0, announce)
                    });
                    if let Some((returned, lost, mitigated, announce)) = result {
                        if announce {
                            self.state
                                .announce_leader_ability(fleet.owner_id, Some((lx, ly)));
                        }
                        crate::execution::push_troops_returned(
                            &mut self.state,
                            fleet.owner_id,
                            (lx, ly),
                            returned,
                            lost,
                            mitigated,
                        );
                    }
                } else {
                    let returned =
                        refund_fleet_troops_to_player(&mut self.state, fleet.owner_id, fleet.troops);
                    crate::execution::push_troops_returned(
                        &mut self.state,
                        fleet.owner_id,
                        (lx, ly),
                        returned,
                        0.0,
                        false,
                    );
                }
                to_remove.push(i);
                continue;
            }

            if owner_here != fleet.owner_id
                && Self::pre_defeat_watches(&pre_defeat_targets, pre_defeat_pending, owner_here)
                && self.state.player(owner_here).is_some_and(|player| {
                    Self::pre_defeat_reached(&pre_defeat_starting_tile_counts, owner_here, player)
                })
            {
                if pre_defeat_pending.is_none() {
                    pre_defeat_pending = Some(owner_here);
                    self.campaign_pre_defeat_since = self.state.tick;
                }
                continue;
            }

            if fleet.unit_type == crate::game::UnitType::TransportShip {
                self.state.events.push(GameEvent::TransportShipLanded {
                    owner_id: fleet.owner_id,
                    x: lx,
                    y: ly,
                });
            }

            if owner_here == fleet.owner_id {
                let deaths = fleet.troops * crate::warp_fleet::FLEET_RETREAT_SHORE_MALUS;
                let survivors = fleet.troops - deaths;
                if let Some(p) = self.state.player_mut(fleet.owner_id) {
                    p.credit_troops_capped(survivors, p.max_troops);
                }
                to_remove.push(i);
                continue;
            }

            if held_target == Some(owner_here)
                && !Self::pre_defeat_watches(&pre_defeat_targets, pre_defeat_pending, owner_here)
                && self
                    .state
                    .player(owner_here)
                    .is_some_and(|target| target.tile_count <= 1)
            {
                refund_fleet_troops_to_player(&mut self.state, fleet.owner_id, fleet.troops);
                to_remove.push(i);
                continue;
            }

            let prev_owner = owner_here;
            let f_owner = fleet.owner_id;
            let f_id = fleet.id;
            let f_target = fleet.target_owner;
            // Transports ashore on another player's land: their troops land from ships.
            let f_landed =
                fleet.unit_type == crate::game::UnitType::TransportShip && owner_here != 0;
            // Era cards (Gunboat Diplomacy) add troops to a landing on enemy shores.
            let f_troops = if f_landed {
                fleet.troops
                    * self
                        .state
                        .player(f_owner)
                        .map_or(1.0, |player| player.era_bonus.transport_troops)
            } else {
                fleet.troops
            };

            let (eliminated, candidates) = self.state.set_tile_owner_for_execution(lx, ly, f_owner);
            elimination_candidates.extend(
                eliminated
                    .into_iter()
                    .map(|(victim, x, y)| (victim, f_owner, x, y)),
            );
            if let Some(change) = candidates {
                territory_changes.push(change);
            }
            self.state.events.push(GameEvent::TileCaptured {
                x: lx,
                y: ly,
                new_owner: f_owner,
                previous_owner: prev_owner,
                troops: f_troops,
            });

            // Drop mutable borrow of self.fleets before calling method on self
            crate::intent::spawn_attack_for_fleet_arrival(
                self,
                f_owner,
                f_target,
                f_troops,
                f_id,
                f_landed,
                ly * w + lx,
            );
            if f_target != 0 {
                finish_candidates.insert(u32::from(f_target));
                if self.has_valid_finishing_contact_for(
                    f_target,
                    finish_threshold,
                    held_target,
                    &pre_defeat_targets,
                    pre_defeat_pending,
                ) {
                    finishing_victims.insert(u32::from(f_target));
                }
            }
            to_remove.push(i);
        }

        // Remove finished fleets in O(1) and re-sort to preserve deterministic order
        let has_removals = !to_remove.is_empty();
        for i in to_remove.into_iter().rev() {
            self.fleets.swap_remove(i);
        }
        self.campaign_pre_defeat_pending = pre_defeat_pending;
        if has_removals {
            self.fleets.sort_unstable_by_key(|f| f.id);
        }

        elimination_candidates.extend(
            self.annex_enclosed_components_with_candidates(territory_changes, finish_candidates),
        );
        for (victim, conqueror, x, y) in elimination_candidates {
            crate::execution::hero_effects::recruit_conquered_reserves(
                &mut self.state,
                conqueror,
                victim,
                (x, y),
                None,
            );
            self.eliminate_player(victim, conqueror, x, y, false);
        }
        self.execute_warship_ai();
        self.hero_coastal_foundings();
    }
}

const WARSHIP_PATROL_RANGE: u32 = 100;
const WARSHIP_DOCKING_RANGE: u32 = 5;
const WARSHIP_RETREAT_HEALTH_PERCENT: f64 = 75.0;
const WARSHIP_RELOAD_TICKS: u32 = 20;
const WARSHIP_TARGET_SCAN_INTERVAL_TICKS: u64 = 10;
const FLEET_SPATIAL_CELL: u32 = 16;

type ActiveNavalPort = crate::engine::CachedNavalPort;

impl SowEngine {
    #[inline]
    fn fleet_index_by_id(&self, id: u64) -> Option<usize> {
        self.fleets.binary_search_by_key(&id, |f| f.id).ok()
    }

    fn active_naval_ports(
        &mut self,
    ) -> (
        std::sync::Arc<Vec<ActiveNavalPort>>,
        std::sync::Arc<crate::fast_hash::FxHashMap<u16, Vec<usize>>>,
    ) {
        let fp = crate::engine::compute_port_fingerprint(
            &self.buildings,
            self.state.map.width,
            self.water.components.len(),
        );
        if self.active_naval_ports_cache.valid && self.active_naval_ports_cache.fingerprint == fp {
            return (
                std::sync::Arc::clone(&self.active_naval_ports_cache.ports),
                std::sync::Arc::clone(&self.active_naval_ports_cache.ports_by_owner),
            );
        }
        let ports: Vec<ActiveNavalPort> = self
            .buildings
            .iter()
            .filter(|port| {
                port.kind == crate::game::BuildingKind::Port
                    && !port.under_construction
                    && port.active_level() >= 1
            })
            .map(|port| {
                let water_tiles = self.port_water_tiles(port.tile_idx);
                let mut water_components = water_tiles
                    .iter()
                    .map(|&tile| self.water.component_of(tile))
                    .filter(|&component| component != 0)
                    .collect::<Vec<_>>();
                water_components.sort_unstable();
                water_components.dedup();
                ActiveNavalPort {
                    id: port.id,
                    owner_id: port.owner_id,
                    tile_idx: port.tile_idx,
                    active_level: port.active_level(),
                    water_tiles,
                    water_components,
                }
            })
            .collect();
        let mut by_owner = crate::fast_hash::FxHashMap::<u16, Vec<usize>>::default();
        for (pi, port) in ports.iter().enumerate() {
            by_owner.entry(port.owner_id).or_default().push(pi);
        }
        let arc = std::sync::Arc::new(ports);
        let owner_arc = std::sync::Arc::new(by_owner);
        self.active_naval_ports_cache.fingerprint = fp;
        self.active_naval_ports_cache.ports = std::sync::Arc::clone(&arc);
        self.active_naval_ports_cache.ports_by_owner = std::sync::Arc::clone(&owner_arc);
        self.active_naval_ports_cache.valid = true;
        (arc, owner_arc)
    }

    fn update_warship_home_port(
        &mut self,
        index: usize,
        ports: &[ActiveNavalPort],
        ports_by_owner: &crate::fast_hash::FxHashMap<u16, Vec<usize>>,
    ) -> bool {
        let owner_id = self.fleets[index].owner_id;
        let current = self.fleets[index].current_tile;
        let component = self.water.component_of(current);
        let home_port_id = self.fleets[index]
            .warship
            .as_ref()
            .and_then(|state| state.home_port_id);
        // Warship speed and firing range follow the owner's highest active City level,
        // independent of any Port; without a City they count as level 1.
        let city_level = self
            .building_aggregates
            .get(owner_id as usize)
            .map_or(0, |aggregate| aggregate.highest_city_level)
            .clamp(1, 8);
        let owner_port_indices = ports_by_owner
            .get(&owner_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if component != 0
            && let Some(_home) = home_port_id.and_then(|id| {
                owner_port_indices
                    .iter()
                    .map(|&pi| &ports[pi])
                    .find(|port| port.id == id && port.water_components.contains(&component))
            })
        {
            if let Some(state) = self.fleets[index].warship.as_mut() {
                state.port_level = city_level;
            }
            return true;
        }

        let width = self.state.map.width;
        let x = current % width;
        let y = current / width;
        let nearest = owner_port_indices
            .iter()
            .map(|&pi| &ports[pi])
            .filter(|port| port.water_components.contains(&component))
            .flat_map(|port| {
                port.water_tiles.iter().copied().map(move |shore| {
                    let distance = (shore % width).abs_diff(x) + (shore / width).abs_diff(y);
                    (distance, port.id, shore)
                })
            })
            .min();

        let (has_port, clear_route) = {
            let fleet = &mut self.fleets[index];
            let state = fleet
                .warship
                .get_or_insert_with(|| crate::warp_fleet::WarshipState::new(current));
            state.port_level = city_level;
            if let Some((_, port_id, shore)) = nearest {
                let reassigned = home_port_id != Some(port_id);
                state.home_port_id = Some(port_id);
                // A manual patrol center (Holding or any manual order) survives home
                // reassignment; only autonomous ships follow the new home shore.
                if state.mode != crate::warp_fleet::WarshipMode::Holding
                    && state.manual_order_tick == 0
                {
                    state.patrol_tile = shore;
                }
                (
                    true,
                    reassigned && state.mode == crate::warp_fleet::WarshipMode::Patrolling,
                )
            } else {
                // No active Port on this water body: keep the home id, orders, patrol
                // center and route. The ship still patrols and fights at its current
                // health, but cannot retreat, dock, repair or deliver captured trade.
                (false, false)
            }
        };
        if clear_route {
            self.fleets[index].dst_tile = current;
            self.fleets[index].replace_path(Vec::new());
            if let Some(state) = self.fleets[index].warship.as_mut() {
                state.patrol_target = None;
            }
        }
        has_port
    }

    fn warship_target_scan_due(&self, fleet_id: u64) -> bool {
        deterministic_mix(fleet_id) % WARSHIP_TARGET_SCAN_INTERVAL_TICKS
            == self.state.tick % WARSHIP_TARGET_SCAN_INTERVAL_TICKS
    }

    fn build_fleet_spatial_index(&self) -> crate::fast_hash::FxHashMap<(u32, u32), Vec<usize>> {
        let width = self.state.map.width;
        let mut spatial = crate::fast_hash::FxHashMap::<(u32, u32), Vec<usize>>::default();
        for (index, fleet) in self.fleets.iter().enumerate() {
            if fleet.troops > 0.0 {
                spatial
                    .entry((
                        fleet.current_tile % width / FLEET_SPATIAL_CELL,
                        fleet.current_tile / width / FLEET_SPATIAL_CELL,
                    ))
                    .or_default()
                    .push(index);
            }
        }
        spatial
    }

    #[allow(clippy::too_many_arguments)]
    fn find_warship_target(
        &self,
        index: usize,
        spatial: &crate::fast_hash::FxHashMap<(u32, u32), Vec<usize>>,
        ports: &[ActiveNavalPort],
        ports_by_owner: &crate::fast_hash::FxHashMap<u16, Vec<usize>>,
        assigned_transport_targets: &crate::fast_hash::FxHashMap<u64, u64>,
        pending_transport_targets: &crate::fast_hash::FxHashSet<u64>,
        candidate_indices: &mut Vec<usize>,
    ) -> Option<usize> {
        let width = self.state.map.width;
        let map_height = self.state.map.height;
        let current = self.fleets[index].current_tile;
        let (cx, cy) = (current % width, current / width);
        let min_cell_x = cx.saturating_sub(WARSHIP_TARGET_RANGE) / FLEET_SPATIAL_CELL;
        let max_cell_x =
            cx.saturating_add(WARSHIP_TARGET_RANGE).min(width - 1) / FLEET_SPATIAL_CELL;
        let min_cell_y = cy.saturating_sub(WARSHIP_TARGET_RANGE) / FLEET_SPATIAL_CELL;
        let max_cell_y =
            cy.saturating_add(WARSHIP_TARGET_RANGE).min(map_height - 1) / FLEET_SPATIAL_CELL;
        candidate_indices.clear();
        for by in min_cell_y..=max_cell_y {
            for bx in min_cell_x..=max_cell_x {
                if let Some(bucket) = spatial.get(&(bx, by)) {
                    candidate_indices.extend(bucket.iter().copied());
                }
            }
        }

        let max_dist_sq = WARSHIP_TARGET_RANGE * WARSHIP_TARGET_RANGE;
        let mut best: Option<(u8, u32, u64, usize)> = None;
        for &candidate in candidate_indices.iter() {
            if candidate == index {
                continue;
            }
            let fleet = &self.fleets[candidate];
            if fleet.troops <= 0.0 {
                continue;
            }
            let (tx, ty) = (fleet.current_tile % width, fleet.current_tile / width);
            let dx = cx.abs_diff(tx);
            let dy = cy.abs_diff(ty);
            let distance = dx * dx + dy * dy;
            if distance > max_dist_sq {
                continue;
            }
            let priority = match fleet.unit_type {
                crate::game::UnitType::TransportShip => 0,
                crate::game::UnitType::Warship => 1,
                crate::game::UnitType::TradeShip => 2,
            };
            let key = (priority, distance, fleet.id, candidate);
            if best.is_some_and(|cur| key >= cur) {
                continue;
            }
            if fleet.unit_type == crate::game::UnitType::TransportShip
                && (pending_transport_targets.contains(&fleet.id)
                    || assigned_transport_targets.contains_key(&fleet.id))
            {
                continue;
            }
            if self.warship_target_is_valid(index, candidate, ports, ports_by_owner) {
                best = Some(key);
            }
        }
        best.map(|(_, _, _, target)| target)
    }

    fn warship_target_is_valid(
        &self,
        source_index: usize,
        target_index: usize,
        ports: &[ActiveNavalPort],
        ports_by_owner: &crate::fast_hash::FxHashMap<u16, Vec<usize>>,
    ) -> bool {
        let source = &self.fleets[source_index];
        let target = &self.fleets[target_index];
        let width = self.state.map.width;
        let source_component = self.water.component_of(source.current_tile);
        if target_index == source_index
            || target.troops <= 0.0
            || source_component == 0
            || self.water.component_of(target.current_tile) != source_component
            || !self.naval_target_allowed(source.owner_id, target.owner_id)
        {
            return false;
        }
        let (sx, sy) = (source.current_tile % width, source.current_tile / width);
        let (tx, ty) = (target.current_tile % width, target.current_tile / width);
        let dx = sx.abs_diff(tx);
        let dy = sy.abs_diff(ty);
        if dx * dx + dy * dy > WARSHIP_TARGET_RANGE * WARSHIP_TARGET_RANGE {
            return false;
        }
        match target.unit_type {
            crate::game::UnitType::TransportShip => true,
            crate::game::UnitType::Warship => !target
                .warship
                .as_ref()
                .is_some_and(|state| state.mode == crate::warp_fleet::WarshipMode::Docked),
            crate::game::UnitType::TradeShip => {
                if source
                    .warship
                    .as_ref()
                    .is_some_and(|state| state.mode == crate::warp_fleet::WarshipMode::Retreating)
                {
                    return false;
                }
                let Some(home_port) = source.warship.as_ref().and_then(|state| state.home_port_id)
                else {
                    return false;
                };
                let (px, py) = source
                    .warship
                    .as_ref()
                    .map(|state| (state.patrol_tile % width, state.patrol_tile / width))
                    .unwrap_or((sx, sy));
                let patrol_dx = px.abs_diff(tx);
                let patrol_dy = py.abs_diff(ty);
                target.piracy_safe_until <= self.state.tick
                    && patrol_dx * patrol_dx + patrol_dy * patrol_dy
                        <= WARSHIP_PATROL_RANGE * WARSHIP_PATROL_RANGE
                    && !self
                        .trade_ship_destination_is_friendly(source.owner_id, target.target_owner)
                    && !self.trade_ship_is_protected_by_port(target_index, ports, ports_by_owner)
                    && ports_by_owner.get(&source.owner_id).is_some_and(|indices| {
                        indices.iter().map(|&pi| &ports[pi]).any(|port| {
                            port.id == home_port
                                && port.water_components.contains(&source_component)
                        })
                    })
            }
        }
    }

    fn execute_warship_ai(&mut self) {
        if !self.campaign_allows_action(crate::campaign::CampaignAction::Warship) {
            return;
        }
        let width = self.state.map.width;
        if width == 0 {
            return;
        }
        if !self
            .fleets
            .iter()
            .any(|fleet| fleet.unit_type == crate::game::UnitType::Warship && fleet.troops > 0.0)
        {
            return;
        }

        let (ports, ports_by_owner) = self.active_naval_ports();
        let mut docked_per_port = crate::fast_hash::FxHashMap::<u64, usize>::default();
        for fleet in &self.fleets {
            if let Some(state) = fleet.warship.as_ref()
                && state.mode == crate::warp_fleet::WarshipMode::Docked
                && let Some(port_id) = state.retreat_port_id
            {
                *docked_per_port.entry(port_id).or_default() += 1;
            }
        }

        let pending_transport_targets: crate::fast_hash::FxHashSet<u64> = self
            .projectiles
            .iter()
            .filter(|projectile| projectile.kind == crate::game::ProjectileKind::Shell)
            .filter_map(|projectile| projectile.target_fleet_id)
            .collect();
        let mut assigned_transport_targets = crate::fast_hash::FxHashMap::<u64, u64>::default();
        for (index, fleet) in self.fleets.iter().enumerate() {
            if fleet.unit_type != crate::game::UnitType::Warship || fleet.troops <= 0.0 {
                continue;
            }
            let Some(target_id) = fleet.warship.as_ref().and_then(|state| state.target_fleet)
            else {
                continue;
            };
            let Some(target_index) = self.fleet_index_by_id(target_id) else {
                continue;
            };
            if self.fleets[target_index].unit_type == crate::game::UnitType::TransportShip
                && self.warship_target_is_valid(index, target_index, &ports, &ports_by_owner)
            {
                assigned_transport_targets.insert(target_id, fleet.id);
            }
        }

        let mut spatial = None;
        let mut candidate_indices = Vec::with_capacity(64);
        for index in 0..self.fleets.len() {
            if self.fleets[index].unit_type != crate::game::UnitType::Warship
                || self.fleets[index].troops <= 0.0
            {
                continue;
            }
            let current = self.fleets[index].current_tile;
            let owner_id = self.fleets[index].owner_id;
            if self.water.component_of(current) == 0 {
                continue;
            }

            let home_port_available = self.update_warship_home_port(index, &ports, &ports_by_owner);
            self.apply_warship_repairs(index, &mut docked_per_port, &ports, &ports_by_owner);
            if self.fleets[index].troops <= 0.0 {
                continue;
            }

            let mode = self.fleets[index]
                .warship
                .as_ref()
                .map(|state| state.mode)
                .unwrap_or(crate::warp_fleet::WarshipMode::Patrolling);
            let max_health = self.fleets[index]
                .warship
                .as_ref()
                .map_or(1_000.0, crate::warp_fleet::WarshipState::max_health);
            if home_port_available
                && mode == crate::warp_fleet::WarshipMode::Patrolling
                && self.fleets[index].troops * 100.0 < max_health * WARSHIP_RETREAT_HEALTH_PERCENT
                && let Some((port_id, port_tile, path)) =
                    self.nearest_port_route(owner_id, current, Some(&docked_per_port))
            {
                let fleet = &mut self.fleets[index];
                let state = fleet.warship.get_or_insert_with(|| {
                    crate::warp_fleet::WarshipState::new(fleet.current_tile)
                });
                state.mode = crate::warp_fleet::WarshipMode::Retreating;
                state.retreat_port_id = Some(port_id);
                state.target_fleet = None;
                fleet.retreating = true;
                fleet.dst_tile = port_tile;
                fleet.replace_path(path);
            }

            let mode = self.fleets[index]
                .warship
                .as_ref()
                .map(|state| state.mode)
                .unwrap_or(crate::warp_fleet::WarshipMode::Patrolling);
            if mode == crate::warp_fleet::WarshipMode::Docked {
                self.handle_docked_warship(index, &docked_per_port);
                continue;
            }
            let is_retreating = mode == crate::warp_fleet::WarshipMode::Retreating;

            let current_target_id = self.fleets[index]
                .warship
                .as_ref()
                .and_then(|state| state.target_fleet);
            let mut target_index = current_target_id.and_then(|id| self.fleet_index_by_id(id));
            if target_index.is_some_and(|target| {
                !self.warship_target_is_valid(index, target, &ports, &ports_by_owner)
            }) {
                target_index = None;
                if let Some(state) = self.fleets[index].warship.as_mut() {
                    state.target_fleet = None;
                }
                self.fleets[index].dst_tile = current;
                self.fleets[index].replace_path(Vec::new());
                if let Some(target_id) = current_target_id
                    && assigned_transport_targets.get(&target_id) == Some(&self.fleets[index].id)
                {
                    assigned_transport_targets.remove(&target_id);
                }
            }

            if target_index.is_none()
                && self.fleets[index]
                    .warship
                    .as_ref()
                    .is_none_or(|state| state.reload_ticks == 0)
                && self.warship_target_scan_due(self.fleets[index].id)
            {
                let spatial_index = spatial.get_or_insert_with(|| self.build_fleet_spatial_index());
                target_index = self.find_warship_target(
                    index,
                    spatial_index,
                    &ports,
                    &ports_by_owner,
                    &assigned_transport_targets,
                    &pending_transport_targets,
                    &mut candidate_indices,
                );
                if let Some(target) = target_index {
                    let target_id = self.fleets[target].id;
                    if let Some(state) = self.fleets[index].warship.as_mut() {
                        state.target_fleet = Some(target_id);
                    }
                    if self.fleets[target].unit_type == crate::game::UnitType::TransportShip {
                        assigned_transport_targets.insert(target_id, self.fleets[index].id);
                    }
                }
            }

            if let Some(target_index) = target_index {
                let target_id = self.fleets[target_index].id;
                if self.fleets[target_index].unit_type == crate::game::UnitType::TradeShip {
                    if mode == crate::warp_fleet::WarshipMode::Patrolling {
                        self.pursue_or_capture_trade_ship(index, target_index);
                    }
                } else if !pending_transport_targets.contains(&target_id) {
                    if self.warship_in_attack_range(index, target_index) {
                        self.fire_warship_shell(index, target_index);
                    } else if mode == crate::warp_fleet::WarshipMode::Patrolling {
                        self.chase_fleet(index, target_index);
                    }
                }
            } else if mode == crate::warp_fleet::WarshipMode::Patrolling
                && self.fleets[index].path_cursor >= self.fleets[index].path.len()
            {
                // Patrol continues without an active Port: the ship keeps sailing its
                // patrol center instead of idling until a Port becomes available again.
                self.set_next_patrol_route(index);
            }

            if is_retreating {
                self.ensure_retreat_route(index, &docked_per_port);
                self.try_dock_warship(index, &mut docked_per_port);
            }

            if let Some(state) = self.fleets[index].warship.as_mut() {
                state.reload_ticks = state.reload_ticks.saturating_sub(1);
            }
        }
    }

    fn trade_ship_destination_is_friendly(&self, owner_id: u16, destination: u16) -> bool {
        destination == owner_id
            || (destination != 0 && self.players_friendly(owner_id, destination))
    }

    fn trade_ship_is_protected_by_port(
        &self,
        fleet_index: usize,
        ports: &[ActiveNavalPort],
        ports_by_owner: &crate::fast_hash::FxHashMap<u16, Vec<usize>>,
    ) -> bool {
        let fleet = &self.fleets[fleet_index];
        let width = self.state.map.width;
        let (x, y) = (fleet.current_tile % width, fleet.current_tile / width);
        let component = self.water.component_of(fleet.current_tile);
        ports_by_owner.get(&fleet.owner_id).is_some_and(|indices| {
            indices.iter().map(|&pi| &ports[pi]).any(|port| {
                port.water_components.contains(&component)
                    && (port.tile_idx % width)
                        .abs_diff(x)
                        .max((port.tile_idx / width).abs_diff(y))
                        <= WARSHIP_DOCKING_RANGE
            })
        })
    }

    fn apply_warship_repairs(
        &mut self,
        index: usize,
        docked_per_port: &mut crate::fast_hash::FxHashMap<u64, usize>,
        ports: &[ActiveNavalPort],
        ports_by_owner: &crate::fast_hash::FxHashMap<u16, Vec<usize>>,
    ) {
        let fleet = &self.fleets[index];
        let owner_id = fleet.owner_id;
        let tile = fleet.current_tile;
        let width = self.state.map.width;
        let max_health = fleet
            .warship
            .as_ref()
            .map_or(1_000.0, crate::warp_fleet::WarshipState::max_health);
        if fleet.troops < max_health {
            let component = self.water.component_of(tile);
            let passive_port = ports_by_owner.get(&owner_id).is_some_and(|indices| {
                indices.iter().map(|&pi| &ports[pi]).any(|port| {
                    if !port.water_components.contains(&component) {
                        return false;
                    }
                    let dx = (port.tile_idx % width).abs_diff(tile % width);
                    let dy = (port.tile_idx / width).abs_diff(tile / width);
                    dx * dx + dy * dy <= 150 * 150
                })
            });
            if passive_port {
                self.fleets[index].troops =
                    (self.fleets[index].troops + self.state.config.per_tick(10.0)).min(max_health);
            }
        }
        let Some(state) = self.fleets[index].warship.as_ref() else {
            return;
        };
        if state.mode != crate::warp_fleet::WarshipMode::Docked {
            return;
        }
        let Some(port_id) = state.retreat_port_id else {
            return;
        };
        let Some(port_level) = ports_by_owner
            .get(&owner_id)
            .and_then(|indices| {
                indices
                    .iter()
                    .map(|&pi| &ports[pi])
                    .find(|port| port.id == port_id)
            })
            .map(|port| port.active_level)
        else {
            return;
        };
        let docked = docked_per_port.get(&port_id).copied().unwrap_or(1).max(1) as f64;
        let repair_per_second = crate::building::port_repair_per_second(port_level) / docked;
        self.fleets[index].troops = (self.fleets[index].troops
            + self.state.config.per_tick(repair_per_second))
        .min(max_health);
        if let Some(state) = self.fleets[index].warship.as_mut() {
            state.docked_ticks = state.docked_ticks.saturating_add(1);
        }
    }

    pub(crate) fn apply_move_warships_intent(
        &mut self,
        player_id: u16,
        unit_ids: &[u64],
        target_tile: u32,
    ) {
        if self.state.phase != crate::game::GamePhase::Playing
            || unit_ids.is_empty()
            || (target_tile as usize) >= self.state.map.terrain.len()
            || !self.state.map.terrain[target_tile as usize].is_water()
        {
            return;
        }
        let tick = self.state.tick;
        let target_comp = self.water.component_of(target_tile);
        for index in 0..self.fleets.len() {
            let fleet = &self.fleets[index];
            if fleet.owner_id != player_id
                || fleet.unit_type != crate::game::UnitType::Warship
                || !unit_ids.contains(&fleet.id)
            {
                continue;
            }
            let current = fleet.current_tile;
            if current != target_tile && self.water.component_of(current) != target_comp {
                continue;
            }
            let path = if current == target_tile {
                Vec::new()
            } else {
                let Some(path) =
                    self.path_scratch
                        .astar
                        .find_path(&self.state.map, &[current], target_tile)
                else {
                    continue;
                };
                path
            };
            let fleet_mut = &mut self.fleets[index];
            fleet_mut.retreating = false;
            fleet_mut.dst_tile = target_tile;
            fleet_mut.replace_path(path);
            let state = fleet_mut
                .warship
                .get_or_insert_with(|| crate::warp_fleet::WarshipState::new(target_tile));
            state.mode = crate::warp_fleet::WarshipMode::Holding;
            state.patrol_tile = target_tile;
            state.patrol_target = None;
            state.target_fleet = None;
            state.retreat_port_id = None;
            state.manual_order_tick = tick;
        }
    }

    pub(crate) fn apply_patrol_warships_intent(&mut self, player_id: u16, unit_ids: &[u64]) {
        if self.state.phase != crate::game::GamePhase::Playing || unit_ids.is_empty() {
            return;
        }
        let tick = self.state.tick;
        for index in 0..self.fleets.len() {
            let fleet = &mut self.fleets[index];
            if fleet.owner_id != player_id
                || fleet.unit_type != crate::game::UnitType::Warship
                || !unit_ids.contains(&fleet.id)
            {
                continue;
            }
            let current = fleet.current_tile;
            fleet.retreating = false;
            fleet.dst_tile = current;
            fleet.replace_path(Vec::new());
            let state = fleet
                .warship
                .get_or_insert_with(|| crate::warp_fleet::WarshipState::new(current));
            state.mode = crate::warp_fleet::WarshipMode::Patrolling;
            state.patrol_tile = current;
            state.patrol_target = None;
            state.target_fleet = None;
            state.retreat_port_id = None;
            state.manual_order_tick = tick;
        }
    }

    fn handle_docked_warship(
        &mut self,
        index: usize,
        docked_per_port: &crate::fast_hash::FxHashMap<u64, usize>,
    ) {
        let owner_id = self.fleets[index].owner_id;
        let current_tile = self.fleets[index].current_tile;
        let retreat_port_id = self.fleets[index]
            .warship
            .as_ref()
            .and_then(|state| state.retreat_port_id);
        let valid_port = retreat_port_id.is_some_and(|port_id| {
            self.buildings.iter().any(|port| {
                port.id == port_id
                    && port.owner_id == owner_id
                    && port.kind == crate::game::BuildingKind::Port
                    && !port.under_construction
                    && port.active_level() >= 1
            })
        });
        if !valid_port {
            if let Some((port_id, tile, path)) =
                self.nearest_port_route(owner_id, current_tile, Some(docked_per_port))
            {
                let fleet = &mut self.fleets[index];
                if let Some(state) = fleet.warship.as_mut() {
                    state.mode = crate::warp_fleet::WarshipMode::Retreating;
                    state.retreat_port_id = Some(port_id);
                }
                fleet.retreating = true;
                fleet.dst_tile = tile;
                fleet.replace_path(path);
            } else {
                if let Some(state) = self.fleets[index].warship.as_mut() {
                    state.mode = crate::warp_fleet::WarshipMode::Patrolling;
                    state.retreat_port_id = None;
                }
                self.fleets[index].retreating = false;
            }
            return;
        }
        let max_health = self.fleets[index]
            .warship
            .as_ref()
            .map_or(1_000.0, crate::warp_fleet::WarshipState::max_health);
        if self.fleets[index].troops + 0.01 < max_health {
            return;
        }
        let current = current_tile;
        let port_tile = retreat_port_id
            .and_then(|id| self.buildings.iter().find(|port| port.id == id))
            .map(|port| port.tile_idx);
        let next = port_tile
            .and_then(|tile| self.port_water_tiles(tile).first().copied())
            .unwrap_or(current);
        let path = self
            .path_scratch
            .astar
            .find_path(&self.state.map, &[current], next)
            .unwrap_or_else(|| vec![current]);
        let fleet = &mut self.fleets[index];
        if let Some(state) = fleet.warship.as_mut() {
            state.mode = crate::warp_fleet::WarshipMode::Patrolling;
            state.retreat_port_id = None;
            state.docked_ticks = 0;
            state.patrol_target = None;
        }
        fleet.retreating = false;
        fleet.replace_path(path);
    }

    fn try_dock_warship(
        &mut self,
        index: usize,
        docked_per_port: &mut crate::fast_hash::FxHashMap<u64, usize>,
    ) {
        let Some(port_id) = self.fleets[index]
            .warship
            .as_ref()
            .and_then(|state| state.retreat_port_id)
        else {
            return;
        };
        let Some(port) = self.buildings.iter().find(|port| {
            port.id == port_id
                && port.owner_id == self.fleets[index].owner_id
                && !port.under_construction
                && port.active_level() >= 1
        }) else {
            if let Some((new_port, tile, path)) = self.nearest_port_route(
                self.fleets[index].owner_id,
                self.fleets[index].current_tile,
                Some(docked_per_port),
            ) {
                let fleet = &mut self.fleets[index];
                if let Some(state) = fleet.warship.as_mut() {
                    state.retreat_port_id = Some(new_port);
                }
                fleet.dst_tile = tile;
                fleet.replace_path(path);
            }
            return;
        };
        let width = self.state.map.width;
        let tile = self.fleets[index].current_tile;
        let distance = (port.tile_idx % width)
            .abs_diff(tile % width)
            .max((port.tile_idx / width).abs_diff(tile / width));
        if distance > WARSHIP_DOCKING_RANGE {
            return;
        }
        let occupancy = docked_per_port.get(&port_id).copied().unwrap_or(0);
        if occupancy >= usize::from(port.active_level()) {
            if let Some((new_port, tile, path)) = self.nearest_port_route(
                self.fleets[index].owner_id,
                self.fleets[index].current_tile,
                Some(docked_per_port),
            ) && new_port != port_id
            {
                if let Some(state) = self.fleets[index].warship.as_mut() {
                    state.retreat_port_id = Some(new_port);
                }
                self.fleets[index].dst_tile = tile;
                self.fleets[index].replace_path(path);
            }
            return;
        }
        *docked_per_port.entry(port_id).or_default() += 1;
        let fleet = &mut self.fleets[index];
        fleet.replace_path(Vec::new());
        fleet.retreating = false;
        if let Some(state) = fleet.warship.as_mut() {
            state.mode = crate::warp_fleet::WarshipMode::Docked;
            state.target_fleet = None;
        }
    }

    fn ensure_retreat_route(
        &mut self,
        index: usize,
        docked_per_port: &crate::fast_hash::FxHashMap<u64, usize>,
    ) {
        if self.fleets[index].path_cursor < self.fleets[index].path.len() {
            return;
        }
        if let Some((port_id, tile, path)) = self.nearest_port_route(
            self.fleets[index].owner_id,
            self.fleets[index].current_tile,
            Some(docked_per_port),
        ) {
            let fleet = &mut self.fleets[index];
            if let Some(state) = fleet.warship.as_mut() {
                state.retreat_port_id = Some(port_id);
            }
            fleet.dst_tile = tile;
            fleet.replace_path(path);
        } else {
            self.fleets[index].retreating = false;
            if let Some(state) = self.fleets[index].warship.as_mut() {
                state.mode = crate::warp_fleet::WarshipMode::Patrolling;
                state.retreat_port_id = None;
            }
        }
    }

    fn nearest_port_route(
        &mut self,
        owner_id: u16,
        from: u32,
        docked_per_port: Option<&crate::fast_hash::FxHashMap<u64, usize>>,
    ) -> Option<(u64, u32, Vec<u32>)> {
        let width = self.state.map.width;
        let component = self.water.component_of(from);
        if component == 0 || width == 0 {
            return None;
        }
        let (x, y) = (from % width, from / width);
        let (naval_ports, ports_by_owner) = self.active_naval_ports();
        let mut candidates = Vec::new();
        let owner_indices = ports_by_owner
            .get(&owner_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for &pi in owner_indices {
            let port = &naval_ports[pi];
            if !port.water_components.contains(&component) {
                continue;
            }
            if let Some(docked) = docked_per_port
                && docked.get(&port.id).copied().unwrap_or(0)
                    >= crate::building::port_dock_capacity(port.active_level) as usize
            {
                continue;
            }
            // Pick only the single closest coastal water tile per port so unreachable ports
            // cannot trigger up to 8 redundant A* searches.
            if let Some((distance, shore)) = port
                .water_tiles
                .iter()
                .copied()
                .filter(|&shore| self.water.component_of(shore) == component)
                .map(|shore| {
                    let distance = (shore % width).abs_diff(x) + (shore / width).abs_diff(y);
                    (distance, shore)
                })
                .min()
            {
                candidates.push((distance, port.id, shore));
            }
        }
        candidates.sort_unstable();
        for (_, port_id, shore) in candidates {
            if let Some(path) = self
                .path_scratch
                .astar
                .find_path(&self.state.map, &[from], shore)
            {
                return Some((port_id, shore, path));
            }
        }
        None
    }

    fn port_water_tiles(&self, port_tile: u32) -> Vec<u32> {
        let mut tiles = Vec::new();
        crate::building::for_each_structure_coastal_water_tile(
            &self.state.map,
            crate::game::BuildingKind::Port,
            port_tile,
            |tile| tiles.push(tile),
        );
        tiles.sort_unstable();
        tiles.dedup();
        tiles
    }

    fn set_next_patrol_route(&mut self, index: usize) {
        let current = self.fleets[index].current_tile;
        let fleet_id = self.fleets[index].id;
        let center = self.fleets[index]
            .warship
            .as_ref()
            .map_or(current, |state| state.patrol_tile);
        let cycle = self.fleets[index]
            .warship
            .as_ref()
            .map_or(0, |state| state.patrol_cycle);
        let target =
            deterministic_patrol_tile(&self.state.map, &self.water, center, fleet_id, cycle)
                .unwrap_or(center);
        if let Some(path) = self
            .path_scratch
            .astar
            .find_path(&self.state.map, &[current], target)
        {
            let fleet = &mut self.fleets[index];
            if let Some(state) = fleet.warship.as_mut() {
                state.patrol_target = Some(target);
                state.patrol_cycle = state.patrol_cycle.wrapping_add(1);
            }
            fleet.replace_path(path);
        }
    }

    fn pursue_or_capture_trade_ship(&mut self, warship_index: usize, target_index: usize) {
        if self.fleets[target_index].captured_trade_return.is_some() {
            return;
        }
        let width = self.state.map.width;
        let from = self.fleets[warship_index].current_tile;
        let target_tile = self.fleets[target_index].current_tile;
        let distance = (from % width).abs_diff(target_tile % width)
            + (from / width).abs_diff(target_tile / width);
        if distance <= WARSHIP_DOCKING_RANGE {
            let owner_id = self.fleets[warship_index].owner_id;
            let Some((port_id, port_water, path)) =
                self.nearest_port_route(owner_id, target_tile, None)
            else {
                return;
            };
            let target_owner = self.fleets[target_index].owner_id;
            let source_fleet_id = self.fleets[warship_index].id;
            let fleet_id = self.fleets[target_index].id;
            let captured = &mut self.fleets[target_index];
            captured.owner_id = owner_id;
            captured.target_owner = owner_id;
            captured.captured_trade_return = Some(port_id);
            captured.piracy_safe_until = u64::MAX;
            captured.src_tile = target_tile;
            captured.dst_tile = port_water;
            captured.replace_path(path);
            if let Some(player) = self.state.player_mut(owner_id) {
                player.credit_gold(crate::game::UnitType::TradeShip.naval_bounty_gold());
            }
            if let Some(state) = self.fleets[warship_index].warship.as_mut() {
                state.record_progress(10);
                state.target_fleet = None;
            }
            self.state
                .events
                .push(crate::game::GameEvent::TradeShipCaptured {
                    owner_id,
                    target_owner,
                    source_fleet_id,
                    fleet_id,
                    tile: target_tile,
                });
            return;
        }
        self.chase_fleet(warship_index, target_index);
    }

    /// Whether `target_index` is inside the firing range of warship `source_index`.
    fn warship_in_attack_range(&self, source_index: usize, target_index: usize) -> bool {
        let width = self.state.map.width;
        let (from, to) = (
            self.fleets[source_index].current_tile,
            self.fleets[target_index].current_tile,
        );
        let range = self.fleets[source_index]
            .warship
            .as_ref()
            .map_or(crate::warp_fleet::WARSHIP_TARGET_RANGE, |state| {
                state.attack_range()
            });
        let dx = (from % width).abs_diff(to % width);
        let dy = (from / width).abs_diff(to / width);
        dx * dx + dy * dy <= range * range
    }

    /// Sails warship `warship_index` after `target_index`, repathing only when the target has
    /// moved 8+ tiles or the current path ran out.
    fn chase_fleet(&mut self, warship_index: usize, target_index: usize) {
        let width = self.state.map.width;
        let from = self.fleets[warship_index].current_tile;
        let target_tile = self.fleets[target_index].current_tile;
        let target_id = self.fleets[target_index].id;
        let target_moved = {
            let last = self.fleets[warship_index].dst_tile;
            let (lx, ly) = (last % width, last / width);
            let (tx, ty) = (target_tile % width, target_tile / width);
            lx.abs_diff(tx) + ly.abs_diff(ty) >= 8
        };
        let should_repath = self.fleets[warship_index]
            .warship
            .as_ref()
            .is_some_and(|state| {
                state.target_fleet != Some(target_id)
                    || target_moved
                    || self.fleets[warship_index].path_cursor
                        >= self.fleets[warship_index].path.len()
            });
        if should_repath
            && let Some(path) =
                self.path_scratch
                    .astar
                    .find_path(&self.state.map, &[from], target_tile)
        {
            self.fleets[warship_index].dst_tile = target_tile;
            self.fleets[warship_index].replace_path(path);
        }
    }

    fn fire_warship_shell(&mut self, source_index: usize, target_index: usize) {
        let source_id = self.fleets[source_index].id;
        let target_id = self.fleets[target_index].id;
        let target_type = self.fleets[target_index].unit_type;
        if target_type == crate::game::UnitType::TransportShip
            && self.projectiles.iter().any(|projectile| {
                projectile.kind == crate::game::ProjectileKind::Shell
                    && projectile.target_fleet_id == Some(target_id)
            })
        {
            return;
        }
        let Some(state) = self.fleets[source_index].warship.as_ref() else {
            return;
        };
        if state.reload_ticks > 0 {
            return;
        }
        let veterancy = state.veterancy;
        let src_tile = self.fleets[source_index].current_tile;
        let dst_tile = self.fleets[target_index].current_tile;
        let owner_id = self.fleets[source_index].owner_id;
        let target_owner = self.fleets[target_index].owner_id;
        let damage = 625.0 * (1.0 + f64::from(veterancy) * 0.2);
        if let Some(state) = self.fleets[source_index].warship.as_mut() {
            state.reload_ticks = WARSHIP_RELOAD_TICKS;
        }
        let id = self.state.next_projectile_id;
        self.state.next_projectile_id = self.state.next_projectile_id.wrapping_add(1).max(1);
        self.projectiles.push(crate::game::Projectile {
            id,
            kind: crate::game::ProjectileKind::Shell,
            owner_id,
            src_tile,
            dst_tile,
            path: std::sync::Arc::new(crate::pathfinding::bresenham_line(
                src_tile,
                dst_tile,
                self.state.map.width,
            )),
            path_cursor: 0,
            steps_per_tick: 3,
            active: true,
            source_fleet_id: Some(source_id),
            target_fleet_id: Some(target_id),
            damage,
            expires_at_tick: self.state.tick.saturating_add(50),
        });
        self.state.events.push(crate::game::GameEvent::NavalShot {
            owner_id,
            target_owner,
            source_fleet_id: source_id,
            target_fleet_id: target_id,
            tile: src_tile,
            target_tile: dst_tile,
            damage,
        });
    }
}

fn deterministic_mix(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

fn deterministic_patrol_tile(
    map: &crate::map::GameMap,
    water: &crate::water_components::WaterComponents,
    center: u32,
    fleet_id: u64,
    cycle: u32,
) -> Option<u32> {
    let width = map.width;
    if width == 0 || center >= width.saturating_mul(map.height) {
        return None;
    }
    let (cx, cy) = (center % width, center / width);
    let component = water.component_of(center);
    for attempt in 0..24u64 {
        let random = deterministic_mix(fleet_id ^ u64::from(cycle).rotate_left(23) ^ attempt);
        let span = u64::from(WARSHIP_PATROL_RANGE) + 1;
        let dx = (random % span) as i32 - (WARSHIP_PATROL_RANGE / 2) as i32;
        let dy = ((random >> 32) % span) as i32 - (WARSHIP_PATROL_RANGE / 2) as i32;
        let x = cx as i32 + dx;
        let y = cy as i32 + dy;
        if !map.is_valid_coord(x, y) {
            continue;
        }
        let tile = y as u32 * width + x as u32;
        if map.terrain[tile as usize].is_water() && water.component_of(tile) == component {
            return Some(tile);
        }
    }
    Some(center)
}

#[cfg(test)]
mod tests {
    use super::SowEngine;
    use crate::execution::{AttackExecution, PrioritizedTile, fractional_extra_tiles_milli};
    use crate::game::{GameEvent, GameState, UnitType};
    use crate::game_config::GameConfig;
    use crate::map::MapTile;
    use crate::player::{Player, PlayerType};
    use crate::protocol::Team;
    use crate::warp_fleet::WarpFleet;
    use crate::water_components::WaterComponents;
    use std::collections::BinaryHeap;

    #[test]
    fn capturing_a_trade_ship_pays_its_bounty_once() {
        let config = GameConfig::default();
        let mut state = GameState::new(1, 32, 32, config.clone());
        state.phase = crate::game::GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x20));
        for (id, name) in [(1, "Attacker"), (2, "Merchant owner")] {
            state.register_player(Player::new_human(id, name.into(), [1.0; 3], &config));
        }
        let port_tile = 10 * 32 + 10;
        for y in 10..12 {
            for x in 10..12 {
                state.map.terrain[(y * 32 + x) as usize] = MapTile::from_byte(0x80);
            }
        }
        let water = WaterComponents::compute(&state.map, |_| {});
        let mut engine = SowEngine::new(state, water);
        engine.buildings.push(crate::building::Building {
            id: 1,
            owner_id: 1,
            tile_idx: port_tile,
            kind: crate::game::BuildingKind::Port,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        let water_tile = 9 * 32 + 10;
        engine.add_fleet(WarpFleet::new(
            10,
            1,
            0,
            UnitType::Warship,
            UnitType::Warship.max_health(),
            (water_tile, water_tile),
            Vec::new(),
        ));
        engine.add_fleet(WarpFleet::new(
            20,
            2,
            1,
            UnitType::TradeShip,
            UnitType::TradeShip.max_health(),
            (water_tile, water_tile),
            Vec::new(),
        ));
        let gold_before = engine.state.player(1).unwrap().gold;

        engine.pursue_or_capture_trade_ship(0, 1);
        engine.pursue_or_capture_trade_ship(0, 1);

        assert_eq!(engine.state.player(1).unwrap().gold, gold_before + 10.0);
        assert_eq!(engine.fleets[1].owner_id, 1);
        assert_eq!(
            engine
                .state
                .events
                .iter()
                .filter(|event| matches!(event, GameEvent::TradeShipCaptured { .. }))
                .count(),
            1
        );
    }

    fn invasion_in_transit(original_target: u16) -> (SowEngine, u32) {
        let mut state = GameState::new(9, 20, 8, GameConfig::default());
        state.phase = crate::game::GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x20));
        for id in 1..=4 {
            let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &state.config);
            player.team = Some(if id <= 2 { Team::BLUE } else { Team::RED });
            player.troops = 10_000.0;
            player.max_troops = 20_000.0;
            state.register_player(player);
        }
        for (x, y, owner) in [
            (1, 2, 1),
            (2, 2, original_target), // An unrelated, existing land front.
            (12, 2, original_target),
            (13, 2, original_target),
            (14, 2, original_target),
            (12, 3, 2),
            (13, 3, 2),
            (1, 5, 4),
        ] {
            state.map.terrain[(y * 20 + x) as usize] = MapTile::from_byte(0x80);
            state.set_tile_owner(x, y, owner);
        }
        state.map.compute_shorelines();
        let water = WaterComponents::compute(&state.map, |_| {});
        let mut engine = SowEngine::new(state, water);
        let landing = 2 * 20 + 12;
        engine.apply_intents(&[crate::protocol::StampedIntent {
            player_id: 1,
            intent: crate::protocol::GameplayIntent::LaunchFleet {
                target_tile: landing,
                troops: Some(1_000.0),
            },
        }]);
        assert_eq!(
            engine.fleets.len(),
            1,
            "launch must target a legal enemy/neutral shore"
        );
        assert_eq!(engine.fleets[0].dst_tile, landing);
        (engine, landing)
    }

    #[test]
    fn teams_betrayal_allows_fleet_launch_only_during_retaliation() {
        let mut state = GameState::new(9, 20, 8, GameConfig::default());
        state.phase = crate::game::GamePhase::Playing;
        state.config.game_mode = "Teams".to_string();
        state.map.terrain.fill(MapTile::from_byte(0x20));
        for id in [1, 2] {
            let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &state.config);
            player.team = Some(Team::BLUE);
            player.troops = 10_000.0;
            state.register_player(player);
        }
        for (x, y, owner) in [(1, 2, 1), (12, 2, 2), (13, 2, 2)] {
            state.map.terrain[(y * 20 + x) as usize] = MapTile::from_byte(0x80);
            state.set_tile_owner(x, y, owner);
        }
        state.map.compute_shorelines();
        let water = WaterComponents::compute(&state.map, |_| {});
        let mut engine = SowEngine::new(state, water);
        let launch = || crate::protocol::GameplayIntent::LaunchFleet {
            target_tile: 2 * 20 + 12,
            troops: Some(1_000.0),
        };

        engine.apply_intents(&[crate::protocol::StampedIntent {
            player_id: 1,
            intent: launch(),
        }]);
        assert!(engine.fleets.is_empty());

        engine
            .state
            .player_mut(1)
            .unwrap()
            .betrayal_retaliation_ticks = 1;
        engine.apply_intents(&[crate::protocol::StampedIntent {
            player_id: 1,
            intent: launch(),
        }]);
        assert_eq!(engine.fleets.len(), 1);
        assert_eq!(engine.fleets[0].target_owner, 2);
    }

    fn finish_invasion(engine: &mut SowEngine) {
        for _ in 0..200 {
            engine.state.tick += 1;
            engine.execute_fleets();
            if engine.fleets.is_empty() {
                return;
            }
        }
        panic!("transport never arrived");
    }

    #[test]
    fn changed_landing_owner_never_retargets_the_invasion() {
        for original_target in [0, 3] {
            for new_owner in [2, 4] {
                let (mut engine, landing) = invasion_in_transit(original_target);
                engine.state.set_tile_owner(12, 2, new_owner);
                finish_invasion(&mut engine);
                assert_eq!(engine.state.map.owner_id(12, 2), 1);
                assert!(engine.state.events.iter().any(|event| matches!(event,
                    GameEvent::TileCaptured { x: 12, y: 2, previous_owner, .. }
                    if *previous_owner == new_owner
                )));
                assert!(
                    engine
                        .attacks
                        .iter()
                        .all(|attack| attack.target_owner == original_target)
                );
                if original_target == 0 {
                    assert_eq!(engine.attacks.len(), 1);
                    let attack = &engine.attacks[0];
                    assert_eq!(attack.troops, 1_000.0);
                    assert_eq!(attack.to_conquer.len(), 1);
                    assert_eq!(
                        attack.to_conquer.peek().map(|tile| (tile.x, tile.y)),
                        Some((13, 2))
                    );
                } else {
                    assert!(engine.attacks.is_empty());
                    assert!(!engine.state.player(3).unwrap().alive);
                    assert_eq!(engine.state.player(3).unwrap().tile_count, 0);
                }
                assert!(engine.state.player(new_owner).unwrap().alive);
                assert_eq!(engine.state.map.owner_id(landing % 20, landing / 20), 1);
                for _ in 0..200 {
                    engine.state.tick += 1;
                    engine.execute_combat();
                }
                assert_eq!(engine.state.map.owner_id(12, 3), 2);
                assert_eq!(engine.state.map.owner_id(13, 3), 2);
                assert_eq!(
                    engine.state.map.owner_id(2, 2),
                    if original_target == 0 { 0 } else { 1 }
                );
                if original_target == 3 {
                    assert!(!engine.state.player(3).unwrap().alive);
                }
            }
        }
    }

    #[test]
    fn landing_without_original_target_neighbors_refunds_instead_of_using_a_distant_front() {
        for original_target in [0, 3] {
            let (mut engine, _) = invasion_in_transit(original_target);
            for x in 12..=14 {
                engine.state.set_tile_owner(x, 2, 2);
            }
            finish_invasion(&mut engine);
            assert_eq!(engine.state.map.owner_id(12, 2), 1);
            assert_eq!(engine.state.map.owner_id(2, 2), original_target);
            assert!(engine.attacks.is_empty());
            assert_eq!(engine.state.player(1).unwrap().troops, 10_000.0);
        }
    }

    #[test]
    fn allied_dead_or_missing_original_target_refunds_the_landed_troops() {
        for status in ["allied", "same_team", "dead", "missing"] {
            let (mut engine, _) = invasion_in_transit(3);
            match status {
                "allied" => engine.state.player_mut(3).unwrap().alliances.push(1),
                "same_team" => engine.state.player_mut(3).unwrap().team = Some(Team::BLUE),
                "dead" => engine.state.player_mut(3).unwrap().alive = false,
                "missing" => engine.state.player_lookup[3] = None,
                _ => unreachable!(),
            }
            finish_invasion(&mut engine);
            assert_eq!(engine.state.map.owner_id(12, 2), 1, "{status}");
            assert_eq!(engine.state.map.owner_id(13, 2), 3, "{status}");
            assert!(engine.attacks.is_empty(), "{status}");
            assert_eq!(engine.state.player(1).unwrap().troops, 10_000.0, "{status}");
        }
    }

    #[test]
    fn new_landing_stays_separate_from_an_existing_land_attack() {
        let (mut engine, _) = invasion_in_transit(3);
        for x in 10..17 {
            engine.state.map.terrain[(5 * 20 + x) as usize] = MapTile::from_byte(0x80);
            engine.state.set_tile_owner(x, 5, 3);
        }
        engine.apply_intents(&[crate::protocol::StampedIntent {
            player_id: 1,
            intent: crate::protocol::GameplayIntent::Attack(crate::protocol::AttackIntent {
                target_owner: 3,
                troops: Some(500.0),
                target_tile: None,
            }),
        }]);
        assert_eq!(engine.attacks.len(), 1);
        finish_invasion(&mut engine);
        assert_eq!(engine.attacks.len(), 2);
        assert_eq!(engine.attacks[0].troops, 500.0);
        assert_eq!(engine.attacks[1].troops, 1_000.0);
        assert!(
            engine.attacks[1]
                .to_conquer
                .iter()
                .all(|tile| (tile.x, tile.y) == (13, 2))
        );
    }

    #[test]
    fn destination_captured_by_the_sender_keeps_the_existing_return_penalty() {
        let (mut engine, _) = invasion_in_transit(3);
        engine.state.set_tile_owner(12, 2, 1);
        finish_invasion(&mut engine);
        assert!(engine.attacks.is_empty());
        assert_eq!(engine.state.player(1).unwrap().troops, 9_750.0);
    }

    #[test]
    fn naval_landing_can_finish_and_share_the_force_only_once() {
        let width = 64;
        let landing = 10 * width + 10;
        let mut state = GameState::new(
            5,
            width,
            32,
            GameConfig {
                random_spawn: true,
                tick_rate_ms: 100.0,
                global_speed_multiplier: 0.0,
                ..Default::default()
            },
        );
        state.phase = crate::game::GamePhase::Playing;
        state.tick = 1_800;
        state.map.terrain.fill(MapTile::from_byte(0x80));
        for id in 1..=4 {
            let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &state.config);
            player.max_troops = 20_000.0;
            state.register_player(player);
        }
        state.player_mut(4).unwrap().troops = 0.0;
        for (x, y, owner) in [
            (9, 10, 1),
            (19, 10, 3),
            (29, 10, 4),
            (10, 10, 2),
            (11, 10, 2),
            (18, 10, 2),
        ] {
            state.set_tile_owner(x, y, owner);
        }
        for index in 0..10 {
            state.set_tile_owner(24 + index * 3, 20, 2);
        }

        let mut engine = SowEngine::new(state, WaterComponents::default());
        for (id, owner_id, troops, target_tile) in
            [(10, 1, 300.0, (11, 10)), (11, 3, 300.0, (18, 10))]
        {
            engine.add_attack(AttackExecution {
                id,
                owner_id,
                target_owner: 2,
                created_tick: 0,
                troops,
                to_conquer: BinaryHeap::from([PrioritizedTile {
                    priority: 0,
                    insert_seq: 0,
                    x: target_tile.0,
                    y: target_tile.1,
                }]),
                insert_seq_counter: 1,
                rng: wyrand::WyRand::new(id),
                retreating: false,
                landed: false,
                focus: None,
            });
        }
        engine.add_fleet(WarpFleet::new(
            1,
            1,
            2,
            UnitType::TransportShip,
            600.0,
            (3, landing),
            vec![landing],
        ));
        engine.add_fleet(WarpFleet::new(
            2,
            4,
            2,
            UnitType::TransportShip,
            50.0,
            (4, landing),
            vec![4, landing],
        ));

        engine.execute_fleets();

        assert!(!engine.state.player(2).unwrap().alive);
        assert_eq!(engine.state.player(1).unwrap().tile_count, 11);
        assert_eq!(engine.state.player(3).unwrap().tile_count, 4);
        assert_eq!(engine.state.player(1).unwrap().kills, 1);
        assert_eq!(engine.state.player(3).unwrap().assists, 1);
        assert_eq!(engine.state.player(4).unwrap().troops, 50.0);
        assert!(engine.attacks.is_empty());
        assert!(engine.fleets.is_empty());
        let captures = engine
            .state
            .events
            .iter()
            .filter_map(GameEvent::tile_capture_summary)
            .filter(|capture| capture.previous_owner == 2)
            .collect::<Vec<_>>();
        assert_eq!(
            captures
                .iter()
                .filter(|capture| capture.new_owner == 1)
                .map(|capture| capture.tile_count)
                .sum::<u32>(),
            10
        );
        assert_eq!(
            captures
                .iter()
                .filter(|capture| capture.new_owner == 3)
                .map(|capture| capture.tile_count)
                .sum::<u32>(),
            3
        );
        assert_eq!(
            engine
                .state
                .events
                .iter()
                .filter(|event| matches!(event, GameEvent::PlayerEliminated { player_id: 2, .. }))
                .count(),
            1
        );
    }

    #[test]
    fn naval_landing_on_neutral_shore_can_finish_adjacent_small_enemy() {
        let width = 64;
        let landing = 10 * width + 10;
        let mut state = GameState::new(
            5,
            width,
            32,
            GameConfig {
                random_spawn: true,
                tick_rate_ms: 100.0,
                global_speed_multiplier: 0.0,
                ..Default::default()
            },
        );
        state.phase = crate::game::GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x80));
        for id in 1..=2 {
            let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &state.config);
            player.troops = 1_000.0;
            player.max_troops = 20_000.0;
            state.register_player(player);
        }
        state.set_tile_owner(9, 10, 1);
        for (x, y) in [
            (11, 10),
            (20, 20),
            (22, 20),
            (24, 20),
            (26, 20),
            (28, 20),
            (30, 20),
            (32, 20),
        ] {
            state.set_tile_owner(x, y, 2);
        }

        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine.add_fleet(WarpFleet::new(
            1,
            1,
            2,
            UnitType::TransportShip,
            600.0,
            (3, landing),
            vec![landing],
        ));
        engine.add_fleet(WarpFleet::new(
            2,
            1,
            2,
            UnitType::TransportShip,
            50.0,
            (4, landing),
            vec![landing],
        ));

        engine.execute_fleets();

        assert_eq!(engine.state.map.owner_id(10, 10), 1);
        assert!(!engine.state.player(2).unwrap().alive);
        assert_eq!(engine.state.player(2).unwrap().tile_count, 0);
        assert_eq!(engine.state.player(1).unwrap().tile_count, 10);
        assert_eq!(engine.state.player(1).unwrap().kills, 1);
        assert!(engine.attacks.is_empty());
        assert!(engine.fleets.is_empty());
        assert_eq!(
            engine
                .state
                .events
                .iter()
                .filter(|event| matches!(event, GameEvent::TransportShipLanded { owner_id: 1, .. }))
                .count(),
            1
        );
        assert_eq!(
            engine
                .state
                .events
                .iter()
                .filter(|event| matches!(event, GameEvent::PlayerEliminated { player_id: 2, .. }))
                .count(),
            1
        );
    }

    #[test]
    fn explicit_campaign_assault_preserves_its_friendly_target_exception() {
        let (mut engine, _) = invasion_in_transit(3);
        engine.state.player_mut(3).unwrap().alliances.push(1);
        engine.campaign_assault = Some(crate::engine::CampaignAssaultState {
            root_target: 3,
            team: Team::BLUE,
            include_allies: false,
            preserve_relation: true,
            hold_last_tile: false,
            capacity_ratio: 1.0,
            interval_ticks: 6_000,
            next_tick: 6_000,
            phase_index: 0,
            attacker_ids: vec![1],
            target_ids: vec![3],
            wave_index: 0,
            cycle_released_troops: Default::default(),
            target_last_dispatched_wave: Default::default(),
            focus_targets: Default::default(),
            reserve_spawned: false,
        });
        finish_invasion(&mut engine);
        assert_eq!(engine.attacks.len(), 1);
        assert_eq!(engine.attacks[0].target_owner, 3);
        assert_eq!(engine.attacks[0].troops, 1_000.0);
    }

    #[test]
    fn landing_on_last_tile_records_one_defeat_for_the_fleet_owner() {
        for has_other_tile in [false, true] {
            let mut state = GameState::new(
                1,
                5,
                3,
                GameConfig {
                    random_spawn: true,
                    ..Default::default()
                },
            );
            state.map.terrain.fill(MapTile::from_byte(0x20));
            for id in [1, 2] {
                let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &state.config);
                // The victim's gold is the bounty.
                player.gold = if id == 2 { 300.0 } else { 0.0 };
                player.has_spawned = true;
                state.register_player(player);
            }
            for (x, y, owner) in [(0, 1, 1), (4, 1, 2)] {
                state.map.terrain[(y * 5 + x) as usize] = MapTile::from_byte(0xC0);
                state.set_tile_owner(x, y, owner);
            }
            if has_other_tile {
                for (x, y) in (0..5).map(|x| (x, 0)).chain((0..4).map(|x| (x, 2))) {
                    state.map.terrain[(y * 5 + x) as usize] = MapTile::from_byte(0xC0);
                    state.set_tile_owner(x, y, 2);
                }
            }
            let mut engine = SowEngine::new(state, WaterComponents::default());
            // The route is already at its final shore tile; exercise the real landing path.
            engine.add_fleet(WarpFleet::new(
                1,
                1,
                2,
                UnitType::TransportShip,
                50.0,
                (5, 9),
                vec![9],
            ));
            engine.execute_fleets();
            let gold_after_landing = engine.state.player(1).unwrap().gold;
            engine.execute_fleets();

            let killer = engine.state.player(1).unwrap();
            let victim = engine.state.player(2).unwrap();
            assert_eq!(engine.state.map.owner_id(4, 1), 1);
            assert_eq!(victim.alive, has_other_tile);
            assert_eq!(victim.deaths, u32::from(!has_other_tile));
            assert_eq!(killer.kills, u32::from(!has_other_tile));
            assert_eq!(killer.gold, gold_after_landing);
            assert_eq!(killer.gold > 0.0, !has_other_tile);
            let defeats = engine
                .state
                .events
                .iter()
                .filter_map(|event| match event {
                    GameEvent::PlayerEliminated {
                        player_id,
                        conqueror_id,
                        elimination_x,
                        elimination_y,
                        ..
                    } => Some((*player_id, *conqueror_id, *elimination_x, *elimination_y)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(
                defeats,
                if has_other_tile {
                    vec![]
                } else {
                    vec![(2, 1, 4, 1)]
                }
            );
            assert!(engine.fleets.is_empty());
        }
    }

    #[test]
    fn enclosure_eliminations_are_credited_once_and_never_capture_teammates() {
        for by_fleet in [false, true] {
            for same_team in [false, true] {
                let mut state = GameState::new(
                    1,
                    5,
                    5,
                    GameConfig {
                        random_spawn: true,
                        global_speed_multiplier: 100.0,
                        ..Default::default()
                    },
                );
                state.map.terrain.fill(MapTile::from_byte(0x20));

                for (id, team) in [
                    (1, Team::BLUE),
                    (2, if same_team { Team::BLUE } else { Team::RED }),
                ] {
                    let mut player =
                        Player::new_human(id, format!("P{id}"), [1.0; 3], &state.config);
                    // The victim's gold is the bounty.
                    player.gold = if id == 2 { 300.0 } else { 0.0 };
                    player.has_spawned = true;
                    player.team = Some(team);
                    state.register_player(player);
                }

                // P1 surrounds P2 except for one P2 land tile to be captured.
                // Capturing the victim's tile triggers OpenFront's check.
                for y in 1..=3 {
                    for x in 1..=3 {
                        if (x, y) != (2, 1) && (x, y) != (2, 2) {
                            state.map.terrain[(y * 5 + x) as usize] = MapTile::from_byte(0x80);
                            state.set_tile_owner(x, y, 1);
                        }
                    }
                }
                state.map.terrain[2 * 5 + 2] = MapTile::from_byte(0x80);
                state.set_tile_owner(2, 2, 2);
                state.map.terrain[1 * 5 + 2] = MapTile::from_byte(0x80); // (x=2, y=1): row-major
                state.set_tile_owner(2, 1, 2);
                state.map.compute_shorelines();

                let mut engine = SowEngine::new(state, WaterComponents::default());
                if same_team {
                    // A direct defender change triggers the enclosure check,
                    // which must leave the still-owned core with its teammate.
                    let (_, change) = engine.state.set_tile_owner_for_execution(2, 1, 1);
                    assert!(
                        engine
                            .annex_enclosed_components(change.into_iter().collect())
                            .is_empty()
                    );
                } else if by_fleet {
                    // The fleet is already at the victim-owned landing tile.
                    engine.add_fleet(WarpFleet::new(
                        1,
                        1,
                        2,
                        UnitType::TransportShip,
                        100.0,
                        (5, 7),
                        vec![7],
                    ));
                    engine.execute_fleets();
                    engine.execute_fleets();
                } else {
                    engine.add_attack(AttackExecution {
                        landed: false,
                        id: 1,
                        owner_id: 1,
                        target_owner: 2,
                        created_tick: 0,
                        troops: 100_000.0,
                        to_conquer: BinaryHeap::from([PrioritizedTile {
                            priority: 0,
                            insert_seq: 0,
                            x: 2,
                            y: 1,
                        }]),
                        insert_seq_counter: 1,
                        rng: wyrand::WyRand::new(1),
                        retreating: false,
                        focus: None,
                    });
                    engine.execute_combat();
                    engine.execute_combat();
                }

                let eliminated = !same_team;
                assert_eq!(engine.state.map.owner_id(2, 1), 1);
                assert_eq!(
                    engine.state.map.owner_id(2, 2),
                    if eliminated { 1 } else { 2 }
                );
                let attacker = engine.state.player(1).unwrap();
                let victim = engine.state.player(2).unwrap();
                assert_eq!(victim.alive, !eliminated);
                assert_eq!(victim.deaths, u32::from(eliminated));
                assert_eq!(attacker.kills, u32::from(eliminated));
                assert_eq!(attacker.gold > 0.0, eliminated);

                let defeats = engine
                    .state
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        GameEvent::PlayerEliminated {
                            player_id,
                            conqueror_id,
                            elimination_x,
                            elimination_y,
                            ..
                        } => Some((*player_id, *conqueror_id, *elimination_x, *elimination_y)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(
                    defeats,
                    if eliminated {
                        vec![if by_fleet { (2, 1, 2, 2) } else { (2, 1, 2, 1) }]
                    } else {
                        vec![]
                    },
                    "by_fleet={by_fleet}, same_team={same_team}"
                );
            }
        }
    }

    #[test]
    fn land_and_fleet_conquests_annex_a_sealed_multi_tile_region() {
        const W: u32 = 7;
        for by_fleet in [false, true] {
            let mut state = GameState::new(
                2,
                W,
                W,
                GameConfig {
                    random_spawn: true,
                    global_speed_multiplier: 100.0,
                    ..Default::default()
                },
            );
            state.map.terrain.fill(MapTile::from_byte(0x20));
            for (id, team) in [(1, Team::BLUE), (2, Team::RED)] {
                let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &state.config);
                // The victim's gold is the bounty.
                player.gold = if id == 2 { 300.0 } else { 0.0 };
                player.has_spawned = true;
                player.team = Some(team);
                state.register_player(player);
            }

            // P1 owns the ring except for one coastal landing tile. P2 owns
            // that tile and the connected inland 2x2 enclave; taking the
            // victim's tile triggers the same owner check as OpenFront.
            for y in 1..=4 {
                for x in 1..=4 {
                    let enclave = (2..=3).contains(&x) && (2..=3).contains(&y);
                    if !enclave && (x, y) != (2, 1) {
                        state.map.terrain[(y * W + x) as usize] = MapTile::from_byte(0x80);
                        state.set_tile_owner(x, y, 1);
                    }
                }
            }
            for y in 2..=3 {
                for x in 2..=3 {
                    state.map.terrain[(y * W + x) as usize] = MapTile::from_byte(0x80);
                    state.set_tile_owner(x, y, 2);
                }
            }
            state.map.terrain[W as usize + 2] = MapTile::from_byte(0x80);
            state.set_tile_owner(2, 1, 2);
            state.map.compute_shorelines();

            let mut engine = SowEngine::new(state, WaterComponents::default());
            if by_fleet {
                let gap = W + 2;
                engine.add_fleet(WarpFleet::new(
                    1,
                    1,
                    2,
                    UnitType::TransportShip,
                    100.0,
                    (5, gap),
                    vec![gap],
                ));
                engine.execute_fleets();
            } else {
                engine.add_attack(AttackExecution {
                    landed: false,
                    id: 1,
                    owner_id: 1,
                    target_owner: 2,
                    created_tick: 0,
                    troops: 100_000.0,
                    to_conquer: BinaryHeap::from([PrioritizedTile {
                        priority: 0,
                        insert_seq: 0,
                        x: 2,
                        y: 1,
                    }]),
                    insert_seq_counter: 1,
                    rng: wyrand::WyRand::new(2),
                    retreating: false,
                    focus: None,
                });
                engine.execute_combat();
            }

            for y in 2..=3 {
                for x in 2..=3 {
                    assert_eq!(engine.state.map.owner_id(x, y), 1, "by_fleet={by_fleet}");
                }
            }
            assert_eq!(engine.state.player(2).unwrap().tile_count, 0);
            assert_eq!(engine.state.player(2).unwrap().deaths, 1);
            assert_eq!(engine.state.player(1).unwrap().kills, 1);
            assert_eq!(engine.state.player(1).unwrap().gold, 300.0);
            assert_eq!(
                engine
                    .state
                    .events
                    .iter()
                    .filter_map(GameEvent::tile_capture_summary)
                    .map(|capture| capture.tile_count as usize)
                    .sum::<usize>(),
                5,
                "the gap and four enclave tiles must each be credited once"
            );
            assert_eq!(
                engine
                    .state
                    .events
                    .iter()
                    .filter(|event| matches!(
                        event,
                        GameEvent::PlayerEliminated { player_id: 2, .. }
                    ))
                    .count(),
                1,
                "enclosed transfers must eliminate the defender once"
            );
        }
    }

    fn enclosure_fixture(case: &str) -> (SowEngine, (u32, u32), (u32, u32)) {
        const W: u32 = 7;
        let mut state = GameState::new(
            3,
            W,
            W,
            GameConfig {
                random_spawn: true,
                ..Default::default()
            },
        );
        let mut captor = if case == "vanilla" {
            Player::new_bot(1, "Tribe".into(), [1.0; 3], &state.config)
        } else {
            Player::new_human(1, "Captor".into(), [1.0; 3], &state.config)
        };
        let mut victim = Player::new_human(2, "Victim".into(), [1.0; 3], &state.config);
        if case == "same-team" {
            captor.team = Some(Team::BLUE);
            victim.team = Some(Team::BLUE);
        } else if case == "allied" {
            captor.alliances.push(2);
        }
        state.register_player(captor);
        state.register_player(victim);
        if case == "multiple-captors" {
            state.register_player(Player::new_human(
                3,
                "Other captor".into(),
                [1.0; 3],
                &state.config,
            ));
        }

        let (gap, core) = if case == "map-edge" {
            state.map.terrain.fill(MapTile::from_byte(0x80));
            state.set_tile_owner(0, 3, 2);
            for (x, y) in state.map.neighbors(0, 3) {
                if (x, y) != (1, 3) {
                    state.set_tile_owner(x, y, 1);
                }
            }
            ((1, 3), (0, 3))
        } else {
            state.map.terrain.fill(MapTile::from_byte(0x20));
            let gap = if case == "water-boundary" {
                (1, 2)
            } else {
                (2, 1)
            };
            for y in 1..=4 {
                for x in 1..=4 {
                    let core_tile = (2..=3).contains(&x) && (2..=3).contains(&y);
                    if core_tile || (x, y) == gap {
                        continue;
                    }
                    if case == "open-neutral" && (x, y) == (3, 1) {
                        state.map.terrain[(y * W + x) as usize] = MapTile::from_byte(0x80);
                        continue;
                    }
                    let water_boundary = case == "water-boundary" && (x, y) == (2, 1);
                    state.map.terrain[(y * W + x) as usize] =
                        MapTile::from_byte(if water_boundary { 0x20 } else { 0x80 });
                    if water_boundary {
                        continue;
                    }
                    state.set_tile_owner(
                        x,
                        y,
                        if case == "multiple-captors" && (x, y) == (1, 2) {
                            3
                        } else {
                            1
                        },
                    );
                }
            }
            for y in 2..=3 {
                for x in 2..=3 {
                    state.map.terrain[(y * W + x) as usize] = MapTile::from_byte(0x80);
                    state.set_tile_owner(x, y, 2);
                }
            }
            state.map.terrain[(gap.1 * W + gap.0) as usize] = MapTile::from_byte(0x80);
            (gap, (2, 2))
        };
        state.map.compute_shorelines();
        (SowEngine::new(state, WaterComponents::default()), gap, core)
    }

    #[test]
    fn open_coastal_edge_mixed_captor_and_allied_regions_are_not_annexed() {
        for case in [
            "open-neutral",
            "water-boundary",
            "map-edge",
            "multiple-captors",
            "same-team",
            "allied",
        ] {
            for direct_loss in [false, true] {
                let (mut engine, gap, core) = enclosure_fixture(case);
                let trigger = if direct_loss {
                    engine.state.map.terrain[5 * 7 + 5] = MapTile::from_byte(0x80);
                    engine.state.set_tile_owner(5, 5, 2);
                    engine.state.set_tile_owner_for_execution(5, 5, 1).1
                } else {
                    None
                };
                let (_, close_gap) = engine.state.set_tile_owner_for_execution(gap.0, gap.1, 1);
                engine.annex_enclosed_components(trigger.into_iter().chain(close_gap).collect());
                assert_eq!(
                    engine.state.map.owner_id(core.0, core.1),
                    2,
                    "invalid enclosure was annexed: {case}, direct_loss={direct_loss}"
                );
            }
        }
    }

    #[test]
    fn neutral_land_and_fleet_closures_annex_all_player_types_once() {
        use crate::game_config::BotDifficulty::{Terminator, Vanilla};

        for difficulty in [Vanilla, Terminator] {
            for victim_type in [PlayerType::Human, PlayerType::Nation, PlayerType::Bot] {
                for by_fleet in [false, true] {
                    let (mut engine, gap, _) = enclosure_fixture("vanilla");
                    engine.state.phase = crate::game::GamePhase::Playing;
                    engine.state.config.bot_difficulty = difficulty;
                    engine.state.config.global_speed_multiplier = 100.0;
                    engine.state.player_mut(1).unwrap().gold = 0.0;
                    engine.state.player_mut(2).unwrap().player_type = victim_type;
                    engine.state.player_mut(2).unwrap().gold = 300.0;
                    if by_fleet {
                        let tile = gap.1 * engine.state.map.width + gap.0;
                        engine.add_fleet(WarpFleet::new(
                            1,
                            1,
                            0,
                            UnitType::TransportShip,
                            100.0,
                            (5, tile),
                            vec![tile],
                        ));
                        engine.execute_fleets();
                    } else {
                        engine.add_attack(AttackExecution {
                            landed: false,
                            id: 1,
                            owner_id: 1,
                            target_owner: 0,
                            created_tick: 0,
                            troops: 100_000.0,
                            to_conquer: BinaryHeap::from([PrioritizedTile {
                                priority: 0,
                                insert_seq: 0,
                                x: gap.0,
                                y: gap.1,
                            }]),
                            insert_seq_counter: 1,
                            rng: wyrand::WyRand::new(2),
                            retreating: false,
                            focus: None,
                        });
                        engine.execute_combat();
                    }
                    for y in 2..=3 {
                        for x in 2..=3 {
                            assert_eq!(engine.state.map.owner_id(x, y), 1);
                        }
                    }
                    let victim = engine.state.player(2).unwrap();
                    assert!(
                        !victim.alive,
                        "{difficulty:?}/{victim_type:?}/fleet={by_fleet}"
                    );
                    assert_eq!(victim.tile_count, 0);
                    assert_eq!(victim.deaths, 1);
                    let captor = engine.state.player(1).unwrap();
                    assert_eq!(captor.kills, 1);
                    assert_eq!(captor.gold, 300.0, "the victim's gold is the bounty");
                    assert_eq!(
                        engine
                            .state
                            .events
                            .iter()
                            .filter_map(GameEvent::tile_capture_summary)
                            .map(|capture| capture.tile_count as usize)
                            .sum::<usize>(),
                        5,
                    );
                    assert_eq!(
                        engine
                            .state
                            .events
                            .iter()
                            .filter(|event| matches!(
                                event,
                                GameEvent::PlayerEliminated { player_id: 2, .. }
                            ))
                            .count(),
                        1,
                    );
                }
            }
        }
    }

    #[test]
    fn neutral_closure_only_transfers_the_enclosed_component() {
        let (mut engine, gap, core) = enclosure_fixture("vanilla");
        engine.state.map.terrain[5 * 7 + 5] = MapTile::from_byte(0x80);
        engine.state.set_tile_owner(5, 5, 2);
        engine.state.map.compute_shorelines();
        let (_, change) = engine.state.set_tile_owner_for_execution(gap.0, gap.1, 1);

        assert!(
            engine
                .annex_enclosed_components(change.into_iter().collect())
                .is_empty()
        );
        assert_eq!(engine.state.map.owner_id(core.0, core.1), 1);
        assert_eq!(engine.state.map.owner_id(5, 5), 2);
        assert_eq!(engine.state.player(2).unwrap().tile_count, 1);
        assert!(engine.state.player(2).unwrap().alive);
        assert_eq!(engine.state.player(1).unwrap().kills, 0);
    }

    #[test]
    fn divine_right_blocks_enclave_annex_but_not_direct_tile_capture() {
        let (mut engine, gap, core) = enclosure_fixture("vanilla");
        engine.state.player_mut(2).unwrap().era_bonus =
            crate::era::EraBonus::from_cards([crate::era::Card::DivineRight].into_iter());

        let (_, close_gap) = engine.state.set_tile_owner_for_execution(gap.0, gap.1, 1);
        assert!(
            engine
                .annex_enclosed_components(close_gap.into_iter().collect())
                .is_empty()
        );
        assert_eq!(engine.state.map.owner_id(core.0, core.1), 2);
        assert!(engine.state.player(2).unwrap().alive);

        let (_, direct_capture) = engine.state.set_tile_owner_for_execution(core.0, core.1, 1);
        assert_eq!(engine.state.map.owner_id(core.0, core.1), 1);
        assert!(
            engine
                .annex_enclosed_components(direct_capture.into_iter().collect())
                .is_empty()
        );
        assert!(engine.state.player(2).unwrap().alive);
        assert!(engine.state.player(2).unwrap().tile_count > 0);
    }

    #[test]
    fn neutral_batches_are_deterministic_and_leave_unrelated_owners_alone() {
        let mut state = GameState::new(2, 15, 15, GameConfig::default());
        state.map.terrain.fill(MapTile::from_byte(0x80));
        for id in [1, 2, 65, 4095] {
            state.register_player(Player::new_human(
                id,
                format!("P{id}"),
                [1.0; 3],
                &state.config,
            ));
        }
        for (cx, cy, victim) in [(3, 3, 2), (7, 7, 4095), (11, 11, 65)] {
            for y in cy - 1..=cy + 1 {
                for x in cx - 1..=cx + 1 {
                    if victim != 65 && [(cx, cy - 1), (cx - 1, cy)].contains(&(x, y)) {
                        continue;
                    }
                    state.set_tile_owner(x, y, if (x, y) == (cx, cy) { victim } else { 1 });
                }
            }
        }
        let mut engine = SowEngine::new(state, WaterComponents::default());
        let mut changes = Vec::new();
        // Each victim is touched twice. The already sealed, unrelated owner must not be scanned.
        for (x, y) in [(7, 6), (3, 2), (6, 7), (2, 3)] {
            changes.extend(engine.state.set_tile_owner_for_execution(x, y, 1).1);
        }
        let mut reversed = engine.clone();
        let mut reverse_changes = changes.clone();
        reverse_changes.reverse();
        let eliminated = engine.annex_enclosed_components(changes.clone());
        assert_eq!(
            eliminated.iter().map(|entry| entry.0).collect::<Vec<_>>(),
            vec![2, 4095]
        );
        assert_eq!(
            reversed.annex_enclosed_components(reverse_changes),
            eliminated
        );
        assert_eq!(engine.state.events, reversed.state.events);
        assert_eq!(
            engine.state.map.owner_states(),
            reversed.state.map.owner_states()
        );
        assert_eq!(engine.state.map.owner_id(11, 11), 65);
        assert!(engine.annex_enclosed_components(changes).is_empty());
        assert_eq!(engine.state.events.len(), 2);
    }

    #[test]
    fn neutral_closure_respects_campaign_holds_and_relations() {
        for protection in ["assault", "watched", "pending", "neutral", "allied"] {
            let (mut engine, gap, core) = enclosure_fixture("vanilla");
            match protection {
                "assault" => {
                    engine.campaign_assault = Some(crate::engine::CampaignAssaultState {
                        root_target: 2,
                        team: Team::RED,
                        include_allies: true,
                        preserve_relation: false,
                        hold_last_tile: true,
                        capacity_ratio: 2.0,
                        interval_ticks: 100,
                        next_tick: 100,
                        phase_index: 1,
                        attacker_ids: vec![1],
                        target_ids: vec![2],
                        wave_index: 0,
                        cycle_released_troops: Default::default(),
                        target_last_dispatched_wave: Default::default(),
                        focus_targets: Default::default(),
                        reserve_spawned: false,
                    });
                }
                "watched" => {
                    engine.campaign_pre_defeat_targets.insert(2);
                }
                "pending" => engine.campaign_pre_defeat_pending = Some(2),
                "neutral" | "allied" => {
                    engine.campaign_relations.insert(
                        1,
                        if protection == "neutral" {
                            crate::protocol::CampaignRelation::Neutral
                        } else {
                            crate::protocol::CampaignRelation::Allied
                        },
                    );
                }
                _ => unreachable!(),
            }
            let (_, change) = engine.state.set_tile_owner_for_execution(gap.0, gap.1, 1);
            assert!(
                engine
                    .annex_enclosed_components(change.into_iter().collect())
                    .is_empty()
            );
            assert_eq!(engine.state.map.owner_id(core.0, core.1), 2, "{protection}");
            assert_eq!(
                engine.state.player(2).unwrap().tile_count,
                4,
                "{protection}"
            );

            engine.campaign_assault = None;
            engine.campaign_pre_defeat_targets.clear();
            engine.campaign_pre_defeat_pending = None;
            engine
                .campaign_relations
                .insert(1, crate::protocol::CampaignRelation::Enemy);
            let (_, change) = engine.state.set_tile_owner_for_execution(core.0, core.1, 1);
            assert_eq!(
                engine
                    .annex_enclosed_components(change.into_iter().collect())
                    .len(),
                1
            );
            assert_eq!(engine.state.player(2).unwrap().tile_count, 0);
        }
    }

    #[test]
    fn losing_land_rechecks_the_victims_other_enclosed_regions() {
        const W: u32 = 11;
        let mut state = GameState::new(2, W, W, GameConfig::default());
        state.map.terrain.fill(MapTile::from_byte(0x80));
        state.register_player(Player::new_human(
            1,
            "Captor".into(),
            [1.0; 3],
            &state.config,
        ));
        state.register_player(Player::new_human(
            2,
            "Victim".into(),
            [1.0; 3],
            &state.config,
        ));

        // A one-tile enclave is already sealed far from the region where the
        // victim is about to lose land.
        for y in 2..=4 {
            for x in 2..=4 {
                if (x, y) != (3, 3) {
                    state.set_tile_owner(x, y, 1);
                }
            }
        }
        state.set_tile_owner(3, 3, 2);
        state.set_tile_owner(7, 5, 2);
        state.set_tile_owner(8, 5, 2);
        state.map.compute_shorelines();

        let mut engine = SowEngine::new(state, WaterComponents::default());
        let (_, change) = engine.state.set_tile_owner_for_execution(7, 5, 1);
        engine.annex_enclosed_components(change.into_iter().collect());

        assert_eq!(engine.state.map.owner_id(3, 3), 1);
        assert_eq!(engine.state.map.owner_id(8, 5), 2);
    }

    #[test]
    fn enclosed_unowned_hole_does_not_keep_the_defenders_land_open() {
        const W: u32 = 13;
        let mut state = GameState::new(2, W, W, GameConfig::default());
        state.map.terrain.fill(MapTile::from_byte(0x80));
        state.register_player(Player::new_human(
            1,
            "Captor".into(),
            [1.0; 3],
            &state.config,
        ));
        state.register_player(Player::new_human(
            2,
            "Victim".into(),
            [1.0; 3],
            &state.config,
        ));

        for y in 2..=10 {
            for x in 2..=10 {
                if x == 2 || y == 2 || x == 10 || y == 10 {
                    state.set_tile_owner(x, y, 1);
                } else if (x, y) != (6, 6) {
                    state.set_tile_owner(x, y, 2);
                }
            }
        }
        state.set_tile_owner(11, 5, 2);
        state.map.compute_shorelines();

        let mut engine = SowEngine::new(state, WaterComponents::default());
        let (_, change) = engine.state.set_tile_owner_for_execution(11, 5, 1);
        let eliminated = engine.annex_enclosed_components(change.into_iter().collect());

        assert_eq!(engine.state.map.owner_id(6, 5), 1);
        assert_eq!(engine.state.map.owner_id(6, 6), 0);
        assert_eq!(eliminated.len(), 1);
        assert_eq!(eliminated[0].0, 2);
        assert_eq!(
            engine
                .state
                .events
                .iter()
                .filter_map(GameEvent::tile_capture_summary)
                .map(|capture| capture.tile_count as usize)
                .sum::<usize>(),
            48
        );
    }

    #[test]
    fn fractional_extra_tile_milli_threshold_is_stable() {
        // 12.499 -> threshold 499 (roll 498 adds one; 499 does not)
        assert_eq!(fractional_extra_tiles_milli(12.499, 498), 1);
        assert_eq!(fractional_extra_tiles_milli(12.499, 499), 0);
        // Very small fraction below one milli should never add.
        assert_eq!(fractional_extra_tiles_milli(7.0009, 0), 0);
        // Near-one fraction clamps to 999 max threshold.
        assert_eq!(fractional_extra_tiles_milli(3.999_999_999, 998), 1);
        assert_eq!(fractional_extra_tiles_milli(3.999_999_999, 999), 0);
    }
}
