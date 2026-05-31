use std::path::PathBuf;

use pswitch_core::{BindingsConfig, ProvidersConfig, Tool};

pub fn run(provider: String, tool: String, dir: Option<PathBuf>) {
    if let Err(e) = run_inner(provider, tool, dir) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run_inner(
    provider: String,
    tool: String,
    dir: Option<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Verify provider exists
    let providers = ProvidersConfig::load()?;
    providers.get(&provider)?;

    // Parse tool string
    let tool = parse_tool(&tool)?;

    // Canonicalize directory
    let dir = dir.unwrap_or_else(|| std::env::current_dir().unwrap());
    let canonical = pswitch_core::paths::canonicalize_dir(&dir)?;

    let mut bindings = BindingsConfig::load()?;
    bindings.bind(canonical.clone(), provider.clone(), tool.clone());

    bindings.save()?;

    println!(
        "Bound {} to provider \"{provider}\" (tool: {tool})",
        canonical.display()
    );
    Ok(())
}

fn parse_tool(s: &str) -> Result<Tool, Box<dyn std::error::Error>> {
    match s.to_lowercase().as_str() {
        "auto" | "claude" => Ok(Tool::Claude),
        "codex" => Ok(Tool::Codex),
        "generic" => Ok(Tool::Generic),
        other => Err(format!("Unsupported tool: {other}. Supported: auto, claude, codex, generic").into()),
    }
}
