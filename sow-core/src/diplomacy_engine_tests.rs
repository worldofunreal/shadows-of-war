#[cfg(test)]
mod alliance_lifecycle_tests {
    use crate::diplomacy::{ALLIANCE_REQUEST_TTL_TICKS, AllianceActionState, AllianceProposal};
    use crate::engine::SowEngine;
    use crate::game::{GamePhase, GameState};
    use crate::game_config::GameConfig;
    use crate::player::{Player, PlayerType};
    use crate::protocol::{GameplayIntent, StampedIntent};
    use crate::water_components::WaterComponents;

    fn minimal_engine() -> SowEngine {
        let mut game = GameState::new(1, 4, 4, crate::game_config::GameConfig::default());
        game.phase = GamePhase::Playing;
        SowEngine::new(game, WaterComponents::default())
    }

    fn campaign_contact_engine(gold: f64, contact: bool) -> SowEngine {
        let config = GameConfig::default();
        let mut game = GameState::new(1, 4, 4, config.clone());
        game.phase = GamePhase::Playing;
        let mut human = Player::new_human(1, "Boudica".into(), [1.0; 3], &config);
        human.gold = gold;
        if contact {
            human.border_tiles.insert(5);
        }
        game.register_player(human);
        let mut tribe = Player::new_human(2, "Venta Icenorum".into(), [0.5; 3], &config);
        tribe.player_type = PlayerType::Bot;
        tribe.gold = 50.0;
        game.register_player(tribe);
        game.map.set_owner_id(2, 1, 2);
        let mut engine = SowEngine::new(game, WaterComponents::default());
        engine
            .campaign_relations
            .insert(2, crate::protocol::CampaignRelation::Neutral);
        engine
    }

    #[test]
    fn share_assault_finishes_small_enemy_and_refunds_surviving_force() {
        use crate::protocol::{CampaignRelation, Team};

        let mut engine = campaign_contact_engine(0.0, false);
        engine
            .state
            .map
            .terrain
            .fill(crate::map::MapTile::from_byte(0x80));
        let config = engine.state.config.clone();

        let mut trinovantes = Player::new_bot(3, "Trinovantes".into(), [0.2; 3], &config);
        trinovantes.team = Some(Team::BLUE);
        trinovantes.tile_count = 1;
        trinovantes.troops = 1_000.0;
        trinovantes.max_troops = 1_000.0;
        trinovantes.border_insert(0);
        engine.state.register_player(trinovantes);
        engine.state.map.set_owner_id(0, 0, 3);
        engine.campaign_faction_ids.insert(3, "trinovantes".into());
        engine
            .campaign_relations
            .insert(3, CampaignRelation::Allied);

        let mut camulodunum = Player::new_bot(4, "Camulodunum".into(), [0.8, 0.2, 0.2], &config);
        camulodunum.team = Some(Team::RED);
        camulodunum.tile_count = 1;
        camulodunum.troops = 100.0;
        camulodunum.max_troops = 100.0;
        camulodunum.border_insert(1);
        engine.state.register_player(camulodunum);
        engine.state.map.set_owner_id(1, 0, 4);
        engine.campaign_faction_ids.insert(4, "camulodunum".into());
        engine.campaign_relations.insert(4, CampaignRelation::Enemy);

        assert_eq!(
            engine.activate_campaign_assault(Team::BLUE, 4, false, false, None, false),
            1
        );
        for _ in 0..300 {
            engine.tick();
        }
        let remaining = engine.state.player(3).unwrap().troops;
        assert!(
            remaining >= 900.0,
            "Trinovantes lost the surviving assault force: {remaining}"
        );
        assert!(!engine.state.player(4).unwrap().alive);
        assert_eq!(engine.state.player(4).unwrap().troops, 0.0);
        assert_eq!(engine.state.player(3).unwrap().kills, 1);
    }

    #[test]
    fn alliance_action_state_matches_request_and_renewal_lifecycle() {
        use AllianceActionState::*;

        assert_eq!(
            AllianceActionState::resolve(false, false, false, false),
            Request
        );
        assert_eq!(
            AllianceActionState::resolve(false, false, true, false),
            Accept
        );
        assert_eq!(
            AllianceActionState::resolve(false, false, false, true),
            Pending
        );
        assert_eq!(
            AllianceActionState::resolve(true, false, false, false),
            Active
        );
        assert_eq!(
            AllianceActionState::resolve(true, true, false, false),
            Renew
        );
        assert_eq!(AllianceActionState::resolve(true, true, true, true), Accept);
        assert!(!Pending.can_act());
        assert!(!Active.can_act());
        assert!(Request.can_act() && Accept.can_act() && Renew.can_act());
    }

    #[test]
    fn campaign_contact_choice_pays_atomically_and_updates_the_relationship() {
        let mut engine = campaign_contact_engine(250.0, true);
        engine
            .campaign_faction_ids
            .insert(2, "venta_icenorum".into());
        let authored_color = [0.25, 0.45, 0.65];
        engine.state.player_mut(2).unwrap().color = authored_color;
        let neutral = engine
            .build_snapshot()
            .players
            .into_iter()
            .find(|player| player.id == 2)
            .unwrap();
        assert_eq!(neutral.color, authored_color);
        assert_eq!(
            crate::player::player_territory_rgb(
                neutral.player_type,
                neutral.team,
                neutral.color,
                neutral.is_campaign_faction,
            ),
            authored_color
        );
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::ResolveCampaignDiplomacy {
                    target_player: 2,
                    relation: crate::protocol::CampaignRelation::Allied,
                    gold_cost: 200.0,
                },
            },
            0,
        );

        assert_eq!(engine.state.player(1).unwrap().gold, 50.0);
        assert_eq!(engine.state.player(2).unwrap().gold, 250.0);
        assert!(engine.state.player(1).unwrap().alliances.contains(&2));
        assert!(engine.state.player(2).unwrap().alliances.contains(&1));
        assert_eq!(
            engine.campaign_relations.get(&2),
            Some(&crate::protocol::CampaignRelation::Allied)
        );
        let snapshot = engine.build_snapshot();
        let ally = snapshot
            .players
            .iter()
            .find(|player| player.id == 2)
            .unwrap();
        assert!(ally.is_campaign_faction);
        assert_eq!(ally.color, [0.2, 0.5, 1.0]);
        assert_eq!(
            crate::player::player_territory_rgb(
                ally.player_type,
                ally.team,
                ally.color,
                ally.is_campaign_faction,
            ),
            [0.2, 0.5, 1.0]
        );
    }

    #[test]
    fn active_campaign_assault_tracks_campaign_relation_and_breaks_live_allies() {
        use crate::protocol::Team;

        let mut engine = campaign_contact_engine(1_000.0, true);
        engine
            .state
            .map
            .terrain
            .fill(crate::map::MapTile::from_byte(0x80));
        engine.state.player_mut(1).unwrap().tile_count = 1;
        engine.state.player_mut(2).unwrap().tile_count = 1;
        engine.state.player_mut(2).unwrap().border_insert(6);
        engine.state.map.set_owner_id(1, 1, 1);

        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::ResolveCampaignDiplomacy {
                    target_player: 2,
                    relation: crate::protocol::CampaignRelation::Allied,
                    gold_cost: 200.0,
                },
            },
            0,
        );
        assert!(engine.state.player(1).unwrap().alliances.contains(&2));
        assert!(engine.state.player(2).unwrap().alliances.contains(&1));
        // The campaign relation drives the blue color and remains authoritative if a list is stale.
        engine.state.player_mut(2).unwrap().alliances.clear();

        let config = engine.state.config.clone();
        let mut roman = Player::new_bot(3, "Roman force".into(), [0.8, 0.2, 0.2], &config);
        roman.team = Some(Team::RED);
        roman.tile_count = 1;
        roman.max_troops = 1_000.0;
        roman.border_insert(0);
        engine.state.register_player(roman);
        engine.state.map.set_owner_id(0, 0, 3);
        engine
            .campaign_faction_ids
            .insert(3, "legio_xiv_gemina".into());
        engine.campaign_assault_force_ids.insert(3);

        assert_eq!(
            engine.activate_campaign_assault(Team::RED, 1, false, true, Some((2.0, 3)), false),
            1
        );
        assert_eq!(
            engine.campaign_assault.as_ref().unwrap().target_ids,
            vec![1, 2]
        );

        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::BreakAlliance { target_player: 2 },
            },
            0,
        );
        engine.state.tick = engine.campaign_assault.as_ref().unwrap().next_tick;
        engine.update_campaign_assault();
        assert_eq!(
            engine.campaign_assault.as_ref().unwrap().target_ids,
            vec![1]
        );
        assert!(engine.state.player(1).unwrap().alliances.is_empty());
        assert!(engine.state.player(2).unwrap().alliances.is_empty());
    }

    #[test]
    fn campaign_contact_choice_rejects_missing_gold_or_contact_without_partial_changes() {
        for (gold, contact) in [(199.0, true), (500.0, false)] {
            let mut engine = campaign_contact_engine(gold, contact);
            engine.apply_stamped_intent(
                &StampedIntent {
                    player_id: 1,
                    intent: GameplayIntent::ResolveCampaignDiplomacy {
                        target_player: 2,
                        relation: crate::protocol::CampaignRelation::Allied,
                        gold_cost: 200.0,
                    },
                },
                0,
            );
            assert_eq!(engine.state.player(1).unwrap().gold, gold);
            assert_eq!(engine.state.player(2).unwrap().gold, 50.0);
            assert!(engine.state.player(1).unwrap().alliances.is_empty());
            assert_eq!(
                engine.campaign_relations.get(&2),
                Some(&crate::protocol::CampaignRelation::Neutral)
            );
            assert!(!engine.campaign_contact_resolved.contains(&2));
        }
    }

    #[test]
    fn campaign_contact_choice_rejects_gold_above_the_editor_limit() {
        let mut engine = campaign_contact_engine(1_000_001.0, true);
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::ResolveCampaignDiplomacy {
                    target_player: 2,
                    relation: crate::protocol::CampaignRelation::Allied,
                    gold_cost: 1_000_000.01,
                },
            },
            0,
        );

        assert_eq!(engine.state.player(1).unwrap().gold, 1_000_001.0);
        assert_eq!(engine.state.player(2).unwrap().gold, 50.0);
        assert!(engine.state.player(1).unwrap().alliances.is_empty());
        assert_eq!(
            engine.campaign_relations.get(&2),
            Some(&crate::protocol::CampaignRelation::Neutral)
        );
        assert!(!engine.campaign_contact_resolved.contains(&2));
    }

    #[test]
    fn refusing_campaign_terms_marks_the_faction_enemy_and_red_without_charging_gold() {
        let mut engine = campaign_contact_engine(250.0, true);
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::ResolveCampaignDiplomacy {
                    target_player: 2,
                    relation: crate::protocol::CampaignRelation::Enemy,
                    gold_cost: 0.0,
                },
            },
            0,
        );

        assert_eq!(engine.state.player(1).unwrap().gold, 250.0);
        assert_eq!(engine.state.player(2).unwrap().gold, 50.0);
        assert!(engine.state.player(1).unwrap().alliances.is_empty());
        assert!(engine.state.player(2).unwrap().alliances.is_empty());
        assert_eq!(
            engine.campaign_relations.get(&2),
            Some(&crate::protocol::CampaignRelation::Enemy)
        );
        // An enemy keeps its own color; only allies turn blue.
        let snapshot = engine.build_snapshot();
        assert_eq!(
            snapshot
                .players
                .iter()
                .find(|player| player.id == 2)
                .unwrap()
                .color,
            engine.state.player(2).unwrap().color
        );
    }

    #[test]
    fn declining_scripted_terms_still_allows_the_player_to_form_a_neutral_alliance() {
        let mut engine = campaign_contact_engine(250.0, true);
        engine.campaign_can_request_alliance.insert(2, false);
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::ResolveCampaignDiplomacy {
                    target_player: 2,
                    relation: crate::protocol::CampaignRelation::Neutral,
                    gold_cost: 0.0,
                },
            },
            0,
        );

        assert!(engine.campaign_contact_resolved.contains(&2));
        assert_eq!(
            engine.campaign_relations.get(&2),
            Some(&crate::protocol::CampaignRelation::Neutral)
        );

        engine.state.events.clear();
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::ProposeAlliance { target_player: 2 },
            },
            1,
        );
        assert!(
            engine
                .alliances_proposed
                .iter()
                .any(|proposal| proposal.proposer == 1 && proposal.target == 2)
        );
        assert_eq!(
            engine.state.events,
            vec![crate::game::GameEvent::AllianceRequestLifecycle {
                proposer_id: 1,
                target_id: 2,
                status: crate::game::AllianceRequestStatus::Submitted,
            }]
        );

        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 2,
                intent: GameplayIntent::AcceptAlliance { target_player: 1 },
            },
            2,
        );
        assert_eq!(
            engine.campaign_relations.get(&2),
            Some(&crate::protocol::CampaignRelation::Allied)
        );
        assert!(engine.state.player(1).unwrap().alliances.contains(&2));
        assert!(engine.state.player(2).unwrap().alliances.contains(&1));
    }

    #[test]
    fn accepting_an_incoming_request_consolidates_reciprocal_requests() {
        let mut engine = campaign_contact_engine(250.0, true);
        engine.push_alliance_proposal(1, 2);
        engine.push_alliance_proposal(2, 1);

        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 2,
                intent: GameplayIntent::AcceptAlliance { target_player: 1 },
            },
            1,
        );

        assert!(engine.alliances_proposed.is_empty());
        assert!(engine.state.player(1).unwrap().alliances.contains(&2));
        assert!(engine.state.player(2).unwrap().alliances.contains(&1));
    }

    #[test]
    fn permanent_campaign_alliance_rejects_renewal_request() {
        let mut engine = campaign_contact_engine(250.0, true);
        engine
            .campaign_relations
            .insert(2, crate::protocol::CampaignRelation::Allied);
        engine.state.player_mut(1).unwrap().alliances.push(2);
        engine.state.player_mut(2).unwrap().alliances.push(1);

        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 2,
                intent: GameplayIntent::ProposeAlliance { target_player: 1 },
            },
            1,
        );

        assert!(engine.alliances_proposed.is_empty());
        assert!(engine.state.events.is_empty());
    }

    #[test]
    fn campaign_alliance_break_marks_the_faction_as_an_enemy() {
        let mut engine = campaign_contact_engine(100.0, true);
        engine
            .campaign_relations
            .insert(2, crate::protocol::CampaignRelation::Allied);
        engine.state.player_mut(1).unwrap().alliances.push(2);
        engine.state.player_mut(2).unwrap().alliances.push(1);
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 2,
                intent: GameplayIntent::BreakAlliance { target_player: 1 },
            },
            0,
        );
        assert_eq!(
            engine.campaign_relations.get(&2),
            Some(&crate::protocol::CampaignRelation::Enemy)
        );
        // An enemy keeps its own color; only allies turn blue.
        let snapshot = engine.build_snapshot();
        assert_eq!(
            snapshot
                .players
                .iter()
                .find(|player| player.id == 2)
                .unwrap()
                .color,
            engine.state.player(2).unwrap().color
        );
    }

    #[test]
    fn attacking_a_campaign_betrayer_updates_the_relation_to_enemy() {
        let mut engine = campaign_contact_engine(250.0, true);
        engine
            .campaign_relations
            .insert(2, crate::protocol::CampaignRelation::Allied);
        engine.state.player_mut(1).unwrap().alliances.push(2);
        let betrayer = engine.state.player_mut(2).unwrap();
        betrayer.alliances.push(1);
        betrayer.betrayal_retaliation_ticks = 300;

        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::Attack(crate::protocol::AttackIntent {
                    target_owner: 2,
                    troops: Some(10.0),
                    target_tile: None,
                }),
            },
            0,
        );

        assert!(engine.state.player(1).unwrap().alliances.is_empty());
        assert!(engine.state.player(2).unwrap().alliances.is_empty());
        assert_eq!(
            engine.campaign_relations.get(&2),
            Some(&crate::protocol::CampaignRelation::Enemy)
        );
        // An enemy keeps its own color; only allies turn blue.
        let snapshot = engine.build_snapshot();
        assert_eq!(
            snapshot
                .players
                .iter()
                .find(|player| player.id == 2)
                .unwrap()
                .color,
            engine.state.player(2).unwrap().color
        );
    }

    #[test]
    fn proposal_expires_and_sets_cooldown() {
        let mut engine = campaign_contact_engine(250.0, true);
        engine.state.tick = 0;
        engine.push_alliance_proposal(1, 2);
        engine.state.events.clear();
        engine.state.tick = ALLIANCE_REQUEST_TTL_TICKS as u64 + 1;
        engine.prune_alliance_diplomacy();
        assert!(engine.alliances_proposed.is_empty());
        assert_eq!(
            engine.state.events,
            vec![crate::game::GameEvent::AllianceRequestLifecycle {
                proposer_id: 1,
                target_id: 2,
                status: crate::game::AllianceRequestStatus::Expired,
            }]
        );
        assert!(engine.alliance_request_cooldown_until.contains_key(&(1, 2)));
        assert!(!engine.can_send_alliance_request(1, 2));
        engine.state.events.clear();
        engine.prune_alliance_diplomacy();
        assert!(engine.state.events.is_empty());
        let until = *engine.alliance_request_cooldown_until.get(&(1, 2)).unwrap();
        engine.state.tick = until as u64 + 1;
        engine.prune_alliance_diplomacy();
        assert!(engine.can_send_alliance_request(1, 2));
    }

    #[test]
    fn reject_marks_cooldown() {
        let mut engine = campaign_contact_engine(250.0, true);
        engine.push_alliance_proposal(1, 2);
        engine.state.events.clear();
        let stamped = StampedIntent {
            player_id: 2,
            intent: GameplayIntent::RejectAlliance { target_player: 1 },
        };
        engine.apply_stamped_intent(&stamped, 0);
        assert!(!engine.can_send_alliance_request(1, 2));
        assert_eq!(
            engine.state.events,
            vec![crate::game::GameEvent::AllianceRequestLifecycle {
                proposer_id: 1,
                target_id: 2,
                status: crate::game::AllianceRequestStatus::Rejected,
            }]
        );
        engine.state.events.clear();
        engine.apply_stamped_intent(&stamped, 1);
        assert!(engine.state.events.is_empty());
    }

    #[test]
    fn submitted_request_event_is_emitted_once_for_humans_only() {
        let mut engine = campaign_contact_engine(250.0, true);
        engine.push_alliance_proposal(1, 2);
        engine.push_alliance_proposal(1, 2);
        assert_eq!(
            engine.state.events,
            vec![crate::game::GameEvent::AllianceRequestLifecycle {
                proposer_id: 1,
                target_id: 2,
                status: crate::game::AllianceRequestStatus::Submitted,
            }]
        );

        engine.state.events.clear();
        engine.push_alliance_proposal(2, 1);
        assert!(engine.state.events.is_empty());
    }

    #[test]
    fn ignored_or_duplicate_request_intents_emit_no_extra_submitted_event() {
        let mut engine = campaign_contact_engine(250.0, true);
        let request = StampedIntent {
            player_id: 1,
            intent: GameplayIntent::ProposeAlliance { target_player: 2 },
        };
        engine.apply_stamped_intent(&request, 0);
        engine.apply_stamped_intent(&request, 1);
        assert_eq!(
            engine
                .state
                .events
                .iter()
                .filter(|event| matches!(
                    event,
                    crate::game::GameEvent::AllianceRequestLifecycle {
                        proposer_id: 1,
                        target_id: 2,
                        status: crate::game::AllianceRequestStatus::Submitted,
                    }
                ))
                .count(),
            1
        );

        engine.state.events.clear();
        engine
            .campaign_relations
            .insert(2, crate::protocol::CampaignRelation::Enemy);
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::ProposeAlliance { target_player: 2 },
            },
            2,
        );
        assert!(engine.state.events.is_empty());
    }

    #[test]
    fn mutual_proposals_in_one_turn_form_alliance_without_a_false_success_notice() {
        let mut engine = campaign_contact_engine(250.0, true);
        engine.state.player_mut(2).unwrap().player_type = PlayerType::Human;
        engine.state.events.clear();
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 1,
                intent: GameplayIntent::ProposeAlliance { target_player: 2 },
            },
            1,
        );
        engine.apply_stamped_intent(
            &StampedIntent {
                player_id: 2,
                intent: GameplayIntent::ProposeAlliance { target_player: 1 },
            },
            1,
        );

        assert!(engine.alliances_proposed.is_empty());
        assert!(engine.state.player(1).unwrap().alliances.contains(&2));
        assert_eq!(
            engine.state.events,
            vec![crate::game::GameEvent::AllianceRequestLifecycle {
                proposer_id: 1,
                target_id: 2,
                status: crate::game::AllianceRequestStatus::Submitted,
            }]
        );
    }

    #[test]
    fn proposal_records_created_tick() {
        let mut engine = minimal_engine();
        engine.state.tick = 42;
        engine.push_alliance_proposal(3, 4);
        assert_eq!(
            engine.alliances_proposed[0],
            AllianceProposal {
                proposer: 3,
                target: 4,
                created_tick: 42,
            }
        );
    }

    #[test]
    fn snapshot_includes_remaining_ticks_for_pending_requests() {
        let mut engine = campaign_contact_engine(250.0, true);
        engine.state.tick = 10;
        engine.push_alliance_proposal(1, 2);
        if let Some(p1) = engine.state.player_mut(1) {
            p1.alliances.push(2);
        }
        if let Some(p2) = engine.state.player_mut(2) {
            p2.alliances.push(1);
        }
        engine
            .resource_requests_proposed
            .push(crate::engine::ResourceRequestProposed {
                proposer: 1,
                target: 2,
                gold: 100.0,
                troops: 0.0,
                pay_gold: 0.0,
                pay_troops: 0.0,
                created_tick: 10,
            });
        engine.state.tick = 35;
        let snapshot = engine.build_snapshot();
        let p2 = snapshot.players.iter().find(|p| p.id == 2).unwrap();
        assert_eq!(
            p2.alliance_request_timers.get(&1).copied(),
            Some(ALLIANCE_REQUEST_TTL_TICKS - 25)
        );
        assert_eq!(
            p2.resource_requests[0].remaining_ticks,
            crate::diplomacy::RESOURCE_REQUEST_TTL_TICKS - 25
        );
    }
}
