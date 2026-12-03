//! Eras are personal. A player enters Ancient with their first City, then each era as their
//! best City (the capital) reaches its level (City 2 is Classical, City 8 is Future).
//!
//! Two systems ride on eras:
//! - **Policies**: each era entered deals three policies with a timer (the safe centre one if
//!   it runs out). The kept one is a permanent bonus or a one-time payout (paid the first
//!   time only). A player can swap an era's policy for another of that era's three for gold.
//! - **Council**: the bot planner plays for a human on a staged 10-second turn, through the
//!   modules they turn on (economy, defense, expansion, offensive). It never answers
//!   alliances, sends resources or launches nukes: those stay with the player.
//!
//! With the economy module on, the Council splits the income: half for the capital's next era step,
//! half as a budget for everything else it builds. Neither side starves the other, and the
//! era (a policy and two skill points) never waits on a Farm.

use crate::engine::SowEngine;
use crate::game::{BuildingKind, GamePhase, NukeKind};
use crate::protocol::{GameplayIntent, StampedIntent};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Wall-clock seconds an offer stays open before the default center policy is kept.
pub const OFFER_SECONDS: u64 = 30;

/// Index of the safe card in every offer; it is also the one kept when the timer runs out.
pub const SAFE_SLOT: usize = 1;

/// Ticks between two Council turns for one player (10 s at the default tick). Each player's
/// turns are staged by id so their work spreads over the interval: the capital step at
/// offset 0, everything else half an interval later.
const COUNCIL_INTERVAL_TICKS: u64 = 100;

/// Whether `player_id`'s Council acts this tick: `act` picks the planner turn, otherwise the
/// capital-step turn.
pub fn council_turn(tick: u64, player_id: u16, act: bool) -> bool {
    let offset = if act { COUNCIL_INTERVAL_TICKS / 2 } else { 0 };
    (tick + u64::from(player_id) + offset) % COUNCIL_INTERVAL_TICKS == 0
}

/// Ticks between two looks at every player's best City (1 s at the default tick).
const ERA_SCAN_TICKS: u64 = 10;

/// IQ the bot planner plays at when it acts for a human's Council: the top of the range, so
/// it runs the pro Ghost brain while the player's modules choose what it may do.
pub const COUNCIL_IQ: u32 = 180;

/// Share of income the capital keeps while it climbs; the rest of the Council builds with the
/// other share, saved up to [`COUNCIL_BUDGET_SECONDS`] of income.
const CAPITAL_SHARE: f64 = 0.5;
const COUNCIL_BUDGET_SECONDS: f64 = 120.0;

/// Swapping a policy costs this many seconds of gold income per era of the policy
/// (Ancient ×1 … Future ×8)…
const SWAP_INCOME_SECONDS: f64 = 60.0;
/// …and never less than this much gold.
const SWAP_MIN_GOLD: f64 = 100.0;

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

    pub fn from_key(key: &str) -> Option<Era> {
        Self::ALL.into_iter().find(|era| era.key() == key)
    }

    /// Building level this era stands for (Ancient 1 … Future 8).
    pub const fn level(self) -> u8 {
        self as u8 + 1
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

    /// The three policies of this era; the safe one sits at [`SAFE_SLOT`]. A player without
    /// a Port is dealt Proudly Landlocked in place of a naval one ([`SowEngine::era_deal`]).
    pub const fn cards(self) -> [Card; 3] {
        use Card::*;
        match self {
            Era::Ancient => [TerraNullius, GoodFences, SquattersRights],
            Era::Classical => [CivilizingMission, SpoilsOfWar, BreadAndCircuses],
            Era::Medieval => [DivineRight, FeudalObligations, HoldTheLine],
            Era::Renaissance => [NavalBlockade, JointStock, PrintingPress],
            Era::Industrial => [VoluntaryConscription, InvisibleHand, CoalAndSteel],
            Era::Atomic => [PeacefulAtom, PeaceThroughStrength, PeaceDividend],
            Era::Modern => [ShockAndAwe, TooBigToFail, MilitaryIndustrialComplex],
            Era::Future => [EndOfHistory, MissionAccomplished, GunboatDiplomacy],
        }
    }

    /// Seconds of gold income it costs to swap this era's policy.
    fn swap_seconds(self) -> f64 {
        SWAP_INCOME_SECONDS * f64::from(self.level())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Card {
    TerraNullius,
    SquattersRights,
    GoodFences,
    CivilizingMission,
    SpoilsOfWar,
    BreadAndCircuses,
    DivineRight,
    FeudalObligations,
    HoldTheLine,
    NavalBlockade,
    JointStock,
    PrintingPress,
    ProudlyLandlocked,
    VoluntaryConscription,
    InvisibleHand,
    CoalAndSteel,
    PeacefulAtom,
    PeaceThroughStrength,
    PeaceDividend,
    ShockAndAwe,
    TooBigToFail,
    MilitaryIndustrialComplex,
    MissionAccomplished,
    EndOfHistory,
    GunboatDiplomacy,
}

/// What a one-time card pays the moment it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payout {
    /// Troops and gold granted immediately. Troops are capped by the player's troop capacity.
    ResourceBundle {
        troops: u32,
        gold_seconds: u16,
        flat_gold: u32,
    },
}

impl Card {
    pub const ALL: [Card; 25] = {
        use Card::*;
        [
            TerraNullius,
            SquattersRights,
            GoodFences,
            CivilizingMission,
            SpoilsOfWar,
            BreadAndCircuses,
            DivineRight,
            FeudalObligations,
            HoldTheLine,
            NavalBlockade,
            JointStock,
            PrintingPress,
            ProudlyLandlocked,
            VoluntaryConscription,
            InvisibleHand,
            CoalAndSteel,
            PeacefulAtom,
            PeaceThroughStrength,
            PeaceDividend,
            ShockAndAwe,
            TooBigToFail,
            MilitaryIndustrialComplex,
            MissionAccomplished,
            EndOfHistory,
            GunboatDiplomacy,
        ]
    };

    const fn bit(self) -> u32 {
        1 << self as u8
    }

    /// Needs a Port to use: dealt as Proudly Landlocked to a player without one.
    pub const fn naval(self) -> bool {
        matches!(self, Card::NavalBlockade | Card::GunboatDiplomacy)
    }

    /// Stable id for text keys (`hud.era_card_<key>` and `…_body`).
    pub const fn key(self) -> &'static str {
        match self {
            Card::TerraNullius => "terra_nullius",
            Card::SquattersRights => "squatters_rights",
            Card::GoodFences => "good_fences",
            Card::CivilizingMission => "civilizing_mission",
            Card::SpoilsOfWar => "spoils_of_war",
            Card::BreadAndCircuses => "bread_and_circuses",
            Card::DivineRight => "divine_right",
            Card::FeudalObligations => "feudal_obligations",
            Card::HoldTheLine => "hold_the_line",
            Card::NavalBlockade => "naval_blockade",
            Card::JointStock => "joint_stock",
            Card::PrintingPress => "printing_press",
            Card::ProudlyLandlocked => "proudly_landlocked",
            Card::VoluntaryConscription => "voluntary_conscription",
            Card::InvisibleHand => "invisible_hand",
            Card::CoalAndSteel => "coal_and_steel",
            Card::PeacefulAtom => "peaceful_atom",
            Card::PeaceThroughStrength => "peace_through_strength",
            Card::PeaceDividend => "peace_dividend",
            Card::ShockAndAwe => "shock_and_awe",
            Card::TooBigToFail => "too_big_to_fail",
            Card::MilitaryIndustrialComplex => "military_industrial_complex",
            Card::MissionAccomplished => "mission_accomplished",
            Card::EndOfHistory => "end_of_history",
            Card::GunboatDiplomacy => "gunboat_diplomacy",
        }
    }

    /// One-time payout, or `None` for a permanent bonus.
    pub const fn payout(self) -> Option<Payout> {
        match self {
            Card::GoodFences => Some(Payout::ResourceBundle {
                troops: 5_000,
                gold_seconds: 0,
                flat_gold: 100,
            }),
            Card::SpoilsOfWar => Some(Payout::ResourceBundle {
                troops: 10_000,
                gold_seconds: 30,
                flat_gold: 0,
            }),
            Card::FeudalObligations => Some(Payout::ResourceBundle {
                troops: 20_000,
                gold_seconds: 60,
                flat_gold: 0,
            }),
            Card::JointStock => Some(Payout::ResourceBundle {
                troops: 40_000,
                gold_seconds: 90,
                flat_gold: 0,
            }),
            Card::InvisibleHand => Some(Payout::ResourceBundle {
                troops: 80_000,
                gold_seconds: 120,
                flat_gold: 0,
            }),
            Card::PeaceThroughStrength => Some(Payout::ResourceBundle {
                troops: 160_000,
                gold_seconds: 180,
                flat_gold: 0,
            }),
            Card::TooBigToFail => Some(Payout::ResourceBundle {
                troops: 320_000,
                gold_seconds: 300,
                flat_gold: 0,
            }),
            Card::MissionAccomplished => Some(Payout::ResourceBundle {
                troops: 640_000,
                gold_seconds: 360,
                flat_gold: 0,
            }),
            _ => None,
        }
    }

    /// Adds this card's permanent bonus. `launched_nuke` ends the Peace Dividend.
    fn add_to(self, bonus: &mut EraBonus, launched_nuke: bool) {
        match self {
            Card::TerraNullius => bonus.tribe_attack += 0.25,
            Card::SquattersRights => bonus.gold += 0.10,
            Card::HoldTheLine => bonus.defense += 0.20,
            Card::CivilizingMission => bonus.tribe_attack += 0.20,
            Card::BreadAndCircuses => {
                bonus.gold += 0.15;
                bonus.troops -= 0.05;
            }
            Card::DivineRight => bonus.attack += 0.15,
            Card::NavalBlockade => bonus.warship_cost -= 0.30,
            Card::PrintingPress => bonus.trade_upgrade_pct += 25,
            Card::ProudlyLandlocked => bonus.troops += 0.10,
            Card::VoluntaryConscription => bonus.max_troops += 0.15,
            Card::CoalAndSteel => bonus.military_upgrade_pct += 25,
            Card::PeacefulAtom => bonus.nuke_cost -= 0.25,
            Card::PeaceDividend if !launched_nuke => bonus.gold += 0.15,
            Card::ShockAndAwe => bonus.attack += 0.20,
            Card::MilitaryIndustrialComplex => bonus.upgrade_pct += 20,
            Card::EndOfHistory => bonus.attack += 0.25,
            Card::GunboatDiplomacy => bonus.transport_troops += 0.50,
            Card::GoodFences
            | Card::SpoilsOfWar
            | Card::FeudalObligations
            | Card::JointStock
            | Card::InvisibleHand
            | Card::PeaceThroughStrength
            | Card::TooBigToFail
            | Card::MissionAccomplished
            | Card::PeaceDividend => {}
        }
    }
}

/// Permanent bonuses from a player's policies, kept on the player so every rule that reads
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
    /// Capture speed on neutral land, and troop strength there (cost = 1 / strength).
    pub neutral_speed: f64,
    pub neutral_strength: f64,
    /// Extra attack against tribes, on top of `attack`.
    pub tribe_attack: f64,
    /// Multiplier on this player's share of an eliminated tribe's gold.
    pub tribe_bounty: f64,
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
            neutral_speed: 1.0,
            neutral_strength: 1.0,
            tribe_attack: 1.0,
            tribe_bounty: 1.0,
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

/// One family of decisions the Council may take for the player, at its module's rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Skill {
    /// 1 capital toward the next era, 2 found Cities, 3 raise the others to the capital.
    Cities,
    Farms,
    TradingPosts,
    Ports,
    Towers,
    /// Land attacks only on whoever attacks this player.
    Retaliation,
    /// Towers at SAM level.
    Sam,
    AntiNukes,
    Camps,
    /// Land attacks on neutral land and tribes; rank 2 commits more troops.
    HuntTribes,
    /// 1 builds warships, 2 also sails and patrols them.
    Warships,
    /// Troop transports.
    Landings,
    /// Land attacks on any player who is not an ally.
    Offensive,
    Factories,
}

impl Skill {
    pub const ALL: [Skill; 14] = {
        use Skill::*;
        [
            Cities,
            Farms,
            TradingPosts,
            Ports,
            Towers,
            Retaliation,
            Sam,
            AntiNukes,
            Camps,
            HuntTribes,
            Warships,
            Landings,
            Offensive,
            Factories,
        ]
    };

    /// Ranks this skill reaches when its module is on; each rank raises how far it goes.
    pub const fn max_rank(self) -> u8 {
        match self {
            Skill::Cities
            | Skill::Farms
            | Skill::Factories
            | Skill::TradingPosts
            | Skill::Towers
            | Skill::Camps => 3,
            Skill::Ports | Skill::Sam | Skill::HuntTribes | Skill::Warships => 2,
            Skill::Retaliation | Skill::AntiNukes | Skill::Landings | Skill::Offensive => 1,
        }
    }

    /// The building this skill builds and upgrades, and the level cap each rank allows.
    /// Cities are separate: see [`SowEngine::council_level_cap`].
    pub const fn building(self) -> Option<(BuildingKind, &'static [u8])> {
        const SAM: u8 = BuildingKind::STRATEGIC_LEVEL;
        match self {
            Skill::Farms => Some((BuildingKind::Farm, &[1, 4, 8])),
            Skill::Factories => Some((BuildingKind::Factory, &[1, 4, 8])),
            Skill::TradingPosts => Some((BuildingKind::TradingPost, &[1, 4, 8])),
            Skill::Camps => Some((BuildingKind::MilitaryCamp, &[1, 4, 8])),
            Skill::Ports => Some((BuildingKind::Port, &[1, 8])),
            Skill::Towers => Some((BuildingKind::Tower, &[1, 4, SAM - 1])),
            Skill::Sam => Some((BuildingKind::Tower, &[SAM, 8])),
            _ => None,
        }
    }
}

/// The Council's 1-click modules (bitmask in [`PlayerEraCards::mask`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum CouncilModule {
    Economy,
    Defense,
    Expansion,
    Offensive,
}

impl CouncilModule {
    pub const ALL: [CouncilModule; 4] = [
        CouncilModule::Economy,
        CouncilModule::Defense,
        CouncilModule::Expansion,
        CouncilModule::Offensive,
    ];

    pub const fn bit(self) -> u8 {
        1 << (self as u8)
    }

    pub const fn key(self) -> &'static str {
        match self {
            CouncilModule::Economy => "economy",
            CouncilModule::Defense => "defense",
            CouncilModule::Expansion => "expansion",
            CouncilModule::Offensive => "offensive",
        }
    }

    pub const fn skills(self) -> &'static [Skill] {
        use Skill::*;
        match self {
            CouncilModule::Economy => &[Cities, Farms, Factories, TradingPosts, Ports],
            CouncilModule::Defense => &[Towers, Retaliation, Sam, AntiNukes],
            CouncilModule::Expansion => &[Camps, HuntTribes, Warships, Landings],
            CouncilModule::Offensive => &[Offensive],
        }
    }
}

/// One player's policies, Council modules and the open offer waiting for their answer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerEraCards {
    /// The policy kept for each era entered.
    pub slots: [Option<Card>; 8],
    /// Policies whose one-time payout was already paid this match.
    pub paid: u32,
    /// Eras entered (1 = Ancient … 8 = Future).
    pub points: u8,
    /// Council modules turned on, one bit per [`CouncilModule`].
    pub mask: u8,
    /// Cards dealt for the open offer.
    pub offered: Option<[Card; 3]>,
    /// The open offer's era and timer.
    pub offer: Option<EraOffer>,
    /// The player paused the Council; policy bonuses still apply.
    pub paused: bool,
    /// The player has launched a nuke (ends the Peace Dividend).
    pub launched_nuke: bool,
    /// Gold the Council may still spend on anything but the capital while the capital climbs.
    pub budget: f64,
}

impl PlayerEraCards {
    /// Kept policies, by era.
    pub fn held(&self) -> impl Iterator<Item = Card> + '_ {
        self.slots.iter().flatten().copied()
    }

    /// The era this player is in (Ancient before any era has opened too).
    pub fn era(&self) -> Era {
        Era::from_index(self.points.saturating_sub(1)).unwrap_or(Era::Ancient)
    }

    /// `skill`'s rank: its maximum while one of its modules is on, otherwise 0.
    pub fn rank(&self, skill: Skill) -> u8 {
        let on = CouncilModule::ALL
            .into_iter()
            .any(|module| self.mask & module.bit() != 0 && module.skills().contains(&skill));
        if on { skill.max_rank() } else { 0 }
    }

    /// Bitmask of the enabled [`CouncilModule`]s.
    pub fn council_mask(&self) -> u8 {
        self.mask
    }
}

/// A player's open card offer: their best City reached `level`, which opens `era`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EraOffer {
    pub era: Era,
    pub opened_tick: u64,
    pub deadline_tick: u64,
    pub level: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EraState {
    pub players: BTreeMap<u16, PlayerEraCards>,
}

impl EraState {
    /// The era `player_id` has reached (Ancient before any has opened).
    pub fn era_of(&self, player_id: u16) -> Era {
        self.player(player_id)
            .map_or(Era::Ancient, PlayerEraCards::era)
    }

    pub fn player(&self, player_id: u16) -> Option<&PlayerEraCards> {
        self.players.get(&player_id)
    }

    /// `skill`'s rank for the Council, 0 while it is paused.
    pub fn council_rank(&self, player_id: u16, skill: Skill) -> u8 {
        self.player(player_id)
            .filter(|cards| !cards.paused)
            .map_or(0, |cards| cards.rank(skill))
    }

    /// Whether the Council works for this player: a module is on and they have not paused it.
    pub fn council_active(&self, player_id: u16) -> bool {
        self.player(player_id)
            .is_some_and(|cards| !cards.paused && cards.mask != 0)
    }

    /// Whether the planner builds for this player (the capital step runs on its own).
    pub fn council_builds(&self, player_id: u16) -> bool {
        self.council_rank(player_id, Skill::Cities) >= 2
            || Skill::ALL.into_iter().any(|skill| {
                skill.building().is_some() && self.council_rank(player_id, skill) > 0
            })
    }

    /// Whether the planner attacks or sails for this player.
    pub fn council_acts(&self, player_id: u16) -> bool {
        Skill::ALL.into_iter().any(|skill| {
            skill.building().is_none()
                && skill != Skill::Cities
                && self.council_rank(player_id, skill) > 0
        })
    }
}

/// The Council's next capital step for a player: upgrade `building_id` to `target_level`.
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

    /// Opens each player's next era when their best City reaches it, closes offers whose
    /// timer ran out and runs the capital step.
    pub fn execute_eras(&mut self) {
        if self.state.phase != GamePhase::Playing || !self.eras_enabled() {
            return;
        }
        let tick = self.state.tick;
        let expired: Vec<u16> = self
            .eras
            .players
            .iter()
            .filter(|(_, cards)| cards.offer.is_some_and(|offer| tick >= offer.deadline_tick))
            .map(|(&pid, _)| pid)
            .collect();
        for pid in expired {
            self.close_era_offer(pid);
        }
        self.execute_council();
        if tick % ERA_SCAN_TICKS != 0 {
            return;
        }
        let mut best_city: BTreeMap<u16, u8> = BTreeMap::new();
        for building in &self.buildings {
            if building.kind == BuildingKind::City
                && building.owner_id != 0
                && !building.under_construction
            {
                let level = best_city.entry(building.owner_id).or_default();
                *level = (*level).max(building.active_level());
            }
        }
        let mut entering = Vec::new();
        for player in &self.state.players {
            if !player.alive || !player.has_spawned || player.tile_count == 0 {
                continue;
            }
            let cards = self.eras.player(player.id);
            if cards.is_some_and(|cards| cards.offer.is_some()) {
                continue;
            }
            let Some(next) = Era::from_index(cards.map_or(0, |cards| cards.points)) else {
                continue;
            };
            // Every era opens at its City level, so Ancient opens with the first City.
            let level = best_city.get(&player.id).copied().unwrap_or(0);
            if level >= next.level() {
                entering.push((player.id, next, level));
            }
        }
        for (pid, era, level) in entering {
            self.open_era(pid, era, level);
        }
    }

    /// `era`'s three policies as dealt to `pid`: a naval one becomes Proudly Landlocked
    /// while they own no Port.
    pub fn era_deal(&self, pid: u16, era: Era) -> [Card; 3] {
        let has_port = self
            .buildings
            .iter()
            .any(|b| b.owner_id == pid && b.kind == BuildingKind::Port);
        era.cards().map(|card| {
            if card.naval() && !has_port {
                Card::ProudlyLandlocked
            } else {
                card
            }
        })
    }

    /// Moves `pid` into `era` (one more policy): bots take a dealt policy at once, humans get
    /// the three with a timer.
    fn open_era(&mut self, pid: u16, era: Era, level: u8) {
        let Some(player) = self.state.player(pid) else {
            return;
        };
        let tier =
            crate::intent::nation::profile::ai_tier(player.player_type, player.is_ai_controlled);
        let offered = self.era_deal(pid, era);
        let tick = self.state.tick;
        let tick_ms = f64::from(self.state.config.tick_rate_ms.max(1.0));
        let offer_ticks = (OFFER_SECONDS as f64 * 1000.0 / tick_ms).ceil() as u64;
        let entry = self.eras.players.entry(pid).or_default();
        entry.points = era as u8 + 1;
        match tier {
            Some(tier) => {
                use crate::intent::nation::profile::AiTier;
                use crate::rng::NextIntExt;
                let mut rng = wyrand::WyRand::new(
                    self.state.seed ^ (u64::from(pid) << 16) ^ ((era as u64) << 40),
                );
                let slot = match tier {
                    AiTier::Ghost => rng.next_int(0, 3) as usize,
                    AiTier::Nation => rng.next_int(0, 2) as usize,
                    AiTier::Tribe => SAFE_SLOT,
                };
                self.set_policy(pid, era, offered[slot.min(2)]);
            }
            None => {
                entry.offered = Some(offered);
                entry.offer = Some(EraOffer {
                    era,
                    opened_tick: tick,
                    deadline_tick: tick + offer_ticks.max(1),
                    level,
                });
            }
        }
    }

    /// Keeps the safe dealt policy and closes the offer.
    fn close_era_offer(&mut self, pid: u16) {
        let Some(cards) = self.eras.players.get_mut(&pid) else {
            return;
        };
        let (Some(offer), Some(offered)) = (cards.offer.take(), cards.offered.take()) else {
            return;
        };
        self.set_policy(pid, offer.era, offered[SAFE_SLOT]);
    }

    pub(crate) fn apply_choose_era_card(&mut self, player_id: u16, era: Era, slot: u8) {
        let Some(cards) = self.eras.players.get_mut(&player_id) else {
            return;
        };
        if slot > 2 || cards.offer.is_none_or(|offer| offer.era != era) {
            return;
        }
        cards.offer = None;
        if let Some(offered) = cards.offered.take() {
            self.set_policy(player_id, era, offered[usize::from(slot)]);
        }
    }

    /// Gold `player_id` pays to swap a policy of `era`.
    pub fn era_swap_cost(&self, player_id: u16, era: Era) -> f64 {
        let ticks_per_second = 1000.0 / f64::from(self.state.config.tick_rate_ms.max(1.0));
        self.state.player(player_id).map_or(SWAP_MIN_GOLD, |player| {
            (player.gold_per_tick.max(0.0) * ticks_per_second * era.swap_seconds())
                .max(SWAP_MIN_GOLD)
                .round()
        })
    }

    /// Takes `cost` gold from `player_id`, or nothing and `false` if they lack it.
    fn pay_era_gold(&mut self, player_id: u16, cost: f64) -> bool {
        let Some(player) = self.state.player_mut(player_id).filter(|p| p.gold >= cost) else {
            return false;
        };
        player.gold -= cost;
        true
    }

    /// Replaces the policy kept for `era` with card `slot` of that era's deal, for gold.
    pub(crate) fn apply_swap_era_policy(&mut self, player_id: u16, era: Era, slot: u8) {
        let Some(cards) = self.eras.player(player_id) else {
            return;
        };
        let card = self.era_deal(player_id, era)[usize::from(slot.min(2))];
        let current = cards.slots[era as usize];
        if slot > 2 || current.is_none() || current == Some(card) || cards.offer.is_some() {
            return;
        }
        if self.pay_era_gold(player_id, self.era_swap_cost(player_id, era)) {
            self.set_policy(player_id, era, card);
        }
    }

    /// The only place a policy turns on: fills `era`'s slot, pays a one-time policy the first
    /// time only, refreshes the bonus.
    fn set_policy(&mut self, player_id: u16, era: Era, card: Card) {
        let cards = self.eras.players.entry(player_id).or_default();
        if era as u8 >= cards.points {
            return;
        }
        cards.slots[era as usize] = Some(card);
        let first_time = cards.paid & card.bit() == 0;
        cards.paid |= card.bit();
        let ticks_per_second = 1000.0 / f64::from(self.state.config.tick_rate_ms.max(1.0));
        if first_time && let Some(player) = self.state.player_mut(player_id) {
            if let Some(Payout::ResourceBundle {
                troops,
                gold_seconds,
                flat_gold,
            }) = card.payout()
            {
                let troop_cap = player.max_troops;
                player.credit_troops_capped(f64::from(troops), troop_cap);
                let gold = f64::from(flat_gold)
                    + player.gold_per_tick.max(0.0)
                        * ticks_per_second
                        * f64::from(gold_seconds);
                player.credit_gold(gold);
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

    pub(crate) fn apply_set_council_mask(&mut self, player_id: u16, mask: u8) {
        let known = CouncilModule::ALL
            .into_iter()
            .fold(0, |bits, module| bits | module.bit());
        let mask = mask & known;
        let cards = self.eras.players.entry(player_id).or_default();
        if mask != 0 && cards.mask == 0 {
            cards.paused = false;
        }
        cards.mask = mask;
    }

    pub(crate) fn apply_era_automation_paused(&mut self, player_id: u16, paused: bool) {
        self.eras.players.entry(player_id).or_default().paused = paused;
    }

    /// `attacker` launched a nuke: ends their Peace Dividend.
    pub(crate) fn note_era_nuke(&mut self, attacker: u16) {
        if let Some(cards) = self.eras.players.get_mut(&attacker)
            && !cards.launched_nuke
        {
            cards.launched_nuke = true;
            self.refresh_era_bonus(attacker);
        }
    }

    /// The capital: `player_id`'s City with the highest paid level (lowest id on a tie).
    fn council_capital(&self, player_id: u16) -> Option<(crate::building::Building, u8)> {
        self.buildings
            .iter()
            .filter(|b| b.owner_id == player_id && b.kind == BuildingKind::City)
            .map(|b| (*b, self.building_reserved_level(*b)))
            .max_by_key(|(b, level)| (*level, std::cmp::Reverse(b.id)))
    }

    /// The capital's next step toward the next era. `None` while it is building or upgrading,
    /// already at that era's level, or past Future.
    pub fn council_step(&self, player_id: u16) -> Option<CouncilStep> {
        let next = Era::from_index(self.eras.player(player_id).map_or(0, |cards| cards.points))?;
        let (capital, level) = self.council_capital(player_id)?;
        if capital.under_construction || level > capital.active_level() || level >= next.level()
        {
            return None;
        }
        let target_level = level + 1;
        let (cost, _, _) = self.structure_upgrade_to_quote(capital.id, target_level)?;
        Some(CouncilStep {
            building_id: capital.id,
            kind: BuildingKind::City,
            target_level,
            cost,
        })
    }

    /// Whether the capital still climbs for `player_id`'s Council: Cities is learned and an
    /// era is left. Only then is the rest held to its budget.
    fn council_capital_climbs(&self, player_id: u16) -> bool {
        self.eras.council_rank(player_id, Skill::Cities) > 0
            && self
                .eras
                .player(player_id)
                .is_some_and(|cards| usize::from(cards.points) < Era::ALL.len())
    }

    /// Highest level the Council may take `kind` to for `player_id` (0 = not at all).
    /// Cities: rank 1 only the capital step (0 here), 2 founds new ones, 3 raises the
    /// others up to the capital's level, so none pays the first-to-a-level price.
    pub(crate) fn council_level_cap(&self, player_id: u16, kind: BuildingKind) -> u8 {
        let rank = |skill| self.eras.council_rank(player_id, skill);
        if kind == BuildingKind::City {
            return match rank(Skill::Cities) {
                0 | 1 => 0,
                2 => 1,
                _ => self
                    .council_capital(player_id)
                    .map_or(1, |(_, level)| level.max(1)),
            };
        }
        Skill::ALL
            .into_iter()
            .filter_map(|skill| {
                let (of, caps) = skill.building()?;
                let rank = usize::from(rank(skill));
                (of == kind && rank > 0).then(|| caps[rank.min(caps.len()) - 1])
            })
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn council_foundation_level_cap(&self, player_id: u16, kind: BuildingKind) -> u8 {
        let cap = self.council_level_cap(player_id, kind);
        if kind == BuildingKind::City && cap > 0 {
            kind.max_level()
        } else {
            cap
        }
    }

    /// The planner's `intent` for `player_id`, or `None` when their modules do not cover it.
    /// Nukes, alliances and resource transfers never pass. Builds are paid only from gold
    /// above the capital reserve.
    pub(crate) fn council_intent(
        &self,
        player_id: u16,
        intent: GameplayIntent,
    ) -> Option<GameplayIntent> {
        use crate::game::CityArsenalKind;
        let cards = self.eras.player(player_id).filter(|cards| !cards.paused)?;
        let rank = |skill| cards.rank(skill);
        let allied =
            |other: u16| crate::execution::hero_effects::allied(&self.state, player_id, other);
        let allowed = match &intent {
            GameplayIntent::BuildStructure { .. }
            | GameplayIntent::UpgradeStructure { .. }
            | GameplayIntent::UpgradeStructureTo { .. } => {
                let (kind, level, cost) = self.council_build_quote(player_id, &intent)?;
                (matches!(&intent, GameplayIntent::BuildStructure { .. })
                    || level <= self.council_level_cap(player_id, kind))
                    && (!self.council_capital_climbs(player_id) || cost <= cards.budget)
                    && self
                        .state
                        .player(player_id)
                        .is_some_and(|player| player.gold >= cost)
            }
            GameplayIntent::Attack(attack) => {
                let target = attack.target_owner;
                let attacking_me = || {
                    self.attacks.iter().any(|a| {
                        a.owner_id == target && a.target_owner == player_id && !a.retreating
                    })
                };
                let tribe = target == 0
                    || self.state.player(target).is_some_and(|p| {
                        p.player_type == crate::player::PlayerType::Bot
                    });
                (target == 0 || !allied(target))
                    && (if tribe {
                        rank(Skill::HuntTribes) > 0
                    } else {
                        rank(Skill::Offensive) > 0
                    } || rank(Skill::Retaliation) > 0 && attacking_me())
            }
            GameplayIntent::LaunchFleet { .. } => rank(Skill::Landings) > 0,
            GameplayIntent::BuildingProduction { kind, .. }
            | GameplayIntent::BuildingProductionMax { kind, .. } => match kind {
                CityArsenalKind::Warship => rank(Skill::Warships) > 0,
                CityArsenalKind::AntiNuke => rank(Skill::AntiNukes) > 0,
                CityArsenalKind::Nuke => false,
            },
            GameplayIntent::BuildShip { kind, .. } => {
                *kind == crate::game::UnitType::Warship && rank(Skill::Warships) > 0
            }
            GameplayIntent::MoveWarships { .. } | GameplayIntent::PatrolWarships { .. } => {
                rank(Skill::Warships) >= 2
            }
            _ => false,
        };
        allowed.then_some(intent)
    }

    /// Charges the Council budget for a build or upgrade it decided for `player_id`.
    pub(crate) fn charge_council_budget(&mut self, player_id: u16, cost: f64) {
        if !self.council_capital_climbs(player_id) {
            return;
        }
        if let Some(cards) = self.eras.players.get_mut(&player_id) {
            cards.budget -= cost;
        }
    }

    /// `(kind, target level, cost)` of a planner build or upgrade for `player_id`.
    pub(crate) fn council_build_quote(
        &self,
        player_id: u16,
        intent: &GameplayIntent,
    ) -> Option<(BuildingKind, u8, f64)> {
        let owned = |id: u64| {
            self.buildings
                .iter()
                .find(|b| b.id == id && b.owner_id == player_id)
        };
        match *intent {
            GameplayIntent::BuildStructure { kind, target_tile } => {
                let player_gold = self.state.player(player_id)?.gold;
                let cards = self.eras.player(player_id)?;
                let budget = if self.council_capital_climbs(player_id) {
                    player_gold.min(cards.budget)
                } else {
                    player_gold
                };
                let (level, cost, _) = self.foundation_quote_at_with_budget(
                    player_id,
                    kind,
                    target_tile,
                    budget,
                    self.council_foundation_level_cap(player_id, kind),
                )?;
                Some((kind, level, cost))
            }
            GameplayIntent::UpgradeStructure { building_id } => {
                let b = owned(building_id)?;
                let target = self.building_reserved_level(*b).saturating_add(1);
                let (cost, _, _) = self.structure_upgrade_to_quote(building_id, target)?;
                Some((b.kind, target, cost))
            }
            GameplayIntent::UpgradeStructureTo {
                building_id,
                target_level,
            } => {
                let b = owned(building_id)?;
                let (cost, _, _) = self.structure_upgrade_to_quote(building_id, target_level)?;
                Some((b.kind, target_level, cost))
            }
            _ => None,
        }
    }

    /// Once per Council turn for each human: tops up the budget with the rest's share of the
    /// turn's income, and takes the capital step as soon as the gold is there.
    fn execute_council(&mut self) {
        let tick = self.state.tick;
        let mut orders = Vec::new();
        let mut budgets = Vec::new();
        for player in &self.state.players {
            if !player.alive
                || crate::intent::nation::profile::ai_tier(
                    player.player_type,
                    player.is_ai_controlled,
                )
                .is_some()
                || !council_turn(tick, player.id, false)
                || self.eras.council_rank(player.id, Skill::Cities) == 0
            {
                continue;
            }
            if self.council_capital_climbs(player.id) {
                let income = player.gold_per_tick.max(0.0);
                let ticks_per_second = 1000.0 / f64::from(self.state.config.tick_rate_ms.max(1.0));
                budgets.push((
                    player.id,
                    income * COUNCIL_INTERVAL_TICKS as f64 * (1.0 - CAPITAL_SHARE),
                    income * ticks_per_second * COUNCIL_BUDGET_SECONDS,
                ));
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
        for (pid, share, cap) in budgets {
            if let Some(cards) = self.eras.players.get_mut(&pid) {
                cards.budget = (cards.budget + share).min(cap);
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
    fn classical_offer_timer_keeps_the_safe_card() {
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

        engine.eras.players.entry(1).or_default();
        engine.open_era(1, Era::Classical, 2);
        let offer = engine
            .eras
            .player(1)
            .and_then(|cards| cards.offer)
            .expect("Classical offer opens");
        assert_eq!(offer.era, Era::Classical);

        engine.state.tick = offer.deadline_tick;
        engine.execute_eras();
        let cards = engine.eras.player(1).unwrap();
        assert!(cards.offer.is_none());
        assert_eq!(cards.slots[Era::Classical as usize], Some(Card::SpoilsOfWar));
    }
}
