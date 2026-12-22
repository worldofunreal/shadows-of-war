//! Master lobby: dynamic queue, single countdown promotion,
//! broadcasts only joinable lobbies, Active GC when no external players remain.

use sow_core::game_config::GameConfig;
use sow_core::protocol::{LobbyInfo, LobbyKind, Team};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::mpsc;

pub const LOBBY_COUNTDOWN_SECS: f32 = 15.0;
const CUSTOM_START_COUNTDOWN_SECS: f32 = 3.0;
pub const TICK_SECS: f32 = 0.1;
// The open rotating rooms wander between these bounds, so the list never holds a steady number.
const ROTATING_LOBBY_MIN: usize = 8;
const ROTATING_LOBBY_MAX: usize = 18;
// 0 = not rolled yet. Re-rolled at random moments (~1 per minute, no rhythm).
static ROTATING_LOBBY_TARGET: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
const ROTATING_MAP_THEMES: [&str; 12] = [
    "world",
    "pangaea",
    "northamerica",
    "southamerica",
    "africa",
    "europe",
    "asia",
    "middleeast",
    "pacific_northwest",
    "bajacalifornia",
    "iberia",
    "maya",
];
const ROTATING_DUEL_MAPS: [&str; 4] = [
    "peten_tikal",
    "peten_dos_pilas",
    "peten_bahlam_jol",
    "baja",
];
// Six scenarios per map theme, then the duels (4 maps x 4 styles).
const ROTATING_SCENARIOS: usize = 6;
const ROTATING_PRESET_COUNT: usize =
    ROTATING_MAP_THEMES.len() * ROTATING_SCENARIOS + ROTATING_DUEL_MAPS.len() * 4;
// Visit the presets in a full-cycle permutation so the initial 18 rooms
// spread across maps and scenario types instead of clustering on two maps.
const ROTATING_PRESET_STRIDE: usize = 73; // prime, so coprime with the preset count
static ROTATING_PRESET_CURSOR: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

static MATCH_ID_RANGE_END: AtomicU64 = AtomicU64::new(u64::MAX);

pub fn set_match_id_range_end(end: u64) {
    MATCH_ID_RANGE_END.store(end, Ordering::Relaxed);
}

pub fn match_id_is_reserved(id: u64) -> bool {
    id <= MATCH_ID_RANGE_END.load(Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyPhase {
    Waiting,
    CountingDown,
    Loading,
    ReadyForRelay,
}

pub struct PlayerConnection {
    pub name: String,
    pub clan_tag: String,
    pub player_id: u16,
    pub tx: mpsc::Sender<Vec<u8>>,
    pub download_progress: u8,
    pub leader: sow_core::player::Leader,
    pub random_leader: bool,
    pub skin_style: u8,
    pub database_account_id: Option<String>,
    /// Lobby-stage team (Teams mode only; `None` in FFA). Carried into the match start.
    pub team: Option<Team>,
    pub ip: String,
    /// Monotonic server connection identifier. `None` means an internal bot
    /// with no network session.
    pub session_id: Option<u64>,
    /// Server-side internal bot filler: no socket and no relay ticket behind it.
    pub is_internal_bot: bool,
    /// Ranked state needed to resume a search if an opponent leaves during preparation.
    pub ranked_rating: Option<f64>,
    pub ranked_search_started_at: Option<tokio::time::Instant>,
    /// Ranked score (`SeasonRating.score`) read at matchmaking join. Sets the
    /// animal-alias share of the lobby's ghosts. `None` when unrated/unavailable.
    pub league_score: Option<u16>,
}

pub struct ServerLobby {
    pub id: u64,
    /// Matchmaking = server-spawned auto-queue; Custom = public/private host rooms or rotation presets.
    pub kind: LobbyKind,
    /// Server-owned rotating preset; player-created Custom lobbies do not have one.
    pub rotation_preset_index: Option<usize>,
    pub title: Option<String>,
    pub auto_start_when_full: bool,
    /// Marks the short countdown started automatically when a Custom room fills.
    pub auto_start_countdown: bool,
    pub fill_internal_bots: bool,
    pub min_real_players: usize,
    pub is_private: bool,
    pub phase: LobbyPhase,
    /// Remaining seconds while CountingDown.
    pub countdown_secs: f32,
    /// Counts down while Active and there are zero external players in `players`.
    pub players: Vec<PlayerConnection>,
    pub ready_players: std::collections::HashSet<u16>,
    pub seed: u64,
    pub config: GameConfig,
    pub game_mode: String,
    /// Only set for Custom lobbies — the player_id of whoever created the lobby.
    pub host_player_id: Option<u16>,
    pub password: Option<String>,
    pub host_name: String,
    /// Identities (account id, or `name:<name>` fallback) banned from this lobby.
    pub banned: std::collections::HashSet<String>,
    /// Internal bot fill (fictional humans, ORGANIC entry — see
    /// `bot_fill/mod.rs` MENTAL MODEL: each ghost independently picks a random
    /// moment during the countdown. No mean, no drip, no perceptible rate —
    /// clusters and silences emerge from pure independence).
    /// `bot_fill_target`: total ghost count to reach (rolled once per lobby).
    /// `pending_bots`: reserved identities still waiting, as
    /// `(account_id, display_name, join_at_elapsed)` and sorted ASCENDING by
    /// `join_at_elapsed` (seconds into the countdown when this ghost shows up).
    pub bot_fill_target: Option<usize>,
    pub pending_bots: Vec<(String, String, f32)>,
    /// Seconds elapsed for public Custom ghost fill. These lobbies have no
    /// lobby countdown, so ghost arrival times use this clock.
    pub fill_elapsed_secs: f32,
}

/// Stable identity for ban tracking: prefer the account id, fall back to name.
fn ban_identity(database_account_id: &Option<String>, name: &str) -> String {
    database_account_id
        .clone()
        .unwrap_or_else(|| format!("name:{name}"))
}

/// Server-authoritative display-name normalization.  Names are presentation
/// data only; they are never used as the player's account identity.
pub fn normalize_player_name(input: &str) -> String {
    let name: String = input
        .trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(16)
        .collect();
    if name.is_empty() || !sow_data::name_policy::is_allowed(&name) {
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        sow_data::animal_alias((millis / 10_000) as usize, (millis % 10_000) as usize)
    } else {
        name
    }
}

impl ServerLobby {
    pub fn joinable(&self) -> bool {
        matches!(self.phase, LobbyPhase::Waiting | LobbyPhase::CountingDown)
    }
}

pub struct SpawnLobbyOpts {
    pub game_mode: String,
    pub kind: LobbyKind,
    pub is_private: bool,
    pub config_override: Option<GameConfig>,
    pub password: Option<String>,
    pub host_name: String,
}

struct RotatingPreset {
    title: String,
    config: GameConfig,
    fill_internal_bots: bool,
    min_real_players: usize,
}

fn rotating_preset(index: usize) -> Option<RotatingPreset> {
    if index >= ROTATING_PRESET_COUNT {
        return None;
    }
    let themed = ROTATING_MAP_THEMES.len() * ROTATING_SCENARIOS;
    let theme_index = index / ROTATING_SCENARIOS;
    let scenario_index = index % ROTATING_SCENARIOS;
    let (
        map_key,
        title,
        game_mode,
        max_players,
        bot_count,
        nation_count,
        bot_difficulty,
        team_count,
        fill_internal_bots,
        min_real_players,
        random_spawn,
    ) = if index < themed {
        let map_key = ROTATING_MAP_THEMES[theme_index];
        let map = crate::map_catalog::lookup(map_key)?;
        let tribes = map.num_land_tiles.div_ceil(1_500).max(24);
        let scenario = match scenario_index {
            0 => (
                "Open Frontier",
                "FFA",
                1_024,
                0,
                0,
                sow_core::game_config::BotDifficulty::Vanilla,
                2,
                true,
                1,
                true,
            ),
            1 => (
                "Tribal Uprising",
                "FFA",
                128,
                tribes,
                0,
                sow_core::game_config::BotDifficulty::Vanilla,
                2,
                true,
                1,
                true,
            ),
            2 => (
                "Four Fronts",
                "Teams",
                64,
                0,
                0,
                sow_core::game_config::BotDifficulty::Vanilla,
                4,
                true,
                1,
                true,
            ),
            3 => (
                "Hero Hunt",
                "Coop",
                8,
                0,
                8,
                sow_core::game_config::BotDifficulty::Vanilla,
                2,
                true,
                1,
                true,
            ),
            4 => (
                "Hero Siege",
                "Coop",
                8,
                0,
                16,
                sow_core::game_config::BotDifficulty::Terminator,
                2,
                true,
                1,
                true,
            ),
            _ => (
                "Tribal Defense",
                "Coop",
                12,
                tribes,
                12,
                sow_core::game_config::BotDifficulty::Vanilla,
                2,
                true,
                1,
                true,
            ),
        };
        (
            map_key,
            format!("{} — {}", scenario.0, map.display_name),
            scenario.1,
            scenario.2,
            scenario.3,
            scenario.4,
            scenario.5,
            scenario.6,
            scenario.7,
            scenario.8,
            scenario.9,
        )
    } else {
        let duel = index - themed;
        let map_key = ROTATING_DUEL_MAPS[duel % ROTATING_DUEL_MAPS.len()];
        let map = crate::map_catalog::lookup(map_key)?;
        let style = duel / ROTATING_DUEL_MAPS.len();
        let (title, game_mode, random_spawn) = match style {
            0 => ("Twin Crowns", "FFA", true),
            1 => ("Last Province", "FFA", false),
            2 => ("Rival Kings", "Teams", true),
            _ => ("Final Province", "Teams", false),
        };
        (
            map_key,
            format!("{title} — {}", map.display_name),
            game_mode,
            2,
            0,
            0,
            sow_core::game_config::BotDifficulty::Vanilla,
            2,
            true,
            1,
            random_spawn,
        )
    };

    let map = crate::map_catalog::lookup(map_key)?;
    let mut config = server_rules();
    config.map_name = map.key.clone();
    config.map_width = map.width;
    config.map_height = map.height;
    config.map_roster_preset = map.default_roster.clone();
    config.game_mode = game_mode.to_string();
    config.max_players = max_players;
    config.bot_count = bot_count;
    config.nation_count = nation_count;
    config.bot_difficulty = bot_difficulty;
    config.team_count = team_count;
    config.random_spawn = random_spawn;
    config.clamp_bot_counts();
    Some(RotatingPreset {
        title,
        config,
        fill_internal_bots,
        min_real_players,
    })
}

/// Build the server-owned ranked configuration without consuming a public playlist.
pub fn ranked_game_config(
    catalog: &[sow_core::map_file::MapCatalogEntry],
    rng: &mut impl rand::Rng,
) -> Result<GameConfig, &'static str> {
    const MAPS: [&str; 4] = ["oceania", "southeastasia", "northamerica", "world"];
    let maps: Vec<_> = MAPS
        .iter()
        .map(|key| catalog.iter().find(|entry| entry.key == *key))
        .collect::<Option<Vec<_>>>()
        .ok_or("ranked map pool is incomplete")?;
    let map = maps[rng.gen_range(0..maps.len())];
    let mut config = GameConfig {
        ranked_1v1: true,
        game_mode: "FFA".into(),
        max_players: 2,
        bot_count: map.num_land_tiles.div_ceil(600),
        nation_count: 0,
        map_name: map.key.clone(),
        map_width: map.width,
        map_height: map.height,
        ..server_rules()
    };
    normalize_map_roster(&mut config, Some(map));
    config.clamp_bot_counts();
    Ok(config)
}

pub struct RankedLobbyPlayer {
    pub name: String,
    pub clan_tag: String,
    pub leader: sow_core::player::Leader,
    pub skin_style: u8,
    pub account_id: String,
    pub tx: mpsc::Sender<Vec<u8>>,
    pub ip: String,
    pub session_id: Option<u64>,
    pub is_bot: bool,
    pub bot_iq: Option<u32>,
    pub ranked_rating: Option<f64>,
    pub ranked_search_started_at: Option<tokio::time::Instant>,
}

/// Construct the server-owned private ranked duel and move it straight to map loading.
pub fn spawn_ranked_lobby(
    games: &mut Vec<ServerLobby>,
    id: u64,
    participants: [RankedLobbyPlayer; 2],
) -> Result<u64, &'static str> {
    let mut rng = rand::thread_rng();
    let config = ranked_game_config(crate::map_catalog::entries(), &mut rng)?;
    let map_name = config.map_name.clone();
    let mut lobby = ServerLobby {
        id,
        kind: LobbyKind::Ranked1v1,
        rotation_preset_index: None,
        title: None,
        auto_start_when_full: false,
        auto_start_countdown: false,
        fill_internal_bots: true,
        min_real_players: 1,
        is_private: true,
        phase: LobbyPhase::Waiting,
        countdown_secs: 0.0,
        players: Vec::with_capacity(2),
        ready_players: std::collections::HashSet::new(),
        seed: 0,
        config,
        game_mode: "FFA".into(),
        host_player_id: None,
        password: None,
        host_name: String::new(),
        banned: std::collections::HashSet::new(),
        bot_fill_target: None,
        pending_bots: Vec::new(),
        fill_elapsed_secs: 0.0,
    };
    for (index, participant) in participants.into_iter().enumerate() {
        if participant.is_bot {
            let iq = participant.bot_iq.ok_or("ranked bot IQ missing")?;
            if !(60..=180).contains(&iq) {
                return Err("ranked bot IQ outside supported range");
            }
            lobby.config.ranked_bot_iq = Some(iq);
        }
        lobby.players.push(PlayerConnection {
            name: participant.name,
            clan_tag: participant.clan_tag,
            player_id: index as u16 + 1,
            tx: participant.tx,
            download_progress: if participant.is_bot { 100 } else { 0 },
            leader: participant.leader,
            random_leader: false,
            skin_style: participant.skin_style,
            database_account_id: Some(participant.account_id),
            team: None,
            ip: participant.ip,
            session_id: participant.session_id,
            is_internal_bot: participant.is_bot,
            ranked_rating: participant.ranked_rating,
            ranked_search_started_at: participant.ranked_search_started_at,
            league_score: None,
        });
    }
    start_match(&mut lobby);
    if lobby.players.len() != 2 || !lobby.config.ranked_1v1 || lobby.config.nation_count != 0 {
        return Err("ranked lobby configuration is invalid");
    }
    log::info!("[RANKED] created private 1v1 lobby {id} on {map_name}");
    games.push(lobby);
    Ok(id)
}

/// Only the settings exposed by the custom-lobby form cross this boundary.
/// Combat, rewards, the simulation clock and campaign rules remain server-owned.
/// Owner-edited rules file, inside the server jail. `./sow config` edits it over SSH.
const DEFAULT_CONFIG_PATH: &str = "/usr/local/etc/sow/config.json";

fn enforce_shared_game_speed(mut config: GameConfig) -> GameConfig {
    // The shared speed JSON is compiled into GameConfig defaults. Per-site
    // runtime configs may tune other rules, but cannot create PTR/prod drift.
    config.global_speed_multiplier = sow_core::game_config::NORMAL_GAME_SPEED;
    config
}

fn load_server_rules_from_path(path: &str) -> Result<Option<GameConfig>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{path}: {error}")),
    };
    GameConfig::with_overrides(&text)
        .map(enforce_shared_game_speed)
        .map(Some)
        .map_err(|error| format!("{path}: {error}"))
}

/// Validates any present server rules file at startup so a stale or malformed
/// config never falls back silently to `GameConfig::default()`.
pub fn validate_server_rules_at_boot() -> Result<(), String> {
    let path = std::env::var("SOW_CONFIG_PATH").unwrap_or_else(|_| DEFAULT_CONFIG_PATH.into());
    load_server_rules_from_path(&path).map(|_| ())
}

/// Rules for a new lobby: `GameConfig` defaults with the server config file on
/// top. Read at every lobby creation, so an edit applies to the next match
/// without a restart; running matches keep the rules they started with. A
/// missing file means defaults; a bad file keeps the last good rules.
fn server_rules() -> GameConfig {
    static LAST_GOOD: std::sync::Mutex<Option<GameConfig>> = std::sync::Mutex::new(None);
    let path = std::env::var("SOW_CONFIG_PATH").unwrap_or_else(|_| DEFAULT_CONFIG_PATH.into());
    let mut last_good = LAST_GOOD
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    match load_server_rules_from_path(&path) {
        Ok(None) => {
            *last_good = None;
            GameConfig::default()
        }
        Ok(Some(config)) => {
            *last_good = Some(config.clone());
            config
        }
        Err(error) => {
            log::error!("[config] {error}; keeping the last good rules");
            last_good.clone().unwrap_or_default()
        }
    }
}

fn custom_game_config(host: GameConfig) -> GameConfig {
    let mut config = GameConfig {
        map_name: host.map_name,
        map_roster_preset: host.map_roster_preset,
        game_mode: host.game_mode,
        max_players: host
            .max_players
            .clamp(2, sow_core::protocol::MAX_MATCH_PARTICIPANTS as u32),
        team_count: host
            .team_count
            .clamp(2, sow_core::protocol::Team::MAX_TEAMS),
        bot_count: host.bot_count,
        nation_count: host.nation_count,
        bot_difficulty: host.bot_difficulty,
        random_spawn: host.random_spawn,
        global_speed_multiplier: host.global_speed_multiplier,
        ..server_rules()
    };
    // Every team gets at least one seat.
    config.team_count = config
        .team_count
        .min(u8::try_from(config.max_players).unwrap_or(u8::MAX))
        .max(2);
    config.clamp_bot_counts();
    config
}

fn spawn_waiting_lobby(
    games: &mut Vec<ServerLobby>,
    next_id: &mut u64,
    opts: SpawnLobbyOpts,
) -> Result<u64, &'static str> {
    let game_mode = sow_core::game_config::canonical_game_mode(&opts.game_mode)
        .ok_or("Unsupported game mode")?
        .to_string();
    let kind = opts.kind;
    let is_private = opts.is_private;
    let config_override = opts.config_override;
    let password = opts.password;
    let host_name = opts.host_name;
    let id = *next_id;
    if !match_id_is_reserved(id) {
        return Err("match ID reservation exhausted");
    }
    *next_id = next_id.checked_add(1).ok_or("match ID space exhausted")?;
    let (mut config, map_entry) = if let Some(host) = config_override {
        let mut c = custom_game_config(host);
        // Resolve map dimensions from catalog when host provides a config.
        // Custom lobbies keep the host's population settings.
        let entry = crate::map_catalog::lookup(&c.map_name);
        if let Some(entry) = entry.as_ref() {
            c.map_width = entry.width;
            c.map_height = entry.height;
            c.map_name = entry.key.clone();
        }
        (c, entry)
    } else {
        // Matchmaking: draw the next map from the mode's weighted playlist.
        let mut c = server_rules();
        let pool = crate::map_catalog::entries();
        let playlist_mode = if kind == LobbyKind::RankedFFA {
            "RankedFFA"
        } else {
            &game_mode
        };
        let entry = crate::map_playlist::next_map_for_mode(playlist_mode, pool)
            .and_then(|key| crate::map_catalog::lookup(&key));
        if let Some(entry) = entry.as_ref() {
            c.map_name = entry.key.clone();
            c.map_width = entry.width;
            c.map_height = entry.height;
        } else {
            log::error!("spawn_waiting_lobby: no maps in catalog for lobby {}", id);
        }
        (c, entry)
    };

    normalize_map_roster(&mut config, map_entry.as_ref());

    config.game_mode = game_mode.to_string();
    config.ranked_ffa = kind == LobbyKind::RankedFFA;
    if kind != LobbyKind::Custom && !sow_core::game_config::is_coop_game_mode(&config.game_mode) {
        config.nation_count = 0;
    }

    if matches!(kind, LobbyKind::Matchmaking | LobbyKind::RankedFFA) {
        let mut rng = rand::thread_rng();
        let population = if kind == LobbyKind::RankedFFA {
            crate::matchmaking_population::roll_ranked_ffa(&mut rng)
        } else {
            crate::matchmaking_population::roll(map_entry.as_ref(), &game_mode, &mut rng)
        };
        config.max_players = population.max_players;
        config.bot_count = population.bot_count;
        config.nation_count = population.nation_count;
        config.team_count = population.team_count;
        config.clamp_bot_counts();
    }

    log::info!(
        "[LOBBY] Spawned lobby {} kind={:?} mode={} map={} private={}",
        id,
        kind,
        game_mode,
        config.map_name,
        is_private
    );

    let title = (kind == LobbyKind::Custom).then(|| {
        let map_title = map_entry
            .as_ref()
            .map(|entry| entry.display_name.as_str())
            .unwrap_or(config.map_name.as_str());
        let mode_title = match game_mode.as_str() {
            "FFA" => "Free for All",
            "Teams" => "Teams",
            "Coop" => "Co-op",
            _ => game_mode.as_str(),
        };
        format!("{mode_title} — {map_title}")
    });
    games.push(ServerLobby {
        id,
        kind,
        rotation_preset_index: None,
        title,
        auto_start_when_full: false,
        auto_start_countdown: false,
        fill_internal_bots: true,
        min_real_players: 1,
        is_private,
        phase: LobbyPhase::Waiting,
        countdown_secs: 0.0,
        players: Vec::new(),
        ready_players: std::collections::HashSet::new(),
        seed: 0,
        config,
        game_mode: game_mode.to_string(),
        host_player_id: None,
        password,
        host_name,
        banned: std::collections::HashSet::new(),
        bot_fill_target: None,
        pending_bots: Vec::new(),
        fill_elapsed_secs: 0.0,
    });
    Ok(id)
}

fn ensure_rotating_lobby_depth(games: &mut Vec<ServerLobby>, next_id: &mut u64) {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let mut target = ROTATING_LOBBY_TARGET.load(Ordering::Relaxed);
    if target == 0 || rng.gen_bool(1.0 / 600.0) {
        target = rng.gen_range(ROTATING_LOBBY_MIN..=ROTATING_LOBBY_MAX);
        ROTATING_LOBBY_TARGET.store(target, Ordering::Relaxed);
    }
    let is_open = |lobby: &ServerLobby| lobby.rotation_preset_index.is_some() && lobby.joinable();
    let mut open = games.iter().filter(|lobby| is_open(lobby)).count();
    // Above the target a room with no human in it quietly closes, one now and then.
    if open > target.max(ROTATING_LOBBY_MIN) && rng.gen_bool(1.0 / 40.0) {
        let empty: Vec<usize> = (0..games.len())
            .filter(|&i| {
                is_open(&games[i]) && games[i].players.iter().all(|player| player.is_internal_bot)
            })
            .collect();
        if !empty.is_empty() {
            games.remove(empty[rng.gen_range(0..empty.len())]);
            open -= 1;
        }
    }
    if open >= target {
        return;
    }
    // Under the floor it refills at once; above it rooms open one at a time, at random moments.
    let wanted = if open < ROTATING_LOBBY_MIN {
        ROTATING_LOBBY_MIN
    } else if rng.gen_bool(1.0 / 20.0) {
        open + 1
    } else {
        return;
    };

    let mut attempts = 0;
    while open < wanted && attempts < ROTATING_PRESET_COUNT {
        let sequence = ROTATING_PRESET_CURSOR.fetch_add(1, Ordering::SeqCst);
        let index = (sequence % ROTATING_PRESET_COUNT * ROTATING_PRESET_STRIDE)
            % ROTATING_PRESET_COUNT;
        attempts += 1;
        if games.iter().any(|lobby| {
            lobby.rotation_preset_index == Some(index) && lobby.phase != LobbyPhase::ReadyForRelay
        }) {
            continue;
        }
        let Some(preset) = rotating_preset(index) else {
            continue;
        };
        let mode = preset.config.game_mode.clone();
        let Ok(lobby_id) = spawn_waiting_lobby(
            games,
            next_id,
            SpawnLobbyOpts {
                game_mode: mode,
                kind: LobbyKind::Custom,
                is_private: false,
                config_override: Some(preset.config),
                password: None,
                host_name: String::new(),
            },
        ) else {
            continue;
        };
        if let Some(lobby) = games.iter_mut().find(|lobby| lobby.id == lobby_id) {
            lobby.rotation_preset_index = Some(index);
            lobby.title = Some(preset.title);
            lobby.auto_start_when_full = true;
            lobby.fill_internal_bots = preset.fill_internal_bots;
            lobby.min_real_players = preset.min_real_players;
            open += 1;
        }
    }
}

fn normalize_map_roster(
    config: &mut GameConfig,
    entry: Option<&sow_core::map_file::MapCatalogEntry>,
) {
    let Some(entry) = entry else {
        config.map_roster_preset = None;
        return;
    };
    if !entry
        .roster_presets
        .iter()
        .any(|preset| Some(preset.id.as_str()) == config.map_roster_preset.as_deref())
    {
        if config.map_roster_preset.is_some() {
            log::warn!(
                "Unknown roster preset {:?} for map {}; using its default",
                config.map_roster_preset,
                entry.key
            );
        }
        config.map_roster_preset = entry.default_roster.clone();
    }
}

/// Keep one quick-join beacon.
fn ensure_queue_depth(games: &mut Vec<ServerLobby>, next_id: &mut u64) {
    let has_joinable = games.iter().any(|g| {
        g.joinable()
            && g.kind == LobbyKind::Matchmaking
            && g.players.len() < g.config.max_players as usize
    });
    if !has_joinable {
        static ROTATION: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        const MODES: &[&str] = &["FFA", "Teams", "Coop"];
        let idx = ROTATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst) % MODES.len();
        let _ = spawn_waiting_lobby(
            games,
            next_id,
            SpawnLobbyOpts {
                game_mode: MODES[idx].to_string(),
                kind: LobbyKind::Matchmaking,
                is_private: false,
                config_override: None,
                password: None,
                host_name: String::new(),
            },
        );
    }
}

fn promote_countdown(games: &mut [ServerLobby], draining: bool) {
    // Custom lobbies remain host-started unless launch-on-full is enabled.

    // Pass 1: non-empty Matchmaking and Ranked FFA lobbies start their countdown.
    for g in games.iter_mut() {
        if matches!(g.phase, LobbyPhase::Waiting)
            && matches!(g.kind, LobbyKind::Matchmaking | LobbyKind::RankedFFA)
            && !g.players.is_empty()
        {
            g.phase = LobbyPhase::CountingDown;
            g.countdown_secs = LOBBY_COUNTDOWN_SECS;
            log::info!("[LOBBY] {} {:?}→CountingDown (has players)", g.id, g.kind);
        }
    }

    // Pass 2: promote each queue's empty waiting lobby to a beacon.
    if !draining {
        for kind in [LobbyKind::Matchmaking, LobbyKind::RankedFFA] {
            let has_beacon = games.iter().any(|g| {
                matches!(g.phase, LobbyPhase::CountingDown) && g.kind == kind && g.players.is_empty()
            });
            if !has_beacon
                && let Some(lobby) = games
                    .iter_mut()
                    .find(|g| matches!(g.phase, LobbyPhase::Waiting) && g.kind == kind)
            {
                lobby.phase = LobbyPhase::CountingDown;
                lobby.countdown_secs = LOBBY_COUNTDOWN_SECS;
                log::info!(
                    "[LOBBY] {} {:?}→CountingDown ({} beacon)",
                    lobby.id,
                    kind,
                    lobby.game_mode
                );
            }
        }
    }

    // Pass 3: drip fictional humans into Matchmaking lobbies.
    // Ghost players (is_internal_bot=true) — each client's engine auto-plays them
    // via execute_ai_think. Zero sockets, zero relay overhead.
    crate::bot_fill::inject_internal_bots(games);
    for lobby in games
        .iter_mut()
        .filter(|lobby| {
            lobby.kind == LobbyKind::Custom
                && lobby.auto_start_when_full
                && matches!(lobby.phase, LobbyPhase::Waiting | LobbyPhase::CountingDown)
        })
    {
        let real_players = lobby
            .players
            .iter()
            .filter(|player| !player.is_internal_bot)
            .count();
        let rotating_preset = lobby.rotation_preset_index.is_some();
        let is_full = lobby.players.len() >= lobby.config.max_players as usize;
        // Server-owned rotations cycle full Ghost rosters without waiting for
        // a human; Loading drops them before relay creation if none joined.
        if (real_players >= lobby.min_real_players || rotating_preset) && is_full {
            if lobby.phase == LobbyPhase::Waiting {
                lobby.phase = LobbyPhase::CountingDown;
                lobby.countdown_secs = CUSTOM_START_COUNTDOWN_SECS;
                lobby.auto_start_countdown = true;
            }
        } else if lobby.phase == LobbyPhase::CountingDown && lobby.auto_start_countdown {
            lobby.phase = LobbyPhase::Waiting;
            lobby.countdown_secs = 0.0;
            lobby.auto_start_countdown = false;
        }
    }
    for lobby in games.iter_mut().filter(|lobby| {
        lobby.kind == LobbyKind::RankedFFA
            && lobby.phase == LobbyPhase::CountingDown
            && lobby.players.len() >= lobby.config.max_players as usize
    }) {
        lobby.countdown_secs = 0.0;
    }
}

/// Returns the active server-spawned queue lobby regardless of its rotating mode.
/// Quick Match must follow the queue rotation instead of forcing every player into FFA.
fn primary_matchmaking_lobby_id(games: &[ServerLobby]) -> Option<u64> {
    games
        .iter()
        .filter(|g| {
            g.joinable()
                && g.kind == LobbyKind::Matchmaking
                && g.players.len() < g.config.max_players as usize
        })
        .min_by_key(|g| g.id)
        .map(|g| g.id)
}

/// A ranked search uses a monotonic timestamp and a server-owned skill rating.
#[derive(Clone, Debug)]
pub struct RankedSearch {
    pub account_id: String,
    pub rating: f64,
    pub entered_at: std::time::Instant,
}

/// Select the oldest search that has a compatible human opponent, then its
/// closest opponent. The longer-waiting search's window decides, so a newcomer
/// can join a player who already earned a wider rating window.
pub fn ranked_human_pair(
    searches: &[RankedSearch],
    now: std::time::Instant,
) -> Option<(usize, usize)> {
    let window = |search: &RankedSearch| {
        let seconds = now.saturating_duration_since(search.entered_at).as_secs();
        100.0 * (seconds + 1).min(3) as f64
    };
    let mut order: Vec<usize> = (0..searches.len()).collect();
    order.sort_by_key(|&i| (searches[i].entered_at, i));
    for &i in &order {
        let a = &searches[i];
        if !a.rating.is_finite() {
            continue;
        }
        let candidate = order
            .iter()
            .copied()
            .filter(|&j| {
                let b = &searches[j];
                let difference = (a.rating - b.rating).abs();
                i != j
                    && a.account_id != b.account_id
                    && b.rating.is_finite()
                    && difference <= window(a).max(window(b))
            })
            .min_by(|&left, &right| {
                (a.rating - searches[left].rating)
                    .abs()
                    .total_cmp(&(a.rating - searches[right].rating).abs())
                    .then_with(|| searches[left].entered_at.cmp(&searches[right].entered_at))
                    .then_with(|| left.cmp(&right))
            });
        if let Some(j) = candidate {
            return Some((i, j));
        }
    }
    None
}

fn resolve_join_target(
    requested: Option<u64>,
    games: &[ServerLobby],
    allow_ranked_ffa: bool,
) -> Option<u64> {
    if let Some(id) = requested {
        if games.iter().any(|g| {
            g.id == id
                && g.kind != LobbyKind::Ranked1v1
                && (allow_ranked_ffa || g.kind != LobbyKind::RankedFFA)
                && g.joinable()
                && g.players.len() < g.config.max_players as usize
        }) {
            return Some(id);
        }
        return None;
    }
    primary_matchmaking_lobby_id(games)
}

fn resolve_or_spawn_matchmaking_lobby(
    games: &mut Vec<ServerLobby>,
    next_id: &mut u64,
) -> Result<u64, &'static str> {
    if let Some(id) = resolve_join_target(None, games, false) {
        return Ok(id);
    }

    log::info!("[JOIN] No Matchmaking lobby available, spawning one");
    spawn_waiting_lobby(
        games,
        next_id,
        SpawnLobbyOpts {
            game_mode: "FFA".to_string(),
            kind: LobbyKind::Matchmaking,
            is_private: false,
            config_override: None,
            password: None,
            host_name: String::new(),
        },
    )
}

/// Reuse the public FFA map and lobby pipeline while keeping Ranked FFA out of
/// the rotating public queue.
pub fn resolve_or_spawn_ranked_ffa_lobby(
    games: &mut Vec<ServerLobby>,
    next_id: &mut u64,
) -> Result<u64, &'static str> {
    if let Some(lobby) = games.iter().find(|lobby| {
        lobby.kind == LobbyKind::RankedFFA
            && lobby.joinable()
            && lobby.players.len() < lobby.config.max_players as usize
    }) {
        return Ok(lobby.id);
    }

    spawn_waiting_lobby(
        games,
        next_id,
        SpawnLobbyOpts {
            game_mode: "FFA".to_string(),
            kind: LobbyKind::RankedFFA,
            is_private: true,
            config_override: None,
            password: None,
            host_name: String::new(),
        },
    )
}

/// Join the server-owned Ranked FFA queue without accepting a client-chosen
/// lobby or configuration.
pub fn join_ranked_ffa_player(
    games: &mut Vec<ServerLobby>,
    next_id: &mut u64,
    mut opts: JoinPlayerOpts,
) -> Result<(u64, u16, String, bool), String> {
    if opts.target_lobby_id.is_some() || opts.host_private || opts.host_config.is_some() {
        return Err("INVALID_RANKED_REQUEST".to_string());
    }
    let lobby_id = resolve_or_spawn_ranked_ffa_lobby(games, next_id).map_err(str::to_owned)?;
    opts.target_lobby_id = Some(lobby_id);
    join_player_inner(games, next_id, opts, true)
}

pub struct JoinPlayerOpts {
    pub name: String,
    pub clan_tag: String,
    pub leader: sow_core::player::Leader,
    pub random_leader: bool,
    pub skin_style: u8,
    pub client_tx: mpsc::Sender<Vec<u8>>,
    pub target_lobby_id: Option<u64>,
    pub target_is_retired_matchmaking: bool,
    pub host_private: bool,
    pub database_account_id: Option<String>,
    pub host_config: Option<Box<GameConfig>>,
    pub password: Option<String>,
    pub ip: String,
    pub session_id: Option<u64>,
    pub league_score: Option<u16>,
}

pub fn join_player(
    games: &mut Vec<ServerLobby>,
    next_id: &mut u64,
    opts: JoinPlayerOpts,
) -> Result<(u64, u16, String, bool), String> {
    join_player_inner(games, next_id, opts, false)
}

fn join_player_inner(
    games: &mut Vec<ServerLobby>,
    next_id: &mut u64,
    opts: JoinPlayerOpts,
    allow_ranked_ffa: bool,
) -> Result<(u64, u16, String, bool), String> {
    let name = normalize_player_name(&opts.name);
    let clan_tag = opts.clan_tag;
    let skin_style = opts.skin_style;
    let leader = opts.leader;
    let random_leader = opts.random_leader;
    let client_tx = opts.client_tx;
    let target_lobby_id = opts.target_lobby_id;
    let host_private = opts.host_private;
    let database_account_id = opts.database_account_id;
    let mut host_config = opts.host_config;
    let league_score = opts.league_score;
    if let Some(config) = host_config.as_mut() {
        let Some(mode) = sow_core::game_config::canonical_game_mode(&config.game_mode) else {
            return Err("Unsupported custom game mode".to_string());
        };
        config.game_mode = mode.to_string();
    }
    if !leader.is_enabled() {
        return Err("Selected hero is unavailable".to_string());
    }
    if host_config.as_ref().is_some_and(|config| {
        !sow_core::game_config::is_supported_game_speed(config.global_speed_multiplier)
    }) {
        return Err("Unsupported custom game speed".to_string());
    }
    if host_config.as_ref().is_some_and(|config| {
        config
            .scripted_spawns
            .iter()
            .any(|spawn| !spawn.leader.is_enabled())
    }) {
        return Err("Custom games cannot spawn a disabled hero".to_string());
    }
    let password = opts.password;
    let ip = opts.ip;
    let session_id = opts.session_id;
    let mut is_new_host = false;
    let lobby_id = if host_private {
        if target_lobby_id.is_some() {
            log::warn!(
                "[JOIN] {} tried to host private room with a target_lobby_id set — rejected",
                name
            );
            return Err("Cannot host private room with a target lobby".to_string());
        }
        let game_mode = host_config
            .as_ref()
            .map(|c| c.game_mode.clone())
            .unwrap_or_else(|| "FFA".to_string());
        log::info!(
            "[JOIN] {} creating private Custom lobby mode={}",
            name,
            game_mode
        );
        spawn_waiting_lobby(
            games,
            next_id,
            SpawnLobbyOpts {
                game_mode,
                kind: LobbyKind::Custom,
                is_private: true,
                config_override: host_config.map(|c| *c),
                password: password.clone(),
                host_name: name.clone(),
            },
        )
        .map_err(str::to_owned)?;
        is_new_host = true;
        games.last().unwrap().id
    } else if host_config.is_some() && target_lobby_id.is_none() {
        // Host-created public Custom lobby
        let config = host_config.unwrap();
        let game_mode = config.game_mode.clone();
        log::info!(
            "[JOIN] {} creating public Custom lobby mode={}",
            name,
            game_mode
        );
        spawn_waiting_lobby(
            games,
            next_id,
            SpawnLobbyOpts {
                game_mode,
                kind: LobbyKind::Custom,
                is_private: false,
                config_override: Some(*config),
                password: password.clone(),
                host_name: name.clone(),
            },
        )
        .map_err(str::to_owned)?;
        is_new_host = true;
        games.last().unwrap().id
    } else if let Some(req) = target_lobby_id {
        match resolve_join_target(Some(req), games, allow_ranked_ffa) {
            Some(id) => id,
            None if opts.target_is_retired_matchmaking
                || games
                    .iter()
                    .any(|g| g.id == req && g.kind == LobbyKind::Matchmaking) =>
            {
                log::info!(
                    "[JOIN] Requested Matchmaking lobby {} is no longer joinable for {}; falling back",
                    req,
                    name
                );
                resolve_or_spawn_matchmaking_lobby(games, next_id).map_err(str::to_owned)?
            }
            None => {
                log::warn!(
                    "[JOIN] Requested lobby {} unavailable — rejecting join from {}",
                    req,
                    name
                );
                return Err("Lobby is not accepting joins".to_string());
            }
        }
    } else {
        resolve_or_spawn_matchmaking_lobby(games, next_id).map_err(str::to_owned)?
    };

    let lobby = games
        .iter_mut()
        .find(|g| g.id == lobby_id)
        .ok_or_else(|| "Lobby not found".to_string())?;

    if !lobby.joinable() {
        log::warn!(
            "[JOIN] {} tried to join lobby {} which is no longer joinable (phase={:?})",
            name,
            lobby_id,
            lobby.phase
        );
        return Err("Lobby is not accepting joins".to_string());
    }
    if lobby
        .banned
        .contains(&ban_identity(&database_account_id, &name))
    {
        log::warn!(
            "[JOIN] {} is banned from lobby {} — rejected",
            name,
            lobby_id
        );
        return Err("BANNED".to_string());
    }
    if let Some(ref lobby_pw) = lobby.password.clone()
        && password.as_deref() != Some(lobby_pw.as_str())
    {
        log::warn!("[JOIN] {} gave wrong password for lobby {}", name, lobby_id);
        return Err("Wrong password".to_string());
    }
    let max = lobby.config.max_players as usize;

    // Reconnect matches by stable account id ONLY — never by display name.
    // Names are mutable presentation data and may collide; both sides must
    // carry a real Some(account_id), otherwise the player joins fresh.
    if let Some(existing_idx) = lobby.players.iter().position(|p| {
        matches!(
            (&p.database_account_id, &database_account_id),
            (Some(a), Some(b)) if a == b
        )
    }) {
        log::info!(
            "Player {} already in lobby {}, updating connection (reconnect)",
            name,
            lobby_id
        );
        let first_player_id = lobby.players.first().map(|first| first.player_id);
        let p = &mut lobby.players[existing_idx];
        p.tx = client_tx;
        p.session_id = session_id;
        p.clan_tag = clan_tag;
        if p.leader.is_enabled() && !(random_leader && p.random_leader) {
            p.leader = leader;
        }
        p.random_leader = random_leader;
        if Some(p.player_id) == first_player_id {
            lobby.config.player_leader = p.leader;
        }
        p.ip = ip;
        let pid = p.player_id;
        return Ok((
            lobby_id,
            pid,
            lobby.config.map_name.clone(),
            lobby.is_private,
        ));
    }

    if lobby.players.len() >= max {
        log::warn!(
            "[JOIN] {} tried to join lobby {} but it is full ({}/{})",
            name,
            lobby_id,
            lobby.players.len(),
            max
        );
        return Err("Lobby is full".to_string());
    }

    // (Map is strictly server-assigned)

    let player_id = lobby
        .players
        .iter()
        .map(|p| p.player_id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);

    if lobby.players.is_empty() {
        lobby.config.player_leader = leader;
    }

    // Teams mode: drop the joiner into the team with the fewest players (first
    // team on a tie). Co-op: every human joins Red (Bot Heroes are Blue,
    // spawned engine-side).
    let team = if sow_core::game_config::is_coop_game_mode(&lobby.game_mode) {
        Some(Team::RED)
    } else if lobby.game_mode == "Teams" {
        Some(Team::smallest(
            lobby.config.team_count,
            lobby.players.iter().filter_map(|p| p.team),
        ))
    } else {
        None
    };

    lobby.players.push(PlayerConnection {
        name,
        clan_tag,
        player_id,
        tx: client_tx,
        download_progress: 0,
        leader,
        random_leader,
        skin_style,
        database_account_id,
        team,
        ip,
        session_id,
        is_internal_bot: false,
        ranked_rating: None,
        ranked_search_started_at: None,
        league_score,
    });

    if is_new_host {
        lobby.host_player_id = Some(player_id);
    }

    log::info!("Player {} joined lobby {}", player_id, lobby_id);
    Ok((
        lobby_id,
        player_id,
        lobby.config.map_name.clone(),
        lobby.is_private,
    ))
}

pub fn leave_player(games: &mut [ServerLobby], lobby_id: u64, player_id: u16) {
    if let Some(lobby) = games.iter_mut().find(|g| g.id == lobby_id) {
        let before = lobby.players.len();
        lobby.players.retain(|p| p.player_id != player_id);
        lobby.ready_players.remove(&player_id);
        if before != lobby.players.len() {
            log::info!("Player {} left lobby {}", player_id, lobby_id);
            if lobby.kind == LobbyKind::RankedFFA
                && lobby.phase == LobbyPhase::Loading
                && lobby.players.iter().any(|player| !player.is_internal_bot)
                && lobby.players.len()
                    < crate::matchmaking_population::MIN_RANKED_FFA_PARTICIPANTS as usize
            {
                // Preparation had already started but the departure invalidated
                // the minimum roster. Reopen the normal countdown; its standard
                // scattered Ghost fill replaces the missing seat before relay.
                lobby.phase = LobbyPhase::CountingDown;
                lobby.countdown_secs = LOBBY_COUNTDOWN_SECS;
            }
            // Lobbies in ReadyForRelay don't care, they are about to be dropped.
        }
    }
}

/// Serialize a `LobbyClosed` envelope for a lobby/reason, or `None` on failure.
fn lobby_closed_json(lobby_id: u64, reason: &str) -> Option<Vec<u8>> {
    let msg = sow_core::protocol::ServerLobbyClosedMessage {
        lobby_id,
        reason: reason.to_string(),
    };
    match bincode::serialize(&sow_core::protocol::ServerMessage::LobbyClosed(msg)) {
        Ok(json) => Some(json),
        Err(e) => {
            log::error!("[LOBBY] Failed to serialize LobbyClosed for {lobby_id}: {e}");
            None
        }
    }
}

/// Push a `LobbyClosed` to every member — used when the host abandons the lobby.
pub fn notify_lobby_closed(lobby: &ServerLobby, reason: &str) {
    if let Some(json) = lobby_closed_json(lobby.id, reason) {
        for p in &lobby.players {
            let _ = p.tx.try_send(json.clone());
        }
    }
}

/// True when `player_id` leaving should drop the whole Custom lobby: they are the
/// host and the match has not yet been handed off to the relay (poka-yoke — never
/// strand the remaining members behind a vanished host).
pub fn is_host_teardown(games: &[ServerLobby], lobby_id: u64, player_id: u16) -> bool {
    games.iter().any(|g| {
        g.id == lobby_id
            && g.kind == LobbyKind::Custom
            && g.host_player_id == Some(player_id)
            && g.phase != LobbyPhase::ReadyForRelay
    })
}

/// Host-initiated removal of a single player from a Custom lobby. When `ban` is set
/// the player's identity is recorded so they cannot rejoin this lobby. The target is
/// notified with a `LobbyClosed` (reason `KICKED`/`BANNED`) and the roster re-synced.
pub fn kick_player(
    games: &mut [ServerLobby],
    lobby_id: u64,
    requester_id: u16,
    target_id: u16,
    ban: bool,
) {
    let Some(lobby) = games.iter_mut().find(|g| g.id == lobby_id) else {
        return;
    };
    if lobby.kind != LobbyKind::Custom || lobby.host_player_id != Some(requester_id) {
        log::warn!(
            "[KICK] Player {requester_id} is not host of Custom lobby {lobby_id} — rejected"
        );
        return;
    }
    if target_id == requester_id {
        log::warn!("[KICK] Host {requester_id} tried to kick themselves from {lobby_id} — ignored");
        return;
    }
    let Some(target) = lobby.players.iter().find(|p| p.player_id == target_id) else {
        return;
    };
    if ban {
        let identity = ban_identity(&target.database_account_id, &target.name);
        lobby.banned.insert(identity);
    }
    let reason = if ban { "BANNED" } else { "KICKED" };
    if let Some(json) = lobby_closed_json(lobby_id, reason) {
        let _ = target.tx.try_send(json);
    }
    lobby.players.retain(|p| p.player_id != target_id);
    lobby.ready_players.remove(&target_id);
    log::info!("[KICK] Host {requester_id} {reason} player {target_id} from lobby {lobby_id}");
    sync_host_lobby_to_members(lobby);
}

/// Host toggles a player's team (Red↔Blue) in a Teams Custom lobby, then re-syncs
/// the roster so everyone sees the new assignment.
pub fn set_player_team(
    games: &mut [ServerLobby],
    lobby_id: u64,
    requester_id: u16,
    target_id: u16,
) {
    let Some(lobby) = games.iter_mut().find(|g| g.id == lobby_id) else {
        return;
    };
    if lobby.kind != LobbyKind::Custom || lobby.host_player_id != Some(requester_id) {
        log::warn!(
            "[TEAM] Player {requester_id} is not host of Custom lobby {lobby_id} — rejected"
        );
        return;
    }
    if lobby.game_mode != "Teams" {
        log::warn!(
            "[TEAM] Lobby {lobby_id} mode '{}' is not host-toggleable Teams — ignored",
            lobby.game_mode
        );
        return;
    }
    if let Some(target) = lobby.players.iter_mut().find(|p| p.player_id == target_id) {
        target.team = Some(
            target
                .team
                .map_or(Team::RED, |team| team.next_team(lobby.config.team_count)),
        );
        log::info!(
            "[TEAM] Host {requester_id} moved player {target_id} to {:?} in lobby {lobby_id}",
            target.team
        );
    }
    sync_host_lobby_to_members(lobby);
}

fn start_match(lobby: &mut ServerLobby) {
    lobby.phase = LobbyPhase::Loading;
    lobby.seed = rand::random();

    if let Some(entry) = crate::map_catalog::lookup(&lobby.config.map_name) {
        lobby.config.map_width = entry.width;
        lobby.config.map_height = entry.height;
        lobby.config.map_name = entry.key.clone();
        normalize_map_roster(&mut lobby.config, Some(&entry));
    } else {
        normalize_map_roster(&mut lobby.config, None);
        log::error!(
            "Unknown map '{}' in catalog; using config defaults",
            lobby.config.map_name
        );
    }

    // Ranked FFA ghosts play at the humans' league; without a rated human they use the mix.
    if lobby.kind == LobbyKind::RankedFFA {
        lobby.config.ranked_bot_iq =
            crate::bot_fill::live_league_score(&lobby.players).map(crate::bot_fill::league_ghost_iq);
    }

    // We no longer build map state or SowEngine here. That is handled by sow-relay.

    lobby.countdown_secs = 0.0;
    lobby.auto_start_countdown = false;
    lobby.phase = LobbyPhase::Loading;

    log::info!(
        "Lobby {} is Loading (seed {}, roster={} external={} internal_bots={})",
        lobby.id,
        lobby.seed,
        lobby.players.len(),
        lobby.players.iter().filter(|p| !p.is_internal_bot).count(),
        lobby.players.iter().filter(|p| p.is_internal_bot).count()
    );
}

pub fn force_start(games: &mut [ServerLobby], lobby_id: u64, player_id: u16) {
    let Some(lobby) = games.iter_mut().find(|g| g.id == lobby_id) else {
        log::warn!(
            "[FORCE_START] Lobby {} not found (player_id={})",
            lobby_id,
            player_id
        );
        return;
    };
    if lobby.kind != LobbyKind::Custom {
        log::warn!(
            "[FORCE_START] Player {} tried to force-start Matchmaking lobby {} — ignored",
            player_id,
            lobby_id
        );
        return;
    }
    if lobby.host_player_id != Some(player_id) {
        log::warn!(
            "[FORCE_START] Player {} is not host of lobby {} (host={:?}) — rejected",
            player_id,
            lobby_id,
            lobby.host_player_id
        );
        return;
    }
    if lobby.players.is_empty() {
        log::warn!(
            "[FORCE_START] Host {} tried to start empty lobby {} — ignored",
            player_id,
            lobby_id
        );
        return;
    }
    match lobby.phase {
        LobbyPhase::Waiting => {
            lobby.phase = LobbyPhase::CountingDown;
            lobby.countdown_secs = CUSTOM_START_COUNTDOWN_SECS;
            lobby.auto_start_countdown = false;
            log::info!(
                "[FORCE_START] Lobby {} started by host {} ({} players)",
                lobby_id,
                player_id,
                lobby.players.len()
            );
        }
        LobbyPhase::CountingDown if lobby.countdown_secs > CUSTOM_START_COUNTDOWN_SECS => {
            lobby.countdown_secs = CUSTOM_START_COUNTDOWN_SECS;
            lobby.auto_start_countdown = false;
            log::info!(
                "[FORCE_START] Lobby {} countdown snapped to 3s by host {}",
                lobby_id,
                player_id
            );
        }
        other => {
            log::info!(
                "[FORCE_START] Lobby {} already in phase {:?}, no-op",
                lobby_id,
                other
            );
        }
    }
}

pub fn set_custom_lobby_auto_start_when_full(
    games: &mut [ServerLobby],
    lobby_id: u64,
    player_id: u16,
    enabled: bool,
) {
    let Some(lobby) = games.iter_mut().find(|lobby| lobby.id == lobby_id) else {
        return;
    };
    if lobby.kind != LobbyKind::Custom || lobby.host_player_id != Some(player_id) {
        log::warn!(
            "[AUTO_START] Player {player_id} is not host of Custom lobby {lobby_id} — ignored"
        );
        return;
    }
    lobby.auto_start_when_full = enabled;
    if !enabled && lobby.auto_start_countdown {
        lobby.phase = LobbyPhase::Waiting;
        lobby.countdown_secs = 0.0;
        lobby.auto_start_countdown = false;
    }
    log::info!("[AUTO_START] Custom lobby {lobby_id} launch-on-full={enabled}");
}

pub fn master_tick(
    games: &mut Vec<ServerLobby>,
    next_id: &mut u64,
    retired_matchmaking_ids: &mut HashSet<u64>,
    draining: bool,
) {
    if draining {
        // Retired generations keep only human lobbies after the route map flips.
        games.retain(|lobby| lobby.players.iter().any(|player| !player.is_internal_bot));
    } else {
        ensure_queue_depth(games, next_id);
        if let Err(error) = resolve_or_spawn_ranked_ffa_lobby(games, next_id) {
            log::error!("[RANKED_FFA] queue lobby unavailable: {error}");
        }
    }
    promote_countdown(games, draining);

    for lobby in games.iter() {
        sync_host_lobby_to_members(lobby);
    }

    let mut i = 0;
    while i < games.len() {
        let remove = {
            let lobby = &mut games[i];
            match lobby.phase {
                LobbyPhase::Waiting => false,
                LobbyPhase::CountingDown => {
                    lobby.countdown_secs -= TICK_SECS;
                    if lobby.countdown_secs > 0.0 {
                        false
                    } else if lobby.rotation_preset_index.is_some()
                        && lobby.players.iter().all(|p| p.is_internal_bot)
                    {
                        // The visible countdown ended without a network player.
                        // Refill the slot below without preparing a match.
                        true
                    } else {
                        if lobby.kind == LobbyKind::RankedFFA
                            && lobby.players.len()
                                < crate::matchmaking_population::MIN_RANKED_FFA_PARTICIPANTS
                                    as usize
                        {
                            // Never launch a ranked FFA below its advertised minimum.
                            // Keep the queue alive so a later join or Ghost refill can
                            // satisfy it before handing the roster to the relay.
                            lobby.countdown_secs = TICK_SECS;
                            log::warn!(
                                "[RANKED_FFA] Lobby {} held before launch at {}/{} participants",
                                lobby.id,
                                lobby.players.len(),
                                crate::matchmaking_population::MIN_RANKED_FFA_PARTICIPANTS
                            );
                        } else {
                            start_match(lobby);
                            if lobby.kind == LobbyKind::Matchmaking {
                                retired_matchmaking_ids.insert(lobby.id);
                            }
                        }
                        false
                    }
                }
                LobbyPhase::Loading => {
                    lobby.countdown_secs -= TICK_SECS;

                    let sync_msg = sow_core::protocol::ServerSyncStateMessage {
                        time_remaining: lobby.countdown_secs.max(0.0),
                        players: lobby_roster(lobby),
                        is_starting: true,
                    };
                    match bincode::serialize(&sow_core::protocol::ServerMessage::SyncState(
                        sync_msg,
                    )) {
                        Ok(sync_json) => {
                            for p in lobby.players.iter().filter(|p| !p.is_internal_bot) {
                                if let Err(e) = p.tx.try_send(sync_json.clone()) {
                                    log::debug!(
                                        "[LOADING] SyncState send failed for player {} in lobby {}: {}",
                                        p.player_id,
                                        lobby.id,
                                        e
                                    );
                                }
                            }
                        }
                        Err(e) => {
                            log::error!(
                                "[LOADING] Failed to serialize SyncState for lobby {}: {}",
                                lobby.id,
                                e
                            );
                        }
                    }

                    if lobby.countdown_secs <= 0.0 {
                        let has_external_players = lobby.players.iter().any(|p| !p.is_internal_bot);
                        if !has_external_players {
                            log::warn!(
                                "[SERVER ORCHESTRATOR] Lobby {} aborted relay spawn: no external players remain.",
                                lobby.id
                            );
                            // No external players left — drop the lobby so it doesn't waste a relay worker.
                            true
                        } else {
                            let external_players =
                                lobby.players.iter().filter(|p| !p.is_internal_bot).count();
                            log::info!(
                                "[SERVER ORCHESTRATOR] Lobby {} marked ReadyForRelay with {} external players ({} total roster).",
                                lobby.id,
                                external_players,
                                lobby.players.len()
                            );
                            lobby.phase = LobbyPhase::ReadyForRelay;
                            false
                        }
                    } else {
                        false
                    }
                }
                LobbyPhase::ReadyForRelay => {
                    // Handled async by the orchestrator main loop
                    false
                }
            }
        };

        if remove {
            games.remove(i);
            if !draining {
                ensure_queue_depth(games, next_id);
            }
            continue;
        }
        i += 1;
    }
    if !draining {
        ensure_rotating_lobby_depth(games, next_id);
    }
}

pub fn lobby_to_info(g: &ServerLobby) -> LobbyInfo {
    lobby_info(g, lobby_roster(g))
}

fn lobby_roster(g: &ServerLobby) -> Vec<sow_core::protocol::LobbyPlayerSyncState> {
    g.players
        .iter()
        .map(|p| sow_core::protocol::LobbyPlayerSyncState {
            name: p.name.clone(),
            is_ready: g.ready_players.contains(&p.player_id),
            download_progress: p.download_progress,
            leader: (!p.random_leader).then_some(p.leader),
            player_id: p.player_id,
            team: p.team,
        })
        .collect()
}

fn lobby_info(g: &ServerLobby, players: Vec<sow_core::protocol::LobbyPlayerSyncState>) -> LobbyInfo {
    LobbyInfo {
        id: g.id,
        kind: g.kind,
        num_players: g.players.len() as u32,
        max_players: g.config.max_players,
        is_counting_down: matches!(g.phase, LobbyPhase::CountingDown),
        timer_secs: if matches!(g.phase, LobbyPhase::CountingDown) {
            g.countdown_secs.max(0.0)
        } else {
            0.0
        },
        map_name: g.config.map_name.clone(),
        game_mode: g.game_mode.clone(),
        players,
        has_password: g.password.is_some(),
        host_name: g.host_name.clone(),
        bot_count: g.config.bot_count,
        nation_count: g.config.nation_count,
        global_speed_multiplier: g.config.global_speed_multiplier,
        bot_difficulty: g.config.bot_difficulty,
        title: g.title.clone(),
    }
}

/// All joinable lobbies (Matchmaking or Custom) push roster/timer updates to all members.
/// Called every tick so all players see joiners and countdown in real time.
pub fn sync_host_lobby_to_members(lobby: &ServerLobby) {
    if !lobby.joinable() || lobby.players.iter().all(|p| p.is_internal_bot) {
        return;
    }
    let time_remaining = if matches!(lobby.phase, LobbyPhase::CountingDown) {
        lobby.countdown_secs.max(0.0)
    } else {
        0.0
    };
    let sync_msg = sow_core::protocol::ServerSyncStateMessage {
        time_remaining,
        players: lobby_roster(lobby),
        is_starting: false,
    };
    match bincode::serialize(&sow_core::protocol::ServerMessage::SyncState(sync_msg)) {
        Ok(sync_json) => {
            for p in lobby.players.iter().filter(|p| !p.is_internal_bot) {
                if let Err(e) = p.tx.try_send(sync_json.clone()) {
                    log::debug!(
                        "[SYNC] Failed to send SyncState to player {} in lobby {}: {}",
                        p.player_id,
                        lobby.id,
                        e
                    );
                }
            }
        }
        Err(e) => {
            log::error!(
                "[SYNC] Failed to serialize SyncState for lobby {}: {}",
                lobby.id,
                e
            );
        }
    }
}

pub fn build_lobby_broadcast(games: &[ServerLobby]) -> Vec<LobbyInfo> {
    // Matchmaking lobbies → always broadcast (main menu quick-join).
    // Custom public lobbies → broadcast (Game Browser).
    // Custom private lobbies → NEVER broadcast (code/invite only).
    let mut infos: Vec<LobbyInfo> = games
        .iter()
        .filter(|g| {
            g.joinable()
                && match g.kind {
                    LobbyKind::Matchmaking => g.players.len() < g.config.max_players as usize,
                    LobbyKind::Custom => {
                        !g.is_private
                            && (g.players.len() < g.config.max_players as usize
                                || g.phase == LobbyPhase::CountingDown)
                    }
                    LobbyKind::Ranked1v1 | LobbyKind::RankedFFA => false,
                }
        })
        .map(|lobby| {
            if lobby.rotation_preset_index.is_some() {
                // Cards show the live count. Only lobby members need the full roster.
                lobby_info(lobby, Vec::new())
            } else {
                lobby_to_info(lobby)
            }
        })
        .collect();
    infos.sort_by_key(|l| l.id);
    infos
}

#[cfg(test)]
mod name_tests {
    #[test]
    fn disabled_hero_cannot_join_a_new_lobby() {
        let Some(disabled) = Leader::all_known().find(|leader| !leader.is_enabled()) else {
            return;
        };
        let mut options = join_options(None, channel_sender());
        options.leader = disabled;
        let mut games = Vec::new();
        let mut next_id = 1;

        assert_eq!(
            join_player(&mut games, &mut next_id, options).unwrap_err(),
            "Selected hero is unavailable"
        );
        assert!(games.is_empty());
    }

    #[test]
    fn ranked_pair_uses_the_longer_wait_window_and_oldest_compatible_search() {
        use super::{RankedSearch, ranked_human_pair};
        use std::time::{Duration, Instant};
        let now = Instant::now();
        let searches = vec![
            RankedSearch {
                account_id: "a".into(),
                rating: 1000.0,
                entered_at: now - Duration::from_secs(2),
            },
            RankedSearch {
                account_id: "b".into(),
                rating: 1150.0,
                entered_at: now,
            },
            RankedSearch {
                account_id: "c".into(),
                rating: 1090.0,
                entered_at: now,
            },
        ];
        assert_eq!(ranked_human_pair(&searches, now), Some((0, 2)));
        // A waited 2 s (window 300); B is a newcomer at gap 150 and pairs now.
        assert_eq!(ranked_human_pair(&searches[..2], now), Some((0, 1)));
        // Two fresh searches (window 100 each) at gap 150 do not pair.
        let fresh = vec![
            RankedSearch {
                account_id: "x".into(),
                rating: 1000.0,
                entered_at: now,
            },
            RankedSearch {
                account_id: "y".into(),
                rating: 1150.0,
                entered_at: now,
            },
        ];
        assert_eq!(ranked_human_pair(&fresh, now), None);
        assert_eq!(
            ranked_human_pair(&fresh, now + Duration::from_secs(2)),
            Some((0, 1))
        );
    }

    #[test]
    fn ranked_lobby_is_not_broadcast_or_joinable_by_id() {
        let lobby = queue_lobby(42, LobbyKind::Ranked1v1, "FFA");
        assert!(build_lobby_broadcast(std::slice::from_ref(&lobby)).is_empty());
        assert_eq!(resolve_join_target(Some(42), &[lobby], false), None);
    }

    #[test]
    fn ranked_ffa_lobby_requires_the_server_queue_join_path() {
        let mut games = vec![queue_lobby(43, LobbyKind::RankedFFA, "FFA")];
        let mut next_id = 44;
        assert_eq!(
            join_player(
                &mut games,
                &mut next_id,
                join_options(Some(43), channel_sender())
            )
            .unwrap_err(),
            "Lobby is not accepting joins"
        );
        assert_eq!(
            super::join_ranked_ffa_player(
                &mut games,
                &mut next_id,
                join_options(None, channel_sender())
            )
            .unwrap()
            .0,
            43
        );
    }

    #[test]
    fn ranked_ffa_loading_reopens_below_the_sixteen_player_minimum() {
        let mut lobby = queue_lobby(44, LobbyKind::RankedFFA, "FFA");
        lobby.config.max_players = 18;
        lobby.phase = LobbyPhase::Loading;
        lobby.bot_fill_target = Some(16);
        let human = |player_id| PlayerConnection {
            name: format!("Human{player_id}"),
            clan_tag: String::new(),
            player_id,
            tx: channel_sender(),
            download_progress: 100,
            leader: Leader::default(),
            random_leader: false,
            skin_style: 0,
            database_account_id: Some(format!("human-{player_id}")),
            team: None,
            ip: "127.0.0.1".to_string(),
            session_id: Some(u64::from(player_id)),
            is_internal_bot: false,
            ranked_rating: None,
            ranked_search_started_at: None,
            league_score: None,
        };
        lobby.players.extend([human(1), human(2)]);
        let mut games = vec![lobby];

        leave_player(&mut games, 44, 1);

        let lobby = &games[0];
        assert_eq!(lobby.phase, LobbyPhase::CountingDown);
        assert_eq!(lobby.countdown_secs, LOBBY_COUNTDOWN_SECS);
        assert_eq!(lobby.players.len(), 1);
        assert_eq!(lobby.bot_fill_target, Some(16));
    }

    #[test]
    fn ranked_ffa_countdown_does_not_launch_below_sixteen_players() {
        let mut lobby = queue_lobby(45, LobbyKind::RankedFFA, "FFA");
        lobby.config.max_players = 18;
        lobby.phase = LobbyPhase::CountingDown;
        lobby.countdown_secs = TICK_SECS;
        lobby.players.push(PlayerConnection {
            name: "Human".into(),
            clan_tag: String::new(),
            player_id: 1,
            tx: channel_sender(),
            download_progress: 100,
            leader: Leader::default(),
            random_leader: false,
            skin_style: 0,
            database_account_id: Some("human".into()),
            team: None,
            ip: "127.0.0.1".into(),
            session_id: Some(1),
            is_internal_bot: false,
            ranked_rating: None,
            ranked_search_started_at: None,
            league_score: None,
        });
        let mut games = vec![lobby];
        let mut next_id = 46;

        master_tick(&mut games, &mut next_id, &mut HashSet::new(), false);

        let lobby = games.iter().find(|lobby| lobby.id == 45).unwrap();
        assert_eq!(lobby.phase, LobbyPhase::CountingDown);
        assert_eq!(lobby.players.len(), 1);
        assert!(lobby.countdown_secs > 0.0);
    }

    #[test]
    fn per_site_rules_cannot_override_shared_game_speed() {
        let site_rules = GameConfig {
            global_speed_multiplier: 0.5,
            ..GameConfig::default()
        };
        assert_eq!(
            super::enforce_shared_game_speed(site_rules).global_speed_multiplier,
            sow_core::game_config::NORMAL_GAME_SPEED
        );
    }

    #[test]
    fn load_server_rules_rejects_unknown_keys_and_allows_missing_file() {
        let missing = std::env::temp_dir().join(format!(
            "sow-server-rules-missing-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&missing);
        assert_eq!(
            super::load_server_rules_from_path(missing.to_str().unwrap()).unwrap(),
            None
        );

        let path =
            std::env::temp_dir().join(format!("sow-server-rules-test-{}.json", std::process::id()));
        std::fs::write(&path, r#"{"hero_factory_troop_income": 275.0}"#).unwrap();
        let err = super::load_server_rules_from_path(path.to_str().unwrap()).unwrap_err();
        assert!(
            err.contains("unknown key hero_factory_troop_income"),
            "{err}"
        );

        std::fs::write(&path, r#"{"troop_base_income": 175.0}"#).unwrap();
        let loaded = super::load_server_rules_from_path(path.to_str().unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(loaded.troop_base_income, 175.0);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn ranked_map_pool_keeps_four_private_duel_configs_separate_from_public_rotation() {
        use super::ranked_game_config;
        use rand::{SeedableRng, rngs::StdRng};
        let expected = ["oceania", "southeastasia", "northamerica", "world"];
        let maps_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/maps");
        let catalog = crate::map_catalog::scan_maps_root(&maps_root);
        let mut selected = HashSet::new();
        for seed in 0..256 {
            let mut rng = StdRng::seed_from_u64(seed);
            let config = ranked_game_config(&catalog.entries, &mut rng).unwrap();
            let map = catalog
                .entries
                .iter()
                .find(|entry| entry.key == config.map_name)
                .unwrap();
            assert!(expected.contains(&config.map_name.as_str()));
            assert!(config.ranked_1v1);
            assert_eq!(
                config.global_speed_multiplier,
                sow_core::game_config::NORMAL_GAME_SPEED
            );
            assert_eq!(config.max_players, 2);
            assert_eq!(config.nation_count, 0);
            assert_eq!(
                config.bot_count,
                map.num_land_tiles
                    .div_ceil(600)
                    .min(GameConfig::max_tribe_bots())
            );
            selected.insert(config.map_name);
        }
        assert_eq!(selected, expected.into_iter().map(str::to_string).collect());
    }
    use super::{
        JoinPlayerOpts, LOBBY_COUNTDOWN_SECS, LobbyKind, LobbyPhase, PlayerConnection, ServerLobby,
        SpawnLobbyOpts, TICK_SECS, build_lobby_broadcast, ensure_queue_depth, join_player,
        kick_player, leave_player, master_tick, normalize_map_roster, normalize_player_name,
        resolve_join_target, set_player_team, spawn_waiting_lobby,
    };
    use sow_core::game_config::GameConfig;
    use sow_core::player::Leader;
    use sow_core::protocol::Team;
    use std::collections::HashSet;

    fn queue_lobby(id: u64, kind: LobbyKind, mode: &str) -> ServerLobby {
        ServerLobby {
            id,
            kind,
            rotation_preset_index: None,
            title: None,
            auto_start_when_full: false,
            auto_start_countdown: false,
            fill_internal_bots: true,
            min_real_players: 1,
            is_private: false,
            phase: LobbyPhase::Waiting,
            countdown_secs: 0.0,
            players: Vec::new(),
            ready_players: std::collections::HashSet::new(),
            seed: 0,
            config: GameConfig {
                game_mode: mode.to_string(),
                max_players: 8,
                ..Default::default()
            },
            game_mode: mode.to_string(),
            host_player_id: None,
            password: None,
            host_name: String::new(),
            banned: std::collections::HashSet::new(),
            bot_fill_target: None,
            pending_bots: Vec::new(),
            fill_elapsed_secs: 0.0,
        }
    }

    fn join_options(
        target_lobby_id: Option<u64>,
        client_tx: tokio::sync::mpsc::Sender<Vec<u8>>,
    ) -> JoinPlayerOpts {
        JoinPlayerOpts {
            name: "Commander".to_string(),
            clan_tag: String::new(),
            leader: Leader::default(),
            random_leader: false,
            skin_style: 0,
            client_tx,
            target_lobby_id,
            target_is_retired_matchmaking: false,
            host_private: false,
            database_account_id: None,
            host_config: None,
            password: None,
            ip: "127.0.0.1".to_string(),
            session_id: Some(1),
            league_score: None,
        }
    }

    fn channel_sender() -> tokio::sync::mpsc::Sender<Vec<u8>> {
        let (sender, receiver) = tokio::sync::mpsc::channel(1);
        drop(receiver);
        sender
    }

    #[test]
    fn names_are_bounded_and_control_free() {
        assert_eq!(normalize_player_name("  A\nB  "), "AB");
        assert_eq!(
            normalize_player_name("0123456789abcdefghi"),
            "0123456789abcdef"
        );
        for invalid in ["\n\t", "Caes\u{200B}ar"] {
            let name = normalize_player_name(invalid);
            let (animal, suffix) = name.split_at(name.len() - 4);
            assert!(sow_data::ANIMAL_NAMES.contains(&animal));
            assert!(suffix.bytes().all(|byte| byte.is_ascii_digit()));
            assert!(sow_data::name_policy::is_allowed(&name));
        }
    }

    #[test]
    fn lobby_uses_valid_selected_roster_or_map_default() {
        let entry = sow_core::map_file::MapCatalogEntry {
            key: "world".into(),
            display_name: "World".into(),
            width: 20,
            height: 10,
            num_land_tiles: 100,
            multiplayer_frequency: 1,
            default_roster: Some("historical".into()),
            roster_presets: vec![
                sow_core::map_file::MapRosterMeta {
                    id: "historical".into(),
                    name: "Historical".into(),
                },
                sow_core::map_file::MapRosterMeta {
                    id: "modern".into(),
                    name: "Modern".into(),
                },
            ],
        };
        let mut config = GameConfig {
            map_roster_preset: Some("modern".into()),
            ..Default::default()
        };
        normalize_map_roster(&mut config, Some(&entry));
        assert_eq!(config.map_roster_preset.as_deref(), Some("modern"));

        config.map_roster_preset = Some("missing".into());
        normalize_map_roster(&mut config, Some(&entry));
        assert_eq!(config.map_roster_preset.as_deref(), Some("historical"));

        config.map_roster_preset = Some("stale".into());
        normalize_map_roster(&mut config, None);
        assert_eq!(config.map_roster_preset, None);
    }

    #[test]
    fn quick_match_follows_rotating_matchmaking_mode() {
        let games = vec![queue_lobby(10, LobbyKind::Matchmaking, "Teams")];
        assert_eq!(resolve_join_target(None, &games, false), Some(10));
    }

    #[test]
    fn matchmaking_capacity_stays_between_12_and_256() {
        let mut games = Vec::new();
        let mut next_id = 1;
        for mode in ["FFA", "Teams", "Coop"] {
            spawn_waiting_lobby(
                &mut games,
                &mut next_id,
                SpawnLobbyOpts {
                    game_mode: mode.to_string(),
                    kind: LobbyKind::Matchmaking,
                    is_private: false,
                    config_override: None,
                    password: None,
                    host_name: String::new(),
                },
            )
            .expect("reserved lobby ID");
        }

        assert!(
            games
                .iter()
                .all(|lobby| (12..=256).contains(&lobby.config.max_players))
        );
        assert!(games.iter().all(|lobby| {
            lobby.config.global_speed_multiplier == sow_core::game_config::NORMAL_GAME_SPEED
        }));
        assert_eq!(games[1].config.max_players % 2, 0);
    }

    #[test]
    fn custom_lobby_keeps_host_population_settings() {
        let config = GameConfig {
            max_players: 37,
            bot_count: 11,
            nation_count: 19,
            tutorial: true,
            tick_rate_ms: 1.0,
            map_control_win_percentage: 0.0,
            global_speed_multiplier: 0.288,
            cost_city: 0.0,
            ..Default::default()
        };
        let mut games = Vec::new();
        spawn_waiting_lobby(
            &mut games,
            &mut 1,
            SpawnLobbyOpts {
                game_mode: "FFA".to_string(),
                kind: LobbyKind::Custom,
                is_private: false,
                config_override: Some(config.clone()),
                password: None,
                host_name: "Host".to_string(),
            },
        )
        .expect("reserved lobby ID");

        assert_eq!(games[0].config.max_players, 37);
        assert_eq!(games[0].config.bot_count, 11);
        assert_eq!(games[0].config.nation_count, 19);
        assert_eq!(super::lobby_to_info(&games[0]).global_speed_multiplier, 0.288);

        spawn_waiting_lobby(
            &mut games,
            &mut 2,
            SpawnLobbyOpts {
                game_mode: "Teams".to_string(),
                kind: LobbyKind::Custom,
                is_private: false,
                config_override: Some(config.clone()),
                password: None,
                host_name: "Host".to_string(),
            },
        )
        .expect("reserved lobby ID");
        assert_eq!(games[1].config.nation_count, 19);

        spawn_waiting_lobby(
            &mut games,
            &mut 3,
            SpawnLobbyOpts {
                game_mode: "Coop".to_string(),
                kind: LobbyKind::Custom,
                is_private: false,
                config_override: Some(config),
                password: None,
                host_name: "Host".to_string(),
            },
        )
        .expect("reserved lobby ID");
        assert_eq!(games[2].config.nation_count, 19);
        let rules = GameConfig::default();
        assert!(!games[0].config.tutorial);
        assert_eq!(games[0].config.tick_rate_ms, rules.tick_rate_ms);
        assert_eq!(
            games[0].config.map_control_win_percentage,
            rules.map_control_win_percentage
        );
        assert_eq!(games[0].config.global_speed_multiplier, 0.288);
        assert_eq!(games[0].config.cost_city, rules.cost_city);
    }

    #[test]
    fn custom_lobby_rejects_unsupported_speed_values() {
        let mut options = join_options(None, channel_sender());
        options.host_private = true;
        options.host_config = Some(Box::new(GameConfig {
            global_speed_multiplier: 0.15,
            ..Default::default()
        }));
        let mut games = Vec::new();
        let mut next_id = 1;

        assert_eq!(
            join_player(&mut games, &mut next_id, options).unwrap_err(),
            "Unsupported custom game speed"
        );
        assert!(games.is_empty());
    }

    #[test]
    fn quick_match_does_not_select_custom_lobbies() {
        let games = vec![queue_lobby(10, LobbyKind::Custom, "FFA")];
        assert_eq!(resolve_join_target(None, &games, false), None);
    }

    #[test]
    fn late_matchmaking_join_uses_next_open_lobby() {
        let mut stale = queue_lobby(10, LobbyKind::Matchmaking, "FFA");
        stale.phase = LobbyPhase::Loading;
        let next = queue_lobby(20, LobbyKind::Matchmaking, "Teams");
        let mut games = vec![stale, next];

        let result = join_player(
            &mut games,
            &mut 30,
            join_options(Some(10), channel_sender()),
        )
        .expect("late matchmaking join should be rerouted");

        assert_eq!(result.0, 20);
        assert_eq!(games[0].players.len(), 0);
        assert_eq!(games[1].players.len(), 1);
        assert_eq!(games[1].players[0].team, Some(Team::RED));
    }

    #[test]
    fn full_matchmaking_join_uses_next_open_lobby() {
        let mut full = queue_lobby(10, LobbyKind::Matchmaking, "FFA");
        full.phase = LobbyPhase::CountingDown;
        let roster_sender = channel_sender();
        full.players = (1..=8)
            .map(|player_id| lobby_player(player_id, roster_sender.clone(), None))
            .collect();
        let next = queue_lobby(20, LobbyKind::Matchmaking, "FFA");
        let mut games = vec![full, next];

        let result = join_player(
            &mut games,
            &mut 30,
            join_options(Some(10), channel_sender()),
        )
        .expect("full matchmaking join should be rerouted");

        assert_eq!(result.0, 20);
        assert_eq!(games[0].players.len(), 8);
        assert_eq!(games[1].players.len(), 1);
    }

    #[test]
    fn full_matchmaking_lobby_does_not_start_before_countdown() {
        let mut full = queue_lobby(10, LobbyKind::Matchmaking, "FFA");
        full.phase = LobbyPhase::CountingDown;
        full.countdown_secs = 0.2;
        let roster_sender = channel_sender();
        full.players = (1..=8)
            .map(|player_id| lobby_player(player_id, roster_sender.clone(), None))
            .collect();
        let mut games = vec![full];

        master_tick(&mut games, &mut 20, &mut HashSet::new(), false);

        assert_eq!(games[0].phase, LobbyPhase::CountingDown);
        assert!(games[0].countdown_secs > 0.0);

        master_tick(&mut games, &mut 20, &mut HashSet::new(), false);

        assert_eq!(games[0].phase, LobbyPhase::Loading);
    }

    #[test]
    fn loading_starts_with_players_whose_map_is_still_pending() {
        let (client_tx, mut client_rx) = tokio::sync::mpsc::channel(4);
        let mut lobby = queue_lobby(10, LobbyKind::Matchmaking, "FFA");
        lobby.phase = LobbyPhase::Loading;
        lobby.countdown_secs = 0.1;
        lobby.players.push(lobby_player(1, client_tx, None));
        let mut games = vec![lobby];

        master_tick(&mut games, &mut 20, &mut HashSet::new(), false);

        assert_eq!(games[0].phase, LobbyPhase::ReadyForRelay);
        assert_eq!(games[0].players.len(), 1);
        assert!(games[0].ready_players.is_empty());

        let sync = client_rx.try_recv().expect("loading SyncState");
        let message = bincode::deserialize::<sow_core::protocol::ServerMessage>(&sync)
            .expect("valid loading message");
        assert!(matches!(
            message,
            sow_core::protocol::ServerMessage::SyncState(state)
                if state.is_starting && state.players.len() == 1
        ));
    }

    #[test]
    fn full_matchmaking_lobby_is_hidden_and_does_not_block_queue() {
        let mut full = queue_lobby(10, LobbyKind::Matchmaking, "FFA");
        full.phase = LobbyPhase::CountingDown;
        let roster_sender = channel_sender();
        full.players = (1..=8)
            .map(|player_id| lobby_player(player_id, roster_sender.clone(), None))
            .collect();
        let mut games = vec![full];

        ensure_queue_depth(&mut games, &mut 20);

        assert_eq!(games.len(), 2);
        assert_eq!(games[1].kind, LobbyKind::Matchmaking);
        assert_eq!(games[1].phase, LobbyPhase::Waiting);

        let infos = build_lobby_broadcast(&games);
        assert_eq!(infos.len(), 1);
        assert_eq!(infos[0].id, 20);
    }

    #[test]
    fn late_matchmaking_join_spawns_a_lobby_when_queue_is_empty() {
        let mut stale = queue_lobby(10, LobbyKind::Matchmaking, "FFA");
        stale.phase = LobbyPhase::Loading;
        let mut games = vec![stale];

        let result = join_player(
            &mut games,
            &mut 20,
            join_options(Some(10), channel_sender()),
        )
        .expect("late matchmaking join should create a fallback");

        assert_eq!(result.0, 20);
        assert_eq!(games.len(), 2);
        assert_eq!(games[1].kind, LobbyKind::Matchmaking);
        assert_eq!(games[1].players.len(), 1);
    }

    #[test]
    fn retired_matchmaking_lobby_id_routes_to_the_next_queue() {
        let mut stale = queue_lobby(10, LobbyKind::Matchmaking, "FFA");
        stale.phase = LobbyPhase::CountingDown;
        stale.countdown_secs = 0.1;
        stale.players.push(lobby_player(1, channel_sender(), None));
        let mut games = vec![stale];
        let mut retired_ids = HashSet::new();

        master_tick(&mut games, &mut 20, &mut retired_ids, false);
        assert!(retired_ids.contains(&10));

        games.retain(|lobby| lobby.id != 10);
        games.push(queue_lobby(20, LobbyKind::Matchmaking, "FFA"));
        let mut options = join_options(Some(10), channel_sender());
        options.target_is_retired_matchmaking = retired_ids.contains(&10);
        let result = join_player(&mut games, &mut 30, options)
            .expect("retired matchmaking lobby should route to the next queue");

        assert_eq!(result.0, 20);
        assert_eq!(games[0].players.len(), 1);
    }

    #[test]
    fn stale_custom_lobby_is_not_rerouted() {
        let mut stale = queue_lobby(10, LobbyKind::Custom, "FFA");
        stale.phase = LobbyPhase::Loading;
        let mut games = vec![stale];

        let result = join_player(
            &mut games,
            &mut 20,
            join_options(Some(10), channel_sender()),
        );

        assert_eq!(result.unwrap_err(), "Lobby is not accepting joins");
        assert!(games[0].players.is_empty());
    }

    #[test]
    fn unknown_lobby_is_not_rerouted() {
        let mut games = vec![queue_lobby(20, LobbyKind::Matchmaking, "FFA")];

        let result = join_player(
            &mut games,
            &mut 30,
            join_options(Some(10), channel_sender()),
        );

        assert_eq!(result.unwrap_err(), "Lobby is not accepting joins");
        assert!(games[0].players.is_empty());
    }

    #[test]
    fn missing_high_id_does_not_create_a_lobby() {
        let mut games = vec![queue_lobby(20, LobbyKind::Matchmaking, "FFA")];
        let mut next_id = 30;

        let result = join_player(
            &mut games,
            &mut next_id,
            join_options(Some(100_000_001), channel_sender()),
        );

        assert_eq!(result.unwrap_err(), "Lobby is not accepting joins");
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].id, 20);
        assert_eq!(next_id, 30);
    }

    #[test]
    fn existing_high_id_custom_lobby_still_accepts_invite_join() {
        let id = 100_000_001;
        let mut games = vec![queue_lobby(id, LobbyKind::Custom, "Teams")];
        let mut next_id = id + 1;
        let (client_tx, _client_rx) = tokio::sync::mpsc::channel(1);

        let result = join_player(&mut games, &mut next_id, join_options(Some(id), client_tx))
            .expect("an invite to an existing custom lobby must still work");

        assert_eq!(result.0, id);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].kind, LobbyKind::Custom);
        assert_eq!(games[0].players.len(), 1);
    }

    #[test]
    fn private_custom_host_still_creates_a_private_lobby() {
        let mut games = Vec::new();
        let mut next_id = 1;
        let (client_tx, _client_rx) = tokio::sync::mpsc::channel(1);
        let mut options = join_options(None, client_tx);
        options.host_private = true;
        options.host_config = Some(Box::new(GameConfig {
            game_mode: "Teams".to_string(),
            max_players: 12,
            ..Default::default()
        }));

        let result = join_player(&mut games, &mut next_id, options)
            .expect("private custom lobby hosting must still work");

        assert_eq!(games.len(), 1);
        assert_eq!(result.0, games[0].id);
        assert_eq!(games[0].kind, LobbyKind::Custom);
        assert!(games[0].is_private);
        assert_eq!(games[0].game_mode, "Teams");
        assert_eq!(games[0].config.max_players, 12);
    }

    #[test]
    fn public_custom_host_still_creates_configured_lobby() {
        let mut games = Vec::new();
        let mut next_id = 1;
        let (client_tx, _client_rx) = tokio::sync::mpsc::channel(1);
        let mut options = join_options(None, client_tx);
        options.host_config = Some(Box::new(GameConfig {
            game_mode: "Teams".to_string(),
            max_players: 20,
            ..Default::default()
        }));

        let result = join_player(&mut games, &mut next_id, options)
            .expect("public custom lobby hosting must still work");

        assert_eq!(games.len(), 1);
        assert_eq!(result.0, games[0].id);
        assert_eq!(games[0].kind, LobbyKind::Custom);
        assert!(!games[0].is_private);
        assert_eq!(games[0].game_mode, "Teams");
        assert_eq!(games[0].config.max_players, 20);
    }

    #[test]
    fn public_passworded_custom_lobbies_are_broadcast_without_the_secret() {
        let mut public = queue_lobby(10, LobbyKind::Custom, "FFA");
        public.password = Some("hidden".to_string());
        let mut private = queue_lobby(11, LobbyKind::Custom, "Teams");
        private.is_private = true;
        private.password = Some("also-hidden".to_string());

        let infos = build_lobby_broadcast(&[public, private]);
        assert_eq!(infos.len(), 1);
        assert_eq!(infos[0].id, 10);
        assert!(infos[0].has_password);
    }

    #[test]
    fn custom_lobby_password_is_checked_before_joining() {
        let mut lobby = queue_lobby(10, LobbyKind::Custom, "FFA");
        lobby.password = Some("correct".to_string());
        let mut games = vec![lobby];
        let (client_tx, _client_rx) = tokio::sync::mpsc::channel(1);

        let result = join_player(
            &mut games,
            &mut 20,
            JoinPlayerOpts {
                name: "Commander".to_string(),
                clan_tag: String::new(),
                leader: sow_core::player::Leader::default(),
                random_leader: false,
                skin_style: 0,
                client_tx,
                target_lobby_id: Some(10),
                target_is_retired_matchmaking: false,
                host_private: false,
                database_account_id: None,
                host_config: None,
                password: Some("wrong".to_string()),
                ip: "127.0.0.1".to_string(),
                session_id: Some(1),
                league_score: None,
            },
        );

        assert_eq!(result.unwrap_err(), "Wrong password");
        assert!(games[0].players.is_empty());
    }

    fn lobby_player(
        player_id: u16,
        tx: tokio::sync::mpsc::Sender<Vec<u8>>,
        team: Option<Team>,
    ) -> PlayerConnection {
        PlayerConnection {
            name: format!("Player{player_id}"),
            clan_tag: String::new(),
            player_id,
            tx,
            download_progress: 0,
            leader: Leader::of("caesar"),
            random_leader: false,
            skin_style: 0,
            database_account_id: None,
            team,
            ip: "127.0.0.1".to_string(),
            session_id: Some(player_id as u64),
            is_internal_bot: false,
            ranked_rating: None,
            ranked_search_started_at: None,
            league_score: None,
        }
    }

    #[test]
    fn custom_lobby_moderation_is_host_only() {
        let (host_tx, _host_rx) = tokio::sync::mpsc::channel(2);
        let (target_tx, mut target_rx) = tokio::sync::mpsc::channel(2);
        let mut lobby = queue_lobby(10, LobbyKind::Custom, "FFA");
        lobby.host_player_id = Some(1);
        lobby.players = vec![
            lobby_player(1, host_tx, None),
            lobby_player(2, target_tx, None),
        ];
        let mut games = vec![lobby];

        kick_player(&mut games, 10, 2, 1, false);
        assert_eq!(games[0].players.len(), 2);

        kick_player(&mut games, 10, 1, 2, true);
        assert_eq!(games[0].players.len(), 1);
        assert!(target_rx.try_recv().is_ok());
        assert!(games[0].banned.contains("name:Player2"));
    }

    #[test]
    fn teams_host_can_toggle_a_player_team() {
        let (host_tx, _host_rx) = tokio::sync::mpsc::channel(2);
        let (target_tx, _target_rx) = tokio::sync::mpsc::channel(2);
        let mut lobby = queue_lobby(10, LobbyKind::Custom, "Teams");
        lobby.host_player_id = Some(1);
        lobby.players = vec![
            lobby_player(1, host_tx, Some(Team::RED)),
            lobby_player(2, target_tx, Some(Team::RED)),
        ];
        let mut games = vec![lobby];

        set_player_team(&mut games, 10, 1, 2);
        assert_eq!(games[0].players[1].team, Some(Team::BLUE));
    }
}
