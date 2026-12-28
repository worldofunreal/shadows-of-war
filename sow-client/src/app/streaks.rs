//! Client-only streak copy. Pools share a draw history across opponents and idle resets.
use super::state::StreakCategory;
use web_time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pool {
    Capture,
    Takeover,
    Empire,
    Farms,
    Ports,
    Upgrade,
    Industry,
    Megaproject,
    Landing,
    Invasion,
    Armada,
    Sink,
    Fleet,
    Admiral,
    Nuclear,
    Fallout,
    Legend,
    Double,
    Triple,
    Multi,
    Offense,
    Defense,
    Heavy,
}

impl Pool {
    fn lines(self) -> &'static [&'static str] {
        match self {
            Self::Capture => &[
                "CONQUEROR!",
                "NEW MANAGEMENT!",
                "DEEDS, PLEASE!",
                "WE KEPT THE KEYS!",
                "SOLD!",
                "RENT'S DUE!",
                "VACANCY FILLED!",
                "FURNISHED, TOO!",
                "CHANGED THE LOCKS!",
                "NO DEPOSIT!",
                "CLOSING DAY!",
            ],
            Self::Takeover => &[
                "DOMINATOR!",
                "HOSTILE TAKEOVER!",
                "LAND GRAB!",
                "PRIME REAL ESTATE!",
                "SIGN RIGHT HERE!",
                "ALL THIS WAS YOURS?",
                "WE'LL TAKE THE BLOCK!",
                "EVICTION NOTICE!",
                "WE OWN THE STREET!",
            ],
            Self::Empire => &[
                "EMPIRE BREAKER!",
                "EMPIRE FOR SALE!",
                "CROWN REPOSSESSED!",
                "WHAT BORDER?!",
                "REPRINT THE MAP!",
                "IMPERIAL AUCTION!",
                "THE DEED IS DONE!",
                "WHOLESALE CONQUEST!",
            ],
            Self::Farms => &[
                "CROP ROTATION!",
                "FRESHLY PICKED!",
                "GRAIN RAID!",
                "HOSTILE HARVEST!",
            ],
            Self::Ports => &[
                "PORT AUTHORITY!",
                "DOCKS AND ALL!",
                "CUSTOMS SEIZED!",
                "PIER PRESSURE!",
            ],
            Self::Upgrade => &[
                "INDUSTRIAL RUSH!",
                "NIGHT SHIFT!",
                "UP TO CODE!",
                "PERMITS APPROVED!",
                "SCAFFOLDS DOWN!",
                "NOW WITH STAIRS!",
                "WET CEMENT!",
                "ONE MORE FLOOR!",
                "HARD HAT AREA!",
                "MIND YOUR HEAD!",
            ],
            Self::Industry => &[
                "MASTER BUILDER!",
                "INDUSTRIAL TYCOON!",
                "AHEAD OF SCHEDULE!",
                "UNDER BUDGET?!",
                "DOUBLE SHIFT!",
                "MORE BRICKS!",
                "PAYDAY FOR THE GUILD!",
                "BRIBE THE INSPECTOR!",
                "SEND MORE MASONS!",
                "ZONING? WHAT ZONING?",
            ],
            Self::Megaproject => &[
                "MEGAPROJECT!",
                "SKYSCRAPER FEVER!",
                "CONCRETE EMPIRE!",
                "TAXES WELL SPENT!",
                "ARCHITECT GONE WILD!",
                "WHAT BUDGET?!",
                "VISIBLE FROM ORBIT!",
                "PARDON THE DUST!",
                "WE RAN OUT OF SKY!",
                "ANOTHER WONDER?!",
                "THE QUARRY'S EMPTY!",
                "WORTH EVERY COIN!",
            ],
            Self::Landing => &[
                "BEACHHEAD!",
                "WE BROUGHT FRIENDS!",
                "SHORE LEAVE!",
                "NO PASSPORTS!",
                "SPECIAL DELIVERY!",
                "FEET DRY!",
                "WET BOOTS!",
                "UNINVITED GUESTS!",
                "CARRY-ON ONLY!",
                "KNOCK KNOCK!",
                "WHO PACKED THE HORSE?",
            ],
            Self::Invasion => &[
                "INVASION FORCE!",
                "AMPHIBIOUS DOMINANCE!",
                "BEACH PARTY!",
                "CLEAR THE RAMPS!",
                "HIGH TIDE!",
                "ROOM ON THE BEACH?",
                "MORE ON THE WAY!",
                "SURF'S UP!",
                "OPEN A NEW FRONT!",
                "THERE GOES THE BEACH!",
            ],
            Self::Armada => &[
                "AMPHIBIOUS OVERLORD!",
                "COASTLINE CONQUEROR!",
                "WATERWAY TYRANT!",
                "THE SEA IS YOURS!",
                "WHO NEEDS ROADS?!",
                "THE HORIZON MOVES!",
                "OUT OF DOCK SPACE!",
                "A FOREST OF MASTS!",
                "ALL HANDS ASHORE!",
                "THE BEACH IS FULL!",
            ],
            Self::Sink => &[
                "FLEET HUNTER!",
                "FREE REEF!",
                "MIND THE LEAK!",
                "UNSINKABLE, HUH?",
                "MAN OVERBOARD!",
                "LOST AT SEA!",
                "FISH FOOD!",
                "ABANDON SHIP!",
                "THERE GOES THE KEEL!",
                "DOWN SHE GOES!",
            ],
            Self::Fleet => &[
                "FLEET WRECKER!",
                "BOTTOMS UP!",
                "SUNK COSTS!",
                "WATERY GRAVE!",
                "ANCHORS DOWN!",
                "SALVAGE RIGHTS!",
                "CHECK THE BOTTOM!",
                "DEEP SIX!",
                "SEND A LIFEGUARD!",
            ],
            Self::Admiral => &[
                "ADMIRAL!",
                "GRAVEYARD OF SHIPS!",
                "THE SEA COLLECTS!",
                "FLEET? WHAT FLEET?",
                "SHIPWRECK COAST!",
                "A REEF WITH CANNONS!",
                "NEW DIVING SPOT!",
            ],
            Self::Nuclear => &[
                "NUCLEAR STRIKE!",
                "DIPLOMACY FAILED!",
                "SECOND SUN!",
                "DUCK AND COVER!",
                "CHECK THE WIND!",
                "HOT ZONE!",
                "FALLOUT FORECAST!",
                "BRING SUNSCREEN!",
            ],
            Self::Fallout => &[
                "ARMAGEDDON!",
                "DAYLIGHT AT MIDNIGHT!",
                "THE SKY IS ON FIRE!",
                "THE COUNTER MELTED!",
                "TO THE BUNKERS!",
                "SAND TO GLASS!",
                "LONG WINTER!",
                "SUNRISE AGAIN?!",
            ],
            Self::Legend => &[
                "NO HEIRS LEFT!",
                "ANOTHER EMPTY THRONE!",
                "NEXT IN LINE!",
                "CARVE IT IN STONE!",
                "WHO'S KEEPING SCORE?",
                "THE REST IS HISTORY!",
                "ANOTHER FLAG FALLS!",
                "CALL THE SCRIBES!",
                "CROWN COLLECTOR!",
            ],
            Self::Double => &[
                "DOUBLE KILL!",
                "TWO FOR ONE!",
                "A PAIR OF CROWNS!",
                "BOTH OF YOU?!",
                "SECOND HELPING!",
            ],
            Self::Triple => &["TRIPLE KILL!", "THREE DOWN!", "HAT TRICK!", "TRIPLE CROWN!"],
            Self::Multi => &[
                "ROYAL ROUT!",
                "LINE THEM UP!",
                "THRONES TO SPARE!",
                "NO TIME TO MOURN!",
                "WHO'S NEXT?!",
            ],
            Self::Offense => &[
                "BARRAGE!",
                "STAMPEDE!",
                "SEND IT!",
                "PRESS ON!",
                "BREAK THROUGH!",
            ],
            Self::Defense => &[
                "HOLD THE LINE!",
                "NOT ONE STEP BACK!",
                "DIG IN!",
                "SHIELDS UP!",
                "STAND FAST!",
                "LOCK SHIELDS!",
            ],
            Self::Heavy => &[
                "BRACE FOR IMPACT!",
                "LAST STAND!",
                "NO WAY THROUGH!",
                "HOLD THE GATE!",
                "TO THE LAST!",
                "CLOSE RANKS!",
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Bag {
    unused: u16,
    last: u16,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Rotation {
    bags: [Bag; Pool::Heavy as usize + 1],
    pub seed: u64,
}

impl Rotation {
    // Draw without replacement. Leave the previous draw eligible later in the next bag.
    pub fn draw(&mut self, pool: Pool) -> &'static str {
        let lines = pool.lines();
        let bag = &mut self.bags[pool as usize];
        if bag.unused == 0 {
            bag.unused = ((1u32 << lines.len()) - 1) as u16;
        }
        let mut choices = bag.unused & !bag.last;
        // Local to presentation. Never advance simulation RNG for a label.
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let skip = ((self.seed >> 32) * u64::from(choices.count_ones())) >> 32;
        // The first double and triple keep their recognizable cues.
        let skip = if bag.last == 0 && matches!(pool, Pool::Double | Pool::Triple) {
            0
        } else {
            skip
        };
        for _ in 0..skip {
            choices &= choices - 1;
        }
        let index = choices.trailing_zeros();
        bag.last = 1 << index;
        bag.unused &= !bag.last;
        lines[index as usize]
    }
}

struct Ladder {
    idle_secs: u64,
    milestones: &'static [(u32, Pool)],
    repeat: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Milestone {
    pub pool: Pool,
    pub step: u8,
    pub count: u32,
}

impl StreakCategory {
    fn ladder(self) -> Option<Ladder> {
        use Pool::*;
        Some(match self {
            Self::BuildingCapture => Ladder {
                idle_secs: 30,
                milestones: &[
                    (3, Capture),
                    (6, Takeover),
                    (10, Empire),
                    (15, Empire),
                    (25, Empire),
                ],
                repeat: Some(15),
            },
            Self::BuildingUpgrade => Ladder {
                idle_secs: 20,
                milestones: &[
                    (5, Upgrade),
                    (15, Industry),
                    (30, Megaproject),
                    (60, Megaproject),
                    (100, Megaproject),
                ],
                repeat: Some(100),
            },
            Self::TransportLanding => Ladder {
                idle_secs: 30,
                milestones: &[
                    (2, Landing),
                    (3, Invasion),
                    (5, Invasion),
                    (8, Armada),
                    (12, Armada),
                ],
                repeat: Some(6),
            },
            Self::NavalSink => Ladder {
                idle_secs: 25,
                milestones: &[
                    (2, Sink),
                    (4, Fleet),
                    (7, Fleet),
                    (12, Admiral),
                    (20, Admiral),
                ],
                repeat: Some(10),
            },
            Self::NuclearDetonation => Ladder {
                idle_secs: 30,
                milestones: &[(2, Nuclear), (3, Nuclear), (5, Fallout), (8, Fallout)],
                repeat: None,
            },
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Activity {
    count: u32,
    last_at: Option<Instant>,
    uniform_kind: Option<sow_core::game::BuildingKind>,
}

impl Activity {
    pub fn add(
        &mut self,
        category: StreakCategory,
        amount: u32,
        kind: Option<sow_core::game::BuildingKind>,
        now: Instant,
    ) -> Option<Milestone> {
        let ladder = category.ladder()?;
        if self.last_at.is_some_and(|last| {
            now.saturating_duration_since(last) >= Duration::from_secs(ladder.idle_secs)
        }) {
            self.count = 0;
        }
        self.last_at = Some(now);
        if self.count == 0 {
            self.uniform_kind = kind;
        } else if self.uniform_kind != kind {
            self.uniform_kind = None;
        }
        let before = self.count;
        self.count = before.saturating_add(amount);
        // A sweep can skip several thresholds. Only the highest earns a banner.
        let (index, &(threshold, pool)) = ladder
            .milestones
            .iter()
            .enumerate()
            .rev()
            .find(|(_, (n, _))| self.count >= *n)?;
        let extra = ladder
            .repeat
            .filter(|_| index + 1 == ladder.milestones.len())
            .map_or(0, |every| (self.count - threshold) / every);
        let reached = threshold + extra * ladder.repeat.unwrap_or(0);
        use sow_core::game::BuildingKind;
        let pool = match (pool, self.uniform_kind) {
            (Pool::Capture, Some(BuildingKind::Farm)) => Pool::Farms,
            (Pool::Capture, Some(BuildingKind::Port)) => Pool::Ports,
            _ => pool,
        };
        (before < reached).then_some(Milestone {
            pool,
            step: (index as u32 + 1 + extra).min(6) as u8,
            count: self.count,
        })
    }
}
