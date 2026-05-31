pub mod router;
pub mod watcher;

use pswitch_core::{AppConfig, BindingsConfig, ProvidersConfig};

/// Shared state accessible to all proxy request handlers.
#[derive(Debug)]
pub struct ProxyState {
    pub providers: ProvidersConfig,
    pub bindings: BindingsConfig,
    pub config: AppConfig,
}
