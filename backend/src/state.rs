use crate::config::AppConfig;
use crate::store::EscrowStore;
use std::sync::Arc;
use std::time::Instant;

/// Shared handler state.
///
/// Cloning is cheap: the configuration is immutable behind an `Arc` and the
/// store already wraps its maps in `Arc<RwLock<_>>`.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub store: EscrowStore,
    pub started_at: Instant,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            config: Arc::new(config),
            store: EscrowStore::new(),
            started_at: Instant::now(),
        }
    }

    /// Seconds since the process started serving.
    pub fn uptime_seconds(&self) -> u64 {
        self.started_at.elapsed().as_secs()
    }
}
