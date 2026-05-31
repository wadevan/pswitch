use std::path::{Path, PathBuf};

use crate::error::Result;

/// Returns the pswitch config directory (`~/.pswitch/`), creating it if missing.
pub fn config_dir() -> Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| {
        crate::error::PswitchError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "could not locate home directory",
        ))
    })?;
    let dir = home.join(".pswitch");
    if !dir.exists() {
        std::fs::create_dir_all(&dir)?;
    }
    Ok(dir)
}

/// Returns the path to the main config file: `~/.pswitch/config.toml`
pub fn config_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("config.toml"))
}

/// Returns the path to the providers file: `~/.pswitch/providers.toml`
pub fn providers_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("providers.toml"))
}

/// Returns the path to the bindings file: `~/.pswitch/bindings.toml`
pub fn bindings_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("bindings.toml"))
}

/// Returns the path to the daemon PID file: `~/.pswitch/daemon.pid`
pub fn daemon_pid_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("daemon.pid"))
}

/// Returns the path to the daemon log file: `~/.pswitch/daemon.log`
pub fn daemon_log_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("daemon.log"))
}

/// Canonicalizes a directory path, resolving `.` and `..` components.
/// Returns an error if the path does not exist.
pub fn canonicalize_dir(path: &Path) -> Result<PathBuf> {
    let canonical = std::fs::canonicalize(path)?;
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_dir_creates_directory() {
        let dir = config_dir().expect("config_dir should succeed");
        assert!(dir.exists(), "config dir should exist");
        assert!(dir.is_dir(), "config dir should be a directory");
        assert!(dir.to_string_lossy().ends_with(".pswitch"));
    }

    #[test]
    fn canonicalize_dir_resolves_dot() {
        let dir = canonicalize_dir(Path::new(".")).expect("canonicalize_dir should succeed");
        assert!(dir.is_absolute(), "canonicalized path should be absolute");
        assert!(dir.exists(), "canonicalized path should exist");
    }

    #[test]
    fn canonicalize_dir_nonexistent_fails() {
        let result = canonicalize_dir(Path::new("/no/such/directory/ever"));
        assert!(result.is_err(), "canonicalize_dir should fail for nonexistent path");
    }

    #[test]
    fn paths_are_consistent() {
        let dir = config_dir().expect("config_dir should succeed");

        assert_eq!(config_path().unwrap(), dir.join("config.toml"));
        assert_eq!(providers_path().unwrap(), dir.join("providers.toml"));
        assert_eq!(bindings_path().unwrap(), dir.join("bindings.toml"));
        assert_eq!(daemon_pid_path().unwrap(), dir.join("daemon.pid"));
        assert_eq!(daemon_log_path().unwrap(), dir.join("daemon.log"));
    }
}
