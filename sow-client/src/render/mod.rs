pub(crate) mod avatars;
pub mod interact;
pub(crate) mod motion;
pub mod world;

mod frame;
mod surface;
pub(crate) mod text_atlases;
pub use sow_render as gpu;

pub(crate) fn dev_text_style(
    dev: &crate::theme::dev_config::DevConfig,
    sf: f32,
    outline_color: [f32; 4],
) -> gpu::TextPaintStyle {
    gpu::TextPaintStyle {
        face_dilate: dev.font_face_dilate * sf,
        outline: gpu::OutlineStyle {
            color: outline_color,
            thickness: dev.font_outline_thickness * sf,
            shadow_y: dev.font_shadow_y * sf,
            reference_diameter: gpu::OutlineStyle::EMOJI_REFERENCE_DIAMETER * sf,
        },
        underlay_softness: dev.font_underlay_softness * sf,
    }
}

pub(crate) fn dev_feedback_text_style(
    dev: &crate::theme::dev_config::DevConfig,
    sf: f32,
    outline_color: [f32; 4],
) -> gpu::TextPaintStyle {
    let mut style = dev_text_style(dev, sf, outline_color);
    style.outline.thickness *= dev.feedback_outline_boost.max(0.0);
    style.outline.shadow_y *= dev.feedback_shadow_boost.max(0.0);
    style
}

pub(crate) fn dev_emoji_outline(
    dev: &crate::theme::dev_config::DevConfig,
    sf: f32,
    color: [f32; 4],
) -> gpu::OutlineStyle {
    gpu::OutlineStyle {
        color,
        thickness: dev.font_outline_thickness * sf,
        shadow_y: dev.font_shadow_y * sf,
        reference_diameter: gpu::OutlineStyle::EMOJI_REFERENCE_DIAMETER * sf,
    }
}

pub(crate) fn dev_feedback_emoji_outline(
    dev: &crate::theme::dev_config::DevConfig,
    sf: f32,
    color: [f32; 4],
) -> gpu::OutlineStyle {
    let mut outline = dev_emoji_outline(dev, sf, color);
    outline.thickness *= dev.feedback_outline_boost.max(0.0);
    outline.shadow_y *= dev.feedback_shadow_boost.max(0.0);
    outline
}
