//! Offscreen visual check for procedural roads: renders a T and an X junction
//! with and without intersection pools, flat and with terrain relief, and saves
//! PNGs so seams and elevation shading can be inspected without a browser.
//!
//! Run: cargo run -p sow-render --example roads_preview [out_dir]

use blade_graphics as gpu;
use bytemuck::Zeroable;
use sow_render::map_renderer::{MapGlobals, MapRenderer, PlayerColors, PlayerSkinStyles};
use sow_render::shader_params::shader_defaults;
use sow_render::text::{TextAtlasImages, TextRenderer};

const MAP: u32 = 96;
const ZOOM: f32 = 14.0;
const HW: f32 = 8.0;
const SCREEN: [f32; 2] = [MAP as f32 * ZOOM, 1100.0];

fn terrain_bytes() -> Vec<u8> {
    let mut bytes = vec![0u8; (MAP * MAP) as usize];
    for y in 0..MAP {
        for x in 0..MAP {
            let dx = x as f32 - 30.0;
            let dy = y as f32 - 40.0;
            let ex = x as f32 - 70.0;
            let ey = y as f32 - 60.0;
            let h = 18.0 * (-((dx * dx + dy * dy) / 300.0)).exp()
                + 22.0 * (-((ex * ex + ey * ey) / 200.0)).exp();
            bytes[(y * MAP + x) as usize] = 0x80 | (h.clamp(0.0, 30.0) as u8);
        }
    }
    bytes
}

fn main() {
    let out_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "outputs/roads-preview".to_string());
    std::fs::create_dir_all(&out_dir).unwrap();

    let context = unsafe {
        gpu::Context::init(gpu::ContextDesc {
            presentation: false,
            ..Default::default()
        })
    }
    .expect("headless GPU context");
    let mut encoder = context.create_command_encoder(gpu::CommandEncoderDesc {
        name: "roads_preview",
        buffer_count: 2,
        manual_barriers: false,
    });
    let format = gpu::TextureFormat::Rgba8Unorm;
    let terrain = terrain_bytes();
    let bake = sow_core::map_bake::bake_terrain(MAP, MAP, &terrain);
    let mut mr = MapRenderer::new(
        &context,
        MAP,
        MAP,
        format,
        &terrain,
        bake,
        true,
        true,
        true,
        sow_render::map_renderer::MapTerrainProfile::Procedural,
    );
    let mut text = TextRenderer::new(&context, format, &TextAtlasImages);

    encoder.start();
    encoder.init_texture(mr.terrain_texture);
    encoder.init_texture(mr.owner_texture);
    mr.upload_terrain(&mut encoder);
    let table = mr.tabletop_projection(&context);
    mr.upload_relief(&mut encoder);
    text.init_textures(&mut encoder);
    text.upload_atlas(&mut encoder, &context);
    let sp = context.submit(&mut encoder);
    context.wait_for(&sp, !0).unwrap();

    let (grid, gw, gh) = table.light_elevation_grid();
    let lights: Vec<f32> = grid.iter().map(|le| le[0]).collect();
    let elevs: Vec<f32> = grid.iter().map(|le| le[1]).collect();
    println!(
        "grid {gw}x{gh} light min/max {:.3}/{:.3} elev min/max {:.3}/{:.3} step {:?}",
        lights.iter().cloned().fold(f32::INFINITY, f32::min),
        lights.iter().cloned().fold(f32::NEG_INFINITY, f32::max),
        elevs.iter().cloned().fold(f32::INFINITY, f32::min),
        elevs.iter().cloned().fold(f32::NEG_INFINITY, f32::max),
        mr.relief_view().map(|(_, s)| s),
    );
    let mut gimg = vec![0u8; (gw * gh * 4) as usize];
    for (i, le) in grid.iter().enumerate() {
        gimg[i * 4] = (le[0] / 1.3 * 255.0) as u8;
        gimg[i * 4 + 1] = (le[1] * 255.0) as u8;
        gimg[i * 4 + 3] = 255;
    }
    let gimg = image::RgbaImage::from_raw(gw, gh, gimg).unwrap();
    image::imageops::resize(&gimg, gw * 32, gh * 32, image::imageops::FilterType::Nearest)
        .save(format!("{out_dir}/relief_grid.png"))
        .unwrap();
    let table_ref = &table;
    // (world ends, junction node the leg ends at) — T at (48,48), X at (64,72).
    let legs: &[([f32; 2], [f32; 2])] = &[
        ([48.0, 10.0], [48.0, 48.0]),
        ([48.0, 86.0], [48.0, 48.0]),
        ([86.0, 48.0], [48.0, 48.0]),
        ([16.0, 72.0], [64.0, 72.0]),
        ([80.0, 72.0], [64.0, 72.0]),
        ([64.0, 56.0], [64.0, 72.0]),
        ([64.0, 88.0], [64.0, 72.0]),
    ];
    let junctions: &[([f32; 2], &[[f32; 2]])] = &[
        ([48.0, 48.0], &[[48.0, 10.0], [48.0, 86.0], [86.0, 48.0]]),
        (
            [64.0, 72.0],
            &[[16.0, 72.0], [80.0, 72.0], [64.0, 56.0], [64.0, 88.0]],
        ),
    ];

    for (name, pools, relief, road_relief, hover) in [
        ("before_flat", false, false, false, false),
        ("after_flat", true, false, false, false),
        ("before_relief", false, true, false, false),
        ("after_relief", true, true, true, false),
        ("after_hover", true, true, true, true),
    ] {
        let project = |p: [f32; 2]| -> [f32; 2] {
            if relief {
                let b = table_ref.project(p);
                [b[0] * ZOOM, b[1] * ZOOM]
            } else {
                [p[0] * ZOOM, p[1] * ZOOM]
            }
        };
        text.begin_frame();
        text.set_terrain_view(
            mr.terrain_view,
            mr.relief_view(),
            [MAP as f32, MAP as f32],
            [0.82, 0.36],
            road_relief,
        );
        for &(wa, wb) in legs {
            text.push_route(
                project(wa),
                project(wb),
                None,
                None,
                0.0,
                HW,
                4,
                1.0,
                0.0,
                wa,
                wb,
            );
        }
        // Hover-style per-leg highlight strips, as the client draws them.
        if hover {
            for &(wa, wb) in legs {
                let a = project(wa);
                let b = project(wb);
                let horizontal = (a[0] - b[0]).abs() >= (a[1] - b[1]).abs();
                let center = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
                let length = if horizontal {
                    (a[0] - b[0]).abs()
                } else {
                    (a[1] - b[1]).abs()
                };
                for (thickness, alpha) in [(HW * 2.2, 0.16), (HW * 1.2, 0.55)] {
                    let size = if horizontal {
                        [length, thickness]
                    } else {
                        [thickness, length]
                    };
                    text.push_rect(
                        [center[0] - size[0] * 0.5, center[1] - size[1] * 0.5],
                        size,
                        [1.0, 0.88, 0.42, alpha],
                    );
                }
            }
        }
        if pools {
            for &(node, arms) in junctions {
                let center = project(node);
                let dirs: Vec<[f32; 2]> = arms
                    .iter()
                    .map(|&arm| {
                        let d = [
                            project(arm)[0] - center[0],
                            project(arm)[1] - center[1],
                        ];
                        let l = d[0].hypot(d[1]);
                        [d[0] / l, d[1] / l]
                    })
                    .collect();
                text.push_route_junction(
                    center,
                    &dirs,
                    HW * 1.4 + 2.5,
                    HW,
                    4,
                    1.0,
                    0.0,
                    node,
                    1.0 / ZOOM,
                );
            }
        }
        text.prepare_draw(&context);

        let target = context.create_texture(gpu::TextureDesc {
            name: "roads_preview_target",
            format,
            size: gpu::Extent {
                width: SCREEN[0] as u32,
                height: SCREEN[1] as u32,
                depth: 1,
            },
            dimension: gpu::TextureDimension::D2,
            array_layer_count: 1,
            mip_level_count: 1,
            sample_count: 1,
            usage: gpu::TextureUsage::COPY | gpu::TextureUsage::RESOURCE,
            external: None,
        });
        let view = context.create_texture_view(
            target,
            gpu::TextureViewDesc {
                name: "roads_preview_target_view",
                format,
                dimension: gpu::ViewDimension::D2,
                subresources: &gpu::TextureSubresources::default(),
            },
        );
        encoder.start();
        encoder.init_texture(target);
        let params = shader_defaults();
        let mut globals = MapGlobals::zeroed();
        globals.zoom = ZOOM;
        globals.screen_size = SCREEN;
        globals.map_size = [MAP as f32, MAP as f32];
        globals.territory_opacity = 1.0;
        globals.flash_duration_ticks = 64.0;
        globals.shader_params = params;
        mr.draw(
            &context,
            &mut encoder,
            view,
            globals,
            PlayerColors::zeroed(),
            PlayerSkinStyles::zeroed(),
            relief,
        );
        text.draw_range(
            &mut encoder,
            view,
            SCREEN,
            &params,
            0..text.instance_count(),
        );
        let bytes_per_row = (SCREEN[0] as u32 * 4 + 255) & !255;
        let readback = context.create_buffer(gpu::BufferDesc {
            name: "roads_preview_readback",
            size: (bytes_per_row * SCREEN[1] as u32) as u64,
            memory: gpu::Memory::Shared,
        });
        let mut transfer = encoder.transfer("roads_preview_readback");
        transfer.copy_texture_to_buffer(
            target.into(),
            readback.into(),
            bytes_per_row,
            gpu::Extent {
                width: SCREEN[0] as u32,
                height: SCREEN[1] as u32,
                depth: 1,
            },
        );
        drop(transfer);
        let sp = context.submit(&mut encoder);
        context.wait_for(&sp, !0).unwrap();
        let data = unsafe {
            std::slice::from_raw_parts(
                readback.data().cast::<u8>(),
                (bytes_per_row * SCREEN[1] as u32) as usize,
            )
        };
        let w = SCREEN[0] as u32;
        let h = SCREEN[1] as u32;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            let src = (y * bytes_per_row) as usize;
            let dst = (y * w * 4) as usize;
            pixels[dst..dst + (w * 4) as usize].copy_from_slice(&data[src..src + (w * 4) as usize]);
        }
        let path = format!("{out_dir}/{name}.png");
        image::RgbaImage::from_raw(w, h, pixels)
            .unwrap()
            .save(&path)
            .unwrap();
        println!("wrote {path}");
        context.destroy_buffer(readback);
        context.destroy_texture_view(view);
        context.destroy_texture(target);
    }
}
