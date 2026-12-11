use blade_graphics as gpu;
use std::sync::OnceLock;

const SIZE: u32 = 256;
const MIPS: u32 = SIZE.ilog2() + 1;
const MATERIALS: [&str; 4] = ["grass", "earth", "rock", "forest_floor"];

/// Repeating, palette-neutral albedo and normals shared by all maps.
pub(super) struct SurfaceDetail {
    pub enabled: bool,
    textures: [gpu::Texture; 4],
    pub views: [gpu::TextureView; 4],
    pub sampler: gpu::Sampler,
    buffer: gpu::Buffer,
}

impl SurfaceDetail {
    pub fn new(context: &gpu::Context, enabled: bool) -> Self {
        let (size, mips, buffer) = if enabled {
            static BAKED: OnceLock<Vec<u8>> = OnceLock::new();
            let baked = BAKED.get_or_init(bake);
            let buffer = context.create_buffer(gpu::BufferDesc {
                name: "surface_detail_upload",
                size: baked.len() as u64,
                memory: gpu::Memory::Upload,
            });
            // Blade's upload buffer is host-mapped for its full size.
            unsafe { std::ptr::copy_nonoverlapping(baked.as_ptr(), buffer.data(), baked.len()) };
            context.sync_buffer(buffer, 0, buffer.size());
            (SIZE, MIPS, buffer)
        } else {
            let pitch = row_pitch(1) as usize;
            let buffer = context.create_buffer(gpu::BufferDesc {
                name: "surface_detail_upload",
                size: pitch as u64,
                memory: gpu::Memory::Upload,
            });
            unsafe {
                std::ptr::write_bytes(buffer.data(), 0, pitch);
                std::ptr::copy_nonoverlapping([128u8, 128, 128, 255].as_ptr(), buffer.data(), 4);
            }
            context.sync_buffer(buffer, 0, buffer.size());
            (1, 1, buffer)
        };
        let textures = MATERIALS.map(|name| {
            context.create_texture(gpu::TextureDesc {
                name,
                format: gpu::TextureFormat::Rgba8Unorm,
                size: extent(size),
                dimension: gpu::TextureDimension::D2,
                array_layer_count: 1,
                mip_level_count: mips,
                sample_count: 1,
                usage: gpu::TextureUsage::COPY | gpu::TextureUsage::RESOURCE,
                external: None,
            })
        });
        let views = textures.map(|texture| {
            context.create_texture_view(
                texture,
                gpu::TextureViewDesc {
                    name: "surface_detail_view",
                    format: gpu::TextureFormat::Rgba8Unorm,
                    dimension: gpu::ViewDimension::D2,
                    subresources: &gpu::TextureSubresources::default(),
                },
            )
        });
        let sampler = context.create_sampler(gpu::SamplerDesc {
            name: "surface_detail_repeat",
            address_modes: [gpu::AddressMode::Repeat; 3],
            min_filter: gpu::FilterMode::Linear,
            mag_filter: gpu::FilterMode::Linear,
            mipmap_filter: gpu::FilterMode::Linear,
            lod_max_clamp: Some((mips - 1) as f32),
            ..Default::default()
        });
        Self {
            enabled,
            textures,
            views,
            sampler,
            buffer,
        }
    }

    pub fn upload(&self, encoder: &mut gpu::CommandEncoder) {
        let mut transfer = encoder.transfer("surface_detail_upload");
        if !self.enabled {
            let pitch = row_pitch(1);
            for texture in self.textures {
                transfer.copy_buffer_to_texture(
                    self.buffer.at(0),
                    pitch,
                    gpu::TexturePiece {
                        mip_level: 0,
                        ..texture.into()
                    },
                    extent(1),
                );
            }
            return;
        }
        let mut offset = 0;
        for texture in self.textures {
            for mip_level in 0..MIPS {
                let size = SIZE >> mip_level;
                let pitch = row_pitch(size);
                transfer.copy_buffer_to_texture(
                    self.buffer.at(offset),
                    pitch,
                    gpu::TexturePiece {
                        mip_level,
                        ..texture.into()
                    },
                    extent(size),
                );
                offset += u64::from(size * pitch);
            }
        }
    }

    pub fn destroy(&self, context: &gpu::Context) {
        for (view, texture) in self.views.into_iter().zip(self.textures) {
            context.destroy_texture_view(view);
            context.destroy_texture(texture);
        }
        context.destroy_sampler(self.sampler);
        context.destroy_buffer(self.buffer);
    }
}

fn extent(size: u32) -> gpu::Extent {
    gpu::Extent {
        width: size,
        height: size,
        depth: 1,
    }
}

fn row_pitch(size: u32) -> u32 {
    (size * 4).next_multiple_of(256)
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut bits =
        (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ seed;
    bits ^= bits >> 16;
    bits = bits.wrapping_mul(0x7feb_352d);
    bits ^= bits >> 15;
    bits = bits.wrapping_mul(0x846c_a68b);
    ((bits ^ (bits >> 16)) >> 8) as f32 / 16_777_216.0
}

fn noise([x, y]: [f32; 2], cells: i32, seed: u32) -> f32 {
    let x = x * cells as f32;
    let y = y * cells as f32;
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let smooth = |v: f32| v * v * (3.0 - 2.0 * v);
    let (u, v) = (smooth(x - ix as f32), smooth(y - iy as f32));
    let at = |dx: i32, dy: i32| {
        hash(
            (ix + dx).rem_euclid(cells),
            (iy + dy).rem_euclid(cells),
            seed,
        )
    };
    let mix = |a, b, t| a + (b - a) * t;
    mix(mix(at(0, 0), at(1, 0), u), mix(at(0, 1), at(1, 1), u), v)
}

fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn organic_field(uv: [f32; 2], seed: u32) -> f32 {
    let warp_x = noise(uv, 4, seed + 1) - 0.5;
    let warp_y = noise([uv[1] + 0.19, uv[0] - 0.31], 5, seed + 2) - 0.5;
    let warped = [uv[0] + warp_x * 0.075, uv[1] + warp_y * 0.075];
    0.55 * noise(warped, 5, seed + 11)
        + 0.30 * noise(warped, 11, seed + 13)
        + 0.15 * noise(warped, 23, seed + 17)
}

fn leaf_litter(uv: [f32; 2]) -> (f32, f32) {
    const CELLS: i32 = 14;
    let warp_x = noise(uv, 4, 431) - 0.5;
    let warp_y = noise([uv[1] + 0.19, uv[0] - 0.31], 5, 433) - 0.5;
    let px = (uv[0] + warp_x * 0.045) * CELLS as f32;
    let py = (uv[1] + warp_y * 0.045) * CELLS as f32;
    let (ix, iy) = (px.floor(), py.floor());
    let (gx, gy) = ((ix as i32).rem_euclid(CELLS), (iy as i32).rem_euclid(CELLS));
    let jitter = |seed| hash(gx, gy, seed);
    let (x, y) = (
        px - ix - (0.24 + 0.52 * jitter(445)),
        py - iy - (0.24 + 0.52 * jitter(447)),
    );
    let angle = (jitter(439) - 0.5) * 3.0;
    let (sin, cos) = angle.sin_cos();
    let (x, y) = (cos * x - sin * y, sin * x + cos * y);
    let length = 0.22 + 0.12 * jitter(443);
    let width = 0.045 + 0.025 * jitter(449);
    let ellipse = (1.0 - ((x / width).powi(2) + (y / length).powi(2)).sqrt()).max(0.0);
    let density = organic_field(uv, 457);
    let active = if jitter(461) < 0.48 + 0.42 * density {
        1.0
    } else {
        0.0
    };
    let leaf = ellipse * active;
    let vein = (1.0 - smoothstep(0.0, width * 0.20, x.abs()))
        * (1.0 - smoothstep(length * 0.45, length, y.abs()))
        * leaf;
    let grain = noise(uv, 37, 467) - 0.5;
    (
        0.34 * leaf - 0.10 * vein + 0.14 * (density - 0.5) + 0.08 * grain,
        0.36 * leaf + 0.12 * vein + 0.30 * (density - 0.5) + 0.10 * grain,
    )
}

fn surface(material: usize, uv: [f32; 2]) -> (f32, f32) {
    let [x, y] = uv;
    let broad = noise(uv, 6, 31);
    let warped = [
        x + 0.12 * (broad - 0.5),
        y + 0.12 * (noise(uv, 7, 47) - 0.5),
    ];
    let grain = noise(warped, 91, 71) - 0.5;
    let clumps = noise(warped, 15, 91) - 0.5;
    match material {
        0 => {
            // Bake short tufts in two directions with bare gaps between clusters.
            let along = noise([warped[0] + warped[1], warped[1]], 48, 119) - 0.5;
            let across = noise([warped[0], warped[1] - warped[0]], 39, 121) - 0.5;
            let cover = (0.52 + 1.3 * clumps).clamp(0.06, 1.0);
            let tufts = (along + (across - along) * broad) * cover;
            (
                0.22 * clumps + 0.65 * tufts + 0.16 * grain,
                0.29 * clumps + 0.64 * tufts + 0.16 * grain,
            )
        }
        1 => {
            // Layered soil and branching cracks replace the repeated pebble dots.
            let field = organic_field(warped, 151);
            let fine = noise(warped, 37, 157) - 0.5;
            let distance = (field - 0.49).abs();
            let crack = 1.0 - smoothstep(0.018, 0.072, distance);
            let lip = 1.0 - smoothstep(0.065, 0.19, distance);
            (
                0.42 * (field - 0.5) + 0.12 * fine + 0.08 * lip - 0.20 * crack,
                0.46 * (field - 0.5) + 0.17 * fine + 0.10 * lip - 0.25 * crack,
            )
        }
        3 => leaf_litter(warped),
        _ => {
            let strata = (x + 6.0 * y + 0.9 * broad + 0.2 * clumps).rem_euclid(1.0);
            let split = strata.min(1.0 - strata);
            let fissure = (1.0 - split / (0.09 + 0.07 * broad)).max(0.0);
            let ledge = (strata * std::f32::consts::TAU).sin();
            (
                0.22 * ledge - 0.39 * fissure + 0.19 * clumps + 0.13 * grain,
                0.24 * ledge - 0.52 * fissure + 0.17 * clumps + 0.21 * grain + 0.04,
            )
        }
    }
}

// The spare alpha channels carry baked close-up patterns for grass, soil and canopy.
fn close_surface(material: usize, [u, v]: [f32; 2]) -> f32 {
    if material == 1 {
        let field = organic_field([u, v], 281);
        let fine = noise([u, v], 31, 293) - 0.5;
        let distance = (field - 0.49).abs();
        let crack = 1.0 - smoothstep(0.015, 0.060, distance);
        let lip = 1.0 - smoothstep(0.055, 0.16, distance);
        return 0.46 * (field - 0.5) + 0.12 * fine + 0.14 * lip - 0.32 * crack;
    }
    if material == 2 {
        // Broad, warped canopy masses with smaller mottled leaf clusters; no round crowns.
        let mass = organic_field([u, v], 311);
        let leaves = organic_field([u + 0.17, v - 0.29], 367);
        let detail = noise([u, v], 37, 401) - 0.5;
        let canopy = smoothstep(0.41, 0.60, mass);
        let rim = 1.0 - smoothstep(0.012, 0.085, (mass - 0.41).abs());
        return 0.36 * canopy + 0.22 * (leaves - 0.5) * canopy + 0.12 * detail * canopy
            - 0.10 * rim;
    }
    if material == 3 {
        let field = organic_field([u, v], 521);
        let grain = organic_field([u + 0.13, v - 0.27], 523);
        let moss = smoothstep(0.39, 0.60, field);
        let rim = 1.0 - smoothstep(0.015, 0.10, (field - 0.39).abs());
        let pores = noise([u, v], 35, 541) - 0.5;
        return 0.42 * moss + 0.25 * (grain - 0.5) * moss + 0.10 * pores - 0.14 * rim;
    }

    const GRASS_CELLS: i32 = 14;
    let warp_x = noise([u, v], 4, 239) - 0.5;
    let warp_y = noise([v + 0.19, u - 0.31], 5, 241) - 0.5;
    let px = (u + warp_x * 0.045) * GRASS_CELLS as f32;
    let py = (v + warp_y * 0.045) * GRASS_CELLS as f32;
    let (ix, iy) = (px.floor(), py.floor());
    let gx = (ix as i32).rem_euclid(GRASS_CELLS);
    let gy = (iy as i32).rem_euclid(GRASS_CELLS);
    let jitter = |seed| hash(gx, gy, seed);
    let x = px - ix - (0.41 + 0.18 * jitter(211));
    let y = py - iy - (0.41 + 0.18 * jitter(223));
    let disk = |dx: f32, dy: f32, radius: f32| {
        (1.0 - (dx * dx + dy * dy) / (radius * radius)).max(0.0)
    };
    let size = jitter(229);
    let cover = organic_field([u, v], 239);
    if size > 0.20 + 0.68 * cover {
        return 0.0;
    }
    // Each clump is a handful of curved blades, large enough to read as grass at close zoom.
    let angle = (jitter(233) - 0.5) * 0.9;
    let (sin, cos) = angle.sin_cos();
    let (x, y) = (cos * x - sin * y, sin * x + cos * y);
    let length = 0.28 + 0.15 * size;
    let taper = (1.0 - (y / length).abs()).max(0.0);
    let bend = (jitter(251) - 0.5) * y * y * 1.5;
    let blade = |fan: f32| {
        let center = bend + fan * (0.045 + 0.055 * taper);
        let width = 0.018 + 0.018 * taper;
        taper * (1.0 - (x - center).abs() / width).max(0.0)
    };
    let blades = blade(-1.0).max(blade(0.0)).max(blade(1.0));
    0.62 * blades - 0.07 * disk(x - bend, y + 0.12, 0.20)
}

fn bake() -> Vec<u8> {
    let mut data = Vec::new();
    let encode = |signed: f32| (128.0 + signed.clamp(-1.0, 1.0) * 127.0).round() as u8;
    let size = SIZE as usize;
    for material in 0..MATERIALS.len() {
        let samples: Vec<_> = (0..size * size)
            .map(|index| {
                let uv = [
                    (index % size) as f32 / size as f32,
                    (index / size) as f32 / size as f32,
                ];
                surface(material, uv)
            })
            .collect();
        let mut level = Vec::with_capacity(size * size);
        for (index, &(_, brightness)) in samples.iter().enumerate() {
            let (x, y) = (index % size, index / size);
            let h = |x: usize, y: usize| samples[(y % size) * size + x % size].0;
            let dx = (h(x + size - 1, y) - h(x + 1, y)) * 3.2;
            let dy = (h(x, y + size - 1) - h(x, y + 1)) * 3.2;
            let close = close_surface(material, [x as f32 / size as f32, y as f32 / size as f32]);
            level.push([encode(dx), encode(dy), encode(brightness), encode(close)]);
        }
        for m in 0..MIPS {
            let side = size >> m;
            for row in level.chunks_exact(side) {
                data.extend_from_slice(bytemuck::cast_slice(row));
                data.resize(data.len() + row_pitch(side as u32) as usize - side * 4, 0);
            }
            if side > 1 {
                let half = side / 2;
                level = (0..half * half)
                    .map(|i| {
                        let index = 2 * ((i / half) * side + i % half);
                        std::array::from_fn(|c| {
                            let sum = [index, index + 1, index + side, index + side + 1]
                                .into_iter()
                                .map(|p| u16::from(level[p][c]))
                                .sum::<u16>();
                            ((sum + 2) / 4) as u8
                        })
                    })
                    .collect();
            }
        }
    }
    data
}
