// ── PERFORMANCE POLICY (read before adding any effect) ───────────────────────
// This is one full-screen fragment shader: every line below runs for EVERY
// pixel, every frame, on the oldest phones we support. Rules:
//  1. Nothing per-pixel that does not depend on that pixel's own data. Never
//     walk "slots" per pixel unless the CPU says how many are in use.
//  2. Any loop longer than 4 iterations takes its bound from a CPU-supplied
//     `globals.*_count` (0 when idle). Never iterate empty slots.
//  3. An effect's on/off flag must cut BEFORE the work (outside the loop),
//     never inside it: a flag checked inside a loop saves nothing.
//  4. The CPU sends no data for effects that are off or inactive (count = 0).
//  5. A new effect ships only after measuring on the old phone with the
//     Dev Tools "Effects" switch. Effects nobody notices get deleted.
// The test `map_shader_loops_follow_perf_policy` in shader_params.rs enforces 2.

struct Globals {
    camera_pos: vec2<f32>,
    zoom: f32,
    time: f32,
    screen_size: vec2<f32>,
    map_size: vec2<f32>,
    border_thickness: f32,
    border_darkness: f32,
    shore_thickness: f32,
    shore_darkness: f32,
    alliance_celebration_slots: array<vec4<f32>, 4>,
    alliance_celebration_radii: vec4<f32>,
    effect_shockwave: f32,
    effect_breathe: f32,
    effect_energy_flow: f32,
    my_player_id: f32,
    // Device pixel ratio while placing a building, 0 otherwise.
    placement_scale: f32,
    territory_opacity: f32,
    blend_mode: f32,
    effect_heartbeat: f32,
    alliance_count: f32,
    // Monotonic 64 Hz tick (15 bits) and conquest flash length, for GPU-side decay.
    flash_now_tick: f32,
    effect_golden_hour: f32,
    effect_holo_grid: f32,
    attack_flash_target: f32,
    attack_flash_t: f32,
    alert_intensity: f32,
    fog_of_war: f32,
    tutorial_target_player: f32,
    flash_duration_ticks: f32,
    // Now in conquest-ramp units (256 per sim tick) modulo 2^16.
    capture_now: f32,
    relief_water_time: f32,
    alert_color: vec4<f32>,
    // Entity requesting terms in the open tutorial dialog [player_id, age_secs], then the
    // territory the player is pointing at [player_id, age_secs] (0 = none).
    dialog_border: vec4<f32>,
    // Active traitors' player ids, up to four: [id, id, id, id] (0 = empty).
    betrayal_owners: vec4<f32>,
    // Deployment: local team's spawn zone in tiles [x, y, w, h] (w = 0: off).
    deploy_zone: vec4<f32>,
    // Deploy zone tint: sRGB team color and seconds for its motion (0 = still).
    deploy_zone_color: vec4<f32>,
    deploy_reveal: vec4<f32>,
    // Attack fire: [start ticks ago, end ticks ago (< 0 while open), 1 + seed, heat]; z = 0 off.
    attack_burn: vec4<f32>,
    effect_vignette: f32,
    preview_effect: f32,
    preview_phase: f32,
    preview_time: f32,
    shader_params: array<vec4<f32>, 512>,
}

struct PlayerColors {
    colors: array<vec4<u32>, 1024>,
}

struct PlayerSkinStyles {
    styles: array<vec4<f32>, 256>,
}

var<uniform> globals: Globals;
var<uniform> player_colors: PlayerColors;
var<uniform> player_skin_styles: PlayerSkinStyles;
var terrain_texture: texture_2d<f32>;
var material_height_texture: texture_2d<f32>;
var surface_grass: texture_2d<f32>;
var surface_earth: texture_2d<f32>;
var surface_rock: texture_2d<f32>;
var surface_forest_floor: texture_2d<f32>;
var surface_sampler: sampler;
var owner_texture: texture_2d<u32>;
var skin_texture: texture_2d<f32>;
var terrain_art_texture: texture_2d<f32>;
var terrain_tile_0_texture: texture_2d<f32>;
var terrain_tile_1_texture: texture_2d<f32>;
var terrain_tile_2_texture: texture_2d<f32>;
var terrain_tile_3_texture: texture_2d<f32>;
var skin_sampler: sampler;
// Per-tile visual clocks (Rg32Uint). The CPU only records when a flash or a fog
// fade started; the decay is computed here, so no per-frame CPU pass has to touch
// a tile just to darken it. x = flash start tick (bit 31 = ability), y = fog
// hidden tick (0 = visible, 0xFFFFFFFF = dark from the first frame).
var clock_texture: texture_2d<u32>;
// Per-tile conquest ramp (R32Uint): bits 0..15 = owner before the change, 16..31 =
// when it changed in ramp units (256 per sim tick, wrapping). 0 = settled.
var capture_texture: texture_2d<u32>;

__RELIEF_LIGHTING_FUNCTIONS__

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec2<f32>,
    @location(2) relief_light_elevation: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) in_vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;
    let x = f32((in_vertex_index & 1u) << 2u);
    let y = f32((in_vertex_index & 2u) << 1u);
    out.clip_position = vec4<f32>(x - 1.0, 1.0 - y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5, y * 0.5);
    out.world = (out.uv * globals.screen_size - globals.camera_pos) / globals.zoom;
    out.relief_light_elevation = vec2<f32>(1.0, -1.0);
    return out;
}

struct TabletopVertex {
    @location(0) world: vec2<f32>,
    @location(1) board_y: f32,
    @location(2) relief_factors: u32,
};

@vertex
fn vs_tabletop(vertex: TabletopVertex) -> VertexOutput {
    var out: VertexOutput;
    let pixel = globals.camera_pos + vec2<f32>(vertex.world.x, vertex.board_y) * globals.zoom;
    out.uv = pixel / globals.screen_size;
    out.clip_position = vec4<f32>(out.uv.x * 2.0 - 1.0, 1.0 - out.uv.y * 2.0, 0.0, 1.0);
    out.world = vertex.world;
    // Same four channels as the atlas used by ground overlays.
    let packed = vertex.relief_factors;
    let texel = vec3<f32>(f32(packed & 255u), f32((packed >> 8u) & 255u), f32((packed >> 16u) & 255u)) / 255.0;
    let light = relief_lighting(relief_lighting_factors(texel));
    out.relief_light_elevation = vec2<f32>(light, f32(packed >> 24u) / 255.0);
    return out;
}

fn get_cell_owner(hex: vec2<i32>) -> u32 {
    if (hex.x < 0 || hex.y < 0 || hex.x >= i32(globals.map_size.x) || hex.y >= i32(globals.map_size.y)) {
        return 0u;
    }
    return textureLoad(owner_texture, vec2<i32>(hex.x, hex.y), 0).x & 0xFFFFu;
}

fn get_cell_terrain(hex: vec2<i32>) -> u32 {
    if (hex.x < 0 || hex.y < 0 || hex.x >= i32(globals.map_size.x) || hex.y >= i32(globals.map_size.y)) {
        return 0u;
    }
    return u32(textureLoad(terrain_texture, vec2<i32>(hex.x, hex.y), 0).x * 255.0 + 0.5);
}

// ── Per-tile visual clocks ───────────────────────────────────────────────────
// The CPU stores only when a flash or a fog fade started (64 Hz ticks, full u32).
// The decay runs here: one texture load per pixel instead of a per-frame CPU
// pass that repacks and re-uploads every tile that is merely darkening.
const FLASH_ABILITY_BIT: u32 = 0x80000000u;
// The enemy closed a ring around this tile and annexed it (docs/annex-vfx.md).
const FLASH_ANNEX_BIT: u32 = 0x40000000u;
const FLASH_TICK_MASK: u32 = 0x3FFFFFFFu;
// Fog fades out over 1.5 s, matching the old CPU decay rate.
const FADE_DURATION_TICKS: f32 = 96.0;
// A tile already dark on the first frame: never fade it in with the map.
const FADE_HIDDEN_SENTINEL: u32 = 0xFFFFFFFFu;

fn flash_now() -> u32 {
    return u32(globals.flash_now_tick);
}

/// Conquest flash for this tile: x = intensity 0..1, y = ability flag.
fn tile_flash(cell: vec2<i32>) -> vec2<f32> {
    let packed = textureLoad(clock_texture, cell, 0).x;
    let ability = select(0.0, 1.0, (packed & FLASH_ABILITY_BIT) != 0u);
    let start = packed & FLASH_TICK_MASK;
    if start == 0u {
        return vec2<f32>(0.0, ability);
    }
    let age = flash_now() - start;
    let duration = max(globals.flash_duration_ticks, 1.0);
    return vec2<f32>(clamp(1.0 - f32(age) / duration, 0.0, 1.0), ability);
}

/// Seconds since a tile started to burn, or -1. An annexed tile always burns, whoever took it;
/// any other only if it is the local player's and changed hands inside the attack-fire window.
/// Mirrors BURN_SECS in sow-client/src/render/world/blasts/attack.rs.
fn attack_burn_age(cell: vec2<i32>, mine: bool) -> f32 {
    let packed = textureLoad(clock_texture, cell, 0).x;
    let start = packed & FLASH_TICK_MASK;
    let now = flash_now();
    if start == 0u || start > now {
        return -1.0;
    }
    let age = f32(now - start);
    let w = globals.attack_burn;
    let annexed = (packed & FLASH_ANNEX_BIT) != 0u;
    if age >= 128.0 || (!annexed && (!mine || age > w.x || age < w.y)) {
        return -1.0;
    }
    return age / 64.0;
}

/// Fog of war fade for this tile: 1 = visible, 0 = fully hidden.
fn tile_vision_fade(cell: vec2<i32>) -> f32 {
    let hidden = textureLoad(clock_texture, cell, 0).y;
    if hidden == 0u {
        return 1.0;
    }
    if hidden == FADE_HIDDEN_SENTINEL {
        return 0.0;
    }
    let age = flash_now() - hidden;
    return clamp(1.0 - f32(age) / FADE_DURATION_TICKS, 0.0, 1.0);
}

fn placement_own(cell: vec2<i32>) -> bool {
    return get_cell_owner(cell) == u32(globals.my_player_id) && (get_cell_terrain(cell) & 128u) != 0u;
}

fn world_to_hex(world_pos: vec2<f32>) -> vec2<i32> {
    return vec2<i32>(floor(world_pos));
}

fn hex_distance(a: vec2<i32>, b: vec2<i32>) -> i32 {
    let r1 = a.y;
    let q1 = a.x - (a.y - (a.y & 1)) / 2;
    let s1 = -q1 - r1;
    let r2 = b.y;
    let q2 = b.x - (b.y - (b.y & 1)) / 2;
    let s2 = -q2 - r2;
    return (abs(q1 - q2) + abs(r1 - r2) + abs(s1 - s2)) / 2;
}

fn hex_to_world(hex: vec2<i32>) -> vec2<f32> {
    return vec2<f32>(f32(hex.x) + 0.5, f32(hex.y) + 0.5);
}

fn get_hex_neighbor(hex: vec2<i32>, direction: i32) -> vec2<i32> {
    var offset = vec2<i32>(0, 0);
    if (direction == 0) {
        offset = vec2<i32>(1, 0); // East
    } else if (direction == 1) {
        offset = vec2<i32>(-1, 0); // West
    } else if (direction == 2) {
        offset = vec2<i32>(0, -1); // North
    } else if (direction == 3) {
        offset = vec2<i32>(0, 1); // South
    } else if (direction == 4) {
        offset = vec2<i32>(1, -1); // Northeast
    } else if (direction == 5) {
        offset = vec2<i32>(-1, -1); // Northwest
    } else if (direction == 6) {
        offset = vec2<i32>(1, 1); // Southeast
    } else if (direction == 7) {
        offset = vec2<i32>(-1, 1); // Southwest
    }
    return hex + offset;
}

fn ocean_shore_edge(cell_hex: vec2<i32>, local_pos: vec2<f32>, width_scale: f32) -> f32 {
    let width = globals.shader_params[__MAP_WATER_SHORE_WIDTH__].x * width_scale;
    if width <= 0.0 {
        return 0.0;
    }
    const neighbor_dirs = array<vec2<f32>, 4>(
        vec2<f32>(1.0, 0.0),
        vec2<f32>(-1.0, 0.0),
        vec2<f32>(0.0, -1.0),
        vec2<f32>(0.0, 1.0)
    );
    var card_is_land = array<bool, 4>(false, false, false, false);
    var nearest_edge = 99.0;
    for (var i = 0; i < 4; i = i + 1) {
        let neighbor = get_cell_terrain(get_hex_neighbor(cell_hex, i));
        let is_land = (neighbor & 0x80u) != 0u;
        card_is_land[i] = is_land;
        if is_land {
            nearest_edge = min(nearest_edge, 0.5 - dot(local_pos, neighbor_dirs[i]));
        }
    }

    // Reflex corners for water foam around land corners
    const diag_card_x = array<i32, 4>(0, 1, 0, 1);
    const diag_card_y = array<i32, 4>(2, 2, 3, 3);
    const diag_signs = array<vec2<f32>, 4>(
        vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, 1.0)
    );

    for (var d = 0; d < 4; d = d + 1) {
        let cx = diag_card_x[d];
        let cy = diag_card_y[d];
        // Reflex corner: water on both cardinals, but land on diagonal
        if !card_is_land[cx] && !card_is_land[cy] {
            let diag_terrain = get_cell_terrain(get_hex_neighbor(cell_hex, 4 + d));
            if (diag_terrain & 0x80u) != 0u {
                let s = diag_signs[d];
                let dist = max(0.5 - local_pos.x * s.x, 0.5 - local_pos.y * s.y);
                nearest_edge = min(nearest_edge, dist);
            }
        }
    }

    if nearest_edge >= 99.0 {
        return 0.0;
    }
    let softness = globals.shader_params[__MAP_WATER_SHORE_FADE__].x * width_scale;
    return 1.0 - smoothstep_safe(max(width - softness, 0.0), max(width, 0.001), nearest_edge);
}

fn owner_packed_color(owner_id: u32) -> u32 {
    if owner_id < 4096u {
        return player_colors.colors[owner_id / 4u][owner_id % 4u];
    }
    let fallback_mode = u32(clamp(round(globals.blend_mode), 0.0, 3.0));
    return 0x00808080u | (fallback_mode << 24u);
}

fn packed_owner_albedo(packed: u32) -> vec3<f32> {
    return vec3<f32>(
        f32(packed & 0xFFu),
        f32((packed >> 8u) & 0xFFu),
        f32((packed >> 16u) & 0xFFu)
    ) / 255.0;
}

fn owner_albedo(owner_id: u32) -> vec3<f32> {
    return packed_owner_albedo(owner_packed_color(owner_id));
}

fn smoothstep_safe(edge0: f32, edge1: f32, x: f32) -> f32 {
    let span = edge1 - edge0;
    if abs(span) < 0.000001 {
        return select(0.0, 1.0, x >= edge1);
    }
    let t = clamp((x - edge0) / span, 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// light = (relief gain, terrain light) of the fill under the skin. A flat tint would stay
// equally bright on sunlit and shaded slopes and read as a sticker over the relief.
fn compose_skin(base: vec3<f32>, light: vec2<f32>, style: u32, tint: vec3<f32>, strength: f32) -> vec3<f32> {
    let opacity = clamp(globals.shader_params[__MAP_SKIN_OPACITY__].x / 100.0, 0.0, 1.0);
    let weight = strength * opacity;
    let tone = globals.shader_params[__MAP_SKIN_TONE__].x;
    let blend = globals.shader_params[__MAP_SKIN_BLEND__].x;
    if blend == 0.0 && tone == 0.0 {
        // Preserve the original formulas, including the atlas silhouettes' darkening.
        if style >= 10u {
            return base * (1.0 - weight);
        }
        if style == 1u || style == 7u {
            return mix(base, min(base * tint, vec3<f32>(4.0)), weight);
        }
        return mix(base, relief_lit_color(tint, light.x) * light.y, weight);
    }

    var color = tint;
    if tone == 1.0 {
        color = vec3<f32>(0.0);
    } else if tone == 2.0 {
        color = vec3<f32>(1.0);
    }
    if blend == 2.0 {
        color = base * color;
    } else if blend == 3.0 {
        color = blend_overlay(base, clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)));
    } else {
        color = relief_lit_color(color, light.x) * light.y;
    }
    return mix(base, color, weight);
}

fn apply_skin(base: vec3<f32>, light: vec2<f32>, owner_id: u32, world_pos: vec2<f32>, motif_pixels: f32) -> vec3<f32> {
    if owner_id >= 256u {
        return base;
    }
    let style = u32(round(player_skin_styles.styles[owner_id].x));
    if style == 0u || globals.shader_params[__MAP_SKIN_OPACITY__].x <= 0.0 {
        return base;
    }
    if style >= 10u && style <= 37u {
        if motif_pixels <= 4.0 {
            return base;
        }
        let grid = world_pos / 10.0;
        let row = floor(grid.y);
        let cell = vec2<f32>(grid.x + fract(row * 0.5), grid.y);
        var motif = fract(cell);
        if style == 12u && fract(floor(cell.x) * 0.5) > 0.0 {
            motif.x = 1.0 - motif.x;
        }
        // Golden Empire alternates crowns with smaller fleurs-de-lis.
        var slot = style - 10u;
        if style == 27u && fract((floor(cell.x) + row) * 0.5) > 0.0 {
            slot = 31u;
            motif = clamp((motif - 0.5) * 1.55 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
        }
        // Sample inside a single 64px cell, including on the second row.
        let origin = vec2<f32>(f32(slot % 16u), f32(slot / 16u)) * 64.0;
        let uv = (origin + 0.5 + motif * 63.0) / vec2<f32>(textureDimensions(skin_texture, 0));
        let mask = textureSampleLevel(skin_texture, skin_sampler, uv, 0.0).r;
        let visibility = smoothstep(4.0, 10.0, motif_pixels);
        let ink = compose_skin(base, light, style, vec3<f32>(0.0), mask * 0.42 * visibility);

        // The shared motion clock is zero at reduced motion and below High,
        // both in a match and on the store's preview board.
        let seconds = globals.relief_water_time;
        if seconds <= 0.0 || motif_pixels <= 12.0 || style < 26u || style > 30u || style == 28u {
            return ink;
        }
        let detail = smoothstep(12.0, 32.0, motif_pixels)
            * clamp(globals.shader_params[__MAP_SKIN_OPACITY__].x * 0.01, 0.0, 1.0);
        let p = motif - 0.5;
        if style == 27u {
            // One narrow warm reflection travels across several rows of metal.
            let band = abs(fract(dot(grid, vec2<f32>(0.14, -0.065)) - seconds * 0.125) - 0.5);
            let shine = 1.0 - smoothstep(0.0, 0.055, band);
            return mix(ink, vec3<f32>(1.0, 0.72, 0.24), mask * shine * detail * 0.32);
        }
        if style == 29u {
            // The moon crosses the disc, leaving the outer corona legible.
            let moon = vec2<f32>(0.30 * sin(seconds * 0.62831853 + grid.y * 0.06), 0.0);
            let phase = 1.0 - smoothstep(0.19, 0.23, length(p - moon));
            let disc = 1.0 - smoothstep(0.22, 0.25, length(p));
            return mix(ink, base, phase * disc * detail * 0.92);
        }
        let seed = material_hash(floor(cell));
        if style == 26u {
            // Paired embers, inside the eye sockets.
            let eye = vec2<f32>(abs(p.x) - 0.145, p.y + 0.015);
            let glow = 1.0 - smoothstep(0.0, 0.065, length(eye));
            let pulse = 0.55 + 0.45 * sin(seconds * 3.141593 + seed * 6.283185);
            return mix(ink, vec3<f32>(1.0, 0.13, 0.02), glow * pulse * detail * (1.0 - mask) * 0.48);
        }
        // Sakura: a petal drifts through the negative space between flowers.
        let t = fract(seconds * 0.2 + seed);
        let drift = vec2<f32>(0.37 + 0.06 * sin(6.283185 * t), t - 0.5);
        let delta = p - drift;
        let petal = 1.0 - smoothstep(0.023, 0.048, length(vec2<f32>(delta.x + delta.y * 0.45, delta.y * 0.65)));
        let fade = smoothstep(0.0, 0.15, t) * (1.0 - smoothstep(0.85, 1.0, t));
        return mix(ink, vec3<f32>(1.0, 0.62, 0.78), petal * fade * detail * 0.62);
    }
    if style == 1u && globals.shader_params[__MAP_SKIN_STRIPE_ENABLED__].x > 0.5 {
        let width = globals.shader_params[__MAP_SKIN_STRIPE_WIDTH__].x;
        let direction = globals.shader_params[__MAP_SKIN_STRIPE_DIRECTION__].xy;
        let stripe = smoothstep_safe(0.5 - width, 0.50, abs(fract(dot(world_pos, direction) * globals.shader_params[__MAP_SKIN_STRIPE_SCALE__].x) - 0.5));
        return compose_skin(base, light, style, globals.shader_params[__MAP_SKIN_STRIPE_TINT__].rgb, stripe * globals.shader_params[__MAP_SKIN_STRIPE_STRENGTH__].x);
    } else if style == 2u && globals.shader_params[__MAP_SKIN_GRID_ENABLED__].x > 0.5 {
        let width = globals.shader_params[__MAP_SKIN_GRID_WIDTH__].x;
        let grid_x = smoothstep_safe(0.5 - width, 0.50, abs(fract(world_pos.x * globals.shader_params[__MAP_SKIN_GRID_SCALE__].x) - 0.5));
        let grid_y = smoothstep_safe(0.5 - width, 0.50, abs(fract(world_pos.y * globals.shader_params[__MAP_SKIN_GRID_SCALE__].x) - 0.5));
        return compose_skin(base, light, style, globals.shader_params[__MAP_SKIN_GRID_TINT__].rgb, max(grid_x, grid_y) * globals.shader_params[__MAP_SKIN_GRID_STRENGTH__].x);
    } else if style == 3u && globals.shader_params[__MAP_SKIN_DIAMOND_ENABLED__].x > 0.5 {
        // Both diagonals, so the lines close into diamonds (one diagonal alone reads as Ember Vein).
        let scale = globals.shader_params[__MAP_SKIN_DIAMOND_SCALE__].x;
        let width = globals.shader_params[__MAP_SKIN_DIAMOND_WIDTH__].x;
        let offset = globals.shader_params[__MAP_SKIN_DIAMOND_OFFSET__].x;
        let falling = abs(fract((world_pos.x - world_pos.y) * scale) - 0.5);
        let rising = abs(fract((world_pos.x + world_pos.y) * scale) - 0.5);
        let lattice = 1.0 - smoothstep_safe(0.0, width, min(abs(falling - offset), abs(rising - offset)));
        return compose_skin(base, light, style, globals.shader_params[__MAP_SKIN_DIAMOND_TINT__].rgb, lattice * globals.shader_params[__MAP_SKIN_DIAMOND_STRENGTH__].x);
    } else if style == 4u && globals.shader_params[__MAP_SKIN_WAVE_ENABLED__].x > 0.5 {
        let p = world_pos * globals.shader_params[__MAP_SKIN_WAVE_SCALE__].x;
        let crest = abs(fract(p.y + 0.22 * sin(p.x * 6.2831853)) - 0.5);
        let stroke = smoothstep_safe(0.5 - globals.shader_params[__MAP_SKIN_WAVE_WIDTH__].x, 0.5, crest);
        return compose_skin(base, light, style, globals.shader_params[__MAP_SKIN_WAVE_TINT__].rgb, stroke * globals.shader_params[__MAP_SKIN_WAVE_STRENGTH__].x);
    } else if style == 5u && globals.shader_params[__MAP_SKIN_HEX_ENABLED__].x > 0.5 {
        let p = world_pos * globals.shader_params[__MAP_SKIN_HEX_SCALE__].x;
        let cell = vec2<f32>(1.0, 1.7320508);
        let a = p - cell * floor(p / cell) - cell * 0.5;
        let shifted = p - cell * 0.5;
        let b = shifted - cell * floor(shifted / cell) - cell * 0.5;
        let g = abs(select(b, a, dot(a, a) < dot(b, b)));
        let hex = max(dot(g, cell * 0.5), g.x);
        let stroke = smoothstep_safe(0.5 - globals.shader_params[__MAP_SKIN_HEX_WIDTH__].x, 0.5, hex);
        return compose_skin(base, light, style, globals.shader_params[__MAP_SKIN_HEX_TINT__].rgb, stroke * globals.shader_params[__MAP_SKIN_HEX_STRENGTH__].x);
    } else if style == 6u && globals.shader_params[__MAP_SKIN_SHIELD_ENABLED__].x > 0.5 {
        // Staggered round shields, rim brighter than the face.
        let p = world_pos * globals.shader_params[__MAP_SKIN_SHIELD_SCALE__].x;
        let row = floor(p.y);
        let g = vec2<f32>(fract(p.x + 0.5 * (row - 2.0 * floor(row * 0.5))) - 0.5, fract(p.y) - 0.5);
        let radius = globals.shader_params[__MAP_SKIN_SHIELD_WIDTH__].x;
        let d = length(g);
        let disc = 1.0 - smoothstep_safe(radius - 0.03, radius, d);
        let rim = 1.0 - smoothstep_safe(0.0, 0.04, abs(d - radius + 0.04));
        return compose_skin(base, light, style, globals.shader_params[__MAP_SKIN_SHIELD_TINT__].rgb, max(disc * 0.45, rim) * globals.shader_params[__MAP_SKIN_SHIELD_STRENGTH__].x);
    } else if style == 7u && globals.shader_params[__MAP_SKIN_BANNER_ENABLED__].x > 0.5 {
        let cell = floor(world_pos * globals.shader_params[__MAP_SKIN_BANNER_SCALE__].x);
        let checker = abs(cell.x + cell.y - 2.0 * floor((cell.x + cell.y) * 0.5));
        return compose_skin(base, light, style, globals.shader_params[__MAP_SKIN_BANNER_TINT__].rgb, checker * globals.shader_params[__MAP_SKIN_BANNER_STRENGTH__].x);
    } else if style == 8u && globals.shader_params[__MAP_SKIN_SCALE_ENABLED__].x > 0.5 {
        // Overlapping half-offset arcs: fish/dragon scales.
        let p = world_pos * globals.shader_params[__MAP_SKIN_SCALE_SCALE__].x;
        let row = floor(p.y);
        let g = vec2<f32>(fract(p.x + 0.5 * (row - 2.0 * floor(row * 0.5))) - 0.5, fract(p.y));
        let d = length(g);
        let rim = 1.0 - smoothstep_safe(0.0, globals.shader_params[__MAP_SKIN_SCALE_WIDTH__].x, abs(d - 0.5));
        let shade = clamp(d * 2.0, 0.0, 1.0) * 0.35;
        return compose_skin(base, light, style, globals.shader_params[__MAP_SKIN_SCALE_TINT__].rgb, max(rim, shade) * globals.shader_params[__MAP_SKIN_SCALE_STRENGTH__].x);
    } else if style == 9u {
        // Imperial Vanguard: gilded interlocking chevrons reserved for Advanced Tactics mastery.
        let p = world_pos * 0.14;
        let chevron = abs(fract(p.y + abs(fract(p.x) - 0.5) * 1.4) - 0.5);
        let stroke = smoothstep_safe(0.36, 0.48, chevron);
        let accent = vec3<f32>(0.96, 0.78, 0.32);
        return compose_skin(base, light, style, accent, stroke * 0.32);
    }
    return base;
}

fn alliance_slot_radius(slot: i32) -> f32 {
    if slot == 0 {
        return globals.alliance_celebration_radii.x;
    } else if slot == 1 {
        return globals.alliance_celebration_radii.y;
    } else if slot == 2 {
        return globals.alliance_celebration_radii.z;
    }
    return globals.alliance_celebration_radii.w;
}

fn alliance_hex_filigree(
    p: vec2<f32>,
    px_in_cell: f32,
    css_in_cell: f32,
    time_phase: f32
) -> vec2<f32> {
    let r = vec2<f32>(1.0, 1.7320508);
    let h = r * 0.5;
    let a = p - r * floor(p / r) - h;
    let q0 = p - h;
    let b = q0 - r * floor(q0 / r) - h;
    let g = select(b, a, dot(a, a) < dot(b, b));
    let q = abs(g);
    let edge_dist = 0.5 - max(dot(q, vec2<f32>(0.5, 0.8660254)), q.x);
    let stroke_w = max(css_in_cell * 0.55, 0.006);
    let edge_aa = max(px_in_cell * 1.15, 0.003);
    let wire = 1.0 - smoothstep_safe(stroke_w, stroke_w + edge_aa, edge_dist);

    // Stable per-hex id for crystalline node glints without tile-grid aliasing.
    let hex_id = floor((p - g) * vec2<f32>(2.0, 1.1547005) + 0.5);
    let cell_hash = fract(sin(dot(hex_id, vec2<f32>(127.1, 311.7))) * 43758.5453);
    let glint_phase = fract(time_phase + cell_hash);
    let glint_pulse = smoothstep_safe(0.56, 0.72, glint_phase)
        * (1.0 - smoothstep_safe(0.76, 0.96, glint_phase));
    let star_d = q.x + q.y;
    let star = 1.0 - smoothstep_safe(0.032, 0.075 + edge_aa * 1.2, star_d);
    let glint = select(0.0, glint_pulse * star, cell_hash > 0.60);
    return vec2<f32>(wire, glint);
}

fn alliance_border_swell(age_in: f32, radius_signed: f32) -> f32 {
    if globals.shader_params[__MAP_ALLIANCE_ENABLED__].x <= 0.5 {
        return 0.0;
    }
    let border_str = globals.shader_params[__MAP_ALLIANCE_BORDER_STRENGTH__].x;
    let intensity = globals.shader_params[__MAP_ALLIANCE_INTENSITY__].x;
    if border_str <= 0.001 || intensity <= 0.001 {
        return 0.0;
    }
    let age = clamp(age_in, 0.0, 1.0);
    let attack = smoothstep_safe(0.0, 0.14, age);
    let fade = 1.0 - smoothstep_safe(0.45, 1.0, age);
    let reduced = radius_signed < 0.0;
    let swell = select(0.75 + 0.25 * sin(age * 12.56637), 0.85, reduced);
    return min(attack * fade * fade * swell * 0.18 * border_str * intensity, 0.42);
}

fn apply_alliance_celebration(
    base: vec3<f32>,
    world_pos: vec2<f32>,
    px_world: f32,
    center: vec2<f32>,
    age_in: f32,
    radius_signed: f32,
    is_border: bool,
    border_t: f32,
    min_border_dist: f32,
    thickness: f32,
    is_shore_edge: bool,
    min_shore_dist: f32,
    shore_thickness: f32
) -> vec3<f32> {
    if globals.shader_params[__MAP_ALLIANCE_ENABLED__].x <= 0.5 {
        return base;
    }
    let intensity = globals.shader_params[__MAP_ALLIANCE_INTENSITY__].x;
    if intensity <= 0.001 {
        return base;
    }
    let sf_raw = globals.shader_params[__MAP_ALLIANCE_INTENSITY__].y;
    let sf = select(sf_raw, 1.0, sf_raw <= 0.0);
    let wave_width_scale = max(globals.shader_params[__MAP_ALLIANCE_WAVE_WIDTH__].x, 0.15);
    let hex_str = globals.shader_params[__MAP_ALLIANCE_HEX_STRENGTH__].x;
    let crest_str = globals.shader_params[__MAP_ALLIANCE_CREST_STRENGTH__].x;
    let border_str = globals.shader_params[__MAP_ALLIANCE_BORDER_STRENGTH__].x;

    let accent = globals.shader_params[__MAP_ALLIANCE_ACCENT_COLOR__].rgb;
    let core = globals.shader_params[__MAP_ALLIANCE_CORE_COLOR__].rgb;
    let hot = mix(core, vec3<f32>(1.0, 0.98, 0.90), 0.52);

    let age = clamp(age_in, 0.0, 1.0);
    let t_sec = age * max(globals.shader_params[__MAP_ALLIANCE_DURATION__].x, 0.25);
    let reduced = radius_signed < 0.0;
    let radius = max(abs(radius_signed), 4.0);
    let css_world = max(px_world * sf, 0.0001);
    let aa_world = max(px_world * 1.15, 0.0001);

    let attack = smoothstep_safe(0.0, 0.07, age);
    let fade = 1.0 - smoothstep_safe(0.54, 1.0, age);
    let env = attack * fade;
    if env <= 0.001 {
        return base;
    }

    let rel = world_pos - center;
    let dist = length(rel);

    // ── Layer 1: Primary covenant shockwave + harmonic gold echo ──
    let u1 = min(age / 0.86, 1.0);
    let inv_u1 = 1.0 - u1;
    let wave_r = radius * 1.28 * (1.0 - inv_u1 * inv_u1 * inv_u1);
    let w_base = clamp(radius * 0.11, 2.2 * css_world, 18.0 * css_world) * wave_width_scale;
    let w_lead = max(w_base * 0.24, 1.4 * css_world);
    let w_wake = max(w_base * 1.65, 6.0 * css_world);

    var front_core = 0.0;
    var front_wake = 0.0;
    var wave_shadow = 0.0;
    var echo_ring = 0.0;
    var swept = 1.0;

    if !reduced {
        let d_wave = dist - wave_r;
        let wave_fade = 1.0 - smoothstep_safe(0.72, 0.96, age);
        front_core = exp(-(d_wave * d_wave) / max(w_lead * w_lead, 0.0001)) * wave_fade;
        let behind = max(-d_wave, 0.0);
        front_wake = select(0.0, exp(-behind / max(w_wake, 0.001)), d_wave <= 0.0)
            * smoothstep_safe(0.0, 0.10, age)
            * (1.0 - smoothstep_safe(0.66, 0.96, age));
        let ahead = max(d_wave, 0.0);
        wave_shadow = select(
            0.0,
            exp(-ahead / max(w_lead * 1.35, 0.001)) * 0.26,
            d_wave > 0.0 && d_wave < w_lead * 4.0
        ) * (1.0 - smoothstep_safe(0.62, 0.90, age));

        let u2 = clamp((age - 0.14) / 0.78, 0.0, 1.0);
        let inv_u2 = 1.0 - u2;
        let echo_r = radius * 1.12 * (1.0 - inv_u2 * inv_u2 * inv_u2);
        let d_echo = abs(dist - echo_r);
        let echo_w = max(w_lead * 0.72, 1.1 * css_world);
        echo_ring = exp(-(d_echo * d_echo) / max(echo_w * echo_w, 0.0001))
            * smoothstep_safe(0.14, 0.22, age)
            * (1.0 - smoothstep_safe(0.72, 0.94, age));

        swept = (1.0 - smoothstep_safe(wave_r - w_lead * 1.2, wave_r + w_lead * 0.5, dist))
            * smoothstep_safe(0.0, 0.08, age);
    }

    // ── Layer 2: Heartland royal pact crest (territory-clipped SDF seal) ──
    let crest_r = min(max(radius * 0.44, 2.8), min(radius * 0.85, 110.0 * css_world));
    let crest_css = crest_r / css_world;
    let crest_env = smoothstep_safe(0.0, 0.10, age) * (1.0 - smoothstep_safe(0.52, 0.88, age));
    let deploy = smoothstep_safe(0.0, 0.22, age);
    let inv_d = 1.0 - deploy;
    let deploy_ease = 1.0 - inv_d * inv_d * inv_d;
    let crest_r_live = crest_r * mix(0.68, 1.0, deploy_ease);

    var ring_main = 0.0;
    var ring_core = 0.0;
    var ring_bloom = 0.0;
    var ring_shadow = 0.0;
    var outer_ring = 0.0;
    var outer_glow = 0.0;
    var inner_ticks = 0.0;
    var compass_ticks = 0.0;
    var emblem_fill = 0.0;
    var emblem_energy = 0.0;
    var wax_flash = 0.0;

    if crest_str > 0.001 && crest_env > 0.002 && crest_css > 10.0 && dist < crest_r_live * 1.38 {
        let cr = dist / max(crest_r_live, 0.001);
        let k_crest = clamp(crest_css, 24.0, 88.0) / max(crest_css, 1.0);
        let aa_c = aa_world / max(crest_r_live, 0.001);
        let crest_detail = smoothstep_safe(18.0, 52.0, crest_css);

        let dist_main = abs(cr - 0.64) / k_crest;
        let w_main = 0.022 + aa_c * 0.45 / k_crest;
        ring_main = 1.0 - smoothstep_safe(w_main - aa_c / k_crest, w_main + aa_c / k_crest, dist_main);
        ring_core = 1.0 - smoothstep_safe(w_main * 0.36 - aa_c * 0.4 / k_crest, w_main * 0.36 + aa_c * 0.6 / k_crest, dist_main);
        ring_bloom = exp(-12.0 * dist_main) * 0.48;
        ring_shadow = (1.0 - smoothstep_safe(w_main + 0.018, w_main + 0.048, dist_main)) * (1.0 - ring_main) * 0.28;

        let p_norm = rel / max(crest_r_live, 0.001);
        let safe_p = select(vec2<f32>(1.0, 0.0), p_norm, dot(p_norm, p_norm) > 0.000001);
        let tau = 6.28318530718;
        let norm_ang = atan2(safe_p.y, safe_p.x) / tau + 0.5;
        let spin = select(t_sec * 0.18, 0.0, reduced);

        // 6 outer segmented covenant arcs
        let seg_pos = fract((norm_ang - spin) * 6.0);
        let seg_edge = abs(seg_pos - 0.5);
        let ang_aa = max(aa_c / (max(cr, 0.25) * tau) * 6.0 * 1.4, 0.012);
        let seg_mask = 1.0 - smoothstep_safe(0.35 - ang_aa, 0.35 + ang_aa, seg_edge);
        let dist_outer = abs(cr - 0.86) / k_crest;
        let w_outer = 0.018 + aa_c * 0.35 / k_crest;
        outer_ring = (1.0 - smoothstep_safe(w_outer - aa_c / k_crest, w_outer + aa_c / k_crest, dist_outer)) * seg_mask * crest_detail;
        outer_glow = exp(-15.0 * dist_outer) * seg_mask * 0.36 * crest_detail;

        // 12 counter-rotating inner filigree ticks
        let tick_pos = fract((norm_ang + spin * 1.5) * 12.0);
        let tick_edge = abs(tick_pos - 0.5);
        let tick_aa = max(aa_c / (max(cr, 0.25) * tau) * 12.0 * 1.4, 0.015);
        let tick_ang = 1.0 - smoothstep_safe(0.14 - tick_aa, 0.14 + tick_aa, tick_edge);
        let dist_inner = abs(cr - 0.44) / k_crest;
        inner_ticks = (1.0 - smoothstep_safe(0.032 - aa_c / k_crest, 0.032 + aa_c / k_crest, dist_inner)) * tick_ang * crest_detail;

        // 4 cardinal + 4 ordinal compass lock-in ticks (Cartesian symmetry)
        let ap = abs(p_norm);
        let card_d = min(ap.x, ap.y) / k_crest;
        let diag_d = abs(ap.x - ap.y) * 0.70710678 / k_crest;
        let tick_w = 0.016 + aa_c * 0.4 / k_crest;
        let card_line = 1.0 - smoothstep_safe(tick_w - aa_c / k_crest, tick_w + aa_c / k_crest, card_d);
        let diag_line = 1.0 - smoothstep_safe(tick_w - aa_c / k_crest, tick_w + aa_c / k_crest, diag_d);
        let slide = mix(0.12, 0.0, deploy_ease);
        let card_rad = smoothstep_safe(0.55 + slide - aa_c, 0.55 + slide + aa_c, cr)
            * (1.0 - smoothstep_safe(0.75 + slide - aa_c, 0.75 + slide + aa_c, cr));
        let diag_rad = smoothstep_safe(0.58 + slide - aa_c, 0.58 + slide + aa_c, cr)
            * (1.0 - smoothstep_safe(0.71 + slide - aa_c, 0.71 + slide + aa_c, cr));
        compass_ticks = max(card_line * card_rad, diag_line * diag_rad * 0.85) * crest_detail;

        // Central royal covenant diamond emblem
        let diamond_d = (ap.x + ap.y) * 0.70710678;
        let emblem_r = 0.13;
        emblem_fill = 1.0 - smoothstep_safe(emblem_r - aa_c, emblem_r + aa_c, diamond_d);
        let emblem_rim = 1.0 - smoothstep_safe(0.018 - aa_c / k_crest, 0.018 + aa_c / k_crest, abs(diamond_d - emblem_r) / k_crest);
        wax_flash = smoothstep_safe(0.0, 0.04, age) * (1.0 - smoothstep_safe(0.06, 0.34, age));
        emblem_energy = max(emblem_fill * (0.45 + 0.55 * wax_flash), emblem_rim * 0.90);
    }

    // ── Layer 3: Zoom-adaptive two-octave hexagonal filigree + node glints ──
    let target_cell = max(24.0 * css_world, 2.2);
    let log_cell = log2(target_cell);
    let oct = floor(log_cell);
    let oct_blend = fract(log_cell);
    let cell0 = exp2(oct);
    let cell1 = cell0 * 2.0;
    let wake_sustain = swept * (1.0 - smoothstep_safe(0.52, 0.96, age)) * 0.42;
    let hex_mask = max(front_wake * 0.95, wake_sustain);

    var wire = 0.0;
    var glints = 0.0;
    if hex_str > 0.001 && hex_mask > 0.002 {
        let glint_t = select(t_sec * 1.15, 0.35, reduced);
        let f0 = alliance_hex_filigree(world_pos / cell0, px_world / cell0, css_world / cell0, glint_t);
        let f1 = alliance_hex_filigree(world_pos / cell1, px_world / cell1, css_world / cell1, glint_t);
        let fil = mix(f0, f1, oct_blend);
        wire = fil.x * hex_mask * hex_str;
        glints = fil.y * (0.35 + 0.65 * max(front_wake, swept * 0.5)) * hex_str;
    }

    // ── Layer 4: Living perimeter ribbon & frontier lock-in flare ──
    let shore_t = select(
        0.0,
        1.0 - smoothstep_safe(shore_thickness - globals.shader_params[__MAP_COAST_SOFTNESS__].x, shore_thickness, min_shore_dist),
        is_shore_edge && shore_thickness > 0.0
    );
    let perim_t = max(select(0.0, border_t, is_border), shore_t);
    var perim_u = 1.0;
    if is_border {
        perim_u = min(perim_u, min_border_dist / max(thickness, 0.0001));
    }
    if is_shore_edge && shore_thickness > 0.0 {
        perim_u = min(perim_u, min_shore_dist / max(shore_thickness, 0.0001));
    }
    let perim_core = 1.0 - smoothstep_safe(0.0, 0.58, perim_u);

    // ── Layer 5: Contrast-safe soft-knee compositing ──
    let tint_alpha = clamp(env * (0.045 * swept + 0.12 * front_wake) * intensity, 0.0, 0.22);
    var color = mix(base, accent, tint_alpha);

    let contrast_dark = clamp(max(wave_shadow, ring_shadow * crest_env * crest_str) * intensity, 0.0, 0.42);
    color = mix(color, vec3<f32>(0.015, 0.03, 0.035), contrast_dark);

    let wave_energy = accent * front_wake * 0.46 + hot * front_core * 0.92 + core * echo_ring * 0.62;
    let hex_energy = mix(accent, core, 0.28) * wire * 0.38 + hot * glints * 0.85;
    let crest_lit = clamp(ring_main * 0.92 + outer_ring * 0.78 + inner_ticks * 0.68 + compass_ticks * 0.82 + emblem_energy * 0.85, 0.0, 1.15);
    let crest_core = clamp(ring_core * 0.85 + emblem_fill * wax_flash * 0.75 + ring_bloom * 0.32 + outer_glow * 0.28, 0.0, 1.0);
    let crest_energy = mix(accent, hot, crest_core) * (crest_lit + ring_bloom + outer_glow) * crest_env * crest_str;

    let energy = ((wave_energy + hex_energy) * env + crest_energy) * intensity;
    color = color + energy * (vec3<f32>(1.0) - min(color, vec3<f32>(1.0)) * 0.36);

    if perim_t > 0.001 && border_str > 0.001 {
        let flow_t = select(t_sec * 2.8, 0.0, reduced);
        let flow_freq = 0.05 / max(css_world, 0.02);
        let flow_a = sin((world_pos.x + world_pos.y) * flow_freq - flow_t) * 0.5 + 0.5;
        let flow_b = sin((world_pos.x - world_pos.y) * flow_freq * 0.78 + flow_t * 0.75) * 0.5 + 0.5;
        let flow = mix(flow_a, flow_b, 0.35);
        let border_wave_hit = select(max(front_core, front_wake * 0.60), 0.55, reduced);
        let border_alpha = clamp(perim_t * env * (0.42 + 0.34 * flow + 0.55 * border_wave_hit) * border_str * intensity, 0.0, 0.96);
        let border_rgb = mix(accent, hot, clamp(perim_core * 0.55 + border_wave_hit * 0.50 + flow * 0.18, 0.0, 1.0));
        color = mix(color, border_rgb, border_alpha);
    }

    return clamp(color, vec3<f32>(0.0), vec3<f32>(1.35));
}

// ── Dialog Terms Border Glow ─────────────────────────────────────────────────
// Highlights the entity requesting terms while its dialog is open: a golden
// outline that flashes on open, breathes, and carries marching light streaks
// with per-tile glints around the whole territory border.
// Owners with an active traitor flag: ids in the betrayal_owners slots (0 = empty).
fn is_traitor_owner(owner_id: u32) -> bool {
    let traitors = globals.betrayal_owners;
    return owner_id > 0u && (owner_id == u32(traitors.x) || owner_id == u32(traitors.y) || owner_id == u32(traitors.z) || owner_id == u32(traitors.w));
}

fn dialog_border_glow_color(world_pos: vec2<f32>, age: f32) -> vec3<f32> {
    let dialog_time = select(globals.time, globals.preview_time, globals.preview_effect == 7.0);
    let intro = 1.0 - smoothstep_safe(0.0, globals.shader_params[__MAP_DIALOG_INTRO_DURATION__].x, age);
    let march = sin((world_pos.x + world_pos.y) * globals.shader_params[__MAP_DIALOG_STREAK_SPATIAL__].x - dialog_time * globals.shader_params[__MAP_DIALOG_STREAK_RATE__].x) * 0.5 + 0.5;
    let streak_low = globals.shader_params[__MAP_DIALOG_STREAK_LOW__].x;
    let streak_high = max(streak_low + 0.001, globals.shader_params[__MAP_DIALOG_STREAK_HIGH__].x);
    let streak = smoothstep_safe(streak_low, streak_high, march);
    let breathe = sin(dialog_time * globals.shader_params[__MAP_DIALOG_GLOW_BREATHE_RATE__].x) * 0.5 + 0.5;
    let tile = floor(world_pos);
    let tile_hash = fract(sin(dot(tile, vec2<f32>(127.1, 311.7))) * 43758.5453);
    let glint_phase = fract(dialog_time * globals.shader_params[__MAP_DIALOG_GLINT_RATE__].x + tile_hash);
    let glint_rise = globals.shader_params[__MAP_DIALOG_GLINT_RISE__].x;
    let glint_peak = max(glint_rise + 0.001, globals.shader_params[__MAP_DIALOG_GLINT_PEAK__].x);
    let glint_fall = max(glint_peak + 0.001, globals.shader_params[__MAP_DIALOG_GLINT_FALL__].x);
    let glint_end = max(glint_fall + 0.001, globals.shader_params[__MAP_DIALOG_GLINT_END__].x);
    let glint = smoothstep_safe(glint_rise, glint_peak, glint_phase) * (1.0 - smoothstep_safe(glint_fall, glint_end, glint_phase));
    let gold = globals.shader_params[__MAP_DIALOG_COLOR__].rgb;
    return gold * (globals.shader_params[__MAP_DIALOG_GLOW_BASE__].x + breathe * globals.shader_params[__MAP_DIALOG_GLOW_BREATHE__].x + streak * globals.shader_params[__MAP_DIALOG_GLOW_STREAK__].x + glint * globals.shader_params[__MAP_DIALOG_GLINT_STRENGTH__].x + intro * globals.shader_params[__MAP_DIALOG_GLOW_INTRO__].x);
}

fn blend_channel_overlay(base: f32, blend: f32) -> f32 {
    if (base < 0.5) {
        return 2.0 * base * blend;
    } else {
        return 1.0 - 2.0 * (1.0 - base) * (1.0 - blend);
    }
}

fn blend_overlay(base: vec3<f32>, blend: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        blend_channel_overlay(base.r, blend.r),
        blend_channel_overlay(base.g, blend.g),
        blend_channel_overlay(base.b, blend.b)
    );
}

fn srgb_to_linear_channel(c: f32) -> f32 {
    let v = max(c, 0.0);
    if v <= 0.04045 {
        return v / 12.92;
    }
    return v * (v * (v * 0.305306011 + 0.682171111) + 0.012522878);
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        srgb_to_linear_channel(c.r),
        srgb_to_linear_channel(c.g),
        srgb_to_linear_channel(c.b)
    );
}

fn linear_to_srgb_channel(c: f32) -> f32 {
    let v = max(c, 0.0);
    if v <= 0.0031308 {
        return v * 12.92;
    }
    let s1 = sqrt(v);
    let s2 = sqrt(s1);
    let s3 = sqrt(s2);
    return clamp(0.662002687 * s1 + 0.684122060 * s2 - 0.323583601 * s3 - 0.0225411470 * v, 0.0, 1.0);
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        linear_to_srgb_channel(c.r),
        linear_to_srgb_channel(c.g),
        linear_to_srgb_channel(c.b)
    );
}

const NO_LAND_OWNER: u32 = 0xFFFFFFFFu;

fn frontier_sample(cell: vec2<i32>) -> u32 {
    if any(cell < vec2<i32>(0)) || any(cell >= vec2<i32>(globals.map_size)) {
        return 0u;
    }
    return textureLoad(owner_texture, cell, 0).x;
}

fn frontier_owner(packed: u32) -> u32 {
    return select(NO_LAND_OWNER, packed & 0xFFFFu, (packed & (1u << 26u)) != 0u);
}

// Owner texture bit 27: a tile in this 3x3 neighborhood is still ramping in.
const CAPTURE_NEAR_BIT: u32 = 1u << 27u;
const CAPTURE_RAMP_UNITS: f32 = 256.0;
// 2^16 minus a little more than CAPTURE_WAVE_MAX_UNITS in map_renderer/gpu.rs.
const CAPTURE_WAITING_UNITS: f32 = 49152.0;

fn capture_sample(cell: vec2<i32>) -> u32 {
    if any(cell < vec2<i32>(0)) || any(cell >= vec2<i32>(globals.map_size)) {
        return 0u;
    }
    return textureLoad(capture_texture, cell, 0).x;
}

// Share of each sample's conquest already shown: 0 on its tick, 1 one tick later.
// The ramp is linear, so a front that advances every tick moves at constant speed.
fn capture_growth(captures: vec4<u32>) -> vec4<f32> {
    var age = vec4<f32>(globals.capture_now) - vec4<f32>(captures >> vec4<u32>(16u));
    age = age + 65536.0 * vec4<f32>(age < vec4<f32>(0.0));
    // A stamp still ahead of the clock wraps to a huge age: that tile waits for its wave.
    let grown = clamp(age / CAPTURE_RAMP_UNITS, vec4<f32>(0.0), vec4<f32>(1.0))
        * vec4<f32>(age < vec4<f32>(CAPTURE_WAITING_UNITS));
    return mix(grown, vec4<f32>(1.0), vec4<f32>(captures == vec4<u32>(0u)));
}

// Coverage of `candidate` at each sample: the new owner grows in as the old one fades.
fn capture_mask(owners: vec4<u32>, before: vec4<u32>, grown: vec4<f32>, candidate: u32) -> vec4<f32> {
    let now_mask = vec4<f32>(owners == vec4<u32>(candidate));
    let before_mask = vec4<f32>(before == vec4<u32>(candidate));
    return grown * now_mask + (vec4<f32>(1.0) - grown) * before_mask;
}

struct TerritoryContour {
    owner: u32,
    other: u32,
    distance: f32,
}

fn territory_contour(cell: vec2<i32>, local_pos: vec2<f32>, center: u32) -> TerritoryContour {
    let side_x = vec2<i32>(select(-1, 1, local_pos.x >= 0.0), 0);
    let side_y = vec2<i32>(0, select(-1, 1, local_pos.y >= 0.0));
    let samples = vec4<u32>(center, frontier_sample(cell + side_x),
        frontier_sample(cell + side_y), frontier_sample(cell + side_x + side_y));
    let center_owner = frontier_owner(center);
    let owners = vec4<u32>(center_owner, frontier_owner(samples.y), frontier_owner(samples.z), frontier_owner(samples.w));

    let offset = abs(local_pos);
    let p = offset * offset * (3.0 - 2.0 * offset);
    let q = 1.0 - p;
    let support = vec4<f32>((samples >> vec4<u32>(16u)) & vec4<u32>(0xFFu)) / 255.0;
    let weights = vec4<f32>(q.x * q.y, p.x * q.y, q.x * p.y, p.x * p.y) * support;
    var owner = NO_LAND_OWNER;
    var other = NO_LAND_OWNER;
    var best = -1.0;
    var next = -1.0;

    // Fast 4-iteration path for settled borders (99%+ of pixels in High/Mid, 100% in Low).
    if (center & CAPTURE_NEAR_BIT) == 0u {
        if all(owners == vec4<u32>(center_owner)) {
            return TerritoryContour(select(center_owner, 0u, center_owner == NO_LAND_OWNER), NO_LAND_OWNER, 99.0);
        }
        for (var i = 0; i < 4; i += 1) {
            let candidate = owners[i];
            if candidate == NO_LAND_OWNER || candidate == owner || candidate == other {
                continue;
            }
            let score = dot(weights, vec4<f32>(owners == vec4<u32>(candidate)));
            if score > best || (score == best && candidate < owner) {
                other = owner;
                next = best;
                owner = candidate;
                best = score;
            } else if score > next || (score == next && candidate < other) {
                other = candidate;
                next = score;
            }
        }
        if other == NO_LAND_OWNER {
            return TerritoryContour(select(owner, 0u, owner == NO_LAND_OWNER), other, 99.0);
        }
        let delta = vec4<f32>(owners == vec4<u32>(owner)) - vec4<f32>(owners == vec4<u32>(other));
        let slope = 6.0 * offset * (1.0 - offset);
        let dx = dot(delta * support, vec4<f32>(-q.y, q.y, -p.y, p.y)) * slope.x;
        let dy = dot(delta * support, vec4<f32>(-q.x, -p.x, q.x, p.x)) * slope.y;
        let distance = (best - next) / max(length(vec2<f32>(dx, dy)), 0.25);
        return TerritoryContour(owner, other, distance);
    }

    // Ramp path only where the CPU flagged an active capture neighborhood.
    let captures = vec4<u32>(capture_sample(cell), capture_sample(cell + side_x),
        capture_sample(cell + side_y), capture_sample(cell + side_x + side_y));
    let grown = capture_growth(captures);
    // Per-lane selects: GLSL ES 3.00 has no mix() for integer vectors.
    let before = vec4<u32>(
        select(owners.x, captures.x & 0xFFFFu, captures.x != 0u),
        select(owners.y, captures.y & 0xFFFFu, captures.y != 0u),
        select(owners.z, captures.z & 0xFFFFu, captures.z != 0u),
        select(owners.w, captures.w & 0xFFFFu, captures.w != 0u),
    );
    if all(owners == vec4<u32>(center_owner)) && all(grown >= vec4<f32>(1.0)) {
        return TerritoryContour(select(center_owner, 0u, center_owner == NO_LAND_OWNER), NO_LAND_OWNER, 99.0);
    }
    for (var i = 0; i < 8; i += 1) {
        let candidate = select(before[i & 3], owners[i & 3], i < 4);
        if candidate == NO_LAND_OWNER || candidate == owner || candidate == other {
            continue;
        }
        let mask = capture_mask(owners, before, grown, candidate);
        let score = dot(weights, mask);
        if score > best || (score == best && candidate < owner) {
            other = owner;
            next = best;
            owner = candidate;
            best = score;
        } else if score > next || (score == next && candidate < other) {
            other = candidate;
            next = score;
        }
    }
    if other == NO_LAND_OWNER {
        return TerritoryContour(select(owner, 0u, owner == NO_LAND_OWNER), other, 99.0);
    }

    // The shared contour is where the two coverages are equal. Convert the
    // difference to a tile distance so the fill and stroke use the same edge.
    let delta = capture_mask(owners, before, grown, owner) - capture_mask(owners, before, grown, other);
    let slope = 6.0 * offset * (1.0 - offset);
    let dx = dot(delta * support, vec4<f32>(-q.y, q.y, -p.y, p.y)) * slope.x;
    let dy = dot(delta * support, vec4<f32>(-q.x, -p.x, q.x, p.x)) * slope.y;
    let distance = (best - next) / max(length(vec2<f32>(dx, dy)), 0.25);
    return TerritoryContour(owner, other, distance);
}

fn relief_lit_color(color: vec3<f32>, gain: f32) -> vec3<f32> {
    if gain > 1.0 {
        // Cap brightness before an individual channel clips and shifts hue.
        let peak = max(color.r, max(color.g, color.b));
        return color * min(gain, 1.0 / max(peak, 0.001));
    }
    return color * gain;
}

const TERRITORY_SKINS: bool = true;

fn territory_fill(ground: vec3<f32>, owner: u32, light: f32, relief_light: f32, world: vec2<f32>, motif_pixels: f32, reveal: f32) -> vec3<f32> {
    if owner == 0u {
        return relief_lit_color(srgb_to_linear(ground), relief_light) * light;
    }

    let packed = owner_packed_color(owner);
    var albedo = packed_owner_albedo(packed);
    let saturation = globals.shader_params[__MAP_TERRITORY_SATURATION__].x;
    if saturation != 1.0 {
        let luma = dot(albedo, vec3<f32>(0.299, 0.587, 0.114));
        albedo = mix(vec3<f32>(luma), albedo, saturation);
    }

    let mode = (packed >> 24u) & 0xFFu;
    if mode == 1u {
        albedo *= ground;
    } else if mode == 2u {
        albedo = blend_overlay(ground, albedo);
    }
    let fill = mix(ground, albedo, select(globals.territory_opacity, 1.0, mode == 3u));
    let territory_light = relief_surface_gain(relief_light, globals.shader_params[__RELIEF_LIGHT_TERRITORY__].x);
    let lit = relief_lit_color(srgb_to_linear(fill), territory_light) * light;
    var skinned = lit;
    if TERRITORY_SKINS {
        skinned = apply_skin(lit, vec2<f32>(territory_light, light), owner, world, motif_pixels);
    }
    let mine = owner == u32(globals.my_player_id);
    let painted = skinned * select(1.0, globals.shader_params[__MAP_LOCAL_FILL__].x, mine);
    if mine && reveal < 1.0 {
        let bare = relief_lit_color(srgb_to_linear(ground), relief_light) * light;
        return mix(bare, painted, reveal);
    }
    return painted;
}

fn territory_border_color(owner: u32, darkness: f32) -> vec3<f32> {
    let shade = select(darkness, globals.shader_params[__MAP_LOCAL_BORDER__].x, owner == u32(globals.my_player_id));
    return srgb_to_linear(owner_albedo(owner)) * shade;
}

fn legacy_land_noise(cell: vec2<i32>) -> f32 {
    let p = vec2<u32>(cell);
    var hash = p.x * 374761393u + p.y * 668265263u;
    hash = (hash ^ (hash >> 16u)) * 0x85ebca6bu;
    hash = (hash ^ (hash >> 13u)) * 0xc2b2ae35u;
    hash = hash ^ (hash >> 16u);
    return f32(hash & 255u) / 255.0;
}

// Terrain texture G/B: elevation slope (steps per two tiles x 0.1), see cpu_prep.rs.
fn decode_gradient(packed: vec2<f32>) -> vec2<f32> {
    return packed * 4.0 - 2.0;
}

fn material_hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + vec3<f32>(33.33));
    return fract((q.x + q.y) * q.z);
}

// Skip bands once their features fall below the projected pixel footprint.
fn terrain_band(world: vec2<f32>, frequency: f32, pixel_world: f32) -> f32 {
    let fade = 1.0 - smoothstep(0.33, 0.85, frequency * pixel_world);
    if fade <= 0.0 {
        return 0.0;
    }
    let p = world * frequency;
    let corner = floor(p);
    let f = fract(p);
    let t = f * f * (3.0 - 2.0 * f);
    let a = mix(material_hash(corner), material_hash(corner + vec2<f32>(1.0, 0.0)), t.x);
    let b = mix(material_hash(corner + vec2<f32>(0.0, 1.0)), material_hash(corner + 1.0), t.x);
    return (mix(a, b, t.y) - 0.5) * fade;
}

// Warped multi-scale value noise makes continuous, irregular material patches.
fn terrain_organic(world: vec2<f32>, frequency: f32, pixel_world: f32) -> f32 {
    let warp_x = terrain_band(world + vec2<f32>(31.0, 19.0), frequency * 0.43, pixel_world);
    let warp_y = terrain_band(vec2<f32>(world.y, -world.x) + vec2<f32>(73.0, 41.0), frequency * 0.37, pixel_world);
    let warped = world + vec2<f32>(warp_x, warp_y) * (2.8 / frequency);
    let broad = terrain_band(warped, frequency * 0.72, pixel_world);
    let medium = terrain_band(warped + vec2<f32>(17.0, 53.0), frequency * 1.55, pixel_world);
    let fine = terrain_band(warped + vec2<f32>(89.0, 11.0), frequency * 3.1, pixel_world);
    return broad * 0.55 + medium * 0.30 + fine * 0.15;
}

fn plains_color(height: f32, noise: f32, openfrust: bool) -> vec3<f32> {
    let plains = select(globals.shader_params[__MAP_LAND_PLAINS__].rgb, vec3<f32>(149, 170, 89) / 255.0, openfrust);
    let green = max(0.0, plains.g - height * globals.shader_params[__MAP_LAND_PLAINS_SLOPE__].x);
    return vec3<f32>(plains.r, green, plains.b) + noise;
}

fn highlands_color(height: f32, plains_end: f32, noise: f32, openfrust: bool) -> vec3<f32> {
    let lift = max(0.0, height - plains_end) * globals.shader_params[__MAP_LAND_HIGHLANDS_SLOPE__].x;
    let base = select(globals.shader_params[__MAP_LAND_HIGHLANDS__].rgb, vec3<f32>(211, 196, 160) / 255.0, openfrust);
    let highlands = min(vec3<f32>(1.0), base + lift);
    return highlands + noise * globals.shader_params[__MAP_LAND_HIGHLANDS_NOISE__].x;
}

fn mountains_color(height_steps: f32, noise: f32, openfrust: bool) -> vec3<f32> {
    let base = select(globals.shader_params[__MAP_LAND_MOUNTAINS__].rgb, vec3<f32>(231.0 / 255.0), openfrust);
    let peaks = min(vec3<f32>(1.0), base + height_steps / 255.0);
    return peaks + noise * globals.shader_params[__MAP_LAND_MOUNTAINS_NOISE__].x;
}

struct LandMaterial {
    color: vec3<f32>,
    surface_layer: f32,
    snow: f32,
}

fn land_material(world: vec2<f32>, pixel_world: f32, magnitude: f32, noise: f32, relief: bool, openfrust: bool) -> LandMaterial {
    let plains_end = clamp(globals.shader_params[__MAP_LAND_PLAINS_LIMIT__].x, 1.0, 31.0);
    let highlands_end = clamp(globals.shader_params[__MAP_LAND_HIGHLANDS_LIMIT__].x, plains_end, 31.0);
    let mountain_end = clamp(globals.shader_params[__MAP_LAND_MOUNTAINS_LIMIT__].x, highlands_end, 31.0);
    let snow_color = globals.shader_params[__MAP_LAND_SNOW__].rgb;
    if !relief {
        if magnitude < plains_end {
            return LandMaterial(plains_color(magnitude, noise, false), 0.0, 0.0);
        }
        if magnitude < highlands_end {
            return LandMaterial(highlands_color(magnitude, plains_end, noise, false), 1.0, 0.0);
        }
        let snow = select(0.0, 1.0, magnitude >= mountain_end);
        return LandMaterial(mix(mountains_color(floor(magnitude * 0.5), noise, false), snow_color, snow), 2.0, snow);
    }

    // Reconstruct a material field from the baked map. Break up only its
    // transition bands with stable world-space variation, not tile patterns.
    let material_size = 2.0 * ceil(globals.map_size * 0.5);
    let height = textureSampleLevel(material_height_texture, skin_sampler, world / material_size, 0.0).r * 30.0;
    let plains_line = plains_end - 0.5;
    let mountain_line = highlands_end - 0.5;
    let snow_line = mountain_end - 0.5;
    let width = clamp(globals.shader_params[__MAP_LAND_MATERIAL_BLEND__].x, 0.1, 4.0);
    var transition_height = height;
    let terrain_edge = min(abs(height - plains_line), abs(height - mountain_line));
    let snow_edge = select(99.0, abs(height - snow_line), mountain_end < 31.0);
    if min(terrain_edge, snow_edge) < width + 0.6 {
        transition_height += 1.2 * terrain_band(world, 0.33, pixel_world);
    }
    let highlands_mix = smoothstep(plains_line - width, plains_line + width, transition_height);
    let mountains_mix = smoothstep(mountain_line - width, mountain_line + width, transition_height);
    let snow = select(0.0, smoothstep(snow_line - width, snow_line + width, transition_height), mountain_end < 31.0);
    var color = vec3<f32>(0.0);
    if snow < 1.0 {
        if highlands_mix < 1.0 && mountains_mix < 1.0 {
            color = plains_color(height, noise, openfrust);
        }
        if highlands_mix > 0.0 && mountains_mix < 1.0 {
            let hl = highlands_color(height, plains_end, noise, openfrust);
            color = select(hl, mix(color, hl, highlands_mix), highlands_mix < 1.0);
        }
        if mountains_mix > 0.0 {
            let mt = mountains_color(height * 0.5, noise, openfrust);
            color = select(mt, mix(color, mt, mountains_mix), mountains_mix < 1.0);
        }
    }
    return LandMaterial(mix(color, snow_color, snow), highlands_mix + mountains_mix, snow);
}

fn sample_surface(layer: i32, uv: vec2<f32>, mip: f32) -> vec3<f32> {
    switch layer {
        case 0: { return textureSampleLevel(surface_grass, surface_sampler, uv, mip).rgb; }
        case 1: { return textureSampleLevel(surface_earth, surface_sampler, uv, mip).rgb; }
        case 2: {
            let rock_uv = uv * vec2<f32>(0.65, 0.78);
            return textureSampleLevel(surface_rock, surface_sampler, rock_uv, mip).rgb;
        }
        default: { return textureSampleLevel(surface_forest_floor, surface_sampler, uv, mip).rgb; }
    }
}

fn detail_mip(footprint: f32) -> f32 {
    let sharpness = clamp(globals.shader_params[__MAP_TEXTURE_SHARPNESS__].x, -1.5, 1.5);
    return max(0.0, log2(max(footprint, 0.001)) - sharpness);
}

fn close_texture_style(style: i32, uv: vec2<f32>, footprint: f32) -> f32 {
    let scale = clamp(globals.shader_params[__MAP_TEXTURE_CLOSE_SCALE__].x, 0.5, 7.0);
    let fine = uv * scale;
    let pixels = footprint * scale;
    let mip = detail_mip(pixels);
    switch style {
        case 1: {
            let blade = textureSampleLevel(surface_grass, surface_sampler, fine, mip).a;
            return (blade * 255.0 - 128.0) / 127.0 * 0.82;
        }
        case 2: {
            let chip = textureSampleLevel(surface_earth, surface_sampler, fine, mip).a;
            return (chip * 255.0 - 128.0) / 127.0 * 0.72;
        }
        case 3: {
            // The rock texture's alpha carries the baked, irregular canopy relief.
            let canopy = textureSampleLevel(surface_rock, surface_sampler, fine * 0.45, detail_mip(pixels * 0.45)).a;
            return (canopy * 255.0 - 128.0) / 127.0 - 0.045;
        }
        case 4: {
            let strata = sample_surface(2, fine * 0.45, detail_mip(pixels * 0.45));
            let bumps = (strata * 255.0 - 128.0) / 127.0;
            return dot(bumps, vec3<f32>(-0.24, -0.24, 0.72));
        }
        case 5: {
            let moss = textureSampleLevel(surface_forest_floor, surface_sampler, fine * 0.8, detail_mip(pixels * 0.8)).a;
            return (moss * 255.0 - 128.0) / 127.0 * 0.88;
        }
        case 6: {
            let offset = terrain_band(fine, 1.4, pixels / 256.0);
            let phase = (fine.y * 11.0 + fine.x * 2.0 + 2.8 * offset) * 6.283185;
            let visible = 1.0 - smoothstep(0.25, 0.55, pixels * 11.0 / 256.0);
            return sin(phase) * 0.24 * visible;
        }
        case 7: {
            let shale_uv = vec2<f32>(fine.x + fine.y * 0.25, fine.y * 0.62);
            let footprint = pixels / 256.0;
            let breakup = terrain_organic(shale_uv, 3.4, footprint);
            let shards = sample_surface(2, (shale_uv + vec2<f32>(breakup, -0.55 * breakup)) * vec2<f32>(0.72, 0.88), detail_mip(pixels * 0.62));
            let relief = dot((shards * 255.0 - 128.0) / 127.0, vec3<f32>(-0.24, -0.16, 0.78));
            let fissures = 1.0 - smoothstep(0.025, 0.12, abs(breakup + 0.06));
            let loose = relief + breakup * 0.32;
            return sign(loose) * sqrt(abs(loose)) * 0.52 - fissures * 0.12;
        }
        case 8: {
            let litter = sample_surface(3, fine * vec2<f32>(0.72, 0.58), detail_mip(pixels * 0.65));
            let relief = (litter * 255.0 - 128.0) / 127.0;
            return dot(relief, vec3<f32>(-0.24, -0.16, 0.78));
        }
        default: { return 0.0; }
    }
}

fn close_surface_contrast(uv: vec2<f32>, footprint: f32, material: f32, zone: f32) -> f32 {
    let dry = smoothstep(0.25, 1.0, material);
    let forest = clamp(globals.shader_params[__MAP_TEXTURE_FOREST_COVER__].x, 0.0, 1.0);
    let forest_line = 0.28 - 0.49 * forest;
    let canopy = smoothstep(forest_line, forest_line + 0.18, zone) * smoothstep(0.0, 0.1, forest)
        * (1.0 - smoothstep(0.08, 0.25, material));
    let bare_field = terrain_band(uv, 1.35, footprint / 256.0);
    let bare_patches = smoothstep(-0.12, 0.18, bare_field);
    let bare = mix(0.12 + 0.22 * bare_patches, 0.92, dry);
    let open_ground = 1.0 - canopy;
    var detail = 0.0;
    let grass_w = open_ground * (1.0 - bare);
    if grass_w > 0.005 {
        detail += close_texture_style(1, uv, footprint) * grass_w;
    }
    let dirt_w = open_ground * bare;
    if dirt_w > 0.005 {
        detail += close_texture_style(2, uv, footprint) * dirt_w;
    }
    if canopy > 0.0 {
        let moss_weight = mix(0.18, 0.40, smoothstep(-0.20, 0.20, zone));
        let litter_weight = 0.26;
        let canopy_weight = 1.0 - moss_weight - litter_weight;
        detail += canopy * (
            close_texture_style(3, uv, footprint) * canopy_weight
                + close_texture_style(5, uv, footprint) * moss_weight
                + close_texture_style(8, uv, footprint) * litter_weight
        );
    }
    return clamp(detail, -0.30, 0.32);
}

fn surface_detail_gain(world: vec2<f32>, pixel_world: f32, gradient: vec2<f32>, material: f32, snow: f32, shoreline: f32, amount: f32) -> f32 {
    let patch_fade = 1.0 - smoothstep(0.32, 0.85, pixel_world);
    if patch_fade <= 0.0 {
        return 1.0;
    }
    let preview = i32(globals.shader_params[__MAP_TEXTURE_PREVIEW__].x);
    let contrast_strength = clamp(globals.shader_params[__MAP_TEXTURE_CONTRAST__].x, 0.0, 2.5);
    let scale = clamp(globals.shader_params[__MAP_TEXTURE_SCALE__].x, 0.04, 0.45);
    let footprint = pixel_world * scale * f32(textureDimensions(surface_grass).x);
    // Clearings survive farther out than individual blades. Fix their positions in the world.
    let frequency = 1.0 / clamp(globals.shader_params[__MAP_TEXTURE_ZONE_SIZE__].x, 4.0, 64.0);
    let zone = terrain_band(world, frequency, 0.0);
    let grass = 1.0 - smoothstep(0.25, 1.3, material);
    let patch_light = zone * grass * 0.14 * patch_fade;
    let fade = 1.0 - smoothstep(0.08, 0.27, pixel_world);
    if fade <= 0.0 && preview == 0 {
        return 1.0 + patch_light * amount;
    }
    let slope = length(decode_gradient(gradient));
    // Highland faces expose rock while the gentler foot of the same slope keeps its soil.
    let exposed = smoothstep(0.20, 0.70, slope) * smoothstep(0.20, 1.0, material);
    let layer = mix(material, 2.0, exposed * 0.85);
    // Smooth offsets in both axes change the local spacing and direction without texture seams.
    let across = terrain_band(vec2<f32>(world.y, -world.x) + vec2<f32>(51.0, 93.0), frequency * 1.31, 0.0);
    let warp = clamp(globals.shader_params[__MAP_TEXTURE_WARP__].x, 0.0, 2.0);
    let uv = (world + vec2<f32>(5.0 * zone, 4.3 * across) * warp) * scale;
    if preview != 0 {
        let detail = close_texture_style(preview, uv, footprint);
        return 1.0 + clamp(detail * contrast_strength, -0.65, 0.7) * patch_fade * amount;
    }
    var close_weight = 0.0;
    var close_detail = 0.0;
    let cutoff = 1.0 / clamp(globals.shader_params[__MAP_TEXTURE_CLOSE_ZOOM__].x, 6.0, 80.0);
    if globals.shader_params[__MAP_RELIEF_CLOSE_MATERIALS__].x > 0.5 && pixel_world < cutoff && snow < 1.0 {
        let close_fade = (1.0 - smoothstep(cutoff * 0.36, cutoff, pixel_world)) * (1.0 - snow);
        let styles = vec3<i32>(
            i32(globals.shader_params[__MAP_TEXTURE_PLAINS__].x),
            i32(globals.shader_params[__MAP_TEXTURE_HIGHLANDS__].x),
            i32(globals.shader_params[__MAP_TEXTURE_MOUNTAINS__].x)
        );
        if any(styles != vec3<i32>(0)) {
            // At a seam, only the two adjacent terrain classes contribute.
            let weights = max(vec3<f32>(0.0), 1.0 - abs(vec3<f32>(0.0, 1.0, 2.0) - material));
            for (var i = 0; i < 3; i += 1) {
                if styles[i] != 0 && weights[i] > 0.0 {
                    close_weight += weights[i];
                    close_detail += close_texture_style(styles[i], uv, footprint) * weights[i];
                }
            }
        }
        let remaining = 1.0 - close_weight;
        let sand_weight = remaining * clamp(shoreline, 0.0, 1.0) * 0.72;
        let terrain_weight = remaining - sand_weight;
        let rock_mix = smoothstep(1.0, 1.65, layer);
        let auto_weight = terrain_weight * (1.0 - rock_mix);
        let rock_weight = terrain_weight * rock_mix;
        if auto_weight > 0.0 {
            close_detail += close_surface_contrast(uv, footprint, layer, zone) * auto_weight;
        }
        if rock_weight > 0.0 {
            let strata_mix = smoothstep(1.10, 1.90, material);
            var rock_detail = 0.0;
            if strata_mix > 0.95 {
                rock_detail = close_texture_style(4, uv, footprint);
            } else if strata_mix < 0.05 {
                rock_detail = close_texture_style(7, uv, footprint);
            } else {
                rock_detail = mix(
                    close_texture_style(7, uv, footprint),
                    close_texture_style(4, uv, footprint),
                    strata_mix
                );
            }
            close_detail += rock_detail * rock_weight;
        }
        if sand_weight > 0.0 {
            close_detail += close_texture_style(6, uv, footprint) * sand_weight;
        }
        close_weight = (close_weight + auto_weight + rock_weight + sand_weight) * close_fade;
        close_detail *= close_fade;
    }
    if close_weight >= 1.0 {
        return 1.0 + (patch_light + clamp(close_detail * contrast_strength, -0.65, 0.7)) * amount;
    }
    let first = i32(floor(layer));
    let blend = fract(layer);
    let mip = log2(max(1.0, footprint));
    var detail = sample_surface(first, uv, mip);
    if blend > 0.01 && first < 2 {
        detail = mix(detail, sample_surface(first + 1, uv, mip), smoothstep(0.01, 0.99, blend));
    }
    let perturbation = (detail * 255.0 - 128.0) / 127.0;
    let normal_light = dot(perturbation.xy, vec2<f32>(-0.5, -0.5));
    let sunlight = clamp(globals.shader_params[__RELIEF_LIGHT_AMOUNT__].x, 0.0, 1.0);
    let contrast = clamp(perturbation.z * 1.10 + normal_light * 0.62 * sunlight, -0.31, 0.32);
    let density = mix(1.0, mix(0.32, 1.10, smoothstep(-0.30, 0.24, zone)), grass);
    let fine = contrast * density * fade * (1.0 - close_weight) + close_detail;
    return 1.0 + (patch_light + clamp(fine * contrast_strength, -0.65, 0.7)) * amount;
}

fn classic_water_color(tile: u32) -> vec3<f32> {
    let ocean = globals.shader_params[__MAP_WATER_SHALLOW__].rgb;
    if (tile & 0x20u) != 0u {
        let depth = min(
            f32(tile & 0x1Fu) * globals.shader_params[__MAP_WATER_DEPTH_SCALE__].x,
            globals.shader_params[__MAP_WATER_DEPTH_CAP__].x
        );
        return max(vec3<f32>(0.0), ocean - vec3<f32>(depth / 255.0)) * globals.shader_params[__MAP_WATER_BRIGHTNESS__].x;
    }
    let inland = globals.shader_params[__MAP_WATER_INLAND__].rgb * globals.shader_params[__MAP_WATER_INLAND_BRIGHTNESS__].x;
    let inland_mix = clamp(globals.shader_params[__MAP_WATER_INLAND_STRENGTH__].x, 0.0, 1.0);
    return mix(ocean, inland, inland_mix);
}

// A partially covered land texel takes its water color from the wet side of the bank.
fn shore_water_tile(cell: vec2<i32>, local_pos: vec2<f32>) -> u32 {
    // Vector conditions lower to mix(), which GLSL ES 3.00 lacks for integers.
    let side = vec2<i32>(select(-1, 1, local_pos.x >= 0.0), select(-1, 1, local_pos.y >= 0.0));
    var first = vec2<i32>(0, side.y);
    if abs(local_pos.x) >= abs(local_pos.y) {
        first = vec2<i32>(side.x, 0);
    }
    var tile = get_cell_terrain(cell + first);
    if (tile & 0x80u) != 0u {
        tile = get_cell_terrain(cell + side - first);
    }
    if (tile & 0x80u) != 0u {
        tile = get_cell_terrain(cell + side);
    }
    return select(tile, 0x20u, (tile & 0x80u) != 0u);
}

fn relief_water_color(world: vec2<f32>, pixel_world: f32, shore: f32, tile: u32, openfrust: bool) -> vec3<f32> {
    let depth = max(0.0, -shore);
    let shore_color = select(globals.shader_params[__MAP_WATER_SHORE__].rgb, vec3<f32>(89, 188, 203) / 255.0, openfrust);
    let shore_strength = globals.shader_params[__MAP_WATER_SHORE_STRENGTH__].x;
    let shore_width = globals.shader_params[__MAP_WATER_SHORE_WIDTH__].x;
    let t = globals.relief_water_time;
    var water = classic_water_color(tile);
    if openfrust {
        let deep = vec3<f32>(25, 80, 132) / 255.0;
        let ocean = (tile & 0x20u) != 0u;
        let coastal = mix(shore_color, deep, smoothstep(0.3, 10.0, depth));
        water = select(mix(shore_color, deep, 0.27), coastal, ocean);
    }
    if shore_width > 0.0 && shore_strength > 0.0 && depth < 6.0 * shore_width {
        let ripple = terrain_band(world + vec2<f32>(t * 0.28, -t * 0.12), 0.22, pixel_world);
        let band = 1.0 - smoothstep(0.0, shore_width * (3.0 + ripple), depth);
        water = mix(water, shore_color, clamp(band * shore_strength, 0.0, 1.0));
    }

    let foam_fade = 1.0 - smoothstep(0.42, 1.15, pixel_world);
    if depth < 1.6 && foam_fade > 0.0 && shore_strength > 0.0 && shore_width > 0.0 {
        // OpenFrust's river probe: water with no open sea three tiles out in
        // any direction is a river or strait, and gets no surf.
        let cell = vec2<i32>(floor(world));
        let open = max(
            max(relief_water_depth(cell + vec2<i32>(3, 0)), relief_water_depth(cell - vec2<i32>(3, 0))),
            max(relief_water_depth(cell + vec2<i32>(0, 3)), relief_water_depth(cell - vec2<i32>(0, 3)))
        );
        let surf = smoothstep(1.0, 4.0, open);
        // A pulsing, noise-broken surf line instead of a regular stripe.
        let edge = 0.45 + 0.35 * (sin(t * 1.5) * 0.5 + 0.5)
            + 0.9 * terrain_band(world + vec2<f32>(t * 0.35, -t * 0.2), 0.9, pixel_world);
        let foam = (1.0 - smoothstep(edge, edge + 0.45, depth)) * foam_fade * surf;
        let foam_color = select(mix(shore_color, vec3<f32>(1.0), 0.4), vec3<f32>(0.955, 0.978, 1.0), openfrust);
        water = mix(water, foam_color, clamp(foam * shore_strength * 0.55, 0.0, 1.0));
    }
    return water;
}

// Water depth in tiles from the signed shore field; 16 means open sea.
fn relief_water_depth(cell: vec2<i32>) -> f32 {
    if any(cell < vec2<i32>(0)) || any(cell >= vec2<i32>(globals.map_size)) {
        return 16.0;
    }
    return max(0.0, 128.0 - textureLoad(terrain_texture, cell, 0).w * 255.0) / 8.0;
}

const GENERATE_RELIEF: bool = true;
const SURFACE_DETAIL: bool = true;

fn shade_map(in: VertexOutput) -> vec3<f32> {
    let world_x = in.world.x;
    let world_y = in.world.y;
    let world_per_pixel = fwidth(in.world);
    let pixel_world = max(world_per_pixel.x, world_per_pixel.y);

    var cell_hex = world_to_hex(vec2<f32>(world_x, world_y));

    let cell_x = cell_hex.x;
    let cell_y = cell_hex.y;

    if cell_x < 0 || cell_y < 0 || cell_x >= i32(globals.map_size.x) || cell_y >= i32(globals.map_size.y) {
        return srgb_to_linear(globals.shader_params[__MAP_BACKDROP__].rgb);
    }

    let hex_center = hex_to_world(cell_hex);
    let local_pos = vec2<f32>(world_x, world_y) - hex_center;

    let pixel_coords = vec2<i32>(cell_x, cell_y);
    let terrain_rgba = textureLoad(terrain_texture, pixel_coords, 0);
    let terrain_byte = u32(terrain_rgba.x * 255.0 + 0.5);
    let owner_packed = textureLoad(owner_texture, pixel_coords, 0).x;
    let tile_owner = owner_packed & 0xFFFFu;
    let is_land = (terrain_byte & 0x80u) != 0u;
    let mag_raw = terrain_byte & 0x1Fu;

    // Impassable terrain blends seamlessly with the backdrop outside the map.
    if is_land && mag_raw == 31u {
        return srgb_to_linear(globals.shader_params[__MAP_BACKDROP__].rgb);
    }

    var ability_flash = false;
    var flash_val = 0.0;
    if is_land && tile_owner > 0u && (globals.effect_shockwave > 0.0 || globals.effect_breathe > 0.0 || globals.effect_heartbeat > 0.0) {
        let flash = tile_flash(pixel_coords);
        ability_flash = flash.y > 0.5;
        flash_val = flash.x;
    }
    if globals.preview_effect == 2.0 && tile_owner == u32(globals.my_player_id) {
        flash_val = max(flash_val, 1.0 - globals.preview_phase);
    }

    var terrain_color = vec4<f32>(0.0);
    var normal = vec3<f32>(0.0, 0.0, 1.0);
    let is_specular = globals.shader_params[__MAP_SPECULAR_ENABLED__].x > 0.5;
    let mag_center = f32(mag_raw);
    let relief = in.relief_light_elevation.y >= 0.0;
    let authored_land = globals.shader_params[__MAP_PETEN_CANOPY__].x > 0.5;
    let generated_relief = GENERATE_RELIEF && relief && !authored_land;
    let openfrust = generated_relief && globals.shader_params[__MAP_RELIEF_PALETTE__].x >= 0.5;
    var gradient = terrain_rgba.yz;
    let coarse_shore = (terrain_rgba.w * 255.0 - 128.0) / 8.0;
    var shore_distance = select(select(-16.0, coarse_shore, generated_relief), 16.0, is_land);
    var land_coverage = select(0.0, 1.0, is_land);

    if generated_relief {
        let skip_deep_ocean = !is_land && coarse_shore < -3.5;
        let skip_macro_interior = is_land && coarse_shore > 2.5 && pixel_world >= 3.0 && !is_specular && globals.shader_params[__MAP_DIFFUSE_ENABLED__].x <= 0.5;
        if !skip_deep_ocean && !skip_macro_interior {
            // The tile ID in R stays discrete. Linear filtering of GBA supplies
            // visual normals and a continuous bank on both sides of the mask.
            let surface = textureSampleLevel(terrain_texture, skin_sampler, in.world / globals.map_size, 0.0);
            gradient = surface.yz;
            shore_distance = (surface.w * 255.0 - 128.0) / 8.0;
            let distance_to_bank = abs(shore_distance);
            let bank_detail = 1.0 - smoothstep(0.18, 0.55, pixel_world);
            if distance_to_bank < 1.4 && bank_detail > 0.0 {
                // Keep the edge fixed in world space and the shift below a fraction of a tile.
                let edge_weight = 1.0 - smoothstep(0.2, 1.4, distance_to_bank);
                shore_distance += 0.30 * terrain_band(in.world, 0.72, pixel_world) * edge_weight * bank_detail;
            }
            let aa = clamp(pixel_world * 0.7, 0.065, 0.65);
            land_coverage = smoothstep(-aa, aa, shore_distance);
        }
    }
    let paint_land = is_land || land_coverage > 0.0;
    let has_border = ((owner_packed >> 24u) & 1u) != 0u;
    let has_water_neighbor = ((owner_packed >> 25u) & 1u) != 0u;
    var contour = TerritoryContour(select(0u, tile_owner, is_land), NO_LAND_OWNER, 99.0);
    let capture_near = (owner_packed & CAPTURE_NEAR_BIT) != 0u;
    if paint_land && (has_border || capture_near || !is_land) {
        contour = territory_contour(pixel_coords, local_pos, owner_packed);
    }
    // Only change presentation. Mask both sides of the AA seam, including the
    // sliver of local colour drawn on unclaimed land outside the footprint.
    var deploy_fill = 1.0;
    var deploy_rim = 0.0;
    let local_id = u32(globals.my_player_id);
    if globals.deploy_reveal.w > 0.0 && (contour.owner == local_id || contour.other == local_id) {
        let wave = globals.deploy_reveal;
        deploy_fill = 0.0;
        if wave.z > 0.0 {
            let delta = in.world - wave.xy;
            let warp = 0.14 * sin(dot(delta, vec2<f32>(2.2, 1.7)) + wave.w * 31.0)
                     + 0.09 * sin(dot(delta, vec2<f32>(-3.1, 2.5)) + wave.w * 13.0);
            let behind = wave.z - length(delta) - warp;
            let feather = clamp(pixel_world * 0.85, 0.24, 0.54);
            deploy_fill = smoothstep(-feather, feather, behind) * smoothstep(0.0, 0.56, wave.z);
            deploy_rim = deploy_fill * (1.0 - smoothstep(0.0, 0.72, behind));
        }
        if deploy_fill <= 0.0 {
            if contour.owner == local_id { contour.owner = 0u; }
            if contour.other == local_id { contour.other = 0u; }
        }
    }
    let owner_id = contour.owner;
    let contour_aa = clamp(pixel_world * 0.5, 0.001, 0.35);
    let main_coverage = smoothstep(-contour_aa, contour_aa, contour.distance);
    if owner_id != tile_owner {
        flash_val = 0.0;
    }

    var surface_layer = 1.0;
    var snow_cover = 0.0;
    var shoreline_mix = 0.0;
    if paint_land {
        var land_noise: f32;
        if generated_relief {
            // Sub-tile variation keeps the old palette without a grid of color squares.
            land_noise = terrain_band(in.world, 1.2, pixel_world) * 0.55;
        } else {
            land_noise = legacy_land_noise(pixel_coords) - 0.5;
        }
        let noise_offset = land_noise * globals.shader_params[__MAP_LAND_NOISE__].x;

        var bank = select(0.0, 1.0, !is_land || (terrain_byte & 0x40u) != 0u);
        if generated_relief {
            // Use the same distance for the dry bank, coverage and shallows.
            bank = 1.0 - smoothstep(0.08, 1.25, shore_distance);
            shoreline_mix = bank;
        }
        if bank < 1.0 {
            let land = land_material(in.world, pixel_world, mag_center, noise_offset, generated_relief, openfrust);
            terrain_color = vec4<f32>(land.color, 1.0);
            surface_layer = land.surface_layer;
            snow_cover = land.snow;
        }
        if bank > 0.0 {
            let base = select(globals.shader_params[__MAP_LAND_SHORE__].rgb, vec3<f32>(231, 231, 203) / 255.0, openfrust);
            let bank_color = base + noise_offset * 0.5;
            terrain_color = vec4<f32>(mix(terrain_color.rgb, bank_color, bank), 1.0);
            surface_layer = mix(surface_layer, 1.0, bank);
            snow_cover *= 1.0 - bank;
        }

    } else if !generated_relief {
        terrain_color = vec4<f32>(classic_water_color(terrain_byte), 1.0);
    }

    if land_coverage > 0.0 && globals.shader_params[__MAP_RELIEF_ENABLED__].x > 0.5 {
        let normal_scale = globals.shader_params[__MAP_LAND_NORMAL_SCALE__].x / 0.1;
        normal = normalize(vec3<f32>(-decode_gradient(gradient) * (normal_scale * land_coverage), 1.0));
    }

    // The unlit terrain and territory palette are in sRGB. Lighting is linear.
    var base_srgb = clamp(terrain_color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));

    if is_land && authored_land {
        if globals.shader_params[__MAP_PETEN_CANOPY__].y > 0.5 {
            let chunk_size = globals.map_size / vec2<f32>(2.0, 2.0);
            let chunk_index = min(
                vec2<u32>(in.world / chunk_size),
                vec2<u32>(1u, 1u)
            );
            let local_uv = (in.world - vec2<f32>(chunk_index) * chunk_size) / chunk_size;
            let chunk = chunk_index.y * 2u + chunk_index.x;
            if chunk == 0u {
                base_srgb = textureSampleLevel(terrain_tile_0_texture, skin_sampler, local_uv, 0.0).rgb;
            } else if chunk == 1u {
                base_srgb = textureSampleLevel(terrain_tile_1_texture, skin_sampler, local_uv, 0.0).rgb;
            } else if chunk == 2u {
                base_srgb = textureSampleLevel(terrain_tile_2_texture, skin_sampler, local_uv, 0.0).rgb;
            } else {
                base_srgb = textureSampleLevel(terrain_tile_3_texture, skin_sampler, local_uv, 0.0).rgb;
            }
        } else {
            base_srgb = textureSampleLevel(
                terrain_art_texture,
                skin_sampler,
                in.world / globals.map_size,
                0.0
            ).rgb;
        }
    }
    var base_color: vec3<f32>;
    if !paint_land {
        base_color = srgb_to_linear(base_srgb);
    }

    if !is_land && !generated_relief {
        let relief_ocean = relief && (terrain_byte & 0x20u) != 0u;
        let shore_strength = globals.shader_params[__MAP_WATER_SHORE_STRENGTH__].x;
        if shore_strength > 0.0001 {
            let shore_width_scale = select(1.0, 1.7, relief_ocean);
            let shore = clamp(
                ocean_shore_edge(cell_hex, local_pos, shore_width_scale) * shore_strength,
                0.0,
                1.0
            );
            let shore_color = srgb_to_linear(globals.shader_params[__MAP_WATER_SHORE__].rgb);
            base_color = mix(base_color, shore_color, shore);
            if relief_ocean && shore > 0.0 {
                let detail = 1.0 - smoothstep(0.45, 1.25, max(world_per_pixel.x, world_per_pixel.y));
                if detail > 0.0 {
                    let bend = sin(dot(in.world, vec2<f32>(-0.35, 0.57)));
                    let crest = sin(dot(in.world, vec2<f32>(0.71, 0.42)) + 1.8 * bend - globals.relief_water_time * 1.6);
                    let foam = smoothstep(-0.02, 0.85, crest) * shore * detail;
                    base_color = mix(base_color, mix(shore_color, vec3<f32>(1.0), 0.4), foam * 0.40);
                }
            }
        }
    }

    var terrain_light = 1.0;
    // ── Peak/Valley Elevation Shading (optional Dev Tools toggle) ──
    if is_land && globals.shader_params[__MAP_RELIEF_ENABLED__].x > 0.5 {
        let height_factor = select(mag_center / 32.0, in.relief_light_elevation.y, generated_relief);
        let elevation_shading = globals.shader_params[__MAP_LAND_RELIEF_BASE__].x + globals.shader_params[__MAP_LAND_RELIEF_GAIN__].x * height_factor;
        terrain_light = elevation_shading;
    }
    var relief_light = 1.0;
    if relief && land_coverage > 0.0 {
        relief_light = in.relief_light_elevation.x;
        if generated_relief {
            let detail = relief_detail_weight(pixel_world);
            if detail > 0.0 {
                relief_light += relief_detail_delta(gradient, detail);
            }
        }
        let amount = select(1.0, globals.shader_params[__RELIEF_LIGHT_CAMPAIGN_ART__].x, authored_land);
        relief_light = relief_surface_gain(relief_light, amount);
    }

    var burn_age = -1.0;
    if paint_land {
        let motif_pixels = 10.0 / max(pixel_world, 0.001);
        base_color = territory_fill(base_srgb, owner_id, terrain_light, relief_light, in.world, motif_pixels, deploy_fill);
        if contour.distance < contour_aa {
            let neighbour_fill = territory_fill(base_srgb, contour.other, terrain_light, relief_light, in.world, motif_pixels, deploy_fill);
            base_color = mix(neighbour_fill, base_color, main_coverage);
        }
        if owner_id == local_id && deploy_rim > 0.0 {
            base_color = mix(base_color, vec3<f32>(1.0, 0.62, 0.19), 0.42 * deploy_rim);
        }
        if globals.attack_burn.z > 0.0 && is_land && owner_id == tile_owner {
            burn_age = attack_burn_age(pixel_coords, owner_id == local_id);
        }
        if burn_age >= 0.0 {
            // Live ember, soot that clears, and cooling cracks on freshly taken ground.
            let a = burn_age;
            let heat = globals.attack_burn.w;
            let seed = globals.attack_burn.z;
            let n = terrain_band(in.world + vec2<f32>(seed * 13.0, globals.time * 0.35), 1.6, 0.0) + 0.5;
            let n2 = terrain_band(in.world + vec2<f32>(-seed * 7.0, 3.0), 3.4, 0.0) + 0.5;
            let soot = smoothstep(0.06, 0.3, a) * (1.0 - smoothstep(1.0, 2.0, a)) * (0.55 + 0.45 * n);
            base_color = base_color * (1.0 - min(0.45 * heat, 0.6) * soot);
            let ember = (1.0 - smoothstep(0.04, 0.32, a)) * (0.7 + 0.3 * n);
            let crack = (1.0 - smoothstep(0.0, 0.07, abs(n2 - 0.5))) * smoothstep(0.08, 0.2, a) * (1.0 - smoothstep(0.25, 1.1, a));
            base_color = mix(base_color, vec3<f32>(1.0, 0.42, 0.08), clamp(0.55 * ember * heat + 0.7 * crack, 0.0, 0.8));
        }
        let detail_amount = globals.shader_params[__MAP_RELIEF_SURFACE_DETAIL__].x;
        if SURFACE_DETAIL && generated_relief && detail_amount > 0.0 && pixel_world < 0.85 {
            let gain = surface_detail_gain(in.world, pixel_world, gradient, surface_layer, snow_cover, shoreline_mix, detail_amount);
            base_color = relief_lit_color(base_color, gain);
        }
    }

    if owner_id > 0u && paint_land {
        // ── Skill-only pulse on the ability's marked tile ──
        if (globals.effect_heartbeat > 0.0 && ability_flash && flash_val > 0.0) {
            let heartbeat = globals.shader_params[__MAP_HEARTBEAT_BASE__].x + globals.shader_params[__MAP_HEARTBEAT_AMOUNT__].x * sin(globals.time * globals.shader_params[__MAP_HEARTBEAT_RATE__].x + f32(owner_id) * globals.shader_params[__MAP_HEARTBEAT_PHASE__].x);
            base_color = base_color * mix(1.0, heartbeat, flash_val);
        }

        // Pointed-at territory: a gentle lift.
        if owner_id == u32(globals.dialog_border.z) {
            base_color = mix(base_color, vec3<f32>(1.0), 0.07);
        }

        // ── Dialog Terms Interior Shimmer (requesting entity glows softly) ──
        if globals.dialog_border.x > 0.0 && owner_id == u32(globals.dialog_border.x) {
            let dialog_time = select(globals.time, globals.preview_time, globals.preview_effect == 7.0);
            let intro = 1.0 - smoothstep_safe(0.0, globals.shader_params[__MAP_DIALOG_INTRO_DURATION__].x, globals.dialog_border.y);
            let shimmer = sin((world_x + world_y) * globals.shader_params[__MAP_DIALOG_INTERIOR_SPATIAL__].x - dialog_time * globals.shader_params[__MAP_DIALOG_INTERIOR_RATE__].x) * 0.5 + 0.5;
            let wash = globals.shader_params[__MAP_DIALOG_INTERIOR_BASE__].x + globals.shader_params[__MAP_DIALOG_INTERIOR_SHIMMER__].x * shimmer + intro * globals.shader_params[__MAP_DIALOG_INTERIOR_INTRO__].x;
            base_color = mix(base_color, globals.shader_params[__MAP_DIALOG_COLOR__].rgb, clamp(wash, 0.0, globals.shader_params[__MAP_DIALOG_INTERIOR_MAX__].x));
        }

        // Conquest shockwave flash on interior. Hero tints (flags from player_skin_styles):
        // "against the odds" conquests flash inverted; a mountain-cost hero's mountain
        // conquests flash amber. Both fade to the owner's colour with the flash.
        if flash_val > 0.0 && globals.effect_shockwave > 0.0 {
            let shockwave = flash_val * globals.effect_shockwave;
            let albedo_linear = srgb_to_linear(owner_albedo(owner_id));
            var flash_tint = globals.shader_params[__MAP_CONQUEST_FLASH_COLOR__].rgb;
            if owner_id < 256u && player_skin_styles.styles[owner_id].y > 0.5 {
                flash_tint = vec3<f32>(1.0, 1.0, 1.0) - albedo_linear;
            }
            let mountain = mag_center >= globals.shader_params[__MAP_LAND_HIGHLANDS_LIMIT__].x;
            if owner_id < 256u && player_skin_styles.styles[owner_id].z > 0.5 && mountain {
                flash_tint = globals.shader_params[__MAP_CONQUEST_MOUNTAIN_COLOR__].rgb;
            }
            let flash_color = mix(flash_tint, albedo_linear, 1.0 - flash_val);
            base_color = mix(base_color, flash_color, shockwave * globals.shader_params[__MAP_CONQUEST_INTERIOR_FLASH__].x);
            // Sparse sparks or petals on newly captured cells, below the outline.
            if TERRITORY_SKINS && globals.relief_water_time > 0.0 && owner_id < 256u
                && owner_id == tile_owner && !ability_flash && pixel_world < 0.25 {
                let skin = player_skin_styles.styles[owner_id].x;
                if skin == 26.0 || skin == 30.0 {
                    let seed = material_hash(hex_center);
                    let age = 1.0 - flash_val;
                    let petal = skin == 30.0;
                    let pos = vec2<f32>((seed - 0.5) * 0.46 + sin(age * 5.0) * 0.07, (age - 0.5) * select(-0.6, 0.5, petal));
                    let d = local_pos - pos;
                    let dist = length(vec2<f32>(d.x + d.y * 0.45, d.y * 0.6));
                    let fleck = 1.0 - smoothstep(0.055, 0.1 + pixel_world * 0.45, dist);
                    let tint = select(vec3<f32>(1.0, 0.22, 0.025), vec3<f32>(1.0, 0.58, 0.76), petal);
                    let strength = smoothstep(0.52, 0.8, seed) * smoothstep(0.0, 0.2, age) * shockwave
                        * clamp(globals.shader_params[__MAP_SKIN_OPACITY__].x * 0.01, 0.0, 1.0);
                    base_color = mix(base_color, tint, fleck * strength);
                }
            }
        }
    }

    var is_border = false;
    var is_green_border = false;
    var border_t = 0.0;
    var min_border_dist = 99.0;
    var is_shore_edge = false;
    var min_shore_dist = 99.0;

    var alliance_slot = vec4<f32>(0.0);
    var alliance_radius_signed = 0.0;
    if globals.alliance_count > 0.0 && owner_id > 0u && paint_land {
        let alliance_n = min(i32(globals.alliance_count), 4);
        for (var ai = 0; ai < alliance_n; ai = ai + 1) {
            let slot = globals.alliance_celebration_slots[ai];
            if slot.x > 0.0 && u32(round(slot.x)) == owner_id {
                alliance_slot = slot;
                alliance_radius_signed = alliance_slot_radius(ai);
                break;
            }
        }
    }

    var thickness = globals.border_thickness;
    let border_darkness = globals.border_darkness;
    let shore_thickness = globals.shore_thickness;
    let shore_darkness = globals.shore_darkness;
    if generated_relief && is_land && shore_distance < shore_thickness {
        is_shore_edge = true;
        min_shore_dist = max(0.0, shore_distance);
    }

    // Skill-only border pulse on the ability's marked tile.
    if globals.effect_breathe > 0.0 && ability_flash && flash_val > 0.0 && owner_id > 0u {
        let breathe = (sin(globals.time * globals.shader_params[__MAP_BORDER_BREATHE_RATE__].x + f32(owner_id)) + 1.0) * 0.5;
        thickness += breathe * globals.shader_params[__MAP_BORDER_BREATHE_AMOUNT__].x * globals.effect_breathe * flash_val;
    }
    // Shockwave border explosion
    if flash_val > 0.0 && globals.effect_shockwave > 0.0 {
        thickness += flash_val * globals.shader_params[__MAP_BORDER_CONQUEST_WIDTH__].x * globals.effect_shockwave;
    }
    // Dialog terms border: the requesting entity gets a thicker, breathing line.
    if globals.dialog_border.x > 0.0 && owner_id == u32(globals.dialog_border.x) {
        let dialog_time = select(globals.time, globals.preview_time, globals.preview_effect == 7.0);
        thickness += globals.shader_params[__MAP_DIALOG_BORDER_BASE__].x + globals.shader_params[__MAP_DIALOG_BORDER_PULSE_WIDTH__].x * (sin(dialog_time * globals.shader_params[__MAP_DIALOG_BORDER_PULSE_RATE__].x) * 0.5 + 0.5);
    }
    if alliance_slot.x > 0.0 {
        thickness += alliance_border_swell(alliance_slot.w, alliance_radius_signed);
    }
    let focused = owner_id > 0u && owner_id == u32(globals.dialog_border.z);
    if focused {
        thickness += 0.12;
    }

    var border_owner = owner_id;
    if contour.distance < contour_aa && owner_id == 0u {
        border_owner = contour.other;
    }
    if contour.other != NO_LAND_OWNER && border_owner > 0u && thickness > 0.0 && contour.distance < thickness + contour_aa {
        let both_tribes = owner_id >= 200u && contour.other >= 200u;
        if !both_tribes || globals.zoom >= globals.shader_params[__MAP_TRIBE_ZOOM_CUTOFF__].x || alliance_slot.x > 0.0 || focused {
            is_border = true;
            is_green_border = both_tribes && !focused;
            min_border_dist = contour.distance;
        }
    }

    if paint_land {
        if is_land && !generated_relief && has_water_neighbor && shore_thickness > 0.0 {
            const neighbor_dirs = array<vec2<f32>, 4>(
                vec2<f32>(1.0, 0.0),  // East
                vec2<f32>(-1.0, 0.0), // West
                vec2<f32>(0.0, -1.0), // North
                vec2<f32>(0.0, 1.0)   // South
            );

            var card_is_land = array<bool, 4>(false, false, false, false);

            for (var i = 0; i < 4; i = i + 1) {
                let neighbor_hex = get_hex_neighbor(cell_hex, i);
                let neighbor_terrain = get_cell_terrain(neighbor_hex);
                let neighbor_is_land = (neighbor_terrain & 0x80u) != 0u;
                card_is_land[i] = neighbor_is_land;

                if !neighbor_is_land {
                    let dir = neighbor_dirs[i];
                    let dist_to_edge = 0.5 - dot(local_pos, dir);
                    if dist_to_edge < shore_thickness {
                        is_shore_edge = true;
                        min_shore_dist = min(min_shore_dist, dist_to_edge);
                    }
                }
            }

            // Reflex corners: close diagonal staircase steps without rounded circular scallops.
            const diag_card_x = array<i32, 4>(0, 1, 0, 1);
            const diag_card_y = array<i32, 4>(2, 2, 3, 3);
            const diag_signs = array<vec2<f32>, 4>(
                vec2<f32>(1.0, -1.0),  // Northeast
                vec2<f32>(-1.0, -1.0), // Northwest
                vec2<f32>(1.0, 1.0),   // Southeast
                vec2<f32>(-1.0, 1.0)   // Southwest
            );

            for (var d = 0; d < 4; d = d + 1) {
                let cx = diag_card_x[d];
                let cy = diag_card_y[d];
                if !card_is_land[cx] || !card_is_land[cy] {
                    continue;
                }
                let diag_hex = get_hex_neighbor(cell_hex, 4 + d);
                let diag_terrain = get_cell_terrain(diag_hex);
                if (diag_terrain & 0x80u) == 0u {
                    let s = diag_signs[d];
                    let dist = max(0.5 - local_pos.x * s.x, 0.5 - local_pos.y * s.y);
                    if dist < shore_thickness {
                        is_shore_edge = true;
                        min_shore_dist = min(min_shore_dist, dist);
                    }
                }
            }
        }

        if is_shore_edge && !generated_relief {
            let shore_t = 1.0 - smoothstep_safe(shore_thickness - globals.shader_params[__MAP_COAST_SOFTNESS__].x, shore_thickness, min_shore_dist);
            // Sandy coast tint — not the near-black political border line
            var shore_col = globals.shader_params[__MAP_COAST_COLOR__].rgb * shore_darkness;
            if (terrain_byte & 0x40u) != 0u {
                shore_col = globals.shader_params[__MAP_COAST_SHORELINE_COLOR__].rgb * shore_darkness;
            }
            base_color = mix(base_color, shore_col, shore_t * globals.shader_params[__MAP_COAST_STRENGTH__].x);
        }

        if is_border {
            let softness = globals.shader_params[__MAP_BORDER_SOFTNESS__].x;
            border_t = 1.0 - smoothstep_safe(thickness - max(softness, contour_aa), thickness + contour_aa, min_border_dist);
            if owner_id == 0u || contour.other == 0u {
                border_t *= select(1.0 - main_coverage, main_coverage, owner_id > 0u);
            }
            if border_owner == local_id {
                border_t *= deploy_fill;
            }
            if is_green_border {
                let border_col = globals.shader_params[__MAP_BORDER_TRIBE_COLOR__].rgb * border_darkness;
                base_color = mix(base_color, border_col, border_t);
            } else {
                var border_albedo = globals.shader_params[__MAP_BORDER_NEUTRAL_COLOR__].rgb * border_darkness;
                if border_owner > 0u {
                    border_albedo = territory_border_color(border_owner, border_darkness);
                    if contour.distance < contour_aa && owner_id > 0u && contour.other > 0u {
                        let neighbour_border = territory_border_color(contour.other, border_darkness);
                        border_albedo = mix(neighbour_border, border_albedo, main_coverage);
                    }

                    // ── Dynamic Conquest Border Shockwave Pulse ──
                    if flash_val > 0.0 && globals.effect_shockwave > 0.0 {
                        let owner_col = srgb_to_linear(owner_albedo(border_owner));
                        let pulse = 1.0 - min_border_dist / max(abs(globals.border_thickness), 0.0001);
                        // Keep conquest pulse in the conquering player's hue instead of whitening it.
                        let conquer_glow = min(owner_col * globals.shader_params[__MAP_BORDER_CONQUEST_COLOR_GAIN__].x, vec3<f32>(1.0, 1.0, 1.0));
                        border_albedo = mix(
                            border_albedo,
                            conquer_glow,
                            flash_val * globals.effect_shockwave * pulse * globals.shader_params[__MAP_BORDER_CONQUEST_BLEND__].x
                        );
                    }

                    // ── Contested Border Energy Crackling (PvP shimmer) ──
                    if (globals.effect_energy_flow > 0.0) {
                        let contested_owner = contour.other;
                        if contested_owner > 0u && contested_owner != border_owner && contested_owner != NO_LAND_OWNER {
                            let enemy_albedo = srgb_to_linear(owner_albedo(contested_owner));
                            let energy_t = sin(globals.time * globals.shader_params[__MAP_BORDER_CONTESTED_RATE__].x) * 0.5 + 0.5;
                            let shimmer = enemy_albedo * border_darkness * globals.shader_params[__MAP_BORDER_CONTESTED_BRIGHTNESS__].x;
                            border_albedo = mix(border_albedo, shimmer, energy_t * globals.shader_params[__MAP_BORDER_CONTESTED_STRENGTH__].x);
                        }
                    }
                    // Pointed-at territory: its own colour, lit up, with a short flash on entry.
                    // Below the attack and traitor reds, which must stay readable.
                    if border_owner == u32(globals.dialog_border.z) {
                        let lit = mix(srgb_to_linear(owner_albedo(border_owner)), vec3<f32>(1.0), 0.35);
                        let entry = 1.0 - smoothstep_safe(0.0, 0.25, globals.dialog_border.w);
                        border_albedo = mix(mix(border_albedo, lit, 0.85), vec3<f32>(1.0), entry * 0.7);
                    }
                    // ── Attack Border Flash (red flash on click) ──
                    if globals.shader_params[__MAP_ATTACK_FLASH_ENABLED__].x > 0.5 && globals.attack_flash_t > 0.0 && border_owner == u32(globals.attack_flash_target) {
                        border_albedo = mix(border_albedo, globals.shader_params[__MAP_BORDER_ATTACK_COLOR__].rgb, globals.attack_flash_t * globals.shader_params[__MAP_BORDER_ATTACK_BLEND__].x);
                    }
                    // Same pulse as the tutorial gold border; traitors pulse red.
                    // ponytail: fixed red; move to shader_params if it needs tuning.
                    let traitor = is_traitor_owner(border_owner);
                    if traitor || (globals.tutorial_target_player > 0.0 && border_owner == u32(globals.tutorial_target_player)) {
                        let glow_color = select(globals.shader_params[__MAP_BORDER_TUTORIAL_COLOR__].rgb, vec3<f32>(0.85, 0.12, 0.10), traitor);
                        let pulse = globals.shader_params[__MAP_BORDER_TUTORIAL_BASE__].x + sin(globals.time * globals.shader_params[__MAP_BORDER_TUTORIAL_RATE__].x) * globals.shader_params[__MAP_BORDER_TUTORIAL_AMOUNT__].x;
                        border_albedo = mix(border_albedo, glow_color * globals.shader_params[__MAP_BORDER_TUTORIAL_GLOW__].x, pulse);
                    }
                }

                base_color = mix(base_color, border_albedo, border_t);
            }

            if border_owner == local_id && deploy_rim > 0.0 {
                base_color = mix(base_color, vec3<f32>(1.0, 0.80, 0.38), border_t * deploy_rim);
            }
            // The edge the fire just took burns red-hot before it settles.
            if border_owner == tile_owner && burn_age >= 0.0 {
                base_color = mix(base_color, vec3<f32>(1.0, 0.30, 0.05), border_t * 0.85 * (1.0 - smoothstep(0.0, 0.6, burn_age)));
            }

            // ── Dialog Terms Border Glow (overrides normal/tribe border) ──
            if globals.dialog_border.x > 0.0 && border_owner == u32(globals.dialog_border.x) {
                let glow = dialog_border_glow_color(vec2<f32>(world_x, world_y), globals.dialog_border.y);
                base_color = mix(base_color, glow, border_t * globals.shader_params[__MAP_DIALOG_BORDER_BLEND__].x);
            }
        }
    }

    // ── Personal alliance celebration: newly allied player's territory only ──
    if alliance_slot.x > 0.0 {
        let px_world = max(max(world_per_pixel.x, world_per_pixel.y), 0.0001);
        base_color = apply_alliance_celebration(
            base_color,
            vec2<f32>(world_x, world_y),
            px_world,
            alliance_slot.yz,
            alliance_slot.w,
            alliance_radius_signed,
            is_border,
            border_t,
            min_border_dist,
            thickness,
            is_shore_edge,
            min_shore_dist,
            shore_thickness
        );
    }

    if generated_relief && land_coverage < 1.0 {
        var water_tile = terrain_byte;
        if is_land {
            water_tile = shore_water_tile(pixel_coords, local_pos);
        }
        let water = relief_water_color(in.world, pixel_world, shore_distance, water_tile, openfrust);
        base_color = mix(srgb_to_linear(water), base_color, land_coverage);
    }

    // ── Upgraded Lighting (Sun directional diffuse + Specular highlights) ──
    let diffuse_on = globals.shader_params[__MAP_DIFFUSE_ENABLED__].x > 0.5;
    if diffuse_on || is_specular {
        let light_dir = globals.shader_params[__MAP_LIGHT_DIRECTION__].xyz;
        if diffuse_on {
            let diffuse = max(globals.shader_params[__MAP_LIGHT_DIFFUSE_FLOOR__].x, dot(normal, light_dir));
            base_color = base_color * (diffuse * globals.shader_params[__MAP_LIGHT_DIFFUSE_GAIN__].x);
        }

        if is_specular {
            let view_dir = vec3<f32>(0.0, 0.0, 1.0);
            let half_dir = normalize(light_dir + view_dir);
            let spec = pow(max(0.0, dot(normal, half_dir)), globals.shader_params[__MAP_SPECULAR_POWER__].x);
            base_color = base_color + globals.shader_params[__MAP_SPECULAR_COLOR__].rgb * spec * globals.shader_params[__MAP_SPECULAR_STRENGTH__].x;
        }
    }

    // ── Golden Hour Sun Sweep (slow warm-cool color temperature cycle) ──
    if (globals.effect_golden_hour > 0.0) {
        let sun_phase = sin(globals.time * globals.shader_params[__MAP_WARM_SPEED__].x) * 0.5 + 0.5;
        let warm_tint = vec3<f32>(globals.shader_params[__MAP_WARM_RED_BASE__].x + globals.shader_params[__MAP_WARM_RED_GAIN__].x * sun_phase, globals.shader_params[__MAP_WARM_GREEN_BASE__].x + globals.shader_params[__MAP_WARM_GREEN_GAIN__].x * sun_phase, globals.shader_params[__MAP_WARM_BLUE_BASE__].x + globals.shader_params[__MAP_WARM_BLUE_GAIN__].x * sun_phase);
        base_color = base_color * warm_tint;
    }

    // ── Screen Vignetting (Soft shading at screen edges) ──
    if (globals.effect_vignette > 0.0) {
        let d_center = length(in.uv - 0.5);
        let vignette_inner = globals.shader_params[__MAP_VIGNETTE_INNER__].x;
        let vignette_outer = max(vignette_inner + 0.001, globals.shader_params[__MAP_VIGNETTE_OUTER__].x);
        let vignette = 1.0 - smoothstep_safe(vignette_inner, vignette_outer, d_center);
        base_color = base_color * mix(globals.shader_params[__MAP_VIGNETTE_EDGE_GAIN__].x, globals.shader_params[__MAP_VIGNETTE_CENTER_GAIN__].x, vignette);
    }

    // ── Fog of War shading ──
    if (globals.fog_of_war > 0.0) {
        let vision_fade = tile_vision_fade(pixel_coords);
        base_color = base_color * mix(globals.shader_params[__MAP_FOG_VISIBILITY_FLOOR__].x, globals.shader_params[__MAP_FOG_VISIBILITY_GAIN__].x, vision_fade);
    }

    // ── Deploy zone: where the local team deploys ──
    // Outside dims; inside takes a light team tint with a slow shimmer and a glow
    // along the edge, where a line of light marches. Off (w = 0) costs one compare.
    if globals.deploy_zone.z > 0.0 {
        let p = vec2<f32>(world_x, world_y);
        let lo = globals.deploy_zone.xy;
        let q = max(lo - p, p - (lo + globals.deploy_zone.zw));
        let inside = max(q.x, q.y) <= 0.0;
        // Distance to the zone edge in screen pixels.
        let edge_tiles = select(length(max(q, vec2<f32>(0.0))), -max(q.x, q.y), inside);
        let edge_px = edge_tiles / max(pixel_world, 0.0001);
        let team = srgb_to_linear(globals.deploy_zone_color.rgb);
        let t = globals.deploy_zone_color.w;
        if inside {
            let shimmer = 0.5 + 0.5 * sin(t * 1.3 - (p.x + p.y) * 0.045);
            base_color = mix(base_color, team, (0.08 + 0.06 * shimmer) * mix(0.45, 1.0, land_coverage));
            let glow = 1.0 - smoothstep_safe(0.0, 36.0, edge_px);
            base_color = base_color + team * glow * glow * (0.22 + 0.08 * sin(t * 2.2));
        } else {
            base_color = mix(base_color, vec3<f32>(0.02, 0.03, 0.04), 0.38);
        }
        let line = 1.0 - smoothstep_safe(1.5, 3.5, edge_px);
        let march = smoothstep_safe(0.55, 1.0, fract((p.x - lo.x + p.y - lo.y) / 24.0 - t * 0.4));
        base_color = mix(base_color, mix(team, vec3<f32>(1.0), 0.35 + 0.45 * march), line * 0.9);
    }

    // ── Unified Viewport Alert Vignette ──
    if globals.shader_params[__MAP_ALERTS_ENABLED__].x > 0.5 && globals.alert_intensity > 0.0 {
        let alert_time = select(globals.time, globals.preview_time, globals.preview_effect == 8.0);
        let edge_dist = min(min(in.uv.x, 1.0 - in.uv.x), min(in.uv.y, 1.0 - in.uv.y));
        let edge_width = globals.shader_params[__MAP_ALERT_EDGE_WIDTH__].x;
        let edge_softness = globals.shader_params[__MAP_ALERT_EDGE_SOFTNESS__].x;
        var vignette = 0.0;
        if edge_width > 0.0 {
            vignette = 1.0 - smoothstep_safe(max(edge_width - edge_softness, 0.0), edge_width, edge_dist);
        }
        let breathe = sin(alert_time * globals.shader_params[__MAP_ALERT_BREATHE_RATE__].x) * globals.shader_params[__MAP_ALERT_BREATHE_AMOUNT__].x + globals.shader_params[__MAP_ALERT_BREATHE_BASE__].x;
        let intensity = globals.alert_intensity * vignette * breathe;
        base_color = mix(base_color, globals.alert_color.rgb, intensity * globals.alert_color.a);
    }

    // Placement dims foreign land while keeping the owned-territory edge visible.
    if (globals.placement_scale > 0.0) {
        let css_zoom = globals.zoom / globals.placement_scale;
        let own_land = placement_own(cell_hex);
        if (!own_land) {
            base_color = mix(base_color, vec3<f32>(0.025, 0.035, 0.045), 0.3);
        }
        let west = placement_own(cell_hex + vec2<i32>(-1, 0));
        let east = placement_own(cell_hex + vec2<i32>(1, 0));
        let north = placement_own(cell_hex + vec2<i32>(0, -1));
        let south = placement_own(cell_hex + vec2<i32>(0, 1));
        let cell_uv = fract(vec2<f32>(world_x, world_y));
        let border_distance = min(min(select(1.0, cell_uv.x, own_land != west),
            select(1.0, 1.0 - cell_uv.x, own_land != east)),
            min(select(1.0, cell_uv.y, own_land != north), select(1.0, 1.0 - cell_uv.y, own_land != south)));
        let boundary = 1.0 - smoothstep_safe(0.7, 2.0, border_distance * css_zoom);
        base_color = mix(base_color, vec3<f32>(0.96, 0.98, 1.0), boundary * 0.92);
    }
    return base_color;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4(shade_map(in), 1.0);
}

@fragment
fn fs_main_srgb(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4(linear_to_srgb(shade_map(in)), 1.0);
}

// The cold tutorial intro uses the already baked overview while the full map and
// nameplate pipelines compile after the first acknowledged click. Detailed baked
// tiles still load and replace this overview as soon as normal rendering resumes.
fn baked_preview(in: VertexOutput) -> vec4<f32> {
    let uv = in.world / globals.map_size;
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return vec4(globals.shader_params[__MAP_BACKDROP__].rgb, 1.0);
    }
    return textureSampleLevel(terrain_art_texture, skin_sampler, uv, 0.0);
}

@fragment
fn fs_baked_preview(in: VertexOutput) -> @location(0) vec4<f32> {
    return baked_preview(in);
}

@fragment
fn fs_baked_preview_srgb(in: VertexOutput) -> @location(0) vec4<f32> {
    return baked_preview(in);
}
