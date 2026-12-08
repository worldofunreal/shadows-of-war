use bitfield::bitfield;
use serde::{Deserialize, Serialize};

bitfield! {
    #[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[repr(transparent)]
    pub struct MapTile(u8);
    impl Debug;
    pub is_land, _: 7;
    pub is_shoreline, set_is_shoreline: 6;
    pub is_ocean, _: 5;
    pub u8, magnitude, _: 4, 0;
}

impl MapTile {
    pub fn from_byte(byte: u8) -> Self {
        MapTile(byte)
    }
    pub fn as_byte(&self) -> u8 {
        self.0
    }
    pub fn is_water(&self) -> bool {
        !self.is_land()
    }

    pub fn terrain_type(&self) -> TerrainType {
        if self.is_land() {
            let m = self.magnitude();
            if m < 10 {
                TerrainType::Land
            } else if m < 20 {
                TerrainType::Highland
            } else {
                TerrainType::Mountain
            }
        } else if self.is_ocean() {
            TerrainType::Water
        } else {
            TerrainType::Lake
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainType {
    Water,
    Lake,
    Land,
    Highland,
    Mountain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum TileResource {
    None = 0,
    Corn = 1,
    Rice = 2,
    Wheat = 3,
    Copper = 4,
    Stone = 5,
    Iron = 6,
    Jade = 7,
    Diamonds = 8,
    Salt = 9,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct GameMap {
    pub width: u32,
    pub height: u32,
    pub terrain: Vec<MapTile>,
    state: Vec<u16>,
    #[serde(skip)]
    pub dirty_tiles: Vec<usize>,
    #[serde(skip)]
    ownership_revision: u64,
    #[serde(skip)]
    neighbor_counts: Vec<Vec<(u16, u32)>>,
    #[serde(skip)]
    neighbor_counts_valid: bool,
}

impl PartialEq for GameMap {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.terrain == other.terrain
            && self.state == other.state
            && self.dirty_tiles == other.dirty_tiles
    }
}

/// Cardinal 4-neighbor deltas: East, West, North, South. Bit index matches border mask packing.
pub const CARDINAL_NEIGHBOR_DELTAS: [(i32, i32); 4] = [
    (1, 0),  // bit 0 — East
    (-1, 0), // bit 1 — West
    (0, -1), // bit 2 — North
    (0, 1),  // bit 3 — South
];

impl GameMap {
    pub const PLAYER_ID_MASK: u16 = 0x0FFF;
    pub fn new(width: u32, height: u32) -> Self {
        let size = (width * height) as usize;
        Self {
            width,
            height,
            terrain: vec![MapTile::from_byte(0b10000000); size],
            state: vec![0; size],
            dirty_tiles: Vec::new(),
            ownership_revision: 0,
            neighbor_counts: Vec::new(),
            neighbor_counts_valid: true,
        }
    }

    /// Read-only packed per-tile state. Ownership writes must use `set_owner_id`
    /// so derived caches can observe actual owner changes.
    #[inline(always)]
    pub fn owner_states(&self) -> &[u16] {
        &self.state
    }

    /// Monotonic within the lifetime of this map; excluded from saved and wire state.
    #[inline(always)]
    pub fn ownership_revision(&self) -> u64 {
        self.ownership_revision
    }

    pub(crate) fn restore_ownership_revision(&mut self, revision: u64) {
        self.ownership_revision = revision;
    }

    #[inline(always)]
    pub fn ref_id(&self, x: u32, y: u32) -> usize {
        (y * self.width + x) as usize
    }
    #[inline(always)]
    pub fn terrain_type(&self, x: u32, y: u32) -> TerrainType {
        self.terrain[self.ref_id(x, y)].terrain_type()
    }
    #[inline(always)]
    pub fn is_valid_coord(&self, x: i32, y: i32) -> bool {
        x >= 0 && x < self.width as i32 && y >= 0 && y < self.height as i32
    }
    #[inline(always)]
    pub fn owner_id(&self, x: u32, y: u32) -> u16 {
        self.state[self.ref_id(x, y)] & Self::PLAYER_ID_MASK
    }
    #[inline(always)]
    pub fn set_owner_id(&mut self, x: u32, y: u32, player_id: u16) {
        let r = self.ref_id(x, y);
        let old = self.state[r];
        let new = (self.state[r] & !Self::PLAYER_ID_MASK) | (player_id & Self::PLAYER_ID_MASK);
        if old != new {
            self.state[r] = new;
            self.dirty_tiles.push(r);
            let old_owner = old & Self::PLAYER_ID_MASK;
            let new_owner = new & Self::PLAYER_ID_MASK;
            if old_owner != new_owner {
                self.ownership_revision = self.ownership_revision.wrapping_add(1);
                if self.neighbor_counts_valid {
                    self.update_neighbor_counts_for_tile(x, y, r, old_owner, new_owner);
                }
            }
        }
    }

    /// Applies a contiguous ownership conversion while updating adjacency counts only
    /// along its boundary. `boundary_tiles` contains converted tiles with an external
    /// neighbor; `stamps` identifies every tile in the converted component.
    pub(crate) fn set_owner_ids_batch(
        &mut self,
        tiles: &[u32],
        boundary_tiles: &[u32],
        old_owner: u16,
        new_owner: u16,
        stamps: &[u32],
        stamp: u32,
    ) {
        if tiles.is_empty() || old_owner == new_owner || self.width == 0 {
            return;
        }

        for &tile in tiles {
            let idx = tile as usize;
            let old = self.state[idx];
            debug_assert_eq!(old & Self::PLAYER_ID_MASK, old_owner);
            self.state[idx] = (old & !Self::PLAYER_ID_MASK) | (new_owner & Self::PLAYER_ID_MASK);
            self.dirty_tiles.push(idx);
        }
        self.ownership_revision = self.ownership_revision.wrapping_add(tiles.len() as u64);

        if !self.neighbor_counts_valid {
            return;
        }

        const DELTAS: [(i32, i32); 8] = [
            (1, 0),
            (-1, 0),
            (0, -1),
            (0, 1),
            (1, -1),
            (-1, -1),
            (1, 1),
            (-1, 1),
        ];
        let width = self.width as i32;
        let height = self.height as i32;
        for &tile in boundary_tiles {
            let x = tile % self.width;
            let y = tile / self.width;
            let idx = tile as usize;
            let tile_is_land = self.terrain[idx].is_land();
            for &(dx, dy) in &DELTAS {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || nx >= width || ny < 0 || ny >= height {
                    continue;
                }
                let neighbor_idx = (ny as u32 * self.width + nx as u32) as usize;
                if stamps[neighbor_idx] == stamp {
                    continue;
                }
                let neighbor_owner = self.state[neighbor_idx] & Self::PLAYER_ID_MASK;
                let neighbor_is_land = self.terrain[neighbor_idx].is_land();

                if old_owner != neighbor_owner && (neighbor_owner != 0 || neighbor_is_land) {
                    self.adjust_neighbor_edge(old_owner, neighbor_owner, -1);
                }
                if neighbor_owner != 0 && (old_owner != 0 || tile_is_land) {
                    self.adjust_neighbor_edge(neighbor_owner, old_owner, -1);
                }
                if new_owner != neighbor_owner && (neighbor_owner != 0 || neighbor_is_land) {
                    self.adjust_neighbor_edge(new_owner, neighbor_owner, 1);
                }
                if neighbor_owner != 0
                    && neighbor_owner != new_owner
                    && (new_owner != 0 || tile_is_land)
                {
                    self.adjust_neighbor_edge(neighbor_owner, new_owner, 1);
                }
            }
        }
    }

    pub fn ensure_neighbor_counts(&mut self) {
        if !self.neighbor_counts_valid {
            self.rebuild_neighbor_counts();
        }
    }

    /// Returns deterministically ordered `(neighbor_owner_id, edge_count)` pairs
    /// for `owner_id`. `neighbor_owner_id == 0` counts 8-neighbor edges to neutral land.
    pub fn neighbor_entries(&mut self, owner_id: u16) -> &[(u16, u32)] {
        self.ensure_neighbor_counts();
        if owner_id == 0 {
            return &[];
        }
        self.neighbor_counts
            .get(usize::from(owner_id))
            .map_or(&[], Vec::as_slice)
    }

    fn adjust_neighbor_edge(&mut self, owner: u16, neighbor: u16, delta: i32) {
        let idx = usize::from(owner);
        if delta > 0 {
            if self.neighbor_counts.len() <= idx {
                self.neighbor_counts.resize_with(idx + 1, Vec::new);
            }
            let entries = &mut self.neighbor_counts[idx];
            match entries.binary_search_by_key(&neighbor, |&(id, _)| id) {
                Ok(pos) => entries[pos].1 += delta as u32,
                Err(pos) => entries.insert(pos, (neighbor, delta as u32)),
            }
        } else if delta < 0
            && let Some(entries) = self.neighbor_counts.get_mut(idx)
            && let Ok(pos) = entries.binary_search_by_key(&neighbor, |&(id, _)| id)
        {
            let dec = (-delta) as u32;
            if entries[pos].1 <= dec {
                entries.remove(pos);
            } else {
                entries[pos].1 -= dec;
            }
        }
    }

    fn update_neighbor_counts_for_tile(
        &mut self,
        x: u32,
        y: u32,
        r: usize,
        old_owner: u16,
        new_owner: u16,
    ) {
        const DELTAS: [(i32, i32); 8] = [
            (1, 0),
            (-1, 0),
            (0, -1),
            (0, 1),
            (1, -1),
            (-1, -1),
            (1, 1),
            (-1, 1),
        ];
        let tile_is_land = self.terrain[r].is_land();
        let w = self.width as i32;
        let h = self.height as i32;
        for &(dx, dy) in &DELTAS {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || nx >= w || ny < 0 || ny >= h {
                continue;
            }
            let nr = (ny as u32 * self.width + nx as u32) as usize;
            let n_owner = self.state[nr] & Self::PLAYER_ID_MASK;
            let n_is_land = self.terrain[nr].is_land();
            if old_owner != 0 && n_owner != old_owner && (n_owner != 0 || n_is_land) {
                self.adjust_neighbor_edge(old_owner, n_owner, -1);
            }
            if n_owner != 0 && old_owner != n_owner && (old_owner != 0 || tile_is_land) {
                self.adjust_neighbor_edge(n_owner, old_owner, -1);
            }
            if new_owner != 0 && n_owner != new_owner && (n_owner != 0 || n_is_land) {
                self.adjust_neighbor_edge(new_owner, n_owner, 1);
            }
            if n_owner != 0 && new_owner != n_owner && (new_owner != 0 || tile_is_land) {
                self.adjust_neighbor_edge(n_owner, new_owner, 1);
            }
        }
    }

    fn rebuild_neighbor_counts(&mut self) {
        const DELTAS: [(i32, i32); 8] = [
            (1, 0),
            (-1, 0),
            (0, -1),
            (0, 1),
            (1, -1),
            (-1, -1),
            (1, 1),
            (-1, 1),
        ];
        self.neighbor_counts.clear();
        let w = self.width as i32;
        let h = self.height as i32;
        for y in 0..self.height {
            for x in 0..self.width {
                let r = (y * self.width + x) as usize;
                let owner = self.state[r] & Self::PLAYER_ID_MASK;
                if owner == 0 {
                    continue;
                }
                for &(dx, dy) in &DELTAS {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || nx >= w || ny < 0 || ny >= h {
                        continue;
                    }
                    let nr = (ny as u32 * self.width + nx as u32) as usize;
                    let n_owner = self.state[nr] & Self::PLAYER_ID_MASK;
                    if n_owner != owner && (n_owner != 0 || self.terrain[nr].is_land()) {
                        self.adjust_neighbor_edge(owner, n_owner, 1);
                    }
                }
            }
        }
        self.neighbor_counts_valid = true;
    }
    #[inline(always)]
    pub fn for_each_neighbor(&self, x: u32, y: u32, mut f: impl FnMut(u32, u32)) {
        let neighbors = [
            (1, 0),   // East
            (-1, 0),  // West
            (0, -1),  // North
            (0, 1),   // South
            (1, -1),  // Northeast
            (-1, -1), // Northwest
            (1, 1),   // Southeast
            (-1, 1),  // Southwest
        ];
        for &(dx, dy) in &neighbors {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx >= 0 && nx < self.width as i32 && ny >= 0 && ny < self.height as i32 {
                f(nx as u32, ny as u32);
            }
        }
    }
    #[inline(always)]
    pub fn for_each_neighbor4(&self, x: u32, y: u32, mut f: impl FnMut(u32, u32)) {
        for &(dx, dy) in &CARDINAL_NEIGHBOR_DELTAS {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if self.is_valid_coord(nx, ny) {
                f(nx as u32, ny as u32);
            }
        }
    }
    #[inline(always)]
    pub fn neighbors(&self, x: u32, y: u32) -> Vec<(u32, u32)> {
        let mut r = Vec::with_capacity(8);
        self.for_each_neighbor(x, y, |nx, ny| r.push((nx, ny)));
        r
    }
    #[inline(always)]
    pub fn is_border_tile(&self, x: u32, y: u32, player_id: u16) -> bool {
        if self.owner_id(x, y) != player_id {
            return false;
        }
        let deltas = [
            (1, 0),   // East
            (-1, 0),  // West
            (0, -1),  // North
            (0, 1),   // South
            (1, -1),  // Northeast
            (-1, -1), // Northwest
            (1, 1),   // Southeast
            (-1, 1),  // Southwest
        ];
        for &(dx, dy) in &deltas {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx >= 0
                && nx < self.width as i32
                && ny >= 0
                && ny < self.height as i32
                && self.owner_id(nx as u32, ny as u32) != player_id
            {
                return true;
            }
        }
        false
    }
    #[inline(always)]
    pub fn is_adjacent_to_player(&self, x: u32, y: u32, player_id: u16) -> bool {
        let deltas = [
            (1, 0),   // East
            (-1, 0),  // West
            (0, -1),  // North
            (0, 1),   // South
            (1, -1),  // Northeast
            (-1, -1), // Northwest
            (1, 1),   // Southeast
            (-1, 1),  // Southwest
        ];
        for &(dx, dy) in &deltas {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx >= 0
                && nx < self.width as i32
                && ny >= 0
                && ny < self.height as i32
                && self.owner_id(nx as u32, ny as u32) == player_id
            {
                return true;
            }
        }
        false
    }

    pub fn compute_shorelines(&mut self) {
        let mut new_terrain = self.terrain.clone();
        for y in 0..self.height {
            for x in 0..self.width {
                let idx = self.ref_id(x, y);
                let mut is_shore = false;
                if new_terrain[idx].is_land() {
                    self.for_each_neighbor(x, y, |nx, ny| {
                        if !self.terrain[self.ref_id(nx, ny)].is_land() {
                            is_shore = true;
                        }
                    });
                }
                new_terrain[idx].set_is_shoreline(is_shore);
            }
        }
        self.terrain = new_terrain;
        self.neighbor_counts_valid = false;
    }
}

#[cfg(test)]
mod ownership_revision_tests {
    use super::GameMap;

    #[test]
    fn ownership_revision_tracks_only_actual_owner_changes() {
        let mut map = GameMap::new(2, 1);
        assert_eq!(map.ownership_revision(), 0);

        map.set_owner_id(0, 0, 7);
        assert_eq!(map.ownership_revision(), 1);
        map.set_owner_id(0, 0, 7);
        assert_eq!(map.ownership_revision(), 1);
        assert_eq!(map.ownership_revision(), 1);
        map.set_owner_id(0, 0, 9);
        assert_eq!(map.ownership_revision(), 2);
        map.set_owner_id(0, 0, 0);
        assert_eq!(map.ownership_revision(), 3);
    }

    #[test]
    fn ownership_revision_is_not_serialized_or_part_of_map_equality() {
        let mut original = GameMap::new(1, 1);
        original.set_owner_id(0, 0, 1);
        let mut restored = original.clone();
        restored.ownership_revision = 0;

        assert_eq!(original, restored);
        let serialized = serde_json::to_value(&original).expect("map serializes");
        assert!(serialized.get("ownership_revision").is_none());
    }
}

#[cfg(test)]
mod border_mask_tests {
    use super::CARDINAL_NEIGHBOR_DELTAS;

    fn compute_border_mask_u32(raw: &[u32], w: u32, h: u32, x: u32, y: u32) -> u32 {
        let i = (y * w + x) as usize;
        let cell = raw[i];
        let owner = cell & 0xFFF;
        let terr = (cell >> 16) & 0xFF;
        let c_land = (terr & 0x80) != 0;
        let c_ocean = (terr & 0x80) == 0 && (terr & 0x20) != 0;
        let mut mask = 0u32;
        for (bit, &(dx, dy)) in CARDINAL_NEIGHBOR_DELTAS.iter().enumerate() {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                mask |= 1 << bit;
                continue;
            }
            let ni = (ny as u32 * w + nx as u32) as usize;
            let nraw = raw[ni];
            let no = nraw & 0xFFF;
            let nterr = (nraw >> 16) & 0xFF;
            let n_land = (nterr & 0x80) != 0;
            if no != owner {
                mask |= 1 << bit;
                continue;
            }
            if owner == 0 && no == 0 && c_land != n_land {
                let n_ocean = (nterr & 0x80) == 0 && (nterr & 0x20) != 0;
                if (c_land && !n_land && n_ocean) || (n_land && !c_land && c_ocean) {
                    mask |= 1 << bit;
                }
            }
        }
        mask
    }

    #[test]
    fn land_next_to_inland_lake_same_owner_does_not_set_border_bit() {
        let w = 6u32;
        let h = 6u32;
        let land = 0x80u32;
        let lake = 0x03u32;
        let owner = 120u32;
        let mut raw: Vec<u32> = (0..(w * h)).map(|_| owner | (land << 16)).collect();
        let cx = 2u32;
        let cy = 2u32;
        let ni = (cy * w + (cx + 1)) as usize;
        raw[ni] = owner | (lake << 16);
        let m = compute_border_mask_u32(&raw, w, h, cx, cy);
        assert_eq!(
            m & 1,
            0,
            "east bit: land vs inland lake same owner should not border"
        );
    }

    #[test]
    fn land_next_to_ocean_same_claimed_owner_has_no_coast_mask_bit() {
        let w = 6u32;
        let h = 6u32;
        let land = 0x80u32;
        let ocean = 0x20u32;
        let owner = 120u32;
        let mut raw: Vec<u32> = (0..(w * h)).map(|_| owner | (land << 16)).collect();
        let cx = 2u32;
        let cy = 2u32;
        let ni = (cy * w + (cx + 1)) as usize;
        raw[ni] = owner | (ocean << 16);
        let m = compute_border_mask_u32(&raw, w, h, cx, cy);
        assert_eq!(m & 1, 0, "claimed tiles: no same-owner coast bits");
    }

    #[test]
    fn neutral_land_next_to_ocean_owner_zero_keeps_coast_mask_bit() {
        let w = 6u32;
        let h = 6u32;
        let land = 0x80u32;
        let ocean = 0x20u32;
        let mut raw: Vec<u32> = (0..(w * h)).map(|_| ocean << 16).collect();
        let cx = 2u32;
        let cy = 2u32;
        let ni = (cy * w + cx) as usize;
        raw[ni] = land << 16;
        let m = compute_border_mask_u32(&raw, w, h, cx, cy);
        assert_ne!(m & 1, 0, "neutral ocean still gets coast bits");
    }

    #[test]
    fn uniform_land_interior_has_zero_border_mask() {
        let w = 8u32;
        let h = 8u32;
        let terrain_land = 0x80u32;
        let pack = |owner: u32| owner | (terrain_land << 16);
        let raw: Vec<u32> = (0..(w * h)).map(|_| pack(5)).collect();
        assert_eq!(compute_border_mask_u32(&raw, w, h, 3, 3), 0);
        assert_eq!(compute_border_mask_u32(&raw, w, h, 4, 4), 0);
    }

    #[test]
    fn owner_step_sets_political_border_bit() {
        let w = 4u32;
        let h = 4u32;
        let land = 0x80u32;
        let mut raw: Vec<u32> = (0..(w * h)).map(|_| 1u32 | (land << 16)).collect();
        let i = (w + 2) as usize;
        raw[i] = 2 | (land << 16);
        let m = compute_border_mask_u32(&raw, w, h, 1, 1);
        assert_ne!(m, 0, "expected border between owner 1 and 2");
    }
}
