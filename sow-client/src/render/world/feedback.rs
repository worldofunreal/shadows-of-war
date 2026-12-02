use crate::app::{
    CascadeCallout, CascadeCalloutKind, CascadeIcon, DeathNameplateAnimation, InputState, SimState,
    TRADE_POPUP_DURATION, TransportTargetMarker, UiState, WORLD_IMPACT_DURATION, WorldFeedback,
    WorldImpact,
};
use crate::death_nameplate::{GOLD_REWARD_DURATION, death_animation, gold_reward_elapsed};
use crate::render::avatars::AvatarSlots;
use crate::render::gpu::TextRenderer;
use crate::render::motion::cascade_callout_motion;
use crate::render::world::overlays::world_to_screen;
use crate::render::{dev_emoji_outline, dev_text_style};
use crate::theme::dev_config::DevConfig;
use sow_core::protocol::{AttackSnapshot, SimSnapshot};
use sow_render::FontAtlas;
use sow_render::text::{AVATAR_GOLD_SLOT, NameplateStatusSprite};
use web_time::Instant;

const CLICK_MARKER_DURATION: f32 = 0.16;
const NAVAL_ORDER_MARKER_DURATION: f32 = 0.58;
const TRANSPORT_TARGET_FADE_IN_SECS: f32 = 0.2;
const TRANSPORT_TARGET_FADE_OUT_SECS: f32 = 0.3;
const TRANSPORT_TARGET_ROTATIONS_PER_SEC: f32 = 1.0;
const TRANSPORT_TARGET_ETA_FONT_SIZE: f32 = 16.0;
/// Extra SDF face dilation over the label style so the ETA digits read bold.
const TRANSPORT_TARGET_ETA_BOLD_DILATE: f32 = 0.6;
const ATTACK_BADGE_FONT_SIZE: f32 = 13.0;
const ATTACK_BADGE_UPDATE_SECS: f32 = 0.09;
const OUTGOING_ATTACK_TEXT_COLOR: [f32; 4] = [1.0; 4];
const INCOMING_ATTACK_TEXT_COLOR: [f32; 4] = [1.0, 90.0 / 255.0, 90.0 / 255.0, 1.0];
const MAX_FEEDBACK_ROWS: usize = 8;
const GOLD_COLOR: [f32; 4] = [1.0, 0.83, 0.39, 1.0];
const LOSS_COLOR: [f32; 4] = [1.0, 0.55, 0.53, 1.0];

fn attack_badge_instance_requirement(amount_text: &str) -> usize {
    amount_text.chars().count().saturating_add(2)
}

fn transport_eta_baseline_y(
    font_atlas: &FontAtlas,
    eta_text: &str,
    center_y: f32,
    font_size: f32,
) -> f32 {
    let font_scale = font_size / 48.0;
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
        center_y + (base - (min_y + max_y) * 0.5) * font_scale
    } else {
        center_y
    }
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
) {
    let mut layout = FeedbackLayout::new(input, sf.max(0.01), ui.app.settings_state.reduced_motion);
    render_click_markers(text, ui, input, dev, sf, now);
    render_transport_targets(text, snapshot, sim, ui, input, dev, sf, now);
    render_world_feedback(text, ui, input, dev, avatars, &mut layout, now);
    render_attack_badges(
        text, snapshot, sim, ui, input, dev, avatars, &layout, sf, now,
    );
}

struct FeedbackLayout {
    screen: [f32; 2],
    sf: f32,
    reduced_motion: bool,
    rows: [[f32; 4]; MAX_FEEDBACK_ROWS],
    row_count: usize,
    row_limit: usize,
    effects_left: usize,
}

impl FeedbackLayout {
    fn new(input: &InputState, sf: f32, reduced_motion: bool) -> Self {
        let compact = input.screen_w / sf < 760.0 || input.screen_h / sf < 480.0;
        Self {
            screen: [input.screen_w, input.screen_h],
            sf,
            reduced_motion,
            rows: [[0.0; 4]; MAX_FEEDBACK_ROWS],
            row_count: 0,
            row_limit: if compact { 4 } else { MAX_FEEDBACK_ROWS },
            effects_left: if reduced_motion {
                0
            } else if compact {
                6
            } else {
                12
            },
        }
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
        if self.row_count == self.row_limit {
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
                let Some(motion) = cascade_callout_motion(
                    elapsed,
                    TRADE_POPUP_DURATION,
                    false,
                    layout.reduced_motion,
                ) else {
                    continue;
                };
                let spacing = dev.font_char_spacing.max(0.1);
                let key = spacing.to_bits();
                let prepared = match &mut popup.prepared_amount {
                    Some((cached, prepared)) if *cached == key => prepared,
                    slot => {
                        let amount = format!("+{}", crate::utils::format_trade_gold(popup.amount));
                        &slot
                            .insert((key, text.prepare_string(&amount, spacing, 0.0)))
                            .1
                    }
                };
                let rise = if layout.reduced_motion {
                    0.0
                } else {
                    13.0 * motion.rise_progress
                };
                render_reward_row_always(
                    text,
                    layout,
                    dev,
                    [anchor[0], anchor[1] - (24.0 + rise) * layout.sf],
                    Some((prepared, false)),
                    None,
                    motion.alpha,
                    0.82,
                    true,
                );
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
    text.push_rounded_rect(
        center,
        size,
        0.30,
        [0.035, 0.042, 0.048, alpha * 0.91],
        [color[0], color[1], color[2], alpha * 0.55],
        sf.max(1.0),
    );
}

fn cascade_callout_color(kind: CascadeCalloutKind, chain_step: u8) -> [f32; 4] {
    match kind {
        CascadeCalloutKind::Advance if chain_step < 3 => crate::rgb(103, 232, 249),
        CascadeCalloutKind::Advance | CascadeCalloutKind::Surge => crate::rgb(92, 232, 142),
        CascadeCalloutKind::Capture => GOLD_COLOR,
        CascadeCalloutKind::AttackStalled => crate::rgb(244, 155, 99),
        CascadeCalloutKind::AttackOrder => crate::rgb(221, 234, 248),
        CascadeCalloutKind::KillStreak | CascadeCalloutKind::MultiKill => match chain_step {
            0..=3 => crate::rgb(255, 215, 109),
            4..=6 => crate::rgb(255, 159, 96),
            _ => crate::rgb(255, 115, 127),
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
    if now < callout.start_time || layout.row_count == layout.row_limit {
        return;
    }
    let elapsed = now.duration_since(callout.start_time).as_secs_f32();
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
    let font_scale = dev.font_size_scale.max(0.1);
    let font_size = if emphatic { 17.5 } else { 14.0 } * font_scale * sf * motion.text_scale;
    let spacing = dev.font_char_spacing.max(0.1);
    let key = spacing.to_bits();
    let prepared = match &mut callout.prepared_label {
        Some((cached, prepared)) if *cached == key => prepared,
        slot => {
            &slot
                .insert((key, text.prepare_string(&callout.label, spacing, 0.0)))
                .1
        }
    };
    let measure = prepared.measure_at(font_size);
    let icon_size = if shield { 23.0 * sf } else { font_size * 0.95 };
    let icon_w = callout
        .icon
        .map_or(0.0, |_| icon_size * motion.icon_scale[0]);
    let icon_h = callout
        .icon
        .map_or(0.0, |_| icon_size * motion.icon_scale[1]);
    let gap = if callout.icon.is_some() && !callout.label.is_empty() {
        5.0 * sf
    } else {
        0.0
    };
    let width = icon_w + gap + measure.width;
    let size = [width + 16.0 * sf, icon_h.max(measure.height) + 10.0 * sf];
    let required = prepared
        .instance_count()
        .saturating_add(1 + usize::from(callout.icon.is_some()));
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
    let color = cascade_callout_color(callout.kind, callout.chain_step);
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
    draw_feedback_card(text, center, size, color, motion.alpha, sf);

    let left = center[0] - width * 0.5;
    if let Some(icon) = callout.icon {
        let icon_center = [left + icon_w * 0.5, center[1]];
        let tint = [
            1.0,
            1.0 - 0.04 * motion.flash,
            1.0 - 0.16 * motion.flash,
            motion.alpha,
        ];
        let outline = dev_emoji_outline(dev, sf, [0.0, 0.0, 0.0, motion.alpha]);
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
        let text_color = [
            color[0] + (1.0 - color[0]) * motion.flash,
            color[1] + (1.0 - color[1]) * motion.flash,
            color[2] + (1.0 - color[2]) * motion.flash,
            motion.alpha,
        ];
        let _ = text.push_prepared_text(
            prepared,
            [
                left + icon_w + gap,
                feedback_baseline(prepared, font_size, center[1]),
            ],
            font_size,
            text_color,
            dev_text_style(dev, sf, [0.0, 0.0, 0.0, motion.alpha]),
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
                let marker =
                    ui.transport_target_markers
                        .entry(fleet.id)
                        .or_insert(TransportTargetMarker {
                            tile_idx,
                            eta_seconds: None,
                            eta_text: String::new(),
                            start_time: now,
                            fade_out_at: None,
                        });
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
        text.push_landing_beacon(
            center_px,
            25.0 * sf,
            rotation,
            [player_rgb[0], player_rgb[1], player_rgb[2], alpha],
        );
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

fn render_death_nameplate(
    text: &mut TextRenderer,
    animation: &mut DeathNameplateAnimation,
    anchor: [f32; 2],
    layout: &mut FeedbackLayout,
    dev: &DevConfig,
    avatars: &AvatarSlots,
    now: Instant,
) {
    if layout.row_count == layout.row_limit {
        return;
    }
    let sf = layout.sf;
    let stack_y = layout.combat_stack_y(anchor[1]);
    let elapsed = now
        .saturating_duration_since(animation.start_time)
        .as_secs_f32();
    prepare_death_nameplate_text(text, animation, dev.font_char_spacing.max(0.1));
    if let Some((_, eased, alpha)) = death_animation(elapsed)
        && alpha > 0.02
    {
        let status_color = match animation.icon {
            NameplateStatusSprite::Radiation => GOLD_COLOR,
            NameplateStatusSprite::Boat => crate::rgb(124, 226, 242),
            _ => animation.color.map(|channel| channel.max(0.42)),
        };
        let base_font = 16.0 * dev.font_size_scale.max(0.1) * sf;
        let natural_width = animation.prepared_name.measure_at(base_font).width;
        let font_size = base_font * (layout.screen[0] * 0.72 / natural_width.max(1.0)).min(1.0);
        let measure = animation.prepared_name.measure_at(font_size);
        let avatar_size = 20.0 * sf;
        let icon_size = 15.0 * sf;
        let stack_width = measure.width.max(avatar_size);
        let width = icon_size + stack_width + 6.0 * sf;
        let size = [width + 16.0 * sf, avatar_size + measure.height + 13.0 * sf];
        let required = animation.prepared_name.instance_count().saturating_add(3);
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
                push_feedback_ring(text, anchor, status_color, 31.0, elapsed / 0.48, sf);
            }
            draw_feedback_card(text, center, size, status_color, alpha, sf);
            let left = center[0] - width * 0.5;
            text.push_icon(
                animation.icon,
                [left + icon_size * 0.5, center[1]],
                icon_size * 0.5,
                [1.0, 1.0, 1.0, alpha],
                dev_emoji_outline(dev, sf, [0.0, 0.0, 0.0, alpha]),
            );
            let name_x = left + icon_size + 6.0 * sf + stack_width * 0.5;
            let top = center[1] - size[1] * 0.5 + 5.0 * sf;
            let avatar = crate::render::world::nameplates::prepare_death_avatar(
                text,
                avatars,
                &animation.avatar,
                [name_x, top + avatar_size * 0.5],
                avatar_size * 0.5,
            );
            crate::render::world::nameplates::paint_prepared_avatar(text, avatar, alpha);
            let name_y = top + avatar_size + 3.0 * sf + measure.height * 0.5;
            let _ = text.push_prepared_text(
                &animation.prepared_name,
                [
                    name_x - measure.width * 0.5,
                    feedback_baseline(&animation.prepared_name, font_size, name_y),
                ],
                font_size,
                [0.97, 0.95, 0.91, alpha],
                dev_text_style(dev, sf, [0.0, 0.0, 0.0, alpha]),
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
            [anchor[0], stack_y + (23.0 - rise) * sf],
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
    let font_size = 16.0 * dev.font_size_scale.max(0.1) * scale * sf;
    let icon_size = 16.0 * scale * sf;
    let gap = 4.0 * sf;
    let assist = gold.is_some_and(|(_, is_assist)| is_assist);
    let loss_gap = if gold.is_some() && casualties.is_some() {
        9.0 * sf
    } else {
        0.0
    };
    let mut width = if assist { icon_size + gap } else { 0.0 } + loss_gap;
    let mut height = icon_size;
    let mut required = 1 + usize::from(assist);
    let entries = [
        (
            gold.map(|(amount, _)| amount),
            NameplateStatusSprite::Gold,
            GOLD_COLOR,
        ),
        (casualties, NameplateStatusSprite::Troops, LOSS_COLOR),
    ];
    for (amount, _, _) in entries {
        if let Some(amount) = amount {
            let measure = amount.measure_at(font_size);
            width += icon_size + gap + measure.width;
            height = height.max(measure.height);
            required = required.saturating_add(amount.instance_count().saturating_add(1));
        }
    }
    if text.remaining_instance_capacity() < required {
        return;
    }
    let size = [width + 16.0 * sf, height + 9.0 * sf];
    let Some(center) = (if always_visible {
        layout.clamp_to_screen(anchor, size)
    } else {
        layout.place(anchor, size)
    }) else {
        return;
    };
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
    let style = dev_text_style(dev, sf, [0.0, 0.0, 0.0, alpha]);
    for (amount, icon, color) in entries {
        let Some(amount) = amount else {
            continue;
        };
        let icon_center = [left + icon_size * 0.5, center[1]];
        let tint = [color[0], color[1], color[2], alpha];
        if icon == NameplateStatusSprite::Gold
            && let Some(coin_uv) = text.avatar_uv(AVATAR_GOLD_SLOT)
        {
            text.push_sprite(icon_center, [icon_size; 2], coin_uv, [1.0, 1.0, 1.0, alpha]);
        } else {
            text.push_status_sprite(icon, icon_center, icon_size, [1.0, 1.0, 1.0, alpha]);
        }
        left += icon_size + gap;
        let _ = text.push_prepared_text(
            amount,
            [left, feedback_baseline(amount, font_size, center[1])],
            font_size,
            tint,
            style,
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
        let amount = format!("+{}", crate::utils::format_number(reward.amount));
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
    let zoom_scaled = (input.camera_zoom / sf).max(0.0).min(1.0);
    let screen_w = input.screen_w / sf;
    let screen_h = input.screen_h / sf;

    ui.click_markers.retain(|marker| {
        let elapsed = now.duration_since(marker.start_time).as_secs_f32();
        let duration = match marker.kind {
            crate::app::ClickMarkerKind::Generic => CLICK_MARKER_DURATION,
            crate::app::ClickMarkerKind::TransportOrder => NAVAL_ORDER_MARKER_DURATION,
        };
        if elapsed >= duration {
            return false;
        }

        let t = (elapsed / duration).clamp(0.0, 1.0);
        let center = world_to_screen(marker.world_x, marker.world_y, input, sf);
        if center[0] < -80.0
            || center[0] > screen_w + 80.0
            || center[1] < -80.0
            || center[1] > screen_h + 80.0
        {
            return true;
        }

        let center = [center[0] * sf, center[1] * sf];
        match marker.kind {
            crate::app::ClickMarkerKind::Generic => {
                let color = [1.0, 1.0, 1.0, (1.0 - t) * 200.0 / 255.0];
                text.push_ring(center, 24.0 * t * zoom_scaled * sf, color, 1.5 * sf);
                text.push_cross(center, 4.0 * zoom_scaled * (1.0 - t) * sf, color, 1.0 * sf);
            }
            crate::app::ClickMarkerKind::TransportOrder => {
                let color = [0.28, 0.88, 1.0, (1.0 - t) * 0.95];
                text.push_ring(center, 34.0 * t * zoom_scaled * sf, color, 2.2 * sf);
                text.push_cross(center, 5.0 * zoom_scaled * (1.0 - t) * sf, color, 1.5 * sf);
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
    layout: &FeedbackLayout,
    sf: f32,
    now: Instant,
) {
    if !dev.vfx_attack_badges {
        ui.attack_badge_labels.clear();
        ui.attack_badge_active_ids.clear();
        ui.attack_badge_cache_tick = None;
        return;
    }

    let style_key = [
        dev.font_size_scale.to_bits(),
        dev.font_char_spacing.to_bits(),
    ];
    if ui.attack_badge_style_key != Some(style_key) {
        ui.attack_badge_labels.clear();
        ui.attack_badge_style_key = Some(style_key);
    }
    if ui.attack_badge_cache_tick != Some(snapshot.tick) {
        ui.attack_badge_active_ids.clear();
        ui.attack_badge_active_ids
            .extend(snapshot.attacks.iter().map(|attack| attack.id));
        let active_ids = &ui.attack_badge_active_ids;
        ui.attack_badge_labels
            .retain(|id, _| active_ids.contains(id));
        ui.attack_badge_cache_tick = Some(snapshot.tick);
    }

    let my_id = sim.my_player_id.unwrap_or(ui.app.hud_state.my_player_id);
    let sf = sf.max(0.01);
    let font_size = ATTACK_BADGE_FONT_SIZE * dev.font_size_scale.max(0.1);
    let char_spacing = dev.font_char_spacing.max(0.1);
    let screen_w = input.screen_w / sf;
    let screen_h = input.screen_h / sf;
    let text_style = dev_text_style(dev, sf, [0.0, 0.0, 0.0, 0.9]);
    let emoji_outline = dev_emoji_outline(dev, sf, [0.0, 0.0, 0.0, 0.9]);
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

        let screen = world_to_screen(attack.front_cx + 0.5, attack.front_cy + 0.5, input, sf);
        if screen[0] < -horizontal_cull_margin
            || screen[0] > screen_w + horizontal_cull_margin
            || screen[1] < -40.0
            || screen[1] > screen_h + 40.0
        {
            continue;
        }

        let needs_update = ui.attack_badge_labels.get(&attack.id).is_none_or(|entry| {
            (entry.troops - attack.troops).abs() > 0.0001
                && now.duration_since(entry.last_update).as_secs_f32() >= ATTACK_BADGE_UPDATE_SECS
        });
        if needs_update {
            let label = crate::utils::format_number(attack.troops);
            let measure = text.measure_string(&label, font_size * sf, char_spacing);
            ui.attack_badge_labels.insert(
                attack.id,
                crate::app::AttackBadgeLabel {
                    troops: attack.troops,
                    text: label,
                    width: measure.width / sf,
                    height: measure.height / sf,
                    last_update: now,
                },
            );
        }

        let Some(entry) = ui.attack_badge_labels.get(&attack.id) else {
            continue;
        };
        let icon_size = font_size;
        let gap = 3.0;
        let troop_row_width = icon_size + gap + entry.width;
        let row_height = icon_size.max(entry.height);
        let total_height = icon_size + gap + row_height;
        let row_left = screen[0] - troop_row_width * 0.5;
        let avatar_top = screen[1] - total_height * 0.5;
        let row_top = avatar_top + icon_size + gap;
        if row_left < 0.0
            || row_left + troop_row_width > screen_w
            || avatar_top < 0.0
            || row_top + row_height > screen_h
            || layout.overlaps([
                row_left * sf,
                avatar_top * sf,
                (row_left + troop_row_width) * sf,
                (row_top + row_height) * sf,
            ])
        {
            continue;
        }

        let required = attack_badge_instance_requirement(&entry.text);
        if text.remaining_instance_capacity() < required {
            continue;
        }

        let attacker = snapshot
            .players
            .iter()
            .find(|player| player.id == attacker_id);
        crate::render::world::nameplates::paint_attack_badge_avatar(
            text,
            avatars,
            attacker,
            [screen[0] * sf, (avatar_top + icon_size * 0.5) * sf],
            icon_size * sf,
        );

        text.push_troop_icon(
            [
                (row_left + icon_size * 0.5) * sf,
                (row_top + row_height * 0.5) * sf,
            ],
            icon_size * 0.5 * sf,
            1.0,
            emoji_outline,
        );
        text.push_string(
            &entry.text,
            [
                (row_left + icon_size + gap) * sf,
                (row_top + (row_height - entry.height) * 0.5 + entry.height * 0.85) * sf,
            ],
            font_size * sf,
            text_color,
            text_style,
            (0.0, char_spacing),
        );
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
