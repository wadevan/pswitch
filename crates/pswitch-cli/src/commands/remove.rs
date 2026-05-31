use pswitch_core::ProvidersConfig;

pub fn run(name: String) {
    if let Err(e) = run_inner(name) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run_inner(name: String) -> Result<(), Box<dyn std::error::Error>> {
    let mut config = ProvidersConfig::load()?;

    // Check if the removed provider is the default
    let was_default = config.default_provider_name() == Some(name.as_str());

    config.remove(&name)?;

    // Clear default if the removed provider was the default
    if was_default {
        config.default = None;
    }

    config.save()?;

    println!("Provider \"{name}\" removed.");
    if was_default {
        println!("Note: The default provider has been cleared. Use `pswitch set-default <name>` to set a new one.");
    }

    Ok(())
}
