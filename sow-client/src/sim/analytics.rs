use sow_data::profile::{
    MatchAnalytics, MatchAnalyticsPlayer, MatchCombatSample, MatchCouncilMode, MatchEraChoice,
    MatchPlayerSnapshot,
};

#[derive(Default)]
struct CombatAccumulator {
    attack_multiplier_total: f64,
    defense_multiplier_total: f64,
    troops_committed_total: f64,
    attacker_troops_lost: f64,
    defender_troops_lost: f64,
    tiles_captured: u32,
}

pub(crate) struct MatchAnalyticsCollector {
    report: MatchAnalytics,
    player_indexes: std::collections::BTreeMap<u16, usize>,
    next_sample_tick: u64,
    sample_interval_ticks: u64,
    combat_rows: std::collections::BTreeMap<(u32, u16, u16), CombatAccumulator>,
    combat_rows_truncated: bool,
    last_council_modes: std::collections::BTreeMap<u16, (String, String, u16)>,
    final_report_sent: bool,
}

impl MatchAnalyticsCollector {
    const SAMPLE_INTERVAL_SECONDS: u16 = 10;
    const MAX_COMBAT_ROWS: usize = 100_000;

    pub(crate) fn new(
        match_id: String,
        engine: &sow_core::engine::SowEngine,
    ) -> Self {
        let config = &engine.state.config;
        let seconds_per_tick = config.per_tick(1.0);
        let sample_interval_ticks = if seconds_per_tick.is_finite() && seconds_per_tick > 0.0 {
            (f64::from(Self::SAMPLE_INTERVAL_SECONDS) / seconds_per_tick)
                .ceil()
                .max(1.0) as u64
        } else {
            1
        };
        let players = engine
            .state
            .players
            .iter()
            .map(|player| MatchAnalyticsPlayer {
                player_id: player.id,
                name: sow_core::player::display_name(
                    player.id,
                    &player.name,
                    player.player_type,
                ),
                player_type: format!("{:?}", player.player_type),
                leader: player.leader.art_slug().to_string(),
                team: player.team.map(|team| format!("{team:?}")),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        let player_indexes = players
            .iter()
            .enumerate()
            .map(|(index, player)| (player.player_id, index))
            .collect();
        let mut collector = Self {
            report: MatchAnalytics {
                schema_version: 1,
                match_id,
                sample_interval_seconds: Self::SAMPLE_INTERVAL_SECONDS,
                duration_seconds: 0,
                game_speed_multiplier: config.global_speed_multiplier as f32,
                players,
                combat: Vec::new(),
                combat_rows_truncated: false,
            },
            player_indexes,
            next_sample_tick: sample_interval_ticks,
            sample_interval_ticks,
            combat_rows: std::collections::BTreeMap::new(),
            combat_rows_truncated: false,
            last_council_modes: std::collections::BTreeMap::new(),
            final_report_sent: false,
        };
        for player_id in collector.player_indexes.keys().copied().collect::<Vec<_>>() {
            collector.record_council_mode(engine, player_id);
        }
        collector.record_snapshots(engine);
        collector
    }

    fn council_mode(
        cards: &sow_core::era::PlayerEraCards,
        config: &sow_core::game_config::GameConfig,
    ) -> (String, String, u16) {
        let economy = match cards.council_economy() {
            sow_core::era::CouncilEconomy::Off => "off",
            sow_core::era::CouncilEconomy::Balanced => "balanced",
            sow_core::era::CouncilEconomy::Gold => "gold",
            sow_core::era::CouncilEconomy::Troops => "troops",
        };
        let attack = match cards.council_attack() {
            sow_core::era::CouncilAttack::Off => "off",
            sow_core::era::CouncilAttack::Passive => "passive",
            sow_core::era::CouncilAttack::Balanced => "balanced",
            sow_core::era::CouncilAttack::Aggressive => "aggressive",
        };
        let interval = (cards.council_gold_ticks() as f64 * config.per_tick(1.0))
            .round()
            .clamp(0.0, f64::from(u16::MAX)) as u16;
        (economy.to_string(), attack.to_string(), interval)
    }

    fn record_council_mode(&mut self, engine: &sow_core::engine::SowEngine, player_id: u16) {
        let Some(cards) = engine.eras.player(player_id) else {
            return;
        };
        let mode = Self::council_mode(cards, &engine.state.config);
        if self.last_council_modes.get(&player_id) == Some(&mode) {
            return;
        }
        let Some(&index) = self.player_indexes.get(&player_id) else {
            return;
        };
        self.report.players[index]
            .council_modes
            .push(MatchCouncilMode {
                tick: engine.state.tick,
                economy: mode.0.clone(),
                attack: mode.1.clone(),
                gold_interval_seconds: mode.2,
            });
        self.last_council_modes.insert(player_id, mode);
    }

    fn record_era_choices(&mut self, engine: &sow_core::engine::SowEngine) {
        for (&player_id, cards) in &engine.eras.players {
            let Some(&index) = self.player_indexes.get(&player_id) else {
                continue;
            };
            for (era_index, card) in cards.slots.iter().enumerate() {
                let Some(card) = card else { continue };
                let era = sow_core::era::Era::from_index(era_index as u8)
                    .map(|era| era.key().to_string())
                    .unwrap_or_default();
                if self.report.players[index]
                    .era_choices
                    .iter()
                    .any(|choice| choice.era == era && choice.card == card.key())
                {
                    continue;
                }
                self.report.players[index]
                    .era_choices
                    .push(MatchEraChoice {
                        tick: engine.state.tick,
                        era,
                        card: card.key().to_string(),
                    });
            }
        }
    }

    pub(crate) fn collect_turn(
        &mut self,
        engine: &sow_core::engine::SowEngine,
        turn: &sow_core::protocol::Turn,
    ) {
        for intent in &turn.intents {
            match &intent.intent {
                sow_core::protocol::GameplayIntent::SetCouncilMask { .. } => {
                    self.record_council_mode(engine, intent.player_id);
                }
                sow_core::protocol::GameplayIntent::ChooseEraCard { .. }
                | sow_core::protocol::GameplayIntent::SwapEraPolicy { .. } => {
                    self.record_era_choices(engine);
                }
                _ => {}
            }
        }
        self.collect_tick(engine);
    }

    fn collect_tick(&mut self, engine: &sow_core::engine::SowEngine) {
        let seconds_per_tick = engine.state.config.per_tick(1.0);
        let elapsed = engine.state.tick as f64 * seconds_per_tick;
        let window_seconds = ((elapsed / f64::from(Self::SAMPLE_INTERVAL_SECONDS)).floor()
            * f64::from(Self::SAMPLE_INTERVAL_SECONDS))
            .clamp(0.0, f64::from(u32::MAX)) as u32;
        for (&(attacker_id, defender_id), sample) in &engine.match_combat_by_pair {
            let key = (window_seconds, attacker_id, defender_id);
            if !self.combat_rows.contains_key(&key)
                && self.combat_rows.len() >= Self::MAX_COMBAT_ROWS
            {
                self.combat_rows_truncated = true;
                continue;
            }
            let row = self.combat_rows.entry(key).or_default();
            row.attack_multiplier_total += sample.attack_multiplier_total;
            row.defense_multiplier_total += sample.defense_multiplier_total;
            row.troops_committed_total += sample.troops_committed_total;
            row.attacker_troops_lost += sample.attacker_troops_lost;
            row.defender_troops_lost += sample.defender_troops_lost;
            row.tiles_captured = row.tiles_captured.saturating_add(sample.tiles_captured);
        }
        if engine.state.tick >= self.next_sample_tick {
            self.record_snapshots(engine);
            self.next_sample_tick = engine.state.tick.saturating_add(self.sample_interval_ticks);
        }
    }

    fn record_snapshots(&mut self, engine: &sow_core::engine::SowEngine) {
        self.record_era_choices(engine);
        let mut trade_ships = std::collections::HashMap::<u16, u32>::new();
        for fleet in engine.fleets.iter().filter(|fleet| {
            fleet.unit_type == sow_core::game::UnitType::TradeShip
                && fleet.captured_trade_return.is_none()
        }) {
            *trade_ships.entry(fleet.owner_id).or_default() += 1;
        }
        let total_land_tiles = engine.state.total_land_tiles;
        let time_seconds = (engine.state.tick as f64 * engine.state.config.per_tick(1.0))
            .round()
            .clamp(0.0, f64::from(u32::MAX)) as u32;
        for player in &engine.state.players {
            let Some(&index) = self.player_indexes.get(&player.id) else {
                continue;
            };
            self.record_council_mode(engine, player.id);
            let rates = sow_core::execution::income_rates::player_income_rates(
                engine,
                player.id,
                trade_ships.get(&player.id).copied().unwrap_or_default(),
            )
            .unwrap_or_default();
            let cards = engine.eras.player(player.id);
            let era_cards_mask = cards.map_or(0, |cards| {
                cards
                    .held()
                    .fold(0_u32, |mask, card| mask | (1_u32 << card as u8))
            });
            let finite = |value: f64| if value.is_finite() { value } else { 0.0 };
            self.report.players[index].snapshots.push(MatchPlayerSnapshot {
                tick: engine.state.tick,
                time_seconds,
                troops: finite(player.troops),
                gold: finite(player.gold),
                territory_tiles: player.tile_count,
                territory_percent: if total_land_tiles == 0 {
                    0.0
                } else {
                    player.tile_count as f32 * 100.0 / total_land_tiles as f32
                },
                troops_per_second: finite(rates.troops_per_second),
                gold_per_second: finite(rates.gold_per_second),
                era_points: cards.map_or(0, |cards| cards.points),
                era_cards_mask,
                council_economy: cards.map(|cards| {
                    Self::council_mode(cards, &engine.state.config).0
                }),
                council_attack: cards.map(|cards| {
                    Self::council_mode(cards, &engine.state.config).1
                }),
            });
        }
    }

    fn ensure_final_snapshot(&mut self, engine: &sow_core::engine::SowEngine) {
        if self.report.players.iter().all(|player| {
            player
                .snapshots
                .last()
                .is_none_or(|snapshot| snapshot.tick != engine.state.tick)
        }) {
            self.record_snapshots(engine);
        }
    }

    pub(crate) fn take_final_report(
        &mut self,
        engine: &sow_core::engine::SowEngine,
    ) -> Option<MatchAnalytics> {
        if self.final_report_sent || engine.state.phase != sow_core::game::GamePhase::GameOver {
            return None;
        }
        self.ensure_final_snapshot(engine);
        self.final_report_sent = true;
        let duration_seconds = (engine.state.tick as f64 * engine.state.config.per_tick(1.0))
            .round()
            .clamp(0.0, f64::from(u32::MAX)) as u32;
        Some(self.public_report(duration_seconds))
    }

    fn public_report(&self, duration_seconds: u32) -> MatchAnalytics {
        let mut report = self.report.clone();
        report.duration_seconds = duration_seconds;
        report.combat_rows_truncated = self.combat_rows_truncated;
        report.combat = self
            .combat_rows
            .iter()
            .map(|(&(time_seconds, attacker_id, defender_id), row)| {
                let count = f64::from(row.tiles_captured.max(1));
                MatchCombatSample {
                    time_seconds,
                    attacker_id,
                    defender_id,
                    attack_multiplier: row.attack_multiplier_total / count,
                    defense_multiplier: row.defense_multiplier_total / count,
                    average_troops_committed: row.troops_committed_total / count,
                    attacker_troops_lost: row.attacker_troops_lost,
                    defender_troops_lost: row.defender_troops_lost,
                    tiles_captured: row.tiles_captured,
                }
            })
            .collect();
        report
    }
}
