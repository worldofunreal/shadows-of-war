struct MoverGlobals {
    camera_pos: vec2<f32>,
    zoom: f32,
    sprite_count: u32,
    screen_size: vec2<f32>,
    trail_count: u32,
    time: f32,
    shader_params: array<vec4<f32>, 512>,
}

// Per-instance attributes (instanced vertex buffer, divisor = 1).
// Field names MUST match `MoverInstanceGpu` in mover_renderer.rs.
struct MoverInstance {
    world_pos: vec2<f32>,
    size: f32,
    rotation: f32,
    color: vec4<f32>,
    uv_rect: vec4<f32>,
    height: f32,
    fx: f32,
}

var<uniform> globals: MoverGlobals;
var sprite_atlas: texture_2d<f32>;
var sprite_sampler: sampler;

fn world_to_clip(world: vec2<f32>) -> vec4<f32> {
    let screen = world * globals.zoom + globals.camera_pos;
    let ndc = vec2(
        screen.x / globals.screen_size.x * 2.0 - 1.0,
        1.0 - screen.y / globals.screen_size.y * 2.0,
    );
    return vec4(ndc, 0.0, 1.0);
}

struct SpriteVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    // Quad-local -1..1 for the radial reentry glow centred on the warhead.
    @location(2) local: vec2<f32>,
    // x: reentry intensity, y: on-screen sprite size in px (LOD for the shock ring).
    @location(3) fx: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: MoverInstance) -> SpriteVertexOutput {
    var out: SpriteVertexOutput;
    let corners = array<vec2<f32>, 6>(
        vec2(-0.5, -0.5),
        vec2(0.5, -0.5),
        vec2(0.5, 0.5),
        vec2(-0.5, -0.5),
        vec2(0.5, 0.5),
        vec2(-0.5, 0.5),
    );
    let local = corners[vi];
    let c = cos(inst.rotation * globals.shader_params[__MOVER_ROTATION_SCALE__].x);
    let s = sin(inst.rotation * globals.shader_params[__MOVER_ROTATION_SCALE__].x);
    let rotated = vec2(
        local.x * c - local.y * s,
        local.x * s + local.y * c,
    );
    let size_screen = inst.size * globals.zoom * globals.shader_params[__MOVER_SPRITE_SCALE__].x;
    let offset = rotated * size_screen;
    let world = inst.world_pos
        + vec2(offset.x / globals.zoom, (offset.y - inst.height * globals.zoom) / globals.zoom);
    out.clip_position = world_to_clip(world);
    let uv_local = local + vec2(0.5, 0.5);
    out.uv = mix(inst.uv_rect.xy, inst.uv_rect.zw, uv_local);
    out.color = inst.color * globals.shader_params[__MOVER_SPRITE_TINT__] * vec4<f32>(1.0, 1.0, 1.0, globals.shader_params[__MOVER_SPRITE_OPACITY__].x);
    out.local = local * 2.0;
    out.fx = vec2<f32>(
        inst.fx * globals.shader_params[__MOVER_NUKE_GLOW__].x,
        size_screen,
    );
    return out;
}

// Atlas symbol stays untouched; reentry adds an incandescent radial glow plus a
// thin shock ring hugging the quad edge. Single quad, no extra pass; the ring is
// LOD-gated by on-screen size so zoomed-out / dense swarms skip it.
fn shade_sprite(in: SpriteVertexOutput) -> vec4<f32> {
    let tex = textureSample(sprite_atlas, sprite_sampler, in.uv);
    var c = tex * in.color;
    let fx = in.fx.x;
    if fx > 0.0 {
        let d = length(in.local);
        let detail = smoothstep(10.0, 24.0, in.fx.y);
        let flicker = 0.85 + 0.15 * sin(globals.time * 40.0);
        let glow = exp(-d * d * 3.0) * fx * flicker;
        let ring_t = (d - 0.82) * 9.0;
        let ring = exp(-ring_t * ring_t) * fx * detail;
        let heat = vec3<f32>(1.0, 0.62, 0.25) * (glow * 0.6)
            + vec3<f32>(1.0, 0.90, 0.70) * (ring * 0.5);
        let ga = clamp(glow * 0.55 + ring * 0.45, 0.0, 1.0) * fx;
        c = vec4<f32>(c.rgb + heat * (1.0 - c.a), max(c.a, ga));
    }
    return c;
}

@fragment
fn fs_main(in: SpriteVertexOutput) -> @location(0) vec4<f32> {
    return shade_sprite(in);
}

// WebGL canvas is a plain UNORM surface (no hardware linear->sRGB encode), so
// encode here to match the native sRGB swapchain. Selected by surface format at
// pipeline creation — same contract as map.wgsl. Alpha stays linear.
@fragment
fn fs_main_srgb(in: SpriteVertexOutput) -> @location(0) vec4<f32> {
    let c = shade_sprite(in);
    return vec4<f32>(pow(max(c.rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)), c.a);
}

