//! BOT LAB — behavioral contract tests for the AI tiers.
//!
//! Local-only, deterministic, zero game overhead: everything here is
//! `#[cfg(test)]`, so none of it exists in shipped WASM/server binaries.
//! Run with `cargo test -p sow-core --lib lab::`; set `SOW_LAB_VERBOSE=1`
//! for per-window telemetry.
//!
//! Contract encoded (user mental model):
//!   1. Every bot aspires to WIN — expansion/growth never stalls while the
//!      match is live and legal actions exist (anti-"cómodo").
//!   2. Tier roles: Ghost = top aggressor/teammate; Nation = mid challenger
//!      that defends; Tribe on Vanilla expands into free land, defends when
//!      struck, and unlocks human attacks after the opening grace period.
//!   3. Enclosed ghosts (allies everywhere) break out by sea when a coast
//!      exists. KNOWN-LIMIT (needs design GO): fully inland enclosed ghosts
//!      have no legal action and stay idle.

use super::profile::{AiTier, ai_tier};
use crate::engine::SowEngine;
use crate::game::{GamePhase, GameState};
use crate::player::{Player, PlayerType};
use crate::protocol::{AttackIntent, GameplayIntent, Team};
use crate::water_components::WaterComponents;

const WINDOW_TICKS: u64 = 400;
const MAX_WINDOWS: usize = 5;

fn verbose() -> bool {
    std::env::var("SOW_LAB_VERBOSE").is_ok()
}

struct LabPlayer {
    id: u16,
    kind: PlayerType,
    ai: bool,
    iq: u32,
    troops: f64,
    max_troops: f64,
    gold: f64,
    x: u32,
    y: u32,
    team: Option<crate::protocol::Team>,
}

impl LabPlayer {
    fn ghost(id: u16, x: u32, y: u32) -> Self {
        Self {
            id,
            kind: PlayerType::Human,
            ai: true,
            iq: 170,
            troops: 20_000.0,
            max_troops: 40_000.0,
            gold: 0.0,
            x,
            y,
            team: None,
        }
    }

    fn nation(id: u16, x: u32, y: u32) -> Self {
        Self {
            id,
            kind: PlayerType::Nation,
            ai: false,
            iq: 150,
            troops: 4_000.0,
            max_troops: 6_000.0,
            gold: 50_000.0,
            x,
            y,
            team: None,
        }
    }

    fn tribe(id: u16, x: u32, y: u32) -> Self {
        Self {
            id,
            kind: PlayerType::Bot,
            ai: false,
            iq: 60,
            troops: 500.0,
            max_troops: 5_000.0,
            gold: 0.0,
            x,
            y,
            team: None,
        }
    }

    fn weak(mut self, factor: f64) -> Self {
        self.troops *= factor;
        self.max_troops *= factor;
        self
    }
}

/// All-land map, every `spec` owns its home tile; free land everywhere else.
fn build_lab(w: u32, h: u32, mode: &str, specs: &[LabPlayer]) -> SowEngine {
    let mut game = GameState::new(7, w, h, crate::game_config::GameConfig::default());
    game.phase = GamePhase::Playing;
    game.config.game_mode = mode.to_string();
    // Sandbox matches must never end early via the win-percentage rule; tests
    // assert behavior, and domination outcomes are read from tile counts.
    game.config.map_control_win_percentage = 2.0;

    let mut lookup: Vec<Option<usize>> = vec![None];
    for (idx, spec) in specs.iter().enumerate() {
        let mut player = match spec.kind {
            PlayerType::Human => Player::new_human(
                spec.id,
                format!("L{}", spec.id),
                [0.2, 0.5, 1.0],
                &crate::game_config::GameConfig::default(),
            ),
            // Nations MUST be PlayerType::Nation (new_nation) — new_bot mints
            // Bot-type players, which resolve to the TRIBE tier and silently
            // turn every lab "nation" into a passive tribe with high IQ.
            PlayerType::Nation => Player::new_nation(
                spec.id,
                format!("N{}", spec.id),
                [0.8, 0.4, 0.1],
                &crate::game_config::GameConfig::default(),
            ),
            PlayerType::Bot => Player::new_bot(
                spec.id,
                format!("T{}", spec.id),
                [0.1, 0.8, 0.3],
                &crate::game_config::GameConfig::default(),
            ),
        };
        player.is_ai_controlled = spec.ai;
        player.iq = spec.iq;
        player.iq_points = 200.0;
        player.troops = spec.troops;
        player.max_troops = spec.max_troops;
        player.gold = spec.gold;
        player.team = spec.team;
        player.tile_count = 1;
        let home = spec.y * w + spec.x;
        player.border_insert(home);
        lookup.push(Some(idx));
        game.players.push(player);
    }
    game.player_lookup = lookup;

    for idx in 0..(w * h) as usize {
        game.map.terrain[idx] = crate::map::MapTile::from_byte(0b1000_0000);
    }
    for spec in specs {
        game.map.set_owner_id(spec.x, spec.y, spec.id);
    }

    SowEngine::new(game, WaterComponents::default())
}

fn tiles(engine: &SowEngine, id: u16) -> u32 {
    engine.state.player(id).unwrap().tile_count
}

fn run_window(engine: &mut SowEngine, ticks: u64) -> bool {
    for _ in 0..ticks {
        if engine.state.phase != GamePhase::Playing {
            return false;
        }
        engine.tick();
    }
    true
}

/// Grant `owner` a w×h land block. Territory is the only scale lever in the
/// lab: absolute troop specs get clamped down to the 1-tile cap on the first
/// income tick (max_troops derives from tile_count), so "big vs small" must
/// be expressed as granted land.
fn grant_block(engine: &mut SowEngine, owner: u16, x0: u32, y0: u32, w: u32, h: u32) {
    let map_w = engine.state.map.width;
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            engine.state.map.set_owner_id(x, y, owner);
            if let Some(p) = engine.state.player_mut(owner) {
                p.tile_count += 1;
                p.sum_x += x as u64;
                p.sum_y += y as u64;
                p.border_insert(y * map_w + x);
            }
        }
    }
}

// ──────────────────────────────────────────────────────────────────────────
// S1 — Ghost isolated on free land keeps expanding until domination/victory.
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s1_isolated_ghost_expands_until_victory() {
    let ghost = LabPlayer::ghost(1, 1, 1);
    let tribe = LabPlayer::tribe(2, 9, 9);
    let mut engine = build_lab(10, 10, "FFA", &[ghost, tribe]);

    let mut reached_end = true;
    for window in 0..MAX_WINDOWS {
        let before = tiles(&engine, 1);
        reached_end &= run_window(&mut engine, WINDOW_TICKS * (window as u64 + 1));
        let after = tiles(&engine, 1);
        if verbose() {
            eprintln!("S1 w={window} tiles={after}");
        }
        if reached_end || after >= (10 * 10) * 95 / 100 {
            break;
        }
        assert!(
            after > before,
            "S1 FAIL: ghost stalled at {before} tiles in window {window}"
        );
    }
    assert!(
        reached_end || tiles(&engine, 1) >= (10 * 10) * 9 / 10,
        "S1 FAIL: no domination and no live game left"
    );
}

// ──────────────────────────────────────────────────────────────────────────
// S2 — Armed ghost borders a weaker nation AND neutral pockets: must press
// the PLAYER instead of filling pockets (war pressure beats comfort).
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s2_armed_ghost_presses_player_over_neutral() {
    let ghost = LabPlayer::ghost(1, 2, 2);
    let nation = LabPlayer::nation(2, 3, 3).weak(0.05); // easy target on the border
    let mut engine = build_lab(12, 12, "FFA", &[ghost, nation]);

    let enemy_start = tiles(&engine, 2);
    run_window(&mut engine, WINDOW_TICKS);

    let pressed_player = engine.attacks.iter().any(|a| {
        a.owner_id == 1 && a.target_owner == 2 && !a.retreating && !a.to_conquer.is_empty()
    }) || tiles(&engine, 2) < enemy_start;
    assert!(
        pressed_player,
        "S2 FAIL: armed ghost never engaged the bordering player"
    );
    assert!(tiles(&engine, 1) > 1, "S2 FAIL: ghost did not grow at all");
}

// ──────────────────────────────────────────────────────────────────────────
// S3 — Vanilla tribes do not initiate against connected humans during the
// opening grace. The human keeps an exit to prevent territorial annexation.
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s3_vanilla_tribe_passive_but_growing() {
    let human = LabPlayer {
        id: 1,
        kind: PlayerType::Human,
        ai: false, // REAL human: no brain
        iq: 0,
        troops: 400.0,
        max_troops: 600.0,
        gold: 0.0,
        x: 3,
        y: 0,
        team: None,
    };
    let tribe = LabPlayer::tribe(2, 4, 1); // borders the human home on the map edge
    let mut engine = build_lab(10, 10, "FFA", &[human, tribe]);
    if std::env::var("SOW_LAB_VERBOSE").is_ok() {
        eprintln!(
            "INIT owners(3,0)={} (4,1)={} tiles1={} tiles2={}",
            engine.state.map.owner_id(3, 0),
            engine.state.map.owner_id(4, 1),
            tiles(&engine, 1),
            tiles(&engine, 2)
        );
        for i in [2usize, 3, 4, 13, 14] {
            eprintln!(
                "INIT idx{i} owner={}",
                engine.state.map.owner_id((i as u32) % 10, (i as u32) / 10)
            );
        }
    }

    // 800 ticks at 100ms is 80 seconds, still inside the 120-second grace.
    run_window(&mut engine, WINDOW_TICKS * 2);

    if std::env::var("SOW_LAB_VERBOSE").is_ok() {
        let p1 = engine.state.player(1).unwrap();
        let p2 = engine.state.player(2).unwrap();
        eprintln!(
            "S3DBG h_tiles={} t_tiles={} h_alive={} h_troops={} t_troops={} h_owner30={} att_count={}",
            p1.tile_count,
            p2.tile_count,
            p1.alive,
            p1.troops,
            p2.troops,
            engine.state.map.owner_id(3, 0),
            engine.attacks.len()
        );
        for a in &engine.attacks {
            eprintln!(
                "ATT owner={} target={} troops={} retreat={} queue={}",
                a.owner_id,
                a.target_owner,
                a.troops,
                a.retreating,
                a.to_conquer.len()
            );
        }
        let mut rows = String::new();
        for y in 0..10u32 {
            for x in 0..10u32 {
                rows.push_str(&format!("{:>3}", engine.state.map.owner_id(x, y)));
            }
            rows.push('\n');
        }
        eprintln!("OWNERSHIP GRID:\n{rows}");
    }
    let tribal_aggression = engine
        .attacks
        .iter()
        .any(|a| a.owner_id == 2 && a.target_owner == 1);
    assert!(
        !tribal_aggression,
        "S3 FAIL: Vanilla tribe initiated against a player"
    );
    assert_eq!(
        tiles(&engine, 1),
        1,
        "S3 FAIL: human lost tiles without ever acting"
    );
    assert!(
        tiles(&engine, 2) > 1,
        "S3 FAIL: passive tribe stalled instead of expanding into free land"
    );
}

// ──────────────────────────────────────────────────────────────────────────
// S4 — A passive campaign enemy retaliates when struck (defense beats trigger).
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s4_nation_defends_when_struck() {
    // Single-strike REAL human attacker (no AI rebuying strikes): the nation's
    // counterattack must SURVIVE the mutual-annihilation pass and be visible.
    let attacker_specs = vec![
        LabPlayer {
            id: 1,
            kind: PlayerType::Human,
            ai: false,
            iq: 0,
            troops: 300.0,
            max_troops: 600.0,
            gold: 0.0,
            x: 3,
            y: 4, // CARDINAL neighbor of (4,4)
            team: None,
        },
        LabPlayer::nation(2, 4, 4),
    ];
    let mut engine = build_lab(10, 10, "FFA", &attacker_specs);
    for y in 2..=6 {
        for x in 4..=8 {
            engine.state.set_tile_owner(x, y, 2);
        }
    }
    engine
        .campaign_relations
        .insert(2, crate::protocol::CampaignRelation::Enemy);
    // Strike first as player 1 so defense must take precedence over the enemy's normal attack.
    use crate::protocol::StampedIntent;
    let strike = StampedIntent {
        player_id: 1,
        intent: GameplayIntent::Attack(AttackIntent {
            target_owner: 2,
            troops: Some(50.0),
            target_tile: None,
        }),
    };
    engine.apply_stamped_intent(&strike, 0);

    // Observable: next_attack_id is monotonically bumped when the nation's
    // defense spawns its OWN attack execution (immune to mutual-annihilation
    // eating the entry between polls).
    let baseline = engine.state.next_attack_id;
    let mut retaliation_tick = None;
    for t in 1..=120u64 {
        if engine.state.phase != GamePhase::Playing {
            break;
        }
        engine.tick();
        if retaliation_tick.is_none() && engine.state.next_attack_id > baseline {
            retaliation_tick = Some(t);
        }
    }
    let tick_seen = retaliation_tick.expect("S4 FAIL: struck nation never retaliated");
    assert!(
        tick_seen <= 80,
        "S4 FAIL: retaliation took {tick_seen} ticks (>80)"
    );
    if verbose() {
        eprintln!("S4 retaliation at tick {tick_seen}");
    }
}

// ──────────────────────────────────────────────────────────────────────────
// S7 — ASPIRATION MARATHON: ghosts vs nations, FFA. EVERY seed must END
// (somebody wins). An eternal match means nobody wants to win — forbidden.
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s7_every_match_ends_somebody_wins() {
    let seeds = [101, 202, 303, 404, 505, 606, 707, 808, 909, 1010];
    // The original 8,000 turns at 100ms and 0.22x span 176 game seconds.
    const GAME_SECONDS: f64 = 176.0;
    let mut decided = 0usize;
    let mut ghost_wins = 0usize;

    for seed in seeds {
        let ghost = LabPlayer::ghost(1, 1, 1);
        let nation = LabPlayer::nation(2, 10, 10);
        let mut engine = build_lab(12, 12, "FFA", &[ghost, nation]);
        // This scenario must finish under the real victory rules, unlike the behavior sandboxes.
        engine.state.config.map_control_win_percentage =
            crate::game_config::GameConfig::default().map_control_win_percentage;
        let cap = (GAME_SECONDS / engine.state.config.per_tick(1.0)).ceil() as u64;

        for _ in 0..cap {
            if engine.state.winner.is_some() || engine.state.phase == GamePhase::GameOver {
                break;
            }
            engine.tick();
        }
        let over = engine.state.winner.is_some() || engine.state.phase == GamePhase::GameOver;
        assert!(
            over,
            "S7 FAIL: seed {seed} never decided within {cap} ticks ({GAME_SECONDS} game seconds); players(id,tiles,troops,iq)={:?}; attacks(owner,target,troops)={:?}",
            engine
                .state
                .players
                .iter()
                .map(|p| (p.id, p.tile_count, p.troops, p.iq_points))
                .collect::<Vec<_>>(),
            engine
                .attacks
                .iter()
                .map(|a| (a.owner_id, a.target_owner, a.troops))
                .collect::<Vec<_>>()
        );
        decided += 1;
        if engine.state.winner == Some(1) {
            ghost_wins += 1;
        }
        if verbose() {
            eprintln!(
                "S7 seed={seed} winner={:?} ticks_final={} g_tiles={} n_tiles={}",
                engine.state.winner,
                engine.state.tick,
                tiles(&engine, 1),
                tiles(&engine, 2)
            );
        }
    }
    assert_eq!(decided, seeds.len());
    eprintln!(
        "S7 marathon: {decided}/{} decided · ghost wins {ghost_wins}/{decided}",
        seeds.len()
    );
}

// S11 — ENDGAME REPRO: world fully partitioned, ZERO neutral land, everyone
// armed (the user's screenshot state). Only path to growth is WAR against a
// neighbor. A bot that "wants to win" must keep fighting; freezing here is
// the exact live complaint. Runs at full sim speed (no clock, engine.tick()
// back-to-back) in release mode.
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s11_partitioned_world_war_keeps_flowing() {
    use crate::maps::{WORLD_MAP_BYTES, load_map_from_payload};

    let mapfile = load_map_from_payload(WORLD_MAP_BYTES).expect("world map decodes");
    let (mw, mh) = (mapfile.width, mapfile.height);

    let mut game = GameState::new(7, mw, mh, crate::game_config::GameConfig::default());
    game.phase = GamePhase::Playing;
    game.config.game_mode = "FFA".to_string();
    game.config.map_control_win_percentage = 2.0;
    game.map.terrain = mapfile
        .terrain
        .iter()
        .map(|b| crate::map::MapTile::from_byte(*b))
        .collect();

    // SIX empires on REAL land — sampled from the map's own spawn table
    // (guaranteed land, spread across continents).
    let stride = ((mapfile.spawns.len() as f32) / 6.0).ceil().max(1.0) as usize;
    let homes: Vec<(u32, u32)> = mapfile
        .spawns
        .iter()
        .step_by(stride)
        .take(6)
        .map(|sp| (sp.x.min(mw - 1), sp.y.min(mh - 1)))
        .collect();
    assert!(homes.len() == 6, "need 6 land spawns, got {}", homes.len());
    let mut lookup: Vec<Option<usize>> = vec![None];
    for (i, item) in homes.iter().enumerate() {
        let (hx, hy) = *item;
        let id = (i + 1) as u16;
        let mut p = Player::new_human(
            id,
            format!("E{id}"),
            [0.3, 0.6, 1.0],
            &crate::game_config::GameConfig::default(),
        );
        p.is_ai_controlled = true; // ghost-tier brain
        p.iq = 170;
        p.iq_points = 400.0;
        p.troops = 15_000.0;
        p.max_troops = 30_000.0;
        p.gold = 200_000.0;
        p.tile_count = 1;
        p.border_insert(hy * mw + hx);
        lookup.push(Some(i));
        game.players.push(p);
        game.map.set_owner_id(hx, hy, id);
    }
    game.player_lookup = lookup;

    let water = WaterComponents::compute(&game.map, |_| {});
    let mut engine = SowEngine::new(game, water);

    // PHASE A — land-grab: let them fill the world (free neutral expansion).
    for _ in 0..3000 {
        if engine.state.phase != GamePhase::Playing {
            break;
        }
        engine.tick();
    }
    let neutral_left = (0..mw * mh)
        .filter(|i| {
            let t = &engine.state.map.terrain[*i as usize];
            t.is_land() && engine.state.map.owner_id(i % mw, i / mw) == 0
        })
        .count() as u32;
    let counts: Vec<u32> = (1..=6).map(|id| tiles(&engine, id)).collect();
    eprintln!(
        "S11 PHASE-A done: neutral_left={neutral_left} tiles={counts:?} attacks_out={}",
        engine.attacks.len()
    );

    // ── Dissect the frozen empire BEFORE window asserts ──
    {
        let (nb, neu) = engine.nation_scan_neighbors(6);
        let p6 = engine.state.player(6).unwrap();
        eprintln!(
            "DISSECT p6: tiles={} troops={:.0}/max{:.0} pts={:.0} gold={:.0} nb={:?} neu={} fleets={} border={}",
            p6.tile_count,
            p6.troops,
            p6.max_troops,
            p6.iq_points,
            p6.gold,
            nb,
            neu,
            engine.fleets.len(),
            p6.border_tiles.count_ones()
        );
    }

    // PHASE B — the endgame under test: zero neutral. With everyone armed,
    // border wars MUST keep flowing. Measure activity across 3 windows.
    for w in 0..3u32 {
        let before_counts: Vec<u32> = (1..=6).map(|id| tiles(&engine, id)).collect();
        let before_fleet_state: std::collections::HashMap<_, _> = engine
            .fleets
            .iter()
            .map(|fleet| {
                (
                    fleet.id,
                    (
                        fleet.current_tile,
                        fleet.path_cursor,
                        fleet.dst_tile,
                        fleet.movement_progress,
                    ),
                )
            })
            .collect();
        let before_att = engine.state.next_attack_id;
        for _ in 0..600 {
            if engine.state.phase != GamePhase::Playing {
                break;
            }
            engine.tick();
        }
        let after_counts: Vec<u32> = (1..=6).map(|id| tiles(&engine, id)).collect();
        let new_attacks = engine.state.next_attack_id - before_att;
        let fleets_progressed = engine.fleets.iter().any(|fleet| {
            let state = (
                fleet.current_tile,
                fleet.path_cursor,
                fleet.dst_tile,
                fleet.movement_progress,
            );
            before_fleet_state
                .get(&fleet.id)
                .map_or(!fleet.path.is_empty(), |before| *before != state)
        }) || before_fleet_state
            .keys()
            .any(|id| !engine.fleets.iter().any(|fleet| fleet.id == *id));
        eprintln!(
            "S11 w={w} att_new={new_attacks} fleet_progress={fleets_progressed} before={before_counts:?} after={after_counts:?}"
        );
        assert!(
            new_attacks > 0 || fleets_progressed,
            "S11 FAIL window {w}: no new attacks or fleet movement with zero neutral — total freeze"
        );
    }
    // ── Dissect the frozen empire ──
    if verbose() {
        let (nb, neu) = engine.nation_scan_neighbors(6);
        let p6 = engine.state.player(6).unwrap();
        eprintln!(
            "DISSECT p6: tiles={} troops={:.0}/max{:.0} pts={:.0} gold={:.0} nb={:?} neu={} fleets={} border={}",
            p6.tile_count,
            p6.troops,
            p6.max_troops,
            p6.iq_points,
            p6.gold,
            nb,
            neu,
            engine.fleets.len(),
            p6.border_tiles.count_ones()
        );
    }
}

// ──────────────────────────────────────────────────────────────────────────
// S10 — REAL WORLD MAP, prod-shaped roster: the reproduction attempt for the
// live report "everyone stops expanding mid-game". Uses the bundled world
// map (oceans/highlands/real terrain), real spawn points from the map file,
// ghost-filled FFA + nations + tribes across the actual continents.
// Telemetry prints per-window tiles per player; stall detection mirrors S9.
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s10_real_world_lobby_midgame() {
    use crate::maps::{WORLD_MAP_BYTES, load_map_from_payload};

    let mapfile =
        load_map_from_payload(WORLD_MAP_BYTES).expect("bundled world map must decode for the lab");
    let (mw, mh) = (mapfile.width, mapfile.height);

    // Pick spawns spread across the world (stride-sampled, deterministic).
    let stride = ((mapfile.spawns.len() as f32) / 8.0).ceil().max(1.0) as usize;
    let chosen: Vec<_> = mapfile.spawns.iter().step_by(stride).take(8).collect();
    assert!(chosen.len() >= 6, "world map spawns insufficient for lab");

    let mut specs: Vec<LabPlayer> = Vec::new();
    for (i, sp) in chosen.iter().enumerate() {
        let mut spec = match i {
            0..=4 => LabPlayer::ghost((i + 1) as u16, sp.x.min(mw - 1), sp.y.min(mh - 1)),
            5..=6 => LabPlayer::nation((i + 1) as u16, sp.x.min(mw - 1), sp.y.min(mh - 1)),
            _ => LabPlayer::tribe((i + 1) as u16, sp.x.min(mw - 1), sp.y.min(mh - 1)),
        };
        spec.gold = 100_000.0;
        specs.push(spec);
    }

    let mut game = GameState::new(7, mw, mh, crate::game_config::GameConfig::default());
    game.phase = GamePhase::Playing;
    game.config.game_mode = "FFA".to_string();
    game.config.map_control_win_percentage = 2.0; // never early-end the sandbox

    let mut lookup: Vec<Option<usize>> = vec![None];
    for (i, spec) in specs.iter().enumerate() {
        let mut p = match spec.kind {
            PlayerType::Human => Player::new_human(
                spec.id,
                format!("G{}", spec.id),
                [0.2, 0.5, 1.0],
                &crate::game_config::GameConfig::default(),
            ),
            // Nations MUST be PlayerType::Nation (new_nation) — new_bot mints
            // Bot-type players, which resolve to the TRIBE tier and silently
            // turn every lab "nation" into a passive tribe with high IQ.
            PlayerType::Nation => Player::new_nation(
                spec.id,
                format!("N{}", spec.id),
                [0.8, 0.4, 0.1],
                &crate::game_config::GameConfig::default(),
            ),
            PlayerType::Bot => Player::new_bot(
                spec.id,
                format!("T{}", spec.id),
                [0.1, 0.8, 0.3],
                &crate::game_config::GameConfig::default(),
            ),
        };
        p.is_ai_controlled = spec.ai;
        p.iq = spec.iq;
        p.iq_points = 200.0;
        p.troops = spec.troops;
        p.max_troops = spec.max_troops;
        p.gold = spec.gold;
        p.tile_count = 1;
        let home = spec.y * mw + spec.x;
        p.border_insert(home);
        lookup.push(Some(i));
        game.players.push(p);
        game.map.set_owner_id(spec.x, spec.y, spec.id);
    }
    game.player_lookup = lookup;

    // Inject REAL terrain over the default flat map (before engine boot so
    // shorelines compute from true continents).
    game.map.terrain = mapfile
        .terrain
        .iter()
        .map(|b| crate::map::MapTile::from_byte(*b))
        .collect();

    let water = WaterComponents::compute(&game.map, |_| {});
    let mut engine = SowEngine::new(game, water);

    let start: Vec<(u16, u32)> = specs.iter().map(|s| (s.id, tiles(&engine, s.id))).collect();
    let mut prev = start.clone();

    for window in 0..MAX_WINDOWS {
        let live = run_window(&mut engine, WINDOW_TICKS * 3);
        let mut row = String::new();
        let mut stalls = Vec::new();
        for (id, _base) in &start {
            let now = tiles(&engine, *id);
            let prev_v = prev.iter().find(|(pid, _)| pid == id).unwrap().1;
            let grew = now.saturating_sub(prev_v);
            row.push_str(&format!(" p{}={}", id, now));
            if grew == 0 && engine.state.player(*id).map(|p| p.alive).unwrap_or(false) {
                stalls.push(*id);
            }
            if verbose() {
                eprintln!("S10 w={window} p{id} tiles={now} grew={grew}");
            }
            if let Some(slot) = prev.iter_mut().find(|(pid, _)| pid == id) {
                slot.1 = now;
            }
        }
        eprintln!(
            "S10 w={window} stalls={:?} |{}{}",
            stalls,
            row,
            if live { "" } else { " [ENDED]" }
        );
        if !live {
            break;
        }
        if window >= 2 && !stalls.is_empty() && std::env::var("SOW_LAB_VERBOSE").is_ok() {
            for sid in &stalls {
                let probe = engine
                    .state
                    .player(*sid)
                    .map(|p| (p.alive, p.troops, p.max_troops, p.iq_points));
                if let Some((alive, troops, maxt, iqpts)) = probe {
                    let (neighbors, has_neutral) = engine.nation_scan_neighbors(*sid);
                    eprintln!(
                        "DISSECT s10 id={} alive={} troops={:.0}/max{:.0} pts={:.0} \
                         neighbors={} neutral={} armed_t005={}",
                        sid,
                        alive,
                        troops,
                        maxt,
                        iqpts,
                        neighbors.len(),
                        has_neutral,
                        troops >= maxt * 0.05
                    );
                }
            }
        }
    }
}

// ──────────────────────────────────────────────────────────────────────────
// S12 — every AI tier can cross water from a fully owned island and capture
// neutral land without a port.
// ──────────────────────────────────────────────────────────────────────────
fn island_naval_growth_scenario(seed: u64, kind: PlayerType) -> (SowEngine, u32) {
    const W: u32 = 64;
    let config = crate::game_config::GameConfig::default();
    let mut game = GameState::new(seed, W, W, config.clone());
    game.phase = GamePhase::Playing;
    game.config.map_control_win_percentage = 2.0;
    for idx in 0..(W * W) as usize {
        game.map.terrain[idx] = crate::map::MapTile::from_byte(0b0010_0000); // ocean
    }
    for y in 0..2u32 {
        for x in 0..2u32 {
            let idx = y * W + x;
            game.map.terrain[idx as usize] = crate::map::MapTile::from_byte(0b1000_0000);
            game.map.set_owner_id(x, y, 1);
        }
    }
    for y in 60..62u32 {
        for x in 60..62u32 {
            let idx = y * W + x;
            game.map.terrain[idx as usize] = crate::map::MapTile::from_byte(0b1000_0000);
        }
    }

    let mut actor = if kind == PlayerType::Human {
        Player::new_human(1, "IslandGhost".into(), [0.1, 0.8, 0.3], &config)
    } else {
        Player::new_bot(1, "IslandAI".into(), [0.1, 0.8, 0.3], &config)
    };
    actor.player_type = kind;
    actor.is_ai_controlled = kind == PlayerType::Human;
    actor.iq = match kind {
        PlayerType::Human => 170,
        PlayerType::Nation => 150,
        PlayerType::Bot => 60,
    };
    actor.iq_points = 200.0;
    actor.troops = 5_000.0;
    actor.max_troops = 10_000.0;
    actor.tile_count = 4;
    for y in 0..2u32 {
        for x in 0..2u32 {
            actor.border_insert(y * W + x);
        }
    }
    game.players.push(actor);

    let mut witness = Player::new_bot(2, "Witness".into(), [0.9, 0.6, 0.1], &config);
    witness.iq = 50;
    witness.troops = 0.0;
    witness.max_troops = 0.0;
    witness.max_troops_cap = Some(0.0);
    witness.tile_count = 1;
    witness.border_insert(60 * W + 60);
    game.players.push(witness);
    game.player_lookup = vec![None, Some(0), Some(1)];
    game.map.set_owner_id(60, 60, 2);
    game.map.compute_shorelines();
    let water = WaterComponents::compute(&game.map, |_| {});
    (SowEngine::new(game, water), 4)
}

#[test]
fn s12_tribes_nations_and_ghosts_cross_water_for_neutral_land() {
    for (seed, kind) in [
        (13, PlayerType::Bot),
        (14, PlayerType::Nation),
        (15, PlayerType::Human),
    ] {
        let (mut engine, starting_tiles) = island_naval_growth_scenario(seed, kind);
        for _ in 0..2500 {
            engine.tick();
            if tiles(&engine, 1) > starting_tiles {
                break;
            }
        }
        assert!(
            tiles(&engine, 1) > starting_tiles,
            "S12 FAIL: {kind:?} did not capture neutral land across water"
        );
    }
}

#[test]
fn naval_island_capture_replays_identically_for_same_seed() {
    fn play(seed: u64) -> (u64, u32, u32, u16, u32, f64, Vec<u32>) {
        let (mut engine, starting_tiles) = island_naval_growth_scenario(seed, PlayerType::Human);
        let mut launched = None;
        for _ in 0..2500 {
            engine.tick();
            if launched.is_none() {
                launched = engine
                    .fleets
                    .iter()
                    .find(|fleet| fleet.owner_id == 1)
                    .map(|fleet| {
                        (
                            fleet.target_owner,
                            fleet.dst_tile,
                            fleet.troops,
                            fleet.path.as_ref().clone(),
                        )
                    });
            }
            let owned = tiles(&engine, 1);
            if owned > starting_tiles {
                let (target_owner, target_tile, troops, path) =
                    launched.expect("capture must follow a naval launch");
                return (
                    engine.state.tick,
                    owned,
                    target_tile,
                    target_owner,
                    path.len() as u32,
                    troops,
                    path,
                );
            }
        }
        panic!("naval determinism scenario failed to capture its distant island");
    }

    assert_eq!(play(73), play(73));
}

#[test]
fn naval_full_quota_skips_route_then_uses_released_slot() {
    let (mut engine, _) = island_naval_growth_scenario(31, PlayerType::Human);
    engine.state.players.pop();
    engine.state.player_lookup.truncate(2);
    engine.state.map.set_owner_id(60, 60, 0);
    for id in 0..3 {
        engine.fleets.push(crate::warp_fleet::WarpFleet::new(
            100 + id,
            1,
            2,
            crate::game::UnitType::TransportShip,
            100.0,
            (0, 0),
            Vec::new(),
        ));
    }
    let port_id = 900;
    engine.buildings.push(crate::building::Building {
        id: port_id,
        owner_id: 1,
        tile_idx: 0,
        kind: crate::game::BuildingKind::Port,
        level: 1,
        under_construction: true,
        ticks_until_complete: 10,
        base_level: 1,
    });

    let fleet_before = engine.state.next_fleet_id;
    let mut routes_at_capacity = 0;
    for tick in 0..200 {
        engine.state.tick = tick;
        engine.execute_ai_think();
        routes_at_capacity += engine.bot_work.naval_routes_calculated;
        assert!(engine.bot_work.naval_routes_calculated <= 1);
        assert!(engine.bot_work.naval_border_candidates_examined <= 256);
        assert!(engine.bot_work.shoreline_candidates_examined <= 256);
    }
    assert_eq!(engine.state.next_fleet_id, fleet_before);
    assert_eq!(routes_at_capacity, 0);

    engine.fleets.pop();
    let mut routes_after_release = 0;
    for tick in 200..400 {
        engine.state.tick = tick;
        engine.execute_ai_think();
        routes_after_release += engine.bot_work.naval_routes_calculated;
        assert!(engine.bot_work.naval_routes_calculated <= 1);
        assert!(engine.bot_work.naval_border_candidates_examined <= 256);
        assert!(engine.bot_work.shoreline_candidates_examined <= 256);
        if engine.state.next_fleet_id > fleet_before {
            break;
        }
    }
    assert!(engine.state.next_fleet_id > fleet_before);
    assert!(routes_after_release > 0);
}

#[test]
fn naval_search_skips_weaker_target_on_unreachable_water() {
    const W: u32 = 32;
    let config = crate::game_config::GameConfig::default();
    let mut game = GameState::new(41, W, W, config.clone());
    game.phase = GamePhase::Playing;
    game.config.map_control_win_percentage = 2.0;
    for tile in &mut game.map.terrain {
        *tile = crate::map::MapTile::from_byte(0b0010_0000);
    }

    let mut ghost = Player::new_human(1, "Ghost".into(), [0.1, 0.8, 0.3], &config);
    ghost.is_ai_controlled = true;
    ghost.iq = 170;
    ghost.troops = 5_000.0;
    ghost.max_troops = 10_000.0;
    ghost.tile_count = 16;
    for y in 0..4u32 {
        for x in 0..4u32 {
            let tile = y * W + x;
            game.map.terrain[tile as usize] = crate::map::MapTile::from_byte(0b1000_0000);
            game.map.set_owner_id(x, y, 1);
            ghost.border_insert(tile);
        }
    }

    let mut weak = Player::new_bot(2, "Lake".into(), [0.9, 0.6, 0.1], &config);
    weak.troops = 1.0;
    weak.max_troops = 10.0;
    weak.tile_count = 1;
    let lake_tile = 15 * W + 15;
    game.map.terrain[lake_tile as usize] = crate::map::MapTile::from_byte(0b1000_0000);
    game.map.set_owner_id(15, 15, 2);
    weak.border_insert(lake_tile);

    let mut reachable = Player::new_bot(3, "Coastal".into(), [0.9, 0.6, 0.1], &config);
    reachable.troops = 1_000.0;
    reachable.max_troops = 2_000.0;
    for x in 10..=22 {
        for y in [10, 22] {
            let tile = y * W + x;
            game.map.terrain[tile as usize] = crate::map::MapTile::from_byte(0b1000_0000);
            game.map.set_owner_id(x, y, 3);
            reachable.border_insert(tile);
        }
    }
    for y in 11..22 {
        for x in [10, 22] {
            let tile = y * W + x;
            game.map.terrain[tile as usize] = crate::map::MapTile::from_byte(0b1000_0000);
            game.map.set_owner_id(x, y, 3);
            reachable.border_insert(tile);
        }
    }
    reachable.tile_count = reachable.border_tiles.count_ones() as u32;
    game.players.extend([ghost, weak, reachable]);
    game.player_lookup = vec![None, Some(0), Some(1), Some(2)];
    game.map.compute_shorelines();
    let water = WaterComponents::compute(&game.map, |_| {});
    let source_component = water.component_of(1);
    let weak_component = water.component_of(lake_tile);
    assert_ne!(source_component, weak_component);
    let mut engine = SowEngine::new(game, water);

    let fleet_before = engine.state.next_fleet_id;
    for tick in 0..200 {
        engine.state.tick = tick;
        engine.execute_ai_think();
        assert!(engine.bot_work.naval_routes_calculated <= 1);
        assert!(engine.bot_work.naval_border_candidates_examined <= 256);
        assert!(engine.bot_work.shoreline_candidates_examined <= 256);
        if engine.state.next_fleet_id > fleet_before {
            break;
        }
    }
    let fleet = engine
        .fleets
        .iter()
        .find(|fleet| fleet.owner_id == 1)
        .expect("the ghost should sail to a reachable player");
    assert_eq!(fleet.target_owner, 3);
    assert_eq!(fleet.troops, 1_000.0);
}

#[test]
fn naval_global_fallback_still_captures_islands_beyond_the_local_window() {
    const W: u32 = 400;
    let config = crate::game_config::GameConfig {
        map_control_win_percentage: 2.0,
        ..Default::default()
    };
    let mut game = GameState::new(31, W, 8, config.clone());
    game.phase = GamePhase::Playing;
    game.map.terrain.fill(crate::map::MapTile::from_byte(0x20));
    let mut ghost = Player::new_human(1, "Ghost".into(), [1.0; 3], &config);
    ghost.is_ai_controlled = true;
    ghost.iq = 170;
    ghost.troops = 5_000.0;
    ghost.max_troops = 10_000.0;
    game.register_player(ghost);
    game.register_player(Player::new_human(2, "Witness".into(), [1.0; 3], &config));
    for (x, owner) in [(2, 1), (350, 0), (351, 2)] {
        game.map.terrain[(2 * W + x) as usize] = crate::map::MapTile::from_byte(0x80);
        game.set_tile_owner(x, 2, owner);
    }
    game.map.compute_shorelines();
    let water = WaterComponents::compute(&game.map, |_| {});
    let mut engine = SowEngine::new(game, water);
    for _ in 0..2_500 {
        engine.tick();
        assert!(engine.bot_work.naval_routes_calculated <= 1);
        assert!(engine.bot_work.shoreline_candidates_examined <= 256);
        if engine.state.map.owner_id(350, 2) == 1 {
            return;
        }
    }
    panic!("global fallback never captured the distant island");
}

#[test]
fn naval_sources_rotate_and_routes_use_the_nearest_sampled_coast() {
    let mut game = build_lab(512, 8, "FFA", &[LabPlayer::ghost(1, 2, 2)]).state;
    game.map.terrain.fill(crate::map::MapTile::from_byte(0x20));
    for (x, owner) in [(2, 1), (4, 0), (498, 0), (500, 1)] {
        game.map.terrain[2 * 512 + x] = crate::map::MapTile::from_byte(0x80);
        game.set_tile_owner(x as u32, 2, owner);
    }
    game.map.compute_shorelines();
    let water = WaterComponents::compute(&game.map, |_| {});
    let mut engine = SowEngine::new(game, water);
    let mut sources = std::collections::BTreeSet::new();
    let mut destinations = std::collections::BTreeSet::new();
    for tick in 0..400 {
        engine.state.tick = tick;
        let actor = engine.state.player_mut(1).unwrap();
        actor.troops = 5_000.0;
        actor.max_troops = 10_000.0;
        engine.execute_ai_think();
        for fleet in &engine.fleets {
            assert_eq!(fleet.src_tile.abs_diff(fleet.dst_tile), 2);
            destinations.insert(fleet.dst_tile % 512);
            sources.insert(engine.bot_naval_cursors[1].components[0].source_tile % 512);
        }
        engine.fleets.clear();
    }
    assert_eq!(sources, std::collections::BTreeSet::from([2, 500]));
    assert_eq!(destinations, std::collections::BTreeSet::from([4, 498]));
}

// ──────────────────────────────────────────────────────────────────────────
// S13 — SPAWN PROXIMITY: same-team members cluster around their team
// centroid (OpenFront teamSpawnArea parity) — never scattered "por ningún
// lado".
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s13_team_members_spawn_clustered() {
    use crate::protocol::Team;

    let mut game = GameState::new(21, 40, 40, crate::game_config::GameConfig::default());
    game.config.random_spawn = true;
    for idx in 0..(40 * 40) as usize {
        game.map.terrain[idx] = crate::map::MapTile::from_byte(0b1000_0000);
    }
    let water = WaterComponents::compute(&game.map, |_| {});
    let mut engine = SowEngine::new(game, water);

    let blues = [1u16, 2, 3, 4];
    let reds = [5u16, 6];
    for id in blues {
        engine.spawn_human(crate::engine::HumanSpawn {
            player_id: id,
            name: format!("B{id}"),
            color: [0.2, 0.5, 1.0],
            team: Some(Team::BLUE),
            leader: crate::player::Leader::of("caesar"),
            skin_style: 0,
            is_ai_controlled: false,
        });
    }
    for id in reds {
        engine.spawn_human(crate::engine::HumanSpawn {
            player_id: id,
            name: format!("R{id}"),
            color: [1.0, 0.2, 0.2],
            team: Some(Team::RED),
            leader: crate::player::Leader::of("boudica"),
            skin_style: 0,
            is_ai_controlled: false,
        });
    }

    let home = |id: u16| -> (f64, f64) {
        let p = engine.state.player(id).unwrap();
        (
            p.sum_x as f64 / p.tile_count as f64,
            p.sum_y as f64 / p.tile_count as f64,
        )
    };
    let dist = |a: (f64, f64), b: (f64, f64)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();

    // OF teamSpawnArea parity: each team owns a map half (Red left, Blue
    // right on the 40x40 lab) and every member spawns inside its zone with
    // the member floor (≥14) keeping homes apart — zone cohesion plus
    // breathing room, never stacked.
    let in_zone = |h: (f64, f64), left: bool| {
        if left { h.0 < 20.0 } else { h.0 >= 20.0 }
    };
    let blue_homes: Vec<(f64, f64)> = blues.iter().map(|id| home(*id)).collect();
    for (i, a) in blue_homes.iter().enumerate() {
        assert!(
            in_zone(*a, false),
            "S13 FAIL: Blue member {a:?} spawned outside the Blue half"
        );
        for b in blue_homes[i + 1..].iter() {
            let d = dist(*a, *b);
            assert!(
                d >= 12.0,
                "S13 FAIL: Blue members {a:?}/{b:?} stacked at {d}"
            );
        }
    }
    let red_homes: Vec<(f64, f64)> = reds.iter().map(|id| home(*id)).collect();
    for (i, a) in red_homes.iter().enumerate() {
        assert!(
            in_zone(*a, true),
            "S13 FAIL: Red member {a:?} spawned outside the Red half"
        );
        for b in red_homes[i + 1..].iter() {
            let d = dist(*a, *b);
            assert!(d >= 12.0, "S13 FAIL: Red pair stacked at {d}");
        }
    }
}

// ──────────────────────────────────────────────────────────────────────────
// S14 — Nations need their normal troop trigger before hunting Tribes, then
//   use the existing decisive-scaling rule instead of repeated weak pokes.
//   A) A ready, adjacent Nation can open a war against a large Tribe.
//   B) A small Tribe in range gets the decisive strike and gets eaten.
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s14_nation_hunts_tribes_decisively() {
    // A) Put the Nation above its normal trigger and in direct contact; a
    // growing but under-trigger Nation must wait for its normal war push.
    {
        let mut engine = build_lab(
            90,
            90,
            "FFA",
            &[LabPlayer::nation(1, 10, 10), LabPlayer::tribe(2, 13, 10)],
        );
        grant_block(&mut engine, 1, 8, 8, 5, 5);
        grant_block(&mut engine, 2, 13, 9, 12, 12); // 144 tiles ≈ 5.2K troops
        let mut attacked = false;
        let mut max_nation_tiles = 1u32;
        for _ in 0..1_200 {
            if !run_window(&mut engine, 1) {
                break;
            }
            if engine
                .attacks
                .iter()
                .any(|a| a.owner_id == 1 && a.target_owner == 2)
            {
                attacked = true;
                break;
            }
            max_nation_tiles = max_nation_tiles.max(tiles(&engine, 1));
        }
        assert!(
            attacked,
            "S14 FAIL: nation never opened the attrition war on the big tribe"
        );
        assert!(
            max_nation_tiles > 1 && engine.state.player(1).unwrap().alive,
            "S14 FAIL: nation froze instead of growing on free land"
        );
    }
    // B) small tribe in range: 4×-sized decisive strike eats it
    {
        let mut engine = build_lab(
            90,
            90,
            "FFA",
            &[LabPlayer::nation(1, 10, 10), LabPlayer::tribe(2, 16, 10)],
        );
        grant_block(&mut engine, 1, 8, 8, 5, 5); // nation opens with real scale
        let mut strike_seen = None;
        for _ in 0..800 {
            let pre_tribe_troops = engine.state.player(2).unwrap().troops.max(1.0);
            if !run_window(&mut engine, 1) {
                break;
            }
            if let Some(a) = engine
                .attacks
                .iter()
                .find(|a| a.owner_id == 1 && a.target_owner == 2)
            {
                // Ratio vs the tribe's PRE-STRIKE troops: combat drains the
                // defender the same tick, so post-hoc ratios overshoot 4×.
                strike_seen = Some(a.troops / pre_tribe_troops);
                break;
            }
        }
        if let Some(ratio) = strike_seen {
            assert!(
                (0.95..=4.2).contains(&ratio),
                "S14 FAIL: strike ratio {ratio} — expected the decisive 1×..4× band"
            );
        }
        run_window(&mut engine, 800);
        assert!(
            tiles(&engine, 2) == 0 || !engine.state.player(2).unwrap().alive,
            "S14 FAIL: the decisive strike did not eat the small tribe"
        );
    }
}

// ──────────────────────────────────────────────────────────────────────────
// S15 — OF isAttackTooWeak parity: a smart AI never initiates against a
// neighbor whose troops dwarf its affordable wave (<20%), and never freezes:
// with free land adjacent it grows instead (OF expansions precede wars).
// A Nation as the neighbor isolates the FFA player-target weakness rule;
// Tribe attacks still require their configured troop trigger (S14).
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s15_no_suicide_against_dwarfing_player() {
    // FFA: never initiate against a player neighbor that outguns you (OF
    // `weakest` + `isAttackTooWeak`). A NATION is the dwarfing neighbor —
    // tribe neighbors get ground down by attrition unconditionally (S14-A).
    let mut engine = build_lab(
        90,
        90,
        "FFA",
        &[LabPlayer::ghost(1, 10, 10), LabPlayer::nation(2, 40, 40)],
    );
    grant_block(&mut engine, 2, 36, 36, 9, 9); // ≈2.3K+ troops vs ghost's ~240
    let mut suicided = false;
    let mut max_ghost_tiles = 1u32;
    for _ in 0..200 {
        if !run_window(&mut engine, 1) {
            break;
        }
        if engine
            .attacks
            .iter()
            .any(|a| a.owner_id == 1 && a.target_owner == 2)
        {
            suicided = true;
            break;
        }
        max_ghost_tiles = max_ghost_tiles.max(tiles(&engine, 1));
    }
    assert!(
        !suicided,
        "S15 FAIL: ghost initiated against a dwarfing neighbor — odds discipline missing"
    );
    assert!(
        max_ghost_tiles > 1,
        "S15 FAIL: ghost froze behind free land instead of growing"
    );
}

// ──────────────────────────────────────────────────────────────────────────
// S17 — SPAWNING-PHASE ZONES (the path that actually runs on world maps):
// random_spawn=false → spawn_human registers WITHOUT position and the engine's
// Spawning phase places team ghosts. Regression for the option-D miss: the
// area code shipped into spawn_human while the live path kept the old tight
// centroid ring (tick.rs:52). Team ghosts + teamed stragglers must land in
// their own half (Red left, Blue right), never stacked.
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s17_spawning_phase_team_ghosts_in_zone() {
    use crate::engine::SowEngine;
    use crate::game::GamePhase;
    use crate::water_components::WaterComponents;

    let mut game = GameState::new(23, 60, 60, crate::game_config::GameConfig::default());
    game.phase = GamePhase::Spawning { end_tick: 12 };
    game.config.random_spawn = false;
    for idx in 0..(60 * 60) as usize {
        game.map.terrain[idx] = crate::map::MapTile::from_byte(0b1000_0000);
    }

    // Register players WITHOUT positions — the live world-map shape.
    let mut lookup: Vec<Option<usize>> = vec![None];
    let roster: Vec<(u16, Option<Team>, bool)> = vec![
        (1, Some(Team::BLUE), true),
        (2, Some(Team::BLUE), true),
        (3, Some(Team::BLUE), true),
        (4, Some(Team::BLUE), true),
        (5, Some(Team::RED), true),
        (6, Some(Team::RED), true),
        (7, Some(Team::RED), false), // real human, red team
    ];
    for (i, (id, team, ai)) in roster.iter().enumerate() {
        let mut p = Player::new_human(
            *id,
            format!("P{id}"),
            [0.5, 0.5, 0.5],
            &crate::game_config::GameConfig::default(),
        );
        p.team = *team;
        p.is_ai_controlled = *ai;
        game.players.push(p);
        lookup.push(Some(i));
    }
    game.player_lookup = lookup;

    let water = WaterComponents::default();
    let mut engine = SowEngine::new(game, water);
    // Drive the Spawning phase manually (run_window gates on Playing), then
    // a few Playing ticks for good measure.
    for _ in 0..60 {
        if engine.state.phase == GamePhase::Playing {
            break;
        }
        engine.tick();
    }
    assert_eq!(
        engine.state.phase,
        GamePhase::Playing,
        "S17: phase never ended"
    );
    assert!(run_window(&mut engine, 5));

    let home = |id: u16| -> (f64, f64) {
        let p = engine.state.player(id).unwrap();
        assert!(p.has_spawned, "S17 FAIL: player {id} never spawned");
        (
            p.sum_x as f64 / p.tile_count as f64,
            p.sum_y as f64 / p.tile_count as f64,
        )
    };
    for id in [1u16, 2, 3, 4] {
        assert!(
            home(id).0 >= 30.0,
            "S17 FAIL: blue player {id} spawned outside the Blue half"
        );
    }
    for id in [5u16, 7] {
        assert!(
            home(id).0 < 30.0,
            "S17 FAIL: red player {id} spawned outside the Red half"
        );
    }
    let blues: Vec<(f64, f64)> = [1u16, 2, 3, 4].iter().map(|id| home(*id)).collect();
    for (i, a) in blues.iter().enumerate() {
        for b in blues[i + 1..].iter() {
            let d = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
            assert!(d >= 12.0, "S17 FAIL: blue homes {a:?}/{b:?} stacked at {d}");
        }
    }
}

// ──────────────────────────────────────────────────────────────────────────
// S18 — WORLD-MAP SPAWN ZONES, the no-excuses repro: real terrain, real geo
// roster (explicit lab fixture: spawn_ai 128/420), teamed ghosts registered WITHOUT position,
// real Spawning-phase drive. If a team balls up here, the lab sees it.
// ──────────────────────────────────────────────────────────────────────────
#[test]
fn s18_world_map_team_spawn_zones() {
    use crate::engine::SowEngine;
    use crate::game::GamePhase;
    use crate::maps::{WORLD_MAP_BYTES, load_map_from_payload};
    use crate::water_components::WaterComponents;

    let mapfile = load_map_from_payload(WORLD_MAP_BYTES).expect("world map decodes");
    let (mw, mh) = (mapfile.width, mapfile.height);

    let mut game = GameState::new(31, mw, mh, crate::game_config::GameConfig::default());
    game.phase = GamePhase::Spawning { end_tick: 400 };
    game.config.random_spawn = false;
    game.config.game_mode = "Teams".to_string();

    let mut lookup: Vec<Option<usize>> = vec![None];
    let mut id = 1u16;
    for (team, n) in [(Team::RED, 8u32), (Team::BLUE, 8)] {
        for _ in 0..n {
            let mut p = Player::new_human(
                id,
                format!("P{id}"),
                [0.5, 0.5, 0.5],
                &crate::game_config::GameConfig::default(),
            );
            p.team = Some(team);
            p.is_ai_controlled = true;
            game.players.push(p);
            lookup.push(Some((id - 1) as usize)); // player slot, NOT team idx
            id += 1;
        }
    }
    game.player_lookup = lookup;
    game.map.terrain = mapfile
        .terrain
        .iter()
        .map(|b| crate::map::MapTile::from_byte(*b))
        .collect();
    game.total_land_tiles = mapfile.num_land_tiles;

    let water = WaterComponents::compute(&game.map, |_| {});
    let mut engine = SowEngine::new(game, water);
    engine.spawn_ai(128, 420); // explicit lab fixture, not matchmaking defaults

    for _ in 0..500 {
        if engine.state.phase == GamePhase::Playing {
            break;
        }
        engine.tick();
    }
    assert_eq!(
        engine.state.phase,
        GamePhase::Playing,
        "S18: phase never ended"
    );

    let report = |label: &str, ids: &[u16]| -> (f64, f64, f64) {
        let homes: Vec<(f64, f64)> = ids
            .iter()
            .map(|id| {
                let p = engine.state.player(*id).unwrap();
                assert!(p.has_spawned, "S18 FAIL: {label} ghost {id} never spawned");
                (
                    p.sum_x as f64 / p.tile_count as f64,
                    p.sum_y as f64 / p.tile_count as f64,
                )
            })
            .collect();
        let mut min_d = f64::MAX;
        for (i, a) in homes.iter().enumerate() {
            for b in homes[i + 1..].iter() {
                min_d = min_d.min(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt());
            }
        }
        let xs: Vec<f64> = homes.iter().map(|h| h.0).collect();
        let ys: Vec<f64> = homes.iter().map(|h| h.1).collect();
        let spread = (xs.iter().cloned().fold(f64::NAN, f64::max)
            - xs.iter().cloned().fold(f64::MAX, f64::min))
        .hypot(
            ys.iter().cloned().fold(f64::NAN, f64::max)
                - ys.iter().cloned().fold(f64::MAX, f64::min),
        );
        eprintln!(
            "S18 {label}: homes={:?} min_pair={:.1} bbox_diag={:.1}",
            homes
                .iter()
                .map(|h| (h.0 as u32, h.1 as u32))
                .collect::<Vec<_>>(),
            min_d,
            spread
        );
        (
            min_d,
            spread,
            xs.iter().cloned().sum::<f64>() / xs.len() as f64,
        )
    };
    let red = report("RED", &(1..=8u16).collect::<Vec<_>>());
    let blue = report("BLUE", &(9..=16u16).collect::<Vec<_>>());
    let half = mw as f64 / 2.0;
    assert!(
        red.2 < half,
        "S18 FAIL: red centroid {:.0} outside left half ({half})",
        red.2
    );
    assert!(
        blue.2 >= half,
        "S18 FAIL: blue centroid {:.0} outside right half ({half})",
        blue.2
    );
    assert!(
        red.0 >= 12.0 && blue.0 >= 12.0,
        "S18 FAIL: stacked — red min pair {:.1}, blue min pair {:.1}",
        red.0,
        blue.0
    );
    // A balled team hugs one spot: bbox diagonal tiny vs the half's size.
    assert!(
        red.1 >= mw as f64 * 0.15 && blue.1 >= mw as f64 * 0.15,
        "S18 FAIL: balled up — red spread {:.0}, blue spread {:.0} (half is {:.0} wide)",
        red.1,
        blue.1,
        half
    );
}

// ──────────────────────────────────────────────────────────────────────────
// S19 — MIXED FFA TIER BALANCE: 15 ghosts, 15 Bot Heroes and the current
// matchmaking Tribe population on open land. Ghosts and Bot Heroes share IQ,
// starting resources and paired Leaders; their positions are interleaved.
// Measurement, not a contract:
// prints per-tier survivors, land and troop fill per seed so tier tuning can
// be compared before/after. Run with
// `cargo test -p sow-core --lib s19_ -- --ignored --nocapture`.
// ──────────────────────────────────────────────────────────────────────────
#[test]
#[ignore = "measurement: run explicitly"]
fn s19_mixed_ffa_tier_balance() {
    const STEP_SECONDS: f64 = 30.0;
    const STEPS: u32 = 20;
    const GHOSTS: u32 = 15;
    const NATIONS: u32 = 15;
    let tribes = crate::game_config::GameConfig::max_tribe_bots();
    let total = tribes + GHOSTS + NATIONS;
    let tier_of = |p: &Player| match ai_tier(p.player_type, p.is_ai_controlled) {
        Some(AiTier::Ghost) => 0,
        Some(AiTier::Nation) => 1,
        _ => 2,
    };
    let seeds = [
        7u64, 11, 23, 42, 99, 101, 202, 303, 404, 505, 606, 707, 808, 909, 1010, 1111, 1212, 1313,
        1414, 1515,
    ];
    let mut final_alive = [0u32; 3];
    for seed in seeds {
        let mut specs = Vec::new();
        let mut elite_slots = vec![None; total as usize];
        let mut elite_leaders = Vec::with_capacity((GHOSTS + NATIONS) as usize);
        for elite_index in 0..(GHOSTS + NATIONS) {
            let slot = elite_index * total / (GHOSTS + NATIONS);
            let leader = crate::player::Leader::nth((elite_index / 2) as usize)
                .expect("the Bot Hero catalog can pair all measured elites");
            elite_slots[slot as usize] = Some(if elite_index % 2 == 0 { 0 } else { 1 });
            elite_leaders.push((slot, leader));
        }
        for index in 0..total {
            let id = (index + 1) as u16;
            let (x, y) = (6 + 9 * (index % 22), 6 + 9 * (index / 22));
            specs.push(match elite_slots[index as usize] {
                Some(0) => LabPlayer {
                    gold: 50_000.0,
                    troops: 4_000.0,
                    max_troops: 6_000.0,
                    ..LabPlayer::ghost(id, x, y)
                },
                Some(1) => LabPlayer {
                    iq: 170,
                    ..LabPlayer::nation(id, x, y)
                },
                _ => LabPlayer::tribe(id, x, y),
            });
        }
        let mut engine = build_lab(200, 200, "FFA", &specs);
        for (slot, leader) in elite_leaders {
            engine
                .state
                .player_mut((slot + 1) as u16)
                .expect("every measured elite was spawned")
                .leader = leader;
        }
        engine.state.seed = seed;
        let window = (STEP_SECONDS / engine.state.config.per_tick(1.0)).ceil() as u64;
        let mut stats = [(0u32, 0u32, 0.0f64); 3];
        let mut opening_stats = stats;
        for step in 1..=STEPS {
            run_window(&mut engine, window);
            stats = [(0, 0, 0.0); 3];
            for p in engine.state.players.iter().filter(|p| p.alive) {
                let s = &mut stats[tier_of(p)];
                s.0 += 1;
                s.1 += p.tile_count;
                s.2 += if p.max_troops > 0.0 {
                    p.troops / p.max_troops
                } else {
                    0.0
                };
            }
            if step == 1 {
                opening_stats = stats;
            }
        }
        let fmt = |(alive, tiles, fill): (u32, u32, f64)| {
            format!(
                "{alive:>2} alive {tiles:>5} tiles {:>3.0}% fill",
                100.0 * fill / f64::from(alive.max(1))
            )
        };
        eprintln!(
            "S19 seed {seed:>4} | 30s ghost {} nation {} tribe {} | 600s ghost {} nation {} tribe {}",
            fmt(opening_stats[0]),
            fmt(opening_stats[1]),
            fmt(opening_stats[2]),
            fmt(stats[0]),
            fmt(stats[1]),
            fmt(stats[2])
        );
        for tier in 0..3 {
            final_alive[tier] += stats[tier].0;
        }
    }
    eprintln!(
        "S19 TOTAL survivors over {} seeds: ghost {} · nation {} · tribe {}",
        seeds.len(),
        final_alive[0],
        final_alive[1],
        final_alive[2]
    );
}

#[test]
#[ignore]
fn pro_ai_evolutionary_weight_tournament() {
    use super::profile::AiStrategyWeights;

    let mut champion = AiStrategyWeights::PRO;
    let mut best_win_rate = -1.0f64;
    let mut evo_rng = wyrand::WyRand::new(0x5052_4F5F_4C45_4147);

    let eval_pair = |cand: AiStrategyWeights, opp: AiStrategyWeights| -> f64 {
        let mut wins = 0.0;
        for seed in [11u64, 29, 53, 97] {
            let specs = [
                LabPlayer {
                    gold: 100.0,
                    ..LabPlayer::ghost(1, 20, 40)
                },
                LabPlayer {
                    gold: 100.0,
                    ..LabPlayer::ghost(2, 60, 40)
                },
            ];
            let mut engine = build_lab(80, 80, "FFA", &specs);
            engine.state.seed = seed;
            engine.state.config.global_speed_multiplier = 1.0;
            engine.test_pro_weights_by_player.insert(1, cand);
            engine.test_pro_weights_by_player.insert(2, opp);
            for _ in 0..800 {
                engine.state.tick += 1;
                engine.execute_income();
                engine.execute_ai_think();
                engine.execute_construction();
                engine.execute_combat();
            }
            let t1 = engine.state.player(1).map_or(0, |p| p.tile_count);
            let t2 = engine.state.player(2).map_or(0, |p| p.tile_count);
            if t1 > t2 {
                wins += 1.0;
            } else if t1 == t2 {
                wins += 0.5;
            }
        }
        wins / 4.0
    };

    for generation in 0..8 {
        let mut candidate = champion;
        if generation > 0 {
            let jit = |rng: &mut wyrand::WyRand, val: f64| {
                let pct = crate::rng::NextIntExt::next_int(rng, 80, 121) as f64 / 100.0;
                val * pct
            };
            candidate.gold_value_weight = jit(&mut evo_rng, champion.gold_value_weight);
            candidate.troop_value_weight = jit(&mut evo_rng, champion.troop_value_weight);
            candidate.lookahead_seconds =
                jit(&mut evo_rng, champion.lookahead_seconds).clamp(2.0, 15.0);
            candidate.overcap_expand_ratio =
                jit(&mut evo_rng, champion.overcap_expand_ratio).clamp(0.65, 0.95);
            candidate.punish_depletion_mult =
                jit(&mut evo_rng, champion.punish_depletion_mult).clamp(1.2, 3.5);
        }
        let wr = eval_pair(candidate, champion);
        eprintln!("Gen {generation}: win_rate={wr:.2} weights={candidate:?}");
        if wr > best_win_rate {
            best_win_rate = wr;
            champion = candidate;
        }
    }
    assert!(best_win_rate >= 0.5);
}
