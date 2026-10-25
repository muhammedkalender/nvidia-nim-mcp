---
name: nvidia-nim
description: Delegate tasks to NVIDIA NIM models (Nemotron, DeepSeek, GLM, Kimi, Mistral, Gemma...) through the nvidia-nim MCP tools. Use when the user asks to have NIM / NVIDIA / a named open model do something, wants a second opinion or model comparison, or for bulk, mechanical or long-input work (summarizing large files, translation, boilerplate, test data, first-pass reviews) that can be offloaded to save Claude context.
---

# Delegating work to NVIDIA NIM

The `nvidia-nim` MCP server provides:

| Tool | Purpose |
|---|---|
| `nim_list_models` | List available models (`filter`: `code`, `deepseek`, `nemotron`, `embed`...) |
| `nim_chat` | Run a task on one model |
| `nim_compare` | Ask 2–6 models the same task in parallel |
| `nim_embed` | Create embeddings and write them to a file |

## When to delegate

- The user explicitly asks for NIM or a specific open model.
- Mechanical work: summarizing large files, translation, bulk boilerplate, test/sample data, first drafts of docs.
- Second opinions: code review, design suggestions, possible causes of a bug → `nim_compare`.
- Decisions, file edits and final verification always stay with you; NIM only produces text.

## How to delegate

1. Don't guess model ids: call `nim_list_models` with a `filter` first. The catalog changes often, and the list can include retired models (HTTP 410) — switch to another one if that happens.
   - Code: search `code`, `deepseek`, `glm`, `kimi`. Reasoning: `reasoning`, `nemotron`, `ultra`. Fast/cheap: `flash`, `nano`, `lightning`. Embeddings: `embed`.
2. **Don't paste file contents** into the prompt; pass absolute paths via `files`. The server reads them itself, so they don't consume Claude context (512 KB per file).
3. For long outputs set `output_file`; the answer is written to disk and you only get a one-line summary. Read only the parts you need.
4. Make the prompt self-contained: the NIM model can't see this conversation. State the goal, constraints and expected output format.
5. For structured output use `json: true` and describe the schema in the prompt.
6. Reasoning text is hidden by default; set `include_reasoning: true` if you need it.
7. Never apply results blindly: read the code, build/test it, fix it if needed. Tell the user which model did what, using the `[model · time · tokens]` header line.

## Errors

- `No NVIDIA API key` → ask the user to run `nvidia-nim-mcp set-key` in a terminal.
- `NIM 401/403` → invalid key; same as above.
- `NIM 404` / `410` → model missing or retired; find another id with `nim_list_models`.
- `NIM 429` → rate limited; wait briefly and retry, or use another model.
- `finish=length` → raise `max_tokens` or split the task.
