#[path = "../src/input/hud_rules.rs"]
mod hud_rules;

use hud_rules::{
    compact_troop_count_key, has_incoming_transport, next_city_cycle_index,
    nuclear_unlocked_for_buildings, troop_bar_tenths_key,
};
use sow_core::game::BuildingKind;

#[test]
fn nuclear_unlocks_gate_each_bomb_tier_by_active_military_camp_level() {
    let p1 = 1u16;
    let p2 = 2u16;

    assert_eq!(
        nuclear_unlocked_for_buildings(true, false, p1, std::iter::empty()),
        [false, false, false]
    );
    assert_eq!(
        nuclear_unlocked_for_buildings(
            true,
            false,
            p1,
            [(p2, BuildingKind::MilitaryCamp, 7)].into_iter(),
        ),
        [false, false, false]
    );

    // Lv.5 (including under-construction Lv.6 whose active level is 5) -> locked
    assert_eq!(
        nuclear_unlocked_for_buildings(
            true,
            false,
            p1,
            [(p1, BuildingKind::MilitaryCamp, 5)].into_iter(),
        ),
        [false, false, false]
    );

    // Lv.6 -> Atom only; Lv.7 -> Atom + Hydrogen; Lv.8 -> all three
    assert_eq!(
        nuclear_unlocked_for_buildings(
            true,
            false,
            p1,
            [(p1, BuildingKind::MilitaryCamp, 6)].into_iter(),
        ),
        [true, false, false]
    );
    assert_eq!(
        nuclear_unlocked_for_buildings(
            true,
            false,
            p1,
            [(p1, BuildingKind::MilitaryCamp, 7)].into_iter(),
        ),
        [true, true, false]
    );
    assert_eq!(
        nuclear_unlocked_for_buildings(
            true,
            false,
            p1,
            [(p1, BuildingKind::MilitaryCamp, 8)].into_iter(),
        ),
        [true, true, true]
    );

    // Campaign nuke lock suppresses even Lv.8 camp
    assert_eq!(
        nuclear_unlocked_for_buildings(
            false,
            false,
            p1,
            [(p1, BuildingKind::MilitaryCamp, 8)].into_iter(),
        ),
        [false, false, false]
    );

    // Legacy MissileSilo unlocks all three only under legacy rules
    assert_eq!(
        nuclear_unlocked_for_buildings(
            true,
            true,
            p1,
            [(p1, BuildingKind::MissileSilo, 1)].into_iter(),
        ),
        [true, true, true]
    );
    assert_eq!(
        nuclear_unlocked_for_buildings(
            true,
            false,
            p1,
            [(p1, BuildingKind::MissileSilo, 1)].into_iter(),
        ),
        [false, false, false]
    );
}

#[test]
fn next_city_cycle_index_wraps_forward_and_reverse() {
    assert_eq!(next_city_cycle_index(0, None, false), 0);
    assert_eq!(next_city_cycle_index(3, None, false), 0);
    assert_eq!(next_city_cycle_index(3, None, true), 2);
    assert_eq!(next_city_cycle_index(3, Some(0), false), 1);
    assert_eq!(next_city_cycle_index(3, Some(2), false), 0);
    assert_eq!(next_city_cycle_index(3, Some(0), true), 2);
    assert_eq!(next_city_cycle_index(3, Some(2), true), 1);
}

#[test]
fn incoming_transport_requires_a_matching_snapshot_id_and_enemy_targeting_us() {
    assert!(has_incoming_transport(1, [7, 8], [(7, 2, 1)]));
    assert!(!has_incoming_transport(1, [8], [(7, 2, 1)]));
    assert!(!has_incoming_transport(1, [7], [(7, 1, 1)]));
    assert!(!has_incoming_transport(1, [7], [(7, 2, 3)]));
    assert!(!has_incoming_transport(1, [], [(7, 2, 1)]));
}

#[test]
fn troop_hud_key_tracks_compact_count_and_visible_bar_precision() {
    assert_eq!(
        compact_troop_count_key(1_000),
        compact_troop_count_key(1_009)
    );
    assert_ne!(
        compact_troop_count_key(1_009),
        compact_troop_count_key(1_010)
    );
    assert_eq!(
        compact_troop_count_key(10_000),
        compact_troop_count_key(10_099)
    );
    assert_ne!(
        compact_troop_count_key(10_099),
        compact_troop_count_key(10_100)
    );
    assert_eq!(compact_troop_count_key(-1), compact_troop_count_key(0));

    assert_eq!(troop_bar_tenths_key(2_500, 5_000), 500);
    assert_eq!(troop_bar_tenths_key(2_502, 5_000), 500);
    assert_eq!(troop_bar_tenths_key(2_503, 5_000), 501);
    assert_eq!(troop_bar_tenths_key(5_001, 5_000), 1_000);
    assert_eq!(troop_bar_tenths_key(-1, 5_000), 0);
    assert_eq!(troop_bar_tenths_key(2_500, 0), 0);
}
