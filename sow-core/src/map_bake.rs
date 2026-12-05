//! Device-independent, deterministic data derived from a map's terrain.

use crate::map::MapTile;
use crate::water_components::WaterComponents;

pub const FRONTIER_WATER_NEIGHBOR: u8 = 0x80;
const GRADIENT_RANGE: f32 = 2.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerrainBake {
    /// Terrain byte, packed X normal, packed Y normal, signed shore distance.
    pub rgba: Vec<u8>,
    /// One material-height byte per 2×2 terrain block.
    pub material_height: Vec<u8>,
    /// Bank/crest guide and the water-neighbor flag, one byte per tile.
    pub frontier_guide: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapBake {
    pub terrain: TerrainBake,
    pub water: WaterComponents,
}

impl MapBake {
    pub fn compute(width: u32, height: u32, terrain: &[u8]) -> Self {
        assert_eq!(terrain.len(), width as usize * height as usize);
        let terrain_bake = bake_terrain(width, height, terrain);
        let tiles: Vec<_> = terrain.iter().copied().map(MapTile::from_byte).collect();
        let water = WaterComponents::compute_from_terrain(width, height, &tiles);
        Self {
            terrain: terrain_bake,
            water,
        }
    }
}

pub fn bake_terrain(width: u32, height: u32, terrain: &[u8]) -> TerrainBake {
    let (w, h) = (width as usize, height as usize);
    assert_eq!(terrain.len(), w * h);
    let mut rgba = vec![0; terrain.len() * 4];
    let mut smooth81: Vec<u16> = terrain
        .iter()
        .map(|&t| {
            if t & 0x80 != 0 {
                u16::from(t & 0x1f)
            } else {
                0
            }
        })
        .collect();
    let mut row_scratch = vec![0u16; w];
    let mut prev_row = vec![0u16; w];
    let mut curr_row = vec![0u16; w];
    box_sum3_u16_in_place(
        &mut smooth81,
        w,
        h,
        &mut row_scratch,
        &mut prev_row,
        &mut curr_row,
    );
    box_sum3_u16_in_place(
        &mut smooth81,
        w,
        h,
        &mut row_scratch,
        &mut prev_row,
        &mut curr_row,
    );
    let at = |x: i64, y: i64| {
        if x < 0 || y < 0 || x >= w as i64 || y >= h as i64 {
            0.0
        } else {
            f32::from(smooth81[y as usize * w + x as usize]) * (1.0 / 81.0)
        }
    };
    let pack = |d: f32| {
        ((d / GRADIENT_RANGE * 0.5 + 0.5) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    let mut frontier_guide = vec![0; terrain.len()];
    for y in 0..height {
        for x in 0..width {
            let src = (y * width + x) as usize;
            let dst = src * 4;
            let terrain_byte = terrain[src];
            if terrain_byte & 0xa0 == 0x20 {
                rgba[dst..dst + 4].copy_from_slice(&[terrain_byte, 128, 128, 127]);
                continue;
            }
            let (xi, yi) = (i64::from(x), i64::from(y));
            let east = at(xi + 1, yi);
            let west = at(xi - 1, yi);
            let north = at(xi, yi - 1);
            let south = at(xi, yi + 1);
            rgba[dst..dst + 4].copy_from_slice(&[
                terrain_byte,
                pack((east - west) * 0.10),
                pack((south - north) * 0.10),
                127,
            ]);
            if terrain_byte & 0x80 != 0 {
                let neighbors = get_neighbors_8(src as u32, width, height);
                let water_neighbor = neighbors
                    .iter()
                    .any(|n| n.is_none_or(|n| terrain[n as usize] & 0x80 == 0));
                let bank = neighbors[..4]
                    .iter()
                    .flatten()
                    .any(|&n| terrain[n as usize] & 0x80 == 0);
                let land_pair = |a: usize, b: usize| {
                    [neighbors[a], neighbors[b]]
                        .into_iter()
                        .all(|n| n.is_some_and(|n| playable_land(terrain[n as usize])))
                };
                let center = f32::from(smooth81[src]) * (1.0 / 81.0);
                let ridge_x = if land_pair(0, 1) {
                    center - east.max(west)
                } else {
                    0.0
                };
                let ridge_y = if land_pair(2, 3) {
                    center - north.max(south)
                } else {
                    0.0
                };
                let ridge = (ridge_x.max(ridge_y) * 0.6).clamp(0.0, 1.0);
                let guide = if bank { 1.0 } else { ridge };
                frontier_guide[src] = (guide * 127.0).round() as u8;
                if water_neighbor {
                    frontier_guide[src] |= FRONTIER_WATER_NEIGHBOR;
                }
            }
        }
    }

    fill_shore_distance(w, h, &mut rgba);
    let material_width = w.div_ceil(2);
    let material_height = h.div_ceil(2);
    let mut material = vec![0; material_width * material_height];
    for y in 0..material_height {
        for x in 0..material_width {
            let mut magnitude = 0u32;
            let mut count = 0u32;
            for sample_y in y * 2..(y * 2 + 2).min(h) {
                for sample_x in x * 2..(x * 2 + 2).min(w) {
                    let sample = terrain[sample_y * w + sample_x];
                    if playable_land(sample) {
                        magnitude += u32::from(sample & 0x1f);
                        count += 1;
                    }
                }
            }
            let scale = 30 * count.max(1);
            material[y * material_width + x] = ((255 * magnitude + scale / 2) / scale) as u8;
        }
    }
    TerrainBake {
        rgba,
        material_height: material,
        frontier_guide,
    }
}

pub fn get_neighbors_8(idx: u32, width: u32, height: u32) -> [Option<u32>; 8] {
    let x = idx % width;
    let y = idx / width;
    let deltas = [
        (1, 0),
        (-1, 0),
        (0, -1),
        (0, 1),
        (1, -1),
        (-1, -1),
        (1, 1),
        (-1, 1),
    ];
    let mut neighbors = [None; 8];
    for (i, &(dx, dy)) in deltas.iter().enumerate() {
        let nx = x as i32 + dx;
        let ny = y as i32 + dy;
        if nx >= 0 && nx < width as i32 && ny >= 0 && ny < height as i32 {
            neighbors[i] = Some((ny as u32) * width + nx as u32);
        }
    }
    neighbors
}

#[inline]
pub fn playable_land(tile: u8) -> bool {
    tile & 0x80 != 0 && tile & 0x1f != 31
}

fn box_sum3_u16_in_place<'a>(
    buf: &mut [u16],
    w: usize,
    h: usize,
    row_scratch: &mut [u16],
    mut prev_row: &'a mut [u16],
    mut curr_row: &'a mut [u16],
) {
    if w == 0 || h == 0 {
        return;
    }
    for y in 0..h {
        let row = &mut buf[y * w..(y + 1) * w];
        row_scratch.copy_from_slice(row);
        for (x, dst) in row.iter_mut().enumerate() {
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(w - 1);
            *dst = row_scratch[x0] + row_scratch[x] + row_scratch[x1];
        }
    }
    prev_row.copy_from_slice(&buf[..w]);
    curr_row.copy_from_slice(&buf[..w]);
    for y in 0..h {
        let row_start = y * w;
        if y + 1 < h {
            let next_start = (y + 1) * w;
            for x in 0..w {
                let next_val = buf[next_start + x];
                buf[row_start + x] = prev_row[x] + curr_row[x] + next_val;
            }
            std::mem::swap(&mut prev_row, &mut curr_row);
            curr_row.copy_from_slice(&buf[next_start..next_start + w]);
        } else {
            for x in 0..w {
                buf[row_start + x] = prev_row[x] + curr_row[x] + curr_row[x];
            }
        }
    }
}

fn fill_shore_distance(width: usize, height: usize, rgba: &mut [u8]) {
    if width == 0 || height == 0 {
        return;
    }
    let neighbors = [(-1, 0, 8u8), (0, -1, 8), (-1, -1, 11), (1, -1, 11)];
    for step in [1isize, -1] {
        for row in 0..height {
            let y = if step > 0 { row } else { height - 1 - row };
            for col in 0..width {
                let x = if step > 0 { col } else { width - 1 - col };
                let pixel = (y * width + x) * 4;
                let land = rgba[pixel] & 128;
                let mut distance = rgba[pixel + 3];
                for (dx, dy, cost) in neighbors {
                    let nx = x.wrapping_add_signed(dx * step);
                    let ny = y.wrapping_add_signed(dy * step);
                    if nx >= width || ny >= height {
                        continue;
                    }
                    let neighbor = (ny * width + nx) * 4;
                    let candidate = if rgba[neighbor] & 128 != land {
                        cost.div_ceil(2)
                    } else {
                        rgba[neighbor + 3].saturating_add(cost)
                    };
                    distance = distance.min(candidate);
                }
                rgba[pixel + 3] = distance;
            }
        }
    }
    for texel in rgba.chunks_exact_mut(4) {
        let d = texel[3];
        texel[3] = if texel[0] & 128 != 0 {
            128 + d
        } else {
            128 - d
        };
    }
}
