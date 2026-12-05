//! Versioned `map.bin` and `catalog.bin` formats (no JSON).

use crate::map_bake::MapBake;
use crate::water_components::WaterComponents;

pub const MAP_MAGIC: &[u8; 4] = b"SOWM";
pub const MAP_VERSION: u16 = 3;
const LEGACY_MAP_VERSION: u16 = 1;
const TRANSITIONAL_MAP_VERSION: u16 = 2;

/// Geo record tags: byte introducing the record.
const GEO_TAG_NONE: u8 = 0;
const GEO_TAG_EQUIRECT: u8 = 1;
const MAP_ROSTER_TAG: u8 = 2;
const MAP_ROSTER_VERSION: u16 = 1;
const MAP_BAKE_TAG: u8 = 3;
const MAP_BAKE_VERSION: u16 = 1;

pub const CATALOG_MAGIC: &[u8; 4] = b"SOWC";
/// Roster summaries use a tagged trailing extension.
pub const CATALOG_VERSION: u16 = 2;
const CATALOG_ROSTER_TAG: u8 = 1;
const CATALOG_ROSTER_VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MapRosterRole {
    Nation,
    Tribe,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MapRosterEntry {
    pub entity_id: String,
    pub role: MapRosterRole,
    pub x: u32,
    pub y: u32,
    #[serde(default)]
    pub legacy_anchor: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MapRosterPreset {
    pub id: String,
    pub name: String,
    pub entries: Vec<MapRosterEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MapRosterMeta {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MapSpawn {
    pub name: String,
    pub flag: String,
    pub x: u32,
    pub y: u32,
}

/// Geographic bounding box of a real-world map, equirectangular projection.
/// Degrees stored as fixed-point micro-degrees (E6) for exact roundtrip and `Eq`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GeoBounds {
    pub min_lon_e6: i32,
    pub min_lat_e6: i32,
    pub max_lon_e6: i32,
    pub max_lat_e6: i32,
}

impl GeoBounds {
    pub fn from_degrees(min_lon: f64, min_lat: f64, max_lon: f64, max_lat: f64) -> Self {
        Self {
            min_lon_e6: (min_lon * 1e6).round() as i32,
            min_lat_e6: (min_lat * 1e6).round() as i32,
            max_lon_e6: (max_lon * 1e6).round() as i32,
            max_lat_e6: (max_lat * 1e6).round() as i32,
        }
    }

    pub fn min_lon(&self) -> f64 {
        self.min_lon_e6 as f64 / 1e6
    }
    pub fn min_lat(&self) -> f64 {
        self.min_lat_e6 as f64 / 1e6
    }
    pub fn max_lon(&self) -> f64 {
        self.max_lon_e6 as f64 / 1e6
    }
    pub fn max_lat(&self) -> f64 {
        self.max_lat_e6 as f64 / 1e6
    }

    /// Pacific-centered maps cross the antimeridian and store `max_lon > 180`;
    /// input longitudes stay in [-180, 180] and get shifted up into the box.
    fn normalize_lon(&self, lon: f64) -> f64 {
        if self.max_lon_e6 > 180_000_000 && lon < self.min_lon() {
            lon + 360.0
        } else {
            lon
        }
    }

    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        let lon = self.normalize_lon(lon);
        lat >= self.min_lat()
            && lat <= self.max_lat()
            && lon >= self.min_lon()
            && lon <= self.max_lon()
    }

    /// lat/lon → tile coordinate. Equirectangular (linear lon→x, lat→y),
    /// mirroring the map generators' projection. Returns `None` outside the
    /// bounds or on a degenerate bbox. f64 basic ops only: bit-identical
    /// across native and wasm targets (lockstep-safe).
    pub fn project(&self, lat: f64, lon: f64, width: u32, height: u32) -> Option<(u32, u32)> {
        let lon_span = self.max_lon() - self.min_lon();
        let lat_span = self.max_lat() - self.min_lat();
        if lon_span <= 0.0 || lat_span <= 0.0 || !self.contains(lat, lon) {
            return None;
        }
        let lon = self.normalize_lon(lon);
        let x = ((lon - self.min_lon()) / lon_span * width as f64) as u32;
        let y = ((self.max_lat() - lat) / lat_span * height as f64) as u32;
        Some((
            x.min(width.saturating_sub(1)),
            y.min(height.saturating_sub(1)),
        ))
    }

    /// Tile center → (lat, lon); the inverse of [`Self::project`]. Longitudes
    /// of antimeridian maps come back in [-180, 180]. Basic f64 ops only.
    pub fn unproject(&self, x: u32, y: u32, width: u32, height: u32) -> (f64, f64) {
        let lon_span = self.max_lon() - self.min_lon();
        let lat_span = self.max_lat() - self.min_lat();
        let lon = self.min_lon() + (x as f64 + 0.5) / width.max(1) as f64 * lon_span;
        let lat = self.max_lat() - (y as f64 + 0.5) / height.max(1) as f64 * lat_span;
        (lat, if lon > 180.0 { lon - 360.0 } else { lon })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapHeader {
    pub version: u16,
    pub display_name: String,
    pub width: u32,
    pub height: u32,
    pub num_land_tiles: u32,
    pub spawn_count: usize,
    pub geo_bounds: Option<GeoBounds>,
    pub default_roster: Option<String>,
    pub roster_presets: Vec<MapRosterMeta>,
    pub header_bytes: usize,
    pub bake_record: Option<std::ops::Range<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapFile {
    pub display_name: String,
    pub width: u32,
    pub height: u32,
    pub num_land_tiles: u32,
    pub spawns: Vec<MapSpawn>,
    pub geo_bounds: Option<GeoBounds>,
    pub default_roster: Option<String>,
    pub rosters: Vec<MapRosterPreset>,
    pub terrain: Vec<u8>,
    /// Absent only while importing maps from the previous map format.
    pub bake: Option<MapBake>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapCatalogEntry {
    pub key: String,
    pub display_name: String,
    pub width: u32,
    pub height: u32,
    /// Number of land tiles — drives matchmaking's neutral AI population.
    pub num_land_tiles: u32,
    /// Weighted-rotation tickets (`multiplayer_frequency`); 0 = out of rotation.
    pub multiplayer_frequency: u32,
    pub default_roster: Option<String>,
    pub roster_presets: Vec<MapRosterMeta>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapCatalog {
    pub entries: Vec<MapCatalogEntry>,
}

#[derive(Debug)]
pub enum MapFileError {
    TooShort,
    BadMagic,
    UnsupportedVersion(u16),
    BadGeoTag(u8),
    BadMapTag(u8),
    BadCatalogTag(u8),
    InvalidCatalog(&'static str),
    InvalidRoster(&'static str),
    InvalidBake(&'static str),
    MissingBake,
    InvalidUtf8,
    TerrainLengthMismatch { expected: usize, got: usize },
}

impl std::fmt::Display for MapFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort => write!(f, "map file too short"),
            Self::BadMagic => write!(f, "invalid map magic (expected SOWM)"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported map version {v}"),
            Self::BadGeoTag(t) => write!(f, "unsupported geo record tag {t}"),
            Self::BadMapTag(t) => write!(f, "unsupported map metadata tag {t}"),
            Self::BadCatalogTag(t) => write!(f, "unsupported catalog metadata tag {t}"),
            Self::InvalidCatalog(message) => write!(f, "invalid map catalog: {message}"),
            Self::InvalidRoster(message) => write!(f, "invalid map roster: {message}"),
            Self::InvalidBake(message) => write!(f, "invalid map bake: {message}"),
            Self::MissingBake => write!(f, "map is missing its precomputed terrain and water data"),
            Self::InvalidUtf8 => write!(f, "invalid utf-8 in map file"),
            Self::TerrainLengthMismatch { expected, got } => {
                write!(f, "terrain length mismatch: expected {expected}, got {got}")
            }
        }
    }
}

impl std::error::Error for MapFileError {}

fn read_u16(data: &[u8], off: &mut usize) -> Option<u16> {
    let bytes = data.get(*off..*off + 2)?;
    *off += 2;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], off: &mut usize) -> Option<u32> {
    let bytes = data.get(*off..*off + 4)?;
    *off += 4;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_i32(data: &[u8], off: &mut usize) -> Option<i32> {
    let bytes = data.get(*off..*off + 4)?;
    *off += 4;
    Some(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_u8(data: &[u8], off: &mut usize) -> Option<u8> {
    let b = *data.get(*off)?;
    *off += 1;
    Some(b)
}

/// Read the v2+ geo record (tag byte + optional bbox).
fn read_geo_record(data: &[u8], off: &mut usize) -> Result<Option<GeoBounds>, MapFileError> {
    let tag = read_u8(data, off).ok_or(MapFileError::TooShort)?;
    match tag {
        GEO_TAG_NONE => Ok(None),
        GEO_TAG_EQUIRECT => {
            let min_lon_e6 = read_i32(data, off).ok_or(MapFileError::TooShort)?;
            let min_lat_e6 = read_i32(data, off).ok_or(MapFileError::TooShort)?;
            let max_lon_e6 = read_i32(data, off).ok_or(MapFileError::TooShort)?;
            let max_lat_e6 = read_i32(data, off).ok_or(MapFileError::TooShort)?;
            Ok(Some(GeoBounds {
                min_lon_e6,
                min_lat_e6,
                max_lon_e6,
                max_lat_e6,
            }))
        }
        other => Err(MapFileError::BadGeoTag(other)),
    }
}

fn read_string(data: &[u8], off: &mut usize) -> Result<String, MapFileError> {
    let len = read_u16(data, off).ok_or(MapFileError::TooShort)? as usize;
    let slice = data.get(*off..*off + len).ok_or(MapFileError::TooShort)?;
    *off += len;
    std::str::from_utf8(slice)
        .map(|s| s.to_owned())
        .map_err(|_| MapFileError::InvalidUtf8)
}

fn write_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_string(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    debug_assert!(bytes.len() <= u16::MAX as usize);
    write_u16(out, bytes.len() as u16);
    out.extend_from_slice(bytes);
}

fn read_roster_record(
    data: &[u8],
    off: &mut usize,
    width: u32,
    height: u32,
    spawn_count: usize,
) -> Result<(Option<String>, Vec<MapRosterPreset>), MapFileError> {
    let tag = read_u8(data, off).ok_or(MapFileError::TooShort)?;
    if tag != MAP_ROSTER_TAG {
        return Err(MapFileError::BadMapTag(tag));
    }
    let len = read_u32(data, off).ok_or(MapFileError::TooShort)? as usize;
    let end = (*off).checked_add(len).ok_or(MapFileError::TooShort)?;
    let payload = data.get(*off..end).ok_or(MapFileError::TooShort)?;
    *off = end;
    let mut cursor = 0;
    let version = read_u16(payload, &mut cursor).ok_or(MapFileError::TooShort)?;
    if version != MAP_ROSTER_VERSION {
        return Err(MapFileError::InvalidRoster("unsupported roster version"));
    }
    let default_id = read_string(payload, &mut cursor)?;
    let count = read_u16(payload, &mut cursor).ok_or(MapFileError::TooShort)? as usize;
    let mut presets = Vec::with_capacity(count);
    let mut preset_ids = std::collections::HashSet::with_capacity(count);
    for _ in 0..count {
        let id = read_string(payload, &mut cursor)?;
        let name = read_string(payload, &mut cursor)?;
        if id.is_empty() || name.trim().is_empty() {
            return Err(MapFileError::InvalidRoster("empty preset ID or name"));
        }
        let entry_count = read_u16(payload, &mut cursor).ok_or(MapFileError::TooShort)? as usize;
        let mut entries = Vec::with_capacity(entry_count);
        let mut entity_ids = std::collections::HashSet::with_capacity(entry_count);
        let mut tiles = std::collections::HashSet::with_capacity(entry_count);
        let mut anchors = std::collections::HashSet::with_capacity(entry_count);
        for _ in 0..entry_count {
            let entity_id = read_string(payload, &mut cursor)?;
            let role = match read_u8(payload, &mut cursor).ok_or(MapFileError::TooShort)? {
                0 => MapRosterRole::Nation,
                1 => MapRosterRole::Tribe,
                _ => return Err(MapFileError::InvalidRoster("unknown gameplay role")),
            };
            let x = read_u32(payload, &mut cursor).ok_or(MapFileError::TooShort)?;
            let y = read_u32(payload, &mut cursor).ok_or(MapFileError::TooShort)?;
            let anchor = read_u16(payload, &mut cursor).ok_or(MapFileError::TooShort)?;
            if entity_id.is_empty() {
                return Err(MapFileError::InvalidRoster(
                    "empty preset or entity ID/name",
                ));
            }
            if x >= width || y >= height {
                return Err(MapFileError::InvalidRoster(
                    "entity position is outside the map",
                ));
            }
            if !entity_ids.insert(entity_id.clone()) || !tiles.insert((x, y)) {
                return Err(MapFileError::InvalidRoster(
                    "duplicate entity or tile in preset",
                ));
            }
            if anchor != u16::MAX && anchor as usize >= spawn_count {
                return Err(MapFileError::InvalidRoster(
                    "legacy anchor index is out of range",
                ));
            }
            if anchor != u16::MAX && !anchors.insert(anchor) {
                return Err(MapFileError::InvalidRoster(
                    "legacy anchor linked twice in preset",
                ));
            }
            entries.push(MapRosterEntry {
                entity_id,
                role,
                x,
                y,
                legacy_anchor: (anchor != u16::MAX).then_some(anchor),
            });
        }
        if !preset_ids.insert(id.clone()) {
            return Err(MapFileError::InvalidRoster("duplicate preset ID"));
        }
        presets.push(MapRosterPreset { id, name, entries });
    }
    if cursor != payload.len() {
        return Err(MapFileError::InvalidRoster(
            "unexpected bytes in roster record",
        ));
    }
    if presets.is_empty() || !presets.iter().any(|preset| preset.id == default_id) {
        return Err(MapFileError::InvalidRoster("default preset is missing"));
    }
    Ok((Some(default_id), presets))
}

fn parse_map_tail(
    data: &[u8],
    mut off: usize,
    width: u32,
    height: u32,
    spawn_count: usize,
) -> Result<
    (
        Option<GeoBounds>,
        Option<String>,
        Vec<MapRosterPreset>,
        Option<std::ops::Range<usize>>,
    ),
    MapFileError,
> {
    let mut geo_bounds = None;
    if off < data.len() {
        match data[off] {
            GEO_TAG_NONE | GEO_TAG_EQUIRECT => geo_bounds = read_geo_record(data, &mut off)?,
            MAP_ROSTER_TAG | MAP_BAKE_TAG => {}
            other => return Err(MapFileError::BadGeoTag(other)),
        }
    }
    let mut default_roster = None;
    let mut rosters = Vec::new();
    let mut saw_roster = false;
    let mut bake_record = None;
    while off < data.len() {
        match data[off] {
            MAP_ROSTER_TAG => {
                if saw_roster {
                    return Err(MapFileError::InvalidRoster("duplicate roster record"));
                }
                saw_roster = true;
                (default_roster, rosters) =
                    read_roster_record(data, &mut off, width, height, spawn_count)?;
            }
            MAP_BAKE_TAG => {
                if bake_record.is_some() {
                    return Err(MapFileError::InvalidBake("duplicate bake record"));
                }
                off += 1;
                let length = read_u32(data, &mut off).ok_or(MapFileError::TooShort)? as usize;
                let end = off.checked_add(length).ok_or(MapFileError::TooShort)?;
                if end > data.len() {
                    return Err(MapFileError::TooShort);
                }
                bake_record = Some(off..end);
                off = end;
            }
            other => return Err(MapFileError::BadMapTag(other)),
        }
    }
    Ok((geo_bounds, default_roster, rosters, bake_record))
}

fn parse_spawns(
    data: &[u8],
    expected_header_bytes: usize,
    expected_count: usize,
) -> Result<Vec<MapSpawn>, MapFileError> {
    let mut off = 20;
    let _display_name = read_string(data, &mut off)?;
    let spawn_count = read_u16(data, &mut off).ok_or(MapFileError::TooShort)? as usize;
    if off > expected_header_bytes || spawn_count != expected_count {
        return Err(MapFileError::TooShort);
    }
    let mut spawns = Vec::with_capacity(spawn_count);
    for _ in 0..spawn_count {
        let name = read_string(data, &mut off)?;
        let flag = read_string(data, &mut off)?;
        let x = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
        let y = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
        spawns.push(MapSpawn { name, flag, x, y });
    }
    if off != expected_header_bytes {
        if off > expected_header_bytes {
            return Err(MapFileError::TooShort);
        }
        // Transitional v2 placed its geo record between the spawn table and
        // terrain. `header_bytes` points to the terrain, so consume that known
        // record before validating the end of the spawn header.
        let _inline_geo = read_geo_record(data, &mut off)?;
        if off != expected_header_bytes {
            return Err(MapFileError::TooShort);
        }
    }
    Ok(spawns)
}

fn read_bake_bytes(
    data: &[u8],
    off: &mut usize,
    expected_len: usize,
) -> Result<Vec<u8>, MapFileError> {
    let len = read_u32(data, off).ok_or(MapFileError::TooShort)? as usize;
    if len != expected_len {
        return Err(MapFileError::InvalidBake(
            "derived array has the wrong size",
        ));
    }
    let end = off.checked_add(len).ok_or(MapFileError::TooShort)?;
    let bytes = data.get(*off..end).ok_or(MapFileError::TooShort)?;
    *off = end;
    Ok(bytes.to_vec())
}

fn parse_bake(
    data: &[u8],
    width: u32,
    height: u32,
    terrain: &[u8],
) -> Result<MapBake, MapFileError> {
    let tile_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or(MapFileError::TooShort)?;
    let mut off = 0;
    let version = read_u16(data, &mut off).ok_or(MapFileError::TooShort)?;
    if version != MAP_BAKE_VERSION {
        return Err(MapFileError::InvalidBake("unsupported bake version"));
    }
    let terrain_rgba = read_bake_bytes(
        data,
        &mut off,
        tile_count.checked_mul(4).ok_or(MapFileError::TooShort)?,
    )?;
    let material_width = (width as usize).div_ceil(2);
    let material_height = (height as usize).div_ceil(2);
    let material_height_bytes = read_bake_bytes(
        data,
        &mut off,
        material_width
            .checked_mul(material_height)
            .ok_or(MapFileError::TooShort)?,
    )?;
    let frontier_guide = read_bake_bytes(data, &mut off, tile_count)?;

    let water_count = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
    let components_len = read_u32(data, &mut off).ok_or(MapFileError::TooShort)? as usize;
    if components_len != tile_count {
        return Err(MapFileError::InvalidBake(
            "water labels have the wrong size",
        ));
    }
    if water_count as usize > tile_count {
        return Err(MapFileError::InvalidBake(
            "water component count exceeds map size",
        ));
    }
    let mut components = Vec::with_capacity(components_len);
    for _ in 0..components_len {
        let id = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
        if id > water_count {
            return Err(MapFileError::InvalidBake("water label is out of range"));
        }
        components.push(id);
    }

    let group_count = read_u32(data, &mut off).ok_or(MapFileError::TooShort)? as usize;
    let expected_group_count = (water_count as usize)
        .checked_add(1)
        .ok_or(MapFileError::TooShort)?;
    if group_count != expected_group_count {
        return Err(MapFileError::InvalidBake(
            "shore group count does not match water labels",
        ));
    }
    let mut shoreline_tiles = Vec::with_capacity(group_count);
    let mut shore_total = 0usize;
    for group in 0..group_count {
        let len = read_u32(data, &mut off).ok_or(MapFileError::TooShort)? as usize;
        shore_total = shore_total.checked_add(len).ok_or(MapFileError::TooShort)?;
        if shore_total > tile_count {
            return Err(MapFileError::InvalidBake("shore groups exceed map size"));
        }
        let mut tiles = Vec::with_capacity(len);
        for _ in 0..len {
            let tile = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
            if tile as usize >= tile_count || components[tile as usize] != group as u32 {
                return Err(MapFileError::InvalidBake(
                    "shore tile does not match its water group",
                ));
            }
            if tiles.last().is_some_and(|&previous| previous >= tile) {
                return Err(MapFileError::InvalidBake("shore tiles are not sorted"));
            }
            tiles.push(tile);
        }
        shoreline_tiles.push(tiles);
    }
    if off != data.len() {
        return Err(MapFileError::InvalidBake("unexpected bytes in bake record"));
    }

    let terrain_bake = crate::map_bake::TerrainBake {
        rgba: terrain_rgba,
        material_height: material_height_bytes,
        frontier_guide,
    };
    let water = WaterComponents::from_baked_components(components, water_count, shoreline_tiles);
    let bake = MapBake {
        terrain: terrain_bake,
        water,
    };
    if terrain.len() != tile_count {
        return Err(MapFileError::TerrainLengthMismatch {
            expected: tile_count,
            got: terrain.len(),
        });
    }
    Ok(bake)
}

fn write_bake_record(bake: &MapBake, out: &mut Vec<u8>) {
    let mut payload = Vec::new();
    write_u16(&mut payload, MAP_BAKE_VERSION);
    write_u32(&mut payload, bake.terrain.rgba.len() as u32);
    payload.extend_from_slice(&bake.terrain.rgba);
    write_u32(&mut payload, bake.terrain.material_height.len() as u32);
    payload.extend_from_slice(&bake.terrain.material_height);
    write_u32(&mut payload, bake.terrain.frontier_guide.len() as u32);
    payload.extend_from_slice(&bake.terrain.frontier_guide);
    write_u32(&mut payload, bake.water.count);
    write_u32(&mut payload, bake.water.components.len() as u32);
    for &component in &bake.water.components {
        write_u32(&mut payload, component);
    }
    write_u32(&mut payload, bake.water.shoreline_tiles.len() as u32);
    for group in &bake.water.shoreline_tiles {
        write_u32(&mut payload, group.len() as u32);
        for &tile in group {
            write_u32(&mut payload, tile);
        }
    }
    out.push(MAP_BAKE_TAG);
    write_u32(out, payload.len() as u32);
    out.extend_from_slice(&payload);
}

fn write_roster_record(map: &MapFile, out: &mut Vec<u8>) {
    if map.rosters.is_empty() {
        return;
    }
    let mut payload = Vec::new();
    write_u16(&mut payload, MAP_ROSTER_VERSION);
    write_string(
        &mut payload,
        map.default_roster.as_deref().unwrap_or_default(),
    );
    write_u16(&mut payload, map.rosters.len() as u16);
    for preset in &map.rosters {
        write_string(&mut payload, &preset.id);
        write_string(&mut payload, &preset.name);
        write_u16(&mut payload, preset.entries.len() as u16);
        for entry in &preset.entries {
            write_string(&mut payload, &entry.entity_id);
            payload.push(match entry.role {
                MapRosterRole::Nation => 0,
                MapRosterRole::Tribe => 1,
            });
            write_u32(&mut payload, entry.x);
            write_u32(&mut payload, entry.y);
            write_u16(&mut payload, entry.legacy_anchor.unwrap_or(u16::MAX));
        }
    }
    out.push(MAP_ROSTER_TAG);
    write_u32(out, payload.len() as u32);
    out.extend_from_slice(&payload);
}

/// Validate map-authored roster data before writing it back to a map file.
/// `require_catalog_ids` is used by the editor save boundary; reading old maps
/// remains possible after an Atlas entry is removed so it can be repaired.
pub fn validate_rosters(map: &MapFile, require_catalog_ids: bool) -> Result<(), String> {
    if map.rosters.is_empty() {
        return if map.default_roster.is_none() {
            Ok(())
        } else {
            Err("default roster is set but this map has no presets".into())
        };
    }
    if map.rosters.len() > u16::MAX as usize {
        return Err("too many roster presets".into());
    }
    let mut presets = std::collections::HashSet::new();
    if !map
        .rosters
        .iter()
        .any(|preset| Some(&preset.id) == map.default_roster.as_ref())
    {
        return Err("default roster must name one of this map's presets".into());
    }
    for preset in &map.rosters {
        if !valid_roster_key(&preset.id)
            || preset.id.len() > u16::MAX as usize
            || preset.name.trim().is_empty()
            || preset.name.len() > u16::MAX as usize
            || preset.entries.len() > u16::MAX as usize
            || !presets.insert(&preset.id)
        {
            return Err(format!("invalid or duplicate roster preset: {}", preset.id));
        }
        let mut entities = std::collections::HashSet::new();
        let mut tiles = std::collections::HashSet::new();
        let mut anchors = std::collections::HashSet::new();
        for entry in &preset.entries {
            if !valid_roster_key(&entry.entity_id)
                || entry.entity_id.len() > u16::MAX as usize
                || entry.x >= map.width
                || entry.y >= map.height
                || !entities.insert(&entry.entity_id)
                || !tiles.insert((entry.x, entry.y))
            {
                return Err(format!(
                    "invalid or duplicate entry in roster {}",
                    preset.id
                ));
            }
            if let Some(anchor) = entry.legacy_anchor {
                if anchor as usize >= map.spawns.len() || !anchors.insert(anchor) {
                    return Err(format!(
                        "invalid or duplicate linked anchor in roster {}",
                        preset.id
                    ));
                }
            }
            if require_catalog_ids && sow_data::geo_entities::by_id(&entry.entity_id).is_none() {
                return Err(format!("unknown Atlas entity ID: {}", entry.entity_id));
            }
        }
    }
    Ok(())
}

/// Carry map-authored rosters across a map-source replacement without silently
/// retargeting linked legacy anchors. A changed map size or spawn table needs an
/// explicit edit in the map-roster editor before the replacement is written.
pub fn preserve_rosters(previous: &MapFile, replacement: &mut MapFile) -> Result<(), &'static str> {
    if previous.rosters.is_empty() {
        return Ok(());
    }
    if previous.width != replacement.width
        || previous.height != replacement.height
        || previous.spawns != replacement.spawns
    {
        return Err("map dimensions or spawn anchors changed; roster needs review in Map Rosters");
    }
    replacement.default_roster = previous.default_roster.clone();
    replacement.rosters = previous.rosters.clone();
    Ok(())
}

fn valid_roster_key(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some('a'..='z'))
        && chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
}

/// Parse map header + spawn table; does not copy terrain.
pub fn parse_header(data: &[u8]) -> Result<MapHeader, MapFileError> {
    if data.len() < 20 {
        return Err(MapFileError::TooShort);
    }
    if data.get(0..4) != Some(MAP_MAGIC) {
        return Err(MapFileError::BadMagic);
    }
    let mut off = 4usize;
    let version = read_u16(data, &mut off).ok_or(MapFileError::TooShort)?;
    if version != MAP_VERSION
        && version != LEGACY_MAP_VERSION
        && version != TRANSITIONAL_MAP_VERSION
    {
        return Err(MapFileError::UnsupportedVersion(version));
    }
    off += 2; // reserved
    let width = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
    let height = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
    let num_land_tiles = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
    let display_name = read_string(data, &mut off)?;
    let spawn_count = read_u16(data, &mut off).ok_or(MapFileError::TooShort)? as usize;
    for _ in 0..spawn_count {
        let _name = read_string(data, &mut off)?;
        let _flag = read_string(data, &mut off)?;
        let _ = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
        let _ = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
    }
    let after_spawns = off;
    let tile_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or(MapFileError::TooShort)?;

    // Version 2 briefly used an inline geo tag before terrain. During the
    // bake migration, files also carried a version-2 header with trailing bake
    // data. Prefer that recognizable baked layout; otherwise parse the inline
    // geo variant so the importer can rewrite it to the current format.
    let transitional_baked_tail = if version == TRANSITIONAL_MAP_VERSION {
        after_spawns
            .checked_add(tile_count)
            .filter(|&end| data.len() >= end)
            .and_then(|terrain_end| {
                parse_map_tail(data, terrain_end, width, height, spawn_count)
                    .ok()
                    .filter(|tail| tail.3.is_some())
                    .map(|tail| (after_spawns, tail))
            })
    } else {
        None
    };

    let (header_bytes, geo_bounds, default_roster, roster_presets, bake_record) =
        if let Some((header_bytes, (geo, default, rosters, bake))) = transitional_baked_tail {
            (
                header_bytes,
                geo,
                default,
                rosters
                    .into_iter()
                    .map(|preset| MapRosterMeta {
                        id: preset.id,
                        name: preset.name,
                    })
                    .collect(),
                bake,
            )
        } else {
            let inline_geo = if version == TRANSITIONAL_MAP_VERSION {
                read_geo_record(data, &mut off)?
            } else {
                None
            };
            let header_bytes = off;
            let mut geo_bounds = inline_geo;
            let mut default_roster = None;
            let mut roster_presets = Vec::new();
            let mut bake_record = None;
            if let Some(terrain_end) = header_bytes
                .checked_add(tile_count)
                .filter(|&end| data.len() >= end)
            {
                let (tail_geo, default, rosters, bake) =
                    parse_map_tail(data, terrain_end, width, height, spawn_count)?;
                geo_bounds = tail_geo.or(geo_bounds);
                default_roster = default;
                roster_presets = rosters
                    .into_iter()
                    .map(|preset| MapRosterMeta {
                        id: preset.id,
                        name: preset.name,
                    })
                    .collect();
                bake_record = bake;
            }
            (
                header_bytes,
                geo_bounds,
                default_roster,
                roster_presets,
                bake_record,
            )
        };
    Ok(MapHeader {
        version,
        display_name,
        width,
        height,
        num_land_tiles,
        spawn_count,
        geo_bounds,
        default_roster,
        roster_presets,
        header_bytes,
        bake_record,
    })
}

/// Full map parse (header + spawns + terrain).
pub fn parse(data: &[u8]) -> Result<MapFile, MapFileError> {
    let header = parse_header(data)?;
    let terrain_len = (header.width as usize)
        .checked_mul(header.height as usize)
        .ok_or(MapFileError::TooShort)?;
    let terrain = data
        .get(header.header_bytes..header.header_bytes + terrain_len)
        .ok_or(MapFileError::TerrainLengthMismatch {
            expected: terrain_len,
            got: data.len().saturating_sub(header.header_bytes),
        })?
        .to_vec();
    if terrain.len() != terrain_len {
        return Err(MapFileError::TerrainLengthMismatch {
            expected: terrain_len,
            got: terrain.len(),
        });
    }

    let terrain_end = header.header_bytes + terrain_len;
    let (tail_geo_bounds, default_roster, rosters, bake_record) = parse_map_tail(
        data,
        terrain_end,
        header.width,
        header.height,
        header.spawn_count,
    )?;
    let geo_bounds = tail_geo_bounds.or(header.geo_bounds);
    let bake = match bake_record {
        Some(range) => Some(parse_bake(
            &data[range],
            header.width,
            header.height,
            &terrain,
        )?),
        None if header.version == MAP_VERSION => return Err(MapFileError::MissingBake),
        None => None,
    };
    Ok(MapFile {
        display_name: header.display_name,
        width: header.width,
        height: header.height,
        num_land_tiles: header.num_land_tiles,
        spawns: parse_spawns(data, header.header_bytes, header.spawn_count)?,
        geo_bounds,
        default_roster,
        rosters,
        terrain,
        bake,
    })
}

pub fn encode(map: &MapFile) -> Vec<u8> {
    let terrain_len = (map.width as usize) * (map.height as usize);
    debug_assert_eq!(map.terrain.len(), terrain_len);
    let bake = MapBake::compute(map.width, map.height, &map.terrain);

    // Geo, roster and deterministic CPU-derived data trail the terrain.
    let mut out = Vec::with_capacity(32 + map.terrain.len() * 15);
    out.extend_from_slice(MAP_MAGIC);
    write_u16(&mut out, MAP_VERSION);
    write_u16(&mut out, 0);
    write_u32(&mut out, map.width);
    write_u32(&mut out, map.height);
    write_u32(&mut out, map.num_land_tiles);
    write_string(&mut out, &map.display_name);
    write_u16(&mut out, map.spawns.len() as u16);
    for s in &map.spawns {
        write_string(&mut out, &s.name);
        write_string(&mut out, &s.flag);
        write_u32(&mut out, s.x);
        write_u32(&mut out, s.y);
    }
    out.extend_from_slice(&map.terrain);
    if map.geo_bounds.is_some() || !map.rosters.is_empty() {
        if let Some(b) = map.geo_bounds {
            out.push(GEO_TAG_EQUIRECT);
            write_i32(&mut out, b.min_lon_e6);
            write_i32(&mut out, b.min_lat_e6);
            write_i32(&mut out, b.max_lon_e6);
            write_i32(&mut out, b.max_lat_e6);
        } else {
            // Old readers consume this known no-bounds record, then ignore the
            // roster extension that follows it.
            out.push(GEO_TAG_NONE);
        }
    }
    write_roster_record(map, &mut out);
    write_bake_record(&bake, &mut out);
    out
}

pub fn encode_catalog(catalog: &MapCatalog) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(CATALOG_MAGIC);
    write_u16(&mut out, CATALOG_VERSION);
    write_u16(&mut out, 0);
    write_u32(&mut out, catalog.entries.len() as u32);
    for e in &catalog.entries {
        write_string(&mut out, &e.key);
        write_string(&mut out, &e.display_name);
        write_u32(&mut out, e.width);
        write_u32(&mut out, e.height);
        write_u32(&mut out, e.num_land_tiles);
        write_u32(&mut out, e.multiplayer_frequency);
    }
    if catalog
        .entries
        .iter()
        .any(|entry| entry.default_roster.is_some() || !entry.roster_presets.is_empty())
    {
        let mut payload = Vec::new();
        write_u16(&mut payload, CATALOG_ROSTER_VERSION);
        write_u32(&mut payload, catalog.entries.len() as u32);
        for entry in &catalog.entries {
            write_string(&mut payload, &entry.key);
            write_string(
                &mut payload,
                entry.default_roster.as_deref().unwrap_or_default(),
            );
            write_u16(&mut payload, entry.roster_presets.len() as u16);
            for preset in &entry.roster_presets {
                write_string(&mut payload, &preset.id);
                write_string(&mut payload, &preset.name);
            }
        }
        out.push(CATALOG_ROSTER_TAG);
        write_u32(&mut out, payload.len() as u32);
        out.extend_from_slice(&payload);
    }
    out
}

pub fn parse_catalog(data: &[u8]) -> Result<MapCatalog, MapFileError> {
    if data.len() < 12 {
        return Err(MapFileError::TooShort);
    }
    if data.get(0..4) != Some(CATALOG_MAGIC) {
        return Err(MapFileError::BadMagic);
    }
    let mut off = 4usize;
    let version = read_u16(data, &mut off).ok_or(MapFileError::TooShort)?;
    if version != CATALOG_VERSION {
        return Err(MapFileError::UnsupportedVersion(version));
    }
    off += 2;
    let count = read_u32(data, &mut off).ok_or(MapFileError::TooShort)? as usize;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let key = read_string(data, &mut off)?;
        let display_name = read_string(data, &mut off)?;
        let width = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
        let height = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
        let num_land_tiles = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
        let multiplayer_frequency = read_u32(data, &mut off).ok_or(MapFileError::TooShort)?;
        entries.push(MapCatalogEntry {
            key,
            display_name,
            width,
            height,
            num_land_tiles,
            multiplayer_frequency,
            default_roster: None,
            roster_presets: Vec::new(),
        });
    }
    if off < data.len() {
        let tag = read_u8(data, &mut off).ok_or(MapFileError::TooShort)?;
        if tag != CATALOG_ROSTER_TAG {
            return Err(MapFileError::BadCatalogTag(tag));
        }
        let len = read_u32(data, &mut off).ok_or(MapFileError::TooShort)? as usize;
        let end = off.checked_add(len).ok_or(MapFileError::TooShort)?;
        let payload = data.get(off..end).ok_or(MapFileError::TooShort)?;
        off = end;
        let mut cursor = 0usize;
        if read_u16(payload, &mut cursor).ok_or(MapFileError::TooShort)? != CATALOG_ROSTER_VERSION {
            return Err(MapFileError::InvalidCatalog(
                "unsupported roster summary version",
            ));
        }
        let metadata_count = read_u32(payload, &mut cursor).ok_or(MapFileError::TooShort)? as usize;
        if metadata_count != entries.len() {
            return Err(MapFileError::InvalidCatalog(
                "roster summary map count does not match catalog",
            ));
        }
        for entry in &mut entries {
            let key = read_string(payload, &mut cursor)?;
            if key != entry.key {
                return Err(MapFileError::InvalidCatalog(
                    "roster summary map order does not match catalog",
                ));
            }
            let default = read_string(payload, &mut cursor)?;
            let preset_count =
                read_u16(payload, &mut cursor).ok_or(MapFileError::TooShort)? as usize;
            let mut presets = Vec::with_capacity(preset_count);
            for _ in 0..preset_count {
                presets.push(MapRosterMeta {
                    id: read_string(payload, &mut cursor)?,
                    name: read_string(payload, &mut cursor)?,
                });
            }
            if !default.is_empty() && !presets.iter().any(|preset| preset.id == default) {
                return Err(MapFileError::InvalidCatalog(
                    "default roster summary is not listed",
                ));
            }
            entry.default_roster = (!default.is_empty()).then_some(default);
            entry.roster_presets = presets;
        }
        if cursor != payload.len() || off != data.len() {
            return Err(MapFileError::InvalidCatalog(
                "unexpected bytes in roster summary",
            ));
        }
    }
    Ok(MapCatalog { entries })
}

/// Build catalog from map folder keys and parsed headers.
/// Frequency comes from the folder's `info.toml` (written by sow-tools).
pub fn catalog_from_headers(
    items: impl IntoIterator<Item = (String, MapHeader, u32)>,
) -> MapCatalog {
    let mut entries: Vec<MapCatalogEntry> = items
        .into_iter()
        .map(|(key, h, frequency)| MapCatalogEntry {
            key,
            display_name: h.display_name,
            width: h.width,
            height: h.height,
            num_land_tiles: h.num_land_tiles,
            multiplayer_frequency: frequency,
            default_roster: h.default_roster,
            roster_presets: h.roster_presets,
        })
        .collect();
    entries.sort_by_key(|a| a.display_name.to_lowercase());
    MapCatalog { entries }
}

/// Parse `frequency` from an `info.toml` blob (`multiplayer_frequency`
/// ticket count for the weighted rotation; 0 = out of rotation). Pure, no I/O —
/// callers read the file. Missing/unparsable → default 1.
pub fn parse_frequency_toml(blob: &str) -> u32 {
    for line in blob.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("frequency") {
            let rest = rest.trim_start_matches(['=', ' ', '\t']);
            if let Ok(v) = rest.trim().parse::<u32>() {
                return v;
            }
        }
    }
    1
}

/// Decompress a `map.bin.br` payload (no-op if already decompressed SOWM).
pub fn decompress_map_payload(bytes: &[u8]) -> Result<Vec<u8>, MapFileError> {
    if bytes.len() >= 4 && &bytes[0..4] == MAP_MAGIC {
        return Ok(bytes.to_vec());
    }
    let mut out = Vec::new();
    let mut decoder = brotli::Decompressor::new(bytes, 4096);
    std::io::Read::read_to_end(&mut decoder, &mut out).map_err(|_| MapFileError::TooShort)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_map(geo_bounds: Option<GeoBounds>) -> MapFile {
        MapFile {
            display_name: "North America".to_string(),
            width: 4,
            height: 4,
            num_land_tiles: 10,
            spawns: vec![MapSpawn {
                name: "Rome".to_string(),
                flag: "it".to_string(),
                x: 1,
                y: 2,
            }],
            geo_bounds,
            default_roster: None,
            rosters: Vec::new(),
            terrain: vec![0u8; 16],
            bake: None,
        }
    }

    #[test]
    fn roundtrip_map_file() {
        let map = sample_map(None);
        let bytes = encode(&map);
        let parsed = parse(&bytes).unwrap();
        assert_eq!(parsed.display_name, "North America");
        assert_eq!(parsed.spawns.len(), 1);
        assert_eq!(parsed.terrain.len(), 16);
        assert_eq!(parsed.geo_bounds, None);
        assert!(parsed.bake.is_some());
    }

    #[test]
    fn legacy_maps_parse_for_migration_but_runtime_load_requires_bake() {
        let map = sample_map(None);
        let mut bytes = encode(&map);
        let header = parse_header(&bytes).unwrap();
        bytes.truncate(header.header_bytes + map.terrain.len());
        bytes[4..6].copy_from_slice(&LEGACY_MAP_VERSION.to_le_bytes());

        let parsed = parse(&bytes).unwrap();
        assert!(parsed.bake.is_none());
        assert!(matches!(
            crate::maps::load_map_from_payload(&bytes),
            Err(MapFileError::MissingBake)
        ));
    }

    #[test]
    fn transitional_inline_geo_v2_layout_still_parses_for_migration() {
        let map = sample_map(Some(GeoBounds::from_degrees(-20.0, -10.0, 30.0, 40.0)));
        let mut bytes = encode(&map);
        let header = parse_header(&bytes).unwrap();
        let terrain_end = header.header_bytes + map.terrain.len();
        let geo_record = bytes[terrain_end..terrain_end + 17].to_vec();
        bytes.drain(terrain_end..terrain_end + 17);
        bytes.splice(header.header_bytes..header.header_bytes, geo_record);
        bytes.truncate(header.header_bytes + 17 + map.terrain.len());
        bytes[4..6].copy_from_slice(&TRANSITIONAL_MAP_VERSION.to_le_bytes());

        let parsed = parse(&bytes).unwrap();
        assert_eq!(parsed.geo_bounds, map.geo_bounds);
        assert_eq!(parsed.terrain, map.terrain);
        assert!(parsed.bake.is_none());
    }

    #[test]
    fn map_roster_roundtrips_without_rewriting_legacy_map_fields() {
        let mut map = sample_map(Some(GeoBounds::from_degrees(-20.0, -10.0, 30.0, 40.0)));
        map.default_roster = Some("historical".into());
        map.rosters = vec![MapRosterPreset {
            id: "historical".into(),
            name: "Historical".into(),
            entries: vec![MapRosterEntry {
                entity_id: "nation_amanitore".into(),
                role: MapRosterRole::Nation,
                x: 2,
                y: 3,
                legacy_anchor: Some(0),
            }],
        }];

        validate_rosters(&map, true).unwrap();
        let bytes = encode(&map);
        let parsed = parse(&bytes).unwrap();
        assert_eq!(parsed.display_name, map.display_name);
        assert_eq!(parsed.spawns, map.spawns);
        assert_eq!(parsed.terrain, map.terrain);
        assert_eq!(parsed.geo_bounds, map.geo_bounds);
        assert_eq!(parsed.default_roster, map.default_roster);
        assert_eq!(parsed.rosters, map.rosters);
        let header = parse_header(&bytes).unwrap();
        assert_eq!(header.default_roster.as_deref(), Some("historical"));
        assert_eq!(header.roster_presets[0].id, "historical");

        let mut compressed = Vec::new();
        {
            let mut writer = brotli::CompressorWriter::new(&mut compressed, 4096, 5, 22);
            std::io::Write::write_all(&mut writer, &bytes).unwrap();
        }
        assert_eq!(decompress_map_payload(&compressed).unwrap(), bytes);
    }

    #[test]
    fn roster_survives_source_refresh_only_when_anchors_are_unchanged() {
        let mut previous = sample_map(None);
        previous.default_roster = Some("historical".into());
        previous.rosters = vec![MapRosterPreset {
            id: "historical".into(),
            name: "Historical".into(),
            entries: vec![MapRosterEntry {
                entity_id: "iceland".into(),
                role: MapRosterRole::Nation,
                x: 2,
                y: 3,
                legacy_anchor: Some(0),
            }],
        }];

        let mut replacement = sample_map(None);
        preserve_rosters(&previous, &mut replacement).unwrap();
        assert_eq!(replacement.rosters, previous.rosters);
        assert_eq!(replacement.default_roster, previous.default_roster);
        assert_eq!(replacement.spawns, previous.spawns);

        replacement.spawns[0].name = "Different anchor".into();
        replacement.rosters.clear();
        replacement.default_roster = None;
        assert!(preserve_rosters(&previous, &mut replacement).is_err());
        assert!(replacement.rosters.is_empty());
        assert!(replacement.default_roster.is_none());
    }

    #[test]
    fn no_roster_map_keeps_legacy_anchors_and_bakes_after_terrain() {
        let map = sample_map(None);
        let bytes = encode(&map);
        let header = parse_header(&bytes).unwrap();
        assert!(bytes.len() > header.header_bytes + map.terrain.len());
        assert_eq!(parse(&bytes).unwrap().spawns, map.spawns);
        assert!(parse(&bytes).unwrap().bake.is_some());
    }

    #[test]
    fn no_bounds_encodes_current_version_with_bake() {
        let bytes = encode(&sample_map(None));
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), MAP_VERSION);
    }

    #[test]
    fn roundtrip_with_trailing_bounds() {
        let bounds = GeoBounds::from_degrees(-30.5, 10.25, 60.0, 72.125);
        let map = sample_map(Some(bounds));
        let bytes = encode(&map);
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), MAP_VERSION);
        let parsed = parse(&bytes).unwrap();
        assert_eq!(parsed.geo_bounds, Some(bounds));
        assert_eq!(parsed.terrain.len(), 16);
        assert_eq!(parsed.spawns, map.spawns);
        let header = parse_header(&bytes).unwrap();
        assert_eq!(header.geo_bounds, Some(bounds));
        // Terrain sits at header_bytes; the geo record trails it.
        let terrain_end = header.header_bytes + map.terrain.len();
        assert_eq!(&bytes[header.header_bytes..terrain_end], &map.terrain[..]);
        assert_eq!(bytes[terrain_end], GEO_TAG_EQUIRECT);
        assert!(bytes.len() > terrain_end + 17);
        assert!(header.bake_record.is_some());
    }

    #[test]
    fn truncated_geo_record_is_too_short() {
        let bounds = GeoBounds::from_degrees(0.0, 0.0, 10.0, 10.0);
        let bytes = encode(&sample_map(Some(bounds)));
        // Cut inside the trailing geo record (after terrain).
        let cut = bytes.len() - 8;
        assert!(matches!(parse(&bytes[..cut]), Err(MapFileError::TooShort)));
    }

    #[test]
    fn future_version_rejected() {
        let mut bytes = encode(&sample_map(None));
        bytes[4..6].copy_from_slice(&4u16.to_le_bytes());
        assert!(matches!(
            parse(&bytes),
            Err(MapFileError::UnsupportedVersion(4))
        ));
    }

    #[test]
    fn bad_geo_tag_rejected() {
        let bounds = GeoBounds::from_degrees(0.0, 0.0, 10.0, 10.0);
        let map = sample_map(Some(bounds));
        let mut bytes = encode(&map);
        let header = parse_header(&bytes).unwrap();
        let tag_off = header.header_bytes + map.terrain.len();
        assert_eq!(bytes[tag_off], 1);
        bytes[tag_off] = 7;
        assert!(matches!(parse(&bytes), Err(MapFileError::BadGeoTag(7))));
    }

    #[test]
    fn project_maps_bounds_to_tiles() {
        // World-style full bbox on a 1000x800 grid.
        let b = GeoBounds::from_degrees(-180.0, -90.0, 180.0, 90.0);
        assert_eq!(b.project(90.0, -180.0, 1000, 800), Some((0, 0)));
        assert_eq!(b.project(-90.0, 180.0, 1000, 800), Some((999, 799)));
        // Equator/meridian center.
        assert_eq!(b.project(0.0, 0.0, 1000, 800), Some((500, 400)));
        // Matches poi_extractor formula: x=(lon-min_lon)*scale, y=(max_lat-lat)*scale.
        let e = GeoBounds::from_degrees(-10.0, 35.0, 40.0, 70.0);
        let (w, h) = (500u32, 350u32); // 10 px/degree
        let (x, y) = e.project(48.85, 2.35, w, h).unwrap(); // Paris
        assert_eq!(x, ((2.35 - -10.0) * 10.0) as u32);
        assert_eq!(y, ((70.0 - 48.85) * 10.0) as u32);
        // Outside → None.
        assert_eq!(e.project(40.7, -74.0, w, h), None); // New York not in Europe
    }

    #[test]
    fn project_handles_antimeridian_wrap() {
        // Pacific box from lon 90 to 210 (= -150): Hawaii at -155 is inside.
        let b = GeoBounds::from_degrees(90.0, -50.0, 210.0, 30.0);
        assert!(b.contains(21.3, -157.86)); // Honolulu
        assert!(b.contains(-36.85, 174.76)); // Auckland
        assert!(!b.contains(48.85, 2.35)); // Paris
        let (w, h) = (1200u32, 800u32);
        let (x_fiji, _) = b.project(-17.8, 178.0, w, h).unwrap();
        let (x_hawaii, _) = b.project(21.3, -157.86, w, h).unwrap();
        assert!(x_hawaii > x_fiji, "Hawaii must land east of Fiji");
    }

    #[test]
    fn roundtrip_catalog() {
        let cat = MapCatalog {
            entries: vec![MapCatalogEntry {
                key: "world".to_string(),
                display_name: "North America".to_string(),
                width: 100,
                height: 100,
                num_land_tiles: 5000,
                multiplayer_frequency: 20,
                default_roster: Some("historical".to_string()),
                roster_presets: vec![MapRosterMeta {
                    id: "historical".to_string(),
                    name: "Historical".to_string(),
                }],
            }],
        };
        let bytes = encode_catalog(&cat);
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), CATALOG_VERSION);
        let parsed = parse_catalog(&bytes).unwrap();
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.entries[0].key, "world");
        assert_eq!(parsed.entries[0].num_land_tiles, 5000);
        assert_eq!(parsed.entries[0].multiplayer_frequency, 20);
        assert_eq!(
            parsed.entries[0].default_roster.as_deref(),
            Some("historical")
        );
        assert_eq!(parsed.entries[0].roster_presets[0].name, "Historical");
    }

    #[test]
    fn roster_catalog_keeps_the_legacy_v2_entry_prefix() {
        let catalog = MapCatalog {
            entries: vec![MapCatalogEntry {
                key: "world".into(),
                display_name: "World".into(),
                width: 4,
                height: 4,
                num_land_tiles: 12,
                multiplayer_frequency: 1,
                default_roster: Some("historical".into()),
                roster_presets: vec![MapRosterMeta {
                    id: "historical".into(),
                    name: "Historical".into(),
                }],
            }],
        };
        let bytes = encode_catalog(&catalog);
        let mut offset = 4;
        assert_eq!(read_u16(&bytes, &mut offset), Some(2));
        offset += 2;
        let count = read_u32(&bytes, &mut offset).unwrap();
        assert_eq!(count, 1);
        let _ = read_string(&bytes, &mut offset).unwrap();
        let _ = read_string(&bytes, &mut offset).unwrap();
        offset += 16; // width, height, land count, rotation frequency
        assert_eq!(bytes[offset], CATALOG_ROSTER_TAG);

        // The deployed v2 reader stops after these entries and ignores trailing bytes.
        let legacy = parse_catalog(&bytes[..offset]).unwrap();
        assert_eq!(legacy.entries[0].default_roster, None);
        assert!(legacy.entries[0].roster_presets.is_empty());
        assert_eq!(
            parse_catalog(&bytes).unwrap().entries[0]
                .default_roster
                .as_deref(),
            Some("historical")
        );
    }

    #[test]
    fn parse_frequency_toml_ok() {
        assert_eq!(parse_frequency_toml("frequency = 7\n"), 7);
        assert_eq!(parse_frequency_toml("frequency=0\n"), 0);
        assert_eq!(parse_frequency_toml(""), 1);
        assert_eq!(parse_frequency_toml("frequency = 20\n# comment\n"), 20);
    }
}
