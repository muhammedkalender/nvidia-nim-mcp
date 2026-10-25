# nvidia-nim-mcp

[![release](https://github.com/muhammedkalender/nvidia-nim-mcp/actions/workflows/release.yml/badge.svg)](https://github.com/muhammedkalender/nvidia-nim-mcp/actions/workflows/release.yml)
[![license: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Let **Claude Code** (CLI and Desktop app) delegate work to **NVIDIA NIM** models: Nemotron, DeepSeek, GLM, Kimi, Mistral, Gemma and everything else on [build.nvidia.com](https://build.nvidia.com).

It ships as a single static binary that works as an MCP server, and it comes with a Claude Code skill that teaches Claude when and how to delegate. No Node, Python or Docker needed.

```
You:     Have nemotron and deepseek review src/parser.rs, then compare.
Claude:  → nim_compare(models=[…], files=["/…/src/parser.rs"], prompt="Review …")
         ← [nvidia/nemotron-3-super-120b-a12b · 8.2s · 3120 in / 640 out] …
         ← [deepseek-ai/deepseek-v4.1-flash · 4.1s · 3120 in / 512 out] …
Claude:  Both flag the unchecked index on line 42; only DeepSeek noticed …
```

## Install

Get an API key at [build.nvidia.com](https://build.nvidia.com). It starts with `nvapi-`.

**Linux / macOS**

```bash
curl -fsSL https://raw.githubusercontent.com/muhammedkalender/nvidia-nim-mcp/main/scripts/install.sh | sh
```

**Windows (PowerShell)**

```powershell
irm https://raw.githubusercontent.com/muhammedkalender/nvidia-nim-mcp/main/scripts/install.ps1 | iex
```

The installer:

1. Downloads the right binary for your OS and CPU from [Releases](https://github.com/muhammedkalender/nvidia-nim-mcp/releases) and checks its SHA-256.
2. Asks for your API key and saves it to `~/.config/nvidia-nim/config.json` (mode `0600` on Unix).
3. Registers a user-scoped MCP server in Claude Code. It uses `claude mcp add-json` if the `claude` CLI is on your PATH; otherwise it backs up `~/.claude.json` and edits it.
4. Installs the skill to `~/.claude/skills/nvidia-nim/SKILL.md`.
5. Checks the key with a small test request.

Then **start a new session** in Claude Code or the Desktop app.

**Manual install:** download the archive for your platform from Releases, put `nvidia-nim-mcp` on your PATH, and run `nvidia-nim-mcp install`.

| Platform | Asset |
|---|---|
| Linux x86_64 | `nvidia-nim-mcp-x86_64-unknown-linux-musl.tar.gz` |
| Linux ARM64 | `nvidia-nim-mcp-aarch64-unknown-linux-musl.tar.gz` |
| macOS Apple Silicon | `nvidia-nim-mcp-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `nvidia-nim-mcp-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `nvidia-nim-mcp-x86_64-pc-windows-msvc.zip` |

## Usage

Ask Claude in plain language:

- "Summarize these three log files with NIM."
- "Ask nemotron and glm to review this function and compare their answers."
- "Which NIM code models are available?"
- "Have NIM generate 50 realistic test users as JSON into fixtures/users.json."

### Tools

| Tool | Description |
|---|---|
| `nim_list_models` | List available models, optionally filtered by a substring. |
| `nim_chat` | Run a task on one model. Pass file paths in `files` and the server reads them itself, so the contents never enter Claude's context. Set `output_file` to write the answer to disk instead of returning it. |
| `nim_compare` | Send the same prompt to 2–6 models in parallel. Returns each answer with its latency and token usage. |
| `nim_embed` | Create embeddings and write the vectors to a JSON file. |

`nim_chat` and `nim_compare` also accept `system`, `temperature`, `top_p`, `max_tokens`, `json` (JSON mode) and `include_reasoning`.

### CLI

```
nvidia-nim-mcp install [--key K] [--skip-key]   register with Claude Code
nvidia-nim-mcp uninstall [--purge]              unregister (--purge also deletes the key)
nvidia-nim-mcp set-key [KEY]                    save or rotate the API key
nvidia-nim-mcp set-model MODEL                  change the default model
nvidia-nim-mcp models [FILTER]                  list models
nvidia-nim-mcp ask [--model M] PROMPT           quick test from the terminal
```

## Configuration

Settings live in `~/.config/nvidia-nim/config.json`. Environment variables override the file.

| Key | Env | Default |
|---|---|---|
| `api_key` | `NVIDIA_API_KEY` | none |
| `default_model` | `NIM_DEFAULT_MODEL` | `nvidia/nemotron-3-super-120b-a12b` |
| `base_url` | `NIM_BASE_URL` | `https://integrate.api.nvidia.com/v1` |
| `timeout_secs` | `NIM_TIMEOUT_SECS` | `300` |

To use a **self-hosted NIM** container, point `base_url` at it, e.g. `http://localhost:8000/v1`.

## Limitations

- NIM models don't show up in Claude Code's model picker. Claude stays the main model and hands work to NIM through these tools.
- NVIDIA's catalog changes often. `/models` can list models that are already retired; calling one returns HTTP 410. If your default model is retired, run `nvidia-nim-mcp set-model` to pick another.
- Each file passed in `files` is capped at 512 KB.

## Building from source

```bash
cargo build --release
./target/release/nvidia-nim-mcp install
```

## Releasing

```bash
git tag v0.1.0 && git push origin v0.1.0
```

[`release.yml`](.github/workflows/release.yml) builds all five targets on native runners and publishes them to a GitHub Release, together with `SHA256SUMS`.

## Uninstall

```bash
nvidia-nim-mcp uninstall --purge
```

Then delete the binary (`~/.local/bin/nvidia-nim-mcp`, or `%LOCALAPPDATA%\nvidia-nim-mcp` on Windows).

## License

[MIT](LICENSE)
