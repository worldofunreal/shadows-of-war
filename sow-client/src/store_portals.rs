//! Partner portal SDK hooks (Poki / CrazyGames). No-op when JS helpers are absent.

use crate::platform_identity::PlatformIdentity;

#[cfg(target_arch = "wasm32")]
thread_local! {
    static PORTAL_LOADING_FINISHED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

#[cfg(target_arch = "wasm32")]
fn window() -> Option<web_sys::Window> {
    web_sys::window()
}

#[cfg(target_arch = "wasm32")]
fn get_window_value(name: &str) -> Option<wasm_bindgen::JsValue> {
    let w = window()?;
    js_sys::Reflect::get(&w, &wasm_bindgen::JsValue::from_str(name)).ok()
}

#[cfg(target_arch = "wasm32")]
fn call_window_hook(name: &str) {
    let Some(val) = get_window_value(name) else {
        return;
    };
    if val.is_function() {
        let Ok(func) = val.dyn_into::<js_sys::Function>() else {
            return;
        };
        let _ = func.call0(&wasm_bindgen::JsValue::NULL);
    }
}

#[cfg(target_arch = "wasm32")]
fn call_window_hook_str(name: &str, arg: &str) {
    let Some(val) = get_window_value(name) else {
        return;
    };
    if val.is_function() {
        let Ok(func) = val.dyn_into::<js_sys::Function>() else {
            return;
        };
        let _ = func.call1(
            &wasm_bindgen::JsValue::NULL,
            &wasm_bindgen::JsValue::from_str(arg),
        );
    }
}

#[cfg(target_arch = "wasm32")]
fn take_window_u64(name: &str) -> Option<u64> {
    let val = get_window_value(name)?;
    if val.is_null() || val.is_undefined() {
        return None;
    }
    if let Some(s) = val.as_string() {
        return s.parse().ok();
    }
    val.as_f64().map(|n| n as u64)
}

#[cfg(target_arch = "wasm32")]
fn take_window_bool(name: &str) -> bool {
    get_window_value(name)
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

pub fn gameplay_start() {
    call_window_hook("SOW_portalGameplayStart");
}

pub fn gameplay_stop() {
    call_window_hook("SOW_portalGameplayStop");
}

/// Stop after a match ended on its own. Only this stop may request a CrazyGames
/// midgame ad; leaving early uses plain `gameplay_stop`.
pub fn gameplay_stop_match_ended() {
    call_window_hook_str("SOW_portalGameplayStop", "match_ended");
}

pub fn track_product_event(name: &str) {
    track_product_event_with(name, &serde_json::Value::Null);
}

pub fn track_product_event_with(name: &str, props: &serde_json::Value) {
    let payload = serde_json::json!({ "name": name, "props": props }).to_string();
    call_window_hook_str("SOW_trackExperienceEvent", &payload);
}

pub fn wait_bucket(started_at: Option<web_time::Instant>) -> &'static str {
    let Some(started_at) = started_at else {
        return "unknown";
    };
    let seconds = started_at.elapsed().as_secs();
    match seconds {
        0..=4 => "under_5s",
        5..=14 => "5_15s",
        15..=59 => "15_60s",
        _ => "60s_plus",
    }
}

pub fn duration_bucket(started_at: Option<web_time::Instant>) -> &'static str {
    let Some(started_at) = started_at else {
        return "unknown";
    };
    let seconds = started_at.elapsed().as_secs();
    match seconds {
        0..=59 => "under_1m",
        60..=299 => "1_5m",
        300..=899 => "5_15m",
        _ => "15m_plus",
    }
}

pub fn load_stop() {
    let already_finished = PORTAL_LOADING_FINISHED.with(|finished| finished.replace(true));
    if !already_finished {
        call_window_hook("SOW_portalLoadStop");
    }
}

#[cfg(target_arch = "wasm32")]
fn read_runtime_bool(key: &str) -> Option<bool> {
    let runtime = get_window_value("SOW_RUNTIME")?;
    if runtime.is_null() || runtime.is_undefined() {
        return None;
    }
    js_sys::Reflect::get(&runtime, &wasm_bindgen::JsValue::from_str(key))
        .ok()
        .and_then(|v| v.as_bool())
}

pub fn is_portal_embed() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(b) = read_runtime_bool("portal_embed") {
            return b;
        }
        if let Some(v) = get_window_value("SOW_isPortalEmbed") {
            if let Some(b) = v.as_bool() {
                return b;
            }
            if v.is_function() {
                if let Ok(func) = v.dyn_into::<js_sys::Function>() {
                    if let Ok(res) = func.call0(&wasm_bindgen::JsValue::NULL) {
                        return res.as_bool().unwrap_or(false);
                    }
                }
            }
        }
        false
    }
}

/// Jest's signed player (JWS), set by the Jest bridge. The data service uses it to tie
/// this device's account to the Jest player.
pub fn jest_player_signed() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        get_window_value("SOW_JEST_PLAYER_SIGNED")
            .and_then(|value| value.as_string())
            .filter(|token| !token.is_empty())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

pub fn is_jest() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        get_window_value("SOW_PORTAL")
            .and_then(|value| value.as_string())
            .is_some_and(|portal| portal == "jest")
            || read_runtime_bool("jest").unwrap_or(false)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

pub fn is_android_twa() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(value) = get_window_value("SOW_isAndroidTwa") else {
            return false;
        };
        if let Ok(function) = value.dyn_into::<js_sys::Function>() {
            return function
                .call0(&wasm_bindgen::JsValue::NULL)
                .ok()
                .and_then(|value| value.as_bool())
                .unwrap_or(false);
        }
        false
    }
}

pub fn should_fetch_cloud_profile() -> bool {
    // Anonymous browsers receive a canonical account and display name.
    // Portal embedding is not a reason to bypass the canonical profile flow.
    true
}

pub fn refresh_identity_session() {
    #[cfg(target_arch = "wasm32")]
    call_window_hook("SOW_retryIdentityProfile");
}

pub fn identity_profile_load_succeeded() {
    #[cfg(target_arch = "wasm32")]
    call_window_hook("SOW_identityProfileLoadSucceeded");
}

/// The shell leaves this flag when the page closes or refreshes during the intro tutorial, when no
/// Rust code can run. The next boot reads it once and treats the tutorial as exited.
pub fn take_tutorial_abandoned() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(storage) = window().and_then(|window| window.local_storage().ok().flatten())
        else {
            return false;
        };
        let key = "sow_tutorial_abandoned";
        let flagged = storage.get_item(key).ok().flatten().is_some();
        if flagged {
            let _ = storage.remove_item(key);
        }
        flagged
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

pub fn load_portal_progress() -> Option<crate::player_progress::PlayerProgress> {
    #[cfg(target_arch = "wasm32")]
    {
        let json = get_window_value("SOW_PORTAL_PROGRESS_JSON")
            .and_then(|value| value.as_string())
            .filter(|value| !value.is_empty())
            .or_else(|| {
                if is_jest() {
                    None
                } else {
                    window()
                        .and_then(|window| window.local_storage().ok().flatten())
                        .and_then(|storage| {
                            storage
                                .get_item(crate::player_progress::STORAGE_KEY)
                                .ok()
                                .flatten()
                        })
                }
            })?;
        serde_json::from_str(&json).ok()
    }
}

pub fn save_portal_progress(progress: &crate::player_progress::PlayerProgress) {
    let Ok(json) = serde_json::to_string(progress) else {
        return;
    };
    call_window_hook_str("SOW_portalSaveProgress", &json);
    #[cfg(target_arch = "wasm32")]
    if !is_jest() {
        if let Some(storage) = window().and_then(|window| window.local_storage().ok().flatten()) {
            let _ = storage.set_item(crate::player_progress::STORAGE_KEY, &json);
        }
    }
}

/// Read platform identity set by the portal SDK during init.
pub fn load_identity(fallback_name: &str) -> PlatformIdentity {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(obj) = get_window_value("SOW_PLATFORM_IDENTITY") {
            if !obj.is_null() && !obj.is_undefined() {
                let provider = js_string_field(&obj, "provider").unwrap_or_else(|| "self".into());
                let display_name = js_string_field(&obj, "displayName")
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| fallback_name.to_string());
                let external_id = js_string_field(&obj, "externalId");
                let avatar_url = js_string_field(&obj, "avatarUrl");
                let auth_token = js_string_field(&obj, "token");
                let provider_static: &'static str = match provider.as_str() {
                    "sow" => "sow",
                    "crazygames" => "crazygames",
                    "poki" => "poki",
                    "gamecenter" => "gamecenter",
                    "playgames" => "playgames",
                    "steam" => "steam",
                    "discord" => "discord",
                    "google" => "google",
                    "meta" => "meta",
                    _ => "self",
                };
                return PlatformIdentity {
                    provider: provider_static,
                    display_name,
                    external_id,
                    avatar_url,
                    auth_token,
                };
            }
        }
        if let Some(storage) = window().and_then(|w| w.local_storage().ok().flatten()) {
            if let Ok(Some(token)) = storage.get_item("sow_session_token") {
                if let Ok(Some(user_raw)) = storage.get_item("sow_user_data") {
                    if let Ok(user_val) = serde_json::from_str::<serde_json::Value>(&user_raw) {
                        let id = user_val
                            .get("account_id")
                            .and_then(|v| v.as_str())
                            .map(ToString::to_string);
                        let name = user_val
                            .get("display_name")
                            .and_then(|v| v.as_str())
                            .unwrap_or(fallback_name)
                            .to_string();
                        return PlatformIdentity {
                            provider: "sow",
                            display_name: name,
                            external_id: id,
                            avatar_url: None,
                            auth_token: Some(token),
                        };
                    }
                }
            }
        }
    }
    PlatformIdentity::self_hosted(fallback_name.to_string())
}

#[cfg(target_arch = "wasm32")]
fn js_string_field(obj: &wasm_bindgen::JsValue, key: &str) -> Option<String> {
    js_sys::Reflect::get(obj, &wasm_bindgen::JsValue::from_str(key))
        .ok()
        .and_then(|v| v.as_string())
}

pub fn take_pending_invite_lobby() -> Option<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let res = take_window_u64("SOW_PENDING_INVITE_LOBBY_ID");
        match res {
            Some(id) => {
                call_window_hook("SOW_portalClearPendingInvite");
                Some(id)
            }
            None => None,
        }
    }
}

pub fn take_host_private_pending() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let pending = take_window_bool("SOW_HOST_PRIVATE_PENDING");
        if pending {
            call_window_hook("SOW_portalClearHostPrivatePending");
        }
        pending
    }
}

pub fn poll_pending_invite_lobby() -> Option<u64> {
    #[cfg(target_arch = "wasm32")]
    {
        let id = take_window_u64("SOW_PENDING_INVITE_LOBBY_ID")?;
        call_window_hook("SOW_portalClearPendingInvite");
        Some(id)
    }
}

pub fn update_room(lobby_id: u64, joinable: bool, build_version: &str) {
    let json = format!(
        r#"{{"roomId":"{lobby_id}","isJoinable":{joinable},"inviteParams":{{"lobbyId":"{lobby_id}","buildVersion":"{build_version}"}}}}"#
    );
    call_window_hook_str("SOW_portalUpdateRoom", &json);
}

pub fn left_room() {
    call_window_hook("SOW_portalLeftRoom");
}

pub fn happytime() {
    call_window_hook("SOW_portalHappytime");
}
pub fn show_auth_prompt() {
    call_window_hook("SOW_portalShowAuthPrompt");
}

pub fn sign_out() {
    call_window_hook("SOW_portalSignOut");
}

pub fn poll_auth_changed() -> bool {
    let changed = take_window_bool("SOW_AUTH_CHANGED");
    if changed {
        call_window_hook("SOW_portalClearAuthChanged");
    }
    changed
}

// Leaderboard scores are submitted server-side on match finalize (sow-data
// posts to leaderboard.crazygames.com with the deployment API key). The old
// client-side submitScore path used a placeholder encryption key and never
// worked — removed.
