// src/polyglot/bridges/zig.rs
//! # Zig Bridge
//!
//! Bridge to Zig via subprocess communication.
//! Zig compiles very fast with `zig build` or `zig run`.
//!
//! ## Features
//!
//! - Call Zig functions from WClang
//! - Load and compile Zig modules
//! - Fast compilation with Zig's build system
//! - JSON-RPC communication for function calls
//! - Graceful degradation when Zig isn't installed
//!
//! ## Usage
//!
//! ```wclang
//! // Import from Zig
//! from zig "mymodule" as my
//!
//! // Use Zig functions
//! let result = zig.call("process", [data])
//! ```

use crate::polyglot::runtime_value::{RuntimeValue, ZigHandle};
use crate::polyglot::error_handling::{PolyglotError, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, RwLock};

/// Zig Bridge - enables WClang to interact with Zig
pub struct ZigBridge {
    /// Zig executable path
    zig_path: String,
    /// Compiled modules
    compiled_modules: HashMap<String, CompiledZigModule>,
    /// Loaded modules (by name)
    loaded_modules: HashMap<String, bool>,
    /// Zig cache directory
    zig_cache: PathBuf,
    /// Zig build directory
    build_dir: PathBuf,
    /// Search paths
    search_paths: Vec<PathBuf>,
    /// Temporary directory for compilation
    temp_dir: Option<PathBuf>,
    /// Request ID counter
    request_id: Arc<RwLock<u64>>,
}

/// Information about a compiled Zig module
struct CompiledZigModule {
    /// Path to the compiled executable
    exe_path: PathBuf,
    /// Source file path
    source_path: PathBuf,
    /// Module name
    name: String,
    /// Compilation timestamp
    compiled_at: std::time::SystemTime,
}

impl ZigBridge {
    /// Create a new Zig bridge
    pub fn new() -> Self {
        ZigBridge {
            zig_path: String::new(),
            compiled_modules: HashMap::new(),
            loaded_modules: HashMap::new(),
            zig_cache: PathBuf::new(),
            build_dir: PathBuf::new(),
            search_paths: Vec::new(),
            temp_dir: None,
            request_id: Arc::new(RwLock::new(0)),
        }
    }

    /// Initialize Zig runtime
    pub fn initialize(&mut self) -> Result<()> {
        // Detect Zig installation
        self.zig_path = Self::detect_zig();

        if self.zig_path.is_empty() {
            return Err(PolyglotError::BridgeNotAvailable {
                lang: "zig".to_string(),
                reason: "Zig is not installed or not in PATH".to_string(),
            });
        }

        // Get Zig cache directory
        if let Ok(cache) = std::env::var("ZIG_CACHE") {
            self.zig_cache = PathBuf::from(cache);
        } else {
            self.zig_cache = dirs::cache_dir().unwrap_or_else(|| PathBuf::from(".zig_cache"));
        }

        // Set up build directory
        self.build_dir = self.zig_cache.join("wclang_build");
        std::fs::create_dir_all(&self.build_dir).ok();

        // Create temporary directory
        self.temp_dir = Some(std::env::temp_dir().join("wclang_zig"));
        if let Some(ref temp) = self.temp_dir {
            std::fs::create_dir_all(temp).ok();
        }

        Ok(())
    }

    /// Detect Zig executable path
    fn detect_zig() -> String {
        // Check if zig command exists
        if Command::new("zig")
            .arg("version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return "zig".to_string();
        }

        // Check common installation paths
        #[cfg(target_os = "windows")]
        {
            let local_appdata = std::env::var("LOCALAPPDATA").ok();
            if let Some(path) = local_appdata {
                let zig_path = format!("{}\\Programs\\Zig\\zig.exe", path);
                if Path::new(&zig_path).exists() {
                    return zig_path;
                }
            }
        }

        #[cfg(target_os = "macos")]
        {
            let paths = [
                "/usr/local/bin/zig",
                "/opt/homebrew/bin/zig",
            ];
            for path in &paths {
                if Path::new(path).exists() {
                    return path.to_string();
                }
            }
        }

        #[cfg(target_os = "linux")]
        {
            let paths = [
                "/usr/bin/zig",
                "/usr/local/bin/zig",
                "/opt/zig/zig",
            ];
            for path in &paths {
                if Path::new(path).exists() {
                    return path.to_string();
                }
            }
        }

        String::new()
    }

    /// Get the next request ID
    fn next_request_id(&self) -> u64 {
        let mut id = self.request_id.write().unwrap();
        *id += 1;
        *id
    }

    /// Check if Zig is available
    pub fn is_available(&self) -> bool {
        !self.zig_path.is_empty()
    }

    /// Get Zig version
    pub fn version(&self) -> Result<String> {
        let output = Command::new(&self.zig_path)
            .arg("version")
            .output()
            .map_err(|e| {
                PolyglotError::BridgeError {
                    lang: "zig".to_string(),
                    message: format!("Failed to get Zig version: {}", e),
                }
            })?;
        
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    /// Add a search path
    pub fn add_search_path(&mut self, path: &str) {
        self.search_paths.push(PathBuf::from(path));
    }

    /// Compile and run Zig code
    fn compile_and_run(&self, code: &str) -> Result<String> {
        let temp_dir = self.temp_dir.as_ref().ok_or_else(|| {
            PolyglotError::BridgeError {
                lang: "zig".to_string(),
                message: "No temporary directory for compilation".to_string(),
            }
        })?;

        let request_id = self.next_request_id();
        let source_file = temp_dir.join(format!("temp_{}.zig", request_id));
        let exe_file = temp_dir.join(format!("temp_{}", request_id));

        // Write Zig code to file
        std::fs::write(&source_file, code).map_err(|e| {
            PolyglotError::BridgeError {
                lang: "zig".to_string(),
                message: format!("Failed to write Zig file: {}", e),
            }
        })?;

        // Compile with zig build-exe
        let mut compile_cmd = Command::new(&self.zig_path);
        compile_cmd.arg("build-exe")
            .args(["-femit-bin=", &exe_file.to_string_lossy()])
            .arg(&source_file);

        // Add cache and optimization
        compile_cmd.arg("--cache-dir").arg(&self.zig_cache);

        // Add search paths
        for path in &self.search_paths {
            compile_cmd.arg("-I").arg(path);
        }

        let compile_output = compile_cmd.output().map_err(|e| {
            PolyglotError::BridgeError {
                lang: "zig".to_string(),
                message: format!("Failed to execute Zig compiler: {}", e),
            }
        })?;

        if !compile_output.status.success() {
            let stderr = String::from_utf8_lossy(&compile_output.stderr);
            let stdout = String::from_utf8_lossy(&compile_output.stdout);
            return Err(PolyglotError::FunctionCallError {
                lang: "zig".to_string(),
                function: "zig build-exe".to_string(),
                error: format!("Compilation failed:\n{}\n{}", stdout, stderr),
            });
        }

        // Add .exe extension on Windows
        #[cfg(target_os = "windows")]
        let exe_file = PathBuf::from(format!("{}.exe", exe_file.to_string_lossy()));

        // Run the compiled executable
        let run_output = Command::new(&exe_file)
            .output()
            .map_err(|e| {
                PolyglotError::BridgeError {
                    lang: "zig".to_string(),
                    message: format!("Failed to run Zig executable: {}", e),
                }
            })?;

        // Clean up source and binary
        let _ = std::fs::remove_file(&source_file);
        let _ = std::fs::remove_file(&exe_file);

        if !run_output.status.success() {
            let stderr = String::from_utf8_lossy(&run_output.stderr);
            return Err(PolyglotError::FunctionCallError {
                lang: "zig".to_string(),
                function: "zig run".to_string(),
                error: stderr.to_string(),
            });
        }

        Ok(String::from_utf8_lossy(&run_output.stdout).to_string())
    }

    /// Run Zig code directly (zig run with stdin)
    fn run_zig(&self, code: &str) -> Result<String> {
        let mut cmd = Command::new(&self.zig_path);
        cmd.arg("run")
            .arg("-");

        let mut child = cmd.spawn().map_err(|e| {
            PolyglotError::BridgeError {
                lang: "zig".to_string(),
                message: format!("Failed to start Zig: {}", e),
            }
        })?;

        // Write code to stdin
        if let Some(ref mut stdin) = child.stdin {
            use std::io::Write;
            stdin.write_all(code.as_bytes()).map_err(|e| {
                PolyglotError::BridgeError {
                    lang: "zig".to_string(),
                    message: format!("Failed to write to Zig stdin: {}", e),
                }
            })?;
        }

        let output = child.wait_with_output().map_err(|e| {
            PolyglotError::BridgeError {
                lang: "zig".to_string(),
                message: format!("Failed to wait for Zig: {}", e),
            }
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(PolyglotError::FunctionCallError {
                lang: "zig".to_string(),
                function: "zig run".to_string(),
                error: stderr.to_string(),
            });
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    /// Evaluate Zig code
    pub fn eval(&mut self, code: &str) -> Result<RuntimeValue> {
        let output = self.compile_and_run(code)?;
        self.parse_output(&output)
    }

    /// Call a Zig function
    pub fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let args_str: Vec<String> = args.iter()
            .map(|v| self.runtime_to_zig(v))
            .collect();
        
        let args_str = args_str.join(", ");
        let code = format!(
            r#"
const std = @import("std");

pub fn main() void {{
    const result = {}({});
    std.debug.print("{{}}\n",.{{result}});
}}

pub fn {}(
    {}
) @typeOf({{ {} }}) {{
    return {};
}}
"#,
            func_name,
            args_str,
            func_name,
            self.make_arg_decls(args),
            args_str,
            args_str
        );

        self.eval(&code)
    }

    /// Make argument declarations for Zig code
    fn make_arg_decls(&self, args: &[RuntimeValue]) -> String {
        args.iter()
            .enumerate()
            .map(|(i, v)| {
                let type_name = self.zig_type_name(v);
                format!("arg{}: {}", i, type_name)
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Get Zig type name for a RuntimeValue
    fn zig_type_name(&self, val: &RuntimeValue) -> &'static str {
        match val {
            RuntimeValue::Null => "void",
            RuntimeValue::Bool(_) => "bool",
            RuntimeValue::Int(_) => "i64",
            RuntimeValue::Float(_) => "f64",
            RuntimeValue::String(_) => "[]const u8",
            RuntimeValue::Bytes(_) => "[]const u8",
            RuntimeValue::Array(_) => "[]const i64",
            RuntimeValue::Map(_) => "std.json.Object",
            RuntimeValue::Tuple(_) => "std.json.Array",
            _ => "void",
        }
    }

    /// Call a function from a specific module
    pub fn call_fn(&mut self, module: &str, func: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        if !module.is_empty() {
            let args_str: Vec<String> = args.iter()
                .map(|v| self.runtime_to_zig(v))
                .collect();
            
            let code = format!(
                r#"
const {} = @import("{}");

pub fn main() void {{
    const result = {}.{};
    std.debug.print("{{}}\n",.{{result}});
}}
"#,
                module,
                module,
                module,
                func
            );

            self.eval(&code)
        } else {
            self.call(func, args)
        }
    }

    /// Parse output from Zig
    fn parse_output(&self, output: &str) -> Result<RuntimeValue> {
        let trimmed = output.trim();
        if trimmed.is_empty() {
            return Ok(RuntimeValue::Null);
        }

        // Try JSON parsing first
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            return self.json_to_runtime(&val);
        }

        self.parse_raw_value(trimmed)
    }

    /// Convert JSON value to RuntimeValue
    fn json_to_runtime(&self, val: &serde_json::Value) -> Result<RuntimeValue> {
        match val {
            serde_json::Value::Null => Ok(RuntimeValue::Null),
            serde_json::Value::Bool(b) => Ok(RuntimeValue::Bool(*b)),
            serde_json::Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    Ok(RuntimeValue::Int(i))
                } else if let Some(f) = n.as_f64() {
                    Ok(RuntimeValue::Float(f))
                } else {
                    Ok(RuntimeValue::Float(n.as_f64().unwrap_or(0.0)))
                }
            }
            serde_json::Value::String(s) => Ok(RuntimeValue::String(s.clone())),
            serde_json::Value::Array(arr) => {
                let items: std::result::Result<Vec<RuntimeValue>, _> = arr
                    .iter()
                    .map(|v| self.json_to_runtime(v))
                    .collect();
                Ok(RuntimeValue::Array(items?))
            }
            serde_json::Value::Object(map) => {
                let mut result = std::collections::HashMap::new();
                for (k, v) in map {
                    result.insert(k.clone(), self.json_to_runtime(v)?);
                }
                Ok(RuntimeValue::Map(result))
            }
        }
    }

    /// Parse raw Zig output
    fn parse_raw_value(&self, s: &str) -> Result<RuntimeValue> {
        let s = s.trim();
        
        if s.is_empty() {
            return Ok(RuntimeValue::Null);
        }

        // Try boolean
        if s.eq_ignore_ascii_case("true") {
            return Ok(RuntimeValue::Bool(true));
        }
        if s.eq_ignore_ascii_case("false") {
            return Ok(RuntimeValue::Bool(false));
        }

        // Try integer
        if let Ok(i) = s.parse::<i64>() {
            return Ok(RuntimeValue::Int(i));
        }

        // Try float
        if let Ok(f) = s.parse::<f64>() {
            return Ok(RuntimeValue::Float(f));
        }

        // Return as string
        Ok(RuntimeValue::String(s.to_string()))
    }

    /// Convert RuntimeValue to Zig syntax
    fn runtime_to_zig(&self, val: &RuntimeValue) -> String {
        match val {
            RuntimeValue::Null => "void".to_string(),
            RuntimeValue::Bool(b) => b.to_string(),
            RuntimeValue::Int(i) => i.to_string(),
            RuntimeValue::Float(f) => {
                if f.is_nan() {
                    "std.math.nan".to_string()
                } else if f.is_infinite() {
                    if f.is_sign_positive() { "std.math.inf" } else { "-std.math.inf" }.to_string()
                } else {
                    f.to_string()
                }
            }
            RuntimeValue::String(s) => format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")),
            RuntimeValue::Bytes(b) => format!("{{ {} }}", 
                b.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(", ")),
            RuntimeValue::Array(arr) => {
                let items: Vec<String> = arr.iter()
                    .map(|v| self.runtime_to_zig(v))
                    .collect();
                format!("{{ {} }}", items.join(", "))
            }
            RuntimeValue::Map(map) => {
                let items: Vec<String> = map.iter()
                    .map(|(k, v)| format!(".{} = {}", k, self.runtime_to_zig(v)))
                    .collect();
                format!(".{{ {} }}", items.join(", "))
            }
            RuntimeValue::Tuple(tup) => {
                let items: Vec<String> = tup.iter()
                    .map(|v| self.runtime_to_zig(v))
                    .collect();
                format!("{{ {} }}", items.join(", "))
            }
            _ => "void".to_string(),
        }
    }

    /// Load a Zig module (compile .zig files)
    pub fn load_module(&mut self, path: &str) -> Result<()> {
        if self.loaded_modules.contains_key(path) {
            return Ok(());
        }

        let source_path = Path::new(path);
        if !source_path.exists() {
            return Err(PolyglotError::ModuleNotFound {
                lang: "zig".to_string(),
                module: path.to_string(),
                error: "File not found".to_string(),
            });
        }

        // Get module name
        let module_name = source_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string());

        // Compile the module
        let build_dir = self.build_dir.join(&module_name);
        std::fs::create_dir_all(&build_dir).ok();

        let exe_path = build_dir.join("main");

        #[cfg(target_os = "windows")]
        let exe_path = PathBuf::from(format!("{}.exe", exe_path.to_string_lossy()));

        let mut cmd = Command::new(&self.zig_path);
        cmd.arg("build-exe")
            .args(["-femit-bin=", &exe_path.to_string_lossy()])
            .arg(source_path)
            .arg("--cache-dir").arg(&self.zig_cache)
            .arg("--build-dir").arg(&build_dir);

        for sp in &self.search_paths {
            cmd.arg("-I").arg(sp);
        }

        let output = cmd.output().map_err(|e| {
            PolyglotError::BridgeError {
                lang: "zig".to_string(),
                message: format!("Failed to compile Zig module: {}", e),
            }
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            return Err(PolyglotError::FunctionCallError {
                lang: "zig".to_string(),
                function: "zig build-exe".to_string(),
                error: format!("Compilation failed:\n{}\n{}", stdout, stderr),
            });
        }

        self.compiled_modules.insert(module_name.clone(), CompiledZigModule {
            exe_path,
            source_path: source_path.to_path_buf(),
            name: module_name,
            compiled_at: std::time::SystemTime::now(),
        });

        self.loaded_modules.insert(path.to_string(), true);
        Ok(())
    }

    /// Call a function from a loaded module
    pub fn call_from_module(&mut self, module: &str, func: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        if let Some(compiled) = self.compiled_modules.get(module) {
            // Run the compiled executable with arguments
            let mut cmd = Command::new(&compiled.exe_path);
            cmd.arg("--call").arg(func);
            
            for arg in args {
                cmd.arg(self.runtime_to_zig(arg));
            }

            let output = cmd.output().map_err(|e| {
                PolyglotError::BridgeError {
                    lang: "zig".to_string(),
                    message: format!("Failed to run Zig module: {}", e),
                }
            })?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(PolyglotError::FunctionCallError {
                    lang: "zig".to_string(),
                    function: func.to_string(),
                    error: stderr.to_string(),
                });
            }

            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            return self.parse_output(&stdout);
        }

        Err(PolyglotError::SymbolNotFound {
            lang: "zig".to_string(),
            module: module.to_string(),
            symbol: func.to_string(),
            error: "Module not compiled".to_string(),
        })
    }

    /// Shutdown and cleanup
    pub fn shutdown(&mut self) -> Result<()> {
        // Clean up temporary files
        if let Some(temp_dir) = &self.temp_dir {
            let _ = std::fs::remove_dir_all(temp_dir);
        }
        self.compiled_modules.clear();
        Ok(())
    }
}

impl Default for ZigBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ZigBridge {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

// ─────────────────────────────────────────────────────────────────
// LanguageBridge trait implementation
// ─────────────────────────────────────────────────────────────────

impl crate::polyglot::bridges::LanguageBridge for ZigBridge {
    fn name(&self) -> &str { "zig" }

    fn initialize(&mut self) -> Result<()> {
        ZigBridge::initialize(self)
    }

    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let parts: Vec<&str> = func_name.split('.').collect();
        if parts.len() == 1 {
            ZigBridge::call(self, func_name, args)
        } else {
            let module = parts[..parts.len() - 1].join(".");
            let function = parts.last().unwrap();
            self.call_fn(&module, function, args)
        }
    }

    fn load_module(&mut self, path: &str) -> Result<()> {
        ZigBridge::load_module(self, path)
    }

    fn get_attr(&self, _module: &str, _name: &str) -> Result<RuntimeValue> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "zig".to_string(),
            reason: "get_attr not implemented".to_string(),
        })
    }

    fn set_attr(&mut self, _module: &str, _name: &str, _value: RuntimeValue) -> Result<()> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "zig".to_string(),
            reason: "set_attr not implemented".to_string(),
        })
    }

    fn is_module_loaded(&self, path: &str) -> bool {
        self.loaded_modules.contains_key(path)
    }

    fn shutdown(&mut self) -> Result<()> {
        ZigBridge::shutdown(self)
    }
}
