use crate::building::{BuildingAggregate, cart_stop_gold};
use crate::engine::SowEngine;
use crate::execution::income_rates::{
    alliance_gold_per_second, alliance_troops_per_second, gold_income_per_second,
    imperial_standard_income, tafaifa_council_multiplier, trade_income_per_second,
    trade_troops_per_second, troop_income_per_second_with_era_bonus,
};
use crate::game::{GameEvent, GamePhase};

impl SowEngine {
    fn execute_land_trade_arrivals(&mut self) {
        if !self.state.config.railways_enabled {
            return;
        }
        use std::cmp::Reverse;
        let tick = self.state.tick;
        let mut updated_links: Option<Vec<crate::building::RailwayLink>> = None;
        let mut refiled: Vec<usize> = Vec::new();
        while let Some(&Reverse((due, index))) = self.trade_delivery_queue.peek() {
            if due > tick {
                break;
            }
            self.trade_delivery_queue.pop();
            let Some(link) = self.railway_links.get(index).cloned() else {
                continue;
            };
            let Some(mut progress) = self.trade_route_progress.get(index).copied() else {
                continue;
            };
            if progress.next_arrival_tick != due {
                continue;
            }
            let last_station = link.station_path.len().saturating_sub(1);
            if last_station == 0 {
                continue;
            }
            let station_index = usize::from(progress.next_station_index).min(last_station);
            let payable_stop = if progress.returning {
                station_index == 0 && progress.reached_destination
            } else {
                station_index > 0
            };
            let station = if payable_stop {
                self.trade_stations
                    .binary_search_by_key(&link.station_path[station_index], |station| station.id)
                    .ok()
                    .map(|index| self.trade_stations[index])
            } else {
                None
            };
            if let Some(station) = station
                && (!progress.returning || station.owner_id == link.owner_id)
            {
                let trade_bonus = self.state.player(link.owner_id).map_or(1.0, |trader| {
                    use crate::geo_entities::{District, Resource, Source};
                    trader.leader.resource_bonus_multiplier(
                        Source::District(District::TradingPost),
                        Resource::Gold,
                    )
                });
                // Cart cargo skips the building totals, so a recovering post or stop is held
                // back here.
                let recovery = self
                    .building_recovery(link.from_building_id)
                    .min(self.building_recovery(station.id));
                let gold = cart_stop_gold(station.kind, &link, &self.state.config)
                    * trade_bonus
                    * recovery;
                if gold > 0.0
                    && let Some(owner) = self
                        .state
                        .player_mut(station.owner_id)
                        .filter(|owner| owner.alive && owner.tile_count > 0)
                {
                    let gold = gold * owner.era_bonus.trade_cart_gold_multiplier;
                    owner.credit_gold(gold);
                    self.state.events.push(GameEvent::LandTradeDelivered {
                        owner_id: station.owner_id,
                        tile: station.tile_idx,
                        gold,
                    });
                }
            }

            if !progress.returning {
                if station_index >= last_station {
                    progress.reached_destination = station.is_some();
                    progress.returning = true;
                    progress.from_station_index = last_station as u16;
                    progress.next_station_index = 0;
                    let (ticks, remainder) = crate::building::railway_leg_ticks(
                        &self.state.config,
                        &link,
                        last_station,
                        0,
                        7.0,
                        progress.tick_remainder_micros,
                    );
                    progress.next_arrival_tick = tick.saturating_add(ticks);
                    progress.tick_remainder_micros = remainder;
                } else {
                    progress.from_station_index = station_index as u16;
                    let next = crate::building::next_trade_stop_index(
                        &link,
                        &self.trade_stations,
                        station_index,
                    );
                    progress.next_station_index = next as u16;
                    let (ticks, remainder) = crate::building::railway_leg_ticks(
                        &self.state.config,
                        &link,
                        station_index,
                        next,
                        0.0,
                        progress.tick_remainder_micros,
                    );
                    progress.next_arrival_tick = tick.saturating_add(ticks);
                    progress.tick_remainder_micros = remainder;
                }
            } else {
                if station_index != 0 {
                    // Return trips pass stations without paying them and wake only at the TP.
                    progress.from_station_index = last_station as u16;
                    progress.next_station_index = 0;
                    let (ticks, remainder) = crate::building::railway_leg_ticks(
                        &self.state.config,
                        &link,
                        last_station,
                        0,
                        7.0,
                        progress.tick_remainder_micros,
                    );
                    progress.next_arrival_tick = tick.saturating_add(ticks);
                    progress.tick_remainder_micros = remainder;
                } else {
                    progress.reached_destination = false;

                    if let Some(pending) = self
                        .trade_route_pending
                        .get(index)
                        .filter(|pending| pending.changed)
                        .cloned()
                    {
                        self.trade_route_pending[index] = Default::default();
                        refiled.push(index);
                        if let Some(mut next) = pending.route {
                            next.opened_at = tick;
                            let next_progress = crate::building::initial_trade_route_progress(
                                &self.state,
                                &next,
                                &self.trade_stations,
                            );
                            updated_links
                                .get_or_insert_with(|| self.railway_links.as_ref().clone())
                                [index] = next;
                            self.trade_route_progress[index] = next_progress;
                            self.trade_delivery_queue
                                .push(Reverse((next_progress.next_arrival_tick, index)));
                        } else {
                            let mut inactive = link;
                            inactive.distance = 0;
                            inactive.period_ticks = 0;
                            inactive.station_path = Default::default();
                            inactive.route_path = Default::default();
                            inactive.station_path_edge_distances = Default::default();
                            inactive.station_stop_count = 0;
                            updated_links
                                .get_or_insert_with(|| self.railway_links.as_ref().clone())
                                [index] = inactive;
                            self.trade_route_progress[index] =
                                crate::building::TradeRouteProgress {
                                    next_arrival_tick: u64::MAX,
                                    ..Default::default()
                                };
                            self.railway_routes_dirty = true;
                        }
                        continue;
                    }

                    progress.returning = false;
                    progress.from_station_index = 0;
                    let next =
                        crate::building::next_trade_stop_index(&link, &self.trade_stations, 0);
                    progress.next_station_index = next as u16;
                    let (ticks, remainder) = crate::building::railway_leg_ticks(
                        &self.state.config,
                        &link,
                        0,
                        next,
                        7.0,
                        progress.tick_remainder_micros,
                    );
                    progress.next_arrival_tick = tick.saturating_add(ticks);
                    progress.tick_remainder_micros = remainder;
                }
            }
            self.trade_route_progress[index] = progress;
            self.trade_delivery_queue
                .push(Reverse((progress.next_arrival_tick, index)));
        }
        if let Some(links) = updated_links {
            self.railway_links = std::sync::Arc::new(links);
        }
        // A delivered pending route became the active one (or the link went idle): re-file
        // only those posts.
        for index in refiled {
            if let Some(link) = self.railway_links.get(index) {
                self.railway_cache
                    .reindex_post(link.from_building_id, [Some(link), None]);
            }
        }
    }

    pub(crate) fn troop_capacity(
        &self,
        player: &crate::player::Player,
        agg: BuildingAggregate,
    ) -> f64 {
        let tiles = f64::from(player.tile_count);
        let half = tiles.sqrt();
        let territory_weight = half * half.sqrt().sqrt();
        let config = &self.state.config;
        let mut capacity = config.max_troops_base
            + territory_weight * config.max_troops_scale
            + agg.city_capacity_level_weight
                * config.city_max_troops
                * player.leader.city_troop_capacity_multiplier()
            + agg.farm_capacity_level_weight * config.city_max_troops
            + agg.district_capacity_level_weight * config.district_max_troops;
        capacity *= player.era_bonus.max_troops;
        if player.player_type == crate::player::PlayerType::Bot {
            capacity /= 1.5;
        }
        if let Some(cap) = player.max_troops_cap {
            capacity = capacity.min(cap);
        }
        if let Some(cap) = self.campaign_assault_troop_caps.get(&player.id) {
            capacity = cap.max(0.0);
        }
        capacity
    }

    pub fn execute_income(&mut self) {
        if self.state.phase != GamePhase::Playing {
            return;
        }

        self.tick_captured_recovery();
        self.refresh_building_aggregates();
        self.execute_land_trade_arrivals();
        let aggs = self.building_aggregates.clone();

        let config = self.state.config.clone();
        let num_players = self.state.players.len();
        let mut trade_ships_by_player = vec![0u32; aggs.len()];
        for fleet in self.fleets.iter().filter(|fleet| {
            fleet.unit_type == crate::game::UnitType::TradeShip
                && fleet.captured_trade_return.is_none()
        }) {
            if let Some(count) = trade_ships_by_player.get_mut(usize::from(fleet.owner_id)) {
                *count = count.saturating_add(1);
            }
        }
        let tick = self.state.tick;
        let mut living_by_team = [0usize; crate::protocol::Team::MAX_TEAMS as usize];
        for player in &mut self.state.players {
            if !player.alive {
                continue;
            }
            if player.tile_count == 0 {
                player.alive = false;
                player.eliminated_tick.get_or_insert(tick);
                continue;
            }
            if let Some(team) = player.team {
                living_by_team[team.index()] += 1;
            }
        }

        for idx in 0..num_players {
            if !self.state.players[idx].alive {
                continue;
            }
            let tiles_owned = self.state.players[idx].tile_count;

            let player_id = self.state.players[idx].id;
            let agg = aggs.get(player_id as usize).copied().unwrap_or_default();
            let safe_troops = self.state.players[idx].troops.max(0.0);

            // Tribes (PlayerType::Bot) always eat the standard-bot handicap —
            // no id-based carve-out (that used to let a handful of "élite"
            // tribes dodge it by id%100, inverting the food chain).
            let is_standard_bot =
                self.state.players[idx].player_type == crate::player::PlayerType::Bot;

            let leader = self.state.players[idx].leader;
            let trade_ships = trade_ships_by_player
                .get(usize::from(player_id))
                .copied()
                .unwrap_or_default();
            let council_multiplier = tafaifa_council_multiplier(
                leader,
                crate::execution::hero_effects::living_allies_with_team_counts(
                    &self.state,
                    player_id,
                    &living_by_team,
                ),
            );
            let council_active = council_multiplier > 1.0;
            let max_tr = self.troop_capacity(&self.state.players[idx], agg);
            self.state.players[idx].max_troops = max_tr;

            let hero_gold = self.hero_gold_per_second(player_id);
            let (_, standards_troops) = imperial_standard_income(agg, leader, &config);
            if hero_gold > 0.0 || standards_troops > 0.0 || council_active {
                if self.hero_income_active.insert(player_id) {
                    let marker = if matches!(
                        leader.ability(),
                        crate::geo_entities::Ability::ImperialStandards { .. }
                    ) {
                        let width = self.state.map.width;
                        self.buildings
                            .iter()
                            .find(|building| {
                                building.owner_id == player_id
                                    && building.kind == crate::game::BuildingKind::City
                                    && building.active_level() > 0
                            })
                            .map(|city| (city.tile_idx % width, city.tile_idx / width))
                    } else {
                        self.state.players[idx].home
                    };
                    self.state.announce_leader_ability(player_id, marker);
                }
            } else {
                self.hero_income_active.remove(&player_id);
            }

            let bot_income_multiplier = if is_standard_bot { 0.75 } else { 1.0 };
            let era = self.state.players[idx].era_bonus;
            let (era_gold, era_troops) = (era.gold, era.troops);
            let troop_ps =
                (troop_income_per_second_with_era_bonus(tiles_owned, agg, leader, &config, &era)
                    * council_multiplier
                    + alliance_troops_per_second(
                        self.state.players[idx].alliances.len(),
                        leader,
                        &config,
                    )
                    + standards_troops)
                    * bot_income_multiplier
                    * era_troops
                    + trade_troops_per_second(trade_ships, leader, &config);
            let troop_income = config.per_tick(troop_ps);
            let player = &mut self.state.players[idx];
            player.troops = safe_troops;
            player.troops = (safe_troops + troop_income).min(max_tr);
            let received_troops = (player.troops - safe_troops).max(0.0);
            if received_troops.is_finite() {
                player.troops_received += received_troops;
            }

            let gold_ps = (gold_income_per_second(tiles_owned, agg, leader, &config)
                * council_multiplier
                + alliance_gold_per_second(
                    self.state.players[idx].alliances.len(),
                    leader,
                    &config,
                ))
                * bot_income_multiplier
                * era_gold
                + trade_income_per_second(trade_ships, leader, &config)
                + hero_gold;
            let gold_per_tick = config.per_tick(gold_ps);
            self.state.players[idx].gold_per_tick = gold_per_tick;
            self.state.players[idx].credit_gold(gold_per_tick);

            let iq_gain = config.per_tick(self.state.players[idx].iq as f64 / 100.0);
            self.state.players[idx].iq_points =
                (self.state.players[idx].iq_points + iq_gain).min(500.0);
        }
    }
}

#[cfg(test)]
mod economy_speed_tests {
    use crate::engine::SowEngine;
    use crate::game::{GamePhase, GameState};
    use crate::game_config::GameConfig;
    use crate::player::Player;
    use crate::water_components::WaterComponents;

    fn income_after_ten_seconds(global_speed_multiplier: f64) -> (f64, f64) {
        let config = GameConfig {
            global_speed_multiplier,
            gold_base_income: 4.0,
            troop_base_income: 0.0,
            territory_troop_amount: 0.0,
            territory_gold_amount: 0.0,
            troop_upkeep_per_1000: 0.0,
            ..GameConfig::default()
        };
        let mut state = GameState::new(1, 2, 2, config.clone());
        state.phase = GamePhase::Playing;
        let mut player = Player::new_human(1, "Player".into(), [1.0; 3], &config);
        player.gold = 0.0;
        let received_before = player.gold_received;
        player.tile_count = 1;
        state.register_player(player);
        let mut engine = SowEngine::new(state, WaterComponents::default());
        for _ in 0..100 {
            engine.execute_income();
        }
        let player = engine.state.player(1).unwrap();
        (player.gold, player.gold_received - received_before)
    }

    #[test]
    fn recurring_gold_income_scales_with_global_game_speed() {
        let (half_speed, half_received) = income_after_ten_seconds(0.5);
        let (normal_speed, normal_received) = income_after_ten_seconds(1.0);
        assert!((half_speed * 2.0 - normal_speed).abs() < 1e-9);
        assert!((half_speed - 20.0).abs() < 1e-9);
        assert!((normal_speed - 40.0).abs() < 1e-9);
        assert!((half_received - half_speed).abs() < 1e-9);
        assert!((normal_received - normal_speed).abs() < 1e-9);
    }
}

#[cfg(test)]
mod zero_troop_bot_income_tests {
    use crate::engine::SowEngine;
    use crate::game::{GamePhase, GameState};
    use crate::game_config::GameConfig;
    use crate::map::MapTile;
    use crate::player::Player;
    use crate::water_components::WaterComponents;

    #[test]
    fn bot_with_zero_starting_troops_uses_normal_income() {
        let config = GameConfig::default();
        let mut state = GameState::new(7, 2, 1, config.clone());
        state.phase = GamePhase::Playing;
        for (id, tile) in [(1, 0), (2, 1)] {
            let mut player = if id == 1 {
                Player::new_bot(id, format!("Faction {id}"), [0.2, 0.5, 1.0], &config)
            } else {
                Player::new_human(id, format!("Faction {id}"), [0.2, 0.5, 1.0], &config)
            };
            player.alive = true;
            player.tile_count = 1;
            player.troops = 0.0;
            state.players.push(player);
            state.map.set_owner_id(tile, 0, id);
            let ref_id = state.map.ref_id(tile, 0);
            state.map.terrain[ref_id] = MapTile::from_byte(0b1000_0000);
        }
        state.player_lookup = vec![None, Some(0), Some(1)];

        let mut engine = SowEngine::new(state, WaterComponents::default());
        let received_before: Vec<_> = engine
            .state
            .players
            .iter()
            .map(|player| player.troops_received)
            .collect();
        engine.execute_income();

        for (index, id) in [1, 2].into_iter().enumerate() {
            let player = engine.state.player(id).unwrap();
            assert!(player.troops > 0.0);
            assert!(player.troops_received > received_before[index]);
        }
    }

    #[test]
    fn bot_with_150_tiles_does_not_receive_a_free_city_below_cost() {
        let config = GameConfig::default();
        let mut state = GameState::new(1, 20, 20, config.clone());
        state.phase = GamePhase::Playing;
        let mut player = Player::new_bot(1, "Snettisham".into(), [0.2, 0.5, 1.0], &config);
        player.alive = true;
        player.tile_count = 150;
        player.troops = 500.0;
        player.gold = 0.0;
        state.players.push(player);
        for tile in 0..150 {
            state.map.set_owner_id(tile % 20, tile / 20, 1);
            let ref_id = state.map.ref_id(tile % 20, tile / 20);
            state.map.terrain[ref_id] = MapTile::from_byte(0b1000_0000);
        }
        state.player_lookup = vec![None, Some(0)];

        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine.state.tick = 29;
        engine.execute_income();
        assert!(engine.state.player(1).unwrap().gold < config.cost_city);
        assert!(
            !engine
                .buildings
                .iter()
                .any(|b| { b.owner_id == 1 && b.kind == crate::game::BuildingKind::City })
        );

        engine.state.player_mut(1).unwrap().gold = config.cost_city - 1.0;
        engine.state.tick = 59;
        engine.execute_income();
        assert!(engine.state.player(1).unwrap().gold < config.cost_city);
        assert!(
            !engine
                .buildings
                .iter()
                .any(|b| { b.owner_id == 1 && b.kind == crate::game::BuildingKind::City })
        );
    }

    #[test]
    fn land_trade_delivery_emits_event_matching_credited_gold() {
        use crate::building::{Building, cart_stop_gold};
        use crate::game::{BuildingKind, GameEvent};

        let config = GameConfig {
            starting_gold: 0.0,
            gold_base_income: 0.0,
            territory_gold_amount: 0.0,
            city_gold_income: 0.0,
            port_gold_income: 0.0,
            railways_enabled: true,
            ..GameConfig::default()
        };
        let mut state = GameState::new(9, 24, 24, config.clone());
        state.phase = GamePhase::Playing;
        let mut player = Player::new_human(1, "Mercader".into(), [0.9, 0.7, 0.2], &config);
        player.alive = true;
        player.tile_count = 24 * 24;
        state.register_player(player);
        let mut neighbor = Player::new_human(2, "Vecino".into(), [0.2, 0.8, 0.4], &config);
        neighbor.alive = true;
        neighbor.tile_count = 1;
        state.register_player(neighbor);
        let mut other_neighbor =
            Player::new_human(3, "Otro vecino".into(), [0.7, 0.2, 0.8], &config);
        other_neighbor.alive = true;
        other_neighbor.tile_count = 1;
        state.register_player(other_neighbor);
        for y in 0..24 {
            for x in 0..24 {
                state.map.set_owner_id(x, y, 1);
                let ref_id = state.map.ref_id(x, y);
                state.map.terrain[ref_id] = MapTile::from_byte(0b1000_0000);
            }
        }

        let mut engine = SowEngine::new(state, WaterComponents::default());
        engine.buildings.push(Building {
            id: 1,
            owner_id: 1,
            tile_idx: 8 * 24 + 6,
            kind: BuildingKind::TradingPost,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        engine.buildings.push(Building {
            id: 2,
            owner_id: 2,
            tile_idx: 8 * 24 + 10,
            kind: BuildingKind::City,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        engine.buildings.push(Building {
            id: 3,
            owner_id: 3,
            tile_idx: 8 * 24 + 14,
            kind: BuildingKind::Port,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        engine.buildings.push(Building {
            id: 4,
            owner_id: 2,
            tile_idx: 8 * 24 + 8,
            kind: BuildingKind::TradingPost,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        engine.buildings.push(Building {
            id: 5,
            owner_id: 1,
            tile_idx: 8 * 24 + 12,
            kind: BuildingKind::Farm,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        engine.attacks.push(crate::execution::AttackExecution {
            id: 1,
            owner_id: 1,
            target_owner: 2,
            created_tick: 0,
            troops: 1.0,
            to_conquer: Default::default(),
            insert_seq_counter: 0,
            rng: wyrand::WyRand::new(1),
            retreating: false,
            landed: false,
            focus: None,
        });
        engine.building_aggregates_dirty = true;
        engine.refresh_building_aggregates();
        assert_eq!(engine.railway_links.len(), 2);
        let first_route = engine
            .railway_links
            .iter()
            .find(|link| link.from_building_id == 1)
            .unwrap()
            .clone();
        assert_eq!(first_route.station_stop_count, 5);
        let second_route = engine
            .railway_links
            .iter()
            .find(|link| link.from_building_id == 4)
            .unwrap()
            .clone();
        assert_eq!(second_route.station_stop_count, 4);
        assert!(first_route.station_path.ends_with(&[2, 5, 3]));
        assert!(second_route.station_path.ends_with(&[2, 5, 3]));
        let period = engine
            .railway_links
            .iter()
            .map(|link| link.period_ticks)
            .max()
            .unwrap();
        engine.state.events.clear();

        for tick in 1..=u64::from(period) {
            engine.state.tick = tick;
            engine.execute_income();
        }

        let events: Vec<_> = engine
            .state
            .events
            .iter()
            .filter_map(|event| match event {
                GameEvent::LandTradeDelivered {
                    owner_id,
                    tile,
                    gold,
                } => Some((*owner_id, *tile, *gold)),
                _ => None,
            })
            .collect();
        let city_tile = 8 * 24 + 10;
        let port_tile = 8 * 24 + 14;
        let post_tile = 8 * 24 + 6;
        let other_post_tile = 8 * 24 + 8;
        let farm_tile = 8 * 24 + 12;
        let trade_config = engine.state.config.clone();
        let pay =
            |kind, route: &crate::building::RailwayLink| cart_stop_gold(kind, route, &trade_config);
        let expected = [
            (1, post_tile, pay(BuildingKind::TradingPost, &first_route)),
            (
                2,
                other_post_tile,
                pay(BuildingKind::TradingPost, &first_route),
            ),
            (2, city_tile, pay(BuildingKind::City, &first_route)),
            (1, farm_tile, pay(BuildingKind::Farm, &first_route)),
            (3, port_tile, pay(BuildingKind::Port, &first_route)),
            (
                2,
                other_post_tile,
                pay(BuildingKind::TradingPost, &second_route),
            ),
            (2, city_tile, pay(BuildingKind::City, &second_route)),
            (1, farm_tile, pay(BuildingKind::Farm, &second_route)),
            (3, port_tile, pay(BuildingKind::Port, &second_route)),
        ];
        assert_eq!(
            events.len(),
            expected.len(),
            "period={period}, progress={:?}, events={events:?}",
            engine.trade_route_progress
        );
        for (owner, tile, gold) in expected {
            assert_eq!(
                events
                    .iter()
                    .filter(|event| {
                        event.0 == owner && event.1 == tile && (event.2 - gold).abs() < 1e-6
                    })
                    .count(),
                1,
                "expected payment {gold} to player {owner} at {tile}, got {events:?}"
            );
        }
        for owner in 1..=3 {
            let event_gold: f64 = events
                .iter()
                .filter(|event| event.0 == owner)
                .map(|event| event.2)
                .sum();
            let player = engine.state.player(owner).unwrap();
            assert!(
                (event_gold - player.gold).abs() < 1e-6,
                "player {owner}: events = {event_gold}, balance = {}",
                player.gold
            );
            assert!(
                (event_gold - player.gold_received).abs() < 1e-6,
                "player {owner}: events = {event_gold}, received = {}",
                player.gold_received
            );
        }

        let route_index = engine
            .railway_links
            .iter()
            .position(|link| link.from_building_id == 1)
            .unwrap();
        let city_station_index = engine.railway_links[route_index]
            .station_path
            .iter()
            .position(|station_id| *station_id == 2)
            .unwrap();

        engine.state.events.clear();
        engine
            .buildings
            .iter_mut()
            .find(|building| building.id == 2)
            .unwrap()
            .owner_id = 3;
        engine.building_aggregates_dirty = true;
        engine.refresh_building_aggregates();

        let arrival_tick = engine.state.tick + 1;
        let progress = &mut engine.trade_route_progress[route_index];
        progress.from_station_index = (city_station_index - 1) as u16;
        progress.next_station_index = city_station_index as u16;
        progress.returning = false;
        progress.reached_destination = false;
        progress.next_arrival_tick = arrival_tick;
        engine.trade_delivery_queue.clear();
        engine
            .trade_delivery_queue
            .push(std::cmp::Reverse((arrival_tick, route_index)));
        engine.state.tick = arrival_tick;
        engine.execute_income();
        let captured_city_payments: Vec<_> = engine
            .state
            .events
            .iter()
            .filter_map(|event| match event {
                GameEvent::LandTradeDelivered {
                    owner_id,
                    tile,
                    gold,
                } if *tile == city_tile => Some((*owner_id, *gold)),
                _ => None,
            })
            .collect();
        assert_eq!(
            captured_city_payments,
            [(3, pay(BuildingKind::City, &first_route))]
        );

        engine.state.events.clear();
        engine.buildings.retain(|building| building.id != 2);
        engine.building_aggregates_dirty = true;
        engine.refresh_building_aggregates();
        assert_eq!(engine.railway_links[route_index].station_stop_count, 5);
        assert_eq!(
            engine.trade_route_pending[route_index]
                .route
                .as_ref()
                .unwrap()
                .station_stop_count,
            4
        );
        let arrival_tick = engine.state.tick + 1;
        let progress = &mut engine.trade_route_progress[route_index];
        progress.from_station_index = (city_station_index - 1) as u16;
        progress.next_station_index = city_station_index as u16;
        progress.returning = false;
        progress.reached_destination = false;
        progress.next_arrival_tick = arrival_tick;
        engine.trade_delivery_queue.clear();
        engine
            .trade_delivery_queue
            .push(std::cmp::Reverse((arrival_tick, route_index)));
        engine.state.tick = arrival_tick;
        engine.execute_income();
        assert!(!engine.state.events.iter().any(|event| matches!(event,
            GameEvent::LandTradeDelivered { tile, .. } if *tile == city_tile
        )));

        let in_flight = engine.trade_route_progress[route_index];
        assert_eq!(in_flight.from_station_index as usize, city_station_index);
        assert!(!in_flight.returning);

        // Reaching the Farm and Port keeps the original split until this trip is complete.
        for (tile, owner, amount) in [
            (farm_tile, 1, pay(BuildingKind::Farm, &first_route)),
            (port_tile, 3, pay(BuildingKind::Port, &first_route)),
        ] {
            engine.state.events.clear();
            engine.state.tick = engine.trade_route_progress[route_index].next_arrival_tick;
            engine.execute_income();
            assert!(engine.state.events.iter().any(|event| matches!(event,
                GameEvent::LandTradeDelivered { owner_id, tile: stop_tile, gold }
                    if *owner_id == owner && *stop_tile == tile && (*gold - amount).abs() < 1e-6
            )));
        }
        let returning = engine.trade_route_progress[route_index];
        assert!(returning.returning && returning.reached_destination);

        let bytes = bincode::serialize(&engine).unwrap();
        let mut restored: SowEngine = bincode::deserialize(&bytes).unwrap();
        assert_eq!(restored.trade_route_progress[route_index], returning);
        let gold_before_return = restored.state.player(1).unwrap().gold;
        restored.state.events.clear();
        restored.state.tick = returning.next_arrival_tick;
        restored.execute_income();
        let returned_gold: Vec<_> = restored
            .state
            .events
            .iter()
            .filter_map(|event| match event {
                GameEvent::LandTradeDelivered {
                    owner_id,
                    tile,
                    gold,
                } => Some((*owner_id, *tile, *gold)),
                _ => None,
            })
            .collect();
        let expected_return = pay(BuildingKind::TradingPost, &first_route);
        assert!(matches!(
            returned_gold.as_slice(),
            [(1, tile, gold)] if *tile == post_tile && (*gold - expected_return).abs() < 1e-6
        ));
        assert!(
            (restored.state.player(1).unwrap().gold - gold_before_return - expected_return).abs()
                < 1e-6
        );
        assert_eq!(restored.railway_links[route_index].station_stop_count, 4);
        assert!(!restored.trade_route_pending[route_index].changed);

        // Capturing the origin during the same return cancels its payment and starts a fresh trip.
        engine
            .buildings
            .iter_mut()
            .find(|building| building.id == 1)
            .unwrap()
            .owner_id = 2;
        engine.building_aggregates_dirty = true;
        engine.refresh_building_aggregates();
        assert_eq!(engine.railway_links[route_index].owner_id, 2);
        assert_eq!(engine.railway_links[route_index].station_stop_count, 4);
        assert!(!engine.trade_route_pending[route_index].changed);
        assert_eq!(
            engine.trade_route_progress[route_index].from_station_index,
            0
        );
        assert!(!engine.trade_route_progress[route_index].returning);
        assert!(!engine.trade_route_progress[route_index].reached_destination);
        engine.state.events.clear();
        engine.state.tick = returning.next_arrival_tick;
        engine.execute_income();
        assert!(!engine.state.events.iter().any(|event| matches!(event,
            GameEvent::LandTradeDelivered { tile, .. } if *tile == post_tile
        )));
    }
}
