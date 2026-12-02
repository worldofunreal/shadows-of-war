//! Offscreen visual check for the nuclear reentry trail + warhead glow and the
//! launch selection-ring, without a browser. Saves PNGs for inspection.
//!
//! Run: cargo run -p sow-render --example mover_preview [out_dir]

use blade_graphics as gpu;
use sow_render::mover_renderer::{
    MoverGlobals, MoverInstanceGpu, MoverRenderer, TrailSegmentGpu, TRAIL_STYLE_FLAT,
    TRAIL_STYLE_PLUME,
};
use sow_render::shader_params::{shader_defaults, shader_slot};
use sow_render::sprite_atlas::MoverSpriteId;
use sow_render::text::{TextAtlasImages, TextRenderer};

const SCREEN: [f32; 2] = [1200.0, 1000.0];

fn arc_point(t: f32) -> [f32; 2] {
    [150.0 + 900.0 * t, 800.0 - 550.0 * 4.0 * t * (1.0 - t)]
}

fn main() {
    let out_dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "outputs/mover-preview".to_string());
    std::fs::create_dir_all(&out_dir).unwrap();

    let context = unsafe {
        gpu::Context::init(gpu::ContextDesc {
            presentation: false,
            ..Default::default()
        })
    }
    .expect("headless GPU context");
    let mut encoder = context.create_command_encoder(gpu::CommandEncoderDesc {
        name: "mover_preview",
        buffer_count: 2,
        manual_barriers: false,
    });
    let format = gpu::TextureFormat::Rgba8Unorm;
    let mut mover = MoverRenderer::new(&context, format);
    let mut text = TextRenderer::new(&context, format, &TextAtlasImages);

    encoder.start();
    mover.upload_atlas(&mut encoder, &context);
    text.init_textures(&mut encoder);
    text.upload_atlas(&mut encoder, &context);
    let sp = context.submit(&mut encoder);
    context.wait_for(&sp, !0).unwrap();

    for (name, reentry, glow, plume) in [
        ("nuke_reentry", 1.0_f32, 1.0_f32, true),
        ("nuke_plain", 0.0, 0.0, true),
        ("nuke_dense", 1.0, 0.0, false),
    ] {
        let mut params = shader_defaults();
        params[shader_slot("mover.trail.reentry").unwrap()][0] = reentry;
        params[shader_slot("mover.nuke.glow").unwrap()][0] = glow;

        mover.begin_frame();
        let samples = 48;
        let mut prev = arc_point(0.0);
        for i in 1..=samples {
            let f = i as f32 / samples as f32;
            let pt = arc_point(f);
            let heat = f.powi(4);
            let smoke = (1.0 - f).powf(1.3) * 0.85;
            let prop = [1.0, 0.5, 0.25];
            let smoke_rgb = [0.58, 0.56, 0.55];
            let hot = [1.0, 0.94, 0.72];
            let mut rgb = [0.0; 3];
            for c in 0..3 {
                let aged = prop[c] + (smoke_rgb[c] - prop[c]) * smoke;
                rgb[c] = aged + (hot[c] - aged) * heat;
            }
            mover.push_nuke_trail_segment(TrailSegmentGpu {
                p0: prev,
                p1: pt,
                width: 8.0 * (1.35 - 0.75 * f),
                color: [rgb[0], rgb[1], rgb[2], 0.2 + 0.8 * f],
                style: if plume { TRAIL_STYLE_PLUME } else { TRAIL_STYLE_FLAT },
            });
            prev = pt;
        }
        let head = arc_point(1.0);
        let before = arc_point(0.98);
        let rotation = (head[1] - before[1]).atan2(head[0] - before[0])
            + std::f32::consts::FRAC_PI_2;
        mover.push_sprite(MoverInstanceGpu {
            world_pos: head,
            size: 44.0,
            rotation,
            color: [1.0; 4],
            uv_rect: MoverSpriteId::HydrogenBomb.uv_rect(),
            height: 0.0,
            fx: glow,
        });

        text.begin_frame();
        text.push_selection_ring(
            [200.0, 900.0],
            [46.0, 46.0],
            1.0,
            1.0,
            0.0,
            0.0,
            0.5,
            [0.35, 0.85, 0.98, 0.9],
            [0.9, 0.98, 1.0, 0.92],
        );
        text.prepare_draw(&context);

        let target = context.create_texture(gpu::TextureDesc {
            name: "mover_preview_target",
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
                name: "mover_preview_target_view",
                format,
                dimension: gpu::ViewDimension::D2,
                subresources: &gpu::TextureSubresources::default(),
            },
        );
        encoder.start();
        encoder.init_texture(target);
        let globals = MoverGlobals {
            camera_pos: [0.0, 0.0],
            zoom: 1.0,
            sprite_count: 0,
            screen_size: SCREEN,
            trail_count: 0,
            time: 1.0,
            shader_params: params,
        };
        mover.draw(&mut encoder, view, globals, &context);
        mover.draw_deferred_nukes(&mut encoder, view, globals);
        text.draw_range(&mut encoder, view, SCREEN, &params, 0..text.instance_count());

        let bytes_per_row = (SCREEN[0] as u32 * 4 + 255) & !255;
        let readback = context.create_buffer(gpu::BufferDesc {
            name: "mover_preview_readback",
            size: (bytes_per_row * SCREEN[1] as u32) as u64,
            memory: gpu::Memory::Shared,
        });
        let mut transfer = encoder.transfer("mover_preview_readback");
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
