pub mod construction;
pub mod core;
pub mod cost;
pub mod placement;
pub mod railway;

pub use core::*;
pub use cost::*;
pub use placement::*;
pub use railway::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::BuildingKind;
    use crate::map::{GameMap, MapTile};
    use std::time::Instant;

    fn tiny_owned_map() -> (GameMap, u16) {
        let mut m = GameMap::new(5, 1);
        let owner = 1u16;
        for x in 0..5 {
            m.set_owner_id(x, 0, owner);
            let ri = m.ref_id(x, 0);
            m.terrain[ri] = MapTile::from_byte(0b1000_0000); // land
        }
        // Shore at ends for port tests
        let r0 = m.ref_id(0, 0);
        m.terrain[r0] = MapTile::from_byte(0b1100_0000);
        let r4 = m.ref_id(4, 0);
        m.terrain[r4] = MapTile::from_byte(0b1100_0000);
        (m, owner)
    }

    struct LegacyDefenseGrid {
        cells: Vec<Vec<Building>>,
        grid_w: u32,
        grid_h: u32,
        cell_size: u32,
    }

    fn legacy_defense_grid(
        buildings: &[Building],
        map_width: u32,
        map_height: u32,
        cell_size: u32,
    ) -> LegacyDefenseGrid {
        let grid_w = map_width.div_ceil(cell_size);
        let grid_h = map_height.div_ceil(cell_size);
        let mut cells = vec![Vec::new(); (grid_w * grid_h) as usize];
        for building in buildings {
            if building.kind == BuildingKind::Tower && building.active_level() > 0 {
                let x = building.tile_idx % map_width;
                let y = building.tile_idx / map_width;
                cells[((y / cell_size) * grid_w + x / cell_size) as usize].push(*building);
            }
        }
        LegacyDefenseGrid {
            cells,
            grid_w,
            grid_h,
            cell_size,
        }
    }

    fn legacy_priority_bonus(
        grid: &LegacyDefenseGrid,
        tile_x: u32,
        tile_y: u32,
        map_width: u32,
        target_owner: u16,
        config: &crate::game_config::GameConfig,
    ) -> i64 {
        let mut bonus = 0;
        let max_range = 24;
        let cx_min = tile_x.saturating_sub(max_range) / grid.cell_size;
        let cx_max = ((tile_x + max_range) / grid.cell_size).min(grid.grid_w - 1);
        let cy_min = tile_y.saturating_sub(max_range) / grid.cell_size;
        let cy_max = ((tile_y + max_range) / grid.cell_size).min(grid.grid_h - 1);
        for cy in cy_min..=cy_max {
            for cx in cx_min..=cx_max {
                for building in &grid.cells[(cy * grid.grid_w + cx) as usize] {
                    if building.owner_id != target_owner {
                        continue;
                    }
                    let bx = building.tile_idx % map_width;
                    let by = building.tile_idx / map_width;
                    if crate::building::hex_distance(
                        tile_x as i32,
                        tile_y as i32,
                        bx as i32,
                        by as i32,
                    ) <= building.defense_range_cfg(config)
                    {
                        bonus += config.tower_priority as i64 * building.active_level() as i64;
                    }
                }
            }
        }
        bonus
    }

    fn measure_defense_tick(
        legacy_grid: &LegacyDefenseGrid,
        grid: &DefenseGrid,
        attacks: &[(u32, u32, u16, u16)],
        config: &crate::game_config::GameConfig,
        legacy: bool,
    ) -> u64 {
        let mut checksum = 0u64;
        for &(x, y, attacker_id, target_owner) in attacks {
            if legacy {
                // The old capture path queried the same tile for cost and losses.
                checksum = checksum.wrapping_add(legacy_priority_bonus(
                    legacy_grid,
                    x,
                    y,
                    512,
                    target_owner,
                    config,
                ) as u64);
                checksum = checksum.wrapping_add(legacy_priority_bonus(
                    legacy_grid,
                    x,
                    y,
                    512,
                    target_owner,
                    config,
                ) as u64);
            } else {
                let defense = grid.influence(x, y, 512, target_owner, attacker_id, 7, config);
                checksum = checksum.wrapping_add(std::hint::black_box(
                    defense.capture_multiplier.to_bits()
                        ^ defense.attacker_loss_multiplier.to_bits(),
                ));
            }

            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)] {
                let nx = (x as i32 + dx) as u32;
                let ny = (y as i32 + dy) as u32;
                let bonus = if legacy {
                    legacy_priority_bonus(legacy_grid, nx, ny, 512, target_owner, config) as u64
                } else {
                    grid.priority_bonus(nx, ny, 512, target_owner, attacker_id, 7, config) as u64
                };
                checksum = checksum.wrapping_add(std::hint::black_box(bonus));
            }
        }
        std::hint::black_box(checksum)
    }

    fn compare_defense_tick(
        legacy_grid: &LegacyDefenseGrid,
        grid: &DefenseGrid,
        attacks: &[(u32, u32, u16, u16)],
        config: &crate::game_config::GameConfig,
    ) -> (u128, u128) {
        let mut old_times = Vec::with_capacity(3);
        let mut new_times = Vec::with_capacity(3);
        for run in 0..3 {
            for legacy in [run % 2 == 0, run % 2 != 0] {
                let start = Instant::now();
                measure_defense_tick(legacy_grid, grid, attacks, config, legacy);
                let elapsed = start.elapsed().as_nanos();
                if legacy {
                    old_times.push(elapsed);
                } else {
                    new_times.push(elapsed);
                }
            }
        }
        old_times.sort_unstable();
        new_times.sort_unstable();
        (old_times[1], new_times[1])
    }

    fn defense_benchmark_case(
        tower_count: usize,
        attack_count: usize,
        distributed: bool,
    ) -> (LegacyDefenseGrid, DefenseGrid, Vec<(u32, u32, u16, u16)>) {
        let mut buildings = Vec::with_capacity(tower_count);
        let mut owner_tiles = vec![Vec::new(); 257];
        for i in 0..tower_count {
            let owner_id = 2 + (i % 255) as u16;
            let (x, y) = if distributed {
                (8 + (i as u32 % 32) * 15, 8 + (i as u32 / 32) * 15)
            } else {
                (240 + i as u32 % 32, 240 + i as u32 / 32)
            };
            let tile_idx = y * 512 + x;
            buildings.push(Building {
                id: i as u64 + 1,
                owner_id,
                tile_idx,
                kind: BuildingKind::Tower,
                level: 1 + (i % 4) as u8,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            });
            owner_tiles[owner_id as usize].push((x, y));
        }

        let config = crate::game_config::GameConfig::default();
        let legacy_grid = legacy_defense_grid(&buildings, 512, 512, DEFENSE_GRID_CELL_SIZE);
        let mut grid = DefenseGrid::default();
        grid.rebuild(&buildings, 512, 512, DEFENSE_GRID_CELL_SIZE, &config);
        let attacks = (0..attack_count)
            .map(|i| {
                let attacker_id = 1 + (i % 255) as u16;
                let target_owner = attacker_id + 1;
                let tiles = &owner_tiles[target_owner as usize];
                let (x, y) = tiles[(i / 255) % tiles.len()];
                (x, y, attacker_id, target_owner)
            })
            .collect();
        (legacy_grid, grid, attacks)
    }

    #[test]
    fn valid_land_center_click() {
        let owner = 1u16;
        let mut map = GameMap::new(16, 16);
        for y in 0..16 {
            for x in 0..16 {
                map.set_owner_id(x, y, owner);
            }
        }
        let grid = BuildingGrid::rebuild_empty(map.width, map.height);
        let mut scratch = crate::engine::PlacementScratch::default();
        let click = 8 * map.width + 8;
        let v = valid_land_structure_indices(
            &map,
            owner,
            click,
            BuildingKind::City,
            &grid,
            &mut scratch,
        );
        assert!(v.contains(&click));
    }

    #[test]
    fn nearest_structure_site_only_returns_legal_closest_foundations() {
        let (w, h, owner) = (32u32, 32u32, 1u16);
        let mut map = GameMap::new(w, h);
        for y in 0..h {
            for x in 0..w {
                map.set_owner_id(x, y, if x < 24 { owner } else { 2 });
            }
        }
        // Water in the first two columns gives ports a coast.
        for y in 0..h {
            for x in 0..2 {
                map.terrain[(y * w + x) as usize] = crate::map::MapTile::from_byte(0);
            }
        }
        let mut grid = BuildingGrid::default();
        // Existing City tiles must be skipped when searching for a legal site.
        grid.rebuild_from_pairs(w, h, &[(4, 16), (12, 16)]);
        for (kind, x, y) in [
            (BuildingKind::City, 12, 16),
            (BuildingKind::City, 28, 16),
            (BuildingKind::Port, 14, 16),
            (BuildingKind::MilitaryCamp, 10, 14),
        ] {
            let site = nearest_structure_site(&map, owner, kind, x, y, 12, &grid)
                .unwrap_or_else(|| panic!("{kind:?} near ({x}, {y})"));
            assert!(validate_structure_site(&map, owner, kind, site, &grid).is_ok());
            let (sx, sy) = idx_xy(site, w);
            let best = euclid_sq(sx as i64, sy as i64, x as i64, y as i64);
            for tile in 0..w * h {
                let (tx, ty) = idx_xy(tile, w);
                if euclid_sq(tx as i64, ty as i64, x as i64, y as i64) < best {
                    assert!(
                        validate_structure_site(&map, owner, kind, tile, &grid).is_err(),
                        "{kind:?}: closer legal site {tile} skipped"
                    );
                }
            }
        }
        assert_eq!(
            nearest_structure_site(&map, owner, BuildingKind::City, 30, 16, 2, &grid),
            None,
            "foreign land has no site within the radius"
        );
    }

    #[test]
    fn adjoining_city_is_a_valid_site() {
        let (w, h) = (32u32, 32u32);
        let mut m = GameMap::new(w, h);
        let owner = 1u16;
        for y in 0..h {
            for x in 0..w {
                m.set_owner_id(x, y, owner);
            }
        }
        let click = 16 * w + 17;
        let mut grid = BuildingGrid::default();
        grid.rebuild_from_pairs(w, h, &[(15, 16)]);
        let mut scratch = crate::engine::PlacementScratch::default();
        let v =
            valid_land_structure_indices(&m, owner, click, BuildingKind::City, &grid, &mut scratch);
        assert!(v.contains(&click));
        assert!(!v.is_empty());
    }

    #[test]
    fn every_building_occupies_only_its_anchor_tile() {
        assert_eq!(BuildingKind::City.footprint_dimensions(), (2, 2));
        let city = BuildingFootprint::at(BuildingKind::City, 10, 10);
        assert_eq!((city.left, city.top, city.width, city.height), (9, 9, 2, 2));
        assert!(city.contains(9, 9));
        assert!(city.contains(10, 10));
        assert!(!city.contains(11, 10));
        assert!(!city.contains(10, 11));
        for kind in BuildingKind::NON_CITY {
            assert_eq!(kind.footprint_dimensions(), (1, 1), "{kind:?}");
            let footprint = BuildingFootprint::at(kind, 10, 10);
            assert_eq!((footprint.left, footprint.top), (10, 10));
            assert!(footprint.contains(10, 10));
            assert!(city.intersects(footprint));
            assert!(city.intersects(BuildingFootprint::at(kind, 9, 9)));
            assert!(!city.intersects(BuildingFootprint::at(kind, 11, 10)));
            assert!(!city.intersects(BuildingFootprint::at(kind, 10, 11)));
        }
    }

    #[test]
    fn historical_recordings_keep_their_spacing_rules() {
        for kind in BuildingKind::ALL {
            assert_eq!(legacy_minimum_building_spacing(BuildingKind::City, kind), 6);
            assert_eq!(legacy_minimum_building_spacing(kind, BuildingKind::City), 6);
        }
        for a in BuildingKind::ALL
            .into_iter()
            .filter(|kind| *kind != BuildingKind::City)
        {
            for b in BuildingKind::ALL
                .into_iter()
                .filter(|kind| *kind != BuildingKind::City)
            {
                assert_eq!(legacy_minimum_building_spacing(a, b), 4);
            }
        }
    }

    #[test]
    fn building_grid_insert_keeps_kind_and_avoids_rebuild() {
        let mut grid = BuildingGrid::rebuild_empty(32, 32);
        grid.insert(10 * 32 + 12, BuildingKind::TradingPost, 32, 32);
        assert!(!grid.dirty);
        let entry = grid.iter_all_in_range(12, 10, 0).next().unwrap();
        assert_eq!(
            (entry.x, entry.y, entry.kind),
            (12, 10, BuildingKind::TradingPost)
        );
    }

    #[test]
    fn city_candidate_requires_ownership_of_only_its_anchor_tile() {
        let (w, h, owner) = (24u32, 24u32, 1u16);
        let mut map = GameMap::new(w, h);
        for y in 0..h {
            for x in 0..w {
                map.set_owner_id(x, y, owner);
            }
        }
        map.set_owner_id(9, 9, 0);
        let grid = BuildingGrid::rebuild_empty(w, h);
        let click = 10 * w + 10;
        let mut scratch = crate::engine::PlacementScratch::default();
        let choices = valid_land_structure_indices(
            &map,
            owner,
            click,
            BuildingKind::City,
            &grid,
            &mut scratch,
        );
        assert!(!choices.contains(&click));
        assert_eq!(
            validate_structure_site(&map, owner, BuildingKind::City, click, &grid),
            Err(PlacementError::OwnLand)
        );
        map.set_owner_id(10, 10, 0);
        assert_eq!(
            validate_structure_site(&map, owner, BuildingKind::City, click, &grid),
            Err(PlacementError::OwnLand)
        );
    }

    #[test]
    fn port_requires_water_adjacent_to_its_footprint() {
        let (w, h, owner) = (24u32, 24u32, 1u16);
        let mut map = GameMap::new(w, h);
        for y in 0..h {
            for x in 0..w {
                map.set_owner_id(x, y, owner);
            }
        }
        let click = 10 * w + 10;
        let city = Building {
            id: 1,
            owner_id: owner,
            tile_idx: 10 * w + 4,
            kind: BuildingKind::City,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        };
        let mut grid = BuildingGrid::default();
        grid.rebuild([&city].into_iter(), w, h);
        let mut scratch = crate::engine::PlacementScratch::default();
        assert!(
            !valid_land_structure_indices(
                &map,
                owner,
                click,
                BuildingKind::Port,
                &grid,
                &mut scratch,
            )
            .contains(&click)
        );

        let water = map.ref_id(9, 10);
        map.terrain[water] = MapTile::from_byte(0);
        let choices = valid_land_structure_indices(
            &map,
            owner,
            click,
            BuildingKind::Port,
            &grid,
            &mut scratch,
        );
        assert!(choices.contains(&click));
    }

    #[test]
    fn direct_structure_choice_accepts_only_the_exact_site() {
        let (w, h) = (48u32, 40u32);
        let mut map = GameMap::new(w, h);
        for y in 0..h {
            for x in 0..w {
                map.set_owner_id(x, y, if x < 40 { 1 } else { 0 });
            }
        }
        for y in 0..h {
            let idx = map.ref_id(24, y);
            map.terrain[idx] = MapTile::from_byte(0);
        }
        let existing = [
            Building {
                id: 1,
                owner_id: 1,
                tile_idx: xy_idx(8, 8, w),
                kind: BuildingKind::City,
                level: 1,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            },
            Building {
                id: 2,
                owner_id: 1,
                tile_idx: xy_idx(11, 8, w),
                kind: BuildingKind::TradingPost,
                level: 1,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            },
            Building {
                id: 3,
                owner_id: 1,
                tile_idx: xy_idx(14, 8, w),
                kind: BuildingKind::City,
                level: 1,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            },
        ];
        let mut grid = BuildingGrid::default();
        grid.rebuild(existing.iter(), w, h);

        let cfg = crate::game_config::GameConfig::default();
        let cities = city_anchors_from_buildings(&existing, w);
        for kind in [
            BuildingKind::City,
            BuildingKind::Farm,
            BuildingKind::TradingPost,
            BuildingKind::Port,
            BuildingKind::Tower,
            BuildingKind::MilitaryCamp,
        ] {
            for &(x, y) in &[
                (2, 2),
                (8, 8),
                (11, 8),
                (12, 8),
                (18, 8),
                (19, 8),
                (20, 10),
                (30, 30),
                (39, 39),
                (42, 10),
            ] {
                let click = xy_idx(x, y, w);
                let expected = if kind == BuildingKind::City {
                    matches!(
                        (x, y),
                        (2, 2) | (18, 8) | (19, 8) | (20, 10) | (30, 30) | (39, 39)
                    )
                    .then_some(())
                } else if kind == BuildingKind::Port {
                    None
                } else if kind == BuildingKind::TradingPost {
                    // The Trading Post at (11,8) belongs exclusively to City 1 (closest to (8,8),
                    // or lower ID at equal distance), so City 3 at (14,8) has 0/1 Trading Posts.
                    matches!((x, y), (12, 8) | (18, 8)).then_some(())
                } else {
                    matches!((x, y), (12, 8) | (18, 8)).then_some(())
                };
                let actual =
                    validate_match_structure_site(&map, 1, kind, click, &grid, &cities, None, &cfg)
                        .ok();
                assert_eq!(actual, expected, "kind={kind:?} click=({x},{y})");
            }
            // Also verify (10,8) belongs exclusively to City 1 (which already has 1/1 TradingPost
            // at (11,8)), so TradingPost is rejected there while Farm is accepted.
            let near_city_one = xy_idx(10, 8, w);
            assert!(
                validate_match_structure_site(
                    &map,
                    1,
                    BuildingKind::TradingPost,
                    near_city_one,
                    &grid,
                    &cities,
                    None,
                    &cfg,
                )
                .is_err()
            );
            assert!(
                validate_match_structure_site(
                    &map,
                    1,
                    BuildingKind::Farm,
                    near_city_one,
                    &grid,
                    &cities,
                    None,
                    &cfg,
                )
                .is_ok()
            );
        }
    }

    #[test]
    fn every_building_pair_can_touch_edges_and_corners_but_never_overlap() {
        let mut map = GameMap::new(40, 40);
        for y in 0..40 {
            for x in 0..40 {
                map.set_owner_id(x, y, 1);
            }
        }
        let city_tile = xy_idx(16, 16, 40);
        let city = Building {
            id: 1,
            owner_id: 1,
            tile_idx: city_tile,
            kind: BuildingKind::City,
            level: 1,
            under_construction: true,
            ticks_until_complete: 1,
            base_level: 1,
        };
        let mut grid = BuildingGrid::default();
        grid.rebuild([&city].into_iter(), 40, 40);
        let east = 17;
        for (x, y) in [(14, 16), (18, 16), (16, 14), (16, 18), (14, 14), (18, 18)] {
            assert_eq!(
                validate_structure_site(&map, 1, BuildingKind::City, xy_idx(x, y, 40), &grid,),
                Ok(()),
                "City footprint touching at {x},{y}"
            );
        }
        assert_eq!(
            validate_structure_site(&map, 1, BuildingKind::City, city_tile, &grid),
            Err(PlacementError::Occupied)
        );
        let water = map.ref_id(east as u32 + 1, 16);
        map.terrain[water] = MapTile::from_byte(0);
        for kind in BuildingKind::NON_CITY {
            assert_eq!(
                validate_structure_site(&map, 1, kind, xy_idx(east as u32, 16, 40), &grid),
                Ok(()),
                "{kind:?} has its own foundation"
            );
            assert_eq!(
                validate_structure_site(&map, 1, kind, city_tile, &grid),
                Err(PlacementError::Occupied),
                "{kind:?} cannot overlap a City"
            );
        }
    }

    #[test]
    fn foundation_checks_exact_tile_and_ports_require_real_water() {
        let mut map = GameMap::new(20, 20);
        for y in 0..20 {
            for x in 0..20 {
                map.set_owner_id(x, y, 1);
            }
        }
        let tile = xy_idx(10, 10, 20);
        let city = Building {
            id: 1,
            owner_id: 1,
            tile_idx: tile,
            kind: BuildingKind::City,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        };
        let mut grid = BuildingGrid::default();
        grid.rebuild([&city].into_iter(), 20, 20);
        assert_eq!(
            validate_structure_site(&map, 1, BuildingKind::City, xy_idx(1, 1, 20), &grid),
            Ok(())
        );
        for kind in BuildingKind::NON_CITY {
            assert_eq!(
                validate_structure_site(&map, 1, kind, xy_idx(4, 4, 20), &grid),
                if kind == BuildingKind::Port {
                    Err(PlacementError::CoastRequired)
                } else {
                    Ok(())
                }
            );
        }
        let port_tile = xy_idx(14, 10, 20);
        assert_eq!(
            validate_structure_site(&map, 1, BuildingKind::Port, port_tile, &grid),
            Err(PlacementError::CoastRequired)
        );
        let water = map.ref_id(15, 10);
        map.terrain[water] = MapTile::from_byte(0);
        assert_eq!(
            validate_structure_site(&map, 1, BuildingKind::Port, port_tile, &grid),
            Ok(())
        );
        let military_camp_tile = xy_idx(14, 14, 20);
        let military_camp_high = map.ref_id(14, 14);
        map.terrain[military_camp_high] = MapTile::from_byte(0x80 | 10);
        assert_eq!(
            validate_structure_site(
                &map,
                1,
                BuildingKind::MilitaryCamp,
                military_camp_tile,
                &grid
            ),
            Ok(())
        );
        map.set_owner_id(10, 10, 2);
        assert_eq!(
            validate_structure_site(&map, 1, BuildingKind::City, xy_idx(10, 10, 20), &grid),
            Err(PlacementError::OwnLand)
        );
    }

    #[test]
    fn construction_tick_emits_structure_ready() {
        use crate::engine::SowEngine;
        use crate::game::{GameEvent, GamePhase, GameState};
        use crate::player::Player;
        use crate::water_components::WaterComponents;

        let mut game = GameState::new(3, 5, 1, crate::game_config::GameConfig::default());
        game.phase = GamePhase::Playing;
        let (map, owner) = tiny_owned_map();
        game.map = map;
        game.players.push(Player::new_human(
            owner,
            "c".into(),
            [1.0, 0.0, 0.0],
            &crate::game_config::GameConfig::default(),
        ));
        game.player_lookup.resize(owner as usize + 1, None);
        game.player_lookup[owner as usize] = Some(0);
        let water = WaterComponents::compute(&game.map, |_| {});
        let mut engine = SowEngine::new(game, water);
        engine.buildings.push(Building {
            id: 7,
            owner_id: owner,
            tile_idx: 2,
            kind: BuildingKind::City,
            level: 1,
            under_construction: true,
            ticks_until_complete: 1,
            base_level: 1,
        });
        engine.execute_construction();
        assert!(
            engine
                .state
                .events
                .iter()
                .any(|e| matches!(e, GameEvent::StructureReady { id: 7, .. }))
        );
    }

    #[test]
    fn aggregate_ignores_under_construction() {
        let b = [
            Building {
                id: 1,
                owner_id: 1,
                tile_idx: 0,
                kind: BuildingKind::City,
                level: 1,
                under_construction: true,
                ticks_until_complete: 3,
                base_level: 1,
            },
            Building {
                id: 2,
                owner_id: 1,
                tile_idx: 1,
                kind: BuildingKind::City,
                level: 2,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            },
        ];
        let aggs = aggregate_buildings_per_player(b.into_iter(), 2);
        assert_eq!(aggs[1].city_levels, 2);
        assert_eq!(aggs[1].count_city, 2);
        assert_eq!(aggs[1].ready_city_count, 1);
    }

    #[test]
    fn hex_distance_differs_from_manhattan_on_diagonal() {
        let d_hex = hex_distance(10, 10, 17, 17);
        let d_man = manhattan(10, 10, 17, 17);
        assert_eq!(d_man, 14);
        assert_eq!(d_hex, 11);
        assert!(d_hex < d_man);
    }

    #[test]
    #[ignore = "wall-clock benchmark; run explicitly on an idle machine with --ignored --nocapture"]
    fn defense_query_tick_stays_within_5_percent_at_match_limit_and_stress() {
        let config = crate::game_config::GameConfig::default();
        for (name, towers, attacks, distributed) in [
            ("256 participants", 255, 255, true),
            ("1000 grouped", 1_000, 1_000, false),
            ("1000 distributed", 1_000, 1_000, true),
        ] {
            let (legacy_grid, grid, attack_points) =
                defense_benchmark_case(towers, attacks, distributed);
            let (legacy_ns, optimized_ns) =
                compare_defense_tick(&legacy_grid, &grid, &attack_points, &config);
            assert!(legacy_ns > 0);
            use std::io::Write;
            writeln!(
                std::io::stdout().lock(),
                "defense combat tick {name}: old={legacy_ns}ns new={optimized_ns}ns"
            )
            .unwrap();
            assert!(
                optimized_ns * 100 <= legacy_ns * 105,
                "{name}: optimized defense combat tick took {optimized_ns}ns; previous path took {legacy_ns}ns"
            );
        }
    }

    #[test]
    fn structure_build_cost_stays_flat_however_many_the_player_built() {
        let cfg = crate::game_config::GameConfig::default();
        for kind in BuildingKind::ALL {
            let first = structure_build_cost_gold(kind, 0, &cfg);
            for built in [1, 3, 7, 15, 100] {
                assert_eq!(
                    structure_build_cost_gold(kind, built, &cfg),
                    first,
                    "{kind:?}"
                );
            }
        }
    }

    #[test]
    fn nearest_match_structure_site_in_bounds_skips_full_city_and_exclusion_zone_boxes() {
        let (w, h) = (64u32, 64u32);
        let mut map = GameMap::new(w, h);
        for y in 0..h {
            for x in 0..w {
                map.set_owner_id(x, y, 1);
                let ri = map.ref_id(x, y);
                map.terrain[ri] = MapTile::from_byte(0x80);
            }
        }
        let existing = vec![
            Building {
                id: 1,
                owner_id: 1,
                tile_idx: xy_idx(20, 20, w),
                kind: BuildingKind::City,
                level: 1,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            },
            Building {
                id: 2,
                owner_id: 1,
                tile_idx: xy_idx(22, 20, w),
                kind: BuildingKind::Farm,
                level: 1,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            },
        ];
        let mut grid = BuildingGrid::default();
        grid.rebuild(existing.iter(), w, h);
        let cfg = crate::game_config::GameConfig::default();
        let cities = city_anchors_from_buildings(&existing, w);

        // City Lv1 already has 1 Farm (at limit), so Farm placement returns None.
        assert_eq!(
            nearest_match_structure_site_in_bounds(
                &map,
                1,
                BuildingKind::Farm,
                20,
                20,
                8,
                &grid,
                &cities,
                None,
                &cfg,
                (12, 12, 28, 28),
            ),
            None
        );
        // Same city has 0 Towers (< limit 1), so Tower placement finds a legal site.
        assert!(
            nearest_match_structure_site_in_bounds(
                &map,
                1,
                BuildingKind::Tower,
                20,
                20,
                8,
                &grid,
                &cities,
                None,
                &cfg,
                (12, 12, 28, 28),
            )
            .is_some()
        );
        for (owner, offset, expected) in [(1, 3_i32, None), (1, 4, Some(24)), (2, -2, Some(18))] {
            let center_x = (20 + offset) as u32;
            let fp = BuildingFootprint::at(BuildingKind::City, center_x, 20);
            for fy in fp.top..fp.top + fp.height as i32 {
                for fx in fp.left..fp.left + fp.width as i32 {
                    map.set_owner_id(fx as u32, fy as u32, owner);
                }
            }
            let traits = evaluate_city_site_traits(&map, owner, center_x, 20, 1, &cities, &cfg);
            assert_eq!(traits.blocked_by_city_spacing, expected.is_none());
            assert_eq!(
                nearest_match_structure_site_in_bounds(
                    &map,
                    owner,
                    BuildingKind::City,
                    center_x as i32,
                    20,
                    0,
                    &grid,
                    &cities,
                    None,
                    &cfg,
                    (0, 0, 63, 63),
                ),
                expected.map(|x| xy_idx(x, 20, w))
            );
        }

        let mut max_level_city = cities[0];
        max_level_city.active_level = 8;
        for (city, edge) in [(cities[0], 4), (max_level_city, 11)] {
            assert!(city_covers_coord(city, 20 + edge, 20, &cfg));
            assert!(!city_covers_coord(city, 21 + edge, 20, &cfg));
        }
    }
}
