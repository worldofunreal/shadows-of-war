use crate::context::RenderContext;
use blade_graphics as gpu;
use bytemuck::{Pod, Zeroable};

pub const MAX_BLAST_INSTANCES: usize = 1024;
const VERTS_PER_OCTAGON: u32 = 18;

pub const BLAST_KIND_GROUND_SCORCH: f32 = 0.0;
pub const BLAST_KIND_NUKE_AIR: f32 = 1.0;
pub const BLAST_KIND_SAM_AIRBURST: f32 = 2.0;
pub const BLAST_KIND_BUILDING_POP: f32 = 3.0;
pub const BLAST_KIND_NUKE_TELEGRAPH: f32 = 4.0;
pub const BLAST_KIND_NUKE_RETICLE: f32 = 5.0;
pub const BLAST_KIND_NUKE_LAUNCH: f32 = 6.0;
pub const BLAST_KIND_MIRV_SPLIT: f32 = 7.0;
pub const BLAST_KIND_SALVO_BEACON: f32 = 8.0;
pub const BLAST_KIND_THERMAL_GLINT: f32 = 9.0;
pub const BLAST_KIND_ENTITY_DEATH: f32 = 10.0;
pub const BLAST_KIND_DEPLOY_GROUND: f32 = 11.0;
pub const BLAST_KIND_DEPLOY_BEAM: f32 = 12.0;
pub const BLAST_KIND_DEPLOY_FIGURE: f32 = 13.0;
pub const BLAST_KIND_DEPLOY_SHADOW: f32 = 14.0;
pub const BLAST_KIND_DEPLOY_ROCK: f32 = 15.0;
// Attack tap themes, see docs/attack-vfx.md and docs/attack-themes.md. Fire (Ancient):
pub const BLAST_KIND_ATTACK_STRIKE: f32 = 16.0;
pub const BLAST_KIND_ATTACK_FIRE: f32 = 17.0;
pub const BLAST_KIND_ATTACK_FLAME: f32 = 18.0;
pub const BLAST_KIND_ATTACK_EMBER: f32 = 19.0;
pub const BLAST_KIND_ATTACK_SMOKE: f32 = 20.0;
pub const BLAST_KIND_ATTACK_GLOW: f32 = 21.0;
// Forage (wilderness):
pub const BLAST_KIND_FORAGE_RUSTLE: f32 = 22.0;
pub const BLAST_KIND_FORAGE_LEAF: f32 = 23.0;
pub const BLAST_KIND_FORAGE_DUST: f32 = 24.0;
pub const BLAST_KIND_FORAGE_TWIG: f32 = 25.0;
// Cease fire on a recall: fire snuff, forage hush.
pub const BLAST_KIND_ATTACK_SNUFF: f32 = 26.0;
pub const BLAST_KIND_FORAGE_HUSH: f32 = 27.0;
// Defense posts, by role; the Era rides in `outer_radius` (docs/defense-vfx.md).
pub const BLAST_KIND_DEFENSE_MARK: f32 = 28.0;
pub const BLAST_KIND_DEFENSE_WALL: f32 = 29.0;
pub const BLAST_KIND_DEFENSE_SHOT: f32 = 30.0;
pub const BLAST_KIND_DEFENSE_HIT: f32 = 31.0;
pub const BLAST_KIND_DEFENSE_SHARD: f32 = 32.0;
pub const BLAST_KIND_DEFENSE_WAVE: f32 = 33.0;
// Nuke detonation particles (docs/nuke-vfx.md).
pub const BLAST_KIND_NUKE_FIREBALL: f32 = 34.0;
pub const BLAST_KIND_NUKE_COLUMN: f32 = 35.0;
pub const BLAST_KIND_NUKE_CAP: f32 = 36.0;
pub const BLAST_KIND_NUKE_DUST: f32 = 37.0;
pub const BLAST_KIND_NUKE_DEBRIS: f32 = 38.0;
pub const BLAST_KIND_NUKE_ASH: f32 = 39.0;
pub const BLAST_KIND_NUKE_COLLAR: f32 = 40.0;
pub const BLAST_KIND_NUKE_HEAT: f32 = 41.0;

// Falling buildings (docs/city-wipe-vfx.md): chunks and dust in the air, the ruin on the ground.
pub const BLAST_KIND_CITY_CHUNK: f32 = 42.0;
pub const BLAST_KIND_CITY_DUST: f32 = 43.0;
pub const BLAST_KIND_CITY_RUIN: f32 = 44.0;

// SAM launch and intercept particles (docs/sam-vfx.md).
pub const BLAST_KIND_SAM_NOZZLE: f32 = 45.0;
pub const BLAST_KIND_SAM_BACKBLAST: f32 = 46.0;
pub const BLAST_KIND_SAM_SPARK: f32 = 47.0;
pub const BLAST_KIND_SAM_FIREBALL: f32 = 48.0;
pub const BLAST_KIND_SAM_DEBRIS: f32 = 49.0;
pub const BLAST_KIND_SAM_SMOKE: f32 = 50.0;
pub const BLAST_KIND_SAM_VAPOR: f32 = 51.0;

// Annexation (docs/annex-vfx.md) and the attacker's Era weapon over the attack fire; the
// weapon's Era rides in `outer_radius` (docs/attack-themes.md).
pub const BLAST_KIND_ANNEX_PILLAR: f32 = 52.0;
pub const BLAST_KIND_ARMS_SHOT: f32 = 53.0;
pub const BLAST_KIND_ARMS_HIT: f32 = 54.0;
pub const BLAST_KIND_ARMS_UNIT: f32 = 55.0;

// A warship leaving its Port (docs/warship-launch-vfx.md).
pub const BLAST_KIND_LAUNCH_FOAM: f32 = 56.0;
pub const BLAST_KIND_LAUNCH_SPLASH: f32 = 57.0;
pub const BLAST_KIND_LAUNCH_DROP: f32 = 58.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct BlastGlobals {
    pub camera_pos: [f32; 2],
    pub zoom: f32,
    pub time: f32,
    pub screen_size: [f32; 2],
    pub board_y_scale: f32,
    /// 1 normally, 0 on Low graphics: the shader skips noise octaves and domain warp.
    pub detail: f32,
}

/// One localized blast instance rendered as an inscribed octagon (6 triangles).
/// Uploaded into an instanced vertex buffer (divisor = 1) — zero storage buffers,
/// compatible with WebGL2 / GLES 3.0 and native Vulkan/Metal.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, blade_macros::Vertex)]
pub struct BlastInstanceGpu {
    pub world_pos: [f32; 2],
    pub bound_radius: f32,
    pub inner_radius: f32,
    pub outer_radius: f32,
    pub age_secs: f32,
    pub expand_dur: f32,
    pub lifetime_secs: f32,
    pub kind: f32,
    pub seed: f32,
    /// Board height above the ground under `world_pos`, used only by the tabletop projection:
    /// effects in the air (a SAM intercept) sit where the drawn flight is, not on the terrain.
    pub lift: f32,
}

#[derive(blade_macros::ShaderData)]
struct BlastShaderData {
    globals: BlastGlobals,
}

pub struct BlastRenderer {
    pipeline: gpu::RenderPipeline,
    #[cfg(target_arch = "wasm32")]
    pipeline_ready: bool,
    ground_buffers: [gpu::Buffer; crate::RENDER_UPLOAD_RING_LEN],
    air_buffers: [gpu::Buffer; crate::RENDER_UPLOAD_RING_LEN],
    ground_slot: usize,
    air_slot: usize,
    ground_upload: Vec<BlastInstanceGpu>,
    air_upload: Vec<BlastInstanceGpu>,
}

impl BlastRenderer {
    pub fn new(context: &gpu::Context, surface_format: gpu::TextureFormat) -> Self {
        let shader = context.create_shader(gpu::ShaderDesc {
            source: include_str!("shaders/blast.wgsl"),
            naga_module: None,
        });
        assert_eq!(
            std::mem::size_of::<BlastGlobals>(),
            shader.get_struct_size("BlastGlobals") as usize,
            "BlastGlobals must match WGSL `struct BlastGlobals` uniform layout"
        );

        let layout = <BlastShaderData as gpu::ShaderData>::layout();
        let vertex_layout = <BlastInstanceGpu as gpu::Vertex>::layout();
        // Premultiplied: fs_main writes (rgb * a, a * (1 - additive)). Ordinary layers match the
        // old SrcAlpha blend exactly; fire can add light, smoke still covers.
        let blend = gpu::BlendState {
            color: gpu::BlendComponent {
                src_factor: gpu::BlendFactor::One,
                dst_factor: gpu::BlendFactor::OneMinusSrcAlpha,
                operation: gpu::BlendOperation::Add,
            },
            alpha: gpu::BlendComponent::OVER,
        };

        // Match the swapchain surface contract used by map.wgsl and mover_sprites.wgsl.
        let fragment_entry = if matches!(surface_format, gpu::TextureFormat::Rgba8Unorm) {
            "fs_main_srgb"
        } else {
            "fs_main"
        };

        let pipeline_desc = gpu::RenderPipelineDesc {
            name: "blast_pipeline",
            data_layouts: &[&layout],
            vertex: shader.at("vs_main"),
            vertex_fetches: &[gpu::VertexFetchState {
                layout: &vertex_layout,
                instanced: true,
            }],
            primitive: gpu::PrimitiveState::default(),
            depth_stencil: None,
            fragment: Some(shader.at(fragment_entry)),
            color_targets: &[gpu::ColorTargetState {
                format: surface_format,
                blend: Some(blend),
                write_mask: gpu::ColorWrites::default(),
            }],
            multisample_state: gpu::MultisampleState::default(),
        };
        #[cfg(target_arch = "wasm32")]
        let pipeline = context.create_render_pipeline_deferred(pipeline_desc);
        #[cfg(not(target_arch = "wasm32"))]
        let pipeline = context.create_render_pipeline(pipeline_desc);

        let buffer_size = (MAX_BLAST_INSTANCES * std::mem::size_of::<BlastInstanceGpu>()) as u64;
        let ground_buffers = std::array::from_fn(|_| {
            context.create_buffer(gpu::BufferDesc {
                name: "blast_ground_instances",
                size: buffer_size,
                memory: gpu::Memory::Upload,
            })
        });
        let air_buffers = std::array::from_fn(|_| {
            context.create_buffer(gpu::BufferDesc {
                name: "blast_air_instances",
                size: buffer_size,
                memory: gpu::Memory::Upload,
            })
        });

        Self {
            pipeline,
            #[cfg(target_arch = "wasm32")]
            pipeline_ready: false,
            ground_buffers,
            air_buffers,
            ground_slot: 0,
            air_slot: 0,
            ground_upload: Vec::with_capacity(16),
            air_upload: Vec::with_capacity(16),
        }
    }

    pub fn begin_frame(&mut self) {
        self.ground_upload.clear();
        self.air_upload.clear();
    }

    pub fn push_ground(&mut self, inst: BlastInstanceGpu) {
        if self.ground_upload.len() < MAX_BLAST_INSTANCES {
            self.ground_upload.push(inst);
        }
    }

    pub fn push_air(&mut self, inst: BlastInstanceGpu) {
        if self.air_upload.len() < MAX_BLAST_INSTANCES {
            self.air_upload.push(inst);
        }
    }

    pub fn project_tabletop(&mut self, tabletop: &crate::map_renderer::Tabletop) {
        for instance in self.ground_upload.iter_mut().chain(&mut self.air_upload) {
            let ground = tabletop.ground_height(instance.world_pos);
            instance.world_pos =
                tabletop.project_at_height(instance.world_pos, ground + instance.lift);
        }
    }

    pub fn ground_count(&self) -> u32 {
        self.ground_upload.len() as u32
    }

    pub fn air_count(&self) -> u32 {
        self.air_upload.len() as u32
    }

    fn pipeline_ready(&mut self, context: &gpu::Context) -> bool {
        #[cfg(target_arch = "wasm32")]
        {
            if !self.pipeline_ready {
                self.pipeline_ready = context.poll_render_pipeline(&mut self.pipeline);
            }
            self.pipeline_ready
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = context;
            true
        }
    }

    /// Draw scorched craters and cooling ember fissures UNDER movers and buildings.
    /// Returns immediately with zero GPU cost when no ground blasts are active.
    pub fn draw_ground(
        &mut self,
        encoder: &mut gpu::CommandEncoder,
        target_view: gpu::TextureView,
        globals: BlastGlobals,
        context: &gpu::Context,
    ) {
        if self.ground_upload.is_empty() || !self.pipeline_ready(context) {
            return;
        }
        self.ground_slot = (self.ground_slot + 1) % crate::RENDER_UPLOAD_RING_LEN;
        Self::draw_batch(
            "blast_ground_pass",
            &self.pipeline,
            self.ground_buffers[self.ground_slot],
            &self.ground_upload,
            encoder,
            target_view,
            globals,
            context,
        );
    }

    /// Draw aerial flashes, fireball fronts, shockwaves, embers, smoke, SAM airbursts,
    /// and building pops OVER movers and UNDER world nameplates.
    /// Returns immediately with zero GPU cost when no aerial blasts are active.
    pub fn draw_air(
        &mut self,
        encoder: &mut gpu::CommandEncoder,
        target_view: gpu::TextureView,
        globals: BlastGlobals,
        context: &gpu::Context,
    ) {
        if self.air_upload.is_empty() || !self.pipeline_ready(context) {
            return;
        }
        self.air_slot = (self.air_slot + 1) % crate::RENDER_UPLOAD_RING_LEN;
        Self::draw_batch(
            "blast_air_pass",
            &self.pipeline,
            self.air_buffers[self.air_slot],
            &self.air_upload,
            encoder,
            target_view,
            globals,
            context,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_batch(
        pass_name: &str,
        pipeline: &gpu::RenderPipeline,
        buffer: gpu::Buffer,
        instances: &[BlastInstanceGpu],
        encoder: &mut gpu::CommandEncoder,
        target_view: gpu::TextureView,
        globals: BlastGlobals,
        context: &gpu::Context,
    ) {
        let count = instances.len() as u32;
        if count == 0 {
            return;
        }
        let bytes = bytemuck::cast_slice(instances);
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.data(), bytes.len());
        }
        context.sync_buffer(buffer, 0, bytes.len() as u64);

        let mut pass = encoder.render(
            pass_name,
            gpu::RenderTargetSet {
                colors: &[gpu::RenderTarget {
                    view: target_view,
                    init_op: gpu::InitOp::Load,
                    finish_op: gpu::FinishOp::Store,
                }],
                depth_stencil: None,
            },
        );
        let data = BlastShaderData { globals };
        let mut rc = pass.with(pipeline);
        rc.bind(0, &data);
        rc.bind_vertex(0, buffer.at(0));
        rc.draw(0, VERTS_PER_OCTAGON, 0, count);
    }

    pub fn destroy(&mut self, render_ctx: &RenderContext) {
        render_ctx
            .context
            .destroy_render_pipeline(&mut self.pipeline);
        for buffer in self.ground_buffers {
            render_ctx.context.destroy_buffer(buffer);
        }
        for buffer in self.air_buffers {
            render_ctx.context.destroy_buffer(buffer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blast_gpu_structs_match_expected_alignment() {
        assert_eq!(std::mem::size_of::<BlastGlobals>(), 32);
        assert_eq!(std::mem::size_of::<BlastInstanceGpu>(), 44);
        assert_eq!(BLAST_KIND_ENTITY_DEATH, 10.0);
        if let Ok(context) = unsafe {
            gpu::Context::init(gpu::ContextDesc {
                presentation: false,
                ..Default::default()
            })
        } {
            let shader = context.create_shader(gpu::ShaderDesc {
                source: include_str!("shaders/blast.wgsl"),
                naga_module: None,
            });
            assert_eq!(
                std::mem::size_of::<BlastGlobals>(),
                shader.get_struct_size("BlastGlobals") as usize,
            );
            for format in [
                gpu::TextureFormat::Rgba8UnormSrgb,
                gpu::TextureFormat::Rgba8Unorm,
            ] {
                let mut renderer = BlastRenderer::new(&context, format);
                context.destroy_render_pipeline(&mut renderer.pipeline);
                for buffer in renderer.ground_buffers {
                    context.destroy_buffer(buffer);
                }
                for buffer in renderer.air_buffers {
                    context.destroy_buffer(buffer);
                }
            }
        }
    }
}
