pub(crate) mod avatars;
pub mod interact;
pub(crate) mod motion;
pub mod world;

mod frame;
pub(crate) use frame::SkinPreview;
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

pub(crate) const TROOP_TRANSFER_TEXT_DELAY: f32 = 0.08;
pub(crate) const TROOP_TRANSFER_GLYPH_DELAY: f32 = 0.035;
pub(crate) const TROOP_GAIN_FLARE_RGB: [f32; 3] = [0.03, 0.90, 0.62];
pub(crate) const TROOP_LOSS_FLARE_RGB: [f32; 3] = [1.0, 0.09, 0.14];
pub(crate) const HOSTILE_SURGE_FLARE_RGB: [f32; 3] = [1.0, 0.45, 0.04];

#[inline]
pub(crate) fn troop_transfer_duration(glyph_count: usize) -> f32 {
    TROOP_TRANSFER_TEXT_DELAY
        + TROOP_TRANSFER_GLYPH_DELAY * glyph_count.saturating_sub(1) as f32
        + 0.5
}

/// Staggered squash/hop bounce + continuous CSS-gradient flare for troop count deltas.
pub(crate) fn apply_troop_transfer_glyph(
    glyph: &mut gpu::TextInstanceGpu,
    index: usize,
    age: f32,
    font_size: f32,
    base_color: [f32; 4],
    flare_rgb: [f32; 3],
) {
    let glyph_age = age - TROOP_TRANSFER_TEXT_DELAY - index as f32 * TROOP_TRANSFER_GLYPH_DELAY;
    let (scale, offset) = motion::troop_transfer_motion(glyph_age);
    let flare = if !(0.0..0.48).contains(&glyph_age) {
        0.0
    } else {
        let up = motion::smoothstep(glyph_age / 0.09);
        let down = 1.0 - motion::smoothstep((glyph_age - 0.08) / 0.40);
        up * down
    };
    if flare > 0.005 {
        for (channel, target) in flare_rgb.into_iter().enumerate() {
            glyph.color[channel] = base_color[channel] * (1.0 - flare) + target * flare;
        }
        glyph.kind = 0.52 + 0.08 * flare;
    }
    for (axis, scale) in scale.into_iter().enumerate() {
        glyph.screen_pos[axis] += glyph.size[axis] * (1.0 - scale) * 0.5;
        glyph.size[axis] *= scale;
    }
    glyph.screen_pos[1] += offset * font_size;
}
