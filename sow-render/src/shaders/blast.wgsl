// GPU-instanced localized blast VFX pass (ground scorch, nuke fireball/shockwave/embers,
// SAM mid-air airbursts, and wave-synced building vaporization pops).
//
// Zero fullscreen cost: each active blast rasterizes only an inscribed octagon scaled tightly
// to its current visible radius, and the pass is skipped entirely when no blasts are active.

struct BlastGlobals {
    camera_pos: vec2<f32>,
    zoom: f32,
    time: f32,
    screen_size: vec2<f32>,
    board_y_scale: f32,
    // 0 on Low graphics: procedural noise drops to one octave and no domain warp.
    detail: f32,
}

// Per-instance attributes (instanced vertex buffer, divisor = 1).
// Field names MUST match `BlastInstanceGpu` in blast_renderer.rs.
struct BlastInstance {
    world_pos: vec2<f32>,
    bound_radius: f32,
    inner_radius: f32,
    outer_radius: f32,
    age_secs: f32,
    expand_dur: f32,
    lifetime_secs: f32,
    kind: f32,
    seed: f32,
    lift: f32,
}

var<uniform> globals: BlastGlobals;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) local_pos: vec2<f32>,
    // (bound_radius, inner_radius, outer_radius, age_secs)
    @location(1) radii_age: vec4<f32>,
    // (expand_dur, lifetime_secs, kind, seed)
    @location(2) params: vec4<f32>,
}

fn world_to_clip(world: vec2<f32>) -> vec4<f32> {
    let screen = world * globals.zoom + globals.camera_pos;
    let ndc = vec2<f32>(
        screen.x / globals.screen_size.x * 2.0 - 1.0,
        1.0 - screen.y / globals.screen_size.y * 2.0,
    );
    return vec4<f32>(ndc, 0.0, 1.0);
}

const OCT_T: f32 = 0.416;

// Regular octagon circumscribing the unit circle (r = 1.0): 6 triangles = 18 vertices.
// Cuts ~17% corner fragment overdraw compared to a square quad.
@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: BlastInstance) -> VertexOutput {
    let oct = array<vec2<f32>, 18>(
        // Center strip (2 triangles)
        vec2<f32>(-OCT_T, -1.0),
        vec2<f32>( OCT_T, -1.0),
        vec2<f32>(-OCT_T,  1.0),
        vec2<f32>( OCT_T, -1.0),
        vec2<f32>( OCT_T,  1.0),
        vec2<f32>(-OCT_T,  1.0),
        // Left trapezoid (2 triangles)
        vec2<f32>(-1.0, -OCT_T),
        vec2<f32>(-OCT_T, -1.0),
        vec2<f32>(-OCT_T,  1.0),
        vec2<f32>(-1.0, -OCT_T),
        vec2<f32>(-OCT_T,  1.0),
        vec2<f32>(-1.0,  OCT_T),
        // Right trapezoid (2 triangles)
        vec2<f32>( OCT_T, -1.0),
        vec2<f32>(1.0, -OCT_T),
        vec2<f32>( OCT_T,  1.0),
        vec2<f32>(1.0, -OCT_T),
        vec2<f32>(1.0,  OCT_T),
        vec2<f32>( OCT_T,  1.0),
    );
    let local = oct[vi];
    var offset = local;
    var opacity = inst.lifetime_secs;
    if inst.kind > 15.5 {
        offset = attack_offset(local, inst);
        // Particles carry speed in `lifetime_secs`, not opacity.
        if (inst.kind > 16.5 && inst.kind < 20.5) || (inst.kind > 22.5 && inst.kind < 25.5)
            || abs(inst.kind - 30.0) < 0.5 || abs(inst.kind - 32.0) < 0.5
            || (inst.kind > 33.5 && inst.kind < 44.5) || (inst.kind > 44.5 && inst.kind < 58.5) {
            opacity = 1.0;
        }
    } else if inst.kind > 11.5 {
        let t = inst.age_secs - inst.expand_dur;
        if inst.kind < 12.5 {
            // Tall, narrow footprint. Keep the base inside the octagon's flat edge.
            offset = local * vec2<f32>(0.49, 2.0) - vec2<f32>(0.0, 1.92);
        } else if inst.kind < 13.5 {
            offset = deploy_feet(inst.age_secs, inst.expand_dur, inst.seed)
                + (local - vec2<f32>(0.0, 0.72)) * 0.32;
        } else {
            // Shadow and stone share the same orbit. Only the stone gains altitude.
            let key = inst.seed * 113.0 + inst.outer_radius * 3.71;
            let u = clamp(t / (0.42 + 0.34 * hash11(key)), 0.0, 1.0);
            let angle = 6.283185 * (inst.inner_radius + inst.seed)
                + 0.30 * (hash11(key + 1.0) - 0.5);
            let travel = (0.08 + u * (0.44 + 0.38 * hash11(key + 2.0)));
            let flat_pos = vec2<f32>(cos(angle), sin(angle) * 0.64) * travel;
            let height = 4.0 * u * (1.0 - u) * (0.18 + 0.52 * hash11(key + 3.0));
            let size = 0.032 + 0.046 * hash11(key + 4.0);
            opacity *= 1.0 - smoothstep(0.84, 1.0, u);
            if inst.kind < 14.5 {
                offset = flat_pos + local * size * vec2<f32>(1.25, 0.52);
                opacity *= 0.48 - 0.48 * height;
            } else {
                let spin = key + t * (hash11(key + 5.0) - 0.5) * 29.0;
                let axis = vec2<f32>(cos(spin), sin(spin));
                offset = flat_pos - vec2<f32>(0.0, height)
                    + size * (axis * local.x + vec2<f32>(-axis.y, axis.x) * local.y);
            }
        }
    }
    // Upright in screen space, except the ground glow under the fire head.
    let stretch = select(globals.board_y_scale, 1.0,
        inst.kind > 13.5 && (inst.kind < 20.5 || inst.kind > 21.5) && abs(inst.kind - 33.0) > 0.5
            && abs(inst.kind - 44.0) > 0.5 && abs(inst.kind - 56.0) > 0.5);
    let world = inst.world_pos + offset * inst.bound_radius * vec2<f32>(1.0, stretch);

    var out: VertexOutput;
    out.clip_position = world_to_clip(world);
    out.local_pos = local;
    if inst.kind == 5.0 && inst.seed < 1.5 {
        let angle = inst.seed * 6.2831853 + globals.time * 0.4;
        let axis = vec2<f32>(cos(angle),sin(angle));
        out.local_pos = vec2<f32>(dot(local,axis),dot(local,vec2<f32>(-axis.y,axis.x)));
    }
    out.radii_age = vec4<f32>(
        inst.bound_radius,
        inst.inner_radius,
        inst.outer_radius,
        inst.age_secs,
    );
    out.params = vec4<f32>(
        inst.expand_dur,
        opacity,
        inst.kind,
        inst.seed,
    );
    return out;
}

// ── Fast sin-free hashes & smooth value noise (mobile / WebGL2 safe) ────────

fn hash11(p_in: f32) -> f32 {
    var p = fract(p_in * 0.1031);
    p *= p + 33.33;
    p *= p + p;
    return fract(p);
}

fn hash21(p_in: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p_in.x, p_in.y, p_in.x) * 0.1031);
    p3 += dot(p3, p3.yzx + vec3<f32>(33.33));
    return fract((p3.x + p3.y) * p3.z);
}

fn vnoise1(x: f32) -> f32 {
    let i = floor(x);
    let f = fract(x);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(hash11(i), hash11(i + 1.0), u);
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

// Identical ease-out curve to `crater_front_fraction` in `crater.rs`.
fn crater_front_fraction(u: f32) -> f32 {
    let c = clamp(u, 0.0, 1.0);
    return 1.0 - pow(max(1.0 - c, 0.0), 2.2);
}

// ── Kind 0: GroundScorch (drawn UNDER movers & buildings) ───────────────────
//
// The burnt crater: a fused glassy heart, charcoal, and a paler band of blown ash toward a
// ragged rim, with magma cracks cooling inside. The rim comes from noise in world space,
// never from the angle, so the crater has no points or lobes (docs/nuke-vfx.md § Núcleo).

fn shade_ground_scorch(
    local_pos: vec2<f32>,
    bound_r: f32,
    inner_r: f32,
    age: f32,
    expand_dur: f32,
    lifetime: f32,
    seed_in: f32,
) -> vec4<f32> {
    let world_off = local_pos * bound_r;
    let dist = length(world_off);
    if dist > bound_r {
        discard;
    }

    let high_density = seed_in >= 1.5;
    let seed = fract(seed_in);
    let screen_px = bound_r * globals.zoom;
    let fast_lod = high_density || screen_px < 26.0;

    let life_t = clamp(age / max(lifetime, 0.001), 0.0, 1.0);
    let hole_frac = select(
        1.0,
        crater_front_fraction(age / max(expand_dur, 0.001)),
        expand_dur > 0.001,
    );
    let hole_r = inner_r * hole_frac;
    if hole_r <= 0.1 {
        discard;
    }

    // Noise in inner radii, so every bomb size gets the same number of features.
    let q = world_off / max(inner_r, 1.0) + vec2<f32>(seed * 23.1, seed * 7.7);
    // One octave on the LOD path keeps the rim ragged; the extra octaves are detail.
    var n = vnoise2(q * 2.4);
    var m = 0.5;
    if !fast_lod {
        n = n * 0.65 + vnoise2(q * 5.3 + vec2<f32>(3.7, 1.9)) * 0.35;
        m = vnoise2(q * 11.0 + vec2<f32>(8.1, 2.2));
    }
    let edge_r = hole_r * (0.9 + 0.2 * n);
    let soft = max(1.1, inner_r * 0.08);
    let mask = 1.0 - smoothstep(edge_r - soft, edge_r + soft * 0.65, dist);
    if mask < 0.005 {
        discard;
    }

    let fade_out = 1.0 - smoothstep(0.45, 1.0, life_t);
    let r_norm = clamp(dist / max(edge_r, 1.0), 0.0, 1.0);
    let ash_band = smoothstep(0.6, 0.95, r_norm) * (0.55 + 0.45 * m);
    var col = mix(vec3<f32>(0.03, 0.04, 0.035), vec3<f32>(0.055, 0.047, 0.042), smoothstep(0.1, 0.45, r_norm));
    col = mix(col, vec3<f32>(0.2, 0.18, 0.16), ash_band * 0.6);
    let char_alpha = clamp((0.62 - 0.22 * r_norm + 0.1 * (m - 0.5)) * mask * fade_out, 0.0, 0.78);

    // Cooling magma cracks in the crater floor.
    let cool = 1.0 - smoothstep(0.06, 0.68, life_t);
    if cool > 0.005 {
        var ember_glow = 0.0;
        if fast_lod {
            let core = 1.0 - r_norm;
            ember_glow = core * core * 0.5 * mask * cool;
        } else {
            let rot = mat2x2<f32>(0.8253, -0.5646, 0.5646, 0.8253);
            let p = rot * world_off * 0.36 + vec2<f32>(seed * 31.7, seed * 17.3);
            let n1 = vnoise2(p);
            let n2 = vnoise2(p * 2.15 + vec2<f32>(5.2, 1.3));
            let ridge = 1.0 - abs(2.0 * mix(n1, n2, 0.35) - 1.0);
            let r2 = ridge * ridge;
            let cracks = r2 * r2 * r2; // pow(ridge, 6)
            ember_glow = cracks * (1.0 - r_norm * 0.72) * mask * cool * 1.45;
        }
        // Molten gold -> hot orange -> deep ember crimson.
        let ember_col = mix(
            vec3<f32>(0.72, 0.11, 0.02),
            vec3<f32>(1.65, 0.62, 0.10),
            clamp(cool * 1.15 - r_norm * 0.35, 0.0, 1.0),
        );
        col += ember_col * ember_glow;
    }

    let final_a = clamp(char_alpha, 0.0, 0.85);
    if final_a < 0.004 {
        discard;
    }
    return vec4<f32>(col, final_a);
}

// ── Kind 1: NukeAir core (docs/nuke-vfx.md § Núcleo) ────────────────────────
//
// Flash, the fireball that tears the crater open, the shock front and the Hydrogen's Wilson
// cloud. Every edge and break-up comes from noise in world space, scaled to the inner radius,
// never from the angle: no layer has points or lobes. Smoke, embers and dust are the particles
// (34–41) around this quad. `seed_in >= 1.5` = dense, below-High or reduced-motion LOD.

fn core_over(dst: BlastColor, col: vec3<f32>, a_in: f32, add: f32) -> BlastColor {
    let a = clamp(a_in, 0.0, 1.0);
    let w = dst.a * (1.0 - a);
    let out_a = a + w;
    let inv = 1.0 / max(out_a, 0.0001);
    return BlastColor((col * a + dst.rgb * w) * inv, out_a, (add * a + dst.add * w) * inv);
}

// Shock crest at `x` = (distance − front) / width: a thin warm-white crest over a darker
// rarefaction behind it, broken up by `grain` and faded by `decay`. Reads as air, not as a
// drawn radius.
fn shock_crest(dst: BlastColor, x: f32, grain: f32, decay: f32) -> BlastColor {
    if x < -6.0 || x > 2.0 {
        return dst;
    }
    let trough = exp(-(x + 2.4) * (x + 2.4) * 0.35) * 0.2 * decay;
    let c = core_over(dst, vec3<f32>(0.06, 0.05, 0.045), trough, 0.0);
    let crest = exp(-x * x * 3.0) * 0.42 * grain * decay;
    return core_over(c, mix(vec3<f32>(1.0, 0.86, 0.66), vec3<f32>(1.0, 0.98, 0.94), crest), crest, 0.6);
}

// Boiling fireball disc. `rn` and `edge_r` share units; `cool` runs 0 → 1 over its life; `n` is
// the edge and erosion noise and `lum` the surface brightness noise (0.5 = flat); `bias` adds
// heat and `white` pushes the heart to white. Blackbody ramp, eroding from the rim in.
fn fireball_disc(
    dst: BlastColor,
    rn: f32,
    edge_r: f32,
    cool: f32,
    n: f32,
    lum: f32,
    bias: f32,
    white: f32,
) -> BlastColor {
    let soft = 0.06 + 0.06 * cool;
    let body = 1.0 - smoothstep(edge_r - soft * max(edge_r, 0.2), edge_r + soft * 0.5 * max(edge_r, 0.2), rn);
    let thr = 0.2 + 0.8 * smoothstep(0.35, 1.0, cool);
    let solid = smoothstep(thr, thr + 0.2, (1.0 - rn / max(edge_r, 0.01)) * 0.7 + n * 0.5);
    let rr = rn / max(edge_r, 0.01);
    let temp = clamp(
        (1.0 - 0.6 * rr * rr) * (1.0 - 0.85 * cool) + (lum - 0.5) * 0.5 * (1.0 - 0.3 * cool) + bias,
        0.0,
        1.0,
    );
    var rgb = mix(fire_ramp(temp), vec3<f32>(0.07, 0.04, 0.03), 1.0 - smoothstep(0.08, 0.28, temp));
    rgb = mix(rgb, vec3<f32>(1.0, 0.97, 0.92), white);
    let a = body * solid * (1.0 - smoothstep(0.85, 1.0, cool));
    return core_over(dst, rgb, a, 0.9 * temp);
}

// Coverage of a lumpy billowing cloud (dust, exhaust) whose front sits at `front`: fuller at
// the rolling front, thinner behind it. `n` shapes the edge, `n2` the lumps.
fn billow(r: f32, front: f32, n: f32, n2: f32) -> f32 {
    let edge = front * (0.78 + 0.4 * n);
    let disc = 1.0 - smoothstep(edge - 0.12, edge + 0.04, r);
    let thick = 0.4 + 0.6 * smoothstep(0.0, max(edge, 0.01), r);
    return disc * thick * (0.45 + 0.55 * n2);
}

fn shade_nuke_air(
    local_pos: vec2<f32>,
    bound_r: f32,
    inner_r: f32,
    outer_r: f32,
    age: f32,
    expand_dur: f32,
    lifetime: f32,
    seed_in: f32,
) -> BlastColor {
    let world_off = local_pos * bound_r;
    let dist = length(world_off);
    if dist > bound_r {
        discard;
    }

    let seed = fract(seed_in);
    let lod = seed_in >= 1.5 || bound_r * globals.zoom < 28.0;
    // Hydrogen inner radius is 30, Atom and MIRV warheads 12.
    let hydrogen = inner_r >= 24.0;
    let r_in = max(inner_r, 1.0);
    let rn = dist / r_in;
    let q = world_off / r_in + vec2<f32>(seed * 17.3, seed * 9.1);
    let eff = max(expand_dur, 0.28);
    var c = BlastColor(vec3<f32>(0.0), 0.0, 0.0);

    // 1. Shock front, on the radius curve of `nuke_wave_time` (buildings fall on it): a thin
    // compressed crest lit warm white over a darker rarefaction behind it. It thins out as it
    // travels and noise breaks it up, so it reads as air, not as a drawn radius.
    let wave_dur = max(eff + 0.45, 0.72);
    if age < wave_dur {
        let wt = age / wave_dur;
        let wave_r = outer_r * (1.0 - pow(max(1.0 - wt, 0.0), 2.6));
        let w = max(1.1, outer_r * 0.03);
        var grain = 0.8;
        if !lod {
            grain = 0.45 + 0.9 * vnoise2(world_off / max(outer_r, 1.0) * 9.0 + vec2<f32>(seed * 41.0, 3.0));
        }
        let decay = pow(1.0 - wt, 1.4) * smoothstep(0.0, 0.06, wt);
        c = shock_crest(c, (dist - wave_r) / w, grain, decay);
    }

    // 2. Fireball: a boiling disc that grows with the crater (`crater_front_fraction`, the tile
    // reveal's curve), white at the heart and cooling down the blackbody ramp, then eroding
    // from the rim in while the rising particles (34) carry the fire up.
    let fire_end = eff + 0.95 + select(0.0, 0.35, hydrogen);
    if age < fire_end && rn < 1.35 {
        let grow = crater_front_fraction(age / eff);
        let cool = age / fire_end;
        var n = vnoise2(q * 3.0 + vec2<f32>(0.0, -age * 0.8));
        var lum = 0.5;
        if !lod {
            let w = warp2(q * 2.0 + vec2<f32>(0.0, age * 0.7), vec2<f32>(5.2, 1.3));
            // The surface churns outward with the front.
            n = fbm3(q * 3.2 * (1.0 - 0.25 * grow) + w * 1.5 + vec2<f32>(0.0, -age * 0.8));
            lum = fbm3(q * 7.0 + w * 2.2 + vec2<f32>(age * 1.3, seed * 5.0));
        }
        let edge_r = grow * (0.84 + 0.32 * n);
        let white = (1.0 - cool) * (1.0 - cool) * (1.0 - cool) * select(0.2, 0.5, hydrogen);
        c = fireball_disc(c, rn, edge_r, cool, n, lum, select(0.0, 0.12, hydrogen), white);
    }

    // 3. Wilson cloud (Hydrogen): a veil of condensation that shrouds the fireball as the shock
    // passes, lit from below at first, then evaporating from the edge in.
    if hydrogen && age > 0.1 && age < 1.9 {
        let tw = (age - 0.1) / 1.8;
        let rw = 0.75 + 0.5 * (1.0 - (1.0 - tw) * (1.0 - tw));
        var n = vnoise2(q * 2.4 + vec2<f32>(age * 0.25, seed * 3.0));
        if !lod {
            n = fbm3(q * 2.4 + vec2<f32>(age * 0.25, seed * 3.0));
        }
        let dome = 1.0 - smoothstep(0.55, 1.0, rn / rw);
        let thr = 0.95 * tw;
        let veil = dome * smoothstep(thr, thr + 0.3, n * 0.7 + (1.0 - rn / rw) * 0.5) * smoothstep(0.0, 0.08, tw);
        let lit = (1.0 - smoothstep(0.0, 0.35, tw)) * (1.0 - smoothstep(0.0, 0.8, rn));
        c = core_over(c, mix(vec3<f32>(0.9, 0.93, 0.98), vec3<f32>(1.0, 0.78, 0.55), lit * 0.6), veil * 0.5, 0.15);
    }

    // 4. Thermal flash at ground zero, pure light. Hydrogen flashes twice: a short, smaller
    // fission primary, then 0.12 s later the fusion secondary, bigger and whiter.
    let flash_count = select(1, 2, hydrogen);
    for (var fi = 0; fi < flash_count; fi++) {
        let secondary = hydrogen && fi == 1;
        let primary = hydrogen && fi == 0;
        let f_start = select(0.0, 0.12, secondary);
        let flash_dur = select(select(0.24, 0.18, primary), 0.34, secondary);
        let f_scale = select(select(1.0, 0.7, primary), 1.05, secondary);
        let fage = age - f_start;
        if fage < 0.0 || fage >= flash_dur {
            continue;
        }
        let ft = fage / flash_dur;
        let flash_r = r_in * f_scale * (0.35 + 0.92 * (1.0 - (1.0 - ft) * (1.0 - ft)));
        let norm = dist / max(flash_r, 0.001);
        let core = exp(-norm * norm * 4.5);
        let flash_a = clamp(core * (1.0 - ft) * (1.0 - ft * 0.35) * 1.15, 0.0, 0.96);
        let rim_col = select(vec3<f32>(1.0, 0.8, 0.5), vec3<f32>(0.94, 0.97, 1.0), secondary);
        c = core_over(c, mix(rim_col, vec3<f32>(1.0, 0.98, 0.94), core), flash_a, 1.0);
    }

    c.a *= 1.0 - smoothstep(0.92, 1.0, clamp(age / max(lifetime, 0.001), 0.0, 1.0));
    if c.a < 0.004 {
        discard;
    }
    return c;
}

// ── Kind 2: SAM mid-air interception airburst ───────────────────────────────
//
// Flash + four-point glint, crackling electric arcs, shrapnel streaks, a shock ring and a
// dark smoke puff so the burst reads on bright land. `seed_in >= 1.5` = dense / reduced-motion LOD.

fn sam_over(dst: vec4<f32>, col: vec3<f32>, e_in: f32) -> vec4<f32> {
    let e = clamp(e_in, 0.0, 1.0);
    let a = e + dst.a * (1.0 - e);
    let rgb = (col * e + dst.rgb * dst.a * (1.0 - e)) / max(a, 0.0001);
    return vec4<f32>(rgb, a);
}

// `code` (expand_dur) = bomb × 4 + battery tier: bomb 0 Atom, 1 Hydrogen, 2 MIRV warhead (its size
// is already in the radius); tier 1 Atomic orange, 2 Modern white, 3 Future cyan with arcs.
fn shade_sam_airburst(
    local_pos: vec2<f32>,
    bound_r: f32,
    age: f32,
    lifetime: f32,
    seed_in: f32,
    code: f32,
) -> vec4<f32> {
    if dot(local_pos, local_pos) > 1.0 {
        discard;
    }
    let bomb = floor(code / 4.0 + 0.01);
    let tier = i32(clamp(round(code - bomb * 4.0), 1.0, 3.0));
    var flash_rgb = array<vec3<f32>, 3>(
        vec3<f32>(1.0, 0.62, 0.25), vec3<f32>(1.0, 0.93, 0.80), vec3<f32>(0.55, 0.90, 1.0));
    var ring_rgb = array<vec3<f32>, 3>(
        vec3<f32>(1.0, 0.80, 0.55), vec3<f32>(0.95, 0.97, 1.0), vec3<f32>(0.62, 0.94, 1.0));
    let flash_col = flash_rgb[tier - 1];
    let ring_col = ring_rgb[tier - 1];
    // A caught Hydrogen bomb burns longer and leaves a denser cloud.
    let heavy = select(1.0, 1.3, bomb > 0.5 && bomb < 1.5);
    let fast_lod = seed_in >= 1.5;
    let seed = fract(seed_in);
    let t = clamp(age / max(lifetime, 0.001), 0.0, 1.0);
    let ease = 1.0 - (1.0 - t) * (1.0 - t);
    let fade = 1.0 - t;
    // Same growth curve as `ActiveBlast::bound_radius` (blasts.rs): work in full-size units.
    let growth = 0.35 + 0.65 * ease;
    let p = local_pos * growth;
    let d = length(p);
    // One screen pixel in full-size units, so thin lines stay visible at any zoom.
    let px_w = growth / max(bound_r * globals.zoom, 1.0);
    let crackle = floor(age * 24.0);

    // 1. Dark smoke puff (contrast halo), lingering after the light is gone.
    let smoke_r = 0.22 + 0.38 * ease;
    let smoke_n = vnoise2(p * 6.0 + vec2<f32>(seed * 31.0, age * 0.8));
    let smoke = (1.0 - smoothstep(smoke_r * 0.35, smoke_r, d - (smoke_n - 0.5) * 0.12))
        * smoothstep(0.02, 0.18, t)
        * (1.0 - smoothstep(0.45, 1.0, t));
    var c = vec4<f32>(vec3<f32>(0.06, 0.07, 0.09), min(smoke * 0.58 * heavy, 0.8));

    // 2. Expanding shock ring.
    let ring_r = 0.15 + 0.80 * ease;
    let ring_w = max(0.035 + 0.07 * fade, 1.5 * px_w);
    let ring = (1.0 - smoothstep(0.0, ring_w, abs(d - ring_r))) * fade * fade;
    c = sam_over(c, ring_col, ring * 0.95);

    // 3. Hot shrapnel streaks flung outward.
    let cells = 16.0;
    let ang = atan2(p.y, p.x) / 6.2831853 + 0.5;
    let cell = floor(ang * cells);
    let h = hash11(cell * 7.13 + seed * 97.0);
    let h2 = hash11(cell * 3.71 + seed * 53.0);
    let lateral = abs(fract(ang * cells) - (0.3 + 0.4 * h)) * d * 6.2831853 / cells;
    let tail = (0.25 + 0.75 * h2) * ease - d;
    let streak = step(0.0, tail)
        * (1.0 - smoothstep(0.0, 0.14, tail))
        * (1.0 - smoothstep(0.0, max(0.016, 1.2 * px_w), lateral))
        * step(0.35, h)
        * (1.0 - smoothstep(0.3, 0.8, t));
    c = sam_over(c, vec3<f32>(1.0, 0.78, 0.40), streak);

    // 4. Crackling electric arcs (Future interceptors only): three jagged bolts that re-strike.
    if !fast_lod && tier == 3 {
        var arcs = 0.0;
        let bolt_w = max(0.012, 1.1 * px_w);
        for (var i = 0; i < 3; i++) {
            let fi = f32(i);
            let base = seed * 6.2831853 + fi * 2.0943951
                + (hash11(seed * 91.0 + fi + crackle * 0.37) - 0.5) * 0.9;
            let dir = vec2<f32>(cos(base), sin(base));
            let along = dot(p, dir);
            let perp = dot(p, vec2<f32>(-dir.y, dir.x));
            let reach = 0.45 + 0.4 * hash11(seed * 37.0 + fi + crackle);
            let jag = (vnoise1(along * 11.0 + fi * 5.3 + seed * 41.0 + crackle * 3.1) - 0.5)
                * 0.30 * along;
            let off = abs(perp - jag) / bolt_w;
            let on_seg = step(0.0, along) * (1.0 - smoothstep(reach * 0.7, reach, along));
            arcs = max(arcs, (exp(-off * off) + 0.35 * exp(-off * off * 0.11)) * on_seg);
        }
        let arc_life = (1.0 - smoothstep(0.25, 0.6, t)) * step(0.3, hash11(crackle + seed * 13.0));
        c = sam_over(c, vec3<f32>(0.80, 0.92, 1.0), arcs * arc_life);
    }

    // 5. Intercept flash: bloom in the tier's colour, white-hot core and a four-point glint.
    let flash = 1.0 - smoothstep(0.0, 0.22 * heavy, t);
    c = sam_over(c, flash_col, exp(-d * d * 8.0) * flash * 0.6);
    let ga = seed * 1.5707963;
    let gx = abs(dot(p, vec2<f32>(cos(ga), sin(ga))));
    let gy = abs(dot(p, vec2<f32>(-sin(ga), cos(ga))));
    let gw = max(0.018, 1.2 * px_w);
    let glint = exp(-(gy / gw) * (gy / gw)) * (1.0 - smoothstep(0.0, 0.9, gx))
        + exp(-(gx / gw) * (gx / gw)) * (1.0 - smoothstep(0.0, 0.9, gy));
    c = sam_over(c, vec3<f32>(1.0), (exp(-d * d * 30.0) * 1.2 + glint * 0.9) * flash);

    if c.a < 0.004 {
        discard;
    }
    return c;
}

// ── Kind 3: Wave-synced building demolition pop ─────────────────────────────
//
// The building's own small explosion, built from the nuke core's pieces (§ Núcleo in
// docs/nuke-vfx.md): a lumpy dust cloud, a shock crest (tiers 1–2), a boiling fireball and a
// flash. Nothing depends on the angle. Debris is the collapse's chunks (42), not this quad.
// `outer_r`    = demolition radius
// `expand_dur` = structure tier (0.0 = standard, 1.0 = industrial/military, 2.0 = capital/nuclear)
// `seed_in`    = fract: phase seed, >= 1.5: high-density / reduced-motion fast LOD

fn shade_building_pop(
    local_pos: vec2<f32>,
    bound_r: f32,
    outer_r: f32,
    tier: f32,
    age: f32,
    lifetime: f32,
    seed_in: f32,
) -> BlastColor {
    if length(local_pos) > 1.0 {
        discard;
    }
    let lod = (seed_in >= 1.5) || (bound_r * globals.zoom < 18.0);
    let seed = fract(seed_in);
    let t = clamp(age / max(lifetime, 0.001), 0.0, 1.0);
    let ease = 1.0 - (1.0 - t) * (1.0 - t);
    // The quad is `outer_r · (0.38 + 0.62·ease)`, or larger to stay 13 px on screen
    // (`build_gpu_instance`); either way the pattern keeps its radius while the quad grows.
    let radius = max(outer_r, bound_r / (0.38 + 0.62 * ease));
    let p = local_pos * bound_r / max(radius, 0.01);
    let r = length(p);
    let q = p * 2.6 + vec2<f32>(seed * 29.0, seed * 13.0);
    var n = vnoise2(q + vec2<f32>(0.0, -age * 0.6));
    var n2 = 0.6;
    var lum = 0.5;
    if !lod {
        n = fbm3(q + warp2(q * 0.8, vec2<f32>(4.1, 2.7)) * 1.2 + vec2<f32>(0.0, -age * 0.6));
        n2 = vnoise2(q * 2.3 + vec2<f32>(7.1, 3.3));
        lum = vnoise2(q * 3.1 + vec2<f32>(age * 1.5, 2.0));
    }
    let big = tier > 1.5;
    var c = BlastColor(vec3<f32>(0.0), 0.0, 0.0);

    // 1. Dust of the collapse rolling out to 0.8 R, lit by the fire at first.
    let dust = billow(r, 0.2 + 0.6 * ease, n, n2) * smoothstep(0.0, 0.1, t) * (1.0 - smoothstep(0.35, 1.0, t)) * 0.6;
    let warm = (1.0 - smoothstep(0.0, 0.45, t)) * (1.0 - smoothstep(0.0, 0.6, r));
    c = core_over(c, mix(vec3<f32>(0.16, 0.14, 0.12), vec3<f32>(0.6, 0.26, 0.08), warm * 0.6), dust, warm * 0.3);

    // 2. Shock crest, tiers 1–2.
    if tier > 0.5 {
        let front = 0.14 + 0.82 * (1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t));
        let grain = select(0.5 + 0.8 * n2, 0.8, lod);
        c = shock_crest(c, (r - front) / 0.05, grain, pow(1.0 - t, 1.4) * select(0.7, 1.0, big));
    }

    // 3. Fireball.
    let fire_t = t / select(0.6, 0.75, big);
    if fire_t < 1.0 {
        let edge = crater_front_fraction(fire_t / 0.35) * select(0.32, 0.45, big) * (0.84 + 0.32 * n);
        let white = (1.0 - fire_t) * (1.0 - fire_t) * (1.0 - fire_t) * 0.3;
        c = fireball_disc(c, r, edge, fire_t, n, lum, select(0.0, 0.1, big), white);
    }

    // 4. Flash.
    c = core_over(c, vec3<f32>(1.0, 0.97, 0.9), exp(-r * r * 40.0) * (1.0 - smoothstep(0.0, 0.15, t)), 1.0);
    if c.a < 0.004 {
        discard;
    }
    return c;
}

// ── Kind 4: In-Flight Nuke Destination Telegraph (drawn in ground pass) ─────
//
// `age`        = flight progress (0.0 .. 1.0)
// `expand_dur` = diplomatic relation (0.0 = Self, 1.0 = Ally/Teammate, 2.0 = Enemy)
// `lifetime`   = floor: nuke level (1 = Atom, 2 = H-Bomb, 3 = MIRV Carrier, 4 = MIRV Warhead)
//                fract * 10.0: coalesced salvo stack boost (0.0 .. 0.8)
// `seed_in`    = fract: phase seed, >= 1.5: reduced_motion

fn shade_nuke_telegraph(
    local_pos: vec2<f32>,
    bound_r: f32,
    inner_r: f32,
    outer_r: f32,
    progress_in: f32,
    relation: f32,
    level_encoded: f32,
    seed_in: f32,
) -> vec4<f32> {
    let world_off = local_pos * bound_r;
    let dist = length(world_off);
    let px_world = 1.0 / max(globals.zoom, 0.01);
    let aa = max(0.35, 0.85 * px_world);
    let stroke_w = max(1.25 * px_world, min(outer_r * 0.022, 2.35));
    let halo_w = stroke_w + 1.15 * px_world;

    if dist > outer_r + halo_w + aa {
        discard;
    }

    let progress = clamp(progress_in, 0.0, 1.0);
    let level = floor(level_encoded + 0.01);
    let stack_boost = clamp(fract(level_encoded) * 10.0, 0.0, 0.8);
    let reduced_motion = seed_in >= 1.5;
    let seed = fract(seed_in);

    // Converging time-to-impact (ETA) ring sweeps from outer_r inward toward ground zero.
    let eta_r = mix(outer_r, inner_r * 0.22, progress);
    let eta_half_w = stroke_w * 0.72;
    let in_inner = dist <= inner_r + halo_w + aa;
    let in_outer = abs(dist - outer_r) <= halo_w + aa;
    let in_eta = !reduced_motion && abs(dist - eta_r) <= eta_half_w + aa;
    let mid_r = mix(inner_r, outer_r, 0.52);
    let in_mirv_mid = abs(level - 3.0) < 0.5 && abs(dist - mid_r) <= stroke_w + aa;

    // Fast early discard in the empty annulus (>75% of octagon fragments exit here in 0 trig ops).
    if !in_inner && !in_outer && !in_eta && !in_mirv_mid {
        discard;
    }

    // Diplomatic palette: Self = Emerald, Ally = Amber, Enemy = Crimson.
    var base_col = vec3<f32>(1.0, 0.16, 0.14);
    var accent_col = vec3<f32>(1.0, 0.62, 0.45);
    if relation < 0.5 {
        base_col = vec3<f32>(0.08, 0.94, 0.42);
        accent_col = vec3<f32>(0.55, 1.0, 0.76);
    } else if relation < 1.5 {
        base_col = vec3<f32>(1.0, 0.78, 0.10);
        accent_col = vec3<f32>(1.0, 0.95, 0.56);
    }

    let urgency = clamp((progress - 0.55) / 0.45, 0.0, 1.0);
    let pulse_freq = 3.2 + urgency * 7.5;
    let pulse = select(
        0.88 + 0.12 * sin(globals.time * pulse_freq + seed * 6.2831853),
        0.90,
        reduced_motion,
    );
    let base_alpha = clamp((0.82 + stack_boost * 0.18) * pulse, 0.0, 0.98);

    var rgb = base_col;
    var alpha = 0.0;
    var halo_alpha = 0.0;

    // 1. Inner lethal wipe zone: radial threat fill + solid high-contrast rim + bullseye pip.
    if in_inner {
        let inner_fill_mask = 1.0 - smoothstep(inner_r - aa, inner_r + aa, dist);
        let r_norm = clamp(dist / max(inner_r, 0.5), 0.0, 1.0);
        let fill_ramp = 0.10 + 0.16 * (r_norm * r_norm) + stack_boost * 0.08 + urgency * 0.05;
        alpha = max(alpha, inner_fill_mask * fill_ramp * pulse);

        let inner_d = abs(dist - inner_r);
        let inner_stroke = 1.0 - smoothstep(stroke_w * 0.75 - aa, stroke_w * 0.75 + aa, inner_d);
        let inner_halo = 1.0 - smoothstep(halo_w * 0.85 - aa, halo_w * 0.85 + aa, inner_d);
        halo_alpha = max(halo_alpha, inner_halo * 0.48 * pulse);
        if inner_stroke > 0.005 {
            rgb = mix(base_col, accent_col, inner_stroke * (0.35 + urgency * 0.35));
            alpha = max(alpha, inner_stroke * base_alpha);
        }

        // Ground-zero bullseye crosshair when zoomed in enough to read cleanly.
        if inner_r * globals.zoom > 16.0 {
            let pip_r = max(1.3, 2.8 * px_world);
            if dist <= pip_r * 2.4 {
                let center_dot = 1.0 - smoothstep(pip_r * 0.75 - aa, pip_r * 0.75 + aa, dist);
                let cross_arm = min(abs(world_off.x), abs(world_off.y));
                let cross_mask = (1.0 - smoothstep(0.65 * px_world, 1.35 * px_world, cross_arm))
                    * smoothstep(pip_r * 1.05, pip_r * 1.35, dist)
                    * (1.0 - smoothstep(pip_r * 2.1, pip_r * 2.4, dist));
                let reticle_core = max(center_dot, cross_mask * 0.85);
                if reticle_core > 0.01 {
                    rgb = mix(rgb, accent_col, reticle_core * 0.65);
                    alpha = max(alpha, reticle_core * base_alpha);
                }
            }
        }
    }

    // 2. Converging ETA pulse ring (gives instant visual reading of remaining flight time).
    if in_eta {
        let eta_d = abs(dist - eta_r);
        let eta_ring = 1.0 - smoothstep(eta_half_w - aa, eta_half_w + aa, eta_d);
        let eta_strength = (0.28 + 0.42 * progress) * eta_ring;
        if eta_strength > 0.005 {
            rgb = mix(rgb, accent_col, eta_ring * 0.55);
            alpha = max(alpha, eta_strength);
        }
    }

    // 3. MIRV Carrier intermediate cluster saturation ring (level == 3).
    if in_mirv_mid {
        let ang_mid = atan2(local_pos.y, local_pos.x);
        let rot_mid = select(globals.time * -0.35, 0.0, reduced_motion);
        let phase_mid = fract(ang_mid / 6.2831853 * 12.0 + rot_mid);
        let dash_mid = 1.0 - smoothstep(0.48, 0.56, phase_mid);
        let mid_stroke = 1.0 - smoothstep(stroke_w * 0.65 - aa, stroke_w * 0.65 + aa, abs(dist - mid_r));
        let mid_a = mid_stroke * dash_mid * base_alpha * 0.78;
        if mid_a > 0.005 {
            rgb = mix(rgb, accent_col, 0.4);
            alpha = max(alpha, mid_a);
        }
    }

    // 4. Outer fallout / troop-damage dashed perimeter ring (atan2 strictly guarded here).
    if in_outer {
        let ang = atan2(local_pos.y, local_pos.x);
        // Seamless integer dash count around 2*PI so there is never a seam at +-PI.
        var num_dashes = 24.0;
        if level > 3.5 {
            num_dashes = 16.0;
        } else if level > 2.5 {
            num_dashes = 32.0;
        } else if level > 1.5 {
            num_dashes = 48.0;
        }
        let rot_speed = select(0.45, 0.22, level > 1.5 && level < 3.5);
        let rot = select(globals.time * rot_speed, 0.0, reduced_motion);
        let cyc = fract(ang / 6.2831853 * num_dashes + rot);
        let dash_aa = clamp(0.04, 0.015, 0.12);
        let dash_mask = smoothstep(0.0, dash_aa, cyc) * (1.0 - smoothstep(0.62 - dash_aa, 0.62 + dash_aa, cyc));

        let outer_d = abs(dist - outer_r);
        let outer_stroke = 1.0 - smoothstep(stroke_w - aa, stroke_w + aa, outer_d);
        let outer_halo = 1.0 - smoothstep(halo_w - aa, halo_w + aa, outer_d);
        halo_alpha = max(halo_alpha, outer_halo * dash_mask * 0.52 * pulse);

        let outer_a = outer_stroke * dash_mask * base_alpha;
        if outer_a > 0.005 {
            // Super-weapons (H-Bomb & MIRV Carrier) get hot accent tips on major cardinal sectors.
            let is_super = level > 1.5 && level < 3.5;
            let cardinal = select(0.0, pow(0.5 + 0.5 * cos(ang * 4.0), 6.0), is_super);
            rgb = mix(base_col, accent_col, cardinal * 0.65 + outer_stroke * 0.20);
            alpha = max(alpha, outer_a);
        }
    }

    // Composite dark contrast halo behind bright strokes so indicators stay crisp on any territory color.
    let total_a = clamp(max(alpha, halo_alpha), 0.0, 0.96);
    if total_a < 0.006 {
        discard;
    }
    let dark_halo_col = vec3<f32>(0.025, 0.03, 0.045);
    let stroke_blend = clamp(alpha / max(total_a, 0.0001), 0.0, 1.0);
    let final_rgb = mix(dark_halo_col, rgb, stroke_blend);
    return vec4<f32>(final_rgb, total_a);
}

// ── Kind 5: Live Nuclear Aiming Reticle & Source Silo Lock (ground pass) ────
//
// `expand_dur` = mode (0.0 = Valid Target Lock, 1.0 = Standby/Invalid Preview, 2.0 = Source Silo Lock)
// `lifetime`   = nuke level (1.0 = Atom, 2.0 = H-Bomb, 3.0 = MIRV)
// `seed_in`    = >= 1.5: reduced_motion

fn shade_nuke_reticle(
    local_pos: vec2<f32>,
    bound_r: f32,
    inner_r: f32,
    outer_r: f32,
    mode: f32,
    level: f32,
    seed_in: f32,
) -> vec4<f32> {
    let reduced_motion = seed_in >= 1.5;
    let world_off = local_pos * bound_r;
    let dist = length(world_off);
    let px_world = 1.0 / max(globals.zoom, 0.01);
    let aa = max(0.35, 0.85 * px_world);
    // Mode 2.0: Source Silo Launch Lock Beacon.
    if mode > 1.5 {
        let stroke_w = max(1.4 * px_world, outer_r * 0.14);
        if dist > outer_r + stroke_w + aa {
            discard;
        }
        let ang = atan2(local_pos.y, local_pos.x);
        let rot = select(globals.time * 0.65, 0.125, reduced_motion);
        let bracket = fract(ang / 6.2831853 * 4.0 + rot);
        let arc_mask = smoothstep(0.04, 0.09, bracket) * (1.0 - smoothstep(0.66, 0.71, bracket));
        let ring = 1.0 - smoothstep(stroke_w - aa, stroke_w + aa, abs(dist - outer_r));
        let inner_pip = 1.0 - smoothstep(stroke_w * 1.1 - aa, stroke_w * 1.1 + aa, dist);
        let a = max(ring * arc_mask * 0.92, inner_pip * 0.75);
        if a < 0.006 {
            discard;
        }
        let col = mix(vec3<f32>(1.0, 0.74, 0.16), vec3<f32>(1.0, 0.95, 0.58), ring);
        return vec4<f32>(select(col,vec3<f32>(1.0,0.17,0.08),mode>2.5), a);
    }

    let stroke_w = max(1.35 * px_world, min(outer_r * 0.024, 2.5));
    let halo_w = stroke_w + 1.2 * px_world;
    if dist > outer_r + halo_w + aa {
        discard;
    }

    let valid = mode < 0.5;
    let is_mirv = level > 2.5;
    let mid_r = mix(inner_r, outer_r, 0.52);

    let in_inner = dist <= inner_r + halo_w + aa;
    let in_outer = abs(dist - outer_r) <= halo_w + aa;
    let in_mid = is_mirv && abs(dist - mid_r) <= stroke_w + aa;
    let on_axis = min(abs(world_off.x), abs(world_off.y)) <= stroke_w * 0.9 + aa;

    if !in_inner && !in_outer && !in_mid && !on_axis {
        discard;
    }

    let primary_col = select(
        vec3<f32>(0.72, 0.78, 0.86),
        vec3<f32>(1.0, 0.34, 0.14),
        valid,
    );
    let accent_col = select(
        vec3<f32>(0.90, 0.94, 1.0),
        vec3<f32>(1.0, 0.84, 0.28),
        valid,
    );
    let alpha_scale = select(0.52, 0.92, valid);
    let breath = select(0.92 + 0.08 * sin(globals.time * 4.5), 0.95, reduced_motion);

    var rgb = primary_col;
    var alpha = 0.0;
    var halo_alpha = 0.0;

    // 1. Inner destruction zone + solid rim.
    if in_inner {
        let fill_mask = 1.0 - smoothstep(inner_r - aa, inner_r + aa, dist);
        let r_norm = clamp(dist / max(inner_r, 0.5), 0.0, 1.0);
        let fill_a = fill_mask * (0.07 + 0.13 * (r_norm * r_norm)) * alpha_scale * breath;
        alpha = max(alpha, fill_a);

        let inner_d = abs(dist - inner_r);
        let inner_ring = 1.0 - smoothstep(stroke_w * 0.8 - aa, stroke_w * 0.8 + aa, inner_d);
        let inner_halo = 1.0 - smoothstep(halo_w * 0.85 - aa, halo_w * 0.85 + aa, inner_d);
        halo_alpha = max(halo_alpha, inner_halo * 0.45 * alpha_scale);
        if inner_ring > 0.005 {
            rgb = mix(primary_col, accent_col, inner_ring * 0.5);
            alpha = max(alpha, inner_ring * alpha_scale * breath);
        }
    }

    // 2. Tactical crosshair ticks spanning the inner rim and center bullseye.
    if on_axis {
        let axis_d = min(abs(world_off.x), abs(world_off.y));
        let line_mask = 1.0 - smoothstep(stroke_w * 0.65 - aa, stroke_w * 0.65 + aa, axis_d);
        let center_tick = smoothstep(1.2 * px_world, 2.2 * px_world, dist)
            * (1.0 - smoothstep(max(3.5, 8.0 * px_world), max(4.2, 9.5 * px_world), dist));
        let rim_tick = smoothstep(inner_r - stroke_w * 2.6, inner_r - stroke_w * 1.8, dist)
            * (1.0 - smoothstep(inner_r + stroke_w * 1.8, inner_r + stroke_w * 2.6, dist));
        let tick_a = line_mask * max(center_tick, rim_tick) * alpha_scale * breath;
        if tick_a > 0.005 {
            rgb = accent_col;
            alpha = max(alpha, tick_a);
        }
    }

    // 3. MIRV intermediate saturation ring.
    if in_mid {
        let ang_m = atan2(local_pos.y, local_pos.x);
        let rot_m = select(globals.time * -0.35, 0.0, reduced_motion);
        let dash_m = 1.0 - smoothstep(0.45, 0.55, fract(ang_m / 6.2831853 * 16.0 + rot_m));
        let ring_m = 1.0 - smoothstep(stroke_w * 0.65 - aa, stroke_w * 0.65 + aa, abs(dist - mid_r));
        let mid_a = ring_m * dash_m * alpha_scale * 0.75;
        if mid_a > 0.005 {
            rgb = mix(primary_col, accent_col, 0.45);
            alpha = max(alpha, mid_a);
        }
    }

    // 4. Outer damage perimeter dashed ring / MIRV cardinal brackets.
    if in_outer {
        let ang = atan2(local_pos.y, local_pos.x);
        let num_dashes = select(select(24.0, 48.0, level > 1.5), 12.0, is_mirv);
        let rot = select(globals.time * 0.35, 0.0, reduced_motion);
        let cyc = fract(ang / 6.2831853 * num_dashes + rot);
        let dash_mask = smoothstep(0.0, 0.04, cyc) * (1.0 - smoothstep(0.62, 0.66, cyc));
        let outer_d = abs(dist - outer_r);
        let outer_ring = 1.0 - smoothstep(stroke_w - aa, stroke_w + aa, outer_d);
        let outer_halo = 1.0 - smoothstep(halo_w - aa, halo_w + aa, outer_d);
        halo_alpha = max(halo_alpha, outer_halo * dash_mask * 0.5 * alpha_scale);
        let outer_a = outer_ring * dash_mask * alpha_scale * breath;
        if outer_a > 0.005 {
            rgb = mix(primary_col, accent_col, 0.35);
            alpha = max(alpha, outer_a);
        }
    }

    let total_a = clamp(max(alpha, halo_alpha), 0.0, 0.95);
    if total_a < 0.006 {
        discard;
    }
    let dark_halo_col = vec3<f32>(0.025, 0.03, 0.045);
    let stroke_blend = clamp(alpha / max(total_a, 0.0001), 0.0, 1.0);
    return vec4<f32>(mix(dark_halo_col, rgb, stroke_blend), total_a);
}

// ── Kind 6: Silo launch ignition (air pass) ─────────────────────────────────
//
// Exhaust thrown out of the silo along the ground, the motor's flame at the mouth and the
// ignition flash. Built from the nuke core's pieces; nothing depends on the angle.

fn shade_nuke_launch(
    local_pos: vec2<f32>,
    age: f32,
    lifetime: f32,
    seed_in: f32,
) -> BlastColor {
    let r = length(local_pos);
    if r > 1.0 {
        discard;
    }
    let lod = seed_in >= 1.5;
    let seed = fract(seed_in);
    let t = clamp(age / max(lifetime, 0.001), 0.0, 1.0);
    let ease = 1.0 - (1.0 - t) * (1.0 - t);
    let q = local_pos * 3.0 + vec2<f32>(seed * 37.0, seed * 11.0);
    var n = vnoise2(q);
    var n2 = 0.6;
    var lum = 0.5;
    if !lod {
        n = fbm3(q + warp2(q * 0.9, vec2<f32>(5.2, 1.3)) * 1.3 + vec2<f32>(age * 0.8, 0.0));
        n2 = vnoise2(q * 2.1 + vec2<f32>(2.7, 8.4));
        lum = vnoise2(q * 4.0 + vec2<f32>(0.0, age * 3.0));
    }
    var c = BlastColor(vec3<f32>(0.0), 0.0, 0.0);

    // 1. Exhaust cloud of steam and smoke, lit orange by the motor at first.
    let cloud = billow(r, 0.18 + 0.72 * ease, n, n2) * (1.0 - smoothstep(0.4, 1.0, t)) * 0.65;
    let lit = (1.0 - smoothstep(0.0, 0.5, t)) * (1.0 - smoothstep(0.0, 0.7, r));
    c = core_over(c, mix(vec3<f32>(0.42, 0.4, 0.38), vec3<f32>(0.85, 0.45, 0.15), lit * 0.7), cloud, lit * 0.35);

    // 2. Motor flame at the silo mouth.
    let flame_t = t / 0.6;
    if flame_t < 1.0 {
        let edge = (0.2 + 0.08 * ease) * (0.84 + 0.32 * n);
        c = fireball_disc(c, r, edge, flame_t, n, lum, 0.15, (1.0 - flame_t) * (1.0 - flame_t) * 0.4);
    }

    // 3. Ignition flash.
    c = core_over(c, vec3<f32>(1.0, 0.97, 0.9), exp(-r * r * 30.0) * (1.0 - smoothstep(0.0, 0.25, t)), 1.0);
    if c.a < 0.004 {
        discard;
    }
    return c;
}

// ── Kind 7: MIRV bus separation (air pass) ──────────────────────────────────
//
// A shock crest racing out, a few hot fragments at random headings and speeds (never evenly
// spaced, so no star), a small fireball and flash, and the smoke the bus leaves behind.

fn shade_mirv_split(
    local_pos: vec2<f32>,
    age: f32,
    lifetime: f32,
    seed_in: f32,
) -> BlastColor {
    let r = length(local_pos);
    if r > 1.0 {
        discard;
    }
    let lod = seed_in >= 1.5;
    let seed = fract(seed_in);
    let t = clamp(age / max(lifetime, 0.001), 0.0, 1.0);
    let ease = 1.0 - (1.0 - t) * (1.0 - t);
    let q = local_pos * 3.4 + vec2<f32>(seed * 19.0, seed * 43.0);
    var n = vnoise2(q);
    var n2 = 0.6;
    if !lod {
        n = fbm3(q + vec2<f32>(age * 0.6, 0.0));
        n2 = vnoise2(q * 2.2 + vec2<f32>(6.3, 1.7));
    }
    var c = BlastColor(vec3<f32>(0.0), 0.0, 0.0);

    // 1. Smoke the bus leaves behind.
    let smoke = billow(r, 0.1 + 0.3 * ease, n, n2) * smoothstep(0.2, 0.5, t) * (1.0 - smoothstep(0.6, 1.0, t)) * 0.35;
    c = core_over(c, vec3<f32>(0.3, 0.29, 0.28), smoke, 0.0);

    // 2. Separation shock crest out to 0.92 R.
    let grain = select(0.45 + 0.9 * n2, 0.8, lod);
    c = shock_crest(c, (r - (0.12 + 0.8 * ease)) / 0.045, grain, pow(1.0 - t, 1.4));

    // 3. Hot fragments with short tails.
    let count = select(7, 4, lod);
    for (var k = 0; k < count; k++) {
        let fk = f32(k);
        let heading = 6.283185 * hash11(seed * 131.0 + fk * 17.3);
        let d = vec2<f32>(cos(heading), sin(heading));
        let head = d * (0.3 + 0.6 * hash11(seed * 71.0 + fk * 5.9)) * ease;
        let tail = 0.14 * (1.0 - t) + 0.02;
        let rel = local_pos - head;
        let along = clamp(-dot(rel, d), 0.0, tail);
        let perp = length(rel + d * along);
        let heat = (1.0 - along / tail) * (1.0 - t);
        let a = exp(-(perp / 0.016) * (perp / 0.016)) * heat * (1.0 - smoothstep(0.7, 1.0, t));
        c = core_over(c, fire_ramp(0.45 + 0.55 * heat), a, 0.9);
    }

    // 4. Fireball and flash.
    let fire_t = t / 0.7;
    if fire_t < 1.0 {
        let edge = crater_front_fraction(fire_t / 0.35) * 0.18 * (0.84 + 0.32 * n);
        c = fireball_disc(c, r, edge, fire_t, n, 0.5, 0.1, (1.0 - fire_t) * (1.0 - fire_t) * (1.0 - fire_t) * 0.5);
    }
    c = core_over(c, vec3<f32>(1.0, 0.97, 0.9), exp(-r * r * 60.0) * (1.0 - smoothstep(0.0, 0.18, t)), 1.0);
    if c.a < 0.004 {
        discard;
    }
    return c;
}

// ── Kind 9: Thermal glint, the dense-salvo stand-in for kinds 0 and 1 ──────
//
// `hot` (expand_dur) 1 = for the core: flash and a small boiling fireball that cools to soot,
// on the core's clock. 0 = for the crater: a small ragged stain with cooling embers.

fn shade_thermal_glint(local_pos: vec2<f32>, age: f32, lifetime: f32, hot: f32, seed_in: f32) -> BlastColor {
    let r = length(local_pos);
    if r > 1.0 {
        discard;
    }
    let n = vnoise2(local_pos * 3.0 + vec2<f32>(fract(seed_in) * 31.0, 5.0));
    var c = BlastColor(vec3<f32>(0.0), 0.0, 0.0);
    if hot < 0.5 {
        let t = clamp(age / max(lifetime, 0.001), 0.0, 1.0);
        let edge = 0.7 + 0.25 * n;
        let a = (1.0 - smoothstep(edge - 0.15, edge, r)) * (1.0 - smoothstep(0.45, 1.0, t)) * 0.7;
        let ember = (1.0 - r) * (1.0 - r) * (1.0 - smoothstep(0.05, 0.5, t));
        c = core_over(c, mix(vec3<f32>(0.05, 0.045, 0.04), fire_ramp(0.5), ember * 0.6), a, ember * 0.5);
    } else {
        let cool = age / 1.3;
        if cool < 1.0 {
            let edge = crater_front_fraction(age / 0.3) * 0.7 * (0.84 + 0.32 * n);
            c = fireball_disc(c, r, edge, cool, n, 0.5, 0.0, (1.0 - cool) * (1.0 - cool) * (1.0 - cool) * 0.3);
        }
        c = core_over(c, vec3<f32>(1.0, 0.98, 0.94), exp(-r * r * 6.0) * (1.0 - smoothstep(0.0, 0.2, age)), 1.0);
    }
    if c.a < 0.004 {
        discard;
    }
    return c;
}

// ── Kind 10: Sovereign Entity Elimination & Naval Sinking Burst (air pass) ──
//
// `inner_r`    = packed 18-bit entity RGB color ((r6 << 12) | (g6 << 6) | b6)
// `expand_dur` = mode (0.0 = Tribe/Bot, 1.0 = Sovereign Player/Empire, 2.0 = Nuclear Kill, 3.0 = Naval Sunk)
// `seed_in`    = fract: phase seed, >= 1.5: high-density / reduced-motion fast LOD

fn unpack_rgb_f32(packed_in: f32) -> vec3<f32> {
    let p = clamp(floor(packed_in + 0.5), 0.0, 262143.0);
    let r = floor(p / 4096.0);
    let rem = p - r * 4096.0;
    let g = floor(rem / 64.0);
    let b = rem - g * 64.0;
    return clamp(vec3<f32>(r, g, b) / 63.0, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn shade_entity_death(
    local_pos: vec2<f32>,
    bound_r: f32,
    packed_rgb: f32,
    mode: f32,
    age: f32,
    lifetime: f32,
    seed_in: f32,
) -> vec4<f32> {
    let dist_n = length(local_pos);
    if dist_n > 1.0 {
        discard;
    }
    let fast_lod = (seed_in >= 1.5) || (bound_r * globals.zoom < 20.0);
    let seed = fract(seed_in);
    let t = clamp(age / max(lifetime, 0.001), 0.0, 1.0);
    let ease = 1.0 - (1.0 - t) * (1.0 - t);
    let ease3 = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
    let fade = 1.0 - t;

    let raw_faction = unpack_rgb_f32(packed_rgb);
    let faction_col = max(raw_faction, vec3<f32>(0.22)) * 1.25;
    let is_naval = mode > 2.5;
    let is_nuke = mode > 1.5 && mode < 2.5;
    let is_sovereign = mode > 0.5;

    var accent_col = vec3<f32>(1.88, 1.32, 0.42);
    if is_naval {
        accent_col = vec3<f32>(1.40, 1.85, 2.15);
    } else if is_nuke {
        accent_col = vec3<f32>(2.15, 1.72, 0.36);
    } else if is_sovereign {
        accent_col = vec3<f32>(2.10, 1.58, 0.48);
    }

    // 1. Primary expanding sovereign shockwave ring + dark contrast halo.
    let ring_r = 0.14 + 0.72 * ease3;
    let ring_w = 0.13 * (1.0 - t * 0.42);
    let ring_d = abs(dist_n - ring_r);
    let outer_ring = 1.0 - smoothstep(0.0, ring_w, ring_d);
    let halo_ring = (1.0 - smoothstep(0.0, ring_w * 2.0, ring_d)) * 0.52 * fade;

    // 2. Segmented sovereign crown / naval ripple inner fracture ring.
    let crown_r = 0.08 + 0.52 * ease;
    let crown_d = abs(dist_n - crown_r);
    var crown_ring = 0.0;
    var rays = 0.0;
    if crown_d < ring_w * 1.35 || (!fast_lod && dist_n < ring_r + 0.08) {
        let ang = atan2(local_pos.y, local_pos.x);
        let segs = select(8.0, 12.0, is_sovereign && !is_naval);
        let cyc = fract(ang / 6.2831853 * segs + seed);
        let dash = smoothstep(0.05, 0.15, cyc) * (1.0 - smoothstep(0.62, 0.72, cyc));
        crown_ring = (1.0 - smoothstep(0.0, ring_w * 1.1, crown_d)) * dash * 0.82;

        // 3. Radial emblem shatter rays & flying crystalline/ember shards.
        let spoke_base = 0.5 + 0.5 * cos(ang * segs + seed * 6.2831853);
        let spoke_2 = spoke_base * spoke_base;
        rays = spoke_2 * spoke_2 * spoke_base
            * smoothstep(0.06, 0.22, dist_n)
            * (1.0 - smoothstep(0.18, ring_r + 0.06, dist_n))
            * (1.0 - smoothstep(0.0, 0.78, t));
        if !fast_lod && rays > 0.01 {
            let shard_band = vnoise1(dist_n * 10.5 - ease3 * 5.2 + seed * 23.1);
            rays *= smoothstep(0.22, 0.65, shard_band) * 1.4;
        }
    }

    // 4. Fast implosion-to-explosion core flash + tactical elimination cross scar.
    let core_flash = exp(-dist_n * dist_n * 15.0) * (1.0 - smoothstep(0.0, 0.46, t));
    let cross_arm = min(abs(local_pos.x), abs(local_pos.y));
    let cross_flare = (1.0 - smoothstep(0.0, 0.045, cross_arm))
        * (1.0 - smoothstep(0.05, 0.58 * (1.0 - 0.35 * t), dist_n))
        * (1.0 - smoothstep(0.0, 0.54, t))
        * 0.85;

    let hot_a = clamp(
        (outer_ring * 0.90 + crown_ring + rays * 0.72) * fade + core_flash * 1.15 + cross_flare,
        0.0,
        1.0,
    );
    let total_a = clamp(max(hot_a, halo_ring), 0.0, 0.96);
    if total_a < 0.004 {
        discard;
    }

    let hot_mix = clamp(core_flash + cross_flare * 0.75 + outer_ring * 0.38, 0.0, 1.0);
    let burst_col = mix(faction_col, accent_col, hot_mix);
    let dark_halo = vec3<f32>(0.025, 0.03, 0.045);
    let stroke_blend = clamp(hot_a / max(total_a, 0.0001), 0.0, 1.0);
    return vec4<f32>(mix(dark_halo, burst_col, stroke_blend), total_a);
}

// Deploy coordinates are in units of the composition radius, screen Y down.
fn deploy_feet(age: f32, fall: f32, seed: f32) -> vec2<f32> {
    let u = smoothstep(0.0, 0.065, age) * min(age / fall, 1.0);
    return vec2<f32>((seed - 0.5) * 0.18 * sin(u * 3.141593), -2.68 * (1.0 - u * u));
}

fn deploy_soil(p: vec2<f32>, age: f32, fall: f32, seed: f32, reduced: bool) -> vec4<f32> {
    let r = length(p);
    let t = age - fall;
    let gold = vec3<f32>(1.0, 0.58 + 0.13 * seed, 0.19);
    if reduced || t < 0.0 {
        let u = select(age / fall, 0.55, reduced);
        let rim = 1.0 - smoothstep(0.008, 0.037, abs(r - (0.34 - 0.18 * u)));
        let halo = exp(-11.0 * r * r);
        let fade = select(1.0, 1.0 - smoothstep(0.14, 0.36, age), reduced);
        return vec4<f32>(gold + rim * vec3<f32>(0.0, 0.22, 0.31),
            min(1.0, rim * 0.78 + halo * (0.24 + 0.5 * u)) * fade);
    }
    let u = min(t / 0.34, 1.0);
    let q = p * (5.4 - t * 1.9) + vec2<f32>(seed * 39.0, t * 0.94);
    let n = 0.66 * vnoise2(q) + 0.34 * vnoise2(q * 2.73 - vec2<f32>(t, 3.0));
    let front = 0.14 + 0.74 * u * (2.0 - u);
    let ring = (1.0 - smoothstep(0.006, 0.06, abs(r - front + (n - 0.5) * 0.09))) * (1.0 - u);
    let drift = 0.13 + 0.53 * (1.0 - exp(-4.8 * t));
    let cloud = 1.0 - smoothstep(0.015, 0.16 + 0.17 * t, abs(r - drift + (n - 0.5) * 0.47));
    let dust = cloud * smoothstep(0.14, 0.76, n) * (1.0 - smoothstep(0.14, 1.2, t));
    let earth = mix(vec3<f32>(0.085, 0.039, 0.018), vec3<f32>(0.85, 0.53, 0.25), n * n);
    let flash = exp(-13.0 * r * r) * (1.0 - smoothstep(0.0, 0.12, t));
    let light = min(1.0, ring + 1.65 * flash);
    let color = mix(earth, gold + vec3<f32>(0.0, 0.24, 0.48) * flash, light);
    return vec4<f32>(color, min(1.0, dust + light) * (1.0 - smoothstep(0.88, 1.0, r)));
}

fn deploy_beam(p: vec2<f32>, age: f32, fall: f32, seed: f32) -> vec4<f32> {
    let t = age - fall;
    let h = 1.92 - p.y * 2.0;
    let feet = deploy_feet(age, fall, seed);
    let trail = smoothstep(0.04, 0.45, h + feet.y);
    let flow = vec2<f32>(p.x * 5.0 + seed * 51.0, h * 1.4 - age * 8.0);
    let noise = vnoise2(flow) * 0.65 + vnoise2(flow * 2.2) * 0.35;
    let x = p.x - feet.x / 0.49 + (noise - 0.5) * (0.1 + 0.32 * trail);
    let w = 0.27 + hash11(seed * 53.0) * 0.12;
    let strand = 1.0 - smoothstep(0.01, 0.075, abs(abs(x) - w));
    let core = exp(-22.0 * x * x);
    let glow = exp(-4.8 * x * x);
    let streaks = smoothstep(0.49, 0.75, noise) * glow;
    let collapse = 1.0 - smoothstep(0.0, 0.12, t);
    let envelope = smoothstep(-0.07, 0.04, h) * (1.0 - smoothstep(2.95 * collapse, 3.88 * collapse + 0.001, h))
        * (1.0 - smoothstep(0.65, 0.98, abs(p.x))) * smoothstep(0.0, 0.065, age);
    let heat = core * 0.5 + streaks + strand * 0.6;
    let color = mix(vec3<f32>(1.0, 0.34 + seed * 0.13, 0.045), vec3<f32>(1.0, 0.96, 0.71), min(heat, 1.0));
    let alpha = glow * 0.23 + heat * (0.38 + trail * 0.72) + core * smoothstep(-0.1, 0.0, t);
    return vec4<f32>(color, min(1.0, alpha) * envelope * collapse);
}

fn deploy_figure(p: vec2<f32>, t: f32) -> vec4<f32> {
    let head = length(p - vec2<f32>(0.0, -0.56)) - 0.186;
    let mantle = max(abs(p.x) - (0.33 + p.y * 0.22),
        max(-p.y - 0.36 + 0.45 * abs(p.x), p.y - 0.68 + 0.12 * cos(p.x * 12.0)));
    let d = min(head, mantle);
    let rim = 1.0 - smoothstep(0.015, 0.105, abs(d));
    let hot = smoothstep(-0.055, 0.02, t);
    let col = mix(vec3<f32>(0.16, 0.065, 0.022), vec3<f32>(1.0, 0.93, 0.64), max(hot, rim));
    return vec4<f32>(col, (1.0 - smoothstep(0.012, 0.17, d)) * (1.0 - smoothstep(0.0, 0.10, t)));
}

fn shade_deploy(in: VertexOutput) -> vec4<f32> {
    let kind = in.params.z;
    let p = in.local_pos;
    let age = in.radii_age.w;
    let fall = in.params.x;
    let seed = in.params.w;
    if kind < 11.5 { return deploy_soil(p, age, fall, seed, in.radii_age.z < 0.0); }
    if kind < 12.5 { return deploy_beam(p, age, fall, seed); }
    if kind < 13.5 { return deploy_figure(p, age - fall); }
    if kind < 14.5 { return vec4<f32>(0.05, 0.022, 0.01, 1.0 - smoothstep(0.23, 1.0, length(p))); }
    let edge = max(abs(p.x) * 0.84 + abs(p.y) * 0.65, max(abs(p.y) + p.x * 0.28, -p.x));
    let facet = smoothstep(-0.14, 0.0, p.x - p.y * 0.66);
    let rock = mix(vec3<f32>(0.064, 0.028, 0.014), vec3<f32>(0.53, 0.29, 0.11), facet);
    return vec4<f32>(rock, 1.0 - smoothstep(0.58, 0.75, edge));
}

// ── Attack tap themes (docs/attack-vfx.md, docs/attack-themes.md) ─────────
// Units of the instance radius (the push's composition radius R), screen Y down.
// `inner_radius` = world push angle, `outer_radius` = heat, `expand_dur` = life,
// and for particles (17–20, 23–25) `lifetime_secs` = speed in R per second.
// Fire (Ancient) 16–21, Forage (wilderness) 22–25. Cease fire: snuff 26, hush 27.

fn attack_dir(angle: f32) -> vec2<f32> {
    return normalize(vec2<f32>(cos(angle), sin(angle) * globals.board_y_scale) + vec2<f32>(1e-5, 0.0));
}

// Ballistic arc for embers and twigs: `lift` is the apex height in R.
fn fleck_path(d: vec2<f32>, speed: f32, age: f32, u: f32, lift: f32) -> vec2<f32> {
    return d * speed * age * (1.0 - 0.4 * u) - vec2<f32>(0.0, 4.0 * lift * u * (1.0 - u));
}

fn leaf_flip(age: f32, seed: f32) -> f32 {
    return cos(age * (4.0 + 4.0 * hash11(seed * 97.0)) + seed * 9.0);
}

fn forage_offset(local: vec2<f32>, inst: BlastInstance) -> vec2<f32> {
    let d = attack_dir(inst.inner_radius);
    let n = vec2<f32>(-d.y, d.x);
    let age = max(inst.age_secs, 0.0);
    let u = clamp(age / max(inst.expand_dur, 0.001), 0.0, 1.0);
    let h = hash11(inst.seed * 97.0);
    let speed = inst.lifetime_secs;
    if inst.kind < 23.5 {
        // Leaf: kicked up and out of the brush, drag kills the push, then it falls slowly,
        // swaying and tumbling (the width flips as it turns over).
        let along = speed * (1.0 - exp(-2.8 * age)) / 2.8;
        let y = -(0.35 + 0.45 * h) * (1.0 - exp(-5.0 * age)) + 0.3 * age;
        let sway = sin(age * 6.0 + inst.seed * 40.0) * 0.12 * smoothstep(0.0, 0.3, age);
        let spin = inst.seed * 6.283 + age * (3.0 + 5.0 * h) * select(-1.0, 1.0, h > 0.5);
        let flip = max(abs(leaf_flip(age, inst.seed)), 0.18);
        let size = 0.055 + 0.06 * hash11(inst.seed * 31.0);
        return d * along + n * sway + vec2<f32>(0.0, y) + rotate2(local * size * vec2<f32>(1.0, 0.55 * flip), spin);
    }
    if inst.kind < 24.5 {
        // Dust: kicked along the push, hugging the ground, spreading wide and low.
        let ease = 1.0 - (1.0 - u) * (1.0 - u);
        let drift = d * speed * ease * 0.6 + n * (h - 0.5) * 0.4 * ease - vec2<f32>(0.0, 0.08 + 0.25 * ease);
        return drift + local * (0.16 + 0.12 * h) * (0.6 + 1.6 * sqrt(u)) * vec2<f32>(1.3, 0.85);
    }
    // Twig: a short low arc, spinning end over end.
    let spin = inst.seed * 6.283 + age * (10.0 + 10.0 * h);
    let axis = vec2<f32>(cos(spin), sin(spin));
    let q = local * vec2<f32>(0.05 + 0.03 * h, 0.012);
    return fleck_path(d, speed, age, u, 0.15 + 0.3 * h) + axis * q.x + vec2<f32>(-axis.y, axis.x) * q.y;
}

fn attack_offset(local: vec2<f32>, inst: BlastInstance) -> vec2<f32> {
    if inst.kind > 55.5 {
        return launch_offset(local, inst);
    }
    if inst.kind > 51.5 {
        return arms_offset(local, inst);
    }
    if inst.kind > 44.5 {
        return sam_offset(local, inst);
    }
    if inst.kind > 33.5 {
        return nuke_offset(local, inst);
    }
    if inst.kind > 27.5 {
        return defense_offset(local, inst);
    }
    if inst.kind > 22.5 && inst.kind < 25.5 {
        return forage_offset(local, inst);
    }
    if inst.kind < 16.5 || inst.kind > 20.5 {
        return local;
    }
    let d = attack_dir(inst.inner_radius);
    let n = vec2<f32>(-d.y, d.x);
    let age = max(inst.age_secs, 0.0);
    let life = max(inst.expand_dur, 0.001);
    let u = clamp(age / life, 0.0, 1.0);
    let h = hash11(inst.seed * 97.0);
    let speed = inst.lifetime_secs;
    let heat = inst.outer_radius;
    if inst.kind < 18.5 {
        // Fire puff: the stream (17) is carried along the push with drag; a lick (18) rises from
        // its tile. Buoyancy grows with age, so both curl upward as they cool.
        let lick = inst.kind > 17.5;
        let along = speed * (1.0 - exp(-3.2 * age)) / 3.2;
        let wob = (vnoise1(age * 3.0 + inst.seed * 50.0) - 0.5) * 0.3 * u;
        let rise = select(0.12 + 0.3 * age + 0.9 * age * age, 0.08 + 0.5 * age + 0.6 * age * age, lick);
        let r0 = select(0.15 + 0.12 * h, 0.1 + 0.08 * h, lick) * (0.85 + 0.3 * (heat - 1.0));
        let shape = select(vec2<f32>(1.0), vec2<f32>(0.85, 1.3), lick);
        return d * along + n * wob - vec2<f32>(0.0, rise) + local * r0 * (0.6 + 1.6 * pow(u, 0.7)) * shape;
    }
    if inst.kind < 19.5 {
        // Ember: ballistic arc, streak quad aligned with its velocity.
        let lift = 0.3 + 0.4 * hash11(inst.seed * 13.0);
        let path = fleck_path(d, speed, age, u, lift);
        let vel = d * speed * (1.0 - 0.8 * u) - vec2<f32>(0.0, 4.0 * lift * (1.0 - 2.0 * u) / life);
        let a = normalize(vel + vec2<f32>(1e-4, 0.0));
        let q = local * vec2<f32>(0.04 + 0.03 * length(vel), 0.022);
        return path + a * q.x + vec2<f32>(-a.y, a.x) * q.y;
    }
    // Smoke: rises fast then hangs, drifts against the push and with a light wind, swells.
    let ease = 1.0 - (1.0 - u) * (1.0 - u);
    let drift = (-d * 0.8 + n * (h - 0.5) * 1.2 + vec2<f32>(0.35, 0.0)) * ease;
    return drift - vec2<f32>(0.0, 0.25 + 2.6 * ease) + local * (0.42 + 0.3 * h) * (0.55 + 1.9 * sqrt(u));
}

fn fire_ramp(h: f32) -> vec3<f32> {
    let x = clamp(h, 0.0, 1.0);
    let a = mix(vec3<f32>(0.30, 0.03, 0.01), vec3<f32>(0.95, 0.26, 0.03), smoothstep(0.0, 0.4, x));
    let b = mix(a, vec3<f32>(1.0, 0.64, 0.13), smoothstep(0.35, 0.72, x));
    return mix(b, vec3<f32>(1.0, 0.96, 0.78), smoothstep(0.7, 1.0, x));
}

fn fbm3(p: vec2<f32>) -> f32 {
    if globals.detail < 0.5 {
        return vnoise2(p) * 0.6 + 0.2;
    }
    return vnoise2(p) * 0.5 + vnoise2(p * 2.03 + vec2<f32>(3.1, 7.7)) * 0.3
        + vnoise2(p * 4.07 + vec2<f32>(9.2, 1.3)) * 0.2;
}

// Domain warp from two noises at `q` and `q + o`, centred on 0. Skipped on Low.
fn warp2(q: vec2<f32>, o: vec2<f32>) -> vec2<f32> {
    if globals.detail < 0.5 {
        return vec2<f32>(0.0);
    }
    return vec2<f32>(vnoise2(q), vnoise2(q + o)) - 0.5;
}

fn rotate2(p: vec2<f32>, a: f32) -> vec2<f32> {
    let cs = vec2<f32>(cos(a), sin(a));
    return vec2<f32>(p.x * cs.x - p.y * cs.y, p.x * cs.y + p.y * cs.x);
}

// Straight colour, coverage, and how much of it adds light instead of covering.
struct BlastColor {
    rgb: vec3<f32>,
    a: f32,
    add: f32,
}

// Eroding fireball: warped fbm scrolls upward inside a soft sphere. The erosion threshold
// climbs with life, so each puff tears into wisps, cools through red and ends as soot.
fn fire_puff(p: vec2<f32>, age: f32, u: f32, seed: f32, heat: f32) -> BlastColor {
    let q = rotate2(p, seed * 6.283 + age * (hash11(seed * 7.0) - 0.5) * 4.0);
    let scroll = vec2<f32>(seed * 31.0, age * 3.2);
    let warp = warp2(q * 2.1 + scroll, vec2<f32>(5.2, 1.3));
    let n = fbm3(q * 3.3 + warp * 1.7 + vec2<f32>(seed * 11.0, age * 4.5));
    let density = (1.0 - smoothstep(0.15, 1.0, length(p + warp * 0.25))) * (0.35 + n);
    let thr = 0.16 + 0.12 * u + 0.7 * u * u;
    let body = smoothstep(thr, thr + 0.2, density);
    let temp = clamp((density - thr) * 1.9 + 0.35 * (1.0 - u) + 0.12 * (heat - 1.0), 0.0, 1.0);
    let soot = smoothstep(0.5, 0.95, u) * (1.0 - temp);
    let a = body * smoothstep(0.0, 0.035, age) * (1.0 - smoothstep(0.8, 1.0, u));
    return BlastColor(mix(fire_ramp(temp), vec3<f32>(0.06, 0.045, 0.035), soot), a, 0.85 * (1.0 - soot));
}

fn attack_strike(p: vec2<f32>, t: f32, angle: f32, seed: f32, reduced: bool) -> BlastColor {
    let r = length(p);
    if reduced {
        let rim = 1.0 - smoothstep(0.03, 0.09, abs(r - 0.34));
        let core = exp(-24.0 * r * r);
        return BlastColor(fire_ramp(0.55 + 0.4 * core), max(rim * 0.8, core) * (1.0 - smoothstep(0.14, 0.42, t)), 0.0);
    }
    let d = attack_dir(angle);
    let along = dot(p, d);
    let across = dot(p, vec2<f32>(-d.y, d.x));
    // Scratch: the match head drags 0.95 toward the tap in 70 ms.
    let tip = mix(-0.95, 0.0, smoothstep(0.0, 0.07, t));
    let scratch = (1.0 - smoothstep(0.0, 0.04, abs(across))) * smoothstep(tip - 0.5, tip, along)
        * (1.0 - step(tip + 0.02, along)) * (1.0 - smoothstep(0.05, 0.11, t));
    // Spark rays.
    let ray_f = (atan2(p.y, p.x) + 3.141593) / 6.283185 * 9.0;
    let ray_h = hash11(floor(ray_f) + seed * 61.0);
    let ray_len = (0.3 + 0.6 * ray_h) * smoothstep(0.02, 0.14, t);
    let ray = (1.0 - smoothstep(0.0, 0.1, abs(fract(ray_f) - 0.5) * r * 2.0)) * step(0.3, ray_h)
        * smoothstep(ray_len, ray_len - 0.25, r) * smoothstep(0.08, 0.2, r) * (1.0 - smoothstep(0.1, 0.24, t));
    let flash = exp(-30.0 * r * r) * smoothstep(0.03, 0.05, t) * (1.0 - smoothstep(0.05, 0.16, t));
    let spark = max(scratch, max(ray * 0.9, flash));
    // Match flame: a puff that blooms 0 -> 1.25 -> 1, then tears apart as it dies.
    let x = clamp((t - 0.05) / 0.17, 0.0, 1.0);
    let s = sin(x * 1.570796) * (1.0 + 0.35 * sin(x * 3.141593)) * mix(1.0, 0.7, smoothstep(0.25, 0.5, t));
    var puff = fire_puff((p - vec2<f32>(0.0, -0.1)) / max(s * 0.6, 0.01), t, smoothstep(0.2, 0.62, t) * 0.95, seed, 1.2);
    puff.a *= step(0.05, t);
    let a = max(puff.a, spark);
    let rgb = mix(puff.rgb, fire_ramp(0.9 + 0.1 * spark), clamp(spark / max(a, 0.001), 0.0, 1.0));
    return BlastColor(rgb, min(a, 1.0), 0.85);
}

// Smoke with volume: warped fbm billows that erode as they rise, lit from above, with a warm
// underbelly while the fire is still below.
fn attack_smoke(p: vec2<f32>, age: f32, life: f32, seed: f32, heat: f32) -> BlastColor {
    let u = clamp(age / max(life, 0.001), 0.0, 1.0);
    let q = rotate2(p, (seed - 0.5) * 2.4 * u) * 1.4 + vec2<f32>(seed * 23.0, age * 0.45);
    let warp = warp2(q * 1.3 + vec2<f32>(0.0, age * 0.2), vec2<f32>(4.1, 2.7 - age * 0.4));
    let n = fbm3(q * 1.8 + warp * 1.4);
    let density = (1.0 - smoothstep(0.2, 1.0, length(p + warp * 0.3))) * (0.4 + 0.9 * n);
    let thr = 0.12 + 0.55 * u;
    let body = smoothstep(thr, thr + 0.35, density);
    let shade = clamp(0.5 - dot(p, vec2<f32>(0.45, 0.6)) * 0.5 + (n - 0.5) * 0.6, 0.0, 1.0);
    let soot = mix(vec3<f32>(0.025, 0.022, 0.02), vec3<f32>(0.2, 0.18, 0.165), shade);
    let lit = (1.0 - smoothstep(0.0, 0.3, u)) * smoothstep(-0.1, 0.8, p.y) * (0.75 + 0.25 * heat);
    let a = body * 0.78 * smoothstep(0.0, 0.12, u) * (1.0 - smoothstep(0.55, 1.0, u));
    return BlastColor(mix(soot, vec3<f32>(0.75, 0.28, 0.05), lit * 0.55), a, lit * 0.35);
}

// Brush parting at the tap: grass blades lean out of a soil hollow over a rolling dust ring.
fn forage_rustle(p: vec2<f32>, t: f32, seed: f32, reduced: bool) -> BlastColor {
    let r = length(p);
    let fade = 1.0 - smoothstep(0.3, 0.62, t);
    let dust_col = vec3<f32>(0.62, 0.52, 0.37);
    if reduced {
        let rim = 1.0 - smoothstep(0.03, 0.09, abs(r - 0.34));
        return BlastColor(dust_col, rim * 0.7 * (1.0 - smoothstep(0.14, 0.42, t)), 0.0);
    }
    let ring_r = 0.12 + 0.6 * (1.0 - exp(-7.0 * t));
    let n = fbm3(p * 4.0 + vec2<f32>(seed * 17.0, t * 2.0));
    let ring = (1.0 - smoothstep(0.0, 0.12 + 0.1 * t, abs(r - ring_r))) * (0.4 + 0.8 * n)
        * (1.0 - smoothstep(0.15, 0.6, t));
    // Blades lean out in 100 ms, then half spring back.
    let lean = smoothstep(0.0, 0.1, t) * (1.0 - 0.6 * smoothstep(0.1, 0.4, t));
    let f = (atan2(p.y, p.x) + 3.141593) / 6.283185 * 13.0;
    let bh = hash11(floor(f) + seed * 71.0);
    let len = (0.32 + 0.4 * bh) * smoothstep(0.0, 0.06, t);
    let taper = clamp(1.0 - r / max(len, 0.01), 0.0, 1.0);
    let w = abs(fract(f) - 0.5) * 2.0;
    let hole = 0.06 + 0.14 * lean;
    let blade = step(0.3, bh) * (1.0 - smoothstep(0.32 * taper, 0.32 * taper + 0.1, w))
        * step(hole, r) * step(r, len) * fade;
    let blade_col = mix(vec3<f32>(0.11, 0.22, 0.06), vec3<f32>(0.46, 0.6, 0.18), 1.0 - taper + 0.3 * bh);
    let soil = (1.0 - smoothstep(hole * 0.6, hole, r)) * lean * 0.6 * fade;
    var rgb = dust_col;
    rgb = mix(rgb, vec3<f32>(0.22, 0.15, 0.09), step(ring, soil));
    rgb = mix(rgb, blade_col, blade);
    return BlastColor(rgb, max(max(ring * 0.75, soil), blade), 0.0);
}

// A pointed blade along x with a midrib; its face darkens as it turns over.
fn forage_leaf(p: vec2<f32>, age: f32, u: f32, seed: f32) -> BlastColor {
    let half_w = 0.55 * (1.0 - p.x * p.x) * (1.0 + 0.25 * p.x);
    let body = (1.0 - smoothstep(-0.08, 0.04, abs(p.y) - half_w)) * step(abs(p.x), 1.0);
    let rib = 1.0 - smoothstep(0.0, 0.08, abs(p.y));
    let green = mix(vec3<f32>(0.18, 0.36, 0.09), vec3<f32>(0.42, 0.56, 0.14), hash11(seed * 5.0));
    let autumn = mix(vec3<f32>(0.78, 0.56, 0.12), vec3<f32>(0.5, 0.24, 0.08), hash11(seed * 9.0));
    let side = leaf_flip(age, seed);
    var rgb = mix(green, autumn, step(0.72, hash11(seed * 53.0)));
    rgb *= select(0.7, 1.05, side > 0.0) * (0.75 + 0.25 * abs(side));
    rgb = mix(rgb, rgb * 0.62, rib * 0.6);
    return BlastColor(rgb, body * smoothstep(0.0, 0.04, age) * (1.0 - smoothstep(0.75, 1.0, u)), 0.0);
}

// Dirt-track dust: a low tan billow, lit from above, that thins as it spreads.
fn forage_dust(p: vec2<f32>, age: f32, u: f32, seed: f32) -> BlastColor {
    let q = rotate2(p, (seed - 0.5) * 1.6 * u) * 1.6 + vec2<f32>(seed * 19.0, age * 0.3);
    let warp = warp2(q * 1.4, vec2<f32>(3.3, 8.1));
    let n = fbm3(q * 2.2 + warp * 1.3);
    let density = (1.0 - smoothstep(0.2, 1.0, length(p + warp * 0.3))) * (0.45 + 0.9 * n);
    let thr = 0.15 + 0.6 * u;
    let body = smoothstep(thr, thr + 0.3, density);
    let shade = clamp(0.55 - p.y * 0.35 + (n - 0.5) * 0.5, 0.0, 1.0);
    let rgb = mix(vec3<f32>(0.33, 0.26, 0.17), vec3<f32>(0.74, 0.64, 0.47), shade);
    return BlastColor(rgb, body * 0.6 * smoothstep(0.0, 0.1, u) * (1.0 - smoothstep(0.5, 1.0, u)), 0.0);
}

// Snuffed fire: a hot ring collapses into the head, the last spark pops, then a gray "pfft"
// and a thin wick wisp curling up.
fn attack_snuff(p: vec2<f32>, t: f32, seed: f32, reduced: bool) -> BlastColor {
    let r = length(p);
    if reduced {
        let rim = 1.0 - smoothstep(0.03, 0.09, abs(r - 0.3));
        return BlastColor(vec3<f32>(0.5, 0.48, 0.46), rim * 0.7 * (1.0 - smoothstep(0.1, 0.4, t)), 0.0);
    }
    let ring_r = mix(0.85, 0.0, smoothstep(0.0, 0.09, t));
    let ring = (1.0 - smoothstep(0.02, 0.07, abs(r - ring_r))) * (1.0 - smoothstep(0.07, 0.1, t));
    let pop = exp(-60.0 * r * r) * smoothstep(0.07, 0.09, t) * (1.0 - smoothstep(0.09, 0.17, t));
    let hot = max(ring, pop);
    let st = max(t - 0.08, 0.0);
    let su = clamp(st / 0.9, 0.0, 1.0);
    var puff = attack_smoke((p - vec2<f32>(0.0, -0.5 * su)) * 2.2, st, 0.9, seed, 0.0);
    puff.a *= step(0.08, t);
    let top = -0.95 * smoothstep(0.08, 0.6, t);
    let wx = 0.1 * sin(p.y * 9.0 + t * 4.0 + seed * 6.0) * -p.y;
    let wisp = (1.0 - smoothstep(0.012, 0.035, abs(p.x - wx))) * step(top, p.y) * step(p.y, 0.02)
        * smoothstep(top, top + 0.3, p.y) * (1.0 - smoothstep(0.5, 1.0, t)) * 0.7;
    var rgb = mix(puff.rgb, vec3<f32>(0.55, 0.53, 0.5), wisp);
    var a = max(puff.a, wisp);
    rgb = mix(rgb, fire_ramp(0.75 + 0.25 * pop), hot);
    a = max(a, hot);
    return BlastColor(rgb, a, 0.85 * hot);
}

// Hushed brush: the dust ring rolls back into the head and a low puff settles.
fn forage_hush(p: vec2<f32>, t: f32, seed: f32, reduced: bool) -> BlastColor {
    let r = length(p);
    let dust_col = vec3<f32>(0.62, 0.52, 0.37);
    if reduced {
        let rim = 1.0 - smoothstep(0.03, 0.09, abs(r - 0.3));
        return BlastColor(dust_col, rim * 0.7 * (1.0 - smoothstep(0.1, 0.4, t)), 0.0);
    }
    let ring_r = mix(0.85, 0.08, smoothstep(0.0, 0.12, t));
    let n = fbm3(p * 4.0 + vec2<f32>(seed * 17.0, t * 2.0));
    let ring = (1.0 - smoothstep(0.0, 0.1, abs(r - ring_r))) * (0.5 + 0.7 * n) * (1.0 - smoothstep(0.1, 0.16, t));
    let st = max(t - 0.1, 0.0);
    var puff = forage_dust(p * 1.8, st, clamp(st / 0.9, 0.0, 1.0), seed);
    puff.a *= step(0.1, t);
    return BlastColor(mix(puff.rgb, dust_col, step(puff.a, ring)), max(ring * 0.8, puff.a), 0.0);
}

fn shade_forage(kind: f32, p: vec2<f32>, age: f32, u: f32, seed: f32, reduced: bool) -> BlastColor {
    if kind < 22.5 { return forage_rustle(p, age, seed, reduced); }
    if kind < 23.5 { return forage_leaf(p, age, u, seed); }
    if kind < 24.5 { return forage_dust(p, age, u, seed); }
    let core = 1.0 - smoothstep(0.55, 1.0, length(p));
    let rgb = mix(vec3<f32>(0.24, 0.15, 0.07), vec3<f32>(0.5, 0.38, 0.2), hash11(seed * 3.0));
    return BlastColor(rgb, core * smoothstep(0.0, 0.03, age) * (1.0 - smoothstep(0.7, 1.0, u)), 0.0);
}

fn shade_attack(in: VertexOutput) -> BlastColor {
    let kind = in.params.z;
    let p = in.local_pos;
    let age = in.radii_age.w;
    let life = in.params.x;
    let seed = in.params.w;
    let heat = in.radii_age.z;
    let u = clamp(age / max(life, 0.001), 0.0, 1.0);
    if kind > 55.5 { return shade_launch(in); }
    if kind > 51.5 { return shade_arms(in); }
    if kind > 44.5 { return shade_sam(in); }
    if kind > 33.5 { return shade_nuke(in); }
    if kind > 27.5 { return shade_defense(in); }
    if kind > 26.5 { return forage_hush(p, age, seed, heat < 0.0); }
    if kind > 25.5 { return attack_snuff(p, age, seed, heat < 0.0); }
    if kind > 21.5 { return shade_forage(kind, p, age, u, seed, heat < 0.0); }
    if kind < 16.5 { return attack_strike(p, age, in.radii_age.y, seed, heat < 0.0); }
    if kind < 18.5 { return fire_puff(p, age, u, seed, heat); }
    if kind < 19.5 {
        let core = 1.0 - smoothstep(0.15, 1.0, length(p));
        let blink = 0.65 + 0.35 * vnoise1(age * 25.0 + seed * 60.0);
        let fade = core * smoothstep(0.0, 0.03, age) * (1.0 - smoothstep(0.7, 1.0, u));
        if heat > 7.5 {
            // Cold spark from a Future ruin (docs/city-wipe-vfx.md): cyan, white at the core.
            let hot = (1.0 - u) * core * blink;
            return BlastColor(mix(vec3<f32>(0.1, 0.55, 0.9), vec3<f32>(0.85, 1.0, 1.0), hot), fade, 1.0);
        }
        return BlastColor(fire_ramp(0.15 + 1.1 * (1.0 - u) * core * blink),
            core * smoothstep(0.0, 0.03, age) * (1.0 - smoothstep(0.7, 1.0, u)), 0.95);
    }
    if kind < 20.5 { return attack_smoke(p, age, life, seed, heat); }
    // Light pool under the fire: pure added light on the terrain.
    let r = length(p);
    let flick = 0.85 + 0.15 * vnoise1(age * 7.0 + seed * 10.0);
    return BlastColor(vec3<f32>(1.0, 0.45, 0.12), exp(-2.6 * r * r) * 0.55 * flick * (1.0 - smoothstep(0.8, 1.0, r)), 1.0);
}

// ── Defense posts (docs/defense-vfx.md) ──────────────────────────────────
// Kinds by role: 28 mark, 29 wall, 30 shot, 31 hit, 32 shard, 33 wave.
// `outer_radius` = era (0 Ancient … 7 Future) + 0.99 × strength. Walls stand upright on a
// ground line at y = 0.45 of their quad and rise from it.

fn def_era(code: f32) -> i32 {
    return i32(clamp(floor(code), 0.0, 7.0));
}

fn def_strength(code: f32) -> f32 {
    return clamp(fract(code) / 0.99, 0.0, 1.0);
}

fn def_base(e: i32) -> vec3<f32> {
    var c = array<vec3<f32>, 8>(
        vec3<f32>(0.40, 0.26, 0.13), vec3<f32>(0.72, 0.50, 0.22), vec3<f32>(0.52, 0.50, 0.47),
        vec3<f32>(0.45, 0.36, 0.22), vec3<f32>(0.47, 0.43, 0.30), vec3<f32>(0.56, 0.56, 0.54),
        vec3<f32>(0.32, 0.35, 0.38), vec3<f32>(0.25, 0.90, 1.00));
    return c[e];
}

fn def_accent(e: i32) -> vec3<f32> {
    var c = array<vec3<f32>, 8>(
        vec3<f32>(1.0, 0.60, 0.15), vec3<f32>(1.0, 0.86, 0.52), vec3<f32>(0.86, 0.83, 0.76),
        vec3<f32>(0.96, 0.93, 0.86), vec3<f32>(1.0, 0.85, 0.32), vec3<f32>(1.0, 0.78, 0.40),
        vec3<f32>(1.0, 0.18, 0.12), vec3<f32>(0.85, 1.0, 1.0));
    return c[e];
}

// How much of each Era's light adds instead of covering.
fn def_glow(e: i32) -> f32 {
    var g = array<f32, 8>(0.0, 0.0, 0.0, 0.0, 0.6, 0.5, 0.8, 1.0);
    return g[e];
}

// Lay an added light over a covering body.
fn over_light(body: BlastColor, light_rgb: vec3<f32>, light: f32) -> BlastColor {
    let a = max(body.a, light);
    let w = clamp(light / max(a, 0.001), 0.0, 1.0);
    return BlastColor(mix(body.rgb, light_rgb, w), a, mix(body.add, 1.0, w));
}

// Signed distance-like value to the nearest hexagon edge: 0 on the edge, ~0.5 at the centre.
fn hex_edge(p: vec2<f32>) -> f32 {
    let r = vec2<f32>(1.0, 1.7320508);
    let h = r * 0.5;
    let a = p - r * floor(p / r) - h;
    let b = (p - h) - r * floor((p - h) / r) - h;
    let g = select(b, a, dot(a, a) < dot(b, b));
    let q = abs(g);
    return 0.5 - max(dot(q, vec2<f32>(0.5, 0.8660254)), q.x);
}

// Ancient: sharpened stakes leaning toward the attacker, one torch per segment.
fn wall_palisade(q: vec2<f32>, t: f32, seed: f32, d: vec2<f32>) -> BlastColor {
    let base = 0.45;
    let lean = (base - q.y) * 0.25 * d.x;
    let cell = (q.x - lean + 1.0) * 2.0;
    let id = floor(cell);
    let h = 0.55 + 0.3 * hash11(id + seed * 37.0);
    let top = base - h;
    let cx = fract(cell) - 0.5;
    let k = clamp((base - q.y) / h, 0.0, 1.0);
    let half_w = 0.32 * (1.0 - smoothstep(0.72, 1.0, k));
    let inside = (1.0 - smoothstep(half_w - 0.06, half_w + 0.02, abs(cx))) * step(top, q.y)
        * step(q.y, base) * step(abs(q.x), 0.98);
    let grain = 0.85 + 0.15 * sin(q.y * 40.0 + id * 3.0);
    var rgb = vec3<f32>(0.40, 0.26, 0.13) * grain * (0.8 + 0.4 * (0.5 - cx));
    rgb = mix(rgb, vec3<f32>(0.12, 0.07, 0.03), smoothstep(half_w - 0.12, half_w, abs(cx)));
    let torch = floor(hash11(seed * 13.0) * 4.0);
    let th = 0.55 + 0.3 * hash11(torch + seed * 37.0);
    let tp = vec2<f32>((torch + 0.5) * 0.5 - 1.0 + th * 0.25 * d.x, base - th - 0.07);
    let flick = 0.75 + 0.25 * vnoise1(t * 14.0 + seed * 40.0);
    let tq = (q - tp) * vec2<f32>(1.0, 0.7);
    let flame = exp(-110.0 * dot(tq, tq)) * flick;
    return over_light(BlastColor(rgb, inside, 0.0), fire_ramp(0.6 + 0.4 * flame), flame);
}

// Classical: overlapping bronze shields with a red band, spears behind, a shine that sweeps.
fn wall_shields(q: vec2<f32>, t: f32, f: f32, seed: f32) -> BlastColor {
    let base = 0.45;
    var rgb = vec3<f32>(0.0);
    var a = 0.0;
    for (var i = 0; i < 2; i++) {
        let x = -0.3 + 0.6 * f32(i);
        let spear = (1.0 - smoothstep(0.015, 0.035, abs(q.x - x))) * step(-0.62, q.y) * step(q.y, base - 0.3);
        let tip = (1.0 - smoothstep(0.0, 0.02, abs(q.x - x) - (q.y + 0.72) * 0.45)) * step(-0.72, q.y) * step(q.y, -0.6);
        let s = max(spear, tip);
        rgb = mix(rgb, select(vec3<f32>(0.35, 0.25, 0.15), vec3<f32>(0.75, 0.75, 0.78), tip > spear), s);
        a = max(a, s);
    }
    for (var i = 0; i < 3; i++) {
        let c = vec2<f32>(-0.6 + 0.6 * f32(i), base - 0.3);
        let r = length(q - c);
        let disc = 1.0 - smoothstep(0.28, 0.31, r);
        let rim = smoothstep(0.22, 0.27, r);
        let boss = 1.0 - smoothstep(0.04, 0.07, r);
        var col = mix(vec3<f32>(0.72, 0.50, 0.22), vec3<f32>(0.42, 0.28, 0.12), rim);
        col = mix(col, vec3<f32>(0.62, 0.13, 0.08), (1.0 - smoothstep(0.035, 0.05, abs(q.y - c.y))) * (1.0 - rim) * 0.6);
        col = mix(col, vec3<f32>(1.0, 0.9, 0.6), boss);
        col *= 0.8 + 0.35 * clamp(0.5 - (q.y - c.y) * 1.5 - (q.x - c.x), 0.0, 1.0);
        rgb = mix(rgb, col, disc);
        a = max(a, disc);
    }
    let sweep = fract(t * 0.6 + seed) * 2.6 - 1.3;
    let shine = exp(-60.0 * pow(q.x - q.y * 0.5 - sweep, 2.0)) * a * (0.3 + 0.7 * f);
    return over_light(BlastColor(rgb, a, 0.0), vec3<f32>(1.0, 0.9, 0.65), shine * 0.8);
}

// Medieval: a stone wall with merlons and offset brick courses.
fn wall_merlons(q: vec2<f32>, seed: f32) -> BlastColor {
    let base = 0.45;
    let body = step(base - 0.4, q.y) * step(q.y, base);
    let merlon = step(base - 0.62, q.y) * step(q.y, base - 0.4) * step(fract((q.x + 1.0) * 1.75), 0.55);
    let inside = max(body, merlon) * step(abs(q.x), 0.95);
    let row = floor((base - q.y) / 0.1);
    let offset = (row - 2.0 * floor(row * 0.5)) * 0.5;
    let col = (q.x + 1.0) * 5.0 + offset;
    let mortar = max(step(fract((base - q.y) / 0.1), 0.12), step(fract(col), 0.08));
    let shade = 0.82 + 0.3 * hash21(vec2<f32>(floor(col), row) + seed * 17.0);
    var rgb = vec3<f32>(0.52, 0.50, 0.47) * shade;
    rgb = mix(rgb, vec3<f32>(0.22, 0.21, 0.2), mortar * 0.8);
    rgb *= 0.85 + 0.25 * smoothstep(base, base - 0.6, q.y);
    return BlastColor(rgb, inside, 0.0);
}

// Renaissance: a sloped earthwork salient topped with wicker gabions.
fn wall_bastion(q: vec2<f32>, t: f32, seed: f32) -> BlastColor {
    let base = 0.45;
    let top = base - 0.42 + 0.22 * abs(q.x);
    let earth = step(top, q.y) * step(q.y, base) * step(abs(q.x), 0.95);
    var rgb = vec3<f32>(0.45, 0.36, 0.22) * (0.8 + 0.3 * vnoise2(q * 9.0 + seed * 20.0));
    rgb = mix(rgb, vec3<f32>(0.32, 0.42, 0.16), (1.0 - smoothstep(0.0, 0.05, q.y - top)) * 0.8);
    var a = earth;
    for (var i = 0; i < 3; i++) {
        let x = -0.45 + 0.45 * f32(i);
        let c = vec2<f32>(x, base - 0.42 + 0.22 * abs(x) - 0.08);
        let r = length((q - c) * vec2<f32>(1.0, 1.2));
        let g = 1.0 - smoothstep(0.1, 0.125, r);
        let weave = 0.75 + 0.25 * sin(q.y * 90.0 + sin(q.x * 60.0) * 2.0);
        rgb = mix(rgb, vec3<f32>(0.52, 0.38, 0.19) * weave, g);
        a = max(a, g);
    }
    return BlastColor(rgb, a, 0.0);
}

// Industrial: two courses of sandbags and a barbed-wire line that shivers under fire.
fn wall_trench(q: vec2<f32>, t: f32, f: f32) -> BlastColor {
    let base = 0.45;
    var rgb = vec3<f32>(0.0);
    var a = 0.0;
    for (var i = 0; i < 9; i++) {
        let top_row = i >= 5;
        let j = select(f32(i), f32(i - 5), top_row);
        let c = select(vec2<f32>(-0.8 + 0.4 * j, base - 0.09), vec2<f32>(-0.6 + 0.4 * j, base - 0.27), top_row);
        let e = (q - c) / vec2<f32>(0.21, 0.1);
        let bag = 1.0 - smoothstep(0.85, 1.0, length(e));
        let col = vec3<f32>(0.52, 0.47, 0.32) * (0.7 + 0.4 * clamp(0.5 - e.y * 0.5, 0.0, 1.0));
        rgb = mix(rgb, col, bag);
        a = max(a, bag);
    }
    let jit = 0.012 * sin(t * 40.0) * f;
    for (var s = 0; s < 2; s++) {
        let y0 = base - 0.6 - 0.1 * f32(s);
        let zig = y0 + 0.04 * (abs(fract(q.x * 6.0 + f32(s) * 0.5) - 0.5) * 4.0 - 1.0) + jit;
        let wire = (1.0 - smoothstep(0.008, 0.022, abs(q.y - zig))) * step(abs(q.x), 0.8);
        rgb = mix(rgb, vec3<f32>(0.18, 0.17, 0.16), wire);
        a = max(a, wire);
    }
    let post = (1.0 - smoothstep(0.015, 0.03, abs(abs(q.x) - 0.75))) * step(base - 0.78, q.y) * step(q.y, base - 0.34);
    rgb = mix(rgb, vec3<f32>(0.25, 0.18, 0.1), post);
    return BlastColor(rgb, max(a, post), 0.0);
}

// Atomic: a concrete bunker with a firing slit and a searchlight that sweeps the attacker.
fn wall_bunker(q: vec2<f32>, t: f32, f: f32, seed: f32, d: vec2<f32>) -> BlastColor {
    let base = 0.45;
    let c = vec2<f32>(0.0, base - 0.21);
    let half_size = vec2<f32>(0.8, 0.21);
    let k = abs(q - c) - half_size + vec2<f32>(0.08);
    let box = length(max(k, vec2<f32>(0.0))) + min(max(k.x, k.y), 0.0) - 0.08;
    let inside = 1.0 - smoothstep(-0.01, 0.01, box);
    var rgb = vec3<f32>(0.56, 0.56, 0.54) * (0.78 + 0.3 * vnoise2(q * 7.0 + seed * 9.0));
    rgb *= 0.8 + 0.3 * smoothstep(base, base - 0.42, q.y);
    let slit = step(base - 0.3, q.y) * step(q.y, base - 0.24) * step(abs(q.x), 0.45);
    rgb = mix(rgb, vec3<f32>(0.04), slit);
    let s = vec2<f32>(0.3, base - 0.27);
    let axis = rotate2(normalize(vec2<f32>(d.x, -0.6)), 0.5 * sin(t * 1.3 + seed * 6.0));
    let v = q - s;
    let along = dot(v, axis);
    let across = abs(dot(v, vec2<f32>(-axis.y, axis.x)));
    let beam = step(0.0, along) * (1.0 - smoothstep(0.1, 0.2, across / max(along, 0.02)))
        * (1.0 - smoothstep(0.3, 1.2, along)) * (0.4 + 0.6 * f);
    return over_light(BlastColor(rgb, inside, 0.0), vec3<f32>(1.0, 0.86, 0.52), beam * 0.6);
}

// Modern: a radar arc with a sweeping tick and red designator dots over a low pad.
fn wall_radar(q: vec2<f32>, t: f32, f: f32, seed: f32) -> BlastColor {
    let base = 0.45;
    let pad = step(base - 0.12, q.y) * step(q.y, base) * step(abs(q.x), 0.7);
    let body = BlastColor(vec3<f32>(0.32, 0.35, 0.38) * (0.85 + 0.2 * step(base - 0.06, q.y)), pad, 0.0);
    let c = vec2<f32>(0.0, base - 0.05);
    let v = q - c;
    let r = length(v);
    let upper = step(v.y, 0.0);
    let arc = (1.0 - smoothstep(0.0, 0.03, abs(r - 0.6))) * upper;
    let sweep = -1.5708 + 1.3 * sin(t * 2.0 + seed * 5.0);
    let wedge = (1.0 - smoothstep(0.0, 0.14, abs(atan2(v.y, v.x) - sweep))) * step(r, 0.6) * upper;
    var light = arc * 0.55 + wedge * 0.22;
    var lit = mix(vec3<f32>(0.75, 1.0, 0.85), vec3<f32>(1.0), wedge);
    var out = over_light(body, lit, light * (0.5 + 0.5 * f));
    for (var i = 0; i < 2; i++) {
        let fi = f32(i);
        let dp = vec2<f32>(-0.4 + 0.8 * fi + 0.2 * (hash11(seed * 7.0 + fi) - 0.5), base - 0.5 - 0.2 * hash11(seed * 11.0 + fi));
        let dot_light = exp(-400.0 * dot(q - dp, q - dp)) * (0.6 + 0.4 * sin(t * 10.0 + fi * 2.0));
        out = over_light(out, vec3<f32>(1.0, 0.18, 0.12), dot_light);
    }
    return out;
}

// Future: a hexagonal force panel that ripples outward while it holds.
fn wall_field(q: vec2<f32>, t: f32, f: f32, seed: f32) -> BlastColor {
    let base = 0.45;
    let panel = step(base - 0.8, q.y) * step(q.y, base) * (1.0 - smoothstep(0.85, 0.95, abs(q.x)));
    let edge = 1.0 - smoothstep(0.0, 0.06, hex_edge(q * 5.0 + vec2<f32>(seed * 3.0, 0.0)));
    let c = vec2<f32>(0.0, base - 0.4);
    let wave_r = fract(t * 1.5 + seed) * 1.2;
    let ripple = (1.0 - smoothstep(0.0, 0.08, abs(length(q - c) - wave_r))) * (0.3 + 0.7 * f);
    let shimmer = 0.85 + 0.15 * sin(t * 6.0 + q.y * 12.0);
    let light = (edge * 0.55 + 0.08 + ripple * 0.6) * panel * shimmer;
    let rgb = mix(vec3<f32>(0.25, 0.9, 1.0), vec3<f32>(1.0, 0.55, 0.95), ripple * 0.35);
    return BlastColor(mix(rgb, vec3<f32>(1.0), ripple * 0.4), clamp(light, 0.0, 1.0), 1.0);
}

fn def_wall(p: vec2<f32>, t: f32, angle: f32, e: i32, f: f32, seed: f32, reduced: bool) -> BlastColor {
    let base = 0.45;
    var rise = 1.0;
    if !reduced {
        let x = clamp(t / 0.16, 0.0, 1.0);
        rise = x * (1.0 + 0.25 * sin(x * 3.1416));
    }
    let q = vec2<f32>(p.x, base - (base - p.y) / max(rise, 0.05));
    let d = attack_dir(angle);
    switch e {
        case 0: { return wall_palisade(q, t, seed, d); }
        case 1: { return wall_shields(q, t, f, seed); }
        case 2: { return wall_merlons(q, seed); }
        case 3: { return wall_bastion(q, t, seed); }
        case 4: { return wall_trench(q, t, f); }
        case 5: { return wall_bunker(q, t, f, seed, d); }
        case 6: { return wall_radar(q, t, f, seed); }
        default: { return wall_field(q, t, f, seed); }
    }
}

// Shot in its velocity-aligned quad, head at +x: stones, arrows, bolts, balls, tracers,
// flak shells, interceptors and light pulses.
fn def_shot(p: vec2<f32>, e: i32) -> BlastColor {
    var cols = array<vec3<f32>, 8>(
        vec3<f32>(0.5, 0.48, 0.45), vec3<f32>(0.35, 0.25, 0.15), vec3<f32>(0.25, 0.25, 0.27),
        vec3<f32>(0.1, 0.1, 0.1), vec3<f32>(1.0, 0.85, 0.35), vec3<f32>(0.3, 0.3, 0.3),
        vec3<f32>(1.0, 1.0, 1.0), vec3<f32>(0.45, 0.95, 1.0));
    let core = 1.0 - smoothstep(0.55, 1.0, length(p));
    let g = def_glow(e);
    let tail = select(1.0, smoothstep(-1.0, 0.7, p.x), g > 0.5);
    var rgb = cols[e];
    if e == 1 || e == 2 {
        rgb = mix(rgb, vec3<f32>(0.62, 0.62, 0.65), step(0.55, p.x));
    }
    return BlastColor(rgb, core * tail, g);
}

fn def_hit(p: vec2<f32>, t: f32, life: f32, e: i32, f: f32, seed: f32) -> BlastColor {
    let u = clamp(t / max(life, 0.001), 0.0, 1.0);
    let r = length(p);
    let flash = exp(-28.0 * r * r) * (1.0 - smoothstep(0.0, 0.1, t));
    let ring = (1.0 - smoothstep(0.0, 0.07, abs(r - (0.15 + 0.7 * sqrt(u))))) * (1.0 - u);
    if e == 7 {
        let hx = 1.0 - smoothstep(0.0, 0.08, hex_edge(p * 4.0 + seed * 5.0));
        return BlastColor(mix(vec3<f32>(0.25, 0.9, 1.0), vec3<f32>(1.0), flash),
            clamp(ring * (0.4 + 0.6 * hx) * step(r, 1.0) + flash, 0.0, 1.0), 1.0);
    }
    var body: BlastColor;
    if e == 5 || e == 6 {
        body = attack_smoke(p * 1.4, t, life, seed, 0.0);
        body.rgb = select(body.rgb, body.rgb * 1.8 + 0.1, e == 6);
    } else {
        body = forage_dust(p * 1.3, t, u, seed);
        body.rgb = mix(body.rgb, def_base(e), 0.35);
    }
    let bright = select(0.35, 1.0, def_glow(e) > 0.0 || e == 1 || e == 3);
    return over_light(body, def_accent(e), max(flash, ring * 0.6) * bright);
}

fn def_shard(p: vec2<f32>, t: f32, life: f32, e: i32, seed: f32) -> BlastColor {
    let u = clamp(t / max(life, 0.001), 0.0, 1.0);
    let body = 1.0 - smoothstep(0.6, 1.0, max(abs(p.x), abs(p.y)));
    let rgb = def_base(e) * (0.7 + 0.5 * hash11(seed * 3.0));
    return BlastColor(rgb, body * smoothstep(0.0, 0.03, t) * (1.0 - smoothstep(0.7, 1.0, u)), def_glow(e));
}

// The Era's emblem over a post that rises: triangle, shield, merlon, star, hexagon, square, dish.
fn def_mark(p: vec2<f32>, t: f32, e: i32, reduced: bool) -> BlastColor {
    var sides = array<f32, 8>(3.0, 24.0, 4.0, 5.0, 6.0, 4.0, 24.0, 6.0);
    let n = sides[e];
    let ang = atan2(p.y, p.x) + 1.5708;
    let seg = 6.283185 / n;
    let k = cos(seg * 0.5) / cos(ang - seg * floor(ang / seg) - seg * 0.5);
    let star = select(1.0, 0.65 + 0.35 * abs(cos(ang * 2.5)), e == 3);
    let x = clamp(t / 0.3, 0.0, 1.0);
    let size = select(0.55 * x * (1.0 + 0.3 * sin(x * 3.1416)), 0.55, reduced);
    let line = 1.0 - smoothstep(0.03, 0.07, abs(length(p) - size * k * star));
    let fade = 1.0 - smoothstep(0.55, 0.9, t);
    return BlastColor(def_accent(e), line * fade, max(def_glow(e), 0.4));
}

// Ground ring that runs out to the post's reach (its quad is the reach).
fn def_wave(p: vec2<f32>, t: f32, life: f32, e: i32) -> BlastColor {
    let u = clamp(t / max(life, 0.001), 0.0, 1.0);
    let rr = 1.0 - (1.0 - u) * (1.0 - u);
    let r = length(p);
    let rim = 1.0 - smoothstep(0.0, 0.025, abs(r - rr));
    let fill = step(r, rr) * 0.06;
    return BlastColor(def_accent(e), (rim * 0.7 + fill) * (1.0 - smoothstep(0.7, 1.0, u)) * step(r, 1.0), 0.5);
}

fn shade_defense(in: VertexOutput) -> BlastColor {
    let kind = in.params.z;
    let p = in.local_pos;
    let age = in.radii_age.w;
    let life = in.params.x;
    let seed = in.params.w;
    let e = def_era(in.radii_age.z);
    let f = def_strength(in.radii_age.z);
    if kind < 28.5 { return def_mark(p, age, e, life < 0.0); }
    if kind < 29.5 { return def_wall(p, age, in.radii_age.y, e, f, seed, life < 0.0); }
    if kind < 30.5 { return def_shot(p, e); }
    if kind < 31.5 { return def_hit(p, age, life, e, f, seed); }
    if kind < 32.5 { return def_shard(p, age, life, e, seed); }
    return def_wave(p, age, life, e);
}

// Shots fly from the post with their Era's arc; shards tumble off a broken wall.
fn defense_offset(local: vec2<f32>, inst: BlastInstance) -> vec2<f32> {
    let e = def_era(inst.outer_radius);
    let age = max(inst.age_secs, 0.0);
    let u = clamp(age / max(inst.expand_dur, 0.001), 0.0, 1.0);
    if abs(inst.kind - 30.0) < 0.5 {
        var arcs = array<f32, 8>(0.22, 0.3, 0.03, 0.12, 0.0, 0.08, 0.02, 0.0);
        var dims = array<vec2<f32>, 8>(
            vec2<f32>(0.5, 0.45), vec2<f32>(1.0, 0.14), vec2<f32>(0.8, 0.16), vec2<f32>(0.5, 0.5),
            vec2<f32>(1.4, 0.12), vec2<f32>(0.45, 0.4), vec2<f32>(1.1, 0.14), vec2<f32>(1.8, 0.2));
        let a = inst.inner_radius;
        let line = vec2<f32>(cos(a), sin(a) * globals.board_y_scale) * inst.lifetime_secs;
        let arc = arcs[e] * inst.lifetime_secs;
        let pos = line * u - vec2<f32>(0.0, 4.0 * arc * u * (1.0 - u));
        let vel = line - vec2<f32>(0.0, 4.0 * arc * (1.0 - 2.0 * u));
        let ax = normalize(vel + vec2<f32>(1e-4, 0.0));
        let q = local * dims[e];
        return pos + ax * q.x + vec2<f32>(-ax.y, ax.x) * q.y;
    }
    if abs(inst.kind - 32.0) < 0.5 {
        let h = hash11(inst.seed * 97.0);
        let d = attack_dir(inst.inner_radius);
        let spin = inst.seed * 6.283 + age * (8.0 + 12.0 * h);
        let axis = vec2<f32>(cos(spin), sin(spin));
        let q = local * vec2<f32>(0.06 + 0.05 * h, 0.035);
        return fleck_path(d, inst.lifetime_secs, age, u, 0.2 + 0.35 * h) + axis * q.x + vec2<f32>(-axis.y, axis.x) * q.y;
    }
    return local;
}

// ── Nuke detonation particles (docs/nuke-vfx.md) ──────────────────────────
// 34 fireball, 35 mushroom column, 36 mushroom cap, 37 dust skirt (ground, born on the wave
// front), 38 glowing debris, 39 falling ash, 40 Hydrogen condensation collar, 41 heat light
// (ground, additive), around R = inner radius. `outer_radius` = bomb (0 Atom, 1 Hydrogen,
// 2 MIRV) + 0.99·intensity; `inner_radius` = outward angle (34, 37, 38), birth time after the
// detonation (35, 39) or place on the ring (36, 40); `lifetime_secs` = speed in R/s (34, 37,
// 38), the detonation's wind in R/s (39) or a moving flag (35, 36, 40; 0 under reduced
// motion); `expand_dur` = life.

fn nuke_bomb(code: f32) -> i32 {
    return i32(clamp(floor(code + 0.01), 0.0, 2.0));
}

// Final cap height and ring radius in R, and when the cap forms. Same as `mushroom` in nuke.rs.
fn nuke_mushroom(bomb: i32) -> vec3<f32> {
    return select(vec3<f32>(3.0, 0.45, 0.35), vec3<f32>(3.4, 0.55, 0.45), bomb == 1);
}

// Cap height `t` s after the detonation. Same curve as `cap_height` in nuke.rs.
fn nuke_cap_height(height: f32, t: f32) -> f32 {
    return height * (0.25 + 0.75 * (1.0 - exp(-t)));
}

// Where on the stem a column puff sits, 0 ground to 1 cap.
fn nuke_column_frac(seed: f32) -> f32 {
    return 0.05 + 0.85 * hash11(seed * 97.0);
}

fn nuke_offset(local: vec2<f32>, inst: BlastInstance) -> vec2<f32> {
    if inst.kind > 41.5 {
        return city_offset(local, inst);
    }
    let age = max(inst.age_secs, 0.0);
    let life = max(inst.expand_dur, 0.001);
    let u = clamp(age / life, 0.0, 1.0);
    let h = hash11(inst.seed * 97.0);
    let h2 = hash11(inst.seed * 31.0);
    let bomb = nuke_bomb(inst.outer_radius);
    let m = nuke_mushroom(bomb);
    let hydrogen = select(1.0, 1.22, bomb == 1);
    let moving = inst.lifetime_secs > 0.0;
    if inst.kind > 40.5 {
        // Heat light: a still disc over the ground around the epicentre.
        return local * select(1.6, 1.8, bomb == 1);
    }
    if inst.kind > 39.5 {
        // Collar: a ring of condensation around the stem at half the cap's height, widening as
        // it fades. Born 0.9 s after the detonation (`COLLAR_BORN` in nuke.rs).
        let t = age + 0.9;
        let height = 0.5 * nuke_cap_height(m.x, t);
        let ring = (0.45 + 0.15 * u) * hydrogen;
        let theta = inst.inner_radius + 0.08 * age;
        let centre = vec2<f32>(cos(theta) * ring, sin(theta) * ring * 0.38 - height);
        return centre + local * (0.16 + 0.05 * h2) * (0.8 + 0.6 * sqrt(u)) * vec2<f32>(1.3, 0.8);
    }
    if inst.kind > 38.5 {
        // Ash: a fleck that starts up in the cloud (its place on the map is already spread in
        // `world_pos`), falls slowly, drifts with the detonation's wind and sways.
        let t = inst.inner_radius;
        let start = nuke_cap_height(m.x, t) * select(0.75 + 0.25 * h, 0.3 + 0.7 * h, bomb == 1);
        let fall = 0.2 + 0.25 * h2;
        let sway = sin(age * (1.6 + h2) + inst.seed * 20.0) * 0.05;
        let p = vec2<f32>(inst.lifetime_secs * age + sway, fall * age - start);
        return p + local * (0.03 + 0.02 * h) * hydrogen;
    }
    if inst.kind > 37.5 {
        // Debris: thrown out of the crater in a ballistic hop, streak aligned with its velocity.
        let d = attack_dir(inst.inner_radius);
        let speed = inst.lifetime_secs;
        let lift = 0.25 + 0.35 * h2;
        let path = d * 0.35 * h + fleck_path(d, speed, age, u, lift);
        let vel = d * speed * (1.0 - 0.8 * u) - vec2<f32>(0.0, 4.0 * lift * (1.0 - 2.0 * u) / life);
        let a = normalize(vel + vec2<f32>(1e-4, 0.0));
        let q = local * vec2<f32>(0.05 + 0.04 * length(vel), 0.02 + 0.01 * h);
        return path + a * q.x + vec2<f32>(-a.y, a.x) * q.y;
    }
    if inst.kind > 36.5 {
        // Dust skirt: already on the wave front, pushed on outward, braking, spreading flat
        // along the front.
        let d = attack_dir(inst.inner_radius);
        let n = vec2<f32>(-d.y, d.x);
        let along = d * inst.lifetime_secs * age * (1.0 - 0.5 * u);
        let r = (0.16 + 0.08 * h2) * (0.6 + sqrt(u)) * hydrogen;
        return along + (n * local.x * 1.4 + d * local.y * 0.7) * r;
    }
    if inst.kind < 34.5 {
        // Fireball: born inside 0.5R, shoved out a little, rising and swelling as it cools.
        let d = attack_dir(inst.inner_radius);
        let start = d * 0.5 * sqrt(h) * vec2<f32>(1.0, 0.6);
        let shove = d * 0.18 * (1.0 - exp(-3.0 * age));
        let rise = inst.lifetime_secs * age * (1.0 - 0.3 * u);
        let r = (0.2 + 0.12 * h2) * (0.6 + 1.2 * sqrt(u)) * hydrogen;
        return start + shove - vec2<f32>(0.0, rise) + local * r;
    }
    if inst.kind < 35.5 {
        // Column: each puff keeps its fraction of the stem, from the ground up to the climbing
        // cap, and the stem narrows upward.
        let f = nuke_column_frac(inst.seed);
        let top = nuke_cap_height(m.x, age + inst.inner_radius);
        let width = 0.42 * (1.0 - 0.55 * f) * hydrogen;
        let x = (h2 - 0.5) * 2.0 * width * 0.5;
        let r = (0.26 + 0.1 * h2) * (1.0 - 0.35 * f) * hydrogen * (0.7 + 0.5 * sqrt(u));
        return vec2<f32>(x, -f * top - 0.06 * age) + local * r;
    }
    // Cap: puffs on a ring that widens as it climbs, each rolling around the torus (up the
    // outside, down the inside). Seen from above, so the ring is squashed. Standing still
    // under reduced motion.
    let t = age + m.z;
    let height = select(m.x * 0.92, nuke_cap_height(m.x, t), moving);
    let ring = select(m.y, m.y * (0.55 + 0.45 * (1.0 - exp(-t / 0.8))), moving);
    let spin = select(0.0, 1.0, moving);
    let theta = inst.inner_radius + 0.12 * age * spin;
    let phi = inst.seed * 6.283 + 2.2 * age * spin;
    let minor = 0.35 * m.y;
    let rr = ring + cos(phi) * minor;
    let centre = vec2<f32>(cos(theta) * rr, sin(theta) * rr * 0.38 - height - sin(phi) * minor * 0.8);
    let r = (0.3 + 0.12 * h2) * (0.75 + 0.5 * sqrt(u)) * (m.y / 0.45);
    return centre + local * r;
}

fn shade_nuke(in: VertexOutput) -> BlastColor {
    let kind = in.params.z;
    if kind > 41.5 { return shade_city(in); }
    let p = in.local_pos;
    let age = in.radii_age.w;
    let life = in.params.x;
    let seed = in.params.w;
    let code = in.radii_age.z;
    let bomb = nuke_bomb(code);
    let intensity = fract(code) / 0.99;
    let u = clamp(age / max(life, 0.001), 0.0, 1.0);
    if kind < 34.5 {
        // Hydrogen burns whiter.
        return fire_puff(p, age, u, seed, 1.25 + 0.3 * intensity + select(0.0, 0.3, bomb == 1));
    }
    if kind > 40.5 {
        // Heat light: orange cooling to red; Hydrogen starts blue-white.
        let r2 = dot(p, p);
        let fall = (1.0 - min(r2, 1.0)) * (1.0 - min(r2, 1.0));
        let warm = fire_ramp(0.15 + 0.75 * (1.0 - u));
        let rgb = select(warm, mix(vec3<f32>(0.82, 0.9, 1.0), warm, smoothstep(0.0, 0.4, u)), bomb == 1);
        let a = fall * pow(1.0 - u, 1.5) * smoothstep(0.0, 0.05, age) * 0.5;
        return BlastColor(rgb, a, 1.0);
    }
    if kind > 39.5 {
        // Collar: bright white condensation, thinner than the smoke around it.
        let base = attack_smoke(p, age, life, seed, 0.0);
        let rgb = mix(vec3<f32>(0.8, 0.83, 0.88), vec3<f32>(0.98, 0.98, 1.0), clamp(base.rgb.g * 4.0, 0.0, 1.0));
        return BlastColor(rgb, base.a * 0.85, 0.0);
    }
    if kind > 38.5 {
        // Ash: a grey fleck that flickers as it tumbles.
        let r = length(p);
        let flicker = 0.55 + 0.45 * sin(age * 9.0 + seed * 40.0);
        let a = (1.0 - smoothstep(0.3, 1.0, r)) * flicker * smoothstep(0.0, 0.15, u)
            * (1.0 - smoothstep(0.7, 1.0, u)) * 0.85;
        return BlastColor(vec3<f32>(0.42, 0.4, 0.38), a, 0.0);
    }
    if kind > 37.5 { return sam_debris(p, age, u, seed); }
    if kind > 36.5 {
        // Hydrogen raises denser, paler dust.
        var dust = forage_dust(p, age, u, seed);
        let hydrogen = select(0.0, 1.0, bomb == 1);
        dust.rgb = mix(dust.rgb, vec3<f32>(0.8, 0.74, 0.62), 0.35 * hydrogen);
        dust.a = min(dust.a * (1.0 + 0.2 * hydrogen), 1.0);
        return dust;
    }
    var smoke = attack_smoke(p, age, life, seed, 1.0 + 0.3 * intensity);
    // Hydrogen smoke is paler, full of condensation.
    smoke.rgb = mix(smoke.rgb, vec3<f32>(0.44, 0.43, 0.42), select(0.0, 0.3, bomb == 1));
    var glow = 0.0;
    if kind < 35.5 {
        // The stem's base glows while the fire is still under it.
        let t = age + in.radii_age.y;
        glow = (1.0 - smoothstep(0.1, 0.4, nuke_column_frac(seed))) * (1.0 - smoothstep(0.8, 1.8, t));
    } else {
        // The cap's underside burns orange for its first moments.
        let t = age + nuke_mushroom(bomb).z;
        glow = (1.0 - smoothstep(0.5, 1.3, t)) * smoothstep(-0.2, 0.7, p.y);
    }
    smoke.rgb = mix(smoke.rgb, fire_ramp(0.58), glow * 0.65);
    smoke.add = max(smoke.add, glow * 0.5);
    return smoke;
}

// ── Falling buildings (docs/city-wipe-vfx.md) ─────────────────────────────
// 42 material chunk, 43 collapse dust, around R = the building's demolition radius.
// `outer_radius` = era (0 Ancient … 7 Future) + 0.99·tier/2; `inner_radius` = direction
// (inside a cone around the wave's); `lifetime_secs` = speed in R/s; `expand_dur` = life.

// Each Era's two materials: Ancient wood and straw, Classical roof tile and marble, Medieval
// stone, Renaissance brick and beams, Industrial brick and iron, Atomic concrete and rebar,
// Modern glass and panels, Future cyan and dark panels.
fn city_material(e: i32, second: bool) -> vec3<f32> {
    var a = array<vec3<f32>, 8>(
        vec3<f32>(0.45, 0.29, 0.14), vec3<f32>(0.66, 0.24, 0.14), vec3<f32>(0.50, 0.49, 0.46),
        vec3<f32>(0.62, 0.30, 0.20), vec3<f32>(0.55, 0.26, 0.17), vec3<f32>(0.60, 0.60, 0.58),
        vec3<f32>(0.70, 0.85, 0.95), vec3<f32>(0.35, 0.90, 1.00));
    var b = array<vec3<f32>, 8>(
        vec3<f32>(0.78, 0.64, 0.32), vec3<f32>(0.90, 0.88, 0.84), vec3<f32>(0.36, 0.35, 0.33),
        vec3<f32>(0.40, 0.27, 0.15), vec3<f32>(0.30, 0.30, 0.32), vec3<f32>(0.38, 0.30, 0.26),
        vec3<f32>(0.45, 0.48, 0.52), vec3<f32>(0.20, 0.24, 0.30));
    return select(a[e], b[e], second);
}

fn city_dust(e: i32) -> vec3<f32> {
    var c = array<vec3<f32>, 8>(
        vec3<f32>(0.62, 0.52, 0.38), vec3<f32>(0.70, 0.58, 0.40), vec3<f32>(0.56, 0.53, 0.48),
        vec3<f32>(0.66, 0.50, 0.40), vec3<f32>(0.42, 0.40, 0.38), vec3<f32>(0.50, 0.50, 0.49),
        vec3<f32>(0.68, 0.69, 0.70), vec3<f32>(0.50, 0.90, 1.00));
    return c[e];
}

fn city_offset(local: vec2<f32>, inst: BlastInstance) -> vec2<f32> {
    if inst.kind > 43.5 {
        // Ruin: flat on the ground, the quad is the patch.
        return local;
    }
    let age = max(inst.age_secs, 0.0);
    let life = max(inst.expand_dur, 0.001);
    let u = clamp(age / life, 0.0, 1.0);
    let h = hash11(inst.seed * 97.0);
    let h2 = hash11(inst.seed * 31.0);
    let e = def_era(inst.outer_radius);
    let tier = def_strength(inst.outer_radius);
    let d = attack_dir(inst.inner_radius);
    if inst.kind < 42.5 {
        // Chunk: a ballistic hop along the cone, spinning. Light planks fly in a long arc,
        // Medieval stone in a short heavy one.
        var lifts = array<f32, 8>(0.55, 0.4, 0.22, 0.35, 0.32, 0.3, 0.36, 0.3);
        var reach = array<f32, 8>(1.0, 0.95, 0.7, 0.9, 0.9, 0.85, 1.0, 1.0);
        var shapes = array<vec2<f32>, 8>(
            vec2<f32>(0.11, 0.035), vec2<f32>(0.08, 0.05), vec2<f32>(0.07, 0.065),
            vec2<f32>(0.08, 0.045), vec2<f32>(0.08, 0.045), vec2<f32>(0.075, 0.07),
            vec2<f32>(0.09, 0.05), vec2<f32>(0.08, 0.06));
        let path = d * 0.2 * h + fleck_path(d, inst.lifetime_secs * reach[e], age, u, lifts[e] * (0.7 + 0.6 * h2));
        let spin = inst.seed * 6.283 + age * (5.0 + 7.0 * h) * select(-1.0, 1.0, h2 > 0.5);
        return path + rotate2(local * shapes[e] * (0.8 + 0.3 * tier) * (0.8 + 0.4 * h2), spin);
    }
    // Dust: a low cloud from the base, widening and carried along the wave.
    let start = vec2<f32>((h - 0.5) * 0.5, 0.12);
    let r = (0.3 + 0.15 * h2) * (0.6 + 0.9 * sqrt(u)) * (0.8 + 0.3 * tier);
    return start + d * inst.lifetime_secs * age - vec2<f32>(0.0, 0.08 * u) + local * r * vec2<f32>(1.3, 0.7);
}

// The ruin on the ground (44): a scorched patch with mounds of the Era's material heaped on
// the side the wave pushed them (`dir`), embers that die out in 2 s (none on Low; cyan in
// Future), then it fades with the crater.
fn city_ruin(p: vec2<f32>, age: f32, u: f32, seed: f32, e: i32, dir_angle: f32) -> BlastColor {
    let d = attack_dir(dir_angle);
    let q = p - d * 0.18;
    let n = fbm3(q * 3.2 + vec2<f32>(seed * 37.0, seed * 11.0));
    let edge = length(q * vec2<f32>(1.0, 1.15)) + (n - 0.5) * 0.45;
    let stain = 1.0 - smoothstep(0.62, 0.95, edge);
    // Mounds: noise lumps, heaped downwind, lit from the top left.
    let lump = vnoise2(q * 7.0 + vec2<f32>(seed * 19.0, 3.0));
    let heap = smoothstep(0.42, 0.62, lump + 0.25 * dot(p, d)) * (1.0 - smoothstep(0.45, 0.85, edge));
    let lit = clamp(0.6 - dot(p, vec2<f32>(0.5, 0.6)) * 0.6 + (lump - 0.5), 0.3, 1.2);
    let soot = vec3<f32>(0.07, 0.06, 0.055);
    var rgb = mix(soot, city_material(e, lump > 0.55) * 0.55 * lit, heap);
    var add = 0.0;
    var a = max(stain * 0.72, heap * 0.95);
    if globals.detail > 0.5 {
        let glow = smoothstep(0.72, 0.86, fbm3(q * 6.0 + vec2<f32>(seed * 7.0, age * 0.3)))
            * (1.0 - smoothstep(0.3, 2.0, age)) * (1.0 - smoothstep(0.4, 0.8, edge));
        let hot = select(fire_ramp(0.45 + 0.4 * glow), vec3<f32>(0.2, 0.75, 1.0), e == 7);
        rgb = mix(rgb, hot, glow);
        add = glow * 0.9;
        a = max(a, glow);
    }
    let fade = smoothstep(0.0, 0.25, age) * (1.0 - smoothstep(0.7, 1.0, u));
    return BlastColor(rgb, a * fade, add);
}

fn shade_city(in: VertexOutput) -> BlastColor {
    let kind = in.params.z;
    let p = in.local_pos;
    let age = in.radii_age.w;
    let life = in.params.x;
    let seed = in.params.w;
    let e = def_era(in.radii_age.z);
    let u = clamp(age / max(life, 0.001), 0.0, 1.0);
    let fade = smoothstep(0.0, 0.03, age) * (1.0 - smoothstep(0.85, 1.0, u));
    if kind > 43.5 {
        return city_ruin(p, age, u, seed, e, in.radii_age.y);
    }
    if kind > 42.5 {
        var dust = forage_dust(p, age, u, seed);
        let lum = dot(dust.rgb, vec3<f32>(0.33, 0.34, 0.33));
        dust.rgb = city_dust(e) * (0.6 + 0.8 * lum);
        if e == 7 {
            // Future buildings leave almost no dust, only a cyan shimmer.
            return BlastColor(dust.rgb, dust.a * 0.2, 0.8);
        }
        return dust;
    }
    let h = hash11(seed * 53.0);
    // A slab with one corner bitten off.
    let q = abs(p);
    let corner = select(1.0, 1.0 - smoothstep(0.55, 0.75, p.x * sign(h - 0.5) + p.y), h > 0.3);
    var shape = (1.0 - smoothstep(0.75, 1.0, max(q.x, q.y))) * corner;
    if e == 6 {
        // Glass: a sharp triangle.
        shape = (1.0 - smoothstep(0.55, 0.7, p.y + abs(p.x) * 0.9)) * (1.0 - smoothstep(0.8, 1.0, q.y));
    }
    var rgb = city_material(e, h > 0.6) * (0.75 + 0.35 * hash11(seed * 17.0));
    var add = 0.0;
    // Still hot from the blast for its first moments.
    let hot = (1.0 - smoothstep(0.0, 0.35, u)) * 0.5;
    rgb = mix(rgb, fire_ramp(0.6), hot);
    add = hot * 0.6;
    if e == 4 && h > 0.75 {
        // Industrial iron throws sparks.
        rgb = fire_ramp(0.9 - 0.6 * u);
        add = 0.95;
    }
    if e == 6 && h <= 0.6 {
        // Glass catches the light as it tumbles.
        let glint = pow(max(sin(age * 14.0 + seed * 30.0), 0.0), 8.0);
        rgb = mix(rgb, vec3<f32>(1.0), glint);
        add = max(add, glint);
    }
    if e == 7 && h <= 0.6 {
        // Future panels glow out.
        add = 1.0 - u;
    }
    return BlastColor(rgb, shape * fade, add);
}

// ── SAM launch and intercept particles (docs/sam-vfx.md) ──────────────────
// Launch: 45 nozzle flash, 46 backblast smoke (ground pass), 47 launch sparks, around a
// battery of radius R = 2 tiles. Intercept: 48 fireball, 49 falling warhead debris, 50 smoke,
// R = burst radius of the caught bomb. `outer_radius` = bomb·4 + tier − 1 + 0.99·intensity,
// `inner_radius` = angle (flight direction for the flash, outward for the rest),
// `lifetime_secs` = speed in R/s (0 under reduced motion), `expand_dur` = life.

fn sam_tier(code: f32) -> i32 {
    return i32(clamp(floor(code) - 4.0 * floor(code / 4.0 + 0.01), 0.0, 2.0));
}

// Flame colour by battery tier: Atomic orange, Modern white, Future cyan.
fn sam_flame(code: f32) -> vec3<f32> {
    var c = array<vec3<f32>, 3>(
        vec3<f32>(1.0, 0.58, 0.18), vec3<f32>(1.0, 0.94, 0.82), vec3<f32>(0.5, 0.9, 1.0));
    return c[sam_tier(code)];
}

fn sam_offset(local: vec2<f32>, inst: BlastInstance) -> vec2<f32> {
    let d = attack_dir(inst.inner_radius);
    let n = vec2<f32>(-d.y, d.x);
    let age = max(inst.age_secs, 0.0);
    let life = max(inst.expand_dur, 0.001);
    let u = clamp(age / life, 0.0, 1.0);
    let h = hash11(inst.seed * 97.0);
    let speed = inst.lifetime_secs;
    if inst.kind < 45.5 {
        // Nozzle flash: a cone along the flight, its base at the launcher.
        let q = local * vec2<f32>(0.6, 0.32);
        return d * (0.15 + q.x) + n * q.y - vec2<f32>(0.0, 0.12);
    }
    if inst.kind < 46.5 {
        // Backblast: shoved out the back and sides along the ground, braking hard, swelling.
        let along = d * speed * (1.0 - exp(-3.0 * age)) / 3.0 * 2.0;
        let rise = 0.05 + 0.12 * (1.0 - (1.0 - u) * (1.0 - u));
        let r = (0.25 + 0.15 * h) * (0.5 + 1.3 * sqrt(u));
        return along - vec2<f32>(0.0, rise) + local * r * vec2<f32>(1.2, 0.8);
    }
    if inst.kind < 47.5 {
        // Launch sparks: a short ballistic arc, streak aligned with the velocity.
        let lift = 0.1 + 0.2 * hash11(inst.seed * 13.0);
        let path = fleck_path(d, speed, age, u, lift);
        let vel = d * speed * (1.0 - 0.8 * u) - vec2<f32>(0.0, 4.0 * lift * (1.0 - 2.0 * u) / life);
        let a = normalize(vel + vec2<f32>(1e-4, 0.0));
        let q = local * vec2<f32>(0.04 + 0.03 * length(vel), 0.02);
        return path + a * q.x + vec2<f32>(-a.y, a.x) * q.y;
    }
    if inst.kind < 48.5 {
        // Fireball: thrown out of the burst with heavy drag, swelling and rising as it cools.
        let start = d * (0.08 + 0.27 * h);
        let along = d * speed * (1.0 - exp(-4.0 * age));
        let rise = 0.12 * age + 0.22 * age * age;
        let r = (0.22 + 0.14 * hash11(inst.seed * 31.0)) * (0.5 + 1.3 * pow(u, 0.6));
        return start + along - vec2<f32>(0.0, rise) + local * r;
    }
    if inst.kind < 49.5 {
        // Debris: kicked out and up, then gravity takes it down to the ground, streak aligned
        // with its velocity (head at +x).
        let up = 0.35 + 0.4 * hash11(inst.seed * 13.0);
        let g = 1.6;
        let pos = d * (0.1 + speed * age * (1.0 - 0.3 * u)) + vec2<f32>(0.0, -up * age + 0.5 * g * age * age);
        let vel = d * speed * (1.0 - 0.6 * u) + vec2<f32>(0.0, -up + g * age);
        let a = normalize(vel + vec2<f32>(1e-4, 0.0));
        let q = local * vec2<f32>(0.06 + 0.09 * length(vel), 0.03 + 0.015 * h);
        return pos + a * q.x + vec2<f32>(-a.y, a.x) * q.y;
    }
    if inst.kind > 50.5 {
        // Hydrogen vapor ring: a still quad covering the ring's widest reach (1.3R).
        return local * 1.4;
    }
    // Smoke: rises out of the burst, then hangs and drifts with the wind while it swells.
    let ease = 1.0 - (1.0 - u) * (1.0 - u);
    let moving = select(0.0, 1.0, speed > 0.0);
    let start = d * (0.12 + 0.3 * h);
    let drift = (vec2<f32>(speed, 0.0) * age + n * (h - 0.5) * 0.25 * ease) * moving;
    let rise = (0.1 + 0.35 * ease) * moving;
    let r = (0.3 + 0.2 * hash11(inst.seed * 31.0)) * (0.6 + 1.0 * sqrt(u));
    return start + drift - vec2<f32>(0.0, rise) + local * r;
}

fn sam_debris(p: vec2<f32>, age: f32, u: f32, seed: f32) -> BlastColor {
    let fade = smoothstep(0.0, 0.03, age) * (1.0 - smoothstep(0.75, 1.0, u));
    let hx = p.x - 0.55;
    let head = exp(-(hx * hx * 14.0 + p.y * p.y * 10.0));
    let tail = smoothstep(0.7, -0.9, p.x) * smoothstep(-1.0, -0.5, p.x)
        * (1.0 - smoothstep(0.2, 0.8, abs(p.y)));
    let blink = 0.7 + 0.3 * vnoise1(age * 22.0 + seed * 60.0);
    let heat = (1.0 - 0.85 * u) * blink;
    let smoke = BlastColor(vec3<f32>(0.32, 0.3, 0.29), tail * 0.45 * fade, 0.0);
    return over_light(smoke, fire_ramp(0.2 + 0.95 * heat), head * fade);
}

fn sam_nozzle(p: vec2<f32>, u: f32, code: f32) -> BlastColor {
    // Base at -x, opening toward +x: white-hot at the mouth, the tier's flame further out.
    let x = p.x * 0.5 + 0.5;
    let width = 0.18 + 0.75 * x;
    let cone = (1.0 - smoothstep(width * 0.6, width, abs(p.y))) * (1.0 - smoothstep(0.55, 1.0, x));
    let mouth = exp(-(p.x + 0.7) * (p.x + 0.7) * 9.0 - p.y * p.y * 14.0);
    let fade = (1.0 - u) * (1.0 - u * 0.5);
    let rgb = mix(sam_flame(code), vec3<f32>(1.0), clamp(mouth * 1.2, 0.0, 1.0));
    return BlastColor(rgb, clamp(cone * 0.75 + mouth, 0.0, 1.0) * fade, 1.0);
}

fn shade_sam(in: VertexOutput) -> BlastColor {
    let kind = in.params.z;
    let p = in.local_pos;
    let age = in.radii_age.w;
    let life = in.params.x;
    let seed = in.params.w;
    let code = in.radii_age.z;
    let intensity = fract(code) / 0.99;
    let u = clamp(age / max(life, 0.001), 0.0, 1.0);
    if kind < 45.5 { return sam_nozzle(p, u, code); }
    if kind < 46.5 {
        // Backblast: thick white (Atomic) or thin grey (Modern) exhaust smoke.
        let base = attack_smoke(p, age, life, seed, 0.0);
        let tint = select(vec3<f32>(0.62, 0.64, 0.67), vec3<f32>(0.86, 0.87, 0.89), sam_tier(code) == 0);
        let thick = select(0.6, 0.85, sam_tier(code) == 0);
        return BlastColor(tint * (0.75 + 1.4 * base.rgb), base.a * thick, 0.0);
    }
    if kind < 47.5 {
        let core = 1.0 - smoothstep(0.15, 1.0, length(p));
        let a = core * smoothstep(0.0, 0.02, age) * (1.0 - smoothstep(0.6, 1.0, u));
        return BlastColor(mix(sam_flame(code), vec3<f32>(1.0), 0.4 * (1.0 - u)), a, 0.95);
    }
    if kind < 48.5 { return fire_puff(p, age, u, seed, 1.15 + 0.35 * intensity); }
    if kind < 49.5 { return sam_debris(p, age, u, seed); }
    if kind > 50.5 {
        // Vapor ring: white condensation racing out to 1.3R and dissolving unevenly.
        let ease = 1.0 - (1.0 - u) * (1.0 - u) * (1.0 - u);
        let ring_r = (0.3 + 1.0 * ease) / 1.4;
        let width = (0.05 + 0.05 * u) / 1.4;
        let band = 1.0 - smoothstep(0.0, width, abs(length(p) - ring_r));
        let ang = atan2(p.y, p.x);
        let breakup = 0.65 + 0.35 * sin(ang * 7.0 + seed * 40.0) * sin(ang * 3.0 - seed * 17.0);
        let a = band * breakup * smoothstep(0.0, 0.08, u) * pow(1.0 - u, 1.5) * 0.55;
        return BlastColor(vec3<f32>(0.94, 0.96, 1.0), a, 0.0);
    }
    return attack_smoke(p, age, life, seed, 1.0 + 0.3 * intensity);
}

// ── Annexation pillar and Era weapons (docs/annex-vfx.md, docs/attack-themes.md) ─────
// 52 pillar of the closing fire, `lifetime_secs` = size in R. The weapons ride on top of the
// attack fire and never replace a layer of it; the attacker's Era travels in `outer_radius`
// (def_era): 53 shot, `lifetime_secs` = distance in R; 54 its impact; 55 the unit or muzzle
// that fires, `lifetime_secs` = speed in R/s.

fn arms_line(angle: f32) -> vec2<f32> {
    return vec2<f32>(cos(angle), sin(angle) * globals.board_y_scale);
}

fn arms_offset(local: vec2<f32>, inst: BlastInstance) -> vec2<f32> {
    let age = max(inst.age_secs, 0.0);
    let u = clamp(age / max(inst.expand_dur, 0.001), 0.0, 1.0);
    if inst.kind < 52.5 {
        return (local * vec2<f32>(0.78, 1.75) - vec2<f32>(0.0, 1.52)) * inst.lifetime_secs;
    }
    let e = def_era(inst.outer_radius);
    let h = hash11(inst.seed * 97.0);
    if inst.kind < 53.5 {
        let line = arms_line(inst.inner_radius) * inst.lifetime_secs;
        if e == 7 {
            // Laser: the quad spans muzzle to target and its far end sweeps the front.
            let sweep = (u - 0.5) * 0.5 * select(-1.0, 1.0, h > 0.5);
            let end = line + vec2<f32>(-line.y, line.x) * sweep * min(1.0, 1.0 / max(length(line), 0.01));
            let ax = normalize(end + vec2<f32>(1e-4, 0.0));
            return end * 0.5 + ax * local.x * (length(end) * 0.5 + 0.1) + vec2<f32>(-ax.y, ax.x) * local.y * 0.5;
        }
        // Arrows and fire pots lob high, shells arc a little, bullets fly flat.
        var arcs = array<f32, 8>(0.2, 0.3, 0.42, 0.0, 0.2, 0.02, 0.1, 0.0);
        var dims = array<vec2<f32>, 8>(
            vec2<f32>(0.1, 0.1), vec2<f32>(0.3, 0.085), vec2<f32>(0.42, 0.2), vec2<f32>(0.32, 0.04),
            vec2<f32>(0.42, 0.13), vec2<f32>(0.4, 0.075), vec2<f32>(0.38, 0.11), vec2<f32>(0.1, 0.1));
        let arc = arcs[e] * inst.lifetime_secs;
        let pos = line * u - vec2<f32>(0.0, 4.0 * arc * u * (1.0 - u));
        let vel = line - vec2<f32>(0.0, 4.0 * arc * (1.0 - 2.0 * u));
        let ax = normalize(vel + vec2<f32>(1e-4, 0.0));
        let q = local * dims[e];
        return pos + ax * q.x + vec2<f32>(-ax.y, ax.x) * q.y;
    }
    if inst.kind < 54.5 {
        var sizes = array<f32, 8>(0.3, 0.3, 0.72, 0.24, 0.72, 0.62, 0.55, 0.5);
        return local * sizes[e] * (0.85 + 0.3 * h) - vec2<f32>(0.0, 0.08);
    }
    let along = arms_line(inst.inner_radius) * inst.lifetime_secs * age;
    if e == 5 {
        // Tank: its quad turns with the push.
        let ax = normalize(arms_line(inst.inner_radius) + vec2<f32>(1e-4, 0.0));
        let q = local * 0.56;
        return along + ax * q.x + vec2<f32>(-ax.y, ax.x) * q.y;
    }
    if e == 6 {
        // Drone: upright quad (its shadow falls straight down), weaving as it closes in.
        let n = arms_line(inst.inner_radius + 1.5708);
        let weave = sin(age * (4.0 + 2.0 * h) + inst.seed * 40.0) * 0.32;
        return along + n * weave + local * 0.46;
    }
    // Muzzle: opens forward from the barrel, its smoke rolls on and swells.
    let ax = normalize(arms_line(inst.inner_radius) + vec2<f32>(1e-4, 0.0));
    let grow = select(0.26, 0.42, e == 4) * (0.75 + 1.1 * sqrt(u));
    let q = local * grow + vec2<f32>(grow * 0.75, 0.0);
    return along + ax * q.x + vec2<f32>(-ax.y, ax.x) * q.y - vec2<f32>(0.0, 0.3 * u);
}

fn box2(p: vec2<f32>, half: vec2<f32>) -> f32 {
    let q = abs(p) - half;
    return max(q.x, q.y);
}

// The closing fire's signature: a column that shoots up from the innermost tile, white at the
// root, torn into tongues by noise racing upward, then eaten from the foot.
fn annex_pillar(p: vec2<f32>, t: f32, u: f32, seed: f32, heat: f32) -> BlastColor {
    let y = clamp(0.94 - p.y, 0.0, 2.0) * 0.52;
    let rise = 1.0 - exp(-11.0 * t);
    let q = vec2<f32>(p.x * 1.7, y * 2.1);
    let warp = warp2(q * 1.7 + vec2<f32>(seed * 31.0, t * 5.5), vec2<f32>(5.2, 1.3));
    let n = fbm3(q * vec2<f32>(3.1, 2.2) + warp * 1.6 + vec2<f32>(seed * 11.0, t * 8.0));
    // Wide foot, waist, then a crown that opens as it climbs.
    let width = (0.3 + 0.12 * exp(-y * 9.0) + 0.2 * smoothstep(0.45, 0.95, y)) * (1.0 - 0.35 * u);
    let side = abs(p.x + warp.x * 0.42 * y) / max(width, 0.01);
    let top = 1.0 - smoothstep(rise * 0.72, rise, y + (n - 0.5) * 0.42);
    let density = (1.0 - smoothstep(0.1, 1.0, side)) * top * (0.45 + 0.95 * n);
    let thr = 0.13 + 0.62 * u * u + 0.32 * smoothstep(0.35, 1.0, u) * (1.0 - y);
    let body = smoothstep(thr, thr + 0.18, density);
    let temp = clamp((density - thr) * 1.6 + 0.42 * (1.0 - u) - 0.3 * y + 0.1 * (heat - 1.0), 0.0, 1.0);
    let soot = smoothstep(0.55, 0.95, u) * (1.0 - temp);
    let a = body * (1.0 - smoothstep(0.82, 1.0, u)) * (1.0 - smoothstep(0.86, 1.0, abs(p.x)));
    return BlastColor(mix(fire_ramp(temp), vec3<f32>(0.06, 0.045, 0.035), soot), a, 0.8 * (1.0 - soot));
}

fn arms_shot(p: vec2<f32>, age: f32, u: f32, e: i32, seed: f32) -> BlastColor {
    if e == 7 {
        let grow = smoothstep(0.0, 0.18, u);
        let power = grow * (1.0 - smoothstep(0.55, 1.0, u));
        let jit = 0.8 + 0.2 * vnoise1(age * 60.0 + seed * 40.0);
        let y = abs(p.y) * 1.0;
        let core = 1.0 - smoothstep(0.03, 0.09, y);
        let halo = exp(-y * y * 60.0);
        let fringe = exp(-(y - 0.2) * (y - 0.2) * 190.0) * 0.35;
        let mouth = exp(-((p.x + 0.94) * (p.x + 0.94) * 90.0 + p.y * p.y * 26.0));
        let body = smoothstep(-1.0, -0.96, p.x) * step(p.x, grow * 2.0 - 1.0);
        let rgb = mix(mix(vec3<f32>(0.75, 0.12, 0.9), vec3<f32>(0.06, 0.62, 1.0), clamp(halo * 1.6, 0.0, 1.0)),
            vec3<f32>(1.0), max(core, mouth * 0.7));
        return BlastColor(rgb, clamp((core + halo * 0.6 + fringe) * body + mouth, 0.0, 1.0) * power * jit, 0.95);
    }
    let fade = smoothstep(0.0, 0.06, u) * (1.0 - smoothstep(0.94, 1.0, u));
    if e == 1 {
        // Fire arrow: dark shaft, fletching, a small flame trailing off the head.
        let shaft = (1.0 - smoothstep(0.1, 0.24, abs(p.y))) * step(-0.85, p.x) * step(p.x, 0.62);
        let fletch = (1.0 - smoothstep(0.35, 0.6, abs(p.y))) * step(-0.9, p.x) * step(p.x, -0.62);
        let f = vec2<f32>((p.x - 0.52) * 1.9, p.y * 1.15);
        let lick = exp(-dot(f, f) * 3.2) * (0.8 + 0.3 * vnoise1(age * 34.0 + seed * 20.0));
        let trail = exp(-p.y * p.y * 9.0) * smoothstep(-0.5, 0.5, p.x) * step(p.x, 0.6) * 0.45;
        let wood = BlastColor(mix(vec3<f32>(0.07, 0.035, 0.015), vec3<f32>(0.8, 0.76, 0.68), fletch), max(shaft, fletch) * fade, 0.0);
        return over_light(wood, fire_ramp(0.45 + 0.55 * lick), clamp(lick + trail, 0.0, 1.0) * fade);
    }
    if e == 2 {
        // Fire pot: a clay ball burning on the way down.
        let c = vec2<f32>((p.x - 0.52) * 2.1, p.y);
        let r = length(c);
        let ball = 1.0 - smoothstep(0.52, 0.62, r);
        let lit = clamp(0.45 - c.y * 0.9, 0.0, 1.0);
        let n = fbm3(vec2<f32>(p.x * 2.4 + age * 9.0, p.y * 2.6 + seed * 17.0));
        let width = 0.75 * smoothstep(-1.05, 0.5, p.x);
        let tail = (1.0 - smoothstep(width * 0.3, width, abs(p.y))) * step(p.x, 0.75) * smoothstep(0.2, 0.62, n + 0.32 * (p.x + 0.3));
        let clay = BlastColor(mix(vec3<f32>(0.05, 0.022, 0.012), vec3<f32>(0.34, 0.15, 0.07), lit), ball * fade, 0.0);
        return over_light(clay, fire_ramp(0.3 + 0.55 * n + 0.2 * p.x), clamp(tail * (1.0 - ball * 0.75), 0.0, 1.0) * fade);
    }
    if e == 6 {
        // Missile: white body, hot nozzle, thin wake.
        let body = (1.0 - smoothstep(0.24, 0.4, abs(p.y))) * step(0.1, p.x) * (1.0 - smoothstep(0.7, 0.98, p.x + abs(p.y) * 0.6));
        let wake = (1.0 - smoothstep(0.1, 0.42, abs(p.y))) * smoothstep(-1.0, 0.1, p.x) * step(p.x, 0.12);
        let hot = exp(-((p.x - 0.02) * (p.x - 0.02) * 16.0 + p.y * p.y * 9.0));
        let base = BlastColor(mix(vec3<f32>(0.62), vec3<f32>(0.92), body), max(body, wake * 0.5) * fade, 0.0);
        return over_light(base, vec3<f32>(1.0, 0.72, 0.34), hot * fade);
    }
    // Bullet, cannon shell, tank round: a hot tracer; the cannon's carries a dark ball.
    let width = 0.2 + 0.55 * smoothstep(-1.0, 0.7, p.x);
    let streak = (1.0 - smoothstep(width * 0.25, width, abs(p.y))) * smoothstep(-1.0, 0.6, p.x) * (1.0 - smoothstep(0.75, 1.0, p.x));
    let c = vec2<f32>((p.x - 0.6) * 3.2, p.y);
    let ball = select(0.0, 1.0 - smoothstep(0.55, 0.72, length(c)), e == 4);
    let tint = select(vec3<f32>(1.0, 0.82, 0.5), vec3<f32>(1.0, 0.42, 0.1), e == 5);
    let light = streak * select(0.95, 0.6, e == 4) * (1.0 - ball);
    return over_light(BlastColor(vec3<f32>(0.03, 0.028, 0.027), ball * fade, 0.0), mix(tint, vec3<f32>(1.0), smoothstep(0.2, 0.8, p.x) * streak * 0.6), light * fade);
}

fn arms_hit(p: vec2<f32>, t: f32, life: f32, e: i32, seed: f32) -> BlastColor {
    let u = clamp(t / max(life, 0.001), 0.0, 1.0);
    let r = length(p);
    if e == 7 {
        // Laser strike: a white star on glass that cools through cyan.
        let ang = atan2(p.y, p.x);
        let spike = pow(abs(cos(ang * 2.0 + seed * 6.0)), 18.0) * exp(-r * 3.2) * (1.0 - smoothstep(0.0, 0.55, u));
        let core = exp(-r * r * mix(26.0, 60.0, u));
        let ring = (1.0 - smoothstep(0.0, 0.08, abs(r - 0.75 * sqrt(u)))) * (1.0 - u) * 0.7;
        return BlastColor(mix(vec3<f32>(0.08, 0.7, 1.0), vec3<f32>(1.0), core * (1.0 - u)),
            clamp(core + spike + ring, 0.0, 1.0) * (1.0 - smoothstep(0.6, 1.0, u)), 0.95);
    }
    if e == 1 {
        var lick = fire_puff(p + vec2<f32>(0.0, 0.15 + 0.4 * u), t, u, seed, 1.0);
        return lick;
    }
    if e == 3 {
        var puff = attack_smoke(p, t, life, seed, 0.0);
        puff.rgb = vec3<f32>(0.62, 0.6, 0.56) + puff.rgb;
        return over_light(BlastColor(puff.rgb, puff.a * 0.7, 0.0), vec3<f32>(1.0, 0.9, 0.66), exp(-r * r * 22.0) * (1.0 - smoothstep(0.0, 0.12, t)));
    }
    // Pots, shells, tank rounds and missiles: flash and dust ring with a fireball in the middle.
    var base = def_hit(p, t, life, e, 1.0, seed);
    let fu = clamp(t / (life * 0.7), 0.0, 1.0);
    var ball = fire_puff((p + vec2<f32>(0.0, 0.25 * fu)) * select(1.75, 1.3, e == 2), t, fu, seed, 1.5);
    ball.a *= step(fu, 0.99) * select(0.9, 1.0, e == 2);
    return over_light(base, ball.rgb, ball.a);
}

// Tank from above, barrel along +x: treads that roll, hull, turret, one shot at `ARMS_TANK_FIRE`.
const ARMS_TANK_FIRE: f32 = 0.5;

fn arms_tank(p_in: vec2<f32>, t: f32, u: f32, speed: f32, seed: f32) -> BlastColor {
    let since = t - ARMS_TANK_FIRE;
    let kick = step(0.0, since) * exp(-14.0 * max(since, 0.0));
    let p = p_in / 0.8 + vec2<f32>(kick * 0.05, 0.0);
    let track = box2(vec2<f32>(p.x + 0.08, abs(p.y) - 0.42), vec2<f32>(0.7, 0.13));
    let hull = box2(p + vec2<f32>(0.08, 0.0), vec2<f32>(0.62 - 0.1 * smoothstep(0.1, 0.34, abs(p.y)), 0.34));
    let q = p + vec2<f32>(kick * 0.14, 0.0);
    let turret = length(q + vec2<f32>(0.12, 0.0)) - 0.25;
    let barrel = box2(q - vec2<f32>(0.42, 0.0), vec2<f32>(0.42, 0.055));
    let shape = min(min(track, hull), min(turret, barrel));
    let cover = 1.0 - smoothstep(0.03, 0.1, shape);
    let light = clamp(0.62 - p.y * 0.55, 0.0, 1.0);
    var rgb = vec3<f32>(0.02, 0.022, 0.016);
    let tread = step(0.45, fract((p.x - t * speed * 2.2) * 5.0));
    rgb = mix(rgb, mix(vec3<f32>(0.035), vec3<f32>(0.11, 0.105, 0.09), tread), 1.0 - smoothstep(-0.03, 0.0, track));
    rgb = mix(rgb, mix(vec3<f32>(0.07, 0.085, 0.035), vec3<f32>(0.2, 0.23, 0.1), light), 1.0 - smoothstep(-0.03, 0.0, hull));
    let top = min(turret, barrel);
    rgb = mix(rgb, vec3<f32>(0.018, 0.02, 0.014), 1.0 - smoothstep(0.0, 0.05, top));
    rgb = mix(rgb, mix(vec3<f32>(0.11, 0.13, 0.055), vec3<f32>(0.32, 0.36, 0.17), light), 1.0 - smoothstep(-0.03, 0.0, top));
    let fade = smoothstep(0.0, 0.12, u) * (1.0 - smoothstep(0.82, 1.0, u));
    let m = p_in - vec2<f32>(0.82, 0.0);
    let flash = exp(-(m.x * m.x * 26.0 + m.y * m.y * 60.0)) * step(0.0, since) * (1.0 - smoothstep(0.02, 0.13, since));
    return over_light(BlastColor(rgb, cover * fade, 0.0), vec3<f32>(1.0, 0.86, 0.5), flash);
}

// Quadcopter: spinning discs, dark frame, blinking red eye, soft shadow on the ground below.
fn arms_drone(p: vec2<f32>, t: f32, u: f32, angle: f32, seed: f32) -> BlastColor {
    let hover = 0.04 * sin(t * 7.0 + seed * 30.0);
    let q = rotate2((p + vec2<f32>(0.0, 0.3 + hover)) / 0.62, -angle);
    let arm_uv = abs(q);
    let rotor_d = length(arm_uv - vec2<f32>(0.5));
    let disc = 1.0 - smoothstep(0.3, 0.38, rotor_d);
    let rim = 1.0 - smoothstep(0.0, 0.07, abs(rotor_d - 0.33));
    let blade_a = atan2(arm_uv.y - 0.5, arm_uv.x - 0.5) + t * 47.0;
    let blade = pow(abs(cos(blade_a)), 10.0) * disc;
    let arm = (1.0 - smoothstep(0.05, 0.1, abs(arm_uv.x - arm_uv.y))) * step(max(arm_uv.x, arm_uv.y), 0.52);
    let body = 1.0 - smoothstep(-0.02, 0.05, box2(q, vec2<f32>(0.24, 0.15)));
    let frame = max(body, arm);
    let sh = vec2<f32>(p.x - 0.06, (p.y - 0.62) * 1.7);
    let shadow = (1.0 - smoothstep(0.1, 0.42, length(sh))) * 0.4;
    var c = BlastColor(vec3<f32>(0.0), shadow, 0.0);
    let spin = clamp(disc * 0.2 + rim * 0.4 + blade * 0.5, 0.0, 1.0);
    c = BlastColor(mix(c.rgb, vec3<f32>(0.75, 0.82, 0.88), clamp(spin / max(max(spin, shadow), 0.001), 0.0, 1.0)), max(spin, shadow), 0.0);
    c = BlastColor(mix(c.rgb, mix(vec3<f32>(0.02, 0.024, 0.03), vec3<f32>(0.12, 0.14, 0.17), body), frame), max(c.a, frame), 0.0);
    let eye = exp(-dot(q - vec2<f32>(0.2, 0.0), q - vec2<f32>(0.2, 0.0)) * 60.0) * step(0.35, fract(t * 3.2 + seed));
    let lit = over_light(c, vec3<f32>(1.0, 0.1, 0.05), clamp(eye * 1.4, 0.0, 1.0));
    return BlastColor(lit.rgb, lit.a * smoothstep(0.0, 0.12, u) * (1.0 - smoothstep(0.85, 1.0, u)), lit.add);
}

// Musket or cannon mouth: a flash with side vents, then white powder smoke.
fn arms_muzzle(p: vec2<f32>, t: f32, life: f32, seed: f32) -> BlastColor {
    var smoke = attack_smoke(p, t, life, seed, 0.0);
    smoke.rgb = vec3<f32>(0.4, 0.385, 0.36) + smoke.rgb * 1.9;
    let x = p.x * 0.5 + 0.5;
    let cone = (1.0 - smoothstep(0.1 + 0.3 * x, 0.16 + 0.5 * x, abs(p.y))) * (1.0 - smoothstep(0.35, 0.95, x));
    let mouth = exp(-((p.x + 0.75) * (p.x + 0.75) * 12.0 + p.y * p.y * 10.0));
    let flash = clamp(cone + mouth, 0.0, 1.0) * (1.0 - smoothstep(0.03, 0.12, t));
    return over_light(BlastColor(smoke.rgb, smoke.a * 0.9, 0.0), mix(vec3<f32>(1.0, 0.6, 0.16), vec3<f32>(1.0, 0.97, 0.85), mouth), flash);
}

fn shade_arms(in: VertexOutput) -> BlastColor {
    let kind = in.params.z;
    let p = in.local_pos;
    let age = in.radii_age.w;
    let life = in.params.x;
    let seed = in.params.w;
    let u = clamp(age / max(life, 0.001), 0.0, 1.0);
    if kind < 52.5 { return annex_pillar(p, age, u, seed, in.radii_age.z); }
    let e = def_era(in.radii_age.z);
    if kind < 53.5 { return arms_shot(p, age, u, e, seed); }
    if kind < 54.5 { return arms_hit(p, age, life, e, seed); }
    if e == 5 { return arms_tank(p, age, u, 0.6, seed); }
    if e == 6 { return arms_drone(p, age, u, in.radii_age.y, seed); }
    return arms_muzzle(p, age, life, seed);
}

// ── Warship launch (docs/warship-launch-vfx.md) ─────────────────────────────

fn launch_offset(local: vec2<f32>, inst: BlastInstance) -> vec2<f32> {
    if inst.kind < 56.5 {
        return local * vec2<f32>(1.0, 0.62);
    }
    if inst.kind < 57.5 {
        return local * 0.62 - vec2<f32>(0.0, 0.36);
    }
    // Drop: thrown off the hull's sides, streak quad along its own flight.
    let life = max(inst.expand_dur, 0.001);
    let u = clamp(inst.age_secs / life, 0.0, 1.0);
    let h = hash11(inst.seed * 97.0);
    let d = vec2<f32>(cos(inst.inner_radius), sin(inst.inner_radius) * 0.45);
    let lift = (0.34 + 0.5 * h) * inst.outer_radius;
    let pos = d * (0.16 + inst.lifetime_secs * u) - vec2<f32>(0.0, 4.0 * lift * u * (1.0 - u));
    let vel = d * inst.lifetime_secs - vec2<f32>(0.0, 4.0 * lift * (1.0 - 2.0 * u));
    let ax = normalize(vel + vec2<f32>(1e-4, 0.0));
    let q = local * vec2<f32>(0.035 + 0.035 * length(vel), 0.03 + 0.022 * h) * (1.0 - 0.45 * u);
    return pos + ax * q.x + vec2<f32>(-ax.y, ax.x) * q.y;
}

// Foam on the water: two broken ripples running out over a patch that thins into lace.
fn launch_foam(p: vec2<f32>, t: f32, u: f32, seed: f32) -> BlastColor {
    let r = length(p);
    let q = p * 5.0 + vec2<f32>(seed * 31.0, seed * 17.0);
    let n = fbm3(q + vec2<f32>(t * 0.5, -t * 0.3));
    let grain = vnoise2(q * 2.6 - vec2<f32>(t * 0.6, 0.0));
    let wob = (n - 0.5) * 0.12;
    let r1 = 0.94 * (1.0 - exp(-3.0 * t));
    let r2 = 0.74 * (1.0 - exp(-3.0 * max(t - 0.16, 0.0)));
    let w = 0.035 + 0.05 * u;
    let ripple1 = (1.0 - smoothstep(0.0, w, abs(r + wob - r1))) * smoothstep(0.02, 0.1, t);
    let ripple2 = (1.0 - smoothstep(0.0, w, abs(r + wob - r2))) * smoothstep(0.18, 0.28, t) * 0.7;
    let ripples = max(ripple1, ripple2) * (0.35 + 0.9 * grain) * (1.0 - u) * (1.0 - u);
    let reach = 0.16 + 0.46 * (1.0 - exp(-5.5 * t));
    let holes = smoothstep(0.15 + 0.5 * u, 0.42 + 0.5 * u, n * 0.65 + grain * 0.45);
    let patchy = (1.0 - smoothstep(reach * 0.62, reach, r + wob * 1.5)) * holes * (1.0 - smoothstep(0.55, 1.0, u));
    let a = clamp(max(ripples, patchy * 0.92), 0.0, 1.0) * (1.0 - smoothstep(0.9, 1.0, r));
    let rgb = mix(vec3<f32>(0.5, 0.74, 0.86), vec3<f32>(0.95, 0.99, 1.0), clamp(0.25 + grain * 0.9, 0.0, 1.0));
    return BlastColor(rgb, a, 0.0);
}

// Water thrown up around the hull. The back half draws under the ship and the lower front half
// over it, so the hull rises out of the crown.
fn launch_splash(p: vec2<f32>, u: f32, seed: f32, height: f32, front: bool) -> BlastColor {
    let open = 1.0 - (1.0 - u) * (1.0 - u);
    // The crown leans out as it climbs, like water pushed aside by a hull.
    let rx = (0.3 + 0.4 * open) * (0.86 + 0.42 * clamp(0.58 - p.y, 0.0, 1.0));
    let s = p.x / rx;
    if abs(s) >= 1.0 { return BlastColor(vec3<f32>(0.0), 0.0, 0.0); }
    let bulge = sqrt(1.0 - s * s);
    let base = 0.58 + select(-0.2, 0.17, front) * bulge * open;
    let key = seed * 41.0 + select(0.0, 19.0, front);
    // Separate jets, not a wall: broad lobes carrying thin spikes.
    let lobes = vnoise1(s * 3.4 + key);
    let spikes = vnoise1(s * 11.0 + key * 1.7);
    let jump = 4.0 * u * (1.0 - u) * height;
    let top = jump * (0.3 + 0.85 * lobes + 0.45 * spikes * spikes) * select(1.0, 0.5, front) 
        * (0.6 + 0.5 * abs(s)) * smoothstep(0.0, 0.7, bulge);
    let y = base - p.y;
    let v = y / max(top, 0.02);
    let n = fbm3(vec2<f32>(p.x * 7.0 + key, p.y * 4.5 + u * 5.0));
    // Torn from the top down as it falls back.
    let tear = smoothstep(0.1 + 0.55 * u, 0.36 + 0.55 * u, n + 0.42 * (1.0 - v));
    let body = smoothstep(-0.05, 0.04, y) * (1.0 - smoothstep(0.72, 1.0, v)) * tear;
    let crest = smoothstep(0.35, 0.9, v) + 0.5 * n;
    let rgb = mix(vec3<f32>(0.46, 0.72, 0.86), vec3<f32>(0.97, 1.0, 1.0), clamp(crest, 0.0, 1.0));
    let a = body * mix(0.62, 0.95, clamp(crest, 0.0, 1.0)) * (1.0 - smoothstep(0.75, 1.0, u)) * smoothstep(0.0, 0.2, bulge);
    return BlastColor(rgb, a, 0.0);
}

fn shade_launch(in: VertexOutput) -> BlastColor {
    let kind = in.params.z;
    let p = in.local_pos;
    let age = in.radii_age.w;
    let u = clamp(age / max(in.params.x, 0.001), 0.0, 1.0);
    let seed = in.params.w;
    if kind < 56.5 { return launch_foam(p, age, u, seed); }
    if kind < 57.5 { return launch_splash(p, u, seed, in.radii_age.z, in.radii_age.y > 0.5); }
    let r = length(p);
    let rgb = mix(vec3<f32>(1.0), vec3<f32>(0.6, 0.83, 0.93), smoothstep(0.2, 0.9, r));
    return BlastColor(rgb, (1.0 - smoothstep(0.55, 1.0, r)) * (1.0 - smoothstep(0.8, 1.0, u)), 0.0);
}

fn shade_out(in: VertexOutput) -> BlastColor {
    if in.params.z > 15.5 {
        var c = shade_attack(in);
        c.a *= in.params.y;
        return c;
    }
    // The burst kinds built from the nuke core's pieces (docs/nuke-vfx.md § Núcleo).
    let kind = in.params.z;
    if abs(kind - 1.0) < 0.5 {
        return shade_nuke_air(in.local_pos, in.radii_age.x, in.radii_age.y, in.radii_age.z,
            in.radii_age.w, in.params.x, in.params.y, in.params.w);
    }
    if abs(kind - 3.0) < 0.5 {
        return shade_building_pop(in.local_pos, in.radii_age.x, in.radii_age.z, in.params.x,
            in.radii_age.w, in.params.y, in.params.w);
    }
    if abs(kind - 6.0) < 0.5 {
        return shade_nuke_launch(in.local_pos, in.radii_age.w, in.params.y, in.params.w);
    }
    if abs(kind - 7.0) < 0.5 {
        return shade_mirv_split(in.local_pos, in.radii_age.w, in.params.y, in.params.w);
    }
    if abs(kind - 9.0) < 0.5 {
        return shade_thermal_glint(in.local_pos, in.radii_age.w, in.params.y, in.params.x, in.params.w);
    }
    let c = shade_blast(in);
    return BlastColor(c.rgb, c.a, 0.0);
}

fn shade_blast(in: VertexOutput) -> vec4<f32> {
    let bound_r = in.radii_age.x;
    let inner_r = in.radii_age.y;
    let outer_r = in.radii_age.z;
    let age = in.radii_age.w;
    let expand_dur = in.params.x;
    let lifetime = in.params.y;
    let kind = in.params.z;
    let seed = in.params.w;

    if kind > 10.5 {
        let deploy = shade_deploy(in);
        return vec4<f32>(deploy.rgb, deploy.a * in.params.y);
    }
    if kind < 0.5 {
        return shade_ground_scorch(in.local_pos, bound_r, inner_r, age, expand_dur, lifetime, seed);
    } else if kind < 2.5 {
        return shade_sam_airburst(in.local_pos, bound_r, age, lifetime, seed, expand_dur);
    } else if kind < 4.5 {
        return shade_nuke_telegraph(in.local_pos, bound_r, inner_r, outer_r, age, expand_dur, lifetime, seed);
    } else if kind < 5.5 {
        return shade_nuke_reticle(in.local_pos, bound_r, inner_r, outer_r, expand_dur, lifetime, seed);
    }
    if kind > 9.5 {
        return shade_entity_death(in.local_pos, bound_r, inner_r, expand_dur, age, lifetime, seed);
    }
    // Compact diamond with a dark keyline when full-size warning zones saturate the viewport.
    let d = abs(in.local_pos.x) + abs(in.local_pos.y);
    let edge = 1.0 - smoothstep(0.68,0.85,d);
    let rim = 1.0 - smoothstep(0.08,0.20,abs(d-0.48));
    let core = 1.0 - smoothstep(0.12,0.28,d);
    let color = select(select(vec3<f32>(0.12,0.94,0.46),vec3<f32>(1.0,0.78,0.13),expand_dur>0.5),vec3<f32>(1.0,0.25,0.17),expand_dur>1.5);
    return vec4<f32>(mix(vec3<f32>(0.035),color,max(rim,core)),edge*0.92);

}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = shade_out(in);
    let a = clamp(c.a, 0.0, 1.0);
    return vec4<f32>(clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * a, a * (1.0 - c.add));
}

// WebGL canvas is a plain UNORM surface (no hardware linear->sRGB encode), so
// encode here to match the native sRGB swapchain. Alpha stays linear.
@fragment
fn fs_main_srgb(in: VertexOutput) -> @location(0) vec4<f32> {
    let c = shade_out(in);
    let clamped = clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let a = clamp(c.a, 0.0, 1.0);
    return vec4<f32>(pow(clamped, vec3<f32>(1.0 / 2.2)) * a, a * (1.0 - c.add));
}
