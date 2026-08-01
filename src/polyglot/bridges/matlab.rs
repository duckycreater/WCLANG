// src/polyglot/bridges/matlab.rs
//! # MATLAB Bridge
//!
//! Bridge to MATLAB using subprocess + JSON-RPC communication.
//! Falls back to Octave (open-source MATLAB alternative) if MATLAB is not available.
//!
//! ## Features
//!
//! - Call MATLAB/Octave functions from WClang
//! - Variable exchange via JSON
//! - Graceful degradation when runtime isn't installed
//!
//! ## Usage
//!
//! ```wclang
//! // Import from MATLAB
//! from matlab "signal_processing" as sig
//!
//! // Use MATLAB functions
//! let filtered = sig.bandpass(input, 0.1, 0.4)
//! let result = matlab.call("fft", [data])
//! ```

use crate::polyglot::runtime_value::RuntimeValue;
use crate::polyglot::error_handling::{PolyglotError, Result};
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::io::{BufRead, BufReader, Write};
use std::sync::{Arc, RwLock};

/// MATLAB Bridge - enables WClang to interact with MATLAB/Octave
pub struct MatlabBridge {
    /// Command to run (matlab or octave)
    command: String,
    /// MATLAB/Octave process handle
    process: Option<std::process::Child>,
    /// Current workspace variables
    workspace: HashMap<String, RuntimeValue>,
    /// Loaded modules
    loaded_modules: HashMap<String, bool>,
    /// Use Octave fallback
    use_octave: bool,
    /// Request ID counter
    request_id: Arc<RwLock<u64>>,
}

impl MatlabBridge {
    /// Create a new MATLAB bridge
    pub fn new() -> Self {
        MatlabBridge {
            command: String::new(),
            process: None,
            workspace: HashMap::new(),
            loaded_modules: HashMap::new(),
            use_octave: false,
            request_id: Arc::new(RwLock::new(0)),
        }
    }

    /// Initialize MATLAB Engine
    pub fn initialize_bridge(&mut self) -> Result<()> {
        // First try MATLAB, then fall back to Octave
        if Self::check_matlab_available() {
            self.command = "matlab".to_string();
            self.use_octave = false;
        } else if Self::check_octave_available() {
            self.command = "octave".to_string();
            self.use_octave = true;
        } else {
            return Err(PolyglotError::BridgeNotAvailable {
                lang: "matlab".to_string(),
                reason: "Neither MATLAB nor Octave is installed".to_string(),
            });
        }

        // Start the process
        self.start_process()?;
        Ok(())
    }

    /// Check if MATLAB is available
    fn check_matlab_available() -> bool {
        Command::new("matlab")
            .arg("-batch")
            .arg("exit")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Check if Octave is available
    fn check_octave_available() -> bool {
        Command::new("octave")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Start the MATLAB/Octave subprocess
    fn start_process(&mut self) -> Result<()> {
        let mut cmd = if self.use_octave {
            let mut c = Command::new("octave");
            c.args(["--interactive", "--quiet"]);
            c
        } else {
            let mut c = Command::new("matlab");
            c.args(["-batch", "start"]);
            c
        };

        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let child = cmd.spawn().map_err(|e| {
            PolyglotError::BridgeError {
                lang: "matlab".to_string(),
                message: format!("Failed to start {}: {}", self.command, e),
            }
        })?;

        self.process = Some(child);
        Ok(())
    }

    /// Get the next request ID
    fn next_request_id(&self) -> u64 {
        let mut id = self.request_id.write().unwrap();
        *id += 1;
        *id
    }

    /// Execute MATLAB/Octave code and get result
    fn execute_code(&mut self, code: &str) -> Result<String> {
        if let Some(ref mut child) = self.process {
            let stdin = child.stdin.as_mut().ok_or_else(|| {
                PolyglotError::BridgeError {
                    lang: "matlab".to_string(),
                    message: "Failed to access stdin".to_string(),
                }
            })?;

            let mut full_code = String::new();
            
            if self.use_octave {
                // Octave: output JSON format
                full_code.push_str("format json; disp(jsonencode(");
                full_code.push_str(code);
                full_code.push_str(")); format default;\n");
            } else {
                // MATLAB: use jsonencode
                full_code.push_str("format compact; disp(jsonencode(");
                full_code.push_str(code);
                full_code.push_str(")); format loose;\n");
            }

            stdin.write_all(full_code.as_bytes()).map_err(|e| {
                PolyglotError::BridgeError {
                    lang: "matlab".to_string(),
                    message: format!("Failed to write to MATLAB: {}", e),
                }
            })?;
            stdin.flush().map_err(|e| {
                PolyglotError::BridgeError {
                    lang: "matlab".to_string(),
                    message: format!("Failed to flush MATLAB stdin: {}", e),
                }
            })?;

            // Read output
            let stdout = child.stdout.as_mut().ok_or_else(|| {
                PolyglotError::BridgeError {
                    lang: "matlab".to_string(),
                    message: "Failed to access stdout".to_string(),
                }
            })?;

            let reader = BufReader::new(stdout);
            let mut output_lines = Vec::new();
            
            for line in reader.lines() {
                let line = line.map_err(|e| {
                    PolyglotError::BridgeError {
                        lang: "matlab".to_string(),
                        message: format!("Failed to read MATLAB output: {}", e),
                    }
                })?;
                
                // Skip empty lines and MATLAB startup output
                if line.trim().is_empty() {
                    continue;
                }
                
                // Stop at typical MATLAB prompt or error indicators
                if line.starts_with(">>") || line.starts_with("octave") {
                    break;
                }
                
                output_lines.push(line);
            }

            let output = output_lines.join("\n");
            Ok(output)
        } else {
            Err(PolyglotError::BridgeError {
                lang: "matlab".to_string(),
                message: "MATLAB process not started".to_string(),
            })
        }
    }

    /// Evaluate a MATLAB expression
    pub fn eval(&mut self, code: &str) -> Result<RuntimeValue> {
        let output = self.execute_code(code)?;
        self.parse_json_output(&output)
    }

    /// Parse JSON output from MATLAB/Octave
    fn parse_json_output(&self, output: &str) -> Result<RuntimeValue> {
        let trimmed = output.trim();
        if trimmed.is_empty() || trimmed == "[]" || trimmed == "{}" {
            return Ok(RuntimeValue::Null);
        }

        // Try to parse as raw value
        self.parse_raw_value(trimmed)
    }

    /// Parse raw MATLAB/Octave output
    fn parse_raw_value(&self, s: &str) -> Result<RuntimeValue> {
        let s = s.trim();
        
        // Try boolean
        if s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("yes") {
            return Ok(RuntimeValue::Bool(true));
        }
        if s.eq_ignore_ascii_case("false") || s.eq_ignore_ascii_case("no") {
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

        // Try array of numbers
        if s.starts_with('[') && s.ends_with(']') {
            let inner = &s[1..s.len()-1];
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

    /// Call a MATLAB function
    pub fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        // Build argument string
        let args_str: Vec<String> = args.iter()
            .map(|v| self.runtime_to_matlab(v))
            .collect();
        
        let args_str = args_str.join(", ");
        let code = format!("{}({})", func_name, args_str);
        self.eval(&code)
    }

    /// Convert RuntimeValue to MATLAB syntax
    fn runtime_to_matlab(&self, val: &RuntimeValue) -> String {
        match val {
            RuntimeValue::Null => "[]".to_string(),
            RuntimeValue::Bool(b) => if *b { "true".to_string() } else { "false".to_string() },
            RuntimeValue::Int(i) => i.to_string(),
            RuntimeValue::Float(f) => f.to_string(),
            RuntimeValue::String(s) => format!("\"{}\"", s.replace('"', "\\\"")),
            RuntimeValue::Bytes(b) => format!("uint8({})", serde_json::to_string(b).unwrap_or_default()),
            RuntimeValue::Array(arr) => {
                let items: Vec<String> = arr.iter()
                    .map(|v| self.runtime_to_matlab(v))
                    .collect();
                format!("[{}]", items.join(", "))
            }
            RuntimeValue::Map(map) => {
                let items: Vec<String> = map.iter()
                    .map(|(k, v)| format!("\"{}\": {}", k, self.runtime_to_matlab(v)))
                    .collect();
                format!("struct({})", items.join(", "))
            }
            RuntimeValue::Tuple(tup) => {
                let items: Vec<String> = tup.iter()
                    .map(|v| self.runtime_to_matlab(v))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
            _ => "[]".to_string(),
        }
    }

    /// Put a variable into MATLAB workspace
    pub fn put_variable(&mut self, name: &str, value: RuntimeValue) -> Result<()> {
        let matlab_val = self.runtime_to_matlab(&value);
        let code = format!("{} = {};", name, matlab_val);
        self.execute_code(&code)?;
        self.workspace.insert(name.to_string(), value);
        Ok(())
    }

    /// Get a variable from MATLAB workspace
    pub fn get_variable(&mut self, name: &str) -> Result<RuntimeValue> {
        if let Some(val) = self.workspace.get(name) {
            return Ok(val.clone());
        }
        
        let code = name.to_string();
        let output = self.execute_code(&code)?;
        let val = self.parse_json_output(&output)?;
        self.workspace.insert(name.to_string(), val.clone());
        Ok(val)
    }

    /// Load a MATLAB script or function file
    pub fn load_module(&mut self, path: &str) -> Result<()> {
        if self.loaded_modules.contains_key(path) {
            return Ok(());
        }

        let code = if path.ends_with(".m") {
            format!("run('{}');", path.replace('\\', "/"))
        } else {
            format!("addpath('{}');", path.replace('\\', "/"))
        };

        self.execute_code(&code)?;
        self.loaded_modules.insert(path.to_string(), true);
        Ok(())
    }

    /// Call a function from a specific module
    pub fn call_fn(&mut self, module: &str, func: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        if !module.is_empty() {
            let full_name = format!("{}.{}", module, func);
            self.call(&full_name, args)
        } else {
            self.call(func, args)
        }
    }

    /// Check if the bridge is using Octave
    pub fn is_octave(&self) -> bool {
        self.use_octave
    }

    /// Get the runtime name
    pub fn runtime_name(&self) -> &str {
        if self.use_octave { "octave" } else { "matlab" }
    }

    /// Shutdown the MATLAB process
    pub fn shutdown(&mut self) -> Result<()> {
        if let Some(mut child) = self.process.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        Ok(())
    }
}

impl Default for MatlabBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MatlabBridge {
    fn drop(&mut self) {
        let _ = self.shutdown_internal();
    }
}

// =====================================================================
// MATLAB-specific helper methods
// =====================================================================

impl MatlabBridge {
    /// Wrapper for trait compatibility - calls internal implementation
    pub fn load_module_internal(&mut self, path: &str) -> Result<()> {
        if self.loaded_modules.contains_key(path) {
            return Ok(());
        }

        let code = if path.ends_with(".m") {
            format!("run('{}');", path.replace('\\', "/"))
        } else {
            format!("addpath('{}');", path.replace('\\', "/"))
        };

        self.execute_code(&code)?;
        self.loaded_modules.insert(path.to_string(), true);
        Ok(())
    }

    /// Wrapper for trait compatibility - calls shutdown
    pub fn shutdown_internal(&mut self) -> Result<()> {
        if let Some(mut child) = self.process.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        Ok(())
    }

    /// Evaluate a MATLAB function call with arguments
    pub fn eval_matlab_function(&mut self, func_path: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        // Build argument string
        let args_str: Vec<String> = args.iter()
            .map(|v| self.runtime_to_matlab(v))
            .collect();

        let args_str = args_str.join(", ");

        // Handle module.function or just function syntax
        let code = if func_path.contains('.') {
            let parts: Vec<&str> = func_path.splitn(2, '.').collect();
            if parts.len() == 2 {
                format!("{}({})", func_path.replace('.', "."), args_str)
            } else {
                format!("{}({})", func_path, args_str)
            }
        } else {
            format!("{}({})", func_path, args_str)
        };

        self.eval(&code)
    }
}

// =====================================================================
// LanguageBridge trait implementation
// =====================================================================

impl crate::polyglot::bridges::LanguageBridge for MatlabBridge {
    fn name(&self) -> &str {
        "matlab"
    }

    fn initialize(&mut self) -> Result<()> {
        self.initialize_bridge()
    }

    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        self.eval_matlab_function(func_name, args)
    }

    fn load_module(&mut self, path: &str) -> Result<()> {
        self.load_module_internal(path)
    }

    fn get_attr(&self, _module: &str, _name: &str) -> Result<RuntimeValue> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "matlab".to_string(),
            reason: "get_attr not implemented".to_string(),
        })
    }

    fn set_attr(&mut self, _module: &str, _name: &str, _value: RuntimeValue) -> Result<()> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "matlab".to_string(),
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
