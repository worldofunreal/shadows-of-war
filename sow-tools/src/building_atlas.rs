use image::ImageEncoder;
use image::imageops::FilterType;
use image::{ImageBuffer, Rgba, RgbaImage};
use serde_json::json;
use sha2::{Digest, Sha256};
use sow_core::game::BuildingKind;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

/// Most buildings fill one tile (about 100 CSS px at full zoom): 256 stays sharp up to 2.5x screens.
const BUILDING_CELL_PX: u32 = 256;
/// A city covers 2x2 tiles (about 190 CSS px of art), and its sheets hold ~470 px per level.
const CITY_CELL_PX: u32 = 512;
const CITY_COLUMNS: u32 = 4;
const UNIT_CELL_PX: u32 = 64;
const BADGE_CELL_PX: u32 = 128;
const GUTTER_PX: u32 = 2;
const ART_MARGIN_PX: u32 = 2;
const ART_ALPHA_CUTOFF: u8 = 8;
/// Building art stems in `assets/art/buildings`.
const BUILDING_KINDS: [(BuildingKind, &str); 9] = [
    (BuildingKind::City, "city"),
    (BuildingKind::TradingPost, "trading-post"),
    (BuildingKind::Factory, "factory"),
    (BuildingKind::Port, "port"),
    (BuildingKind::Tower, "tower"),
    (BuildingKind::MilitaryCamp, "military-camp"),
    (BuildingKind::Farm, "farm"),
    (BuildingKind::SAM, "sam"),
    (BuildingKind::MissileSilo, "silo"),
];
/// Nameplate and HUD badges, one strip in this order: `assets/art/icons/<name>.webp`.
/// The cell order is read by sow-render (`badge_atlas::CELLS`) and the HUD (`STATUS_CELLS`).
// ponytail: one 128px strip, 27 cells = 3456px; switch to a grid before it passes 4096px.
pub const BADGES: [&str; 27] = [
    "request",
    "allied",
    "traitor",
    "rank-1",
    "rank-2",
    "rank-3",
    "you",
    "disconnected",
    "upgrade-sparkle",
    "wilderness",
    "troops",
    "death",
    "radiation",
    "arrow-up",
    "gold",
    "boat",
    "clock",
    "shield",
    "range",
    "speed",
    "lod-city",
    "lod-tower",
    "lod-trading-post",
    "lod-port",
    "lod-military-camp",
    "lod-sam",
    "lod-silo",
];
/// Map movers, `assets/art/units/<name>.webp`, packed 4x2 in sow-render
/// `MoverSpriteId` order (embedded in the game, never published).
const UNITS: [&str; 7] = [
    "transport-ship",
    "trade-ship",
    "warship",
    "atom-bomb",
    "sam-missile",
    "hydrogen-bomb",
    "mirv",
];
const UNIT_COLUMNS: u32 = 4;
/// Runtime URLs the pipeline publishes the generated atlases under.
const BUILDING_ATLAS_URL: &str = "gameplay/buildings/atlas.webp";
const BADGE_ATLAS_URL: &str = "gameplay/icons/nameplate_status_atlas.webp";

pub struct PackBuildingAtlasArgs {
    pub art_root: PathBuf,
    pub generated_root: PathBuf,
    pub rust_manifest: PathBuf,
    pub badge_manifest: PathBuf,
}

fn art_source(dir: &Path, stem: &str) -> Result<PathBuf, Box<dyn Error + Send + Sync>> {
    let path = dir.join(format!("{stem}.webp"));
    path.is_file().then_some(path).ok_or_else(|| {
        format!(
            "missing art: {}",
            dir.join(format!("{stem}.webp")).display()
        )
        .into()
    })
}

fn building_art_source(dir: &Path, stem: &str) -> Option<PathBuf> {
    ["webp", "png"]
        .into_iter()
        .map(|extension| dir.join(format!("{stem}.{extension}")))
        .find(|path| path.is_file())
}

fn building_sheet_cells(
    sheet: &RgbaImage,
    levels: u8,
    cell_px: u32,
) -> Result<Vec<RgbaImage>, Box<dyn Error + Send + Sync>> {
    let (width, height) = sheet.dimensions();
    let (columns, rows) = match levels {
        4 => (2, 2),
        8 => (4, 2),
        _ => return Err("building sheets must contain four or eight grid cells".into()),
    };
    if width < columns || height < rows {
        return Err("building sheet is smaller than its sprite grid".into());
    }
    let edge = |extent: u32, part: u32, divisions: u32| {
        (u64::from(extent) * u64::from(part) / u64::from(divisions)) as u32
    };
    (0..u32::from(levels))
        .map(|index| {
            let column = index % columns;
            let row = index / columns;
            let left = edge(width, column, columns);
            let right = edge(width, column + 1, columns);
            let top = edge(height, row, rows);
            let bottom = edge(height, row + 1, rows);
            let frame =
                image::imageops::crop_imm(sheet, left, top, right - left, bottom - top).to_image();
            pixel_cell(&frame, cell_px)
        })
        .collect()
}

pub fn pack(args: PackBuildingAtlasArgs) -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut entries = Vec::new();
    let mut metadata = Vec::new();
    let dir = args.art_root.join("buildings");
    for (kind, stem) in BUILDING_KINDS {
        let name = kind.as_str();
        let mut add = |level, cell, source: &Path, digest| {
            entries.push((format!("{name}:{level}"), cell));
            let filename = source
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            metadata.push((name, level, filename, digest));
        };
        let source = building_art_source(&dir, stem);
        if let Some(source) = source {
            let bytes = fs::read(&source)?;
            let sheet = image::load_from_memory(&bytes)?.into_rgba8();
            let mut frames = building_sheet_cells(&sheet, kind.max_level(), building_cell_px(kind))
                .map_err(|error| format!("{}: {error}", source.display()))?;
            if kind == BuildingKind::Factory {
                // The Classical potters' court occupies the third source cell, while the
                // Medieval guild workshops occupy the second; order them by era in-game.
                frames.swap(1, 2);
            }
            let digest = sha256(&bytes);
            for (index, frame) in frames.into_iter().enumerate() {
                add(index as u8 + 1, frame, &source, digest.clone());
            }
        } else {
            for level in 1..=kind.max_level().min(4) {
                let source = building_art_source(&dir, &format!("{stem}-{level}"))
                    .ok_or_else(|| format!("missing sheet for {stem} or art for level {level}"))?;
                let bytes = fs::read(&source)?;
                let image = image::load_from_memory(&bytes)?.into_rgba8();
                add(
                    level,
                    pixel_cell(&image, building_cell_px(kind))?,
                    &source,
                    sha256(&bytes),
                );
            }
        }
    }

    // Cities get their own 512 px block under the 256 px grid, so one atlas stays under 4096 px.
    let (cities, others): (Vec<_>, Vec<_>) = entries
        .iter()
        .cloned()
        .partition(|(name, _)| name.starts_with("City:"));
    let small = pack_grid(&others, BUILDING_CELL_PX, GUTTER_PX, (others.len() as f32).sqrt().ceil() as u32)?;
    let big = pack_grid(&cities, CITY_CELL_PX, GUTTER_PX, CITY_COLUMNS)?;
    let mut atlas: RgbaImage = ImageBuffer::from_pixel(
        small.atlas.width().max(big.atlas.width()),
        small.atlas.height() + big.atlas.height(),
        Rgba([0, 0, 0, 0]),
    );
    image::imageops::overlay(&mut atlas, &small.atlas, 0, 0);
    image::imageops::overlay(&mut atlas, &big.atlas, 0, i64::from(small.atlas.height()));
    let mut by_name = std::collections::HashMap::new();
    for rect in small.rects {
        by_name.insert(rect.name.clone(), rect);
    }
    for mut rect in big.rects {
        rect.y += small.atlas.height();
        by_name.insert(rect.name.clone(), rect);
    }
    let rects = entries
        .iter()
        .map(|(name, _)| by_name.remove(name).ok_or("building atlas slot missing"))
        .collect::<Result<Vec<_>, _>>()?;
    let packed = PackAtlasResult { atlas, rects };
    let atlas_path = args.generated_root.join("buildings-atlas.webp");
    write_webp_if_changed(&packed.atlas, &atlas_path)?;

    let mut sprites = serde_json::Map::new();
    for ((kind, level, filename, digest), rect) in metadata.iter().zip(&packed.rects) {
        let cell = if *kind == BuildingKind::City.as_str() { CITY_CELL_PX } else { BUILDING_CELL_PX };
        if rect.name != format!("{kind}:{level}")
            || rect.w != cell
            || rect.h != cell
            || rect.x + rect.w > packed.atlas.width()
            || rect.y + rect.h > packed.atlas.height()
        {
            return Err(format!("invalid building atlas slot for {kind} level {level}").into());
        }
        let levels = sprites
            .entry((*kind).to_string())
            .or_insert_with(|| json!({}));
        let Some(levels) = levels.as_object_mut() else {
            return Err("building sprite levels are not an object".into());
        };
        levels.insert(
            level.to_string(),
            json!({
                "x": rect.x,
                "y": rect.y,
                "width": rect.w,
                "height": rect.h,
                "source": filename,
                "sha256": digest,
            }),
        );
    }

    let manifest = json!({
        "schema_version": 1,
        "atlas": BUILDING_ATLAS_URL,
        "atlas_width": packed.atlas.width(),
        "atlas_height": packed.atlas.height(),
        "cell_size": BUILDING_CELL_PX,
        "sprites": sprites,
    });
    write_if_changed(
        &args.generated_root.join("buildings-atlas.json"),
        format!("{}\n", serde_json::to_string_pretty(&manifest)?).as_bytes(),
    )?;
    write_if_changed(
        &args.rust_manifest,
        rust_registry(&packed.rects, packed.atlas.width(), packed.atlas.height())?.as_bytes(),
    )?;

    pack_badges(&args)?;
    pack_units(&args)?;
    println!(
        "✅ Atlases ready: {} ({}x{}, {} building levels), {} badges and {} units",
        atlas_path.display(),
        packed.atlas.width(),
        packed.atlas.height(),
        entries.len(),
        BADGES.len(),
        UNITS.len(),
    );
    Ok(())
}

fn building_cell_px(kind: BuildingKind) -> u32 {
    if kind == BuildingKind::City { CITY_CELL_PX } else { BUILDING_CELL_PX }
}

fn pack_units(args: &PackBuildingAtlasArgs) -> Result<(), Box<dyn Error + Send + Sync>> {
    let rows = (UNITS.len() as u32).div_ceil(UNIT_COLUMNS);
    let mut grid = ImageBuffer::from_pixel(
        UNIT_CELL_PX * UNIT_COLUMNS,
        UNIT_CELL_PX * rows,
        Rgba([0, 0, 0, 0]),
    );
    for (index, name) in UNITS.iter().enumerate() {
        let source = art_source(&args.art_root.join("units"), name)?;
        let image = image::load_from_memory(&fs::read(&source)?)?.to_rgba8();
        let index = index as u32;
        image::imageops::overlay(
            &mut grid,
            &pixel_cell(&image, UNIT_CELL_PX)?,
            i64::from(index % UNIT_COLUMNS * UNIT_CELL_PX),
            i64::from(index / UNIT_COLUMNS * UNIT_CELL_PX),
        );
    }
    write_webp_if_changed(&grid, &args.generated_root.join("units-atlas.webp"))
}

/// One horizontal strip so the HUD can address a badge with a single CSS
/// background-position and the renderer with `index / count`.
fn pack_badges(args: &PackBuildingAtlasArgs) -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut strip = ImageBuffer::from_pixel(
        BADGE_CELL_PX * BADGES.len() as u32,
        BADGE_CELL_PX,
        Rgba([0, 0, 0, 0]),
    );
    for (index, name) in BADGES.iter().enumerate() {
        let source = art_source(&args.art_root.join("icons"), name)?;
        let image = image::load_from_memory(&fs::read(&source)?)?.to_rgba8();
        let cell = pixel_cell(&image, BADGE_CELL_PX)?;
        image::imageops::overlay(
            &mut strip,
            &cell,
            i64::from(BADGE_CELL_PX) * index as i64,
            0,
        );
    }
    write_webp_if_changed(&strip, &args.generated_root.join("badges-atlas.webp"))?;
    let manifest = json!({
        "schema_version": 1,
        "atlas": BADGE_ATLAS_URL,
        "cell_size": BADGE_CELL_PX,
        "cells": BADGES,
    });
    write_if_changed(
        &args.generated_root.join("badges-atlas.json"),
        format!("{}\n", serde_json::to_string_pretty(&manifest)?).as_bytes(),
    )?;
    let cells = BADGES
        .iter()
        .map(|name| format!("    \"{name}\",\n"))
        .collect::<String>();
    write_if_changed(
        &args.badge_manifest,
        format!(
            "// @generated by sow-tools pack-building-atlas; do not edit.\n\
             pub(crate) const CELLS: [&str; {}] = [\n{cells}];\n",
            BADGES.len()
        )
        .as_bytes(),
    )?;
    Ok(())
}

fn pixel_cell(source: &RgbaImage, cell_px: u32) -> Result<RgbaImage, Box<dyn Error + Send + Sync>> {
    let mut bounds = (source.width(), source.height(), 0, 0);
    let mut found = false;
    for (x, y, pixel) in source.enumerate_pixels() {
        if pixel.0[3] <= ART_ALPHA_CUTOFF {
            continue;
        }
        found = true;
        bounds.0 = bounds.0.min(x);
        bounds.1 = bounds.1.min(y);
        bounds.2 = bounds.2.max(x + 1);
        bounds.3 = bounds.3.max(y + 1);
    }
    if !found {
        return Err("art source image is fully transparent".into());
    }

    let cropped = image::imageops::crop_imm(
        source,
        bounds.0,
        bounds.1,
        bounds.2 - bounds.0,
        bounds.3 - bounds.1,
    )
    .to_image();
    let max_side = cell_px - GUTTER_PX * 2 - ART_MARGIN_PX * 2;
    let scale =
        (max_side as f32 / cropped.width() as f32).min(max_side as f32 / cropped.height() as f32);
    let width = ((cropped.width() as f32 * scale).round() as u32).clamp(1, max_side);
    let height = ((cropped.height() as f32 * scale).round() as u32).clamp(1, max_side);
    let filter = if cell_px == UNIT_CELL_PX && scale > 1.0 {
        FilterType::Nearest
    } else {
        FilterType::Lanczos3
    };
    let resized = image::imageops::resize(&cropped, width, height, filter);

    let mut cell = ImageBuffer::from_pixel(cell_px, cell_px, Rgba([0, 0, 0, 0]));
    let x = (cell_px - width) / 2;
    let y = (cell_px - height) / 2;
    image::imageops::overlay(&mut cell, &resized, x.into(), y.into());
    Ok(cell)
}

fn write_webp_if_changed(
    atlas: &RgbaImage,
    path: &Path,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    write_if_changed(path, &encode_webp(atlas)?)
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn Error + Send + Sync>> {
    if fs::read(path).is_ok_and(|existing| existing == bytes) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)?;
    Ok(())
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn rust_registry(
    rects: &[PackedGlyph],
    atlas_width: u32,
    atlas_height: u32,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    let slots = rects
        .iter()
        .map(|rect| -> Result<String, Box<dyn Error + Send + Sync>> {
            let Some((kind, raw_level)) = rect.name.split_once(':') else {
                return Err("building atlas key must contain kind:level".into());
            };
            if !BuildingKind::ALL.iter().any(|known| known.as_str() == kind) {
                return Err(format!("unknown building kind in atlas: {kind}").into());
            }
            let level: u8 = raw_level.parse()?;
            Ok(format!(
                "        (sow_core::game::BuildingKind::{kind}, {level}) => Some([{}, {}, {}, {}]),\n",
                rect.x, rect.y, rect.w, rect.h
            ))
    })
        .collect::<Result<String, _>>()?;
    Ok(format!(
        concat!(
            "// @generated by sow-tools pack-building-atlas; do not edit.\n",
            "pub(crate) const ATLAS_WIDTH: u32 = {atlas_width};\n",
            "pub(crate) const ATLAS_HEIGHT: u32 = {atlas_height};\n",
            "pub(crate) fn uv_rect(kind: sow_core::game::BuildingKind, level: u8) -> Option<[f32; 4]> {{\n",
            "    let Some([x, y, width, height]) = (match (kind, level.max(1)) {{\n",
            "{slots}",
            "        _ => None,\n",
            "    }}) else {{\n",
            "        return None;\n",
            "    }};\n",
            "    Some([\n",
            "        x as f32 / ATLAS_WIDTH as f32,\n",
            "        y as f32 / ATLAS_HEIGHT as f32,\n",
            "        (x + width) as f32 / ATLAS_WIDTH as f32,\n",
            "        (y + height) as f32 / ATLAS_HEIGHT as f32,\n",
            "    ])\n",
            "}}\n"
        ),
        atlas_width = atlas_width,
        atlas_height = atlas_height,
        slots = slots
    ))
}

pub(crate) struct PackedGlyph {
    pub(crate) name: String,
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) w: u32,
    pub(crate) h: u32,
}

pub(crate) struct PackAtlasResult {
    pub(crate) atlas: RgbaImage,
    pub(crate) rects: Vec<PackedGlyph>,
}

pub(crate) fn pack_grid(
    entries: &[(String, RgbaImage)],
    cell: u32,
    gutter: u32,
    cols: u32,
) -> Result<PackAtlasResult, Box<dyn std::error::Error + Send + Sync>> {
    let n = entries.len() as u32;
    let rows = n.div_ceil(cols);
    let tile = cell + gutter * 2;
    let w = cols * tile;
    let h = rows * tile;
    let mut atlas: RgbaImage = ImageBuffer::from_pixel(w, h, Rgba([0, 0, 0, 0]));
    let mut rects = Vec::new();
    for (i, (name, img)) in entries.iter().enumerate() {
        let col = (i as u32) % cols;
        let row = (i as u32) / cols;
        let x = col * tile + gutter;
        let y = row * tile + gutter;
        image::imageops::overlay(&mut atlas, img, x.into(), y.into());
        rects.push(PackedGlyph {
            name: name.clone(),
            x,
            y,
            w: cell,
            h: cell,
        });
    }
    Ok(PackAtlasResult { atlas, rects })
}

pub(crate) fn encode_webp(
    atlas: &RgbaImage,
) -> Result<Vec<u8>, Box<dyn std::error::Error + Send + Sync>> {
    let mut bytes = Vec::new();
    let encoder = image::codecs::webp::WebPEncoder::new_lossless(&mut bytes);
    encoder.write_image(
        atlas.as_raw(),
        atlas.width(),
        atlas.height(),
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(bytes)
}
