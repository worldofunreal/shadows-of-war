//! Connected-component labeling of the water plane. Two shoreline tiles share a `component`
//! iff they touch the same connected body of water — ocean, lake, or river.
//!
//! Computed once at map-load (terrain is static). Each client does this locally
//! off the deterministic terrain bytes, so no network payload required.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

use crate::map::{CARDINAL_NEIGHBOR_DELTAS, GameMap, MapTile};

#[inline]
fn for_each_cardinal_neighbor(
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    mut visit: impl FnMut(u32, u32),
) {
    for &(dx, dy) in &CARDINAL_NEIGHBOR_DELTAS {
        let nx = x as i32 + dx;
        let ny = y as i32 + dy;
        if nx >= 0 && nx < width as i32 && ny >= 0 && ny < height as i32 {
            visit(nx as u32, ny as u32);
        }
    }
}

/// Component labels indexed by linear tile index (`y * width + x`).
///
/// - Water tile → ID of its flood-fill group (`>= 1`)
/// - Land + shoreline tile → ID of the smallest-ID water component any 4-neighbor
///   water tile belongs to (deterministic tie-break). This lets callers ask
///   "does my shore and the target's shore touch the same water body?" in O(1).
/// - Any other tile → `0` (no water component, not launchable, not landable).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WaterComponents {
    pub components: Vec<u32>,
    pub count: u32,
    /// Land shoreline indices grouped by their connected water component.
    /// Terrain is static, so this replaces a map-sized BFS for neutral targets.
    pub(crate) shoreline_tiles: Vec<Vec<u32>>,
}

#[inline]
fn gallop_partition_point(slice: &[u32], mut pred: impl FnMut(u32) -> bool) -> usize {
    let n = slice.len();
    if n == 0 || !pred(slice[0]) {
        return 0;
    }
    let mut lo = 0usize;
    let mut step = 1usize;
    while lo + step < n && pred(slice[lo + step]) {
        lo += step;
        step <<= 1;
    }
    let hi = (lo + step + 1).min(n);
    lo + 1 + slice[lo + 1..hi].partition_point(|&v| pred(v))
}

#[derive(Clone, Copy)]
struct ShoreHead {
    tile: u32,
    row_base: u32,
    y_dist: u32,
    index: usize,
    bound: usize,
    right: bool,
}

#[derive(Clone, Copy)]
struct ShoreHeadNode {
    head: ShoreHead,
    next: usize,
}

impl WaterComponents {
    /// Merge the two distance-ordered halves of each shoreline row. Only the
    /// returned shores consume the caller's candidate budget; row bounds use
    /// binary searches on the existing, row-major component index.
    #[cfg(test)]
    pub(crate) fn nearby_shores(
        &self,
        map: &GameMap,
        component: u32,
        source: u32,
        radius: u32,
        limit: usize,
    ) -> Vec<u32> {
        self.nearby_shores_filtered(map, component, source, radius, limit, limit, |_| true)
    }

    /// Distance-ordered shoreline scan that skips rejected tiles (e.g. own/allied coast) so
    /// large domestic continents do not exhaust `limit` before reaching a nearby strait.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn nearby_shores_filtered(
        &self,
        map: &GameMap,
        component: u32,
        source: u32,
        radius: u32,
        limit: usize,
        max_pops: usize,
        mut matches: impl FnMut(u32) -> bool,
    ) -> Vec<u32> {
        let Some(shores) = self.shoreline_tiles.get(component as usize) else {
            return Vec::new();
        };
        if limit == 0
            || max_pops == 0
            || map.width == 0
            || source >= map.width.saturating_mul(map.height)
        {
            return Vec::new();
        }
        let width = map.width;
        let (sx, sy) = (source % width, source / width);
        let min_x = sx.saturating_sub(radius);
        let max_x = sx.saturating_add(radius).min(width - 1);
        let min_y = sy.saturating_sub(radius);
        let max_y = sy.saturating_add(radius).min(map.height - 1);
        let y_begin = shores.partition_point(|&tile| tile < min_y * width + min_x);
        let y_end =
            y_begin + shores[y_begin..].partition_point(|&tile| tile <= max_y * width + max_x);

        if radius <= 2048 {
            let num_buckets = (2 * radius as usize) + 1;
            let mut heads_by_dist = vec![usize::MAX; num_buckets];
            let row_span = (max_y - min_y + 1) as usize;
            let mut nodes = Vec::with_capacity(row_span * 2 + max_pops.min(256));
            let mut row_cursor = y_begin;
            for y in min_y..=max_y {
                if row_cursor >= y_end {
                    break;
                }
                let row = y * width;
                let lo_bound = row + min_x;
                let hi_bound = row + max_x;
                if shores[row_cursor] > hi_bound {
                    continue;
                }
                let begin = if shores[row_cursor] >= lo_bound {
                    row_cursor
                } else {
                    row_cursor
                        + gallop_partition_point(&shores[row_cursor..y_end], |tile| tile < lo_bound)
                };
                if begin >= y_end || shores[begin] > hi_bound {
                    row_cursor = begin;
                    continue;
                }
                let end =
                    begin + gallop_partition_point(&shores[begin..y_end], |tile| tile <= hi_bound);
                row_cursor = end;
                let y_dist = sy.abs_diff(y);
                let split = begin + shores[begin..end].partition_point(|&tile| tile < row + sx);
                for (index, bound, right) in [
                    (split.checked_sub(1).filter(|&i| i >= begin), begin, false),
                    ((split < end).then_some(split), end, true),
                ] {
                    if let Some(index) = index {
                        let tile = shores[index];
                        let dist = (y_dist + (tile - row).abs_diff(sx)) as usize;
                        let node_idx = nodes.len();
                        nodes.push(ShoreHeadNode {
                            head: ShoreHead {
                                tile,
                                row_base: row,
                                y_dist,
                                index,
                                bound,
                                right,
                            },
                            next: heads_by_dist[dist],
                        });
                        heads_by_dist[dist] = node_idx;
                    }
                }
            }
            let mut nearby = Vec::with_capacity(limit.min(max_pops));
            let mut pops = 0usize;
            let mut level = Vec::new();
            for dist in 0..num_buckets {
                if nearby.len() >= limit || pops >= max_pops {
                    break;
                }
                let mut cur = heads_by_dist[dist];
                if cur == usize::MAX {
                    continue;
                }
                level.clear();
                while cur != usize::MAX {
                    let node = nodes[cur];
                    level.push(node.head);
                    cur = node.next;
                }
                if level.len() > 1 {
                    level.sort_unstable_by_key(|h| h.tile);
                }
                for &head in &level {
                    if nearby.len() >= limit || pops >= max_pops {
                        break;
                    }
                    pops += 1;
                    if matches(head.tile) {
                        nearby.push(head.tile);
                    }
                    let next_index = if head.right {
                        (head.index + 1 < head.bound).then_some(head.index + 1)
                    } else {
                        head.index.checked_sub(1).filter(|&i| i >= head.bound)
                    };
                    if let Some(index) = next_index {
                        let tile = shores[index];
                        let next_dist =
                            (head.y_dist + (tile - head.row_base).abs_diff(sx)) as usize;
                        let node_idx = nodes.len();
                        nodes.push(ShoreHeadNode {
                            head: ShoreHead {
                                tile,
                                row_base: head.row_base,
                                y_dist: head.y_dist,
                                index,
                                bound: head.bound,
                                right: head.right,
                            },
                            next: heads_by_dist[next_dist],
                        });
                        heads_by_dist[next_dist] = node_idx;
                    }
                }
            }
            return nearby;
        }

        let distance = |tile: u32| sx.abs_diff(tile % width) + sy.abs_diff(tile / width);
        let mut heads = BinaryHeap::new();
        let mut row_cursor = y_begin;
        for y in min_y..=max_y {
            if row_cursor >= y_end {
                break;
            }
            let row = y * width;
            let lo_bound = row + min_x;
            let hi_bound = row + max_x;
            if shores[row_cursor] > hi_bound {
                continue;
            }
            let begin = if shores[row_cursor] >= lo_bound {
                row_cursor
            } else {
                row_cursor + shores[row_cursor..y_end].partition_point(|&tile| tile < lo_bound)
            };
            if begin >= y_end || shores[begin] > hi_bound {
                row_cursor = begin;
                continue;
            }
            let end = begin + shores[begin..y_end].partition_point(|&tile| tile <= hi_bound);
            row_cursor = end;
            let split = begin + shores[begin..end].partition_point(|&tile| tile < row + sx);
            for (index, bound, right) in [
                (split.checked_sub(1).filter(|&i| i >= begin), begin, false),
                ((split < end).then_some(split), end, true),
            ] {
                if let Some(index) = index {
                    let tile = shores[index];
                    heads.push(Reverse((distance(tile), tile, index, bound, right)));
                }
            }
        }
        let mut nearby = Vec::with_capacity(limit.min(max_pops));
        let mut pops = 0usize;
        while nearby.len() < limit && pops < max_pops {
            let Some(Reverse((_, tile, index, bound, right))) = heads.pop() else {
                break;
            };
            pops += 1;
            if matches(tile) {
                nearby.push(tile);
            }
            let next = if right {
                (index + 1 < bound).then_some(index + 1)
            } else {
                index.checked_sub(1).filter(|&i| i >= bound)
            };
            if let Some(index) = next {
                let tile = shores[index];
                heads.push(Reverse((distance(tile), tile, index, bound, right)));
            }
        }
        nearby
    }

    fn from_components(components: Vec<u32>, count: u32, terrain: &[MapTile]) -> Self {
        let mut shoreline_tiles = vec![Vec::new(); count as usize + 1];
        for (idx, &component) in components.iter().enumerate() {
            if component == 0 {
                continue;
            }
            let tile = terrain[idx];
            if tile.is_land() && tile.is_shoreline() {
                shoreline_tiles[component as usize].push(idx as u32);
            }
        }
        Self {
            components,
            count,
            shoreline_tiles,
        }
    }

    pub(crate) fn from_baked_components(
        components: Vec<u32>,
        count: u32,
        shoreline_tiles: Vec<Vec<u32>>,
    ) -> Self {
        Self {
            components,
            count,
            shoreline_tiles,
        }
    }

    pub(crate) fn compute_from_terrain(width: u32, height: u32, terrain: &[MapTile]) -> Self {
        let mut builder = WaterComponentsBuilder::from_terrain(width, height, terrain.to_vec());
        loop {
            let (_, result) = builder.step(usize::MAX);
            if let Some(components) = result {
                return components;
            }
        }
    }

    /// One-shot flood-fill (4-connectivity) over water tiles, followed by shore
    /// inheritance. `O(width * height)` time, `O(width * height)` memory.
    pub fn compute<F: FnMut(f32)>(map: &GameMap, mut on_progress: F) -> Self {
        let n = (map.width as usize) * (map.height as usize);
        if n == 0 {
            return Self::default();
        }
        let w = map.width;
        let mut components = vec![0u32; n];
        let mut count: u32 = 0;
        let mut queue: VecDeque<u32> = VecDeque::new();

        // ── 1. Label water bodies ────────────────────────────────────────
        let step1 = (n / 100).max(1);
        for start in 0..n {
            if start % step1 == 0 {
                on_progress((start as f32 / n as f32) * 0.8);
            }
            if map.terrain[start].is_land() || components[start] != 0 {
                continue;
            }
            count += 1;
            let id = count;
            components[start] = id;
            queue.clear();
            queue.push_back(start as u32);
            while let Some(t) = queue.pop_front() {
                let x = t % w;
                let y = t / w;
                for_each_cardinal_neighbor(w, map.height, x, y, |nx, ny| {
                    let ni = (ny * w + nx) as usize;
                    if !map.terrain[ni].is_land() && components[ni] == 0 {
                        components[ni] = id;
                        queue.push_back(ni as u32);
                    }
                });
            }
        }

        // ── 2. Shore tiles inherit the smallest adjacent water component ─
        //    (min-ID tie-break keeps this 100% deterministic across clients)
        let step2 = (n / 100).max(1);
        for idx in 0..n {
            if idx % step2 == 0 {
                on_progress(0.8 + (idx as f32 / n as f32) * 0.2);
            }
            let tile = map.terrain[idx];
            if !tile.is_land() || !tile.is_shoreline() {
                continue;
            }
            let x = (idx as u32) % w;
            let y = (idx as u32) / w;
            let mut best: u32 = 0;
            for_each_cardinal_neighbor(w, map.height, x, y, |nx, ny| {
                let ni = (ny * w + nx) as usize;
                if !map.terrain[ni].is_land() {
                    let c = components[ni];
                    if c > 0 && (best == 0 || c < best) {
                        best = c;
                    }
                }
            });
            components[idx] = best;
        }

        Self::from_components(components, count, &map.terrain)
    }

    #[inline]
    pub fn component_of(&self, idx: u32) -> u32 {
        self.components.get(idx as usize).copied().unwrap_or(0)
    }
}

/// Incremental form of [`WaterComponents::compute`]. It performs bounded work
/// per [`Self::step`] call while preserving the exact scan/BFS order of the
/// one-shot implementation. This is used by the browser client to yield to the
/// renderer between chunks; native callers can continue using `compute`.
pub struct WaterComponentsBuilder {
    width: u32,
    height: u32,
    terrain: Vec<crate::map::MapTile>,
    components: Vec<u32>,
    count: u32,
    queue: VecDeque<u32>,
    scan_index: usize,
    shore_index: usize,
    phase: BuildPhase,
    result_taken: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BuildPhase {
    LabelWater,
    InheritShore,
    Complete,
}

impl WaterComponentsBuilder {
    pub fn new(map: &GameMap) -> Self {
        Self::from_terrain(map.width, map.height, map.terrain.clone())
    }

    fn from_terrain(width: u32, height: u32, terrain: Vec<crate::map::MapTile>) -> Self {
        let n = (width as usize) * (height as usize);
        Self {
            width,
            height,
            terrain,
            components: vec![0; n],
            count: 0,
            queue: VecDeque::new(),
            scan_index: 0,
            shore_index: 0,
            phase: if n == 0 {
                BuildPhase::Complete
            } else {
                BuildPhase::LabelWater
            },
            result_taken: false,
        }
    }

    /// Run at most `budget` tile/queue operations and return `(progress,
    /// result)`. `result` is `Some` exactly once, when all components are ready.
    pub fn step(&mut self, budget: usize) -> (f32, Option<WaterComponents>) {
        if self.phase == BuildPhase::Complete {
            if self.result_taken {
                return (1.0, None);
            }
            self.result_taken = true;
            let components = std::mem::take(&mut self.components);
            return (
                1.0,
                Some(WaterComponents::from_components(
                    components,
                    self.count,
                    &self.terrain,
                )),
            );
        }

        let budget = budget.max(1);
        let n = self.terrain.len();
        let mut work = 0;

        while work < budget {
            match self.phase {
                BuildPhase::LabelWater => {
                    if let Some(t) = self.queue.pop_front() {
                        self.visit_water_tile(t);
                        work += 1;
                    } else if self.scan_index < n {
                        let start = self.scan_index;
                        self.scan_index += 1;
                        work += 1;
                        if !self.terrain[start].is_land() && self.components[start] == 0 {
                            self.count += 1;
                            self.components[start] = self.count;
                            self.queue.push_back(start as u32);
                        }
                    } else {
                        self.phase = BuildPhase::InheritShore;
                        self.shore_index = 0;
                    }
                }
                BuildPhase::InheritShore => {
                    if self.shore_index < n {
                        let idx = self.shore_index;
                        self.shore_index += 1;
                        work += 1;
                        self.inherit_shore(idx);
                    } else {
                        self.phase = BuildPhase::Complete;
                        break;
                    }
                }
                BuildPhase::Complete => break,
            }
        }

        if self.phase == BuildPhase::Complete {
            self.result_taken = true;
            let components = std::mem::take(&mut self.components);
            return (
                1.0,
                Some(WaterComponents::from_components(
                    components,
                    self.count,
                    &self.terrain,
                )),
            );
        }

        let progress = match self.phase {
            BuildPhase::LabelWater => (self.scan_index as f32 / n as f32) * 0.8,
            BuildPhase::InheritShore => 0.8 + (self.shore_index as f32 / n as f32) * 0.2,
            BuildPhase::Complete => 1.0,
        };
        (progress.min(0.999), None)
    }

    fn visit_water_tile(&mut self, t: u32) {
        let x = t % self.width;
        let y = t / self.width;
        let width = self.width;
        let height = self.height;
        let terrain = &self.terrain;
        let components = &mut self.components;
        let queue = &mut self.queue;
        let component_id = self.count;
        for_each_cardinal_neighbor(width, height, x, y, |nx, ny| {
            let ni = (ny * width + nx) as usize;
            if !terrain[ni].is_land() && components[ni] == 0 {
                components[ni] = component_id;
                queue.push_back(ni as u32);
            }
        });
    }

    fn inherit_shore(&mut self, idx: usize) {
        let tile = self.terrain[idx];
        if !tile.is_land() || !tile.is_shoreline() {
            return;
        }
        let x = (idx as u32) % self.width;
        let y = (idx as u32) / self.width;
        let mut best = 0;
        let width = self.width;
        let height = self.height;
        let terrain = &self.terrain;
        let components = &self.components;
        for_each_cardinal_neighbor(width, height, x, y, |nx, ny| {
            let ni = (ny * width + nx) as usize;
            if !terrain[ni].is_land() {
                let component = components[ni];
                if component > 0 && (best == 0 || component < best) {
                    best = component;
                }
            }
        });
        self.components[idx] = best;
    }
}

#[cfg(test)]
mod incremental_tests {
    use super::{WaterComponents, WaterComponentsBuilder};
    use crate::map::{GameMap, MapTile};

    fn sample_map() -> GameMap {
        let mut map = GameMap::new(11, 9);
        for (idx, tile) in map.terrain.iter_mut().enumerate() {
            if idx % 5 == 0 || idx / 11 == 4 {
                *tile = MapTile::from_byte(0);
            }
        }
        map
    }

    #[test]
    fn nearby_shores_are_bounded_and_sorted_by_distance_then_tile() {
        let mut map = GameMap::new(31, 27);
        for (idx, tile) in map.terrain.iter_mut().enumerate() {
            if idx / 31 % 4 == 0 || idx % 31 % 7 == 0 {
                *tile = MapTile::from_byte(0x20);
            }
        }
        map.compute_shorelines();
        let water = WaterComponents::compute(&map, |_| {});
        for source in [0, 30, 13 * 31 + 15, 26 * 31 + 30] {
            let component = water.component_of(source);
            for radius in [0, 1, 5, 150] {
                let (sx, sy) = (source % 31, source / 31);
                let mut expected: Vec<_> = water.shoreline_tiles[component as usize]
                    .iter()
                    .copied()
                    .filter(|tile| {
                        sx.abs_diff(tile % 31) <= radius && sy.abs_diff(tile / 31) <= radius
                    })
                    .collect();
                expected
                    .sort_by_key(|tile| (sx.abs_diff(tile % 31) + sy.abs_diff(tile / 31), *tile));
                for limit in [0, 1, 7, 192] {
                    assert_eq!(
                        water.nearby_shores(&map, component, source, radius, limit),
                        expected.iter().copied().take(limit).collect::<Vec<_>>(),
                        "source={source}, radius={radius}, limit={limit}"
                    );
                }
            }
        }
        assert!(water.nearby_shores(&map, u32::MAX, 0, 150, 192).is_empty());
        assert!(water.nearby_shores(&map, 1, u32::MAX, 150, 192).is_empty());
    }

    #[test]
    fn incremental_matches_one_shot_for_multiple_budgets() {
        let map = sample_map();
        let expected = WaterComponents::compute(&map, |_| {});
        for budget in [1, 2, 7, 31, 4096] {
            let mut builder = WaterComponentsBuilder::new(&map);
            let actual = loop {
                let (_, result) = builder.step(budget);
                if let Some(result) = result {
                    break result;
                }
            };
            assert_eq!(actual.components, expected.components, "budget={budget}");
            assert_eq!(actual.count, expected.count, "budget={budget}");
            assert_eq!(
                actual.shoreline_tiles, expected.shoreline_tiles,
                "budget={budget}"
            );
        }
    }

    #[test]
    fn diagonal_water_tiles_are_separate_bodies() {
        let mut map = GameMap::new(3, 3);
        map.terrain[0] = MapTile::from_byte(0);
        map.terrain[4] = MapTile::from_byte(0);

        let components = WaterComponents::compute(&map, |_| {});

        assert_eq!(components.count, 2);
        assert_ne!(components.component_of(0), components.component_of(4));
    }
}
