//! Single asset URL configuration for the browser client.
//!
//! Strict by design: every endpoint must be declared explicitly as a JavaScript global.
//! There are NO defaults and NO derivations — a missing endpoint is a
//! packaging/serving bug and must crash the client at
//! boot. A guessed `/api` once routed database traffic to the CrazyGames CDN
//! (403) and silently booted players into the wrong mode; that class of
//! silent misrouting is forbidden here.

#[derive(Clone, Debug)]
pub struct AssetConfig {
    pub maps_base: String,
    pub local_map_preview: bool,
    pub assets_base: String,
    pub database_base: String,
}
impl AssetConfig {
    /// Resolve once at boot from explicit JavaScript globals.
    /// Missing configuration panics — the client never guesses endpoints.
    pub fn resolve() -> Self {
        let maps_base = require_endpoint("SOW_MAPS_URL");
        let local_map_preview = web_sys::window()
            .and_then(|window| js_sys::Reflect::get(&window, &"SOW_LOCAL_MAP_PREVIEW".into()).ok())
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        let assets_base = require_endpoint("SOW_ASSETS_URL");
        let database_base = require_endpoint("SOW_DATABASE_URL");
        log::info!(
            "AssetConfig maps={} assets={} database={}",
            maps_base,
            assets_base,
            database_base
        );
        Self {
            maps_base,
            local_map_preview,
            assets_base,
            database_base,
        }
    }

    pub(crate) fn js_global(name: &str) -> Option<String> {
        let window = web_sys::window()?;
        let val = js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str(name)).ok()?;
        val.as_string().filter(|s| !s.is_empty())
    }

    pub(crate) fn js_global_bool(name: &str) -> bool {
        web_sys::window()
            .and_then(|window| {
                js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str(name)).ok()
            })
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
    }

    pub(crate) fn set_js_global_bool(name: &str, value: bool) {
        if let Some(window) = web_sys::window() {
            let _ = js_sys::Reflect::set(
                &window,
                &wasm_bindgen::JsValue::from_str(name),
                &wasm_bindgen::JsValue::from_bool(value),
            );
        }
    }
}

/// Explicit browser configuration only: every endpoint comes from a JS global.
/// Missing/empty value = panic. No fallback, no derivation, ever.
pub(crate) fn require_endpoint(name: &str) -> String {
    if let Some(v) = AssetConfig::js_global(name) {
        return v;
    }
    panic!(
        "SOW endpoint not configured: {name}. Set the JS global in the web shell. \
         Refusing to guess a fallback."
    );
}
