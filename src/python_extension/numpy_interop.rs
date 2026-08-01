//! WClang NumPy/PyTorch Interoperability
//!
//! This module provides bidirectional conversion between WClang Tensors
//! and NumPy arrays / PyTorch tensors.
//!
//! # Features
//!
//! - `tensor.from_numpy(py_array)` - Convert numpy.ndarray to WClang Tensor
//! - `tensor.to_numpy()` - Convert WClang Tensor to numpy.ndarray
//! - `tensor.to_torch()` - Convert WClang Tensor to torch.Tensor (if PyTorch available)
//!
//! # Usage
//!
//! ```python
//! from wclang.tensor import from_numpy, to_numpy, to_torch
//! import numpy as np
//!
//! # NumPy -> WClang
//! np_array = np.array([[1, 2], [3, 4]])
//! wc_tensor = from_numpy(np_array)
//!
//! # WClang -> NumPy
//! np_result = to_numpy(wc_tensor)
//!
//! # WClang -> PyTorch
//! torch_tensor = to_torch(wc_tensor)
//! ```

#[cfg(feature = "python")]
use pyo3::prelude::*;
#[cfg(feature = "python")]
use pyo3::types::{PyList, PyDict};
#[cfg(feature = "python")]
use pyo3::exceptions::PyValueError;

use crate::runtime::tensor::Tensor;
use std::collections::HashMap;

// ============================================================================
// Tensor Conversion
// ============================================================================

/// Convert a Python object to WClang Tensor
/// 
/// Supports:
/// - numpy.ndarray (if numpy is available)
/// - torch.Tensor (if torch is available)
/// - Dict with 'data' and 'shape' keys (internal format)
/// 
/// # Arguments
/// 
/// * `py_obj` - Python object to convert
/// 
/// # Returns
/// 
/// WClang Tensor
#[cfg(feature = "python")]
pub fn py_to_tensor(py_obj: &PyAny) -> Result<Tensor, String> {
    // Try numpy first
    if let Ok(numpy) = py_obj.getattr("__module__") {
        if let Ok(module) = numpy.extract::<String>() {
            if module.starts_with("numpy") {
                return numpy_to_tensor(py_obj);
            }
        }
    }
    
    // Try torch
    if let Ok(torch) = py_obj.getattr("__class__") {
        if let Ok(class_name) = torch.getattr("__name__") {
            if let Ok(name) = class_name.extract::<String>() {
                if name == "Tensor" {
                    return torch_to_tensor(py_obj);
                }
            }
        }
    }
    
    // Try dict format
    if let Ok(dict) = py_obj.downcast::<PyDict>() {
        return dict_to_tensor(dict);
    }
    
    Err("Unsupported type for tensor conversion. Expected numpy.ndarray, torch.Tensor, or dict with 'data' and 'shape'.".to_string())
}

/// Convert numpy.ndarray to WClang Tensor
#[cfg(feature = "python")]
fn numpy_to_tensor(py_array: &PyAny) -> Result<Tensor, String> {
    let gil = Python::acquire_gil();
    let py = gil.python();
    
    // Get shape
    let shape_obj = py_array.getattr("shape")
        .map_err(|e| format!("Failed to get numpy array shape: {}", e))?;
    let shape_tuple = shape_obj.downcast::<PyTuple>()
        .map_err(|_| "Shape is not a tuple")?;
    
    let mut shape: Vec<usize> = Vec::new();
    for item in shape_tuple.iter() {
        let val: usize = item.extract()
            .map_err(|e| format!("Failed to extract shape value: {}", e))?;
        shape.push(val);
    }
    
    // Get data - flatten array
    let flatten_method = py_array.getattr("flatten")
        .map_err(|e| format!("Failed to get flatten method: {}", e))?;
    let flat_array = flatten_method.call0()
        .map_err(|e| format!("Failed to flatten array: {}", e))?;
    
    // Get dtype
    let dtype_obj = py_array.getattr("dtype")
        .map_err(|e| format!("Failed to get dtype: {}", e))?;
    let dtype_name = dtype_obj.getattr("name")
        .map_err(|e| format!("Failed to get dtype name: {}", e))?;
    let dtype_str: String = dtype_name.extract()
        .unwrap_or_else(|_| "float64".to_string());
    
    // Convert to f64 data
    let data: Vec<f64> = match dtype_str.as_str() {
        "int32" => {
            let items: Vec<i32> = flat_array.extract()
                .map_err(|e| format!("Failed to extract int32 data: {}", e))?;
            items.into_iter().map(|v| v as f64).collect()
        }
        "int64" => {
            let items: Vec<i64> = flat_array.extract()
                .map_err(|e| format!("Failed to extract int64 data: {}", e))?;
            items.into_iter().map(|v| v as f64).collect()
        }
        "float32" => {
            let items: Vec<f32> = flat_array.extract()
                .map_err(|e| format!("Failed to extract float32 data: {}", e))?;
            items.into_iter().map(|v| v as f64).collect()
        }
        "float64" | _ => {
            let items: Vec<f64> = flat_array.extract()
                .map_err(|e| format!("Failed to extract float64 data: {}", e))?;
            items
        }
    };
    
    Ok(Tensor::new(data, shape))
}

/// Convert torch.Tensor to WClang Tensor
#[cfg(feature = "python")]
fn torch_to_tensor(torch_tensor: &PyAny) -> Result<Tensor, String> {
    let gil = Python::acquire_gil();
    let py = gil.python();
    
    // Detach and move to CPU if needed
    let tensor = if let Ok(device) = torch_tensor.getattr("device") {
        let device_str: String = device.extract().unwrap_or_else(|_| "cpu".to_string());
        if device_str != "cpu" {
            // Call .cpu() to move to CPU
            if let Ok(cpu_method) = torch_tensor.getattr("cpu") {
                cpu_method.call0().map_err(|e| format!("Failed to move tensor to CPU: {}", e))?
            } else {
                torch_tensor.to_object(py)
            }
        } else {
            torch_tensor.to_object(py)
        }
    } else {
        torch_tensor.to_object(py)
    };
    
    // Get shape
    let shape_obj = tensor.getattr("shape")
        .map_err(|e| format!("Failed to get torch tensor shape: {}", e))?;
    let shape_tuple = shape_obj.downcast::<PyTuple>()
        .map_err(|_| "Shape is not a tuple")?;
    
    let mut shape: Vec<usize> = Vec::new();
    for item in shape_tuple.iter() {
        let val: usize = item.extract()
            .map_err(|e| format!("Failed to extract shape value: {}", e))?;
        shape.push(val);
    }
    
    // Get data - flatten tensor
    let flatten_method = tensor.getattr("flatten")
        .map_err(|e| format!("Failed to get flatten method: {}", e))?;
    let flat_tensor = flatten_method.call0()
        .map_err(|e| format!("Failed to flatten tensor: {}", e))?;
    
    // Convert to numpy for extraction
    let numpy_method = flat_tensor.getattr("numpy")
        .map_err(|e| format!("Failed to get numpy method: {}", e))?;
    let numpy_array = numpy_method.call0()
        .map_err(|e| format!("Failed to convert to numpy: {}", e))?;
    
    // Extract data
    let data: Vec<f64> = numpy_array.extract()
        .map_err(|e| format!("Failed to extract data: {}", e))?;
    
    Ok(Tensor::new(data, shape))
}

/// Convert dict to WClang Tensor (internal format)
#[cfg(feature = "python")]
fn dict_to_tensor(dict: &PyDict) -> Result<Tensor, String> {
    let data: Vec<f64> = dict.get_item("data")
        .ok_or("Missing 'data' key")?
        .extract()
        .map_err(|e| format!("Failed to extract data: {}", e))?;
    
    let shape: Vec<usize> = dict.get_item("shape")
        .ok_or("Missing 'shape' key")?
        .extract()
        .map_err(|e| format!("Failed to extract shape: {}", e))?;
    
    Ok(Tensor::new(data, shape))
}

// ============================================================================
// WClang Tensor to Python
// ============================================================================

/// Convert WClang Tensor to numpy.ndarray
#[cfg(feature = "python")]
pub fn tensor_to_numpy(tensor: &Tensor) -> Result<Py<PyAny>, String> {
    let gil = Python::acquire_gil();
    let py = gil.python();
    
    // Import numpy
    let numpy = py.import("numpy")
        .map_err(|e| format!("Failed to import numpy: {}", e))?;
    
    // Create numpy array from data
    let data_tuple: Py<PyTuple> = PyTuple::new(py, &tensor.data.iter().map(|v| v.to_object(py)).collect::<Vec<_>>());
    
    let array = numpy.call_method("array", (data_tuple,), None)
        .map_err(|e| format!("Failed to create numpy array: {}", e))?;
    
    // Reshape if needed
    if tensor.shape.len() > 1 || (tensor.shape.len() == 1 && tensor.shape[0] > 1) {
        let shape_tuple: Py<PyTuple> = PyTuple::new(py, &tensor.shape.iter().map(|v| v.to_object(py)).collect::<Vec<_>>());
        array = array.call_method("reshape", (shape_tuple,), None)
            .map_err(|e| format!("Failed to reshape array: {}", e))?;
    }
    
    Ok(array.into())
}

/// Convert WClang Tensor to torch.Tensor
#[cfg(feature = "python")]
pub fn tensor_to_torch(tensor: &Tensor) -> Result<Py<PyAny>, String> {
    let gil = Python::acquire_gil();
    let py = gil.python();
    
    // Import torch
    let torch = match py.import("torch") {
        Ok(t) => t,
        Err(e) => return Err(format!("PyTorch not available: {}. Install with: pip install torch", e)),
    };
    
    // Create numpy array first
    let numpy_array = tensor_to_numpy(tensor)?;
    let numpy_obj = numpy_array.as_ref(py);
    
    // Convert numpy to torch
    let tensor_obj = torch.call_method1("from_numpy", (numpy_obj,),)
        .map_err(|e| format!("Failed to create torch tensor from numpy: {}", e))?;
    
    // Make contiguous and clone to ensure no numpy dependency
    if let Ok(contiguous) = tensor_obj.getattr("contiguous") {
        if let Ok(result) = contiguous.call_method0() {
            if let Ok(cloned) = result.getattr("clone") {
                return cloned.call_method0()
                    .map_err(|e| format!("Failed to clone tensor: {}", e))
                    .map(|r| r.into());
            }
        }
    }
    
    Ok(tensor_obj.into())
}

// ============================================================================
// PyO3 Module - Tensor Functions
// ============================================================================

#[cfg(feature = "python")]
#[pyfunction]
pub fn tensor_from_numpy(py_array: &PyAny) -> PyResult<Py<PyDict>> {
    let tensor = py_to_tensor(py_array)
        .map_err(|e| PyValueError::new_err(format!("Failed to convert numpy array: {}", e)))?;
    
    let gil = Python::acquire_gil();
    let py = gil.python();
    
    let dict = PyDict::new(py);
    dict.set_item("shape", &tensor.shape)?;
    dict.set_item("data", &tensor.data)?;
    dict.set_item("_type", "tensor")?;
    
    Ok(dict.into())
}

#[cfg(feature = "python")]
#[pyfunction]
pub fn tensor_to_numpy_py(tensor_dict: &PyAny) -> PyResult<Py<PyAny>> {
    let gil = Python::acquire_gil();
    let py = gil.python();
    
    // Extract tensor from dict
    let data: Vec<f64> = tensor_dict.get_item("data")
        .ok_or_else(|| PyValueError::new_err("Missing 'data' key"))?
        .extract()
        .map_err(|_| PyValueError::new_err("Invalid 'data' format"))?;
    
    let shape: Vec<usize> = tensor_dict.get_item("shape")
        .ok_or_else(|| PyValueError::new_err("Missing 'shape' key"))?
        .extract()
        .map_err(|_| PyValueError::new_err("Invalid 'shape' format"))?;
    
    let tensor = Tensor::new(data, shape);
    
    tensor_to_numpy(&tensor)
        .map_err(|e| PyValueError::new_err(e))
        .map(|r| r.as_ref(py).to_object(py))
}

#[cfg(feature = "python")]
#[pyfunction]
pub fn tensor_to_torch_py(tensor_dict: &PyAny) -> PyResult<Py<PyAny>> {
    let gil = Python::acquire_gil();
    let py = gil.python();
    
    // Extract tensor from dict
    let data: Vec<f64> = tensor_dict.get_item("data")
        .ok_or_else(|| PyValueError::new_err("Missing 'data' key"))?
        .extract()
        .map_err(|_| PyValueError::new_err("Invalid 'data' format"))?;
    
    let shape: Vec<usize> = tensor_dict.get_item("shape")
        .ok_or_else(|| PyValueError::new_err("Missing 'shape' key"))?
        .extract()
        .map_err(|_| PyValueError::new_err("Invalid 'shape' format"))?;
    
    let tensor = Tensor::new(data, shape);
    
    tensor_to_torch(&tensor)
        .map_err(|e| PyValueError::new_err(e))
        .map(|r| r.as_ref(py).to_object(py))
}

// ============================================================================
// PyO3 Tensor Module
// ============================================================================

#[cfg(feature = "python")]
#[pymodule]
#[pyo3(name = "wclang.tensor")]
pub mod tensor_module(_py: Python, m: &PyModule) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(tensor_from_numpy, m)?)?;
    m.add_function(wrap_pyfunction!(tensor_to_numpy_py, m)?)?;
    m.add_function(wrap_pyfunction!(tensor_to_torch_py, m)?)?;
    Ok(())
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Check if a Python object is a numpy array
#[cfg(feature = "python")]
pub fn is_numpy_array(py_obj: &PyAny) -> bool {
    if let Ok(module) = py_obj.getattr("__module__") {
        if let Ok(module_str) = module.extract::<String>() {
            return module_str.starts_with("numpy");
        }
    }
    false
}

/// Check if a Python object is a torch tensor
#[cfg(feature = "python")]
pub fn is_torch_tensor(py_obj: &PyAny) -> bool {
    if let Ok(class) = py_obj.getattr("__class__") {
        if let Ok(name) = class.getattr("__name__") {
            if let Ok(name_str) = name.extract::<String>() {
                return name_str == "Tensor";
            }
        }
    }
    false
}

/// Get tensor info as a string
pub fn tensor_info(tensor: &Tensor) -> String {
    format!(
        "Tensor(shape={:?}, size={}, dtype=f64)",
        tensor.shape,
        tensor.data.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_tensor_info() {
        let tensor = Tensor::new(vec![1.0, 2.0, 3.0], vec![3]);
        assert_eq!(tensor_info(&tensor), "Tensor(shape=[3], size=3, dtype=f64)");
    }
    
    #[test]
    fn test_tensor_creation() {
        let tensor = Tensor::zeros(vec![2, 3]);
        assert_eq!(tensor.shape, vec![2, 3]);
        assert_eq!(tensor.data.len(), 6);
    }
    
    #[test]
    fn test_matmul() {
        let a = Tensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]);
        let b = Tensor::new(vec![5.0, 6.0, 7.0, 8.0], vec![2, 2]);
        let c = a.matmul(&b);
        assert_eq!(c.shape, vec![2, 2]);
        assert_eq!(c.data, vec![19.0, 22.0, 43.0, 50.0]);
    }
}
