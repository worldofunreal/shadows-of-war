use super::feedback;
use crate::app::{InputState, MapContextMenuView, SimState, UiState};
use crate::render::gpu::{BuildingMarkerInstance, BuildingMarkerShape, TextRenderer};
use crate::theme::dev_config::DevConfig;
use sow_core::game::BuildingKind;
use sow_core::protocol::SimSnapshot;
use sow_render::text::{NameplateStatusSprite, RangeField, RangeFieldStyle};
use std::collections::HashMap;
use web_time::{Duration, Instant};

const BUILDING_CULL_FLOOR: f32 = 0.05;
const BUILDING_MIN_MARKER_SIZE: f32 = 14.0;
/// Quantized zoom bands per octave for world-anchored spatial thinning (zero panning flicker).
const BUILDING_ZOOM_STEPS_PER_OCTAVE: f32 = 4.0;
/// Keep work bars through readable building LODs; hide only the final far bands.
const BUILDING_PROGRESS_HIDE_LOD_BANDS: i16 = 3;
/// Captured buildings that light up at once when they reach full output.
const RESTORED_GLOW_BUDGET: usize = 12;
const BUILDING_FOOTPRINT_FILL: f32 = 0.9;
const BUILDING_UPGRADE_SCALES: [f32; 4] = [1.0, 1.15, 1.3, 1.5];
/// Cross-owner spacing ratio relative to `min_spacing_px` so frontline enemy structures stay visible.
const BUILDING_DIFF_OWNER_SPACING_RATIO: f32 = 0.45;
const BUILDING_MARKER_TRANSITION_RATIO: f32 = 0.65;
const BUILDING_LEVEL_LABELS: [&str; 9] = ["", "1", "2", "3", "4", "5", "6", "7", "8"];
const BUILDING_CELEBRATION_OFFSETS: [[f32; 2]; 4] =
    [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];

#[inline]
pub(crate) fn world_to_screen(world_x: f32, world_y: f32, input: &InputState, sf: f32) -> [f32; 2] {
    let [x, y] = input.world_to_screen([world_x, world_y]);
    let sf = sf.max(0.01);
    [x / sf, y / sf]
}

/// Narrow-viewport multiplier for far/macro LOD cutoffs.
/// Desktop (`>= 1280` CSS px longest side) gets `1.0` (unchanged); phones scale up
/// smoothly (capped at `1.85×`) so macro transitions happen at a similar map fraction.
#[inline]
pub(crate) fn macro_lod_boost(input: &InputState, sf: f32) -> f32 {
    let sf = sf.max(0.01);
    let longest_css = (input.screen_w.max(input.screen_h) / sf).max(1.0);
    (1280.0 / longest_css).clamp(1.0, 1.85)
}

pub(crate) fn render_overlays(
    text: &mut TextRenderer,
    avatars: &crate::render::avatars::AvatarSlots,
    sim: &SimState,
    ui: &mut UiState,
    input: &InputState,
    sf: f32,
    now: Instant,
    linear_alpha: f32,
    placement_can_confirm: bool,
) -> Option<usize> {
    let Some(snapshot) = sim.current_snapshot.as_ref() else {
        return None;
    };
    let sf = sf.max(0.01);
    let zoom_scaled = input.camera_zoom / sf;
    let my_id = sim.my_player_id.unwrap_or(ui.app.hud_state.my_player_id);
    let leaderboard_top_three = ui.leaderboard_top_three;
    let mut foreground_start = None;

    DevConfig::with(|dev| {
        super::railways::render(
            text,
            snapshot,
            sim,
            ui,
            input,
            dev,
            sf,
            zoom_scaled,
            linear_alpha,
            now,
        );
        render_building_selection_focus(
            text,
            sim,
            input,
            dev,
            sf,
            ui.app.settings_state.reduced_motion,
            ui.app.settings_state.graphics_quality,
            now,
        );
        render_warship_selection_overlays(text, snapshot, sim, ui, input, sf, now);
        if dev.vfx_world_buildings {
            let buildings_started_at = crate::diag::startup_perf_timer();
            render_buildings(text, snapshot, sim, ui, input, dev, sf, zoom_scaled, now);
            if let Some(started_at) = buildings_started_at {
                crate::diag::record_startup_perf(
                    crate::diag::StartupMetric::BuildingsRender,
                    started_at,
                );
            }
        } else {
            ui.hovered_building = None;
            ui.prev_hovered_building = None;
        }
        super::city_regions::render_city_regions(text, sim, ui, input, sf);
        render_building_placement_preview(text, sim, ui, input, sf, placement_can_confirm, now);
        ui.mover_scene.render_launch_rings(text, input, sf);
        foreground_start = Some(text.instance_count());
        let nameplate_render_started_at = crate::diag::startup_perf_timer();
        super::nameplates::render_nameplates(
            text,
            snapshot,
            sim,
            &mut ui.nameplates,
            input,
            dev,
            avatars,
            sf,
            zoom_scaled,
            now,
            my_id,
            if dev.vfx_blasts && !ui.app.settings_state.reduced_motion {
                ui.blast_scene.deploy_plate_progress(now)
            } else {
                1.0
            },
            (dev.vfx_blasts && !ui.app.settings_state.reduced_motion).then_some(&ui.blast_scene),
            leaderboard_top_three,
            ui.tutorial_active
                .then_some(ui.tutorial_marker_player_id)
                .flatten(),
            ui.tutorial_active,
            ui.app.settings_state.reduced_motion,
            ui.app.settings_state.graphics_quality,
        );
        if let Some(started_at) = nameplate_render_started_at {
            crate::diag::record_startup_perf(
                crate::diag::StartupMetric::NameplateRender,
                started_at,
            );
        }
        let feedback_started_at = crate::diag::startup_perf_timer();
        feedback::render(
            text,
            snapshot,
            sim,
            ui,
            input,
            dev,
            avatars,
            sf,
            now,
            linear_alpha,
        );
        if let Some(started_at) = feedback_started_at {
            crate::diag::record_startup_perf(
                crate::diag::StartupMetric::FeedbackRender,
                started_at,
            );
        }
    });
    let emote_bubbles_started_at = crate::diag::startup_perf_timer();
    super::nameplates::render_emote_bubbles(
        text,
        snapshot,
        &mut ui.nameplates,
        input,
        sf,
        now,
        my_id,
        ui.app.settings_state.reduced_motion,
    );
    if let Some(started_at) = emote_bubbles_started_at {
        crate::diag::record_startup_perf(
            crate::diag::StartupMetric::EmoteBubblesRender,
            started_at,
        );
    }

    if !ui.tutorial_active {
        ui.tutorial_marker_player_id = None;
        ui.tutorial_marker_action = None;
        ui.dialog_border_highlight = None;
    }
    foreground_start
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct BuildingLod {
    band: i16,
    quantized_zoom: f32,
    sprite_zoom: f32,
    grow_zoom: f32,
    dot_zoom: f32,
    district_zoom: f32,
    show_districts: bool,
    show_progress_bars: bool,
    icon_px: f32,
    dot_px: f32,
    min_spacing_px: f32,
}

#[derive(Clone, Copy)]
struct BuildingLodMetrics {
    /// Whether the building is visible at this zoom (hidden below `dot_zoom`).
    visible: bool,
    /// Visible logical size in CSS pixels.
    size_css: [f32; 2],
    /// Inner silhouette strength (0 = pure dot shape, 1 = tactical icon badge).
    glyph_alpha: f32,
    /// Cross-fade factor (0 = pure SDF marker, 1 = pure world-anchored art sprite).
    sprite_blend: f32,
}

#[inline]
fn smoothstep_lod(edge0: f32, edge1: f32, x: f32) -> f32 {
    let span = edge1 - edge0;
    if span <= 1e-5 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / span).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub(crate) fn building_lod_icon(kind: BuildingKind, level: u8) -> NameplateStatusSprite {
    match kind {
        BuildingKind::City => NameplateStatusSprite::LodCity,
        BuildingKind::Tower if level >= BuildingKind::STRATEGIC_LEVEL => {
            NameplateStatusSprite::LodSam
        }
        BuildingKind::Tower => NameplateStatusSprite::LodTower,
        BuildingKind::TradingPost | BuildingKind::Farm | BuildingKind::Factory => {
            NameplateStatusSprite::LodTradingPost
        }
        BuildingKind::Port => NameplateStatusSprite::LodPort,
        BuildingKind::MilitaryCamp if level >= BuildingKind::STRATEGIC_LEVEL => {
            NameplateStatusSprite::LodSilo
        }
        BuildingKind::MilitaryCamp => NameplateStatusSprite::LodMilitaryCamp,
        BuildingKind::SAM => NameplateStatusSprite::LodSam,
        BuildingKind::MissileSilo => NameplateStatusSprite::LodSilo,
    }
}

#[inline]
pub(crate) fn building_marker_shape(kind: BuildingKind) -> BuildingMarkerShape {
    match kind {
        BuildingKind::City => BuildingMarkerShape::Circle,
        BuildingKind::MissileSilo | BuildingKind::Farm => BuildingMarkerShape::Triangle,
        BuildingKind::SAM | BuildingKind::Factory => BuildingMarkerShape::Square,
        BuildingKind::Port => BuildingMarkerShape::Pentagon,
        BuildingKind::TradingPost => BuildingMarkerShape::Hexagon,
        BuildingKind::Tower => BuildingMarkerShape::Octagon,
        BuildingKind::MilitaryCamp => BuildingMarkerShape::Diamond,
    }
}

#[inline]
fn building_shape_scale(kind: BuildingKind) -> f32 {
    match kind {
        BuildingKind::MissileSilo | BuildingKind::Farm => 1.56,
        BuildingKind::MilitaryCamp => 1.38,
        BuildingKind::SAM => 1.22,
        BuildingKind::City => 1.18,
        BuildingKind::Port | BuildingKind::TradingPost | BuildingKind::Factory => 1.12,
        BuildingKind::Tower => 1.04,
    }
}

/// Inner icon fill ratio inside the scaled polygon quad: dividing by `building_shape_scale`
/// keeps every building's inner glyph crisp and uniform while pointy polygons expand around it.
#[inline]
pub(crate) fn building_icon_fill(kind: BuildingKind) -> f32 {
    let base_fill = match kind {
        BuildingKind::MissileSilo | BuildingKind::Farm => 0.72,
        BuildingKind::MilitaryCamp => 0.74,
        BuildingKind::City => 0.80,
        _ => 0.76,
    };
    (base_fill / building_shape_scale(kind)).clamp(0.25, 1.0)
}

/// Strategic priority for deterministic overlap resolution and painter's order.
/// Higher values win spatial thinning conflicts and render on top.
#[inline]
fn building_priority_rank(kind: BuildingKind) -> u8 {
    match kind {
        BuildingKind::MissileSilo => 7,
        BuildingKind::City => 6,
        BuildingKind::SAM => 5,
        BuildingKind::Port => 4,
        BuildingKind::TradingPost | BuildingKind::Factory => 3,
        BuildingKind::Farm => 2,
        BuildingKind::Tower => 1,
        BuildingKind::MilitaryCamp => 0,
    }
}

#[inline]
fn building_upgrade_scale(level: u8) -> f32 {
    BUILDING_UPGRADE_SCALES
        .get(usize::from(level.saturating_sub(1)))
        .copied()
        .unwrap_or(1.5)
}

impl BuildingLod {
    /// Cutoffs from the Dev Tools "Zoom LOD" tab are CSS pixels per tile.
    fn for_zoom(
        zoom_scaled: f32,
        viewport_boost: f32,
        params: &[[f32; 4]; sow_render::shader_params::PARAM_CAPACITY],
        quality: crate::ui::settings::GraphicsQuality,
    ) -> Self {
        let setting = |id| sow_render::shader_params::number_value(params, id);
        let boost = viewport_boost.max(1.0);
        let zoom = zoom_scaled.max(BUILDING_CULL_FLOOR);
        let band = (zoom.log2() * BUILDING_ZOOM_STEPS_PER_OCTAVE).floor() as i16;
        let quantized_zoom = 2.0_f32.powf(band as f32 / BUILDING_ZOOM_STEPS_PER_OCTAVE);
        let sprite_zoom = setting("lod.building.sprite_zoom").max(2.0);
        let grow_zoom = setting("lod.building.grow_zoom").max(sprite_zoom);
        let quality_scale = quality.building_cull_zoom_scale();
        let dot_zoom = (setting("lod.building.dot_zoom").max(0.0) / boost) * quality_scale;
        let district_zoom =
            (setting("lod.building.district_zoom").max(0.0) / boost) * quality_scale;
        // Work markers bypass dot_zoom in metrics(..., keep_visible = true), so use their real cull floor.
        let cull_floor = BUILDING_CULL_FLOOR * quality_scale;
        let last_visible_building_band =
            (cull_floor.log2() * BUILDING_ZOOM_STEPS_PER_OCTAVE).floor() as i16;
        Self {
            band,
            quantized_zoom,
            sprite_zoom,
            grow_zoom,
            dot_zoom,
            district_zoom,
            show_districts: zoom_scaled >= district_zoom
                && (quality != crate::ui::settings::GraphicsQuality::Low
                    || zoom_scaled >= sprite_zoom),
            show_progress_bars: band
                >= last_visible_building_band + BUILDING_PROGRESS_HIDE_LOD_BANDS,
            icon_px: setting("lod.building.icon_px").max(8.0),
            dot_px: setting("lod.building.dot_px").max(6.0),
            min_spacing_px: setting("lod.building.min_spacing_px").max(0.0),
        }
    }

    fn metrics(
        self,
        kind: BuildingKind,
        level: u8,
        zoom_scaled: f32,
        keep_visible: bool,
    ) -> BuildingLodMetrics {
        let sprite_zoom = self.sprite_zoom;
        let grow_zoom = self.grow_zoom.max(sprite_zoom);
        let dot_zoom = if keep_visible {
            0.0
        } else if kind == BuildingKind::City {
            self.dot_zoom * 0.5
        } else {
            self.dot_zoom
        }
        .min(sprite_zoom * BUILDING_MARKER_TRANSITION_RATIO);
        let marker_zoom = (sprite_zoom * BUILDING_MARKER_TRANSITION_RATIO).max(dot_zoom);
        let shape_scale = building_shape_scale(kind);
        let upgrade_scale = building_upgrade_scale(level.max(1));
        let (fp_w, fp_h) = kind.footprint_dimensions();
        let anchored_at = |z: f32| {
            let fp = building_footprint_marker_size(kind, z, 0.0);
            [
                (fp[0] * upgrade_scale).min(fp_w as f32 * z),
                (fp[1] * upgrade_scale).min(fp_h as f32 * z),
            ]
        };
        let sprite_css = if zoom_scaled >= grow_zoom {
            anchored_at(zoom_scaled)
        } else {
            // Mid-close zoom: sprites hold a readable screen floor (visually growing relative
            // to tiles as you zoom out) before morphing into simplified badges below `sprite_zoom`.
            let grow_t = smoothstep_lod(sprite_zoom, grow_zoom, zoom_scaled);
            let at_grow = anchored_at(grow_zoom);
            let mid_base = if kind == BuildingKind::City {
                (self.icon_px * 1.65).max(34.0)
            } else {
                (self.icon_px * 1.18).max(24.0)
            };
            let mid_size = mid_base * (0.92 + 0.08 * upgrade_scale);
            [
                mid_size + (at_grow[0] - mid_size) * grow_t,
                mid_size + (at_grow[1] - mid_size) * grow_t,
            ]
        };
        let dot_size = self.dot_px * shape_scale;
        let icon_size = self.icon_px.max(self.dot_px) * shape_scale;

        if zoom_scaled >= sprite_zoom {
            BuildingLodMetrics {
                visible: true,
                size_css: sprite_css,
                glyph_alpha: 0.0,
                sprite_blend: 1.0,
            }
        } else if zoom_scaled >= marker_zoom {
            let t = smoothstep_lod(marker_zoom, sprite_zoom, zoom_scaled);
            BuildingLodMetrics {
                visible: true,
                size_css: [
                    icon_size + (sprite_css[0] - icon_size) * t,
                    icon_size + (sprite_css[1] - icon_size) * t,
                ],
                glyph_alpha: 1.0 - t,
                sprite_blend: t,
            }
        } else if zoom_scaled > dot_zoom || dot_zoom <= 0.001 {
            let t = ((zoom_scaled - dot_zoom) / (marker_zoom - dot_zoom).max(1e-4)).clamp(0.0, 1.0);
            let diameter = dot_size + (icon_size - dot_size) * t;
            let glyph_alpha = if dot_zoom <= 0.001 {
                1.0
            } else {
                smoothstep_lod(0.0, 0.22, t)
            };
            BuildingLodMetrics {
                visible: true,
                size_css: [diameter, diameter],
                glyph_alpha,
                sprite_blend: 0.0,
            }
        } else {
            // Hide empty building dots at full-map zoom so player nameplates stay clean.
            BuildingLodMetrics {
                visible: false,
                size_css: [0.0, 0.0],
                glyph_alpha: 0.0,
                sprite_blend: 0.0,
            }
        }
    }

    /// Progress bars stay visible while building markers remain visible at this zoom.
    #[inline]
    pub(super) fn shows_progress_bars(self) -> bool {
        self.show_progress_bars
    }

    #[inline]
    fn needs_spatial_thinning(self) -> bool {
        self.min_spacing_px > 0.0 && self.quantized_zoom < self.sprite_zoom
    }
}

#[derive(Clone, Copy)]
struct RenderedBuilding {
    id: u64,
    bx: f32,
    by: f32,
    kind: BuildingKind,
    level: u8,
    under_construction: bool,
    local_construction: bool,
    local_work: bool,
    owner_id: u16,
    tile_idx: u32,
    owner_rgb: [f32; 3],
    stack_hint: bool,
}

#[derive(Clone, Copy)]
pub(super) struct ActiveWorkEntry {
    pub building_idx: usize,
    pub id: u64,
    pub tile_idx: u32,
    pub bx: f32,
    pub by: f32,
    pub anchor_kind: BuildingKind,
    pub anchor_level: u8,
    pub priority: u8,
    pub in_port_panel: bool,
    /// No work in progress: a captured building climbing back to full output.
    pub recovering: bool,
}

#[derive(Default)]
pub(crate) struct BuildingRenderCache {
    tick: Option<u64>,
    buildings_fp: u64,
    fp_key: Option<(u64, usize, usize)>,
    fp_value: u64,
    map_w: u32,
    lod: Option<BuildingLod>,
    player_id: u16,
    fog_of_war: bool,
    selected_tile: Option<u32>,
    buildings: Vec<RenderedBuilding>,
    scratch_candidates: Vec<RenderedBuilding>,
    spatial_heads: HashMap<(i32, i32), usize>,
    spatial_next: Vec<usize>,
    owner_colors: Vec<Option<[f32; 3]>>,
    city_levels: HashMap<u32, u8>,
    active_work: Vec<ActiveWorkEntry>,
    recovery: super::recovery::CapturedRecovery,
    work_by_tile: HashMap<u32, usize>,
    work_tick: Option<u64>,
    work_owner: Option<u16>,
    work_map_w: u32,
    work_fp: u64,
    flash_tick: Option<u64>,
    flash_tile_totals: HashMap<u32, (u8, u16, BuildingKind, u8)>,
    level_labels: Option<[sow_render::text::PreparedText; 9]>,
}

fn buildings_render_fingerprint(snapshot: &SimSnapshot) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mix = |h: &mut u64, v: u64| {
        *h = (*h ^ v).wrapping_mul(0x0100_0000_01b3);
    };
    mix(&mut hash, snapshot.buildings.len() as u64);
    mix(&mut hash, snapshot.players.len() as u64);
    for b in &snapshot.buildings {
        mix(&mut hash, b.id);
        mix(&mut hash, u64::from(b.tile_idx));
        mix(&mut hash, u64::from(b.owner_id));
        mix(
            &mut hash,
            u64::from(b.kind as u8)
                | (u64::from(b.level) << 8)
                | (u64::from(b.under_construction) << 16)
                | (u64::from(b.arsenal_build.is_some()) << 17)
                | (u64::from(!b.warship_queue.is_empty()) << 18)
                | (u64::from(b.upgrade_target_level) << 19),
        );
    }
    hash
}

impl BuildingRenderCache {
    #[inline]
    pub(crate) fn rendered_count(&self) -> usize {
        self.buildings.len()
    }

    #[inline]
    pub(super) fn active_work(&self) -> &[ActiveWorkEntry] {
        &self.active_work
    }

    #[inline]
    pub(super) fn work_entry_at_tile(&self, tile: u32) -> Option<ActiveWorkEntry> {
        self.work_by_tile
            .get(&tile)
            .and_then(|&idx| self.active_work.get(idx).copied())
    }

    fn ensure_level_labels(&mut self, text: &TextRenderer) {
        if self.level_labels.is_none() {
            self.level_labels = Some(std::array::from_fn(|i| {
                text.prepare_string(BUILDING_LEVEL_LABELS[i], 1.0, 0.5)
            }));
        }
    }

    fn cached_buildings_fingerprint(&mut self, snapshot: &SimSnapshot) -> u64 {
        let key = (
            snapshot.tick,
            snapshot.buildings.as_ptr() as usize,
            snapshot.buildings.len(),
        );
        if self.fp_key == Some(key) {
            return self.fp_value;
        }
        let fp = buildings_render_fingerprint(snapshot);
        self.fp_key = Some(key);
        self.fp_value = fp;
        fp
    }

    fn sync_building_index(&mut self, snapshot: &SimSnapshot, map_w: u32, my_id: u16) -> u64 {
        let map_w = map_w.max(1);
        let buildings_fp = self.cached_buildings_fingerprint(snapshot);
        if self.work_tick == Some(snapshot.tick)
            && self.work_owner == Some(my_id)
            && self.work_map_w == map_w
            && self.work_fp == buildings_fp
        {
            return buildings_fp;
        }
        self.rebuild_building_index(snapshot, map_w, my_id, buildings_fp);
        buildings_fp
    }

    fn rebuild_building_index(
        &mut self,
        snapshot: &SimSnapshot,
        map_w: u32,
        my_id: u16,
        buildings_fp: u64,
    ) {
        let map_w = map_w.max(1);
        self.active_work.clear();
        self.work_by_tile.clear();
        self.city_levels.clear();
        for (building_idx, building) in snapshot.buildings.iter().enumerate() {
            if building.kind == BuildingKind::City {
                let level = building_visual_level(building);
                let entry = self.city_levels.entry(building.tile_idx).or_insert(level);
                *entry = (*entry).max(level);
            }
            if building.owner_id != my_id {
                continue;
            }
            let priority = if building.under_construction {
                if building.kind == BuildingKind::City {
                    3
                } else {
                    2
                }
            } else if building.arsenal_build.is_some() || !building.warship_queue.is_empty() {
                1
            } else if self.recovery.is_recovering(building.id) {
                0
            } else {
                continue;
            };
            match self.work_by_tile.entry(building.tile_idx) {
                std::collections::hash_map::Entry::Vacant(slot) => {
                    let entry_idx = self.active_work.len();
                    slot.insert(entry_idx);
                    self.active_work.push(ActiveWorkEntry {
                        building_idx,
                        id: building.id,
                        tile_idx: building.tile_idx,
                        bx: 0.0,
                        by: 0.0,
                        anchor_kind: building.kind,
                        anchor_level: building_visual_level(building),
                        priority,
                        in_port_panel: false,
                        recovering: priority == 0,
                    });
                }
                std::collections::hash_map::Entry::Occupied(slot) => {
                    let entry_idx = *slot.get();
                    let existing = &mut self.active_work[entry_idx];
                    if priority > existing.priority {
                        existing.building_idx = building_idx;
                        existing.id = building.id;
                        existing.anchor_kind = building.kind;
                        existing.anchor_level = building_visual_level(building);
                        existing.priority = priority;
                        existing.recovering = false;
                    }
                }
            }
        }
        for entry in &mut self.active_work {
            let building = &snapshot.buildings[entry.building_idx];
            let city_level = self.city_levels.get(&entry.tile_idx).copied();
            let (anchor_kind, anchor_level) = city_level
                .map_or((building.kind, building_visual_level(building)), |level| {
                    (BuildingKind::City, level)
                });
            let [bx, by] = building_world_center(anchor_kind, entry.tile_idx, map_w);
            entry.bx = bx;
            entry.by = by;
            entry.anchor_kind = anchor_kind;
            entry.anchor_level = anchor_level;
            entry.in_port_panel = if building.under_construction {
                false
            } else {
                building.kind == BuildingKind::Port
                    && building.active_level() > 0
                    && city_level.is_none()
                    && building
                        .warship_queue
                        .first()
                        .copied()
                        .or(building.arsenal_build)
                        .is_some_and(|job| job.kind == sow_core::game::CityArsenalKind::Warship)
            };
        }
        self.work_tick = Some(snapshot.tick);
        self.work_owner = Some(my_id);
        self.work_map_w = map_w;
        self.work_fp = buildings_fp;
    }

    #[inline]
    fn matches(
        &self,
        tick: Option<u64>,
        buildings_fp: u64,
        map_w: u32,
        lod: BuildingLod,
        player_id: u16,
        fog_of_war: bool,
        selected_tile: Option<u32>,
    ) -> bool {
        self.tick == tick
            && self.buildings_fp == buildings_fp
            && self.map_w == map_w
            && self.lod == Some(lod)
            && self.player_id == player_id
            && self.fog_of_war == fog_of_war
            && self.selected_tile == selected_tile
    }
}

pub(crate) fn construction_progress(
    kind: BuildingKind,
    active_level: u8,
    target_level: u8,
    ticks_until_complete: u32,
    tutorial: bool,
) -> Option<f32> {
    if ticks_until_complete == 0 {
        return None;
    }

    // A foundation placed above level 1 counts down foundation + bundled upgrades, so the
    // denominator must include them or the bar stays empty until the very last ticks.
    let total_ticks = if active_level == 0 {
        sow_core::building::structure_foundation_duration_ticks(kind, target_level.max(1), tutorial)
    } else {
        let duration_current =
            sow_core::building::core::upgrade_duration_ticks(kind, active_level.saturating_add(1));
        if tutorial {
            (duration_current / 2).max(1)
        } else {
            duration_current
        }
    };
    (total_ticks > 0)
        .then(|| 1.0 - (ticks_until_complete as f32 / total_ticks as f32).clamp(0.0, 1.0))
}

pub(crate) fn building_visual_level(building: &sow_core::protocol::BuildingSnapshot) -> u8 {
    let active_level = building.active_level();
    if building.kind == BuildingKind::City && active_level == 0 {
        building.reserved_level()
    } else {
        active_level
    }
}

fn render_buildings(
    text: &mut TextRenderer,
    snapshot: &SimSnapshot,
    sim: &SimState,
    ui: &mut UiState,
    input: &InputState,
    dev: &DevConfig,
    sf: f32,
    zoom_scaled: f32,
    now: Instant,
) {
    let my_id = sim.my_player_id.unwrap_or(ui.app.hud_state.my_player_id);
    ui.building_render_cache
        .recovery
        .sync(sim.engine.as_ref(), my_id, now);
    let quality = ui.app.settings_state.graphics_quality;
    let is_low_gfx = quality == crate::ui::settings::GraphicsQuality::Low;
    let cull_floor = BUILDING_CULL_FLOOR * quality.building_cull_zoom_scale();
    if zoom_scaled < cull_floor {
        ui.building_render_cache
            .sync_building_index(snapshot, sim.map_w, my_id);
        ui.hovered_building = None;
        ui.prev_hovered_building = None;
        return;
    }
    let lod = BuildingLod::for_zoom(
        zoom_scaled,
        macro_lod_boost(input, sf),
        &dev.shader_params,
        quality,
    );
    let building_scale =
        sow_render::shader_params::number_value(&dev.shader_params, "building_icon.size_scale");
    let screen_w = input.screen_w / sf;
    let screen_h = input.screen_h / sf;
    let track_upgrade_flashes = !is_low_gfx || zoom_scaled >= 2.0;
    if track_upgrade_flashes && ui.building_render_cache.flash_tick != Some(snapshot.tick) {
        let tile_totals = &mut ui.building_render_cache.flash_tile_totals;
        tile_totals.clear();
        for building in &snapshot.buildings {
            let active_level = building.active_level();
            let entry = tile_totals.entry(building.tile_idx).or_insert((
                0,
                building.owner_id,
                building.kind,
                active_level,
            ));
            entry.0 = entry.0.saturating_add(active_level);
            entry.1 = building.owner_id;
            if building.kind != BuildingKind::City && active_level > 0 {
                entry.2 = building.kind;
                entry.3 = active_level;
            }
        }
        ui.building_levels_seen
            .retain(|tile_idx, _| tile_totals.contains_key(tile_idx));
        let automating_builds = crate::era_automates_builds(sim.engine.as_ref(), my_id);
        for (&tile_idx, &(total_level, owner_id, celeb_kind, celeb_level)) in tile_totals.iter() {
            if let Some(previous) = ui.building_levels_seen.insert(tile_idx, total_level)
                && total_level > previous
            {
                ui.building_upgrade_flashes.insert(tile_idx, now);
                if owner_id == my_id
                    && (!automating_builds || ui.manual_build_tiles.contains(&tile_idx))
                {
                    ui.building_celebrations
                        .insert(tile_idx, (celeb_kind, celeb_level, now));
                }
            }
        }
        ui.building_render_cache.flash_tick = Some(snapshot.tick);
    }
    ui.building_upgrade_flashes
        .retain(|_, started| now.duration_since(*started) < Duration::from_millis(420));
    ui.building_action_pulses
        .retain(|_, started| now.duration_since(*started) < Duration::from_millis(320));
    ui.building_celebrations
        .retain(|_, (_, _, started)| now.duration_since(*started) < Duration::from_millis(1600));
    let building_upgrade_flashes = std::mem::take(&mut ui.building_upgrade_flashes);
    let building_action_pulses = std::mem::take(&mut ui.building_action_pulses);
    let prev_hovered_building = ui.hovered_building;
    let prev_exiting_hover = ui.prev_hovered_building;
    let selected_menu = input
        .map_context_menu
        .filter(|menu| menu.view == MapContextMenuView::BuildingDetails);
    let selected_tile = selected_menu.map(|menu| menu.tile_idx);
    let desktop_hover_enabled = crate::web_canvas::supports_desktop_hover()
        && matches!(input.hover_pointer, crate::app::HoverPointer::Mouse)
        && !input.is_pointer_gesture_active()
        && input.camera_zoom > 0.0
        && input.last_mouse_x >= 0.0
        && input.last_mouse_y >= 0.0;
    let reduced_motion = ui.app.settings_state.reduced_motion || (is_low_gfx && zoom_scaled < 2.0);
    ui.building_render_cache.ensure_level_labels(text);
    ensure_cached_buildings(
        &mut ui.building_render_cache,
        snapshot,
        sim.map_w.max(1),
        &sim.fog_visible,
        lod,
        my_id,
        dev.fog_of_war,
        selected_tile,
    );
    let buildings = ui.building_render_cache.buildings.as_slice();
    let level_labels = ui.building_render_cache.level_labels.as_ref();
    let recovery = &ui.building_render_cache.recovery;
    let (next_hovered_building, next_exiting_hover) = if desktop_hover_enabled {
        let [wx, wy] =
            input.screen_to_world([input.last_mouse_x as f32, input.last_mouse_y as f32]);
        let pointer_x = input.last_mouse_x as f32 / sf;
        let pointer_y = input.last_mouse_y as f32 / sf;
        let hovered_tile = pick_owned_building_at_pointer(
            buildings,
            my_id,
            zoom_scaled,
            lod,
            input,
            sf,
            pointer_x,
            pointer_y,
            wx,
            wy,
        );
        let (hovered, mut exiting) = if hovered_tile == prev_hovered_building.map(|(t, _)| t) {
            (prev_hovered_building, prev_exiting_hover)
        } else {
            let exiting = prev_hovered_building
                .map(|(old_tile, _)| (old_tile, now))
                .or(prev_exiting_hover);
            (hovered_tile.map(|tile_idx| (tile_idx, now)), exiting)
        };
        if let Some((exit_tile, exited_at)) = exiting {
            let expired = now.saturating_duration_since(exited_at).as_secs_f32()
                >= crate::render::motion::BUILDING_HOVER_EXIT_SECS;
            if expired || Some(exit_tile) == hovered_tile || selected_tile == Some(exit_tile) {
                exiting = None;
            }
        }
        (hovered, exiting)
    } else {
        (None, None)
    };

    // Desktop-only ghost hover ground rings: emitted before all building sprites so they always
    // sit cleanly underneath building roofs with zero frame lag.
    if desktop_hover_enabled {
        let ghost_entries = [
            next_exiting_hover.map(|(tile, started)| (tile, started, true)),
            next_hovered_building.map(|(tile, started)| (tile, started, false)),
        ];
        for entry in ghost_entries.into_iter().flatten() {
            let (target_tile, started_at, exiting) = entry;
            if selected_tile == Some(target_tile) {
                continue;
            }
            let Some(building) = buildings
                .iter()
                .find(|b| b.owner_id == my_id && b.tile_idx == target_tile)
            else {
                continue;
            };
            let elapsed = now.saturating_duration_since(started_at).as_secs_f32();
            let Some(motion) =
                crate::render::motion::building_hover_ring_motion(elapsed, exiting, reduced_motion)
            else {
                continue;
            };
            let metrics = lod.metrics(
                building.kind,
                building.level,
                zoom_scaled,
                building.local_work,
            );
            let building_size = [metrics.size_css[0] * sf, metrics.size_css[1] * sf];
            let (ring_center, base_radius) =
                building_ground_ring_geometry(building.bx, building.by, building_size, input, sf);
            if ring_center[0] + base_radius[0] < 0.0
                || ring_center[0] - base_radius[0] > input.screen_w
                || ring_center[1] + base_radius[1] < 0.0
                || ring_center[1] - base_radius[1] > input.screen_h
            {
                continue;
            }
            text.push_selection_ring(
                ring_center,
                [base_radius[0] * motion.scale, base_radius[1] * motion.scale],
                sf,
                0.0,
                motion.phase,
                motion.pulse,
                motion.acquire,
                [0.38, 0.96, 0.78, motion.alpha],
                [0.90, 1.0, 0.96, 0.72],
            );
        }
    }

    // The tutorial's target building, until its own card is open.
    let glow_target = ui
        .tutorial_building_glow
        .filter(|_| ui.tutorial_active)
        .and_then(|(id, started)| {
            let target = snapshot.buildings.iter().find(|b| b.id == id)?;
            Some((target.tile_idx, target.kind, started))
        })
        .filter(|(tile, ..)| selected_tile != Some(*tile));
    let mut glow_instance = None;
    let mut selected_instance = None;
    let mut restored = [None; RESTORED_GLOW_BUDGET];
    let mut restored_count = 0usize;

    let mut celebration_budget = 24usize;
    let hovered_tile = next_hovered_building.map(|(tile, _)| tile);
    let pulse = if reduced_motion {
        1.0
    } else {
        0.95 + 0.05 * (range_field_clock(now) * 3.4).cos()
    };
    let work_color = [0.91 * pulse, 0.66 * pulse, 0.29 * pulse];
    let (view_min, view_max) = input.world_bounds_for_screen(
        [-96.0 * sf, -96.0 * sf],
        [input.screen_w + 96.0 * sf, input.screen_h + 96.0 * sf],
    );

    for building in buildings {
        if building.bx < view_min[0]
            || building.bx > view_max[0]
            || building.by < view_min[1]
            || building.by > view_max[1]
        {
            continue;
        }
        let center = world_to_screen(building.bx, building.by, input, sf);
        let is_selected = selected_tile == Some(building.tile_idx);
        let is_glow_target = glow_target
            .is_some_and(|(tile, kind, _)| tile == building.tile_idx && kind == building.kind);
        let metrics = lod.metrics(
            building.kind,
            building.level,
            zoom_scaled,
            is_selected || building.local_work || is_glow_target,
        );
        if !metrics.visible {
            continue;
        }
        // Conservative CSS-pixel frustum margin (accounts for upgrade bounce and SDF halo).
        let cull_half_w = metrics.size_css[0] * 0.75;
        let cull_half_h = metrics.size_css[1] * 0.75;
        if center[0] + cull_half_w < 0.0
            || center[0] - cull_half_w > screen_w
            || center[1] + cull_half_h < 0.0
            || center[1] - cull_half_h > screen_h
        {
            continue;
        }
        let building_size = [metrics.size_css[0] * sf, metrics.size_css[1] * sf];
        let marker_extent = metrics.size_css[0].max(metrics.size_css[1]);
        let tile_idx = building.tile_idx;
        let is_pure_sprite = metrics.sprite_blend >= 0.999;

        let alpha = if building.local_construction {
            0.91
        } else if building.under_construction {
            if is_pure_sprite { 0.5 } else { 0.85 }
        } else {
            1.0
        };
        let building_center = [center[0] * sf, center[1] * sf];
        let mut sx = 1.0f32;
        let mut sy = 1.0f32;
        let mut lift_y = 0.0f32;
        let mut sprite_tint = [1.0, 1.0, 1.0, alpha];
        let is_hovered = hovered_tile == Some(tile_idx);
        if !reduced_motion {
            // Desktop hover: gentle bubbly lift + subtle brightness on selectable owned buildings.
            if let Some((htile, hstart)) = next_hovered_building
                && htile == tile_idx
            {
                let elapsed = now.saturating_duration_since(hstart).as_secs_f32();
                let t = (elapsed / 0.16).clamp(0.0, 1.0);
                let wobble = (-6.0 * t).exp() * (t * 16.0).sin();
                let s = 1.03 + 0.04 * wobble;
                sx *= s;
                sy *= s;
                lift_y -= 2.2 * sf * t;
                sprite_tint = [1.08, 1.08, 1.04, alpha];
            }
            // Queue 1: Selection — press, hop and land with the base planted.
            if let Some(menu) = selected_menu
                && menu.tile_idx == tile_idx
            {
                let elapsed = now.saturating_duration_since(menu.opened_at).as_secs_f32();
                let select = crate::render::motion::building_select_motion(elapsed, reduced_motion);
                sx *= select.scale[0];
                sy *= select.scale[1];
                lift_y += building_size[1] * ((1.0 - select.scale[1]) * 0.5 - select.lift);
                sprite_tint = [1.10, 1.10, 1.05, alpha];
            }
            // Queue 2: Upgrade sent — anticipation squash then upward launch impulse.
            if let Some(started) = building_action_pulses.get(&tile_idx) {
                let t = (now.duration_since(*started).as_secs_f32() / 0.32).clamp(0.0, 1.0);
                let env = (-5.5 * t).exp();
                let osc = (t * 18.0 - 0.8).sin();
                let stretch = env * osc * 0.20;
                sx *= 1.0 - stretch * 0.80;
                sy *= 1.0 + stretch;
                lift_y -= (stretch.max(0.0)) * building_size[1] * 0.18;
                if is_pure_sprite {
                    text.push_status_sprite(
                        NameplateStatusSprite::UpgradeSparkle,
                        building_center,
                        1.7 * marker_extent * sf * (0.45 + 0.45 * t),
                        [0.45, 0.92, 1.0, (1.0 - t) * 0.85],
                    );
                }
            }
            // Queue 3: Upgrade completed — celebratory elastic double-bounce + golden flash.
            if let Some(started) = building_upgrade_flashes.get(&tile_idx) {
                let t = (now.duration_since(*started).as_secs_f32() / 0.42).clamp(0.0, 1.0);
                let env = (-5.0 * t).exp();
                let osc = (t * 18.0).sin();
                let bounce = 1.0 + env * osc * 0.24;
                sx *= bounce;
                sy *= bounce;
                lift_y -= (env * osc).max(0.0) * building_size[1] * 0.16;
                let flash = (1.0 - t * 1.4).max(0.0);
                sprite_tint[0] += 0.32 * flash;
                sprite_tint[1] += 0.26 * flash;
                sprite_tint[2] += 0.08 * flash;
            }
        }
        // Captured by the player and still paying less: its color shows how much.
        let recovering = (building.owner_id == my_id)
            .then(|| recovery.paint(building.id, now, reduced_motion))
            .flatten();
        let mut shift_x = 0.0;
        if let Some(super::recovery::RecoveryPaint { motion, .. }) = &recovering {
            sx *= motion.scale[0];
            sy *= motion.scale[1];
            shift_x = building_size[0] * motion.shake;
            // The base stays planted.
            lift_y += building_size[1] * ((1.0 - motion.scale[1]) * 0.5 - motion.lift);
            for channel in &mut sprite_tint[..3] {
                *channel += 0.5 * motion.flash;
            }
        }
        if building.local_construction {
            sprite_tint[1] *= 0.91 * pulse;
            sprite_tint[2] *= 0.72 * pulse;
        }
        let animated_center = [building_center[0] + shift_x, building_center[1] + lift_y];
        let animated_size = [building_size[0] * sx, building_size[1] * sy];
        // Every kind and level has art in assets/art/buildings (checked by tests).
        if let Some(uv_rect) =
            crate::render::gpu::building_sprite_uv(building.kind, building.level.max(1))
        {
            let building_instance = text.instance_count();
            if is_pure_sprite {
                text.push_building_sprite(animated_center, animated_size, uv_rect, sprite_tint);
            } else {
                let (fill_rgb, border_rgb) = if building.local_construction {
                    (work_color, [0.85, 0.57, 0.23])
                } else if building.under_construction {
                    (
                        [198.0 / 255.0, 198.0 / 255.0, 198.0 / 255.0],
                        [115.0 / 255.0, 115.0 / 255.0, 115.0 / 255.0],
                    )
                } else {
                    (building.owner_rgb, building.owner_rgb)
                };
                let highlight_width = if is_selected {
                    0.072
                } else if is_hovered {
                    0.052
                } else {
                    0.0
                };
                let icon_uv_rect = building_lod_icon(building.kind, building.level).uv_rect();
                text.push_building_marker(BuildingMarkerInstance {
                    center: animated_center,
                    size: animated_size,
                    uv_rect,
                    icon_uv: [icon_uv_rect[0], icon_uv_rect[2]],
                    fill_color: [fill_rgb[0], fill_rgb[1], fill_rgb[2], alpha],
                    border_color: border_rgb,
                    shape: building_marker_shape(building.kind),
                    glyph_alpha: metrics.glyph_alpha,
                    sprite_blend: metrics.sprite_blend,
                    icon_fill: building_icon_fill(building.kind),
                    stack_hint: building.stack_hint,
                    under_construction: building.under_construction,
                    highlight_width,
                });
                if building.level > 1 {
                    let level_alpha = metrics.glyph_alpha * (1.0 - metrics.sprite_blend) * alpha;
                    if level_alpha > 0.15 {
                        let lvl_idx = usize::from(building.level).min(8);
                        let base_badge_px =
                            (animated_size[1] / building_shape_scale(building.kind)).max(10.0 * sf);
                        let font_size = (base_badge_px * 0.56).clamp(9.0 * sf, 16.0 * sf);
                        let top_factor = match building_marker_shape(building.kind) {
                            BuildingMarkerShape::Triangle | BuildingMarkerShape::Diamond => 0.50,
                            _ => 0.46,
                        };
                        let label_pos = [
                            animated_center[0],
                            animated_center[1] - animated_size[1] * top_factor - font_size * 0.58,
                        ];
                        let style = sow_render::text::TextPaintStyle {
                            face_dilate: 0.04,
                            outline: sow_render::text::OutlineStyle {
                                color: [0.04, 0.06, 0.10, 0.94 * level_alpha],
                                thickness: (2.0 * sf).max(1.2),
                                shadow_y: 0.7 * sf,
                                ..sow_render::text::OutlineStyle::default()
                            },
                            underlay_softness: 0.25,
                        };
                        if let Some(labels) = level_labels {
                            let _ = text.push_prepared_text(
                                &labels[lvl_idx],
                                label_pos,
                                font_size,
                                [1.0, 1.0, 1.0, level_alpha],
                                style,
                            );
                        } else {
                            let label = BUILDING_LEVEL_LABELS[lvl_idx];
                            text.push_string(
                                label,
                                label_pos,
                                font_size,
                                [1.0, 1.0, 1.0, level_alpha],
                                style,
                                (0.5, 0.0),
                            );
                        }
                    }
                }
            }
            if let Some(paint) = &recovering {
                text.set_building_power(building_instance, paint.motion.power);
                if let Some(elapsed) = paint.restored
                    && !is_low_gfx
                    && restored_count < RESTORED_GLOW_BUDGET
                {
                    restored[restored_count] = Some((building_instance, elapsed));
                    restored_count += 1;
                }
            }
            text.track_building_outline(
                building_instance,
                building_scale,
                is_selected || is_hovered,
            );
            if is_selected {
                selected_instance = Some((building_instance, building.under_construction));
            }
            if is_glow_target {
                glow_instance = Some((building_instance, building.bx, building.by, building_size));
            }
        }

        if is_pure_sprite && building.kind == BuildingKind::MissileSilo {
            text.push_status_sprite(
                NameplateStatusSprite::Radiation,
                building_center,
                (marker_extent * sf).max(9.0 * sf),
                [1.0, 0.78, 0.32, alpha],
            );
        }

        if is_pure_sprite && let Some(started) = building_upgrade_flashes.get(&tile_idx) {
            let t = (now.duration_since(*started).as_secs_f32() / 0.3).clamp(0.0, 1.0);
            let flash_alpha = 1.0 - t;
            text.push_status_sprite(
                NameplateStatusSprite::UpgradeSparkle,
                [center[0] * sf, center[1] * sf],
                2.0 * marker_extent * sf * (0.5 + 0.35 * t),
                [1.0, 0.88, 0.46, flash_alpha],
            );
            if building.owner_id == my_id && !reduced_motion && celebration_budget > 0 {
                let stride = if crate::web_canvas::is_mobile_pointer() {
                    2
                } else {
                    1
                };
                let count = BUILDING_CELEBRATION_OFFSETS.len().div_ceil(stride);
                if celebration_budget >= count {
                    let radius = marker_extent * sf * (0.3 + 0.55 * t);
                    let sparkle_size = (marker_extent * sf * 0.18).clamp(4.0 * sf, 14.0 * sf);
                    for offset in BUILDING_CELEBRATION_OFFSETS.iter().step_by(stride) {
                        text.push_status_sprite(
                            NameplateStatusSprite::UpgradeSparkle,
                            [
                                center[0] * sf + offset[0] * radius,
                                center[1] * sf + offset[1] * radius,
                            ],
                            2.0 * sparkle_size,
                            [1.0, 0.84, 0.36, flash_alpha * 0.9],
                        );
                    }
                    celebration_budget -= count;
                }
            }
        }
    }
    for (instance, elapsed) in restored.into_iter().flatten() {
        let hop = crate::render::motion::building_select_motion(elapsed, false);
        let fade = 1.0 - elapsed / crate::render::motion::BUILDING_REFILL_SECS;
        text.push_building_glow(
            instance,
            building_scale,
            sf,
            [0.36, 1.0, 0.66, 0.9 * fade.clamp(0.0, 1.0)],
            [0.90, 1.0, 0.94],
            0.8 + 0.5 * hop.flash,
            hop.flash,
            hop.shine,
        );
    }
    // The selected building's own outline, in its ring's colour (`render_building_selection_focus`).
    if let (Some(menu), Some((instance, under_construction))) = (selected_menu, selected_instance) {
        let elapsed = now.saturating_duration_since(menu.opened_at).as_secs_f32();
        let ring = crate::render::motion::building_selection_ring_motion(elapsed, reduced_motion);
        let select = crate::render::motion::building_select_motion(elapsed, reduced_motion);
        let (color, rim) = if under_construction {
            ([0.28, 0.92, 0.92, 0.8 * ring.alpha], [0.90, 0.99, 1.0])
        } else {
            ([0.22, 0.98, 0.56, 0.8 * ring.alpha], [0.88, 1.0, 0.94])
        };
        text.push_building_glow(
            instance,
            building_scale,
            sf,
            color,
            rim,
            0.7 + 0.5 * select.flash,
            0.35 * ring.pulse + 0.65 * select.flash,
            select.shine,
        );
    }
    // Over every building, so a neighbour never hides which one to tap.
    if let (Some((_, _, started)), Some((instance, bx, by, size))) = (glow_target, glow_instance) {
        let elapsed = now.saturating_duration_since(started).as_secs_f32();
        let (reach, breath, shine) =
            crate::render::motion::building_target_glow_motion(elapsed, reduced_motion);
        // A gold ring on the ground (all that shows while it is a plain marker) and light
        // around its silhouette.
        let (center, radius) = building_ground_ring_geometry(bx, by, size, input, sf);
        text.push_selection_ring(
            center,
            radius.map(|r| r * (0.9 + 0.1 * reach)),
            sf,
            0.0,
            0.0,
            breath,
            0.0,
            [1.0, 0.72, 0.2, 0.95],
            [1.0, 0.95, 0.72, 0.7 + 0.5 * breath],
        );
        text.push_building_glow(
            instance,
            building_scale,
            sf,
            [1.0, 0.72, 0.2, 1.0],
            [1.0, 0.95, 0.72],
            1.5 * reach,
            breath,
            shine,
        );
    }
    // Render buildings destroyed by an active nuke or demolition through pre-wave seismic tremor,
    // impact squash-stretch & thermal flash, ballistic UV shard shatter, and structural collapse.
    if dev.vfx_blasts {
        let mut destruction_vfx_budget = match quality {
            crate::ui::settings::GraphicsQuality::Low => 16usize,
            crate::ui::settings::GraphicsQuality::Medium => 36usize,
            crate::ui::settings::GraphicsQuality::High => 72usize,
        };
        for dying in ui.blast_scene.dying_buildings_for_render(now) {
            let building = dying.building;
            if dev.fog_of_war
                && building.owner_id != my_id
                && !sim.fog_visible.contains(building.tile_idx)
            {
                continue;
            }
            let center = world_to_screen(dying.world_x, dying.world_y, input, sf);
            let min_marker = if building.owner_id == my_id && building.under_construction {
                BUILDING_MIN_MARKER_SIZE
            } else {
                0.0
            };
            let marker_size =
                building_footprint_marker_size(building.kind, zoom_scaled, min_marker);
            let level = building.active_level().max(1);
            let base_size = building_sprite_size(marker_size, sf, level);
            let margin_w = (base_size[0] / sf) * 1.1 + 18.0;
            let margin_h = (base_size[1] / sf) * 1.1 + 18.0;
            if center[0] + margin_w < 0.0
                || center[0] - margin_w > screen_w
                || center[1] + margin_h < 0.0
                || center[1] - margin_h > screen_h
            {
                continue;
            }
            let Some(uv_rect) = crate::render::gpu::building_sprite_uv(building.kind, level) else {
                continue;
            };
            let base_center = [center[0] * sf, center[1] * sf];
            let extent_px = base_size[0].max(base_size[1]).max(12.0 * sf);
            let phase_ang = dying.seed * std::f32::consts::TAU;
            // The nuke's flash bleaches it white for an instant. Reduced motion: no flash.
            let burn = if reduced_motion { 0.0 } else { dying.burn };

            match dying.phase {
                crate::render::world::blasts::DyingBuildingPhase::PreWave(pre_t) => {
                    let base_alpha = if building.under_construction {
                        0.5
                    } else {
                        1.0
                    };
                    let (jitter, tint) = if reduced_motion {
                        ([0.0, 0.0], [1.0, 1.0, 1.0, base_alpha])
                    } else {
                        let ramp = pre_t * pre_t;
                        let amp = (1.8 * sf * ramp).min(extent_px * 0.14);
                        let jx = (pre_t * 68.0 + phase_ang).sin() * amp;
                        let jy = (pre_t * 79.0 - phase_ang * 1.3).cos() * amp;
                        (
                            [jx, jy],
                            [
                                1.0 + 0.35 * ramp,
                                1.0 - 0.08 * ramp,
                                1.0 - 0.32 * ramp,
                                base_alpha,
                            ],
                        )
                    };
                    let pre_center = [base_center[0] + jitter[0], base_center[1] + jitter[1]];
                    text.push_building_sprite_burn(
                        pre_center, base_size, uv_rect, tint, burn, 0.0, [0.0; 2],
                    );
                    if building.kind == BuildingKind::MissileSilo {
                        let marker_extent = marker_size[0].max(marker_size[1]);
                        text.push_status_sprite(
                            NameplateStatusSprite::Radiation,
                            pre_center,
                            (marker_extent * sf).max(9.0 * sf),
                            [1.0, 0.78, 0.32, base_alpha],
                        );
                    }
                }
                crate::render::world::blasts::DyingBuildingPhase::Collapsing(ct) => {
                    let dir = dying.blast_dir;
                    let perp = [-dir[1], dir[0]];
                    // 1. Impact squash-stretch (ct < 0.18) -> buckling structural collapse (ct >= 0.18).
                    if ct < 0.18 {
                        let u = (ct / 0.18).clamp(0.0, 1.0);
                        // Flattened along the wave's direction (the side facing the epicentre
                        // gives), bulging across it (docs/city-wipe-vfx.md § Golpe).
                        let (along, across, lift) = if reduced_motion {
                            (1.0 + 0.12 * u, 1.0 + 0.12 * u, 0.0)
                        } else if u < 0.42 {
                            let s = u / 0.42;
                            (1.0 - 0.28 * s, 1.0 + 0.34 * s, 0.08 * extent_px * s)
                        } else {
                            let s = (u - 0.42) / 0.58;
                            (
                                0.72 + 0.52 * s,
                                1.34 - 0.46 * s,
                                (0.08 - 0.24 * s) * extent_px,
                            )
                        };
                        let (wx, wy) = (dir[0] * dir[0], dir[1] * dir[1]);
                        let sx = across + (along - across) * wx;
                        let sy = across + (along - across) * wy;
                        let kick = if reduced_motion {
                            0.0
                        } else {
                            extent_px * 0.22 * u
                        };
                        let pos = [
                            base_center[0] + dir[0] * kick,
                            base_center[1] + dir[1] * kick + lift,
                        ];
                        text.push_building_sprite_burn(
                            pos,
                            [base_size[0] * sx, base_size[1] * sy],
                            uv_rect,
                            [1.45, 1.24 - 0.22 * u, 0.92 - 0.45 * u, 1.0],
                            burn,
                            0.0,
                            [0.0; 2],
                        );
                    } else {
                        let p = ((ct - 0.18) / 0.82).clamp(0.0, 1.0);
                        let p_ease = 1.0 - (1.0 - p) * (1.0 - p);
                        // Buckling pancake collapse while an ember edge eats it from the side that
                        // faces the blast, on the sprite's own quad. Reduced motion: a plain fade.
                        let (core_alpha, scorch) = if reduced_motion {
                            ((1.0 - p * p).clamp(0.0, 1.0), 0.0)
                        } else {
                            (1.0, p.max(0.01))
                        };
                        let sx = if reduced_motion {
                            1.0 - 0.25 * p
                        } else {
                            0.92 + 0.26 * p_ease
                        };
                        let sy = if reduced_motion {
                            1.0 - 0.25 * p
                        } else {
                            1.18 * (1.0 - 0.70 * p * p)
                        };
                        let drift = if reduced_motion {
                            0.0
                        } else {
                            extent_px * (0.22 + 0.26 * p_ease)
                        };
                        let sink = if reduced_motion {
                            0.0
                        } else {
                            base_size[1] * 0.34 * (p * p)
                        };
                        let vibration = if reduced_motion {
                            0.0
                        } else {
                            (p * 42.0 + phase_ang).sin() * (1.0 - p) * 1.4 * sf
                        };
                        let cooled = (p * 1.35).clamp(0.0, 1.0);
                        let core_tint = [
                            1.45 - 0.85 * cooled,
                            1.02 - 0.50 * cooled,
                            0.47 + 0.01 * cooled,
                            core_alpha,
                        ];
                        text.push_building_sprite_burn(
                            [
                                base_center[0] + dir[0] * drift + perp[0] * vibration,
                                base_center[1] + dir[1] * drift + sink,
                            ],
                            [base_size[0] * sx, base_size[1] * sy],
                            uv_rect,
                            core_tint,
                            0.0,
                            scorch,
                            dir,
                        );

                        // 2. Ballistic UV-split structural shatter shards (zero extra textures/passes).
                        if !reduced_motion
                            && extent_px >= 13.0 * sf
                            && destruction_vfx_budget >= 3
                            && text.remaining_instance_capacity() >= 4
                        {
                            let [u0, v0, u1, v1] = uv_rect;
                            let du = u1 - u0;
                            let dv = v1 - v0;
                            let shards: [([f32; 4], [f32; 2], f32, f32); 3] = [
                                // Upper-left roof/spire shard
                                ([0.0, 0.0, 0.55, 0.56], [-0.85, -0.55], 0.62, 0.44),
                                // Upper-right wall/tower shard
                                ([0.45, 0.0, 1.0, 0.56], [0.90, -0.45], 0.58, 0.52),
                                // Center superstructure chunk
                                ([0.16, 0.36, 0.84, 0.92], [0.15, 0.75], 0.52, 0.36),
                            ];
                            let shard_fade = (1.0 - p).powi(2);
                            for (i, (sub, spread, vel_scale, loft_scale)) in
                                shards.iter().enumerate()
                            {
                                let shard_uv = [
                                    u0 + du * sub[0],
                                    v0 + dv * sub[1],
                                    u0 + du * sub[2],
                                    v0 + dv * sub[3],
                                ];
                                let phase_sign = if (i as f32 + dying.seed * 7.0) as i32 % 2 == 0 {
                                    1.0
                                } else {
                                    -1.0
                                };
                                let vx =
                                    dir[0] * vel_scale + perp[0] * spread[0] * 0.52 * phase_sign;
                                let vy = dir[1] * vel_scale + perp[1] * spread[1] * 0.45;
                                let travel = extent_px * 1.15 * p_ease;
                                // Ballistic parabola: initial upward loft followed by gravity drop.
                                let gravity_y =
                                    extent_px * (-loft_scale * p + 0.95 * loft_scale * p * p);
                                let shrink = (1.0 - 0.48 * p).max(0.25);
                                let shard_w = base_size[0] * (sub[2] - sub[0]) * shrink;
                                let shard_h = base_size[1] * (sub[3] - sub[1]) * shrink;
                                let heat = (1.0 - p * 1.25).clamp(0.0, 1.0);
                                let shard_tint = [
                                    0.22 + 1.25 * heat,
                                    0.16 + 0.68 * heat * heat,
                                    0.14 + 0.25 * heat * heat,
                                    shard_fade * 0.94,
                                ];
                                text.push_building_sprite(
                                    [
                                        base_center[0] + vx * travel,
                                        base_center[1] + vy * travel + gravity_y,
                                    ],
                                    [shard_w, shard_h],
                                    shard_uv,
                                    shard_tint,
                                );
                            }
                            destruction_vfx_budget -= 3;
                        }
                    }
                }
            }
        }
    }
    text.prepare_building_outlines();
    ui.building_upgrade_flashes = building_upgrade_flashes;
    ui.building_action_pulses = building_action_pulses;
    ui.hovered_building = next_hovered_building;
    ui.prev_hovered_building = next_exiting_hover;
}

pub(crate) fn building_at_pointer(
    snapshot: &SimSnapshot,
    sim: &SimState,
    ui: &mut UiState,
    input: &InputState,
    x: f64,
    y: f64,
) -> Option<u32> {
    let my_id = sim.my_player_id.unwrap_or(0);
    let sf = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
    let zoom_scaled = input.camera_zoom / sf;
    if my_id == 0
        || sim.map_w == 0
        || !input.camera_zoom.is_finite()
        || input.camera_zoom <= 0.0
        || zoom_scaled < BUILDING_CULL_FLOOR
    {
        return None;
    }

    let (lod, fog_of_war) = DevConfig::with(|dev| {
        (
            BuildingLod::for_zoom(
                zoom_scaled,
                macro_lod_boost(input, sf),
                &dev.shader_params,
                ui.app.settings_state.graphics_quality,
            ),
            dev.fog_of_war,
        )
    });
    let selected_tile = input
        .map_context_menu
        .filter(|menu| menu.view == MapContextMenuView::BuildingDetails)
        .map(|menu| menu.tile_idx);
    let buildings = cached_buildings(ui, snapshot, sim, lod, my_id, fog_of_war, selected_tile);
    let pointer_x = x as f32 / sf;
    let pointer_y = y as f32 / sf;
    let [pointer_world_x, pointer_world_y] = input.screen_to_world([x as f32, y as f32]);
    pick_owned_building_at_pointer(
        buildings,
        my_id,
        zoom_scaled,
        lod,
        input,
        sf,
        pointer_x,
        pointer_y,
        pointer_world_x,
        pointer_world_y,
    )
}

/// Prefer the actual tile, then the topmost visible badge in painter's order.
#[allow(clippy::too_many_arguments)]
fn pick_owned_building_at_pointer(
    buildings: &[RenderedBuilding],
    my_id: u16,
    zoom_scaled: f32,
    lod: BuildingLod,
    input: &InputState,
    sf: f32,
    pointer_x: f32,
    pointer_y: f32,
    pointer_world_x: f32,
    pointer_world_y: f32,
) -> Option<u32> {
    let selected_tile = input
        .map_context_menu
        .filter(|menu| menu.view == MapContextMenuView::BuildingDetails)
        .map(|menu| menu.tile_idx);
    let world_margin_x = (48.0 / zoom_scaled.max(0.05)).max(6.0);
    let world_margin_y = world_margin_x / input.board_y_scale().max(0.25);
    let mut badge_hit = None;
    for building in buildings.iter().rev() {
        if building.owner_id != my_id {
            continue;
        }
        if (building.bx - pointer_world_x).abs() > world_margin_x
            || (building.by - pointer_world_y).abs() > world_margin_y
        {
            continue;
        }
        let metrics = lod.metrics(
            building.kind,
            building.level,
            zoom_scaled,
            selected_tile == Some(building.tile_idx) || building.local_work,
        );
        if !metrics.visible {
            continue;
        }
        let (width, height) = building.kind.footprint_dimensions();
        let in_footprint = pointer_world_x >= building.bx - width as f32 * 0.5
            && pointer_world_x < building.bx + width as f32 * 0.5
            && pointer_world_y >= building.by - height as f32 * 0.5
            && pointer_world_y < building.by + height as f32 * 0.5;
        if in_footprint {
            return Some(building.tile_idx);
        }
        if badge_hit.is_none() {
            let center = world_to_screen(building.bx, building.by, input, sf);
            let dx = pointer_x - center[0];
            let dy = pointer_y - center[1];
            let visual_extent = metrics.size_css[0].max(metrics.size_css[1]);
            let hit_radius = (visual_extent * 0.5).max(12.0);
            if dx * dx + dy * dy <= hit_radius * hit_radius {
                badge_hit = Some(building.tile_idx);
            }
        }
    }
    badge_hit
}

pub(crate) fn warship_at_pointer(
    snapshot: &SimSnapshot,
    sim: &SimState,
    input: &InputState,
    x: f64,
    y: f64,
    radius_css: f32,
) -> Option<u64> {
    let my_id = sim.my_player_id.unwrap_or(0);
    let sf = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
    if my_id == 0 || sim.map_w == 0 || !input.camera_zoom.is_finite() || input.camera_zoom <= 0.0 {
        return None;
    }
    let pointer_x = x as f32 / sf;
    let pointer_y = y as f32 / sf;
    let map_w = sim.map_w as usize;
    let hit_radius_sq = radius_css * radius_css;
    let mut closest: Option<(f32, u64)> = None;

    for fleet in &snapshot.fleets {
        if fleet.owner_id != my_id
            || fleet.unit_type != sow_core::game::UnitType::Warship
            || fleet.troops <= 0.0
        {
            continue;
        }
        let tile = fleet.current_tile as usize;
        let wx = (tile % map_w) as f32 + 0.5;
        let wy = (tile / map_w) as f32 + 0.5;
        let center = world_to_screen(wx, wy, input, sf);
        let dx = pointer_x - center[0];
        let dy = pointer_y - center[1];
        let distance_sq = dx * dx + dy * dy;
        if distance_sq > hit_radius_sq {
            continue;
        }
        if closest.is_none_or(|(best_dist, best_id)| {
            distance_sq < best_dist || (distance_sq == best_dist && fleet.id < best_id)
        }) {
            closest = Some((distance_sq, fleet.id));
        }
    }
    closest.map(|(_, id)| id)
}

fn render_warship_selection_overlays(
    text: &mut TextRenderer,
    snapshot: &SimSnapshot,
    sim: &SimState,
    ui: &UiState,
    input: &InputState,
    sf: f32,
    now: Instant,
) {
    let selected_ids = &ui.app.hud_state.selected_warship_ids;
    if selected_ids.is_empty()
        || sim.map_w == 0
        || !input.camera_zoom.is_finite()
        || input.camera_zoom <= 0.0
    {
        return;
    }
    let my_id = sim.my_player_id.unwrap_or(ui.app.hud_state.my_player_id);
    let zoom = input.camera_zoom;
    let map_w = sim.map_w as usize;
    let reduced_motion = ui.app.settings_state.reduced_motion;
    let elapsed = now
        .saturating_duration_since(ui.app.hud_state.warship_selected_at)
        .as_secs_f32();
    let motion = crate::render::motion::building_selection_ring_motion(elapsed, reduced_motion);
    let deploy = (elapsed / 0.45).clamp(0.0, 1.0);
    // ponytail: one field per ship; overlapping fleets stack alpha, merge into a hull if that reads badly.
    let range_opacity = (0.55 / (selected_ids.len() as f32).sqrt()).max(0.18);

    for fleet in &snapshot.fleets {
        if fleet.owner_id != my_id
            || fleet.unit_type != sow_core::game::UnitType::Warship
            || fleet.troops <= 0.0
            || !selected_ids.contains(&fleet.id)
        {
            continue;
        }
        let (wx, wy) = ui
            .mover_scene
            .fleet_render_pos(fleet.id, snapshot.tick)
            .map(|p| (p[0], p[1]))
            .unwrap_or_else(|| super::movers::fleet_world_pos(fleet, map_w as u32));
        let center = input.world_to_screen([wx, wy]);
        // The ring shows this ship's firing range, set by its owner's highest City level.
        let range_radius = fleet.warship.as_ref().map_or(
            sow_core::warp_fleet::WARSHIP_TARGET_RANGE,
            sow_core::warp_fleet::WarshipState::attack_range,
        ) as f32
            * zoom;
        let mode = fleet
            .warship
            .as_ref()
            .map_or(sow_core::warp_fleet::WarshipMode::Patrolling, |w| w.mode);
        let in_combat = fleet
            .warship
            .as_ref()
            .is_some_and(|w| w.target_fleet.is_some());
        let (ring_color, core_glow) = if in_combat {
            ([1.0, 0.48, 0.28, motion.alpha], [1.0, 0.9, 0.82, 0.92])
        } else {
            match mode {
                sow_core::warp_fleet::WarshipMode::Patrolling => {
                    ([0.24, 0.96, 0.58, motion.alpha], [0.88, 1.0, 0.94, 0.92])
                }
                sow_core::warp_fleet::WarshipMode::Holding => {
                    ([0.35, 0.85, 0.98, motion.alpha], [0.90, 0.98, 1.0, 0.92])
                }
                sow_core::warp_fleet::WarshipMode::Retreating
                | sow_core::warp_fleet::WarshipMode::Docked => {
                    ([0.96, 0.80, 0.34, motion.alpha], [1.0, 0.96, 0.85, 0.92])
                }
            }
        };
        push_range_field(
            text,
            center,
            range_radius,
            RangeFieldStyle::Defense,
            Some([ring_color[0], ring_color[1], ring_color[2]]),
            range_opacity,
            deploy,
            sf,
            reduced_motion,
            now,
        );
        let r = (14.0 * sf).max(zoom * 1.1);
        text.push_selection_ring(
            center,
            [r * motion.scale, r * motion.scale],
            sf,
            1.0,
            motion.phase,
            motion.pulse,
            motion.acquire,
            ring_color,
            core_glow,
        );
        if mode == sow_core::warp_fleet::WarshipMode::Holding
            && fleet.path_cursor < fleet.path.len()
            && let Some(&dest_tile) = fleet.path.last()
        {
            let dx = (dest_tile as usize % map_w) as f32 + 0.5;
            let dy = (dest_tile as usize / map_w) as f32 + 0.5;
            let dest_center = input.world_to_screen([dx, dy]);
            text.push_order_line(
                center,
                dest_center,
                2.0 * sf,
                12.0 * sf,
                if reduced_motion {
                    0.0
                } else {
                    (elapsed * 1.4).fract()
                },
                sf,
                [0.20, 0.98, 0.50, 0.56],
            );
        }
    }

    if ui.app.hud_state.warship_move_targeting {
        // Preview of the destination beacon the order will drop (see render_transport_targets).
        text.push_landing_beacon(
            [input.last_mouse_x as f32, input.last_mouse_y as f32],
            25.0 * sf,
            if reduced_motion {
                0.125
            } else {
                elapsed.fract()
            },
            [0.22, 0.98, 0.52, 0.82],
        );
    }
}

/// Seconds on one clock shared by every range field, so sweeps never restart on redraw.
pub(super) fn range_field_clock(now: Instant) -> f32 {
    static EPOCH: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    now.saturating_duration_since(*EPOCH.get_or_init(|| now))
        .as_secs_f32()
}

fn range_field_palette(style: RangeFieldStyle) -> ([f32; 3], [f32; 3]) {
    match style {
        RangeFieldStyle::Territory => ([0.30, 0.86, 0.66], [0.70, 1.0, 0.86]),
        RangeFieldStyle::Defense => ([0.94, 0.66, 0.26], [1.0, 0.88, 0.56]),
        RangeFieldStyle::AirDefense => ([0.30, 0.78, 0.98], [0.74, 0.96, 1.0]),
        RangeFieldStyle::Forbidden => ([0.95, 0.24, 0.22], [1.0, 0.66, 0.56]),
    }
}

/// Draws a building's range on the ground. `accent` overrides the style highlight
/// (a level 5 tower shows its anti-air reach in cyan on the gold defense field).
#[allow(clippy::too_many_arguments)]
fn push_range_field(
    text: &mut TextRenderer,
    center: [f32; 2],
    radius: f32,
    style: RangeFieldStyle,
    accent: Option<[f32; 3]>,
    opacity: f32,
    deploy: f32,
    sf: f32,
    reduced_motion: bool,
    now: Instant,
) {
    let (base, highlight) = range_field_palette(style);
    let accent = accent.unwrap_or(highlight);
    text.push_range_field(RangeField {
        center,
        radius,
        style,
        time_secs: range_field_clock(now),
        deploy: if reduced_motion { 1.0 } else { deploy },
        reduced_motion,
        color: [base[0], base[1], base[2], opacity],
        accent: [accent[0], accent[1], accent[2], 1.0],
        px_scale: sf,
        rim_px: (2.0 * sf).max(1.0),
    });
}

fn building_footprint_marker_size(kind: BuildingKind, zoom_scaled: f32, minimum: f32) -> [f32; 2] {
    let (width, height) = kind.footprint_dimensions();
    [
        (width as f32 * zoom_scaled * BUILDING_FOOTPRINT_FILL).max(minimum),
        (height as f32 * zoom_scaled * BUILDING_FOOTPRINT_FILL).max(minimum),
    ]
}

fn building_sprite_size(marker_size: [f32; 2], sf: f32, level: u8) -> [f32; 2] {
    let scale = building_upgrade_scale(level);
    marker_size.map(|size| size * sf * scale)
}

#[inline]
pub(crate) fn building_world_center(kind: BuildingKind, tile_idx: u32, map_w: u32) -> [f32; 2] {
    let map_w = map_w.max(1);
    let footprint =
        sow_core::building::BuildingFootprint::at(kind, tile_idx % map_w, tile_idx / map_w);
    [
        footprint.left as f32 + footprint.width as f32 * 0.5,
        footprint.top as f32 + footprint.height as f32 * 0.5,
    ]
}

pub(crate) fn building_screen_anchor_and_radius(
    kind: BuildingKind,
    tile_idx: u32,
    map_w: u32,
    input: &InputState,
    sf: f32,
) -> ([f32; 2], f32) {
    let sf = sf.max(0.01);
    let [bx, by] = building_world_center(kind, tile_idx, map_w);
    let center = input.world_to_screen([bx, by]);
    let (_, height) = kind.footprint_dimensions();
    let half_h_world = height as f32 * 0.5;
    let top_y = input.world_to_screen([bx, by - half_h_world])[1];
    let bottom_y = input.world_to_screen([bx, by + half_h_world])[1];
    let max_radius = (input.screen_h / sf * 0.24).max(48.0);
    let radius = ((bottom_y - top_y) * 0.5 / sf).clamp(24.0, max_radius);
    ([center[0] / sf, center[1] / sf], radius)
}

#[inline]
pub(super) fn building_lod(
    zoom_scaled: f32,
    input: &InputState,
    sf: f32,
    dev: &DevConfig,
    quality: crate::ui::settings::GraphicsQuality,
) -> BuildingLod {
    BuildingLod::for_zoom(
        zoom_scaled,
        macro_lod_boost(input, sf),
        &dev.shader_params,
        quality,
    )
}

/// Camera zoom (device px per tile) from which districts draw: the exact cutoff of
/// `BuildingLod::show_districts`, including the phone boost and the quality scale.
pub(crate) fn district_camera_zoom(
    input: &InputState,
    sf: f32,
    dev: &DevConfig,
    quality: crate::ui::settings::GraphicsQuality,
) -> f32 {
    let sf = sf.max(0.01);
    let lod = building_lod(1.0, input, sf, dev, quality);
    let css_per_tile = if quality == crate::ui::settings::GraphicsQuality::Low {
        lod.district_zoom.max(lod.sprite_zoom)
    } else {
        lod.district_zoom
    };
    css_per_tile * sf
}

#[inline]
pub(super) fn building_screen_anchor_bottom_with_lod(
    bx: f32,
    by: f32,
    kind: BuildingKind,
    level: u8,
    lod: BuildingLod,
    zoom_scaled: f32,
    input: &InputState,
    sf: f32,
) -> [f32; 2] {
    let center = world_to_screen(bx, by, input, sf);
    let metrics = lod.metrics(kind, level.max(1), zoom_scaled, true);
    let bottom_y = center[1] + metrics.size_css[1] * 0.5 + 6.0;
    [center[0], bottom_y]
}

pub(crate) fn building_screen_anchor_bottom(
    bx: f32,
    by: f32,
    kind: BuildingKind,
    level: u8,
    input: &InputState,
    sf: f32,
) -> [f32; 2] {
    let zoom_scaled = input.camera_zoom / sf.max(0.01);
    let lod = DevConfig::with(|dev| {
        building_lod(
            zoom_scaled,
            input,
            sf,
            dev,
            crate::ui::settings::GraphicsQuality::High,
        )
    });
    building_screen_anchor_bottom_with_lod(bx, by, kind, level, lod, zoom_scaled, input, sf)
}

/// Ground-plane selection ring center and elliptical radii `[rx, ry]` in physical px.
/// Adapts automatically to tabletop perspective foreshortening and building upgrade scale.
fn building_ground_ring_geometry(
    bx: f32,
    by: f32,
    building_size: [f32; 2],
    input: &InputState,
    sf: f32,
) -> ([f32; 2], [f32; 2]) {
    let center = input.world_to_screen([bx, by]);
    let top_y = input.world_to_screen([bx, by - 0.5])[1];
    let bottom_y = input.world_to_screen([bx, by + 0.5])[1];
    let y_aspect = if input.camera_zoom > 0.001 {
        ((bottom_y - top_y) / input.camera_zoom).clamp(0.48, 1.0)
    } else {
        1.0
    };
    // Primary luminous ring lies at `d = 0.70` inside the SDF quad; frame the building's base.
    let visual_extent = building_size[0].max(building_size[1]);
    let main_radius = (visual_extent * 0.64).max(15.0 * sf);
    let quad_rx = main_radius / 0.70;
    let quad_ry = quad_rx * y_aspect;
    let base_shift_y = building_size[1] * 0.08 * (1.0 - y_aspect).max(0.0);
    ([center[0], center[1] + base_shift_y], [quad_rx, quad_ry])
}

fn render_building_selection_focus(
    text: &mut TextRenderer,
    sim: &SimState,
    input: &InputState,
    dev: &DevConfig,
    sf: f32,
    reduced_motion: bool,
    quality: crate::ui::settings::GraphicsQuality,
    now: Instant,
) {
    let Some(menu) = input
        .map_context_menu
        .filter(|menu| menu.view == MapContextMenuView::BuildingDetails)
    else {
        return;
    };
    if sim.map_w == 0
        || sim.map_h == 0
        || !input.camera_zoom.is_finite()
        || input.camera_zoom <= 0.0
    {
        return;
    }
    let Some(kind) = menu.building_kind else {
        return;
    };

    let zoom = input.camera_zoom;
    let zoom_scaled = zoom / sf;
    let tile_x = menu.tile_idx % sim.map_w;
    let tile_y = menu.tile_idx / sim.map_w;
    let footprint = sow_core::building::BuildingFootprint::at(kind, tile_x, tile_y);
    let bx = footprint.left as f32 + footprint.width as f32 * 0.5;
    let by = footprint.top as f32 + footprint.height as f32 * 0.5;
    let anchor_center = input.world_to_screen([bx, by]);

    let snapshot_buildings = sim
        .current_snapshot
        .as_ref()
        .map(|s| s.buildings.as_slice())
        .unwrap_or(&[]);
    let live_building = snapshot_buildings
        .iter()
        .find(|b| b.tile_idx == menu.tile_idx && b.kind == kind)
        .or_else(|| {
            snapshot_buildings
                .iter()
                .find(|b| b.tile_idx == menu.tile_idx)
        });
    let level = live_building
        .map(|b| building_visual_level(b).max(1))
        .unwrap_or_else(|| menu.building_level.max(1));
    let under_construction = live_building
        .map(|b| b.under_construction)
        .unwrap_or(menu.building_under_construction);

    let lod = BuildingLod::for_zoom(
        zoom_scaled,
        macro_lod_boost(input, sf),
        &dev.shader_params,
        quality,
    );
    let metrics = lod.metrics(kind, level, zoom_scaled, true);
    let building_size = [metrics.size_css[0] * sf, metrics.size_css[1] * sf];
    let (ring_center, base_radius) =
        building_ground_ring_geometry(bx, by, building_size, input, sf);
    let elapsed = now.saturating_duration_since(menu.opened_at).as_secs_f32();
    let select = crate::render::motion::building_select_motion(elapsed, reduced_motion);
    let tap_glow = select.flash;
    let motion = crate::render::motion::building_selection_ring_motion(elapsed, reduced_motion);
    let (ring_color, core_glow) = if under_construction {
        (
            [
                0.28 - 0.22 * tap_glow,
                0.92 + 0.08 * tap_glow,
                0.92 - 0.54 * tap_glow,
                motion.alpha,
            ],
            [
                0.90 - 0.42 * tap_glow,
                0.99 + 0.01 * tap_glow,
                1.0 - 0.36 * tap_glow,
                0.88 + 0.12 * tap_glow,
            ],
        )
    } else {
        (
            [
                0.22 - 0.16 * tap_glow,
                0.98 + 0.02 * tap_glow,
                0.56 - 0.20 * tap_glow,
                motion.alpha,
            ],
            [
                0.88 - 0.36 * tap_glow,
                1.0,
                0.94 - 0.32 * tap_glow,
                0.92 + 0.08 * tap_glow,
            ],
        )
    };
    text.push_selection_ring(
        ring_center,
        base_radius.map(|r| r * motion.scale),
        sf,
        1.0,
        motion.phase,
        motion.pulse,
        select.ripple,
        ring_color,
        core_glow,
    );

    let deploy = (elapsed / 0.45).clamp(0.0, 1.0);
    if kind == BuildingKind::City {
        let city_radius =
            sow_core::building::city_construction_radius(level.max(1), &sim.config) as f32 * zoom;
        push_range_field(
            text,
            anchor_center,
            city_radius,
            RangeFieldStyle::Territory,
            None,
            1.0,
            deploy,
            sf,
            reduced_motion,
            now,
        );
    }

    let tower_level = snapshot_buildings
        .iter()
        .find(|b| b.tile_idx == menu.tile_idx && b.kind == BuildingKind::Tower)
        .map(|b| b.active_level())
        .unwrap_or_else(|| {
            if kind == BuildingKind::Tower && !menu.building_under_construction {
                menu.building_level
            } else {
                0
            }
        });
    let (range_multiplier, tower_range_multiplier, sam_range_multiplier, city_tower_defense) = sim
        .engine
        .as_ref()
        .and_then(|engine| {
            engine
                .buildings
                .iter()
                .find(|building| building.tile_idx == menu.tile_idx)
                .and_then(|building| engine.state.player(building.owner_id))
                .map(|player| {
                    (
                        player.leader.tower_range_multiplier(),
                        player.era_bonus.tower_range_multiplier,
                        player.era_bonus.sam_range_multiplier,
                        player.era_bonus.city_tower_defense,
                    )
                })
        })
        .unwrap_or((1.0, 1.0, 1.0, false));
    let city_defense_level = if kind == BuildingKind::City && city_tower_defense {
        snapshot_buildings
            .iter()
            .find(|building| {
                building.tile_idx == menu.tile_idx && building.kind == BuildingKind::City
            })
            .map_or(0, |building| building.active_level())
    } else {
        0
    };
    let defense_level = tower_level.max(city_defense_level);
    if defense_level > 0 {
        let range = sow_core::building::tower_range_for_level(
            defense_level,
            &sim.config,
            range_multiplier * tower_range_multiplier,
        );
        push_range_field(
            text,
            anchor_center,
            range as f32 * zoom,
            RangeFieldStyle::Defense,
            None,
            1.0,
            deploy,
            sf,
            reduced_motion,
            now,
        );
    }
    if tower_level > 0 {
        let sam_range = sow_core::execution::sam::tower_sam_range(
            tower_level,
            range_multiplier * sam_range_multiplier,
        );
        if sam_range > 0 {
            push_range_field(
                text,
                anchor_center,
                sam_range as f32 * zoom,
                RangeFieldStyle::AirDefense,
                None,
                1.0,
                deploy,
                sf,
                reduced_motion,
                now,
            );
        }
    }
    let sam_level = snapshot_buildings
        .iter()
        .find(|building| building.tile_idx == menu.tile_idx && building.kind == BuildingKind::SAM)
        .map_or(0, |building| building.active_level());
    if sam_level > 0 {
        let sam_radius =
            sow_core::execution::sam::sam_range_with_multiplier(sam_level, sam_range_multiplier)
                as f32
                * zoom;
        push_range_field(
            text,
            anchor_center,
            sam_radius,
            RangeFieldStyle::AirDefense,
            None,
            1.0,
            deploy,
            sf,
            reduced_motion,
            now,
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PlacementPreviewColors {
    fill: Option<[f32; 4]>,
    line: [f32; 4],
    building: [f32; 4],
}

const PLACEMENT_CONFLICT_RADIUS: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
struct PlacementFootprintGeometry {
    top_left: [f32; 2],
    center: [f32; 2],
    size: [f32; 2],
}

fn placement_footprint_geometry(
    footprint: sow_core::building::BuildingFootprint,
    input: &InputState,
) -> PlacementFootprintGeometry {
    let left = footprint.left as f32;
    let top = footprint.top as f32;
    let center_world = [
        left + footprint.width as f32 * 0.5,
        top + footprint.height as f32 * 0.5,
    ];
    let center = input.world_to_screen(center_world);
    let top_y = input.world_to_screen([center_world[0], top])[1];
    let bottom_y = input.world_to_screen([center_world[0], top + footprint.height as f32])[1];
    PlacementFootprintGeometry {
        top_left: [input.camera_x + left * input.camera_zoom, top_y],
        center,
        size: [footprint.width as f32 * input.camera_zoom, bottom_y - top_y],
    }
}

fn placement_preview_colors(site_valid: bool, can_confirm: bool) -> PlacementPreviewColors {
    if !site_valid {
        PlacementPreviewColors {
            fill: None,
            line: [1.0, 0.55, 0.48, 1.0],
            building: [1.0, 0.28, 0.28, 0.94],
        }
    } else if can_confirm {
        PlacementPreviewColors {
            fill: Some([0.035, 0.26, 0.06, 1.0]),
            line: [0.66, 0.97, 0.45, 1.0],
            building: [1.0, 1.0, 1.0, 0.94],
        }
    } else {
        PlacementPreviewColors {
            fill: Some([0.32, 0.36, 0.38, 1.0]),
            line: [0.75, 0.80, 0.82, 1.0],
            building: [1.0, 1.0, 1.0, 0.94],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PlacementGridMetrics {
    inner_line_px: f32,
    outer_border_px: f32,
    draw_inner_grid: bool,
}

fn placement_grid_metrics(zoom: f32, sf: f32) -> PlacementGridMetrics {
    let sf = sf.max(0.01);
    PlacementGridMetrics {
        inner_line_px: sf,
        outer_border_px: 2.0 * sf,
        draw_inner_grid: zoom / sf >= 4.0,
    }
}

fn render_building_footprint_fill(
    text: &mut TextRenderer,
    top_left: [f32; 2],
    size: [f32; 2],
    fill: Option<[f32; 4]>,
) {
    if let Some(fill) = fill {
        text.push_rect(top_left, size, fill);
    }
}

fn render_building_footprint_grid(
    text: &mut TextRenderer,
    footprint: sow_core::building::BuildingFootprint,
    top_left: [f32; 2],
    size: [f32; 2],
    zoom: f32,
    metrics: PlacementGridMetrics,
    color: [f32; 4],
) {
    let [left, top] = top_left;
    let [width, height] = size;
    if metrics.draw_inner_grid {
        for i in 1..footprint.width {
            let x = left + i as f32 * zoom - metrics.inner_line_px * 0.5;
            text.push_rect([x, top], [metrics.inner_line_px, height], color);
        }
        for i in 1..footprint.height {
            let y = top + i as f32 * zoom - metrics.inner_line_px * 0.5;
            text.push_rect([left, y], [width, metrics.inner_line_px], color);
        }
    }
    let rim = metrics.outer_border_px;
    for (pos, border_size) in [
        ([left - rim, top - rim], [width + 2.0 * rim, rim]),
        ([left - rim, top + height], [width + 2.0 * rim, rim]),
        ([left - rim, top], [rim, height]),
        ([left + width, top], [rim, height]),
    ] {
        text.push_rect(pos, border_size, color);
    }
}

fn render_relief_footprint(
    text: &mut TextRenderer,
    footprint: sow_core::building::BuildingFootprint,
    input: &InputState,
    fill: Option<[f32; 4]>,
    grid: Option<(PlacementGridMetrics, [f32; 4])>,
) {
    let project = |x: u32, y: u32| {
        input.world_to_screen([
            footprint.left as f32 + x as f32,
            footprint.top as f32 + y as f32,
        ])
    };
    if let Some(fill) = fill {
        for col in 0..footprint.width {
            let [left, top] = project(col, 0);
            let [right, right_top] = project(col + 1, 0);
            let bottom = project(col, footprint.height)[1];
            let right_bottom = project(col + 1, footprint.height)[1];
            text.push_rect_with_y_offsets(
                [left, top],
                [right - left, bottom - top],
                [0.0, right_top - top, 0.0, right_bottom - bottom],
                fill,
            );
        }
    }
    if let Some((metrics, color)) = grid {
        for row in 0..=footprint.height {
            let thickness = if row == 0 || row == footprint.height {
                metrics.outer_border_px
            } else if metrics.draw_inner_grid {
                metrics.inner_line_px
            } else {
                continue;
            };
            for col in 0..footprint.width {
                let [left, y] = project(col, row);
                let [right, next_y] = project(col + 1, row);
                let rise = next_y - y;
                text.push_rect_with_y_offsets(
                    [left, y - thickness * 0.5],
                    [right - left, thickness],
                    [0.0, rise, 0.0, rise],
                    color,
                );
            }
        }
        for col in 0..=footprint.width {
            let thickness = if col == 0 || col == footprint.width {
                metrics.outer_border_px
            } else if metrics.draw_inner_grid {
                metrics.inner_line_px
            } else {
                continue;
            };
            let [x, top] = project(col, 0);
            let bottom = project(col, footprint.height)[1];
            text.push_rect([x - thickness * 0.5, top], [thickness, bottom - top], color);
        }
    }
}

fn render_placement_conflicts(
    text: &mut TextRenderer,
    map: &sow_core::map::GameMap,
    building_grid: &sow_core::building::BuildingGrid,
    kind: BuildingKind,
    owner_id: u16,
    anchor: [u32; 2],
    input: &InputState,
    sf: f32,
) {
    let [tile_x, tile_y] = anchor;
    let radius = PLACEMENT_CONFLICT_RADIUS;
    let zoom = input.camera_zoom;
    for y in tile_y.saturating_sub(radius)..=tile_y.saturating_add(radius).min(map.height - 1) {
        for x in tile_x.saturating_sub(radius)..=tile_x.saturating_add(radius).min(map.width - 1) {
            let terrain = map.terrain[map.ref_id(x, y)].as_byte();
            if sow_core::building::validate_building_cell(
                kind,
                owner_id,
                map.owner_id(x, y),
                terrain,
            )
            .is_ok()
                && !building_grid
                    .iter_all_in_range(x, y, 0)
                    .any(|building| building.x == x && building.y == y)
            {
                continue;
            }

            let distance = tile_x.abs_diff(x).max(tile_y.abs_diff(y));
            let strength = 1.0 - 0.20 * distance as f32;
            let fill = [0.58, 0.045, 0.06, 0.36 * strength];
            if input.tabletop.is_some() {
                render_relief_footprint(
                    text,
                    sow_core::building::BuildingFootprint {
                        left: x as i32,
                        top: y as i32,
                        width: 1,
                        height: 1,
                    },
                    input,
                    Some(fill),
                    None,
                );
                continue;
            }
            let top_left = input.world_to_screen([x as f32, y as f32]);
            if zoom >= 6.0 * sf {
                text.push_rounded_rect(
                    [top_left[0] + zoom * 0.5, top_left[1] + zoom * 0.5],
                    [zoom - 1.25 * sf; 2],
                    0.08,
                    fill,
                    [1.0, 0.29, 0.25, 0.55 * strength],
                    sf,
                );
            } else {
                text.push_rect(top_left, [zoom; 2], fill);
            }
        }
    }
}

fn render_building_placement_preview(
    text: &mut TextRenderer,
    sim: &SimState,
    ui: &UiState,
    input: &InputState,
    sf: f32,
    can_confirm: bool,
    now: Instant,
) {
    let Some(placement) = ui.app.hud_state.building_placement.filter(|p| !p.pending) else {
        return;
    };
    let kind = placement.kind;
    let reduced_motion = ui.app.settings_state.reduced_motion;
    let Some(engine) = sim.engine.as_ref() else {
        return;
    };
    let map = &engine.state.map;
    let zoom = input.camera_zoom;
    if !zoom.is_finite()
        || zoom <= 0.0
        || placement.tile_idx >= map.width.saturating_mul(map.height)
    {
        return;
    }
    let my_id = sim.my_player_id.unwrap_or(0);
    let cities = if engine.legacy_building_rules {
        Vec::new()
    } else {
        sow_core::building::city_anchors_from_buildings(&engine.buildings, map.width)
    };
    let site_legal = if engine.legacy_building_rules {
        sow_core::building::validate_structure_site(
            map,
            my_id,
            kind,
            placement.tile_idx,
            &engine.building_grid,
        )
        .is_ok()
    } else {
        sow_core::building::validate_match_structure_site(
            map,
            my_id,
            kind,
            placement.tile_idx,
            &engine.building_grid,
            &cities,
            placement.city_id,
            &engine.state.config,
        )
        .is_ok()
    };
    let (tile_x, tile_y) = (
        placement.tile_idx % map.width,
        placement.tile_idx / map.width,
    );
    let target_visible = crate::input::placement::footprint_in_view(
        kind, tile_x, tile_y, map.width, map.height, input,
    );
    let site_valid = site_legal && target_visible;
    let footprint = sow_core::building::BuildingFootprint::at(kind, tile_x, tile_y);
    let geometry = placement_footprint_geometry(footprint, input);
    let center_px = geometry.center;
    let footprint_size_px = geometry.size;
    let footprint_top_left = geometry.top_left;
    let colors = placement_preview_colors(site_valid, can_confirm);
    let mut metrics = placement_grid_metrics(zoom, sf);
    metrics.draw_inner_grid &= site_valid;
    let relief = input.tabletop.is_some();
    if relief {
        render_relief_footprint(text, footprint, input, colors.fill, None);
    } else {
        render_building_footprint_fill(text, footprint_top_left, footprint_size_px, colors.fill);
    }
    render_placement_conflicts(
        text,
        map,
        &engine.building_grid,
        kind,
        my_id,
        [tile_x, tile_y],
        input,
        sf,
    );
    if relief {
        render_relief_footprint(text, footprint, input, None, Some((metrics, colors.line)));
    } else {
        render_building_footprint_grid(
            text,
            footprint,
            footprint_top_left,
            footprint_size_px,
            zoom,
            metrics,
            colors.line,
        );
    }
    let dragging = input.building_drag.is_some();
    // The ghost wears the level this site will actually build with the player's current gold,
    // from the same canonical quote the dock and the build intent use.
    let level = engine
        .foundation_quote_at(my_id, kind, placement.tile_idx)
        .map_or(
            ui.app.hud_state.building_foundation_levels[kind as usize],
            |(level, _, _)| level,
        )
        .max(1);
    let sprite_size = building_sprite_size(
        building_footprint_marker_size(kind, zoom / sf, BUILDING_MIN_MARKER_SIZE),
        sf,
        1,
    );
    let lift = if dragging && !ui.app.settings_state.reduced_motion {
        5.0 * sf
    } else {
        0.0
    };
    if dragging {
        let shade = [0.0, 0.0, 0.0, 0.16];
        if relief {
            render_relief_footprint(text, footprint, input, Some(shade), None);
        } else {
            text.push_rect(footprint_top_left, footprint_size_px, shade);
        }
    }
    let sprite_center = [center_px[0], center_px[1] - lift];
    if let Some(uv_rect) = crate::render::gpu::building_sprite_uv(kind, level) {
        text.push_building_sprite(sprite_center, sprite_size, uv_rect, colors.building);
    }
    if kind == BuildingKind::City {
        let initial_radius = sow_core::building::city_construction_radius(level, &sim.config)
            as f32
            * input.camera_zoom;
        push_range_field(
            text,
            center_px,
            initial_radius,
            RangeFieldStyle::Territory,
            None,
            0.9,
            1.0,
            sf,
            reduced_motion,
            now,
        );
        for &city in &cities {
            if sow_core::building::city_blocks_foundation(city, my_id, tile_x, tile_y) {
                let c_screen = input.world_to_screen([city.x as f32 + 0.5, city.y as f32 + 0.5]);
                push_range_field(
                    text,
                    c_screen,
                    sow_core::building::CITY_MIN_SPACING as f32 * input.camera_zoom,
                    RangeFieldStyle::Forbidden,
                    None,
                    0.9,
                    1.0,
                    sf,
                    reduced_motion,
                    now,
                );
            }
        }
    } else if !engine.legacy_building_rules {
        let anchor_city = placement
            .city_id
            .and_then(|cid| {
                cities
                    .iter()
                    .find(|c| c.id == cid && c.owner_id == my_id)
                    .copied()
            })
            .or_else(|| {
                sow_core::building::owning_city_for_coord(
                    my_id,
                    tile_x,
                    tile_y,
                    &cities,
                    &sim.config,
                )
            });
        if let Some(city) = anchor_city {
            let c_screen = input.world_to_screen([city.x as f32 + 0.5, city.y as f32 + 0.5]);
            let range = sow_core::building::city_construction_radius(city.active_level, &sim.config)
                as f32
                * input.camera_zoom;
            push_range_field(
                text,
                c_screen,
                range,
                RangeFieldStyle::Territory,
                None,
                0.9,
                1.0,
                sf,
                reduced_motion,
                now,
            );
        }
    }
    if kind == BuildingKind::Tower {
        let range_multiplier = engine.state.player(my_id).map_or(1.0, |player| {
            player.leader.tower_range_multiplier() * player.era_bonus.tower_range_multiplier
        });
        let range = sow_core::building::tower_range_for_level(1, &sim.config, range_multiplier);
        push_range_field(
            text,
            center_px,
            range as f32 * input.camera_zoom,
            RangeFieldStyle::Defense,
            None,
            0.9,
            1.0,
            sf,
            reduced_motion,
            now,
        );
    } else if kind == BuildingKind::SAM {
        push_range_field(
            text,
            center_px,
            sow_core::execution::sam::sam_range(1) * input.camera_zoom,
            RangeFieldStyle::AirDefense,
            None,
            0.9,
            1.0,
            sf,
            reduced_motion,
            now,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn ensure_cached_buildings(
    cache: &mut BuildingRenderCache,
    snapshot: &SimSnapshot,
    map_w: u32,
    fog_visible: &sow_core::bitset::DenseBitSet,
    lod: BuildingLod,
    my_id: u16,
    fog_of_war: bool,
    selected_tile: Option<u32>,
) {
    let map_w = map_w.max(1);
    let buildings_fp = cache.cached_buildings_fingerprint(snapshot);
    let fog_tick = fog_of_war.then_some(snapshot.tick);
    if !cache.matches(
        fog_tick,
        buildings_fp,
        map_w,
        lod,
        my_id,
        fog_of_war,
        selected_tile,
    ) {
        collect_buildings(
            snapshot,
            map_w,
            lod,
            my_id,
            fog_of_war,
            fog_visible,
            selected_tile,
            buildings_fp,
            cache,
        );
        cache.tick = fog_tick;
        cache.buildings_fp = buildings_fp;
        cache.map_w = map_w;
        cache.lod = Some(lod);
        cache.player_id = my_id;
        cache.fog_of_war = fog_of_war;
        cache.selected_tile = selected_tile;
    }
}

fn cached_buildings<'a>(
    ui: &'a mut UiState,
    snapshot: &SimSnapshot,
    sim: &SimState,
    lod: BuildingLod,
    my_id: u16,
    fog_of_war: bool,
    selected_tile: Option<u32>,
) -> &'a [RenderedBuilding] {
    ensure_cached_buildings(
        &mut ui.building_render_cache,
        snapshot,
        sim.map_w.max(1),
        &sim.fog_visible,
        lod,
        my_id,
        fog_of_war,
        selected_tile,
    );
    &ui.building_render_cache.buildings
}

#[inline]
fn building_sort_key(
    b: &RenderedBuilding,
    my_id: u16,
    selected_tile: Option<u32>,
) -> (bool, bool, u8, u8, bool, std::cmp::Reverse<u32>) {
    (
        selected_tile == Some(b.tile_idx),
        b.local_work,
        building_priority_rank(b.kind),
        b.level,
        b.owner_id == my_id,
        std::cmp::Reverse(b.tile_idx),
    )
}

#[allow(clippy::too_many_arguments)]
fn collect_buildings(
    snapshot: &SimSnapshot,
    map_w: u32,
    lod: BuildingLod,
    my_id: u16,
    fog_of_war: bool,
    fog_visible: &sow_core::bitset::DenseBitSet,
    selected_tile: Option<u32>,
    buildings_fp: u64,
    cache: &mut BuildingRenderCache,
) {
    const FALLBACK_OWNER_RGB: [f32; 3] = [0.62, 0.64, 0.68];

    let map_w = map_w.max(1);
    cache.buildings.clear();
    cache.scratch_candidates.clear();
    if cache.work_tick != Some(snapshot.tick)
        || cache.work_owner != Some(my_id)
        || cache.work_map_w != map_w
        || cache.work_fp != buildings_fp
    {
        cache.rebuild_building_index(snapshot, map_w, my_id, buildings_fp);
    }

    cache.owner_colors.fill(None);
    let max_player_id = snapshot
        .players
        .iter()
        .map(|p| usize::from(p.id))
        .max()
        .unwrap_or(0);
    if cache.owner_colors.len() <= max_player_id {
        cache.owner_colors.resize(max_player_id + 1, None);
    }
    for player in &snapshot.players {
        let c = super::nameplates::player_color(player);
        cache.owner_colors[usize::from(player.id)] = Some([c[0], c[1], c[2]]);
    }

    for building in &snapshot.buildings {
        if building.kind != BuildingKind::City && cache.city_levels.contains_key(&building.tile_idx)
        {
            continue;
        }
        // Filter Fog of War BEFORE spatial thinning so hidden enemy structures never suppress
        // visible nearby structures.
        if fog_of_war && building.owner_id != my_id && !fog_visible.contains(building.tile_idx) {
            continue;
        }
        let local_job = if building.owner_id == my_id {
            cache
                .work_by_tile
                .get(&building.tile_idx)
                .and_then(|&idx| cache.active_work.get(idx))
                .filter(|entry| building.kind == BuildingKind::City || entry.id == building.id)
        } else {
            None
        };
        let local_construction = (building.owner_id == my_id && building.under_construction)
            || local_job.is_some_and(|entry| entry.priority > 1);
        let local_work = local_construction || local_job.is_some_and(|entry| !entry.recovering);
        if !lod.show_districts
            && building.kind.is_non_city()
            && selected_tile != Some(building.tile_idx)
            && !local_work
        {
            continue;
        }
        let [bx, by] = building_world_center(building.kind, building.tile_idx, map_w);
        let owner_rgb = cache
            .owner_colors
            .get(usize::from(building.owner_id))
            .copied()
            .flatten()
            .unwrap_or(FALLBACK_OWNER_RGB);
        cache.scratch_candidates.push(RenderedBuilding {
            id: building.id,
            bx,
            by,
            kind: building.kind,
            level: building_visual_level(building),
            under_construction: building.under_construction,
            local_construction,
            local_work,
            owner_id: building.owner_id,
            tile_idx: building.tile_idx,
            owner_rgb,
            stack_hint: false,
        });
    }

    if !lod.needs_spatial_thinning() {
        std::mem::swap(&mut cache.buildings, &mut cache.scratch_candidates);
        // Close zoom: sort back-to-front by Y for natural isometric overlap, keeping selected last.
        cache.buildings.sort_unstable_by(|a, b| {
            (selected_tile == Some(a.tile_idx))
                .cmp(&(selected_tile == Some(b.tile_idx)))
                .then_with(|| a.by.partial_cmp(&b.by).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.bx.partial_cmp(&b.bx).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.tile_idx.cmp(&b.tile_idx))
        });
        return;
    }

    // Sort descending by strategic priority: highest-priority buildings claim spatial slots first
    // and end up at the back of `cache.buildings` after reversal so they paint on top.
    cache.scratch_candidates.sort_unstable_by(|a, b| {
        building_sort_key(b, my_id, selected_tile).cmp(&building_sort_key(a, my_id, selected_tile))
    });

    // World-anchored spatial-hash thinning (3×3 neighborhood Euclidean distance check).
    // Uses an intrusive linked list (`spatial_heads` + `spatial_next`) for zero per-bucket allocs.
    cache.spatial_heads.clear();
    cache.spatial_next.clear();

    let same_owner_dist = lod.min_spacing_px / lod.quantized_zoom;
    let same_owner_dist_sq = same_owner_dist * same_owner_dist;
    let diff_owner_dist = same_owner_dist * BUILDING_DIFF_OWNER_SPACING_RATIO;
    let diff_owner_dist_sq = diff_owner_dist * diff_owner_dist;
    let cell_size = same_owner_dist.max(1.0);

    for candidate in cache.scratch_candidates.drain(..) {
        let cell_x = (candidate.bx / cell_size).floor() as i32;
        let cell_y = (candidate.by / cell_size).floor() as i32;
        let must_keep = selected_tile == Some(candidate.tile_idx);

        let mut suppressed = false;
        if !must_keep {
            'neighbors: for dy in -1..=1 {
                for dx in -1..=1 {
                    let mut idx_opt = cache
                        .spatial_heads
                        .get(&(cell_x + dx, cell_y + dy))
                        .copied();
                    while let Some(kept_idx) = idx_opt {
                        let kept = &mut cache.buildings[kept_idx];
                        let ddx = candidate.bx - kept.bx;
                        let ddy = candidate.by - kept.by;
                        let dist_sq = ddx * ddx + ddy * ddy;
                        let same_owner = kept.owner_id == candidate.owner_id;
                        let limit_sq = if same_owner {
                            same_owner_dist_sq
                        } else {
                            diff_owner_dist_sq
                        };
                        if dist_sq < limit_sq {
                            if same_owner {
                                kept.stack_hint = true;
                            }
                            suppressed = true;
                            break 'neighbors;
                        }
                        let next = cache.spatial_next[kept_idx];
                        idx_opt = (next != usize::MAX).then_some(next);
                    }
                }
            }
        }

        if !suppressed {
            let kept_idx = cache.buildings.len();
            cache.buildings.push(candidate);
            let prev_head = cache
                .spatial_heads
                .insert((cell_x, cell_y), kept_idx)
                .unwrap_or(usize::MAX);
            cache.spatial_next.push(prev_head);
        }
    }

    // Reverse so lowest-priority markers paint first and highest-priority (Selected, Silo, City,
    // SAM) paint last on top.
    cache.buildings.reverse();
}
