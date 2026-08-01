// src/polyglot/bridges/mod.rs
//! # Language Bridges
//!
//! This module contains bridges between WClang and all supported languages.
//! Each bridge provides:
//! - Native call INTO that language (WClang calls Python, Rust, etc.)
//! - Native call FROM that language (Python calls WClang functions)
//! - Type marshaling
//! - Error propagation
//! - Async support

#[cfg(feature = "polyglot")]
pub mod python;
#[cfg(feature = "polyglot")]
pub mod rust;
#[cfg(feature = "polyglot")]
pub mod c_lang;
#[cfg(feature = "polyglot")]
pub mod java;
#[cfg(feature = "polyglot")]
pub mod julia;
#[cfg(feature = "polyglot")]
pub mod r_lang;
#[cfg(feature = "polyglot")]
pub mod go_lang;
#[cfg(feature = "polyglot")]
pub mod swift;
#[cfg(feature = "polyglot")]
pub mod zig;
#[cfg(feature = "polyglot")]
pub mod dotnet;
#[cfg(feature = "polyglot")]
pub mod matlab;
#[cfg(all(feature = "polyglot", feature = "wasmtime"))]
pub mod wasm;
#[cfg(all(feature = "polyglot", feature = "mlua"))]
pub mod lua;

// Re-exports
#[cfg(feature = "polyglot")]
pub use python::PythonBridge;
#[cfg(feature = "polyglot")]
pub use rust::RustBridge;
#[cfg(feature = "polyglot")]
pub use c_lang::CBridge;
#[cfg(feature = "polyglot")]
pub use java::JavaBridge;
#[cfg(feature = "polyglot")]
pub use julia::JuliaBridge;
#[cfg(feature = "polyglot")]
pub use r_lang::RBridge;
#[cfg(feature = "polyglot")]
pub use go_lang::GoBridge;
#[cfg(feature = "polyglot")]
pub use swift::SwiftBridge;
#[cfg(feature = "polyglot")]
pub use zig::ZigBridge;
#[cfg(feature = "polyglot")]
pub use dotnet::DotNetBridge;
#[cfg(feature = "polyglot")]
pub use matlab::MatlabBridge;
#[cfg(all(feature = "polyglot", feature = "wasmtime"))]
pub use crate::polyglot::bridges::wasm::WasmBridge;
#[cfg(not(all(feature = "polyglot", feature = "wasmtime")))]
pub use crate::polyglot::languages::StubBridge as WasmBridge;
#[cfg(all(feature = "polyglot", feature = "mlua"))]
pub use crate::polyglot::bridges::lua::LuaBridge;
#[cfg(not(all(feature = "polyglot", feature = "mlua")))]
pub use crate::polyglot::languages::StubBridge as LuaBridge;

use crate::polyglot::runtime_value::RuntimeValue;
use crate::polyglot::error_handling::Result;

/// A language bridge trait - implemented by all language bridges
pub trait LanguageBridge {
    /// The language name
    fn name(&self) -> &str;

    /// Initialize the bridge (load interpreter, etc.)
    fn initialize(&mut self) -> Result<()>;

    /// Call a function in this language
    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue>;

    /// Load a module/library
    fn load_module(&mut self, path: &str) -> Result<()>;

    /// Get an attribute from a loaded module
    fn get_attr(&self, module: &str, name: &str) -> Result<RuntimeValue>;

    /// Set an attribute on a loaded module
    fn set_attr(&mut self, module: &str, name: &str, value: RuntimeValue) -> Result<()>;

    /// Check if a module is loaded
    fn is_module_loaded(&self, path: &str) -> bool;

    /// Shutdown the bridge
    fn shutdown(&mut self) -> Result<()>;
}
