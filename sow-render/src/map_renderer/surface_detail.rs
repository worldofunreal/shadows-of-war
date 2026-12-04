use blade_graphics as gpu;
use std::sync::OnceLock;

const SIZE: u32 = 256;
const MIPS: u32 = SIZE.ilog2() + 1;
const MATERIALS: [&str; 3] = ["grass", "earth", "rock"];

/// Repeating, palette-neutral albedo and normals shared by all maps.
pub(super) struct SurfaceDetail {
    enabled: bool,
    textures: [gpu::Texture; 3],
    pub views: [gpu::TextureView; 3],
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
            // Jitter the stones within their cells. Each fades to zero before the cell edge.
            const GRAVEL_CELLS: i32 = 31;
            let px = warped[0] * GRAVEL_CELLS as f32;
            let py = warped[1] * GRAVEL_CELLS as f32;
            let gx = (px.floor() as i32).rem_euclid(GRAVEL_CELLS);
            let gy = (py.floor() as i32).rem_euclid(GRAVEL_CELLS);
            let dx = px - px.floor() - (0.32 + 0.36 * hash(gx, gy, 151));
            let dy = py - py.floor() - (0.32 + 0.36 * hash(gx, gy, 153));
            let radius = 0.10 + 0.19 * hash(gx, gy, 157);
            let pebble = (1.0 - (dx * dx + 1.35 * dy * dy) / (radius * radius)).max(0.0);
            (
                0.40 * pebble + 0.16 * clumps + 0.12 * grain,
                0.52 * pebble + 0.22 * clumps + 0.20 * grain - 0.05,
            )
        }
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

// The spare alpha channels carry three baked close-up patterns: blades, chips and crowns.
fn close_surface(material: usize, [u, v]: [f32; 2]) -> f32 {
    let cells = [31, 43, 13][material];
    let (px, py) = (u * cells as f32, v * cells as f32);
    let (ix, iy) = (px.floor(), py.floor());
    let gx = (ix as i32).rem_euclid(cells);
    let gy = (iy as i32).rem_euclid(cells);
    let jitter = |seed| hash(gx, gy, seed);
    let x = px - ix - (0.41 + 0.18 * jitter(211));
    let y = py - iy - (0.41 + 0.18 * jitter(223));
    let disk = |dx: f32, dy: f32, radius: f32| {
        (1.0 - (dx * dx + dy * dy) / (radius * radius)).max(0.0)
    };
    let size = jitter(229);
    match material {
        0 => {
            let cover = noise([u, v], 8, 239);
            if size > 0.15 + 0.8 * cover {
                return 0.0;
            }
            let taper = (1.0 - (y / (0.22 + 0.08 * size)).abs()).max(0.0);
            let bend = (jitter(233) - 0.5) * y;
            let blade = |fan: f32| {
                let d = (x - bend - fan * (y + 0.30)).abs();
                taper * (1.0 - d / (0.023 + 0.024 * taper)).max(0.0)
            };
            let blades = blade(-0.45).max(blade(0.03)).max(blade(0.48));
            0.56 * blades - 0.14 * disk(x - 0.04, y - 0.06, 0.22)
        }
        1 => {
            // Sparse angular chips on matte soil, with a small lit face and a contact shadow.
            if size < 0.35 {
                return 0.0;
            }
            let radius = 0.08 + 0.15 * size;
            let chip = (1.0 - (x.abs() + 0.72 * (y + 0.35 * x).abs()) / radius).max(0.0);
            0.38 * chip - 0.21 * disk(x - 0.035, y - 0.035, radius)
        }
        _ => {
            let radius = 0.16 + 0.075 * size;
            let crown = |dx, dy| {
                disk(dx, dy, radius)
                    .max(disk(dx + 0.10, dy - 0.06, radius * 0.66))
                    .max(disk(dx - 0.075, dy + 0.12, radius * 0.70))
            };
            let silhouette = (crown(x, y) * 3.2).min(1.0);
            let light = crown(x + 0.04, y + 0.05) * silhouette;
            let shadow = (crown(x - 0.05, y - 0.06) * 2.5).min(1.0);
            0.44 * light - 0.30 * shadow - 0.08 * silhouette
        }
    }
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
