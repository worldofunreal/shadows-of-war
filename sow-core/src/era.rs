//! Match eras: one per building level. The first player of any kind to finish a building of
//! an era's trigger kind at the era's level opens that era for everyone. Each living player
//! then keeps one of three cards. A card is either a permanent bonus or a one-time payout;
//! unanswered offers resolve to the safe centre card when the timer runs out.
//!
//! The Council: once a human holds a card, it upgrades their building closest to the next
//! era's trigger whenever they can afford that step. It does nothing else.

use crate::engine::SowEngine;
use crate::game::{BuildingKind, GamePhase, NukeKind};
use crate::protocol::{GameplayIntent, StampedIntent};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Wall-clock seconds an offer stays open: a one-second card deal, then the 10-second countdown.
pub const OFFER_SECONDS: u64 = 11;

/// Index of the safe card in every offer; it is also the one kept when the timer runs out.
pub const SAFE_SLOT: usize = 1;

/// Ticks between two Council looks at a player's next era step (3 s at the default tick).
const COUNCIL_INTERVAL_TICKS: u64 = 30;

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
        use Card::*;
        Some(match self {
            Era::Ancient => return None,
            Era::Classical => [BreadAndCircuses, GoldenMean, IronDiscipline],
            Era::Medieval => [DivineRight, HoldTheLine, FeudalObligations],
            Era::Renaissance => [NavalBlockade, PrintingPress, EasyCredit],
            Era::Industrial => [VoluntaryConscription, InvisibleHand, CoalAndSteel],
            Era::Atomic => [PeacefulAtom, PeaceThroughStrength, PeaceDividend],
            Era::Modern => [ShockAndAwe, MilitaryIndustrialComplex, TooBigToFail],
            Era::Future => [MissionAccomplished, EndOfHistory, GunboatDiplomacy],
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Card {
    BreadAndCircuses,
    GoldenMean,
    IronDiscipline,
    DivineRight,
    HoldTheLine,
    FeudalObligations,
    NavalBlockade,
    PrintingPress,
    EasyCredit,
    VoluntaryConscription,
    InvisibleHand,
    CoalAndSteel,
    PeacefulAtom,
    PeaceThroughStrength,
    PeaceDividend,
    ShockAndAwe,
    MilitaryIndustrialComplex,
    TooBigToFail,
    MissionAccomplished,
    EndOfHistory,
    GunboatDiplomacy,
    /// Stand-in for a naval card when the player owns no Port.
    ProudlyLandlocked,
}

/// What a one-time card pays the moment it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payout {
    /// This many seconds of the player's current gold income.
    GoldSeconds(u32),
    /// Troops refilled to the player's maximum.
    RefillTroops,
}

impl Card {
    /// Stable id for text keys (`hud.era_card_<key>` and `…_body`).
    pub const fn key(self) -> &'static str {
        match self {
            Card::BreadAndCircuses => "bread_and_circuses",
            Card::GoldenMean => "golden_mean",
            Card::IronDiscipline => "iron_discipline",
            Card::DivineRight => "divine_right",
            Card::HoldTheLine => "hold_the_line",
            Card::FeudalObligations => "feudal_obligations",
            Card::NavalBlockade => "naval_blockade",
            Card::PrintingPress => "printing_press",
            Card::EasyCredit => "easy_credit",
            Card::VoluntaryConscription => "voluntary_conscription",
            Card::InvisibleHand => "invisible_hand",
            Card::CoalAndSteel => "coal_and_steel",
            Card::PeacefulAtom => "peaceful_atom",
            Card::PeaceThroughStrength => "peace_through_strength",
            Card::PeaceDividend => "peace_dividend",
            Card::ShockAndAwe => "shock_and_awe",
            Card::MilitaryIndustrialComplex => "military_industrial_complex",
            Card::TooBigToFail => "too_big_to_fail",
            Card::MissionAccomplished => "mission_accomplished",
            Card::EndOfHistory => "end_of_history",
            Card::GunboatDiplomacy => "gunboat_diplomacy",
            Card::ProudlyLandlocked => "proudly_landlocked",
        }
    }

    pub const fn needs_port(self) -> bool {
        matches!(self, Card::NavalBlockade | Card::GunboatDiplomacy)
    }

    /// One-time payout, or `None` for a permanent bonus.
    pub const fn payout(self) -> Option<Payout> {
        match self {
            Card::FeudalObligations => Some(Payout::RefillTroops),
            Card::EasyCredit => Some(Payout::GoldSeconds(180)),
            Card::TooBigToFail => Some(Payout::GoldSeconds(300)),
            _ => None,
        }
    }

    /// Adds this card's permanent bonus. `launched_nuke` ends the Peace Dividend.
    fn add_to(self, bonus: &mut EraBonus, launched_nuke: bool) {
        match self {
            Card::BreadAndCircuses => {
                bonus.gold += 0.15;
                bonus.troops -= 0.05;
            }
            Card::GoldenMean => {
                bonus.gold += 0.07;
                bonus.troops += 0.07;
            }
            Card::IronDiscipline => {
                bonus.gold -= 0.05;
                bonus.troops += 0.15;
            }
            Card::DivineRight => bonus.attack += 0.15,
            Card::HoldTheLine => bonus.defense += 0.20,
            Card::NavalBlockade => bonus.warship_cost -= 0.30,
            Card::PrintingPress => bonus.trade_upgrade_pct += 25,
            Card::VoluntaryConscription => bonus.max_troops += 0.15,
            Card::InvisibleHand => bonus.gold += 0.10,
            Card::CoalAndSteel => bonus.military_upgrade_pct += 25,
            Card::PeacefulAtom => bonus.nuke_cost -= 0.25,
            Card::PeaceThroughStrength => bonus.sam_charges += 1,
            Card::PeaceDividend if !launched_nuke => bonus.gold += 0.15,
            Card::ShockAndAwe => bonus.attack += 0.20,
            Card::MilitaryIndustrialComplex => bonus.upgrade_pct += 20,
            Card::MissionAccomplished => bonus.mirv_cost -= 0.30,
            Card::EndOfHistory => bonus.attack += 0.25,
            Card::GunboatDiplomacy => bonus.transport_troops += 0.50,
            Card::ProudlyLandlocked => bonus.troops += 0.10,
            Card::PeaceDividend
            | Card::FeudalObligations
            | Card::EasyCredit
            | Card::TooBigToFail => {}
        }
    }
}

/// Permanent bonuses from a player's held cards, kept on the player so every rule that reads
/// player data (income, combat, prices) sees the same values.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EraBonus {
    /// Gold and troop income multipliers.
    pub gold: f64,
    pub troops: f64,
    pub max_troops: f64,
    /// Attack and defense multipliers against other players.
    pub attack: f64,
    pub defense: f64,
    pub warship_cost: f64,
    /// Atom and Hydrogen bomb price multiplier.
    pub nuke_cost: f64,
    pub mirv_cost: f64,
    /// Multiplier on troops a transport lands on enemy shores.
    pub transport_troops: f64,
    /// Extra interceptions each SAM Tower holds.
    pub sam_charges: u8,
    /// Upgrade discount percent: Ports and Trading Posts, Camps and Towers, and every kind.
    pub trade_upgrade_pct: u8,
    pub military_upgrade_pct: u8,
    pub upgrade_pct: u8,
}

impl Default for EraBonus {
    fn default() -> Self {
        Self {
            gold: 1.0,
            troops: 1.0,
            max_troops: 1.0,
            attack: 1.0,
            defense: 1.0,
            warship_cost: 1.0,
            nuke_cost: 1.0,
            mirv_cost: 1.0,
            transport_troops: 1.0,
            sam_charges: 0,
            trade_upgrade_pct: 0,
            military_upgrade_pct: 0,
            upgrade_pct: 0,
        }
    }
}

impl EraBonus {
    pub fn from_cards(cards: impl Iterator<Item = Card>, launched_nuke: bool) -> Self {
        let mut bonus = Self::default();
        for card in cards {
            card.add_to(&mut bonus, launched_nuke);
        }
        bonus
    }

    /// Upgrade discount percent for `kind`.
    pub fn upgrade_discount_pct(&self, kind: BuildingKind) -> u32 {
        let by_kind = match kind {
            BuildingKind::Port | BuildingKind::TradingPost => self.trade_upgrade_pct,
            BuildingKind::MilitaryCamp | BuildingKind::Tower => self.military_upgrade_pct,
            _ => 0,
        };
        u32::from(by_kind) + u32::from(self.upgrade_pct)
    }

    /// Launch price multiplier for `kind`.
    pub fn nuke_price_multiplier(&self, kind: NukeKind) -> f64 {
        match kind {
            NukeKind::MIRV => self.mirv_cost,
            _ => self.nuke_cost,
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
    /// The player paused the Council; card bonuses still apply.
    pub paused: bool,
    /// The player has launched a nuke (ends the Peace Dividend).
    #[serde(default)]
    pub launched_nuke: bool,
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
}

impl EraState {
    pub fn current(&self) -> Era {
        Era::from_index(self.era).unwrap_or(Era::Ancient)
    }

    pub fn player(&self, player_id: u16) -> Option<&PlayerEraCards> {
        self.players.get(&player_id)
    }

    /// Whether the Council works for this player: they hold a card and have not paused it.
    pub fn council_active(&self, player_id: u16) -> bool {
        self.player(player_id)
            .is_some_and(|cards| !cards.paused && cards.held().next().is_some())
    }
}

/// The Council's next move for a player: upgrade `building_id` to `target_level` for `cost`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CouncilStep {
    pub building_id: u64,
    pub kind: BuildingKind,
    pub target_level: u8,
    pub cost: f64,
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
        self.execute_council();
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
                    Card::ProudlyLandlocked
                } else {
                    card
                }
            });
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
                    self.eras.players.entry(pid).or_default().offered = None;
                    self.keep_era_card(pid, era, offered[slot.min(2)]);
                }
                None => {
                    self.eras.players.entry(pid).or_default().offered = Some(offered);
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
        let unanswered: Vec<(u16, Card)> = self
            .eras
            .players
            .iter_mut()
            .filter_map(|(&pid, cards)| {
                cards
                    .offered
                    .take()
                    .map(|offered| (pid, offered[SAFE_SLOT]))
            })
            .collect();
        for (pid, card) in unanswered {
            self.keep_era_card(pid, offer.era, card);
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
        let Some(offered) = self
            .eras
            .players
            .get_mut(&player_id)
            .and_then(|cards| cards.offered.take())
        else {
            return;
        };
        self.keep_era_card(player_id, era, offered[usize::from(slot)]);
        if self
            .eras
            .players
            .values()
            .all(|cards| cards.offered.is_none())
        {
            self.close_era_offer();
        }
    }

    /// The only place a card is kept: stores it, pays a one-time card, refreshes the bonus.
    fn keep_era_card(&mut self, player_id: u16, era: Era, card: Card) {
        self.eras.players.entry(player_id).or_default().cards[usize::from(era as u8)] = Some(card);
        let ticks_per_second = 1000.0 / f64::from(self.state.config.tick_rate_ms.max(1.0));
        if let Some(player) = self.state.player_mut(player_id) {
            match card.payout() {
                Some(Payout::GoldSeconds(seconds)) => {
                    let gold =
                        player.gold_per_tick.max(0.0) * ticks_per_second * f64::from(seconds);
                    player.credit_gold(gold);
                }
                Some(Payout::RefillTroops) => {
                    player.troops = player.troops.max(player.max_troops);
                }
                None => {}
            }
        }
        self.refresh_era_bonus(player_id);
    }

    fn refresh_era_bonus(&mut self, player_id: u16) {
        let bonus = self
            .eras
            .player(player_id)
            .map_or_else(EraBonus::default, |cards| {
                EraBonus::from_cards(cards.held(), cards.launched_nuke)
            });
        if let Some(player) = self.state.player_mut(player_id) {
            player.era_bonus = bonus;
        }
    }

    pub(crate) fn apply_era_automation_paused(&mut self, player_id: u16, paused: bool) {
        if let Some(cards) = self.eras.players.get_mut(&player_id) {
            cards.paused = paused;
        }
    }

    pub(crate) fn note_era_nuke(&mut self, attacker: u16) {
        if let Some(cards) = self.eras.players.get_mut(&attacker)
            && !cards.launched_nuke
        {
            cards.launched_nuke = true;
            self.refresh_era_bonus(attacker);
        }
    }

    /// The Council's next move for `player_id`: their building of the next era's trigger kind
    /// that is closest to the trigger level, one level up. Waits while one of them is upgrading.
    pub fn council_step(&self, player_id: u16) -> Option<CouncilStep> {
        let next = Era::from_index(self.eras.era.saturating_add(1))?;
        let kinds = next.trigger_kinds();
        let mut best: Option<(u8, std::cmp::Reverse<u64>, CouncilStep)> = None;
        for building in self
            .buildings
            .iter()
            .filter(|b| b.owner_id == player_id && kinds.contains(&b.kind))
        {
            let level = self.building_reserved_level(*building);
            if building.under_construction || level > building.active_level() {
                return None;
            }
            if level >= next.level() {
                continue;
            }
            let target_level = level + 1;
            let Some((cost, _, _)) = self.structure_upgrade_to_quote(building.id, target_level)
            else {
                continue;
            };
            let rank = (level, std::cmp::Reverse(building.id));
            if best.as_ref().is_none_or(|(l, id, _)| rank > (*l, *id)) {
                best = Some((
                    rank.0,
                    rank.1,
                    CouncilStep {
                        building_id: building.id,
                        kind: building.kind,
                        target_level,
                        cost,
                    },
                ));
            }
        }
        best.map(|(_, _, step)| step)
    }

    /// Takes each human's next era step as soon as they can afford it, every few seconds.
    fn execute_council(&mut self) {
        let tick = self.state.tick;
        let mut orders = Vec::new();
        for player in &self.state.players {
            if !player.alive
                || crate::intent::nation::profile::ai_tier(
                    player.player_type,
                    player.is_ai_controlled,
                )
                .is_some()
                || (tick + u64::from(player.id)) % COUNCIL_INTERVAL_TICKS != 0
                || !self.eras.council_active(player.id)
            {
                continue;
            }
            if let Some(step) = self.council_step(player.id)
                && player.gold >= step.cost
            {
                orders.push(StampedIntent {
                    player_id: player.id,
                    intent: GameplayIntent::UpgradeStructureTo {
                        building_id: step.building_id,
                        target_level: step.target_level,
                    },
                });
            }
        }
        for (index, order) in orders.iter().enumerate() {
            self.apply_stamped_intent(order, index as u32);
        }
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
        assert_eq!(
            engine.eras.player(1).unwrap().cards[1],
            Some(Card::GoldenMean)
        );
    }
}
