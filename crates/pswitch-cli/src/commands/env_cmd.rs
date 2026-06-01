use std::path::PathBuf;

use pswitch_core::{generate_env_vars, format_exports};

pub async fn run(dir: Option<PathBuf>, provider: Option<String>, model: Option<String>) {
    if let Err(e) = run_inner(dir, provider, model).await {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

async fn run_inner(
    dir: Option<PathBuf>,
    provider_name: Option<String>,
    model: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (provider, tool, port) = super::run_cmd::resolve_provider_and_port(dir, provider_name).await?;

    let env_vars = generate_env_vars(&tool, &provider, port, model.as_deref());
    println!("{}", format_exports(&env_vars));

    Ok(())
}
