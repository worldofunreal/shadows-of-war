//! Match eras: one per building level. The first player of any kind to finish a building of
//! an era's trigger kind at the era's level opens that era for everyone. Each living player
//! then keeps one of three cards: a government at the Classical era, an automation or a bonus
//! card after it. Unanswered offers resolve to the safe centre card when the timer runs out.
//!
//! Automation reuses the bot brain (`intent::nation`): a player holding automation cards gets a
//! bot think slot, and only the decisions their cards allow are applied.

use crate::engine::SowEngine;
use crate::game::{BuildingKind, GamePhase, NukeKind};
use crate::protocol::GameplayIntent;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Wall-clock seconds an offer stays open: a one-second card deal, then the 10-second countdown.
pub const OFFER_SECONDS: u64 = 11;

/// Bot-think IQ used for a player's own automation.
pub const AUTOMATION_IQ: u32 = 150;

/// Index of the safe card in every offer; it is also the one kept when the timer runs out.
pub const SAFE_SLOT: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Era {
    Ancient,
    Classical,
    Medieval,
    Renaissance,
    Industrial,
    Atomic,
    Modern,
    Future,
}

impl Era {
    pub const ALL: [Era; 8] = [
        Era::Ancient,
        Era::Classical,
        Era::Medieval,
        Era::Renaissance,
        Era::Industrial,
        Era::Atomic,
        Era::Modern,
        Era::Future,
    ];

    pub fn from_index(index: u8) -> Option<Era> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// Building level this era stands for (Ancient 1 … Future 8).
    pub const fn level(self) -> u8 {
        self as u8 + 1
    }

    /// Building kinds whose completion at [`Self::level`] opens this era.
    pub const fn trigger_kinds(self) -> &'static [BuildingKind] {
        match self {
            Era::Ancient => &[],
            Era::Classical | Era::Future => &[BuildingKind::City],
            Era::Medieval => &[BuildingKind::Farm],
            Era::Renaissance => &[BuildingKind::Port, BuildingKind::TradingPost],
            Era::Industrial => &[BuildingKind::TradingPost],
            Era::Atomic | Era::Modern => &[BuildingKind::MilitaryCamp, BuildingKind::Tower],
        }
    }

    pub fn opened_by(self, kind: BuildingKind, level: u8) -> bool {
        level >= self.level() && self.trigger_kinds().contains(&kind)
    }

    /// Stable id for text keys (`hud.era_<key>`).
    pub const fn key(self) -> &'static str {
        match self {
            Era::Ancient => "ancient",
            Era::Classical => "classical",
            Era::Medieval => "medieval",
            Era::Renaissance => "renaissance",
            Era::Industrial => "industrial",
            Era::Atomic => "atomic",
            Era::Modern => "modern",
            Era::Future => "future",
        }
    }

    /// The three cards offered when this era opens; the safe card sits at [`SAFE_SLOT`].
    pub const fn cards(self) -> Option<[Card; 3]> {
        Some(match self {
            Era::Ancient => return None,
            Era::Classical => [Card::Economy, Card::Balance, Card::War],
            Era::Medieval => [Card::Opportunist, Card::HoldTheLine, Card::Frontier],
            Era::Renaissance => [Card::Fleet, Card::Routes, Card::Diplomacy],
            Era::Industrial => [Card::Armada, Card::Treasury, Card::Mobilization],
            Era::Atomic => [Card::Bombardment, Card::Shield, Card::Deterrence],
            Era::Modern => [
                Card::CoordinatedOffensive,
                Card::AntiNuke,
                Card::NavalBlockade,
            ],
            Era::Future => [Card::NuclearFinale, Card::LandFinale, Card::NavalFinale],
        })
    }
}

/// Decision families a card lets the automation apply.
pub mod auto {
    /// Build and upgrade City, TradingPost, Port and Farm.
    pub const BUILD_ECONOMY: u32 = 1 << 0;
    /// Build and upgrade City, MilitaryCamp, Farm and Towers below SAM level.
    pub const BUILD_WAR: u32 = 1 << 1;
    /// Build and upgrade Towers below SAM level.
    pub const TOWERS: u32 = 1 << 2;
    /// Build and upgrade Towers at every level, SAM included.
    pub const SAM: u32 = 1 << 3;
    pub const PORTS: u32 = 1 << 4;
    pub const TRADING_POSTS: u32 = 1 << 5;
    pub const CAMPS: u32 = 1 << 6;
    pub const WARSHIP_BUILD: u32 = 1 << 7;
    pub const WARSHIP_MOVE: u32 = 1 << 8;
    pub const ANTI_NUKE: u32 = 1 << 9;
    /// Land attacks on any target the bot picks.
    pub const ATTACK: u32 = 1 << 10;
    /// Land attacks only on players attacking this one.
    pub const RETALIATE: u32 = 1 << 11;
    /// Troop transports (amphibious attacks).
    pub const TRANSPORT: u32 = 1 << 12;
    /// Atom and Hydrogen launches.
    pub const NUKE: u32 = 1 << 13;
    /// Launches only at players who launched at this one.
    pub const NUKE_RETALIATE: u32 = 1 << 14;
    pub const MIRV: u32 = 1 << 15;
    pub const DIPLOMACY: u32 = 1 << 16;

    pub const BUILDS: u32 =
        BUILD_ECONOMY | BUILD_WAR | TOWERS | SAM | PORTS | TRADING_POSTS | CAMPS;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Card {
    Economy,
    Balance,
    War,
    Opportunist,
    HoldTheLine,
    Frontier,
    Fleet,
    Routes,
    Diplomacy,
    Armada,
    Treasury,
    Mobilization,
    Bombardment,
    Shield,
    Deterrence,
    CoordinatedOffensive,
    AntiNuke,
    NavalBlockade,
    NuclearFinale,
    LandFinale,
    NavalFinale,
    /// Stand-in for a naval card when the player owns no Port.
    Levy,
}

impl Card {
    /// Stable id for text keys (`hud.era_card_<key>` and `…_body`).
    pub const fn key(self) -> &'static str {
        match self {
            Card::Economy => "economy",
            Card::Balance => "balance",
            Card::War => "war",
            Card::Opportunist => "opportunist",
            Card::HoldTheLine => "hold_the_line",
            Card::Frontier => "frontier",
            Card::Fleet => "fleet",
            Card::Routes => "routes",
            Card::Diplomacy => "diplomacy",
            Card::Armada => "armada",
            Card::Treasury => "treasury",
            Card::Mobilization => "mobilization",
            Card::Bombardment => "bombardment",
            Card::Shield => "shield",
            Card::Deterrence => "deterrence",
            Card::CoordinatedOffensive => "coordinated_offensive",
            Card::AntiNuke => "anti_nuke",
            Card::NavalBlockade => "naval_blockade",
            Card::NuclearFinale => "nuclear_finale",
            Card::LandFinale => "land_finale",
            Card::NavalFinale => "naval_finale",
            Card::Levy => "levy",
        }
    }

    pub const fn needs_port(self) -> bool {
        matches!(
            self,
            Card::Fleet | Card::Armada | Card::NavalBlockade | Card::NavalFinale
        )
    }

    pub const fn is_government(self) -> bool {
        matches!(self, Card::Economy | Card::Balance | Card::War)
    }

    /// Income bonus as `(gold, troops)` shares added to 1.
    pub const fn income_bonus(self) -> (f64, f64) {
        match self {
            Card::Economy => (0.15, -0.05),
            Card::War => (-0.05, 0.15),
            Card::Balance => (0.07, 0.07),
            Card::Treasury => (0.10, 0.0),
            Card::Levy => (0.0, 0.10),
            _ => (0.0, 0.0),
        }
    }

    /// Decision families this card automates ([`auto`]).
    pub const fn automation(self) -> u32 {
        use auto::*;
        match self {
            Card::Economy => BUILD_ECONOMY,
            Card::Balance => BUILD_ECONOMY | BUILD_WAR,
            Card::War => BUILD_WAR,
            Card::Opportunist | Card::CoordinatedOffensive | Card::LandFinale => ATTACK,
            Card::HoldTheLine => RETALIATE,
            Card::Frontier => TOWERS,
            Card::Fleet => PORTS,
            Card::Routes => TRADING_POSTS,
            Card::Diplomacy => DIPLOMACY,
            Card::Armada => WARSHIP_BUILD,
            Card::Mobilization => CAMPS,
            Card::Bombardment => NUKE,
            Card::Shield => SAM,
            Card::Deterrence => NUKE_RETALIATE,
            Card::AntiNuke => ANTI_NUKE | SAM,
            Card::NavalBlockade => WARSHIP_MOVE,
            Card::NuclearFinale => MIRV,
            Card::NavalFinale => TRANSPORT | WARSHIP_MOVE,
            Card::Treasury | Card::Levy => 0,
        }
    }

    /// How hard the attack automation commits: 0 normal, 1 coordinated, 2 all-in.
    pub const fn aggression(self) -> u8 {
        match self {
            Card::CoordinatedOffensive => 1,
            Card::LandFinale => 2,
            _ => 0,
        }
    }
}

/// One player's cards and the open offer waiting for their answer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerEraCards {
    /// Card kept at each era, indexed by era (`[0]` Ancient stays `None`).
    pub cards: [Option<Card>; 8],
    /// Cards this player was dealt for the open offer.
    pub offered: Option<[Card; 3]>,
    /// The player stopped all automation; bonuses still apply.
    pub paused: bool,
}

impl PlayerEraCards {
    pub fn held(&self) -> impl Iterator<Item = Card> + '_ {
        self.cards.iter().flatten().copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EraOffer {
    pub era: Era,
    pub opened_tick: u64,
    pub deadline_tick: u64,
    /// Who opened the era and with what building.
    pub opener: u16,
    pub kind: BuildingKind,
    pub level: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EraState {
    /// Current match era.
    pub era: u8,
    pub offer: Option<EraOffer>,
    /// First building this tick that reached the next era's trigger: `(owner, kind, level)`.
    pub pending_trigger: Option<(u16, BuildingKind, u8)>,
    /// Look through existing buildings for the next trigger (after an offer closes).
    pub rescan: bool,
    pub players: BTreeMap<u16, PlayerEraCards>,
    /// `(victim, attacker)` pairs of nuclear launches, for Deterrence.
    pub nuked_by: Vec<(u16, u16)>,
}

impl EraState {
    pub fn current(&self) -> Era {
        Era::from_index(self.era).unwrap_or(Era::Ancient)
    }

    pub fn player(&self, player_id: u16) -> Option<&PlayerEraCards> {
        self.players.get(&player_id)
    }

    /// `(gold, troops)` income multipliers from the player's held cards.
    pub fn income_multipliers(&self, player_id: u16) -> (f64, f64) {
        self.player(player_id).map_or((1.0, 1.0), |cards| {
            cards.held().fold((1.0, 1.0), |(gold, troops), card| {
                let (g, t) = card.income_bonus();
                (gold + g, troops + t)
            })
        })
    }

    /// Decision families automated for this player right now, and the attack commitment.
    pub fn automation(&self, player_id: u16) -> (u32, u8) {
        match self.player(player_id) {
            Some(cards) if !cards.paused => {
                cards.held().fold((0, 0), |(mask, aggression), card| {
                    (mask | card.automation(), aggression.max(card.aggression()))
                })
            }
            _ => (0, 0),
        }
    }

    pub fn was_nuked_by(&self, victim: u16, attacker: u16) -> bool {
        self.nuked_by.contains(&(victim, attacker))
    }
}

/// Whether the automation may build or upgrade `kind` to `level`.
pub fn build_allowed(mask: u32, kind: BuildingKind, level: u8) -> bool {
    use auto::*;
    let sam = level >= BuildingKind::STRATEGIC_LEVEL;
    match kind {
        BuildingKind::City | BuildingKind::Farm => mask & (BUILD_ECONOMY | BUILD_WAR) != 0,
        BuildingKind::TradingPost => mask & (BUILD_ECONOMY | TRADING_POSTS) != 0,
        BuildingKind::Port => mask & (BUILD_ECONOMY | PORTS) != 0,
        BuildingKind::MilitaryCamp => mask & (BUILD_WAR | CAMPS) != 0,
        BuildingKind::Tower if sam => mask & SAM != 0,
        BuildingKind::Tower => mask & (BUILD_WAR | TOWERS | SAM) != 0,
        BuildingKind::SAM | BuildingKind::MissileSilo => false,
    }
}

impl SowEngine {
    /// Eras run in regular matches only: not in tutorials, campaigns or legacy rule sets.
    pub fn eras_enabled(&self) -> bool {
        !self.state.config.tutorial
            && self.campaign_unlocks.is_none()
            && !self.legacy_building_rules
    }

    /// Called for each building that finished construction or an upgrade this tick.
    pub(crate) fn note_era_structure_ready(&mut self, kind: BuildingKind, level: u8, owner: u16) {
        if owner == 0 || self.eras.pending_trigger.is_some() {
            return;
        }
        let next = Era::from_index(self.eras.era.saturating_add(1));
        if next.is_some_and(|era| era.opened_by(kind, level)) {
            self.eras.pending_trigger = Some((owner, kind, level));
        }
    }

    /// Opens the next era when its trigger is met and closes offers whose timer ran out.
    pub fn execute_eras(&mut self) {
        if self.state.phase != GamePhase::Playing || !self.eras_enabled() {
            return;
        }
        if let Some(offer) = self.eras.offer {
            if self.state.tick < offer.deadline_tick {
                return;
            }
            self.close_era_offer();
        }
        let Some(next) = Era::from_index(self.eras.era.saturating_add(1)) else {
            self.eras.pending_trigger = None;
            return;
        };
        let trigger = self
            .eras
            .pending_trigger
            .take()
            .filter(|&(_, kind, level)| next.opened_by(kind, level))
            .or_else(|| {
                if !std::mem::take(&mut self.eras.rescan) {
                    return None;
                }
                self.buildings
                    .iter()
                    .filter(|b| {
                        !b.under_construction
                            && b.owner_id != 0
                            && next.opened_by(b.kind, b.active_level())
                            && self.state.player(b.owner_id).is_some_and(|p| p.alive)
                    })
                    .min_by_key(|b| b.id)
                    .map(|b| (b.owner_id, b.kind, b.active_level()))
            });
        if let Some((opener, kind, level)) = trigger {
            self.open_era(next, opener, kind, level);
        }
    }

    fn open_era(&mut self, era: Era, opener: u16, kind: BuildingKind, level: u8) {
        let Some(cards) = era.cards() else {
            return;
        };
        let tick = self.state.tick;
        let tick_ms = f64::from(self.state.config.tick_rate_ms.max(1.0));
        let offer_ticks = (OFFER_SECONDS as f64 * 1000.0 / tick_ms).ceil() as u64;
        let offer = EraOffer {
            era,
            opened_tick: tick,
            deadline_tick: tick + offer_ticks.max(1),
            opener,
            kind,
            level,
        };
        self.eras.era = era as u8;
        self.eras.offer = Some(offer);

        let seed = self.state.seed;
        let mut any_human_waiting = false;
        for index in 0..self.state.players.len() {
            let player = &self.state.players[index];
            if !player.alive || !player.has_spawned {
                continue;
            }
            let pid = player.id;
            let tier = crate::intent::nation::profile::ai_tier(
                player.player_type,
                player.is_ai_controlled,
            );
            let has_port = self
                .buildings
                .iter()
                .any(|b| b.owner_id == pid && b.kind == BuildingKind::Port);
            let offered = cards.map(|card| {
                if card.needs_port() && !has_port {
                    Card::Levy
                } else {
                    card
                }
            });
            let entry = self.eras.players.entry(pid).or_default();
            match tier {
                Some(tier) => {
                    use crate::rng::NextIntExt;
                    let mut rng =
                        wyrand::WyRand::new(seed ^ (u64::from(pid) << 16) ^ ((era as u64) << 40));
                    let slot = match tier {
                        crate::intent::nation::profile::AiTier::Ghost => {
                            rng.next_int(0, 3) as usize
                        }
                        crate::intent::nation::profile::AiTier::Nation => {
                            rng.next_int(0, 2) as usize
                        }
                        crate::intent::nation::profile::AiTier::Tribe => SAFE_SLOT,
                    };
                    entry.cards[usize::from(era as u8)] = Some(offered[slot.min(2)]);
                    entry.offered = None;
                }
                None => {
                    entry.offered = Some(offered);
                    any_human_waiting = true;
                }
            }
        }
        if !any_human_waiting {
            self.close_era_offer();
        }
    }

    /// Gives every unanswered player the safe card and closes the offer.
    fn close_era_offer(&mut self) {
        let Some(offer) = self.eras.offer.take() else {
            return;
        };
        let era = usize::from(offer.era as u8);
        for cards in self.eras.players.values_mut() {
            if let Some(offered) = cards.offered.take() {
                cards.cards[era] = Some(offered[SAFE_SLOT]);
            }
        }
        self.eras.rescan = true;
    }

    pub(crate) fn apply_choose_era_card(&mut self, player_id: u16, era: Era, slot: u8) {
        let Some(offer) = self.eras.offer else {
            return;
        };
        if offer.era != era || slot > 2 {
            return;
        }
        let Some(cards) = self.eras.players.get_mut(&player_id) else {
            return;
        };
        let Some(offered) = cards.offered.take() else {
            return;
        };
        cards.cards[usize::from(era as u8)] = Some(offered[usize::from(slot)]);
        if self
            .eras
            .players
            .values()
            .all(|cards| cards.offered.is_none())
        {
            self.close_era_offer();
        }
    }

    /// Highest level the bot builder may take `kind` to for this player: the campaign cap for
    /// AI players, and for a human whatever their era cards automate (0 = not at all).
    pub(crate) fn ai_build_level_cap(&self, player_id: u16, kind: BuildingKind) -> u8 {
        let cap = self
            .campaign_unlocks
            .as_ref()
            .map_or(kind.max_level(), |unlocks| unlocks.building_level(kind));
        let Some(player) = self.state.player(player_id) else {
            return 0;
        };
        if crate::intent::nation::profile::ai_tier(player.player_type, player.is_ai_controlled)
            .is_some()
        {
            return cap;
        }
        let (mask, _) = self.eras.automation(player_id);
        let automated = if build_allowed(mask, kind, kind.max_level()) {
            kind.max_level()
        } else if build_allowed(mask, kind, 1) {
            BuildingKind::STRATEGIC_LEVEL - 1
        } else {
            0
        };
        cap.min(automated)
    }

    pub(crate) fn apply_era_automation_paused(&mut self, player_id: u16, paused: bool) {
        if let Some(cards) = self.eras.players.get_mut(&player_id) {
            cards.paused = paused;
        }
    }

    pub(crate) fn note_era_nuke(&mut self, attacker: u16, target_tile: u32) {
        let width = self.state.map.width;
        if width == 0 {
            return;
        }
        let victim = self
            .state
            .map
            .owner_id(target_tile % width, target_tile / width);
        if victim != 0 && victim != attacker && !self.eras.was_nuked_by(victim, attacker) {
            self.eras.nuked_by.push((victim, attacker));
        }
    }

    /// The automation's version of `intent`, or `None` when the player's cards do not allow it.
    pub(crate) fn era_automated_intent(
        &self,
        player_id: u16,
        mask: u32,
        intent: GameplayIntent,
    ) -> Option<GameplayIntent> {
        use auto::*;
        let allied =
            |other: u16| crate::execution::hero_effects::allied(&self.state, player_id, other);
        let building_level = |id: u64, target: Option<u8>| {
            self.buildings
                .iter()
                .find(|b| b.id == id && b.owner_id == player_id)
                .map(|b| (b.kind, target.unwrap_or(b.level.saturating_add(1))))
        };
        let allowed = match &intent {
            GameplayIntent::BuildStructure { kind, .. } => build_allowed(mask, *kind, 1),
            GameplayIntent::UpgradeStructure { building_id } => building_level(*building_id, None)
                .is_some_and(|(kind, level)| build_allowed(mask, kind, level)),
            GameplayIntent::UpgradeStructureTo {
                building_id,
                target_level,
            } => building_level(*building_id, Some(*target_level))
                .is_some_and(|(kind, level)| build_allowed(mask, kind, level)),
            GameplayIntent::Attack(attack) => {
                let target = attack.target_owner;
                !allied(target)
                    && (mask & ATTACK != 0
                        || (mask & RETALIATE != 0
                            && self.attacks.iter().any(|a| {
                                a.owner_id == target && a.target_owner == player_id && !a.retreating
                            })))
            }
            GameplayIntent::LaunchFleet { .. } => mask & TRANSPORT != 0,
            GameplayIntent::BuildingProduction { kind, .. }
            | GameplayIntent::BuildingProductionMax { kind, .. } => match kind {
                crate::game::CityArsenalKind::Warship => mask & WARSHIP_BUILD != 0,
                crate::game::CityArsenalKind::AntiNuke => mask & ANTI_NUKE != 0,
                crate::game::CityArsenalKind::Nuke => mask & (NUKE | MIRV) != 0,
            },
            GameplayIntent::BuildShip { kind, .. } => {
                *kind == crate::game::UnitType::Warship && mask & WARSHIP_BUILD != 0
            }
            GameplayIntent::MoveWarships { .. } | GameplayIntent::PatrolWarships { .. } => {
                mask & WARSHIP_MOVE != 0
            }
            GameplayIntent::LaunchNuke { kind, target_tile } => {
                let width = self.state.map.width.max(1);
                let victim = self
                    .state
                    .map
                    .owner_id(target_tile % width, target_tile / width);
                if victim == 0 || allied(victim) {
                    return None;
                }
                let retaliation =
                    mask & NUKE_RETALIATE != 0 && self.eras.was_nuked_by(player_id, victim);
                let kind = match kind {
                    NukeKind::MIRV if mask & MIRV != 0 => NukeKind::MIRV,
                    // Without the finale card the strongest allowed bomb stands in for a MIRV.
                    _ if mask & NUKE != 0 || retaliation => {
                        if *kind != NukeKind::AtomBomb
                            && self.player_has_nuclear_capability(player_id, NukeKind::HydrogenBomb)
                        {
                            NukeKind::HydrogenBomb
                        } else {
                            NukeKind::AtomBomb
                        }
                    }
                    _ => return None,
                };
                return Some(GameplayIntent::LaunchNuke {
                    kind,
                    target_tile: *target_tile,
                });
            }
            GameplayIntent::ProposeAlliance { target_player }
            | GameplayIntent::AcceptAlliance { target_player }
            | GameplayIntent::RejectAlliance { target_player } => {
                mask & DIPLOMACY != 0 && self.state.player(*target_player).is_some()
            }
            _ => false,
        };
        allowed.then_some(intent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_city_two_opens_classical_and_the_timer_keeps_the_safe_card() {
        use crate::game::GameState;
        use crate::game_config::GameConfig;
        use crate::player::Player;
        use crate::water_components::WaterComponents;

        let config = GameConfig::default();
        let mut state = GameState::new(1, 32, 32, config.clone());
        state.phase = GamePhase::Playing;
        let mut human = Player::new_human(1, "Human".into(), [1.0; 3], &config);
        human.has_spawned = true;
        human.tile_count = 1;
        state.register_player(human);
        let mut engine = SowEngine::new(state, WaterComponents::default());

        engine.note_era_structure_ready(BuildingKind::City, 2, 1);
        engine.execute_eras();
        let offer = engine.eras.offer.expect("Classical offer opens");
        assert_eq!((offer.era, offer.opener), (Era::Classical, 1));

        engine.state.tick = offer.deadline_tick;
        engine.execute_eras();
        assert!(engine.eras.offer.is_none());
        assert_eq!(engine.eras.player(1).unwrap().cards[1], Some(Card::Balance));
    }
}
