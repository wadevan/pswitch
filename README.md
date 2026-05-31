# pswitch

**Switch API providers for Claude Code, Codex, and OpenAI-compatible CLI tools -- without changing your project config.**

pswitch is a lightweight local proxy that lets you point tools like Claude Code and Codex at any OpenAI-compatible, Anthropic, or Gemini API endpoint. Bind directories to providers, start the daemon, and every tool in that directory routes through the right backend automatically.

## Quick Start

```bash
# Install (pick one)
cargo install pswitch          # from crates.io
npm install -g pswitch         # npm / bun (binary downloaded automatically)

# Add your providers
pswitch add anthropic --type anthropic --base-url https://api.anthropic.com --api-key "$ANTHROPIC_API_KEY"
pswitch add openrouter --type openai-chat --base-url https://openrouter.ai/api/v1 --api-key "$OPENROUTER_API_KEY"
pswitch add bedrock --type anthropic --base-url https://bedrock-runtime.us-east-1.amazonaws.com --aws-profile my-profile --aws-region us-east-1

# Set a default
pswitch set-default anthropic

# Bind a project directory to a specific provider
cd ~/projects/my-app
pswitch bind openrouter

# Start the daemon
pswitch start

# Run your tool -- it picks up the right provider automatically
eval "$(pswitch env)"
claude          # connects through openrouter for this directory
```

## How It Works

```
  ┌─────────────┐     env vars      ┌──────────────┐     proxy      ┌──────────────┐
  │  Your Tool   │ ────────────────► │ pswitch proxy │ ─────────────► │  API Provider │
  │ (claude/codex)│  ANTHROPIC_BASE  │  localhost     │  adds auth    │  (any backend)│
  └─────────────┘   OPENAI_BASE_URL  └──────────────┘  rewrites URL  └──────────────┘
```

1. **Configure providers** -- Add one or more API backends (Anthropic, OpenAI, Gemini, or any compatible endpoint) with their credentials.
2. **Bind directories** -- Associate a project directory with a provider. When you work in that directory, pswitch knows which backend to use.
3. **Start the daemon** -- A background process listens on `localhost` and proxies requests to the correct provider based on the active binding.
4. **Set environment variables** -- `eval "$(pswitch env)"` exports `ANTHROPIC_BASE_URL`, `OPENAI_BASE_URL`, etc., pointing at the local proxy instead of the real API.

The proxy intercepts requests, injects the correct API key, and forwards them to the bound provider. Your tools never see the real credentials or endpoints.

## Commands

| Command | Description |
|---|---|
| `pswitch add <name>` | Add a new provider |
| `pswitch list` | List configured providers |
| `pswitch remove <name>` | Remove a provider |
| `pswitch set-default <name>` | Set the default provider |
| `pswitch test <name>` | Test connectivity to a provider |
| `pswitch bind <provider>` | Bind current directory to a provider |
| `pswitch unbind` | Remove the directory binding |
| `pswitch which` | Show which provider is bound to the current directory |
| `pswitch bindings` | List all directory bindings |
| `pswitch run [-- <cmd>...]` | Execute a command with provider env vars |
| `pswitch env` | Print shell exports for the current binding |
| `pswitch start` | Start the daemon |
| `pswitch stop` | Stop the daemon |
| `pswitch status` | Show daemon status, providers, and bindings |
| `pswitch config <key> [value]` | Get or set a configuration value |
| `pswitch completion <shell>` | Generate shell completion script |

### Provider options (`pswitch add`)

```
pswitch add <name> --type <type> --base-url <url> [options]

Options:
  --type <type>           Provider type: anthropic, openai-chat, openai-responses, gemini
  --base-url <url>        Base URL for the provider API
  --api-key <key>         API key (stored in config)
  --api-key-env <var>     Environment variable name containing the API key
  --model <model>         Default model to use
  --set-default           Set this provider as the default
  --header <K=V>          Custom header to include (repeatable)
  --aws-profile <profile> AWS profile for sigv4 auth
  --aws-region <region>   AWS region for sigv4 auth
```

## Shell Integration

To automatically set the right environment variables when you `cd` into a project, add this to your `~/.zshrc` or `~/.bashrc`:

```bash
# pswitch shell integration
pswitch_env_cd() {
  cd "$@" || return
  if command -v pswitch &>/dev/null; then
    eval "$(pswitch env 2>/dev/null)"
  fi
}
alias cd='pswitch_env_cd'
```

Or for a one-shot setup in the current shell:

```bash
eval "$(pswitch env)"
```

## Configuration

All configuration lives in `~/.pswitch/`.

| File | Purpose |
|---|---|
| `config.toml` | Global settings (daemon port range, etc.) |
| `providers.toml` | Provider definitions and credentials |
| `bindings.toml` | Directory-to-provider mappings |
| `daemon.pid` | Daemon process ID (managed automatically) |
| `daemon.log` | Daemon log output |

### Example `providers.toml`

```toml
[providers.anthropic]
type = "anthropic"
base_url = "https://api.anthropic.com"
api_key_env = "ANTHROPIC_API_KEY"
default_model = "claude-sonnet-4-20250514"

[providers.openrouter]
type = "openai-chat"
base_url = "https://openrouter.ai/api/v1"
api_key_env = "OPENROUTER_API_KEY"

[providers.bedrock]
type = "anthropic"
base_url = "https://bedrock-runtime.us-east-1.amazonaws.com"
auth_type = "aws_sigv4"
aws_profile = "my-profile"
aws_region = "us-east-1"

[default]
provider = "anthropic"
```

## Installation

### Cargo (recommended)

```bash
cargo install pswitch
```

### npm / bun

```bash
npm install -g pswitch
bun install -g pswitch
```

The npm package includes a small JavaScript launcher that automatically downloads the correct native binary for your platform (macOS, Linux, Windows on x64 and ARM64).

### From source

```bash
git clone https://github.com/user/pswitch.git
cd pswitch
cargo build --release
cp target/release/pswitch /usr/local/bin/
```

## Supported Tools

| Tool | Mode | Environment variables set |
|---|---|---|
| Claude Code | `claude` | `ANTHROPIC_BASE_URL`, `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_MODEL` |
| OpenAI Codex | `codex` | `OPENAI_BASE_URL`, `OPENAI_API_KEY`, `CODEX_MODEL` |
| Generic OpenAI-compatible | `generic` | `OPENAI_BASE_URL`, `OPENAI_API_KEY` |

When binding a directory, use `--tool auto` (default) to let pswitch detect the tool, or specify `--tool claude`, `--tool codex`, or `--tool generic` explicitly.

## License

MIT
