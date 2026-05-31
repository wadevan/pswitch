use pswitch_core::ProvidersConfig;

pub fn run(verbose: bool) {
    if let Err(e) = run_inner(verbose) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run_inner(verbose: bool) -> Result<(), Box<dyn std::error::Error>> {
    let config = ProvidersConfig::load()?;

    if config.providers.is_empty() {
        println!("No providers configured.");
        println!("Use `pswitch add <name> --type <type> --base-url <url>` to add one.");
        return Ok(());
    }

    let default_name = config.default_provider_name();

    for (name, provider) in &config.providers {
        let is_default = default_name == Some(name.as_str());
        let default_marker = if is_default { " (default)" } else { "" };

        if verbose {
            println!("{name}{default_marker}:");
            println!("  type:      {:?}", provider.provider_type);
            println!("  base-url:  {}", provider.base_url);
            if let Some(ref model) = provider.default_model {
                println!("  model:     {model}");
            }
            if let Some(ref auth) = provider.auth_type {
                println!("  auth:      {auth:?}");
            }
            if provider.api_key.is_some() {
                println!("  api-key:   (set)");
            }
            if let Some(ref env) = provider.api_key_env {
                println!("  api-key-env: {env}");
            }
            if let Some(ref profile) = provider.aws_profile {
                println!("  aws-profile: {profile}");
            }
            if let Some(ref region) = provider.aws_region {
                println!("  aws-region:  {region}");
            }
            if let Some(ref headers) = provider.headers {
                if !headers.is_empty() {
                    println!("  headers:");
                    for (k, v) in headers {
                        println!("    {k}: {v}");
                    }
                }
            }
            println!();
        } else {
            println!("{name}{default_marker}");
        }
    }

    Ok(())
}
