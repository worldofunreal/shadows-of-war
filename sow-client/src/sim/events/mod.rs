mod elimination;

fn ability_is_visible_to_player(owner_id: u16, affected: &[u16], my_id: u16) -> bool {
    my_id != 0 && (owner_id == my_id || affected.contains(&my_id))
}

fn naval_color(snap: &SimSnapshot, owner_id: u16) -> Option<[f32; 3]> {
    snap.players.iter().find(|p| p.id == owner_id).map(|p| {
        sow_core::player::player_territory_rgb(
            p.player_type,
            p.team,
            p.color,
            p.is_campaign_faction,
        )
    })
}

const NAVAL_FX_COLOR: [f32; 3] = [0.13, 0.83, 0.94];

use crate::app::streaks::Milestone;
use crate::app::{
    CascadeIcon, DeathNameplateAnimation, DeathNameplateReward, RoutineFeedback, SowApp,
    StreakCategory, WorldFeedback, WorldImpact,
};
use crate::render::world::blasts::launch::{Splash, waterline};
use sow_core::game::UnitType;
use sow_core::game::{BuildingKind, ProjectileKind};
use sow_core::protocol::SimSnapshot;
use sow_render::text::NameplateStatusSprite;
use std::collections::BTreeMap;
use web_time::Instant;

#[derive(Default)]
struct StreakBatch {
    count: u32,
    world: [f32; 2],
    icon: Option<CascadeIcon>,
    /// Waits this long so the callout lands after the effect it celebrates.
    delay_secs: f32,
}

impl StreakBatch {
    fn record(&mut self, world: [f32; 2], icon: CascadeIcon) {
        self.count = self.count.saturating_add(1);
        self.world = world;
        self.icon = Some(icon);
    }
}

struct Celebration {
    category: StreakCategory,
    hit: Milestone,
    world: [f32; 2],
    icon: CascadeIcon,
    delay: f32,
    bonus: Option<u32>,
}

impl Celebration {
    fn consider(self, best: &mut Option<Self>, ui: &crate::app::UiState, now: Instant) {
        if best.as_ref().is_none_or(|old| self.hit.step > old.hit.step)
            && ui
                .combat_streaks
                .can_celebrate(self.category, self.hit.step, now)
        {
            *best = Some(self);
        }
    }
}

#[derive(Clone, Copy)]
struct Capture {
    kind: BuildingKind,
    level: u8,
    tile: u32,
}

#[derive(Default)]
struct CaptureBatch {
    count: u32,
    best: Option<Capture>,
    mixed: bool,
}

impl Capture {
    fn world(self, width: u32) -> [f32; 2] {
        [
            (self.tile % width) as f32 + 0.5,
            (self.tile / width) as f32 + 0.5,
        ]
    }

    fn prefer(self, best: &mut Option<Self>) {
        let rank = |c: Self| (crate::app::structure_capture_priority(c.kind), c.level);
        if best.is_none_or(|old| rank(self) > rank(old)) {
            *best = Some(self);
        }
    }
}

// The previous snapshot contains the projectiles that just hit, in detonation order.
// Each MIRV releases its warheads together from its split tile. Count only its first
// actual impact, even when the other impacts arrive many ticks later or VFX are off.
fn salvo_hit(
    previous: &SimSnapshot,
    owner: u16,
    cursor: &mut usize,
    credited: &mut Vec<(u64, u32)>,
    max_path: u32,
) -> Option<((u64, u32), bool)> {
    while let Some(p) = previous.projectiles.get(*cursor) {
        *cursor += 1;
        let speed = usize::from(p.steps_per_tick).max(1);
        if p.owner_id != owner
            || p.kind != (ProjectileKind::Nuke { level: 4 })
            || p.path_cursor + speed < p.path.len()
        {
            continue;
        }
        let split = (
            previous.tick.saturating_sub((p.path_cursor / speed) as u64),
            p.src_tile,
        );
        if credited.contains(&split) {
            return Some((split, false));
        }
        credited.retain(|&(tick, _)| previous.tick.saturating_sub(tick) <= u64::from(max_path));
        credited.push(split);
        return Some((split, true));
    }
    None
}

impl SowApp {
    /// The Era whose weapon rides on `player`'s attack fire (docs/attack-themes.md).
    pub(crate) fn weapon_era(&self, player: u16) -> sow_core::era::Era {
        /// "Player's Era" in the `vfx_weapon_era` options.
        const OWN_ERA: u8 = 9;
        let forced = crate::theme::dev_config::DevConfig::with(|dev| dev.vfx_weapon_era) as u8;
        if forced != OWN_ERA {
            // Off shows the fire alone, like Ancient.
            return forced
                .checked_sub(1)
                .and_then(sow_core::era::Era::from_index)
                .unwrap_or(sow_core::era::Era::Ancient);
        }
        self.sim
            .engine
            .as_ref()
            .and_then(|engine| engine.eras.player(player))
            .map_or(sow_core::era::Era::Ancient, |cards| cards.era())
    }

    /// An encirclement you made or suffered: the ring closes in fire and the pocket changes
    /// colour as the fire crosses it (docs/annex-vfx.md).
    fn close_ring(
        &mut self,
        capture: &sow_core::game::TileCaptureSummary,
        snap: &SimSnapshot,
        vfx_blasts: bool,
        now: web_time::Instant,
    ) {
        if !vfx_blasts || self.ui.app.settings_state.reduced_motion || self.sim.map_w == 0 {
            return;
        }
        let home = snap
            .players
            .iter()
            .find(|p| p.id == capture.new_owner && (p.centroid_x != 0.0 || p.centroid_y != 0.0))
            .map(|p| [p.centroid_x, p.centroid_y]);
        let era = self.weapon_era(capture.new_owner);
        let wave = self.ui.blast_scene.spawn_annex(
            &snap.dirty_tiles,
            capture.new_owner,
            capture.last_y * self.sim.map_w + capture.last_x,
            self.sim.map_w,
            home,
            era,
            now,
        );
        if let Some(renderer) = self.gfx.map_renderer.as_mut() {
            renderer.stage_capture_wave(wave);
        }
    }

    pub(crate) fn process_tick_events(
        &mut self,
        events: Vec<sow_core::game::GameEvent>,
        snap: &SimSnapshot,
        my_id: u16,
    ) -> crate::player_progress::SessionDefeats {
        let mut turn_defeats = crate::player_progress::SessionDefeats::default();
        let mut captured_tiles: BTreeMap<u16, (u32, f32, f32)> = BTreeMap::new();
        let mut naval_sinks = StreakBatch::default();
        let mut nuclear_detonations = StreakBatch::default();
        let mut building_upgrades = StreakBatch::default();
        let mut captures_by_owner = BTreeMap::<u16, CaptureBatch>::new();
        let mut landing = None;
        let mut mirv_cursor = 0;
        let mut nuclear_salvo = None;
        let mut pending_cloud = None;
        let mut transport_landings = StreakBatch::default();
        let mut best_captured = None;
        let now_instant = Instant::now();
        let map_w = self.sim.map_w.max(1);
        let vfx_blasts = crate::theme::dev_config::DevConfig::with(|dev| dev.vfx_blasts);
        self.sfx.sync_server_phase(&snap.phase);
        self.sfx.begin_tick();
        for event in events {
            if let Some(capture) = event.tile_capture_summary() {
                // A transport arrival alone can be a refund on our own shore. The
                // matching tile transfer distinguishes a successful hostile landing.
                if landing.take() == Some((capture.last_x, capture.last_y))
                    && capture.new_owner == my_id
                    && capture.previous_owner != 0
                    && capture.previous_owner != my_id
                {
                    transport_landings.record(
                        [capture.last_x as f32 + 0.5, capture.last_y as f32 + 0.5],
                        CascadeIcon::Status(NameplateStatusSprite::Boat),
                    );
                }
                if my_id != 0 && capture.new_owner == my_id && capture.previous_owner != my_id {
                    let captured = captured_tiles.entry(capture.previous_owner).or_insert((
                        0,
                        capture.last_x as f32 + 0.5,
                        capture.last_y as f32 + 0.5,
                    ));
                    captured.0 = captured.0.saturating_add(capture.tile_count);
                    captured.1 = capture.last_x as f32 + 0.5;
                    captured.2 = capture.last_y as f32 + 0.5;
                }
                // Only an encirclement hands over more than one tile in a single event.
                if capture.tile_count > 1
                    && my_id != 0
                    && (capture.new_owner == my_id || capture.previous_owner == my_id)
                {
                    self.close_ring(&capture, snap, vfx_blasts, now_instant);
                }
                continue;
            }
            match event {
                sow_core::game::GameEvent::ResourceTransferred {
                    sender_id,
                    receiver_id,
                    troops,
                    ..
                } => {
                    self.ui
                        .nameplates
                        .animate_troop_change(receiver_id, troops, now_instant);
                    if my_id != 0 {
                        if receiver_id == my_id {
                            self.sfx.play_resource_transfer(
                                now_instant,
                                crate::app::audio::ResourceSoundKind::Received,
                            );
                        } else if sender_id == my_id {
                            self.sfx.play_resource_transfer(
                                now_instant,
                                crate::app::audio::ResourceSoundKind::Sent,
                            );
                        }
                    }
                }
                sow_core::game::GameEvent::ResourceRequestSubmitted {
                    proposer_id,
                    target_id,
                    ..
                } => {
                    if my_id != 0 && (proposer_id == my_id || target_id == my_id) {
                        self.sfx.play_resource_transfer(
                            now_instant,
                            crate::app::audio::ResourceSoundKind::Requested,
                        );
                    }
                }
                sow_core::game::GameEvent::ResourceRequestRejected { requester_id, .. }
                | sow_core::game::GameEvent::ResourceTransferRejected {
                    sender_id: requester_id,
                    ..
                } => {
                    if my_id != 0 && requester_id == my_id {
                        self.sfx.play_resource_transfer(
                            now_instant,
                            crate::app::audio::ResourceSoundKind::Rejected,
                        );
                    }
                }
                sow_core::game::GameEvent::HelpCallSubmitted { caller_id } => {
                    if my_id != 0 && caller_id != my_id {
                        self.sfx.play_resource_transfer(
                            now_instant,
                            crate::app::audio::ResourceSoundKind::HelpCall,
                        );
                    }
                }
                sow_core::game::GameEvent::TransportShipLanded { owner_id, x, y } => {
                    self.show_ambient_naval_impact(snap, owner_id, x, y, now_instant);
                    landing = (my_id != 0 && owner_id == my_id).then_some((x, y));
                    let tile_idx = (y * map_w + x) as usize;
                    let landed_on_me = my_id != 0
                        && self
                            .gfx
                            .map_renderer
                            .as_ref()
                            .and_then(|mr| mr.owners.get(tile_idx).copied())
                            == Some(my_id);
                    if my_id != 0 && (owner_id == my_id || landed_on_me) {
                        if vfx_blasts
                            && !self.ui.app.settings_state.reduced_motion
                            && let Some(engine) = self.sim.engine.as_ref()
                        {
                            self.ui.blast_scene.spawn_splash(
                                Splash::BoatIn,
                                waterline(&engine.state.map, y * map_w + x),
                                now_instant,
                            );
                        }
                        self.sfx.play_transport_landed(
                            now_instant,
                            self.spatial_sound_params(x as f32 + 0.5, y as f32 + 0.5),
                        );
                    }
                }
                sow_core::game::GameEvent::AirdropStatus {
                    owner_id,
                    target_owner,
                    target_tile,
                    status,
                } if my_id != 0 && (my_id == owner_id || my_id == target_owner) => {
                    use sow_core::game::AirdropStatus;
                    let key = match status {
                        AirdropStatus::Incoming if my_id == target_owner => "hud.airdrop_incoming",
                        AirdropStatus::Incoming => "hud.airdrop_launched",
                        AirdropStatus::Landed => "hud.airdrop_landed",
                        AirdropStatus::Canceled => "hud.airdrop_canceled",
                        AirdropStatus::Rejected => "hud.airdrop_invalid",
                    };
                    let width = self.sim.map_w.max(1);
                    let text = crate::ui::UiText::new(key)
                        .with("x", (target_tile % width).to_string())
                        .with("y", (target_tile / width).to_string());
                    self.ui.app.hud_state.push_notification_for_players(
                        text.clone(),
                        [Some(owner_id), (target_owner != 0).then_some(target_owner)],
                        4,
                        None,
                        false,
                    );
                    if status == AirdropStatus::Incoming {
                        self.ui.app.hud_state.push_map_feedback(
                            text,
                            self.input.world_to_screen([
                                (target_tile % width) as f32 + 0.5,
                                (target_tile / width) as f32 + 0.5,
                            ]),
                        );
                    }
                }
                sow_core::game::GameEvent::NavalActionRejected { player_id, reason } => {
                    if player_id != my_id || my_id == 0 {
                        continue;
                    }
                    // Literal keys: the publisher validates every UiText key against the catalog.
                    let text = match reason {
                        sow_core::game::NavalActionFailure::InvalidTarget
                        | sow_core::game::NavalActionFailure::TargetNotWater => {
                            crate::ui::UiText::new("hud.fleet_invalid_target")
                        }
                        sow_core::game::NavalActionFailure::NoPort => {
                            crate::ui::UiText::new("hud.fleet_no_water_access")
                        }
                        sow_core::game::NavalActionFailure::NoConnectedPort
                        | sow_core::game::NavalActionFailure::NoWaterPath => {
                            crate::ui::UiText::new("hud.fleet_no_water_path")
                        }
                        sow_core::game::NavalActionFailure::CapacityFull => {
                            crate::ui::UiText::new("hud.fleet_capacity_full")
                        }
                        sow_core::game::NavalActionFailure::QueueFull => {
                            crate::ui::UiText::new("hud.warship_queue_full")
                        }
                        sow_core::game::NavalActionFailure::InsufficientGold => {
                            let available = snap
                                .players
                                .iter()
                                .find(|player| player.id == my_id)
                                .map_or(0.0, |player| player.gold);
                            let owned_warships = snap
                                .fleets
                                .iter()
                                .filter(|fleet| {
                                    fleet.owner_id == my_id
                                        && fleet.unit_type == sow_core::game::UnitType::Warship
                                })
                                .count() as u32;
                            crate::ui::UiText::new("hud.not_enough_gold")
                                .with(
                                    "cost",
                                    crate::utils::format_number(
                                        sow_core::game::UnitType::Warship
                                            .gold_cost_with_owned_count_for_leader(
                                                owned_warships,
                                                snap.players
                                                    .iter()
                                                    .find(|player| player.id == my_id)
                                                    .map_or(
                                                        sow_core::player::Leader::default(),
                                                        |player| player.leader,
                                                    ),
                                            )
                                            .ceil(),
                                    ),
                                )
                                .with("available", crate::utils::format_number(available.floor()))
                        }
                        sow_core::game::NavalActionFailure::CampaignLocked => {
                            crate::ui::UiText::new("hud.campaign_unlock_required")
                        }
                    };
                    self.ui.app.hud_state.push_notification_for_players(
                        text,
                        [Some(my_id), None],
                        3,
                        None,
                        false,
                    );
                    self.sfx.play_action_error(now_instant);
                }
                sow_core::game::GameEvent::NuclearActionRejected {
                    player_id,
                    reason,
                    cost,
                } => {
                    if player_id != my_id || my_id == 0 {
                        continue;
                    }
                    let text = match reason {
                        sow_core::game::NuclearActionFailure::CityRequirement => {
                            crate::ui::UiText::new(self.nuclear_city_requirement_key())
                        }
                        sow_core::game::NuclearActionFailure::NoReadySilo => {
                            crate::ui::UiText::new("hud.nuke_no_charges")
                        }
                        sow_core::game::NuclearActionFailure::InsufficientGold => {
                            let available = snap
                                .players
                                .iter()
                                .find(|player| player.id == my_id)
                                .map_or(0.0, |player| player.gold);
                            crate::ui::UiText::new("hud.not_enough_gold")
                                .with("cost", crate::utils::format_number(cost.ceil()))
                                .with("available", crate::utils::format_number(available.floor()))
                        }
                    };
                    self.ui.app.hud_state.push_notification_for_players(
                        text,
                        [Some(my_id), None],
                        3,
                        None,
                        false,
                    );
                    self.sfx.play_action_error(now_instant);
                }
                sow_core::game::GameEvent::WarshipSpawned {
                    owner_id,
                    fleet_id,
                    tile,
                } if my_id != 0 && owner_id == my_id => {
                    let (x, y) =
                        crate::render::world::movers::tile_to_world(tile, self.sim.map_w.max(1));
                    if vfx_blasts && !self.ui.app.settings_state.reduced_motion {
                        self.ui.mover_scene.hull_born(fleet_id, now_instant);
                        self.ui
                            .blast_scene
                            .spawn_splash(Splash::Warship, [x, y], now_instant);
                    }
                    self.ui.app.hud_state.push_warship_launch(fleet_id);
                    self.sfx
                        .play_warship_spawned(now_instant, self.spatial_sound_params(x, y));
                }
                sow_core::game::GameEvent::NavalShot { owner_id, tile, .. } => {
                    if my_id != 0 && owner_id == my_id {
                        let x = tile % map_w;
                        let y = tile / map_w;
                        self.sfx.play_naval_shot(
                            now_instant,
                            (u32::from(owner_id) << 16) ^ tile,
                            self.spatial_sound_params(x as f32 + 0.5, y as f32 + 0.5),
                        );
                    }
                }
                sow_core::game::GameEvent::NavalImpact {
                    owner_id,
                    target_owner,
                    tile,
                    target_type,
                    troops_lost,
                    sunk,
                    captured,
                    ..
                } => {
                    let x = tile % map_w;
                    let y = tile / map_w;
                    let world = [x as f32 + 0.5, y as f32 + 0.5];
                    let won = my_id != 0 && owner_id == my_id;
                    let involved = won || (my_id != 0 && target_owner == my_id);
                    if won
                        && target_owner != my_id
                        && sunk
                        && matches!(target_type, UnitType::Warship | UnitType::TransportShip)
                    {
                        naval_sinks.record(world, CascadeIcon::Status(NameplateStatusSprite::Boat));
                    }
                    let ambient = (!involved || !(sunk || captured))
                        && self.show_ambient_naval_impact(snap, owner_id, x, y, now_instant);
                    if sunk && vfx_blasts && (involved || ambient) {
                        let victim_rgb = naval_color(snap, target_owner)
                            .or_else(|| naval_color(snap, owner_id))
                            .unwrap_or(NAVAL_FX_COLOR);
                        self.ui.blast_scene.spawn_entity_death(
                            world[0],
                            world[1],
                            tile,
                            owner_id,
                            victim_rgb,
                            3.0,
                            now_instant,
                        );
                    }
                    let new_receipt = if involved && (sunk || captured) {
                        self.show_naval_outcome(
                            snap,
                            target_owner,
                            target_type,
                            world,
                            won,
                            captured,
                            troops_lost,
                            now_instant,
                        )
                    } else {
                        false
                    };
                    if involved {
                        let spatial = self.spatial_sound_params(world[0], world[1]);
                        if captured {
                            self.sfx
                                .play_trade_captured(now_instant, won, new_receipt, spatial);
                        } else {
                            self.sfx.play_naval_impact(
                                now_instant,
                                sunk,
                                won && sunk,
                                new_receipt,
                                (u32::from(owner_id) << 16) ^ tile,
                                spatial,
                            );
                        }
                    }
                }
                sow_core::game::GameEvent::TradeShipCaptured {
                    owner_id,
                    target_owner,
                    tile,
                    ..
                } => {
                    if my_id != 0 && (owner_id == my_id || target_owner == my_id) {
                        let map_w = self.sim.map_w.max(1);
                        let wx = (tile % map_w) as f32 + 0.5;
                        let wy = (tile / map_w) as f32 + 0.5;
                        let new_receipt = self.show_naval_outcome(
                            snap,
                            target_owner,
                            UnitType::TradeShip,
                            [wx, wy],
                            owner_id == my_id,
                            true,
                            0.0,
                            now_instant,
                        );
                        self.sfx.play_trade_captured(
                            now_instant,
                            owner_id == my_id,
                            new_receipt,
                            self.spatial_sound_params(wx, wy),
                        );
                    }
                }
                sow_core::game::GameEvent::TradeShipDelivered {
                    owner_id,
                    tile,
                    gold,
                    ..
                }
                | sow_core::game::GameEvent::LandTradeDelivered {
                    owner_id,
                    tile,
                    gold,
                } => {
                    if my_id != 0 && owner_id == my_id && gold.is_finite() && gold > 0.0 {
                        // Payouts coalesce spatially under a live cap; only the coin sound is paced by the queue.
                        let map_w = self.sim.map_w.max(1);
                        let world = [(tile % map_w) as f32 + 0.5, (tile / map_w) as f32 + 0.5];
                        self.ui.push_trade_payout(world, gold, now_instant);
                        self.ui.routine_feedback.submit(
                            RoutineFeedback::Trade {
                                tile,
                                gold,
                                from_cart: matches!(
                                    event,
                                    sow_core::game::GameEvent::LandTradeDelivered { .. }
                                ),
                            },
                            now_instant,
                        );
                    }
                }
                sow_core::game::GameEvent::TroopsReturned {
                    owner_id,
                    tile_x,
                    tile_y,
                    returned,
                    lost,
                    mitigated,
                } => {
                    if my_id != 0 && owner_id == my_id && returned.is_finite() && returned >= 1.0 {
                        let penalized = lost > 0.0 && !mitigated;
                        let avatar = sow_core::player::avatar_identity_for_player_id(
                            &snap.players,
                            owner_id,
                        );
                        self.ui.push_troop_return(
                            returned,
                            penalized,
                            avatar,
                            [tile_x as f32 + 0.5, tile_y as f32 + 0.5],
                            now_instant,
                        );
                    }
                }
                sow_core::game::GameEvent::AbilityTriggered {
                    owner_id,
                    tile,
                    affected,
                } => {
                    if !ability_is_visible_to_player(owner_id, &affected, my_id) {
                        continue;
                    }
                    let Some(owner) = snap.players.iter().find(|player| player.id == owner_id)
                    else {
                        continue;
                    };
                    if let Some((x, y)) = tile {
                        if let Some(renderer) = self.gfx.map_renderer.as_mut() {
                            renderer.flash_ability_tile(x, y);
                        }
                        let color = sow_core::player::player_territory_rgb(
                            owner.player_type,
                            owner.team,
                            owner.color,
                            owner.is_campaign_faction,
                        );
                        self.ui.push_world_feedback(
                            WorldFeedback::Impact(WorldImpact {
                                tile_x: x,
                                tile_y: y,
                                color,
                                cue_color: Some(crate::app::ability_cue_rgb(
                                    owner.leader.ability().cue(),
                                )),
                                start_time: now_instant,
                            }),
                            now_instant,
                        );
                    }
                    self.ui.app.hud_state.push_ability_notice(
                        owner_id,
                        my_id,
                        owner.leader,
                        now_instant,
                    );
                    let ability_spatial = tile
                        .map(|(x, y)| self.spatial_sound_params(x as f32 + 0.5, y as f32 + 0.5));
                    self.sfx.play_hero_ability(
                        now_instant,
                        owner_id,
                        crate::app::audio::ability_cue_code(owner.leader.ability().cue()),
                        ability_spatial,
                    );
                }
                sow_core::game::GameEvent::PlayerEliminated {
                    player_id,
                    conqueror_id,
                    gold_bounty,
                    elimination_x,
                    elimination_y,
                    assists,
                    by_nuke,
                } => {
                    self.handle_player_eliminated(
                        snap,
                        my_id,
                        now_instant,
                        &mut turn_defeats,
                        &elimination::EliminationEventInfo {
                            player_id,
                            conqueror_id,
                            pos: (elimination_x, elimination_y),
                            gold_bounty,
                            assists: &assists,
                            by_nuke,
                        },
                    );
                    if conqueror_id == my_id && my_id != 0 {
                        self.ui
                            .trigger_viewport_alert(crate::app::ViewportAlertKind::ConquerPlayer);
                    }
                }
                sow_core::game::GameEvent::AllianceRequestLifecycle {
                    proposer_id,
                    target_id,
                    status,
                } => {
                    if proposer_id != my_id || my_id == 0 {
                        continue;
                    }
                    use sow_core::game::AllianceRequestStatus;
                    let key = match status {
                        AllianceRequestStatus::Submitted => "hud.alliance_request_sent",
                        AllianceRequestStatus::Rejected => "hud.alliance_request_rejected",
                        AllianceRequestStatus::Expired => "hud.alliance_request_expired",
                    };
                    let target_name = snap
                        .players
                        .iter()
                        .find(|player| player.id == target_id)
                        .map(|player| {
                            sow_core::player::display_name(
                                player.id,
                                &player.name,
                                player.player_type,
                            )
                        })
                        .unwrap_or_else(|| format!("Player {target_id}"));
                    self.ui.app.hud_state.push_notification_for_players(
                        crate::ui::UiText::new(key).with("name", target_name),
                        [Some(proposer_id), Some(target_id)],
                        4,
                        None,
                        false,
                    );
                    if status != AllianceRequestStatus::Submitted {
                        self.sfx.play_alliance_ended(now_instant);
                    }
                }
                sow_core::game::GameEvent::StructureCaptured {
                    kind,
                    new_owner,
                    old_owner,
                    tile_idx,
                    level,
                    ..
                } => {
                    if my_id == 0 || new_owner != my_id {
                        continue;
                    }
                    let capture = Capture {
                        kind,
                        level,
                        tile: tile_idx,
                    };
                    if old_owner != 0 && old_owner != my_id {
                        let batch = captures_by_owner.entry(old_owner).or_default();
                        batch.count += 1;
                        batch.mixed |= batch.best.is_some_and(|old| old.kind != kind);
                        capture.prefer(&mut batch.best);
                        capture.prefer(&mut best_captured);
                    } else if self.sim.config.tutorial {
                        capture.prefer(&mut best_captured);
                    }
                }
                sow_core::game::GameEvent::StructureReady { id, tile_idx, .. }
                | sow_core::game::GameEvent::StructureUpgraded { id, tile_idx, .. } => {
                    // Buildings are sorted by id. A queued level may already be building
                    // by the end of the tick, so read its completing level from the prior snapshot.
                    let instant =
                        matches!(event, sow_core::game::GameEvent::StructureUpgraded { .. });
                    let buildings = if instant {
                        &snap.buildings
                    } else if let Some(previous) = &self.sim.current_snapshot {
                        &previous.buildings
                    } else {
                        continue;
                    };
                    if my_id != 0
                        && let Ok(index) = buildings.binary_search_by_key(&id, |b| b.id)
                    {
                        let b = &buildings[index];
                        if b.owner_id == my_id && b.level > 1 && b.under_construction != instant {
                            building_upgrades.record(
                                [
                                    (tile_idx % map_w) as f32 + 0.5,
                                    (tile_idx / map_w) as f32 + 0.5,
                                ],
                                CascadeIcon::Status(NameplateStatusSprite::UpgradeSparkle),
                            );
                        }
                    }
                }
                sow_core::game::GameEvent::NukeDetonated {
                    tile_x,
                    tile_y,
                    inner_radius,
                    outer_radius,
                    owner_id,
                } => {
                    let reduced_motion = self.ui.app.settings_state.reduced_motion;
                    let expand_dur = sow_render::crater_expand_duration(
                        inner_radius,
                        reduced_motion || !vfx_blasts,
                    );
                    if expand_dur > 0.0
                        && let Some(ref mut mr) = self.gfx.map_renderer
                    {
                        mr.enqueue_crater_reveal(
                            tile_x,
                            tile_y,
                            inner_radius,
                            expand_dur,
                            now_instant,
                        );
                    }
                    if vfx_blasts {
                        let sf = (crate::web_canvas::device_pixel_ratio() as f32).max(1.0);
                        self.ui.blast_scene.spawn_nuke_detonation(
                            tile_x,
                            tile_y,
                            inner_radius,
                            outer_radius,
                            owner_id,
                            self.sim.map_w,
                            expand_dur,
                            now_instant,
                            reduced_motion,
                            (
                                self.input.camera_x,
                                self.input.camera_y,
                                self.input.camera_zoom,
                            ),
                            (self.input.screen_w, self.input.screen_h),
                            sf,
                        );
                    }
                    if my_id != 0 && owner_id == my_id {
                        use crate::render::world::blasts::NukeBomb;
                        let (salvo, first) = if NukeBomb::from_radii(inner_radius, outer_radius)
                            == NukeBomb::MirvWarhead
                        {
                            let Some(previous) = self.sim.current_snapshot.as_ref() else {
                                continue;
                            };
                            let Some((split, first)) = salvo_hit(
                                previous,
                                my_id,
                                &mut mirv_cursor,
                                &mut self.ui.combat_streaks.mirv_splits,
                                map_w.max(self.sim.map_h),
                            ) else {
                                continue;
                            };
                            (Some(split), first)
                        } else {
                            (None, true)
                        };
                        if !first
                            && (!vfx_blasts
                                || (salvo != nuclear_salvo
                                    && salvo != self.ui.combat_streaks.pending_salvo))
                        {
                            continue;
                        }
                        // The ovation waits for the cloud to settle and sits above it (a MIRV
                        // salvo's shared cloud once its blast is drawn).
                        let epicenter = [tile_x as f32 + 0.5, tile_y as f32 + 0.5];
                        let (world, delay) = if vfx_blasts {
                            self.ui.blast_scene.nuke_callout(
                                epicenter,
                                inner_radius,
                                outer_radius,
                                owner_id,
                                now_instant,
                            )
                        } else {
                            crate::render::world::blasts::nuke_callout_anchor(
                                epicenter,
                                inner_radius,
                                outer_radius,
                            )
                        };
                        if first {
                            nuclear_salvo = salvo;
                            nuclear_detonations.record(
                                world,
                                CascadeIcon::Status(NameplateStatusSprite::Radiation),
                            );
                        } else if salvo == nuclear_salvo {
                            nuclear_detonations.world = world;
                        } else {
                            pending_cloud = Some((world, delay));
                            continue;
                        }
                        nuclear_detonations.delay_secs = nuclear_detonations.delay_secs.max(delay);
                    }
                }
                sow_core::game::GameEvent::FleetNuked {
                    fleet_id,
                    owner_id,
                    target_owner,
                    unit_type,
                    tile,
                    ..
                } => {
                    if vfx_blasts {
                        self.ui.blast_scene.push_pending_nuked_fleet(fleet_id);
                    }
                    if my_id != 0
                        && owner_id == my_id
                        && target_owner != my_id
                        && matches!(unit_type, UnitType::Warship | UnitType::TransportShip)
                    {
                        let (wx, wy) = crate::render::world::movers::tile_to_world(tile, map_w);
                        naval_sinks
                            .record([wx, wy], CascadeIcon::Status(NameplateStatusSprite::Boat));
                    }
                }
                sow_core::game::GameEvent::TacticalSurge {
                    player_id,
                    tile_x,
                    tile_y,
                    bonus_troops,
                    chain_step,
                } => {
                    if player_id == my_id && my_id != 0 {
                        let wx = tile_x as f32 + 0.5;
                        let wy = tile_y as f32 + 0.5;
                        self.ui.push_cascade_callout(
                            [wx, wy],
                            || {
                                let amount = crate::utils::format_number(bonus_troops as f64);
                                if chain_step >= 2 {
                                    format!("+{amount} x{chain_step}")
                                } else {
                                    format!("+{amount}")
                                }
                            },
                            Some(chain_step),
                            crate::app::CascadeCalloutKind::Surge,
                            Some(crate::app::CascadeIcon::Status(
                                sow_render::text::NameplateStatusSprite::Troops,
                            )),
                            18.0,
                            now_instant,
                        );
                    }
                }
                _ => {}
            }
        }
        if let Some(hold) = self.ui.blast_scene.nuke_text_hold(now_instant) {
            self.ui.hold_nuke_deaths(now_instant, hold);
        }
        // Later warheads move the cloud. Re-anchor a waiting title once per tick,
        // without replaying a sound, rolling new copy or moving visible text.
        if let Some((world, delay)) = pending_cloud {
            for notice in &mut self.ui.world_feedback {
                if let WorldFeedback::Callout(c) = notice
                    && c.streak_category == Some(StreakCategory::NuclearDetonation)
                    && c.start_time > now_instant
                {
                    c.world = world;
                    c.start_time = c
                        .start_time
                        .max(now_instant + web_time::Duration::from_secs_f32(delay));
                    break;
                }
            }
        }
        // Count every front, but only put the most significant achievement on screen.
        let mut winner = None;
        for (owner, batch) in captures_by_owner {
            let Some(capture) = batch.best else { continue };
            let category = StreakCategory::BuildingCapture;
            if let Some(hit) = self.ui.combat_streaks.record_captures(
                owner,
                batch.count,
                (!batch.mixed).then_some(capture.kind),
                now_instant,
            ) {
                Celebration {
                    category,
                    hit,
                    world: capture.world(map_w),
                    icon: CascadeIcon::Building(capture.kind),
                    delay: 0.0,
                    bonus: self
                        .sim
                        .config
                        .tutorial
                        .then_some(u32::from(capture.level.max(1)) * 120),
                }
                .consider(&mut winner, &self.ui, now_instant);
            }
        }
        for (category, batch) in [
            (StreakCategory::NuclearDetonation, nuclear_detonations),
            (StreakCategory::TransportLanding, transport_landings),
            (StreakCategory::NavalSink, naval_sinks),
            (StreakCategory::BuildingUpgrade, building_upgrades),
        ] {
            let Some(icon) = batch.icon else { continue };
            if let Some(hit) =
                self.ui
                    .combat_streaks
                    .record_activity(category, 0, batch.count, now_instant)
            {
                Celebration {
                    category,
                    hit,
                    world: batch.world,
                    icon,
                    delay: batch.delay_secs,
                    bonus: None,
                }
                .consider(&mut winner, &self.ui, now_instant);
            }
        }
        let mut celebrated = None;
        if let Some(c) = winner {
            let staged = self.ui.push_streak_callout(
                c.category,
                c.hit,
                c.bonus,
                c.world,
                c.icon,
                now_instant + web_time::Duration::from_secs_f32(c.delay),
                now_instant,
            );
            if staged {
                celebrated = Some(c.category);
                if c.category == StreakCategory::NuclearDetonation {
                    self.ui.combat_streaks.pending_salvo = nuclear_salvo;
                }
            }
        }
        if let Some(capture) = best_captured {
            let tutorial = self.sim.config.tutorial;
            let opening = self.ui.combat_streaks.begins_capture_burst(now_instant);
            if (tutorial && celebrated != Some(StreakCategory::BuildingCapture))
                || (opening && celebrated.is_none())
            {
                self.ui.push_cascade_callout(
                    capture.world(map_w),
                    || {
                        if tutorial {
                            format!(
                                "+{}",
                                crate::utils::format_number(
                                    f64::from(capture.level.max(1)) * 120.0
                                )
                            )
                        } else {
                            "CAPTURED".to_string()
                        }
                    },
                    None,
                    crate::app::CascadeCalloutKind::Capture,
                    Some(CascadeIcon::Building(capture.kind)),
                    18.0,
                    now_instant,
                );
            }
        }
        for (target_owner, (tiles, wx, wy)) in captured_tiles {
            self.ui
                .nameplates
                .trigger_attack_damage(target_owner, now_instant);
            self.ui
                .record_territory_advance(target_owner, tiles, wx, wy, now_instant);
        }
        self.sfx.flush_tick(now_instant);
        turn_defeats
    }

    fn show_ambient_naval_impact(
        &mut self,
        snap: &SimSnapshot,
        owner_id: u16,
        x: u32,
        y: u32,
        now: web_time::Instant,
    ) -> bool {
        if self.ui.naval_fx_left == 0 || self.ui.app.settings_state.reduced_motion {
            return false;
        }
        let [sx, sy] = self.input.world_to_screen([x as f32 + 0.5, y as f32 + 0.5]);
        let margin = (8.0 * self.input.camera_zoom).max(72.0);
        if sx < -margin
            || sx > self.input.screen_w + margin
            || sy < -margin
            || sy > self.input.screen_h + margin
        {
            return false;
        }
        // Catch-up ticks share this budget. Resolve colors and geometry only after admission.
        self.ui.naval_fx_left -= 1;
        self.ui.push_world_feedback(
            WorldFeedback::Impact(WorldImpact {
                tile_x: x,
                tile_y: y,
                color: naval_color(snap, owner_id).unwrap_or(NAVAL_FX_COLOR),
                cue_color: None,
                start_time: now,
            }),
            now,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn show_naval_outcome(
        &mut self,
        snap: &SimSnapshot,
        target_owner: u16,
        target_type: UnitType,
        world: [f32; 2],
        won: bool,
        captured: bool,
        troops_lost: f64,
        now: web_time::Instant,
    ) -> bool {
        let mut animation = DeathNameplateAnimation::new(
            target_owner,
            snap.players.iter().find(|p| p.id == target_owner),
            world,
            if captured {
                NameplateStatusSprite::Boat
            } else {
                NameplateStatusSprite::Death
            },
            true,
            now,
        );
        if troops_lost.is_finite() && troops_lost > 0.0 {
            animation.casualties = Some(format!("-{}", crate::utils::format_number(troops_lost)));
        }
        if won {
            animation.reward = Some(DeathNameplateReward {
                amount: target_type.naval_bounty_gold(),
                is_assist: false,
            });
        }
        self.ui.push_death_feedback(animation, now)
    }
}
