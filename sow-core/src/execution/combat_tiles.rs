use crate::bitset::DenseBitSet;
use crate::building::BuildingGrid;
use crate::diplomacy::is_traitor_active;
use crate::engine::SowEngine;
use crate::execution::{AttackExecution, PrioritizedTile, RETREAT_PENALTY_VS_PLAYER};
use crate::game::{GameEvent, GamePhase, GameState, TerritoryChange};
use crate::game_config::max_tiles_cap_for_troops;
use crate::geo_entities::{Ability, LossWhen, Side, Source, Target};
use crate::map::TerrainType;
use crate::rng::{NextIntExt, stable_tile_sample};
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashSet};

const CAPTURE_COST_VARIATION_SALT: u64 = 0xA076_1D64_78BD_642F;
const CAPTURE_COST_VARIATION: f64 = 0.10;
const NEUTRAL_CAPTURE_SPEED_MULTIPLIER: f64 = 6.0;
const FINISHING_TILES_AT_START: u32 = 8;
const FINISHING_TILES_MAX: u32 = 80;
/// The front never counts fewer tiles than this against a player, so a narrow contact is not slower.
const MIN_PLAYER_FRONT: f64 = 25.0;
const FINISHING_TILES_MAX_COUNT: usize = FINISHING_TILES_MAX as usize;

type PendingFrontier = crate::fast_hash::FxHashMap<(u32, u32), PrioritizedTile>;

fn index_pending_frontier(execution: &mut AttackExecution, pending: &mut PendingFrontier) {
    let len = execution.to_conquer.len();
    // Don't clear a huge table on every small front after a large one.
    if pending.capacity() > len.saturating_mul(4).max(64) {
        *pending = PendingFrontier::default();
    } else {
        pending.clear();
    }
    pending.reserve(len);
    for tile in execution.to_conquer.iter().copied() {
        pending
            .entry((tile.x, tile.y))
            .and_modify(|current| *current = std::cmp::max(*current, tile))
            .or_insert(tile);
    }
    if pending.len() != execution.to_conquer.len() {
        execution.to_conquer = BinaryHeap::from(pending.values().copied().collect::<Vec<_>>());
    }
}

fn push_pending_tile(
    pending: &mut PendingFrontier,
    heap: &mut BinaryHeap<PrioritizedTile>,
    tile: PrioritizedTile,
) {
    match pending.entry((tile.x, tile.y)) {
        std::collections::hash_map::Entry::Vacant(entry) => {
            entry.insert(tile);
            heap.push(tile);
        }
        std::collections::hash_map::Entry::Occupied(mut entry) if tile > *entry.get() => {
            entry.insert(tile);
            heap.push(tile);
        }
        std::collections::hash_map::Entry::Occupied(_) => {}
    }
}

fn compact_pending_frontier(heap: &mut BinaryHeap<PrioritizedTile>, pending: &PendingFrontier) {
    if heap.len() > pending.len() {
        *heap = BinaryHeap::from(
            heap.iter()
                .copied()
                .filter(|tile| pending.get(&(tile.x, tile.y)) == Some(tile))
                .collect::<Vec<_>>(),
        );
    }
}
const ENCLOSURE_IMMEDIATE_TILE_THRESHOLD: u32 = 100;
const ENCLOSURE_CHECK_INTERVAL_TICKS: u64 = 10;

#[derive(Clone, Copy)]
struct FinishingForce {
    victim_id: u16,
    owner_id: u16,
    attack_id: u64,
    troops: f64,
    active_contact: bool,
}

struct BorderCluster {
    tiles: Vec<u32>,
    bounds: [u32; 4],
}

fn finishing_tile_threshold(tick: u64, tick_rate_ms: f32) -> u32 {
    let tick_rate_ms = if tick_rate_ms.is_finite() && tick_rate_ms > 0.0 {
        f64::from(tick_rate_ms)
    } else {
        1.0
    };
    let elapsed_ms = tick as f64 * tick_rate_ms;
    if elapsed_ms >= 300_000.0 {
        FINISHING_TILES_MAX
    } else {
        let increase = FINISHING_TILES_MAX - FINISHING_TILES_AT_START;
        FINISHING_TILES_AT_START + (f64::from(increase) * elapsed_ms / 300_000.0).floor() as u32
    }
}

fn can_finish_attack_pair(state: &GameState, attacker_id: u16, victim_id: u16) -> bool {
    if victim_id == 0 || attacker_id == victim_id {
        return false;
    }
    let (Some(attacker), Some(victim)) = (state.player(attacker_id), state.player(victim_id))
    else {
        return false;
    };
    attacker.alive
        && victim.alive
        && !attacker.alliances.contains(&victim_id)
        && !victim.alliances.contains(&attacker_id)
        && !(attacker.team.is_some() && attacker.team == victim.team)
}

fn has_valid_finishing_contact(
    state: &GameState,
    attack: &AttackExecution,
    tile: &PrioritizedTile,
) -> bool {
    attack.troops.is_finite()
        && attack.troops > 0.0
        && !attack.retreating
        && can_finish_attack_pair(state, attack.owner_id, attack.target_owner)
        && state.map.owner_id(tile.x, tile.y) == attack.target_owner
        && matches!(
            state.map.terrain_type(tile.x, tile.y),
            TerrainType::Land | TerrainType::Highland | TerrainType::Mountain
        )
        && state
            .map
            .is_adjacent_to_player(tile.x, tile.y, attack.owner_id)
}

pub(crate) fn finish_protected_by_campaign(
    victim_id: u16,
    held_target: Option<u16>,
    pre_defeat_targets: &std::collections::HashSet<u16>,
    pre_defeat_pending: Option<u16>,
) -> bool {
    held_target == Some(victim_id)
        || SowEngine::pre_defeat_watches(pre_defeat_targets, pre_defeat_pending, victim_id)
}

fn finishing_tile_quotas(participants: &[(u16, f64)], tile_count: usize) -> Vec<(u16, usize)> {
    if participants.is_empty() || tile_count == 0 {
        return Vec::new();
    }
    let max_weight = participants
        .iter()
        .map(|(_, weight)| *weight)
        .fold(0.0_f64, f64::max);
    if !max_weight.is_finite() || max_weight <= 0.0 {
        return Vec::new();
    }
    let normalized_total: f64 = participants
        .iter()
        .map(|(_, weight)| *weight / max_weight)
        .sum();
    if !normalized_total.is_finite() || normalized_total <= 0.0 {
        return Vec::new();
    }

    let mut quotas: Vec<(u16, usize, f64)> = participants
        .iter()
        .map(|&(owner_id, weight)| {
            let exact = tile_count as f64 * (weight / max_weight) / normalized_total;
            let quota = exact.floor() as usize;
            (owner_id, quota, exact - quota as f64)
        })
        .collect();
    let assigned: usize = quotas.iter().map(|(_, quota, _)| *quota).sum();
    if assigned > tile_count {
        return Vec::new();
    }
    let mut remainder_order: Vec<usize> = (0..quotas.len()).collect();
    remainder_order.sort_unstable_by(|&first, &second| {
        quotas[second]
            .2
            .total_cmp(&quotas[first].2)
            .then_with(|| quotas[first].0.cmp(&quotas[second].0))
    });
    for index in remainder_order.into_iter().take(tile_count - assigned) {
        quotas[index].1 += 1;
    }
    quotas.sort_unstable_by_key(|(owner_id, _, _)| *owner_id);
    quotas
        .into_iter()
        .map(|(owner_id, quota, _)| (owner_id, quota))
        .collect()
}

#[inline]
fn terrain_capture_speed(terrain: TerrainType) -> f64 {
    match terrain {
        TerrainType::Land => 16.5,
        TerrainType::Highland => 20.0,
        TerrainType::Mountain => 25.0,
        _ => 16.5,
    }
}

#[inline]
fn terrain_loss_multiplier(terrain: TerrainType, config: &crate::game_config::GameConfig) -> f64 {
    match terrain {
        TerrainType::Land => 1.0,
        TerrainType::Highland => config.terrain_multiplier_highland,
        TerrainType::Mountain => config.terrain_multiplier_mountain,
        _ => 1.0,
    }
}

/// Defender troops per attacking troop at or below which an attack stops getting cheaper.
const CHEAPEST_DEFENDER_RATIO: f64 = 0.6;
/// Defender troops per attacking troop at which the loss stops rising.
const COSTLIEST_DEFENDER_RATIO: f64 = 2.0;
/// Extra attacker loss per defender troop on each of its tiles. OpenFront's 0.0039 over its
/// 0.463 base, scaled by its ~25x denser troops per tile: a small full army makes each tile
/// cost about 4x, a large spread one about 1.5x.
const ATTACKER_LOSS_PER_DEFENDER_DENSITY: f64 = 0.21;

/// How much the defender's army at home raises the attacker's loss per tile.
/// Troops already sent in attacks or boats have left the defender's total.
/// Equal armies on thinly held land cost the base loss.
fn defender_army_loss_multiplier(
    defender_troops: f64,
    defender_tiles: u32,
    attack_troops: f64,
) -> f64 {
    let defender_troops = defender_troops.max(0.0);
    let ratio = defender_troops / attack_troops.max(1.0);
    let density = defender_troops / f64::from(defender_tiles.max(1));
    ratio.clamp(CHEAPEST_DEFENDER_RATIO, COSTLIEST_DEFENDER_RATIO)
        * (1.0 + ATTACKER_LOSS_PER_DEFENDER_DENSITY * density)
}

fn occupied_land_share(state: &GameState) -> f64 {
    if state.total_land_tiles == 0 {
        return 0.0;
    }

    let occupied_tiles: u64 = state
        .players
        .iter()
        .map(|player| u64::from(player.tile_count))
        .sum();
    (occupied_tiles as f64 / f64::from(state.total_land_tiles)).clamp(0.0, 1.0)
}

fn neutral_expansion_pacing_multiplier(occupied_share: f64) -> f64 {
    let occupied_share = if occupied_share.is_finite() {
        occupied_share.clamp(0.0, 1.0)
    } else {
        0.0
    };

    if occupied_share <= 0.50 {
        1.00
    } else if occupied_share < 0.90 {
        1.00 + (occupied_share - 0.50) / (0.90 - 0.50) * (1.15 - 1.00)
    } else {
        1.15
    }
}

fn attack_pacing_multiplier(
    target_owner: u16,
    neutral_pacing: f64,
    neutral_capture_speed_multiplier: f64,
) -> f64 {
    if target_owner == 0 {
        neutral_pacing * neutral_capture_speed_multiplier
    } else {
        1.0
    }
}

/// Scales PvP tile budget from 1x at 1k troops to 1.25x at 100M, rising smoothly in between.
fn pvp_troop_speed_multiplier(effective_troops: f64) -> f64 {
    const START_TROOPS: f64 = 1_000.0;
    const CAP_MULTIPLIER: f64 = 1.25;
    const EXPONENT: f64 = 0.019382002601611284; // 1.25x over 100,000x troop growth.

    if !effective_troops.is_finite() || effective_troops <= START_TROOPS {
        return 1.0;
    }
    libm::pow(effective_troops / START_TROOPS, EXPONENT).min(CAP_MULTIPLIER)
}

/// Small defenders fall faster: 2x at 200 tiles or fewer, easing to 1x at 2,000 tiles.
/// Applied after the troop cap, so a small army still benefits.
fn small_defender_multiplier(defender_tiles: u32) -> f64 {
    const FULL_BONUS_TILES: f64 = 200.0;
    const NO_BONUS_TILES: f64 = 2_000.0;
    const MAX_MULTIPLIER: f64 = 2.0;
    let t = ((f64::from(defender_tiles) - FULL_BONUS_TILES) / (NO_BONUS_TILES - FULL_BONUS_TILES))
        .clamp(0.0, 1.0);
    MAX_MULTIPLIER - (MAX_MULTIPLIER - 1.0) * t
}

/// Accelerates late-game PvP resolution once the attacker controls over 15% of map land,
/// ramping linearly to 1.35x at 50%+ land control.
fn endgame_conquest_multiplier(state: &GameState, owner_id: u16) -> f64 {
    if state.total_land_tiles == 0 {
        return 1.0;
    }
    let Some(player) = state.player(owner_id) else {
        return 1.0;
    };
    let share = (f64::from(player.tile_count) / f64::from(state.total_land_tiles)).clamp(0.0, 1.0);
    if share <= 0.15 {
        1.0
    } else if share >= 0.50 {
        1.35
    } else {
        1.0 + ((share - 0.15) / (0.50 - 0.15)) * 0.35
    }
}

/// Whether an army is empowered by an outnumbered or return-campaign situation.
/// Shared by the strength formula and the player snapshot, so the visual and the
/// combat can never disagree.
/// `army` is the troops this attack sends, so an attack that is itself outnumbered
/// is judged by its own numbers, not by what the attacker keeps at home.
pub(crate) fn empowered_attack_applies(
    state: &GameState,
    attacker: u16,
    target: u16,
    army: f64,
) -> bool {
    let Some(p) = state.player(attacker) else {
        return false;
    };
    let outnumbered = matches!(
        p.leader.ability(),
        Ability::AttackStrength {
            against: Target::Outnumbering,
            ..
        }
    ) && target != 0
        && state
            .player(target)
            .is_some_and(|rival| rival.troops > army);
    outnumbered || return_campaign_multiplier(state, attacker, target) > 1.0
}

/// Whether `target` describes `subject` (0 = neutral land) for an action by `actor`
/// that sends `army` troops. `actor` is the hero's player: the attacker for attack
/// strength and conquest, and the defender whose land a retreat leaves for the
/// retreat penalty.
pub(crate) fn target_applies(
    state: &GameState,
    actor: u16,
    subject: u16,
    army: f64,
    target: Target,
) -> bool {
    use crate::player::{Player, PlayerType};
    let owner = state.player(subject);
    let compared = |pick: fn(&Player) -> f64, more: bool| match (owner, state.player(actor)) {
        (Some(theirs), Some(mine)) if subject != 0 => {
            if more {
                pick(theirs) > pick(mine)
            } else {
                pick(theirs) < pick(mine)
            }
        }
        _ => false,
    };
    // Whether the subject is shown as the same people as the hero's player (None without both).
    let same_people = || match (owner, state.player(actor)) {
        (Some(theirs), Some(mine)) if subject != 0 => Some(theirs.realm() == mine.realm()),
        _ => None,
    };
    match target {
        Target::Anyone => true,
        Target::Neutral => subject == 0,
        Target::OtherPlayer => subject != 0,
        Target::Human => owner.is_some_and(|t| t.player_type == PlayerType::Human),
        Target::Tribe => owner.is_some_and(|t| t.player_type == PlayerType::Bot),
        Target::Nation => owner.is_some_and(|t| t.player_type == PlayerType::Nation),
        Target::ActiveTraitor => owner.is_some_and(|t| is_traitor_active(t, state.tick as u32)),
        Target::Outnumbering => subject != 0 && owner.is_some_and(|rival| rival.troops > army),
        Target::Outnumbered => subject != 0 && owner.is_some_and(|rival| rival.troops < army),
        Target::Larger => compared(|p| f64::from(p.tile_count), true),
        Target::Smaller => compared(|p| f64::from(p.tile_count), false),
        Target::Richer => compared(|p| p.gold, true),
        Target::Poorer => compared(|p| p.gold, false),
        Target::Kin => subject != actor && same_people() == Some(true),
        Target::Foreign => same_people() == Some(false),
    }
}

/// The product of `multiplier` over the targets that describe `subject`. A hero has
/// one targeted ability, so only that ability's target changes the product.
pub(crate) fn targeted_multiplier(
    state: &GameState,
    actor: u16,
    subject: u16,
    army: f64,
    multiplier: impl Fn(Target) -> f64,
) -> f64 {
    Target::ALL
        .into_iter()
        .filter(|&target| target_applies(state, actor, subject, army, target))
        .map(multiplier)
        .product()
}

/// Shows an attack's hero ability when it applies to this attack's target. Called
/// once when the attack launches, so the banner marks the attack, not each tile.
pub(crate) fn announce_attack_abilities(
    state: &mut GameState,
    attacker: u16,
    target: u16,
    army: f64,
    tile: Option<(u32, u32)>,
) {
    let Some(ability) = state.player(attacker).map(|p| p.leader.ability()) else {
        return;
    };
    let applies = match ability {
        Ability::AttackStrength { against, .. } | Ability::ConquestSpeed { against, .. } => {
            target_applies(state, attacker, target, army, against)
        }
        Ability::ReturnCampaign { .. } => return_campaign_multiplier(state, attacker, target) > 1.0,
        _ => false,
    };
    if applies {
        state.announce_leader_ability_to(attacker, &[target], tile);
    }
}

/// How much each of `attacker`'s troops counts against `target` (0 = neutral land)
/// from hero abilities and, against players, era cards. The only owner: tile combat and
/// attack clashes both use it.
pub fn attack_strength(state: &GameState, attacker: u16, target: u16, army: f64) -> f64 {
    let Some(p) = state.player(attacker) else {
        return 1.0;
    };
    // Era policies: attack against players (more against tribes), strength on neutral land.
    let era_cards = match state.player(target) {
        _ if target == 0 => p.era_bonus.neutral_strength,
        Some(t) if t.player_type == crate::player::PlayerType::Bot => {
            p.era_bonus.attack * p.era_bonus.tribe_attack
        }
        _ => p.era_bonus.attack,
    };
    targeted_multiplier(state, attacker, target, army, |t| {
        p.leader.attack_strength_multiplier(t)
    }) * return_campaign_multiplier(state, attacker, target)
        * era_cards
}

fn return_campaign_multiplier(state: &GameState, attacker: u16, target: u16) -> f64 {
    match state.player(attacker) {
        Some(p)
            if p.return_campaign.is_some_and(|(enemy, until)| {
                target != 0 && enemy == target && state.tick < until
            }) =>
        {
            match p.leader.ability() {
                Ability::ReturnCampaign { percent } => 1.0 + f64::from(percent) / 100.0,
                _ => 1.0,
            }
        }
        _ => 1.0,
    }
}

/// How much harder a defender's land is to conquer because of its hero ability and era cards.
pub fn defense_strength(state: &GameState, attacker: u16, defender: u16, army: f64) -> f64 {
    let Some(player) = state.player(defender) else {
        return 1.0;
    };
    targeted_multiplier(state, defender, attacker, army, |target| {
        player.leader.defense_strength_multiplier(target)
    }) * player.era_bonus.defense
}

/// Hero target loss ability: tiles taken from land its target describes cost `attacker`'s
/// army fewer troops. Judged like `attack_strength`, once per attack tick.
fn target_attacker_loss(state: &GameState, attacker: u16, target: u16, army: f64) -> f64 {
    let Some(p) = state.player(attacker) else {
        return 1.0;
    };
    targeted_multiplier(state, attacker, target, army, |t| {
        p.leader.attacker_loss_multiplier(LossWhen::Against(t))
    })
}

/// Hero coast ability: conquering a land tile next to water costs the attacker fewer troops.
fn coast_attacker_loss(state: &GameState, (tile_x, tile_y): (u32, u32), attacker: u16) -> f64 {
    if !crate::building::placement::is_shore_land_tile(&state.map, tile_x, tile_y) {
        return 1.0;
    }
    state
        .player(attacker)
        .map_or(1.0, |p| p.leader.attacker_loss_multiplier(LossWhen::Coast))
}

/// Hero landing ability: troops that came ashore from ships lose less taking land from there.
fn landing_attacker_loss(state: &GameState, attacker: u16, landed: bool) -> f64 {
    if !landed {
        return 1.0;
    }
    state.player(attacker).map_or(1.0, |p| {
        p.leader.attacker_loss_multiplier(LossWhen::Landing)
    })
}

/// Hero mountain ability: mountain tiles cost the attacker fewer troops.
fn terrain_attacker_loss(state: &GameState, attacker: u16, terrain: TerrainType) -> f64 {
    let when = match terrain {
        TerrainType::Mountain => LossWhen::Mountain,
        TerrainType::Highland => LossWhen::Highland,
        _ => return 1.0,
    };
    state
        .player(attacker)
        .map_or(1.0, |p| p.leader.attacker_loss_multiplier(when))
}

/// Hero city-tile ability: conquering a city tile costs the attacker fewer troops.
/// Takes disjoint fields because the attack loop holds a mutable borrow of `attacks`.
fn city_attacker_loss(
    state: &GameState,
    buildings: &BuildingGrid,
    (tile_x, tile_y): (u32, u32),
    attacker: u16,
) -> f64 {
    let loss = state
        .player(attacker)
        .map_or(1.0, |p| p.leader.attacker_loss_multiplier(LossWhen::City));
    if loss == 1.0 || !buildings.city_covers_tile(tile_x, tile_y) {
        return 1.0;
    }
    loss
}

/// How long (30 s at the standard speed) a recapture discount lasts after a city is taken.
const RECAPTURE_WINDOW_TICKS: u32 = 300;

/// Hero recapture ability: while the window opened by losing a city to `target` is
/// open, `attacker`'s attacks on `target` cost less. The window lives on the player who
/// lost the city, so only that player's leader can ever have a discount.
fn recapture_multiplier(state: &GameState, attacker: u16, target: u16) -> f64 {
    state
        .player(attacker)
        .filter(|p| p.recapture_ticks > 0 && p.recapture_target == target)
        .map_or(1.0, |p| {
            p.leader.attacker_loss_multiplier(LossWhen::RecaptureWindow)
        })
}

/// Hero city abilities: a city tile costs more to take from a defender with `CityDefense`
/// and less for an attacker with `CityAssault`. Takes disjoint fields because the attack
/// loop holds a mutable borrow of `attacks`.
#[inline]
fn city_capture_multiplier(
    state: &GameState,
    buildings: &BuildingGrid,
    (tile_x, tile_y): (u32, u32),
    attacker: u16,
    defender: u16,
    army: f64,
) -> f64 {
    let defense = state.player(defender).map_or(1.0, |p| {
        p.leader.city_capture_multiplier(Side::Defender)
            * targeted_multiplier(state, defender, attacker, army, |target| {
                p.leader.city_defense_multiplier(target)
            })
    });
    let assault = state
        .player(attacker)
        .map_or(1.0, |p| p.leader.city_capture_multiplier(Side::Attacker));
    let ratio = defense / assault;
    if ratio == 1.0 || !buildings.city_covers_tile(tile_x, tile_y) {
        return 1.0;
    }
    ratio
}

// Attack execution tick (territory expansion and combat resolution)
impl SowEngine {
    pub(crate) fn current_finish_threshold(&mut self) -> u32 {
        let tick = self.state.tick;
        let tick_rate_bits = self.state.config.tick_rate_ms.to_bits();
        if let Some((cached_tick, cached_tick_rate_bits, threshold)) = self.finish_threshold_cache
            && cached_tick == tick
            && cached_tick_rate_bits == tick_rate_bits
        {
            return threshold;
        }

        let threshold = finishing_tile_threshold(tick, self.state.config.tick_rate_ms);
        self.finish_threshold_cache = Some((tick, tick_rate_bits, threshold));
        threshold
    }

    pub(crate) fn has_valid_finishing_contact_for(
        &self,
        victim_id: u16,
        threshold: u32,
        held_target: Option<u16>,
        pre_defeat_targets: &std::collections::HashSet<u16>,
        pre_defeat_pending: Option<u16>,
    ) -> bool {
        self.state.player(victim_id).is_some_and(|victim| {
            victim.alive
                && victim.tile_count > 0
                && victim.tile_count <= threshold
                && !finish_protected_by_campaign(
                    victim_id,
                    held_target,
                    pre_defeat_targets,
                    pre_defeat_pending,
                )
                && self.attacks.iter().any(|attack| {
                    attack.target_owner == victim_id
                        && attack
                            .to_conquer
                            .iter()
                            .any(|tile| has_valid_finishing_contact(&self.state, attack, tile))
                })
        })
    }

    pub(crate) fn annex_enclosed_components(
        &mut self,
        changes: Vec<TerritoryChange>,
    ) -> Vec<(u16, u16, u32, u32)> {
        self.annex_enclosed_components_with_candidates(changes, DenseBitSet::new())
    }

    pub(crate) fn annex_enclosed_components_with_candidates(
        &mut self,
        changes: Vec<TerritoryChange>,
        finish_candidates: DenseBitSet,
    ) -> Vec<(u16, u16, u32, u32)> {
        let threshold = self.current_finish_threshold();
        let held_target = self
            .campaign_assault
            .as_ref()
            .filter(|assault| assault.hold_last_tile)
            .map(|assault| assault.root_target);
        let pre_defeat_targets = self.campaign_pre_defeat_targets.clone();
        let pre_defeat_pending = self.campaign_pre_defeat_pending;
        self.annex_enclosed_components_with_finishes(
            changes,
            finish_candidates,
            Vec::new(),
            threshold,
            held_target,
            &pre_defeat_targets,
            pre_defeat_pending,
        )
    }

    fn annex_enclosed_components_with_finishes(
        &mut self,
        changes: Vec<TerritoryChange>,
        mut finish_candidates: DenseBitSet,
        triggered_forces: Vec<FinishingForce>,
        threshold: u32,
        held_target: Option<u16>,
        pre_defeat_targets: &std::collections::HashSet<u16>,
        pre_defeat_pending: Option<u16>,
    ) -> Vec<(u16, u16, u32, u32)> {
        // Check each affected owner once, in ID order, using the final capture batch.
        // Neutral captures can close an adjacent owner's last opening without taking its land.
        let mut changed_victims = DenseBitSet::new();
        for change in changes {
            if change.old_owner != 0 {
                changed_victims.insert(u32::from(change.old_owner));
                // A direct loss may bring an already-attacked owner below its time threshold.
                finish_candidates.insert(u32::from(change.old_owner));
            } else if change.new_owner != 0 {
                let captor = self.state.map.owner_id(change.x, change.y);
                if captor == 0 {
                    continue;
                }
                self.state
                    .map
                    .for_each_neighbor4(change.x, change.y, |x, y| {
                        let owner = self.state.map.owner_id(x, y);
                        if owner != 0 && owner != captor {
                            changed_victims.insert(u32::from(owner));
                            finish_candidates.insert(u32::from(owner));
                        }
                    });
            }
        }

        self.finish_attacked_small_entities(
            &finish_candidates,
            triggered_forces,
            threshold,
            held_target,
            pre_defeat_targets,
            pre_defeat_pending,
        );

        let mut due_victims = DenseBitSet::new();
        let tick = self.state.tick;
        let pending_list: Vec<u16> = self
            .pending_enclosure_victims
            .ones()
            .map(|id| id as u16)
            .collect();
        for victim_id in pending_list {
            let Some(player) = self.state.player(victim_id) else {
                self.pending_enclosure_victims.remove(u32::from(victim_id));
                continue;
            };
            if !player.alive || player.tile_count == 0 || player.era_bonus.encirclement_immunity {
                self.pending_enclosure_victims.remove(u32::from(victim_id));
                continue;
            }
            if player.tile_count < ENCLOSURE_IMMEDIATE_TILE_THRESHOLD
                || tick
                    .wrapping_add(u64::from(victim_id))
                    .is_multiple_of(ENCLOSURE_CHECK_INTERVAL_TICKS)
            {
                self.pending_enclosure_victims.remove(u32::from(victim_id));
                due_victims.insert(u32::from(victim_id));
            }
        }
        for victim_id in changed_victims.ones().map(|id| id as u16) {
            let Some(player) = self.state.player(victim_id) else {
                self.pending_enclosure_victims.remove(u32::from(victim_id));
                continue;
            };
            if !player.alive || player.tile_count == 0 || player.era_bonus.encirclement_immunity {
                self.pending_enclosure_victims.remove(u32::from(victim_id));
                continue;
            }
            if player.tile_count < ENCLOSURE_IMMEDIATE_TILE_THRESHOLD
                || tick
                    .wrapping_add(u64::from(victim_id))
                    .is_multiple_of(ENCLOSURE_CHECK_INTERVAL_TICKS)
            {
                self.pending_enclosure_victims.remove(u32::from(victim_id));
                due_victims.insert(u32::from(victim_id));
            } else {
                self.pending_enclosure_victims.insert(u32::from(victim_id));
            }
        }

        let mut eliminated = Vec::new();
        for victim_id in due_victims.ones().map(|id| id as u16) {
            if !self
                .state
                .player(victim_id)
                .is_some_and(|player| player.alive && player.tile_count > 0)
            {
                continue;
            }
            // Bulk annexation must not bypass a campaign's scripted final capture.
            if self
                .campaign_assault
                .as_ref()
                .is_some_and(|assault| assault.hold_last_tile && assault.root_target == victim_id)
                || Self::pre_defeat_watches(
                    &self.campaign_pre_defeat_targets,
                    self.campaign_pre_defeat_pending,
                    victim_id,
                )
            {
                continue;
            }
            let clusters = self.border_clusters(victim_id);
            if clusters.is_empty() {
                continue;
            }

            let primary = if clusters.len() == 1 {
                0
            } else {
                self.primary_border_cluster(victim_id, &clusters)
            };
            let mut candidates = Vec::new();
            if clusters.len() == 1 {
                if let Some(captor) = self.surrounded_by_single_enemy(victim_id, &clusters[0]) {
                    candidates.push((0, captor));
                }
            } else {
                let main = &clusters[primary];
                if let Some(captor) = self.surrounded_by_single_enemy(victim_id, main) {
                    candidates.push((primary, captor));
                }
                for (index, cluster) in clusters.iter().enumerate() {
                    if index == primary || !self.secondary_cluster_is_surrounded(victim_id, cluster)
                    {
                        continue;
                    }
                    if let Some(captor) = self.capturing_player(victim_id, cluster) {
                        candidates.push((index, captor));
                    }
                }
            }

            for (index, captor_id) in candidates {
                let cluster = &clusters[index].tiles;
                if captor_id == victim_id
                    || self.annex_players_friendly(captor_id, victim_id)
                    || self
                        .campaign_relations
                        .get(&captor_id)
                        .is_some_and(|relation| {
                            *relation != crate::protocol::CampaignRelation::Enemy
                        })
                    || cluster.iter().any(|&tile| {
                        self.state
                            .map
                            .owner_id(tile % self.state.map.width, tile / self.state.map.width)
                            != victim_id
                    })
                {
                    continue;
                }
                let Some(&start) = cluster.first() else {
                    continue;
                };
                let Some((enclosure_stamp, component_is_precomputed)) =
                    self.territory_is_enclosed(victim_id, start)
                else {
                    continue;
                };
                let border_stamp = if component_is_precomputed {
                    enclosure_stamp
                } else {
                    self.enclosure_scratch.next_tile_stamp()
                };
                eliminated.extend(
                    self.state
                        .capture_enclosed_component(
                            captor_id,
                            victim_id,
                            start,
                            &mut self.enclosure_scratch.queue,
                            &mut self.enclosure_scratch.tile_stamp,
                            border_stamp,
                            &mut self.enclosure_scratch.capture_boundary,
                            component_is_precomputed,
                        )
                        .into_iter()
                        .map(|(victim, x, y)| (victim, captor_id, x, y)),
                );
            }
        }
        eliminated
    }

    fn finish_attacked_small_entities(
        &mut self,
        candidates: &DenseBitSet,
        mut forces: Vec<FinishingForce>,
        threshold: u32,
        held_target: Option<u16>,
        pre_defeat_targets: &std::collections::HashSet<u16>,
        pre_defeat_pending: Option<u16>,
    ) {
        let mut eligible_candidates = DenseBitSet::new();
        for victim_id in candidates.ones().map(|id| id as u16) {
            if self.state.player(victim_id).is_some_and(|victim| {
                victim.alive
                    && victim.tile_count > 0
                    && victim.tile_count <= threshold
                    && !finish_protected_by_campaign(
                        victim_id,
                        held_target,
                        pre_defeat_targets,
                        pre_defeat_pending,
                    )
            }) {
                eligible_candidates.insert(u32::from(victim_id));
            }
        }
        if eligible_candidates.ones().next().is_none() {
            return;
        }

        for attack in &self.attacks {
            if !eligible_candidates.contains(u32::from(attack.target_owner)) {
                continue;
            }
            if attack.retreating
                || !attack.troops.is_finite()
                || attack.troops <= 0.0
                || !can_finish_attack_pair(&self.state, attack.owner_id, attack.target_owner)
            {
                continue;
            }
            if !self
                .state
                .player(attack.target_owner)
                .is_some_and(|victim| {
                    victim.alive
                        && victim.tile_count > 0
                        && victim.tile_count <= threshold
                        && !finish_protected_by_campaign(
                            attack.target_owner,
                            held_target,
                            pre_defeat_targets,
                            pre_defeat_pending,
                        )
                })
            {
                continue;
            }
            if attack
                .to_conquer
                .iter()
                .any(|tile| has_valid_finishing_contact(&self.state, attack, tile))
            {
                forces.push(FinishingForce {
                    victim_id: attack.target_owner,
                    owner_id: attack.owner_id,
                    attack_id: attack.id,
                    troops: attack.troops,
                    active_contact: true,
                });
            }
        }

        forces.retain(|force| {
            eligible_candidates.contains(u32::from(force.victim_id))
                && force.troops.is_finite()
                && force.troops > 0.0
                && can_finish_attack_pair(&self.state, force.owner_id, force.victim_id)
        });
        // Prefer the final active force over its earlier threshold-crossing snapshot.
        forces.sort_unstable_by_key(|force| {
            (force.victim_id, force.attack_id, !force.active_contact)
        });
        forces.dedup_by_key(|force| (force.victim_id, force.attack_id));
        forces.sort_unstable_by_key(|force| (force.victim_id, force.owner_id, force.attack_id));

        let mut force_cursor = 0;
        let mut pending_eliminations = Vec::new();
        for victim_id in eligible_candidates.ones().map(|id| id as u16) {
            while force_cursor < forces.len() && forces[force_cursor].victim_id < victim_id {
                force_cursor += 1;
            }
            let start = force_cursor;
            while force_cursor < forces.len() && forces[force_cursor].victim_id == victim_id {
                force_cursor += 1;
            }
            let end = force_cursor;

            let Some(victim) = self.state.player(victim_id) else {
                continue;
            };

            let mut participants: Vec<(u16, f64)> = Vec::new();
            for force in &forces[start..end] {
                if !can_finish_attack_pair(&self.state, force.owner_id, victim_id) {
                    continue;
                }
                if let Some((owner_id, troops)) = participants.last_mut()
                    && *owner_id == force.owner_id
                {
                    *troops += force.troops;
                } else {
                    participants.push((force.owner_id, force.troops));
                }
            }
            if participants.is_empty() {
                continue;
            }

            let Some((killer_id, _)) = participants.iter().copied().max_by(|first, second| {
                first
                    .1
                    .total_cmp(&second.1)
                    .then_with(|| second.0.cmp(&first.0))
            }) else {
                continue;
            };
            let tile_count = victim.tile_count as usize;
            let Some(tiles) = self.collect_small_player_tiles(victim_id, tile_count) else {
                continue;
            };
            let quotas = finishing_tile_quotas(&participants, tile_count);
            let mut tile_owners = Vec::with_capacity(tile_count);
            for (owner_id, quota) in quotas {
                tile_owners.extend(std::iter::repeat_n(owner_id, quota));
            }
            if tile_owners.len() != tile_count {
                continue;
            }
            let transfers: Vec<(u32, u16)> = tiles.into_iter().zip(tile_owners).collect();
            let Some(tile) = transfers
                .iter()
                .find_map(|(tile, owner)| (*owner == killer_id).then_some(*tile))
                .or_else(|| transfers.first().map(|(tile, _)| *tile))
            else {
                continue;
            };
            if !self
                .state
                .capture_tiles_for_execution(victim_id, &transfers)
            {
                continue;
            }

            let participant_ids: Vec<u16> = participants.iter().map(|(id, _)| *id).collect();
            pending_eliminations.push((victim_id, killer_id, tile, participant_ids));
        }

        if !pending_eliminations.is_empty() {
            let finished_victims: Vec<u16> = pending_eliminations
                .iter()
                .map(|(victim, _, _, _)| *victim)
                .collect();
            self.retire_finished_combat_forces(&finished_victims);
            for (victim_id, killer_id, tile, participants) in pending_eliminations {
                let x = tile % self.state.map.width;
                let y = tile / self.state.map.width;
                crate::execution::hero_effects::recruit_conquered_reserves(
                    &mut self.state,
                    killer_id,
                    victim_id,
                    (x, y),
                    None,
                );
                if let Some(victim) = self.state.player_mut(victim_id) {
                    victim.troops = 0.0;
                }
                if self.state.config.tutorial {
                    self.inject_campaign_troop_cascade(killer_id, victim_id);
                    if self.state.player(victim_id).is_some_and(|p| {
                        p.player_type == crate::player::PlayerType::Human && !p.is_ai_controlled
                    }) {
                        self.calibrate_campaign_near_miss(victim_id);
                    }
                }
                self.eliminate_player_with_assists(
                    victim_id,
                    killer_id,
                    x,
                    y,
                    false,
                    &participants,
                );
            }
        }
    }

    fn collect_small_player_tiles(
        &self,
        player_id: u16,
        expected_count: usize,
    ) -> Option<Vec<u32>> {
        if expected_count == 0
            || expected_count > FINISHING_TILES_MAX_COUNT
            || self.state.map.width == 0
        {
            return None;
        }
        let player = self.state.player(player_id)?;
        let mut seen = HashSet::with_capacity(expected_count);
        let mut tiles = Vec::with_capacity(expected_count);
        let mut cursor = 0;
        for start in player.border_tiles.ones() {
            if self
                .state
                .map
                .owner_id(start % self.state.map.width, start / self.state.map.width)
                != player_id
                || !seen.insert(start)
            {
                continue;
            }
            if tiles.len() == expected_count {
                return None;
            }
            tiles.push(start);
            while cursor < tiles.len() {
                let tile = tiles[cursor];
                cursor += 1;
                self.state.map.for_each_neighbor4(
                    tile % self.state.map.width,
                    tile / self.state.map.width,
                    |x, y| {
                        let neighbor = y * self.state.map.width + x;
                        if self.state.map.owner_id(x, y) == player_id
                            && seen.insert(neighbor)
                            && tiles.len() < expected_count
                        {
                            tiles.push(neighbor);
                        }
                    },
                );
                if seen.len() > expected_count {
                    return None;
                }
            }
        }
        if tiles.len() != expected_count {
            return None;
        }
        tiles.sort_unstable();
        Some(tiles)
    }

    fn retire_finished_combat_forces(&mut self, victims: &[u16]) {
        let mut defeated = DenseBitSet::new();
        for &victim in victims {
            defeated.insert(u32::from(victim));
        }

        let mut attack_removals = Vec::new();
        for (index, attack) in self.attacks.iter().enumerate() {
            if defeated.contains(u32::from(attack.owner_id)) {
                attack_removals.push(index);
            } else if defeated.contains(u32::from(attack.target_owner)) {
                if attack.troops.is_finite()
                    && attack.troops > 0.0
                    && self
                        .state
                        .player(attack.owner_id)
                        .is_some_and(|player| player.alive)
                {
                    let tile = attack
                        .to_conquer
                        .peek()
                        .map(|t| (t.x, t.y))
                        .or_else(|| self.state.player(attack.target_owner).and_then(|p| p.home))
                        .or_else(|| self.state.player(attack.owner_id).and_then(|p| p.home))
                        .unwrap_or((0, 0));
                    let returned = self.state.player_mut(attack.owner_id).map(|player| {
                        let before = player.troops;
                        player.credit_troops_capped(attack.troops, player.max_troops);
                        player.troops - before
                    });
                    if let Some(returned) = returned {
                        crate::execution::push_troops_returned(
                            &mut self.state,
                            attack.owner_id,
                            tile,
                            returned,
                            0.0,
                            false,
                        );
                    }
                }
                attack_removals.push(index);
            }
        }
        let had_attack_removals = !attack_removals.is_empty();
        for index in attack_removals.into_iter().rev() {
            self.attacks.swap_remove(index);
        }
        if had_attack_removals {
            self.attacks.sort_unstable_by_key(|attack| attack.id);
            self.ai_attack_index_dirty = true;
        }

        let mut fleet_removals = Vec::new();
        for (index, fleet) in self.fleets.iter().enumerate() {
            if defeated.contains(u32::from(fleet.owner_id)) {
                fleet_removals.push(index);
            } else if fleet.unit_type == crate::game::UnitType::TransportShip
                && defeated.contains(u32::from(fleet.target_owner))
            {
                if fleet.troops.is_finite()
                    && fleet.troops > 0.0
                    && self
                        .state
                        .player(fleet.owner_id)
                        .is_some_and(|player| player.alive)
                {
                    let w = self.state.map.width.max(1);
                    let tile = (fleet.current_tile % w, fleet.current_tile / w);
                    if let Some(returned) = self.state.player_mut(fleet.owner_id).map(|player| {
                        let before = player.troops;
                        player.credit_troops_capped(fleet.troops, player.max_troops);
                        player.troops - before
                    }) {
                        crate::execution::push_troops_returned(
                            &mut self.state,
                            fleet.owner_id,
                            tile,
                            returned,
                            0.0,
                            false,
                        );
                    }
                }
                fleet_removals.push(index);
            }
        }
        for index in fleet_removals.into_iter().rev() {
            self.fleets.swap_remove(index);
        }
        self.fleets.sort_unstable_by_key(|fleet| fleet.id);
    }

    fn border_clusters(&mut self, player_id: u16) -> Vec<BorderCluster> {
        let width = self.state.map.width;
        let map_len = self.state.map.terrain.len();
        if width == 0 || map_len == 0 {
            return Vec::new();
        }
        let Some(player) = self.state.player(player_id) else {
            return Vec::new();
        };
        self.enclosure_scratch.ensure_len(map_len);
        let stamp = self.enclosure_scratch.next_tile_stamp();
        let tile_stamp = &mut self.enclosure_scratch.tile_stamp;
        let map = &self.state.map;

        let mut clusters = Vec::new();
        for start in player.border_tiles.ones() {
            let start_idx = start as usize;
            if start_idx >= map_len || tile_stamp[start_idx] == stamp {
                continue;
            }
            tile_stamp[start_idx] = stamp;
            let mut tiles = vec![start];
            let mut cursor = 0;
            let sx = start % width;
            let sy = start / width;
            let (mut min_x, mut min_y, mut max_x, mut max_y) = (sx, sy, sx, sy);
            while cursor < tiles.len() {
                let tile = tiles[cursor];
                cursor += 1;
                let x = tile % width;
                let y = tile / width;
                map.for_each_neighbor(x, y, |nx, ny| {
                    let neighbor = ny * width + nx;
                    let n_idx = neighbor as usize;
                    if player.border_tiles.contains(neighbor) && tile_stamp[n_idx] != stamp {
                        tile_stamp[n_idx] = stamp;
                        min_x = min_x.min(nx);
                        min_y = min_y.min(ny);
                        max_x = max_x.max(nx);
                        max_y = max_y.max(ny);
                        tiles.push(neighbor);
                    }
                });
            }
            clusters.push(BorderCluster {
                tiles,
                bounds: [min_x, min_y, max_x, max_y],
            });
        }
        clusters
    }

    fn primary_border_cluster(&mut self, player_id: u16, clusters: &[BorderCluster]) -> usize {
        let largest = clusters
            .iter()
            .enumerate()
            .max_by_key(|(index, cluster)| (cluster.tiles.len(), std::cmp::Reverse(*index)))
            .map_or(0, |(index, _)| index);
        if clusters.len() <= 1 {
            return largest;
        }
        let map_len = self.state.map.terrain.len();
        self.enclosure_scratch.ensure_len(map_len);
        let comp_stamp_val = self.enclosure_scratch.next_comp_stamp();
        let mut cluster_comp = vec![0u32; clusters.len()];
        let mut next_comp_id = 0u32;

        if !self.border_cluster_is_hole_cached(
            player_id,
            largest,
            clusters,
            comp_stamp_val,
            &mut cluster_comp,
            &mut next_comp_id,
        ) {
            return largest;
        }

        let mut best: Option<(usize, usize)> = None;
        for (index, cluster) in clusters.iter().enumerate() {
            if self.border_cluster_is_hole_cached(
                player_id,
                index,
                clusters,
                comp_stamp_val,
                &mut cluster_comp,
                &mut next_comp_id,
            ) {
                continue;
            }
            let len = cluster.tiles.len();
            if best.is_none_or(|(best_len, best_idx)| {
                len > best_len || (len == best_len && index < best_idx)
            }) {
                best = Some((len, index));
            }
        }
        best.map_or(largest, |(_, index)| index)
    }

    fn border_cluster_is_hole_cached(
        &mut self,
        player_id: u16,
        index: usize,
        clusters: &[BorderCluster],
        comp_stamp_val: u32,
        cluster_comp: &mut [u32],
        next_comp_id: &mut u32,
    ) -> bool {
        let bounds = clusters[index].bounds;
        for (other_index, other) in clusters.iter().enumerate() {
            if other_index == index
                || other.bounds[0] > bounds[0]
                || other.bounds[1] > bounds[1]
                || other.bounds[2] < bounds[2]
                || other.bounds[3] < bounds[3]
            {
                continue;
            }
            let first_comp = self.ensure_cluster_territory_component(
                player_id,
                index,
                clusters,
                comp_stamp_val,
                cluster_comp,
                next_comp_id,
            );
            if first_comp == 0 {
                continue;
            }
            let second_comp = self.ensure_cluster_territory_component(
                player_id,
                other_index,
                clusters,
                comp_stamp_val,
                cluster_comp,
                next_comp_id,
            );
            if second_comp == first_comp {
                return true;
            }
        }
        false
    }

    /// Lazily assigns an 8-connected owned-territory component ID to `clusters[cluster_idx]`.
    /// Each landmass component is flooded at most once across all hole checks for this victim.
    fn ensure_cluster_territory_component(
        &mut self,
        player_id: u16,
        cluster_idx: usize,
        clusters: &[BorderCluster],
        comp_stamp_val: u32,
        cluster_comp: &mut [u32],
        next_comp_id: &mut u32,
    ) -> u32 {
        if cluster_comp[cluster_idx] != 0 {
            return cluster_comp[cluster_idx];
        }
        let width = self.state.map.width;
        let map = &self.state.map;
        let start = clusters[cluster_idx]
            .tiles
            .iter()
            .copied()
            .find(|&tile| map.owner_id(tile % width, tile / width) == player_id);
        let Some(start) = start else {
            return 0;
        };
        let start_idx = start as usize;
        let scratch = &mut self.enclosure_scratch;
        if scratch.comp_stamp[start_idx] == comp_stamp_val {
            let existing = scratch.comp_id[start_idx];
            cluster_comp[cluster_idx] = existing;
            return existing;
        }
        *next_comp_id += 1;
        let cid = *next_comp_id;
        scratch.comp_stamp[start_idx] = comp_stamp_val;
        scratch.comp_id[start_idx] = cid;
        scratch.queue.clear();
        scratch.queue.push(start);
        let mut head = 0usize;
        while head < scratch.queue.len() {
            let tile = scratch.queue[head];
            head += 1;
            map.for_each_neighbor(tile % width, tile / width, |nx, ny| {
                let neighbor = ny * width + nx;
                let n_idx = neighbor as usize;
                if map.owner_id(nx, ny) == player_id && scratch.comp_stamp[n_idx] != comp_stamp_val
                {
                    scratch.comp_stamp[n_idx] = comp_stamp_val;
                    scratch.comp_id[n_idx] = cid;
                    scratch.queue.push(neighbor);
                }
            });
        }
        cluster_comp[cluster_idx] = cid;
        cid
    }

    fn surrounded_by_single_enemy(&self, victim_id: u16, cluster: &BorderCluster) -> Option<u16> {
        let map = &self.state.map;
        let width = map.width;
        let height = map.height;
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (u32::MAX, u32::MAX, 0, 0);
        let (mut min_enemy_x, mut min_enemy_y, mut max_enemy_x, mut max_enemy_y) =
            (u32::MAX, u32::MAX, 0, 0);
        let mut enemies = BTreeSet::new();

        for &tile in &cluster.tiles {
            let x = tile % width;
            let y = tile / width;
            if x == 0
                || y == 0
                || x + 1 == width
                || y + 1 == height
                || map.terrain[map.ref_id(x, y)].is_shoreline()
            {
                return None;
            }
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
            let mut open = false;
            map.for_each_neighbor4(x, y, |nx, ny| {
                let owner = map.owner_id(nx, ny);
                if owner == 0 {
                    open = true;
                } else if owner != victim_id {
                    enemies.insert(owner);
                    min_enemy_x = min_enemy_x.min(nx);
                    min_enemy_y = min_enemy_y.min(ny);
                    max_enemy_x = max_enemy_x.max(nx);
                    max_enemy_y = max_enemy_y.max(ny);
                }
            });
            if open || enemies.len() != 1 {
                return None;
            }
        }
        if enemies.len() != 1
            || min_enemy_x > min_x
            || min_enemy_y > min_y
            || max_enemy_x < max_x
            || max_enemy_y < max_y
        {
            return None;
        }
        enemies.into_iter().next()
    }

    fn secondary_cluster_is_surrounded(&self, victim_id: u16, cluster: &BorderCluster) -> bool {
        let map = &self.state.map;
        let width = map.width;
        let height = map.height;
        let mut has_enemy = false;
        let (mut min_enemy_x, mut min_enemy_y, mut max_enemy_x, mut max_enemy_y) =
            (u32::MAX, u32::MAX, 0, 0);
        for &tile in &cluster.tiles {
            let x = tile % width;
            let y = tile / width;
            if x == 0
                || y == 0
                || x + 1 == width
                || y + 1 == height
                || map.terrain[map.ref_id(x, y)].is_shoreline()
            {
                return false;
            }
            map.for_each_neighbor4(x, y, |nx, ny| {
                let owner = map.owner_id(nx, ny);
                if owner != 0 && owner != victim_id {
                    has_enemy = true;
                    min_enemy_x = min_enemy_x.min(nx);
                    min_enemy_y = min_enemy_y.min(ny);
                    max_enemy_x = max_enemy_x.max(nx);
                    max_enemy_y = max_enemy_y.max(ny);
                }
            });
        }
        has_enemy
            && min_enemy_x <= cluster.bounds[0]
            && min_enemy_y <= cluster.bounds[1]
            && max_enemy_x >= cluster.bounds[2]
            && max_enemy_y >= cluster.bounds[3]
    }

    fn territory_is_enclosed(&mut self, victim_id: u16, start: u32) -> Option<(u32, bool)> {
        let width = self.state.map.width;
        let height = self.state.map.height;
        let map_len = self.state.map.terrain.len();
        if width == 0 || height == 0 || start as usize >= map_len {
            return None;
        }
        self.enclosure_scratch.ensure_len(map_len);
        let stamp = self.enclosure_scratch.next_tile_stamp();
        let scratch = &mut self.enclosure_scratch;
        scratch.tile_stamp[start as usize] = stamp;
        scratch.queue.clear();
        scratch.queue.push(start);
        let mut cursor = 0;
        let mut component_is_precomputed = true;
        let map = &self.state.map;
        while cursor < scratch.queue.len() {
            let tile = scratch.queue[cursor];
            cursor += 1;
            let x = tile % width;
            let y = tile / width;
            if x == 0 || y == 0 || x + 1 == width || y + 1 == height {
                return None;
            }
            let mut open = false;
            map.for_each_neighbor4(x, y, |nx, ny| {
                let neighbor = ny * width + nx;
                let n_idx = neighbor as usize;
                if scratch.tile_stamp[n_idx] == stamp {
                    return;
                }
                let owner = map.owner_id(nx, ny);
                if owner != 0 && owner != victim_id {
                    return;
                }
                if owner == 0 {
                    component_is_precomputed = false;
                    if !map.terrain[map.ref_id(nx, ny)].is_land() {
                        open = true;
                        return;
                    }
                }
                scratch.tile_stamp[n_idx] = stamp;
                scratch.queue.push(neighbor);
            });
            if open {
                return None;
            }
        }
        Some((stamp, component_is_precomputed))
    }

    fn capturing_player(&self, victim_id: u16, cluster: &BorderCluster) -> Option<u16> {
        let map = &self.state.map;
        let width = map.width;
        let mut neighbors: Vec<(u16, u32)> = Vec::new();
        for &tile in &cluster.tiles {
            map.for_each_neighbor4(tile % width, tile / width, |nx, ny| {
                let owner = map.owner_id(nx, ny);
                if owner == 0 || owner == victim_id || self.annex_players_friendly(owner, victim_id)
                {
                    return;
                }
                if let Some((_, count)) = neighbors.iter_mut().find(|(id, _)| *id == owner) {
                    *count += 1;
                } else {
                    neighbors.push((owner, 1));
                }
            });
        }
        if neighbors.is_empty() {
            return None;
        }

        let mut largest_attack: Option<(u16, f64)> = None;
        for &(neighbor, _) in &neighbors {
            for attack in &self.attacks {
                if attack.owner_id == neighbor
                    && attack.target_owner == victim_id
                    && attack.troops > 0.0
                    && largest_attack.is_none_or(|(_, troops)| attack.troops > troops)
                {
                    largest_attack = Some((neighbor, attack.troops));
                }
            }
        }
        largest_attack.map(|(id, _)| id).or_else(|| {
            let mut most_border_cells = None;
            for (id, count) in neighbors {
                if most_border_cells.is_none_or(|(_, best_count)| count > best_count) {
                    most_border_cells = Some((id, count));
                }
            }
            most_border_cells.map(|(id, _)| id)
        })
    }

    fn annex_players_friendly(&self, first_id: u16, second_id: u16) -> bool {
        let (Some(first), Some(second)) =
            (self.state.player(first_id), self.state.player(second_id))
        else {
            return false;
        };
        first.alliances.contains(&second_id)
            || second.alliances.contains(&first_id)
            || (first.team.is_some() && first.team == second.team)
    }

    pub fn execute_combat(&mut self) {
        // ponytail: sum players once per tick; maintain a counter only if profiling shows this is hot.
        let neutral_pacing = neutral_expansion_pacing_multiplier(occupied_land_share(&self.state));
        self.execute_combat_using(
            |attack, _| attack.to_conquer.len(),
            move |_, attack, state| {
                // Terra Nullius: the attacker's era policy speeds neutral captures.
                let policy = if attack.target_owner == 0 {
                    state
                        .player(attack.owner_id)
                        .map_or(1.0, |p| p.era_bonus.neutral_speed)
                } else {
                    1.0
                };
                attack_pacing_multiplier(
                    attack.target_owner,
                    neutral_pacing,
                    NEUTRAL_CAPTURE_SPEED_MULTIPLIER,
                ) * policy
            },
        );
    }

    fn execute_combat_using<F, P>(&mut self, frontier_size: F, pacing_multiplier: P)
    where
        F: Fn(&crate::execution::AttackExecution, &GameState) -> usize,
        P: Fn(f64, &crate::execution::AttackExecution, &GameState) -> f64,
    {
        if self.state.phase != GamePhase::Playing {
            return;
        }
        self.release_expired_pre_defeat_hold();

        // Poka-Yoke: Collections are now strictly maintained sorted on insertion.
        let map_w = self.state.map.width;
        let map_h = self.state.map.height;

        let tick_now = self.state.tick;
        let finish_threshold = self.current_finish_threshold();
        let return_min_ticks = (3_000.0 / self.state.config.tick_rate_ms.max(1.0)).ceil() as u64;
        let return_window_ticks =
            (30_000.0 / self.state.config.tick_rate_ms.max(1.0)).ceil() as u64;
        let held_target = self
            .campaign_assault
            .as_ref()
            .filter(|assault| assault.hold_last_tile)
            .map(|assault| assault.root_target);
        let pre_defeat_targets = self.campaign_pre_defeat_targets.clone();
        let pre_defeat_starting_tile_counts = self.campaign_starting_tile_counts.clone();
        let mut pre_defeat_pending = self.campaign_pre_defeat_pending;

        // Rebuild only when buildings changed; each tile then queries nearby cells.
        if !self.attacks.is_empty() {
            self.refresh_defense_grid();
            self.refresh_building_grid();
        }

        // attacks are sorted on insertion

        let intercession_possible = !self.attacks.is_empty()
            && self.state.config.buildings_enabled
            && self.state.players.iter().any(|player| {
                player.alive && matches!(player.leader.ability(), Ability::CityIntercession { .. })
            });
        let nyabingi_possible =
            !self.attacks.is_empty()
                && self.state.players.iter().any(|p| {
                    p.alive && matches!(p.leader.ability(), Ability::NyabingiNetwork { .. })
                });
        // Evaluate both fronts before resolving either one so attack order cannot
        // remove the bonus for the other army in the same combat tick.
        let mut regional_defenses = BTreeMap::new();
        if self.attacks.len() >= 2 && self.state.config.attack_cost_enemy > 0.0 {
            for p in &self.state.players {
                let multiplier = crate::execution::hero_effects::regional_commands_multiplier(
                    &self.state,
                    &self.attacks,
                    p,
                );
                if multiplier > 1.0 {
                    regional_defenses.insert(p.id, multiplier);
                }
            }
        }
        let mut elimination_candidates = Vec::new();
        let mut territory_changes = Vec::new();
        let mut to_remove = Vec::new();
        let mut finishing_victims = DenseBitSet::new();
        let mut threshold_crossing_forces = Vec::new();
        let mut tactical_surges: Vec<(u16, u32, u32, u32)> = Vec::new();
        let tutorial_mode = self.state.config.tutorial;
        let streak_tier = self.state.config.campaign_streak_tier;
        let surge_cooldown_ok =
            tutorial_mode && tick_now.saturating_sub(self.blitz_last_cascade_tick) >= 30;

        let mut pending_frontier = PendingFrontier::default();
        for i in 0..self.attacks.len() {
            let owner_id = self.attacks[i].owner_id;
            let target_owner = self.attacks[i].target_owner;
            if finishing_victims.contains(u32::from(owner_id))
                || finishing_victims.contains(u32::from(target_owner))
            {
                continue;
            }
            index_pending_frontier(&mut self.attacks[i], &mut pending_frontier);
            let finish_now = target_owner != 0
                && self.state.player(target_owner).is_some_and(|target| {
                    target.alive && target.tile_count > 0 && target.tile_count <= finish_threshold
                })
                && !finish_protected_by_campaign(
                    target_owner,
                    held_target,
                    &pre_defeat_targets,
                    pre_defeat_pending,
                )
                && can_finish_attack_pair(&self.state, owner_id, target_owner)
                && self.attacks[i]
                    .to_conquer
                    .iter()
                    .any(|tile| has_valid_finishing_contact(&self.state, &self.attacks[i], tile));
            if finish_now {
                finishing_victims.insert(u32::from(target_owner));
                threshold_crossing_forces.push(FinishingForce {
                    victim_id: target_owner,
                    owner_id,
                    attack_id: self.attacks[i].id,
                    troops: self.attacks[i].troops,
                    active_contact: true,
                });
                continue;
            }
            // Need to borrow state and buildings mutably but not the entire self array
            // Actually, we can borrow state and defense grid and attacks[i] simultaneously
            let retreat = &self.attacks[i];
            let tigranes_aid = if retreat.retreating {
                self.tigranes_aid_city(retreat)
            } else {
                None
            };
            let beneficiary = if retreat.retreating {
                crate::execution::hero_effects::retreat_beneficiary(
                    &self.state,
                    &self.attacks,
                    retreat.owner_id,
                    retreat.target_owner,
                )
            } else {
                None
            };
            let pact_loss = if !retreat.retreating
                && retreat.target_owner != 0
                && !retreat.to_conquer.is_empty()
                && self.attacks.len() >= 2
            {
                self.state.player(retreat.owner_id).map_or(1.0, |owner| {
                    owner.leader.attacker_loss_multiplier(LossWhen::JointFront)
                })
            } else {
                1.0
            };
            let pact_allies = if pact_loss < 1.0 {
                crate::execution::hero_effects::joint_front_allies(
                    &self.state,
                    &self.attacks,
                    retreat,
                )
            } else {
                Vec::new()
            };
            let execution = &mut self.attacks[i];
            let regional_defense = regional_defenses
                .get(&execution.target_owner)
                .copied()
                .filter(|_| {
                    !crate::execution::hero_effects::allied(
                        &self.state,
                        execution.target_owner,
                        execution.owner_id,
                    )
                });

            if execution.retreating {
                let refund = execution.troops.max(0.0);
                if refund > 0.0 && refund.is_finite() {
                    let armistice = crate::execution::hero_effects::armistice(
                        &self.state,
                        execution.owner_id,
                        execution.target_owner,
                    );
                    let (factor, mitigated) = if execution.target_owner == 0 {
                        (1.0, false)
                    } else if let Some((hero, percent)) = armistice {
                        let retreat_penalty_multiplier = self
                            .state
                            .player(execution.owner_id)
                            .map_or(1.0, |owner| owner.era_bonus.retreat_penalty_multiplier);
                        let tile = execution.to_conquer.peek().map(|next| (next.x, next.y));
                        self.state.announce_leader_ability_to(
                            hero,
                            &[execution.owner_id, execution.target_owner],
                            tile,
                        );
                        (
                            1.0 - RETREAT_PENALTY_VS_PLAYER
                                * (1.0 - f64::from(percent) / 100.0)
                                * retreat_penalty_multiplier,
                            true,
                        )
                    } else {
                        // The defender's leader can make retreating from its land costlier;
                        // the retreating leader's `Retreat` ability softens that loss.
                        let (penalty, softening) =
                            crate::execution::hero_effects::retreat_loss_multipliers(
                                &self.state,
                                execution,
                            );
                        if penalty != 1.0 {
                            self.state.announce_leader_ability_to(
                                execution.target_owner,
                                &[execution.owner_id],
                                None,
                            );
                        }
                        if softening != 1.0 {
                            self.state.announce_leader_ability_to(
                                execution.owner_id,
                                &[execution.target_owner],
                                None,
                            );
                        }
                        (
                            1.0 - RETREAT_PENALTY_VS_PLAYER * penalty * softening,
                            softening < 1.0,
                        )
                    };
                    let return_tile = execution
                        .to_conquer
                        .peek()
                        .map(|next| (next.x, next.y))
                        .or_else(|| self.state.player(execution.target_owner).and_then(|p| p.home))
                        .or_else(|| self.state.player(execution.owner_id).and_then(|p| p.home))
                        .unwrap_or((0, 0));
                    let mut back = refund * factor;
                    let lost = (refund - back).max(0.0);
                    if let Some((ally, percent)) = beneficiary
                        && back > 0.0
                    {
                        let ally_returned =
                            self.state.player_mut(ally).and_then(|recipient| {
                                let diverted =
                                    crate::execution::hero_effects::retreat_handover_amount(
                                        recipient, back, percent,
                                    );
                                if diverted > 0.0 {
                                    let ally_before = recipient.troops;
                                    recipient.credit_troops_capped(diverted, recipient.max_troops);
                                    Some((diverted, recipient.troops - ally_before))
                                } else {
                                    None
                                }
                            });
                        if let Some((diverted, ally_returned)) = ally_returned {
                            back -= diverted;
                            let tile = execution
                                .to_conquer
                                .peek()
                                .map(|next| (next.x, next.y))
                                .or_else(|| {
                                    self.state
                                        .player(execution.target_owner)
                                        .and_then(|p| p.home)
                                });
                            crate::execution::push_troops_returned(
                                &mut self.state,
                                ally,
                                tile.unwrap_or(return_tile),
                                ally_returned,
                                0.0,
                                true,
                            );
                            self.state.announce_leader_ability_to(
                                execution.target_owner,
                                &[ally, execution.owner_id],
                                tile,
                            );
                        }
                    }
                    let retreat_result = self.state.player_mut(execution.owner_id).map(|player| {
                        let before = player.troops;
                        player.credit_troops_capped(back, player.max_troops);
                        let returned = player.troops - before;
                        let mut total_returned = returned;
                        if execution.target_owner != 0
                            && matches!(player.leader.ability(), Ability::ReturnCampaign { .. })
                            && tick_now.saturating_sub(execution.created_tick) >= return_min_ticks
                        {
                            player.return_campaign =
                                Some((execution.target_owner, tick_now + return_window_ticks));
                        }
                        let mut aid_used = None;
                        if let Some((city, limit)) = tigranes_aid {
                            let aid = returned
                                .min(f64::from(limit))
                                .min(player.max_troops - player.troops);
                            if aid > 0.0 {
                                player.credit_troops(aid);
                                total_returned += aid;
                                aid_used = Some(city);
                            }
                        }
                        (total_returned, aid_used)
                    });
                    if let Some((total_returned, aid_used)) = retreat_result {
                        if let Some(city) = aid_used {
                            self.hero_claims.insert((execution.owner_id, 0, 0));
                            self.state.announce_leader_ability_to(
                                execution.owner_id,
                                &[city.owner_id],
                                Some((city.tile_idx % map_w, city.tile_idx / map_w)),
                            );
                        }
                        crate::execution::push_troops_returned(
                            &mut self.state,
                            execution.owner_id,
                            return_tile,
                            total_returned,
                            lost,
                            mitigated,
                        );
                    }
                }
                to_remove.push(i);
                continue;
            }

            if execution.troops < self.state.config.attack_cost_neutral || execution.troops.is_nan()
            {
                to_remove.push(i);
                continue;
            }

            let min_front = if execution.target_owner == 0 {
                1.0
            } else {
                MIN_PLAYER_FRONT
            };
            let adjacent = (frontier_size(execution, &self.state) as f64).max(min_front);

            let mut troop_strength = attack_strength(
                &self.state,
                execution.owner_id,
                execution.target_owner,
                execution.troops,
            );
            if tutorial_mode
                && streak_tier >= 3
                && self.state.player(execution.owner_id).is_some_and(|p| {
                    p.player_type == crate::player::PlayerType::Human && !p.is_ai_controlled
                })
            {
                troop_strength *= 1.30;
            }
            let defense_strength = defense_strength(
                &self.state,
                execution.owner_id,
                execution.target_owner,
                execution.troops,
            );
            let effective_troops = execution.troops * troop_strength / defense_strength;
            let target_loss = target_attacker_loss(
                &self.state,
                execution.owner_id,
                execution.target_owner,
                execution.troops,
            );

            let max_cap = max_tiles_cap_for_troops(effective_troops, &self.state.config)
                * self.state.player(execution.owner_id).map_or(1.0, |player| {
                    player.era_bonus.max_tiles_per_tick_multiplier
                });

            // Compute the base tile budget in tile-ticks (matching OpenFront's attackTilesPerTick)
            let base_budget = if execution.target_owner == 0 {
                adjacent * 2.0
            } else {
                let defender = self.state.player(execution.target_owner);
                let defender_troops = defender.map_or(1.0, |p| p.troops.max(0.0)).max(1.0);
                // Front factor: tribes fall faster than nations and humans.
                let front_factor =
                    if defender.is_some_and(|p| p.player_type == crate::player::PlayerType::Bot) {
                        6.0
                    } else {
                        4.0
                    };
                let ratio = (5.0 * effective_troops) / defender_troops;
                let power = (ratio * 2.0).clamp(0.01, 0.5);
                power * adjacent * front_factor * pvp_troop_speed_multiplier(effective_troops)
            };

            // Scale budget to real time (reference baseline is a 100ms standard OpenFront tick)
            let mut budget = base_budget * (self.state.config.tick_rate_ms as f64 / 100.0);
            budget *= self.state.config.global_speed_multiplier;

            // Clamp budget with scaled max_cap
            let scaled_max_cap = max_cap
                * (self.state.config.tick_rate_ms as f64 / 100.0)
                * self.state.config.global_speed_multiplier;
            budget = budget.min(scaled_max_cap);
            if execution.target_owner != 0 {
                budget *= endgame_conquest_multiplier(&self.state, execution.owner_id);
                if let Some(defender) = self.state.player(execution.target_owner) {
                    budget *= small_defender_multiplier(defender.tile_count);
                }
            }
            budget *= pacing_multiplier(effective_troops, execution, &self.state);
            if let Some(agg) = self
                .building_aggregates
                .get(usize::from(execution.owner_id))
            {
                budget *= crate::building::camp_conquest_multiplier(
                    agg.camp_conquest_weight * self.state.config.camp_capture_base_points.max(0.0),
                );
            }

            // Hero expansion-speed abilities, after the cap so long fronts keep them.
            // Tribes are the bot players (not nations or humans).
            if let Some(player) = self.state.player(execution.owner_id) {
                budget *= targeted_multiplier(
                    &self.state,
                    execution.owner_id,
                    execution.target_owner,
                    execution.troops,
                    |t| player.leader.conquest_speed_multiplier(t),
                );
            }

            let steppe_discount = if execution.target_owner == 0 {
                match self
                    .state
                    .player(execution.owner_id)
                    .map(|p| p.leader.ability())
                {
                    Some(Ability::ContestedSteppe { percent }) => {
                        f64::from(percent.min(100)) / 100.0
                    }
                    _ => 0.0,
                }
            } else {
                0.0
            };

            let ascent_speed =
                self.state
                    .player(execution.owner_id)
                    .map_or(1.0, |p| match p.leader.ability() {
                        Ability::ZagrosAscent { percent } => 1.0 + f64::from(percent) / 100.0,
                        _ => 1.0,
                    });

            let trading_post_raid = self.state.config.buildings_enabled
                && execution.target_owner != 0
                && self.state.player(execution.owner_id).is_some_and(|player| {
                    matches!(player.leader.ability(), Ability::TradingPostRaid { .. })
                });

            let mut stale_pops = 0u32;
            let max_stale_pops = 256;
            let mut deferred_tiles: Vec<PrioritizedTile> = Vec::new();

            loop {
                if held_target == Some(execution.target_owner)
                    && !Self::pre_defeat_watches(
                        &pre_defeat_targets,
                        pre_defeat_pending,
                        execution.target_owner,
                    )
                    && self
                        .state
                        .player(execution.target_owner)
                        .is_some_and(|target| target.tile_count <= 1)
                {
                    let refund = execution.troops.max(0.0);
                    if refund.is_finite() {
                        let tile = execution
                            .to_conquer
                            .peek()
                            .map(|t| (t.x, t.y))
                            .or_else(|| self.state.player(execution.target_owner).and_then(|p| p.home))
                            .or_else(|| self.state.player(execution.owner_id).and_then(|p| p.home))
                            .unwrap_or((0, 0));
                        if let Some(returned) = self.state.player_mut(execution.owner_id).map(|player| {
                            let before = player.troops;
                            player.credit_troops_capped(refund, player.max_troops);
                            player.troops - before
                        }) {
                            crate::execution::push_troops_returned(
                                &mut self.state,
                                execution.owner_id,
                                tile,
                                returned,
                                0.0,
                                false,
                            );
                        }
                    }
                    to_remove.push(i);
                    break;
                }
                if stale_pops > max_stale_pops {
                    break;
                }

                if execution.troops < self.state.config.attack_cost_neutral
                    || execution.troops.is_nan()
                {
                    to_remove.push(i);
                    break;
                }

                if let Some(target_tile) = execution.to_conquer.pop() {
                    let target_key = (target_tile.x, target_tile.y);
                    if pending_frontier.get(&target_key) != Some(&target_tile) {
                        stale_pops += 1;
                        continue;
                    }
                    pending_frontier.remove(&target_key);
                    // Check if target tile still belongs to the exact target
                    if self.state.map.owner_id(target_tile.x, target_tile.y)
                        != execution.target_owner
                    {
                        stale_pops += 1;
                        continue; // Skip, no longer controlled by target
                    }

                    // Terrain Check: Water and Mountains are impassable for basic ground attacks
                    let terrain_type = self.state.map.terrain_type(target_tile.x, target_tile.y);
                    if terrain_type == TerrainType::Water || terrain_type == TerrainType::Lake {
                        stale_pops += 1;
                        continue; // Skip, impassable terrain
                    }

                    // Check adjacency: ensure it still borders the attacker
                    if !self.state.map.is_adjacent_to_player(
                        target_tile.x,
                        target_tile.y,
                        execution.owner_id,
                    ) {
                        stale_pops += 1;
                        continue; // Skip, edge was severed
                    }

                    let target_reached_pre_defeat = execution.target_owner != 0
                        && self
                            .state
                            .player(execution.target_owner)
                            .is_some_and(|player| {
                                Self::pre_defeat_reached(
                                    &pre_defeat_starting_tile_counts,
                                    execution.target_owner,
                                    player,
                                )
                            });
                    if target_reached_pre_defeat
                        && Self::pre_defeat_watches(
                            &pre_defeat_targets,
                            pre_defeat_pending,
                            execution.target_owner,
                        )
                    {
                        if pre_defeat_pending.is_none() {
                            pre_defeat_pending = Some(execution.target_owner);
                            self.campaign_pre_defeat_since = tick_now;
                        }
                        push_pending_tile(
                            &mut pending_frontier,
                            &mut execution.to_conquer,
                            target_tile,
                        );
                        break;
                    }
                    let committed_force = execution.troops;

                    if budget <= 0.0 {
                        push_pending_tile(
                            &mut pending_frontier,
                            &mut execution.to_conquer,
                            target_tile,
                        );
                        break;
                    }

                    if defense_strength != 1.0 {
                        self.state.announce_leader_ability_to(
                            execution.target_owner,
                            &[execution.owner_id],
                            Some((target_tile.x, target_tile.y)),
                        );
                    }

                    // Determine conquest cost for this specific tile (matching OpenFront's terrain & Tower coefficients)
                    let base_speed = terrain_capture_speed(terrain_type);
                    let tile_idx =
                        u64::from(target_tile.y) * u64::from(map_w) + u64::from(target_tile.x);
                    let sample = stable_tile_sample(
                        self.state.seed,
                        execution.owner_id,
                        execution.target_owner,
                        tile_idx,
                        CAPTURE_COST_VARIATION_SALT,
                    );
                    let capture_cost_factor = 1.0 + (2.0 * sample - 1.0) * CAPTURE_COST_VARIATION;

                    let defense = if execution.target_owner == 0 {
                        crate::building::DefenseInfluence::NONE
                    } else {
                        self.defense_grid.influence(
                            target_tile.x,
                            target_tile.y,
                            map_w,
                            execution.target_owner,
                            execution.owner_id,
                            self.state.seed,
                            &self.state.config,
                        )
                    };

                    let mut defender_tile_count = 0;
                    let tile_cost = if execution.target_owner == 0 {
                        let speed_term = base_speed.max(10.0);
                        let raw_cost =
                            ((2000.0 * speed_term) / effective_troops) * capture_cost_factor;
                        raw_cost.clamp(5.0, 100.0)
                    } else {
                        let (defender_troops, tile_count) = self
                            .state
                            .player(execution.target_owner)
                            .map(|player| (player.troops.max(0.0), player.tile_count))
                            .unwrap_or((1.0, 0));
                        defender_tile_count = tile_count;
                        let defender_troops = defender_troops.max(1.0);
                        let ratio = defender_troops / (5.0 * effective_troops);
                        let ratio_clamp = ratio.clamp(0.2, 1.5);
                        ratio_clamp * base_speed * defense.capture_multiplier * capture_cost_factor
                    };
                    let city_multiplier = city_capture_multiplier(
                        &self.state,
                        &self.building_grid,
                        (target_tile.x, target_tile.y),
                        execution.owner_id,
                        execution.target_owner,
                        execution.troops,
                    );
                    if city_multiplier != 1.0 {
                        // The side whose city ability decided the cost is the one shown,
                        // and the other side is the player it hit.
                        let (shown, other) = if city_multiplier > 1.0 {
                            (execution.target_owner, execution.owner_id)
                        } else {
                            (execution.owner_id, execution.target_owner)
                        };
                        self.state.announce_leader_ability_to(
                            shown,
                            &[other],
                            Some((target_tile.x, target_tile.y)),
                        );
                    }
                    let ascent = ascent_speed > 1.0
                        && execution.target_owner != 0
                        && crate::execution::hero_effects::zagros_ascent_target(
                            &self.state,
                            execution.owner_id,
                            target_tile.x,
                            target_tile.y,
                        );
                    let tile_cost =
                        tile_cost * city_multiplier / if ascent { ascent_speed } else { 1.0 };

                    let tile = (target_tile.x, target_tile.y);
                    let mut tile_cost = tile_cost;
                    if nyabingi_possible
                        && terrain_type == TerrainType::Highland
                        && let Some((hero, percent)) =
                            crate::execution::hero_effects::nyabingi_support(
                                &self.state,
                                tile,
                                Some(execution.owner_id),
                            )
                    {
                        tile_cost *= 1.0 + f64::from(percent) / 100.0;
                        self.state.announce_leader_ability_to(
                            hero,
                            &[execution.target_owner, execution.owner_id],
                            Some(tile),
                        );
                    }

                    // Check if we can afford this tile on this tick using expectation-invariant deterministic RNG
                    if budget < tile_cost {
                        let fraction = budget / tile_cost;
                        let roll = execution.rng.next_int(0, 1000) as f64 / 1000.0;
                        if roll < fraction {
                            budget = 0.0; // Round up: successfully conquer, consume remaining budget
                        } else {
                            // Round down: keep the tile for next tick but let cheaper
                            // tiles behind it advance now. Re-pushing into the heap here
                            // would pop the same head again this tick, so defer the push.
                            pending_frontier
                                .entry((target_tile.x, target_tile.y))
                                .or_insert(target_tile);
                            deferred_tiles.push(target_tile);
                            continue;
                        }
                    } else {
                        budget -= tile_cost;
                    }

                    if intercession_possible
                        && execution.target_owner != 0
                        && self
                            .building_grid
                            .iter_in_range(target_tile.x, target_tile.y, 0)
                            .any(|city| city.x == target_tile.x && city.y == target_tile.y)
                        && let Some(city) = self.buildings.iter().copied().find(|b| {
                            b.kind == crate::game::BuildingKind::City
                                && u64::from(b.tile_idx) == tile_idx
                                && b.owner_id == execution.target_owner
                        })
                        && let Some(loss) = crate::execution::hero_effects::intercede_for_city(
                            &mut self.state,
                            &mut self.hero_claims,
                            city,
                            execution.owner_id,
                        )
                    {
                        execution.troops = (execution.troops - loss).max(0.0);
                        push_pending_tile(
                            &mut pending_frontier,
                            &mut execution.to_conquer,
                            target_tile,
                        );
                        break;
                    }

                    let terrain_loss =
                        terrain_attacker_loss(&self.state, execution.owner_id, terrain_type);
                    let city_loss = city_attacker_loss(
                        &self.state,
                        &self.building_grid,
                        (target_tile.x, target_tile.y),
                        execution.owner_id,
                    );
                    let coast_loss = coast_attacker_loss(
                        &self.state,
                        (target_tile.x, target_tile.y),
                        execution.owner_id,
                    );
                    let landing_loss =
                        landing_attacker_loss(&self.state, execution.owner_id, execution.landed);
                    if ascent
                        || terrain_loss != 1.0
                        || city_loss != 1.0
                        || target_loss != 1.0
                        || coast_loss != 1.0
                        || landing_loss != 1.0
                    {
                        self.state.announce_leader_ability_to(
                            execution.owner_id,
                            &[execution.target_owner],
                            Some((target_tile.x, target_tile.y)),
                        );
                    }
                    let terrain_multiplier =
                        terrain_loss_multiplier(terrain_type, &self.state.config) * terrain_loss;
                    // Hero city-tile, coast, landing and target loss abilities scale the same per-tile cost.
                    let loss_multiplier =
                        terrain_multiplier * city_loss * target_loss * coast_loss * landing_loss;

                    let mut def_loss = 0.0;
                    if execution.target_owner == 0 {
                        let mut loss = self.state.config.attack_cost_neutral * loss_multiplier
                            / troop_strength;
                        if steppe_discount > 0.0
                            && loss > 0.0
                            && crate::execution::hero_effects::contested_steppe(
                                &self.state,
                                execution.owner_id,
                                target_tile.x,
                                target_tile.y,
                            )
                        {
                            loss *= 1.0 - steppe_discount;
                            self.state.announce_leader_ability_to(
                                execution.owner_id,
                                &[],
                                Some((target_tile.x, target_tile.y)),
                            );
                        }
                        execution.troops -= loss;
                    } else {
                        // PvP: Combat resolution
                        // Hero tower-defense ability scales the towers' extra losses.
                        let tower_defense = self
                            .state
                            .player(execution.target_owner)
                            .map_or(1.0, |player| {
                                player.leader.tower_loss_multiplier(Side::Defender)
                            });
                        let mut defender_army = 1.0;
                        if let Some(target_player) = self.state.player(execution.target_owner)
                            && target_player.tile_count > 0
                        {
                            // Defender loses proportional to their troop density.
                            // Clamp to 0: if troops went negative from multi-attack drain,
                            // a negative def_loss would ADD troops to the defender on
                            // subtract, compounding per tick and diverging across clients.
                            def_loss =
                                target_player.troops.max(0.0) / target_player.tile_count as f64;
                            defender_army = defender_army_loss_multiplier(
                                target_player.troops,
                                target_player.tile_count,
                                execution.troops,
                            );
                        }

                        // Defense posts increase attacker losses slightly. The defender's
                        // tower ability raises that extra, the attacker's tower siege lowers it.
                        let tower_siege =
                            self.state.player(execution.owner_id).map_or(1.0, |player| {
                                player.leader.tower_loss_multiplier(Side::Attacker)
                            });
                        let tower_extra =
                            (defense.attacker_loss_multiplier - 1.0) * tower_defense * tower_siege;
                        let tile = Some((target_tile.x, target_tile.y));
                        if defense.attacker_loss_multiplier > 1.0 {
                            if tower_defense != 1.0 {
                                self.state.announce_leader_ability_to(
                                    execution.target_owner,
                                    &[execution.owner_id],
                                    tile,
                                );
                            }
                            if tower_siege != 1.0 {
                                self.state.announce_leader_ability_to(
                                    execution.owner_id,
                                    &[execution.target_owner],
                                    tile,
                                );
                            }
                        }
                        let recapture = recapture_multiplier(
                            &self.state,
                            execution.owner_id,
                            execution.target_owner,
                        );
                        if recapture != 1.0 {
                            self.state.announce_leader_ability_to(
                                execution.owner_id,
                                &[execution.target_owner],
                                tile,
                            );
                        }
                        // Hero defense strength makes each tile cost more, as attack strength makes it cost less.
                        let mut atk_loss = (self.state.config.attack_cost_enemy
                            * loss_multiplier
                            * defender_army
                            * (1.0 + tower_extra)
                            * recapture)
                            * defense_strength
                            / troop_strength;

                        if atk_loss > 0.0
                            && let Some(ally) =
                                crate::execution::hero_effects::joint_front_supporter(
                                    &self.state,
                                    &pact_allies,
                                    (target_tile.x, target_tile.y),
                                )
                        {
                            atk_loss *= pact_loss;
                            self.state.announce_leader_ability_to(
                                execution.owner_id,
                                &[execution.target_owner, ally],
                                tile,
                            );
                        }
                        if let Some(multiplier) = regional_defense
                            && atk_loss > 0.0
                            && atk_loss < execution.troops
                        {
                            atk_loss *= multiplier;
                            self.state.announce_leader_ability_to(
                                execution.target_owner,
                                &[execution.owner_id],
                                tile,
                            );
                        }
                        let captured = atk_loss.min(execution.troops.max(0.0))
                            * crate::execution::hero_effects::mounted_defense_capture_rate(
                                &self.state,
                                execution.target_owner,
                                execution.owner_id,
                            );
                        if captured > 0.0
                            && let Some(defender) = self.state.player_mut(execution.target_owner)
                        {
                            let before = defender.troops;
                            defender.credit_troops_capped(captured, defender.max_troops);
                            if defender.troops > before {
                                self.state.announce_leader_ability_to(
                                    execution.target_owner,
                                    &[execution.owner_id],
                                    tile,
                                );
                            }
                        }
                        #[cfg(target_arch = "wasm32")]
                        if self.match_analytics_enabled {
                            let sample = self
                                .match_combat_by_pair
                                .entry((execution.owner_id, execution.target_owner))
                                .or_default();
                            sample.attack_multiplier_total += troop_strength;
                            sample.defense_multiplier_total += defense_strength;
                            sample.troops_committed_total += execution.troops.max(0.0);
                            sample.attacker_troops_lost += atk_loss.min(execution.troops.max(0.0));
                            sample.defender_troops_lost += def_loss;
                            sample.tiles_captured = sample.tiles_captured.saturating_add(1);
                        }
                        execution.troops -= atk_loss;

                        // Deduct from defender
                        if let Some(target_player) = self.state.player_mut(execution.target_owner) {
                            target_player.troops = (target_player.troops - def_loss).max(0.0);
                        }
                    }

                    execution.troops = execution.troops.max(0.0);

                    // Enqueue new neutral/enemy neighbors that touch our newly acquired tile
                    let is_odd = (target_tile.y % 2) != 0;
                    let deltas = if is_odd {
                        [(1, 0), (-1, 0), (0, -1), (1, -1), (0, 1), (1, 1)]
                    } else {
                        [(1, 0), (-1, 0), (-1, -1), (0, -1), (-1, 1), (0, 1)]
                    };
                    for &(dx, dy) in &deltas {
                        let nx = target_tile.x as i32 + dx;
                        let ny = target_tile.y as i32 + dy;
                        if nx >= 0 && nx < map_w as i32 && ny >= 0 && ny < map_h as i32 {
                            let nx = nx as u32;
                            let ny = ny as u32;
                            if self.state.map.owner_id(nx, ny) != execution.target_owner {
                                continue;
                            }
                            if !self.state.map.terrain[self.state.map.ref_id(nx, ny)].is_land() {
                                continue;
                            }

                            // How many tiles bordering (nx, ny) are owned by the attacker?
                            let mut num_owned_by_me = 0;
                            let n_is_odd = !ny.is_multiple_of(2);
                            let n_deltas = if n_is_odd {
                                [(1, 0), (-1, 0), (0, -1), (1, -1), (0, 1), (1, 1)]
                            } else {
                                [(1, 0), (-1, 0), (-1, -1), (0, -1), (-1, 1), (0, 1)]
                            };
                            for &(ndx, ndy) in &n_deltas {
                                let nnx = nx as i32 + ndx;
                                let nny = ny as i32 + ndy;
                                if nnx >= 0
                                    && nnx < map_w as i32
                                    && nny >= 0
                                    && nny < map_h as i32
                                    && self.state.map.owner_id(nnx as u32, nny as u32)
                                        == execution.owner_id
                                {
                                    num_owned_by_me += 1;
                                }
                            }

                            let terrain = self.state.map.terrain_type(nx, ny);
                            let mut prio =
                                execution.calc_priority(num_owned_by_me, terrain, tick_now);
                            if execution.target_owner != 0 {
                                prio += self.defense_grid.priority_bonus(
                                    nx,
                                    ny,
                                    map_w,
                                    execution.target_owner,
                                    execution.owner_id,
                                    self.state.seed,
                                    &self.state.config,
                                ) as i64;
                            }
                            prio += crate::execution::directional_bias(execution.focus, nx, ny);
                            let seq = execution.insert_seq_counter;
                            execution.insert_seq_counter =
                                execution.insert_seq_counter.wrapping_add(1);

                            push_pending_tile(
                                &mut pending_frontier,
                                &mut execution.to_conquer,
                                PrioritizedTile {
                                    priority: prio,
                                    insert_seq: seq,
                                    x: nx,
                                    y: ny,
                                },
                            );
                        }
                    }

                    // VALID CONQUEST
                    // Apply change AFTER enqueuing neighbors
                    // This ensures new neighbors don't artificially lower their priority by counting this tile as friendly yet!
                    // Guaranteed BFS spread without DFS spikes!
                    let (eliminated, candidates) = self.state.set_tile_owner_for_execution(
                        target_tile.x,
                        target_tile.y,
                        execution.owner_id,
                    );
                    elimination_candidates.extend(
                        eliminated
                            .into_iter()
                            // On the last tile, def_loss is the entire defending reserve.
                            .map(|(victim, x, y)| {
                                (victim, execution.owner_id, x, y, Some(def_loss))
                            }),
                    );
                    if let Some(change) = candidates {
                        territory_changes.push(change);
                    }

                    if self.state.player(execution.owner_id).is_some_and(|player| {
                        player.leader.has_resource_bonus_from(Source::Territory)
                    }) {
                        self.state.announce_leader_ability(
                            execution.owner_id,
                            Some((target_tile.x, target_tile.y)),
                        );
                    }

                    if trading_post_raid
                        && self
                            .building_grid
                            .iter_non_city_in_range(target_tile.x, target_tile.y, 0)
                            .any(|entry| {
                                entry.kind == crate::game::BuildingKind::TradingPost
                                    && entry.x == target_tile.x
                                    && entry.y == target_tile.y
                            })
                        && let Some(trading_post) =
                            self.buildings.iter().copied().find(|building| {
                                building.kind == crate::game::BuildingKind::TradingPost
                                    && building.owner_id == execution.target_owner
                                    && u64::from(building.tile_idx) == tile_idx
                            })
                    {
                        crate::execution::hero_effects::raid_captured_trading_post(
                            &mut self.state,
                            &mut self.hero_claims,
                            execution,
                            trading_post,
                        );
                    }

                    // A player whose leader can recapture opens its counterattack window when it loses a city.
                    if self
                        .building_grid
                        .city_covers_tile(target_tile.x, target_tile.y)
                        && let Some(victim) = self.state.player_mut(execution.target_owner)
                        && victim.leader.has_attacker_loss(LossWhen::RecaptureWindow)
                    {
                        victim.recapture_target = execution.owner_id;
                        victim.recapture_ticks = RECAPTURE_WINDOW_TICKS;
                    }

                    // Send event
                    self.state.events.push(GameEvent::TileCaptured {
                        x: target_tile.x,
                        y: target_tile.y,
                        new_owner: execution.owner_id,
                        previous_owner: execution.target_owner,
                        troops: execution.troops,
                    });

                    if surge_cooldown_ok
                        && tactical_surges.is_empty()
                        && execution.target_owner != 0
                        && execution.troops >= 40.0
                        && self.state.player(execution.owner_id).is_some_and(|p| {
                            p.player_type == crate::player::PlayerType::Human && !p.is_ai_controlled
                        })
                    {
                        let surge_sample = stable_tile_sample(
                            self.state.seed ^ tick_now,
                            execution.owner_id,
                            execution.target_owner,
                            tile_idx,
                            0x5A17_B117_C45C_AD31,
                        );
                        if surge_sample < 0.045 {
                            let bonus = (execution.troops * 0.22).clamp(120.0, 600.0);
                            execution.troops += bonus;
                            tactical_surges.push((
                                execution.owner_id,
                                target_tile.x,
                                target_tile.y,
                                bonus.round() as u32,
                            ));
                        }
                    }

                    if execution.target_owner != 0
                        && defender_tile_count == finish_threshold.saturating_add(1)
                        && !finish_protected_by_campaign(
                            execution.target_owner,
                            held_target,
                            &pre_defeat_targets,
                            pre_defeat_pending,
                        )
                        && can_finish_attack_pair(
                            &self.state,
                            execution.owner_id,
                            execution.target_owner,
                        )
                    {
                        finishing_victims.insert(u32::from(execution.target_owner));
                        threshold_crossing_forces.push(FinishingForce {
                            victim_id: execution.target_owner,
                            owner_id: execution.owner_id,
                            attack_id: execution.id,
                            troops: committed_force,
                            active_contact: false,
                        });
                        break;
                    }
                } else {
                    // Preserve an exhausted force until the next tick when this tick's
                    // budget was fully spent, or when tiles were deferred: the next pass
                    // performs the ordinary refund or retries the deferred head.
                    if budget <= 0.0 || !deferred_tiles.is_empty() {
                        break;
                    }
                    let refund = execution.troops.max(0.0);
                    if refund > 0.0 && refund.is_finite() {
                        let tile = self
                            .state
                            .player(execution.target_owner)
                            .and_then(|p| p.home)
                            .or_else(|| self.state.player(execution.owner_id).and_then(|p| p.home))
                            .unwrap_or((0, 0));
                        if let Some(returned) = self.state.player_mut(execution.owner_id).map(|player| {
                            let before = player.troops;
                            player.credit_troops_capped(refund, player.max_troops);
                            player.troops - before
                        }) {
                            crate::execution::push_troops_returned(
                                &mut self.state,
                                execution.owner_id,
                                tile,
                                returned,
                                0.0,
                                false,
                            );
                        }
                    }
                    to_remove.push(i);
                    break;
                }
            }
            compact_pending_frontier(&mut execution.to_conquer, &pending_frontier);
            for tile in deferred_tiles {
                execution.to_conquer.push(tile);
            }
        }

        // Remove dead attacks in O(1) and re-sort to preserve deterministic order
        let has_removals = !to_remove.is_empty();
        for i in to_remove.into_iter().rev() {
            self.attacks.swap_remove(i);
        }
        if has_removals {
            self.attacks.sort_unstable_by_key(|a| a.id);
            self.ai_attack_index_dirty = true;
        }

        elimination_candidates.extend(
            self.annex_enclosed_components_with_finishes(
                territory_changes,
                finishing_victims,
                threshold_crossing_forces,
                finish_threshold,
                held_target,
                &pre_defeat_targets,
                pre_defeat_pending,
            )
            .into_iter()
            .map(|(victim, conqueror, x, y)| (victim, conqueror, x, y, None)),
        );
        for (player_id, tx, ty, bonus_troops) in tactical_surges {
            let chain_step = self.record_blitz_cascade_tick();
            self.state.events.push(GameEvent::TacticalSurge {
                player_id,
                tile_x: tx,
                tile_y: ty,
                bonus_troops,
                chain_step,
            });
        }

        for (victim, conqueror, x, y, last_defenders) in elimination_candidates {
            crate::execution::hero_effects::recruit_conquered_reserves(
                &mut self.state,
                conqueror,
                victim,
                (x, y),
                last_defenders,
            );
            if self.state.config.tutorial {
                self.inject_campaign_troop_cascade(conqueror, victim);
                if self.state.player(victim).is_some_and(|p| {
                    p.player_type == crate::player::PlayerType::Human && !p.is_ai_controlled
                }) {
                    self.calibrate_campaign_near_miss(victim);
                }
            }
            self.eliminate_player(victim, conqueror, x, y, false);
        }
        self.hero_coastal_foundings();
        self.campaign_pre_defeat_pending = pre_defeat_pending;
    }

    fn inject_campaign_troop_cascade(&mut self, conqueror_id: u16, victim_id: u16) {
        let Some(conqueror) = self.state.player(conqueror_id) else {
            return;
        };
        if conqueror.player_type != crate::player::PlayerType::Human || conqueror.is_ai_controlled {
            return;
        }
        let Some(&bonus) = self.campaign_troop_loot_bonus.get(&victim_id) else {
            return;
        };
        if bonus == 0 {
            return;
        }
        if let Some(best_attack) = self
            .attacks
            .iter_mut()
            .filter(|a| a.owner_id == conqueror_id && !a.retreating && a.troops > 0.0)
            .max_by(|a, b| a.troops.total_cmp(&b.troops))
        {
            best_attack.troops += f64::from(bonus);
            self.campaign_troop_loot_bonus.remove(&victim_id);
        }
    }

    fn calibrate_campaign_near_miss(&mut self, human_id: u16) {
        if self.campaign_near_miss_applied {
            return;
        }
        self.campaign_near_miss_applied = true;
        let mut best_enemy: Option<(u16, f64)> = None;
        for player in &self.state.players {
            if !player.alive
                || player.id == human_id
                || player.tile_count == 0
                || self.campaign_relations.get(&player.id)
                    == Some(&crate::protocol::CampaignRelation::Allied)
            {
                continue;
            }
            let start_troops = self
                .campaign_starting_troops
                .get(&player.id)
                .copied()
                .unwrap_or(player.troops)
                .max(1.0);
            let start_tiles = self
                .campaign_starting_tile_counts
                .get(&player.id)
                .copied()
                .unwrap_or(player.tile_count)
                .max(1);
            let troop_ratio = player.troops / start_troops;
            let tile_ratio = f64::from(player.tile_count) / f64::from(start_tiles);
            if troop_ratio <= 0.55 || tile_ratio <= 0.55 {
                let target_troops = (start_troops * 0.05).clamp(60.0, 220.0);
                if player.troops > target_troops {
                    let score = troop_ratio.min(tile_ratio);
                    if best_enemy.is_none_or(|(_, best_score)| score < best_score) {
                        best_enemy = Some((player.id, target_troops));
                    }
                }
            }
        }
        if let Some((enemy_id, target_troops)) = best_enemy
            && let Some(enemy) = self.state.player_mut(enemy_id)
        {
            enemy.troops = target_troops;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CAPTURE_COST_VARIATION, CAPTURE_COST_VARIATION_SALT, NEUTRAL_CAPTURE_SPEED_MULTIPLIER,
        attack_pacing_multiplier, compact_pending_frontier, endgame_conquest_multiplier,
        finishing_tile_threshold, neutral_expansion_pacing_multiplier, occupied_land_share,
        push_pending_tile, pvp_troop_speed_multiplier, terrain_capture_speed,
        terrain_loss_multiplier,
    };
    use crate::building::Building;
    use crate::execution::{AttackExecution, PrioritizedTile};
    use crate::game::{BuildingKind, GameEvent, GamePhase, GameState};
    use crate::game_config::{GameConfig, max_tiles_cap_for_troops};
    use crate::geo_entities::Target;
    use crate::map::{MapTile, TerrainType};
    use crate::player::{Player, PlayerType};
    use crate::rng::NextIntExt;
    use crate::water_components::WaterComponents;
    use std::collections::{BinaryHeap, HashSet};
    use wyrand::WyRand;

    #[test]
    fn conquest_expansion_keeps_only_the_best_pending_tile() {
        let first = PrioritizedTile {
            priority: 12,
            insert_seq: 4,
            x: 7,
            y: 9,
        };
        let better = PrioritizedTile {
            priority: 6,
            insert_seq: 12,
            x: 7,
            y: 9,
        };
        let mut pending = super::PendingFrontier::default();
        let mut heap = BinaryHeap::new();
        push_pending_tile(&mut pending, &mut heap, first);
        push_pending_tile(&mut pending, &mut heap, better);
        push_pending_tile(&mut pending, &mut heap, first);
        assert_eq!(pending.len(), 1);
        assert_eq!(heap.len(), 2);

        compact_pending_frontier(&mut heap, &pending);
        assert_eq!(heap.len(), 1);
        assert_eq!(heap.pop(), Some(std::cmp::max(first, better)));
    }

    fn finishing_fixture(
        victim_id: u16,
        victim_tiles: &[(u32, u32)],
        attacker_tiles: &[(u16, u32, u32)],
    ) -> crate::engine::SowEngine {
        let mut config = GameConfig {
            random_spawn: true,
            tick_rate_ms: 100.0,
            global_speed_multiplier: 0.0,
            ..Default::default()
        };
        config.bot_difficulty = crate::game_config::BotDifficulty::Vanilla;
        let mut state = GameState::new(3, 64, 32, config);
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x80));
        let mut player_ids = vec![victim_id];
        player_ids.extend(attacker_tiles.iter().map(|(id, _, _)| *id));
        player_ids.sort_unstable();
        player_ids.dedup();
        for id in player_ids {
            let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &state.config);
            player.troops = 10_000.0;
            player.max_troops = 20_000.0;
            state.register_player(player);
        }
        for &(owner_id, x, y) in attacker_tiles {
            state.set_tile_owner(x, y, owner_id);
        }
        for &(x, y) in victim_tiles {
            state.set_tile_owner(x, y, victim_id);
        }
        state.map.compute_shorelines();
        crate::engine::SowEngine::new(state, WaterComponents::default())
    }

    fn add_test_attack(
        engine: &mut crate::engine::SowEngine,
        id: u64,
        owner_id: u16,
        target_owner: u16,
        troops: f64,
        target_tile: (u32, u32),
    ) {
        engine.add_attack(AttackExecution {
            id,
            owner_id,
            target_owner,
            created_tick: 0,
            troops,
            to_conquer: BinaryHeap::from([PrioritizedTile {
                priority: i64::MAX,
                insert_seq: id as u32,
                x: target_tile.0,
                y: target_tile.1,
            }]),
            insert_seq_counter: 1,
            rng: WyRand::new(id),
            retreating: false,
            landed: false,
            focus: None,
        });
    }

    fn scattered_victim_tiles(count: usize) -> Vec<(u32, u32)> {
        (0..count)
            .map(|index| {
                if index == 0 {
                    (10, 10)
                } else {
                    (20 + index as u32 * 3, 20)
                }
            })
            .collect()
    }

    #[test]
    fn finishing_threshold_interpolates_at_simulation_time_boundaries() {
        for (tick, expected) in [
            (0, 8),
            (107, 8),
            (108, 9),
            (600, 13),
            (1_200, 19),
            (1_800, 24),
            (2_400, 30),
            (2_999, 35),
            (3_000, 36),
            (10_000, 36),
        ] {
            assert_eq!(
                finishing_tile_threshold(tick, 100.0),
                expected,
                "tick={tick}"
            );
        }
        assert_eq!(finishing_tile_threshold(900, 200.0), 24);
        assert_eq!(finishing_tile_threshold(1_500, 200.0), 36);
    }

    #[test]
    fn finishing_threshold_is_cached_per_simulation_tick() {
        let mut engine = finishing_fixture(2, &[(10, 10)], &[(1, 9, 10)]);

        assert_eq!(engine.current_finish_threshold(), 8);
        let first_tick_cache = engine.finish_threshold_cache;
        assert_eq!(engine.current_finish_threshold(), 8);
        assert_eq!(engine.finish_threshold_cache, first_tick_cache);

        engine.state.tick = 1_800;
        assert_eq!(engine.current_finish_threshold(), 24);
        let new_tick_cache = engine.finish_threshold_cache;
        engine.state.config.tick_rate_ms = 200.0;
        assert_eq!(engine.current_finish_threshold(), 36);
        assert_ne!(engine.finish_threshold_cache, new_tick_cache);
    }

    #[test]
    fn eight_or_fewer_tiles_finish_under_attack_for_every_entity_type_and_difficulty() {
        use crate::game_config::BotDifficulty::{Terminator, Vanilla};

        for difficulty in [Vanilla, Terminator] {
            for player_type in [PlayerType::Human, PlayerType::Nation, PlayerType::Bot] {
                for tile_count in [7, 8, 9] {
                    let victim_tiles = scattered_victim_tiles(tile_count);
                    let mut engine = finishing_fixture(2, &victim_tiles, &[(1, 9, 10)]);
                    engine.state.config.bot_difficulty = difficulty;
                    engine.state.player_mut(2).unwrap().player_type = player_type;
                    add_test_attack(&mut engine, 1, 1, 2, 500.0, (10, 10));

                    engine.execute_combat_using(|_, _| 1, |_, _, _| 1.0);

                    let victim = engine.state.player(2).unwrap();
                    assert_eq!(
                        victim.alive,
                        tile_count > 8,
                        "{difficulty:?}/{player_type:?}/{tile_count}"
                    );
                    assert_eq!(victim.deaths, u32::from(tile_count <= 8));
                    if tile_count <= 8 {
                        assert_eq!(victim.tile_count, 0);
                        assert_eq!(engine.state.player(1).unwrap().kills, 1);
                        assert_eq!(
                            engine
                                .state
                                .events
                                .iter()
                                .filter_map(GameEvent::tile_capture_summary)
                                .filter(|capture| capture.previous_owner == 2)
                                .map(|capture| capture.tile_count as usize)
                                .sum::<usize>(),
                            tile_count as usize
                        );
                    } else {
                        assert_eq!(victim.tile_count, tile_count as u32);
                        assert_eq!(engine.state.player(1).unwrap().kills, 0);
                        assert!(engine.state.events.iter().all(|event| !matches!(
                            event,
                            GameEvent::PlayerEliminated { player_id: 2, .. }
                        )));
                    }
                }
            }
        }
    }

    #[test]
    fn small_unattacked_owners_and_neutral_expansion_alone_do_not_finish() {
        let victim_tiles = scattered_victim_tiles(8);
        let mut engine = finishing_fixture(2, &victim_tiles, &[(1, 8, 10)]);
        let (_, neutral_capture) = engine.state.set_tile_owner_for_execution(9, 10, 1);
        engine.annex_enclosed_components(neutral_capture.into_iter().collect());
        assert!(engine.state.player(2).unwrap().alive);
        assert_eq!(engine.state.player(2).unwrap().tile_count, 8);
        assert_eq!(engine.state.player(1).unwrap().kills, 0);
    }

    #[test]
    fn rising_threshold_finishes_a_target_that_remained_under_attack() {
        let victim_tiles = scattered_victim_tiles(12);
        let mut engine = finishing_fixture(2, &victim_tiles, &[(1, 9, 10)]);
        engine.state.tick = 428;
        add_test_attack(&mut engine, 1, 1, 2, 500.0, (10, 10));

        engine.execute_combat_using(|_, _| 1, |_, _, _| 1.0);
        assert!(engine.state.player(2).unwrap().alive);
        assert_eq!(engine.state.player(2).unwrap().tile_count, 12);
        assert_eq!(engine.attacks.len(), 1);

        engine.state.tick = 429;
        engine.execute_combat_using(|_, _| 1, |_, _, _| 1.0);
        assert!(!engine.state.player(2).unwrap().alive);
        assert_eq!(engine.state.player(2).unwrap().tile_count, 0);
        assert_eq!(engine.state.player(1).unwrap().kills, 1);
    }

    #[test]
    fn five_minute_threshold_finishes_thirty_six_tiles_but_not_thirty_seven() {
        for tile_count in [35, 36, 37] {
            let victim_tiles = std::iter::once((10, 10))
                .chain(
                    (0..tile_count - 1)
                        .map(|index| (20 + (index % 20) as u32 * 2, 10 + (index / 20) as u32 * 2)),
                )
                .collect::<Vec<_>>();
            let mut engine = finishing_fixture(2, &victim_tiles, &[(1, 9, 10)]);
            engine.state.tick = 3_000;
            add_test_attack(&mut engine, 1, 1, 2, 500.0, (10, 10));

            engine.execute_combat_using(|_, _| 1, |_, _, _| 1.0);

            let finished = tile_count <= 36;
            assert_eq!(engine.state.player(2).unwrap().alive, !finished);
            assert_eq!(
                engine.state.player(2).unwrap().tile_count,
                if finished { 0 } else { tile_count as u32 }
            );
            assert_eq!(engine.state.player(1).unwrap().kills, u32::from(finished));
        }
    }

    #[test]
    fn conquest_that_crosses_the_threshold_finishes_in_the_same_batch() {
        let victim_tiles = scattered_victim_tiles(9);
        let mut engine = finishing_fixture(2, &victim_tiles, &[(1, 9, 10)]);
        engine.state.config.global_speed_multiplier = 1.0;
        engine.state.player_mut(2).unwrap().troops = 0.0;
        engine.add_attack(AttackExecution {
            id: 1,
            owner_id: 1,
            target_owner: 2,
            created_tick: 0,
            troops: 1_000_000.0,
            to_conquer: BinaryHeap::from([PrioritizedTile {
                priority: i64::MAX,
                insert_seq: 0,
                x: 10,
                y: 10,
            }]),
            insert_seq_counter: 1,
            rng: WyRand::new(1),
            retreating: false,
            landed: false,
            focus: None,
        });

        engine.execute_combat_using(|_, _| 1, |_, _, _| 100.0);

        assert!(!engine.state.player(2).unwrap().alive);
        assert_eq!(engine.state.player(2).unwrap().tile_count, 0);
        assert_eq!(engine.state.player(1).unwrap().kills, 1);
        assert_eq!(engine.state.player(1).unwrap().tile_count, 10);
        assert_eq!(
            engine
                .state
                .events
                .iter()
                .filter_map(GameEvent::tile_capture_summary)
                .filter(|capture| capture.previous_owner == 2)
                .map(|capture| capture.tile_count as usize)
                .sum::<usize>(),
            9
        );
    }

    #[test]
    fn split_is_proportional_and_covers_scattered_coastal_components_once() {
        let victim_tiles = [
            (10, 10),
            (18, 10),
            (24, 20),
            (27, 20),
            (30, 20),
            (33, 20),
            (36, 20),
            (39, 20),
            (42, 20),
            (45, 20),
            (48, 20),
            (51, 20),
        ];
        let attacker_tiles = [(1, 9, 10), (1, 17, 10), (2, 19, 10)];
        let mut engine = finishing_fixture(3, &victim_tiles, &attacker_tiles);
        for (index, &(x, y)) in victim_tiles.iter().enumerate() {
            if index >= 2 && index % 3 == 2 {
                engine.state.map.terrain[(y * engine.state.map.width + (x - 1)) as usize] =
                    MapTile::from_byte(0x20);
            }
        }
        engine.state.map.compute_shorelines();
        assert!(
            engine.state.map.terrain[(20 * engine.state.map.width + 24) as usize].is_shoreline()
        );
        engine.state.tick = 1_800;
        add_test_attack(&mut engine, 1, 1, 3, 450.0, (10, 10));
        add_test_attack(&mut engine, 2, 1, 3, 450.0, (18, 10));
        add_test_attack(&mut engine, 3, 2, 3, 300.0, (18, 10));

        engine.execute_combat_using(|_, _| 1, |_, _, _| 1.0);

        assert!(!engine.state.player(3).unwrap().alive);
        assert_eq!(engine.state.player(1).unwrap().tile_count, 11);
        assert_eq!(engine.state.player(2).unwrap().tile_count, 4);
        assert_eq!(engine.state.player(1).unwrap().kills, 1);
        assert_eq!(engine.state.player(2).unwrap().assists, 1);
        let captured = engine
            .state
            .events
            .iter()
            .filter_map(GameEvent::tile_capture_summary)
            .filter(|capture| capture.previous_owner == 3)
            .collect::<Vec<_>>();
        assert_eq!(
            captured
                .iter()
                .filter(|capture| capture.new_owner == 1)
                .map(|capture| capture.tile_count)
                .sum::<u32>(),
            9
        );
        assert_eq!(
            captured
                .iter()
                .filter(|capture| capture.new_owner == 2)
                .map(|capture| capture.tile_count)
                .sum::<u32>(),
            3
        );
        assert_eq!(
            engine
                .state
                .events
                .iter()
                .filter(|event| matches!(event, GameEvent::PlayerEliminated { player_id: 3, .. }))
                .count(),
            1
        );

        engine.execute_combat_using(|_, _| 1, |_, _, _| 1.0);
        assert_eq!(engine.state.player(1).unwrap().kills, 1);
        assert_eq!(
            engine
                .state
                .events
                .iter()
                .filter(|event| matches!(event, GameEvent::PlayerEliminated { player_id: 3, .. }))
                .count(),
            1
        );
    }

    #[test]
    fn zero_tile_quota_attackers_still_receive_assist_rewards() {
        let victim_tiles = [(10, 10), (14, 10)];
        let attacker_tiles = [(1, 9, 10), (2, 13, 10), (3, 9, 11), (4, 13, 11)];
        let mut engine = finishing_fixture(5, &victim_tiles, &attacker_tiles);
        for (id, tile) in [(1, (10, 10)), (3, (10, 10)), (2, (14, 10)), (4, (14, 10))] {
            add_test_attack(&mut engine, u64::from(id), id, 5, 100.0, tile);
        }
        add_test_attack(&mut engine, 10, 5, 0, 100.0, (15, 10));
        let abandoned_landing = 25 * engine.state.map.width + 50;
        engine.add_fleet(crate::warp_fleet::WarpFleet::new(
            1,
            5,
            0,
            crate::game::UnitType::TransportShip,
            50.0,
            (2, abandoned_landing),
            vec![2, abandoned_landing],
        ));
        engine.add_fleet(crate::warp_fleet::WarpFleet::new(
            2,
            2,
            5,
            crate::game::UnitType::TransportShip,
            50.0,
            (3, abandoned_landing),
            vec![3, abandoned_landing],
        ));
        let initial_gold: Vec<f64> = (1..=4)
            .map(|id| engine.state.player(id).unwrap().gold)
            .collect();
        let bounty = engine.state.player(5).unwrap().gold;
        assert!(bounty > 0.0);

        engine.execute_combat_using(|_, _| 1, |_, _, _| 1.0);

        assert!(!engine.state.player(5).unwrap().alive);
        assert_eq!(engine.state.player(1).unwrap().kills, 1);
        assert_eq!(engine.state.player(1).unwrap().tile_count, 2);
        assert_eq!(engine.state.player(2).unwrap().tile_count, 2);
        let gains: Vec<f64> = (1..=4)
            .map(|id| engine.state.player(id).unwrap().gold - initial_gold[id as usize - 1])
            .collect();
        for id in 2..=4 {
            assert_eq!(engine.state.player(id).unwrap().assists, 1, "player {id}");
            assert!(gains[id as usize - 1] > 0.0, "player {id}");
        }
        // The victim's gold is split among everyone who fought, and none is lost.
        assert!((gains.iter().sum::<f64>() - bounty).abs() < 1e-9);
        assert!(
            engine
                .state
                .players
                .iter()
                .all(|player| { player.tile_conquests.get(&5).is_none() })
        );
        assert!(engine.attacks.is_empty());
        assert!(engine.fleets.is_empty());
        for _ in 0..10 {
            engine.execute_fleets();
        }
        assert_eq!(
            engine.state.map.owner_id(
                abandoned_landing % engine.state.map.width,
                abandoned_landing / engine.state.map.width
            ),
            0
        );
    }

    #[test]
    fn teams_alliances_and_campaign_holds_block_finishing() {
        use crate::protocol::Team;

        let victim_tiles = scattered_victim_tiles(8);
        for protection in [
            "same_team",
            "allied",
            "hold_last_tile",
            "watched",
            "pending",
        ] {
            let mut engine = finishing_fixture(2, &victim_tiles, &[(1, 9, 10)]);
            match protection {
                "same_team" => {
                    engine.state.player_mut(1).unwrap().team = Some(Team::BLUE);
                    engine.state.player_mut(2).unwrap().team = Some(Team::BLUE);
                }
                "allied" => engine.state.player_mut(1).unwrap().alliances.push(2),
                "hold_last_tile" => {
                    engine.campaign_assault = Some(crate::engine::CampaignAssaultState {
                        root_target: 2,
                        team: Team::RED,
                        include_allies: true,
                        preserve_relation: false,
                        hold_last_tile: true,
                        capacity_ratio: 1.0,
                        interval_ticks: 100,
                        next_tick: 100,
                        phase_index: 0,
                        attacker_ids: vec![1],
                        target_ids: vec![2],
                        wave_index: 0,
                        cycle_released_troops: Default::default(),
                        target_last_dispatched_wave: Default::default(),
                        focus_targets: Default::default(),
                        reserve_spawned: false,
                    });
                }
                "watched" => {
                    engine.campaign_pre_defeat_targets.insert(2);
                }
                "pending" => engine.campaign_pre_defeat_pending = Some(2),
                _ => unreachable!(),
            }
            add_test_attack(&mut engine, 1, 1, 2, 500.0, (10, 10));

            engine.execute_combat_using(|_, _| 1, |_, _, _| 1.0);

            assert!(engine.state.player(2).unwrap().alive, "{protection}");
            assert_eq!(
                engine.state.player(2).unwrap().tile_count,
                8,
                "{protection}"
            );
            assert_eq!(engine.state.player(1).unwrap().kills, 0, "{protection}");
        }
    }

    #[test]
    fn already_valid_campaign_attack_can_finish_an_enemy() {
        let victim_tiles = scattered_victim_tiles(8);
        let mut engine = finishing_fixture(2, &victim_tiles, &[(1, 9, 10)]);
        engine
            .campaign_relations
            .insert(1, crate::protocol::CampaignRelation::Allied);
        add_test_attack(&mut engine, 1, 1, 2, 500.0, (10, 10));

        engine.execute_combat_using(|_, _| 1, |_, _, _| 1.0);

        assert!(!engine.state.player(2).unwrap().alive);
        assert_eq!(engine.state.player(1).unwrap().kills, 1);
    }

    #[test]
    #[ignore = "wall-clock benchmark; run in release with --ignored --nocapture --test-threads=1"]
    fn neutral_annexation_combat_benchmark() {
        use std::hint::black_box;
        use std::time::Instant;

        const WIDTH: u32 = 512;
        const SAMPLES: usize = 201;
        for (name, enemy_x, captures, expected_captures, target_owner) in [
            ("open-neutral", 256, 256, 256, 0),
            ("large-open-frontier", 34, 1, 1, 0),
            ("same-victim-batch", 34, 256, 256, 0),
            ("pvp-open-frontier", 34, 256, 2346, 2),
        ] {
            let mut state = GameState::new(
                7,
                WIDTH,
                WIDTH,
                GameConfig {
                    tick_rate_ms: 100.0,
                    global_speed_multiplier: 1.0,
                    ..Default::default()
                },
            );
            state.phase = GamePhase::Playing;
            state.map.terrain.fill(MapTile::from_byte(0x80));
            for id in [1, 2] {
                let mut player = Player::new_human(id, format!("P{id}"), [1.0; 3], &state.config);
                player.leader = crate::player::Leader::of("caesar");
                state.register_player(player);
            }
            for y in 1..WIDTH - 1 {
                state.set_tile_owner(32, y, 1);
            }
            if target_owner == 2 {
                for y in 1..WIDTH - 1 {
                    state.set_tile_owner(33, y, 1);
                }
            }
            for y in 8..WIDTH - 8 {
                for x in enemy_x..WIDTH - 8 {
                    state.set_tile_owner(x, y, 2);
                }
            }
            let mut template = crate::engine::SowEngine::new(state, WaterComponents::default());
            let border_tiles = template.state.player(2).unwrap().border_tiles.count_ones();
            template.add_attack(AttackExecution {
                landed: false,
                id: 1,
                owner_id: 1,
                target_owner,
                created_tick: 0,
                troops: 1_000_000.0,
                to_conquer: (0..captures)
                    .map(|seq| PrioritizedTile {
                        priority: i64::MAX,
                        insert_seq: seq,
                        x: if target_owner == 0 { 33 } else { enemy_x },
                        y: 128 + seq,
                    })
                    .collect(),
                insert_seq_counter: captures,
                rng: WyRand::new(7),
                retreating: false,
                focus: None,
            });
            // Exclude setup/cloning and keep the capture count identical across rule changes.
            // Neutral tiles cost five at this troop strength; base budget is two.
            let mut samples = Vec::with_capacity(SAMPLES);
            for sample in 0..SAMPLES + 16 {
                let mut engine = template.clone();
                let started = Instant::now();
                engine.execute_combat_using(|_, _| 1, |_, _, _| 2.5 * f64::from(captures));
                let elapsed = started.elapsed().as_nanos();
                black_box(&engine);
                assert_eq!(
                    engine
                        .state
                        .events
                        .iter()
                        .filter_map(GameEvent::tile_capture_summary)
                        .map(|capture| capture.tile_count as usize)
                        .sum::<usize>(),
                    expected_captures as usize,
                    "{name}: benchmark workload changed"
                );
                assert!(engine.state.player(2).unwrap().alive);
                if sample >= 16 {
                    samples.push(elapsed);
                }
            }
            samples.sort_unstable();
            println!(
                "neutral annexation {name}: captures={expected_captures} border={border_tiles} median={}ns p95={}ns",
                samples[SAMPLES / 2],
                samples[SAMPLES * 95 / 100]
            );
        }
    }

    #[test]
    #[ignore = "wall-clock benchmark; run in release with --ignored --nocapture --test-threads=1"]
    fn progressive_finish_combat_benchmark() {
        use std::hint::black_box;
        use std::time::Instant;

        fn build_engine(
            victims: usize,
            tiles_per_victim: usize,
            tick: u64,
        ) -> crate::engine::SowEngine {
            let config = GameConfig {
                random_spawn: true,
                tick_rate_ms: 100.0,
                global_speed_multiplier: 0.0,
                ..Default::default()
            };
            let mut state = GameState::new(11, 512, 512, config);
            state.phase = GamePhase::Playing;
            state.tick = tick;
            state.map.terrain.fill(MapTile::from_byte(0x80));
            let player_count = if victims == 1 {
                2
            } else {
                (victims * 2) as u16
            };
            for id in 1..=player_count {
                state.register_player(Player::new_human(
                    id,
                    format!("P{id}"),
                    [1.0; 3],
                    &state.config,
                ));
            }
            let mut attacks = Vec::with_capacity(victims);
            for index in 0..victims {
                let (attacker_id, victim_id, x, y) = if victims == 1 {
                    (1, 2, 50, 100)
                } else {
                    let x = 8 + (index as u32 % 16) * 30;
                    let y = 8 + (index as u32 / 16) * 30;
                    ((index * 2 + 1) as u16, (index * 2 + 2) as u16, x, y)
                };
                state.set_tile_owner(x + 1, y, attacker_id);
                for tile in 0..tiles_per_victim {
                    state.set_tile_owner(x + 2 + tile as u32 * 2, y, victim_id);
                }
                attacks.push((attacker_id, victim_id, x + 2, y));
            }
            let mut engine = crate::engine::SowEngine::new(state, WaterComponents::default());
            for (index, (attacker_id, victim_id, x, y)) in attacks.into_iter().enumerate() {
                add_test_attack(
                    &mut engine,
                    index as u64 + 1,
                    attacker_id,
                    victim_id,
                    1_000.0,
                    (x, y),
                );
            }
            engine
        }

        const SAMPLES: usize = 201;
        for (name, victims, tiles_per_victim, tick, expected_defeated) in [
            ("no-finish-64", 64, 9, 0, 0),
            ("24-scattered", 1, 24, 3_000, 1),
            ("36-scattered", 1, 36, 3_000, 1),
            ("simultaneous-64", 64, 8, 0, 64),
        ] {
            let template = build_engine(victims, tiles_per_victim, tick);
            let mut samples = Vec::with_capacity(SAMPLES);
            for sample in 0..SAMPLES + 16 {
                let mut engine = template.clone();
                let started = Instant::now();
                engine.execute_combat();
                let elapsed = started.elapsed().as_nanos();
                black_box(&engine);
                let defeated = engine
                    .state
                    .players
                    .iter()
                    .filter(|player| !player.alive && player.id % 2 == 0)
                    .count();
                assert_eq!(defeated, expected_defeated, "{name}: finish count changed");
                if sample >= 16 {
                    samples.push(elapsed);
                }
            }
            samples.sort_unstable();
            println!(
                "progressive finish {name}: victims={victims} tiles_per_victim={tiles_per_victim} median={}ns p95={}ns",
                samples[SAMPLES / 2],
                samples[SAMPLES * 95 / 100]
            );
        }
    }

    #[test]
    fn occupied_land_share_uses_actual_land_and_handles_missing_land() {
        let mut state = GameState::new(1, 10, 10, GameConfig::default());
        state.map.terrain.fill(MapTile::from_byte(0x20));
        for y in 0..10 {
            for x in 0..2 {
                let idx = state.map.ref_id(x, y);
                state.map.terrain[idx] = MapTile::from_byte(0x80);
            }
        }
        state.total_land_tiles = 20;
        state.register_player(Player::new_human(1, "One".into(), [1.0; 3], &state.config));
        state.register_player(Player::new_human(2, "Two".into(), [0.5; 3], &state.config));
        for y in 0..5 {
            state.set_tile_owner(0, y, 1);
        }
        for y in 5..7 {
            state.set_tile_owner(1, y, 2);
        }

        assert_eq!(
            state
                .map
                .terrain
                .iter()
                .filter(|tile| tile.is_land())
                .count(),
            state.total_land_tiles as usize
        );
        assert!((occupied_land_share(&state) - 0.35).abs() < 1e-12);

        state.total_land_tiles = 0;
        assert_eq!(occupied_land_share(&state), 0.0);
    }

    #[test]
    fn neutral_occupancy_curve_hits_anchors_is_monotonic_and_bounded() {
        assert_eq!(neutral_expansion_pacing_multiplier(0.0), 0.70);
        assert_eq!(neutral_expansion_pacing_multiplier(0.10), 0.70);
        assert_eq!(neutral_expansion_pacing_multiplier(0.50), 1.00);
        assert_eq!(neutral_expansion_pacing_multiplier(0.90), 1.15);
        assert_eq!(neutral_expansion_pacing_multiplier(1.0), 1.15);
        assert_eq!(neutral_expansion_pacing_multiplier(f64::NAN), 0.70);
        assert_eq!(neutral_expansion_pacing_multiplier(-1.0), 0.70);
        assert_eq!(neutral_expansion_pacing_multiplier(2.0), 1.15);

        let shares = [0.0, 0.10, 0.25, 0.50, 0.70, 0.90, 1.0];
        for pair in shares.windows(2) {
            assert!(
                neutral_expansion_pacing_multiplier(pair[0])
                    <= neutral_expansion_pacing_multiplier(pair[1])
            );
        }
    }

    #[test]
    fn occupancy_pacing_only_changes_neutral_attacks() {
        assert!(
            (attack_pacing_multiplier(0, 0.70, NEUTRAL_CAPTURE_SPEED_MULTIPLIER) - 2.10).abs()
                < 1e-12
        );
        assert_eq!(
            attack_pacing_multiplier(0, 1.00, NEUTRAL_CAPTURE_SPEED_MULTIPLIER),
            3.00
        );
        assert!(
            (attack_pacing_multiplier(0, 1.15, NEUTRAL_CAPTURE_SPEED_MULTIPLIER) - 3.45).abs()
                < 1e-12
        );
        assert_eq!(attack_pacing_multiplier(0, 0.70, 1.0), 0.70);
        assert_eq!(
            attack_pacing_multiplier(2, 0.70, NEUTRAL_CAPTURE_SPEED_MULTIPLIER),
            1.0
        );
        assert_eq!(
            attack_pacing_multiplier(2, 1.15, NEUTRAL_CAPTURE_SPEED_MULTIPLIER),
            1.0
        );
    }

    fn multi_neutral_attack_engine(
        seed: u64,
        initial_occupied_share: f64,
    ) -> crate::engine::SowEngine {
        const WIDTH: u32 = 100;
        const HEIGHT: u32 = 100;
        const LAND_WIDTH: u32 = 80;
        const TOTAL_LAND: u32 = LAND_WIDTH * HEIGHT;

        let mut config = GameConfig::default();
        config.map_width = WIDTH;
        config.map_height = HEIGHT;
        let mut state = GameState::new(seed, WIDTH, HEIGHT, config);
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x80));
        for y in 0..HEIGHT {
            for x in LAND_WIDTH..WIDTH {
                let idx = state.map.ref_id(x, y);
                state.map.terrain[idx] = MapTile::from_byte(0x20);
            }
        }
        state.total_land_tiles = TOTAL_LAND;
        for (player_id, name) in [(1, "One"), (2, "Two"), (3, "Filler")] {
            state.register_player(Player::new_human(
                player_id,
                name.into(),
                [1.0; 3],
                &state.config,
            ));
        }

        for x in 20..68 {
            state.set_tile_owner(x, 30, 1);
            state.set_tile_owner(x, 70, 2);
        }

        let target_occupied_tiles = (f64::from(TOTAL_LAND) * initial_occupied_share).round() as u64;
        let mut occupied_tiles: u64 = state
            .players
            .iter()
            .map(|player| u64::from(player.tile_count))
            .sum();
        'fill: for y in 0..HEIGHT {
            for x in 0..LAND_WIDTH {
                let protected =
                    (18..70).contains(&x) && ((28..33).contains(&y) || (68..73).contains(&y));
                if !protected && state.map.owner_id(x, y) == 0 {
                    if occupied_tiles >= target_occupied_tiles {
                        break 'fill;
                    }
                    state.set_tile_owner(x, y, 3);
                    occupied_tiles += 1;
                }
            }
        }
        assert_eq!(occupied_tiles, target_occupied_tiles);
        assert!((occupied_land_share(&state) - initial_occupied_share).abs() < 1e-12);
        assert_eq!(
            state
                .map
                .terrain
                .iter()
                .filter(|tile| tile.is_land())
                .count(),
            TOTAL_LAND as usize
        );

        let mut engine = crate::engine::SowEngine::new(state, WaterComponents::default());
        for (id, owner_id, y) in [(1, 1, 31), (2, 2, 71)] {
            let to_conquer = (20..68)
                .enumerate()
                .map(|(seq, x)| PrioritizedTile {
                    priority: 0,
                    insert_seq: seq as u32,
                    x,
                    y,
                })
                .collect();
            engine.add_attack(AttackExecution {
                landed: false,
                id,
                owner_id,
                target_owner: 0,
                created_tick: 0,
                troops: 25_000.0,
                to_conquer,
                insert_seq_counter: 48,
                rng: WyRand::new(seed.wrapping_add(u64::from(owner_id))),
                retreating: false,
                focus: None,
            });
        }
        engine
    }

    fn multi_neutral_attack_capture_rate(
        seed: u64,
        initial_occupied_share: f64,
        neutral_capture_speed_multiplier: f64,
        fixed_frontier: bool,
    ) -> (f64, Vec<u32>) {
        multi_neutral_attack_capture_rate_for_ticks(
            seed,
            initial_occupied_share,
            neutral_capture_speed_multiplier,
            fixed_frontier,
            5,
        )
    }

    fn multi_neutral_attack_capture_rate_for_ticks(
        seed: u64,
        initial_occupied_share: f64,
        neutral_capture_speed_multiplier: f64,
        fixed_frontier: bool,
        ticks: u64,
    ) -> (f64, Vec<u32>) {
        let mut engine = multi_neutral_attack_engine(seed, initial_occupied_share);
        let initial_frontier_size = engine
            .attacks
            .first()
            .map_or(1, |attack| attack.to_conquer.len());
        let mut captures = 0u64;
        for tick in 0..ticks {
            engine.state.tick = tick;
            engine.state.events.clear();
            let neutral_pacing =
                neutral_expansion_pacing_multiplier(occupied_land_share(&engine.state));
            engine.execute_combat_using(
                move |attack, _| {
                    if fixed_frontier {
                        initial_frontier_size
                    } else {
                        attack.to_conquer.len()
                    }
                },
                move |_, attack, _| {
                    attack_pacing_multiplier(
                        attack.target_owner,
                        neutral_pacing,
                        neutral_capture_speed_multiplier,
                    )
                },
            );
            captures += engine
                .state
                .events
                .iter()
                .filter_map(crate::game::GameEvent::tile_capture_summary)
                .map(|capture| u64::from(capture.tile_count))
                .sum::<u64>();
        }
        let duration_seconds = ticks as f64 * f64::from(engine.state.config.tick_rate_ms) / 1000.0;
        let final_tiles = engine
            .state
            .players
            .iter()
            .map(|player| player.tile_count)
            .collect();
        (captures as f64 / duration_seconds, final_tiles)
    }

    #[test]
    fn global_occupancy_curve_speeds_neutral_multi_attacks_deterministically() {
        for seed in 1..=3 {
            let early_baseline = multi_neutral_attack_capture_rate(seed, 0.10, 1.0, false);
            let middle_baseline = multi_neutral_attack_capture_rate(seed, 0.50, 1.0, false);
            let late_baseline = multi_neutral_attack_capture_rate(seed, 0.90, 1.0, false);
            let early = multi_neutral_attack_capture_rate(
                seed,
                0.10,
                NEUTRAL_CAPTURE_SPEED_MULTIPLIER,
                false,
            );
            let middle = multi_neutral_attack_capture_rate(
                seed,
                0.50,
                NEUTRAL_CAPTURE_SPEED_MULTIPLIER,
                false,
            );
            let late = multi_neutral_attack_capture_rate(
                seed,
                0.90,
                NEUTRAL_CAPTURE_SPEED_MULTIPLIER,
                false,
            );
            assert!(early.0 < middle.0, "seed {seed}: {early:?} >= {middle:?}");
            assert!(middle.0 < late.0, "seed {seed}: {middle:?} >= {late:?}");
            assert!(
                early.0 > early_baseline.0
                    && middle.0 > middle_baseline.0
                    && late.0 > late_baseline.0,
                "seed {seed}: tripled neutral speed must increase capture rate at each occupancy"
            );
            println!(
                "global_neutral_pacing seed={seed} occupied=10/50/90 baseline_captures_per_second={:.2}/{:.2}/{:.2} accelerated_captures_per_second={:.2}/{:.2}/{:.2} ratios={:.3}/{:.3}/{:.3}",
                early_baseline.0,
                middle_baseline.0,
                late_baseline.0,
                early.0,
                middle.0,
                late.0,
                early.0 / early_baseline.0,
                middle.0 / middle_baseline.0,
                late.0 / late_baseline.0,
            );
            assert_eq!(
                early_baseline,
                multi_neutral_attack_capture_rate(seed, 0.10, 1.0, false)
            );
            assert_eq!(
                middle_baseline,
                multi_neutral_attack_capture_rate(seed, 0.50, 1.0, false)
            );
            assert_eq!(
                late_baseline,
                multi_neutral_attack_capture_rate(seed, 0.90, 1.0, false)
            );
            assert_eq!(
                early,
                multi_neutral_attack_capture_rate(
                    seed,
                    0.10,
                    NEUTRAL_CAPTURE_SPEED_MULTIPLIER,
                    false,
                )
            );
            assert_eq!(
                middle,
                multi_neutral_attack_capture_rate(
                    seed,
                    0.50,
                    NEUTRAL_CAPTURE_SPEED_MULTIPLIER,
                    false,
                )
            );
            assert_eq!(
                late,
                multi_neutral_attack_capture_rate(
                    seed,
                    0.90,
                    NEUTRAL_CAPTURE_SPEED_MULTIPLIER,
                    false,
                )
            );
        }
    }

    #[test]
    fn neutral_capture_speedup_approaches_three_times_at_occupancy_anchors() {
        for seed in 1..=3 {
            for occupied_share in [0.10, 0.50, 0.90] {
                // Ten ticks average integer capture rounding while staying
                // before the fixed frontier saturates.
                let baseline = multi_neutral_attack_capture_rate_for_ticks(
                    seed,
                    occupied_share,
                    1.0,
                    true,
                    10,
                );
                let accelerated = multi_neutral_attack_capture_rate_for_ticks(
                    seed,
                    occupied_share,
                    NEUTRAL_CAPTURE_SPEED_MULTIPLIER,
                    true,
                    10,
                );
                let ratio = accelerated.0 / baseline.0;
                println!(
                    "neutral_capture_speedup_fixed_frontier seed={seed} occupied={:.0}% baseline_captures_per_second={:.2} accelerated_captures_per_second={:.2} ratio={ratio:.3}",
                    occupied_share * 100.0,
                    baseline.0,
                    accelerated.0,
                );
                assert!(
                    (2.5..=3.5).contains(&ratio),
                    "seed={seed} occupied={:.0}% baseline={baseline:?} accelerated={accelerated:?} ratio={ratio:.3}",
                    occupied_share * 100.0
                );
                assert_eq!(
                    accelerated,
                    multi_neutral_attack_capture_rate_for_ticks(
                        seed,
                        occupied_share,
                        NEUTRAL_CAPTURE_SPEED_MULTIPLIER,
                        true,
                        10,
                    )
                );
            }
        }
    }

    fn unique_valid_frontier_size(attack: &AttackExecution, state: &GameState) -> usize {
        attack
            .to_conquer
            .iter()
            .filter(|tile| {
                state.map.owner_id(tile.x, tile.y) == attack.target_owner
                    && state.map.terrain[state.map.ref_id(tile.x, tile.y)].is_land()
                    && state
                        .map
                        .is_adjacent_to_player(tile.x, tile.y, attack.owner_id)
            })
            .map(|tile| (tile.x, tile.y))
            .collect::<HashSet<_>>()
            .len()
    }

    fn experimental_troop_pacing_multiplier(troops: f64) -> f64 {
        const EARLY: (f64, f64) = (2_500.0, 0.70);
        const MID: (f64, f64) = (25_000.0, 1.00);
        const LATE: (f64, f64) = (100_000.0, 1.15);

        let (low, high) = if troops <= MID.0 {
            (EARLY, MID)
        } else {
            (MID, LATE)
        };
        if troops <= EARLY.0 {
            return EARLY.1;
        }
        if troops >= LATE.0 {
            return LATE.1;
        }

        let progress = (troops.log10() - low.0.log10()) / (high.0.log10() - low.0.log10());
        low.1 + (high.1 - low.1) * progress
    }

    fn experimental_territory_pacing_multiplier(share: f64) -> f64 {
        const EARLY: (f64, f64) = (0.01, 0.70);
        const MID: (f64, f64) = (0.10, 1.00);
        const LATE: (f64, f64) = (0.30, 1.15);

        let (low, high) = if share <= MID.0 {
            (EARLY, MID)
        } else {
            (MID, LATE)
        };
        if share <= EARLY.0 {
            return EARLY.1;
        }
        if share >= LATE.0 {
            return LATE.1;
        }

        let progress = (share.log10() - low.0.log10()) / (high.0.log10() - low.0.log10());
        low.1 + (high.1 - low.1) * progress
    }

    fn pacing_experiment_engine_at_share(
        seed: u64,
        troops: f64,
        frontier_size: usize,
        target_owner: u16,
        territory_share: Option<f64>,
    ) -> crate::engine::SowEngine {
        let (width, height) = (256, 256);
        let mut config = GameConfig::default();
        config.map_width = width;
        config.map_height = height;
        let mut state = GameState::new(seed, width, height, config);
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x80));
        state.register_player(Player::new_human(
            1,
            "Attacker".into(),
            [1.0; 3],
            &state.config,
        ));
        if target_owner != 0 {
            state.register_player(Player::new_human(
                2,
                "Defender".into(),
                [0.5; 3],
                &state.config,
            ));
            for y in 16..height - 16 {
                for x in 16..width - 16 {
                    state.set_tile_owner(x, y, target_owner);
                }
            }
        }

        let center_y = height / 2;
        let center_x = width / 3;
        if let Some(share) = territory_share {
            let area = ((width * height) as f64 * share).round() as u32;
            let region_width = (area as f64).sqrt().floor().max(1.0) as u32;
            let region_height = area.div_ceil(region_width);
            let start_x = width / 2 - region_width / 2;
            let start_y = center_y - region_height / 2;
            for idx in 0..area {
                let x = start_x + idx % region_width;
                let y = start_y + idx / region_width;
                state.set_tile_owner(x, y, 1);
            }
        } else {
            let owned_width = (frontier_size / 2).max(1) as u32;
            for x in center_x..center_x + owned_width {
                state.set_tile_owner(x, center_y, 1);
            }
        }

        let mut frontier = Vec::new();
        for y in 1..height - 1 {
            for x in 1..width - 1 {
                if state.map.owner_id(x, y) == target_owner
                    && state.map.terrain[state.map.ref_id(x, y)].is_land()
                    && state.map.is_adjacent_to_player(x, y, 1)
                {
                    frontier.push((x, y));
                }
            }
        }
        frontier.truncate(frontier_size);
        assert_eq!(
            frontier.len(),
            frontier_size,
            "scenario frontier is too small"
        );

        let to_conquer = frontier
            .into_iter()
            .enumerate()
            .map(|(seq, (x, y))| PrioritizedTile {
                priority: 0,
                insert_seq: seq as u32,
                x,
                y,
            })
            .collect();
        let mut engine = crate::engine::SowEngine::new(state, WaterComponents::default());
        engine.add_attack(AttackExecution {
            landed: false,
            id: 1,
            owner_id: 1,
            target_owner,
            created_tick: 0,
            troops,
            to_conquer,
            insert_seq_counter: frontier_size as u32,
            rng: WyRand::new(seed.wrapping_add(1)),
            retreating: false,
            focus: None,
        });
        engine
    }

    #[derive(Default)]
    struct PacingExperimentResult {
        captures: u64,
        active_ticks: u64,
        queue_entries: u64,
        unique_frontier: u64,
        cap_ticks: u64,
        troops_remaining: f64,
    }

    fn run_frontier_experiment<F, P>(
        seed: u64,
        troops: f64,
        frontier_size: usize,
        target_owner: u16,
        frontier_counter: F,
        pacing_multiplier: P,
        territory_share: Option<f64>,
    ) -> PacingExperimentResult
    where
        F: Fn(&AttackExecution, &GameState) -> usize + Copy,
        P: Fn(f64, &AttackExecution, &GameState) -> f64 + Copy,
    {
        let mut engine = pacing_experiment_engine_at_share(
            seed,
            troops,
            frontier_size,
            target_owner,
            territory_share,
        );
        let mut result = PacingExperimentResult::default();
        let tick_scale = engine.state.config.tick_rate_ms as f64 / 100.0
            * engine.state.config.global_speed_multiplier;
        for tick in 0..300 {
            engine.state.tick = tick;
            engine.state.events.clear();
            if let Some(attack) = engine.attacks.first() {
                result.active_ticks += 1;
                result.queue_entries += attack.to_conquer.len() as u64;
                result.unique_frontier += unique_valid_frontier_size(attack, &engine.state) as u64;
                let adjacent = frontier_counter(attack, &engine.state).max(1) as f64;
                let base_budget = if target_owner == 0 {
                    adjacent * 2.0
                } else {
                    let defender_troops = engine
                        .state
                        .player(target_owner)
                        .map(|player| player.troops.max(1.0))
                        .unwrap_or(1.0);
                    let ratio = (5.0 * attack.troops) / defender_troops;
                    (ratio * 2.0).clamp(0.01, 0.5) * adjacent * 3.0
                };
                let cap =
                    max_tiles_cap_for_troops(attack.troops, &engine.state.config) * tick_scale;
                result.cap_ticks += u64::from(base_budget * tick_scale > cap);
                result.troops_remaining = attack.troops;
            }
            engine.execute_combat_using(frontier_counter, pacing_multiplier);
            result.captures += engine
                .state
                .events
                .iter()
                .filter_map(crate::game::GameEvent::tile_capture_summary)
                .map(|capture| u64::from(capture.tile_count))
                .sum::<u64>();
        }
        result
    }

    #[test]
    fn attack_frontier_size_experiment_compares_queue_and_unique_tiles() {
        for target_owner in [0, 2] {
            for troops in [2_500.0, 25_000.0, 100_000.0] {
                for frontier_size in [6, 24, 96] {
                    let mut queue_result = PacingExperimentResult::default();
                    let mut unique_result = PacingExperimentResult::default();
                    for seed in 1..=10 {
                        let queue = run_frontier_experiment(
                            seed,
                            troops,
                            frontier_size,
                            target_owner,
                            |attack, _| attack.to_conquer.len(),
                            |_, _, _| 1.0,
                            None,
                        );
                        let unique = run_frontier_experiment(
                            seed,
                            troops,
                            frontier_size,
                            target_owner,
                            unique_valid_frontier_size,
                            |_, _, _| 1.0,
                            None,
                        );
                        queue_result.captures += queue.captures;
                        queue_result.active_ticks += queue.active_ticks;
                        queue_result.queue_entries += queue.queue_entries;
                        queue_result.unique_frontier += queue.unique_frontier;
                        queue_result.cap_ticks += queue.cap_ticks;
                        queue_result.troops_remaining += queue.troops_remaining;
                        unique_result.captures += unique.captures;
                        unique_result.active_ticks += unique.active_ticks;
                        unique_result.queue_entries += unique.queue_entries;
                        unique_result.unique_frontier += unique.unique_frontier;
                        unique_result.cap_ticks += unique.cap_ticks;
                        unique_result.troops_remaining += unique.troops_remaining;
                    }
                    let seconds = 30.0 * 10.0;
                    let avg_queue =
                        queue_result.queue_entries as f64 / queue_result.active_ticks.max(1) as f64;
                    let avg_unique = queue_result.unique_frontier as f64
                        / queue_result.active_ticks.max(1) as f64;
                    println!(
                        "frontier_experiment target={target_owner} troops={troops:.0} frontier={frontier_size} queue_tiles_per_sec={:.2} unique_tiles_per_sec={:.2} queue_entries_per_tick={avg_queue:.2} unique_per_tick={avg_unique:.2} cap_ticks_queue={}/{} cap_ticks_unique={}/{} remaining={:.1}/{:.1}",
                        queue_result.captures as f64 / seconds,
                        unique_result.captures as f64 / seconds,
                        queue_result.cap_ticks,
                        queue_result.active_ticks,
                        unique_result.cap_ticks,
                        unique_result.active_ticks,
                        queue_result.troops_remaining / 10.0,
                        unique_result.troops_remaining / 10.0,
                    );
                    assert!(queue_result.captures > 0);
                    assert!(unique_result.captures > 0);
                    assert!(queue_result.queue_entries >= queue_result.unique_frontier);
                }
            }
        }
    }

    #[test]
    fn experimental_troop_pacing_curve_hits_anchors_and_is_monotonic() {
        assert_eq!(experimental_troop_pacing_multiplier(2_500.0), 0.70);
        assert_eq!(experimental_troop_pacing_multiplier(25_000.0), 1.00);
        assert_eq!(experimental_troop_pacing_multiplier(100_000.0), 1.15);
        let first_log_midpoint = (2_500.0_f64 * 25_000.0).sqrt();
        let second_log_midpoint = (25_000.0_f64 * 100_000.0).sqrt();
        assert!((experimental_troop_pacing_multiplier(first_log_midpoint) - 0.85).abs() < 1e-12);
        assert!((experimental_troop_pacing_multiplier(second_log_midpoint) - 1.075).abs() < 1e-12);
        for pair in [
            [1_000.0, 2_500.0],
            [2_500.0, 10_000.0],
            [10_000.0, 25_000.0],
            [25_000.0, 50_000.0],
            [50_000.0, 100_000.0],
            [100_000.0, 500_000.0],
        ] {
            assert!(
                experimental_troop_pacing_multiplier(pair[0])
                    <= experimental_troop_pacing_multiplier(pair[1])
            );
        }
    }

    #[test]
    fn experimental_territory_pacing_curve_hits_anchors_and_is_monotonic() {
        assert_eq!(experimental_territory_pacing_multiplier(0.01), 0.70);
        assert_eq!(experimental_territory_pacing_multiplier(0.10), 1.00);
        assert_eq!(experimental_territory_pacing_multiplier(0.30), 1.15);
        let first_log_midpoint = (0.01_f64 * 0.10).sqrt();
        let second_log_midpoint = (0.10_f64 * 0.30).sqrt();
        assert!(
            (experimental_territory_pacing_multiplier(first_log_midpoint) - 0.85).abs() < 1e-12
        );
        assert!(
            (experimental_territory_pacing_multiplier(second_log_midpoint) - 1.075).abs() < 1e-12
        );
        for pair in [
            [0.005, 0.01],
            [0.01, 0.05],
            [0.05, 0.10],
            [0.10, 0.20],
            [0.20, 0.30],
            [0.30, 0.50],
        ] {
            assert!(
                experimental_territory_pacing_multiplier(pair[0])
                    <= experimental_territory_pacing_multiplier(pair[1])
            );
        }
    }

    #[test]
    fn attack_troop_curve_experiment_compares_against_unique_frontier_baseline() {
        for target_owner in [0, 2] {
            for troops in [2_500.0, 25_000.0, 100_000.0] {
                for frontier_size in [6, 24, 96] {
                    let mut baseline = PacingExperimentResult::default();
                    let mut curved = PacingExperimentResult::default();
                    for seed in 1..=10 {
                        let base = run_frontier_experiment(
                            seed,
                            troops,
                            frontier_size,
                            target_owner,
                            unique_valid_frontier_size,
                            |_, _, _| 1.0,
                            None,
                        );
                        let curve = run_frontier_experiment(
                            seed,
                            troops,
                            frontier_size,
                            target_owner,
                            unique_valid_frontier_size,
                            |effective_troops, _, _| {
                                experimental_troop_pacing_multiplier(effective_troops)
                            },
                            None,
                        );
                        baseline.captures += base.captures;
                        baseline.active_ticks += base.active_ticks;
                        baseline.cap_ticks += base.cap_ticks;
                        baseline.troops_remaining += base.troops_remaining;
                        curved.captures += curve.captures;
                        curved.active_ticks += curve.active_ticks;
                        curved.cap_ticks += curve.cap_ticks;
                        curved.troops_remaining += curve.troops_remaining;
                    }
                    let seconds = 30.0 * 10.0;
                    let baseline_rate = baseline.captures as f64 / seconds;
                    let curved_rate = curved.captures as f64 / seconds;
                    let change = (curved_rate / baseline_rate - 1.0) * 100.0;
                    println!(
                        "troop_curve_experiment target={target_owner} troops={troops:.0} frontier={frontier_size} multiplier={:.2} baseline_tiles_per_sec={baseline_rate:.2} curve_tiles_per_sec={curved_rate:.2} change={change:+.1}% active_ticks={}/{} cap_ticks={}/{} vs {}/{} remaining={:.1}/{:.1}",
                        experimental_troop_pacing_multiplier(troops),
                        baseline.active_ticks,
                        curved.active_ticks,
                        baseline.cap_ticks,
                        baseline.active_ticks,
                        curved.cap_ticks,
                        curved.active_ticks,
                        baseline.troops_remaining / 10.0,
                        curved.troops_remaining / 10.0,
                    );
                    assert!(baseline.captures > 0);
                    assert!(curved.captures > 0);
                }
            }
        }
    }

    #[test]
    fn attack_territory_curve_experiment_compares_against_same_map_baseline() {
        for target_owner in [0, 2] {
            for territory_share in [0.01, 0.10, 0.30] {
                for frontier_size in [6, 24, 96] {
                    let mut baseline = PacingExperimentResult::default();
                    let mut curved = PacingExperimentResult::default();
                    for seed in 1..=10 {
                        let base = run_frontier_experiment(
                            seed,
                            25_000.0,
                            frontier_size,
                            target_owner,
                            unique_valid_frontier_size,
                            |_, _, _| 1.0,
                            Some(territory_share),
                        );
                        let curve = run_frontier_experiment(
                            seed,
                            25_000.0,
                            frontier_size,
                            target_owner,
                            unique_valid_frontier_size,
                            |_, attack, state| {
                                let owned = state
                                    .player(attack.owner_id)
                                    .map_or(0, |player| player.tile_count);
                                let total_land = (state.map.width * state.map.height) as f64;
                                experimental_territory_pacing_multiplier(
                                    f64::from(owned) / total_land,
                                )
                            },
                            Some(territory_share),
                        );
                        baseline.captures += base.captures;
                        baseline.active_ticks += base.active_ticks;
                        baseline.cap_ticks += base.cap_ticks;
                        baseline.troops_remaining += base.troops_remaining;
                        curved.captures += curve.captures;
                        curved.active_ticks += curve.active_ticks;
                        curved.cap_ticks += curve.cap_ticks;
                        curved.troops_remaining += curve.troops_remaining;
                    }
                    let seconds = 30.0 * 10.0;
                    let baseline_rate = baseline.captures as f64 / seconds;
                    let curved_rate = curved.captures as f64 / seconds;
                    let change = (curved_rate / baseline_rate - 1.0) * 100.0;
                    println!(
                        "territory_curve_experiment target={target_owner} attack_troops=25000 share={:.0}% frontier={frontier_size} multiplier={:.2} baseline_tiles_per_sec={baseline_rate:.2} curve_tiles_per_sec={curved_rate:.2} change={change:+.1}% active_ticks={}/{} cap_ticks={}/{} vs {}/{} remaining={:.1}/{:.1}",
                        territory_share * 100.0,
                        experimental_territory_pacing_multiplier(territory_share),
                        baseline.active_ticks,
                        curved.active_ticks,
                        baseline.cap_ticks,
                        baseline.active_ticks,
                        curved.cap_ticks,
                        curved.active_ticks,
                        baseline.troops_remaining / 10.0,
                        curved.troops_remaining / 10.0,
                    );
                    assert!(baseline.captures > 0);
                    assert!(curved.captures > 0);
                }
            }
        }
    }

    #[test]
    fn tower_defense_keeps_height_costs() {
        let config = crate::game_config::GameConfig::default();
        assert_eq!(terrain_capture_speed(TerrainType::Land), 16.5);
        assert_eq!(terrain_capture_speed(TerrainType::Highland), 20.0);
        assert_eq!(terrain_capture_speed(TerrainType::Mountain), 25.0);
        assert_eq!(terrain_loss_multiplier(TerrainType::Land, &config), 1.0);
        assert_eq!(
            terrain_loss_multiplier(TerrainType::Highland, &config),
            config.terrain_multiplier_highland
        );
        assert_eq!(
            terrain_loss_multiplier(TerrainType::Mountain, &config),
            config.terrain_multiplier_mountain
        );
    }

    #[test]
    fn advancing_frontier_uses_the_current_tower_priority_sample() {
        let width = 8;
        let mut config = GameConfig::default();
        config.tick_rate_ms = 100.0;
        let mut state = GameState::new(77, width, width, config);
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x80));
        for id in [1, 2] {
            state.register_player(Player::new_human(
                id,
                format!("P{id}"),
                [0.5; 3],
                &state.config,
            ));
        }
        for (x, y, owner) in [
            (2, 3, 1),
            (3, 3, 2),
            (4, 3, 2),
            (5, 3, 2),
            (6, 3, 2),
            (4, 4, 2),
            (5, 4, 2),
            (6, 4, 2),
            (4, 5, 2),
            (5, 5, 2),
            (6, 5, 2),
        ] {
            state.set_tile_owner(x, y, owner);
        }
        state.player_mut(1).unwrap().troops = 10_000.0;
        state.player_mut(2).unwrap().troops = 1_000.0;

        let mut engine = crate::engine::SowEngine::new(state, WaterComponents::default());
        engine.add_building(Building {
            id: 1,
            owner_id: 2,
            tile_idx: 3 * width + 4,
            kind: BuildingKind::Tower,
            level: 2,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        engine.refresh_defense_grid();

        let current_influence = engine.defense_grid.influence(
            3,
            3,
            width,
            2,
            1,
            engine.state.seed,
            &engine.state.config,
        );
        let tile_idx = u64::from(3 * width + 3);
        let sample = crate::rng::stable_tile_sample(
            engine.state.seed,
            1,
            2,
            tile_idx,
            CAPTURE_COST_VARIATION_SALT,
        );
        let capture_cost_factor = 1.0 + (2.0 * sample - 1.0) * CAPTURE_COST_VARIATION;
        let tile_cost = (1_000.0_f64 / (5.0 * 10_000.0_f64)).clamp(0.2, 1.5)
            * terrain_capture_speed(TerrainType::Land)
            * current_influence.capture_multiplier
            * capture_cost_factor;
        let mut base_budget = 1.5;
        base_budget *= engine
            .state
            .player(1)
            .unwrap()
            .leader
            .conquest_speed_multiplier(Target::Anyone);
        engine.state.config.global_speed_multiplier = (tile_cost / base_budget) * (1.0 - 1e-8);
        let troops = 10_000.0;
        let speed = engine
            .state
            .player(1)
            .unwrap()
            .leader
            .attack_strength_multiplier(Target::Anyone);
        let max_cap = max_tiles_cap_for_troops(troops * speed, &engine.state.config);
        assert!(
            max_cap * engine.state.config.global_speed_multiplier > tile_cost,
            "the test must reach the capture-cost branch without the per-tick cap"
        );

        engine.add_attack(AttackExecution {
            landed: false,
            id: 1,
            owner_id: 1,
            target_owner: 2,
            created_tick: 0,
            troops,
            to_conquer: BinaryHeap::from([PrioritizedTile {
                priority: 0,
                insert_seq: 0,
                x: 3,
                y: 3,
            }]),
            insert_seq_counter: 0,
            rng: WyRand::new(1),
            retreating: false,
            focus: None,
        });
        engine.execute_combat();

        assert_eq!(engine.state.map.owner_id(3, 3), 1);
        let next_tile = engine.attacks[0].to_conquer.peek().unwrap();
        assert_eq!((next_tile.x, next_tile.y), (4, 3));
        let mut rng = WyRand::new(1);
        rng.next_int(0, 1_000); // capture-budget roll
        let random = rng.next_int(0, 7) as i64;
        let base_priority = (random + 10) * 6;
        let next_influence = engine.defense_grid.influence(
            4,
            3,
            width,
            2,
            1,
            engine.state.seed,
            &engine.state.config,
        );
        assert_eq!(
            next_tile.priority,
            base_priority + next_influence.priority_bonus as i64
        );
    }

    #[test]
    fn unaffordable_head_tile_does_not_freeze_cheaper_frontier_tiles() {
        let width = 8;
        let make_engine = |attack_seed: u64, speed: f64| {
            let mut config = GameConfig::default();
            config.tick_rate_ms = 100.0;
            config.global_speed_multiplier = speed;
            let mut state = GameState::new(77, width, width, config);
            state.phase = GamePhase::Playing;
            state.map.terrain.fill(MapTile::from_byte(0x80));
            state.map.terrain[(3 * width + 3) as usize] = MapTile::from_byte(0x80 | 20);
            for id in [1, 2] {
                state.register_player(Player::new_human(
                    id,
                    format!("P{id}"),
                    [0.5; 3],
                    &state.config,
                ));
            }
            for (x, y, owner) in [(2, 3, 1), (3, 4, 1), (3, 3, 2), (4, 4, 2)] {
                state.set_tile_owner(x, y, owner);
            }
            // Enough defender tiles that taking one does not cross the finish threshold.
            for x in 0..width {
                for y in 5..width {
                    state.set_tile_owner(x, y, 2);
                }
            }
            state.player_mut(1).unwrap().troops = 10_000.0;
            state.player_mut(2).unwrap().troops = 1_000.0;
            let mut engine = crate::engine::SowEngine::new(state, WaterComponents::default());
            engine.add_attack(AttackExecution {
                landed: false,
                id: 1,
                owner_id: 1,
                target_owner: 2,
                created_tick: 0,
                troops: 10_000.0,
                to_conquer: BinaryHeap::from([
                    PrioritizedTile {
                        priority: 0,
                        insert_seq: 0,
                        x: 3,
                        y: 3,
                    },
                    PrioritizedTile {
                        priority: 10,
                        insert_seq: 1,
                        x: 4,
                        y: 4,
                    },
                ]),
                insert_seq_counter: 2,
                rng: WyRand::new(attack_seed),
                retreating: false,
                focus: None,
            });
            engine
        };
        // The mountain head costs ~25 vs ~16.5 for the land tile behind it: find a
        // budget window where the head fails its roll but the land tile is affordable.
        let mut found = None;
        'outer: for attack_seed in 1..40u64 {
            for speed in [0.01, 0.02, 0.03, 0.04, 0.05, 0.06, 0.08, 0.1, 0.2, 0.5] {
                let mut engine = make_engine(attack_seed, speed);
                engine.execute_combat();
                if engine.state.map.owner_id(4, 4) == 1 && engine.state.map.owner_id(3, 3) == 2 {
                    found = Some(engine);
                    break 'outer;
                }
            }
        }
        let engine = found.expect("a budget window must exist where the head fails its roll");
        assert!(
            engine.attacks[0]
                .to_conquer
                .iter()
                .any(|tile| (tile.x, tile.y) == (3, 3))
        );
    }

    #[test]
    fn campaign_assault_holds_one_tile_until_resistance_is_chosen() {
        let width = 8;
        let mut config = GameConfig::default();
        config.global_speed_multiplier = 10.0;
        let mut state = GameState::new(88, width, width, config);
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x80));
        for id in [1, 2] {
            state.register_player(Player::new_human(
                id,
                format!("P{id}"),
                [0.5; 3],
                &state.config,
            ));
        }
        for (x, y, owner) in [(2, 3, 1), (3, 3, 2), (4, 3, 2)] {
            state.set_tile_owner(x, y, owner);
        }
        state.player_mut(1).unwrap().troops = 100_000.0;
        state.player_mut(1).unwrap().max_troops = 200_000.0;
        state.player_mut(2).unwrap().troops = 100.0;

        let mut engine = crate::engine::SowEngine::new(state, WaterComponents::default());
        engine.campaign_assault = Some(crate::engine::CampaignAssaultState {
            root_target: 2,
            team: crate::protocol::Team::RED,
            include_allies: true,
            preserve_relation: false,
            hold_last_tile: true,
            capacity_ratio: 2.0,
            interval_ticks: 100,
            next_tick: 100,
            phase_index: 1,
            attacker_ids: vec![1],
            target_ids: vec![2],
            wave_index: 0,
            cycle_released_troops: std::collections::HashMap::new(),
            target_last_dispatched_wave: std::collections::HashMap::new(),
            focus_targets: std::collections::HashMap::new(),
            reserve_spawned: false,
        });
        engine.add_attack(AttackExecution {
            landed: false,
            id: 1,
            owner_id: 1,
            target_owner: 2,
            created_tick: 0,
            troops: 100_000.0,
            to_conquer: BinaryHeap::from([
                PrioritizedTile {
                    priority: 0,
                    insert_seq: 0,
                    x: 3,
                    y: 3,
                },
                PrioritizedTile {
                    priority: 0,
                    insert_seq: 1,
                    x: 4,
                    y: 3,
                },
            ]),
            insert_seq_counter: 2,
            rng: WyRand::new(88),
            retreating: false,
            focus: None,
        });
        engine.execute_combat();
        assert_eq!(engine.state.player(2).unwrap().tile_count, 1);
        assert!(engine.state.player(2).unwrap().alive);

        engine.campaign_assault.as_mut().unwrap().hold_last_tile = false;
        let last_tile = [(3, 3), (4, 3)]
            .into_iter()
            .find(|(x, y)| engine.state.map.owner_id(*x, *y) == 2)
            .unwrap();
        engine.add_attack(AttackExecution {
            landed: false,
            id: 2,
            owner_id: 1,
            target_owner: 2,
            created_tick: engine.state.tick,
            troops: 100_000.0,
            to_conquer: BinaryHeap::from([PrioritizedTile {
                priority: 0,
                insert_seq: 0,
                x: last_tile.0,
                y: last_tile.1,
            }]),
            insert_seq_counter: 1,
            rng: WyRand::new(89),
            retreating: false,
            focus: None,
        });
        engine.execute_combat();
        assert!(!engine.state.player(2).unwrap().alive);
    }

    #[test]
    fn camp_conquest_accelerates_both_neutral_and_pvp_past_cap() {
        for target_owner in [0, 2] {
            let run = |camps: usize| {
                let mut engine =
                    pacing_experiment_engine_at_share(99, 500_000.0, 96, target_owner, None);
                // This experiment measures the configured camp bonus; the shared default is off.
                engine.state.config.camp_capture_base_points = 3.0;
                for idx in 0..camps {
                    engine.add_building(Building {
                        id: (idx + 1) as u64,
                        owner_id: 1,
                        tile_idx: 10 + idx as u32,
                        kind: BuildingKind::MilitaryCamp,
                        level: 8,
                        under_construction: false,
                        ticks_until_complete: 0,
                        base_level: 1,
                    });
                }
                engine.refresh_building_aggregates();
                let mut captures = 0u64;
                for tick in 0..20 {
                    engine.state.tick = tick;
                    engine.state.events.clear();
                    engine.execute_combat();
                    captures += engine
                        .state
                        .events
                        .iter()
                        .filter_map(GameEvent::tile_capture_summary)
                        .map(|capture| u64::from(capture.tile_count))
                        .sum::<u64>();
                }
                captures
            };
            let base = run(0);
            let one_n8 = run(1);
            let four_n8 = run(4);
            assert!(
                one_n8 > base,
                "target={target_owner}: one N8 camp ({one_n8}) must beat baseline ({base})"
            );
            assert!(
                four_n8 > one_n8,
                "target={target_owner}: four N8 camps ({four_n8}) must beat one N8 ({one_n8}) without cap"
            );
        }
    }

    #[test]
    fn pvp_troop_and_endgame_ramps_accelerate_large_armies() {
        assert_eq!(pvp_troop_speed_multiplier(1_000.0), 1.0);
        assert!((pvp_troop_speed_multiplier(10_000.0) - 1.26_f64.powf(1.0 / 3.0)).abs() < 1e-9);
        assert!((pvp_troop_speed_multiplier(1_000_000.0) - 1.26).abs() < 1e-9);
        assert!(
            (pvp_troop_speed_multiplier(5_000_000.0) - 1.26 * 5.0_f64.powf(0.07572071393811833))
                .abs()
                < 1e-9
        );
        assert!((pvp_troop_speed_multiplier(10_000_000.0) - 1.5).abs() < 1e-9);
        assert_eq!(pvp_troop_speed_multiplier(100_000_000.0), 1.5);
        assert_eq!(pvp_troop_speed_multiplier(1_000_000_000.0), 1.5);

        let run = |troops: f64, share: f64| {
            let mut engine = pacing_experiment_engine_at_share(42, troops, 48, 2, Some(share));
            engine.state.total_land_tiles = engine.state.map.width * engine.state.map.height;
            let mut captures = 0u64;
            for tick in 0..5 {
                engine.state.tick = tick;
                engine.state.events.clear();
                engine.execute_combat();
                captures += engine
                    .state
                    .events
                    .iter()
                    .filter_map(GameEvent::tile_capture_summary)
                    .map(|capture| u64::from(capture.tile_count))
                    .sum::<u64>();
            }
            captures
        };

        let at_25k = run(25_000.0, 0.05);
        let at_100k = run(100_000.0, 0.05);
        let at_1m = run(1_000_000.0, 0.05);
        let at_1m_endgame = run(1_000_000.0, 0.50);

        // The ramp is gentle below 1M (1.11x at 25k, 1.17x at 100k), so these
        // two may tie over five ticks; a bigger army never loses ground.
        assert!(
            at_100k >= at_25k,
            "100k ({at_100k}) must not trail 25k ({at_25k})"
        );
        assert!(at_1m > at_25k, "1M ({at_1m}) must beat 25k ({at_25k})");
        assert!(at_1m > at_100k, "1M ({at_1m}) must beat 100k ({at_100k})");
        assert!(
            at_1m_endgame > at_1m,
            "endgame 50% ({at_1m_endgame}) must beat early 5% ({at_1m})"
        );
        let mut state = at_1m_endgame_state_check(0.15);
        assert_eq!(endgame_conquest_multiplier(&state, 1), 1.0);
        state.player_mut(1).unwrap().tile_count = 325;
        assert!((endgame_conquest_multiplier(&state, 1) - 1.375).abs() < 1e-9);
        state.player_mut(1).unwrap().tile_count = 500;
        assert_eq!(endgame_conquest_multiplier(&state, 1), 1.75);
    }

    fn at_1m_endgame_state_check(share: f64) -> GameState {
        let mut state = GameState::new(1, 32, 32, GameConfig::default());
        state.total_land_tiles = 1000;
        state.register_player(Player::new_human(1, "P1".into(), [1.0; 3], &state.config));
        state.player_mut(1).unwrap().tile_count = (1000.0 * share).round() as u32;
        state
    }
}
