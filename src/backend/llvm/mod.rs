//! LLVM backend internals.
//!
//! This module hosts the inkwell-based LLVM IR generator for WClang.
//! Sub-modules:
//!
//! - [`types`]:   WClang ↔ LLVM type mapping (the `LlvmType` IR-level enum,
//!                `TypeMapper`, ABI classification, ...).
//! - [`codegen`]: Light-weight in-memory IR data structures used for testing
//!                and for the original hand-rolled emitter.
//! - [`emitter`]: Pure-text IR emitter and `IrBuilder` helper used when the
//!                `llvm` cargo feature is *not* enabled.
//! - [`runtime`]: Declarations of WClang runtime helpers (`wclang_print_i32`,
//!                `wclang_alloc`, ...).
//! - [`ir_codegen`]: Bridge from midend IR (SSA + optimized) to textual
//!                LLVM IR. Always available.
//! - [`compile`]: **The real inkwell-based compiler** that lowers a
//!                [`crate::frontend::ast::Program`] into an LLVM module.
//!                Activated via the `llvm` cargo feature.

#![allow(clippy::module_inception)]

pub mod types;
pub mod codegen;
pub mod emitter;
pub mod runtime;
pub mod ir_codegen;

#[cfg(feature = "llvm")]
pub mod compile;

// Re-export the most useful items at the module root so that downstream
// callers can do `use wc_compiler::backend::llvm::*`.
pub use self::types::{AbiType, LlvmType, TypeContext, TypeMapper};
pub use self::codegen::{BasicBlock as IrBlock, CodeGen, Instruction};
pub use self::emitter::{IrBuilder, IrFormat, Emitter};
pub use self::runtime::{RuntimeFunc, RuntimeError, WClangRuntime};
pub use self::ir_codegen::emit_module as emit_ir_module;