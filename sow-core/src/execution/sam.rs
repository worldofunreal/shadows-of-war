use crate::engine::SowEngine;
use crate::game::{BuildingKind, GamePhase, Projectile, ProjectileKind};
use crate::game_config::GameConfig;
use std::cmp::Reverse;

const SAM_STEPS_PER_TICK: u8 = 4;
pub(crate) const SAM_COOLDOWN_TICKS: u32 = 90;

pub fn sam_cooldown_ticks(_level: u8, _cfg: &GameConfig) -> u32 {
    SAM_COOLDOWN_TICKS
}

pub fn sam_salvo_size(level: u8) -> usize {
    usize::from(level)
}

/// Intercept range in tiles for SAM tier 1, 2 and 3+ (Tower N6, N7, N8). Each tier
/// reaches past the outer blast radius of the bomb unlocked at the same Military Camp
/// level (Atom 30, Hydrogen 40), so one SAM can cover the whole area that bomb would hit.
pub fn sam_range(tier: u8) -> f32 {
    match tier {
        0 | 1 => 32.0,
        2 => 40.0,
        _ => 50.0,
    }
}

/// SAM interception range with the supplied owner range multiplier applied.
pub fn sam_range_with_multiplier(tier: u8, range_multiplier: f64) -> u32 {
    (f64::from(sam_range(tier)) * range_multiplier)
        .round()
        .max(0.0) as u32
}

/// Intercept range of a Tower at `level` with the supplied range multiplier, or 0
/// below [`BuildingKind::STRATEGIC_LEVEL`]. Separate from the Tower's troop-defense range.
pub fn tower_sam_range(level: u8, range_multiplier: f64) -> u32 {
    match BuildingKind::strategic_tier(level) {
        0 => 0,
        tier => sam_range_with_multiplier(tier, range_multiplier),
    }
}

/// Orthogonal Chebyshev distance between two tile indices on a square grid.
pub fn sam_tile_distance(a: u32, b: u32, width: u32) -> u32 {
    if width == 0 {
        return u32::MAX;
    }
    let ax = (a % width) as i32;
    let ay = (a / width) as i32;
    let bx = (b % width) as i32;
    let by = (b / width) as i32;

    let dx = (ax - bx).abs();
    let dy = (ay - by).abs();
    dx.max(dy) as u32
}

pub fn sam_covers_tile(sam_tile: u32, target_tile: u32, width: u32, level: u8) -> bool {
    sam_tile_distance(sam_tile, target_tile, width) <= sam_range(level) as u32
}

struct SamTarget {
    id: u64,
    owner_id: u16,
    level: u8,
    dst_tile: u32,
    path_cursor: usize,
    stride: usize,
    path: std::sync::Arc<Vec<u32>>,
    min_x: u32,
    max_x: u32,
    min_y: u32,
    max_y: u32,
}

impl SowEngine {
    pub(crate) fn ensure_sam_tiles_cache(&mut self) -> &[(u32, u16, u32, u64, u8)] {
        if self.bot_sam_tiles_cache.is_none() {
            let entries: Vec<(u32, u16, u32, u64, u8)> = self
                .buildings
                .iter()
                .filter_map(|b| {
                    let lvl = b.active_level();
                    let player = self.state.player(b.owner_id);
                    let tower_sam =
                        b.kind == BuildingKind::Tower && lvl >= BuildingKind::STRATEGIC_LEVEL;
                    let city_sam = b.kind == BuildingKind::City
                        && lvl >= BuildingKind::STRATEGIC_LEVEL
                        && player.is_some_and(|player| player.era_bonus.city_tower_defense);
                    if tower_sam || city_sam {
                        let mult = player.map_or(1.0, |p| {
                            p.leader.tower_range_multiplier() * p.era_bonus.sam_range_multiplier
                        });
                        let range = tower_sam_range(lvl, mult);
                        Some((
                            b.tile_idx,
                            b.owner_id,
                            range,
                            b.id,
                            BuildingKind::strategic_tier(lvl),
                        ))
                    } else if b.kind == BuildingKind::SAM && lvl > 0 {
                        let range_multiplier = self
                            .state
                            .player(b.owner_id)
                            .map_or(1.0, |player| player.era_bonus.sam_range_multiplier);
                        let range = sam_range_with_multiplier(lvl, range_multiplier);
                        Some((b.tile_idx, b.owner_id, range, b.id, lvl))
                    } else {
                        None
                    }
                })
                .collect();
            self.bot_sam_tiles_cache = Some(entries);
        }
        self.bot_sam_tiles_cache.as_deref().unwrap_or(&[])
    }

    pub fn execute_sam(&mut self) {
        if self.state.phase != GamePhase::Playing || self.state.map.width == 0 {
            return;
        }
        let has_nuclear_or_sam_projectiles = self.projectiles.iter().any(|p| {
            p.active
                && matches!(
                    p.kind,
                    ProjectileKind::Nuke { .. } | ProjectileKind::SAMMissile
                )
        });
        if !has_nuclear_or_sam_projectiles {
            return;
        }

        let width = self.state.map.width;
        let tick = self.state.tick;
        let has_active_interceptors = self
            .projectiles
            .iter()
            .any(|p| p.active && p.kind == ProjectileKind::SAMMissile);
        self.ensure_sam_tiles_cache();
        let batteries: Vec<_> = self
            .bot_sam_tiles_cache
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter_map(|&(tile_idx, owner_id, range, id, charges_cap)| {
                if range == 0 {
                    return None;
                }
                let card_charges = self
                    .state
                    .player(owner_id)
                    .map_or(0, |player| player.era_bonus.sam_charges);
                let charges = self.nuclear_charges(id, charges_cap.saturating_add(card_charges));
                (charges > 0).then_some((
                    tile_idx,
                    tile_idx % width,
                    tile_idx / width,
                    owner_id,
                    id,
                    charges,
                    range,
                ))
            })
            .collect();
        if batteries.is_empty() && !has_active_interceptors {
            return;
        }
        let max_battery_range = batteries.iter().map(|b| b.6).max().unwrap_or(0);
        let max_horizon = max_battery_range.div_ceil(u32::from(SAM_STEPS_PER_TICK)) as usize;

        let mut intercepted = crate::fast_hash::FxHashSet::default();
        let mut spent = crate::fast_hash::FxHashSet::default();

        let mut targets: Vec<SamTarget> = Vec::new();
        let mut target_index_by_id = crate::fast_hash::FxHashMap::<u64, usize>::default();
        for p in &self.projectiles {
            if !p.active {
                continue;
            }
            let ProjectileKind::Nuke { level } = p.kind else {
                continue;
            };
            if level == 3 {
                continue;
            }
            let stride = usize::from(p.steps_per_tick.max(1));
            let first = p.path.get(p.path_cursor).copied().unwrap_or(p.dst_tile);
            let end_idx = p
                .path_cursor
                .saturating_add(max_horizon.saturating_mul(stride))
                .min(p.path.len().saturating_sub(1));
            let last = p.path.get(end_idx).copied().unwrap_or(first);
            let fx = first % width;
            let fy = first / width;
            let lx = last % width;
            let ly = last / width;
            let idx = targets.len();
            targets.push(SamTarget {
                id: p.id,
                owner_id: p.owner_id,
                level,
                dst_tile: p.dst_tile,
                path_cursor: p.path_cursor,
                stride,
                path: p.path.clone(),
                min_x: fx.min(lx),
                max_x: fx.max(lx),
                min_y: fy.min(ly),
                max_y: fy.max(ly),
            });
            target_index_by_id.insert(p.id, idx);
        }

        let mut target_unavailable = vec![false; targets.len()];

        // SAMs store the assigned projectile in the existing target slot.
        for interceptor in self
            .projectiles
            .iter()
            .filter(|p| p.active && p.kind == ProjectileKind::SAMMissile)
        {
            let Some(&t_idx) = interceptor
                .target_fleet_id
                .and_then(|id| target_index_by_id.get(&id))
            else {
                spent.insert(interceptor.id);
                continue;
            };
            let target = &targets[t_idx];
            let current = interceptor
                .path
                .get(interceptor.path_cursor)
                .copied()
                .unwrap_or(interceptor.dst_tile);
            let incoming = target
                .path
                .get(target.path_cursor)
                .copied()
                .unwrap_or(target.dst_tile);
            if sam_tile_distance(current, incoming, width) <= 1 {
                spent.insert(interceptor.id);
                intercepted.insert(target.id);
                target_unavailable[t_idx] = true;
            } else if tick >= interceptor.expires_at_tick {
                spent.insert(interceptor.id);
            } else {
                target_unavailable[t_idx] = true;
            }
        }

        let mut open_target_indices: Vec<usize> = (0..targets.len())
            .filter(|&i| !target_unavailable[i])
            .collect();
        let mut shots = Vec::new();
        let mut reloads = Vec::new();

        if !open_target_indices.is_empty() && !batteries.is_empty() {
            open_target_indices.sort_unstable_by_key(|&i| targets[i].min_x);
            let max_target_span = open_target_indices
                .iter()
                .map(|&i| targets[i].max_x - targets[i].min_x)
                .max()
                .unwrap_or(0);
            let mut candidates: Vec<(Reverse<u8>, usize, u64, u32, usize)> = Vec::new();

            for (battery_tile, bx, by, battery_owner, battery_id, charges, range) in batteries {
                candidates.clear();
                let horizon = range.div_ceil(u32::from(SAM_STEPS_PER_TICK)) as usize;
                let x_limit = bx.saturating_add(range);
                let lo = open_target_indices.partition_point(|&i| {
                    targets[i].min_x < bx.saturating_sub(range.saturating_add(max_target_span))
                });
                for &t_idx in &open_target_indices[lo..] {
                    let target = &targets[t_idx];
                    if target.min_x > x_limit {
                        break;
                    }
                    if target_unavailable[t_idx]
                        || bx < target.min_x.saturating_sub(range)
                        || bx > target.max_x.saturating_add(range)
                        || by < target.min_y.saturating_sub(range)
                        || by > target.max_y.saturating_add(range)
                        || battery_owner == target.owner_id
                        || self.players_friendly(battery_owner, target.owner_id)
                    {
                        continue;
                    }
                    let future = target
                        .path
                        .iter()
                        .skip(target.path_cursor)
                        .step_by(target.stride)
                        .take(horizon + 1);
                    if let Some((time, &tile)) = future.enumerate().find(|&(time, &tile)| {
                        let distance = (tile % width).abs_diff(bx).max((tile / width).abs_diff(by));
                        distance <= range
                            && distance.div_ceil(u32::from(SAM_STEPS_PER_TICK)) as usize == time
                    }) {
                        candidates.push((Reverse(target.level), time, target.id, tile, t_idx));
                    }
                }
                candidates.sort_unstable();
                for &(_, travel, target_id, tile, t_idx) in
                    candidates.iter().take(usize::from(charges))
                {
                    target_unavailable[t_idx] = true;
                    reloads.push(battery_id);
                    if travel == 0 {
                        intercepted.insert(target_id);
                        continue;
                    }
                    let id = self.state.next_projectile_id;
                    self.state.next_projectile_id = id.wrapping_add(1).max(1);
                    shots.push(Projectile {
                        id,
                        kind: ProjectileKind::SAMMissile,
                        owner_id: battery_owner,
                        src_tile: battery_tile,
                        dst_tile: tile,
                        path: std::sync::Arc::new(crate::pathfinding::bresenham_line(
                            battery_tile,
                            tile,
                            width,
                        )),
                        path_cursor: 0,
                        steps_per_tick: SAM_STEPS_PER_TICK,
                        active: true,
                        source_fleet_id: None,
                        target_fleet_id: Some(target_id),
                        damage: 0.0,
                        expires_at_tick: tick.saturating_add(travel as u64),
                    });
                }
            }
        }
        for id in reloads {
            self.spend_nuclear_charge(id);
        }
        self.projectiles
            .retain(|p| !spent.contains(&p.id) && !intercepted.contains(&p.id));
        self.projectiles.extend(shots);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{BuildingKind, GameState, Projectile};
    use crate::map::MapTile;
    use crate::player::Player;
    use crate::water_components::WaterComponents;
    use std::sync::Arc;

    fn test_sam_engine(w: u32, h: u32) -> SowEngine {
        let config = GameConfig::default();
        let mut state = GameState::new(1, w, h, config.clone());
        state.phase = GamePhase::Playing;
        let mut defender = Player::new_human(1, "Defender".into(), [0.0, 0.4, 1.0], &config);
        defender.alive = true;
        defender.tile_count = 20;
        let mut attacker = Player::new_human(2, "Attacker".into(), [1.0, 0.2, 0.2], &config);
        attacker.alive = true;
        attacker.tile_count = 20;
        state.register_player(defender);
        state.register_player(attacker);
        for i in 0..(w * h) as usize {
            state.map.terrain[i] = MapTile::from_byte(0b1000_0000);
        }
        SowEngine::new(state, WaterComponents::default())
    }

    #[test]
    fn overlapping_sams_reserve_distinct_nukes() {
        let mut engine = test_sam_engine(512, 512);
        // Two Lv1 SAMs belonging to owner 1 at (100, 100) and (102, 100)
        for (id, x) in [(1, 100), (2, 102)] {
            engine.buildings.push(crate::building::Building {
                id,
                tile_idx: 100 * 512 + x,
                owner_id: 1,
                kind: BuildingKind::SAM,
                level: 1,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            });
        }
        // Twenty incoming targets approach along deterministic paths:
        // 19 Lv1 nukes at distance ~10..=28, and 1 Lv2 nuke at distance 40.
        for i in 0..19u32 {
            let dst = (100 + i) * 512 + (110 + i);
            engine.projectiles.push(Projectile {
                id: u64::from(i + 1),
                kind: ProjectileKind::Nuke { level: 1 },
                owner_id: 2,
                src_tile: dst,
                dst_tile: dst,
                path: Arc::new(crate::pathfinding::bresenham_line(dst, dst + 24 * 512, 512)),
                path_cursor: 0,
                steps_per_tick: 2,
                active: true,
                source_fleet_id: None,
                target_fleet_id: None,
                damage: 0.0,
                expires_at_tick: u64::MAX,
            });
        }
        let prio_dst = 140 * 512 + 100;
        engine.projectiles.push(Projectile {
            id: 99,
            kind: ProjectileKind::Nuke { level: 2 },
            owner_id: 2,
            src_tile: prio_dst,
            dst_tile: prio_dst,
            path: Arc::new(crate::pathfinding::bresenham_line(
                prio_dst,
                100 * 512 + 100,
                512,
            )),
            path_cursor: 0,
            steps_per_tick: 3,
            active: true,
            source_fleet_id: None,
            target_fleet_id: None,
            damage: 0.0,
            expires_at_tick: u64::MAX,
        });

        engine.execute_sam();

        let sam_shots: Vec<u64> = engine
            .projectiles
            .iter()
            .filter(|p| matches!(p.kind, ProjectileKind::SAMMissile))
            .map(|p| p.target_fleet_id.unwrap())
            .collect();
        assert_eq!(sam_shots.len(), 2);
        // First SAM takes Lv2 nuke; second SAM must NOT double-target Lv2, picks closest Lv1.
        assert_eq!(sam_shots, [99, 1]);
    }

    #[test]
    fn sam_missile_intercepts_its_assigned_projectile_only() {
        let mut engine = test_sam_engine(128, 128);
        let sam_tile = 32 * 128 + 32;
        let nuke_adj_1 = 32 * 128 + 33;
        let nuke_adj_2 = 33 * 128 + 32;
        let nuke_far = 80 * 128 + 80;

        for (id, dst) in [(10, nuke_adj_1), (11, nuke_adj_2), (12, nuke_far)] {
            engine.projectiles.push(Projectile {
                id,
                kind: ProjectileKind::Nuke { level: 1 },
                owner_id: 2,
                src_tile: dst,
                dst_tile: dst,
                path: Arc::new(vec![dst]),
                path_cursor: 0,
                steps_per_tick: 2,
                active: true,
                source_fleet_id: None,
                target_fleet_id: None,
                damage: 0.0,
                expires_at_tick: u64::MAX,
            });
        }
        engine.projectiles.push(Projectile {
            id: 50,
            kind: ProjectileKind::SAMMissile,
            owner_id: 1,
            src_tile: sam_tile,
            dst_tile: nuke_adj_1,
            path: Arc::new(vec![sam_tile]),
            path_cursor: 0,
            steps_per_tick: SAM_STEPS_PER_TICK,
            active: true,
            source_fleet_id: None,
            target_fleet_id: Some(11),
            damage: 0.0,
            expires_at_tick: u64::MAX,
        });

        engine.execute_sam();

        let remaining_ids: Vec<u64> = engine.projectiles.iter().map(|p| p.id).collect();
        assert_eq!(remaining_ids, vec![10, 12]);
    }
}
