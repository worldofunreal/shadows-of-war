use crate::building::BuildingAggregate;
use crate::era::EraBonus;
use crate::game_config::GameConfig;
use crate::player::Leader;

#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerIncomeRates {
    pub troops_per_second: f64,
    pub gold_per_second: f64,
    pub hero_gold_per_second: f64,
}

/// Current per-second income for the same live engine state used by the HUD.
pub fn player_income_rates(
    engine: &crate::engine::SowEngine,
    player_id: u16,
    trade_ships: u32,
) -> Option<PlayerIncomeRates> {
    let player = engine.state.player(player_id)?;
    if !player.alive || player.tile_count == 0 {
        return Some(PlayerIncomeRates::default());
    }

    let config = &engine.state.config;
    let aggregate = engine
        .building_aggregates
        .get(player_id as usize)
        .copied()
        .unwrap_or_default();
    let (_, standards_troops) = imperial_standard_income(aggregate, player.leader, config);
    let council_multiplier = tafaifa_council_multiplier(
        player.leader,
        crate::execution::hero_effects::living_allies(&engine.state, player_id),
    );
    let bot_income_multiplier = if player.player_type == crate::player::PlayerType::Bot {
        0.75
    } else {
        1.0
    };
    let era = player.era_bonus;
    let troop_rate = (troop_income_per_second_with_era_bonus(
        player.tile_count,
        aggregate,
        player.leader,
        config,
        &era,
    ) * council_multiplier
        + alliance_troops_per_second(player.alliances.len(), player.leader, config)
        + standards_troops)
        * bot_income_multiplier
        * era.troops
        + trade_troops_per_second(trade_ships, player.leader, config);
    let hero_gold_rate = engine.hero_gold_per_second(player_id);
    let gold_rate = (gold_income_per_second(
        player.tile_count,
        aggregate,
        player.leader,
        config,
    ) * council_multiplier
        + alliance_gold_per_second(player.alliances.len(), player.leader, config))
        * bot_income_multiplier
        * era.gold
        + trade_income_per_second(trade_ships, player.leader, config)
        + hero_gold_rate;

    Some(PlayerIncomeRates {
        troops_per_second: troop_rate * config.global_speed_multiplier,
        gold_per_second: gold_rate * config.global_speed_multiplier,
        hero_gold_per_second: hero_gold_rate * config.global_speed_multiplier,
    })
}

#[inline]
fn territory_rate(tiles: u32, amount: f64, interval: u32) -> f64 {
    if interval == 0 {
        return 0.0;
    }
    tiles as f64 / interval as f64 * amount
}

/// Hero-only base income: `rate` times the hero's bonus, or nothing for other leaders.
#[inline]
fn hero_only_income(bonus: Option<f64>, rate: f64) -> f64 {
    bonus.map_or(0.0, |bonus| rate * bonus)
}

/// Per-second troop income before bot penalty and before `per_tick()` scaling.
pub fn troop_income_per_second(
    tiles_owned: u32,
    agg: BuildingAggregate,
    leader: Leader,
    cfg: &GameConfig,
) -> f64 {
    troop_income_per_second_with_era_bonus(tiles_owned, agg, leader, cfg, &EraBonus::default())
}

pub fn troop_income_per_second_with_era_bonus(
    tiles_owned: u32,
    agg: BuildingAggregate,
    leader: Leader,
    cfg: &GameConfig,
    era_bonus: &EraBonus,
) -> f64 {
    use crate::geo_entities::{District, Resource, Source};
    cfg.troop_base_income
        + cfg.city_troop_income
            * agg.city_income_level_weight
            * leader.resource_bonus_multiplier(Source::District(District::City), Resource::Troops)
        + cfg.military_camp_troop_income
            * agg.military_camp_troop_level_weight
            * era_bonus.military_camp_troop_multiplier
            * leader.resource_bonus_multiplier(
                Source::District(District::MilitaryCamp),
                Resource::Troops,
            )
        + cfg.farm_troop_income
            * agg.farm_troop_level_weight
            * era_bonus.farm_troop_multiplier
            * leader.resource_bonus_multiplier(Source::District(District::Farm), Resource::Troops)
        + cfg.port_troop_income
            * agg.port_income_level_weight
            * leader.resource_bonus_multiplier(Source::District(District::Port), Resource::Troops)
        + hero_only_income(
            leader.resource_bonus_hero_bonus(
                Source::District(District::TradingPost),
                Resource::Troops,
            ),
            cfg.hero_trading_post_troop_income * agg.trading_post_hero_level_weight,
        )
        + hero_only_income(
            leader.resource_bonus_hero_bonus(Source::District(District::Port), Resource::Troops),
            cfg.hero_port_troop_income * agg.port_hero_level_weight,
        )
        + territory_rate(
            tiles_owned,
            cfg.territory_troop_amount,
            cfg.territory_troop_tiles,
        ) * leader.resource_bonus_multiplier(Source::Territory, Resource::Troops)
}

/// Per-game-second income before NPC handicap and `per_tick()` scaling.
pub fn gold_income_per_second(
    tiles: u32,
    agg: BuildingAggregate,
    leader: Leader,
    cfg: &GameConfig,
) -> f64 {
    use crate::geo_entities::{District, Resource, Source};
    cfg.gold_base_income
        + cfg.city_gold_income
            * agg.city_gold_level_weight
            * leader.resource_bonus_multiplier(Source::District(District::City), Resource::Gold)
        + cfg.military_camp_gold_income
            * agg.military_camp_gold_level_weight
            * leader
                .resource_bonus_multiplier(Source::District(District::MilitaryCamp), Resource::Gold)
        + cfg.factory_gold_income * agg.factory_gold_level_weight
        + cfg.trading_post_gold_income
            * agg.trading_post_income_level_weight
            * leader
                .resource_bonus_multiplier(Source::District(District::TradingPost), Resource::Gold)
        + cfg.port_gold_income
            * agg.port_income_level_weight
            * leader.resource_bonus_multiplier(Source::District(District::Port), Resource::Gold)
        + hero_only_income(
            leader.resource_bonus_hero_bonus(Source::District(District::City), Resource::Gold),
            cfg.hero_city_gold_income * agg.city_gold_level_weight,
        )
        + territory_rate(tiles, cfg.territory_gold_amount, cfg.territory_gold_tiles)
            * leader.resource_bonus_multiplier(Source::Territory, Resource::Gold)
}

/// Multiplier for the ordinary income owned by Nafanua's player. Alliance
/// income, trade income, and other hero income remain separate from this rate.
pub fn tafaifa_council_multiplier(leader: Leader, living_allies: usize) -> f64 {
    match leader.ability() {
        crate::geo_entities::Ability::TafaifaCouncil { percent } if living_allies >= 3 => {
            1.0 + f64::from(percent) / 100.0
        }
        _ => 1.0,
    }
}

/// Extra gold and troops per game second from balanced active City, TradingPost, and MilitaryCamp levels.
pub fn imperial_standard_income(
    agg: BuildingAggregate,
    leader: Leader,
    cfg: &GameConfig,
) -> (f64, f64) {
    let crate::geo_entities::Ability::ImperialStandards { percent } = leader.ability() else {
        return (0.0, 0.0);
    };
    if !cfg.buildings_enabled
        || agg.city_levels == 0
        || agg.city_levels != agg.trading_post_levels
        || agg.city_levels != agg.military_camp_levels
    {
        return (0.0, 0.0);
    }
    let multiplier = f64::from(percent) / 100.0;
    (
        cfg.trading_post_gold_income * agg.trading_post_income_level_weight * multiplier,
        cfg.military_camp_troop_income * agg.military_camp_troop_level_weight * multiplier,
    )
}

/// Per-game-second gold from the player's active alliances, paid only to the hero
/// whose ability pays for them.
pub fn alliance_gold_per_second(alliances: usize, leader: Leader, cfg: &GameConfig) -> f64 {
    use crate::geo_entities::{Resource, Source};
    hero_only_income(
        leader.resource_bonus_hero_bonus(Source::Alliance, Resource::Gold),
        cfg.alliance_gold_income * alliances as f64,
    )
}

/// Per-game-second troops from the player's active alliances, paid only to the hero
/// whose ability pays for them.
pub fn alliance_troops_per_second(alliances: usize, leader: Leader, cfg: &GameConfig) -> f64 {
    use crate::geo_entities::{Resource, Source};
    hero_only_income(
        leader.resource_bonus_hero_bonus(Source::Alliance, Resource::Troops),
        cfg.alliance_troop_income * alliances as f64,
    )
}

#[inline]
pub fn trade_income_per_second(trade_ships: u32, leader: Leader, cfg: &GameConfig) -> f64 {
    use crate::geo_entities::{Resource, Source};
    f64::from(trade_ships)
        * cfg.trade_ship_gold_income
        * leader.resource_bonus_multiplier(Source::Trade, Resource::Gold)
}

/// Per-game-second troops from Trade Ships, paid only to the hero whose ability pays for them.
pub fn trade_troops_per_second(trade_ships: u32, leader: Leader, cfg: &GameConfig) -> f64 {
    use crate::geo_entities::{Resource, Source};
    hero_only_income(
        leader.resource_bonus_hero_bonus(Source::Trade, Resource::Troops),
        cfg.trade_troop_income * f64::from(trade_ships),
    )
}

/// Troops a conqueror gets for eliminating a player, paid only to the hero whose ability pays for them.
pub fn elimination_troop_bounty(leader: Leader, cfg: &GameConfig) -> f64 {
    use crate::geo_entities::{Resource, Source};
    hero_only_income(
        leader.resource_bonus_hero_bonus(Source::Elimination, Resource::Troops),
        cfg.elimination_troop_bounty,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building::BuildingAggregate;
    use crate::era::Card;

    fn default_cfg() -> GameConfig {
        GameConfig::default()
    }

    #[test]
    fn zero_tiles_base_only() {
        let cfg = default_cfg();
        let agg = BuildingAggregate::default();
        assert_eq!(
            troop_income_per_second(0, agg, Leader::of("caesar"), &cfg),
            cfg.troop_base_income
        );
        assert_eq!(
            gold_income_per_second(0, agg, Leader::of("caesar"), &cfg),
            cfg.gold_base_income
        );
    }

    #[test]
    fn territory_generates_one_gold_per_game_second_per_1024_tiles() {
        let cfg = default_cfg();
        let agg = BuildingAggregate::default();
        assert_eq!(
            gold_income_per_second(128, agg, Leader::of("caesar"), &cfg),
            cfg.gold_base_income + 0.125
        );
        assert_eq!(
            gold_income_per_second(1_024, agg, Leader::of("caesar"), &cfg),
            cfg.gold_base_income + 1.0
        );
        assert_eq!(
            gold_income_per_second(10_240, agg, Leader::of("caesar"), &cfg),
            cfg.gold_base_income + 10.0
        );
        assert_eq!(
            troop_income_per_second(400, agg, Leader::of("caesar"), &cfg),
            cfg.troop_base_income + 400.0 / 16.0 * 3.0
        );
    }

    #[test]
    fn base_and_trading_post_gold_match_game_time_balance_targets() {
        let cfg = default_cfg();
        let ticks_per_second = 1_000.0 / f64::from(cfg.tick_rate_ms);
        let gold_per_game_minute = |per_second| {
            cfg.per_tick(per_second) * ticks_per_second * 60.0 / cfg.global_speed_multiplier
        };

        assert!(
            (gold_per_game_minute(cfg.gold_base_income)
                - 60.0 / crate::game_config::NORMAL_GAME_SPEED)
                .abs()
                < 1e-9
        );
        assert!(
            (gold_per_game_minute(cfg.trading_post_gold_income)
                - 60.0 * (1.25 / crate::game_config::NORMAL_GAME_SPEED))
                .abs()
                < 1e-9
        );
        assert_eq!(
            cfg.global_speed_multiplier,
            crate::game_config::NORMAL_GAME_SPEED
        );
        assert_eq!(cfg.troop_base_income, 1_600.0);
        assert_eq!(
            cfg.city_troop_income,
            40.0 / crate::game_config::NORMAL_GAME_SPEED
        );
        assert_eq!(
            cfg.military_camp_troop_income,
            60.0 / crate::game_config::NORMAL_GAME_SPEED
        );
        assert_eq!(cfg.hero_trading_post_troop_income, 600.0);
        assert_eq!(cfg.hero_port_troop_income, 600.0);
        assert_eq!(cfg.city_max_troops, 5_000.0);
        assert_eq!(cfg.territory_troop_amount, 3.0);
        assert_eq!(cfg.max_troops_base, 5_000.0);
        assert_eq!(cfg.max_troops_scale, 55.0);
        assert_eq!(cfg.territory_troop_tiles, 16);
        assert_eq!(cfg.territory_gold_tiles, 1_024);
    }

    #[test]
    fn level_four_city_matches_tuned_troop_rate() {
        let cfg = default_cfg();
        let agg = BuildingAggregate {
            city_levels: 4,
            city_income_level_weight: 8.125,
            ..Default::default()
        };
        let troop_rate = troop_income_per_second(0, agg, Leader::of("caesar"), &cfg);
        // Marginal gains of 40, 60, 90 and 135 troops/s at Normal speed.
        assert!(
            ((troop_rate - cfg.troop_base_income) * cfg.global_speed_multiplier - 325.0).abs()
                < 1e-10
        );
        assert!(
            crate::building::city_income_level_weight(8)
                > crate::building::city_income_level_weight(4)
        );
    }

    #[test]
    fn trade_income_uses_game_seconds() {
        let cfg = default_cfg();
        assert!(
            (trade_income_per_second(2, Leader::of("caesar"), &cfg) * 21.0 - 96.0).abs() < 1e-12
        );
    }

    #[test]
    fn city_troop_income_from_config() {
        let mut cfg = default_cfg();
        cfg.city_troop_income = 25.0;
        let agg = BuildingAggregate {
            city_levels: 2,
            city_income_level_weight: 2.5,
            ..Default::default()
        };
        let rate = troop_income_per_second(0, agg, Leader::of("caesar"), &cfg);
        assert_eq!(rate, cfg.troop_base_income + 62.5);
    }

    #[test]
    fn vercingetorix_pays_alliance_troops_at_one_and_a_half() {
        let cfg = default_cfg();
        let verc = alliance_troops_per_second(2, Leader::of("vercingetorix"), &cfg);
        assert!((verc - cfg.alliance_troop_income * 2.0 * 1.5).abs() < 1e-12);
    }

    #[test]
    fn military_camp_and_port_income_use_weighted_levels() {
        let cfg = default_cfg();
        let agg = BuildingAggregate {
            military_camp_levels: 2,
            military_camp_troop_level_weight: 4.75,
            military_camp_gold_level_weight: 4.75,
            port_income_level_weight: 4.75,
            ..Default::default()
        };
        let caesar = Leader::of("caesar");
        let troop_rate = troop_income_per_second(0, agg, caesar, &cfg);
        let gold_rate = gold_income_per_second(0, agg, Leader::of("caesar"), &cfg);
        let military_camp_troop_bonus = caesar.resource_bonus_multiplier(
            crate::geo_entities::Source::District(crate::geo_entities::District::MilitaryCamp),
            crate::geo_entities::Resource::Troops,
        );
        assert!(
            (troop_rate
                - (1_600.0
                    + 4.75
                        * (cfg.military_camp_troop_income * military_camp_troop_bonus
                            + cfg.port_troop_income)))
                .abs()
                < 1e-12
        );
        assert!(
            (gold_rate
                - (cfg.gold_base_income
                    + 4.75 * (cfg.military_camp_gold_income + cfg.port_gold_income)))
                .abs()
                < 1e-12
        );

        let ragnar_gold = gold_income_per_second(0, agg, Leader::of("cleopatra"), &cfg);
        assert!(
            (ragnar_gold
                - (cfg.gold_base_income
                    + 4.75 * (cfg.military_camp_gold_income + cfg.port_gold_income * 1.5)))
                .abs()
                < 1e-12
        );
    }

    #[test]
    fn feudal_obligations_doubles_only_farm_and_camp_troop_income() {
        let cfg = default_cfg();
        let agg = BuildingAggregate {
            city_income_level_weight: 2.0,
            military_camp_troop_level_weight: 3.0,
            farm_troop_level_weight: 4.0,
            port_income_level_weight: 5.0,
            ..Default::default()
        };
        let leader = Leader::of("caesar");
        let bonus = EraBonus::from_cards([Card::FeudalObligations].into_iter());
        let base = troop_income_per_second(1024, agg, leader, &cfg);
        let feudal = troop_income_per_second_with_era_bonus(1024, agg, leader, &cfg, &bonus);
        let farm = cfg.farm_troop_income
            * agg.farm_troop_level_weight
            * leader.resource_bonus_multiplier(
                crate::geo_entities::Source::District(crate::geo_entities::District::Farm),
                crate::geo_entities::Resource::Troops,
            );
        let camp = cfg.military_camp_troop_income
            * agg.military_camp_troop_level_weight
            * leader.resource_bonus_multiplier(
                crate::geo_entities::Source::District(crate::geo_entities::District::MilitaryCamp),
                crate::geo_entities::Resource::Troops,
            );

        assert!((feudal - base - farm - camp).abs() < 1e-12);
    }

    #[test]
    fn port_troops_include_weighted_base_and_hero_bonus() {
        let cfg = default_cfg();
        let agg = BuildingAggregate {
            port_levels: 4,
            port_hero_level_weight: 4.0,
            port_income_level_weight: 8.125,
            ..Default::default()
        };
        assert_eq!(
            troop_income_per_second(0, agg, Leader::of("caesar"), &cfg),
            cfg.troop_base_income + cfg.port_troop_income * 8.125
        );
        assert_eq!(
            troop_income_per_second(0, agg, Leader::of("cleopatra"), &cfg),
            cfg.troop_base_income + cfg.port_troop_income * 8.125
        );
        let artemisia = Leader::of("artemisia_i");
        let port_troop_bonus = artemisia
            .resource_bonus_hero_bonus(
                crate::geo_entities::Source::District(crate::geo_entities::District::Port),
                crate::geo_entities::Resource::Troops,
            )
            .unwrap();
        assert_eq!(
            troop_income_per_second(0, agg, artemisia, &cfg),
            cfg.troop_base_income
                + cfg.port_troop_income * 8.125 * port_troop_bonus
                + cfg.hero_port_troop_income * 4.0 * port_troop_bonus
        );
    }
}
