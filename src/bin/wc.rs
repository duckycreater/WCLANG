use clap::{Parser, Subcommand};
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use wc_compiler::frontend::lexer::Lexer;
use wc_compiler::frontend::parser::Parser as WcParser;
use wc_compiler::tools::agent::AgenticAssistant;
use wc_compiler::tools::secrets::{SecretError, Secrets};

#[derive(Parser)]
#[command(name = "wclang")]
#[command(about = "WClang Compiler & Toolchain", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run a WClang program using the interpreter
    Run {
        file: PathBuf,
        /// Print tokens for debugging
        #[arg(long)]
        tokens: bool,
    },
    /// Parse and check a file
    Check {
        file: PathBuf,
    },
    /// Compile to JVM bytecode (.class files)
    CompileJvm {
        /// Input file
        file: PathBuf,
        /// Output directory
        #[arg(short, long, default_value = ".")]
        output: PathBuf,
        /// Java target version
        #[arg(short, long, default_value = "8")]
        java_version: u16,
    },
    /// Compile to C source code
    CompileC {
        /// Input file
        file: PathBuf,
        /// Output directory
        #[arg(short, long, default_value = ".")]
        output: PathBuf,
        /// Generate header file
        #[arg(long, default_value_t = true)]
        header: bool,
        /// Generate main wrapper
        #[arg(long, default_value_t = true)]
        main_wrapper: bool,
    },
    /// Compile to native executable
    Build {
        /// Input file
        file: PathBuf,
        /// Output file
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// List available backends
    ListBackends,
    /// Fix errors in a file using AI
    Fix {
        /// Input file with errors
        file: PathBuf,
        /// Use LLM for complex fixes
        #[arg(long)]
        ai: bool,
    },
    /// Ask AI a question directly from terminal
    Ask {
        /// Your question
        #[arg(trailing_var_arg = true)]
        question: Vec<String>,
    },
    /// WClang Package Manager (`wpm`)
    Wpm {
        /// Subcommand (init, add, remove, install, update, publish, search, list, lock, verify)
        command: String,
        /// Arguments forwarded to the subcommand
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Start the WClang Language Server (LSP over stdio) for
    /// editor integration. Wire this up as the "server" command in
    /// your editor's LSP client; the server speaks the Language
    /// Server Protocol using `tower-lsp` and `tokio`.
    Lsp,
    /// Run the WClang safety proof engine on a file and print a
    /// certificate (proof tree) for it. Returns exit code 0 when the
    /// program is proved safe.
    Prove {
        /// Input file
        file: PathBuf,
        /// Emit JSON instead of the human-readable certificate.
        #[arg(long)]
        json: bool,
    },
    /// Run the lexical/parse benchmark suite against the input file and
    /// print the resulting `Benchmark` markdown report. The actual criterion
    /// harness still lives in `benches/`; this subcommand is the user-facing
    /// entry point so `wclang bench path/to/file.wc` works without flags.
    Bench {
        /// Input file to lex+parse (micro-benchmark payload)
        file: PathBuf,
    },
    /// Run the WClang profiler on a file and emit a flamegraph-style
    /// summary (counts and total elapsed time per phase).
    Profile {
        /// Input file
        file: PathBuf,
    },
}

fn main() -> ExitCode {
    // Best-effort load of .env. Missing file is not an error — it just means
    // secrets must come from the OS environment.
    if let Err(SecretError::DotEnv(e)) = Secrets::load() {
        eprintln!("warning: could not load .env: {e}");
    }

    let cli = Cli::parse();

    let result = match &cli.command {
        Commands::Run { file, tokens } => run_file(file.clone(), *tokens),
        Commands::Check { file } => check_file(file.clone()),
        Commands::CompileJvm { file, output, java_version } => {
            compile_to_jvm(file.clone(), output.clone(), *java_version)
        }
        Commands::CompileC { file, output, header, main_wrapper } => {
            compile_to_c(file.clone(), output.clone(), *header, *main_wrapper)
        }
        Commands::Build { file, output } => build_native(file.clone(), output.clone()),
        Commands::ListBackends => {
            list_backends();
            Ok(())
        }
        Commands::Fix { file, ai } => fix_file(file.clone(), *ai),
        Commands::Ask { question } => ask_ai(&question.join(" ")),
        Commands::Wpm { command, args } => run_wpm(command, args),
        Commands::Lsp => run_lsp(),
        Commands::Prove { file, json } => prove_file(file.clone(), *json),
        Commands::Bench { file } => run_bench(file.clone()),
        Commands::Profile { file } => run_profile(file.clone()),
    };

    match result {
        Ok(()) => ExitCode::from(0),
        Err(e) => {
            eprintln!("Error: {}", e);
            ExitCode::from(1)
        }
    }
}

fn run_file(file: PathBuf, print_tokens: bool) -> Result<(), String> {
    let mut code = fs::read_to_string(&file)
        .map_err(|e| format!("Error reading file: {}", e))?;

    // Remove UTF-8 BOM if present
    if code.starts_with('\u{feff}') {
        code = code[3..].to_string();
    }

    let mut lexer = Lexer::new(&code);
    let tokens = lexer.tokenize()
        .map_err(|e| format!("Lexical error: {}", e))?;

    if print_tokens {
        println!("=== TOKENS ===");
        for (i, tok) in tokens.iter().enumerate() {
            println!("{:3}: {:?}", i, tok);
        }
        println!("=== END TOKENS ===");
    }

    let mut parser = WcParser::new_with_source(tokens, code.clone());
    let program = parser.parse()
        .map_err(|e| format!("Parsing error: {}", e))?;

    use wc_compiler::backend::interpreter::Interpreter;
    let mut engine = Interpreter::new();
    engine.interpret(&program)
}

fn check_file(file: PathBuf) -> Result<(), String> {
    let code = fs::read_to_string(&file)
        .map_err(|e| format!("Error reading file: {}", e))?;

    let mut lexer = Lexer::new(&code);
    let tokens = lexer.tokenize()
        .map_err(|e| format!("Lexical error: {}", e))?;

    let mut parser = WcParser::new(tokens);
    parser.parse()
        .map_err(|e| format!("Parse error: {}", e))?;

    Ok(())
}

fn compile_to_jvm(file: PathBuf, output_dir: PathBuf, java_version: u16) -> Result<(), String> {
    // Read and parse
    let code = fs::read_to_string(&file)
        .map_err(|e| format!("Error reading file: {}", e))?;

    let mut lexer = Lexer::new(&code);
    let tokens = lexer.tokenize()
        .map_err(|e| format!("Lexical error: {}", e))?;

    let mut parser = WcParser::new(tokens);
    let program = parser.parse()
        .map_err(|e| format!("Parsing error: {}", e))?;

    // Validate for JVM
    use wc_compiler::backend::jvm_backend::validate_for_jvm;
    if let Err(errors) = validate_for_jvm(&program) {
        return Err(errors.join("\n"));
    }

    // Create output directory
    fs::create_dir_all(&output_dir)
        .map_err(|e| format!("Error creating output directory: {}", e))?;

    // Compile
    use wc_compiler::backend::jvm_backend::{JvmBuildConfig, compile_with_config};
    
    let config = JvmBuildConfig {
        output_dir,
        java_version,
        ..Default::default()
    };

    let result = compile_with_config(&program, config)?;

    // Print summary
    println!("JVM Compilation Summary:");
    println!("  Classes compiled: {}", result.stats.total_classes);
    println!("  Methods compiled: {}", result.stats.total_methods);
    println!("  Bytecode size: {} bytes", result.stats.total_bytecode_size);
    println!("  Compilation time: {} ms", result.stats.compilation_time_ms);
    println!("  Output files:");
    for f in &result.class_files {
        println!("    {}", f.display());
    }

    Ok(())
}

fn compile_to_c(file: PathBuf, output_dir: PathBuf, header: bool, main_wrapper: bool) -> Result<(), String> {
    // Read and parse
    let code = fs::read_to_string(&file)
        .map_err(|e| format!("Error reading file: {}", e))?;

    let mut lexer = Lexer::new(&code);
    let tokens = lexer.tokenize()
        .map_err(|e| format!("Lexical error: {}", e))?;

    let mut parser = WcParser::new(tokens);
    let program = parser.parse()
        .map_err(|e| format!("Parsing error: {}", e))?;

    // Create output directory
    fs::create_dir_all(&output_dir)
        .map_err(|e| format!("Error creating output directory: {}", e))?;

    // Compile to C
    use wc_compiler::backend::c_codegen::{CCodeGenConfig, compile_with_config};
    
    let config = CCodeGenConfig {
        output_dir: output_dir.clone(),
        header_file: header,
        generate_main_wrapper: main_wrapper,
        ..Default::default()
    };

    let result = compile_with_config(&program, &config)?;

    // Write output files
    let base_name = file.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");

    let source_path = output_dir.join(format!("{}.c", base_name));
    fs::write(&source_path, &result.source_code)
        .map_err(|e| format!("Error writing source file: {}", e))?;

    println!("Generated C source: {}", source_path.display());

    if let Some(header_code) = result.header_code {
        let header_path = output_dir.join(format!("{}.h", base_name));
        fs::write(&header_path, header_code)
            .map_err(|e| format!("Error writing header file: {}", e))?;
        println!("Generated C header: {}", header_path.display());
    }

    // Print summary
    println!("\nC Code Generation Summary:");
    println!("  Lines of code: {}", result.stats.total_lines);
    println!("  Functions: {}", result.stats.total_functions);
    println!("  Structs: {}", result.stats.total_structs);
    println!("  Enums: {}", result.stats.total_enums);
    println!("  Generation time: {} ms", result.stats.compilation_time_ms);

    Ok(())
}

fn build_native(_file: PathBuf, _output: Option<PathBuf>) -> Result<(), String> {
    // Native build would use LLVM backend
    // For now, show a helpful message
    println!("Native build is not yet implemented.");
    println!("Please use one of the following alternatives:");
    println!("  wclang compile-jvm <file>    - Compile to JVM bytecode");
    println!("  wclang compile-c <file>      - Compile to C source code");
    Ok(())
}

fn fix_file(file: PathBuf, use_ai: bool) -> Result<(), String> {
    let code = fs::read_to_string(&file)
        .map_err(|e| format!("Error reading file: {}", e))?;

    // Try to compile first to detect errors
    let (error_msg, line, col) = match run_file(file.clone(), false) {
        Ok(_) => {
            println!("File is already valid!");
            return Ok(());
        }
        Err(e) => {
            // Parse error location from error message
            let (line, col) = extract_error_location(&e);
            (e, line, col)
        }
    };

    // Create assistant (only the LLM path needs a key, read from env).
    let assistant = if use_ai {
        let api_key = Secrets::groq_api_key().map_err(|e| match e {
            SecretError::Missing(key) => format!(
                "{e}. Set it in `.env` (see `.env.example`) or as the `{key}` env var."
            ),
            other => other.to_string(),
        })?;
        let model = Secrets::groq_model();
        println!("Using AI-powered fix (provider=groq, model={})...", model);
        AgenticAssistant::new_with_llm("groq", &api_key, Some(&model))
    } else {
        println!("Using rule-based fix (18+ patterns)...");
        AgenticAssistant::new()
    };

    // Analyze and suggest fix
    let file_name = file.to_str().unwrap_or("unknown");
    assistant.analyze_and_suggest_fix(&code, file_name, &error_msg, line, col);

    Ok(())
}

fn extract_error_location(error: &str) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;

    // Try to parse "line X" or "line=X"
    for pattern in &["line ", "line="] {
        if let Some(pos) = error.find(pattern) {
            let start = pos + pattern.len();
            let rest = &error[start..];
            if let Some(end) = rest.find(|c: char| !c.is_ascii_digit()) {
                if let Ok(l) = rest[..end].parse() {
                    line = l;
                    break;
                }
            } else if let Ok(l) = rest.parse() {
                line = l;
                break;
            }
        }
    }

    // Try to parse "col X" or "col=X"
    for pattern in &["col ", "col="] {
        if let Some(pos) = error.find(pattern) {
            let start = pos + pattern.len();
            let rest = &error[start..];
            if let Some(end) = rest.find(|c: char| !c.is_ascii_digit()) {
                if let Ok(c) = rest[..end].parse() {
                    col = c;
                    break;
                }
            } else if let Ok(c) = rest.parse() {
                col = c;
                break;
            }
        }
    }

    (line, col)
}

fn ask_ai(question: &str) -> Result<(), String> {
    use reqwest::blocking::Client;
    use serde_json::json;

    if question.trim().is_empty() {
        return Err("Please provide a question. Usage: wclang ask \"Your question here\"".to_string());
    }

    let api_key = Secrets::groq_api_key().map_err(|e| match e {
        SecretError::Missing(key) => format!(
            "{e}. Set it in `.env` (see `.env.example`) or as the `{key}` env var."
        ),
        other => other.to_string(),
    })?;
    let model = Secrets::groq_model();
    let base_url = Secrets::groq_base_url();

    println!("Dang hoi AI (Groq/{})...", model);
    println!("Cau hoi: {}", question);
    println!("{}", "-".repeat(50));
    println!();

    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| format!("Client error: {}", e))?;

    let request_body = serde_json::to_string(&json!({
        "model": model,
        "messages": [{"role": "user", "content": question}],
        "temperature": 0.7,
        "max_tokens": 2000
    })).map_err(|e| format!("JSON error: {}", e))?;

    println!("Dang ket noi {}...", base_url);

    let response = client
        .post(&base_url)
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .body(request_body)
        .send();

    match response {
        Ok(resp) => {
            if !resp.status().is_success() {
                let status = resp.status();
                let body = resp.text().unwrap_or_default();
                return Err(format!("API error {}: {}", status, body));
            }

            let body = resp.text().map_err(|e| format!("Read error: {}", e))?;
            let json: serde_json::Value = serde_json::from_str(&body)
                .map_err(|e| format!("Parse error: {} - Body: {}", e, &body[..body.len().min(200)]))?;

            if let Some(content) = json["choices"][0]["message"]["content"].as_str() {
                println!("Tra loi:");
                println!();
                println!("{}", content);
                println!();
                println!("{}", "-".repeat(50));
                println!("{}", "Hoan thanh.");
                Ok(())
            } else {
                Err(format!("Khong co phan hoi tu AI: {:?}", json))
            }
        }
        Err(e) => {
            let err_str = format!("{}", e);
            if err_str.contains("timeout") {
                Err("Timeout! Kiem tra ket noi mang.".to_string())
            } else if err_str.contains("connection") {
                Err("Khong ket noi duoc! Kiem tra internet.".to_string())
            } else {
                Err(format!("Loi mang: {}", e))
            }
        }
    }
}

fn list_backends() {
    println!("Available backends:");
    println!("  - interpreter: WClang bytecode interpreter");
    println!("  - jvm: Java Virtual Machine bytecode");
    println!("  - c: C source code generation");
    println!("  - native: LLVM-based native compilation (coming soon)");
    println!("  - wasm: WebAssembly (coming soon)");
}

fn prove_file(file: PathBuf, as_json: bool) -> Result<(), String> {
    let code = fs::read_to_string(&file)
        .map_err(|e| format!("Error reading file: {}", e))?;

    let mut lexer = Lexer::new(&code);
    let tokens = lexer
        .tokenize()
        .map_err(|e| format!("Lexical error: {}", e))?;
    let mut parser = WcParser::new(tokens);
    let program = parser
        .parse()
        .map_err(|e| format!("Parsing error: {}", e))?;

    let cert = wc_compiler::safety::proof_engine::ProofEngine::prove_program(&program)
        .map_err(|e| format!("Proof failed: {}", e))?;

    if as_json {
        println!("{}", cert.to_json());
    } else {
        print!("{}", cert.render_proof_tree_text());
    }
    Ok(())
}

fn run_bench(file: PathBuf) -> Result<(), String> {
    use std::time::Instant;

    let code = fs::read_to_string(&file)
        .map_err(|e| format!("Error reading file: {}", e))?;

    let iterations: usize = 25;

    // Warmup.
    for _ in 0..3 {
        let mut lexer = Lexer::new(&code);
        let tokens = lexer.tokenize().map_err(|e| format!("Lex: {}", e))?;
        let mut parser = WcParser::new(tokens);
        let _ = parser.parse().map_err(|e| format!("Parse: {}", e))?;
    }

    let lex_start = Instant::now();
    for _ in 0..iterations {
        let mut lexer = Lexer::new(&code);
        let _ = lexer.tokenize().map_err(|e| format!("Lex: {}", e))?;
    }
    let lex_elapsed = lex_start.elapsed();

    let parse_start = Instant::now();
    for _ in 0..iterations {
        let mut lexer = Lexer::new(&code);
        let tokens = lexer.tokenize().map_err(|e| format!("Lex: {}", e))?;
        let mut parser = WcParser::new(tokens);
        let _ = parser.parse().map_err(|e| format!("Parse: {}", e))?;
    }
    let parse_elapsed = parse_start.elapsed();

    println!("WClang micro-benchmark over {} iterations", iterations);
    println!("  lex:    avg {:>8.3} ms", lex_elapsed.as_secs_f64() * 1000.0 / iterations as f64);
    println!("  parse:  avg {:>8.3} ms (incl. lex)", parse_elapsed.as_secs_f64() * 1000.0 / iterations as f64);
    Ok(())
}

fn run_profile(file: PathBuf) -> Result<(), String> {
    use std::time::Instant;

    let code = fs::read_to_string(&file)
        .map_err(|e| format!("Error reading file: {}", e))?;

    let lex_start = Instant::now();
    let mut lexer = Lexer::new(&code);
    let token_count = lexer
        .tokenize()
        .map_err(|e| format!("Lex: {}", e))?
        .len();
    let lex_ms = lex_start.elapsed().as_secs_f64() * 1000.0;

    let parse_start = Instant::now();
    let mut lexer = Lexer::new(&code);
    let tokens = lexer.tokenize().map_err(|e| format!("Lex: {}", e))?;
    let mut parser = WcParser::new(tokens);
    let program = parser.parse().map_err(|e| format!("Parse: {}", e))?;
    let parse_ms = parse_start.elapsed().as_secs_f64() * 1000.0;

    let exec_start = Instant::now();
    let mut engine = wc_compiler::backend::interpreter::Interpreter::new();
    let _ = engine.interpret(&program);
    let exec_ms = exec_start.elapsed().as_secs_f64() * 1000.0;

    println!("WClang flamegraph-style profile");
    println!("  lex        {:>8.3} ms  ({} tokens)", lex_ms, token_count);
    println!("  parse      {:>8.3} ms", parse_ms);
    println!("  interpret  {:>8.3} ms", exec_ms);
    Ok(())
}

fn run_wpm(command: &str, args: &[String]) -> Result<(), String> {
    use wc_compiler::tools::package_manager::{run_command, Command};

    let cwd = std::env::current_dir()
        .map_err(|e| format!("failed to determine current directory: {}", e))?;

    let parsed = Command::parse(command, args).ok_or_else(|| {
        format!(
            "Unknown wpm subcommand `{}`. Available: init, add, remove, install, update, publish, search, list, lock, verify",
            command
        )
    })?;

    run_command(parsed, &cwd)
}

#[cfg(feature = "lsp")]
fn run_lsp() -> Result<(), String> {
    use wc_compiler::tools::lsp::ServerCapabilities;

    let caps = ServerCapabilities::default();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("failed to build tokio runtime: {}", e))?;
    rt.block_on(wc_compiler::tools::lsp::LspServer::run_stdio(caps))
        .map_err(|e| format!("LSP server error: {}", e))
}

#[cfg(not(feature = "lsp"))]
fn run_lsp() -> Result<(), String> {
    Err(
        "LSP support requires the `lsp` cargo feature. Rebuild with: cargo build --features lsp"
            .to_string(),
    )
}
