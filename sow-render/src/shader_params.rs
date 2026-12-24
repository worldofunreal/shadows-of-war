//! Shared catalog for the live shader controls in Dev Tools.

pub const PARAM_CAPACITY: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    Number,
    Bool,
    Color,
    Vector,
    Select,
}

#[derive(Clone, Copy, Debug)]
pub struct ParamOption {
    pub label: &'static str,
    pub value: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ParamDef {
    pub id: &'static str,
    pub label: &'static str,
    pub section: &'static str,
    pub kind: ParamKind,
    pub default: [f32; 4],
    pub min: f32,
    pub max: f32,
    pub step: f32,
    pub unit: &'static str,
    /// True when the fourth color channel is a live opacity, not a fixed 1.0.
    pub alpha: bool,
    /// Names a live WGSL slot. Slots are assigned from this catalog in order.
    pub shader_token: Option<&'static str>,
    pub options: &'static [ParamOption],
}

const NO_OPTIONS: &[ParamOption] = &[];
const TERRAIN_PALETTES: &[ParamOption] = &[
    ParamOption { label: "Classic", value: 0.0 },
    ParamOption { label: "OpenFrust", value: 1.0 },
];
const TERRAIN_TEXTURES: &[ParamOption] = &[
    ParamOption { label: "Auto", value: 0.0 },
    ParamOption { label: "Grass tufts", value: 1.0 },
    ParamOption { label: "Dry soil", value: 2.0 },
    ParamOption { label: "Forest canopy", value: 3.0 },
    ParamOption { label: "Rock strata", value: 4.0 },
    ParamOption { label: "Moss patches", value: 5.0 },
    ParamOption { label: "Sand ripples", value: 6.0 },
    ParamOption { label: "Loose scree", value: 7.0 },
    ParamOption { label: "Leaf litter", value: 8.0 },
];
const BLEND_OPTIONS: &[ParamOption] = &[
    ParamOption {
        label: "Normal mix",
        value: 0.0,
    },
    ParamOption {
        label: "Multiply",
        value: 1.0,
    },
    ParamOption {
        label: "Overlay",
        value: 2.0,
    },
    ParamOption {
        label: "Albedo only",
        value: 3.0,
    },
];

const SKIN_TONE_OPTIONS: &[ParamOption] = &[
    ParamOption {
        label: "Original",
        value: 0.0,
    },
    ParamOption {
        label: "Dark",
        value: 1.0,
    },
    ParamOption {
        label: "Light",
        value: 2.0,
    },
];

const SKIN_BLEND_OPTIONS: &[ParamOption] = &[
    ParamOption {
        label: "Original",
        value: 0.0,
    },
    ParamOption {
        label: "Normal",
        value: 1.0,
    },
    ParamOption {
        label: "Multiply",
        value: 2.0,
    },
    ParamOption {
        label: "Overlay",
        value: 3.0,
    },
];

macro_rules! number {
    ($id:literal, $label:literal, $section:literal, $default:expr, $min:expr, $max:expr, $step:expr, $unit:literal, $token:literal) => {
        ParamDef {
            id: $id,
            label: $label,
            section: $section,
            kind: ParamKind::Number,
            default: [$default, 0.0, 0.0, 0.0],
            min: $min,
            max: $max,
            step: $step,
            unit: $unit,
            alpha: false,
            shader_token: Some($token),
            options: NO_OPTIONS,
        }
    };
}
macro_rules! color {
    ($id:literal, $label:literal, $section:literal, [$r:expr, $g:expr, $b:expr], $token:literal) => {
        ParamDef {
            id: $id,
            label: $label,
            section: $section,
            kind: ParamKind::Color,
            default: [$r, $g, $b, 1.0],
            min: 0.0,
            max: 1.0,
            step: 0.004,
            unit: "sRGB",
            alpha: false,
            shader_token: Some($token),
            options: NO_OPTIONS,
        }
    };
}
macro_rules! linear_color {
    ($id:literal, $label:literal, $section:literal, [$r:expr, $g:expr, $b:expr], $token:literal) => {
        ParamDef {
            id: $id,
            label: $label,
            section: $section,
            kind: ParamKind::Color,
            default: [$r, $g, $b, 1.0],
            min: 0.0,
            max: 4.0,
            step: 0.004,
            unit: "linear RGB",
            alpha: false,
            shader_token: Some($token),
            options: NO_OPTIONS,
        }
    };
}
macro_rules! linear_rgba {
    ($id:literal, $label:literal, $section:literal, [$r:expr, $g:expr, $b:expr, $a:expr], $token:literal) => {
        ParamDef {
            id: $id,
            label: $label,
            section: $section,
            kind: ParamKind::Color,
            default: [$r, $g, $b, $a],
            min: 0.0,
            max: 4.0,
            step: 0.004,
            unit: "linear RGB",
            alpha: true,
            shader_token: Some($token),
            options: NO_OPTIONS,
        }
    };
}
macro_rules! vector {
    ($id:literal, $label:literal, $section:literal, [$x:expr, $y:expr, $z:expr], $min:expr, $max:expr, $step:expr, $unit:literal, $token:literal) => {
        ParamDef {
            id: $id,
            label: $label,
            section: $section,
            kind: ParamKind::Vector,
            default: [$x, $y, $z, 0.0],
            min: $min,
            max: $max,
            step: $step,
            unit: $unit,
            alpha: false,
            shader_token: Some($token),
            options: NO_OPTIONS,
        }
    };
}
macro_rules! flag {
    ($id:literal, $label:literal, $section:literal, $default:expr, $token:literal) => {
        ParamDef {
            id: $id,
            label: $label,
            section: $section,
            kind: ParamKind::Bool,
            default: [$default, 0.0, 0.0, 0.0],
            min: 0.0,
            max: 1.0,
            step: 1.0,
            unit: "",
            alpha: false,
            shader_token: Some($token),
            options: NO_OPTIONS,
        }
    };
}
macro_rules! legacy_number {
    ($id:literal, $label:literal, $section:literal, $default:expr, $min:expr, $max:expr, $step:expr, $unit:literal) => {
        ParamDef {
            id: $id,
            label: $label,
            section: $section,
            kind: ParamKind::Number,
            default: [$default, 0.0, 0.0, 0.0],
            min: $min,
            max: $max,
            step: $step,
            unit: $unit,
            alpha: false,
            shader_token: None,
            options: NO_OPTIONS,
        }
    };
}
macro_rules! legacy_bool {
    ($id:literal, $label:literal, $section:literal, $default:expr) => {
        ParamDef {
            id: $id,
            label: $label,
            section: $section,
            kind: ParamKind::Bool,
            default: [if $default { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
            min: 0.0,
            max: 1.0,
            step: 1.0,
            unit: "",
            alpha: false,
            shader_token: None,
            options: NO_OPTIONS,
        }
    };
}
macro_rules! selection {
    ($id:literal, $label:literal, $section:literal, $default:expr, $options:expr) => {
        selection!($id, $label, $section, $default, $options, None)
    };
    ($id:literal, $label:literal, $section:literal, $default:expr, $options:expr, $token:expr) => {
        ParamDef {
            id: $id,
            label: $label,
            section: $section,
            kind: ParamKind::Select,
            default: [$default, 0.0, 0.0, 0.0],
            min: 0.0,
            max: ($options)[($options).len() - 1].value,
            step: 1.0,
            unit: "",
            alpha: false,
            shader_token: $token,
            options: $options,
        }
    };
}

/// Era weapons are off for players until their art holds up. Pick one Era to review it, or the
/// player's own.
const WEAPON_ERAS: &[ParamOption] = &[
    ParamOption {
        value: 0.0,
        label: "Off",
    },
    ParamOption {
        value: 1.0,
        label: "Ancient",
    },
    ParamOption {
        value: 2.0,
        label: "Classical",
    },
    ParamOption {
        value: 3.0,
        label: "Medieval",
    },
    ParamOption {
        value: 4.0,
        label: "Renaissance",
    },
    ParamOption {
        value: 5.0,
        label: "Industrial",
    },
    ParamOption {
        value: 6.0,
        label: "Atomic",
    },
    ParamOption {
        value: 7.0,
        label: "Modern",
    },
    ParamOption {
        value: 8.0,
        label: "Future",
    },
    ParamOption {
        value: 9.0,
        label: "Player's Era",
    },
];

pub static PARAMS: &[ParamDef] = &[
    // Existing live controls are represented here too, so the panel and state
    // publisher share one list instead of separately maintained field tables.
    legacy_number!(
        "thickness",
        "Border width",
        "Borders",
        0.33,
        0.0,
        1.0,
        0.01,
        "cells"
    ),
    legacy_number!(
        "darkness",
        "Border brightness",
        "Borders",
        0.35,
        0.0,
        1.0,
        0.01,
        ""
    ),
    legacy_number!(
        "shore_thickness",
        "Land shore width",
        "Coast",
        0.35,
        0.0,
        1.0,
        0.01,
        "cells"
    ),
    legacy_number!(
        "shore_darkness",
        "Land shore brightness",
        "Coast",
        1.0,
        0.0,
        1.0,
        0.01,
        ""
    ),
    legacy_number!(
        "conquest_duration",
        "Conquest duration",
        "Conquest",
        1.5,
        0.1,
        10.0,
        0.1,
        "s"
    ),
    legacy_number!(
        "territory_opacity",
        "Territory opacity",
        "Territories",
        0.84,
        0.0,
        1.0,
        0.01,
        ""
    ),
    number!(
        "territory.saturation",
        "Territory saturation",
        "Territories",
        0.85,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_TERRITORY_SATURATION"
    ),
    selection!(
        "blend_mode",
        "Territory blend",
        "Territories",
        0.0,
        BLEND_OPTIONS
    ),
    selection!(
        "tribe_blend_mode",
        "Tribe blend",
        "Territories",
        0.0,
        BLEND_OPTIONS
    ),
    legacy_number!(
        "font_size_scale",
        "Text size",
        "Text",
        2.0,
        0.5,
        2.5,
        0.01,
        "×"
    ),
    legacy_number!(
        "font_face_dilate",
        "Glyph fill",
        "Text",
        -0.2,
        -1.0,
        2.0,
        0.01,
        ""
    ),
    legacy_number!(
        "font_outline_thickness",
        "Glyph outline",
        "Text",
        1.0,
        0.0,
        3.0,
        0.01,
        "px"
    ),
    legacy_number!(
        "font_shadow_y",
        "Glyph shadow offset",
        "Text",
        2.0,
        0.0,
        5.0,
        0.01,
        "px"
    ),
    legacy_number!(
        "font_underlay_softness",
        "Glyph shadow softness",
        "Text",
        0.1,
        0.0,
        2.0,
        0.01,
        ""
    ),
    legacy_number!(
        "font_char_spacing",
        "Glyph spacing",
        "Text",
        1.08,
        0.8,
        1.8,
        0.01,
        "×"
    ),
    legacy_bool!("vfx_conquer", "Conquest effect", "Conquest", true),
    legacy_bool!(
        "vfx_border_breathe",
        "Ability border pulse",
        "Borders",
        true
    ),
    legacy_bool!(
        "vfx_dialog_border",
        "Terms dialog border",
        "Dialog highlight",
        true
    ),
    legacy_bool!(
        "vfx_energy_flow",
        "Contested border shimmer",
        "Borders",
        true
    ),
    legacy_bool!(
        "vfx_heartbeat",
        "Ability territory pulse",
        "Territories",
        true
    ),
    legacy_bool!("fog_of_war", "Visibility shading", "Fog of war", false),
    legacy_bool!("vfx_ambient_grade", "Warm color cycle", "Lighting", false),
    legacy_bool!(
        "vfx_screen_vignette",
        "Screen vignette",
        "Screen atmosphere",
        false
    ),
    flag!(
        "vfx.alerts",
        "Screen alerts",
        "Screen alerts",
        1.0,
        "MAP_ALERTS_ENABLED"
    ),
    legacy_bool!(
        "vfx_holo_grid",
        "Placement grid glow",
        "Placement grid",
        true
    ),
    legacy_bool!("vfx_movers", "Mover sprites", "Movers", true),
    legacy_bool!("vfx_blasts", "Nuke blasts & craters", "Movers", true),
    selection!(
        "vfx_weapon_era",
        "Attack weapon Era",
        "Movers",
        0.0,
        WEAPON_ERAS
    ),
    legacy_bool!(
        "vfx_tutorial_highlight",
        "Tutorial target highlight",
        "Tutorial highlight",
        true
    ),
    legacy_bool!("vfx_mover_trails", "Mover trails", "Movers", true),
    legacy_bool!("vfx_click_markers", "Click markers", "World text", true),
    legacy_bool!("vfx_railways", "Railway tracks", "Railways", true),
    legacy_bool!("vfx_trains", "Moving trains", "Railways", true),
    legacy_number!(
        "railway_min_zoom",
        "Minimum zoom",
        "Railways",
        2.5,
        0.1,
        20.0,
        0.05,
        "×"
    ),
    legacy_number!(
        "railway_track_width",
        "Track width",
        "Railways",
        2.0,
        0.5,
        6.0,
        0.1,
        "px"
    ),
    legacy_number!(
        "railway_opacity",
        "Track opacity",
        "Railways",
        0.7,
        0.0,
        1.0,
        0.05,
        ""
    ),
    legacy_number!(
        "train_max_count",
        "Maximum trains",
        "Railways",
        16.0,
        0.0,
        60.0,
        1.0,
        "trains"
    ),
    legacy_number!(
        "train_speed",
        "Train speed",
        "Railways",
        4.5,
        0.0,
        24.0,
        0.5,
        "tiles/s"
    ),
    legacy_number!(
        "train_size",
        "Train size",
        "Railways",
        10.0,
        3.0,
        24.0,
        1.0,
        "px"
    ),
    legacy_bool!(
        "vfx_attack_badges",
        "Attack troop badges",
        "World text",
        true
    ),
    legacy_bool!("vfx_world_buildings", "World buildings", "World text", true),
    legacy_bool!("vfx_bot_avatars", "Bot avatars", "World text", true),
    legacy_bool!("vfx_nameplate_names", "Nameplate names", "World text", true),
    legacy_bool!(
        "vfx_nameplate_troops",
        "Nameplate troops",
        "World text",
        true
    ),
    // Water palette matches OpenFront's encodeTerrainTile: shoreline water plus continuous depth darkening.
    color!(
        "water.ocean.shore",
        "Shore water",
        "Ocean water",
        [126.0 / 255.0, 170.0 / 255.0, 203.0 / 255.0],
        "MAP_WATER_SHORE"
    ),
    color!(
        "water.ocean.shallow",
        "Ocean water",
        "Ocean water",
        [71.0 / 255.0, 133.0 / 255.0, 181.0 / 255.0],
        "MAP_WATER_SHALLOW"
    ),
    color!(
        "water.inland.color",
        "Lakes and rivers",
        "Inland water",
        [52.0 / 255.0, 160.0 / 255.0, 196.0 / 255.0],
        "MAP_WATER_INLAND"
    ),
    number!(
        "water.inland.strength",
        "Inland water strength",
        "Inland water",
        1.0,
        0.0,
        1.0,
        0.01,
        "×",
        "MAP_WATER_INLAND_STRENGTH"
    ),
    number!(
        "water.inland.brightness",
        "Inland water brightness",
        "Inland water",
        1.0,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_WATER_INLAND_BRIGHTNESS"
    ),
    number!(
        "water.depth_cap",
        "Depth color limit",
        "Ocean water",
        10.0,
        1.0,
        31.0,
        1.0,
        "depth steps",
        "MAP_WATER_DEPTH_CAP"
    ),
    number!(
        "water.depth_scale",
        "Depth scale",
        "Ocean water",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "MAP_WATER_DEPTH_SCALE"
    ),
    number!(
        "water.shore_band_width",
        "Ocean edge width",
        "Ocean water",
        0.35,
        0.0,
        8.0,
        0.05,
        "cells",
        "MAP_WATER_SHORE_WIDTH"
    ),
    number!(
        "water.shore_fade_width",
        "Ocean edge softness",
        "Ocean water",
        0.15,
        0.0,
        2.0,
        0.05,
        "cells",
        "MAP_WATER_SHORE_FADE"
    ),
    number!(
        "water.shore_strength",
        "Ocean edge tint strength",
        "Ocean water",
        0.45,
        0.0,
        1.0,
        0.01,
        "×",
        "MAP_WATER_SHORE_STRENGTH"
    ),
    number!(
        "water.brightness",
        "Water brightness",
        "Ocean water",
        1.0,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_WATER_BRIGHTNESS"
    ),
    color!(
        "land.shore.color",
        "Shore land",
        "Terrain",
        [204.0 / 255.0, 203.0 / 255.0, 158.0 / 255.0],
        "MAP_LAND_SHORE"
    ),
    selection!(
        "relief.terrain.palette",
        "Terrain palette",
        "Terrain",
        0.0,
        TERRAIN_PALETTES,
        Some("MAP_RELIEF_PALETTE")
    ),
    number!(
        "relief.terrain.surface_detail",
        "Surface detail",
        "Texture preview",
        0.85,
        0.0,
        1.0,
        0.01,
        "×",
        "MAP_RELIEF_SURFACE_DETAIL"
    ),
    flag!(
        "relief.terrain.close_materials",
        "Close-up materials",
        "Texture preview",
        1.0,
        "MAP_RELIEF_CLOSE_MATERIALS"
    ),
    selection!(
        "relief.texture.preview", "Preview texture", "Texture preview", 0.0,
        TERRAIN_TEXTURES, Some("MAP_TEXTURE_PREVIEW")
    ),
    selection!(
        "relief.texture.plains", "Plains texture", "Material assignment", 0.0,
        TERRAIN_TEXTURES, Some("MAP_TEXTURE_PLAINS")
    ),
    selection!(
        "relief.texture.highlands", "Highlands texture", "Material assignment", 0.0,
        TERRAIN_TEXTURES, Some("MAP_TEXTURE_HIGHLANDS")
    ),
    selection!(
        "relief.texture.mountains", "Mountain texture", "Material assignment", 0.0,
        TERRAIN_TEXTURES, Some("MAP_TEXTURE_MOUNTAINS")
    ),
    number!(
        "relief.texture.forest_cover", "Forest coverage", "Material assignment",
        0.45, 0.0, 1.0, 0.01, "×", "MAP_TEXTURE_FOREST_COVER"
    ),
    number!(
        "relief.texture.scale", "Base repeat rate", "Texture detail",
        0.16, 0.04, 0.45, 0.01, "repeats/tile", "MAP_TEXTURE_SCALE"
    ),
    number!(
        "relief.texture.close_scale", "Close detail scale", "Texture detail",
        3.1, 0.5, 7.0, 0.1, "×", "MAP_TEXTURE_CLOSE_SCALE"
    ),
    number!(
        "relief.texture.close_zoom", "Close detail starts at", "Texture detail",
        18.0, 6.0, 80.0, 1.0, "px/tile", "MAP_TEXTURE_CLOSE_ZOOM"
    ),
    number!(
        "relief.texture.mip_bias", "Texture sharpness", "Texture detail",
        0.45, -1.5, 1.5, 0.05, "×", "MAP_TEXTURE_SHARPNESS"
    ),
    number!(
        "relief.texture.contrast", "Detail contrast", "Texture detail",
        1.1, 0.0, 2.5, 0.05, "×", "MAP_TEXTURE_CONTRAST"
    ),
    number!(
        "relief.texture.zone_size", "Variation zone size", "Texture detail",
        18.5, 4.0, 64.0, 0.5, "tiles", "MAP_TEXTURE_ZONE_SIZE"
    ),
    number!(
        "relief.texture.warp", "Pattern distortion", "Texture detail",
        1.0, 0.0, 2.0, 0.05, "×", "MAP_TEXTURE_WARP"
    ),
    flag!(
        "relief.terrain.lower_midlands",
        "Lower hills (next match)",
        "Terrain",
        1.0,
        "MAP_RELIEF_LOWER_MIDLANDS"
    ),
    color!(
        "land.plains.color",
        "Plains",
        "Terrain",
        [190.0 / 255.0, 220.0 / 255.0, 138.0 / 255.0],
        "MAP_LAND_PLAINS"
    ),
    flag!(
        "land.peten_canopy",
        "Selva de Petén",
        "Terrain",
        1.0,
        "MAP_PETEN_CANOPY"
    ),
    color!(
        "land.highlands.color",
        "Highlands",
        "Terrain",
        [220.0 / 255.0, 203.0 / 255.0, 158.0 / 255.0],
        "MAP_LAND_HIGHLANDS"
    ),
    color!(
        "land.mountains.color",
        "Mountain base",
        "Terrain",
        [230.0 / 255.0, 230.0 / 255.0, 230.0 / 255.0],
        "MAP_LAND_MOUNTAINS"
    ),
    number!(
        "land.plains.limit",
        "Plains end elevation",
        "Terrain",
        11.0,
        1.0,
        31.0,
        1.0,
        "height",
        "MAP_LAND_PLAINS_LIMIT"
    ),
    number!(
        "land.highlands.limit",
        "Highlands end elevation",
        "Terrain",
        20.0,
        1.0,
        31.0,
        1.0,
        "height",
        "MAP_LAND_HIGHLANDS_LIMIT"
    ),
    number!(
        "land.mountains.limit", "Mountain end elevation", "Terrain",
        31.0, 1.0, 31.0, 1.0, "height", "MAP_LAND_MOUNTAINS_LIMIT"
    ),
    color!(
        "land.snow.color", "Snow caps", "Terrain",
        [246.0 / 255.0, 248.0 / 255.0, 1.0], "MAP_LAND_SNOW"
    ),
    number!(
        "land.material_blend", "Elevation blend width", "Terrain",
        0.9, 0.1, 4.0, 0.1, "height", "MAP_LAND_MATERIAL_BLEND"
    ),
    number!(
        "land.plains.elevation_tint",
        "Plains elevation tint",
        "Terrain",
        2.0 / 255.0,
        -0.05,
        0.05,
        0.0001,
        "per height",
        "MAP_LAND_PLAINS_SLOPE"
    ),
    number!(
        "land.highlands.elevation_tint",
        "Highlands elevation tint",
        "Terrain",
        0.0002,
        -0.05,
        0.05,
        0.0001,
        "per height",
        "MAP_LAND_HIGHLANDS_SLOPE"
    ),
    number!(
        "land.noise_strength",
        "Cell color variation",
        "Terrain",
        0.065,
        0.0,
        0.2,
        0.001,
        "×",
        "MAP_LAND_NOISE"
    ),
    number!(
        "land.highlands_noise_scale",
        "Highlands variation scale",
        "Terrain",
        1.29,
        0.0,
        3.0,
        0.01,
        "×",
        "MAP_LAND_HIGHLANDS_NOISE"
    ),
    number!(
        "land.mountains_noise_scale",
        "Mountain variation scale",
        "Terrain",
        2.09,
        0.0,
        3.0,
        0.01,
        "×",
        "MAP_LAND_MOUNTAINS_NOISE"
    ),
    number!(
        "land.relief_base",
        "Valley brightness",
        "Lighting",
        0.82,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_LAND_RELIEF_BASE"
    ),
    flag!(
        "lighting.relief.enabled",
        "Elevation tint",
        "Lighting",
        0.0,
        "MAP_RELIEF_ENABLED"
    ),
    number!(
        "land.relief_gain",
        "Peak brightness gain",
        "Lighting",
        0.28,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_LAND_RELIEF_GAIN"
    ),
    number!(
        "land.normal_scale",
        "Relief normal scale",
        "Lighting",
        0.1,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_LAND_NORMAL_SCALE"
    ),
    number!(
        "relief.light.amount",
        "Lighting strength",
        "Relief lighting",
        0.95,
        0.0,
        2.0,
        0.01,
        "×",
        "RELIEF_LIGHT_AMOUNT"
    ),
    number!(
        "relief.light.ambient",
        "Base brightness",
        "Relief lighting",
        0.87,
        0.6,
        1.4,
        0.01,
        "×",
        "RELIEF_LIGHT_AMBIENT"
    ),
    number!(
        "relief.light.highlights",
        "Sunlit slopes",
        "Relief lighting",
        2.71,
        0.0,
        3.0,
        0.01,
        "×",
        "RELIEF_LIGHT_HIGHLIGHTS"
    ),
    number!(
        "relief.light.shaded_slopes",
        "Shaded slopes",
        "Relief lighting",
        1.5,
        0.0,
        1.5,
        0.01,
        "×",
        "RELIEF_LIGHT_SHADED_SLOPES"
    ),
    number!(
        "relief.light.occlusion",
        "Valley occlusion",
        "Relief lighting",
        0.53,
        0.0,
        0.6,
        0.01,
        "×",
        "RELIEF_LIGHT_OCCLUSION"
    ),
    number!(
        "relief.light.cast_shadows",
        "Cast shadows",
        "Relief lighting",
        0.0,
        0.0,
        0.6,
        0.005,
        "×",
        "RELIEF_LIGHT_CAST_SHADOWS"
    ),
    number!(
        "relief.light.territory",
        "Lighting on conquered land",
        "Relief lighting",
        1.26,
        0.0,
        2.0,
        0.01,
        "×",
        "RELIEF_LIGHT_TERRITORY"
    ),
    number!(
        "relief.light.campaign_art",
        "Lighting on campaign art",
        "Relief lighting",
        0.79,
        0.0,
        1.5,
        0.01,
        "×",
        "RELIEF_LIGHT_CAMPAIGN_ART"
    ),
    number!(
        "relief.light.detail",
        "Fine slope detail",
        "Relief lighting",
        0.85,
        0.0,
        1.0,
        0.01,
        "×",
        "RELIEF_LIGHT_DETAIL"
    ),
    color!(
        "map.backdrop.color",
        "Outside map",
        "Map",
        [60.0 / 255.0, 60.0 / 255.0, 60.0 / 255.0],
        "MAP_BACKDROP"
    ),
    number!(
        "territory.local.fill",
        "Local territory shade",
        "Territories",
        1.0,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_LOCAL_FILL"
    ),
    number!(
        "territory.local.border",
        "Local border brightness",
        "Territories",
        0.86,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_LOCAL_BORDER"
    ),
    selection!(
        "territory.skin.tone",
        "Pattern tone",
        "Skin patterns",
        0.0,
        SKIN_TONE_OPTIONS,
        Some("MAP_SKIN_TONE")
    ),
    number!(
        "territory.skin.opacity",
        "Pattern opacity",
        "Skin patterns",
        100.0,
        0.0,
        100.0,
        1.0,
        "%",
        "MAP_SKIN_OPACITY"
    ),
    selection!(
        "territory.skin.blend",
        "Pattern blend",
        "Skin patterns",
        0.0,
        SKIN_BLEND_OPTIONS,
        Some("MAP_SKIN_BLEND")
    ),
    flag!(
        "territory.skin.stripe.enabled",
        "Stripes enabled",
        "Skin patterns",
        1.0,
        "MAP_SKIN_STRIPE_ENABLED"
    ),
    number!(
        "territory.skin.stripe.scale",
        "Stripe scale",
        "Skin patterns",
        0.22,
        0.0,
        2.0,
        0.001,
        "",
        "MAP_SKIN_STRIPE_SCALE"
    ),
    vector!(
        "territory.skin.stripe.direction",
        "Stripe direction",
        "Skin patterns",
        [1.0, 1.0, 0.0],
        -4.0,
        4.0,
        0.01,
        "vector",
        "MAP_SKIN_STRIPE_DIRECTION"
    ),
    number!(
        "territory.skin.stripe.width",
        "Stripe width",
        "Skin patterns",
        0.08,
        0.001,
        0.5,
        0.001,
        "",
        "MAP_SKIN_STRIPE_WIDTH"
    ),
    number!(
        "territory.skin.stripe.strength",
        "Stripe strength",
        "Skin patterns",
        0.7,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_SKIN_STRIPE_STRENGTH"
    ),
    linear_color!(
        "territory.skin.stripe.tint",
        "Stripe tint",
        "Skin patterns",
        [1.45, 0.78, 0.38],
        "MAP_SKIN_STRIPE_TINT"
    ),
    flag!(
        "territory.skin.grid.enabled",
        "Grid enabled",
        "Skin patterns",
        1.0,
        "MAP_SKIN_GRID_ENABLED"
    ),
    number!(
        "territory.skin.grid.scale",
        "Grid scale",
        "Skin patterns",
        0.20,
        0.0,
        2.0,
        0.001,
        "",
        "MAP_SKIN_GRID_SCALE"
    ),
    number!(
        "territory.skin.grid.width",
        "Grid line width",
        "Skin patterns",
        0.07,
        0.001,
        0.5,
        0.001,
        "",
        "MAP_SKIN_GRID_WIDTH"
    ),
    number!(
        "territory.skin.grid.strength",
        "Grid strength",
        "Skin patterns",
        0.24,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_SKIN_GRID_STRENGTH"
    ),
    linear_color!(
        "territory.skin.grid.tint",
        "Grid tint",
        "Skin patterns",
        [0.45, 0.85, 0.95],
        "MAP_SKIN_GRID_TINT"
    ),
    flag!(
        "territory.skin.diamond.enabled",
        "Diamonds enabled",
        "Skin patterns",
        1.0,
        "MAP_SKIN_DIAMOND_ENABLED"
    ),
    number!(
        "territory.skin.diamond.scale",
        "Diamond scale",
        "Skin patterns",
        0.16,
        0.0,
        2.0,
        0.001,
        "",
        "MAP_SKIN_DIAMOND_SCALE"
    ),
    number!(
        "territory.skin.diamond.width",
        "Diamond line width",
        "Skin patterns",
        0.08,
        0.001,
        0.5,
        0.001,
        "",
        "MAP_SKIN_DIAMOND_WIDTH"
    ),
    number!(
        "territory.skin.diamond.offset",
        "Diamond spacing",
        "Skin patterns",
        0.20,
        0.0,
        0.5,
        0.001,
        "",
        "MAP_SKIN_DIAMOND_OFFSET"
    ),
    number!(
        "territory.skin.diamond.strength",
        "Diamond strength",
        "Skin patterns",
        0.28,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_SKIN_DIAMOND_STRENGTH"
    ),
    linear_color!(
        "territory.skin.diamond.tint",
        "Diamond tint",
        "Skin patterns",
        [1.0, 0.78, 0.30],
        "MAP_SKIN_DIAMOND_TINT"
    ),
    flag!(
        "territory.skin.wave.enabled",
        "Waves enabled",
        "Skin patterns",
        1.0,
        "MAP_SKIN_WAVE_ENABLED"
    ),
    number!(
        "territory.skin.wave.scale",
        "Waves scale",
        "Skin patterns",
        0.18,
        0.0,
        2.0,
        0.001,
        "",
        "MAP_SKIN_WAVE_SCALE"
    ),
    number!(
        "territory.skin.wave.width",
        "Waves line width",
        "Skin patterns",
        0.07,
        0.001,
        0.5,
        0.001,
        "",
        "MAP_SKIN_WAVE_WIDTH"
    ),
    number!(
        "territory.skin.wave.strength",
        "Waves strength",
        "Skin patterns",
        0.32,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_SKIN_WAVE_STRENGTH"
    ),
    linear_color!(
        "territory.skin.wave.tint",
        "Waves tint",
        "Skin patterns",
        [0.30, 0.62, 1.0],
        "MAP_SKIN_WAVE_TINT"
    ),
    flag!(
        "territory.skin.hex.enabled",
        "Hexes enabled",
        "Skin patterns",
        1.0,
        "MAP_SKIN_HEX_ENABLED"
    ),
    number!(
        "territory.skin.hex.scale",
        "Hexes scale",
        "Skin patterns",
        0.22,
        0.0,
        2.0,
        0.001,
        "",
        "MAP_SKIN_HEX_SCALE"
    ),
    number!(
        "territory.skin.hex.width",
        "Hexes line width",
        "Skin patterns",
        0.06,
        0.001,
        0.5,
        0.001,
        "",
        "MAP_SKIN_HEX_WIDTH"
    ),
    number!(
        "territory.skin.hex.strength",
        "Hexes strength",
        "Skin patterns",
        0.30,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_SKIN_HEX_STRENGTH"
    ),
    linear_color!(
        "territory.skin.hex.tint",
        "Hexes tint",
        "Skin patterns",
        [0.78, 0.56, 1.0],
        "MAP_SKIN_HEX_TINT"
    ),
    flag!(
        "territory.skin.shield.enabled",
        "Shields enabled",
        "Skin patterns",
        1.0,
        "MAP_SKIN_SHIELD_ENABLED"
    ),
    number!(
        "territory.skin.shield.scale",
        "Shields scale",
        "Skin patterns",
        0.20,
        0.0,
        2.0,
        0.001,
        "",
        "MAP_SKIN_SHIELD_SCALE"
    ),
    number!(
        "territory.skin.shield.width",
        "Shields radius",
        "Skin patterns",
        0.26,
        0.001,
        0.5,
        0.001,
        "",
        "MAP_SKIN_SHIELD_WIDTH"
    ),
    number!(
        "territory.skin.shield.strength",
        "Shields strength",
        "Skin patterns",
        0.26,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_SKIN_SHIELD_STRENGTH"
    ),
    linear_color!(
        "territory.skin.shield.tint",
        "Shields tint",
        "Skin patterns",
        [0.92, 0.94, 1.0],
        "MAP_SKIN_SHIELD_TINT"
    ),
    flag!(
        "territory.skin.banner.enabled",
        "Banner enabled",
        "Skin patterns",
        1.0,
        "MAP_SKIN_BANNER_ENABLED"
    ),
    number!(
        "territory.skin.banner.scale",
        "Banner scale",
        "Skin patterns",
        0.16,
        0.0,
        2.0,
        0.001,
        "",
        "MAP_SKIN_BANNER_SCALE"
    ),
    number!(
        "territory.skin.banner.strength",
        "Banner strength",
        "Skin patterns",
        0.30,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_SKIN_BANNER_STRENGTH"
    ),
    linear_color!(
        "territory.skin.banner.tint",
        "Banner tint",
        "Skin patterns",
        [1.30, 0.55, 0.55],
        "MAP_SKIN_BANNER_TINT"
    ),
    flag!(
        "territory.skin.scale.enabled",
        "Scales enabled",
        "Skin patterns",
        1.0,
        "MAP_SKIN_SCALE_ENABLED"
    ),
    number!(
        "territory.skin.scale.scale",
        "Scales scale",
        "Skin patterns",
        0.24,
        0.0,
        2.0,
        0.001,
        "",
        "MAP_SKIN_SCALE_SCALE"
    ),
    number!(
        "territory.skin.scale.width",
        "Scales line width",
        "Skin patterns",
        0.07,
        0.001,
        0.5,
        0.001,
        "",
        "MAP_SKIN_SCALE_WIDTH"
    ),
    number!(
        "territory.skin.scale.strength",
        "Scales strength",
        "Skin patterns",
        0.32,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_SKIN_SCALE_STRENGTH"
    ),
    linear_color!(
        "territory.skin.scale.tint",
        "Scales tint",
        "Skin patterns",
        [0.32, 0.95, 0.55],
        "MAP_SKIN_SCALE_TINT"
    ),
    number!(
        "border.edge_softness",
        "Border edge softness",
        "Borders",
        0.244,
        0.001,
        0.3,
        0.001,
        "cells",
        "MAP_BORDER_SOFTNESS"
    ),
    // Zoom LOD: every zoom here is CSS pixels per tile, so all cutoffs share one scale.
    number!(
        "lod.building.sprite_zoom",
        "Buildings show full art above zoom",
        "Zoom LOD",
        12.0,
        2.0,
        40.0,
        0.5,
        "px/tile",
        "LOD_BUILDING_SPRITE_ZOOM"
    ),
    number!(
        "lod.building.grow_zoom",
        "Sprites lock to tiles above zoom",
        "Zoom LOD",
        26.0,
        8.0,
        60.0,
        1.0,
        "px/tile",
        "LOD_BUILDING_GROW_ZOOM"
    ),
    number!(
        "lod.building.dot_zoom",
        "Buildings hide below zoom",
        "Zoom LOD",
        2.5,
        0.0,
        20.0,
        0.1,
        "px/tile",
        "LOD_BUILDING_DOT_ZOOM"
    ),
    number!(
        "lod.building.district_zoom",
        "Districts appear above zoom",
        "Zoom LOD",
        5.5,
        0.0,
        20.0,
        0.25,
        "px/tile",
        "LOD_BUILDING_DISTRICT_ZOOM"
    ),
    number!(
        "lod.building.icon_px",
        "Building badge size",
        "Zoom LOD",
        22.0,
        10.0,
        56.0,
        1.0,
        "screen px",
        "LOD_BUILDING_ICON_PX"
    ),
    number!(
        "lod.building.dot_px",
        "Building dot size",
        "Zoom LOD",
        13.0,
        6.0,
        28.0,
        0.5,
        "screen px",
        "LOD_BUILDING_DOT_PX"
    ),
    number!(
        "lod.building.min_spacing_px",
        "Building overlap thinning distance",
        "Zoom LOD",
        16.0,
        0.0,
        36.0,
        0.5,
        "screen px",
        "LOD_BUILDING_MIN_SPACING_PX"
    ),
    number!(
        "lod.building.fill_darken",
        "Building marker fill brightness",
        "Zoom LOD",
        0.95,
        0.2,
        1.4,
        0.02,
        "×",
        "TEXT_LOD_BUILDING_FILL_DARKEN"
    ),
    number!(
        "lod.building.border_darken",
        "Building marker border brightness",
        "Zoom LOD",
        0.22,
        0.0,
        1.0,
        0.02,
        "×",
        "TEXT_LOD_BUILDING_BORDER_DARKEN"
    ),
    number!(
        "lod.building.glyph_darken",
        "Building marker silhouette contrast",
        "Zoom LOD",
        0.28,
        0.0,
        1.0,
        0.02,
        "×",
        "TEXT_LOD_BUILDING_GLYPH_DARKEN"
    ),
    number!(
        "lod.nameplate.bot_hide_zoom",
        "Bot names hide below zoom",
        "Zoom LOD",
        1.5,
        0.0,
        100.0,
        0.1,
        "px/tile",
        "LOD_NAMEPLATE_BOT_HIDE_ZOOM"
    ),
    number!(
        "lod.nameplate.dot_text_px",
        "Names become dots below text size",
        "Zoom LOD",
        7.0,
        1.0,
        40.0,
        0.5,
        "screen px",
        "LOD_NAMEPLATE_DOT_TEXT_PX"
    ),
    number!(
        "lod.nameplate.macro_zoom",
        "Macro dot view below zoom",
        "Zoom LOD",
        1.2,
        0.0,
        10.0,
        0.1,
        "px/tile",
        "LOD_NAMEPLATE_MACRO_ZOOM"
    ),
    number!(
        "lod.nameplate.macro_top_n",
        "Strongest names kept in macro view",
        "Zoom LOD",
        5.0,
        0.0,
        30.0,
        1.0,
        "",
        "LOD_NAMEPLATE_MACRO_TOP_N"
    ),
    number!(
        "border.tribe_zoom_cutoff",
        "Tribe borders hide below zoom",
        "Zoom LOD",
        0.0,
        0.0,
        100.0,
        0.1,
        "px/tile",
        "MAP_TRIBE_ZOOM_CUTOFF"
    ),
    linear_color!(
        "border.tribe.color",
        "Tribe border",
        "Borders",
        [0.2, 0.8, 0.2],
        "MAP_BORDER_TRIBE_COLOR"
    ),
    linear_color!(
        "border.neutral.color",
        "Neutral border",
        "Borders",
        [0.025, 0.020, 0.015],
        "MAP_BORDER_NEUTRAL_COLOR"
    ),
    linear_color!(
        "coast.color",
        "Coast tint",
        "Coast",
        [0.55, 0.50, 0.32],
        "MAP_COAST_COLOR"
    ),
    linear_color!(
        "coast.shoreline_color",
        "Shore land tint",
        "Coast",
        [0.72, 0.68, 0.42],
        "MAP_COAST_SHORELINE_COLOR"
    ),
    number!(
        "coast.edge_softness",
        "Coast edge softness",
        "Coast",
        0.04,
        0.001,
        0.3,
        0.001,
        "cells",
        "MAP_COAST_SOFTNESS"
    ),
    number!(
        "coast.tint_strength",
        "Coast tint strength",
        "Coast",
        0.65,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_COAST_STRENGTH"
    ),
    number!(
        "border.breathe.rate",
        "Ability border pulse speed",
        "Borders",
        3.0,
        0.0,
        20.0,
        0.05,
        "rad/s",
        "MAP_BORDER_BREATHE_RATE"
    ),
    number!(
        "border.breathe.amount",
        "Ability border pulse width",
        "Borders",
        0.15,
        0.0,
        0.5,
        0.005,
        "cells",
        "MAP_BORDER_BREATHE_AMOUNT"
    ),
    number!(
        "border.conquest.width",
        "Conquest border expansion",
        "Conquest",
        0.2,
        0.0,
        1.0,
        0.01,
        "cells",
        "MAP_BORDER_CONQUEST_WIDTH"
    ),
    number!(
        "border.conquest.color_gain",
        "Conquest border color gain",
        "Conquest",
        1.35,
        0.0,
        3.0,
        0.01,
        "×",
        "MAP_BORDER_CONQUEST_COLOR_GAIN"
    ),
    number!(
        "border.conquest.blend",
        "Conquest border blend",
        "Conquest",
        0.5,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_BORDER_CONQUEST_BLEND"
    ),
    number!(
        "conquest.interior_flash",
        "Interior flash intensity",
        "Conquest",
        0.8,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_CONQUEST_INTERIOR_FLASH"
    ),
    linear_color!(
        "conquest.flash_color",
        "Conquest flash color",
        "Conquest",
        [1.0, 1.0, 1.0],
        "MAP_CONQUEST_FLASH_COLOR"
    ),
    linear_color!(
        "conquest.mountain_color",
        "Mountain conquest flash (Hannibal)",
        "Conquest",
        [0.737, 0.376, 0.019],
        "MAP_CONQUEST_MOUNTAIN_COLOR"
    ),
    flag!(
        "vfx.attack_flash",
        "Attack flash",
        "Borders",
        1.0,
        "MAP_ATTACK_FLASH_ENABLED"
    ),
    number!(
        "attack.flash.duration",
        "Attack flash duration",
        "Borders",
        1.0,
        0.0,
        10.0,
        0.05,
        "s",
        "MAP_ATTACK_FLASH_DURATION"
    ),
    number!(
        "attack.flash.base",
        "Attack flash base",
        "Borders",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "MAP_ATTACK_FLASH_BASE"
    ),
    number!(
        "attack.flash.per_attacker",
        "Added per attacker",
        "Borders",
        0.2,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_ATTACK_FLASH_PER_ATTACKER"
    ),
    number!(
        "attack.flash.max",
        "Attack flash maximum",
        "Borders",
        1.5,
        0.0,
        8.0,
        0.01,
        "×",
        "MAP_ATTACK_FLASH_MAX"
    ),
    number!(
        "border.contested.rate",
        "Contested shimmer speed",
        "Borders",
        2.5,
        0.0,
        20.0,
        0.05,
        "rad/s",
        "MAP_BORDER_CONTESTED_RATE"
    ),
    number!(
        "border.contested.strength",
        "Contested shimmer strength",
        "Borders",
        0.22,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_BORDER_CONTESTED_STRENGTH"
    ),
    number!(
        "border.contested.brightness",
        "Contested shimmer brightness",
        "Borders",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "MAP_BORDER_CONTESTED_BRIGHTNESS"
    ),
    number!(
        "border.attack_flash.blend",
        "Attack flash blend",
        "Borders",
        0.85,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_BORDER_ATTACK_BLEND"
    ),
    linear_color!(
        "border.attack_flash.color",
        "Attack flash color",
        "Borders",
        [1.0, 0.15, 0.1],
        "MAP_BORDER_ATTACK_COLOR"
    ),
    linear_color!(
        "border.tutorial.color",
        "Tutorial target color",
        "Tutorial highlight",
        [1.0, 0.72, 0.2],
        "MAP_BORDER_TUTORIAL_COLOR"
    ),
    number!(
        "border.tutorial.pulse_base",
        "Tutorial border base",
        "Tutorial highlight",
        0.52,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_BORDER_TUTORIAL_BASE"
    ),
    number!(
        "border.tutorial.pulse_amount",
        "Tutorial border pulse",
        "Tutorial highlight",
        0.14,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_BORDER_TUTORIAL_AMOUNT"
    ),
    number!(
        "border.tutorial.pulse_rate",
        "Tutorial border speed",
        "Tutorial highlight",
        3.0,
        0.0,
        20.0,
        0.05,
        "rad/s",
        "MAP_BORDER_TUTORIAL_RATE"
    ),
    number!(
        "border.tutorial.glow",
        "Tutorial border glow",
        "Tutorial highlight",
        1.0,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_BORDER_TUTORIAL_GLOW"
    ),
    number!(
        "territory.heartbeat.base",
        "Ability territory pulse base",
        "Territories",
        0.75,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_HEARTBEAT_BASE"
    ),
    number!(
        "territory.heartbeat.amount",
        "Ability territory pulse strength",
        "Territories",
        0.2,
        0.0,
        1.0,
        0.005,
        "×",
        "MAP_HEARTBEAT_AMOUNT"
    ),
    number!(
        "territory.heartbeat.rate",
        "Ability territory pulse speed",
        "Territories",
        1.8,
        0.0,
        20.0,
        0.05,
        "rad/s",
        "MAP_HEARTBEAT_RATE"
    ),
    number!(
        "territory.heartbeat.phase",
        "Ability pulse phase by player",
        "Territories",
        2.3,
        0.0,
        20.0,
        0.05,
        "rad/player",
        "MAP_HEARTBEAT_PHASE"
    ),
    // Effects that are evaluated in the same map fragment shader.
    linear_color!(
        "dialog.color",
        "Dialog highlight color",
        "Dialog highlight",
        [1.0, 0.78, 0.22],
        "MAP_DIALOG_COLOR"
    ),
    number!(
        "dialog.interior.base",
        "Interior tint base",
        "Dialog highlight",
        0.05,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_DIALOG_INTERIOR_BASE"
    ),
    number!(
        "dialog.interior.shimmer",
        "Interior shimmer",
        "Dialog highlight",
        0.05,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_DIALOG_INTERIOR_SHIMMER"
    ),
    number!(
        "dialog.interior.intro",
        "Interior opening flash",
        "Dialog highlight",
        0.12,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_DIALOG_INTERIOR_INTRO"
    ),
    number!(
        "dialog.interior.max",
        "Interior tint limit",
        "Dialog highlight",
        0.35,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_DIALOG_INTERIOR_MAX"
    ),
    number!(
        "dialog.interior.spatial_rate",
        "Interior pattern scale",
        "Dialog highlight",
        1.8,
        0.0,
        20.0,
        0.05,
        "",
        "MAP_DIALOG_INTERIOR_SPATIAL"
    ),
    number!(
        "dialog.interior.time_rate",
        "Interior shimmer speed",
        "Dialog highlight",
        2.6,
        0.0,
        20.0,
        0.05,
        "rad/s",
        "MAP_DIALOG_INTERIOR_RATE"
    ),
    number!(
        "dialog.border.base_width",
        "Extra border width",
        "Dialog highlight",
        0.14,
        0.0,
        1.0,
        0.01,
        "cells",
        "MAP_DIALOG_BORDER_BASE"
    ),
    number!(
        "dialog.border.pulse_width",
        "Pulsing border width",
        "Dialog highlight",
        0.08,
        0.0,
        1.0,
        0.01,
        "cells",
        "MAP_DIALOG_BORDER_PULSE_WIDTH"
    ),
    number!(
        "dialog.border.pulse_rate",
        "Border breathing speed",
        "Dialog highlight",
        2.4,
        0.0,
        20.0,
        0.05,
        "rad/s",
        "MAP_DIALOG_BORDER_PULSE_RATE"
    ),
    number!(
        "dialog.border.blend",
        "Border glow blend",
        "Dialog highlight",
        0.95,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_DIALOG_BORDER_BLEND"
    ),
    number!(
        "dialog.intro.duration",
        "Opening fade duration",
        "Dialog highlight",
        1.1,
        0.05,
        10.0,
        0.05,
        "s",
        "MAP_DIALOG_INTRO_DURATION"
    ),
    number!(
        "dialog.streak.spatial_rate",
        "Streak spacing",
        "Dialog highlight",
        2.4,
        0.0,
        20.0,
        0.05,
        "",
        "MAP_DIALOG_STREAK_SPATIAL"
    ),
    number!(
        "dialog.streak.time_rate",
        "Streak speed",
        "Dialog highlight",
        3.2,
        0.0,
        20.0,
        0.05,
        "rad/s",
        "MAP_DIALOG_STREAK_RATE"
    ),
    number!(
        "dialog.streak.low",
        "Streak threshold",
        "Dialog highlight",
        0.45,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_DIALOG_STREAK_LOW"
    ),
    number!(
        "dialog.streak.high",
        "Streak softness",
        "Dialog highlight",
        0.95,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_DIALOG_STREAK_HIGH"
    ),
    number!(
        "dialog.glint.rate",
        "Glint speed",
        "Dialog highlight",
        1.6,
        0.0,
        20.0,
        0.05,
        "rad/s",
        "MAP_DIALOG_GLINT_RATE"
    ),
    number!(
        "dialog.glint.rise.start",
        "Glint fade in",
        "Dialog highlight",
        0.80,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_DIALOG_GLINT_RISE"
    ),
    number!(
        "dialog.glint.rise.end",
        "Glint peak",
        "Dialog highlight",
        0.90,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_DIALOG_GLINT_PEAK"
    ),
    number!(
        "dialog.glint.fall.start",
        "Glint fade out",
        "Dialog highlight",
        0.95,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_DIALOG_GLINT_FALL"
    ),
    number!(
        "dialog.glint.fall.end",
        "Glint end",
        "Dialog highlight",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "MAP_DIALOG_GLINT_END"
    ),
    number!(
        "dialog.glow.breathe_rate",
        "Border breathing speed",
        "Dialog highlight",
        2.2,
        0.0,
        20.0,
        0.05,
        "rad/s",
        "MAP_DIALOG_GLOW_BREATHE_RATE"
    ),
    number!(
        "dialog.glint.strength",
        "Glint brightness",
        "Dialog highlight",
        0.5,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_DIALOG_GLINT_STRENGTH"
    ),
    number!(
        "dialog.glow.base",
        "Border glow base",
        "Dialog highlight",
        0.55,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_DIALOG_GLOW_BASE"
    ),
    number!(
        "dialog.glow.breathe",
        "Border glow breathing",
        "Dialog highlight",
        0.25,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_DIALOG_GLOW_BREATHE"
    ),
    number!(
        "dialog.glow.streak",
        "Border streak brightness",
        "Dialog highlight",
        0.65,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_DIALOG_GLOW_STREAK"
    ),
    number!(
        "dialog.glow.intro",
        "Border intro brightness",
        "Dialog highlight",
        0.90,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_DIALOG_GLOW_INTRO"
    ),
    flag!(
        "vfx.alliance_celebration",
        "Alliance celebration",
        "Alliance celebration",
        1.0,
        "MAP_ALLIANCE_ENABLED"
    ),
    number!(
        "alliance.duration",
        "Celebration duration",
        "Alliance celebration",
        2.15,
        0.0,
        10.0,
        0.05,
        "s",
        "MAP_ALLIANCE_DURATION"
    ),
    linear_color!(
        "alliance.accent",
        "Covenant accent",
        "Alliance celebration",
        [0.04, 0.68, 0.58],
        "MAP_ALLIANCE_ACCENT_COLOR"
    ),
    linear_color!(
        "alliance.core",
        "Covenant gold",
        "Alliance celebration",
        [1.0, 0.78, 0.24],
        "MAP_ALLIANCE_CORE_COLOR"
    ),
    number!(
        "alliance.intensity",
        "Effect intensity",
        "Alliance celebration",
        1.0,
        0.0,
        2.0,
        0.05,
        "×",
        "MAP_ALLIANCE_INTENSITY"
    ),
    number!(
        "alliance.wave.width",
        "Wave width",
        "Alliance celebration",
        1.0,
        0.2,
        3.0,
        0.05,
        "×",
        "MAP_ALLIANCE_WAVE_WIDTH"
    ),
    number!(
        "alliance.hex.strength",
        "Hex filigree",
        "Alliance celebration",
        0.75,
        0.0,
        2.0,
        0.05,
        "×",
        "MAP_ALLIANCE_HEX_STRENGTH"
    ),
    number!(
        "alliance.crest.strength",
        "Heartland crest",
        "Alliance celebration",
        0.95,
        0.0,
        2.0,
        0.05,
        "×",
        "MAP_ALLIANCE_CREST_STRENGTH"
    ),
    number!(
        "alliance.border.strength",
        "Border ribbon",
        "Alliance celebration",
        1.0,
        0.0,
        2.0,
        0.05,
        "×",
        "MAP_ALLIANCE_BORDER_STRENGTH"
    ),
    // Expansion, frontline combat haze, and attacks use independent visual controls.
    // Nuclear fallout color, spread, pulse and blast lighting.
    // Lighting, screen atmosphere, and build placement.
    vector!(
        "lighting.direction",
        "Light direction",
        "Lighting",
        [-1.0, -1.0, 1.6],
        -2.0,
        2.0,
        0.01,
        "",
        "MAP_LIGHT_DIRECTION"
    ),
    flag!(
        "lighting.diffuse.enabled",
        "Diffuse lighting",
        "Lighting",
        0.0,
        "MAP_DIFFUSE_ENABLED"
    ),
    number!(
        "lighting.diffuse_floor",
        "Minimum diffuse light",
        "Lighting",
        0.68,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_LIGHT_DIFFUSE_FLOOR"
    ),
    number!(
        "lighting.diffuse_gain",
        "Diffuse light gain",
        "Lighting",
        1.12,
        0.0,
        3.0,
        0.01,
        "×",
        "MAP_LIGHT_DIFFUSE_GAIN"
    ),
    flag!(
        "lighting.specular.enabled",
        "Specular highlights",
        "Lighting",
        0.0,
        "MAP_SPECULAR_ENABLED"
    ),
    number!(
        "lighting.specular.power",
        "Highlight concentration",
        "Lighting",
        96.0,
        1.0,
        256.0,
        1.0,
        "×",
        "MAP_SPECULAR_POWER"
    ),
    number!(
        "lighting.specular.strength",
        "Highlight strength",
        "Lighting",
        0.15,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_SPECULAR_STRENGTH"
    ),
    linear_color!(
        "lighting.specular.color",
        "Highlight color",
        "Lighting",
        [0.15, 0.15, 0.15],
        "MAP_SPECULAR_COLOR"
    ),
    number!(
        "lighting.warm_cycle.speed",
        "Warm cycle speed",
        "Lighting",
        0.08,
        0.0,
        1.0,
        0.001,
        "rad/s",
        "MAP_WARM_SPEED"
    ),
    number!(
        "lighting.warm_cycle.red_base",
        "Warm cycle red base",
        "Lighting",
        1.02,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_WARM_RED_BASE"
    ),
    number!(
        "lighting.warm_cycle.red_gain",
        "Warm cycle red range",
        "Lighting",
        0.03,
        0.0,
        1.0,
        0.005,
        "×",
        "MAP_WARM_RED_GAIN"
    ),
    number!(
        "lighting.warm_cycle.green_base",
        "Warm cycle green base",
        "Lighting",
        1.0,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_WARM_GREEN_BASE"
    ),
    number!(
        "lighting.warm_cycle.green_gain",
        "Warm cycle green range",
        "Lighting",
        0.01,
        0.0,
        1.0,
        0.005,
        "×",
        "MAP_WARM_GREEN_GAIN"
    ),
    number!(
        "lighting.warm_cycle.blue_base",
        "Warm cycle blue base",
        "Lighting",
        1.0,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_WARM_BLUE_BASE"
    ),
    number!(
        "lighting.warm_cycle.blue_gain",
        "Warm cycle blue range",
        "Lighting",
        -0.02,
        -1.0,
        1.0,
        0.005,
        "×",
        "MAP_WARM_BLUE_GAIN"
    ),
    number!(
        "screen.vignette.inner",
        "Vignette inner radius",
        "Screen atmosphere",
        0.45,
        0.0,
        2.0,
        0.01,
        "screen radius",
        "MAP_VIGNETTE_INNER"
    ),
    number!(
        "screen.vignette.outer",
        "Vignette outer radius",
        "Screen atmosphere",
        0.8,
        0.0,
        2.0,
        0.01,
        "screen radius",
        "MAP_VIGNETTE_OUTER"
    ),
    number!(
        "screen.vignette.center_gain",
        "Center brightness",
        "Screen atmosphere",
        1.0,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_VIGNETTE_CENTER_GAIN"
    ),
    number!(
        "screen.vignette.edge_gain",
        "Edge brightness",
        "Screen atmosphere",
        0.82,
        0.0,
        1.0,
        0.01,
        "×",
        "MAP_VIGNETTE_EDGE_GAIN"
    ),
    number!(
        "fog.visibility.gain",
        "Visibility brightness",
        "Fog of war",
        1.0,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_FOG_VISIBILITY_GAIN"
    ),
    number!(
        "fog.visibility.floor",
        "Unseen area brightness",
        "Fog of war",
        0.0,
        0.0,
        1.0,
        0.01,
        "×",
        "MAP_FOG_VISIBILITY_FLOOR"
    ),
    linear_color!(
        "alert.color",
        "Screen alert tint",
        "Screen alerts",
        [1.0, 1.0, 1.0],
        "MAP_ALERT_COLOR"
    ),
    number!(
        "alert.duration",
        "Alert duration",
        "Screen alerts",
        1.0,
        0.0,
        20.0,
        0.05,
        "s",
        "MAP_ALERT_DURATION"
    ),
    linear_rgba!(
        "alert.under_attack.color",
        "Under-attack color",
        "Screen alerts",
        [1.0, 0.05, 0.05, 0.55],
        "MAP_ALERT_UNDER_ATTACK"
    ),
    linear_rgba!(
        "alert.victory.color",
        "Victory color",
        "Screen alerts",
        [0.1, 0.9, 0.25, 0.45],
        "MAP_ALERT_VICTORY"
    ),
    linear_rgba!(
        "alert.defeat.color",
        "Defeat color",
        "Screen alerts",
        [0.25, 0.25, 0.3, 0.5],
        "MAP_ALERT_DEFEAT"
    ),
    linear_rgba!(
        "alert.conquer.color",
        "Conquest color",
        "Screen alerts",
        [0.95, 0.8, 0.0, 0.5],
        "MAP_ALERT_CONQUER"
    ),
    linear_rgba!(
        "alert.alliance.color",
        "Alliance request color",
        "Screen alerts",
        [0.0, 0.8, 0.8, 0.4],
        "MAP_ALERT_ALLIANCE"
    ),
    linear_rgba!(
        "alert.betrayal.color",
        "Betrayal color",
        "Screen alerts",
        [0.6, 0.0, 0.8, 0.65],
        "MAP_ALERT_BETRAYAL"
    ),
    number!(
        "alert.edge_width",
        "Alert edge width",
        "Screen alerts",
        0.08,
        0.0,
        0.5,
        0.001,
        "screen",
        "MAP_ALERT_EDGE_WIDTH"
    ),
    number!(
        "alert.edge_softness",
        "Alert edge softness",
        "Screen alerts",
        0.08,
        0.0,
        0.5,
        0.001,
        "screen",
        "MAP_ALERT_EDGE_SOFTNESS"
    ),
    number!(
        "alert.breathe.rate",
        "Alert pulse speed",
        "Screen alerts",
        4.5,
        0.0,
        20.0,
        0.05,
        "rad/s",
        "MAP_ALERT_BREATHE_RATE"
    ),
    number!(
        "alert.breathe.amount",
        "Alert pulse amount",
        "Screen alerts",
        0.15,
        0.0,
        1.0,
        0.01,
        "×",
        "MAP_ALERT_BREATHE_AMOUNT"
    ),
    number!(
        "alert.breathe.base",
        "Alert pulse base",
        "Screen alerts",
        0.85,
        0.0,
        2.0,
        0.01,
        "×",
        "MAP_ALERT_BREATHE_BASE"
    ),
    // Text, emoji, image, and shape effects. Instance colors remain the data source;
    // these controls multiply them so identity and semantic colors stay intact.
    number!(
        "text.sdf.fill_gain",
        "Glyph fill gain",
        "Text",
        1.0,
        0.0,
        3.0,
        0.01,
        "×",
        "TEXT_SDF_FILL_GAIN"
    ),
    number!(
        "text.sdf.outline_gain",
        "Glyph outline gain",
        "Text",
        1.0,
        0.0,
        3.0,
        0.01,
        "×",
        "TEXT_SDF_OUTLINE_GAIN"
    ),
    number!(
        "text.shadow.gain",
        "Glyph shadow gain",
        "Text",
        1.0,
        0.0,
        3.0,
        0.01,
        "×",
        "TEXT_SHADOW_GAIN"
    ),
    number!(
        "text.shadow.offset_scale",
        "Glyph shadow offset scale",
        "Text",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "TEXT_SHADOW_OFFSET_SCALE"
    ),
    number!(
        "text.shadow.softness_scale",
        "Glyph shadow softness scale",
        "Text",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "TEXT_SHADOW_SOFTNESS_SCALE"
    ),
    linear_color!(
        "text.fill.tint",
        "Text tint",
        "Text",
        [1.0, 1.0, 1.0],
        "TEXT_FILL_TINT"
    ),
    linear_color!(
        "text.outline.color",
        "Outline color",
        "Text",
        [0.015, 0.018, 0.028],
        "TEXT_OUTLINE_COLOR"
    ),
    linear_color!(
        "text.outline.tint",
        "Text outline tint",
        "Text",
        [1.0, 1.0, 1.0],
        "TEXT_OUTLINE_TINT"
    ),
    number!(
        "text.opacity",
        "Text opacity",
        "Text",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "TEXT_OPACITY"
    ),
    legacy_bool!(
        "vfx_feedback_cards",
        "Floating text backpanels",
        "World feedback",
        false
    ),
    legacy_number!(
        "feedback_text_scale",
        "Floating text size",
        "World feedback",
        0.86,
        0.4,
        2.0,
        0.02,
        "×"
    ),
    legacy_number!(
        "feedback_streak_scale",
        "Streak size boost",
        "World feedback",
        1.0,
        0.5,
        2.0,
        0.02,
        "×"
    ),
    legacy_number!(
        "feedback_outline_boost",
        "Floating outline scale",
        "World feedback",
        1.0,
        0.0,
        3.0,
        0.05,
        "×"
    ),
    legacy_number!(
        "feedback_shadow_boost",
        "Floating shadow scale",
        "World feedback",
        1.15,
        0.0,
        3.0,
        0.05,
        "×"
    ),
    flag!(
        "text.gradient.enabled",
        "Text gradients",
        "Text gradients",
        1.0,
        "TEXT_GRADIENT_ENABLED"
    ),
    flag!(
        "text.gradient.apply_all",
        "Apply gradient to all text",
        "Text gradients",
        0.0,
        "TEXT_GRADIENT_APPLY_ALL"
    ),
    number!(
        "text.gradient.angle",
        "Gradient angle",
        "Text gradients",
        168.0,
        0.0,
        360.0,
        1.0,
        "°",
        "TEXT_GRADIENT_ANGLE"
    ),
    number!(
        "text.gradient.mid_bias",
        "Mid-stop balance",
        "Text gradients",
        0.48,
        0.15,
        0.85,
        0.02,
        "",
        "TEXT_GRADIENT_MID_BIAS"
    ),
    number!(
        "text.gradient.highlight",
        "Top highlight boost",
        "Text gradients",
        0.55,
        0.0,
        1.5,
        0.02,
        "×",
        "TEXT_GRADIENT_HIGHLIGHT"
    ),
    number!(
        "text.gradient.sheen",
        "Animated sheen",
        "Text gradients",
        0.42,
        0.0,
        1.5,
        0.02,
        "×",
        "TEXT_GRADIENT_SHEEN"
    ),
    number!(
        "text.gradient.sheen_speed",
        "Sheen speed",
        "Text gradients",
        0.72,
        0.0,
        3.0,
        0.02,
        "Hz",
        "TEXT_GRADIENT_SHEEN_SPEED"
    ),
    linear_color!(
        "text.grad.gold_top",
        "Capture / Gold top",
        "Text gradients",
        [1.0, 0.905, 0.624],
        "TEXT_GRAD_GOLD_TOP"
    ),
    linear_color!(
        "text.grad.gold_mid",
        "Capture / Gold mid",
        "Text gradients",
        [1.0, 0.352, 0.007],
        "TEXT_GRAD_GOLD_MID"
    ),
    linear_color!(
        "text.grad.gold_bot",
        "Capture / Gold bottom",
        "Text gradients",
        [0.604, 0.046, 0.0],
        "TEXT_GRAD_GOLD_BOT"
    ),
    linear_color!(
        "text.grad.streak_top",
        "Streak top",
        "Text gradients",
        [1.0, 0.815, 0.708],
        "TEXT_GRAD_STREAK_TOP"
    ),
    linear_color!(
        "text.grad.streak_mid",
        "Streak mid",
        "Text gradients",
        [1.0, 0.095, 0.016],
        "TEXT_GRAD_STREAK_MID"
    ),
    linear_color!(
        "text.grad.streak_bot",
        "Streak bottom",
        "Text gradients",
        [0.578, 0.004, 0.065],
        "TEXT_GRAD_STREAK_BOT"
    ),
    linear_color!(
        "text.grad.order_top",
        "Troop order top",
        "Text gradients",
        [1.0, 1.0, 1.0],
        "TEXT_GRAD_ORDER_TOP"
    ),
    linear_color!(
        "text.grad.order_mid",
        "Troop order mid",
        "Text gradients",
        [0.799, 0.855, 1.0],
        "TEXT_GRAD_ORDER_MID"
    ),
    linear_color!(
        "text.grad.order_bot",
        "Troop order bottom",
        "Text gradients",
        [0.305, 0.418, 0.578],
        "TEXT_GRAD_ORDER_BOT"
    ),
    linear_color!(
        "text.grad.advance_top",
        "Advance top",
        "Text gradients",
        [0.807, 0.973, 1.0],
        "TEXT_GRAD_ADVANCE_TOP"
    ),
    linear_color!(
        "text.grad.advance_mid",
        "Advance mid",
        "Text gradients",
        [0.010, 0.578, 1.0],
        "TEXT_GRAD_ADVANCE_MID"
    ),
    linear_color!(
        "text.grad.advance_bot",
        "Advance bottom",
        "Text gradients",
        [0.008, 0.084, 0.687],
        "TEXT_GRAD_ADVANCE_BOT"
    ),
    number!(
        "emoji.size_scale",
        "Emoji size",
        "Emoji",
        1.0,
        0.25,
        3.0,
        0.01,
        "×",
        "TEXT_EMOJI_SIZE"
    ),
    linear_color!(
        "emoji.outline_tint",
        "Emoji outline tint",
        "Emoji",
        [1.0, 1.0, 1.0],
        "TEXT_EMOJI_OUTLINE_TINT"
    ),
    number!(
        "emoji.outline_scale",
        "Emoji outline size",
        "Emoji",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "TEXT_EMOJI_OUTLINE_SCALE"
    ),
    number!(
        "emoji.shadow_scale",
        "Emoji shadow offset",
        "Emoji",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "TEXT_EMOJI_SHADOW_SCALE"
    ),
    number!(
        "emoji.minimum_outline",
        "Emoji minimum outline ratio",
        "Emoji",
        0.4,
        0.0,
        1.0,
        0.01,
        "×",
        "TEXT_EMOJI_MIN_OUTLINE"
    ),
    linear_color!(
        "emoji.tint",
        "Emoji tint",
        "Emoji",
        [1.0, 1.0, 1.0],
        "TEXT_EMOJI_TINT"
    ),
    number!(
        "emoji.opacity",
        "Emoji opacity",
        "Emoji",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "TEXT_EMOJI_OPACITY"
    ),
    linear_color!(
        "avatar.tint",
        "Avatar tint",
        "Avatars",
        [1.0, 1.0, 1.0],
        "TEXT_AVATAR_TINT"
    ),
    number!(
        "avatar.size_scale",
        "Avatar size",
        "Avatars",
        1.0,
        0.25,
        4.0,
        0.01,
        "×",
        "TEXT_AVATAR_SIZE"
    ),
    number!(
        "avatar.opacity",
        "Avatar opacity",
        "Avatars",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "TEXT_AVATAR_OPACITY"
    ),
    linear_color!(
        "building_icon.tint",
        "Building icon tint",
        "Icons",
        [1.0, 1.0, 1.0],
        "TEXT_BUILDING_TINT"
    ),
    number!(
        "building_icon.size_scale",
        "Building icon size",
        "Icons",
        1.0,
        0.25,
        4.0,
        0.01,
        "×",
        "TEXT_BUILDING_SIZE"
    ),
    number!(
        "building_icon.opacity",
        "Building icon opacity",
        "Icons",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "TEXT_BUILDING_OPACITY"
    ),
    linear_color!(
        "status_icon.tint",
        "Status icon tint",
        "Icons",
        [1.0, 1.0, 1.0],
        "TEXT_STATUS_TINT"
    ),
    number!(
        "status_icon.size_scale",
        "Status icon size",
        "Icons",
        1.0,
        0.25,
        4.0,
        0.01,
        "×",
        "TEXT_STATUS_SIZE"
    ),
    number!(
        "status_icon.opacity",
        "Status icon opacity",
        "Icons",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "TEXT_STATUS_OPACITY"
    ),
    number!(
        "shape.antialias_scale",
        "Shape edge smoothing",
        "Drawn shapes",
        1.0,
        0.1,
        4.0,
        0.01,
        "×",
        "TEXT_SHAPE_AA"
    ),
    number!(
        "shape.fill.opacity",
        "Shape fill opacity",
        "Drawn shapes",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "TEXT_SHAPE_FILL_OPACITY"
    ),
    number!(
        "shape.stroke.scale",
        "Shape stroke width",
        "Drawn shapes",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "TEXT_SHAPE_STROKE"
    ),
    linear_color!(
        "shape.fill.tint",
        "Shape fill tint",
        "Drawn shapes",
        [1.0, 1.0, 1.0],
        "TEXT_SHAPE_FILL_TINT"
    ),
    linear_color!(
        "shape.stroke.tint",
        "Shape stroke tint",
        "Drawn shapes",
        [1.0, 1.0, 1.0],
        "TEXT_SHAPE_STROKE_TINT"
    ),
    number!(
        "shape.disc.scale",
        "Disc size",
        "Drawn shapes",
        1.0,
        0.25,
        3.0,
        0.01,
        "×",
        "TEXT_DISC_SCALE"
    ),
    number!(
        "shape.ring.width",
        "Ring width",
        "Drawn shapes",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "TEXT_RING_WIDTH"
    ),
    number!(
        "shape.arc.width",
        "Arc width",
        "Drawn shapes",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "TEXT_ARC_WIDTH"
    ),
    number!(
        "shape.arc.progress_aa",
        "Arc progress smoothing",
        "Drawn shapes",
        1.0,
        0.1,
        4.0,
        0.01,
        "×",
        "TEXT_ARC_PROGRESS_AA"
    ),
    number!(
        "shape.rect.opacity",
        "Rectangle opacity",
        "Drawn shapes",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "TEXT_RECT_OPACITY"
    ),
    number!(
        "shape.rounded_rect.radius_scale",
        "Rounded rectangle corners",
        "Drawn shapes",
        1.0,
        0.0,
        2.0,
        0.01,
        "×",
        "TEXT_ROUNDED_RADIUS"
    ),
    number!(
        "shape.rounded_rect.stroke",
        "Rounded rectangle stroke",
        "Drawn shapes",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "TEXT_ROUNDED_STROKE"
    ),
    number!(
        "shape.triangle.opacity",
        "Triangle opacity",
        "Drawn shapes",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "TEXT_TRIANGLE_OPACITY"
    ),
    number!(
        "shape.cross.width",
        "Cross width",
        "Drawn shapes",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "TEXT_CROSS_WIDTH"
    ),
    // Mover sprite and trail presentation. World data and movement remain untouched.
    number!(
        "mover.sprite.scale",
        "All mover sizes",
        "Movers",
        1.0,
        0.25,
        3.0,
        0.01,
        "×",
        "MOVER_SPRITE_SCALE"
    ),
    number!(
        "mover.transport.scale",
        "Transport ship size",
        "Movers",
        1.0,
        0.25,
        3.0,
        0.01,
        "×",
        "MOVER_TRANSPORT_SCALE"
    ),
    number!(
        "mover.trade_ship.scale",
        "Trade ship size",
        "Movers",
        1.0,
        0.25,
        3.0,
        0.01,
        "×",
        "MOVER_TRADE_SCALE"
    ),
    number!(
        "mover.warship.scale",
        "Warship size",
        "Movers",
        1.0,
        0.25,
        3.0,
        0.01,
        "×",
        "MOVER_WARSHIP_SCALE"
    ),
    number!(
        "mover.projectile.scale",
        "Projectile size",
        "Movers",
        1.0,
        0.25,
        3.0,
        0.01,
        "×",
        "MOVER_PROJECTILE_SCALE"
    ),
    number!(
        "mover.nuke.scale",
        "Nuclear projectile size",
        "Movers",
        1.0,
        0.25,
        3.0,
        0.01,
        "×",
        "MOVER_NUKE_SCALE"
    ),
    number!(
        "mover.sam.scale",
        "SAM projectile size",
        "Movers",
        1.0,
        0.25,
        3.0,
        0.01,
        "×",
        "MOVER_SAM_SCALE"
    ),
    number!(
        "mover.transport.minimum_px",
        "Minimum ship size",
        "Movers",
        12.0,
        1.0,
        64.0,
        0.5,
        "screen px",
        "MOVER_TRANSPORT_MIN_PX"
    ),
    number!(
        "mover.trade_ship.minimum_px",
        "Minimum trade ship size",
        "Movers",
        16.0,
        0.0,
        64.0,
        0.5,
        "screen px",
        "MOVER_TRADE_MIN_PX"
    ),
    number!(
        "mover.warship.minimum_px",
        "Minimum warship size",
        "Movers",
        16.0,
        0.0,
        64.0,
        0.5,
        "screen px",
        "MOVER_WARSHIP_MIN_PX"
    ),
    number!(
        "mover.nuke.minimum_px",
        "Minimum nuclear projectile size",
        "Movers",
        16.0,
        0.0,
        64.0,
        0.5,
        "screen px",
        "MOVER_NUKE_MIN_PX"
    ),
    number!(
        "mover.sam.minimum_px",
        "Minimum SAM size",
        "Movers",
        11.0,
        0.0,
        64.0,
        0.5,
        "screen px",
        "MOVER_SAM_MIN_PX"
    ),
    number!(
        "mover.height_scale",
        "Projectile height scaling",
        "Movers",
        0.5,
        0.0,
        3.0,
        0.01,
        "×",
        "MOVER_HEIGHT_SCALE"
    ),
    number!(
        "mover.height_limit",
        "Projectile height size limit",
        "Movers",
        2.0,
        1.0,
        5.0,
        0.01,
        "×",
        "MOVER_HEIGHT_LIMIT"
    ),
    number!(
        "mover.rotation_scale",
        "Sprite rotation",
        "Movers",
        1.0,
        0.0,
        2.0,
        0.01,
        "×",
        "MOVER_ROTATION_SCALE"
    ),
    linear_color!(
        "mover.sprite.tint",
        "Mover sprite tint",
        "Movers",
        [1.0, 1.0, 1.0],
        "MOVER_SPRITE_TINT"
    ),
    number!(
        "mover.sprite.opacity",
        "Mover opacity",
        "Movers",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "MOVER_SPRITE_OPACITY"
    ),
    number!(
        "mover.trail.length",
        "Trail length",
        "Mover trails",
        1.0,
        0.0,
        1.0,
        0.01,
        "×",
        "MOVER_TRAIL_LENGTH"
    ),
    number!(
        "mover.trail.fade",
        "Trail tail fade",
        "Mover trails",
        1.0,
        0.0,
        2.0,
        0.01,
        "×",
        "MOVER_TRAIL_FADE"
    ),
    number!(
        "mover.trail.width",
        "Trail width",
        "Mover trails",
        1.0,
        0.0,
        4.0,
        0.01,
        "×",
        "MOVER_TRAIL_WIDTH"
    ),
    number!(
        "mover.trail.opacity",
        "Trail opacity",
        "Mover trails",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "MOVER_TRAIL_OPACITY"
    ),
    linear_color!(
        "mover.trail.tint",
        "Trail tint",
        "Mover trails",
        [1.0, 1.0, 1.0],
        "MOVER_TRAIL_TINT"
    ),
    number!(
        "mover.trail.fleet_width",
        "Ship trail width at zoom 1",
        "Mover trails",
        0.4,
        0.0,
        8.0,
        0.01,
        "screen px",
        "MOVER_FLEET_TRAIL_WIDTH"
    ),
    number!(
        "mover.trail.fleet_min",
        "Ship trail minimum width",
        "Mover trails",
        1.0,
        0.0,
        20.0,
        0.1,
        "screen px",
        "MOVER_FLEET_TRAIL_MIN"
    ),
    number!(
        "mover.trail.fleet_max",
        "Ship trail maximum width",
        "Mover trails",
        6.0,
        0.0,
        40.0,
        0.1,
        "screen px",
        "MOVER_FLEET_TRAIL_MAX"
    ),
    number!(
        "mover.trail.projectile_zoom",
        "Projectile trail zoom gain",
        "Mover trails",
        0.5,
        0.0,
        5.0,
        0.01,
        "×",
        "MOVER_PROJECTILE_TRAIL_ZOOM"
    ),
    number!(
        "mover.trail.projectile_base",
        "Projectile trail base width",
        "Mover trails",
        2.0,
        0.0,
        20.0,
        0.1,
        "screen px",
        "MOVER_PROJECTILE_TRAIL_BASE"
    ),
    number!(
        "mover.trail.projectile_min",
        "Projectile trail minimum",
        "Mover trails",
        3.0,
        0.0,
        20.0,
        0.1,
        "screen px",
        "MOVER_PROJECTILE_TRAIL_MIN"
    ),
    number!(
        "mover.trail.projectile_max",
        "Projectile trail maximum",
        "Mover trails",
        10.0,
        0.0,
        40.0,
        0.1,
        "screen px",
        "MOVER_PROJECTILE_TRAIL_MAX"
    ),
    number!(
        "mover.trail.reentry",
        "Reentry shock diamonds & glow",
        "Mover trails",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "MOVER_TRAIL_REENTRY"
    ),
    number!(
        "mover.nuke.glow",
        "Nuclear warhead reentry glow",
        "Mover trails",
        1.0,
        0.0,
        1.0,
        0.01,
        "",
        "MOVER_NUKE_GLOW"
    ),
    number!(
        "mover.nuke.arc_height",
        "Nuclear arc height",
        "Mover trails",
        50.0,
        0.0,
        200.0,
        0.5,
        "cells",
        "MOVER_NUKE_ARC_HEIGHT"
    ),
    number!(
        "mover.nuke.arc_peak",
        "Nuclear arc sprite lift",
        "Mover trails",
        4.0,
        0.0,
        30.0,
        0.1,
        "cells",
        "MOVER_NUKE_ARC_PEAK"
    ),
    number!(
        "mover.nuke.arc_samples",
        "Nuclear arc smoothness",
        "Mover trails",
        128.0,
        8.0,
        512.0,
        1.0,
        "segments",
        "MOVER_NUKE_ARC_SAMPLES"
    ),
    number!(
        "mover.viewport_margin",
        "Mover draw margin",
        "Movers",
        64.0,
        0.0,
        512.0,
        1.0,
        "screen px",
        "MOVER_VIEWPORT_MARGIN"
    ),
];

fn param_index()
-> &'static std::collections::HashMap<&'static str, (&'static ParamDef, Option<usize>)> {
    static INDEX: std::sync::OnceLock<
        std::collections::HashMap<&'static str, (&'static ParamDef, Option<usize>)>,
    > = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        let mut map = std::collections::HashMap::with_capacity(PARAMS.len());
        let mut slot = 0usize;
        for param in PARAMS {
            let assigned_slot = if param.shader_token.is_some() {
                let s = slot;
                slot += 1;
                Some(s)
            } else {
                None
            };
            map.insert(param.id, (param, assigned_slot));
        }
        map
    })
}

pub fn definition(id: &str) -> Option<&'static ParamDef> {
    param_index().get(id).map(|&(param, _)| param)
}

/// Dev Tools tabs in display order. Every `PARAMS` section belongs to exactly one group.
pub const SECTION_GROUPS: &[(&str, &[&str])] = &[
    (
        "World",
        &[
            "Terrain",
            "Ocean water",
            "Inland water",
            "Coast",
            "Map",
            "Relief lighting",
            "Lighting",
            "Fog of war",
            "Screen atmosphere",
            "Railways",
        ],
    ),
    ("Textures", &["Texture preview", "Material assignment", "Texture detail"]),
    (
        "Territory",
        &[
            "Territories",
            "Borders",
            "Skin patterns",
            "Tutorial highlight",
        ],
    ),
    ("Combat", &["Conquest"]),
    ("Zoom LOD", &["Zoom LOD"]),
    (
        "Effects",
        &["Alliance celebration", "Screen alerts", "Dialog highlight"],
    ),
    ("Units", &["Movers", "Mover trails", "Placement grid"]),
    (
        "Text & Icons",
        &[
            "World feedback",
            "Text gradients",
            "Text",
            "World text",
            "Emoji",
            "Avatars",
            "Icons",
            "Drawn shapes",
        ],
    ),
];

/// Section that owns each effect preview, as `DevVfxPreview` target ids.
pub const SECTION_PREVIEWS: &[(&str, u8)] = &[
    ("Borders", 1),
    ("Conquest", 2),
    ("Alliance celebration", 3),
    ("Dialog highlight", 7),
    ("Screen alerts", 8),
];

/// One-tap switches for isolating frame cost. "On" restores each id's default;
/// "off" zeroes it (a bool goes false, a width goes to 0).
pub const PERF_SWITCHES: &[(&str, &[&str])] = &[
    (
        "Content",
        &[
            "vfx_movers",
            "vfx_mover_trails",
            "vfx_nameplate_names",
            "vfx_nameplate_troops",
            "vfx_bot_avatars",
            "vfx_world_buildings",
            "vfx_attack_badges",
            "vfx_click_markers",
            "vfx_railways",
            "vfx_trains",
        ],
    ),
    (
        "Effects",
        &[
            "vfx_conquer",
            "vfx_blasts",
            "vfx_weapon_era",
            "vfx_border_breathe",
            "vfx_energy_flow",
            "vfx_heartbeat",
            "vfx_ambient_grade",
            "vfx_screen_vignette",
            "vfx_holo_grid",
            "vfx_dialog_border",
            "vfx_tutorial_highlight",
            "vfx.alerts",
            "vfx.attack_flash",
            "vfx.alliance_celebration",
            "territory.skin.stripe.enabled",
            "territory.skin.grid.enabled",
            "territory.skin.diamond.enabled",
            "territory.skin.wave.enabled",
            "territory.skin.hex.enabled",
            "territory.skin.shield.enabled",
            "territory.skin.banner.enabled",
            "territory.skin.scale.enabled",
        ],
    ),
    ("Shore", &["water.shore_band_width"]),
    (
        "Lighting",
        &[
            "relief.light.amount",
            "lighting.relief.enabled",
            "lighting.diffuse.enabled",
            "lighting.specular.enabled",
            "fog_of_war",
        ],
    ),
];

pub fn shader_slot(id: &str) -> Option<usize> {
    param_index().get(id).and_then(|&(_, slot)| slot)
}

/// Live value of a numeric control, or its catalog default when the id has no slot.
pub fn number_value(values: &[[f32; 4]; PARAM_CAPACITY], id: &str) -> f32 {
    param_index()
        .get(id)
        .map(|&(param, slot)| slot.map_or(param.default[0], |s| values[s][0]))
        .unwrap_or(0.0)
}

pub fn shader_defaults() -> [[f32; 4]; PARAM_CAPACITY] {
    let mut values = [[0.0; 4]; PARAM_CAPACITY];
    let mut slot = 0;
    for param in PARAMS.iter().filter(|param| param.shader_token.is_some()) {
        values[slot] = param.default;
        slot += 1;
    }
    values
}

/// Resolve WGSL slot markers from the parameter catalog before shader compilation.
pub fn prepare_shader(shader_prefix: &str, source: &str) -> String {
    let mut prepared = source.replace(
        "__RELIEF_LIGHTING_FUNCTIONS__",
        include_str!("shaders/relief_lighting.wgsl"),
    );
    let mut slot = 0;
    for param in PARAMS.iter().filter(|param| param.shader_token.is_some()) {
        if param
            .shader_token
            .is_some_and(|token| token.starts_with(shader_prefix) || token.starts_with("RELIEF_"))
        {
            let token = format!("__{}__", param.shader_token.unwrap());
            prepared = prepared.replace(&token, &slot.to_string());
        }
        slot += 1;
    }
    prepared
}
