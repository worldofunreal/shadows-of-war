//! Unified browser viewport sizing.
//!
//! Physical pixels come from the GPU swapchain after reconfigure (`configured_physical`).
//! Window `surface_size()` is the resize *request*; layout and drawing use swapchain extent.

use winit::dpi::PhysicalSize;

use crate::app::SowApp;

#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub physical: PhysicalSize<u32>,
    pub scale_factor: f32,
}

impl Viewport {
    pub fn measure(_win: &dyn winit::window::Window) -> Self {
        let physical = {
            let (w, h) = crate::web_canvas::physical_viewport_size();
            PhysicalSize::new(w, h)
        };

        // winit's initial scale factor can be 1.0 on web; query the browser directly.
        let scale_factor = crate::web_canvas::device_pixel_ratio() as f32;
        Self::from_physical(physical, scale_factor.max(0.01))
    }

    pub fn from_physical(physical: PhysicalSize<u32>, scale_factor: f32) -> Self {
        let sf = scale_factor.max(0.01);
        Self {
            physical,
            scale_factor: sf,
        }
    }

    pub fn from_configured(app: &SowApp, scale_factor: f32) -> Self {
        Self::from_physical(app.gfx.configured_physical, scale_factor)
    }

    /// Window size differs from the last successful swapchain reconfigure.
    pub fn wants_reconfigure(&self, app: &SowApp) -> bool {
        if self.physical.width == 0 || self.physical.height == 0 {
            return false;
        }
        self.physical.width != app.gfx.configured_physical.width
            || self.physical.height != app.gfx.configured_physical.height
    }

    pub fn sync_to_app(&self, app: &mut SowApp) {
        app.input.screen_w = self.physical.width as f32;
        app.input.screen_h = self.physical.height as f32;
    }
}

pub fn sync_wasm_window(app: &SowApp, win: &dyn winit::window::Window) {
    let (expected_w, expected_h) = crate::web_canvas::physical_viewport_size();
    let expected_w = expected_w.max(1);
    let expected_h = expected_h.max(1);

    // ±1px tolerance: avoid churn on fractional-DPI displays.
    if app.gfx.configured_physical.width.abs_diff(expected_w) > 1
        || app.gfx.configured_physical.height.abs_diff(expected_h) > 1
    {
        // winit writes this as the canvas CSS box, dividing by the raw devicePixelRatio. Our
        // physical size uses the capped DPR, so passing it would shrink the canvas below the
        // viewport after a rotation (black band, offset taps). Request the CSS size directly;
        // the capped backing store is set in `apply_surface_resize`.
        let (logical_w, logical_h) = crate::web_canvas::visible_logical_size();
        let _ = win.request_surface_size(winit::dpi::LogicalSize::new(logical_w, logical_h).into());
    }
}
