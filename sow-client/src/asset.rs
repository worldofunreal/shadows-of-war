use crate::ClientPhase;
use crate::MapDownloadEvent;
use crate::app::SowApp;
use sow_render::map_renderer::TerrainImage;

const CAMPAIGN_TERRAIN_TILE_NAMES: [&str; 4] = ["01_nw", "02_ne", "03_sw", "04_se"];

fn campaign_terrain_tile_dimensions(map: &str) -> Option<(u32, u32)> {
    match map {
        "peten_clearing" => Some((2112, 1200)),
        "bital_pass" => Some((1792, 1248)),
        _ => None,
    }
}

#[cfg(target_arch = "wasm32")]
fn fetch_terrain_image(
    url: String,
    expected_dims: (u32, u32),
    complete: impl FnOnce(Result<TerrainImage, String>) + 'static,
) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    spawn_local(async move {
        let result = async {
            let window = web_sys::window().ok_or_else(|| "Missing browser window".to_owned())?;
            let error = |value: wasm_bindgen::JsValue| format!("{value:?}");
            let response: web_sys::Response = JsFuture::from(window.fetch_with_str(&url))
                .await
                .map_err(error)?
                .dyn_into()
                .map_err(error)?;
            if !response.ok() {
                return Err(format!("HTTP {}", response.status()));
            }
            let blob: web_sys::Blob = JsFuture::from(response.blob().map_err(error)?)
                .await
                .map_err(error)?
                .dyn_into()
                .map_err(error)?;
            let options = web_sys::ImageBitmapOptions::new();
            options.set_premultiply_alpha(web_sys::PremultiplyAlpha::None);
            options.set_color_space_conversion(web_sys::ColorSpaceConversion::None);
            let bitmap: TerrainImage = JsFuture::from(
                window
                    .create_image_bitmap_with_blob_and_image_bitmap_options(&blob, &options)
                    .map_err(error)?,
            )
            .await
            .map_err(error)?
            .dyn_into()
            .map_err(error)?;
            if (bitmap.width(), bitmap.height()) != expected_dims {
                return Err(format!(
                    "invalid terrain image dimensions, expected {expected_dims:?}"
                ));
            }
            Ok(bitmap)
        }
        .await;
        complete(result);
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch_terrain_image(
    url: String,
    expected_dims: (u32, u32),
    complete: impl FnOnce(Result<TerrainImage, String>) + Send + 'static,
) {
    ehttp::fetch(ehttp::Request::get(url), move |response| {
        use image::ImageDecoder;
        complete(response.and_then(|res| {
            if !res.ok {
                return Err(format!("HTTP {}", res.status));
            }
            let decoder = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(res.bytes))
                .map_err(|err| err.to_string())?;
            if decoder.dimensions() != expected_dims {
                return Err(format!(
                    "invalid terrain image dimensions, expected {expected_dims:?}"
                ));
            }
            image::DynamicImage::from_decoder(decoder)
                .map(image::DynamicImage::into_rgba8)
                .map_err(|err| err.to_string())
        }));
    });
}

impl SowApp {
    pub(crate) fn start_terrain_art_download(&self, map: String, expected_dims: (u32, u32)) {
        let base = self.asset_config.maps_base.trim_end_matches('/');
        let version =
            crate::asset_config::AssetConfig::js_global("SOW_MAPS_CACHE_BUST").unwrap_or_default();
        let url = if version.is_empty() {
            format!("{base}/{map}/terrain.webp")
        } else {
            format!("{base}/{map}/terrain.webp?v={version}")
        };
        let session = self.ui.campaign_session_id;
        let tx = self.tasks.map_tx.clone();
        fetch_terrain_image(url, expected_dims, move |result| {
            let _ = tx.send(MapDownloadEvent::TerrainArt {
                session,
                map,
                result,
            });
        });
    }

    pub(crate) fn start_campaign_terrain_tiles_download(&self, map: String) {
        use std::sync::{Arc, Mutex};

        let Some(expected_dims) = campaign_terrain_tile_dimensions(&map) else {
            log::warn!("No campaign terrain tile layout is registered for {map}");
            return;
        };
        let base = self.asset_config.maps_base.trim_end_matches('/');
        let version =
            crate::asset_config::AssetConfig::js_global("SOW_MAPS_CACHE_BUST").unwrap_or_default();
        let session = self.ui.campaign_session_id;
        let tx = self.tasks.map_tx.clone();
        let results = Arc::new(Mutex::new(
            (0..CAMPAIGN_TERRAIN_TILE_NAMES.len())
                .map(|_| None)
                .collect::<Vec<Option<Result<TerrainImage, String>>>>(),
        ));

        for (index, tile_name) in CAMPAIGN_TERRAIN_TILE_NAMES.iter().enumerate() {
            let filename = format!("{tile_name}.webp");
            let path = format!("{base}/{map}/terrain_tiles/{filename}");
            let url = if version.is_empty() {
                path
            } else {
                format!("{path}?v={version}")
            };
            let results = Arc::clone(&results);
            let tx = tx.clone();
            let map = map.clone();
            fetch_terrain_image(url, expected_dims, move |result| {
                let completed = {
                    let mut pending = results.lock().unwrap();
                    pending[index] = Some(result);
                    pending
                        .iter()
                        .all(Option::is_some)
                        .then(|| std::mem::take(&mut *pending))
                };
                if let Some(completed) = completed {
                    let result = completed
                        .into_iter()
                        .enumerate()
                        .map(|(index, result)| {
                            result
                                .expect("all campaign terrain tile requests completed")
                                .map_err(|reason| {
                                    format!("{}: {reason}", CAMPAIGN_TERRAIN_TILE_NAMES[index])
                                })
                        })
                        .collect();
                    let _ = tx.send(MapDownloadEvent::TerrainTiles {
                        session,
                        map,
                        result,
                    });
                }
            });
        }
    }

    pub(crate) fn start_map_download(&mut self, map_name: String) {
        let map_key = crate::ui::asset_loader::AssetLoader::map_key(&map_name);
        let already_in_flight = self.ui.app.asset_loader.maps_in_flight.contains(&map_key);
        self.ui.app.main_menu_state.downloading_map_name = Some(map_key.clone());
        self.ui.app.main_menu_state.is_downloading_map = true;
        if !already_in_flight {
            self.ui.app.main_menu_state.map_download_progress = 0;
            self.ui.app.main_menu_state.map_download_error = None;
            self.ui.app.main_menu_state.cached_map = None;
            self.ui.app.main_menu_state.cached_map_key = None;
        }

        if self.ui.app.main_menu_state.is_waiting
            && let (Some(lobby_id), Some(player_id)) = (self.sim.my_lobby_id, self.sim.my_player_id)
            && let Some(client) = self.net.client.as_ref()
            && let Ok(message) =
                bincode::serialize(&sow_core::protocol::ClientMessage::MapDownloadProgress {
                    lobby_id,
                    player_id,
                    progress: 0,
                })
        {
            client.send(message);
        }

        self.request_map_download(map_key);
    }

    pub(crate) fn prefetch_world_map(&mut self) {
        let key = sow_core::maps::DEFAULT_MAP_KEY;
        if !self.ui.app.asset_loader.maps_in_flight.contains(key)
            && !self.ui.app.asset_loader.restore_cached_map(key)
        {
            self.request_map_download(key.to_owned());
        }
    }

    fn request_map_download(&mut self, map_key: String) {
        if !self
            .ui
            .app
            .asset_loader
            .maps_in_flight
            .insert(map_key.clone())
        {
            return;
        }

        let url = crate::map_cache::download_url(&self.asset_config.maps_base, &map_key);
        let tx = self.tasks.map_tx.clone();
        let accumulated = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let total_bytes = std::sync::Arc::new(std::sync::Mutex::new(0usize));
        log::info!("Downloading map from: {url}");

        ehttp::streaming::fetch(
            ehttp::Request::get(&url),
            move |result: ehttp::Result<ehttp::streaming::Part>| match result {
                Ok(ehttp::streaming::Part::Response(response)) => {
                    if !response.ok {
                        let _ = tx.send(MapDownloadEvent::Error {
                            map_name: map_key.clone(),
                            reason: format!("HTTP {}", response.status),
                        });
                        return std::ops::ControlFlow::Break(());
                    }
                    if let Some(length) = response
                        .headers
                        .get("content-length")
                        .or_else(|| response.headers.get("Content-Length"))
                        .and_then(|value| value.parse::<usize>().ok())
                    {
                        *total_bytes.lock().unwrap() = length;
                    }
                    std::ops::ControlFlow::Continue(())
                }
                Ok(ehttp::streaming::Part::Chunk(chunk)) => {
                    if chunk.is_empty() {
                        let bytes = std::mem::take(&mut *accumulated.lock().unwrap());
                        let _ = tx.send(MapDownloadEvent::MapReady(map_key.clone(), bytes));
                        return std::ops::ControlFlow::Break(());
                    }
                    let mut bytes = accumulated.lock().unwrap();
                    bytes.extend_from_slice(&chunk);
                    let total = *total_bytes.lock().unwrap();
                    if total > 0 {
                        let progress = ((bytes.len() as f64 / total as f64) * 100.0) as u8;
                        let _ = tx.send(MapDownloadEvent::Progress(
                            map_key.clone(),
                            progress.min(99),
                        ));
                    }
                    std::ops::ControlFlow::Continue(())
                }
                Err(error) => {
                    let _ = tx.send(MapDownloadEvent::Error {
                        map_name: map_key.clone(),
                        reason: error.to_string(),
                    });
                    std::ops::ControlFlow::Break(())
                }
            },
        );
    }

    pub(crate) fn retry_map_download(&mut self) {
        if self.ui.app.main_menu_state.map_download_error.is_none() {
            return;
        }
        let Some(map_name) = self.ui.app.main_menu_state.downloading_map_name.clone() else {
            return;
        };
        let map_key = crate::ui::asset_loader::AssetLoader::map_key(&map_name);
        self.ui.app.asset_loader.maps.remove(&map_key);
        self.ui.app.asset_loader.maps_in_flight.remove(&map_key);
        self.start_map_download(map_name);
    }

    pub fn update_assets(&mut self) {
        // Portraits start loading as soon as the match snapshot names the roster; pending faces
        // use the atlas fallback and finish loading in the background after the match starts.
        let match_loader = self.ui.app.phase == ClientPhase::Splash
            && self.ui.app.splash_state.job == crate::ui::loading_screen::SplashJob::EnterGame;
        if self.ui.app.phase == ClientPhase::Playing || match_loader {
            if let Some(snapshot) = self.sim.current_snapshot.as_ref() {
                self.gfx
                    .avatars
                    .add_players(snapshot, self.sim.my_player_id);
            }
        } else {
            self.gfx.avatars.end_match();
        }
        self.poll_portal_avatar_fetch();
        self.poll_database_events();

        // Poll map download channel
        while let Ok(res) = self.tasks.map_rx.try_recv() {
            match res {
                MapDownloadEvent::CatalogReady(entries) => {
                    self.ui.app.asset_loader.catalog_in_flight = false;
                    self.ui
                        .app
                        .main_menu_state
                        .apply_map_catalog_custom(&entries);
                    self.ui.app.asset_loader.map_catalog = Some(entries);
                }
                MapDownloadEvent::Progress(downloaded_map_name, progress) => {
                    if Some(downloaded_map_name.clone())
                        == self.ui.app.main_menu_state.downloading_map_name
                    {
                        self.ui.app.main_menu_state.map_download_progress = progress;
                        if let (Some(lid), Some(pid)) =
                            (self.sim.my_lobby_id, self.sim.my_player_id)
                            && self.ui.app.main_menu_state.is_waiting
                            && let Some(c) = self.net.client.as_ref()
                        {
                            c.send(
                                bincode::serialize(
                                    &sow_core::protocol::ClientMessage::MapDownloadProgress {
                                        lobby_id: lid,
                                        player_id: pid,
                                        progress,
                                    },
                                )
                                .unwrap(),
                            );
                        }
                    }
                }
                MapDownloadEvent::MapReady(map_name, bytes) => {
                    self.ui.app.asset_loader.maps_in_flight.remove(&map_name);
                    if !crate::map_cache::persist(&map_name, &bytes) {
                        log::error!("Downloaded map {map_name} is invalid");
                        if Some(map_name.clone())
                            == self.ui.app.main_menu_state.downloading_map_name
                        {
                            self.ui.app.main_menu_state.is_downloading_map = false;
                            self.ui.app.main_menu_state.map_download_error =
                                Some("Downloaded map data is invalid".to_string());
                        }
                        continue;
                    }
                    self.ui
                        .app
                        .asset_loader
                        .maps
                        .insert(map_name.clone(), bytes.clone());

                    if Some(map_name.clone()) == self.ui.app.main_menu_state.downloading_map_name {
                        log::info!("Map download completed successfully.");
                        self.ui.app.main_menu_state.cached_map = Some(bytes);
                        self.ui.app.main_menu_state.is_downloading_map = false;
                        self.ui.app.main_menu_state.map_download_progress = 100;
                        self.ui.app.main_menu_state.map_download_error = None;

                        if let (Some(lid), Some(pid)) =
                            (self.sim.my_lobby_id, self.sim.my_player_id)
                            && self.ui.app.main_menu_state.is_waiting
                            && let Some(c) = self.net.client.as_ref()
                        {
                            c.send(
                                bincode::serialize(
                                    &sow_core::protocol::ClientMessage::MapDownloadProgress {
                                        lobby_id: lid,
                                        player_id: pid,
                                        progress: 100,
                                    },
                                )
                                .unwrap(),
                            );
                            c.send(
                                bincode::serialize(
                                    &sow_core::protocol::ClientMessage::LobbyReady {
                                        lobby_id: lid,
                                        player_id: pid,
                                    },
                                )
                                .unwrap(),
                            );
                        }
                    }
                }
                MapDownloadEvent::PortalAvatarReady { bytes } => {
                    match self.ui.app.asset_loader.ingest_portal_avatar_bytes(&bytes) {
                        Ok(()) => log::info!("Loaded portal identity avatar"),
                        Err(e) => log::warn!("Failed to ingest portal avatar: {e}"),
                    }
                }
                MapDownloadEvent::TerrainArt {
                    session,
                    map,
                    result,
                } => {
                    if session == self.ui.campaign_session_id {
                        self.ui.app.asset_loader.terrain_art_in_flight = false;
                        match result {
                            Ok(image) => self.ui.app.asset_loader.terrain_art = Some((map, image)),
                            Err(reason) => {
                                log::warn!("Terrain art unavailable for '{map}': {reason}")
                            }
                        }
                    }
                }
                MapDownloadEvent::TerrainTiles {
                    session,
                    map,
                    result,
                } => {
                    if session == self.ui.campaign_session_id {
                        match result {
                            Ok(tiles) => {
                                self.ui.app.asset_loader.terrain_tiles = Some((map, tiles));
                            }
                            Err(reason) => {
                                log::warn!("Terrain tiles unavailable for '{map}': {reason}");
                            }
                        }
                    }
                }
                MapDownloadEvent::PortalAvatarFailed { reason } => {
                    self.ui.app.asset_loader.note_portal_avatar_failed(reason);
                }
                MapDownloadEvent::Error { map_name, reason } => {
                    self.ui.app.asset_loader.maps_in_flight.remove(&map_name);
                    log::error!("Map download aborted for {map_name}: {reason}");
                    if Some(map_name.clone()) == self.ui.app.main_menu_state.downloading_map_name {
                        self.ui.app.main_menu_state.is_downloading_map = false;
                        self.ui.app.main_menu_state.map_download_error = Some(reason);
                    }
                }
            }
        }
    }

    fn poll_portal_avatar_fetch(&mut self) {
        if self.ui.app.asset_loader.portal_avatar.is_some()
            || self.ui.app.asset_loader.portal_avatar_in_flight
        {
            return;
        }
        let Some(url) = self.ui.app.asset_loader.portal_avatar_request.clone() else {
            return;
        };
        self.ui.app.asset_loader.portal_avatar_in_flight = true;
        self.ui.app.asset_loader.portal_avatar_request = None;
        log::debug!("Fetching portal avatar url={url}");
        let tx = self.tasks.map_tx.clone();
        Self::fetch_portal_avatar(url, tx);
    }

    fn fetch_portal_avatar(url: String, tx: crate::app::WakeSender<MapDownloadEvent>) {
        let request = ehttp::Request::get(&url);
        ehttp::fetch(request, move |result: ehttp::Result<ehttp::Response>| {
            let send = match result {
                Ok(res) if res.ok => MapDownloadEvent::PortalAvatarReady { bytes: res.bytes },
                Ok(res) => MapDownloadEvent::PortalAvatarFailed {
                    reason: format!("HTTP {}", res.status),
                },
                Err(e) => MapDownloadEvent::PortalAvatarFailed {
                    reason: e.to_string(),
                },
            };
            let _ = tx.send(send);
        });
    }

    fn poll_database_events(&mut self) {
        while let Ok(event) = self.tasks.db_rx.try_recv() {
            match event {
                crate::player_progress::DbEvent::MatchResultLoaded {
                    account_id,
                    match_id,
                    cycle_id,
                    request_id,
                    display_name,
                    provider,
                    progress,
                    state,
                    closure_recorded,
                    ranked_result,
                } => {
                    if !self.matches_exit_response(&account_id, &match_id, cycle_id)
                        || self
                            .menu_return
                            .as_ref()
                            .and_then(|context| context.result_request_id)
                            != Some(request_id)
                    {
                        continue;
                    }
                    let context = self.menu_return.as_mut().unwrap();
                    context.result_request_id = None;
                    context.server_state = Some(state);
                    context.exit_recorded |= closure_recorded;
                    if let Some(ranked_result) = ranked_result
                        && context.ranked_result.as_ref() != Some(&ranked_result)
                    {
                        context.ranked_result = Some(ranked_result);
                        context.ranked_result_presented = false;
                    }
                    let preparing = context.preparation_only;
                    let current_match = self
                        .sim
                        .my_lobby_id
                        .is_some_and(|id| match_id.parse() == Ok(id));
                    self.save_menu_return_context();
                    if closure_recorded && !preparing {
                        if current_match
                            && (self.ui.app.phase == crate::ClientPhase::Playing
                                || (self.ui.app.phase == crate::ClientPhase::Splash
                                    && self.ui.app.splash_state.job
                                        == crate::ui::loading_screen::SplashJob::EnterGame))
                        {
                            self.return_from_relay_failure("menu.match_ended");
                        } else if self.ui.app.phase == crate::ClientPhase::MainMenu
                            && self
                                .ui
                                .app
                                .main_menu_state
                                .error_message
                                .as_ref()
                                .is_some_and(|notice| notice.key == "menu.connection_lost")
                        {
                            self.ui.app.main_menu_state.error_message =
                                Some(crate::ui::UiText::new("menu.match_ended"));
                        }
                    }
                    if let Some(progress) = progress {
                        if matches!(
                            state,
                            sow_data::profile::MatchExitState::Confirmed
                                | sow_data::profile::MatchExitState::Rejected
                        ) {
                            if !preparing
                                && current_match
                                && (self.ui.app.phase == crate::ClientPhase::Playing
                                    || (self.ui.app.phase == crate::ClientPhase::Splash
                                        && self.ui.app.splash_state.job
                                            == crate::ui::loading_screen::SplashJob::EnterGame))
                            {
                                self.return_from_relay_failure("menu.match_ended");
                                if let Some(context) = &mut self.menu_return {
                                    context.server_state = Some(state);
                                }
                            }
                            self.profile_last_applied_request =
                                self.profile_last_applied_request.max(request_id);
                            self.apply_cloud_profile(progress, account_id, display_name, provider);
                            #[cfg(target_arch = "wasm32")]
                            {
                                self.boot_db_settled = true;
                            }
                        }
                    }
                    self.schedule_reward_profile_retry();
                }
                crate::player_progress::DbEvent::MatchResultFailed {
                    account_id,
                    match_id,
                    cycle_id,
                    request_id,
                    status,
                } => {
                    if !self.matches_exit_response(&account_id, &match_id, cycle_id)
                        || self
                            .menu_return
                            .as_ref()
                            .and_then(|context| context.result_request_id)
                            != Some(request_id)
                    {
                        continue;
                    }
                    if status == Some(410) {
                        if self.ws_on_relay()
                            && self
                                .sim
                                .my_lobby_id
                                .is_some_and(|id| match_id.parse() == Ok(id))
                        {
                            self.return_from_relay_failure("menu.join_failed");
                        }
                        if let Some(context) = self.menu_return.as_mut() {
                            context.status = "not_applicable".to_string();
                            context.result_request_id = None;
                            context.receipt_ids.clear();
                        }
                        self.pending_reward_receipt_ids.remove(&match_id);
                        crate::anonymous_identity::save_pending_reward_receipt_ids(
                            &account_id,
                            &self.pending_reward_receipt_ids,
                        );
                        self.save_menu_return_context();
                        let menu = &mut self.ui.app.main_menu_state;
                        if menu.error_message.as_ref().is_some_and(|notice| {
                            matches!(notice.key, "menu.connection_lost" | "menu.match_ended")
                        }) {
                            menu.error_message = Some(crate::ui::UiText::new("menu.join_failed"));
                        }
                        continue;
                    }
                    self.menu_return.as_mut().unwrap().result_request_id = None;
                    self.mark_menu_return_error();
                    log::warn!(
                        "[menu-flow] result observation failed match={match_id} cycle={cycle_id} status={status:?}"
                    );
                    self.schedule_reward_profile_retry();
                }
                crate::player_progress::DbEvent::ProfileLoaded {
                    progress,
                    account_id,
                    display_name,
                    provider,
                    request_id,
                } => {
                    if request_id <= self.profile_last_applied_request {
                        log::warn!(
                            "[identity] ignoring stale profile response id={request_id} last_applied={}",
                            self.profile_last_applied_request
                        );
                        continue;
                    }
                    self.profile_request_in_flight = false;
                    if self.profile_refresh_pending && self.display_name_save_request_id.is_none() {
                        self.profile_refresh_pending = false;
                        self.fetch_cloud_progress();
                        continue;
                    }
                    self.identity_profile_retry_at = None;
                    self.identity_profile_retry_delay = web_time::Duration::from_secs(1);
                    self.profile_last_applied_request = request_id;
                    let old_level = self.progress.level;
                    log::info!(
                        "[identity] applying profile request id={request_id} provider={provider} account_len={} name_len={}",
                        account_id.chars().count(),
                        display_name.chars().count()
                    );
                    self.identity_profile_verified = provider == "sow";
                    self.apply_cloud_profile(progress, account_id, display_name, provider);
                    crate::store_portals::identity_profile_load_succeeded();
                    log::info!(
                        "Successfully synced profile from cloud database: level {} ({} XP)",
                        self.progress.level,
                        self.progress.xp
                    );
                    if self.progress.level > old_level {
                        crate::store_portals::happytime();
                    }
                    #[cfg(target_arch = "wasm32")]
                    {
                        self.boot_db_settled = true;
                    }
                    if self.join_waiting_for_identity
                        && self.ui.app.main_menu_state.is_waiting
                        && self.ui.app.main_menu_state.joined_lobby_id.is_none()
                        && self.net.client.is_some()
                    {
                        let join_msg = self.make_join_message(
                            self.ui.app.main_menu_state.pending_join_lobby_id,
                            self.ui.app.main_menu_state.custom_game_is_private,
                            (!self.join_matchmaking && !self.join_public_matchmaking)
                                .then(|| self.ui.app.main_menu_state.custom_game_config.clone()),
                            Some(self.ui.app.main_menu_state.custom_game_password.clone())
                                .filter(|password| !password.is_empty()),
                        );
                        if let Some(join_msg) = join_msg
                            && let Ok(json) = bincode::serialize(&join_msg)
                            && let Some(client) = self.net.client.as_ref()
                        {
                            client.send(json);
                            self.join_waiting_for_identity = false;
                        }
                    }
                    if self.profile_refresh_pending && self.display_name_save_request_id.is_none() {
                        self.profile_refresh_pending = false;
                        self.fetch_cloud_progress();
                    }
                }
                crate::player_progress::DbEvent::DisplayNameSaved {
                    account_id,
                    display_name,
                    request_id,
                } => {
                    if self.display_name_save_request_id != Some(request_id) {
                        log::warn!(
                            "[identity] ignoring stale rename ACK id={request_id} current={:?}",
                            self.display_name_save_request_id
                        );
                        continue;
                    }
                    self.display_name_save_request_id = None;
                    if self.progress_account_id.as_deref() != Some(account_id.as_str()) {
                        log::error!(
                            "[identity] ignoring rename ACK id={request_id}: account changed while request was in flight"
                        );
                        if self.profile_refresh_pending {
                            self.profile_refresh_pending = false;
                            self.fetch_cloud_progress();
                        }
                        continue;
                    }
                    if self.pending_display_name.as_deref() != Some(display_name.as_str()) {
                        if let Some(next_name) = self.pending_display_name.clone() {
                            self.ui.app.main_menu_state.player_name = next_name.clone();
                            self.save_display_name(next_name);
                        }
                        continue;
                    }
                    crate::anonymous_identity::clear_pending_display_name();
                    self.pending_display_name = None;
                    self.ui.app.main_menu_state.player_name = display_name;
                    self.ui.app.main_menu_state.error_message = None;
                    if self.profile_refresh_pending {
                        self.profile_refresh_pending = false;
                        self.fetch_cloud_progress();
                    }
                }
                crate::player_progress::DbEvent::DisplayNameSaveFailed { request_id, status } => {
                    if self.display_name_save_request_id != Some(request_id) {
                        log::warn!(
                            "[identity] ignoring stale rename failure id={request_id} current={:?}",
                            self.display_name_save_request_id
                        );
                        continue;
                    }
                    self.display_name_save_request_id = None;
                    log::warn!(
                        "[identity] rename request id={request_id} failed status={status:?}; keeping pending name"
                    );
                    self.ui.app.main_menu_state.error_message =
                        Some(crate::ui::UiText::new("profile.profile_unavailable"));
                    if self.profile_refresh_pending {
                        self.profile_refresh_pending = false;
                        self.fetch_cloud_progress();
                    }
                }
                crate::player_progress::DbEvent::LoadFailed {
                    request_id,
                    provider,
                    status,
                } => {
                    if request_id <= self.profile_last_applied_request {
                        continue;
                    }
                    self.profile_request_in_flight = false;
                    let identity_unauthorized = provider == "sow" && status == Some(401);
                    if provider == "sow" {
                        self.identity_profile_verified = false;
                    }
                    if identity_unauthorized {
                        crate::store_portals::refresh_identity_session();
                    }
                    if self.profile_refresh_pending
                        && self.display_name_save_request_id.is_none()
                        && !identity_unauthorized
                    {
                        self.profile_refresh_pending = false;
                        self.fetch_cloud_progress();
                        continue;
                    }
                    if !self.pending_reward_receipt_ids.is_empty() || self.waiting_menu_return() {
                        self.mark_menu_return_error();
                        log::warn!(
                            "[rewards] profile refresh id={request_id} failed status={status:?}; keeping retry window"
                        );
                        #[cfg(target_arch = "wasm32")]
                        {
                            self.boot_db_settled = true;
                        }
                        self.schedule_reward_profile_retry();
                        continue;
                    }
                    self.profile_refresh_pending = false;
                    log::warn!(
                        "[identity] profile request id={request_id} provider={provider} failed status={status:?}; keeping local play available"
                    );
                    self.ui.app.main_menu_state.error_message =
                        Some(crate::ui::UiText::new("profile.profile_unavailable"));
                    #[cfg(target_arch = "wasm32")]
                    {
                        self.boot_db_settled = true;
                    }
                    if !identity_unauthorized
                        && status.map_or(true, |code| code == 200 || code == 429 || code >= 500)
                    {
                        self.schedule_identity_profile_retry();
                    }
                }
                crate::player_progress::DbEvent::TutorialCompletionFailed {
                    request_id,
                    status,
                } => {
                    if request_id <= self.profile_last_applied_request {
                        continue;
                    }
                    self.profile_request_in_flight = false;
                    self.mark_menu_return_error();
                    log::warn!(
                        "[tutorial] completion request id={request_id} failed status={status:?}; local completion marker retained"
                    );
                    self.schedule_reward_profile_retry();
                    if self.profile_refresh_pending {
                        self.profile_refresh_pending = false;
                        self.fetch_cloud_progress();
                    }
                }
                crate::player_progress::DbEvent::ProfileViewLoaded { account_id, view } => {
                    if self.ui.app.main_menu_state.profile.account_id.as_deref()
                        != Some(account_id.as_str())
                    {
                        continue;
                    }
                    self.ui.app.main_menu_state.profile.loading = false;
                    self.ui.app.main_menu_state.profile.error = None;
                    self.ui.app.main_menu_state.profile.history = view.recent_matches.clone();
                    self.ui.app.main_menu_state.profile.history_cursor = view.recent_matches.len();
                    self.ui.app.main_menu_state.profile.history_has_next =
                        view.matches_played > view.recent_matches.len() as u32;
                    self.ui.app.main_menu_state.profile.view = Some(view);
                }
                crate::player_progress::DbEvent::ProfileLoadFailed { account_id, status } => {
                    if self.ui.app.main_menu_state.profile.account_id.as_deref()
                        != Some(account_id.as_str())
                    {
                        continue;
                    }
                    self.ui.app.main_menu_state.profile.loading = false;
                    log::error!(
                        "[profile] profile unavailable account={account_id} status={status:?}"
                    );
                    self.ui.app.main_menu_state.profile.error =
                        Some(crate::ui::UiText::new("profile.profile_unavailable"));
                }
                crate::player_progress::DbEvent::ProfileHistoryLoaded {
                    account_id,
                    items,
                    next_cursor,
                } => {
                    if self.ui.app.main_menu_state.profile.account_id.as_deref()
                        != Some(account_id.as_str())
                    {
                        continue;
                    }
                    self.ui.app.main_menu_state.profile.loading = false;
                    self.ui.app.main_menu_state.profile.error = None;
                    self.ui.app.main_menu_state.profile.history.extend(items);
                    self.ui.app.main_menu_state.profile.history_cursor =
                        next_cursor.unwrap_or(self.ui.app.main_menu_state.profile.history_cursor);
                    self.ui.app.main_menu_state.profile.history_has_next = next_cursor.is_some();
                }
                crate::player_progress::DbEvent::ProfileSearchLoaded { query, items } => {
                    self.ui.app.main_menu_state.profile.loading = false;
                    self.ui.app.main_menu_state.profile.error = None;
                    self.ui.app.main_menu_state.profile.search_query = query;
                    self.ui.app.main_menu_state.profile.search_results = items;
                }
                crate::player_progress::DbEvent::MatchDetailLoaded {
                    match_id: _,
                    detail,
                } => {
                    self.ui.app.main_menu_state.profile.loading = false;
                    self.ui.app.main_menu_state.profile.error = None;
                    self.ui.app.main_menu_state.profile.match_detail = Some(detail);
                }
                crate::player_progress::DbEvent::ProfileOperationFailed {
                    account_id,
                    operation,
                } => {
                    if let Some(account_id) = account_id.as_deref()
                        && self.ui.app.main_menu_state.profile.account_id.as_deref()
                            != Some(account_id)
                    {
                        continue;
                    }
                    self.ui.app.main_menu_state.profile.loading = false;
                    self.ui.app.main_menu_state.profile.error =
                        Some(crate::ui::UiText::profile_operation(&operation));
                    log::error!("[profile] {operation} failed");
                }
                crate::player_progress::DbEvent::RewardReceiptsAcked {
                    account_id,
                    receipt_ids,
                } => {
                    if self.progress_account_id.as_deref() != Some(account_id.as_str()) {
                        continue;
                    }
                    let presented_at = web_time::SystemTime::now()
                        .duration_since(web_time::SystemTime::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs();
                    for receipt_id in receipt_ids {
                        if let Some(receipt) = self.progress.reward_receipts.get_mut(&receipt_id) {
                            receipt.presented_at = Some(presented_at);
                            receipt.status = sow_data::profile::RewardSettlementStatus::Presented;
                        }
                    }
                    self.save_local_progress();
                }
                crate::player_progress::DbEvent::StoreProfileLoaded {
                    account_id,
                    mut progress,
                    operation,
                    request_id,
                    mission_claim,
                } => {
                    if let Some(request_id) = request_id {
                        if self
                            .profile_action_in_flight
                            .as_ref()
                            .map(|action| action.request_id)
                            != Some(request_id)
                        {
                            continue;
                        }
                        self.profile_action_in_flight = None;
                    }
                    if self.progress_account_id.as_deref() != Some(account_id.as_str()) {
                        log::error!(
                            "[store] ignoring {operation} response for a different account"
                        );
                        if let Some(claim) = mission_claim {
                            self.record_mission_claim_result(
                                &claim.mission_id,
                                claim.doubled_by_ad,
                                false,
                            );
                        }
                        self.ui.app.main_menu_state.store_busy = false;
                        continue;
                    }
                    if operation == "menu guide progress" {
                        self.progress.merge_menu_guides(progress.menu_guides);
                        self.progress.menu_tips_disabled = progress.menu_tips_disabled;
                        self.menu_guide_save_pending = false;
                        self.save_local_progress();
                        continue;
                    }
                    if operation == "council preference" {
                        self.council_mask_request_in_flight = false;
                        if self.progress.council_mask == progress.council_mask {
                            self.progress.council_mask_pending = false;
                            self.profile_action_retry_at = None;
                        } else {
                            self.progress.council_mask_pending =
                                self.progress.council_mask.is_some();
                            self.profile_action_retry_at =
                                Some(web_time::Instant::now() + web_time::Duration::from_secs(2));
                        }
                        self.save_local_progress();
                        log::info!("[profile] Council preference acknowledged by server");
                        continue;
                    }
                    let campaign_episode = operation
                        .strip_prefix("campaign completion:")
                        .map(str::to_string);
                    let finish_campaign_exit = campaign_episode.as_deref().is_some_and(|episode| {
                        self.pending_campaign_exit.as_deref() == Some(episode)
                    });
                    let saved_guides = std::mem::take(&mut self.progress.menu_guides);
                    progress.merge_menu_guides(saved_guides);
                    let local_episodes = self.progress.completed_episodes.clone();
                    let local_pending_episodes = self.progress.pending_campaign_completions.clone();
                    let local_selection = (
                        self.progress.preferred_leader,
                        self.progress.prefer_random_leader,
                        self.progress.leader_selection_pending,
                    );
                    let server_episodes = progress.completed_episodes.clone();
                    progress.completed_episodes.extend(local_episodes);
                    progress
                        .pending_campaign_completions
                        .extend(local_pending_episodes);
                    progress.pending_campaign_completions.extend(
                        progress
                            .completed_episodes
                            .iter()
                            .filter(|episode| !server_episodes.contains(*episode))
                            .cloned(),
                    );
                    progress
                        .pending_campaign_completions
                        .retain(|episode| !server_episodes.contains(episode));
                    if let Some(episode) = campaign_episode.as_deref() {
                        progress.completed_episodes.insert(episode.to_string());
                        progress.pending_campaign_completions.remove(episode);
                    }
                    // An unrelated store response can arrive after a tutorial win,
                    // before the pending completion posts its starter to the server.
                    if progress
                        .pending_campaign_completions
                        .contains(sow_data::campaign::INTRO_EPISODE_ID)
                        && let Some(starter) = self.progress.intro_draft_leader.as_deref()
                    {
                        progress.intro_draft_leader = Some(starter.to_owned());
                        progress.owned_leaders.insert(starter.to_owned());
                        progress.preferred_leader = sow_data::commerce::leader_from_id(starter);
                        progress.prefer_random_leader = false;
                        progress.intro_completed = Some(true);
                    }
                    if operation == "leader selection" {
                        progress.leader_selection_pending = false;
                    } else if local_selection.2 {
                        progress.preferred_leader = local_selection.0;
                        progress.prefer_random_leader = local_selection.1;
                        progress.leader_selection_pending = true;
                    }
                    self.progress = progress;
                    self.save_local_progress();
                    self.ui.app.main_menu_state.store_busy = false;
                    self.ui.app.main_menu_state.error_message = None;
                    self.profile_action_retry_at = None;
                    if let Some(claim) = mission_claim {
                        let success = self
                            .progress
                            .missions_progress
                            .get(&claim.mission_id)
                            .is_some_and(|record| record.claimed);
                        self.record_mission_claim_result(
                            &claim.mission_id,
                            claim.doubled_by_ad,
                            success,
                        );
                        if !success {
                            self.ui.app.main_menu_state.error_message =
                                Some(crate::ui::UiText::new("store.action_unavailable"));
                        }
                    }
                    log::info!("[store] {operation} acknowledged by server");
                    if finish_campaign_exit {
                        self.begin_exit_to_main_menu();
                    }
                }
                crate::player_progress::DbEvent::StoreActionFailed {
                    account_id,
                    operation,
                    status,
                    request_id,
                    mission_claim,
                } => {
                    if let Some(request_id) = request_id {
                        if self
                            .profile_action_in_flight
                            .as_ref()
                            .map(|action| action.request_id)
                            != Some(request_id)
                        {
                            continue;
                        }
                        self.profile_action_in_flight = None;
                    }
                    if self.progress_account_id.as_deref() != Some(account_id.as_str()) {
                        if let Some(claim) = mission_claim {
                            self.record_mission_claim_result(
                                &claim.mission_id,
                                claim.doubled_by_ad,
                                false,
                            );
                        }
                        self.ui.app.main_menu_state.store_busy = false;
                        continue;
                    }
                    if operation == "menu guide progress" {
                        self.menu_guide_save_pending = false;
                        if status == Some(400) {
                            log::warn!(
                                "[menu-guide] progress save rejected status=400; not retrying"
                            );
                        } else {
                            log::warn!(
                                "[menu-guide] progress save failed status={status:?}; retry remains pending"
                            );
                        }
                        continue;
                    }
                    if operation == "council preference" {
                        self.council_mask_request_in_flight = false;
                        self.profile_action_retry_at =
                            Some(web_time::Instant::now() + web_time::Duration::from_secs(2));
                        log::warn!(
                            "[profile] Council preference save failed status={status:?}; local preference retained for retry"
                        );
                        continue;
                    }
                    if operation == "leader selection" && status == Some(400) {
                        // The server rejected the request itself; resending the same body cannot succeed.
                        self.progress.leader_selection_pending = false;
                        self.profile_action_retry_at = None;
                        self.ui.app.main_menu_state.store_busy = false;
                        self.ui.app.main_menu_state.error_message =
                            Some(crate::ui::UiText::new("store.action_unavailable"));
                        log::error!("[profile] leader selection rejected status=400; not retrying");
                        continue;
                    }
                    if operation == "claim mission" && status == Some(409) {
                        // A conflict may mean already claimed or still ineligible; sync the authoritative profile.
                        self.ui.app.main_menu_state.store_busy = false;
                        self.ui.app.main_menu_state.error_message = None;
                        self.profile_action_retry_at = None;
                        if let Some(claim) = mission_claim {
                            self.record_mission_claim_result(
                                &claim.mission_id,
                                claim.doubled_by_ad,
                                false,
                            );
                        }
                        log::info!(
                            "[missions] claim mission returned 409; syncing authoritative progress"
                        );
                        self.fetch_cloud_progress();
                        continue;
                    }
                    if operation == "claim achievement" && status == Some(409) {
                        // The server already recorded this achievement's extra as claimed.
                        // Sync the authoritative profile so the codex shows "Claimed".
                        self.ui.app.main_menu_state.store_busy = false;
                        self.ui.app.main_menu_state.error_message = None;
                        self.profile_action_retry_at = None;
                        log::info!(
                            "[achievements] claim achievement returned 409 conflict (already claimed); syncing cloud progress"
                        );
                        self.fetch_cloud_progress();
                        continue;
                    }
                    if let Some(claim) = mission_claim {
                        let now = web_time::Instant::now();
                        if self.retry_mission_claim_if_safe(claim.clone(), now, status) {
                            continue;
                        }
                        self.record_mission_claim_result(
                            &claim.mission_id,
                            claim.doubled_by_ad,
                            false,
                        );
                    }
                    if operation == "leader selection"
                        || operation.starts_with("campaign completion:")
                    {
                        self.profile_action_retry_at = Some(
                            web_time::Instant::now()
                                + web_time::Duration::from_secs(if status == Some(409) {
                                    30
                                } else {
                                    2
                                }),
                        );
                        log::warn!(
                            "[profile] {operation} failed status={status:?}; saved request will retry"
                        );
                    }
                    self.ui.app.main_menu_state.store_busy = false;
                    self.ui.app.main_menu_state.error_message =
                        Some(crate::ui::UiText::new("store.action_unavailable"));
                    log::error!("[store] {operation} failed status={status:?}");
                }
            }
        }
    }
}
