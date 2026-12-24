#![recursion_limit = "512"]
#![warn(dead_code, unused_variables, unused_imports)]
#![cfg(target_arch = "wasm32")]
use sow_net::client::SowClient;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientPhase {
    Splash,
    MainMenu,
    Playing,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UiAction {
    ConnectToServer(String),
    RetryConnection,
    JoinLobby(u64),
    /// Queue-only exit; keep the live orchestrator connection.
    LeaveLobby,
    /// Active-match exit; tear down the current game connection.
    ReturnToMenu,
    HostPrivateLobby,
    StartSinglePlayer(Box<sow_core::game_config::GameConfig>),
    SetAttackRatio(f32),
    CenterCamera,
    FocusTile(f32, f32),
    ZoomIn,
    ZoomOut,
    ToggleSettings,
    ToggleCredits,
    TogglePrivacy,
    ToggleTerms,
    ToggleDevSidebar,
    StartPrivateLobby(u64),
    PortalShowAuthPrompt,
    SaveDisplayName(String),
    OpenCreateGame,
    CreateGame {
        config: Box<sow_core::game_config::GameConfig>,
        is_private: bool,
        auto_start_when_full: bool,
        password: Option<String>,
    },
    OpenJoinBrowser,
    CloseOverlay,
    JoinWithCode,
    JoinWithPassword(u64),
    KickPlayer {
        lobby_id: u64,
        target_player_id: u16,
    },
    BanPlayer {
        lobby_id: u64,
        target_player_id: u16,
    },
    MovePlayerTeam {
        lobby_id: u64,
        target_player_id: u16,
    },
    ToggleShowcase,
    OpenStorePage,
    OpenProfilePage,
    LoadOwnProfile,
    OpenPublicProfilePage(String),
    LoadProfileHistory,
    SearchProfiles(String),
    LoadMatchDetail(String),
    CloseMatchDetail,
    UnlockLeader {
        leader_id: String,
        currency: String,
        offer_id: Option<String>,
    },
    UnlockSkin {
        skin_id: String,
        currency: String,
        offer_id: Option<String>,
    },
    UnlockBundle {
        bundle_id: String,
        currency: String,
    },
    EquipSkin(String),
}

pub(crate) fn get_build_version() -> String {
    sow_core::protocol::gameplay_build_identity()
}

mod anonymous_identity;
mod asset_config;
mod death_motion;
mod death_nameplate;
pub mod diag;

pub use asset_config::AssetConfig;

/// Default lower zoom bound; free zoom-out can go lower to fit larger maps.
const CAMERA_MIN_ZOOM: f32 = 0.75;
/// Hard ceiling so zoom stays finite and GPU paths stay well-behaved. Counted in CSS pixels per
/// tile, so phones and retina screens get the same maximum tile size as desktop.
const CAMERA_MAX_ZOOM_CAP: f32 = 100.0;

/// Pixels-per-world-unit zoom max scales with window size so you can fill ~one hex tile
/// across the long screen axis (hex neighbor spacing ≈ 1 world unit in the map shader).
fn camera_zoom_upper_bound(screen_w: f32, screen_h: f32) -> f32 {
    let longest = screen_w.max(screen_h).max(1.0);
    let cap = CAMERA_MAX_ZOOM_CAP * crate::web_canvas::device_pixel_ratio() as f32;
    (longest * 3.0).clamp(CAMERA_MIN_ZOOM, cap.max(CAMERA_MIN_ZOOM))
}

/// Minimum zoom so the map always covers the viewport — never see outside.
/// Generic over all maps: uses runtime `map_w/h`, no per-map config.
pub(crate) fn camera_zoom_lower_bound(screen_w: f32, screen_h: f32, map_w: u32, map_h: u32) -> f32 {
    if map_w == 0 || map_h == 0 {
        return CAMERA_MIN_ZOOM;
    }
    let fit_w = screen_w / map_w as f32;
    let fit_h = screen_h / map_h as f32;
    fit_w.max(fit_h).max(CAMERA_MIN_ZOOM)
}

struct RelayConnectAdmission {
    credential_protocol: String,
    legacy_frames: [Vec<u8>; 2],
}

fn spawn_sow_client_connect(
    url: String,
    connect_tx: &app::WakeSender<(String, Result<SowClient, String>)>,
    admission: Option<RelayConnectAdmission>,
) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
    let tx = (*connect_tx).clone();
    let url_clone = url.clone();
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use wasm_bindgen::JsCast;

    let tx_for_timeout = (*connect_tx).clone();
    let finished = Arc::new(AtomicBool::new(false));
    let finished_clone = finished.clone();
    let attempt = finished.clone();
    let timeout_id = std::rc::Rc::new(std::cell::RefCell::new(None));

    let closure = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
        if !finished_clone.swap(true, Ordering::SeqCst) {
            let _ = tx_for_timeout.send((
                url.clone(),
                Err("WebSocket connection timed out before opening (5s)".to_string()),
            ));
        }
    });

    if let Some(window) = web_sys::window() {
        if let Ok(id) = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            closure.as_ref().unchecked_ref(),
            5000,
        ) {
            *timeout_id.borrow_mut() = Some(id);
        }
    }

    wasm_bindgen_futures::spawn_local(async move {
        let mut legacy_frames = None;
        let res = if let Some(admission) = admission {
            let protocols = [
                sow_data::RELAY_ADMISSION_PROTOCOL,
                admission.credential_protocol.as_str(),
            ];
            match SowClient::connect(&url_clone, Some(protocols)).await {
                Err(_) if !finished.load(Ordering::SeqCst) => {
                    // In a mixed release the old relay will not negotiate the protocol.
                    legacy_frames = Some(admission.legacy_frames);
                    SowClient::connect(&url_clone, None).await
                }
                result => result,
            }
        } else {
            SowClient::connect(&url_clone, None).await
        };
        if !finished.swap(true, Ordering::SeqCst) {
            match res {
                Ok(c) => {
                    if let Some(frames) = legacy_frames {
                        for frame in frames {
                            c.send(frame);
                        }
                    }
                    let _ = tx.send((url_clone, Ok(c)));
                }
                Err(e) => {
                    let _ = tx.send((url_clone, Err(e.to_string())));
                }
            }
        }
        if let Some(id) = timeout_id.borrow_mut().take()
            && let Some(window) = web_sys::window()
        {
            let _ = window.clear_timeout_with_handle(id);
        }
        drop(closure);
    });
    attempt
}

pub enum MapDownloadEvent {
    CatalogReady(Vec<sow_core::maps::MapCatalogEntry>),
    MapReady(String, Vec<u8>),
    TerrainArt {
        session: u32,
        map: String,
        result: Result<sow_render::map_renderer::TerrainImage, String>,
    },
    TerrainTiles {
        session: u32,
        map: String,
        result: Result<Vec<sow_render::map_renderer::TerrainImage>, String>,
    },
    /// Portal identity avatar (CrazyGames profile picture, arbitrary remote URL).
    PortalAvatarReady {
        bytes: Vec<u8>,
    },
    PortalAvatarFailed {
        reason: String,
    },
    Progress(String, u8),
    Error {
        map_name: String,
        reason: String,
    },
}

pub enum EngineInitEvent {
    Complete(
        Box<sow_core::game::GameState>,
        sow_core::map_bake::MapBake,
        Box<sow_core::protocol::ServerStartMessage>,
    ),
}

pub mod app;
pub mod asset;
pub mod campaign;
pub mod input;
pub mod loader;
mod map_cache;
#[cfg(target_arch = "wasm32")]
pub mod net;
pub mod platform_identity;
pub mod player_progress;
pub mod render;
pub mod store_portals;
pub mod ui;
pub use ui::app::ClientApp;
pub use ui::main_menu::LobbyNotice;
pub mod theme {
    pub use crate::ui::theme::*;
}
pub mod utils {
    pub use crate::ui::utils::*;
}
mod viewport;
#[cfg(target_arch = "wasm32")]
mod web_canvas;
#[cfg(target_arch = "wasm32")]
mod web_menu;

pub(crate) fn player_sound_type(
    value: sow_core::player::PlayerType,
) -> crate::app::audio::PlayerSoundType {
    match value {
        sow_core::player::PlayerType::Human => crate::app::audio::PlayerSoundType::Human,
        sow_core::player::PlayerType::Nation => crate::app::audio::PlayerSoundType::Nation,
        sow_core::player::PlayerType::Bot => crate::app::audio::PlayerSoundType::Bot,
    }
}

/// Whether the Council is upgrading buildings for the local player right now.
pub(crate) fn era_automates_builds(
    engine: Option<&sow_core::engine::SowEngine>,
    player_id: u16,
) -> bool {
    engine.is_some_and(|engine| engine.eras.council_active(player_id))
}

pub(crate) fn building_sound_kind(
    value: sow_core::game::BuildingKind,
) -> crate::app::audio::BuildingSoundKind {
    match value {
        sow_core::game::BuildingKind::City => crate::app::audio::BuildingSoundKind::City,
        sow_core::game::BuildingKind::Tower => crate::app::audio::BuildingSoundKind::Tower,
        sow_core::game::BuildingKind::TradingPost | sow_core::game::BuildingKind::Factory => {
            crate::app::audio::BuildingSoundKind::TradingPost
        }
        sow_core::game::BuildingKind::Port => crate::app::audio::BuildingSoundKind::Port,
        sow_core::game::BuildingKind::MilitaryCamp => {
            crate::app::audio::BuildingSoundKind::MilitaryCamp
        }
        sow_core::game::BuildingKind::Farm => crate::app::audio::BuildingSoundKind::MilitaryCamp,
        sow_core::game::BuildingKind::SAM => crate::app::audio::BuildingSoundKind::SAM,
        sow_core::game::BuildingKind::MissileSilo => {
            crate::app::audio::BuildingSoundKind::MissileSilo
        }
    }
}

use app::SowApp;
use winit::application::ApplicationHandler;

impl ApplicationHandler for SowApp {
    fn resumed(&mut self, event_loop: &dyn winit::event_loop::ActiveEventLoop) {
        crate::web_menu::register_event_loop_wake(event_loop.create_proxy());
        self.handle_resumed(event_loop);
    }

    fn can_create_surfaces(&mut self, event_loop: &dyn winit::event_loop::ActiveEventLoop) {
        crate::web_menu::register_event_loop_wake(event_loop.create_proxy());
        self.handle_resumed(event_loop);
    }

    fn suspended(&mut self, event_loop: &dyn winit::event_loop::ActiveEventLoop) {
        self.handle_suspended(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &dyn winit::event_loop::ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        if self.gfx.window.is_none() || self.gfx.window.as_ref().unwrap().id() != window_id {
            return;
        }
        if let winit::event::WindowEvent::RedrawRequested = event {
            let render_started_at = crate::diag::startup_perf_timer();
            self.render_frame(event_loop);
            if let Some(started_at) = render_started_at {
                crate::diag::record_startup_perf(
                    crate::diag::StartupMetric::RenderFrame,
                    started_at,
                );
                crate::diag::record_frame_complete(
                    started_at.elapsed().as_micros() as u64,
                    self.sim.current_snapshot.as_ref().map_or(0, |s| s.tick),
                );
            }
        } else {
            self.handle_window_event(event_loop, event);
        }
    }

    fn about_to_wait(&mut self, event_loop: &dyn winit::event_loop::ActiveEventLoop) {
        if self.gpu_init_failed {
            event_loop.exit();
            return;
        }
        self.update(event_loop);

        event_loop.set_control_flow(winit::event_loop::ControlFlow::Wait);

        if (matches!(
            self.ui.app.phase,
            ClientPhase::Playing | ClientPhase::Splash
        ) || self.skin_preview_shown())
            && let Some(win) = self.active_window()
        {
            win.request_redraw();
        }
    }
}

pub fn run_game(event_loop: winit::event_loop::EventLoop) {
    let app = SowApp::new();
    let _ = event_loop.run_app(app);
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn wasm_main() {
    std::panic::set_hook(Box::new(console_error_panic_hook::hook));
    diag::init_from_url();
    // Production console: warnings and errors only. `?diag=1` restores info-level tracing.
    let level = if diag::enabled() {
        log::Level::Info
    } else {
        log::Level::Warn
    };
    console_log::init_with_level(level).expect("error initializing logger");
    crate::web_canvas::install_viewport_listeners();

    let event_loop = winit::event_loop::EventLoop::new().unwrap();
    event_loop.set_control_flow(winit::event_loop::ControlFlow::Wait);

    run_game(event_loop);
}
pub mod sim;
