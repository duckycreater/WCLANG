// src/ml/nn.rs
//! Neural Network Module
//!
//! Provides:
//! - Module trait with forward method
//! - Sequential container for composing layers
//! - Common layers: Linear, pooling, normalization, dropout
//! - Activation functions: ReLU, Sigmoid, Tanh, Softmax
//! - Loss functions: MSELoss, CrossEntropyLoss

use crate::runtime::tensor::Tensor;
use std::collections::HashMap;

// ============================================================================
// Module Trait
// ============================================================================

/// Base trait for all neural network modules
pub trait Module: Send + Sync {
    /// Forward pass
    fn forward(&self, input: &Tensor) -> Tensor;

    /// Get all parameters as a list of (name, tensor) pairs
    fn parameters(&self) -> Vec<(String, Tensor)> {
        vec![]
    }

    /// Get named parameters
    fn named_parameters(&self) -> HashMap<String, Tensor> {
        HashMap::new()
    }

    /// Reset all buffers (for BatchNorm, Dropout, etc.)
    fn reset_buffer(&mut self) {}
}

// ============================================================================
// Layer Enum (for Sequential)
// ============================================================================

/// Enum variant for different layer types
#[derive(Clone)]
pub enum Layer {
    ReLU(ReLU),
    Sigmoid(Sigmoid),
    Tanh(Tanh),
    Softmax(Softmax),
    Linear(Linear),
    MaxPool2d(MaxPool2d),
    AvgPool2d(AvgPool2d),
    Conv2d(Conv2d),
    BatchNorm2d(BatchNorm2d),
    LayerNorm(LayerNorm),
    Dropout(Dropout),
    Flatten(Flatten),
}

impl Module for Layer {
    fn forward(&self, input: &Tensor) -> Tensor {
        match self {
            Layer::ReLU(m) => m.forward(input),
            Layer::Sigmoid(m) => m.forward(input),
            Layer::Tanh(m) => m.forward(input),
            Layer::Softmax(m) => m.forward(input),
            Layer::Linear(m) => m.forward(input),
            Layer::MaxPool2d(m) => m.forward(input),
            Layer::AvgPool2d(m) => m.forward(input),
            Layer::Conv2d(m) => m.forward(input),
            Layer::BatchNorm2d(m) => m.forward(input),
            Layer::LayerNorm(m) => m.forward(input),
            Layer::Dropout(m) => m.forward(input),
            Layer::Flatten(m) => m.forward(input),
        }
    }

    fn parameters(&self) -> Vec<(String, Tensor)> {
        match self {
            Layer::Linear(m) => m.parameters(),
            Layer::Conv2d(m) => m.parameters(),
            Layer::BatchNorm2d(m) => m.parameters(),
            Layer::LayerNorm(m) => m.parameters(),
            _ => vec![],
        }
    }

    fn named_parameters(&self) -> HashMap<String, Tensor> {
        match self {
            Layer::Linear(m) => m.named_parameters(),
            Layer::Conv2d(m) => m.named_parameters(),
            Layer::BatchNorm2d(m) => m.named_parameters(),
            Layer::LayerNorm(m) => m.named_parameters(),
            _ => HashMap::new(),
        }
    }

    fn reset_buffer(&mut self) {
        match self {
            Layer::BatchNorm2d(m) => m.reset_buffer(),
            Layer::Dropout(m) => m.reset_buffer(),
            _ => {}
        }
    }
}

impl From<ReLU> for Layer {
    fn from(layer: ReLU) -> Self {
        Layer::ReLU(layer)
    }
}

impl From<Sigmoid> for Layer {
    fn from(layer: Sigmoid) -> Self {
        Layer::Sigmoid(layer)
    }
}

impl From<Tanh> for Layer {
    fn from(layer: Tanh) -> Self {
        Layer::Tanh(layer)
    }
}

impl From<Softmax> for Layer {
    fn from(layer: Softmax) -> Self {
        Layer::Softmax(layer)
    }
}

impl From<Linear> for Layer {
    fn from(layer: Linear) -> Self {
        Layer::Linear(layer)
    }
}

impl From<MaxPool2d> for Layer {
    fn from(layer: MaxPool2d) -> Self {
        Layer::MaxPool2d(layer)
    }
}

impl From<AvgPool2d> for Layer {
    fn from(layer: AvgPool2d) -> Self {
        Layer::AvgPool2d(layer)
    }
}

impl From<Conv2d> for Layer {
    fn from(layer: Conv2d) -> Self {
        Layer::Conv2d(layer)
    }
}

impl From<BatchNorm2d> for Layer {
    fn from(layer: BatchNorm2d) -> Self {
        Layer::BatchNorm2d(layer)
    }
}

impl From<LayerNorm> for Layer {
    fn from(layer: LayerNorm) -> Self {
        Layer::LayerNorm(layer)
    }
}

impl From<Dropout> for Layer {
    fn from(layer: Dropout) -> Self {
        Layer::Dropout(layer)
    }
}

impl From<Flatten> for Layer {
    fn from(layer: Flatten) -> Self {
        Layer::Flatten(layer)
    }
}

// ============================================================================
// Sequential Container
// ============================================================================

/// Sequential container that chains layers together
#[derive(Clone)]
pub struct Sequential {
    layers: Vec<Layer>,
    layer_names: Vec<String>,
}

impl Sequential {
    /// Create a new empty sequential
    pub fn new() -> Self {
        Sequential {
            layers: Vec::new(),
            layer_names: Vec::new(),
        }
    }

    /// Add a named layer
    pub fn add<L: Into<Layer>>(mut self, name: &str, layer: L) -> Self {
        self.layer_names.push(name.to_string());
        self.layers.push(layer.into());
        self
    }

    /// Push a layer without a name
    pub fn push<L: Into<Layer>>(&mut self, layer: L) {
        self.layer_names.push(format!("layer_{}", self.layers.len()));
        self.layers.push(layer.into());
    }
}

impl Default for Sequential {
    fn default() -> Self {
        Self::new()
    }
}

impl Module for Sequential {
    fn forward(&self, input: &Tensor) -> Tensor {
        let mut result = input.clone();
        for layer in &self.layers {
            result = layer.forward(&result);
        }
        result
    }

    fn parameters(&self) -> Vec<(String, Tensor)> {
        let mut params = Vec::new();
        for (name, layer) in self.layer_names.iter().zip(self.layers.iter()) {
            for (param_name, param) in layer.parameters() {
                params.push((format!("{}.{}", name, param_name), param));
            }
        }
        params
    }

    fn named_parameters(&self) -> HashMap<String, Tensor> {
        let mut params = HashMap::new();
        for (name, layer) in self.layer_names.iter().zip(self.layers.iter()) {
            for (param_name, param) in layer.named_parameters() {
                params.insert(format!("{}.{}", name, param_name), param);
            }
        }
        params
    }

    fn reset_buffer(&mut self) {
        for layer in &mut self.layers {
            layer.reset_buffer();
        }
    }
}

// ============================================================================
// Activation Functions
// ============================================================================

/// ReLU activation
#[derive(Clone, Default)]
pub struct ReLU;

impl ReLU {
    pub fn new() -> Self {
        ReLU
    }
}

impl Module for ReLU {
    fn forward(&self, input: &Tensor) -> Tensor {
        input.relu()
    }
}

/// Sigmoid activation
#[derive(Clone, Default)]
pub struct Sigmoid;

impl Sigmoid {
    pub fn new() -> Self {
        Sigmoid
    }
}

impl Module for Sigmoid {
    fn forward(&self, input: &Tensor) -> Tensor {
        input.sigmoid()
    }
}

/// Tanh activation
#[derive(Clone, Default)]
pub struct Tanh;

impl Tanh {
    pub fn new() -> Self {
        Tanh
    }
}

impl Module for Tanh {
    fn forward(&self, input: &Tensor) -> Tensor {
        input.tanh()
    }
}

/// Softmax activation
#[derive(Clone)]
pub struct Softmax {
    pub axis: Option<usize>,
}

impl Softmax {
    pub fn new(axis: Option<usize>) -> Self {
        Softmax { axis }
    }
}

impl Default for Softmax {
    fn default() -> Self {
        Self::new(Some(1))
    }
}

impl Module for Softmax {
    fn forward(&self, input: &Tensor) -> Tensor {
        input.softmax(self.axis)
    }
}

// ============================================================================
// Linear Layer
// ============================================================================

/// Fully connected linear layer: y = xW^T + b
pub struct Linear {
    weight: Tensor,
    bias: Option<Tensor>,
    in_features: usize,
    out_features: usize,
}

impl Linear {
    /// Create a new linear layer
    pub fn new(in_features: usize, out_features: usize) -> Self {
        let limit = (6.0 / (in_features + out_features) as f64).sqrt();
        let weight = Tensor::randn(vec![out_features, in_features]).mul_scalar(limit);
        let bias = Tensor::zeros(vec![out_features]);
        Linear {
            weight,
            bias: Some(bias),
            in_features,
            out_features,
        }
    }

    /// Create linear layer without bias
    pub fn new_no_bias(in_features: usize, out_features: usize) -> Self {
        let limit = (6.0 / (in_features + out_features) as f64).sqrt();
        let weight = Tensor::randn(vec![out_features, in_features]).mul_scalar(limit);
        Linear {
            weight,
            bias: None,
            in_features,
            out_features,
        }
    }

    /// Get the weight tensor
    pub fn weight(&self) -> &Tensor {
        &self.weight
    }

    /// Get the bias tensor
    pub fn bias(&self) -> Option<&Tensor> {
        self.bias.as_ref()
    }

    /// Set the weight tensor
    pub fn set_weight(&mut self, weight: Tensor) {
        self.weight = weight;
    }

    /// Set the bias tensor
    pub fn set_bias(&mut self, bias: Option<Tensor>) {
        self.bias = bias;
    }
}

impl Module for Linear {
    fn forward(&self, input: &Tensor) -> Tensor {
        let batch_size = input.shape[0];
        let numel = input.numel();

        // Handle multi-dimensional input by flattening
        let flat_input = if input.ndim() > 2 {
            input.reshape(vec![batch_size, numel / batch_size])
        } else {
            input.clone()
        };

        let output = flat_input.matmul(&self.weight.t());

        match &self.bias {
            Some(b) => output.add(b),
            None => output,
        }
    }

    fn parameters(&self) -> Vec<(String, Tensor)> {
        let mut params = vec![("weight".to_string(), self.weight.clone())];
        if let Some(ref bias) = self.bias {
            params.push(("bias".to_string(), bias.clone()));
        }
        params
    }

    fn named_parameters(&self) -> HashMap<String, Tensor> {
        let mut params = HashMap::new();
        params.insert("weight".to_string(), self.weight.clone());
        if let Some(ref bias) = self.bias {
            params.insert("bias".to_string(), bias.clone());
        }
        params
    }
}

impl Clone for Linear {
    fn clone(&self) -> Self {
        Linear {
            weight: self.weight.clone(),
            bias: self.bias.clone(),
            in_features: self.in_features,
            out_features: self.out_features,
        }
    }
}

// ============================================================================
// Flatten
// ============================================================================

/// Flatten layer
#[derive(Clone, Default)]
pub struct Flatten {
    start_dim: usize,
    end_dim: isize,
}

impl Flatten {
    pub fn new() -> Self {
        Flatten {
            start_dim: 1,
            end_dim: -1,
        }
    }

    pub fn with_dims(start_dim: usize, end_dim: isize) -> Self {
        Flatten {
            start_dim,
            end_dim,
        }
    }
}

impl Module for Flatten {
    fn forward(&self, input: &Tensor) -> Tensor {
        input.flatten()
    }
}

// ============================================================================
// Pooling Layers
// ============================================================================

/// Max Pooling 2D
#[derive(Clone)]
pub struct MaxPool2d {
    kernel_size: (usize, usize),
    stride: Option<(usize, usize)>,
}

impl MaxPool2d {
    pub fn new(kernel_size: (usize, usize)) -> Self {
        MaxPool2d {
            kernel_size,
            stride: None,
        }
    }

    pub fn with_stride(kernel_size: (usize, usize), stride: (usize, usize)) -> Self {
        MaxPool2d {
            kernel_size,
            stride: Some(stride),
        }
    }
}

impl Module for MaxPool2d {
    fn forward(&self, input: &Tensor) -> Tensor {
        input.max_pool2d(self.kernel_size, self.stride)
    }
}

/// Average Pooling 2D
#[derive(Clone)]
pub struct AvgPool2d {
    kernel_size: (usize, usize),
    stride: Option<(usize, usize)>,
}

impl AvgPool2d {
    pub fn new(kernel_size: (usize, usize)) -> Self {
        AvgPool2d {
            kernel_size,
            stride: None,
        }
    }

    pub fn with_stride(kernel_size: (usize, usize), stride: (usize, usize)) -> Self {
        AvgPool2d {
            kernel_size,
            stride: Some(stride),
        }
    }
}

impl Module for AvgPool2d {
    fn forward(&self, input: &Tensor) -> Tensor {
        input.avg_pool2d(self.kernel_size, self.stride)
    }
}

// ============================================================================
// Conv2d Layer (stub)
// ============================================================================

/// 2D Convolution layer
pub struct Conv2d {
    weight: Tensor,
    bias: Option<Tensor>,
    in_channels: usize,
    out_channels: usize,
    kernel_size: (usize, usize),
    stride: (usize, usize),
    padding: (usize, usize),
}

impl Conv2d {
    pub fn new(
        in_channels: usize,
        out_channels: usize,
        kernel_size: (usize, usize),
    ) -> Self {
        Self::with_stride_and_padding(in_channels, out_channels, kernel_size, (1, 1), (0, 0))
    }

    pub fn with_stride_and_padding(
        in_channels: usize,
        out_channels: usize,
        kernel_size: (usize, usize),
        stride: (usize, usize),
        padding: (usize, usize),
    ) -> Self {
        let scale = (in_channels as f64 * kernel_size.0 as f64 * kernel_size.1 as f64).sqrt();
        let weight = Tensor::randn(vec![out_channels, in_channels, kernel_size.0, kernel_size.1])
            .mul_scalar(1.0 / scale);
        let bias = Tensor::zeros(vec![out_channels]);

        Conv2d {
            weight,
            bias: Some(bias),
            in_channels,
            out_channels,
            kernel_size,
            stride,
            padding,
        }
    }
}

impl Module for Conv2d {
    fn forward(&self, _input: &Tensor) -> Tensor {
        todo!("Conv2d forward needs 4D tensor support")
    }

    fn parameters(&self) -> Vec<(String, Tensor)> {
        let mut params = vec![("weight".to_string(), self.weight.clone())];
        if let Some(ref bias) = self.bias {
            params.push(("bias".to_string(), bias.clone()));
        }
        params
    }

    fn named_parameters(&self) -> HashMap<String, Tensor> {
        let mut params = HashMap::new();
        params.insert("weight".to_string(), self.weight.clone());
        if let Some(ref bias) = self.bias {
            params.insert("bias".to_string(), bias.clone());
        }
        params
    }
}

impl Clone for Conv2d {
    fn clone(&self) -> Self {
        Conv2d {
            weight: self.weight.clone(),
            bias: self.bias.clone(),
            in_channels: self.in_channels,
            out_channels: self.out_channels,
            kernel_size: self.kernel_size,
            stride: self.stride,
            padding: self.padding,
        }
    }
}

// ============================================================================
// BatchNorm2d
// ============================================================================

/// Batch Normalization 2D
pub struct BatchNorm2d {
    num_features: usize,
    running_mean: Vec<f64>,
    running_var: Vec<f64>,
    weight: Tensor,
    bias: Tensor,
    eps: f64,
    momentum: f64,
    training: bool,
}

impl BatchNorm2d {
    pub fn new(num_features: usize) -> Self {
        BatchNorm2d {
            num_features,
            running_mean: vec![0.0; num_features],
            running_var: vec![1.0; num_features],
            weight: Tensor::ones(vec![num_features]),
            bias: Tensor::zeros(vec![num_features]),
            eps: 1e-5,
            momentum: 0.1,
            training: true,
        }
    }

    pub fn with_eps(num_features: usize, eps: f64) -> Self {
        let mut bn = Self::new(num_features);
        bn.eps = eps;
        bn
    }
}

impl Module for BatchNorm2d {
    fn forward(&self, input: &Tensor) -> Tensor {
        input.batch_norm(
            &self.running_mean,
            &self.running_var,
            Some(&self.weight.data),
            Some(&self.bias.data),
            self.eps,
        )
    }

    fn parameters(&self) -> Vec<(String, Tensor)> {
        vec![
            ("weight".to_string(), self.weight.clone()),
            ("bias".to_string(), self.bias.clone()),
        ]
    }

    fn named_parameters(&self) -> HashMap<String, Tensor> {
        let mut params = HashMap::new();
        params.insert("weight".to_string(), self.weight.clone());
        params.insert("bias".to_string(), self.bias.clone());
        params
    }

    fn reset_buffer(&mut self) {
        self.training = !self.training;
    }
}

impl Clone for BatchNorm2d {
    fn clone(&self) -> Self {
        BatchNorm2d {
            num_features: self.num_features,
            running_mean: self.running_mean.clone(),
            running_var: self.running_var.clone(),
            weight: self.weight.clone(),
            bias: self.bias.clone(),
            eps: self.eps,
            momentum: self.momentum,
            training: self.training,
        }
    }
}

// ============================================================================
// LayerNorm
// ============================================================================

/// Layer Normalization
#[derive(Clone)]
pub struct LayerNorm {
    normalized_shape: Vec<usize>,
    eps: f64,
    weight: Tensor,
    bias: Tensor,
}

impl LayerNorm {
    pub fn new(normalized_shape: Vec<usize>) -> Self {
        let num_features: usize = normalized_shape.iter().product();
        LayerNorm {
            normalized_shape,
            eps: 1e-5,
            weight: Tensor::ones(vec![num_features]),
            bias: Tensor::zeros(vec![num_features]),
        }
    }

    pub fn with_eps(normalized_shape: Vec<usize>, eps: f64) -> Self {
        let num_features: usize = normalized_shape.iter().product();
        LayerNorm {
            normalized_shape,
            eps,
            weight: Tensor::ones(vec![num_features]),
            bias: Tensor::zeros(vec![num_features]),
        }
    }
}

impl Module for LayerNorm {
    fn forward(&self, input: &Tensor) -> Tensor {
        input.layer_norm(&self.normalized_shape, self.eps)
    }

    fn parameters(&self) -> Vec<(String, Tensor)> {
        vec![
            ("weight".to_string(), self.weight.clone()),
            ("bias".to_string(), self.bias.clone()),
        ]
    }

    fn named_parameters(&self) -> HashMap<String, Tensor> {
        let mut params = HashMap::new();
        params.insert("weight".to_string(), self.weight.clone());
        params.insert("bias".to_string(), self.bias.clone());
        params
    }
}

// ============================================================================
// Dropout
// ============================================================================

/// Dropout layer
#[derive(Clone)]
pub struct Dropout {
    p: f64,
    training: bool,
}

impl Dropout {
    pub fn new(p: f64) -> Self {
        Dropout {
            p: p.clamp(0.0, 1.0),
            training: true,
        }
    }
}

impl Default for Dropout {
    fn default() -> Self {
        Self::new(0.5)
    }
}

impl Module for Dropout {
    fn forward(&self, input: &Tensor) -> Tensor {
        if self.training {
            input.mul_scalar(1.0 - self.p)
        } else {
            input.clone()
        }
    }

    fn reset_buffer(&mut self) {
        self.training = !self.training;
    }
}

// ============================================================================
// Loss Functions
// ============================================================================

/// Base loss function trait
pub trait Loss {
    fn forward(&self, input: &Tensor, target: &Tensor) -> f64;
}

/// MSE Loss
pub struct MSELoss {
    reduction: Reduction,
}

#[derive(Clone, Default)]
pub enum Reduction {
    #[default]
    Mean,
    Sum,
    None,
}

impl MSELoss {
    pub fn new() -> Self {
        MSELoss {
            reduction: Reduction::Mean,
        }
    }

    pub fn with_reduction(reduction: Reduction) -> Self {
        MSELoss { reduction }
    }
}

impl Default for MSELoss {
    fn default() -> Self {
        Self::new()
    }
}

impl Loss for MSELoss {
    fn forward(&self, input: &Tensor, target: &Tensor) -> f64 {
        let diff = input.sub(target);
        let squared = diff.square();

        match self.reduction {
            Reduction::Mean => squared.mean(),
            Reduction::Sum => squared.sum(),
            Reduction::None => squared.mean(),
        }
    }
}

/// Cross Entropy Loss
pub struct CrossEntropyLoss {
    reduction: Reduction,
    weight: Option<Tensor>,
}

impl CrossEntropyLoss {
    pub fn new() -> Self {
        CrossEntropyLoss {
            reduction: Reduction::Mean,
            weight: None,
        }
    }

    pub fn with_weight(weight: Tensor) -> Self {
        CrossEntropyLoss {
            reduction: Reduction::Mean,
            weight: Some(weight),
        }
    }

    pub fn with_reduction(reduction: Reduction) -> Self {
        CrossEntropyLoss {
            reduction,
            weight: None,
        }
    }
}

impl Default for CrossEntropyLoss {
    fn default() -> Self {
        Self::new()
    }
}

impl Loss for CrossEntropyLoss {
    fn forward(&self, input: &Tensor, target: &Tensor) -> f64 {
        // Simple cross entropy: -sum(target * log(softmax(input)))
        let softmax_out = input.softmax(Some(1));
        let eps = 1e-7;
        let clamped = softmax_out.add_scalar(eps);
        let log_probs = clamped.log();

        let loss_per_sample: Vec<f64> = target
            .data
            .iter()
            .zip(log_probs.data.iter())
            .map(|(t, lp)| -t * lp)
            .collect();

        let total_loss: f64 = loss_per_sample.iter().sum();

        match self.reduction {
            Reduction::Mean => total_loss / input.shape[0] as f64,
            Reduction::Sum => total_loss,
            Reduction::None => total_loss / input.numel() as f64,
        }
    }
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Initialize parameters with Xavier/Glorot uniform
pub fn xavier_uniform_(shape: &[usize]) -> Tensor {
    if shape.len() < 2 {
        return Tensor::randn(shape.to_vec());
    }
    let (fan_in, fan_out) = (shape[shape.len() - 1], shape[shape.len() - 2]);
    let std = (2.0 / (fan_in + fan_out) as f64).sqrt();
    let bound = std * 3.0_f64.sqrt();
    Tensor::rand(shape.to_vec()).mul_scalar(2.0 * bound).add_scalar(-bound)
}

/// Initialize parameters with Kaiming/He normal
pub fn kaiming_normal_(shape: &[usize]) -> Tensor {
    if shape.is_empty() {
        return Tensor::randn(shape.to_vec());
    }
    let fan_in = shape[shape.len() - 1];
    let std = 1.0 / (fan_in as f64).sqrt();
    Tensor::randn(shape.to_vec()).mul_scalar(std)
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linear_forward() {
        let linear = Linear::new(10, 5);
        let input = Tensor::randn(vec![2, 10]);
        let output = linear.forward(&input);
        assert_eq!(output.shape, vec![2, 5]);
    }

    #[test]
    fn test_relu() {
        let relu = ReLU::new();
        let input = Tensor::new(vec![-1.0, 2.0, -3.0, 4.0], vec![4]);
        let output = relu.forward(&input);
        assert_eq!(output.data, vec![0.0, 2.0, 0.0, 4.0]);
    }

    #[test]
    fn test_sigmoid() {
        let sigmoid = Sigmoid::new();
        let input = Tensor::zeros(vec![3]);
        let output = sigmoid.forward(&input);
        assert!((output.data[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_sequential() {
        let model = Sequential::new()
            .add("linear1", Linear::new(10, 20))
            .add("relu", ReLU::new())
            .add("linear2", Linear::new(20, 5));

        let input = Tensor::randn(vec![2, 10]);
        let output = model.forward(&input);
        assert_eq!(output.shape, vec![2, 5]);
    }

    #[test]
    fn test_mse_loss() {
        let loss_fn = MSELoss::new();
        let input = Tensor::new(vec![1.0, 2.0, 3.0], vec![3]);
        let target = Tensor::new(vec![1.0, 2.0, 3.0], vec![3]);
        let loss = loss_fn.forward(&input, &target);
        assert_eq!(loss, 0.0);
    }

    #[test]
    fn test_softmax() {
        let softmax = Softmax::new(Some(1));
        let input = Tensor::new(vec![1.0, 2.0, 3.0], vec![3]);
        let output = softmax.forward(&input);
        let sum: f64 = output.data.iter().sum();
        assert!((sum - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_flatten() {
        let flatten = Flatten::new();
        let input = Tensor::ones(vec![2, 3, 4]);
        let output = flatten.forward(&input);
        assert_eq!(output.shape, vec![24]);
    }
}
