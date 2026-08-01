// src/polyglot/bridges/julia.rs
//! # Julia Bridge
//!
//! Bridge to Julia using subprocess JSON-RPC communication.
//!
//! ## Architecture
//!
//! - Uses `julia` CLI to execute Julia code
//! - Communicates via JSON-RPC 2.0 over stdin/stdout
//! - Graceful degradation when Julia is not available
//!
//! ## Features
//!
//! - Load Julia packages and .jl files
//! - Call Julia functions with automatic type conversion
//! - Support for Julia's scientific computing (LinearAlgebra, FFT, Optimization)
//! - Native Julia arrays and complex numbers
//!
//! ## Example Usage
//!
//! ```wclang
//! // Load a Julia module
//! julia.load_module("LinearAlgebra")
//!
//! // Call a Julia function
//! let result = julia.call("LinearAlgebra", "det", [matrix])
//!
//! // Evaluate Julia code directly
//! julia.eval("x = 42")
//! ```

#[cfg(feature = "polyglot")]
use std::collections::HashMap;
#[cfg(feature = "polyglot")]
use std::io::{BufRead, BufReader, Write};
#[cfg(feature = "polyglot")]
use std::process::{Child, Stdio};
#[cfg(feature = "polyglot")]
use std::sync::{Arc, RwLock};

use crate::polyglot::runtime_value::{RuntimeValue, JuliaHandle};
use crate::polyglot::error_handling::{PolyglotError, Result};

#[cfg(feature = "polyglot")]
use serde::{Deserialize, Serialize};
#[cfg(feature = "polyglot")]
use serde_json::json;

/// Julia Bridge - enables WClang to interact with Julia via subprocess
#[cfg(feature = "polyglot")]
pub struct JuliaBridge {
    /// Child process for Julia runtime
    process: Option<Child>,
    /// Loaded modules (name -> module info)
    modules: HashMap<String, JuliaModule>,
    /// Whether Julia runtime is available
    runtime_available: bool,
    /// Current request ID for JSON-RPC
    request_id: u64,
    /// Bridge state
    initialized: bool,
    /// Search paths for Julia
    search_paths: Vec<String>,
}

#[cfg(feature = "polyglot")]
struct JuliaModule {
    name: String,
    path: Option<String>,
    functions: Vec<String>,
}

/// Julia runtime info
#[cfg(feature = "polyglot")]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct JsonRpcRequest {
    jsonrpc: String,
    method: String,
    params: serde_json::Value,
    id: u64,
}

#[cfg(feature = "polyglot")]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct JsonRpcResponse {
    jsonrpc: String,
    id: u64,
    result: Option<serde_json::Value>,
    error: Option<JsonRpcError>,
}

#[cfg(feature = "polyglot")]
#[derive(Debug, Clone, Serialize, Deserialize)]
struct JsonRpcError {
    code: i32,
    message: String,
    data: Option<serde_json::Value>,
}

#[cfg(feature = "polyglot")]
impl JuliaBridge {
    /// Create a new Julia bridge
    pub fn new() -> Self {
        JuliaBridge {
            process: None,
            modules: HashMap::new(),
            runtime_available: false,
            request_id: 0,
            initialized: false,
            search_paths: vec![],
        }
    }

    /// Add a search path for Julia modules
    pub fn add_search_path(&mut self, path: &str) {
        self.search_paths.push(path.to_string());
    }

    /// Initialize the Julia runtime
    pub fn init(&mut self) -> Result<()> {
        if self.initialized {
            return Ok(());
        }

        // Check if julia CLI is available
        match std::process::Command::new("julia")
            .arg("--version")
            .output()
        {
            Ok(output) if output.status.success() => {
                let version = String::from_utf8_lossy(&output.stdout);
                tracing::info!("Found Julia runtime: {}", version.trim());
                self.runtime_available = true;
            }
            _ => {
                tracing::warn!("Julia not found - Julia bridge will operate in fallback mode");
                self.runtime_available = false;
            }
        }

        self.initialized = true;
        Ok(())
    }

    /// Initialize alias for compatibility
    pub fn initialize_bridge(&mut self) -> Result<()> {
        self.init()
    }

    /// Evaluate and call a Julia function (module.func(args...))
    pub fn eval_call(&mut self, module: &str, func: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: "julia CLI not available".to_string(),
            });
        }

        // Ensure module is loaded
        if !self.is_module_loaded(module) {
            self.load_module(module)?;
        }

        // Convert args to JSON
        let args_json: Vec<serde_json::Value> = args.iter()
            .map(|v| runtime_value_to_json(v))
            .collect();

        // Build the call expression
        let args_str = args_json.iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(", ");

        let code = format!("{}.{}({})", module, func, args_str);
        self.eval(&code)
    }

    /// Start the Julia subprocess for JSON-RPC communication
    fn start_subprocess(&mut self) -> Result<()> {
        if self.process.is_some() {
            return Ok(());
        }

        // Create a Julia script that implements JSON-RPC
        let script = r#"
using Pkg

# Ensure JSON.jl is available
try
    using JSON
catch
    Pkg.add("JSON")
    using JSON
end

# Module for WClang bridge
module WClangJuliaBridge

using JSON

mutable struct BridgeState
    loaded_modules::Vector{Symbol}
    loaded_files::Dict{String, Any}
    function BridgeState()
        new(Vector{Symbol}(), Dict{String, Any}())
    end
end

const state = BridgeState()

function handle_request(method::String, params::Vector{Any})
    try
        if method == "load_module"
            if length(params) < 1
                return error("Module name required")
            end
            mod_name = string(params[1])
            # Try to load the module
            if !(Symbol(mod_name) in state.loaded_modules)
                try
                    @eval using $(Symbol(mod_name))
                    push!(state.loaded_modules, Symbol(mod_name))
                catch e
                    return error("Failed to load module: $mod_name - $e")
                end
            end
            return Dict("success" => true, "module" => mod_name)
            
        elseif method == "load_file"
            if length(params) < 1
                return error("File path required")
            end
            file_path = string(params[1])
            if haskey(state.loaded_files, file_path)
                return Dict("success" => true, "already_loaded" => true)
            end
            try
                result = include(file_path)
                state.loaded_files[file_path] = result
                return Dict("success" => true, "result" => repr(result))
            catch e
                return error("Failed to load file: $file_path - $e")
            end
            
        elseif method == "call_function"
            if length(params) < 2
                return error("Module and function name required")
            end
            mod_name = Symbol(string(params[1]))
            func_name = Symbol(string(params[2]))
            args = length(params) > 2 ? params[3] : []
            
            if !(mod_name in state.loaded_modules)
                try
                    @eval using $(mod_name)
                    push!(state.loaded_modules, mod_name)
                catch e
                    return error("Module not loaded: $mod_name")
                end
            end
            
            mod = getfield(Main, mod_name)
            func = getfield(mod, func_name)
            result = func(args...)
            return Dict("success" => true, "result" => repr(result))
            
        elseif method == "eval"
            if length(params) < 1
                return error("Code required")
            end
            code = string(params[1])
            try
                result = eval(Meta.parse(code))
                return Dict("success" => true, "result" => repr(result))
            catch e
                return error("Eval failed: $e")
            end
            
        elseif method == "get_array"
            if length(params) < 2
                return error("Module and array name required")
            end
            mod_name = Symbol(string(params[1]))
            arr_name = Symbol(string(params[2]))
            
            if !(mod_name in state.loaded_modules)
                try
                    @eval using $(mod_name)
                    push!(state.loaded_modules, mod_name)
                catch
                end
            end
            
            mod = getfield(Main, mod_name)
            arr = getfield(mod, arr_name)
            
            # Convert to JSON-serializable format
            if ndims(arr) == 1
                return Dict("success" => true, "data" => Array(arr), "shape" => [length(arr)])
            elseif ndims(arr) == 2
                return Dict("success" => true, "data" => Array(arr), "shape" => [size(arr)...])
            else
                return Dict("success" => true, "data" => Array(arr), "shape" => [size(arr)...])
            end
            
        elseif method == "set_global"
            if length(params) < 3
                return error("Module, name, and value required")
            end
            mod_name = Symbol(string(params[1]))
            var_name = Symbol(string(params[2]))
            value = params[3]
            
            mod = getfield(Main, mod_name)
            setfield!(mod, var_name, value)
            return Dict("success" => true)
            
        elseif method == "list_functions"
            if length(params) < 1
                return error("Module name required")
            end
            mod_name = Symbol(string(params[1]))
            
            if !(mod_name in state.loaded_modules)
                try
                    @eval using $(mod_name)
                    push!(state.loaded_modules, mod_name)
                catch e
                    return error("Module not loaded: $mod_name")
                end
            end
            
            mod = getfield(Main, mod_name)
            exports = names(mod, all=false)
            funcs = [string(f) for f in exports if isa(getfield(mod, f), Function)]
            return Dict("success" => true, "functions" => funcs)
            
        else
            return error("Unknown method: $method")
        end
    catch e
        return error(string(e))
    end
end

# JSON-RPC server loop
const JSONRPC_ID = Ref{UInt64}(0)

while !eof(stdin)
    global JSONRPC_ID
    line = readline(stdin)
    if isempty(line) || strip(line) == ""
        continue
    end
    
    try
        request = JSON.parse(line)
        method = get(request, "method", "")
        params = get(request, "params", Any[])
        id = get(request, "id", 0)
        
        result = handle_request(method, params)
        
        if isa(result, Exception)
            response = Dict(
                "jsonrpc" => "2.0",
                "id" => id,
                "error" => Dict(
                    "code" => -32603,
                    "message" => string(result)
                )
            )
        else
            response = Dict(
                "jsonrpc" => "2.0",
                "id" => id,
                "result" => result
            )
        end
        
        println(stdout, JSON.json(response))
        flush(stdout)
    catch e
        response = Dict(
            "jsonrpc" => "2.0",
            "id" => JSONRPC_ID[],
            "error" => Dict(
                "code" => -32700,
                "message" => "Parse error: $(string(e))"
            )
        )
        println(stdout, JSON.json(response))
        flush(stdout)
    end
end
"#;

        // Write script to temp file
        let temp_dir = std::env::temp_dir();
        let script_path = temp_dir.join("wclang_julia_bridge.jl");
        
        std::fs::write(&script_path, script)
            .map_err(|e| PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: format!("Failed to write script: {}", e),
            })?;

        // Start Julia with the script
        let mut cmd = std::process::Command::new("julia");
        cmd.arg("--startup-file=no")
            .arg(&script_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        // Add search paths
        for path in &self.search_paths {
            cmd.env("JULIA_LOAD_PATH", path);
        }

        match cmd.spawn() {
            Ok(child) => {
                self.process = Some(child);
                Ok(())
            }
            Err(e) => {
                tracing::warn!("Failed to start Julia subprocess: {}", e);
                self.process = None;
                Ok(())
            }
        }
    }

    /// Send a JSON-RPC request and get response
    fn send_rpc(&mut self, method: &str, params: Vec<serde_json::Value>) -> Result<serde_json::Value> {
        self.request_id += 1;
        let id = self.request_id;

        let request = JsonRpcRequest {
            jsonrpc: "2.0".to_string(),
            method: method.to_string(),
            params: json!(params),
            id,
        };

        let request_str = serde_json::to_string(&request)
            .map_err(|e| PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: format!("Failed to serialize request: {}", e),
            })?;

        // Ensure process is running
        if self.process.is_none() {
            self.start_subprocess()?;
        }

        if let Some(ref mut child) = self.process {
            let stdin = child.stdin.as_mut()
                .ok_or_else(|| PolyglotError::BridgeError {
                    lang: "julia".to_string(),
                    message: "Failed to access stdin".to_string(),
                })?;

            stdin.write_all(format!("{}\n", request_str).as_bytes())
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "julia".to_string(),
                    message: format!("Failed to write request: {}", e),
                })?;
            stdin.flush()
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "julia".to_string(),
                    message: format!("Failed to flush: {}", e),
                })?;

            // Read response
            let stdout = child.stdout.as_mut()
                .ok_or_else(|| PolyglotError::BridgeError {
                    lang: "julia".to_string(),
                    message: "Failed to access stdout".to_string(),
                })?;

            let mut reader = BufReader::new(stdout);
            let mut response_line = String::new();
            reader.read_line(&mut response_line)
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "julia".to_string(),
                    message: format!("Failed to read response: {}", e),
                })?;

            let response: JsonRpcResponse = serde_json::from_str(&response_line)
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "julia".to_string(),
                    message: format!("Failed to parse response: {} - {}", e, response_line),
                })?;

            if let Some(error) = response.error {
                return Err(PolyglotError::FunctionCallError {
                    lang: "julia".to_string(),
                    function: method.to_string(),
                    error: error.message,
                });
            }

            response.result.ok_or_else(|| PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: "No result in response".to_string(),
            })
        } else {
            Err(PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: "Julia subprocess not available".to_string(),
            })
        }
    }

    /// Load a Julia module/package
    pub fn load_module(&mut self, module_name: &str) -> Result<()> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: "julia CLI not available".to_string(),
            });
        }

        let result = self.send_rpc("load_module", vec![json!(module_name)])?;
        
        if let Some(success) = result.get("success").and_then(|v| v.as_bool()) {
            if success {
                self.modules.insert(module_name.to_string(), JuliaModule {
                    name: module_name.to_string(),
                    path: None,
                    functions: Vec::new(),
                });
                return Ok(());
            }
        }

        Err(PolyglotError::ModuleNotFound {
            lang: "julia".to_string(),
            module: module_name.to_string(),
            error: "Failed to load module".to_string(),
        })
    }

    /// Load a Julia file
    pub fn load_file(&mut self, path: &str) -> Result<()> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: "julia CLI not available".to_string(),
            });
        }

        let result = self.send_rpc("load_file", vec![json!(path)])?;
        
        if let Some(success) = result.get("success").and_then(|v| v.as_bool()) {
            if success {
                return Ok(());
            }
        }

        let error_msg = result.get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown error")
            .to_string();

        Err(PolyglotError::BridgeError {
            lang: "julia".to_string(),
            message: error_msg,
        })
    }

    /// Call a Julia function
    pub fn call_function(
        &mut self,
        module: &str,
        function: &str,
        args: &[RuntimeValue],
    ) -> Result<RuntimeValue> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: "julia CLI not available".to_string(),
            });
        }

        let args_json: Vec<serde_json::Value> = args.iter()
            .map(|v| runtime_value_to_json(v))
            .collect();

        let result = self.send_rpc("call_function", vec![
            json!(module),
            json!(function),
            json!(args_json),
        ])?;

        json_to_runtime_value(&result)
    }

    /// Call a Julia function (convenience wrapper matching LanguageBridge)
    pub fn call(&mut self, module: &str, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        self.call_function(module, func_name, args)
    }

    /// Evaluate Julia code directly
    pub fn eval(&mut self, code: &str) -> Result<RuntimeValue> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: "julia CLI not available".to_string(),
            });
        }

        let result = self.send_rpc("eval", vec![json!(code)])?;
        json_to_runtime_value(&result)
    }

    /// Get an array from Julia
    pub fn get_array(&mut self, module: &str, name: &str) -> Result<RuntimeValue> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: "julia CLI not available".to_string(),
            });
        }

        let result = self.send_rpc("get_array", vec![json!(module), json!(name)])?;
        
        if let Some(success) = result.get("success").and_then(|v| v.as_bool()) {
            if success {
                if let Some(data) = result.get("data") {
                    return json_to_runtime_value(data);
                }
            }
        }

        Err(PolyglotError::BridgeError {
            lang: "julia".to_string(),
            message: "Failed to get array".to_string(),
        })
    }

    /// List functions in a module
    pub fn list_functions(&mut self, module: &str) -> Result<Vec<String>> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: "julia CLI not available".to_string(),
            });
        }

        let result = self.send_rpc("list_functions", vec![json!(module)])?;
        
        if let Some(functions) = result.get("functions").and_then(|v| v.as_array()) {
            let funcs: Vec<String> = functions.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect();
            return Ok(funcs);
        }

        Err(PolyglotError::BridgeError {
            lang: "julia".to_string(),
            message: "Failed to list functions".to_string(),
        })
    }

    /// Check if a module is loaded
    pub fn is_module_loaded(&self, name: &str) -> bool {
        self.modules.contains_key(name)
    }

    /// Get loaded module info
    pub fn get_module_info(&self, name: &str) -> Option<&JuliaModule> {
        self.modules.get(name)
    }

    /// Shutdown the bridge
    pub fn shutdown(&mut self) -> Result<()> {
        if let Some(mut child) = self.process.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.modules.clear();
        self.initialized = false;
        Ok(())
    }
}

impl Default for JuliaBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for JuliaBridge {
    fn drop(&mut self) {
        let _ = self.shutdown_internal();
    }
}

// ─────────────────────────────────────────────────────────────────
// JSON-RPC Value Conversion
// ─────────────────────────────────────────────────────────────────

#[cfg(feature = "polyglot")]
fn runtime_value_to_json(val: &RuntimeValue) -> serde_json::Value {
    match val {
        RuntimeValue::Null => serde_json::Value::Null,
        RuntimeValue::Bool(b) => serde_json::json!(*b),
        RuntimeValue::Int(i) => serde_json::json!(*i),
        RuntimeValue::Float(f) => serde_json::json!(*f),
        RuntimeValue::String(s) => serde_json::json!(s),
        RuntimeValue::Bytes(b) => {
            let arr: Vec<serde_json::Value> = b.iter().map(|x| serde_json::json!(x)).collect();
            serde_json::json!({ "bytes": arr, "type": "Vector{UInt8}" })
        }
        RuntimeValue::Array(arr) => {
            let v: Vec<serde_json::Value> = arr.iter().map(runtime_value_to_json).collect();
            serde_json::json!(v)
        }
        RuntimeValue::Map(map) => {
            let obj: serde_json::Map<String, serde_json::Value> = map.iter()
                .map(|(k, v)| (k.clone(), runtime_value_to_json(v)))
                .collect();
            serde_json::json!(obj)
        }
        RuntimeValue::Tuple(tup) => {
            let v: Vec<serde_json::Value> = tup.iter().map(runtime_value_to_json).collect();
            serde_json::json!(v)
        }
        RuntimeValue::Julia(handle) => {
            serde_json::json!({ "julia_handle": handle.ptr })
        }
        RuntimeValue::Tensor(t) => {
            serde_json::json!({
                "ptr": t.ptr,
                "shape": t.shape,
                "dtype": t.dtype,
                "source": t.source_lang
            })
        }
        _ => serde_json::json!(null),
    }
}

#[cfg(feature = "polyglot")]
fn json_to_runtime_value(val: &serde_json::Value) -> Result<RuntimeValue> {
    match val {
        serde_json::Value::Null => Ok(RuntimeValue::Null),
        serde_json::Value::Bool(b) => Ok(RuntimeValue::Bool(*b)),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(RuntimeValue::Int(i))
            } else if let Some(f) = n.as_f64() {
                Ok(RuntimeValue::Float(f))
            } else {
                Ok(RuntimeValue::Null)
            }
        }
        serde_json::Value::String(s) => Ok(RuntimeValue::String(s.clone())),
        serde_json::Value::Array(arr) => {
            let values: std::result::Result<Vec<RuntimeValue>, _> = arr.iter()
                .map(json_to_runtime_value)
                .collect();
            Ok(RuntimeValue::Array(values?))
        }
        serde_json::Value::Object(obj) => {
            // Check for success field first
            if let Some(success) = obj.get("success").and_then(|v| v.as_bool()) {
                if success {
                    // Try to extract result
                    if let Some(result) = obj.get("result") {
                        return json_to_runtime_value(result);
                    }
                    // Check for array data
                    if let Some(data) = obj.get("data") {
                        if let Ok(arr) = json_to_runtime_value(data) {
                            return Ok(arr);
                        }
                    }
                    return Ok(RuntimeValue::Null);
                } else {
                    // Error case
                    let msg = obj.get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Unknown error");
                    return Err(PolyglotError::BridgeError {
                        lang: "julia".to_string(),
                        message: msg.to_string(),
                    });
                }
            }
            
            let mut map = std::collections::HashMap::new();
            for (k, v) in obj {
                map.insert(k.clone(), json_to_runtime_value(v)?);
            }
            Ok(RuntimeValue::Map(map))
        }
    }
}

// ─────────────────────────────────────────────────────────────────
// LanguageBridge Implementation
// ─────────────────────────────────────────────────────────────────

#[cfg(feature = "polyglot")]
impl super::LanguageBridge for JuliaBridge {
    fn name(&self) -> &str {
        "julia"
    }

    fn initialize(&mut self) -> Result<()> {
        self.init()
    }

    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        // Parse func_name as "Module.function" or just "function"
        let parts: Vec<&str> = func_name.split('.').collect();
        
        if parts.len() == 1 {
            // Just a function name - eval it
            let args_json: Vec<serde_json::Value> = args.iter()
                .map(|v| runtime_value_to_json(v))
                .collect();
            let args_str = args_json.iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            let code = format!("{}({})", func_name, args_str);
            return self.eval(&code);
        }

        let module = parts[..parts.len() - 1].join(".");
        let function = *parts.last().unwrap();

        self.eval_call(&module, function, args)
    }

    fn load_module(&mut self, path: &str) -> Result<()> {
        // Delegate to internal implementation (renamed to avoid conflict)
        self.load_module_internal(path)
    }

    fn get_attr(&self, _module: &str, _name: &str) -> Result<RuntimeValue> {
        Err(PolyglotError::Unsupported {
            operation: "get_attr".to_string(),
            reason: "Use get_array or eval instead".to_string(),
        })
    }

    fn set_attr(&mut self, _module: &str, _name: &str, _value: RuntimeValue) -> Result<()> {
        Err(PolyglotError::Unsupported {
            operation: "set_attr".to_string(),
            reason: "Use set_global via eval instead".to_string(),
        })
    }

    fn is_module_loaded(&self, path: &str) -> bool {
        self.modules.contains_key(path)
    }

    fn shutdown(&mut self) -> Result<()> {
        self.shutdown_internal()
    }
}

// ─────────────────────────────────────────────────────────────────
// Internal method aliases to avoid trait recursion
// ─────────────────────────────────────────────────────────────────

impl JuliaBridge {
    /// Internal load_module implementation
    fn load_module_internal(&mut self, module_name: &str) -> Result<()> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "julia".to_string(),
                message: "julia CLI not available".to_string(),
            });
        }

        let result = self.send_rpc("load_module", vec![json!(module_name)])?;
        
        if let Some(success) = result.get("success").and_then(|v| v.as_bool()) {
            if success {
                self.modules.insert(module_name.to_string(), JuliaModule {
                    name: module_name.to_string(),
                    path: None,
                    functions: Vec::new(),
                });
                return Ok(());
            }
        }

        Err(PolyglotError::ModuleNotFound {
            lang: "julia".to_string(),
            module: module_name.to_string(),
            error: "Failed to load module".to_string(),
        })
    }

    /// Internal shutdown implementation
    fn shutdown_internal(&mut self) -> Result<()> {
        if let Some(mut child) = self.process.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.modules.clear();
        self.initialized = false;
        Ok(())
    }
}

// ─────────────────────────────────────────────────────────────────
// Placeholder for non-polyglot builds
// ─────────────────────────────────────────────────────────────────

#[cfg(not(feature = "polyglot"))]
pub struct JuliaBridge {
    _placeholder: (),
}

#[cfg(not(feature = "polyglot"))]
impl JuliaBridge {
    pub fn new() -> Self {
        JuliaBridge { _placeholder: () }
    }

    pub fn initialize(&mut self) -> Result<()> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "julia".to_string(),
            reason: "polyglot feature not enabled".to_string(),
        })
    }

    pub fn load_module(&mut self, _path: &str) -> Result<()> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "julia".to_string(),
            reason: "polyglot feature not enabled".to_string(),
        })
    }
}

#[cfg(not(feature = "polyglot"))]
impl Default for JuliaBridge {
    fn default() -> Self { Self::new() }
}
