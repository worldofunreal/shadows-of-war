//! The local player's captured buildings on their way back to full output
//! (docs/building-yield.md): what the map paints on them. Only their own; rivals' are skipped.

use std::collections::HashMap;

use sow_core::engine::SowEngine;
use sow_core::game::BuildingKind;
use web_time::Instant;

use crate::render::motion::{
    BUILDING_DRAIN_SECS, BUILDING_REFILL_SECS, BuildingPowerMotion, building_drain_motion,
    building_refill_motion,
};

/// A capture older than this when first seen (a reload, a catch-up) skips its entrance.
const FRESH_TICKS: u64 = 10;

struct Entry {
    since_tick: u64,
    /// Share of its normal output it pays, `0..=1`.
    share: f32,
    entered: Option<Instant>,
    /// Back to full output: when, and whether an upgrade got it there.
    left: Option<(Instant, bool)>,
    seen_tick: u64,
}

#[derive(Default)]
pub(crate) struct CapturedRecovery {
    tick: Option<u64>,
    owner: u16,
    entries: HashMap<u64, Entry>,
}

/// How to paint one recovering building this frame.
pub(super) struct RecoveryPaint {
    pub motion: BuildingPowerMotion,
    /// Seconds since it recovered by waiting; an upgrade has its own celebration.
    pub restored: Option<f32>,
}

fn has_output(kind: BuildingKind) -> bool {
    !matches!(
        kind,
        BuildingKind::Tower | BuildingKind::SAM | BuildingKind::MissileSilo
    )
}

impl CapturedRecovery {
    /// Follow the engine once per tick; free while the player has no recent captures.
    pub(super) fn sync(&mut self, engine: Option<&SowEngine>, my_id: u16, now: Instant) {
        let Some(engine) = engine.filter(|_| my_id != 0) else {
            *self = Self::default();
            return;
        };
        let tick = engine.state.tick;
        if self.owner != my_id {
            self.entries.clear();
            self.owner = my_id;
        } else if self.tick == Some(tick) {
            return;
        }
        self.tick = Some(tick);
        let mine = |id: u64| {
            engine
                .buildings
                .binary_search_by_key(&id, |building| building.id)
                .ok()
                .map(|index| &engine.buildings[index])
                .filter(|building| building.owner_id == my_id && has_output(building.kind))
        };
        for (&id, captured) in &engine.captured_buildings {
            if captured.seconds_left(tick) == 0 || mine(id).is_none() {
                continue;
            }
            let fresh = || Entry {
                since_tick: captured.since_tick,
                share: 1.0,
                entered: (tick.saturating_sub(captured.since_tick) <= FRESH_TICKS).then_some(now),
                left: None,
                seen_tick: tick,
            };
            let entry = self.entries.entry(id).or_insert_with(fresh);
            if entry.since_tick != captured.since_tick {
                *entry = fresh();
            }
            entry.share = captured.recovery(tick) as f32;
            entry.seen_tick = tick;
        }
        self.entries.retain(|&id, entry| {
            if entry.seen_tick == tick {
                return true;
            }
            // Lost or destroyed: nothing of ours left to paint.
            if mine(id).is_none() {
                return false;
            }
            let (left, _) = *entry
                .left
                .get_or_insert_with(|| (now, !engine.captured_buildings.contains_key(&id)));
            now.saturating_duration_since(left).as_secs_f32() < BUILDING_REFILL_SECS
        });
    }

    pub(super) fn is_recovering(&self, id: u64) -> bool {
        self.entries
            .get(&id)
            .is_some_and(|entry| entry.left.is_none())
    }

    #[inline]
    pub(super) fn paint(
        &self,
        id: u64,
        now: Instant,
        reduced_motion: bool,
    ) -> Option<RecoveryPaint> {
        if self.entries.is_empty() {
            return None;
        }
        let entry = self.entries.get(&id)?;
        let age = |since: Instant| now.saturating_duration_since(since).as_secs_f32();
        if let Some((left, upgraded)) = entry.left {
            let elapsed = age(left);
            if reduced_motion || elapsed >= BUILDING_REFILL_SECS {
                return None;
            }
            return Some(RecoveryPaint {
                motion: building_refill_motion(elapsed, entry.share, upgraded),
                restored: (!upgraded).then_some(elapsed),
            });
        }
        let motion = match entry.entered.map(age) {
            Some(elapsed) if !reduced_motion && elapsed < BUILDING_DRAIN_SECS => {
                building_drain_motion(elapsed, entry.share)
            }
            _ => BuildingPowerMotion::still(entry.share),
        };
        Some(RecoveryPaint {
            motion,
            restored: None,
        })
    }
}
