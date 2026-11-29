#[path = "combat_fleets.rs"]
mod combat_fleets;
#[path = "combat_tiles.rs"]
mod combat_tiles;
#[cfg(test)]
pub(crate) use combat_tiles::target_applies;
pub(crate) use combat_tiles::{
    announce_attack_abilities, attack_strength, empowered_attack_applies, targeted_multiplier,
};
