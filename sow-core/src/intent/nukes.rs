use crate::engine::SowEngine;
use crate::game::{BuildingKind, GamePhase, NuclearActionFailure, NukeKind, ProjectileKind};

impl SowEngine {
    /// A recent nuclear aggressor that the Council may target conventionally.
    pub(crate) fn recent_nuke_attacker_for(&self, defender_id: u16) -> Option<u16> {
        let &(attacker_id, launch_tick) = self.recent_nuke_attacks.get(&defender_id)?;
        let window_ticks = (60_000.0 / self.state.config.tick_rate_ms.max(1.0)).ceil() as u64;
        if self.state.tick.saturating_sub(launch_tick) > window_ticks {
            return None;
        }
        let (Some(defender), Some(attacker)) = (
            self.state.player(defender_id),
            self.state.player(attacker_id),
        ) else {
            return None;
        };
        (defender.alive && attacker.alive && !self.players_friendly(defender_id, attacker_id))
            .then_some(attacker_id)
    }

    /// Launch price of `kind` for `player_id`, after their era-card discount.
    pub fn nuclear_price(&self, player_id: u16, kind: NukeKind) -> f64 {
        self.nuclear_salvo_price(player_id, kind, 1)
    }

    /// Total price for a salvo: each shot pays its own step of the escalating price.
    pub(crate) fn nuclear_salvo_price(
        &self,
        player_id: u16,
        kind: NukeKind,
        launches: usize,
    ) -> f64 {
        let previous_launches = self.nuke_launches.get(&player_id).copied().unwrap_or(0);
        let card = self
            .state
            .player(player_id)
            .map_or(1.0, |player| player.era_bonus.nuke_price_multiplier(kind));
        let gold: f64 = (0..launches)
            .map(|shot| kind.gold_cost(previous_launches.saturating_add(shot as u32)))
            .sum();
        gold * (self.state.config.nuke_cost / NukeKind::DEFAULT_ATOM_BOMB_COST) * card
    }

    pub fn nuclear_charges(&self, building_id: u64, level: u8) -> u8 {
        let used = self.nuclear_reload.get(&building_id).map_or(0, |ticks| {
            ticks
                .iter()
                .filter(|&&ready| ready > self.state.tick)
                .count()
        });
        level.saturating_sub(used as u8)
    }

    pub fn nuclear_wait_ticks(&self, building_id: u64) -> u32 {
        self.nuclear_reload
            .get(&building_id)
            .into_iter()
            .flatten()
            .filter_map(|&ready| ready.checked_sub(self.state.tick).filter(|&left| left > 0))
            .min()
            .unwrap_or(0) as u32
    }

    pub fn spend_nuclear_charge(&mut self, building_id: u64) {
        let tick = self.state.tick;
        let reload = self.nuclear_reload.entry(building_id).or_default();
        reload.retain(|&ready| ready > tick);
        reload.push(tick.saturating_add(u64::from(crate::execution::nukes::SILO_COOLDOWN_TICKS)));
    }

    pub fn ready_nuclear_silo(
        &self,
        player_id: u16,
        target_tile: u32,
    ) -> Option<crate::building::Building> {
        self.ready_nuclear_silo_for_kind(player_id, NukeKind::AtomBomb, target_tile)
    }

    pub fn ready_nuclear_silo_for_kind(
        &self,
        player_id: u16,
        kind: NukeKind,
        target_tile: u32,
    ) -> Option<crate::building::Building> {
        let w = self.state.map.width;
        if w == 0 || target_tile >= w.saturating_mul(self.state.map.height) {
            return None;
        }
        let tx = target_tile % w;
        let ty = target_tile / w;
        let min_camp_level = kind.required_military_camp_level();
        self.buildings
            .iter()
            .filter(|b| {
                if b.owner_id != player_id {
                    return false;
                }
                let charges_capacity = match b.kind {
                    BuildingKind::MilitaryCamp if b.active_level() >= min_camp_level => {
                        BuildingKind::strategic_tier(b.active_level())
                    }
                    BuildingKind::MissileSilo if self.legacy_building_rules => b.active_level(),
                    _ => 0,
                };
                charges_capacity > 0 && self.nuclear_charges(b.id, charges_capacity) > 0
            })
            .min_by_key(|b| {
                let bx = b.tile_idx % w;
                let by = b.tile_idx / w;
                (bx.abs_diff(tx) + by.abs_diff(ty), b.id)
            })
            .copied()
    }

    pub fn player_has_nuclear_capability(&self, player_id: u16, kind: NukeKind) -> bool {
        let min_camp_level = kind.required_military_camp_level();
        self.buildings.iter().any(|b| {
            b.owner_id == player_id
                && ((b.kind == BuildingKind::MilitaryCamp && b.active_level() >= min_camp_level)
                    || (self.legacy_building_rules
                        && b.kind == BuildingKind::MissileSilo
                        && b.active_level() > 0))
        })
    }

    pub fn launch_nuclear_weapon(&mut self, player_id: u16, kind: NukeKind, target_tile: u32) {
        if self.state.phase != GamePhase::Playing {
            return;
        }
        if !self.campaign_allows_action(crate::campaign::CampaignAction::Nuke) {
            return;
        }
        let Some(player) = self.state.player(player_id) else {
            return;
        };
        if !player.alive {
            return;
        }
        let player_gold = player.gold;
        let cost = self.nuclear_price(player_id, kind);
        let reported_cost = if cost.is_finite() && cost >= 0.0 {
            cost
        } else {
            0.0
        };
        if self.legacy_building_rules
            && !crate::building::player_has_nuclear_launch_city(
                &self.buildings,
                player_id,
                self.campaign_unlocks.is_some(),
            )
        {
            self.state
                .events
                .push(crate::game::GameEvent::NuclearActionRejected {
                    player_id,
                    reason: NuclearActionFailure::CityRequirement,
                    cost: reported_cost,
                });
            return;
        }
        if !self.player_has_nuclear_capability(player_id, kind) {
            self.state
                .events
                .push(crate::game::GameEvent::NuclearActionRejected {
                    player_id,
                    reason: NuclearActionFailure::CityRequirement,
                    cost: reported_cost,
                });
            return;
        }
        let Some(silo) = self.ready_nuclear_silo_for_kind(player_id, kind, target_tile) else {
            self.state
                .events
                .push(crate::game::GameEvent::NuclearActionRejected {
                    player_id,
                    reason: NuclearActionFailure::NoReadySilo,
                    cost: reported_cost,
                });
            return;
        };
        if !cost.is_finite() || cost < 0.0 || player_gold < cost {
            self.state
                .events
                .push(crate::game::GameEvent::NuclearActionRejected {
                    player_id,
                    reason: NuclearActionFailure::InsufficientGold,
                    cost: reported_cost,
                });
            return;
        }

        let silo_id = silo.id;
        let silo_tile = silo.tile_idx;
        let level = match kind {
            NukeKind::AtomBomb => 1,
            NukeKind::HydrogenBomb => 2,
            NukeKind::MIRV => 3,
        };
        self.state.player_mut(player_id).unwrap().gold -= cost;
        self.spend_nuclear_charge(silo_id);
        self.spawn_nuke_projectile(player_id, level, silo_tile, target_tile);
        self.note_era_nuke(player_id);
    }

    /// Put one nuke in the air: the launch counter, the retaliation record and the projectile.
    fn spawn_nuke_projectile(&mut self, player_id: u16, level: u8, src_tile: u32, target_tile: u32) {
        let w = self.state.map.width;
        let count = self.nuke_launches.entry(player_id).or_default();
        *count = count.saturating_add(1);

        let target_owner = self
            .state
            .map
            .owner_states()
            .get(target_tile as usize)
            .map(|owner| *owner & crate::map::GameMap::PLAYER_ID_MASK)
            .unwrap_or(0);
        if target_owner != 0
            && target_owner != player_id
            && !self.players_friendly(player_id, target_owner)
        {
            self.recent_nuke_attacks
                .insert(target_owner, (player_id, self.state.tick));
        }

        let id = self.state.next_projectile_id;
        self.state.next_projectile_id = self.state.next_projectile_id.wrapping_add(1).max(1);
        let path = std::sync::Arc::new(crate::pathfinding::bresenham_line(src_tile, target_tile, w));
        let steps_per_tick = self
            .state
            .player(player_id)
            .map_or(2, |player| player.era_bonus.nuke_steps_per_tick());
        self.projectiles.push(crate::game::Projectile {
            id,
            kind: ProjectileKind::Nuke { level },
            owner_id: player_id,
            src_tile,
            dst_tile: target_tile,
            path,
            path_cursor: 0,
            steps_per_tick,
            active: true,
            source_fleet_id: None,
            target_fleet_id: None,
            damage: 0.0,
            expires_at_tick: u64::MAX,
        });
    }

    /// Campaign script: a City of `victim_id` that is not its top City and lies clear of the top
    /// City's blast, where a scripted strike can hurt without setting the player back.
    pub fn campaign_decoy_city(&self, victim_id: u16) -> Option<u32> {
        let (top, cities) = self.campaign_victim_cities(victim_id)?;
        let w = self.state.map.width;
        let clear = crate::game::nuke_outer_radius(1) + 20;
        cities
            .iter()
            .rev()
            .find(|c| {
                c.id != top.id
                    && crate::execution::sam::sam_tile_distance(c.tile_idx, top.tile_idx, w) > clear
            })
            .map(|c| c.tile_idx)
    }

    /// Finished Cities of `victim_id`, best first (level, then id), with the best one split off.
    fn campaign_victim_cities(&self, victim_id: u16) -> Option<(crate::building::Building, Vec<crate::building::Building>)> {
        let mut cities: Vec<_> = self
            .buildings
            .iter()
            .filter(|b| {
                b.owner_id == victim_id
                    && b.kind == BuildingKind::City
                    && !b.under_construction
                    && b.active_level() > 0
            })
            .copied()
            .collect();
        cities.sort_by_key(|b| (std::cmp::Reverse(b.active_level()), b.id));
        Some((*cities.first()?, cities))
    }

    /// Campaign script: `attacker_id` fires one Atom bomb from its home at a City of `victim_id`,
    /// with no gold, silo or bot rule involved. `covered` aims at a City under the victim's SAM
    /// (else the top City); otherwise at the decoy City. False when there is nothing to hit.
    pub fn launch_campaign_nuke(&mut self, attacker_id: u16, victim_id: u16, covered: bool) -> bool {
        if self.campaign_unlocks.is_none() || self.state.phase != GamePhase::Playing {
            return false;
        }
        let w = self.state.map.width;
        let Some((hx, hy)) = self
            .state
            .player(attacker_id)
            .filter(|p| p.alive)
            .and_then(|p| p.home)
        else {
            return false;
        };
        let target = if covered {
            let Some((top, cities)) = self.campaign_victim_cities(victim_id) else {
                return false;
            };
            let sams = self.ensure_sam_tiles_cache().to_vec();
            cities
                .iter()
                .find(|c| {
                    sams.iter().any(|&(tile, owner, range, ..)| {
                        owner == victim_id
                            && crate::execution::sam::sam_tile_distance(tile, c.tile_idx, w) <= range
                    })
                })
                .unwrap_or(&top)
                .tile_idx
        } else {
            let Some(tile) = self.campaign_decoy_city(victim_id) else {
                return false;
            };
            tile
        };
        self.spawn_nuke_projectile(attacker_id, 1, hy * w + hx, target);
        true
    }
}
