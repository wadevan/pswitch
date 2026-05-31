use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{PswitchError, Result};
use crate::paths;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tool {
    Claude,
    Codex,
    Generic,
}

impl fmt::Display for Tool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tool::Claude => write!(f, "claude"),
            Tool::Codex => write!(f, "codex"),
            Tool::Generic => write!(f, "generic"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Binding {
    pub provider: String,
    pub tool: Tool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BindingsConfig {
    pub binding: HashMap<String, Binding>,
}

impl BindingsConfig {
    /// Load from the default path (`~/.pswitch/bindings.toml`).
    pub fn load() -> Result<Self> {
        let path = paths::bindings_path()?;
        Self::load_from(&path)
    }

    /// Load from an explicit path. Returns a default (empty) config if the file
    /// does not exist.
    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = std::fs::read_to_string(path)?;
        toml::from_str(&raw).map_err(|source| PswitchError::ConfigParseError {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Persist to the default path using an atomic write (tmp + rename).
    pub fn save(&self) -> Result<()> {
        let path = paths::bindings_path()?;
        self.save_to(&path)
    }

    /// Persist to an explicit path using an atomic write.
    pub fn save_to(&self, path: &Path) -> Result<()> {
        let data = toml::to_string_pretty(self)?;
        let tmp_path = path.with_extension("tmp");
        std::fs::write(&tmp_path, &data)?;
        std::fs::rename(&tmp_path, path)?;
        Ok(())
    }

    /// Bind a directory to a provider/tool pair. Inserts or updates.
    pub fn bind(&mut self, dir: PathBuf, provider: String, tool: Tool) {
        let key = dir.to_string_lossy().to_string();
        self.binding.insert(
            key,
            Binding {
                provider,
                tool,
                port: None,
            },
        );
    }

    /// Remove the binding for a directory. Returns the removed binding or an
    /// error if not found.
    pub fn unbind(&mut self, dir: &Path) -> Result<Binding> {
        let key = dir.to_string_lossy().to_string();
        self.binding
            .remove(&key)
            .ok_or_else(|| PswitchError::NoBindingForDir(dir.to_path_buf()))
    }

    /// Get a reference to the binding for a directory.
    pub fn get(&self, dir: &Path) -> Option<&Binding> {
        let key = dir.to_string_lossy().to_string();
        self.binding.get(&key)
    }

    /// Assign a port to an existing binding. Returns an error if no binding
    /// exists for the directory.
    pub fn assign_port(&mut self, dir: &Path, port: u16) -> Result<()> {
        let key = dir.to_string_lossy().to_string();
        let binding = self
            .binding
            .get_mut(&key)
            .ok_or_else(|| PswitchError::NoBindingForDir(dir.to_path_buf()))?;
        binding.port = Some(port);
        Ok(())
    }

    /// Return all bindings that have not yet been assigned a port.
    pub fn unassigned(&self) -> Vec<(&String, &Binding)> {
        self.binding
            .iter()
            .filter(|(_, b)| b.port.is_none())
            .collect()
    }

    /// Return a reference to the entire bindings map.
    pub fn all(&self) -> &HashMap<String, Binding> {
        &self.binding
    }

    /// Find a binding by its assigned port number.
    pub fn by_port(&self, port: u16) -> Option<(&String, &Binding)> {
        self.binding.iter().find(|(_, b)| b.port == Some(port))
    }
}

impl Default for BindingsConfig {
    fn default() -> Self {
        Self {
            binding: HashMap::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn bind_and_get() {
        let mut cfg = BindingsConfig::default();
        cfg.bind(
            PathBuf::from("/tmp/project"),
            "anthropic".to_string(),
            Tool::Claude,
        );

        let b = cfg.get(Path::new("/tmp/project")).unwrap();
        assert_eq!(b.provider, "anthropic");
        assert_eq!(b.tool, Tool::Claude);
        assert!(b.port.is_none());
    }

    #[test]
    fn bind_updates_existing() {
        let mut cfg = BindingsConfig::default();
        cfg.bind(
            PathBuf::from("/tmp/project"),
            "anthropic".to_string(),
            Tool::Claude,
        );
        cfg.bind(
            PathBuf::from("/tmp/project"),
            "openai".to_string(),
            Tool::Codex,
        );

        let b = cfg.get(Path::new("/tmp/project")).unwrap();
        assert_eq!(b.provider, "openai");
        assert_eq!(b.tool, Tool::Codex);
    }

    #[test]
    fn unbind() {
        let mut cfg = BindingsConfig::default();
        cfg.bind(
            PathBuf::from("/tmp/project"),
            "anthropic".to_string(),
            Tool::Claude,
        );
        let removed = cfg.unbind(Path::new("/tmp/project")).unwrap();
        assert_eq!(removed.provider, "anthropic");
        assert!(cfg.get(Path::new("/tmp/project")).is_none());
    }

    #[test]
    fn unbind_nonexistent() {
        let mut cfg = BindingsConfig::default();
        let err = cfg.unbind(Path::new("/no/such/dir"));
        assert!(err.is_err());
    }

    #[test]
    fn assign_port() {
        let mut cfg = BindingsConfig::default();
        cfg.bind(
            PathBuf::from("/tmp/project"),
            "anthropic".to_string(),
            Tool::Claude,
        );
        cfg.assign_port(Path::new("/tmp/project"), 18001).unwrap();

        let b = cfg.get(Path::new("/tmp/project")).unwrap();
        assert_eq!(b.port, Some(18001));
    }

    #[test]
    fn unassigned() {
        let mut cfg = BindingsConfig::default();
        cfg.bind(
            PathBuf::from("/tmp/a"),
            "anthropic".to_string(),
            Tool::Claude,
        );
        cfg.bind(
            PathBuf::from("/tmp/b"),
            "openai".to_string(),
            Tool::Codex,
        );
        cfg.assign_port(Path::new("/tmp/a"), 18001).unwrap();

        let unassigned = cfg.unassigned();
        assert_eq!(unassigned.len(), 1);
        assert_eq!(unassigned[0].1.provider, "openai");
    }

    #[test]
    fn roundtrip() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("bindings.toml");

        let mut cfg = BindingsConfig::default();
        cfg.bind(
            PathBuf::from("/tmp/project"),
            "anthropic".to_string(),
            Tool::Claude,
        );
        cfg.assign_port(Path::new("/tmp/project"), 18001).unwrap();
        cfg.save_to(&path).unwrap();

        let loaded = BindingsConfig::load_from(&path).unwrap();
        let b = loaded.get(Path::new("/tmp/project")).unwrap();
        assert_eq!(b.provider, "anthropic");
        assert_eq!(b.port, Some(18001));
    }

    #[test]
    fn by_port() {
        let mut cfg = BindingsConfig::default();
        cfg.bind(
            PathBuf::from("/tmp/a"),
            "anthropic".to_string(),
            Tool::Claude,
        );
        cfg.bind(
            PathBuf::from("/tmp/b"),
            "openai".to_string(),
            Tool::Codex,
        );
        cfg.assign_port(Path::new("/tmp/a"), 18001).unwrap();
        cfg.assign_port(Path::new("/tmp/b"), 18002).unwrap();

        let (_, b) = cfg.by_port(18001).unwrap();
        assert_eq!(b.provider, "anthropic");

        assert!(cfg.by_port(19999).is_none());
    }
}
