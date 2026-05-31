use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{PswitchError, Result};
use crate::paths;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonConfig {
    #[serde(default = "default_port_range_start")]
    pub port_range_start: u16,
    #[serde(default = "default_port_range_end")]
    pub port_range_end: u16,
    #[serde(default = "default_log_level")]
    pub log_level: String,
    #[serde(default = "default_true")]
    pub auto_start: bool,
}

fn default_port_range_start() -> u16 {
    18000
}
fn default_port_range_end() -> u16 {
    18999
}
fn default_log_level() -> String {
    "info".to_string()
}
fn default_true() -> bool {
    true
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            port_range_start: default_port_range_start(),
            port_range_end: default_port_range_end(),
            log_level: default_log_level(),
            auto_start: default_true(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_path: Option<String>,
}

impl Default for ToolConfig {
    fn default() -> Self {
        Self {
            settings_path: None,
            config_path: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolsConfig {
    #[serde(default)]
    pub claude: ToolConfig,
    #[serde(default)]
    pub codex: ToolConfig,
}

impl Default for ToolsConfig {
    fn default() -> Self {
        Self {
            claude: ToolConfig::default(),
            codex: ToolConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub daemon: DaemonConfig,
    #[serde(default)]
    pub tools: ToolsConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            daemon: DaemonConfig::default(),
            tools: ToolsConfig::default(),
        }
    }
}

impl AppConfig {
    /// Load from the default path (`~/.pswitch/config.toml`).
    pub fn load() -> Result<Self> {
        let path = paths::config_path()?;
        Self::load_from(&path)
    }

    /// Load from an explicit path. Returns defaults if the file does not exist.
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
        let path = paths::config_path()?;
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
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn defaults() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.daemon.port_range_start, 18000);
        assert_eq!(cfg.daemon.port_range_end, 18999);
        assert_eq!(cfg.daemon.log_level, "info");
        assert!(cfg.daemon.auto_start);
        assert!(cfg.tools.claude.settings_path.is_none());
        assert!(cfg.tools.codex.config_path.is_none());
    }

    #[test]
    fn load_missing_returns_defaults() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");
        let cfg = AppConfig::load_from(&path).unwrap();
        assert_eq!(cfg.daemon.port_range_start, 18000);
        assert_eq!(cfg.daemon.port_range_end, 18999);
        assert_eq!(cfg.daemon.log_level, "info");
        assert!(cfg.daemon.auto_start);
    }

    #[test]
    fn roundtrip() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.toml");

        let mut cfg = AppConfig::default();
        cfg.daemon.port_range_start = 20000;
        cfg.tools.claude.settings_path = Some("/home/user/.claude/settings.json".to_string());
        cfg.save_to(&path).unwrap();

        let loaded = AppConfig::load_from(&path).unwrap();
        assert_eq!(loaded.daemon.port_range_start, 20000);
        assert_eq!(
            loaded.tools.claude.settings_path,
            Some("/home/user/.claude/settings.json".to_string())
        );
        // Defaults are preserved for unset fields
        assert_eq!(loaded.daemon.port_range_end, 18999);
        assert!(loaded.tools.codex.settings_path.is_none());
    }
}
