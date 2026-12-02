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
// Field names MUST match `TrailSegmentGpu` in mover_renderer.rs.
struct TrailSegment {
    p0: vec2<f32>,
    p1: vec2<f32>,
    width: f32,
    color: vec4<f32>,
    style: f32,
}

var<uniform> globals: MoverGlobals;

fn world_to_clip(world: vec2<f32>) -> vec4<f32> {
    let screen = world * globals.zoom + globals.camera_pos;
    let ndc = vec2(
        screen.x / globals.screen_size.x * 2.0 - 1.0,
        1.0 - screen.y / globals.screen_size.y * 2.0,
    );
    return vec4(ndc, 0.0, 1.0);
}

struct TrailVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    // x: -1..1 across the ribbon, y: style, z: ribbon half-width in pixels.
    @location(1) shape: vec3<f32>,
    // Screen-pixel position pinned to the world, for noise that neither swims nor aliases.
    @location(2) noise_pos: vec2<f32>,
    // Screen-pixel distance along the ribbon tangent (continuous across segments),
    // so shock diamonds keep a constant on-screen spacing and never swim.
    @location(3) along: f32,
}

// Plume and beam profiles fall off softly, so their quads are wider than the flat ribbon.
fn style_spread(style: f32) -> f32 {
    if style < 0.5 {
        return 1.0;
    }
    if style < 1.5 {
        return 1.8;
    }
    return 3.0;
}

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, seg: TrailSegment) -> TrailVertexOutput {
    var out: TrailVertexOutput;
    let dir = seg.p1 - seg.p0;
    let len = length(dir);
    let tangent = select(vec2(1.0, 0.0), dir / len, len > 0.0001);
    let normal = vec2(-tangent.y, tangent.x);
    let half_w = seg.width * globals.shader_params[__MOVER_TRAIL_WIDTH__].x * 0.5
        * style_spread(seg.style);

    // (corner across width, position along segment): two triangles.
    let corners = array<vec2<f32>, 6>(
        vec2(-1.0, 0.0),
        vec2(1.0, 0.0),
        vec2(1.0, 1.0),
        vec2(-1.0, 0.0),
        vec2(1.0, 1.0),
        vec2(-1.0, 1.0),
    );
    let corner = corners[vi];
    let world = mix(seg.p0, seg.p1, corner.y) + normal * half_w * corner.x / globals.zoom;
    out.clip_position = world_to_clip(world);
    out.color = seg.color * globals.shader_params[__MOVER_TRAIL_TINT__] * vec4<f32>(1.0, 1.0, 1.0, globals.shader_params[__MOVER_TRAIL_OPACITY__].x);
    out.shape = vec3(corner.x, seg.style, half_w);
    out.noise_pos = world * globals.zoom;
    out.along = dot(world, tangent) * globals.zoom;
    return out;
}

fn hash21(p_in: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p_in.x, p_in.y, p_in.x) * 0.1031);
    p3 += dot(p3, p3.yzx + vec3<f32>(33.33));
    return fract((p3.x + p3.y) * p3.z);
}

fn vnoise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn shade_trail(in: TrailVertexOutput) -> vec4<f32> {
    let style = in.shape.y;
    if style < 0.5 {
        return in.color;
    }
    let x = abs(in.shape.x);
    // One-pixel antialiased edge at any width.
    let aa = 1.0 - smoothstep(1.0 - 1.0 / max(in.shape.z, 1.0), 1.0, x);
    let x2 = x * x;

    if style < 1.5 {
        // Plume. `color.a` is the smoke's density: high at the nozzle, low in the old tail.
        let density = clamp(in.color.a, 0.0, 1.0);
        // One octave of churning noise in ~11 px cells; old smoke breaks up into wisps.
        let churn = vnoise2(in.noise_pos * 0.09 + vec2<f32>(globals.time * 0.7, -globals.time * 1.1));
        let body = (1.0 - x2) * (1.0 - x2);
        let breakup = mix(1.0, smoothstep(0.15, 0.85, churn + (1.0 - x) * 0.35), 1.0 - density);
        // Decorative reentry layers ride the on-screen ribbon width (same LOD idea as
        // indicator_detail in text_glow.wgsl) so zoomed-out / dense swarms stay cheap.
        let detail = smoothstep(2.0, 6.0, in.shape.z)
            * globals.shader_params[__MOVER_TRAIL_REENTRY__].x;
        // Mach shock diamonds: periodic incandescent nodes riding the hot core,
        // constant on-screen spacing, fading out with the smoke down the tail.
        let node = (fract(in.along / 13.0 - globals.time * 1.5) - 0.5) * 5.0;
        let diamond = exp(-node * node) * density * detail;
        let core = exp(-x2 * 16.0) * density * density * (1.0 + 0.9 * diamond);
        let glow = exp(-x2 * 3.5) * density * 0.35 * detail;
        let alpha = (density * body * breakup + core * 0.55 + glow) * aa;
        if alpha < 0.004 {
            discard;
        }
        let rgb = mix(
            in.color.rgb * (0.82 + 0.3 * churn),
            vec3<f32>(1.0, 0.97, 0.88),
            clamp(core * 0.85 + diamond * 0.5, 0.0, 1.0),
        );
        return vec4<f32>(rgb, clamp(alpha, 0.0, 1.0));
    }

    // Beam: white-hot filament, coloured glow.
    let filament = exp(-x2 * 70.0);
    let glow = exp(-x2 * 5.0) * 0.5;
    let alpha = in.color.a * clamp(filament + glow, 0.0, 1.0) * aa;
    if alpha < 0.004 {
        discard;
    }
    return vec4<f32>(mix(in.color.rgb, vec3<f32>(1.0), filament), alpha);
}

@fragment
fn fs_main(in: TrailVertexOutput) -> @location(0) vec4<f32> {
    return shade_trail(in);
}

// WebGL canvas is a plain UNORM surface (no hardware linear->sRGB encode), so
// encode here to match the native sRGB swapchain. Selected by surface format at
// pipeline creation — same contract as map.wgsl. Alpha stays linear.
@fragment
fn fs_main_srgb(in: TrailVertexOutput) -> @location(0) vec4<f32> {
    let c = shade_trail(in);
    return vec4<f32>(pow(max(c.rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)), c.a);
}
