//! Persist downloaded map payloads for offline replay after reload.

use sow_core::maps::{self, MapCatalogEntry};

#[cfg(target_arch = "wasm32")]
const STORAGE_KEY_PREFIX: &str = "sow_map_br_v2:";
#[cfg(target_arch = "wasm32")]
const MAX_LOCAL_STORAGE_MAP_BYTES: usize = 1_500_000;

#[cfg(target_arch = "wasm32")]
fn storage_key(map_key: &str) -> String {
    format!("{STORAGE_KEY_PREFIX}{}", maps::map_key(map_key))
}

fn official_entry(key: &str) -> Option<&'static MapCatalogEntry> {
    static CATALOG: std::sync::OnceLock<Vec<MapCatalogEntry>> = std::sync::OnceLock::new();
    CATALOG
        .get_or_init(|| {
            sow_core::map_file::parse_catalog(sow_core::repo_asset_bytes!("maps/catalog.bin"))
                .expect("bundled map catalog is valid")
                .entries
        })
        .iter()
        .find(|entry| entry.key == key)
}

fn validate_payload(key: &str, bytes: &[u8]) -> Result<bool, sow_core::map_file::MapFileError> {
    let map = maps::load_map_from_payload(bytes)?;
    Ok(official_entry(key)
        .is_none_or(|entry| (map.width, map.height) == (entry.width, entry.height)))
}

pub(crate) fn download_url(base: &str, key: &str) -> String {
    let base = base.trim_end_matches('/');
    let mut url = format!("{base}/{key}/map.bin.br");
    if let Some(entry) = official_entry(key) {
        use std::fmt::Write;
        let _ = write!(url, "?size={}x{}", entry.width, entry.height);
    }
    url
}

/// Load a previously cached map payload, if any.
pub fn load(map_key: &str) -> Option<Vec<u8>> {
    let key = maps::map_key(map_key);
    #[cfg(target_arch = "wasm32")]
    {
        let window = web_sys::window()?;
        let storage = window.local_storage().ok()??;
        let stored = storage.get_item(&storage_key(&key)).ok()??;
        let bytes = base64_decode(&stored)?;
        if matches!(validate_payload(&key, &bytes), Ok(true)) {
            return Some(bytes);
        }
        let _ = storage.remove_item(&storage_key(&key));
        return None;
    }
}

/// Store a map payload after a successful download or SP session.
///
/// Structurally valid maps from another server release remain usable for the
/// current session but are not cached against this build's local catalog.
pub fn persist(map_key: &str, bytes: &[u8]) -> bool {
    let key = maps::map_key(map_key);
    match validate_payload(&key, bytes) {
        Err(error) => {
            log::warn!("map_cache: skip invalid payload ({map_key}): {error}");
            return false;
        }
        Ok(false) => {
            log::debug!(
                "map_cache: skip local persistence for map with dimensions that differ from this build ({map_key}); retaining it for this session"
            );
            return true;
        }
        Ok(true) => {}
    }
    #[cfg(target_arch = "wasm32")]
    {
        let Some(window) = web_sys::window() else {
            return true;
        };
        let Ok(Some(storage)) = window.local_storage() else {
            return true;
        };
        if bytes.len() > MAX_LOCAL_STORAGE_MAP_BYTES {
            log::debug!(
                "map_cache: skip localStorage persistence for large map {key} ({} bytes); keeping it in memory",
                bytes.len()
            );
            return true;
        }
        let Some(encoded) = base64_encode(bytes) else {
            log::warn!("map_cache: base64 encode failed for {key}");
            return true;
        };
        if let Err(e) = storage.set_item(&storage_key(&key), &encoded) {
            if format!("{e:?}").contains("QuotaExceededError") {
                clear_cached_maps(&storage);
                if let Err(retry_error) = storage.set_item(&storage_key(&key), &encoded) {
                    log::debug!("map_cache: localStorage cache skipped for {key}: {retry_error:?}");
                }
            } else {
                log::debug!("map_cache: localStorage cache unavailable for {key}: {e:?}");
            }
        }
    }
    true
}

#[cfg(target_arch = "wasm32")]
fn clear_cached_maps(storage: &web_sys::Storage) {
    let len = storage.length().unwrap_or(0);
    let keys = (0..len)
        .filter_map(|index| storage.key(index).ok().flatten())
        .filter(|key| key.starts_with(STORAGE_KEY_PREFIX))
        .collect::<Vec<_>>();
    for key in keys {
        let _ = storage.remove_item(&key);
    }
}

/// Map keys with a valid cached payload.
pub fn list_cached_keys() -> Vec<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(window) = web_sys::window() else {
            return Vec::new();
        };
        let Ok(Some(storage)) = window.local_storage() else {
            return Vec::new();
        };
        let len = storage.length().unwrap_or(0);
        let mut keys = Vec::new();
        for i in 0..len {
            let Ok(Some(name)) = storage.key(i) else {
                continue;
            };
            if let Some(slug) = name.strip_prefix(STORAGE_KEY_PREFIX) {
                keys.push(slug.to_string());
            }
        }
        keys.sort();
        keys
    }
}

/// Build catalog entries from cached map headers (offline fallback).
pub fn catalog_from_cache() -> Vec<MapCatalogEntry> {
    let mut entries = Vec::new();
    for key in list_cached_keys() {
        let Some(bytes) = load(&key) else {
            continue;
        };
        let Ok(map) = maps::load_map_from_payload(&bytes) else {
            continue;
        };
        entries.push(MapCatalogEntry {
            key: key.clone(),
            display_name: map.display_name,
            width: map.width,
            height: map.height,
            num_land_tiles: map.num_land_tiles,
            multiplayer_frequency: 1,
            default_roster: map.default_roster,
            roster_presets: map
                .rosters
                .into_iter()
                .map(|preset| sow_core::map_file::MapRosterMeta {
                    id: preset.id,
                    name: preset.name,
                })
                .collect(),
        });
    }
    entries.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
    });
    entries
}

/// Hydrate in-memory map cache from persistent storage.
pub fn hydrate_asset_maps(maps: &mut std::collections::HashMap<String, Vec<u8>>) {
    for key in list_cached_keys() {
        if let Some(bytes) = load(&key) {
            maps.entry(key).or_insert(bytes);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn base64_encode(bytes: &[u8]) -> Option<String> {
    Some(encode_base64(bytes))
}

#[cfg(target_arch = "wasm32")]
fn base64_decode(encoded: &str) -> Option<Vec<u8>> {
    decode_base64(encoded).ok()
}

#[cfg(target_arch = "wasm32")]
fn encode_base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(target_arch = "wasm32")]
fn decode_base64(input: &str) -> Result<Vec<u8>, ()> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes: Vec<u8> = input.bytes().filter(|&b| b != b'=').collect();
    let mut out = Vec::new();
    for chunk in bytes.chunks(4) {
        if chunk.len() < 2 {
            return Err(());
        }
        let mut n = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            let v = val(c).ok_or(())?;
            n |= (v as u32) << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Ok(out)
}
