use crate::app::InputState;

#[derive(Clone, Copy)]
pub struct PlacementQuery<'a> {
    pub kind: sow_core::game::BuildingKind,
    pub click_x: i32,
    pub click_y: i32,
    pub map_w: u32,
    pub map_h: u32,
    pub owners: &'a [u16],
    pub terrain: &'a [u8],
    pub my_id: u16,
    pub buildings: &'a [sow_core::protocol::BuildingSnapshot],
    pub city_id: Option<u64>,
    pub config: &'a sow_core::game_config::GameConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlacementDirection {
    Up,
    Right,
    Down,
    Left,
}

impl PlacementDirection {
    pub(crate) fn offset(self) -> (i32, i32) {
        match self {
            Self::Up => (0, -1),
            Self::Right => (1, 0),
            Self::Down => (0, 1),
            Self::Left => (-1, 0),
        }
    }
}

/// Layout for the placement arrows and footprint drag target in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PlacementControls {
    pub center: [f32; 2],
    /// Half side of the square that starts a drag (never below a 48px target).
    pub grab_half: f32,
    pub arrows: [(PlacementDirection, [f32; 2]); 4],
}

pub(crate) fn visible_building_anchor_bounds(
    kind: sow_core::game::BuildingKind,
    map_w: u32,
    map_h: u32,
    input: &InputState,
) -> Option<(i32, i32, i32, i32)> {
    let (width, height) = kind.footprint_dimensions();
    let ([left, top], [right, bottom]) =
        input.world_bounds_for_screen([0.0, 0.0], [input.screen_w, input.screen_h]);
    let min_x = ((left + (width / 2) as f32).ceil() as i32).max(0);
    let min_y = ((top + (height / 2) as f32).ceil() as i32).max(0);
    let max_x = ((right - width.div_ceil(2) as f32).floor() as i32).min(map_w as i32 - 1);
    let max_y = ((bottom - height.div_ceil(2) as f32).floor() as i32).min(map_h as i32 - 1);
    (map_w > 0 && map_h > 0 && min_x <= max_x && min_y <= max_y)
        .then_some((min_x, min_y, max_x, max_y))
}

pub(crate) fn footprint_in_view(
    kind: sow_core::game::BuildingKind,
    x: u32,
    y: u32,
    map_w: u32,
    map_h: u32,
    input: &InputState,
) -> bool {
    if input.tabletop.is_none() {
        return visible_building_anchor_bounds(kind, map_w, map_h, input).is_some_and(
            |(min_x, min_y, max_x, max_y)| {
                (min_x..=max_x).contains(&(x as i32)) && (min_y..=max_y).contains(&(y as i32))
            },
        );
    }
    let footprint = sow_core::building::BuildingFootprint::at(kind, x, y);
    let left = footprint.left as f32;
    let top = footprint.top as f32;
    let bottom = top + footprint.height as f32;
    // Project the top and bottom tile corners of the same footprint drawn on screen.
    (0..=footprint.width).all(|col| {
        [top, bottom].into_iter().all(|y| {
            let [sx, sy] = input.world_to_screen([left + col as f32, y]);
            sx >= 0.0 && sx <= input.screen_w && sy >= 0.0 && sy <= input.screen_h
        })
    })
}

pub(crate) fn placement_controls(
    kind: sow_core::game::BuildingKind,
    tile_idx: u32,
    map_w: u32,
    input: &InputState,
    sf: f32,
) -> PlacementControls {
    let map_w = map_w.max(1);
    let footprint =
        sow_core::building::BuildingFootprint::at(kind, tile_idx % map_w, tile_idx / map_w);
    let center = input.world_to_screen([
        footprint.left as f32 + footprint.width as f32 * 0.5,
        footprint.top as f32 + footprint.height as f32 * 0.5,
    ]);
    let grab_half =
        (footprint.width.max(footprint.height) as f32 * 0.5 * input.camera_zoom).max(24.0 * sf);
    let arrow_offset = grab_half + 20.0 * sf;
    PlacementControls {
        center,
        grab_half,
        arrows: [
            (
                PlacementDirection::Up,
                [center[0], center[1] - arrow_offset],
            ),
            (
                PlacementDirection::Right,
                [center[0] + arrow_offset, center[1]],
            ),
            (
                PlacementDirection::Down,
                [center[0], center[1] + arrow_offset],
            ),
            (
                PlacementDirection::Left,
                [center[0] - arrow_offset, center[1]],
            ),
        ],
    }
}

impl PlacementControls {
    pub(crate) fn grabs(&self, x: f32, y: f32) -> bool {
        (x - self.center[0]).abs() <= self.grab_half && (y - self.center[1]).abs() <= self.grab_half
    }
}

impl crate::app::SowApp {
    pub(crate) fn visible_building_anchor_bounds(
        &self,
        kind: sow_core::game::BuildingKind,
    ) -> Option<(i32, i32, i32, i32)> {
        visible_building_anchor_bounds(kind, self.sim.map_w, self.sim.map_h, &self.input)
    }

    pub(crate) fn building_footprint_is_visible(
        &self,
        kind: sow_core::game::BuildingKind,
        tile: u32,
    ) -> bool {
        let map_w = self.sim.map_w;
        map_w > 0
            && footprint_in_view(
                kind,
                tile % map_w,
                tile / map_w,
                self.sim.map_w,
                self.sim.map_h,
                &self.input,
            )
    }

    /// Controls for the live (not yet submitted) preview at the current camera.
    pub(crate) fn placement_controls(&self) -> Option<PlacementControls> {
        let placement = self
            .ui
            .app
            .hud_state
            .building_placement
            .filter(|p| !p.pending)?;
        Some(placement_controls(
            placement.kind,
            placement.tile_idx,
            self.sim.map_w,
            &self.input,
            crate::web_canvas::device_pixel_ratio() as f32,
        ))
    }
}

const PLACEMENT_CELL_SIZE: u32 = sow_core::building::core::BUILDING_GRID_CELL_SIZE;

#[derive(Default)]
pub struct BuildingPlacementCache {
    tick: Option<u64>,
    map_w: u32,
    map_h: u32,
    grid_w: u32,
    cells: Vec<Vec<usize>>,
    buildings_identity: (usize, usize),
}

impl BuildingPlacementCache {
    pub fn is_legal_site(&mut self, tick: u64, query: &PlacementQuery, tile_idx: u32) -> bool {
        self.rebuild_index(tick, query);
        let Some(map_area) = query.map_w.checked_mul(query.map_h) else {
            return false;
        };
        if tile_idx >= map_area || query.map_w == 0 {
            return false;
        }
        let x = tile_idx % query.map_w;
        let y = tile_idx / query.map_w;
        placement_site_status(query, Some(self), x, y).is_ok()
    }

    fn rebuild_index(&mut self, tick: u64, query: &PlacementQuery) {
        let buildings_identity = (query.buildings.as_ptr() as usize, query.buildings.len());
        if self.tick == Some(tick)
            && self.map_w == query.map_w
            && self.map_h == query.map_h
            && self.buildings_identity == buildings_identity
        {
            return;
        }
        self.tick = Some(tick);
        self.buildings_identity = buildings_identity;
        self.map_w = query.map_w;
        self.map_h = query.map_h;
        self.grid_w = query.map_w.div_ceil(PLACEMENT_CELL_SIZE);
        let grid_h = query.map_h.div_ceil(PLACEMENT_CELL_SIZE);
        let cells_len = (self.grid_w * grid_h) as usize;
        if self.cells.len() < cells_len {
            self.cells.resize_with(cells_len, Vec::new);
        }
        for cell in &mut self.cells[..cells_len] {
            cell.clear();
        }
        if query.map_w > 0 {
            let map_area = query.map_w.saturating_mul(query.map_h);
            for (index, building) in query.buildings.iter().enumerate() {
                if building.tile_idx >= map_area {
                    continue;
                }
                let x = building.tile_idx % query.map_w;
                let y = building.tile_idx / query.map_w;
                let cell =
                    ((y / PLACEMENT_CELL_SIZE) * self.grid_w + x / PLACEMENT_CELL_SIZE) as usize;
                self.cells[cell].push(index);
            }
        }
    }

    fn any_nearby(
        &self,
        query: &PlacementQuery,
        x: u32,
        y: u32,
        range: u32,
        mut test: impl FnMut(&sow_core::protocol::BuildingSnapshot) -> bool,
    ) -> bool {
        if self.grid_w == 0 || self.map_h == 0 {
            return false;
        }
        let max_x = x.saturating_add(range).min(query.map_w - 1);
        let max_y = y.saturating_add(range).min(query.map_h - 1);
        let min_cell_x = x.saturating_sub(range) / PLACEMENT_CELL_SIZE;
        let max_cell_x = max_x / PLACEMENT_CELL_SIZE;
        let min_cell_y = y.saturating_sub(range) / PLACEMENT_CELL_SIZE;
        let max_cell_y = max_y / PLACEMENT_CELL_SIZE;
        for cell_y in min_cell_y..=max_cell_y {
            for cell_x in min_cell_x..=max_cell_x {
                let cell = (cell_y * self.grid_w + cell_x) as usize;
                for &index in &self.cells[cell] {
                    let Some(building) = query.buildings.get(index) else {
                        continue;
                    };
                    let bx = building.tile_idx % query.map_w;
                    let by = building.tile_idx / query.map_w;
                    if bx.abs_diff(x) <= range && by.abs_diff(y) <= range && test(building) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

fn placement_site_status(
    query: &PlacementQuery,
    index: Option<&BuildingPlacementCache>,
    x: u32,
    y: u32,
) -> Result<(), sow_core::building::PlacementError> {
    sow_core::building::validate_building_site(
        query.kind,
        x,
        y,
        query.map_w,
        query.map_h,
        query.my_id,
        |x, y| {
            query
                .owners
                .get((y * query.map_w + x) as usize)
                .copied()
                .unwrap_or(0)
        },
        |x, y| {
            query
                .terrain
                .get((y * query.map_w + x) as usize)
                .copied()
                .unwrap_or(0)
        },
        |footprint| {
            let blocks = |building: &sow_core::protocol::BuildingSnapshot| {
                footprint.intersects(sow_core::building::BuildingFootprint::at(
                    building.kind,
                    building.tile_idx % query.map_w,
                    building.tile_idx / query.map_w,
                ))
            };
            if let Some(index) = index {
                index.any_nearby(query, x, y, 3, blocks)
            } else {
                query.buildings.iter().any(blocks)
            }
        },
    )?;
    let cities = sow_core::building::city_anchors_from_snapshots(query.buildings, query.map_w);
    if query.kind == sow_core::game::BuildingKind::City {
        sow_core::building::validate_city_spacing(query.my_id, x, y, &cities)
    } else {
        sow_core::building::validate_district_city_placement(
            query.my_id,
            x,
            y,
            &cities,
            query.city_id,
            query.config,
            |city| {
                query
                    .buildings
                    .iter()
                    .filter(|b| {
                        b.owner_id == query.my_id
                            && b.kind == query.kind
                            && sow_core::building::owning_city_for_coord(
                                query.my_id,
                                b.tile_idx % query.map_w,
                                b.tile_idx / query.map_w,
                                &cities,
                                query.config,
                            )
                            .is_some_and(|owner_city| owner_city.id == city.id)
                    })
                    .count() as u32
            },
        )
    }
}

pub fn resolve_build_target_tile(query: &PlacementQuery) -> Result<u32, &'static str> {
    resolve_building_placement_tile(query)
}

pub fn resolve_building_placement_tile(query: &PlacementQuery) -> Result<u32, &'static str> {
    resolve_building_placement_tile_indexed(query, None)
}

fn resolve_building_placement_tile_indexed(
    query: &PlacementQuery,
    index: Option<&BuildingPlacementCache>,
) -> Result<u32, &'static str> {
    if query.click_x < 0 || query.click_y < 0 {
        return Err(sow_core::building::PlacementError::OutsideMap.reason_key());
    }
    placement_site_status(query, index, query.click_x as u32, query.click_y as u32)
        .map(|()| query.click_y as u32 * query.map_w + query.click_x as u32)
        .map_err(|error| error.reason_key())
}
