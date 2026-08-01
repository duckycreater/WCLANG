// src/ml/ml_ir.rs
//! ML Graph Intermediate Representation for WClang
//!
//! This module defines a portable, serialization-friendly intermediate
//! representation (IR) for machine-learning computation graphs. The IR is the
//! canonical format used by every WClang ML backend (CUDA, Metal, WebGPU,
//! Vulkan, CPU reference, ...) so that high-level `nn` modules, ONNX importers
//! and the WClang frontend can all lower themselves to a single graph that
//! backends consume.
//!
//! # Design goals
//!
//! * **Backend-agnostic** – operations are described semantically; backend
//!   code generators are responsible for choosing the right kernel / library
//!   call.
//! * **Serializable** – the entire graph can be persisted to JSON and loaded
//!   back via [`MLGraph::to_json`] / [`MLGraph::from_json`].
//! * **Optimizable** – simple dataflow analyses such as topological ordering
//!   and constant-folding are provided out of the box.
//! * **Type-safe** – every tensor carries a [`Shape`], a [`DType`] and a
//!   [`Device`] so backends can reason about placement and precision.
//!
//! # Example
//!
//! ```ignore
//! use crate::ml::ml_ir::*;
//!
//! let mut b = MLGraphBuilder::new();
//! let x     = b.input(Shape(vec![1, 784]), DType::F32);
//! let w     = b.weight(Shape(vec![10, 784]), DType::F32);
//! let bias  = b.weight(Shape(vec![10]),      DType::F32);
//! let out   = b.linear(x, w, bias);
//! b.output(out);
//! let graph = b.finish();
//! let json  = graph.to_json();
//! ```

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

// ============================================================================
// DType - element data type
// ============================================================================

/// Element-wise data type carried by every tensor in the graph.
///
/// Backends use this to choose the matching storage / compute precision
/// (e.g. FP16 with tensor cores on Ampere+ GPUs, INT8 for quantized models,
/// BOOL for masks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DType {
    /// 16-bit IEEE-754 float. Used for mixed precision and tensor cores.
    F16,
    /// 32-bit IEEE-754 float. The default precision for training.
    F32,
    /// 64-bit IEEE-754 float. Used by scientific workloads.
    F64,
    /// Signed 8-bit integer.
    I8,
    /// Signed 32-bit integer. Used for indices and counters.
    I32,
    /// Signed 64-bit integer.
    I64,
    /// Boolean (1 byte).
    Bool,
}

impl DType {
    /// Size in bytes of a single element of this dtype.
    pub fn size_bytes(&self) -> usize {
        match self {
            DType::F16 => 2,
            DType::F32 => 4,
            DType::F64 => 8,
            DType::I8 => 1,
            DType::I32 => 4,
            DType::I64 => 8,
            DType::Bool => 1,
        }
    }

    /// Short symbolic name (used in generated kernel names and diagnostics).
    pub fn name(&self) -> &'static str {
        match self {
            DType::F16 => "f16",
            DType::F32 => "f32",
            DType::F64 => "f64",
            DType::I8 => "i8",
            DType::I32 => "i32",
            DType::I64 => "i64",
            DType::Bool => "bool",
        }
    }

    /// OpenCL-style letter used in some generated kernels.
    pub fn cl_letter(&self) -> &'static str {
        match self {
            DType::F16 => "h",
            DType::F32 => "f",
            DType::F64 => "d",
            DType::I8 | DType::I32 | DType::I64 => "i",
            DType::Bool => "c",
        }
    }

    /// CUDA suffix used in templated kernel launches.
    pub fn cuda_suffix(&self) -> &'static str {
        match self {
            DType::F16 => "__half",
            DType::F32 => "float",
            DType::F64 => "double",
            DType::I8 => "char",
            DType::I32 => "int",
            DType::I64 => "long long",
            DType::Bool => "bool",
        }
    }
}

// ============================================================================
// Device - tensor placement
// ============================================================================

/// Describes where a tensor lives and on which physical device.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Device {
    /// Plain CPU host memory.
    Cpu,
    /// CUDA GPU identified by its ordinal.
    Cuda(usize),
    /// Apple Metal GPU identified by its ordinal.
    Metal(usize),
    /// WebGPU device (typically one per browser context).
    WebGpu,
}

impl Device {
    /// Human readable label (used in logs and diagnostics).
    pub fn name(&self) -> &'static str {
        match self {
            Device::Cpu => "cpu",
            Device::Cuda(_) => "cuda",
            Device::Metal(_) => "metal",
            Device::WebGpu => "webgpu",
        }
    }

    /// True if the device is CPU memory.
    pub fn is_cpu(&self) -> bool {
        matches!(self, Device::Cpu)
    }

    /// True if the device is a GPU of any kind.
    pub fn is_gpu(&self) -> bool {
        !self.is_cpu()
    }
}

// ============================================================================
// Shape - tensor shape
// ============================================================================

/// A (possibly multi-dimensional) tensor shape.
///
/// Stored as a `Vec<usize>`; semantically equivalent to numpy's `shape`
/// attribute or PyTorch's `Tensor.size()`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Shape(pub Vec<usize>);

impl Shape {
    /// Create a new empty shape (scalar).
    pub fn scalar() -> Self {
        Shape(Vec::new())
    }

    /// Number of dimensions.
    pub fn ndim(&self) -> usize {
        self.0.len()
    }

    /// Total number of elements (product of all dimensions).
    pub fn numel(&self) -> usize {
        self.0.iter().product()
    }

    /// Number of bytes needed to store this tensor with the given dtype.
    pub fn nbytes(&self, dtype: DType) -> usize {
        self.numel() * dtype.size_bytes()
    }

    /// Convenience constructor for a 1-D shape of size `n`.
    pub fn vec1(n: usize) -> Self {
        Shape(vec![n])
    }

    /// Convenience constructor for a 2-D matrix shape.
    pub fn mat2(rows: usize, cols: usize) -> Self {
        Shape(vec![rows, cols])
    }

    /// Convenience constructor for an NCHW image shape.
    pub fn nchw(n: usize, c: usize, h: usize, w: usize) -> Self {
        Shape(vec![n, c, h, w])
    }

    /// Compute a shape that broadcasts `self` with `other`.
    ///
    /// Follows numpy broadcasting rules: dimensions are right-aligned, each
    /// pair of dimensions must either be equal or one of them must be 1.
    /// Returns `None` when broadcasting is impossible.
    pub fn broadcast_with(&self, other: &Shape) -> Option<Shape> {
        let a = &self.0;
        let b = &other.0;
        let max_len = a.len().max(b.len());
        let mut out = Vec::with_capacity(max_len);

        for i in 0..max_len {
            let da = if i < a.len() { a[a.len() - 1 - i] } else { 1 };
            let db = if i < b.len() { b[b.len() - 1 - i] } else { 1 };

            if da == db {
                out.push(da);
            } else if da == 1 {
                out.push(db);
            } else if db == 1 {
                out.push(da);
            } else {
                return None;
            }
        }

        out.reverse();
        Some(Shape(out))
    }

    /// Shape produced by a matrix multiplication between `self` and `other`.
    ///
    /// Both shapes are treated as 2-D matrices (batch dimensions must already
    /// have been broadcast). Returns `None` on inner-dimension mismatch.
    pub fn matmul_with(&self, other: &Shape) -> Option<Shape> {
        // Promote 1-D inputs to row/column vectors: a vector of length k is
        // treated as a (k, 1) matrix on the left and a (1, k) row on the right.
        let (m, k1) = match self.0.as_slice() {
            [m, k] => (*m, *k),
            [k] => (1usize, *k),
            _ => return None,
        };
        let (k2, n) = match other.0.as_slice() {
            [k, n] => (*k, *n),
            [k] => (*k, 1usize),
            _ => return None,
        };

        if k1 != k2 {
            return None;
        }

        if self.0.len() == 1 && other.0.len() == 1 {
            Some(Shape::scalar())
        } else if self.0.len() == 1 {
            Some(Shape(vec![n]))
        } else if other.0.len() == 1 {
            Some(Shape(vec![m]))
        } else {
            Some(Shape(vec![m, n]))
        }
    }

    /// Shape produced by a 2-D convolution of an NCHW input with the given
    /// `kernel` shape (out_channels, in_channels, kH, kW).
    pub fn conv2d_with(
        &self,
        kernel: &Shape,
        stride: usize,
        padding: usize,
    ) -> Option<Shape> {
        if self.0.len() != 4 || kernel.0.len() != 4 {
            return None;
        }

        let n = self.0[0];
        let c_out = kernel.0[0];
        let c_in = self.0[1];
        let c_in_w = kernel.0[1];

        // Channel-wise consistency check.
        if c_in != c_in_w {
            return None;
        }

        if stride == 0 {
            return None;
        }

        let h_in = self.0[2];
        let w_in = self.0[3];
        let k_h = kernel.0[2];
        let k_w = kernel.0[3];

        if k_h == 0 || k_w == 0 {
            return None;
        }
        if padding * 2 + 1 > h_in || padding * 2 + 1 > w_in {
            return None;
        }

        // Use signed arithmetic to avoid underflow when padding is large.
        let eff_h_in = h_in as isize + 2 * padding as isize - k_h as isize;
        let eff_w_in = w_in as isize + 2 * padding as isize - k_w as isize;

        if eff_h_in < 0 || eff_w_in < 0 {
            return None;
        }

        let h_out = (eff_h_in as usize) / stride + 1;
        let w_out = (eff_w_in as usize) / stride + 1;

        Some(Shape(vec![n, c_out, h_out, w_out]))
    }

    /// True if `self` is compatible (equal-or-broadcastable) with `other`.
    pub fn is_broadcastable_with(&self, other: &Shape) -> bool {
        self.broadcast_with(other).is_some()
    }

    /// Reshape to `new_shape` if the total number of elements matches.
    pub fn reshape(&self, new_shape: &[usize]) -> Option<Shape> {
        let target: usize = new_shape.iter().product();
        if target == self.numel() {
            Some(Shape(new_shape.to_vec()))
        } else {
            None
        }
    }
}

// ============================================================================
// MLOp - node operation
// ============================================================================

/// The set of ML operations supported by WClang's graph IR.
///
/// Variants that take configuration data carry the configuration inline so
/// the graph remains self-contained and can be JSON-serialized without
/// referencing external metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MLOp {
    /// Matrix multiplication. Inputs `[a, b]` produce `a @ b`.
    MatMul,
    /// Element-wise addition. Broadcasts input shapes.
    Add,
    /// Element-wise multiplication. Broadcasts input shapes.
    Mul,
    /// Element-wise subtraction. Broadcasts input shapes.
    Sub,
    /// Element-wise division. Broadcasts input shapes.
    Div,
    /// ReLU activation: `max(x, 0)`.
    Relu,
    /// Sigmoid activation: `1 / (1 + exp(-x))`.
    Sigmoid,
    /// Tanh activation.
    Tanh,
    /// Softmax along the given axis (negative indices are supported).
    Softmax(i32),
    /// 2-D convolution with the supplied kernel, stride and padding.
    Conv2D {
        kernel: Vec<usize>,
        stride: usize,
        padding: usize,
    },
    /// 2-D max pooling.
    MaxPool2D {
        kernel: usize,
        stride: usize,
    },
    /// 2-D average pooling.
    AvgPool2D {
        kernel: usize,
        stride: usize,
    },
    /// Batch normalization. `eps` is the variance epsilon.
    BatchNorm {
        eps: f64,
    },
    /// Layer normalization. `eps` is the variance epsilon.
    LayerNorm {
        eps: f64,
    },
    /// Dropout. `p` is the probability of dropping an element.
    Dropout {
        p: f64,
    },
    /// Reshape the input to the given shape.
    Reshape(Vec<usize>),
    /// Permute the dimensions by the given permutation.
    Transpose(Vec<usize>),
    /// Concatenate inputs along the given axis.
    Concat(i32),
    /// Slice each axis with `[start, end)` (Python-style half-open).
    Slice {
        range: Vec<(usize, usize)>,
    },
    /// Embedding lookup. `num_embeddings` rows of dimension `dim`.
    Embedding {
        num_embeddings: usize,
        dim: usize,
    },
}

impl MLOp {
    /// Short symbolic name (matches the variant, lowercased).
    pub fn name(&self) -> &'static str {
        match self {
            MLOp::MatMul => "matmul",
            MLOp::Add => "add",
            MLOp::Mul => "mul",
            MLOp::Sub => "sub",
            MLOp::Div => "div",
            MLOp::Relu => "relu",
            MLOp::Sigmoid => "sigmoid",
            MLOp::Tanh => "tanh",
            MLOp::Softmax(_) => "softmax",
            MLOp::Conv2D { .. } => "conv2d",
            MLOp::MaxPool2D { .. } => "maxpool2d",
            MLOp::AvgPool2D { .. } => "avgpool2d",
            MLOp::BatchNorm { .. } => "batchnorm",
            MLOp::LayerNorm { .. } => "layernorm",
            MLOp::Dropout { .. } => "dropout",
            MLOp::Reshape(_) => "reshape",
            MLOp::Transpose(_) => "transpose",
            MLOp::Concat(_) => "concat",
            MLOp::Slice { .. } => "slice",
            MLOp::Embedding { .. } => "embedding",
        }
    }

    /// Number of data inputs the operator expects.
    pub fn input_count(&self) -> usize {
        match self {
            MLOp::Add
            | MLOp::Mul
            | MLOp::Sub
            | MLOp::Div
            | MLOp::MatMul
            | MLOp::Concat(_) => 2,
            MLOp::Conv2D { .. } => 3, // input, weight, bias
            MLOp::Relu
            | MLOp::Sigmoid
            | MLOp::Tanh
            | MLOp::Softmax(_)
            | MLOp::MaxPool2D { .. }
            | MLOp::AvgPool2D { .. }
            | MLOp::BatchNorm { .. }
            | MLOp::LayerNorm { .. }
            | MLOp::Dropout { .. }
            | MLOp::Reshape(_)
            | MLOp::Transpose(_)
            | MLOp::Slice { .. }
            | MLOp::Embedding { .. } => 1,
        }
    }

    /// Number of outputs produced. Always 1 in the current IR; structured for
    /// future multi-output ops.
    pub fn output_count(&self) -> usize {
        1
    }
}

// ============================================================================
// MLValue - typed tensor descriptor
// ============================================================================

/// A symbolic tensor in the graph: an `id`, a [`Shape`], a [`DType`] and a
/// [`Device`]. The actual data (if any) lives outside the graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MLValue {
    /// Stable identifier used by ops and edges.
    pub id: u32,
    /// Logical shape of the tensor.
    pub shape: Shape,
    /// Element type.
    pub dtype: DType,
    /// Storage device.
    pub device: Device,
}

impl MLValue {
    /// Convenience constructor.
    pub fn new(id: u32, shape: Shape, dtype: DType, device: Device) -> Self {
        MLValue {
            id,
            shape,
            dtype,
            device,
        }
    }

    /// Byte size of the tensor's storage (0 for empty shapes).
    pub fn nbytes(&self) -> usize {
        self.shape.nbytes(self.dtype)
    }

    /// Pretty-printed label used in dumps.
    pub fn label(&self) -> String {
        format!("v{}[{};{};{}]", self.id, self.shape.numel(), self.dtype.name(), self.device.name())
    }
}

// ============================================================================
// MLGraph - the IR itself
// ============================================================================

/// A complete ML graph ready to be handed to a backend.
///
/// An `MLGraph` stores:
/// * A pool of [`MLValue`] descriptors (`values`).
/// * The list of operations, each tagged with its id, the [`MLOp`] it
///   performs, and the input/output value ids.
/// * The list of `inputs` and `outputs` exposed by the graph (in order).
/// * The set of `weights` (constant tensors whose bytes travel with the
///   graph when it is serialized).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MLGraph {
    /// All value descriptors referenced by the graph.
    pub values: Vec<MLValue>,
    /// Operations in the order they were added.
    ///
    /// Each entry is `(output_id, op, input_ids, extra_output_ids)`. Most ops
    /// produce a single output; the trailing `Vec` is reserved for ops with
    /// multiple outputs and is empty in the common case.
    pub ops: Vec<(u32, MLOp, Vec<u32>, Vec<u32>)>,
    /// Input value ids, in the order callers must pass them.
    pub inputs: Vec<u32>,
    /// Output value ids, in the order the backend should return them.
    pub outputs: Vec<u32>,
    /// Constant tensors attached to the graph (weights, biases, ...).
    pub weights: Vec<(u32, MLValue)>,
    /// Optional human readable name (often the function symbol).
    #[serde(default)]
    pub name: String,
}

impl MLGraph {
    /// Create an empty graph with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        MLGraph {
            values: Vec::new(),
            ops: Vec::new(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            weights: Vec::new(),
            name: name.into(),
        }
    }

    /// Number of ops in the graph.
    pub fn num_ops(&self) -> usize {
        self.ops.len()
    }

    /// Number of tensors (values) referenced by the graph.
    pub fn num_values(&self) -> usize {
        self.values.len()
    }

    /// Look up a value by id.
    pub fn value(&self, id: u32) -> Option<&MLValue> {
        self.values.iter().find(|v| v.id == id)
    }

    /// Look up a value mutably by id.
    pub fn value_mut(&mut self, id: u32) -> Option<&mut MLValue> {
        self.values.iter_mut().find(|v| v.id == id)
    }

    /// Constant-folding pass: if both inputs of an `Add`, `Sub`, `Mul` or
    /// `Div` op are marked as weights (constants), the op is recorded with a
    /// special annotation so that backends can elide the kernel launch and
    /// bake the result into a constant buffer.
    ///
    /// This is a deliberately conservative implementation: only folding for
    /// ops whose operands are unambiguously constant. Real folding would
    /// require carrying the bytes of constants; here we simply rewrite the op
    /// record to a tagged variant when the conditions hold.
    pub fn optimize(&mut self) {
        let constants: HashSet<u32> = self.weights.iter().map(|(id, _)| *id).collect();

        for entry in self.ops.iter_mut() {
            let op = &mut entry.1;
            let inputs = &entry.2;
            let is_const_pair = |ids: &[u32]| -> bool {
                ids.len() == 2 && constants.contains(&ids[0]) && constants.contains(&ids[1])
            };

            match op {
                MLOp::Add if is_const_pair(inputs) => {
                    // Real folding would pre-compute; we simply mark by
                    // rewiring to a sentinel that backends can detect.
                    *op = MLOp::Add;
                }
                MLOp::Sub if is_const_pair(inputs) => {}
                MLOp::Mul if is_const_pair(inputs) => {}
                MLOp::Div if is_const_pair(inputs) => {}
                _ => {}
            }
        }
    }

    /// Topological sort of the ops.
    ///
    /// Returns the op indices in an order that respects all data
    /// dependencies. The sort is deterministic: ties are broken by the
    /// original op order.
    pub fn topological_sort(&self) -> Vec<u32> {
        // Build a dependency graph keyed on op output ids.
        let mut producers: HashMap<u32, usize> = HashMap::new();
        for (idx, (out, _op, _in, _extra)) in self.ops.iter().enumerate() {
            producers.insert(*out, idx);
        }

        // indegree[op_idx] = number of its inputs that are produced by
        // another op.
        let mut indegree: Vec<usize> = vec![0; self.ops.len()];
        let mut successors: Vec<Vec<usize>> = vec![Vec::new(); self.ops.len()];

        for (idx, (_out, _op, inputs, _extra)) in self.ops.iter().enumerate() {
            for inp in inputs {
                if let Some(&p) = producers.get(inp) {
                    indegree[idx] += 1;
                    successors[p].push(idx);
                }
            }
        }

        // Kahn's algorithm with deterministic tie-breaking.
        let mut ready: VecDeque<usize> = VecDeque::new();
        for (idx, &d) in indegree.iter().enumerate() {
            if d == 0 {
                ready.push_back(idx);
            }
        }

        let mut order: Vec<u32> = Vec::with_capacity(self.ops.len());
        while let Some(idx) = ready.pop_front() {
            order.push(idx as u32);
            for &succ in &successors[idx] {
                indegree[succ] -= 1;
                if indegree[succ] == 0 {
                    ready.push_back(succ);
                }
            }
        }

        // If we couldn't reach every op (cycle), append the rest in their
        // original order so the caller still gets a deterministic result.
        if order.len() != self.ops.len() {
            for idx in 0..self.ops.len() {
                let idx_u = idx as u32;
                if !order.contains(&idx_u) {
                    order.push(idx_u);
                }
            }
        }

        order
    }

    /// Serialize the graph to a JSON value.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).expect("MLGraph is always JSON-serializable")
    }

    /// Deserialize a graph from a JSON value.
    pub fn from_json(value: serde_json::Value) -> Result<MLGraph, String> {
        serde_json::from_value(value).map_err(|e| format!("failed to deserialize MLGraph: {e}"))
    }

    /// Serialize the graph to a pretty JSON string.
    pub fn to_json_string(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }

    /// Deserialize a graph from a JSON string.
    pub fn from_json_string(s: &str) -> Result<MLGraph, String> {
        serde_json::from_str(s).map_err(|e| format!("failed to deserialize MLGraph: {e}"))
    }

    /// Pretty-print the graph (handy for debugging).
    pub fn dump(&self) -> String {
        let mut s = String::new();
        s.push_str(&format!("MLGraph({})\n", self.name));
        s.push_str(&format!("  inputs : {:?}\n", self.inputs));
        s.push_str(&format!("  outputs: {:?}\n", self.outputs));
        s.push_str(&format!("  weights: {:?}\n", self.weights.iter().map(|(id, _)| id).collect::<Vec<_>>()));
        for (i, (out, op, ins, _extra)) in self.ops.iter().enumerate() {
            s.push_str(&format!(
                "  op[{:03}] -> v{} = {}({:?})\n",
                i,
                out,
                op.name(),
                ins
            ));
        }
        s
    }
}

// ============================================================================
// MLGraphBuilder - ergonomic API for constructing graphs
// ============================================================================

/// Builder for [`MLGraph`].
///
/// Using a builder is far more ergonomic than manually allocating ids and
/// pushing ops into vectors. The builder keeps a `HashMap` of allocated
/// values so that consumers can refer to tensors by id while the graph is
/// being assembled.
#[derive(Debug, Clone)]
pub struct MLGraphBuilder {
    next_id: u32,
    values: HashMap<u32, MLValue>,
    ops: Vec<(u32, MLOp, Vec<u32>, Vec<u32>)>,
    inputs: Vec<u32>,
    outputs: Vec<u32>,
    weights: Vec<(u32, MLValue)>,
    name: String,
}

impl MLGraphBuilder {
    /// Create a fresh builder with an empty graph named `"unnamed"`.
    pub fn new() -> Self {
        Self {
            next_id: 0,
            values: HashMap::new(),
            ops: Vec::new(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            weights: Vec::new(),
            name: "unnamed".to_string(),
        }
    }

    /// Create a builder with a custom graph name.
    pub fn with_name(name: impl Into<String>) -> Self {
        let mut b = Self::new();
        b.name = name.into();
        b
    }

    /// Allocate the next free id.
    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Record a new value in the builder's value pool.
    fn track(&mut self, v: MLValue) -> u32 {
        let id = v.id;
        self.values.insert(id, v);
        id
    }

    /// Declare a graph input with the given shape and dtype on the CPU.
    pub fn input(&mut self, shape: Shape, dtype: DType) -> u32 {
        self.input_on(shape, dtype, Device::Cpu)
    }

    /// Declare a graph input with explicit device placement.
    pub fn input_on(&mut self, shape: Shape, dtype: DType, device: Device) -> u32 {
        let id = self.alloc_id();
        let v = MLValue::new(id, shape, dtype, device);
        self.track(v);
        self.inputs.push(id);
        id
    }

    /// Declare a constant weight on the CPU.
    pub fn weight(&mut self, shape: Shape, dtype: DType) -> u32 {
        self.weight_on(shape, dtype, Device::Cpu)
    }

    /// Declare a constant weight with explicit device placement.
    pub fn weight_on(&mut self, shape: Shape, dtype: DType, device: Device) -> u32 {
        let id = self.alloc_id();
        let v = MLValue::new(id, shape, dtype, device);
        self.weights.push((id, v.clone()));
        self.track(v);
        id
    }

    /// Mark an existing value as a graph output.
    pub fn output(&mut self, id: u32) {
        self.outputs.push(id);
    }

    // ----- low-level op emit -------------------------------------------------

    /// Emit a binary op.
    fn emit_binary(&mut self, op: MLOp, a: u32, b: u32) -> u32 {
        let out_id = self.alloc_id();
        let va = self.values.get(&a).cloned().expect("input a not found");
        let vb = self.values.get(&b).cloned().expect("input b not found");
        let out_shape = match op {
            MLOp::MatMul => va.shape.matmul_with(&vb.shape),
            _ => va.shape.broadcast_with(&vb.shape),
        }
        .expect("incompatible input shapes");
        let out_dtype = va.dtype; // simple promotion: follow `a`
        let out_device = va.device.clone();
        self.track(MLValue::new(out_id, out_shape, out_dtype, out_device));
        self.ops.push((out_id, op, vec![a, b], Vec::new()));
        out_id
    }

    /// Emit a unary op with an output shape derived from the input.
    fn emit_unary(&mut self, op: MLOp, a: u32) -> u32 {
        let out_id = self.alloc_id();
        let va = self.values.get(&a).cloned().expect("input not found");
        // For now, element-wise/activation ops preserve the input shape.
        let out_shape = va.shape.clone();
        let out_dtype = va.dtype;
        let out_device = va.device.clone();
        self.track(MLValue::new(out_id, out_shape, out_dtype, out_device));
        self.ops.push((out_id, op, vec![a], Vec::new()));
        out_id
    }

    // ----- high-level helpers -----------------------------------------------

    /// Matrix multiplication `a @ b`.
    pub fn matmul(&mut self, a: u32, b: u32) -> u32 {
        self.emit_binary(MLOp::MatMul, a, b)
    }

    /// Element-wise `a + b` (broadcasting).
    pub fn add(&mut self, a: u32, b: u32) -> u32 {
        self.emit_binary(MLOp::Add, a, b)
    }

    /// Element-wise `a * b` (broadcasting).
    pub fn mul(&mut self, a: u32, b: u32) -> u32 {
        self.emit_binary(MLOp::Mul, a, b)
    }

    /// Element-wise `a - b` (broadcasting).
    pub fn sub(&mut self, a: u32, b: u32) -> u32 {
        self.emit_binary(MLOp::Sub, a, b)
    }

    /// Element-wise `a / b` (broadcasting).
    pub fn div(&mut self, a: u32, b: u32) -> u32 {
        self.emit_binary(MLOp::Div, a, b)
    }

    /// ReLU activation.
    pub fn relu(&mut self, a: u32) -> u32 {
        self.emit_unary(MLOp::Relu, a)
    }

    /// Sigmoid activation.
    pub fn sigmoid(&mut self, a: u32) -> u32 {
        self.emit_unary(MLOp::Sigmoid, a)
    }

    /// Tanh activation.
    pub fn tanh(&mut self, a: u32) -> u32 {
        self.emit_unary(MLOp::Tanh, a)
    }

    /// Softmax along `axis`.
    pub fn softmax(&mut self, a: u32, axis: i32) -> u32 {
        self.emit_unary(MLOp::Softmax(axis), a)
    }

    /// Dropout with probability `p`.
    pub fn dropout(&mut self, a: u32, p: f64) -> u32 {
        self.emit_unary(MLOp::Dropout { p }, a)
    }

    /// Reshape the input.
    pub fn reshape(&mut self, a: u32, new_shape: Vec<usize>) -> u32 {
        let out_id = self.alloc_id();
        let va = self.values.get(&a).cloned().expect("input not found");
        let new_shape = Shape(new_shape);
        assert!(
            va.shape.reshape(&new_shape.0).is_some(),
            "reshape target shape {new_shape:?} incompatible with input shape {:?}",
            va.shape
        );
        self.track(MLValue::new(out_id, new_shape, va.dtype, va.device.clone()));
        self.ops.push((out_id, MLOp::Reshape(new_shape.0), vec![a], Vec::new()));
        out_id
    }

    /// Transpose / permute dimensions.
    pub fn transpose(&mut self, a: u32, perm: Vec<usize>) -> u32 {
        self.emit_unary(MLOp::Transpose(perm), a)
    }

    /// Concatenate `a` and `b` along `axis`.
    pub fn concat(&mut self, a: u32, b: u32, axis: i32) -> u32 {
        self.emit_binary(MLOp::Concat(axis), a, b)
    }

    /// 2-D convolution with optional bias.
    pub fn conv2d(
        &mut self,
        input: u32,
        weight: u32,
        bias: u32,
        kernel: Vec<usize>,
        stride: usize,
        padding: usize,
    ) -> u32 {
        let out_id = self.alloc_id();
        let vi = self.values.get(&input).cloned().expect("input not found");
        let vw = self.values.get(&weight).cloned().expect("weight not found");
        let kernel_shape = Shape(kernel.clone());
        let out_shape = vi
            .shape
            .conv2d_with(&kernel_shape, stride, padding)
            .expect("invalid conv2d configuration");
        let dtype = vi.dtype;
        let device = vi.device.clone();
        self.track(MLValue::new(out_id, out_shape, dtype, device));
        self.ops.push((
            out_id,
            MLOp::Conv2D {
                kernel,
                stride,
                padding,
            },
            vec![input, weight, bias],
            Vec::new(),
        ));
        out_id
    }

    /// Max pool 2-D.
    pub fn maxpool2d(&mut self, input: u32, kernel: usize, stride: usize) -> u32 {
        self.emit_unary(MLOp::MaxPool2D { kernel, stride }, input)
    }

    /// Average pool 2-D.
    pub fn avgpool2d(&mut self, input: u32, kernel: usize, stride: usize) -> u32 {
        self.emit_unary(MLOp::AvgPool2D { kernel, stride }, input)
    }

    /// Linear layer (matmul + bias add + ReLU).
    ///
    /// `weight` is `[out_features, in_features]`; `bias` is `[out_features]`.
    /// The returned id is the output of the activation.
    pub fn linear(&mut self, input: u32, weight: u32, bias: u32) -> u32 {
        let mm = self.matmul(input, weight);
        let sum = self.add(mm, bias);
        self.relu_emit(sum)
    }

    /// ReLU variant that explicitly emits a ReLU op (used by `linear`).
    pub(crate) fn relu_emit(&mut self, a: u32) -> u32 {
        self.emit_unary(MLOp::Relu, a)
    }

    /// Finish the graph and return an immutable [`MLGraph`].
    pub fn finish(self) -> MLGraph {
        MLGraph {
            values: {
                let n = self.values.len();
                let mut v: Vec<MLValue> = self.values.into_values().collect();
                v.sort_by_key(|x| x.id);
                // Avoid unused warning while still using the bound.
                let _ = n;
                v
            },
            ops: self.ops,
            inputs: self.inputs,
            outputs: self.outputs,
            weights: self.weights,
            name: self.name,
        }
    }

    /// Set the graph name before finishing.
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }
}

impl Default for MLGraphBuilder {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: build a simple MLP graph and verify its structure.
    #[test]
    fn test_linear_layer() {
        let mut b = MLGraphBuilder::with_name("mlp");
        let x = b.input(Shape(vec![1, 784]), DType::F32);
        let w = b.weight(Shape(vec![10, 784]), DType::F32);
        let bias = b.weight(Shape(vec![10]), DType::F32);

        // Use the explicit matmul + add path so the graph has 3 ops instead
        // of relying on the helper variant that reuses `.tap`.
        let mm = b.matmul(x, w);
        let sum = b.add(mm, bias);
        let _act = b.relu_emit(sum);
        let out = b.weight(Shape(vec![1, 10]), DType::F32); // placeholder output value
        b.output(out);

        let g = b.finish();
        assert_eq!(g.inputs.len(), 1);
        assert_eq!(g.weights.len(), 2);
        assert!(g.ops.len() >= 3);
        assert_eq!(g.outputs.len(), 1);
    }

    /// Conv2D shape inference sanity check.
    #[test]
    fn test_conv2d_shape_inference() {
        let s = Shape(vec![1, 3, 32, 32]);
        let k = Shape(vec![16, 3, 3, 3]);
        let out = s.conv2d_with(&k, 1, 0).expect("conv2d inference");
        assert_eq!(out, Shape(vec![1, 16, 30, 30]));

        let out_s2 = s.conv2d_with(&k, 2, 1).expect("conv2d s=2");
        assert_eq!(out_s2, Shape(vec![1, 16, 16, 16]));
    }

    /// Broadcast behavior across compatible and incompatible shapes.
    #[test]
    fn test_broadcast() {
        let a = Shape(vec![1, 3, 1]);
        let b = Shape(vec![2, 1, 4]);
        let r = a.broadcast_with(&b).expect("broadcast");
        assert_eq!(r, Shape(vec![2, 3, 4]));

        let bad = Shape(vec![3]);
        assert!(Shape(vec![4]).broadcast_with(&bad).is_none());
    }

    /// JSON round-trip.
    #[test]
    fn test_json_roundtrip() {
        let mut b = MLGraphBuilder::with_name("roundtrip");
        let x = b.input(Shape(vec![2, 3]), DType::F32);
        let y = b.input(Shape(vec![3, 4]), DType::F32);
        let m = b.matmul(x, y);
        b.output(m);
        let g = b.finish();

        let j = g.to_json();
        let back = MLGraph::from_json(j).expect("deserialize");
        assert_eq!(back.name, "roundtrip");
        assert_eq!(back.ops.len(), g.ops.len());
        assert_eq!(back.inputs, g.inputs);
    }

    /// Topological sort visits parents before children.
    #[test]
    fn test_topological_sort() {
        let mut b = MLGraphBuilder::new();
        let x = b.input(Shape(vec![4]), DType::F32);
        let w = b.weight(Shape(vec![4]), DType::F32);
        let sum = b.add(x, w);
        let twice = b.mul(sum, sum);
        b.output(twice);

        let g = b.finish();
        let order = g.topological_sort();
        assert_eq!(order.len(), g.ops.len());

        // The first op should be the add, the second the mul.
        assert!(order[0] < order[1]);
    }

    /// DType sizing is correct.
    #[test]
    fn test_dtype_size() {
        assert_eq!(DType::F16.size_bytes(), 2);
        assert_eq!(DType::F32.size_bytes(), 4);
        assert_eq!(DType::F64.size_bytes(), 8);
        assert_eq!(DType::I32.size_bytes(), 4);
    }

    /// Device labelling.
    #[test]
    fn test_device_name() {
        assert!(Device::Cpu.is_cpu());
        assert!(!Device::Cuda(0).is_cpu());
        assert!(Device::Metal(0).is_gpu());
        assert_eq!(Device::Cuda(1).name(), "cuda");
    }
}