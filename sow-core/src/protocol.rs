//! Shadows of War networking protocol — Turn-Relay model.
//!
//! Pure data models for intents and messages.

use crate::game::BuildingKind;
use serde::{Deserialize, Serialize};

pub use sow_data::{MAX_MATCH_PARTICIPANTS, MIN_RANKED_FFA_PARTICIPANTS};

/// Persisted turn recordings; changing live messages must not change this.
/// 6: buildings use kind-specific footprints.
/// 7: ships are built toward a target tile instead of a named port.
/// 8: city-centric structures and city arsenal.
/// 9: `AttackIntent::target_tile` for directional attacks/expansion.
/// 10: Council skill intents removed; the Council intents after them moved up.
pub const GAMEPLAY_FORMAT_VERSION: u64 = 10;
// 10: website authentication uses game-owned opaque sessions.
// 11: the start message's GameConfig carries bot tuning (`ai`).
// 12: city arsenal intent & snapshot state.
// 13: queued multi-level upgrade target level (`UpgradeStructureTo`, `BuildingSnapshot::upgrade_target_level`).
// 14: queued warship production (`warship_queue`, `CancelWarshipQueue`, `BuildingProductionMax`) & `PatrolWarships`.
// 15: directional `AttackIntent::target_tile`.
// 16: player snapshots include per-kind paid foundation counts for shared cost quotes.
// 17: city-centric districts, Farm district, Tower+SAM and MilitaryCamp+Silo merges.
// 18: Ranked FFA join payload and lobby kind.
// 19: Factory building and its GameConfig rate and price; Farm gold rate removed.
// 20: `UpgradeAll` intent (a City's range or the whole metropolis, in one intent).
// 21: GameConfig carries the server-assigned public ghost IQ experiment arm.
// 22: Keep the `public_ghost_iq_test` Option slot in binary GameConfig serialization when None.
// 23: Custom lobby hosts can toggle launch-on-full; lobby snapshots include a title.
// 24: `OfferToAllies` intent (bulk ally resource request / trade in one intent).
// 25: Airdrop intent and status events.
pub const LIVE_PROTOCOL_VERSION: u64 = 25;

/// What two builds must share to play together. The public version is left out on
/// purpose: a server, price or menu release must not lock out store and portal clients.
pub fn gameplay_build_identity() -> String {
    format!(
        "turns-{GAMEPLAY_FORMAT_VERSION}/net-{LIVE_PROTOCOL_VERSION}/rules-{}",
        crate::SIMULATION_RULES_ID
    )
}

// ─── Intents (Client → Server) ─────────────────────────────────────────────

/// A player wants to attack/expand toward a tile owner, optionally biased toward `target_tile`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct AttackIntent {
    pub target_owner: u16,
    pub troops: Option<f64>,
    #[serde(default)]
    pub target_tile: Option<u32>,
}

/// Attack or cancel — both are stamped and replayed in `Turn` for determinism.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum GameplayIntent {
    Attack(AttackIntent),
    CancelAttack {
        attack_id: u64,
    },
    Spawn {
        x: u32,
        y: u32,
    },
    /// Water transport: raw clicked tile (`y * width + x`); sim snaps to nearest owned shoreline.
    LaunchFleet {
        target_tile: u32,
        troops: Option<f64>,
    },
    RecallFleet {
        fleet_id: u64,
    },
    /// Exact confirmed anchor (`y * width + x`); invalid sites are rejected.
    BuildStructure {
        kind: BuildingKind,
        target_tile: u32,
    },
    BuildShip {
        target_tile: u32,
        kind: crate::game::UnitType,
    },
    MoveWarships {
        unit_ids: Vec<u64>,
        target_tile: u32,
    },
    /// pays gold cost again and increments `level`.
    UpgradeStructure {
        building_id: u64,
    },
    /// Informs the engine that the player has disconnected or resigned.
    Resign,
    MarkDisconnected {
        is_disconnected: bool,
    },
    ExpressEmote {
        kind: crate::emote::EmoteKind,
        pinned: bool,
    },
    ProposeAlliance {
        target_player: crate::player::PlayerId,
    },
    AcceptAlliance {
        target_player: crate::player::PlayerId,
    },
    RejectAlliance {
        target_player: crate::player::PlayerId,
    },
    BreakAlliance {
        target_player: crate::player::PlayerId,
    },
    SendResources {
        target_player: crate::player::PlayerId,
        gold: f64,
        troops: f64,
    },
    RequestResources {
        target_player: crate::player::PlayerId,
        gold: f64,
        troops: f64,
    },
    AcceptResourceRequest {
        target_player: crate::player::PlayerId,
    },
    RejectResourceRequest {
        target_player: crate::player::PlayerId,
    },
    LaunchNuke {
        kind: crate::game::NukeKind,
        target_tile: u32,
    },
    /// INK TIDE (Wave-Racer-style) boat controls — lockstep input for the
    /// racer. The relay treats this opaquely: stamps, stores, broadcasts.
    /// Only racer clients decode it. Keep new variants appended after this.
    RacerControls(RacerControlsIntent),
    /// Resolves a single-player campaign contact choice after Rust verifies contact and cost.
    ResolveCampaignDiplomacy {
        target_player: crate::player::PlayerId,
        relation: CampaignRelation,
        gold_cost: f64,
    },
    ClearEmote,
    /// Holds or releases the player's current emote without restarting it.
    SetEmotePinned {
        pinned: bool,
    },
    ScuttleFleet {
        fleet_id: u64,
    },
    /// A request with a price: the target pays `gold`/`troops` and receives
    /// `pay_gold`/`pay_troops`. Accepting settles both sides at once or not at all.
    OfferTrade {
        target_player: crate::player::PlayerId,
        gold: f64,
        troops: f64,
        pay_gold: f64,
        pay_troops: f64,
    },
    /// Queue a strategic arsenal item (`Warship`, `Nuke`, `AntiNuke`) inside an owned City.
    CityArsenal {
        tile_idx: u32,
        kind: crate::game::CityArsenalKind,
    },
    /// Answer an active emote-triggered Help Call by sending contextual emergency aid.
    AcceptHelpCall {
        target_player: crate::player::PlayerId,
    },
    /// Dismiss or decline an active Help Call.
    IgnoreHelpCall {
        target_player: crate::player::PlayerId,
    },
    /// Queue production at this specific owned building.
    BuildingProduction {
        building_id: u64,
        kind: crate::game::CityArsenalKind,
    },
    /// Queue as many production items as gold, capacity, and queue limit allow.
    BuildingProductionMax {
        building_id: u64,
        kind: crate::game::CityArsenalKind,
    },
    /// Cancel a queued warship at `index` (`0` = currently building) and refund its paid gold.
    CancelWarshipQueue {
        building_id: u64,
        index: u8,
    },
    /// Return selected warships to default patrolling around their current position.
    PatrolWarships {
        unit_ids: Vec<u64>,
    },
    /// Queue consecutive upgrades up to `target_level` (paid upfront, advanced per level).
    UpgradeStructureTo {
        building_id: u64,
        target_level: u8,
    },
    /// Keep card `slot` (0–2) of the open era offer.
    ChooseEraCard {
        era: crate::era::Era,
        slot: u8,
    },
    /// Replace the policy kept for `era` with card `slot` (0–2) of its deal, for gold.
    SwapEraPolicy {
        era: crate::era::Era,
        slot: u8,
    },
    /// Legacy no-op retained for protocol compatibility; Council modules use `SetCouncilMask`.
    SetEraAutomationPaused {
        paused: bool,
    },
    /// Enable/disable simplified 1-click Council Auto-Pilot modules via bitmask.
    SetCouncilMask {
        mask: u16,
    },
    /// Spend gold raising every building in a City's range (`Some(city)`) or everything the
    /// player owns (`None`), lowest level first, as far as the gold goes.
    UpgradeAll {
        city_id: Option<u64>,
    },
    /// Ask or offer a trade to eligible allies in a single intent (bounded server-side).
    OfferToAllies {
        gold: f64,
        troops: f64,
        pay_gold: f64,
        pay_troops: f64,
    },
    Airdrop { target_tile: u32, troops: f64 },
}

/// Boat control frame for INK TIDE lockstep turns.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct RacerControlsIntent {
    pub steer: f64,
    pub throttle: f64,
    pub brake: f64,
    pub drift: bool,
}

/// Stamped intent bundled into a turn (attack or cancel).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct StampedIntent {
    pub player_id: u16,
    pub intent: GameplayIntent,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Turn {
    pub turn_number: u64,
    pub intents: Vec<StampedIntent>,
}
/// Envelope for all client → server messages (bincode-safe: has a discriminant).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum ClientMessage {
    Gameplay {
        intent: GameplayIntent,
    },
    MapDownloadProgress {
        lobby_id: u64,
        player_id: u16,
        progress: u8,
    },
    Leave {},
    /// Confirms that a player finished loading before the orchestrator starts
    /// the lobby. This is distinct from the authenticated relay handshake.
    LobbyReady {
        lobby_id: u64,
        player_id: u16,
    },
    /// First relay frame for an authenticated game session.
    ReadyWithTicket {
        lobby_id: u64,
        player_id: u16,
        ticket: String,
    },
    /// First frame on a relay reconnect. The relay rotates this capability
    /// after every accepted reconnect; it is never sent to the orchestrator.
    ReconnectWithTicket {
        lobby_id: u64,
        player_id: u16,
        ticket: String,
    },
    ForceStart {
        lobby_id: u64,
        player_id: u16,
    },
    /// Host removes a player from a Custom lobby — the player can rejoin afterwards.
    Kick {
        lobby_id: u64,
        target_player_id: u16,
    },
    /// Host removes a player from a Custom lobby and blocks them from rejoining it.
    Ban {
        lobby_id: u64,
        target_player_id: u16,
    },
    /// Host toggles a player's team (Red↔Blue) in a Teams Custom lobby.
    SetPlayerTeam {
        lobby_id: u64,
        target_player_id: u16,
    },
    Ping {
        client_time: f64,
    },
    /// Keeps the authenticated join discriminant stable across live protocol versions.
    /// This is not a client command.
    #[doc(hidden)]
    ReservedClientMessage,
    /// Identity-proving join. Authentication is required before a player can
    /// enter an online lobby.
    JoinWithAuth {
        join: Box<JoinPayload>,
        auth: AuthProof,
    },
    /// Requests an early journal flush. The verifier alone determines results;
    /// the relay uses this as a flush signal and ignores the turn hint.
    PrepareResult {
        through_turn: u64,
    },
    CancelRankedSearch,
    /// Requests the immutable release route for this orchestrator connection.
    RequestServerOwner,
    /// Marks a relay client as able to report completion of its game loader.
    GameLoading {},
    /// Reports that the game engine and initial world are ready to play.
    GameReady {},
    /// Host preference for a player-created Custom lobby; sent after its JoinAck.
    SetCustomLobbyAutoStartWhenFull {
        lobby_id: u64,
        player_id: u16,
        enabled: bool,
    },
}

/// Fields of an authenticated join.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct JoinPayload {
    pub name: String,
    pub target_lobby_id: Option<u64>,
    pub host_private: bool,
    pub build_version: String,
    pub clan_tag: String,
    pub leader: crate::player::Leader,
    #[serde(default)]
    pub random_leader: bool,
    #[serde(default)]
    pub host_config: Option<Box<crate::game_config::GameConfig>>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub ranked_1v1: bool,
    #[serde(default)]
    pub ranked_ffa: bool,
}

/// Proof that a join may bind to a canonical account ID.
/// - `crazygames`: `token` is the platform JWT from `getUserToken`; the server
///   resolves the account from the VERIFIED token and ignores any client
///   assertion of the account id.
/// - `anonymous`: `account_id` + `token`, where token is the one-time account
///   secret minted by sow-data (only its BLAKE3 hash is stored).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct AuthProof {
    pub provider: String,
    pub account_id: Option<String>,
    pub token: String,
}

/// Envelope for all server → client messages (bincode-safe: has a discriminant).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub enum ServerMessage {
    LobbiesBroadcast(ServerLobbiesBroadcastMessage),
    JoinAck(ServerJoinAckMessage),
    JoinFailed(ServerJoinFailedMessage),
    LobbyClosed(ServerLobbyClosedMessage),
    Start(Box<ServerStartMessage>),
    Turn(ServerTurnMessage),
    SyncState(ServerSyncStateMessage),
    Pong {
        client_time: f64,
    },
    VersionUpdate {
        version: String,
    },
    /// Separate capability frame keeps the Start payload small and stable.
    RelayTicket {
        lobby_id: u64,
        player_id: u16,
        ticket: String,
    },
    /// Capability returned by the relay for the next reconnect only.
    RelayReconnectTicket {
        lobby_id: u64,
        player_id: u16,
        ticket: String,
    },
    /// The relay has durably recorded participation closure, not a reward.
    ExitRecorded {
        account_id: String,
        match_id: u64,
        closure_turn: u64,
        reason: ExitReason,
    },
    MatchFinished {
        match_id: u64,
        terminal_turn: u64,
    },
    RankedSearching {
        /// Seconds left in the shared queue round.
        remaining_secs: u32,
    },
    /// Identifies this lobby owner's immutable server route. Sent at connect so
    /// clients can reconnect to the same release after a transient WS loss.
    ServerOwner {
        release_id: String,
        gameplay_identity: String,
        reconnect_url: String,
        maps_url: String,
    },
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExitReason {
    #[default]
    Voluntary,
    Timeout,
    MatchEnded,
    Defeated,
}

/// Classifies a lobby so every code path can branch on it explicitly instead of
/// inferring kind from implicit flag combinations.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LobbyKind {
    /// Server-spawned rolling queue — auto-countdown, auto-start, main menu.
    #[default]
    Matchmaking,
    /// Public/private Custom room or server-rotated preset, shown in the Game Browser.
    Custom,
    /// Private server-assigned ranked duel.
    Ranked1v1,
    /// Server-assigned ranked free-for-all with ordinary matchmaking ghosts.
    RankedFFA,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LobbyInfo {
    pub id: u64,
    pub num_players: u32,
    pub max_players: u32,
    pub is_counting_down: bool,
    pub timer_secs: f32,
    pub map_name: String,
    pub game_mode: String,
    pub players: Vec<LobbyPlayerSyncState>,
    #[serde(default)]
    pub has_password: bool,
    #[serde(default)]
    pub host_name: String,
    #[serde(default)]
    pub bot_count: u32,
    #[serde(default)]
    pub nation_count: u32,
    #[serde(default = "default_lobby_game_speed")]
    pub global_speed_multiplier: f64,
    #[serde(default)]
    pub bot_difficulty: crate::game_config::BotDifficulty,
    #[serde(default)]
    pub kind: LobbyKind,
    #[serde(default)]
    pub title: Option<String>,
}

fn default_lobby_game_speed() -> f64 {
    crate::game_config::NORMAL_GAME_SPEED
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ServerLobbiesBroadcastMessage {
    pub lobbies: Vec<LobbyInfo>,
}

/// Sent immediately after the server accepts a player into a queue lobby (Waiting / CountingDown).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ServerJoinAckMessage {
    pub lobby_id: u64,
    pub player_id: u16,
    pub map_name: String,
    pub is_private: bool,
    /// Full server-authoritative lobby snapshot, including private-lobby data.
    pub lobby_info: LobbyInfo,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ServerJoinFailedMessage {
    pub reason: String,
}

/// Sent when a match lobby is torn down (GC, game over); client should return to browser.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ServerLobbyClosedMessage {
    pub lobby_id: u64,
    pub reason: String,
}

#[cfg(test)]
mod protocol_tests {
    use super::*;

    #[test]
    fn authenticated_join_keeps_its_wire_discriminant() {
        let message = ClientMessage::JoinWithAuth {
            join: Box::new(JoinPayload {
                name: String::new(),
                target_lobby_id: None,
                host_private: false,
                build_version: String::new(),
                clan_tag: String::new(),
                leader: crate::player::Leader::default(),
                random_leader: false,
                host_config: None,
                password: None,
                ranked_1v1: false,
                ranked_ffa: false,
            }),
            auth: AuthProof {
                provider: String::new(),
                account_id: None,
                token: String::new(),
            },
        };
        let bytes = bincode::serialize(&message).unwrap();
        assert_eq!(&bytes[..4], &12_u32.to_le_bytes());
    }

    #[test]
    fn release_route_messages_are_appended_to_the_wire_protocol() {
        assert_eq!(
            &bincode::serialize(&ClientMessage::RequestServerOwner).unwrap()[..4],
            &15_u32.to_le_bytes()
        );
        let owner = ServerMessage::ServerOwner {
            release_id: "release".into(),
            gameplay_identity: "identity".into(),
            reconnect_url: "wss://example.test/ws/release/release/".into(),
            maps_url: "https://example.test/maps/release/release/".into(),
        };
        assert_eq!(
            &bincode::serialize(&owner).unwrap()[..4],
            &14_u32.to_le_bytes()
        );
    }
}

// ─── Server Messages (Server → Client) ─────────────────────────────────────

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ServerStartMessage {
    pub config: crate::game_config::GameConfig,
    pub my_player_id: Option<u16>,
    pub lobby_id: Option<u64>,
    pub seed: u64,
    pub players: Vec<PlayerInfo>,
    pub missed_turns: Vec<Turn>,
    pub relay_port: Option<u16>,
    /// Direct relay hostname. With a relay port and no host, the client uses
    /// the orchestrator origin's `/relay/<port>/ws/` route.
    #[serde(default)]
    pub relay_host: Option<String>,
}

/// A multiplayer team, numbered from 0. Team 0 is Red and team 1 is Blue, so
/// two-team games keep their names, colors and encoded bytes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Team(u8);

impl Team {
    pub const RED: Team = Team(0);
    pub const BLUE: Team = Team(1);
    /// Most teams one match can use.
    pub const MAX_TEAMS: u8 = 32;

    pub fn from_index(index: u8) -> Option<Team> {
        (index < Self::MAX_TEAMS).then_some(Team(index))
    }

    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    /// Name used in JSON and logs: "Red", "Blue", then "Team 3" onward.
    pub fn name(self) -> String {
        match self.0 {
            0 => "Red".to_string(),
            1 => "Blue".to_string(),
            n => format!("Team {}", n + 1),
        }
    }

    pub fn parse(name: &str) -> Option<Team> {
        match name {
            "Red" => Some(Team::RED),
            "Blue" => Some(Team::BLUE),
            _ => name
                .strip_prefix("Team ")?
                .parse::<u8>()
                .ok()
                .filter(|number| (3..=Self::MAX_TEAMS).contains(number))
                .map(|number| Team(number - 1)),
        }
    }

    /// The team with the fewest members among `team_count` teams. The lowest
    /// index wins a tie, so the first team fills first.
    pub fn smallest(team_count: u8, members: impl IntoIterator<Item = Team>) -> Team {
        let mut counts = vec![0usize; usize::from(team_count.clamp(1, Self::MAX_TEAMS))];
        for team in members {
            if let Some(count) = counts.get_mut(team.index()) {
                *count += 1;
            }
        }
        let index = counts
            .iter()
            .enumerate()
            .min_by_key(|(_, count)| **count)
            .map_or(0, |(index, _)| index);
        Team(index as u8)
    }

    /// The team after this one in a `team_count` match, wrapping to the first.
    pub fn next_team(self, team_count: u8) -> Team {
        Team((self.0 + 1) % team_count.clamp(1, Self::MAX_TEAMS))
    }
}

impl std::fmt::Debug for Team {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name())
    }
}

impl Serialize for Team {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() {
            serializer.serialize_str(&self.name())
        } else {
            // Binary formats get the enum variant index that bincode wrote before.
            serializer.serialize_u32(u32::from(self.0))
        }
    }
}

impl<'de> Deserialize<'de> for Team {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        if deserializer.is_human_readable() {
            let name = String::deserialize(deserializer)?;
            Team::parse(&name).ok_or_else(|| D::Error::custom(format!("unknown team {name:?}")))
        } else {
            let index = u32::deserialize(deserializer)?;
            u8::try_from(index)
                .ok()
                .and_then(Team::from_index)
                .ok_or_else(|| D::Error::custom("team index out of range"))
        }
    }
}

#[cfg(test)]
mod team_tests {
    use super::*;

    #[test]
    fn red_and_blue_keep_their_bytes_and_names() {
        assert_eq!(
            bincode::serialize(&Team::RED).unwrap(),
            bincode::serialize(&0u32).unwrap()
        );
        assert_eq!(
            bincode::serialize(&Team::BLUE).unwrap(),
            bincode::serialize(&1u32).unwrap()
        );
        assert_eq!(serde_json::to_string(&Team::RED).unwrap(), "\"Red\"");
        assert_eq!(serde_json::to_string(&Team::BLUE).unwrap(), "\"Blue\"");
    }

    #[test]
    fn every_team_round_trips_in_json_and_binary() {
        for index in 0..Team::MAX_TEAMS {
            let team = Team::from_index(index).unwrap();
            let json = serde_json::to_string(&team).unwrap();
            assert_eq!(serde_json::from_str::<Team>(&json).unwrap(), team);
            let bytes = bincode::serialize(&team).unwrap();
            assert_eq!(bincode::deserialize::<Team>(&bytes).unwrap(), team);
        }
        assert_eq!(serde_json::to_string(&Team(2)).unwrap(), "\"Team 3\"");
    }

    #[test]
    fn new_members_join_the_smallest_team_lowest_index_first() {
        let members = [Team::RED, Team::RED, Team(2), Team::BLUE];
        assert_eq!(Team::smallest(4, members), Team(3));
        assert_eq!(Team::smallest(2, []), Team::RED);
        assert_eq!(Team::smallest(2, [Team::RED]), Team::BLUE);
    }

    #[test]
    fn next_team_wraps_within_the_match() {
        assert_eq!(Team::RED.next_team(2), Team::BLUE);
        assert_eq!(Team::BLUE.next_team(2), Team::RED);
        assert_eq!(Team(2).next_team(3), Team::RED);
        assert_eq!(Team::RED.next_team(4), Team::BLUE);
    }

    #[test]
    fn rejects_indexes_and_names_outside_the_range() {
        assert_eq!(Team::from_index(Team::MAX_TEAMS), None);
        assert_eq!(Team::parse("Team 2"), None);
        assert_eq!(Team::parse("Team 33"), None);
        assert_eq!(Team::parse("team 3"), None);
        assert_eq!(Team::parse("Team 32"), Some(Team(31)));
        assert!(serde_json::from_str::<Team>("\"Green\"").is_err());
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CampaignRelation {
    #[default]
    Neutral,
    Allied,
    Enemy,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PlayerInfo {
    pub id: u16,
    pub name: String,
    pub player_type: crate::player::PlayerType,
    pub color: [f32; 3],
    pub team: Option<Team>,
    pub spawn_x: u32,
    pub spawn_y: u32,
    #[serde(default)]
    pub leader: crate::player::Leader,
    #[serde(default)]
    pub skin_style: u8,
    #[serde(default)]
    pub is_ai_controlled: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ServerTurnMessage {
    pub turn: Turn,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LobbyPlayerSyncState {
    pub name: String,
    pub is_ready: bool,
    pub download_progress: u8,
    #[serde(default)]
    pub leader: Option<crate::player::Leader>,
    /// Per-lobby player id — lets the host target kick/ban actions at a roster entry.
    #[serde(default)]
    pub player_id: u16,
    /// Lobby-stage team assignment (Teams mode only; `None` in FFA).
    #[serde(default)]
    pub team: Option<Team>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ServerSyncStateMessage {
    pub time_remaining: f32,
    pub players: Vec<LobbyPlayerSyncState>,
    pub is_starting: bool,
}

// ─── SimBridge Protocol (Main Thread ↔ Sim Thread) ──────────────────────────

/// Command sent from the main (render) thread to the simulation thread.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum SimCommand {
    /// Initialize the engine with map data and start config.
    Init {
        config: Box<crate::game_config::GameConfig>,
        seed: u64,
        map_bytes: Vec<u8>,
        players: Vec<PlayerInfo>,
        /// Spawn anchors + geo bounds from the parsed map file. `map_bytes`
        /// is raw terrain (also the GPU upload), so these must ride along
        /// explicitly or they never reach the engine.
        map_spawns: Vec<crate::map_file::MapSpawn>,
        geo_bounds: Option<crate::map_file::GeoBounds>,
        map_rosters: Vec<crate::map_file::MapRosterPreset>,
        num_land_tiles: u32,
    },
    /// Apply a server turn (network intents + tick).
    Turn(Turn),
    /// Shutdown the sim thread.
    Shutdown,
}

/// Lightweight per-player summary for HUD/nameplates (no heavy state).
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PlayerSnapshot {
    pub id: u16,
    pub name: String,
    pub troops: f64,
    pub max_troops: f64,
    pub gold: f64,
    pub tile_count: u32,
    pub centroid_x: f32,
    pub centroid_y: f32,
    pub player_type: crate::player::PlayerType,
    pub color: [f32; 3],
    pub team: Option<Team>,
    pub has_spawned: bool,
    pub alive: bool,
    #[serde(default)]
    pub eliminated_tick: Option<u64>,
    pub iq: u32,
    pub alliances: Vec<crate::player::PlayerId>,
    #[serde(default)]
    pub alliance_timers: std::collections::HashMap<crate::player::PlayerId, u32>,
    pub alliance_requests: Vec<crate::player::PlayerId>,
    #[serde(default)]
    pub alliance_request_timers: std::collections::HashMap<crate::player::PlayerId, u32>,
    #[serde(default)]
    pub resource_requests: Vec<ResourceRequest>,
    pub disconnected: bool,
    pub active_emote: Option<crate::emote::ActiveEmote>,
    #[serde(default)]
    pub emote_cooldown_ticks: u32,
    #[serde(default)]
    pub emote_locked: bool,
    pub can_express_emote: bool,
    pub can_retaliate: bool,
    #[serde(default)]
    pub traitor: bool,
    pub leader: crate::player::Leader,
    /// True while one of this player's attacks is on a stronger player under a
    /// hero "against the odds" ability (the attack fights with the bonus).
    #[serde(default)]
    pub empowered_attack: bool,
    #[serde(default)]
    pub campaign_avatar: Option<String>,
    /// True only for factions spawned from a scripted campaign roster.
    #[serde(default)]
    pub is_campaign_faction: bool,
    #[serde(default)]
    pub skin_style: u8,
    #[serde(default)]
    pub kills: u32,
    #[serde(default)]
    pub deaths: u32,
    #[serde(default)]
    pub assists: u32,
    #[serde(default)]
    pub boats_in_use: u32,
    #[serde(default)]
    pub boat_capacity: u32,
    /// Paid foundations this player has placed, by building kind.
    #[serde(default)]
    pub structure_build_counts: [u32; crate::game::BUILDING_KIND_COUNT],
    #[serde(default)]
    pub nuke_available: bool,
    #[serde(default)]
    pub nuke_cooldown_ticks: u32,
    #[serde(default)]
    pub help_calls: Vec<HelpCall>,
    #[serde(default)]
    pub help_cooldown_ticks: u32,
}

impl PlayerSnapshot {
    /// Whether resources can move between these two players now. Mirrors the server's
    /// `resources_can_move`, so the client offers only trades the server will accept.
    pub fn can_trade_with(&self, other: &PlayerSnapshot) -> bool {
        self.id != other.id
            && self.alive
            && other.alive
            && (self.alliances.contains(&other.id)
                || (self.team.is_some() && self.team == other.team))
    }

    /// Everyone in `players` this player can trade with: the self-click panel's audience.
    pub fn trade_partners<'a>(
        &'a self,
        players: &'a [PlayerSnapshot],
    ) -> impl Iterator<Item = &'a PlayerSnapshot> + 'a {
        players
            .iter()
            .filter(move |other| self.can_trade_with(other))
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ResourceRequest {
    pub requester: crate::player::PlayerId,
    pub gold: f64,
    pub troops: f64,
    /// What the requester gives in return; zero for a plain request.
    #[serde(default)]
    pub pay_gold: f64,
    #[serde(default)]
    pub pay_troops: f64,
    #[serde(default)]
    pub remaining_ticks: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct HelpCall {
    pub caller: crate::player::PlayerId,
    #[serde(default)]
    pub call_id: u64,
    #[serde(default)]
    pub suggested_gold: f64,
    #[serde(default)]
    pub suggested_troops: f64,
    #[serde(default)]
    pub remaining_ticks: u32,
}

/// A single tile whose owner changed during a tick.
#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub struct DirtyTile {
    pub index: u32,
    pub new_owner: u16,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BuildingSnapshot {
    pub id: u64,
    pub tile_idx: u32,
    pub owner_id: u16,
    pub kind: crate::game::BuildingKind,
    pub level: u8,
    pub under_construction: bool,
    pub ticks_until_complete: u32,
    #[serde(default)]
    pub has_anti_nuke: bool,
    #[serde(default)]
    pub nuke_ready: bool,
    #[serde(default)]
    pub arsenal_build: Option<crate::building::CityArsenalBuild>,
    #[serde(default)]
    pub warship_queue: Vec<crate::building::CityArsenalBuild>,
    #[serde(default)]
    pub sam_cooldown_ticks: u32,
    /// Queued final target level when upgrading across multiple levels (`0` if none beyond `level`).
    #[serde(default)]
    pub upgrade_target_level: u8,
    /// Levels the owner did not pay for; see [`crate::building::Building::base_level`].
    #[serde(default)]
    pub base_level: u8,
}

impl BuildingSnapshot {
    #[inline]
    pub fn active_level(&self) -> u8 {
        if self.under_construction {
            self.level.saturating_sub(1)
        } else {
            self.level
        }
    }

    #[inline]
    pub fn reserved_level(&self) -> u8 {
        self.level.max(self.upgrade_target_level)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct FleetSnapshot {
    pub id: u64,
    pub owner_id: u16,
    pub unit_type: crate::game::UnitType,
    pub troops: f64,
    pub current_tile: u32,
    pub path: std::sync::Arc<Vec<u32>>,
    pub path_cursor: usize,
    /// Fractional progress toward the next route tile, used for smooth ship interpolation.
    #[serde(default)]
    pub movement_progress: f32,
    /// Authoritative seconds remaining at the fleet's current effective speed.
    #[serde(default)]
    pub eta_seconds: Option<f32>,
    pub retreating: bool,
    #[serde(default)]
    pub max_health: f64,
    #[serde(default)]
    pub warship: Option<crate::warp_fleet::WarshipState>,
    #[serde(default)]
    pub captured_trade_return: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AttackSnapshot {
    pub id: u64,
    pub owner_id: u16,
    pub target_owner: u16,
    pub troops: f64,
    pub retreating: bool,
    /// Front anchor: a frontier tile the target still holds, nearest the front's centre
    /// (world-space tile coords). `(0, 0)` when there is no such tile or the attack is neutral.
    pub front_cx: f32,
    pub front_cy: f32,
    /// Unit world-space push direction `(dx, dy)`, or `(0, 0)` when undirected.
    pub dir_x: f32,
    pub dir_y: f32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ProjectileSnapshot {
    pub id: u64,
    pub kind: crate::game::ProjectileKind,
    pub owner_id: u16,
    pub src_tile: u32,
    pub dst_tile: u32,
    pub path: std::sync::Arc<Vec<u32>>,
    pub path_cursor: usize,
    pub steps_per_tick: u8,
    #[serde(default)]
    pub source_fleet_id: Option<u64>,
    #[serde(default)]
    pub target_fleet_id: Option<u64>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct NukeAlert {
    pub owner_id: u16,
    pub kind: crate::game::NukeKind,
    pub tile_x: u32,
    pub tile_y: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResourceTransfer {
    pub sender_id: u16,
    pub receiver_id: u16,
    pub gold: f64,
    pub troops: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResourceRejection {
    pub rejector_id: u16,
    pub requester_id: u16,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ResourceTransferRejection {
    pub sender_id: u16,
    pub receiver_id: u16,
}

/// Snapshot sent from the simulation thread to the main thread every tick.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SimSnapshot {
    pub tick: u64,
    pub phase: crate::game::GamePhase,
    pub spawn_timer_secs: Option<f32>,
    pub players: Vec<PlayerSnapshot>,
    pub dirty_tiles: Vec<DirtyTile>,
    pub fleets: Vec<FleetSnapshot>,
    pub attacks: Vec<AttackSnapshot>,
    pub buildings: Vec<BuildingSnapshot>,
    #[serde(default)]
    pub railway_links: std::sync::Arc<Vec<crate::building::RailwayLink>>,
    #[serde(default)]
    pub railway_tracks: std::sync::Arc<Vec<crate::building::RailwayTrack>>,
    pub projectiles: Vec<ProjectileSnapshot>,
    #[serde(default)]
    pub nuke_alerts: Vec<NukeAlert>,
    #[serde(default)]
    pub resource_transfers: Vec<ResourceTransfer>,
    #[serde(default)]
    pub resource_rejections: Vec<ResourceRejection>,
    #[serde(default)]
    pub help_call_rejections: Vec<ResourceRejection>,
    #[serde(default)]
    pub resource_transfer_rejections: Vec<ResourceTransferRejection>,
    pub winner: Option<u16>,
    #[serde(default)]
    pub winning_team: Option<Team>,
    pub defense_posts: Vec<u32>,
    pub defense_dirty: bool,
    pub total_land_tiles: u32,
    pub sea_lanes: std::sync::Arc<Vec<crate::sea_lane::SeaLane>>,
}

impl SimSnapshot {
    fn contender_rows(
        &self,
    ) -> impl Iterator<Item = (u16, crate::player::PlayerType, bool, u32, Option<u64>)> + '_ {
        self.players.iter().map(|p| {
            (
                p.id,
                p.player_type,
                p.alive,
                p.tile_count,
                p.eliminated_tick,
            )
        })
    }

    /// Canonical FFA placement `(place, tie_count, total_contenders)` using the shared `sow-core` rule.
    pub fn ffa_contender_placement(
        &self,
        player_id: u16,
        ranked_ffa: bool,
    ) -> Option<(u16, usize, u16)> {
        crate::game::ffa_contender_placement_iter(
            self.winner,
            ranked_ffa,
            self.contender_rows(),
            player_id,
        )
    }

    /// Canonical FFA placement `(place, tie_count, total_contenders)` if `player_id` leaves right now.
    pub fn ffa_exit_placement(
        &self,
        player_id: u16,
        ranked_ffa: bool,
    ) -> Option<(u16, usize, u16)> {
        crate::game::ffa_exit_placement_iter(
            self.winner,
            ranked_ffa,
            self.tick,
            self.contender_rows(),
            player_id,
        )
    }
}
