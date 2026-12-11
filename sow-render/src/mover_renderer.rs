use crate::context::RenderContext;
use crate::sprite_atlas::SpriteAtlas;
use blade_graphics as gpu;
use bytemuck::{Pod, Zeroable};

pub const MAX_SPRITE_INSTANCES: usize = 16_384;
pub const MAX_TRAIL_SEGMENTS: usize = 65_536;
const VERTS_PER_QUAD: u32 = 6;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct MoverGlobals {
    pub camera_pos: [f32; 2],
    pub zoom: f32,
    pub sprite_count: u32,
    pub screen_size: [f32; 2],
    pub trail_count: u32,
    /// Seconds on a short wrapping clock; animates plume and beam trails.
    pub time: f32,
    pub shader_params: [[f32; 4]; crate::shader_params::PARAM_CAPACITY],
}

/// One mover sprite. Uploaded as a single instance into an instanced vertex
/// buffer (divisor = 1); the quad corners are generated in the vertex shader
/// from `@builtin(vertex_index)`. No storage buffers, so this runs on WebGL2 /
/// GLES 3.0 (old Android) as well as native Vulkan.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, blade_macros::Vertex)]
pub struct MoverInstanceGpu {
    pub world_pos: [f32; 2],
    pub size: f32,
    pub rotation: f32,
    pub color: [f32; 4],
    pub uv_rect: [f32; 4],
    pub height: f32,
    /// Reentry glow intensity (0 = plain atlas sprite, >0 = warhead heat/shock ring).
    pub fx: f32,
}

/// Flat ribbon in `color` (routes, rings, aim lines).
pub const TRAIL_STYLE_FLAT: f32 = 0.0;
/// Exhaust plume: soft body, hot core, churning smoke that thins as `color.a` drops.
pub const TRAIL_STYLE_PLUME: f32 = 1.0;
/// Energy beam: white-hot filament inside a `color` glow.
pub const TRAIL_STYLE_BEAM: f32 = 2.0;

/// One trail segment, expanded to a quad in the vertex shader. Instanced.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, blade_macros::Vertex)]
pub struct TrailSegmentGpu {
    pub p0: [f32; 2],
    pub p1: [f32; 2],
    pub width: f32,
    pub color: [f32; 4],
    /// One of the `TRAIL_STYLE_*` values.
    pub style: f32,
}

#[derive(blade_macros::ShaderData)]
struct MoverSpriteShaderData {
    globals: MoverGlobals,
    sprite_atlas: gpu::TextureView,
    sprite_sampler: gpu::Sampler,
}

#[derive(blade_macros::ShaderData)]
struct MoverTrailShaderData {
    globals: MoverGlobals,
}

pub struct MoverRenderer {
    pub atlas: SpriteAtlas,
    sprite_pipeline: gpu::RenderPipeline,
    trail_pipeline: gpu::RenderPipeline,
    sprite_buffers: [crate::UploadRingSlot; crate::RENDER_UPLOAD_RING_LEN],
    trail_buffers: [crate::UploadRingSlot; crate::RENDER_UPLOAD_RING_LEN],
    sprite_slot: usize,
    trail_slot: usize,
    sampler: gpu::Sampler,
    sprite_upload: Vec<MoverInstanceGpu>,
    trail_upload: Vec<TrailSegmentGpu>,
    nuke_trail_upload: Vec<TrailSegmentGpu>,
    nuke_sprite_upload: Vec<MoverInstanceGpu>,
}

impl MoverRenderer {
    pub fn new(context: &gpu::Context, surface_format: gpu::TextureFormat) -> Self {
        let atlas = SpriteAtlas::new(context);

        let sprite_source = crate::shader_params::prepare_shader(
            "MOVER_",
            include_str!("shaders/mover_sprites.wgsl"),
        );
        let sprite_shader = context.create_shader(gpu::ShaderDesc {
            source: &sprite_source,
            naga_module: None,
        });
        assert_eq!(
            std::mem::size_of::<MoverGlobals>(),
            sprite_shader.get_struct_size("MoverGlobals") as usize,
        );

        let trail_source = crate::shader_params::prepare_shader(
            "MOVER_",
            include_str!("shaders/mover_trails.wgsl"),
        );
        let trail_shader = context.create_shader(gpu::ShaderDesc {
            source: &trail_source,
            naga_module: None,
        });
        assert_eq!(
            std::mem::size_of::<MoverGlobals>(),
            trail_shader.get_struct_size("MoverGlobals") as usize,
        );

        let sprite_layout = <MoverSpriteShaderData as gpu::ShaderData>::layout();
        let trail_layout = <MoverTrailShaderData as gpu::ShaderData>::layout();
        let sprite_vertex_layout = <MoverInstanceGpu as gpu::Vertex>::layout();
        let trail_vertex_layout = <TrailSegmentGpu as gpu::Vertex>::layout();
        let blend = gpu::BlendState {
            color: gpu::BlendComponent {
                src_factor: gpu::BlendFactor::SrcAlpha,
                dst_factor: gpu::BlendFactor::OneMinusSrcAlpha,
                operation: gpu::BlendOperation::Add,
            },
            alpha: gpu::BlendComponent::OVER,
        };

        // Fragment entry contract: sRGB swapchains (native) use `fs_main`; plain
        // UNORM (wasm WebGL canvas) uses `fs_main_srgb` to encode linear->sRGB
        // manually, so emoji/trail colors match native. Same contract as map.wgsl.
        let fragment_entry = if matches!(surface_format, gpu::TextureFormat::Rgba8Unorm) {
            "fs_main_srgb"
        } else {
            "fs_main"
        };

        let sprite_pipeline = context.create_render_pipeline(gpu::RenderPipelineDesc {
            name: "mover_sprite_pipeline",
            data_layouts: &[&sprite_layout],
            vertex: sprite_shader.at("vs_main"),
            vertex_fetches: &[gpu::VertexFetchState {
                layout: &sprite_vertex_layout,
                instanced: true,
            }],
            primitive: gpu::PrimitiveState::default(),
            depth_stencil: None,
            fragment: Some(sprite_shader.at(fragment_entry)),
            color_targets: &[gpu::ColorTargetState {
                format: surface_format,
                blend: Some(blend),
                write_mask: gpu::ColorWrites::default(),
            }],
            multisample_state: gpu::MultisampleState::default(),
        });

        let trail_pipeline = context.create_render_pipeline(gpu::RenderPipelineDesc {
            name: "mover_trail_pipeline",
            data_layouts: &[&trail_layout],
            vertex: trail_shader.at("vs_main"),
            vertex_fetches: &[gpu::VertexFetchState {
                layout: &trail_vertex_layout,
                instanced: true,
            }],
            primitive: gpu::PrimitiveState::default(),
            depth_stencil: None,
            fragment: Some(trail_shader.at(fragment_entry)),
            color_targets: &[gpu::ColorTargetState {
                format: surface_format,
                blend: Some(blend),
                write_mask: gpu::ColorWrites::default(),
            }],
            multisample_state: gpu::MultisampleState::default(),
        });

        const INITIAL_SPRITE_UPLOAD_BYTES: u64 = 64 * 1024;
        const INITIAL_TRAIL_UPLOAD_BYTES: u64 = 128 * 1024;
        let max_sprite_bytes =
            (MAX_SPRITE_INSTANCES * std::mem::size_of::<MoverInstanceGpu>()) as u64;
        let max_trail_bytes =
            (MAX_TRAIL_SEGMENTS * std::mem::size_of::<TrailSegmentGpu>()) as u64;
        let sprite_buffers = std::array::from_fn(|_| {
            crate::UploadRingSlot::new(
                context,
                "mover_sprite_instances",
                INITIAL_SPRITE_UPLOAD_BYTES.min(max_sprite_bytes),
            )
        });
        let trail_buffers = std::array::from_fn(|_| {
            crate::UploadRingSlot::new(
                context,
                "mover_trail_instances",
                INITIAL_TRAIL_UPLOAD_BYTES.min(max_trail_bytes),
            )
        });
        let sampler = context.create_sampler(gpu::SamplerDesc {
            name: "mover_atlas_sampler",
            mag_filter: gpu::FilterMode::Linear,
            min_filter: gpu::FilterMode::Linear,
            ..Default::default()
        });

        Self {
            atlas,
            sprite_pipeline,
            trail_pipeline,
            sprite_buffers,
            trail_buffers,
            sprite_slot: 0,
            trail_slot: 0,
            sampler,
            sprite_upload: Vec::with_capacity(4096),
            trail_upload: Vec::with_capacity(8192),
            nuke_trail_upload: Vec::with_capacity(4096),
            nuke_sprite_upload: Vec::with_capacity(512),
        }
    }

    pub fn upload_atlas(&self, encoder: &mut gpu::CommandEncoder, context: &gpu::Context) {
        encoder.init_texture(self.atlas.texture);
        self.atlas.upload(encoder, context);
    }

    pub fn begin_frame(&mut self) {
        self.sprite_upload.clear();
        self.trail_upload.clear();
        self.nuke_trail_upload.clear();
        self.nuke_sprite_upload.clear();
    }

    pub fn push_sprite(&mut self, inst: MoverInstanceGpu) {
        if self.sprite_upload.len() + self.nuke_sprite_upload.len() < MAX_SPRITE_INSTANCES {
            self.sprite_upload.push(inst);
        }
    }

    /// Nuke warheads draw in the deferred pass, over world nameplates.
    pub fn push_nuke_sprite(&mut self, inst: MoverInstanceGpu) {
        if self.sprite_upload.len() + self.nuke_sprite_upload.len() < MAX_SPRITE_INSTANCES {
            self.nuke_sprite_upload.push(inst);
        }
    }

    pub fn push_trail_segment(&mut self, seg: TrailSegmentGpu) {
        if self.trail_upload.len() + self.nuke_trail_upload.len() < MAX_TRAIL_SEGMENTS {
            self.trail_upload.push(seg);
        }
    }

    pub fn push_nuke_trail_segment(&mut self, seg: TrailSegmentGpu) {
        if self.trail_upload.len() + self.nuke_trail_upload.len() < MAX_TRAIL_SEGMENTS {
            self.nuke_trail_upload.push(seg);
        }
    }

    fn write_buffers(&mut self, context: &gpu::Context) {
        let sprite_count = self.sprite_upload.len() + self.nuke_sprite_upload.len();
        if sprite_count > 0 {
            self.sprite_slot = (self.sprite_slot + 1) % crate::RENDER_UPLOAD_RING_LEN;
            let regular_bytes = bytemuck::cast_slice(&self.sprite_upload);
            let nuke_bytes = bytemuck::cast_slice(&self.nuke_sprite_upload);
            let total_bytes = (regular_bytes.len() + nuke_bytes.len()) as u64;
            let max_bytes =
                (MAX_SPRITE_INSTANCES * std::mem::size_of::<MoverInstanceGpu>()) as u64;
            let slot = &mut self.sprite_buffers[self.sprite_slot];
            slot.ensure_capacity(context, "mover_sprite_instances", total_bytes, max_bytes);
            let dst = slot.buffer.data();
            unsafe {
                if !regular_bytes.is_empty() {
                    std::ptr::copy_nonoverlapping(regular_bytes.as_ptr(), dst, regular_bytes.len());
                }
                if !nuke_bytes.is_empty() {
                    std::ptr::copy_nonoverlapping(
                        nuke_bytes.as_ptr(),
                        dst.add(regular_bytes.len()),
                        nuke_bytes.len(),
                    );
                }
            }
            // ponytail: only sync active slice to avoid massive WASM/WebGL overhead
            context.sync_buffer(slot.buffer, 0, total_bytes);
        }
        let trail_count = self.trail_upload.len() + self.nuke_trail_upload.len();
        if trail_count > 0 {
            self.trail_slot = (self.trail_slot + 1) % crate::RENDER_UPLOAD_RING_LEN;
            let regular_bytes = bytemuck::cast_slice(&self.trail_upload);
            let nuke_bytes = bytemuck::cast_slice(&self.nuke_trail_upload);
            let total_bytes = (regular_bytes.len() + nuke_bytes.len()) as u64;
            let max_bytes = (MAX_TRAIL_SEGMENTS * std::mem::size_of::<TrailSegmentGpu>()) as u64;
            let slot = &mut self.trail_buffers[self.trail_slot];
            slot.ensure_capacity(context, "mover_trail_instances", total_bytes, max_bytes);
            let dst = slot.buffer.data();
            unsafe {
                if !regular_bytes.is_empty() {
                    std::ptr::copy_nonoverlapping(regular_bytes.as_ptr(), dst, regular_bytes.len());
                }
                if !nuke_bytes.is_empty() {
                    std::ptr::copy_nonoverlapping(
                        nuke_bytes.as_ptr(),
                        dst.add(regular_bytes.len()),
                        nuke_bytes.len(),
                    );
                }
            }
            // ponytail: only sync active slice to avoid massive WASM/WebGL overhead
            context.sync_buffer(slot.buffer, 0, total_bytes);
        }
    }

    pub fn project_tabletop(&mut self, tabletop: &crate::map_renderer::Tabletop) {
        for sprite in &mut self.sprite_upload {
            sprite.world_pos = tabletop.project(sprite.world_pos);
        }
        for sprite in &mut self.nuke_sprite_upload {
            sprite.world_pos = tabletop.project(sprite.world_pos);
        }
        for trail in &mut self.trail_upload {
            trail.p0 = tabletop.project(trail.p0);
            trail.p1 = tabletop.project(trail.p1);
        }
        for trail in &mut self.nuke_trail_upload {
            trail.p0 = tabletop.project(trail.p0);
            trail.p1 = tabletop.project(trail.p1);
        }
    }

    pub fn has_deferred_nukes(&self) -> bool {
        !self.nuke_trail_upload.is_empty() || !self.nuke_sprite_upload.is_empty()
    }

    pub fn sprite_count(&self) -> u32 {
        self.sprite_upload.len() as u32
    }

    pub fn trail_count(&self) -> u32 {
        self.trail_upload.len() as u32
    }

    pub fn nuke_sprite_count(&self) -> u32 {
        self.nuke_sprite_upload.len() as u32
    }

    pub fn nuke_trail_count(&self) -> u32 {
        self.nuke_trail_upload.len() as u32
    }

    pub fn draw(
        &mut self,
        encoder: &mut gpu::CommandEncoder,
        target_view: gpu::TextureView,
        globals: MoverGlobals,
        context: &gpu::Context,
    ) {
        let sprite_count = self.sprite_upload.len() as u32;
        let trail_count = self.trail_upload.len() as u32;
        let nuke_trail_count = self.nuke_trail_upload.len() as u32;
        let nuke_sprite_count = self.nuke_sprite_upload.len() as u32;
        if sprite_count == 0 && trail_count == 0 && nuke_trail_count == 0 && nuke_sprite_count == 0 {
            return;
        }

        self.write_buffers(context);

        if sprite_count == 0 && trail_count == 0 {
            return;
        }

        let mut pass = encoder.render(
            "mover_pass",
            gpu::RenderTargetSet {
                colors: &[gpu::RenderTarget {
                    view: target_view,
                    init_op: gpu::InitOp::Load,
                    finish_op: gpu::FinishOp::Store,
                }],
                depth_stencil: None,
            },
        );

        let globals = MoverGlobals {
            sprite_count,
            trail_count,
            ..globals
        };

        if trail_count > 0 {
            let trail_data = MoverTrailShaderData { globals };
            let mut rc = pass.with(&self.trail_pipeline);
            rc.bind(0, &trail_data);
            rc.bind_vertex(0, self.trail_buffers[self.trail_slot].buffer.at(0));
            rc.draw(0, VERTS_PER_QUAD, 0, trail_count);
        }

        if sprite_count > 0 {
            let sprite_data = MoverSpriteShaderData {
                globals,
                sprite_atlas: self.atlas.view,
                sprite_sampler: self.sampler,
            };
            let mut rc = pass.with(&self.sprite_pipeline);
            rc.bind(0, &sprite_data);
            rc.bind_vertex(0, self.sprite_buffers[self.sprite_slot].buffer.at(0));
            rc.draw(0, VERTS_PER_QUAD, 0, sprite_count);
        }
    }

    /// Deferred nuke pass: warheads + exhaust drawn OVER world nameplates so the
    /// projectile stays visible while crossing avatar/troop rows.
    pub fn draw_deferred_nukes(
        &self,
        encoder: &mut gpu::CommandEncoder,
        target_view: gpu::TextureView,
        globals: MoverGlobals,
    ) {
        let trail_count = self.nuke_trail_upload.len() as u32;
        let sprite_count = self.nuke_sprite_upload.len() as u32;
        if trail_count == 0 && sprite_count == 0 {
            return;
        }

        let mut pass = encoder.render(
            "nuke_deferred_pass",
            gpu::RenderTargetSet {
                colors: &[gpu::RenderTarget {
                    view: target_view,
                    init_op: gpu::InitOp::Load,
                    finish_op: gpu::FinishOp::Store,
                }],
                depth_stencil: None,
            },
        );
        if trail_count > 0 {
            let trail_data = MoverTrailShaderData {
                globals: MoverGlobals {
                    sprite_count: 0,
                    trail_count,
                    ..globals
                },
            };
            let mut rc = pass.with(&self.trail_pipeline);
            rc.bind(0, &trail_data);
            let trail_offset = self.trail_upload.len() * std::mem::size_of::<TrailSegmentGpu>();
            rc.bind_vertex(
                0,
                self.trail_buffers[self.trail_slot]
                    .buffer
                    .at(trail_offset as u64),
            );
            rc.draw(0, VERTS_PER_QUAD, 0, trail_count);
        }
        if sprite_count > 0 {
            let sprite_data = MoverSpriteShaderData {
                globals: MoverGlobals {
                    sprite_count,
                    trail_count: 0,
                    ..globals
                },
                sprite_atlas: self.atlas.view,
                sprite_sampler: self.sampler,
            };
            let mut rc = pass.with(&self.sprite_pipeline);
            rc.bind(0, &sprite_data);
            let sprite_offset = self.sprite_upload.len() * std::mem::size_of::<MoverInstanceGpu>();
            rc.bind_vertex(
                0,
                self.sprite_buffers[self.sprite_slot]
                    .buffer
                    .at(sprite_offset as u64),
            );
            rc.draw(0, VERTS_PER_QUAD, 0, sprite_count);
        }
    }

    pub fn destroy(&mut self, render_ctx: &RenderContext) {
        render_ctx
            .context
            .destroy_render_pipeline(&mut self.sprite_pipeline);
        render_ctx
            .context
            .destroy_render_pipeline(&mut self.trail_pipeline);
        for slot in self.sprite_buffers {
            render_ctx.context.destroy_buffer(slot.buffer);
        }
        for slot in self.trail_buffers {
            render_ctx.context.destroy_buffer(slot.buffer);
        }
        render_ctx.context.destroy_sampler(self.sampler);
        self.atlas.destroy(render_ctx);
    }
}
