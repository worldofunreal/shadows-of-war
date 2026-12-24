//! The shop's PREVIEW: a small invented realm wearing a skin, drawn on the game canvas by the
//! match's own map renderer. The menu clips the canvas to its panel (`stage`). It never
//! touches match state.

use super::{map_shader_params, pack_player_territory_color, skin_scene};
use crate::app::SowApp;
use crate::render::gpu::map_renderer::{MapRenderer, MapTerrainProfile};
use crate::render::gpu::{MapGlobals, PlayerColors, PlayerSkinStyles, RenderContext};
use crate::ui::settings::GraphicsQuality;
use blade_graphics as gpu;
use bytemuck::Zeroable;
use sow_render::map_renderer::Tabletop;
use std::sync::Arc;
use winit::event::{ButtonSource, ElementState, MouseScrollDelta, PointerKind, PointerSource};
use winit::event::{MouseButton, WindowEvent};

const OWNER: u16 = 1;
/// Tiles across the short side of the panel on arrival: the realm, its border and the sea.
const ARRIVAL_TILES: f32 = 54.0;
const MOUSE: u64 = u64::MAX;

/// What the renderer was built for; a settings change builds it again.
type Look = (GraphicsQuality, bool);

pub(crate) struct SkinPreview {
    renderer: MapRenderer,
    tabletop: Option<Arc<Tabletop>>,
    look: Look,
    realm: Vec<sow_core::protocol::DirtyTile>,
    uploaded: bool,
    /// Skin style and packed territory color; `None` keeps the realm ready but hidden.
    shown: Option<(u8, u32)>,
    /// The panel's window over the canvas, as fractions of it: left, top, width, height.
    stage: [f32; 4],
    /// `None` until the first frame knows the canvas size.
    camera: Option<Camera>,
    /// Pressed fingers, or the held mouse button, in panel pixels.
    pointers: Vec<(u64, [f32; 2])>,
}

/// Placed inside the panel: its top left corner is the origin.
#[derive(Clone, Copy)]
struct Camera {
    offset: [f32; 2],
    zoom: f32,
    screen: [f32; 2],
}

impl Camera {
    fn arrive(screen: [f32; 2], center: [f32; 2]) -> Self {
        let zoom = screen[0].min(screen[1]) / ARRIVAL_TILES;
        Self {
            offset: [
                screen[0] * 0.5 - center[0] * zoom,
                screen[1] * 0.5 - center[1] * zoom,
            ],
            zoom,
            screen,
        }
    }

    fn pan(&mut self, dx: f32, dy: f32) {
        self.offset[0] += dx;
        self.offset[1] += dy;
    }

    /// Zoom keeping the point under `at` in place.
    fn zoom_at(&mut self, factor: f32, at: [f32; 2], board: [f32; 2]) {
        let floor = (self.screen[0] / board[0]).max(self.screen[1] / board[1]);
        let ceiling = (self.screen[0].min(self.screen[1]) / 14.0).max(floor);
        let zoom = (self.zoom * factor).clamp(floor, ceiling);
        for axis in 0..2 {
            self.offset[axis] = at[axis] - (at[axis] - self.offset[axis]) * zoom / self.zoom;
        }
        self.zoom = zoom;
    }

    /// The island's sea always fills the panel.
    fn keep_inside(&mut self, board: [f32; 2]) {
        for axis in 0..2 {
            let slack = self.screen[axis] - board[axis] * self.zoom;
            self.offset[axis] = self.offset[axis].clamp(slack.min(0.0), 0.0);
        }
    }
}

/// Middle of the pointers and, with two or more, how far apart the first two are.
fn grip(pointers: &[(u64, [f32; 2])]) -> ([f32; 2], Option<f32>) {
    let count = pointers.len().max(1) as f32;
    let sum = pointers
        .iter()
        .fold([0.0; 2], |sum, (_, at)| [sum[0] + at[0], sum[1] + at[1]]);
    let spread = match pointers {
        [(_, a), (_, b), ..] => Some((a[0] - b[0]).hypot(a[1] - b[1]).max(1.0)),
        _ => None,
    };
    ([sum[0] / count, sum[1] / count], spread)
}

impl SkinPreview {
    fn new(context: &gpu::Context, format: gpu::TextureFormat, look: Look) -> Self {
        let (quality, relief) = look;
        let terrain = skin_scene::terrain();
        let side = skin_scene::SIDE;
        let bake = sow_core::map_bake::bake_terrain(side, side, &terrain);
        let mut renderer = MapRenderer::new(
            context,
            side,
            side,
            format,
            &terrain,
            bake,
            quality.surface_detail_enabled(),
            crate::theme::dev_config::DevConfig::with(|dev| {
                dev.value("relief.terrain.lower_midlands")[0] > 0.5
            }),
            false,
            MapTerrainProfile::Procedural,
        );
        let tabletop = relief.then(|| renderer.tabletop_projection(context));
        if tabletop.is_none() {
            renderer.ensure_flat_pipeline(context);
        }
        let realm = skin_scene::realm(&terrain)
            .map(|index| sow_core::protocol::DirtyTile {
                index,
                new_owner: OWNER,
            })
            .collect();
        Self {
            renderer,
            tabletop,
            look,
            realm,
            uploaded: false,
            shown: None,
            stage: [0.0, 0.0, 1.0, 1.0],
            camera: None,
            pointers: Vec::new(),
        }
    }

    /// Size of the drawn map in tiles; the tilted table is shorter than the flat one.
    fn board(&self) -> [f32; 2] {
        let side = skin_scene::SIDE as f32;
        [side, self.project([0.0, side])[1]]
    }

    fn project(&self, point: [f32; 2]) -> [f32; 2] {
        self.tabletop
            .as_ref()
            .map_or(point, |table| table.project(point))
    }

    fn adjust(&mut self, change: impl FnOnce(&mut Camera, [f32; 2])) {
        let board = self.board();
        if let Some(camera) = self.camera.as_mut() {
            change(camera, board);
            camera.keep_inside(board);
        }
    }

    /// A press, or a move of something already pressed.
    fn hold(&mut self, id: u64, at: [f32; 2], press: bool) {
        let Some(index) = self.pointers.iter().position(|(held, _)| *held == id) else {
            if press {
                self.pointers.push((id, at));
            }
            return;
        };
        let (from, from_spread) = grip(&self.pointers);
        self.pointers[index].1 = at;
        let (to, to_spread) = grip(&self.pointers);
        self.adjust(|camera, board| {
            camera.pan(to[0] - from[0], to[1] - from[1]);
            if let (Some(from), Some(to_spread)) = (from_spread, to_spread) {
                camera.zoom_at(to_spread / from, to, board);
            }
        });
    }

    fn release(&mut self, id: u64) {
        self.pointers.retain(|(held, _)| *held != id);
    }

    fn draw(
        &mut self,
        render_ctx: &mut RenderContext,
        target: gpu::TextureView,
        canvas: [f32; 2],
        seconds: f32,
        still: bool,
        sf: f32,
    ) {
        let Some((style, color)) = self.shown else {
            return;
        };
        let encoder = &mut render_ctx.command_encoder;
        let context = &render_ctx.context;
        if !self.uploaded {
            self.uploaded = true;
            encoder.init_texture(self.renderer.terrain_texture);
            encoder.init_texture(self.renderer.owner_texture);
            self.renderer.upload_terrain(encoder);
            self.renderer.upload_relief(encoder);
            self.renderer.update(
                encoder,
                context,
                &self.realm,
                0.05,
                0.1,
                OWNER,
                &sow_core::bitset::DenseBitSet::new(),
                true,
                1.0,
                f32::MAX,
            );
        }
        let [left, top, wide, high_part] = self.stage;
        let origin = [left * canvas[0], top * canvas[1]];
        let screen = [
            (wide * canvas[0]).max(1.0),
            (high_part * canvas[1]).max(1.0),
        ];
        if self.camera.is_none_or(|camera| camera.screen != screen) {
            let center = self.project(skin_scene::LOOK_AT);
            self.camera = Some(Camera::arrive(screen, center));
        }
        let Some(camera) = self.camera else {
            return;
        };

        let mut colors = PlayerColors::zeroed();
        colors.colors[usize::from(OWNER) / 4][usize::from(OWNER) % 4] = color;
        let mut styles = PlayerSkinStyles::zeroed();
        styles.styles[usize::from(OWNER)][0] = f32::from(style);

        let quality = self.look.0;
        let high = quality == GraphicsQuality::High;
        let side = skin_scene::SIDE as f32;
        let mut globals = MapGlobals::zeroed();
        crate::theme::dev_config::DevConfig::with(|dev| {
            globals.border_thickness = dev.thickness;
            globals.border_darkness = dev.darkness;
            globals.shore_thickness = dev.shore_thickness;
            globals.shore_darkness = dev.shore_darkness;
            globals.territory_opacity = dev.territory_opacity;
            globals.blend_mode = dev.blend_mode;
            globals.effect_golden_hour = f32::from(dev.vfx_ambient_grade && high);
            globals.shader_params =
                map_shader_params(&dev.shader_params, sf, false, false, quality);
        });
        globals.camera_pos = [origin[0] + camera.offset[0], origin[1] + camera.offset[1]];
        globals.zoom = camera.zoom;
        globals.time = seconds;
        globals.screen_size = canvas;
        globals.map_size = [side, side];
        globals.my_player_id = f32::from(OWNER);
        // Long after the realm was taken, so nothing still flashes.
        globals.flash_now_tick = 100_000.0;
        globals.flash_duration_ticks = 1.0;
        globals.relief_water_time = if still || !high { 0.0 } else { seconds };
        self.renderer.draw(
            context,
            encoder,
            target,
            globals,
            colors,
            styles,
            self.tabletop.is_some(),
        );
    }
}

impl SowApp {
    pub(crate) fn skin_preview_shown(&self) -> bool {
        self.ui.app.phase == crate::ClientPhase::MainMenu
            && self
                .gfx
                .skin_preview
                .as_ref()
                .is_some_and(|view| view.shown.is_some())
    }

    /// Show the realm in this skin behind the panel's window, or hide it with `None`. The land
    /// takes `color`, the skin's own; a match paints it in the hero's.
    pub(crate) fn set_skin_preview(
        &mut self,
        skin_id: Option<&str>,
        stage: [f32; 4],
        color: [f32; 3],
    ) {
        let style = skin_id
            .and_then(sow_core::commerce::skin_by_id)
            .map(|skin| skin.style)
            .filter(|_| self.ui.app.phase == crate::ClientPhase::MainMenu);
        let Some(style) = style else {
            if let Some(view) = self.gfx.skin_preview.as_mut() {
                view.shown = None;
                view.camera = None;
                view.pointers.clear();
            }
            return;
        };
        let settings = &self.ui.app.settings_state;
        let look = (settings.graphics_quality, settings.terrain_relief);
        if self
            .gfx
            .skin_preview
            .as_ref()
            .is_some_and(|view| view.look != look)
        {
            self.release_skin_preview();
        }
        if self.gfx.skin_preview.is_none()
            && let (Some(render_ctx), Some(surface)) =
                (self.gfx.render_ctx.as_ref(), self.gfx.surface.as_ref())
        {
            self.gfx.skin_preview = Some(Box::new(SkinPreview::new(
                &render_ctx.context,
                surface.info().format,
                look,
            )));
        }
        let blend = crate::theme::dev_config::DevConfig::with(|dev| dev.blend_mode);
        if let Some(view) = self.gfx.skin_preview.as_mut() {
            view.shown = Some((style, pack_player_territory_color(color, blend)));
            view.stage = stage;
        }
        if let Some(window) = self.gfx.window.as_ref() {
            window.request_redraw();
        }
    }

    pub(crate) fn release_skin_preview(&mut self) {
        let Some(mut view) = self.gfx.skin_preview.take() else {
            return;
        };
        if let Some(render_ctx) = self.gfx.render_ctx.as_ref() {
            if let Some(sync) = self.gfx.prev_sync_point.take() {
                let _ = render_ctx.context.wait_for(&sync, !0);
            }
            view.renderer.destroy(render_ctx);
        }
    }

    pub(super) fn draw_skin_preview(&mut self, frame: gpu::Frame, sf: f32) {
        let canvas = [self.input.screen_w, self.input.screen_h];
        let seconds = self.time.start_time.elapsed().as_secs_f32() % 1000.0;
        let still = self.ui.app.settings_state.reduced_motion;
        let (Some(render_ctx), Some(view)) =
            (self.gfx.render_ctx.as_mut(), self.gfx.skin_preview.as_mut())
        else {
            return;
        };
        if let Some(sync) = self.gfx.prev_sync_point.take() {
            let _ = render_ctx.context.wait_for(&sync, !0);
        }
        render_ctx.command_encoder.start();
        render_ctx.command_encoder.init_texture(frame.texture());
        view.draw(render_ctx, frame.texture_view(), canvas, seconds, still, sf);
        render_ctx.command_encoder.present(frame);
        self.gfx.prev_sync_point = Some(render_ctx.context.submit(&mut render_ctx.command_encoder));
    }

    /// Drag, pinch and wheel move the realm. True when the event was spent on it.
    pub(crate) fn skin_preview_event(&mut self, event: &WindowEvent) -> bool {
        if !self.skin_preview_shown() {
            return false;
        }
        let Some(view) = self.gfx.skin_preview.as_mut() else {
            return false;
        };
        let scale = crate::web_canvas::input_coordinate_scale();
        let origin = [
            view.stage[0] * self.input.screen_w,
            view.stage[1] * self.input.screen_h,
        ];
        let point = |position: &winit::dpi::PhysicalPosition<f64>| {
            [
                (position.x * scale) as f32 - origin[0],
                (position.y * scale) as f32 - origin[1],
            ]
        };
        match event {
            WindowEvent::PointerButton {
                state,
                button,
                position,
                ..
            } => {
                let id = match button {
                    ButtonSource::Touch { finger_id, .. } => finger_id.into_raw() as u64,
                    ButtonSource::Mouse(MouseButton::Left) => MOUSE,
                    _ => return true,
                };
                match state {
                    ElementState::Pressed => view.hold(id, point(position), true),
                    ElementState::Released => view.release(id),
                }
            }
            WindowEvent::PointerMoved {
                source, position, ..
            } => {
                let id = match source {
                    PointerSource::Touch { finger_id, .. } => finger_id.into_raw() as u64,
                    _ => MOUSE,
                };
                view.hold(id, point(position), false);
            }
            WindowEvent::PointerLeft { kind, .. } => view.release(match kind {
                PointerKind::Touch(finger_id) => finger_id.into_raw() as u64,
                _ => MOUSE,
            }),
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => *y,
                    MouseScrollDelta::PixelDelta(position) => (position.y * scale) as f32 / 50.0,
                };
                view.adjust(|camera, board| {
                    let middle = [camera.screen[0] * 0.5, camera.screen[1] * 0.5];
                    camera.zoom_at((1.0 + steps * 0.15).clamp(0.5, 2.0), middle, board);
                });
            }
            WindowEvent::Focused(false) => {
                view.pointers.clear();
                return false;
            }
            WindowEvent::KeyboardInput { .. } | WindowEvent::PointerEntered { .. } => {}
            _ => return false,
        }
        true
    }
}
