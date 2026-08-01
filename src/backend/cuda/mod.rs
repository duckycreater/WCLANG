// src/backend/cuda/mod.rs
//!
//! CUDA backend API for the WClang compiler.
//!
//! This module exposes a stable, dependency-free façade over a hypothetical
//! CUDA toolchain. The actual CUDA driver / runtime binding is intentionally
//! *not* pulled in at the Rust level (NVIDIA's bindings are Linux-only and
//! pull a heavy native dependency tree). Instead, the backend
//!
//! 1. accepts a high-level [`crate::ml::ml_ir::MLGraph`] from the ML
//!    pipeline,
//! 2. lowers it to CUDA C99 + cuBLAS calls via [`codegen::emit_cuda`], and
//! 3. shells out to `nvcc` / `cuobjdump` (in a real deployment) to produce
//!    a runnable binary or PTX blob.
//!
//! In the current reference implementation the "compile" step just returns
//! the generated CUDA source so it can be inspected, written to disk, or
//! piped to a CI-side `nvcc` invocation.
//!
//! The module is gated behind the `gpu` Cargo feature so that non-GPU
//! builds (Windows, macOS without the CUDA SDK, CI on Linux without the
//! driver, ...) do not pay any compile-time cost.
//!
//! # Example
//!
//! ```ignore
//! use wc_compiler::backend::cuda::{CudaBackend, CudaConfig};
//! use wc_compiler::ml::ml_ir::{MLGraphBuilder, Shape, DType};
//!
//! let mut b = MLGraphBuilder::new();
//! let x = b.input(Shape(vec![1, 784]), DType::F32);
//! let w = b.weight(Shape(vec![10, 784]), DType::F32);
//! let bias = b.weight(Shape(vec![10]), DType::F32);
//! let y = b.linear(x, w, bias);
//! b.output(y);
//! let graph = b.finish();
//!
//! let backend = CudaBackend::new(CudaConfig::default());
//! let cuda_src = backend.compile(&graph).expect("compile");
//! ```

pub mod codegen;

use serde::{Deserialize, Serialize};

/// Backend configuration.
///
/// All fields are public so that users can mutate them in place
/// (`backend.config.sm_version = 80`) or build a config from a JSON file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CudaConfig {
    /// Ordinal of the target GPU (`cudaSetDevice` argument).
    pub device_id: u32,
    /// Compute capability of the target device, multiplied by 10
    /// (e.g. SM 8.6 -> 86). Used to choose kernel templates.
    pub sm_version: u32,
    /// Optimization level forwarded to `nvcc --opt-level`. 0..=3.
    pub optimization_level: u8,
    /// If `true`, prefer `cublasGemmEx` with `CUDA_R_16F` over the FP32 path.
    pub use_tensor_cores: bool,
}

impl Default for CudaConfig {
    fn default() -> Self {
        CudaConfig {
            device_id: 0,
            // Ampere-class default (A100 / RTX 30-series).
            sm_version: 80,
            optimization_level: 3,
            use_tensor_cores: true,
        }
    }
}

impl CudaConfig {
    /// Construct a config targeting a specific SM compute capability.
    pub fn for_sm(sm: u32) -> Self {
        CudaConfig {
            sm_version: sm,
            ..CudaConfig::default()
        }
    }

    /// Disable tensor-core based fast paths.
    pub fn without_tensor_cores(mut self) -> Self {
        self.use_tensor_cores = false;
        self
    }

    /// Set the GPU ordinal.
    pub fn with_device(mut self, device_id: u32) -> Self {
        self.device_id = device_id;
        self
    }
}

/// CUDA backend entry-point.
///
/// The backend is cheap to construct (it only stores a config); the heavy
/// work happens inside [`CudaBackend::compile`].
#[derive(Debug, Clone)]
pub struct CudaBackend {
    /// Configuration used for every compile invocation.
    pub config: CudaConfig,
}

impl CudaBackend {
    /// Create a new backend with the supplied config.
    pub fn new(config: CudaConfig) -> Self {
        CudaBackend { config }
    }

    /// Compile an [`MLGraph`] down to CUDA C99 source code.
    ///
    /// On success the returned `String` is a self-contained CUDA program
    /// (headers, kernels, host launcher). The caller is responsible for
    /// handing it to `nvcc` or any other CUDA-compatible compiler.
    ///
    /// Errors are returned as `Err(String)` rather than a custom error
    /// type to keep the public API surface minimal.
    pub fn compile(&self, graph: &crate::ml::ml_ir::MLGraph) -> Result<String, String> {
        if graph.ops.is_empty() && graph.outputs.is_empty() {
            return Err("cannot compile an empty ML graph".to_string());
        }
        Ok(codegen::emit_cuda(graph))
    }

    /// Returns the PTX ISA version targeted by this config.
    ///
    /// The mapping is approximate: real `nvcc` ships per-driver PTX
    /// versions, but the values returned here line up with the most common
    /// toolchain shipping for each compute capability.
    pub fn ptx_version(&self) -> &'static str {
        match self.config.sm_version {
            30..=37 => "4.0",
            50..=53 => "5.0",
            60..=62 => "6.0",
            70..=72 => "7.0",
            75 => "7.5",
            80..=86 => "8.0",
            87..=89 => "8.7",
            90 => "9.0",
            100..=120 => "10.0",
            _ => "8.0",
        }
    }

    /// Convenience: produce a `(sm_arch, ptx_version)` pair as a tuple,
    /// ready to be passed to `nvcc -arch=sm_X -ptx`.
    pub fn nvcc_arch_flags(&self) -> String {
        format!(
            "-arch=sm_{} -ptx",
            self.config.sm_version
        )
    }

    /// True if the configured device is at least Ampere-class and therefore
    /// expected to expose 3rd-gen tensor cores.
    pub fn has_tensor_cores(&self) -> bool {
        self.config.use_tensor_cores && self.config.sm_version >= 80
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ml::ml_ir::{MLGraphBuilder, Shape, DType};

    fn tiny_graph() -> crate::ml::ml_ir::MLGraph {
        let mut b = MLGraphBuilder::with_name("tiny");
        let x = b.input(Shape(vec![1, 4]), DType::F32);
        let w = b.weight(Shape(vec![4, 4]), DType::F32);
        let bias = b.weight(Shape(vec![4]), DType::F32);
        let y = b.linear(x, w, bias);
        b.output(y);
        b.finish()
    }

    #[test]
    fn default_config_targets_ampere() {
        let cfg = CudaConfig::default();
        assert_eq!(cfg.sm_version, 80);
        assert!(cfg.use_tensor_cores);
    }

    #[test]
    fn compile_emits_cuda_source() {
        let be = CudaBackend::new(CudaConfig::default());
        let src = be.compile(&tiny_graph()).expect("compile ok");
        assert!(src.contains("#include <cuda_runtime.h>"));
        assert!(src.contains("__global__"));
    }

    #[test]
    fn ptx_version_for_sm80_is_8_0() {
        let be = CudaBackend::new(CudaConfig::for_sm(80));
        assert_eq!(be.ptx_version(), "8.0");
    }

    #[test]
    fn empty_graph_is_rejected() {
        let be = CudaBackend::new(CudaConfig::default());
        let g = crate::ml::ml_ir::MLGraph::new("empty");
        assert!(be.compile(&g).is_err());
    }
}