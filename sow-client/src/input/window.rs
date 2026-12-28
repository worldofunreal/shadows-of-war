use crate::app::{BuildingDrag, HoverPointer, MapContextMenuView, MapPointerStart, SowApp};
use crate::input::map_click::{TOUCH_HOLD_MS, is_quick_tap};
use crate::{ClientPhase, camera_zoom_upper_bound};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, PointerKind, WindowEvent};

/// A right press this soon after an accepted one is treated as the same click.
const RIGHT_PRESS_LOCKOUT_MS: u128 = 300;
/// Mouse jitter within this radius does not pan the camera before a click resolves.
const MOUSE_DRAG_DEADZONE_SQ: f64 = 16.0;

impl SowApp {
    pub fn handle_window_event(
        &mut self,
        event_loop: &dyn winit::event_loop::ActiveEventLoop,
        event: WindowEvent,
    ) {
        if self.skin_preview_event(&event) {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                if let Some(render_ctx) = self.gfx.render_ctx.as_mut() {
                    if let Some(sp) = self.gfx.prev_sync_point.take() {
                        let _ = render_ctx.context.wait_for(&sp, !0);
                    }
                    if let Some(mut surface) = self.gfx.surface.take() {
                        render_ctx.reset_command_encoder();
                        render_ctx.context.destroy_surface(&mut surface);
                    }
                }
                event_loop.exit();
            }
            WindowEvent::SurfaceResized(size) => {
                #[cfg(target_arch = "wasm32")]
                let size = {
                    crate::web_canvas::invalidate_viewport_cache();
                    let (pw, ph) = crate::web_canvas::physical_viewport_size();
                    if pw > 0 && ph > 0 {
                        winit::dpi::PhysicalSize::new(pw, ph)
                    } else {
                        size
                    }
                };
                self.apply_surface_resize(size, false);
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                crate::web_canvas::invalidate_viewport_cache();
                if let Some(window) = self.gfx.window.as_ref() {
                    let viewport = crate::viewport::Viewport::measure(window.as_ref());
                    if viewport.wants_reconfigure(self) {
                        self.apply_surface_resize(viewport.physical, false);
                    } else {
                        viewport.sync_to_app(self);
                    }
                }
            }
            WindowEvent::Focused(false) => {
                self.input.shift_pressed = false;
                self.cancel_pointer_gesture();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.input.shift_pressed = modifiers.state().shift_key();
            }
            WindowEvent::PointerEntered {
                position,
                primary,
                kind,
                ..
            } => {
                let scale = crate::web_canvas::input_coordinate_scale();
                self.handle_pointer_enter(kind, position.x * scale, position.y * scale, primary)
            }
            WindowEvent::PointerLeft { kind, .. } => self.handle_pointer_left(kind),
            WindowEvent::KeyboardInput { event, .. } => {
                self.handle_key_event(event.state == ElementState::Pressed, event.physical_key)
            }
            WindowEvent::PointerButton {
                state,
                button,
                position,
                primary,
                ..
            } => {
                let scale = crate::web_canvas::input_coordinate_scale();
                self.handle_pointer_button(
                    state == ElementState::Pressed,
                    button,
                    position.x * scale,
                    position.y * scale,
                    primary,
                )
            }
            WindowEvent::PointerMoved {
                source,
                position,
                primary,
                ..
            } => {
                let scale = crate::web_canvas::input_coordinate_scale();
                self.handle_pointer_move(source, position.x * scale, position.y * scale, primary)
            }
            WindowEvent::MouseWheel {
                delta: MouseScrollDelta::LineDelta(x, y),
                ..
            } => self.handle_wheel(MouseScrollDelta::LineDelta(x, y)),
            WindowEvent::MouseWheel {
                delta: MouseScrollDelta::PixelDelta(position),
                ..
            } => {
                let scale = crate::web_canvas::input_coordinate_scale();
                self.handle_wheel(MouseScrollDelta::PixelDelta(
                    winit::dpi::PhysicalPosition::new(position.x * scale, position.y * scale),
                ))
            }
            _ => {}
        }
    }

    fn handle_pointer_enter(&mut self, kind: PointerKind, x: f64, y: f64, primary: bool) {
        match kind {
            PointerKind::Touch(_) => self.sync_hover_pointer(HoverPointer::Touch, None),
            _ if primary => self.sync_hover_pointer(HoverPointer::Mouse, Some((x, y))),
            _ => {}
        }
    }

    fn handle_pointer_left(&mut self, kind: PointerKind) {
        self.finish_pointer_gesture();
        match kind {
            PointerKind::Touch(finger_id) => {
                self.input
                    .active_touches
                    .remove(&(finger_id.into_raw() as u64));
                if self.input.active_touches.len() < 2 {
                    self.input.last_pinch_state = None;
                }
                if self.input.active_touches.is_empty() {
                    self.input.map_pointer_start = None;
                }
                self.rebase_single_touch_drag();
                self.sync_hover_pointer(HoverPointer::Touch, None);
            }
            _ => {
                self.input.dragging = false;
                self.sync_hover_pointer(HoverPointer::None, None);
            }
        }
    }

    fn rebase_single_touch_drag(&mut self) {
        if self.input.active_touches.len() == 1
            && self.ui.app.hud_state.selected_nuke_kind.is_none()
        {
            if let Some((x, y)) = single_touch_position(&self.input.active_touches) {
                self.input.last_mouse_x = x;
                self.input.last_mouse_y = y;
                self.input.dragging = true;
            }
        } else {
            self.input.dragging = false;
        }
    }

    fn sync_hover_pointer(&mut self, pointer: HoverPointer, position: Option<(f64, f64)>) {
        match pointer {
            HoverPointer::None => self.input.hover_pointer = HoverPointer::None,
            HoverPointer::Mouse => {
                let Some((x, y)) = position else {
                    return;
                };
                self.input.last_mouse_x = x;
                self.input.last_mouse_y = y;
                self.input.hover_pointer = HoverPointer::Mouse;
                self.sim.tutorial_observation.nuke_aim_start = None;
            }
            HoverPointer::Touch => {
                let Some((x, y)) = single_touch_position(&self.input.active_touches) else {
                    self.input.hover_pointer = HoverPointer::None;
                    return;
                };
                self.input.last_mouse_x = x;
                self.input.last_mouse_y = y;
                self.input.hover_pointer = HoverPointer::Touch;
                self.sim.tutorial_observation.nuke_aim_start = None;
            }
        }
    }

    fn record_tutorial_camera_drag_if_moved(&mut self, x: f64, y: f64) {
        if !self.ui.tutorial_camera_only || self.input.tutorial_camera_drag_recorded {
            return;
        }
        let moved_sq = self
            .input
            .map_pointer_start
            .as_ref()
            .map(|start| (x - start.x).powi(2) + (y - start.y).powi(2))
            .unwrap_or(0.0);
        if moved_sq > 400.0 {
            self.record_tutorial_camera_drag();
            self.input.tutorial_camera_drag_recorded = true;
        }
    }

    fn handle_key_event(&mut self, pressed: bool, key: winit::keyboard::PhysicalKey) {
        let in_game =
            self.ui.app.phase == ClientPhase::Playing && self.ui.app.hud_state.sync_state.is_none();
        if !in_game || self.input.input_focused {
            self.input.key_pan_up = false;
            self.input.key_pan_down = false;
            self.input.key_pan_left = false;
            self.input.key_pan_right = false;
            return;
        }
        let winit::keyboard::PhysicalKey::Code(code) = key else {
            return;
        };
        #[cfg(target_arch = "wasm32")]
        if crate::web_canvas::ui_has_keyboard_focus() {
            self.input.key_pan_up = false;
            self.input.key_pan_down = false;
            self.input.key_pan_left = false;
            self.input.key_pan_right = false;
            return;
        }
        if pressed
            && self.ui.app.hud_state.building_placement.is_some()
            && !self.ui.tutorial_camera_only
        {
            use super::placement::PlacementDirection;
            let direction = match code {
                winit::keyboard::KeyCode::ArrowUp => Some(PlacementDirection::Up),
                winit::keyboard::KeyCode::ArrowRight => Some(PlacementDirection::Right),
                winit::keyboard::KeyCode::ArrowDown => Some(PlacementDirection::Down),
                winit::keyboard::KeyCode::ArrowLeft => Some(PlacementDirection::Left),
                _ => None,
            };
            if let Some(direction) = direction {
                self.nudge_building_placement(direction);
                return;
            }
        }
        let pan_key_was_pressed = match code {
            winit::keyboard::KeyCode::KeyW | winit::keyboard::KeyCode::ArrowUp => {
                self.input.key_pan_up
            }
            winit::keyboard::KeyCode::KeyS | winit::keyboard::KeyCode::ArrowDown => {
                self.input.key_pan_down
            }
            winit::keyboard::KeyCode::KeyA | winit::keyboard::KeyCode::ArrowLeft => {
                self.input.key_pan_left
            }
            winit::keyboard::KeyCode::KeyD | winit::keyboard::KeyCode::ArrowRight => {
                self.input.key_pan_right
            }
            _ => false,
        };
        match code {
            winit::keyboard::KeyCode::KeyW | winit::keyboard::KeyCode::ArrowUp => {
                self.input.key_pan_up = pressed
            }
            winit::keyboard::KeyCode::KeyS | winit::keyboard::KeyCode::ArrowDown => {
                self.input.key_pan_down = pressed
            }
            winit::keyboard::KeyCode::KeyA | winit::keyboard::KeyCode::ArrowLeft => {
                self.input.key_pan_left = pressed
            }
            winit::keyboard::KeyCode::KeyD | winit::keyboard::KeyCode::ArrowRight => {
                self.input.key_pan_right = pressed
            }
            _ => {}
        }
        if pressed && self.ui.tutorial_camera_only && !pan_key_was_pressed {
            self.record_tutorial_camera_key_pan();
        }
        if !pressed || self.ui.tutorial_camera_only {
            return;
        }

        if code == winit::keyboard::KeyCode::KeyB {
            if let Some((col, row)) =
                self.mouse_to_tile(self.input.last_mouse_x, self.input.last_mouse_y)
            {
                let idx = (row * self.sim.map_w as i32 + col) as usize;
                self.launch_fleet_from_tile(idx as u32);
            }
        }

        if code == winit::keyboard::KeyCode::Enter || code == winit::keyboard::KeyCode::NumpadEnter
        {
            self.confirm_building_placement();
        }
        #[cfg(not(target_arch = "wasm32"))]
        match code {
            winit::keyboard::KeyCode::Digit0 | winit::keyboard::KeyCode::Numpad0 => {
                self.select_nuke_kind(sow_core::game::NukeKind::AtomBomb);
            }
            winit::keyboard::KeyCode::Digit9 | winit::keyboard::KeyCode::Numpad9 => {
                self.select_nuke_kind(sow_core::game::NukeKind::HydrogenBomb);
            }
            winit::keyboard::KeyCode::Digit8 | winit::keyboard::KeyCode::Numpad8 => {
                self.select_nuke_kind(sow_core::game::NukeKind::MIRV);
            }
            winit::keyboard::KeyCode::KeyC => {
                self.select_next_city(self.input.shift_pressed);
            }
            winit::keyboard::KeyCode::KeyU => {
                if let Some(menu) = self
                    .input
                    .map_context_menu
                    .filter(|m| m.view == MapContextMenuView::BuildingDetails)
                {
                    // Max is the priority; Shift+U stays an alias. With only one affordable
                    // level there is no separate max offer, so +1 already is the max.
                    let action = if self
                        .building_panel()
                        .and_then(|panel| panel.upgrade)
                        .is_some_and(|offer| offer.max_offer.is_some())
                    {
                        crate::input::map_click::MapMenuAction::UpgradeStructureMax
                    } else {
                        crate::input::map_click::MapMenuAction::UpgradeStructure
                    };
                    self.handle_map_menu_action(menu.session, menu.tile_idx, action);
                }
            }
            winit::keyboard::KeyCode::NumpadAdd | winit::keyboard::KeyCode::Equal => {
                if let Some(menu) = self
                    .input
                    .map_context_menu
                    .filter(|m| m.view == MapContextMenuView::BuildingDetails)
                {
                    self.handle_map_menu_action(
                        menu.session,
                        menu.tile_idx,
                        crate::input::map_click::MapMenuAction::UpgradeStructure,
                    );
                }
            }
            _ => {}
        }
        if code == winit::keyboard::KeyCode::KeyP
            && !self.ui.app.hud_state.selected_warship_ids.is_empty()
        {
            self.patrol_selected_warships();
        }
        if code == winit::keyboard::KeyCode::KeyM
            && !self.ui.app.hud_state.selected_warship_ids.is_empty()
        {
            self.toggle_warship_move_targeting();
        }
        if code == winit::keyboard::KeyCode::Escape || code == winit::keyboard::KeyCode::KeyQ {
            self.clear_placement();
            self.close_map_context_menu();
            if self.ui.app.hud_state.warship_move_targeting {
                self.ui.app.hud_state.warship_move_targeting = false;
            } else {
                self.clear_warship_selection();
            }
        }
    }

    /// A press that only closes the radial menu is consumed by that close: it
    /// must not attack, and it must not reopen a menu on the tile it lands on.
    fn press_dismisses_radial(&self) -> bool {
        self.input
            .map_context_menu
            .is_some_and(|menu| menu.view == MapContextMenuView::Radial)
    }

    fn handle_pointer_button(
        &mut self,
        pressed: bool,
        button: winit::event::ButtonSource,
        x: f64,
        y: f64,
        primary: bool,
    ) {
        let pointer_was_down = self.input.map_pointer_start.is_some();
        if pressed
            && pointer_was_down
            && matches!(button, winit::event::ButtonSource::Mouse(MouseButton::Left))
        {
            self.handle_pointer_move(winit::event::PointerSource::Mouse, x, y, primary);
            return;
        }

        let is_touch = matches!(button, winit::event::ButtonSource::Touch { .. });
        let left =
            matches!(button, winit::event::ButtonSource::Mouse(MouseButton::Left)) || is_touch;
        let right = matches!(
            button,
            winit::event::ButtonSource::Mouse(MouseButton::Right)
        );

        if let winit::event::ButtonSource::Touch { finger_id, .. } = button {
            let id = finger_id.into_raw() as u64;
            if pressed {
                let first_touch = self.input.active_touches.is_empty();
                self.input.active_touches.insert(id, (x, y));
                if first_touch {
                    self.input.tutorial_camera_drag_recorded = false;
                    self.input.map_pointer_start = Some(MapPointerStart {
                        started_at: web_time::Instant::now(),
                        x,
                        y,
                        is_touch: true,
                        action_sent: self.camera_input_locked() || self.press_dismisses_radial(),
                    });
                } else {
                    self.finish_pointer_gesture();
                    self.input.dragging = false;
                    self.close_screen_anchored_ui();
                }
            } else {
                self.input.active_touches.remove(&id);
                if self.input.active_touches.len() < 2 {
                    self.input.last_pinch_state = None;
                }
                self.rebase_single_touch_drag();
            }
        }

        if is_touch {
            self.sync_hover_pointer(HoverPointer::Touch, None);
        } else if primary {
            self.sync_hover_pointer(HoverPointer::Mouse, Some((x, y)));
        }

        let build_tool_selected = self.ui.app.hud_state.building_placement.is_some();

        if left {
            if pressed {
                // winit-web reports pointermove with a held button through this
                // handler. Keep the original press so release still resolves
                // the tile that was clicked instead of turning the gesture
                // into a new click at every move.
                let dismisses_radial = self.press_dismisses_radial();
                self.close_screen_anchored_ui();
                if !is_touch && !pointer_was_down {
                    self.input.tutorial_camera_drag_recorded = false;
                }
                let locked = self.camera_input_locked();
                self.input.dragging = !locked
                    && (self.ui.tutorial_camera_only
                        || self.ui.app.hud_state.selected_nuke_kind.is_none());
                if !is_touch {
                    let action_sent = locked
                        || dismisses_radial
                        || (!self.ui.tutorial_camera_only
                            && !build_tool_selected
                            && !self.input.shift_pressed
                            && self.try_attack_at(x, y));
                    self.input.map_pointer_start = Some(MapPointerStart {
                        started_at: web_time::Instant::now(),
                        x,
                        y,
                        is_touch,
                        action_sent,
                    });
                } else if self.input.map_pointer_start.is_none()
                    && self.input.active_touches.len() == 1
                {
                    self.input.map_pointer_start = Some(MapPointerStart {
                        started_at: web_time::Instant::now(),
                        x,
                        y,
                        is_touch,
                        action_sent: locked || dismisses_radial,
                    });
                }
                if (!is_touch || self.input.active_touches.len() == 1)
                    && let Some(controls) = self.placement_controls()
                    && controls.grabs(x as f32, y as f32)
                {
                    let [wx, wy] = self.input.screen_to_world([x as f32, y as f32]);
                    let [cx, cy] = self.input.screen_to_world(controls.center);
                    self.input.building_drag = Some(BuildingDrag {
                        offset: (wx - cx, wy - cy),
                        mobile_touch: is_touch && crate::web_canvas::has_mobile_pointer(),
                    });
                    self.input.touch_pan_residual = (0.0, 0.0);
                    self.input.dragging = false;
                }
            } else {
                let was_building_drag = self.input.building_drag.is_some();
                let aiming = is_touch && self.ui.app.hud_state.selected_nuke_kind.is_some();
                let Some(start) = self.finish_pointer_gesture() else {
                    if self.input.active_touches.is_empty() {
                        self.input.dragging = false;
                    }
                    return;
                };
                if self.input.active_touches.is_empty() {
                    self.input.dragging = false;
                }
                let distance_sq = (x - start.x).powi(2) + (y - start.y).powi(2);
                if distance_sq > 400.0 || self.ui.app.phase != ClientPhase::Playing {
                    return;
                }
                self.close_map_context_menu();
                if start.action_sent || was_building_drag || self.camera_input_locked() {
                    return;
                }
                if build_tool_selected {
                    self.handle_map_click(x, y);
                    return;
                }
                if start.is_touch {
                    let elapsed_ms = start.started_at.elapsed().as_millis();
                    let quick = is_quick_tap(elapsed_ms, distance_sq);
                    let observation = &self.sim.tutorial_observation;
                    if quick
                        && aiming
                        && self.ui.tutorial_active
                        && observation.guide_focus == "strike_neighbor"
                        && !observation.nuke_aimed
                        && crate::web_canvas::has_mobile_pointer()
                    {
                        // The bomb lesson: first aim with the finger, then this tap launches.
                    } else if quick {
                        self.handle_map_click(start.x, start.y);
                    } else if aiming {
                        // Holding with a bomb in hand aims it; the map menu stays closed.
                        self.sim.tutorial_observation.nuke_aimed = true;
                    } else if self.input.active_touches.is_empty() {
                        self.open_map_context_menu(start.x, start.y);
                    }
                } else {
                    self.handle_map_click(x, y);
                }
            }
        } else if right
            && pressed
            && self.ui.app.phase == ClientPhase::Playing
            && !self.ui.tutorial_camera_only
            && !self.camera_input_locked()
        {
            let since_ms = self
                .input
                .last_right_press
                .map(|at| at.elapsed().as_millis());
            let repeated = since_ms.is_some_and(|ms| ms < RIGHT_PRESS_LOCKOUT_MS);
            log::info!(
                "[RIGHT TRACE] press x={x:.0} y={y:.0} since_last_ms={since_ms:?} repeated={repeated} radial_open={}",
                self.input.map_context_menu.is_some()
            );
            if repeated {
                return;
            }
            self.input.last_right_press = Some(web_time::Instant::now());
            if self.ui.app.hud_state.building_placement.is_some()
                || self.ui.app.hud_state.selected_nuke_kind.is_some()
            {
                self.clear_placement();
                self.close_map_context_menu();
            } else if self.ui.app.hud_state.warship_move_targeting {
                self.ui.app.hud_state.warship_move_targeting = false;
            } else if !self.ui.app.hud_state.selected_warship_ids.is_empty()
                && let Some((col, row)) = self.mouse_to_tile(x, y)
                && let tile_idx = (row * self.sim.map_w as i32 + col) as u32
                && self.is_water_map_target(tile_idx)
            {
                self.move_selected_warships_to_tile(tile_idx);
            } else {
                self.open_map_context_menu(x, y);
            }
        } else if right && !pressed {
            log::info!(
                "[RIGHT TRACE] release x={x:.0} y={y:.0} radial_open={}",
                self.input.map_context_menu.is_some()
            );
        }
    }

    fn handle_pointer_move(
        &mut self,
        source: winit::event::PointerSource,
        x: f64,
        y: f64,
        primary: bool,
    ) {
        if let winit::event::PointerSource::Touch { finger_id, .. } = source {
            let previous = self
                .input
                .active_touches
                .insert(finger_id.into_raw() as u64, (x, y));
            if previous == Some((x, y))
                && self
                    .input
                    .building_drag
                    .is_some_and(|drag| drag.mobile_touch)
            {
                return;
            }
        }
        let is_touch = matches!(source, winit::event::PointerSource::Touch { .. });
        let touch_pan_scale = if self.ui.app.hud_state.building_placement.is_some() {
            0.85
        } else {
            1.0
        };
        let smooth_touch_pan = is_touch
            && self.ui.app.hud_state.building_placement.is_some()
            && crate::web_canvas::has_mobile_pointer();
        // A system camera move owns the view: drags and pinches start nothing until it lands.
        let locked = self.camera_input_locked();
        if locked {
            self.input.dragging = false;
            self.input.last_pinch_state = None;
        }
        if self.input.active_touches.len() >= 2 && !locked {
            self.finish_pointer_gesture();
            self.input.dragging = false;
            self.input.hover_pointer = HoverPointer::None;
            self.close_screen_anchored_ui();
            let mut points = self.input.active_touches.values();
            let (x1, y1) = *points.next().expect("two active touches");
            let (x2, y2) = *points.next().expect("two active touches");
            let dx = x1 - x2;
            let dy = y1 - y2;
            let distance = (dx * dx + dy * dy).sqrt();
            let cx = (x1 + x2) * 0.5;
            let cy = (y1 + y2) * 0.5;
            if let Some((last_distance, last_x, last_y)) = self.input.last_pinch_state {
                let dx = (cx - last_x) as f32 * touch_pan_scale;
                let dy = (cy - last_y) as f32 * touch_pan_scale;
                if smooth_touch_pan {
                    self.input.touch_pan_residual.0 += dx;
                    self.input.touch_pan_residual.1 += dy;
                    self.input.camera_focus_target = None;
                    self.input.target_zoom = self.input.camera_zoom;
                } else {
                    self.input.camera_x += dx;
                    self.input.camera_y += dy;
                }
                if last_distance > 1.0 && distance > 1.0 {
                    let zoom_factor = ((distance / last_distance) as f32)
                        .powf(1.85)
                        .clamp(0.35, 2.8);
                    self.process_camera_zoom(zoom_factor, cx as f32, cy as f32);
                }
            }
            self.input.last_pinch_state = Some((distance, cx, cy));
        } else if let Some(drag) = self.input.building_drag {
            // New finger movement can reach the map brought into view by camera follow.
            let (offset_x, offset_y) = drag.offset;
            let [world_x, world_y] = self.input.screen_to_world([x as f32, y as f32]);
            let col = (world_x - offset_x).round() as i32;
            let row = (world_y - offset_y).round() as i32;
            self.move_building_preview(col, row);
        } else if is_touch {
            let mut crossed_drag_threshold = false;
            if let Some(start) = self.input.map_pointer_start.as_ref() {
                let distance_sq = (x - start.x).powi(2) + (y - start.y).powi(2);
                if distance_sq > 400.0 {
                    self.record_tutorial_camera_drag_if_moved(x, y);
                    self.input.map_pointer_start = None;
                    crossed_drag_threshold = true;
                    self.sim.tutorial_observation.nuke_aimed |=
                        self.ui.app.hud_state.selected_nuke_kind.is_some();
                }
            }
            if (crossed_drag_threshold || self.input.map_pointer_start.is_none())
                && self.input.dragging
            {
                if self.ui.tutorial_camera_only && !self.input.tutorial_camera_drag_recorded {
                    self.record_tutorial_camera_drag();
                    self.input.tutorial_camera_drag_recorded = true;
                }
                self.close_screen_anchored_ui();
                let dx = (x - self.input.last_mouse_x) as f32 * touch_pan_scale;
                let dy = (y - self.input.last_mouse_y) as f32 * touch_pan_scale;
                if smooth_touch_pan {
                    self.input.touch_pan_residual.0 += dx;
                    self.input.touch_pan_residual.1 += dy;
                    self.input.camera_focus_target = None;
                    self.input.target_zoom = self.input.camera_zoom;
                } else {
                    self.input.camera_x += dx;
                    self.input.camera_y += dy;
                    self.clamp_camera_to_map();
                }
            }
        } else if matches!(source, winit::event::PointerSource::Mouse)
            && self.input.dragging
            && let Some(start) = self
                .input
                .map_pointer_start
                .as_ref()
                .filter(|start| !start.is_touch)
        {
            let moved_sq = (x - start.x).powi(2) + (y - start.y).powi(2);
            if moved_sq > MOUSE_DRAG_DEADZONE_SQ {
                self.record_tutorial_camera_drag_if_moved(x, y);
                self.close_screen_anchored_ui();
                self.input.camera_x += (x - self.input.last_mouse_x) as f32;
                self.input.camera_y += (y - self.input.last_mouse_y) as f32;
                self.clamp_camera_to_map();
            }
        }
        if is_touch {
            self.sync_hover_pointer(HoverPointer::Touch, None);
        } else if primary {
            self.sync_hover_pointer(HoverPointer::Mouse, Some((x, y)));
        }
    }

    fn handle_wheel(&mut self, delta: MouseScrollDelta) {
        if !self.input.active_touches.is_empty()
            || self.ui.app.phase != ClientPhase::Playing
            || self.camera_input_locked()
        {
            return;
        }
        self.close_screen_anchored_ui();
        let scroll = match delta {
            MouseScrollDelta::LineDelta(x, y) => {
                if y.abs() >= x.abs() {
                    y
                } else {
                    x
                }
            }
            MouseScrollDelta::PixelDelta(position) => {
                let x = position.x as f32 / 50.0;
                let y = position.y as f32 / 50.0;
                if y.abs() >= x.abs() { y } else { x }
            }
        };
        let zmin = self.zoom_floor();
        let zmax = camera_zoom_upper_bound(self.input.screen_w, self.input.screen_h).max(zmin);
        let previous_zoom = self.input.target_zoom;
        self.input.target_zoom = (previous_zoom * (1.0 + scroll * 0.15)).clamp(zmin, zmax);
        // Count the gesture, not the clamped change: at the zoom floor the camera cannot move,
        // yet the player still performed the zoom-out the tutorial asked for.
        self.record_tutorial_zoom(scroll);
    }

    fn cancel_pointer_gesture(&mut self) {
        self.finish_pointer_gesture();
        self.input.dragging = false;
        self.input.active_touches.clear();
        self.input.last_pinch_state = None;
        self.input.touch_pan_residual = (0.0, 0.0);
        self.sync_hover_pointer(HoverPointer::None, None);
    }

    pub(crate) fn poll_pointer_hold(&mut self) {
        let Some(start) = self.input.map_pointer_start.as_ref() else {
            return;
        };
        if !start.is_touch
            || self.input.active_touches.len() != 1
            || self.ui.tutorial_camera_only
            || self.ui.app.phase != ClientPhase::Playing
            || start.action_sent
            || self.camera_input_locked()
            || self.ui.app.hud_state.building_placement.is_some()
            || self.ui.app.hud_state.selected_nuke_kind.is_some()
            || start.started_at.elapsed().as_millis() < TOUCH_HOLD_MS
        {
            return;
        }
        let (x, y) = (start.x, start.y);
        self.input.map_pointer_start = None;
        self.input.dragging = false;
        self.open_map_context_menu(x, y);
    }

    fn finish_pointer_gesture(&mut self) -> Option<MapPointerStart> {
        self.input.building_drag = None;
        self.input.map_pointer_start.take()
    }
}

fn single_touch_position(
    active_touches: &std::collections::HashMap<u64, (f64, f64)>,
) -> Option<(f64, f64)> {
    (active_touches.len() == 1)
        .then(|| active_touches.values().next().copied())
        .flatten()
}
