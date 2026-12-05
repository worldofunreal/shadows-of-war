//! Shadows of War — Pure deterministic simulation core.
//!
//! This crate contains ALL game logic. It has zero knowledge of rendering,
//! networking, or platform. It compiles to `wasm32-unknown-unknown` with
//! zero platform dependencies.
//!
//! The single entry point is [`SowEngine::tick()`], which advances the
//! simulation by exactly one deterministic step.

pub const SIMULATION_RULES_ID: &str = env!("SOW_SIMULATION_RULES_ID");

pub mod bitset;
pub mod building;
pub mod campaign;
pub mod config;
pub mod diplomacy;
#[cfg(test)]
mod diplomacy_engine_tests;
pub mod emote;
pub mod engine;
pub mod era;
pub mod execution;
pub mod fast_hash;
pub mod game;
pub mod game_config;
pub mod geo_entities;
pub mod intent;
pub mod map;
pub mod map_bake;
pub mod map_file;
pub mod pathfinding;
pub mod player;
pub mod rng;
pub mod sea_lane;
pub mod spawn_rate_limit;
pub mod warp_fleet;

pub mod maps;
pub mod protocol;
pub mod water_components;

pub use sow_data::commerce;

#[macro_export]
macro_rules! repo_asset_bytes {
    ($path:expr) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/", $path))
    };
}
pub use sow_data::{Leader, NamedColor, PREMIUM_COLORS};
