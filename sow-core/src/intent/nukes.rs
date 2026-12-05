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

    /// Total price for a salvo, including the escalating cost of each launch.
    pub(crate) fn nuclear_salvo_price(
        &self,
        player_id: u16,
        kind: NukeKind,
        launches: usize,
    ) -> f64 {
        if launches == 0 {
            return 0.0;
        }
        let previous_launches = self.nuke_launches.get(&player_id).copied().unwrap_or(0);
        let card = self
            .state
            .player(player_id)
            .map_or(1.0, |player| player.era_bonus.nuke_price_multiplier(kind));
        let count = launches as f64;
        let base = kind.gold_cost(0);
        let increment = kind.gold_cost(1) - base;
        let previous_cost_steps =
            count * f64::from(previous_launches) + count * (count - 1.0) / 2.0;
        (base * count + increment * previous_cost_steps)
            * (self.state.config.nuke_cost / NukeKind::DEFAULT_ATOM_BOMB_COST)
            * card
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
        let w = self.state.map.width;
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

        // Spawn projectile
        let id = self.state.next_projectile_id;
        self.state.next_projectile_id = self.state.next_projectile_id.wrapping_add(1).max(1);

        let path = std::sync::Arc::new(crate::pathfinding::bresenham_line(
            silo_tile,
            target_tile,
            w,
        ));
        let steps_per_tick = self
            .state
            .player(player_id)
            .map_or(2, |player| player.era_bonus.nuke_steps_per_tick());

        self.projectiles.push(crate::game::Projectile {
            id,
            kind: ProjectileKind::Nuke { level },
            owner_id: player_id,
            src_tile: silo_tile,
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
        self.note_era_nuke(player_id);
    }
}
