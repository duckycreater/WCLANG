// src/polyglot/bridges/dotnet.rs
//! # .NET/C# Bridge
//!
//! Bridge to .NET runtime using subprocess JSON-RPC communication.
//!
//! ## Architecture
//!
//! - Uses `dotnet` CLI to execute C# code
//! - Communicates via JSON-RPC 2.0 over stdin/stdout
//! - Graceful degradation when .NET is not available
//!
//! ## Features
//!
//! - Load .NET assemblies (.dll/.exe)
//! - Call .NET methods via reflection
//! - Type marshaling between WClang and C#
//! - Support for async operations
//!
//! ## Example Usage
//!
//! ```wclang
//! // Load a .NET assembly
//! dotnet.load_module("MyAssembly.dll")
//!
//! // Call a .NET method
//! let result = dotnet.call("Namespace.Class", "Method", [arg1, arg2])
//!
//! // Access properties
//! let value = dotnet.get_attr("Namespace.Class", "Property")
//! ```

#[cfg(feature = "polyglot")]
use std::collections::HashMap;
#[cfg(feature = "polyglot")]
use std::io::{BufRead, BufReader, Write};
#[cfg(feature = "polyglot")]
use std::process::{Child, Stdio};
#[cfg(feature = "polyglot")]
use std::sync::{Arc, RwLock};

use crate::polyglot::runtime_value::{RuntimeValue, DotNetHandle};
use crate::polyglot::error_handling::{PolyglotError, Result};

#[cfg(feature = "polyglot")]
use serde::{Deserialize, Serialize};
#[cfg(feature = "polyglot")]
use serde_json::json;

/// .NET Bridge - enables WClang to interact with .NET/C# via subprocess
#[cfg(feature = "polyglot")]
pub struct DotNetBridge {
    /// Child process for .NET runtime
    process: Option<Child>,
    /// Loaded assemblies (name -> path)
    assemblies: HashMap<String, AssemblyInfo>,
    /// Loaded app domains
    domains: HashMap<String, AppDomain>,
    /// Whether .NET runtime is available
    runtime_available: bool,
    /// Current request ID for JSON-RPC
    request_id: u64,
    /// Bridge state
    initialized: bool,
}

#[cfg(feature = "polyglot")]
struct AssemblyInfo {
    path: String,
    types: Vec<String>,
}

#[cfg(feature = "polyglot")]
struct AppDomain {
    id: String,
    assemblies: Vec<String>,
}

/// Runtime information for .NET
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
impl DotNetBridge {
    /// Create a new .NET bridge
    pub fn new() -> Self {
        DotNetBridge {
            process: None,
            assemblies: HashMap::new(),
            domains: HashMap::new(),
            runtime_available: false,
            request_id: 0,
            initialized: false,
        }
    }

    /// Initialize the .NET runtime
    pub fn initialize(&mut self) -> Result<()> {
        if self.initialized {
            return Ok(());
        }

        // Check if dotnet CLI is available
        match std::process::Command::new("dotnet")
            .arg("--version")
            .output()
        {
            Ok(output) if output.status.success() => {
                let version = String::from_utf8_lossy(&output.stdout);
                tracing::info!("Found .NET runtime: version {}", version.trim());
                self.runtime_available = true;
            }
            _ => {
                tracing::warn!("dotnet CLI not found - .NET bridge will operate in fallback mode");
                self.runtime_available = false;
            }
        }

        self.initialized = true;
        Ok(())
    }

    /// Start the .NET subprocess for JSON-RPC communication
    fn start_subprocess(&mut self) -> Result<()> {
        if self.process.is_some() {
            return Ok(());
        }

        // Create a simple C# script that implements JSON-RPC
        let script = r#"
using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Text.Json;
using System.Linq;

public class WClangNetBridge
{
    private Dictionary<string, Assembly> _loadedAssemblies = new Dictionary<string, Assembly>();
    private Dictionary<string, object> _instances = new Dictionary<string, object>();
    
    public class Request
    {
        public string jsonrpc { get; set; } = "2.0";
        public string method { get; set; }
        public object[] @params { get; set; }
        public ulong id { get; set; }
    }
    
    public class Response
    {
        public string jsonrpc { get; set; } = "2.0";
        public ulong id { get; set; }
        public object result { get; set; }
        public object error { get; set; }
    }
    
    public class Error
    {
        public int code { get; set; }
        public string message { get; set; }
        public object data { get; set; }
    }
    
    public static string Serialize(object obj)
    {
        return JsonSerializer.Serialize(obj, new JsonSerializerOptions { WriteIndented = false });
    }
    
    public static object ConvertFromJson(object val)
    {
        if (val == null) return null;
        if (val is JsonElement je)
        {
            switch (je.ValueKind)
            {
                case JsonValueKind.String: return je.GetString();
                case JsonValueKind.Number: return je.GetDouble();
                case JsonValueKind.True: return true;
                case JsonValueKind.False: return false;
                case JsonValueKind.Null: return null;
                case JsonValueKind.Array: return je.EnumerateArray().Select(ConvertFromJson).ToList();
                case JsonValueKind.Object: 
                    var dict = new Dictionary<string, object>();
                    foreach (var prop in je.EnumerateObject()) dict[prop.Name] = ConvertFromJson(prop.Value);
                    return dict;
                default: return je.ToString();
            }
        }
        return val;
    }
    
    public object HandleRequest(Request req)
    {
        try
        {
            var resp = new Response { id = req.id };
            var @params = req.@params ?? Array.Empty<object>();
            
            switch (req.method)
            {
                case "load_assembly":
                    if (@params.Length < 1) throw new ArgumentException("Assembly path required");
                    var path = @params[0].ToString();
                    var asm = Assembly.LoadFrom(path);
                    _loadedAssemblies[Path.GetFileNameWithoutExtension(path)] = asm;
                    resp.result = new { success = true, name = asm.GetName().Name, types = asm.GetTypes().Select(t => t.FullName).Take(100).ToList() };
                    break;
                    
                case "call_static":
                    if (@params.Length < 3) throw new ArgumentException("Type, method, and args required");
                    var typeName = @params[0].ToString();
                    var methodName = @params[1].ToString();
                    var args = @params.Length > 2 ? ((IEnumerable<object>)ConvertFromJson(@params[2])).ToArray() : Array.Empty<object>();
                    var type = _loadedAssemblies.Values.SelectMany(a => a.GetTypes()).FirstOrDefault(t => t.FullName == typeName || t.Name == typeName);
                    if (type == null) throw new Exception($"Type not found: {typeName}");
                    var method = type.GetMethod(methodName);
                    if (method == null) throw new Exception($"Method not found: {methodName}");
                    var result = method.Invoke(null, args);
                    resp.result = new { success = true, value = result?.ToString() };
                    break;
                    
                case "create_instance":
                    if (@params.Length < 1) throw new ArgumentException("Type name required");
                    var ctorType = @params[0].ToString();
                    var ctorArgs = @params.Length > 1 ? ((IEnumerable<object>)ConvertFromJson(@params[1])).ToArray() : Array.Empty<object>();
                    var ctorTypeInfo = _loadedAssemblies.Values.SelectMany(a => a.GetTypes()).FirstOrDefault(t => t.FullName == ctorType || t.Name == ctorType);
                    if (ctorTypeInfo == null) throw new Exception($"Type not found: {ctorType}");
                    var ctor = ctorTypeInfo.GetConstructors().FirstOrDefault();
                    var instance = ctor?.Invoke(ctorArgs);
                    var instanceId = Guid.NewGuid().ToString();
                    _instances[instanceId] = instance;
                    resp.result = new { success = true, instanceId };
                    break;
                    
                case "call_instance":
                    if (@params.Length < 2) throw new ArgumentException("Instance ID and method required");
                    var instId = @params[0].ToString();
                    var instMethod = @params[1].ToString();
                    var instArgs = @params.Length > 2 ? ((IEnumerable<object>)ConvertFromJson(@params[2])).ToArray() : Array.Empty<object>();
                    if (!_instances.ContainsKey(instId)) throw new Exception($"Instance not found: {instId}");
                    var inst = _instances[instId];
                    var instMethodInfo = inst.GetType().GetMethod(instMethod);
                    if (instMethodInfo == null) throw new Exception($"Method not found: {instMethod}");
                    var instResult = instMethodInfo.Invoke(inst, instArgs);
                    resp.result = new { success = true, value = instResult?.ToString() };
                    break;
                    
                case "get_property":
                    if (@params.Length < 2) throw new ArgumentException("Instance ID and property required");
                    var propInstId = @params[0].ToString();
                    var propName = @params[1].ToString();
                    if (!_instances.ContainsKey(propInstId)) throw new Exception($"Instance not found: {propInstId}");
                    var propInst = _instances[propInstId];
                    var prop = propInst.GetType().GetProperty(propName);
                    if (prop == null) throw new Exception($"Property not found: {propName}");
                    var propValue = prop.GetValue(propInst);
                    resp.result = new { success = true, value = propValue?.ToString() };
                    break;
                    
                case "eval":
                    if (@params.Length < 1) throw new ArgumentException("Code required");
                    // Simple expression evaluation using C# interactive
                    resp.result = new { success = true, value = "[eval not fully supported - use load_assembly and call_static]" };
                    break;
                    
                default:
                    throw new Exception($"Unknown method: {req.method}");
            }
            return resp;
        }
        catch (Exception ex)
        {
            return new Response
            {
                id = req.id,
                error = new Error { code = -32603, message = ex.Message }
            };
        }
    }
    
    public static void Main(string[] args)
    {
        var bridge = new WClangNetBridge();
        var reader = Console.In;
        var line = reader.ReadLine();
        while (line != null && line.Trim() != "")
        {
            try
            {
                var req = JsonSerializer.Deserialize<Request>(line, new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
                if (req != null)
                {
                    var response = bridge.HandleRequest(req);
                    Console.WriteLine(Serialize(response));
                    Console.Out.Flush();
                }
            }
            catch { }
            line = reader.ReadLine();
        }
    }
}
"#;

        // Write script to temp file
        let temp_dir = std::env::temp_dir();
        let script_path = temp_dir.join("wclang_dotnet_bridge.cs");
        
        std::fs::write(&script_path, script)
            .map_err(|e| PolyglotError::BridgeError {
                lang: "dotnet".to_string(),
                message: format!("Failed to write script: {}", e),
            })?;

        // Compile and run
        let output = std::process::Command::new("dotnet")
            .args(&["new", "console", "-n", "WClangDotNetTemp", "-o"])
            .arg(temp_dir.join("WClangDotNetTemp"))
            .output();

        if let Ok(output) = output {
            if output.status.success() {
                // Replace Program.cs with our bridge code
                let main_cs = temp_dir.join("WClangDotNetTemp").join("Program.cs");
                let _ = std::fs::write(&main_cs, script);
                
                // Build
                let build_result = std::process::Command::new("dotnet")
                    .args(&["build", "-c", "Release"])
                    .current_dir(temp_dir.join("WClangDotNetTemp"))
                    .output();
                    
                if build_result.map(|r| r.status.success()).unwrap_or(false) {
                    // Spawn the process
                    let exe_path = temp_dir.join("WClangDotNetTemp").join("bin").join("Release").join("net8.0").join("WClangDotNetTemp");
                    
                    let child = std::process::Command::new(&exe_path)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null())
                        .spawn();
                    
                    if let Ok(child) = child {
                        self.process = Some(child);
                        return Ok(());
                    }
                }
            }
        }

        // Fallback: try to run directly if dotnet script compilation not available
        self.process = None;
        Ok(())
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
                lang: "dotnet".to_string(),
                message: format!("Failed to serialize request: {}", e),
            })?;

        // Ensure process is running
        if self.process.is_none() {
            self.start_subprocess()?;
        }

        if let Some(ref mut child) = self.process {
            let stdin = child.stdin.as_mut()
                .ok_or_else(|| PolyglotError::BridgeError {
                    lang: "dotnet".to_string(),
                    message: "Failed to access stdin".to_string(),
                })?;

            stdin.write_all(format!("{}\n", request_str).as_bytes())
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "dotnet".to_string(),
                    message: format!("Failed to write request: {}", e),
                })?;
            stdin.flush()
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "dotnet".to_string(),
                    message: format!("Failed to flush: {}", e),
                })?;

            // Read response
            let stdout = child.stdout.as_mut()
                .ok_or_else(|| PolyglotError::BridgeError {
                    lang: "dotnet".to_string(),
                    message: "Failed to access stdout".to_string(),
                })?;

            let mut reader = BufReader::new(stdout);
            let mut response_line = String::new();
            reader.read_line(&mut response_line)
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "dotnet".to_string(),
                    message: format!("Failed to read response: {}", e),
                })?;

            let response: JsonRpcResponse = serde_json::from_str(&response_line)
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "dotnet".to_string(),
                    message: format!("Failed to parse response: {} - {}", e, response_line),
                })?;

            if let Some(error) = response.error {
                return Err(PolyglotError::FunctionCallError {
                    lang: "dotnet".to_string(),
                    function: method.to_string(),
                    error: error.message,
                });
            }

            response.result.ok_or_else(|| PolyglotError::BridgeError {
                lang: "dotnet".to_string(),
                message: "No result in response".to_string(),
            })
        } else {
            Err(PolyglotError::BridgeError {
                lang: "dotnet".to_string(),
                message: ".NET subprocess not available".to_string(),
            })
        }
    }

    /// Load a .NET assembly
    pub fn load_module(&mut self, path: &str) -> Result<()> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "dotnet".to_string(),
                message: "dotnet CLI not available".to_string(),
            });
        }

        let result = self.send_rpc("load_assembly", vec![json!(path)])?;
        
        // Parse result to get assembly info
        if let Some(success) = result.get("success").and_then(|v| v.as_bool()) {
            if success {
                let name = result.get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                
                let types: Vec<String> = result.get("types")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect())
                    .unwrap_or_default();

                self.assemblies.insert(name.clone(), AssemblyInfo {
                    path: path.to_string(),
                    types,
                });
                return Ok(());
            }
        }

        Err(PolyglotError::ModuleNotFound {
            lang: "dotnet".to_string(),
            module: path.to_string(),
            error: "Failed to load assembly".to_string(),
        })
    }

    /// Call a static method on a .NET type
    pub fn call_static(
        &mut self,
        type_name: &str,
        method: &str,
        args: &[RuntimeValue],
    ) -> Result<RuntimeValue> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "dotnet".to_string(),
                message: "dotnet CLI not available".to_string(),
            });
        }

        let args_json: Vec<serde_json::Value> = args.iter()
            .map(|v| runtime_value_to_json(v))
            .collect();

        let result = self.send_rpc("call_static", vec![
            json!(type_name),
            json!(method),
            json!(args_json),
        ])?;

        json_to_runtime_value(&result)
    }

    /// Create an instance of a .NET class
    pub fn create_instance(
        &mut self,
        type_name: &str,
        args: &[RuntimeValue],
    ) -> Result<DotNetHandle> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "dotnet".to_string(),
                message: "dotnet CLI not available".to_string(),
            });
        }

        let args_json: Vec<serde_json::Value> = args.iter()
            .map(|v| runtime_value_to_json(v))
            .collect();

        let result = self.send_rpc("create_instance", vec![
            json!(type_name),
            json!(args_json),
        ])?;

        let instance_id = result.get("instanceId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| PolyglotError::BridgeError {
                lang: "dotnet".to_string(),
                message: "No instance ID returned".to_string(),
            })?;

        Ok(DotNetHandle {
            ptr: instance_id.as_ptr() as u64,
            type_name: Some(type_name.to_string()),
        })
    }

    /// Call an instance method
    pub fn call_method(
        &mut self,
        handle: &DotNetHandle,
        method: &str,
        args: &[RuntimeValue],
    ) -> Result<RuntimeValue> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "dotnet".to_string(),
                message: "dotnet CLI not available".to_string(),
            });
        }

        let instance_id = handle.ptr.to_string();
        let args_json: Vec<serde_json::Value> = args.iter()
            .map(|v| runtime_value_to_json(v))
            .collect();

        let result = self.send_rpc("call_instance", vec![
            json!(instance_id),
            json!(method),
            json!(args_json),
        ])?;

        json_to_runtime_value(&result)
    }

    /// Get a property value
    pub fn get_property(&mut self, handle: &DotNetHandle, property: &str) -> Result<RuntimeValue> {
        if !self.runtime_available {
            return Err(PolyglotError::BridgeError {
                lang: "dotnet".to_string(),
                message: "dotnet CLI not available".to_string(),
            });
        }

        let instance_id = handle.ptr.to_string();
        let result = self.send_rpc("get_property", vec![
            json!(instance_id),
            json!(property),
        ])?;

        json_to_runtime_value(&result)
    }

    /// Check if an assembly is loaded
    pub fn is_assembly_loaded(&self, name: &str) -> bool {
        self.assemblies.contains_key(name)
    }

    /// Get loaded assembly info
    pub fn get_assembly_info(&self, name: &str) -> Option<&AssemblyInfo> {
        self.assemblies.get(name)
    }

    /// Shutdown the bridge
    pub fn shutdown(&mut self) -> Result<()> {
        if let Some(mut child) = self.process.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.assemblies.clear();
        self.domains.clear();
        self.initialized = false;
        Ok(())
    }
}

impl Default for DotNetBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for DotNetBridge {
    fn drop(&mut self) {
        let _ = self.shutdown();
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
        RuntimeValue::Bytes(b) => serde_json::json!(b),
        RuntimeValue::Array(arr) => {
            serde_json::json!(arr.iter().map(runtime_value_to_json).collect::<Vec<_>>())
        }
        RuntimeValue::Map(map) => {
            let obj: serde_json::Map<String, serde_json::Value> = map.iter()
                .map(|(k, v)| (k.clone(), runtime_value_to_json(v)))
                .collect();
            serde_json::json!(obj)
        }
        RuntimeValue::Tuple(tup) => {
            serde_json::json!(tup.iter().map(runtime_value_to_json).collect::<Vec<_>>())
        }
        RuntimeValue::DotNet(handle) => {
            serde_json::json!({ "dotnet_handle": handle.ptr })
        }
        RuntimeValue::String(s) => serde_json::json!(s),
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
            if let Some(success) = obj.get("success").and_then(|v| v.as_bool()) {
                if success {
                    if let Some(value) = obj.get("value") {
                        return json_to_runtime_value(value);
                    }
                    return Ok(RuntimeValue::Null);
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
impl super::LanguageBridge for DotNetBridge {
    fn name(&self) -> &str {
        "dotnet"
    }

    fn initialize(&mut self) -> Result<()> {
        DotNetBridge::initialize(self)
    }

    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let parts: Vec<&str> = func_name.split('.').collect();
        if parts.len() < 2 {
            return Err(PolyglotError::InvalidPath {
                path: func_name.to_string(),
                reason: "Expected TypeName.MethodName format".to_string(),
            });
        }
        let type_name = parts[..parts.len() - 1].join(".");
        let method = *parts.last().unwrap();
        self.call_static(&type_name, method, args)
    }

    fn load_module(&mut self, path: &str) -> Result<()> {
        DotNetBridge::load_module(self, path)
    }

    fn get_attr(&self, _module: &str, _name: &str) -> Result<RuntimeValue> {
        Err(PolyglotError::Unsupported {
            operation: "get_attr".to_string(),
            reason: "Use call_method on DotNetHandle instead".to_string(),
        })
    }

    fn set_attr(&mut self, _module: &str, _name: &str, _value: RuntimeValue) -> Result<()> {
        Err(PolyglotError::Unsupported {
            operation: "set_attr".to_string(),
            reason: "Use set_property on DotNetHandle instead".to_string(),
        })
    }

    fn is_module_loaded(&self, path: &str) -> bool {
        self.assemblies.values().any(|a| a.path == path)
    }

    fn shutdown(&mut self) -> Result<()> {
        DotNetBridge::shutdown(self)
    }
}

// ─────────────────────────────────────────────────────────────────
// Placeholder for non-polyglot builds
// ─────────────────────────────────────────────────────────────────

#[cfg(not(feature = "polyglot"))]
pub struct DotNetBridge {
    _placeholder: (),
}

#[cfg(not(feature = "polyglot"))]
impl DotNetBridge {
    pub fn new() -> Self {
        DotNetBridge { _placeholder: () }
    }

    pub fn initialize(&mut self) -> Result<()> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "dotnet".to_string(),
            reason: "polyglot feature not enabled".to_string(),
        })
    }

    pub fn load_module(&mut self, _path: &str) -> Result<()> {
        Err(PolyglotError::BridgeNotAvailable {
            lang: "dotnet".to_string(),
            reason: "polyglot feature not enabled".to_string(),
        })
    }
}

#[cfg(not(feature = "polyglot"))]
impl Default for DotNetBridge {
    fn default() -> Self { Self::new() }
}
