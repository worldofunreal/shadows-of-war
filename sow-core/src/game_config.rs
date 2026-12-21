use serde::{Deserialize, Serialize};

pub use sow_data::missions::{COOP_GAME_MODE, canonical_game_mode, is_coop_game_mode};

fn default_seed() -> u64 {
    42
}

fn default_game_mode() -> String {
    "FFA".to_string()
}

fn default_team_count() -> u8 {
    2
}

fn default_max_tiles_per_tick_reference_troops() -> f64 {
    1000.0
}

fn default_max_tiles_per_tick_at_reference() -> f64 {
    4.0
}

fn default_troop_base_income() -> f64 {
    1_600.0
}

fn default_troop_upkeep_per_1000() -> f64 {
    0.0
}

fn default_trade_ship_gold_income() -> f64 {
    48.0 / 21.0
}
fn default_territory_gold_amount() -> f64 {
    1.0
}
fn default_territory_troop_amount() -> f64 {
    3.0
}

fn default_territory_troop_tiles() -> u32 {
    16
}

fn default_territory_gold_tiles() -> u32 {
    1_024
}

fn default_city_troop_income() -> f64 {
    40.0 / NORMAL_GAME_SPEED
}

fn default_camp_capture_base_points() -> f64 {
    0.0
}

fn default_military_camp_troop_income() -> f64 {
    60.0 / NORMAL_GAME_SPEED
}

fn default_farm_troop_income() -> f64 {
    45.0 / NORMAL_GAME_SPEED
}

fn default_city_gold_income() -> f64 {
    0.45 / NORMAL_GAME_SPEED
}

/// Balanced Port: below the MilitaryCamp's troop rate at every level.
fn default_port_troop_income() -> f64 {
    30.0 / NORMAL_GAME_SPEED
}

fn default_district_max_troops() -> f64 {
    250.0
}

fn default_hero_structure_troop_income() -> f64 {
    600.0
}

fn default_military_camp_gold_income() -> f64 {
    0.0
}

fn default_city_base_radius() -> u32 {
    4
}

fn default_city_radius_per_level() -> u32 {
    1
}

fn default_port_gold_income() -> f64 {
    0.95 / NORMAL_GAME_SPEED
}

fn default_trading_post_gold_income() -> f64 {
    1.25 / NORMAL_GAME_SPEED
}

fn default_factory_gold_income() -> f64 {
    1.25 / NORMAL_GAME_SPEED
}

/// Hero-specific gold earned per game second per weighted City level.
fn default_hero_city_gold_income() -> f64 {
    32.0 / 7.0
}

fn default_alliance_gold_income() -> f64 {
    1.0
}

fn default_alliance_troop_income() -> f64 {
    0.4
}

fn default_trade_troop_income() -> f64 {
    0.4
}

// Generated from sow-dist/config/game-speed.json so the WASM client and server
// share one normal speed and one ordered preset list.
include!(concat!(env!("OUT_DIR"), "/game_speed.rs"));

pub fn is_supported_game_speed(speed: f64) -> bool {
    speed.is_finite()
        && GAME_SPEED_PRESETS
            .iter()
            .any(|(_, preset)| (speed - preset).abs() < 1e-9)
}

fn default_elimination_troop_bounty() -> f64 {
    1_000.0
}

fn default_structure_upgrade_scale() -> f64 {
    0.75
}

fn default_cost_military_camp() -> f64 {
    85.0
}

fn default_cost_farm() -> f64 {
    70.0
}

fn default_cost_factory() -> f64 {
    75.0
}

fn default_cost_sam() -> f64 {
    350.0
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum BotDifficulty {
    #[default]
    Vanilla,
    Terminator,
}

/// A campaign role played by a real match opponent: when deployment ends, the opponent whose
/// home is nearest the human's takes this faction id and its campaign flags.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CampaignBoundFaction {
    pub faction_id: String,
    /// Only this kind of opponent takes the role: a Nation (hero) answers diplomacy, a Bot is a tribe.
    #[serde(default)]
    pub player_type: Option<crate::player::PlayerType>,
    #[serde(default)]
    pub relation: crate::protocol::CampaignRelation,
    /// Team a scripted assault draws its attackers from.
    #[serde(default)]
    pub team: Option<crate::protocol::Team>,
    #[serde(default)]
    pub can_attack_player: Option<bool>,
    #[serde(default)]
    pub can_request_alliance: Option<bool>,
    #[serde(default)]
    pub answers_requests: bool,
    #[serde(default)]
    pub gold_loot_override: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ScriptedSpawn {
    pub name: String,
    pub x: u32,
    pub y: u32,
    pub color: [f32; 3],
    pub team: Option<crate::protocol::Team>,
    pub leader: crate::player::Leader,
    #[serde(default)]
    pub troops: Option<f64>,
    /// Bot intelligence override (`Player.iq`). `None` = engine default. AI tiers unlock at 100 and
    /// 130; bots normally roll 130–180. Lets a scripted clan be deliberately dull or sharp.
    #[serde(default)]
    pub iq: Option<u32>,
    /// Optional portrait asset for campaign factions; absent uses the generic avatar.
    #[serde(default)]
    pub campaign_avatar: Option<String>,
    /// Per-faction repeat interval for campaign support.
    #[serde(default)]
    pub campaign_support_interval_seconds: Option<u32>,
    /// Fixed extra gold awarded when this scripted campaign faction is defeated.
    #[serde(default)]
    pub campaign_gold_loot_bonus: Option<u32>,
    /// Fixed final gold bounty for this scripted campaign faction; absent uses normal scaling.
    #[serde(default)]
    pub campaign_gold_loot_override: Option<u32>,
    /// Factions in this campaign bloc share a pact when one member forms an alliance.
    #[serde(default)]
    pub campaign_alliance_group: Option<String>,
    /// Campaign relationship to the human player; absent for ordinary spawns.
    #[serde(default)]
    pub campaign_relation: Option<crate::protocol::CampaignRelation>,
    /// Stable catalog identity for a Campaign Episode faction.
    #[serde(default)]
    pub campaign_faction_id: Option<String>,
    /// Whether campaign AI may send outgoing alliance offers. Missing keeps ordinary behavior.
    #[serde(default)]
    pub campaign_can_request_alliance: Option<bool>,
    /// Whether campaign AI may initiate attacks against the human. Missing follows relation.
    #[serde(default)]
    pub campaign_can_attack_player: Option<bool>,
    /// Eligible to join a campaign's configured final assault.
    #[serde(default)]
    pub campaign_assault_force: bool,
    /// Holds this faction's construction until the player decides its contact response.
    #[serde(default)]
    pub campaign_hold_structures_until_contact: bool,
    /// The campaign answers this faction's alliance and resource requests (a step command, after the delay the step sets); the bot never answers them itself.
    #[serde(default)]
    pub campaign_answers_requests: bool,
    /// Optional player kind override (`None` defaults to `PlayerType::Bot`, `Some(PlayerType::Nation)` spawns a Bot Hero).
    #[serde(default)]
    pub player_type: Option<crate::player::PlayerType>,
    /// Extra troops injected into the conquering front/army when this campaign faction is defeated.
    #[serde(default)]
    pub campaign_troop_loot_bonus: Option<u32>,
    /// Pre-built structures placed at this faction's spawn for immediate tactical synergies.
    #[serde(default)]
    pub prebuilt_buildings: Vec<(crate::game::BuildingKind, u8)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CampaignSupport {
    pub after_defeated: String,
    pub share_percent: u8,
}

fn default_true() -> bool {
    true
}

/// Bot posture as fractions of the bot's troop cap: attack once troops reach
/// `trigger`, keep `reserve` home against players and `expand` against neutral land.
/// `refuse_human_chance` is the percent chance to skip a human target.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AiPosture {
    pub trigger: f64,
    pub reserve: f64,
    pub expand: f64,
    pub refuse_human_chance: i32,
}

/// One weighted IQ band of the ghost/nation mix. `min..=max` within 60..=180.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct IqBand {
    pub weight: u32,
    pub min: u32,
    pub max: u32,
}

/// Autonomous personality emotes for Ghosts and Nations (never Tribes). Chances
/// are `1 in N` per personality check unless named `_pct` (percent). Cooldowns and
/// windows are ticks of 100 ms. Defaults are conservative to avoid spam.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct AiEmoteTuning {
    pub enabled: bool,
    /// Inclusive `[min, max]` ticks between personality checks per bot (~3–10 s).
    pub check_window: [u64; 2],
    /// Soft per-bot cooldown after a spontaneous or action emote (~30 s).
    pub soft_cooldown_ticks: u32,
    /// Hard limit: one personality emote per bot per window (~5 s).
    pub hard_window_ticks: u32,
    /// Celebrate when #1 in tiles (brag).
    pub brag_chance: u32,
    /// Greet a human ally (charm).
    pub charm_chance: u32,
    /// Greet a nearby human in the early game.
    pub greet_chance: u32,
    /// Friendly idle Greet when nothing else fired.
    pub idle_greet_chance: u32,
    /// Threat a human traitor (only the most hostile bot mocks).
    pub traitor_mock_chance: u32,
    /// Percent chance to Threat on an unprovoked attack.
    pub threat_attack_pct: u32,
    /// Percent chance to Threat when retaliating.
    pub threat_retaliation_pct: u32,
    /// Percent chance the winning bot celebrates victory.
    pub victory_celebrate_pct: u32,
    /// Early-game greeting window in playing ticks (~60 s).
    pub early_greet_ticks: u32,
    /// A human emote is answered only while this fresh (ticks, ~2 s).
    pub reciprocate_fresh_ticks: u32,
    /// Percent chance to mock (directed Threat) a rejected human alliance proposal.
    pub alliance_mock_pct: u32,
    /// Percent chance to cry Help when accepting a threatening human's alliance.
    pub alliance_fear_pct: u32,
    /// Percent chance to thank (directed Greet/Celebrate) a human donation or assist.
    pub aid_thanks_pct: u32,
    /// Percent chance to mock (directed Threat) a laughably small human donation.
    pub aid_mock_pct: u32,
}

impl Default for AiEmoteTuning {
    fn default() -> Self {
        Self {
            enabled: true,
            check_window: [30, 100],  // 3–10 s
            soft_cooldown_ticks: 150, // 15 s
            hard_window_ticks: 50,    // 5 s
            brag_chance: 40,
            charm_chance: 40,
            greet_chance: 40,
            idle_greet_chance: 60,
            traitor_mock_chance: 3,
            threat_attack_pct: 10,
            threat_retaliation_pct: 8,
            victory_celebrate_pct: 50,
            early_greet_ticks: 600,      // 60 s
            reciprocate_fresh_ticks: 20, // 2 s
            alliance_mock_pct: 15,
            alliance_fear_pct: 20,
            aid_thanks_pct: 20,
            aid_mock_pct: 10,
        }
    }
}

/// Bot timing and posture per tier. Think windows are inclusive `[min, max]`
/// ticks between decisions; each bot keeps one seeded interval in its window.
/// Ghosts and nations scale both by their own IQ (`intent::nation::profile`):
/// `ghost`/`nation` postures are the IQ 120 posture and the think windows are
/// the IQ 180 windows (IQ 60 waits twice as long). Outside ranked and the
/// campaign, each ghost and nation draws its IQ from `iq_mix`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct AiTuning {
    pub think_tribe: [u64; 2],
    pub think_nation: [u64; 2],
    pub think_nation_attacked: [u64; 2],
    pub think_ghost: [u64; 2],
    /// Also the ghost's delay before it strikes back.
    pub think_ghost_attacked: [u64; 2],
    pub ghost: AiPosture,
    pub nation: AiPosture,
    pub tribe_vanilla: AiPosture,
    pub tribe_terminator: AiPosture,
    pub iq_mix: [IqBand; 4],
    /// Autonomous personality emotes (Ghosts and Nations only).
    pub emote: AiEmoteTuning,
}

impl Default for AiTuning {
    fn default() -> Self {
        Self {
            think_tribe: [80, 120],        // 8–12 s
            think_nation: [30, 50],        // 3–5 s (OpenFront cadence)
            think_nation_attacked: [5, 6], // 0.5–0.6 s
            think_ghost: [30, 50],         // 3–5 s
            think_ghost_attacked: [5, 6],  // 0.5–0.6 s
            ghost: AiPosture {
                trigger: 0.40,
                reserve: 0.20,
                expand: 0.10,
                refuse_human_chance: 0,
            },
            nation: AiPosture {
                trigger: 0.40,
                reserve: 0.20,
                expand: 0.10,
                refuse_human_chance: 0,
            },
            tribe_vanilla: AiPosture {
                trigger: 0.75,
                reserve: 0.50,
                expand: 0.10,
                refuse_human_chance: 50,
            },
            tribe_terminator: AiPosture {
                trigger: 0.50,
                reserve: 0.35,
                expand: 0.15,
                refuse_human_chance: 50,
            },
            iq_mix: [
                IqBand {
                    weight: 25,
                    min: 60,
                    max: 99,
                },
                IqBand {
                    weight: 35,
                    min: 100,
                    max: 129,
                },
                IqBand {
                    weight: 25,
                    min: 130,
                    max: 159,
                },
                IqBand {
                    weight: 15,
                    min: 160,
                    max: 180,
                },
            ],
            emote: AiEmoteTuning::default(),
        }
    }
}

impl AiTuning {
    /// Longest allowed think window bound: 10 minutes of 100 ms ticks.
    const MAX_THINK_TICKS: u64 = 6_000;

    fn validate(&self) -> Result<(), String> {
        let windows = [
            ("think_tribe", self.think_tribe),
            ("think_nation", self.think_nation),
            ("think_nation_attacked", self.think_nation_attacked),
            ("think_ghost", self.think_ghost),
            ("think_ghost_attacked", self.think_ghost_attacked),
        ];
        for (name, [min, max]) in windows {
            if min < 1 || min > max || max > Self::MAX_THINK_TICKS {
                return Err(format!(
                    "ai.{name} must be [min, max] with 1 <= min <= max <= {}",
                    Self::MAX_THINK_TICKS
                ));
            }
        }
        let postures = [
            ("ghost", self.ghost),
            ("nation", self.nation),
            ("tribe_vanilla", self.tribe_vanilla),
            ("tribe_terminator", self.tribe_terminator),
        ];
        for (name, p) in postures {
            if ![p.trigger, p.reserve, p.expand]
                .iter()
                .all(|r| (0.0..=1.0).contains(r))
                || !(0..=100).contains(&p.refuse_human_chance)
            {
                return Err(format!(
                    "ai.{name}: trigger, reserve and expand must be 0..1 and refuse_human_chance 0..100"
                ));
            }
        }
        let bands_valid = self
            .iq_mix
            .iter()
            .all(|band| 60 <= band.min && band.min <= band.max && band.max <= 180);
        if !bands_valid || self.iq_mix.iter().all(|band| band.weight == 0) {
            return Err(
                "ai.iq_mix bands must have 60 <= min <= max <= 180 and at least one weight > 0"
                    .into(),
            );
        }
        let emote = &self.emote;
        let [emin, emax] = emote.check_window;
        if emin < 1 || emin > emax || emax > Self::MAX_THINK_TICKS {
            return Err(format!(
                "ai.emote.check_window must be [min, max] with 1 <= min <= max <= {}",
                Self::MAX_THINK_TICKS
            ));
        }
        if emote.soft_cooldown_ticks == 0 || emote.hard_window_ticks == 0 {
            return Err("ai.emote.soft_cooldown_ticks and hard_window_ticks must be > 0".into());
        }
        for (name, n) in [
            ("brag_chance", emote.brag_chance),
            ("charm_chance", emote.charm_chance),
            ("greet_chance", emote.greet_chance),
            ("idle_greet_chance", emote.idle_greet_chance),
            ("traitor_mock_chance", emote.traitor_mock_chance),
        ] {
            if n == 0 {
                return Err(format!("ai.emote.{name} must be > 0 (1 in N)"));
            }
        }
        for (name, pct) in [
            ("threat_attack_pct", emote.threat_attack_pct),
            ("threat_retaliation_pct", emote.threat_retaliation_pct),
            ("victory_celebrate_pct", emote.victory_celebrate_pct),
            ("alliance_mock_pct", emote.alliance_mock_pct),
            ("alliance_fear_pct", emote.alliance_fear_pct),
            ("aid_thanks_pct", emote.aid_thanks_pct),
            ("aid_mock_pct", emote.aid_mock_pct),
        ] {
            if pct > 100 {
                return Err(format!("ai.emote.{name} must be 0..=100"));
            }
        }
        Ok(())
    }
}

/// `GameConfig` keys the server config file may not set: each lobby, the
/// campaign or the ranked queue owns them.
const MATCH_OWNED_KEYS: &[&str] = &[
    "max_players",
    "bot_count",
    "nation_count",
    "bot_difficulty",
    "seed",
    "map_name",
    "map_roster_preset",
    "game_mode",
    "team_count",
    "map_width",
    "map_height",
    "random_spawn",
    "player_leader",
    "scripted_spawns",
    "campaign_bound_factions",
    "player_spawn",
    "player_team",
    "buildings_unlock_after_defeated",
    "campaign_support",
    "campaign_player_color",
    "campaign_player_starting_troops",
    "campaign_player_starting_gold",
    "campaign_streak_tier",
    "campaign_revive_boost",
    "campaign_council_enabled",
    "tutorial",
    "ranked_1v1",
    "ranked_ffa",
    "ranked_bot_iq",
    "public_ghost_iq_test",
];

/// Replace `base` values with `patch` values, recursing into objects. Every
/// patch key must already exist, so a typo is an error instead of a no-op.
fn merge_known(
    base: &mut serde_json::Value,
    patch: serde_json::Value,
    path: &str,
) -> Result<(), String> {
    match (base, patch) {
        (serde_json::Value::Object(base), serde_json::Value::Object(patch)) => {
            for (key, value) in patch {
                let key_path = format!("{path}{key}");
                let slot = base
                    .get_mut(&key)
                    .ok_or_else(|| format!("unknown key {key_path}"))?;
                merge_known(slot, value, &format!("{key_path}."))?;
            }
        }
        (base, patch) => *base = patch,
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GameConfig {
    // ==========================================
    // Lobby & Match Setup
    // ==========================================
    /// The maximum number of human players allowed in the lobby.
    pub max_players: u32,
    /// Number of minor tribes (simple bot entities) spawned across the map.
    pub bot_count: u32,
    /// Number of major AI nations (complex AI) spawned across the map.
    pub nation_count: u32,
    /// Determines how aggressively the AI bots expand and behave.
    pub bot_difficulty: BotDifficulty,
    /// Seed used for procedural random number generation.
    #[serde(default = "default_seed")]
    pub seed: u64,

    // ==========================================
    // Map Generation & Spawning
    // ==========================================
    /// The directory name of the map to load (e.g., "europe").
    pub map_name: String,
    /// Selected map-authored entity roster. None preserves legacy spawn behavior.
    #[serde(default)]
    pub map_roster_preset: Option<String>,
    /// Whether this is "FFA", "Teams", etc.
    #[serde(default = "default_game_mode")]
    pub game_mode: String,
    /// Number of teams in a "Teams" match, from 2 to `Team::MAX_TEAMS`.
    #[serde(default = "default_team_count")]
    pub team_count: u8,
    /// Physical width of the map grid in tiles.
    pub map_width: u32,
    /// Physical height of the map grid in tiles.
    pub map_height: u32,
    /// If true, players spawn randomly. If false, they spawn based on preset locations.
    pub random_spawn: bool,
    /// Percentage of the map's total land tiles needed to trigger an automatic win (e.g. 0.10 for 10%).
    pub map_control_win_percentage: f32,

    // ==========================================
    // Core Simulation Pacing
    // ==========================================
    /// Determines how fast the server ticks. 250ms = 4 ticks per second.
    /// Increasing this slows down everything mechanically, including attack animations.
    pub tick_rate_ms: f32,
    /// Effective match speed. Normal and preset values come from
    /// `sow-dist/config/game-speed.json`; site-specific server rules cannot
    /// override Normal. Custom lobbies may select one of the shared presets.
    pub global_speed_multiplier: f64,

    // ==========================================
    // Combat & Expansion Mechanics
    // ==========================================
    /// Number of troops consumed to conquer a single tile owned by another player.
    /// Lower values = faster, explosive conquest bursts.
    pub attack_cost_enemy: f64,
    /// Number of troops consumed to conquer a single unowned/neutral tile.
    /// Lower values = much faster early-game expansion.
    pub attack_cost_neutral: f64,
    /// Defense modifier for highland terrain tiles (multiplies attack cost).
    pub terrain_multiplier_highland: f64,
    /// Defense modifier for mountain terrain tiles (multiplies attack cost).
    pub terrain_multiplier_mountain: f64,

    /// Absolute ceiling on the troop-scaled per-tick tile cap (applied before momentum).
    /// The effective cap is `min(curve(troops), this value)`; see `max_tiles_cap_for_troops`.
    pub max_tiles_per_tick: f64,
    /// Troop count at which the scaled cap equals `max_tiles_per_tick_at_reference` (before ceiling).
    #[serde(default = "default_max_tiles_per_tick_reference_troops")]
    pub max_tiles_per_tick_reference_troops: f64,
    /// Tile cap at `max_tiles_per_tick_reference_troops`; scales as `(troops / reference)^0.60` above that anchor.
    #[serde(default = "default_max_tiles_per_tick_at_reference")]
    pub max_tiles_per_tick_at_reference: f64,
    /// Troops needed to reach 1x momentum. At 2x this value you get 2x speed, etc.
    /// Higher = slower expansion for large armies. (default 2000 = half speed vs old 1000)
    pub momentum_divisor: f64,

    // ==========================================
    // Economy & Income Rates
    // ==========================================
    /// Amount of troops given to players at spawn.
    pub starting_troops: f64,
    /// Amount of gold given to players at spawn.
    pub starting_gold: f64,
    /// Gold earned per game second before `per_tick()` scaling.
    pub gold_base_income: f64,
    /// Gold per game second per `territory_gold_tiles` owned, before `per_tick()` scaling.
    #[serde(default = "default_territory_gold_amount")]
    pub territory_gold_amount: f64,
    /// Tiles per territory gold interval (1024 → 1 gold/s per 1024 tiles).
    #[serde(default = "default_territory_gold_tiles")]
    pub territory_gold_tiles: u32,
    /// Troops regenerated per game second before `per_tick()` scaling.
    #[serde(default = "default_troop_base_income")]
    pub troop_base_income: f64,
    /// Base maximum troop capacity cap before territory size is accounted for.
    pub max_troops_base: f64,
    /// How much extra troop capacity is gained based on total territory owned.
    pub max_troops_scale: f64,
    /// Legacy setting retained when loading old configs; troop upkeep is no longer charged.
    #[serde(default = "default_troop_upkeep_per_1000")]
    pub troop_upkeep_per_1000: f64,
    /// Raw gold per game second produced by each Trade Ship.
    #[serde(default = "default_trade_ship_gold_income")]
    pub trade_ship_gold_income: f64,
    /// Troops per second per `territory_troop_tiles` owned (smooth fractional scaling).
    #[serde(default = "default_territory_troop_amount")]
    pub territory_troop_amount: f64,
    /// Tiles per territory troop interval (16 → 1 troop/s per 16 tiles).
    #[serde(default = "default_territory_troop_tiles")]
    pub territory_troop_tiles: u32,

    // ==========================================
    // Buildings (separate foundations plus explicit level upgrades)
    // ==========================================
    /// City level-1 capacity; subsequent marginal levels grow by 1.5x.
    pub city_max_troops: f64,
    /// Shared troop capacity from the first completed non-City building upgrade; each marginal level grows by 1.5x.
    #[serde(default = "default_district_max_troops")]
    pub district_max_troops: f64,
    /// Troop income per game second per weighted City level.
    #[serde(default = "default_city_troop_income")]
    pub city_troop_income: f64,
    /// Gold income per game second per weighted City level.
    #[serde(default = "default_city_gold_income")]
    pub city_gold_income: f64,
    /// Troop income per game second per weighted MilitaryCamp level.
    #[serde(default = "default_military_camp_troop_income")]
    pub military_camp_troop_income: f64,
    /// Troop income per game second per weighted Farm level.
    #[serde(default = "default_farm_troop_income")]
    pub farm_troop_income: f64,
    #[serde(default = "default_camp_capture_base_points")]
    pub camp_capture_base_points: f64,
    /// Gold income per game second added per weighted MilitaryCamp level (0 by default).
    #[serde(default = "default_military_camp_gold_income")]
    pub military_camp_gold_income: f64,
    /// Base district build radius around a level-1 City in tiles.
    #[serde(default = "default_city_base_radius")]
    pub city_base_radius: u32,
    /// Additional radius tiles unlocked per City upgrade above level 1.
    #[serde(default = "default_city_radius_per_level")]
    pub city_radius_per_level: u32,
    /// Defense range/radius of each Tower.
    pub tower_range: f64,
    /// Extra attack frontier priority per Tower within range.
    pub tower_priority: f64,
    /// Defensive troop loss multiplier per Tower within range.
    pub tower_strength: f64,
    /// Passive Trading Post gold per game second per weighted level; also scales cart cargo
    /// and Imperial Standards' extra rate.
    pub trading_post_gold_income: f64,
    /// Steady gold per game second per weighted Factory level.
    #[serde(default = "default_factory_gold_income")]
    pub factory_gold_income: f64,
    /// Gold income per game second added per weighted Port level.
    #[serde(default = "default_port_gold_income")]
    pub port_gold_income: f64,
    /// Troop income per game second per weighted Port level.
    #[serde(default = "default_port_troop_income")]
    pub port_troop_income: f64,
    // Hero-only bases: each one pays only the hero whose ability produces it, so the
    // economy of every other player is unchanged.
    /// Gold income per game second per weighted City level, paid to Ashoka only.
    #[serde(default = "default_hero_city_gold_income")]
    pub hero_city_gold_income: f64,
    /// Troop income per game second per TradingPost level, paid to Ramesses II only.
    #[serde(
        default = "default_hero_structure_troop_income",
        alias = "hero_factory_troop_income"
    )]
    pub hero_trading_post_troop_income: f64,
    /// Troop income per game second per Port level, paid to Artemisia I only.
    #[serde(default = "default_hero_structure_troop_income")]
    pub hero_port_troop_income: f64,
    /// Gold income per game second per active alliance, paid to Sālote Tupou III only.
    #[serde(default = "default_alliance_gold_income")]
    pub alliance_gold_income: f64,
    /// Troop income per game second per active alliance, paid to Nzinga only.
    #[serde(default = "default_alliance_troop_income")]
    pub alliance_troop_income: f64,
    /// Troop income per game second per Trade Ship, paid only to the hero whose ability pays for it.
    #[serde(default = "default_trade_troop_income")]
    pub trade_troop_income: f64,
    /// Troops a conqueror gets for eliminating a player, paid only to the hero whose ability pays for it.
    #[serde(default = "default_elimination_troop_bounty")]
    pub elimination_troop_bounty: f64,
    /// Gold cost to place a City.
    pub cost_city: f64,
    /// Gold cost to place a Tower.
    pub cost_tower: f64,
    /// Gold cost to place a TradingPost.
    pub cost_trading_post: f64,
    /// Gold cost to place a Factory.
    #[serde(default = "default_cost_factory")]
    pub cost_factory: f64,
    /// Gold cost to place a Port.
    pub cost_port: f64,
    /// Gold cost to place a MilitaryCamp.
    #[serde(default = "default_cost_military_camp")]
    pub cost_military_camp: f64,
    /// Gold cost to place a Farm.
    #[serde(default = "default_cost_farm")]
    pub cost_farm: f64,
    /// Gold cost to place a SAM battery.
    #[serde(default = "default_cost_sam")]
    pub cost_sam: f64,
    /// Legacy opening-price field retained for saved configs.
    #[serde(default)]
    pub first_economic_structure_cost: Option<f64>,
    /// Scale tower strength and SAM firing rate with building level.
    #[serde(default)]
    pub progressive_defense_upgrades: bool,
    /// Legacy upgrade-price field retained for saved configs.
    #[serde(default = "default_structure_upgrade_scale")]
    pub structure_upgrade_scale: f64,
    /// Base gold cost to launch an Atom Bomb.
    pub nuke_cost: f64,

    #[serde(default)]
    pub player_leader: crate::player::Leader,

    #[serde(default)]
    pub scripted_spawns: Vec<ScriptedSpawn>,
    /// Campaign roles bound to real opponents when deployment ends.
    #[serde(default)]
    pub campaign_bound_factions: Vec<CampaignBoundFaction>,
    #[serde(default)]
    pub player_spawn: Option<(u32, u32)>,
    #[serde(default)]
    pub player_team: Option<crate::protocol::Team>,
    #[serde(default = "default_true")]
    pub buildings_enabled: bool,
    /// Enables railway tracks, train routes, and land trade cart payouts.
    #[serde(default)]
    pub railways_enabled: bool,
    /// Inert legacy wire slot. Campaign building access is controlled by step unlocks.
    #[serde(default)]
    pub buildings_unlock_after_defeated: Option<String>,
    /// Deterministic campaign aid from contacted teammates after a story milestone.
    #[serde(default)]
    pub campaign_support: Option<CampaignSupport>,
    /// Campaign-only player territory color, separate from multiplayer team colors.
    #[serde(default)]
    pub campaign_player_color: Option<[f32; 3]>,
    /// Tutorial-only starting resources for the human player; AI opponents keep normal starts.
    #[serde(default)]
    pub campaign_player_starting_troops: Option<f64>,
    #[serde(default)]
    pub campaign_player_starting_gold: Option<f64>,

    /// **Tutorial firewall flag.** `true` only for scripted campaigns. It enables the closed-by-
    /// default campaign unlock policy in the engine and lets the client derive tutorial UI from
    /// the active match instead of a sticky session flag. Defaults to `false` for skirmishes and
    /// multiplayer; set only at the match initialization boundary.
    #[serde(default)]
    pub tutorial: bool,
    /// Enables the existing Council automation in a campaign that explicitly opts in.
    #[serde(default)]
    pub campaign_council_enabled: bool,
    /// Single-player Warlord Supercharger tier (`0..=3`), applied only when `tutorial` is true.
    #[serde(default)]
    pub campaign_streak_tier: u8,
    /// Single-player rescue boost (+50% starting troops/gold) after a near-miss retry.
    #[serde(default)]
    pub campaign_revive_boost: bool,
    /// Server-assigned ranked duel rules; ordinary matches retain their rules.
    #[serde(default)]
    pub ranked_1v1: bool,
    /// Server-assigned Ranked FFA rules (human + backfill contenders scored by placement).
    #[serde(default)]
    pub ranked_ffa: bool,
    /// Fixed IQ of the server-assigned ranked opponent, if the rival is a bot.
    #[serde(default)]
    pub ranked_bot_iq: Option<u32>,
    /// Server-assigned public onboarding experiment: `Some(true)` rolls public ghosts at IQ 60–100,
    /// `Some(false)` is the control arm, and `None` is outside the experiment.
    #[serde(default)]
    pub public_ghost_iq_test: Option<bool>,
    /// Bot timing and posture; the server config file may tune it.
    #[serde(default)]
    pub ai: AiTuning,
}

impl GameConfig {
    /// Most bots a match can hold: one per catalog character of that role,
    /// so bots never repeat. Applied wherever a lobby sets its counts.
    pub fn max_tribe_bots() -> u32 {
        crate::geo_entities::bots(crate::geo_entities::Role::Tribe).count() as u32
    }

    pub fn max_nation_bots() -> u32 {
        let count = crate::player::Leader::count();
        assert!(
            count <= crate::player::PREMIUM_COLORS.len(),
            "the Nation color palette needs one slot per spawnable Bot Hero"
        );
        count as u32
    }

    /// True for multi-contender FFA matches where outcomes are placements (`#X of Y`) rather than binary Victory/Defeat.
    #[inline]
    pub fn is_ffa_placement_mode(&self) -> bool {
        self.game_mode == "FFA" && !self.ranked_1v1 && !self.tutorial
    }

    pub fn clamp_bot_counts(&mut self) {
        self.bot_count = self.bot_count.min(Self::max_tribe_bots());
        self.nation_count = self.nation_count.min(Self::max_nation_bots());
    }

    /// Default rules with a partial JSON object (the server config file) merged
    /// on top. Unknown keys, lobby-owned keys and out-of-range bot tuning are
    /// errors, so a bad edit never silently becomes a default.
    pub fn with_overrides(json: &str) -> Result<Self, String> {
        let patch: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let keys = patch.as_object().ok_or("config must be a JSON object")?;
        if let Some(key) = keys
            .keys()
            .find(|key| MATCH_OWNED_KEYS.contains(&key.as_str()))
        {
            return Err(format!("{key} is set by each lobby, not the config file"));
        }
        let mut value = serde_json::to_value(Self::default()).map_err(|e| e.to_string())?;
        merge_known(&mut value, patch, "")?;
        let config: Self = serde_json::from_value(value).map_err(|e| e.to_string())?;
        config.ai.validate()?;
        if config
            .first_economic_structure_cost
            .is_some_and(|cost| !cost.is_finite() || cost < 0.0)
        {
            return Err("first_economic_structure_cost must be finite and nonnegative".into());
        }
        Ok(config)
    }

    /// Convert a per-second rate to a per-tick rate, applying the global speed multiplier.
    /// This is the **single source of truth** for time scaling. Every system uses this.
    #[inline]
    pub fn per_tick(&self, per_second: f64) -> f64 {
        per_second * (self.tick_rate_ms as f64 / 1000.0) * self.global_speed_multiplier
    }
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            // Lobby & Match Setup
            max_players: 128,
            // Explicit Custom/offline defaults. Matchmaking replaces these
            // with its lobby-specific capacity and AI population draw.
            bot_count: 420,
            nation_count: 0,
            bot_difficulty: BotDifficulty::Vanilla,
            seed: 42,

            // Map Generation & Spawning
            map_name: crate::maps::DEFAULT_MAP_KEY.to_string(),
            map_roster_preset: None,
            game_mode: "FFA".to_string(),
            team_count: 2,
            map_width: 1000,
            map_height: 800,
            random_spawn: false,
            map_control_win_percentage: 0.75,

            // Core Simulation Pacing
            tick_rate_ms: 100.0, // Server clock ticks every 100ms (10 ticks per second)
            global_speed_multiplier: NORMAL_GAME_SPEED,

            // Combat & Expansion Mechanics
            attack_cost_enemy: 2.0,
            attack_cost_neutral: 1.0,
            terrain_multiplier_highland: 1.5,
            terrain_multiplier_mountain: 2.5,

            max_tiles_per_tick: 32_768.0,
            max_tiles_per_tick_reference_troops: 25000.0,
            max_tiles_per_tick_at_reference: 384.0,
            momentum_divisor: 1250.0,

            // Economy & Income Rates
            starting_troops: 5000.0,
            starting_gold: 100.0,
            gold_base_income: 1.0 / NORMAL_GAME_SPEED,
            territory_gold_amount: default_territory_gold_amount(),
            territory_gold_tiles: default_territory_gold_tiles(),
            troop_base_income: default_troop_base_income(),
            max_troops_base: 5_000.0,
            max_troops_scale: 55.0,
            troop_upkeep_per_1000: default_troop_upkeep_per_1000(),
            trade_ship_gold_income: default_trade_ship_gold_income(),
            territory_troop_amount: default_territory_troop_amount(),
            territory_troop_tiles: default_territory_troop_tiles(),

            // Buildings (stacking)
            city_max_troops: 5_000.0,
            district_max_troops: default_district_max_troops(),
            city_troop_income: default_city_troop_income(),
            city_gold_income: default_city_gold_income(),
            military_camp_troop_income: default_military_camp_troop_income(),
            farm_troop_income: default_farm_troop_income(),
            camp_capture_base_points: default_camp_capture_base_points(),
            military_camp_gold_income: default_military_camp_gold_income(),
            city_base_radius: default_city_base_radius(),
            city_radius_per_level: default_city_radius_per_level(),
            tower_range: 6.0,
            tower_priority: 120.0,
            tower_strength: 0.05,
            trading_post_gold_income: default_trading_post_gold_income(),
            factory_gold_income: default_factory_gold_income(),
            port_gold_income: default_port_gold_income(),
            port_troop_income: default_port_troop_income(),
            hero_city_gold_income: default_hero_city_gold_income(),
            hero_trading_post_troop_income: default_hero_structure_troop_income(),
            hero_port_troop_income: default_hero_structure_troop_income(),
            alliance_gold_income: default_alliance_gold_income(),
            alliance_troop_income: default_alliance_troop_income(),
            trade_troop_income: default_trade_troop_income(),
            elimination_troop_bounty: default_elimination_troop_bounty(),
            cost_city: 80.0,
            cost_tower: 50.0,
            cost_trading_post: 75.0,
            cost_factory: default_cost_factory(),
            cost_port: 90.0,
            cost_military_camp: default_cost_military_camp(),
            cost_farm: default_cost_farm(),
            cost_sam: default_cost_sam(),
            first_economic_structure_cost: None,
            progressive_defense_upgrades: true,
            structure_upgrade_scale: default_structure_upgrade_scale(),
            nuke_cost: crate::game::NukeKind::DEFAULT_ATOM_BOMB_COST,

            player_leader: crate::player::Leader::default(),

            scripted_spawns: Vec::new(),
            campaign_bound_factions: Vec::new(),
            player_spawn: None,
            player_team: None,
            buildings_enabled: true,
            railways_enabled: false,
            buildings_unlock_after_defeated: None,
            campaign_support: None,
            campaign_player_color: None,
            campaign_player_starting_troops: None,
            campaign_player_starting_gold: None,
            tutorial: false,
            campaign_council_enabled: false,
            campaign_streak_tier: 0,
            campaign_revive_boost: false,
            ranked_1v1: false,
            ranked_ffa: false,
            ranked_bot_iq: None,
            public_ghost_iq_test: None,
            ai: AiTuning::default(),
        }
    }
}

/// Per-attack tile cap before momentum: scales as `(troops / reference_troops)^0.60` above
/// `reference_troops`, anchored at `at_reference` for stacks at or below that troop count (see field docs).
pub fn max_tiles_cap_for_troops(troops: f64, cfg: &GameConfig) -> f64 {
    let ceiling = cfg.max_tiles_per_tick;
    let at_ref = cfg.max_tiles_per_tick_at_reference;
    let t0 = cfg.max_tiles_per_tick_reference_troops;

    let sane_ceiling = if ceiling.is_finite() && ceiling > 0.0 {
        ceiling
    } else if at_ref.is_finite() && at_ref > 0.0 {
        at_ref
    } else {
        return 1.0;
    };

    if !at_ref.is_finite() || at_ref <= 0.0 {
        return sane_ceiling.max(1.0);
    }
    if !t0.is_finite() || t0 <= 0.0 {
        return at_ref.min(sane_ceiling).max(1.0);
    }
    if troops.is_nan() || troops < 0.0 {
        return at_ref.min(sane_ceiling).max(1.0);
    }
    if troops.is_infinite() {
        return sane_ceiling.max(1.0);
    }

    let t_eff = troops.max(t0);
    let ratio = t_eff / t0;
    let curve = at_ref * libm::pow(ratio, 0.60);
    let curve = if curve.is_finite() {
        curve
    } else {
        sane_ceiling
    };
    curve.min(sane_ceiling).max(1.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn config_file_overrides_known_rules_and_rejects_bad_edits() {
        let config = GameConfig::with_overrides(
            r#"{"global_speed_multiplier": 0.2, "ai": {"think_tribe": [60, 90], "ghost": {"trigger": 0.5, "reserve": 0.3, "expand": 0.1, "refuse_human_chance": 0}}}"#,
        )
        .unwrap();
        assert_eq!(config.global_speed_multiplier, 0.2);
        assert_eq!(config.ai.think_tribe, [60, 90]);
        assert_eq!(config.ai.ghost.trigger, 0.5);
        assert_eq!(config.ai.think_nation, AiTuning::default().think_nation);
        assert_eq!(
            GameConfig::with_overrides("{}").unwrap(),
            GameConfig::default()
        );

        assert_eq!(NORMAL_GAME_SPEED, 0.12);
        let expected = [
            ("slowest", 0.048),
            ("slow", 0.096),
            ("normal", 0.12),
            ("fast", 0.192),
            ("fastest", 0.288),
            ("turbo", 0.432),
        ];
        for ((key, speed), (expected_key, expected_speed)) in
            GAME_SPEED_PRESETS.into_iter().zip(expected)
        {
            assert_eq!(key, expected_key);
            assert!((speed - expected_speed).abs() < 1e-12);
        }
        assert!(
            GAME_SPEED_PRESETS
                .iter()
                .all(|(_, speed)| is_supported_game_speed(*speed))
        );
        assert!(!is_supported_game_speed(0.2));

        for bad in [
            r#"{"global_speed_multiplyer": 0.2}"#,
            r#"{"ai": {"think_tribes": [1, 2]}}"#,
            r#"{"bot_count": 600}"#,
            r#"{"ai": {"think_ghost": [10, 1]}}"#,
            r#"{"ai": {"think_ghost": [0, 1]}}"#,
            r#"{"ai": {"nation": {"trigger": 2.0, "reserve": 0.2, "expand": 0.1, "refuse_human_chance": 0}}}"#,
            r#"{"global_speed_multiplier": "fast"}"#,
            r#"{"ranked_ffa": true}"#,
            r#"{"public_ghost_iq_test": true}"#,
            "[]",
        ] {
            assert!(GameConfig::with_overrides(bad).is_err(), "{bad}");
        }
    }

    use super::*;

    /// Poka-yoke: the tutorial firewall defaults **closed**. Every match that does not explicitly
    /// opt in — solo skirmishes and all server-sent multiplayer configs — is non-tutorial, so the
    /// tutorial UI can never derive itself onto a normal game. Flip this default and the build goes
    /// red, on purpose.
    #[test]
    fn tutorial_firewall_defaults_closed() {
        assert!(!GameConfig::default().tutorial);
    }

    #[test]
    fn map_roster_choice_survives_replay_config_serialization() {
        let mut config = GameConfig::default();
        config.map_roster_preset = Some("historical".into());

        let saved = serde_json::to_value(&config).unwrap();
        let loaded: GameConfig = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.map_roster_preset.as_deref(), Some("historical"));
    }

    #[test]
    fn older_saved_config_without_roster_keeps_legacy_selection() {
        let mut saved = serde_json::to_value(GameConfig::default()).unwrap();
        saved.as_object_mut().unwrap().remove("map_roster_preset");

        let loaded: GameConfig = serde_json::from_value(saved).unwrap();
        assert_eq!(loaded.map_roster_preset, None);
    }

    #[test]
    fn max_tiles_cap_scales_into_millions_and_respects_ceiling() {
        let cfg = GameConfig::default();
        assert_eq!(cfg.max_tiles_per_tick, 32_768.0);
        assert_eq!(cfg.max_tiles_per_tick_at_reference, 384.0);
        assert_eq!(cfg.max_tiles_per_tick_reference_troops, 25_000.0);

        let at_25k = max_tiles_cap_for_troops(25_000.0, &cfg);
        let at_100k = max_tiles_cap_for_troops(100_000.0, &cfg);
        let at_1m = max_tiles_cap_for_troops(1_000_000.0, &cfg);
        let at_10m = max_tiles_cap_for_troops(10_000_000.0, &cfg);
        let at_100m = max_tiles_cap_for_troops(100_000_000.0, &cfg);

        assert!((at_25k - 384.0).abs() < 1e-9);
        assert!((at_100k - 384.0 * 4.0_f64.powf(0.60)).abs() < 1e-9);
        assert!((at_1m - 384.0 * 40.0_f64.powf(0.60)).abs() < 1e-9);
        assert!((at_10m - 384.0 * 400.0_f64.powf(0.60)).abs() < 1e-9);
        assert!(at_100k > at_25k * 2.0);
        assert!(at_1m > at_100k * 4.0);
        assert!(at_10m > at_1m * 4.0);
        assert_eq!(at_100m, cfg.max_tiles_per_tick);
    }
}
