//! Map downloads and the portal identity picture. Nameplate portraits load in
//! `render/avatars.rs`.
use sow_render::map_renderer::TerrainImage;
use std::collections::{HashMap, HashSet};

pub struct AssetLoader {
    pub map_catalog: Option<Vec<sow_core::maps::MapCatalogEntry>>,
    pub catalog_in_flight: bool,
    pub maps: HashMap<String, Vec<u8>>,
    pub maps_in_flight: HashSet<String>,
    pub terrain_art: Option<(String, TerrainImage)>,
    pub terrain_tiles: Option<(String, Vec<TerrainImage>)>,
    pub terrain_art_in_flight: bool,
    pub terrain_tiles_pending: Option<String>,
    pub portal_avatar: Option<Vec<u8>>,
    pub portal_avatar_request: Option<String>,
    pub portal_avatar_in_flight: bool,
}

impl Default for AssetLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl AssetLoader {
    pub fn new() -> Self {
        Self {
            map_catalog: None,
            catalog_in_flight: false,
            maps: HashMap::new(),
            maps_in_flight: HashSet::new(),
            terrain_art: None,
            terrain_tiles: None,
            terrain_art_in_flight: false,
            terrain_tiles_pending: None,
            portal_avatar: None,
            portal_avatar_request: None,
            portal_avatar_in_flight: false,
        }
    }

    pub fn map_key(name: &str) -> String {
        sow_core::maps::map_key(name)
    }

    pub fn has_map(&self, name: &str) -> bool {
        let key = Self::map_key(name);
        self.maps.contains_key(&key) || sow_core::maps::map_payload_available(&key)
    }

    pub fn restore_cached_map(&mut self, name: &str) -> bool {
        let key = Self::map_key(name);
        if self.has_map(&key) {
            return true;
        }
        if let Some(bytes) = crate::map_cache::load(&key) {
            self.maps.insert(key, bytes);
            return true;
        }
        false
    }

    pub fn take_map(&mut self, name: &str) -> Option<Vec<u8>> {
        let key = Self::map_key(name);
        // Browser downloads and local cache entries are validated on insertion.
        // Engine init parses these bytes immediately, so avoid another Brotli pass.
        let cached = self.maps.remove(&key);
        if cfg!(target_arch = "wasm32")
            && key == sow_core::maps::DEFAULT_MAP_KEY
            && cached.is_some()
        {
            return cached;
        }
        sow_core::maps::load_map_br_payload(&key, cached)
    }

    pub fn queue_portal_avatar(&mut self, url: String) {
        if self.portal_avatar.is_none() && !self.portal_avatar_in_flight {
            self.portal_avatar_request = Some(url);
        }
    }

    pub fn note_portal_avatar_failed(&mut self, _reason: impl Into<String>) {
        self.portal_avatar_in_flight = false;
        self.portal_avatar_request = None;
    }

    pub fn ingest_portal_avatar_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        image::load_from_memory(bytes).map_err(|error| format!("decode avatar: {error}"))?;
        self.portal_avatar = Some(bytes.to_vec());
        self.portal_avatar_in_flight = false;
        self.portal_avatar_request = None;
        Ok(())
    }

    pub fn get_assets_to_fetch(
        &mut self,
        lobbies: &[sow_core::protocol::LobbyInfo],
    ) -> Vec<String> {
        lobbies
            .iter()
            // Custom maps are downloaded on JoinAck. Browsing only needs thumbnails.
            .filter(|lobby| lobby.kind == sow_core::protocol::LobbyKind::Matchmaking)
            .filter_map(|lobby| {
                let key = Self::map_key(&lobby.map_name);
                // The browser used to bundle World. Keep its new download tied to
                // selection or admission, even when a public World lobby is visible.
                if cfg!(target_arch = "wasm32") && key == sow_core::maps::DEFAULT_MAP_KEY {
                    return None;
                }
                (!self.restore_cached_map(&key) && self.maps_in_flight.insert(key.clone()))
                    .then_some(key)
            })
            .collect()
    }
}
