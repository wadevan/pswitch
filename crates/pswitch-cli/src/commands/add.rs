use std::collections::HashMap;

use pswitch_core::{AuthType, Provider, ProviderType, ProvidersConfig};

pub fn run(
    name: String,
    provider_type: ProviderType,
    base_url: String,
    api_key: Option<String>,
    api_key_env: Option<String>,
    model: Option<String>,
    set_default: bool,
    headers: Vec<String>,
    aws_profile: Option<String>,
    aws_region: Option<String>,
    model_map: Vec<String>,
) {
    if let Err(e) = run_inner(
        name,
        provider_type,
        base_url,
        api_key,
        api_key_env,
        model,
        set_default,
        headers,
        aws_profile,
        aws_region,
        model_map,
    ) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run_inner(
    name: String,
    provider_type: ProviderType,
    base_url: String,
    api_key: Option<String>,
    api_key_env: Option<String>,
    model: Option<String>,
    set_default: bool,
    headers: Vec<String>,
    aws_profile: Option<String>,
    aws_region: Option<String>,
    model_map: Vec<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut config = ProvidersConfig::load()?;

    let parsed_headers = if headers.is_empty() {
        None
    } else {
        let mut map = HashMap::new();
        for h in &headers {
            let parts: Vec<&str> = h.splitn(2, '=').collect();
            if parts.len() != 2 {
                return Err(format!("Invalid header format: {h}. Expected Key=Value").into());
            }
            map.insert(parts[0].to_string(), parts[1].to_string());
        }
        Some(map)
    };

    let auth_type = if aws_profile.is_some() || aws_region.is_some() {
        Some(AuthType::AwsSigv4)
    } else if api_key.is_some() || api_key_env.is_some() {
        None // defaults to Bearer
    } else {
        Some(AuthType::None)
    };

    let parsed_model_map = if model_map.is_empty() {
        None
    } else {
        let mut map = HashMap::new();
        for m in &model_map {
            let parts: Vec<&str> = m.splitn(2, '=').collect();
            if parts.len() != 2 {
                return Err(format!("Invalid model-map format: {m}. Expected Key=Value").into());
            }
            map.insert(parts[0].to_string(), parts[1].to_string());
        }
        Some(map)
    };

    let provider = Provider {
        provider_type,
        base_url,
        api_key,
        api_key_env,
        auth_type,
        default_model: model,
        headers: parsed_headers,
        aws_profile,
        aws_region,
        model_map: parsed_model_map,
    };

    config.add(name.clone(), provider)?;

    if set_default {
        config.default = Some(pswitch_core::provider::ProvidersDefault {
            provider: name.clone(),
        });
    }

    config.save()?;

    let default_marker = if set_default { " (default)" } else { "" };
    println!("Provider \"{name}\" added successfully{default_marker}.");
    Ok(())
}
