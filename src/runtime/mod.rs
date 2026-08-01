// WCLANG Runtime Module Exports
// Re-exports standard library modules

pub mod core;
pub mod io;
pub mod fs;
pub mod net;
pub mod http;
pub mod arena;
#[path = "memory.rs"]
pub mod alloc; 
pub mod tensor;
pub mod async_runtime;
pub mod gc;

// Global prelude
pub use core::*;
