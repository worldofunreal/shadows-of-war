use bytemuck::{Pod, Zeroable};
use sow_core::map_bake::TerrainBake;

pub(crate) use sow_core::map_bake::{get_neighbors_8, playable_land, FRONTIER_WATER_NEIGHBOR};

/// The map stores player owners in 12 bits, so valid IDs are 0 through 4095.
pub const PLAYER_COLOR_SLOTS: usize = 4096;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct MapGlobals {
    pub camera_pos: [f32; 2],
    pub zoom: f32,
    pub time: f32,
    pub screen_size: [f32; 2],
    pub map_size: [f32; 2],
    pub border_thickness: f32,
    pub border_darkness: f32,
    pub shore_thickness: f32,
    pub shore_darkness: f32,
    /// Up to 4 personal newly allied territories: [ally_id, anchor_x, anchor_y, age].
    pub alliance_celebration_slots: [[f32; 4]; 4],
    /// Effective territory radius in world tiles per slot (negative = reduced motion).
    pub alliance_celebration_radii: [f32; 4],
    pub effect_shockwave: f32,
    pub effect_breathe: f32,
    pub effect_energy_flow: f32,
    pub my_player_id: f32,
    /// Device pixel ratio while placing a building, 0 otherwise.
    pub placement_scale: f32,
    pub territory_opacity: f32,
    pub blend_mode: f32,
    pub effect_heartbeat: f32,
    /// Personal alliance celebrations in use (0..=4; 0 = idle); bounds the per-pixel loop.
    pub alliance_count: f32,
    /// Monotonic 64 Hz tick (full u32). Drives GPU-side flash and fog-fade decay.
    pub flash_now_tick: f32,
    pub effect_golden_hour: f32,
    pub effect_holo_grid: f32,
    /// Player ID whose borders should flash red (0 = none).
    pub attack_flash_target: f32,
    /// Attack border flash progress: 1.0 → 0.0 ease-out.
    pub attack_flash_t: f32,
    /// Viewport alert vignette intensity: 0.0 → 1.0.
    pub alert_intensity: f32,
    pub fog_of_war: f32,
    /// Player ID highlighted by the active tutorial objective (0 = none).
    pub tutorial_target_player: f32,
    /// Conquest flash length in 64 Hz ticks; the fragment shader fades over it.
    pub flash_duration_ticks: f32,
    /// Align the following host array to WGSL's 16-byte `vec4` boundary.
    /// Now in conquest-ramp units (256 per sim tick) modulo 2^16.
    pub capture_now: f32,
    pub relief_water_time: f32,
    /// Viewport alert vignette color: [r, g, b, a].
    pub alert_color: [f32; 4],
    /// Entity requesting terms in the open tutorial dialog: [player_id, age_secs, 0, 0].
    pub dialog_border: [f32; 4],
    /// Active traitors' player ids, up to four: [id, id, id, id] (0 = empty).
    pub betrayal_owners: [f32; 4],
    /// Deployment: the local team's spawn zone in tiles `[x, y, w, h]` (w = 0: off).
    pub deploy_zone: [f32; 4],
    /// Deploy zone tint: sRGB team color and seconds for its motion (0 = still).
    pub deploy_zone_color: [f32; 4],
    /// Resolved home XY, wave radius in tiles, 1 + seed (zero disables the reveal).
    pub deploy_reveal: [f32; 4],
    /// Attack fire burn window in 64 Hz ticks ago: [start, end (negative while open), 1 + seed,
    /// heat]. Zero disables it. See docs/attack-vfx.md.
    pub attack_burn: [f32; 4],
    pub effect_vignette: f32,
    pub preview_effect: f32,
    pub preview_phase: f32,
    pub preview_time: f32,
    pub shader_params: [[f32; 4]; crate::shader_params::PARAM_CAPACITY],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PlayerColors {
    /// Four packed RGB-plus-mode entries per vector keep all 4096 IDs within a 16 KiB uniform.
    pub colors: [[u32; 4]; PLAYER_COLOR_SLOTS / 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PlayerSkinStyles {
    pub styles: [[f32; 4]; 256],
}

/// Owner texture bits 16..23 hold the support of a territory sample. The
/// existing eight-neighbor invalidation also covers this filter when owners change.
#[inline]
pub(crate) fn frontier_flags<F: Fn(u32) -> u16>(
    idx: u32,
    owner: u16,
    owner_at: F,
    terrain: &[u8],
    guide: u8,
    width: u32,
    height: u32,
) -> u32 {
    let x = idx % width;
    let y = idx / width;
    if x > 0 && x + 1 < width && y > 0 && y + 1 < height {
        let nw = idx - width - 1;
        let n = idx - width;
        let ne = idx - width + 1;
        let w = idx - 1;
        let e = idx + 1;
        let sw = idx + width - 1;
        let s = idx + width;
        let se = idx + width + 1;
        if owner_at(nw) == owner
            && owner_at(n) == owner
            && owner_at(ne) == owner
            && owner_at(w) == owner
            && owner_at(e) == owner
            && owner_at(sw) == owner
            && owner_at(s) == owner
            && owner_at(se) == owner
        {
            return 255 << 16;
        }
    }
    let neighbors = get_neighbors_8(idx, width, height);
    let mut matching = 0u8;
    let mut total = 4u32;
    let mut own = 4u32;
    let mut border = false;
    let mut rival = None;
    let mut junction = false;
    for (i, &n_idx) in neighbors.iter().enumerate() {
        if let Some(n) = n_idx {
            let adjacent_owner = owner_at(n);
            border |= adjacent_owner != owner;
            if playable_land(terrain[n as usize]) {
                let weight = if i < 4 { 2 } else { 1 };
                total += weight;
                if adjacent_owner == owner {
                    own += weight;
                    matching |= 1 << i;
                } else if let Some(other) = rival {
                    junction |= other != adjacent_owner;
                } else {
                    rival = Some(adjacent_owner);
                }
            }
        } else if owner != 0 {
            border = true;
        }
    }
    if !border {
        return 255 << 16;
    }

    // Preserve isolated territories, junctions and one-tile corridors. A
    // one-cell tooth on an otherwise straight front has no opposing contacts.
    let corridor = own <= 9
        && [0x03, 0x0c, 0x90, 0x60]
            .iter()
            .any(|&pair| matching & pair == pair);
    let protected = matching == 0 || corridor || junction;
    let minimum = if protected { 128 } else { 28 };
    let support = (255 * (2 * own).saturating_sub(total) / total).max(minimum);
    let guide = u32::from(guide & !FRONTIER_WATER_NEIGHBOR);
    let support = if protected {
        support
    } else {
        // A bank or crest attracts the contour by reducing the influence of
        // that sample. It still wins at its own center.
        support - support * guide / (127 * 4)
    };
    (support << 16) | (1 << 24)
}

/// Copy a tight, precomputed terrain bake into the row-aligned GPU upload buffer.
pub(crate) fn write_terrain_bake(
    bake: &TerrainBake,
    width: u32,
    height: u32,
    terrain_bytes_per_row: u32,
    terrain_slice: &mut [u8],
    material_rows: &mut [u8],
    material_stride: usize,
) {
    let (w, h) = (width as usize, height as usize);
    debug_assert_eq!(bake.rgba.len(), w * h * 4);
    debug_assert_eq!(bake.frontier_guide.len(), w * h);
    debug_assert_eq!(bake.material_height.len(), w.div_ceil(2) * h.div_ceil(2));
    terrain_slice.fill(0);
    material_rows.fill(0);
    for y in 0..h {
        let src = y * w * 4;
        let dst = y * terrain_bytes_per_row as usize;
        terrain_slice[dst..dst + w * 4].copy_from_slice(&bake.rgba[src..src + w * 4]);
    }
    let material_width = w.div_ceil(2);
    for y in 0..h.div_ceil(2) {
        let src = y * material_width;
        let dst = y * material_stride;
        material_rows[dst..dst + material_width]
            .copy_from_slice(&bake.material_height[src..src + material_width]);
    }
}

/// Packed gradient range: ±2 elevation steps per two tiles (times 0.1) over
/// 255 levels. Shaders decode with `v * 4 - 2`.
#[cfg(test)]
const GRADIENT_RANGE: f32 = 2.0;

/// Separable 3x3 clamped box sum in place. Running twice keeps sums in `u16` (`max <= 81 * 31`).
#[cfg(test)]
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

#[cfg(test)]
pub(crate) fn fill_terrain_buffer(
    terrain: &[u8],
    width: u32,
    height: u32,
    terrain_bytes_per_row: u32,
    terrain_slice: &mut [u8],
    material_rows: &mut [u8],
    material_stride: usize,
) -> Vec<u8> {
    // Slopes come from lightly smoothed elevations: the map's integer steps
    // would otherwise light as tile-sized blocks.
    let (w, h) = (width as usize, height as usize);
    let mut smooth81: Vec<u16> = terrain
        .iter()
        .map(|&t| {
            if t & 0x80 != 0 {
                u16::from(t & 0x1F)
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
            let dst = (y * terrain_bytes_per_row + x * 4) as usize;

            let terrain_byte = terrain[src];
            if terrain_byte & 0xa0 == 0x20 {
                terrain_slice[dst..dst + 4].copy_from_slice(&[terrain_byte, 128, 128, 127]);
                continue;
            }
            let (xi, yi) = (i64::from(x), i64::from(y));
            let east = at(xi + 1, yi);
            let west = at(xi - 1, yi);
            let north = at(xi, yi - 1);
            let south = at(xi, yi + 1);
            let packed_dx = pack((east - west) * 0.10);
            let packed_dy = pack((south - north) * 0.10);

            terrain_slice[dst..dst + 4].copy_from_slice(&[terrain_byte, packed_dx, packed_dy, 127]);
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
    fill_shore_distance(
        width as usize,
        height as usize,
        terrain_bytes_per_row as usize,
        terrain_slice,
    );
    // Bake one material sample per 2×2 block at load time. In mixed blocks,
    // only the playable land contributes to its material height.
    for (row, output) in material_rows.chunks_exact_mut(material_stride).enumerate() {
        let y = row * 2;
        for (col, dst) in output[..w.div_ceil(2)].iter_mut().enumerate() {
            let x = col * 2;
            let mut magnitude = 0u32;
            let mut count = 0u32;
            for sample_y in y..(y + 2).min(h) {
                for sample_x in x..(x + 2).min(w) {
                    let sample = terrain[sample_y * w + sample_x];
                    if playable_land(sample) {
                        magnitude += u32::from(sample & 0x1f);
                        count += 1;
                    }
                }
            }
            let scale = 30 * count.max(1);
            *dst = ((255 * magnitude + scale / 2) / scale) as u8;
        }
    }
    frontier_guide
}

#[cfg(test)]
mod tests {
    use super::*;
    use sow_core::map_bake::bake_terrain;

    #[test]
    fn baked_terrain_matches_the_previous_renderer_prep() {
        for (width, height) in [(1u32, 1u32), (7, 5), (16, 9)] {
            let terrain: Vec<u8> = (0..width * height)
                .map(|index| match index % 5 {
                    0 => 0,
                    1 => 0x20 | 31,
                    2 => 0x80 | ((index % 30) as u8),
                    3 => 0xc0 | ((index % 30) as u8),
                    _ => 0xa0 | ((index % 30) as u8),
                })
                .collect();
            let row_bytes = (width * 4 + 255) & !255;
            let material_width = width.div_ceil(2);
            let material_height = height.div_ceil(2);
            let material_stride = (material_width + 255) & !255;
            let mut old_terrain = vec![0; (row_bytes * height) as usize];
            let mut old_material = vec![0; (material_stride * material_height) as usize];
            let old_guide = fill_terrain_buffer(
                &terrain,
                width,
                height,
                row_bytes,
                &mut old_terrain,
                &mut old_material,
                material_stride as usize,
            );

            let bake = bake_terrain(width, height, &terrain);
            let mut new_terrain = vec![0; old_terrain.len()];
            let mut new_material = vec![0; old_material.len()];
            write_terrain_bake(
                &bake,
                width,
                height,
                row_bytes,
                &mut new_terrain,
                &mut new_material,
                material_stride as usize,
            );
            assert_eq!(new_terrain, old_terrain);
            assert_eq!(new_material, old_material);
            assert_eq!(bake.frontier_guide, old_guide);
        }
    }
}

#[cfg(test)]
fn fill_shore_distance(width: usize, height: usize, stride: usize, pixels: &mut [u8]) {
    // Two chamfer passes in eighths of a tile. Across a class change the shore
    // is halfway between the two texel centers. Only alpha carries this field.
    let neighbors = [(-1, 0, 8u8), (0, -1, 8), (-1, -1, 11), (1, -1, 11)];
    for step in [1isize, -1] {
        for row in 0..height {
            let y = if step > 0 { row } else { height - 1 - row };
            for col in 0..width {
                let x = if step > 0 { col } else { width - 1 - col };
                let pixel = y * stride + 4 * x;
                let land = pixels[pixel] & 128;
                let mut distance = pixels[pixel + 3];
                for (dx, dy, cost) in neighbors {
                    let nx = x.wrapping_add_signed(dx * step);
                    let ny = y.wrapping_add_signed(dy * step);
                    if nx >= width || ny >= height {
                        continue;
                    }
                    let neighbor = ny * stride + 4 * nx;
                    let candidate = if pixels[neighbor] & 128 != land {
                        cost.div_ceil(2)
                    } else {
                        pixels[neighbor + 3].saturating_add(cost)
                    };
                    distance = distance.min(candidate);
                }
                pixels[pixel + 3] = distance;
            }
        }
    }
    for row in pixels.chunks_exact_mut(stride) {
        for texel in row[..width * 4].chunks_exact_mut(4) {
            let d = texel[3];
            texel[3] = if texel[0] & 128 != 0 {
                128 + d
            } else {
                128 - d
            };
        }
    }
}
