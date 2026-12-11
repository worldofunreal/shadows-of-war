use super::{
    MapUpdateSample, MetricRing, ROLLING_PERF, StartupMetric, perf_capture_enabled, percentiles,
};

#[inline]
fn round2_ms(us: u64) -> f64 {
    ((us as f64) / 10.0).round() / 100.0
}

#[inline]
fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

impl MetricRing {
    fn summary_ms(&self) -> serde_json::Value {
        if self.len == 0 {
            return serde_json::json!({ "samples": 0, "p50_ms": 0.0, "p95_ms": 0.0, "max_ms": 0.0 });
        }
        let mut sorted = self.samples[..self.len].to_vec();
        let (p50, p95, max) = percentiles(&mut sorted);
        serde_json::json!({
            "samples": self.len,
            "p50_ms": round2_ms(p50),
            "p95_ms": round2_ms(p95),
            "max_ms": round2_ms(max),
        })
    }

    fn summary_raw(&self) -> serde_json::Value {
        if self.len == 0 {
            return serde_json::json!({ "samples": 0, "p50": 0, "p95": 0, "max": 0 });
        }
        let mut sorted = self.samples[..self.len].to_vec();
        let (p50, p95, max) = percentiles(&mut sorted);
        serde_json::json!({
            "samples": self.len,
            "p50": p50,
            "p95": p95,
            "max": max,
        })
    }
}

pub fn format_perf_report_json() -> String {
    let capture_enabled = perf_capture_enabled();
    ROLLING_PERF.with(|state| {
        let state = state.borrow();
        let mut frame = serde_json::Map::with_capacity(StartupMetric::ALL_NAMES.len() + 2);
        for (i, &name) in StartupMetric::ALL_NAMES.iter().enumerate() {
            frame.insert(name.to_string(), state.frame_rings[i].summary_ms());
        }
        let map_update_sample_json = |sample: &MapUpdateSample| {
            serde_json::json!({
                "duration_ms": round2_ms(sample.elapsed_us),
                "dirty_tile_updates": sample.dirty_tile_updates,
            })
        };
        frame.insert(
            "map_update_slowest_sample".into(),
            state.map_update_samples[..state.map_update_len]
                .iter()
                .max_by_key(|sample| sample.elapsed_us)
                .map_or(serde_json::Value::Null, map_update_sample_json),
        );
        frame.insert(
            "map_update_largest_batch".into(),
            state.map_update_samples[..state.map_update_len]
                .iter()
                .max_by_key(|sample| sample.dirty_tile_updates)
                .map_or(serde_json::Value::Null, map_update_sample_json),
        );

        let slice = &state.tick_profiles[..state.tick_len];
        let dirty_tile_updates = if slice.is_empty() {
            serde_json::json!({ "samples": 0, "p50": 0, "p95": 0, "max": 0 })
        } else {
            let mut counts: Vec<u64> = slice
                .iter()
                .map(|profile| u64::from(profile.dirty_tile_updates))
                .collect();
            let (p50, p95, max) = percentiles(&mut counts);
            serde_json::json!({ "samples": slice.len(), "p50": p50, "p95": p95, "max": max })
        };
        let phase_summary = |extract: fn(&sow_core::engine::TickProfile) -> u64| {
            if slice.is_empty() {
                return serde_json::json!({ "samples": 0, "p50_ms": 0.0, "p95_ms": 0.0, "max_ms": 0.0 });
            }
            let mut vals: Vec<u64> = slice.iter().map(extract).collect();
            let (p50, p95, max) = percentiles(&mut vals);
            serde_json::json!({
                "samples": slice.len(),
                "p50_ms": round2_ms(p50),
                "p95_ms": round2_ms(p95),
                "max_ms": round2_ms(max),
            })
        };
        let ai_count_summary = |extract: fn(&sow_core::engine::TickProfile) -> u32| {
            if slice.is_empty() {
                return serde_json::json!({ "latest": 0, "max": 0 });
            }
            let latest = state.last_profile.map_or(0, |p| extract(&p));
            let max = slice.iter().map(extract).max().unwrap_or(0);
            serde_json::json!({ "latest": latest, "max": max })
        };

        let ai = serde_json::json!({
            "schedule": phase_summary(|p| p.ai.schedule_us),
            "emotes": phase_summary(|p| p.ai.emotes_us),
            "cache_refresh": phase_summary(|p| p.ai.cache_refresh_us),
            "diplomacy_index": phase_summary(|p| p.ai.diplomacy_index_us),
            "council_build": phase_summary(|p| p.ai.council_build_us),
            "council_combat": phase_summary(|p| p.ai.council_combat_us),
            "bot_build": phase_summary(|p| p.ai.bot_build_us),
            "bot_combat": phase_summary(|p| p.ai.bot_combat_us),
            "bot_diplomacy": phase_summary(|p| p.ai.bot_diplomacy_us),
            "bot_fleets": phase_summary(|p| p.ai.bot_fleets_us),
            "apply_intents": phase_summary(|p| p.ai.apply_intents_us),
            "slots_total": ai_count_summary(|p| p.ai.slots_total),
            "slots_council": ai_count_summary(|p| p.ai.slots_council),
            "slots_ghost": ai_count_summary(|p| p.ai.slots_ghost),
            "slots_nation": ai_count_summary(|p| p.ai.slots_nation),
            "slots_tribe": ai_count_summary(|p| p.ai.slots_tribe),
            "decisions_applied": ai_count_summary(|p| p.ai.decisions_applied),
            "active_emotes": ai_count_summary(|p| p.ai.active_emotes),
        });

        let mut ticks_per_frame = state.ticks_per_frame.summary_raw();
        if let Some(obj) = ticks_per_frame.as_object_mut() {
            obj.insert(
                "catchup_frames".into(),
                serde_json::json!(state.catchup_frames),
            );
        }

        let sim = serde_json::json!({
            "total": phase_summary(|p| p.total_us),
            "income": phase_summary(|p| p.income_us),
            "ai_think": phase_summary(|p| p.ai_think_us),
            "ai": ai,
            "construction": phase_summary(|p| p.construction_us),
            "projectiles": phase_summary(|p| p.projectiles_us),
            "sam": phase_summary(|p| p.sam_us),
            "combat": phase_summary(|p| p.combat_us),
            "sync_buildings": phase_summary(|p| p.sync_buildings_us),
            "trade_ships": phase_summary(|p| p.trade_ships_us),
            "fleets": phase_summary(|p| p.fleets_us),
            "auto_emotes": phase_summary(|p| p.auto_emotes_us),
            "check_winner": phase_summary(|p| p.check_winner_us),
            "telemetry": phase_summary(|p| p.telemetry_us),
            "alliances_decay": phase_summary(|p| p.alliances_decay_us),
            "snapshot": phase_summary(|p| p.snapshot_us),
            "dirty_tile_updates": dirty_tile_updates,
            "ticks_per_frame": ticks_per_frame,
        });

        let counts = state.last_profile.map_or_else(
            || serde_json::json!(null),
            |p| {
                serde_json::json!({
                    "tick": p.tick,
                    "alive_players": p.alive_players,
                    "buildings": p.buildings,
                    "ports": p.ports,
                    "trade_ships": p.trade_ships,
                    "warships": p.warships,
                    "transports": p.transports,
                    "attacks": p.attacks,
                    "total_border_tiles": p.total_border_tiles,
                    "dirty_tile_updates": p.dirty_tile_updates,
                    "active_emotes": p.ai.active_emotes,
                })
            },
        );

        let elapsed_secs = state
            .capture_started_at
            .map_or(0.0, |t| t.elapsed().as_secs_f64())
            .max(0.001);
        let bridge = serde_json::json!({
            "payload_bytes": state.menu_payload_bytes.summary_raw(),
            "publish_count": state.menu_publish_count,
            "publish_hz": round2(state.menu_publish_count as f64 / elapsed_secs),
            "kb_per_sec": round2((state.menu_total_bytes as f64 / 1024.0) / elapsed_secs),
        });

        let g = &state.last_gpu;
        let mg = &state.max_gpu;
        let gpu = serde_json::json!({
            "latest": {
                "text_instances": g.text_instances,
                "text_bytes": g.text_bytes,
                "building_rendered": g.building_rendered,
                "mover_sprites": g.mover_sprites,
                "mover_trails": g.mover_trails,
                "nuke_sprites": g.nuke_sprites,
                "nuke_trails": g.nuke_trails,
                "blast_ground": g.blast_ground,
                "blast_air": g.blast_air,
                "map_owner_chunks": g.map_owner_chunks,
                "map_clock_chunks": g.map_clock_chunks,
                "map_capture_chunks": g.map_capture_chunks,
                "map_full_upload": g.map_full_upload,
                "capture_ramps": g.capture_ramps,
                "draw_passes": g.draw_passes,
                "camera_zoom": round2(f64::from(g.camera_zoom)),
            },
            "max": {
                "text_instances": mg.text_instances,
                "text_bytes": mg.text_bytes,
                "building_rendered": mg.building_rendered,
                "mover_sprites": mg.mover_sprites,
                "mover_trails": mg.mover_trails,
                "nuke_sprites": mg.nuke_sprites,
                "nuke_trails": mg.nuke_trails,
                "blast_ground": mg.blast_ground,
                "blast_air": mg.blast_air,
                "map_owner_chunks": mg.map_owner_chunks,
                "map_clock_chunks": mg.map_clock_chunks,
                "map_capture_chunks": mg.map_capture_chunks,
                "capture_ramps": mg.capture_ramps,
                "draw_passes": mg.draw_passes,
            },
            "map_full_uploads_in_window": state.map_full_uploads_in_window,
        });

        let spike_frames: Vec<_> = state
            .slowest_frames
            .iter()
            .map(|s| {
                serde_json::json!({
                    "tick": s.tick,
                    "frame_ms": round2_ms(s.frame_us),
                    "update_sim_ms": round2_ms(s.update_sim_us),
                    "world_render_ms": round2_ms(s.world_render_us),
                    "ui_render_ms": round2_ms(s.ui_render_us),
                    "gpu_wait_ms": round2_ms(s.gpu_wait_us),
                    "menu_publish_ms": round2_ms(s.menu_publish_us),
                    "ticks_processed": s.ticks_processed,
                    "dirty_tiles": s.dirty_tiles,
                    "text_instances": s.text_instances,
                })
            })
            .collect();
        let spike_ticks: Vec<_> = state
            .slowest_ticks
            .iter()
            .map(|p| {
                serde_json::json!({
                    "tick": p.tick,
                    "total_ms": round2_ms(p.total_us),
                    "ai_think_ms": round2_ms(p.ai_think_us),
                    "council_build_ms": round2_ms(p.ai.council_build_us),
                    "council_combat_ms": round2_ms(p.ai.council_combat_us),
                    "bot_build_ms": round2_ms(p.ai.bot_build_us),
                    "bot_combat_ms": round2_ms(p.ai.bot_combat_us),
                    "combat_ms": round2_ms(p.combat_us),
                    "fleets_ms": round2_ms(p.fleets_us),
                    "snapshot_ms": round2_ms(p.snapshot_us),
                    "slots": p.ai.slots_total,
                    "buildings": p.buildings,
                    "attacks": p.attacks,
                    "dirty_tiles": p.dirty_tile_updates,
                })
            })
            .collect();

        serde_json::json!({
            "capture_enabled": capture_enabled,
            "frame": frame,
            "sim": sim,
            "counts": counts,
            "bridge": bridge,
            "gpu": gpu,
            "spikes": {
                "frames": spike_frames,
                "ticks": spike_ticks,
            },
        })
        .to_string()
    })
}
