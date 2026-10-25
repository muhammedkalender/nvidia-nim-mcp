// Minimal MCP server: one JSON-RPC message per line over stdio.
use crate::{config, nim};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex};

const PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Delegate work to NVIDIA NIM models (Nemotron, DeepSeek, GLM, Kimi, Mistral, Gemma...). \
Find a suitable model with nim_list_models first. Pass files as paths via 'files' instead of pasting their contents. \
Use 'output_file' for long outputs. Always verify NIM output yourself.";

fn chat_props() -> Value {
    json!({
        "prompt": { "type": "string", "description": "Task or question for the model." },
        "system": { "type": "string", "description": "System message." },
        "files": { "type": "array", "items": { "type": "string" },
                   "description": "Local file paths the server reads and prepends to the prompt (absolute paths recommended, max 512 KB each)." },
        "temperature": { "type": "number", "minimum": 0, "maximum": 2, "description": "Default 0.2" },
        "top_p": { "type": "number", "minimum": 0, "maximum": 1 },
        "max_tokens": { "type": "integer", "minimum": 1, "description": "Default 4096" },
        "json": { "type": "boolean", "description": "Request JSON output (response_format=json_object; not every model supports it)." },
        "include_reasoning": { "type": "boolean", "description": "Also return the reasoning text of reasoning models." }
    })
}

fn tools() -> Value {
    let default_model = config::default_model();
    let mut chat = chat_props();
    chat["model"] = json!({ "type": "string",
        "description": format!("NIM model id (e.g. \"z-ai/glm-5.3\"). Defaults to {default_model}.") });
    chat["output_file"] = json!({ "type": "string",
        "description": "If set, the answer is written to this file and only a short summary is returned." });
    let mut compare = chat_props();
    compare["models"] = json!({ "type": "array", "items": { "type": "string" }, "minItems": 1, "maxItems": 6,
        "description": "Model ids to compare." });

    json!([
        {
            "name": "nim_list_models",
            "title": "List NIM models",
            "description": "Lists the models available on NVIDIA NIM (build.nvidia.com).",
            "inputSchema": { "type": "object", "properties": {
                "filter": { "type": "string", "description": "Substring match on the id, e.g. 'code', 'deepseek', 'nemotron', 'embed'" }
            }},
            "annotations": { "readOnlyHint": true, "openWorldHint": true }
        },
        {
            "name": "nim_chat",
            "title": "Delegate a task to a NIM model",
            "description": "Runs a task on an NVIDIA NIM model and returns the answer. \
Pass file contents via 'files': the server reads them itself so they never enter Claude's context. \
For long outputs use 'output_file' to write the answer to disk.",
            "inputSchema": { "type": "object", "properties": chat, "required": ["prompt"] },
            "annotations": { "openWorldHint": true }
        },
        {
            "name": "nim_compare",
            "title": "Ask several NIM models the same task",
            "description": "Sends the same prompt to several NIM models in parallel and returns answers, latency and token usage side by side.",
            "inputSchema": { "type": "object", "properties": compare, "required": ["prompt", "models"] },
            "annotations": { "readOnlyHint": true, "openWorldHint": true }
        },
        {
            "name": "nim_embed",
            "title": "Create NIM embeddings",
            "description": "Embeds texts with a NIM embedding model and writes the vectors to a JSON file.",
            "inputSchema": { "type": "object", "properties": {
                "model": { "type": "string", "description": "Embedding model id; find one with nim_list_models filter='embed'." },
                "input": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
                "input_type": { "type": "string", "enum": ["query", "passage"], "description": "Default passage" },
                "output_file": { "type": "string", "description": "JSON file to write the vectors to." }
            }, "required": ["model", "input", "output_file"] },
            "annotations": { "openWorldHint": true }
        }
    ])
}

fn call_tool(name: &str, args: &Value) -> Result<String, String> {
    match name {
        "nim_list_models" => {
            let mut ids = nim::list_models()?;
            if let Some(f) = args["filter"].as_str().map(str::to_lowercase) {
                ids.retain(|id| id.to_lowercase().contains(&f));
            }
            Ok(format!(
                "{} models (default: {})\n{}",
                ids.len(),
                config::default_model(),
                ids.join("\n")
            ))
        }
        "nim_chat" => {
            let r = nim::chat(&nim::ChatArgs::from_json(args)?)?;
            match args["output_file"].as_str() {
                Some(out) => {
                    let path = std::path::absolute(out).map_err(|e| e.to_string())?;
                    if let Some(dir) = path.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                    }
                    std::fs::write(&path, &r.content).map_err(|e| format!("{}: {e}", path.display()))?;
                    Ok(format!(
                        "{}\nAnswer written to {} ({} chars).",
                        r.header(),
                        path.display(),
                        r.content.chars().count()
                    ))
                }
                None => Ok(r.render()),
            }
        }
        "nim_compare" => {
            let models: Vec<String> = args["models"]
                .as_array()
                .ok_or("'models' is required")?
                .iter()
                .filter_map(|m| m.as_str().map(String::from))
                .take(6)
                .collect();
            let base = nim::ChatArgs::from_json(args)?;
            let handles: Vec<_> = models
                .into_iter()
                .map(|model| {
                    let a = nim::ChatArgs { model: Some(model.clone()), ..base.clone() };
                    std::thread::spawn(move || {
                        match nim::chat(&a) {
                            Ok(r) => r.render(),
                            Err(e) => format!("[{model}] Error: {e}"),
                        }
                    })
                })
                .collect();
            let outs: Vec<String> = handles.into_iter().map(|h| h.join().unwrap_or_default()).collect();
            Ok(outs.join("\n\n---\n\n"))
        }
        "nim_embed" => {
            let model = args["model"].as_str().ok_or("'model' is required (nim_list_models filter='embed')")?;
            let input: Vec<String> = args["input"]
                .as_array()
                .ok_or("'input' is required")?
                .iter()
                .filter_map(|s| s.as_str().map(String::from))
                .collect();
            let input_type = args["input_type"].as_str().unwrap_or("passage");
            let out = args["output_file"].as_str().ok_or("'output_file' is required")?;
            let vectors = nim::embed(model, &input, input_type)?;
            let path = std::path::absolute(out).map_err(|e| e.to_string())?;
            std::fs::write(&path, Value::Array(vectors.clone()).to_string())
                .map_err(|e| format!("{}: {e}", path.display()))?;
            let dim = vectors.first().and_then(Value::as_array).map_or(0, Vec::len);
            Ok(format!("{} vectors (dim {dim}) written to {}.", vectors.len(), path.display()))
        }
        _ => Err(format!("Unknown tool: {name}")),
    }
}

fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone(); // no id means notification: no response
    let method = msg["method"].as_str().unwrap_or("");
    let result = match method {
        "initialize" => {
            let requested = msg["params"]["protocolVersion"].as_str().unwrap_or("");
            let version = PROTOCOL_VERSIONS
                .iter()
                .find(|v| **v == requested)
                .copied()
                .unwrap_or(PROTOCOL_VERSIONS[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "nvidia-nim", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = msg["params"]["name"].as_str().unwrap_or("");
            let empty = json!({});
            let args = msg["params"].get("arguments").unwrap_or(&empty);
            match call_tool(name, args) {
                Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
                Err(e) => json!({ "content": [{ "type": "text", "text": format!("Error: {e}") }], "isError": true }),
            }
        }
        _ => {
            return Some(json!({ "jsonrpc": "2.0", "id": id,
                "error": { "code": -32601, "message": format!("Method not found: {method}") } }));
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

pub fn serve() {
    let stdout = Arc::new(Mutex::new(std::io::stdout()));
    let send = |out: &Arc<Mutex<std::io::Stdout>>, v: Value| {
        let mut o = out.lock().unwrap();
        let _ = writeln!(o, "{v}");
        let _ = o.flush();
    };
    let mut workers = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                send(&stdout, json!({ "jsonrpc": "2.0", "id": null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") } }));
                continue;
            }
        };
        // Tool calls can be slow; don't let parallel calls block each other.
        if msg["method"] == "tools/call" {
            let out = Arc::clone(&stdout);
            workers.push(std::thread::spawn(move || {
                if let Some(resp) = handle(&msg) {
                    send(&out, resp);
                }
            }));
            workers.retain(|w| !w.is_finished());
        } else if let Some(resp) = handle(&msg) {
            send(&stdout, resp);
        }
    }
    // stdin closed: finish pending calls.
    for w in workers {
        let _ = w.join();
    }
}
