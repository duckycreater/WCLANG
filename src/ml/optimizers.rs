// src/ml/optimizers.rs
//! Optimization algorithms for neural network training

use crate::runtime::tensor::Tensor;

// ============================================================================
// Optimizer State
// ============================================================================

/// Shared state for optimizers that need momentum tracking
#[derive(Debug, Clone)]
pub struct OptimizerState {
    pub m: Vec<Vec<f64>>,
    pub v: Vec<Vec<f64>>,
}

// ============================================================================
// Optimizer Trait
// ============================================================================

/// Core optimizer trait
pub trait Optimizer {
    fn step(&mut self, params: &mut [Tensor], grads: &[Tensor]);
    fn lr(&self) -> f64;
    fn set_lr(&mut self, lr: f64);
}

// ============================================================================
// SGD Optimizer
// ============================================================================

/// Stochastic Gradient Descent with optional momentum
pub struct SGD {
    pub lr: f64,
    pub momentum: f64,
    pub state: OptimizerState,
}

impl SGD {
    pub fn new(lr: f64, momentum: f64) -> Self {
        SGD {
            lr,
            momentum,
            state: OptimizerState {
                m: Vec::new(),
                v: Vec::new(),
            },
        }
    }

    pub fn with_momentum(lr: f64, momentum: f64) -> Self {
        Self::new(lr, momentum)
    }

    fn init_state(&mut self, params: &[Tensor]) {
        self.state.m.clear();
        self.state.v.clear();
        let len = params.len();
        for i in 0..len {
            let size = params[i].data.len();
            self.state.m.push(vec![0.0; size]);
            self.state.v.push(vec![0.0; size]);
        }
    }
}

impl Optimizer for SGD {
    fn step(&mut self, params: &mut [Tensor], grads: &[Tensor]) {
        if self.state.m.is_empty() && self.momentum > 0.0 {
            self.init_state(params);
        }

        let n = params.len();
        let params_ptr = params.as_mut_ptr();
        let grads_ptr = grads.as_ptr();
        let m_ptr = self.state.m.as_mut_ptr();
        let lr = self.lr;
        let momentum = self.momentum;

        for i in 0..n {
            unsafe {
                let param = &mut (*params_ptr.add(i));
                let grad = &(*grads_ptr.add(i));
                let m = &mut (*m_ptr.add(i));

                if momentum > 0.0 {
                    for j in 0..param.data.len() {
                        m[j] = momentum * m[j] + grad.data[j];
                        param.data[j] -= lr * m[j];
                    }
                } else {
                    for j in 0..param.data.len() {
                        param.data[j] -= lr * grad.data[j];
                    }
                }
            }
        }
    }

    fn lr(&self) -> f64 {
        self.lr
    }

    fn set_lr(&mut self, lr: f64) {
        self.lr = lr;
    }
}

// ============================================================================
// Adam Optimizer
// ============================================================================

/// Adam optimizer (Adaptive Moment Estimation)
pub struct Adam {
    pub lr: f64,
    pub beta1: f64,
    pub beta2: f64,
    pub eps: f64,
    pub step: usize,
    pub m: Vec<Vec<f64>>,
    pub v: Vec<Vec<f64>>,
}

impl Adam {
    pub fn new(lr: f64) -> Self {
        Self::with_parameters(lr, 0.9, 0.999, 1e-8)
    }

    pub fn with_parameters(lr: f64, beta1: f64, beta2: f64, eps: f64) -> Self {
        Adam {
            lr,
            beta1,
            beta2,
            eps,
            step: 0,
            m: Vec::new(),
            v: Vec::new(),
        }
    }

    fn init_state(&mut self, params: &[Tensor]) {
        self.m.clear();
        self.v.clear();
        let len = params.len();
        for i in 0..len {
            let size = params[i].data.len();
            self.m.push(vec![0.0; size]);
            self.v.push(vec![0.0; size]);
        }
    }
}

impl Optimizer for Adam {
    fn step(&mut self, params: &mut [Tensor], grads: &[Tensor]) {
        self.step += 1;

        if self.m.is_empty() {
            self.init_state(params);
        }

        let beta1_t = self.beta1.powi(self.step as i32);
        let beta2_t = self.beta2.powi(self.step as i32);
        let lr_t = self.lr * (1.0 - beta2_t).sqrt() / (1.0 - beta1_t);

        let n = params.len();
        let params_ptr = params.as_mut_ptr();
        let grads_ptr = grads.as_ptr();
        let m_ptr = self.m.as_mut_ptr();
        let v_ptr = self.v.as_mut_ptr();
        let beta1 = self.beta1;
        let beta2 = self.beta2;
        let eps = self.eps;

        for i in 0..n {
            unsafe {
                let param = &mut (*params_ptr.add(i));
                let grad = &(*grads_ptr.add(i));
                let m = &mut (*m_ptr.add(i));
                let v = &mut (*v_ptr.add(i));

                for j in 0..param.data.len() {
                    let g = grad.data[j];
                    m[j] = beta1 * m[j] + (1.0 - beta1) * g;
                    v[j] = beta2 * v[j] + (1.0 - beta2) * g * g;
                    let m_hat = m[j] / (1.0 - beta1_t);
                    let v_hat = v[j] / (1.0 - beta2_t);
                    param.data[j] -= lr_t * m_hat / (v_hat.sqrt() + eps);
                }
            }
        }
    }

    fn lr(&self) -> f64 {
        self.lr
    }

    fn set_lr(&mut self, lr: f64) {
        self.lr = lr;
    }
}

// ============================================================================
// RMSprop Optimizer
// ============================================================================

/// RMSprop optimizer
pub struct RMSprop {
    pub lr: f64,
    pub alpha: f64,
    pub eps: f64,
    pub momentum: f64,
    pub centered: bool,
    pub state: OptimizerState,
}

impl RMSprop {
    pub fn new(lr: f64) -> Self {
        Self::with_parameters(lr, 0.99, 1e-8, 0.0, false)
    }

    pub fn with_parameters(lr: f64, alpha: f64, eps: f64, momentum: f64, centered: bool) -> Self {
        RMSprop {
            lr,
            alpha,
            eps,
            momentum,
            centered,
            state: OptimizerState {
                m: Vec::new(),
                v: Vec::new(),
            },
        }
    }

    fn init_state(&mut self, params: &[Tensor]) {
        self.state.m.clear();
        self.state.v.clear();
        let len = params.len();
        for i in 0..len {
            let size = params[i].data.len();
            self.state.m.push(vec![0.0; size]);
            self.state.v.push(vec![0.0; size]);
        }
    }
}

impl Optimizer for RMSprop {
    fn step(&mut self, params: &mut [Tensor], grads: &[Tensor]) {
        if self.state.v.is_empty() {
            self.init_state(params);
        }

        let n = params.len();
        let params_ptr = params.as_mut_ptr();
        let grads_ptr = grads.as_ptr();
        let v_ptr = self.state.v.as_mut_ptr();
        let m_ptr = self.state.m.as_mut_ptr();
        let lr = self.lr;
        let alpha = self.alpha;
        let eps = self.eps;
        let momentum = self.momentum;

        for i in 0..n {
            unsafe {
                let param = &mut (*params_ptr.add(i));
                let grad = &(*grads_ptr.add(i));
                let v = &mut (*v_ptr.add(i));

                if momentum > 0.0 {
                    let m = &mut (*m_ptr.add(i));
                    for j in 0..param.data.len() {
                        v[j] = alpha * v[j] + (1.0 - alpha) * grad.data[j] * grad.data[j];
                        let denom = v[j].sqrt() + eps;
                        m[j] = momentum * m[j] + lr * grad.data[j] / denom;
                        param.data[j] -= m[j];
                    }
                } else {
                    for j in 0..param.data.len() {
                        v[j] = alpha * v[j] + (1.0 - alpha) * grad.data[j] * grad.data[j];
                        let denom = v[j].sqrt() + eps;
                        param.data[j] -= lr * grad.data[j] / denom;
                    }
                }
            }
        }
    }

    fn lr(&self) -> f64 {
        self.lr
    }

    fn set_lr(&mut self, lr: f64) {
        self.lr = lr;
    }
}

// ============================================================================
// Adagrad Optimizer
// ============================================================================

/// Adagrad optimizer
pub struct Adagrad {
    pub lr: f64,
    pub eps: f64,
    pub state: OptimizerState,
}

impl Adagrad {
    pub fn new(lr: f64) -> Self {
        Self::with_parameters(lr, 1e-10)
    }

    pub fn with_parameters(lr: f64, eps: f64) -> Self {
        Adagrad {
            lr,
            eps,
            state: OptimizerState {
                m: Vec::new(),
                v: Vec::new(),
            },
        }
    }

    fn init_state(&mut self, params: &[Tensor]) {
        self.state.v.clear();
        let len = params.len();
        for i in 0..len {
            self.state.v.push(vec![0.0; params[i].data.len()]);
        }
    }
}

impl Optimizer for Adagrad {
    fn step(&mut self, params: &mut [Tensor], grads: &[Tensor]) {
        if self.state.v.is_empty() {
            self.init_state(params);
        }

        let n = params.len();
        let params_ptr = params.as_mut_ptr();
        let grads_ptr = grads.as_ptr();
        let v_ptr = self.state.v.as_mut_ptr();
        let lr = self.lr;
        let eps = self.eps;

        for i in 0..n {
            unsafe {
                let param = &mut (*params_ptr.add(i));
                let grad = &(*grads_ptr.add(i));
                let v = &mut (*v_ptr.add(i));
                for j in 0..param.data.len() {
                    v[j] += grad.data[j] * grad.data[j];
                    let denom = v[j].sqrt() + eps;
                    param.data[j] -= lr * grad.data[j] / denom;
                }
            }
        }
    }

    fn lr(&self) -> f64 {
        self.lr
    }

    fn set_lr(&mut self, lr: f64) {
        self.lr = lr;
    }
}

// ============================================================================
// Adadelta Optimizer
// ============================================================================

/// Adadelta optimizer
pub struct Adadelta {
    pub rho: f64,
    pub eps: f64,
    pub state: OptimizerState,
}

impl Adadelta {
    pub fn new(rho: f64) -> Self {
        Self::with_parameters(rho, 1e-6)
    }

    pub fn with_parameters(rho: f64, eps: f64) -> Self {
        Adadelta {
            rho,
            eps,
            state: OptimizerState {
                m: Vec::new(),
                v: Vec::new(),
            },
        }
    }

    fn init_state(&mut self, params: &[Tensor]) {
        self.state.m.clear();
        self.state.v.clear();
        let len = params.len();
        for i in 0..len {
            let size = params[i].data.len();
            self.state.m.push(vec![0.0; size]);
            self.state.v.push(vec![0.0; size]);
        }
    }
}

impl Optimizer for Adadelta {
    fn step(&mut self, params: &mut [Tensor], grads: &[Tensor]) {
        if self.state.v.is_empty() {
            self.init_state(params);
        }

        let n = params.len();
        let params_ptr = params.as_mut_ptr();
        let grads_ptr = grads.as_ptr();
        let m_ptr = self.state.m.as_mut_ptr();
        let v_ptr = self.state.v.as_mut_ptr();
        let rho = self.rho;
        let eps = self.eps;

        for i in 0..n {
            unsafe {
                let param = &mut (*params_ptr.add(i));
                let grad = &(*grads_ptr.add(i));
                let g_sq = &mut (*m_ptr.add(i));
                let acc = &mut (*v_ptr.add(i));

                for j in 0..param.data.len() {
                    g_sq[j] = rho * g_sq[j] + (1.0 - rho) * grad.data[j] * grad.data[j];
                    let denom = (acc[j] + eps).sqrt();
                    let delta = -(g_sq[j] + eps).sqrt() / denom * grad.data[j];
                    acc[j] = rho * acc[j] + (1.0 - rho) * delta * delta;
                    param.data[j] += delta;
                }
            }
        }
    }

    fn lr(&self) -> f64 {
        1.0
    }

    fn set_lr(&mut self, _lr: f64) {}
}

// ============================================================================
// AdamW Optimizer
// ============================================================================

/// AdamW optimizer (Adam with weight decay)
pub struct AdamW {
    pub lr: f64,
    pub beta1: f64,
    pub beta2: f64,
    pub eps: f64,
    pub weight_decay: f64,
    pub step: usize,
    pub m: Vec<Vec<f64>>,
    pub v: Vec<Vec<f64>>,
}

impl AdamW {
    pub fn new(lr: f64) -> Self {
        Self::with_parameters(lr, 0.9, 0.999, 1e-8, 0.01)
    }

    pub fn with_parameters(lr: f64, beta1: f64, beta2: f64, eps: f64, weight_decay: f64) -> Self {
        AdamW {
            lr,
            beta1,
            beta2,
            eps,
            weight_decay,
            step: 0,
            m: Vec::new(),
            v: Vec::new(),
        }
    }
}

impl Optimizer for AdamW {
    fn step(&mut self, params: &mut [Tensor], grads: &[Tensor]) {
        self.step += 1;

        if self.m.is_empty() {
            let len = params.len();
            for i in 0..len {
                let size = params[i].data.len();
                self.m.push(vec![0.0; size]);
                self.v.push(vec![0.0; size]);
            }
        }

        let beta1_t = self.beta1.powi(self.step as i32);
        let beta2_t = self.beta2.powi(self.step as i32);
        let lr_t = self.lr * (1.0 - beta2_t).sqrt() / (1.0 - beta1_t);

        let n = params.len();
        let params_ptr = params.as_mut_ptr();
        let grads_ptr = grads.as_ptr();
        let m_ptr = self.m.as_mut_ptr();
        let v_ptr = self.v.as_mut_ptr();
        let beta1 = self.beta1;
        let beta2 = self.beta2;
        let eps = self.eps;
        let wd = self.weight_decay;

        for i in 0..n {
            unsafe {
                let param = &mut (*params_ptr.add(i));
                let grad = &(*grads_ptr.add(i));
                let m = &mut (*m_ptr.add(i));
                let v = &mut (*v_ptr.add(i));

                for j in 0..param.data.len() {
                    let g = grad.data[j] + wd * param.data[j];
                    m[j] = beta1 * m[j] + (1.0 - beta1) * g;
                    v[j] = beta2 * v[j] + (1.0 - beta2) * g * g;
                    let m_hat = m[j] / (1.0 - beta1_t);
                    let v_hat = v[j] / (1.0 - beta2_t);
                    param.data[j] -= lr_t * m_hat / (v_hat.sqrt() + eps);
                }
            }
        }
    }

    fn lr(&self) -> f64 {
        self.lr
    }

    fn set_lr(&mut self, lr: f64) {
        self.lr = lr;
    }
}

// ============================================================================
// Learning Rate Schedulers
// ============================================================================

/// LR Scheduler trait
pub trait LRScheduler {
    fn step(&mut self, epoch: usize);
    fn get_lr(&self) -> f64;
}

/// Step LR scheduler
pub struct StepLR {
    pub lr: f64,
    pub step_size: usize,
    pub gamma: f64,
}

impl StepLR {
    pub fn new(lr: f64, step_size: usize, gamma: f64) -> Self {
        StepLR { lr, step_size, gamma }
    }
}

impl LRScheduler for StepLR {
    fn step(&mut self, epoch: usize) {
        if epoch > 0 && epoch % self.step_size == 0 {
            self.lr *= self.gamma;
        }
    }

    fn get_lr(&self) -> f64 {
        self.lr
    }
}

/// Exponential LR scheduler
pub struct ExponentialLR {
    pub lr: f64,
    pub gamma: f64,
}

impl ExponentialLR {
    pub fn new(lr: f64, gamma: f64) -> Self {
        ExponentialLR { lr, gamma }
    }
}

impl LRScheduler for ExponentialLR {
    fn step(&mut self, _epoch: usize) {
        self.lr *= self.gamma;
    }

    fn get_lr(&self) -> f64 {
        self.lr
    }
}

/// Cosine Annealing LR scheduler
pub struct CosineAnnealingLR {
    pub lr: f64,
    pub lr_min: f64,
    pub t_max: usize,
}

impl CosineAnnealingLR {
    pub fn new(lr: f64, lr_min: f64, t_max: usize) -> Self {
        CosineAnnealingLR { lr, lr_min, t_max }
    }
}

impl LRScheduler for CosineAnnealingLR {
    fn step(&mut self, epoch: usize) {
        if epoch < self.t_max {
            self.lr = self.lr_min + (self.lr - self.lr_min) * (1.0 + (std::f64::consts::PI * epoch as f64 / self.t_max as f64).cos()) / 2.0;
        }
    }

    fn get_lr(&self) -> f64 {
        self.lr
    }
}

/// Reduce on Plateau LR scheduler
pub struct ReduceLROnPlateau {
    pub lr: f64,
    pub factor: f64,
    pub patience: usize,
    pub min_lr: f64,
    pub counter: usize,
    pub best: f64,
}

impl ReduceLROnPlateau {
    pub fn new(lr: f64) -> Self {
        Self::with_parameters(lr, 0.1, 10, 0.0)
    }

    pub fn with_parameters(lr: f64, factor: f64, patience: usize, min_lr: f64) -> Self {
        ReduceLROnPlateau {
            lr,
            factor,
            patience,
            min_lr,
            counter: 0,
            best: f64::INFINITY,
        }
    }

    pub fn step_metric(&mut self, metric: f64) {
        if metric < self.best {
            self.best = metric;
            self.counter = 0;
        } else {
            self.counter += 1;
            if self.counter >= self.patience {
                self.lr = (self.lr * self.factor).max(self.min_lr);
                self.counter = 0;
            }
        }
    }
}

impl LRScheduler for ReduceLROnPlateau {
    fn step(&mut self, _epoch: usize) {}

    fn get_lr(&self) -> f64 {
        self.lr
    }
}

// ============================================================================
// Optimizer Wrapper
// ============================================================================

/// Wrapper to apply a scheduler to an optimizer
pub struct OptimizerWithScheduler<O: Optimizer, S: LRScheduler> {
    pub optimizer: O,
    pub scheduler: S,
}

impl<O: Optimizer, S: LRScheduler> OptimizerWithScheduler<O, S> {
    pub fn new(optimizer: O, scheduler: S) -> Self {
        OptimizerWithScheduler { optimizer, scheduler }
    }

    pub fn step(&mut self, params: &mut [Tensor], grads: &[Tensor], epoch: usize) {
        self.optimizer.step(params, grads);
        self.scheduler.step(epoch);
        self.optimizer.set_lr(self.scheduler.get_lr());
    }

    pub fn lr(&self) -> f64 {
        self.optimizer.lr()
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sgd() {
        let mut param = Tensor::new(vec![1.0, 2.0, 3.0], vec![3]);
        let grad = Tensor::new(vec![0.1, 0.2, 0.3], vec![3]);

        let mut sgd = SGD::new(0.1, 0.0);
        sgd.step(&mut [param.clone()], &[grad.clone()]);

        assert!((param.data[0] - 0.9).abs() < 1e-6);
        assert!((param.data[1] - 1.8).abs() < 1e-6);
        assert!((param.data[2] - 2.7).abs() < 1e-6);
    }

    #[test]
    fn test_adam() {
        let mut param = Tensor::new(vec![1.0, 2.0, 3.0], vec![3]);
        let grad = Tensor::new(vec![0.1, 0.2, 0.3], vec![3]);

        let mut adam = Adam::new(0.01);
        adam.step(&mut [param.clone()], &[grad.clone()]);

        for val in &param.data {
            assert!(val.is_finite());
        }
    }

    #[test]
    fn test_lr_scheduler() {
        let mut scheduler = StepLR::new(0.1, 10, 0.5);
        assert!((scheduler.get_lr() - 0.1).abs() < 1e-6);

        scheduler.step(10);
        assert!((scheduler.get_lr() - 0.05).abs() < 1e-6);
    }

    #[test]
    fn test_cosine_annealing() {
        let mut scheduler = CosineAnnealingLR::new(0.1, 0.01, 100);
        scheduler.step(0);
        assert!((scheduler.get_lr() - 0.1).abs() < 1e-6);

        scheduler.step(50);
        let lr = scheduler.get_lr();
        assert!(lr > 0.01 && lr < 0.1);
    }
}
