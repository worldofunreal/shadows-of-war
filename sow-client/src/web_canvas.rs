//! Web viewport logical size for wasm32.
//!
//! Uses `visualViewport` when available so the GPU canvas matches the visible viewport
//! (mobile browser chrome, dynamic toolbars). `winit` emits `SurfaceResized` after
//! `request_surface_size`; [`crate::input`] reconfigures the GPU surface from that event.

#[derive(Clone, Copy)]
struct BrowserViewport {
    width: f64,
    height: f64,
    raw_device_pixel_ratio: f64,
    device_pixel_ratio: f64,
}

thread_local! {
    // Window measurements cross the wasm/JS boundary. They only change on a viewport event,
    // never as part of a render frame, so keep one cached sample for the hot path.
    static VIEWPORT_CACHE: std::cell::Cell<Option<BrowserViewport>> = const { std::cell::Cell::new(None) };
    static LOW_END_MOBILE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    static GRAPHICS_DPR_CAP: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
    static GRAPHICS_DPR_OVERRIDE_SET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static MOBILE_POINTER: Option<web_sys::MediaQueryList> = web_sys::window()
        .and_then(|window| window.match_media("(hover: none) and (pointer: coarse)").ok().flatten());
    static DESKTOP_HOVER_POINTER: Option<web_sys::MediaQueryList> = web_sys::window()
        .and_then(|window| window.match_media("(hover: hover) and (pointer: fine)").ok().flatten());
}

pub fn is_low_end_mobile() -> bool {
    LOW_END_MOBILE.with(|cache| {
        if let Some(cached) = cache.get() {
            return cached;
        }
        let low_end = (|| {
            let window = web_sys::window()?;
            let navigator = window.navigator();
            let is_android = navigator
                .user_agent()
                .ok()
                .is_some_and(|ua| ua.to_ascii_lowercase().contains("android"));
            let mobile = is_android || is_mobile_pointer();
            if !mobile {
                return Some(false);
            }
            let device_memory = js_sys::Reflect::get(
                navigator.as_ref(),
                &wasm_bindgen::JsValue::from_str("deviceMemory"),
            )
            .ok()
            .and_then(|v| v.as_f64());
            let cores = navigator.hardware_concurrency();
            Some(
                device_memory.is_some_and(|gb| gb <= 4.0)
                    || (cores > 0.0 && cores <= 4.0)
                    || (is_android && device_memory.is_none() && (cores == 0.0 || cores <= 6.0)),
            )
        })()
        .unwrap_or(false);
        cache.set(Some(low_end));
        low_end
    })
}

fn read_browser_viewport() -> BrowserViewport {
    let Some(window) = web_sys::window() else {
        return BrowserViewport {
            width: 800.0,
            height: 600.0,
            raw_device_pixel_ratio: 1.0,
            device_pixel_ratio: 1.0,
        };
    };
    let (width, height) = window
        .visual_viewport()
        // Pinch zoom shrinks the visual viewport by `scale`; undo it so a zoomed page never
        // shrinks the map. Browser toolbars still resize it, since they leave `scale` at 1.
        .map(|vv| {
            let scale = vv.scale().max(1.0);
            (vv.width() * scale, vv.height() * scale)
        })
        .filter(|(width, height)| *width > 0.0 && *height > 0.0)
        .unwrap_or_else(|| {
            let width = window
                .inner_width()
                .ok()
                .and_then(|value| value.as_f64())
                .unwrap_or(800.0);
            let height = window
                .inner_height()
                .ok()
                .and_then(|value| value.as_f64())
                .unwrap_or(600.0);
            (width, height)
        });
    let raw_dpr = window.device_pixel_ratio();
    let dpr = if GRAPHICS_DPR_OVERRIDE_SET.with(|flag| flag.get()) {
        GRAPHICS_DPR_CAP
            .with(|cap| cap.get())
            .map_or(raw_dpr, |cap| raw_dpr.min(cap))
            .max(0.5)
    } else if is_low_end_mobile() {
        raw_dpr.min(1.15)
    } else if is_mobile_pointer() {
        raw_dpr.min(1.5)
    } else {
        raw_dpr
    };
    BrowserViewport {
        width,
        height,
        raw_device_pixel_ratio: raw_dpr,
        device_pixel_ratio: dpr,
    }
}

pub(crate) fn is_mobile_pointer() -> bool {
    MOBILE_POINTER.with(|query| query.as_ref().is_some_and(|q| q.matches()))
}

/// True only on fine-pointer hover-capable devices (desktop mouse/trackpad).
/// False on phones, iPads, and touch tablets so desktop hover effects incur zero cost there.
pub(crate) fn supports_desktop_hover() -> bool {
    !is_mobile_pointer()
        && DESKTOP_HOVER_POINTER.with(|query| query.as_ref().is_some_and(|q| q.matches()))
}

fn browser_viewport() -> BrowserViewport {
    VIEWPORT_CACHE.with(|cache| {
        if let Some(viewport) = cache.get() {
            return viewport;
        }
        let viewport = read_browser_viewport();
        cache.set(Some(viewport));
        viewport
    })
}

pub(crate) fn invalidate_viewport_cache() {
    VIEWPORT_CACHE.with(|cache| cache.set(None));
}

pub(crate) fn set_graphics_dpr_cap(cap: Option<f64>) {
    GRAPHICS_DPR_CAP.with(|cell| cell.set(cap));
    GRAPHICS_DPR_OVERRIDE_SET.with(|cell| cell.set(true));
    invalidate_viewport_cache();
}

/// Logical viewport size preferring the visible region (`visualViewport`).
pub fn visible_logical_size() -> (f64, f64) {
    let viewport = browser_viewport();
    (viewport.width, viewport.height)
}

/// Logical viewport size from the browser window (not `#blade` client box).
pub fn canvas_logical_size() -> (f64, f64) {
    visible_logical_size()
}

/// Physical viewport size from the browser window (logical × devicePixelRatio).
pub fn physical_viewport_size() -> (u32, u32) {
    let viewport = browser_viewport();
    (
        (viewport.width * viewport.device_pixel_ratio).round() as u32,
        (viewport.height * viewport.device_pixel_ratio).round() as u32,
    )
}

pub fn device_pixel_ratio() -> f64 {
    browser_viewport().device_pixel_ratio
}

pub(crate) fn input_coordinate_scale() -> f64 {
    let viewport = browser_viewport();
    if viewport.raw_device_pixel_ratio > 0.0 {
        viewport.device_pixel_ratio / viewport.raw_device_pixel_ratio
    } else {
        1.0
    }
}

pub fn has_mobile_pointer() -> bool {
    MOBILE_POINTER.with(|query| query.as_ref().is_some_and(|query| query.matches()))
}

/// Set `#blade` backing-store pixels before Blade reconfigures the WebGL surface.
pub fn set_canvas_backing_store_size(width: u32, height: u32) {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let Some(canvas) = document
        .get_element_by_id("blade")
        .and_then(|el| el.dyn_into::<web_sys::HtmlCanvasElement>().ok())
    else {
        return;
    };
    canvas.set_width(width);
    canvas.set_height(height);
}

/// Request a winit resize when the browser visible viewport changes (URL bar, rotation).
pub fn install_viewport_listeners() {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    let Some(window) = web_sys::window() else {
        return;
    };

    let invalidate = Closure::<dyn FnMut()>::new(invalidate_viewport_cache);
    let callback = invalidate.as_ref().unchecked_ref();
    let _ = window.add_event_listener_with_callback("resize", callback);
    let _ = window.add_event_listener_with_callback("orientationchange", callback);
    invalidate.forget();

    if let Some(vv) = window.visual_viewport() {
        let request_resize = Closure::<dyn FnMut()>::new(|| {
            invalidate_viewport_cache();
            if let Some(window) = web_sys::window() {
                if let Ok(ev) = web_sys::Event::new("resize") {
                    let _ = window.dispatch_event(&ev);
                }
            }
        });
        let callback = request_resize.as_ref().unchecked_ref();
        let _ = vv.add_event_listener_with_callback("resize", callback);
        let _ = vv.add_event_listener_with_callback("scroll", callback);
        request_resize.forget();
    }
}

/// DOM controls keep their normal keyboard behavior; the map owns keys only
/// while the canvas (or page background) has focus.
pub(crate) fn ui_has_keyboard_focus() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .is_some_and(|active| {
            active
                .closest(
                    "button, input, textarea, select, [contenteditable='true'], [role='slider']",
                )
                .ok()
                .flatten()
                .is_some()
        })
}
