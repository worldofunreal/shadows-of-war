#[cfg(test)]
mod bot_iq_alliance_tests {
    use crate::engine::SowEngine;
    use crate::game::{BuildingKind, GamePhase, GameState};
    use crate::game_config::BotDifficulty;
    use crate::intent::nation::combat::{
        ghost_retaliation_delay_ticks, ghost_retaliation_send_troops,
        ranked_ghost_retaliation_delay_ticks,
    };
    use crate::intent::nation::diplomacy::ghost_alliance_probability;
    use crate::intent::nation::profile::GhostRetaliation;
    use crate::intent::nation::profile::{AiSlot, AiTier, ai_profile_for};
    use crate::intent::nation::structures::bot_structure_target_count;
    use crate::player::{Player, PlayerType};
    use crate::protocol::GameplayIntent;
    use crate::water_components::WaterComponents;

    fn test_engine_two_players(seed: u64) -> SowEngine {
        let mut game = GameState::new(seed, 8, 8, crate::game_config::GameConfig::default());
        game.phase = GamePhase::Playing;

        // Player 1 (Bot, IQ 135 - High IQ)
        let mut p1 = Player::new_bot(
            1,
            "Bot1".into(),
            [1.0, 0.0, 0.0],
            &crate::game_config::GameConfig::default(),
        );
        p1.iq = 135;
        p1.iq_points = 50.0;
        p1.troops = 1000.0;
        p1.max_troops = 1500.0;
        p1.gold = 300_000.0;
        p1.tile_count = 10;
        p1.border_insert(0); // Tile (0, 0)
        game.players.push(p1);

        // Player 2 (Bot, IQ 85 - Low IQ)
        let mut p2 = Player::new_bot(
            2,
            "Bot2".into(),
            [0.0, 1.0, 0.0],
            &crate::game_config::GameConfig::default(),
        );
        p2.iq = 85;
        p2.iq_points = 50.0;
        p2.troops = 100.0;
        p2.max_troops = 200.0;
        p2.gold = 10_000.0;
        p2.tile_count = 5;
        p2.border_insert(1); // Tile (1, 0)
        game.players.push(p2);

        game.player_lookup = vec![None, Some(0), Some(1)];

        // Set map ownerships to make them neighbors
        game.map.set_owner_id(0, 0, 1);
        game.map.set_owner_id(1, 0, 2);

        // Make both land tiles
        let idx0 = game.map.ref_id(0, 0);
        game.map.terrain[idx0] = crate::map::MapTile::from_byte(0b1000_0000);
        let idx1 = game.map.ref_id(1, 0);
        game.map.terrain[idx1] = crate::map::MapTile::from_byte(0b1000_0000);

        SowEngine::new(game, WaterComponents::default())
    }

    fn run_nation_attack(
        engine: &mut SowEngine,
        neighbors: &[u16],
        has_neutral: bool,
    ) -> Vec<crate::intent::nation::profile::BotDecision> {
        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Nation,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Nation,
                BotDifficulty::Vanilla,
            ),
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(
            &slot,
            (1, 135),
            (5.0, 5.0),
            neighbors,
            has_neutral,
            &mut decisions,
        );
        decisions
    }

    fn run_vanilla_tribe_attack(
        engine: &mut SowEngine,
        neighbors: &[u16],
        has_neutral: bool,
        is_under_attack: bool,
    ) -> Vec<crate::intent::nation::profile::BotDecision> {
        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Tribe,
            do_attack: true,
            do_structures: false,
            is_under_attack,
            ghost_retaliation: None,
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Tribe,
                BotDifficulty::Vanilla,
            ),
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(
            &slot,
            (1, 60),
            (10.0, 10.0),
            neighbors,
            has_neutral,
            &mut decisions,
        );
        decisions
    }

    fn run_ai_attack(
        engine: &mut SowEngine,
        tier: AiTier,
        neighbors: &[u16],
        has_neutral: bool,
    ) -> Vec<crate::intent::nation::profile::BotDecision> {
        let bot_id = 1;
        let iq = engine.state.player(bot_id).unwrap().iq;
        let mut profile = ai_profile_for(
            &crate::game_config::AiTuning::default(),
            tier,
            BotDifficulty::Vanilla,
        );
        profile.refuse_human_chance = 0;
        let slot = AiSlot {
            bot_id,
            tier,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile,
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(
            &slot,
            (bot_id, iq),
            (5.0, 5.0),
            neighbors,
            has_neutral,
            &mut decisions,
        );
        decisions
    }

    fn human_target_engine(seed: u64, tier: AiTier) -> SowEngine {
        let mut engine = test_engine_two_players(seed);
        engine.state.config.random_spawn = true;
        let attacker = engine.state.player_mut(1).unwrap();
        attacker.troops = 5_000.0;
        attacker.max_troops = 6_000.0;
        match tier {
            AiTier::Ghost => {
                attacker.player_type = PlayerType::Human;
                attacker.is_ai_controlled = true;
                attacker.iq = 170;
            }
            AiTier::Nation => {
                attacker.player_type = PlayerType::Nation;
                attacker.iq = 150;
            }
            AiTier::Tribe => {
                attacker.player_type = PlayerType::Bot;
                attacker.iq = 60;
            }
        }
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        engine
    }

    fn add_nuclear_city(engine: &mut SowEngine, id: u64, owner_id: u16, tile_idx: u32) {
        engine.buildings.push(crate::building::Building {
            id,
            owner_id,
            tile_idx,
            kind: BuildingKind::City,
            level: crate::building::NUCLEAR_CITY_LEVEL,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
    }

    fn attack_targets(decisions: &[crate::intent::nation::profile::BotDecision]) -> Vec<u16> {
        decisions
            .iter()
            .filter_map(|decision| match &decision.intent {
                GameplayIntent::Attack(attack) => Some(attack.target_owner),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn ghost_alliance_probability_uses_stronger_comparable_and_weaker_bands() {
        assert_eq!(ghost_alliance_probability(1_000.0, 10, 1_000.0, 10), 100);
        assert_eq!(ghost_alliance_probability(1_000.0, 10, 800.0, 7), 75);
        assert_eq!(ghost_alliance_probability(1_000.0, 10, 500.0, 8), 75);
        assert_eq!(ghost_alliance_probability(1_000.0, 10, 499.0, 7), 25);
    }

    #[test]
    fn scripted_faction_accepts_a_request_without_regular_bot_thresholds() {
        for scripted_acceptance in [false, true] {
            let mut engine = test_engine_two_players(42);
            {
                let faction = engine.state.player_mut(1).unwrap();
                faction.iq = 140;
                faction.iq_points = 0.0;
                faction.troops = 1_000.0;
                faction.tile_count = 10;
            }
            {
                let proposer = engine.state.player_mut(2).unwrap();
                proposer.player_type = PlayerType::Human;
                proposer.troops = 10.0;
                proposer.tile_count = 1;
            }
            engine.push_alliance_proposal(2, 1);
            if scripted_acceptance {
                engine.campaign_accepts_alliance_requests_ids.insert(1);
            }

            let mut decisions = Vec::new();
            engine.nation_run_diplomacy_for_slot(
                (1, 140),
                (5.0, 5.0),
                &[2],
                false,
                false,
                &mut decisions,
            );
            let accepted = decisions.iter().any(|decision| {
                matches!(
                    decision.intent,
                    GameplayIntent::AcceptAlliance { target_player: 2 }
                )
            });
            assert_eq!(accepted, scripted_acceptance);

            for decision in decisions {
                engine.apply_stamped_intent(
                    &crate::protocol::StampedIntent {
                        player_id: decision.bot_id,
                        intent: decision.intent,
                    },
                    0,
                );
            }
            assert_eq!(
                engine.state.player(1).unwrap().alliances.contains(&2),
                scripted_acceptance
            );
        }
    }

    #[test]
    fn ghost_accepts_and_offers_to_humans_and_ghosts_by_the_same_rule() {
        for other_is_ghost in [false, true] {
            let mut engine = test_engine_two_players(42);
            {
                let ghost = engine.state.player_mut(1).unwrap();
                ghost.player_type = PlayerType::Human;
                ghost.is_ai_controlled = true;
                ghost.iq = 165;
                ghost.iq_points = 1_000.0;
                ghost.troops = 1_000.0;
                ghost.tile_count = 10;
            }
            {
                let other = engine.state.player_mut(2).unwrap();
                other.player_type = PlayerType::Human;
                other.is_ai_controlled = other_is_ghost;
                other.troops = 2_000.0;
                other.tile_count = 20;
            }

            engine.push_alliance_proposal(2, 1);
            let mut decisions = Vec::new();
            engine.nation_run_diplomacy_for_slot(
                (1, 165),
                (5.0, 5.0),
                &[2],
                false,
                false,
                &mut decisions,
            );
            assert!(decisions.iter().any(|decision| matches!(
                decision.intent,
                GameplayIntent::AcceptAlliance { target_player: 2 }
            )));
            engine.alliances_proposed.clear();

            let mut offered = false;
            for tick in 0..512 {
                engine.state.tick = tick;
                let mut decisions = Vec::new();
                engine.nation_run_diplomacy_for_slot(
                    (1, 165),
                    (5.0, 5.0),
                    &[2],
                    false,
                    false,
                    &mut decisions,
                );
                if decisions.iter().any(|decision| {
                    matches!(
                        decision.intent,
                        GameplayIntent::ProposeAlliance { target_player: 2 }
                    )
                }) {
                    offered = true;
                    break;
                }
            }
            assert!(offered, "ghost did not offer to human/ghost candidate");
        }
    }

    #[test]
    fn ghost_retaliation_delay_and_force_are_seeded_and_bounded() {
        let delay =
            ghost_retaliation_delay_ticks(&crate::game_config::AiTuning::default(), 42, 7, 91);
        assert!((5..=6).contains(&delay));
        assert_eq!(
            delay,
            ghost_retaliation_delay_ticks(&crate::game_config::AiTuning::default(), 42, 7, 91)
        );
        let delays: std::collections::BTreeSet<_> = (0..32)
            .map(|seed| {
                ghost_retaliation_delay_ticks(&crate::game_config::AiTuning::default(), seed, 7, 91)
            })
            .collect();
        assert!(delays.len() > 1);

        let retaliation = GhostRetaliation {
            attack_id: 91,
            attacker_id: 8,
            incoming_troops: 1_000.0,
            ready_tick: 12,
        };
        let sent = ghost_retaliation_send_troops(42, 7, retaliation, 5_000.0, 5_000.0, 0.02);
        assert!((750.0..=1_250.0).contains(&sent));
        assert_eq!(
            sent,
            ghost_retaliation_send_troops(42, 7, retaliation, 5_000.0, 5_000.0, 0.02)
        );
        let forces: std::collections::BTreeSet<_> = (1..=32)
            .map(|attack_id| {
                let mut varied = retaliation;
                varied.attack_id = attack_id;
                ghost_retaliation_send_troops(42, 7, varied, 5_000.0, 5_000.0, 0.02).to_bits()
            })
            .collect();
        assert!(forces.len() > 1);
    }

    #[test]
    fn ranked_ghost_retaliation_gets_faster_with_higher_iq() {
        for seed in 0..256 {
            let low = ranked_ghost_retaliation_delay_ticks(seed, 7, 91, 60);
            let middle = ranked_ghost_retaliation_delay_ticks(seed, 7, 91, 120);
            let high = ranked_ghost_retaliation_delay_ticks(seed, 7, 91, 180);
            assert!((3..=12).contains(&low));
            assert!((2..=7).contains(&middle));
            assert!((1..=3).contains(&high));
            assert!(low >= middle && middle >= high);
        }
    }

    #[test]
    fn ghost_retaliation_chooses_the_strongest_due_hostile_attack() {
        let mut engine = test_engine_two_players(42);
        let ghost = engine.state.player_mut(1).unwrap();
        ghost.player_type = PlayerType::Human;
        ghost.is_ai_controlled = true;
        let mut third = Player::new_human(
            3,
            "Human 3".into(),
            [0.0, 0.0, 1.0],
            &crate::game_config::GameConfig::default(),
        );
        third.troops = 3_000.0;
        engine.state.register_player(third);
        for (id, owner_id, troops) in [(11, 2, 200.0), (12, 3, 500.0)] {
            engine.attacks.push(crate::execution::AttackExecution {
                landed: false,
                id,
                owner_id,
                target_owner: 1,
                created_tick: 0,
                troops,
                to_conquer: Default::default(),
                insert_seq_counter: 0,
                rng: wyrand::WyRand::new(id),
                retreating: false,
                focus: None,
            });
        }
        engine.ai_attack_index = vec![Vec::new(); engine.state.player_lookup.len()];
        engine.ai_attack_index[1].extend([0, 1]);

        let (retaliation, _) = engine.ghost_retaliation_for(1, 20);
        let retaliation = retaliation.unwrap();
        assert_eq!(retaliation.attacker_id, 3);
        assert_eq!(retaliation.incoming_troops, 500.0);
    }

    #[test]
    fn ranked_ghost_retaliation_uses_the_spawned_iq() {
        let mut engine = test_engine_two_players(42);
        engine.state.config.ranked_1v1 = true;
        let ghost = engine.state.player_mut(1).unwrap();
        ghost.player_type = PlayerType::Human;
        ghost.is_ai_controlled = true;
        ghost.iq = 60;
        engine.attacks.push(crate::execution::AttackExecution {
            landed: false,
            id: 91,
            owner_id: 2,
            target_owner: 1,
            created_tick: 100,
            troops: 200.0,
            to_conquer: Default::default(),
            insert_seq_counter: 0,
            rng: wyrand::WyRand::new(91),
            retreating: false,
            focus: None,
        });
        engine.ai_attack_index = vec![Vec::new(); engine.state.player_lookup.len()];
        engine.ai_attack_index[1].push(0);

        let (retaliation, _) = engine.ghost_retaliation_for(1, 0);
        assert_eq!(
            retaliation.unwrap().ready_tick,
            100 + ranked_ghost_retaliation_delay_ticks(42, 1, 91, 60)
        );
    }

    #[test]
    fn ghost_does_not_repeat_a_retaliation_while_its_counterattack_is_active() {
        let mut engine = test_engine_two_players(42);
        let ghost = engine.state.player_mut(1).unwrap();
        ghost.player_type = PlayerType::Human;
        ghost.is_ai_controlled = true;
        engine.attacks.extend([
            crate::execution::AttackExecution {
                landed: false,
                id: 11,
                owner_id: 2,
                target_owner: 1,
                created_tick: 0,
                troops: 200.0,
                to_conquer: Default::default(),
                insert_seq_counter: 0,
                rng: wyrand::WyRand::new(11),
                retreating: false,
                focus: None,
            },
            crate::execution::AttackExecution {
                landed: false,
                id: 12,
                owner_id: 1,
                target_owner: 2,
                created_tick: 4,
                troops: 200.0,
                to_conquer: Default::default(),
                insert_seq_counter: 0,
                rng: wyrand::WyRand::new(12),
                retreating: false,
                focus: None,
            },
        ]);
        engine.ai_attack_index = vec![vec![], vec![0], vec![1]];

        let (retaliation, _) = engine.ghost_retaliation_for(1, 20);

        assert!(retaliation.is_none());
    }

    #[test]
    fn ghost_scheduler_forces_retaliation_on_due_tick_not_before() {
        let seed = 42;
        let attack_id = 91;
        let mut engine = test_engine_two_players(seed);
        let ghost = engine.state.player_mut(1).unwrap();
        ghost.player_type = PlayerType::Human;
        ghost.is_ai_controlled = true;
        ghost.iq = 165;
        ghost.iq_points = 10_000.0;
        ghost.troops = 10.0;
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        engine.state.config.attack_cost_neutral = 50.0;
        engine.attacks.push(crate::execution::AttackExecution {
            landed: false,
            id: attack_id,
            owner_id: 2,
            target_owner: 1,
            created_tick: 0,
            troops: 100.0,
            to_conquer: Default::default(),
            insert_seq_counter: 0,
            rng: wyrand::WyRand::new(42),
            retreating: false,
            focus: None,
        });

        let due_tick = ghost_retaliation_delay_ticks(
            &crate::game_config::AiTuning::default(),
            seed,
            1,
            attack_id,
        );
        engine.state.tick = due_tick - 1;
        engine.execute_ai_think();
        assert!(!engine.test_last_ai_intents.iter().any(|intent| matches!(
            intent.intent,
            GameplayIntent::Attack(ref attack) if attack.target_owner == 2
        )));

        engine.state.tick = due_tick;
        engine.execute_ai_think();
        assert!(!engine.test_last_ai_intents.iter().any(|intent| matches!(
            intent.intent,
            GameplayIntent::Attack(ref attack) if attack.target_owner == 2
        )));

        engine.state.player_mut(1).unwrap().troops = 1_000.0;
        engine.state.tick = due_tick + 1;
        engine.execute_ai_think();
        assert!(engine.test_last_ai_intents.iter().any(|intent| matches!(
            intent.intent,
            GameplayIntent::Attack(ref attack) if attack.target_owner == 2
        )));
    }

    #[test]
    fn ghost_retaliates_against_attacker_even_when_border_sample_omits_them() {
        let mut engine = test_engine_two_players(42);
        let ghost = engine.state.player_mut(1).unwrap();
        ghost.player_type = PlayerType::Human;
        ghost.is_ai_controlled = true;
        ghost.iq = 165;
        ghost.iq_points = 10_000.0;
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        let retaliation = GhostRetaliation {
            attack_id: 91,
            attacker_id: 2,
            incoming_troops: 500.0,
            ready_tick: 0,
        };
        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Ghost,
            do_attack: true,
            do_structures: false,
            is_under_attack: true,
            ghost_retaliation: Some(retaliation),
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Ghost,
                BotDifficulty::Vanilla,
            ),
        };
        let mut decisions = Vec::new();

        engine.nation_run_combat_for_slot(&slot, (1, 165), (5.0, 5.0), &[], true, &mut decisions);

        assert_eq!(attack_targets(&decisions), vec![2]);
        let sent = decisions
            .iter()
            .find_map(|decision| match &decision.intent {
                GameplayIntent::Attack(attack) if attack.target_owner == 2 => attack.troops,
                _ => None,
            })
            .unwrap();
        assert!((375.0..=625.0).contains(&sent));
    }

    #[test]
    fn all_ai_tiers_unlock_human_targets_after_two_minutes() {
        for tier in [AiTier::Ghost, AiTier::Nation, AiTier::Tribe] {
            let mut engine = human_target_engine(42, tier);
            engine.state.config.global_speed_multiplier = 50.0;
            engine.state.tick = 1_199;
            let before = run_ai_attack(&mut engine, tier, &[2], false);
            assert!(
                !attack_targets(&before).contains(&2),
                "{tier:?} attacked a connected human before 120 seconds"
            );

            engine.state.tick = 1_200;
            let after = run_ai_attack(&mut engine, tier, &[2], false);
            assert!(
                attack_targets(&after).contains(&2),
                "{tier:?} did not unlock a human target at 120 seconds"
            );
        }
    }

    #[test]
    fn human_attack_grace_uses_tick_rate_and_ignores_global_speed() {
        let mut engine = human_target_engine(43, AiTier::Ghost);
        engine.state.config.tick_rate_ms = 200.0;
        engine.state.config.global_speed_multiplier = 50.0;
        engine.state.tick = 599;
        assert!(attack_targets(&run_ai_attack(&mut engine, AiTier::Ghost, &[2], false)).is_empty());
        engine.state.tick = 600;
        assert_eq!(
            attack_targets(&run_ai_attack(&mut engine, AiTier::Ghost, &[2], false)),
            vec![2]
        );
    }

    #[test]
    fn deployment_time_does_not_count_toward_human_attack_grace() {
        for tier in [AiTier::Ghost, AiTier::Nation, AiTier::Tribe] {
            let mut engine = human_target_engine(43, tier);
            engine.state.config.random_spawn = false;
            engine.state.tick = 1_349;
            assert!(attack_targets(&run_ai_attack(&mut engine, tier, &[2], false)).is_empty());
            engine.state.tick = 1_350;
            assert_eq!(
                attack_targets(&run_ai_attack(&mut engine, tier, &[2], false)),
                vec![2]
            );
        }
    }

    #[test]
    fn disconnected_humans_are_targets_until_reconnect_and_coop_is_immediate() {
        for tier in [AiTier::Ghost, AiTier::Nation, AiTier::Tribe] {
            let mut engine = human_target_engine(44, tier);
            engine.state.player_mut(2).unwrap().disconnected = true;
            assert_eq!(
                attack_targets(&run_ai_attack(&mut engine, tier, &[2], false)),
                vec![2]
            );

            engine.state.player_mut(2).unwrap().disconnected = false;
            assert!(attack_targets(&run_ai_attack(&mut engine, tier, &[2], false)).is_empty());

            engine.state.config.game_mode = "Coop".into();
            let mode_attack = attack_targets(&run_ai_attack(&mut engine, tier, &[2], false));
            assert_eq!(mode_attack.contains(&2), tier == AiTier::Nation);
        }
    }

    #[test]
    fn human_refusal_profiles_remain_seeded_and_keep_their_chances() {
        fn refuses(seed: u64, tier: AiTier, difficulty: BotDifficulty) -> bool {
            let mut engine = human_target_engine(seed, tier);
            engine.state.tick = 1_200;
            engine.state.player_mut(1).unwrap().bot_rng = wyrand::WyRand::new(seed);
            let profile =
                ai_profile_for(&crate::game_config::AiTuning::default(), tier, difficulty);
            let iq = engine.state.player(1).unwrap().iq;
            let slot = AiSlot {
                bot_id: 1,
                tier,
                do_attack: true,
                do_structures: false,
                is_under_attack: false,
                ghost_retaliation: None,
                profile,
            };
            let mut decisions = Vec::new();
            engine.nation_run_combat_for_slot(
                &slot,
                (1, iq),
                (5.0, 5.0),
                &[2],
                false,
                &mut decisions,
            );
            attack_targets(&decisions).is_empty()
        }

        assert_eq!(
            ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Tribe,
                BotDifficulty::Vanilla
            )
            .refuse_human_chance,
            50
        );
        assert_eq!(
            ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Nation,
                BotDifficulty::Vanilla
            )
            .refuse_human_chance,
            0
        );
        assert_eq!(
            ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Ghost,
                BotDifficulty::Vanilla
            )
            .refuse_human_chance,
            0
        );
        assert_eq!(
            ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Tribe,
                BotDifficulty::Terminator
            )
            .refuse_human_chance,
            50
        );
        for (tier, difficulty) in [
            (AiTier::Tribe, BotDifficulty::Vanilla),
            (AiTier::Tribe, BotDifficulty::Terminator),
        ] {
            let first: Vec<_> = (1..=64)
                .map(|seed| refuses(seed, tier, difficulty))
                .collect();
            let second: Vec<_> = (1..=64)
                .map(|seed| refuses(seed, tier, difficulty))
                .collect();
            assert_eq!(first, second, "{tier:?} must be deterministic by seed");
            assert!(first.iter().any(|&refused| refused));
            assert!(first.iter().any(|&refused| !refused));
        }
    }

    #[test]
    fn terminator_nation_orders_bot_targets_to_leave_walled_in_tribes_for_annexation() {
        use crate::map::MapTile;

        let config = crate::game_config::GameConfig {
            bot_difficulty: BotDifficulty::Terminator,
            ..Default::default()
        };
        let mut state = GameState::new(45, 7, 7, config.clone());
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x80));
        for id in 1..=4 {
            let mut player = Player::new_bot(id, format!("AI{id}"), [1.0; 3], &config);
            player.player_type = if id == 1 {
                PlayerType::Nation
            } else {
                PlayerType::Bot
            };
            player.troops = if id == 1 { 10_000.0 } else { 100.0 };
            player.max_troops = 10_000.0;
            state.register_player(player);
        }
        for (x, y) in [(4, 3), (3, 2), (3, 4), (1, 3), (2, 2), (2, 4)] {
            state.set_tile_owner(x, y, 1);
        }
        state.set_tile_owner(3, 3, 2); // Closed front bot, keeping bot 4 behind it.
        state.set_tile_owner(5, 3, 3); // Open front bot that should be attacked first.
        state.set_tile_owner(2, 3, 4);
        let engine = SowEngine::new(state, WaterComponents::default());

        assert_eq!(engine.nation_bot_attack_order(1, &[2, 3]), vec![3]);
    }

    #[test]
    fn bot_hero_uses_decisive_troop_commit_against_a_tribe() {
        use crate::map::MapTile;

        let config = crate::game_config::GameConfig {
            bot_difficulty: BotDifficulty::Terminator,
            ..Default::default()
        };
        let mut state = GameState::new(46, 7, 7, config.clone());
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x80));
        let mut nation = Player::new_bot(1, "Nation".into(), [1.0; 3], &config);
        nation.player_type = PlayerType::Nation;
        nation.troops = 10_000.0;
        nation.max_troops = 10_000.0;
        state.register_player(nation);
        let tribe = Player::new_bot(2, "Tribe".into(), [1.0; 3], &config);
        state.register_player(tribe);
        for y in 2..=4 {
            for x in 2..=4 {
                if (x, y) != (3, 3) {
                    state.set_tile_owner(x, y, 1);
                }
            }
        }
        state.set_tile_owner(3, 3, 2);
        let mut engine = SowEngine::new(state, WaterComponents::default());
        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Nation,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Nation,
                BotDifficulty::Terminator,
            ),
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(&slot, (1, 150), (5.0, 5.0), &[2], false, &mut decisions);

        assert!(
            matches!(
                decisions.as_slice(),
                [decision] if matches!(&decision.intent, GameplayIntent::Attack(attack)
                    if attack.target_owner == 2
                        && attack.troops.is_some_and(|troops| (troops - 8_000.0).abs() < 0.01))
            ),
            "expected the 4x Tribe commit capped by reserve, got {decisions:?}"
        );
    }

    #[test]
    fn campaign_neutral_retaliates_only_after_being_attacked() {
        use crate::protocol::CampaignRelation;

        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().player_type = PlayerType::Nation;
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        engine
            .campaign_relations
            .insert(1, CampaignRelation::Neutral);

        let idle = run_nation_attack(&mut engine, &[2], false);
        assert!(attack_targets(&idle).is_empty());

        engine.attacks.push(crate::execution::AttackExecution {
            landed: false,
            id: 1,
            owner_id: 2,
            target_owner: 1,
            created_tick: 0,
            troops: 5000.0,
            to_conquer: Default::default(),
            insert_seq_counter: 0,
            rng: wyrand::WyRand::new(42),
            retreating: false,
            focus: None,
        });
        engine.ai_attack_index = vec![Vec::new(); engine.state.player_lookup.len()];
        engine.ai_attack_index[1].push(0);
        let defense = run_nation_attack(&mut engine, &[2], false);
        assert_eq!(attack_targets(&defense), vec![2]);
    }

    #[test]
    fn vanilla_tribe_expands_first_targets_ai_and_respects_defense_trigger() {
        let mut engine = test_engine_two_players(43);
        {
            let tribe = engine.state.player_mut(1).unwrap();
            tribe.iq = 60;
            tribe.troops = 1_200.0;
            tribe.max_troops = 1_500.0;
        }
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;

        let idle = run_vanilla_tribe_attack(&mut engine, &[2], false, false);
        assert!(attack_targets(&idle).is_empty());

        engine.attacks.push(crate::execution::AttackExecution {
            landed: false,
            id: 1,
            owner_id: 2,
            target_owner: 1,
            created_tick: 0,
            troops: 500.0,
            to_conquer: Default::default(),
            insert_seq_counter: 0,
            rng: wyrand::WyRand::new(43),
            retreating: false,
            focus: None,
        });
        engine.ai_attack_index = vec![Vec::new(); engine.state.player_lookup.len()];
        engine.ai_attack_index[1].push(0);

        engine.state.player_mut(1).unwrap().troops = 1_000.0;
        let below_trigger = run_vanilla_tribe_attack(&mut engine, &[2], false, true);
        assert!(attack_targets(&below_trigger).is_empty());

        engine.state.player_mut(1).unwrap().troops = 1_200.0;
        let defense = run_vanilla_tribe_attack(&mut engine, &[2], false, true);
        assert_eq!(attack_targets(&defense), vec![2]);

        engine.attacks.clear();
        engine.ai_attack_index = vec![Vec::new(); engine.state.player_lookup.len()];
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Bot;
        let tribe_war = run_vanilla_tribe_attack(&mut engine, &[2], false, false);
        assert_eq!(attack_targets(&tribe_war), vec![2]);

        engine.state.player_mut(2).unwrap().player_type = PlayerType::Nation;
        let expansion = run_vanilla_tribe_attack(&mut engine, &[2], true, false);
        assert_eq!(attack_targets(&expansion), vec![0]);

        for target_type in [PlayerType::Nation, PlayerType::Human] {
            let mut attacked = 0;
            for seed in 1..=32 {
                let mut engine = test_engine_two_players(seed);
                {
                    let tribe = engine.state.player_mut(1).unwrap();
                    tribe.iq = 60;
                    tribe.troops = 1_200.0;
                    tribe.max_troops = 1_500.0;
                    tribe.bot_rng = wyrand::WyRand::new(seed);
                }
                let target = engine.state.player_mut(2).unwrap();
                target.player_type = target_type;
                target.is_ai_controlled = target_type == PlayerType::Human;
                let decisions = run_vanilla_tribe_attack(&mut engine, &[2], false, false);
                attacked += usize::from(attack_targets(&decisions) == [2]);
            }
            assert!(
                (5..=27).contains(&attacked),
                "target {target_type:?}: {attacked}/32"
            );
        }

        // Ghosts can take a Tribe below their usual trigger on a seeded
        // one-in-three roll; Bot Heroes wait for the normal trigger.
        for tier in [AiTier::Ghost, AiTier::Nation] {
            let mut subtrigger_attacks = 0;
            for seed in 1..=60 {
                let mut engine = test_engine_two_players(seed);
                {
                    let actor = engine.state.player_mut(1).unwrap();
                    if tier == AiTier::Ghost {
                        actor.player_type = PlayerType::Human;
                        actor.is_ai_controlled = true;
                    } else {
                        actor.player_type = PlayerType::Nation;
                    }
                    actor.iq = if tier == AiTier::Ghost { 170 } else { 165 };
                    actor.iq_points = 100.0;
                    actor.troops = 1_000.0;
                    actor.max_troops = 10_000.0;
                    actor.bot_rng = wyrand::WyRand::new(seed);
                }
                engine.state.player_mut(2).unwrap().troops = 100.0;
                let decisions = run_ai_attack(&mut engine, tier, &[2], false);
                subtrigger_attacks += usize::from(attack_targets(&decisions) == [2]);
            }
            if tier == AiTier::Ghost {
                assert!(
                    (10..=30).contains(&subtrigger_attacks),
                    "Ghost sub-trigger attacks should occur about one-third of the time, got {subtrigger_attacks}/60"
                );
            } else {
                assert_eq!(
                    subtrigger_attacks, 0,
                    "Bot Heroes must wait for their normal Tribe attack trigger"
                );
            }

            let mut engine = test_engine_two_players(61);
            {
                let actor = engine.state.player_mut(1).unwrap();
                actor.player_type = if tier == AiTier::Ghost {
                    PlayerType::Human
                } else {
                    PlayerType::Nation
                };
                actor.is_ai_controlled = tier == AiTier::Ghost;
                actor.iq = if tier == AiTier::Ghost { 170 } else { 165 };
                actor.iq_points = 100.0;
                actor.troops = 5_000.0;
                actor.max_troops = 10_000.0;
            }
            engine.state.player_mut(2).unwrap().troops = 100.0;
            let triggered = run_ai_attack(&mut engine, tier, &[2], false);
            assert_eq!(attack_targets(&triggered), vec![2]);
        }
    }

    fn naval_target_decision(
        tier: AiTier,
        target_type: PlayerType,
        target_troops: f64,
    ) -> (SowEngine, Vec<crate::intent::nation::profile::BotDecision>) {
        use crate::game::{GamePhase, GameState};
        use crate::map::MapTile;

        let config = crate::game_config::GameConfig::default();
        let mut state = GameState::new(45, 3, 1, config.clone());
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x20));
        let mut actor = match tier {
            AiTier::Ghost => Player::new_human(1, "Ghost".into(), [0.1, 0.8, 0.3], &config),
            AiTier::Nation | AiTier::Tribe => {
                Player::new_bot(1, "AI".into(), [0.1, 0.8, 0.3], &config)
            }
        };
        actor.player_type = match tier {
            AiTier::Ghost => PlayerType::Human,
            AiTier::Nation => PlayerType::Nation,
            AiTier::Tribe => PlayerType::Bot,
        };
        actor.is_ai_controlled = tier == AiTier::Ghost;
        actor.iq = match tier {
            AiTier::Ghost => 170,
            AiTier::Nation => 150,
            AiTier::Tribe => 60,
        };
        actor.troops = 5_000.0;
        actor.max_troops = 10_000.0;
        actor.tile_count = 1;
        actor.border_insert(0);
        let mut target = if target_type == PlayerType::Human {
            Player::new_human(2, "Target".into(), [0.9, 0.6, 0.1], &config)
        } else {
            Player::new_bot(2, "Target".into(), [0.9, 0.6, 0.1], &config)
        };
        target.player_type = target_type;
        target.troops = target_troops;
        target.max_troops = target_troops.max(1.0);
        target.tile_count = 1;
        target.border_insert(2);
        state.register_player(actor);
        state.register_player(target);
        state.map.terrain[0] = MapTile::from_byte(0x80);
        state.map.terrain[2] = MapTile::from_byte(0x80);
        state.map.set_owner_id(0, 0, 1);
        state.map.set_owner_id(2, 0, 2);
        state.map.compute_shorelines();
        let water = WaterComponents::compute(&state.map, |_| {});
        let mut engine = SowEngine::new(state, water);
        engine
            .bot_naval_slots_used
            .resize(engine.state.player_lookup.len(), 0);
        engine
            .bot_naval_cursors
            .resize(engine.state.player_lookup.len(), Default::default());
        let slot = AiSlot {
            bot_id: 1,
            tier,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                tier,
                BotDifficulty::Vanilla,
            ),
        };
        let actor_iq = engine.state.player(1).unwrap().iq;
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(
            &slot,
            (1, actor_iq),
            (5.0, 5.0),
            &[],
            false,
            &mut decisions,
        );
        (engine, decisions)
    }

    #[test]
    fn naval_attack_keeps_the_openfront_strength_gate_without_the_extra_tribe_2x_rule() {
        let (engine, decisions) = naval_target_decision(AiTier::Ghost, PlayerType::Bot, 600.0);
        assert!(matches!(
            decisions.as_slice(),
            [decision] if matches!(&decision.intent, GameplayIntent::LaunchFleet {
                target_tile: 2,
                troops: Some(1_000.0),
            })
        ));
        assert_eq!(engine.bot_work.naval_routes_calculated, 1);

        let (engine, decisions) = naval_target_decision(AiTier::Ghost, PlayerType::Bot, 6_000.0);
        assert!(decisions.is_empty());
        assert_eq!(engine.bot_work.naval_routes_calculated, 0);
    }

    #[test]
    fn all_ai_tiers_unlock_naval_attacks_against_real_humans_after_grace() {
        for tier in [AiTier::Ghost, AiTier::Nation, AiTier::Tribe] {
            let (mut engine, decisions) = naval_target_decision(tier, PlayerType::Human, 1.0);
            assert!(
                decisions.is_empty(),
                "{tier:?} attacked during opening grace"
            );
            assert_eq!(engine.bot_work.naval_routes_calculated, 0);
            if tier == AiTier::Tribe {
                let tribe = engine.state.player_mut(1).unwrap();
                tribe.troops = 8_000.0;
                tribe.max_troops = 10_000.0;
            }
            engine.state.tick = 1_350;
            let mut profile = ai_profile_for(
                &crate::game_config::AiTuning::default(),
                tier,
                BotDifficulty::Vanilla,
            );
            // This scenario isolates grace permission and naval reach; human
            // refusal is covered separately with its default 50% setting.
            if tier == AiTier::Tribe {
                profile.refuse_human_chance = 0;
            }
            let slot = AiSlot {
                bot_id: 1,
                tier,
                do_attack: true,
                do_structures: false,
                is_under_attack: false,
                ghost_retaliation: None,
                profile,
            };
            let iq = engine.state.player(1).unwrap().iq;
            let mut decisions = Vec::new();
            engine.nation_run_combat_for_slot(
                &slot,
                (1, iq),
                (5.0, 5.0),
                &[],
                false,
                &mut decisions,
            );
            assert!(
                decisions.iter().any(|decision| {
                    matches!(&decision.intent, GameplayIntent::LaunchFleet { .. })
                }),
                "{tier:?} did not unlock a naval human target"
            );
            assert_eq!(engine.bot_work.naval_routes_calculated, 1);
        }
    }

    #[test]
    fn disconnected_humans_can_be_naval_targets_before_grace() {
        for tier in [AiTier::Ghost, AiTier::Nation, AiTier::Tribe] {
            let (mut engine, _) = naval_target_decision(tier, PlayerType::Human, 1.0);
            engine.state.player_mut(2).unwrap().disconnected = true;
            if tier == AiTier::Tribe {
                let tribe = engine.state.player_mut(1).unwrap();
                tribe.troops = 8_000.0;
                tribe.max_troops = 10_000.0;
            }
            let mut profile = ai_profile_for(
                &crate::game_config::AiTuning::default(),
                tier,
                BotDifficulty::Vanilla,
            );
            // Test disconnected-player eligibility independently of the
            // Tribe's separately covered refusal chance.
            if tier == AiTier::Tribe {
                profile.refuse_human_chance = 0;
            }
            let slot = AiSlot {
                bot_id: 1,
                tier,
                do_attack: true,
                do_structures: false,
                is_under_attack: false,
                ghost_retaliation: None,
                profile,
            };
            let iq = engine.state.player(1).unwrap().iq;
            let mut decisions = Vec::new();
            engine.nation_run_combat_for_slot(
                &slot,
                (1, iq),
                (5.0, 5.0),
                &[],
                false,
                &mut decisions,
            );
            assert!(
                decisions.iter().any(|decision| {
                    matches!(&decision.intent, GameplayIntent::LaunchFleet { .. })
                }),
                "{tier:?} did not target a disconnected human by sea"
            );
        }
    }

    fn remote_bot_defense_scenario(
        tier: AiTier,
        split_sea: bool,
        actor_troops: f64,
    ) -> (SowEngine, Vec<crate::intent::nation::profile::BotDecision>) {
        use crate::game::{GamePhase, GameState};
        use crate::map::MapTile;

        const W: u32 = 8;
        let config = crate::game_config::GameConfig::default();
        let mut state = GameState::new(44, W, W, config.clone());
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x20));
        if split_sea {
            for y in 0..W {
                for x in [3, 4] {
                    state.map.terrain[(y * W + x) as usize] = MapTile::from_byte(0x80);
                }
            }
            state.map.terrain[(2 * W + 2) as usize] = MapTile::from_byte(0x80);
        }

        let mut actor = if tier == AiTier::Ghost {
            Player::new_human(1, "Ghost".into(), [0.1, 0.8, 0.3], &config)
        } else {
            Player::new_bot(1, "Tribe".into(), [0.1, 0.8, 0.3], &config)
        };
        actor.player_type = match tier {
            AiTier::Ghost => PlayerType::Human,
            AiTier::Nation => PlayerType::Nation,
            AiTier::Tribe => PlayerType::Bot,
        };
        actor.is_ai_controlled = tier == AiTier::Ghost;
        actor.iq = match tier {
            AiTier::Ghost => 170,
            AiTier::Nation => 150,
            AiTier::Tribe => 60,
        };
        actor.troops = actor_troops;
        actor.max_troops = 10_000.0;
        actor.tile_count = 1;
        actor.border_insert(0);
        let mut human = Player::new_human(2, "Human".into(), [0.2, 0.5, 1.0], &config);
        human.troops = 1_000.0;
        human.tile_count = 1;
        human.border_insert(W * W - 1);
        state.register_player(actor);
        state.register_player(human);
        state.map.terrain[0] = MapTile::from_byte(0x80);
        state.map.terrain[(W * W - 1) as usize] = MapTile::from_byte(0x80);
        state.map.set_owner_id(0, 0, 1);
        state.map.set_owner_id(W - 1, W - 1, 2);
        state.map.compute_shorelines();

        let water = WaterComponents::compute(&state.map, |_| {});
        let mut engine = SowEngine::new(state, water);
        engine.attacks.push(crate::execution::AttackExecution {
            landed: false,
            id: 7,
            owner_id: 2,
            target_owner: 1,
            created_tick: 0,
            troops: 1_000.0,
            to_conquer: Default::default(),
            insert_seq_counter: 0,
            rng: wyrand::WyRand::new(44),
            retreating: false,
            focus: None,
        });
        engine.ai_attack_index = vec![Vec::new(); engine.state.player_lookup.len()];
        engine.ai_attack_index[1].push(0);
        engine
            .bot_naval_slots_used
            .resize(engine.state.player_lookup.len(), 0);
        engine
            .bot_naval_cursors
            .resize(engine.state.player_lookup.len(), Default::default());

        let retaliation = (tier == AiTier::Ghost).then_some(GhostRetaliation {
            attack_id: 7,
            attacker_id: 2,
            incoming_troops: 1_000.0,
            ready_tick: 0,
        });
        let slot = AiSlot {
            bot_id: 1,
            tier,
            do_attack: true,
            do_structures: false,
            is_under_attack: true,
            ghost_retaliation: retaliation,
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                tier,
                BotDifficulty::Vanilla,
            ),
        };
        let actor_iq = engine.state.player(1).unwrap().iq;
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(
            &slot,
            (1, actor_iq),
            (10.0, 10.0),
            &[],
            split_sea,
            &mut decisions,
        );
        (engine, decisions)
    }

    #[test]
    fn vanilla_tribe_can_retaliate_across_open_water_without_a_port() {
        let (_, below_trigger) = remote_bot_defense_scenario(AiTier::Tribe, false, 5_000.0);
        assert!(below_trigger.is_empty());

        let (engine, decisions) = remote_bot_defense_scenario(AiTier::Tribe, false, 8_000.0);
        assert!(matches!(
            decisions.as_slice(),
            [decision] if matches!(&decision.intent, GameplayIntent::LaunchFleet {
                target_tile,
                troops: Some(1_600.0),
            } if *target_tile == 63)
        ));
        assert_eq!(engine.bot_work.naval_routes_calculated, 1);
        assert!(engine.bot_work.naval_border_candidates_examined <= 256);
        assert!(engine.bot_work.shoreline_candidates_examined <= 256);
    }

    #[test]
    fn failed_remote_tribe_defense_falls_back_to_neutral_land_not_illegal_land_attack() {
        let (engine, decisions) = remote_bot_defense_scenario(AiTier::Tribe, true, 8_000.0);
        assert_eq!(attack_targets(&decisions), vec![0]);
        assert!(
            !decisions
                .iter()
                .any(|decision| matches!(decision.intent, GameplayIntent::LaunchFleet { .. }))
        );
        assert_eq!(engine.bot_work.naval_routes_calculated, 0);
    }

    #[test]
    fn ghost_retaliation_uses_the_shared_naval_route_without_a_port() {
        let (engine, decisions) = remote_bot_defense_scenario(AiTier::Ghost, false, 5_000.0);
        assert!(matches!(
            decisions.as_slice(),
            [decision] if matches!(&decision.intent, GameplayIntent::LaunchFleet {
                target_tile: 63,
                troops: Some(sent),
            } if (750.0..=1_250.0).contains(sent))
        ));
        assert_eq!(engine.bot_work.naval_routes_calculated, 1);
    }

    #[test]
    fn test_nation_prefers_tribe_before_human() {
        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().player_type = PlayerType::Nation;
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Bot;
        engine.state.player_mut(2).unwrap().troops = 100.0;

        let mut human = Player::new_human(
            3,
            "Human".into(),
            [0.0, 0.0, 1.0],
            &crate::game_config::GameConfig::default(),
        );
        human.troops = 1.0;
        human.max_troops = 2.0;
        engine.state.players.push(human);
        engine.state.player_lookup.push(Some(2));

        let decisions = run_nation_attack(&mut engine, &[2, 3], false);
        assert_eq!(attack_targets(&decisions), vec![2]);
    }

    #[test]
    fn test_nation_defends_human_attacker_before_wilderness() {
        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().player_type = PlayerType::Nation;
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        engine.attacks.push(crate::execution::AttackExecution {
            landed: false,
            id: 1,
            owner_id: 2,
            target_owner: 1,
            created_tick: 0,
            troops: 5000.0,
            to_conquer: Default::default(),
            insert_seq_counter: 0,
            rng: wyrand::WyRand::new(42),
            retreating: false,
            focus: None,
        });
        engine.ai_attack_index = vec![Vec::new(); engine.state.player_lookup.len()];
        engine.ai_attack_index[1].push(0);

        let decisions = run_nation_attack(&mut engine, &[2], true);
        assert_eq!(attack_targets(&decisions), vec![2]);
    }

    #[test]
    fn test_execute_income_iq_points_accumulation() {
        let mut engine = test_engine_two_players(42);
        engine.state.config.global_speed_multiplier = 1.0;
        engine.state.config.tick_rate_ms = 100.0;

        // Prior to income
        assert_eq!(engine.state.player(1).unwrap().iq_points, 50.0);
        assert_eq!(engine.state.player(2).unwrap().iq_points, 50.0);

        // Tick income
        engine.execute_income();

        // High IQ (135): per_tick(1.35) = 1.35 * 0.1 * 1.0 = 0.135
        assert_eq!(engine.state.player(1).unwrap().iq_points, 50.135);
        // Low IQ (85): per_tick(0.85) = 0.85 * 0.1 * 1.0 = 0.085
        assert_eq!(engine.state.player(2).unwrap().iq_points, 50.085);
    }

    #[test]
    fn test_alliance_proposal_threshold_high_iq() {
        let mut engine = test_engine_two_players(42);
        // Ensure bot 1 can afford alliance
        engine.state.player_mut(1).unwrap().iq_points = 100.0;
        for _ in 0..30 {
            engine.state.tick += 1;
            engine.execute_ai_think();
        }
        // Since bot 1 has IQ 135, it only proposes if target troops > 0.8 * me_troops.
        // Bot 2 has 100 troops, Bot 1 has 1000. It should NOT propose an alliance.
        assert!(
            engine.alliances_proposed.is_empty(),
            "High IQ bot should not propose to weak neighbor"
        );
    }

    #[test]
    fn test_attack_context_betrayal_not_timer_driven() {
        let mut engine = test_engine_two_players(42);
        let p1 = engine.state.player_mut(1).unwrap();
        p1.iq_points = 100.0;
        p1.player_type = crate::player::PlayerType::Nation;
        p1.alliances.push(2);
        p1.alliance_timers.insert(2, 100);
        p1.troops = 5000.0;
        let p2 = engine.state.player_mut(2).unwrap();
        p2.alliances.push(1);
        p2.alliance_timers.insert(1, 100);
        p2.troops = 500.0;
        // No neutral land — boxed in with ally only.
        let mut broke_alliance = false;
        for _ in 0..120 {
            engine.state.tick += 1;
            engine.execute_ai_think();
            if !engine.state.player(1).unwrap().alliances.contains(&2) {
                broke_alliance = true;
                break;
            }
        }
        assert!(
            broke_alliance,
            "strong nation should betray weak bordering ally via attack-context logic"
        );
    }

    #[test]
    fn test_proactive_two_x_betrayal_removed() {
        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().iq_points = 100.0;
        engine.state.player_mut(1).unwrap().alliances.push(2);
        engine.state.player_mut(2).unwrap().alliances.push(1);
        engine
            .state
            .player_mut(1)
            .unwrap()
            .alliance_timers
            .insert(2, 500);
        engine
            .state
            .player_mut(2)
            .unwrap()
            .alliance_timers
            .insert(1, 500);
        engine.state.player_mut(1).unwrap().troops = 2500.0;
        engine.state.player_mut(2).unwrap().troops = 1000.0;
        // Give bot 1 neutral expansion option so diplomacy propose is skipped; 2x should not auto-break.
        engine.state.map.set_owner_id(2, 0, 0);
        let idx = engine.state.map.ref_id(2, 0);
        engine.state.map.terrain[idx] = crate::map::MapTile::from_byte(0b1000_0000);
        for _ in 0..20 {
            engine.state.tick += 1;
            engine.execute_ai_think();
        }
        assert!(
            engine.state.player(1).unwrap().alliances.contains(&2),
            "2x troop advantage alone must not trigger timer betrayal"
        );
    }

    #[test]
    fn test_nuke_launch_sam_avoidance() {
        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().iq_points = 500.0;
        engine.state.player_mut(1).unwrap().gold = 100_000_000.0;
        engine.state.player_mut(1).unwrap().player_type = crate::player::PlayerType::Nation;
        add_nuclear_city(&mut engine, 103, 1, 0);

        // Give bot 1 a Lv6 MilitaryCamp (with a covering City) for Atom Bomb charges
        engine.buildings.push(crate::building::Building {
            id: 100,
            owner_id: 1,
            tile_idx: 0,
            kind: BuildingKind::MilitaryCamp,
            level: BuildingKind::STRATEGIC_LEVEL,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });

        // Give bot 2 a city
        engine.buildings.push(crate::building::Building {
            id: 101,
            owner_id: 2,
            tile_idx: 10,
            kind: crate::game::BuildingKind::City,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });

        // Give bot 2 a SAM covering the city
        engine.buildings.push(crate::building::Building {
            id: 102,
            owner_id: 2,
            tile_idx: 10,
            kind: BuildingKind::SAM,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });

        for _ in 0..30 {
            engine.state.tick += 1;
            engine.execute_ai_think();
        }
        // Since the only target is covered by SAM, it shouldn't launch.
        assert!(engine.recent_nuke_targets.is_empty());
    }

    #[test]
    fn test_alliance_cap_enforced() {
        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().iq_points = 500.0;
        // Bot 1 (IQ 135) allows max 1 alliance. Give it 1 alliance already.
        engine.state.player_mut(1).unwrap().alliances.push(3);

        for _ in 0..30 {
            engine.state.tick += 1;
            engine.execute_ai_think();
        }
        assert!(
            engine.alliances_proposed.is_empty(),
            "High IQ bot should respect alliance cap of 1"
        );
    }

    #[test]
    fn ghost_policy_uses_the_gated_nuke_path_and_target_centroid() {
        let mut engine = test_engine_two_players(42);
        {
            let ghost = engine.state.player_mut(1).unwrap();
            ghost.iq_points = 500.0;
            ghost.gold = 100_000_000.0;
            ghost.player_type = PlayerType::Human;
            ghost.is_ai_controlled = true;
        }
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Bot;
        add_nuclear_city(&mut engine, 102, 1, 0);

        // Give bot 1 a Lv6 MilitaryCamp (with a covering City) for Atom Bomb charges
        engine.buildings.push(crate::building::Building {
            id: 100,
            owner_id: 1,
            tile_idx: 0,
            kind: BuildingKind::MilitaryCamp,
            level: BuildingKind::STRATEGIC_LEVEL,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });

        // Give bot 2 a city
        engine.buildings.push(crate::building::Building {
            id: 101,
            owner_id: 2,
            tile_idx: 1,
            kind: crate::game::BuildingKind::City,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });

        // Make sure bot 2 actually owns tile 1 so they are neighbors!
        engine.state.map.set_owner_id(1, 0, 2);

        engine.refresh_building_grid();
        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Ghost,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Ghost,
                BotDifficulty::Vanilla,
            ),
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(&slot, (1, 135), (5.0, 5.0), &[2], false, &mut decisions);
        assert!(
            decisions
                .iter()
                .any(|decision| matches!(decision.intent, GameplayIntent::LaunchNuke { .. }))
        );
        assert_eq!(engine.recent_nuke_targets.get(&(2, 1)), Some(&1));
    }

    #[test]
    fn test_nuke_history_count_skips_repeated_tile() {
        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().iq_points = 500.0;
        engine.state.player_mut(1).unwrap().gold = 100_000_000.0;
        engine.state.player_mut(1).unwrap().player_type = PlayerType::Nation;
        add_nuclear_city(&mut engine, 103, 1, 0);
        engine.recent_nuke_targets.insert((2, 1), 2);
        engine.recent_nuke_targets.insert((3, 2), 90);

        engine.buildings.extend([
            crate::building::Building {
                id: 100,
                owner_id: 1,
                tile_idx: 0,
                kind: BuildingKind::MilitaryCamp,
                level: BuildingKind::STRATEGIC_LEVEL,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            },
            crate::building::Building {
                id: 101,
                owner_id: 2,
                tile_idx: 1,
                kind: BuildingKind::City,
                level: 1,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            },
            crate::building::Building {
                id: 102,
                owner_id: 2,
                tile_idx: 2,
                kind: BuildingKind::TradingPost,
                level: 1,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            },
        ]);

        let mut decisions = Vec::new();
        engine.maybe_launch_nuke(1, &mut decisions, 135, &[2], None);
        assert!(matches!(
            decisions.first().map(|decision| &decision.intent),
            Some(GameplayIntent::LaunchNuke { target_tile: 2, .. })
        ));
        assert_eq!(engine.recent_nuke_targets.get(&(2, 2)), Some(&1));
    }

    #[test]
    fn nation_nuke_unlocks_humans_after_grace_and_keeps_defense_exception() {
        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().player_type = PlayerType::Nation;
        engine.state.player_mut(1).unwrap().iq_points = 500.0;
        engine.state.player_mut(1).unwrap().gold = 100_000_000.0;
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        add_nuclear_city(&mut engine, 102, 1, 0);

        engine.buildings.push(crate::building::Building {
            id: 100,
            owner_id: 1,
            tile_idx: 0,
            kind: BuildingKind::MilitaryCamp,
            level: BuildingKind::STRATEGIC_LEVEL,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        engine.buildings.push(crate::building::Building {
            id: 101,
            owner_id: 2,
            tile_idx: 1,
            kind: BuildingKind::City,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });

        engine.refresh_building_grid();
        let mut decisions = Vec::new();
        engine.maybe_launch_nuke(1, &mut decisions, 135, &[2], None);
        assert!(decisions.is_empty());

        engine.state.player_mut(2).unwrap().disconnected = true;
        engine.maybe_launch_nuke(1, &mut decisions, 135, &[2], None);
        assert!(!decisions.is_empty());
        decisions.clear();
        engine.recent_nuke_targets.clear();
        engine.state.player_mut(2).unwrap().disconnected = false;

        engine.state.tick = 1_349;
        engine.maybe_launch_nuke(1, &mut decisions, 135, &[2], None);
        assert!(decisions.is_empty());

        engine.state.tick = 1_350;
        engine.maybe_launch_nuke(1, &mut decisions, 135, &[2], None);
        assert!(!decisions.is_empty());

        decisions.clear();
        engine.recent_nuke_targets.clear();
        engine.maybe_launch_nuke(1, &mut decisions, 135, &[2], Some(2));
        assert!(!decisions.is_empty());
    }

    #[test]
    fn test_team_alliance_prohibited() {
        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().team = Some(crate::protocol::Team::RED);
        engine.state.player_mut(2).unwrap().team = Some(crate::protocol::Team::RED);
        engine.state.player_mut(1).unwrap().iq_points = 500.0;

        let stamped = crate::protocol::StampedIntent {
            player_id: 1,
            intent: crate::protocol::GameplayIntent::ProposeAlliance { target_player: 2 },
        };
        engine.apply_stamped_intent(&stamped, 0);
        assert!(
            engine.alliances_proposed.is_empty(),
            "Teammates should not be allowed to propose alliance"
        );
    }

    fn test_engine_nation_mid_game() -> SowEngine {
        let w = 64u32;
        let h = 64u32;
        let config = crate::game_config::GameConfig::default();
        let mut game = GameState::new(42, w, h, config.clone());
        game.phase = GamePhase::Playing;

        for t in game.map.terrain.iter_mut() {
            *t = crate::map::MapTile::from_byte(0b1000_0000);
        }

        let owner = 1u16;
        let mut sum_x = 0u64;
        let mut sum_y = 0u64;
        let mut count = 0u32;
        for y in 10..50 {
            for x in 10..50 {
                game.map.set_owner_id(x, y, owner);
                sum_x += x as u64;
                sum_y += y as u64;
                count += 1;
            }
        }

        let mut nation = Player::new_nation(1, "Nation1".into(), [1.0, 0.0, 0.0], &config);
        nation.iq_points = 500.0;
        nation.gold = 100_000.0;
        nation.troops = 10_000.0;
        nation.tile_count = count;
        nation.sum_x = sum_x;
        nation.sum_y = sum_y;
        for x in 10..50 {
            nation.border_insert(10 * w + x);
            nation.border_insert(49 * w + x);
        }
        for y in 11..49 {
            nation.border_insert(y * w + 10);
            nation.border_insert(y * w + 49);
        }
        game.players.push(nation);
        game.player_lookup = vec![None, Some(0)];

        let mut engine = SowEngine::new(game, WaterComponents::default());
        let city_positions = [(15, 15), (15, 35), (35, 15), (25, 25), (20, 40), (40, 20)];
        for (i, (cx, cy)) in city_positions.iter().enumerate() {
            let tile_idx = cy * w + cx;
            engine.buildings.push(crate::building::Building {
                id: (i as u64) + 1,
                owner_id: 1,
                tile_idx,
                kind: crate::game::BuildingKind::City,
                level: 1,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: 1,
            });
        }
        engine.refresh_building_grid();
        engine.building_aggregates_dirty = true;
        engine
    }

    fn test_engine_advanced_tribe() -> SowEngine {
        let w = 48u32;
        let h = 48u32;
        let config = crate::game_config::GameConfig::default();
        let mut game = GameState::new(42, w, h, config.clone());
        game.phase = GamePhase::Playing;

        for t in game.map.terrain.iter_mut() {
            *t = crate::map::MapTile::from_byte(0b1000_0000);
        }

        let owner = 10u16;
        let mut sum_x = 0u64;
        let mut sum_y = 0u64;
        let mut count = 0u32;
        for y in 4..28 {
            for x in 4..28 {
                game.map.set_owner_id(x, y, owner);
                sum_x += x as u64;
                sum_y += y as u64;
                count += 1;
            }
        }

        let mut tribe = Player::new_bot(10, "Tribe10".into(), [0.0, 1.0, 0.0], &config);
        tribe.iq = 110;
        tribe.iq_points = 500.0;
        tribe.gold = 50_000.0;
        tribe.troops = 5_000.0;
        tribe.tile_count = count;
        tribe.sum_x = sum_x;
        tribe.sum_y = sum_y;
        for x in 4..28 {
            tribe.border_insert(4 * w + x);
            tribe.border_insert(27 * w + x);
        }
        for y in 5..27 {
            tribe.border_insert(y * w + 4);
            tribe.border_insert(y * w + 27);
        }
        game.players.push(tribe);
        let mut lookup = vec![None; 11];
        lookup[10] = Some(0);
        game.player_lookup = lookup;

        let mut engine = SowEngine::new(game, WaterComponents::default());
        engine.refresh_building_grid();
        engine.building_aggregates_dirty = true;
        engine
    }

    #[test]
    fn test_nation_keeps_building_mid_game() {
        for difficulty in [BotDifficulty::Vanilla, BotDifficulty::Terminator] {
            let decide = |engine: &mut SowEngine| {
                let slot = AiSlot {
                    bot_id: 1,
                    tier: AiTier::Nation,
                    do_attack: false,
                    do_structures: true,
                    is_under_attack: false,
                    ghost_retaliation: None,
                    profile: ai_profile_for(
                        &crate::game_config::AiTuning::default(),
                        AiTier::Nation,
                        difficulty,
                    ),
                };
                let mut decisions = Vec::new();
                engine.nation_run_structure_build_for_slot(
                    &slot,
                    1,
                    140,
                    5.0,
                    &crate::intent::nation::AiTickShared::default(),
                    &mut decisions,
                );
                decisions.pop().map(|decision| decision.intent)
            };

            let mut opening = test_engine_nation_mid_game();
            opening.state.config.bot_difficulty = difficulty;
            opening.state.player_mut(1).unwrap().gold = 160.0;
            opening.buildings.clear();
            opening.building_grid.dirty = true;
            let intent = decide(&mut opening).expect("first city");
            assert!(matches!(
                intent,
                GameplayIntent::BuildStructure {
                    kind: BuildingKind::City,
                    ..
                }
            ));
            opening.apply_stamped_intent(
                &crate::protocol::StampedIntent {
                    player_id: 1,
                    intent,
                },
                0,
            );
            assert_eq!(opening.buildings.len(), 1);
            assert_eq!(opening.buildings[0].active_level(), 0);
            assert!(
                decide(&mut opening).is_none(),
                "{difficulty:?} founded a second city during opening"
            );
            opening.buildings[0].ticks_until_complete = 1;
            opening.execute_construction();
            assert!(
                matches!(
                    decide(&mut opening),
                    Some(GameplayIntent::BuildStructure { kind, .. }) if kind.is_non_city()
                ),
                "{difficulty:?} did not choose a first district"
            );

            let mut engine = test_engine_nation_mid_game();
            engine.state.config.bot_difficulty = difficulty;
            engine.state.next_building_id = engine.buildings.len() as u64 + 1;
            engine.buildings[0].level = 8;
            engine.refresh_building_aggregates();
            let city_cost = engine.foundation_quote(1, BuildingKind::City).unwrap().1;
            let budget = city_cost + 50.0;
            engine.state.player_mut(1).unwrap().gold = budget;
            assert!(
                matches!(
                    decide(&mut engine),
                    Some(GameplayIntent::BuildStructure { kind, .. }) if kind.is_non_city()
                ),
                "{difficulty:?} preferred another cheap city to a district"
            );

            let initial_count = engine.buildings.len();
            engine.state.player_mut(1).unwrap().gold = 100_000.0;
            run_building_sim_ticks(&mut engine, 2000);
            let cities = engine
                .buildings
                .iter()
                .filter(|b| b.kind == BuildingKind::City)
                .count();
            assert_eq!(
                cities, initial_count,
                "{difficulty:?} grew beyond its city quota"
            );
            assert!(
                engine.buildings.len() > initial_count,
                "{difficulty:?} built no districts"
            );
            assert!(
                engine
                    .buildings
                    .iter()
                    .any(|b| b.id > 1 && b.active_level() > b.base_level),
                "{difficulty:?} did not complete any upgrades"
            );
        }
    }

    #[test]
    fn test_advanced_tribe_can_build() {
        let mut engine = test_engine_advanced_tribe();
        let initial_count = engine.buildings.len();
        engine.state.config.global_speed_multiplier = 1.0;
        for _ in 0..1000 {
            engine.state.tick += 1;
            engine.execute_income();
            engine.execute_ai_think();
        }
        assert!(
            engine.buildings.len() > initial_count,
            "advanced tribe (id % 10) should build structures (had {initial_count}, now {})",
            engine.buildings.len()
        );
        let cfg = crate::game_config::GameConfig::default();
        assert_eq!(cfg.starting_gold, 100.0);
        assert_eq!(Player::new_bot(99, "T".into(), [0.0; 3], &cfg).gold, 75.0);
        assert_eq!(
            Player::new_nation(98, "N".into(), [0.0; 3], &cfg).gold,
            100.0
        );
    }

    fn run_building_sim_ticks(engine: &mut SowEngine, ticks: u64) {
        engine.state.config.global_speed_multiplier = 1.0;
        for _ in 0..ticks {
            engine.state.tick += 1;
            engine.execute_income();
            engine.execute_ai_think();
            engine.execute_construction();
        }
    }

    type BuildingSimFingerprint = (usize, u64, f64, f64, Vec<(u64, u32, u8, u8)>);

    fn building_sim_fingerprint(engine: &SowEngine, player_id: u16) -> BuildingSimFingerprint {
        let mut snaps: Vec<(u64, u32, u8, u8)> = engine
            .buildings
            .iter()
            .filter(|b| b.owner_id == player_id)
            .map(|b| (b.id, b.tile_idx, b.kind as u8, b.level))
            .collect();
        snaps.sort_by_key(|s| s.0);
        let level_sum: u64 = snaps.iter().map(|s| s.3 as u64).sum();
        let gold = engine
            .state
            .player(player_id)
            .map(|p| p.gold)
            .unwrap_or(0.0);
        let iq_pts = engine
            .state
            .player(player_id)
            .map(|p| p.iq_points)
            .unwrap_or(0.0);
        (snaps.len(), level_sum, gold, iq_pts, snaps)
    }

    #[test]
    fn test_ai_building_simulation_is_deterministic() {
        let mut a = test_engine_nation_mid_game();
        run_building_sim_ticks(&mut a, 500);
        let fp_a = building_sim_fingerprint(&a, 1);

        let mut b = test_engine_nation_mid_game();
        run_building_sim_ticks(&mut b, 500);
        let fp_b = building_sim_fingerprint(&b, 1);

        assert_eq!(
            fp_a, fp_b,
            "identical seed/setup must produce identical building state after 500 ticks"
        );
    }

    #[test]
    fn test_bot_structure_target_count_floor_is_stable() {
        // Low IQ (Tribes): factor 0.4 gives defensive Towers and scaled economy
        assert_eq!(bot_structure_target_count(BuildingKind::City, 10, 85), 4);
        assert_eq!(bot_structure_target_count(BuildingKind::Tower, 10, 85), 1);
        assert_eq!(bot_structure_target_count(BuildingKind::Tower, 1, 85), 1);
        // Mid IQ: 50% of high-IQ quotas, deterministic floor
        assert_eq!(
            bot_structure_target_count(BuildingKind::TradingPost, 8, 110),
            2
        );
        // High IQ: full quotas
        assert_eq!(bot_structure_target_count(BuildingKind::Port, 10, 140), 3);

        use crate::intent::nation::structures::BotCityExpansion;
        let mut agg = crate::building::BuildingAggregate {
            count_city: 6,
            ready_city_count: 6,
            ..Default::default()
        };
        assert!(!BotCityExpansion::new(&agg, 1, 140).can_found);
        assert!(BotCityExpansion::new(&agg, 5, 140).can_found);
        agg.count_city += 1;
        assert!(!BotCityExpansion::new(&agg, 8, 140).can_found);
    }

    #[test]
    fn test_structure_upgrade_uses_an_explicit_intent() {
        let w = 32u32;
        let config = crate::game_config::GameConfig::default();
        let mut game = GameState::new(42, w, w, config.clone());
        game.phase = GamePhase::Playing;
        for t in game.map.terrain.iter_mut() {
            *t = crate::map::MapTile::from_byte(0b1000_0000);
        }
        for y in 0..w {
            for x in 0..w {
                game.map.set_owner_id(x, y, 1);
            }
        }
        let mut nation = Player::new_nation(1, "N".into(), [1.0, 0.0, 0.0], &config);
        nation.gold = 1_000_000.0;
        nation.iq = 140;
        nation.iq_points = 500.0;
        nation.tile_count = w * w;
        game.players.push(nation);
        game.player_lookup = vec![None, Some(0)];

        let mut engine = SowEngine::new(game, WaterComponents::default());
        let city_tile = 16 * w + 16;
        let district_tile = 16 * w + 20;
        engine.buildings.push(crate::building::Building {
            id: 1,
            owner_id: 1,
            tile_idx: city_tile,
            kind: BuildingKind::City,
            level: 2,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        engine.buildings.push(crate::building::Building {
            id: 2,
            owner_id: 1,
            tile_idx: district_tile,
            kind: BuildingKind::TradingPost,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        engine.refresh_building_grid();

        engine.apply_stamped_intent(
            &crate::protocol::StampedIntent {
                player_id: 1,
                intent: crate::protocol::GameplayIntent::BuildStructure {
                    kind: BuildingKind::TradingPost,
                    target_tile: district_tile,
                },
            },
            0,
        );

        assert_eq!(engine.buildings.len(), 2);
        assert_eq!(engine.buildings[1].level, 1);

        engine.apply_stamped_intent(
            &crate::protocol::StampedIntent {
                player_id: 1,
                intent: crate::protocol::GameplayIntent::UpgradeStructure { building_id: 2 },
            },
            0,
        );
        assert_eq!(engine.buildings[1].level, 2);
    }

    #[test]
    fn test_tribe_buildings_not_purged() {
        let mut engine = test_engine_two_players(42);
        engine.buildings.push(crate::building::Building {
            id: 50,
            owner_id: 2,
            tile_idx: 1,
            kind: crate::game::BuildingKind::City,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        engine.building_aggregates_dirty = true;
        engine.execute_income();
        assert!(
            engine
                .buildings
                .iter()
                .any(|b| b.id == 50 && b.owner_id == 2),
            "standard tribe buildings must not be deleted by income tick"
        );
    }

    // ── Food chain + tier semantics regression tests ──────────────────────
    // The AI personality system must key on (player_type, is_ai_controlled)
    // via `ai_tier` — NOT on `bot_id % N` arithmetic, which used to mint
    // accidental élite tribes and bottom-band ghosts that inverted the chain.

    #[test]
    fn test_ai_tier_resolves_from_type_not_id() {
        use crate::intent::nation::profile::{AiTier, ai_tier};
        use crate::player::PlayerType;

        // Ghost = Human + is_ai_controlled, regardless of id.
        assert_eq!(ai_tier(PlayerType::Human, true), Some(AiTier::Ghost));
        assert_eq!(ai_tier(PlayerType::Human, false), None); // real human: no AI
        // Nation and Bot map by type, never by id.
        assert_eq!(ai_tier(PlayerType::Nation, false), Some(AiTier::Nation));
        assert_eq!(ai_tier(PlayerType::Bot, false), Some(AiTier::Tribe));
        assert_eq!(ai_tier(PlayerType::Bot, true), Some(AiTier::Tribe));
        // A tribe with an "élite-looking" id must STILL be a tribe (no id%100 carve-out).
        assert_eq!(ai_tier(PlayerType::Bot, false), Some(AiTier::Tribe));
    }

    #[test]
    fn test_ghost_answers_teammate_resource_request_without_alliance() {
        use crate::protocol::{GameplayIntent, Team};

        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().team = Some(Team::RED);
        engine.state.player_mut(2).unwrap().team = Some(Team::RED);
        engine.state.player_mut(1).unwrap().troops = 1_000.0;
        engine.state.player_mut(1).unwrap().max_troops = 1_000.0;
        engine.state.player_mut(1).unwrap().iq_points = 50.0;
        engine.state.player_mut(2).unwrap().troops = 100.0;

        // No formal alliance: team membership alone must be enough.
        engine
            .resource_requests_proposed
            .push(crate::engine::ResourceRequestProposed {
                proposer: 2,
                target: 1,
                gold: 100.0,
                troops: 50.0,
                pay_gold: 0.0,
                pay_troops: 0.0,
                created_tick: 0,
            });

        let mut decisions = Vec::new();
        engine.nation_run_diplomacy_for_slot(
            (1, 160),
            (5.0, 5.0),
            &[],
            false,
            false,
            &mut decisions,
        );

        assert!(decisions.iter().any(|d| matches!(
            d.intent,
            GameplayIntent::AcceptResourceRequest { target_player: 2 }
        )));
        assert_eq!(engine.state.player(1).unwrap().iq_points, 45.0);
    }

    #[test]
    fn campaign_enemy_with_alliance_offers_disabled_never_proposes_one() {
        use crate::protocol::{CampaignRelation, GameplayIntent};

        let mut engine = test_engine_two_players(42);
        engine.campaign_relations.insert(1, CampaignRelation::Enemy);
        engine.campaign_can_request_alliance.insert(1, false);
        engine.state.player_mut(1).unwrap().troops = 100.0;
        engine.state.player_mut(1).unwrap().tile_count = 5;
        engine.state.player_mut(2).unwrap().troops = 1_000.0;
        engine.state.player_mut(2).unwrap().tile_count = 10;

        for _ in 0..128 {
            let mut decisions = Vec::new();
            engine.nation_run_diplomacy_for_slot(
                (1, 135),
                (5.0, 5.0),
                &[2],
                false,
                false,
                &mut decisions,
            );
            assert!(
                !decisions.iter().any(|decision| matches!(
                    decision.intent,
                    GameplayIntent::ProposeAlliance { .. }
                ))
            );
        }
    }

    #[test]
    fn campaign_bot_does_not_renew_a_permanent_alliance() {
        use crate::protocol::{CampaignRelation, GameplayIntent};

        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        engine.state.player_mut(1).unwrap().iq_points = 10_000.0;
        engine.state.player_mut(1).unwrap().alliances.push(2);
        engine.state.player_mut(2).unwrap().alliances.push(1);
        engine
            .campaign_relations
            .insert(1, CampaignRelation::Allied);

        for _ in 0..128 {
            let mut decisions = Vec::new();
            engine.nation_run_diplomacy_for_slot(
                (1, 135),
                (5.0, 5.0),
                &[2],
                false,
                false,
                &mut decisions,
            );
            assert!(
                !decisions.iter().any(|decision| matches!(
                    decision.intent,
                    GameplayIntent::ProposeAlliance { .. }
                ))
            );
        }
    }

    #[test]
    fn gameplay_bot_still_proposes_to_renew_a_timed_alliance() {
        use crate::diplomacy::ALLIANCE_RENEWAL_WINDOW_TICKS;
        use crate::protocol::GameplayIntent;

        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        engine.state.player_mut(1).unwrap().iq_points = 10_000.0;
        engine.state.player_mut(1).unwrap().alliances.push(2);
        engine
            .state
            .player_mut(1)
            .unwrap()
            .alliance_timers
            .insert(2, ALLIANCE_RENEWAL_WINDOW_TICKS);
        engine.state.player_mut(2).unwrap().alliances.push(1);
        engine
            .state
            .player_mut(2)
            .unwrap()
            .alliance_timers
            .insert(1, ALLIANCE_RENEWAL_WINDOW_TICKS);

        let mut proposed = false;
        for _ in 0..128 {
            let mut decisions = Vec::new();
            engine.nation_run_diplomacy_for_slot(
                (1, 135),
                (5.0, 5.0),
                &[2],
                false,
                false,
                &mut decisions,
            );
            if decisions.iter().any(|decision| {
                matches!(
                    decision.intent,
                    GameplayIntent::ProposeAlliance { target_player: 2 }
                )
            }) {
                proposed = true;
                break;
            }
        }

        assert!(proposed, "timed alliance should remain renewable");
    }

    #[test]
    fn neutral_campaign_bot_with_alliance_offers_enabled_can_propose() {
        use crate::protocol::{CampaignRelation, GameplayIntent};

        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        engine.state.player_mut(1).unwrap().iq_points = 10_000.0;
        engine.state.player_mut(2).unwrap().troops = 1_000.0;
        engine.state.player_mut(2).unwrap().tile_count = 10;
        engine
            .campaign_relations
            .insert(1, CampaignRelation::Neutral);
        engine.campaign_can_request_alliance.insert(1, true);

        let mut proposed = false;
        for _ in 0..512 {
            let mut decisions = Vec::new();
            engine.nation_run_diplomacy_for_slot(
                (1, 135),
                (5.0, 5.0),
                &[2],
                false,
                false,
                &mut decisions,
            );
            if decisions.iter().any(|decision| {
                matches!(
                    decision.intent,
                    GameplayIntent::ProposeAlliance { target_player: 2 }
                )
            }) {
                proposed = true;
                break;
            }
        }

        assert!(
            proposed,
            "enabled neutral campaign faction should offer alliance"
        );
    }

    #[test]
    fn campaign_assault_marks_every_living_team_faction_and_breaks_target_alliances() {
        use crate::protocol::{CampaignRelation, Team};

        let mut engine = test_engine_two_players(42);
        let config = engine.state.config.clone();
        let mut second_attacker =
            Player::new_bot(3, "Roman reserve".into(), [1.0, 0.0, 0.0], &config);
        second_attacker.team = Some(Team::RED);
        second_attacker.tile_count = 5;
        engine.state.register_player(second_attacker);
        let mut defeated_attacker =
            Player::new_bot(4, "Defeated Roman force".into(), [1.0, 0.0, 0.0], &config);
        defeated_attacker.team = Some(Team::RED);
        defeated_attacker.tile_count = 5;
        defeated_attacker.alive = false;
        engine.state.register_player(defeated_attacker);
        let mut unlisted_attacker =
            Player::new_bot(5, "Unlisted force".into(), [1.0, 0.0, 0.0], &config);
        unlisted_attacker.team = Some(Team::RED);
        unlisted_attacker.tile_count = 5;
        engine.state.register_player(unlisted_attacker);
        engine.state.player_mut(1).unwrap().team = Some(Team::RED);
        engine.state.player_mut(2).unwrap().team = Some(Team::BLUE);
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        engine.state.player_mut(1).unwrap().alliances.push(2);
        engine.state.player_mut(2).unwrap().alliances.push(1);
        engine.campaign_faction_ids.extend([
            (1, "legion_a".to_string()),
            (3, "legio_ii_augusta".to_string()),
            (4, "defeated_roman_force".to_string()),
        ]);
        engine
            .campaign_relations
            .insert(1, CampaignRelation::Neutral);
        engine
            .campaign_relations
            .insert(3, CampaignRelation::Neutral);

        assert_eq!(
            engine.campaign_relations.get(&3),
            Some(&CampaignRelation::Neutral)
        );
        assert_eq!(
            engine.activate_campaign_assault(Team::RED, 2, false, false, None, false),
            2
        );
        assert_eq!(
            engine.campaign_relations.get(&1),
            Some(&CampaignRelation::Enemy)
        );
        assert_eq!(
            engine.campaign_relations.get(&3),
            Some(&CampaignRelation::Enemy)
        );
        assert_eq!(
            engine.campaign_faction_ids.get(&3).map(String::as_str),
            Some("legio_ii_augusta")
        );
        assert_eq!(engine.campaign_assault_targets.get(&1), Some(&vec![2]));
        assert_eq!(engine.campaign_assault_targets.get(&3), Some(&vec![2]));
        assert!(
            !engine.campaign_assault_targets.contains_key(&4),
            "defeated campaign factions must not return for the final assault"
        );
        assert!(
            !engine.campaign_assault_targets.contains_key(&5),
            "only listed campaign factions join the assault"
        );
        assert!(!engine.state.player(1).unwrap().alliances.contains(&2));
        assert!(!engine.state.player(2).unwrap().alliances.contains(&1));
    }

    #[test]
    fn final_assault_uses_live_alliances_without_recalling_in_flight_forces() {
        use crate::protocol::Team;

        let mut engine = test_engine_two_players(52);
        let config = engine.state.config.clone();
        engine.state.player_mut(1).unwrap().team = Some(Team::RED);
        engine.state.player_mut(1).unwrap().troops = 300.0;
        engine.state.player_mut(1).unwrap().max_troops = 1000.0;
        {
            let boudica = engine.state.player_mut(2).unwrap();
            boudica.player_type = PlayerType::Human;
            boudica.team = None;
            boudica.max_troops = 1000.0;
            boudica.alliances.extend([3, 4]);
        }

        let mut blue_ally = Player::new_bot(3, "Blue ally".into(), [0.1, 0.4, 0.9], &config);
        blue_ally.team = Some(Team::BLUE);
        blue_ally.tile_count = 1;
        blue_ally.max_troops = 2000.0;
        blue_ally.alliances.push(2);
        blue_ally.border_insert(8);
        engine.state.register_player(blue_ally);
        let mut teamless_ally =
            Player::new_bot(4, "Teamless ally".into(), [0.2, 0.7, 0.4], &config);
        teamless_ally.tile_count = 1;
        teamless_ally.max_troops = 3000.0;
        teamless_ally.alliances.push(2);
        teamless_ally.border_insert(9);
        engine.state.register_player(teamless_ally);
        let mut later_ally = Player::new_bot(5, "Later ally".into(), [0.7, 0.5, 0.2], &config);
        later_ally.tile_count = 1;
        later_ally.max_troops = 4000.0;
        later_ally.border_insert(16);
        engine.state.register_player(later_ally);
        for tile in [8, 9, 16] {
            engine.state.map.terrain[tile] = crate::map::MapTile::from_byte(0x80);
        }
        engine.state.map.set_owner_id(0, 1, 3);
        engine.state.map.set_owner_id(1, 1, 4);
        engine.state.map.set_owner_id(0, 2, 5);
        engine.state.player_mut(1).unwrap().border_insert(8);

        engine
            .campaign_faction_ids
            .insert(1, "suetonius_paulinus".into());
        engine.campaign_assault_force_ids.insert(1);
        let activated =
            engine.activate_campaign_assault(Team::RED, 2, false, true, Some((2.0, 3)), false);
        assert_eq!(activated, 1);
        assert_eq!(
            engine.campaign_assault_targets.get(&1),
            Some(&vec![2, 3, 4])
        );
        let first_wave: Vec<_> = engine
            .attacks
            .iter()
            .filter(|attack| attack.owner_id == 1)
            .collect();
        let mut first_wave_targets: Vec<_> = first_wave
            .iter()
            .map(|attack| attack.target_owner)
            .collect();
        first_wave_targets.sort_unstable();
        assert_eq!(first_wave_targets, [2, 3, 4]);
        assert!(
            first_wave
                .iter()
                .all(|attack| attack.created_tick == engine.state.tick)
        );
        let first_wave_troops: f64 = first_wave.iter().map(|attack| attack.troops).sum();
        assert!((first_wave_troops - 3_000.0).abs() < 0.01);
        assert_eq!(engine.campaign_assault.as_ref().unwrap().phase_index, 1);

        let attack_count = engine.attacks.len();
        assert_eq!(
            engine.activate_campaign_assault(Team::RED, 2, false, true, Some((2.0, 3)), false),
            1
        );
        assert_eq!(
            engine.attacks.len(),
            attack_count,
            "repeated activation must not launch or create troops again"
        );

        let incoming_for = |engine: &SowEngine, target_id| {
            engine
                .attacks
                .iter()
                .filter(|attack| attack.owner_id == 1 && attack.target_owner == target_id)
                .map(|attack| attack.troops)
                .sum::<f64>()
                + engine
                    .fleets
                    .iter()
                    .filter(|fleet| fleet.owner_id == 1 && fleet.target_owner == target_id)
                    .map(|fleet| fleet.troops)
                    .sum::<f64>()
        };
        let former_ally_in_flight = incoming_for(&engine, 3);
        let before_new_ally_wave = [
            incoming_for(&engine, 2),
            incoming_for(&engine, 4),
            incoming_for(&engine, 5),
        ];
        engine
            .state
            .player_mut(2)
            .unwrap()
            .alliances
            .retain(|id| *id != 3);
        engine
            .state
            .player_mut(3)
            .unwrap()
            .alliances
            .retain(|id| *id != 2);
        engine.state.player_mut(2).unwrap().alliances.push(5);
        engine.state.player_mut(5).unwrap().alliances.push(2);
        engine.state.tick += 29;
        engine.update_campaign_assault();
        assert_eq!(engine.campaign_assault.as_ref().unwrap().phase_index, 1);
        assert_eq!(
            engine.campaign_assault_targets.get(&1),
            Some(&vec![2, 3, 4])
        );
        engine.state.tick += 1;
        engine.update_campaign_assault();
        assert_eq!(
            engine.campaign_assault_targets.get(&1),
            Some(&vec![2, 4, 5])
        );
        assert_eq!(incoming_for(&engine, 3), former_ally_in_flight);
        assert!(
            !engine
                .campaign_assault_targets
                .get(&1)
                .unwrap()
                .contains(&3),
            "a former ally receives no new campaign orders"
        );
        let new_ally_wave = [
            incoming_for(&engine, 2),
            incoming_for(&engine, 4),
            incoming_for(&engine, 5),
        ];
        assert!(new_ally_wave[2] > before_new_ally_wave[2]);
        let army_mass = engine.state.player(1).unwrap().troops
            + engine
                .attacks
                .iter()
                .filter(|attack| attack.owner_id == 1)
                .map(|attack| attack.troops)
                .sum::<f64>()
            + engine
                .fleets
                .iter()
                .filter(|fleet| fleet.owner_id == 1)
                .map(|fleet| fleet.troops)
                .sum::<f64>();
        assert!(
            (army_mass - 16_000.0).abs() < 0.01,
            "live allied capacity must set the refreshed 2:1 force total"
        );

        let in_flight_before_final_target_change = [
            incoming_for(&engine, 3),
            incoming_for(&engine, 4),
            incoming_for(&engine, 5),
        ];
        engine.state.player_mut(2).unwrap().alliances.clear();
        engine.state.player_mut(4).unwrap().alliances.clear();
        engine.state.player_mut(5).unwrap().alliances.clear();
        engine.state.tick += 30;
        engine.update_campaign_assault();
        assert_eq!(
            [
                incoming_for(&engine, 3),
                incoming_for(&engine, 4),
                incoming_for(&engine, 5),
            ],
            in_flight_before_final_target_change,
            "already-launched attacks remain unchanged after alliance changes"
        );
        let army_mass = engine.state.player(1).unwrap().troops
            + engine
                .attacks
                .iter()
                .filter(|attack| attack.owner_id == 1)
                .map(|attack| attack.troops)
                .sum::<f64>()
            + engine
                .fleets
                .iter()
                .filter(|fleet| fleet.owner_id == 1)
                .map(|fleet| fleet.troops)
                .sum::<f64>();
        assert!(
            (army_mass - 8_000.0).abs() < 0.01,
            "existing in-flight troops remain; standing reserves stop at the new cap"
        );
        assert!(
            !engine
                .campaign_assault_targets
                .get(&1)
                .unwrap()
                .contains(&4)
        );
        assert!(
            !engine
                .campaign_assault_targets
                .get(&1)
                .unwrap()
                .contains(&5)
        );

        // Clearing flights does not reuse a release budget already spent in this 12-second window.
        engine.attacks.clear();
        engine.fleets.clear();
        engine.state.tick += 30;
        engine.update_campaign_assault();
        let army_mass = engine.state.player(1).unwrap().troops
            + engine
                .attacks
                .iter()
                .filter(|attack| attack.owner_id == 1)
                .map(|attack| attack.troops)
                .sum::<f64>()
            + engine
                .fleets
                .iter()
                .filter(|fleet| fleet.owner_id == 1)
                .map(|fleet| fleet.troops)
                .sum::<f64>();
        assert!((army_mass - 2_000.0).abs() < 0.01);
        assert!(engine.attacks.is_empty());

        engine.state.tick += 30;
        engine.update_campaign_assault();
        assert_eq!(engine.campaign_assault.as_ref().unwrap().phase_index, 1);
        assert!(
            !engine.attacks.is_empty(),
            "the next 12-second window releases troops again"
        );
    }

    #[test]
    fn final_assault_distributes_troops_over_four_phases_and_repeats_by_sea() {
        use crate::game::{GamePhase, GameState};
        use crate::map::MapTile;
        use crate::protocol::Team;
        use crate::water_components::WaterComponents;

        let config = crate::game_config::GameConfig::default();
        let mut state = GameState::new(54, 10, 10, config.clone());
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0x20));

        for id in 1..=5 {
            let mut roman = Player::new_bot(id, format!("Roman {id}"), [0.9, 0.1, 0.1], &config);
            roman.team = Some(Team::RED);
            roman.troops = 3_000.0;
            roman.max_troops = 3_000.0;
            roman.tile_count = 1;
            roman.border_insert((id as u32 - 1) * 2 * 10);
            state.register_player(roman);
            let tile = (id as u32 - 1) * 2 * 10;
            state.map.terrain[tile as usize] = MapTile::from_byte(0xC0);
            state.map.set_owner_id(0, tile / 10, id);
        }

        let mut boudica = Player::new_human(6, "Boudica".into(), [0.2, 0.5, 1.0], &config);
        boudica.tile_count = 1;
        boudica.max_troops = 1_000.0;
        boudica.border_insert(9);
        for ally_id in [7, 8, 9, 10, 11] {
            boudica.alliances.push(ally_id);
        }
        boudica.alliances.push(13);
        state.register_player(boudica);
        state.map.terrain[9] = MapTile::from_byte(0xC0);
        state.map.set_owner_id(9, 0, 6);
        for (id, team) in [(7, Some(Team::BLUE)), (8, None), (9, Some(Team::RED))] {
            let mut ally = Player::new_bot(id, format!("Ally {id}"), [0.2, 0.5, 1.0], &config);
            ally.team = team;
            ally.tile_count = 1;
            ally.max_troops = 500.0;
            ally.alliances.push(6);
            let tile = (id as u32 - 5) * 10 + 9;
            ally.border_insert(tile);
            state.register_player(ally);
            state.map.terrain[tile as usize] = MapTile::from_byte(0xC0);
            state.map.set_owner_id(9, tile / 10, id);
        }
        for (id, dead, mutual) in [
            (10, true, true),
            (11, false, false),
            (12, false, false),
            (13, false, true),
        ] {
            let mut faction =
                Player::new_bot(id, format!("Faction {id}"), [0.4, 0.4, 0.4], &config);
            faction.alive = !dead;
            faction.tile_count = 1;
            faction.max_troops = 4_000.0;
            if mutual {
                faction.alliances.push(6);
            }
            let tile = (id as u32 - 4) * 10 + 9;
            faction.border_insert(tile);
            state.register_player(faction);
            state.map.terrain[tile as usize] = MapTile::from_byte(0xC0);
            state.map.set_owner_id(9, tile / 10, id);
        }

        let water = WaterComponents::compute(&state.map, |_| {});
        let mut engine = SowEngine::new(state, water);
        for id in 1..=5 {
            engine.campaign_assault_force_ids.insert(id);
            engine
                .campaign_faction_ids
                .insert(id, format!("roman_{id}"));
        }
        engine
            .campaign_relations
            .insert(11, crate::protocol::CampaignRelation::Allied);
        engine
            .campaign_relations
            .insert(12, crate::protocol::CampaignRelation::Neutral);
        engine
            .campaign_relations
            .insert(13, crate::protocol::CampaignRelation::Enemy);

        assert_eq!(
            engine.activate_campaign_assault(Team::RED, 6, false, true, Some((2.0, 3)), false),
            5
        );
        assert_eq!(
            engine.campaign_assault_targets.get(&1),
            Some(&vec![6, 7, 8, 9, 11])
        );
        assert_eq!(
            engine.fleets.len(),
            25,
            "each Roman force must share its first phase across the reachable live targets"
        );
        for roman_id in 1..=5 {
            let targets: std::collections::HashSet<_> = engine
                .fleets
                .iter()
                .filter(|fleet| fleet.owner_id == roman_id)
                .map(|fleet| fleet.target_owner)
                .collect();
            assert_eq!(targets, [6, 7, 8, 9, 11].into_iter().collect());
            assert!((engine.state.player(roman_id).unwrap().troops - 1_950.0).abs() < 0.01);
        }
        let first_phase: f64 = engine.fleets.iter().map(|fleet| fleet.troops).sum();
        assert!(
            (first_phase - 3_250.0).abs() < 0.01,
            "the immediate phase releases one quarter of the configured 2:1 force"
        );
        for phase in 2..=4 {
            engine.state.tick += 30;
            engine.update_campaign_assault();
            assert_eq!(engine.campaign_assault.as_ref().unwrap().phase_index, phase);
            let released: f64 = engine.fleets.iter().map(|fleet| fleet.troops).sum();
            assert!(released <= 13_000.0 + 0.01);
        }
        let full_window: f64 = engine.fleets.iter().map(|fleet| fleet.troops).sum();
        assert!((full_window - 13_000.0).abs() < 0.01);
        let served: std::collections::HashSet<_> = engine
            .campaign_assault
            .as_ref()
            .unwrap()
            .target_last_dispatched_wave
            .keys()
            .copied()
            .collect();
        assert_eq!(served, [6, 7, 8, 9, 11].into_iter().collect());

        engine.fleets.clear();
        engine.state.tick += 30;
        engine.update_campaign_assault();
        assert_eq!(engine.campaign_assault.as_ref().unwrap().phase_index, 1);
        let next_window_phase: f64 = engine.fleets.iter().map(|fleet| fleet.troops).sum();
        assert!((next_window_phase - 3_250.0).abs() < 0.01);
    }

    #[test]
    fn final_assault_summons_one_reserve_if_every_tagged_force_is_dead() {
        use crate::protocol::Team;

        let mut engine = test_engine_two_players(53);
        engine
            .state
            .map
            .terrain
            .fill(crate::map::MapTile::from_byte(0x80));
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        engine.state.player_mut(2).unwrap().team = None;
        engine.state.player_mut(1).unwrap().team = Some(Team::RED);
        engine
            .campaign_faction_ids
            .insert(1, "legio_xiv_gemina".into());
        engine.campaign_assault_force_ids.insert(1);
        engine.kill_player(1);

        assert_eq!(
            engine.activate_campaign_assault(Team::RED, 2, false, true, Some((2.0, 10)), true),
            1
        );
        let reserves: Vec<_> = engine
            .state
            .players
            .iter()
            .filter(|player| player.name == "Roman Reserve" && player.alive)
            .collect();
        assert_eq!(reserves.len(), 1);
        assert!(engine.campaign_assault.as_ref().unwrap().reserve_spawned);
        assert!(engine.campaign_assault.as_ref().unwrap().hold_last_tile);
        let before = engine.state.players.len();
        assert_eq!(
            engine.activate_campaign_assault(Team::RED, 2, false, true, Some((2.0, 10)), false),
            1
        );
        assert_eq!(
            engine.state.players.len(),
            before,
            "repeated activation must not spawn another reserve"
        );
        assert!(
            !engine.campaign_assault.as_ref().unwrap().hold_last_tile,
            "choosing resistance releases the final tile"
        );
    }

    #[test]
    fn targeted_campaign_assault_keeps_the_attacker_allied_to_the_player() {
        use crate::protocol::{CampaignRelation, Team};

        let mut engine = test_engine_two_players(43);
        let config = engine.state.config.clone();
        let mut human = Player::new_human(3, "Boudica".into(), [0.0, 0.0, 1.0], &config);
        human.tile_count = 1;
        engine.state.register_player(human);
        engine.state.player_mut(1).unwrap().team = Some(Team::BLUE);
        engine.state.player_mut(2).unwrap().team = Some(Team::RED);
        engine.state.player_mut(1).unwrap().alliances.push(3);
        engine.state.player_mut(3).unwrap().alliances.push(1);
        engine.campaign_faction_ids.extend([
            (1, "trinovantes".to_string()),
            (2, "camulodunum".to_string()),
        ]);
        engine
            .campaign_relations
            .insert(1, CampaignRelation::Allied);
        engine.campaign_support_next_tick.insert(1, 100);

        assert_eq!(
            engine.activate_campaign_assault(Team::BLUE, 2, true, false, None, false),
            1
        );
        assert_eq!(engine.campaign_assault_targets.get(&1), Some(&vec![2]));
        assert_eq!(
            engine.campaign_relations.get(&1),
            Some(&CampaignRelation::Allied)
        );
        assert!(engine.state.player(1).unwrap().alliances.contains(&3));
        assert!(engine.state.player(3).unwrap().alliances.contains(&1));
        assert!(engine.campaign_support_next_tick.contains_key(&1));
        engine.kill_player(2);
        assert!(!engine.campaign_assault_targets.contains_key(&1));
    }

    #[test]
    fn campaign_assault_land_wave_ignores_tribe_reserve_and_targets_only_focus() {
        use crate::game_config::BotDifficulty;
        use crate::protocol::{CampaignRelation, Team};

        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().team = Some(Team::RED);
        engine.state.player_mut(2).unwrap().team = Some(Team::BLUE);
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        engine.campaign_relations.insert(1, CampaignRelation::Enemy);
        engine.campaign_assault_targets.insert(1, vec![2]);
        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Tribe,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Tribe,
                BotDifficulty::Vanilla,
            ),
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(&slot, (1, 85), (5.0, 5.0), &[2], true, &mut decisions);

        assert_eq!(attack_targets(&decisions), vec![2]);
        assert!(
            matches!(&decisions[0].intent, GameplayIntent::Attack(attack) if attack.troops == Some(1000.0))
        );
    }

    #[test]
    fn active_campaign_assault_forces_expand_neutrally_without_unscheduled_player_attacks() {
        use crate::engine::CampaignAssaultState;
        use crate::game_config::BotDifficulty;
        use crate::protocol::{CampaignRelation, Team};

        let mut engine = test_engine_two_players(45);
        engine.state.player_mut(1).unwrap().team = Some(Team::RED);
        engine.state.player_mut(2).unwrap().team = Some(Team::BLUE);
        let config = engine.state.config.clone();
        let mut ally = Player::new_human(3, "Ally".into(), [0.2, 0.5, 1.0], &config);
        ally.team = Some(Team::BLUE);
        engine.state.register_player(ally);
        engine.campaign_relations.insert(1, CampaignRelation::Enemy);
        engine.campaign_assault_targets.insert(1, vec![2, 3]);
        engine.campaign_assault = Some(CampaignAssaultState {
            root_target: 2,
            team: Team::RED,
            include_allies: true,
            preserve_relation: false,
            hold_last_tile: false,
            capacity_ratio: 2.0,
            interval_ticks: 100,
            next_tick: 100,
            phase_index: 1,
            attacker_ids: vec![1],
            target_ids: vec![2, 3],
            wave_index: 0,
            cycle_released_troops: std::collections::HashMap::new(),
            target_last_dispatched_wave: std::collections::HashMap::new(),
            focus_targets: std::collections::HashMap::from([(1, 2)]),
            reserve_spawned: false,
        });

        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Tribe,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Tribe,
                BotDifficulty::Vanilla,
            ),
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(
            &slot,
            (1, 85),
            (5.0, 5.0),
            &[2, 3],
            true,
            &mut decisions,
        );

        assert_eq!(attack_targets(&decisions), vec![0]);
    }

    #[test]
    fn campaign_assault_uses_a_sea_route_without_a_port_when_target_has_no_land_border() {
        use crate::game::{GamePhase, GameState};
        use crate::game_config::BotDifficulty;
        use crate::map::MapTile;
        use crate::protocol::{CampaignRelation, Team};
        use crate::water_components::WaterComponents;

        let config = crate::game_config::GameConfig::default();
        let mut state = GameState::new(42, 3, 1, config.clone());
        state.phase = GamePhase::Playing;
        state.map.terrain[0] = MapTile::from_byte(0xC0);
        state.map.terrain[1] = MapTile::from_byte(0x20);
        state.map.terrain[2] = MapTile::from_byte(0xC0);
        let mut attacker = Player::new_bot(1, "Roman fleet".into(), [1.0, 0.0, 0.0], &config);
        attacker.team = Some(Team::RED);
        attacker.troops = 1000.0;
        attacker.max_troops = 1000.0;
        attacker.tile_count = 1;
        attacker.border_insert(0);
        let mut target = Player::new_human(2, "Boudica".into(), [0.2, 0.5, 1.0], &config);
        target.team = Some(Team::BLUE);
        target.tile_count = 1;
        target.border_insert(2);
        state.register_player(attacker);
        state.register_player(target);
        state.map.set_owner_id(0, 0, 1);
        state.map.set_owner_id(2, 0, 2);
        let water = WaterComponents::compute(&state.map, |_| {});
        let mut engine = SowEngine::new(state, water);
        engine.campaign_relations.insert(1, CampaignRelation::Enemy);
        engine.campaign_assault_targets.insert(1, vec![2]);
        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Tribe,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Tribe,
                BotDifficulty::Vanilla,
            ),
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(&slot, (1, 85), (5.0, 5.0), &[], true, &mut decisions);

        assert!(
            matches!(decisions.as_slice(), [decision] if matches!(&decision.intent, GameplayIntent::LaunchFleet { target_tile, troops } if *target_tile == 2 && *troops == Some(1000.0)))
        );
    }

    #[test]
    fn campaign_assault_without_land_or_sea_route_falls_back_to_neutral_expansion() {
        use crate::game::{GamePhase, GameState};
        use crate::game_config::BotDifficulty;
        use crate::map::MapTile;
        use crate::protocol::{CampaignRelation, Team};
        use crate::water_components::WaterComponents;

        let config = crate::game_config::GameConfig::default();
        let mut state = GameState::new(42, 3, 1, config.clone());
        state.phase = GamePhase::Playing;
        state.map.terrain.fill(MapTile::from_byte(0xC0));
        let mut attacker = Player::new_bot(1, "Roman army".into(), [1.0, 0.0, 0.0], &config);
        attacker.team = Some(Team::RED);
        attacker.troops = 1000.0;
        attacker.max_troops = 1000.0;
        attacker.tile_count = 1;
        attacker.border_insert(0);
        let mut target = Player::new_human(2, "Boudica".into(), [0.2, 0.5, 1.0], &config);
        target.team = Some(Team::BLUE);
        target.tile_count = 1;
        target.border_insert(2);
        state.register_player(attacker);
        state.register_player(target);
        state.map.set_owner_id(0, 0, 1);
        state.map.set_owner_id(2, 0, 2);
        let water = WaterComponents::compute(&state.map, |_| {});
        let mut engine = SowEngine::new(state, water);
        engine.campaign_relations.insert(1, CampaignRelation::Enemy);
        engine.campaign_assault_targets.insert(1, vec![2]);
        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Tribe,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Tribe,
                BotDifficulty::Vanilla,
            ),
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(&slot, (1, 85), (5.0, 5.0), &[], true, &mut decisions);

        assert!(!attack_targets(&decisions).contains(&2));
        assert!(decisions.iter().any(|decision| matches!(decision.intent, GameplayIntent::Attack(ref attack) if attack.target_owner == 0)));
    }

    #[test]
    fn same_team_campaign_enemies_ignore_each_other_but_can_attack_boudica() {
        use crate::game_config::BotDifficulty;
        use crate::protocol::{CampaignRelation, Team};

        let mut engine = test_engine_two_players(42);
        engine.state.player_mut(1).unwrap().team = Some(Team::RED);
        engine.state.player_mut(2).unwrap().team = Some(Team::RED);
        let config = crate::game_config::GameConfig::default();
        let mut boudica = Player::new_human(3, "Boudica".into(), [0.2, 0.5, 1.0], &config);
        boudica.troops = 200.0;
        boudica.max_troops = 1_000.0;
        boudica.tile_count = 1;
        boudica.border_insert(2);
        engine.state.register_player(boudica);
        engine.campaign_relations.insert(1, CampaignRelation::Enemy);
        engine.campaign_relations.insert(2, CampaignRelation::Enemy);

        let mut profile = ai_profile_for(
            &crate::game_config::AiTuning::default(),
            AiTier::Tribe,
            BotDifficulty::Terminator,
        );
        profile.refuse_human_chance = 0;
        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Tribe,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile,
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(
            &slot,
            (1, 135),
            (5.0, 5.0),
            &[2, 3],
            false,
            &mut decisions,
        );

        assert_eq!(attack_targets(&decisions), vec![3]);
        assert_eq!(
            engine.campaign_relations.get(&1),
            Some(&CampaignRelation::Enemy)
        );
        assert_eq!(
            engine.campaign_relations.get(&2),
            Some(&CampaignRelation::Enemy)
        );
    }

    #[test]
    fn campaign_relationships_do_not_disable_normal_bot_ai() {
        use crate::protocol::CampaignRelation;

        for relation in [
            CampaignRelation::Allied,
            CampaignRelation::Neutral,
            CampaignRelation::Enemy,
        ] {
            let mut engine = test_engine_two_players(42);
            engine.campaign_relations.insert(1, relation);
            let mut scheduled = false;
            for _ in 0..128 {
                engine.execute_ai_think();
                scheduled |= engine
                    .test_last_ai_intents
                    .iter()
                    .any(|intent| intent.player_id == 1);
                engine.state.tick += 1;
            }
            assert!(
                scheduled,
                "{relation:?} campaign faction receives normal AI decisions"
            );
        }
    }

    #[test]
    fn help_emote_emits_30s_call_with_30s_cooldown_and_isolates_ranked_1v1() {
        use crate::diplomacy::{HELP_CALL_COOLDOWN_TICKS, HELP_CALL_TTL_TICKS};
        use crate::emote::EmoteKind;
        use crate::protocol::StampedIntent;

        let mut engine = test_engine_two_players(17);
        {
            let p1 = engine.state.player_mut(1).unwrap();
            p1.player_type = PlayerType::Human;
            p1.has_spawned = true;
            p1.gold = 200.0;
            p1.troops = 100.0;
            p1.alliances.push(2);
        }
        {
            let p2 = engine.state.player_mut(2).unwrap();
            p2.has_spawned = true;
            p2.alliances.push(1);
            p2.gold = 2_000.0;
            p2.troops = 1_000.0;
        }

        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::ExpressEmote {
                    kind: EmoteKind::Help,
                    pinned: false,
                },
            },
            0,
        );
        assert_eq!(engine.help_calls_proposed.len(), 1);
        assert_eq!(engine.help_calls_proposed[0].caller, 1);
        assert_eq!(engine.help_calls_proposed[0].target, 2);
        assert_eq!(engine.help_calls_proposed[0].created_tick, 0);
        assert_eq!(
            engine.help_call_cooldown_remaining(1),
            HELP_CALL_COOLDOWN_TICKS
        );

        let snap = engine.build_snapshot();
        let caller_snap = snap.players.iter().find(|p| p.id == 1).unwrap();
        let ally_snap = snap.players.iter().find(|p| p.id == 2).unwrap();
        assert_eq!(
            caller_snap.help_cooldown_ticks,
            HELP_CALL_COOLDOWN_TICKS as u32
        );
        assert_eq!(ally_snap.help_calls.len(), 1);
        assert_eq!(ally_snap.help_calls[0].caller, 1);
        assert_eq!(
            ally_snap.help_calls[0].remaining_ticks,
            HELP_CALL_TTL_TICKS as u32
        );

        // Cooldown prevents emitting a second call before 300 ticks elapse.
        engine.state.tick = 100;
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::ExpressEmote {
                    kind: EmoteKind::Help,
                    pinned: false,
                },
            },
            1,
        );
        assert_eq!(engine.help_calls_proposed[0].created_tick, 0);

        // After 301 ticks, the active help call expires and cooldown lifts.
        engine.state.tick = u64::from(HELP_CALL_TTL_TICKS) + 1;
        engine.prune_alliance_diplomacy();
        assert!(engine.help_calls_proposed.is_empty());
        assert_eq!(engine.help_call_cooldown_remaining(1), 0);

        // Ranked 1v1 human duels must neither emit nor apply Help Calls.
        let mut duel = test_engine_two_players(19);
        duel.state.player_mut(1).unwrap().player_type = PlayerType::Human;
        duel.state.player_mut(1).unwrap().has_spawned = true;
        duel.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        duel.state.player_mut(2).unwrap().has_spawned = true;
        duel.state.player_mut(1).unwrap().alliances.push(2);
        duel.state.player_mut(2).unwrap().alliances.push(1);
        duel.state.config.ranked_1v1 = true;
        duel.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::ExpressEmote {
                    kind: EmoteKind::Help,
                    pinned: false,
                },
            },
            0,
        );
        assert!(duel.help_calls_proposed.is_empty());
        assert_eq!(duel.help_call_cooldown_remaining(1), 0);
    }

    #[test]
    fn bot_allies_respond_immediately_and_can_accept_or_deny_help_calls() {
        use crate::emote::EmoteKind;
        use crate::protocol::StampedIntent;

        let mut engine = test_engine_two_players(42);
        {
            let p2 = engine.state.player_mut(2).unwrap();
            p2.player_type = PlayerType::Human;
            p2.has_spawned = true;
            p2.troops = 50.0;
            p2.max_troops = 1_500.0;
            p2.gold = 50.0;
            p2.alliances.push(1);
        }
        engine.state.player_mut(1).unwrap().alliances.push(2);

        // Nation ally accepts immediately when well-supplied, or denies when pressed/unwilling.
        let mut saw_accept = false;
        let mut saw_decline = false;
        for seed in 1u64..80 {
            let mut e = test_engine_two_players(seed);
            e.state.player_mut(2).unwrap().player_type = PlayerType::Human;
            e.state.player_mut(2).unwrap().troops = 100.0;
            e.state.player_mut(2).unwrap().max_troops = 1_500.0;
            e.state.player_mut(2).unwrap().gold = 50.0;
            e.state.player_mut(1).unwrap().alliances.push(2);
            e.state.player_mut(2).unwrap().alliances.push(1);
            e.state.player_mut(1).unwrap().iq_points = 50.0;
            e.state.player_mut(1).unwrap().gold = 20_000.0;
            e.state.player_mut(1).unwrap().troops = 1_200.0;
            e.help_calls_proposed.push(crate::engine::HelpCallProposed {
                caller: 2,
                target: 1,
                created_tick: 0,
                call_id: 1,
                ghost_decided: false,
            });
            let mut decisions = Vec::new();
            e.nation_run_diplomacy_for_slot(
                (1, 135),
                (5.0, 5.0),
                &[],
                false,
                false,
                &mut decisions,
            );
            assert_eq!(
                decisions.len(),
                1,
                "Nation bot must answer immediately without human think delay"
            );
            match decisions[0].intent {
                GameplayIntent::AcceptHelpCall { target_player: 2 } => saw_accept = true,
                GameplayIntent::IgnoreHelpCall { target_player: 2 } => saw_decline = true,
                ref other => panic!("unexpected intent for help call: {other:?}"),
            }
            if saw_accept && saw_decline {
                break;
            }
        }
        assert!(
            saw_accept,
            "expected at least one seed where bot accepts help call"
        );
        assert!(
            saw_decline,
            "expected at least one seed where bot declines help call"
        );

        // Accepting transfers aid and clears the ally's entry.
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 2,
                intent: GameplayIntent::ExpressEmote {
                    kind: EmoteKind::Help,
                    pinned: false,
                },
            },
            0,
        );
        let troops_before = engine.state.player(2).unwrap().troops;
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::AcceptHelpCall { target_player: 2 },
            },
            1,
        );
        assert!(engine.state.player(2).unwrap().troops > troops_before);
        assert!(engine.help_calls_proposed.is_empty());
    }

    #[test]
    fn ghost_ally_delays_like_human_and_supports_help_ignore_and_decline() {
        use crate::diplomacy::GHOST_HELP_DELAY_MIN_TICKS;

        let setup_ghost = |seed: u64, tick: u64| {
            let mut e = test_engine_two_players(seed);
            let p1 = e.state.player_mut(1).unwrap();
            p1.player_type = PlayerType::Human;
            p1.is_ai_controlled = true;
            p1.has_spawned = true;
            p1.iq_points = 50.0;
            p1.troops = 1_200.0;
            p1.gold = 25_000.0;
            p1.alliances.push(2);
            let p2 = e.state.player_mut(2).unwrap();
            p2.player_type = PlayerType::Human;
            p2.has_spawned = true;
            p2.troops = 120.0;
            p2.max_troops = 1_500.0;
            p2.gold = 40.0;
            p2.alliances.push(1);
            e.state.tick = tick;
            e
        };

        // Before the minimum 20-tick human delay, Ghost must wait quietly on both Help Calls and Resource Requests.
        let mut waiting = setup_ghost(10, u64::from(GHOST_HELP_DELAY_MIN_TICKS - 1));
        waiting
            .help_calls_proposed
            .push(crate::engine::HelpCallProposed {
                caller: 2,
                target: 1,
                created_tick: 0,
                call_id: 7,
                ghost_decided: false,
            });
        waiting
            .resource_requests_proposed
            .push(crate::engine::ResourceRequestProposed {
                proposer: 2,
                target: 1,
                gold: 100.0,
                troops: 50.0,
                pay_gold: 0.0,
                pay_troops: 0.0,
                created_tick: 0,
            });
        let mut early_decisions = Vec::new();
        waiting.nation_run_diplomacy_for_slot(
            (1, 160),
            (5.0, 5.0),
            &[],
            false,
            false,
            &mut early_decisions,
        );
        assert!(
            early_decisions.is_empty(),
            "Ghost must not answer before human think delay: {early_decisions:?}"
        );

        // After the full delay window (60 ticks), Ghost covers Help, silent Ignore, and Decline across seeds.
        let (mut saw_help, mut saw_ignore, mut saw_decline) = (false, false, false);
        for seed in 1u64..150 {
            let mut e = setup_ghost(seed, 65);
            e.help_calls_proposed.push(crate::engine::HelpCallProposed {
                caller: 2,
                target: 1,
                created_tick: 0,
                call_id: 7,
                ghost_decided: false,
            });
            let mut decisions = Vec::new();
            e.nation_run_diplomacy_for_slot(
                (1, 160),
                (5.0, 5.0),
                &[],
                false,
                false,
                &mut decisions,
            );
            if decisions.iter().any(|d| {
                matches!(
                    d.intent,
                    GameplayIntent::AcceptHelpCall { target_player: 2 }
                )
            }) {
                saw_help = true;
            } else if decisions.iter().any(|d| {
                matches!(
                    d.intent,
                    GameplayIntent::IgnoreHelpCall { target_player: 2 }
                )
            }) {
                saw_decline = true;
            } else if e.help_calls_proposed[0].ghost_decided {
                saw_ignore = true;
            }
            if saw_help && saw_ignore && saw_decline {
                break;
            }
        }
        assert!(saw_help, "Ghost should help across some seeds");
        assert!(saw_ignore, "Ghost should silently ignore across some seeds");
        assert!(saw_decline, "Ghost should occasionally decline explicitly");

        // Ghost also applies silent Ignore to ResourceRequests after the delay window.
        let mut saw_req_ignore = false;
        for seed in 1u64..150 {
            let mut e = setup_ghost(seed, 65);
            e.resource_requests_proposed
                .push(crate::engine::ResourceRequestProposed {
                    proposer: 2,
                    target: 1,
                    gold: 100.0,
                    troops: 50.0,
                    pay_gold: 0.0,
                    pay_troops: 0.0,
                    created_tick: 0,
                });
            let mut decisions = Vec::new();
            e.nation_run_diplomacy_for_slot(
                (1, 160),
                (5.0, 5.0),
                &[],
                false,
                false,
                &mut decisions,
            );
            if decisions.is_empty() && !e.ghost_resource_request_ignored.is_empty() {
                saw_req_ignore = true;
                break;
            }
        }
        assert!(
            saw_req_ignore,
            "Ghost should silently ignore some resource requests after delay"
        );
    }

    fn tvt_aid_test_engine(ghost_count: u16) -> SowEngine {
        use crate::protocol::Team;

        let config = crate::game_config::GameConfig::default();
        let mut game = GameState::new(77, 16, 16, config.clone());
        game.phase = GamePhase::Playing;
        game.config.game_mode = "TvT".to_string();

        let mut lookup: Vec<Option<usize>> = vec![None];
        let mut add_player = |mut p: Player, x: u32, y: u32, team: Option<Team>| {
            p.alive = true;
            p.has_spawned = true;
            p.gold = 500.0; // low gold so only extreme troop emergency should trigger aid
            p.troops = 600.0;
            p.max_troops = 1_000.0;
            p.team = team;
            p.tile_count = 1;
            let idx = y * 16 + x;
            p.border_insert(idx);
            let slot = game.players.len();
            while lookup.len() <= p.id as usize {
                lookup.push(None);
            }
            lookup[p.id as usize] = Some(slot);
            game.players.push(p);
        };

        // Player 1: live human ally on Red team
        let mut human = Player::new_human(1, "Human1".into(), [0.2, 0.5, 1.0], &config);
        human.gold = 100_000.0;
        human.troops = 5_000.0;
        human.max_troops = 10_000.0;
        add_player(human, 2, 2, Some(Team::RED));

        // Players 2..=1+ghost_count: Ghost allies on Red team
        for i in 0..ghost_count {
            let id = 2 + i;
            let mut ghost = Player::new_human(id, format!("Ghost{id}"), [0.8, 0.2, 0.2], &config);
            ghost.is_ai_controlled = true;
            ghost.alliances.push(1);
            add_player(ghost, 3 + u32::from(i), 2, Some(Team::RED));
        }

        // Hostile enemy on Blue team adjacent to Ghosts
        let enemy_id = 2 + ghost_count;
        let enemy = Player::new_bot(enemy_id, "Enemy".into(), [0.1, 0.4, 0.9], &config);
        add_player(enemy, 3, 3, Some(Team::BLUE));

        game.player_lookup = lookup;
        if let Some(human) = game.players.get_mut(0) {
            for i in 0..ghost_count {
                human.alliances.push(2 + i);
            }
        }
        for idx in 0..(16 * 16) {
            game.map.terrain[idx] = crate::map::MapTile::from_byte(0b1000_0000);
        }
        game.map.set_owner_id(2, 2, 1);
        for i in 0..ghost_count {
            game.map.set_owner_id(3 + u32::from(i), 2, 2 + i);
        }
        game.map.set_owner_id(3, 3, enemy_id);

        let mut engine = SowEngine::new(game, WaterComponents::default());
        engine.playing_ticks = 600;
        engine
    }

    #[test]
    fn peacetime_low_gold_ghosts_do_not_spam_help_or_resource_requests() {
        let mut engine = tvt_aid_test_engine(1);
        assert!(engine.resources_can_move(2, 1));
        let enemy_id = 3u16;

        // Low gold (500) + healthy 60% troops (even under attack) must NOT ask for help or resources.
        for tick in 500..=1500 {
            engine.state.tick = tick;
            let mut decisions = Vec::new();
            engine.nation_run_diplomacy_for_slot(
                (2, 135),
                (50.0, 50.0),
                &[enemy_id],
                false,
                tick % 2 == 0,
                &mut decisions,
            );
            assert!(
                engine.help_calls_proposed.is_empty(),
                "healthy-troop ghost should never spam help call at tick {tick}"
            );
            assert!(
                !decisions
                    .iter()
                    .any(|d| matches!(d.intent, GameplayIntent::RequestResources { .. })),
                "healthy-troop ghost should never spam resource request at tick {tick}"
            );
        }
    }

    #[test]
    fn ai_help_and_resource_requests_share_unified_30s_cooldown_across_rolls() {
        let mut engine = tvt_aid_test_engine(1);
        let enemy_id = 3u16;
        // Put Ghost 2 into extreme emergency (10% troops under attack).
        engine.state.player_mut(2).unwrap().troops = 100.0;

        // Find a tick where the 30% roll declines ("ni pedo").
        let silent_tick = (600u32..1000)
            .find(|&t| !crate::diplomacy::roll_ai_emergency_help_ask(engine.state.seed, 2, t))
            .expect("must find a silent roll tick");
        engine.state.tick = u64::from(silent_tick);
        let mut decisions = Vec::new();
        engine.nation_run_diplomacy_for_slot(
            (2, 135),
            (50.0, 50.0),
            &[enemy_id],
            false,
            true,
            &mut decisions,
        );
        assert!(engine.help_calls_proposed.is_empty());
        assert!(decisions.is_empty());
        assert!(
            !engine.can_ai_ask_for_help(2),
            "silent emergency roll must still consume the 30s AI ask cooldown"
        );

        // Neither HelpCall nor plain RequestResources can fire during the 30s cooldown.
        engine.state.tick = u64::from(silent_tick) + 150;
        engine.trigger_help_call(2);
        engine.apply_intents(&[crate::protocol::StampedIntent {
            player_id: 2,
            intent: GameplayIntent::RequestResources {
                target_player: 1,
                gold: 100.0,
                troops: 0.0,
            },
        }]);
        assert!(engine.help_calls_proposed.is_empty());
        assert!(engine.resource_requests_proposed.is_empty());

        // After 300 ticks, pick a tick where the 30% roll succeeds.
        let ask_tick = (silent_tick + crate::diplomacy::HELP_CALL_COOLDOWN_TICKS..)
            .find(|&t| crate::diplomacy::roll_ai_emergency_help_ask(engine.state.seed, 2, t))
            .expect("must find a positive roll tick");
        engine.state.tick = u64::from(ask_tick);
        decisions.clear();
        engine.nation_run_diplomacy_for_slot(
            (2, 135),
            (50.0, 50.0),
            &[enemy_id],
            false,
            true,
            &mut decisions,
        );
        assert_eq!(engine.help_calls_proposed.len(), 1);
        assert!(
            !decisions
                .iter()
                .any(|d| matches!(d.intent, GameplayIntent::RequestResources { .. })),
            "must use a single aid channel per crisis, not both HelpCall and RequestResources"
        );
        assert!(!engine.can_ai_ask_for_help(2));
    }

    #[test]
    fn tvt_limits_pending_ai_requests_per_live_human_to_three() {
        let mut engine = tvt_aid_test_engine(5);
        engine.state.tick = 600;

        // Ghost 2 sends a Help Call at tick 600; intake pacing blocks a concurrent ask on the same tick.
        engine.trigger_help_call(2);
        engine.apply_intents(&[crate::protocol::StampedIntent {
            player_id: 5,
            intent: GameplayIntent::RequestResources {
                target_player: 1,
                gold: 50.0,
                troops: 0.0,
            },
        }]);
        assert_eq!(engine.ai_pending_requests_to_human(1), 1);

        // Across spaced ticks, Ghost 3 and Ghost 4 bring pending asks up to the cap of 3.
        engine.state.tick += u64::from(crate::diplomacy::AI_HUMAN_INTAKE_COOLDOWN_MAX_TICKS) + 1;
        engine.trigger_help_call(3);
        assert_eq!(engine.ai_pending_requests_to_human(1), 2);

        engine.state.tick += u64::from(crate::diplomacy::AI_HUMAN_INTAKE_COOLDOWN_MAX_TICKS) + 1;
        engine.apply_intents(&[crate::protocol::StampedIntent {
            player_id: 4,
            intent: GameplayIntent::RequestResources {
                target_player: 1,
                gold: 50.0,
                troops: 0.0,
            },
        }]);
        assert_eq!(engine.ai_pending_requests_to_human(1), 3);
        assert!(!engine.ai_human_recipient_has_capacity(1));

        // Even once the intake pacing cooldown lapses, Ghost 5 & Ghost 6 remain blocked at 3 pending.
        engine.state.tick += u64::from(crate::diplomacy::AI_HUMAN_INTAKE_COOLDOWN_MAX_TICKS) + 1;
        assert!(!engine.ai_human_recipient_has_capacity(1));
        assert!(!engine.ai_human_recipient_ready(1));
        engine.trigger_help_call(5);
        engine.apply_intents(&[crate::protocol::StampedIntent {
            player_id: 6,
            intent: GameplayIntent::RequestResources {
                target_player: 1,
                gold: 50.0,
                troops: 0.0,
            },
        }]);
        assert_eq!(engine.ai_pending_requests_to_human(1), 3);
        assert_eq!(
            engine
                .help_calls_proposed
                .iter()
                .filter(|h| h.target == 1)
                .count(),
            2
        );
        assert_eq!(engine.resource_requests_proposed.len(), 1);
    }

    #[test]
    fn ai_emergency_asks_pace_arrivals_and_pause_after_human_response() {
        let mut engine = tvt_aid_test_engine(5);
        let enemy_id = 7u16;
        for id in 2..=6 {
            engine.state.player_mut(id).unwrap().troops = 100.0;
        }

        // Advance ticks until a first AI emergency ask arrives targeting Human 1.
        let mut first_ask_tick = None;
        for tick in 600u64..1200 {
            engine.state.tick = tick;
            let mut decisions = Vec::new();
            for id in 2..=6 {
                engine.nation_run_diplomacy_for_slot(
                    (id, 135),
                    (50.0, 50.0),
                    &[enemy_id],
                    false,
                    true,
                    &mut decisions,
                );
            }
            let intents: Vec<_> = decisions
                .into_iter()
                .map(|d| crate::protocol::StampedIntent {
                    player_id: d.bot_id,
                    intent: d.intent,
                })
                .collect();
            if !intents.is_empty() {
                engine.apply_intents(&intents);
            }
            if engine.ai_pending_requests_to_human(1) > 0 {
                first_ask_tick = Some(tick);
                break;
            }
        }
        let t0 = first_ask_tick.expect("an emergency ghost should eventually ask");
        assert_eq!(
            engine.ai_pending_requests_to_human(1),
            1,
            "intake pacing must prevent multiple emergency bots from bursting on the same tick"
        );

        // Inside the minimum intake pacing window, remaining ghosts must not stack a 2nd request.
        for tick in (t0 + 1)..(t0 + u64::from(crate::diplomacy::AI_HUMAN_INTAKE_COOLDOWN_MIN_TICKS))
        {
            engine.state.tick = tick;
            let mut decisions = Vec::new();
            for id in 2..=6 {
                engine.nation_run_diplomacy_for_slot(
                    (id, 135),
                    (50.0, 50.0),
                    &[enemy_id],
                    false,
                    true,
                    &mut decisions,
                );
            }
            let intents: Vec<_> = decisions
                .into_iter()
                .map(|d| crate::protocol::StampedIntent {
                    player_id: d.bot_id,
                    intent: d.intent,
                })
                .collect();
            if !intents.is_empty() {
                engine.apply_intents(&intents);
            }
        }
        assert_eq!(
            engine.ai_pending_requests_to_human(1),
            1,
            "second ask must wait past the human intake cooldown"
        );

        // Identify the asking ghost and have Human 1 accept it later.
        let resolve_tick = t0 + 100;
        engine.state.tick = resolve_tick;
        let caller_id = engine
            .help_calls_proposed
            .iter()
            .find(|h| h.target == 1)
            .map(|h| h.caller)
            .or_else(|| {
                engine
                    .resource_requests_proposed
                    .iter()
                    .find(|r| r.target == 1)
                    .map(|r| r.proposer)
            })
            .expect("pending ask must exist");
        let accept_intent = if engine
            .help_calls_proposed
            .iter()
            .any(|h| h.caller == caller_id && h.target == 1)
        {
            GameplayIntent::AcceptHelpCall {
                target_player: caller_id,
            }
        } else {
            GameplayIntent::AcceptResourceRequest {
                target_player: caller_id,
            }
        };
        engine.apply_intents(&[crate::protocol::StampedIntent {
            player_id: 1,
            intent: accept_intent,
        }]);
        assert_eq!(engine.ai_pending_requests_to_human(1), 0);

        // During the post-response breathing window, NO waiting ghost may immediately refill the inbox.
        for tick in (resolve_tick + 1)
            ..(resolve_tick + u64::from(crate::diplomacy::AI_HUMAN_RESPONSE_COOLDOWN_MIN_TICKS))
        {
            engine.state.tick = tick;
            let mut decisions = Vec::new();
            for id in 2..=6 {
                engine.nation_run_diplomacy_for_slot(
                    (id, 135),
                    (50.0, 50.0),
                    &[enemy_id],
                    false,
                    true,
                    &mut decisions,
                );
            }
            let intents: Vec<_> = decisions
                .into_iter()
                .map(|d| crate::protocol::StampedIntent {
                    player_id: d.bot_id,
                    intent: d.intent,
                })
                .collect();
            if !intents.is_empty() {
                engine.apply_intents(&intents);
            }
        }
        assert_eq!(
            engine.ai_pending_requests_to_human(1),
            0,
            "human must receive a quiet pause after resolving aid asks instead of instant refills"
        );

        // Resolved caller also respects the 50s post-aid grace cooldown from resolution time.
        engine.state.tick =
            resolve_tick + u64::from(crate::diplomacy::AI_POST_AID_COOLDOWN_TICKS) - 1;
        assert!(!engine.can_ai_ask_for_help(caller_id));
        engine.state.tick = resolve_tick + u64::from(crate::diplomacy::AI_POST_AID_COOLDOWN_TICKS);
        assert!(engine.can_ai_ask_for_help(caller_id));
    }

    #[test]
    fn ai_skips_human_for_emergency_aid_when_human_low_on_troops_or_under_attack() {
        let mut engine = tvt_aid_test_engine(1);
        engine.state.tick = 600;
        assert!(engine.ai_human_recipient_ready(1));

        // Below 25% troops (max_troops = 1_000 in tvt_aid_test_engine), the human is skipped.
        engine.state.player_mut(1).unwrap().troops = 200.0;
        assert!(!engine.ai_human_recipient_ready(1));
        engine.trigger_help_call(2);
        assert!(engine.help_calls_proposed.is_empty());

        // Restore healthy troops, then put human under non-allied attack -> also skipped.
        engine.state.player_mut(1).unwrap().troops = 600.0;
        assert!(engine.ai_human_recipient_ready(1));
        engine.attacks.push(crate::execution::AttackExecution {
            landed: false,
            id: 99,
            owner_id: 3,
            target_owner: 1,
            created_tick: 600,
            troops: 200.0,
            to_conquer: Default::default(),
            insert_seq_counter: 0,
            rng: wyrand::WyRand::new(99),
            retreating: false,
            focus: None,
        });
        assert!(!engine.ai_human_recipient_ready(1));
    }

    #[test]
    fn human_sending_resources_gives_ai_grace_period() {
        let mut engine = tvt_aid_test_engine(1);
        engine.state.tick = 600;
        assert!(engine.can_ai_ask_for_help(2));

        engine.apply_intents(&[crate::protocol::StampedIntent {
            player_id: 1,
            intent: GameplayIntent::SendResources {
                target_player: 2,
                gold: 1_000.0,
                troops: 200.0,
            },
        }]);
        engine.state.tick = 600 + 350;
        assert!(!engine.can_ai_ask_for_help(2));

        engine.state.tick = 600 + u64::from(crate::diplomacy::AI_POST_AID_COOLDOWN_TICKS);
        assert!(engine.can_ai_ask_for_help(2));
    }

    #[test]
    fn large_continent_ghost_skips_domestic_lake_and_launches_from_nearest_strait_shore() {
        use crate::map::MapTile;

        let (w, h) = (200u32, 48u32);
        let config = crate::game_config::GameConfig::default();
        let mut game = GameState::new(77, w, h, config.clone());
        game.phase = GamePhase::Playing;
        game.map.terrain.fill(MapTile::from_byte(0x20));

        let mut p1 = Player::new_human(1, "Ghost1".into(), [1.0, 0.2, 0.2], &config);
        p1.is_ai_controlled = true;
        p1.iq = 175;
        p1.troops = 5_000.0;
        p1.max_troops = 10_000.0;
        let mut p2 = Player::new_human(2, "Ghost2".into(), [0.2, 0.4, 1.0], &config);
        p2.is_ai_controlled = true;
        p2.iq = 175;
        p2.troops = 2_000.0;
        p2.max_troops = 10_000.0;
        game.register_player(p1);
        game.register_player(p2);

        // Large continent for p1 (x in 4..180, y in 4..20), creating >300 ocean shoreline tiles.
        for y in 4..=20 {
            for x in 4..180 {
                // Carve an enclosed domestic lake inside p1's mainland.
                if (60..=66).contains(&x) && (10..=14).contains(&y) {
                    continue;
                }
                game.map.terrain[(y * w + x) as usize] = MapTile::from_byte(0x80);
                game.set_tile_owner(x, y, 1);
            }
        }
        // Enemy landmass right across a 4-tile southern strait (y in 25..34, x in 90..108).
        for y in 25..=34 {
            for x in 90..=108 {
                game.map.terrain[(y * w + x) as usize] = MapTile::from_byte(0x80);
                game.set_tile_owner(x, y, 2);
            }
        }
        game.map.compute_shorelines();
        let water = WaterComponents::compute(&game.map, |_| {});
        let ocean_comp = water.component_of(20 * w + 95);
        let lake_comp = water.component_of(9 * w + 62);
        assert_ne!(ocean_comp, 0);
        assert_ne!(lake_comp, 0);
        assert_ne!(ocean_comp, lake_comp);

        let mut engine = SowEngine::new(game, water);
        engine.state.tick = 1_500;
        engine
            .bot_naval_slots_used
            .resize(engine.state.player_lookup.len(), 0);
        engine.bot_naval_cursors = vec![
            Default::default(),
            crate::engine::BotNavalCursor {
                source_cursor: 0,
                next_component: 0,
                // Put the domestic lake first AND the ocean source tile far west at (5, 20).
                components: vec![
                    crate::engine::BotNavalComponentCursor {
                        water_component: lake_comp,
                        source_tile: 9 * w + 62,
                        shoreline_cursor: 0,
                    },
                    crate::engine::BotNavalComponentCursor {
                        water_component: ocean_comp,
                        source_tile: 20 * w + 5,
                        shoreline_cursor: 0,
                    },
                ],
            },
            Default::default(),
        ];

        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Ghost,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(&config.ai, AiTier::Ghost, BotDifficulty::Terminator),
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(&slot, (1, 175), (5.0, 5.0), &[], false, &mut decisions);

        let launch_target = decisions.iter().find_map(|d| match d.intent {
            GameplayIntent::LaunchFleet { target_tile, .. } => Some(target_tile),
            _ => None,
        });
        let target_tile = launch_target.expect("must skip domestic lake and launch across strait");
        assert_eq!(
            engine.state.map.owner_id(target_tile % w, target_tile / w),
            2
        );
        assert!(
            engine.bot_naval_cursors[1]
                .components
                .iter()
                .all(|c| c.water_component != lake_comp),
            "domestic lake component must be pruned"
        );
        let route = engine
            .bot_route_cache
            .iter()
            .find(|(pid, tile, _)| *pid == 1 && *tile == target_tile)
            .map(|(_, _, r)| r)
            .expect("cached route");
        assert!(
            route.src_tile % w >= 80,
            "route must depart from closer strait coast instead of x=5 (got src_x={})",
            route.src_tile % w
        );
        assert!(engine.bot_work.shoreline_candidates_examined <= 256);
    }

    #[test]
    fn late_game_ffa_capped_stalemate_breaks_out_by_sea() {
        use crate::map::MapTile;

        for enemy_troops in [48_000.0, 55_000.0] {
            let (w, h) = (32u32, 16u32);
            let config = crate::game_config::GameConfig::default();
            let mut game = GameState::new(91, w, h, config.clone());
            game.phase = GamePhase::Playing;
            game.map.terrain.fill(MapTile::from_byte(0x20));

            let mut p1 = Player::new_human(1, "Ghost1".into(), [1.0; 3], &config);
            p1.is_ai_controlled = true;
            p1.iq = 175;
            p1.troops = 48_000.0;
            p1.max_troops = 50_000.0;
            let mut p2 = Player::new_human(2, "Ghost2".into(), [0.5; 3], &config);
            p2.is_ai_controlled = true;
            p2.iq = 175;
            p2.troops = enemy_troops;
            p2.max_troops = 60_000.0;
            game.register_player(p1);
            game.register_player(p2);

            for y in 2..=6 {
                for x in 2..=6 {
                    game.map.terrain[(y * w + x) as usize] = MapTile::from_byte(0x80);
                    game.set_tile_owner(x, y, 1);
                }
            }
            for y in 2..=6 {
                for x in 14..=18 {
                    game.map.terrain[(y * w + x) as usize] = MapTile::from_byte(0x80);
                    game.set_tile_owner(x, y, 2);
                }
            }
            game.map.compute_shorelines();
            let water = WaterComponents::compute(&game.map, |_| {});
            let mut engine = SowEngine::new(game, water);
            engine.state.tick = 2_000;
            engine
                .bot_naval_slots_used
                .resize(engine.state.player_lookup.len(), 0);
            engine
                .bot_naval_cursors
                .resize(engine.state.player_lookup.len(), Default::default());

            let slot = AiSlot {
                bot_id: 1,
                tier: AiTier::Ghost,
                do_attack: true,
                do_structures: false,
                is_under_attack: false,
                ghost_retaliation: None,
                profile: ai_profile_for(&config.ai, AiTier::Ghost, BotDifficulty::Terminator),
            };
            let mut decisions = Vec::new();
            engine.nation_run_combat_for_slot(
                &slot,
                (1, 175),
                (5.0, 5.0),
                &[],
                false,
                &mut decisions,
            );
            let wave = decisions.iter().find_map(|d| match d.intent {
                GameplayIntent::LaunchFleet {
                    troops: Some(send), ..
                } => Some(send),
                _ => None,
            });
            let send = wave.expect("capped FFA ghost must break out by sea");
            assert!(
                send > 48_000.0 * 0.20,
                "expected breakout wave > 20% for enemy_troops={enemy_troops}, got {send}"
            );
        }
    }

    #[test]
    fn pro_fleet_reserves_transport_slots_when_buying_warships() {
        use crate::building::Building;
        use crate::game::CityArsenalKind;
        use crate::map::MapTile;

        let (w, h) = (16u32, 16u32);
        let config = crate::game_config::GameConfig::default();
        let mut game = GameState::new(33, w, h, config.clone());
        game.phase = GamePhase::Playing;
        game.map.terrain.fill(MapTile::from_byte(0x20));
        for y in 4..10 {
            for x in 4..10 {
                game.map.terrain[(y * w + x) as usize] = MapTile::from_byte(0x80);
                game.set_tile_owner(x, y, 1);
            }
        }
        let mut ghost = Player::new_human(1, "Ghost".into(), [1.0; 3], &config);
        ghost.is_ai_controlled = true;
        ghost.iq = 175;
        ghost.gold = 200_000.0;
        game.register_player(ghost);
        game.map.compute_shorelines();
        let water = WaterComponents::compute(&game.map, |_| {});
        let mut engine = SowEngine::new(game, water);
        engine.add_building(Building {
            id: 1,
            owner_id: 1,
            tile_idx: 4 * w + 4,
            kind: BuildingKind::Port,
            level: 1,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
        engine.refresh_building_aggregates();

        // Lv1 Port -> capacity = 3 + 1 = 4, reserve = (4/3).clamp(2, 6).min(3) = 2 -> max 2 Warships.
        for _ in 0..5 {
            let agg = engine.building_aggregates[1];
            let cap =
                crate::building::cost::player_fleet_capacity_from_port_slots(agg.port_fleet_slots);
            assert_eq!(cap, 4);
            let queued: u32 = engine
                .building_productions
                .get(&1)
                .map_or(0, |s| s.warship_queue_len() as u32);
            let owned = engine
                .fleets
                .iter()
                .filter(|f| f.owner_id == 1 && f.unit_type == crate::game::UnitType::Warship)
                .count() as u32;
            let shared = crate::intent::nation::AiTickShared {
                buildings_by_owner: vec![vec![], vec![0]],
                ..Default::default()
            };
            let mut decisions = Vec::new();
            engine.pro_fleet_decisions(1, owned, queued, owned, &shared, &mut decisions);
            for d in decisions {
                match d.intent {
                    GameplayIntent::BuildingProduction {
                        building_id,
                        kind: CityArsenalKind::Warship,
                    } => engine.apply_building_production_intent(
                        1,
                        building_id,
                        CityArsenalKind::Warship,
                    ),
                    GameplayIntent::BuildingProductionMax {
                        building_id,
                        kind: CityArsenalKind::Warship,
                    } => engine.apply_building_production_max_intent(
                        1,
                        building_id,
                        CityArsenalKind::Warship,
                    ),
                    _ => {}
                }
            }
        }

        let total_warships = engine
            .building_productions
            .get(&1)
            .map_or(0, |s| s.warship_queue_len());
        assert_eq!(
            total_warships, 2,
            "must reserve 2 transport slots out of cap=4"
        );
    }

    #[test]
    fn distant_overseas_player_launches_beachhead_and_followup_reinforces() {
        use crate::map::MapTile;

        let (w, h) = (320u32, 16u32);
        let config = crate::game_config::GameConfig::default();
        let mut game = GameState::new(77, w, h, config.clone());
        game.phase = GamePhase::Playing;
        game.map.terrain.fill(MapTile::from_byte(0x20));

        let mut nation = Player::new_nation(1, "Nation1".into(), [1.0; 3], &config);
        nation.iq = 150;
        nation.troops = 30_000.0;
        nation.max_troops = 50_000.0;
        let mut target = Player::new_nation(2, "Nation2".into(), [0.5; 3], &config);
        target.iq = 120;
        target.troops = 5_000.0;
        target.max_troops = 50_000.0;
        game.register_player(nation);
        game.register_player(target);

        for y in 4..=10 {
            for x in 2..=10 {
                game.map.terrain[(y * w + x) as usize] = MapTile::from_byte(0x80);
                game.set_tile_owner(x, y, 1);
            }
            for x in 295..=305 {
                game.map.terrain[(y * w + x) as usize] = MapTile::from_byte(0x80);
                game.set_tile_owner(x, y, 2);
            }
        }
        game.map.compute_shorelines();
        let water = WaterComponents::compute(&game.map, |_| {});
        let mut engine = SowEngine::new(game, water);
        engine.state.tick = 1_500;
        engine
            .bot_naval_slots_used
            .resize(engine.state.player_lookup.len(), 0);
        engine
            .bot_naval_cursors
            .resize(engine.state.player_lookup.len(), Default::default());

        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Nation,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(&config.ai, AiTier::Nation, BotDifficulty::Vanilla),
        };
        let mut decisions = Vec::new();
        engine.nation_run_combat_for_slot(&slot, (1, 150), (5.0, 5.0), &[], false, &mut decisions);
        let (target_tile, wave) = decisions
            .iter()
            .find_map(|d| match d.intent {
                GameplayIntent::LaunchFleet {
                    target_tile,
                    troops: Some(send),
                } => Some((target_tile, send)),
                _ => None,
            })
            .expect("Nation must find and attack overseas opponent beyond local 220-tile window");
        assert!(target_tile % w >= 295, "must land on distant enemy coast");
        assert!(
            wave <= 30_000.0 * 0.06,
            "mid-game overseas beachhead should send ~5%, got {wave}"
        );

        // Next tick after landing plants territory touching the target: reinforce immediately.
        engine.state.set_tile_owner(295, 6, 1);
        engine.state.player_mut(1).unwrap().border_insert(6 * w + 295);
        engine.attacks.push(crate::execution::AttackExecution {
            landed: true,
            id: 55,
            owner_id: 1,
            target_owner: 2,
            created_tick: 1_500,
            troops: 1_000.0,
            to_conquer: Default::default(),
            insert_seq_counter: 0,
            rng: wyrand::WyRand::new(55),
            retreating: false,
            focus: None,
        });
        engine.state.tick = 1_501;
        let mut followup = Vec::new();
        engine.nation_run_combat_for_slot(&slot, (1, 150), (5.0, 5.0), &[2], false, &mut followup);
        let land_send = followup
            .iter()
            .find_map(|d| match d.intent {
                GameplayIntent::Attack(ref a) if a.target_owner == 2 => a.troops,
                _ => None,
            })
            .expect("landed beachhead must trigger immediate next-tick follow-up wave");
        assert!(
            land_send > 15_000.0,
            "follow-up wave should push spare reserves, got {land_send}"
        );
    }

    #[test]
    fn warship_guarded_crossing_reroutes_and_rallies_warships_when_all_blocked() {
        use crate::map::MapTile;
        use crate::warp_fleet::{WarpFleet, WarshipState};

        let make_warship = |id: u64, owner_id: u16, tile: u32| {
            let mut fleet = WarpFleet::new(
                id,
                owner_id,
                0,
                crate::game::UnitType::Warship,
                1_000.0,
                (tile, tile),
                Vec::new(),
            );
            fleet.warship = Some(WarshipState::new(tile));
            fleet
        };

        let (w, h) = (120u32, 240u32);
        let config = crate::game_config::GameConfig::default();
        let mut game = GameState::new(88, w, h, config.clone());
        game.phase = GamePhase::Playing;
        game.map.terrain.fill(MapTile::from_byte(0x20));

        let mut nation = Player::new_nation(1, "Nation1".into(), [1.0; 3], &config);
        nation.iq = 150;
        nation.troops = 30_000.0;
        nation.max_troops = 50_000.0;
        let mut enemy = Player::new_nation(2, "Enemy".into(), [0.5; 3], &config);
        enemy.iq = 120;
        enemy.troops = 4_000.0;
        enemy.max_troops = 40_000.0;
        game.register_player(nation);
        game.register_player(enemy);

        for y in 116..=124 {
            for x in 2..=8 {
                game.map.terrain[(y * w + x) as usize] = MapTile::from_byte(0x80);
                game.set_tile_owner(x, y, 1);
            }
        }
        // Enemy spans y=5..=235 so northern/southern capes lie > WARSHIP_TARGET_RANGE (64) from
        // the center patrol at (88, 120) along the crossing line too.
        for y in 5..=235 {
            for x in 90..=92 {
                game.map.terrain[(y * w + x) as usize] = MapTile::from_byte(0x80);
                game.set_tile_owner(x, y, 2);
            }
        }
        // Put eastern tip at the northern cape so ext_max_x stays inside the northern guard zone.
        for x in 93..=96 {
            game.map.terrain[(5 * w + x) as usize] = MapTile::from_byte(0x80);
            game.set_tile_owner(x, 5, 2);
        }
        game.map.compute_shorelines();
        let water = WaterComponents::compute(&game.map, |_| {});
        let mut engine = SowEngine::new(game, water);
        engine.state.tick = 1_500;
        engine
            .bot_naval_slots_used
            .resize(engine.state.player_lookup.len(), 0);
        engine
            .bot_naval_cursors
            .resize(engine.state.player_lookup.len(), Default::default());

        // Block the closest crossing at (90, 120) with 2 enemy warships.
        for (idx, wx, wy) in [(101, 88, 120), (102, 88, 121)] {
            engine.fleets.push(make_warship(idx, 2, wy * w + wx));
        }

        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Nation,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(&config.ai, AiTier::Nation, BotDifficulty::Vanilla),
        };
        let mut decisions = Vec::new();
        let lane = engine.nation_run_combat_for_slot_with_shared(
            &slot,
            (1, 150),
            (5.0, 5.0),
            &[],
            false,
            None,
            &mut decisions,
        );
        let chosen_y = decisions
            .iter()
            .find_map(|d| match d.intent {
                GameplayIntent::LaunchFleet { target_tile, .. } => Some(target_tile / w),
                _ => None,
            })
            .expect("must pick unguarded alternate cape around hostile center patrol");
        assert!(
            chosen_y <= 25 || chosen_y >= 215,
            "expected north/south cape outside center warship range (y=120), got y={chosen_y}"
        );
        // Center crossing blockade is still reported so allied Warships contest it while flanking.
        assert!(lane.is_some());

        // Now guard both capes too so all beaches are blocked -> transport holds, lane blocker
        // returned, and allied Warship rallies to clear the blocker.
        for (idx, wx, wy) in [(103, 88, 7), (104, 88, 8), (105, 88, 232), (106, 88, 233)] {
            engine.fleets.push(make_warship(idx, 2, wy * w + wx));
        }
        engine.fleets.push(make_warship(201, 1, 120 * w + 12));
        engine.fleets.push(make_warship(202, 1, 121 * w + 12));

        let mut blocked_decisions = Vec::new();
        let blocked_lane = engine.nation_run_combat_for_slot_with_shared(
            &slot,
            (1, 150),
            (5.0, 5.0),
            &[],
            false,
            None,
            &mut blocked_decisions,
        );
        assert!(
            !blocked_decisions
                .iter()
                .any(|d| matches!(d.intent, GameplayIntent::LaunchFleet { .. })),
            "must hold transports instead of feeding >=2 warships"
        );
        let lane_info = blocked_lane.expect("must report blocked sea lane to warship coordinator");
        let comp = engine.water.component_of(120 * w + 12);
        let friendly_indices: Vec<usize> = engine
            .fleets
            .iter()
            .enumerate()
            .filter_map(|(i, f)| (f.owner_id == 1).then_some(i))
            .collect();
        let shared = crate::intent::nation::AiTickShared {
            warships_by_owner: vec![vec![], friendly_indices, vec![]],
            enemy_warships_by_comp: [(comp, vec![(101, 2, lane_info.blocker_tile)])]
                .into_iter()
                .collect(),
            warships_count_by_owner: vec![0, 2, 6],
            ..Default::default()
        };
        let mut fleet_decisions = Vec::new();
        engine.pro_fleet_decisions_with_lane(
            1,
            true,
            150,
            2,
            0,
            2,
            blocked_lane,
            &shared,
            &mut fleet_decisions,
        );
        assert!(
            fleet_decisions.iter().any(|d| matches!(
                d.intent,
                GameplayIntent::MoveWarships { target_tile, .. } if target_tile == lane_info.blocker_tile
            )),
            "warships must rally to clear the blocked crossing"
        );
    }

    #[test]
    fn balanced_ai_ghost_breaks_out_by_sea_while_human_council_respects_card_gate() {
        use crate::era::{CouncilAttack, CouncilEconomy, PlayerEraCards};
        use crate::map::MapTile;

        let balanced_seed = (1u64..1_000)
            .find(|&s| CouncilAttack::for_ghost(s, 1) == CouncilAttack::Balanced)
            .expect("must find seed with Balanced ghost attack");

        let build_engine = |seed: u64, is_ai: bool, council_mask: Option<u16>| {
            let (w, h) = (32u32, 16u32);
            let config = crate::game_config::GameConfig::default();
            let mut game = GameState::new(seed, w, h, config.clone());
            game.phase = GamePhase::Playing;
            game.map.terrain.fill(MapTile::from_byte(0x20));

            let mut p1 = Player::new_human(1, "P1".into(), [1.0; 3], &config);
            p1.is_ai_controlled = is_ai;
            p1.iq = 175;
            p1.troops = 35_000.0;
            p1.max_troops = 50_000.0;
            let mut p2 = Player::new_human(2, "P2".into(), [0.5; 3], &config);
            p2.is_ai_controlled = true;
            p2.iq = 150;
            p2.troops = 4_000.0;
            p2.max_troops = 50_000.0;
            game.register_player(p1);
            game.register_player(p2);

            for y in 4..=8 {
                for x in 2..=6 {
                    game.map.terrain[(y * w + x) as usize] = MapTile::from_byte(0x80);
                    game.set_tile_owner(x, y, 1);
                }
                for x in 18..=22 {
                    game.map.terrain[(y * w + x) as usize] = MapTile::from_byte(0x80);
                    game.set_tile_owner(x, y, 2);
                }
            }
            game.map.compute_shorelines();
            let water = WaterComponents::compute(&game.map, |_| {});
            let mut engine = SowEngine::new(game, water);
            if let Some(mask) = council_mask {
                engine.eras.players.insert(
                    1,
                    PlayerEraCards {
                        mask,
                        points: 0,
                        ..Default::default()
                    },
                );
            }
            engine.state.tick = 1_500;
            engine
                .bot_naval_slots_used
                .resize(engine.state.player_lookup.len(), 0);
            engine
                .bot_naval_cursors
                .resize(engine.state.player_lookup.len(), Default::default());
            engine
        };

        let slot = AiSlot {
            bot_id: 1,
            tier: AiTier::Ghost,
            do_attack: true,
            do_structures: false,
            is_under_attack: false,
            ghost_retaliation: None,
            profile: ai_profile_for(
                &crate::game_config::AiTuning::default(),
                AiTier::Ghost,
                BotDifficulty::Vanilla,
            ),
        };

        let mut ai_ghost_engine = build_engine(balanced_seed, true, None);
        let mut ai_decisions = Vec::new();
        ai_ghost_engine.nation_run_combat_for_slot(
            &slot,
            (1, 175),
            (5.0, 5.0),
            &[],
            false,
            &mut ai_decisions,
        );
        assert!(
            ai_decisions
                .iter()
                .any(|d| matches!(d.intent, GameplayIntent::LaunchFleet { .. })),
            "AI Balanced Ghost isolated on its landmass must break out by sea"
        );

        let balanced_mask =
            (CouncilEconomy::Balanced as u16) | ((CouncilAttack::Balanced as u16) << 2);
        let mut council_engine = build_engine(balanced_seed, false, Some(balanced_mask));
        let mut council_decisions = Vec::new();
        council_engine.nation_run_combat_for_slot(
            &slot,
            (1, 175),
            (5.0, 5.0),
            &[],
            false,
            &mut council_decisions,
        );
        assert!(
            !council_decisions
                .iter()
                .any(|d| matches!(d.intent, GameplayIntent::LaunchFleet { .. })),
            "Human Council on Balanced must preserve the Aggressive-only landing gate"
        );
    }
}

/// The Council's spend order: Cities first, focus districts, district upgrades, then new
/// Cities with the surplus, preferring less dense ground once the capital's area is full.
mod council_policy_tests {
    use crate::building::cost::paid_structure_upgrade_cost;
    use crate::engine::SowEngine;
    use crate::era::{CouncilEconomy, PlayerEraCards};
    use crate::game::{BuildingKind, GamePhase, GameState};
    use crate::intent::nation::structures::{
        StructureCandidates, city_within_radius, find_city_site_from_candidates,
    };
    use crate::map::MapTile;
    use crate::player::{Player, PlayerType};
    use crate::water_components::WaterComponents;

    const OWNER: u16 = 1;
    const CAPITAL: u64 = 100;
    /// `(tick + owner) % 300 == 0`: a Council gold turn, and not an attack turn.
    const GOLD_TICK: u64 = 299;

    fn land(engine: &mut SowEngine, x: u32, y: u32, owner: u16) {
        let idx = engine.state.map.ref_id(x, y);
        engine.state.map.terrain[idx] = MapTile::from_byte(0b1000_0000);
        engine.state.map.set_owner_id(x, y, owner);
    }

    fn region(engine: &mut SowEngine, cx: u32, cy: u32, r: u32, owner: u16) {
        let (w, h) = (engine.state.map.width, engine.state.map.height);
        for y in cy.saturating_sub(r)..=(cy + r).min(h - 1) {
            for x in cx.saturating_sub(r)..=(cx + r).min(w - 1) {
                land(engine, x, y, owner);
            }
        }
    }

    fn place(engine: &mut SowEngine, id: u64, kind: BuildingKind, x: u32, y: u32, level: u8) {
        let w = engine.state.map.width;
        engine.buildings.push(crate::building::Building {
            id,
            owner_id: OWNER,
            tile_idx: y * w + x,
            kind,
            level,
            under_construction: false,
            ticks_until_complete: 0,
            base_level: 1,
        });
    }

    fn council_engine(economy: CouncilEconomy, size: u32) -> SowEngine {
        let mut game = GameState::new(7, size, size, crate::game_config::GameConfig::default());
        game.phase = GamePhase::Playing;
        let mut player = Player::new_bot(OWNER, "You".into(), [1.0, 0.0, 0.0], &game.config);
        player.player_type = PlayerType::Human;
        player.is_ai_controlled = false;
        player.gold = 0.0;
        player.tile_count = 100;
        player.home = Some((20, 20));
        game.players.push(player);
        game.player_lookup = vec![None, Some(0)];
        let mut engine = SowEngine::new(game, WaterComponents::default());
        engine.eras.players.insert(
            OWNER,
            PlayerEraCards {
                mask: economy as u16,
                points: 8,
                ..Default::default()
            },
        );
        engine.state.tick = GOLD_TICK;
        engine
    }

    fn gold(engine: &mut SowEngine, amount: f64) {
        engine.state.player_mut(OWNER).unwrap().gold = amount;
    }

    fn owned_kinds(engine: &SowEngine) -> Vec<BuildingKind> {
        engine
            .buildings
            .iter()
            .filter(|b| b.owner_id == OWNER && b.kind.is_non_city())
            .map(|b| b.kind)
            .collect()
    }

    fn city_count(engine: &SowEngine) -> usize {
        engine
            .buildings
            .iter()
            .filter(|b| b.owner_id == OWNER && b.kind == BuildingKind::City)
            .count()
    }

    fn reserved(engine: &SowEngine, id: u64) -> u8 {
        let b = engine.buildings.iter().find(|b| b.id == id).unwrap();
        engine.building_reserved_level(*b)
    }

    #[test]
    fn capital_takes_its_next_level_first_even_in_troops_mode() {
        let mut engine = council_engine(CouncilEconomy::Troops, 48);
        region(&mut engine, 20, 20, 10, OWNER);
        place(&mut engine, CAPITAL, BuildingKind::City, 20, 20, 1);
        let step = engine
            .council_step(OWNER)
            .expect("capital has a next level");
        gold(&mut engine, step.cost);
        engine.execute_ai_think();
        assert_eq!(
            reserved(&engine, CAPITAL),
            2,
            "Troops mode must still raise the capital before anything else"
        );
        assert!(engine.state.player(OWNER).unwrap().gold < 1.0);
    }

    #[test]
    fn gold_mode_builds_everything_but_farms() {
        let mut engine = council_engine(CouncilEconomy::Gold, 48);
        region(&mut engine, 20, 20, 12, OWNER);
        place(&mut engine, CAPITAL, BuildingKind::City, 20, 20, 4);
        gold(&mut engine, 1e9);
        engine.execute_ai_think();
        let kinds = owned_kinds(&engine);
        assert!(
            kinds.contains(&BuildingKind::Factory) && kinds.contains(&BuildingKind::TradingPost),
            "Gold mode adds its focus districts, got {kinds:?}"
        );
        assert!(CouncilEconomy::Gold.builds(BuildingKind::MilitaryCamp));
        assert!(
            !kinds.contains(&BuildingKind::Farm),
            "Gold mode must not build Farms, got {kinds:?}"
        );
    }

    #[test]
    fn troops_mode_builds_everything_but_trading_posts() {
        let mut engine = council_engine(CouncilEconomy::Troops, 48);
        region(&mut engine, 20, 20, 12, OWNER);
        place(&mut engine, CAPITAL, BuildingKind::City, 20, 20, 4);
        gold(&mut engine, 1e9);
        engine.execute_ai_think();
        let kinds = owned_kinds(&engine);
        assert!(
            kinds.contains(&BuildingKind::Farm) && kinds.contains(&BuildingKind::MilitaryCamp),
            "Troops mode must add troop districts, got {kinds:?}"
        );
        assert!(
            !kinds.contains(&BuildingKind::TradingPost),
            "Troops mode must not build Trading Posts, got {kinds:?}"
        );
    }

    /// A full district quota and a capital mid-climb: the surplus raises the existing
    /// district, and no new City is founded while that upgrade is unpaid.
    #[test]
    fn district_upgrades_claim_gold_before_a_new_city() {
        let mut engine = council_engine(CouncilEconomy::Balanced, 48);
        region(&mut engine, 20, 20, 12, OWNER);
        place(&mut engine, CAPITAL, BuildingKind::City, 20, 20, 2);
        place(&mut engine, 200, BuildingKind::Factory, 21, 20, 1);
        place(&mut engine, 201, BuildingKind::Farm, 20, 21, 2);
        place(&mut engine, 202, BuildingKind::TradingPost, 19, 20, 2);
        place(&mut engine, 203, BuildingKind::MilitaryCamp, 20, 19, 2);
        place(&mut engine, 204, BuildingKind::Port, 21, 21, 2);
        place(&mut engine, 205, BuildingKind::Tower, 19, 19, 2);
        let capital_step = engine.council_step(OWNER).unwrap().cost;
        let counts = engine.city_level_counts(OWNER);
        let factory_step = paid_structure_upgrade_cost(BuildingKind::Factory, 2, &counts, 0).0;
        gold(&mut engine, capital_step + factory_step + 1.0);
        engine.execute_ai_think();
        assert_eq!(reserved(&engine, CAPITAL), 3, "capital climbs first");
        assert_eq!(
            reserved(&engine, 200),
            2,
            "the leftover raises the district"
        );
        assert_eq!(city_count(&engine), 1, "no new City while upkeep is unpaid");
    }

    /// The capital is one gold short: only 40% of the next income interval can fund districts.
    #[test]
    fn districts_grow_while_the_capital_saves() {
        let mut engine = council_engine(CouncilEconomy::Balanced, 48);
        region(&mut engine, 20, 20, 12, OWNER);
        place(&mut engine, CAPITAL, BuildingKind::City, 20, 20, 4);
        place(&mut engine, 200, BuildingKind::Factory, 21, 20, 1);
        let capital_step = engine.council_step(OWNER).unwrap().cost;
        let counts = engine.city_level_counts(OWNER);
        let factory_step = paid_structure_upgrade_cost(BuildingKind::Factory, 2, &counts, 0).0;
        assert!(factory_step < capital_step);
        let income_per_turn = (capital_step - 1.0) * 0.99;
        assert!(income_per_turn < capital_step);
        let per_tick =
            income_per_turn / engine.eras.player(OWNER).unwrap().council_gold_ticks() as f64;
        engine.state.player_mut(OWNER).unwrap().gold_per_tick = per_tick;
        let saved = capital_step - 1.0;
        let reserve_before_income = saved - income_per_turn;
        gold(&mut engine, saved);
        engine.state.tick += engine.eras.player(OWNER).unwrap().council_gold_ticks();
        let cards = engine.eras.players.get_mut(&OWNER).unwrap();
        cards.council_city_reserve = reserve_before_income;
        cards.council_budget_initialized = true;
        cards.council_budget_tick = GOLD_TICK;
        cards.council_budget_rate = per_tick;
        engine.execute_ai_think();
        assert_eq!(
            reserved(&engine, CAPITAL),
            4,
            "the capital still waits for its full price"
        );
        let spent = saved - engine.state.player(OWNER).unwrap().gold;
        assert!(spent > 0.0, "districts grow while the capital saves");
        let reserve_after = engine.eras.player(OWNER).unwrap().council_city_reserve;
        assert!(
            spent <= 0.4 * income_per_turn + 1e-6,
            "districts stay within their 40% income share, spent {spent}, income {income_per_turn}, reserve {reserve_after}, city step {capital_step}"
        );
    }

    /// With the capital at Strategic level, a Military Camp climbs to the silo before the
    /// capital's next level, in the Gold focus too.
    #[test]
    fn the_silo_comes_before_the_capitals_next_level() {
        let mut engine = council_engine(CouncilEconomy::Gold, 48);
        region(&mut engine, 20, 20, 12, OWNER);
        place(&mut engine, CAPITAL, BuildingKind::City, 20, 20, 6);
        place(&mut engine, 200, BuildingKind::MilitaryCamp, 21, 20, 5);
        let step = engine.council_step(OWNER).expect("the silo is next");
        assert_eq!((step.building_id, step.target_level), (200, 6));
        gold(&mut engine, step.cost);
        engine.execute_ai_think();
        assert_eq!(reserved(&engine, 200), 6, "the camp becomes a silo");
        assert_eq!(
            reserved(&engine, CAPITAL),
            6,
            "the capital waits for the silo"
        );
    }

    #[test]
    fn a_new_city_is_founded_only_once_upkeep_is_paid() {
        let mut engine = council_engine(CouncilEconomy::Balanced, 48);
        region(&mut engine, 20, 20, 14, OWNER);
        place(&mut engine, CAPITAL, BuildingKind::City, 20, 20, 2);
        place(&mut engine, 200, BuildingKind::Factory, 21, 20, 2);
        place(&mut engine, 201, BuildingKind::Farm, 20, 21, 2);
        place(&mut engine, 202, BuildingKind::TradingPost, 19, 20, 2);
        place(&mut engine, 203, BuildingKind::MilitaryCamp, 20, 19, 2);
        place(&mut engine, 204, BuildingKind::Port, 21, 21, 2);
        place(&mut engine, 205, BuildingKind::Tower, 19, 19, 2);
        gold(&mut engine, 1e9);
        engine.execute_ai_think();
        assert_eq!(
            city_count(&engine),
            2,
            "with the quota full and districts at cap, the surplus founds a City"
        );
    }

    #[test]
    fn a_dense_capital_area_pushes_new_cities_to_open_ground() {
        let mut engine = council_engine(CouncilEconomy::Balanced, 64);
        let (w, h) = (engine.state.map.width, engine.state.map.height);
        for y in 0..h {
            for x in 0..w {
                land(&mut engine, x, y, OWNER);
            }
        }
        for (i, (x, y)) in [(10, 10), (12, 10), (10, 12), (12, 12)]
            .into_iter()
            .enumerate()
        {
            place(&mut engine, 300 + i as u64, BuildingKind::City, x, y, 2);
        }
        engine.refresh_building_grid();
        let owned = crate::building::city_anchors_from_buildings(&engine.buildings, w);
        let interior = [(11i32, 11i32), (50i32, 50i32)];
        let candidates = || StructureCandidates {
            border: &[],
            interior: &interior,
        };
        let near = find_city_site_from_candidates(&engine, OWNER, candidates(), &owned, 0)
            .expect("a site near home");
        let (nx, ny) = (near % w, near / w);
        assert!(
            city_within_radius(owned[0], nx, ny, 8),
            "without density pressure the search stays near home"
        );
        let far = find_city_site_from_candidates(&engine, OWNER, candidates(), &owned, 8)
            .expect("a site on open ground");
        let (fx, fy) = (far % w, far / w);
        assert!(
            !owned.iter().any(|c| city_within_radius(*c, fx, fy, 8)),
            "once the capital area is dense the search prefers open ground"
        );
    }
}
