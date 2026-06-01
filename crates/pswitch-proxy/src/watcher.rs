//! File watcher for hot-reloading pswitch configuration.
//!
//! Watches `~/.pswitch/` for changes to `.toml` files. When a change is
//! detected, the configuration is reloaded from disk into the shared
//! [`ProxyState`].

use std::sync::{Arc, Mutex};

#[cfg(test)]
use std::path::PathBuf;

use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use pswitch_core::{BindingsConfig, ProvidersConfig};

use crate::{ProxyState, SharedState};

/// Start watching `~/.pswitch/` for `.toml` file changes.
///
/// When a change is detected, the configuration is reloaded from disk into
/// the shared `ProxyState`. The router reads from this shared state on every
/// request, so new provider configs and binding changes take effect immediately
/// for subsequent requests — without restarting listeners.
pub fn start_watcher(state: SharedState) -> Result<RecommendedWatcher, notify::Error> {
    let watch_dir = pswitch_core::paths::config_dir().map_err(|e| {
        notify::Error::io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("failed to resolve config dir: {}", e),
        ))
    })?;

    let mut watcher = RecommendedWatcher::new(
        move |res: Result<Event, notify::Error>| {
            match res {
                Ok(event) => {
                    if is_relevant_toml_change(&event) {
                        tracing::info!(
                            paths = ?event.paths,
                            "configuration file changed, reloading"
                        );
                        reload_config(&state);
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %e, "file watcher error");
                }
            }
        },
        Config::default(),
    )?;

    watcher.watch(&watch_dir, RecursiveMode::NonRecursive)?;
    tracing::info!(dir = %watch_dir.display(), "watching for configuration changes");

    Ok(watcher)
}

/// Reload providers and bindings from disk into the shared proxy state.
///
/// This reads `~/.pswitch/providers.toml` and `~/.pswitch/bindings.toml`
/// and replaces the corresponding fields in `state`. Port assignments in
/// the existing bindings are preserved so that active listeners continue
/// to work.
pub fn reload_config(state: &Arc<Mutex<ProxyState>>) {
    let new_providers = match ProvidersConfig::load() {
        Ok(p) => p,
        Err(e) => {
            tracing::error!(error = %e, "failed to reload providers");
            return;
        }
    };

    let mut new_bindings = match BindingsConfig::load() {
        Ok(b) => b,
        Err(e) => {
            tracing::error!(error = %e, "failed to reload bindings");
            return;
        }
    };

    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(e) => {
            tracing::error!(error = %e, "failed to lock proxy state for reload");
            return;
        }
    };

    // Preserve port assignments from existing bindings into the new ones.
    // New bindings that match a directory key in the old bindings inherit
    // the old port if the new binding doesn't already have one.
    for (dir, new_binding) in new_bindings.binding.iter_mut() {
        if new_binding.port.is_some() {
            continue;
        }
        if let Some(existing) = guard.bindings.binding.get(dir) {
            if existing.port.is_some() {
                new_binding.port = existing.port;
            }
        }
    }

    tracing::info!(
        providers = new_providers.providers.len(),
        bindings = new_bindings.binding.len(),
        "reloaded configuration"
    );

    guard.providers = new_providers;
    guard.bindings = new_bindings;
}

/// Check whether a filesystem event represents a meaningful TOML change.
fn is_relevant_toml_change(event: &Event) -> bool {
    matches!(
        event.kind,
        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
    ) && event.paths.iter().any(|p| {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        ext == "toml"
    })
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_relevant_toml_change_detects_modify() {
        let event = Event {
            kind: EventKind::Modify(notify::event::ModifyKind::Any),
            paths: vec![PathBuf::from("/home/user/.pswitch/providers.toml")],
            attrs: Default::default(),
        };
        assert!(is_relevant_toml_change(&event));
    }

    #[test]
    fn is_relevant_toml_change_detects_create() {
        let event = Event {
            kind: EventKind::Create(notify::event::CreateKind::File),
            paths: vec![PathBuf::from("/home/user/.pswitch/bindings.toml")],
            attrs: Default::default(),
        };
        assert!(is_relevant_toml_change(&event));
    }

    #[test]
    fn is_relevant_toml_change_detects_remove() {
        let event = Event {
            kind: EventKind::Remove(notify::event::RemoveKind::File),
            paths: vec![PathBuf::from("/home/user/.pswitch/providers.toml")],
            attrs: Default::default(),
        };
        assert!(is_relevant_toml_change(&event));
    }

    #[test]
    fn is_relevant_toml_change_ignores_non_toml() {
        let event = Event {
            kind: EventKind::Modify(notify::event::ModifyKind::Any),
            paths: vec![PathBuf::from("/home/user/.pswitch/something.json")],
            attrs: Default::default(),
        };
        assert!(!is_relevant_toml_change(&event));
    }

    #[test]
    fn is_relevant_toml_change_ignores_access() {
        let event = Event {
            kind: EventKind::Access(notify::event::AccessKind::Any),
            paths: vec![PathBuf::from("/home/user/.pswitch/providers.toml")],
            attrs: Default::default(),
        };
        assert!(!is_relevant_toml_change(&event));
    }

    #[test]
    fn is_relevant_toml_change_ignores_other_extension() {
        let event = Event {
            kind: EventKind::Modify(notify::event::ModifyKind::Any),
            paths: vec![PathBuf::from("/home/user/.pswitch/data.csv")],
            attrs: Default::default(),
        };
        assert!(!is_relevant_toml_change(&event));
    }
}
