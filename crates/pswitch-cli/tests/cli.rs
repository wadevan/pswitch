use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use predicates::prelude::*;
use serial_test::serial;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Unique provider name prefix to avoid colliding with the user's real config.
const TEST_PREFIX: &str = "pswitch_e2e_test_";

fn provider_name(suffix: &str) -> String {
    format!("{TEST_PREFIX}{suffix}")
}

/// Return paths to the two config files that tests mutate under ~/.pswitch/.
fn config_paths() -> (PathBuf, PathBuf) {
    let home = dirs::home_dir().expect("home directory");
    let dir = home.join(".pswitch");
    (dir.join("providers.toml"), dir.join("bindings.toml"))
}

/// Snapshot the current config files so we can restore them after a test.
struct ConfigGuard {
    providers_path: PathBuf,
    bindings_path: PathBuf,
    providers_backup: Option<Vec<u8>>,
    bindings_backup: Option<Vec<u8>>,
}

impl ConfigGuard {
    fn snapshot() -> Self {
        let (p, b) = config_paths();
        let providers_backup = if p.exists() {
            Some(fs::read(&p).expect("read providers.toml"))
        } else {
            None
        };
        let bindings_backup = if b.exists() {
            Some(fs::read(&b).expect("read bindings.toml"))
        } else {
            None
        };
        Self {
            providers_path: p,
            bindings_path: b,
            providers_backup,
            bindings_backup,
        }
    }
}

impl Drop for ConfigGuard {
    fn drop(&mut self) {
        // Restore providers.toml
        match &self.providers_backup {
            Some(data) => fs::write(&self.providers_path, data).expect("restore providers.toml"),
            None => {
                let _ = fs::remove_file(&self.providers_path);
            }
        }
        // Restore bindings.toml
        match &self.bindings_backup {
            Some(data) => fs::write(&self.bindings_path, data).expect("restore bindings.toml"),
            None => {
                let _ = fs::remove_file(&self.bindings_path);
            }
        }
    }
}

/// Build a `Command` for the pswitch binary.
fn pswitch() -> Command {
    Command::cargo_bin("pswitch").expect("cargo bin pswitch")
}

/// Helper: add a provider with the given name. Panics on failure.
fn add_provider(name: &str, extra_args: &[&str]) {
    let mut cmd = pswitch();
    cmd.arg("add")
        .arg(name)
        .arg("--base-url")
        .arg("https://api.example.com");
    for a in extra_args {
        cmd.arg(a);
    }
    cmd.assert().success();
}

/// Helper: remove a provider. Panics on failure.
fn remove_provider(name: &str) {
    let mut cmd = pswitch();
    cmd.arg("remove").arg(name);
    cmd.assert().success();
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
#[serial]
fn test_add_list_remove() {
    let _guard = ConfigGuard::snapshot();
    let name = provider_name("add_list_remove");

    // Add
    add_provider(&name, &[]);

    // Verify it appears in list
    pswitch()
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains(&name));

    // Remove
    remove_provider(&name);

    // Verify empty list
    pswitch()
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("No providers configured."));
}

#[test]
#[serial]
fn test_add_with_set_default() {
    let _guard = ConfigGuard::snapshot();
    let name = provider_name("set_default");

    // Add with --set-default
    let mut cmd = pswitch();
    cmd.arg("add")
        .arg(&name)
        .arg("--base-url")
        .arg("https://api.example.com")
        .arg("--set-default");
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("(default)"));

    // Verify "(default)" marker in list output
    pswitch()
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains(format!("{name} (default)")));

    // Clean up
    remove_provider(&name);
}

#[test]
#[serial]
fn test_remove_nonexistent() {
    let name = provider_name("nonexistent_provider");

    pswitch()
        .arg("remove")
        .arg(&name)
        .assert()
        .code(1)
        .stderr(predicate::str::contains("not found"));
}

#[test]
#[serial]
fn test_bind_which_unbind() {
    let _guard = ConfigGuard::snapshot();
    let name = provider_name("bind_which");
    let dir = std::env::current_dir().expect("current dir");

    // Add provider
    add_provider(&name, &[]);

    // Bind current directory
    pswitch()
        .arg("bind")
        .arg(&name)
        .arg("--dir")
        .arg(&dir)
        .assert()
        .success()
        .stdout(predicate::str::contains("Bound"));

    // Verify which shows the provider
    pswitch()
        .arg("which")
        .assert()
        .success()
        .stdout(predicate::str::contains(&name));

    // Unbind
    pswitch()
        .arg("unbind")
        .arg("--dir")
        .arg(&dir)
        .assert()
        .success()
        .stdout(predicate::str::contains("Unbound"));

    // Verify which shows no binding
    pswitch()
        .arg("which")
        .assert()
        .success()
        .stdout(predicate::str::contains("No binding found for"));

    // Clean up provider
    remove_provider(&name);
}

#[test]
#[serial]
fn test_bindings_command() {
    let _guard = ConfigGuard::snapshot();
    let name = provider_name("bindings_cmd");
    let dir = std::env::current_dir().expect("current dir");

    // Add provider and bind
    add_provider(&name, &[]);
    pswitch()
        .arg("bind")
        .arg(&name)
        .arg("--dir")
        .arg(&dir)
        .assert()
        .success();

    // Verify bindings output has a table with the provider name
    pswitch()
        .arg("bindings")
        .assert()
        .success()
        .stdout(predicate::str::contains("Directory"))
        .stdout(predicate::str::contains(&name));

    // Clean up: unbind + remove provider
    pswitch()
        .arg("unbind")
        .arg("--dir")
        .arg(&dir)
        .assert()
        .success();
    remove_provider(&name);
}

#[test]
#[serial]
fn test_status_command() {
    let _guard = ConfigGuard::snapshot();
    let name = provider_name("status_cmd");

    // Add provider
    add_provider(&name, &[]);

    // Verify status output includes the provider name
    pswitch()
        .arg("status")
        .assert()
        .success()
        .stdout(predicate::str::contains("Daemon:"))
        .stdout(predicate::str::contains("Providers (1):"))
        .stdout(predicate::str::contains(&name));

    // Clean up
    remove_provider(&name);
}
