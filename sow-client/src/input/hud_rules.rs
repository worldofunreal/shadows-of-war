#[allow(dead_code)]
pub(crate) fn has_incoming_transport(
    my_player_id: u16,
    snapshot_transport_ids: impl IntoIterator<Item = u64>,
    engine_transports: impl IntoIterator<Item = (u64, u16, u16)>,
) -> bool {
    let mut incoming_ids = std::collections::HashSet::new();
    for (id, owner_id, target_owner) in engine_transports {
        if owner_id != my_player_id && target_owner == my_player_id {
            incoming_ids.insert(id);
        }
    }
    !incoming_ids.is_empty()
        && snapshot_transport_ids
            .into_iter()
            .any(|id| incoming_ids.contains(&id))
}

#[allow(dead_code)]
pub(crate) fn next_city_cycle_index(len: usize, current: Option<usize>, reverse: bool) -> usize {
    if len == 0 {
        return 0;
    }
    match current {
        Some(idx) if idx < len => {
            if reverse {
                (idx + len - 1) % len
            } else {
                (idx + 1) % len
            }
        }
        _ if reverse => len - 1,
        _ => 0,
    }
}

#[allow(dead_code)]
pub(crate) fn nuclear_unlocked_for_buildings(
    campaign_nuke_unlocked: bool,
    legacy_building_rules: bool,
    player_id: u16,
    buildings: impl Iterator<Item = (u16, sow_core::game::BuildingKind, u8)>,
) -> [bool; 3] {
    if !campaign_nuke_unlocked || player_id == 0 {
        return [false; 3];
    }
    let mut unlocked = [false; 3];
    let kinds = [
        sow_core::game::NukeKind::AtomBomb,
        sow_core::game::NukeKind::HydrogenBomb,
        sow_core::game::NukeKind::MIRV,
    ];
    for (owner_id, kind, active_level) in buildings {
        if owner_id != player_id {
            continue;
        }
        for (slot, nuke_kind) in kinds.iter().enumerate() {
            let capable = match kind {
                sow_core::game::BuildingKind::MilitaryCamp => {
                    active_level >= nuke_kind.required_military_camp_level()
                }
                sow_core::game::BuildingKind::MissileSilo if legacy_building_rules => {
                    active_level > 0
                }
                _ => false,
            };
            if capable {
                unlocked[slot] = true;
            }
        }
        if unlocked == [true, true, true] {
            break;
        }
    }
    unlocked
}
