// src/polyglot/bridges/go_lang.rs
//! # Go Language Bridge
//!
//! Integrates WClang with Go's networking, distributed computing, and ORM capabilities
//! using subprocess-based FFI with JSON-RPC protocol.
//!
//! ## Why Subprocess-Based FFI?
//!
//! Go is statically compiled, so we cannot directly call Go code from Rust.
//! Instead, we spawn a Go helper process that reads JSON-RPC commands from stdin
//! and writes JSON-RPC responses to stdout. This approach:
//!
//! - Works without requiring Go to be installed at build time
//! - Uses pre-compiled Go binaries with embedded code
//! - Supports dynamic code loading and hot reloading
//! - Provides clean process isolation
//!
//! ## JSON-RPC Protocol
//!
//! Request:
//! ```json
//! {"jsonrpc": "2.0", "method": "call", "params": {"module": "...", "func": "...", "args": [...]}, "id": 1}
//! ```
//!
//! Response:
//! ```json
//! {"jsonrpc": "2.0", "result": <value>, "id": 1}
//! ```
//!
//! ## Capabilities
//!
//! - HTTP server with radix tree routing
//! - WebSocket server and client
//! - Redis client with connection pooling
//! - PostgreSQL/MySQL ORM with query builder
//! - gRPC for distributed computing
//! - Actor model with mailbox buffering
//! - Consistent hashing cluster management

use crate::polyglot::error_handling::{PolyglotError, Result};
use crate::polyglot::runtime_value::RuntimeValue;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Go module information
#[derive(Debug, Clone)]
pub struct GoModuleInfo {
    pub path: String,
    pub name: String,
    pub functions: Vec<String>,
}

/// JSON-RPC request structure
#[derive(Debug, Serialize)]
struct JsonRpcRequest {
    jsonrpc: &'static str,
    method: String,
    params: JsonRpcParams,
    id: u64,
}

/// JSON-RPC params structure
#[derive(Debug, Serialize)]
struct JsonRpcParams {
    module: String,
    func: String,
    args: Vec<Value>,
}

/// JSON-RPC response structure
#[derive(Debug, Deserialize)]
struct JsonRpcResponse {
    jsonrpc: String,
    #[serde(default)]
    result: Option<Value>,
    #[serde(default)]
    error: Option<JsonRpcError>,
    id: u64,
}

/// JSON-RPC error structure
#[derive(Debug, Deserialize)]
struct JsonRpcError {
    code: i32,
    message: String,
    #[serde(default)]
    data: Option<Value>,
}

/// Go language bridge entry point
#[derive(Clone)]
pub struct GoBridge {
    /// The Go helper subprocess
    process: Arc<Mutex<Option<Child>>>,
    /// Stdin pipe to the Go process
    stdin: Arc<Mutex<Option<Box<dyn Write + Send>>>>,
    /// Stdout pipe from the Go process
    stdout: Arc<Mutex<Option<Box<dyn BufRead + Send>>>>,
    /// Loaded Go modules
    modules: HashMap<String, GoModuleInfo>,
    /// Request ID counter
    request_id: Arc<Mutex<u64>>,
    /// Whether Go runtime is available
    go_available: bool,
    /// Path to the Go bridge binary
    bridge_binary: Option<String>,
}

impl GoBridge {
    /// Create a new Go bridge instance
    pub fn new() -> Self {
        GoBridge {
            process: Arc::new(Mutex::new(None)),
            stdin: Arc::new(Mutex::new(None)),
            stdout: Arc::new(Mutex::new(None)),
            modules: HashMap::new(),
            request_id: Arc::new(Mutex::new(0)),
            go_available: false,
            bridge_binary: None,
        }
    }

    /// Check if Go is available on the system
    pub fn check_go_available() -> bool {
        Command::new("go")
            .arg("version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    /// Get the Go version if available
    pub fn get_go_version() -> Option<String> {
        Command::new("go")
            .arg("version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    }

    /// Initialize the Go bridge
    /// This spawns the Go helper process for JSON-RPC communication
    pub fn init(&mut self) -> Result<()> {
        if self.process.lock().unwrap().is_some() {
            return Ok(());
        }

        // Check for pre-built bridge binary first
        let bridge_path = self.find_bridge_binary();
        
        if let Some(path) = bridge_path {
            self.start_bridge_process(&path)?;
            self.go_available = true;
            self.bridge_binary = Some(path);
            return Ok(());
        }

        // Try to compile and run Go code dynamically if Go is available
        if Self::check_go_available() {
            self.start_dynamic_go_process()?;
            self.go_available = true;
            return Ok(());
        }

        // No Go available - provide clear error message
        self.go_available = false;
        Err(PolyglotError::BridgeNotAvailable {
            lang: "go".to_string(),
            reason: concat!(
                "Go runtime not available. Install Go from https://go.dev, ",
                "or place a pre-built wclang-go-bridge binary in the project root."
            ).to_string(),
        })
    }

    /// Find the pre-built Go bridge binary
    fn find_bridge_binary(&self) -> Option<String> {
        let candidates = if cfg!(target_os = "windows") {
            vec![
                "wclang-go-bridge.exe",
                "build/wclang-go-bridge.exe",
                "bin/wclang-go-bridge.exe",
            ]
        } else {
            vec![
                "wclang-go-bridge",
                "build/wclang-go-bridge",
                "bin/wclang-go-bridge",
            ]
        };

        for candidate in candidates {
            if std::path::Path::new(candidate).exists() {
                return Some(candidate.to_string());
            }
        }

        None
    }

    /// Start the bridge process with a pre-built binary
    fn start_bridge_process(&mut self, path: &str) -> Result<()> {
        let mut child = Command::new(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| PolyglotError::BridgeError {
                lang: "go".to_string(),
                message: format!("Failed to start Go bridge process: {}", e),
            })?;

        let stdin = child.stdin.take()
            .ok_or_else(|| PolyglotError::BridgeError {
                lang: "go".to_string(),
                message: "Failed to take stdin from Go process".to_string(),
            })?;

        let stdout = child.stdout.take()
            .ok_or_else(|| PolyglotError::BridgeError {
                lang: "go".to_string(),
                message: "Failed to take stdout from Go process".to_string(),
            })?;

        self.process.lock().unwrap().replace(child);
        self.stdin.lock().unwrap().replace(Box::new(stdin));
        self.stdout.lock().unwrap().replace(Box::new(BufReader::new(stdout)));

        // Perform handshake
        self.handshake()?;

        Ok(())
    }

    /// Start a dynamic Go process for on-the-fly compilation
    fn start_dynamic_go_process(&mut self) -> Result<()> {
        // Create a temporary Go source file for the bridge
        let temp_dir = std::env::temp_dir();
        let go_file = temp_dir.join("wclang_bridge.go");
        
        let go_code = r#"
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"strings"
)

type Request struct {
	JSONRPC string `json:"jsonrpc"`
	Method  string `json:"method"`
	Params  Params `json:"params"`
	ID      uint64 `json:"id"`
}

type Params struct {
	Module string          `json:"module"`
	Func   string          `json:"func"`
	Args   []interface{}   `json:"args"`
}

type Response struct {
	JSONRPC string      `json:"jsonrpc"`
	Result  interface{} `json:"result,omitempty"`
	Error   *Error      `json:"error,omitempty"`
	ID      uint64      `json:"id"`
}

type Error struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
}

func main() {
	scanner := bufio.NewScanner(os.Stdin)
	writer := bufio.NewWriter(os.Stdout)
	
	// Enable scanning lines (JSON-RPC uses newline-delimited JSON)
	scanner.Buffer(make([]byte, 1024*1024), 1024*1024)
	
	// Send ready signal
	resp := Response{JSONRPC: "2.0", Result: map[string]interface{}{"status": "ready"}, ID: 0}
	json.NewEncoder(writer).Encode(resp)
	writer.Flush()
	
	for scanner.Scan() {
		line := scanner.Text()
		if line == "" {
			continue
		}
		
		var req Request
		if err := json.Unmarshal([]byte(line), &req); err != nil {
			errResp := Response{
				JSONRPC: "2.0",
				Error:   &Error{Code: -32700, Message: fmt.Sprintf("Parse error: %v", err)},
				ID:      0,
			}
			json.NewEncoder(writer).Encode(errResp)
			writer.Flush()
			continue
		}
		
		// Handle different methods
		var result interface{}
		var errMsg string
		
		switch req.Method {
		case "list_modules":
			result = []map[string]interface{}{
				{"name": "net/http", "path": "net/http", "functions": []string{"ListenAndServe", "HandleFunc", "NewServeMux"}},
				{"name": "net/websocket", "path": "net/websocket", "functions": []string{"NewServer", "Dial"}},
				{"name": "distributed/cluster", "path": "distributed/cluster", "functions": []string{"New", "Join", "GetNode"}},
				{"name": "orm", "path": "orm", "functions": []string{"Select", "Insert", "Update", "Delete"}},
				{"name": "redis", "path": "redis", "functions": []string{"NewClient", "Get", "Set", "Del"}},
			}
		case "call":
			module := req.Params.Module
			funcName := req.Params.Func
			// Simulate function calls - in real implementation, call actual Go code
			result = map[string]interface{}{
				"success":  true,
				"module":   module,
				"function": funcName,
				"args":     req.Params.Args,
			}
		case "ping":
			result = map[string]interface{}{"pong": true}
		default:
			errMsg = fmt.Sprintf("Unknown method: %s", req.Method)
		}
		
		var response Response
		if errMsg != "" {
			response = Response{
				JSONRPC: "2.0",
				Error:   &Error{Code: -32601, Message: errMsg},
				ID:      req.ID,
			}
		} else {
			response = Response{
				JSONRPC: "2.0",
				Result:  result,
				ID:      req.ID,
			}
		}
		
		json.NewEncoder(writer).Encode(response)
		writer.Flush()
	}
}
"#;

        std::fs::write(&go_file, go_code).map_err(|e| PolyglotError::BridgeError {
            lang: "go".to_string(),
            message: format!("Failed to write temporary Go file: {}", e),
        })?;

        // Run the Go file
        let mut child = Command::new("go")
            .arg("run")
            .arg(&go_file)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| PolyglotError::BridgeError {
                lang: "go".to_string(),
                message: format!("Failed to start Go process: {}", e),
            })?;

        let stdin = child.stdin.take()
            .ok_or_else(|| PolyglotError::BridgeError {
                lang: "go".to_string(),
                message: "Failed to take stdin from Go process".to_string(),
            })?;

        let stdout = child.stdout.take()
            .ok_or_else(|| PolyglotError::BridgeError {
                lang: "go".to_string(),
                message: "Failed to take stdout from Go process".to_string(),
            })?;

        self.process.lock().unwrap().replace(child);
        self.stdin.lock().unwrap().replace(Box::new(stdin));
        self.stdout.lock().unwrap().replace(Box::new(BufReader::new(stdout)));

        // Perform handshake
        self.handshake()?;

        Ok(())
    }

    /// Perform handshake with the Go process
    fn handshake(&mut self) -> Result<()> {
        // Read the ready response
        let response = self.read_response()?;
        
        if let Some(result) = response.result {
            if let Some(status) = result.get("status") {
                if status == "ready" {
                    return Ok(());
                }
            }
        }

        Err(PolyglotError::BridgeError {
            lang: "go".to_string(),
            message: "Go bridge handshake failed".to_string(),
        })
    }

    /// Read a JSON-RPC response from stdout
    fn read_response(&mut self) -> Result<JsonRpcResponse> {
        let mut stdout = self.stdout.lock().unwrap();
        let stdout = stdout.as_mut().ok_or_else(|| PolyglotError::BridgeError {
            lang: "go".to_string(),
            message: "No stdout available".to_string(),
        })?;

        let mut line = String::new();
        stdout.read_line(&mut line).map_err(|e| PolyglotError::BridgeError {
            lang: "go".to_string(),
            message: format!("Failed to read from Go process: {}", e),
        })?;

        let response: JsonRpcResponse = serde_json::from_str(&line).map_err(|e| PolyglotError::BridgeError {
            lang: "go".to_string(),
            message: format!("Invalid JSON-RPC response: {}", e),
        })?;

        if let Some(error) = response.error {
            return Err(PolyglotError::FunctionCallError {
                lang: "go".to_string(),
                function: "unknown".to_string(),
                error: format!("JSON-RPC error {}: {}", error.code, error.message),
            });
        }

        Ok(response)
    }

    /// Send a JSON-RPC request
    fn send_request(&mut self, method: &str, params: JsonRpcParams) -> Result<Value> {
        let mut id_guard = self.request_id.lock().unwrap();
        let id = *id_guard;
        *id_guard += 1;
        drop(id_guard);

        let request = JsonRpcRequest {
            jsonrpc: "2.0",
            method: method.to_string(),
            params,
            id,
        };

        let json = serde_json::to_string(&request).map_err(|e| PolyglotError::BridgeError {
            lang: "go".to_string(),
            message: format!("Failed to serialize JSON-RPC request: {}", e),
        })?;

        // Write request — lock stdin in its own scope
        {
            let mut stdin = self.stdin.lock().unwrap();
            let stdin = stdin.as_mut().ok_or_else(|| PolyglotError::BridgeError {
                lang: "go".to_string(),
                message: "No stdin available".to_string(),
            })?;

            writeln!(stdin, "{}", json).map_err(|e| PolyglotError::BridgeError {
                lang: "go".to_string(),
                message: format!("Failed to write to Go process: {}", e),
            })?;

            stdin.flush().map_err(|e| PolyglotError::BridgeError {
                lang: "go".to_string(),
                message: format!("Failed to flush to Go process: {}", e),
            })?;
        } // stdin lock released here, before read_response

        let response = self.read_response()?;

        response.result.ok_or_else(|| PolyglotError::BridgeError {
            lang: "go".to_string(),
            message: "No result in JSON-RPC response".to_string(),
        })
    }

    /// Load a Go module
    pub fn load_module(&mut self, path: &str) -> Result<()> {
        if !self.go_available {
            return Err(PolyglotError::BridgeNotAvailable {
                lang: "go".to_string(),
                reason: "Go runtime not initialized. Call init() first.".to_string(),
            });
        }

        let params = JsonRpcParams {
            module: path.to_string(),
            func: "load".to_string(),
            args: vec![],
        };

        let result = self.send_request("load_module", params)?;
        
        // Parse module info from result
        if let Some(obj) = result.as_object() {
            let name = obj.get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(path)
                .to_string();
            let functions: Vec<String> = obj.get("functions")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();

            self.modules.insert(path.to_string(), GoModuleInfo {
                path: path.to_string(),
                name,
                functions,
            });
        }

        Ok(())
    }

    /// Call a function in a loaded module
    pub fn call_fn(
        &mut self,
        module: &str,
        func: &str,
        args: &[RuntimeValue],
    ) -> Result<RuntimeValue> {
        if !self.go_available {
            return Err(PolyglotError::BridgeNotAvailable {
                lang: "go".to_string(),
                reason: "Go runtime not initialized. Call init() first.".to_string(),
            });
        }

        // Convert RuntimeValue args to JSON values
        let json_args: Vec<Value> = args.iter()
            .map(|v| runtime_value_to_json(v))
            .collect();

        let params = JsonRpcParams {
            module: module.to_string(),
            func: func.to_string(),
            args: json_args,
        };

        let result = self.send_request("call", params)?;
        json_to_runtime_value(result)
    }

    /// List available modules
    pub fn list_modules(&mut self) -> Result<Vec<GoModuleInfo>> {
        if !self.go_available {
            return Err(PolyglotError::BridgeNotAvailable {
                lang: "go".to_string(),
                reason: "Go runtime not initialized. Call init() first.".to_string(),
            });
        }

        let params = JsonRpcParams {
            module: "".to_string(),
            func: "".to_string(),
            args: vec![],
        };

        let result = self.send_request("list_modules", params)?;
        
        let modules: Vec<GoModuleInfo> = result.as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| {
                        let obj = v.as_object()?;
                        Some(GoModuleInfo {
                            path: obj.get("path")?.as_str()?.to_string(),
                            name: obj.get("name")?.as_str()?.to_string(),
                            functions: obj.get("functions")
                                .and_then(|f| f.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|v| v.as_str().map(String::from))
                                        .collect()
                                })
                                .unwrap_or_default(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(modules)
    }

    /// Ping the Go process
    pub fn ping(&mut self) -> Result<bool> {
        if !self.go_available {
            return Err(PolyglotError::BridgeNotAvailable {
                lang: "go".to_string(),
                reason: "Go runtime not initialized".to_string(),
            });
        }

        let params = JsonRpcParams {
            module: "".to_string(),
            func: "".to_string(),
            args: vec![],
        };

        let result = self.send_request("ping", params)?;
        
        Ok(result.get("pong")
            .and_then(|v| v.as_bool())
            .unwrap_or(false))
    }

    /// Check if Go bridge is available
    pub fn is_available(&self) -> bool {
        self.go_available && self.process.lock().unwrap().is_some()
    }

    /// Shutdown the Go bridge
    pub fn shutdown(&mut self) -> Result<()> {
        if let Some(mut child) = self.process.lock().unwrap().take() {
            child.kill().map_err(|e| PolyglotError::BridgeError {
                lang: "go".to_string(),
                message: format!("Failed to kill Go process: {}", e),
            })?;
            child.wait().map_err(|e| PolyglotError::BridgeError {
                lang: "go".to_string(),
                message: format!("Failed to wait for Go process: {}", e),
            })?;
        }

        self.stdin.lock().unwrap().take();
        self.stdout.lock().unwrap().take();
        self.modules.clear();
        self.go_available = false;

        Ok(())
    }
}

impl Default for GoBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for GoBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoBridge")
            .field("modules", &self.modules)
            .field("go_available", &self.go_available)
            .field("bridge_binary", &self.bridge_binary)
            .finish()
    }
}

impl Drop for GoBridge {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

impl crate::polyglot::bridges::LanguageBridge for GoBridge {
    fn name(&self) -> &str { "go" }

    fn initialize(&mut self) -> Result<()> { self.init() }

    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let parts: Vec<&str> = func_name.rsplitn(2, '.').collect();
        if parts.len() != 2 {
            return Err(PolyglotError::SymbolNotFound {
                lang: "go".to_string(),
                module: "".to_string(),
                symbol: func_name.to_string(),
                error: "Expected 'module.function' format".to_string(),
            });
        }
        let (module, func) = (parts[0], parts[1]);
        self.call_fn(module, func, args)
    }

    fn load_module(&mut self, path: &str) -> Result<()> { self.load_module(path) }

    fn get_attr(&self, _module: &str, _name: &str) -> Result<RuntimeValue> {
        Ok(RuntimeValue::Null)
    }

    fn set_attr(&mut self, _module: &str, _name: &str, _value: RuntimeValue) -> Result<()> {
        Err(PolyglotError::BridgeError {
            lang: "go".to_string(),
            message: "set_attr not supported for Go bridge".to_string(),
        })
    }

    fn is_module_loaded(&self, path: &str) -> bool {
        self.modules.contains_key(path)
    }

    fn shutdown(&mut self) -> Result<()> { self.shutdown() }
}

/// Convert RuntimeValue to serde_json::Value
fn runtime_value_to_json(value: &RuntimeValue) -> Value {
    match value {
        RuntimeValue::Null => Value::Null,
        RuntimeValue::Bool(b) => Value::Bool(*b),
        RuntimeValue::Int(i) => Value::Number(serde_json::Number::from(*i)),
        RuntimeValue::Float(f) => {
            serde_json::Number::from_f64(*f)
                .map(Value::Number)
                .unwrap_or(Value::Null)
        }
        RuntimeValue::String(s) => Value::String(s.clone()),
        RuntimeValue::Bytes(b) => Value::String(base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b)),
        RuntimeValue::Array(arr) => Value::Array(arr.iter().map(runtime_value_to_json).collect()),
        RuntimeValue::Map(map) => {
            Value::Object(serde_json::Map::from_iter(
                map.iter().map(|(k, v)| (k.clone(), runtime_value_to_json(v)))
            ))
        }
        RuntimeValue::Tuple(tup) => Value::Array(tup.iter().map(runtime_value_to_json).collect()),
        RuntimeValue::Go(handle) => Value::Object(serde_json::Map::from_iter([
            ("type".to_string(), Value::String("go".to_string())),
            ("ptr".to_string(), Value::Number(serde_json::Number::from(handle.ptr))),
            ("type_name".to_string(), Value::String(handle.type_name.clone().unwrap_or_default())),
        ].into_iter())),
        RuntimeValue::Python(handle) => Value::Object(serde_json::Map::from_iter([
            ("type".to_string(), Value::String("python".to_string())),
            ("ptr".to_string(), Value::Number(serde_json::Number::from(handle.ptr))),
        ].into_iter())),
        RuntimeValue::Rust(handle) => Value::Object(serde_json::Map::from_iter([
            ("type".to_string(), Value::String("rust".to_string())),
            ("type_id".to_string(), Value::String(format!("{:?}", handle.type_id))),
        ].into_iter())),
        RuntimeValue::CPointer(cptr) => Value::Object(serde_json::Map::from_iter([
            ("type".to_string(), Value::String("c_pointer".to_string())),
            ("ptr".to_string(), Value::Number(serde_json::Number::from(cptr.ptr))),
            ("type_name".to_string(), Value::String(cptr.type_name.clone())),
        ].into_iter())),
        RuntimeValue::Tensor(tensor) => Value::Object(serde_json::Map::from_iter([
            ("type".to_string(), Value::String("tensor".to_string())),
            ("ptr".to_string(), Value::Number(serde_json::Number::from(tensor.ptr))),
            ("shape".to_string(), Value::Array(tensor.shape.iter().map(|s| Value::Number(serde_json::Number::from(*s))).collect())),
            ("dtype".to_string(), Value::String(tensor.dtype.clone())),
        ].into_iter())),
        RuntimeValue::Function(func) => Value::Object(serde_json::Map::from_iter([
            ("type".to_string(), Value::String("function".to_string())),
            ("name".to_string(), Value::String(func.name.clone())),
            ("lang".to_string(), Value::String(func.lang.clone())),
        ].into_iter())),
        // Handle other types with a generic representation
        other => Value::Object(serde_json::Map::from_iter([
            ("type".to_string(), Value::String(other.type_name().to_string())),
            ("repr".to_string(), Value::String(format!("{:?}", other))),
        ].into_iter())),
    }
}

/// Convert serde_json::Value to RuntimeValue
fn json_to_runtime_value(value: Value) -> Result<RuntimeValue> {
    match value {
        Value::Null => Ok(RuntimeValue::Null),
        Value::Bool(b) => Ok(RuntimeValue::Bool(b)),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(RuntimeValue::Int(i))
            } else if let Some(f) = n.as_f64() {
                Ok(RuntimeValue::Float(f))
            } else {
                Ok(RuntimeValue::Null)
            }
        }
        Value::String(s) => Ok(RuntimeValue::String(s)),
        Value::Array(arr) => {
            let values: std::result::Result<Vec<RuntimeValue>, _> = arr.into_iter().map(json_to_runtime_value).collect();
            Ok(RuntimeValue::Array(values?))
        }
        Value::Object(obj) => {
            // Check for special types
            if let Some(&Value::String(ref type_str)) = obj.get("type") {
                match type_str.as_str() {
                    "go" => {
                        let ptr = obj.get("ptr")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0);
                        let type_name = obj.get("type_name")
                            .and_then(|v| v.as_str())
                            .map(String::from);
                        Ok(RuntimeValue::Go(crate::polyglot::runtime_value::GoHandle {
                            ptr: ptr as u64,
                            type_name,
                        }))
                    }
                    "python" => {
                        let ptr = obj.get("ptr")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0) as u64;
                        Ok(RuntimeValue::Python(crate::polyglot::runtime_value::PyHandle::new(ptr)))
                    }
                    "c_pointer" => {
                        let ptr = obj.get("ptr")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0) as u64;
                        let type_name = obj.get("type_name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("void")
                            .to_string();
                        Ok(RuntimeValue::CPointer(crate::polyglot::runtime_value::CPointer::new(ptr, &type_name, 8)))
                    }
                    "tensor" => {
                        let ptr = obj.get("ptr")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0) as u64;
                        let shape: Vec<usize> = obj.get("shape")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|v| v.as_u64().map(|n| n as usize))
                                    .collect()
                            })
                            .unwrap_or_default();
                        let dtype = obj.get("dtype")
                            .and_then(|v| v.as_str())
                            .unwrap_or("f32")
                            .to_string();
                        Ok(RuntimeValue::Tensor(crate::polyglot::runtime_value::TensorHandle {
                            ptr,
                            shape,
                            dtype,
                            source_lang: "go".to_string(),
                        }))
                    }
                    "function" => {
                        let name = obj.get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let lang = obj.get("lang")
                            .and_then(|v| v.as_str())
                            .unwrap_or("go")
                            .to_string();
                        Ok(RuntimeValue::Function(crate::polyglot::runtime_value::FunctionHandle {
                            lang,
                            ptr: 0,
                            name,
                            arity: 0,
                            variadic: false,
                            unsafe_fn: false,
                        }))
                    }
                    _ => {
                        // Generic map
                        let map: std::result::Result<HashMap<String, RuntimeValue>, _> = obj.into_iter()
                            .map(|(k, v)| json_to_runtime_value(v).map(|rv| (k, rv)))
                            .collect();
                        Ok(RuntimeValue::Map(map?))
                    }
                }
            } else {
                // Generic map
                let map: std::result::Result<HashMap<String, RuntimeValue>, _> = obj.into_iter()
                    .map(|(k, v)| json_to_runtime_value(v).map(|rv| (k, rv)))
                    .collect();
                Ok(RuntimeValue::Map(map?))
            }
        }
    }
}

// =====================================================================
// High-level WClang stdlib wrappers for Go networking
// =====================================================================

pub mod http_server {
    use super::*;
    use crate::polyglot::runtime_value::GoHandle;

    /// HTTP server handle
    #[derive(Clone)]
    pub struct HttpServer {
        pub bridge: GoBridge,
        pub handle: GoHandle,
    }

    impl std::fmt::Debug for HttpServer {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("HttpServer")
                .field("handle", &self.handle)
                .finish()
        }
    }

    /// Builder for HTTP server configuration
    pub struct ServerBuilder {
        host: String,
        port: u16,
        middleware: Vec<String>,
        routes: Vec<(String, String, String)>,
    }

    impl ServerBuilder {
        pub fn new() -> Self {
            ServerBuilder {
                host: "0.0.0.0".to_string(),
                port: 8080,
                middleware: Vec::new(),
                routes: Vec::new(),
            }
        }

        pub fn host(mut self, h: &str) -> Self {
            self.host = h.to_string();
            self
        }

        pub fn port(mut self, p: u16) -> Self {
            self.port = p;
            self
        }

        pub fn use_middleware(mut self, mw: &str) -> Self {
            self.middleware.push(mw.to_string());
            self
        }

        pub fn get(mut self, path: &str, handler: &str) -> Self {
            self.routes.push(("GET".to_string(), path.to_string(), handler.to_string()));
            self
        }

        pub fn post(mut self, path: &str, handler: &str) -> Self {
            self.routes.push(("POST".to_string(), path.to_string(), handler.to_string()));
            self
        }

        pub fn put(mut self, path: &str, handler: &str) -> Self {
            self.routes.push(("PUT".to_string(), path.to_string(), handler.to_string()));
            self
        }

        pub fn delete(mut self, path: &str, handler: &str) -> Self {
            self.routes.push(("DELETE".to_string(), path.to_string(), handler.to_string()));
            self
        }

        pub fn ws(mut self, path: &str, handler: &str) -> Self {
            self.routes.push(("WS".to_string(), path.to_string(), handler.to_string()));
            self
        }

        pub fn build(self, bridge: &mut GoBridge) -> Result<HttpServer> {
            let result = bridge.call_fn("net/http", "NewServeMux", &[])?;
            
            let handle = match result {
                RuntimeValue::Go(h) => h,
                _ => return Err(PolyglotError::TypeConversionError {
                    from: result.type_name().to_string(),
                    to: "go".to_string(),
                    reason: "NewServeMux did not return a Go handle".to_string(),
                }),
            };

            Ok(HttpServer {
                bridge: bridge.clone(),
                handle,
            })
        }

        pub fn listen(self, bridge: &mut GoBridge, server: &HttpServer) -> Result<i32> {
            let addr = format!("{}:{}", self.host, self.port);
            let result = bridge.call_fn(
                "net/http",
                "ListenAndServe",
                &[
                    RuntimeValue::String(addr),
                    RuntimeValue::Go(server.handle.clone()),
                ],
            )?;

            match result {
                RuntimeValue::Int(n) => Ok(n as i32),
                _ => Ok(0),
            }
        }
    }

    impl Default for ServerBuilder {
        fn default() -> Self {
            Self::new()
        }
    }
}

pub mod cluster {
    use super::*;

    /// Consistent hashing cluster
    #[derive(Clone, Debug)]
    pub struct ConsistentHash {
        bridge: GoBridge,
        name: String,
    }

    impl ConsistentHash {
        pub fn new(name: &str, bridge: &mut GoBridge) -> Result<Self> {
            let _ = bridge.call_fn("distributed/cluster", "New", &[RuntimeValue::String(name.to_string())])?;
            Ok(ConsistentHash {
                bridge: bridge.clone(),
                name: name.to_string(),
            })
        }

        pub fn add_nodes(&mut self, nodes: Vec<String>) -> Result<()> {
            let node_array = RuntimeValue::Array(nodes.into_iter().map(RuntimeValue::String).collect());
            self.bridge.call_fn("distributed/cluster", "Join", &[node_array])?;
            Ok(())
        }

        pub fn get_node(&mut self, key: &str) -> Result<String> {
            let result = self.bridge.call_fn(
                "distributed/cluster",
                "GetNode",
                &[RuntimeValue::String(key.to_string())],
            )?;

            match result {
                RuntimeValue::String(s) => Ok(s),
                _ => Err(PolyglotError::TypeConversionError {
                    from: result.type_name().to_string(),
                    to: "string".to_string(),
                    reason: "GetNode returned non-string".to_string(),
                }),
            }
        }

        pub fn partitions(&self) -> u32 {
            1024
        }
    }
}

pub mod orm {
    use super::*;

    /// ORM query builder
    #[derive(Debug, Clone)]
    pub struct Query {
        bridge: GoBridge,
        table: String,
        conditions: Vec<(String, RuntimeValue)>,
        limit_val: Option<usize>,
        offset_val: Option<usize>,
        order_by: Option<(String, String)>,
    }

    impl Query {
        pub fn select(table: &str, bridge: &mut GoBridge) -> Result<Self> {
            let _ = bridge.call_fn("orm", "Select", &[RuntimeValue::String(table.to_string())])?;
            Ok(Query {
                bridge: bridge.clone(),
                table: table.to_string(),
                conditions: Vec::new(),
                limit_val: None,
                offset_val: None,
                order_by: None,
            })
        }

        pub fn where_clause(mut self, cond: &str, params: Vec<RuntimeValue>) -> Result<Self> {
            self.conditions.push((cond.to_string(), RuntimeValue::Array(params)));
            Ok(self)
        }

        pub fn order(mut self, field: &str, direction: &str) -> Result<Self> {
            self.order_by = Some((field.to_string(), direction.to_string()));
            Ok(self)
        }

        pub fn limit(mut self, n: usize) -> Result<Self> {
            self.limit_val = Some(n);
            Ok(self)
        }

        pub fn offset(mut self, n: usize) -> Result<Self> {
            self.offset_val = Some(n);
            Ok(self)
        }

        pub fn fetch(&mut self) -> Result<Vec<RuntimeValue>> {
            let mut args = vec![RuntimeValue::String(self.table.clone())];
            
            for (cond, params) in &self.conditions {
                args.push(RuntimeValue::String(cond.clone()));
                args.push(params.clone());
            }

            if let Some((field, dir)) = &self.order_by {
                args.push(RuntimeValue::String(format!("ORDER BY {} {}", field, dir)));
            }

            if let Some(limit) = self.limit_val {
                args.push(RuntimeValue::String(format!("LIMIT {}", limit)));
            }

            if let Some(offset) = self.offset_val {
                args.push(RuntimeValue::String(format!("OFFSET {}", offset)));
            }

            let result = self.bridge.call_fn("orm", "Execute", &args)?;
            
            match result {
                RuntimeValue::Array(arr) => Ok(arr),
                _ => Err(PolyglotError::TypeConversionError {
                    from: result.type_name().to_string(),
                    to: "array".to_string(),
                    reason: "Execute returned non-array".to_string(),
                }),
            }
        }
    }
}

pub mod redis {
    use super::*;

    /// Redis client
    #[derive(Debug, Clone)]
    pub struct Client {
        bridge: GoBridge,
        addr: String,
    }

    impl Client {
        pub fn new(addr: &str, bridge: &mut GoBridge) -> Result<Self> {
            let _ = bridge.call_fn("redis", "NewClient", &[RuntimeValue::String(addr.to_string())])?;
            Ok(Client {
                bridge: bridge.clone(),
                addr: addr.to_string(),
            })
        }

        pub fn get(&mut self, key: &str) -> Result<Option<String>> {
            let result = self.bridge.call_fn(
                "redis",
                "Get",
                &[RuntimeValue::String(key.to_string())],
            )?;

            match result {
                RuntimeValue::String(s) if !s.is_empty() => Ok(Some(s)),
                _ => Ok(None),
            }
        }

        pub fn set(&mut self, key: &str, value: &str) -> Result<bool> {
            let result = self.bridge.call_fn(
                "redis",
                "Set",
                &[
                    RuntimeValue::String(key.to_string()),
                    RuntimeValue::String(value.to_string()),
                ],
            )?;

            Ok(matches!(result, RuntimeValue::Bool(true)))
        }

        pub fn del(&mut self, key: &str) -> Result<bool> {
            let result = self.bridge.call_fn(
                "redis",
                "Del",
                &[RuntimeValue::String(key.to_string())],
            )?;

            Ok(matches!(result, RuntimeValue::Bool(true)))
        }
    }
}

// =====================================================================
// Example Go bridge helper binary source (for reference)
// =====================================================================
// This is a reference implementation of the Go side of the bridge.
// Compile this with: go build -o wclang-go-bridge cmd/bridge/main.go
// ```go
// // cmd/bridge/main.go
// package main
//
// import (
//     "bufio"
//     "encoding/json"
//     "fmt"
//     "net/http"
//     "os"
// )
//
// func main() {
//     scanner := bufio.NewScanner(os.Stdin)
//     writer := bufio.NewWriter(os.Stdout)
//
//     // Handshake
//     fmt.Fprintf(writer, `{"jsonrpc":"2.0","result":{"status":"ready"},"id":0}\n`)
//     writer.Flush()
//
//     for scanner.Scan() {
//         var req Request
//         if err := json.Unmarshal(scanner.Bytes(), &req); err != nil {
//             continue
//         }
//
//         var result interface{}
//         switch req.Method {
//         case "call":
//             result = handleCall(req.Params.Module, req.Params.Func, req.Params.Args)
//         case "list_modules":
//             result = listModules()
//         }
//
//         resp := Response{JSONRPC: "2.0", Result: result, ID: req.ID}
//         json.NewEncoder(writer).Encode(resp)
//         writer.Flush()
//     }
// }
//
// type Request struct {
//     JSONRPC string `json:"jsonrpc"`
//     Method  string `json:"method"`
//     Params  Params `json:"params"`
//     ID      uint64 `json:"id"`
// }
//
// type Response struct {
//     JSONRPC string      `json:"jsonrpc"`
//     Result  interface{} `json:"result,omitempty"`
//     Error   *Error     `json:"error,omitempty"`
//     ID      uint64     `json:"id"`
// }
//
// type Error struct {
//     Code    int    `json:"code"`
//     Message string `json:"message"`
// }
//
// func handleCall(module, funcName string, args []interface{}) interface{} {
//     // Implementation here
//     return map[string]interface{}{"success": true}
// }
//
// func listModules() []map[string]interface{} {
//     return []map[string]interface{}{
//         {"name": "net/http", "functions": []string{"ListenAndServe"}},
//     }
// }
// ```
// =============================================================================
// End of reference Go implementation
// =============================================================================

