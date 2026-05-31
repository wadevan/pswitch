use pswitch_core::{ProvidersConfig, ProviderType};

pub async fn run(name: String) {
    if let Err(e) = run_inner(name).await {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

async fn run_inner(name: String) -> Result<(), Box<dyn std::error::Error>> {
    let config = ProvidersConfig::load()?;
    let provider = config.get(&name)?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()?;

    let url = build_test_url(provider);

    let mut request = client.get(&url);

    // Add authentication
    if let Some(key) = pswitch_core::ProvidersConfig::resolve_api_key(provider) {
        match provider.provider_type {
            ProviderType::Anthropic => {
                request = request
                    .header("x-api-key", &key)
                    .header("anthropic-version", "2023-06-01");
            }
            _ => {
                request = request.bearer_auth(&key);
            }
        }
    }

    println!("Testing provider \"{name}\" ({})...", url);

    let response = match request.send().await {
        Ok(r) => r,
        Err(e) => {
            if e.is_connect() {
                println!("FAILED: Could not connect to {url}");
                println!("  {e}");
                return Ok(());
            }
            if e.is_timeout() {
                println!("FAILED: Connection timed out after 10 seconds");
                return Ok(());
            }
            return Err(e.into());
        }
    };

    let status = response.status();
    let body = response.text().await.unwrap_or_default();

    if status.is_success() || status.as_u16() == 401 {
        // 401 means the server is reachable but auth failed — still a connectivity win
        println!("OK: {url} (HTTP {})", status);
        if status.as_u16() == 401 {
            println!("  Note: Authentication was rejected. Check your API key.");
        }
    } else {
        println!("FAILED: HTTP {} — {body}", status);
    }

    Ok(())
}

fn build_test_url(provider: &pswitch_core::Provider) -> String {
    let base = provider.base_url.trim_end_matches('/');
    match provider.provider_type {
        ProviderType::Anthropic => format!("{base}/v1/messages"),
        ProviderType::OpenaiChat => format!("{base}/v1/models"),
        ProviderType::OpenaiResponses => format!("{base}/v1/responses"),
        ProviderType::Gemini => {
            format!("{base}/v1beta/models")
        }
    }
}
