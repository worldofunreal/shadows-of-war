#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsQuality {
    Low,
    Medium,
    High,
}

impl GraphicsQuality {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "low" => Some(Self::Low),
            "medium" | "mid" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    /// Uses `Medium` as the balanced universal baseline across all devices.
    pub fn default_for_device() -> Self {
        Self::Medium
    }

    #[inline]
    pub fn terrain_relief(self) -> bool {
        !matches!(self, Self::Low)
    }

    #[inline]
    pub fn surface_detail_enabled(self) -> bool {
        matches!(self, Self::High)
    }

    #[inline]
    pub fn capture_ramp_enabled(self) -> bool {
        !matches!(self, Self::Low)
    }

    #[inline]
    pub fn capture_ramp_min_zoom(self) -> f32 {
        match self {
            Self::High => 1.5,
            Self::Medium => 3.0,
            Self::Low => f32::INFINITY,
        }
    }

    #[inline]
    pub fn dpr_cap(self) -> Option<f64> {
        #[cfg(target_arch = "wasm32")]
        {
            match self {
                Self::High => {
                    if crate::web_canvas::is_mobile_pointer() {
                        Some(1.5)
                    } else {
                        None
                    }
                }
                Self::Medium => Some(1.25),
                Self::Low => {
                    if crate::web_canvas::is_low_end_mobile() {
                        Some(0.85)
                    } else {
                        Some(1.0)
                    }
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            None
        }
    }

    #[inline]
    pub fn land_cache_budget_us(self) -> u64 {
        match self {
            Self::High => 450,
            Self::Medium => 300,
            Self::Low => 220,
        }
    }

    #[inline]
    pub fn building_cull_zoom_scale(self) -> f32 {
        match self {
            Self::High => 1.0,
            Self::Medium => 1.15,
            Self::Low => 1.45,
        }
    }

    #[inline]
    pub fn nameplate_capacity_limit(self) -> Option<usize> {
        match self {
            Self::High => None,
            Self::Medium => Some(4000),
            Self::Low => Some(2000),
        }
    }
}

pub struct SettingsState {
    pub music_volume: f32,
    pub sfx_volume: f32,
    pub mute_all: bool,
    pub reduced_motion: bool,
    reduced_motion_is_explicit: bool,
    pub free_zoom_out: bool,
    pub graphics_quality: GraphicsQuality,
    graphics_quality_is_explicit: bool,
    pub terrain_relief: bool,
    terrain_relief_is_explicit: bool,
    pub auto_place_districts: bool,
    pub show_fps_ping: bool,
    pub show_match_clock: bool,
    pub haptics: bool,
    pub show_dev_tools: bool,
}

impl SettingsState {
    #[cfg(target_arch = "wasm32")]
    const MUSIC_VOLUME_KEY: &'static str = "sow_settings_v1_music_volume";
    #[cfg(target_arch = "wasm32")]
    const SFX_VOLUME_KEY: &'static str = "sow_settings_v1_sfx_volume";
    #[cfg(target_arch = "wasm32")]
    const MUTE_ALL_KEY: &'static str = "sow_settings_v1_mute_all";
    #[cfg(target_arch = "wasm32")]
    const REDUCED_MOTION_KEY: &'static str = "sow_settings_v1_reduced_motion";
    #[cfg(target_arch = "wasm32")]
    const GRAPHICS_QUALITY_KEY: &'static str = "sow_settings_v1_graphics_quality";
    #[cfg(target_arch = "wasm32")]
    const TERRAIN_RELIEF_KEY: &'static str = "sow_settings_v1_terrain_relief";
    #[cfg(target_arch = "wasm32")]
    const AUTO_PLACE_DISTRICTS_KEY: &'static str = "sow_settings_v1_auto_place_districts";
    #[cfg(target_arch = "wasm32")]
    const FREE_ZOOM_OUT_KEY: &'static str = "sow_settings_v1_free_zoom_out";
    #[cfg(target_arch = "wasm32")]
    const SHOW_FPS_PING_KEY: &'static str = "sow_settings_v1_show_fps_ping";
    const SHOW_MATCH_CLOCK_KEY: &'static str = "sow_settings_v1_show_match_clock";
    #[cfg(target_arch = "wasm32")]
    const HAPTICS_KEY: &'static str = "sow_settings_v1_haptics";
    #[cfg(target_arch = "wasm32")]
    const SHOW_DEV_TOOLS_KEY: &'static str = "sow_settings_v1_show_dev_tools";

    pub fn load_local() -> Self {
        let mut settings = Self::default();
        #[cfg(target_arch = "wasm32")]
        if let Some(window) = web_sys::window() {
            let storage = window.local_storage().ok().flatten();
            if let Some(storage) = storage.as_ref() {
                settings.music_volume = storage
                    .get_item(Self::MUSIC_VOLUME_KEY)
                    .ok()
                    .flatten()
                    .and_then(|value| value.parse::<f32>().ok())
                    .filter(|value| value.is_finite())
                    .map(|value| value.clamp(0.0, 1.0))
                    .unwrap_or(settings.music_volume);
                settings.sfx_volume = storage
                    .get_item(Self::SFX_VOLUME_KEY)
                    .ok()
                    .flatten()
                    .and_then(|value| value.parse::<f32>().ok())
                    .filter(|value| value.is_finite())
                    .map(|value| value.clamp(0.0, 1.0))
                    .unwrap_or(settings.sfx_volume);
                settings.mute_all = storage
                    .get_item(Self::MUTE_ALL_KEY)
                    .ok()
                    .flatten()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(settings.mute_all);
                settings.free_zoom_out = storage
                    .get_item(Self::FREE_ZOOM_OUT_KEY)
                    .ok()
                    .flatten()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(settings.free_zoom_out);
                settings.auto_place_districts = storage
                    .get_item(Self::AUTO_PLACE_DISTRICTS_KEY)
                    .ok()
                    .flatten()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(settings.auto_place_districts);
                settings.show_fps_ping = storage
                    .get_item(Self::SHOW_FPS_PING_KEY)
                    .ok()
                    .flatten()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(settings.show_fps_ping);
                settings.haptics = storage
                    .get_item(Self::HAPTICS_KEY)
                    .ok()
                    .flatten()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(settings.haptics);
                settings.show_match_clock = storage
                    .get_item(Self::SHOW_MATCH_CLOCK_KEY)
                    .ok()
                    .flatten()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(settings.show_match_clock);
                settings.show_dev_tools = storage
                    .get_item(Self::SHOW_DEV_TOOLS_KEY)
                    .ok()
                    .flatten()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(settings.show_dev_tools);
            }
            let stored_graphics_quality = storage
                .as_ref()
                .and_then(|storage| storage.get_item(Self::GRAPHICS_QUALITY_KEY).ok().flatten())
                .and_then(|value| GraphicsQuality::parse(&value));
            let stored_terrain_relief = storage
                .as_ref()
                .and_then(|storage| storage.get_item(Self::TERRAIN_RELIEF_KEY).ok().flatten())
                .and_then(|value| value.parse::<bool>().ok());
            if let Some(quality) = stored_graphics_quality {
                settings.graphics_quality = quality;
                settings.graphics_quality_is_explicit = true;
                settings.terrain_relief = quality.terrain_relief();
                if let Some(value) = stored_terrain_relief {
                    settings.terrain_relief_is_explicit = true;
                    // Respect legacy explicit flat preference only if it somehow predated a quality write.
                    let _ = value;
                }
            } else if let Some(false) = stored_terrain_relief {
                settings.graphics_quality = GraphicsQuality::Low;
                settings.graphics_quality_is_explicit = true;
                settings.terrain_relief = false;
                settings.terrain_relief_is_explicit = true;
            } else {
                let quality = GraphicsQuality::default_for_device();
                settings.graphics_quality = quality;
                settings.terrain_relief = quality.terrain_relief();
                if let Some(value) = stored_terrain_relief {
                    settings.terrain_relief_is_explicit = true;
                    let _ = value;
                }
            }
            crate::web_canvas::set_graphics_dpr_cap(settings.graphics_quality.dpr_cap());
            let stored_reduced_motion = storage
                .as_ref()
                .and_then(|storage| storage.get_item(Self::REDUCED_MOTION_KEY).ok().flatten())
                .and_then(|value| value.parse::<bool>().ok());
            if let Some(value) = stored_reduced_motion {
                settings.reduced_motion = value;
                settings.reduced_motion_is_explicit = true;
            } else {
                settings.reduced_motion = window
                    .match_media("(prefers-reduced-motion: reduce)")
                    .ok()
                    .flatten()
                    .map(|query| query.matches())
                    .unwrap_or(false);
            }
        }
        settings
    }

    pub(crate) fn set_reduced_motion(&mut self, value: bool) {
        self.reduced_motion = value;
        self.reduced_motion_is_explicit = true;
    }

    pub(crate) fn set_graphics_quality(&mut self, quality: GraphicsQuality) {
        self.graphics_quality = quality;
        self.graphics_quality_is_explicit = true;
        self.terrain_relief = quality.terrain_relief();
        self.terrain_relief_is_explicit = true;
        #[cfg(target_arch = "wasm32")]
        crate::web_canvas::set_graphics_dpr_cap(quality.dpr_cap());
    }

    pub(crate) fn set_terrain_relief(&mut self, value: bool) {
        let quality = match (value, self.graphics_quality) {
            (false, _) => GraphicsQuality::Low,
            (true, GraphicsQuality::Low) => GraphicsQuality::Medium,
            (true, current) => current,
        };
        self.set_graphics_quality(quality);
    }

    pub fn persist_local(&self) {
        #[cfg(target_arch = "wasm32")]
        if let Some(storage) =
            web_sys::window().and_then(|window| window.local_storage().ok().flatten())
        {
            for (key, value) in [
                (Self::MUSIC_VOLUME_KEY, self.music_volume.to_string()),
                (Self::SFX_VOLUME_KEY, self.sfx_volume.to_string()),
                (Self::MUTE_ALL_KEY, self.mute_all.to_string()),
                (Self::FREE_ZOOM_OUT_KEY, self.free_zoom_out.to_string()),
                (
                    Self::AUTO_PLACE_DISTRICTS_KEY,
                    self.auto_place_districts.to_string(),
                ),
                (Self::SHOW_FPS_PING_KEY, self.show_fps_ping.to_string()),
                (
                    Self::SHOW_MATCH_CLOCK_KEY,
                    self.show_match_clock.to_string(),
                ),
                (Self::SHOW_DEV_TOOLS_KEY, self.show_dev_tools.to_string()),
                (Self::HAPTICS_KEY, self.haptics.to_string()),
            ] {
                if let Err(error) = storage.set_item(key, &value) {
                    log::warn!("settings: localStorage save failed for {key}: {error:?}");
                }
            }
            if self.graphics_quality_is_explicit {
                let value = self.graphics_quality.as_str();
                if let Err(error) = storage.set_item(Self::GRAPHICS_QUALITY_KEY, value) {
                    log::warn!(
                        "settings: localStorage save failed for {}: {error:?}",
                        Self::GRAPHICS_QUALITY_KEY
                    );
                }
            }
            if self.terrain_relief_is_explicit {
                let value = self.terrain_relief.to_string();
                if let Err(error) = storage.set_item(Self::TERRAIN_RELIEF_KEY, &value) {
                    log::warn!(
                        "settings: localStorage save failed for {}: {error:?}",
                        Self::TERRAIN_RELIEF_KEY
                    );
                }
            }
            if self.reduced_motion_is_explicit {
                let value = self.reduced_motion.to_string();
                if let Err(error) = storage.set_item(Self::REDUCED_MOTION_KEY, &value) {
                    log::warn!(
                        "settings: localStorage save failed for {}: {error:?}",
                        Self::REDUCED_MOTION_KEY
                    );
                }
            }
        }
    }
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            music_volume: 0.4,
            sfx_volume: 0.6,
            mute_all: false,
            reduced_motion: false,
            reduced_motion_is_explicit: false,
            free_zoom_out: false,
            graphics_quality: GraphicsQuality::Medium,
            graphics_quality_is_explicit: false,
            terrain_relief: true,
            terrain_relief_is_explicit: false,
            auto_place_districts: true,
            show_fps_ping: false,
            show_match_clock: false,
            haptics: true,
            show_dev_tools: false,
        }
    }
}
