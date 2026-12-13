use super::core::{Building, BuildingGrid};
use crate::game::BuildingKind;
use crate::game_config::GameConfig;
use crate::map::{GameMap, TerrainType};
use crate::protocol::BuildingSnapshot;

/// Frozen spacing used exclusively when verifying pre-v3 recordings.
const LEGACY_CITY_SPACING: i32 = 6;
const LEGACY_BUILDING_SPACING: i32 = 4;
/// Minimum center-to-center distance between cities of the same owner.
pub const CITY_MIN_SPACING: u32 = 4;
/// Bounded AI candidate search, independent of legal building adjacency.
const STRUCTURE_SEARCH_RADIUS_SQ: i64 = 36;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildingFootprint {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

impl BuildingFootprint {
    #[inline]
    pub const fn at(kind: BuildingKind, anchor_x: u32, anchor_y: u32) -> Self {
        let (width, height) = kind.footprint_dimensions();
        Self::with_size(anchor_x, anchor_y, width, height)
    }

    #[inline]
    pub(crate) const fn legacy_at(anchor_x: u32, anchor_y: u32) -> Self {
        Self::with_size(anchor_x, anchor_y, 4, 4)
    }

    #[inline]
    const fn with_size(anchor_x: u32, anchor_y: u32, width: u32, height: u32) -> Self {
        Self {
            left: anchor_x as i32 - (width as i32 / 2),
            top: anchor_y as i32 - (height as i32 / 2),
            width,
            height,
        }
    }

    #[inline]
    pub const fn intersects(self, other: Self) -> bool {
        self.left < other.left + other.width as i32
            && other.left < self.left + self.width as i32
            && self.top < other.top + other.height as i32
            && other.top < self.top + self.height as i32
    }

    #[inline]
    pub const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left
            && x < self.left + self.width as i32
            && y >= self.top
            && y < self.top + self.height as i32
    }
}

impl BuildingKind {
    #[inline]
    pub const fn footprint_dimensions(self) -> (u32, u32) {
        if matches!(self, BuildingKind::City) {
            (2, 2)
        } else {
            (1, 1)
        }
    }
}

#[inline]
pub(crate) const fn legacy_minimum_building_spacing(a: BuildingKind, b: BuildingKind) -> i32 {
    if matches!(a, BuildingKind::City) || matches!(b, BuildingKind::City) {
        LEGACY_CITY_SPACING
    } else {
        LEGACY_BUILDING_SPACING
    }
}

#[inline]
pub fn idx_xy(idx: u32, w: u32) -> (u32, u32) {
    (idx % w, idx / w)
}

#[inline]
pub fn xy_idx(x: u32, y: u32, w: u32) -> u32 {
    y * w + x
}

#[inline]
pub fn euclid_sq(ax: i64, ay: i64, bx: i64, by: i64) -> i64 {
    let dx = ax - bx;
    let dy = ay - by;
    dx * dx + dy * dy
}

#[inline]
pub fn manhattan(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    (ax - bx).abs() + (ay - by).abs()
}

/// Odd-r offset hex distance (matches map neighbor topology).
#[inline]
pub fn hex_distance(x1: i32, y1: i32, x2: i32, y2: i32) -> i32 {
    let r1 = y1;
    let q1 = x1 - (y1 - (y1 & 1)) / 2;
    let s1 = -q1 - r1;
    let r2 = y2;
    let q2 = x2 - (y2 - (y2 & 1)) / 2;
    let s2 = -q2 - r2;
    ((q1 - q2).abs() + (r1 - r2).abs() + (s1 - s2).abs()) / 2
}

/// Land shoreline tile: land terrain with shoreline bit.
pub fn is_shore_land_tile(map: &GameMap, x: u32, y: u32) -> bool {
    let t = map.terrain[map.ref_id(x, y)];
    t.is_land() && t.is_shoreline()
}

fn is_land_structure_tile(map: &GameMap, x: u32, y: u32) -> bool {
    matches!(
        map.terrain_type(x, y),
        TerrainType::Land | TerrainType::Highland | TerrainType::Mountain
    )
}

pub fn footprint_fits(map: &GameMap, owner_id: u16, footprint: BuildingFootprint) -> bool {
    for y in footprint.top..footprint.top + footprint.height as i32 {
        for x in footprint.left..footprint.left + footprint.width as i32 {
            if !map.is_valid_coord(x, y)
                || map.owner_id(x as u32, y as u32) != owner_id
                || !is_land_structure_tile(map, x as u32, y as u32)
            {
                return false;
            }
        }
    }
    true
}

fn footprint_touches_water(map: &GameMap, footprint: BuildingFootprint) -> bool {
    let mut touches_water = false;
    for y in footprint.top..footprint.top + footprint.height as i32 {
        for x in footprint.left..footprint.left + footprint.width as i32 {
            if !map.is_valid_coord(x, y) {
                continue;
            }
            map.for_each_neighbor(x as u32, y as u32, |nx, ny| {
                if !map.terrain[map.ref_id(nx, ny)].is_land() {
                    touches_water = true;
                }
            });
        }
    }
    touches_water
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlacementError {
    OutsideMap,
    OwnLand,
    Occupied,
    CoastRequired,
    LowlandRequired,
    CityRequired,
    TooCloseToCity,
    OutsideCityRange,
    CityDistrictLimit,
}

impl PlacementError {
    pub const fn reason_key(self) -> &'static str {
        match self {
            Self::OutsideMap => "hud.build_outside_map",
            Self::OwnLand => "hud.build_owned_land",
            Self::Occupied => "hud.build_occupied",
            Self::CoastRequired => "hud.build_coast_required",
            Self::LowlandRequired => "hud.build_military_camp_lowland_required",
            Self::CityRequired => "hud.build_occupied",
            Self::TooCloseToCity => "hud.build_too_close_to_city",
            Self::OutsideCityRange => "hud.build_outside_city_range",
            Self::CityDistrictLimit => "hud.build_city_district_limit",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CityAnchor {
    pub id: u64,
    pub owner_id: u16,
    pub x: u32,
    pub y: u32,
    pub active_level: u8,
}

impl CityAnchor {
    #[inline]
    pub fn from_building(b: &Building, map_width: u32) -> Option<Self> {
        if b.kind != BuildingKind::City || map_width == 0 {
            return None;
        }
        Some(Self {
            id: b.id,
            owner_id: b.owner_id,
            x: b.tile_idx % map_width,
            y: b.tile_idx / map_width,
            active_level: b.active_level(),
        })
    }

    #[inline]
    pub fn from_snapshot(b: &BuildingSnapshot, map_width: u32) -> Option<Self> {
        if b.kind != BuildingKind::City || map_width == 0 {
            return None;
        }
        Some(Self {
            id: b.id,
            owner_id: b.owner_id,
            x: b.tile_idx % map_width,
            y: b.tile_idx / map_width,
            active_level: b.active_level(),
        })
    }
}

pub fn city_anchors_from_buildings(buildings: &[Building], map_width: u32) -> Vec<CityAnchor> {
    buildings
        .iter()
        .filter_map(|b| CityAnchor::from_building(b, map_width))
        .collect()
}

pub fn city_anchors_from_snapshots(
    buildings: &[BuildingSnapshot],
    map_width: u32,
) -> Vec<CityAnchor> {
    buildings
        .iter()
        .filter_map(|b| CityAnchor::from_snapshot(b, map_width))
        .collect()
}

/// Construction radius in tiles for a City at `city_level`.
#[inline]
pub fn city_construction_radius(city_level: u8, cfg: &GameConfig) -> u32 {
    let base = cfg.city_base_radius.max(4);
    let step = cfg.city_radius_per_level;
    base.saturating_add(u32::from(city_level.saturating_sub(1)).saturating_mul(step))
}

#[inline]
pub fn city_blocks_foundation(city: CityAnchor, owner_id: u16, x: u32, y: u32) -> bool {
    city.owner_id == owner_id
        && euclid_sq(
            i64::from(x),
            i64::from(y),
            i64::from(city.x),
            i64::from(city.y),
        ) < i64::from(CITY_MIN_SPACING).pow(2)
}

#[inline]
pub fn city_covers_coord(city: CityAnchor, x: u32, y: u32, cfg: &GameConfig) -> bool {
    if city.active_level == 0 {
        return false;
    }
    let radius = i64::from(city_construction_radius(city.active_level, cfg));
    euclid_sq(
        i64::from(x),
        i64::from(y),
        i64::from(city.x),
        i64::from(city.y),
    ) <= radius * radius
}

pub fn validate_city_spacing(
    owner_id: u16,
    x: u32,
    y: u32,
    cities: &[CityAnchor],
) -> Result<(), PlacementError> {
    if cities
        .iter()
        .any(|&city| city_blocks_foundation(city, owner_id, x, y))
    {
        return Err(PlacementError::TooCloseToCity);
    }
    Ok(())
}

/// Maximum number of districts of the same kind one City owns (exclusive nearest-City
/// membership): one more every two levels, so 1 at Lv1–2, 2 at Lv3–4, 3 at Lv5–6 and 4 at
/// Lv7–8. Level 0 (a foundation) owns none.
#[inline]
pub const fn city_district_kind_limit(city_level: u8) -> u32 {
    let level = if city_level > 8 { 8 } else { city_level };
    level.div_ceil(2) as u32
}

pub fn validate_district_city_range(
    owner_id: u16,
    x: u32,
    y: u32,
    cities: &[CityAnchor],
    required_city_id: Option<u64>,
    cfg: &GameConfig,
) -> Result<(), PlacementError> {
    let covered = cities.iter().any(|&city| {
        city.owner_id == owner_id
            && required_city_id.is_none_or(|id| city.id == id)
            && city_covers_coord(city, x, y, cfg)
    });
    if covered {
        Ok(())
    } else {
        Err(PlacementError::OutsideCityRange)
    }
}

/// Single canonical owning City for `(x, y)` among owned active covering Cities:
/// picks the nearest covering City, breaking ties by highest active level then lowest ID.
#[inline]
pub fn owning_city_for_coord(
    owner_id: u16,
    x: u32,
    y: u32,
    cities: &[CityAnchor],
    cfg: &GameConfig,
) -> Option<CityAnchor> {
    let mut best: Option<(i64, std::cmp::Reverse<u8>, u64, CityAnchor)> = None;
    for &city in cities {
        if city.owner_id != owner_id || !city_covers_coord(city, x, y, cfg) {
            continue;
        }
        let dist_sq = euclid_sq(
            i64::from(x),
            i64::from(y),
            i64::from(city.x),
            i64::from(city.y),
        );
        let key = (dist_sq, std::cmp::Reverse(city.active_level), city.id);
        if best.is_none_or(|(bd, bl, bid, _)| key < (bd, bl, bid)) {
            best = Some((dist_sq, std::cmp::Reverse(city.active_level), city.id, city));
        }
    }
    best.map(|(_, _, _, city)| city)
}

/// Validates that `(x, y)` belongs to one owning City (`required_city_id` if specified)
/// and that owning City still has capacity for another district of `kind`.
pub fn validate_district_city_placement(
    owner_id: u16,
    x: u32,
    y: u32,
    cities: &[CityAnchor],
    required_city_id: Option<u64>,
    cfg: &GameConfig,
    count_kind_in_city: impl Fn(CityAnchor) -> u32,
) -> Result<(), PlacementError> {
    let Some(owner_city) = owning_city_for_coord(owner_id, x, y, cities, cfg) else {
        return Err(PlacementError::OutsideCityRange);
    };
    if required_city_id.is_some_and(|id| owner_city.id != id) {
        return Err(PlacementError::OutsideCityRange);
    }
    if count_kind_in_city(owner_city) < city_district_kind_limit(owner_city.active_level) {
        Ok(())
    } else {
        Err(PlacementError::CityDistrictLimit)
    }
}

#[inline]
pub fn max_covering_city_level(
    owner_id: u16,
    x: u32,
    y: u32,
    cities: &[CityAnchor],
    cfg: &GameConfig,
) -> u8 {
    owning_city_for_coord(owner_id, x, y, cities, cfg).map_or(0, |city| city.active_level)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CitySiteTraits {
    pub has_coastal_port_access: bool,
    pub coastal_water_tiles: u32,
    pub land_tiles: u32,
    pub highland_tiles: u32,
    pub mountain_tiles: u32,
    pub total_buildable_tiles: u32,
    pub blocked_by_city_spacing: bool,
}

/// Evaluates terrain pros and cons inside the founding City's build radius.
pub fn evaluate_city_site_traits(
    map: &GameMap,
    owner_id: u16,
    x: u32,
    y: u32,
    level: u8,
    cities: &[CityAnchor],
    cfg: &GameConfig,
) -> CitySiteTraits {
    let mut traits = CitySiteTraits::default();
    if map.width == 0 || map.height == 0 || x >= map.width || y >= map.height {
        return traits;
    }
    let radius = city_construction_radius(level, cfg) as i32;
    let r_sq = i64::from(radius) * i64::from(radius);
    let min_x = (x as i32 - radius).max(0);
    let max_x = (x as i32 + radius).min(map.width as i32 - 1);
    let min_y = (y as i32 - radius).max(0);
    let max_y = (y as i32 + radius).min(map.height as i32 - 1);
    for ty in min_y..=max_y {
        for tx in min_x..=max_x {
            if euclid_sq(i64::from(tx), i64::from(ty), i64::from(x), i64::from(y)) > r_sq {
                continue;
            }
            let (ux, uy) = (tx as u32, ty as u32);
            match map.terrain_type(ux, uy) {
                TerrainType::Water | TerrainType::Lake => {
                    traits.coastal_water_tiles += 1;
                }
                TerrainType::Land => {
                    traits.land_tiles += 1;
                    traits.total_buildable_tiles += 1;
                    if is_shore_land_tile(map, ux, uy) {
                        traits.has_coastal_port_access = true;
                    }
                }
                TerrainType::Highland => {
                    traits.highland_tiles += 1;
                    traits.total_buildable_tiles += 1;
                    if is_shore_land_tile(map, ux, uy) {
                        traits.has_coastal_port_access = true;
                    }
                }
                TerrainType::Mountain => {
                    traits.mountain_tiles += 1;
                    traits.total_buildable_tiles += 1;
                }
            }
        }
    }
    traits.blocked_by_city_spacing = validate_city_spacing(owner_id, x, y, cities).is_err();
    traits
}

/// Fast necessary check for whether a coastal Port can sit inside `radius` of `(cx, cy)`.
pub fn city_has_coastal_water_in_range(map: &GameMap, cx: u32, cy: u32, radius: u32) -> bool {
    if map.width == 0 || map.height == 0 || cx >= map.width || cy >= map.height {
        return false;
    }
    // The Port's bordering tiles extend one cell past either axis and less than two diagonally.
    let scan_r = radius.saturating_add(1);
    let max_dist_r = i64::from(radius.saturating_add(2));
    let max_dist_sq = max_dist_r * max_dist_r;
    let min_x = cx.saturating_sub(scan_r);
    let max_x = cx.saturating_add(scan_r).min(map.width - 1);
    let min_y = cy.saturating_sub(scan_r);
    let max_y = cy.saturating_add(scan_r).min(map.height - 1);
    let cxi = i64::from(cx);
    let cyi = i64::from(cy);
    for y in min_y..=max_y {
        let dy = i64::from(y) - cyi;
        let row_offset = (y * map.width) as usize;
        for x in min_x..=max_x {
            let dx = i64::from(x) - cxi;
            if dx * dx + dy * dy <= max_dist_sq && !map.terrain[row_offset + x as usize].is_land() {
                return true;
            }
        }
    }
    false
}

/// Calls `visit(water_tile)` for every water tile immediately bordering a structure footprint.
pub fn for_each_structure_coastal_water_tile(
    map: &GameMap,
    kind: BuildingKind,
    tile_idx: u32,
    mut visit: impl FnMut(u32),
) {
    if map.width == 0 || map.height == 0 || tile_idx >= map.width.saturating_mul(map.height) {
        return;
    }
    let (x, y) = idx_xy(tile_idx, map.width);
    let footprint = BuildingFootprint::at(kind, x, y);
    let left = footprint.left.saturating_sub(1).max(0);
    let top = footprint.top.saturating_sub(1).max(0);
    let right = (footprint.left + footprint.width as i32).min(map.width as i32 - 1);
    let bottom = (footprint.top + footprint.height as i32).min(map.height as i32 - 1);
    for fy in top..=bottom {
        for fx in left..=right {
            if footprint.contains(fx, fy) {
                continue;
            }
            let tile = fy as u32 * map.width + fx as u32;
            if map.terrain[tile as usize].is_water() {
                visit(tile);
            }
        }
    }
}

/// Returns true if the selected structure footprint centered around `(x, y)` touches water.
pub fn structure_footprint_touches_water(
    kind: BuildingKind,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    terrain_at: impl Fn(u32, u32) -> u8,
) -> bool {
    let footprint = BuildingFootprint::at(kind, x, y);
    for fy in footprint.top - 1..=footprint.top + footprint.height as i32 {
        for fx in footprint.left - 1..=footprint.left + footprint.width as i32 {
            if fx >= 0
                && fy >= 0
                && fx < width as i32
                && fy < height as i32
                && terrain_at(fx as u32, fy as u32) & 0x80 == 0
            {
                return true;
            }
        }
    }
    false
}

/// Shared per-cell rules also identify the exact conflicts in a selected foundation.
pub fn validate_building_cell(
    _kind: BuildingKind,
    owner_id: u16,
    tile_owner: u16,
    terrain: u8,
) -> Result<(), PlacementError> {
    if owner_id == 0 || tile_owner != owner_id || terrain & 0x80 == 0 {
        return Err(PlacementError::OwnLand);
    }
    Ok(())
}

/// One placement rule for simulation, preview and guides. Adjoining bases are legal.
pub fn validate_building_site(
    kind: BuildingKind,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    owner_id: u16,
    owner_at: impl Fn(u32, u32) -> u16,
    terrain_at: impl Fn(u32, u32) -> u8,
    occupied: impl FnOnce(BuildingFootprint) -> bool,
) -> Result<(), PlacementError> {
    let footprint = BuildingFootprint::at(kind, x, y);
    if width == 0
        || height == 0
        || x >= width
        || y >= height
        || footprint.left < 0
        || footprint.top < 0
        || footprint.left + footprint.width as i32 > width as i32
        || footprint.top + footprint.height as i32 > height as i32
    {
        return Err(PlacementError::OutsideMap);
    }
    for fy in footprint.top..footprint.top + footprint.height as i32 {
        for fx in footprint.left..footprint.left + footprint.width as i32 {
            let (fx, fy) = (fx as u32, fy as u32);
            let terrain = terrain_at(fx, fy);
            validate_building_cell(kind, owner_id, owner_at(fx, fy), terrain)?;
        }
    }
    if occupied(footprint) {
        return Err(PlacementError::Occupied);
    }
    if kind == BuildingKind::Port
        && !structure_footprint_touches_water(kind, x, y, width, height, &terrain_at)
    {
        return Err(PlacementError::CoastRequired);
    }
    Ok(())
}

pub fn validate_structure_site(
    map: &GameMap,
    owner_id: u16,
    kind: BuildingKind,
    tile: u32,
    existing: &BuildingGrid,
) -> Result<(), PlacementError> {
    if map.width == 0 || tile >= map.width.saturating_mul(map.height) {
        return Err(PlacementError::OutsideMap);
    }
    let (x, y) = idx_xy(tile, map.width);
    validate_building_site(
        kind,
        x,
        y,
        map.width,
        map.height,
        owner_id,
        |fx, fy| map.owner_id(fx, fy),
        |fx, fy| map.terrain[map.ref_id(fx, fy)].as_byte(),
        |footprint| {
            existing.iter_all_in_range(x, y, 3).any(|building| {
                footprint.intersects(BuildingFootprint::at(building.kind, building.x, building.y))
            })
        },
    )
}

/// Counts existing non-city districts of `kind` owned by `owner_id` whose owning City is `city`.
#[inline]
pub fn count_district_kind_in_city(
    map: &GameMap,
    owner_id: u16,
    kind: BuildingKind,
    existing: &BuildingGrid,
    city: CityAnchor,
    cities: &[CityAnchor],
    cfg: &GameConfig,
) -> u32 {
    let radius = city_construction_radius(city.active_level, cfg);
    existing
        .iter_non_city_in_range(city.x, city.y, radius)
        .filter(|b| {
            b.kind == kind
                && map.owner_id(b.x, b.y) == owner_id
                && owning_city_for_coord(owner_id, b.x, b.y, cities, cfg)
                    .is_some_and(|owner_city| owner_city.id == city.id)
        })
        .count() as u32
}

/// Full match validation: footprint + City spacing or City construction radius.
pub fn validate_match_structure_site(
    map: &GameMap,
    owner_id: u16,
    kind: BuildingKind,
    tile: u32,
    existing: &BuildingGrid,
    cities: &[CityAnchor],
    required_city_id: Option<u64>,
    cfg: &GameConfig,
) -> Result<(), PlacementError> {
    validate_structure_site(map, owner_id, kind, tile, existing)?;
    let (x, y) = idx_xy(tile, map.width);
    if kind == BuildingKind::City {
        validate_city_spacing(owner_id, x, y, cities)
    } else {
        validate_district_city_placement(owner_id, x, y, cities, required_city_id, cfg, |city| {
            count_district_kind_in_city(map, owner_id, kind, existing, city, cities, cfg)
        })
    }
}

/// Kinds offered by the radial build menu, in display order.
pub const BUILD_MENU_KINDS: [BuildingKind; 7] = [
    BuildingKind::City,
    BuildingKind::Farm,
    BuildingKind::Factory,
    BuildingKind::TradingPost,
    BuildingKind::Port,
    BuildingKind::Tower,
    BuildingKind::MilitaryCamp,
];

/// One-pass legality for every [`BUILD_MENU_KINDS`] entry at `tile` (same rules as
/// [`validate_match_structure_site`] with `required_city_id = None`).
pub fn buildable_menu_kinds(
    map: &GameMap,
    owner_id: u16,
    tile: u32,
    existing: &BuildingGrid,
    cities: &[CityAnchor],
    cfg: &GameConfig,
) -> [bool; 7] {
    let mut allowed = [false; 7];
    if map.width == 0 || tile >= map.width.saturating_mul(map.height) {
        return allowed;
    }
    let (x, y) = idx_xy(tile, map.width);

    if BuildingKind::City.is_enabled()
        && validate_structure_site(map, owner_id, BuildingKind::City, tile, existing).is_ok()
        && validate_city_spacing(owner_id, x, y, cities).is_ok()
    {
        allowed[0] = true;
    }

    let Some(owner_city) = owning_city_for_coord(owner_id, x, y, cities, cfg) else {
        return allowed;
    };
    let limit = city_district_kind_limit(owner_city.active_level);
    if limit == 0 {
        return allowed;
    }
    // Every district has a 1x1 footprint, so one base site check covers all non-port rules.
    if validate_structure_site(map, owner_id, BuildingKind::Farm, tile, existing).is_err() {
        return allowed;
    }

    let mut counts = [0u32; crate::game::BUILDING_KIND_COUNT];
    let radius = city_construction_radius(owner_city.active_level, cfg);
    for b in existing.iter_non_city_in_range(owner_city.x, owner_city.y, radius) {
        if map.owner_id(b.x, b.y) == owner_id
            && owning_city_for_coord(owner_id, b.x, b.y, cities, cfg)
                .is_some_and(|oc| oc.id == owner_city.id)
        {
            counts[b.kind as usize] = counts[b.kind as usize].saturating_add(1);
        }
    }

    let mut port_touches_water: Option<bool> = None;
    for (idx, &kind) in BUILD_MENU_KINDS.iter().enumerate().skip(1) {
        if !kind.is_enabled() || counts[kind as usize] >= limit {
            continue;
        }
        if kind == BuildingKind::Port {
            let touches = *port_touches_water.get_or_insert_with(|| {
                structure_footprint_touches_water(
                    BuildingKind::Port,
                    x,
                    y,
                    map.width,
                    map.height,
                    |fx, fy| map.terrain[map.ref_id(fx, fy)].as_byte(),
                )
            });
            if !touches {
                continue;
            }
        }
        allowed[idx] = true;
    }
    allowed
}

fn for_each_valid_land_structure_index(
    map: &GameMap,
    owner_id: u16,
    click_idx: u32,
    kind: BuildingKind,
    existing: &BuildingGrid,
    scratch: &mut crate::engine::PlacementScratch,
    legacy: bool,
    mut visit: impl FnMut(u32),
) {
    let w = map.width;
    let (cx, cy) = idx_xy(click_idx, w);
    if !is_land_structure_tile(map, cx, cy) {
        return;
    }
    if map.owner_id(cx, cy) != owner_id {
        return;
    }

    let cx_i = cx as i64;
    let cy_i = cy as i64;

    let stamp = scratch.stamp.wrapping_add(1);
    scratch.stamp = if stamp == 0 {
        scratch.visited_stamp.fill(0);
        1
    } else {
        stamp
    };
    let stamp = scratch.stamp;

    scratch.queue.clear();
    scratch.visited_stamp[480] = stamp;
    scratch.queue.push(click_idx);

    let mut qi = 0usize;
    while qi < scratch.queue.len() {
        let idx = scratch.queue[qi];
        qi += 1;
        let (x, y) = idx_xy(idx, w);
        let xi = x as i64;
        let yi = y as i64;
        if euclid_sq(xi, yi, cx_i, cy_i) >= STRUCTURE_SEARCH_RADIUS_SQ {
            continue;
        }
        if !is_land_structure_tile(map, x, y) {
            continue;
        }
        if map.owner_id(x, y) != owner_id {
            continue;
        }

        let footprint = if legacy {
            BuildingFootprint::legacy_at(x, y)
        } else {
            BuildingFootprint::at(kind, x, y)
        };
        let valid_placement = if !legacy {
            validate_structure_site(map, owner_id, kind, idx, existing).is_ok()
        } else {
            footprint_fits(map, owner_id, footprint)
                && !existing
                    .iter_all_in_range(x, y, LEGACY_CITY_SPACING as u32)
                    .any(|building| {
                        let dx = xi - building.x as i64;
                        let dy = yi - building.y as i64;
                        let min_dist = legacy_minimum_building_spacing(kind, building.kind) as i64;
                        let too_close = dx * dx + dy * dy < min_dist * min_dist;
                        let other = BuildingFootprint::legacy_at(building.x, building.y);
                        too_close || footprint.intersects(other)
                    })
                && (kind != BuildingKind::Port || footprint_touches_water(map, footprint))
        };
        if valid_placement {
            visit(idx);
        }

        map.for_each_neighbor(x, y, |nx, ny| {
            let nxi = nx as i64;
            let nyi = ny as i64;
            if euclid_sq(nxi, nyi, cx_i, cy_i) >= STRUCTURE_SEARCH_RADIUS_SQ {
                return;
            }
            if map.owner_id(nx, ny) != owner_id {
                return;
            }
            let lx = (nx as i32 - cx as i32 + 15) as usize;
            let ly = (ny as i32 - cy as i32 + 15) as usize;
            let lidx = ly * 31 + lx;
            if scratch.visited_stamp[lidx] == stamp {
                return;
            }
            scratch.visited_stamp[lidx] = stamp;
            scratch.queue.push(xy_idx(nx, ny, w));
        });
    }
}

/// Bounded AI candidate list using the current exact footprint rules.
pub fn valid_land_structure_indices(
    map: &GameMap,
    owner_id: u16,
    click_idx: u32,
    kind: BuildingKind,
    existing: &BuildingGrid,
    scratch: &mut crate::engine::PlacementScratch,
) -> Vec<u32> {
    let w = map.width;
    let (cx, cy) = idx_xy(click_idx, w);
    let cx_i = cx as i64;
    let cy_i = cy as i64;
    let mut out = Vec::new();
    for_each_valid_land_structure_index(
        map,
        owner_id,
        click_idx,
        kind,
        existing,
        scratch,
        false,
        |idx| out.push(idx),
    );

    out.sort_by(|&a, &b| {
        let (ax, ay) = idx_xy(a, w);
        let (bx, by) = idx_xy(b, w);
        let da = euclid_sq(ax as i64, ay as i64, cx_i, cy_i);
        let db = euclid_sq(bx as i64, by as i64, cx_i, cy_i);
        da.cmp(&db).then_with(|| a.cmp(&b))
    });
    out
}

pub fn find_structure_site_near(
    map: &GameMap,
    owner_id: u16,
    click_idx: u32,
    kind: BuildingKind,
    existing: &BuildingGrid,
    scratch: &mut crate::engine::PlacementScratch,
    legacy: bool,
) -> Option<u32> {
    let w = map.width;
    let (cx, cy) = idx_xy(click_idx, w);
    let mut best: Option<(i64, u32)> = None;
    for_each_valid_land_structure_index(
        map,
        owner_id,
        click_idx,
        kind,
        existing,
        scratch,
        legacy,
        |idx| {
            let (x, y) = idx_xy(idx, w);
            let candidate = (euclid_sq(x as i64, y as i64, cx as i64, cy as i64), idx);
            if best.is_none_or(|current| candidate < current) {
                best = Some(candidate);
            }
        },
    );
    best.map(|(_, idx)| idx)
}

/// Closest legal foundation to (x, y) within `radius` tiles under the live
/// rule, so a preview can only ever rest on a site the simulation accepts.
pub fn nearest_structure_site(
    map: &GameMap,
    owner_id: u16,
    kind: BuildingKind,
    x: i32,
    y: i32,
    radius: i32,
    existing: &BuildingGrid,
) -> Option<u32> {
    nearest_structure_site_in_bounds(
        map,
        owner_id,
        kind,
        x,
        y,
        radius,
        existing,
        (0, 0, map.width as i32 - 1, map.height as i32 - 1),
    )
}

/// Closest legal foundation within a bounded set of anchor tiles.
pub fn nearest_structure_site_in_bounds(
    map: &GameMap,
    owner_id: u16,
    kind: BuildingKind,
    x: i32,
    y: i32,
    radius: i32,
    existing: &BuildingGrid,
    bounds: (i32, i32, i32, i32),
) -> Option<u32> {
    nearest_site_in_bounds_with(map, x, y, radius, bounds, |tile| {
        validate_structure_site(map, owner_id, kind, tile, existing).is_ok()
    })
}

#[inline]
fn clamped_search_box(
    map: &GameMap,
    x: i32,
    y: i32,
    radius: i32,
    (bound_x_min, bound_y_min, bound_x_max, bound_y_max): (i32, i32, i32, i32),
) -> Option<(i32, i32, i32, i32)> {
    if radius < 0 || map.width == 0 || map.height == 0 {
        return None;
    }
    let w = map.width as i32;
    let h = map.height as i32;
    let x_min = x.saturating_sub(radius).max(0).max(bound_x_min);
    let x_max = x.saturating_add(radius).min(w - 1).min(bound_x_max);
    let y_min = y.saturating_sub(radius).max(0).max(bound_y_min);
    let y_max = y.saturating_add(radius).min(h - 1).min(bound_y_max);
    (x_min <= x_max && y_min <= y_max).then_some((x_min, y_min, x_max, y_max))
}

#[inline]
fn min_box_dist_sq(cx: i64, cy: i64, x_min: i32, y_min: i32, x_max: i32, y_max: i32) -> i64 {
    let min_dx = (i64::from(x_min) - cx).max(0).max(cx - i64::from(x_max));
    let min_dy = (i64::from(y_min) - cy).max(0).max(cy - i64::from(y_max));
    min_dx * min_dx + min_dy * min_dy
}

/// Closest legal foundation obeying City spacing / City radius rules within bounds.
#[allow(clippy::too_many_arguments)]
pub fn nearest_match_structure_site_in_bounds(
    map: &GameMap,
    owner_id: u16,
    kind: BuildingKind,
    x: i32,
    y: i32,
    radius: i32,
    existing: &BuildingGrid,
    cities: &[CityAnchor],
    required_city_id: Option<u64>,
    cfg: &GameConfig,
    bounds: (i32, i32, i32, i32),
) -> Option<u32> {
    let (x_min, y_min, x_max, y_max) = clamped_search_box(map, x, y, radius, bounds)?;
    if kind == BuildingKind::City {
        // Pre-filter exclusion zones once for the box instead of scanning all cities per tile.
        let mut nearby_cities = Vec::new();
        let excl_sq = i64::from(CITY_MIN_SPACING).pow(2);
        for &city in cities.iter().filter(|city| city.owner_id == owner_id) {
            let cx = i64::from(city.x);
            let cy = i64::from(city.y);
            let max_dx = (cx - i64::from(x_min))
                .abs()
                .max((cx - i64::from(x_max)).abs());
            let max_dy = (cy - i64::from(y_min))
                .abs()
                .max((cy - i64::from(y_max)).abs());
            if max_dx * max_dx + max_dy * max_dy < excl_sq {
                return None;
            }
            if min_box_dist_sq(cx, cy, x_min, y_min, x_max, y_max) < excl_sq {
                nearby_cities.push(city);
            }
        }
        let w = map.width;
        let owners = map.owner_states();
        return nearest_site_in_bounds_with(map, x, y, radius, bounds, |tile| {
            if owners
                .get(tile as usize)
                .is_none_or(|&raw| (raw & GameMap::PLAYER_ID_MASK) != owner_id)
            {
                return false;
            }
            let (tx, ty) = idx_xy(tile, w);
            validate_city_spacing(owner_id, tx, ty, &nearby_cities).is_ok()
                && validate_structure_site(map, owner_id, kind, tile, existing).is_ok()
        });
    }

    // Precompute covering cities with district capacity once instead of counting per candidate tile.
    let eligible_cities: Vec<CityAnchor> = cities
        .iter()
        .copied()
        .filter(|&city| {
            if city.owner_id != owner_id
                || required_city_id.is_some_and(|id| city.id != id)
                || city.active_level == 0
            {
                return false;
            }
            let city_r = i64::from(city_construction_radius(city.active_level, cfg));
            if min_box_dist_sq(
                i64::from(city.x),
                i64::from(city.y),
                x_min,
                y_min,
                x_max,
                y_max,
            ) > city_r * city_r
            {
                return false;
            }
            count_district_kind_in_city(map, owner_id, kind, existing, city, cities, cfg)
                < city_district_kind_limit(city.active_level)
        })
        .collect();
    if eligible_cities.is_empty() {
        return None;
    }

    let w = map.width;
    let owners = map.owner_states();
    nearest_site_in_bounds_with(map, x, y, radius, bounds, |tile| {
        if owners
            .get(tile as usize)
            .is_none_or(|&raw| (raw & GameMap::PLAYER_ID_MASK) != owner_id)
        {
            return false;
        }
        let (tx, ty) = idx_xy(tile, w);
        owning_city_for_coord(owner_id, tx, ty, cities, cfg)
            .is_some_and(|owner_city| eligible_cities.iter().any(|c| c.id == owner_city.id))
            && validate_structure_site(map, owner_id, kind, tile, existing).is_ok()
    })
}

/// Zero-allocation site search inside one pre-validated owned City's bounds.
#[allow(clippy::too_many_arguments)]
pub fn nearest_site_in_city_bounds(
    map: &GameMap,
    owner_id: u16,
    kind: BuildingKind,
    x: i32,
    y: i32,
    radius: i32,
    existing: &BuildingGrid,
    city: CityAnchor,
    cities: &[CityAnchor],
    cfg: &GameConfig,
    bounds: (i32, i32, i32, i32),
) -> Option<u32> {
    if city.active_level == 0 {
        return None;
    }
    let (x_min, y_min, x_max, y_max) = clamped_search_box(map, x, y, radius, bounds)?;
    let mut competing: Vec<CityAnchor> = Vec::new();
    for &other in cities {
        if other.id == city.id || other.owner_id != owner_id || other.active_level == 0 {
            continue;
        }
        let other_r = i64::from(city_construction_radius(other.active_level, cfg));
        if min_box_dist_sq(
            i64::from(other.x),
            i64::from(other.y),
            x_min,
            y_min,
            x_max,
            y_max,
        ) <= other_r * other_r
        {
            competing.push(other);
        }
    }
    let my_r_sq = i64::from(city_construction_radius(city.active_level, cfg)).pow(2);
    let my_rev_lvl = std::cmp::Reverse(city.active_level);
    let w = map.width;
    let owners = map.owner_states();
    nearest_site_in_bounds_with(map, x, y, radius, bounds, |tile| {
        if owners
            .get(tile as usize)
            .is_none_or(|&raw| (raw & GameMap::PLAYER_ID_MASK) != owner_id)
        {
            return false;
        }
        let (tx, ty) = idx_xy(tile, w);
        let my_dist_sq = euclid_sq(
            i64::from(tx),
            i64::from(ty),
            i64::from(city.x),
            i64::from(city.y),
        );
        if my_dist_sq > my_r_sq {
            return false;
        }
        if !competing.is_empty() {
            let my_key = (my_dist_sq, my_rev_lvl, city.id);
            for &other in &competing {
                let other_r_sq =
                    i64::from(city_construction_radius(other.active_level, cfg)).pow(2);
                let other_dist_sq = euclid_sq(
                    i64::from(tx),
                    i64::from(ty),
                    i64::from(other.x),
                    i64::from(other.y),
                );
                if other_dist_sq <= other_r_sq
                    && (other_dist_sq, std::cmp::Reverse(other.active_level), other.id) < my_key
                {
                    return false;
                }
            }
        }
        validate_structure_site(map, owner_id, kind, tile, existing).is_ok()
    })
}

fn nearest_site_in_bounds_with(
    map: &GameMap,
    x: i32,
    y: i32,
    radius: i32,
    bounds: (i32, i32, i32, i32),
    is_valid: impl Fn(u32) -> bool,
) -> Option<u32> {
    let (x_min, y_min, x_max, y_max) = clamped_search_box(map, x, y, radius, bounds)?;

    let min_r = (x_min - x)
        .max(0)
        .max(x - x_max)
        .max(y_min - y)
        .max(y - y_max);
    let max_r = (x - x_min)
        .abs()
        .max((x_max - x).abs())
        .max((y - y_min).abs())
        .max((y_max - y).abs())
        .min(radius);

    let mut best: Option<(i64, u32)> = None;
    let consider = |best: &mut Option<(i64, u32)>, col: i32, row: i32| {
        let distance = euclid_sq(col as i64, row as i64, x as i64, y as i64);
        let tile = xy_idx(col as u32, row as u32, map.width);
        if best.is_some_and(|current| current <= (distance, tile)) {
            return;
        }
        if is_valid(tile) {
            *best = Some((distance, tile));
        }
    };

    for r in min_r..=max_r {
        // Every point on Chebyshev ring r has distance >= r^2; no farther ring can beat best_dist.
        if let Some((best_dist, _)) = best
            && (r as i64).saturating_mul(r as i64) > best_dist
        {
            break;
        }
        if r == 0 {
            consider(&mut best, x, y);
            continue;
        }
        let col_lo = (x - r).max(x_min);
        let col_hi = (x + r).min(x_max);
        let top_row = y - r;
        if top_row >= y_min && top_row <= y_max {
            for col in col_lo..=col_hi {
                consider(&mut best, col, top_row);
            }
        }
        let bot_row = y + r;
        if bot_row >= y_min && bot_row <= y_max {
            for col in col_lo..=col_hi {
                consider(&mut best, col, bot_row);
            }
        }
        let inner_lo = (y - r + 1).max(y_min);
        let inner_hi = (y + r - 1).min(y_max);
        if inner_lo <= inner_hi {
            let left_col = x - r;
            let right_col = x + r;
            let check_left = left_col >= x_min && left_col <= x_max;
            let check_right = right_col >= x_min && right_col <= x_max;
            for row in inner_lo..=inner_hi {
                if check_left {
                    consider(&mut best, left_col, row);
                }
                if check_right {
                    consider(&mut best, right_col, row);
                }
            }
        }
    }
    best.map(|(_, tile)| tile)
}

/// Resolve final spawn tile index for `kind` at `click_idx`, or `None` if illegal.
pub fn resolve_structure_spawn_tile(
    map: &GameMap,
    owner_id: u16,
    kind: BuildingKind,
    click_idx: u32,
    existing: &BuildingGrid,
    _scratch: &mut crate::engine::PlacementScratch,
) -> Option<u32> {
    let w = map.width;
    let h = map.height;
    let max_idx = w.saturating_mul(h);
    if click_idx >= max_idx {
        return None;
    }

    validate_structure_site(map, owner_id, kind, click_idx, existing)
        .ok()
        .map(|()| click_idx)
}
