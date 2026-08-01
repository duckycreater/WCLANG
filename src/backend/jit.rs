//! JIT compiler stubs.
//!
//! In Sprint 1 the JIT path is intentionally minimal: we expose a stable
//! API (`Jit::compile`) that the rest of the compiler can depend on, but
//! the actual Cranelift integration is gated behind the `jit` cargo
//! feature and only available on supported platforms.
//!
//! The longer term plan is:
//! * Add `cranelift-codegen`, `cranelift-module`, `cranelift-jit`,
//!   `cranelift-native` as `[features] jit = [...]` dependencies.
//! * Replace this stub with a real Cranelift-driven machine code emitter.
//!
//! Until that lands, callers fall back to the tree-walking interpreter or
//! the bytecode VM, both of which already work for every example in
//! [`examples/`](../../examples).

use std::fmt;

/// Trait implemented by every JIT strategy.
pub trait JitStrategy: fmt::Debug {
    /// Compile a numeric helper (e.g. `add_ints`) into a native function.
    ///
    /// Returns `Ok(code_ptr)` if the host actually emitted machine code; the
    /// pointer is valid for the lifetime of this strategy.
    fn compile_binary_i64(&mut self, name: &str, op: BinaryOp) -> Result<JitPtr, JitError>;

    /// Pretty name used by `--list-backends`.
    fn name(&self) -> &'static str;
}

/// Stable handle to a compiled native function.
#[derive(Debug, Clone, Copy)]
pub struct JitPtr {
    code_ptr: *const u8,
}

impl JitPtr {
    /// Creates a handle from a function pointer.
    #[inline]
    pub fn from_fn<T>(f: *const T) -> Self {
        Self { code_ptr: f as *const u8 }
    }

    #[inline]
    pub fn as_ptr(self) -> *const u8 {
        self.code_ptr
    }
}

// SAFETY: machine code is invariant once compiled; we never mutate it.
unsafe impl Send for JitPtr {}
unsafe impl Sync for JitPtr {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Mul,
}

#[derive(Debug, thiserror::Error)]
pub enum JitError {
    #[error("JIT disabled: enable the `jit` cargo feature and rebuild with a supported toolchain")]
    Disabled,
    #[error("JIT backend error: {0}")]
    Backend(String),
}

/// Default strategy — `Disabled`. The compiler keeps running via the
/// interpreter, with no machine code emitted.
#[derive(Debug)]
pub struct DisabledJit;

impl JitStrategy for DisabledJit {
    fn compile_binary_i64(&mut self, _name: &str, _op: BinaryOp) -> Result<JitPtr, JitError> {
        Err(JitError::Disabled)
    }

    fn name(&self) -> &'static str {
        "disabled"
    }
}

impl Default for Box<dyn JitStrategy> {
    fn default() -> Self {
        Box::new(DisabledJit)
    }
}

/// Resolve the strategy requested by `--backend=jit`. Returns the disabled
/// stub when the `jit` feature is off so the rest of the code can stay
/// unconditional.
pub fn default_jit() -> Box<dyn JitStrategy> {
    // Real Cranelift strategy will be plugged in here once the feature lands.
    Box::new(DisabledJit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_reports_error() {
        let mut jit = DisabledJit;
        let err = jit.compile_binary_i64("add", BinaryOp::Add).unwrap_err();
        assert_eq!(err, JitError::Disabled);
    }
}
