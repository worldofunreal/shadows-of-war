//! Fictional humans — internal bot fill for Matchmaking, Ranked FFA, and public Custom lobbies.
//!
//! ══════════════════════════════════════════════════════════════════════
//! MENTAL MODEL — read this before touching ANYTHING in this module.
//! ══════════════════════════════════════════════════════════════════════
//! These are FICTIONAL HUMANS. Not opposing Co-op bots, not a daemon, not "the
//! backfill". They are human players that don't exist, and they must look
//! like it.
//!
//! THE ONE RULE: organic. Nothing here may ever be predictable, regular,
//! or metronomic. A lobby must never fill at a fixed rate. Two lobbies
//! must never fill alike. Nobody — player or agent — may ever be able to
//! guess how many ghosts there are, or when the next one joins.
//!
//! What "organic" looks like in practice:
//!   - each ghost INDEPENDENTLY picks a random moment somewhere across the
//!     whole countdown window (second 0 to the last second). No mean, no
//!     drip, no "next after this one"
//!   - bursts (several ghosts landing on the same moment) are normal —
//!     that's what independent placement produces
//!   - silences (nobody for several seconds) are normal — same reason
//!   - a lobby can fill in the first 2s, in the last 2s, spread out, or
//!     never get past half. Nobody can guess the rhythm because there IS none
//!   - the fill percentage is random per lobby (min/max bounds only)
//!   - there is NO perceptible rate. If a human watching can tap a tempo,
//!     it's broken
//!
//! REGRESSION WARNINGS (for future agents):
//!   - reintroducing a per-lobby mean, a drip cooldown, an inter-arrival
//!     distribution with a central tendency, or ANY sequential "next entry
//!     depends on the previous" structure = REGRESSION. That recreates the
//!     perceptible heartbeat this module exists to kill
//!   - adding a fixed interval, constant pace, linear ramp, deterministic
//!     schedule, or "smoother" distribution = REGRESSION, not a fix
//!   - "fixing" randomness that looks random = REGRESSION
//!   - "helping" by making entry consistent = REGRESSION
//!   - replacing randomness with anything an observer could predict =
//!     REGRESSION.
//!
//! Identities come exclusively from the persistent bot-account pool seeded
//! at boot (`BotPool`) — real `database_account_id`s and stats accumulation.
//! A small random share may use lobby-only animal aliases; the pool's stored
//! names and accounts are never changed. If the pool is unavailable, nothing
//! is injected.
//! ══════════════════════════════════════════════════════════════════════

pub mod names;

use crate::lobby::{LOBBY_COUNTDOWN_SECS, LobbyPhase, PlayerConnection, ServerLobby, TICK_SECS};
use rand::Rng;
use sow_core::player::Leader;
use sow_core::protocol::{LobbyKind, Team};
use std::env;
use std::sync::{OnceLock, RwLock};
use tokio::sync::mpsc;

// ── Persistent bot-account pool ───────────────────────────────────────────

/// One persistent bot identity: a stable account id (resolves to a
/// `PlayerAccount` with `kind = Bot` in sow-data) paired with the display
/// name shown in lobbies and in-game.
///
/// MENTAL MODEL: the pool is just identities. It says NOTHING about when
/// or how many of them join — entry timing lives in the drip below and is
/// deliberately chaotic.
#[derive(Clone, Debug)]
pub struct BotPoolEntry {
    pub account_id: String,
    pub display_name: String,
}

/// The resolved bot pool. Installed once at boot via `BotPool::install`; read
/// from every subsequent `inject_internal_bots` call through the `OnceLock`.
pub struct BotPool {
    entries: Vec<BotPoolEntry>,
    ranked_public_entries: RwLock<Vec<BotPoolEntry>>,
    free_hero_rotation: RwLock<(u64, Vec<Leader>)>,
}

static BOT_POOL: OnceLock<BotPool> = OnceLock::new();

const ANIMAL_ALIAS_SUFFIX_COUNT: usize = 10_000;

/// Chance band for generated animal aliases, by the humans' ranked league.
/// No rated human (`None`) counts as the entry league (`Nomad`).
fn animal_alias_band(league_score: Option<u16>) -> (f32, f32) {
    let (tier, _) = sow_data::profile::tier_for_score(league_score.unwrap_or(0));
    match tier {
        "Nomad" | "Bronze" => (0.10, 0.20),
        "Chieftain" | "Silver" => (0.05, 0.10),
        "Commander" | "Gold" => (0.0, 0.02),
        _ => (0.0, 0.0),
    }
}

/// Centre IQ for Ranked FFA ghosts, by the humans' league. Each ghost rolls ±20 around it.
pub(crate) fn league_ghost_iq(league_score: u16) -> u32 {
    match sow_data::profile::tier_for_score(league_score).0 {
        "Nomad" => 80,
        "Chieftain" => 100,
        "Commander" => 120,
        "Governor" => 140,
        "King" => 150,
        "Emperor" => 160,
        "Sovereign" => 170,
        _ => 180,
    }
}

/// Average ranked score of the humans in the lobby right now. `None` until a
/// rated human is present.
pub(crate) fn live_league_score(players: &[PlayerConnection]) -> Option<u16> {
    let rated: Vec<u32> = players
        .iter()
        .filter(|p| !p.is_internal_bot)
        .filter_map(|p| p.league_score.map(u32::from))
        .collect();
    (!rated.is_empty()).then(|| (rated.iter().sum::<u32>() / rated.len() as u32) as u16)
}

/// Per-ghost draw: each ghost takes its own share from the band, then flips
/// against that share. Independent per ghost, so no lobby-wide count is fixed.
fn animal_alias_chance(league_score: Option<u16>, rng: &mut impl Rng) -> bool {
    let (min, max) = animal_alias_band(league_score);
    rng.r#gen::<f32>() < rng.gen_range(min..=max)
}

/// An animal alias not already reserved or shown in the lobby.
fn fresh_animal_name(taken: &dyn Fn(&str) -> bool, rng: &mut impl Rng) -> String {
    loop {
        let name = sow_data::animal_alias(
            rng.gen_range(0..sow_data::ANIMAL_NAMES.len()),
            rng.gen_range(0..ANIMAL_ALIAS_SUFFIX_COUNT),
        );
        if !taken(&name) {
            return name;
        }
    }
}

impl BotPool {
    pub fn new(entries: Vec<BotPoolEntry>) -> Self {
        Self {
            entries,
            ranked_public_entries: RwLock::new(Vec::new()),
            free_hero_rotation: RwLock::new((0, Vec::new())),
        }
    }

    pub fn set_ranked_public_entries(&self, entries: Vec<BotPoolEntry>) {
        if entries.is_empty() {
            return;
        }
        *self
            .ranked_public_entries
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = entries;
    }

    pub fn set_free_hero_rotation(&self, period: u64, leaders: Vec<Leader>) -> bool {
        if leaders.is_empty() {
            return false;
        }
        let mut rotation = self
            .free_hero_rotation
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if period < rotation.0 {
            return false;
        }
        *rotation = (period, leaders);
        true
    }

    fn free_hero_rotation_for_period(&self, period: u64) -> Option<Vec<Leader>> {
        let rotation = self
            .free_hero_rotation
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (rotation.0 == period && !rotation.1.is_empty()).then(|| rotation.1.clone())
    }

    pub fn free_hero_rotation_period(&self) -> Option<u64> {
        let rotation = self
            .free_hero_rotation
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (!rotation.1.is_empty()).then_some(rotation.0)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Publish this pool as the process-wide bot identity source. Called once
    /// at boot from `main`; subsequent calls are silently ignored (the first
    /// one wins), which keeps boot idempotent if init is retried.
    pub fn install(self) {
        let n = self.entries.len();
        if BOT_POOL.set(self).is_err() {
            log::warn!("[BOT_POOL] install ignored — pool already installed");
        } else {
            log::info!("[BOT_POOL] installed with {} identities", n);
        }
    }

    /// Process-wide accessor. Returns `None` until `install` has run.
    pub fn get() -> Option<&'static BotPool> {
        BOT_POOL.get()
    }

    /// Pull up to `count` identities with **unique display names** within the
    /// returned batch (so a single lobby never shows two bots with the same
    /// name). Uses a partial Fisher–Yates shuffle over index space — O(count)
    /// swaps, no full sort.
    ///
    /// NOTE: this shuffle is only about NAME UNIQUENESS inside one lobby. It
    /// is NOT an entry order — the drip below consumes the batch in whatever
    /// order it lands, and the TIMING is what the observer sees. Do not
    /// "sort" or "pace" this batch. (MENTAL MODEL: organic.)
    pub fn take(&self, count: usize, rng: &mut impl Rng) -> Vec<BotPoolEntry> {
        if self.entries.is_empty() || count == 0 {
            return Vec::new();
        }
        let mut indices: Vec<usize> = (0..self.entries.len()).collect();
        let swaps = count.min(indices.len());
        for index in 0..swaps {
            let swap = rng.gen_range(index..indices.len());
            indices.swap(index, swap);
        }
        let mut seen_names = std::collections::HashSet::new();
        let mut selected = Vec::with_capacity(count);
        for index in indices {
            let entry = &self.entries[index];
            if seen_names.insert(entry.display_name.as_str()) {
                selected.push(entry.clone());
                if selected.len() == count {
                    break;
                }
            }
        }
        selected
    }

    /// Public lobbies reuse the existing low-IQ Ranked identities first so
    /// their normal and Ranked match histories share one persistent profile.
    pub fn take_public(&self, count: usize, rng: &mut impl Rng) -> Vec<BotPoolEntry> {
        let ranked_entries = self
            .ranked_public_entries
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let mut selected = take_entries_excluding(
            &ranked_entries,
            count,
            &std::collections::HashSet::new(),
            &std::collections::HashSet::new(),
            rng,
        );
        let used_ids = selected
            .iter()
            .map(|entry| entry.account_id.clone())
            .collect();
        let used_names = selected
            .iter()
            .map(|entry| entry.display_name.clone())
            .collect();
        selected.extend(self.take_excluding(
            count.saturating_sub(selected.len()),
            &used_ids,
            &used_names,
            rng,
        ));
        selected
    }

    /// Select fresh persistent identities, excluding accounts and display
    /// names already present in this lobby. Used when Ranked FFA needs to
    /// replenish a seat after a player leaves during preparation.
    fn take_excluding(
        &self,
        count: usize,
        used_ids: &std::collections::HashSet<String>,
        used_names: &std::collections::HashSet<String>,
        rng: &mut impl Rng,
    ) -> Vec<BotPoolEntry> {
        take_entries_excluding(&self.entries, count, used_ids, used_names, rng)
    }
}

fn take_entries_excluding(
    entries: &[BotPoolEntry],
    count: usize,
    used_ids: &std::collections::HashSet<String>,
    used_names: &std::collections::HashSet<String>,
    rng: &mut impl Rng,
) -> Vec<BotPoolEntry> {
    if count == 0 || entries.is_empty() {
        return Vec::new();
    }
    let mut indices: Vec<usize> = (0..entries.len()).collect();
    for i in 0..indices.len() {
        let j = rng.gen_range(i..indices.len());
        indices.swap(i, j);
    }
    let mut selected = Vec::with_capacity(count);
    let mut ids = used_ids.clone();
    let mut names = used_names.clone();
    for index in indices {
        let entry = &entries[index];
        if ids.contains(&entry.account_id) || names.contains(&entry.display_name) {
            continue;
        }
        ids.insert(entry.account_id.clone());
        names.insert(entry.display_name.clone());
        selected.push(entry.clone());
        if selected.len() == count {
            break;
        }
    }
    selected
}

fn is_public_onboarding_lobby(kind: LobbyKind, is_private: bool) -> bool {
    !is_private && matches!(kind, LobbyKind::Matchmaking | LobbyKind::Custom)
}

// ── Independent-moment placement ──────────────────────────────────────────

/// Per-tick injection of fictional humans. Called from `promote_countdown`
/// every tick (10 Hz).
///
/// MENTAL MODEL (organic — read the module header before changing this):
///  1. First sighting of a lobby: roll a random fill percentage
///     (`SOW_BOT_FILL_MIN`..`SOW_BOT_FILL_MAX` of max_players). Every lobby
///     gets its own count — no two lobbies ever fill alike.
///  2. Each reserved ghost INDEPENDENTLY picks a random moment
///     (`join_at_elapsed`, uniform over the whole countdown window) to show
///     up. There is NO mean, NO drip clock, NO "next entry depends on the
///     previous one". Timing is a set of independent points on a line, not a
///     sequence. That is what kills any perceptible rate.
///  3. Leave room for external players: target is a TOTAL (external players
///     + bots). External players present → fewer bots needed → trim the pending queue. Already-met
///       ghosts stay; the lobby keeps the ghosts that were going to show up
///       soonest.
///  4. Each tick: every pending ghost whose `join_at_elapsed` has been
///     reached enters NOW. Several can land on the same tick (a burst); none
///     can land for many ticks (a silence). Both are correct and intended —
///     that is literally independent placement.
///  5. When the reserved batch runs out, the lobby stops filling. A lobby can
///     legitimately sit half-full forever. That is correct for Matchmaking
///     and Ranked. Public Custom refills until full (see CUSTOM_FILL_WINDOW_SECS).
/// Public Custom lobbies have no countdown. Once a real player joins, Ghosts
/// arrive at random moments inside this window and refill until full. Empty
/// rotation presets and private Custom lobbies get no ghosts.
const CUSTOM_FILL_WINDOW_SECS: f32 = 45.0;

pub fn inject_internal_bots(games: &mut [ServerLobby]) {
    let min_pct = env::var("SOW_BOT_FILL_MIN")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .map(|v| v.clamp(0.0, 1.0))
        .unwrap_or(0.65);
    let max_pct = env::var("SOW_BOT_FILL_MAX")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .map(|v| v.clamp(min_pct, 1.0))
        .unwrap_or(0.92);

    for g in games.iter_mut() {
        let has_external_players = g.players.iter().any(|player| !player.is_internal_bot);
        // Public Custom rooms fill only after a real player arrives; some presets
        // (human-only duels) opt out of internal Ghost seats entirely.
        let public_custom = g.kind == LobbyKind::Custom
            && !g.is_private
            && g.fill_internal_bots
            && has_external_players
            && matches!(g.phase, LobbyPhase::Waiting | LobbyPhase::CountingDown);
        if public_custom {
            g.fill_elapsed_secs += TICK_SECS;
        } else if !matches!(g.kind, LobbyKind::Matchmaking | LobbyKind::RankedFFA)
            || g.phase != LobbyPhase::CountingDown
        {
            continue;
        }
        let window = if public_custom {
            CUSTOM_FILL_WINDOW_SECS
        } else {
            LOBBY_COUNTDOWN_SECS
        };

        let public_onboarding = is_public_onboarding_lobby(g.kind, g.is_private);
        if public_onboarding && g.config.public_ghost_iq_test.is_none() {
            g.config.public_ghost_iq_test = Some(rand::thread_rng().gen_bool(0.5));
        }

        let max = g.config.max_players as usize;
        let external_players = g.players.iter().filter(|p| !p.is_internal_bot).count();
        let bots = g.players.iter().filter(|p| p.is_internal_bot).count();

        // ── First sighting: this lobby gets its OWN count, and every ghost
        //    independently picks when (across the whole countdown) it shows. ─
        if g.bot_fill_target.is_none() {
            let mut rng = rand::thread_rng();
            // Public Custom ghosts keep arriving until the lobby is full; other kinds roll a share.
            let pct = if public_custom {
                1.0
            } else {
                rng.gen_range(min_pct..=max_pct)
            };
            let mut target = ((max as f32) * pct).round() as usize;
            if g.kind == LobbyKind::RankedFFA {
                // Ranked FFA must start with at least sixteen entrants, while
                // keeping bot fill below lobby capacity so human arrivals
                // still have room to join during the countdown.
                target = target
                    .max(crate::matchmaking_population::MIN_RANKED_FFA_PARTICIPANTS as usize)
                    .min(max.saturating_sub(1));
            }
            let identities: Vec<BotPoolEntry> = match BotPool::get() {
                Some(pool) if !pool.is_empty() => {
                    if public_onboarding {
                        pool.take_public(target, &mut rng)
                    } else {
                        pool.take(target, &mut rng)
                    }
                }
                _ => {
                    log::warn!(
                        "[BOT_FILL] Lobby {}: bot pool unavailable — skipping fill",
                        g.id
                    );
                    Vec::new()
                }
            };
            // Each ghost picks its own moment, uniform over [0, countdown].
            // Independent draws → clusters and silences emerge naturally; no
            // mean exists for a watcher to tap a tempo to.
            let mut pending: Vec<(String, String, f32)> = identities
                .into_iter()
                .map(|e| {
                    let t = rng.gen_range(0.0..=window);
                    (e.account_id, e.display_name, t)
                })
                .collect();
            pending.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
            log::info!(
                "[BOT_FILL] Lobby {}: target {} of {} ({:.0}%), {} ghosts each on their own clock",
                g.id,
                target,
                max,
                pct * 100.0,
                pending.len()
            );
            g.bot_fill_target = Some(target);
            g.pending_bots = pending;
        }

        // ── Leave room for external players: bots yield to real players. ──
        // Target is a TOTAL (external players + bots). External players present → fewer bots
        // needed. Trim the tail of the pending queue (latest-arriving ghosts
        // first) so a human always has room to join.
        let target = g.bot_fill_target.unwrap_or(0);
        let bots_desired = target.saturating_sub(external_players);
        let bots_needed_now = bots_desired.saturating_sub(bots);
        if matches!(g.kind, LobbyKind::Matchmaking | LobbyKind::Custom)
            && g.pending_bots.len() > bots_needed_now
        {
            g.pending_bots.truncate(bots_needed_now);
        }

        // ── Who's due? Every ghost whose independent moment has arrived. ──
        // Sorted ascending by join_at_elapsed, so partition_point + drain
        // pops exactly the due ones in O(log n) + O(due). Nothing is drawn
        // here — the moments were all decided at lobby birth.
        let elapsed = if public_custom {
            g.fill_elapsed_secs
        } else if g.kind == LobbyKind::RankedFFA && g.countdown_secs <= TICK_SECS {
            LOBBY_COUNTDOWN_SECS
        } else {
            (LOBBY_COUNTDOWN_SECS - g.countdown_secs).max(0.0)
        };
        // Refill end: Ranked FFA stays inside its countdown; public Custom refills
        // inside a fresh window from now, so it keeps filling until full.
        let refill_end = if public_custom {
            elapsed + CUSTOM_FILL_WINDOW_SECS
        } else {
            LOBBY_COUNTDOWN_SECS
        };
        if (g.kind == LobbyKind::RankedFFA || public_custom)
            && g.pending_bots.len() < bots_needed_now
        {
            if let Some(pool) = BotPool::get() {
                let used_ids: std::collections::HashSet<String> = g
                    .players
                    .iter()
                    .filter_map(|player| player.database_account_id.clone())
                    .chain(g.pending_bots.iter().map(|(id, _, _)| id.clone()))
                    .collect();
                let used_names: std::collections::HashSet<String> = g
                    .players
                    .iter()
                    .map(|player| player.name.clone())
                    .chain(g.pending_bots.iter().map(|(_, name, _)| name.clone()))
                    .collect();
                let missing = bots_needed_now - g.pending_bots.len();
                let mut rng = rand::thread_rng();
                let refill = pool.take_excluding(missing, &used_ids, &used_names, &mut rng);
                g.pending_bots.extend(refill.into_iter().map(|entry| {
                    (
                        entry.account_id,
                        entry.display_name,
                        rng.gen_range(elapsed..=refill_end),
                    )
                }));
                g.pending_bots
                    .sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
            }
        }
        let split = g.pending_bots.partition_point(|(_, _, t)| *t <= elapsed);
        if split == 0 {
            continue;
        }
        let due_count = split
            .min(bots_needed_now)
            .min(max.saturating_sub(g.players.len()));
        if due_count == 0 {
            continue;
        }
        let due: Vec<(String, String, f32)> = g.pending_bots.drain(..due_count).collect();

        let mut rng = rand::thread_rng();
        let mut pushed = false;
        for (account_id, display_name) in due
            .into_iter()
            .map(|(account_id, display_name, _)| (account_id, display_name))
        {
            // League is read at this ghost's entry, so humans already in the
            // lobby decide its animal alias share, not the lobby's state at first sighting.
            let free_rotation = BotPool::get().and_then(|pool| {
                pool.free_hero_rotation_for_period(sow_data::commerce::current_rotation_period())
            });
            let is_animal_alias = g.kind == LobbyKind::Matchmaking
                && free_rotation.is_some()
                && animal_alias_chance(live_league_score(&g.players), &mut rng);
            let name = if is_animal_alias {
                fresh_animal_name(
                    &|candidate| {
                        g.players.iter().any(|p| p.name == candidate)
                            || g.pending_bots
                                .iter()
                                .any(|(_, pending_name, _)| pending_name == candidate)
                    },
                    &mut rng,
                )
            } else {
                display_name
            };
            let leader = if is_animal_alias {
                let rotation = free_rotation.expect("animal aliases require a current rotation");
                rotation[rng.gen_range(0..rotation.len())]
            } else {
                Leader::nth(rng.gen_range(0..Leader::count()))
                    .expect("index drawn below the hero count")
            };
            let player_id = g
                .players
                .iter()
                .map(|p| p.player_id)
                .max()
                .unwrap_or(0)
                .saturating_add(1);

            let (dummy_tx, _dummy_rx) = mpsc::channel::<Vec<u8>>(8);

            // Teams: drop the ghost into the team with the fewest players (first
            // team on a tie), mirroring join_player. Co-op: ghosts are human-side → Red.
            let team = if sow_core::game_config::is_coop_game_mode(&g.game_mode) {
                Some(Team::RED)
            } else if g.game_mode == "Teams" {
                Some(Team::smallest(
                    g.config.team_count,
                    g.players.iter().filter_map(|p| p.team),
                ))
            } else {
                None
            };

            let database_account_id = if account_id.is_empty() {
                None
            } else {
                Some(account_id)
            };

            g.players.push(PlayerConnection {
                name,
                clan_tag: String::new(),
                player_id,
                tx: dummy_tx,
                download_progress: 100,
                leader,
                random_leader: false,
                skin_style: 0,
                database_account_id,
                team,
                ip: "127.0.0.1".to_string(),
                session_id: None,
                is_internal_bot: true,
                ranked_rating: None,
                ranked_search_started_at: None,
                league_score: None,
            });
            g.ready_players.insert(player_id);
            log::debug!(
                "[BOT_FILL] Lobby {}: ghost {player_id} ({}) joined at {:.1}s ({}/{} target)",
                g.id,
                g.players.last().map(|p| p.name.as_str()).unwrap_or("?"),
                elapsed,
                g.players.len(),
                g.bot_fill_target.unwrap_or(0)
            );
            pushed = true;
        }

        // One sync per tick, not per ghost: a burst (several due on the same
        // tick) lands as a single roster update so the UI shows them arriving
        // together — exactly the "varios de golpe" that is correct here.
        if pushed {
            crate::lobby::sync_host_lobby_to_members(g);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BotPool, BotPoolEntry, animal_alias_band, animal_alias_chance, fresh_animal_name};
    use rand::{SeedableRng, rngs::StdRng};
    use std::collections::HashSet;

    #[test]
    fn generated_alias_chance_follows_the_reduced_league_band() {
        let draws = |league: Option<u16>| {
            let mut rng = StdRng::seed_from_u64(7);
            (0..10_000)
                .filter(|_| animal_alias_chance(league, &mut rng))
                .count() as f32
                / 10_000.0
        };
        assert!((0.12..=0.18).contains(&draws(None)));
        assert!((0.06..=0.09).contains(&draws(Some(1300))));
        assert!((0.005..=0.015).contains(&draws(Some(2300))));
        assert_eq!(draws(Some(3000)), 0.0);
        assert_eq!(animal_alias_band(Some(3000)), (0.0, 0.0));
    }

    #[test]
    fn fresh_animal_names_avoid_names_already_in_the_lobby() {
        let mut rng = StdRng::seed_from_u64(11);
        let mut taken: HashSet<String> = (0..50)
            .map(|suffix| sow_data::animal_alias(0, suffix))
            .collect();
        for _ in 0..200 {
            let name = fresh_animal_name(&|candidate| taken.contains(candidate), &mut rng);
            assert!(!taken.contains(&name));
            let (animal, suffix) = name.split_at(name.len() - 4);
            assert!(sow_data::ANIMAL_NAMES.contains(&animal));
            assert!(suffix.bytes().all(|byte| byte.is_ascii_digit()));
            taken.insert(name);
        }
    }

    #[test]
    fn ranked_ffa_refill_uses_new_persistent_accounts_and_names() {
        let pool = BotPool::new(
            (0..8)
                .map(|index| BotPoolEntry {
                    account_id: format!("bot-{index}"),
                    display_name: format!("Ghost {index}"),
                })
                .collect(),
        );
        let used_ids = ["bot-0".to_string()].into_iter().collect();
        let used_names = ["Ghost 1".to_string()].into_iter().collect();
        let mut rng = StdRng::seed_from_u64(13);

        let selected = pool.take_excluding(5, &used_ids, &used_names, &mut rng);
        let ids: HashSet<_> = selected
            .iter()
            .map(|entry| entry.account_id.as_str())
            .collect();
        let names: HashSet<_> = selected
            .iter()
            .map(|entry| entry.display_name.as_str())
            .collect();

        assert_eq!(selected.len(), 5);
        assert_eq!(ids.len(), selected.len());
        assert_eq!(names.len(), selected.len());
        assert!(!ids.contains("bot-0"));
        assert!(!names.contains("Ghost 1"));
    }

    #[test]
    fn public_pool_prefers_ranked_profiles_and_keeps_lobby_names_unique() {
        let pool = BotPool::new(
            (0..4)
                .map(|index| BotPoolEntry {
                    account_id: format!("pool-{index}"),
                    display_name: format!("Shared Name {index}"),
                })
                .collect(),
        );
        pool.set_ranked_public_entries(vec![
            BotPoolEntry {
                account_id: "ranked-60".into(),
                display_name: "Ranked Ghost A".into(),
            },
            BotPoolEntry {
                account_id: "ranked-100".into(),
                display_name: "Ranked Ghost B".into(),
            },
        ]);
        let mut rng = StdRng::seed_from_u64(17);
        let selected = pool.take_public(4, &mut rng);
        let ids: HashSet<_> = selected
            .iter()
            .map(|entry| entry.account_id.as_str())
            .collect();
        let names: HashSet<_> = selected
            .iter()
            .map(|entry| entry.display_name.as_str())
            .collect();

        assert_eq!(selected.len(), 4);
        assert!(ids.contains("ranked-60"));
        assert!(ids.contains("ranked-100"));
        assert_eq!(ids.len(), selected.len());
        assert_eq!(names.len(), selected.len());
    }

    #[test]
    fn only_public_matchmaking_and_custom_lobbies_join_the_iq_trial() {
        use sow_core::protocol::LobbyKind;
        assert!(super::is_public_onboarding_lobby(
            LobbyKind::Matchmaking,
            false
        ));
        assert!(super::is_public_onboarding_lobby(LobbyKind::Custom, false));
        assert!(!super::is_public_onboarding_lobby(LobbyKind::Custom, true));
        assert!(!super::is_public_onboarding_lobby(
            LobbyKind::RankedFFA,
            false
        ));
    }

    fn public_custom_lobby(id: u64, is_private: bool) -> crate::lobby::ServerLobby {
        use sow_core::game_config::GameConfig;
        use sow_core::protocol::LobbyKind;
        crate::lobby::ServerLobby {
            id,
            kind: LobbyKind::Custom,
            rotation_preset_index: None,
            title: None,
            auto_start_when_full: false,
            fill_internal_bots: true,
            min_real_players: 1,
            is_private,
            phase: crate::lobby::LobbyPhase::Waiting,
            countdown_secs: 0.0,
            players: Vec::new(),
            ready_players: HashSet::new(),
            seed: 0,
            config: GameConfig {
                game_mode: "FFA".to_string(),
                max_players: 8,
                ..Default::default()
            },
            game_mode: "FFA".to_string(),
            host_player_id: None,
            password: None,
            host_name: String::new(),
            banned: HashSet::new(),
            bot_fill_target: None,
            pending_bots: Vec::new(),
            fill_elapsed_secs: 0.0,
        }
    }

    #[test]
    fn public_custom_ghosts_wait_for_a_human_and_then_fill_until_full() {
        BotPool::new(
            (0..12)
                .map(|index| BotPoolEntry {
                    account_id: format!("custom-bot-{index}"),
                    display_name: format!("Custom Ghost {index}"),
                })
                .collect(),
        )
        .install();
        let mut games = vec![
            public_custom_lobby(1, false),
            public_custom_lobby(2, true),
            public_custom_lobby(3, false),
        ];
        let (tx, _rx) = tokio::sync::mpsc::channel(1);
        games[0].players.push(crate::lobby::PlayerConnection {
            name: "Host".into(),
            clan_tag: String::new(),
            player_id: 1,
            tx,
            download_progress: 0,
            leader: sow_core::player::Leader::default(),
            random_leader: false,
            skin_style: 0,
            database_account_id: Some("host".into()),
            team: None,
            ip: "127.0.0.1".into(),
            session_id: Some(1),
            is_internal_bot: false,
            ranked_rating: None,
            ranked_search_started_at: None,
            league_score: None,
        });
        // 90 s of 0.1 s ticks: well past the 45 s fill window.
        for _ in 0..900 {
            super::inject_internal_bots(&mut games);
        }
        assert_eq!(games[0].players.len(), 8);
        assert!(games[1].players.is_empty());
        assert!(games[2].players.is_empty());
        assert!(games[0].config.public_ghost_iq_test.is_some());
        assert_eq!(games[1].config.public_ghost_iq_test, None);
        assert_eq!(games[2].config.public_ghost_iq_test, None);
    }
}
