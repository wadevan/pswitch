use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum PswitchError {
    #[error("Configuration file not found: {0}")]
    ConfigNotFound(PathBuf),

    #[error("Failed to parse {path}: {source}")]
    ConfigParseError {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },

    #[error("Failed to serialize config: {0}")]
    ConfigSerializeError(#[from] toml::ser::Error),

    #[error("Provider \"{0}\" not found. Run `pswitch list` to see available providers.")]
    ProviderNotFound(String),

    #[error("Provider \"{0}\" already exists. Use a different name or remove it first.")]
    ProviderAlreadyExists(String),

    #[error("Provider test failed for \"{name}\": HTTP {status} — {body}")]
    ProviderTestFailed {
        name: String,
        status: u16,
        body: String,
    },

    #[error(
        "No binding found for directory {0}. Run `pswitch bind <provider> --dir {0}` first."
    )]
    NoBindingForDir(PathBuf),

    #[error(
        "No default provider configured. Run `pswitch set-default <name>` or add a provider with `--set-default`."
    )]
    NoDefaultProvider,

    #[error("pswitch daemon is not running. Run `pswitch start` first.")]
    DaemonNotRunning,

    #[error(
        "pswitch daemon is already running (PID {pid}). Run `pswitch stop` first or use `pswitch status`."
    )]
    DaemonAlreadyRunning { pid: u32 },

    #[error(
        "Port {0} is unavailable. Try `pswitch stop && pswitch start` or change port_range_start in ~/.pswitch/config.toml."
    )]
    PortUnavailable(u16),

    #[error("Tool \"{0}\" is not supported. Supported tools: claude, codex, generic.")]
    ToolNotSupported(String),

    #[error("Failed to execute command: {0}")]
    ExecFailed(std::io::Error),

    #[error("{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, PswitchError>;
