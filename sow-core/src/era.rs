//! Eras are personal. A player enters Ancient with their first City, then each era as their
//! best City (the capital) reaches its level (City 2 is Classical, City 8 is Future).
//!
//! Two systems ride on eras:
//! - **Policies**: each era entered deals three policies with a timer (the safe centre one if
//!   it runs out). The kept one is a permanent bonus or a one-time payout (paid the first
//!   time only). A player can swap an era's policy for another of that era's three for gold.
//! - **Council skills**: each era entered gives two skill points for a talent tree of five
//!   branches. A skill lets the Council (the bot planner, on a staged 10-second turn) run one
//!   family of decisions for the player; its ranks raise how far. A point comes back for gold.
//!
//! With Cities learned, the Council splits the income: half for the capital's next era step,
//! half as a budget for everything else it builds. Neither side starves the other, and the
//! era (a policy and two skill points) never waits on a Farm.

use crate::engine::SowEngine;
use crate::game::{BuildingKind, GamePhase, NukeKind};
use crate::protocol::{GameplayIntent, StampedIntent};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Wall-clock seconds an offer stays open before the default center policy is kept.
pub const OFFER_SECONDS: u64 = 30;

/// Index of the safe card in every offer; it is also the one kept when the timer runs out.
pub const SAFE_SLOT: usize = 1;

/// Skill points each era entered gives.
pub const SKILL_POINTS_PER_ERA: u8 = 2;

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

/// IQ the bot planner plays at when it acts for a human's Council.
pub const COUNCIL_IQ: u32 = 110;

/// Share of income the capital keeps while it climbs; the rest of the Council builds with the
/// other share, saved up to [`COUNCIL_BUDGET_SECONDS`] of income.
const CAPITAL_SHARE: f64 = 0.5;
const COUNCIL_BUDGET_SECONDS: f64 = 120.0;

/// Swapping a policy or returning a skill point costs this many seconds of gold income per
/// era of the row (Ancient ×1 … Future ×8)…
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
            Era::Ancient => [TerraNullius, SquattersRights, GoodFences],
            Era::Classical => [CivilizingMission, SpoilsOfWar, BreadAndCircuses],
            Era::Medieval => [DivineRight, FeudalObligations, HoldTheLine],
            Era::Renaissance => [NavalBlockade, JointStock, PrintingPress],
            Era::Industrial => [VoluntaryConscription, InvisibleHand, CoalAndSteel],
            Era::Atomic => [PeacefulAtom, PeaceThroughStrength, PeaceDividend],
            Era::Modern => [ShockAndAwe, TooBigToFail, MilitaryIndustrialComplex],
            Era::Future => [MissionAccomplished, EndOfHistory, GunboatDiplomacy],
        }
    }

    /// Gold to swap this era's policy, or to return a point of a skill in this era's row.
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
    /// This many seconds of the player's current gold income.
    GoldSeconds(u32),
    /// Troops refilled to the player's maximum.
    RefillTroops,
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
            Card::FeudalObligations => Some(Payout::RefillTroops),
            Card::TooBigToFail => Some(Payout::GoldSeconds(300)),
            _ => None,
        }
    }

    /// Adds this card's permanent bonus. `launched_nuke` ends the Peace Dividend.
    fn add_to(self, bonus: &mut EraBonus, launched_nuke: bool) {
        match self {
            Card::TerraNullius => bonus.neutral_speed += 0.20,
            Card::SquattersRights => bonus.neutral_strength += 0.25,
            Card::GoodFences | Card::HoldTheLine => bonus.defense += 0.20,
            Card::CivilizingMission => bonus.tribe_attack += 0.20,
            Card::SpoilsOfWar => bonus.tribe_bounty += 1.0,
            Card::BreadAndCircuses => {
                bonus.gold += 0.15;
                bonus.troops -= 0.05;
            }
            Card::DivineRight => bonus.attack += 0.15,
            Card::NavalBlockade => bonus.warship_cost -= 0.30,
            Card::JointStock | Card::InvisibleHand => bonus.gold += 0.10,
            Card::PrintingPress => bonus.trade_upgrade_pct += 25,
            Card::ProudlyLandlocked => bonus.troops += 0.10,
            Card::VoluntaryConscription => bonus.max_troops += 0.15,
            Card::CoalAndSteel => bonus.military_upgrade_pct += 25,
            Card::PeacefulAtom => bonus.nuke_cost -= 0.25,
            Card::PeaceThroughStrength => bonus.sam_charges += 1,
            Card::PeaceDividend if !launched_nuke => bonus.gold += 0.15,
            Card::ShockAndAwe => bonus.attack += 0.20,
            Card::MilitaryIndustrialComplex => bonus.upgrade_pct += 20,
            Card::MissionAccomplished => bonus.mirv_cost -= 0.30,
            Card::EndOfHistory => bonus.attack += 0.25,
            Card::GunboatDiplomacy => bonus.transport_troops += 0.50,
            Card::PeaceDividend | Card::FeudalObligations | Card::TooBigToFail => {}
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

/// The five branches of the Council's skill tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Branch {
    Buildings,
    Defense,
    Army,
    Nuclear,
    Diplomacy,
}

impl Branch {
    pub const ALL: [Branch; 5] = [
        Branch::Buildings,
        Branch::Defense,
        Branch::Army,
        Branch::Nuclear,
        Branch::Diplomacy,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Branch::Buildings => "buildings",
            Branch::Defense => "defense",
            Branch::Army => "army",
            Branch::Nuclear => "nuclear",
            Branch::Diplomacy => "diplomacy",
        }
    }
}

/// One Council skill: a family of decisions the Council may take for the player.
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
    /// Atom and Hydrogen launches only at whoever launched at this player.
    Deterrence,
    /// Atom and Hydrogen launches at enemies.
    Bombing,
    Mirv,
    AnswerAlliances,
    ProposeAlliances,
    /// Answers allies' help calls and resource requests, sends them resources.
    HelpAllies,
}

/// Skills a player has learned, one rank count per [`Skill`].
pub type SkillRanks = [u8; Skill::ALL.len()];

impl Skill {
    pub const ALL: [Skill; 19] = {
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
            Deterrence,
            Bombing,
            Mirv,
            AnswerAlliances,
            ProposeAlliances,
            HelpAllies,
        ]
    };

    /// `(branch, row era, ranks)`.
    pub const fn spec(self) -> (Branch, Era, u8) {
        use Branch::*;
        use Era::*;
        match self {
            Skill::Cities => (Buildings, Ancient, 3),
            Skill::Farms => (Buildings, Ancient, 3),
            Skill::TradingPosts => (Buildings, Classical, 3),
            Skill::Ports => (Buildings, Renaissance, 2),
            Skill::Towers => (Defense, Ancient, 3),
            Skill::Retaliation => (Defense, Medieval, 1),
            Skill::Sam => (Defense, Atomic, 2),
            Skill::AntiNukes => (Defense, Atomic, 1),
            Skill::Camps => (Army, Ancient, 3),
            Skill::HuntTribes => (Army, Classical, 2),
            Skill::Warships => (Army, Renaissance, 2),
            Skill::Landings => (Army, Industrial, 1),
            Skill::Offensive => (Army, Modern, 1),
            Skill::Deterrence => (Nuclear, Atomic, 1),
            Skill::Bombing => (Nuclear, Modern, 1),
            Skill::Mirv => (Nuclear, Future, 1),
            Skill::AnswerAlliances => (Diplomacy, Classical, 1),
            Skill::ProposeAlliances => (Diplomacy, Medieval, 1),
            Skill::HelpAllies => (Diplomacy, Renaissance, 1),
        }
    }

    pub const fn branch(self) -> Branch {
        self.spec().0
    }

    pub const fn era(self) -> Era {
        self.spec().1
    }

    pub const fn max_rank(self) -> u8 {
        self.spec().2
    }

    pub fn from_key(key: &str) -> Option<Skill> {
        Self::ALL.into_iter().find(|skill| skill.key() == key)
    }

    /// Stable id for text keys (`hud.era_skill_<key>` and `…_body`).
    pub const fn key(self) -> &'static str {
        match self {
            Skill::Cities => "cities",
            Skill::Farms => "farms",
            Skill::TradingPosts => "trading_posts",
            Skill::Ports => "ports",
            Skill::Towers => "towers",
            Skill::Retaliation => "retaliation",
            Skill::Sam => "sam",
            Skill::AntiNukes => "anti_nukes",
            Skill::Camps => "camps",
            Skill::HuntTribes => "hunt_tribes",
            Skill::Warships => "warships",
            Skill::Landings => "landings",
            Skill::Offensive => "offensive",
            Skill::Deterrence => "deterrence",
            Skill::Bombing => "bombing",
            Skill::Mirv => "mirv",
            Skill::AnswerAlliances => "answer_alliances",
            Skill::ProposeAlliances => "propose_alliances",
            Skill::HelpAllies => "help_allies",
        }
    }

    /// The building this skill builds and upgrades, and the level cap each rank allows.
    /// Cities are separate: see [`SowEngine::council_level_cap`].
    pub const fn building(self) -> Option<(BuildingKind, &'static [u8])> {
        const SAM: u8 = BuildingKind::STRATEGIC_LEVEL;
        match self {
            Skill::Farms => Some((BuildingKind::Farm, &[1, 4, 8])),
            Skill::TradingPosts => Some((BuildingKind::TradingPost, &[1, 4, 8])),
            Skill::Camps => Some((BuildingKind::MilitaryCamp, &[1, 4, 8])),
            Skill::Ports => Some((BuildingKind::Port, &[1, 8])),
            Skill::Towers => Some((BuildingKind::Tower, &[1, 4, SAM - 1])),
            Skill::Sam => Some((BuildingKind::Tower, &[SAM, 8])),
            _ => None,
        }
    }
}

/// Fast 1-click Auto-Pilot module groups for real-time play (bitmask in `PlayerEraCards`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum CouncilModule {
    Economy,
    Defense,
    Expansion,
    Offensive,
    Diplomacy,
    Nuclear,
}

impl CouncilModule {
    pub const ALL: [CouncilModule; 6] = [
        CouncilModule::Economy,
        CouncilModule::Defense,
        CouncilModule::Expansion,
        CouncilModule::Offensive,
        CouncilModule::Diplomacy,
        CouncilModule::Nuclear,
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
            CouncilModule::Diplomacy => "diplomacy",
            CouncilModule::Nuclear => "nuclear",
        }
    }

    pub const fn skills(self) -> &'static [Skill] {
        use Skill::*;
        match self {
            CouncilModule::Economy => &[Cities, Farms, TradingPosts, Ports],
            CouncilModule::Defense => &[Towers, Retaliation, Sam, AntiNukes],
            CouncilModule::Expansion => &[Camps, HuntTribes, Warships, Landings],
            CouncilModule::Offensive => &[Offensive],
            CouncilModule::Diplomacy => &[AnswerAlliances, ProposeAlliances, HelpAllies],
            CouncilModule::Nuclear => &[Deterrence, Bombing, Mirv],
        }
    }
}

/// One player's policies, skills and the open offer waiting for their answer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerEraCards {
    /// The policy kept for each era entered.
    pub slots: [Option<Card>; 8],
    /// Policies whose one-time payout was already paid this match.
    pub paid: u32,
    /// Eras entered (1 = Ancient … 8 = Future).
    pub points: u8,
    /// Council skill ranks.
    pub ranks: SkillRanks,
    /// Cards dealt for the open offer.
    pub offered: Option<[Card; 3]>,
    /// The open offer's era and timer.
    pub offer: Option<EraOffer>,
    /// The player paused the Council; policy bonuses still apply.
    pub paused: bool,
    /// The player has launched a nuke (ends the Peace Dividend).
    pub launched_nuke: bool,
    /// Players who launched a nuke at this one (Deterrence targets).
    pub nuked_by: BTreeSet<u16>,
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

    pub fn rank(&self, skill: Skill) -> u8 {
        self.ranks[skill as usize]
    }

    pub fn skill_points(&self) -> u8 {
        self.points * SKILL_POINTS_PER_ERA
    }

    pub fn used_skill_points(&self) -> u8 {
        self.ranks.iter().sum()
    }

    /// Bitmask of enabled 1-click [`CouncilModule`]s derived from [`Self::ranks`].
    pub fn council_mask(&self) -> u8 {
        let mut mask = 0u8;
        for module in CouncilModule::ALL {
            if module.skills().iter().any(|skill| self.rank(*skill) > 0) {
                mask |= module.bit();
            }
        }
        mask
    }

    /// Enables every underlying skill of each module toggled in `mask` at its maximum rank.
    pub fn set_council_mask(&mut self, mask: u8) {
        self.ranks = [0; Skill::ALL.len()];
        for module in CouncilModule::ALL {
            if mask & module.bit() != 0 {
                for &skill in module.skills() {
                    self.ranks[skill as usize] = skill.max_rank();
                }
            }
        }
    }

    /// A skill below the first row of its branch needs a point in an earlier row of it.
    fn row_open(&self, skill: Skill) -> bool {
        let earlier = || {
            Skill::ALL
                .into_iter()
                .filter(|s| s.branch() == skill.branch() && s.era() < skill.era())
        };
        earlier().next().is_none() || earlier().any(|s| self.rank(s) > 0)
    }

    pub fn can_learn(&self, skill: Skill) -> bool {
        self.points > 0
            && skill.era() <= self.era()
            && self.rank(skill) < skill.max_rank()
            && self.used_skill_points() < self.skill_points()
            && self.row_open(skill)
    }

    /// A point comes back only if every learned skill of its branch keeps its row open.
    pub fn can_unlearn(&self, skill: Skill) -> bool {
        if self.rank(skill) == 0 {
            return false;
        }
        let mut after = self.clone();
        after.ranks[skill as usize] -= 1;
        Skill::ALL
            .into_iter()
            .filter(|s| s.branch() == skill.branch() && after.rank(*s) > 0)
            .all(|s| after.row_open(s))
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
    /// The era `player_id` has reached (Ancient until their first City 2).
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

    /// Whether the Council works for this player: they learned a skill and have not paused it.
    pub fn council_active(&self, player_id: u16) -> bool {
        self.player(player_id)
            .is_some_and(|cards| !cards.paused && cards.used_skill_points() > 0)
    }

    /// Whether the planner builds for this player (the capital step runs on its own).
    pub fn council_builds(&self, player_id: u16) -> bool {
        self.council_rank(player_id, Skill::Cities) >= 2
            || Skill::ALL.into_iter().any(|skill| {
                skill.building().is_some() && self.council_rank(player_id, skill) > 0
            })
    }

    /// Whether the planner attacks, sails, launches or deals with allies for this player.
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

    /// Moves `pid` into `era` (one more policy, two more skill points): bots take a dealt
    /// policy at once, humans get the three with a timer.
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

    /// Gold `player_id` pays to swap a policy of `era`, or return a skill point of its row.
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

    pub(crate) fn apply_learn_skill(&mut self, player_id: u16, skill: Skill) {
        if let Some(cards) = self.eras.players.get_mut(&player_id)
            && cards.can_learn(skill)
        {
            cards.ranks[skill as usize] += 1;
        }
    }

    /// Returns one point of `skill` for gold (its row's swap price).
    pub(crate) fn apply_unlearn_skill(&mut self, player_id: u16, skill: Skill) {
        if self
            .eras
            .player(player_id)
            .is_some_and(|cards| cards.can_unlearn(skill))
            && self.pay_era_gold(player_id, self.era_swap_cost(player_id, skill.era()))
            && let Some(cards) = self.eras.players.get_mut(&player_id)
        {
            cards.ranks[skill as usize] -= 1;
        }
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
        let sanitized = mask & 0b0011_1111;
        let entries = self.eras.players.entry(player_id).or_default();
        let was_empty = entries.council_mask() == 0;
        entries.set_council_mask(sanitized);
        if sanitized != 0 && was_empty {
            entries.paused = false;
        }
    }

    pub(crate) fn apply_era_automation_paused(&mut self, player_id: u16, paused: bool) {
        self.eras.players.entry(player_id).or_default().paused = paused;
    }

    /// `attacker` launched at `target_tile`: ends their Peace Dividend and marks them as a
    /// Deterrence target for the victim.
    pub(crate) fn note_era_nuke(&mut self, attacker: u16, target_tile: u32) {
        let width = self.state.map.width.max(1);
        let victim = self
            .state
            .map
            .owner_id(target_tile % width, target_tile / width);
        if victim != 0 && victim != attacker {
            self.eras
                .players
                .entry(victim)
                .or_default()
                .nuked_by
                .insert(attacker);
        }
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

    /// The Council's version of the planner's `intent` for `player_id`, or `None` when their
    /// skills do not cover it. Builds are paid only from gold above the capital reserve.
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
                CityArsenalKind::Nuke => {
                    rank(Skill::Deterrence) + rank(Skill::Bombing) + rank(Skill::Mirv) > 0
                }
            },
            GameplayIntent::BuildShip { kind, .. } => {
                *kind == crate::game::UnitType::Warship && rank(Skill::Warships) > 0
            }
            GameplayIntent::MoveWarships { .. } | GameplayIntent::PatrolWarships { .. } => {
                rank(Skill::Warships) >= 2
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
                let deterrence =
                    rank(Skill::Deterrence) > 0 && cards.nuked_by.contains(&victim);
                let kind = match kind {
                    NukeKind::MIRV if rank(Skill::Mirv) > 0 => NukeKind::MIRV,
                    // Without MIRV the strongest allowed bomb stands in for one.
                    _ if rank(Skill::Bombing) > 0 || deterrence => {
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
            GameplayIntent::AcceptAlliance { .. } | GameplayIntent::RejectAlliance { .. } => {
                rank(Skill::AnswerAlliances) > 0
            }
            GameplayIntent::ProposeAlliance { .. } => rank(Skill::ProposeAlliances) > 0,
            GameplayIntent::AcceptHelpCall { .. }
            | GameplayIntent::IgnoreHelpCall { .. }
            | GameplayIntent::AcceptResourceRequest { .. }
            | GameplayIntent::RejectResourceRequest { .. } => rank(Skill::HelpAllies) > 0,
            GameplayIntent::SendResources { target_player, .. } => {
                rank(Skill::HelpAllies) > 0 && allied(*target_player)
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
