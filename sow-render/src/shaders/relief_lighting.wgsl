// The mesh and ground overlays share the live controls over baked slope,
// ambient occlusion and cast-shadow coverage.
fn relief_lighting_factors(texel: vec3<f32>) -> vec3<f32> {
    return vec3<f32>((texel.x * 255.0 - 128.0) / 127.0, texel.yz);
}

fn relief_lighting(factors: vec3<f32>) -> f32 {
    let highlight = min(max(factors.x, 0.0) * globals.shader_params[__RELIEF_LIGHT_HIGHLIGHTS__].x, 0.48);
    let shade = min(max(-factors.x, 0.0) * globals.shader_params[__RELIEF_LIGHT_SHADED_SLOPES__].x, 0.30);
    let light = globals.shader_params[__RELIEF_LIGHT_AMBIENT__].x + highlight - shade
        - factors.y * globals.shader_params[__RELIEF_LIGHT_OCCLUSION__].x
        - factors.z * globals.shader_params[__RELIEF_LIGHT_CAST_SHADOWS__].x;
    return mix(1.0, light, globals.shader_params[__RELIEF_LIGHT_AMOUNT__].x);
}

fn relief_detail_weight(world_per_pixel: f32) -> f32 {
    let amount = globals.shader_params[__RELIEF_LIGHT_AMOUNT__].x * globals.shader_params[__RELIEF_LIGHT_DETAIL__].x;
    if amount <= 0.0 {
        return 0.0;
    }
    return amount * (1.0 - smoothstep(0.8, 3.0, world_per_pixel));
}

fn relief_detail_delta(gradient: vec2<f32>, weight: f32) -> f32 {
    let n = normalize(vec3<f32>(-(gradient * 4.0 - 2.0) * 2.6, 1.0));
    let sun = vec3<f32>(-0.612, -0.612, 0.5);
    let slope = dot(n, sun) / sun.z - 1.0;
    return clamp(slope * 0.4, -0.22, 0.30) * weight;
}

fn relief_surface_gain(light: f32, amount: f32) -> f32 {
    return clamp(mix(1.0, light, amount), 0.55, 1.65);
}
