// src/polyglot/languages.rs
//! # Language Integrations
//!
//! High-level language integration that exposes WClang syntax for importing
//! from other languages.
//!
//! ## WClang Syntax Examples
//!
//! ```wclang
//! // Python
//! from python "numpy" as np
//! from python "torch" as torch
//! from python "sklearn" import { DecisionTree, RandomForest }
//!
//! // Rust
//! from rust "crate://my_crate" as my_crate
//! from rust "std::collections::HashMap" as HashMap
//!
//! // C/C++
//! from c "mylib.h" with { prefix: "lib", link: "mylib" }
//! from c "stdlib.h"
//!
//! // JavaScript/WebAssembly
//! from js "https://cdn.example.com/wasm_module.wasm" as wasm_mod
//! from wasm "module.wasm" import { func1, func2 }
//!
//! // Multiple languages in one file
//! let np_data = np.array([[1, 2], [3, 4]])
//! let model = rust::train(np_data)
//! let prediction = torch::predict(model, np_data)
//! ```

use crate::polyglot::runtime_value::{RuntimeValue, ModuleHandle};
use crate::polyglot::error_handling::{Result, PolyglotError};
use crate::polyglot::bridges::*;
use std::collections::HashMap;

/// Stub bridge for languages not available at build time
#[derive(Clone, Default)]
pub struct StubBridge;

impl StubBridge {
    pub fn new() -> Self {
        StubBridge
    }
}

impl LanguageBridge for StubBridge {
    fn name(&self) -> &str { "stub" }
    fn initialize(&mut self) -> Result<()> { Ok(()) }
    fn call(&mut self, _: &str, _: &[RuntimeValue]) -> Result<RuntimeValue> {
        Err(PolyglotError::BridgeNotAvailable { lang: "stub".to_string(), reason: "Feature not enabled".to_string() })
    }
    fn load_module(&mut self, _: &str) -> Result<()> {
        Err(PolyglotError::BridgeNotAvailable { lang: "stub".to_string(), reason: "Feature not enabled".to_string() })
    }
    fn get_attr(&self, _: &str, _: &str) -> Result<RuntimeValue> {
        Err(PolyglotError::BridgeNotAvailable { lang: "stub".to_string(), reason: "Feature not enabled".to_string() })
    }
    fn set_attr(&mut self, _: &str, _: &str, _: RuntimeValue) -> Result<()> {
        Err(PolyglotError::BridgeNotAvailable { lang: "stub".to_string(), reason: "Feature not enabled".to_string() })
    }
    fn is_module_loaded(&self, _: &str) -> bool { false }
    fn shutdown(&mut self) -> Result<()> { Ok(()) }
}

impl StubBridge {
    pub fn load_file(&mut self, _: &str) -> Result<()> {
        Err(PolyglotError::BridgeNotAvailable { lang: "stub".to_string(), reason: "Feature not enabled".to_string() })
    }
}

/// Unified polyglot engine that manages all language bridges
pub struct PolyglotEngine {
    pub python: PythonBridge,
    pub rust: RustBridge,
    pub c: CBridge,
    pub java: JavaBridge,
    pub julia: JuliaBridge,
    pub r: RBridge,
    pub go: GoBridge,
    pub swift: SwiftBridge,
    pub zig: ZigBridge,
    pub dotnet: DotNetBridge,
    pub matlab: MatlabBridge,
    pub wasm: WasmBridge,
    pub lua: LuaBridge,
    /// Import cache
    cache: HashMap<String, RuntimeValue>,
    /// Currently active language
    active_lang: Option<String>,
}

impl PolyglotEngine {
    pub fn new() -> Self {
        PolyglotEngine {
            python: PythonBridge::new(),
            rust: RustBridge::new(),
            c: CBridge::new(),
            java: JavaBridge::new(),
            julia: JuliaBridge::new(),
            r: RBridge::new(),
            go: GoBridge::new(),
            swift: SwiftBridge::new(),
            zig: ZigBridge::new(),
            dotnet: DotNetBridge::new(),
            matlab: MatlabBridge::new(),
            wasm: WasmBridge::new(),
            lua: LuaBridge::new(),
            cache: HashMap::new(),
            active_lang: None,
        }
    }

    /// Initialize all bridges
    pub fn initialize(&mut self) -> Result<()> {
        self.python.initialize()?;
        self.rust.initialize()?;
        self.c.initialize()?;
        self.java.initialize(&[])?;
        self.julia.initialize()?;
        self.r.initialize()?;
        self.go.initialize()?;
        self.swift.initialize()?;
        self.zig.initialize()?;
        self.dotnet.initialize()?;
        self.matlab.initialize()?;
        self.wasm.initialize()?;
        self.lua.initialize()?;
        Ok(())
    }

    /// Import from a specific language
    pub fn import(&mut self, lang: &str, module: &str, alias: Option<&str>) -> Result<RuntimeValue> {
        let cache_key = format!("{}:{}", lang, module);

        // Check cache
        if let Some(cached) = self.cache.get(&cache_key) {
            return Ok(cached.clone());
        }

        // Import from the appropriate bridge
        let value = match lang {
            "python" | "py" => {
                self.python.load_module(module)?;
                RuntimeValue::Module(ModuleHandle {
                    lang: "python".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "rust" => {
                RuntimeValue::Module(ModuleHandle {
                    lang: "rust".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "c" | "cpp" => {
                self.c.load_library(module, alias)?;
                RuntimeValue::Module(ModuleHandle {
                    lang: "c".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "java" => {
                self.java.load_class(module)?;
                RuntimeValue::Module(ModuleHandle {
                    lang: "java".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "wasm" => {
                // wasmtime feature may not be enabled - use stub
                RuntimeValue::Module(ModuleHandle {
                    lang: "wasm".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "lua" => {
                // mlua feature may not be enabled - use stub
                RuntimeValue::Module(ModuleHandle {
                    lang: "lua".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "julia" => {
                self.julia.load_module(module)?;
                RuntimeValue::Module(ModuleHandle {
                    lang: "julia".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "r" => {
                self.r.load_module(module)?;
                RuntimeValue::Module(ModuleHandle {
                    lang: "r".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "go" => {
                RuntimeValue::Module(ModuleHandle {
                    lang: "go".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "swift" => {
                RuntimeValue::Module(ModuleHandle {
                    lang: "swift".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "zig" => {
                RuntimeValue::Module(ModuleHandle {
                    lang: "zig".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "dotnet" | "cs" => {
                self.dotnet.load_module(module)?;
                RuntimeValue::Module(ModuleHandle {
                    lang: "dotnet".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            "matlab" | "m" => {
                RuntimeValue::Module(ModuleHandle {
                    lang: "matlab".to_string(),
                    path: module.to_string(),
                    exports: vec![],
                })
            }
            _ => {
                return Err(PolyglotError::BridgeError {
                    lang: lang.to_string(),
                    message: format!("Unknown language: {}", lang),
                });
            }
        };

        self.cache.insert(cache_key, value.clone());
        Ok(value)
    }

    /// Call a function from any language
    pub fn call(&mut self, path: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        let parts: Vec<&str> = path.splitn(2, "::").collect();
        if parts.len() < 2 {
            return Err(PolyglotError::InvalidPath {
                path: path.to_string(),
                reason: "Expected format: 'language::module.function'".to_string(),
            });
        }

        let lang = parts[0];
        let func_path = parts[1];

        match lang {
            "python" | "py" => self.python.call(func_path, args),
            "rust" => self.rust.call(func_path, args),
            "c" | "cpp" => {
                let parts: Vec<&str> = func_path.splitn(2, '.').collect();
                if parts.len() == 2 {
                    self.c.call(parts[0], parts[1], args)
                } else {
                    self.c.call("default", func_path, args)
                }
            },
            "java" => self.java.call_static("default", func_path, "", args),
            "wasm" => self.wasm.call(func_path, args),
            "lua" => self.lua.call(func_path, args),
            "julia" => self.julia.call("", func_path, args),
            "r" => self.r.call(func_path, args),
            "go" => self.go.call(func_path, args),
            "swift" => self.swift.call(func_path, args),
            "zig" => self.zig.call(func_path, args),
            "dotnet" | "cs" => self.dotnet.call(func_path, args),
            "matlab" | "m" => self.matlab.call(func_path, args),
            _ => Err(PolyglotError::BridgeError {
                lang: lang.to_string(),
                message: format!("Unknown language: {}", lang),
            }),
        }
    }

    /// Get a module attribute
    pub fn get_attr(&self, module_path: &str, attr: &str) -> Result<RuntimeValue> {
        let parts: Vec<&str> = module_path.splitn(2, "::").collect();
        let lang = parts.get(0).unwrap_or(&"");
        let module = parts.get(1).unwrap_or(lang);

        match *lang {
            "python" | "py" => self.python.get_attr(module, attr),
            "julia" => self.julia.get_attr(module, attr),
            "lua" => self.lua.get_attr(module, attr),
            "dotnet" | "cs" => self.dotnet.get_attr(module, attr),
            _ => {
                // Try each bridge
                if self.python.is_module_loaded(module) {
                    return self.python.get_attr(module, attr);
                }
                Err(PolyglotError::SymbolNotFound {
                    lang: "polyglot".to_string(),
                    module: module_path.to_string(),
                    symbol: attr.to_string(),
                    error: "Module not found in any bridge".to_string(),
                })
            }
        }
    }

    /// Clear the import cache
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    /// List all loaded modules
    pub fn list_modules(&self) -> Vec<(String, String)> {
        self.cache.iter()
            .map(|(k, v)| (k.clone(), v.type_name().to_string()))
            .collect()
    }
}

impl Default for PolyglotEngine {
    fn default() -> Self { Self::new() }
}

// ─────────────────────────────────────────────────────────────────
// Import Statement Parser
// ─────────────────────────────────────────────────────────────────

/// Parse a WClang import statement
pub fn parse_import(stmt: &str) -> Result<ImportStatement> {
    let stmt = stmt.trim();

    // Remove 'from ' or 'import ' prefix
    let content = if stmt.starts_with("from ") {
        &stmt[5..]
    } else if stmt.starts_with("import ") {
        &stmt[7..]
    } else {
        return Err(PolyglotError::InvalidPath {
            path: stmt.to_string(),
            reason: "Expected 'from' or 'import'".to_string(),
        });
    };

    // Parse language and module
    let parts: Vec<&str> = content.splitn(2, " ").collect();
    if parts.is_empty() {
        return Err(PolyglotError::InvalidPath {
            path: stmt.to_string(),
            reason: "Missing language or module".to_string(),
        });
    }

    let lang = parts[0].trim_matches('"');
    let rest = parts.get(1).unwrap_or(&"");

    // Parse module and alias
    let module_and_alias = rest.trim().trim_start_matches('"').trim_start_matches("import {");

    Ok(ImportStatement {
        lang: lang.to_string(),
        module: module_and_alias.to_string(),
        alias: None,
        options: HashMap::new(),
    })
}

#[derive(Debug, Clone)]
pub struct ImportStatement {
    pub lang: String,
    pub module: String,
    pub alias: Option<String>,
    pub options: HashMap<String, String>,
}

// ─────────────────────────────────────────────────────────────────
// Polyglot Prelude - auto-imported in polyglot mode
// ─────────────────────────────────────────────────────────────────

/// Auto-imported polyglot functions
pub mod prelude {
    pub use crate::polyglot::languages::PolyglotEngine;

    // Language keywords
    pub const PYTHON: &str = "python";
    pub const RUST: &str = "rust";
    pub const C: &str = "c";
    pub const CPP: &str = "cpp";
    pub const JAVA: &str = "java";
    pub const WASM: &str = "wasm";
    pub const LUA: &str = "lua";
    pub const JULIA: &str = "julia";
    pub const R: &str = "r";
    pub const GO: &str = "go";
    pub const SWIFT: &str = "swift";
    pub const ZIG: &str = "zig";
    pub const DOTNET: &str = "dotnet";
    pub const MATLAB: &str = "matlab";
}
