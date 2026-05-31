use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{PswitchError, Result};
use crate::paths;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderType {
    Anthropic,
    OpenaiChat,
    OpenaiResponses,
    Gemini,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AuthType {
    #[default]
    Bearer,
    ApiKey,
    AwsSigv4,
    #[serde(rename = "none")]
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provider {
    #[serde(rename = "type")]
    pub provider_type: ProviderType,
    pub base_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_type: Option<AuthType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aws_profile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aws_region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_map: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProvidersDefault {
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProvidersConfig {
    pub providers: HashMap<String, Provider>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<ProvidersDefault>,
}

impl ProvidersConfig {
    /// Load from the default path (`~/.pswitch/providers.toml`).
    pub fn load() -> Result<Self> {
        let path = paths::providers_path()?;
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
        let path = paths::providers_path()?;
        self.save_to(&path)
    }

    /// Persist to an explicit path using an atomic write.
    pub fn save_to(&self, path: &Path) -> Result<()> {
        atomic_write_toml(path, &self)
    }

    /// Add a new provider. Returns an error if a provider with the same name
    /// already exists.
    pub fn add(&mut self, name: String, provider: Provider) -> Result<()> {
        if self.providers.contains_key(&name) {
            return Err(PswitchError::ProviderAlreadyExists(name));
        }
        self.providers.insert(name, provider);
        Ok(())
    }

    /// Remove a provider by name. Returns the removed provider or an error if
    /// not found.
    pub fn remove(&mut self, name: &str) -> Result<Provider> {
        self.providers
            .remove(name)
            .ok_or_else(|| PswitchError::ProviderNotFound(name.to_string()))
    }

    /// Get a reference to a provider by name. Returns an error if not found.
    pub fn get(&self, name: &str) -> Result<&Provider> {
        self.providers
            .get(name)
            .ok_or_else(|| PswitchError::ProviderNotFound(name.to_string()))
    }

    /// Return the name of the default provider, if one is configured.
    pub fn default_provider_name(&self) -> Option<&str> {
        self.default.as_ref().map(|d| d.provider.as_str())
    }

    /// Resolve the API key for a provider: return the static key if set,
    /// otherwise read from the environment variable.
    pub fn resolve_api_key(provider: &Provider) -> Option<String> {
        if let Some(ref key) = provider.api_key {
            return Some(key.clone());
        }
        if let Some(ref env_var) = provider.api_key_env {
            return std::env::var(env_var).ok();
        }
        None
    }
}

impl Default for ProvidersConfig {
    fn default() -> Self {
        Self {
            providers: HashMap::new(),
            default: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Write a TOML-serializable value to `path` atomically by first writing to a
/// `.tmp` sibling and then renaming.
fn atomic_write_toml<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let tmp_path = path.with_extension("tmp");
    let data = toml::to_string_pretty(value)?;
    std::fs::write(&tmp_path, &data)?;
    std::fs::rename(&tmp_path, path)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn sample_provider() -> Provider {
        Provider {
            provider_type: ProviderType::Anthropic,
            base_url: "https://api.anthropic.com".to_string(),
            api_key: Some("sk-test-key".to_string()),
            api_key_env: None,
            auth_type: None,
            default_model: None,
            headers: None,
            aws_profile: None,
            aws_region: None,
            model_map: None,
        }
    }

    #[test]
    fn roundtrip() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("providers.toml");

        let mut cfg = ProvidersConfig::default();
        cfg.add("anthropic".to_string(), sample_provider()).unwrap();
        cfg.save_to(&path).unwrap();

        let loaded = ProvidersConfig::load_from(&path).unwrap();
        assert_eq!(loaded.providers.len(), 1);
        let p = loaded.get("anthropic").unwrap();
        assert_eq!(p.base_url, "https://api.anthropic.com");
    }

    #[test]
    fn add_duplicate_fails() {
        let mut cfg = ProvidersConfig::default();
        cfg.add("anthropic".to_string(), sample_provider()).unwrap();
        let err = cfg.add("anthropic".to_string(), sample_provider());
        assert!(err.is_err());
    }

    #[test]
    fn remove_nonexistent() {
        let mut cfg = ProvidersConfig::default();
        let err = cfg.remove("nope");
        assert!(err.is_err());
    }

    #[test]
    fn resolve_api_key_static() {
        let p = sample_provider();
        let key = ProvidersConfig::resolve_api_key(&p);
        assert_eq!(key.as_deref(), Some("sk-test-key"));
    }

    #[test]
    fn resolve_api_key_env_var() {
        let p = Provider {
            provider_type: ProviderType::OpenaiChat,
            base_url: "https://api.openai.com".to_string(),
            api_key: None,
            api_key_env: Some("PSWITCH_TEST_KEY_VAR".to_string()),
            auth_type: None,
            default_model: None,
            headers: None,
            aws_profile: None,
            aws_region: None,
            model_map: None,
        };
        std::env::set_var("PSWITCH_TEST_KEY_VAR", "env-value-123");
        let key = ProvidersConfig::resolve_api_key(&p);
        assert_eq!(key.as_deref(), Some("env-value-123"));
        std::env::remove_var("PSWITCH_TEST_KEY_VAR");
    }

    #[test]
    fn resolve_api_key_none() {
        let p = Provider {
            provider_type: ProviderType::Gemini,
            base_url: "https://generativelanguage.googleapis.com".to_string(),
            api_key: None,
            api_key_env: None,
            auth_type: None,
            default_model: None,
            headers: None,
            aws_profile: None,
            aws_region: None,
            model_map: None,
        };
        assert!(ProvidersConfig::resolve_api_key(&p).is_none());
    }

    #[test]
    fn atomic_write() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("providers.toml");

        let mut cfg = ProvidersConfig::default();
        cfg.add("test".to_string(), sample_provider()).unwrap();
        cfg.save_to(&path).unwrap();

        // No .tmp file should remain
        assert!(!path.with_extension("tmp").exists());
        // The target file should exist
        assert!(path.exists());
    }

    #[test]
    fn load_missing_returns_default() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("nonexistent.toml");
        let cfg = ProvidersConfig::load_from(&path).unwrap();
        assert!(cfg.providers.is_empty());
        assert!(cfg.default.is_none());
    }

    #[test]
    fn model_map_roundtrip() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("providers.toml");

        let mut model_map = HashMap::new();
        model_map.insert("claude-sonnet-4-6".to_string(), "deepseek-chat".to_string());
        model_map.insert("claude-opus-4-8".to_string(), "deepseek-reasoner".to_string());

        let provider = Provider {
            provider_type: ProviderType::Anthropic,
            base_url: "https://api.deepseek.com/anthropic".to_string(),
            api_key: Some("sk-xxx".to_string()),
            api_key_env: None,
            auth_type: None,
            default_model: None,
            headers: None,
            aws_profile: None,
            aws_region: None,
            model_map: Some(model_map),
        };

        let mut cfg = ProvidersConfig::default();
        cfg.add("deepseek".to_string(), provider).unwrap();
        cfg.save_to(&path).unwrap();

        let loaded = ProvidersConfig::load_from(&path).unwrap();
        let p = loaded.get("deepseek").unwrap();
        let map = p.model_map.as_ref().unwrap();
        assert_eq!(map.get("claude-sonnet-4-6").unwrap(), "deepseek-chat");
        assert_eq!(map.get("claude-opus-4-8").unwrap(), "deepseek-reasoner");
        assert_eq!(map.len(), 2);
    }

    #[test]
    fn model_map_none_not_serialized() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("providers.toml");

        let mut cfg = ProvidersConfig::default();
        cfg.add("minimal".to_string(), sample_provider()).unwrap();
        cfg.save_to(&path).unwrap();

        // Read raw TOML and confirm model_map is absent
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("model_map"));

        // Load back and confirm it deserializes as None
        let loaded = ProvidersConfig::load_from(&path).unwrap();
        let p = loaded.get("minimal").unwrap();
        assert!(p.model_map.is_none());
    }
}
