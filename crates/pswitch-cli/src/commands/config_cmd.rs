use pswitch_core::AppConfig;

pub fn run(key: String, value: Option<String>) {
    if let Err(e) = run_inner(key, value) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run_inner(key: String, value: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let mut config = AppConfig::load()?;

    match value {
        Some(val) => {
            set_config_value(&mut config, &key, &val)?;
            config.save()?;
            println!("{key} = {val}");
        }
        None => {
            let current = get_config_value(&config, &key)?;
            println!("{key} = {current}");
        }
    }

    Ok(())
}

fn get_config_value(config: &AppConfig, key: &str) -> Result<String, Box<dyn std::error::Error>> {
    match key {
        "daemon.port_range_start" => Ok(config.daemon.port_range_start.to_string()),
        "daemon.port_range_end" => Ok(config.daemon.port_range_end.to_string()),
        "daemon.log_level" => Ok(config.daemon.log_level.clone()),
        "daemon.auto_start" => Ok(config.daemon.auto_start.to_string()),
        "tools.claude.settings_path" => config
            .tools
            .claude
            .settings_path
            .clone()
            .ok_or_else(|| "tools.claude.settings_path is not set".into()),
        "tools.claude.config_path" => config
            .tools
            .claude
            .config_path
            .clone()
            .ok_or_else(|| "tools.claude.config_path is not set".into()),
        "tools.codex.settings_path" => config
            .tools
            .codex
            .settings_path
            .clone()
            .ok_or_else(|| "tools.codex.settings_path is not set".into()),
        "tools.codex.config_path" => config
            .tools
            .codex
            .config_path
            .clone()
            .ok_or_else(|| "tools.codex.config_path is not set".into()),
        _ => Err(format!("Unknown config key: {key}").into()),
    }
}

fn set_config_value(
    config: &mut AppConfig,
    key: &str,
    value: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    match key {
        "daemon.port_range_start" => {
            config.daemon.port_range_start = value.parse()?;
        }
        "daemon.port_range_end" => {
            config.daemon.port_range_end = value.parse()?;
        }
        "daemon.log_level" => {
            config.daemon.log_level = value.to_string();
        }
        "daemon.auto_start" => {
            config.daemon.auto_start = value.parse()?;
        }
        "tools.claude.settings_path" => {
            config.tools.claude.settings_path = Some(value.to_string());
        }
        "tools.claude.config_path" => {
            config.tools.claude.config_path = Some(value.to_string());
        }
        "tools.codex.settings_path" => {
            config.tools.codex.settings_path = Some(value.to_string());
        }
        "tools.codex.config_path" => {
            config.tools.codex.config_path = Some(value.to_string());
        }
        _ => {
            return Err(format!("Unknown config key: {key}").into());
        }
    }
    Ok(())
}
