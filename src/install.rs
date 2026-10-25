// Claude Code registration: stores the key, adds/removes the MCP server and the skill.
use crate::config;
use serde_json::{Map, Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

const SERVER_NAME: &str = "nvidia-nim";
const SKILL: &str = include_str!("../skill/SKILL.md");

fn claude_json() -> PathBuf {
    config::home().join(".claude.json")
}

fn skill_path() -> PathBuf {
    config::home().join(".claude").join("skills").join("nvidia-nim").join("SKILL.md")
}

fn server_entry() -> Value {
    let exe = std::env::current_exe().expect("could not resolve binary path");
    json!({ "type": "stdio", "command": exe.to_string_lossy(), "args": [], "env": {} })
}

pub fn set_key(arg: Option<String>) -> Result<(), String> {
    let key = match arg.or_else(|| std::env::var("NVIDIA_API_KEY").ok()) {
        Some(k) => k,
        None => {
            println!("Enter your NVIDIA API key (https://build.nvidia.com → Get API Key, starts with 'nvapi-').");
            rpassword::prompt_password("API key: ").map_err(|e| e.to_string())?
        }
    };
    let key = key.trim().to_string();
    if key.is_empty() {
        return Err("Empty key".into());
    }
    if !key.starts_with("nvapi-") {
        eprintln!("Warning: key does not start with 'nvapi-', saving anyway.");
    }
    let mut cfg = config::load_file();
    cfg["api_key"] = Value::String(key);
    config::save_file(&cfg).map_err(|e| e.to_string())?;
    println!("Key saved: {}", config::config_path().display());
    Ok(())
}

pub fn set_default_model(model: &str) -> Result<(), String> {
    let mut cfg = config::load_file();
    cfg["default_model"] = Value::String(model.to_string());
    config::save_file(&cfg).map_err(|e| e.to_string())?;
    println!("Default model: {model}");
    Ok(())
}

fn claude_cli(args: &[&str]) -> bool {
    Command::new("claude")
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

// Use the claude CLI when available; otherwise back up ~/.claude.json and edit it directly.
fn register_mcp() -> Result<(), String> {
    let entry = server_entry().to_string();
    let _ = claude_cli(&["mcp", "remove", "--scope", "user", SERVER_NAME]);
    if claude_cli(&["mcp", "add-json", "--scope", "user", SERVER_NAME, &entry]) {
        println!("MCP server added via `claude mcp add-json`.");
        return Ok(());
    }
    edit_claude_json(|servers| {
        servers.insert(SERVER_NAME.into(), server_entry());
    })?;
    println!("MCP server added to {}.", claude_json().display());
    Ok(())
}

fn edit_claude_json(f: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
    let path = claude_json();
    let mut root: Value = match std::fs::read_to_string(&path) {
        Ok(s) => {
            std::fs::write(path.with_extension("json.nvidia-nim.bak"), &s).map_err(|e| e.to_string())?;
            serde_json::from_str(&s).map_err(|e| format!("Could not parse {}: {e}", path.display()))?
        }
        Err(_) => json!({}),
    };
    let obj = root.as_object_mut().ok_or("~/.claude.json is not a JSON object")?;
    let servers = obj
        .entry("mcpServers")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or("mcpServers is not an object")?;
    f(servers);
    std::fs::write(&path, serde_json::to_string_pretty(&root).unwrap()).map_err(|e| e.to_string())
}

fn install_skill() -> Result<(), String> {
    let path = skill_path();
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&path, SKILL).map_err(|e| e.to_string())?;
    println!("Skill written: {}", path.display());
    Ok(())
}

pub fn install(key: Option<String>, skip_key: bool) -> Result<(), String> {
    if !skip_key && (key.is_some() || config::api_key().is_err()) {
        set_key(key)?;
    }
    register_mcp()?;
    install_skill()?;
    verify();
    println!("\nDone. Start a new Claude Code / Desktop session; the `nvidia-nim` tools will be available.");
    let _ = std::io::stdout().flush();
    Ok(())
}

// /models doesn't require auth, so verify the key and default model with a real call.
fn verify() {
    let args = crate::nim::ChatArgs {
        model: None,
        prompt: "Reply with: ok".into(),
        system: None,
        files: vec![],
        temperature: Some(0.0),
        top_p: None,
        max_tokens: Some(64),
        json: false,
        include_reasoning: false,
    };
    match crate::nim::chat(&args) {
        Ok(r) => println!("Verified: {}", r.header()),
        Err(e) => eprintln!("Warning: test call failed ({}):\n{e}", config::default_model()),
    }
}

pub fn uninstall(purge: bool) -> Result<(), String> {
    if !claude_cli(&["mcp", "remove", "--scope", "user", SERVER_NAME]) && claude_json().exists() {
        edit_claude_json(|servers| {
            servers.remove(SERVER_NAME);
        })?;
    }
    println!("MCP registration removed.");
    if let Some(dir) = skill_path().parent() {
        let _ = std::fs::remove_dir_all(dir);
        println!("Skill removed.");
    }
    if purge {
        let _ = std::fs::remove_dir_all(config::config_dir());
        println!("Config and key deleted.");
    }
    Ok(())
}
