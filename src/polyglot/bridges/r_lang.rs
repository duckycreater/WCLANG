// src/polyglot/bridges/r_lang.rs
//! # R Bridge
//!
//! Bridge to R using subprocess + JSON-RPC communication.
//! Uses JSON for data exchange between WClang and R.
//!
//! ## Features
//!
//! - Call R functions from WClang
//! - Load R packages and scripts
//! - Variable exchange via JSON
//! - Graceful degradation when R isn't installed
//!
//! ## Usage
//!
//! ```wclang
//! // Import from R
//! from r "stats" as stats
//!
//! // Use R functions
//! let result = r.call("lm", [x, y])
//! let fitted = stats.predict(model, new_data)
//! ```

use crate::polyglot::runtime_value::{RuntimeValue, RObject};
use crate::polyglot::error_handling::{PolyglotError, Result};
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::io::{BufRead, BufReader, Write};
use std::sync::{Arc, RwLock};

/// R Bridge - enables WClang to interact with R
pub struct RBridge {
    /// Rscript command path
    rscript_path: String,
    /// Current R environment
    environment: REnvironment,
    /// R libraries
    libraries: HashMap<String, String>,
    /// Loaded packages
    loaded_packages: HashMap<String, bool>,
    /// Loaded source files
    loaded_sources: HashMap<String, bool>,
    /// Request ID counter
    request_id: Arc<RwLock<u64>>,
    /// R_HOME path if detected
    r_home: Option<String>,
}

/// R evaluation context
pub struct REnvironment {
    /// Global environment variables
    globals: HashMap<String, RuntimeValue>,
    /// Working directory
    working_dir: Option<String>,
}

impl REnvironment {
    pub fn new() -> Self {
        REnvironment {
            globals: HashMap::new(),
            working_dir: None,
        }
    }
}

impl Default for REnvironment {
    fn default() -> Self {
        Self::new()
    }
}

impl RBridge {
    /// Create a new R bridge
    pub fn new() -> Self {
        RBridge {
            rscript_path: String::new(),
            environment: REnvironment::new(),
            libraries: HashMap::new(),
            loaded_packages: HashMap::new(),
            loaded_sources: HashMap::new(),
            request_id: Arc::new(RwLock::new(0)),
            r_home: None,
        }
    }

    /// Initialize R runtime
    pub fn initialize(&mut self) -> Result<()> {
        // Detect R installation
        if let Some(r_home) = Self::detect_r_home() {
            self.r_home = Some(r_home.clone());
            self.rscript_path = format!("{}/bin/Rscript", r_home);
        } else if Command::new("Rscript")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            self.rscript_path = "Rscript".to_string();
        } else {
            return Err(PolyglotError::BridgeNotAvailable {
                lang: "r".to_string(),
                reason: "R is not installed or not in PATH".to_string(),
            });
        }

        // Test R connection
        self.test_connection()?;
        Ok(())
    }

    /// Detect R_HOME environment variable or common locations
    fn detect_r_home() -> Option<String> {
        // Check R_HOME environment variable
        if let Ok(r_home) = std::env::var("R_HOME") {
            if std::path::Path::new(&r_home).exists() {
                return Some(r_home);
            }
        }

        // Check common installation paths on Windows
        let program_files = std::env::var("ProgramFiles").ok();
        let program_files_x86 = std::env::var("ProgramFiles(x86)").ok();

        for base in program_files.iter().chain(program_files_x86.iter()) {
            let r_path = format!("{}\\R", base);
            if std::path::Path::new(&r_path).exists() {
                // Find the latest R version
                if let Ok(entries) = std::fs::read_dir(&r_path) {
                    let versions: Vec<_> = entries
                        .filter_map(|e| e.ok())
                        .filter(|e| {
                            let name = e.file_name();
                            let name = name.to_string_lossy();
                            name.starts_with("R-") && e.path().is_dir()
                        })
                        .collect();
                    
                    if let Some(newest) = versions.into_iter().max_by_key(|e| {
                        e.file_name().to_string_lossy().to_string()
                    }) {
                        return Some(newest.path().to_string_lossy().to_string());
                    }
                }
            }
        }

        None
    }

    /// Test the R connection
    fn test_connection(&self) -> Result<()> {
        let script = r#"
library(jsonlite)
cat(toJSON("ok"), "\n")
"#;
        let output = self.run_r_script(script)?;
        if !output.trim().contains("ok") {
            return Err(PolyglotError::BridgeError {
                lang: "r".to_string(),
                message: "R connection test failed".to_string(),
            });
        }
        Ok(())
    }

    /// Get the next request ID
    fn next_request_id(&self) -> u64 {
        let mut id = self.request_id.write().unwrap();
        *id += 1;
        *id
    }

    /// Run an R script and get output
    fn run_r_script(&self, script: &str) -> Result<String> {
        let mut cmd = Command::new(&self.rscript_path);
        cmd.args(["--vanilla", "-e", script]);
        cmd.stdin(Stdio::null());

        let output = cmd.output().map_err(|e| {
            PolyglotError::BridgeError {
                lang: "r".to_string(),
                message: format!("Failed to execute R script: {}", e),
            }
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(PolyglotError::FunctionCallError {
                lang: "r".to_string(),
                function: "Rscript".to_string(),
                error: stderr.to_string(),
            });
        }

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        Ok(stdout)
    }

    /// Run R script with stdin/stdout communication
    fn run_r_script_with_io(&self, script: &str) -> Result<String> {
        use std::process::{ChildStdin, ChildStdout};

        let mut cmd = Command::new(&self.rscript_path);
        cmd.args(["--vanilla", "-e", script]);
        cmd.stdin(Stdio::piped());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|e| {
            PolyglotError::BridgeError {
                lang: "r".to_string(),
                message: format!("Failed to start R: {}", e),
            }
        })?;

        // Write input if needed
        if let Some(ref mut stdin) = child.stdin {
            // stdin is handled by the script itself
            let _ = stdin;
        }

        let output = child.wait_with_output().map_err(|e| {
            PolyglotError::BridgeError {
                lang: "r".to_string(),
                message: format!("Failed to wait for R: {}", e),
            }
        })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(PolyglotError::FunctionCallError {
                lang: "r".to_string(),
                function: "Rscript".to_string(),
                error: stderr.to_string(),
            });
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    /// Evaluate R expression
    pub fn eval(&mut self, code: &str) -> Result<RuntimeValue> {
        // Wrap in jsonlite toJSON for proper JSON output
        let script = format!(
            r#"library(jsonlite); cat(toJSON({}, auto_unbox=TRUE), "\n")"#,
            code
        );
        
        let output = self.run_r_script(&script)?;
        self.parse_json_output(&output)
    }

    /// Parse JSON output from R
    fn parse_json_output(&self, output: &str) -> Result<RuntimeValue> {
        let trimmed = output.trim();
        if trimmed.is_empty() || trimmed == "null" {
            return Ok(RuntimeValue::Null);
        }

        // Try to parse as JSON
        match serde_json::from_str::<serde_json::Value>(trimmed) {
            Ok(val) => self.json_to_runtime(&val),
            Err(_) => self.parse_raw_value(trimmed),
        }
    }

    /// Convert serde_json::Value to RuntimeValue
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

    /// Parse raw R output
    fn parse_raw_value(&self, s: &str) -> Result<RuntimeValue> {
        let s = s.trim();
        
        if s.is_empty() || s == "NULL" || s == "NA" {
            return Ok(RuntimeValue::Null);
        }

        // Try boolean
        if s == "TRUE" || s == "True" || s == "true" {
            return Ok(RuntimeValue::Bool(true));
        }
        if s == "FALSE" || s == "False" || s == "false" {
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

        // Try array/matrix format
        if s.starts_with("c(") && s.ends_with(')') {
            let inner = &s[2..s.len()-1];
            let values: std::result::Result<Vec<RuntimeValue>, _> = inner
                .split(',')
                .map(|v| self.parse_raw_value(v.trim()))
                .collect();
            if let Ok(arr) = values {
                return Ok(RuntimeValue::Array(arr));
            }
        }

        // Return as string
        Ok(RuntimeValue::String(s.to_string()))
    }

    /// Call an R function
    pub fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let args_str: Vec<String> = args.iter()
            .map(|v| self.runtime_to_r(v))
            .collect();
        
        let args_str = args_str.join(", ");
        let code = format!("{}({})", func_name, args_str);
        self.eval(&code)
    }

    /// Convert RuntimeValue to R syntax
    fn runtime_to_r(&self, val: &RuntimeValue) -> String {
        match val {
            RuntimeValue::Null => "NULL".to_string(),
            RuntimeValue::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
            RuntimeValue::Int(i) => i.to_string(),
            RuntimeValue::Float(f) => {
                if f.is_nan() {
                    "NaN".to_string()
                } else if f.is_infinite() {
                    if f.is_sign_positive() { "Inf" } else { "-Inf" }.to_string()
                } else {
                    f.to_string()
                }
            }
            RuntimeValue::String(s) => format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")),
            RuntimeValue::Bytes(b) => format!("rawToChar(as.raw({}))", 
                serde_json::to_string(b).unwrap_or_else(|_| "c()".to_string())),
            RuntimeValue::Array(arr) => {
                let items: Vec<String> = arr.iter()
                    .map(|v| self.runtime_to_r(v))
                    .collect();
                format!("c({})", items.join(", "))
            }
            RuntimeValue::Map(map) => {
                let items: Vec<String> = map.iter()
                    .map(|(k, v)| format!("\"{}\" = {}", k, self.runtime_to_r(v)))
                    .collect();
                format!("list({})", items.join(", "))
            }
            RuntimeValue::Tuple(tup) => {
                let items: Vec<String> = tup.iter()
                    .map(|v| self.runtime_to_r(v))
                    .collect();
                format!("list({})", items.join(", "))
            }
            _ => "NULL".to_string(),
        }
    }

    /// Load an R source file
    pub fn load_module(&mut self, path: &str) -> Result<()> {
        if self.loaded_sources.contains_key(path) {
            return Ok(());
        }

        let script = format!("source('{}')", path.replace('\\', "/"));
        self.run_r_script(&script)?;
        self.loaded_sources.insert(path.to_string(), true);
        Ok(())
    }

    /// Load an R package
    pub fn load_package(&mut self, package: &str) -> Result<()> {
        if self.loaded_packages.contains_key(package) {
            return Ok(());
        }

        let script = format!("library('{}')", package);
        match self.run_r_script(&script) {
            Ok(_) => {
                self.loaded_packages.insert(package.to_string(), true);
                Ok(())
            }
            Err(e) => Err(PolyglotError::ModuleNotFound {
                lang: "r".to_string(),
                module: package.to_string(),
                error: format!("Package not found or failed to load: {:?}", e),
            }),
        }
    }

    /// Call a function from a specific module
    pub fn call_fn(&mut self, module: &str, func: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        if !module.is_empty() {
            // Load package first if needed
            if !self.loaded_packages.contains_key(module) {
                self.load_package(module)?;
            }
            let full_name = format!("{}::{}", module, func);
            self.call(&full_name, args)
        } else {
            self.call(func, args)
        }
    }

    /// Get a variable from R global environment
    pub fn get_var(&mut self, name: &str) -> Result<RuntimeValue> {
        if let Some(val) = self.environment.globals.get(name) {
            return Ok(val.clone());
        }
        self.eval(name)
    }

    /// Set a variable in R global environment
    pub fn set_var(&mut self, name: &str, value: RuntimeValue) -> Result<()> {
        let r_value = self.runtime_to_r(&value);
        let script = format!("{} <- {}", name, r_value);
        self.run_r_script(&script)?;
        self.environment.globals.insert(name.to_string(), value);
        Ok(())
    }

    /// Install an R package
    pub fn install_package(&mut self, package: &str) -> Result<()> {
        let script = format!("install.packages('{}')", package);
        self.run_r_script(&script)?;
        Ok(())
    }

    /// Get R version
    pub fn version(&self) -> Result<String> {
        let output = self.run_r_script("R.version.string")?;
        Ok(output.trim().to_string())
    }

    /// Get R_HOME path
    pub fn r_home(&self) -> Option<&str> {
        self.r_home.as_deref()
    }

    /// Check if a package is loaded
    pub fn is_package_loaded(&self, package: &str) -> bool {
        self.loaded_packages.contains_key(package)
    }
}

impl Default for RBridge {
    fn default() -> Self {
        Self::new()
    }
}

// ─────────────────────────────────────────────────────────────────
// LanguageBridge Implementation
// ─────────────────────────────────────────────────────────────────

impl super::LanguageBridge for RBridge {
    fn name(&self) -> &str {
        "r"
    }

    fn initialize(&mut self) -> Result<()> {
        // Detect R installation
        if let Some(r_home) = Self::detect_r_home() {
            self.r_home = Some(r_home.clone());
            self.rscript_path = format!("{}/bin/Rscript", r_home);
        } else if Command::new("Rscript")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            self.rscript_path = "Rscript".to_string();
        } else {
            return Err(PolyglotError::BridgeNotAvailable {
                lang: "r".to_string(),
                reason: "R is not installed or not in PATH".to_string(),
            });
        }

        // Test R connection
        self.test_connection()?;
        Ok(())
    }

    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        // Parse func_name as "pkg.func" or just "func"
        let parts: Vec<&str> = func_name.split('.').collect();

        if parts.len() == 1 {
            RBridge::call(self, func_name, args)
        } else {
            let module = parts[..parts.len() - 1].join(".");
            let function = parts.last().unwrap();
            self.call_fn(&module, function, args)
        }
    }

    fn load_module(&mut self, path: &str) -> Result<()> {
        // Try as package first, then as source file
        if path.ends_with(".R") || path.ends_with(".r") {
            if self.loaded_sources.contains_key(path) {
                return Ok(());
            }
            let script = format!("source('{}')", path.replace('\\', "/"));
            self.run_r_script(&script)?;
            self.loaded_sources.insert(path.to_string(), true);
            Ok(())
        } else {
            self.load_package(path)
        }
    }

    fn get_attr(&self, _module: &str, _name: &str) -> Result<RuntimeValue> {
        Err(PolyglotError::Unsupported {
            operation: "get_attr".to_string(),
            reason: "Use get_var instead".to_string(),
        })
    }

    fn set_attr(&mut self, _module: &str, _name: &str, _value: RuntimeValue) -> Result<()> {
        Err(PolyglotError::Unsupported {
            operation: "set_attr".to_string(),
            reason: "Use set_var instead".to_string(),
        })
    }

    fn is_module_loaded(&self, path: &str) -> bool {
        self.loaded_packages.contains_key(path) || self.loaded_sources.contains_key(path)
    }

    fn shutdown(&mut self) -> Result<()> {
        // R subprocesses don't need explicit shutdown
        Ok(())
    }
}
