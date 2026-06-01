use std::collections::HashMap;

use crate::binding::Tool;
use crate::provider::{AuthType, Provider};

/// Generate environment variables for a given tool/provider/port combination.
///
/// If `model_override` is provided, it takes precedence over the provider's
/// `default_model`.
pub fn generate_env_vars(
    tool: &Tool,
    provider: &Provider,
    port: u16,
    model_override: Option<&str>,
) -> HashMap<String, String> {
    let base = format!("http://127.0.0.1:{port}");

    match tool {
        Tool::Claude => {
            let mut vars = HashMap::new();

            // Check for Bedrock (AWS SigV4) auth type
            let is_bedrock = provider
                .auth_type
                .as_ref()
                .map_or(false, |at| at == &AuthType::AwsSigv4);

            if is_bedrock {
                vars.insert("CLAUDE_CODE_USE_BEDROCK".to_string(), "1".to_string());
                vars.insert("ANTHROPIC_BASE_URL".to_string(), base);
                vars.insert(
                    "AWS_PROFILE".to_string(),
                    provider.aws_profile.clone().unwrap_or_default(),
                );
                vars.insert(
                    "AWS_REGION".to_string(),
                    provider.aws_region.clone().unwrap_or_default(),
                );
            } else {
                vars.insert("ANTHROPIC_BASE_URL".to_string(), base);
                vars.insert("ANTHROPIC_API_KEY".to_string(), "pswitch".to_string());
                vars.insert("ANTHROPIC_AUTH_TOKEN".to_string(), "pswitch".to_string());
            }

            let model = model_override
                .map(|m| m.to_string())
                .or_else(|| provider.default_model.clone());
            if let Some(model) = model {
                vars.insert("ANTHROPIC_MODEL".to_string(), model);
            }
            vars
        }
        Tool::Codex => {
            let mut vars = HashMap::new();
            vars.insert("OPENAI_BASE_URL".to_string(), base);
            vars.insert("OPENAI_API_KEY".to_string(), "pswitch".to_string());
            let model = model_override
                .map(|m| m.to_string())
                .or_else(|| provider.default_model.clone());
            if let Some(model) = model {
                vars.insert("CODEX_MODEL".to_string(), model);
            }
            vars
        }
        Tool::Generic => {
            let mut vars = HashMap::new();
            vars.insert("OPENAI_BASE_URL".to_string(), base);
            vars.insert("OPENAI_API_KEY".to_string(), "pswitch".to_string());
            vars
        }
    }
}

/// Format environment variables as `export KEY="value"` lines, sorted by key.
pub fn format_exports(vars: &HashMap<String, String>) -> String {
    let mut keys: Vec<&String> = vars.keys().collect();
    keys.sort();
    keys.iter()
        .map(|k| format!("export {}=\"{}\"", k, vars[*k]))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::ProviderType;

    fn sample_provider_with_model(model: Option<&str>) -> Provider {
        Provider {
            provider_type: ProviderType::Anthropic,
            base_url: "https://api.anthropic.com".to_string(),
            api_key: Some("sk-test".to_string()),
            api_key_env: None,
            auth_type: None,
            default_model: model.map(|m| m.to_string()),
            headers: None,
            aws_profile: None,
            aws_region: None,
            model_map: None,
        }
    }

    #[test]
    fn claude_env_vars() {
        let provider = sample_provider_with_model(Some("claude-sonnet-4-20250514"));
        let vars = generate_env_vars(&Tool::Claude, &provider, 18001, None);
        assert_eq!(vars.get("ANTHROPIC_BASE_URL").unwrap(), "http://127.0.0.1:18001");
        assert_eq!(vars.get("ANTHROPIC_API_KEY").unwrap(), "pswitch");
        assert_eq!(vars.get("ANTHROPIC_AUTH_TOKEN").unwrap(), "pswitch");
        assert_eq!(vars.get("ANTHROPIC_MODEL").unwrap(), "claude-sonnet-4-20250514");
        assert_eq!(vars.len(), 4);
    }

    #[test]
    fn claude_no_model() {
        let provider = sample_provider_with_model(None);
        let vars = generate_env_vars(&Tool::Claude, &provider, 18001, None);
        assert!(vars.get("ANTHROPIC_MODEL").is_none());
        assert_eq!(vars.len(), 3);
    }

    #[test]
    fn codex_env_vars() {
        let provider = sample_provider_with_model(Some("gpt-4o"));
        let vars = generate_env_vars(&Tool::Codex, &provider, 18002, None);
        assert_eq!(vars.get("OPENAI_BASE_URL").unwrap(), "http://127.0.0.1:18002");
        assert_eq!(vars.get("OPENAI_API_KEY").unwrap(), "pswitch");
        assert_eq!(vars.get("CODEX_MODEL").unwrap(), "gpt-4o");
        assert_eq!(vars.len(), 3);
    }

    #[test]
    fn generic_env_vars() {
        let provider = sample_provider_with_model(Some("should-be-ignored"));
        let vars = generate_env_vars(&Tool::Generic, &provider, 18003, None);
        assert_eq!(vars.get("OPENAI_BASE_URL").unwrap(), "http://127.0.0.1:18003");
        assert_eq!(vars.get("OPENAI_API_KEY").unwrap(), "pswitch");
        assert_eq!(vars.len(), 2);
    }

    #[test]
    fn format_exports_sorted() {
        let mut vars = HashMap::new();
        vars.insert("B_VAR".to_string(), "hello".to_string());
        vars.insert("A_VAR".to_string(), "world".to_string());
        vars.insert("C_VAR".to_string(), "test".to_string());

        let output = format_exports(&vars);
        assert_eq!(
            output,
            "export A_VAR=\"world\"\nexport B_VAR=\"hello\"\nexport C_VAR=\"test\""
        );
    }

    #[test]
    fn claude_bedrock_env_vars() {
        let provider = Provider {
            provider_type: ProviderType::Anthropic,
            base_url: "https://bedrock-runtime.us-east-1.amazonaws.com".to_string(),
            api_key: None,
            api_key_env: None,
            auth_type: Some(AuthType::AwsSigv4),
            default_model: Some("anthropic.claude-sonnet-4-20250514-v1:0".to_string()),
            headers: None,
            aws_profile: Some("my-profile".to_string()),
            aws_region: Some("us-east-1".to_string()),
            model_map: None,
        };
        let vars = generate_env_vars(&Tool::Claude, &provider, 18004, None);

        assert_eq!(vars.get("CLAUDE_CODE_USE_BEDROCK").unwrap(), "1");
        assert_eq!(vars.get("ANTHROPIC_BASE_URL").unwrap(), "http://127.0.0.1:18004");
        assert_eq!(vars.get("AWS_PROFILE").unwrap(), "my-profile");
        assert_eq!(vars.get("AWS_REGION").unwrap(), "us-east-1");
        assert_eq!(
            vars.get("ANTHROPIC_MODEL").unwrap(),
            "anthropic.claude-sonnet-4-20250514-v1:0"
        );
        // Bedrock mode should NOT set API key vars
        assert!(vars.get("ANTHROPIC_API_KEY").is_none());
        assert!(vars.get("ANTHROPIC_AUTH_TOKEN").is_none());
        assert_eq!(vars.len(), 5);
    }

    #[test]
    fn claude_bedrock_no_aws_fields() {
        let provider = Provider {
            provider_type: ProviderType::Anthropic,
            base_url: "https://bedrock-runtime.us-east-1.amazonaws.com".to_string(),
            api_key: None,
            api_key_env: None,
            auth_type: Some(AuthType::AwsSigv4),
            default_model: None,
            headers: None,
            aws_profile: None,
            aws_region: None,
            model_map: None,
        };
        let vars = generate_env_vars(&Tool::Claude, &provider, 18005, None);

        assert_eq!(vars.get("CLAUDE_CODE_USE_BEDROCK").unwrap(), "1");
        // Falls back to empty string when profile/region are not set
        assert_eq!(vars.get("AWS_PROFILE").unwrap(), "");
        assert_eq!(vars.get("AWS_REGION").unwrap(), "");
        assert_eq!(vars.len(), 4);
    }

    #[test]
    fn claude_model_override() {
        let provider = sample_provider_with_model(Some("claude-sonnet-4-6"));
        // Override takes precedence over provider default_model
        let vars = generate_env_vars(&Tool::Claude, &provider, 18001, Some("claude-opus-4-8"));
        assert_eq!(vars.get("ANTHROPIC_MODEL").unwrap(), "claude-opus-4-8");
    }

    #[test]
    fn codex_model_override() {
        let provider = sample_provider_with_model(None);
        // No default model, but override provides one
        let vars = generate_env_vars(&Tool::Codex, &provider, 18002, Some("gpt-5.5"));
        assert_eq!(vars.get("CODEX_MODEL").unwrap(), "gpt-5.5");
    }
}
