// src/polyglot/bridges/lua.rs
//! # Lua Bridge
//!
//! Bridge to Lua using mlua crate.
//!
//! ## Features
//!
//! - Call Lua functions from WClang
//! - Load and execute Lua modules
//! - Type conversion between RuntimeValue and Lua types
//! - Support for Lua's 1-indexed arrays
//! - Multiple return values handling

#[cfg(feature = "mlua")]
use mlua::{Lua, Table, Value, MultiValue, Function};

#[cfg(feature = "mlua")]
use crate::polyglot::runtime_value::{RuntimeValue, LuaHandle, TensorHandle, FunctionHandle, CoroutineHandle};
#[cfg(feature = "mlua")]
use crate::polyglot::error_handling::{PolyglotError, Result};
#[cfg(feature = "mlua")]
use crate::polyglot::bridges::LanguageBridge;
#[cfg(feature = "mlua")]
use std::collections::HashMap;

/// Lua Bridge - enables WClang to interact with Lua
#[cfg(feature = "mlua")]
pub struct LuaBridge {
    /// The Lua state
    lua: Lua,
    /// Loaded modules
    modules: HashMap<String, Table>,
}

#[cfg(not(feature = "mlua"))]
pub struct LuaBridge {
    _placeholder: (),
}

#[cfg(feature = "mlua")]
impl LuaBridge {
    /// Create a new Lua bridge
    #[cfg(feature = "mlua")]
    pub fn new() -> Self {
        let lua = Lua::new();
        LuaBridge {
            lua,
            modules: HashMap::new(),
        }
    }

    #[cfg(not(feature = "mlua"))]
    pub fn new() -> Self {
        LuaBridge {
            _placeholder: (),
        }
    }

    /// Initialize with standard libraries (base, table, string, math, etc.)
    #[cfg(feature = "mlua")]
    pub fn with_stdlibs() -> Result<Self> {
        let lua = Lua::new();
        lua.globals().set("print", lua.create_function(|_lua, args: MultiValue| {
            for arg in args {
                print!("{} ", match arg {
                    Value::String(s) => s.to_str().unwrap_or("<string>"),
                    Value::Integer(i) => &format!("{}", i),
                    Value::Number(n) => &format!("{}", n),
                    Value::Boolean(b) => if b { "true" } else { "false" },
                    Value::Nil => "nil",
                    Value::Table(t) => &format!("table: {:?}", t.raw_len()),
                    _ => "<value>",
                });
            }
            println!();
            Ok(())
        })?).map_err(|e| PolyglotError::BridgeError {
            lang: "lua".to_string(),
            message: format!("Failed to set print function: {}", e),
        })?;

        Ok(LuaBridge {
            lua,
            modules: HashMap::new(),
        })
    }

    /// Execute Lua code
    #[cfg(feature = "mlua")]
    pub fn exec(&self, code: &str) -> Result<()> {
        self.lua.exec(code).map_err(|e| PolyglotError::BridgeError {
            lang: "lua".to_string(),
            message: format!("Exec error: {}", e),
        })
    }

    /// Load and execute a Lua file
    #[cfg(feature = "mlua")]
    pub fn load_file(&mut self, path: &str) -> Result<()> {
        use std::path::Path;
        
        let path_obj = Path::new(path);
        if !path_obj.exists() {
            return Err(PolyglotError::ModuleNotFound {
                lang: "lua".to_string(),
                module: path.to_string(),
                error: "File not found".to_string(),
            });
        }

        self.lua.load_file(path).and_then(|chunk| {
            chunk.exec()
        }).map_err(|e| PolyglotError::BridgeError {
            lang: "lua".to_string(),
            message: format!("Failed to load file '{}': {}", path, e),
        })
    }

    /// Call a Lua function by name
    #[cfg(feature = "mlua")]
    pub fn call_function(&self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let globals = self.lua.globals();
        
        let func: Function = globals.get(func_name).map_err(|e| PolyglotError::SymbolNotFound {
            lang: "lua".to_string(),
            module: "global".to_string(),
            symbol: func_name.to_string(),
            error: format!("{}", e),
        })?;

        let lua_args: Vec<Value> = args.iter()
            .filter_map(|v| convert_runtime_to_lua(&self.lua, v).ok())
            .collect();

        let results: MultiValue = func.call(MultiValue::from_vec(lua_args))
            .map_err(|e| PolyglotError::FunctionCallError {
                lang: "lua".to_string(),
                function: func_name.to_string(),
                error: format!("{}", e),
            })?;

        // Handle multiple return values - return the first one, or nil if empty
        if let Some(first) = results.into_iter().next() {
            convert_lua_to_runtime(&self.lua, first)
        } else {
            Ok(RuntimeValue::Null)
        }
    }

    /// Call a function from a specific module
    #[cfg(feature = "mlua")]
    pub fn call_module_function(&self, module: &str, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let globals = self.lua.globals();
        
        let mod_table: Table = globals.get(module).map_err(|e| PolyglotError::ModuleNotFound {
            lang: "lua".to_string(),
            module: module.to_string(),
            error: format!("{}", e),
        })?;

        let func: Function = mod_table.get(func_name).map_err(|e| PolyglotError::SymbolNotFound {
            lang: "lua".to_string(),
            module: module.to_string(),
            symbol: func_name.to_string(),
            error: format!("{}", e),
        })?;

        let lua_args: Vec<Value> = args.iter()
            .filter_map(|v| convert_runtime_to_lua(&self.lua, v).ok())
            .collect();

        let results: MultiValue = func.call(MultiValue::from_vec(lua_args))
            .map_err(|e| PolyglotError::FunctionCallError {
                lang: "lua".to_string(),
                function: format!("{}.{}", module, func_name),
                error: format!("{}", e),
            })?;

        if let Some(first) = results.into_iter().next() {
            convert_lua_to_runtime(&self.lua, first)
        } else {
            Ok(RuntimeValue::Null)
        }
    }

    /// Set a global variable
    #[cfg(feature = "mlua")]
    pub fn set_global(&self, name: &str, value: RuntimeValue) -> Result<()> {
        let lua_value = convert_runtime_to_lua(&self.lua, &value)?;
        self.lua.globals().set(name, lua_value).map_err(|e| PolyglotError::BridgeError {
            lang: "lua".to_string(),
            message: format!("Failed to set global '{}': {}", name, e),
        })
    }

    /// Get a global variable
    #[cfg(feature = "mlua")]
    pub fn get_global(&self, name: &str) -> Result<RuntimeValue> {
        let value: Value = self.lua.globals().get(name).map_err(|e| PolyglotError::BridgeError {
            lang: "lua".to_string(),
            message: format!("Failed to get global '{}': {}", name, e),
        })?;
        convert_lua_to_runtime(&self.lua, value)
    }

    /// Check if a module is loaded
    #[cfg(feature = "mlua")]
    pub fn is_module_loaded(&self, name: &str) -> bool {
        self.modules.contains_key(name)
    }
}

#[cfg(feature = "mlua")]
impl Default for LuaBridge {
    fn default() -> Self {
        Self::new()
    }
}

// Stub implementations when mlua feature is not enabled
#[cfg(not(feature = "mlua"))]
impl LuaBridge {
    pub fn new() -> Self { LuaBridge { _placeholder: () } }
    pub fn with_stdlibs() -> crate::polyglot::error_handling::Result<Self> {
        Ok(Self { _placeholder: () })
    }
    pub fn exec(&self, _code: &str) -> crate::polyglot::error_handling::Result<()> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "lua".to_string(),
            reason: "mlua feature not enabled".to_string(),
        })
    }
    pub fn load_file(&mut self, _path: &str) -> crate::polyglot::error_handling::Result<()> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "lua".to_string(),
            reason: "mlua feature not enabled".to_string(),
        })
    }
    pub fn call_function(&self, _func_name: &str, _args: &[crate::polyglot::runtime_value::RuntimeValue]) -> crate::polyglot::error_handling::Result<crate::polyglot::runtime_value::RuntimeValue> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "lua".to_string(),
            reason: "mlua feature not enabled".to_string(),
        })
    }
    pub fn call_module_function(&self, _module: &str, _func_name: &str, _args: &[crate::polyglot::runtime_value::RuntimeValue]) -> crate::polyglot::error_handling::Result<crate::polyglot::runtime_value::RuntimeValue> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "lua".to_string(),
            reason: "mlua feature not enabled".to_string(),
        })
    }
    pub fn set_global(&self, _name: &str, _value: crate::polyglot::runtime_value::RuntimeValue) -> crate::polyglot::error_handling::Result<()> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "lua".to_string(),
            reason: "mlua feature not enabled".to_string(),
        })
    }
    pub fn get_global(&self, _name: &str) -> crate::polyglot::error_handling::Result<crate::polyglot::runtime_value::RuntimeValue> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "lua".to_string(),
            reason: "mlua feature not enabled".to_string(),
        })
    }
    pub fn is_module_loaded(&self, _name: &str) -> bool { false }
    pub fn initialize(&mut self) -> crate::polyglot::error_handling::Result<()> { Ok(()) }
    pub fn call(&mut self, _func_name: &str, _args: &[crate::polyglot::runtime_value::RuntimeValue]) -> crate::polyglot::error_handling::Result<crate::polyglot::runtime_value::RuntimeValue> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "lua".to_string(),
            reason: "mlua feature not enabled".to_string(),
        })
    }
    pub fn load_module(&mut self, _path: &str) -> crate::polyglot::error_handling::Result<()> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "lua".to_string(),
            reason: "mlua feature not enabled".to_string(),
        })
    }
    pub fn get_attr(&self, _module: &str, _name: &str) -> crate::polyglot::error_handling::Result<crate::polyglot::runtime_value::RuntimeValue> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "lua".to_string(),
            reason: "mlua feature not enabled".to_string(),
        })
    }
    pub fn set_attr(&mut self, _module: &str, _name: &str, _value: crate::polyglot::runtime_value::RuntimeValue) -> crate::polyglot::error_handling::Result<()> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "lua".to_string(),
            reason: "mlua feature not enabled".to_string(),
        })
    }
    pub fn shutdown(&mut self) -> crate::polyglot::error_handling::Result<()> { Ok(()) }
}

#[cfg(not(feature = "mlua"))]
impl Default for LuaBridge {
    fn default() -> Self { Self::new() }
}

// ─────────────────────────────────────────────────────────────────
// Type Conversion Functions
// ─────────────────────────────────────────────────────────────────

/// Convert RuntimeValue to mlua::Value
#[cfg(feature = "mlua")]
fn convert_runtime_to_lua(lua: &Lua, value: &RuntimeValue) -> Result<Value> {
    match value {
        RuntimeValue::Null => Ok(Value::Nil),
        
        RuntimeValue::Bool(b) => Ok(Value::Boolean(*b)),
        
        RuntimeValue::Int(i) => Ok(Value::Integer(*i)),
        
        RuntimeValue::Float(f) => Ok(Value::Number(*f)),
        
        RuntimeValue::String(s) => {
            Ok(Value::String(lua.create_string(s)?))
        }
        
        RuntimeValue::Bytes(bytes) => {
            let table = lua.create_table()?;
            for (i, byte) in bytes.iter().enumerate() {
                // Lua arrays are 1-indexed
                table.set(i + 1, *byte as i64)?;
            }
            Ok(Value::Table(table))
        }
        
        RuntimeValue::Array(arr) => {
            let table = lua.create_table()?;
            for (i, item) in arr.iter().enumerate() {
                // Lua arrays are 1-indexed
                let lua_value = convert_runtime_to_lua(lua, item)?;
                table.set(i + 1, lua_value)?;
            }
            Ok(Value::Table(table))
        }
        
        RuntimeValue::Map(map) => {
            let table = lua.create_table()?;
            for (key, val) in map.iter() {
                let lua_value = convert_runtime_to_lua(lua, val)?;
                table.set(key.as_str(), lua_value)?;
            }
            Ok(Value::Table(table))
        }
        
        RuntimeValue::Tuple(tup) => {
            let table = lua.create_table()?;
            for (i, item) in tup.iter().enumerate() {
                let lua_value = convert_runtime_to_lua(lua, item)?;
                table.set(i + 1, lua_value)?;
            }
            Ok(Value::Table(table))
        }
        
        RuntimeValue::Lua(handle) => {
            // Reconstruct Lua handle reference
            // This is a simplified version - in practice, we'd need proper handle management
            Ok(Value::Nil)
        }
        
        RuntimeValue::Tensor(t) => {
            // Convert tensor to a Lua table representation
            let table = lua.create_table()?;
            table.set("ptr", t.ptr as i64)?;
            table.set("shape", convert_runtime_to_lua(lua, &RuntimeValue::Array(
                t.shape.iter().map(|&s| RuntimeValue::Int(s as i64)).collect()
            ))?)?;
            table.set("dtype", t.dtype.clone())?;
            table.set("source_lang", t.source_lang.clone())?;
            Ok(Value::Table(table))
        }
        
        RuntimeValue::Function(f) => {
            // Create a wrapper table with function metadata
            let table = lua.create_table()?;
            table.set("type", "function")?;
            table.set("name", f.name.clone())?;
            table.set("arity", f.arity as i64)?;
            Ok(Value::Table(table))
        }
        
        _ => {
            // For other types, return nil with a warning
            Ok(Value::Nil)
        }
    }
}

/// Convert mlua::Value to RuntimeValue
#[cfg(feature = "mlua")]
fn convert_lua_to_runtime(lua: &Lua, value: Value) -> Result<RuntimeValue> {
    match value {
        Value::Nil => Ok(RuntimeValue::Null),
        
        Value::Boolean(b) => Ok(RuntimeValue::Bool(b)),
        
        Value::Integer(i) => Ok(RuntimeValue::Int(i)),
        
        Value::Number(n) => Ok(RuntimeValue::Float(n)),
        
        Value::String(s) => {
            Ok(RuntimeValue::String(s.to_str().unwrap_or("").to_string()))
        }
        
        Value::Table(t) => {
            // Check if this is an array (sequential 1-indexed keys) or a map
            let len = t.raw_len();
            let keys: Vec<_> = t.raw_pairs().map(|(k, _)| k).collect();
            
            // Check if all keys are sequential integers starting from 1 (array)
            let is_array = if len > 0 {
                let mut all_integer_keys = true;
                let mut expected_key = 1i64;
                
                for key in &keys {
                    if let Ok(k) = key.try_as_integer() {
                        if k != expected_key {
                            all_integer_keys = false;
                            break;
                        }
                        expected_key += 1;
                    } else {
                        all_integer_keys = false;
                        break;
                    }
                }
                all_integer_keys
            } else {
                false
            };
            
            if is_array && len > 0 {
                // Convert to RuntimeValue::Array (1-indexed Lua -> 0-indexed)
                let mut arr = Vec::with_capacity(len as usize);
                for i in 1..=len {
                    if let Ok(item) = t.get::<_, Value>(i) {
                        arr.push(convert_lua_to_runtime(lua, item)?);
                    }
                }
                Ok(RuntimeValue::Array(arr))
            } else {
                // Convert to RuntimeValue::Map
                let mut map = HashMap::new();
                for (k, v) in t.raw_pairs() {
                    let key = if let Ok(s) = k.try_as_string() {
                        s.to_str().unwrap_or("<key>").to_string()
                    } else if let Ok(n) = k.try_as_integer() {
                        format!("{}", n)
                    } else {
                        format!("{:?}", k)
                    };
                    map.insert(key, convert_lua_to_runtime(lua, v)?);
                }
                Ok(RuntimeValue::Map(map))
            }
        }
        
        Value::Table(t) => {
            // Try to detect if it's a tensor representation
            if let Ok(type_field) = t.get::<_, String>("type") {
                if type_field == "tensor" {
                    let ptr = t.get::<_, i64>("ptr").unwrap_or(0) as u64;
                    let shape: Vec<usize> = if let Ok(RuntimeValue::Array(arr)) = t.get::<_, Value>("shape") {
                        arr.iter().filter_map(|v| v.as_i64()).map(|n| n as usize).collect()
                    } else {
                        vec![]
                    };
                    let dtype = t.get::<_, String>("dtype").unwrap_or_default();
                    let source_lang = t.get::<_, String>("source_lang").unwrap_or_default();
                    return Ok(RuntimeValue::Tensor(TensorHandle::new(ptr, shape, &dtype, &source_lang)));
                }
            }
            
            // Fall through to normal table conversion
            let len = t.raw_len();
            if len > 0 {
                let mut arr = Vec::with_capacity(len as usize);
                for i in 1..=len {
                    if let Ok(item) = t.get::<_, Value>(i) {
                        arr.push(convert_lua_to_runtime(lua, item)?);
                    }
                }
                Ok(RuntimeValue::Array(arr))
            } else {
                let mut map = HashMap::new();
                for (k, v) in t.raw_pairs() {
                    let key = if let Ok(s) = k.try_as_string() {
                        s.to_str().unwrap_or("<key>").to_string()
                    } else if let Ok(n) = k.try_as_integer() {
                        format!("{}", n)
                    } else {
                        format!("{:?}", k)
                    };
                    map.insert(key, convert_lua_to_runtime(lua, v)?);
                }
                Ok(RuntimeValue::Map(map))
            }
        }
        
        Value::Function(_) => {
            // Return a function handle placeholder
            Ok(RuntimeValue::Function(FunctionHandle {
                lang: "lua".to_string(),
                ptr: 0,
                name: "<lua_function>".to_string(),
                arity: 0,
                variadic: false,
                unsafe_fn: false,
            }))
        }
        
        Value::Thread(_) => {
            Ok(RuntimeValue::Coroutine(CoroutineHandle {
                ptr: 0,
                lang: "lua".to_string(),
                status: crate::polyglot::runtime_value::TaskStatus::Created,
            }))
        }
        
        Value::UserData(_) | Value::LightUserData(_) => {
            Ok(RuntimeValue::Lua(LuaHandle {
                state_ptr: 0,
                index: 0,
                type_id: 0,
            }))
        }
        
        Value::Error(e) => {
            Err(PolyglotError::ForeignError {
                lang: "lua".to_string(),
                error: format!("Lua error: {}", e),
                traceback: None,
            })
        }
    }
}

// ─────────────────────────────────────────────────────────────────
// LanguageBridge Implementation
// ─────────────────────────────────────────────────────────────────

#[cfg(feature = "mlua")]
impl LanguageBridge for LuaBridge {
    fn name(&self) -> &str {
        "lua"
    }

    fn initialize(&mut self) -> Result<()> {
        // Lua state is already initialized in new()
        // Set up the print function
        self.lua.globals().set("print", self.lua.create_function(|_lua, args: MultiValue| {
            for arg in args {
                print!("{} ", match arg {
                    Value::String(s) => s.to_str().unwrap_or("<string>"),
                    Value::Integer(i) => &format!("{}", i),
                    Value::Number(n) => &format!("{}", n),
                    Value::Boolean(b) => if b { "true" } else { "false" },
                    Value::Nil => "nil",
                    Value::Table(t) => &format!("table: {:?}", t.raw_len()),
                    _ => "<value>",
                });
            }
            println!();
            Ok(())
        })?).map_err(|e| PolyglotError::BridgeError {
            lang: "lua".to_string(),
            message: format!("Failed to initialize print: {}", e),
        })?;
        
        Ok(())
    }

    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        self.call_function(func_name, args)
    }

    fn load_module(&mut self, path: &str) -> Result<()> {
        self.load_file(path)
    }

    fn get_attr(&self, module: &str, name: &str) -> Result<RuntimeValue> {
        let globals = self.lua.globals();
        
        let mod_table: Table = globals.get(module).map_err(|e| PolyglotError::ModuleNotFound {
            lang: "lua".to_string(),
            module: module.to_string(),
            error: format!("{}", e),
        })?;

        let value: Value = mod_table.get(name).map_err(|e| PolyglotError::SymbolNotFound {
            lang: "lua".to_string(),
            module: module.to_string(),
            symbol: name.to_string(),
            error: format!("{}", e),
        })?;

        convert_lua_to_runtime(&self.lua, value)
    }

    fn set_attr(&mut self, module: &str, name: &str, value: RuntimeValue) -> Result<()> {
        let globals = self.lua.globals();
        
        let mod_table: Table = globals.get(module).map_err(|e| PolyglotError::ModuleNotFound {
            lang: "lua".to_string(),
            module: module.to_string(),
            error: format!("{}", e),
        })?;

        let lua_value = convert_runtime_to_lua(&self.lua, &value)?;
        mod_table.set(name, lua_value).map_err(|e| PolyglotError::BridgeError {
            lang: "lua".to_string(),
            message: format!("Failed to set attribute '{}': {}", name, e),
        })
    }

    fn is_module_loaded(&self, path: &str) -> bool {
        self.modules.contains_key(path)
    }

    fn shutdown(&mut self) -> Result<()> {
        // Clear modules
        self.modules.clear();
        // Lua doesn't need explicit shutdown
        Ok(())
    }
}

// Re-export for convenience
#[cfg(feature = "mlua")]
pub use crate::polyglot::runtime_value::{TensorHandle, FunctionHandle, CoroutineHandle};
