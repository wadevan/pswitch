use pswitch_core::ProvidersConfig;

pub fn run(name: String) {
    if let Err(e) = run_inner(name) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run_inner(name: String) -> Result<(), Box<dyn std::error::Error>> {
    let mut config = ProvidersConfig::load()?;

    // Verify the provider exists
    config.get(&name)?;

    config.default = Some(pswitch_core::provider::ProvidersDefault {
        provider: name.clone(),
    });

    config.save()?;

    println!("Default provider set to \"{name}\".");
    Ok(())
}
