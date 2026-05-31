use pswitch_core::BindingsConfig;

pub fn run() {
    if let Err(e) = run_inner() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run_inner() -> Result<(), Box<dyn std::error::Error>> {
    let bindings = BindingsConfig::load()?;

    if bindings.all().is_empty() {
        println!("No bindings configured.");
        println!("Use `pswitch bind <provider>` to create one.");
        return Ok(());
    }

    // Print header
    println!("{:<50} {:<15} {:<10} {}", "Directory", "Provider", "Tool", "Port");
    println!("{}", "-".repeat(90));

    // Sort by directory path for consistent output
    let mut entries: Vec<_> = bindings.all().iter().collect();
    entries.sort_by_key(|(dir, _)| *dir);

    for (dir, binding) in entries {
        // Truncate long paths for display
        let display_dir = if dir.len() > 48 {
            format!("...{}", &dir[dir.len() - 45..])
        } else {
            dir.clone()
        };

        let port_str = match binding.port {
            Some(p) => p.to_string(),
            None => "-".to_string(),
        };

        println!(
            "{:<50} {:<15} {:<10} {}",
            display_dir, binding.provider, binding.tool, port_str
        );
    }

    Ok(())
}
