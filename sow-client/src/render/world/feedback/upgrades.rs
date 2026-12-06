use super::{
    FeedbackLayout, MAX_FEEDBACK_ROWS, compact_feedback, draw_feedback_card,
    draw_feedback_card_with_outline,
};
use crate::app::{InputState, MapContextMenuView, SimState, UiState};
use crate::render::dev_feedback_text_style;
use crate::render::gpu::{TextPaintStyle, TextRenderer, building_sprite_uv};
use crate::render::world::overlays::{
    BuildingRenderCache, building_screen_anchor_bottom, building_visual_level,
    building_world_center, construction_progress,
};
use crate::theme::dev_config::DevConfig;
use sow_core::game::{BuildingKind, CityArsenalKind};
use sow_core::protocol::{BuildingSnapshot, SimSnapshot};
use sow_render::text::{NameplateStatusSprite, PreparedText};
use std::collections::VecDeque;
use web_time::Instant;

const SPAM_THRESHOLD: usize = 5;
const MAX_WAITING: usize = 8;
const WAIT_SECS: f32 = 3.0;
const ENTER_SECS: f32 = 0.14;
const HOLD_SECS: f32 = 1.1;
const EXIT_SECS: f32 = 0.18;
const TOAST_SECS: f32 = ENTER_SECS + HOLD_SECS + EXIT_SECS;
const GOLD: [f32; 4] = [1.0, 0.73, 0.30, 1.0];
const PROGRESS_TOAST_SIZE: [f32; 2] = [124.0, 40.0];
const PROGRESS_ICON_SIZE: f32 = 24.0;
const PROGRESS_TRACK_SIZE: [f32; 2] = [84.0, 12.0];
const PROGRESS_FILL_INSET: f32 = 2.0;
const PROGRESS_FILL_HEIGHT: f32 = 8.0;

#[derive(Default)]
pub(crate) struct UpgradeFeedback {
    waiting: VecDeque<Notice>,
    showing: Vec<Toast>,
    focus: Option<FocusBar>,
}

impl UpgradeFeedback {
    pub(crate) fn clear(&mut self) {
        self.waiting.clear();
        self.showing.clear();
        self.focus = None;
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
        let world = building_world_center(building.kind, building.tile_idx, self.map_w);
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

fn age(now: Instant, then: Instant) -> f32 {
    now.saturating_duration_since(then).as_secs_f32()
}

fn ease_out(t: f32) -> f32 {
    let remaining = 1.0 - t.clamp(0.0, 1.0);
    1.0 - remaining * remaining
}

fn toast_size(sf: f32) -> [f32; 2] {
    [80.0 * sf, 24.0 * sf]
}

fn label_style(dev: &DevConfig, sf: f32) -> TextPaintStyle {
    dev_feedback_text_style(dev, sf, [0.05, 0.035, 0.02, 0.8])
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
    draw_feedback_card(text, center, toast_size(sf), GOLD, alpha, sf);
    toast
        .icon
        .draw(text, [center[0] - 26.0 * sf, center[1]], 19.0 * sf, alpha);
    style.outline.color[3] *= alpha;
    let _ = text.push_prepared_text(
        &toast.label,
        [center[0] + 9.0 * sf, center[1]],
        12.0 * sf,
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
        && layout.row_count < layout.row_limit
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
        feedback.showing.push(Toast {
            world: notice.world,
            icon,
            label: text.prepare_string(&label, 1.0, 0.5),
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
    tile: u32,
    anchor_kind: BuildingKind,
    anchor_level: u8,
    icon: Icon,
    seconds: u32,
    ratio: f32,
    in_port_panel: bool,
}

fn progress_at(
    snapshot: &SimSnapshot,
    cache: &BuildingRenderCache,
    tile: u32,
    owner: u16,
    sim: &SimState,
    linear_alpha: f32,
) -> Option<Progress> {
    let id = cache.progress_building(tile)?;
    let building = &snapshot.buildings[snapshot
        .buildings
        .binary_search_by_key(&id, |b| b.id)
        .ok()?];
    if building.owner_id != owner {
        return None;
    }
    let (icon, ticks, ratio, in_port_panel) = if building.under_construction {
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
            ratio + (next_ratio - ratio) * linear_alpha.clamp(0.0, 1.0),
            false,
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
        let remaining = (job.ticks_until_complete as f32 - linear_alpha.clamp(0.0, 1.0))
            .max(0.0);
        (
            Icon::Status(sprite),
            job.ticks_until_complete,
            (1.0 - remaining / job.total_ticks.max(1) as f32).clamp(0.0, 1.0),
            job.kind == CityArsenalKind::Warship
                && building.kind == BuildingKind::Port
                && building.active_level() > 0
                && cache.city_level(tile).is_none(),
        )
    };
    let (anchor_kind, anchor_level) = cache
        .city_level(tile)
        .map_or((building.kind, building_visual_level(building)), |level| {
            (BuildingKind::City, level)
        });
    let remaining_ticks = (ticks as f32 - linear_alpha.clamp(0.0, 1.0)).max(0.0);
    let seconds = (f64::from(remaining_ticks) * f64::from(sim.config.tick_rate_ms) / 1000.0)
        .ceil()
        .max(1.0) as u32;
    Some(Progress {
        id,
        tile,
        anchor_kind,
        anchor_level,
        icon,
        seconds,
        ratio,
        in_port_panel,
    })
}

struct FocusBar {
    progress: Progress,
    label: PreparedText,
    visibility: f32,
    updated: Instant,
}

fn render_focus(
    state: &mut Option<FocusBar>,
    target: Option<Progress>,
    text: &mut TextRenderer,
    input: &InputState,
    layout: &mut FeedbackLayout,
    mut style: TextPaintStyle,
    accent: [f32; 4],
    map_w: u32,
    now: Instant,
) {
    if let Some(bar) = state {
        let dt = age(now, bar.updated);
        bar.updated = now;
        if let Some(progress) = target.filter(|p| p.id == bar.progress.id) {
            if progress.seconds != bar.progress.seconds {
                bar.label = text.prepare_string(&format!("{}s", progress.seconds), 1.0, 0.5);
            }
            bar.progress = progress;
            bar.visibility = (bar.visibility + dt / ENTER_SECS).min(1.0);
        } else {
            bar.visibility -= dt / EXIT_SECS;
            if bar.visibility <= 0.0 {
                *state = None;
            }
        }
    }
    if state.is_none()
        && let Some(progress) = target
    {
        *state = Some(FocusBar {
            progress,
            label: text.prepare_string(&format!("{}s", progress.seconds), 1.0, 0.5),
            visibility: 0.0,
            updated: now,
        });
    }
    let Some(bar) = state else { return };
    let alpha = ease_out(bar.visibility);
    if alpha <= 0.0 || text.remaining_instance_capacity() < bar.label.instance_count() + 4 {
        return;
    }
    let p = bar.progress;
    let sf = layout.sf;
    let [bx, by] = building_world_center(p.anchor_kind, p.tile, map_w);
    let [x, y] = building_screen_anchor_bottom(bx, by, p.anchor_kind, p.anchor_level, input, sf);
    let size = PROGRESS_TOAST_SIZE.map(|axis| axis * sf);
    let anchor = [x * sf, (y + PROGRESS_TOAST_SIZE[1] * 0.5 + 1.0) * sf];
    let side_offset = size[0] * 0.5 + 6.0 * sf;
    let candidates = [
        anchor,
        [anchor[0], anchor[1] - size[1] - 6.0 * sf],
        [anchor[0] + side_offset, anchor[1]],
        [anchor[0] - side_offset, anchor[1]],
    ];
    let center = candidates
        .into_iter()
        .find_map(|candidate| layout.place(candidate, size))
        .or_else(|| layout.clamp_to_screen(anchor, size));
    let Some(mut center) = center else { return };
    if !layout.reduced_motion {
        center[1] += 4.0 * sf * (1.0 - alpha);
    }
    draw_feedback_card_with_outline(
        text,
        center,
        size,
        accent,
        alpha,
        (0.75 * sf).max(0.5),
    );
    p.icon.draw(
        text,
        [center[0] - 45.0 * sf, center[1]],
        PROGRESS_ICON_SIZE * sf,
        alpha,
    );
    let track_center = [center[0] + 15.0 * sf, center[1] + 8.0 * sf];
    text.push_rounded_rect(
        track_center,
        PROGRESS_TRACK_SIZE.map(|axis| axis * sf),
        0.24,
        [0.08, 0.06, 0.035, alpha],
        [0.58, 0.38, 0.16, alpha],
        (0.8 * sf).max(0.5),
    );
    let fill_width = (PROGRESS_TRACK_SIZE[0] - 2.0 * PROGRESS_FILL_INSET)
        * sf
        * p.ratio.clamp(0.0, 1.0);
    if fill_width > 0.0 {
        let fill_height = PROGRESS_FILL_HEIGHT * sf;
        let track_left = track_center[0] - PROGRESS_TRACK_SIZE[0] * sf * 0.5;
        // push_rect takes a top-left; use center coordinates for both rounded shapes.
        text.push_rounded_rect(
            [
                track_left + PROGRESS_FILL_INSET * sf + fill_width * 0.5,
                track_center[1],
            ],
            [fill_width, fill_height],
            0.5,
            [0.92, 0.54, 0.10, alpha],
            [0.0; 4],
            0.0,
        );
    }
    style.outline.color[3] *= alpha;
    let label = format!("{}s", p.seconds);
    let _ = text.push_prepared_text(
        &bar.label,
        [
            center[0] + 15.0 * sf,
            super::transport_eta_baseline_y(
                &text.font_atlas_desc,
                &label,
                center[1] - 7.0 * sf,
                12.0 * sf,
            ),
        ],
        12.0 * sf,
        [1.0, 0.97, 0.88, alpha],
        style,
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
    let selected = input
        .map_context_menu
        .filter(|m| m.view == MapContextMenuView::BuildingDetails);
    let hovered = ui.hovered_building.map(|(tile, _)| tile);
    let feedback = &mut ui.upgrade_feedback;
    let owner = sim.my_player_id.unwrap_or(ui.app.hud_state.my_player_id);
    let cache = &ui.building_render_cache;
    let accent = snapshot
        .players
        .iter()
        .find(|player| player.id == owner)
        .map(crate::render::world::nameplates::player_color)
        .unwrap_or(GOLD);
    let selected_progress = selected.and_then(|menu| {
        progress_at(snapshot, cache, menu.tile_idx, owner, sim, linear_alpha)
    });
    let target = match selected_progress {
        Some(p) if p.in_port_panel => None,
        Some(p) => Some(p),
        None => hovered
            .and_then(|tile| progress_at(snapshot, cache, tile, owner, sim, linear_alpha))
            .or_else(|| {
                cache
                    .progress_tiles()
                    .filter_map(|tile| progress_at(snapshot, cache, tile, owner, sim, linear_alpha))
                    .filter(|progress| {
                        if progress.in_port_panel {
                            return false;
                        }
                        let [bx, by] =
                            building_world_center(progress.anchor_kind, progress.tile, sim.map_w);
                        let [x, y] = building_screen_anchor_bottom(
                            bx,
                            by,
                            progress.anchor_kind,
                            progress.anchor_level,
                            input,
                            layout.sf,
                        );
                        layout
                            .clamp_to_screen(
                                [
                                    x * layout.sf,
                                    (y + PROGRESS_TOAST_SIZE[1] * 0.5 + 1.0) * layout.sf,
                                ],
                                PROGRESS_TOAST_SIZE.map(|axis| axis * layout.sf),
                            )
                            .is_some()
                    })
                    .min_by_key(|progress| progress.id)
            }),
    };
    render_focus(
        &mut feedback.focus,
        target,
        text,
        input,
        layout,
        label_style(dev, layout.sf),
        accent,
        sim.map_w.max(1),
        now,
    );
    admit_toasts(feedback, text, input, layout, now);
}
