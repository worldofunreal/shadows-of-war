use clap::Parser;
use sow_core::engine::{SowEngine, TickProfile};
use sow_core::era::{CouncilAttack, CouncilEconomy};
use sow_core::game::{GamePhase, GameState};
use sow_core::game_config::{BotDifficulty, GameConfig};
use sow_core::maps::load_map_from_payload;
use sow_core::player::Player;
use sow_core::protocol::{GameplayIntent, StampedIntent};
use sow_core::water_components::WaterComponents;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Parser, Debug)]
#[command(name = "sow-prof", about = "Headless simulation profiler for Shadows of War")]
struct Args {
    /// Path to map.bin or map.bin.br
    #[arg(long, default_value = "assets/maps/world/map.bin")]
    map: PathBuf,

    /// Total players/entities to spawn
    #[arg(long, default_value_t = 1000)]
    players: u16,

    /// Human players with active Council (Balanced econ + Balanced attack)
    #[arg(long, default_value_t = 50)]
    humans: u16,

    /// Disconnected / AI-controlled Ghost humans
    #[arg(long, default_value_t = 150)]
    ghosts: u16,

    /// Nation AI bots
    #[arg(long, default_value_t = 200)]
    nations: u16,

    /// Number of simulation ticks to profile
    #[arg(long, default_value_t = 600)]
    ticks: u64,

    /// Deterministic RNG seed
    #[arg(long, default_value_t = 0x5057_1000)]
    seed: u64,

    /// Bot difficulty ("vanilla" or "terminator")
    #[arg(long, default_value = "vanilla")]
    difficulty: String,

    /// Optional starting gold override
    #[arg(long)]
    starting_gold: Option<f64>,

    /// Emit JSON summary instead of human-readable tables
    #[arg(long)]
    json: bool,
}

fn stats_ms(slice: &[TickProfile], extract: fn(&TickProfile) -> u64) -> (f64, f64, f64) {
    if slice.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mut vals: Vec<u64> = slice.iter().map(extract).collect();
    vals.sort_unstable();
    let at = |q: f64| vals[((vals.len() as f64 * q).ceil() as usize).saturating_sub(1)];
    let to_ms = |us: u64| ((us as f64) / 10.0).round() / 100.0;
    (to_ms(at(0.50)), to_ms(at(0.95)), to_ms(*vals.last().unwrap_or(&0)))
}

fn print_stage_table(label: &str, slice: &[TickProfile]) {
    if slice.is_empty() {
        return;
    }
    let first_t = slice.first().map_or(0, |p| p.tick);
    let last_t = slice.last().map_or(0, |p| p.tick);
    let last = slice.last().unwrap();
    let max_slots = slice.iter().map(|p| p.ai.slots_total).max().unwrap_or(0);
    let max_council = slice.iter().map(|p| p.ai.slots_council).max().unwrap_or(0);

    println!("\n=== {label} (ticks {first_t}..={last_t}, n={}) ===", slice.len());
    println!(
        "  End counts: alive={} blds={} ports={} atks={} ships=(T:{} W:{} X:{}) emotes={} borders={} dirty_last={} max_ai_slots={}(council={})",
        last.alive_players,
        last.buildings,
        last.ports,
        last.attacks,
        last.trade_ships,
        last.warships,
        last.transports,
        last.ai.active_emotes,
        last.total_border_tiles,
        last.dirty_tile_updates,
        max_slots,
        max_council,
    );

    let rows: [(&str, fn(&TickProfile) -> u64); 15] = [
        ("tick_total", |p| p.total_us),
        ("income", |p| p.income_us),
        ("ai_think", |p| p.ai_think_us),
        ("construction", |p| p.construction_us),
        ("projectiles", |p| p.projectiles_us),
        ("sam", |p| p.sam_us),
        ("combat", |p| p.combat_us),
        ("sync_buildings", |p| p.sync_buildings_us),
        ("trade_ships", |p| p.trade_ships_us),
        ("fleets", |p| p.fleets_us),
        ("auto_emotes", |p| p.auto_emotes_us),
        ("check_winner", |p| p.check_winner_us),
        ("telemetry", |p| p.telemetry_us),
        ("alliances_decay", |p| p.alliances_decay_us),
        ("build_snapshot", |p| p.snapshot_us),
    ];

    println!("  Core Phases (p50 / p95 / max ms):");
    for (name, f) in rows {
        let (p50, p95, mx) = stats_ms(slice, f);
        if mx > 0.0 || matches!(name, "tick_total" | "ai_think" | "combat" | "build_snapshot") {
            println!("    {name:<16} {p50:>6.2} / {p95:>6.2} / {mx:>7.2}");
        }
    }

    let ai_rows: [(&str, fn(&TickProfile) -> u64); 11] = [
        ("ai.schedule", |p| p.ai.schedule_us),
        ("ai.emotes", |p| p.ai.emotes_us),
        ("ai.cache_refresh", |p| p.ai.cache_refresh_us),
        ("ai.diplomacy_idx", |p| p.ai.diplomacy_index_us),
        ("ai.council_build", |p| p.ai.council_build_us),
        ("ai.council_combat", |p| p.ai.council_combat_us),
        ("ai.bot_build", |p| p.ai.bot_build_us),
        ("ai.bot_combat", |p| p.ai.bot_combat_us),
        ("ai.bot_diplomacy", |p| p.ai.bot_diplomacy_us),
        ("ai.bot_fleets", |p| p.ai.bot_fleets_us),
        ("ai.apply_intents", |p| p.ai.apply_intents_us),
    ];

    println!("  AI Breakdown (p50 / p95 / max ms):");
    for (name, f) in ai_rows {
        let (p50, p95, mx) = stats_ms(slice, f);
        println!("    {name:<18} {p50:>6.2} / {p95:>6.2} / {mx:>7.2}");
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let raw = std::fs::read(&args.map)?;
    let map_file = load_map_from_payload(&raw)?;
    let (w, h) = (map_file.width, map_file.height);

    let mut cfg = GameConfig::default();
    cfg.map_width = w;
    cfg.map_height = h;
    cfg.railways_enabled = false;
    cfg.buildings_enabled = true;
    cfg.bot_difficulty = if args.difficulty.eq_ignore_ascii_case("terminator") {
        BotDifficulty::Terminator
    } else {
        BotDifficulty::Vanilla
    };
    if let Some(gold) = args.starting_gold {
        cfg.starting_gold = gold;
    }

    let mut state = GameState::new(args.seed, w, h, cfg.clone());
    if map_file.terrain.len() != state.map.terrain.len() {
        return Err(format!(
            "terrain len mismatch: expected {}, got {}",
            state.map.terrain.len(),
            map_file.terrain.len()
        )
        .into());
    }
    for (dst, &byte) in state.map.terrain.iter_mut().zip(map_file.terrain.iter()) {
        *dst = sow_core::map::MapTile::from_byte(byte);
    }
    state.total_land_tiles = map_file.num_land_tiles.max(1);
    state.phase = GamePhase::Playing;

    let water_start = Instant::now();
    let water = WaterComponents::compute(&state.map, |_| {});
    let water_ms = water_start.elapsed().as_secs_f64() * 1000.0;

    let mut land_coords: Vec<(u32, u32)> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| state.map.terrain[state.map.ref_id(x, y)].is_land())
        .collect();

    let total_players = args.players.min(land_coords.len() as u16);
    let stride = (land_coords.len() / usize::from(total_players.max(1))).max(1);
    let mut spawn_slots: Vec<(u32, u32)> = (0..usize::from(total_players))
        .map(|idx| land_coords[(idx * stride) % land_coords.len()])
        .collect();

    // Deterministically shuffle spawn coordinates so Humans/Ghosts/Nations/Tribes are interleaved across the whole map.
    let mut rng_state = args.seed ^ 0x9E37_79B9_7F4A_7C15;
    for i in (1..spawn_slots.len()).rev() {
        rng_state ^= rng_state << 13;
        rng_state ^= rng_state >> 7;
        rng_state ^= rng_state << 17;
        let j = (rng_state as usize) % (i + 1);
        spawn_slots.swap(i, j);
    }

    let humans = args.humans.min(total_players);
    let ghosts = args.ghosts.min(total_players - humans);
    let nations = args.nations.min(total_players - humans - ghosts);
    let tribes = total_players - humans - ghosts - nations;

    let mut spawned = 0u16;
    let mut human_ids = Vec::with_capacity(usize::from(humans));
    let mut fallback_cursor = 0usize;
    for (idx, &(sx, sy)) in spawn_slots.iter().enumerate() {
        let (x, y) = if state.map.owner_id(sx, sy) == 0 {
            (sx, sy)
        } else {
            let mut found = None;
            while fallback_cursor < land_coords.len() {
                let cand = land_coords[(fallback_cursor * 131) % land_coords.len()];
                fallback_cursor += 1;
                if state.map.owner_id(cand.0, cand.1) == 0 {
                    found = Some(cand);
                    break;
                }
            }
            let Some(coord) = found else {
                continue;
            };
            coord
        };
        let pid = (idx + 1) as u16;
        let color = [
            ((pid * 53) % 200 + 30) as f32 / 255.0,
            ((pid * 97) % 200 + 30) as f32 / 255.0,
            ((pid * 149) % 200 + 30) as f32 / 255.0,
        ];
        let mut player = if idx < usize::from(humans) {
            human_ids.push(pid);
            Player::new_human(pid, format!("H{pid}"), color, &cfg)
        } else if idx < usize::from(humans + ghosts) {
            let mut g = Player::new_human(pid, format!("G{pid}"), color, &cfg);
            g.is_ai_controlled = true;
            g
        } else if idx < usize::from(humans + ghosts + nations) {
            Player::new_nation(pid, format!("N{pid}"), color, &cfg)
        } else {
            Player::new_bot(pid, format!("T{pid}"), color, &cfg)
        };
        if let Some(gold) = args.starting_gold {
            player.gold = gold;
        }
        state.register_player(player);
        state.place_spawn(pid, x, y);
        spawned += 1;
    }

    let mut engine = SowEngine::new(state, water);
    let council_mask =
        (CouncilEconomy::Balanced as u8) | ((CouncilAttack::Balanced as u8) << 2) | (1 << 4);
    let council_intents: Vec<StampedIntent> = human_ids
        .iter()
        .map(|&pid| StampedIntent {
            player_id: pid,
            intent: GameplayIntent::SetCouncilMask { mask: council_mask },
        })
        .collect();
    engine.apply_intents(&council_intents);

    let mut profiles = Vec::with_capacity(args.ticks as usize);
    let sim_start = Instant::now();
    let origin = Instant::now();
    for _ in 0..args.ticks {
        let mut prof = engine.tick_profiled(|| origin.elapsed().as_micros() as u64);
        let s0 = Instant::now();
        let snap = engine.build_snapshot();
        prof.snapshot_us = s0.elapsed().as_micros() as u64;
        prof.dirty_tile_updates = snap.dirty_tiles.len().min(u32::MAX as usize) as u32;
        profiles.push(prof);
    }
    let sim_wall_ms = sim_start.elapsed().as_secs_f64() * 1000.0;

    if args.json {
        let (tot_p50, tot_p95, tot_max) = stats_ms(&profiles, |p| p.total_us);
        let (ai_p50, ai_p95, ai_max) = stats_ms(&profiles, |p| p.ai_think_us);
        let (cmb_p50, cmb_p95, cmb_max) = stats_ms(&profiles, |p| p.combat_us);
        let (flt_p50, flt_p95, flt_max) = stats_ms(&profiles, |p| p.fleets_us);
        let (snp_p50, snp_p95, snp_max) = stats_ms(&profiles, |p| p.snapshot_us);
        let last = profiles.last().copied().unwrap_or_default();
        println!(
            "{}",
            serde_json::json!({
                "map": args.map,
                "dims": [w, h],
                "land_tiles": land_coords.len(),
                "spawned": spawned,
                "mix": { "humans": humans, "ghosts": ghosts, "nations": nations, "tribes": tribes },
                "ticks": args.ticks,
                "sim_wall_ms": (sim_wall_ms * 10.0).round() / 10.0,
                "tick_total_ms": [tot_p50, tot_p95, tot_max],
                "ai_think_ms": [ai_p50, ai_p95, ai_max],
                "combat_ms": [cmb_p50, cmb_p95, cmb_max],
                "fleets_ms": [flt_p50, flt_p95, flt_max],
                "snapshot_ms": [snp_p50, snp_p95, snp_max],
                "end_counts": {
                    "alive": last.alive_players,
                    "buildings": last.buildings,
                    "attacks": last.attacks,
                    "ships": last.trade_ships + last.warships + last.transports,
                }
            })
        );
        return Ok(());
    }

    println!(
        "sow-prof | map={} ({w}x{h}, land={}) | water={water_ms:.1}ms | spawned={spawned} (H={humans} G={ghosts} N={nations} T={tribes}) | diff={} | ticks={} | wall={sim_wall_ms:.1}ms",
        args.map.display(),
        land_coords.len(),
        args.difficulty,
        args.ticks
    );

    print_stage_table("OVERALL", &profiles);
    let third = (profiles.len() / 3).max(1);
    if profiles.len() >= 9 {
        print_stage_table("EARLY", &profiles[..third]);
        print_stage_table("MID", &profiles[third..2 * third]);
        print_stage_table("LATE", &profiles[2 * third..]);
    }

    let mut worst = profiles.clone();
    worst.sort_unstable_by(|a, b| b.total_us.cmp(&a.total_us));
    println!("\n=== TOP 5 SLOWEST TICKS ===");
    for p in worst.iter().take(5) {
        println!(
            "  tick={:<4} tot={:>6.2}ms (inc={:.2} ai={:.2} [sch={:.2} em={:.2} cac={:.2} cb={:.2} cc={:.2} bb={:.2} bc={:.2} bd={:.2} bf={:.2} app={:.2}] con={:.2} cmb={:.2} syn={:.2} flt={:.2} snp={:.2}) | alive={} sl={}({}) blds={} atks={} dt={}",
            p.tick,
            p.total_us as f64 / 1000.0,
            p.income_us as f64 / 1000.0,
            p.ai_think_us as f64 / 1000.0,
            p.ai.schedule_us as f64 / 1000.0,
            p.ai.emotes_us as f64 / 1000.0,
            p.ai.cache_refresh_us as f64 / 1000.0,
            p.ai.council_build_us as f64 / 1000.0,
            p.ai.council_combat_us as f64 / 1000.0,
            p.ai.bot_build_us as f64 / 1000.0,
            p.ai.bot_combat_us as f64 / 1000.0,
            p.ai.bot_diplomacy_us as f64 / 1000.0,
            p.ai.bot_fleets_us as f64 / 1000.0,
            p.ai.apply_intents_us as f64 / 1000.0,
            p.construction_us as f64 / 1000.0,
            p.combat_us as f64 / 1000.0,
            p.sync_buildings_us as f64 / 1000.0,
            p.fleets_us as f64 / 1000.0,
            p.snapshot_us as f64 / 1000.0,
            p.alive_players,
            p.ai.slots_total,
            p.ai.slots_council,
            p.buildings,
            p.attacks,
            p.dirty_tile_updates,
        );
    }

    Ok(())
}
