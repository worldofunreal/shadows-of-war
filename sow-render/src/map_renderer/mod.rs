mod cpu_prep;
pub mod crater;
mod gpu;
mod surface_detail;
mod tabletop;

pub use cpu_prep::{MapGlobals, PLAYER_COLOR_SLOTS, PlayerColors, PlayerSkinStyles};
pub use crater::{crater_expand_duration, crater_front_fraction};
pub use gpu::{MapRenderer, MapTerrainProfile, MapUpdateStats};
pub use tabletop::{TABLETOP_Y_SCALE, Tabletop};
