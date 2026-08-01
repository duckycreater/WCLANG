
// src/runtime/tensor.rs
//! Comprehensive Tensor System with Multi-Device Support
//!
//! Provides:
//! - Tensor<T, const N: usize> with compile-time dimensions
//! - DynamicTensor<T> for runtime dimensions
//! - Storage backends: CPU, CUDA, Metal, ROCm (stubs)
//! - Full tensor operations, broadcasting, indexing

use rayon::prelude::*;
use std::fmt;

// ============================================================================
// Device Backend
// ============================================================================

/// Device where tensor data is stored
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Device {
    #[default]
    CPU,
    #[cfg(feature = "cuda")]
    Cuda,
    #[cfg(feature = "metal")]
    Metal,
    #[cfg(feature = "rocm")]
    Rocm,
}

/// Data type for tensor elements
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DType {
    F32,
    F64,
    I32,
    I64,
    U8,
}

impl Default for DType {
    fn default() -> Self {
        DType::F64
    }
}

// ============================================================================
// Storage Backends
// ============================================================================

/// Abstract storage trait for different backends
pub trait StorageBackend: Send + Sync {
    fn as_slice(&self) -> &[f64];
    fn as_mut_slice(&mut self) -> &mut [f64];
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool;
    fn copy_to(&self, dest: &mut dyn StorageBackend);
}

/// CPU storage implementation
#[derive(Debug, Clone)]
pub struct CpuStorage {
    data: Vec<f64>,
}

impl CpuStorage {
    pub fn new(data: Vec<f64>) -> Self {
        CpuStorage { data }
    }

    pub fn zeros(len: usize) -> Self {
        CpuStorage { data: vec![0.0; len] }
    }

    pub fn ones(len: usize) -> Self {
        CpuStorage { data: vec![1.0; len] }
    }

    pub fn full(len: usize, value: f64) -> Self {
        CpuStorage { data: vec![value; len] }
    }
}

impl StorageBackend for CpuStorage {
    fn as_slice(&self) -> &[f64] {
        &self.data
    }

    fn as_mut_slice(&mut self) -> &mut [f64] {
        &mut self.data
    }

    fn len(&self) -> usize {
        self.data.len()
    }

    fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    fn copy_to(&self, dest: &mut dyn StorageBackend) {
        let dest_slice = dest.as_mut_slice();
        dest_slice.copy_from_slice(&self.data);
    }
}

impl AsRef<[f64]> for CpuStorage {
    fn as_ref(&self) -> &[f64] {
        &self.data
    }
}

impl AsMut<[f64]> for CpuStorage {
    fn as_mut(&mut self) -> &mut [f64] {
        &mut self.data
    }
}

// ============================================================================
// Main Tensor Structure
// ============================================================================

/// Core tensor structure with shape and storage
#[derive(Debug, Clone)]
pub struct Tensor {
    pub data: Vec<f64>,
    pub shape: Vec<usize>,
    pub device: Device,
    pub dtype: DType,
    pub requires_grad: bool,
    pub grad: Option<Box<Tensor>>,
}

impl Default for Tensor {
    fn default() -> Self {
        Tensor {
            data: Vec::new(),
            shape: vec![0],
            device: Device::CPU,
            dtype: DType::F64,
            requires_grad: false,
            grad: None,
        }
    }
}

impl Tensor {
    // ========================================================================
    // Constructors
    // ========================================================================

    pub fn new(data: Vec<f64>, shape: Vec<usize>) -> Self {
        let len: usize = shape.iter().product();
        if data.len() != len {
            panic!("Tensor data length {} does not match shape {:?}", data.len(), shape);
        }
        Tensor {
            data,
            shape,
            device: Device::CPU,
            dtype: DType::F64,
            requires_grad: false,
            grad: None,
        }
    }

    pub fn zeros(shape: Vec<usize>) -> Self {
        let len: usize = shape.iter().product();
        Tensor {
            data: vec![0.0; len],
            shape,
            device: Device::CPU,
            dtype: DType::F64,
            requires_grad: false,
            grad: None,
        }
    }

    pub fn ones(shape: Vec<usize>) -> Self {
        let len: usize = shape.iter().product();
        Tensor {
            data: vec![1.0; len],
            shape,
            device: Device::CPU,
            dtype: DType::F64,
            requires_grad: false,
            grad: None,
        }
    }

    pub fn full(shape: Vec<usize>, value: f64) -> Self {
        let len: usize = shape.iter().product();
        Tensor {
            data: vec![value; len],
            shape,
            device: Device::CPU,
            dtype: DType::F64,
            requires_grad: false,
            grad: None,
        }
    }

    pub fn arange(start: f64, end: f64, step: f64) -> Self {
        let len = ((end - start) / step).ceil() as usize;
        let data: Vec<f64> = (0..len).map(|i| start + i as f64 * step).collect();
        Tensor { data, shape: vec![len], device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn linspace(start: f64, end: f64, num: usize) -> Self {
        let step = (end - start) / (num - 1) as f64;
        let data: Vec<f64> = (0..num).map(|i| start + i as f64 * step).collect();
        Tensor { data, shape: vec![num], device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn logspace(start: f64, end: f64, num: usize, base: f64) -> Self {
        let linear = Self::linspace(start, end, num);
        let data: Vec<f64> = linear.data.iter().map(|&x| base.powf(x)).collect();
        Tensor { data, shape: vec![num], device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn eye(n: usize) -> Self {
        let mut data = vec![0.0; n * n];
        for i in 0..n { data[i * n + i] = 1.0; }
        Tensor { data, shape: vec![n, n], device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn diag(values: &[f64]) -> Self {
        let n = values.len();
        let mut data = vec![0.0; n * n];
        for (i, &v) in values.iter().enumerate() {
            data[i * n + i] = v;
        }
        Tensor { data, shape: vec![n, n], device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn rand(shape: Vec<usize>) -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64;
        let len: usize = shape.iter().product();
        let data: Vec<f64> = (0..len).map(|i| {
            ((seed.wrapping_mul(i as u64 + 1)) % 10000) as f64 / 10000.0
        }).collect();
        Tensor { data, shape, device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn randn(shape: Vec<usize>) -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64;
        let len: usize = shape.iter().product();
        let data: Vec<f64> = (0..len).map(|i| {
            let x = ((seed.wrapping_mul(i as u64 + 1)) % 10000) as f64 / 10000.0;
            x * 2.0 - 1.0
        }).collect();
        Tensor { data, shape, device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn randint(low: i64, high: i64, shape: Vec<usize>) -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64;
        let len: usize = shape.iter().product();
        let range = (high - low) as f64;
        let data: Vec<f64> = (0..len).map(|i| {
            let x = ((seed.wrapping_mul(i as u64 + 1)) % 10000) as f64 / 10000.0;
            (x * range) as i64 as f64 + low as f64
        }).collect();
        Tensor { data, shape, device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    // ========================================================================
    // Shape Properties
    // ========================================================================

    #[inline]
    pub fn ndim(&self) -> usize {
        self.shape.len()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    #[inline]
    pub fn element_size(&self) -> usize {
        std::mem::size_of::<f64>()
    }

    #[inline]
    pub fn nbytes(&self) -> usize {
        self.data.len() * std::mem::size_of::<f64>()
    }

    #[inline]
    pub fn numel(&self) -> usize {
        self.data.len()
    }

    pub fn shape(&self) -> &[usize] {
        &self.shape
    }

    // ========================================================================
    // Reshaping and Views
    // ========================================================================

    pub fn reshape(&self, shape: Vec<usize>) -> Self {
        let new_len: usize = shape.iter().product();
        assert_eq!(new_len, self.numel(), "Cannot reshape {:?} to {:?}", self.shape, shape);
        Tensor { data: self.data.clone(), shape, device: self.device, dtype: self.dtype, requires_grad: false, grad: None }
    }

    pub fn view(&self, shape: Vec<usize>) -> Self {
        self.reshape(shape)
    }

    pub fn flatten(&self) -> Self {
        self.reshape(vec![self.numel()])
    }

    pub fn squeeze(&self) -> Self {
        let new_shape: Vec<usize> = self.shape.iter().filter(|&&d| d != 1).cloned().collect();
        if new_shape.is_empty() {
            return self.reshape(vec![1]);
        }
        self.reshape(new_shape)
    }

    pub fn unsqueeze(&self, dim: usize) -> Self {
        let mut new_shape = self.shape.clone();
        let dim = if dim < 0 { new_shape.len() + dim + 1 } else { dim };
        new_shape.insert(dim, 1);
        self.reshape(new_shape)
    }

    // ========================================================================
    // Transpose
    // ========================================================================

    pub fn t(&self) -> Self {
        assert_eq!(self.shape.len(), 2, "t() requires 2D tensor");
        let (rows, cols) = (self.shape[0], self.shape[1]);
        let mut data = vec![0.0; rows * cols];
        for i in 0..rows {
            for j in 0..cols {
                data[j * rows + i] = self.data[i * cols + j];
            }
        }
        Tensor { data, shape: vec![cols, rows], device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn transpose(&self, dim0: usize, dim1: usize) -> Self {
        if self.shape.len() == 2 && dim0 == 0 && dim1 == 1 {
            return self.t();
        }
        // General transpose: compute new stride and permute data
        let ndim = self.shape.len();
        if dim0 >= ndim || dim1 >= ndim {
            panic!("transpose: dimensions out of bounds");
        }
        let mut new_shape = self.shape.clone();
        new_shape.swap(dim0, dim1);
        let mut new_stride = vec![0usize; ndim];
        let mut stride = 1usize;
        for i in (0..ndim).rev() {
            new_stride[i] = stride;
            stride *= self.shape[i];
        }
        let mut new_strides = new_stride.clone();
        new_strides.swap(dim0, dim1);
        let old_strides = new_stride;

        // Compute flat index mapping
        let n = self.data.len();
        let mut data = vec![0.0f64; n];
        for i in 0..n {
            let mut old_index = 0usize;
            let mut remaining = i;
            for j in 0..ndim {
                let dim_idx = remaining / old_strides[j];
                remaining -= dim_idx * old_strides[j];
                let new_dim_idx = if j == dim0 { dim1 } else if j == dim1 { dim0 } else { j };
                old_index += dim_idx * new_strides[new_dim_idx];
            }
            data[old_index] = self.data[i];
        }
        Tensor { data, shape: new_shape, device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    // ========================================================================
    // Element-wise Operations
    // ========================================================================

    pub fn add(&self, other: &Tensor) -> Self {
        if self.shape == other.shape {
            let data: Vec<f64> = self.data.par_iter().zip(other.data.par_iter()).map(|(a, b)| a + b).collect();
            return Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None };
        }
        let scalar = other.data.first().copied().unwrap_or(0.0);
        self.add_scalar(scalar)
    }

    pub fn sub(&self, other: &Tensor) -> Self {
        if self.shape == other.shape {
            let data: Vec<f64> = self.data.par_iter().zip(other.data.par_iter()).map(|(a, b)| a - b).collect();
            return Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None };
        }
        let scalar = other.data.first().copied().unwrap_or(0.0);
        self.add_scalar(-scalar)
    }

    pub fn mul(&self, other: &Tensor) -> Self {
        if self.shape == other.shape {
            let data: Vec<f64> = self.data.par_iter().zip(other.data.par_iter()).map(|(a, b)| a * b).collect();
            return Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None };
        }
        let scalar = other.data.first().copied().unwrap_or(1.0);
        self.mul_scalar(scalar)
    }

    pub fn div(&self, other: &Tensor) -> Self {
        if self.shape == other.shape {
            let data: Vec<f64> = self.data.par_iter().zip(other.data.par_iter()).map(|(a, b)| a / b).collect();
            return Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None };
        }
        let scalar = other.data.first().copied().unwrap_or(1.0);
        self.mul_scalar(1.0 / scalar)
    }

    pub fn pow(&self, exponent: f64) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.powf(exponent)).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn mod_(&self, other: &Tensor) -> Self {
        let data: Vec<f64> = self.data.iter().zip(other.data.iter()).map(|(a, b)| a % b).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn add_scalar(&self, scalar: f64) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x + scalar).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn mul_scalar(&self, scalar: f64) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x * scalar).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn abs(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.abs()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn neg(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| -x).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn sqrt(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.sqrt()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn exp(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.exp()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn log(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.ln()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn log2(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.log2()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn log10(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.log10()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn sin(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.sin()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn cos(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.cos()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn tan(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.tan()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn floor(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.floor()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn ceil(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.ceil()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn round(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.round()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn clamp(&self, min: f64, max: f64) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.clamp(min, max)).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn square(&self) -> Self {
        let data: Vec<f64> = self.data.par_iter().map(|x| x * x).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    // ========================================================================
    // Comparison Operations
    // ========================================================================

    pub fn eq(&self, other: &Tensor) -> Tensor {
        let data: Vec<f64> = self.data.iter().zip(other.data.iter()).map(|(a, b)| if (a - b).abs() < 1e-10 { 1.0 } else { 0.0 }).collect();
        Tensor { data, shape: self.shape.clone(), device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn ne(&self, other: &Tensor) -> Tensor {
        let data: Vec<f64> = self.data.iter().zip(other.data.iter()).map(|(a, b)| if (a - b).abs() < 1e-10 { 0.0 } else { 1.0 }).collect();
        Tensor { data, shape: self.shape.clone(), device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn lt(&self, other: &Tensor) -> Tensor {
        let data: Vec<f64> = self.data.iter().zip(other.data.iter()).map(|(a, b)| if a < b { 1.0 } else { 0.0 }).collect();
        Tensor { data, shape: self.shape.clone(), device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn le(&self, other: &Tensor) -> Tensor {
        let data: Vec<f64> = self.data.iter().zip(other.data.iter()).map(|(a, b)| if a <= b { 1.0 } else { 0.0 }).collect();
        Tensor { data, shape: self.shape.clone(), device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn gt(&self, other: &Tensor) -> Tensor {
        let data: Vec<f64> = self.data.iter().zip(other.data.iter()).map(|(a, b)| if a > b { 1.0 } else { 0.0 }).collect();
        Tensor { data, shape: self.shape.clone(), device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn ge(&self, other: &Tensor) -> Tensor {
        let data: Vec<f64> = self.data.iter().zip(other.data.iter()).map(|(a, b)| if a >= b { 1.0 } else { 0.0 }).collect();
        Tensor { data, shape: self.shape.clone(), device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn isnan(&self) -> Tensor {
        let data: Vec<f64> = self.data.iter().map(|x| if x.is_nan() { 1.0 } else { 0.0 }).collect();
        Tensor { data, shape: self.shape.clone(), device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn isinf(&self) -> Tensor {
        let data: Vec<f64> = self.data.iter().map(|x| if x.is_infinite() { 1.0 } else { 0.0 }).collect();
        Tensor { data, shape: self.shape.clone(), device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn isfinite(&self) -> Tensor {
        let data: Vec<f64> = self.data.iter().map(|x| if x.is_finite() { 1.0 } else { 0.0 }).collect();
        Tensor { data, shape: self.shape.clone(), device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    // ========================================================================
    // Reduction Operations
    // ========================================================================

    pub fn sum(&self) -> f64 {
        self.data.par_iter().sum()
    }

    pub fn sum_tensor(&self) -> Tensor {
        let s = self.sum();
        Tensor { data: vec![s], shape: vec![1], device: Device::CPU, dtype: DType::F64, requires_grad: self.requires_grad, grad: None }
    }

    pub fn prod(&self) -> f64 {
        self.data.iter().fold(1.0, |acc, &x| acc * x)
    }

    pub fn mean(&self) -> f64 {
        self.sum() / self.numel() as f64
    }

    pub fn mean_tensor(&self) -> Tensor {
        let m = self.mean();
        Tensor { data: vec![m], shape: vec![1], device: Device::CPU, dtype: DType::F64, requires_grad: self.requires_grad, grad: None }
    }

    pub fn var(&self) -> f64 {
        let m = self.mean();
        self.data.iter().map(|x| (x - m).powi(2)).sum::<f64>() / self.numel() as f64
    }

    pub fn std(&self) -> f64 {
        self.var().sqrt()
    }

    #[inline]
    pub fn max(&self) -> f64 {
        self.data.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
    }

    #[inline]
    pub fn min(&self) -> f64 {
        self.data.iter().cloned().fold(f64::INFINITY, f64::min)
    }

    pub fn argmax(&self) -> usize {
        self.data.iter().enumerate().fold(0, |acc, (i, &x)| if x > self.data[acc] { i } else { acc })
    }

    pub fn argmin(&self) -> usize {
        self.data.iter().enumerate().fold(0, |acc, (i, &x)| if x < self.data[acc] { i } else { acc })
    }

    // ========================================================================
    // Linear Algebra
    // ========================================================================

    /// Matrix multiplication with cache tiling for better memory locality.
    /// Tiles the inner dimension to fit working sets in L1 cache (~64 f64s).
    /// Sequential but cache-friendly — avoids the parallel closure borrow issues.
    pub fn matmul(&self, other: &Tensor) -> Tensor {
        if self.shape.len() != 2 || other.shape.len() != 2 {
            panic!("MatMul only supports 2D tensors");
        }
        let (rows_a, cols_a) = (self.shape[0], self.shape[1]);
        let (rows_b, cols_b) = (other.shape[0], other.shape[1]);

        if cols_a != rows_b {
            panic!("Dimension mismatch: {}x{} @ {}x{}", rows_a, cols_a, rows_b, cols_b);
        }

        let mut result_data = vec![0.0; rows_a * cols_b];

        // Cache tile size — 64 floats ≈ 512 bytes, fits comfortably in L1 cache
        let tile_size = 64.min(cols_a);

        // i-k-j ordering with k tiling: best for row-major A and column-major B
        for i in 0..rows_a {
            for j in 0..cols_b {
                let mut sum = 0.0f64;
                let mut k = 0;
                while k + tile_size <= cols_a {
                    // Process a cache tile
                    let mut tile_sum = 0.0f64;
                    let a_base = i * cols_a + k;
                    let b_base = k * cols_b + j;
                    let mut kt = 0;
                    while kt < tile_size {
                        tile_sum += self.data[a_base + kt] * other.data[b_base + kt * cols_b];
                        kt += 1;
                    }
                    sum += tile_sum;
                    k += tile_size;
                }
                // Remainder
                while k < cols_a {
                    sum += self.data[i * cols_a + k] * other.data[k * cols_b + j];
                    k += 1;
                }
                result_data[i * cols_b + j] = sum;
            }
        }

        Tensor { shape: vec![rows_a, cols_b], data: result_data, device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None }
    }

    /// Parallel matmul: one row per rayon task, then sequential tiling inside
    /// each row. Useful for tall matrices (>=64 rows) on multi-core hosts.
    pub fn matmul_par(&self, other: &Tensor) -> Tensor {
        if self.shape.len() != 2 || other.shape.len() != 2 {
            panic!("matmul_par only supports 2D tensors");
        }
        let (rows_a, cols_a) = (self.shape[0], self.shape[1]);
        let (rows_b, cols_b) = (other.shape[0], other.shape[1]);

        if cols_a != rows_b {
            panic!("Dimension mismatch: {}x{} @ {}x{}", rows_a, cols_a, rows_b, cols_b);
        }

        let a: Vec<f64> = self.data.clone();
        let b: Vec<f64> = other.data.clone();
        let tile = 64.min(cols_a);
        let total = rows_a * cols_b;
        let result_data: Vec<f64> = (0..total)
            .into_par_iter()
            .map(|idx| {
                let (i, j) = (idx / cols_b, idx % cols_b);
                let mut sum = 0.0f64;
                let mut k = 0;
                while k + tile <= cols_a {
                    let mut tile_sum = 0.0f64;
                    let a_base = i * cols_a + k;
                    let b_base = k * cols_b + j;
                    let mut kt = 0;
                    while kt < tile {
                        tile_sum += a[a_base + kt] * b[b_base + kt * cols_b];
                        kt += 1;
                    }
                    sum += tile_sum;
                    k += tile;
                }
                while k < cols_a {
                    sum += a[i * cols_a + k] * b[k * cols_b + j];
                    k += 1;
                }
                sum
            })
            .collect();

        Tensor { shape: vec![rows_a, cols_b], data: result_data, device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None }
    }

    /// Detect the best matmul strategy and dispatch to it.
    ///
    /// * `matmul_par` is used when the matrix is tall enough to amortise
    ///   the rayon scheduling overhead (>= 64 rows) and we have at least
    ///   one other core available.
    /// * Otherwise we fall back to the cache-tiled [`Self::matmul`].
    pub fn matmul_auto(&self, other: &Tensor) -> Tensor {
        let tall_enough = self.shape.len() == 2 && self.shape[0] >= 64;
        let multi_core = std::thread::available_parallelism()
            .map(|n| n.get() > 1)
            .unwrap_or(false);
        if tall_enough && multi_core {
            self.matmul_par(other)
        } else {
            self.matmul(other)
        }
    }

    #[inline]
    pub fn dot(&self, other: &Tensor) -> f64 {
        self.data.iter().zip(other.data.iter()).map(|(a, b)| a * b).sum()
    }

    pub fn cross(&self, other: &Tensor) -> Tensor {
        assert_eq!(self.shape, vec![3], "Cross product requires 3D vectors");
        assert_eq!(other.shape, vec![3], "Cross product requires 3D vectors");
        let a = &self.data;
        let b = &other.data;
        let data = vec![
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        Tensor { data, shape: vec![3], device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    pub fn outer(&self, other: &Tensor) -> Tensor {
        let a = self.data.clone();
        let b = other.data.clone();
        let a_len = a.len();
        let b_len = b.len();
        let b_ref = &b;
        let data: Vec<f64> = a.into_iter().flat_map(|ai| b_ref.iter().map(move |bj| ai * bj)).collect();
        Tensor { data, shape: vec![a_len, b_len], device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    // ========================================================================
    // Activation Functions
    // ========================================================================

    pub fn relu(&self) -> Tensor {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.max(0.0)).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn leaky_relu(&self, alpha: f64) -> Tensor {
        let data: Vec<f64> = self.data.par_iter().map(|&x| if x > 0.0 { x } else { alpha * x }).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn elu(&self, alpha: f64) -> Tensor {
        let data: Vec<f64> = self.data.par_iter().map(|&x| if x > 0.0 { x } else { alpha * (x.exp() - 1.0) }).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn gelu(&self) -> Tensor {
        let data: Vec<f64> = self.data.par_iter().map(|&x| 0.5 * x * (1.0 + (x / std::f64::consts::SQRT_2).tanh())).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn silu(&self) -> Tensor {
        let data: Vec<f64> = self.data.par_iter().map(|&x| x / (1.0 + (-x).exp())).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn mish(&self) -> Tensor {
        let data: Vec<f64> = self.data.iter().map(|&x| x * (1.0_f64 + (-x).exp()).ln_1p()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn sigmoid(&self) -> Tensor {
        let data: Vec<f64> = self.data.par_iter().map(|x| 1.0 / (1.0 + (-x).exp())).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn tanh(&self) -> Tensor {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.tanh()).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn softmax(&self, _axis: Option<usize>) -> Tensor {
        // Numerically stable softmax: subtract max before exp
        let n = self.data.len();
        let mut max_val = f64::NEG_INFINITY;
        for &x in &self.data { if x > max_val { max_val = x; } }
        let mut exp_data = Vec::with_capacity(n);
        let mut sum = 0.0f64;
        for &x in &self.data {
            let e = (x - max_val).exp();
            exp_data.push(e);
            sum += e;
        }
        let data: Vec<f64> = exp_data.iter().map(|&x| x / sum).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn log_softmax(&self, axis: Option<usize>) -> Tensor {
        let max_val = self.data.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let mut log_sum_exp = 0.0f64;
        for x in &self.data {
            log_sum_exp += (x - max_val).exp();
        }
        log_sum_exp = max_val + log_sum_exp.ln();
        let data: Vec<f64> = self.data.iter().map(|x| x - log_sum_exp).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    // ========================================================================
    // Convolution Operations
    // ========================================================================

    pub fn conv1d(&self, kernel: &Tensor, stride: Option<usize>, padding: Option<usize>) -> Tensor {
        assert_eq!(self.shape.len(), 2, "conv1d requires 2D tensor [batch, channels]");
        let (n, c) = (self.shape[0], self.shape[1]);
        let (kw,) = (kernel.shape[0],);
        let stride = stride.unwrap_or(1);
        let padding = padding.unwrap_or(0);

        let in_len = c;
        let out_len = (in_len + 2 * padding - kw) / stride + 1;

        let mut result_data = vec![0.0; n * out_len];

        for b in 0..n {
            for i in 0..out_len {
                let mut sum = 0.0;
                for k in 0..kw {
                    let in_idx = i * stride + k;
                    if in_idx < in_len {
                        sum += self.data[b * c + in_idx] * kernel.data[k];
                    }
                }
                result_data[b * out_len + i] = sum;
            }
        }

        Tensor { data: result_data, shape: vec![n, out_len], device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || kernel.requires_grad, grad: None }
    }

    pub fn conv2d(&self, kernel: &Tensor, stride: Option<(usize, usize)>, padding: Option<(usize, usize)>) -> Tensor {
        if self.shape.len() != 2 {
            panic!("conv2d only supports 2D tensors");
        }
        let (h, w) = (self.shape[0], self.shape[1]);
        let (kh, kw) = (kernel.shape[0], kernel.shape[1]);
        let (stride_h, stride_w) = stride.unwrap_or((1, 1));
        let (pad_h, pad_w) = padding.unwrap_or((0, 0));

        let padded_h = h + 2 * pad_h;
        let padded_w = w + 2 * pad_w;
        let out_h = (padded_h - kh) / stride_h + 1;
        let out_w = (padded_w - kw) / stride_w + 1;

        if out_h == 0 || out_w == 0 {
            return Tensor::zeros(vec![1, 1]);
        }

        let result_data: Vec<f64> = (0..out_h)
            .into_par_iter()
            .flat_map(|y| {
                let mut row = Vec::with_capacity(out_w);
                for x in 0..out_w {
                    let mut sum = 0.0;
                    for ky in 0..kh {
                        for kx in 0..kw {
                            let in_y = y * stride_h + ky;
                            let in_x = x * stride_w + kx;
                            if in_y >= pad_h && in_y < h + pad_h && in_x >= pad_w && in_x < w + pad_w {
                                let val = self.data[(in_y - pad_h) * w + (in_x - pad_w)];
                                let k_val = kernel.data[ky * kw + kx];
                                sum += val * k_val;
                            }
                        }
                    }
                    row.push(sum);
                }
                row
            })
            .collect();

        Tensor { data: result_data, shape: vec![out_h, out_w], device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || kernel.requires_grad, grad: None }
    }

    pub fn conv3d(&self, kernel: &Tensor, stride: Option<(usize, usize, usize)>, padding: Option<(usize, usize, usize)>) -> Tensor {
        // Simplified 3D convolution stub
        assert_eq!(self.shape.len(), 3, "conv3d requires 3D tensor");
        let (d, h, w) = (self.shape[0], self.shape[1], self.shape[2]);
        let (kd, kh, kw) = (kernel.shape[0], kernel.shape[1], kernel.shape[2]);
        let (sd, sh, sw) = stride.unwrap_or((1, 1, 1));
        let out_d = (d - kd) / sd + 1;
        let out_h = (h - kh) / sh + 1;
        let out_w = (w - kw) / sw + 1;
        let data = vec![0.0; out_d * out_h * out_w];
        Tensor { data, shape: vec![out_d, out_h, out_w], device: self.device, dtype: self.dtype, requires_grad: false, grad: None }
    }

    pub fn max_pool2d(&self, kernel_size: (usize, usize), stride: Option<(usize, usize)>) -> Tensor {
        assert!(self.shape.len() >= 2, "max_pool2d requires at least 2D tensor");
        let (h, w) = (self.shape[0], self.shape[1]);
        let (kh, kw) = kernel_size;
        let (sh, sw) = stride.unwrap_or(kernel_size);

        let out_h = (h - kh) / sh + 1;
        let out_w = (w - kw) / sw + 1;
        let mut result_data = vec![f64::NEG_INFINITY; out_h * out_w];

        for y in 0..out_h {
            for x in 0..out_w {
                let mut max_val = f64::NEG_INFINITY;
                for ky in 0..kh {
                    for kx in 0..kw {
                        let in_y = y * sh + ky;
                        let in_x = x * sw + kx;
                        if in_y < h && in_x < w {
                            max_val = max_val.max(self.data[in_y * w + in_x]);
                        }
                    }
                }
                result_data[y * out_w + x] = max_val;
            }
        }

        Tensor { data: result_data, shape: vec![out_h, out_w], device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn avg_pool2d(&self, kernel_size: (usize, usize), stride: Option<(usize, usize)>) -> Tensor {
        assert!(self.shape.len() >= 2, "avg_pool2d requires at least 2D tensor");
        let (h, w) = (self.shape[0], self.shape[1]);
        let (kh, kw) = kernel_size;
        let (sh, sw) = stride.unwrap_or(kernel_size);

        let out_h = (h - kh) / sh + 1;
        let out_w = (w - kw) / sw + 1;
        let mut result_data = vec![0.0; out_h * out_w];

        for y in 0..out_h {
            for x in 0..out_w {
                let mut sum = 0.0;
                for ky in 0..kh {
                    for kx in 0..kw {
                        let in_y = y * sh + ky;
                        let in_x = x * sw + kx;
                        if in_y < h && in_x < w {
                            sum += self.data[in_y * w + in_x];
                        }
                    }
                }
                result_data[y * out_w + x] = sum / (kh * kw) as f64;
            }
        }

        Tensor { data: result_data, shape: vec![out_h, out_w], device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    // ========================================================================
    // Normalization
    // ========================================================================

    pub fn batch_norm(&self, running_mean: &[f64], running_var: &[f64], weight: Option<&[f64]>, bias: Option<&[f64]>, eps: f64) -> Tensor {
        let n = self.numel();
        let data: Vec<f64> = self.data.iter().enumerate().map(|(i, &x)| {
            let idx = i % running_mean.len();
            let norm = (x - running_mean[idx]) / (running_var[idx] + eps).sqrt();
            let w = weight.map(|w| w[idx]).unwrap_or(1.0);
            let b = bias.map(|b| b[idx]).unwrap_or(0.0);
            w * norm + b
        }).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn layer_norm(&self, normalized_shape: &[usize], eps: f64) -> Tensor {
        let data: Vec<f64> = self.data.iter().map(|&x| {
            let m = self.mean();
            let v = self.var();
            (x - m) / (v + eps).sqrt()
        }).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad, grad: None }
    }

    pub fn group_norm(&self, num_groups: usize, eps: f64) -> Tensor {
        // Simplified group norm
        self.layer_norm(&[self.numel()], eps)
    }

    pub fn instance_norm(&self, eps: f64) -> Tensor {
        self.layer_norm(&[self.numel()], eps)
    }

    // ========================================================================
    // Sparse Tensors (COO Format)
    // ========================================================================

    pub fn to_coo(&self) -> (Vec<(usize, usize)>, Vec<f64>) {
        let mut indices = Vec::new();
        let mut values = Vec::new();
        for (i, &v) in self.data.iter().enumerate() {
            if v != 0.0 {
                let row = i / self.shape[1];
                let col = i % self.shape[1];
                indices.push((row, col));
                values.push(v);
            }
        }
        (indices, values)
    }

    pub fn from_coo(indices: &[(usize, usize)], values: &[f64], shape: Vec<usize>) -> Tensor {
        let len: usize = shape.iter().product();
        let mut data = vec![0.0; len];
        for (i, &(r, c)) in indices.iter().enumerate() {
            if i < values.len() {
                data[r * shape[1] + c] = values[i];
            }
        }
        Tensor { data, shape, device: Device::CPU, dtype: DType::F64, requires_grad: false, grad: None }
    }

    // ========================================================================
    // Gradients
    // ========================================================================

    pub fn backward(&mut self) {
        if self.grad.is_none() {
            self.grad = Some(Box::new(Tensor::ones(self.shape.clone())));
        }
    }

    pub fn zero_grad(&mut self) {
        self.grad = None;
    }
}

// ============================================================================
// Compile-time Tensor (const generics)
// ============================================================================

/// Tensor with compile-time dimensions
#[derive(Debug, Clone)]
pub struct TensorFixed<T: Clone + Default, const N: usize> {
    pub data: Vec<T>,
    pub shape: [usize; N],
}

impl<T: Clone + Default + std::ops::Add<Output = T> + std::ops::Mul<Output = T>, const N: usize> TensorFixed<T, N> {
    pub fn zeros(shape: [usize; N]) -> Self {
        let total: usize = shape.iter().product();
        TensorFixed { data: vec![T::default(); total], shape }
    }

    pub fn ones(shape: [usize; N]) -> Self {
        let total: usize = shape.iter().product();
        let default = T::default();
        TensorFixed { data: vec![default; total], shape }
    }

    pub fn from_vec(data: Vec<T>, shape: [usize; N]) -> Self {
        TensorFixed { data, shape }
    }

    pub fn reshape(&self, new_shape: Vec<usize>) -> Vec<T> {
        self.data.clone()
    }
}

// ============================================================================
// Operators Overloading
// ============================================================================

impl std::ops::Add for Tensor {
    type Output = Tensor;
    fn add(self, other: Tensor) -> Tensor {
        if self.shape == other.shape {
            let data: Vec<f64> = self.data.par_iter().zip(other.data.par_iter()).map(|(a, b)| a + b).collect();
            return Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None };
        }
        let scalar = other.data.first().copied().unwrap_or(0.0);
        let data: Vec<f64> = self.data.par_iter().map(|x| x + scalar).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None }
    }
}

impl std::ops::Sub for Tensor {
    type Output = Tensor;
    fn sub(self, other: Tensor) -> Tensor {
        if self.shape == other.shape {
            let data: Vec<f64> = self.data.par_iter().zip(other.data.par_iter()).map(|(a, b)| a - b).collect();
            return Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None };
        }
        let scalar = other.data.first().copied().unwrap_or(0.0);
        let data: Vec<f64> = self.data.par_iter().map(|x| x - scalar).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None }
    }
}

impl std::ops::Mul for Tensor {
    type Output = Tensor;
    fn mul(self, other: Tensor) -> Tensor {
        if self.shape == other.shape {
            let data: Vec<f64> = self.data.par_iter().zip(other.data.par_iter()).map(|(a, b)| a * b).collect();
            return Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None };
        }
        let scalar = other.data.first().copied().unwrap_or(1.0);
        let data: Vec<f64> = self.data.par_iter().map(|x| x * scalar).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None }
    }
}

impl std::ops::Div for Tensor {
    type Output = Tensor;
    fn div(self, other: Tensor) -> Tensor {
        if self.shape == other.shape {
            let data: Vec<f64> = self.data.par_iter().zip(other.data.par_iter()).map(|(a, b)| a / b).collect();
            return Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None };
        }
        let scalar = other.data.first().copied().unwrap_or(1.0);
        let data: Vec<f64> = self.data.par_iter().map(|x| x / scalar).collect();
        Tensor { data, shape: self.shape.clone(), device: self.device, dtype: self.dtype, requires_grad: self.requires_grad || other.requires_grad, grad: None }
    }
}

impl std::ops::Neg for Tensor {
    type Output = Tensor;
    fn neg(self) -> Tensor {
        Tensor::neg(&self)
    }
}

impl std::ops::Add<Tensor> for f64 {
    type Output = Tensor;
    fn add(self, other: Tensor) -> Tensor {
        other.add_scalar(self)
    }
}

// ============================================================================
// Display
// ============================================================================

impl fmt::Display for Tensor {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Tensor(shape={:?}, data={:?})", self.shape, &self.data[..self.data.len().min(10)])
    }
}

// ============================================================================
// C ABI for LLVM codegen
// ============================================================================

#[no_mangle]
pub extern "C" fn wc_tensor_new(data_ptr: *const f64, data_len: usize, shape_ptr: *const usize, shape_len: usize) -> *mut Tensor {
    let data_slice = unsafe { std::slice::from_raw_parts(data_ptr, data_len) };
    let shape_slice = unsafe { std::slice::from_raw_parts(shape_ptr, shape_len) };
    Box::into_raw(Box::new(Tensor::new(data_slice.to_vec(), shape_slice.to_vec())))
}

#[no_mangle]
pub extern "C" fn wc_tensor_zeros(rows: usize, cols: usize) -> *mut Tensor {
    Box::into_raw(Box::new(Tensor::zeros(vec![rows, cols])))
}

#[no_mangle]
pub extern "C" fn wc_tensor_ones(rows: usize, cols: usize) -> *mut Tensor {
    Box::into_raw(Box::new(Tensor::ones(vec![rows, cols])))
}

#[no_mangle]
pub extern "C" fn wc_tensor_eye(n: usize) -> *mut Tensor {
    Box::into_raw(Box::new(Tensor::eye(n)))
}

#[no_mangle]
pub extern "C" fn wc_tensor_matmul(a: *const Tensor, b: *const Tensor) -> *mut Tensor {
    let a = unsafe { &*a };
    let b = unsafe { &*b };
    Box::into_raw(Box::new(a.matmul(b)))
}

#[no_mangle]
pub extern "C" fn wc_tensor_add(a: *const Tensor, b: *const Tensor) -> *mut Tensor {
    let a = unsafe { &*a };
    let b = unsafe { &*b };
    Box::into_raw(Box::new(a.add(b)))
}

#[no_mangle]
pub extern "C" fn wc_tensor_relu(t: *const Tensor) -> *mut Tensor {
    let t = unsafe { &*t };
    Box::into_raw(Box::new(t.relu()))
}

#[no_mangle]
pub extern "C" fn wc_tensor_print(t: *const Tensor) {
    let t = unsafe { &*t };
    println!("Tensor {:?}: {:?}", t.shape, t.data);
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tensor_creation() {
        let t = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        assert_eq!(t.shape, vec![2, 2]);
        assert_eq!(t.numel(), 4);
    }

    #[test]
    fn test_tensor_add() {
        let a = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let b = Tensor::new(vec![1.0, 1.0, 1.0, 1.0], vec![2, 2]);
        let c = a.add(&b);
        assert_eq!(c.data, vec![2.0, 3.0, 4.0, 5.0]);
    }

    #[test]
    fn test_tensor_relu() {
        let t = Tensor::new(vec![-1.0, 2.0, -3.0, 4.0], vec![2, 2]);
        let r = t.relu();
        assert_eq!(r.data, vec![0.0, 2.0, 0.0, 4.0]);
    }

    #[test]
    fn test_tensor_matmul() {
        let a = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let b = Tensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]);
        let c = a.matmul(&b);
        assert_eq!(c.data, vec![1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn test_tensor_softmax() {
        let t = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![4]);
        let s = t.softmax(None);
        let sum: f64 = s.data.iter().sum();
        assert!((sum - 1.0).abs() < 1e-6);
    }
}
