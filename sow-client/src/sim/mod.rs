#[cfg(target_arch = "wasm32")]
pub(crate) mod analytics;
mod dispatch;
mod events;
pub(crate) mod init;
mod shutdown;
mod snapshot_fx;
mod turn;
mod update;
pub(crate) mod visibility;

pub(crate) use update::player_income_rates;
