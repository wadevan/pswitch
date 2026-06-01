use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

mod commands;

#[derive(Parser)]
#[command(name = "pswitch")]
#[command(about = "Provider switch tool for Claude Code, Codex, and OpenAI-compatible tools")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Clone, ValueEnum)]
pub enum ProviderTypeCli {
    Anthropic,
    #[value(name = "openai-chat")]
    OpenaiChat,
    #[value(name = "openai-responses")]
    OpenaiResponses,
    Gemini,
}

impl From<ProviderTypeCli> for pswitch_core::ProviderType {
    fn from(val: ProviderTypeCli) -> Self {
        match val {
            ProviderTypeCli::Anthropic => pswitch_core::ProviderType::Anthropic,
            ProviderTypeCli::OpenaiChat => pswitch_core::ProviderType::OpenaiChat,
            ProviderTypeCli::OpenaiResponses => pswitch_core::ProviderType::OpenaiResponses,
            ProviderTypeCli::Gemini => pswitch_core::ProviderType::Gemini,
        }
    }
}

#[derive(Subcommand)]
enum Commands {
    /// Add a new provider
    Add {
        /// Name for the provider
        name: String,

        /// Provider type
        #[arg(long = "type", value_enum, default_value = "anthropic")]
        provider_type: ProviderTypeCli,

        /// Base URL for the provider API
        #[arg(long)]
        base_url: String,

        /// API key (stored in config)
        #[arg(long)]
        api_key: Option<String>,

        /// Environment variable name containing the API key
        #[arg(long)]
        api_key_env: Option<String>,

        /// Default model to use
        #[arg(long)]
        model: Option<String>,

        /// Set this provider as the default
        #[arg(long)]
        set_default: bool,

        /// Custom header to include (Key=Value format, repeatable)
        #[arg(long = "header", action = clap::ArgAction::Append)]
        headers: Vec<String>,

        /// AWS profile for sigv4 auth
        #[arg(long)]
        aws_profile: Option<String>,

        /// AWS region for sigv4 auth
        #[arg(long)]
        aws_region: Option<String>,

        /// Model mapping in key=value format (repeatable).
        /// Maps source model names to target model names, e.g.
        /// --model-map claude-sonnet-4-6=deepseek-chat
        #[arg(long = "model-map", action = clap::ArgAction::Append)]
        model_map: Vec<String>,
    },

    /// List configured providers
    List {
        /// Show detailed provider information
        #[arg(short, long)]
        verbose: bool,
    },

    /// Remove a provider
    Remove {
        /// Name of the provider to remove
        name: String,
    },

    /// Set the default provider
    #[command(name = "set-default")]
    SetDefault {
        /// Name of the provider to set as default
        name: String,
    },

    /// Test connectivity to a provider
    Test {
        /// Name of the provider to test
        name: String,
    },

    /// Bind a directory to a provider
    Bind {
        /// Provider name to bind to
        provider: String,

        /// Tool to configure (auto, claude, codex, generic)
        #[arg(long, default_value = "auto")]
        tool: String,

        /// Directory to bind (defaults to current directory)
        #[arg(long)]
        dir: Option<PathBuf>,
    },

    /// Remove a directory binding
    Unbind {
        /// Directory to unbind (defaults to current directory)
        #[arg(long)]
        dir: Option<PathBuf>,
    },

    /// Show which provider is bound to the current directory
    Which,

    /// List all directory bindings
    Bindings,

    /// Execute a command with provider environment variables
    Run {
        /// Directory to resolve binding for
        #[arg(long)]
        dir: Option<PathBuf>,

        /// Provider to use (overrides binding)
        #[arg(long)]
        provider: Option<String>,

        /// Model to use (overrides provider default)
        #[arg(long)]
        model: Option<String>,

        /// Command to execute (omit to print env vars instead)
        #[arg(trailing_var_arg = true)]
        command: Vec<String>,
    },

    /// Print environment variables for the current binding
    Env {
        /// Directory to resolve binding for
        #[arg(long)]
        dir: Option<PathBuf>,

        /// Provider to use (overrides binding)
        #[arg(long)]
        provider: Option<String>,

        /// Model to use (overrides provider default)
        #[arg(long)]
        model: Option<String>,
    },

    /// Start the pswitch daemon
    Start {
        /// Run in foreground (do not daemonize)
        #[arg(long)]
        foreground: bool,
    },

    /// Stop the pswitch daemon
    Stop,

    /// Show daemon status, providers, and bindings
    Status,

    /// Get or set a configuration value
    Config {
        /// Configuration key (e.g. daemon.port_range_start)
        key: String,

        /// New value to set (omit to read current value)
        value: Option<String>,
    },

    /// Generate shell completion script
    Completion {
        /// Shell type
        shell: String,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Add {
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
        } => commands::add::run(
            name,
            provider_type.into(),
            base_url,
            api_key,
            api_key_env,
            model,
            set_default,
            headers,
            aws_profile,
            aws_region,
            model_map,
        ),

        Commands::List { verbose } => commands::list::run(verbose),

        Commands::Remove { name } => commands::remove::run(name),

        Commands::SetDefault { name } => commands::set_default::run(name),

        Commands::Test { name } => commands::test_cmd::run(name).await,

        Commands::Bind {
            provider,
            tool,
            dir,
        } => commands::bind::run(provider, tool, dir),

        Commands::Unbind { dir } => commands::unbind::run(dir),

        Commands::Which => commands::which::run(),

        Commands::Bindings => commands::bindings::run(),

        Commands::Run {
            dir,
            provider,
            model,
            command,
        } => commands::run_cmd::run(dir, provider, model, command).await,

        Commands::Env { dir, provider, model } => commands::env_cmd::run(dir, provider, model).await,

        Commands::Start { foreground } => commands::start::run(foreground).await,

        Commands::Stop => commands::stop::run(),

        Commands::Status => commands::status::run(),

        Commands::Config { key, value } => commands::config_cmd::run(key, value),

        Commands::Completion { shell } => commands::completion::run(shell),
    }
}
