// Client for the OpenAI-compatible NVIDIA NIM API.
use crate::config;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const MAX_FILE_BYTES: u64 = 512 * 1024;

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(config::timeout_secs())))
            .build()
            .into()
    })
}

fn request(method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
    let url = format!("{}{}", config::base_url(), path);
    let auth = format!("Bearer {}", config::api_key()?);
    let res = match body {
        Some(b) => agent()
            .post(&url)
            .header("Authorization", &auth)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .send(b.to_string()),
        None => agent()
            .get(&url)
            .header("Authorization", &auth)
            .header("Accept", "application/json")
            .call(),
    };
    let mut res = res.map_err(|e| format!("{method} {url} failed: {e}"))?;
    let status = res.status().as_u16();
    let text = res
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Could not read response: {e}"))?;
    if !(200..300).contains(&status) {
        let snippet: String = text.chars().take(2000).collect();
        let hint = match status {
            401 | 403 => "\nHint: invalid API key; update it with `nvidia-nim-mcp set-key`.",
            404 | 410 => "\nHint: model not found or retired; pick another one with nim_list_models (change the default with `nvidia-nim-mcp set-model`).",
            429 => "\nHint: rate limited; wait a bit and retry.",
            _ => "",
        };
        return Err(format!("NIM {status}: {snippet}{hint}"));
    }
    serde_json::from_str(&text).map_err(|e| format!("Invalid JSON: {e}"))
}

pub fn list_models() -> Result<Vec<String>, String> {
    static CACHE: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap();
    if let Some((at, ids)) = cache.as_ref() {
        if at.elapsed() < Duration::from_secs(600) {
            return Ok(ids.clone());
        }
    }
    let data = request("GET", "/models", None)?;
    let mut ids: Vec<String> = data["data"]
        .as_array()
        .map(|a| a.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect())
        .unwrap_or_default();
    ids.sort();
    ids.dedup();
    *cache = Some((Instant::now(), ids.clone()));
    Ok(ids)
}

// The server reads files itself so their contents never pass through Claude's context.
fn read_files(paths: &[String]) -> Result<String, String> {
    let mut parts = Vec::new();
    for p in paths {
        let path = std::path::absolute(Path::new(p)).map_err(|e| format!("{p}: {e}"))?;
        let meta = std::fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if meta.len() > MAX_FILE_BYTES {
            return Err(format!(
                "File too large ({} bytes > {MAX_FILE_BYTES}): {}",
                meta.len(),
                path.display()
            ));
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let text = String::from_utf8_lossy(&bytes);
        parts.push(format!("<file path=\"{}\">\n{text}\n</file>", path.display()));
    }
    Ok(parts.join("\n\n"))
}

#[derive(Clone)]
pub struct ChatArgs {
    pub model: Option<String>,
    pub prompt: String,
    pub system: Option<String>,
    pub files: Vec<String>,
    pub temperature: Option<f64>,
    pub top_p: Option<f64>,
    pub max_tokens: Option<u64>,
    pub json: bool,
    pub include_reasoning: bool,
}

impl ChatArgs {
    pub fn from_json(a: &Value) -> Result<Self, String> {
        Ok(Self {
            model: a["model"].as_str().map(String::from),
            prompt: a["prompt"].as_str().ok_or("'prompt' is required")?.to_string(),
            system: a["system"].as_str().map(String::from),
            files: a["files"]
                .as_array()
                .map(|v| v.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                .unwrap_or_default(),
            temperature: a["temperature"].as_f64(),
            top_p: a["top_p"].as_f64(),
            max_tokens: a["max_tokens"].as_u64(),
            json: a["json"].as_bool().unwrap_or(false),
            include_reasoning: a["include_reasoning"].as_bool().unwrap_or(false),
        })
    }
}

pub struct ChatResult {
    pub model: String,
    pub content: String,
    pub reasoning: Option<String>,
    pub finish_reason: String,
    pub usage: Value,
    pub seconds: f64,
}

impl ChatResult {
    pub fn header(&self) -> String {
        let usage = match (
            self.usage["prompt_tokens"].as_u64(),
            self.usage["completion_tokens"].as_u64(),
        ) {
            (Some(i), Some(o)) => format!("{i} in / {o} out"),
            _ => "no usage".into(),
        };
        format!(
            "[{} · {:.1}s · {usage} · finish={}]",
            self.model, self.seconds, self.finish_reason
        )
    }

    pub fn render(&self) -> String {
        let mut out = self.header();
        if let Some(r) = self.reasoning.as_ref().filter(|r| !r.is_empty()) {
            out.push_str(&format!("\n<reasoning>\n{r}\n</reasoning>"));
        }
        out.push('\n');
        out.push_str(&self.content);
        out
    }
}

pub fn chat(args: &ChatArgs) -> Result<ChatResult, String> {
    let model = args.model.clone().unwrap_or_else(config::default_model);
    let files = read_files(&args.files)?;
    let user = if files.is_empty() {
        args.prompt.clone()
    } else {
        format!("{files}\n\n{}", args.prompt)
    };
    let mut messages = Vec::new();
    if let Some(s) = &args.system {
        messages.push(json!({ "role": "system", "content": s }));
    }
    messages.push(json!({ "role": "user", "content": user }));

    let mut body = json!({
        "model": model,
        "messages": messages,
        "temperature": args.temperature.unwrap_or(0.2),
        "top_p": args.top_p.unwrap_or(0.95),
        "max_tokens": args.max_tokens.unwrap_or(4096),
        "stream": false,
    });
    if args.json {
        body["response_format"] = json!({ "type": "json_object" });
    }

    let started = Instant::now();
    let data = request("POST", "/chat/completions", Some(&body))?;
    let choice = &data["choices"][0];
    let mut content = choice["message"]["content"].as_str().unwrap_or("").to_string();
    let mut reasoning = choice["message"]["reasoning_content"]
        .as_str()
        .unwrap_or("")
        .to_string();
    // Some reasoning models return their thinking inside <think>...</think>.
    let trimmed = content.trim_start();
    if let Some(rest) = trimmed.strip_prefix("<think>") {
        if let Some(end) = rest.find("</think>") {
            if reasoning.is_empty() {
                reasoning = rest[..end].trim().to_string();
            }
            content = rest[end + "</think>".len()..].trim_start().to_string();
        }
    }
    Ok(ChatResult {
        model,
        content,
        reasoning: args.include_reasoning.then_some(reasoning),
        finish_reason: choice["finish_reason"].as_str().unwrap_or("?").to_string(),
        usage: data["usage"].clone(),
        seconds: started.elapsed().as_secs_f64(),
    })
}

pub fn embed(model: &str, input: &[String], input_type: &str) -> Result<Vec<Value>, String> {
    let body = json!({
        "model": model,
        "input": input,
        "input_type": input_type,
        "encoding_format": "float",
        "truncate": "END",
    });
    let data = request("POST", "/embeddings", Some(&body))?;
    Ok(data["data"]
        .as_array()
        .map(|a| a.iter().map(|d| d["embedding"].clone()).collect())
        .unwrap_or_default())
}
