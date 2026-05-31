use pswitch_core::BindingsConfig;

pub fn run() {
    if let Err(e) = run_inner() {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run_inner() -> Result<(), Box<dyn std::error::Error>> {
    let cwd = std::env::current_dir()?;
    let canonical = pswitch_core::paths::canonicalize_dir(&cwd)?;

    let bindings = BindingsConfig::load()?;

    match bindings.get(&canonical) {
        Some(binding) => {
            println!(
                "{} -> provider: \"{}\", tool: {}",
                canonical.display(),
                binding.provider,
                binding.tool
            );
            if let Some(port) = binding.port {
                println!("  port: {port}");
            }
        }
        None => {
            println!(
                "No binding found for {}",
                canonical.display()
            );
            println!("Use `pswitch bind <provider>` to create one.");
        }
    }

    Ok(())
}
