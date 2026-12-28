use crate::context::RenderContext;
use crate::text::msdf::{FontAtlas, MsdfChar};
use crate::text::texture::{AvatarAtlasTexture, FontAtlasTexture, TextAtlasImages};
use crate::text::types::{
    BuildingMarkerInstance, BuildingMarkerShape, KIND_BUILDING_GLOW, KIND_BUILDING_MARKER,
    KIND_BUILDING_OUTLINE, KIND_BUILDING_SPRITE, KIND_CROSS, KIND_DISC, KIND_GLYPH, KIND_ICON,
    KIND_LANDING_BEACON, KIND_ORDER_LINE, KIND_ORDER_PING, KIND_PROGRESS_BAR, KIND_RANGE_FIELD,
    KIND_RECT, KIND_RING, KIND_ROUNDED_RECT, KIND_ROUTE, KIND_ROUTE_JUNCTION, KIND_SELECTION_RING,
    KIND_SPRITE, KIND_STATUS_SPRITE, KIND_STREAK_FIRE, KIND_TRIANGLE, NameplateStatusSprite,
    OrderPingStyle, OutlineStyle, RangeField, TextGlobals, TextGradient, TextInstanceGpu,
    TextPaintStyle, TextShaderData,
};
use blade_graphics as gpu;

pub fn building_sprite_uv(kind: sow_core::game::BuildingKind, level: u8) -> Option<[f32; 4]> {
    let clamped = level.clamp(1, kind.max_level());
    if let Some(uv) = (1..=clamped)
        .rev()
        .find_map(|lvl| crate::text::building_atlas::uv_rect(kind, lvl))
    {
        if kind == sow_core::game::BuildingKind::Tower && clamped >= 5 {
            // Until tower-5..8 art is packed, show the SAM sprite for Lv5+ Towers.
            if crate::text::building_atlas::uv_rect(kind, clamped).is_none()
                && let Some(sam_uv) = crate::text::building_atlas::uv_rect(
                    sow_core::game::BuildingKind::SAM,
                    clamped - 4,
                )
            {
                return Some(sam_uv);
            }
        }
        return Some(uv);
    }
    if kind == sow_core::game::BuildingKind::Farm {
        return (1..=clamped)
            .rev()
            .find_map(|lvl| {
                crate::text::building_atlas::uv_rect(sow_core::game::BuildingKind::TradingPost, lvl)
            })
            .or_else(|| {
                crate::text::building_atlas::uv_rect(sow_core::game::BuildingKind::City, 1)
            });
    }
    None
}

pub const MAX_TEXT_GLYPHS: usize = 32_768;
// Instances held back from every layer except world feedback (payout and death popups).
// Feedback is drawn last in the frame, so without this tail a busy frame drops it silently.
const WORLD_FEEDBACK_RESERVED_INSTANCES: usize = 1024;
const RING_AA_MARGIN: f32 = 1.5;
const CROSS_AA_MARGIN: f32 = 1.0;
const BUILDING_MARKER_ART_RATIO: f32 = 0.68;
#[cfg(not(target_arch = "wasm32"))]
const ARABIC_FONT_BYTES: &[u8] =
    include_bytes!("../../../sow-web/site/fonts/noto-sans-arabic-regular.ttf");

/// The web build downloads the Arabic shaping font only after a name needs it; until then
/// Arabic runs are left out and `arabic_font_wanted` asks the client to fetch it.
#[cfg(target_arch = "wasm32")]
static ARABIC_FONT: std::sync::OnceLock<&'static [u8]> = std::sync::OnceLock::new();
static ARABIC_FONT_WANTED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Install the downloaded Arabic font. Returns false if it does not parse or one is installed.
#[cfg(target_arch = "wasm32")]
pub fn set_arabic_font(bytes: Vec<u8>) -> bool {
    if rustybuzz::Face::from_slice(&bytes, 0).is_none() {
        return false;
    }
    ARABIC_FONT.set(Vec::leak(bytes)).is_ok()
}

/// True once some text needed the Arabic font and it is not installed yet.
pub fn arabic_font_wanted() -> bool {
    ARABIC_FONT_WANTED.load(std::sync::atomic::Ordering::Relaxed) && arabic_font_bytes().is_none()
}

/// Changes when the Arabic font arrives, so callers that cache shaped text re-prepare it.
pub fn arabic_font_generation() -> u32 {
    u32::from(arabic_font_bytes().is_some())
}

fn arabic_font_bytes() -> Option<&'static [u8]> {
    #[cfg(target_arch = "wasm32")]
    return ARABIC_FONT.get().copied();
    #[cfg(not(target_arch = "wasm32"))]
    return Some(ARABIC_FONT_BYTES);
}

fn arabic_face() -> Option<&'static rustybuzz::Face<'static>> {
    static FACE: std::sync::OnceLock<rustybuzz::Face<'static>> = std::sync::OnceLock::new();
    if let Some(face) = FACE.get() {
        return Some(face);
    }
    let Some(bytes) = arabic_font_bytes() else {
        ARABIC_FONT_WANTED.store(true, std::sync::atomic::Ordering::Relaxed);
        return None;
    };
    Some(FACE.get_or_init(|| {
        rustybuzz::Face::from_slice(bytes, 0).expect("Arabic font was validated before install")
    }))
}

#[inline]
fn clamp_arc_phase(phase: f32) -> f32 {
    if phase.is_finite() {
        phase.rem_euclid(1.0)
    } else {
        0.0
    }
}

/// Layout bounds returned by the same atlas-aware measurement used by the GPU text path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextMeasure {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug)]
struct PreparedTextItem {
    offset: [f32; 2],
    size: [f32; 2],
    uv_rect: [f32; 4],
}

/// Atlas-shaped text. Character spacing and alignment are resolved at creation;
/// drawing can only translate and uniformly scale the prepared geometry.
#[derive(Clone, Debug)]
pub struct PreparedText {
    items: Vec<PreparedTextItem>,
    advance_width: f32,
    align_x: f32,
    font_size: f32,
    line_height: f32,
    visual_bounds: Option<[f32; 4]>,
    complete: bool,
}

impl PreparedText {
    pub fn instance_count(&self) -> usize {
        if self.complete {
            self.items.len()
        } else {
            usize::MAX
        }
    }

    pub fn measure_at(&self, font_size: f32) -> TextMeasure {
        let scale = font_size.max(0.0) / self.font_size;
        TextMeasure {
            width: self.advance_width * scale,
            height: self.line_height * scale,
        }
    }

    /// Bounds of the exact glyph quads emitted at this size,
    /// relative to the same anchor passed to `push_prepared_text`.
    pub fn visual_bounds_at(&self, font_size: f32) -> Option<[f32; 4]> {
        let scale = font_size.max(0.0) / self.font_size;
        self.visual_bounds
            .map(|bounds| bounds.map(|value| value * scale))
    }
}

impl Default for PreparedText {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            advance_width: 0.0,
            align_x: 0.0,
            font_size: 48.0,
            line_height: 0.0,
            visual_bounds: None,
            complete: true,
        }
    }
}

fn prepared_text_bounds(
    items: &[PreparedTextItem],
    advance_width: f32,
    align_x: f32,
) -> Option<[f32; 4]> {
    let scale = 1.0;
    let align_offset = advance_width * align_x * scale;
    let mut bounds = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for item in items {
        let x = item.offset[0] * scale - align_offset;
        let y = item.offset[1] * scale;
        let width = item.size[0] * scale;
        let height = item.size[1] * scale;
        bounds[0] = bounds[0].min(x);
        bounds[1] = bounds[1].min(y);
        bounds[2] = bounds[2].max(x + width);
        bounds[3] = bounds[3].max(y + height);
    }
    bounds[0].is_finite().then_some(bounds)
}

fn outlined_geometry_scaled(
    screen_pos: [f32; 2],
    half_size: [f32; 2],
    outline: OutlineStyle,
) -> ([f32; 2], [f32; 2], [f32; 4]) {
    let padding = outline.effect_padding();
    let quad_half_x = half_size[0].max(0.0) + padding;
    let quad_half_y = half_size[1].max(0.0) + padding;
    let width = quad_half_x * 2.0;
    let height = quad_half_y * 2.0;
    let content_min_x = if width > 0.0 { padding / width } else { 0.0 };
    let content_min_y = if height > 0.0 { padding / height } else { 0.0 };
    (
        [screen_pos[0] - quad_half_x, screen_pos[1] - quad_half_y],
        [width, height],
        [
            content_min_x,
            content_min_y,
            1.0 - content_min_x,
            1.0 - content_min_y,
        ],
    )
}

fn outlined_instance_scaled(
    uv_rect: [f32; 4],
    screen_pos: [f32; 2],
    half_size: [f32; 2],
    tint: [f32; 4],
    outline: OutlineStyle,
    underlay_softness: f32,
    kind: f32,
) -> TextInstanceGpu {
    let (screen_pos, size, content_rect) = outlined_geometry_scaled(screen_pos, half_size, outline);
    TextInstanceGpu {
        screen_pos,
        size,
        uv_rect,
        content_rect,
        color: tint,
        outline_color: outline.color,
        face_dilate: outline.reference_diameter,
        outline_thickness: outline.thickness,
        underlay_offset_y: outline.shadow_y,
        underlay_softness,
        kind,
    }
}

fn troop_icon_tint(alpha: f32) -> [f32; 4] {
    [1.0, 1.0, 1.0, alpha]
}

/// Shapes `text` with the msdf atlas; characters the atlas lacks are skipped.
fn shape_text(
    atlas: &FontAtlas,
    text: &str,
    char_spacing: f32,
    mut emit: impl FnMut(PreparedTextItem),
) -> (f32, usize) {
    shape_text_inner(atlas, text, char_spacing, &mut emit)
}

fn shape_text_inner(
    atlas: &FontAtlas,
    text: &str,
    char_spacing: f32,
    emit: &mut dyn FnMut(PreparedTextItem),
) -> (f32, usize) {
    if text.chars().any(is_arabic_character) {
        return shape_bidi_text(atlas, text, char_spacing, emit);
    }

    let atlas_width = atlas.atlas.common.scale_w.max(1) as f32;
    let atlas_height = atlas.atlas.common.scale_h.max(1) as f32;
    let base = atlas.atlas.common.base as f32;
    let mut advance = 0.0f32;
    let mut item_count = 0usize;
    let mut prev_char = Option::<char>::None;

    for ch in text.chars() {
        if let Some(glyph) = atlas.char_map.get(&ch) {
            let kern = prev_char
                .and_then(|previous| atlas.kerning_map.get(&(previous, ch)))
                .copied()
                .unwrap_or(0) as f32;
            emit(PreparedTextItem {
                offset: [
                    advance + glyph.xoffset as f32 + kern * char_spacing,
                    -base + glyph.yoffset as f32,
                ],
                size: [glyph.width as f32, glyph.height as f32],
                uv_rect: [
                    glyph.x as f32 / atlas_width,
                    glyph.y as f32 / atlas_height,
                    (glyph.x + glyph.width) as f32 / atlas_width,
                    (glyph.y + glyph.height) as f32 / atlas_height,
                ],
            });
            item_count = item_count.saturating_add(1);
            advance += (glyph.xadvance as f32 + kern) * char_spacing;
            prev_char = Some(ch);
            continue;
        }

        prev_char = None;
    }
    (advance, item_count)
}

fn is_arabic_character(ch: char) -> bool {
    matches!(
        ch as u32,
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
    )
}

fn shape_bidi_text(
    atlas: &FontAtlas,
    text: &str,
    char_spacing: f32,
    emit: &mut dyn FnMut(PreparedTextItem),
) -> (f32, usize) {
    let bidi = unicode_bidi::BidiInfo::new(text, None);
    let Some(paragraph) = bidi.paragraphs.first() else {
        return (0.0, 0);
    };
    let (levels, runs) = bidi.visual_runs(paragraph, 0..text.len());
    let mut advance = 0.0;
    let mut item_count = 0usize;

    for run in runs {
        let run_text = &text[run.clone()];
        if run_text.chars().any(is_arabic_character) {
            let (run_advance, count) = shape_arabic_run(
                atlas,
                run_text,
                levels[run.start].is_rtl(),
                char_spacing,
                emit,
                advance,
            );
            advance += run_advance;
            item_count = item_count.saturating_add(count);
        } else {
            let run_start = advance;
            let (run_advance, count) =
                shape_text_inner(atlas, run_text, char_spacing, &mut |mut item| {
                    item.offset[0] += run_start;
                    emit(item);
                });
            advance += run_advance;
            item_count = item_count.saturating_add(count);
        }
    }
    (advance, item_count)
}

fn shape_arabic_run(
    atlas: &FontAtlas,
    text: &str,
    right_to_left: bool,
    char_spacing: f32,
    emit: &mut dyn FnMut(PreparedTextItem),
    initial_advance: f32,
) -> (f32, usize) {
    let Some(face) = arabic_face() else {
        return (0.0, 0);
    };
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.set_direction(if right_to_left {
        rustybuzz::Direction::RightToLeft
    } else {
        rustybuzz::Direction::LeftToRight
    });
    buffer.guess_segment_properties();
    let shaped = rustybuzz::shape(face, &[], buffer);
    let infos = shaped.glyph_infos();
    let positions = shaped.glyph_positions();
    let font_scale = atlas.atlas.info.size.max(1) as f32 / face.units_per_em().max(1) as f32;
    let glyphs: Vec<Option<(&MsdfChar, bool)>> = infos
        .iter()
        .map(|info| {
            atlas
                .arabic_glyph_map
                .get(&info.glyph_id)
                .map(|glyph| (glyph, false))
                .or_else(|| {
                    let character = text
                        .get(info.cluster as usize..)
                        .and_then(|tail| tail.chars().next())
                        .filter(|character| {
                            !is_arabic_character(*character) && !character.is_whitespace()
                        })?;
                    atlas.char_map.get(&character).map(|glyph| (glyph, true))
                })
        })
        .collect();
    let advances: Vec<f32> = positions
        .iter()
        .zip(&glyphs)
        .map(|(position, glyph)| {
            let advance = match glyph {
                Some((glyph, true)) => glyph.xadvance as f32 * char_spacing,
                _ => position.x_advance as f32 * font_scale * char_spacing,
            };
            if right_to_left {
                advance.abs()
            } else {
                advance
            }
        })
        .collect();
    let run_advance: f32 = advances.iter().sum();
    let mut pen_x = if right_to_left {
        initial_advance + run_advance
    } else {
        initial_advance
    };
    let atlas_width = atlas.atlas.common.scale_w.max(1) as f32;
    let atlas_height = atlas.atlas.common.scale_h.max(1) as f32;
    let base = atlas.atlas.common.base as f32;
    let mut item_count = 0usize;

    for ((position, advance), glyph) in positions.iter().zip(advances).zip(glyphs) {
        let glyph = glyph.map(|(glyph, _)| glyph);
        if let Some(glyph) = glyph {
            emit(PreparedTextItem {
                offset: [
                    pen_x + glyph.xoffset as f32 + position.x_offset as f32 * font_scale,
                    -base + glyph.yoffset as f32 - position.y_offset as f32 * font_scale,
                ],
                size: [glyph.width as f32, glyph.height as f32],
                uv_rect: [
                    glyph.x as f32 / atlas_width,
                    glyph.y as f32 / atlas_height,
                    (glyph.x + glyph.width) as f32 / atlas_width,
                    (glyph.y + glyph.height) as f32 / atlas_height,
                ],
            });
            item_count = item_count.saturating_add(1);
        }
        pen_x += if right_to_left { -advance } else { advance };
    }

    (run_advance, item_count)
}

fn glyph_content_rect(
    offset_x: f32,
    offset_y: f32,
    width: f32,
    height: f32,
    visual_bounds: Option<[f32; 4]>,
) -> [f32; 4] {
    let Some([bx0, by0, bx1, by1]) = visual_bounds else {
        return [0.0, 0.0, 1.0, 1.0];
    };
    let bw = (bx1 - bx0).max(1e-4);
    let bh = (by1 - by0).max(1e-4);
    [
        (offset_x - bx0) / bw,
        (offset_y - by0) / bh,
        (offset_x + width - bx0) / bw,
        (offset_y + height - by0) / bh,
    ]
}

fn emit_prepared_text(
    instances: &mut Vec<TextInstanceGpu>,
    items: &[PreparedTextItem],
    advance_width: f32,
    align_x: f32,
    font_unit: f32,
    scale: f32,
    pos: [f32; 2],
    color: [f32; 4],
    settings: TextPaintStyle,
    visual_bounds: Option<[f32; 4]>,
) {
    let font_scale = scale / font_unit;
    let align_offset = advance_width * align_x * font_scale;
    let unscaled_align = advance_width * align_x;
    for item in items {
        let offset_x = item.offset[0] * font_scale - align_offset;
        let offset_y = item.offset[1] * font_scale;
        let size = [item.size[0] * font_scale, item.size[1] * font_scale];
        let content_rect = glyph_content_rect(
            item.offset[0] - unscaled_align,
            item.offset[1],
            item.size[0],
            item.size[1],
            visual_bounds,
        );
        instances.push(TextInstanceGpu {
            screen_pos: [pos[0] + offset_x, pos[1] + offset_y],
            size,
            uv_rect: item.uv_rect,
            content_rect,
            color,
            outline_color: settings.outline.color,
            face_dilate: settings.face_dilate,
            outline_thickness: settings.outline.thickness,
            underlay_offset_y: settings.outline.shadow_y,
            underlay_softness: settings.underlay_softness,
            kind: KIND_GLYPH,
        });
    }
}

fn emit_prepared_text_if_fits(
    instances: &mut Vec<TextInstanceGpu>,
    items: &[PreparedTextItem],
    advance_width: f32,
    align_x: f32,
    font_unit: f32,
    scale: f32,
    pos: [f32; 2],
    color: [f32; 4],
    settings: TextPaintStyle,
    visual_bounds: Option<[f32; 4]>,
    instance_limit: usize,
) -> bool {
    if instances.len().saturating_add(items.len()) > instance_limit {
        return false;
    }
    emit_prepared_text(
        instances,
        items,
        advance_width,
        align_x,
        font_unit,
        scale,
        pos,
        color,
        settings,
        visual_bounds,
    );
    true
}

fn ring_geometry(center: [f32; 2], radius: f32) -> ([f32; 2], [f32; 2], [f32; 4]) {
    let radius = radius.max(0.0);
    let outer = radius + RING_AA_MARGIN;
    let content_min = RING_AA_MARGIN / (outer * 2.0);
    (
        [center[0] - outer, center[1] - outer],
        [outer * 2.0, outer * 2.0],
        [
            content_min,
            content_min,
            1.0 - content_min,
            1.0 - content_min,
        ],
    )
}

fn cross_geometry(center: [f32; 2], half_size: f32) -> ([f32; 2], [f32; 2], [f32; 4]) {
    let half_size = half_size.max(0.0);
    let outer = half_size + CROSS_AA_MARGIN;
    let content_min = CROSS_AA_MARGIN / (outer * 2.0);
    (
        [center[0] - outer, center[1] - outer],
        [outer * 2.0, outer * 2.0],
        [
            content_min,
            content_min,
            1.0 - content_min,
            1.0 - content_min,
        ],
    )
}

struct BuildingOutline {
    center: [f32; 2],
    half_size: [f32; 2],
    uv_rect: [f32; 4],
    opacity: f32,
}

pub struct TextRenderer {
    pub font_atlas_desc: FontAtlas,
    pub font_atlas_tex: FontAtlasTexture,
    avatar_atlas: AvatarAtlasTexture,
    building_atlas_tex: FontAtlasTexture,
    status_atlas_tex: FontAtlasTexture,
    prepared_text_scratch: Vec<PreparedTextItem>,
    pipeline: gpu::RenderPipeline,
    #[cfg(target_arch = "wasm32")]
    pipeline_ready: bool,
    buffers: [crate::UploadRingSlot; crate::RENDER_UPLOAD_RING_LEN],
    buffer_slot: usize,
    sampler: gpu::Sampler,
    avatar_sampler: gpu::Sampler,
    building_sampler: gpu::Sampler,
    status_sampler: gpu::Sampler,
    /// 1x1 stand-in so the terrain bindings stay complete on UI-only frames.
    terrain_dummy_tex: gpu::Texture,
    terrain_dummy_view: gpu::TextureView,
    terrain_view: gpu::TextureView,
    relief_view: gpu::TextureView,
    terrain_map: [f32; 2],
    terrain_relief: [f32; 4],
    terrain_enabled: bool,
    time_secs: f32,
    upload_instances: Vec<TextInstanceGpu>,
    feedback_pass: bool,
    building_outlines: Vec<BuildingOutline>,
    max_building_outline_half_width: f32,
}

impl TextRenderer {
    pub fn new(
        context: &gpu::Context,
        surface_format: gpu::TextureFormat,
        atlases: &TextAtlasImages,
    ) -> Self {
        let font_atlas_desc = FontAtlas::load_static();
        // The font atlas holds signed distances (linear data); building and status art is sRGB.
        #[cfg(target_arch = "wasm32")]
        let (font_atlas_tex, building_atlas_tex, status_atlas_tex) = (
            FontAtlasTexture::from_image_bitmap(
                context,
                &atlases.text,
                "font_atlas",
                gpu::TextureFormat::Rgba8Unorm,
            ),
            FontAtlasTexture::from_image_bitmap(
                context,
                &atlases.buildings,
                "building_atlas",
                gpu::TextureFormat::Rgba8UnormSrgb,
            ),
            FontAtlasTexture::from_image_bitmap(
                context,
                &atlases.badges,
                "nameplate_status_atlas",
                gpu::TextureFormat::Rgba8UnormSrgb,
            ),
        );
        #[cfg(not(target_arch = "wasm32"))]
        let (font_atlas_tex, building_atlas_tex, status_atlas_tex) = {
            let _: &TextAtlasImages = atlases;
            (
                FontAtlasTexture::from_bytes(
                    context,
                    crate::FONT_ATLAS_BYTES,
                    "font_atlas",
                    gpu::TextureFormat::Rgba8Unorm,
                ),
                FontAtlasTexture::from_bytes(
                    context,
                    crate::BUILDING_ATLAS_BYTES,
                    "building_atlas",
                    gpu::TextureFormat::Rgba8UnormSrgb,
                ),
                FontAtlasTexture::from_bytes(
                    context,
                    crate::NAMEPLATE_STATUS_ATLAS_BYTES,
                    "nameplate_status_atlas",
                    gpu::TextureFormat::Rgba8UnormSrgb,
                ),
            )
        };
        let avatar_atlas = AvatarAtlasTexture::new(context);
        let shader_template = include_str!("../shaders/text_glow.wgsl").replace(
            "__BUILDING_MARKER_LOD_FUNCTIONS__",
            &BuildingMarkerShape::lod_shader_functions(),
        );
        let shader_source = crate::shader_params::prepare_shader("TEXT_", &shader_template);
        let shader = context.create_shader(gpu::ShaderDesc {
            source: &shader_source,
            naga_module: None,
        });
        assert_eq!(
            std::mem::size_of::<TextGlobals>(),
            shader.get_struct_size("TextGlobals") as usize,
        );

        let text_layout = <TextShaderData as gpu::ShaderData>::layout();
        let text_vertex_layout = <TextInstanceGpu as gpu::Vertex>::layout();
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
        // manually, so text/emoji aren't darker than native. Same as map.wgsl.
        let fragment_entry = if matches!(surface_format, gpu::TextureFormat::Rgba8Unorm) {
            "fs_main_srgb"
        } else {
            "fs_main"
        };

        let pipeline_desc = gpu::RenderPipelineDesc {
            name: "text_glow_pipeline",
            data_layouts: &[&text_layout],
            vertex: shader.at("vs_main"),
            vertex_fetches: &[gpu::VertexFetchState {
                layout: &text_vertex_layout,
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

        const INITIAL_TEXT_UPLOAD_BYTES: u64 = 256 * 1024;
        let max_text_upload_bytes =
            (MAX_TEXT_GLYPHS * std::mem::size_of::<TextInstanceGpu>()) as u64;
        let buffers = std::array::from_fn(|_| {
            crate::UploadRingSlot::new(
                context,
                "text_glow_instances",
                INITIAL_TEXT_UPLOAD_BYTES.min(max_text_upload_bytes),
            )
        });

        let sampler = context.create_sampler(gpu::SamplerDesc {
            name: "font_atlas_sampler",
            mag_filter: gpu::FilterMode::Linear,
            min_filter: gpu::FilterMode::Linear,
            ..Default::default()
        });

        let avatar_sampler = context.create_sampler(gpu::SamplerDesc {
            name: "avatar_atlas_sampler",
            mag_filter: gpu::FilterMode::Linear,
            min_filter: gpu::FilterMode::Linear,
            ..Default::default()
        });

        let building_sampler = context.create_sampler(gpu::SamplerDesc {
            name: "building_atlas_pixel_sampler",
            mag_filter: gpu::FilterMode::Nearest,
            min_filter: gpu::FilterMode::Linear,
            ..Default::default()
        });

        let status_sampler = context.create_sampler(gpu::SamplerDesc {
            name: "nameplate_status_pixel_sampler",
            mag_filter: gpu::FilterMode::Nearest,
            min_filter: gpu::FilterMode::Nearest,
            ..Default::default()
        });

        let terrain_dummy_tex = context.create_texture(gpu::TextureDesc {
            name: "text_terrain_dummy",
            format: gpu::TextureFormat::Rgba8Unorm,
            size: gpu::Extent {
                width: 1,
                height: 1,
                depth: 1,
            },
            dimension: gpu::TextureDimension::D2,
            array_layer_count: 1,
            mip_level_count: 1,
            sample_count: 1,
            usage: gpu::TextureUsage::RESOURCE,
            external: None,
        });
        let terrain_dummy_view = context.create_texture_view(
            terrain_dummy_tex,
            gpu::TextureViewDesc {
                name: "text_terrain_dummy_view",
                format: gpu::TextureFormat::Rgba8Unorm,
                dimension: gpu::ViewDimension::D2,
                subresources: &gpu::TextureSubresources::default(),
            },
        );

        Self {
            font_atlas_desc,
            font_atlas_tex,
            avatar_atlas,
            building_atlas_tex,
            status_atlas_tex,
            prepared_text_scratch: Vec::with_capacity(32),
            pipeline,
            #[cfg(target_arch = "wasm32")]
            pipeline_ready: false,
            buffers,
            buffer_slot: 0,
            sampler,
            avatar_sampler,
            building_sampler,
            status_sampler,
            terrain_dummy_tex,
            terrain_dummy_view,
            terrain_view: terrain_dummy_view,
            relief_view: terrain_dummy_view,
            terrain_map: [0.0; 2],
            terrain_relief: [1.0, 1.0, 1.0, 0.0],
            terrain_enabled: false,
            time_secs: 0.0,
            upload_instances: Vec::with_capacity(4096),
            feedback_pass: false,
            building_outlines: Vec::new(),
            max_building_outline_half_width: 0.0,
        }
    }

    /// Bind the world's terrain + baked relief light so ground primitives (roads,
    /// junctions) shade with the same elevation, hillshade and cast shadows as the
    /// map. Pass `relief: None` / `enabled: false` for flat or UI-only frames.
    pub fn set_terrain_view(
        &mut self,
        terrain: gpu::TextureView,
        relief: Option<(gpu::TextureView, [f32; 2])>,
        map_size: [f32; 2],
        base_gain: [f32; 2],
        enabled: bool,
    ) {
        self.terrain_view = terrain;
        self.relief_view = relief.map_or(self.terrain_dummy_view, |(view, _)| view);
        self.terrain_map = map_size;
        self.terrain_relief = [
            relief.map_or(1.0, |(_, step)| step[0]),
            relief.map_or(1.0, |(_, step)| step[1]),
            base_gain[0],
            base_gain[1],
        ];
        self.terrain_enabled = enabled && relief.is_some();
    }

    pub fn clear_terrain_view(&mut self) {
        self.terrain_view = self.terrain_dummy_view;
        self.relief_view = self.terrain_dummy_view;
        self.terrain_map = [0.0; 2];
        self.terrain_relief = [1.0, 1.0, 1.0, 0.0];
        self.terrain_enabled = false;
    }

    /// Transition all atlas textures to a defined layout before first use. Must be called once
    /// (alongside `upload_atlas`) before any draw.
    pub fn init_textures(&self, encoder: &mut gpu::CommandEncoder) {
        encoder.init_texture(self.font_atlas_tex.texture);
        self.avatar_atlas.init(encoder);
        encoder.init_texture(self.building_atlas_tex.texture);
        encoder.init_texture(self.status_atlas_tex.texture);
        encoder.init_texture(self.terrain_dummy_tex);
    }

    pub fn upload_atlas(&self, encoder: &mut gpu::CommandEncoder, context: &gpu::Context) {
        self.font_atlas_tex.upload(encoder, context);
        self.building_atlas_tex.upload(encoder, context);
        self.status_atlas_tex.upload(encoder, context);
    }

    pub fn set_time(&mut self, time_secs: f32) {
        self.time_secs = if time_secs.is_finite() {
            time_secs.rem_euclid(10_000.0)
        } else {
            0.0
        };
    }

    #[cfg(target_arch = "wasm32")]
    pub fn poll_pipeline(&mut self, context: &gpu::Context) {
        if !self.pipeline_ready {
            self.pipeline_ready = context.poll_render_pipeline(&mut self.pipeline);
        }
    }

    pub fn begin_frame(&mut self) {
        self.upload_instances.clear();
        self.building_outlines.clear();
        self.max_building_outline_half_width = 0.0;
        self.feedback_pass = false;
    }

    /// Internal: push an instance, respecting buffer limits.
    fn push_inst(&mut self, inst: TextInstanceGpu) {
        if self.upload_instances.len() < self.instance_limit() {
            self.upload_instances.push(inst);
        }
    }

    pub fn prepare_string(&self, text: &str, char_spacing: f32, align_x: f32) -> PreparedText {
        let font_size = self.font_atlas_desc.atlas.info.size.max(1) as f32;
        let mut items = Vec::with_capacity(text.chars().count().min(MAX_TEXT_GLYPHS));
        let (advance_width, item_count) =
            shape_text(&self.font_atlas_desc, text, char_spacing, |item| {
                if items.len() < MAX_TEXT_GLYPHS {
                    items.push(item);
                }
            });
        let visual_bounds = prepared_text_bounds(&items, advance_width, align_x);
        PreparedText {
            items,
            advance_width,
            align_x,
            font_size,
            line_height: if text.is_empty() { 0.0 } else { font_size },
            visual_bounds,
            complete: item_count <= MAX_TEXT_GLYPHS,
        }
    }

    /// Emit prepared text at one final physical font size; fitting is already resolved by caller.
    /// Returns false without emitting any instances if the frame budget is insufficient.
    pub fn push_prepared_text(
        &mut self,
        prepared: &PreparedText,
        pos: [f32; 2],
        final_font_size: f32,
        color: [f32; 4],
        settings: TextPaintStyle,
    ) -> bool {
        if !prepared.complete || !final_font_size.is_finite() || final_font_size <= 0.0 {
            return false;
        }
        let limit = self.instance_limit();
        emit_prepared_text_if_fits(
            &mut self.upload_instances,
            &prepared.items,
            prepared.advance_width,
            prepared.align_x,
            prepared.font_size,
            final_font_size,
            pos,
            color,
            settings,
            prepared.visual_bounds,
            limit,
        )
    }

    /// Emit prepared text shaded with a CSS-style multi-stop gradient in `text_glow.wgsl`.
    pub fn push_prepared_text_gradient(
        &mut self,
        prepared: &PreparedText,
        pos: [f32; 2],
        final_font_size: f32,
        color: [f32; 4],
        settings: TextPaintStyle,
        gradient: TextGradient,
    ) -> bool {
        let kind = gradient.kind_value();
        self.push_prepared_text_transformed(
            prepared,
            pos,
            final_font_size,
            color,
            settings,
            move |_, glyph| {
                glyph.kind = kind;
            },
        )
    }

    /// Transform only the just-emitted glyphs, keeping shaping and the frame budget unchanged.
    pub fn push_prepared_text_transformed(
        &mut self,
        prepared: &PreparedText,
        pos: [f32; 2],
        final_font_size: f32,
        color: [f32; 4],
        settings: TextPaintStyle,
        mut transform: impl FnMut(usize, &mut TextInstanceGpu),
    ) -> bool {
        let start = self.upload_instances.len();
        if !self.push_prepared_text(prepared, pos, final_font_size, color, settings) {
            return false;
        }
        for (index, glyph) in self.upload_instances[start..].iter_mut().enumerate() {
            transform(index, glyph);
        }
        true
    }

    /// Feedback draws (payout and death popups) may use the reserved tail of the instance buffer.
    /// `feedback::render` brackets its draws with this; every other layer stops short of the tail.
    pub fn set_feedback_pass(&mut self, active: bool) {
        self.feedback_pass = active;
    }

    fn instance_limit(&self) -> usize {
        if self.feedback_pass {
            MAX_TEXT_GLYPHS
        } else {
            MAX_TEXT_GLYPHS - WORLD_FEEDBACK_RESERVED_INSTANCES
        }
    }

    pub fn remaining_instance_capacity(&self) -> usize {
        self.instance_limit()
            .saturating_sub(self.upload_instances.len())
    }

    pub fn instance_count(&self) -> usize {
        self.upload_instances.len()
    }

    /// Fade the just-painted plate as a unit, including sprite edges and glyph outlines.
    pub fn fade_nameplate_since(&mut self, start: usize, opacity: f32) {
        for instance in &mut self.upload_instances[start..] {
            instance.color[3] *= opacity;
            instance.outline_color[3] *= opacity;
        }
    }

    pub fn upload_bytes(&self) -> u32 {
        (self.upload_instances.len() * std::mem::size_of::<TextInstanceGpu>())
            .min(u32::MAX as usize) as u32
    }

    pub fn push_string(
        &mut self,
        text: &str,
        pos: [f32; 2],
        font_size: f32,
        color: [f32; 4],
        settings: TextPaintStyle,
        layout: (f32, f32),
    ) {
        let (align_x, char_spacing) = layout;
        let font_unit = self.font_atlas_desc.atlas.info.size.max(1) as f32;
        let limit = self.instance_limit();
        let TextRenderer {
            font_atlas_desc,
            prepared_text_scratch,
            upload_instances,
            ..
        } = self;
        prepared_text_scratch.clear();
        let (advance_width, item_count) = shape_text(font_atlas_desc, text, char_spacing, |item| {
            if prepared_text_scratch.len() < MAX_TEXT_GLYPHS {
                prepared_text_scratch.push(item);
            }
        });
        if item_count > MAX_TEXT_GLYPHS {
            return;
        }
        let visual_bounds = prepared_text_bounds(prepared_text_scratch, advance_width, align_x);
        let _ = emit_prepared_text_if_fits(
            upload_instances,
            prepared_text_scratch,
            advance_width,
            align_x,
            font_unit,
            font_size.max(0.0),
            pos,
            color,
            settings,
            visual_bounds,
            limit,
        );
    }

    /// Push the troop sword with its atlas colors and only the requested opacity.
    pub fn push_troop_icon(
        &mut self,
        screen_pos: [f32; 2],
        half_size: f32,
        alpha: f32,
        outline: OutlineStyle,
    ) -> bool {
        self.push_icon(
            NameplateStatusSprite::Troops,
            screen_pos,
            half_size,
            troop_icon_tint(alpha),
            outline,
        );
        true
    }

    /// Push art from `assets/art/icons` with an alpha-dilated outline and drop shadow.
    pub fn push_icon(
        &mut self,
        sprite: NameplateStatusSprite,
        screen_pos: [f32; 2],
        half_size: f32,
        tint: [f32; 4],
        outline: OutlineStyle,
    ) {
        self.push_icon_scaled(sprite, screen_pos, [half_size; 2], tint, outline);
    }

    /// Push art from `assets/art/icons` with independent X/Y half-extents for squash & stretch.
    pub fn push_icon_scaled(
        &mut self,
        sprite: NameplateStatusSprite,
        screen_pos: [f32; 2],
        half_size: [f32; 2],
        tint: [f32; 4],
        outline: OutlineStyle,
    ) {
        self.push_inst(outlined_instance_scaled(
            sprite.uv_rect(),
            screen_pos,
            half_size,
            tint,
            outline,
            0.0,
            KIND_ICON,
        ));
    }

    /// `push_icon` turned clockwise by `angle` radians around its center. Same single quad: the
    /// vertex shader turns it.
    pub fn push_icon_rotated(
        &mut self,
        sprite: NameplateStatusSprite,
        screen_pos: [f32; 2],
        half_size: f32,
        angle: f32,
        tint: [f32; 4],
        outline: OutlineStyle,
    ) {
        let mut instance = outlined_instance_scaled(
            sprite.uv_rect(),
            screen_pos,
            [half_size; 2],
            tint,
            outline,
            angle,
            KIND_ICON,
        );
        // `shade_icon` sizes the outline with `fwidth`, which grows by this much on a turned quad.
        let spread = angle.cos().abs() + angle.sin().abs();
        instance.outline_thickness /= spread;
        instance.underlay_offset_y /= spread;
        self.push_inst(instance);
    }

    /// Push a filled, anti-aliased disc. `center`/`size` are physical pixels.
    pub fn push_disc(&mut self, center: [f32; 2], radius: f32, color: [f32; 4]) {
        self.push_inst(TextInstanceGpu {
            screen_pos: [center[0] - radius, center[1] - radius],
            size: [radius * 2.0, radius * 2.0],
            uv_rect: [0.0, 0.0, 1.0, 1.0],
            content_rect: [0.0, 0.0, 1.0, 1.0],
            color,
            outline_color: [0.0; 4],
            face_dilate: 0.0,
            outline_thickness: 0.0,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_DISC,
        });
    }

    /// Push an anti-aliased ring (stroke) drawn inward from `radius` (the outer edge).
    /// `radius`/`thickness` are physical pixels. The quad is slightly padded so the
    /// fragment shader can render its antialias fringe instead of clipping it at the
    /// primitive boundary.
    pub fn push_ring(&mut self, center: [f32; 2], radius: f32, color: [f32; 4], thickness: f32) {
        let (screen_pos, size, content_rect) = ring_geometry(center, radius);
        self.push_inst(TextInstanceGpu {
            screen_pos,
            size,
            uv_rect: [0.0, 0.0, 1.0, 1.0],
            content_rect,
            color,
            outline_color: [0.0; 4],
            face_dilate: 0.0,
            outline_thickness: thickness,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_RING,
        });
    }

    /// Ground area of influence (city build area, tower or SAM range, blocked area).
    /// The quad is padded for the rim bloom; the circle maps to `content_rect`.
    pub fn push_range_field(&mut self, field: RangeField) {
        let s = field.px_scale.max(0.5);
        let rim = field.rim_px.max(1.0);
        if !field.radius.is_finite() || field.radius <= 1.0 || field.color[3] <= 0.001 {
            return;
        }
        let margin = rim * 0.5 + (rim * 3.0).max(5.0 * s) * 3.2 + 3.0;
        let outer = field.radius + margin;
        let content_min = margin / (outer * 2.0);
        self.push_inst(TextInstanceGpu {
            screen_pos: [field.center[0] - outer, field.center[1] - outer],
            size: [outer * 2.0, outer * 2.0],
            uv_rect: field.packed_style(),
            content_rect: [
                content_min,
                content_min,
                1.0 - content_min,
                1.0 - content_min,
            ],
            color: field.color,
            outline_color: field.accent,
            face_dilate: s,
            outline_thickness: rim,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_RANGE_FIELD,
        });
    }

    /// A sonar sweep and compass bearings in one screen-aligned instance.
    pub fn push_landing_beacon(
        &mut self,
        center: [f32; 2],
        radius: f32,
        phase: f32,
        color: [f32; 4],
    ) {
        let (screen_pos, size, content_rect) = ring_geometry(center, radius);
        self.push_inst(TextInstanceGpu {
            screen_pos,
            size,
            content_rect,
            uv_rect: [0.0, phase, 1.0, 1.0],
            color,
            kind: KIND_LANDING_BEACON,
            ..bytemuck::Zeroable::zeroed()
        });
    }

    /// Tactical glowing ground selection or desktop hover ghost ring in one batched quad.
    /// `radius` is `[rx, ry]` in physical pixels (supports tabletop perspective ellipses).
    /// `mode`: `0.0` = ghost hover, `1.0` = selected; `phase`: outer arc rotation in turns;
    /// `pulse`: subtle breath `0..1`; `acquire`: selection lock-on sweep `0..1`;
    /// `core_glow`: `[core_r, core_g, core_b, glow_intensity]`.
    /// `px_scale` is the device pixel scale; the shader keeps stroke widths in a pixel band
    /// with it (see `indicator_stroke_scale` in text_glow.wgsl).
    #[allow(clippy::too_many_arguments)]
    pub fn push_selection_ring(
        &mut self,
        center: [f32; 2],
        radius: [f32; 2],
        px_scale: f32,
        mode: f32,
        phase: f32,
        pulse: f32,
        acquire: f32,
        color: [f32; 4],
        core_glow: [f32; 4],
    ) {
        let rx = radius[0].max(0.0);
        let ry = radius[1].max(0.0);
        if !rx.is_finite() || !ry.is_finite() || rx <= 0.5 || ry <= 0.5 || color[3] <= 0.001 {
            return;
        }
        self.push_inst(TextInstanceGpu {
            screen_pos: [center[0] - rx, center[1] - ry],
            size: [rx * 2.0, ry * 2.0],
            uv_rect: [
                mode.clamp(0.0, 1.0),
                clamp_arc_phase(phase),
                pulse.clamp(0.0, 1.0),
                acquire.clamp(0.0, 1.0),
            ],
            content_rect: [0.0, 0.0, 1.0, 1.0],
            color,
            outline_color: core_glow,
            face_dilate: px_scale.max(0.5),
            outline_thickness: 0.0,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_SELECTION_RING,
        });
    }

    /// StarCraft-inspired tactical ground order confirmation ping in one batched GPU quad.
    /// `radius` is `[rx, ry]` in physical pixels; `progress` is `0.0..=1.0`;
    /// `core_glow` is `[core_r, core_g, core_b, glow_gain]`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_order_ping(
        &mut self,
        center: [f32; 2],
        radius: [f32; 2],
        px_scale: f32,
        progress: f32,
        style: OrderPingStyle,
        reduced_motion: bool,
        color: [f32; 4],
        core_glow: [f32; 4],
    ) {
        let rx = radius[0].max(0.0);
        let ry = radius[1].max(0.0);
        if !rx.is_finite() || !ry.is_finite() || rx <= 0.5 || ry <= 0.5 || color[3] <= 0.001 {
            return;
        }
        self.push_inst(TextInstanceGpu {
            screen_pos: [center[0] - rx, center[1] - ry],
            size: [rx * 2.0, ry * 2.0],
            uv_rect: [
                progress.clamp(0.0, 1.0),
                style.shader_id(),
                if reduced_motion { 1.0 } else { 0.0 },
                0.0,
            ],
            content_rect: [0.0, 0.0, 1.0, 1.0],
            color,
            outline_color: core_glow,
            face_dilate: px_scale.max(0.5),
            outline_thickness: 0.0,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_ORDER_PING,
        });
    }

    /// Single-quad marching dashed tactical order vector from `from` to `to` in physical pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn push_order_line(
        &mut self,
        from: [f32; 2],
        to: [f32; 2],
        thickness: f32,
        dash_px: f32,
        phase: f32,
        px_scale: f32,
        color: [f32; 4],
    ) {
        self.push_order_segment(from, to, thickness, dash_px, phase, px_scale, 0.0, color);
    }

    /// Single-quad marching dashed tactical order arrow from `from` to `to` in physical pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn push_order_arrow(
        &mut self,
        from: [f32; 2],
        to: [f32; 2],
        thickness: f32,
        dash_px: f32,
        phase: f32,
        px_scale: f32,
        arrow_len: f32,
        color: [f32; 4],
    ) {
        self.push_order_segment(
            from,
            to,
            thickness,
            dash_px,
            phase,
            px_scale,
            arrow_len.max(0.0),
            color,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn push_order_segment(
        &mut self,
        from: [f32; 2],
        to: [f32; 2],
        thickness: f32,
        dash_px: f32,
        phase: f32,
        px_scale: f32,
        arrow_len: f32,
        color: [f32; 4],
    ) {
        let dx = to[0] - from[0];
        let dy = to[1] - from[1];
        let len_sq = dx * dx + dy * dy;
        if !len_sq.is_finite() || len_sq < 16.0 || thickness <= 0.0 || color[3] <= 0.001 {
            return;
        }
        let pad = (thickness * 2.6 + arrow_len * 0.72 + 6.0 * px_scale.max(0.5)).max(6.0);
        let lo = [from[0].min(to[0]) - pad, from[1].min(to[1]) - pad];
        let hi = [from[0].max(to[0]) + pad, from[1].max(to[1]) + pad];
        self.push_inst(TextInstanceGpu {
            screen_pos: lo,
            size: [hi[0] - lo[0], hi[1] - lo[1]],
            uv_rect: [
                from[0] - lo[0],
                from[1] - lo[1],
                to[0] - lo[0],
                to[1] - lo[1],
            ],
            content_rect: [
                thickness.max(0.75),
                dash_px.max(4.0),
                phase.rem_euclid(1.0),
                px_scale.max(0.5),
            ],
            color,
            outline_color: [0.85, 1.0, 0.92, 0.85],
            face_dilate: px_scale.max(0.5),
            outline_thickness: arrow_len,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_ORDER_LINE,
        });
    }

    /// Push an anti-aliased diagonal cross. All dimensions are physical pixels.
    pub fn push_cross(
        &mut self,
        center: [f32; 2],
        half_size: f32,
        color: [f32; 4],
        thickness: f32,
    ) {
        let (screen_pos, size, content_rect) = cross_geometry(center, half_size);
        self.push_inst(TextInstanceGpu {
            screen_pos,
            size,
            uv_rect: [0.0, 0.0, 1.0, 1.0],
            content_rect,
            color,
            outline_color: [0.0; 4],
            face_dilate: 0.0,
            outline_thickness: thickness,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_CROSS,
        });
    }

    /// Push an anti-aliased filled triangle; negative height points upward. `center`/`size` are physical pixels.
    pub fn push_triangle(&mut self, center: [f32; 2], size: [f32; 2], color: [f32; 4]) {
        let points_up = size[1] < 0.0;
        let size = [size[0].max(0.0), size[1].abs()];
        self.push_inst(TextInstanceGpu {
            screen_pos: [center[0] - size[0] * 0.5, center[1] - size[1] * 0.5],
            size,
            uv_rect: [0.0, 0.0, 1.0, 1.0],
            content_rect: [0.0, 0.0, 1.0, 1.0],
            color,
            outline_color: [0.0; 4],
            face_dilate: if points_up { 1.0 } else { 0.0 },
            outline_thickness: 0.0,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_TRIANGLE,
        });
    }

    /// Push a circularly masked image sprite from the avatar atlas. `center`/`size` are physical
    /// pixels; `uv_rect` comes from [`avatar_uv`](Self::avatar_uv); `tint` multiplies the texels.
    pub fn push_sprite(
        &mut self,
        center: [f32; 2],
        size: [f32; 2],
        uv_rect: [f32; 4],
        tint: [f32; 4],
    ) {
        self.push_sprite_charged(center, size, uv_rect, tint, 0.0);
    }

    /// `push_sprite` with a 0..1 gold charge (rim glow + flash) evaluated in the sprite shader.
    /// Same single quad: it rides `face_dilate`, which avatar sprites never use.
    pub fn push_sprite_charged(
        &mut self,
        center: [f32; 2],
        size: [f32; 2],
        uv_rect: [f32; 4],
        tint: [f32; 4],
        charge: f32,
    ) {
        self.push_inst(TextInstanceGpu {
            screen_pos: [center[0] - size[0] * 0.5, center[1] - size[1] * 0.5],
            size,
            uv_rect,
            content_rect: [0.0, 0.0, 1.0, 1.0],
            color: tint,
            outline_color: [0.0; 4],
            face_dilate: charge.clamp(0.0, 1.0),
            outline_thickness: 0.0,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_SPRITE,
        });
    }

    /// Push a pixel-art building sprite from the generated gameplay atlas.
    pub fn push_building_sprite(
        &mut self,
        center: [f32; 2],
        size: [f32; 2],
        uv_rect: [f32; 4],
        tint: [f32; 4],
    ) {
        let size = [size[0].max(0.0), size[1].max(0.0)];
        self.push_inst(TextInstanceGpu {
            screen_pos: [center[0] - size[0] * 0.5, center[1] - size[1] * 0.5],
            size,
            uv_rect,
            content_rect: [0.0, 0.0, 1.0, 1.0],
            color: tint,
            outline_color: [0.0; 4],
            face_dilate: 0.0,
            outline_thickness: 0.0,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_BUILDING_SPRITE,
        });
    }

    /// A building sprite blended toward a white silhouette by `burn` (0–1), a nuke's flash, and
    /// eaten by an ember edge by `scorch` (0–1) along the unit direction `dir`
    /// (docs/city-wipe-vfx.md § Capas y tiempos).
    #[allow(clippy::too_many_arguments)]
    pub fn push_building_sprite_burn(
        &mut self,
        center: [f32; 2],
        size: [f32; 2],
        uv_rect: [f32; 4],
        tint: [f32; 4],
        burn: f32,
        scorch: f32,
        dir: [f32; 2],
    ) {
        let size = [size[0].max(0.0), size[1].max(0.0)];
        self.push_inst(TextInstanceGpu {
            screen_pos: [center[0] - size[0] * 0.5, center[1] - size[1] * 0.5],
            size,
            uv_rect,
            content_rect: [0.0, 0.0, 1.0, 1.0],
            color: tint,
            outline_color: [0.0; 4],
            face_dilate: burn.clamp(0.0, 1.0),
            outline_thickness: scorch.clamp(0.0, 1.0),
            underlay_offset_y: dir[0],
            underlay_softness: dir[1],
            kind: KIND_BUILDING_SPRITE,
        });
    }

    /// Push a procedural SDF building LOD marker (OpenFront-style geometric shape with optional
    /// silhouette glyph, density stack halo, highlight band, and smooth sprite cross-fade).
    pub fn push_building_marker(&mut self, marker: BuildingMarkerInstance) {
        // The SDF polygon uses radius 0.34 inside [0, 1], leaving generous room on each side
        // for pointed shapes (triangle/diamond), density halos, highlight rings, and AA fringe.
        let quad_size = [
            marker.size[0].max(0.0) / BUILDING_MARKER_ART_RATIO,
            marker.size[1].max(0.0) / BUILDING_MARKER_ART_RATIO,
        ];
        self.push_inst(TextInstanceGpu {
            screen_pos: [
                marker.center[0] - quad_size[0] * 0.5,
                marker.center[1] - quad_size[1] * 0.5,
            ],
            size: quad_size,
            uv_rect: marker.uv_rect,
            content_rect: [
                marker.shape as u8 as f32,
                marker.glyph_alpha.clamp(0.0, 1.0),
                marker.sprite_blend.clamp(0.0, 1.0),
                if marker.stack_hint { 1.0 } else { 0.0 },
            ],
            color: marker.fill_color,
            outline_color: [
                marker.border_color[0],
                marker.border_color[1],
                marker.border_color[2],
                if marker.under_construction { 1.0 } else { 0.0 },
            ],
            face_dilate: marker.icon_fill.clamp(0.25, 1.0),
            outline_thickness: marker.highlight_width.max(0.0),
            underlay_offset_y: marker.icon_uv[0],
            underlay_softness: marker.icon_uv[1],
            kind: KIND_BUILDING_MARKER,
        });
    }

    /// Leave only the lower `power` (0–1) of a queued building in color, the rest drained: a
    /// captured building that pays less for now.
    pub fn set_building_power(&mut self, instance: usize, power: f32) {
        let Some(sprite) = self.upload_instances.get_mut(instance) else {
            return;
        };
        let drained = 1.0 - power.clamp(0.0, 1.0);
        if sprite.kind == KIND_BUILDING_SPRITE {
            sprite.content_rect[0] = drained;
        } else if sprite.kind == KIND_BUILDING_MARKER && sprite.outline_color[3] <= 0.0 {
            sprite.outline_color[3] = -drained;
        }
    }

    /// Retain the atlas geometry already queued for a visible world building.
    pub fn track_building_outline(&mut self, instance: usize, scale: f32, focused: bool) {
        let Some((half_size, blend)) = self.building_art(instance, scale) else {
            return;
        };
        let sprite = &self.upload_instances[instance];
        self.max_building_outline_half_width =
            self.max_building_outline_half_width.max(half_size[0]);
        self.building_outlines.push(BuildingOutline {
            center: [
                sprite.screen_pos[0] + sprite.size[0] * 0.5,
                sprite.screen_pos[1] + sprite.size[1] * 0.5,
            ],
            half_size,
            uv_rect: sprite.uv_rect,
            opacity: sprite.color[3] * blend * if focused { 0.94 } else { 0.58 },
        });
    }

    /// Drawn half size and sprite blend of a queued building; `None` while it has no sprite.
    fn building_art(&self, instance: usize, scale: f32) -> Option<([f32; 2], f32)> {
        let sprite = self.upload_instances.get(instance)?;
        let (art_ratio, blend) = match sprite.kind {
            KIND_BUILDING_SPRITE => (1.0, 1.0),
            KIND_BUILDING_MARKER if sprite.content_rect[2] > 0.0 => {
                let blend = sprite.content_rect[2];
                let icon_fill = sprite.face_dilate;
                (
                    BUILDING_MARKER_ART_RATIO * (icon_fill * (1.0 - blend) + blend),
                    blend,
                )
            }
            _ => return None,
        };
        let half_size = sprite.size.map(|px| px * scale * art_ratio * 0.5);
        (half_size[0] > 0.0 && half_size[1] > 0.0).then_some((half_size, blend))
    }

    /// Light the silhouette of a building already queued this frame, over its neighbours: a halo
    /// of `color` (rgb, opacity) `reach` times its normal width, a crisp `rim`, a `breath` (0–1)
    /// and a `shine` band crossing the sprite (`None` = no band). Returns false while the building
    /// is still drawn as a plain marker, so the caller can fall back to a ring.
    #[allow(clippy::too_many_arguments)]
    pub fn push_building_glow(
        &mut self,
        instance: usize,
        scale: f32,
        px_scale: f32,
        color: [f32; 4],
        rim: [f32; 3],
        reach: f32,
        breath: f32,
        shine: Option<f32>,
    ) -> bool {
        let Some((half_size, blend)) = self.building_art(instance, scale) else {
            return false;
        };
        if blend < 0.5 {
            return false;
        }
        let sprite = &self.upload_instances[instance];
        let center = [
            sprite.screen_pos[0] + sprite.size[0] * 0.5,
            sprite.screen_pos[1] + sprite.size[1] * 0.5,
        ];
        let uv_rect = sprite.uv_rect;
        let halo = (half_size[0].max(half_size[1]) * 0.3).clamp(7.0 * px_scale, 22.0 * px_scale)
            * reach.max(0.0);
        let size = half_size.map(|px| (px + halo) * 2.0);
        self.push_inst(TextInstanceGpu {
            screen_pos: [center[0] - size[0] * 0.5, center[1] - size[1] * 0.5],
            size,
            uv_rect,
            content_rect: [
                halo / size[0],
                halo / size[1],
                half_size[0] * 2.0 / size[0],
                half_size[1] * 2.0 / size[1],
            ],
            color: [color[0], color[1], color[2], color[3] * blend],
            outline_color: [rim[0], rim[1], rim[2], 1.0],
            face_dilate: halo,
            outline_thickness: (1.8 * px_scale).max(1.5),
            underlay_offset_y: breath.clamp(0.0, 1.0),
            underlay_softness: shine.unwrap_or(-1.0),
            kind: KIND_BUILDING_GLOW,
        });
        true
    }

    /// Fire behind a streak label of `size` at `center`: one quad, so call it before the label.
    /// `heat` (0–1) sets how tall, fast and white it burns; `power` is the envelope (0 = out, 1 =
    /// burning, up to 1.3 = flare); `seconds` drives the motion. `fine` adds the second noise octave
    /// and spark layer.
    #[allow(clippy::too_many_arguments)]
    pub fn push_streak_fire(
        &mut self,
        center: [f32; 2],
        size: [f32; 2],
        color: [f32; 4],
        heat: f32,
        power: f32,
        seconds: f32,
        seed: f32,
        fine: bool,
    ) {
        let unit = size[1];
        if unit <= 1.0 || size[0] <= 1.0 || power <= 0.01 || color[3] <= 0.01 {
            return;
        }
        let heat = heat.clamp(0.0, 1.0);
        let side = 1.1 * unit;
        let top = (0.55 + 1.45 * heat) * unit;
        let quad = [size[0] + 2.0 * side, size[1] + top + 0.6 * unit];
        self.push_inst(TextInstanceGpu {
            screen_pos: [
                center[0] - size[0] * 0.5 - side,
                center[1] - size[1] * 0.5 - top,
            ],
            size: quad,
            uv_rect: [seed, 0.0, 0.0, 0.0],
            content_rect: [
                side / quad[0],
                top / quad[1],
                size[0] / quad[0],
                size[1] / quad[1],
            ],
            color,
            outline_color: [0.0; 4],
            face_dilate: heat,
            outline_thickness: if fine { 1.0 } else { 0.0 },
            underlay_offset_y: power.min(1.3),
            underlay_softness: seconds.max(0.0),
            kind: KIND_STREAK_FIRE,
        });
    }

    /// Sort once so each portrait only visits buildings in its horizontal span.
    pub fn prepare_building_outlines(&mut self) {
        self.building_outlines
            .sort_unstable_by(|a, b| a.center[0].total_cmp(&b.center[0]));
    }

    /// Queue atlas contours over the opaque portion of a portrait using spare text instances.
    pub fn push_building_outlines(
        &mut self,
        center: [f32; 2],
        size: [f32; 2],
        avatar_uv: [f32; 4],
        avatar_alpha: f32,
        scale_factor: f32,
        budget: usize,
    ) -> usize {
        let limit = budget.min(self.remaining_instance_capacity());
        if limit == 0 || avatar_alpha <= 0.0 || size[0] <= 0.0 || size[1] <= 0.0 {
            return 0;
        }
        let half_size = size.map(|px| px * 0.5);
        let min = [center[0] - half_size[0], center[1] - half_size[1]];
        let span = half_size[0] + self.max_building_outline_half_width;
        let start = self
            .building_outlines
            .partition_point(|b| b.center[0] < center[0] - span);
        let mut count = 0;
        for building in &self.building_outlines[start..] {
            let dx = (building.center[0] - center[0]).abs();
            let dy = (building.center[1] - center[1]).abs();
            if dx > span || count == limit {
                break;
            }
            if dx >= half_size[0] + building.half_size[0]
                || dy >= half_size[1] + building.half_size[1]
            {
                continue;
            }
            let screen_pos = [
                building.center[0] - building.half_size[0],
                building.center[1] - building.half_size[1],
            ];
            let building_size = building.half_size.map(|px| px * 2.0);
            self.upload_instances.push(TextInstanceGpu {
                screen_pos,
                size: building_size,
                uv_rect: building.uv_rect,
                // Portrait bounds in building-local coordinates.
                content_rect: [
                    (min[0] - screen_pos[0]) / building_size[0],
                    (min[1] - screen_pos[1]) / building_size[1],
                    size[0] / building_size[0],
                    size[1] / building_size[1],
                ],
                color: [0.0, 0.0, 0.0, building.opacity * avatar_alpha],
                outline_color: avatar_uv,
                face_dilate: scale_factor,
                outline_thickness: 0.0,
                underlay_offset_y: 0.0,
                underlay_softness: 0.0,
                kind: KIND_BUILDING_OUTLINE,
            });
            count += 1;
        }
        count
    }

    /// Push one of the pixel-art diplomacy sprites used by nameplates.
    pub fn push_status_sprite(
        &mut self,
        sprite: NameplateStatusSprite,
        center: [f32; 2],
        diameter: f32,
        tint: [f32; 4],
    ) {
        self.push_status_sprite_with_desaturation(sprite, center, [diameter; 2], tint, 0.0);
    }

    /// Push a status sprite with separate horizontal and vertical scale.
    pub fn push_status_sprite_scaled(
        &mut self,
        sprite: NameplateStatusSprite,
        center: [f32; 2],
        size: [f32; 2],
        tint: [f32; 4],
    ) {
        self.push_status_sprite_with_desaturation(sprite, center, size, tint, 0.0);
    }

    fn push_status_sprite_with_desaturation(
        &mut self,
        sprite: NameplateStatusSprite,
        center: [f32; 2],
        size: [f32; 2],
        tint: [f32; 4],
        desaturation: f32,
    ) {
        let size = size.map(|axis| axis.max(0.0));
        self.push_inst(TextInstanceGpu {
            screen_pos: [center[0] - size[0] * 0.5, center[1] - size[1] * 0.5],
            size,
            uv_rect: sprite.uv_rect(),
            content_rect: [0.0, 0.0, 1.0, 1.0],
            color: tint,
            outline_color: [0.0; 4],
            face_dilate: desaturation.clamp(0.0, 1.0),
            outline_thickness: 0.0,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_STATUS_SPRITE,
        });
    }

    /// Push an anti-aliased filled rectangle. `screen_pos`/`size` are physical pixels.
    pub fn push_rect(&mut self, screen_pos: [f32; 2], size: [f32; 2], color: [f32; 4]) {
        self.push_rect_with_y_offsets(screen_pos, size, [0.0; 4], color);
    }

    /// Offsets the top-left, top-right, bottom-left, and bottom-right corners in pixels.
    pub fn push_rect_with_y_offsets(
        &mut self,
        screen_pos: [f32; 2],
        size: [f32; 2],
        offsets: [f32; 4],
        color: [f32; 4],
    ) {
        self.push_inst(TextInstanceGpu {
            screen_pos,
            size,
            uv_rect: offsets,
            content_rect: [0.0, 0.0, 1.0, 1.0],
            color,
            outline_color: [0.0; 4],
            face_dilate: 0.0,
            outline_thickness: 0.0,
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_RECT,
        });
    }

    /// Push one road or railway polyline leg from `a` to `b` (physical pixels).
    /// `prev_start` / `next_end` are the far ends of the neighbouring legs, so the
    /// shader splits each turn between them and draws every pixel once.
    /// `along` is the route distance at `a`, so patterns run on across turns.
    /// `world_a` / `world_b` are the leg ends in map tiles, so the shader can sample
    /// the terrain relief under the road.
    #[allow(clippy::too_many_arguments)]
    pub fn push_route(
        &mut self,
        a: [f32; 2],
        b: [f32; 2],
        prev_start: Option<[f32; 2]>,
        next_end: Option<[f32; 2]>,
        along: f32,
        half_width: f32,
        level: u8,
        opacity: f32,
        seconds: f32,
        world_a: [f32; 2],
        world_b: [f32; 2],
    ) {
        if (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 0.5 || half_width <= 0.0 {
            return;
        }
        // Road, drop shadow (`shade_route`: max(hw * 0.22, 1)) and AA margin.
        let extent = half_width + (half_width * 0.22).max(1.0) + 1.5;
        let lo = [a[0].min(b[0]) - extent, a[1].min(b[1]) - extent];
        let hi = [a[0].max(b[0]) + extent, a[1].max(b[1]) + extent];
        let prev = prev_start.map_or([0.0; 2], |p| [p[0] - a[0], p[1] - a[1]]);
        let next = next_end.map_or([0.0; 2], |p| [p[0] - b[0], p[1] - b[1]]);
        self.push_inst(TextInstanceGpu {
            screen_pos: lo,
            size: [hi[0] - lo[0], hi[1] - lo[1]],
            uv_rect: [a[0] - lo[0], a[1] - lo[1], b[0] - lo[0], b[1] - lo[1]],
            content_rect: [prev[0], prev[1], next[0], next[1]],
            color: [1.0, 1.0, 1.0, opacity],
            outline_color: [along, half_width, f32::from(level), seconds],
            face_dilate: world_a[0],
            outline_thickness: world_a[1],
            underlay_offset_y: world_b[0],
            underlay_softness: world_b[1],
            kind: KIND_ROUTE,
        });
    }

    /// Push one intersection pool over the legs meeting at a junction node.
    /// `arms` are unit screen directions pointing away from `center` (max 4);
    /// `radius` must cover the leg caps and their drop shadows so the pool
    /// overdraws them into a single seamless surface.
    #[allow(clippy::too_many_arguments)]
    pub fn push_route_junction(
        &mut self,
        center: [f32; 2],
        arms: &[[f32; 2]],
        radius: f32,
        half_width: f32,
        level: u8,
        opacity: f32,
        seconds: f32,
        world_center: [f32; 2],
        world_per_px: f32,
    ) {
        if arms.len() < 2 || radius <= 0.0 || half_width <= 0.0 {
            return;
        }
        let extent = radius + (half_width * 0.22).max(1.0) + 1.5;
        let lo = [center[0] - extent, center[1] - extent];
        let size = [extent * 2.0, extent * 2.0];
        let arm = |i: usize| arms.get(i).copied().unwrap_or([0.0; 2]);
        let (d1, d2, d3, d4) = (arm(0), arm(1), arm(2), arm(3));
        self.push_inst(TextInstanceGpu {
            screen_pos: lo,
            size,
            uv_rect: [center[0] - lo[0], center[1] - lo[1], radius, half_width],
            content_rect: [d1[0], d1[1], d2[0], d2[1]],
            color: [world_center[0], world_center[1], 0.0, opacity],
            outline_color: [d3[0], d3[1], f32::from(level), seconds],
            face_dilate: d4[0],
            outline_thickness: d4[1],
            underlay_offset_y: arms.len().min(4) as f32,
            underlay_softness: world_per_px,
            kind: KIND_ROUTE_JUNCTION,
        });
    }

    /// Push a filled rounded rectangle with an optional inward outline.
    /// `size` and `outline_thickness` are physical pixels; `corner_radius_ratio` is
    /// relative to the shorter side.
    pub fn push_rounded_rect(
        &mut self,
        center: [f32; 2],
        size: [f32; 2],
        corner_radius_ratio: f32,
        color: [f32; 4],
        outline_color: [f32; 4],
        outline_thickness: f32,
    ) {
        let size = [size[0].max(0.0), size[1].max(0.0)];
        self.push_inst(TextInstanceGpu {
            screen_pos: [center[0] - size[0] * 0.5, center[1] - size[1] * 0.5],
            size,
            uv_rect: [0.0; 4],
            content_rect: [0.0, 0.0, 1.0, 1.0],
            color,
            outline_color,
            face_dilate: if corner_radius_ratio.is_finite() {
                corner_radius_ratio.clamp(0.0, 0.5)
            } else {
                0.0
            },
            outline_thickness: outline_thickness.max(0.0),
            underlay_offset_y: 0.0,
            underlay_softness: 0.0,
            kind: KIND_ROUNDED_RECT,
        });
    }

    /// Push a single-quad tactical construction/upgrade progress bar card with recessed track
    /// and golden clipped fill.
    #[allow(clippy::too_many_arguments)]
    pub fn push_progress_bar(
        &mut self,
        center: [f32; 2],
        size: [f32; 2],
        track_uv: [f32; 4],
        progress: f32,
        card_radius_px: f32,
        track_radius_px: f32,
        border_px: f32,
        accent_color: [f32; 4],
        sf: f32,
        focused: bool,
        reduced_motion: bool,
    ) {
        let size = [size[0].max(0.0), size[1].max(0.0)];
        self.push_inst(TextInstanceGpu {
            screen_pos: [center[0] - size[0] * 0.5, center[1] - size[1] * 0.5],
            size,
            uv_rect: [
                if progress.is_finite() {
                    progress.clamp(0.0, 1.0)
                } else {
                    0.0
                },
                card_radius_px.max(0.0),
                track_radius_px.max(0.0),
                border_px.max(0.5),
            ],
            content_rect: track_uv,
            color: accent_color,
            outline_color: [0.0; 4],
            face_dilate: sf.max(0.5),
            outline_thickness: 0.0,
            underlay_offset_y: if focused { 1.0 } else { 0.0 },
            underlay_softness: if reduced_motion { 1.0 } else { 0.0 },
            kind: KIND_PROGRESS_BAR,
        });
    }

    /// Grow the avatar atlas to hold `slots` cells. Call before this frame reads any `avatar_uv`.
    pub fn reserve_avatars(&mut self, context: &gpu::Context, slots: usize) {
        self.avatar_atlas.reserve(context, slots);
    }

    /// Empty the avatar atlas between matches.
    pub fn reset_avatars(&mut self, context: &gpu::Context) {
        self.avatar_atlas.reset(context);
    }

    /// Copy a browser-decoded portrait into its avatar atlas slot.
    #[cfg(target_arch = "wasm32")]
    pub fn upload_avatar(
        &mut self,
        context: &gpu::Context,
        slot: usize,
        image: &web_sys::ImageBitmap,
    ) -> Result<(), String> {
        self.avatar_atlas.upload(context, slot, image)
    }

    /// UV rect for a filled avatar slot, or `None` until its image arrives.
    pub fn avatar_uv(&self, slot: usize) -> Option<[f32; 4]> {
        self.avatar_atlas.uv(slot)
    }

    fn write_buffers(&mut self, context: &gpu::Context) {
        if !self.upload_instances.is_empty() {
            self.buffer_slot = (self.buffer_slot + 1) % crate::RENDER_UPLOAD_RING_LEN;
            let bytes = bytemuck::cast_slice(&self.upload_instances);
            let max_bytes = (MAX_TEXT_GLYPHS * std::mem::size_of::<TextInstanceGpu>()) as u64;
            let slot = &mut self.buffers[self.buffer_slot];
            slot.ensure_capacity(
                context,
                "text_glow_instances",
                bytes.len() as u64,
                max_bytes,
            );
            let dst = slot.buffer.data();
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
            }
            // ponytail: only sync active slice to avoid massive WASM/WebGL overhead
            context.sync_buffer(slot.buffer, 0, bytes.len() as u64);
        }
    }

    /// Upload the queued instances once before drawing multiple ordered ranges.
    pub fn prepare_draw(&mut self, context: &gpu::Context) {
        self.write_buffers(context);
    }

    /// Draw an already uploaded range of instances. Call [`prepare_draw`](Self::prepare_draw)
    /// after queuing instances and before the first range.
    pub fn draw_range(
        &mut self,
        encoder: &mut gpu::CommandEncoder,
        target_view: gpu::TextureView,
        screen_size: [f32; 2],
        shader_params: &[[f32; 4]; crate::shader_params::PARAM_CAPACITY],
        range: std::ops::Range<usize>,
    ) {
        #[cfg(target_arch = "wasm32")]
        if !self.pipeline_ready {
            return;
        }
        let start = range.start.min(self.upload_instances.len());
        let end = range.end.min(self.upload_instances.len()).max(start);
        let glyph_count = (end - start) as u32;
        if glyph_count == 0 {
            return;
        }

        let mut pass = encoder.render(
            "text_pass",
            gpu::RenderTargetSet {
                colors: &[gpu::RenderTarget {
                    view: target_view,
                    init_op: gpu::InitOp::Load,
                    finish_op: gpu::FinishOp::Store,
                }],
                depth_stencil: None,
            },
        );

        let globals = TextGlobals {
            screen_size,
            terrain_map: self.terrain_map,
            terrain_relief: self.terrain_relief,
            terrain_flags: [f32::from(self.terrain_enabled), self.time_secs],
            _pad: [0.0; 2],
            shader_params: *shader_params,
        };

        let shader_data = TextShaderData {
            globals,
            font_atlas: self.font_atlas_tex.view,
            font_sampler: self.sampler,
            avatar_atlas: self.avatar_atlas.view,
            avatar_sampler: self.avatar_sampler,
            building_atlas: self.building_atlas_tex.view,
            building_sampler: self.building_sampler,
            status_atlas: self.status_atlas_tex.view,
            status_sampler: self.status_sampler,
            terrain_atlas: self.terrain_view,
            relief_atlas: self.relief_view,
        };

        let mut rc = pass.with(&self.pipeline);
        rc.bind(0, &shader_data);
        let instance_offset = start * std::mem::size_of::<TextInstanceGpu>();
        rc.bind_vertex(
            0,
            self.buffers[self.buffer_slot]
                .buffer
                .at(instance_offset as u64),
        );
        rc.draw(0, 6, 0, glyph_count);
    }

    pub fn draw(
        &mut self,
        encoder: &mut gpu::CommandEncoder,
        target_view: gpu::TextureView,
        screen_size: [f32; 2],
        shader_params: &[[f32; 4]; crate::shader_params::PARAM_CAPACITY],
        context: &gpu::Context,
    ) {
        let glyph_count = self.upload_instances.len();
        if glyph_count == 0 {
            return;
        }

        self.prepare_draw(context);
        self.draw_range(
            encoder,
            target_view,
            screen_size,
            shader_params,
            0..glyph_count,
        );
    }

    pub fn destroy(&mut self, render_ctx: &RenderContext) {
        render_ctx
            .context
            .destroy_render_pipeline(&mut self.pipeline);
        for slot in self.buffers {
            render_ctx.context.destroy_buffer(slot.buffer);
        }
        render_ctx.context.destroy_sampler(self.sampler);
        render_ctx.context.destroy_sampler(self.avatar_sampler);
        render_ctx.context.destroy_sampler(self.building_sampler);
        render_ctx.context.destroy_sampler(self.status_sampler);
        self.font_atlas_tex.destroy(&render_ctx.context);
        self.avatar_atlas.destroy(&render_ctx.context);
        self.building_atlas_tex.destroy(&render_ctx.context);
        self.status_atlas_tex.destroy(&render_ctx.context);
        render_ctx
            .context
            .destroy_texture_view(self.terrain_dummy_view);
        render_ctx.context.destroy_texture(self.terrain_dummy_tex);
    }
}
