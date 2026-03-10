
use rayon::prelude::*;

#[derive(Debug, Clone, PartialEq)]
pub struct Tensor {
    pub data: Vec<f64>,
    pub shape: Vec<usize>,
}

impl Tensor {
    pub fn new(data: Vec<f64>, shape: Vec<usize>) -> Self {
        let len: usize = shape.iter().product();
        if data.len() != len {
            panic!("Tensor data length {} does not match shape {:?}", data.len(), shape);
        }
        Tensor { data, shape }
    }

    // MATLAB-like constructors
    pub fn zeros(shape: Vec<usize>) -> Self {
        let len: usize = shape.iter().product();
        Tensor { data: vec![0.0; len], shape }
    }

    pub fn ones(shape: Vec<usize>) -> Self {
        let len: usize = shape.iter().product();
        Tensor { data: vec![1.0; len], shape }
    }

    pub fn eye(n: usize) -> Self {
        let mut data = vec![0.0; n * n];
        for i in 0..n { data[i * n + i] = 1.0; }
        Tensor { data, shape: vec![n, n] }
    }

    pub fn randn(shape: Vec<usize>) -> Self {
        use std::time::{SystemTime, UNIX_EPOCH};
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64;
        let len: usize = shape.iter().product();
        let data: Vec<f64> = (0..len).map(|i| {
            let x = ((seed.wrapping_mul(i as u64 + 1)) % 10000) as f64 / 10000.0;
            x * 2.0 - 1.0 // Range [-1, 1]
        }).collect();
        Tensor { data, shape }
    }

    // Transpose (2D only)
    pub fn transpose(&self) -> Tensor {
        assert_eq!(self.shape.len(), 2, "Transpose only for 2D");
        let (rows, cols) = (self.shape[0], self.shape[1]);
        let mut data = vec![0.0; rows * cols];
        for i in 0..rows {
            for j in 0..cols {
                data[j * rows + i] = self.data[i * cols + j];
            }
        }
        Tensor { data, shape: vec![cols, rows] }
    }

    // Element-wise operations
    pub fn add(&self, other: &Tensor) -> Tensor {
        assert_eq!(self.shape, other.shape, "Shape mismatch for add");
        let data: Vec<f64> = self.data.par_iter()
            .zip(other.data.par_iter())
            .map(|(a, b)| a + b)
            .collect();
        Tensor { data, shape: self.shape.clone() }
    }

    pub fn mul_scalar(&self, scalar: f64) -> Tensor {
        let data: Vec<f64> = self.data.par_iter().map(|x| x * scalar).collect();
        Tensor { data, shape: self.shape.clone() }
    }

    // Parallel Matrix Multiplication (C++ Performance)
    pub fn matmul(&self, other: &Tensor) -> Tensor {
        if self.shape.len() != 2 || other.shape.len() != 2 {
            panic!("MatMul only supports 2D tensors");
        }
        let (rows_a, cols_a) = (self.shape[0], self.shape[1]);
        let (rows_b, cols_b) = (other.shape[0], other.shape[1]);

        if cols_a != rows_b {
            panic!("Dimension mismatch: {}x{} @ {}x{}", rows_a, cols_a, rows_b, cols_b);
        }

        // Parallel row computation using Rayon
        let result_data: Vec<f64> = (0..rows_a)
            .into_par_iter()
            .flat_map(|i| {
                let mut row_result = vec![0.0; cols_b];
                for k in 0..cols_a {
                    let a_val = self.data[i * cols_a + k];
                    for j in 0..cols_b {
                        row_result[j] += a_val * other.data[k * cols_b + j];
                    }
                }
                row_result
            })
            .collect();

        Tensor { shape: vec![rows_a, cols_b], data: result_data }
    }

    // Activation functions (Neural Network)
    pub fn relu(&self) -> Tensor {
        let data: Vec<f64> = self.data.par_iter().map(|x| x.max(0.0)).collect();
        Tensor { data, shape: self.shape.clone() }
    }

    pub fn sigmoid(&self) -> Tensor {
        let data: Vec<f64> = self.data.par_iter().map(|x| 1.0 / (1.0 + (-x).exp())).collect();
        Tensor { data, shape: self.shape.clone() }
    }

    pub fn softmax(&self) -> Tensor {
        let max_val = self.data.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let exp_data: Vec<f64> = self.data.iter().map(|x| (x - max_val).exp()).collect();
        let sum: f64 = exp_data.iter().sum();
        let data: Vec<f64> = exp_data.iter().map(|x| x / sum).collect();
        Tensor { data, shape: self.shape.clone() }
    }

    // Sum and Mean
    pub fn sum(&self) -> f64 {
        self.data.par_iter().sum()
    }

    pub fn mean(&self) -> f64 {
        self.sum() / self.data.len() as f64
    }
}

// C ABI for LLVM codegen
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

