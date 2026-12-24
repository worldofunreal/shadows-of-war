use super::TerrainImage;
use super::cpu_prep::{
    FRONTIER_WATER_NEIGHBOR, MapGlobals, PlayerColors, PlayerSkinStyles, frontier_flags,
    get_neighbors_8, playable_land, write_terrain_bake,
};
use super::crater::CraterRevealQueue;
use super::surface_detail::SurfaceDetail;
use super::tabletop::{Tabletop, TabletopVertex};
use crate::context::RenderContext;
use crate::text::FontAtlasTexture;
use blade_graphics as gpu;
use blade_macros::ShaderData;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(ShaderData)]
struct MapShaderData {
    globals: MapGlobals,
    player_colors: PlayerColors,
    player_skin_styles: PlayerSkinStyles,
    terrain_texture: gpu::TextureView,
    material_height_texture: gpu::TextureView,
    surface_grass: gpu::TextureView,
    surface_earth: gpu::TextureView,
    surface_rock: gpu::TextureView,
    surface_forest_floor: gpu::TextureView,
    surface_sampler: gpu::Sampler,
    owner_texture: gpu::TextureView,
    skin_texture: gpu::TextureView,
    terrain_art_texture: gpu::TextureView,
    terrain_tile_0_texture: gpu::TextureView,
    terrain_tile_1_texture: gpu::TextureView,
    terrain_tile_2_texture: gpu::TextureView,
    terrain_tile_3_texture: gpu::TextureView,
    skin_sampler: gpu::Sampler,
    clock_texture: gpu::TextureView,
    capture_texture: gpu::TextureView,
}

struct TabletopDraw {
    projection: Arc<Tabletop>,
    pipeline: gpu::RenderPipeline,
    vertices: gpu::Buffer,
    indices: gpu::Buffer,
    index_count: u32,
}

/// Baked (light, elevation) of the relief mesh, sampled by world overlays so
/// roads and other ground art share the terrain's hillshade and cast shadows.
struct ReliefGrid {
    texture: gpu::Texture,
    view: gpu::TextureView,
    // Kept until teardown: the copy runs at submit, after `upload_relief` returns.
    buffer: gpu::Buffer,
    uploaded: bool,
    step: [f32; 2],
    dims: [u32; 2],
}

#[derive(Clone, Copy)]
struct CaptureBatch {
    start: u64,
    /// How far past `start` its last tile begins to change: 0 unless a capture wave ran.
    lead: u64,
    /// When settling may begin. Never earlier than the previous batch's, so batches stay sorted.
    settle_from: u64,
    tiles_start: usize,
    tiles_end: usize,
}

#[derive(Clone, Copy)]
struct UploadSlot {
    buffer: gpu::Buffer,
    capacity: u64,
}

#[derive(Clone, Copy)]
enum DirtyTex {
    Owner,
    Clock,
    Capture,
}

#[derive(Clone, Copy)]
struct UploadRun {
    tex: DirtyTex,
    x0: u32,
    y0: u32,
    w: u32,
    h: u32,
    bpr: u32,
    staging_offset: u64,
}

#[derive(Clone, Copy)]
pub enum MapTerrainProfile {
    Procedural,
    Baked {
        territory_skins: bool,
        loading_preview: bool,
    },
}

pub struct MapRenderer {
    pub terrain_texture: gpu::Texture,
    pub terrain_view: gpu::TextureView,
    pub terrain_buffer: gpu::Buffer,
    material_height_texture: gpu::Texture,
    material_height_view: gpu::TextureView,
    surface_detail: SurfaceDetail,
    pub owner_texture: gpu::Texture,
    pub owner_view: gpu::TextureView,
    owner_cpu: Vec<u32>,
    skin_texture: gpu::Texture,
    skin_view: gpu::TextureView,
    skin_buffer: gpu::Buffer,
    skin_sampler: gpu::Sampler,
    terrain_art: Option<FontAtlasTexture>,
    terrain_art_key: Option<String>,
    terrain_tiles: Option<(String, Vec<FontAtlasTexture>)>,
    shader: gpu::Shader,
    flat_pipeline: Option<gpu::RenderPipeline>,
    #[cfg(target_arch = "wasm32")]
    pending_preview_pipeline: Option<(bool, gpu::RenderPipeline)>,
    tabletop: Option<TabletopDraw>,
    relief: Option<ReliefGrid>,
    surface_format: gpu::TextureFormat,
    pub width: u32,
    pub height: u32,
    blocks_x: u32,
    blocks_y: u32,
    pub lower_midlands: bool,
    pub terrain_profile: MapTerrainProfile,
    pub terrain: Vec<u8>,
    pub owners: Vec<u16>,
    /// Per-tile visual clocks (Rg32Uint): x = flash start tick (bit 31 = ability),
    /// y = tick the tile became hidden (0 = visible, `FADE_HIDDEN_SENTINEL` = dark
    /// from the first frame). Stored tightly in CPU memory (`width * height * 2` u32s)
    /// and copied into a 3-frame staging ring on dirty 2D blocks only.
    pub clock_texture: gpu::Texture,
    pub clock_view: gpu::TextureView,
    clock_cpu: Vec<u32>,
    pub clock_bytes_per_row: u32,
    pub dirty_clock_chunks: Vec<bool>,
    /// Per-tile conquest ramp (R32Uint): bits 0..15 = owner before the change,
    /// 16..31 = when it changed in `CAPTURE_UNITS_PER_TICK` units (wrapping). 0 = settled.
    capture_ramp_enabled: bool,
    capture_texture: gpu::Texture,
    capture_view: gpu::TextureView,
    capture_cpu: Vec<u32>,
    dirty_capture_chunks: Vec<bool>,
    /// Ramping tiles grouped by update so each batch stores its full-precision start once.
    /// Batches before `capture_batch_head` are already settled; tile IDs remain in order.
    capture_batches: Vec<CaptureBatch>,
    capture_batch_head: usize,
    capture_tiles: Vec<u32>,
    /// Seconds each annexed tile waits before it changes colour, for the next update only.
    capture_wave: HashMap<u32, f32>,
    expired_scratch: Vec<u32>,
    /// Current time in capture units modulo 2^16, mirrored into `MapGlobals`.
    pub capture_now: f32,
    pub flash_epoch: web_time::Instant,
    /// Tick used by the most recent update; mirrored into `MapGlobals` for the shader.
    pub flash_now_tick: u32,
    /// Conquest flash length in ticks; the fragment shader fades over it.
    pub flash_duration_ticks: f32,
    last_visible_blocks: Vec<u64>,
    pub terrain_bytes_per_row: u32,
    pub owner_bytes_per_row: u32,
    pub dirty_chunks: Vec<bool>,
    upload_ring: [UploadSlot; UPLOAD_RING_LEN],
    upload_ring_cursor: usize,
    upload_runs_scratch: Vec<UploadRun>,
    pub last_update: Option<web_time::Instant>,
    frontier_guide: Vec<u8>,
    crater_reveals: CraterRevealQueue,
    revealed_scratch: Vec<u32>,
    pack_stamp: Vec<u32>,
    current_pack_stamp: u32,
    last_update_stats: MapUpdateStats,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MapUpdateStats {
    pub owner_chunks: u32,
    pub clock_chunks: u32,
    pub capture_chunks: u32,
    pub full_upload: bool,
    pub active_capture_ramps: u32,
}

/// Visual clock rate for the GPU-side flash and fog-fade decay.
pub const FLASH_TICK_HZ: f64 = 64.0;
/// Conquest ramp resolution: one sim tick in capture units (the shader's ramp length).
const CAPTURE_UNITS_PER_TICK: u64 = 256;
/// Wait to settle finished capture ramps until an active tick (or 3.2s idle) so idle frames stay zero-upload.
const CAPTURE_EXPIRE_DELAY_UNITS: u64 = CAPTURE_UNITS_PER_TICK * 8;
const CAPTURE_FORCE_EXPIRE_UNITS: u64 = CAPTURE_UNITS_PER_TICK * 32;
/// Longest colour delay of an annexed tile; map.wgsl reads stamps this far ahead as future.
const CAPTURE_WAVE_MAX_UNITS: u64 = CAPTURE_UNITS_PER_TICK * 60;
/// 2D block size in texels: 64*4=256B (owner/capture) and 64*8=512B (clock) align rows to 256B
/// without setting UNPACK_ROW_LENGTH on interior spans.
const UPLOAD_BLOCK_W: u32 = 64;
const UPLOAD_BLOCK_H: u32 = 32;
const UPLOAD_RING_LEN: usize = 3;
const UPLOAD_RING_DEFAULT_CAPACITY: u64 = 1024 * 1024;
/// Owner texture bit 27: this tile or one of its 8 neighbors is still ramping.
const CAPTURE_NEAR_BIT: u32 = 1 << 27;
/// High bit of the flash texel marks a hero-ability flash (localized shader pulse).
const FLASH_ABILITY_BIT: u32 = 0x8000_0000;
/// Next bit marks an annexed tile: map.wgsl scorches it whoever took it (docs/annex-vfx.md).
const FLASH_ANNEX_BIT: u32 = 0x4000_0000;
/// Fade texel value for a tile that was already dark on the first frame: it must
/// not fade in when the map appears. Any real hidden tick is far below this.
const FADE_HIDDEN_SENTINEL: u32 = u32::MAX;

// Two rows of sixteen 64px cells. See rasterize-territory-skins.py.
const SKIN_ATLAS_SIZE: gpu::Extent = gpu::Extent {
    width: 1024,
    height: 128,
    depth: 1,
};
const SKIN_ATLAS: &[u8; 1024 * 128] = include_bytes!("territory_skins.r8");

impl MapRenderer {
    pub fn new(
        context: &gpu::Context,
        width: u32,
        height: u32,
        surface_format: gpu::TextureFormat,
        initial_terrain: &[u8],
        terrain_bake: sow_core::map_bake::TerrainBake,
        enable_surface_detail: bool,
        lower_midlands: bool,
        enable_capture_ramp: bool,
        terrain_profile: MapTerrainProfile,
    ) -> Self {
        // Rgba8Unorm: 4 bytes per texel, row alignment to 256 bytes
        let terrain_bytes_per_row = (width * 4 + 255) & !255;
        // R32Uint: 4 bytes per texel, row alignment to 256 bytes
        let owner_bytes_per_row = (width * 4 + 255) & !255;

        // --- Terrain texture (Rgba8Unorm, static) ---
        let terrain_texture = context.create_texture(gpu::TextureDesc {
            name: "terrain_map",
            format: gpu::TextureFormat::Rgba8Unorm,
            size: gpu::Extent {
                width,
                height,
                depth: 1,
            },
            dimension: gpu::TextureDimension::D2,
            array_layer_count: 1,
            mip_level_count: 1,
            sample_count: 1,
            usage: gpu::TextureUsage::COPY | gpu::TextureUsage::RESOURCE,
            external: None,
        });
        let terrain_view = context.create_texture_view(
            terrain_texture,
            gpu::TextureViewDesc {
                name: "terrain_map_view",
                format: gpu::TextureFormat::Rgba8Unorm,
                dimension: gpu::ViewDimension::D2,
                subresources: &gpu::TextureSubresources::default(),
            },
        );
        let (material_extent, material_stride) = material_height_layout(width, height);
        let material_height_texture = context.create_texture(gpu::TextureDesc {
            name: "material_height",
            format: gpu::TextureFormat::R8Unorm,
            size: material_extent,
            dimension: gpu::TextureDimension::D2,
            array_layer_count: 1,
            mip_level_count: 1,
            sample_count: 1,
            usage: gpu::TextureUsage::COPY | gpu::TextureUsage::RESOURCE,
            external: None,
        });
        let material_height_view = context.create_texture_view(
            material_height_texture,
            gpu::TextureViewDesc {
                name: "material_height_view",
                format: gpu::TextureFormat::R8Unorm,
                dimension: gpu::ViewDimension::D2,
                subresources: &gpu::TextureSubresources::default(),
            },
        );
        let terrain_total = (terrain_bytes_per_row * height) as usize;
        let material_total = (material_stride * material_extent.height) as usize;
        let terrain_buffer = context.create_buffer(gpu::BufferDesc {
            name: "terrain_raw",
            size: (terrain_total + material_total) as u64,
            memory: gpu::Memory::Upload,
        });

        let total = (width * height) as usize;

        // Terrain bytes, normal components, and signed shore distance share one RGBA8 texture.
        let terrain_ptr = terrain_buffer.data();
        let terrain_bytes =
            unsafe { std::slice::from_raw_parts_mut(terrain_ptr, terrain_total + material_total) };
        let (terrain_slice, material_rows) = terrain_bytes.split_at_mut(terrain_total);
        write_terrain_bake(
            &terrain_bake,
            width,
            height,
            terrain_bytes_per_row,
            terrain_slice,
            material_rows,
            material_stride as usize,
        );
        context.sync_buffer(terrain_buffer, 0, terrain_buffer.size());

        // --- Owner texture (R32Uint, dynamic) ---
        // Bits 0..15 = owner ID, 16..23 = contour support, 24..26 = border/water/land.
        let owner_texture = context.create_texture(gpu::TextureDesc {
            name: "owner_map",
            format: gpu::TextureFormat::R32Uint,
            size: gpu::Extent {
                width,
                height,
                depth: 1,
            },
            dimension: gpu::TextureDimension::D2,
            array_layer_count: 1,
            mip_level_count: 1,
            sample_count: 1,
            usage: gpu::TextureUsage::COPY | gpu::TextureUsage::RESOURCE,
            external: None,
        });
        let owner_view = context.create_texture_view(
            owner_texture,
            gpu::TextureViewDesc {
                name: "owner_map_view",
                format: gpu::TextureFormat::R32Uint,
                dimension: gpu::ViewDimension::D2,
                subresources: &gpu::TextureSubresources::default(),
            },
        );

        let skin_texture = context.create_texture(gpu::TextureDesc {
            name: "territory_skins",
            format: gpu::TextureFormat::R8Unorm,
            size: SKIN_ATLAS_SIZE,
            dimension: gpu::TextureDimension::D2,
            array_layer_count: 1,
            mip_level_count: 1,
            sample_count: 1,
            usage: gpu::TextureUsage::COPY | gpu::TextureUsage::RESOURCE,
            external: None,
        });
        let skin_view = context.create_texture_view(
            skin_texture,
            gpu::TextureViewDesc {
                name: "territory_skins_view",
                format: gpu::TextureFormat::R8Unorm,
                dimension: gpu::ViewDimension::D2,
                subresources: &gpu::TextureSubresources::default(),
            },
        );
        let skin_buffer = context.create_buffer(gpu::BufferDesc {
            name: "territory_skins_upload",
            size: SKIN_ATLAS.len() as u64,
            memory: gpu::Memory::Upload,
        });
        unsafe {
            std::ptr::copy_nonoverlapping(
                SKIN_ATLAS.as_ptr(),
                skin_buffer.data(),
                SKIN_ATLAS.len(),
            );
        }
        context.sync_buffer(skin_buffer, 0, skin_buffer.size());
        let skin_sampler = context.create_sampler(gpu::SamplerDesc {
            name: "territory_skins_sampler",
            min_filter: gpu::FilterMode::Linear,
            mag_filter: gpu::FilterMode::Linear,
            ..Default::default()
        });
        // --- Shader & pipeline ---
        let mut source =
            crate::shader_params::prepare_shader("MAP_", include_str!("../shaders/map.wgsl"));
        // Blade assigns bindings after creating the module, so use WGSL constants here rather
        // than Naga pipeline overrides, which require bindings to be assigned already.
        let (generate_relief, territory_skins) = match terrain_profile {
            MapTerrainProfile::Procedural => (true, true),
            MapTerrainProfile::Baked {
                territory_skins, ..
            } => (false, territory_skins),
        };
        for (name, enabled) in [
            ("GENERATE_RELIEF", generate_relief),
            ("TERRITORY_SKINS", territory_skins),
            ("SURFACE_DETAIL", enable_surface_detail),
        ] {
            if !enabled {
                let declaration = format!("const {name}: bool = true;");
                assert!(
                    source.contains(&declaration),
                    "missing map shader constant {name}"
                );
                source = source.replacen(&declaration, &format!("const {name}: bool = false;"), 1);
            }
        }
        let shader = context.create_shader(gpu::ShaderDesc {
            source: &source,
            naga_module: None,
        });
        assert_eq!(
            std::mem::size_of::<MapGlobals>(),
            shader.get_struct_size("Globals") as usize,
            "MapGlobals must match WGSL `struct Globals` uniform layout"
        );
        assert_eq!(
            std::mem::size_of::<PlayerColors>(),
            shader.get_struct_size("PlayerColors") as usize,
            "PlayerColors must match WGSL `struct PlayerColors` uniform layout"
        );
        assert_eq!(
            std::mem::size_of::<PlayerSkinStyles>(),
            shader.get_struct_size("PlayerSkinStyles") as usize,
            "PlayerSkinStyles must match WGSL `struct PlayerSkinStyles` uniform layout"
        );

        let blocks_x = width.div_ceil(UPLOAD_BLOCK_W).max(1);
        let blocks_y = height.div_ceil(UPLOAD_BLOCK_H).max(1);
        let num_blocks = (blocks_x * blocks_y) as usize;

        // Per-tile visual clocks (Rg32Uint): x = flash start tick, y = fog hidden
        // tick. 8 bytes per texel. Ticks are full u32 so a tile that stays hidden
        // for a whole match never wraps back to "visible".
        let clock_bytes_per_row = (width * 8 + 255) & !255;
        let clock_texture = context.create_texture(gpu::TextureDesc {
            name: "tile_clocks",
            format: gpu::TextureFormat::Rg32Uint,
            size: gpu::Extent {
                width,
                height,
                depth: 1,
            },
            dimension: gpu::TextureDimension::D2,
            array_layer_count: 1,
            mip_level_count: 1,
            sample_count: 1,
            usage: gpu::TextureUsage::COPY | gpu::TextureUsage::RESOURCE,
            external: None,
        });
        let clock_view = context.create_texture_view(
            clock_texture,
            gpu::TextureViewDesc {
                name: "tile_clocks_view",
                format: gpu::TextureFormat::Rg32Uint,
                dimension: gpu::ViewDimension::D2,
                subresources: &gpu::TextureSubresources::default(),
            },
        );

        let capture_extent = if enable_capture_ramp {
            gpu::Extent {
                width,
                height,
                depth: 1,
            }
        } else {
            gpu::Extent {
                width: 1,
                height: 1,
                depth: 1,
            }
        };
        let capture_texture = context.create_texture(gpu::TextureDesc {
            name: "tile_captures",
            format: gpu::TextureFormat::R32Uint,
            size: capture_extent,
            dimension: gpu::TextureDimension::D2,
            array_layer_count: 1,
            mip_level_count: 1,
            sample_count: 1,
            usage: gpu::TextureUsage::COPY | gpu::TextureUsage::RESOURCE,
            external: None,
        });
        let capture_view = context.create_texture_view(
            capture_texture,
            gpu::TextureViewDesc {
                name: "tile_captures_view",
                format: gpu::TextureFormat::R32Uint,
                dimension: gpu::ViewDimension::D2,
                subresources: &gpu::TextureSubresources::default(),
            },
        );

        let init_strip_rows = UPLOAD_BLOCK_H.min(height.max(1));
        let slot0_capacity =
            u64::from(clock_bytes_per_row.max(owner_bytes_per_row) * init_strip_rows)
                .max(UPLOAD_RING_DEFAULT_CAPACITY);
        let upload_ring = std::array::from_fn(|slot_idx| {
            let capacity = if slot_idx == 0 {
                slot0_capacity
            } else {
                UPLOAD_RING_DEFAULT_CAPACITY
            };
            let buffer = context.create_buffer(gpu::BufferDesc {
                name: "map_upload_staging",
                size: capacity,
                memory: gpu::Memory::Upload,
            });
            if slot_idx == 0 {
                // Zeroed once for `upload_terrain` strip copies into clock/capture textures.
                unsafe { std::ptr::write_bytes(buffer.data(), 0, capacity as usize) };
                context.sync_buffer(buffer, 0, capacity);
            }
            UploadSlot { buffer, capacity }
        });

        Self {
            terrain_texture,
            terrain_view,
            terrain_buffer,
            material_height_texture,
            material_height_view,
            surface_detail: SurfaceDetail::new(context, enable_surface_detail),
            owner_texture,
            owner_view,
            owner_cpu: vec![0; total],
            skin_texture,
            skin_view,
            skin_buffer,
            skin_sampler,
            terrain_art: None,
            terrain_art_key: None,
            terrain_tiles: None,
            shader,
            flat_pipeline: None,
            #[cfg(target_arch = "wasm32")]
            pending_preview_pipeline: None,
            tabletop: None,
            relief: None,
            surface_format,
            width,
            height,
            blocks_x,
            blocks_y,
            lower_midlands,
            terrain_profile,
            terrain: initial_terrain.to_vec(),
            owners: vec![0; total],
            capture_ramp_enabled: enable_capture_ramp,
            capture_texture,
            capture_view,
            capture_cpu: if enable_capture_ramp {
                vec![0; total]
            } else {
                Vec::new()
            },
            dirty_capture_chunks: if enable_capture_ramp {
                vec![false; num_blocks]
            } else {
                Vec::new()
            },
            capture_batches: Vec::new(),
            capture_batch_head: 0,
            capture_tiles: Vec::new(),
            capture_wave: HashMap::new(),
            expired_scratch: Vec::new(),
            capture_now: 0.0,
            clock_texture,
            clock_view,
            clock_cpu: vec![0; total * 2],
            clock_bytes_per_row,
            dirty_clock_chunks: vec![false; num_blocks],
            flash_epoch: web_time::Instant::now(),
            flash_now_tick: 0,
            flash_duration_ticks: 1.0,
            last_visible_blocks: Vec::new(),
            terrain_bytes_per_row,
            owner_bytes_per_row,
            dirty_chunks: vec![false; num_blocks],
            upload_ring,
            upload_ring_cursor: 1,
            upload_runs_scratch: Vec::with_capacity(64),
            last_update: None,
            frontier_guide: terrain_bake.frontier_guide,
            crater_reveals: CraterRevealQueue::new(),
            revealed_scratch: Vec::new(),
            pack_stamp: vec![0; total],
            current_pack_stamp: 0,
            last_update_stats: MapUpdateStats::default(),
        }
    }

    pub fn last_update_stats(&self) -> MapUpdateStats {
        self.last_update_stats
    }

    fn pipeline(
        context: &gpu::Context,
        shader: &gpu::Shader,
        surface_format: gpu::TextureFormat,
        vertex_entry: &str,
        vertex_fetches: &[gpu::VertexFetchState<'_>],
        loading_preview: bool,
        defer: bool,
    ) -> gpu::RenderPipeline {
        let layout = <MapShaderData as gpu::ShaderData>::layout();
        // Fragment entry contract: Linear swapchains use `fs_main`; plain UNORM (wasm WebGL
        // canvas) uses `fs_main_srgb`. Match on the Blade surface format.
        let fragment_entry = if loading_preview {
            if matches!(surface_format, gpu::TextureFormat::Rgba8Unorm) {
                "fs_baked_preview_srgb"
            } else {
                "fs_baked_preview"
            }
        } else if matches!(surface_format, gpu::TextureFormat::Rgba8Unorm) {
            "fs_main_srgb"
        } else {
            "fs_main"
        };
        let desc = gpu::RenderPipelineDesc {
            name: "map_pipeline",
            data_layouts: &[&layout],
            vertex: shader.at(vertex_entry),
            vertex_fetches,
            primitive: gpu::PrimitiveState {
                topology: gpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            fragment: Some(shader.at(fragment_entry)),
            color_targets: &[gpu::ColorTargetState {
                format: surface_format,
                blend: None,
                write_mask: gpu::ColorWrites::default(),
            }],
            multisample_state: gpu::MultisampleState::default(),
        };
        #[cfg(target_arch = "wasm32")]
        if defer {
            return context.create_render_pipeline_deferred(desc);
        }
        let _ = defer;
        context.create_render_pipeline(desc)
    }

    pub fn ensure_flat_pipeline(&mut self, context: &gpu::Context) -> &gpu::RenderPipeline {
        let surface_format = self.surface_format;
        let shader = &self.shader;
        let loading_preview = matches!(
            self.terrain_profile,
            MapTerrainProfile::Baked {
                loading_preview: true,
                ..
            }
        );
        self.flat_pipeline.get_or_insert_with(|| {
            Self::pipeline(
                context,
                shader,
                surface_format,
                "vs_main",
                &[],
                loading_preview,
                false,
            )
        })
    }

    pub fn loading_preview(&self) -> bool {
        matches!(
            self.terrain_profile,
            MapTerrainProfile::Baked {
                loading_preview: true,
                ..
            }
        )
    }

    #[cfg(target_arch = "wasm32")]
    pub fn finish_loading_preview(&mut self, context: &gpu::Context, tabletop: bool) {
        let MapTerrainProfile::Baked {
            territory_skins,
            loading_preview: true,
        } = self.terrain_profile
        else {
            return;
        };
        if self
            .pending_preview_pipeline
            .as_ref()
            .is_some_and(|(mode, _)| *mode != tabletop)
            && let Some((_, mut pending)) = self.pending_preview_pipeline.take()
        {
            context.destroy_render_pipeline(&mut pending);
        }
        let (_, pending) = self.pending_preview_pipeline.get_or_insert_with(|| {
            let layout = <TabletopVertex as gpu::Vertex>::layout();
            let vertex_fetch = [gpu::VertexFetchState {
                layout: &layout,
                instanced: false,
            }];
            (
                tabletop,
                Self::pipeline(
                    context,
                    &self.shader,
                    self.surface_format,
                    if tabletop { "vs_tabletop" } else { "vs_main" },
                    if tabletop { &vertex_fetch } else { &[] },
                    false,
                    true,
                ),
            )
        });
        if !context.poll_render_pipeline(pending) {
            return;
        }
        let (_, pipeline) = self.pending_preview_pipeline.take().unwrap();
        self.terrain_profile = MapTerrainProfile::Baked {
            territory_skins,
            loading_preview: false,
        };
        if let Some(mut preview) = self.flat_pipeline.take() {
            context.destroy_render_pipeline(&mut preview);
        }
        if tabletop {
            self.tabletop_projection_with_pipeline(context, Some(pipeline));
        } else {
            self.flat_pipeline = Some(pipeline);
        }
    }

    pub fn tabletop_projection(&mut self, context: &gpu::Context) -> Arc<Tabletop> {
        self.tabletop_projection_with_pipeline(context, None)
    }

    fn tabletop_projection_with_pipeline(
        &mut self,
        context: &gpu::Context,
        pipeline: Option<gpu::RenderPipeline>,
    ) -> Arc<Tabletop> {
        let draw = self.tabletop.get_or_insert_with(|| {
            let projection = Arc::new(Tabletop::new(
                self.width,
                self.height,
                &self.terrain,
                self.lower_midlands,
            ));
            let (vertices, indices) = projection.mesh();
            let upload = |name, bytes: &[u8]| {
                let buffer = context.create_buffer(gpu::BufferDesc {
                    name,
                    size: bytes.len() as u64,
                    memory: gpu::Memory::Upload,
                });
                // Upload buffers are host-mapped by Blade.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        bytes.as_ptr(),
                        buffer.data().cast(),
                        bytes.len(),
                    );
                }
                context.sync_buffer(buffer, 0, buffer.size());
                buffer
            };
            let pipeline = pipeline.unwrap_or_else(|| {
                Self::pipeline(
                    context,
                    &self.shader,
                    self.surface_format,
                    "vs_tabletop",
                    &[gpu::VertexFetchState {
                        layout: &<TabletopVertex as gpu::Vertex>::layout(),
                        instanced: false,
                    }],
                    false,
                    false,
                )
            });
            TabletopDraw {
                projection,
                pipeline,
                vertices: upload("tabletop_vertices", bytemuck::cast_slice(&vertices)),
                indices: upload("tabletop_index_buffer", bytemuck::cast_slice(&indices)),
                index_count: indices.len() as u32,
            }
        });
        let projection = Arc::clone(&draw.projection);
        if self.relief.is_none() {
            let (grid, gw, gh) = projection.relief_lighting_grid();
            let bytes_per_row = (gw * 4 + 255) & !255;
            let mut bytes = vec![0u8; (bytes_per_row * gh) as usize];
            for (i, factors) in grid.iter().enumerate() {
                let row = i as u32 / gw;
                let col = i as u32 % gw;
                let o = (row * bytes_per_row + col * 4) as usize;
                bytes[o..o + 4].copy_from_slice(factors);
            }
            let texture = context.create_texture(gpu::TextureDesc {
                name: "relief_light_grid",
                format: gpu::TextureFormat::Rgba8Unorm,
                size: gpu::Extent {
                    width: gw,
                    height: gh,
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
                texture,
                gpu::TextureViewDesc {
                    name: "relief_light_grid_view",
                    format: gpu::TextureFormat::Rgba8Unorm,
                    dimension: gpu::ViewDimension::D2,
                    subresources: &gpu::TextureSubresources::default(),
                },
            );
            let buffer = context.create_buffer(gpu::BufferDesc {
                name: "relief_light_grid_buffer",
                size: bytes.len() as u64,
                memory: gpu::Memory::Upload,
            });
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.data().cast(), bytes.len());
            }
            context.sync_buffer(buffer, 0, buffer.size());
            self.relief = Some(ReliefGrid {
                texture,
                view,
                buffer,
                uploaded: false,
                step: [
                    self.width as f32 / (gw - 1) as f32,
                    self.height as f32 / (gh - 1) as f32,
                ],
                dims: [gw, gh],
            });
        }
        projection
    }

    /// (view, world units per grid cell) of the baked relief light, once the
    /// tabletop mesh exists. World overlays sample it to match terrain lighting.
    pub fn relief_view(&self) -> Option<(gpu::TextureView, [f32; 2])> {
        self.relief.as_ref().map(|r| (r.view, r.step))
    }

    /// Upload the baked relief grid once. Safe to call every frame.
    pub fn upload_relief(&mut self, encoder: &mut gpu::CommandEncoder) {
        let Some(relief) = self.relief.as_mut().filter(|relief| !relief.uploaded) else {
            return;
        };
        relief.uploaded = true;
        let [gw, gh] = relief.dims;
        encoder.init_texture(relief.texture);
        let mut transfer = encoder.transfer("relief_grid_upload");
        transfer.copy_buffer_to_texture(
            relief.buffer.into(),
            (gw * 4 + 255) & !255,
            relief.texture.into(),
            gpu::Extent {
                width: gw,
                height: gh,
                depth: 1,
            },
        );
    }

    /// Queue an outward-expanding visual reveal for a newly detonated nuke crater.
    /// Authoritative `self.owners` still updates immediately on the detonation tick.
    pub fn enqueue_crater_reveal(
        &mut self,
        cx: u32,
        cy: u32,
        inner_radius: u32,
        duration: f32,
        now: web_time::Instant,
    ) {
        self.crater_reveals
            .enqueue(cx, cy, inner_radius, duration, now, self.width, self.height);
    }

    /// Annexed tiles change colour as the closing fire reaches them (docs/annex-vfx.md).
    /// Call before the update that receives them as dirty; `self.owners` is not delayed.
    pub fn stage_capture_wave(&mut self, wave: impl IntoIterator<Item = (u32, f32)>) {
        self.capture_wave.extend(wave);
    }

    /// Upload static terrain texture once. Call after creating the command encoder.
    pub fn upload_terrain(&self, encoder: &mut gpu::CommandEncoder) {
        self.surface_detail.upload(encoder);
        encoder.init_texture(self.skin_texture);
        encoder.init_texture(self.clock_texture);
        encoder.init_texture(self.capture_texture);
        let src_piece: gpu::BufferPiece = self.terrain_buffer.into();
        let dst_piece: gpu::TexturePiece = self.terrain_texture.into();
        let mut transfer = encoder.transfer("terrain_upload");
        transfer.copy_buffer_to_texture(
            src_piece,
            self.terrain_bytes_per_row,
            dst_piece,
            gpu::Extent {
                width: self.width,
                height: self.height,
                depth: 1,
            },
        );
        let (material_extent, material_stride) = material_height_layout(self.width, self.height);
        let material_offset = u64::from(self.terrain_bytes_per_row) * u64::from(self.height);
        transfer.copy_buffer_to_texture(
            self.terrain_buffer.at(material_offset),
            material_stride,
            self.material_height_texture.into(),
            material_extent,
        );
        transfer.copy_buffer_to_texture(
            self.skin_buffer.into(),
            SKIN_ATLAS_SIZE.width,
            self.skin_texture.into(),
            SKIN_ATLAS_SIZE,
        );
        let zero_src: gpu::BufferPiece = self.upload_ring[0].buffer.into();
        for y in (0..self.height).step_by(UPLOAD_BLOCK_H as usize) {
            let strip_h = UPLOAD_BLOCK_H.min(self.height - y);
            let mut clock_dst: gpu::TexturePiece = self.clock_texture.into();
            clock_dst.origin = [0, y, 0];
            transfer.copy_buffer_to_texture(
                zero_src,
                self.clock_bytes_per_row,
                clock_dst,
                gpu::Extent {
                    width: self.width,
                    height: strip_h,
                    depth: 1,
                },
            );
            if self.capture_ramp_enabled {
                let mut capture_dst: gpu::TexturePiece = self.capture_texture.into();
                capture_dst.origin = [0, y, 0];
                transfer.copy_buffer_to_texture(
                    zero_src,
                    self.owner_bytes_per_row,
                    capture_dst,
                    gpu::Extent {
                        width: self.width,
                        height: strip_h,
                        depth: 1,
                    },
                );
            }
        }
        if !self.capture_ramp_enabled {
            transfer.copy_buffer_to_texture(
                zero_src,
                4,
                self.capture_texture.into(),
                gpu::Extent {
                    width: 1,
                    height: 1,
                    depth: 1,
                },
            );
        }
    }

    /// Repack the resident terrain upload bytes when a lost GPU surface is recreated.
    pub fn terrain_bake_copy(&self) -> sow_core::map_bake::TerrainBake {
        let (material_extent, material_stride) = material_height_layout(self.width, self.height);
        let terrain_total = (self.terrain_bytes_per_row * self.height) as usize;
        let material_total = (material_stride * material_extent.height) as usize;
        let bytes = unsafe {
            std::slice::from_raw_parts(self.terrain_buffer.data(), terrain_total + material_total)
        };
        let (terrain_rows, material_rows) = bytes.split_at(terrain_total);
        let (w, h) = (self.width as usize, self.height as usize);
        let mut rgba = vec![0; w * h * 4];
        for y in 0..h {
            let src = y * self.terrain_bytes_per_row as usize;
            let dst = y * w * 4;
            rgba[dst..dst + w * 4].copy_from_slice(&terrain_rows[src..src + w * 4]);
        }
        let material_width = w.div_ceil(2);
        let mut material_height = vec![0; material_width * h.div_ceil(2)];
        for y in 0..h.div_ceil(2) {
            let src = y * material_stride as usize;
            let dst = y * material_width;
            material_height[dst..dst + material_width]
                .copy_from_slice(&material_rows[src..src + material_width]);
        }
        sow_core::map_bake::TerrainBake {
            rgba,
            material_height,
            frontier_guide: self.frontier_guide.clone(),
        }
    }

    pub fn capture_ramp_enabled(&self) -> bool {
        self.capture_ramp_enabled
    }

    pub fn surface_detail_enabled(&self) -> bool {
        self.surface_detail.enabled
    }

    fn upload_terrain_image(
        context: &gpu::Context,
        encoder: &mut gpu::CommandEncoder,
        image: &TerrainImage,
        name: &str,
    ) -> FontAtlasTexture {
        let format = gpu::TextureFormat::Rgba8Unorm;
        #[cfg(target_arch = "wasm32")]
        {
            let _ = encoder;
            FontAtlasTexture::from_image_bitmap(context, image, name, format)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let texture = FontAtlasTexture::from_rgba(context, image, name, format);
            encoder.init_texture(texture.texture);
            texture.upload(encoder, context);
            texture
        }
    }

    /// Upload the baked terrain art once per map key.
    pub fn load_terrain_art(
        &mut self,
        context: &gpu::Context,
        encoder: &mut gpu::CommandEncoder,
        key: &str,
        art: &TerrainImage,
    ) {
        if self.terrain_art.is_some() && self.terrain_art_key.as_deref() == Some(key) {
            return;
        }
        if let Some(previous) = self.terrain_art.take() {
            previous.destroy(context);
        }
        self.terrain_art = Some(Self::upload_terrain_image(
            context,
            encoder,
            art,
            "terrain_art",
        ));
        self.terrain_art_key = Some(key.to_string());
    }

    /// Upload at most one tile per frame. The overview remains active until the set is ready.
    pub fn load_terrain_tiles(
        &mut self,
        context: &gpu::Context,
        encoder: &mut gpu::CommandEncoder,
        key: &str,
        tiles: &[TerrainImage],
    ) -> bool {
        if self
            .terrain_tiles
            .as_ref()
            .is_some_and(|(loaded_key, _)| loaded_key != key)
        {
            self.clear_terrain_tiles(context);
        }
        let (_, textures) = self
            .terrain_tiles
            .get_or_insert_with(|| (key.to_owned(), Vec::new()));
        if let Some(tile) = tiles.get(textures.len()) {
            textures.push(Self::upload_terrain_image(
                context,
                encoder,
                tile,
                "terrain_tile",
            ));
        }
        textures.len() == 4
    }

    pub fn clear_terrain_tiles(&mut self, context: &gpu::Context) {
        if let Some((_, tiles)) = self.terrain_tiles.take() {
            for tile in tiles {
                tile.destroy(context);
            }
        }
    }

    /// Write dirty ownership tiles to the upload buffer and copy to GPU.
    /// `tick_secs` is the sim tick length: each conquest blends in over that span.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        encoder: &mut gpu::CommandEncoder,
        context: &gpu::Context,
        dirty_tiles: &[sow_core::protocol::DirtyTile],
        conquest_duration: f32,
        tick_secs: f32,
        my_player_id: u16,
        visible: &sow_core::bitset::DenseBitSet,
        force_full_upload: bool,
        camera_zoom: f32,
        capture_ramp_min_zoom: f32,
    ) {
        let now = web_time::Instant::now();
        // The first update loads the whole map cleanly, and macro views skip sub-pixel ramps.
        let has_prev = self.last_update.replace(now).is_some();
        let ramp = self.capture_ramp_enabled && has_prev && camera_zoom >= capture_ramp_min_zoom;
        let now_tick = self.tick_at(now);
        let capture_units = now.duration_since(self.flash_epoch).as_secs_f64()
            / f64::from(tick_secs.max(0.001))
            * CAPTURE_UNITS_PER_TICK as f64;
        self.capture_now = capture_units.rem_euclid(65536.0) as f32;
        let capture_unit = capture_units as u64;
        self.flash_now_tick = now_tick;
        // The shader fades a flash over this many ticks of the shared clock.
        self.flash_duration_ticks =
            (conquest_duration.max(0.05) * FLASH_TICK_HZ as f32).clamp(1.0, 30_000.0);

        let total = (self.width * self.height) as usize;
        let width = self.width;
        let height = self.height;
        let blocks_x = self.blocks_x;
        let blocks_y = self.blocks_y;
        let capture_ramp_enabled = self.capture_ramp_enabled;

        // Split borrows cleanly across CPU mirrors and scratch buffers.
        let slice = &mut self.owner_cpu;
        let clock = &mut self.clock_cpu;
        let capture = &mut self.capture_cpu;

        // Defer clearing finished capture ramps until an active tick (or idle timeout),
        // keeping idle render frames free of chunk repacking and GPU uploads. The shader
        // clamps age/256 to 1.0 for ~25s, so delaying settlement changes zero pixels.
        self.expired_scratch.clear();
        let expire_ready = self
            .capture_batches
            .get(self.capture_batch_head)
            .is_some_and(|oldest| {
                (!dirty_tiles.is_empty()
                    && capture_unit >= oldest.settle_from + CAPTURE_EXPIRE_DELAY_UNITS)
                    || capture_unit >= oldest.settle_from + CAPTURE_FORCE_EXPIRE_UNITS
            });
        if expire_ready {
            let expire_cutoff = if !dirty_tiles.is_empty() {
                CAPTURE_EXPIRE_DELAY_UNITS
            } else {
                CAPTURE_FORCE_EXPIRE_UNITS
            };
            let expired_batches = self.capture_batches[self.capture_batch_head..]
                .partition_point(|batch| capture_unit >= batch.settle_from + expire_cutoff);
            let expired_count = self.capture_batches
                [self.capture_batch_head..self.capture_batch_head + expired_batches]
                .iter()
                .fold(0usize, |count, batch| {
                    count.saturating_add(batch.tiles_end - batch.tiles_start)
                });
            self.expired_scratch.reserve(expired_count);
            while let Some(batch) = self.capture_batches.get(self.capture_batch_head).copied() {
                if capture_unit < batch.settle_from + expire_cutoff {
                    break;
                }
                self.capture_batch_head += 1;
                for tile_idx in batch.tiles_start..batch.tiles_end {
                    let tile = self.capture_tiles[tile_idx];
                    let dst = tile as usize;
                    if stamp_in_batch(capture[dst] >> 16, batch) {
                        capture[dst] = 0;
                        mark_dirty_block(&mut self.dirty_capture_chunks, tile, width, blocks_x);
                        self.expired_scratch.push(tile);
                    }
                }
            }
            if self.capture_batch_head == self.capture_batches.len() {
                self.capture_batches.clear();
                self.capture_batch_head = 0;
                self.capture_tiles.clear();
            }
        }

        // Pack owner + border/water/land flags into `owner_cpu`. Flash and fog fade
        // live in their own textures, so a tile that is merely darkening is never
        // repacked or re-uploaded. Uses visual owners only while a nuke crater is
        // expanding (0 idle cost). Bit 27 sends a ramping neighborhood down the contour path.
        let terrain = &self.terrain;
        let terrain_guide = &self.frontier_guide;
        let pack = |slice: &mut [u32],
                    capture: &[u32],
                    owners: &[u16],
                    crater_reveals: &CraterRevealQueue,
                    capture_ramps_active: bool,
                    tile_idx: u32| {
            let i = tile_idx as usize;
            let x = tile_idx % width;
            let y = tile_idx / width;
            let reveal_active = crater_reveals.is_active();
            let owner_at = |n| {
                if reveal_active {
                    crater_reveals.visual_owner(n, owners, width)
                } else {
                    owners[n as usize]
                }
            };
            let owner = owner_at(tile_idx);
            let guide = terrain_guide[i];
            let mut val = u32::from(owner);
            if playable_land(terrain[i]) {
                val |= (1 << 26)
                    | frontier_flags(tile_idx, owner, owner_at, terrain, guide, width, height);
            }
            val |= u32::from(guide & FRONTIER_WATER_NEIGHBOR != 0) << 25;
            let (x0, x1) = (x.saturating_sub(1), (x + 1).min(width - 1));
            let (y0, y1) = (y.saturating_sub(1), (y + 1).min(height - 1));
            if capture_ramp_enabled
                && capture_ramps_active
                && (y0..=y1).any(|ny| {
                    let row = (ny * width) as usize;
                    capture[row + x0 as usize..=row + x1 as usize]
                        .iter()
                        .any(|&c| c != 0)
                })
            {
                val |= CAPTURE_NEAR_BIT;
            }
            slice[i] = val;
        };

        // Pre-apply dirty tiles to self.owners, start their conquest ramp and flash at
        // the start so both the full upload path and decay updates use the correct owners.
        let capture_tiles_start = self.capture_tiles.len();
        if ramp {
            self.capture_batches.reserve(1);
            self.capture_tiles.reserve(dirty_tiles.len());
        }
        let mut capture_lead = 0;
        for dt in dirty_tiles {
            let i = dt.index as usize;
            if i >= total {
                continue;
            }
            let wave = if self.capture_wave.is_empty() {
                None
            } else {
                self.capture_wave.get(&dt.index).copied()
            };
            let old_owner = self.owners[i];
            if old_owner != dt.new_owner {
                let held_for_crater = self.crater_reveals.intercept_dirty_tile(
                    dt.index,
                    old_owner,
                    dt.new_owner,
                    width,
                );
                if ramp && !held_for_crater {
                    let lead = wave.map_or(0, |delay| {
                        let units = delay / tick_secs.max(0.001) * CAPTURE_UNITS_PER_TICK as f32;
                        (units as u64).min(CAPTURE_WAVE_MAX_UNITS)
                    });
                    capture_lead = capture_lead.max(lead);
                    capture[i] =
                        (capture_stamp(capture_unit + lead) << 16) | u32::from(old_owner);
                    mark_dirty_block(&mut self.dirty_capture_chunks, dt.index, width, blocks_x);
                    self.capture_tiles.push(dt.index);
                }
                if !held_for_crater
                    && conquest_involves_player(old_owner, dt.new_owner, my_player_id)
                {
                    start_flash_at(
                        clock,
                        &mut self.dirty_clock_chunks,
                        dt.index,
                        now_tick + (wave.unwrap_or(0.0) * FLASH_TICK_HZ as f32) as u32,
                        if wave.is_some() { FLASH_ANNEX_BIT } else { 0 },
                        width,
                        blocks_x,
                    );
                }
                self.owners[i] = dt.new_owner;
            }
        }
        self.capture_wave.clear();
        if self.capture_tiles.len() > capture_tiles_start {
            let settle_from = (capture_unit + capture_lead)
                .max(self.capture_batches.last().map_or(0, |b| b.settle_from));
            self.capture_batches.push(CaptureBatch {
                start: capture_unit,
                lead: capture_lead,
                settle_from,
                tiles_start: capture_tiles_start,
                tiles_end: self.capture_tiles.len(),
            });
        }
        let capture_ramps_active = self.capture_batch_head < self.capture_batches.len();
        self.crater_reveals.finalize_pending();
        self.crater_reveals
            .advance(now, width, &mut self.revealed_scratch);

        // 1. Reset owner block tracking. Flash/fade/capture blocks stay dirty until their
        //    upload runs, so an ability flash set between frames is not lost.
        self.dirty_chunks.fill(false);

        // At map scale, linearly repacking the owner texture is cheaper than expanding
        // every changed, revealed, or settled tile to its 8-neighbor contour.
        let update_tile_count = dirty_tiles
            .len()
            .saturating_add(self.revealed_scratch.len())
            .saturating_add(self.expired_scratch.len());
        let dense_owner_upload = total != 0 && update_tile_count >= total - total / 4;

        // 2. Vision: only the fade clock changes, so the owner texture is untouched.
        let full_vis_upload =
            force_full_upload || self.last_visible_blocks.len() != visible.blocks.len();
        let initial_vis = self.last_visible_blocks.is_empty();
        if full_vis_upload {
            for tile_idx in 0..total as u32 {
                set_tile_visibility(
                    clock,
                    &mut self.dirty_clock_chunks,
                    tile_idx,
                    visible.contains(tile_idx),
                    now_tick,
                    initial_vis,
                    width,
                    blocks_x,
                );
            }
            self.last_visible_blocks.resize(visible.blocks.len(), 0);
            self.last_visible_blocks.copy_from_slice(&visible.blocks);
        } else {
            for (block_idx, (&new_word, old_word)) in visible
                .blocks
                .iter()
                .zip(self.last_visible_blocks.iter_mut())
                .enumerate()
            {
                let mut diff = new_word ^ *old_word;
                if diff == 0 {
                    continue;
                }
                *old_word = new_word;
                let base_tile = (block_idx as u32) * 64;
                while diff != 0 {
                    let bit = diff.trailing_zeros();
                    diff &= diff - 1;
                    let tile_idx = base_tile + bit;
                    if tile_idx >= total as u32 {
                        break;
                    }
                    set_tile_visibility(
                        clock,
                        &mut self.dirty_clock_chunks,
                        tile_idx,
                        ((new_word >> bit) & 1) != 0,
                        now_tick,
                        false,
                        width,
                        blocks_x,
                    );
                }
            }
        }

        let active_capture_ramps = self.capture_batches[self.capture_batch_head..]
            .iter()
            .fold(0usize, |acc, b| {
                acc.saturating_add(b.tiles_end - b.tiles_start)
            })
            .min(u32::MAX as usize) as u32;

        let full_owner = full_vis_upload || dense_owner_upload;
        if full_owner {
            for tile_idx in 0..total as u32 {
                pack(
                    slice,
                    capture,
                    &self.owners,
                    &self.crater_reveals,
                    capture_ramps_active,
                    tile_idx,
                );
            }
        } else if !dirty_tiles.is_empty()
            || !self.revealed_scratch.is_empty()
            || !self.expired_scratch.is_empty()
        {
            // Pack newly dirty, revealed, or settled tiles and their 8 neighbors into `owner_cpu`.
            self.current_pack_stamp = self.current_pack_stamp.wrapping_add(1);
            if self.current_pack_stamp == 0 {
                self.pack_stamp.fill(0);
                self.current_pack_stamp = 1;
            }
            let stamp = self.current_pack_stamp;
            let pack_stamp = &mut self.pack_stamp;
            let mut pack_with_neighbors = |tile_idx: u32, dirty_chunks: &mut [bool]| {
                let i = tile_idx as usize;
                if i >= total {
                    return;
                }
                if pack_stamp[i] != stamp {
                    pack_stamp[i] = stamp;
                    pack(
                        slice,
                        capture,
                        &self.owners,
                        &self.crater_reveals,
                        capture_ramps_active,
                        tile_idx,
                    );
                    mark_dirty_block(dirty_chunks, tile_idx, width, blocks_x);
                }

                let neighbors = get_neighbors_8(tile_idx, width, height);
                for &n_opt in &neighbors {
                    if let Some(n_idx) = n_opt {
                        let ni = n_idx as usize;
                        if pack_stamp[ni] != stamp {
                            pack_stamp[ni] = stamp;
                            pack(
                                slice,
                                capture,
                                &self.owners,
                                &self.crater_reveals,
                                capture_ramps_active,
                                n_idx,
                            );
                            mark_dirty_block(dirty_chunks, n_idx, width, blocks_x);
                        }
                    }
                }
            };

            for dt in dirty_tiles {
                if self.crater_reveals.is_tile_held(dt.index, width) {
                    continue;
                }
                pack_with_neighbors(dt.index, &mut self.dirty_chunks);
            }
            for &tile_idx in self.revealed_scratch.iter().chain(&self.expired_scratch) {
                pack_with_neighbors(tile_idx, &mut self.dirty_chunks);
            }
        }

        let owner_chunks = if full_owner {
            self.dirty_chunks.len() as u32
        } else {
            self.dirty_chunks.iter().filter(|&&d| d).count() as u32
        };
        let clock_chunks = self.dirty_clock_chunks.iter().filter(|&&d| d).count() as u32;
        let capture_chunks = if self.capture_ramp_enabled {
            self.dirty_capture_chunks.iter().filter(|&&d| d).count() as u32
        } else {
            0
        };
        self.last_update_stats = MapUpdateStats {
            owner_chunks,
            clock_chunks,
            capture_chunks,
            full_upload: full_owner,
            active_capture_ramps,
        };

        self.upload_runs_scratch.clear();
        let mut total_staged: u64 = 0;
        if full_owner {
            if width > 0 && height > 0 {
                self.upload_runs_scratch.push(UploadRun {
                    tex: DirtyTex::Owner,
                    x0: 0,
                    y0: 0,
                    w: width,
                    h: height,
                    bpr: self.owner_bytes_per_row,
                    staging_offset: 0,
                });
                total_staged = u64::from(self.owner_bytes_per_row) * u64::from(height);
            }
            self.dirty_chunks.fill(false);
        } else if owner_chunks > 0 {
            push_dirty_runs(
                &mut self.upload_runs_scratch,
                &mut total_staged,
                DirtyTex::Owner,
                &mut self.dirty_chunks,
                blocks_x,
                blocks_y,
                width,
                height,
                4,
            );
        }
        if clock_chunks > 0 {
            push_dirty_runs(
                &mut self.upload_runs_scratch,
                &mut total_staged,
                DirtyTex::Clock,
                &mut self.dirty_clock_chunks,
                blocks_x,
                blocks_y,
                width,
                height,
                8,
            );
        }
        if capture_chunks > 0 {
            push_dirty_runs(
                &mut self.upload_runs_scratch,
                &mut total_staged,
                DirtyTex::Capture,
                &mut self.dirty_capture_chunks,
                blocks_x,
                blocks_y,
                width,
                height,
                4,
            );
        }

        if self.upload_runs_scratch.is_empty() || total_staged == 0 {
            return;
        }

        let slot_idx = self.upload_ring_cursor;
        if self.upload_ring[slot_idx].capacity < total_staged {
            let new_capacity = total_staged
                .next_power_of_two()
                .max(UPLOAD_RING_DEFAULT_CAPACITY);
            context.destroy_buffer(self.upload_ring[slot_idx].buffer);
            self.upload_ring[slot_idx] = UploadSlot {
                buffer: context.create_buffer(gpu::BufferDesc {
                    name: "map_upload_staging",
                    size: new_capacity,
                    memory: gpu::Memory::Upload,
                }),
                capacity: new_capacity,
            };
        }
        let staging_buffer = self.upload_ring[slot_idx].buffer;
        let staging_ptr = staging_buffer.data();
        unsafe {
            for run in &self.upload_runs_scratch {
                match run.tex {
                    DirtyTex::Owner => {
                        copy_rect_to_staging(&self.owner_cpu, width, 1, staging_ptr, run);
                    }
                    DirtyTex::Clock => {
                        copy_rect_to_staging(&self.clock_cpu, width, 2, staging_ptr, run);
                    }
                    DirtyTex::Capture => {
                        copy_rect_to_staging(&self.capture_cpu, width, 1, staging_ptr, run);
                    }
                }
            }
        }
        context.sync_buffer(staging_buffer, 0, total_staged);

        {
            let mut transfer = encoder.transfer("map_upload");
            for run in &self.upload_runs_scratch {
                let target_tex = match run.tex {
                    DirtyTex::Owner => self.owner_texture,
                    DirtyTex::Clock => self.clock_texture,
                    DirtyTex::Capture => self.capture_texture,
                };
                let mut dst_piece: gpu::TexturePiece = target_tex.into();
                dst_piece.origin = [run.x0, run.y0, 0];
                transfer.copy_buffer_to_texture(
                    staging_buffer.at(run.staging_offset),
                    run.bpr,
                    dst_piece,
                    gpu::Extent {
                        width: run.w,
                        height: run.h,
                        depth: 1,
                    },
                );
            }
        }
        self.upload_ring_cursor = (slot_idx + 1) % UPLOAD_RING_LEN;
    }

    /// Monotonic 64 Hz tick shared with the fragment shader's decay. Full u32 so a
    /// tile hidden for a whole match never wraps back to "visible".
    fn tick_at(&self, now: web_time::Instant) -> u32 {
        let secs = now.duration_since(self.flash_epoch).as_secs_f64();
        (secs * FLASH_TICK_HZ) as u32
    }

    /// Starts the per-tile flash for a locally visible hero ability.
    pub fn flash_ability_tile(&mut self, x: u32, y: u32) {
        if x >= self.width || y >= self.height {
            return;
        }
        let tile = y * self.width + x;
        let now_tick = self.tick_at(web_time::Instant::now());
        self.flash_now_tick = now_tick;
        start_flash_at(
            &mut self.clock_cpu,
            &mut self.dirty_clock_chunks,
            tile,
            now_tick,
            FLASH_ABILITY_BIT,
            self.width,
            self.blocks_x,
        );
    }

    pub fn draw(
        &mut self,
        context: &gpu::Context,
        encoder: &mut gpu::CommandEncoder,
        target_view: gpu::TextureView,
        globals: MapGlobals,
        player_colors: PlayerColors,
        player_skin_styles: PlayerSkinStyles,
        tabletop: bool,
    ) {
        let use_tabletop = tabletop && self.tabletop.is_some() && !self.loading_preview();
        if !use_tabletop {
            self.ensure_flat_pipeline(context);
        }
        let mut pass = encoder.render(
            "map_pass",
            gpu::RenderTargetSet {
                colors: &[gpu::RenderTarget {
                    view: target_view,
                    init_op: gpu::InitOp::Clear(gpu::TextureColor::OpaqueBlack),
                    finish_op: gpu::FinishOp::Store,
                }],
                depth_stencil: None,
            },
        );
        let tabletop = self.tabletop.as_ref().filter(|_| use_tabletop);
        let pipeline = tabletop.map_or_else(
            || {
                self.flat_pipeline
                    .as_ref()
                    .expect("flat pipeline initialized above")
            },
            |draw| &draw.pipeline,
        );
        let mut rc = pass.with(pipeline);
        let terrain_art_view = self
            .terrain_art
            .as_ref()
            .map_or(self.terrain_view, |texture| texture.view);
        let terrain_tiles = self
            .terrain_tiles
            .as_ref()
            .map_or(&[][..], |(_, tiles)| tiles.as_slice());
        let terrain_tile_view = |index: usize| {
            terrain_tiles
                .get(index)
                .map_or(terrain_art_view, |tile| tile.view)
        };
        rc.bind(
            0,
            &MapShaderData {
                globals,
                player_colors,
                player_skin_styles,
                terrain_texture: self.terrain_view,
                material_height_texture: self.material_height_view,
                surface_grass: self.surface_detail.views[0],
                surface_earth: self.surface_detail.views[1],
                surface_rock: self.surface_detail.views[2],
                surface_forest_floor: self.surface_detail.views[3],
                surface_sampler: self.surface_detail.sampler,
                owner_texture: self.owner_view,
                skin_texture: self.skin_view,
                terrain_art_texture: terrain_art_view,
                terrain_tile_0_texture: terrain_tile_view(0),
                terrain_tile_1_texture: terrain_tile_view(1),
                terrain_tile_2_texture: terrain_tile_view(2),
                terrain_tile_3_texture: terrain_tile_view(3),
                skin_sampler: self.skin_sampler,
                clock_texture: self.clock_view,
                capture_texture: self.capture_view,
            },
        );
        if let Some(draw) = tabletop {
            rc.bind_vertex(0, draw.vertices.at(0));
            rc.draw_indexed(
                draw.indices.at(0),
                gpu::IndexType::U32,
                draw.index_count,
                0,
                0,
                1,
            );
        } else {
            rc.draw(0, 3, 0, 1);
        }
    }

    pub fn destroy(&mut self, render_ctx: &RenderContext) {
        if let Some(mut draw) = self.tabletop.take() {
            render_ctx.context.destroy_buffer(draw.vertices);
            render_ctx.context.destroy_buffer(draw.indices);
            render_ctx
                .context
                .destroy_render_pipeline(&mut draw.pipeline);
        }
        if let Some(relief) = self.relief.take() {
            render_ctx.context.destroy_buffer(relief.buffer);
            render_ctx.context.destroy_texture_view(relief.view);
            render_ctx.context.destroy_texture(relief.texture);
        }
        render_ctx.context.destroy_texture_view(self.terrain_view);
        render_ctx.context.destroy_texture(self.terrain_texture);
        render_ctx
            .context
            .destroy_texture_view(self.material_height_view);
        render_ctx
            .context
            .destroy_texture(self.material_height_texture);
        self.surface_detail.destroy(&render_ctx.context);
        render_ctx.context.destroy_buffer(self.terrain_buffer);
        render_ctx.context.destroy_texture_view(self.owner_view);
        render_ctx.context.destroy_texture(self.owner_texture);
        render_ctx.context.destroy_texture_view(self.clock_view);
        render_ctx.context.destroy_texture(self.clock_texture);
        render_ctx.context.destroy_texture_view(self.capture_view);
        render_ctx.context.destroy_texture(self.capture_texture);
        for slot in self.upload_ring {
            render_ctx.context.destroy_buffer(slot.buffer);
        }
        render_ctx.context.destroy_texture_view(self.skin_view);
        render_ctx.context.destroy_texture(self.skin_texture);
        render_ctx.context.destroy_buffer(self.skin_buffer);
        render_ctx.context.destroy_sampler(self.skin_sampler);
        if let Some((_, tiles)) = self.terrain_tiles.take() {
            for tile in tiles {
                tile.destroy(&render_ctx.context);
            }
        }
        if let Some(texture) = self.terrain_art.take() {
            texture.destroy(&render_ctx.context);
        }
        self.terrain_art_key = None;
        #[cfg(target_arch = "wasm32")]
        if let Some((_, mut pending)) = self.pending_preview_pipeline.take() {
            render_ctx.context.destroy_render_pipeline(&mut pending);
        }
        if let Some(mut pipeline) = self.flat_pipeline.take() {
            render_ctx.context.destroy_render_pipeline(&mut pipeline);
        }
    }
}

/// Whether a tile's stamp was written by `batch`, wave delay included.
fn stamp_in_batch(stamp: u32, batch: CaptureBatch) -> bool {
    let ahead = stamp.wrapping_sub(capture_stamp(batch.start)) & 0xFFFF;
    // A stamp of 0 is stored as 1, which can shift it by one unit.
    stamp != 0 && u64::from(ahead) <= batch.lead + u64::from(batch.lead > 0)
}

fn material_height_layout(width: u32, height: u32) -> (gpu::Extent, u32) {
    let extent = gpu::Extent {
        width: width.div_ceil(2),
        height: height.div_ceil(2),
        depth: 1,
    };
    (extent, (extent.width + 255) & !255)
}

fn conquest_involves_player(old_owner: u16, new_owner: u16, my_player_id: u16) -> bool {
    my_player_id != 0 && (old_owner == my_player_id || new_owner == my_player_id)
}

/// Ramp start as stored in the capture texture: 16 wrapping bits, never 0 so a
/// fresh tile is always distinguishable from a settled one.
fn capture_stamp(unit: u64) -> u32 {
    ((unit & 0xFFFF) as u32).max(1)
}

#[inline]
fn mark_dirty_block(dirty: &mut [bool], tile: u32, width: u32, blocks_x: u32) {
    let bx = (tile % width) / UPLOAD_BLOCK_W;
    let by = (tile / width) / UPLOAD_BLOCK_H;
    let idx = (by * blocks_x + bx) as usize;
    if let Some(slot) = dirty.get_mut(idx) {
        *slot = true;
    }
}

/// Records the 64 Hz tick a conquest or ability flash started on this tile.
/// The fragment shader turns the age into intensity, so nothing has to revisit
/// the tile again while the flash fades out. Writes the flash (x) channel.
fn start_flash_at(
    clock: &mut [u32],
    dirty_blocks: &mut [bool],
    tile: u32,
    tick: u32,
    flags: u32,
    width: u32,
    blocks_x: u32,
) {
    let dst = (tile as usize) * 2;
    clock[dst] = tick.max(1) | flags;
    mark_dirty_block(dirty_blocks, tile, width, blocks_x);
}

/// Records when a tile became hidden so the shader can fade the fog of war.
/// Only transitions touch the texture; a tile that stays hidden keeps its start.
/// Writes the fade (y) channel. `initial` marks the first visibility pass, where
/// already-dark tiles get the sentinel so they do not fade in with the map.
#[allow(clippy::too_many_arguments)]
fn set_tile_visibility(
    clock: &mut [u32],
    dirty_blocks: &mut [bool],
    tile: u32,
    visible: bool,
    tick: u32,
    initial: bool,
    width: u32,
    blocks_x: u32,
) {
    let dst = (tile as usize) * 2 + 1;
    let prev = clock[dst];
    let new = if visible {
        0
    } else if prev != 0 {
        return; // already hidden: keep its original start tick
    } else if initial {
        FADE_HIDDEN_SENTINEL
    } else {
        tick.max(1)
    };
    if prev == new {
        return;
    }
    clock[dst] = new;
    mark_dirty_block(dirty_blocks, tile, width, blocks_x);
}

#[allow(clippy::too_many_arguments)]
fn push_dirty_runs(
    runs: &mut Vec<UploadRun>,
    total_staged: &mut u64,
    tex: DirtyTex,
    dirty_blocks: &mut [bool],
    blocks_x: u32,
    blocks_y: u32,
    width: u32,
    height: u32,
    bpp: u32,
) {
    let start_idx = runs.len();
    for by in 0..blocks_y {
        let y0 = by * UPLOAD_BLOCK_H;
        let y1 = (y0 + UPLOAD_BLOCK_H).min(height);
        let h = y1.saturating_sub(y0);
        if h == 0 {
            continue;
        }
        let row_base = (by * blocks_x) as usize;
        let row_slice = &dirty_blocks[row_base..row_base + blocks_x as usize];
        let row_dirty = row_slice.iter().filter(|&&d| d).count() as u32;
        if row_dirty == 0 {
            continue;
        }
        if row_dirty * 5 >= blocks_x * 3 {
            // Dense row: merge with a preceding full-width run if vertically adjacent.
            if let Some(prev) = runs[start_idx..]
                .iter_mut()
                .rev()
                .find(|r| r.y0 + r.h == y0 && r.x0 == 0 && r.w == width)
            {
                prev.h += h;
            } else if width > 0 {
                runs.push(UploadRun {
                    tex,
                    x0: 0,
                    y0,
                    w: width,
                    h,
                    bpr: 0,
                    staging_offset: 0,
                });
            }
            continue;
        }
        let mut bx = 0u32;
        while bx < blocks_x {
            if !dirty_blocks[row_base + bx as usize] {
                bx += 1;
                continue;
            }
            let start_bx = bx;
            bx += 1;
            // Bridge single-block horizontal gaps to cut texSubImage2D draw/transfer overhead.
            while bx < blocks_x {
                if dirty_blocks[row_base + bx as usize] {
                    bx += 1;
                } else if bx + 1 < blocks_x && dirty_blocks[row_base + bx as usize + 1] {
                    bx += 2;
                } else {
                    break;
                }
            }
            let x0 = start_bx * UPLOAD_BLOCK_W;
            let x1 = (bx * UPLOAD_BLOCK_W).min(width);
            let w = x1.saturating_sub(x0);
            if w == 0 {
                continue;
            }
            if let Some(prev) = runs[start_idx..]
                .iter_mut()
                .rev()
                .find(|r| r.y0 + r.h == y0 && r.x0 == x0 && r.w == w)
            {
                prev.h += h;
            } else {
                runs.push(UploadRun {
                    tex,
                    x0,
                    y0,
                    w,
                    h,
                    bpr: 0,
                    staging_offset: 0,
                });
            }
        }
    }
    for run in &mut runs[start_idx..] {
        let bpr = (run.w * bpp + 255) & !255;
        let offset = (*total_staged + 255) & !255;
        run.bpr = bpr;
        run.staging_offset = offset;
        *total_staged = offset + u64::from(bpr) * u64::from(run.h);
    }
    dirty_blocks.fill(false);
}

unsafe fn copy_rect_to_staging(
    src: &[u32],
    width: u32,
    u32_per_texel: u32,
    staging_ptr: *mut u8,
    run: &UploadRun,
) {
    let row_copy_bytes = (run.w * u32_per_texel * 4) as usize;
    let dst_bpr = run.bpr as usize;
    let src_stride_u32 = (width * u32_per_texel) as usize;
    let dst_base = unsafe { staging_ptr.add(run.staging_offset as usize) };
    if run.x0 == 0 && run.w == width && row_copy_bytes == dst_bpr {
        let src_off = (run.y0 as usize) * src_stride_u32;
        unsafe {
            std::ptr::copy_nonoverlapping(
                src.as_ptr().add(src_off) as *const u8,
                dst_base,
                row_copy_bytes * (run.h as usize),
            );
        }
        return;
    }
    for row in 0..run.h {
        let src_off =
            ((run.y0 + row) as usize) * src_stride_u32 + (run.x0 * u32_per_texel) as usize;
        let dst_off = (row as usize) * dst_bpr;
        unsafe {
            std::ptr::copy_nonoverlapping(
                src.as_ptr().add(src_off) as *const u8,
                dst_base.add(dst_off),
                row_copy_bytes,
            );
        }
    }
}

#[cfg(test)]
mod binding_tests {
    use super::*;

    /// Blade's GLES backend panics at pipeline creation when a WGSL resource
    /// name has no matching ShaderData field; keep both lists in lockstep.
    #[test]
    fn map_binding_names_match_shader_data() {
        let source =
            crate::shader_params::prepare_shader("MAP_", include_str!("../shaders/map.wgsl"));
        let mut names = Vec::new();
        for line in source.lines() {
            let t = line.trim_start();
            let rest = t
                .strip_prefix("var<uniform> ")
                .or_else(|| t.strip_prefix("var "));
            if let Some(rest) = rest {
                if t.starts_with("var<uniform>")
                    || rest.contains(": texture")
                    || rest.contains(": sampler")
                {
                    names.push(rest.split(':').next().unwrap().trim().to_string());
                }
            }
        }
        let layout = <MapShaderData as gpu::ShaderData>::layout();
        let bound: Vec<String> = layout
            .bindings
            .iter()
            .map(|&(n, _)| n.to_string())
            .collect();
        assert_eq!(names, bound);
    }
}
