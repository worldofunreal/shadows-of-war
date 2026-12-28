struct TextGlobals {
    screen_size: vec2<f32>,
    terrain_map: vec2<f32>,
    terrain_relief: vec4<f32>,
    terrain_flags: vec2<f32>,
    _pad: vec2<f32>,
    shader_params: array<vec4<f32>, 512>,
}

struct TextInstance {
    screen_pos: vec2<f32>,
    size: vec2<f32>,
    uv_rect: vec4<f32>,
    content_rect: vec4<f32>,
    color: vec4<f32>,
    outline_color: vec4<f32>,
    face_dilate: f32,
    outline_thickness: f32,
    underlay_offset_y: f32,
    underlay_softness: f32,
    kind: f32,
}

var<uniform> globals: TextGlobals;
var font_atlas: texture_2d<f32>;
var font_sampler: sampler;
var avatar_atlas: texture_2d<f32>;
var avatar_sampler: sampler;
var building_atlas: texture_2d<f32>;
var building_sampler: sampler;
var status_atlas: texture_2d<f32>;
var status_sampler: sampler;
var terrain_atlas: texture_2d<f32>;
var relief_atlas: texture_2d<f32>;

__RELIEF_LIGHTING_FUNCTIONS__

const KIND_BUILDING_OUTLINE: f32 = 21.0;
const KIND_PROGRESS_BAR: f32 = 22.0;
const KIND_BUILDING_GLOW: f32 = 23.0;
const KIND_STREAK_FIRE: f32 = 24.0;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) outline_color: vec4<f32>,
    @location(3) face_dilate: f32,
    @location(4) outline_thickness: f32,
    @location(5) underlay_offset_y: f32,
    @location(6) underlay_softness: f32,
    @location(7) uv_rect: vec4<f32>,
    @location(8) kind: f32,
    @location(9) local_uv: vec2<f32>,
    @location(10) content_rect: vec4<f32>,
    @location(11) quad_size: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: TextInstance) -> VertexOutput {
    var out: VertexOutput;
    let corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0),
        vec2(1.0, 0.0),
        vec2(1.0, 1.0),
        vec2(0.0, 0.0),
        vec2(1.0, 1.0),
        vec2(0.0, 1.0),
    );
    var local = corners[vi];
    if inst.kind == KIND_BUILDING_OUTLINE {
        // Limit the contour quad to the intersection with the portrait bounds.
        let lo = max(inst.content_rect.xy, vec2<f32>(0.0));
        let hi = min(inst.content_rect.xy + inst.content_rect.zw, vec2<f32>(1.0));
        local = mix(lo, hi, local);
    }

    var instance_scale = 1.0;
    if inst.kind > 1.5 && inst.kind < 2.5 { instance_scale = globals.shader_params[__TEXT_DISC_SCALE__].x; }
    if inst.kind > 3.5 && inst.kind < 4.5 { instance_scale = globals.shader_params[__TEXT_AVATAR_SIZE__].x; }
    if inst.kind > 10.5 && inst.kind < 11.5 { instance_scale = globals.shader_params[__TEXT_BUILDING_SIZE__].x; }
    if inst.kind > 11.5 && inst.kind < 12.5 { instance_scale = globals.shader_params[__TEXT_STATUS_SIZE__].x; }
    if inst.kind > 12.5 && inst.kind < 13.5 { instance_scale = globals.shader_params[__TEXT_EMOJI_SIZE__].x; }
    if inst.kind > 14.5 && inst.kind < 15.5 { instance_scale = globals.shader_params[__TEXT_BUILDING_SIZE__].x; }
    let center = inst.screen_pos + inst.size * 0.5;
    var screen = center + (inst.screen_pos + local * inst.size - center) * instance_scale;
    if inst.kind == 5.0 {
        let y_offsets = mix(inst.uv_rect.xy, inst.uv_rect.zw, local.y);
        screen.y += mix(y_offsets.x, y_offsets.y, local.x);
    }
    if inst.kind == 13.0 && inst.underlay_softness != 0.0 {
        // Icons carry a turn in radians here (`push_icon_rotated`); only the quad moves.
        let turn = vec2<f32>(cos(inst.underlay_softness), sin(inst.underlay_softness));
        let arm = screen - center;
        screen = center + vec2<f32>(arm.x * turn.x - arm.y * turn.y, arm.x * turn.y + arm.y * turn.x);
    }
    let ndc = vec2<f32>(
        screen.x / globals.screen_size.x * 2.0 - 1.0,
        1.0 - screen.y / globals.screen_size.y * 2.0,
    );

    out.clip_position = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = mix(inst.uv_rect.xy, inst.uv_rect.zw, local);
    out.color = inst.color;
    out.outline_color = inst.outline_color;
    out.face_dilate = inst.face_dilate;
    out.outline_thickness = inst.outline_thickness;
    out.underlay_offset_y = inst.underlay_offset_y;
    out.underlay_softness = inst.underlay_softness;
    out.uv_rect = inst.uv_rect;
    out.kind = inst.kind;
    out.local_uv = local;
    out.content_rect = inst.content_rect;
    out.quad_size = inst.size * instance_scale;
    return out;
}

fn median(r: f32, g: f32, b: f32) -> f32 {
    return max(min(r, g), min(max(r, g), b));
}

fn rounded_rect_distance(local: vec2<f32>, corner_radius_ratio: f32) -> f32 {
    let pixel_step = max(fwidth(local), vec2<f32>(1e-5));
    let pixels_per_local = 1.0 / pixel_step;
    let half_size = pixels_per_local * 0.5;
    let radius = clamp(corner_radius_ratio, 0.0, 0.5) * min(pixels_per_local.x, pixels_per_local.y);
    let p = abs(local - vec2<f32>(0.5, 0.5)) * pixels_per_local;
    let q = p - (half_size - vec2<f32>(radius, radius));
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

fn sample_atlas(uv: vec2<f32>, uv_rect: vec4<f32>) -> vec3<f32> {
    let clamped_uv = clamp(uv, uv_rect.xy, uv_rect.zw);
    let sampled = textureSample(font_atlas, font_sampler, clamped_uv).rgb;

    let eps = 1e-5;
    let inside_x = step(uv_rect.x - eps, uv.x) * step(uv.x, uv_rect.z + eps);
    let inside_y = step(uv_rect.y - eps, uv.y) * step(uv.y, uv_rect.w + eps);

    return sampled * inside_x * inside_y;
}

fn sample_icon(uv: vec2<f32>, lo: vec2<f32>, hi: vec2<f32>) -> vec4<f32> {
    let eps = 1e-5;
    let inside_x = step(lo.x - eps, uv.x) * step(uv.x, hi.x + eps);
    let inside_y = step(lo.y - eps, uv.y) * step(uv.y, hi.y + eps);
    return textureSample(status_atlas, status_sampler, clamp(uv, lo, hi)) * inside_x * inside_y;
}

// Procedural shapes (KIND_DISC / KIND_RING). For shapes uv_rect is [0,0,1,1], so `in.uv`
// is the local 0..1 quad coordinate. `outline_thickness` carries the ring width in pixels
// (converted to uv via fwidth). `color` is the fill/stroke color.
fn shade_shape(in: VertexOutput) -> vec4<f32> {
    let shape_span = max(in.content_rect.zw - in.content_rect.xy, vec2<f32>(1e-5));
    let shape_uv = (in.local_uv - in.content_rect.xy) / shape_span;
    let p = shape_uv - vec2<f32>(0.5, 0.5);
    let dist = length(p);
    let aa = max(fwidth(dist) * globals.shader_params[__TEXT_SHAPE_AA__].x, 1e-5);

    if (in.kind > 2.5) {
        // Ring: outer edge at uv radius 0.5, drawn inward by `outline_thickness` px.
        let tw = max(in.outline_thickness * globals.shader_params[__TEXT_RING_WIDTH__].x * globals.shader_params[__TEXT_SHAPE_STROKE__].x * fwidth(shape_uv).x, aa);
        let outer = 1.0 - smoothstep(0.5 - aa, 0.5, dist);
        let inner = 1.0 - smoothstep(0.5 - tw - aa, 0.5 - tw, dist);
        let a = clamp(outer - inner, 0.0, 1.0) * in.color.a * globals.shader_params[__TEXT_SHAPE_FILL_OPACITY__].x * globals.shader_params[__TEXT_OPACITY__].x;
        return vec4<f32>(in.color.rgb * globals.shader_params[__TEXT_SHAPE_STROKE_TINT__].rgb, a);
    }

    // Disc: filled circle.
    let a = (1.0 - smoothstep(0.5 - aa, 0.5, dist)) * in.color.a * globals.shader_params[__TEXT_SHAPE_FILL_OPACITY__].x * globals.shader_params[__TEXT_OPACITY__].x;
    return vec4<f32>(in.color.rgb * globals.shader_params[__TEXT_SHAPE_FILL_TINT__].rgb, a);
}

// Progress arc (KIND_ARC). The CPU packs rotation phase in uv_rect.y and sweep in uv_rect.z.
// Arcs do not sample a texture. The arc starts at 12 o'clock and advances clockwise.
fn shade_arc(in: VertexOutput) -> vec4<f32> {
    let shape_span = max(in.content_rect.zw - in.content_rect.xy, vec2<f32>(1e-5));
    let shape_uv = (in.local_uv - in.content_rect.xy) / shape_span;
    let p = shape_uv - vec2<f32>(0.5, 0.5);
    let dist = length(p);
    let aa = max(fwidth(dist) * globals.shader_params[__TEXT_SHAPE_AA__].x, 1e-5);
    let tw = max(in.outline_thickness * globals.shader_params[__TEXT_ARC_WIDTH__].x * globals.shader_params[__TEXT_SHAPE_STROKE__].x * fwidth(shape_uv).x, aa);
    let outer = 1.0 - smoothstep(0.5 - aa, 0.5, dist);
    let inner = 1.0 - smoothstep(0.5 - tw - aa, 0.5 - tw, dist);
    let ring_alpha = clamp(outer - inner, 0.0, 1.0);

    let tau = 6.28318530718;
    var angle = atan2(p.y, p.x) + 1.57079632679 + tau;
    if (angle >= tau) {
        angle -= tau;
    }
    let normalized_angle = angle / tau;
    let rotated_angle = fract(normalized_angle - fract(in.uv_rect.y) + 1.0);
    let progress = clamp(in.uv_rect.z, 0.0, 1.0);
    var arc_alpha = 1.0;
    if (progress < 1.0) {
        let angular_aa = max(fwidth(normalized_angle) * globals.shader_params[__TEXT_ARC_PROGRESS_AA__].x, 1e-5);
        arc_alpha = 1.0 - smoothstep(progress, progress + angular_aa, rotated_angle);
    }
    return vec4<f32>(in.color.rgb * globals.shader_params[__TEXT_SHAPE_STROKE_TINT__].rgb, ring_alpha * arc_alpha * in.color.a * globals.shader_params[__TEXT_OPACITY__].x);
}

fn portrait_mask(local: vec2<f32>) -> f32 {
    let d = rounded_rect_distance(local, 0.5);
    let aa = max(fwidth(d), 1e-5);
    return 1.0 - smoothstep(-aa, aa, d);
}

// Circular portrait from the avatar atlas (heroes, campaigns and bots).
fn shade_sprite(in: VertexOutput) -> vec4<f32> {
    let span = max(in.uv_rect.zw - in.uv_rect.xy, vec2<f32>(1e-6));
    let local = (in.uv - in.uv_rect.xy) / span;
    let mask = portrait_mask(local);
    let uv = clamp(in.uv, in.uv_rect.xy, in.uv_rect.zw);
    let tex = textureSample(avatar_atlas, avatar_sampler, uv);
    var rgb = tex.rgb * in.color.rgb * globals.shader_params[__TEXT_AVATAR_TINT__].rgb;
    // `face_dilate` = kill charge (0..1): a gold rim and a short warm flash on the portrait.
    let charge = clamp(in.face_dilate, 0.0, 1.0);
    if charge > 0.0 {
        let r = length(in.local_uv - vec2<f32>(0.5)) * 2.0;
        let rim = smoothstep(0.55, 1.0, r);
        rgb = mix(rgb, vec3<f32>(1.0, 0.82, 0.38), rim * charge * 0.85) + vec3<f32>(0.32, 0.24, 0.08) * charge;
    }
    return vec4<f32>(rgb, tex.a * mask * in.color.a * globals.shader_params[__TEXT_AVATAR_OPACITY__].x * globals.shader_params[__TEXT_OPACITY__].x);
}

// A captured building that pays less for now: color fills it from the ground up to
// `1 - drained`, with a lit edge that sways; the rest is cold and dim. `y` runs 0 (top) to 1.
fn building_power(rgb: vec3<f32>, x: f32, y: f32, drained: f32, px: f32) -> vec3<f32> {
    if (drained <= 0.001) {
        return rgb;
    }
    let sway = sin(x * 11.0 + globals.terrain_flags.y * 2.4) * 0.012;
    let above = drained + sway - y;
    let gray = dot(rgb, vec3<f32>(0.299, 0.587, 0.114));
    let cold = vec3<f32>(0.50, 0.56, 0.68) * (gray * 0.78 + 0.05);
    let edge = above / max(0.022, 1.1 * px);
    let lit = exp(-edge * edge) * min(drained * 12.0, 1.0);
    return mix(rgb, cold, smoothstep(-px, px, above)) + vec3<f32>(1.0, 0.66, 0.22) * lit * 0.6;
}

fn shade_building_sprite(in: VertexOutput) -> vec4<f32> {
    let opacity = in.color.a * globals.shader_params[__TEXT_BUILDING_OPACITY__].x * globals.shader_params[__TEXT_OPACITY__].x;
    let tint = in.color.rgb * globals.shader_params[__TEXT_BUILDING_TINT__].rgb;
    let tex = textureSampleLevel(building_atlas, building_sampler, clamp(in.uv, in.uv_rect.xy, in.uv_rect.zw), 0.0);
    // `face_dilate` = nuke flash burn: the sprite turns into a white silhouette.
    var rgb = mix(tex.rgb * tint, vec3<f32>(1.0, 0.98, 0.94), clamp(in.face_dilate, 0.0, 1.0));
    // `content_rect.x` = how much of it is drained (`set_building_power`); art fills 5%..95%.
    rgb = building_power(rgb, in.local_uv.x, (in.local_uv.y - 0.05) / 0.9, in.content_rect.x,
        1.1 / max(in.quad_size.y, 1.0));
    var alpha = tex.a * opacity;
    // `outline_thickness` = how far the blast has eaten it (0..1), `underlay` = the wave's
    // direction: an ember edge crosses the art from the side that faces the blast.
    if (in.outline_thickness > 0.0) {
        let along = dot(in.local_uv - vec2<f32>(0.5), vec2<f32>(in.underlay_offset_y, in.underlay_softness));
        let grain = route_noise(in.local_uv * 7.0 + in.uv_rect.xy * 97.0) - 0.5;
        let left = 0.5 + along * 0.75 + grain * 0.55 - mix(-0.6, 1.3, min(in.outline_thickness, 1.0));
        let ember = 1.0 - smoothstep(0.0, 0.16, left);
        rgb = mix(rgb * 0.24, rgb, smoothstep(0.1, 0.5, left));
        rgb = mix(rgb, mix(vec3<f32>(1.0, 0.36, 0.06), vec3<f32>(1.0, 0.86, 0.46), ember * ember), ember);
        alpha *= smoothstep(-0.02, 0.02, left);
    }
    return vec4<f32>(rgb, alpha);
}

fn building_alpha_at(local: vec2<f32>, uv_rect: vec4<f32>) -> f32 {
    if any(local < vec2<f32>(0.0)) || any(local > vec2<f32>(1.0)) {
        return 0.0;
    }
    let uv = mix(uv_rect.xy, uv_rect.zw, local);
    return textureSampleLevel(building_atlas, building_sampler, uv, 0.0).a;
}

fn shade_building_outline(in: VertexOutput) -> vec4<f32> {
    let portrait_local = (in.local_uv - in.content_rect.xy) / in.content_rect.zw;
    let mask = portrait_mask(portrait_local);
    let opacity = in.color.a * globals.shader_params[__TEXT_BUILDING_OPACITY__].x
        * globals.shader_params[__TEXT_AVATAR_OPACITY__].x * globals.shader_params[__TEXT_OPACITY__].x;
    if mask * opacity <= 0.001 {
        return vec4<f32>(0.0);
    }
    let avatar_uv = mix(in.outline_color.xy, in.outline_color.zw,
        clamp(portrait_local, vec2<f32>(0.0), vec2<f32>(1.0)));
    let portrait_alpha = textureSampleLevel(avatar_atlas, avatar_sampler, avatar_uv, 0.0).a;
    let local = in.local_uv;
    let step_px = max(1.0, 1.35 * in.face_dilate) / in.quad_size;
    let dx = vec2<f32>(step_px.x, 0.0);
    let dy = vec2<f32>(0.0, step_px.y);
    let a = building_alpha_at(local, in.uv_rect);
    let left = building_alpha_at(local - dx, in.uv_rect);
    let right = building_alpha_at(local + dx, in.uv_rect);
    let up = building_alpha_at(local - dy, in.uv_rect);
    let down = building_alpha_at(local + dy, in.uv_rect);
    let light = max(a - min(min(left, right), min(up, down)), 0.0);
    let shadow = 0.7 * max(max(max(left, right), max(up, down)) - a, 0.0);
    let edge = light + shadow;
    let rgb = mix(vec3<f32>(0.035, 0.018, 0.011), vec3<f32>(1.0, 0.78, 0.43), light / max(edge, 1e-4));
    return vec4<f32>(rgb, edge * mask * portrait_alpha * opacity);
}

// Light hugging a building's own silhouette (KIND_BUILDING_GLOW = 23.0): gold for "tap this
// one" in the tutorial, green or cyan for the selected building.
// CPU packing (TextRenderer::push_building_glow):
//   content_rect      = sprite rect inside the padded quad, 0..1
//   color             = glow rgb, opacity; outline_color.rgb = hot rim
//   face_dilate       = halo reach in pixels; outline_thickness = rim width in pixels
//   underlay_offset_y = breath 0..1; underlay_softness = shine position (< -0.5 = none)
fn shade_building_glow(in: VertexOutput) -> vec4<f32> {
    let local = (in.local_uv - in.content_rect.xy) / in.content_rect.zw;
    let sprite_px = max(in.quad_size * in.content_rect.zw, vec2<f32>(1.0));
    let body = smoothstep(0.35, 0.65, building_alpha_at(local, in.uv_rect));
    var halo = 0.0;
    var rim = 0.0;
    for (var i = 0; i < 12; i = i + 1) {
        let angle = f32(i) * 0.52359878;
        let dir = vec2<f32>(cos(angle), sin(angle)) / sprite_px;
        rim = max(rim, building_alpha_at(local + dir * in.outline_thickness, in.uv_rect));
        halo += building_alpha_at(local + dir * in.face_dilate * 0.35, in.uv_rect) * 0.5
            + building_alpha_at(local + dir * in.face_dilate * 0.65, in.uv_rect) * 0.3
            + building_alpha_at(local + dir * in.face_dilate, in.uv_rect) * 0.2;
    }
    let outside = 1.0 - body;
    let breath = 0.6 + 0.4 * in.underlay_offset_y;
    let halo_a = clamp(halo / 12.0 * 1.7, 0.0, 1.0) * outside * breath * 0.85;
    let rim_a = smoothstep(0.35, 0.65, rim) * outside;
    // A band of light that crosses the building now and then, and a faint warm wash.
    let across = (local.x + local.y * 0.35 - in.underlay_softness) / 0.1;
    let shine = select(0.0, exp(-across * across), in.underlay_softness > -0.5) * body;
    let face_a = body * (0.1 * in.underlay_offset_y + 0.55 * shine);
    let hot = clamp(max(rim_a, shine), 0.0, 1.0);
    let alpha = clamp(max(max(halo_a, rim_a), face_a), 0.0, 1.0);
    let opacity = in.color.a * globals.shader_params[__TEXT_BUILDING_OPACITY__].x
        * globals.shader_params[__TEXT_OPACITY__].x;
    return vec4<f32>(mix(in.color.rgb, in.outline_color.rgb, hot), alpha * opacity);
}

// Fire behind a streak callout (KIND_STREAK_FIRE = 24.0): halo, licking flames and rising sparks
// in one quad under the letters. Hotter streaks burn taller, faster and whiter.
// CPU packing (TextRenderer::push_streak_fire):
//   content_rect      = label rect inside the padded quad (min, size), 0..1
//   color             = flame rgb, opacity
//   face_dilate       = heat 0..1; underlay_offset_y = power (0 = out, 1 = burning, above = flare)
//   underlay_softness = seconds since ignition; uv_rect.x = seed
//   outline_thickness = 1 for the second noise octave and spark layer
// Lengths are in label heights; `up` is 0 at the label's bottom edge and 1 at its top.
fn shade_streak_fire(in: VertexOutput) -> vec4<f32> {
    let label = in.content_rect.zw * in.quad_size;
    let unit = max(label.y, 1.0);
    let x = (in.local_uv.x - in.content_rect.x - in.content_rect.z * 0.5) * in.quad_size.x / unit;
    let up = 1.0 - (in.local_uv.y - in.content_rect.y) * in.quad_size.y / unit;
    let half_w = label.x / unit * 0.5;
    let roof = 1.0 + in.content_rect.y * in.quad_size.y / unit;
    let heat = in.face_dilate;
    let power = in.underlay_offset_y;
    let time = in.underlay_softness;
    let seed = in.uv_rect.x;
    let fine = in.outline_thickness > 0.5;
    let past_end = abs(x) - half_w;
    let steady = min(power, 1.0);

    // Cool colors deepen so the edge stays saturated; warm ones run to gold at the heart.
    let warm = clamp((in.color.r - in.color.b) * 1.4, 0.0, 1.0);
    let top_channel = max(max(in.color.r, in.color.g), max(in.color.b, 0.001));
    let tint = mix(in.color.rgb * in.color.rgb / top_channel, in.color.rgb, warm);
    let hot = mix(mix(tint, vec3<f32>(1.0), 0.42), vec3<f32>(1.0, 0.50, 0.06), warm * 0.9);
    let core = mix(mix(tint, vec3<f32>(1.0), 0.86), vec3<f32>(1.0, 0.86, 0.48), warm);

    // 1. Halo.
    let dx = max(past_end + 0.55, 0.0);
    let dy = up - 0.62;
    var alpha = exp(-dx * dx * 3.4 - dy * dy * 2.3) * (0.22 + 0.34 * heat) * steady
        * smoothstep(0.0, 0.35, roof - up)
        * smoothstep(-0.55, -0.1, up)
        * (1.0 - smoothstep(0.5, 1.05, past_end));
    var rgb = tint;

    // 2. Flames: noise that climbs, cut by a tongue height that wanders along the label.
    let ends = 1.0 - smoothstep(0.0, 1.0, past_end + 0.45);
    let base = smoothstep(-0.12, 0.62, up) * ends;
    let peak = (1.0 + (roof * 0.74 - 1.0) * 1.27) * power;
    if base > 0.001 && up < peak * 1.6 {
        let sway = (route_noise(vec2<f32>(x * 1.1 + seed, up * 0.8 - time * 1.3)) - 0.5)
            * (0.25 + 0.5 * max(up, 0.0));
        let fx = x + sway;
        let tongue = route_noise(vec2<f32>(fx * 1.9 + seed * 3.7, time * 2.1));
        let tip = (1.0 + (roof * 0.74 - 1.0) * (0.42 + 0.85 * tongue)) * power * mix(0.35, 1.0, ends);
        let h = max(up, 0.0) / max(tip, 0.05);
        let speed = 2.0 + 1.6 * heat;
        var grain = route_noise(vec2<f32>(fx * 2.3 + seed, up * 1.25 - time * speed));
        if fine {
            grain = grain * 0.64
                + route_noise(vec2<f32>(fx * 5.1 + seed + 9.0, up * 2.6 - time * speed * 1.7)) * 0.36;
        }
        let density = ((1.0 - h) * 1.15 + (grain - 0.5) * 1.25 * (0.35 + 0.65 * min(h, 1.0))) * base
            * (1.0 - smoothstep(roof * 0.84, roof * 0.99, up));
        let body = smoothstep(0.12, 0.34, density);
        // Dimmer behind the letters, so they stay readable.
        let behind = smoothstep(-0.05, 0.2, up) * (1.0 - smoothstep(0.8, 1.05, up))
            * (1.0 - smoothstep(-0.1, 0.25, past_end + 0.2));
        let temp = clamp(density * (0.62 + 0.42 * heat) + 0.05 * heat, 0.0, 1.0) * (1.0 - 0.5 * behind);
        var flame = mix(tint * vec3<f32>(0.42, 0.30, 0.42), tint, smoothstep(0.10, 0.36, temp));
        flame = mix(flame, hot, smoothstep(0.34, 0.62, temp));
        flame = mix(flame, core, smoothstep(0.70, 1.0, temp));
        let flame_a = body * mix(0.72, 0.98, clamp(temp * 1.5, 0.0, 1.0)) * (1.0 - 0.2 * behind);
        let over = flame_a + alpha * (1.0 - flame_a);
        rgb = (flame * flame_a + rgb * alpha * (1.0 - flame_a)) / max(over, 1e-4);
        alpha = over;
    }

    // 3. Sparks: one per cell of a climbing grid whose columns are out of step.
    let spark_zone = smoothstep(0.55, 0.9, up) * (1.0 - smoothstep(0.0, 0.8, past_end + 0.1)) * steady;
    if spark_zone > 0.001 {
        let layers = select(1, 2, fine);
        for (var i = 0; i < layers; i = i + 1) {
            let layer = f32(i);
            let cells = 2.1 + 1.2 * layer;
            let drift = (route_noise(vec2<f32>(x * 0.9 + seed + layer * 5.0, up * 0.6 - time * 0.8)) - 0.5) * 0.5;
            let column = (x + drift) * cells;
            let row = (up - time * (1.5 + 0.9 * layer + heat)) * cells * 0.72
                + route_hash(vec2<f32>(floor(column) + 3.1, seed + layer * 17.0)) * 9.0;
            let r = route_hash(vec2<f32>(floor(column) + seed * 13.0 + layer * 31.0, floor(row) + 7.0));
            if r < 0.10 + 0.34 * heat {
                let r2 = fract(r * 57.31);
                let to_spark = vec2<f32>(fract(column) - 0.5 - (r2 - 0.5) * 0.6, (fract(row) - 0.5) / 1.7);
                let spark = (1.0 - smoothstep(0.05, 0.17, length(to_spark))) * spark_zone
                    * (1.0 - smoothstep(roof * 0.62, roof * 0.96, up * (1.0 + 0.35 * r2)))
                    * (0.65 + 0.35 * sin(time * 23.0 + r * 40.0));
                let over = spark + alpha * (1.0 - spark);
                rgb = (mix(hot, core, r2) * spark + rgb * alpha * (1.0 - spark)) / max(over, 1e-4);
                alpha = over;
            }
        }
    }
    return vec4<f32>(rgb, alpha * in.color.a * globals.shader_params[__TEXT_OPACITY__].x);
}

fn shade_status_sprite(in: VertexOutput) -> vec4<f32> {
    let tex = textureSample(
        status_atlas,
        status_sampler,
        clamp(in.uv, in.uv_rect.xy, in.uv_rect.zw),
    );
    let tinted = tex.rgb * in.color.rgb * globals.shader_params[__TEXT_STATUS_TINT__].rgb;
    let luminance = dot(tinted, vec3<f32>(0.2126, 0.7152, 0.0722));
    let rgb = mix(tinted, vec3<f32>(luminance), clamp(in.face_dilate, 0.0, 1.0));
    return vec4<f32>(rgb, tex.a * in.color.a * globals.shader_params[__TEXT_STATUS_OPACITY__].x * globals.shader_params[__TEXT_OPACITY__].x);
}

// Anti-aliased filled rectangle (KIND_RECT). The 0..1 quad coordinate supplies edge coverage.
fn shade_rect(in: VertexOutput) -> vec4<f32> {
    let aa = max(fwidth(in.local_uv), vec2<f32>(1e-5));
    let x_alpha = smoothstep(0.0, aa.x, in.local_uv.x) * (1.0 - smoothstep(1.0 - aa.x, 1.0, in.local_uv.x));
    let y_alpha = smoothstep(0.0, aa.y, in.local_uv.y) * (1.0 - smoothstep(1.0 - aa.y, 1.0, in.local_uv.y));
    let alpha = x_alpha * y_alpha * in.color.a * globals.shader_params[__TEXT_RECT_OPACITY__].x * globals.shader_params[__TEXT_OPACITY__].x;
    return vec4<f32>(in.color.rgb * globals.shader_params[__TEXT_SHAPE_FILL_TINT__].rgb, alpha);
}

fn shade_rounded_rect(in: VertexOutput) -> vec4<f32> {
    let dist = rounded_rect_distance(in.local_uv, in.face_dilate * globals.shader_params[__TEXT_ROUNDED_RADIUS__].x);
    let aa = max(fwidth(dist), 1e-5);
    let outer = 1.0 - smoothstep(-aa, aa, dist);
    let border_width = max(in.outline_thickness * globals.shader_params[__TEXT_ROUNDED_STROKE__].x * globals.shader_params[__TEXT_SHAPE_STROKE__].x, 0.0);
    let inner = 1.0 - smoothstep(-aa, aa, dist + border_width);
    let edge = max(outer - inner, 0.0);
    let alpha = in.color.a * inner + in.outline_color.a * edge * globals.shader_params[__TEXT_OPACITY__].x;
    if (alpha <= 1e-5) {
        return vec4<f32>(0.0);
    }
    let rgb = (in.color.rgb * globals.shader_params[__TEXT_SHAPE_FILL_TINT__].rgb * in.color.a * inner + in.outline_color.rgb * globals.shader_params[__TEXT_SHAPE_STROKE_TINT__].rgb * in.outline_color.a * edge) / alpha;
    return vec4<f32>(rgb, alpha);
}

// Anti-aliased filled downward triangle (KIND_TRIANGLE). `local_uv` is the full quad; the
// triangle occupies its bounding box with a flat top and a point at the bottom.
fn shade_triangle(in: VertexOutput) -> vec4<f32> {
    let p = vec2<f32>(in.local_uv.x, select(in.local_uv.y, 1.0 - in.local_uv.y, in.face_dilate > 0.5));
    let half_width = 0.5 * (1.0 - p.y);
    let horizontal = half_width - abs(p.x - 0.5);
    let vertical = min(p.y, 1.0 - p.y);
    let signed_distance = min(horizontal, vertical);
    let aa = max(fwidth(signed_distance), 1e-5);
    let alpha = 1.0 - smoothstep(-aa, aa, -signed_distance);
    return vec4<f32>(in.color.rgb * globals.shader_params[__TEXT_SHAPE_FILL_TINT__].rgb, alpha * in.color.a * globals.shader_params[__TEXT_TRIANGLE_OPACITY__].x * globals.shader_params[__TEXT_OPACITY__].x);
}

// Anti-aliased diagonal cross (KIND_CROSS). The content rectangle excludes the
// outer fringe reserved by the CPU geometry helper.
fn shade_cross(in: VertexOutput) -> vec4<f32> {
    let shape_span = max(in.content_rect.zw - in.content_rect.xy, vec2<f32>(1e-5));
    let shape_uv = (in.local_uv - in.content_rect.xy) / shape_span;
    let p = shape_uv - vec2<f32>(0.5, 0.5);
    let distance_to_line = min(abs(p.y - p.x), abs(p.y + p.x));
    let aa = max(fwidth(distance_to_line), 1e-5);
    let pixel = max(fwidth(shape_uv).x, fwidth(shape_uv).y);
    let width = max(in.outline_thickness * globals.shader_params[__TEXT_CROSS_WIDTH__].x * globals.shader_params[__TEXT_SHAPE_STROKE__].x * pixel * 0.7, aa);
    let alpha = 1.0 - smoothstep(width, width + aa, distance_to_line);
    return vec4<f32>(in.color.rgb * globals.shader_params[__TEXT_SHAPE_STROKE_TINT__].rgb, alpha * in.color.a * globals.shader_params[__TEXT_OPACITY__].x);
}

// Icons-atlas art with an alpha-dilated outline and drop shadow (KIND_ICON).
fn shade_icon(in: VertexOutput) -> vec4<f32> {
    let lo = in.uv_rect.xy;
    let hi = in.uv_rect.zw;
    let span = hi - lo;
    let content_span = max(in.content_rect.zw - in.content_rect.xy, vec2<f32>(1e-6));
    let content_local = (in.local_uv - in.content_rect.xy) / content_span;
    let icon_uv = mix(lo, hi, content_local);
    let content_diameter = min(in.quad_size.x * content_span.x, in.quad_size.y * content_span.y);
    let reference_diameter = max(in.face_dilate, 1.0);
    let outline_scale = clamp(max(content_diameter / reference_diameter, globals.shader_params[__TEXT_EMOJI_MIN_OUTLINE__].x), 0.0, 1.0);

    let fw = fwidth(icon_uv);
    var ow = vec2<f32>(0.0);
    let outline_control = globals.shader_params[__TEXT_EMOJI_OUTLINE_SCALE__].x;
    if (in.outline_thickness > 0.0 && outline_scale > 0.0 && outline_control > 0.0) {
        ow = max(fw * in.outline_thickness * outline_scale * outline_control, span * (0.01 * outline_control));
    }
    var so = 0.0;
    let shadow_control = globals.shader_params[__TEXT_EMOJI_SHADOW_SCALE__].x;
    if (in.underlay_offset_y > 0.0 && outline_scale > 0.0 && shadow_control > 0.0) {
        so = max(fw.y * in.underlay_offset_y * outline_scale * shadow_control, span.y * (0.01 * shadow_control));
    }

    let center = sample_icon(icon_uv, lo, hi);

    var ring = sample_icon(icon_uv + vec2<f32>( ow.x, 0.0), lo, hi).a;
    ring = max(ring, sample_icon(icon_uv + vec2<f32>(-ow.x, 0.0), lo, hi).a);
    ring = max(ring, sample_icon(icon_uv + vec2<f32>(0.0,  ow.y), lo, hi).a);
    ring = max(ring, sample_icon(icon_uv + vec2<f32>(0.0, -ow.y), lo, hi).a);
    ring = max(ring, sample_icon(icon_uv + vec2<f32>( ow.x,  ow.y), lo, hi).a);
    ring = max(ring, sample_icon(icon_uv + vec2<f32>( ow.x, -ow.y), lo, hi).a);
    ring = max(ring, sample_icon(icon_uv + vec2<f32>(-ow.x,  ow.y), lo, hi).a);
    ring = max(ring, sample_icon(icon_uv + vec2<f32>(-ow.x, -ow.y), lo, hi).a);

    let shadow_a = sample_icon(icon_uv - vec2<f32>(0.0, so), lo, hi).a;

    let fill_a = center.a * in.color.a * globals.shader_params[__TEXT_EMOJI_OPACITY__].x * globals.shader_params[__TEXT_OPACITY__].x;
    let dark_a = max(ring, shadow_a) * in.outline_color.a * globals.shader_params[__TEXT_EMOJI_OPACITY__].x * globals.shader_params[__TEXT_OPACITY__].x;
    let out_a = max(fill_a, dark_a);
    if (out_a <= 0.001) {
        // Transparent (not `discard`): keeps this a plain helper so the
        // Naga GLSL/WebGL path stays happy; equivalent under alpha blending.
        return vec4<f32>(0.0);
    }
    let fill_ratio = fill_a / max(out_a, 0.0001);
    let outline_tint = globals.shader_params[__TEXT_EMOJI_TINT__].rgb * globals.shader_params[__TEXT_EMOJI_OUTLINE_TINT__].rgb;
    let rgb = mix(in.outline_color.rgb * outline_tint, center.rgb * in.color.rgb * globals.shader_params[__TEXT_EMOJI_TINT__].rgb, fill_ratio);
    return vec4<f32>(rgb, out_a);
}

// Landing site sonar. Keep the center quiet for the arrival countdown.
fn shade_landing_beacon(in: VertexOutput) -> vec4<f32> {
    let p = 2.0 * (in.local_uv - in.content_rect.xy) / (in.content_rect.zw-in.content_rect.xy) - 1.0;
    let d = length(p);
    let aa = max(fwidth(d),0.012);
    let rim = 1.0 - smoothstep(aa, 2.0*aa, abs(d-0.89));
    let bearing = atan2(p.y,p.x)/6.2831853 + 0.5;
    let arc = fract(4.0*(bearing-in.uv_rect.y));
    let brackets = smoothstep(0.015,0.08,arc)*(1.0-smoothstep(0.57,0.65,arc));
    let sweep = fract(in.uv_rect.y-bearing);
    let dial = smoothstep(0.42,0.52,d)*(1.0-smoothstep(0.85,0.89,d));
    let echo = 1.0-smoothstep(aa,2.0*aa,abs(d-(0.43+0.43*fract(in.uv_rect.y*2.0))));
    let marks = 1.0-smoothstep(0.023,0.060,min(abs(p.x),abs(p.y)));
    let signal = max(rim*brackets,max(dial*(0.43*echo+0.66*exp(-12.0*sweep)), marks*smoothstep(0.76,0.84,d)*(1.0-smoothstep(0.94,1.0,d))));
    let alpha = max(0.32*(1.0-smoothstep(0.87,0.94,d)),signal);
    let tint = mix(in.color.rgb,vec3<f32>(0.63,0.98,1.0),0.55);
    return vec4<f32>(mix(vec3<f32>(0.02,0.06,0.08),tint,clamp(signal/max(alpha,0.001),0.0,1.0)),alpha*in.color.a);
}

// ── Indicator zoom rule (shared by every zoom-scaled indicator) ─────────────────
// Size and position come from the world (tiles × zoom). Line widths and glow stay in a
// screen-pixel band, and fine detail fades as the indicator gets small on screen, so
// zooming never turns a ring into a fat tube or a range field into a smudge.
// `s` is the device pixel scale (CSS px → physical px).

// Factor for widths authored as a fraction of the radius: keeps them proportional
// between 28 and 90 CSS px of radius and holds them at those pixel sizes outside it.
fn indicator_stroke_scale(r_px: f32, s: f32) -> f32 {
    let r = max(r_px, 1.0);
    return clamp(r, 28.0 * s, 90.0 * s) / r;
}

// 0 when the indicator is too small on screen for decorative layers, 1 when roomy.
fn indicator_detail(r_px: f32, s: f32) -> f32 {
    return smoothstep(36.0 * s, 90.0 * s, r_px);
}

// Tactical ground selection / hover ghost ring (KIND_SELECTION_RING = 14.0).
// Single-quad procedural SDF: incandescent inner ring, 6 rotating outer segmented
// arcs, diagonal lock-on ticks, soft inward ground pool and radial neon bloom.
fn shade_selection_ring(in: VertexOutput) -> vec4<f32> {
    let p = in.local_uv * 2.0 - vec2<f32>(1.0, 1.0);
    let d = length(p);
    // Compute derivatives in uniform control flow before any early return.
    let aa = max(fwidth(d) * 1.15, 0.004);
    if (d >= 1.0) {
        return vec4<f32>(0.0);
    }

    let mode = clamp(in.uv_rect.x, 0.0, 1.0);
    let phase = in.uv_rect.y;
    let pulse = clamp(in.uv_rect.z, 0.0, 1.0);
    let acquire = clamp(in.uv_rect.w, 0.0, 1.0);

    // Shared zoom rule: widths and glow ride `k`, decorative layers ride `detail`.
    let s = max(in.face_dilate, 0.5);
    let r_px = 0.5 * max(in.quad_size.x, in.quad_size.y);
    let k = indicator_stroke_scale(r_px, s);
    let detail = indicator_detail(r_px, s);

    let r_main = 0.70;
    let r_outer = 0.84;
    let dist_main = abs(d - r_main) / k;
    let dist_outer = abs(d - r_outer) / k;

    // Primary luminous ring with bright incandescent core.
    let w_main = mix(0.017, 0.024, mode) + aa * 0.45 / k;
    let ring_main = 1.0 - smoothstep(w_main - aa / k, w_main + aa / k, dist_main);
    let ring_core = 1.0 - smoothstep(w_main * 0.36 - aa * 0.5 / k, w_main * 0.36 + aa * 0.7 / k, dist_main);

    // Outer concentric 6-segment tactical arcs (analytical angular AA avoids atan2 seam).
    let tau = 6.28318530718;
    let norm_ang = atan2(p.y, p.x) / tau + 0.5;
    let seg_count = 6.0;
    let seg_pos = fract((norm_ang - phase) * seg_count);
    let seg_edge = abs(seg_pos - 0.5);
    let ang_aa = max(aa / (max(d, 0.25) * tau) * seg_count * 1.4, 0.012);
    let seg_half = mix(0.31, 0.37, mode);
    let seg_mask = 1.0 - smoothstep(seg_half - ang_aa, seg_half + ang_aa, seg_edge);
    let w_outer = mix(0.014, 0.022, mode) + aa * 0.35 / k;
    let outer_ring = (1.0 - smoothstep(w_outer - aa / k, w_outer + aa / k, dist_outer)) * seg_mask * detail;
    let outer_core = (1.0 - smoothstep(w_outer * 0.38 - aa * 0.5 / k, w_outer * 0.38 + aa * 0.6 / k, dist_outer)) * seg_mask * detail;

    // Four 45-degree inner tactical lock-on ticks (Cartesian symmetry, active when selected).
    let diag = min(abs(p.x - p.y), abs(p.x + p.y)) * 0.70710678 / k;
    let tick_w = 0.017 + aa * 0.45 / k;
    let tick_line = 1.0 - smoothstep(tick_w - aa / k, tick_w + aa / k, diag);
    let tick_rad = smoothstep(0.57 - aa, 0.57 + aa, d) * (1.0 - smoothstep(0.68 - aa, 0.68 + aa, d));
    let ticks = tick_line * tick_rad * mode * detail;

    // Volumetric neon glow + inward ground aura + lock-on acquisition ripple.
    let edge_fade = 1.0 - smoothstep(0.92, 1.0, d);
    let glow_tight = exp(-14.0 * dist_main);
    let glow_soft = exp(-5.8 * dist_main) * edge_fade;
    let inner_pool = smoothstep(0.16, r_main, d) * (1.0 - smoothstep(r_main, r_main + 0.06, d));
    let inner_aura = inner_pool * inner_pool * mix(0.16, 0.32, mode);
    let outer_glow = exp(-18.0 * dist_outer) * seg_mask * mix(0.28, 0.46, mode) * edge_fade * detail;
    let sweep_r = mix(0.46, 0.93, 1.0 - acquire);
    let sweep_ring = exp(-22.0 * abs(d - sweep_r) / k) * acquire * 0.85 * edge_fade;

    let breath = 1.0 + (0.10 * pulse + 0.35 * acquire) * mode;
    let glow_strength = max(in.outline_color.a, 0.0);
    let lit = clamp(ring_main * 1.05 + outer_ring * 0.90 + ticks * 0.92, 0.0, 1.0);
    let core = clamp(ring_core * 0.85 + outer_core * 0.48 + ticks * 0.45 + sweep_ring * 0.50, 0.0, 1.0);
    let bloom = (glow_tight * 0.50 + glow_soft * 0.24 + inner_aura + outer_glow + sweep_ring) * glow_strength * breath;

    // Subtle dark contrast rim behind the main ring keeps bright highlights crisp over light terrain.
    let rim_shadow = (1.0 - smoothstep(w_main + 0.026, w_main + 0.052, dist_main)) * (1.0 - ring_main) * 0.28 * mode;
    let energy_a = clamp(max(lit, bloom), 0.0, 1.0);
    let combined_a = clamp(max(energy_a, rim_shadow), 0.0, 1.0) * edge_fade;
    let out_a = combined_a * in.color.a * globals.shader_params[__TEXT_OPACITY__].x;
    if (out_a <= 0.001) {
        return vec4<f32>(0.0);
    }

    let energy_rgb = mix(in.color.rgb, in.outline_color.rgb, clamp(core + acquire * 0.35, 0.0, 1.0))
        * (1.0 + 0.25 * core * mode + 0.45 * acquire);
    let shadow_weight = clamp((rim_shadow * (1.0 - energy_a)) / max(combined_a, 0.001), 0.0, 0.65);
    let final_rgb = mix(energy_rgb, vec3<f32>(0.02, 0.04, 0.05), shadow_weight);
    return vec4<f32>(final_rgb, out_a);
}

fn rgb2hsv(c: vec3<f32>) -> vec3<f32> {
    let k = vec4<f32>(0.0, -1.0 / 3.0, 2.0 / 3.0, -1.0);
    let p = mix(vec4<f32>(c.bg, k.wz), vec4<f32>(c.gb, k.xy), vec4<f32>(step(c.b, c.g)));
    let q = mix(vec4<f32>(p.xyw, c.r), vec4<f32>(c.r, p.yzx), vec4<f32>(step(p.x, c.r)));
    let d = q.x - min(q.w, q.y);
    let e = 1.0e-10;
    return vec3<f32>(abs(q.z + (q.w - q.y) / (6.0 * d + e)), d / (q.x + e), q.x);
}

fn hsv2rgb(c: vec3<f32>) -> vec3<f32> {
    let p = abs(fract(c.xxx + vec3<f32>(1.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - vec3<f32>(3.0));
    return c.z * mix(vec3<f32>(1.0), clamp(p - vec3<f32>(1.0), vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(c.y));
}

fn scale_rgb_value(rgb: vec3<f32>, v_scale: f32) -> vec3<f32> {
    var hsv = rgb2hsv(max(rgb, vec3<f32>(0.0)));
    hsv.z = clamp(hsv.z * v_scale, 0.0, 1.0);
    return hsv2rgb(hsv);
}

// Signed distance to a regular n-gon in Y-down local quad space (negative inside).
fn sd_polygon(p: vec2<f32>, radius: f32, sides: f32, rot: f32) -> f32 {
    let an = 3.14159265 / sides;
    let raw_a = atan2(p.y, p.x) - rot + an;
    let period = 2.0 * an;
    let a = (raw_a - period * floor(raw_a / period)) - an;
    return length(p) * cos(a) - radius * cos(an);
}

// Generated from BuildingMarkerShape so the map LOD and HUD badges share geometry.
__BUILDING_MARKER_LOD_FUNCTIONS__

// Procedural SDF building LOD marker (KIND_BUILDING_MARKER = 15.0).
// Draws an OpenFront-style player-colored polygon with crisp contrast border, optional
// silhouette glyph extracted from building_atlas.a, density stack rim, hover/selection
// highlight, and smooth cross-fade into the full building sprite.
fn shade_building_marker(in: VertexOutput) -> vec4<f32> {
    let p = in.local_uv - vec2<f32>(0.5, 0.5);
    let base_radius = building_marker_base_radius();
    let shape_id = in.content_rect.x;
    let glyph_alpha = clamp(in.content_rect.y, 0.0, 1.0);
    let sprite_blend = clamp(in.content_rect.z, 0.0, 1.0);
    let stack_hint = clamp(in.content_rect.w, 0.0, 1.0);
    let icon_fill = clamp(in.face_dilate, 0.25, 1.0);
    let highlight_w = max(in.outline_thickness, 0.0);
    let under_construction = in.outline_color.a > 0.5;

    // Uniform control flow: compute derivatives and sample atlas before any early return.
    let sdf = building_shape_sdf(p, base_radius, shape_id);
    let fw = max(fwidth(length(p)), 1e-4);

    let glyph_span = building_marker_glyph_span();
    let uv_span_ratio = mix(glyph_span * icon_fill, glyph_span, sprite_blend);
    let art_local = p / uv_span_ratio + vec2<f32>(0.5, 0.5);
    let art_in_bounds = step(0.0, art_local.x) * step(art_local.x, 1.0)
        * step(0.0, art_local.y) * step(art_local.y, 1.0);
    let art_uv = mix(
        in.uv_rect.xy,
        in.uv_rect.zw,
        clamp(art_local, vec2<f32>(0.0), vec2<f32>(1.0)),
    );
    let tex = textureSample(building_atlas, building_sampler, art_uv);

    let is_triangle = shape_id > 0.5 && shape_id < 1.5;
    let icon_p = p - vec2<f32>(
        0.0,
        select(0.0, building_marker_triangle_glyph_offset_y(), is_triangle),
    );
    let icon_local = icon_p / (glyph_span * icon_fill) + vec2<f32>(0.5, 0.5);
    let icon_in_bounds = step(0.0, icon_local.x) * step(icon_local.x, 1.0)
        * step(0.0, icon_local.y) * step(icon_local.y, 1.0);
    let icon_uv = vec2<f32>(
        mix(in.underlay_offset_y, in.underlay_softness, clamp(icon_local.x, 0.0, 1.0)),
        clamp(icon_local.y, 0.0, 1.0),
    );
    let icon_tex = textureSample(status_atlas, status_sampler, icon_uv);

    let fill_darken = globals.shader_params[__TEXT_LOD_BUILDING_FILL_DARKEN__].x;
    let border_darken = globals.shader_params[__TEXT_LOD_BUILDING_BORDER_DARKEN__].x;
    let glyph_darken = globals.shader_params[__TEXT_LOD_BUILDING_GLYPH_DARKEN__].x;

    let fill_rgb = select(scale_rgb_value(in.color.rgb, fill_darken), in.color.rgb, under_construction);
    let border_rgb = select(scale_rgb_value(in.outline_color.rgb, border_darken), in.outline_color.rgb, under_construction);

    let border_w = building_shape_border_w(shape_id);
    let shape_alpha = 1.0 - smoothstep(-fw, fw, sdf);
    let inner_mask = 1.0 - smoothstep(-fw, fw, sdf + border_w);
    var badge_rgb = mix(border_rgb, fill_rgb, inner_mask);

    // Dedicated LOD icon glyph sampled from status_atlas in mid-zoom tactical badge mode.
    let fill_lum = dot(fill_rgb, vec3<f32>(0.299, 0.587, 0.114));
    let glyph_rgb = select(
        scale_rgb_value(fill_rgb, glyph_darken),
        vec3<f32>(0.96, 0.97, 0.99),
        fill_lum < 0.25,
    );
    let glyph_mask = icon_tex.a * icon_in_bounds * inner_mask * glyph_alpha;
    badge_rgb = mix(badge_rgb, glyph_rgb, glyph_mask);

    // `outline_color.a` below zero = how much of it is drained (`set_building_power`).
    let drained = clamp(-in.outline_color.a, 0.0, 1.0);
    let power_px = 0.8 / max(in.quad_size.y * base_radius, 1.0);
    badge_rgb = building_power(badge_rgb, in.local_uv.x, 0.5 + p.y / (2.0 * base_radius), drained, power_px);

    // Subtle concentric outer rim indicating dense same-owner neighbors were thinned here.
    let stack_outer = 1.0 - smoothstep(-fw, fw, sdf - 0.064);
    let stack_inner = 1.0 - smoothstep(-fw, fw, sdf - 0.028);
    let stack_ring = clamp(stack_outer - stack_inner, 0.0, 1.0) * stack_hint * (1.0 - sprite_blend);

    // Hover / selection highlight outline band.
    let hl_outer = 1.0 - smoothstep(-fw, fw, sdf - highlight_w);
    let hl_band = clamp(hl_outer - shape_alpha, 0.0, 1.0) * step(0.001, highlight_w);

    let badge_a = clamp(max(shape_alpha, max(stack_ring * 0.85, hl_band)), 0.0, 1.0);
    var marker_rgb = badge_rgb;
    let stack_rgb = mix(fill_rgb, vec3<f32>(1.0), 0.55);
    marker_rgb = mix(marker_rgb, stack_rgb, stack_ring * (1.0 - shape_alpha));
    marker_rgb = mix(marker_rgb, vec3<f32>(0.96, 0.99, 1.0), hl_band);
    let marker_out_a = badge_a * (1.0 - sprite_blend) * in.color.a;

    // Cross-fade full-color building art over the fading SDF badge in the transition band.
    let sprite_rgb = building_power(
        tex.rgb * globals.shader_params[__TEXT_BUILDING_TINT__].rgb,
        art_local.x,
        (art_local.y - 0.05) / 0.9,
        drained,
        power_px,
    );
    let sprite_out_a = tex.a * art_in_bounds * sprite_blend * in.color.a;

    let combined_a = sprite_out_a + marker_out_a * (1.0 - sprite_out_a);
    let final_a = combined_a
        * globals.shader_params[__TEXT_BUILDING_OPACITY__].x
        * globals.shader_params[__TEXT_OPACITY__].x;
    if (final_a <= 0.001) {
        return vec4<f32>(0.0);
    }
    let combined_rgb = (sprite_rgb * sprite_out_a + marker_rgb * marker_out_a * (1.0 - sprite_out_a))
        / max(combined_a, 0.0001);
    return vec4<f32>(combined_rgb, final_a);
}

// ── Roads and railways (KIND_ROUTE = 16) ─────────────────────────────────────
// One quad per polyline leg; the whole look is procedural, so a leg costs one
// instance at every zoom and level. CPU packing (TextRenderer::push_route):
//   uv_rect       = [a.xy, b.xy] leg ends in quad-local pixels
//   content_rect  = [previous leg start - a, next leg end - b] (zero = none)
//   outline_color = [route distance at a (px), half width (px), level, seconds]
// Neighbouring legs split each corner along its bisector, so every pixel is
// shaded once and turns have neither a seam nor doubled alpha.
fn route_hash(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

fn route_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(route_hash(i), route_hash(i + vec2<f32>(1.0, 0.0)), w.x),
        mix(route_hash(i + vec2<f32>(0.0, 1.0)), route_hash(i + vec2<f32>(1.0, 1.0)), w.x),
        w.y,
    );
}

// Anti-aliased band: 1 inside `half`, 0 outside, `px` wide edge.
fn route_band(dist: f32, half: f32, px: f32) -> f32 {
    return 1.0 - smoothstep(half - px, half + px, dist);
}

// Vector from the nearest point of segment a→b to p.
fn route_offset(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
    return p - (a + ab * t);
}

// Offset from the nearest point of this leg or its neighbours.
fn route_nearest(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, prev: vec2<f32>, next: vec2<f32>) -> vec2<f32> {
    var q = route_offset(p, a, b);
    if (dot(prev, prev) > 0.0) {
        let o = route_offset(p, a + prev, a);
        if (dot(o, o) < dot(q, q)) { q = o; }
    }
    if (dot(next, next) > 0.0) {
        let o = route_offset(p, b, b + next);
        if (dot(o, o) < dot(q, q)) { q = o; }
    }
    return q;
}

// World position under a route pixel, interpolated from the leg's packed world
// ends; the cross offset is small (sub-tile) so an isotropic scale is enough.
fn route_world_along(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, wa: vec2<f32>, wb: vec2<f32>) -> vec2<f32> {
    let ab = b - a;
    let len = max(length(ab), 1e-3);
    let dir = ab / len;
    let t = clamp(dot(p - a, dir) / len, 0.0, 1.0);
    let q = p - (a + ab * t);
    let wdir = wb - wa;
    let wlen = length(wdir);
    if (wlen < 1e-4) {
        return wa;
    }
    let wperp = vec2<f32>(-wdir.y, wdir.x) / wlen;
    return mix(wa, wb, t) + wperp * (dot(q, vec2<f32>(-dir.y, dir.x)) * (wlen / len));
}

// Terrain light multiplier matching map.wgsl: elevation tint, mesh hillshade and
// cast shadows from the baked relief grid, plus the per-tile fine slope light.
fn route_terrain_mul(world: vec2<f32>, world_per_px: f32) -> f32 {
    if (globals.terrain_flags.x < 0.5 || globals.terrain_map.x < 1.0) {
        return 1.0;
    }
    let step = globals.terrain_relief.xy;
    let dims = globals.terrain_map / step + vec2<f32>(1.0);
    let grid_uv = (world / step + vec2<f32>(0.5)) / dims;
    let texel = textureSampleLevel(relief_atlas, font_sampler, grid_uv, 0.0);
    var light = relief_lighting(relief_lighting_factors(texel.xyz));
    let detail = relief_detail_weight(world_per_px);
    if detail > 0.0 {
        let surface = textureSampleLevel(terrain_atlas, font_sampler, world / globals.terrain_map, 0.0);
        light += relief_detail_delta(surface.yz, detail);
    }
    let tint = globals.terrain_relief.z + globals.terrain_relief.w * texel.w;
    return tint * relief_surface_gain(light, globals.shader_params[__RELIEF_LIGHT_TERRITORY__].x);
}

// Unit arm direction, or +X for an unused slot (normalize(0) is undefined).
fn route_arm_dir(v: vec2<f32>) -> vec2<f32> {
    let l = length(v);
    return select(vec2<f32>(1.0, 0.0), v / l, l > 1e-5);
}

// Levels 1-5: footpath, cart road, stone causeway, paved road, highway.
// Inputs are in half-widths: `along` the route, `x` signed across, `r` from the centre line.
// `marks` scales the painted lines (0 inside intersection pools).
// Returns surface colour and the edge radius (ragged for dirt).
fn route_road(level: i32, along: f32, x: f32, r: f32, px: f32, light: f32, detail: f32, marks: f32) -> vec4<f32> {
    let grain = route_noise(vec2<f32>(along * 1.7, x * 2.0));
    var rgb = vec3<f32>(0.0);
    var edge = 1.0;
    if (level <= 2) {
        let cart = select(0.0, 1.0, level == 2);
        edge = 1.0 + (route_noise(vec2<f32>(along * 0.9, sign(x) * 7.0)) - 0.5) * mix(0.32, 0.16, cart) * detail;
        rgb = mix(
            mix(vec3<f32>(0.33, 0.22, 0.12), vec3<f32>(0.44, 0.32, 0.18), cart),
            mix(vec3<f32>(0.45, 0.32, 0.18), vec3<f32>(0.57, 0.43, 0.27), cart),
            grain,
        );
        let rut = route_band(abs(r - 0.45), mix(0.08, 0.11, cart), px);
        rgb *= 1.0 - rut * mix(0.22, 0.34, cart) * detail;
        if (level <= 1) {
            let grass = smoothstep(0.55, 0.8, route_noise(vec2<f32>(along * 2.3, x * 3.1))) * smoothstep(0.3, 0.9, r);
            rgb = mix(rgb, vec3<f32>(0.19, 0.26, 0.10), grass * 0.85 * detail);
        } else {
            let g = vec2<f32>(along * 2.0, x * 3.0);
            let f = (fract(g) - 0.5) * vec2<f32>(1.0, 0.66);
            let pebble = step(0.8, route_hash(floor(g) + 17.0)) * route_band(length(f), 0.2, px * 3.0);
            rgb = mix(rgb, vec3<f32>(0.68, 0.62, 0.52), pebble * detail);
            rgb *= 1.0 - 0.16 * smoothstep(0.78, 0.95, r) * detail;
        }
    } else if (level == 3) {
        // Raised limestone causeway: running-bond blocks and a lit curb.
        let v = (clamp(x, -1.0, 1.0) + 1.0) * 1.5;
        let row = min(floor(v), 2.0);
        let u = along * 1.1 + row * 0.5;
        let f = vec2<f32>(fract(u), fract(v));
        let joint = min(min(f.x, 1.0 - f.x) / 1.1, min(f.y, 1.0 - f.y) / 1.5);
        let stone = mix(vec3<f32>(0.64, 0.59, 0.48), vec3<f32>(0.80, 0.75, 0.63), route_hash(vec2<f32>(floor(u), row) + 3.0))
            * (0.92 + 0.08 * grain);
        rgb = mix(stone, stone * 0.55, route_band(joint, 0.045, px) * detail);
        let curb = smoothstep(0.80 - px, 0.80 + px, r);
        rgb = mix(rgb, vec3<f32>(0.84, 0.80, 0.70) * (1.0 + 0.35 * light * detail), curb);
    } else if (level == 4) {
        // Paved road: gravel shoulders, white edge lines, dashed centre.
        rgb = vec3<f32>(0.26, 0.26, 0.27) * (0.9 + 0.2 * grain);
        let shoulder = smoothstep(0.80 - px, 0.80 + px, r);
        rgb = mix(rgb, vec3<f32>(0.47, 0.42, 0.33) * (0.9 + 0.2 * grain), shoulder);
        let edge_line = route_band(abs(r - 0.70), 0.045, px);
        let dash = route_band(r, 0.05, px) * step(fract(along * 0.35), 0.5);
        rgb = mix(rgb, vec3<f32>(0.86, 0.85, 0.80), max(edge_line, dash) * detail * marks);
    } else {
        // Highway: dark asphalt, concrete median, dashed lanes, solid edges.
        rgb = vec3<f32>(0.15, 0.15, 0.17) * (0.9 + 0.2 * grain);
        rgb = mix(rgb, vec3<f32>(0.30, 0.30, 0.31), smoothstep(0.88 - px, 0.88 + px, r));
        let edge_line = route_band(abs(r - 0.82), 0.04, px);
        let lane = route_band(abs(r - 0.47), 0.035, px) * step(fract(along * 0.3), 0.45);
        rgb = mix(rgb, vec3<f32>(0.88, 0.88, 0.84), max(edge_line, lane) * detail * marks);
        rgb = mix(rgb, vec3<f32>(0.95, 0.74, 0.22), route_band(abs(r - 0.15), 0.025, px) * detail * marks);
        rgb = mix(rgb, vec3<f32>(0.64, 0.64, 0.62) * (1.0 + 0.4 * light), route_band(r, 0.09, px));
    }
    // Embankment: the side facing the light is brighter, the far side darker.
    rgb *= 1.0 + 0.22 * light * smoothstep(0.6, 1.0, r) * detail;
    return vec4<f32>(rgb, edge);
}

// Levels 6-8: steam railway, electric railway, maglev guideway.
fn route_rail(level: i32, along: f32, x: f32, r: f32, px: f32, light: f32, detail: f32, time: f32) -> vec3<f32> {
    let grain = route_hash(floor(vec2<f32>(along * 7.0, x * 7.0)));
    if (level >= 8) {
        let cyan = vec3<f32>(0.25, 0.85, 1.0);
        var rgb = vec3<f32>(0.07, 0.08, 0.11) + 0.10 * (1.0 - r) * (0.5 + 0.5 * light);
        rgb = mix(rgb, cyan, route_band(abs(r - 0.86), 0.04, px) * 0.9 * detail);
        rgb = mix(rgb, vec3<f32>(0.03, 0.04, 0.06), route_band(r, 0.22, px) * detail);
        let phase = fract(along * 0.22 - time * 0.8);
        let pulse = smoothstep(0.0, 0.08, phase) * (1.0 - smoothstep(0.08, 0.3, phase));
        rgb += cyan * (exp(-(r * r) / 0.008) * 0.9 + pulse * (1.0 - smoothstep(0.0, 0.6, r)) * 0.8);
        return rgb;
    }
    var rgb = vec3<f32>(0.0);
    var rail_dark = vec3<f32>(0.0);
    var rail_bright = vec3<f32>(0.0);
    if (level <= 6) {
        // Steam era: brown gravel ballast, timber ties, iron rails.
        rgb = mix(vec3<f32>(0.27, 0.25, 0.23), vec3<f32>(0.43, 0.40, 0.36), grain);
        let tie = step(fract(along * 1.05), 0.36) * route_band(r, 0.80, px);
        let wood = vec3<f32>(0.33, 0.20, 0.10) * (0.8 + 0.35 * route_noise(vec2<f32>(along * 8.0, x * 1.5)));
        rgb = mix(rgb, wood, tie * detail);
        rail_dark = vec3<f32>(0.24, 0.23, 0.22);
        rail_bright = vec3<f32>(0.70, 0.66, 0.60);
    } else {
        // Electric era: grey ballast, concrete sleepers, polished steel, catenary.
        rgb = mix(vec3<f32>(0.33, 0.34, 0.35), vec3<f32>(0.46, 0.47, 0.48), grain);
        let sleeper = step(fract(along * 1.3), 0.28) * route_band(r, 0.74, px);
        rgb = mix(rgb, vec3<f32>(0.62, 0.62, 0.60), sleeper * detail);
        let pole = step(fract(along * 0.16), 0.05) * smoothstep(0.86, 0.9, r) * step(x, 0.0);
        rgb = mix(rgb, vec3<f32>(0.16, 0.17, 0.19), pole * detail);
        rail_dark = vec3<f32>(0.50, 0.54, 0.58);
        rail_bright = vec3<f32>(0.96, 0.98, 1.0);
    }
    let rail_r = 0.46;
    let rail_half = 0.075;
    let s = clamp((r - rail_r) / rail_half, -1.0, 1.0);
    let rail = route_band(abs(r - rail_r), rail_half, px);
    let head = mix(rail_dark, rail_bright, smoothstep(0.1, 0.9, light * s) * 0.8 + 0.1);
    rgb = mix(rgb, head, rail);
    if (level >= 7) {
        rgb *= 1.0 - 0.35 * route_band(r, 0.025, px) * detail;
    }
    rgb *= 1.0 + 0.25 * light * smoothstep(0.75, 1.0, r) * detail;
    return rgb;
}

fn shade_route(in: VertexOutput) -> vec4<f32> {
    let p = in.local_uv * in.quad_size;
    let a = in.uv_rect.xy;
    let b = in.uv_rect.zw;
    let prev = in.content_rect.xy;
    let next = in.content_rect.zw;
    let len = max(length(b - a), 1e-3);
    let dir = (b - a) / len;
    if (dot(prev, prev) > 0.0 && dot(p - a, dir - normalize(prev)) < 0.0) {
        return vec4<f32>(0.0);
    }
    if (dot(next, next) > 0.0 && dot(p - b, dir + normalize(next)) >= 0.0) {
        return vec4<f32>(0.0);
    }
    let hw = max(in.outline_color.y, 0.5);
    let q = route_nearest(p, a, b, prev, next);
    let d = length(q);
    let r = d / hw;
    let px = 1.0 / hw;
    let along = (in.outline_color.x + clamp(dot(p - a, dir), 0.0, len)) / hw;
    let x = dot(p - a, vec2<f32>(-dir.y, dir.x)) / hw;
    let detail = smoothstep(1.5, 4.0, hw);
    let n = select(vec2<f32>(0.0), q / d, d > 1e-4);
    let sun2 = select(
        vec2<f32>(-0.6, -0.8),
        vec2<f32>(-0.7071, -0.7071),
        globals.terrain_flags.x > 0.5,
    );
    let light = dot(n, sun2);
    let level = i32(in.outline_color.z + 0.5);

    var rgb = vec3<f32>(0.0);
    var edge = 1.0;
    if (level >= 6) {
        rgb = route_rail(level, along, x, r, px, light, detail, in.outline_color.w);
    } else {
        let road = route_road(level, along, x, r, px, light, detail, 1.0);
        rgb = road.rgb;
        edge = road.w;
    }
    let wa = vec2<f32>(in.face_dilate, in.outline_thickness);
    let wb = vec2<f32>(in.underlay_offset_y, in.underlay_softness);
    rgb *= route_terrain_mul(route_world_along(p, a, b, wa, wb), length(wb - wa) / len);
    let cov = route_band(r, edge, px);
    // Soft drop shadow toward the bottom right, under the road only.
    let shadow_off = vec2<f32>(max(hw * 0.22, 1.0));
    let ds = length(route_nearest(p - shadow_off, a, b, prev, next)) / hw;
    let shadow = (1.0 - smoothstep(0.85, 1.3, ds)) * (0.12 + 0.03 * f32(level)) * (1.0 - cov);
    let alpha = cov + shadow;
    if (alpha <= 1e-4) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(rgb * cov / alpha, alpha * in.color.a * globals.shader_params[__TEXT_OPACITY__].x);
}

// ── Road / railway intersection pool (KIND_ROUTE_JUNCTION = 18) ──────────────
// One quad per junction node, drawn after the legs. CPU packing
// (TextRenderer::push_route_junction):
//   uv_rect       = [center.xy, pool radius, max half width] in quad-local pixels
//   content_rect  = arm dirs 1-2 (unit, away from center)
//   outline_color = [arm dir 3.xy, level, seconds]
//   face_dilate / outline_thickness = arm dir 4.xy
//   underlay_offset_y = arm count; underlay_softness = world units per pixel
//   color         = [world center.xy, unused, opacity]
// The pool is the union of the arm capsules inside the radius: it overdraws the
// legs' rounded caps and their shadows into one surface, without painted lines,
// so crossings read as a single seamless intersection instead of stacked sticks.
fn shade_route_junction(in: VertexOutput) -> vec4<f32> {
    let p = in.local_uv * in.quad_size;
    let c = in.uv_rect.xy;
    let radius = max(in.uv_rect.z, 1.0);
    let hw = max(in.uv_rect.w, 0.5);
    let px = 1.0 / hw;
    let count = clamp(i32(in.underlay_offset_y + 0.5), 2, 4);
    let d0 = route_arm_dir(in.content_rect.xy);
    let d1 = route_arm_dir(in.content_rect.zw);
    let shadow_off = vec2<f32>(max(hw * 0.22, 1.0));
    var d = 1e9;
    var d_ext = 1e9;
    var ds = 1e9;
    var q = vec2<f32>(0.0);
    var dir = d0;
    for (var i = 0; i < count; i = i + 1) {
        // Avoid `array<vec2<f32>, 4>`: Mali GLSL ES 3.00 rejects `vec2[4]` with S0032.
        var arm = d0;
        if (i == 1) {
            arm = d1;
        } else if (i == 2) {
            arm = route_arm_dir(in.outline_color.xy);
        } else if (i == 3) {
            arm = route_arm_dir(vec2<f32>(in.face_dilate, in.outline_thickness));
        }
        let o = route_offset(p, c, c + arm * radius);
        let l = dot(o, o);
        if (l < d * d) {
            d = sqrt(l);
            q = o;
            dir = arm;
        }
        // Extended union approximates the legs continuing out of the pool, so
        // the pool's drop shadow never darkens the road surface beyond it.
        d_ext = min(d_ext, length(route_offset(p, c, c + arm * (radius + hw * 3.0))));
        ds = min(ds, length(route_offset(p - shadow_off, c, c + arm * radius)));
    }
    let r = d / hw;
    let along = dot(p - c, dir) / hw;
    let x = dot(q, vec2<f32>(-dir.y, dir.x)) / hw;
    let detail = smoothstep(1.5, 4.0, hw);
    let n = select(vec2<f32>(0.0), q / max(d, 1e-4), d > 1e-4);
    let sun2 = select(
        vec2<f32>(-0.6, -0.8),
        vec2<f32>(-0.7071, -0.7071),
        globals.terrain_flags.x > 0.5,
    );
    let light = dot(n, sun2);
    let level = i32(in.outline_color.z + 0.5);

    var rgb = vec3<f32>(0.0);
    var edge = 1.0;
    if (level >= 6) {
        rgb = route_rail(level, along, x, r, px, light, detail, in.outline_color.w);
    } else {
        let road = route_road(level, along, x, r, px, light, detail, 0.0);
        rgb = road.rgb;
        edge = road.w;
    }
    rgb *= route_terrain_mul(in.color.xy + (p - c) * in.underlay_softness, in.underlay_softness);
    let cov = route_band(r, edge, px);
    // 1.45 half-widths: covers the legs' surface plus their drop-shadow band,
    // so the two shadows never stack in the notch between arms.
    let on_legs = route_band(d_ext / hw, 1.45, px * 2.0);
    let shadow = (1.0 - smoothstep(0.85, 1.3, ds / hw))
        * (0.12 + 0.03 * f32(level))
        * (1.0 - cov)
        * (1.0 - on_legs);
    let alpha = cov + shadow;
    if (alpha <= 1e-4) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(rgb * cov / alpha, alpha * in.color.a * globals.shader_params[__TEXT_OPACITY__].x);
}

// ── Building range field (KIND_RANGE_FIELD = 17) ─────────────────────────────
// Ground area of influence in one quad. uv_rect = [style, time_secs, deploy, reduced];
// face_dilate = px scale; outline_thickness = rim px; color = tint (a = opacity);
// outline_color = accent rgb + bloom gain. Styles: 0 territory, 1 defense,
// 2 air defense, 3 forbidden. All periods divide the CPU time wrap (240 s).

// Distance (cell units) from `p` to the nearest edge of a unit hex lattice.
fn range_hex_edge(p: vec2<f32>) -> f32 {
    let r = vec2<f32>(1.0, 1.7320508);
    let h = r * 0.5;
    let a = p - r * floor(p / r) - h;
    let q0 = p - h;
    let b = q0 - r * floor(q0 / r) - h;
    let g = select(b, a, dot(a, a) < dot(b, b));
    let q = abs(g);
    return 0.5 - max(dot(q, vec2<f32>(0.5, 0.8660254)), q.x);
}

// Front-to-back premultiplied accumulation.
fn range_over(acc: vec4<f32>, rgb: vec3<f32>, a: f32) -> vec4<f32> {
    let k = clamp(a, 0.0, 1.0) * (1.0 - acc.a);
    return vec4<f32>(acc.rgb + rgb * k, acc.a + k);
}

// 1 on a line of half-width `w` px at distance `dist` px.
fn range_line(dist: f32, w: f32, aa: f32) -> f32 {
    return 1.0 - smoothstep(w, w + aa, dist);
}

fn shade_range_field(in: VertexOutput) -> vec4<f32> {
    let span = max(in.content_rect.zw - in.content_rect.xy, vec2<f32>(1e-5));
    let r = max(0.5 * span.x * in.quad_size.x, 1.0);
    let pp = (in.local_uv - 0.5 * (in.content_rect.xy + in.content_rect.zw)) * in.quad_size;
    let dpx = length(pp);
    // Derivatives in uniform control flow, before any early return.
    let aa = max(fwidth(dpx), 0.6);

    let style = in.uv_rect.x;
    let t = in.uv_rect.y;
    let deploy = clamp(in.uv_rect.z, 0.0, 1.0);
    let moving = 1.0 - step(0.5, in.uv_rect.w);
    let s = max(in.face_dilate, 0.5);
    let grow = 1.0 - (1.0 - deploy) * (1.0 - deploy) * (1.0 - deploy);
    let rr = r * mix(0.70, 1.0, grow);
    let rim_w = max(in.outline_thickness, 1.0);
    let glow_w = max(rim_w * 3.0, 5.0 * s);
    if (dpx > rr + glow_w * 3.2 + rim_w) {
        return vec4<f32>(0.0);
    }

    let tau = 6.2831853;
    let d = dpx / rr;
    let e = dpx - rr;
    // Shared zoom rule: rim, fill and bloom always draw; fixed-pixel decoration needs room.
    let detail = indicator_detail(rr, s);
    let bearing = atan2(pp.y, pp.x) / tau + 0.5;
    let inside = 1.0 - smoothstep(-aa, aa, e);
    let territory = 1.0 - step(0.5, style);
    let defense = step(0.5, style) * (1.0 - step(1.5, style));
    let air = step(1.5, style) * (1.0 - step(2.5, style));
    let forbid = step(2.5, style);

    let base = in.color.rgb;
    let accent = in.outline_color.rgb;
    let gain = max(in.outline_color.a, 0.0);
    let hot = mix(accent, vec3<f32>(1.0), 0.55);

    // Rim: white-hot core, colored body, bloom on both sides, dark contrast outside.
    let rim_body = range_line(abs(e), rim_w * 0.5, aa);
    let rim_core = range_line(abs(e), rim_w * 0.16, aa);
    let bloom = (exp(-max(e, 0.0) / glow_w) * step(0.0, e) * 0.50
        + exp(-max(-e, 0.0) / (glow_w * 1.7)) * (1.0 - step(0.0, e)) * 0.62) * gain;
    let shadow = smoothstep(rim_w * 0.5, rim_w * 0.5 + 1.5 * s, e)
        * (1.0 - smoothstep(rim_w * 0.5 + 2.0 * s, rim_w * 0.5 + 5.0 * s, e));

    // Bearing ticks inside the rim: 72 minor, every sixth major. Fade out when crowded.
    let tick_pos = bearing * 72.0;
    let tick_i = round(tick_pos);
    let arc_px = tau * rr / 72.0;
    let major = 1.0 - step(0.01, fract(tick_i / 6.0 + 0.001));
    let tick_len = mix(4.5, 10.0, major) * s;
    let ticks = range_line(abs(tick_pos - tick_i) * arc_px, mix(0.5, 0.8, major) * s, aa)
        * step(0.0, -e) * range_line(-e, tick_len, aa)
        * smoothstep(3.0 * s, 7.0 * s, arc_px) * (1.0 - forbid);

    // Inner dashed ring at a fixed pixel inset, slowly rotating.
    let inset = rr - 15.0 * s;
    let dash = step(fract((bearing - t / 48.0 * moving) * 60.0), 0.55);
    let inner_ring = range_line(abs(dpx - inset), 0.6 * s, aa) * dash
        * step(0.0, inset - 6.0 * s) * (1.0 - forbid);

    // Pulse wave from the center outward; while deploying, the opening front instead.
    let w = fract(t / 2.4);
    let pulse = exp(-abs(dpx - w * rr) / (2.6 * s)) * (1.0 - w) * (1.0 - w)
        * smoothstep(0.0, 0.12, w) * moving * (territory + defense) * 0.55 * inside;
    let front = exp(-abs(d - grow) * rr / (4.0 * s)) * (1.0 - deploy);

    // Territory: hex lattice toward the edge, shimmering with the pulse.
    let cell = max(rr / 6.0, 12.0 * s);
    let hex = range_line(range_hex_edge(pp / cell) * cell, 0.45 * s, aa)
        * smoothstep(0.30, 0.95, d) * inside
        * (0.40 + 0.60 * exp(-abs(d - w) * 5.0 * moving)) * territory;

    // Defense: radar beam with a fading tail, range bands at 1/3 and 2/3, cardinal brackets.
    let lag = fract(fract(t / 3.0) - bearing);
    let lag_px = min(lag, 1.0 - lag) * tau * dpx;
    let beam = range_line(lag_px, 0.8 * s, aa) * smoothstep(0.05, 0.2, d) * inside;
    let tail = exp(-lag * 8.0) * smoothstep(0.08, 0.35, d) * inside;
    let band_px = min(abs(dpx - rr / 3.0), abs(dpx - rr * 2.0 / 3.0));
    let bands = range_line(band_px, 0.55 * s, aa) * step(fract(bearing * 64.0), 0.4);
    let quarter_px = abs(fract(bearing * 4.0 + 0.5) - 0.5) * tau * rr / 4.0;
    let brackets = range_line(quarter_px, 7.0 * s, aa)
        * smoothstep(rim_w * 0.5, rim_w * 0.5 + aa, e)
        * range_line(e - rim_w * 0.5, 4.0 * s, aa);

    // Air defense: latitude rings, spokes, two counter-rotating sweeps.
    let lat = d * 5.0;
    let lat_px = abs(lat - round(lat)) * rr / 5.0;
    let lats = range_line(lat_px, 0.5 * s, aa) * smoothstep(0.1, 0.3, d) * inside;
    let spoke = bearing * 12.0;
    let spokes = range_line(abs(spoke - round(spoke)) * tau * dpx / 12.0, 0.45 * s, aa)
        * smoothstep(0.15, 0.4, d) * inside;
    let lag_a = fract(fract(t / 2.0) - bearing);
    let lag_b = fract(bearing + fract(t / 3.0));
    let twin = (exp(-lag_a * 14.0) + exp(-lag_b * 14.0)) * smoothstep(0.1, 0.5, d) * inside;

    // Forbidden: hazard hatch drifting diagonally.
    let hatch_u = (pp.x + pp.y) * 0.70710678 / (10.0 * s) - t * 0.5 * moving;
    let hatch = smoothstep(0.28, 0.28 + aa / (10.0 * s), abs(fract(hatch_u) - 0.5)) * inside;

    let fill = (0.045 + 0.13 * d * d * d) * inside * (1.0 - forbid)
        + (0.10 + 0.06 * d * d) * inside * forbid;

    var acc = vec4<f32>(0.0);
    acc = range_over(acc, hot, rim_core * (0.95 + 0.05 * gain));
    acc = range_over(acc, mix(base, accent, 0.45), rim_body);
    acc = range_over(acc, hot, front * 0.85);
    acc = range_over(acc, accent, ticks * 0.80);
    acc = range_over(acc, accent, brackets * 0.90 * defense * detail);
    acc = range_over(acc, hot, beam * 0.70 * defense * moving * detail);
    acc = range_over(acc, accent, inner_ring * 0.42 * detail);
    acc = range_over(acc, hot, pulse * detail);
    acc = range_over(acc, accent, hex * 0.34 * detail);
    acc = range_over(acc, accent, bands * 0.30 * defense * detail);
    acc = range_over(acc, accent, (lats * 0.24 + spokes * 0.16) * air * detail);
    acc = range_over(acc, mix(base, accent, 0.5), twin * 0.22 * air * moving * detail);
    acc = range_over(acc, mix(base, accent, 0.35), tail * 0.24 * defense * moving * detail);
    acc = range_over(acc, base, hatch * 0.26 * forbid * mix(0.5, 1.0, detail));
    acc = range_over(acc, base, bloom);
    acc = range_over(acc, base, fill);
    acc = range_over(acc, vec3<f32>(0.015, 0.025, 0.035), shadow * 0.42);

    let opacity = in.color.a * smoothstep(0.0, 0.25, deploy) * globals.shader_params[__TEXT_OPACITY__].x;
    let out_a = acc.a * opacity;
    if (out_a <= 0.001) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(acc.rgb / max(acc.a, 1e-4), out_a);
}

// StarCraft-inspired tactical ground order confirmation burst (KIND_ORDER_PING = 19.0).
// Single-quad procedural SDF: inward-converging directional chevrons, expanding
// shockwave ripple(s), rotating segmented ring, center diamond pip, and neon glow.
fn shade_order_ping(in: VertexOutput) -> vec4<f32> {
    let p = in.local_uv * 2.0 - vec2<f32>(1.0, 1.0);
    let d = length(p);
    // Compute derivatives in uniform control flow before any early return.
    let aa = max(fwidth(d) * 1.15, 0.005);
    if (d >= 1.0) {
        return vec4<f32>(0.0);
    }

    let t = clamp(in.uv_rect.x, 0.0, 1.0);
    let style = in.uv_rect.y;
    let reduced = in.uv_rect.z > 0.5;
    let is_assault = style > 0.5 && style < 1.5;
    let is_transport = style > 1.5 && style < 2.5;

    let s = max(in.face_dilate, 0.5);
    let r_px = 0.5 * max(in.quad_size.x, in.quad_size.y);
    let k = indicator_stroke_scale(r_px, s);

    // 1) Four inward-converging StarCraft chevrons (diagonal 45 deg for assaults).
    let rot45 = vec2<f32>(p.x + p.y, p.y - p.x) * 0.70710678;
    let fp = select(p, rot45, is_assault);
    let ap = abs(fp);
    let q = select(vec2<f32>(ap.y, ap.x), ap, ap.x >= ap.y);

    let snap_t = clamp(t / 0.58, 0.0, 1.0);
    let snap = select(1.0 - pow(max(1.0 - snap_t, 0.0001), 3.0), 0.72, reduced);
    let tip_r = mix(0.66, 0.23, snap);
    let arm_len = mix(0.20, 0.145, snap);
    let cv = vec2<f32>(q.x - tip_r, q.y);
    let ch = clamp((cv.x + cv.y) / max(2.0 * arm_len, 0.001), 0.0, 1.0);
    let chev_d = length(cv - vec2<f32>(arm_len * ch, arm_len * ch)) / k;
    let chev_w = 0.024 + aa * 0.45 / k;
    let chev_alpha = smoothstep(0.0, 0.08, t) * (1.0 - smoothstep(0.52, 0.96, t));
    let chev_mask = (1.0 - smoothstep(chev_w - aa / k, chev_w + aa / k, chev_d)) * chev_alpha;
    let chev_core = (1.0 - smoothstep(chev_w * 0.36 - aa * 0.5 / k, chev_w * 0.36 + aa * 0.7 / k, chev_d)) * chev_alpha;

    // 2) Expanding outer shockwave ripple (+ trailing wake for transport boats / inner pulse for assault).
    let rip_t = select(1.0 - pow(max(1.0 - t, 0.0001), 2.2), 0.62, reduced);
    let rip_r = mix(0.16, 0.94, rip_t);
    let rip_w = mix(0.036, 0.015, t) + aa * 0.45 / k;
    let rip_d = abs(d - rip_r) / k;
    let rip_a = smoothstep(0.0, 0.06, t) * (1.0 - smoothstep(0.32, 1.0, t));
    let rip_mask = (1.0 - smoothstep(rip_w - aa / k, rip_w + aa / k, rip_d)) * rip_a;

    let t2 = clamp((t - 0.16) / 0.84, 0.0, 1.0);
    let rip2_t = select(1.0 - pow(max(1.0 - t2, 0.0001), 2.0), 0.42, reduced);
    let rip2_r = mix(0.14, 0.90, rip2_t);
    let rip2_d = abs(d - rip2_r) / k;
    let rip2_a = select(0.0, smoothstep(0.0, 0.08, t2) * (1.0 - smoothstep(0.30, 1.0, t2)), is_transport);
    let rip2_mask = (1.0 - smoothstep(rip_w - aa / k, rip_w + aa / k, rip2_d)) * rip2_a;

    let tin = clamp(t / 0.55, 0.0, 1.0);
    let rip_in_r = mix(0.10, 0.56, select(tin, 0.5, reduced));
    let rip_in_d = abs(d - rip_in_r) / k;
    let rip_in_a = select(0.0, smoothstep(0.0, 0.08, tin) * (1.0 - smoothstep(0.35, 1.0, tin)), is_assault);
    let rip_in_mask = (1.0 - smoothstep(0.018 + aa * 0.4 / k - aa / k, 0.018 + aa * 0.4 / k + aa / k, rip_in_d)) * rip_in_a;

    // 3) Rotating segmented tactical lock-on ring.
    let tau = 6.28318530718;
    let norm_ang = atan2(p.y, p.x) / tau + 0.5;
    let seg_count = select(6.0, 4.0, is_transport);
    let rot_phase = select(t * 0.34, 0.06, reduced);
    let seg_pos = fract((norm_ang - rot_phase) * seg_count);
    let seg_edge = abs(seg_pos - 0.5);
    let ang_aa = max(aa / (max(d, 0.25) * tau) * seg_count * 1.4, 0.014);
    let seg_mask = 1.0 - smoothstep(0.28 - ang_aa, 0.28 + ang_aa, seg_edge);
    let seg_r = mix(0.42, 0.62, select(t, 0.5, reduced));
    let seg_d = abs(d - seg_r) / k;
    let seg_w = 0.019 + aa * 0.35 / k;
    let seg_a = smoothstep(0.04, 0.16, t) * (1.0 - smoothstep(0.56, 1.0, t));
    let outer_seg = (1.0 - smoothstep(seg_w - aa / k, seg_w + aa / k, seg_d)) * seg_mask * seg_a;

    // 4) Center impact diamond pip flashing at t = 0..0.44.
    let pip_d = (abs(p.x) + abs(p.y)) * 0.70710678;
    let pip_r = mix(0.055, 0.125, clamp(t / 0.35, 0.0, 1.0));
    let pip_a = (1.0 - smoothstep(0.06, 0.44, t)) * smoothstep(0.0, 0.04, t);
    let pip_mask = (1.0 - smoothstep(pip_r - aa, pip_r + aa, pip_d)) * pip_a;

    let edge_fade = 1.0 - smoothstep(0.92, 1.0, d);
    let lit = clamp(chev_mask + rip_mask * 0.92 + rip2_mask * 0.78 + rip_in_mask * 0.85 + outer_seg * 0.85 + pip_mask, 0.0, 1.0);
    let core = clamp(chev_core * 0.9 + pip_mask * 0.95 + rip_mask * 0.35, 0.0, 1.0);

    let glow_gain = max(in.outline_color.a, 0.0);
    let glow = (
        exp(-11.0 * chev_d) * chev_alpha * 0.52 +
        exp(-14.0 * rip_d) * rip_a * 0.44 +
        exp(-15.0 * seg_d) * seg_mask * seg_a * 0.32 +
        exp(-18.0 * pip_d) * pip_a * 0.36
    ) * glow_gain * edge_fade;

    // Subtle dark contrast halo keeps neon green readable over sand/snow/water tiles.
    let min_shape = min(chev_d, min(rip_d, seg_d));
    let rim_shadow = (1.0 - smoothstep(0.032, 0.068, min_shape)) * (1.0 - lit) * 0.32 * max(chev_alpha, rip_a);

    let energy_a = clamp(max(lit, glow), 0.0, 1.0);
    let combined_a = clamp(max(energy_a, rim_shadow), 0.0, 1.0) * edge_fade;
    let out_a = combined_a * in.color.a * globals.shader_params[__TEXT_OPACITY__].x;
    if (out_a <= 0.001) {
        return vec4<f32>(0.0);
    }

    let energy_rgb = mix(in.color.rgb, in.outline_color.rgb, clamp(core, 0.0, 1.0)) * (1.0 + 0.32 * core);
    let shadow_weight = clamp((rim_shadow * (1.0 - energy_a)) / max(combined_a, 0.001), 0.0, 0.68);
    let final_rgb = mix(energy_rgb, vec3<f32>(0.015, 0.04, 0.03), shadow_weight);
    return vec4<f32>(final_rgb, out_a);
}

// Single-quad marching dashed tactical order vector (KIND_ORDER_LINE = 20.0).
fn shade_order_line(in: VertexOutput) -> vec4<f32> {
    let p = in.local_uv * in.quad_size;
    let s = max(in.face_dilate, 0.5);
    let aa = max(max(fwidth(p.x), fwidth(p.y)), 0.75 * s);

    let a = in.uv_rect.xy;
    let b = in.uv_rect.zw;
    let ba = b - a;
    let len_sq = max(dot(ba, ba), 1.0);
    let seg_len = sqrt(len_sq);
    let proj = clamp(dot(p - a, ba) / len_sq, 0.0, 1.0);
    let along = proj * seg_len;
    let dist = length((p - a) - ba * proj);

    let half_w = max(in.content_rect.x * 0.5, 0.5);
    let dash_len = max(in.content_rect.y, 4.0);
    let phase = in.content_rect.z;
    let dash_pos = fract(along / dash_len - phase);
    let dash_aa = clamp((aa * 1.1) / dash_len, 0.02, 0.2);
    let dash_mask = smoothstep(0.08 - dash_aa, 0.08 + dash_aa, dash_pos)
        * (1.0 - smoothstep(0.58 - dash_aa, 0.58 + dash_aa, dash_pos));

    let end_pad = min(seg_len * 0.22, 22.0 * s);
    let arrow_len = max(in.outline_thickness, 0.0);
    let shaft_end_fade = select(
        smoothstep(0.0, max(end_pad, 1.0), seg_len - along),
        1.0 - smoothstep(seg_len - arrow_len * 0.8, seg_len - arrow_len * 0.35, along),
        arrow_len > 0.5,
    );
    let end_fade = smoothstep(0.0, max(end_pad, 1.0), along) * shaft_end_fade;

    let line_core = 1.0 - smoothstep(half_w - aa * 0.65, half_w + aa * 0.65, dist);
    let bloom = exp(-dist / max(half_w * 2.2, 2.0)) * 0.45;
    let active_dash = mix(0.28, 1.0, dash_mask);
    let rim_shadow = (1.0 - smoothstep(half_w + 0.5 * s, half_w + 2.4 * s, dist)) * (1.0 - line_core) * 0.34;

    var head_core = 0.0;
    var head_bloom = 0.0;
    var head_rim = 0.0;
    if (arrow_len > 0.5) {
        let dir = ba / seg_len;
        let perp = vec2<f32>(-dir.y, dir.x);
        let back = dot(b - p, dir);
        let side = abs(dot(p - b, perp));
        let arrow_hw = arrow_len * 0.64;
        let slope_n = normalize(vec2<f32>(arrow_len, arrow_hw));
        let d_side = side * slope_n.x - back * slope_n.y;
        let d_back = (back - (arrow_len - side * 0.24)) * 0.97;
        let arrow_sdf = max(max(d_side, -back), d_back);
        head_core = 1.0 - smoothstep(-aa * 0.65, aa * 0.65, arrow_sdf);
        head_bloom = exp(-max(arrow_sdf, 0.0) / max(half_w * 2.2, 2.0)) * 0.45;
        head_rim = (1.0 - smoothstep(0.5 * s, 2.4 * s, arrow_sdf)) * (1.0 - head_core) * 0.34;
    }

    let shaft_energy = clamp(max(line_core, bloom) * dash_mask, 0.0, 1.0) * end_fade;
    let shaft_rim = rim_shadow * active_dash * end_fade;
    let head_energy = clamp(max(head_core, head_bloom), 0.0, 1.0);
    let energy_a = max(shaft_energy, head_energy);
    let combined_a = clamp(max(energy_a, max(shaft_rim, head_rim)), 0.0, 1.0);
    let out_a = combined_a * in.color.a * globals.shader_params[__TEXT_OPACITY__].x;
    if (out_a <= 0.001) {
        return vec4<f32>(0.0);
    }

    let core_fill = max(line_core * end_fade, head_core);
    let core_rgb = mix(in.color.rgb, in.outline_color.rgb, clamp(core_fill * 0.72, 0.0, 1.0));
    let shadow_weight = clamp((max(shaft_rim, head_rim) * (1.0 - energy_a)) / max(combined_a, 0.001), 0.0, 0.68);
    let final_rgb = mix(core_rgb, vec3<f32>(0.015, 0.04, 0.03), shadow_weight);
    return vec4<f32>(final_rgb, out_a);
}

fn css_mix(a: vec3<f32>, b: vec3<f32>, t: f32) -> vec3<f32> {
    let sa = sqrt(max(a, vec3<f32>(0.0)));
    let sb = sqrt(max(b, vec3<f32>(0.0)));
    let m = mix(sa, sb, t);
    return m * m;
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r, r);
    return length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn shade_progress_bar(in: VertexOutput) -> vec4<f32> {
    let px = in.local_uv * in.quad_size;
    let half = max(in.quad_size * 0.5, vec2<f32>(1.0, 1.0));
    let sf = max(in.face_dilate, 0.5);
    let border_px = max(in.uv_rect.w, 0.75);

    let card_r = clamp(in.uv_rect.y, 0.0, min(half.x, half.y));
    let d_card = sd_rounded_box(px - half, half, card_r);
    let card_outer = 1.0 - smoothstep(-0.75, 0.75, d_card);
    if (card_outer <= 0.001 || in.color.a <= 0.001) {
        return vec4<f32>(0.0);
    }
    let card_inner = 1.0 - smoothstep(-0.75, 0.75, d_card + border_px);
    let card_edge = max(card_outer - card_inner, 0.0);

    // Dark tactical obsidian vertical gradient + top interior hairline.
    var card_rgb = mix(
        vec3<f32>(0.018, 0.022, 0.032),
        vec3<f32>(0.007, 0.009, 0.014),
        in.local_uv.y,
    );
    let hairline = (1.0 - smoothstep(0.0, 2.0 * sf, max(px.y - border_px, 0.0))) * step(border_px, px.y);
    card_rgb += vec3<f32>(0.018, 0.020, 0.025) * hairline;

    let focused = step(0.5, in.underlay_offset_y);
    let top_accent = 1.0 - smoothstep(0.0, 0.52, in.local_uv.y);
    let accent_rgb = in.color.rgb;
    let border_rgb = mix(
        vec3<f32>(0.14, 0.16, 0.21),
        accent_rgb,
        clamp(mix(0.45, 0.85, top_accent) + 0.12 * focused, 0.0, 1.0),
    );
    var out_rgb = mix(card_rgb, border_rgb, card_edge / max(card_outer, 1e-4));
    var out_alpha = mix(0.93, 1.0, card_edge / max(card_outer, 1e-4));

    // Inner recessed track SDF.
    let t_min = in.content_rect.xy * in.quad_size;
    let t_max = in.content_rect.zw * in.quad_size;
    let t_half = max((t_max - t_min) * 0.5, vec2<f32>(1.0, 1.0));
    let t_center = (t_min + t_max) * 0.5;
    let t_r = clamp(in.uv_rect.z, 0.0, min(t_half.x, t_half.y));
    let d_track = sd_rounded_box(px - t_center, t_half, t_r);
    let track_outer = 1.0 - smoothstep(-0.75, 0.75, d_track);

    if (track_outer > 0.001) {
        let track_inner = 1.0 - smoothstep(-0.75, 0.75, d_track + border_px);
        let track_edge = max(track_outer - track_inner, 0.0);
        let track_v = clamp((px.y - t_min.y) / max(t_max.y - t_min.y, 1.0), 0.0, 1.0);

        // Recessed dark track gradient + subtle top inner shadow.
        var track_rgb = mix(
            vec3<f32>(0.002, 0.0025, 0.004),
            vec3<f32>(0.006, 0.008, 0.012),
            track_v,
        );
        let top_shadow = smoothstep(0.0, 4.0 * sf, max(px.y - t_min.y, 0.0));
        track_rgb *= mix(0.65, 1.0, top_shadow);

        // Clipped golden construction fill matching CSS --sow-fill-construction-gradient.
        let progress = clamp(in.uv_rect.x, 0.0, 1.0);
        let inner_left = t_min.x + border_px;
        let inner_w = max((t_max.x - t_min.x) - 2.0 * border_px, 1.0);
        let fill_x = inner_left + inner_w * progress;
        let fill_edge = (1.0 - smoothstep(fill_x - 0.75, fill_x + 0.75, px.x)) * step(0.001, progress);

        if (fill_edge > 0.001) {
            let track_u = clamp((px.x - inner_left) / inner_w, 0.0, 1.0);
            let u_fill = clamp((px.x - inner_left) / max(inner_w * max(progress, 0.001), 1.0), 0.0, 1.0);
            let grad_u = mix(track_u, u_fill, 0.45);
            let c0 = vec3<f32>(0.694, 0.231, 0.0023);
            let c1 = vec3<f32>(0.916, 0.416, 0.018);
            let c2 = vec3<f32>(1.000, 0.632, 0.107);
            let t_lo = clamp(grad_u / 0.58, 0.0, 1.0);
            let t_hi = clamp((grad_u - 0.58) / 0.42, 0.0, 1.0);
            var fill_rgb = css_mix(css_mix(c0, c1, t_lo), c2, t_hi);

            let top_bevel = 1.0 - smoothstep(0.0, 1.8 * sf, max(px.y - (t_min.y + border_px), 0.0));
            fill_rgb = css_mix(fill_rgb, vec3<f32>(1.0, 0.96, 0.85), top_bevel * 0.40);
            fill_rgb *= mix(1.0, 0.84, smoothstep(0.65, 1.0, track_v));

            let active_edge = step(0.02, progress) * (1.0 - step(0.99, progress));
            let edge_glow = exp(-pow((px.x - fill_x) / (2.2 * sf), 2.0)) * active_edge;
            fill_rgb += vec3<f32>(0.45, 0.34, 0.12) * edge_glow;

            if (in.underlay_softness < 0.5) {
                let cycle = fract(globals.terrain_flags.y * 0.38);
                let sweep_pos = mix(-0.35, 1.35, smoothstep(0.0, 0.68, cycle));
                let sheen_coord = track_u * 0.85 + track_v * 0.25;
                let band = exp(-pow((sheen_coord - sweep_pos) / 0.13, 2.0));
                let vis = smoothstep(0.0, 0.10, cycle) * (1.0 - smoothstep(0.55, 0.70, cycle));
                fill_rgb += vec3<f32>(0.16, 0.14, 0.08) * (band * vis);
            }

            track_rgb = mix(track_rgb, fill_rgb, fill_edge);
        }

        let track_border_rgb = mix(vec3<f32>(0.24, 0.15, 0.05), accent_rgb, 0.28 + 0.12 * focused);
        let track_comp_rgb = mix(track_rgb, track_border_rgb, track_edge / max(track_outer, 1e-4));
        out_rgb = mix(out_rgb, track_comp_rgb, track_outer);
        out_alpha = mix(out_alpha, 0.98, track_outer);
    }

    let final_a = card_outer * out_alpha * in.color.a * globals.shader_params[__TEXT_OPACITY__].x;
    if (final_a <= 0.0005) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(out_rgb, final_a);
}

fn css_linear_gradient(
    word_uv: vec2<f32>,
    angle_deg: f32,
    mid_bias: f32,
    c_top: vec3<f32>,
    c_mid: vec3<f32>,
    c_bot: vec3<f32>,
) -> vec3<f32> {
    let rad = angle_deg * 0.0174532925;
    let dir = vec2<f32>(sin(rad), -cos(rad));
    let span = max(abs(dir.x) + abs(dir.y), 1e-4);
    let t = clamp(dot(word_uv - vec2<f32>(0.5, 0.5), dir) / span + 0.5, 0.0, 1.0);
    let m = clamp(mid_bias, 0.15, 0.85);
    let t_hi = smoothstep(0.0, m, t);
    let t_lo = smoothstep(m, 1.0, t);
    return css_mix(css_mix(c_top, c_mid, t_hi), c_bot, t_lo);
}

fn resolve_glyph_fill_rgb(in: VertexOutput) -> vec3<f32> {
    let grad_enabled = globals.shader_params[__TEXT_GRADIENT_ENABLED__].x > 0.5;
    let apply_all = globals.shader_params[__TEXT_GRADIENT_APPLY_ALL__].x > 0.5;
    let is_custom_palette = in.kind > 0.75;
    let apply_plain = apply_all && in.kind <= 0.52;
    let is_auto_grad = (in.kind > 0.52 && in.kind <= 0.75) || apply_plain;
    let auto_strength = select(clamp((in.kind - 0.52) / 0.08, 0.0, 1.0), 1.0, apply_plain);

    var c_top = in.color.rgb;
    var c_mid = in.color.rgb;
    var c_bot = in.color.rgb;
    var mul = vec3<f32>(1.0);
    let hi_boost = clamp(globals.shader_params[__TEXT_GRADIENT_HIGHLIGHT__].x, 0.0, 1.5);

    if (is_custom_palette) {
        mul = max(in.color.rgb, vec3<f32>(0.0));
        if (in.kind > 1.3) {
            c_top = globals.shader_params[__TEXT_GRAD_ADVANCE_TOP__].rgb;
            c_mid = globals.shader_params[__TEXT_GRAD_ADVANCE_MID__].rgb;
            c_bot = globals.shader_params[__TEXT_GRAD_ADVANCE_BOT__].rgb;
        } else if (in.kind > 1.1) {
            c_top = globals.shader_params[__TEXT_GRAD_ORDER_TOP__].rgb;
            c_mid = globals.shader_params[__TEXT_GRAD_ORDER_MID__].rgb;
            c_bot = globals.shader_params[__TEXT_GRAD_ORDER_BOT__].rgb;
        } else if (in.kind > 0.9) {
            c_top = globals.shader_params[__TEXT_GRAD_STREAK_TOP__].rgb;
            c_mid = globals.shader_params[__TEXT_GRAD_STREAK_MID__].rgb;
            c_bot = globals.shader_params[__TEXT_GRAD_STREAK_BOT__].rgb;
        } else {
            c_top = globals.shader_params[__TEXT_GRAD_GOLD_TOP__].rgb;
            c_mid = globals.shader_params[__TEXT_GRAD_GOLD_MID__].rgb;
            c_bot = globals.shader_params[__TEXT_GRAD_GOLD_BOT__].rgb;
        }
    } else if (is_auto_grad && grad_enabled) {
        let base = max(in.color.rgb, vec3<f32>(0.0));
        let max_ch = max(base.r, max(base.g, max(base.b, 0.001)));
        let pure = base / max_ch;
        c_top = css_mix(base, vec3<f32>(0.98, 0.985, 1.0), clamp(0.36 + 0.36 * hi_boost, 0.0, 0.92));
        c_mid = mix(base, pure * clamp(max_ch * 1.08, 0.0, 1.0), 0.30);
        c_bot = pow(clamp(base, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.55)) * 0.44;
    }

    if (!grad_enabled || (!is_custom_palette && !is_auto_grad)) {
        return select(in.color.rgb, c_mid * mul, is_custom_palette) * globals.shader_params[__TEXT_FILL_TINT__].rgb;
    }

    let word_uv = clamp(mix(in.content_rect.xy, in.content_rect.zw, in.local_uv), vec2<f32>(0.0), vec2<f32>(1.0));
    let angle = globals.shader_params[__TEXT_GRADIENT_ANGLE__].x;
    let mid_bias = globals.shader_params[__TEXT_GRADIENT_MID_BIAS__].x;
    var rgb = css_linear_gradient(word_uv, angle, mid_bias, c_top, c_mid, c_bot) * mul;

    // Extra subtle top specular crest on custom palettes proportional to highlight control.
    if (is_custom_palette && hi_boost > 0.001) {
        let top_crest = (1.0 - smoothstep(0.0, 0.28, word_uv.y)) * 0.14 * hi_boost;
        rgb = css_mix(rgb, vec3<f32>(1.0, 0.99, 0.96) * mul, clamp(top_crest, 0.0, 0.45));
    }

    // Animated diagonal CSS sheen sweeping cleanly across gradient text.
    let sheen = globals.shader_params[__TEXT_GRADIENT_SHEEN__].x;
    if (sheen > 0.001) {
        let speed = globals.shader_params[__TEXT_GRADIENT_SHEEN_SPEED__].x;
        let cycle = fract(globals.terrain_flags.y * speed * 0.38);
        let sweep_pos = mix(-0.40, 1.40, smoothstep(0.0, 0.62, cycle));
        let sheen_coord = word_uv.x * 0.78 + word_uv.y * 0.36;
        let band = exp(-pow((sheen_coord - sweep_pos) / 0.14, 2.0));
        let vis = smoothstep(0.0, 0.10, cycle) * (1.0 - smoothstep(0.52, 0.66, cycle));
        rgb += vec3<f32>(0.96, 0.98, 1.0) * (band * vis * sheen * 0.52);
    }

    if (!is_custom_palette) {
        rgb = mix(in.color.rgb, rgb, auto_strength);
    }

    return rgb * globals.shader_params[__TEXT_FILL_TINT__].rgb;
}

fn shade_text(in: VertexOutput) -> vec4<f32> {
    if (in.kind > 23.5) {
        return shade_streak_fire(in);
    }
    if (in.kind > 22.5) {
        return shade_building_glow(in);
    }
    if (in.kind > 21.5) {
        return shade_progress_bar(in);
    }
    if (in.kind > 20.5) {
        return shade_building_outline(in);
    }
    if (in.kind > 19.5) {
        return shade_order_line(in);
    }
    if (in.kind > 18.5) {
        return shade_order_ping(in);
    }
    if (in.kind > 17.5) {
        return shade_route_junction(in);
    }
    if (in.kind > 16.5) {
        return shade_range_field(in);
    }
    if (in.kind > 15.5) {
        return shade_route(in);
    }
    if (in.kind > 14.5) {
        return shade_building_marker(in);
    }
    if (in.kind > 13.5) {
        return shade_selection_ring(in);
    }
    if (in.kind > 12.5) {
        return shade_icon(in);
    }
    if (in.kind > 11.5) {
        return shade_status_sprite(in);
    }
    if (in.kind > 10.5) {
        return shade_building_sprite(in);
    }
    if (in.kind > 9.5) {
        return shade_rounded_rect(in);
    }
    if (in.kind > 8.5) { return shade_landing_beacon(in); }
    if (in.kind > 7.5) {
        return shade_arc(in);
    }
    if (in.kind > 6.5) {
        return shade_cross(in);
    }
    if (in.kind > 5.5) {
        return shade_triangle(in);
    }
    if (in.kind > 4.5) {
        return shade_rect(in);
    }
    if (in.kind > 3.5) {
        return shade_sprite(in);
    }
    if (in.kind > 1.5) {
        return shade_shape(in);
    }
    // MSDF text path
    let uv_dy = dpdy(in.uv);

    let unitRange = vec2<f32>(16.0, 16.0) / vec2<f32>(textureDimensions(font_atlas, 0));
    let screenTexSize = 1.0 / fwidth(in.uv);
    let screenPxRange = max(0.5 * dot(unitRange, screenTexSize), 1.0);

    let msd_c = sample_atlas(in.uv, in.uv_rect);
    let sd_c = median(msd_c.r, msd_c.g, msd_c.b);
    let centerDist = screenPxRange * (sd_c - 0.5) + in.face_dilate * globals.shader_params[__TEXT_SDF_FILL_GAIN__].x;

    let fillAlpha = clamp(centerDist + 0.5, 0.0, 1.0);
    let outline_w = max(in.outline_thickness * globals.shader_params[__TEXT_SDF_OUTLINE_GAIN__].x, 0.0);
    let outlineMask = clamp(outline_w + centerDist + 0.5, 0.0, 1.0);

    let shadowUv = in.uv - uv_dy * in.underlay_offset_y * globals.shader_params[__TEXT_SHADOW_OFFSET_SCALE__].x;
    let msd_s = sample_atlas(shadowUv, in.uv_rect);
    let sd_s = median(msd_s.r, msd_s.g, msd_s.b);
    let shadowDist = screenPxRange * (sd_s - 0.5);
    let softness = max(in.underlay_softness * globals.shader_params[__TEXT_SHADOW_SOFTNESS_SCALE__].x * screenPxRange, 0.001);
    let shadowAlpha = clamp((shadowDist + 0.5) / (1.0 + softness), 0.0, 1.0) * globals.shader_params[__TEXT_SHADOW_GAIN__].x;
    let haloSoft = max(outline_w * 0.55 + 1.0, 0.5);
    let haloAlpha = clamp((centerDist + outline_w + haloSoft) / haloSoft, 0.0, 1.0)
        * 0.32
        * step(0.05, outline_w)
        * globals.shader_params[__TEXT_SHADOW_GAIN__].x;

    let darkMask = clamp(max(outlineMask, max(shadowAlpha, haloAlpha)), 0.0, 1.0);
    let relDark = clamp(in.outline_color.a / max(in.color.a, 0.0001), 0.0, 1.0);
    let darkAlpha = darkMask * relDark;
    let compA = fillAlpha + darkAlpha * (1.0 - fillAlpha);
    let final_a = compA * clamp(in.color.a, 0.0, 1.0) * globals.shader_params[__TEXT_OPACITY__].x;
    if (final_a <= 0.0005) {
        return vec4<f32>(0.0);
    }

    let fill_rgb = resolve_glyph_fill_rgb(in);
    let baseOutline = mix(
        globals.shader_params[__TEXT_OUTLINE_COLOR__].rgb,
        in.outline_color.rgb,
        step(0.05, dot(in.outline_color.rgb, vec3<f32>(1.0))),
    );
    let outline_rgb = baseOutline * globals.shader_params[__TEXT_OUTLINE_TINT__].rgb;
    let final_rgb = (fill_rgb * fillAlpha + outline_rgb * darkAlpha * (1.0 - fillAlpha)) / max(compA, 0.0001);

    return vec4<f32>(final_rgb, final_a);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return shade_text(in);
}

// WebGL canvas is a plain UNORM surface (no hardware linear->sRGB encode on
// write), so we encode here to match the sRGB swapchain used natively. Picked
// by surface format at pipeline creation — same contract as map.wgsl.
@fragment
fn fs_main_srgb(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = shade_text(in);
    return vec4<f32>(pow(max(c.rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)), c.a);
}
