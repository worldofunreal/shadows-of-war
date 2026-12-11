pub mod blast_renderer;
pub mod context;
pub mod map_renderer;
pub mod mover_renderer;
pub mod nameplate;
pub mod shader_params;
pub mod sprite_atlas;
pub mod text;

pub use blast_renderer::*;
pub use context::*;
pub use map_renderer::*;
pub use mover_renderer::*;
pub use sprite_atlas::*;
pub use text::*;

pub(crate) const RENDER_UPLOAD_RING_LEN: usize = 3;

#[derive(Clone, Copy)]
pub(crate) struct UploadRingSlot {
    pub(crate) buffer: blade_graphics::Buffer,
    pub(crate) capacity: u64,
}

impl UploadRingSlot {
    pub(crate) fn new(
        context: &blade_graphics::Context,
        name: &'static str,
        capacity: u64,
    ) -> Self {
        Self {
            buffer: context.create_buffer(blade_graphics::BufferDesc {
                name,
                size: capacity,
                memory: blade_graphics::Memory::Upload,
            }),
            capacity,
        }
    }

    pub(crate) fn ensure_capacity(
        &mut self,
        context: &blade_graphics::Context,
        name: &'static str,
        needed: u64,
        max_capacity: u64,
    ) {
        if self.capacity >= needed {
            return;
        }
        let next = needed.next_power_of_two().min(max_capacity).max(needed);
        context.destroy_buffer(self.buffer);
        self.buffer = context.create_buffer(blade_graphics::BufferDesc {
            name,
            size: next,
            memory: blade_graphics::Memory::Upload,
        });
        self.capacity = next;
    }
}

#[macro_export]
macro_rules! repo_asset_bytes {
    ($path:expr) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/", $path))
    };
}

// The web build downloads the text, building and status atlases as cached files
// (see TextAtlasImages); only native builds embed them.
#[cfg(not(target_arch = "wasm32"))]
pub static FONT_ATLAS_BYTES: &[u8] = repo_asset_bytes!("generated/msdf-atlas.webp");
#[cfg(not(target_arch = "wasm32"))]
pub static BUILDING_ATLAS_BYTES: &[u8] = repo_asset_bytes!("generated/buildings-atlas.webp");
pub static UNITS_ATLAS_BYTES: &[u8] = repo_asset_bytes!("generated/units-atlas.webp");
#[cfg(not(target_arch = "wasm32"))]
pub static NAMEPLATE_STATUS_ATLAS_BYTES: &[u8] = repo_asset_bytes!("generated/badges-atlas.webp");
