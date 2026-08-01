# WClang AI & ML Architecture

> **Phiên bản:** WClang v0.5.0 | **Cập nhật:** May 2026

---

## Mục lục

1. [Tensor System](#1-tensor-system)
2. [Neural Network Layers](#2-neural-network-layers)
3. [Auto-Differentiation (Autograd)](#3-auto-differentiation-autograd)
4. [Optimizers](#4-optimizers)
5. [Data Science Pipeline](#5-data-science-pipeline)
6. [Scientific Computing](#6-scientific-computing)

---

## 1. Tensor System

### 1.1 Tensor Creation

```wclang
// Zero/One/Random tensors
let zeros = tensor_zeros([3, 3]);      // 3x3 toàn 0
let ones = tensor_ones([2, 3, 4]);     // 2x3x4 toàn 1
let random = tensor_rand([100, 100]);   // [0,1) random
let randn = tensor_randn([50, 50]);    // Normal distribution

// Identity matrix
let eye = tensor_eye(4);

// From array
let t = tensor_from([1.0, 2.0, 3.0, 4.0]);

// Tensor literal
let matrix = tensor[[1.0, 2.0], [3.0, 4.0]];
```

### 1.2 Shape Operations

```wclang
let shape = tensor_shape(t);           // [2, 2]
let transposed = tensor_transpose(t);
let reshaped = tensor_reshape(t, [4, 1]);
let flattened = tensor_flatten(t);
let sliced = tensor_slice(t, 0, 2, 0, 2);  // rows 0-2, cols 0-2
let squeezed = tensor_squeeze(t);
let expanded = tensor_expand(t, [3, 2, 2]);
```

### 1.3 Arithmetic

```wclang
let c = a @ b;             // Matrix multiply (@)
let sum = a + b;            // Element-wise add
let diff = a - b;           // Element-wise subtract
let prod = a * b;          // Element-wise multiply
let scaled = a * 2.0;       // Scalar multiply
```

### 1.4 Reduction Operations

```wclang
let sum = tensor_sum(t);         // Sum all elements
let mean = tensor_mean(t);     // Mean
let max = tensor_max(t);       // Maximum
let min = tensor_min(t);       // Minimum
let std = tensor_std(t);       // Standard deviation
```

---

## 2. Neural Network Layers

### 2.1 Dense (Fully Connected) Layer

```wclang
class Dense {
    let weights: tensor;
    let biases: tensor;
    let activation: string;

    init(input_size: int, output_size: int, activation: string = "relu") {
        self.weights = tensor_randn([input_size, output_size]) * 0.1;
        self.biases = tensor_zeros([1, output_size]);
        self.activation = activation;
    }

    fn forward(self, input: tensor) -> tensor {
        let z = (input @ self.weights) + self.biases;
        return self.activate(z);
    }

    fn activate(self, x: tensor) -> tensor {
        return match self.activation {
            "relu"    => tensor_relu(x),
            "sigmoid" => tensor_sigmoid(x),
            "tanh"    => tensor_tanh(x),
            "softmax" => tensor_softmax(x),
            "gelu"    => tensor_gelu(x),
            "silu"    => tensor_silu(x),
            "mish"    => tensor_mish(x),
            _         => x,
        };
    }
}
```

### 2.2 Activation Functions

```wclang
tensor_relu(x);       // max(0, x)
tensor_sigmoid(x);    // 1/(1 + exp(-x))
tensor_tanh(x);       // tanh(x)
tensor_softmax(x);    // exp(x) / sum(exp(x))
tensor_gelu(x);       // 0.5 * x * (1 + tanh(sqrt(2/pi) * (x + 0.044715 * x^3)))
tensor_silu(x);       // x * sigmoid(x) (Swish)
tensor_mish(x);       // x * tanh(softplus(x))
tensor_leaky_relu(x, 0.01);  // x if x > 0 else 0.01 * x
tensor_elu(x, 1.0);           // x if x > 0 else alpha * (exp(x) - 1)
```

### 2.3 Convolution Layers

```wclang
// 2D Convolution
let conv_out = conv2d(image, kernel, stride=1, padding=1);

// Depthwise convolution
let dw_out = depthwise_conv2d(image, kernel, stride=1);

// Transposed convolution
let deconv_out = conv2d_transpose(image, kernel, stride=2, padding=1);

// Max pooling
let pooled = max_pool2d(conv_out, kernel_size=2, stride=2);

// Average pooling
let avg_pooled = avg_pool2d(conv_out, kernel_size=2, stride=2);
```

### 2.4 Normalization Layers

```wclang
let normed = batch_norm(x, mean, var, gamma, beta, eps=1e-5);
let ln = layer_norm(x, [n_channels], eps=1e-5);
let gn = group_norm(x, num_groups=4, eps=1e-5);
let in_ = instance_norm(x, eps=1e-5);
```

### 2.5 Dropout

```wclang
fn dropout(x: tensor, rate: float) -> tensor {
    let mask = tensor_rand(x.shape()) > rate;
    return x * mask / (1.0 - rate);  // Inverted dropout
}
```

---

## 3. Auto-Differentiation (Autograd)

### 3.1 Gradient Tracking

```wclang
let x = tensor[[1.0, 2.0], [3.0, 4.0]];
// Enable gradient tracking
x.requires_grad = true;

// Forward pass
let y = x @ tensor[[1.0, 0.0], [0.0, 1.0]];

// Backward pass
y.backward();

// Access gradients
print(x.grad);  // Gradient of loss w.r.t. x
```

### 3.2 Neural Network Training

```wclang
fn train_step(model: Model, input: tensor, target: tensor, lr: float) -> float {
    // Forward
    let output = model.forward(input);

    // Loss (MSE)
    let loss = tensor_mean((output - target) * (output - target));

    // Backward
    loss.backward();

    // Gradient descent step
    for param in model.parameters() {
        param.data = param.data - lr * param.grad;
        param.grad = tensor_zeros(param.grad.shape());
    }

    return tensor_sum(loss);
}
```

---

## 4. Optimizers

### 4.1 SGD

```wclang
fn sgd_update(params: [tensor], grads: [tensor], lr: float) {
    for i, param in params {
        let update = grads[i] * lr;
        param = param - update;
    }
}
```

### 4.2 Adam

```wclang
class AdamOptimizer {
    let lr: float;
    let beta1: float;
    let beta2: float;
    let epsilon: float;
    let m: [tensor];  // First moment
    let v: [tensor];  // Second moment
    let t: int;

    init(params: [tensor], lr: float = 0.001) {
        self.lr = lr;
        self.beta1 = 0.9;
        self.beta2 = 0.999;
        self.epsilon = 1e-8;
        self.t = 0;

        self.m = params |> map(|p| tensor_zeros(p.shape()));
        self.v = params |> map(|p| tensor_zeros(p.shape()));
    }

    fn step(self, params: [tensor], grads: [tensor]) {
        self.t = self.t + 1;
        let lr_t = self.lr * math_sqrt(1.0 - self.beta2 ** self.t) / (1.0 - self.beta1 ** self.t);

        for i, (param, grad) in params, grads {
            // Update biased first moment
            self.m[i] = self.beta1 * self.m[i] + (1.0 - self.beta1) * grad;
            // Update biased second moment
            self.v[i] = self.beta2 * self.v[i] + (1.0 - self.beta2) * grad * grad;
            // Compute bias-corrected step
            let m_hat = self.m[i] / (1.0 - self.beta1 ** self.t);
            let v_hat = self.v[i] / (1.0 - self.beta2 ** self.t);
            // Update parameter
            param = param - lr_t * m_hat / (tensor_sqrt(v_hat) + self.epsilon);
        }
    }
}
```

---

## 5. Data Science Pipeline

### 5.1 DataFrame Operations

```wclang
// Load data
let data = csv_read("dataset.csv");

// Filter rows
let filtered = df_filter(data, "age", ">", 18);

// Sort
let sorted = df_sort(filtered, "score", false);

// Group
let by_category = df_group(sorted, "category");

// Statistical summary
let stats = df_describe(data);

// Select columns
let selected = df_select(data, ["name", "age", "score"]);

// Join
let joined = df_join(users, orders, "user_id");
```

### 5.2 Signal Processing

```wclang
// Fourier transform
let fft_result = fft(signal);

// Filter
let filtered = low_pass_filter(signal, cutoff_freq);

// Resample
let resampled = resample(signal, new_rate);
```

### 5.3 Statistics

```wclang
// Descriptive statistics
let mean = math_mean(data);
let std = math_std(data);
let median = median(data);
let variance = variance(data);

// Hypothesis testing
let result = ttest(group_a, group_b);
let p_value = result["p_value"];

// Correlation
let corr = correlation(x, y);
```

---

## 6. Scientific Computing

### 6.1 Linear Algebra

```wclang
// Solve linear system Ax = b
let x = linalg_solve(A, b);

// Eigenvalue decomposition
let [eigenvalues, eigenvectors] = linalg_eig(A);

// SVD
let [U, S, V] = linalg_svd(A);

// QR decomposition
let [Q, R] = linalg_qr(A);
```

### 6.2 Calculus

```wclang
// Numerical integration
let area = integrate(|x| math_sin(x), 0.0, math_pi());

// ODE solver
let solution = ode_solve(|t, y| -y, initial_y=1.0, t_span=[0.0, 10.0]);

// Gradient
let grad = gradient(|x| x[0] * x[0] + x[1] * x[1], initial_point);
```

### 6.3 Optimization

```wclang
// Find minimum
let result = optimize_gd(|x| (x[0] - 1.0) ** 2 + (x[1] - 2.0) ** 2, initial=[0.0, 0.0]);

// Conjugate gradient
let result = optimize_cg(|x| objective(x), |x| gradient(x), initial);

// L-BFGS
let result = optimize_lbfgs(|x| loss(x), |x| loss_grad(x), initial);
```
