// src/polyglot/bridges/wasm.rs
//! # WebAssembly Bridge
//!
//! Bridge to WebAssembly/WASM modules using wasmtime.

#[cfg(feature = "wasmtime")]
use crate::polyglot::runtime_value::{RuntimeValue, WasmValue};
#[cfg(feature = "wasmtime")]
use crate::polyglot::error_handling::{PolyglotError, Result};
#[cfg(feature = "wasmtime")]
use crate::polyglot::bridges::LanguageBridge;
#[cfg(feature = "wasmtime")]
use std::collections::HashMap;

/// Custom state for the WASM store
#[cfg(feature = "wasmtime")]
pub struct WasmState {
    pub memory: Option<wasmtime::Memory>,
    pub imports: HashMap<String, wasmtime::TypedFunc<(), ()>>,
}

/// Function signature info for WASM exports
#[derive(Debug, Clone)]
#[cfg(feature = "wasmtime")]
pub struct FunctionSignature {
    pub name: String,
    pub params: Vec<String>,
    pub results: Vec<String>,
}

/// Type information for a WASM module
#[derive(Debug, Clone)]
#[cfg(feature = "wasmtime")]
pub struct TypeInfo {
    pub functions: Vec<FunctionSignature>,
    pub memories: Vec<String>,
    pub tables: Vec<String>,
    pub globals: Vec<String>,
}

    /// WebAssembly Bridge using wasmtime
#[cfg(feature = "wasmtime")]
pub struct WasmBridge {
    engine: wasmtime::Engine,
    store: wasmtime::Store<WasmState>,
    modules: HashMap<String, wasmtime::Module>,
    instances: HashMap<String, wasmtime::Instance>,
    memories: HashMap<String, wasmtime::Memory>,
}

/// Stub for when wasmtime feature is not enabled
#[cfg(not(feature = "wasmtime"))]
pub struct WasmBridge;

#[cfg(feature = "wasmtime")]
impl WasmBridge {
    pub fn new() -> Self {
        let engine = wasmtime::Engine::default();
        let store = wasmtime::Store::new(
            &engine,
            WasmState {
                memory: None,
                imports: HashMap::new(),
            },
        );

        WasmBridge {
            engine,
            store,
            modules: HashMap::new(),
            instances: HashMap::new(),
            memories: HashMap::new(),
        }
    }

    /// Load a WASM module from bytes
    pub fn load_module(&mut self, name: &str, wasm_bytes: &[u8]) -> Result<()> {
        let module = wasmtime::Module::new(&self.engine, wasm_bytes)
            .map_err(|e| PolyglotError::BridgeError {
                lang: "wasm".to_string(),
                message: format!("Failed to compile WASM module: {}", e),
            })?;

        // Instantiate with a no-op linker
        let mut linker = wasmtime::Linker::new(&self.engine);
        linker.allow_shadowing(true);

        let instance = linker.instantiate(&mut self.store, &module)
            .map_err(|e| PolyglotError::BridgeError {
                lang: "wasm".to_string(),
                message: format!("Failed to instantiate WASM module: {}", e),
            })?;

        // Register all exported memories
        let exports: Vec<(String, wasmtime::Memory)> = {
            instance.exports(&mut self.store)
                .filter_map(|export| {
                    let name = export.name().to_string();
                    if let wasmtime::Extern::Memory(mem) = export.into_extern() {
                        Some((name, mem))
                    } else {
                        None
                    }
                })
                .collect()
        };
        for (name, mem) in exports {
            self.memories.insert(name.clone(), mem.clone());
            if self.store.data().memory.is_none() {
                self.store.data_mut().memory = Some(mem);
            }
        }

        self.modules.insert(name.to_string(), module);
        self.instances.insert(name.to_string(), instance);
        Ok(())
    }

    /// Load a WASM module from a file path
    pub fn load_file(&mut self, name: &str, path: &str) -> Result<()> {
        let bytes = std::fs::read(path)
            .map_err(|e| PolyglotError::InvalidPath {
                path: path.to_string(),
                reason: format!("Failed to read WASM file: {}", e),
            })?;
        self.load_module(name, &bytes)
    }

    /// Call a WASM function
    pub fn call_fn(
        &mut self,
        module_name: &str,
        func_name: &str,
        args: &[RuntimeValue],
    ) -> Result<RuntimeValue> {
        let instance = self.instances.get(module_name)
            .ok_or_else(|| PolyglotError::ModuleNotFound {
                lang: "wasm".to_string(),
                module: module_name.to_string(),
                error: "Module not loaded or not instantiated".to_string(),
            })?;

        let func = instance.get_func(&mut self.store, func_name)
            .ok_or_else(|| PolyglotError::SymbolNotFound {
                lang: "wasm".to_string(),
                module: module_name.to_string(),
                symbol: func_name.to_string(),
                error: "Function not found".to_string(),
            })?;

        // Build wasmtime values from args
        let wasm_args: Vec<wasmtime::Val> = args.iter()
            .map(convert_runtime_to_wasm)
            .collect();

        // Pre-allocate results based on function's return type arity
        let ty = func.ty(&mut self.store);
        let num_results = ty.results().count();
        if num_results == 0 {
            func.call(&mut self.store, &wasm_args, &mut [])
                .map_err(|e| PolyglotError::FunctionCallError {
                    lang: "wasm".to_string(),
                    function: func_name.to_string(),
                    error: format!("Function call failed: {}", e),
                })?;
            return Ok(RuntimeValue::Null);
        }

        let mut results: Vec<wasmtime::Val> = vec![wasmtime::Val::I32(0); num_results];
        func.call(&mut self.store, &wasm_args, &mut results)
            .map_err(|e| PolyglotError::FunctionCallError {
                lang: "wasm".to_string(),
                function: func_name.to_string(),
                error: format!("Function call failed: {}", e),
            })?;

        // Convert WASM results back to RuntimeValue
        if results.is_empty() {
            return Ok(RuntimeValue::Null);
        }

        // Return the first result (WASM functions can have multiple returns)
        Ok(convert_wasm_to_runtime(results.remove(0)))
    }

    /// Get type information for a module
    pub fn get_type_info(&self, name: &str) -> Result<TypeInfo> {
        let module = self.modules.get(name)
            .ok_or_else(|| PolyglotError::ModuleNotFound {
                lang: "wasm".to_string(),
                module: name.to_string(),
                error: "Module not loaded".to_string(),
            })?;

        let mut functions = Vec::new();
        let mut memories = Vec::new();
        let mut tables = Vec::new();
        let mut globals = Vec::new();

        for export in module.exports() {
            match export.ty() {
                wasmtime::ExternType::Func(ty) => {
                    let mut params = Vec::new();
                    for param in ty.params() {
                        params.push(format!("{:?}", param));
                    }
                    let mut results = Vec::new();
                    for result in ty.results() {
                        results.push(format!("{:?}", result));
                    }
                    functions.push(FunctionSignature {
                        name: export.name().to_string(),
                        params,
                        results,
                    });
                }
                wasmtime::ExternType::Memory(_) => {
                    memories.push(export.name().to_string());
                }
                wasmtime::ExternType::Table(_) => {
                    tables.push(export.name().to_string());
                }
                wasmtime::ExternType::Global(_) => {
                    globals.push(export.name().to_string());
                }
            }
        }

        Ok(TypeInfo {
            functions,
            memories,
            tables,
            globals,
        })
    }

    /// Get exported memory as bytes
    pub fn get_memory(&mut self, module_name: &str, export_name: &str) -> Result<Vec<u8>> {
        let key = format!("{}_{}", module_name, export_name);
        if let Some(memory) = self.memories.get(&key) {
            return Ok(memory.data(&self.store).to_vec());
        }
        if let Some(memory) = self.memories.get(export_name) {
            return Ok(memory.data(&self.store).to_vec());
        }
        Err(PolyglotError::SymbolNotFound {
            lang: "wasm".to_string(),
            module: module_name.to_string(),
            symbol: export_name.to_string(),
            error: "Memory not found".to_string(),
        })
    }

    /// Set memory data
    pub fn set_memory(&mut self, module_name: &str, export_name: &str, offset: usize, data: &[u8]) -> Result<()> {
        let key = format!("{}_{}", module_name, export_name);
        if let Some(memory) = self.memories.get_mut(&key) {
            memory.write(&mut self.store, offset, data)
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "wasm".to_string(),
                    message: format!("Failed to write memory: {}", e),
                })?;
            return Ok(());
        }
        // Try the export_name directly
        if let Some(memory) = self.memories.get_mut(export_name) {
            memory.write(&mut self.store, offset, data)
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "wasm".to_string(),
                    message: format!("Failed to write memory: {}", e),
                })?;
            return Ok(());
        }
        Err(PolyglotError::SymbolNotFound {
            lang: "wasm".to_string(),
            module: module_name.to_string(),
            symbol: export_name.to_string(),
            error: "Memory not found".to_string(),
        })
    }

    /// List all loaded modules
    pub fn list_modules(&self) -> Vec<String> {
        self.modules.keys().cloned().collect()
    }

    /// Check if a module is loaded
    pub fn is_module_loaded(&self, name: &str) -> bool {
        self.modules.contains_key(name)
    }
}

#[cfg(feature = "wasmtime")]
impl Default for WasmBridge {
    fn default() -> Self {
        WasmBridge::new()
    }
}

/// Convert RuntimeValue to wasmtime::Val
#[cfg(feature = "wasmtime")]
pub fn convert_runtime_to_wasm(value: &RuntimeValue) -> wasmtime::Val {
    match value {
        RuntimeValue::Null => wasmtime::Val::I32(0),
        RuntimeValue::Bool(b) => wasmtime::Val::I32(if *b { 1 } else { 0 }),
        RuntimeValue::Int(i) => {
            if *i >= i32::MIN as i64 && *i <= i32::MAX as i64 {
                wasmtime::Val::I32(*i as i32)
            } else {
                wasmtime::Val::I64(*i)
            }
        }
        RuntimeValue::Float(f) => {
            if (*f as f32) as f64 == *f {
                wasmtime::Val::F32((*f as f32).to_bits())
            } else {
                wasmtime::Val::F64((*f).to_bits())
            }
        }
        RuntimeValue::String(s) => {
            // For strings, we typically pass a pointer and length
            // This is a simplified version - real implementation would need proper memory management
            wasmtime::Val::I32(s.len() as i32)
        }
        RuntimeValue::Bytes(bytes) => {
            wasmtime::Val::I32(bytes.len() as i32)
        }
        RuntimeValue::Wasm(wv) => {
            match wv {
                WasmValue::I32(i) => wasmtime::Val::I32(*i),
                WasmValue::I64(i) => wasmtime::Val::I64(*i),
                WasmValue::F32(f) => wasmtime::Val::F32(f.to_bits()),
                WasmValue::F64(f) => wasmtime::Val::F64(f.to_bits()),
                WasmValue::V128(v) => wasmtime::Val::V128(wasmtime::V128::from(*v as u128)),
                WasmValue::Ref(r) => wasmtime::Val::I64(*r as i64),
            }
        }
        _ => wasmtime::Val::I32(0),
    }
}

/// Convert wasmtime::Val to RuntimeValue
#[cfg(feature = "wasmtime")]
pub fn convert_wasm_to_runtime(value: wasmtime::Val) -> RuntimeValue {
    match value {
        wasmtime::Val::I32(i) => RuntimeValue::Int(i as i64),
        wasmtime::Val::I64(i) => RuntimeValue::Int(i),
        wasmtime::Val::F32(f) => RuntimeValue::Float(f32::from_bits(f) as f64),
        wasmtime::Val::F64(f) => RuntimeValue::Float(f64::from_bits(f)),
        wasmtime::Val::V128(v) => RuntimeValue::Wasm(WasmValue::V128(v.as_u128() as i128)),
        // wasmtime::Val::Ref is not handled - return Null for references
        _ => RuntimeValue::Null,
    }
}

#[cfg(feature = "wasmtime")]
impl LanguageBridge for WasmBridge {
    fn name(&self) -> &str {
        "wasm"
    }

    fn initialize(&mut self) -> std::result::Result<(), crate::polyglot::error_handling::PolyglotError> {
        // Engine is already initialized in new()
        Ok(())
    }

    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> std::result::Result<RuntimeValue, crate::polyglot::error_handling::PolyglotError> {
        // Try to call from the first loaded module
        let module_name = self.modules.keys().next().cloned();
        if let Some(name) = module_name {
            self.call_fn(&name, func_name, args)
        } else {
            Err(PolyglotError::BridgeError {
                lang: "wasm".to_string(),
                message: "No modules loaded".to_string(),
            })
        }
    }

    fn load_module(&mut self, path: &str) -> std::result::Result<(), crate::polyglot::error_handling::PolyglotError> {
        // Use the filename without extension as module name
        let name = std::path::Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("main");
        self.load_file(name, path)
    }

    fn get_attr(&self, _module: &str, _name: &str) -> std::result::Result<RuntimeValue, crate::polyglot::error_handling::PolyglotError> {
        Err(PolyglotError::Unsupported {
            operation: "get_attr".to_string(),
            reason: "WASM modules don't support get_attr".to_string(),
        })
    }

    fn set_attr(&mut self, _module: &str, _name: &str, _value: RuntimeValue) -> std::result::Result<(), crate::polyglot::error_handling::PolyglotError> {
        Err(PolyglotError::Unsupported {
            operation: "set_attr".to_string(),
            reason: "WASM modules don't support set_attr".to_string(),
        })
    }

    fn is_module_loaded(&self, path: &str) -> bool {
        let name = std::path::Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(path);
        self.modules.contains_key(name)
    }

    fn shutdown(&mut self) -> std::result::Result<(), crate::polyglot::error_handling::PolyglotError> {
        self.modules.clear();
        self.instances.clear();
        self.memories.clear();
        Ok(())
    }
}

// Stub implementations when wasmtime is not enabled
#[cfg(not(feature = "wasmtime"))]
impl WasmBridge {
    pub fn new() -> Self { WasmBridge }
    pub fn load_module(&mut self, _name: &str, _wasm_bytes: &[u8]) -> crate::polyglot::error_handling::Result<()> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "wasm".to_string(),
            reason: "wasmtime feature not enabled".to_string(),
        })
    }
    pub fn load_file(&mut self, _name: &str, _path: &str) -> crate::polyglot::error_handling::Result<()> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "wasm".to_string(),
            reason: "wasmtime feature not enabled".to_string(),
        })
    }
    pub fn call_fn(&mut self, _module_name: &str, _func_name: &str, _args: &[crate::polyglot::runtime_value::RuntimeValue]) -> crate::polyglot::error_handling::Result<crate::polyglot::runtime_value::RuntimeValue> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "wasm".to_string(),
            reason: "wasmtime feature not enabled".to_string(),
        })
    }
    pub fn get_type_info(&self, _name: &str) -> crate::polyglot::error_handling::Result<crate::polyglot::runtime_value::RuntimeValue> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "wasm".to_string(),
            reason: "wasmtime feature not enabled".to_string(),
        })
    }
    pub fn get_memory(&mut self, _module_name: &str, _export_name: &str) -> crate::polyglot::error_handling::Result<Vec<u8>> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "wasm".to_string(),
            reason: "wasmtime feature not enabled".to_string(),
        })
    }
    pub fn set_memory(&mut self, _module_name: &str, _export_name: &str, _offset: usize, _data: &[u8]) -> crate::polyglot::error_handling::Result<()> {
        Err(crate::polyglot::error_handling::PolyglotError::BridgeNotAvailable {
            lang: "wasm".to_string(),
            reason: "wasmtime feature not enabled".to_string(),
        })
    }
    pub fn list_modules(&self) -> Vec<String> { vec![] }
    pub fn is_module_loaded(&self, _name: &str) -> bool { false }
}

#[cfg(not(feature = "wasmtime"))]
impl Default for WasmBridge {
    fn default() -> Self { Self }
}
