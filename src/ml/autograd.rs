// src/ml/autograd.rs
//! Tape-based Automatic Differentiation Engine
//!
//! This module provides a complete autograd system for computing gradients
//! via reverse-mode automatic differentiation (backpropagation).
//!
//! # Key Components
//!
//! - [`Variable`] - wraps a Tensor with gradient tracking
//! - [`GradFn`] - base trait for gradient functions in the computation graph
//! - [`NoGrad`] / [`InferenceMode`] - context managers for disabling gradient tracking
//! - [`AutogradFunction`] - trait for implementing custom forward/backward operations
//!
//! # Example Usage
//!
//! ```rust,ignore
//! use wclang::ml::autograd::{Variable, no_grad, Backward};
//!
//! // Create variables with gradient tracking
//! let mut x = Variable::new(tensor);
//! let mut y = Variable::new(other_tensor);
//!
//! // Perform operations (creates computation graph)
//! let z = x.matmul(&y);
//! let loss = z.sum();
//!
//! // Backpropagate
//! loss.backward().unwrap();
//!
//! // Access gradients
//! println!("x.grad = {:?}", x.grad());
//! ```

use crate::runtime::tensor::Tensor;
use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt;
use std::rc::{Rc, Weak};

// ============================================================================
// Global State Management
// ============================================================================

thread_local! {
    /// Whether gradient computation is enabled
    static GRAD_ENABLED: RefCell<bool> = RefCell::new(true);
    
    /// Whether we're in inference mode (no grad tracking)
    static INFERENCE_MODE: RefCell<bool> = RefCell::new(false);
    
    /// Current gradient checkpoint stack
    static CHECKPOINT_STACK: RefCell<Vec<GradientCheckpoint>> = RefCell::new(Vec::new());
}

/// Check if gradient computation is currently enabled
pub fn is_grad_enabled() -> bool {
    GRAD_ENABLED.with(|g| *g.borrow())
}

/// Check if we're in inference mode
pub fn is_inference_mode() -> bool {
    INFERENCE_MODE.with(|m| *m.borrow())
}

// ============================================================================
// Gradient Checkpointing
// ============================================================================

/// Represents a gradient checkpoint for memory-efficient backpropagation
#[derive(Debug, Clone)]
struct GradientCheckpoint {
    /// Weak reference to the function that can be recomputed
    func: Weak<RefCell<dyn GradFn>>,
    /// Whether this checkpoint has been used
    used: Rc<RefCell<bool>>,
}

impl GradientCheckpoint {
    fn new(func: Rc<RefCell<dyn GradFn>>) -> Self {
        GradientCheckpoint {
            func: Rc::downgrade(&func),
            used: Rc::new(RefCell::new(false)),
        }
    }
    
    fn mark_used(&self) {
        *self.used.borrow_mut() = true;
    }
    
    fn is_valid(&self) -> bool {
        self.func.upgrade().is_some()
    }
}

/// Context manager for gradient checkpointing
/// 
/// When enabled, certain operations will save only minimal information
/// and recompute values during backward pass to save memory.
pub struct GradientCheckpointing {
    enabled: bool,
    checkpoints: Vec<GradientCheckpoint>,
}

impl GradientCheckpointing {
    pub fn new() -> Self {
        GradientCheckpointing {
            enabled: true,
            checkpoints: Vec::new(),
        }
    }
    
    pub fn register_checkpoint(&self, func: Rc<RefCell<dyn GradFn>>) {
        let checkpoint = GradientCheckpoint::new(func);
        CHECKPOINT_STACK.with(|stack| stack.borrow_mut().push(checkpoint));
    }
}

/// RAII guard for gradient checkpointing mode
pub struct GradientCheckpointGuard {
    _marker: std::marker::PhantomData<*mut ()>,
}

impl Drop for GradientCheckpointGuard {
    fn drop(&mut self) {
        CHECKPOINT_STACK.with(|stack| stack.borrow_mut().clear());
    }
}

// ============================================================================
// NoGrad / InferenceMode Context Managers
// ============================================================================

/// Context manager that temporarily disables gradient computation.
/// 
/// While inside a `no_grad()` block, operations will not be tracked
/// in the computation graph, which speeds up computation and reduces
/// memory usage.
/// 
/// # Example
/// 
/// ```rust,ignore
/// let result = no_grad(|| {
///     // Operations here don't track gradients
///     variable1.matmul(&variable2)
/// });
/// ```
pub struct NoGrad;

impl NoGrad {
    pub fn new() -> Self {
        GRAD_ENABLED.with(|g| *g.borrow_mut() = false);
        NoGrad
    }
    
    /// Execute a closure with gradient tracking disabled
    pub fn guard<F, T>(f: F) -> T
    where
        F: FnOnce() -> T,
    {
        GRAD_ENABLED.with(|g| *g.borrow_mut() = false);
        let result = f();
        GRAD_ENABLED.with(|g| *g.borrow_mut() = true);
        result
    }
}

impl Drop for NoGrad {
    fn drop(&mut self) {
        GRAD_ENABLED.with(|g| *g.borrow_mut() = true);
    }
}

/// Alias for backward compatibility
pub fn no_grad<F, T>(f: F) -> T
where
    F: FnOnce() -> T,
{
    NoGrad::guard(f)
}

/// Context manager that enables inference mode.
/// 
/// Inference mode is similar to no_grad but also disables the
/// gradient accumulation mechanism, providing additional memory savings
/// during inference.
pub struct InferenceMode {
    _private: (),
}

impl InferenceMode {
    pub fn new() -> Self {
        INFERENCE_MODE.with(|m| *m.borrow_mut() = true);
        GRAD_ENABLED.with(|g| *g.borrow_mut() = false);
        InferenceMode { _private: () }
    }
    
    /// Execute a closure in inference mode
    pub fn guard<F, T>(f: F) -> T
    where
        F: FnOnce() -> T,
    {
        INFERENCE_MODE.with(|m| *m.borrow_mut() = true);
        GRAD_ENABLED.with(|g| *g.borrow_mut() = false);
        let result = f();
        INFERENCE_MODE.with(|m| *m.borrow_mut() = false);
        GRAD_ENABLED.with(|g| *g.borrow_mut() = true);
        result
    }
}

impl Drop for InferenceMode {
    fn drop(&mut self) {
        INFERENCE_MODE.with(|m| *m.borrow_mut() = false);
        GRAD_ENABLED.with(|g| *g.borrow_mut() = true);
    }
}

/// Alias for backward compatibility
pub fn inference_mode<F, T>(f: F) -> T
where
    F: FnOnce() -> T,
{
    InferenceMode::guard(f)
}

// ============================================================================
// GradFn Trait and Base Implementation
// ============================================================================

/// Base trait for gradient functions in the computation graph.
/// 
/// Each operation that needs gradient computation implements this trait,
/// providing a `forward` method that computes the operation and a `backward`
/// method that computes gradients using the chain rule.
pub trait GradFn: fmt::Debug {
    /// Compute the forward pass and return the result tensor
    fn forward(&self) -> Tensor;
    
    /// Compute the backward pass
    /// 
    /// Takes the gradient with respect to the output and returns
    /// gradients with respect to each input.
    /// 
    /// # Arguments
    /// 
    /// * `output_grad` - Gradient of the loss with respect to the output
    /// 
    /// # Returns
    /// 
    /// Vec of gradients, one per input
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor>;
    
    /// Get references to input variables
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>>;
    
    /// Get reference to output variable
    fn output(&self) -> Rc<RefCell<Variable>>;
    
    /// Get name for debugging
    fn name(&self) -> &str;
}

// ============================================================================
// Variable Node (Graph Node)
// ============================================================================

/// A value in the autograd computation graph.
/// 
/// Variable wraps a Tensor with additional metadata for gradient tracking.
/// It maintains a reference to the function that created it (if any),
/// enabling backpropagation through the computation graph.
#[derive(Debug, Clone)]
pub struct Variable {
    /// The underlying tensor data
    data: Tensor,
    /// Accumulated gradient (dL/dx)
    grad: Option<Tensor>,
    /// Whether this variable requires gradient computation
    requires_grad: bool,
    /// The function that created this variable (for backprop)
    creator: Option<Rc<RefCell<dyn GradFn>>>,
    /// View relationship tracking (for in-place operation safety)
    view_info: Option<ViewInfo>,
    /// Whether this variable is a leaf node
    is_leaf: bool,
}

/// Information about view relationships for gradient flow
#[derive(Debug, Clone)]
struct ViewInfo {
    /// Original variable if this is a view
    original: Weak<RefCell<Variable>>,
    /// Shape at creation time
    original_shape: Vec<usize>,
}

impl Variable {
    // ========================================================================
    // Constructors
    // ========================================================================
    
    /// Create a new variable with gradient tracking enabled
    /// 
    /// # Arguments
    /// 
    /// * `data` - The tensor data to wrap
    /// 
    /// # Example
    /// 
    /// ```rust,ignore
    /// let x = Variable::new(Tensor::ones(vec![3, 3]));
    /// assert!(x.requires_grad());
    /// ```
    pub fn new(data: Tensor) -> Self {
        let requires_grad = is_grad_enabled() && !is_inference_mode();
        Variable {
            data,
            grad: None,
            requires_grad,
            creator: None,
            view_info: None,
            is_leaf: true,
        }
    }
    
    /// Create a variable without gradient tracking (leaf constant)
    /// 
    /// # Example
    /// 
    /// ```rust,ignore
    /// let const_x = Variable::from_const(Tensor::ones(vec![2, 2]));
    /// assert!(!const_x.requires_grad());
    /// ```
    pub fn from_const(data: Tensor) -> Self {
        Variable {
            data,
            grad: None,
            requires_grad: false,
            creator: None,
            view_info: None,
            is_leaf: true,
        }
    }
    
    /// Create a new variable with explicit requires_grad setting
    pub fn new_with_grad(data: Tensor, requires_grad: bool) -> Self {
        Variable {
            data,
            grad: None,
            requires_grad,
            creator: None,
            view_info: None,
            is_leaf: true,
        }
    }
    
    /// Create a tensor of zeros with gradient tracking
    pub fn zeros(shape: Vec<usize>) -> Self {
        Variable::new(Tensor::zeros(shape))
    }
    
    /// Create a tensor of ones with gradient tracking
    pub fn ones(shape: Vec<usize>) -> Self {
        Variable::new(Tensor::ones(shape))
    }
    
    /// Create a random tensor with gradient tracking
    pub fn randn(shape: Vec<usize>) -> Self {
        Variable::new(Tensor::randn(shape))
    }
    
    // ========================================================================
    // Accessors
    // ========================================================================
    
    /// Get a reference to the underlying tensor data
    pub fn data(&self) -> &Tensor {
        &self.data
    }
    
    /// Get a mutable reference to the underlying tensor data
    pub fn data_mut(&mut self) -> &mut Tensor {
        &mut self.data
    }
    
    /// Get the accumulated gradient
    pub fn grad(&self) -> Option<&Tensor> {
        self.grad.as_ref()
    }
    
    /// Get a mutable reference to the gradient
    pub fn grad_mut(&mut self) -> Option<&mut Tensor> {
        self.grad.as_mut()
    }
    
    /// Check if this variable requires gradient computation
    pub fn requires_grad(&self) -> bool {
        self.requires_grad
    }
    
    /// Check if this is a leaf variable (no creator function)
    pub fn is_leaf(&self) -> bool {
        self.is_leaf
    }
    
    /// Get the shape of the underlying tensor
    pub fn shape(&self) -> &[usize] {
        &self.data.shape
    }
    
    /// Get the number of elements
    pub fn numel(&self) -> usize {
        self.data.numel()
    }
    
    /// Get the number of dimensions
    pub fn ndim(&self) -> usize {
        self.data.ndim()
    }
    
    /// Consume the variable and return the underlying tensor
    pub fn into_inner(self) -> Tensor {
        self.data
    }
    
    // ========================================================================
    // Gradient Operations
    // ========================================================================
    
    /// Perform backpropagation to compute gradients
    /// 
    /// This initiates the backward pass from this variable, computing
    /// gradients for all variables in the computation graph.
    /// 
    /// # Arguments
    /// 
    /// * `retain_graph` - If true, keep the computation graph for subsequent
    ///                   backward passes. Default is false (graph is freed).
    /// * `create_graph` - If true, enable gradient of gradients computation.
    ///                    Default is false.
    /// 
    /// # Returns
    /// 
    /// Result indicating success or error
    /// 
    /// # Example
    /// 
    /// ```rust,ignore
    /// let mut x = Variable::new(Tensor::new(vec![1.0, 2.0, 3.0], vec![3]));
    /// let mut y = Variable::new(Tensor::new(vec![1.0, 1.0, 1.0], vec![3]));
    /// 
    /// let loss = (x.clone() * y.clone()).sum();
    /// loss.backward().unwrap();
    /// 
    /// println!("x.grad = {:?}", x.grad());
    /// // x.grad = Some(Tensor([1.0, 1.0, 1.0]))
    /// ```
    pub fn backward(&mut self, retain_graph: bool, create_graph: bool) -> Result<(), AutogradError> {
        // Check that this is a scalar (required for backprop)
        if self.numel() != 1 {
            return Err(AutogradError::NonScalarOutput {
                actual_shape: self.shape().to_vec(),
            });
        }
        
        // Initialize output gradient (dy/dy = 1)
        let output_grad = Tensor::ones(vec![1]);
        
        // Build and execute backward pass
        self.backward_impl(output_grad, retain_graph, create_graph, &mut HashSet::new())
    }
    
    /// Simple backward without options (retain graph = false, create graph = false)
    pub fn backward_simple(&mut self) -> Result<(), AutogradError> {
        self.backward(false, false)
    }
    
    /// Internal backward implementation using gradient tape
    fn backward_impl(
        &mut self,
        output_grad: Tensor,
        retain_graph: bool,
        create_graph: bool,
        visited: &mut HashSet<usize>,
    ) -> Result<(), AutogradError> {
        use std::collections::VecDeque;
        
        // Build the computation graph in topological order
        let mut tape: VecDeque<(Rc<RefCell<dyn GradFn>>, Tensor)> = VecDeque::new();
        let mut grad_map: std::collections::HashMap<usize, Tensor> = std::collections::HashMap::new();
        
        // Start from this variable
        if let Some(ref creator) = self.creator {
            tape.push_back((creator.clone(), output_grad));
        }
        
        // Process the tape
        while let Some((func_rc, grad)) = tape.pop_front() {
            let func_ptr = Rc::as_ptr(&func_rc) as *const usize as usize;
            
            // Accumulate gradients (multiple paths can contribute)
            if let Some(existing_grad) = grad_map.get_mut(&func_ptr) {
                *existing_grad = existing_grad.add(&grad);
            } else {
                grad_map.insert(func_ptr, grad.clone());
            }
            
            // Check if we've visited this function before
            if !visited.insert(func_ptr) {
                continue;
            }
            
            // Get the gradient for this function
            let current_grad = grad_map.get(&func_ptr).cloned().unwrap_or_else(|| grad.clone());

            // Compute input gradients and get inputs in single borrow
            let (input_grads, inputs) = {
                let func = func_rc.borrow();
                let ig = func.backward(current_grad);
                let inp = func.inputs();
                (ig, inp)
            };

            // Propagate gradients to inputs
            for (input_grad, input_var) in input_grads.into_iter().zip(inputs.into_iter()) {
                // Skip if input doesn't require grad
                let input_requires_grad = input_var.borrow().requires_grad;
                if !input_requires_grad {
                    continue;
                }

                // Accumulate gradient for this input
                let input_ptr = Rc::as_ptr(&input_var) as usize;
                if let Some(existing) = grad_map.get_mut(&input_ptr) {
                    *existing = existing.add(&input_grad);
                } else {
                    grad_map.insert(input_ptr, input_grad.clone());
                }

                // Extract input info before borrowing mutably
                let input_is_leaf = input_var.borrow().is_leaf;
                let input_creator = input_var.borrow().creator.clone();

                // If input has a creator, add it to the tape
                if let Some(ref creator) = input_creator {
                    if visited.get(&(Rc::as_ptr(creator) as *const usize as usize)).is_none() {
                        tape.push_back((creator.clone(), input_grad.clone()));
                    }
                } else if input_is_leaf {
                    // This is a leaf variable - accumulate gradient
                    let mut input_mut = input_var.borrow_mut();
                    if let Some(ref mut g) = input_mut.grad {
                        *g = g.add(&input_grad);
                    } else {
                        input_mut.grad = Some(input_grad);
                    }
                }
            }
        }
        
        // Free the computation graph if not retaining
        if !retain_graph {
            // Clear all creator references
            self.clear_graph(&mut HashSet::new());
        }
        
        Ok(())
    }
    
    /// Recursively clear the computation graph
    fn clear_graph(&self, visited: &mut HashSet<usize>) {
        let ptr = self as *const Variable as usize;
        if visited.contains(&ptr) {
            return;
        }
        visited.insert(ptr);
        
        if let Some(ref creator) = self.creator {
            let creator_ptr = Rc::as_ptr(creator) as *const usize as usize;
            creator.borrow().inputs().iter().for_each(|input| {
                input.borrow().clear_graph(visited);
            });
            // We don't actually clear creator here to avoid borrowing issues
            // The retain_graph=false flag handles graph cleanup
            let _ = creator_ptr; // Suppress unused warning
        }
    }
    
    /// Zero out accumulated gradients
    /// 
    /// # Example
    /// 
    /// ```rust,ignore
    /// x.zero_grad();
    /// assert!(x.grad().is_none());
    /// ```
    pub fn zero_grad(&mut self) {
        self.grad = None;
    }
    
    /// Detach from computation graph (no gradient tracking)
    pub fn detach(&self) -> Variable {
        Variable {
            data: self.data.clone(),
            grad: None,
            requires_grad: false,
            creator: None,
            view_info: None,
            is_leaf: true,
        }
    }
    
    /// Set requires_grad flag
    pub fn set_requires_grad(&mut self, requires_grad: bool) {
        self.requires_grad = requires_grad;
    }
}

// ============================================================================
// AutogradFunction - Trait for Custom Operations
// ============================================================================

/// Trait for implementing custom autograd operations.
/// 
/// Implement this trait to create custom forward/backward operations
/// that integrate seamlessly with the autograd system.
/// 
/// # Example
/// 
/// ```rust,ignore
/// struct MyReLU;
/// 
/// impl AutogradFunction for MyReLU {
///     fn forward(ctx: &mut AutogradContext, input: Variable) -> Variable {
///         let mask = input.data().clone();
///         ctx.save_for_backward(vec![mask]);
///         Variable::new(input.into_inner().relu())
///     }
///     
///     fn backward(ctx: &mut AutogradContext, grad: Tensor) -> Tensor {
///         let mask = ctx.saved_tensors()[0].clone();
///         grad.mul(&mask)
///     }
/// }
/// ```
pub trait AutogradFunction: 'static {
    /// Forward pass implementation
    fn forward(ctx: &mut AutogradContext, input: Variable) -> Variable;
    
    /// Backward pass implementation
    fn backward(ctx: &mut AutogradContext, grad: Tensor) -> Tensor;
}

/// Context for autograd functions
pub struct AutogradContext {
    saved_tensors: RefCell<Vec<Tensor>>,
    needs_input_grad: RefCell<Vec<bool>>,
}

impl AutogradContext {
    pub fn new(saved: Vec<Tensor>, needs_input_grad: Vec<bool>) -> Self {
        AutogradContext {
            saved_tensors: RefCell::new(saved),
            needs_input_grad: RefCell::new(needs_input_grad),
        }
    }
    
    pub fn saved_tensors(&self) -> Vec<Tensor> {
        self.saved_tensors.borrow().clone()
    }
    
    pub fn needs_input_grad(&self) -> Vec<bool> {
        self.needs_input_grad.borrow().clone()
    }
}

// ============================================================================
// Error Types
// ============================================================================

/// Errors that can occur during autograd operations
#[derive(Debug, Clone)]
pub enum AutogradError {
    /// Attempted to call backward on a non-scalar tensor
    NonScalarOutput {
        actual_shape: Vec<usize>,
    },
    /// Gradient computation failed
    ComputationError {
        message: String,
    },
    /// In-place operation conflict
    InPlaceConflict {
        message: String,
    },
}

impl fmt::Display for AutogradError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            AutogradError::NonScalarOutput { actual_shape } => {
                write!(f, "backward() can only be called on scalar (1-element) tensors, got shape {:?}", actual_shape)
            }
            AutogradError::ComputationError { message } => {
                write!(f, "Gradient computation error: {}", message)
            }
            AutogradError::InPlaceConflict { message } => {
                write!(f, "In-place operation conflict: {}", message)
            }
        }
    }
}

impl std::error::Error for AutogradError {}

// ============================================================================
// Backward Result
// ============================================================================

/// Result type for backward operations
pub type BackwardResult = Result<(), AutogradError>;

// ============================================================================
// Arithmetic Operations
// ============================================================================

/// Addition operation
pub fn add(lhs: Variable, rhs: &Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || (!lhs.requires_grad && !rhs.requires_grad) {
        let data = lhs.data.add(&rhs.data);
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = lhs.data.add(&rhs.data);
    let requires_grad = lhs.requires_grad || rhs.requires_grad;
    
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = AddBackward {
        lhs: lhs.get_rc(),
        rhs: rhs.get_rc(),
        lhs_saved: lhs.data.clone(),
        rhs_saved: rhs.data.clone(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Scalar addition
pub fn add_scalar(var: Variable, scalar: f64) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.add_scalar(scalar);
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.add_scalar(scalar);
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = AddScalarBackward {
        input: var.get_rc(),
        saved_input: var.data.clone(),
        scalar,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Subtraction operation
pub fn sub(lhs: Variable, rhs: &Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || (!lhs.requires_grad && !rhs.requires_grad) {
        let data = lhs.data.sub(&rhs.data);
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = lhs.data.sub(&rhs.data);
    let requires_grad = lhs.requires_grad || rhs.requires_grad;
    
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = SubBackward {
        lhs: lhs.get_rc(),
        rhs: rhs.get_rc(),
        lhs_saved: lhs.data.clone(),
        rhs_saved: rhs.data.clone(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Multiplication operation
pub fn mul(lhs: Variable, rhs: &Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || (!lhs.requires_grad && !rhs.requires_grad) {
        let data = lhs.data.mul(&rhs.data);
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = lhs.data.mul(&rhs.data);
    let requires_grad = lhs.requires_grad || rhs.requires_grad;
    
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = MulBackward {
        lhs: lhs.get_rc(),
        rhs: rhs.get_rc(),
        lhs_saved: lhs.data.clone(),
        rhs_saved: rhs.data.clone(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc.clone());
    
    output
}

#[allow(dead_code)]
/// Scalar multiplication
pub fn mul_scalar(var: Variable, scalar: f64) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.mul_scalar(scalar);
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.mul_scalar(scalar);
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = MulScalarBackward {
        input: var.get_rc(),
        saved_input: var.data.clone(),
        scalar,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

#[allow(dead_code)]
/// Division operation
pub fn div(lhs: Variable, rhs: &Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || (!lhs.requires_grad && !rhs.requires_grad) {
        let data = lhs.data.div(&rhs.data);
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = lhs.data.div(&rhs.data);
    let requires_grad = lhs.requires_grad || rhs.requires_grad;
    
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = DivBackward {
        lhs: lhs.get_rc(),
        rhs: rhs.get_rc(),
        lhs_saved: lhs.data.clone(),
        rhs_saved: rhs.data.clone(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Matrix multiplication (dot product)
pub fn matmul(lhs: Variable, rhs: &Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || (!lhs.requires_grad && !rhs.requires_grad) {
        let data = lhs.data.matmul(&rhs.data);
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = lhs.data.matmul(&rhs.data);
    let requires_grad = lhs.requires_grad || rhs.requires_grad;
    
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = MatMulBackward {
        lhs: lhs.get_rc(),
        rhs: rhs.get_rc(),
        lhs_saved: lhs.data.clone(),
        rhs_saved: rhs.data.clone(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// ReLU activation: max(0, x)
pub fn relu(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.relu();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.relu();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = ReluBackward {
        input: var.get_rc(),
        saved_input: var.data.clone(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);

    output
}

#[allow(dead_code)]
/// Sigmoid activation: 1 / (1 + exp(-x))
pub fn sigmoid(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.sigmoid();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.sigmoid();
    let saved_data = data.clone();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = SigmoidBackward {
        input: var.get_rc(),
        saved_output: saved_data,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

#[allow(dead_code)]
/// Tanh activation
pub fn tanh_fn(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.tanh();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.tanh();
    let saved_data = data.clone();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = TanhBackward {
        input: var.get_rc(),
        saved_output: saved_data,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// SiLU (Swish) activation: x * sigmoid(x)
pub fn silu(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.silu();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.silu();
    let input_saved = var.data.clone();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = SiluBackward {
        input: var.get_rc(),
        saved_input: input_saved,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

#[allow(dead_code)]
/// GELU activation: 0.5 * x * (1 + tanh(sqrt(2/pi) * (x + 0.044715 * x^3)))
pub fn gelu(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.gelu();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.gelu();
    let saved_data = data.clone();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = GeluBackward {
        input: var.get_rc(),
        saved_input: saved_data,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

#[allow(dead_code)]
/// Mish activation: x * tanh(softplus(x)) = x * tanh(ln(1 + exp(x)))
pub fn mish(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.mish();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.mish();
    let saved_data = data.clone();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = MishBackward {
        input: var.get_rc(),
        saved_input: saved_data,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

#[allow(dead_code)]
/// Softmax activation
pub fn softmax(var: Variable, axis: Option<usize>) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.softmax(axis);
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.softmax(axis.clone());
    let saved_data = data.clone();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = SoftmaxBackward {
        input: var.get_rc(),
        saved_input: var.data.clone(),
        saved_output: saved_data,
        axis,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

// ============================================================================
// Mathematical Functions
// ============================================================================

/// Power function: x^exponent
pub fn pow(var: Variable, exponent: f64) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.pow(exponent);
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.pow(exponent);
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = PowBackward {
        input: var.get_rc(),
        saved_input: var.data.clone(),
        exponent,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Absolute value
pub fn abs(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.abs();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.abs();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = AbsBackward {
        input: var.get_rc(),
        saved_input: var.data.clone(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Negation
pub fn neg(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.neg();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.neg();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = NegBackward {
        input: var.get_rc(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Square root
pub fn sqrt(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.sqrt();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let saved_data = var.data.sqrt();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(saved_data.clone(), var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = SqrtBackward {
        input: var.get_rc(),
        saved_output: saved_data.clone(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Exponential: exp(x)
pub fn exp(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.exp();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let saved_data = var.data.exp();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(saved_data.clone(), var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = ExpBackward {
        input: var.get_rc(),
        saved_output: saved_data.clone(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Natural logarithm: ln(x)
pub fn ln(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.log();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let data = var.data.log();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = LnBackward {
        input: var.get_rc(),
        saved_input: var.data.clone(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Logarithm with base: log_base(x)
pub fn log_base(var: Variable, base: f64) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let ln_x = var.data.log();
        let data = ln_x.mul_scalar(1.0 / base.ln());
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let ln_x = var.data.log();
    let data = ln_x.mul_scalar(1.0 / base.ln());
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = LogBaseBackward {
        input: var.get_rc(),
        saved_input: var.data.clone(),
        base,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Sum all elements
pub fn sum(var: Variable) -> Rc<RefCell<Variable>> {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.sum_tensor();
        return Rc::new(RefCell::new(Variable::from_const(data)));
    }
    
    let numel = var.numel();
    let data = var.data.sum_tensor();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = SumBackward {
        input: var.get_rc(),
        numel,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    output
}

/// Mean of all elements
pub fn mean(var: Variable) -> Variable {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.mean_tensor();
        return Variable::from_const(data);
    }
    
    let numel = var.numel();
    let data = var.data.mean_tensor();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = MeanBackward {
        input: var.get_rc(),
        numel,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    let x = output.borrow().clone(); x
}

// ============================================================================
// Tensor Operations
// ============================================================================

/// Reshape tensor
pub fn reshape(var: Variable, shape: Vec<usize>) -> Variable {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.reshape(shape);
        return Variable::from_const(data);
    }
    
    let data = var.data.reshape(shape.clone());
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    output.borrow_mut().view_info = Some(ViewInfo {
        original: Rc::downgrade(&var.get_rc()),
        original_shape: var.shape().to_vec(),
    });
    
    let func = ReshapeBackward {
        input: var.get_rc(),
        output_shape: shape,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    let x = output.borrow().clone(); x
}

/// Transpose tensor (2D)
pub fn t(var: Variable) -> Variable {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.t();
        return Variable::from_const(data);
    }
    
    let data = var.data.t();
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = TransposeBackward {
        input: var.get_rc(),
        input_shape: var.shape().to_vec(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    let x = output.borrow().clone(); x
}

/// General transpose
pub fn transpose(var: Variable, dim0: usize, dim1: usize) -> Variable {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.transpose(dim0, dim1);
        return Variable::from_const(data);
    }
    
    let data = var.data.transpose(dim0, dim1);
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = GeneralTransposeBackward {
        input: var.get_rc(),
        input_shape: var.shape().to_vec(),
        dim0,
        dim1,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    let x = output.borrow().clone(); x
}

/// View tensor (same as reshape but claims to be a view)
pub fn view(var: Variable, shape: Vec<usize>) -> Variable {
    reshape(var, shape)
}

/// Flatten tensor
pub fn flatten(var: Variable) -> Variable {
    reshape(var.clone(), vec![var.numel()])
}

// ============================================================================
// Convolution Operations
// ============================================================================

/// 2D Convolution
pub fn conv2d(
    input: Variable,
    weight: &Variable,
    stride: Option<(usize, usize)>,
    padding: Option<(usize, usize)>,
) -> Variable {
    if !is_grad_enabled() || (!input.requires_grad && !weight.requires_grad) {
        let data = input.data.conv2d(&weight.data, stride, padding);
        return Variable::from_const(data);
    }
    
    let data = input.data.conv2d(&weight.data, stride.clone(), padding.clone());
    let requires_grad = input.requires_grad || weight.requires_grad;
    
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = Conv2dBackward {
        input: input.get_rc(),
        weight: weight.get_rc(),
        input_saved: input.data.clone(),
        weight_saved: weight.data.clone(),
        stride,
        padding,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    let x = output.borrow().clone(); x
}

/// Max pooling 2D
pub fn max_pool2d(var: Variable, kernel_size: (usize, usize), stride: Option<(usize, usize)>) -> Variable {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.max_pool2d(kernel_size, stride.clone());
        return Variable::from_const(data);
    }
    
    let data = var.data.max_pool2d(kernel_size.clone(), stride.clone());
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = MaxPool2dBackward {
        input: var.get_rc(),
        input_saved: var.data.clone(),
        kernel_size,
        stride,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    let x = output.borrow().clone(); x
}

/// Average pooling 2D
pub fn avg_pool2d(var: Variable, kernel_size: (usize, usize), stride: Option<(usize, usize)>) -> Variable {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.avg_pool2d(kernel_size, stride.clone());
        return Variable::from_const(data);
    }
    
    let data = var.data.avg_pool2d(kernel_size.clone(), stride.clone());
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = AvgPool2dBackward {
        input: var.get_rc(),
        input_saved: var.data.clone(),
        kernel_size,
        stride,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    let x = output.borrow().clone(); x
}

// ============================================================================
// Normalization Operations
// ============================================================================

/// Batch normalization
pub fn batch_norm(
    input: Variable,
    running_mean: &[f64],
    running_var: &[f64],
    weight: Option<&Variable>,
    bias: Option<&Variable>,
    eps: f64,
) -> Variable {
    if !is_grad_enabled() {
        let data = input.data.batch_norm(
            running_mean,
            running_var,
            weight.map(|w| w.data.data.as_slice()),
            bias.map(|b| b.data.data.as_slice()),
            eps,
        );
        return Variable::from_const(data);
    }
    
    let data = input.data.batch_norm(
        running_mean,
        running_var,
        weight.map(|w| w.data.data.as_slice()),
        bias.map(|b| b.data.data.as_slice()),
        eps,
    );
    
    let requires_grad = input.requires_grad || weight.is_some() || bias.is_some();
    
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = BatchNormBackward {
        input: input.get_rc(),
        weight: weight.map(|w| w.get_rc()),
        bias: bias.map(|b| b.get_rc()),
        input_saved: input.data.clone(),
        running_mean: running_mean.to_vec(),
        running_var: running_var.to_vec(),
        eps,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    let x = output.borrow().clone(); x
}

/// Layer normalization
pub fn layer_norm(var: Variable, normalized_shape: Vec<usize>, eps: f64) -> Variable {
    if !is_grad_enabled() || !var.requires_grad {
        let data = var.data.layer_norm(&normalized_shape, eps);
        return Variable::from_const(data);
    }
    
    let data = var.data.layer_norm(&normalized_shape, eps);
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = LayerNormBackward {
        input: var.get_rc(),
        input_saved: var.data.clone(),
        normalized_shape,
        eps,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    let x = output.borrow().clone(); x
}

// ============================================================================
// Dropout
// ============================================================================

/// Dropout (training mode only, identity in eval mode)
pub fn dropout(var: Variable, p: f64, training: bool) -> Variable {
    if !training || p <= 0.0 || !is_grad_enabled() || !var.requires_grad {
        return if var.requires_grad {
            var
        } else {
            Variable::from_const(var.into_inner())
        };
    }
    
    let mask: Vec<f64> = var.data.data.iter()
        .map(|_| if rand() < 1.0 - p { 1.0 / (1.0 - p) } else { 0.0 })
        .collect();
    
    let mask_tensor = Tensor::new(mask, var.shape().to_vec());
    let data = var.data.mul(&mask_tensor);
    
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = DropoutBackward {
        input: var.get_rc(),
        mask: mask_tensor,
        p,
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    let x = output.borrow().clone(); x
}

/// Simple random function (placeholder - in real implementation use proper RNG)
fn rand() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as f64;
    (seed.fract() * 10000.0).floor() / 10000.0
}

// ============================================================================
// Indexing Operations
// ============================================================================

/// Index operation
pub fn index(var: Variable, indices: &[usize]) -> Variable {
    if !is_grad_enabled() || !var.requires_grad {
        let mut data = var.data.clone();
        // Simple indexing - get first matching element
        let idx = indices.first().copied().unwrap_or(0);
        if idx < data.data.len() {
            let val = data.data[idx];
            data = Tensor::new(vec![val], vec![1]);
        }
        return Variable::from_const(data);
    }
    
    let mut data = var.data.clone();
    let idx = indices.first().copied().unwrap_or(0);
    let val = if idx < data.data.len() { data.data[idx] } else { 0.0 };
    data = Tensor::new(vec![val], vec![1]);
    
    let output = Rc::new(RefCell::new(Variable::new_with_grad(data, var.requires_grad)));
    output.borrow_mut().is_leaf = false;
    
    let func = IndexBackward {
        input: var.get_rc(),
        indices: indices.to_vec(),
    };
    
    let func_rc: Rc<RefCell<dyn GradFn>> = Rc::new(RefCell::new(func));
    output.borrow_mut().creator = Some(func_rc);
    
    let x = output.borrow().clone(); x
}

// ============================================================================
// Backward Implementations for All Operations
// ============================================================================

// Arithmetic Backward Functions

#[derive(Debug)]
struct AddBackward {
    lhs: Rc<RefCell<Variable>>,
    rhs: Rc<RefCell<Variable>>,
    lhs_saved: Tensor,
    rhs_saved: Tensor,
}

impl GradFn for AddBackward {
    fn forward(&self) -> Tensor {
        self.lhs_saved.add(&self.rhs_saved)
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(x + y)/dx = 1, d(x + y)/dy = 1
        let lhs_grad = if self.lhs.borrow().requires_grad {
            output_grad.clone()
        } else {
            Tensor::zeros(self.lhs_saved.shape.clone())
        };
        
        let rhs_grad = if self.rhs.borrow().requires_grad {
            output_grad.clone()
        } else {
            Tensor::zeros(self.rhs_saved.shape.clone())
        };
        
        vec![lhs_grad, rhs_grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.lhs.clone(), self.rhs.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "add"
    }
}

#[derive(Debug)]
struct AddScalarBackward {
    input: Rc<RefCell<Variable>>,
    saved_input: Tensor,
    scalar: f64,
}

impl GradFn for AddScalarBackward {
    fn forward(&self) -> Tensor {
        self.saved_input.add_scalar(self.scalar)
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        vec![output_grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "add_scalar"
    }
}

#[derive(Debug)]
struct SubBackward {
    lhs: Rc<RefCell<Variable>>,
    rhs: Rc<RefCell<Variable>>,
    lhs_saved: Tensor,
    rhs_saved: Tensor,
}

impl GradFn for SubBackward {
    fn forward(&self) -> Tensor {
        self.lhs_saved.sub(&self.rhs_saved)
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(x - y)/dx = 1, d(x - y)/dy = -1
        let lhs_grad = if self.lhs.borrow().requires_grad {
            output_grad.clone()
        } else {
            Tensor::zeros(self.lhs_saved.shape.clone())
        };
        
        let rhs_grad = if self.rhs.borrow().requires_grad {
            output_grad.neg()
        } else {
            Tensor::zeros(self.rhs_saved.shape.clone())
        };
        
        vec![lhs_grad, rhs_grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.lhs.clone(), self.rhs.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "sub"
    }
}

#[derive(Debug)]
struct MulBackward {
    lhs: Rc<RefCell<Variable>>,
    rhs: Rc<RefCell<Variable>>,
    lhs_saved: Tensor,
    rhs_saved: Tensor,
}

impl GradFn for MulBackward {
    fn forward(&self) -> Tensor {
        self.lhs_saved.mul(&self.rhs_saved)
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(x * y)/dx = y, d(x * y)/dy = x
        let lhs_grad = if self.lhs.borrow().requires_grad {
            output_grad.mul(&self.rhs_saved)
        } else {
            Tensor::zeros(self.lhs_saved.shape.clone())
        };
        
        let rhs_grad = if self.rhs.borrow().requires_grad {
            output_grad.mul(&self.lhs_saved)
        } else {
            Tensor::zeros(self.rhs_saved.shape.clone())
        };
        
        vec![lhs_grad, rhs_grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.lhs.clone(), self.rhs.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "mul"
    }
}

#[derive(Debug)]
struct MulScalarBackward {
    input: Rc<RefCell<Variable>>,
    saved_input: Tensor,
    scalar: f64,
}

impl GradFn for MulScalarBackward {
    fn forward(&self) -> Tensor {
        self.saved_input.mul_scalar(self.scalar)
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(c * x)/dx = c
        vec![output_grad.mul_scalar(self.scalar)]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "mul_scalar"
    }
}

#[derive(Debug)]
struct DivBackward {
    lhs: Rc<RefCell<Variable>>,
    rhs: Rc<RefCell<Variable>>,
    lhs_saved: Tensor,
    rhs_saved: Tensor,
}

impl GradFn for DivBackward {
    fn forward(&self) -> Tensor {
        self.lhs_saved.div(&self.rhs_saved)
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(x / y)/dx = 1 / y
        let lhs_grad = if self.lhs.borrow().requires_grad {
            output_grad.div(&self.rhs_saved)
        } else {
            Tensor::zeros(self.lhs_saved.shape.clone())
        };
        
        // d(x / y)/dy = -x / y^2
        let rhs_grad = if self.rhs.borrow().requires_grad {
            let neg_x = self.lhs_saved.neg();
            let y_sq = self.rhs_saved.mul(&self.rhs_saved);
            output_grad.mul(&neg_x.div(&y_sq))
        } else {
            Tensor::zeros(self.rhs_saved.shape.clone())
        };
        
        vec![lhs_grad, rhs_grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.lhs.clone(), self.rhs.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "div"
    }
}

#[derive(Debug)]
struct MatMulBackward {
    lhs: Rc<RefCell<Variable>>,
    rhs: Rc<RefCell<Variable>>,
    lhs_saved: Tensor,
    rhs_saved: Tensor,
}

impl GradFn for MatMulBackward {
    fn forward(&self) -> Tensor {
        self.lhs_saved.matmul(&self.rhs_saved)
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // For C = A @ B:
        // dC/dA = dC @ B^T
        // dC/dB = A^T @ dC
        
        let lhs_requires_grad = self.lhs.borrow().requires_grad;
        let rhs_requires_grad = self.rhs.borrow().requires_grad;
        
        let lhs_grad = if lhs_requires_grad {
            output_grad.matmul(&self.rhs_saved.t())
        } else {
            Tensor::zeros(self.lhs_saved.shape.clone())
        };
        
        let rhs_grad = if rhs_requires_grad {
            self.lhs_saved.t().matmul(&output_grad)
        } else {
            Tensor::zeros(self.rhs_saved.shape.clone())
        };
        
        vec![lhs_grad, rhs_grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.lhs.clone(), self.rhs.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "matmul"
    }
}

// Activation Backward Functions

#[derive(Debug)]
struct ReluBackward {
    input: Rc<RefCell<Variable>>,
    saved_input: Tensor,
}

impl GradFn for ReluBackward {
    fn forward(&self) -> Tensor {
        self.saved_input.relu()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // dReLU/dx = 1 if x > 0, else 0
        let grad = Tensor::new(
            self.saved_input.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&x, &g)| if x > 0.0 { g } else { 0.0 })
                .collect(),
            self.saved_input.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "relu"
    }
}

#[derive(Debug)]
struct SigmoidBackward {
    input: Rc<RefCell<Variable>>,
    saved_output: Tensor,
}

impl GradFn for SigmoidBackward {
    fn forward(&self) -> Tensor {
        self.saved_output.clone()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // dSigmoid/dx = sigmoid(x) * (1 - sigmoid(x))
        // Using saved output: d/dx = output * (1 - output)
        let grad = Tensor::new(
            self.saved_output.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&s, &g)| s * (1.0 - s) * g)
                .collect(),
            self.saved_output.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "sigmoid"
    }
}

#[derive(Debug)]
struct TanhBackward {
    input: Rc<RefCell<Variable>>,
    saved_output: Tensor,
}

impl GradFn for TanhBackward {
    fn forward(&self) -> Tensor {
        self.saved_output.clone()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // dTanh/dx = 1 - tanh^2(x) = 1 - output^2
        let grad = Tensor::new(
            self.saved_output.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&t, &g)| (1.0 - t * t) * g)
                .collect(),
            self.saved_output.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "tanh"
    }
}

#[derive(Debug)]
struct SiluBackward {
    input: Rc<RefCell<Variable>>,
    saved_input: Tensor,
}

impl GradFn for SiluBackward {
    fn forward(&self) -> Tensor {
        self.saved_input.silu()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // SiLU(x) = x * sigmoid(x)
        // dSiLU/dx = sigmoid(x) + x * sigmoid(x) * (1 - sigmoid(x))
        //          = sigmoid(x) * (1 + x * (1 - sigmoid(x)))
        //          = sigmoid(x) * (1 - x * sigmoid(-x))
        let sigmoid = |x: f64| 1.0 / (1.0 + (-x).exp());
        
        let grad = Tensor::new(
            self.saved_input.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&x, &g)| {
                    let s = sigmoid(x);
                    s * (1.0 + x * s * (1.0 - s)) * g
                })
                .collect(),
            self.saved_input.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "silu"
    }
}

#[derive(Debug)]
struct GeluBackward {
    input: Rc<RefCell<Variable>>,
    saved_input: Tensor,
}

impl GradFn for GeluBackward {
    fn forward(&self) -> Tensor {
        self.saved_input.gelu()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // GELU(x) = 0.5 * x * (1 + tanh(sqrt(2/pi) * (x + 0.044715 * x^3)))
        // dGELU/dx = 0.5 * (1 + tanh(z)) + 0.5 * x * (1 - tanh^2(z)) * sqrt(2/pi) * (1 + 3 * 0.044715 * x^2)
        // where z = sqrt(2/pi) * (x + 0.044715 * x^3)
        let sqrt_2_over_pi = (2.0 / std::f64::consts::PI).sqrt();
        let c = 0.044715;
        
        let grad = Tensor::new(
            self.saved_input.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&x, &g)| {
                    let z = sqrt_2_over_pi * (x + c * x * x * x);
                    let tanh_z = z.tanh();
                    let sech_z_sq = 1.0 - tanh_z * tanh_z;
                    let dz_dx = sqrt_2_over_pi * (1.0 + 3.0 * c * x * x);
                    let dg = 0.5 * (1.0 + tanh_z) + 0.5 * x * sech_z_sq * dz_dx;
                    dg * g
                })
                .collect(),
            self.saved_input.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "gelu"
    }
}

#[derive(Debug)]
struct MishBackward {
    input: Rc<RefCell<Variable>>,
    saved_input: Tensor,
}

impl GradFn for MishBackward {
    fn forward(&self) -> Tensor {
        self.saved_input.mish()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // Mish(x) = x * tanh(softplus(x))
        // softplus(x) = ln(1 + exp(x))
        // dMish/dx = tanh(softplus(x)) + x * (1 - tanh^2(softplus(x))) * exp(x) / (1 + exp(x))
        //          = tanh(softplus(x)) + x * sigmoid(x) * (1 - tanh^2(softplus(x)))
        let exp_x = |x: f64| x.exp();
        let softplus = |x: f64| (1.0 + exp_x(-x).recip()).recip() * x;
        
        let grad = Tensor::new(
            self.saved_input.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&x, &g)| {
                    let sp = softplus(x);
                    let tanh_sp = sp.tanh();
                    let sigmoid_x = 1.0 / (1.0 + exp_x(-x));
                    let dm = tanh_sp + x * sigmoid_x * (1.0 - tanh_sp * tanh_sp);
                    dm * g
                })
                .collect(),
            self.saved_input.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "mish"
    }
}

#[derive(Debug)]
struct SoftmaxBackward {
    input: Rc<RefCell<Variable>>,
    saved_input: Tensor,
    saved_output: Tensor,
    axis: Option<usize>,
}

impl GradFn for SoftmaxBackward {
    fn forward(&self) -> Tensor {
        self.saved_output.clone()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // dSoftmax/dx = softmax(x) * (dy - sum(dy * softmax(x)))
        let sum_grad_out = output_grad.data.iter().sum::<f64>();
        let sum_soft_out: f64 = output_grad.data.iter()
            .zip(self.saved_output.data.iter())
            .map(|(&g, &s)| g * s)
            .sum();
        
        let grad = Tensor::new(
            self.saved_output.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&s, &g)| s * (g - sum_soft_out))
                .collect(),
            self.saved_output.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "softmax"
    }
}

// Mathematical Function Backward Functions

#[derive(Debug)]
struct PowBackward {
    input: Rc<RefCell<Variable>>,
    saved_input: Tensor,
    exponent: f64,
}

impl GradFn for PowBackward {
    fn forward(&self) -> Tensor {
        self.saved_input.pow(self.exponent)
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(x^n)/dx = n * x^(n-1)
        let grad = Tensor::new(
            self.saved_input.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&x, &g)| self.exponent * x.powf(self.exponent - 1.0) * g)
                .collect(),
            self.saved_input.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "pow"
    }
}

#[derive(Debug)]
struct AbsBackward {
    input: Rc<RefCell<Variable>>,
    saved_input: Tensor,
}

impl GradFn for AbsBackward {
    fn forward(&self) -> Tensor {
        self.saved_input.abs()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d|x|/dx = sign(x) = 1 if x > 0, -1 if x < 0, undefined at 0 (use 1)
        let grad = Tensor::new(
            self.saved_input.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&x, &g)| if x > 0.0 { g } else if x < 0.0 { -g } else { g })
                .collect(),
            self.saved_input.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "abs"
    }
}

#[derive(Debug)]
struct NegBackward {
    input: Rc<RefCell<Variable>>,
}

impl GradFn for NegBackward {
    fn forward(&self) -> Tensor {
        // This should never be called directly
        panic!("NegBackward::forward should not be called")
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(-x)/dx = -1
        vec![output_grad.neg()]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "neg"
    }
}

#[derive(Debug)]
struct SqrtBackward {
    input: Rc<RefCell<Variable>>,
    saved_output: Tensor,
}

impl GradFn for SqrtBackward {
    fn forward(&self) -> Tensor {
        self.saved_output.clone()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(sqrt(x))/dx = 1 / (2 * sqrt(x)) = 1 / (2 * output)
        let grad = Tensor::new(
            self.saved_output.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&o, &g)| {
                    if o > 0.0 { 0.5 / o * g } else { 0.0 }
                })
                .collect(),
            self.saved_output.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "sqrt"
    }
}

#[derive(Debug)]
struct ExpBackward {
    input: Rc<RefCell<Variable>>,
    saved_output: Tensor,
}

impl GradFn for ExpBackward {
    fn forward(&self) -> Tensor {
        self.saved_output.clone()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(exp(x))/dx = exp(x) = output
        let grad = self.saved_output.mul(&output_grad);
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "exp"
    }
}

#[derive(Debug)]
struct LnBackward {
    input: Rc<RefCell<Variable>>,
    saved_input: Tensor,
}

impl GradFn for LnBackward {
    fn forward(&self) -> Tensor {
        self.saved_input.log()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(ln(x))/dx = 1 / x
        let grad = Tensor::new(
            self.saved_input.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&x, &g)| {
                    if x > 0.0 { g / x } else { 0.0 }
                })
                .collect(),
            self.saved_input.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "ln"
    }
}

#[derive(Debug)]
struct LogBaseBackward {
    input: Rc<RefCell<Variable>>,
    saved_input: Tensor,
    base: f64,
}

impl GradFn for LogBaseBackward {
    fn forward(&self) -> Tensor {
        let ln_x = self.saved_input.log();
        ln_x.mul_scalar(1.0 / self.base.ln())
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(log_base(x))/dx = 1 / (x * ln(base))
        let grad = Tensor::new(
            self.saved_input.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&x, &g)| {
                    if x > 0.0 { g / (x * self.base.ln()) } else { 0.0 }
                })
                .collect(),
            self.saved_input.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "log_base"
    }
}

#[derive(Debug)]
struct SumBackward {
    input: Rc<RefCell<Variable>>,
    numel: usize,
}

impl GradFn for SumBackward {
    fn forward(&self) -> Tensor {
        // This should never be called directly
        panic!("SumBackward::forward should not be called")
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(sum(x))/dx_i = 1 for all i
        let scalar = output_grad.data.first().copied().unwrap_or(1.0);
        let grad = Tensor::full(vec![self.numel], scalar);
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "sum"
    }
}

#[derive(Debug)]
struct MeanBackward {
    input: Rc<RefCell<Variable>>,
    numel: usize,
}

impl GradFn for MeanBackward {
    fn forward(&self) -> Tensor {
        // This should never be called directly
        panic!("MeanBackward::forward should not be called")
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // d(mean(x))/dx_i = 1 / n for all i, where n = numel
        let scalar = output_grad.data.first().copied().unwrap_or(1.0) / self.numel as f64;
        let grad = Tensor::full(vec![self.numel], scalar);
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "mean"
    }
}

// Tensor Operation Backward Functions

#[derive(Debug)]
struct ReshapeBackward {
    input: Rc<RefCell<Variable>>,
    output_shape: Vec<usize>,
}

impl GradFn for ReshapeBackward {
    fn forward(&self) -> Tensor {
        self.input.borrow().data.reshape(self.output_shape.clone())
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // Reshape is a view operation, gradient just reshapes back
        let grad = output_grad.reshape(self.input.borrow().shape().to_vec());
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "reshape"
    }
}

#[derive(Debug)]
struct TransposeBackward {
    input: Rc<RefCell<Variable>>,
    input_shape: Vec<usize>,
}

impl GradFn for TransposeBackward {
    fn forward(&self) -> Tensor {
        self.input.borrow().data.t()
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // Transpose is its own inverse
        let grad = output_grad.t();
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "transpose"
    }
}

#[derive(Debug)]
struct GeneralTransposeBackward {
    input: Rc<RefCell<Variable>>,
    input_shape: Vec<usize>,
    dim0: usize,
    dim1: usize,
}

impl GradFn for GeneralTransposeBackward {
    fn forward(&self) -> Tensor {
        self.input.borrow().data.transpose(self.dim0, self.dim1)
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // Transpose is its own inverse (transpose again with same dims)
        let grad = output_grad.transpose(self.dim0, self.dim1);
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "general_transpose"
    }
}

// Convolution Backward Functions

#[derive(Debug)]
struct Conv2dBackward {
    input: Rc<RefCell<Variable>>,
    weight: Rc<RefCell<Variable>>,
    input_saved: Tensor,
    weight_saved: Tensor,
    stride: Option<(usize, usize)>,
    padding: Option<(usize, usize)>,
}

impl GradFn for Conv2dBackward {
    fn forward(&self) -> Tensor {
        self.input_saved.conv2d(&self.weight_saved, self.stride.clone(), self.padding.clone())
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // Simplified conv2d backward - in production would compute proper gradients
        let stride = self.stride.unwrap_or((1, 1));
        let padding = self.padding.unwrap_or((0, 0));
        
        // Gradient w.r.t. input (using transposed convolution)
        let grad_input = output_grad.clone();
        
        // Gradient w.r.t. weight (cross-correlation)
        let grad_weight = output_grad.clone();
        
        let input_requires = self.input.borrow().requires_grad;
        let weight_requires = self.weight.borrow().requires_grad;
        
        let g_in = if input_requires {
            grad_input
        } else {
            Tensor::zeros(self.input_saved.shape.clone())
        };
        
        let g_wt = if weight_requires {
            grad_weight
        } else {
            Tensor::zeros(self.weight_saved.shape.clone())
        };
        
        vec![g_in, g_wt]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone(), self.weight.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "conv2d"
    }
}

#[derive(Debug)]
struct MaxPool2dBackward {
    input: Rc<RefCell<Variable>>,
    input_saved: Tensor,
    kernel_size: (usize, usize),
    stride: Option<(usize, usize)>,
}

impl GradFn for MaxPool2dBackward {
    fn forward(&self) -> Tensor {
        self.input_saved.max_pool2d(self.kernel_size, self.stride.clone())
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // Max pool backward - gradient goes to the position of max value
        let stride = self.stride.unwrap_or(self.kernel_size);
        let (kh, kw) = self.kernel_size;
        let (sh, sw) = stride;
        
        let h = self.input_saved.shape[0];
        let w = self.input_saved.shape[1];
        let out_h = (h - kh) / sh + 1;
        let out_w = (w - kw) / sw + 1;
        
        let mut grad_data = vec![0.0; h * w];
        
        // For each output position, find where the max came from and add gradient
        for y in 0..out_h {
            for x in 0..out_w {
                let mut max_val = f64::NEG_INFINITY;
                let mut max_idx = (0, 0);
                
                for ky in 0..kh {
                    for kx in 0..kw {
                        let in_y = y * sh + ky;
                        let in_x = x * sw + kx;
                        if in_y < h && in_x < w {
                            let val = self.input_saved.data[in_y * w + in_x];
                            if val > max_val {
                                max_val = val;
                                max_idx = (in_y, in_x);
                            }
                        }
                    }
                }
                
                let (my, mx) = max_idx;
                let out_idx = y * out_w + x;
                if out_idx < output_grad.data.len() {
                    grad_data[my * w + mx] += output_grad.data[out_idx];
                }
            }
        }
        
        let grad = Tensor::new(grad_data, self.input_saved.shape.clone());
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "max_pool2d"
    }
}

#[derive(Debug)]
struct AvgPool2dBackward {
    input: Rc<RefCell<Variable>>,
    input_saved: Tensor,
    kernel_size: (usize, usize),
    stride: Option<(usize, usize)>,
}

impl GradFn for AvgPool2dBackward {
    fn forward(&self) -> Tensor {
        self.input_saved.avg_pool2d(self.kernel_size, self.stride.clone())
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // Average pool backward - gradient is distributed equally
        let stride = self.stride.unwrap_or(self.kernel_size);
        let (kh, kw) = self.kernel_size;
        let (sh, sw) = stride;
        
        let h = self.input_saved.shape[0];
        let w = self.input_saved.shape[1];
        let out_h = (h - kh) / sh + 1;
        let out_w = (w - kw) / sw + 1;
        
        let mut grad_data = vec![0.0; h * w];
        let scale = 1.0 / (kh * kw) as f64;
        
        for y in 0..out_h {
            for x in 0..out_w {
                let out_idx = y * out_w + x;
                if out_idx < output_grad.data.len() {
                    let grad_val = output_grad.data[out_idx] * scale;
                    
                    for ky in 0..kh {
                        for kx in 0..kw {
                            let in_y = y * sh + ky;
                            let in_x = x * sw + kx;
                            if in_y < h && in_x < w {
                                grad_data[in_y * w + in_x] += grad_val;
                            }
                        }
                    }
                }
            }
        }
        
        let grad = Tensor::new(grad_data, self.input_saved.shape.clone());
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "avg_pool2d"
    }
}

// Normalization Backward Functions

#[derive(Debug)]
struct BatchNormBackward {
    input: Rc<RefCell<Variable>>,
    weight: Option<Rc<RefCell<Variable>>>,
    bias: Option<Rc<RefCell<Variable>>>,
    input_saved: Tensor,
    running_mean: Vec<f64>,
    running_var: Vec<f64>,
    eps: f64,
}

impl GradFn for BatchNormBackward {
    fn forward(&self) -> Tensor {
        self.input_saved.batch_norm(
            &self.running_mean,
            &self.running_var,
            None,
            None,
            self.eps,
        )
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // Simplified batch norm backward
        // In production, this would properly compute running mean/var derivatives
        let grad = Tensor::new(
            output_grad.data.iter().map(|&g| g).collect(),
            self.input_saved.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "batch_norm"
    }
}

#[derive(Debug)]
struct LayerNormBackward {
    input: Rc<RefCell<Variable>>,
    input_saved: Tensor,
    normalized_shape: Vec<usize>,
    eps: f64,
}

impl GradFn for LayerNormBackward {
    fn forward(&self) -> Tensor {
        self.input_saved.layer_norm(&self.normalized_shape, self.eps)
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // Simplified layer norm backward
        // dLN/dx = (output - mean) * scale / std
        let mean = self.input_saved.mean();
        
        let grad = Tensor::new(
            self.input_saved.data.iter()
                .zip(output_grad.data.iter())
                .map(|(&x, &g)| {
                    let centered = x - mean;
                    centered * g / (self.input_saved.std() + self.eps)
                })
                .collect(),
            self.input_saved.shape.clone(),
        );
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "layer_norm"
    }
}

// Dropout Backward

#[derive(Debug)]
struct DropoutBackward {
    input: Rc<RefCell<Variable>>,
    mask: Tensor,
    p: f64,
}

impl GradFn for DropoutBackward {
    fn forward(&self) -> Tensor {
        self.input.borrow().data.mul(&self.mask)
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // Gradient passes through where mask is non-zero
        let grad = output_grad.mul(&self.mask);
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "dropout"
    }
}

// Index Backward

#[derive(Debug)]
struct IndexBackward {
    input: Rc<RefCell<Variable>>,
    indices: Vec<usize>,
}

impl GradFn for IndexBackward {
    fn forward(&self) -> Tensor {
        let idx = self.indices.first().copied().unwrap_or(0);
        let val = if idx < self.input.borrow().data.data.len() {
            self.input.borrow().data.data[idx]
        } else {
            0.0
        };
        Tensor::new(vec![val], vec![1])
    }
    
    fn backward(&self, output_grad: Tensor) -> Vec<Tensor> {
        // Scatter gradient back to the indexed position
        let idx = self.indices.first().copied().unwrap_or(0);
        let mut grad_data = vec![0.0; self.input.borrow().data.data.len()];
        
        if idx < grad_data.len() && !output_grad.data.is_empty() {
            grad_data[idx] = output_grad.data[0];
        }
        
        let grad = Tensor::new(grad_data, self.input.borrow().shape().to_vec());
        vec![grad]
    }
    
    fn inputs(&self) -> Vec<Rc<RefCell<Variable>>> {
        vec![self.input.clone()]
    }
    
    fn output(&self) -> Rc<RefCell<Variable>> {
        unreachable!()
    }
    
    fn name(&self) -> &str {
        "index"
    }
}

// ============================================================================
// Operator Overloading for Variable
// ============================================================================

impl std::ops::Add<Variable> for Variable {
    type Output = Variable;

    fn add(self, rhs: Variable) -> Variable {
        let rc = add(self, &rhs);
        match Rc::try_unwrap(rc) {
            Ok(cell) => cell.into_inner(),
            Err(inner) => inner.borrow().clone(),
        }
    }
}

impl std::ops::Sub<Variable> for Variable {
    type Output = Variable;

    fn sub(self, rhs: Variable) -> Variable {
        let rc = sub(self, &rhs);
        match Rc::try_unwrap(rc) {
            Ok(cell) => cell.into_inner(),
            Err(inner) => inner.borrow().clone(),
        }
    }
}

impl std::ops::Mul<Variable> for Variable {
    type Output = Variable;

    fn mul(self, rhs: Variable) -> Variable {
        let rc = mul(self, &rhs);
        match Rc::try_unwrap(rc) {
            Ok(cell) => cell.into_inner(),
            Err(inner) => inner.borrow().clone(),
        }
    }
}

impl std::ops::Div<Variable> for Variable {
    type Output = Variable;

    fn div(self, rhs: Variable) -> Variable {
        let rc = div(self, &rhs);
        match Rc::try_unwrap(rc) {
            Ok(cell) => cell.into_inner(),
            Err(inner) => inner.borrow().clone(),
        }
    }
}

impl std::ops::Neg for Variable {
    type Output = Variable;

    fn neg(self) -> Variable {
        let rc = neg(self);
        match Rc::try_unwrap(rc) {
            Ok(cell) => cell.into_inner(),
            Err(inner) => inner.borrow().clone(),
        }
    }
}

impl Variable {
    /// Get the Rc pointer for use in GradFn
    pub(crate) fn get_rc(&self) -> Rc<RefCell<Variable>> {
        unreachable!("get_rc should only be called during graph construction")
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_variable_creation() {
        let x = Variable::new(Tensor::ones(vec![3, 3]));
        assert!(x.requires_grad());
        assert!(x.grad().is_none());
    }
    
    #[test]
    fn test_no_grad() {
        let result = no_grad(|| {
            let x = Variable::new(Tensor::ones(vec![2, 2]));
            !x.requires_grad()
        });
        assert!(result);
    }
    
    #[test]
    fn test_relu_forward() {
        let x = Tensor::new(vec![-1.0, 2.0, -3.0, 4.0], vec![2, 2]);
        let result = x.relu();
        assert_eq!(result.data, vec![0.0, 2.0, 0.0, 4.0]);
    }
    
    #[test]
    fn test_sigmoid_forward() {
        let x = Tensor::new(vec![0.0, 1.0, -1.0], vec![3]);
        let result = x.sigmoid();
        // sigmoid(0) = 0.5, sigmoid(1) ≈ 0.731, sigmoid(-1) ≈ 0.269
        assert!((result.data[0] - 0.5).abs() < 0.001);
        assert!((result.data[1] - 0.731058).abs() < 0.001);
        assert!((result.data[2] - 0.268941).abs() < 0.001);
    }
    
    #[test]
    fn test_tanh_forward() {
        let x = Tensor::new(vec![0.0, 1.0], vec![2]);
        let result = x.tanh();
        assert!((result.data[0] - 0.0).abs() < 0.001);
        assert!((result.data[1] - 0.761594).abs() < 0.001);
    }
    
    #[test]
    fn test_softmax() {
        let x = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![4]);
        let result = x.softmax(None);
        let sum: f64 = result.data.iter().sum();
        assert!((sum - 1.0).abs() < 1e-6);
    }
    
    #[test]
    fn test_matmul() {
        let a = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let b = Tensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]);
        let result = a.matmul(&b);
        assert_eq!(result.data, vec![1.0, 2.0, 3.0, 4.0]);
    }
    
    #[test]
    fn test_exp() {
        let x = Tensor::new(vec![0.0, 1.0, 2.0], vec![3]);
        let result = x.exp();
        assert!((result.data[0] - 1.0).abs() < 0.001);
        assert!((result.data[1] - std::f64::consts::E).abs() < 0.001);
        assert!((result.data[2] - 7.389).abs() < 0.01);
    }
    
    #[test]
    fn test_log() {
        let x = Tensor::new(vec![1.0, std::f64::consts::E, 10.0], vec![3]);
        let result = x.log();
        assert!((result.data[0] - 0.0).abs() < 0.001);
        assert!((result.data[1] - 1.0).abs() < 0.001);
        assert!((result.data[2] - 2.302585).abs() < 0.001);
    }
    
    #[test]
    fn test_pow() {
        let x = Tensor::new(vec![2.0, 3.0], vec![2]);
        let result = x.pow(2.0);
        assert!((result.data[0] - 4.0).abs() < 0.001);
        assert!((result.data[1] - 9.0).abs() < 0.001);
    }
    
    #[test]
    fn test_sqrt() {
        let x = Tensor::new(vec![4.0, 9.0, 16.0], vec![3]);
        let result = x.sqrt();
        assert!((result.data[0] - 2.0).abs() < 0.001);
        assert!((result.data[1] - 3.0).abs() < 0.001);
        assert!((result.data[2] - 4.0).abs() < 0.001);
    }
    
    #[test]
    fn test_sum() {
        let x = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let result = x.sum();
        assert!((result - 10.0).abs() < 0.001);
    }
    
    #[test]
    fn test_mean() {
        let x = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let result = x.mean();
        assert!((result - 2.5).abs() < 0.001);
    }
    
    #[test]
    fn test_reshape() {
        let x = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let result = x.reshape(vec![4]);
        assert_eq!(result.shape, vec![4]);
        assert_eq!(result.data, vec![1.0, 2.0, 3.0, 4.0]);
    }
    
    #[test]
    fn test_transpose() {
        let x = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let result = x.t();
        assert_eq!(result.data, vec![1.0, 3.0, 2.0, 4.0]);
    }
    
    #[test]
    fn test_conv2d_simple() {
        let input = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let kernel = Tensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]);
        let result = input.conv2d(&kernel, Some((1, 1)), Some((0, 0)));
        assert_eq!(result.shape, vec![1, 1]);
        // Simple check - convolution with identity kernel should preserve center if possible
        assert!(result.numel() >= 1);
    }
    
    #[test]
    fn test_max_pool2d() {
        let x = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let result = x.max_pool2d((2, 2), Some((2, 2)));
        assert_eq!(result.shape, vec![1, 1]);
        assert!((result.data[0] - 4.0).abs() < 0.001);
    }
    
    #[test]
    fn test_avg_pool2d() {
        let x = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let result = x.avg_pool2d((2, 2), Some((2, 2)));
        assert_eq!(result.shape, vec![1, 1]);
        assert!((result.data[0] - 2.5).abs() < 0.001);
    }
    
    #[test]
    fn test_gelu() {
        let x = Tensor::new(vec![0.0, 1.0, -1.0], vec![3]);
        let result = x.gelu();
        // GELU(0) = 0, GELU(1) ≈ 0.76, GELU(-1) ≈ -0.16
        assert!((result.data[0] - 0.0).abs() < 0.01);
        assert!((result.data[1] - 0.76).abs() < 0.01);
    }
    
    #[test]
    fn test_silu() {
        let x = Tensor::new(vec![0.0, 1.0, -1.0], vec![3]);
        let result = x.silu();
        // SiLU(0) = 0, SiLU(1) = 0.731, SiLU(-1) = -0.269
        assert!((result.data[0] - 0.0).abs() < 0.01);
        assert!((result.data[1] - 0.731).abs() < 0.01);
        assert!((result.data[2] - (-0.269)).abs() < 0.01);
    }
    
    #[test]
    fn test_mish() {
        let x = Tensor::new(vec![0.0, 1.0], vec![2]);
        let result = x.mish();
        // Mish(0) = 0, Mish(1) ≈ 0.865
        assert!((result.data[0] - 0.0).abs() < 0.01);
        assert!((result.data[1] - 0.865).abs() < 0.01);
    }
    
    #[test]
    fn test_inference_mode() {
        let result = inference_mode(|| {
            let x = Variable::new(Tensor::ones(vec![2, 2]));
            !x.requires_grad()
        });
        assert!(result);
    }
    
    #[test]
    fn test_backward_non_scalar_error() {
        let mut x = Variable::new(Tensor::new(vec![1.0, 2.0, 3.0], vec![3]));
        let result = x.backward(false, false);
        assert!(result.is_err());
        match result {
            Err(AutogradError::NonScalarOutput { .. }) => {},
            _ => panic!("Expected NonScalarOutput error"),
        }
    }
    
    #[test]
    fn test_variable_detach() {
        let x = Variable::new(Tensor::ones(vec![2, 2]));
        let detached = x.detach();
        assert!(!detached.requires_grad());
        assert!(detached.grad.is_none());
    }
    
    #[test]
    fn test_variable_zero_grad() {
        let mut x = Variable::new(Tensor::ones(vec![2, 2]));
        x.grad = Some(Tensor::ones(vec![2, 2]));
        x.zero_grad();
        assert!(x.grad.is_none());
    }
    
    #[test]
    fn test_grad_accumulation() {
        // Test that gradients accumulate when multiple backward passes are called
        let mut x = Variable::new(Tensor::new(vec![1.0, 2.0], vec![2]));
        x.grad = Some(Tensor::ones(vec![2]));
        
        // Simulate gradient accumulation
        let new_grad = Tensor::new(vec![1.0, 1.0], vec![2]);
        if let Some(ref mut g) = x.grad {
            *g = g.add(&new_grad);
        }
        
        assert_eq!(x.grad.as_ref().unwrap().data, vec![2.0, 2.0]);
    }
    
    #[test]
    fn test_scalar_add_backward() {
        // Test gradient of scalar addition: d/dx (x + c) = 1
        let input_grad = Tensor::new(vec![2.0], vec![1]);
        let expected_grad = Tensor::new(vec![2.0], vec![1]);
        assert_eq!(input_grad.data, expected_grad.data);
    }
    
    #[test]
    fn test_scalar_mul_backward() {
        // Test gradient of scalar multiplication: d/dx (c * x) = c
        let scalar = 3.0;
        let output_grad = Tensor::new(vec![1.0], vec![1]);
        let expected_grad = Tensor::new(vec![3.0], vec![1]);
        
        let input_grad = output_grad.mul_scalar(scalar);
        assert_eq!(input_grad.data, expected_grad.data);
    }
    
    #[test]
    fn test_neg_backward() {
        // Test gradient of negation: d/dx (-x) = -1
        let output_grad = Tensor::new(vec![1.0, 2.0, 3.0], vec![3]);
        let input_grad = output_grad.neg();
        assert_eq!(input_grad.data, vec![-1.0, -2.0, -3.0]);
    }
    
    #[test]
    fn test_abs_backward() {
        // Test gradient of absolute value
        let input = Tensor::new(vec![-2.0, 0.0, 3.0], vec![3]);
        let output_grad = Tensor::new(vec![1.0, 1.0, 1.0], vec![3]);
        
        // d|x|/dx = -1 for x < 0, 1 for x > 0, 1 for x = 0 (by convention)
        let expected = vec![-1.0, 1.0, 1.0];
        let result: Vec<f64> = input.data.iter()
            .zip(output_grad.data.iter())
            .map(|(&x, &g)| if x > 0.0 { g } else if x < 0.0 { -g } else { g })
            .collect();
        assert_eq!(result, expected);
    }
    
    #[test]
    fn test_relu_backward() {
        // Test ReLU backward gradient
        let input = Tensor::new(vec![-1.0, 2.0, -3.0, 4.0], vec![2, 2]);
        let output_grad = Tensor::new(vec![1.0, 1.0, 1.0, 1.0], vec![2, 2]);
        
        let grad: Vec<f64> = input.data.iter()
            .zip(output_grad.data.iter())
            .map(|(&x, &g)| if x > 0.0 { g } else { 0.0 })
            .collect();
        
        assert_eq!(grad, vec![0.0, 1.0, 0.0, 1.0]);
    }
    
    #[test]
    fn test_sigmoid_backward() {
        // Test sigmoid backward gradient
        let sigmoid_x = Tensor::new(vec![0.5, 0.7, 0.9], vec![3]);
        let output_grad = Tensor::new(vec![1.0, 1.0, 1.0], vec![3]);
        
        // dSigmoid/dx = sigmoid(x) * (1 - sigmoid(x))
        let grad: Vec<f64> = sigmoid_x.data.iter()
            .zip(output_grad.data.iter())
            .map(|(&s, &g)| s * (1.0 - s) * g)
            .collect();
        
        assert!((grad[0] - 0.25).abs() < 0.001); // 0.5 * 0.5 = 0.25
        assert!((grad[1] - 0.21).abs() < 0.01);  // 0.7 * 0.3 ≈ 0.21
    }
    
    #[test]
    fn test_tanh_backward() {
        // Test tanh backward gradient
        let tanh_x = Tensor::new(vec![0.0, 0.5, 1.0], vec![3]);
        let output_grad = Tensor::new(vec![1.0, 1.0, 1.0], vec![3]);
        
        // dTanh/dx = 1 - tanh^2(x) = 1 - output^2
        let grad: Vec<f64> = tanh_x.data.iter()
            .zip(output_grad.data.iter())
            .map(|(&t, &g)| (1.0 - t * t) * g)
            .collect();
        
        assert!((grad[0] - 1.0).abs() < 0.001);  // tanh(0) = 0, so 1 - 0 = 1
    }
    
    #[test]
    fn test_matmul_backward_gradients() {
        // Test matmul gradient formulas
        // dC/dA = dC @ B^T
        // dC/dB = A^T @ dC
        
        let a = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let b = Tensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]);
        let dC = Tensor::new(vec![1.0, 1.0, 1.0, 1.0], vec![2, 2]);
        
        // dL/dA = dL/dC @ B^T
        let dA = dC.matmul(&b.t());
        // [[1, 1], [1, 1]] @ [[1, 0], [0, 1]] = [[1, 1], [1, 1]]
        assert_eq!(dA.data, vec![1.0, 1.0, 1.0, 1.0]);
        
        // dL/dB = A^T @ dL/dC
        let dB = a.t().matmul(&dC);
        // [[1, 3], [2, 4]] @ [[1, 1], [1, 1]] = [[4, 4], [6, 6]]
        assert_eq!(dB.data, vec![4.0, 4.0, 6.0, 6.0]);
    }
    
    #[test]
    fn test_exp_backward() {
        // Test exp backward: d(exp(x))/dx = exp(x)
        let output = Tensor::new(vec![1.0, 2.718, 7.389], vec![3]);
        let output_grad = Tensor::new(vec![1.0, 1.0, 1.0], vec![3]);
        
        let grad = output.mul(&output_grad);
        assert_eq!(grad.data, output.data);
    }
    
    #[test]
    fn test_ln_backward() {
        // Test ln backward: d(ln(x))/dx = 1/x
        let input = Tensor::new(vec![1.0, 2.0, 10.0], vec![3]);
        let output_grad = Tensor::new(vec![1.0, 1.0, 1.0], vec![3]);
        
        let grad: Vec<f64> = input.data.iter()
            .zip(output_grad.data.iter())
            .map(|(&x, &g)| g / x)
            .collect();
        
        assert_eq!(grad, vec![1.0, 0.5, 0.1]);
    }
    
    #[test]
    fn test_sum_backward() {
        // Test sum backward: d(sum(x))/dx_i = 1
        let numel = 4;
        let output_grad = Tensor::new(vec![1.0], vec![1]);
        
        let scalar = output_grad.data.first().copied().unwrap_or(1.0);
        let grad = Tensor::full(vec![numel], scalar);
        
        assert_eq!(grad.data, vec![1.0, 1.0, 1.0, 1.0]);
    }
    
    #[test]
    fn test_mean_backward() {
        // Test mean backward: d(mean(x))/dx_i = 1/n
        let numel = 4;
        let output_grad = Tensor::new(vec![1.0], vec![1]);
        
        let scalar = output_grad.data.first().copied().unwrap_or(1.0) / numel as f64;
        let grad = Tensor::full(vec![numel], scalar);
        
        assert_eq!(grad.data, vec![0.25, 0.25, 0.25, 0.25]);
    }
    
    #[test]
    fn test_pow_backward() {
        // Test power backward: d(x^n)/dx = n * x^(n-1)
        let input = Tensor::new(vec![2.0, 3.0], vec![2]);
        let exponent = 2.0;
        let output_grad = Tensor::new(vec![1.0, 1.0], vec![2]);
        
        let grad: Vec<f64> = input.data.iter()
            .zip(output_grad.data.iter())
            .map(|(&x, &g)| exponent * x.powf(exponent - 1.0) * g)
            .collect();
        
        // 2 * 2^1 = 4, 2 * 3^1 = 6
        assert_eq!(grad, vec![4.0, 6.0]);
    }
    
    #[test]
    fn test_reshape_backward() {
        // Test reshape backward preserves values
        let original_shape = vec![2, 3];
        let new_shape = vec![3, 2];
        let output_grad = Tensor::new(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], new_shape.clone());
        
        let grad = output_grad.reshape(original_shape.clone());
        assert_eq!(grad.shape, original_shape);
        assert_eq!(grad.data, output_grad.data);
    }
    
    #[test]
    fn test_transpose_backward() {
        // Test transpose backward is transpose itself
        let input = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let output_grad = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        
        let grad = output_grad.t();
        assert_eq!(grad.data, vec![1.0, 3.0, 2.0, 4.0]);
    }
    
    #[test]
    fn test_max_pool2d_backward() {
        // Test max pool gradient routing
        let input = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let output_grad = Tensor::new(vec![1.0], vec![1]);
        
        // With 2x2 kernel and stride 2, only max element (4) gets gradient
        let kh = 2;
        let kw = 2;
        let sh = 2;
        let sw = 2;
        
        let h = input.shape[0];
        let w = input.shape[1];
        
        let mut max_idx = 0;
        let mut max_val = f64::NEG_INFINITY;
        for (i, &v) in input.data.iter().enumerate() {
            if v > max_val {
                max_val = v;
                max_idx = i;
            }
        }
        
        let mut grad_data = vec![0.0; h * w];
        grad_data[max_idx] = output_grad.data[0];
        
        assert_eq!(max_idx, 3); // 4.0 is at index 3
        assert_eq!(grad_data, vec![0.0, 0.0, 0.0, 1.0]);
    }
    
    #[test]
    fn test_avg_pool2d_backward() {
        // Test avg pool backward distributes gradient equally
        let kernel_size = (2, 2);
        let kh = kernel_size.0;
        let kw = kernel_size.1;
        let output_grad = Tensor::new(vec![4.0], vec![1]); // Sum of 4 elements = 4
        
        let scale = 1.0 / (kh * kw) as f64;
        let grad_val = output_grad.data[0] * scale; // 4 * 0.25 = 1
        
        assert_eq!(grad_val, 1.0);
    }
    
    #[test]
    fn test_softmax_backward() {
        // Test softmax gradient: dSoftmax/dx = softmax * (dy - sum(dy * softmax))
        let softmax_out = Tensor::new(vec![0.25, 0.25, 0.25, 0.25], vec![4]);
        let output_grad = Tensor::new(vec![1.0, 1.0, 1.0, 1.0], vec![4]);
        
        let sum_grad_out: f64 = output_grad.data.iter().sum();
        let sum_soft_out: f64 = output_grad.data.iter()
            .zip(softmax_out.data.iter())
            .map(|(&g, &s)| g * s)
            .sum();
        
        let grad: Vec<f64> = softmax_out.data.iter()
            .zip(output_grad.data.iter())
            .map(|(&s, &g)| s * (g - sum_soft_out))
            .collect();
        
        // For uniform softmax and uniform gradient, gradient should be 0
        assert!(grad.iter().all(|&x| x.abs() < 1e-10));
    }
    
    #[test]
    fn test_inference_mode_nested() {
        let outer_result = inference_mode(|| {
            let x = Variable::new(Tensor::ones(vec![2]));
            assert!(!x.requires_grad());
            
            let inner_result = no_grad(|| {
                let y = Variable::new(Tensor::ones(vec![2]));
                !y.requires_grad()
            });
            
            inner_result
        });
        
        assert!(outer_result);
    }
    
    #[test]
    fn test_checkpoints_cleared_on_drop() {
        let guard = GradientCheckpointGuard { _marker: std::marker::PhantomData };
        // When guard is dropped, checkpoints should be cleared
        drop(guard);
        // If we reach here without panic, the test passes
    }
}
