use std::path::PathBuf;

use pswitch_core::BindingsConfig;

pub fn run(dir: Option<PathBuf>) {
    if let Err(e) = run_inner(dir) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run_inner(dir: Option<PathBuf>) -> Result<(), Box<dyn std::error::Error>> {
    let dir = dir.unwrap_or_else(|| std::env::current_dir().unwrap());
    let canonical = pswitch_core::paths::canonicalize_dir(&dir)?;

    let mut bindings = BindingsConfig::load()?;
    let removed = bindings.unbind(&canonical)?;
    bindings.save()?;

    println!(
        "Unbound {} from provider \"{}\" (tool: {})",
        canonical.display(),
        removed.provider,
        removed.tool
    );
    Ok(())
}
