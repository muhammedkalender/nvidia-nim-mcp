mod config;
mod install;
mod mcp;
mod nim;

const HELP: &str = "nvidia-nim-mcp — connects NVIDIA NIM models to Claude Code as an MCP server.

Usage:
  nvidia-nim-mcp                      Run the MCP server on stdio (Claude Code launches this)
  nvidia-nim-mcp install [--key K] [--skip-key]
                                      Save the key, register MCP server + skill with Claude Code
  nvidia-nim-mcp uninstall [--purge]  Remove registration and skill (--purge: also delete the key)
  nvidia-nim-mcp set-key [KEY]        Save/update the API key
  nvidia-nim-mcp set-model MODEL      Change the default model
  nvidia-nim-mcp models [FILTER]      List available models
  nvidia-nim-mcp ask [--model M] PROMPT
                                      Quick test from the terminal
  nvidia-nim-mcp --version

Environment: NVIDIA_API_KEY, NIM_BASE_URL, NIM_DEFAULT_MODEL, NIM_TIMEOUT_SECS";

fn flag_value(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        None | Some("serve") => {
            mcp::serve();
            Ok(())
        }
        Some("install") => install::install(flag_value(args, "--key"), args.iter().any(|a| a == "--skip-key")),
        Some("uninstall") => install::uninstall(args.iter().any(|a| a == "--purge")),
        Some("set-key") => install::set_key(args.get(1).cloned()),
        Some("set-model") => install::set_default_model(args.get(1).ok_or("Model id required")?),
        Some("models") => {
            let filter = args.get(1).map(|f| f.to_lowercase());
            for id in nim::list_models()? {
                if filter.as_ref().is_none_or(|f| id.to_lowercase().contains(f)) {
                    println!("{id}");
                }
            }
            Ok(())
        }
        Some("ask") => {
            let model = flag_value(args, "--model");
            let skip = if model.is_some() { 3 } else { 1 };
            let prompt = args[skip..].join(" ");
            if prompt.is_empty() {
                return Err("Prompt required".into());
            }
            let r = nim::chat(&nim::ChatArgs {
                model,
                prompt,
                system: None,
                files: vec![],
                temperature: None,
                top_p: None,
                max_tokens: None,
                json: false,
                include_reasoning: false,
            })?;
            println!("{}", r.render());
            Ok(())
        }
        Some("--version" | "-V") => {
            println!("nvidia-nim-mcp {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--help" | "-h" | "help") => {
            println!("{HELP}");
            Ok(())
        }
        Some(other) => Err(format!("Unknown command: {other}\n\n{HELP}")),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
