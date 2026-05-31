# pswitch — Provider Switch Tool Design

**Date:** 2026-05-31
**Status:** Draft
**Target tools:** Claude Code, Codex, Generic OpenAI-compatible

## 1. Problem Statement

AI coding CLI tools (Claude Code, Codex) read provider configuration from a single global config file. This makes it impossible to use different API providers simultaneously in different project directories — e.g., DeepSeek for project A and Anthropic for project B, running in parallel in separate terminals.

pswitch solves this by providing a local proxy daemon that routes requests to different providers based on per-directory bindings. Users run `pswitch run --dir ~/project-a -- claude` and the tool connects through a unique proxy port that forwards to the correct provider.

## 2. Architecture

```
┌─────────────────────────────────────────────────────┐
│                    pswitch daemon                     │
│                  (background process)                 │
│                                                      │
│  ┌──────────────┐  ┌──────────────┐  ┌───────────┐  │
│  │ Proxy Port   │  │ Proxy Port   │  │ Proxy Port│  │
│  │  18001       │  │  18002       │  │  18003    │  │
│  │              │  │              │  │           │  │
│  │  Provider A  │  │  Provider B  │  │ Provider C│  │
│  │  (Anthropic) │  │  (DeepSeek)  │  │ (OpenRouter)│
│  └──────┬───────┘  └──────┬───────┘  └─────┬─────┘  │
│         │                 │                │         │
│  ┌──────▼─────────────────▼────────────────▼──────┐  │
│  │            Proxy Router / Config Manager        │  │
│  │  - Load ~/.pswitch/providers.toml               │  │
│  │  - Load ~/.pswitch/bindings.toml                │  │
│  │  - Assign ports per binding                     │  │
│  │  - Hot-reload on file changes                   │  │
│  └─────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────┘

Terminal 1:  pswitch run --dir ~/project-a -- claude
             → ANTHROPIC_BASE_URL=http://127.0.0.1:18001
             → Proxy forwards to api.anthropic.com

Terminal 2:  pswitch run --dir ~/project-b -- claude
             → ANTHROPIC_BASE_URL=http://127.0.0.1:18002
             → Proxy forwards to api.deepseek.com/anthropic

Terminal 3:  pswitch run --dir ~/project-c -- codex
             → OPENAI_BASE_URL=http://127.0.0.1:18003
             → Proxy forwards to openrouter.ai/api/v1
```

### Key Design Decisions

1. **No global config modification** — Provider isolation is achieved through per-process env vars (`ANTHROPIC_BASE_URL`, `OPENAI_API_KEY`, etc.), not by rewriting tool config files. This enables true parallel work.

2. **No protocol translation** — The proxy is a pure HTTP reverse proxy that forwards requests without inspecting or transforming the body. Providers must speak the protocol the tool expects (Anthropic Messages API for Claude Code, OpenAI Responses API for Codex).

3. **Per-binding proxy ports** — Each directory binding gets a unique localhost port. The `pswitch run` command sets env vars pointing to the correct port.

4. **TOML for all config** — All pswitch configuration uses TOML for consistency. Tool-specific config files (JSON for Claude Code, TOML for Codex) are only read for auto-detection, never written.

5. **Daemon lifecycle** — A background daemon manages proxy ports. `pswitch run` auto-starts the daemon if not running. Bindings persist across daemon restarts.

## 3. CLI Interface

```
pswitch <command> [options]

# Provider management
pswitch add <name> --type <type> --base-url <url> --api-key <key> [--model <model>] [--set-default]
pswitch list [--verbose]
pswitch remove <name>
pswitch set-default <name>
pswitch test <name>

# Directory binding
pswitch bind <provider-name> [--tool claude|codex|auto] [--dir <path>]
pswitch unbind [--dir <path>]
pswitch which
pswitch bindings

# Execution
pswitch run [--dir <path>] [--provider <name>] [-- <command>]
pswitch env [--dir <path>] [--provider <name>]

# Daemon
pswitch start [--foreground]
pswitch stop
pswitch status

# Utility
pswitch config <key> [value]
pswitch completion <shell>
pswitch version
```

### Command Details

**`pswitch add`** — Registers a new provider. Options:
- `--type`: `anthropic` | `openai-chat` | `openai-responses` | `gemini` (default: auto-detect from base_url)
- `--base-url` (required): Provider API endpoint
- `--api-key`: API key (can also be set via env var, see below)
- `--api-key-env`: Name of env var holding the API key (e.g., `DEEPSEEK_API_KEY`)
- `--model`: Default model to use
- `--set-default`: Set as default provider
- `--header`: Additional HTTP headers (repeatable, format: `key=value`)
- `--aws-profile`: AWS profile name (for Bedrock)
- `--aws-region`: AWS region (for Bedrock)

**`pswitch bind`** — Maps a directory to a provider for a specific tool. Options:
- `--tool`: Which tool config to generate env vars for. `auto` detects from the command in `pswitch run`.
- `--dir`: Directory path (default: current working directory)
- If `--dir` is already bound, the binding is updated (provider and/or tool changed).

**`pswitch run`** — The primary execution command. Behavior:
1. Look up the binding for `--dir` (or CWD)
2. Resolve the provider from the binding
3. Ensure the daemon is running (auto-start if needed)
4. Set tool-appropriate env vars:
   - Claude Code: `ANTHROPIC_BASE_URL`, `ANTHROPIC_AUTH_TOKEN` or `ANTHROPIC_API_KEY`, model env vars
   - Codex: `OPENAI_BASE_URL`, `OPENAI_API_KEY`, model env vars
   - Generic: `OPENAI_BASE_URL`, `OPENAI_API_KEY`
5. `exec` the command (replaces the pswitch process)

If `--provider <name>` is given, it overrides the binding's provider (one-off override without changing the binding).

If no command is given after `--`, prints the resolved env vars (equivalent to `pswitch env`).

**`pswitch env`** — Outputs shell-compatible env var exports. Example output:
```bash
export ANTHROPIC_BASE_URL="http://127.0.0.1:18001"
export ANTHROPIC_AUTH_TOKEN="sk-ant-xxx"
export ANTHROPIC_API_KEY="sk-ant-xxx"
export ANTHROPIC_MODEL="claude-sonnet-4-6"
```
Usage: `eval $(pswitch env --dir ~/project-a)`

**`pswitch start`** — Starts the daemon process. Options:
- `--foreground`: Run in foreground (for debugging)
- Default: daemonize (fork into background, write PID to `~/.pswitch/daemon.pid`)
- Reads providers and bindings, assigns ports, starts proxy listeners
- Writes port assignments to `~/.pswitch/bindings.toml`

**`pswitch stop`** — Graceful shutdown:
- Sends SIGTERM to daemon
- Daemon closes all proxy listeners
- Removes PID file
- Running tool processes are unaffected (their HTTP connections may fail if they retry)

**`pswitch status`** — Shows:
- Daemon status (running/stopped, PID, uptime)
- Active providers with their ports
- All bindings with directory, provider, tool, port

## 4. Data Models

### providers.toml

```toml
# ~/.pswitch/providers.toml

[providers.anthropic-official]
type = "anthropic"
base_url = "https://api.anthropic.com"
api_key = "sk-ant-xxx"
# Optional:
# api_key_env = "ANTHROPIC_API_KEY"    # Read key from env var instead
# default_model = "claude-sonnet-4-6"
# headers = { "anthropic-version" = "2023-06-01" }

[providers.deepseek]
type = "anthropic"
base_url = "https://api.deepseek.com/anthropic"
api_key = "sk-xxx"

[providers.openrouter]
type = "anthropic"
base_url = "https://openrouter.ai/api/v1"
api_key = "sk-or-xxx"

[providers.local-ollama]
type = "openai-chat"
base_url = "http://localhost:11434/v1"
# No api_key needed for local providers

[providers.bedrock]
type = "anthropic"
base_url = "https://bedrock-runtime.us-east-1.amazonaws.com"
auth_type = "aws_sigv4"
aws_profile = "default"
aws_region = "us-east-1"

[default]
provider = "anthropic-official"
```

**Provider fields:**

| Field | Required | Description |
|-------|----------|-------------|
| `type` | yes | Protocol: `anthropic`, `openai-chat`, `openai-responses`, `gemini` |
| `base_url` | yes | Upstream API endpoint URL |
| `api_key` | no* | API key string. Mutually exclusive with `api_key_env`. |
| `api_key_env` | no* | Env var name to read API key from at runtime. |
| `auth_type` | no | `bearer` (default), `api_key`, `aws_sigv4` |
| `default_model` | no | Default model string for this provider |
| `headers` | no | Additional HTTP headers to include in upstream requests |
| `aws_profile` | no | AWS credential profile (only with `auth_type = "aws_sigv4"`) |
| `aws_region` | no | AWS region (only with `auth_type = "aws_sigv4"`) |

\* At least one of `api_key` or `api_key_env` must be set, unless the provider requires no auth (like local Ollama).

### bindings.toml

```toml
# ~/.pswitch/bindings.toml

[binding."/Users/wade/github/project-a"]
provider = "deepseek"
tool = "claude"
port = 18001

[binding."/Users/wade/github/project-b"]
provider = "anthropic-official"
tool = "claude"
port = 18002

[binding."/Users/wade/github/project-c"]
provider = "openrouter"
tool = "codex"
port = 18003
```

**Binding fields:**

| Field | Description |
|-------|-------------|
| `provider` | Name of the provider from providers.toml |
| `tool` | Target tool: `claude`, `codex`, `generic` |
| `port` | Assigned proxy port (auto-managed by daemon) |

Directory paths are canonicalized (resolved symlinks, no trailing slash) before being used as keys.

### config.toml

```toml
# ~/.pswitch/config.toml

[daemon]
port_range_start = 18000
port_range_end = 18999
log_level = "info"           # trace | debug | info | warn | error
auto_start = true            # Auto-start daemon on pswitch run/env

[tools.claude]
# Auto-detected if not set:
# settings_path = "~/.claude/settings.json"

[tools.codex]
# Auto-detected if not set:
# config_path = "~/.codex/config.toml"
```

## 5. Proxy Behavior

### Request Flow

```
Tool (Claude Code)
  → HTTP POST http://127.0.0.1:18001/v1/messages
  → Headers: x-api-key: <injected>, anthropic-version: 2023-06-01, content-type: application/json
  → Body: { "model": "claude-sonnet-4-6", "messages": [...], ... }

Proxy (port 18001)
  → Lookup provider for port 18001 → "deepseek"
  → Read provider config: base_url = "https://api.deepseek.com/anthropic", api_key = "sk-xxx"
  → Rewrite request:
      URL: https://api.deepseek.com/anthropic/v1/messages
      Headers: authorization: Bearer sk-xxx (replacing the original auth header)
  → Forward to upstream

Provider (DeepSeek)
  → Process request
  → Stream response back

Proxy
  → Stream response back to tool (no body modification)
```

### Auth Header Injection

The proxy injects auth headers based on the provider's `type` and `auth_type`:

| Provider type | Auth type | Header injected |
|---------------|-----------|-----------------|
| `anthropic` | `bearer` | `Authorization: Bearer <api_key>` |
| `anthropic` | `api_key` | `x-api-key: <api_key>` |
| `openai-chat` / `openai-responses` | `bearer` | `Authorization: Bearer <api_key>` |
| `anthropic` | `aws_sigv4` | AWS SigV4 signed headers |
| (any) | (none) | No auth headers |

When the tool sends its own auth headers (e.g., Claude Code sets `x-api-key` from `ANTHROPIC_API_KEY`), the proxy **replaces** them with the provider's configured credentials. The tool's auth headers are used only to reach the proxy (and can be dummy values).

### Streaming

All responses are streamed (chunked transfer encoding) without buffering. The proxy reads the upstream response body as a stream and pipes it to the client connection.

### Health Endpoint

Each proxy port responds to `GET /pswitch-health` with:
```json
{ "status": "ok", "provider": "deepseek", "port": 18001 }
```

## 6. Tool-Specific Env Var Generation

### Claude Code

When `tool = "claude"`, `pswitch run` / `pswitch env` sets:

```bash
export ANTHROPIC_BASE_URL="http://127.0.0.1:<port>"
export ANTHROPIC_API_KEY="pswitch"                    # Dummy value, proxy replaces it
export ANTHROPIC_AUTH_TOKEN="pswitch"                 # Dummy value, proxy replaces it
```

If the provider has a `default_model`:
```bash
export ANTHROPIC_MODEL="<model>"
```

For Bedrock providers:
```bash
export CLAUDE_CODE_USE_BEDROCK="1"
export ANTHROPIC_BASE_URL="http://127.0.0.1:<port>"
export AWS_PROFILE="<profile>"
export AWS_REGION="<region>"
```

### Codex

When `tool = "codex"`, `pswitch run` / `pswitch env` sets:

```bash
export OPENAI_BASE_URL="http://127.0.0.1:<port>"
export OPENAI_API_KEY="pswitch"                       # Dummy value, proxy replaces it
```

If the provider has a `default_model`:
```bash
export CODEX_MODEL="<model>"                          # If codex supports this env var
```

### Generic OpenAI-Compatible

When `tool = "generic"`:

```bash
export OPENAI_BASE_URL="http://127.0.0.1:<port>"
export OPENAI_API_KEY="pswitch"
```

## 7. Daemon Lifecycle

### Starting

1. Check PID file (`~/.pswitch/daemon.pid`) — if daemon already running, report status and exit
2. Load config from `~/.pswitch/config.toml` (or defaults)
3. Load providers from `~/.pswitch/providers.toml`
4. Load bindings from `~/.pswitch/bindings.toml`
5. For each binding, assign a port from the configured range (persisted in bindings.toml)
6. Start a proxy listener on each assigned port
7. Write PID to `~/.pswitch/daemon.pid`
8. If `--foreground`: log to stderr. Otherwise: double-fork, log to `~/.pswitch/daemon.log`

### Hot Reload

The daemon watches `~/.pswitch/providers.toml` and `~/.pswitch/bindings.toml` for changes:
- New provider added → available for binding
- Provider removed → if bound, warn but keep proxy running (next request will fail with clear error)
- New binding added → assign port, start proxy listener
- Binding removed → stop proxy listener, free port
- Binding provider changed → update proxy routing

File watching uses the `notify` crate with debounced events.

### Stopping

1. SIGTERM received
2. Stop all proxy listeners (drain in-flight requests, timeout after 5s)
3. Remove PID file
4. Exit 0

### Crash Recovery

If the daemon crashes:
- PID file may be stale
- `pswitch start` checks if PID is alive, removes stale PID file, starts fresh
- Bindings and port assignments are persisted in `bindings.toml`, so they survive restarts
- On restart, the daemon re-binds the same ports (if available) or assigns new ones

## 8. Rust Project Structure

```
pswitch/
├── Cargo.toml                      # Workspace root
├── Cargo.lock
├── package.json                    # npm wrapper for bun/npm install
├── README.md
├── LICENSE
├── .github/
│   └── workflows/
│       ├── ci.yml
│       └── release.yml
│
├── crates/
│   ├── pswitch-cli/                # Binary — CLI entrypoint
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── main.rs             # clap app, command dispatch
│   │       └── commands/
│   │           ├── mod.rs
│   │           ├── add.rs          # pswitch add
│   │           ├── list.rs         # pswitch list
│   │           ├── remove.rs       # pswitch remove
│   │           ├── set_default.rs  # pswitch set-default
│   │           ├── test.rs         # pswitch test
│   │           ├── bind.rs         # pswitch bind
│   │           ├── unbind.rs       # pswitch unbind
│   │           ├── which.rs        # pswitch which
│   │           ├── bindings.rs     # pswitch bindings
│   │           ├── run.rs          # pswitch run
│   │           ├── env.rs          # pswitch env
│   │           ├── start.rs        # pswitch start
│   │           ├── stop.rs         # pswitch stop
│   │           ├── status.rs       # pswitch status
│   │           ├── config_cmd.rs   # pswitch config
│   │           └── completion.rs   # pswitch completion
│   │
│   ├── pswitch-core/               # Library — business logic
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── config.rs           # Config file loading/saving
│   │       ├── provider.rs         # Provider model + CRUD
│   │       ├── binding.rs          # Binding model + CRUD
│   │       ├── proxy.rs            # Proxy port assignment
│   │       ├── daemon.rs           # Daemon lifecycle management
│   │       ├── run.rs              # Run/env env var generation
│   │       ├── inject.rs           # Tool-specific env var logic
│   │       └── error.rs            # Error types
│   │
│   └── pswitch-proxy/              # Binary — daemon/proxy server
│       ├── Cargo.toml
│       └── src/
│           ├── main.rs             # Daemon entrypoint
│           ├── router.rs           # Request routing to upstream
│           ├── health.rs           # Health check handler
│           └── watcher.rs          # File watcher for hot reload
│
└── npm/                            # npm package distribution
    ├── package.json                # "pswitch" on npmjs
    └── bin/
        └── pswitch.js              # Platform detection + spawn binary
```

### Key Dependencies

| Crate | Purpose | Version |
|-------|---------|---------|
| `clap` | CLI argument parsing (derive) | 4.x |
| `tokio` | Async runtime | 1.x |
| `hyper` | HTTP proxy server | 1.x |
| `hyper-util` | Hyper server/client utilities | 0.1 |
| `http-body-util` | Streaming body utilities | 0.1 |
| `reqwest` | HTTP client (for `pswitch test`) | 0.12 |
| `toml` | TOML serialization | 0.8 |
| `serde` / `serde_json` | Serialization | 1.x |
| `dirs` | Home directory resolution | 5.x |
| `uuid` | Unique identifiers | 1.x |
| `notify` | File system watching | 6.x |
| `tracing` | Structured logging | 0.1 |
| `tracing-subscriber` | Log output formatting | 0.3 |
| `rcgen` | TLS cert generation (optional, for HTTPS proxy) | 0.13 |
| `shell-words` | Shell command parsing | 1.x |
| `nix` | Unix daemonization (fork, setsid) | 0.29 |

### Build Profiles

```toml
[profile.release]
opt-level = "s"          # Optimize for size
lto = "thin"
codegen-units = 1
strip = "symbols"
```

## 9. Distribution

### cargo (crates.io)

Published as `pswitch` on crates.io. Users install with:
```bash
cargo install pswitch
```

The `pswitch-cli` crate (binary) is the only user-facing binary. The `pswitch start` command spawns `pswitch-proxy` as a child process for the daemon mode. Both binaries are shipped together via cargo and npm.

### npm (npmjs)

Published as `pswitch` on npmjs. Users install with:
```bash
bun install -g pswitch
# or
npm install -g pswitch
```

The npm package follows the Codex distribution pattern:
- Main package `pswitch` with `bin/pswitch.js` entry point
- Platform-specific optional dependencies (`pswitch-darwin-arm64`, `pswitch-darwin-x64`, `pswitch-linux-arm64`, `pswitch-linux-x64`, `pswitch-win32-x64`, `pswitch-win32-arm64`)
- `bin/pswitch.js` detects OS + architecture and spawns the correct binary
- Forwards signals (SIGINT, SIGTERM) and mirrors exit codes
- Sets `PSWITCH_MANAGED_BY_NPM` or `PSWITCH_MANAGED_BY_BUN` env var

### Binary Releases

GitHub Releases with pre-built binaries for all platforms, generated by `cargo-dist`:
- `pswitch-aarch64-apple-darwin.tar.gz`
- `pswitch-x86_64-apple-darwin.tar.gz`
- `pswitch-aarch64-unknown-linux-musl.tar.gz`
- `pswitch-x86_64-unknown-linux-musl.tar.gz`
- `pswitch-x86_64-pc-windows-msvc.zip`
- `pswitch-aarch64-pc-windows-msvc.zip`

## 10. Error Handling

### Error Types

```rust
enum PswitchError {
    ConfigNotFound(PathBuf),
    ConfigParseError { path: PathBuf, source: toml::de::Error },
    ProviderNotFound(String),
    ProviderAlreadyExists(String),
    ProviderTestFailed { name: String, status: u16, body: String },
    BindingNotFound(PathBuf),
    BindingAlreadyExists(PathBuf),
    DaemonNotRunning,
    DaemonAlreadyRunning { pid: u32 },
    PortUnavailable(u16),
    NoDefaultProvider,
    NoBindingForDir(PathBuf),
    ToolNotSupported(String),
    ExecFailed(std::io::Error),
    Io(std::io::Error),
}
```

### Error Messages

All errors render as actionable messages:

| Error | Message |
|-------|---------|
| `DaemonNotRunning` | `pswitch daemon is not running. Run "pswitch start" first.` |
| `ProviderNotFound("deepseek")` | `Provider "deepseek" not found. Run "pswitch list" to see available providers.` |
| `PortUnavailable(18001)` | `Port 18001 is in use. Try "pswitch stop && pswitch start" or change port_range_start in ~/.pswitch/config.toml.` |
| `NoBindingForDir("/foo")` | `No provider bound for /foo. Run "pswitch bind <provider> --dir /foo" first.` |
| `ConfigParseError` | `Failed to parse ~/.pswitch/providers.toml: <details>. Check TOML syntax.` |

## 11. Testing Strategy

### Unit Tests (~30 tests, in pswitch-core)

- Config file parse/serialize roundtrip (TOML)
- Provider CRUD operations (add, remove, list, set-default)
- Binding CRUD operations (bind, unbind, which)
- Port allocation (sequential, reuse freed ports, range exhausted)
- Env var generation per tool type (Claude, Codex, Generic)
- Default provider resolution (explicit default → first provider → error)
- Path canonicalization (symlinks, trailing slashes, relative paths)

### Integration Tests (~15 tests, in pswitch-proxy)

- Start proxy → send HTTP request → verify it reaches upstream
- Auth header injection (Bearer, x-api-key, AWS SigV4)
- Streaming response passthrough (chunked transfer)
- Health endpoint (`/pswitch-health`)
- Multiple proxy ports simultaneously
- Hot reload (modify providers.toml → verify proxy picks up changes)
- Upstream timeout handling
- Upstream error forwarding (5xx, 4xx)

### End-to-End Tests (~10 tests, in pswitch-cli)

- Full flow: `add` → `bind` → `start` → `run` → verify env vars
- `pswitch env` output format validation
- `pswitch run --provider <override>` one-off override
- Daemon auto-start on `pswitch run`
- Daemon stop and restart with preserved bindings
- `pswitch status` output validation

### Test Infrastructure

- `wiremock` crate for mock HTTP upstream servers
- `tempfile` crate for temporary config directories
- `assert_cmd` crate for CLI testing
- No real API calls in CI

## 12. Future Considerations (Out of Scope for V1)

These are explicitly **not** part of the initial release but inform the architecture:

- **Protocol translation** (Anthropic ↔ OpenAI) — could be added as a proxy middleware layer
- **Provider failover** — automatic switching to backup provider on failure
- **Usage tracking** — token counting and cost estimation
- **Cloud sync** — WebDAV or similar for sharing config across machines
- **GUI** — Tauri desktop app (cc-switch shows this is viable)
- **MCP server management** — manage MCP servers across tools
- **Provider presets** — built-in catalog of common providers (DeepSeek, OpenRouter, etc.)
- **Shell completions** — zsh, bash, fish completion scripts
