use crate::app::{InputState, MapContextMenuView, SimState, UiState};
use crate::render::gpu::TextRenderer;
use sow_core::building::{
    CityAnchor, city_construction_radius, euclid_sq, idx_xy, owning_city_for_coord, xy_idx,
};
use sow_core::game::BuildingKind;
use std::cell::RefCell;
use std::collections::HashMap;

const TERRITORY_RGB: [f32; 3] = [0.30, 0.86, 0.66];
const BASE_ALPHA: f32 = 0.35;
const FOCUS_ALPHA: f32 = 0.90;
const MIN_ZOOM_PX_PER_TILE: f32 = 2.0;

#[derive(Clone, PartialEq, Eq)]
struct CityRegionKey {
    my_id: u16,
    map_w: u32,
    map_h: u32,
    terrain_ptr: usize,
    cities: Vec<(u64, u32, u32, u8)>,
    city_base_radius: u32,
    city_radius_per_level: u32,
}

#[derive(Clone, Copy)]
struct RegionSegment {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    horizontal: bool,
    city_a: Option<u64>,
    city_b: Option<u64>,
}

struct CityRegionCache {
    key: CityRegionKey,
    region_of: HashMap<u32, u64>,
    segments: Vec<RegionSegment>,
}

impl CityRegionCache {
    fn region_of(&self, tile_idx: u32) -> Option<u64> {
        self.region_of.get(&tile_idx).copied()
    }
}

thread_local! {
    static CITY_REGION_CACHE: RefCell<Option<CityRegionCache>> = const { RefCell::new(None) };
}

fn build_city_region_cache(
    key: CityRegionKey,
    anchors: &[CityAnchor],
    sim: &SimState,
) -> CityRegionCache {
    let mut region_of: HashMap<u32, u64> = HashMap::new();
    let mut segments = Vec::new();
    let Some(engine) = sim.engine.as_ref() else {
        return CityRegionCache {
            key,
            region_of,
            segments,
        };
    };
    let map = &engine.state.map;
    let w = map.width;
    let h = map.height;
    if w == 0 || h == 0 || anchors.is_empty() {
        return CityRegionCache {
            key,
            region_of,
            segments,
        };
    }

    for &city in anchors {
        let radius = city_construction_radius(city.active_level, &engine.state.config);
        let r_sq = i64::from(radius) * i64::from(radius);
        let min_x = city.x.saturating_sub(radius);
        let max_x = city.x.saturating_add(radius).min(w - 1);
        let min_y = city.y.saturating_sub(radius);
        let max_y = city.y.saturating_add(radius).min(h - 1);
        for ty in min_y..=max_y {
            for tx in min_x..=max_x {
                if euclid_sq(
                    i64::from(tx),
                    i64::from(ty),
                    i64::from(city.x),
                    i64::from(city.y),
                ) > r_sq
                {
                    continue;
                }
                let tile = xy_idx(tx, ty, w);
                if region_of.contains_key(&tile) || !map.terrain[tile as usize].is_land() {
                    continue;
                }
                if let Some(owner_city) =
                    owning_city_for_coord(key.my_id, tx, ty, anchors, &engine.state.config)
                {
                    region_of.insert(tile, owner_city.id);
                }
            }
        }
    }

    // Collect unit boundary edges where both sides are land and at least one side has an owner.
    let mut horiz: Vec<(u32, Option<u64>, Option<u64>, u32)> = Vec::new();
    let mut vert: Vec<(u32, Option<u64>, Option<u64>, u32)> = Vec::new();
    for (&tile, &city_id) in &region_of {
        let (x, y) = idx_xy(tile, w);
        if y > 0 {
            let top_tile = tile - w;
            if map.terrain[top_tile as usize].is_land() {
                let top_owner = region_of.get(&top_tile).copied();
                if top_owner != Some(city_id) {
                    horiz.push((y, top_owner, Some(city_id), x));
                }
            }
        }
        if y + 1 < h {
            let bot_tile = tile + w;
            if map.terrain[bot_tile as usize].is_land() && !region_of.contains_key(&bot_tile) {
                horiz.push((y + 1, Some(city_id), None, x));
            }
        }
        if x > 0 {
            let left_tile = tile - 1;
            if map.terrain[left_tile as usize].is_land() {
                let left_owner = region_of.get(&left_tile).copied();
                if left_owner != Some(city_id) {
                    vert.push((x, left_owner, Some(city_id), y));
                }
            }
        }
        if x + 1 < w {
            let right_tile = tile + 1;
            if map.terrain[right_tile as usize].is_land() && !region_of.contains_key(&right_tile) {
                vert.push((x + 1, Some(city_id), None, y));
            }
        }
    }

    horiz.sort_unstable();
    let mut i = 0;
    while i < horiz.len() {
        let (row, ca, cb, start_x) = horiz[i];
        let mut end_x = start_x + 1;
        i += 1;
        while i < horiz.len()
            && horiz[i].0 == row
            && horiz[i].1 == ca
            && horiz[i].2 == cb
            && horiz[i].3 == end_x
        {
            end_x += 1;
            i += 1;
        }
        segments.push(RegionSegment {
            x0: start_x as f32,
            y0: row as f32,
            x1: end_x as f32,
            y1: row as f32,
            horizontal: true,
            city_a: ca,
            city_b: cb,
        });
    }

    vert.sort_unstable();
    let mut j = 0;
    while j < vert.len() {
        let (col, ca, cb, start_y) = vert[j];
        let mut end_y = start_y + 1;
        j += 1;
        while j < vert.len()
            && vert[j].0 == col
            && vert[j].1 == ca
            && vert[j].2 == cb
            && vert[j].3 == end_y
        {
            end_y += 1;
            j += 1;
        }
        segments.push(RegionSegment {
            x0: col as f32,
            y0: start_y as f32,
            x1: col as f32,
            y1: end_y as f32,
            horizontal: false,
            city_a: ca,
            city_b: cb,
        });
    }

    CityRegionCache {
        key,
        region_of,
        segments,
    }
}

/// Draws cached Voronoi-like city region borders when placing structures, opening the
/// radial menu on own land, or inspecting a City.
pub(crate) fn render_city_regions(
    text: &mut TextRenderer,
    sim: &SimState,
    ui: &UiState,
    input: &InputState,
    sf: f32,
) {
    let sf = sf.max(0.01);
    let zoom_scaled = input.camera_zoom / sf;
    if !zoom_scaled.is_finite() || zoom_scaled < MIN_ZOOM_PX_PER_TILE {
        return;
    }
    let Some(engine) = sim.engine.as_ref() else {
        return;
    };
    if engine.legacy_building_rules {
        return;
    }
    let my_id = sim.my_player_id.unwrap_or(ui.app.hud_state.my_player_id);
    if my_id == 0 {
        return;
    }
    let map = &engine.state.map;
    if map.width == 0 || map.height == 0 {
        return;
    }

    let placement = ui.app.hud_state.building_placement;
    let menu = input.map_context_menu;
    let show_for_placement = placement.is_some();
    let show_for_radial = menu.is_some_and(|m| {
        m.view == MapContextMenuView::Radial
            && (m.tile_idx as usize) < map.terrain.len()
            && map.terrain[m.tile_idx as usize].is_land()
            && map.owner_id(m.tile_idx % map.width, m.tile_idx / map.width) == my_id
    });
    let show_for_city = menu.is_some_and(|m| {
        m.view == MapContextMenuView::BuildingDetails && m.building_kind == Some(BuildingKind::City)
    });
    if !show_for_placement && !show_for_radial && !show_for_city {
        return;
    }

    let mut anchors: Vec<CityAnchor> = engine
        .buildings
        .iter()
        .filter(|b| b.owner_id == my_id && b.kind == BuildingKind::City && b.active_level() > 0)
        .filter_map(|b| CityAnchor::from_building(b, map.width))
        .collect();
    if anchors.is_empty() {
        return;
    }
    anchors.sort_unstable_by_key(|c| c.id);

    let cities_key: Vec<(u64, u32, u32, u8)> = anchors
        .iter()
        .map(|c| (c.id, c.x, c.y, c.active_level))
        .collect();
    let key = CityRegionKey {
        my_id,
        map_w: map.width,
        map_h: map.height,
        terrain_ptr: map.terrain.as_ptr() as usize,
        cities: cities_key,
        city_base_radius: engine.state.config.city_base_radius,
        city_radius_per_level: engine.state.config.city_radius_per_level,
    };

    CITY_REGION_CACHE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let needs_rebuild = guard.as_ref().is_none_or(|cached| cached.key != key);
        if needs_rebuild {
            *guard = Some(build_city_region_cache(key, &anchors, sim));
        }
        let Some(cache) = guard.as_ref() else {
            return;
        };

        let focus_city = if let Some(p) = placement {
            p.city_id.or_else(|| cache.region_of(p.tile_idx))
        } else if show_for_city {
            menu.and_then(|m| {
                engine
                    .buildings
                    .iter()
                    .find(|b| {
                        b.tile_idx == m.tile_idx
                            && b.owner_id == my_id
                            && b.kind == BuildingKind::City
                    })
                    .map(|b| b.id)
            })
        } else {
            menu.and_then(|m| cache.region_of(m.tile_idx))
        };

        let thickness = (1.5 * sf).max(1.0);
        let half_t = thickness * 0.5;
        let max_x = input.screen_w + half_t;
        let max_y = input.screen_h + half_t;
        let base_color = [
            TERRITORY_RGB[0],
            TERRITORY_RGB[1],
            TERRITORY_RGB[2],
            BASE_ALPHA,
        ];
        let focus_color = [
            TERRITORY_RGB[0],
            TERRITORY_RGB[1],
            TERRITORY_RGB[2],
            FOCUS_ALPHA,
        ];

        for seg in &cache.segments {
            let p0 = input.world_to_screen([seg.x0, seg.y0]);
            let p1 = input.world_to_screen([seg.x1, seg.y1]);
            let min_sx = p0[0].min(p1[0]);
            let max_sx = p0[0].max(p1[0]);
            let min_sy = p0[1].min(p1[1]);
            let max_sy = p0[1].max(p1[1]);
            if max_sx < -half_t || min_sx > max_x || max_sy < -half_t || min_sy > max_y {
                continue;
            }
            let focused =
                focus_city.is_some_and(|fc| seg.city_a == Some(fc) || seg.city_b == Some(fc));
            let color = if focused { focus_color } else { base_color };
            if seg.horizontal {
                let width = (p1[0] - p0[0]).abs().max(1.0);
                let dy = p1[1] - p0[1];
                text.push_rect_with_y_offsets(
                    [min_sx, p0[1] - half_t],
                    [width, thickness],
                    [0.0, dy, 0.0, dy],
                    color,
                );
            } else {
                let height = (max_sy - min_sy).max(1.0);
                text.push_rect([p0[0] - half_t, min_sy], [thickness, height], color);
            }
        }
    });
}
