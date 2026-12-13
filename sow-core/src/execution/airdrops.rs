use crate::building::{hex_distance, tower_range_for_level};
use crate::engine::SowEngine;
use crate::era::PendingAirdrop;
use crate::execution::sam::sam_tile_distance;
use crate::game::{AirdropStatus, BuildingKind, GameEvent, GamePhase};

const ARRIVAL_MS: f64 = 5_000.0;

impl SowEngine {
    pub fn airdrop_available(&self, owner_id: u16) -> bool {
        self.state.phase == GamePhase::Playing
            && self.campaign_unlocks.is_none()
            && self
                .state
                .player(owner_id)
                .is_some_and(|player| player.alive)
            && self
                .eras
                .player(owner_id)
                .is_some_and(|cards| cards.can_launch_airdrop())
    }

    /// The radial preview and the simulation use the same destination check.
    pub fn airdrop_target(&mut self, owner_id: u16, tile: u32) -> Result<u16, &'static str> {
        let map = &self.state.map;
        let width = map.width;
        if width == 0
            || !map
                .terrain
                .get(tile as usize)
                .is_some_and(|tile| tile.is_land())
        {
            return Err("hud.airdrop_invalid");
        }
        let (x, y) = (tile % width, tile / width);
        let target = map.owner_id(x, y);
        if target == 0
            || target == owner_id
            || self.players_friendly(owner_id, target)
            || !self.state.player(target).is_some_and(|p| p.alive)
        {
            return Err("hud.airdrop_invalid");
        }

        self.ensure_sam_tiles_cache();
        let sam_covered =
            self.bot_sam_tiles_cache
                .iter()
                .flatten()
                .any(|&(source, defender, range, _, _)| {
                    defender != owner_id
                        && !self.players_friendly(owner_id, defender)
                        && sam_tile_distance(source, tile, width) <= range
                });
        let tower_covered = self.buildings.iter().any(|building| {
            if building.owner_id == owner_id || self.players_friendly(owner_id, building.owner_id) {
                return false;
            }
            let Some(defender) = self.state.player(building.owner_id) else {
                return false;
            };
            let defends = building.kind == BuildingKind::Tower
                || (building.kind == BuildingKind::City && defender.era_bonus.city_tower_defense);
            if !defends {
                return false;
            }
            let range = tower_range_for_level(
                building.active_level(),
                &self.state.config,
                defender.leader.tower_range_multiplier()
                    * defender.era_bonus.tower_range_multiplier,
            );
            range > 0
                && hex_distance(
                    x as i32,
                    y as i32,
                    (building.tile_idx % width) as i32,
                    (building.tile_idx / width) as i32,
                ) <= range
        });
        if sam_covered || tower_covered {
            return Err("hud.airdrop_covered");
        }
        Ok(target)
    }

    pub(crate) fn apply_airdrop(&mut self, owner_id: u16, target_tile: u32, troops: f64) {
        if !self.airdrop_available(owner_id) {
            return;
        }
        let target = self.airdrop_target(owner_id, target_tile);
        let reserve = self.state.player(owner_id).map_or(0.0, |p| p.troops);
        let minimum = self.state.config.attack_cost_neutral.max(1.0);
        if let Ok(target_owner) = target
            && troops.is_finite()
            && troops >= minimum
            && troops <= reserve
        {
            let ticks =
                (ARRIVAL_MS / f64::from(self.state.config.tick_rate_ms.max(1.0))).ceil() as u64;
            self.state.player_mut(owner_id).unwrap().troops -= troops;
            self.eras
                .players
                .get_mut(&owner_id)
                .unwrap()
                .pending_airdrop = Some(PendingAirdrop {
                target_tile,
                target_owner,
                troops,
                arrival_tick: self.state.tick.saturating_add(ticks),
            });
            self.airdrop_notice(owner_id, target_owner, target_tile, AirdropStatus::Incoming);
        } else {
            self.airdrop_notice(owner_id, 0, target_tile, AirdropStatus::Rejected);
        }
    }

    pub(crate) fn execute_airdrops(&mut self) {
        let tick = self.state.tick;
        let due: Vec<_> = self
            .eras
            .players
            .iter_mut()
            .filter_map(|(&owner, cards)| {
                if cards
                    .pending_airdrop
                    .is_some_and(|drop| tick >= drop.arrival_tick)
                {
                    cards.pending_airdrop.take().map(|drop| (owner, drop))
                } else {
                    None
                }
            })
            .collect();

        for (owner_id, drop) in due {
            let tile = drop.target_tile;
            let target = drop.target_owner;
            let alive = self.state.player(owner_id).is_some_and(|p| p.alive);
            if !alive || self.airdrop_target(owner_id, tile) != Ok(target) {
                if let Some(player) = self.state.player_mut(owner_id).filter(|p| p.alive) {
                    player.credit_troops_capped(drop.troops, player.max_troops);
                }
                self.airdrop_notice(owner_id, target, tile, AirdropStatus::Canceled);
                continue;
            }

            self.eras.players.get_mut(&owner_id).unwrap().airdrop_used = true;
            let width = self.state.map.width;
            let (x, y) = (tile % width, tile / width);
            let (eliminated, _) = self.state.set_tile_owner_for_execution(x, y, owner_id);
            self.state.events.push(GameEvent::TileCaptured {
                x,
                y,
                new_owner: owner_id,
                previous_owner: target,
                troops: drop.troops,
            });
            for (victim, ex, ey) in eliminated {
                super::hero_effects::recruit_conquered_reserves(
                    &mut self.state,
                    owner_id,
                    victim,
                    (ex, ey),
                    None,
                );
                self.eliminate_player(victim, owner_id, ex, ey, false);
            }
            crate::intent::spawn_attack_for_fleet_arrival(
                self,
                owner_id,
                target,
                drop.troops,
                u64::from(tile),
                false,
                tile,
            );
            self.airdrop_notice(owner_id, target, tile, AirdropStatus::Landed);
        }
    }

    fn airdrop_notice(
        &mut self,
        owner_id: u16,
        target_owner: u16,
        target_tile: u32,
        status: AirdropStatus,
    ) {
        self.state.events.push(GameEvent::AirdropStatus {
            owner_id,
            target_owner,
            target_tile,
            status,
        });
    }
}
