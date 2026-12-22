//! Eras are personal. A player enters Ancient with their first City, then each era as their
//! best City (the capital) reaches its level (City 2 is Classical, City 8 is Future).
//!
//! Two systems ride on eras:
//! - **Policies**: each era entered deals three policies with a timer (the safe centre one if
//!   it runs out). The kept one is a permanent bonus or a one-time effect (applied the first
//!   time only). Each era choice is final.
//! - **Council**: the bot planner plays for a human through economy, attack, cadence, defense,
//!   sea and nuke settings. Economy checks use the player's gold rhythm; military checks use a
//!   separate 5, 15 or 30 s rhythm. It never answers alliances or sends resources.
//!
//! The economy advances its leading City one level, builds its focus districts, catches other
//! Cities up to within one level, then repeats. Once City progression is capped, it builds and
//! upgrades the remaining districts before founding more Cities with the remaining gold.

use crate::engine::SowEngine;
use crate::game::{BuildingKind, GamePhase, NukeKind};
use crate::protocol::GameplayIntent;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Wall-clock seconds an offer stays open before the default center policy is kept.
pub const OFFER_SECONDS: u64 = 30;

/// Index of the safe card in every offer; it is also the one kept when the timer runs out.
pub const SAFE_SLOT: usize = 1;

/// Ticks between Council military checks: 15 s by default, 5 s and 30 s selectable.
const COUNCIL_MILITARY_TICKS: [u64; 4] = [150, 50, 300, 150];
/// Military rhythm selector bits 6–7: value 1 selects checks every 5 seconds.
const COUNCIL_MILITARY_5S: u16 = 1 << 6;
pub(crate) const COUNCIL_CITY_RESERVE_SHARE: f64 = 0.60;
const COUNCIL_DEFENSE_OFF: u16 = 1 << 8;
const COUNCIL_SEA_ON: u16 = 1 << 9;
const COUNCIL_NUKES_OFF: u16 = 1 << 10;
pub const COUNCIL_MASK_BITS: u16 = (1 << 11) - 1;

/// Whether `player_id`'s Council performs a military check this tick. Staged by id, half an
/// interval away from the gold turns, so players' turns spread over the interval.
pub fn council_attack_turn(tick: u64, player_id: u16, interval_ticks: u64) -> bool {
    let interval = interval_ticks.max(1);
    (tick + u64::from(player_id) + interval / 2) % interval == 0
}

/// Whether `player_id`'s Council spends gold this tick, every `gold_ticks` (their rhythm),
/// staged by id. Between gold turns the gold is the player's.
pub fn council_gold_turn(tick: u64, player_id: u16, gold_ticks: u64) -> bool {
    (tick + u64::from(player_id)) % gold_ticks.max(1) == 0
}

/// Ticks between two looks at every player's best City (1 s at the default tick).
const ERA_SCAN_TICKS: u64 = 10;

/// IQ the bot planner plays at when it acts for a human's Council: the top of the range, so
/// it runs the pro Ghost brain while the player's settings choose what it may do.
pub const COUNCIL_IQ: u32 = 180;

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

    /// The three policies of this era; the safe one sits at [`SAFE_SLOT`].
    pub const fn cards(self) -> [Card; 3] {
        use Card::*;
        match self {
            Era::Ancient => [GoodFences, TerraNullius, SquattersRights],
            Era::Classical => [CivilizingMission, SpoilsOfWar, BreadAndCircuses],
            Era::Medieval => [DivineRight, FeudalObligations, RoyalTreasury],
            Era::Renaissance => [TacticalWithdrawal, HoldTheLine, MaritimeEconomy],
            Era::Industrial => [MassMobilization, PerimeterDoctrine, CoalAndSteel],
            Era::Atomic => [PeacefulAtom, MechanizedAdvance, ImpenetrableTerrain],
            Era::Modern => [ShockAndAwe, MilitaryIndustrialComplex, MissionAccomplished],
            Era::Future => [EndOfHistory, Overpressure, TradeCorridors],
        }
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
    #[serde(alias = "NavalBlockade")]
    TacticalWithdrawal,
    #[serde(alias = "JointStock")]
    RoyalTreasury,
    #[serde(alias = "PrintingPress")]
    MaritimeEconomy,
    ProudlyLandlocked,
    #[serde(alias = "VoluntaryConscription")]
    MassMobilization,
    #[serde(alias = "InvisibleHand")]
    PerimeterDoctrine,
    CoalAndSteel,
    PeacefulAtom,
    #[serde(alias = "PeaceThroughStrength")]
    MechanizedAdvance,
    #[serde(alias = "PeaceDividend")]
    ImpenetrableTerrain,
    ShockAndAwe,
    #[serde(alias = "TooBigToFail")]
    Overpressure,
    MilitaryIndustrialComplex,
    MissionAccomplished,
    EndOfHistory,
    #[serde(alias = "GunboatDiplomacy")]
    TradeCorridors,
}

/// What a one-time card grants the moment it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payout {
    /// Troops and/or advance gold granted immediately. Troops are capped by capacity.
    ResourceBundle {
        troops: u32,
        gold_seconds: u16,
        flat_gold: u32,
    },
    /// Refill the player's troops to capacity immediately.
    RefillTroops,
    /// Double troop capacity and preserve the current reserve's fill percentage.
    DoubleTroopCapacity,
}

impl Payout {
    /// Gold granted immediately, using the same current income rate as the card payout.
    /// Gold advances are rounded to the cent displayed in the choice UI.
    pub fn gold_amount(self, gold_per_tick: f64, tick_rate_ms: f64) -> Option<f64> {
        match self {
            Self::ResourceBundle {
                gold_seconds,
                flat_gold,
                ..
            } if gold_seconds > 0 || flat_gold > 0 => Some(
                ((f64::from(flat_gold)
                    + gold_per_tick.max(0.0)
                        * (1000.0 / tick_rate_ms.max(1.0))
                        * f64::from(gold_seconds))
                    * 100.0)
                    .round()
                    / 100.0,
            ),
            Self::ResourceBundle { .. } | Self::RefillTroops | Self::DoubleTroopCapacity => None,
        }
    }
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
            TacticalWithdrawal,
            RoyalTreasury,
            MaritimeEconomy,
            ProudlyLandlocked,
            MassMobilization,
            PerimeterDoctrine,
            CoalAndSteel,
            PeacefulAtom,
            MechanizedAdvance,
            ImpenetrableTerrain,
            ShockAndAwe,
            Overpressure,
            MilitaryIndustrialComplex,
            MissionAccomplished,
            EndOfHistory,
            TradeCorridors,
        ]
    };

    const fn bit(self) -> u32 {
        1 << self as u8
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
            Card::TacticalWithdrawal => "tactical_withdrawal",
            Card::RoyalTreasury => "royal_treasury",
            Card::MaritimeEconomy => "maritime_economy",
            Card::ProudlyLandlocked => "proudly_landlocked",
            Card::MassMobilization => "mass_mobilization",
            Card::PerimeterDoctrine => "perimeter_doctrine",
            Card::CoalAndSteel => "coal_and_steel",
            Card::PeacefulAtom => "peaceful_atom",
            Card::MechanizedAdvance => "mechanized_advance",
            Card::ImpenetrableTerrain => "impenetrable_terrain",
            Card::ShockAndAwe => "shock_and_awe",
            Card::Overpressure => "overpressure",
            Card::MilitaryIndustrialComplex => "military_industrial_complex",
            Card::MissionAccomplished => "mission_accomplished",
            Card::EndOfHistory => "end_of_history",
            Card::TradeCorridors => "trade_corridors",
        }
    }

    /// One-time effect, or `None` for a permanent bonus.
    pub const fn payout(self) -> Option<Payout> {
        match self {
            Card::SpoilsOfWar => Some(Payout::RefillTroops),
            Card::MassMobilization => Some(Payout::DoubleTroopCapacity),
            Card::RoyalTreasury => Some(Payout::ResourceBundle {
                troops: 0,
                gold_seconds: 60,
                flat_gold: 0,
            }),
            _ => None,
        }
    }

    /// Adds this card's permanent bonus.
    fn add_to(self, bonus: &mut EraBonus) {
        match self {
            Card::TerraNullius => bonus.tribe_attack += 0.35,
            Card::SquattersRights => bonus.gold += 0.65,
            Card::GoodFences => bonus.tower_defense_multiplier *= 1.45,
            Card::HoldTheLine => bonus.city_tower_defense = true,
            Card::CivilizingMission => bonus.elimination_gold_multiplier *= 3.0,
            Card::BreadAndCircuses => {
                bonus.gold += 1.50;
                bonus.troops -= 0.50;
            }
            Card::DivineRight => bonus.encirclement_immunity = true,
            Card::FeudalObligations => {
                bonus.farm_troop_multiplier *= 2.0;
                bonus.military_camp_troop_multiplier *= 2.0;
            }
            Card::TacticalWithdrawal => bonus.retreat_penalty_multiplier *= 0.25,
            Card::MaritimeEconomy => {
                bonus.warship_cost -= 0.35;
                bonus.trade_upgrade_pct += 35;
            }
            Card::ProudlyLandlocked => bonus.troops += 0.10,
            Card::MassMobilization => bonus.max_troops *= 2.0,
            Card::PerimeterDoctrine => bonus.tower_range_multiplier *= 1.50,
            Card::CoalAndSteel => {
                bonus.military_upgrade_pct += 35;
                bonus.factory_upgrade_pct += 35;
            }
            Card::PeacefulAtom => bonus.nuke_cost -= 0.25,
            Card::MechanizedAdvance => bonus.max_tiles_per_tick_multiplier *= 1.35,
            Card::ImpenetrableTerrain => bonus.defense *= 1.50,
            Card::Overpressure => bonus.nuke_blast_range_multiplier = 1.20,
            Card::MilitaryIndustrialComplex => bonus.upgrade_pct += 20,
            Card::EndOfHistory => bonus.sam_range_multiplier *= 1.50,
            Card::MissionAccomplished => bonus.nuke_speed_multiplier = 1.50,
            Card::TradeCorridors => bonus.trade_cart_gold_multiplier = 1.35,
            Card::SpoilsOfWar | Card::RoyalTreasury | Card::ShockAndAwe => {}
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
    /// Per-source troop income multipliers from Farms and Military Camps.
    pub farm_troop_multiplier: f64,
    pub military_camp_troop_multiplier: f64,
    pub max_troops: f64,
    /// Attack and defense multipliers against other players.
    pub attack: f64,
    pub defense: f64,
    /// Multiplier on the tower-defense loss dealt to attackers.
    pub tower_defense_multiplier: f64,
    /// Cities contribute tower defense with the same range and strength as towers.
    pub city_tower_defense: bool,
    /// Prevents the automatic annexation of enclosed territory.
    pub encirclement_immunity: bool,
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
    /// Multiplier on this player's share of any faction-elimination gold bounty.
    #[serde(alias = "tribe_bounty")]
    pub elimination_gold_multiplier: f64,
    /// Multiplier on SAM interception range.
    pub sam_range_multiplier: f64,
    /// Multiplier on nuke path steps per tick.
    pub nuke_speed_multiplier: f64,
    /// Multiplier on the outer troop damage radius of a nuclear explosion.
    pub nuke_blast_range_multiplier: f64,
    /// Gold multiplier on cart deliveries received by this player.
    pub trade_cart_gold_multiplier: f64,
    /// Multiplier on the troop-scaled maximum tiles captured per tick.
    pub max_tiles_per_tick_multiplier: f64,
    /// Extra interceptions each SAM Tower holds.
    pub sam_charges: u8,
    /// Upgrade discount percent: Ports and Trading Posts, Camps and Towers, and every kind.
    pub trade_upgrade_pct: u8,
    pub military_upgrade_pct: u8,
    pub upgrade_pct: u8,
    /// Multiplier on the troop loss from retreating an attack against another player.
    pub retreat_penalty_multiplier: f64,
    /// Multiplier on the ground-defense radius of Towers and tower Cities.
    pub tower_range_multiplier: f64,
    /// Upgrade discount percent for Factories.
    pub factory_upgrade_pct: u8,
}

impl Default for EraBonus {
    fn default() -> Self {
        Self {
            gold: 1.0,
            troops: 1.0,
            farm_troop_multiplier: 1.0,
            military_camp_troop_multiplier: 1.0,
            max_troops: 1.0,
            attack: 1.0,
            defense: 1.0,
            tower_defense_multiplier: 1.0,
            city_tower_defense: false,
            encirclement_immunity: false,
            warship_cost: 1.0,
            nuke_cost: 1.0,
            mirv_cost: 1.0,
            transport_troops: 1.0,
            neutral_speed: 1.0,
            neutral_strength: 1.0,
            tribe_attack: 1.0,
            elimination_gold_multiplier: 1.0,
            sam_range_multiplier: 1.0,
            nuke_speed_multiplier: 1.0,
            nuke_blast_range_multiplier: 1.0,
            trade_cart_gold_multiplier: 1.0,
            max_tiles_per_tick_multiplier: 1.0,
            sam_charges: 0,
            trade_upgrade_pct: 0,
            military_upgrade_pct: 0,
            upgrade_pct: 0,
            retreat_penalty_multiplier: 1.0,
            tower_range_multiplier: 1.0,
            factory_upgrade_pct: 0,
        }
    }
}

impl EraBonus {
    pub fn from_cards(cards: impl Iterator<Item = Card>) -> Self {
        let mut bonus = Self::default();
        for card in cards {
            card.add_to(&mut bonus);
        }
        bonus
    }

    /// Tiles a nuke projectile advances on each simulation tick.
    pub fn nuke_steps_per_tick(&self) -> u8 {
        (2.0 * self.nuke_speed_multiplier)
            .round()
            .clamp(1.0, f64::from(u8::MAX)) as u8
    }

    /// Upgrade discount percent for `kind`.
    pub fn upgrade_discount_pct(&self, kind: BuildingKind) -> u32 {
        let by_kind = match kind {
            BuildingKind::Port | BuildingKind::TradingPost => self.trade_upgrade_pct,
            BuildingKind::MilitaryCamp | BuildingKind::Tower => self.military_upgrade_pct,
            BuildingKind::Factory => self.factory_upgrade_pct,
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
    pub const ALL: [Skill; 13] = {
        use Skill::*;
        [
            Cities,
            Farms,
            TradingPosts,
            Ports,
            Towers,
            Retaliation,
            Sam,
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
            Skill::Retaliation | Skill::Landings | Skill::Offensive => 1,
        }
    }

    /// The building this skill builds and upgrades, and the level cap each rank allows.
    /// City levels are handled by the Council's City priority.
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

/// The Council's economy selector (bits 0–1 of [`PlayerEraCards::mask`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CouncilEconomy {
    Off,
    /// Cities and all economy and troop districts.
    Balanced,
    /// Economy districts except Farms.
    Gold,
    /// Economy districts except Trading Posts.
    Troops,
}

impl CouncilEconomy {
    pub const ALL: [CouncilEconomy; 4] = [
        CouncilEconomy::Off,
        CouncilEconomy::Balanced,
        CouncilEconomy::Gold,
        CouncilEconomy::Troops,
    ];

    /// Whether this focus founds and upgrades `kind`. Ports follow the active economy focus;
    /// Council Sea settings control naval units, while Towers use the defense module.
    pub const fn builds(self, kind: BuildingKind) -> bool {
        match self {
            Self::Off => false,
            Self::Balanced => !matches!(kind, BuildingKind::Tower),
            Self::Gold => !matches!(kind, BuildingKind::Farm | BuildingKind::Tower),
            Self::Troops => !matches!(kind, BuildingKind::TradingPost | BuildingKind::Tower),
        }
    }

    /// A Ghost's build focus, chosen reproducibly from the match seed and id.
    pub fn for_ghost(seed: u64, player_id: u16) -> Self {
        use crate::rng::NextIntExt;
        let player_key = u64::from(player_id).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut rng = wyrand::WyRand::new(seed ^ player_key ^ 0x4748_4F53_545F_4543);
        Self::ALL[rng.next_int(1, 4) as usize]
    }

    /// Every economy option is available from the start.
    pub const fn unlock_era(self) -> Era {
        match self {
            Self::Off | Self::Balanced | Self::Gold | Self::Troops => Era::Ancient,
        }
    }
}

/// The Council's attack selector (bits 2–3 of [`PlayerEraCards::mask`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CouncilAttack {
    Off,
    /// Hunts tribes with a modest troop reserve and answers incoming attacks.
    Passive,
    /// Farms tribes harder and attacks weak neighbors; naval and nuke settings are separate.
    Balanced,
    /// The Ghost brain unfiltered: any non-ally; sea automation adds landings.
    Aggressive,
}

impl CouncilAttack {
    pub const ALL: [CouncilAttack; 4] = [
        CouncilAttack::Off,
        CouncilAttack::Passive,
        CouncilAttack::Balanced,
        CouncilAttack::Aggressive,
    ];

    /// A Ghost's combat posture, chosen reproducibly per match and never Off.
    pub fn for_ghost(seed: u64, player_id: u16) -> Self {
        use crate::rng::NextIntExt;
        let player_key = u64::from(player_id).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut rng = wyrand::WyRand::new(seed ^ player_key ^ 0x4748_4F53_545F_4154);
        Self::ALL[rng.next_int(1, 4) as usize]
    }

    /// Every attack option is available from the start.
    pub const fn unlock_era(self) -> Era {
        match self {
            Self::Off | Self::Passive | Self::Balanced | Self::Aggressive => Era::Ancient,
        }
    }
}

/// Era from which an active Council can launch nukes.
pub const COUNCIL_NUKE_ERA: Era = Era::Atomic;

/// Ticks between two Council gold turns by the rhythm bits (4–5 of [`PlayerEraCards::mask`]).
/// Values 0–2 retain their original meanings for saved settings; value 3 adds the 5 s rhythm.
const COUNCIL_GOLD_TICKS: [u64; 4] = [300, 150, 600, 50];

/// Council settings a new player starts with: Balanced economy, Passive attack, 30 s gold and
/// 15 s military rhythms, defense and nukes on, sea automation off.
pub const DEFAULT_COUNCIL_MASK: u16 =
    (CouncilEconomy::Balanced as u16) | ((CouncilAttack::Passive as u16) << 2);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PendingAirdrop {
    pub(crate) target_tile: u32,
    pub(crate) target_owner: u16,
    pub(crate) troops: f64,
    pub(crate) arrival_tick: u64,
}

/// One player's policies, Council settings and the open offer waiting for their answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerEraCards {
    /// The policy kept for each era entered.
    pub slots: [Option<Card>; 8],
    /// Policies whose one-time payout was already paid this match.
    pub paid: u32,
    /// Eras entered (1 = Ancient … 8 = Future).
    pub points: u8,
    /// Council settings: economy bits 0–1, attack bits 2–3, gold rhythm bits 4–5, military
    /// rhythm bits 6–7, and defense/sea/nuke switches in bits 8–10.
    pub mask: u16,
    /// Gold protected for the next City upgrade.
    pub council_city_reserve: f64,
    /// Whether the Council has allocated its initial City reserve.
    pub council_budget_initialized: bool,
    /// Tick and income rate of the last city-reserve accrual.
    pub council_budget_tick: u64,
    pub council_budget_rate: f64,
    /// Cards dealt for the open offer.
    pub offered: Option<[Card; 3]>,
    /// The open offer's era and timer.
    pub offer: Option<EraOffer>,
    /// Legacy Council pause bit retained for serialized-match compatibility.
    /// It no longer affects automation.
    pub paused: bool,
    /// Legacy nuke launch marker retained for serialized checkpoints.
    pub launched_nuke: bool,
    /// Retains the old gold field in serialized checkpoints.
    pub budget: f64,
    pub(crate) pending_airdrop: Option<PendingAirdrop>,
    pub(crate) airdrop_used: bool,
}

impl Default for PlayerEraCards {
    fn default() -> Self {
        Self {
            slots: [None; 8],
            paid: 0,
            points: 0,
            mask: DEFAULT_COUNCIL_MASK,
            council_city_reserve: 0.0,
            council_budget_initialized: false,
            council_budget_tick: 0,
            council_budget_rate: 0.0,
            offered: None,
            offer: None,
            paused: false,
            launched_nuke: false,
            budget: 0.0,
            pending_airdrop: None,
            airdrop_used: false,
        }
    }
}

impl PlayerEraCards {
    /// Tutorial practice starts with attack off, defense on and military checks every 5 s.
    pub(crate) fn for_campaign_practice() -> Self {
        Self {
            mask: (DEFAULT_COUNCIL_MASK & 0b11_0000) | COUNCIL_MILITARY_5S | COUNCIL_NUKES_OFF,
            ..Self::default()
        }
    }

    /// Open-world FFA practice enables balanced economy and sea landings/warships, keeps attack passive
    /// (the automator only defends; the lessons teach every attack) and keeps nukes manual.
    pub(crate) fn for_deploy_ffa_practice() -> Self {
        Self {
            mask: (CouncilEconomy::Off as u16)
                | ((CouncilAttack::Off as u16) << 2)
                | COUNCIL_NUKES_OFF,
            ..Self::default()
        }
    }

    pub fn can_launch_airdrop(&self) -> bool {
        self.slots[Era::Modern as usize] == Some(Card::ShockAndAwe)
            && !self.airdrop_used
            && self.pending_airdrop.is_none()
    }

    /// Kept policies, by era.
    pub fn held(&self) -> impl Iterator<Item = Card> + '_ {
        self.slots.iter().flatten().copied()
    }

    /// The era this player is in (Ancient before any era has opened too).
    pub fn era(&self) -> Era {
        Era::from_index(self.points.saturating_sub(1)).unwrap_or(Era::Ancient)
    }

    pub fn council_economy(&self) -> CouncilEconomy {
        CouncilEconomy::ALL[usize::from(self.mask & 3)]
    }

    pub fn council_attack(&self) -> CouncilAttack {
        CouncilAttack::ALL[usize::from((self.mask >> 2) & 3)]
    }

    /// Ticks between two Council gold turns.
    pub fn council_gold_ticks(&self) -> u64 {
        COUNCIL_GOLD_TICKS
            .get(usize::from((self.mask >> 4) & 3))
            .copied()
            .unwrap_or(COUNCIL_GOLD_TICKS[0])
    }

    /// Ticks between two Council military checks; 15 s is the default.
    pub fn council_military_ticks(&self) -> u64 {
        COUNCIL_MILITARY_TICKS[usize::from((self.mask >> 6) & 3)]
    }

    pub fn council_defense_enabled(&self) -> bool {
        self.mask & COUNCIL_DEFENSE_OFF == 0
    }

    pub fn council_sea_enabled(&self) -> bool {
        self.mask & COUNCIL_SEA_ON != 0
    }

    pub fn council_nukes_enabled(&self) -> bool {
        self.mask & COUNCIL_NUKES_OFF == 0
    }

    /// `skill`'s rank under the current Council modules, otherwise 0.
    pub fn rank(&self, skill: Skill) -> u8 {
        use CouncilAttack as A;
        use CouncilEconomy as E;
        let (economy, attack) = (self.council_economy(), self.council_attack());
        let on = match skill {
            Skill::Cities => economy != E::Off,
            Skill::HuntTribes => attack != A::Off,
            Skill::Retaliation => attack != A::Off || self.council_defense_enabled(),
            Skill::Towers | Skill::Sam => self.council_defense_enabled(),
            Skill::Warships => self.council_sea_enabled() && attack >= A::Balanced,
            Skill::Offensive => attack >= A::Balanced,
            Skill::Landings => self.council_sea_enabled() && attack == A::Aggressive,
            Skill::Ports => economy != E::Off,
            Skill::Farms | Skill::Factories | Skill::TradingPosts | Skill::Camps => skill
                .building()
                .is_some_and(|(kind, _)| economy.builds(kind)),
        };
        if on { skill.max_rank() } else { 0 }
    }

    /// The Council settings mask.
    pub fn council_mask(&self) -> u16 {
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

    /// `skill`'s rank for the Council, determined by its economy or attack setting.
    pub fn council_rank(&self, player_id: u16, skill: Skill) -> u8 {
        self.player(player_id).map_or(0, |cards| cards.rank(skill))
    }

    /// Whether any Council module is enabled for this player.
    pub fn council_active(&self, player_id: u16) -> bool {
        self.player(player_id).is_some_and(|cards| {
            cards.council_economy() != CouncilEconomy::Off
                || cards.council_attack() != CouncilAttack::Off
                || cards.council_defense_enabled()
                || cards.council_sea_enabled()
                || (cards.council_nukes_enabled() && cards.era() >= COUNCIL_NUKE_ERA)
        })
    }

    /// Whether the Council has Cities or districts it may build or upgrade.
    pub fn council_builds(&self, player_id: u16) -> bool {
        self.council_rank(player_id, Skill::Cities) > 0
            || Skill::ALL
                .into_iter()
                .any(|skill| skill.building().is_some() && self.council_rank(player_id, skill) > 0)
    }

    /// Whether the planner checks attacks, defense, naval operations or nuclear launches.
    pub fn council_acts(&self, player_id: u16) -> bool {
        self.player(player_id).is_some_and(|cards| {
            (cards.council_nukes_enabled() && cards.era() >= COUNCIL_NUKE_ERA)
                || Skill::ALL.into_iter().any(|skill| {
                    skill.building().is_none() && skill != Skill::Cities && cards.rank(skill) > 0
                })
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
    /// Eras run in regular matches and open-world FFA practice (`deploy_ffa`).
    pub fn eras_enabled(&self) -> bool {
        let deploy_ffa_eras = self.state.config.tutorial
            && self.state.config.campaign_council_enabled
            && !self.state.config.random_spawn
            && self.state.config.player_spawn.is_none();
        ((!self.state.config.tutorial && self.campaign_unlocks.is_none()) || deploy_ffa_eras)
            && !self.legacy_building_rules
    }

    /// Council automation runs in regular matches and campaigns that opt in. Campaign opt-in does
    /// not open era offers.
    pub fn council_enabled(&self) -> bool {
        self.eras_enabled()
            || (self.state.config.tutorial && self.state.config.campaign_council_enabled)
    }

    /// Opens each player's next era when their best City reaches it and closes expired offers.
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
        if tick % ERA_SCAN_TICKS != 0 {
            return;
        }
        let mut eligible = Vec::new();
        for player in &self.state.players {
            if !player.alive || !player.has_spawned || player.tile_count == 0 {
                continue;
            }
            let cards = self.eras.player(player.id);
            if cards.is_some_and(|cards| cards.offer.is_some()) {
                continue;
            }
            if let Some(next) = Era::from_index(cards.map_or(0, |cards| cards.points)) {
                eligible.push((player.id, next));
            }
        }
        if eligible.is_empty() {
            return;
        }
        for (pid, era) in eligible {
            let level = self.completed_city_level(pid);
            if level >= era.level() {
                self.open_era(pid, era, level);
            }
        }
    }

    /// Best City level `pid` has finished. A City must finish construction or its current
    /// upgrade before it opens the next era.
    fn completed_city_level(&self, pid: u16) -> u8 {
        self.buildings
            .iter()
            .filter(|b| {
                b.kind == BuildingKind::City && b.owner_id == pid && pid != 0 && !b.under_construction
            })
            .map(|b| b.active_level())
            .max()
            .unwrap_or_default()
    }

    /// Eras `pid` has earned with its finished City but whose offer is not open yet. A big
    /// upgrade earns several at once and they open one after another, so a tutorial that
    /// waits on this stays out of the way until the whole queue is chosen.
    pub fn pending_era_offers(&self, pid: u16) -> u8 {
        if !self.eras_enabled() {
            return 0;
        }
        let level = self.completed_city_level(pid);
        let opened = self.eras.player(pid).map_or(0, |cards| cards.points);
        (opened..Era::ALL.len() as u8)
            .filter_map(Era::from_index)
            .take_while(|era| era.level() <= level)
            .count() as u8
    }

    /// Moves `pid` into `era` (one more policy): bots take a dealt policy at once, humans get
    /// the three with a timer.
    fn open_era(&mut self, pid: u16, era: Era, level: u8) {
        let Some(player) = self.state.player(pid) else {
            return;
        };
        let tier =
            crate::intent::nation::profile::ai_tier(player.player_type, player.is_ai_controlled);
        let offered = era.cards();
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

    pub fn apply_choose_era_card(&mut self, player_id: u16, era: Era, slot: u8) {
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

    /// Retained as a no-op for older clients; era choices are final.
    pub(crate) fn apply_swap_era_policy(&mut self, _player_id: u16, _era: Era, _slot: u8) {}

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
        let tick_rate_ms = f64::from(self.state.config.tick_rate_ms.max(1.0));
        if first_time && let Some(player) = self.state.player_mut(player_id) {
            let gold = card
                .payout()
                .and_then(|payout| payout.gold_amount(player.gold_per_tick, tick_rate_ms))
                .unwrap_or(0.0);
            match card.payout() {
                Some(Payout::RefillTroops) => player.troops = player.max_troops.max(0.0),
                Some(Payout::DoubleTroopCapacity) => {
                    let previous_capacity = player.max_troops.max(0.0);
                    let fill = if previous_capacity > 0.0 {
                        (player.troops.max(0.0) / previous_capacity).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let cap = player.max_troops_cap.unwrap_or(f64::INFINITY).max(0.0);
                    player.max_troops = (previous_capacity * 2.0).min(cap);
                    player.troops = player.max_troops * fill;
                }
                Some(Payout::ResourceBundle { troops, .. }) => {
                    let troop_cap = player.max_troops;
                    player.credit_troops_capped(f64::from(troops), troop_cap);
                    player.credit_gold(gold);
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
                EraBonus::from_cards(cards.held())
            });
        let previous = self
            .state
            .player(player_id)
            .map_or_else(EraBonus::default, |player| player.era_bonus);
        if previous.city_tower_defense != bonus.city_tower_defense
            || previous.tower_defense_multiplier != bonus.tower_defense_multiplier
            || previous.tower_range_multiplier != bonus.tower_range_multiplier
        {
            self.defense_grid_dirty = true;
        }
        if previous.city_tower_defense != bonus.city_tower_defense
            || previous.sam_range_multiplier != bonus.sam_range_multiplier
        {
            self.bot_sam_tiles_cache = None;
        }
        if let Some(player) = self.state.player_mut(player_id) {
            player.era_bonus = bonus;
        }
    }

    /// Sets the Council settings mask. Bits above the defined fields reject the whole change;
    /// every module and cadence option is available from the start.
    pub(crate) fn apply_set_council_mask(&mut self, player_id: u16, mask: u16) {
        let cards = self.eras.players.entry(player_id).or_default();
        if mask & !COUNCIL_MASK_BITS != 0 {
            return;
        }
        if cards.mask & 3 != mask & 3 {
            cards.council_city_reserve = 0.0;
            cards.council_budget_initialized = false;
        }
        cards.mask = mask;
    }

    /// Record the first nuclear launch.
    pub(crate) fn note_era_nuke(&mut self, attacker: u16) {
        if let Some(cards) = self.eras.players.get_mut(&attacker)
            && !cards.launched_nuke
        {
            cards.launched_nuke = true;
            self.refresh_era_bonus(attacker);
        }
    }

    /// The Council's next first-claim step shown in the HUD. A paid level already in
    /// progress counts as handled until its building is ready to take the next step.
    pub fn council_step(&self, player_id: u16) -> Option<CouncilStep> {
        let (capital_index, _) = self
            .buildings
            .iter()
            .enumerate()
            .filter(|(_, b)| b.owner_id == player_id && b.kind == BuildingKind::City)
            .max_by_key(|(_, b)| (self.building_reserved_level(**b), std::cmp::Reverse(b.id)))?;
        let counts = self.city_level_counts(player_id);
        self.council_next_step(capital_index, &counts)
            .map(|(_, step, _)| step)
    }

    /// The step with first claim on the Council's gold, with its building's index: the
    /// silo while one is missing, else the capital's next level.
    pub(crate) fn council_next_step(
        &self,
        capital_index: usize,
        counts: &crate::building::cost::CityLevelCounts,
    ) -> Option<(usize, CouncilStep, bool)> {
        self.council_next_step_inner(capital_index, counts, None)
    }

    pub(crate) fn council_next_step_with_shared(
        &self,
        capital_index: usize,
        counts: &crate::building::cost::CityLevelCounts,
        owner_indices: &[usize],
        covering: &[u8],
    ) -> Option<(usize, CouncilStep, bool)> {
        self.council_next_step_inner(capital_index, counts, Some((owner_indices, covering)))
    }

    fn council_next_step_inner(
        &self,
        capital_index: usize,
        counts: &crate::building::cost::CityLevelCounts,
        shared_owner: Option<(&[usize], &[u8])>,
    ) -> Option<(usize, CouncilStep, bool)> {
        let capital = self.buildings[capital_index];
        if let Some(step) = self.council_silo_step(capital, counts, shared_owner) {
            return Some(step);
        }
        if capital.under_construction
            || capital.level == 0
            || capital.level >= BuildingKind::City.max_level()
        {
            return None;
        }
        let target_level = capital.level + 1;
        let (cost, discounted) = crate::building::cost::paid_structure_upgrade_cost(
            BuildingKind::City,
            target_level,
            counts,
            self.upgrade_discount_pct(capital),
        );
        Some((
            capital_index,
            CouncilStep {
                building_id: capital.id,
                kind: BuildingKind::City,
                target_level,
                cost,
            },
            discounted,
        ))
    }

    /// Once the capital reaches Strategic level, the owner's most advanced Military Camp
    /// whose City lets it get there climbs to Strategic level (the silo) before the
    /// capital's next level, so the player and an active Council can launch nukes.
    fn council_silo_step(
        &self,
        capital: crate::building::Building,
        counts: &crate::building::cost::CityLevelCounts,
        shared_owner: Option<(&[usize], &[u8])>,
    ) -> Option<(usize, CouncilStep, bool)> {
        let silo = BuildingKind::STRATEGIC_LEVEL;
        let owner = capital.owner_id;
        if capital.active_level() < silo || self.eras.council_rank(owner, Skill::Camps) == 0 {
            return None;
        }
        let mut best: Option<(u8, usize)> = None;
        if let Some((owner_indices, covering)) = shared_owner {
            for (local_i, &index) in owner_indices.iter().enumerate() {
                let b = &self.buildings[index];
                if b.owner_id != owner || b.kind != BuildingKind::MilitaryCamp {
                    continue;
                }
                let level = self.building_reserved_level(*b);
                if level >= silo {
                    return None;
                }
                if b.active_level() > 0 && best.is_none_or(|(top, _)| level > top) {
                    let cap = if self.legacy_building_rules {
                        b.kind.max_level()
                    } else {
                        covering.get(local_i).copied().map_or_else(
                            || self.building_upgrade_level_cap(*b),
                            |c| b.kind.max_level().min(c),
                        )
                    };
                    if cap >= silo {
                        best = Some((level, index));
                    }
                }
            }
        } else {
            for (index, b) in self.buildings.iter().enumerate() {
                if b.owner_id != owner || b.kind != BuildingKind::MilitaryCamp {
                    continue;
                }
                let level = self.building_reserved_level(*b);
                if level >= silo {
                    return None;
                }
                if b.active_level() > 0
                    && best.is_none_or(|(top, _)| level > top)
                    && self.building_upgrade_level_cap(*b) >= silo
                {
                    best = Some((level, index));
                }
            }
        }
        let (_, index) = best?;
        let camp = self.buildings[index];
        if camp.under_construction {
            return None;
        }
        let target_level = camp.level + 1;
        let (cost, discounted) = crate::building::cost::paid_structure_upgrade_cost(
            BuildingKind::MilitaryCamp,
            target_level,
            counts,
            self.upgrade_discount_pct(camp),
        );
        Some((
            index,
            CouncilStep {
                building_id: camp.id,
                kind: BuildingKind::MilitaryCamp,
                target_level,
                cost,
            },
            discounted,
        ))
    }

    /// The planner's `intent` for `player_id`, or `None` when their settings do not cover it.
    /// Alliances and resource transfers never pass; active Council attack postures may launch
    /// nukes from [`COUNCIL_NUKE_ERA`]. Construction runs separately in the Council gold turn.
    pub(crate) fn council_allows_intent(&self, player_id: u16, intent: &GameplayIntent) -> bool {
        use crate::game::CityArsenalKind;
        let Some(cards) = self.eras.player(player_id) else {
            return false;
        };
        let rank = |skill| cards.rank(skill);
        let allied =
            |other: u16| crate::execution::hero_effects::allied(&self.state, player_id, other);
        match intent {
            GameplayIntent::Attack(attack) => {
                let target = attack.target_owner;
                let attacking_me = || {
                    self.recent_nuke_attacker_for(player_id) == Some(target)
                        || self.attacks.iter().any(|a| {
                            a.owner_id == target && a.target_owner == player_id && !a.retreating
                        })
                };
                let tribe = target == 0
                    || self
                        .state
                        .player(target)
                        .is_some_and(|p| p.player_type == crate::player::PlayerType::Bot);
                // Balanced swallows only the weak: fewer troops by a margin and less land.
                let fair_game = || {
                    cards.council_attack() == CouncilAttack::Aggressive
                        || self
                            .state
                            .player(player_id)
                            .zip(self.state.player(target))
                            .is_some_and(|(me, them)| {
                                them.troops < me.troops * 0.75 && them.tile_count < me.tile_count
                            })
                };
                (target == 0 || !allied(target))
                    && (if tribe {
                        rank(Skill::HuntTribes) > 0
                    } else {
                        rank(Skill::Offensive) > 0 && fair_game()
                    } || rank(Skill::Retaliation) > 0 && attacking_me())
            }
            GameplayIntent::LaunchNuke { target_tile, .. } => {
                let owner = self
                    .state
                    .map
                    .owner_states()
                    .get(*target_tile as usize)
                    .map_or(0, |raw| raw & crate::map::GameMap::PLAYER_ID_MASK);
                cards.council_nukes_enabled()
                    && cards.era() >= COUNCIL_NUKE_ERA
                    && owner != 0
                    && owner != player_id
                    && !allied(owner)
            }
            GameplayIntent::LaunchFleet { .. } => rank(Skill::Landings) > 0,
            GameplayIntent::BuildingProduction { kind, .. }
            | GameplayIntent::BuildingProductionMax { kind, .. } => match kind {
                CityArsenalKind::Warship => rank(Skill::Warships) > 0,
                CityArsenalKind::AntiNuke => false,
                CityArsenalKind::Nuke => false,
            },
            GameplayIntent::BuildShip { kind, .. } => {
                *kind == crate::game::UnitType::Warship && rank(Skill::Warships) > 0
            }
            GameplayIntent::MoveWarships { .. } | GameplayIntent::PatrolWarships { .. } => {
                rank(Skill::Warships) >= 2
            }
            _ => false,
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
        assert_eq!(
            cards.slots[Era::Classical as usize],
            Some(Card::SpoilsOfWar)
        );
    }

    #[test]
    fn medieval_cards_grant_permanent_source_and_encirclement_bonuses() {
        let feudal = EraBonus::from_cards([Card::FeudalObligations].into_iter());
        assert_eq!(Card::FeudalObligations.payout(), None);
        assert_eq!(feudal.farm_troop_multiplier, 2.0);
        assert_eq!(feudal.military_camp_troop_multiplier, 2.0);

        let divine = EraBonus::from_cards([Card::DivineRight].into_iter());
        assert!(divine.encirclement_immunity);
        assert_eq!(divine.attack, 1.0);
    }
}
