pub mod router;
pub mod watcher;

use std::sync::{Arc, Mutex};

use pswitch_core::{AppConfig, BindingsConfig, ProvidersConfig};

/// Shared state accessible to all proxy request handlers.
#[derive(Debug)]
pub struct ProxyState {
    pub providers: ProvidersConfig,
    pub bindings: BindingsConfig,
    pub config: AppConfig,
}

/// Alias for the shared, mutable proxy state used by listeners and watcher.
pub type SharedState = Arc<Mutex<ProxyState>>;
