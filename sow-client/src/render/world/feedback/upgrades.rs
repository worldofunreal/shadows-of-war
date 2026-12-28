use super::{
    FeedbackLayout, MAX_FEEDBACK_ROWS, compact_feedback, transport_eta_baseline_offset_unit,
};
use crate::app::{InputState, MapContextMenuView, SimState, UiState};
use crate::render::dev_feedback_text_style;
use crate::render::gpu::{TextPaintStyle, TextRenderer, building_sprite_uv};
use crate::render::world::overlays::{
    ActiveWorkEntry, building_lod, building_screen_anchor_bottom_with_lod, construction_progress,
};
use crate::theme::dev_config::DevConfig;
use sow_core::game::{BuildingKind, CityArsenalKind};
use sow_core::protocol::{BuildingSnapshot, SimSnapshot};
use sow_render::text::{NameplateStatusSprite, PreparedText};
use std::collections::VecDeque;
use std::fmt::Write as _;
use web_time::Instant;

const SPAM_THRESHOLD: usize = 5;
const MAX_WAITING: usize = 8;
const WAIT_SECS: f32 = 3.0;
const ENTER_SECS: f32 = 0.14;
const HOLD_SECS: f32 = 1.1;
const EXIT_SECS: f32 = 0.18;
const TOAST_SECS: f32 = ENTER_SECS + HOLD_SECS + EXIT_SECS;
const GOLD: [f32; 4] = [1.0, 0.73, 0.30, 1.0];

/// Fixed work cap keeps candidate ranking and GPU submissions bounded at readable zooms.
const MAX_PROGRESS_BARS_VISIBLE: usize = 32;
const PROGRESS_BAR_SIZE: [f32; 2] = [132.0, 26.0];
const PROGRESS_ICON_SIZE: f32 = 40.0;
const WORK_FILL: [f32; 3] = [1.0, 0.56, 0.10];
/// A captured building on its way back to full output.
const RECOVERY_FILL: [f32; 3] = [0.86, 0.24, 0.20];
const PROGRESS_ICON_OFFSET_X: f32 = -51.0;
const TOAST_ICON_SIZE: f32 = 38.0;
const TOAST_ICON_OFFSET_X: f32 = -26.0;
const PROGRESS_TRACK_UV: [f32; 4] = [29.0 / 132.0, 4.0 / 26.0, 128.0 / 132.0, 22.0 / 26.0];
const PROGRESS_TRACK_RADIUS: f32 = 4.5;
const PROGRESS_TEXT_OFFSET_X: f32 = 12.5;
const PROGRESS_TEXT_FONT_SIZE: f32 = 11.5;

#[derive(Default)]
pub(crate) struct UpgradeFeedback {
    waiting: VecDeque<Notice>,
    showing: Vec<Toast>,
    bars: Vec<ActiveBar>,
    scratch_candidates: Vec<CandidateWork>,
}

impl UpgradeFeedback {
    pub(crate) fn clear(&mut self) {
        self.waiting.clear();
        self.showing.clear();
        self.bars.clear();
        self.scratch_candidates.clear();
    }

    fn enqueue(&mut self, item: Notice, limit: usize) {
        if let Some(cell) = item.cell
            && let Some(group) = self
                .waiting
                .iter_mut()
                .rev()
                .take_while(|group| group.created == item.created)
                .find(|group| group.cell == Some(cell))
        {
            group.count = group.count.saturating_add(1);
        } else if self.waiting.len() < limit {
            self.waiting.push_back(item);
        } else if let Some(overflow) = self.waiting.back_mut() {
            overflow.merge_overflow(item);
        }
    }

    fn expire_waiting(&mut self, now: Instant) {
        self.waiting
            .retain(|notice| age(now, notice.created) < WAIT_SECS);
    }

    // Once admitted a toast keeps its anchor and finishes its animation under
    // higher priority feedback, even if the camera brings the cards together.
    pub(super) fn render_toasts(
        &mut self,
        text: &mut TextRenderer,
        input: &InputState,
        dev: &DevConfig,
        layout: &FeedbackLayout,
        now: Instant,
    ) {
        if self.showing.is_empty() {
            return;
        }
        let sf = layout.sf;
        let size = toast_size(sf);
        let style = label_style(dev, sf);
        self.showing
            .retain(|toast| age(now, toast.started) < TOAST_SECS);
        for toast in &mut self.showing {
            toast.screen = None;
        }
        for toast in self.showing.iter_mut().take(layout.row_limit) {
            if text.remaining_instance_capacity() < toast.label.instance_count() + 2 {
                break;
            }
            let [x, y] = input.world_to_screen(toast.world);
            toast.screen = layout.clamp_to_screen([x, y - toast.offset * sf], size);
            if let Some(center) = toast.screen {
                draw_toast(toast, text, layout, style, center, now);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Notice {
    world: [f32; 2],
    cell: Option<[i32; 2]>,
    kind: BuildingKind,
    level: u8,
    count: u32,
    created: Instant,
}

impl Notice {
    fn merge_overflow(&mut self, other: Self) {
        self.count = self.count.saturating_add(other.count);
        self.cell = None;
        self.created = self.created.min(other.created);
    }
}

/// Camera and density are sampled once for the starts in an accepted snapshot.
pub(crate) struct UpgradeBurst {
    map_w: u32,
    bounds: ([f32; 2], [f32; 2]),
    scale: f32,
    slots: usize,
    now: Instant,
    grouped: Option<bool>,
}

impl UpgradeBurst {
    pub(crate) fn new(input: &InputState, map_w: u32, now: Instant) -> Self {
        let scale = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
        Self {
            map_w: map_w.max(1),
            bounds: input.world_bounds_for_screen([0.0; 2], [input.screen_w, input.screen_h]),
            scale,
            slots: if compact_feedback(input, scale) {
                4
            } else {
                MAX_FEEDBACK_ROWS
            },
            now,
            grouped: None,
        }
    }

    fn visible_anchor(
        &self,
        building: &BuildingSnapshot,
        input: &InputState,
    ) -> Option<([f32; 2], [f32; 2])> {
        let world = crate::render::world::overlays::building_world_center(
            building.kind,
            building.tile_idx,
            self.map_w,
        );
        let ([left, top], [right, bottom]) = self.bounds;
        if world[0] < left || world[0] > right || world[1] < top || world[1] > bottom {
            return None;
        }
        let [x, y] = input.world_to_screen(world);
        (x >= 0.0 && x <= input.screen_w && y >= 0.0 && y <= input.screen_h)
            .then_some((world, [x, y]))
    }

    pub(crate) fn record(
        &mut self,
        feedback: &mut UpgradeFeedback,
        building: &BuildingSnapshot,
        snapshot: &SimSnapshot,
        input: &InputState,
    ) {
        let Some((world, [x, y])) = self.visible_anchor(building, input) else {
            return;
        };
        let grouped = if let Some(grouped) = self.grouped {
            grouped
        } else {
            feedback.expire_waiting(self.now);
            let grouped = snapshot
                .buildings
                .iter()
                .filter(|b| {
                    b.owner_id == building.owner_id
                        && b.under_construction
                        && b.level > 1
                        && self.visible_anchor(b, input).is_some()
                })
                .take(SPAM_THRESHOLD)
                .count()
                == SPAM_THRESHOLD;
            self.grouped = Some(grouped);
            grouped
        };
        let cell = grouped.then(|| {
            [
                (x / (self.scale * 144.0)) as i32,
                (y / (self.scale * 64.0)) as i32,
            ]
        });
        let free = self.slots.saturating_sub(feedback.showing.len());
        feedback.enqueue(
            Notice {
                world,
                cell,
                kind: building.kind,
                level: building.level,
                count: 1,
                created: self.now,
            },
            free + MAX_WAITING,
        );
    }
}

struct Toast {
    world: [f32; 2],
    icon: Icon,
    label: PreparedText,
    baseline_offset_unit: f32,
    started: Instant,
    offset: f32,
    screen: Option<[f32; 2]>,
}

#[derive(Clone, Copy)]
enum Icon {
    Building([f32; 4]),
    Status(NameplateStatusSprite),
}

impl Icon {
    fn building(kind: BuildingKind, level: u8) -> Self {
        building_sprite_uv(kind, level)
            .map_or(Self::Status(NameplateStatusSprite::ArrowUp), Self::Building)
    }

    fn draw(self, text: &mut TextRenderer, pos: [f32; 2], size: f32, alpha: f32) {
        let tint = [1.0, 1.0, 1.0, alpha];
        match self {
            Self::Building(uv) => text.push_building_sprite(pos, [size; 2], uv, tint),
            Self::Status(sprite) => text.push_status_sprite(sprite, pos, size, tint),
        }
    }
}

#[inline]
fn age(now: Instant, then: Instant) -> f32 {
    now.saturating_duration_since(then).as_secs_f32()
}

#[inline]
fn ease_out(t: f32) -> f32 {
    let remaining = 1.0 - t.clamp(0.0, 1.0);
    1.0 - remaining * remaining
}

#[inline]
fn toast_size(sf: f32) -> [f32; 2] {
    [80.0 * sf, 24.0 * sf]
}

fn draw_upgrade_card(
    text: &mut TextRenderer,
    center: [f32; 2],
    size: [f32; 2],
    accent: [f32; 4],
    alpha: f32,
    outline_thickness: f32,
) {
    text.push_rounded_rect(
        center,
        size,
        0.30,
        [0.012, 0.014, 0.019, alpha * 0.97],
        [accent[0], accent[1], accent[2], alpha * 0.72],
        outline_thickness,
    );
}

fn label_style(dev: &DevConfig, sf: f32) -> TextPaintStyle {
    dev_feedback_text_style(dev, sf, [0.05, 0.035, 0.02, 0.8])
}

fn bar_label_style(sf: f32, alpha: f32) -> TextPaintStyle {
    TextPaintStyle {
        face_dilate: 0.04,
        outline: sow_render::text::OutlineStyle {
            color: [0.03, 0.02, 0.01, 0.82 * alpha],
            thickness: (1.0 * sf).max(0.9),
            shadow_y: 0.45 * sf,
            ..sow_render::text::OutlineStyle::default()
        },
        underlay_softness: 0.2,
    }
}

fn draw_toast(
    toast: &Toast,
    text: &mut TextRenderer,
    layout: &FeedbackLayout,
    mut style: TextPaintStyle,
    mut center: [f32; 2],
    now: Instant,
) {
    let elapsed = age(now, toast.started);
    let entry = ease_out(elapsed / ENTER_SECS);
    let exit = ((elapsed - ENTER_SECS - HOLD_SECS) / EXIT_SECS).clamp(0.0, 1.0);
    let alpha = entry * (1.0 - exit);
    let sf = layout.sf;
    if !layout.reduced_motion {
        center[1] += (5.0 * (1.0 - entry) - 5.0 * exit) * sf;
    }
    draw_upgrade_card(text, center, toast_size(sf), GOLD, alpha, sf.max(1.0));
    toast.icon.draw(
        text,
        [center[0] + TOAST_ICON_OFFSET_X * sf, center[1]],
        TOAST_ICON_SIZE * sf,
        alpha,
    );
    style.outline.color[3] *= alpha;
    let font_size = 12.0 * sf;
    let _ = text.push_prepared_text(
        &toast.label,
        [
            center[0] + 9.0 * sf,
            center[1] + toast.baseline_offset_unit * font_size,
        ],
        font_size,
        [1.0, 0.96, 0.85, alpha],
        style,
    );
}

fn admit_toasts(
    feedback: &mut UpgradeFeedback,
    text: &mut TextRenderer,
    input: &InputState,
    layout: &mut FeedbackLayout,
    now: Instant,
) {
    if feedback.waiting.is_empty() {
        return;
    }
    let sf = layout.sf;
    let size = toast_size(sf);
    for toast in &feedback.showing {
        if let Some(center) = toast.screen {
            layout.place(center, size);
        }
    }

    feedback.expire_waiting(now);
    let mut idx = 0;
    while idx < feedback.waiting.len()
        && feedback.showing.len() < layout.row_limit
        && layout.has_badge_room()
        && text.remaining_instance_capacity() >= 13
    {
        let notice = feedback.waiting[idx];
        let [x, y] = input.world_to_screen(notice.world);
        if x < 0.0 || x > input.screen_w || y < 0.0 || y > input.screen_h {
            idx += 1;
            continue;
        }
        let Some(offset) = [24.0, 56.0, 88.0, 120.0]
            .into_iter()
            .find(|&offset| layout.place([x, y - offset * sf], size).is_some())
        else {
            idx += 1;
            continue;
        };
        feedback.waiting.remove(idx);
        let (icon, label) = if notice.count == 1 {
            (
                Icon::building(notice.kind, notice.level),
                format!("Lv.{}", notice.level),
            )
        } else {
            (
                Icon::Status(NameplateStatusSprite::ArrowUp),
                format!("×{}", notice.count),
            )
        };
        let baseline_offset_unit =
            transport_eta_baseline_offset_unit(&text.font_atlas_desc, &label);
        feedback.showing.push(Toast {
            world: notice.world,
            icon,
            label: text.prepare_string(&label, 1.0, 0.5),
            baseline_offset_unit,
            started: now,
            offset,
            screen: None,
        });
    }
    while feedback.waiting.len() > MAX_WAITING {
        let other = feedback.waiting.pop_back().expect("excess pending toast");
        feedback
            .waiting
            .back_mut()
            .expect("waiting toast")
            .merge_overflow(other);
    }
}

#[derive(Clone, Copy)]
struct Progress {
    id: u64,
    icon: Icon,
    seconds: u32,
    ratio: f32,
    /// Track fill: gold for paid work, `RECOVERY_FILL` for a captured building.
    fill: [f32; 3],
}

#[derive(Clone, Copy)]
struct CandidateWork {
    priority: u8,
    dist_sq: f32,
    id: u64,
    entry: ActiveWorkEntry,
}

impl CandidateWork {
    #[inline]
    fn cmp_rank(&self, other: &Self) -> std::cmp::Ordering {
        other
            .priority
            .cmp(&self.priority)
            .then_with(|| self.dist_sq.total_cmp(&other.dist_sq))
            .then_with(|| self.id.cmp(&other.id))
    }
}

struct ActiveBar {
    progress: Progress,
    center: [f32; 2],
    focused: bool,
    label: PreparedText,
    baseline_offset_unit: f32,
    visibility: f32,
    updated: Instant,
    active: bool,
}

fn prepare_bar_label(text: &TextRenderer, seconds: u32) -> (PreparedText, f32) {
    let mut buf = String::with_capacity(8);
    let _ = write!(&mut buf, "{seconds}s");
    let prepared = text.prepare_string(&buf, 1.1, 0.5);
    let baseline_offset_unit = transport_eta_baseline_offset_unit(&text.font_atlas_desc, &buf);
    (prepared, baseline_offset_unit)
}

fn resolve_progress(
    entry: ActiveWorkEntry,
    snapshot: &SimSnapshot,
    owner: u16,
    sim: &SimState,
    alpha_t: f32,
) -> Option<Progress> {
    let building = match snapshot.buildings.get(entry.building_idx) {
        Some(b) if b.id == entry.id => b,
        _ => {
            let idx = snapshot
                .buildings
                .binary_search_by_key(&entry.id, |b| b.id)
                .ok()?;
            &snapshot.buildings[idx]
        }
    };
    if building.owner_id != owner {
        return None;
    }
    if entry.recovering {
        let engine = sim.engine.as_ref()?;
        let captured = engine.recovering_building(entry.id)?;
        let tick = engine.state.tick;
        return Some(Progress {
            id: entry.id,
            icon: Icon::building(building.kind, building.level),
            seconds: captured.seconds_left(tick),
            ratio: captured.progress(tick) as f32,
            fill: RECOVERY_FILL,
        });
    }
    let (icon, ticks, ratio) = if building.under_construction {
        let ratio = construction_progress(
            building.kind,
            building.active_level(),
            building.reserved_level(),
            building.ticks_until_complete,
            sim.config.tutorial,
        )?;
        let next_ratio = construction_progress(
            building.kind,
            building.active_level(),
            building.reserved_level(),
            building.ticks_until_complete.saturating_sub(1),
            sim.config.tutorial,
        )
        .unwrap_or(1.0);
        (
            // `level` is this in-flight step; `reserved_level()` may be a later queued target.
            Icon::building(building.kind, building.level),
            building.ticks_until_complete,
            (ratio + (next_ratio - ratio) * alpha_t).clamp(0.0, 1.0),
        )
    } else {
        let job = building
            .warship_queue
            .first()
            .copied()
            .or(building.arsenal_build)?;
        let sprite = match job.kind {
            CityArsenalKind::Warship => NameplateStatusSprite::Boat,
            CityArsenalKind::Nuke => NameplateStatusSprite::Radiation,
            CityArsenalKind::AntiNuke => NameplateStatusSprite::Shield,
        };
        let remaining = (job.ticks_until_complete as f32 - alpha_t).max(0.0);
        (
            Icon::Status(sprite),
            job.ticks_until_complete,
            (1.0 - remaining / job.total_ticks.max(1) as f32).clamp(0.0, 1.0),
        )
    };
    let remaining_ticks = (ticks as f32 - alpha_t).max(0.0);
    let seconds = (f64::from(remaining_ticks) * f64::from(sim.config.tick_rate_ms) / 1000.0)
        .ceil()
        .max(1.0) as u32;
    Some(Progress {
        id: entry.id,
        icon,
        seconds,
        ratio,
        fill: WORK_FILL,
    })
}

#[inline]
fn try_place_bar(
    entry: ActiveWorkEntry,
    must_show: bool,
    lod: crate::render::world::overlays::BuildingLod,
    zoom_scaled: f32,
    input: &InputState,
    layout: &mut FeedbackLayout,
    size: [f32; 2],
) -> Option<[f32; 2]> {
    let sf = layout.sf;
    let [x, y] = building_screen_anchor_bottom_with_lod(
        entry.bx,
        entry.by,
        entry.anchor_kind,
        entry.anchor_level,
        lod,
        zoom_scaled,
        input,
        sf,
    );
    let anchor = [x * sf, (y + PROGRESS_BAR_SIZE[1] * 0.5 + 1.0) * sf];
    let side_offset = size[0] * 0.5 + 6.0 * sf;
    let candidates = [
        anchor,
        [anchor[0], anchor[1] - size[1] - 6.0 * sf],
        [anchor[0] + side_offset, anchor[1]],
        [anchor[0] - side_offset, anchor[1]],
    ];
    let placed = candidates
        .into_iter()
        .find_map(|candidate| layout.place_progress_bar(candidate, size));
    if must_show {
        placed.or_else(|| layout.clamp_to_screen(anchor, size))
    } else {
        placed
    }
}

fn upsert_bar(
    bars: &mut Vec<ActiveBar>,
    text: &TextRenderer,
    progress: Progress,
    center: [f32; 2],
    focused: bool,
    reduced_motion: bool,
    now: Instant,
) {
    if let Some(bar) = bars.iter_mut().find(|bar| bar.progress.id == progress.id) {
        let dt = age(now, bar.updated);
        bar.updated = now;
        if progress.seconds != bar.progress.seconds {
            let (label, baseline_offset_unit) = prepare_bar_label(text, progress.seconds);
            bar.label = label;
            bar.baseline_offset_unit = baseline_offset_unit;
        }
        bar.progress = progress;
        bar.center = center;
        bar.focused = focused;
        bar.active = true;
        bar.visibility = if reduced_motion {
            1.0
        } else {
            (bar.visibility + dt / ENTER_SECS).min(1.0)
        };
    } else {
        let (label, baseline_offset_unit) = prepare_bar_label(text, progress.seconds);
        bars.push(ActiveBar {
            progress,
            center,
            focused,
            label,
            baseline_offset_unit,
            visibility: if reduced_motion {
                1.0
            } else {
                (0.016 / ENTER_SECS).min(1.0)
            },
            updated: now,
            active: true,
        });
    }
}

fn draw_bar(
    bar: &ActiveBar,
    text: &mut TextRenderer,
    sf: f32,
    size: [f32; 2],
    accent: [f32; 4],
    reduced_motion: bool,
) {
    let alpha = ease_out(bar.visibility);
    if alpha <= 0.001 || text.remaining_instance_capacity() < bar.label.instance_count() + 3 {
        return;
    }
    let mut center = bar.center;
    if !reduced_motion {
        center[1] += 3.5 * sf * (1.0 - alpha);
    }
    let p = bar.progress;
    let border_px = (1.0 * sf).max(0.8);
    let accent_color = [accent[0], accent[1], accent[2], alpha];
    // Use the existing rounded-rect and rect primitives for the progress track. These are the
    // same GPU text pipeline used by the visible feedback cards, so this stays independent of
    // the custom progress-bar shader dispatch.
    draw_upgrade_card(
        text,
        center,
        size,
        accent_color,
        alpha,
        (if bar.focused { 1.35 } else { 1.0 }) * sf,
    );
    let track_size = [
        (PROGRESS_TRACK_UV[2] - PROGRESS_TRACK_UV[0]) * size[0],
        (PROGRESS_TRACK_UV[3] - PROGRESS_TRACK_UV[1]) * size[1],
    ];
    let track_center = [
        center[0] + ((PROGRESS_TRACK_UV[0] + PROGRESS_TRACK_UV[2]) * 0.5 - 0.5) * size[0],
        center[1] + ((PROGRESS_TRACK_UV[1] + PROGRESS_TRACK_UV[3]) * 0.5 - 0.5) * size[1],
    ];
    let track_radius = (PROGRESS_TRACK_RADIUS * sf / track_size[1].max(1.0)).clamp(0.0, 0.5);
    text.push_rounded_rect(
        track_center,
        track_size,
        track_radius,
        [0.006, 0.008, 0.012, alpha],
        [0.24, 0.15, 0.05, alpha],
        border_px,
    );
    let fill_width = (track_size[0] - 2.0 * border_px).max(0.0) * p.ratio.clamp(0.0, 1.0);
    if fill_width > 0.5 * sf && text.remaining_instance_capacity() > bar.label.instance_count() + 1
    {
        text.push_rounded_rect(
            [
                track_center[0] - track_size[0] * 0.5 + border_px + fill_width * 0.5,
                track_center[1],
            ],
            [fill_width, (track_size[1] - 2.0 * border_px).max(0.0)],
            track_radius,
            [p.fill[0], p.fill[1], p.fill[2], alpha],
            [1.0, 0.82, 0.46, alpha * 0.55],
            (0.5 * sf).max(0.5),
        );
    }
    p.icon.draw(
        text,
        [center[0] + PROGRESS_ICON_OFFSET_X * sf, center[1]],
        PROGRESS_ICON_SIZE * sf,
        alpha,
    );
    let font_size = PROGRESS_TEXT_FONT_SIZE * sf;
    let _ = text.push_prepared_text(
        &bar.label,
        [
            center[0] + PROGRESS_TEXT_OFFSET_X * sf,
            center[1] + bar.baseline_offset_unit * font_size,
        ],
        font_size,
        [1.0, 0.98, 0.92, alpha],
        bar_label_style(sf, alpha),
    );
}

pub(super) fn render(
    text: &mut TextRenderer,
    snapshot: &SimSnapshot,
    sim: &SimState,
    ui: &mut UiState,
    input: &InputState,
    dev: &DevConfig,
    layout: &mut FeedbackLayout,
    now: Instant,
    linear_alpha: f32,
) {
    let sf = layout.sf;
    let zoom_scaled = input.camera_zoom / sf;
    let owner = sim.my_player_id.unwrap_or(ui.app.hud_state.my_player_id);
    let selected_tile = input
        .map_context_menu
        .filter(|m| m.view == MapContextMenuView::BuildingDetails)
        .map(|m| m.tile_idx);
    let hovered_tile = ui.hovered_building.map(|(tile, _)| tile);
    let alpha_t = linear_alpha.clamp(0.0, 1.0);
    let accent = snapshot
        .players
        .iter()
        .find(|player| player.id == owner)
        .map(crate::render::world::nameplates::player_color)
        .unwrap_or(GOLD);
    let lod = building_lod(
        zoom_scaled,
        input,
        sf,
        dev,
        ui.app.settings_state.graphics_quality,
    );
    let size = PROGRESS_BAR_SIZE.map(|axis| axis * sf);
    // Bars cover the building sprites: none while the tutorial asks to tap a building.
    let tap_target = ui.tutorial_active && ui.tutorial_building_glow.is_some();
    let show_bars = lod.shows_progress_bars() && !tap_target;
    let max_bars = if show_bars {
        MAX_PROGRESS_BARS_VISIBLE
    } else {
        0
    };

    let (view_min, view_max) = input.world_bounds_for_screen(
        [-140.0 * sf, -60.0 * sf],
        [input.screen_w + 140.0 * sf, input.screen_h + 100.0 * sf],
    );
    let center_wx = (view_min[0] + view_max[0]) * 0.5;
    let center_wy = (view_min[1] + view_max[1]) * 0.5;

    let cache = &ui.building_render_cache;
    let selected_entry = selected_tile
        .and_then(|tile| cache.work_entry_at_tile(tile))
        .filter(|entry| !entry.in_port_panel);
    let hovered_entry = hovered_tile
        .filter(|&tile| Some(tile) != selected_tile)
        .and_then(|tile| cache.work_entry_at_tile(tile))
        .filter(|entry| !entry.in_port_panel);

    let reduced_motion = layout.reduced_motion;
    let feedback = &mut ui.upgrade_feedback;
    for bar in &mut feedback.bars {
        bar.active = false;
    }

    let mut placed_count = 0usize;
    let mut selected_id = None;
    let mut hovered_id = None;

    for (focused_opt, id_slot) in [
        (selected_entry, &mut selected_id),
        (hovered_entry, &mut hovered_id),
    ] {
        let Some(entry) = focused_opt else {
            continue;
        };
        if placed_count >= max_bars {
            break;
        }
        let Some(progress) = resolve_progress(entry, snapshot, owner, sim, alpha_t) else {
            continue;
        };
        if let Some(center) = try_place_bar(entry, true, lod, zoom_scaled, input, layout, size) {
            *id_slot = Some(entry.id);
            upsert_bar(
                &mut feedback.bars,
                text,
                progress,
                center,
                true,
                reduced_motion,
                now,
            );
            placed_count += 1;
        }
    }

    let candidate_cap = max_bars;
    feedback.scratch_candidates.clear();
    if placed_count < max_bars {
        let mut worst: Option<(usize, CandidateWork)> = None;
        for &entry in cache.active_work() {
            // Its own color already shows the recovery; the seconds wait for a tap or hover.
            if entry.in_port_panel
                || entry.recovering
                || Some(entry.id) == selected_id
                || Some(entry.id) == hovered_id
                || entry.bx < view_min[0]
                || entry.bx > view_max[0]
                || entry.by < view_min[1]
                || entry.by > view_max[1]
            {
                continue;
            }
            let dx = entry.bx - center_wx;
            let dy = entry.by - center_wy;
            let candidate = CandidateWork {
                priority: entry.priority,
                dist_sq: dx * dx + dy * dy,
                id: entry.id,
                entry,
            };
            if feedback.scratch_candidates.len() < candidate_cap {
                feedback.scratch_candidates.push(candidate);
                if feedback.scratch_candidates.len() == candidate_cap {
                    worst = feedback
                        .scratch_candidates
                        .iter()
                        .copied()
                        .enumerate()
                        .max_by(|(_, a), (_, b)| a.cmp_rank(b));
                }
            } else if let Some((worst_idx, worst_cand)) = worst
                && candidate.cmp_rank(&worst_cand).is_lt()
            {
                feedback.scratch_candidates[worst_idx] = candidate;
                worst = feedback
                    .scratch_candidates
                    .iter()
                    .copied()
                    .enumerate()
                    .max_by(|(_, a), (_, b)| a.cmp_rank(b));
            }
        }
        feedback
            .scratch_candidates
            .sort_unstable_by(CandidateWork::cmp_rank);
        for candidate in &feedback.scratch_candidates {
            if placed_count >= max_bars {
                break;
            }
            let Some(progress) = resolve_progress(candidate.entry, snapshot, owner, sim, alpha_t)
            else {
                continue;
            };
            if let Some(center) = try_place_bar(
                candidate.entry,
                show_bars,
                lod,
                zoom_scaled,
                input,
                layout,
                size,
            ) {
                upsert_bar(
                    &mut feedback.bars,
                    text,
                    progress,
                    center,
                    false,
                    reduced_motion,
                    now,
                );
                placed_count += 1;
            }
        }
    }

    for bar in &mut feedback.bars {
        if !bar.active {
            if reduced_motion {
                bar.visibility = 0.0;
            } else {
                let dt = age(now, bar.updated);
                bar.updated = now;
                bar.visibility -= dt / EXIT_SECS;
            }
        }
    }
    feedback
        .bars
        .retain(|bar| bar.active || bar.visibility > 0.0);

    for bar in &feedback.bars {
        if !bar.focused {
            draw_bar(bar, text, sf, size, accent, reduced_motion);
        }
    }
    for bar in &feedback.bars {
        if bar.focused {
            draw_bar(bar, text, sf, size, accent, reduced_motion);
        }
    }

    admit_toasts(feedback, text, input, layout, now);
}
