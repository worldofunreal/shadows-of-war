use clap::{Parser, Subcommand};
use std::error::Error;
use std::path::PathBuf;

mod blitz_gen;
mod building_atlas;
mod exporter;
mod image_map;
mod map_audit;
mod map_bake;
mod map_roster;
mod map_source_import;
use exporter::ExportMapCtx;
use sow_map::osm_overpass as overpass;
mod poi_extractor;
mod rasterizer;
mod stamp_geo;

/// Shadows of War map tooling: OSM generation and map-source import.
#[derive(Parser, Debug)]
#[command(
    author,
    version,
    about,
    long_about = "Shadows of War map tooling.\n\n\
        With no subcommand, generates a map from an OpenStreetMap bounding box:\n\
        sow-tools --bbox min_lon,min_lat,max_lon,max_lat --name my_map\n\n\
        Override output root with SOW_MAPS_ROOT (default: assets/maps)."
)]
struct Cli {
    #[command(subcommand)]
    sub: Option<Commands>,
    #[command(flatten)]
    generate: GenerateArgs,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Import a map-source folder (image.png + info.json, or map.bin).
    #[command(name = "import-map-source")]
    ImportMapSource(ImportMapSourceArgs),
    /// Regenerate assets/maps/catalog.bin from map.bin headers in subfolders.
    #[command(name = "refresh-catalog")]
    RefreshCatalog(RefreshCatalogArgs),
    /// Generate a map from a source world-map PNG (land/water by pixel color).
    #[command(name = "image-map")]
    ImageMap(ImageMapArgs),
    /// Audit map bins and water topology without writing files.
    #[command(name = "map-audit")]
    MapAudit(MapAuditArgs),
    /// Precompute terrain render data and water components into map.bin.
    #[command(name = "bake-maps")]
    BakeMaps(BakeMapsArgs),
    /// Update an existing map.bin roster from the local editor's stdin payload.
    #[command(name = "save-map-rosters")]
    SaveMapRosters(SaveMapRostersArgs),
    /// Pack supplied building art into the pixelated WebP atlas used by Rust and the HUD.
    #[command(name = "pack-building-atlas")]
    PackBuildingAtlas(PackBuildingAtlasArgs),
    /// Stamp geographic bounds (SOWM v2) into existing map.bin files.
    #[command(name = "stamp-geo")]
    StampGeo(StampGeoArgs),
    /// Generate & headless-validate Conquest Blitz Sawtooth campaign nodes.
    #[command(name = "generate-blitz-levels")]
    GenerateBlitzLevels(GenerateBlitzArgs),
}

#[derive(Parser, Debug)]
struct GenerateBlitzArgs {
    #[arg(long, default_value = "assets/campaign")]
    campaign_root: PathBuf,
    #[arg(long, default_value = "assets/maps")]
    maps_root: PathBuf,
    #[arg(long, default_value_t = 5)]
    start: u32,
    #[arg(long, default_value_t = 16)]
    count: u32,
    #[arg(long, default_value_t = false)]
    dry_run: bool,
}

#[derive(Parser, Debug)]
struct StampGeoArgs {
    /// Maps root directory
    #[arg(long, default_value = "assets/maps")]
    maps_root: PathBuf,

    /// Stamp a single map key instead of all folders
    #[arg(long)]
    map: Option<String>,

    /// Explicit bbox min_lon,min_lat,max_lon,max_lat (requires --map)
    #[arg(long, allow_hyphen_values = true)]
    bbox: Option<String>,

    /// Fit unknown maps' bboxes from their spawn anchors (assistant; curated table wins)
    #[arg(long, default_value_t = false)]
    calibrate: bool,

    /// Project landmark cities through each stamped map and report land/water
    #[arg(long, default_value_t = false)]
    verify: bool,

    /// Report without writing files
    #[arg(long, default_value_t = false)]
    dry_run: bool,

    /// Actually write map.bin/map.bin.br (report-only otherwise)
    #[arg(long, default_value_t = false)]
    yes: bool,
}

#[derive(Parser, Debug)]
struct PackBuildingAtlasArgs {
    #[arg(long, default_value = "assets/art")]
    art_root: PathBuf,
    #[arg(long, default_value = "assets/generated")]
    generated_root: PathBuf,
    #[arg(long, default_value = "sow-render/src/text/building_atlas.rs")]
    rust_manifest: PathBuf,
    #[arg(long, default_value = "sow-render/src/text/badge_atlas.rs")]
    badge_manifest: PathBuf,
}

/// Generate a map from a pre-rendered world-map image (no network calls).
#[derive(Parser, Debug)]
struct ImageMapArgs {
    /// Source PNG whose pixel colors encode categorical land/water data.
    #[arg(short, long)]
    input: PathBuf,

    /// Output map slug under assets/maps.
    #[arg(short, long)]
    name: String,

    /// Human-readable map title stored in map.bin (defaults to --name).
    #[arg(long)]
    display_name: Option<String>,

    /// Optional info.json with nation coordinates for spawns.
    #[arg(long)]
    info: Option<PathBuf>,

    /// Write default_single_player.ron for this map.
    #[arg(long, default_value_t = false)]
    single_player_config: bool,

    /// Overwrite existing map.bin without prompting
    #[arg(long, default_value_t = false)]
    force: bool,
}

#[derive(Parser, Debug)]
struct MapAuditArgs {
    /// Maps root directory.
    #[arg(long, default_value = "assets/maps")]
    maps_root: PathBuf,

    /// Audit one map key instead of every map folder.
    #[arg(long)]
    map: Option<String>,

    /// Emit machine-readable JSON.
    #[arg(long, default_value_t = false)]
    json: bool,
}

#[derive(Parser, Debug)]
struct BakeMapsArgs {
    /// Maps root directory.
    #[arg(long, default_value = "assets/maps")]
    maps_root: PathBuf,

    /// Bake one map key instead of every map folder.
    #[arg(long)]
    map: Option<String>,

    /// Write map.bin, map.bin.br and refresh catalog.bin.
    #[arg(long, default_value_t = false)]
    yes: bool,
}

#[derive(Parser, Debug)]
struct RefreshCatalogArgs {
    #[arg(long, default_value = "assets/maps")]
    maps_root: PathBuf,
}

#[derive(Parser, Debug)]
struct SaveMapRostersArgs {
    #[arg(long)]
    map: String,
    #[arg(long, default_value = "assets/maps")]
    maps_root: PathBuf,
}

/// Generate a map from an OpenStreetMap bounding box.
#[derive(Parser, Debug)]
pub struct GenerateArgs {
    /// Bounding box (min_lon,min_lat,max_lon,max_lat) in WGS84 decimal degrees
    #[arg(short, long, allow_hyphen_values = true)]
    pub bbox: Option<String>,

    /// Output map slug under SOW_MAPS_ROOT / assets/maps (e.g. guadalajara)
    #[arg(short, long)]
    pub name: Option<String>,

    /// Scale factor (pixels per degree of longitude); clamped to mobile-safe max
    #[arg(short, long, default_value_t = 1000.0)]
    pub scale: f64,

    /// Write default_single_player.ron for this map
    #[arg(long, default_value_t = false)]
    pub single_player_config: bool,

    /// Human-readable map title stored in map.bin (defaults to --name)
    #[arg(long)]
    pub display_name: Option<String>,

    /// Overwrite existing map.bin without prompting
    #[arg(long, default_value_t = false)]
    pub force: bool,

    /// Rotation weight written to info.toml; 0 keeps the map out of the public rotation
    #[arg(long, default_value_t = 1)]
    pub frequency: u32,

    /// Size preset (small, regular, big or huge: longest side in tiles); overrides --scale
    #[arg(long, value_parser = parse_size)]
    pub size: Option<String>,

    /// Fill inland water bodies smaller than this many map tiles; 0 keeps all lakes
    #[arg(long, default_value_t = 0)]
    pub min_lake_tiles: usize,

    /// Remove land masses smaller than this many final map tiles; 0 keeps all islands
    #[arg(long, default_value_t = 0)]
    pub min_island_tiles: usize,

    /// Open a tile where two water tiles touch only at a corner
    #[arg(long, default_value_t = false)]
    pub connect_diagonals: bool,

    /// Refresh cached OpenStreetMap responses instead of reusing local data
    #[arg(long, default_value_t = false)]
    pub refresh_osm_cache: bool,
}

#[derive(Parser, Debug)]
struct ImportMapSourceArgs {
    /// Map-source folder (contains image.png + info.json or map.bin)
    #[arg(short, long)]
    input: PathBuf,

    /// Output slug under assets/maps (defaults to folder name)
    #[arg(short, long)]
    name: Option<String>,

    /// Maps root directory (also set via SOW_MAPS_ROOT env var in exporter)
    #[arg(long, default_value = "assets/maps")]
    maps_root: PathBuf,

    /// PNG to import instead of <input>/image.png
    #[arg(long)]
    image: Option<PathBuf>,

    /// Crop rectangle in source pixels: x,y,w,h
    #[arg(long, value_parser = parse_crop, allow_hyphen_values = true)]
    crop: Option<[u32; 4]>,

    /// Size preset: small, regular, big or huge (longest side in tiles)
    #[arg(long, value_parser = parse_size)]
    size: Option<String>,

    /// Rotation weight; 0 keeps the map out of the public rotation
    #[arg(long)]
    frequency: Option<u32>,

    /// Inland water bodies smaller than this many tiles become land
    #[arg(long)]
    min_lake_tiles: Option<usize>,

    /// Land masses smaller than this many source pixels become water
    #[arg(long)]
    min_island_pixels: Option<usize>,

    /// Land masses smaller than this many final map tiles become water
    #[arg(long)]
    min_island_tiles: Option<usize>,

    /// Trace smooth coasts when the source is enlarged
    #[arg(long)]
    smooth_coasts: bool,

    /// With smooth coasts: 0.5 follows the source; higher widens rivers and lakes
    #[arg(long, value_parser = parse_water_level)]
    water_level: Option<f32>,

    /// Open a tile where two water tiles touch only at a corner
    #[arg(long)]
    connect_diagonals: bool,

    /// Live preview: skip map.bin.br (and remove a stale one)
    #[arg(long)]
    draft: bool,
}

fn parse_water_level(value: &str) -> Result<f32, String> {
    let level = value.parse::<f32>().map_err(|e| e.to_string())?;
    if (0.05..=0.95).contains(&level) {
        Ok(level)
    } else {
        Err("expected a number from 0.05 to 0.95".to_string())
    }
}

fn parse_crop(value: &str) -> Result<[u32; 4], String> {
    let parts = value
        .split(',')
        .map(|part| part.trim().parse::<u32>().map_err(|e| e.to_string()))
        .collect::<Result<Vec<u32>, String>>()?;
    <[u32; 4]>::try_from(parts).map_err(|_| "expected x,y,w,h".to_string())
}

fn parse_size(value: &str) -> Result<String, String> {
    if sow_core::maps::MAP_SIZE_PRESETS
        .iter()
        .any(|(name, _)| *name == value)
    {
        Ok(value.to_string())
    } else {
        Err("expected small, regular, big or huge".to_string())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();

    let result: Result<(), Box<dyn Error>> = match cli.sub {
        Some(Commands::ImportMapSource(import)) => {
            map_source_import::run_import(map_source_import::ImportArgs {
                input: import.input,
                name: import.name,
                maps_root: import.maps_root,
                image: import.image,
                crop: import.crop,
                size: import.size,
                frequency: import.frequency,
                water: {
                    let defaults = sow_map::image_pipeline::WaterSettings::default();
                    sow_map::image_pipeline::WaterSettings {
                        min_lake_tiles: import.min_lake_tiles.unwrap_or(defaults.min_lake_tiles),
                        min_island_pixels: import
                            .min_island_pixels
                            .unwrap_or(defaults.min_island_pixels),
                        min_island_tiles: import
                            .min_island_tiles
                            .unwrap_or(defaults.min_island_tiles),
                        smooth_coasts: import.smooth_coasts,
                        water_level: import.water_level.unwrap_or(defaults.water_level),
                        connect_diagonals: import.connect_diagonals,
                    }
                },
                draft: import.draft,
            })
        }
        Some(Commands::RefreshCatalog(args)) => map_source_import::refresh_catalog(&args.maps_root)
            .map(|_| {
                println!("Wrote {}", args.maps_root.join("catalog.bin").display());
            }),
        Some(Commands::ImageMap(args)) => run_image_map(args),
        Some(Commands::MapAudit(args)) => map_audit::run(map_audit::MapAuditArgs {
            maps_root: args.maps_root,
            map: args.map,
            json: args.json,
        }),
        Some(Commands::BakeMaps(args)) => map_bake::run(map_bake::BakeMapsArgs {
            maps_root: args.maps_root,
            map: args.map,
            yes: args.yes,
        }),
        Some(Commands::SaveMapRosters(args)) => map_roster::run(map_roster::SaveMapRostersArgs {
            map: args.map,
            maps_root: args.maps_root,
        }),
        Some(Commands::StampGeo(args)) => stamp_geo::run(stamp_geo::StampGeoArgs {
            maps_root: args.maps_root,
            map: args.map,
            bbox: args.bbox,
            calibrate: args.calibrate,
            verify: args.verify,
            dry_run: args.dry_run,
            yes: args.yes,
        }),
        Some(Commands::PackBuildingAtlas(args)) => {
            let repo_root = std::env::current_dir()?;
            building_atlas::pack(building_atlas::PackBuildingAtlasArgs {
                art_root: repo_root.join(args.art_root),
                generated_root: repo_root.join(args.generated_root),
                rust_manifest: repo_root.join(args.rust_manifest),
                badge_manifest: repo_root.join(args.badge_manifest),
            })
            .map_err(|error| error.to_string().into())
        }
        Some(Commands::GenerateBlitzLevels(args)) => {
            let repo_root = std::env::current_dir()?;
            blitz_gen::run(blitz_gen::GenerateBlitzArgs {
                campaign_root: repo_root.join(args.campaign_root),
                maps_root: repo_root.join(args.maps_root),
                start: args.start,
                count: args.count,
                dry_run: args.dry_run,
            })
        }
        None => {
            let args = cli.generate;
            let bbox = args
                .bbox
                .ok_or("Missing --bbox (use: min_lon,min_lat,max_lon,max_lat)")?;
            let name = args.name.ok_or("Missing --name for generated map slug")?;
            run_generate(
                &bbox,
                &name,
                args.display_name.as_deref().unwrap_or(&name),
                args.scale,
                args.single_player_config,
                args.force,
                args.frequency,
                args.size.as_deref(),
                args.min_lake_tiles,
                args.min_island_tiles,
                args.connect_diagonals,
                args.refresh_osm_cache,
            )
            .await
        }
    };

    if let Err(e) = result {
        eprintln!("sow-tools: command failed: {e}");
        std::process::exit(1);
    }
    Ok(())
}

async fn run_generate(
    bbox: &str,
    name: &str,
    display_name: &str,
    scale: f64,
    single_player_config: bool,
    force: bool,
    frequency: u32,
    size: Option<&str>,
    min_lake_tiles: usize,
    min_island_tiles: usize,
    connect_diagonals: bool,
    refresh_osm_cache: bool,
) -> Result<(), Box<dyn Error>> {
    let parts: Vec<&str> = bbox.split(',').collect();
    if parts.len() != 4 {
        return Err("Bounding box must be in format 'min_lon,min_lat,max_lon,max_lat'".into());
    }

    let min_lon: f64 = parts[0].parse()?;
    let min_lat: f64 = parts[1].parse()?;
    let max_lon: f64 = parts[2].parse()?;
    let max_lat: f64 = parts[3].parse()?;

    // A preset fixes the longest side in tiles; the box keeps its own proportions.
    let scale = match size {
        Some(preset) => {
            let lon_span = max_lon - min_lon;
            let lat_span = max_lat - min_lat;
            let (preset_width, _) = sow_core::maps::map_size_for_preset(
                preset,
                (lon_span * 1e6).round() as u32,
                (lat_span * 1e6).round() as u32,
            )
            .ok_or("unknown size preset")?;
            f64::from(preset_width) / lon_span
        }
        None => scale,
    };

    let max_scale = sow_core::maps::max_scale_for_bbox(min_lon, min_lat, max_lon, max_lat);
    let scale = if scale > max_scale {
        eprintln!("Warning: scale {scale:.2} exceeds mobile-safe max {max_scale:.2}; clamping.");
        max_scale
    } else {
        scale
    };
    let (map_width, map_height) =
        sow_core::maps::map_dims_for_bbox(min_lon, min_lat, max_lon, max_lat, scale);
    println!(
        "Target dimensions: {map_width}x{map_height} ({} pixels, max {})",
        map_width as u64 * map_height as u64,
        sow_core::maps::MAX_MAP_PIXELS
    );

    println!(
        "Generating map '{name}' for bbox [{min_lon}, {min_lat}, {max_lon}, {max_lat}] at scale {scale:.2}"
    );

    let bbox = sow_map::osm_coast::MapBBox {
        min_lon,
        min_lat,
        max_lon,
        max_lat,
    };

    println!("Fetching coastlines from OpenStreetMap (Overpass API)...");
    let (map_width, map_height) =
        rasterizer::map_dimensions(min_lon, min_lat, max_lon, max_lat, scale);

    let coastlines = overpass::fetch_coastlines_tiled(
        bbox,
        scale,
        map_width,
        map_height,
        refresh_osm_cache,
    )
    .await?;
    if coastlines.segments.is_empty() {
        return Err(
            "OpenStreetMap returned no coastline for this area. This generator builds land from coastline geometry and cannot generate inland regions; use Map image or select an area that includes a coastline."
                .into(),
        );
    }

    println!("Rasterizing landmass...");
    let (map_width, map_height, mut terrain_grid) = rasterizer::build_landmass_from_coastlines(
        &coastlines,
        min_lon,
        min_lat,
        max_lon,
        max_lat,
        scale,
    );

    println!("Stamping inland water (optional, tile-by-tile)...");
    if let Err(e) = overpass::stamp_water_tiled(
        &mut terrain_grid,
        bbox,
        scale,
        map_width,
        map_height,
        refresh_osm_cache,
    )
    .await
    {
        eprintln!("Warning: inland water pass failed: {e}");
    }

    println!("Extracting place spawns...");
    let places_data = overpass::fetch_places(
        min_lon,
        min_lat,
        max_lon,
        max_lat,
        refresh_osm_cache,
    )
    .await?;
    let mut spawns = poi_extractor::extract_bots(&places_data, bbox, scale, map_width, map_height);
    if spawns.is_empty() {
        eprintln!("Warning: no OSM place nodes; using land-grid fallback spawns");
        spawns = poi_extractor::fallback_spawns_on_land(&terrain_grid, map_width, map_height, 16);
    }
    println!("Found {} spawn points", spawns.len());

    if min_lake_tiles > 0 || min_island_tiles > 1 || connect_diagonals {
        let protected_land: Vec<usize> = spawns
            .iter()
            .map(|spawn| (spawn.y * map_width + spawn.x) as usize)
            .collect();
        let mut terrain: Vec<u8> = terrain_grid.iter().map(|tile| tile.as_byte()).collect();
        sow_map::image_pipeline::apply_map_water_settings(
            &mut terrain,
            map_width,
            map_height,
            min_lake_tiles,
            min_island_tiles,
            connect_diagonals,
            &protected_land,
        )?;
        terrain_grid = terrain
            .into_iter()
            .map(sow_core::map::MapTile::from_byte)
            .collect();
    }

    let land_count = terrain_grid.iter().filter(|t| t.is_land()).count();
    let water_count = terrain_grid.len() - land_count;
    println!(
        "Rasterized {map_width}x{map_height}: {land_count} land tiles, {water_count} water tiles"
    );
    if land_count == 0 {
        return Err(
            "Rasterizer produced no land tiles (Overpass geometry likely incomplete). Aborting export."
                .into(),
        );
    }

    println!("Exporting...");
    exporter::export_map(ExportMapCtx {
        map_name: name.to_string(),
        display_name: display_name.to_string(),
        width: map_width,
        height: map_height,
        terrain: terrain_grid,
        spawns,
        geo_bounds: Some(sow_core::map_file::GeoBounds::from_degrees(
            min_lon, min_lat, max_lon, max_lat,
        )),
        single_player_config,
        force,
    })?;

    // Same info.toml the image import writes, so the server's catalog reads this rotation weight.
    let maps_root = exporter::maps_root();
    let mut info = format!(
        "# Written by sow-tools --bbox\nsource = \"osm\"\nfrequency = {frequency}\nosm_min_lake_tiles = {min_lake_tiles}\nosm_min_island_tiles = {min_island_tiles}\nosm_connect_diagonals = {connect_diagonals}\n"
    );
    if let Some(size) = size {
        info.push_str(&format!("size = \"{size}\"\n"));
    }
    std::fs::write(maps_root.join(name).join("info.toml"), info)?;
    map_source_import::refresh_catalog(&maps_root)?;

    println!("Generation complete! Saved to assets/maps/{name}");
    println!(
        "Map data © OpenStreetMap contributors (ODbL). See https://www.openstreetmap.org/copyright"
    );
    Ok(())
}

fn run_image_map(args: ImageMapArgs) -> Result<(), Box<dyn Error>> {
    let display_name = args
        .display_name
        .clone()
        .unwrap_or_else(|| args.name.clone());

    let (src_w, src_h) = image::image_dimensions(&args.input)?;
    println!(
        "Generating '{}' from image {} ({src_w}x{src_h})",
        args.name,
        args.input.display()
    );

    let map = image_map::generate_from_image(&args.input)?;
    let water = map.terrain.len() as u32 - map.num_land_tiles;
    println!(
        "Generated {}x{}: {} land tiles, {} water tiles ({:.1}% land)",
        map.width,
        map.height,
        map.num_land_tiles,
        water,
        100.0 * map.num_land_tiles as f64 / map.terrain.len() as f64
    );
    if map.num_land_tiles == 0 {
        return Err("Image classification produced no land tiles; check the source PNG.".into());
    }

    let spawns = image_map::spawns_from_info(args.info.as_deref(), src_w, src_h, &map);
    println!("Found {} spawn points", spawns.len());

    println!("Exporting...");
    exporter::export_map(ExportMapCtx {
        map_name: args.name.clone(),
        display_name: display_name.clone(),
        width: map.width,
        height: map.height,
        terrain: map.terrain,
        spawns,
        geo_bounds: None,
        single_player_config: args.single_player_config,
        force: args.force,
    })?;

    println!("Generation complete! Saved to assets/maps/{}", args.name);
    Ok(())
}
