use crate::app::{
    CascadeCallout, CascadeCalloutKind, CascadeIcon, DeathNameplateAnimation, InputState, SimState,
    TRADE_POPUP_DURATION, TransportTargetMarker, UiState, WORLD_IMPACT_DURATION, WorldFeedback,
    WorldImpact,
};
use crate::death_nameplate::{
    DeathTier, DeathVerdict, GOLD_REWARD_DURATION, charge_afterglow, death_animation,
    gold_reward_elapsed, pre_motion,
};
use crate::render::avatars::AvatarSlots;
use crate::render::gpu::TextRenderer;
use crate::render::motion::{
    cascade_callout_motion, death_row_motion, streak_fire_power, trade_popup_motion,
};
use crate::render::world::overlays::world_to_screen;
use crate::render::{dev_feedback_emoji_outline, dev_feedback_text_style, dev_text_style};
use crate::theme::dev_config::DevConfig;
use crate::ui::settings::GraphicsQuality;
use sow_core::protocol::{AttackSnapshot, SimSnapshot};
use sow_render::FontAtlas;
use sow_render::text::{AVATAR_GOLD_SLOT, NameplateStatusSprite, OrderPingStyle, TextGradient};
use web_time::Instant;

mod upgrades;
pub(crate) use upgrades::{UpgradeBurst, UpgradeFeedback};

const CLICK_MARKER_DURATION: f32 = 0.24;
const TROOP_ORDER_MARKER_DURATION: f32 = 0.56;
const NAVAL_ORDER_MARKER_DURATION: f32 = 0.62;
const WARSHIP_MOVE_MARKER_DURATION: f32 = 0.56;
const TRANSPORT_TARGET_FADE_IN_SECS: f32 = 0.2;
const TRANSPORT_TARGET_FADE_OUT_SECS: f32 = 0.3;
const TRANSPORT_TARGET_ROTATIONS_PER_SEC: f32 = 1.0;
const TRANSPORT_TARGET_ETA_FONT_SIZE: f32 = 16.0;
/// Extra SDF face dilation over the label style so the ETA digits read bold.
const TRANSPORT_TARGET_ETA_BOLD_DILATE: f32 = 0.6;
const ATTACK_BADGE_FONT_SIZE: f32 = 13.0;
const ATTACK_BADGE_UPDATE_SECS: f32 = 0.09;
/// Attacker avatar diameter as a multiple of the troop icon, so the owner reads at a glance.
const ATTACK_BADGE_AVATAR_SCALE: f32 = 1.6;
/// Troop-gain pops start at most this often; gains that arrive sooner join the next pop.
const TROOP_GAIN_POP_SPACING_SECS: f32 = 1.0;
const OUTGOING_ATTACK_TEXT_COLOR: [f32; 4] = [1.0; 4];
const INCOMING_ATTACK_TEXT_COLOR: [f32; 4] = [1.0, 0.09, 0.09, 1.0];
/// Size of the death dove relative to the name beside it. It is drawn past its layout slot, away
/// from the avatar, so the row keeps its width.
const DEATH_DOVE_SCALE: f32 = 1.5;
/// Reading size of a dying plate's avatar (PRE), in logical pixels; the dove row's avatar is 40.
const DEATH_PRE_HERO_AVATAR: f32 = 84.0;
const DEATH_PRE_TRIBE_AVATAR: f32 = 52.0;
/// Deaths the viewer took no part in stay smaller.
const DEATH_PRE_WITNESS_SCALE: f32 = 0.72;
/// How far the plate rises during the PRE: to where the dove row then opens.
const DEATH_PRE_LIFT: f32 = 34.0;
const MAX_FEEDBACK_ROWS: usize = 8;
const MAX_LAYOUT_BOXES: usize = 64;
const GOLD_COLOR: [f32; 4] = [1.0, 0.42, 0.02, 1.0];
const LOSS_COLOR: [f32; 4] = [0.98, 0.08, 0.08, 1.0];

fn attack_badge_instance_requirement(prepared: &sow_render::text::PreparedText) -> usize {
    prepared.instance_count().saturating_add(3)
}

pub(super) fn transport_eta_baseline_offset_unit(font_atlas: &FontAtlas, eta_text: &str) -> f32 {
    let base = font_atlas.atlas.common.base as f32;
    let (min_y, max_y) = eta_text
        .chars()
        .filter_map(|ch| font_atlas.char_map.get(&ch))
        .fold(
            (f32::INFINITY, f32::NEG_INFINITY),
            |(min_y, max_y), glyph| {
                (
                    min_y.min(glyph.yoffset as f32),
                    max_y.max(glyph.yoffset as f32 + glyph.height as f32),
                )
            },
        );

    if min_y.is_finite() && max_y.is_finite() {
        (base - (min_y + max_y) * 0.5) / 48.0
    } else {
        0.0
    }
}

pub(super) fn transport_eta_baseline_y(
    font_atlas: &FontAtlas,
    eta_text: &str,
    center_y: f32,
    font_size: f32,
) -> f32 {
    center_y + transport_eta_baseline_offset_unit(font_atlas, eta_text) * font_size
}

pub(crate) fn render(
    text: &mut TextRenderer,
    snapshot: &SimSnapshot,
    sim: &SimState,
    ui: &mut UiState,
    input: &InputState,
    dev: &DevConfig,
    avatars: &AvatarSlots,
    sf: f32,
    now: Instant,
    linear_alpha: f32,
) {
    let mut layout = FeedbackLayout::new(input, sf.max(0.01), ui.app.settings_state.reduced_motion);
    layout.fine_fire = ui.app.settings_state.graphics_quality != GraphicsQuality::Low;
    text.set_feedback_pass(true);
    if dev.vfx_world_buildings {
        ui.upgrade_feedback
            .render_toasts(text, input, dev, &layout, now);
    }
    render_click_markers(text, ui, input, dev, sf, now);
    render_transport_targets(text, snapshot, sim, ui, input, dev, sf, now);
    render_world_feedback(text, ui, input, dev, avatars, &mut layout, now);
    render_attack_badges(
        text,
        snapshot,
        sim,
        ui,
        input,
        dev,
        avatars,
        &mut layout,
        sf,
        now,
    );
    if dev.vfx_world_buildings {
        upgrades::render(
            text,
            snapshot,
            sim,
            ui,
            input,
            dev,
            &mut layout,
            now,
            linear_alpha,
        );
    } else {
        ui.upgrade_feedback.clear();
    }
    text.set_feedback_pass(false);
}

fn compact_feedback(input: &InputState, sf: f32) -> bool {
    input.screen_w / sf < 760.0 || input.screen_h / sf < 480.0
}

struct FeedbackLayout {
    screen: [f32; 2],
    sf: f32,
    reduced_motion: bool,
    rows: [[f32; 4]; MAX_LAYOUT_BOXES],
    row_count: usize,
    badge_count: usize,
    row_limit: usize,
    effects_left: usize,
    /// Second noise octave and spark layer in streak fire.
    fine_fire: bool,
}

impl FeedbackLayout {
    fn new(input: &InputState, sf: f32, reduced_motion: bool) -> Self {
        let compact = compact_feedback(input, sf);
        Self {
            screen: [input.screen_w, input.screen_h],
            sf,
            reduced_motion,
            rows: [[0.0; 4]; MAX_LAYOUT_BOXES],
            row_count: 0,
            badge_count: 0,
            row_limit: if compact { 4 } else { MAX_FEEDBACK_ROWS },
            effects_left: if reduced_motion {
                0
            } else if compact {
                6
            } else {
                12
            },
            fine_fire: true,
        }
    }

    #[inline]
    pub(super) fn has_badge_room(&self) -> bool {
        self.badge_count < self.row_limit && self.row_count < MAX_LAYOUT_BOXES
    }

    fn near_screen(&self, [x, y]: [f32; 2]) -> bool {
        let margin = 72.0 * self.sf;
        x >= -margin && x <= self.screen[0] + margin && y >= -margin && y <= self.screen[1] + margin
    }

    // Shift the whole death, bounty and streak stack together near the viewport edges.
    fn combat_stack_y(&self, y: f32) -> f32 {
        let half_height = self.screen[1] * 0.5;
        let top = (78.0 * self.sf).min(half_height);
        let bottom = (86.0 * self.sf).min(half_height);
        y.clamp(top, self.screen[1] - bottom)
    }

    fn overlaps(&self, [left, top, right, bottom]: [f32; 4]) -> bool {
        self.rows[..self.row_count]
            .iter()
            .any(|row| left < row[2] && top < row[3] && right > row[0] && bottom > row[1])
    }

    fn clamp_to_screen(&self, center: [f32; 2], size: [f32; 2]) -> Option<[f32; 2]> {
        let [w, h] = size;
        let edge = 6.0 * self.sf;
        let [hw, hh] = [w * 0.5 + edge, h * 0.5 + edge];
        if hw * 2.0 > self.screen[0]
            || hh * 2.0 > self.screen[1]
            || center[0] < -hw
            || center[0] > self.screen[0] + hw
            || center[1] < -hh
            || center[1] > self.screen[1] + hh
        {
            return None;
        }
        Some([
            center[0].clamp(hw, self.screen[0] - hw),
            center[1].clamp(hh, self.screen[1] - hh),
        ])
    }

    fn place(&mut self, center: [f32; 2], size: [f32; 2]) -> Option<[f32; 2]> {
        if !self.has_badge_room() {
            return None;
        }
        let [x, y] = self.clamp_to_screen(center, size)?;
        let [w, h] = size;
        let [hw, hh] = [w * 0.5 + 2.5 * self.sf, h * 0.5 + 2.5 * self.sf];
        let bounds = [x - hw, y - hh, x + hw, y + hh];
        if self.overlaps(bounds) {
            return None;
        }
        self.rows[self.row_count] = bounds;
        self.row_count += 1;
        self.badge_count += 1;
        Some([x, y])
    }

    pub(super) fn place_progress_bar(
        &mut self,
        center: [f32; 2],
        size: [f32; 2],
    ) -> Option<[f32; 2]> {
        if self.row_count >= MAX_LAYOUT_BOXES {
            return None;
        }
        let [x, y] = self.clamp_to_screen(center, size)?;
        let [w, h] = size;
        let [hw, hh] = [w * 0.5 + 2.5 * self.sf, h * 0.5 + 2.5 * self.sf];
        let bounds = [x - hw, y - hh, x + hw, y + hh];
        if self.overlaps(bounds) {
            return None;
        }
        self.rows[self.row_count] = bounds;
        self.row_count += 1;
        Some([x, y])
    }

    fn take_effects(&mut self, instances: usize) -> bool {
        if instances > self.effects_left {
            return false;
        }
        self.effects_left -= instances;
        true
    }
}

fn render_world_feedback(
    text: &mut TextRenderer,
    ui: &mut UiState,
    input: &InputState,
    dev: &DevConfig,
    avatars: &AvatarSlots,
    layout: &mut FeedbackLayout,
    now: Instant,
) {
    ui.world_feedback.retain(|notice| !notice.expired(now));
    for notice in &mut ui.world_feedback {
        let world = match notice {
            WorldFeedback::Death(animation) => animation.world,
            WorldFeedback::Callout(callout) => callout.world,
            WorldFeedback::Trade(popup) => popup.world,
            WorldFeedback::TroopReturn(popup) => popup.world,
            WorldFeedback::Impact(impact) => {
                [impact.tile_x as f32 + 0.5, impact.tile_y as f32 + 0.5]
            }
        };
        let anchor = input.world_to_screen(world);
        if !layout.near_screen(anchor) {
            continue;
        }
        match notice {
            WorldFeedback::Death(animation) => {
                render_death_nameplate(text, animation, anchor, layout, dev, avatars, now);
            }
            WorldFeedback::Callout(callout) => {
                render_cascade_callout(text, callout, anchor, layout, dev, now);
            }
            WorldFeedback::Trade(popup) => {
                let elapsed = now
                    .saturating_duration_since(popup.start_time)
                    .as_secs_f32();
                let Some(motion) =
                    trade_popup_motion(elapsed, TRADE_POPUP_DURATION, layout.reduced_motion)
                else {
                    continue;
                };
                let spacing = dev.font_char_spacing.max(0.1);
                let key = spacing.to_bits();
                let prepared = match &mut popup.prepared_amount {
                    Some((cached, prepared)) if *cached == key => prepared,
                    slot => {
                        let amount = format!("+{}", crate::utils::format_payout_gold(popup.amount));
                        &slot
                            .insert((key, text.prepare_string(&amount, spacing, 0.0)))
                            .1
                    }
                };
                render_reward_row_always(
                    text,
                    layout,
                    dev,
                    [anchor[0], anchor[1] - (24.0 + motion.rise_px) * layout.sf],
                    Some((prepared, false)),
                    None,
                    motion.alpha,
                    0.82 * motion.scale,
                    true,
                );
            }
            WorldFeedback::TroopReturn(popup) => {
                render_troop_return_popup(text, popup, anchor, layout, dev, avatars, now);
            }
            WorldFeedback::Impact(impact) => render_world_impact(text, impact, anchor, layout, now),
        }
    }
}

fn draw_feedback_card(
    text: &mut TextRenderer,
    center: [f32; 2],
    size: [f32; 2],
    color: [f32; 4],
    alpha: f32,
    sf: f32,
) {
    draw_feedback_card_with_outline(text, center, size, color, alpha, sf.max(1.0));
}

pub(super) fn draw_feedback_card_with_outline(
    text: &mut TextRenderer,
    center: [f32; 2],
    size: [f32; 2],
    color: [f32; 4],
    alpha: f32,
    outline_thickness: f32,
) {
    text.push_rounded_rect(
        center,
        size,
        0.30,
        [0.035, 0.042, 0.048, alpha * 0.91],
        [color[0], color[1], color[2], alpha * 0.55],
        outline_thickness,
    );
}

fn cascade_callout_style(
    kind: CascadeCalloutKind,
    streak_category: Option<crate::app::StreakCategory>,
    attack_posture: Option<crate::app::AttackComboPosture>,
    chain_step: u8,
    naval_order: bool,
) -> ([f32; 4], TextGradient) {
    if let Some(category) = streak_category {
        return match category {
            crate::app::StreakCategory::HumanElimination => {
                ([1.0, 0.14, 0.02, 1.0], TextGradient::Streak)
            }
            crate::app::StreakCategory::TribeElimination => {
                ([0.12, 0.88, 0.34, 1.0], TextGradient::AutoFromColor)
            }
            crate::app::StreakCategory::NationElimination => {
                ([0.68, 0.34, 1.0, 1.0], TextGradient::AutoFromColor)
            }
            crate::app::StreakCategory::NavalSink
            | crate::app::StreakCategory::TransportLanding => {
                ([0.02, 0.78, 0.96, 1.0], TextGradient::AutoFromColor)
            }
            crate::app::StreakCategory::NuclearDetonation => {
                ([1.0, 0.64, 0.08, 1.0], TextGradient::Gold)
            }
            crate::app::StreakCategory::BuildingUpgrade => {
                ([0.24, 0.92, 0.48, 1.0], TextGradient::AutoFromColor)
            }
            crate::app::StreakCategory::BuildingCapture => (GOLD_COLOR, TextGradient::Gold),
        };
    }
    match kind {
        CascadeCalloutKind::Advance if chain_step < 3 => {
            ([0.01, 0.58, 1.0, 1.0], TextGradient::Advance)
        }
        CascadeCalloutKind::Advance | CascadeCalloutKind::Surge => {
            ([0.015, 0.86, 0.25, 1.0], TextGradient::AutoFromColor)
        }
        CascadeCalloutKind::Capture
        | CascadeCalloutKind::UpgradeStreak
        | CascadeCalloutKind::StructureCaptureStreak => (GOLD_COLOR, TextGradient::Gold),
        CascadeCalloutKind::NavalStreak => ([0.12, 0.78, 1.0, 1.0], TextGradient::AutoFromColor),
        CascadeCalloutKind::NuclearStreak => ([0.92, 0.12, 0.82, 1.0], TextGradient::AutoFromColor),
        CascadeCalloutKind::LandingStreak => ([0.08, 0.9, 0.68, 1.0], TextGradient::AutoFromColor),
        CascadeCalloutKind::AttackCombo => {
            let intensity = f32::from(chain_step.saturating_sub(1)) / 7.0;
            match attack_posture.unwrap_or(crate::app::AttackComboPosture::Offense) {
                crate::app::AttackComboPosture::Offense => (
                    [
                        0.18 + 0.82 * intensity,
                        0.92 - 0.24 * intensity,
                        0.38 - 0.27 * intensity,
                        1.0,
                    ],
                    TextGradient::AutoFromColor,
                ),
                crate::app::AttackComboPosture::Defense => (
                    [
                        0.16 + 0.34 * intensity,
                        0.76 + 0.14 * intensity,
                        0.98 - 0.14 * intensity,
                        1.0,
                    ],
                    TextGradient::AutoFromColor,
                ),
                crate::app::AttackComboPosture::HeavyDefense => (
                    [0.96, 0.58 - 0.36 * intensity, 0.14 + 0.22 * intensity, 1.0],
                    TextGradient::AutoFromColor,
                ),
            }
        }
        CascadeCalloutKind::AttackStalled => ([0.96, 0.19, 0.02, 1.0], TextGradient::AutoFromColor),
        CascadeCalloutKind::AttackOrder if naval_order => {
            ([0.45, 0.92, 1.0, 1.0], TextGradient::AutoFromColor)
        }
        CascadeCalloutKind::AttackOrder if chain_step >= 2 => {
            ([0.96, 0.98, 1.0, 1.0], TextGradient::AutoFromColor)
        }
        CascadeCalloutKind::AttackOrder => ([0.92, 0.95, 1.0, 1.0], TextGradient::Order),
        CascadeCalloutKind::KillStreak | CascadeCalloutKind::MultiKill => match chain_step {
            0..=3 => ([1.0, 0.14, 0.02, 1.0], TextGradient::Streak),
            4..=6 => ([1.0, 0.045, 0.30, 1.0], TextGradient::AutoFromColor),
            _ => ([1.0, 0.02, 0.05, 1.0], TextGradient::AutoFromColor),
        },
    }
}

fn render_cascade_callout(
    text: &mut TextRenderer,
    callout: &mut CascadeCallout,
    anchor: [f32; 2],
    layout: &mut FeedbackLayout,
    dev: &DevConfig,
    now: Instant,
) {
    let emphatic = callout.kind.is_streak();
    if now < callout.start_time || !layout.has_badge_room() {
        return;
    }
    let elapsed = now.duration_since(callout.start_time).as_secs_f32();
    let elapsed = callout.attack_combo.map_or(elapsed, |combo| {
        // The milestone plays the entry once. Further orders only keep the label on screen.
        elapsed
            .min(crate::app::ATTACK_COMBO_WINDOW.as_secs_f32())
            .max(now.saturating_duration_since(combo.last_at).as_secs_f32())
    });
    let Some(motion) = cascade_callout_motion(
        elapsed,
        callout.kind.duration(),
        emphatic,
        layout.reduced_motion,
    ) else {
        return;
    };
    if motion.alpha <= 0.02 {
        return;
    }

    let sf = layout.sf;
    let shield = callout.kind == CascadeCalloutKind::AttackStalled;
    let is_order = callout.kind == CascadeCalloutKind::AttackOrder;
    let naval_order = is_order && callout.order_target.is_none();
    let show_cards = dev.vfx_feedback_cards;
    let fb_scale = dev.feedback_text_scale.clamp(0.25, 3.0);
    let streak_scale = if emphatic {
        dev.feedback_streak_scale.clamp(0.25, 3.0)
    } else {
        1.0
    };
    // Longer streaks say it bigger, and burn (`push_streak_fire` below).
    let heat = callout.kind.streak_heat(callout.chain_step);
    let font_scale = dev.font_size_scale.max(0.1) * fb_scale * streak_scale * (1.0 + 0.18 * heat);
    let font_size = if emphatic { 17.5 } else { 14.0 } * font_scale * sf * motion.text_scale;
    let spacing = dev.font_char_spacing.max(0.1);
    let key = spacing.to_bits();
    let prepared = match &mut callout.prepared_label {
        Some((cached, prepared)) if *cached == key => prepared,
        slot => {
            if let Some(amount) = callout.accumulated_amount {
                crate::utils::format_number_into(&mut callout.label, amount);
                callout.label.insert(0, '+');
            } else if let Some(combo) = callout.attack_combo {
                callout.label = format!(
                    "{} +{}",
                    combo.title,
                    crate::utils::format_number(combo.troops)
                );
            }
            &slot
                .insert((key, text.prepare_string(&callout.label, spacing, 0.0)))
                .1
        }
    };
    // Fit the whole phrase, icon and count through the pop even on narrow phones.
    let mut measure = prepared.measure_at(font_size);
    let mut font_size = font_size;
    if emphatic {
        let available = (layout.screen[0] - (28.0 + 5.0 * fb_scale) * sf).max(1.0);
        let width = measure.width + font_size * 0.95 * motion.icon_scale[0];
        if width > available {
            font_size *= available / width;
            measure = prepared.measure_at(font_size);
        }
    }
    let icon_size = if shield {
        23.0 * fb_scale * sf
    } else {
        font_size * 0.95
    };
    let icon_w = callout
        .icon
        .map_or(0.0, |_| icon_size * motion.icon_scale[0]);
    let icon_h = callout
        .icon
        .map_or(0.0, |_| icon_size * motion.icon_scale[1]);
    let gap = if callout.icon.is_some() && !callout.label.is_empty() {
        5.0 * fb_scale * sf
    } else {
        0.0
    };
    let width = icon_w + gap + measure.width;
    let size = if !show_cards {
        [width + 6.0 * sf, icon_h.max(measure.height) + 4.0 * sf]
    } else if is_order {
        [width + 14.0 * sf, icon_h.max(measure.height) + 8.0 * sf]
    } else {
        [width + 16.0 * sf, icon_h.max(measure.height) + 10.0 * sf]
    };
    let required = prepared.instance_count().saturating_add(
        usize::from(show_cards) * (1 + usize::from(is_order)) + usize::from(callout.icon.is_some()),
    );
    if text.remaining_instance_capacity() < required {
        return;
    }

    let rise = if layout.reduced_motion {
        0.0
    } else {
        10.0 * motion.rise_progress
    };
    let anchor_y = if emphatic {
        layout.combat_stack_y(anchor[1])
    } else {
        anchor[1]
    };
    let Some(center) = layout.place(
        [
            anchor[0],
            anchor_y + (callout.screen_offset_y + motion.offset_y_px - rise) * sf,
        ],
        size,
    ) else {
        return;
    };
    let (color, gradient) = cascade_callout_style(
        callout.kind,
        callout.streak_category,
        callout.attack_combo.map(|combo| combo.posture),
        callout.chain_step,
        naval_order,
    );
    let confirm_flash = if is_order && !layout.reduced_motion {
        (1.0 - (elapsed / 0.18).clamp(0.0, 1.0)).powi(2)
    } else {
        0.0
    };
    let flash = motion.flash.max(confirm_flash * 0.85);
    if let Some(t) = motion.ring_t
        && callout.ring_radius > 0.0
        && text.remaining_instance_capacity() > required
        && layout.take_effects(1)
    {
        push_feedback_ring(
            text,
            if shield { anchor } else { center },
            color,
            callout.ring_radius,
            t,
            sf,
        );
    }
    let burning =
        heat > 0.0 && text.remaining_instance_capacity() > required + 2 && layout.take_effects(1);
    if burning {
        // The clock runs from the first pop: combos restart `elapsed` with every order.
        text.push_streak_fire(
            center,
            [width, measure.height.max(icon_h)],
            [color[0], color[1], color[2], motion.alpha],
            heat,
            streak_fire_power(elapsed, callout.kind.duration()),
            now.saturating_duration_since(callout.start_time)
                .as_secs_f32(),
            (callout.world[0] * 0.37).fract() * 11.0,
            layout.fine_fire,
        );
        // A second, wider shockwave from the middle of the ladder up.
        let t = (elapsed - 0.09) / 0.42;
        if heat > 0.5 && (0.0..1.0).contains(&t) && layout.take_effects(1) {
            push_feedback_ring(text, center, color, callout.ring_radius * 1.5, t, sf);
        }
    }
    if show_cards {
        if is_order {
            text.push_rounded_rect(
                center,
                size,
                0.32,
                [0.03, 0.06, 0.045, motion.alpha * 0.92],
                [
                    color[0] + (1.0 - color[0]) * confirm_flash * 0.6,
                    color[1] + (1.0 - color[1]) * confirm_flash * 0.6,
                    color[2] + (1.0 - color[2]) * confirm_flash * 0.6,
                    motion.alpha * (0.78 + 0.22 * confirm_flash),
                ],
                (1.25 + 0.45 * confirm_flash) * sf.max(1.0),
            );
            let ping_dur = if naval_order {
                NAVAL_ORDER_MARKER_DURATION
            } else {
                TROOP_ORDER_MARKER_DURATION
            };
            if elapsed < ping_dur {
                let stem_alpha = motion.alpha * (1.0 - (elapsed / ping_dur).clamp(0.0, 1.0)) * 0.82;
                text.push_rect(
                    [center[0] - 1.0 * sf, center[1] + size[1] * 0.5],
                    [2.0 * sf, 7.0 * sf],
                    [color[0], color[1], color[2], stem_alpha],
                );
            }
        } else {
            draw_feedback_card(text, center, size, color, motion.alpha, sf);
        }
    }

    let left = center[0] - width * 0.5;
    if let Some(icon) = callout.icon {
        let icon_center = [left + icon_w * 0.5, center[1]];
        let tint = [1.0, 1.0 - 0.04 * flash, 1.0 - 0.16 * flash, motion.alpha];
        let outline = dev_feedback_emoji_outline(dev, sf, [0.0, 0.0, 0.0, motion.alpha]);
        match icon {
            CascadeIcon::Status(NameplateStatusSprite::Troops) => {
                text.push_troop_icon(icon_center, icon_h * 0.5, motion.alpha, outline);
            }
            CascadeIcon::Status(sprite) => {
                text.push_icon_scaled(
                    sprite,
                    icon_center,
                    [icon_w * 0.5, icon_h * 0.5],
                    tint,
                    outline,
                );
            }
            CascadeIcon::Building(kind) => {
                if let Some(uv_rect) = crate::render::gpu::building_sprite_uv(kind, 1) {
                    text.push_building_sprite(icon_center, [icon_w, icon_h], uv_rect, tint);
                }
            }
        }
    }
    if !callout.label.is_empty() {
        let text_color = if gradient == TextGradient::AutoFromColor {
            [
                color[0] + (1.0 - color[0]) * flash * 0.55,
                color[1] + (1.0 - color[1]) * flash * 0.55,
                color[2] + (1.0 - color[2]) * flash * 0.55,
                motion.alpha,
            ]
        } else {
            let pop = 1.0 + flash * 0.42;
            [pop, pop, pop, motion.alpha]
        };
        let kind = gradient.kind_value();
        // While it burns, a hop runs through the letters once and the heat keeps them alive.
        let sway = if burning { heat * sf } else { 0.0 };
        let _ = text.push_prepared_text_transformed(
            prepared,
            [
                left + icon_w + gap,
                feedback_baseline(prepared, font_size, center[1]),
            ],
            font_size,
            text_color,
            dev_feedback_text_style(dev, sf, [0.0, 0.0, 0.0, motion.alpha]),
            |index, glyph| {
                glyph.kind = kind;
                if sway > 0.0 {
                    let order = index as f32;
                    let hop = ((elapsed - 0.06 - order * 0.02) / 0.22).clamp(0.0, 1.0);
                    glyph.screen_pos[1] -= sway
                        * (6.0 * (hop * std::f32::consts::PI).sin()
                            + 0.6 * (elapsed * 11.0 + order * 0.9).sin());
                }
            },
        );
    }
}

fn push_feedback_ring(
    text: &mut TextRenderer,
    center: [f32; 2],
    color: [f32; 4],
    radius: f32,
    t: f32,
    sf: f32,
) {
    let fade = (1.0 - t) * (1.0 - t);
    text.push_ring(
        center,
        radius * (1.0 - 0.7 * fade) * sf,
        [color[0], color[1], color[2], fade * 0.83],
        (1.8 * (1.0 - 0.4 * t) * sf).max(1.0),
    );
}

fn render_transport_targets(
    text: &mut TextRenderer,
    snapshot: &SimSnapshot,
    sim: &SimState,
    ui: &mut UiState,
    input: &InputState,
    dev: &DevConfig,
    sf: f32,
    now: Instant,
) {
    let my_id = sim.my_player_id.unwrap_or(ui.app.hud_state.my_player_id);
    if ui.transport_target_snapshot_tick != Some(snapshot.tick) {
        if ui
            .transport_target_snapshot_tick
            .is_some_and(|tick| snapshot.tick < tick)
        {
            ui.transport_target_markers.clear();
            ui.world_feedback.clear();
            ui.routine_feedback.clear();
        }

        ui.transport_target_seen.clear();
        if my_id != 0 {
            for fleet in &snapshot.fleets {
                if fleet.owner_id != my_id {
                    continue;
                }
                // Transports, and warships sent by a move order (patrol hops stay unmarked).
                let ordered = match fleet.unit_type {
                    sow_core::game::UnitType::TransportShip => !fleet.retreating,
                    sow_core::game::UnitType::Warship => {
                        fleet.path_cursor < fleet.path.len()
                            && fleet.warship.as_ref().is_some_and(|w| {
                                w.mode == sow_core::warp_fleet::WarshipMode::Holding
                            })
                    }
                    sow_core::game::UnitType::TradeShip => false,
                };
                if !ordered {
                    continue;
                }
                let Some(tile_idx) = fleet.path.last().copied() else {
                    continue;
                };

                ui.transport_target_seen.insert(fleet.id);
                let is_warship = fleet.unit_type == sow_core::game::UnitType::Warship;
                let marker =
                    ui.transport_target_markers
                        .entry(fleet.id)
                        .or_insert(TransportTargetMarker {
                            tile_idx,
                            eta_seconds: None,
                            eta_text: String::new(),
                            is_warship,
                            is_nuke: false,
                            start_time: now,
                            fade_out_at: None,
                        });
                marker.is_warship = is_warship;
                if marker.tile_idx != tile_idx || marker.fade_out_at.is_some() {
                    marker.tile_idx = tile_idx;
                    marker.start_time = now;
                }
                let eta_seconds = fleet
                    .eta_seconds
                    .filter(|seconds| seconds.is_finite())
                    .map(|seconds| seconds.ceil().max(1.0) as u32);
                if marker.eta_seconds != eta_seconds {
                    marker.eta_seconds = eta_seconds;
                    marker.eta_text = eta_seconds.map_or_else(String::new, |s| s.to_string());
                }
                marker.fade_out_at = None;
            }
        }

        if my_id != 0 {
            // Own Atom and Hydrogen bombs count down at their epicenter like a boat at its landing.
            // The key's top bit keeps projectile ids apart from fleet ids.
            let tick_secs = sim.config.tick_rate_ms.max(1.0) as f32 / 1000.0;
            for projectile in &snapshot.projectiles {
                if projectile.owner_id != my_id
                    || !matches!(
                        projectile.kind,
                        sow_core::game::ProjectileKind::Nuke { level: 1 | 2 }
                    )
                {
                    continue;
                }
                let key = projectile.id | (1u64 << 63);
                ui.transport_target_seen.insert(key);
                let marker =
                    ui.transport_target_markers
                        .entry(key)
                        .or_insert(TransportTargetMarker {
                            tile_idx: projectile.dst_tile,
                            eta_seconds: None,
                            eta_text: String::new(),
                            is_warship: false,
                            is_nuke: true,
                            start_time: now,
                            fade_out_at: None,
                        });
                let steps_left = projectile
                    .path
                    .len()
                    .saturating_sub(1)
                    .saturating_sub(projectile.path_cursor);
                let ticks_left = steps_left.div_ceil(usize::from(projectile.steps_per_tick.max(1)));
                let eta_seconds = Some((ticks_left as f32 * tick_secs).ceil().max(1.0) as u32);
                if marker.eta_seconds != eta_seconds {
                    marker.eta_seconds = eta_seconds;
                    marker.eta_text = eta_seconds.map_or_else(String::new, |s| s.to_string());
                }
                marker.fade_out_at = None;
            }
        }

        let seen = &ui.transport_target_seen;
        for (id, marker) in &mut ui.transport_target_markers {
            if !seen.contains(id) && marker.fade_out_at.is_none() {
                marker.fade_out_at = Some(now);
            }
        }
        ui.transport_target_snapshot_tick = Some(snapshot.tick);
    }

    let player_rgb = snapshot
        .players
        .iter()
        .find(|player| player.id == my_id)
        .map(|player| {
            sow_core::player::player_territory_rgb(
                player.player_type,
                player.team,
                player.color,
                player.is_campaign_faction,
            )
        })
        .unwrap_or([0.5, 0.5, 0.5]);

    let sf = sf.max(0.01);
    let screen_w = input.screen_w / sf;
    let screen_h = input.screen_h / sf;
    let map_w = sim.map_w.max(1);

    ui.transport_target_markers.retain(|_, marker| {
        let age = now.duration_since(marker.start_time).as_secs_f32();
        let fade_in = (age / TRANSPORT_TARGET_FADE_IN_SECS).clamp(0.0, 1.0);
        let fade_out = marker.fade_out_at.map_or(1.0, |start| {
            1.0 - (now.duration_since(start).as_secs_f32() / TRANSPORT_TARGET_FADE_OUT_SECS)
                .clamp(0.0, 1.0)
        });
        let alpha = fade_in.min(fade_out);
        if fade_out <= 0.0 {
            return false;
        }
        if alpha <= 0.0 {
            return true;
        }

        let x = (marker.tile_idx % map_w) as f32 + 0.5;
        let y = (marker.tile_idx / map_w) as f32 + 0.5;
        let center = world_to_screen(x, y, input, sf);
        if center[0] < -64.0
            || center[0] > screen_w + 64.0
            || center[1] < -64.0
            || center[1] > screen_h + 64.0
        {
            return true;
        }

        let rotation = if ui.app.settings_state.reduced_motion {
            0.125
        } else {
            (age * TRANSPORT_TARGET_ROTATIONS_PER_SEC).fract()
        };
        let center_px = [center[0] * sf, center[1] * sf];
        let beacon_color = if marker.is_nuke {
            [1.0, 0.30, 0.12, alpha]
        } else if marker.is_warship {
            [0.20, 0.98, 0.50, alpha]
        } else {
            [player_rgb[0], player_rgb[1], player_rgb[2], alpha]
        };
        if marker.is_nuke {
            // A wider, slower sweep inside a breathing warning ring marks the blast, not a landing.
            let pulse = if ui.app.settings_state.reduced_motion {
                0.5
            } else {
                (age * 1.5).fract()
            };
            text.push_ring(
                center_px,
                (34.0 + 10.0 * pulse) * sf,
                [1.0, 0.30, 0.12, alpha * (1.0 - pulse) * 0.8],
                (2.0 * sf).max(1.0),
            );
            text.push_landing_beacon(center_px, 30.0 * sf, rotation * 0.5, beacon_color);
        } else {
            text.push_landing_beacon(center_px, 25.0 * sf, rotation, beacon_color);
        }
        if marker.eta_seconds.is_some() {
            let font_size = TRANSPORT_TARGET_ETA_FONT_SIZE * sf;
            let mut style = dev_text_style(dev, sf, [0.0, 0.0, 0.0, alpha]);
            style.face_dilate += TRANSPORT_TARGET_ETA_BOLD_DILATE * sf;
            text.push_string(
                &marker.eta_text,
                [
                    center_px[0],
                    transport_eta_baseline_y(
                        &text.font_atlas_desc,
                        &marker.eta_text,
                        center_px[1],
                        font_size,
                    ),
                ],
                font_size,
                [1.0, 1.0, 1.0, alpha],
                style,
                (0.5, dev.font_char_spacing.max(0.1)),
            );
        }
        true
    });
}

fn render_world_impact(
    text: &mut TextRenderer,
    impact: &WorldImpact,
    anchor: [f32; 2],
    layout: &mut FeedbackLayout,
    now: Instant,
) {
    let cost = 2 + usize::from(impact.cue_color.is_some());
    if text.remaining_instance_capacity() < cost || !layout.take_effects(cost) {
        return;
    }
    let t = (now
        .saturating_duration_since(impact.start_time)
        .as_secs_f32()
        / WORLD_IMPACT_DURATION)
        .clamp(0.0, 1.0);
    let [r, g, b] = impact.color;
    push_feedback_ring(text, anchor, [r, g, b, 1.0], 27.0, t, layout.sf);
    if let Some([r, g, b]) = impact.cue_color {
        push_feedback_ring(text, anchor, [r, g, b, 1.0], 36.0, t, layout.sf);
    }
    text.push_disc(
        anchor,
        (4.0 * (1.0 - t) * layout.sf).max(0.5),
        [1.0, 0.94, 0.80, 0.85 * (1.0 - t).powi(2)],
    );
}

fn render_troop_return_popup(
    text: &mut TextRenderer,
    popup: &mut crate::app::TroopReturnPopup,
    anchor: [f32; 2],
    layout: &mut FeedbackLayout,
    dev: &DevConfig,
    avatars: &AvatarSlots,
    now: Instant,
) {
    if !layout.has_badge_room() {
        return;
    }
    let elapsed = now
        .saturating_duration_since(popup.start_time)
        .as_secs_f32();
    let Some(motion) = trade_popup_motion(elapsed, TRADE_POPUP_DURATION, layout.reduced_motion)
    else {
        return;
    };
    if motion.alpha <= 0.02 {
        return;
    }
    let sf = layout.sf;
    let fb_scale = dev.feedback_text_scale.clamp(0.25, 3.0);
    let show_cards = dev.vfx_feedback_cards;
    let spacing = dev.font_char_spacing.max(0.1);
    let key = spacing.to_bits();
    let prepared = match &mut popup.prepared_amount {
        Some((cached, prepared)) if *cached == key => prepared,
        slot => {
            let mut label = String::with_capacity(16);
            label.push('+');
            crate::utils::format_number_into(&mut label, popup.amount);
            &slot
                .insert((key, text.prepare_string(&label, spacing, 0.0)))
                .1
        }
    };
    let (color, gradient) = if popup.penalized {
        (GOLD_COLOR, TextGradient::Gold)
    } else {
        ([0.14, 0.92, 0.42, 1.0], TextGradient::AutoFromColor)
    };
    let scale = 0.88 * motion.scale;
    let font_size = 15.0 * dev.font_size_scale.max(0.1) * scale * fb_scale * sf;
    let icon_size = 15.0 * scale * fb_scale * sf;
    let avatar_size = 22.0 * scale * fb_scale * sf;
    let gap = 4.0 * fb_scale * sf;
    let pad_x = if show_cards { 12.0 } else { 4.0 } * sf;
    let pad_y = if show_cards { 6.0 } else { 2.0 } * sf;
    let measure = prepared.measure_at(font_size);
    let width = measure.width + gap + icon_size + gap + avatar_size;
    let size = [
        width + pad_x,
        avatar_size.max(measure.height).max(icon_size) + pad_y,
    ];
    let required = prepared
        .instance_count()
        .saturating_add(2 + usize::from(show_cards));
    if text.remaining_instance_capacity() < required {
        return;
    }
    let Some(center) = layout.place([anchor[0], anchor[1] - (22.0 + motion.rise_px) * sf], size)
    else {
        return;
    };
    if show_cards {
        draw_feedback_card(text, center, size, color, motion.alpha, sf);
    }
    let left = center[0] - width * 0.5;
    let mut text_color = color;
    text_color[3] = motion.alpha;
    let _ = text.push_prepared_text_gradient(
        prepared,
        [left, feedback_baseline(prepared, font_size, center[1])],
        font_size,
        text_color,
        dev_feedback_text_style(dev, sf, [0.0, 0.0, 0.0, motion.alpha]),
        gradient,
    );
    let icon_x = left + measure.width + gap + icon_size * 0.5;
    text.push_icon(
        NameplateStatusSprite::Troops,
        [icon_x, center[1]],
        icon_size * 0.5,
        [1.0, 1.0, 1.0, motion.alpha],
        dev_feedback_emoji_outline(dev, sf, [0.0, 0.0, 0.0, motion.alpha]),
    );
    let avatar_x = icon_x + icon_size * 0.5 + gap + avatar_size * 0.5;
    let avatar = crate::render::world::nameplates::prepare_calm_avatar(
        text,
        avatars,
        &popup.avatar,
        [avatar_x, center[1]],
        avatar_size * 0.5,
    );
    crate::render::world::nameplates::paint_prepared_avatar(text, avatar, motion.alpha);
}

/// The PRE: the dying map plate grows until the victim is readable, then collapses into the spot
/// where the dove row opens. One portrait quad plus the name's glyphs.
#[allow(clippy::too_many_arguments)]
fn render_death_pre(
    text: &mut TextRenderer,
    animation: &DeathNameplateAnimation,
    elapsed: f32,
    anchor_x: f32,
    stack_y: f32,
    layout: &mut FeedbackLayout,
    dev: &DevConfig,
    avatars: &AvatarSlots,
) {
    let sf = layout.sf;
    let mut unit = dev.feedback_text_scale.clamp(0.25, 3.0) * sf;
    if !animation.involves_local_player {
        unit *= DEATH_PRE_WITNESS_SCALE;
    }
    let (avatar_units, font_units) = match animation.tier {
        DeathTier::Hero => (DEATH_PRE_HERO_AVATAR, 18.0),
        DeathTier::Tribe => (DEATH_PRE_TRIBE_AVATAR, 15.0),
    };
    let diameter = avatar_units * unit;
    let gap = 3.0 * unit;
    let base_font = font_units * dev.font_size_scale.max(0.1) * unit;
    let natural_width = animation.prepared_name.measure_at(base_font).width;
    let font_size = base_font * (layout.screen[0] * 0.72 / natural_width.max(1.0)).clamp(0.0, 1.0);
    let measure = animation.prepared_name.measure_at(font_size);
    if text.remaining_instance_capacity() < animation.prepared_name.instance_count() + 1 {
        return;
    }
    // Reserve the reading position for the whole PRE, so the plate never jumps between slots.
    let below = gap + measure.height;
    let Some(center) = layout.place(
        [anchor_x, stack_y - DEATH_PRE_LIFT * sf + below * 0.5],
        [diameter.max(measure.width), diameter + below],
    ) else {
        return;
    };
    let motion = pre_motion(
        elapsed,
        animation.tier,
        animation.verdict,
        animation.map_avatar_px / diameter.max(1.0),
        animation.seed,
    );
    let x = center[0] + motion.shake_x * sf;
    let avatar_y = center[1] - below * 0.5 + (1.0 - motion.rise) * DEATH_PRE_LIFT * sf;

    // The name hangs from the avatar, so it closes in on it while the plate is small.
    let name_scale = motion.name.scale;
    let name_y = avatar_y - motion.name.lift * sf
        + (diameter * 0.5 + gap) * motion.avatar.scale[1].min(1.2)
        + measure.height * 0.5 * name_scale[1];
    let name_alpha = motion.name.alpha;
    if name_alpha > 0.02 && name_scale[0].min(name_scale[1]) > 0.02 {
        let kind = TextGradient::AutoFromColor.kind_value();
        let _ = text.push_prepared_text_transformed(
            &animation.prepared_name,
            [
                x - measure.width * 0.5,
                feedback_baseline(&animation.prepared_name, font_size, name_y),
            ],
            font_size,
            [0.95, 0.92, 0.87, name_alpha],
            dev_feedback_text_style(dev, sf, [0.0, 0.0, 0.0, name_alpha]),
            |_, glyph| {
                glyph.kind = kind;
                let pivot = [x, name_y];
                for axis in 0..2 {
                    glyph.screen_pos[axis] =
                        pivot[axis] + (glyph.screen_pos[axis] - pivot[axis]) * name_scale[axis];
                    glyph.size[axis] *= name_scale[axis];
                }
            },
        );
    }
    let avatar = crate::render::world::nameplates::prepare_death_avatar(
        text,
        avatars,
        &animation.avatar,
        [x, avatar_y - motion.avatar.lift * sf],
        diameter * 0.5,
    )
    .deformed(motion.avatar.scale);
    crate::render::world::nameplates::paint_prepared_avatar_charged(
        text,
        avatar,
        motion.avatar.alpha,
        motion.charge,
    );
}

fn render_death_nameplate(
    text: &mut TextRenderer,
    animation: &mut DeathNameplateAnimation,
    anchor: [f32; 2],
    layout: &mut FeedbackLayout,
    dev: &DevConfig,
    avatars: &AvatarSlots,
    now: Instant,
) {
    // Held while a city falls under the nuke (`hold_nuke_deaths`).
    if !layout.has_badge_room() || animation.start_time > now {
        return;
    }
    let sf = layout.sf;
    let fb_scale = dev.feedback_text_scale.clamp(0.25, 3.0);
    let show_cards = dev.vfx_feedback_cards;
    let stack_y = layout.combat_stack_y(anchor[1]);
    let elapsed = now
        .saturating_duration_since(animation.start_time)
        .as_secs_f32();
    prepare_death_nameplate_text(text, animation, dev.font_char_spacing.max(0.1));
    if elapsed < animation.pre_secs {
        render_death_pre(
            text, animation, elapsed, anchor[0], stack_y, layout, dev, avatars,
        );
        return;
    }
    let elapsed = elapsed - animation.pre_secs;
    if let Some((_, eased, alpha)) = death_animation(elapsed)
        && alpha > 0.02
    {
        let status_color = match animation.icon {
            _ if animation.verdict == DeathVerdict::Kill => GOLD_COLOR,
            NameplateStatusSprite::Radiation => GOLD_COLOR,
            NameplateStatusSprite::Boat => [0.02, 0.78, 0.96, 1.0],
            _ => animation.color.map(|channel| channel.max(0.42)),
        };
        let icon_size = 15.0 * fb_scale * sf;
        let avatar_size = 40.0 * fb_scale * sf;
        let gap = 6.0 * fb_scale * sf;
        let pad_x = if show_cards { 16.0 } else { 6.0 } * sf;
        let pad_y = if show_cards { 10.0 } else { 4.0 } * sf;
        // The name gets what is left of the 72% screen-width cap after icon, avatar and padding.
        let chrome = icon_size + avatar_size + 2.0 * gap + pad_x;
        let base_font = 16.0 * dev.font_size_scale.max(0.1) * fb_scale * sf;
        let natural_width = animation.prepared_name.measure_at(base_font).width;
        let name_budget = layout.screen[0] * 0.72 - chrome;
        let font_size = base_font * (name_budget / natural_width.max(1.0)).clamp(0.0, 1.0);
        let measure = animation.prepared_name.measure_at(font_size);
        let width = icon_size + gap + avatar_size + gap + measure.width;
        let size = [width + pad_x, avatar_size.max(measure.height) + pad_y];
        let required = animation
            .prepared_name
            .instance_count()
            .saturating_add(2 + usize::from(show_cards));
        let distance = if layout.reduced_motion { 0.0 } else { eased };
        let offset_x = animation.curve_direction * 6.0 * 4.0 * distance * (1.0 - distance);
        if text.remaining_instance_capacity() >= required
            && let Some(center) = layout.place(
                [
                    anchor[0] + offset_x * sf,
                    stack_y - (34.0 + 14.0 * distance) * sf,
                ],
                size,
            )
        {
            if elapsed < 0.48
                && text.remaining_instance_capacity() > required
                && layout.take_effects(1)
            {
                let radius = match animation.tier {
                    DeathTier::Hero => 46.0,
                    DeathTier::Tribe => 31.0,
                };
                // Sunk ships have no PRE: their ring stays on the water.
                let climax = if animation.pre_secs > 0.0 {
                    [anchor[0], stack_y - DEATH_PRE_LIFT * sf]
                } else {
                    anchor
                };
                push_feedback_ring(text, climax, status_color, radius, elapsed / 0.48, sf);
            }
            if show_cards {
                draw_feedback_card(text, center, size, status_color, alpha, sf);
            }
            let left = center[0] - width * 0.5;
            let motion = death_row_motion(
                elapsed,
                animation.curve_direction,
                (animation.world[0] * 0.37).fract(),
                layout.reduced_motion,
            );
            let outline = dev_feedback_emoji_outline(dev, sf, [0.0, 0.0, 0.0, alpha]);
            if animation.icon == NameplateStatusSprite::Death {
                let half = 16.0 * fb_scale * sf * DEATH_DOVE_SCALE * 0.5;
                text.push_icon_rotated(
                    animation.icon,
                    [left + icon_size - half, center[1]],
                    half * motion.dove_scale,
                    motion.dove_angle,
                    [1.0, 1.0, 1.0, alpha],
                    outline,
                );
            } else {
                text.push_icon(
                    animation.icon,
                    [left + icon_size * 0.5, center[1]],
                    icon_size * 0.5,
                    [1.0, 1.0, 1.0, alpha],
                    outline,
                );
            }
            let avatar_x = left + icon_size + gap + avatar_size * 0.5;
            let avatar = crate::render::world::nameplates::prepare_death_avatar(
                text,
                avatars,
                &animation.avatar,
                [avatar_x, center[1]],
                avatar_size * 0.5 * motion.avatar_scale,
            );
            crate::render::world::nameplates::paint_prepared_avatar_charged(
                text,
                avatar,
                alpha * motion.avatar_alpha,
                charge_afterglow(elapsed, animation.tier, animation.verdict),
            );
            let name_alpha = alpha * motion.name_alpha;
            let name_left = avatar_x + avatar_size * 0.5 + gap - motion.name_slide_px * sf;
            let _ = text.push_prepared_text_gradient(
                &animation.prepared_name,
                [
                    name_left,
                    feedback_baseline(&animation.prepared_name, font_size, center[1]),
                ],
                font_size,
                [0.95, 0.92, 0.87, name_alpha],
                dev_feedback_text_style(dev, sf, [0.0, 0.0, 0.0, name_alpha]),
                TextGradient::AutoFromColor,
            );
        }
    }

    let gold = animation
        .prepared_reward
        .as_ref()
        .zip(animation.reward.as_ref())
        .map(|(amount, reward)| (amount, reward.is_assist));
    let casualties = animation.prepared_casualties.as_ref();
    if let Some(elapsed) = gold_reward_elapsed(elapsed)
        && let Some(motion) =
            cascade_callout_motion(elapsed, GOLD_REWARD_DURATION, false, layout.reduced_motion)
    {
        let rise = if layout.reduced_motion {
            0.0
        } else {
            13.0 * motion.rise_progress
        };
        render_reward_row(
            text,
            layout,
            dev,
            [anchor[0], stack_y + (21.0 * fb_scale - rise) * sf],
            gold,
            casualties,
            motion.alpha,
            0.95 + 0.05 * motion.text_scale,
        );
    }
}

fn feedback_baseline(prepared: &sow_render::text::PreparedText, size: f32, center_y: f32) -> f32 {
    prepared
        .visual_bounds_at(size)
        .map_or(center_y, |bounds| center_y - (bounds[1] + bounds[3]) * 0.5)
}

#[allow(clippy::too_many_arguments)]
fn render_reward_row(
    text: &mut TextRenderer,
    layout: &mut FeedbackLayout,
    dev: &DevConfig,
    anchor: [f32; 2],
    gold: Option<(&sow_render::text::PreparedText, bool)>,
    casualties: Option<&sow_render::text::PreparedText>,
    alpha: f32,
    scale: f32,
) {
    render_reward_row_always(
        text, layout, dev, anchor, gold, casualties, alpha, scale, false,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_reward_row_always(
    text: &mut TextRenderer,
    layout: &mut FeedbackLayout,
    dev: &DevConfig,
    anchor: [f32; 2],
    gold: Option<(&sow_render::text::PreparedText, bool)>,
    casualties: Option<&sow_render::text::PreparedText>,
    alpha: f32,
    scale: f32,
    always_visible: bool,
) {
    if alpha <= 0.02 || (gold.is_none() && casualties.is_none()) {
        return;
    }
    let sf = layout.sf;
    let fb_scale = dev.feedback_text_scale.clamp(0.25, 3.0);
    let show_cards = dev.vfx_feedback_cards;
    let font_size = 16.0 * dev.font_size_scale.max(0.1) * scale * fb_scale * sf;
    let icon_size = 16.0 * scale * fb_scale * sf;
    let gold_icon_size = font_size * 1.2;
    let gap = 2.5 * fb_scale * sf;
    let assist = gold.is_some_and(|(_, is_assist)| is_assist);
    let loss_gap = if gold.is_some() && casualties.is_some() {
        5.0 * fb_scale * sf
    } else {
        0.0
    };
    let mut width = if assist { icon_size + gap } else { 0.0 } + loss_gap;
    let mut height = icon_size;
    let mut required = usize::from(show_cards) + usize::from(assist);
    let entries = [
        (
            gold.map(|(amount, _)| amount),
            NameplateStatusSprite::Gold,
            [1.0; 4],
            TextGradient::None,
            gold_icon_size,
        ),
        (
            casualties,
            NameplateStatusSprite::Troops,
            LOSS_COLOR,
            TextGradient::AutoFromColor,
            icon_size,
        ),
    ];
    for (amount, _, _, _, entry_icon_size) in entries {
        if let Some(amount) = amount {
            let measure = amount.measure_at(font_size);
            width += entry_icon_size + gap + measure.width;
            height = height.max(entry_icon_size).max(measure.height);
            required = required.saturating_add(amount.instance_count().saturating_add(1));
        }
    }
    if text.remaining_instance_capacity() < required {
        return;
    }
    let size = if show_cards {
        [width + 16.0 * sf, height + 9.0 * sf]
    } else {
        [width + 6.0 * sf, height + 4.0 * sf]
    };
    let Some(center) = (if always_visible {
        layout.clamp_to_screen(anchor, size)
    } else {
        layout.place(anchor, size)
    }) else {
        return;
    };
    if show_cards {
        draw_feedback_card(
            text,
            center,
            size,
            if gold.is_some() {
                GOLD_COLOR
            } else {
                LOSS_COLOR
            },
            alpha,
            sf,
        );
    }
    let mut left = center[0] - width * 0.5;
    if assist {
        text.push_status_sprite(
            NameplateStatusSprite::Allied,
            [left + icon_size * 0.5, center[1]],
            icon_size,
            [1.0, 1.0, 1.0, alpha],
        );
        left += icon_size + gap;
    }
    let style = dev_feedback_text_style(dev, sf, [0.0, 0.0, 0.0, alpha]);
    for (amount, icon, color, gradient, entry_icon_size) in entries {
        let Some(amount) = amount else {
            continue;
        };
        let icon_center = [left + entry_icon_size * 0.5, center[1]];
        let tint = [color[0], color[1], color[2], alpha];
        if icon == NameplateStatusSprite::Gold
            && let Some(coin_uv) = text.avatar_uv(AVATAR_GOLD_SLOT)
        {
            text.push_sprite(
                icon_center,
                [entry_icon_size; 2],
                coin_uv,
                [1.0, 1.0, 1.0, alpha],
            );
        } else {
            text.push_status_sprite(icon, icon_center, entry_icon_size, [1.0, 1.0, 1.0, alpha]);
        }
        left += entry_icon_size + gap;
        let _ = text.push_prepared_text_gradient(
            amount,
            [left, feedback_baseline(amount, font_size, center[1])],
            font_size,
            tint,
            style,
            gradient,
        );
        left += amount.measure_at(font_size).width + loss_gap;
    }
}

fn prepare_death_nameplate_text(
    text: &TextRenderer,
    animation: &mut crate::app::DeathNameplateAnimation,
    char_spacing: f32,
) {
    let style_key = char_spacing.to_bits();
    if animation.text_style_key != Some(style_key) {
        animation.prepared_name = text.prepare_string(&animation.name, char_spacing, 0.0);
        animation.prepared_casualties = animation
            .casualties
            .as_ref()
            .map(|casualties| text.prepare_string(casualties, char_spacing, 0.0));
        animation.prepared_reward = None;
        animation.text_style_key = Some(style_key);
    }
    if animation.prepared_reward.is_none()
        && let Some(reward) = &animation.reward
    {
        let amount = format!("+{}", crate::utils::format_payout_gold(reward.amount));
        animation.prepared_reward = Some(text.prepare_string(&amount, char_spacing, 0.0));
    }
}

fn render_click_markers(
    text: &mut TextRenderer,
    ui: &mut UiState,
    input: &InputState,
    dev: &DevConfig,
    sf: f32,
    now: Instant,
) {
    if !dev.vfx_click_markers {
        ui.click_markers.clear();
        return;
    }

    let sf = sf.max(0.01);
    let reduced_motion = ui.app.settings_state.reduced_motion;
    let zoom_factor = (input.camera_zoom / sf).clamp(0.48, 1.35);
    let screen_w = input.screen_w / sf;
    let screen_h = input.screen_h / sf;

    ui.click_markers.retain(|marker| {
        let elapsed = now.duration_since(marker.start_time).as_secs_f32();
        let duration = match marker.kind {
            crate::app::ClickMarkerKind::Generic => CLICK_MARKER_DURATION,
            crate::app::ClickMarkerKind::TroopOrder { .. } => TROOP_ORDER_MARKER_DURATION,
            crate::app::ClickMarkerKind::TransportOrder => NAVAL_ORDER_MARKER_DURATION,
            crate::app::ClickMarkerKind::WarshipMove => WARSHIP_MOVE_MARKER_DURATION,
        };
        if elapsed >= duration {
            return false;
        }

        let t = (elapsed / duration).clamp(0.0, 1.0);
        let center = world_to_screen(marker.world_x, marker.world_y, input, sf);
        let has_origin = marker.origin_world.is_some();
        if !has_origin
            && (center[0] < -80.0
                || center[0] > screen_w + 80.0
                || center[1] < -80.0
                || center[1] > screen_h + 80.0)
        {
            return true;
        }

        let center_px = [center[0] * sf, center[1] * sf];
        match marker.kind {
            crate::app::ClickMarkerKind::Generic => {
                let color = [0.18, 0.92, 0.38, (1.0 - t) * 0.82];
                text.push_ring(center_px, 19.0 * t * zoom_factor * sf, color, 1.6 * sf);
                text.push_cross(
                    center_px,
                    4.0 * zoom_factor * (1.0 - t) * sf,
                    color,
                    1.1 * sf,
                );
            }
            crate::app::ClickMarkerKind::TroopOrder {
                target_owner,
                strength,
            } => {
                if let Some([ox, oy]) = marker.origin_world {
                    let origin = world_to_screen(ox, oy, input, sf);
                    let origin_px = [origin[0] * sf, origin[1] * sf];
                    let line_alpha = if target_owner != 0 {
                        (1.0 - t) * (0.48 + 0.34 * strength)
                    } else {
                        (1.0 - t) * 0.56
                    };
                    text.push_order_arrow(
                        origin_px,
                        center_px,
                        1.9 * sf,
                        11.0 * sf,
                        if reduced_motion {
                            0.0
                        } else {
                            (elapsed * 2.4).fract()
                        },
                        sf,
                        8.5 * sf,
                        [0.24, 0.94, 0.46, line_alpha],
                    );
                }
                let (radius, style, alpha, glow) = if target_owner != 0 {
                    (
                        21.0 + 5.0 * strength,
                        OrderPingStyle::TroopAssault,
                        0.58 + 0.4 * strength,
                        0.48 + 0.5 * strength,
                    )
                } else {
                    (22.0, OrderPingStyle::TroopExpand, 0.98, 0.98)
                };
                let r = radius * zoom_factor * sf;
                text.push_order_ping(
                    center_px,
                    [r, r * 0.88],
                    sf,
                    t,
                    style,
                    reduced_motion,
                    [0.12, 0.88, 0.34, alpha],
                    [0.46, 0.98, 0.56, glow],
                );
            }
            crate::app::ClickMarkerKind::TransportOrder => {
                let r = 32.0 * zoom_factor * sf;
                text.push_order_ping(
                    center_px,
                    [r, r * 0.88],
                    sf,
                    t,
                    OrderPingStyle::TransportBoats,
                    reduced_motion,
                    [0.45, 0.92, 1.0, 0.98],
                    [0.94, 0.99, 1.0, 0.98],
                );
            }
            crate::app::ClickMarkerKind::WarshipMove => {
                if let Some([ox, oy]) = marker.origin_world {
                    let origin = world_to_screen(ox, oy, input, sf);
                    let origin_px = [origin[0] * sf, origin[1] * sf];
                    text.push_order_line(
                        origin_px,
                        center_px,
                        2.2 * sf,
                        12.0 * sf,
                        if reduced_motion {
                            0.0
                        } else {
                            (elapsed * 2.4).fract()
                        },
                        sf,
                        [0.56, 0.90, 1.0, (1.0 - t) * 0.68],
                    );
                }
                let r = 30.0 * zoom_factor * sf;
                text.push_order_ping(
                    center_px,
                    [r, r * 0.88],
                    sf,
                    t,
                    OrderPingStyle::WarshipMove,
                    reduced_motion,
                    [0.56, 0.90, 1.0, 0.98],
                    [0.94, 0.99, 1.0, 0.98],
                );
            }
        }
        true
    });
}

fn render_attack_badges(
    text: &mut TextRenderer,
    snapshot: &SimSnapshot,
    sim: &SimState,
    ui: &mut UiState,
    input: &InputState,
    dev: &DevConfig,
    avatars: &AvatarSlots,
    layout: &mut FeedbackLayout,
    sf: f32,
    now: Instant,
) {
    if !dev.vfx_attack_badges {
        ui.attack_badge_labels.clear();
        ui.attack_badge_motion.clear();
        ui.attack_badge_active_ids.clear();
        ui.attack_badge_cache_tick = None;
        return;
    }

    let fb_scale = dev.feedback_text_scale.clamp(0.25, 3.0);
    let combined_scale = dev.font_size_scale.max(0.1) * fb_scale;
    let style_key = [combined_scale.to_bits(), dev.font_char_spacing.to_bits()];
    if ui.attack_badge_style_key != Some(style_key) {
        ui.attack_badge_labels.clear();
        ui.attack_badge_style_key = Some(style_key);
    }
    let tick_changed = ui.attack_badge_cache_tick != Some(snapshot.tick);
    if tick_changed {
        ui.attack_badge_active_ids.clear();
        ui.attack_badge_active_ids
            .extend(snapshot.attacks.iter().map(|attack| attack.id));
        let active_ids = &ui.attack_badge_active_ids;
        ui.attack_badge_labels
            .retain(|id, _| active_ids.contains(id));
        ui.attack_badge_motion
            .retain(|id, _| active_ids.contains(id));
        ui.attack_badge_cache_tick = Some(snapshot.tick);
    }

    let my_id = sim.my_player_id.unwrap_or(ui.app.hud_state.my_player_id);
    let sf = sf.max(0.01);
    let font_size = ATTACK_BADGE_FONT_SIZE * combined_scale;
    let char_spacing = dev.font_char_spacing.max(0.1);
    let screen_w = input.screen_w / sf;
    let screen_h = input.screen_h / sf;
    let text_style = dev_feedback_text_style(dev, sf, [0.0, 0.0, 0.0, 0.92]);
    let emoji_outline = dev_feedback_emoji_outline(dev, sf, [0.0, 0.0, 0.0, 0.92]);
    let horizontal_cull_margin = 80.0 + font_size + 3.0;

    for attack in &snapshot.attacks {
        let Some((attacker_id, text_color)) = attack_badge_owner_and_text_color(attack, my_id)
        else {
            continue;
        };
        if !attack.front_cx.is_finite()
            || !attack.front_cy.is_finite()
            || (attack.front_cx == 0.0 && attack.front_cy == 0.0)
        {
            continue;
        }

        let anchor = [attack.front_cx, attack.front_cy];
        let badge_motion = ui
            .attack_badge_motion
            .entry(attack.id)
            .and_modify(|motion| {
                if tick_changed {
                    motion.observe(anchor);
                }
            })
            .or_insert_with(|| crate::render::motion::AttackBadgeMotion::new(anchor, now));
        let shown = badge_motion.ease(now);
        let screen = world_to_screen(shown[0] + 0.5, shown[1] + 0.5, input, sf);
        if screen[0] < -horizontal_cull_margin
            || screen[0] > screen_w + horizontal_cull_margin
            || screen[1] < -40.0
            || screen[1] > screen_h + 40.0
        {
            continue;
        }

        let mut popped = false;
        let (prev_bump_at, prev_base) =
            if let Some(entry) = ui.attack_badge_labels.get_mut(&attack.id) {
                if tick_changed {
                    if attack.troops < entry.observed_troops {
                        entry.observed_troops = attack.troops;
                    } else if attack.troops > entry.observed_troops + 0.5
                        && entry.bump_at.is_none_or(|start| {
                            now.duration_since(start).as_secs_f32() >= TROOP_GAIN_POP_SPACING_SECS
                        })
                    {
                        popped = true;
                        entry.bump_at = Some(now);
                        entry.observed_troops = attack.troops;
                    }
                }
                (entry.bump_at, entry.observed_troops)
            } else {
                (None, attack.troops)
            };

        let needs_update = ui.attack_badge_labels.get(&attack.id).is_none_or(|entry| {
            popped
                || ((entry.troops - attack.troops).abs() > 0.0001
                    && now.duration_since(entry.last_update).as_secs_f32()
                        >= ATTACK_BADGE_UPDATE_SECS)
        });
        if needs_update {
            let label = crate::utils::format_number(attack.troops);
            let prepared = text.prepare_string(&label, char_spacing, 0.0);
            let measure = prepared.measure_at(font_size * sf);
            ui.attack_badge_labels.insert(
                attack.id,
                crate::app::AttackBadgeLabel {
                    troops: attack.troops,
                    observed_troops: prev_base,
                    text: label,
                    prepared,
                    width: measure.width / sf,
                    height: measure.height / sf,
                    last_update: now,
                    bump_at: prev_bump_at,
                },
            );
        }

        let Some(entry) = ui.attack_badge_labels.get_mut(&attack.id) else {
            continue;
        };
        let bump_age = if layout.reduced_motion {
            None
        } else if let Some(start) = entry.bump_at {
            // `bump_at` keeps the last pop's start: it is the spacing reference for the next pop.
            let age = now.duration_since(start).as_secs_f32();
            (age < crate::render::troop_transfer_duration(entry.prepared.instance_count()))
                .then_some(age)
        } else {
            None
        };

        // One row, centred on the front: [avatar] [troop icon] [count].
        let icon_size = font_size;
        let avatar_size = icon_size * ATTACK_BADGE_AVATAR_SCALE;
        let gap = 3.0;
        let troop_group_width = icon_size + gap + entry.width;
        let row_width = avatar_size + gap + troop_group_width;
        let row_height = avatar_size.max(icon_size).max(entry.height);
        let row_left = screen[0] - row_width * 0.5;
        let row_top = screen[1] - row_height * 0.5;
        if row_left < 0.0
            || row_left + row_width > screen_w
            || row_top < 0.0
            || row_top + row_height > screen_h
            || layout.overlaps([
                row_left * sf,
                row_top * sf,
                (row_left + row_width) * sf,
                (row_top + row_height) * sf,
            ])
        {
            continue;
        }

        let required = attack_badge_instance_requirement(&entry.prepared);
        if text.remaining_instance_capacity() < required {
            continue;
        }

        let row_center_px = [screen[0] * sf, (row_top + row_height * 0.5) * sf];
        let troop_center_px = [
            (row_left + avatar_size + gap + troop_group_width * 0.5) * sf,
            row_center_px[1],
        ];
        let is_outgoing = attack.target_owner != my_id;
        let flare_rgb = if is_outgoing {
            crate::render::TROOP_GAIN_FLARE_RGB
        } else {
            crate::render::HOSTILE_SURGE_FLARE_RGB
        };
        if (attack.dir_x != 0.0 || attack.dir_y != 0.0)
            && text.remaining_instance_capacity() > required
        {
            let dx = attack.dir_x;
            let dy = attack.dir_y;
            let half_w = row_width * 0.5 * sf;
            let half_h = row_height * 0.5 * sf;
            let tx = if dx.abs() > 1e-4 {
                half_w / dx.abs()
            } else {
                f32::INFINITY
            };
            let ty = if dy.abs() > 1e-4 {
                half_h / dy.abs()
            } else {
                f32::INFINITY
            };
            let start_dist = tx.min(ty) + 3.0 * sf;
            let arrow_len = if is_outgoing { 20.0 * sf } else { 25.0 * sf };
            let head_len = if is_outgoing { 7.0 * sf } else { 8.5 * sf };
            let from = [
                row_center_px[0] + dx * start_dist,
                row_center_px[1] + dy * start_dist,
            ];
            let to = [from[0] + dx * arrow_len, from[1] + dy * arrow_len];
            let phase = if layout.reduced_motion {
                0.0
            } else {
                (super::overlays::range_field_clock(now) * if is_outgoing { 1.5 } else { 2.0 })
                    .fract()
            };
            let color = if is_outgoing {
                [0.24, 0.94, 0.48, 0.72]
            } else {
                [1.0, 0.24, 0.16, 0.90]
            };
            text.push_order_arrow(from, to, 1.8 * sf, 9.0 * sf, phase, sf, head_len, color);
        }
        if let Some(age) = bump_age
            && age < 0.36
            && layout.take_effects(1)
        {
            push_feedback_ring(
                text,
                troop_center_px,
                [flare_rgb[0], flare_rgb[1], flare_rgb[2], 1.0],
                21.0,
                (age / 0.36).clamp(0.0, 1.0),
                sf,
            );
        }

        let attacker = snapshot
            .players
            .iter()
            .find(|player| player.id == attacker_id);
        crate::render::world::nameplates::paint_attack_badge_avatar(
            text,
            avatars,
            attacker,
            [(row_left + avatar_size * 0.5) * sf, row_center_px[1]],
            avatar_size * sf,
        );

        let (icon_scale, icon_offset) = bump_age
            .map(crate::render::motion::troop_transfer_motion)
            .unwrap_or(([1.0; 2], 0.0));
        let icon_left = row_left + avatar_size + gap;
        text.push_troop_icon(
            [
                (icon_left + icon_size * 0.5) * sf,
                (row_top + row_height * 0.5 + icon_offset * icon_size) * sf,
            ],
            icon_size * 0.5 * icon_scale[1] * sf,
            1.0,
            emoji_outline,
        );
        let label_pos = [
            (icon_left + icon_size + gap) * sf,
            feedback_baseline(&entry.prepared, font_size * sf, row_center_px[1]),
        ];
        if let Some(age) = bump_age {
            let _ = text.push_prepared_text_transformed(
                &entry.prepared,
                label_pos,
                font_size * sf,
                text_color,
                text_style,
                |index, glyph| {
                    crate::render::apply_troop_transfer_glyph(
                        glyph,
                        index,
                        age,
                        font_size * sf,
                        text_color,
                        flare_rgb,
                    );
                },
            );
        } else {
            let _ = text.push_prepared_text(
                &entry.prepared,
                label_pos,
                font_size * sf,
                text_color,
                text_style,
            );
        }
    }
}

fn attack_badge_owner_and_text_color(
    attack: &AttackSnapshot,
    my_id: u16,
) -> Option<(u16, [f32; 4])> {
    if my_id == 0 || !attack.troops.is_finite() || attack.troops <= 0.0 {
        return None;
    }
    let text_color = if attack.target_owner == my_id {
        INCOMING_ATTACK_TEXT_COLOR
    } else if attack.owner_id == my_id {
        OUTGOING_ATTACK_TEXT_COLOR
    } else {
        return None;
    };
    Some((attack.owner_id, text_color))
}
