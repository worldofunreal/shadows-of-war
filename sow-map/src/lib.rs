#![warn(dead_code, unused_variables, unused_imports)]

#[cfg(feature = "generator")]
pub mod heightmap;
#[cfg(feature = "generator")]
pub mod image_pipeline;
#[cfg(feature = "generator")]
pub mod thumbnail;

#[cfg(feature = "osm")]
pub mod osm_coast;
#[cfg(feature = "osm")]
pub mod osm_overpass;
#[cfg(feature = "osm")]
pub mod osm_tiles;

#[cfg(target_arch = "wasm32")]
#[cfg(feature = "generator")]
pub use image_pipeline::{ImagePipelineResult, generate_from_rgba, mobile_safe_dims};
#[cfg(feature = "generator")]
pub use thumbnail::{
    SourceFrame, THUMBNAIL_HEIGHT, THUMBNAIL_SIZE, THUMBNAIL_WIDTH, encode_square_thumbnail_webp,
    encode_terrain_tile, render_source_file, render_source_image, render_terrain_image,
    sample_source_frame,
    terrain_preview_image, write_map_preview_render, write_map_thumbnail,
    write_rendered_source_preview_render, write_rendered_source_thumbnail,
    write_source_thumbnail, write_square_thumbnail, write_square_thumbnail_from_pixels,
    write_wide_thumbnail,
};
