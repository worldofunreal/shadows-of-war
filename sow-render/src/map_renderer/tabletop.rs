const TILE_STEP: u32 = 16;
pub const TABLETOP_Y_SCALE: f32 = 0.766_044_44; // cos(40°)
const HEIGHT_SCALE: f32 = 0.642_787_64; // sin(40°)
// Keep projected Y increasing even on a triangle that rises by the full height cap.
const MAX_HEIGHT_PER_STEP: f32 = 0.98;
/// Cast-shadow slope for a low 15° sun, so crests can shade past one mesh cell.
const CAST_SHADOW_SUN_TAN: f32 = 0.267_949_2;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, blade_macros::Vertex)]
pub(super) struct TabletopVertex {
    pub world: [f32; 2],
    pub board_y: f32,
    pub relief_factors: u32,
}

/// The static triangles and CPU picking use the same grid and diagonal.
pub struct Tabletop {
    cells_x: usize,
    cells_y: usize,
    step_x: f32,
    step_y: f32,
    heights: Vec<f32>,
    relief_factors: Vec<[u8; 4]>,
}

impl Tabletop {
    pub(super) fn new(width: u32, height: u32, terrain: &[u8], lower_midlands: bool) -> Self {
        let cells_x = width.div_ceil(TILE_STEP) as usize;
        let cells_y = height.div_ceil(TILE_STEP) as usize;
        let step_x = width as f32 / cells_x as f32;
        let step_y = height as f32 / cells_y as f32;
        let dx = (step_x * 0.25) as usize;
        let dy = (step_y * 0.25) as usize;
        let stride = cells_x + 1;
        let mut heights = vec![0.0; stride * (cells_y + 1)];
        let max_height = step_y * MAX_HEIGHT_PER_STEP;
        let height_at = |x: usize, y: usize| {
            let tile = terrain[y * width as usize + x];
            if tile & 128 != 0 && tile & 31 != 31 {
                f32::from(tile & 31) / 30.0
            } else {
                0.0
            }
        };
        for y in 1..cells_y {
            for x in 1..cells_x {
                let col = (x as f32 * step_x) as usize;
                let row = (y as f32 * step_y) as usize;
                let center = height_at(col, row);
                let neighbors = height_at(col.saturating_sub(dx), row)
                    + height_at((col + dx).min(width as usize - 1), row)
                    + height_at(col, row.saturating_sub(dy))
                    + height_at(col, (row + dy).min(height as usize - 1));
                let height = center * 0.5 + neighbors * 0.125;
                let height = if lower_midlands {
                    // Preserve sea level and the picking cap. Half elevation keeps 70%, peaks 95%.
                    height * (0.45 + 0.50 * height)
                } else {
                    height
                };
                heights[y * stride + x] = height * max_height;
            }
        }

        // Flatten a cell as soon as any of the tiles it covers are water or void.
        // Open water and the outer map edge usually take no further tile scans.
        for cy in 0..cells_y {
            let top = (cy as f32 * step_y) as usize;
            let bottom = (((cy + 1) as f32 * step_y).ceil() as usize).min(height as usize);
            for cx in 0..cells_x {
                let i = cy * stride + cx;
                if heights[i] == 0.0
                    && heights[i + 1] == 0.0
                    && heights[i + stride] == 0.0
                    && heights[i + stride + 1] == 0.0
                {
                    continue;
                }
                let left = (cx as f32 * step_x) as usize;
                let right = (((cx + 1) as f32 * step_x).ceil() as usize).min(width as usize);
                let touches_water_or_void = (top..bottom).any(|row| {
                    let offset = row * width as usize;
                    terrain[offset + left..offset + right]
                        .iter()
                        .any(|tile| tile & 128 == 0 || tile & 31 == 31)
                });
                if touches_water_or_void {
                    heights[i..i + 2].fill(0.0);
                    heights[i + stride..i + stride + 2].fill(0.0);
                }
            }
        }
        let relief_factors = bake_relief_factors(&heights, cells_x, cells_y, step_x, step_y);
        Self {
            cells_x,
            cells_y,
            step_x,
            step_y,
            heights,
            relief_factors,
        }
    }

    /// Per-vertex (signed slope, ambient occlusion, cast shadow, elevation).
    pub(super) fn relief_lighting_grid(&self) -> (&[[u8; 4]], u32, u32) {
        (
            &self.relief_factors,
            (self.cells_x + 1) as u32,
            (self.cells_y + 1) as u32,
        )
    }

    pub(super) fn mesh(&self) -> (Vec<TabletopVertex>, Vec<u32>) {
        const FLAT_NEUTRAL: [u8; 4] = [128, 0, 0, 0];
        let stride = self.cells_x + 1;
        let mut vertices = Vec::with_capacity(self.heights.len());
        let mut indices = Vec::with_capacity(self.cells_x * self.cells_y * 6);
        for y in 0..=self.cells_y {
            for x in 0..stride {
                let i = y * stride + x;
                let world = [x as f32 * self.step_x, y as f32 * self.step_y];
                let h = self.heights[i];
                vertices.push(TabletopVertex {
                    world,
                    board_y: world[1] * TABLETOP_Y_SCALE - h * HEIGHT_SCALE,
                    relief_factors: u32::from_le_bytes(self.relief_factors[i]),
                });
            }
        }
        let is_flat_cell = |cx: usize, cy: usize| {
            let i = cy * stride + cx;
            let corners = [i, i + 1, i + stride, i + stride + 1];
            corners
                .into_iter()
                .all(|idx| self.heights[idx] == 0.0 && self.relief_factors[idx] == FLAT_NEUTRAL)
        };
        let mut merged = vec![false; self.cells_x * self.cells_y];
        for cy in 0..self.cells_y {
            let mut cx = 0;
            while cx < self.cells_x {
                let cell_idx = cy * self.cells_x + cx;
                if merged[cell_idx] {
                    cx += 1;
                    continue;
                }
                if !is_flat_cell(cx, cy) {
                    merged[cell_idx] = true;
                    let a = (cy * stride + cx) as u32;
                    let c = a + stride as u32;
                    indices.extend_from_slice(&[a, a + 1, c + 1, a, c + 1, c]);
                    cx += 1;
                    continue;
                }
                let mut end_cx = cx + 1;
                while end_cx < self.cells_x
                    && !merged[cy * self.cells_x + end_cx]
                    && is_flat_cell(end_cx, cy)
                {
                    end_cx += 1;
                }
                let mut end_cy = cy + 1;
                while end_cy < self.cells_y {
                    let row_ok = (cx..end_cx).all(|x| {
                        !merged[end_cy * self.cells_x + x] && is_flat_cell(x, end_cy)
                    });
                    if !row_ok {
                        break;
                    }
                    end_cy += 1;
                }
                for ry in cy..end_cy {
                    merged[ry * self.cells_x + cx..ry * self.cells_x + end_cx].fill(true);
                }
                let tl = (cy * stride + cx) as u32;
                let tr = (cy * stride + end_cx) as u32;
                let bl = (end_cy * stride + cx) as u32;
                let br = (end_cy * stride + end_cx) as u32;
                indices.extend_from_slice(&[tl, tr, br, tl, br, bl]);
                cx = end_cx;
            }
        }
        (vertices, indices)
    }

    /// Terrain height under a world point, in the units `project_at_height` lifts by.
    pub fn ground_height(&self, [x, y]: [f32; 2]) -> f32 {
        let gx = (x / self.step_x).clamp(0.0, self.cells_x as f32);
        let gy = (y / self.step_y).clamp(0.0, self.cells_y as f32);
        let cx = (gx as usize).min(self.cells_x - 1);
        let cy = (gy as usize).min(self.cells_y - 1);
        let fx = gx - cx as f32;
        let fy = gy - cy as f32;
        let stride = self.cells_x + 1;
        let i = cy * stride + cx;
        let a = self.heights[i];
        let d = self.heights[i + stride + 1];
        if fx >= fy {
            a * (1.0 - fx) + self.heights[i + 1] * (fx - fy) + d * fy
        } else {
            a * (1.0 - fy) + self.heights[i + stride] * (fy - fx) + d * fx
        }
    }

    /// A world point drawn at an explicit height. Airborne things pass their own height so
    /// the relief under their path never makes them bob.
    pub fn project_at_height(&self, [x, y]: [f32; 2], height: f32) -> [f32; 2] {
        [x, y * TABLETOP_Y_SCALE - height * HEIGHT_SCALE]
    }

    pub fn project(&self, point: [f32; 2]) -> [f32; 2] {
        self.project_at_height(point, self.ground_height(point))
    }

    /// Bilinear sample of the baked relief factors at a world point, decoded to
    /// (signed slope, occlusion, cast shadow, elevation) in the same units the
    /// relief shader uses. Lets CPU-drawn ground props match the road's light
    /// without a per-fragment terrain fetch.
    pub fn relief_factors_at(&self, [x, y]: [f32; 2]) -> [f32; 4] {
        let gx = (x / self.step_x).clamp(0.0, self.cells_x as f32);
        let gy = (y / self.step_y).clamp(0.0, self.cells_y as f32);
        let x0 = (gx as usize).min(self.cells_x - 1);
        let y0 = (gy as usize).min(self.cells_y - 1);
        let x1 = (x0 + 1).min(self.cells_x);
        let y1 = (y0 + 1).min(self.cells_y);
        let fx = gx - x0 as f32;
        let fy = gy - y0 as f32;
        let stride = self.cells_x + 1;
        let c00 = self.relief_factors[y0 * stride + x0];
        let c10 = self.relief_factors[y0 * stride + x1];
        let c01 = self.relief_factors[y1 * stride + x0];
        let c11 = self.relief_factors[y1 * stride + x1];
        let mut out = [0.0; 4];
        for k in 0..4 {
            let top = f32::from(c00[k]) * (1.0 - fx) + f32::from(c10[k]) * fx;
            let bot = f32::from(c01[k]) * (1.0 - fx) + f32::from(c11[k]) * fx;
            out[k] = top * (1.0 - fy) + bot * fy;
        }
        [
            (out[0] - 128.0) / 127.0,
            out[1] / 255.0,
            out[2] / 255.0,
            out[3] / 255.0,
        ]
    }

    pub fn unproject(&self, [x, board_y]: [f32; 2]) -> [f32; 2] {
        // The maximum rise projects to less than one row, and projected Y
        // increases along every triangle. Keep picking on the visible surface.
        let flat = board_y / TABLETOP_Y_SCALE;
        let max_y = self.step_y * self.cells_y as f32;
        if flat <= 0.0 || flat >= max_y {
            return [x, flat];
        }
        let mut lo = flat;
        let mut hi = (flat + self.max_y_offset() / TABLETOP_Y_SCALE).min(max_y);
        for _ in 0..24 {
            let y = (lo + hi) * 0.5;
            if self.project([x, y])[1] < board_y {
                lo = y;
            } else {
                hi = y;
            }
        }
        [x, (lo + hi) * 0.5]
    }

    fn max_y_offset(&self) -> f32 {
        self.step_y * MAX_HEIGHT_PER_STEP * HEIGHT_SCALE
    }

    pub fn project_y_bounds(&self, [top, bottom]: [f32; 2]) -> [f32; 2] {
        [
            top * TABLETOP_Y_SCALE - self.max_y_offset(),
            bottom * TABLETOP_Y_SCALE,
        ]
    }

    pub fn unproject_y_bounds(&self, [top, bottom]: [f32; 2]) -> [f32; 2] {
        [
            top / TABLETOP_Y_SCALE,
            (bottom + self.max_y_offset()) / TABLETOP_Y_SCALE,
        ]
    }
}

// Sun from the north-west: walk each diagonal toward the light and
// keep the highest ray a ridge casts, dropping with the light's slope.
fn bake_relief_factors(
    heights: &[f32],
    cells_x: usize,
    cells_y: usize,
    step_x: f32,
    step_y: f32,
) -> Vec<[u8; 4]> {
    let stride = cells_x + 1;
    let diagonal = step_x.hypot(step_y);
    let max_height = step_y * MAX_HEIGHT_PER_STEP;
    let shadow_drop = diagonal * CAST_SHADOW_SUN_TAN;
    let mut horizon = vec![0.0f32; heights.len()];
    let mut factors = vec![[0; 4]; heights.len()];
    for y in 0..=cells_y {
        for x in 0..stride {
            let i = y * stride + x;
            let h = heights[i];
            let north = y.saturating_sub(1) * stride;
            let south = (y + 1).min(cells_y) * stride;
            let west = x.saturating_sub(1);
            let east = (x + 1).min(cells_x);
            let upwind = heights[north + west];
            let downwind = heights[south + east];
            let slope_toward_light = (downwind - upwind) / diagonal;
            // Higher ground on opposing sides blocks ambient light in valleys,
            // while a straight slope or open plain keeps its ambient light.
            let row = y * stride;
            let across_x = (heights[row + west].min(heights[row + east]) - h) / step_x;
            let across_y = (heights[north + x].min(heights[south + x]) - h) / step_y;
            let across_nw = (upwind.min(downwind) - h) / diagonal;
            let across_ne = (heights[north + east].min(heights[south + west]) - h) / diagonal;
            let occlusion =
                (2.5 * across_x.max(across_y).max(across_nw).max(across_ne)).clamp(0.0, 1.0);
            let ray = if x > 0 && y > 0 {
                horizon[i - stride - 1] - shadow_drop
            } else {
                0.0
            };
            horizon[i] = h.max(ray);
            let shadow = ((ray - h) / (step_y * 0.25)).clamp(0.0, 1.0);
            factors[i] = [
                (128.0 + 127.0 * slope_toward_light.clamp(-1.0, 1.0)).round() as u8,
                (occlusion * 255.0).round() as u8,
                (shadow * 255.0).round() as u8,
                (h / max_height * 255.0).round() as u8,
            ];
        }
    }
    factors
}
