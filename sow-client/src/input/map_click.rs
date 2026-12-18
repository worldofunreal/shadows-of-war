use crate::app::{MapContextMenu, MapContextMenuView, SowApp};
use crate::ui::hud::state::TransferMode;
use serde::Deserialize;
use sow_core::diplomacy::AllianceActionState;

pub(crate) const TOUCH_HOLD_MS: u128 = 225;
pub(crate) const LAND_BORDER_NEIGHBORS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, -1),
    (0, 1),
    (1, -1),
    (-1, -1),
    (1, 1),
    (-1, 1),
];
const MAP_CLICK_MAX_DISTANCE_SQ: f64 = 400.0;
const WARSHIP_TAP_RADIUS_CSS: f32 = 24.0;
/// Phone taps on water reach boats this far (CSS px): boats are small.
const WARSHIP_WATER_TAP_RADIUS_CSS: f32 = 36.0;
/// Drag and tap snap the preview to a legal foundation within this many tiles.
const PLACEMENT_SNAP_RADIUS: i32 = 6;
/// Arrow keys look this far ahead for the next legal foundation.
const PLACEMENT_NUDGE_REACH: i32 = 8;

enum FleetRouteCheck {
    Access,
    Path,
}

pub(crate) fn attack_troops_meet_minimum(troops: f64, minimum: f64) -> bool {
    troops.is_finite() && minimum.is_finite() && troops >= minimum
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MapMenuAction {
    Emote,
    Spawn,
    Attack,
    Fleet,
    Airdrop,
    Send,
    Request,
    RequestAllies,
    Alliance,
    BuildCity,
    BuildTower,
    BuildTradingPost,
    BuildPort,
    BuildMilitaryCamp,
    BuildFarm,
    BuildFactory,
    BuildSam,
    BuildMissileSilo,
    UpgradeStructure,
    UpgradeStructureMax,
    Nuke,
}

impl MapMenuAction {
    const fn building_kind(self) -> Option<sow_core::game::BuildingKind> {
        use sow_core::game::BuildingKind;
        match self {
            Self::BuildCity => Some(BuildingKind::City),
            Self::BuildTower => Some(BuildingKind::Tower),
            Self::BuildTradingPost => Some(BuildingKind::TradingPost),
            Self::BuildPort => Some(BuildingKind::Port),
            Self::BuildMilitaryCamp => Some(BuildingKind::MilitaryCamp),
            Self::BuildFarm => Some(BuildingKind::Farm),
            Self::BuildFactory => Some(BuildingKind::Factory),
            Self::BuildSam => Some(BuildingKind::SAM),
            Self::BuildMissileSilo => Some(BuildingKind::MissileSilo),
            _ => None,
        }
    }

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Emote => "emote",
            Self::Spawn => "spawn",
            Self::Attack => "attack",
            Self::Fleet => "fleet",
            Self::Airdrop => "airdrop",
            Self::Send => "send",
            Self::Request => "request",
            Self::RequestAllies => "request_allies",
            Self::Alliance => "alliance",
            Self::BuildCity => "build_city",
            Self::BuildTower => "build_tower",
            Self::BuildTradingPost => "build_trading_post",
            Self::BuildPort => "build_port",
            Self::BuildMilitaryCamp => "build_military_camp",
            Self::BuildFarm => "build_farm",
            Self::BuildFactory => "build_factory",
            Self::BuildSam => "build_sam",
            Self::BuildMissileSilo => "build_missile_silo",
            Self::UpgradeStructure => "upgrade_structure",
            Self::UpgradeStructureMax => "upgrade_structure_max",
            Self::Nuke => "nuke",
        }
    }
    const fn from_building_kind(kind: sow_core::game::BuildingKind) -> Option<Self> {
        use sow_core::game::BuildingKind;
        match kind {
            BuildingKind::City => Some(Self::BuildCity),
            BuildingKind::Tower => Some(Self::BuildTower),
            BuildingKind::TradingPost => Some(Self::BuildTradingPost),
            BuildingKind::Port => Some(Self::BuildPort),
            BuildingKind::MilitaryCamp => Some(Self::BuildMilitaryCamp),
            BuildingKind::Farm => Some(Self::BuildFarm),
            BuildingKind::Factory => Some(Self::BuildFactory),
            BuildingKind::SAM => Some(Self::BuildSam),
            BuildingKind::MissileSilo => Some(Self::BuildMissileSilo),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MapMenuItem {
    pub action: MapMenuAction,
    pub cost: Option<f64>,
    pub level: Option<u8>,
    pub disabled: bool,
    pub reason_key: Option<&'static str>,
    pub reason_level: Option<u8>,
    pub reason_seconds: Option<u32>,
    pub reason_troops: Option<u64>,
}

fn fleet_error_reason_key(error: sow_core::warp_fleet::FleetLaunchError) -> &'static str {
    use sow_core::warp_fleet::FleetLaunchError as Error;
    match error {
        Error::InvalidTile | Error::TargetPlayerNotFound { .. } => "hud.fleet_invalid_target",
        Error::SelfTarget => "hud.fleet_own_target",
        Error::NoWaterAccess | Error::NoLaunchShore { .. } => "hud.fleet_no_water_access",
        Error::NoLandingShore => "hud.fleet_no_landing_shore",
        Error::NoWaterPath => "hud.fleet_no_water_path",
    }
}

pub(crate) fn is_quick_tap(elapsed_ms: u128, distance_sq: f64) -> bool {
    elapsed_ms < TOUCH_HOLD_MS && distance_sq <= MAP_CLICK_MAX_DISTANCE_SQ
}

#[derive(Clone, Copy)]
struct MapTarget {
    owner: u16,
    is_land: bool,
    my_id: u16,
    is_allied: bool,
    is_teammate: bool,
    is_betrayer: bool,
    me_can_retaliate: bool,
    team_betrayal_enabled: bool,
    alliance_state: Option<AllianceActionState>,
}

impl MapTarget {
    fn alliance_intent(self) -> Option<sow_core::protocol::GameplayIntent> {
        use sow_core::protocol::GameplayIntent;

        match self.alliance_state? {
            AllianceActionState::Request | AllianceActionState::Renew => {
                Some(GameplayIntent::ProposeAlliance {
                    target_player: self.owner,
                })
            }
            AllianceActionState::Accept => Some(GameplayIntent::AcceptAlliance {
                target_player: self.owner,
            }),
            AllianceActionState::Pending
            | AllianceActionState::Active
            | AllianceActionState::Cooldown => None,
        }
    }

    fn is_friendly(self) -> bool {
        self.is_allied || self.is_teammate
    }

    fn is_player(self) -> bool {
        self.owner != 0 && self.owner != self.my_id
    }

    fn is_enemy(self) -> bool {
        self.is_player() && !self.is_friendly()
    }

    fn is_attackable(self) -> bool {
        self.owner == 0 || self.is_enemy()
    }

    fn can_betray_teammate(self) -> bool {
        self.is_teammate && self.team_betrayal_enabled
    }

    fn team_betrayal_open(self) -> bool {
        sow_core::diplomacy::same_team_betrayal_allows_combat(
            self.team_betrayal_enabled,
            self.is_teammate,
            self.me_can_retaliate,
            self.is_betrayer,
        )
    }

    fn needs_betrayal_confirmation(self) -> bool {
        self.is_allied || (self.can_betray_teammate() && !self.team_betrayal_open())
    }

    fn menu_actions(
        self,
        spawning: bool,
        can_attack: bool,
        can_fleet: bool,
        can_betray_fleet: bool,
    ) -> Vec<MapMenuAction> {
        if spawning {
            return self
                .is_land
                .then_some(MapMenuAction::Spawn)
                .into_iter()
                .collect();
        }
        if self.owner == self.my_id && self.is_land {
            return vec![MapMenuAction::BuildCity];
        }
        if self.owner == 0 {
            let mut actions = Vec::new();
            if self.is_land && can_attack {
                actions.push(MapMenuAction::Attack);
            }
            if can_fleet {
                actions.push(MapMenuAction::Fleet);
            }
            return actions;
        }
        if !self.is_player() {
            return Vec::new();
        }

        let mut actions = Vec::new();
        if self.is_friendly() {
            actions.push(MapMenuAction::Send);
            actions.push(MapMenuAction::Request);
            if (self.can_betray_teammate() || (self.is_allied && !self.is_teammate))
                && self.is_land
                && can_attack
            {
                actions.push(MapMenuAction::Attack);
            }
            if can_betray_fleet || (!self.is_teammate && can_fleet) {
                actions.push(MapMenuAction::Fleet);
            }
        } else {
            if self.is_land && can_attack {
                actions.push(MapMenuAction::Attack);
            }
            actions.push(MapMenuAction::Fleet);
        }
        if self.alliance_state.is_some() {
            actions.push(MapMenuAction::Alliance);
        }
        actions
    }
}

impl SowApp {
    pub(crate) fn campaign_building_max_level(&self, kind: sow_core::game::BuildingKind) -> u8 {
        self.sim
            .engine
            .as_ref()
            .and_then(|engine| engine.campaign_unlocks.as_ref())
            .map_or(kind.max_level(), |unlocks| unlocks.building_level(kind))
    }

    pub(crate) fn campaign_action_unlocked(
        &self,
        action: sow_core::campaign::CampaignAction,
    ) -> bool {
        self.sim
            .engine
            .as_ref()
            .is_none_or(|engine| engine.campaign_allows_action(action))
    }

    pub(crate) fn map_menu_alliance_state(&self, tile_idx: u32) -> Option<AllianceActionState> {
        self.map_target(tile_idx)?.alliance_state
    }

    /// Who owns the tile, from the local player's point of view; the HUD
    /// uses it to name and color the menu's center.
    pub(crate) fn map_menu_relation(&self, tile_idx: u32) -> Option<&'static str> {
        let target = self.map_target(tile_idx)?;
        Some(if target.owner == 0 {
            if target.is_land { "neutral" } else { "water" }
        } else if target.owner == target.my_id {
            "own"
        } else if target.is_teammate {
            "teammate"
        } else if target.is_allied {
            "ally"
        } else {
            "enemy"
        })
    }

    pub(crate) fn try_attack_at(&mut self, x: f64, y: f64) -> bool {
        if self.try_tutorial_marker_attack(x, y) {
            return true;
        }
        if self.ui.tutorial_camera_only
            || self.ui.observing
            || self.ui.app.phase != crate::ClientPhase::Playing
            || self.ui.app.hud_state.building_placement.is_some()
            || self.ui.app.hud_state.selected_nuke_kind.is_some()
        {
            return false;
        }
        if !self
            .sim
            .current_snapshot
            .as_ref()
            .is_some_and(|snapshot| matches!(snapshot.phase, sow_core::game::GamePhase::Playing))
        {
            return false;
        }
        let Some((col, row)) = self.mouse_to_tile(x, y) else {
            return false;
        };
        let mut tile_idx = (row * self.sim.map_w as i32 + col) as u32;
        if let Some(target) = self.map_target(tile_idx)
            && target.owner == target.my_id
            && let Some(fallback_tile) = self.tutorial_expand_fallback_tile(x, y, tile_idx)
        {
            tile_idx = fallback_tile;
        }
        let Some(target) = self.map_target(tile_idx) else {
            return false;
        };
        if !target.is_land || target.owner == target.my_id || target.is_friendly() {
            return false;
        }
        // Out-of-range targets are handled on pointer release, where the full
        // click path can try a fleet without dispatching the same click twice.
        if !self.can_attack(tile_idx, target.owner) {
            return false;
        }
        self.attack_from_tile(tile_idx)
    }

    pub(crate) fn handle_map_click(&mut self, x: f64, y: f64) {
        if self.ui.tutorial_camera_only {
            return;
        }
        if self.try_tutorial_marker_attack(x, y) {
            return;
        }
        if self.ui.observing {
            self.clear_placement();
            return;
        }
        let Some((col, row)) = self.mouse_to_tile(x, y) else {
            return;
        };
        let is_spawning = self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
            matches!(snapshot.phase, sow_core::game::GamePhase::Spawning { .. })
        });

        if is_spawning {
            self.spawn_at(col, row);
            return;
        }

        let tile_idx = (row * self.sim.map_w as i32 + col) as u32;
        if self.ui.app.hud_state.warship_move_targeting
            && !self.ui.app.hud_state.selected_warship_ids.is_empty()
        {
            if self.move_selected_warships_to_tile(tile_idx) {
                return;
            }
            self.ui.app.hud_state.warship_move_targeting = false;
            return;
        }
        if let Some(kind) = self.ui.app.hud_state.selected_nuke_kind {
            self.launch_nuke_at(kind, tile_idx);
            return;
        }
        if self.ui.app.hud_state.building_placement.is_some() {
            self.move_building_preview(col, row);
            return;
        }

        if self
            .sim
            .current_snapshot
            .as_ref()
            .is_some_and(|snapshot| matches!(snapshot.phase, sow_core::game::GamePhase::Playing))
        {
            if self.select_owned_warship(tile_idx, x, y) {
                return;
            }
            if self.select_owned_building(x, y) {
                return;
            }
        }
        self.primary_target(tile_idx, x, y);
    }

    fn try_tutorial_marker_attack(&mut self, x: f64, y: f64) -> bool {
        if self.ui.tutorial_camera_only
            || self.ui.observing
            || self.ui.app.phase != crate::ClientPhase::Playing
            || self.ui.app.hud_state.building_placement.is_some()
            || self.ui.app.hud_state.selected_nuke_kind.is_some()
            || self.ui.tutorial_marker_action != Some(crate::app::TutorialMarkerAction::Attack)
            || !self.ui.tutorial_active
            || !self.net.is_offline
            || !self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                matches!(snapshot.phase, sow_core::game::GamePhase::Playing)
            })
        {
            return false;
        }
        let Some(target_owner) = self.ui.tutorial_marker_player_id else {
            return false;
        };
        if !self
            .ui
            .nameplates
            .tutorial_target_contains(target_owner, x, y)
        {
            return false;
        }
        let Some(tile_idx) = self.sim.tutorial_observation.guide_target_attack else {
            return false;
        };
        if !self
            .map_target(tile_idx)
            .is_some_and(|target| target.owner == target_owner)
        {
            return false;
        }
        self.attack_from_tile(tile_idx)
    }

    fn select_owned_warship(&mut self, tile_idx: u32, x: f64, y: f64) -> bool {
        // Phone water taps reach further (small boats). Land and desktop taps keep the default.
        let radius_css =
            if self.is_water_map_target(tile_idx) && crate::web_canvas::has_mobile_pointer() {
                WARSHIP_WATER_TAP_RADIUS_CSS
            } else {
                WARSHIP_TAP_RADIUS_CSS
            };
        let Some(fleet_id) = self.sim.current_snapshot.as_ref().and_then(|snapshot| {
            crate::render::world::overlays::warship_at_pointer(
                snapshot,
                &self.sim,
                &self.input,
                x,
                y,
                radius_css,
            )
        }) else {
            return false;
        };
        if self.input.shift_pressed {
            self.close_map_context_menu();
            self.ui.app.hud_state.warship_move_targeting = false;
            let ids = &mut self.ui.app.hud_state.selected_warship_ids;
            if let Some(pos) = ids.iter().position(|id| *id == fleet_id) {
                ids.remove(pos);
            } else {
                ids.push(fleet_id);
            }
            self.ui.app.hud_state.warship_selected_at = web_time::Instant::now();
        } else {
            self.select_warship_alone(fleet_id);
        }
        true
    }

    /// Selects one owned warship. A map tap and the warship LOCATE button both use this.
    pub(crate) fn select_warship_alone(&mut self, fleet_id: u64) {
        self.close_map_context_menu();
        self.ui.app.hud_state.warship_move_targeting = false;
        self.ui.app.hud_state.selected_warship_ids = vec![fleet_id];
        self.ui.app.hud_state.warship_selected_at = web_time::Instant::now();
    }

    pub(crate) fn move_selected_warships_to_tile(&mut self, tile_idx: u32) -> bool {
        let unit_ids = self.live_selected_warship_ids();
        if unit_ids.is_empty() {
            self.ui.app.hud_state.warship_move_targeting = false;
            return false;
        }
        let Some(target) = self.map_target(tile_idx) else {
            return false;
        };
        if target.is_land {
            self.add_map_feedback(crate::ui::UiText::new("hud.fleet_invalid_target"));
            return false;
        }
        self.ui.app.hud_state.warship_move_targeting = false;
        if !self.ui.app.settings_state.reduced_motion
            && let Some(snapshot) = self.sim.current_snapshot.as_ref()
        {
            // Acknowledge the order on each ship with the same pulse a launch gets.
            let now = web_time::Instant::now();
            let map_w = self.sim.map_w.max(1);
            for fleet in snapshot.fleets.iter().filter(|f| unit_ids.contains(&f.id)) {
                let (x, y) = crate::render::world::movers::tile_to_world(fleet.current_tile, map_w);
                self.ui
                    .mover_scene
                    .warship_launch_pulse([x, y], fleet.owner_id, now);
            }
        }
        self.send_intent(sow_core::protocol::GameplayIntent::MoveWarships {
            unit_ids: unit_ids.clone(),
            target_tile: tile_idx,
        });
        if self.sim.config.tutorial {
            let observation = &mut self.sim.tutorial_observation;
            observation.warship_move_orders = observation.warship_move_orders.saturating_add(1);
            observation.warship_move_last = Some((unit_ids, tile_idx, web_time::Instant::now()));
            observation.warship_move_streak = observation.warship_move_streak.saturating_add(1);
        }
        true
    }

    pub(crate) fn patrol_selected_warships(&mut self) {
        let unit_ids = self.live_selected_warship_ids();
        self.ui.app.hud_state.warship_move_targeting = false;
        if unit_ids.is_empty() {
            return;
        }
        self.send_intent(sow_core::protocol::GameplayIntent::PatrolWarships { unit_ids });
        if self.sim.config.tutorial {
            self.sim.tutorial_observation.warship_patrol_orders = self
                .sim
                .tutorial_observation
                .warship_patrol_orders
                .saturating_add(1);
        }
        // Patrol is a standing order with nothing left to aim, so the fleet panel closes.
        self.clear_warship_selection();
    }

    pub(crate) fn toggle_warship_move_targeting(&mut self) {
        if self.live_selected_warship_ids().is_empty() {
            self.ui.app.hud_state.warship_move_targeting = false;
            return;
        }
        self.close_map_context_menu();
        self.ui.app.hud_state.warship_move_targeting =
            !self.ui.app.hud_state.warship_move_targeting;
    }

    pub(crate) fn clear_warship_selection(&mut self) {
        self.ui.app.hud_state.selected_warship_ids.clear();
        self.ui.app.hud_state.warship_move_targeting = false;
    }

    fn live_selected_warship_ids(&mut self) -> Vec<u64> {
        let my_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        let Some(snapshot) = self.sim.current_snapshot.as_ref() else {
            return Vec::new();
        };
        self.ui.app.hud_state.selected_warship_ids.retain(|id| {
            snapshot.fleets.iter().any(|f| {
                f.id == *id
                    && f.owner_id == my_id
                    && f.unit_type == sow_core::game::UnitType::Warship
                    && f.troops > 0.0
            })
        });
        self.ui.app.hud_state.selected_warship_ids.clone()
    }

    fn select_owned_building(&mut self, x: f64, y: f64) -> bool {
        let Some(tile_idx) = self.sim.current_snapshot.as_ref().and_then(|snapshot| {
            crate::render::world::building_at_pointer(
                snapshot,
                &self.sim,
                &mut self.ui,
                &self.input,
                x,
                y,
            )
        }) else {
            return false;
        };
        let Some(target) = self.map_target(tile_idx) else {
            return false;
        };
        if target.my_id == 0 || !target.is_land || target.owner != target.my_id {
            return false;
        }
        // Buildings under construction open the same panel with the seconds left.
        self.set_map_context_menu(x, y, tile_idx, MapContextMenuView::BuildingDetails);
        true
    }

    pub(crate) fn open_map_context_menu(&mut self, x: f64, y: f64) {
        if self.ui.tutorial_camera_only {
            return;
        }
        if self.ui.app.phase != crate::ClientPhase::Playing {
            return;
        }
        let Some((col, row)) = self.mouse_to_tile(x, y) else {
            self.close_map_context_menu();
            return;
        };
        let tile_idx = (row * self.sim.map_w as i32 + col) as u32;
        if self.map_menu_actions(tile_idx).is_empty() {
            self.show_map_menu_unavailable(tile_idx);
        }
        self.set_map_context_menu(x, y, tile_idx, MapContextMenuView::Radial);
    }

    fn set_map_context_menu(&mut self, x: f64, y: f64, tile_idx: u32, view: MapContextMenuView) {
        let already_selected = self.input.map_context_menu.is_some_and(|prev| {
            prev.view == MapContextMenuView::BuildingDetails && prev.tile_idx == tile_idx
        });
        let session = self.input.map_context_menu_session.wrapping_add(1);
        self.input.map_context_menu_session = session;
        let building = (view == MapContextMenuView::BuildingDetails)
            .then(|| {
                let my_id = self
                    .sim
                    .my_player_id
                    .unwrap_or(self.ui.app.hud_state.my_player_id);
                let buildings = &self.sim.current_snapshot.as_ref()?.buildings;
                buildings
                    .iter()
                    .find(|building| {
                        building.tile_idx == tile_idx
                            && building.owner_id == my_id
                            && building.kind == sow_core::game::BuildingKind::City
                    })
                    .or_else(|| {
                        buildings.iter().find(|building| {
                            building.tile_idx == tile_idx && building.owner_id == my_id
                        })
                    })
                    .map(|building| {
                        (
                            building.id,
                            building.kind,
                            building.active_level(),
                            building.under_construction,
                        )
                    })
            })
            .flatten();
        if view == MapContextMenuView::BuildingDetails
            && let Some((id, kind, _, _)) = building
        {
            if kind == sow_core::game::BuildingKind::City {
                self.input.last_selected_city_id = Some(id);
            }
            if !already_selected && self.sim.map_w > 0 {
                let wx = (tile_idx % self.sim.map_w) as f32 + 0.5;
                let wy = (tile_idx / self.sim.map_w) as f32 + 0.5;
                self.sfx.play_building_select(
                    web_time::Instant::now(),
                    crate::building_sound_kind(kind),
                    self.spatial_sound_params(wx, wy),
                );
            }
        }
        self.input.map_context_menu = Some(MapContextMenu {
            x: x as f32,
            y: y as f32,
            tile_idx,
            session,
            view,
            building_kind: building.map(|building| building.1),
            building_level: building.map_or(0, |building| building.2),
            building_under_construction: building.is_some_and(|building| building.3),
            opened_at: web_time::Instant::now(),
        });
    }

    /// Camera gestures and the press that may start one call this, never
    /// `close_map_context_menu`: world-anchored UI follows the camera, and only UI pinned
    /// to screen coordinates closes. A tap on the map dismisses on release instead.
    #[track_caller]
    pub(crate) fn close_screen_anchored_ui(&mut self) {
        if self
            .input
            .map_context_menu
            .is_some_and(|menu| !menu.view.follows_camera())
        {
            self.close_map_context_menu();
        }
    }

    #[track_caller]
    pub(crate) fn close_map_context_menu(&mut self) {
        if let Some(menu) = self.input.map_context_menu {
            log::info!(
                "[MAP MENU TRACE] closed session={} view={:?} at {}",
                menu.session,
                menu.view,
                std::panic::Location::caller()
            );
        }
        self.input.map_context_menu = None;
    }

    fn fleet_route_check(
        &mut self,
        tile_idx: u32,
        target_owner: u16,
        check: FleetRouteCheck,
    ) -> Result<(), sow_core::warp_fleet::FleetLaunchError> {
        let player_id = self.sim.my_player_id.unwrap_or(0);
        let Some(engine) = self.sim.engine.as_mut() else {
            return Err(sow_core::warp_fleet::FleetLaunchError::NoWaterAccess);
        };
        let border_tiles = engine
            .state
            .player(player_id)
            .map(|player| &player.border_tiles)
            .ok_or(sow_core::warp_fleet::FleetLaunchError::NoWaterAccess)?;
        let target_border = if target_owner == 0 {
            None
        } else {
            Some(
                engine
                    .state
                    .player(target_owner)
                    .map(|player| &player.border_tiles)
                    .ok_or(
                        sow_core::warp_fleet::FleetLaunchError::TargetPlayerNotFound {
                            target_owner,
                        },
                    )?,
            )
        };
        match check {
            FleetRouteCheck::Access => sow_core::warp_fleet::resolve_fleet_endpoints(
                &engine.state.map,
                &engine.water,
                player_id,
                (target_owner, tile_idx),
                border_tiles,
                target_border,
            )
            .map(|_| ()),
            FleetRouteCheck::Path => sow_core::warp_fleet::resolve_fleet_route(
                &engine.state.map,
                &engine.water,
                &mut engine.path_scratch,
                player_id,
                (target_owner, tile_idx),
                border_tiles,
                target_border,
            )
            .map(|_| ()),
        }
    }

    fn show_fleet_unavailable(&mut self, error: sow_core::warp_fleet::FleetLaunchError) {
        use sow_core::warp_fleet::FleetLaunchError as Error;
        let text = match error {
            Error::InvalidTile | Error::TargetPlayerNotFound { .. } => {
                crate::ui::UiText::new("hud.fleet_invalid_target")
            }
            Error::SelfTarget => crate::ui::UiText::new("hud.fleet_own_target"),
            Error::NoWaterAccess | Error::NoLaunchShore { .. } => {
                crate::ui::UiText::new("hud.fleet_no_water_access")
            }
            Error::NoLandingShore => crate::ui::UiText::new("hud.fleet_no_landing_shore"),
            Error::NoWaterPath => crate::ui::UiText::new("hud.fleet_no_water_path"),
        };
        self.add_map_feedback(text);
    }

    fn show_map_menu_unavailable(&mut self, tile_idx: u32) {
        if self.ui.observing {
            return;
        }
        if self
            .map_target(tile_idx)
            .is_some_and(|target| target.owner == 0)
        {
            if let Err(error) = self.fleet_route_check(tile_idx, 0, FleetRouteCheck::Access) {
                self.show_fleet_unavailable(error);
                return;
            }
        }
        let key = match self.map_target(tile_idx) {
            Some(target) if target.is_teammate => "hud.fleet_teammate",
            Some(target) if target.owner == target.my_id && !target.is_land => {
                "hud.build_owned_land"
            }
            Some(target) if target.owner == target.my_id => {
                let building = self.sim.current_snapshot.as_ref().and_then(|snapshot| {
                    snapshot
                        .buildings
                        .iter()
                        .find(|building| building.tile_idx == tile_idx)
                });
                match building {
                    Some(building) if building.under_construction => "hud.building_in_progress",
                    _ => "hud.action_unavailable",
                }
            }
            _ => "hud.action_unavailable",
        };
        self.add_map_feedback(crate::ui::UiText::new(key));
    }

    fn has_fleet_capacity(&self, player_id: u16) -> bool {
        self.sim
            .current_snapshot
            .as_ref()
            .and_then(|snapshot| {
                snapshot
                    .players
                    .iter()
                    .find(|player| player.id == player_id)
            })
            .is_none_or(|player| player.boats_in_use < player.boat_capacity)
    }

    pub(crate) fn map_menu_actions(&mut self, tile_idx: u32) -> Vec<MapMenuAction> {
        if self.ui.observing {
            return Vec::new();
        }
        let Some(target) = self.map_target(tile_idx) else {
            return Vec::new();
        };
        let spawning = self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
            matches!(snapshot.phase, sow_core::game::GamePhase::Spawning { .. })
        });
        let campaign_fleet = self
            .sim
            .engine
            .as_ref()
            .is_some_and(|engine| engine.campaign_unlocks.is_some());
        let can_fleet = !spawning
            && target.owner == 0
            && ((campaign_fleet
                && target.is_land
                && self
                    .campaign_action_unlocked(sow_core::campaign::CampaignAction::TransportFleet))
                || (!campaign_fleet
                    && self.has_fleet_capacity(target.my_id)
                    && self
                        .fleet_route_check(tile_idx, target.owner, FleetRouteCheck::Access)
                        .is_ok()));
        let can_betray_fleet = !spawning
            && !campaign_fleet
            && (target.can_betray_teammate() || (target.is_allied && !target.is_teammate))
            && self.has_fleet_capacity(target.my_id)
            && attack_troops_meet_minimum(
                self.ui.app.hud_state.troops * self.ui.app.hud_state.attack_ratio as f64,
                self.sim.config.attack_cost_neutral,
            )
            && self
                .fleet_route_check(tile_idx, target.owner, FleetRouteCheck::Path)
                .is_ok();
        let mut actions = target.menu_actions(
            spawning,
            target.is_land && self.can_attack(tile_idx, target.owner),
            can_fleet,
            can_betray_fleet,
        );
        if campaign_fleet {
            actions.retain(|action| match action {
                MapMenuAction::Fleet => self
                    .campaign_action_unlocked(sow_core::campaign::CampaignAction::TransportFleet),
                _ => true,
            });
        }
        let can_launch_nuke =
            !spawning && self.campaign_action_unlocked(sow_core::campaign::CampaignAction::Nuke);
        if target.is_land && target.is_enemy()
            && self.sim.engine.as_ref().is_some_and(|engine| engine.airdrop_available(target.my_id))
        {
            actions.push(MapMenuAction::Airdrop);
        }
        if target.owner != target.my_id || !target.is_land || spawning {
            if can_launch_nuke {
                actions.push(MapMenuAction::Nuke);
            }
            return actions;
        }

        actions.clear();
        if !self.ui.is_spectating
            && !self.ui.tutorial_camera_only
            && self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                snapshot
                    .players
                    .iter()
                    .any(|p| p.id == target.my_id && p.can_express_emote)
            })
        {
            actions.push(MapMenuAction::Emote);
        }

        let building = self.sim.current_snapshot.as_ref().and_then(|snapshot| {
            snapshot
                .buildings
                .iter()
                .find(|b| b.tile_idx == tile_idx && b.kind == sow_core::game::BuildingKind::City)
                .or_else(|| snapshot.buildings.iter().find(|b| b.tile_idx == tile_idx))
        });
        match building {
            Some(building) if !building.under_construction => {
                let level_cap = self.sim.engine.as_ref().map_or_else(
                    || building.kind.max_level(),
                    |engine| {
                        self.sim
                            .engine
                            .as_ref()
                            .and_then(|e| e.buildings.iter().find(|sb| sb.id == building.id))
                            .map_or_else(
                                || building.kind.max_level(),
                                |sb| engine.building_upgrade_level_cap(*sb),
                            )
                    },
                );
                if building.level < building.kind.max_level()
                    && building.level < level_cap
                    && building.level.saturating_add(1)
                        <= self.campaign_building_max_level(building.kind)
                {
                    actions.push(MapMenuAction::UpgradeStructure);
                }
            }
            Some(_) => {}
            None => {
                if let Some((col, row)) = self.tile_coords(tile_idx) {
                    let legacy = self
                        .sim
                        .engine
                        .as_ref()
                        .is_some_and(|engine| engine.legacy_building_rules);
                    if legacy {
                        let candidates: &[MapMenuAction] = &[
                            MapMenuAction::BuildCity,
                            MapMenuAction::BuildTradingPost,
                            MapMenuAction::BuildPort,
                            MapMenuAction::BuildTower,
                            MapMenuAction::BuildMilitaryCamp,
                            MapMenuAction::BuildFarm,
                            MapMenuAction::BuildSam,
                            MapMenuAction::BuildMissileSilo,
                        ];
                        for &action in candidates {
                            let Some(kind) = action.building_kind() else {
                                continue;
                            };
                            if self.campaign_building_max_level(kind) >= 1
                                && self.resolve_building_target(kind, col, row, None).is_ok()
                            {
                                actions.push(action);
                            }
                        }
                    } else {
                        let unlocked = sow_core::building::BUILD_MENU_KINDS
                            .map(|kind| self.campaign_building_max_level(kind) >= 1);
                        let my_id = self.sim.my_player_id.unwrap_or(0);
                        if let Some(engine) = self.sim.engine.as_mut() {
                            engine.refresh_building_grid();
                            let cities = sow_core::building::city_anchors_from_buildings(
                                &engine.buildings,
                                engine.state.map.width,
                            );
                            let flags = sow_core::building::buildable_menu_kinds(
                                &engine.state.map,
                                my_id,
                                tile_idx,
                                &engine.building_grid,
                                &cities,
                                &engine.state.config,
                            );
                            for ((&kind, &allowed), &campaign_ok) in sow_core::building::BUILD_MENU_KINDS
                                .iter()
                                .zip(&flags)
                                .zip(&unlocked)
                            {
                                if allowed
                                    && campaign_ok
                                    && let Some(action) = MapMenuAction::from_building_kind(kind)
                                {
                                    actions.push(action);
                                }
                            }
                        }
                    }
                }
            }
        }
        actions.push(MapMenuAction::RequestAllies);
        if can_launch_nuke {
            actions.push(MapMenuAction::Nuke);
        }
        actions
    }

    pub(crate) fn map_menu_items(&mut self, tile_idx: u32) -> Vec<MapMenuItem> {
        let gold = self.current_player_gold();
        self.map_menu_actions(tile_idx)
            .into_iter()
            .map(|action| {
                let (cost, level) = self.map_menu_cost(action, tile_idx);
                let mut reason_key = None;
                let reason_level = None;
                let reason_seconds = None;
                let mut reason_troops = None;
                let campaign_fleet = action == MapMenuAction::Fleet
                    && self
                        .sim
                        .engine
                        .as_ref()
                        .is_some_and(|engine| engine.campaign_unlocks.is_some());
                let action_unavailable = if action == MapMenuAction::Alliance {
                    self.map_menu_alliance_state(tile_idx)
                        .is_none_or(|state| !state.can_act())
                } else if campaign_fleet && action == MapMenuAction::Fleet {
                    let blocker = self.map_target(tile_idx).and_then(|target| {
                        if target.is_teammate {
                            Some(("hud.fleet_teammate", None))
                        } else if target.is_allied {
                            Some(("hud.fleet_alliance", None))
                        } else if !self.has_fleet_capacity(target.my_id) {
                            Some(("hud.fleet_capacity_full", None))
                        } else if let Err(error) =
                            self.fleet_route_check(tile_idx, target.owner, FleetRouteCheck::Access)
                        {
                            Some((fleet_error_reason_key(error), None))
                        } else {
                            let troops = self.ui.app.hud_state.troops
                                * self.ui.app.hud_state.attack_ratio as f64;
                            let minimum = self.sim.config.attack_cost_neutral;
                            if !attack_troops_meet_minimum(troops, minimum) {
                                reason_troops = Some(minimum.ceil() as u64);
                                Some(("hud.fleet_need_troops", reason_troops))
                            } else {
                                None
                            }
                        }
                    });
                    if let Some((key, troops)) = blocker {
                        reason_key = Some(key);
                        reason_troops = troops;
                        true
                    } else {
                        false
                    }
                } else if action == MapMenuAction::Airdrop {
                    reason_key = self.airdrop_blocker(tile_idx);
                    reason_key.is_some()
                } else if action == MapMenuAction::Nuke {
                    let owner_id = self.sim.my_player_id.unwrap_or_default();
                    let has_nuclear_city =
                        self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                            sow_core::building::snapshot_has_nuclear_launch_city(
                                &snapshot.buildings,
                                owner_id,
                                self.sim.config.tutorial,
                            )
                        });
                    let has_ready_nuke =
                        self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                            snapshot
                                .players
                                .iter()
                                .any(|player| player.id == owner_id && player.nuke_available)
                        });
                    if !self.campaign_action_unlocked(sow_core::campaign::CampaignAction::Nuke) {
                        reason_key = Some("hud.campaign_unlock_required");
                        true
                    } else if !has_nuclear_city {
                        reason_key = Some(self.nuclear_city_requirement_key());
                        true
                    } else if !has_ready_nuke {
                        reason_key = Some("hud.nuke_no_charges");
                        false
                    } else {
                        false
                    }
                } else if action == MapMenuAction::RequestAllies {
                    reason_key = (!self.has_trade_partners()).then_some("hud.resources_no_allies");
                    reason_key.is_some()
                } else {
                    false
                };
                MapMenuItem {
                    action,
                    cost,
                    level,
                    disabled: action_unavailable
                        || cost.is_some_and(|value| !value.is_finite() || gold < value),
                    reason_key,
                    reason_level,
                    reason_seconds,
                    reason_troops,
                }
            })
            .collect()
    }

    pub(crate) fn handle_map_menu_action(
        &mut self,
        session: u64,
        tile_idx: u32,
        action: MapMenuAction,
    ) {
        if self.ui.tutorial_camera_only {
            return;
        }
        let Some(menu) = self.input.map_context_menu else {
            return;
        };
        if menu.session != session || menu.tile_idx != tile_idx {
            return;
        }
        // The radial's upgrade opens the same panel instead of a second flow.
        if action == MapMenuAction::UpgradeStructure && menu.view == MapContextMenuView::Radial {
            self.set_map_context_menu(
                f64::from(menu.x),
                f64::from(menu.y),
                tile_idx,
                MapContextMenuView::BuildingDetails,
            );
            return;
        }
        let is_upgrade_from_panel = menu.view == MapContextMenuView::BuildingDetails
            && matches!(
                action,
                MapMenuAction::UpgradeStructure | MapMenuAction::UpgradeStructureMax
            );
        let keep_city_panel_open = is_upgrade_from_panel
            && self
                .owned_building_on_tile(tile_idx)
                .is_some_and(|building| building.kind == sow_core::game::BuildingKind::City);
        if is_upgrade_from_panel {
            let Some(offer) = self.building_panel().and_then(|panel| panel.upgrade) else {
                return;
            };
            let available = match action {
                MapMenuAction::UpgradeStructure => offer.enabled,
                MapMenuAction::UpgradeStructureMax => offer.max_offer.is_some(),
                _ => false,
            };
            // A stale HUD tap must never dispatch an upgrade the live state rejects.
            if !available {
                return;
            }
        }
        if action == MapMenuAction::UpgradeStructureMax {
            self.upgrade_structure_max(tile_idx);
            if !keep_city_panel_open {
                self.close_map_context_menu();
            }
            return;
        }
        if !self.map_menu_actions(tile_idx).contains(&action) {
            if is_upgrade_from_panel {
                return;
            }
            self.show_map_menu_unavailable(tile_idx);
            self.close_map_context_menu();
            return;
        }
        if let Some(cost) = self.map_menu_cost(action, tile_idx).0
            && (!cost.is_finite() || self.current_player_gold() < cost)
        {
            if is_upgrade_from_panel {
                return;
            }
            let message = if cost.is_finite() {
                format!("Need {} gold.", crate::utils::format_number(cost))
            } else {
                "Action unavailable here.".to_string()
            };
            self.add_action_feedback(message);
            self.close_map_context_menu();
            return;
        }

        match action {
            MapMenuAction::Emote => return,
            MapMenuAction::Spawn => {
                if let Some((col, row)) = self.tile_coords(tile_idx) {
                    self.spawn_at(col, row);
                }
            }
            MapMenuAction::Attack => {
                self.attack_from_tile(tile_idx);
            }
            MapMenuAction::Fleet => {
                self.launch_fleet_from_tile(tile_idx);
            }
            MapMenuAction::Airdrop => {
                if let Some(reason) = self.airdrop_blocker(tile_idx) {
                    self.add_map_feedback(crate::ui::UiText::new(reason));
                } else {
                    self.send_intent(sow_core::protocol::GameplayIntent::Airdrop {
                        target_tile: tile_idx,
                        troops: self.airdrop_troops(),
                    });
                }
            }
            MapMenuAction::Send => {
                self.open_transfer_from_tile(tile_idx, TransferMode::Send);
            }
            MapMenuAction::Request => {
                self.open_transfer_from_tile(tile_idx, TransferMode::Request);
            }
            MapMenuAction::RequestAllies => {
                // Our own id aims the panel at every ally; it sends one offer to each.
                if let Some(my_id) = self.sim.my_player_id
                    && self.has_trade_partners()
                {
                    self.open_transfer(my_id, TransferMode::Request);
                }
            }
            MapMenuAction::Alliance => {
                let Some(intent) = self
                    .map_target(tile_idx)
                    .and_then(MapTarget::alliance_intent)
                else {
                    return;
                };
                self.send_intent(intent);
            }
            MapMenuAction::BuildCity => {
                self.start_building_from_map_menu(sow_core::game::BuildingKind::City, tile_idx);
            }
            MapMenuAction::BuildTower => {
                self.start_building_from_map_menu(sow_core::game::BuildingKind::Tower, tile_idx);
            }
            MapMenuAction::BuildTradingPost => {
                self.start_building_from_map_menu(
                    sow_core::game::BuildingKind::TradingPost,
                    tile_idx,
                );
            }
            MapMenuAction::BuildPort => {
                self.start_building_from_map_menu(sow_core::game::BuildingKind::Port, tile_idx);
            }
            MapMenuAction::BuildMilitaryCamp => {
                self.start_building_from_map_menu(
                    sow_core::game::BuildingKind::MilitaryCamp,
                    tile_idx,
                );
            }
            MapMenuAction::BuildFarm => {
                self.start_building_from_map_menu(sow_core::game::BuildingKind::Farm, tile_idx);
            }
            MapMenuAction::BuildFactory => {
                self.start_building_from_map_menu(sow_core::game::BuildingKind::Factory, tile_idx);
            }
            MapMenuAction::BuildMissileSilo => {
                self.start_building_from_map_menu(
                    sow_core::game::BuildingKind::MissileSilo,
                    tile_idx,
                );
            }
            MapMenuAction::BuildSam => {
                self.start_building_from_map_menu(sow_core::game::BuildingKind::SAM, tile_idx);
            }
            MapMenuAction::UpgradeStructure => {
                if let Some(building_id) = self.owned_building_on_tile(tile_idx).map(|b| b.id) {
                    self.send_intent(sow_core::protocol::GameplayIntent::UpgradeStructure {
                        building_id,
                    });
                }
            }
            // Unreachable: `UpgradeStructureMax` always returns early above via the
            // gold-respecting `upgrade_structure_max`. Kept only for match exhaustiveness;
            // it must never send a `kind.max_level()` upgrade that ignores gold.
            MapMenuAction::UpgradeStructureMax => {
                unreachable!("UpgradeStructureMax is handled by the early return above")
            }
            MapMenuAction::Nuke => {
                self.launch_nuke_at(sow_core::game::NukeKind::AtomBomb, tile_idx);
            }
        }
        if !keep_city_panel_open {
            self.close_map_context_menu();
        }
    }

    fn start_building_from_map_menu(&mut self, kind: sow_core::game::BuildingKind, tile_idx: u32) {
        if !kind.is_enabled() {
            return;
        }
        if self
            .ui
            .app
            .hud_state
            .pending_building_confirmation()
            .is_some()
        {
            return;
        }
        self.ui.app.hud_state.building_placement = Some(crate::ui::hud::state::BuildingPlacement {
            kind,
            tile_idx,
            city_id: None,
            pending: false,
        });
        self.confirm_building_placement();
    }

    /// A click outside the team's zone only says so. Inside it, the core moves the
    /// spawn to the nearest spot the player can take, so the click goes out as is.
    fn spawn_at(&mut self, col: i32, row: i32) {
        let outside = self
            .sim
            .engine
            .as_ref()
            .zip(self.sim.my_player_id)
            .and_then(|(engine, pid)| engine.player_spawn_zone(pid))
            .is_some_and(|(x, y, w, h)| {
                !(x as i32..(x + w) as i32).contains(&col)
                    || !(y as i32..(y + h) as i32).contains(&row)
            });
        if outside {
            self.add_map_feedback(crate::ui::UiText::new("hud.spawn_outside_team_zone"));
            return;
        }
        self.send_intent(sow_core::protocol::GameplayIntent::Spawn {
            x: col as u32,
            y: row as u32,
        });
    }

    fn nearest_building_site_in_bounds(
        &mut self,
        kind: sow_core::game::BuildingKind,
        x: i32,
        y: i32,
        bounds: (i32, i32, i32, i32),
        city_id: Option<u64>,
    ) -> Option<u32> {
        let (min_x, min_y, max_x, max_y) = bounds;
        let radius = x
            .abs_diff(min_x)
            .max(x.abs_diff(max_x))
            .max(y.abs_diff(min_y))
            .max(y.abs_diff(max_y)) as i32;
        let engine = self.sim.engine.as_mut()?;
        engine.refresh_building_grid();
        if engine.legacy_building_rules {
            sow_core::building::nearest_structure_site_in_bounds(
                &engine.state.map,
                self.sim.my_player_id.unwrap_or(0),
                kind,
                x,
                y,
                radius,
                &engine.building_grid,
                bounds,
            )
        } else {
            let cities = sow_core::building::city_anchors_from_buildings(
                &engine.buildings,
                engine.state.map.width,
            );
            sow_core::building::nearest_match_structure_site_in_bounds(
                &engine.state.map,
                self.sim.my_player_id.unwrap_or(0),
                kind,
                x,
                y,
                radius,
                &engine.building_grid,
                &cities,
                city_id,
                &engine.state.config,
                bounds,
            )
        }
    }

    /// Snap to a nearby foundation; keep the requested tile when none is found.
    pub(crate) fn move_building_preview(&mut self, col: i32, row: i32) {
        let Some(placement) = self
            .ui
            .app
            .hud_state
            .building_placement
            .filter(|p| !p.pending)
        else {
            return;
        };
        let (map_w, map_h) = (self.sim.map_w, self.sim.map_h);
        if map_w == 0 || map_h == 0 {
            return;
        }
        let (col, row) = (
            col.clamp(0, map_w as i32 - 1),
            row.clamp(0, map_h as i32 - 1),
        );
        let requested_tile = row as u32 * map_w + col as u32;
        let bounds = if self
            .input
            .building_drag
            .is_some_and(|drag| drag.mobile_touch)
        {
            Some((0, 0, map_w as i32 - 1, map_h as i32 - 1))
        } else {
            self.visible_building_anchor_bounds(placement.kind)
        };
        let Some(engine) = self.sim.engine.as_mut() else {
            return;
        };
        engine.refresh_building_grid();
        let tile = bounds.and_then(|bounds| {
            if engine.legacy_building_rules {
                sow_core::building::nearest_structure_site_in_bounds(
                    &engine.state.map,
                    self.sim.my_player_id.unwrap_or(0),
                    placement.kind,
                    col,
                    row,
                    PLACEMENT_SNAP_RADIUS,
                    &engine.building_grid,
                    bounds,
                )
            } else {
                let cities = sow_core::building::city_anchors_from_buildings(
                    &engine.buildings,
                    engine.state.map.width,
                );
                sow_core::building::nearest_match_structure_site_in_bounds(
                    &engine.state.map,
                    self.sim.my_player_id.unwrap_or(0),
                    placement.kind,
                    col,
                    row,
                    PLACEMENT_SNAP_RADIUS,
                    &engine.building_grid,
                    &cities,
                    placement.city_id,
                    &engine.state.config,
                    bounds,
                )
            }
        });
        let tile_idx = tile.unwrap_or(requested_tile);
        if let Some(placement) = self.ui.app.hud_state.building_placement.as_mut() {
            placement.tile_idx = tile_idx;
            if crate::web_canvas::has_mobile_pointer() {
                let footprint = sow_core::building::BuildingFootprint::at(
                    placement.kind,
                    tile_idx % engine.state.map.width,
                    tile_idx / engine.state.map.width,
                );
                let cx = footprint.left as f32 + footprint.width as f32 * 0.5;
                let cy = footprint.top as f32 + footprint.height as f32 * 0.5;
                self.input.touch_pan_residual = (0.0, 0.0);
                self.input.camera_focus_target = Some((cx, cy));
                self.input.camera_focus_waiting_for_input_release = false;
            }
        }
    }

    pub(crate) fn nudge_building_placement(
        &mut self,
        direction: super::placement::PlacementDirection,
    ) {
        if self.ui.observing
            || self.ui.tutorial_camera_only
            || self.ui.app.phase != crate::ClientPhase::Playing
            || self.ui.app.hud_state.sync_state.is_some()
            || self.sim.map_w == 0
        {
            return;
        }
        let Some(placement) = self
            .ui
            .app
            .hud_state
            .building_placement
            .filter(|p| !p.pending)
        else {
            return;
        };
        let (dx, dy) = direction.offset();
        self.input.building_drag = None;
        if !crate::web_canvas::has_mobile_pointer() {
            let (width, height) = (self.sim.map_w, self.sim.map_h);
            if height == 0 {
                return;
            }
            let x = (i64::from(placement.tile_idx % width) + i64::from(dx))
                .clamp(0, i64::from(width - 1)) as u32;
            let y = (i64::from(placement.tile_idx / width) + i64::from(dy))
                .clamp(0, i64::from(height - 1)) as u32;
            if let Some(preview) = self.ui.app.hud_state.building_placement.as_mut() {
                preview.tile_idx = y * width + x;
            }
            return;
        }
        let my_id = self.sim.my_player_id.unwrap_or(0);
        let Some(engine) = self.sim.engine.as_mut() else {
            return;
        };
        engine.refresh_building_grid();
        let map = &engine.state.map;
        let (x, y) = (
            (placement.tile_idx % map.width) as i32,
            (placement.tile_idx / map.width) as i32,
        );
        let cities = if engine.legacy_building_rules {
            Vec::new()
        } else {
            sow_core::building::city_anchors_from_buildings(&engine.buildings, map.width)
        };
        // Arrows jump over blocked tiles to the next legal foundation.
        let next = (1..=PLACEMENT_NUDGE_REACH)
            .map(|step| (x + dx * step, y + dy * step))
            .take_while(|&(nx, ny)| map.is_valid_coord(nx, ny))
            .map(|(nx, ny)| ny as u32 * map.width + nx as u32)
            .find(|&tile| {
                if engine.legacy_building_rules {
                    sow_core::building::validate_structure_site(
                        map,
                        my_id,
                        placement.kind,
                        tile,
                        &engine.building_grid,
                    )
                    .is_ok()
                } else {
                    sow_core::building::validate_match_structure_site(
                        map,
                        my_id,
                        placement.kind,
                        tile,
                        &engine.building_grid,
                        &cities,
                        placement.city_id,
                        &engine.state.config,
                    )
                    .is_ok()
                }
            });
        if let Some(tile) = next
            && let Some(placement) = self.ui.app.hud_state.building_placement.as_mut()
        {
            placement.tile_idx = tile;
            if crate::web_canvas::has_mobile_pointer() {
                let footprint = sow_core::building::BuildingFootprint::at(
                    placement.kind,
                    tile % map.width,
                    tile / map.width,
                );
                let cx = footprint.left as f32 + footprint.width as f32 * 0.5;
                let cy = footprint.top as f32 + footprint.height as f32 * 0.5;
                self.input.touch_pan_residual = (0.0, 0.0);
                self.input.camera_focus_target = Some((cx, cy));
                self.input.camera_focus_waiting_for_input_release = false;
            }
        }
    }

    pub(crate) fn owned_building_on_tile(
        &self,
        tile_idx: u32,
    ) -> Option<&sow_core::protocol::BuildingSnapshot> {
        let my_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        let buildings = &self.sim.current_snapshot.as_ref()?.buildings;
        buildings
            .iter()
            .find(|b| {
                b.tile_idx == tile_idx
                    && b.owner_id == my_id
                    && b.kind == sow_core::game::BuildingKind::City
            })
            .or_else(|| {
                buildings
                    .iter()
                    .find(|b| b.tile_idx == tile_idx && b.owner_id == my_id)
            })
    }

    fn emit_building_placement_feedback(
        &mut self,
        placement: crate::ui::hud::state::BuildingPlacement,
    ) {
        if self.sim.map_w == 0 {
            return;
        }
        let [x, y] = crate::render::world::overlays::building_world_center(
            placement.kind,
            placement.tile_idx,
            self.sim.map_w,
        );
        self.ui.click_markers.push(crate::app::ClickMarker {
            world_x: x,
            world_y: y,
            origin_world: None,
            start_time: web_time::Instant::now(),
            kind: crate::app::ClickMarkerKind::Generic,
        });
        self.sfx.play_placement(
            web_time::Instant::now(),
            crate::building_sound_kind(placement.kind),
            self.spatial_sound_params(x, y),
        );
    }

    pub(crate) fn open_city_panel_by_id(&mut self, city_id: u64) -> bool {
        if self.sim.map_w == 0 {
            return false;
        }
        let my_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        let Some(city_tile) = self.sim.current_snapshot.as_ref().and_then(|snap| {
            snap.buildings
                .iter()
                .find(|b| {
                    b.id == city_id
                        && b.owner_id == my_id
                        && b.kind == sow_core::game::BuildingKind::City
                })
                .map(|b| b.tile_idx)
        }) else {
            return false;
        };
        let cx = (city_tile % self.sim.map_w) as f32 + 0.5;
        let cy = (city_tile / self.sim.map_w) as f32 + 0.5;
        let [sx, sy] = self.input.world_to_screen([cx, cy]);
        self.set_map_context_menu(
            f64::from(sx),
            f64::from(sy),
            city_tile,
            MapContextMenuView::BuildingDetails,
        );
        true
    }

    pub(crate) fn confirm_building_placement(&mut self) {
        let Some(placement) = self.ui.app.hud_state.building_placement else {
            return;
        };
        if !self.building_placement_can_confirm() {
            return;
        }
        self.input.building_drag = None;
        self.input.camera_focus_target = None;
        self.input.touch_pan_residual = (0.0, 0.0);
        self.input.target_zoom = self.input.camera_zoom;
        self.ui
            .app
            .hud_state
            .building_placement
            .as_mut()
            .unwrap()
            .pending = true;
        if self.send_building_placement(placement) {
            if let Some(city_id) = placement.city_id
                && self
                    .ui
                    .app
                    .hud_state
                    .building_placement
                    .is_some_and(|p| p.pending)
            {
                self.emit_building_placement_feedback(placement);
                self.ui.app.hud_state.building_placement = None;
                self.open_city_panel_by_id(city_id);
            }
        } else if let Some(placement) = self
            .ui
            .app
            .hud_state
            .building_placement
            .as_mut()
            .filter(|p| p.pending)
        {
            // A processed paused-tutorial rejection already cleared pending.
            placement.pending = false;
        }
    }

    fn send_building_placement(
        &mut self,
        placement: crate::ui::hud::state::BuildingPlacement,
    ) -> bool {
        self.send_intent(sow_core::protocol::GameplayIntent::BuildStructure {
            kind: placement.kind,
            target_tile: placement.tile_idx,
        })
    }

    pub(crate) fn finish_building_confirmation(&mut self, accepted: bool) {
        if let Some((order, _)) = self.ui.app.hud_state.automatic_district_order.take() {
            if accepted {
                self.emit_building_placement_feedback(order);
            } else {
                self.add_map_feedback(crate::ui::UiText::new("hud.action_unavailable"));
            }
            return;
        }
        let Some(placement) = self
            .ui
            .app
            .hud_state
            .building_placement
            .filter(|p| p.pending)
        else {
            return;
        };
        if accepted {
            self.emit_building_placement_feedback(placement);
            self.ui.app.hud_state.building_placement = None;
            if let Some(city_id) = placement.city_id {
                self.open_city_panel_by_id(city_id);
            }
        } else {
            self.ui
                .app
                .hud_state
                .building_placement
                .as_mut()
                .unwrap()
                .pending = false;
        }
    }

    /// One rule for the drawn confirm button, the tutorial guide and the order itself.
    pub(crate) fn building_placement_can_confirm(&mut self) -> bool {
        let Some(placement) = self.ui.app.hud_state.building_placement else {
            return false;
        };
        !placement.pending
            && self.ui.app.hud_state.automatic_district_order.is_none()
            && !self.ui.observing
            && !self.ui.tutorial_camera_only
            && self.ui.app.phase == crate::ClientPhase::Playing
            && self.ui.app.hud_state.sync_state.is_none()
            && self.building_placement_target_reason(placement).is_none()
            && self.campaign_building_max_level(placement.kind) >= 1
            && self
                .building_gold_shortfall_at(placement.kind, Some(placement.tile_idx))
                .is_none()
    }

    pub(crate) fn building_placement_reason(&mut self) -> Option<crate::ui::UiText> {
        let placement = self.ui.app.hud_state.building_placement?;
        if let Some(reason) = self.building_placement_target_reason(placement) {
            return Some(reason);
        }
        if self.campaign_building_max_level(placement.kind) < 1 {
            return Some(crate::ui::UiText::new("hud.campaign_unlock_required"));
        }
        self.building_gold_shortfall_at(placement.kind, Some(placement.tile_idx))
    }

    fn building_placement_target_reason(
        &mut self,
        placement: crate::ui::hud::state::BuildingPlacement,
    ) -> Option<crate::ui::UiText> {
        if let Err(key) = self.resolve_building_target(
            placement.kind,
            (placement.tile_idx % self.sim.map_w) as i32,
            (placement.tile_idx / self.sim.map_w) as i32,
            placement.city_id,
        ) {
            return Some(crate::ui::UiText::new(key));
        }
        if !self.building_footprint_is_visible(placement.kind, placement.tile_idx) {
            return Some(crate::ui::UiText::new("hud.build_no_space"));
        }
        None
    }

    pub(crate) fn nuclear_city_requirement_key(&self) -> &'static str {
        if self.sim.config.tutorial {
            "hud.nuke_requires_city"
        } else {
            "hud.industrial_city_required"
        }
    }

    pub(crate) fn building_foundation_level(&self, kind: sow_core::game::BuildingKind) -> u8 {
        self.ui.app.hud_state.building_foundation_levels[kind as usize]
    }

    pub(crate) fn building_foundation_quote_at(
        &self,
        kind: sow_core::game::BuildingKind,
        tile_idx: u32,
    ) -> Option<(u8, f64)> {
        let player_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        self.sim
            .engine
            .as_ref()
            .and_then(|engine| engine.foundation_quote_at(player_id, kind, tile_idx))
            .map(|(level, cost, _)| (level, cost))
            .or_else(|| {
                let level = self.building_foundation_level(kind);
                (level > 0).then_some((level, self.ui.app.hud_state.building_costs[kind as usize]))
            })
    }

    /// One gold rule for the dock, hotkeys and the confirm button.
    fn building_gold_shortfall(
        &self,
        kind: sow_core::game::BuildingKind,
    ) -> Option<crate::ui::UiText> {
        self.building_gold_shortfall_at(kind, None)
    }

    fn building_gold_shortfall_at(
        &self,
        kind: sow_core::game::BuildingKind,
        tile_idx: Option<u32>,
    ) -> Option<crate::ui::UiText> {
        let quote = tile_idx
            .and_then(|tile| self.building_foundation_quote_at(kind, tile))
            .or_else(|| {
                let level = self.building_foundation_level(kind);
                (level > 0).then_some((level, self.ui.app.hud_state.building_costs[kind as usize]))
            });
        let Some((level, cost)) = quote else {
            return Some(crate::ui::UiText::new(self.nuclear_city_requirement_key()));
        };
        if level == 0 {
            return Some(crate::ui::UiText::new(self.nuclear_city_requirement_key()));
        }
        (!cost.is_finite() || self.current_player_gold() < cost).then(|| {
            crate::ui::UiText::new("hud.need_gold").with("cost", crate::utils::format_number(cost))
        })
    }

    fn resolve_building_target(
        &mut self,
        kind: sow_core::game::BuildingKind,
        col: i32,
        row: i32,
        city_id: Option<u64>,
    ) -> Result<u32, &'static str> {
        if self.sim.map_w == 0 || self.sim.map_h == 0 {
            return Err("hud.action_unavailable");
        }
        let Some(engine) = self.sim.engine.as_mut() else {
            return Err("hud.action_unavailable");
        };
        if col < 0
            || row < 0
            || col >= engine.state.map.width as i32
            || row >= engine.state.map.height as i32
        {
            return Err("hud.build_outside_map");
        }
        // Paused tutorial actions change ownership before the next GPU upload.
        // Validate against the simulation that will accept the order.
        engine.refresh_building_grid();
        let tile = row as u32 * engine.state.map.width + col as u32;
        if engine.legacy_building_rules {
            sow_core::building::validate_structure_site(
                &engine.state.map,
                self.sim.my_player_id.unwrap_or(0),
                kind,
                tile,
                &engine.building_grid,
            )
            .map(|()| tile)
            .map_err(|error| error.reason_key())
        } else {
            let cities = sow_core::building::city_anchors_from_buildings(
                &engine.buildings,
                engine.state.map.width,
            );
            sow_core::building::validate_match_structure_site(
                &engine.state.map,
                self.sim.my_player_id.unwrap_or(0),
                kind,
                tile,
                &engine.building_grid,
                &cities,
                city_id,
                &engine.state.config,
            )
            .map(|()| tile)
            .map_err(|error| error.reason_key())
        }
    }

    pub(crate) fn map_menu_cost(
        &self,
        action: MapMenuAction,
        tile_idx: u32,
    ) -> (Option<f64>, Option<u8>) {
        match action {
            MapMenuAction::Nuke => (
                Some(self.sim.engine.as_ref().map_or_else(
                    || sow_core::game::NukeKind::AtomBomb.gold_cost(0),
                    |engine| {
                        engine.nuclear_price(
                            self.sim
                                .my_player_id
                                .unwrap_or(self.ui.app.hud_state.my_player_id),
                            sow_core::game::NukeKind::AtomBomb,
                        )
                    },
                )),
                None,
            ),
            action if let Some(kind) = action.building_kind() => {
                let quote = self.building_foundation_quote_at(kind, tile_idx);
                (
                    quote.map(|(_, cost)| cost).filter(|cost| cost.is_finite()),
                    quote.map(|(level, _)| level),
                )
            }
            MapMenuAction::UpgradeStructure => {
                let Some(building) = self.owned_building_on_tile(tile_idx) else {
                    return (None, None);
                };
                let cost = self
                    .sim
                    .engine
                    .as_ref()
                    .and_then(|engine| engine.structure_upgrade_quote(building.id))
                    .map_or_else(
                        || {
                            sow_core::building::cost::structure_upgrade_cost_gold(
                                building.kind,
                                building.active_level().saturating_add(1),
                            )
                        },
                        |(cost, _)| cost,
                    );
                (Some(cost), Some(building.level))
            }
            _ => (None, None),
        }
    }

    fn upgrade_structure_max(&mut self, tile_idx: u32) {
        let Some((id, kind)) = self
            .owned_building_on_tile(tile_idx)
            .map(|b| (b.id, b.kind))
        else {
            return;
        };
        let cap = self.campaign_building_max_level(kind).min(kind.max_level());
        let gold = self.current_player_gold();
        let Some((target_level, _, _)) = self
            .sim
            .engine
            .as_ref()
            .and_then(|engine| engine.max_affordable_upgrade_level(id, gold, cap))
        else {
            return;
        };
        self.send_intent(sow_core::protocol::GameplayIntent::UpgradeStructureTo {
            building_id: id,
            target_level,
        });
    }

    fn launch_nuke_at(&mut self, kind: sow_core::game::NukeKind, tile_idx: u32) -> bool {
        if self.map_target(tile_idx).is_none() {
            return false;
        }
        self.send_intent(sow_core::protocol::GameplayIntent::LaunchNuke {
            kind,
            target_tile: tile_idx,
        });
        self.ui.app.hud_state.selected_nuke_kind = None;
        true
    }

    fn tutorial_expand_fallback_tile(&self, x: f64, y: f64, tapped_tile: u32) -> Option<u32> {
        if !self.ui.tutorial_active
            || !self.net.is_offline
            || self.ui.tutorial_paused_action
                != Some(crate::app::TutorialPausedAction::ExpandOnceThenResume)
        {
            return None;
        }
        let sf = (crate::web_canvas::device_pixel_ratio() as f32).max(0.01);
        if let Some(guide_tile) = self.sim.tutorial_observation.guide_expand
            && self.map_target(guide_tile).is_some_and(|t| t.is_land && t.owner == 0)
            && self.can_attack(guide_tile, 0)
            && let Some((col, row)) = self.tile_coords(guide_tile)
        {
            let pt = crate::render::world::overlays::world_to_screen(
                col as f32 + 0.5,
                row as f32 + 0.5,
                &self.input,
                sf,
            );
            let dx = pt[0] - (x as f32 / sf);
            let dy = pt[1] - (y as f32 / sf);
            if dx * dx + dy * dy <= 48.0 * 48.0 {
                return Some(guide_tile);
            }
        }
        let (col, row) = self.tile_coords(tapped_tile)?;
        let map_w = self.sim.map_w as i32;
        let map_h = self.sim.map_h as i32;
        for (dc, dr) in LAND_BORDER_NEIGHBORS {
            let (nc, nr) = (col + dc, row + dr);
            if nc < 0 || nr < 0 || nc >= map_w || nr >= map_h {
                continue;
            }
            let neighbor_idx = (nr * map_w + nc) as u32;
            if self
                .map_target(neighbor_idx)
                .is_some_and(|t| t.is_land && t.owner == 0)
                && self.can_attack(neighbor_idx, 0)
            {
                return Some(neighbor_idx);
            }
        }
        None
    }

    fn primary_target(&mut self, tile_idx: u32, x: f64, y: f64) {
        let Some(target) = self.map_target(tile_idx) else {
            return;
        };
        if !target.is_land {
            if let Some((col, row)) = self.tile_coords(tile_idx) {
                self.add_click_marker(col, row);
            }
            return;
        }
        if target.owner == target.my_id {
            if let Some(fallback_tile) = self.tutorial_expand_fallback_tile(x, y, tile_idx) {
                self.attack_from_tile(fallback_tile);
            }
            return;
        }
        if target.is_friendly() {
            self.open_map_context_menu(x, y);
        } else if target.is_attackable() && !self.can_attack(tile_idx, target.owner) {
            self.launch_fleet_from_tile(tile_idx);
        } else {
            self.attack_from_tile(tile_idx);
        }
    }

    fn attack_from_tile(&mut self, tile_idx: u32) -> bool {
        let Some(target) = self.map_target(tile_idx) else {
            return false;
        };
        if !target.is_land {
            if let Some((col, row)) = self.tile_coords(tile_idx) {
                self.add_click_marker(col, row);
            }
            return false;
        }
        if target.is_teammate && !target.can_betray_teammate() {
            return false;
        }
        let troops = self.ui.app.hud_state.troops * self.ui.app.hud_state.attack_ratio as f64;
        if troops <= 0.0 {
            return false;
        }
        let minimum_troops = self.sim.config.attack_cost_neutral;
        if !attack_troops_meet_minimum(troops, minimum_troops) {
            return false;
        }
        let intent = sow_core::protocol::GameplayIntent::Attack(sow_core::protocol::AttackIntent {
            target_owner: target.owner,
            troops: Some(troops),
            target_tile: Some(tile_idx),
        });
        if !target.is_attackable() && !target.is_allied && !target.can_betray_teammate() {
            self.add_map_feedback(crate::ui::UiText::new("hud.attack_out_of_range"));
            return false;
        }
        if !self.can_attack(tile_idx, target.owner) {
            self.add_map_feedback(crate::ui::UiText::new("hud.attack_out_of_range"));
            return false;
        }
        if target.needs_betrayal_confirmation() {
            self.ui.app.hud_state.show_betrayal_warning = Some((target.owner, intent));
            return true;
        }
        self.send_intent(intent)
    }

    fn airdrop_troops(&self) -> f64 {
        self.ui.app.hud_state.troops * f64::from(self.ui.app.hud_state.attack_ratio)
    }

    fn airdrop_blocker(&mut self, tile: u32) -> Option<&'static str> {
        let troops = self.airdrop_troops();
        let id = self.sim.my_player_id.unwrap_or(0);
        let Some(engine) = self.sim.engine.as_mut() else {
            return Some("hud.airdrop_invalid");
        };
        engine.airdrop_target(id, tile).err().or_else(|| {
            (!attack_troops_meet_minimum(troops, engine.state.config.attack_cost_neutral.max(1.0)))
                .then_some("hud.airdrop_need_troops")
        })
    }

    pub(crate) fn launch_fleet_from_tile(&mut self, tile_idx: u32) -> bool {
        if !self.campaign_action_unlocked(sow_core::campaign::CampaignAction::TransportFleet) {
            self.add_map_feedback(crate::ui::UiText::new("hud.campaign_unlock_required"));
            return false;
        }
        let Some(target) = self.map_target(tile_idx) else {
            return false;
        };
        if target.is_teammate && !target.can_betray_teammate() {
            self.add_map_feedback(crate::ui::UiText::new("hud.fleet_teammate"));
            return false;
        }
        let can_betray_allied = target.is_allied && !target.is_teammate;
        if can_betray_allied
            && self
                .sim
                .engine
                .as_ref()
                .is_some_and(|engine| engine.campaign_unlocks.is_some())
        {
            self.add_map_feedback(crate::ui::UiText::new("hud.fleet_alliance"));
            return false;
        }
        if target.owner != 0
            && !target.is_enemy()
            && !target.can_betray_teammate()
            && !can_betray_allied
        {
            self.add_map_feedback(crate::ui::UiText::new("hud.fleet_own_target"));
            return false;
        }
        if !self.has_fleet_capacity(target.my_id) {
            self.add_map_feedback(crate::ui::UiText::new("hud.fleet_capacity_full"));
            return false;
        }
        if let Err(error) = self.fleet_route_check(tile_idx, target.owner, FleetRouteCheck::Path) {
            self.show_fleet_unavailable(error);
            return false;
        }
        let troops = self.ui.app.hud_state.troops * self.ui.app.hud_state.attack_ratio as f64;
        if troops < self.sim.config.attack_cost_neutral {
            self.add_map_feedback(crate::ui::UiText::new("hud.fleet_need_troops").with(
                "troops",
                crate::utils::format_number(self.sim.config.attack_cost_neutral),
            ));
            return false;
        }
        let intent = sow_core::protocol::GameplayIntent::LaunchFleet {
            target_tile: tile_idx,
            troops: Some(troops),
        };
        if target.needs_betrayal_confirmation() {
            self.ui.app.hud_state.show_betrayal_warning = Some((target.owner, intent));
            true
        } else {
            self.send_intent(intent)
        }
    }

    fn open_transfer_from_tile(&mut self, tile_idx: u32, mode: TransferMode) -> bool {
        let Some(target) = self.map_target(tile_idx) else {
            return false;
        };
        if !target.is_friendly() {
            self.add_map_feedback(crate::ui::UiText::new("hud.resources_allies_only"));
            return false;
        }
        self.open_transfer(target.owner, mode);
        true
    }

    fn open_transfer(&mut self, target: u16, mode: TransferMode) {
        self.ui.app.hud_state.show_ask_panel = Some(target);
        self.ui.app.hud_state.transfer_mode = Some(mode);
        self.ui.app.hud_state.transfer_confirm_pending = false;
    }

    /// Whether we have a living ally or teammate; the self-click panel needs one.
    fn has_trade_partners(&self) -> bool {
        let Some(snapshot) = self.sim.current_snapshot.as_ref() else {
            return false;
        };
        let my_id = self.sim.my_player_id.unwrap_or_default();
        snapshot
            .players
            .iter()
            .find(|player| player.id == my_id)
            .is_some_and(|me| me.trade_partners(&snapshot.players).next().is_some())
    }

    pub(super) fn is_water_map_target(&self, tile_idx: u32) -> bool {
        self.map_target(tile_idx)
            .is_some_and(|target| !target.is_land)
    }

    fn map_target(&self, tile_idx: u32) -> Option<MapTarget> {
        let engine = self.sim.engine.as_ref()?;
        let map = &engine.state.map;
        let map_len = map.width.checked_mul(map.height)?;
        if tile_idx >= map_len {
            return None;
        }
        let owner = map.owner_id(tile_idx % map.width, tile_idx / map.width);
        let is_land = map.terrain.get(tile_idx as usize)?.is_land();
        let my_id = self.sim.my_player_id.unwrap_or(0);
        let snapshot = self.sim.current_snapshot.as_ref()?;
        let me = snapshot.players.iter().find(|player| player.id == my_id);
        let other = snapshot.players.iter().find(|player| player.id == owner);
        let is_betrayer = other.is_some_and(|player| player.can_retaliate);
        let me_can_retaliate = me.is_some_and(|player| player.can_retaliate);
        let is_teammate = me
            .zip(other)
            .is_some_and(|(me, other)| me.team.is_some() && me.team == other.team);
        let team_betrayal_enabled = self.sim.config.game_mode == "Teams"
            && self
                .sim
                .engine
                .as_ref()
                .is_some_and(|engine| engine.campaign_unlocks.is_none());
        let is_allied = me.is_some_and(|player| player.alliances.contains(&owner) && !is_betrayer);
        Some(MapTarget {
            owner,
            is_land,
            my_id,
            is_allied,
            is_teammate,
            is_betrayer,
            me_can_retaliate,
            team_betrayal_enabled,
            alliance_state: engine.alliance_action_state(my_id, owner),
        })
    }

    fn can_attack(&self, tile_idx: u32, target_owner: u16) -> bool {
        let Some(renderer) = self.gfx.map_renderer.as_ref() else {
            return false;
        };
        let my_id = self.sim.my_player_id.unwrap_or(0);
        let Some(border_tiles) = self
            .sim
            .engine
            .as_ref()
            .and_then(|engine| engine.state.player(my_id))
            .map(|player| &player.border_tiles)
        else {
            return false;
        };
        renderer
            .terrain
            .get(tile_idx as usize)
            .is_some_and(|terrain| terrain & 0x80 != 0)
            && shares_land_border(
                &renderer.owners,
                &renderer.terrain,
                self.sim.map_w,
                self.sim.map_h,
                my_id,
                target_owner,
                border_tiles,
            )
    }

    fn tile_coords(&self, tile_idx: u32) -> Option<(i32, i32)> {
        if self.sim.map_w == 0 || tile_idx >= self.sim.map_w.checked_mul(self.sim.map_h)? {
            return None;
        }
        Some((
            (tile_idx % self.sim.map_w) as i32,
            (tile_idx / self.sim.map_w) as i32,
        ))
    }

    fn add_click_marker(&mut self, col: i32, row: i32) {
        self.ui.click_markers.push(crate::app::ClickMarker {
            world_x: col as f32 + 0.5,
            world_y: row as f32 + 0.5,
            origin_world: None,
            start_time: web_time::Instant::now(),
            kind: crate::app::ClickMarkerKind::Generic,
        });
    }

    fn add_action_feedback(&mut self, text: impl Into<String>) {
        self.add_map_feedback(action_notice(&text.into()));
    }

    fn add_map_feedback(&mut self, text: crate::ui::UiText) {
        let position = self
            .input
            .map_context_menu
            .map(|menu| [menu.x, menu.y])
            .unwrap_or([
                self.input.last_mouse_x as f32,
                self.input.last_mouse_y as f32,
            ]);
        self.ui.app.hud_state.push_map_feedback(text, position);
        self.sfx.play_action_error(web_time::Instant::now());
    }

    pub(crate) fn clear_placement(&mut self) {
        self.clear_placement_inner(true);
    }

    fn clear_placement_inner(&mut self, emit_exit_sfx: bool) {
        if self
            .ui
            .app
            .hud_state
            .building_placement
            .is_some_and(|p| p.pending)
        {
            return;
        }
        if self.ui.app.hud_state.building_placement.is_some() {
            self.input.camera_focus_target = None;
            self.input.touch_pan_residual = (0.0, 0.0);
            self.input.target_zoom = self.input.camera_zoom;
            if emit_exit_sfx {
                self.sfx.play_building_mode(2);
            }
        }
        self.ui.app.hud_state.building_placement = None;
        self.ui.app.hud_state.selected_nuke_kind = None;
        self.input.building_drag = None;
    }

    pub(crate) fn select_building_kind(&mut self, kind: sow_core::game::BuildingKind) {
        self.select_building_kind_in_city(kind, None);
    }

    pub(crate) fn select_district_kind(
        &mut self,
        kind: sow_core::game::BuildingKind,
        city_id: u64,
    ) {
        if kind == sow_core::game::BuildingKind::City {
            return;
        }
        self.select_building_kind_in_city(kind, Some(city_id));
    }

    fn select_building_kind_in_city(
        &mut self,
        kind: sow_core::game::BuildingKind,
        city_id: Option<u64>,
    ) {
        if !kind.is_enabled() {
            return;
        }
        if self.ui.observing
            || self.ui.tutorial_camera_only
            || self.ui.app.phase != crate::ClientPhase::Playing
            || self.ui.app.hud_state.sync_state.is_some()
            || self
                .ui
                .app
                .hud_state
                .pending_building_confirmation()
                .is_some()
            || !self
                .sim
                .current_snapshot
                .as_ref()
                .is_some_and(|s| matches!(s.phase, sow_core::game::GamePhase::Playing))
        {
            return;
        }
        if self.campaign_building_max_level(kind) < 1 {
            self.add_map_feedback(crate::ui::UiText::new("hud.campaign_unlock_required"));
            return;
        }
        if self
            .ui
            .app
            .hud_state
            .building_placement
            .is_some_and(|p| p.kind == kind && p.city_id == city_id)
        {
            self.clear_placement();
            return;
        }
        // Keep the preview for tutorial steps that teach placement.
        let automatic = city_id.is_some()
            && self.ui.app.settings_state.auto_place_districts
            && !(self.ui.tutorial_active && self.net.is_offline)
            && self
                .sim
                .engine
                .as_ref()
                .is_some_and(|engine| !engine.legacy_building_rules);
        if !automatic && let Some(shortfall) = self.building_gold_shortfall(kind) {
            self.add_map_feedback(shortfall);
            return;
        }
        let my_id = self.sim.my_player_id.unwrap_or(0);
        let (map_w, map_h) = (self.sim.map_w, self.sim.map_h);
        if map_w == 0 || map_h == 0 {
            return;
        }
        let city_center = city_id.and_then(|cid| {
            self.sim.current_snapshot.as_ref().and_then(|snap| {
                snap.buildings
                    .iter()
                    .find(|b| {
                        b.id == cid
                            && b.owner_id == my_id
                            && b.kind == sow_core::game::BuildingKind::City
                            && b.active_level() > 0
                    })
                    .map(|b| {
                        let x = (b.tile_idx % map_w) as i32;
                        let y = (b.tile_idx / map_w) as i32;
                        let radius = sow_core::building::city_construction_radius(
                            b.active_level(),
                            &self.sim.config,
                        ) as i32;
                        (x, y, (x - radius, y - radius, x + radius, y + radius))
                    })
            })
        });
        if city_id.is_some() && city_center.is_none() {
            self.add_map_feedback(crate::ui::UiText::new("hud.action_unavailable"));
            return;
        }
        let (origin_x, origin_y) = city_center.map(|(x, y, _)| (x, y)).unwrap_or_else(|| {
            let [ox, oy] = self
                .input
                .screen_to_world([self.input.screen_w * 0.5, self.input.screen_h * 0.45]);
            (ox as i32, oy as i32)
        });
        let tutorial_site = if self.ui.tutorial_active
            && self.ui.tutorial_campaign.is_boudica()
            && kind == sow_core::game::BuildingKind::City
        {
            self.sim
                .current_snapshot
                .as_ref()
                .filter(|snapshot| {
                    !snapshot
                        .buildings
                        .iter()
                        .any(|building| building.owner_id == my_id && building.kind == kind)
                })
                .and_then(|snapshot| {
                    let observation = &self.sim.tutorial_observation;
                    (self.sim.map_w > 0
                        && observation.guide_tick == snapshot.tick
                        && observation.guide_build_site_kind == Some(kind))
                    .then(|| {
                        observation
                            .guide_build_site_candidates
                            .iter()
                            .max_by_key(|candidate| (candidate.0, candidate.3 % self.sim.map_w))
                            .map(|candidate| candidate.3)
                    })
                    .flatten()
                })
        } else {
            None
        };
        let requested_x = origin_x.clamp(0, map_w as i32 - 1);
        let requested_y = origin_y.clamp(0, map_h as i32 - 1);
        let requested_tile = requested_y as u32 * map_w + requested_x as u32;
        let site = tutorial_site.or_else(|| {
            let bounds = city_center
                .map(|(_, _, bounds)| bounds)
                .or_else(|| self.visible_building_anchor_bounds(kind));
            bounds.and_then(|bounds| {
                self.nearest_building_site_in_bounds(kind, origin_x, origin_y, bounds, city_id)
            })
        });
        if automatic {
            let Some(tile_idx) = site else {
                self.add_map_feedback(crate::ui::UiText::new("hud.build_no_space"));
                return;
            };
            if let Some(shortfall) = self.building_gold_shortfall_at(kind, Some(tile_idx)) {
                self.add_map_feedback(shortfall);
                return;
            }
            self.clear_placement_inner(false);
            let order = crate::ui::hud::state::BuildingPlacement {
                kind,
                tile_idx,
                city_id,
                pending: true,
            };
            let tick = self
                .sim
                .current_snapshot
                .as_ref()
                .map_or(0, |snapshot| snapshot.tick);
            let reply_ticks = (3_000.0 / self.sim.config.tick_rate_ms.max(1.0)).ceil() as u64;
            self.ui.app.hud_state.automatic_district_order = Some((order, tick + reply_ticks));
            if !self.send_building_placement(order)
                && self.ui.app.hud_state.automatic_district_order.is_some()
            {
                self.finish_building_confirmation(false);
            }
            return;
        }
        let tile = site.unwrap_or(requested_tile);
        let was_building_mode = self.ui.app.hud_state.building_placement.is_some();
        self.input.key_pan_up = false;
        self.input.key_pan_down = false;
        self.input.key_pan_left = false;
        self.input.key_pan_right = false;
        self.ui.app.hud_state.building_placement = Some(crate::ui::hud::state::BuildingPlacement {
            kind,
            tile_idx: tile,
            city_id,
            pending: false,
        });
        self.sfx.play_building_mode(u8::from(was_building_mode));
        self.ui.app.hud_state.selected_nuke_kind = None;
        self.input.building_drag = None;
        self.input.touch_pan_residual = (0.0, 0.0);
        self.input.camera_focus_target = None;
        self.input.camera_focus_waiting_for_input_release = false;
        self.close_map_context_menu();
        if crate::web_canvas::has_mobile_pointer() {
            let sf = crate::web_canvas::device_pixel_ratio() as f32;
            self.input.target_zoom =
                self.input
                    .target_zoom
                    .max(14.0 * sf)
                    .min(crate::camera_zoom_upper_bound(
                        self.input.screen_w,
                        self.input.screen_h,
                    ));
            let map_w = self.sim.map_w.max(1);
            let footprint =
                sow_core::building::BuildingFootprint::at(kind, tile % map_w, tile / map_w);
            let cx = footprint.left as f32 + footprint.width as f32 * 0.5;
            let cy = footprint.top as f32 + footprint.height as f32 * 0.5;
            self.input.camera_focus_target = Some((cx, cy));
        } else {
            self.input.target_zoom = self.input.camera_zoom;
        }
    }

    pub(crate) fn structure_touches_water(
        &self,
        kind: sow_core::game::BuildingKind,
        tile_idx: u32,
    ) -> bool {
        if let Some(engine) = self.sim.engine.as_ref() {
            let (w, h) = (engine.state.map.width, engine.state.map.height);
            if w == 0 || h == 0 {
                return false;
            }
            return sow_core::building::structure_footprint_touches_water(
                kind,
                tile_idx % w,
                tile_idx / w,
                w,
                h,
                |fx, fy| engine.state.map.terrain[(fy * w + fx) as usize].as_byte(),
            );
        }
        let Some(renderer) = self.gfx.map_renderer.as_ref() else {
            return false;
        };
        let (w, h) = (renderer.width, renderer.height);
        if w == 0 || h == 0 || renderer.terrain.len() < (w * h) as usize {
            return false;
        }
        sow_core::building::structure_footprint_touches_water(
            kind,
            tile_idx % w,
            tile_idx / w,
            w,
            h,
            |fx, fy| renderer.terrain[(fy * w + fx) as usize],
        )
    }

    pub(crate) fn build_or_upgrade_building(
        &mut self,
        tile_idx: u32,
        kind: sow_core::game::BuildingKind,
    ) {
        if self.ui.observing
            || self.ui.tutorial_camera_only
            || self.ui.app.phase != crate::ClientPhase::Playing
        {
            return;
        }
        let owner_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        let Some(snapshot) = self.sim.current_snapshot.as_ref() else {
            return;
        };
        if !matches!(snapshot.phase, sow_core::game::GamePhase::Playing) {
            return;
        }
        let existing = snapshot
            .buildings
            .iter()
            .find(|b| b.tile_idx == tile_idx && b.owner_id == owner_id && b.kind == kind);
        if existing
            .is_some_and(|building| building.under_construction || building.arsenal_build.is_some())
        {
            return;
        }
        let player_gold = snapshot
            .players
            .iter()
            .find(|p| p.id == owner_id)
            .map_or(0.0, |p| p.gold);
        if let Some(district) = existing {
            let next_level = district.active_level().saturating_add(1);
            if next_level > kind.max_level() || next_level > self.campaign_building_max_level(kind)
            {
                self.add_map_feedback(crate::ui::UiText::new("hud.campaign_unlock_required"));
                return;
            }
            let cost = self
                .sim
                .engine
                .as_ref()
                .and_then(|engine| engine.structure_upgrade_quote(district.id))
                .map_or_else(
                    || sow_core::building::cost::structure_upgrade_cost_gold(kind, next_level),
                    |(cost, _)| cost,
                );
            if !cost.is_finite() || player_gold < cost {
                self.add_map_feedback(
                    crate::ui::UiText::new("hud.need_gold")
                        .with("cost", crate::utils::format_number(cost)),
                );
                return;
            }
            self.send_intent(sow_core::protocol::GameplayIntent::UpgradeStructure {
                building_id: district.id,
            });
            return;
        }
        if self.campaign_building_max_level(kind) < 1 {
            self.add_map_feedback(crate::ui::UiText::new("hud.campaign_unlock_required"));
            return;
        }
        if kind == sow_core::game::BuildingKind::Port
            && !self.structure_touches_water(sow_core::game::BuildingKind::Port, tile_idx)
        {
            self.add_map_feedback(crate::ui::UiText::new("hud.fleet_no_water_access"));
            return;
        }
        if let Some(shortfall) = self.building_gold_shortfall_at(kind, Some(tile_idx)) {
            self.add_map_feedback(shortfall);
            return;
        }
        self.send_intent(sow_core::protocol::GameplayIntent::BuildStructure {
            kind,
            target_tile: tile_idx,
        });
    }

    pub(crate) fn queue_building_production(
        &mut self,
        building_id: u64,
        kind: sow_core::game::CityArsenalKind,
    ) {
        if self.ui.observing
            || self.ui.tutorial_camera_only
            || self.ui.app.phase != crate::ClientPhase::Playing
        {
            return;
        }
        match kind {
            sow_core::game::CityArsenalKind::Warship => {
                if !self.campaign_action_unlocked(sow_core::campaign::CampaignAction::Warship) {
                    self.add_map_feedback(crate::ui::UiText::new("hud.campaign_unlock_required"));
                    return;
                }
            }
            sow_core::game::CityArsenalKind::Nuke => {
                if !self.campaign_action_unlocked(sow_core::campaign::CampaignAction::Nuke) {
                    self.add_map_feedback(crate::ui::UiText::new("hud.campaign_unlock_required"));
                    return;
                }
            }
            sow_core::game::CityArsenalKind::AntiNuke => return,
        }
        let owner_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        let Some(snapshot) = self.sim.current_snapshot.as_ref() else {
            return;
        };
        if !matches!(snapshot.phase, sow_core::game::GamePhase::Playing) {
            return;
        }
        let Some(producer) = snapshot
            .buildings
            .iter()
            .find(|building| building.id == building_id && building.owner_id == owner_id)
        else {
            return;
        };
        let qualifies = match kind {
            sow_core::game::CityArsenalKind::Warship => {
                producer.kind == sow_core::game::BuildingKind::Port && producer.active_level() >= 1
            }
            sow_core::game::CityArsenalKind::Nuke | sow_core::game::CityArsenalKind::AntiNuke => {
                false
            }
        };
        if !qualifies {
            return;
        }
        let queue_len = producer.warship_queue.len().max(usize::from(
            producer
                .arsenal_build
                .is_some_and(|b| b.kind == sow_core::game::CityArsenalKind::Warship),
        ));
        if kind == sow_core::game::CityArsenalKind::Warship
            && queue_len >= sow_core::building::MAX_WARSHIP_QUEUE
        {
            self.add_map_feedback(crate::ui::UiText::new("hud.warship_queue_full"));
            return;
        }
        let Some(player) = snapshot.players.iter().find(|p| p.id == owner_id) else {
            return;
        };
        let queued_warships: u32 = snapshot
            .buildings
            .iter()
            .filter(|building| building.owner_id == owner_id)
            .map(|building| {
                building.warship_queue.len().max(usize::from(
                    building.arsenal_build.is_some_and(|build| {
                        build.kind == sow_core::game::CityArsenalKind::Warship
                    }),
                )) as u32
            })
            .sum();
        if kind == sow_core::game::CityArsenalKind::Warship
            && player.boats_in_use.saturating_add(queued_warships)
                >= player.boat_capacity.saturating_sub(
                    sow_core::warp_fleet::transport_slot_reserve(player.boat_capacity),
                )
        {
            self.add_map_feedback(crate::ui::UiText::new("hud.fleet_capacity_full"));
            return;
        }
        let owned_warships = if kind == sow_core::game::CityArsenalKind::Warship {
            (snapshot
                .fleets
                .iter()
                .filter(|f| {
                    f.owner_id == owner_id && f.unit_type == sow_core::game::UnitType::Warship
                })
                .count() as u32)
                .saturating_add(queued_warships)
        } else {
            0
        };
        let era_bonus = self
            .sim
            .engine
            .as_ref()
            .and_then(|engine| engine.state.player(owner_id))
            .map(|player| player.era_bonus)
            .unwrap_or_default();
        let cost = sow_core::building::city_arsenal_cost_gold(
            kind,
            owned_warships,
            player.leader,
            &era_bonus,
            &self.sim.config,
        );
        if !cost.is_finite() || player.gold < cost {
            self.add_map_feedback(
                crate::ui::UiText::new("hud.need_gold")
                    .with("cost", crate::utils::format_number(cost)),
            );
            return;
        }
        self.send_intent(sow_core::protocol::GameplayIntent::BuildingProduction {
            building_id,
            kind,
        });
    }

    pub(crate) fn queue_building_production_max(
        &mut self,
        building_id: u64,
        kind: sow_core::game::CityArsenalKind,
    ) {
        if kind != sow_core::game::CityArsenalKind::Warship {
            self.queue_building_production(building_id, kind);
            return;
        }
        if self.ui.observing
            || self.ui.app.phase != crate::ClientPhase::Playing
            || !self.campaign_action_unlocked(sow_core::campaign::CampaignAction::Warship)
        {
            return;
        }
        self.send_intent(sow_core::protocol::GameplayIntent::BuildingProductionMax {
            building_id,
            kind,
        });
    }

    pub(crate) fn cancel_warship_queue(&mut self, building_id: u64, index: u8) {
        if self.ui.observing || self.ui.app.phase != crate::ClientPhase::Playing {
            return;
        }
        self.send_intent(sow_core::protocol::GameplayIntent::CancelWarshipQueue {
            building_id,
            index,
        });
    }

    pub(crate) fn upgrade_building_by_id(&mut self, building_id: u64) -> bool {
        if self.ui.observing
            || self.ui.tutorial_camera_only
            || self.ui.app.phase != crate::ClientPhase::Playing
        {
            return false;
        }
        let owner_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        let Some(snapshot) = self.sim.current_snapshot.as_ref() else {
            return false;
        };
        if !matches!(snapshot.phase, sow_core::game::GamePhase::Playing) {
            return false;
        }
        let Some((kind, under_construction, arsenal_busy, next_level, tile_idx)) = snapshot
            .buildings
            .iter()
            .find(|b| b.id == building_id && b.owner_id == owner_id)
            .map(|b| {
                (
                    b.kind,
                    b.under_construction,
                    b.arsenal_build.is_some(),
                    b.level.max(b.upgrade_target_level).saturating_add(1),
                    b.tile_idx,
                )
            })
        else {
            return false;
        };
        if !kind.is_enabled() || under_construction || arsenal_busy {
            return false;
        }
        let city_cap = if kind.is_non_city() && self.sim.map_w > 0 {
            self.sim
                .engine
                .as_ref()
                .and_then(|engine| {
                    engine
                        .buildings
                        .iter()
                        .find(|sb| sb.id == building_id)
                        .map(|sb| engine.building_upgrade_level_cap(*sb))
                })
                .unwrap_or_else(|| {
                    let cities = sow_core::building::city_anchors_from_snapshots(
                        &snapshot.buildings,
                        self.sim.map_w,
                    );
                    sow_core::building::max_covering_city_level(
                        owner_id,
                        tile_idx % self.sim.map_w,
                        tile_idx / self.sim.map_w,
                        &cities,
                        &self.sim.config,
                    )
                    .min(kind.max_level())
                })
        } else {
            kind.max_level()
        };
        let cap = kind
            .max_level()
            .min(city_cap)
            .min(self.campaign_building_max_level(kind));
        if next_level > cap {
            return false;
        }
        let cost = self
            .sim
            .engine
            .as_ref()
            .and_then(|engine| engine.structure_upgrade_quote(building_id))
            .map_or_else(
                || sow_core::building::cost::structure_upgrade_cost_gold(kind, next_level),
                |(cost, _)| cost,
            );
        let gold = self.current_player_gold();
        if !cost.is_finite() || gold < cost {
            if cost.is_finite() {
                self.add_map_feedback(
                    crate::ui::UiText::new("hud.not_enough_gold")
                        .with("cost", crate::utils::format_number(cost))
                        .with("available", crate::utils::format_number(gold.floor())),
                );
            }
            return false;
        }
        self.send_intent(sow_core::protocol::GameplayIntent::UpgradeStructure { building_id })
    }

    pub(crate) fn upgrade_building_max_by_id(&mut self, building_id: u64) -> bool {
        if self.ui.observing
            || self.ui.tutorial_camera_only
            || self.ui.app.phase != crate::ClientPhase::Playing
        {
            return false;
        }
        let owner_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        let Some(snapshot) = self.sim.current_snapshot.as_ref() else {
            return false;
        };
        if !matches!(snapshot.phase, sow_core::game::GamePhase::Playing) {
            return false;
        }
        let Some(b) = snapshot
            .buildings
            .iter()
            .find(|b| b.id == building_id && b.owner_id == owner_id)
        else {
            return false;
        };
        if !b.kind.is_enabled() || b.under_construction || b.arsenal_build.is_some() {
            return false;
        }
        let gold = self.current_player_gold();
        let campaign_max = self.campaign_building_max_level(b.kind);
        let Some((target_level, cost, _)) = self.sim.engine.as_ref().and_then(|engine| {
            engine.max_affordable_upgrade_level(building_id, gold, campaign_max)
        }) else {
            return self.upgrade_building_by_id(building_id);
        };
        if !cost.is_finite() || gold + 1e-6 < cost {
            return false;
        }
        self.send_intent(sow_core::protocol::GameplayIntent::UpgradeStructureTo {
            building_id,
            target_level,
        })
    }

    /// What "Upgrade all" would do now: a City's range (`Some(city)`) or the whole metropolis,
    /// priced by the same engine planner the intent runs.
    pub(crate) fn plan_upgrade_all(
        &self,
        city_id: Option<u64>,
    ) -> sow_core::intent::upgrade_all::UpgradeAllPlan {
        let Some(engine) = self.sim.engine.as_ref() else {
            return Default::default();
        };
        let owner_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        let scope = city_id.map_or(
            sow_core::intent::upgrade_all::UpgradeScope::All,
            sow_core::intent::upgrade_all::UpgradeScope::City,
        );
        engine.plan_upgrade_all(
            owner_id,
            scope,
            self.current_player_gold().max(0.0),
            &sow_core::game::BuildingKind::max_level,
        )
    }

    /// Sends one `UpgradeAll` intent for a City's range (`Some(city)`) or everything owned,
    /// when the current gold buys at least one level.
    pub(crate) fn upgrade_all(&mut self, city_id: Option<u64>) -> bool {
        if self.ui.observing
            || self.ui.tutorial_camera_only
            || self.ui.app.phase != crate::ClientPhase::Playing
            || self.plan_upgrade_all(city_id).steps.is_empty()
        {
            return false;
        }
        self.send_intent(sow_core::protocol::GameplayIntent::UpgradeAll { city_id })
    }

    pub(crate) fn select_next_city(&mut self, reverse: bool) -> bool {
        if self.ui.observing
            || self.ui.tutorial_camera_only
            || self.ui.app.phase != crate::ClientPhase::Playing
            || self.sim.map_w == 0
        {
            return false;
        }
        let owner_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        let Some(snapshot) = self.sim.current_snapshot.as_ref() else {
            return false;
        };
        if !matches!(snapshot.phase, sow_core::game::GamePhase::Playing) {
            return false;
        }
        let mut cities: Vec<(u64, u32)> = snapshot
            .buildings
            .iter()
            .filter(|b| b.owner_id == owner_id && b.kind == sow_core::game::BuildingKind::City)
            .map(|b| (b.id, b.tile_idx))
            .collect();
        if cities.is_empty() {
            return false;
        }
        cities.sort_unstable_by_key(|(id, _)| *id);
        let open_city_idx = self
            .input
            .map_context_menu
            .filter(|menu| menu.view == MapContextMenuView::BuildingDetails)
            .and_then(|menu| cities.iter().position(|(_, tile)| *tile == menu.tile_idx));
        let last_city_idx = self
            .input
            .last_selected_city_id
            .and_then(|id| cities.iter().position(|(cid, _)| *cid == id));
        let next_idx = super::hud_rules::next_city_cycle_index(
            cities.len(),
            open_city_idx.or(last_city_idx),
            reverse,
        );
        let (city_id, city_tile) = cities[next_idx];
        self.clear_placement_inner(false);
        let [wx, wy] = crate::render::world::overlays::building_world_center(
            sow_core::game::BuildingKind::City,
            city_tile,
            self.sim.map_w,
        );
        self.focus_camera_on_world(wx, wy, self.input.camera_zoom.max(10.0));
        self.open_city_panel_by_id(city_id);
        true
    }

    pub(crate) fn player_nuclear_unlocked(&self, player_id: u16) -> [bool; 3] {
        let campaign_ok = self.campaign_action_unlocked(sow_core::campaign::CampaignAction::Nuke);
        if !campaign_ok || player_id == 0 {
            return [false; 3];
        }
        if let Some(engine) = self.sim.engine.as_ref() {
            return [
                engine.player_has_nuclear_capability(player_id, sow_core::game::NukeKind::AtomBomb),
                engine.player_has_nuclear_capability(
                    player_id,
                    sow_core::game::NukeKind::HydrogenBomb,
                ),
                engine.player_has_nuclear_capability(player_id, sow_core::game::NukeKind::MIRV),
            ];
        }
        let Some(snapshot) = self.sim.current_snapshot.as_ref() else {
            return [false; 3];
        };
        super::hud_rules::nuclear_unlocked_for_buildings(
            campaign_ok,
            false,
            player_id,
            snapshot
                .buildings
                .iter()
                .map(|b| (b.owner_id, b.kind, b.active_level())),
        )
    }

    pub(crate) fn select_nuke_kind(&mut self, kind: sow_core::game::NukeKind) {
        if self
            .ui
            .app
            .hud_state
            .building_placement
            .is_some_and(|p| p.pending)
        {
            return;
        }
        if self.ui.observing
            || self.ui.app.phase != crate::ClientPhase::Playing
            || !self.sim.current_snapshot.as_ref().is_some_and(|snapshot| {
                matches!(snapshot.phase, sow_core::game::GamePhase::Playing)
            })
        {
            return;
        }
        if !self.campaign_action_unlocked(sow_core::campaign::CampaignAction::Nuke) {
            self.add_map_feedback(crate::ui::UiText::new("hud.campaign_unlock_required"));
            return;
        }
        let owner_id = self
            .sim
            .my_player_id
            .unwrap_or(self.ui.app.hud_state.my_player_id);
        let nuke_slot = match kind {
            sow_core::game::NukeKind::AtomBomb => 0,
            sow_core::game::NukeKind::HydrogenBomb => 1,
            sow_core::game::NukeKind::MIRV => 2,
        };
        if !self.player_nuclear_unlocked(owner_id)[nuke_slot] {
            self.add_map_feedback(crate::ui::UiText::new(self.nuclear_city_requirement_key()));
            return;
        }
        let cost = self.sim.engine.as_ref().map_or_else(
            || kind.gold_cost(0),
            |engine| engine.nuclear_price(owner_id, kind),
        );
        let Some(player) = self
            .sim
            .current_snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.players.iter().find(|player| player.id == owner_id))
        else {
            return;
        };
        if !player.nuke_available {
            self.add_map_feedback(crate::ui::UiText::new("hud.nuke_no_charges"));
            return;
        }
        if !cost.is_finite() || cost < 0.0 || player.gold < cost {
            self.add_map_feedback(
                crate::ui::UiText::new("hud.not_enough_gold")
                    .with("cost", crate::utils::format_number(cost.ceil()))
                    .with(
                        "available",
                        crate::utils::format_number(player.gold.floor()),
                    ),
            );
            return;
        }
        if self.ui.app.hud_state.building_placement.is_some() {
            self.clear_placement_inner(false);
        }
        let selected = &mut self.ui.app.hud_state.selected_nuke_kind;
        *selected = (*selected != Some(kind)).then_some(kind);
        self.ui.app.hud_state.building_placement = None;
        if let Some(armed) = self.ui.app.hud_state.selected_nuke_kind {
            self.sfx
                .play_nuke_armed(crate::app::audio::nuke_kind_level(armed));
            self.close_map_context_menu();
        }
    }
}

fn action_notice(message: &str) -> crate::ui::UiText {
    use crate::ui::UiText;

    let message = message.trim();
    if let Some(cost) = message
        .strip_prefix("Need ")
        .and_then(|value| value.strip_suffix(" gold."))
    {
        return UiText::new("hud.need_gold").with("cost", cost);
    }
    match message {
        "No action is available here." | "Action unavailable here." => {
            UiText::new("hud.action_unavailable")
        }
        "Alliance renewal is already pending." => UiText::new("hud.alliance_renewal_pending"),
        "Alliance request already pending." => UiText::new("hud.alliance_request_pending"),
        "Build inside your own land." => UiText::new("hud.build_owned_land"),
        "Structures go on land, not water." => UiText::new("hud.build_land"),
        "No space nearby!" => UiText::new("hud.build_no_space"),
        _ => UiText::new("hud.action_unavailable"),
    }
}

fn shares_land_border(
    owners: &[u16],
    terrain: &[u8],
    map_w: u32,
    map_h: u32,
    my_id: u16,
    target_owner: u16,
    border_tiles: &sow_core::bitset::DenseBitSet,
) -> bool {
    if my_id == 0 || my_id == target_owner || map_w == 0 {
        return false;
    }
    let width = map_w as i32;
    let height = map_h as i32;
    for raw_idx in border_tiles.ones() {
        if raw_idx / map_w >= map_h || owners.get(raw_idx as usize).copied() != Some(my_id) {
            continue;
        }
        let col = (raw_idx % map_w) as i32;
        let row = (raw_idx / map_w) as i32;
        for (dc, dr) in LAND_BORDER_NEIGHBORS {
            let neighbor_col = col + dc;
            let neighbor_row = row + dr;
            if neighbor_col < 0
                || neighbor_col >= width
                || neighbor_row < 0
                || neighbor_row >= height
            {
                continue;
            }
            let neighbor = (neighbor_row * width + neighbor_col) as usize;
            if owners.get(neighbor).copied() == Some(target_owner)
                && terrain.get(neighbor).is_some_and(|value| value & 0x80 != 0)
            {
                return true;
            }
        }
    }
    false
}
