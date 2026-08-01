// src/polyglot/bridges/swift.rs
//! # Swift Bridge
//!
//! Bridge to Swift via subprocess communication.
//! Swift can be compiled with `swiftc` or run with the `swift` interpreter.
//!
//! ## Features
//!
//! - Call Swift functions from WClang
//! - Load and compile Swift modules
//! - Use Swift interpreter for rapid prototyping
//! - Graceful degradation when Swift isn't installed
//!
//! ## Usage
//!
//! ```wclang
//! // Import from Swift
//! from swift "MyModule" as my
//!
//! // Use Swift functions
//! let result = swift.call("process", [data])
//! ```

use crate::polyglot::runtime_value::{RuntimeValue, SwiftHandle};
use crate::polyglot::error_handling::{PolyglotError, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, RwLock};

/// Swift Bridge - enables WClang to interact with Swift
pub struct SwiftBridge {
    /// Swift executable path
    swift_path: String,
    /// Swiftc executable path
    swiftc_path: String,
    /// Compiled modules
    compiled_modules: HashMap<String, CompiledModule>,
    /// Loaded modules (by name)
    loaded_modules: HashMap<String, bool>,
    /// Use interpreter mode
    use_interpreter: bool,
    /// Swift search paths
    search_paths: Vec<PathBuf>,
    /// Temporary directory for compilation
    temp_dir: Option<PathBuf>,
    /// Request ID counter
    request_id: Arc<RwLock<u64>>,
}

/// Information about a compiled Swift module
struct CompiledModule {
    /// Path to the compiled executable
    exe_path: PathBuf,
    /// Source file path
    source_path: PathBuf,
    /// Compilation timestamp
    compiled_at: std::time::SystemTime,
}

impl SwiftBridge {
    /// Create a new Swift bridge
    pub fn new() -> Self {
        SwiftBridge {
            swift_path: String::new(),
            swiftc_path: String::new(),
            compiled_modules: HashMap::new(),
            loaded_modules: HashMap::new(),
            use_interpreter: true,
            search_paths: Vec::new(),
            temp_dir: None,
            request_id: Arc::new(RwLock::new(0)),
        }
    }

    /// Initialize Swift runtime
    pub fn initialize_bridge(&mut self) -> Result<()> {
        // Detect Swift installation
        self.swift_path = Self::detect_swift("swift");
        self.swiftc_path = Self::detect_swift("swiftc");

        if self.swift_path.is_empty() && self.swiftc_path.is_empty() {
            return Err(PolyglotError::BridgeNotAvailable {
                lang: "swift".to_string(),
                reason: "Swift is not installed or not in PATH".to_string(),
            });
        }

        // Use interpreter if available, otherwise compile-only
        if !self.swift_path.is_empty() {
            self.use_interpreter = true;
        } else {
            self.use_interpreter = false;
        }

        // Create temporary directory for compilation
        self.temp_dir = Some(std::env::temp_dir().join("wclang_swift"));
        if let Some(ref temp) = self.temp_dir {
            std::fs::create_dir_all(temp).ok();
        }

        Ok(())
    }

    /// Detect Swift executable path
    fn detect_swift(exe_name: &str) -> String {
        // Check if command exists
        if Command::new(exe_name)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return exe_name.to_string();
        }

        // Check common macOS paths
        #[cfg(target_os = "macos")]
        {
            let paths = [
                "/usr/bin/swift",
                "/usr/bin/swiftc",
                "/Applications/Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/bin/swift",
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

    /// Check if Swift is available
    pub fn is_available(&self) -> bool {
        !self.swift_path.is_empty() || !self.swiftc_path.is_empty()
    }

    /// Check if using interpreter mode
    pub fn is_interpreter_mode(&self) -> bool {
        self.use_interpreter
    }

    /// Add a search path
    pub fn add_search_path(&mut self, path: &str) {
        self.search_paths.push(PathBuf::from(path));
    }

    /// Run Swift code using the interpreter
    fn run_swift_interpreter(&self, code: &str) -> Result<String> {
        if self.swift_path.is_empty() {
            return Err(PolyglotError::BridgeError {
                lang: "swift".to_string(),
                message: "Swift interpreter not available".to_string(),
            });
        }

        let mut cmd = Command::new(&self.swift_path);
        
        // Use -e flag for expression, -S for sandbox
        cmd.arg("-e").arg(code);
        
        // Add library paths
        for path in &self.search_paths {
            cmd.arg("-L").arg(path);
        }

        let output = cmd.output().map_err(|e| {
            PolyglotError::BridgeError {
                lang: "swift".to_string(),
                message: format!("Failed to execute Swift: {}", e),
            }
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(PolyglotError::FunctionCallError {
                lang: "swift".to_string(),
                function: "swift".to_string(),
                error: stderr.to_string(),
            });
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    /// Compile and run Swift code
    fn compile_and_run(&self, code: &str) -> Result<String> {
        let temp_dir = self.temp_dir.as_ref().ok_or_else(|| {
            PolyglotError::BridgeError {
                lang: "swift".to_string(),
                message: "No temporary directory for compilation".to_string(),
            }
        })?;

        let request_id = self.next_request_id();
        let source_file = temp_dir.join(format!("temp_{}.swift", request_id));
        let exe_file = temp_dir.join(format!("temp_{}", request_id));

        #[cfg(target_os = "windows")]
        let exe_file = PathBuf::from(format!("{}.exe", exe_file.to_string_lossy()));

        // Write Swift code to file
        std::fs::write(&source_file, code).map_err(|e| {
            PolyglotError::BridgeError {
                lang: "swift".to_string(),
                message: format!("Failed to write Swift file: {}", e),
            }
        })?;

        // Compile
        let mut compile_cmd = Command::new(&self.swiftc_path);
        compile_cmd.arg("-o").arg(&exe_file).arg(&source_file);
        
        // Add search paths
        for path in &self.search_paths {
            compile_cmd.arg("-I").arg(path);
        }

        let compile_output = compile_cmd.output().map_err(|e| {
            PolyglotError::BridgeError {
                lang: "swift".to_string(),
                message: format!("Failed to compile Swift: {}", e),
            }
        })?;

        if !compile_output.status.success() {
            let stderr = String::from_utf8_lossy(&compile_output.stderr);
            return Err(PolyglotError::FunctionCallError {
                lang: "swift".to_string(),
                function: "swiftc".to_string(),
                error: format!("Compilation failed: {}", stderr),
            });
        }

        // Run the compiled executable
        let run_output = Command::new(&exe_file)
            .output()
            .map_err(|e| {
                PolyglotError::BridgeError {
                    lang: "swift".to_string(),
                    message: format!("Failed to run Swift executable: {}", e),
                }
            })?;

        // Clean up
        let _ = std::fs::remove_file(&source_file);
        let _ = std::fs::remove_file(&exe_file);

        if !run_output.status.success() {
            let stderr = String::from_utf8_lossy(&run_output.stderr);
            return Err(PolyglotError::FunctionCallError {
                lang: "swift".to_string(),
                function: "swift run".to_string(),
                error: stderr.to_string(),
            });
        }

        Ok(String::from_utf8_lossy(&run_output.stdout).to_string())
    }

    /// Evaluate Swift code
    pub fn eval(&mut self, code: &str) -> Result<RuntimeValue> {
        let output = if self.use_interpreter {
            self.run_swift_interpreter(code)?
        } else {
            self.compile_and_run(code)?
        };
        self.parse_output(&output)
    }

    /// Call a Swift function (internal)
    pub fn call_swift_function(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let args_str: Vec<String> = args.iter()
            .map(|v| self.runtime_to_swift(v))
            .collect();
        
        let args_str = args_str.join(", ");
        let code = format!("{}({})", func_name, args_str);
        self.eval(&code)
    }

    /// Call a function from a specific module
    pub fn call_fn(&mut self, module: &str, func: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        if !module.is_empty() {
            let full_name = format!("{}:{}", module, func);
            self.call_swift_function(&full_name, args)
        } else {
            self.call_swift_function(func, args)
        }
    }

    /// Parse output from Swift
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

    /// Parse raw Swift output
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

    /// Convert RuntimeValue to Swift syntax
    fn runtime_to_swift(&self, val: &RuntimeValue) -> String {
        match val {
            RuntimeValue::Null => "nil".to_string(),
            RuntimeValue::Bool(b) => b.to_string(),
            RuntimeValue::Int(i) => i.to_string(),
            RuntimeValue::Float(f) => {
                if f.is_nan() {
                    "Double.nan".to_string()
                } else if f.is_infinite() {
                    if f.is_sign_positive() { "Double.infinity" } else { "-Double.infinity" }.to_string()
                } else {
                    f.to_string()
                }
            }
            RuntimeValue::String(s) => format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")),
            RuntimeValue::Bytes(b) => format!("Array({})", 
                serde_json::to_string(b).unwrap_or_else(|_| "[]".to_string())),
            RuntimeValue::Array(arr) => {
                let items: Vec<String> = arr.iter()
                    .map(|v| self.runtime_to_swift(v))
                    .collect();
                format!("[{}]", items.join(", "))
            }
            RuntimeValue::Map(map) => {
                let items: Vec<String> = map.iter()
                    .map(|(k, v)| format!("\"{}\": {}", k, self.runtime_to_swift(v)))
                    .collect();
                format!("[{}]", items.join(", "))
            }
            RuntimeValue::Tuple(tup) => {
                let items: Vec<String> = tup.iter()
                    .map(|v| self.runtime_to_swift(v))
                    .collect();
                format!("({})", items.join(", "))
            }
            _ => "nil".to_string(),
        }
    }

    /// Load a Swift module (compile .swift files) - internal
    pub fn load_module_internal(&mut self, path: &str) -> Result<()> {
        if self.loaded_modules.contains_key(path) {
            return Ok(());
        }

        let source_path = Path::new(path);
        if !source_path.exists() {
            return Err(PolyglotError::ModuleNotFound {
                lang: "swift".to_string(),
                module: path.to_string(),
                error: "File not found".to_string(),
            });
        }

        // Store the module info for later calls
        let module_name = source_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string());

        if !self.swiftc_path.is_empty() {
            // Compile the module
            let temp_dir = self.temp_dir.as_ref().ok_or_else(|| {
                PolyglotError::BridgeError {
                    lang: "swift".to_string(),
                    message: "No temporary directory for compilation".to_string(),
                }
            })?;

            let exe_path = temp_dir.join(format!("{}.exe", module_name));
            
            #[cfg(not(target_os = "windows"))]
            let exe_path = temp_dir.join(&module_name);

            let mut cmd = Command::new(&self.swiftc_path);
            cmd.arg("-o").arg(&exe_path).arg(source_path);
            
            for sp in &self.search_paths {
                cmd.arg("-I").arg(sp);
            }

            let output = cmd.output().map_err(|e| {
                PolyglotError::BridgeError {
                    lang: "swift".to_string(),
                    message: format!("Failed to compile Swift module: {}", e),
                }
            })?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(PolyglotError::FunctionCallError {
                    lang: "swift".to_string(),
                    function: "swiftc".to_string(),
                    error: format!("Compilation failed: {}", stderr),
                });
            }

            self.compiled_modules.insert(module_name.clone(), CompiledModule {
                exe_path,
                source_path: source_path.to_path_buf(),
                compiled_at: std::time::SystemTime::now(),
            });
        }

        self.loaded_modules.insert(path.to_string(), true);
        Ok(())
    }

    /// Call a function from a loaded module
    pub fn call_from_module(&mut self, module: &str, func: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        if let Some(compiled) = self.compiled_modules.get(module) {
            // Run the compiled executable with function name as argument
            let mut cmd = Command::new(&compiled.exe_path);
            cmd.arg("--call").arg(func);
            
            for arg in args {
                cmd.arg(self.runtime_to_swift(arg));
            }

            let output = cmd.output().map_err(|e| {
                PolyglotError::BridgeError {
                    lang: "swift".to_string(),
                    message: format!("Failed to run Swift module: {}", e),
                }
            })?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(PolyglotError::FunctionCallError {
                    lang: "swift".to_string(),
                    function: func.to_string(),
                    error: stderr.to_string(),
                });
            }

            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            return self.parse_output(&stdout);
        }

        // Fall back to interpreter mode
        let args_str: Vec<String> = args.iter()
            .map(|v| self.runtime_to_swift(v))
            .collect();
        let code = format!("import {}\n{}:({})", module, func, args_str.join(", "));
        self.eval(&code)
    }

    /// Get Swift version
    pub fn version(&self) -> Result<String> {
        if !self.swift_path.is_empty() {
            let output = Command::new(&self.swift_path)
                .arg("--version")
                .output()?;
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
        }
        if !self.swiftc_path.is_empty() {
            let output = Command::new(&self.swiftc_path)
                .arg("--version")
                .output()?;
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
        }
        Err(PolyglotError::BridgeError {
            lang: "swift".to_string(),
            message: "Swift not available".to_string(),
        })
    }

    /// Shutdown and cleanup - internal
    pub fn shutdown_internal(&mut self) -> Result<()> {
        // Clean up temporary files
        if let Some(temp_dir) = &self.temp_dir {
            let _ = std::fs::remove_dir_all(temp_dir);
        }
        self.compiled_modules.clear();
        Ok(())
    }
}

impl Default for SwiftBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for SwiftBridge {
    fn drop(&mut self) {
        let _ = self.shutdown_internal();
    }
}

// =====================================================================
// LanguageBridge trait implementation
// =====================================================================

impl crate::polyglot::bridges::LanguageBridge for SwiftBridge {
    fn name(&self) -> &str {
        "swift"
    }

    fn initialize(&mut self) -> Result<()> {
        self.initialize_bridge()
    }

    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        // Handle module.function: or module.function syntax
        let (module, func) = if func_name.contains("::") {
            let parts: Vec<&str> = func_name.splitn(2, "::").collect();
            (parts[0].to_string(), parts[1].to_string())
        } else if func_name.contains('.') {
            let parts: Vec<&str> = func_name.splitn(2, '.').collect();
            (parts[0].to_string(), parts[1].to_string())
        } else {
            (String::new(), func_name.to_string())
        };

        if module.is_empty() {
            self.call_swift_function(func_name, args)
        } else {
            self.call_fn(&module, &func, args)
        }
    }

    fn load_module(&mut self, path: &str) -> Result<()> {
        self.load_module_internal(path)
    }

    fn get_attr(&self, _module: &str, _name: &str) -> Result<RuntimeValue> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "swift".to_string(),
            reason: "get_attr not implemented".to_string(),
        })
    }

    fn set_attr(&mut self, _module: &str, _name: &str, _value: RuntimeValue) -> Result<()> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "swift".to_string(),
            reason: "set_attr not implemented".to_string(),
        })
    }

    fn is_module_loaded(&self, path: &str) -> bool {
        self.loaded_modules.contains_key(path)
    }

    fn shutdown(&mut self) -> Result<()> {
        self.shutdown_internal()
    }
}

// =====================================================================
// Swift-specific helper methods
// =====================================================================

impl SwiftBridge {
    /// Execute Swift code and return the result
    pub fn execute(&mut self, code: &str) -> Result<RuntimeValue> {
        self.eval(code)
    }

    /// Run a Swift script file
    pub fn run_script(&mut self, path: &Path) -> Result<String> {
        if self.swift_path.is_empty() {
            return Err(PolyglotError::BridgeError {
                lang: "swift".to_string(),
                message: "Swift interpreter not available".to_string(),
            });
        }

        let output = Command::new(&self.swift_path)
            .arg(path)
            .output()
            .map_err(|e| PolyglotError::BridgeError {
                lang: "swift".to_string(),
                message: format!("Failed to run Swift script: {}", e),
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(PolyglotError::FunctionCallError {
                lang: "swift".to_string(),
                function: "swift".to_string(),
                error: stderr.to_string(),
            });
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    /// Get Swift runtime info
    pub fn runtime_info(&self) -> RuntimeValue {
        RuntimeValue::Map(std::collections::HashMap::from([
            ("swift_path".to_string(), RuntimeValue::String(self.swift_path.clone())),
            ("swiftc_path".to_string(), RuntimeValue::String(self.swiftc_path.clone())),
            ("use_interpreter".to_string(), RuntimeValue::Bool(self.use_interpreter)),
            ("available".to_string(), RuntimeValue::Bool(self.is_available())),
        ]))
    }

    /// List compiled modules
    pub fn list_modules(&self) -> Vec<String> {
        self.loaded_modules.keys().cloned().collect()
    }

    /// Check if a module is compiled
    pub fn is_module_compiled(&self, name: &str) -> bool {
        self.compiled_modules.contains_key(name)
    }
}
