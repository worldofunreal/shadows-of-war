use blade_graphics as gpu;
use bytemuck::{Pod, Zeroable};
use std::fmt::Write as _;

const DEFAULT_EMOJI_REFERENCE_DIAMETER: f32 = 32.0;

fn default_emoji_reference_diameter() -> f32 {
    DEFAULT_EMOJI_REFERENCE_DIAMETER
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct TextGlobals {
    pub screen_size: [f32; 2],
    /// Map size in tiles; zero when no world is bound.
    pub terrain_map: [f32; 2],
    /// Relief grid: world units per cell (xy), elevation tint base + gain (zw).
    pub terrain_relief: [f32; 4],
    /// x = 1 when the relief light grid may be sampled.
    pub terrain_flags: [f32; 2],
    pub _pad: [f32; 2],
    pub shader_params: [[f32; 4]; crate::shader_params::PARAM_CAPACITY],
}

/// One outline/shadow contract shared by glyph and RGBA-emoji instances.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct OutlineStyle {
    pub color: [f32; 4],
    pub thickness: f32,
    pub shadow_y: f32,
    /// Content diameter at which the configured outline keeps its full size.
    #[serde(default = "default_emoji_reference_diameter")]
    pub reference_diameter: f32,
}

impl OutlineStyle {
    pub const EMOJI_REFERENCE_DIAMETER: f32 = DEFAULT_EMOJI_REFERENCE_DIAMETER;

    pub const NONE: Self = Self {
        color: [0.0; 4],
        thickness: 0.0,
        shadow_y: 0.0,
        reference_diameter: 0.0,
    };

    pub const TACTICAL: Self = Self {
        color: [0.0, 0.0, 0.0, 0.9],
        thickness: 1.5,
        shadow_y: 1.5,
        reference_diameter: Self::EMOJI_REFERENCE_DIAMETER,
    };

    /// Screen-space room required outside the logical emoji bounds.
    #[inline]
    pub const fn effect_padding(self) -> f32 {
        let thickness = if self.thickness > 0.0 {
            self.thickness
        } else {
            0.0
        };
        let shadow_y = if self.shadow_y > 0.0 {
            self.shadow_y
        } else {
            0.0
        };
        if thickness > shadow_y {
            thickness
        } else {
            shadow_y
        }
    }
}

/// MSDF text settings plus the outline inherited by inline emojis.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct TextPaintStyle {
    pub face_dilate: f32,
    pub outline: OutlineStyle,
    pub underlay_softness: f32,
}

impl TextPaintStyle {
    #[inline]
    pub fn scaled(self, scale: f32) -> Self {
        Self {
            face_dilate: self.face_dilate * scale,
            outline: OutlineStyle {
                thickness: self.outline.thickness * scale,
                shadow_y: self.outline.shadow_y * scale,
                reference_diameter: self.outline.reference_diameter * scale,
                ..self.outline
            },
            underlay_softness: self.underlay_softness * scale,
        }
    }
}

impl Default for OutlineStyle {
    fn default() -> Self {
        Self {
            color: [0.0, 0.0, 0.0, 1.0],
            thickness: 0.8,
            shadow_y: 1.5,
            reference_diameter: Self::EMOJI_REFERENCE_DIAMETER,
        }
    }
}

impl Default for TextPaintStyle {
    fn default() -> Self {
        Self {
            face_dilate: 0.0,
            outline: OutlineStyle::default(),
            underlay_softness: 0.0,
        }
    }
}

pub const KIND_GLYPH: f32 = 0.0;

/// CSS-style multi-stop gradient preset applied to MSDF glyphs (`kind <= 1.5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextGradient {
    /// Solid fill color unless `text.gradient.apply_all` is enabled in Dev Tools.
    None,
    /// Procedural 3-stop studio bevel gradient derived from the glyph's base linear color.
    AutoFromColor,
    /// Capture / Gold palette (`text.grad.gold_*`).
    Gold,
    /// Streak palette (`text.grad.streak_*`).
    Streak,
    /// Troop order palette (`text.grad.order_*`).
    Order,
    /// Advance / Surge palette (`text.grad.advance_*`).
    Advance,
}

impl TextGradient {
    /// Encoded `TextInstanceGpu::kind` value inside the MSDF text range (`<= 1.5`).
    #[inline]
    pub const fn kind_value(self) -> f32 {
        match self {
            Self::None => KIND_GLYPH,
            Self::AutoFromColor => 0.6,
            Self::Gold => 0.8,
            Self::Streak => 1.0,
            Self::Order => 1.2,
            Self::Advance => 1.4,
        }
    }
}
pub const KIND_DISC: f32 = 2.0;
pub const KIND_RING: f32 = 3.0;
pub const KIND_SPRITE: f32 = 4.0;
pub const KIND_RECT: f32 = 5.0;
pub const KIND_TRIANGLE: f32 = 6.0;
pub const KIND_CROSS: f32 = 7.0;
pub const KIND_LANDING_BEACON: f32 = 9.0;
pub const KIND_ARC: f32 = 8.0;
pub const KIND_ROUNDED_RECT: f32 = 10.0;
pub const KIND_BUILDING_SPRITE: f32 = 11.0;
pub const KIND_STATUS_SPRITE: f32 = 12.0;
/// Badge-atlas art drawn with the emoji outline and shadow.
pub const KIND_ICON: f32 = 13.0;
/// Procedural tactical ground selection / hover ghost ring (StarCraft-style glow + segmented arcs).
pub const KIND_SELECTION_RING: f32 = 14.0;
/// Procedural SDF building LOD marker (OpenFront-style geometric shape + silhouette/sprite blend).
pub const KIND_BUILDING_MARKER: f32 = 15.0;
/// Procedural road or railway leg, styled by level in `shade_route`.
pub const KIND_ROUTE: f32 = 16.0;

/// Procedural building range field (`shade_range_field`): area of influence on the ground.
pub const KIND_RANGE_FIELD: f32 = 17.0;

/// Procedural road/railway intersection pool (`shade_route_junction`): one quad per
/// junction node, drawn over the leg caps so crossings read as a single surface.
pub const KIND_ROUTE_JUNCTION: f32 = 18.0;

/// Procedural StarCraft-style tactical ground order confirmation burst (`shade_order_ping`).
pub const KIND_ORDER_PING: f32 = 19.0;

/// Procedural animated tactical order vector line (`shade_order_line`).
pub const KIND_ORDER_LINE: f32 = 20.0;

/// Sprite alpha contour clipped to an overlapping world portrait.
pub const KIND_BUILDING_OUTLINE: f32 = 21.0;

/// Single-quad tactical construction/upgrade progress bar card + recessed track + clipped fill.
pub const KIND_PROGRESS_BAR: f32 = 22.0;

/// Visual archetype of a ground order confirmation ping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderPingStyle {
    /// Land troop move / neutral expansion (cardinal inward chevrons + ripple + 6-dash ring).
    TroopExpand,
    /// Land troop hostile assault (45-deg diagonal lock-on chevrons + sharper inner pulse).
    TroopAssault,
    /// Amphibious transport boats with troops (double naval wake ripples + 4 landing brackets).
    TransportBoats,
    /// Warship manual move order on water (cardinal chevrons + sonar ring + tactical vector).
    WarshipMove,
}

impl OrderPingStyle {
    pub(crate) const fn shader_id(self) -> f32 {
        match self {
            Self::TroopExpand => 0.0,
            Self::TroopAssault => 1.0,
            Self::TransportBoats => 2.0,
            Self::WarshipMove => 3.0,
        }
    }
}

/// Motif of a range field. The game rule behind the radius stays with the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeFieldStyle {
    /// City build area: hex lattice toward the edge, slow pulse.
    Territory,
    /// Tower fire range: radar sweep, range bands, cardinal brackets.
    Defense,
    /// SAM interception dome: latitude rings, spokes, twin sweeps.
    AirDefense,
    /// Blocked area: moving hazard hatch.
    Forbidden,
}

impl RangeFieldStyle {
    fn shader_id(self) -> f32 {
        match self {
            Self::Territory => 0.0,
            Self::Defense => 1.0,
            Self::AirDefense => 2.0,
            Self::Forbidden => 3.0,
        }
    }
}

/// One range field instance. Lengths are physical pixels.
#[derive(Clone, Copy, Debug)]
pub struct RangeField {
    pub center: [f32; 2],
    pub radius: f32,
    pub style: RangeFieldStyle,
    /// Monotonic seconds; drives sweeps and pulses.
    pub time_secs: f32,
    /// Opening animation `0..1`; `1` is fully deployed.
    pub deploy: f32,
    pub reduced_motion: bool,
    /// Field tint; alpha is the overall opacity.
    pub color: [f32; 4],
    /// Highlight rgb; alpha is the bloom gain.
    pub accent: [f32; 4],
    /// Physical pixels per CSS pixel, for fixed-size details.
    pub px_scale: f32,
    pub rim_px: f32,
}

impl RangeField {
    pub(crate) fn packed_style(self) -> [f32; 4] {
        [
            self.style.shader_id(),
            if self.reduced_motion {
                0.0
            } else {
                self.time_secs.rem_euclid(RANGE_FIELD_TIME_WRAP)
            },
            self.deploy.clamp(0.0, 1.0),
            if self.reduced_motion { 1.0 } else { 0.0 },
        ]
    }
}

/// Every shader period divides this, so the wrap is seamless.
const RANGE_FIELD_TIME_WRAP: f32 = 240.0;

/// Geometric SDF shape assigned to each building type in `shade_building_marker`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingMarkerShape {
    Circle = 0,
    Triangle = 1,
    Square = 2,
    Pentagon = 3,
    Hexagon = 4,
    Octagon = 5,
    Diamond = 6,
}

impl BuildingMarkerShape {
    pub const LOD_BASE_RADIUS: f32 = 0.34;
    pub const LOD_GLYPH_SPAN: f32 = 0.68;
    pub const LOD_TRIANGLE_GLYPH_OFFSET_Y: f32 = 0.036;

    const ALL: [Self; 7] = [
        Self::Circle,
        Self::Triangle,
        Self::Square,
        Self::Pentagon,
        Self::Hexagon,
        Self::Octagon,
        Self::Diamond,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Circle => "circle",
            Self::Triangle => "triangle",
            Self::Square => "square",
            Self::Pentagon => "pentagon",
            Self::Hexagon => "hexagon",
            Self::Octagon => "octagon",
            Self::Diamond => "diamond",
        }
    }

    const fn lod_geometry(self) -> (u8, f32, f32, f32) {
        match self {
            Self::Circle => (0, 1.0, 0.0, 0.058),
            Self::Triangle => (3, 1.28, 1.5707963, 0.044),
            Self::Square => (4, 1.12, 0.0, 0.056),
            Self::Pentagon => (5, 1.08, 1.5707963, 0.060),
            Self::Hexagon => (6, 1.08, 1.5707963, 0.060),
            Self::Octagon => (8, 1.04, 0.0, 0.064),
            Self::Diamond => (4, 1.22, 0.7853982, 0.050),
        }
    }

    /// CSS path uses the same local-UV radius, scale, and rotation as the map LOD SDF.
    pub fn css_clip_path(self) -> String {
        let (sides, radius_scale, rotation, _) = self.lod_geometry();
        Self::css_clip_path_for_radius(
            sides,
            Self::LOD_BASE_RADIUS * radius_scale,
            rotation,
        )
    }

    /// The interior contour follows the same SDF border width as the map LOD.
    pub fn css_fill_clip_path(self) -> String {
        let (sides, radius_scale, rotation, border_width) = self.lod_geometry();
        let sides_f = f32::from(sides.max(1));
        let border_radius = if sides == 0 {
            border_width
        } else {
            border_width / (std::f32::consts::PI / sides_f).cos()
        };
        Self::css_clip_path_for_radius(
            sides,
            Self::LOD_BASE_RADIUS * radius_scale - border_radius,
            rotation,
        )
    }

    fn css_clip_path_for_radius(sides: u8, radius: f32, rotation: f32) -> String {
        if sides == 0 {
            return format!("circle({:.2}%)", radius * 100.0);
        }

        let sides = usize::from(sides);
        let first_vertex = rotation + std::f32::consts::PI / sides as f32;
        let step = std::f32::consts::TAU / sides as f32;
        let mut clip = String::from("polygon(");
        for index in 0..sides {
            if index > 0 {
                clip.push_str(", ");
            }
            let angle = first_vertex + step * index as f32;
            let x = 50.0 + radius * 100.0 * angle.cos();
            let y = 50.0 + radius * 100.0 * angle.sin();
            let _ = write!(clip, "{x:.2}% {y:.2}%");
        }
        clip.push(')');
        clip
    }

    /// WGSL generated from the same geometry table used for the HUD's SVG/CSS badges.
    pub fn lod_shader_functions() -> String {
        let mut source = String::new();
        let _ = writeln!(
            source,
            "fn building_marker_base_radius() -> f32 {{ return {:.3}; }}",
            Self::LOD_BASE_RADIUS
        );
        let _ = writeln!(
            source,
            "fn building_marker_glyph_span() -> f32 {{ return {:.3}; }}",
            Self::LOD_GLYPH_SPAN
        );
        let _ = writeln!(
            source,
            "fn building_marker_triangle_glyph_offset_y() -> f32 {{ return {:.3}; }}",
            Self::LOD_TRIANGLE_GLYPH_OFFSET_Y
        );
        source.push_str(
            "fn building_shape_sdf(p: vec2<f32>, radius: f32, shape_id: f32) -> f32 {\n",
        );
        for (index, shape) in Self::ALL.into_iter().enumerate() {
            let (_, radius_scale, rotation, _) = shape.lod_geometry();
            let threshold = index as f32 + 0.5;
            if shape == Self::Circle {
                let _ = writeln!(
                    source,
                    "    if (shape_id < {threshold:.1}) {{ return length(p) - radius; }}"
                );
            } else if index + 1 < Self::ALL.len() {
                let (sides, _, _, _) = shape.lod_geometry();
                let _ = writeln!(
                    source,
                    "    if (shape_id < {threshold:.1}) {{ return sd_polygon(p, radius * {radius_scale:.2}, {sides}.0, {rotation:.7}); }}"
                );
            } else {
                let (sides, _, _, _) = shape.lod_geometry();
                let _ = writeln!(
                    source,
                    "    return sd_polygon(p, radius * {radius_scale:.2}, {sides}.0, {rotation:.7});"
                );
            }
        }
        source.push_str("}\n\nfn building_shape_border_w(shape_id: f32) -> f32 {\n");
        for (index, shape) in Self::ALL.into_iter().enumerate() {
            let (_, _, _, border_width) = shape.lod_geometry();
            let threshold = index as f32 + 0.5;
            if index + 1 < Self::ALL.len() {
                let _ = writeln!(
                    source,
                    "    if (shape_id < {threshold:.1}) {{ return {border_width:.3}; }}"
                );
            } else {
                let _ = writeln!(source, "    return {border_width:.3};");
            }
        }
        source.push_str("}\n");
        source
    }
}

/// Parameters for one GPU-rendered OpenFront-style building LOD marker.
#[derive(Clone, Copy, Debug)]
pub struct BuildingMarkerInstance {
    pub center: [f32; 2],
    /// Visible logical diameter in physical pixels (expanded internally for halo/AA margin).
    pub size: [f32; 2],
    pub uv_rect: [f32; 4],
    /// Horizontal `[u0, u1]` slice inside `status_atlas` for the mid-zoom LOD icon.
    pub icon_uv: [f32; 2],
    pub fill_color: [f32; 4],
    pub border_color: [f32; 3],
    pub shape: BuildingMarkerShape,
    pub glyph_alpha: f32,
    pub sprite_blend: f32,
    pub icon_fill: f32,
    pub stack_hint: bool,
    pub under_construction: bool,
    pub highlight_width: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameplateStatusSprite {
    Request,
    AlliancePending,
    Allied,
    Traitor,
    Rank1,
    Rank2,
    Rank3,
    You,
    Disconnected,
    UpgradeSparkle,
    Wilderness,
    Troops,
    Death,
    Radiation,
    ArrowUp,
    Gold,
    Boat,
    Clock,
    Shield,
    Range,
    Speed,
    LodCity,
    LodTower,
    LodTradingPost,
    LodPort,
    LodMilitaryCamp,
    LodSam,
    LodSilo,
}

impl NameplateStatusSprite {
    pub const ALL: [Self; 28] = [
        Self::Request,
        Self::AlliancePending,
        Self::Allied,
        Self::Traitor,
        Self::Rank1,
        Self::Rank2,
        Self::Rank3,
        Self::You,
        Self::Disconnected,
        Self::UpgradeSparkle,
        Self::Wilderness,
        Self::Troops,
        Self::Death,
        Self::Radiation,
        Self::ArrowUp,
        Self::Gold,
        Self::Boat,
        Self::Clock,
        Self::Shield,
        Self::Range,
        Self::Speed,
        Self::LodCity,
        Self::LodTower,
        Self::LodTradingPost,
        Self::LodPort,
        Self::LodMilitaryCamp,
        Self::LodSam,
        Self::LodSilo,
    ];

    /// File name in `assets/art/icons/` and cell name in the generated strip.
    pub const fn art_name(self) -> &'static str {
        match self {
            Self::Request => "request",
            Self::AlliancePending => "request",
            Self::Allied => "allied",
            Self::Traitor => "traitor",
            Self::Rank1 => "rank-1",
            Self::Rank2 => "rank-2",
            Self::Rank3 => "rank-3",
            Self::You => "you",
            Self::Disconnected => "disconnected",
            Self::UpgradeSparkle => "upgrade-sparkle",
            Self::Wilderness => "wilderness",
            Self::Troops => "troops",
            Self::Death => "death",
            Self::Radiation => "radiation",
            Self::ArrowUp => "arrow-up",
            Self::Gold => "gold",
            Self::Boat => "boat",
            Self::Clock => "clock",
            Self::Shield => "shield",
            Self::Range => "range",
            Self::Speed => "speed",
            Self::LodCity => "lod-city",
            Self::LodTower => "lod-tower",
            Self::LodTradingPost => "lod-trading-post",
            Self::LodPort => "lod-port",
            Self::LodMilitaryCamp => "lod-military-camp",
            Self::LodSam => "lod-sam",
            Self::LodSilo => "lod-silo",
        }
    }

    pub fn uv_rect(self) -> [f32; 4] {
        let cells = &super::badge_atlas::CELLS;
        let column = cells
            .iter()
            .position(|cell| *cell == self.art_name())
            .unwrap_or_default() as f32;
        let width = 1.0 / cells.len() as f32;
        [column * width, 0.0, (column + 1.0) * width, 1.0]
    }
}

// One cell per portrait the match draws. The atlas grows by rows of `AVATAR_COLS` cells and
// never frees a cell during a match. 32 × 128 px keeps both sides within 4096 px for mobile
// GPUs while holding every catalog portrait at once.
pub const AVATAR_CELL: u32 = 128;
pub const AVATAR_COLS: u32 = 32;
pub const AVATAR_MAX_ROWS: u32 = 32;
pub const AVATAR_MAX_SLOTS: usize = (AVATAR_COLS * AVATAR_MAX_ROWS) as usize;

pub const AVATAR_FALLBACK_SLOT: usize = 0;
pub const AVATAR_GOLD_SLOT: usize = 1;

pub fn avatar_slot_uv(slot: usize, rows: u32) -> [f32; 4] {
    let i = slot as u32;
    let col = i % AVATAR_COLS;
    let row = i / AVATAR_COLS;
    let aw = (AVATAR_COLS * AVATAR_CELL) as f32;
    let ah = (rows * AVATAR_CELL) as f32;
    let u0 = ((col * AVATAR_CELL) as f32 + 0.5) / aw;
    let v0 = ((row * AVATAR_CELL) as f32 + 0.5) / ah;
    [
        u0,
        v0,
        u0 + (AVATAR_CELL - 1) as f32 / aw,
        v0 + (AVATAR_CELL - 1) as f32 / ah,
    ]
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, blade_macros::Vertex)]
pub struct TextInstanceGpu {
    pub screen_pos: [f32; 2],
    pub size: [f32; 2],
    pub uv_rect: [f32; 4],
    /// Normalized quad area containing the logical content inside the instance quad. Emoji use
    /// this to reserve transparent room for the outline/shadow; rings use it to reserve their
    /// antialias fringe. Other primitives use the full quad.
    pub content_rect: [f32; 4],
    pub color: [f32; 4],
    pub outline_color: [f32; 4],
    pub face_dilate: f32,
    pub outline_thickness: f32,
    pub underlay_offset_y: f32,
    pub underlay_softness: f32,
    pub kind: f32,
}

#[derive(blade_macros::ShaderData)]
pub struct TextShaderData {
    pub globals: TextGlobals,
    pub font_atlas: gpu::TextureView,
    pub font_sampler: gpu::Sampler,
    pub avatar_atlas: gpu::TextureView,
    pub avatar_sampler: gpu::Sampler,
    pub building_atlas: gpu::TextureView,
    pub building_sampler: gpu::Sampler,
    pub status_atlas: gpu::TextureView,
    pub status_sampler: gpu::Sampler,
    pub terrain_atlas: gpu::TextureView,
    pub relief_atlas: gpu::TextureView,
}
