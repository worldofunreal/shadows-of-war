//! Parse + validate the WGSL sources without a GPU, so shader edits fail in
//! `cargo test` instead of at pipeline creation on device.

use sow_render::shader_params::prepare_shader;

/// Blade assigns group/binding implicitly in declaration order at pipeline
/// creation; naga's validator wants them explicit, so mirror that order here.
fn with_bindings(source: &str) -> String {
    let mut out = String::new();
    let mut binding = 0u32;
    for line in source.lines() {
        let t = line.trim_start();
        let is_resource = t.starts_with("var<uniform>")
            || (t.starts_with("var ") && (t.contains(": texture") || t.contains(": sampler")));
        if is_resource {
            out.push_str(&format!("@group(0) @binding({binding}) {line}\n"));
            binding += 1;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The vertex instance struct gets its @location slots from blade's Vertex
/// derive (field order); mirror them for the validator.
fn with_vertex_locations(source: &str) -> String {
    let mut out = String::new();
    let mut in_instance = false;
    let mut location = 0u32;
    for line in source.lines() {
        let t = line.trim_start();
        if t.starts_with("struct TextInstance {")
            || t.starts_with("struct TrailSegment {")
            || t.starts_with("struct MoverInstance {")
        {
            in_instance = true;
            location = 0;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if in_instance {
            if t.starts_with('}') {
                in_instance = false;
                out.push_str(line);
                out.push('\n');
                continue;
            }
            if t.contains(':') && t.ends_with(',') {
                out.push_str(&format!("    @location({location}) {t}\n"));
                location += 1;
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn validate(source: &str) {
    let module = naga::front::wgsl::parse_str(source).expect("WGSL parse failed");
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .expect("WGSL validation failed");
}

#[test]
fn text_glow_shader_validates() {
    let template = include_str!("../src/shaders/text_glow.wgsl").replace(
        "__BUILDING_MARKER_LOD_FUNCTIONS__",
        &sow_render::text::BuildingMarkerShape::lod_shader_functions(),
    );
    validate(&with_bindings(&with_vertex_locations(&prepare_shader(
        "TEXT_",
        &template,
    ))));
}

#[test]
fn map_shader_validates() {
    validate(&with_bindings(&prepare_shader(
        "MAP_",
        include_str!("../src/shaders/map.wgsl"),
    )));
}

#[test]
fn mover_trails_shader_validates() {
    validate(&with_bindings(&with_vertex_locations(&prepare_shader(
        "MOVER_",
        include_str!("../src/shaders/mover_trails.wgsl"),
    ))));
}

#[test]
fn mover_sprites_shader_validates() {
    validate(&with_bindings(&with_vertex_locations(&prepare_shader(
        "MOVER_",
        include_str!("../src/shaders/mover_sprites.wgsl"),
    ))));
}

/// Blade's GLES backend panics at pipeline creation when a WGSL resource name
/// has no matching ShaderData field, so keep both lists in lockstep.
#[test]
fn text_binding_names_match_shader_data() {
    let source = with_vertex_locations(&prepare_shader(
        "TEXT_",
        include_str!("../src/shaders/text_glow.wgsl"),
    ));
    let mut names = Vec::new();
    for line in source.lines() {
        let t = line.trim_start();
        let rest = t
            .strip_prefix("var<uniform> ")
            .or_else(|| t.strip_prefix("var "));
        if let Some(rest) = rest {
            if t.starts_with("var<uniform>") || rest.contains(": texture") || rest.contains(": sampler") {
                names.push(rest.split(':').next().unwrap().trim().to_string());
            }
        }
    }
    let layout = <sow_render::text::TextShaderData as blade_graphics::ShaderData>::layout();
    let bound: Vec<String> = layout.bindings.iter().map(|&(n, _)| n.to_string()).collect();
    assert_eq!(names, bound);
}

#[test]
fn text_globals_layout_matches_wgsl() {
    // vec2 + vec2 + vec4 + vec2 + vec2, then array<vec4, 512> at offset 48.
    assert_eq!(
        std::mem::size_of::<sow_render::text::TextGlobals>(),
        48 + 512 * 16
    );
}
