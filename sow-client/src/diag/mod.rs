//! Client diagnostics switch + sim-tick / frame / GPU / bridge profiler.
//!
//! Verbose `[DIAG NET]`/`[DIAG SIM TICK]` logging is OFF by default in
//! production; enable with `?diag=1` in the URL. Rolling performance capture
//! (no console spam) activates with `?perf=1`, `?diag=1`, or `SOW_perf_capture(true)`.

use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    time::Duration,
};

mod report;
pub use report::format_perf_report_json;

static ENABLED: AtomicBool = AtomicBool::new(false);
static PERF_CAPTURE: AtomicBool = AtomicBool::new(cfg!(any(feature = "dev", debug_assertions)));

/// Ring buffer of the last N sim-tick durations in microseconds.
const CAP: usize = 128;
/// Anomaly threshold: one lockstep tick should cost far below its 100 ms slot.
const TICK_WARN_US: u64 = 80_000;

static RING: [AtomicUsize; CAP] = [const { AtomicUsize::new(0) }; CAP];
static IDX: AtomicUsize = AtomicUsize::new(0);

const STARTUP_WINDOW: Duration = Duration::from_secs(2);
const STARTUP_METRIC_COUNT: usize = 14;
const ROLLING_FRAME_CAP: usize = 120;
const ROLLING_TICK_CAP: usize = 60;
const MAX_SPIKES: usize = 5;
const METRIC_COUNT: usize = 28;

#[derive(Clone, Copy)]
pub(crate) enum StartupMetric {
    RenderFrame,
    UpdateSim,
    NameplateSample,
    LandCacheRebuild,
    SurfaceAcquire,
    GpuWait,
    GpuSubmit,
    WorldRender,
    MapUpdate,
    UiRender,
    WorldOverlays,
    NameplateRender,
    MenuPublish,
    TextDraw,
    SimApplyIntents,
    SimAnalytics,
    SimEventsFx,
    SimHudSync,
    FogVisibility,
    MapDraw,
    BlastsRender,
    MoversRender,
    BuildingsRender,
    FeedbackRender,
    EmoteBubblesRender,
    MenuRustBuild,
    MenuJsCall,
    HoverPublish,
}

impl StartupMetric {
    pub(super) const ALL_NAMES: [&'static str; METRIC_COUNT] = [
        "render_frame",
        "update_sim",
        "nameplate_sample",
        "land_cache_rebuild",
        "surface_acquire",
        "gpu_wait",
        "gpu_submit",
        "world_render",
        "map_update",
        "ui_render",
        "world_overlays",
        "nameplate_render",
        "menu_publish",
        "text_draw",
        "sim_apply_intents",
        "sim_analytics",
        "sim_events_fx",
        "sim_hud_sync",
        "fog_visibility",
        "map_draw",
        "blasts_render",
        "movers_render",
        "buildings_render",
        "feedback_render",
        "emote_bubbles_render",
        "menu_rust_build",
        "menu_js_call",
        "hover_publish",
    ];

    pub(super) const fn index(self) -> usize {
        match self {
            Self::RenderFrame => 0,
            Self::UpdateSim => 1,
            Self::NameplateSample => 2,
            Self::LandCacheRebuild => 3,
            Self::SurfaceAcquire => 4,
            Self::GpuWait => 5,
            Self::GpuSubmit => 6,
            Self::WorldRender => 7,
            Self::MapUpdate => 8,
            Self::UiRender => 9,
            Self::WorldOverlays => 10,
            Self::NameplateRender => 11,
            Self::MenuPublish => 12,
            Self::TextDraw => 13,
            Self::SimApplyIntents => 14,
            Self::SimAnalytics => 15,
            Self::SimEventsFx => 16,
            Self::SimHudSync => 17,
            Self::FogVisibility => 18,
            Self::MapDraw => 19,
            Self::BlastsRender => 20,
            Self::MoversRender => 21,
            Self::BuildingsRender => 22,
            Self::FeedbackRender => 23,
            Self::EmoteBubblesRender => 24,
            Self::MenuRustBuild => 25,
            Self::MenuJsCall => 26,
            Self::HoverPublish => 27,
        }
    }
}

pub(super) struct MetricRing {
    pub(super) samples: [u64; ROLLING_FRAME_CAP],
    pub(super) len: usize,
    pub(super) cursor: usize,
}

impl Default for MetricRing {
    fn default() -> Self {
        Self {
            samples: [0; ROLLING_FRAME_CAP],
            len: 0,
            cursor: 0,
        }
    }
}

impl MetricRing {
    #[inline]
    pub(super) fn push(&mut self, value: u64) {
        self.samples[self.cursor] = value;
        self.cursor = (self.cursor + 1) % ROLLING_FRAME_CAP;
        if self.len < ROLLING_FRAME_CAP {
            self.len += 1;
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct MapUpdateSample {
    pub(super) elapsed_us: u64,
    pub(super) dirty_tile_updates: u32,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct GpuFrameStats {
    pub text_instances: u32,
    pub text_bytes: u32,
    pub building_rendered: u32,
    pub mover_sprites: u32,
    pub mover_trails: u32,
    pub nuke_sprites: u32,
    pub nuke_trails: u32,
    pub blast_ground: u32,
    pub blast_air: u32,
    pub map_owner_chunks: u32,
    pub map_clock_chunks: u32,
    pub map_capture_chunks: u32,
    pub map_full_upload: bool,
    pub capture_ramps: u32,
    pub draw_passes: u32,
    pub camera_zoom: f32,
}

#[derive(Clone, Copy, Default)]
pub(super) struct FrameSpike {
    pub(super) tick: u64,
    pub(super) frame_us: u64,
    pub(super) update_sim_us: u64,
    pub(super) world_render_us: u64,
    pub(super) ui_render_us: u64,
    pub(super) gpu_wait_us: u64,
    pub(super) menu_publish_us: u64,
    pub(super) ticks_processed: u32,
    pub(super) dirty_tiles: u32,
    pub(super) text_instances: u32,
}

pub(super) struct RollingPerfState {
    pub(super) frame_rings: [MetricRing; METRIC_COUNT],
    pub(super) last_frame_us: [u64; METRIC_COUNT],
    pub(super) map_update_samples: [MapUpdateSample; ROLLING_FRAME_CAP],
    pub(super) map_update_len: usize,
    pub(super) map_update_cursor: usize,
    pub(super) last_dirty_tiles: u32,
    pub(super) tick_profiles: [sow_core::engine::TickProfile; ROLLING_TICK_CAP],
    pub(super) tick_len: usize,
    pub(super) tick_cursor: usize,
    pub(super) last_profile: Option<sow_core::engine::TickProfile>,
    pub(super) ticks_per_frame: MetricRing,
    pub(super) last_ticks_per_frame: u32,
    pub(super) catchup_frames: u64,
    pub(super) menu_payload_bytes: MetricRing,
    pub(super) menu_publish_count: u64,
    pub(super) menu_total_bytes: u64,
    pub(super) capture_started_at: Option<web_time::Instant>,
    pub(super) last_gpu: GpuFrameStats,
    pub(super) max_gpu: GpuFrameStats,
    pub(super) map_full_uploads_in_window: u64,
    pub(super) slowest_frames: Vec<FrameSpike>,
    pub(super) slowest_ticks: Vec<sow_core::engine::TickProfile>,
}

impl Default for RollingPerfState {
    fn default() -> Self {
        Self {
            frame_rings: std::array::from_fn(|_| MetricRing::default()),
            last_frame_us: [0; METRIC_COUNT],
            map_update_samples: [MapUpdateSample::default(); ROLLING_FRAME_CAP],
            map_update_len: 0,
            map_update_cursor: 0,
            last_dirty_tiles: 0,
            tick_profiles: [sow_core::engine::TickProfile::default(); ROLLING_TICK_CAP],
            tick_len: 0,
            tick_cursor: 0,
            last_profile: None,
            ticks_per_frame: MetricRing::default(),
            last_ticks_per_frame: 0,
            catchup_frames: 0,
            menu_payload_bytes: MetricRing::default(),
            menu_publish_count: 0,
            menu_total_bytes: 0,
            capture_started_at: Some(web_time::Instant::now()),
            last_gpu: GpuFrameStats::default(),
            max_gpu: GpuFrameStats::default(),
            map_full_uploads_in_window: 0,
            slowest_frames: Vec::with_capacity(MAX_SPIKES + 1),
            slowest_ticks: Vec::with_capacity(MAX_SPIKES + 1),
        }
    }
}

#[derive(Default)]
struct StartupPerfWindow {
    started_at: Option<web_time::Instant>,
    samples_us: [Vec<u64>; STARTUP_METRIC_COUNT],
    cache_prepare_cpu_us: u64,
    cache_prepare_wall_us: u64,
    cache_prepare_step_max_us: u64,
    active: bool,
    reported: bool,
}

thread_local! {
    static STARTUP_PERF: RefCell<StartupPerfWindow> = RefCell::new(StartupPerfWindow::default());
    pub(super) static ROLLING_PERF: RefCell<RollingPerfState> = RefCell::new(RollingPerfState::default());
}

#[inline]
pub fn perf_capture_enabled() -> bool {
    PERF_CAPTURE.load(Ordering::Relaxed)
}

pub fn set_perf_capture(on: bool) {
    PERF_CAPTURE.store(on, Ordering::Relaxed);
    if !on {
        return;
    }
    reset_perf_capture();
}

pub fn reset_perf_capture() {
    ROLLING_PERF.with(|state| {
        *state.borrow_mut() = RollingPerfState::default();
    });
}

pub(crate) fn record_tick_profile(profile: sow_core::engine::TickProfile) {
    if !perf_capture_enabled() {
        return;
    }
    ROLLING_PERF.with(|state| {
        let mut state = state.borrow_mut();
        let idx = state.tick_cursor;
        state.tick_profiles[idx] = profile;
        state.tick_cursor = (idx + 1) % ROLLING_TICK_CAP;
        if state.tick_len < ROLLING_TICK_CAP {
            state.tick_len += 1;
        }
        state.last_profile = Some(profile);
        if state.slowest_ticks.len() < MAX_SPIKES
            || state
                .slowest_ticks
                .last()
                .is_some_and(|tail| profile.total_us > tail.total_us)
        {
            state.slowest_ticks.push(profile);
            state
                .slowest_ticks
                .sort_unstable_by(|a, b| b.total_us.cmp(&a.total_us));
            state.slowest_ticks.truncate(MAX_SPIKES);
        }
    });
}

pub(crate) fn record_ticks_per_frame(ticks: u32) {
    if !perf_capture_enabled() {
        return;
    }
    ROLLING_PERF.with(|state| {
        let mut state = state.borrow_mut();
        state.ticks_per_frame.push(u64::from(ticks));
        state.last_ticks_per_frame = ticks;
        if ticks > 1 {
            state.catchup_frames = state.catchup_frames.saturating_add(1);
        }
    });
}

pub(crate) fn record_menu_payload_bytes(bytes: usize) {
    if !perf_capture_enabled() {
        return;
    }
    ROLLING_PERF.with(|state| {
        let mut state = state.borrow_mut();
        let bytes_u64 = bytes as u64;
        state.menu_payload_bytes.push(bytes_u64);
        state.menu_publish_count = state.menu_publish_count.saturating_add(1);
        state.menu_total_bytes = state.menu_total_bytes.saturating_add(bytes_u64);
    });
}

pub(crate) fn record_gpu_frame_stats(stats: GpuFrameStats) {
    if !perf_capture_enabled() {
        return;
    }
    ROLLING_PERF.with(|state| {
        let mut state = state.borrow_mut();
        state.last_gpu = stats;
        if stats.map_full_upload {
            state.map_full_uploads_in_window = state.map_full_uploads_in_window.saturating_add(1);
        }
        state.max_gpu.text_instances = state.max_gpu.text_instances.max(stats.text_instances);
        state.max_gpu.text_bytes = state.max_gpu.text_bytes.max(stats.text_bytes);
        state.max_gpu.building_rendered =
            state.max_gpu.building_rendered.max(stats.building_rendered);
        state.max_gpu.mover_sprites = state.max_gpu.mover_sprites.max(stats.mover_sprites);
        state.max_gpu.mover_trails = state.max_gpu.mover_trails.max(stats.mover_trails);
        state.max_gpu.nuke_sprites = state.max_gpu.nuke_sprites.max(stats.nuke_sprites);
        state.max_gpu.nuke_trails = state.max_gpu.nuke_trails.max(stats.nuke_trails);
        state.max_gpu.blast_ground = state.max_gpu.blast_ground.max(stats.blast_ground);
        state.max_gpu.blast_air = state.max_gpu.blast_air.max(stats.blast_air);
        state.max_gpu.map_owner_chunks =
            state.max_gpu.map_owner_chunks.max(stats.map_owner_chunks);
        state.max_gpu.map_clock_chunks =
            state.max_gpu.map_clock_chunks.max(stats.map_clock_chunks);
        state.max_gpu.map_capture_chunks = state
            .max_gpu
            .map_capture_chunks
            .max(stats.map_capture_chunks);
        state.max_gpu.capture_ramps = state.max_gpu.capture_ramps.max(stats.capture_ramps);
        state.max_gpu.draw_passes = state.max_gpu.draw_passes.max(stats.draw_passes);
    });
}

pub(crate) fn record_frame_complete(frame_us: u64, tick: u64) {
    if !perf_capture_enabled() {
        return;
    }
    ROLLING_PERF.with(|state| {
        let mut state = state.borrow_mut();
        if state.slowest_frames.len() < MAX_SPIKES
            || state
                .slowest_frames
                .last()
                .is_some_and(|tail| frame_us > tail.frame_us)
        {
            let spike = FrameSpike {
                tick,
                frame_us,
                update_sim_us: state.last_frame_us[StartupMetric::UpdateSim.index()],
                world_render_us: state.last_frame_us[StartupMetric::WorldRender.index()],
                ui_render_us: state.last_frame_us[StartupMetric::UiRender.index()],
                gpu_wait_us: state.last_frame_us[StartupMetric::GpuWait.index()],
                menu_publish_us: state.last_frame_us[StartupMetric::MenuPublish.index()],
                ticks_processed: state.last_ticks_per_frame,
                dirty_tiles: state.last_dirty_tiles,
                text_instances: state.last_gpu.text_instances,
            };
            state.slowest_frames.push(spike);
            state
                .slowest_frames
                .sort_unstable_by(|a, b| b.frame_us.cmp(&a.frame_us));
            state.slowest_frames.truncate(MAX_SPIKES);
        }
        state.last_ticks_per_frame = 0;
        state.last_dirty_tiles = 0;
    });
}

pub(crate) fn start_startup_perf_window(cache_build: Option<(u64, u64, u64)>) {
    if !enabled() {
        return;
    }
    STARTUP_PERF.with(|window| {
        let mut window = window.borrow_mut();
        *window = StartupPerfWindow::default();
        window.started_at = Some(web_time::Instant::now());
        window.active = true;
        if let Some((cpu_us, wall_us, max_step_us)) = cache_build {
            window.cache_prepare_cpu_us = cpu_us;
            window.cache_prepare_wall_us = wall_us;
            window.cache_prepare_step_max_us = max_step_us;
        }
        for samples in &mut window.samples_us {
            samples.reserve(120);
        }
    });
}

#[inline]
pub(crate) fn startup_perf_timer() -> Option<web_time::Instant> {
    if perf_capture_enabled() {
        return Some(web_time::Instant::now());
    }
    if !enabled() {
        return None;
    }
    STARTUP_PERF.with(|window| {
        let window = window.borrow();
        if !window.active {
            return None;
        }
        let started_at = window.started_at?;
        let now = web_time::Instant::now();
        (!window.reported && now.duration_since(started_at) < STARTUP_WINDOW).then_some(now)
    })
}

pub(crate) fn record_startup_perf(metric: StartupMetric, started_at: web_time::Instant) {
    let now = web_time::Instant::now();
    let elapsed_us = now.duration_since(started_at).as_micros() as u64;
    record_startup_perf_inner(metric, started_at, now, elapsed_us, None);
}

pub(crate) fn record_duration_us(metric: StartupMetric, elapsed_us: u64) {
    if !perf_capture_enabled() {
        return;
    }
    let now = web_time::Instant::now();
    record_startup_perf_inner(metric, now, now, elapsed_us, None);
}

pub(crate) fn record_map_update_perf(started_at: web_time::Instant, dirty_tile_updates: usize) {
    let now = web_time::Instant::now();
    let elapsed_us = now.duration_since(started_at).as_micros() as u64;
    record_startup_perf_inner(
        StartupMetric::MapUpdate,
        started_at,
        now,
        elapsed_us,
        Some(dirty_tile_updates.min(u32::MAX as usize) as u32),
    );
}

fn record_startup_perf_inner(
    metric: StartupMetric,
    started_at: web_time::Instant,
    now: web_time::Instant,
    elapsed_us: u64,
    dirty_tile_updates: Option<u32>,
) {
    let idx = metric.index();
    if perf_capture_enabled() {
        ROLLING_PERF.with(|state| {
            let mut state = state.borrow_mut();
            state.frame_rings[idx].push(elapsed_us);
            state.last_frame_us[idx] = elapsed_us;
            if let Some(dirty_tile_updates) = dirty_tile_updates {
                let sample_idx = state.map_update_cursor;
                state.map_update_samples[sample_idx] = MapUpdateSample {
                    elapsed_us,
                    dirty_tile_updates,
                };
                state.map_update_cursor = (sample_idx + 1) % ROLLING_FRAME_CAP;
                if state.map_update_len < ROLLING_FRAME_CAP {
                    state.map_update_len += 1;
                }
                state.last_dirty_tiles = dirty_tile_updates;
            }
        });
    }
    if !enabled() || idx >= STARTUP_METRIC_COUNT {
        return;
    }
    STARTUP_PERF.with(|window| {
        let mut window = window.borrow_mut();
        let Some(window_started_at) = window.started_at else {
            return;
        };
        if window.reported {
            return;
        }
        if started_at >= window_started_at
            && started_at.duration_since(window_started_at) < STARTUP_WINDOW
        {
            window.samples_us[idx].push(elapsed_us);
        }
        if now.duration_since(window_started_at) >= STARTUP_WINDOW {
            report_startup_perf(&mut window);
        }
    });
}

pub(crate) fn finish_startup_perf_window_if_due(now: web_time::Instant) {
    STARTUP_PERF.with(|window| {
        let mut window = window.borrow_mut();
        if window.started_at.is_some_and(|started_at| {
            now.checked_duration_since(started_at)
                .is_some_and(|elapsed| elapsed >= STARTUP_WINDOW)
        }) && !window.reported
        {
            report_startup_perf(&mut window);
        }
    });
}

fn report_startup_perf(window: &mut StartupPerfWindow) {
    if window.reported {
        return;
    }
    window.reported = true;
    window.active = false;
    let [
        frame,
        update,
        sample,
        rebuild,
        acquire,
        wait,
        submit,
        world,
        map_update,
        ui,
        overlays,
        nameplates,
        publish,
        text,
    ] = &mut window.samples_us;
    let frame = percentiles(frame);
    let update = percentiles(update);
    let sample = percentiles(sample);
    let rebuild = percentiles(rebuild);
    let acquire = percentiles(acquire);
    let wait = percentiles(wait);
    let submit = percentiles(submit);
    let world = percentiles(world);
    let map_update = percentiles(map_update);
    let ui = percentiles(ui);
    let overlays = percentiles(overlays);
    let nameplates = percentiles(nameplates);
    let publish = percentiles(publish);
    let text = percentiles(text);
    log::info!(
        "[STARTUP PERF] window_ms=2000 render_frame_us={}/{}/{} update_sim_us={}/{}/{} sample_nameplates_us={}/{}/{} land_cache_rebuild_us={}/{}/{} cache_prepare_cpu_us={} cache_prepare_wall_us={} cache_prepare_step_max_us={} surface_acquire_us={}/{}/{} gpu_wait_us={}/{}/{} gpu_submit_us={}/{}/{} world_render_us={}/{}/{} map_update_us={}/{}/{} ui_render_us={}/{}/{} world_overlays_us={}/{}/{} nameplate_render_us={}/{}/{} menu_publish_us={}/{}/{} text_draw_us={}/{}/{} (p50/p95/max)",
        frame.0,
        frame.1,
        frame.2,
        update.0,
        update.1,
        update.2,
        sample.0,
        sample.1,
        sample.2,
        rebuild.0,
        rebuild.1,
        rebuild.2,
        window.cache_prepare_cpu_us,
        window.cache_prepare_wall_us,
        window.cache_prepare_step_max_us,
        acquire.0,
        acquire.1,
        acquire.2,
        wait.0,
        wait.1,
        wait.2,
        submit.0,
        submit.1,
        submit.2,
        world.0,
        world.1,
        world.2,
        map_update.0,
        map_update.1,
        map_update.2,
        ui.0,
        ui.1,
        ui.2,
        overlays.0,
        overlays.1,
        overlays.2,
        nameplates.0,
        nameplates.1,
        nameplates.2,
        publish.0,
        publish.1,
        publish.2,
        text.0,
        text.1,
        text.2,
    );
}

pub(super) fn percentiles(samples: &mut Vec<u64>) -> (u64, u64, u64) {
    if samples.is_empty() {
        return (0, 0, 0);
    }
    samples.sort_unstable();
    let at = |q: f64| samples[((samples.len() as f64 * q).ceil() as usize).saturating_sub(1)];
    (at(0.50), at(0.95), *samples.last().unwrap_or(&0))
}

pub fn init_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    if on {
        PERF_CAPTURE.store(true, Ordering::Relaxed);
    }
}

pub fn init_from_url() {
    let search = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .unwrap_or_default();
    let diag_on = search.contains("diag=1");
    let perf_on = diag_on || search.contains("perf=1");
    init_enabled(diag_on);
    if perf_on && !diag_on {
        set_perf_capture(true);
    }
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Record one sim-tick duration. Returns `Some(dt_us)` when the tick was an
/// anomaly (slow enough to threaten the frame budget).
pub fn record_tick(duration_us: u64) -> Option<u64> {
    let i = IDX.fetch_add(1, Ordering::Relaxed) % CAP;
    RING[i].store(duration_us as usize, Ordering::Relaxed);
    (duration_us > TICK_WARN_US).then_some(duration_us)
}

fn snapshot_sorted() -> Vec<u64> {
    let mut v: Vec<u64> = RING
        .iter()
        .map(|a| a.load(Ordering::Relaxed) as u64)
        .filter(|&us| us > 0)
        .collect();
    v.sort_unstable();
    v
}

/// `(min_us, p95_us, max_us)` over the recent window.
pub fn percentiles_recent() -> (u64, u64, u64) {
    let v = snapshot_sorted();
    if v.is_empty() {
        return (0, 0, 0);
    }
    let p = |q: f64| v[((v.len() as f64 * q).ceil() as usize).saturating_sub(1)];
    (*v.first().unwrap_or(&0), p(0.95), *v.last().unwrap_or(&0))
}
