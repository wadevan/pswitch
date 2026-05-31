use pswitch_core::{BindingsConfig, ProvidersConfig, daemon};

pub fn run() {
    if let Err(e) = run_inner() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run_inner() -> Result<(), Box<dyn std::error::Error>> {
    // Daemon status
    let running = daemon::is_running()?;
    let pid = daemon::read_pid()?;

    println!("Daemon: {}", if running { "running" } else { "stopped" });
    if let Some(pid) = pid {
        println!("  PID: {pid}");
    }
    println!();

    // Providers
    let providers = ProvidersConfig::load()?;
    let default_name = providers.default_provider_name();

    println!("Providers ({}):", providers.providers.len());
    if providers.providers.is_empty() {
        println!("  (none)");
    } else {
        for (name, provider) in &providers.providers {
            let marker = if default_name == Some(name.as_str()) {
                " *"
            } else {
                ""
            };
            println!("  {name} ({:?}{marker})", provider.provider_type);
        }
    }
    println!();

    // Bindings
    let bindings = BindingsConfig::load()?;

    println!("Bindings ({}):", bindings.all().len());
    if bindings.all().is_empty() {
        println!("  (none)");
    } else {
        let mut entries: Vec<_> = bindings.all().iter().collect();
        entries.sort_by_key(|(dir, _)| *dir);
        for (dir, binding) in entries {
            let port_str = match binding.port {
                Some(p) => format!(":{p}"),
                None => " (no port)".to_string(),
            };
            println!(
                "  {} -> {} [{:?}]{}",
                dir, binding.provider, binding.tool, port_str
            );
        }
    }

    Ok(())
}
