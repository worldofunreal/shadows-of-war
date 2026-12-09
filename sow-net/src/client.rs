#[derive(Clone, Debug)]
pub struct SocketCloseInfo {
    pub code: u16,
    pub reason: String,
    pub was_clean: bool,
    pub error_event_seen: bool,
    pub connection_duration_ms: Option<u64>,
}

impl SocketCloseInfo {
    pub fn describe(&self) -> String {
        format!(
            "code={} was_clean={} error_event={} reason={:?} connection_ms={:?}",
            self.code,
            self.was_clean,
            self.error_event_seen,
            self.reason,
            self.connection_duration_ms
        )
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::SowClient;

#[cfg(target_arch = "wasm32")]
pub mod wasm;
#[cfg(target_arch = "wasm32")]
pub use wasm::SowClient;
