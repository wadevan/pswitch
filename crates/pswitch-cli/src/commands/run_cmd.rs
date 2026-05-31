use std::path::PathBuf;

use pswitch_core::{BindingsConfig, ProvidersConfig, generate_env_vars};

pub async fn run(dir: Option<PathBuf>, provider: Option<String>, command: Vec<String>) {
    if let Err(e) = run_inner(dir, provider, command).await {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

async fn run_inner(
    dir: Option<PathBuf>,
    provider_name: Option<String>,
    command: Vec<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    if command.is_empty() {
        // Fall through to env_cmd behavior
        super::env_cmd::run(dir, provider_name);
        return Ok(());
    }

    let (provider, tool, port) = resolve_provider_and_port(dir, provider_name)?;

    let env_vars = generate_env_vars(&tool, &provider, port);

    let mut cmd = std::process::Command::new(&command[0]);
    cmd.args(&command[1..]);

    for (key, value) in &env_vars {
        cmd.env(key, value);
    }

    let status = cmd.status().map_err(|e| {
        format!("Failed to execute command '{}': {e}", command[0])
    })?;

    std::process::exit(status.code().unwrap_or(1));
}

pub(crate) fn resolve_provider_and_port(
    dir: Option<PathBuf>,
    provider_name: Option<String>,
) -> Result<(pswitch_core::Provider, pswitch_core::Tool, u16), Box<dyn std::error::Error>> {
    let providers_config = ProvidersConfig::load()?;

    let (provider_name, _tool) = if let Some(name) = provider_name {
        let _provider = providers_config.get(&name)?;
        // If provider is specified directly, default tool to Claude
        (name, pswitch_core::Tool::Claude)
    } else {
        // Look up binding for the directory
        let dir = dir.unwrap_or_else(|| std::env::current_dir().unwrap());
        let canonical = pswitch_core::paths::canonicalize_dir(&dir)?;

        let bindings = BindingsConfig::load()?;
        let binding = bindings.get(&canonical).ok_or_else(|| {
            format!(
                "No binding found for {}. Run `pswitch bind <provider>` first.",
                canonical.display()
            )
        })?;

        let provider_name = binding.provider.clone();
        let tool = binding.tool.clone();

        let port = binding.port.ok_or_else(|| {
            "No port assigned to this binding. Start the daemon with `pswitch start` first."
                .to_string()
        })?;

        let provider = providers_config.get(&provider_name)?.clone();
        return Ok((provider, tool, port));
    };

    // When provider is specified directly, we need a port from somewhere
    // Check if there's a binding for the current directory with this provider
    let dir = std::env::current_dir()?;
    let canonical = pswitch_core::paths::canonicalize_dir(&dir)?;
    let bindings = BindingsConfig::load()?;

    if let Some(binding) = bindings.get(&canonical) {
        if binding.provider == provider_name {
            let port = binding.port.ok_or_else(|| {
                "No port assigned to this binding. Start the daemon with `pswitch start` first."
                    .to_string()
            })?;
            let provider = providers_config.get(&provider_name)?.clone();
            return Ok((provider, binding.tool.clone(), port));
        }
    }

    Err("No binding found for the current directory with the specified provider. Run `pswitch bind <provider>` first or start the daemon.".into())
}
