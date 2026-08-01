// src/polyglot/bridges/python.rs
//! # Python Bridge
//!
//! Bidirectional bridge between WClang and Python using PyO3 0.22.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyBytes, PyTuple, PyString};
use std::collections::HashMap;

use crate::polyglot::runtime_value::{RuntimeValue, PyHandle, TensorHandle};
use crate::polyglot::error_handling::{PolyglotError, Result};

pub struct PythonBridge {
    modules: HashMap<String, Py<PyAny>>,
    search_paths: Vec<String>,
}

impl PythonBridge {
    pub fn new() -> Self {
        PythonBridge {
            modules: HashMap::new(),
            search_paths: vec![],
        }
    }

    pub fn initialize(&mut self) -> Result<()> {
        pyo3::prepare_freethreaded_python();
        Python::with_gil(|py| {
            let sys = PyModule::import(py, "sys")
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "python".to_string(),
                    message: format!("Failed to import sys: {}", e),
                })?;
            let path = sys.getattr("path")
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "python".to_string(),
                    message: format!("Failed to get sys.path: {}", e),
                })?;
            for p in &self.search_paths {
                let _ = path.call_method1("append", (p,));
            }
            Ok(())
        })
    }

    pub fn add_search_path(&mut self, path: &str) {
        self.search_paths.push(path.to_string());
    }

    pub fn import(&mut self, module_path: &str) -> Result<()> {
        Python::with_gil(|py| {
            let module = PyModule::import(py, module_path)
                .map_err(|_| PolyglotError::ModuleNotFound {
                    lang: "python".to_string(),
                    module: module_path.to_string(),
                    error: "Module not found or import failed".to_string(),
                })?;
            self.modules.insert(module_path.to_string(), module.into());
            Ok(())
        })
    }

    pub fn get_attr(&self, module_path: &str, name: &str) -> Result<RuntimeValue> {
        Python::with_gil(|py| {
            let m = self.modules.get(module_path)
                .ok_or_else(|| PolyglotError::ModuleNotFound {
                    lang: "python".to_string(),
                    module: module_path.to_string(),
                    error: "Module not loaded".to_string(),
                })?;
            let obj = m.as_ref(py).getattr(name)
                .map_err(|e| PolyglotError::SymbolNotFound {
                    lang: "python".to_string(),
                    module: module_path.to_string(),
                    symbol: name.to_string(),
                    error: e.to_string(),
                })?;
            pyobject_to_runtime(obj)
        })
    }

    pub fn call(&self, func_path: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> {
        Python::with_gil(|py| {
            let parts: Vec<&str> = func_path.rsplitn(2, '.').collect();
            // rsplitn returns in REVERSE order: ["sin", "math"] for "math.sin"
            // So parts[0] = last segment, parts[1] = first segment
            let (module_name, func_name) = if parts.len() == 2 {
                (Some(parts[1]), parts[0])
            } else {
                (None, func_path)
            };

            let callable: Py<PyAny> = if let Some(mod_path) = module_name {
                if let Some(m) = self.modules.get(mod_path) {
                    m.as_ref(py).getattr(func_name)
                        .map_err(|e| PolyglotError::SymbolNotFound {
                            lang: "python".to_string(),
                            module: mod_path.to_string(),
                            symbol: func_name.to_string(),
                            error: e.to_string(),
                        })?
                        .into()
                } else {
                    let module = PyModule::import(py, mod_path)
                        .map_err(|e| PolyglotError::ModuleNotFound {
                            lang: "python".to_string(),
                            module: mod_path.to_string(),
                            error: e.to_string(),
                        })?;
                    module.getattr(func_name)
                        .map_err(|e| PolyglotError::SymbolNotFound {
                            lang: "python".to_string(),
                            module: mod_path.to_string(),
                            symbol: func_name.to_string(),
                            error: e.to_string(),
                        })?
                        .into()
                }
            } else {
                let builtins = PyModule::import(py, "builtins")
                    .map_err(|e| PolyglotError::BridgeError {
                        lang: "python".to_string(),
                        message: format!("Failed to import builtins: {}", e),
                    })?;
                builtins.getattr(func_name)
                    .map_err(|e| PolyglotError::SymbolNotFound {
                        lang: "python".to_string(),
                        module: "builtins".to_string(),
                        symbol: func_name.to_string(),
                        error: e.to_string(),
                    })?
                    .into()
            };

            let py_args: Vec<Py<PyAny>> = args.iter()
                .filter_map(|a| runtime_value_to_py(py, a).ok())
                .collect();
            let py_args_tuple = PyTuple::new(py, &py_args);

            let result = callable.as_ref(py).call1(py_args_tuple)
                .map_err(|e| PolyglotError::FunctionCallError {
                    lang: "python".to_string(),
                    function: func_path.to_string(),
                    error: e.to_string(),
                })?;

            pyobject_to_runtime(result)
        })
    }

    pub fn load_module(&mut self, path: &str) -> Result<()> {
        if path.ends_with(".py") || path.contains('/') || path.contains('\\') {
            self.import_file(path)
        } else {
            self.import(path)
        }
    }

    fn import_file(&mut self, path: &str) -> Result<()> {
        Python::with_gil(|py| {
            let code = std::fs::read_to_string(path)
                .map_err(|e| PolyglotError::ModuleNotFound {
                    lang: "python".to_string(),
                    module: path.to_string(),
                    error: format!("Failed to read file: {}", e),
                })?;
            let module_name = std::path::Path::new(path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("__main__");
            let module = PyModule::from_code(py, &code, module_name, module_name)
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "python".to_string(),
                    message: format!("Failed to compile Python file: {}", e),
                })?;
            let name = module_name.to_string();
            self.modules.insert(name, module.into());
            Ok(())
        })
    }

    pub fn is_module_loaded(&self, module_path: &str) -> bool {
        self.modules.contains_key(module_path)
    }
}

impl Default for PythonBridge {
    fn default() -> Self { Self::new() }
}

fn pyobject_to_runtime(obj: &PyAny) -> Result<RuntimeValue> {
    if obj.is_none() { return Ok(RuntimeValue::Null); }
    if let Ok(v) = obj.extract::<bool>() { return Ok(RuntimeValue::Bool(v)); }
    if let Ok(v) = obj.extract::<i64>() { return Ok(RuntimeValue::Int(v)); }
    if let Ok(v) = obj.extract::<f64>() { return Ok(RuntimeValue::Float(v)); }
    if let Ok(v) = obj.extract::<String>() { return Ok(RuntimeValue::String(v)); }
    if let Ok(bytes) = obj.downcast::<PyBytes>() {
        return Ok(RuntimeValue::Bytes(bytes.as_bytes().to_vec()));
    }

    let type_name = obj.get_type().name()
        .map(|s| s.to_string())
        .unwrap_or_else(|_| "unknown".to_string());

    match type_name.as_str() {
        "list" => {
            if let Ok(list) = obj.downcast::<PyList>() {
                let items: Vec<RuntimeValue> = list.iter()
                    .filter_map(|item| pyobject_to_runtime(item).ok())
                    .collect();
                return Ok(RuntimeValue::Array(items));
            }
            Ok(RuntimeValue::Python(PyHandle::new(obj as *const _ as u64)))
        }
        "tuple" => {
            if let Ok(tuple) = obj.downcast::<PyTuple>() {
                let items: Vec<RuntimeValue> = tuple.iter()
                    .filter_map(|item| pyobject_to_runtime(item).ok())
                    .collect();
                return Ok(RuntimeValue::Array(items));
            }
            Ok(RuntimeValue::Python(PyHandle::new(obj as *const _ as u64)))
        }
        "dict" => {
            if let Ok(dict) = obj.downcast::<PyDict>() {
                let mut map = std::collections::HashMap::new();
                for (k, v) in dict.iter() {
                    if let (Ok(key), Ok(val)) = (k.extract::<String>(), pyobject_to_runtime(v)) {
                        map.insert(key, val);
                    }
                }
                return Ok(RuntimeValue::Map(map));
            }
            Ok(RuntimeValue::Python(PyHandle::new(obj as *const _ as u64)))
        }
        "ndarray" => {
            let ptr = obj as *const _ as u64;
            let dtype = obj.getattr("dtype")
                .ok()
                .and_then(|d| d.getattr("name").ok())
                .and_then(|n| n.extract::<String>().ok())
                .unwrap_or_else(|| "unknown".to_string());
            Ok(RuntimeValue::Tensor(TensorHandle::new(ptr, vec![], &dtype, "python")))
        }
        "Tensor" => {
            let ptr = obj as *const _ as u64;
            Ok(RuntimeValue::Tensor(TensorHandle::new(ptr, vec![], "float32", "python")))
        }
        _ => Ok(RuntimeValue::Python(PyHandle::new(obj as *const _ as u64))),
    }
}

fn runtime_value_to_py<'py>(py: Python<'py>, val: &RuntimeValue) -> std::result::Result<Py<PyAny>, PyErr> {
    match val {
        RuntimeValue::Null => Ok(py.None()),
        RuntimeValue::Bool(b) => Ok(b.into_py(py)),
        RuntimeValue::Int(i) => Ok(i.into_py(py)),
        RuntimeValue::Float(f) => Ok(f.into_py(py)),
        RuntimeValue::String(s) => {
            let pystr = PyString::new(py, s);
            Ok(pystr.into_py(py))
        }
        RuntimeValue::Bytes(b) => {
            let pybytes = PyBytes::new(py, b);
            Ok(pybytes.into_py(py))
        }
        RuntimeValue::Array(arr) => {
            let items: Vec<Py<PyAny>> = arr.iter()
                .filter_map(|item| runtime_value_to_py(py, item).ok())
                .collect();
            let list = PyList::new(py, &items);
            Ok(list.into_py(py))
        }
        RuntimeValue::Map(map) => {
            let dict = PyDict::new(py);
            for (k, v) in map {
                let py_v = runtime_value_to_py(py, v)?;
                let py_k = PyString::new(py, k);
                let _ = dict.set_item(py_k, py_v.as_ref(py));
            }
            Ok(dict.into_py(py))
        }
        RuntimeValue::Tuple(tup) => {
            let mut items = Vec::new();
            for v in tup {
                items.push(runtime_value_to_py(py, v)?);
            }
            let tuple = PyTuple::new(py, &items);
            Ok(tuple.into_py(py))
        }
        RuntimeValue::Python(handle) => {
            let ptr = handle.ptr as *mut pyo3::ffi::PyObject;
            if ptr.is_null() { return Ok(py.None()); }
            Ok(unsafe { Py::from_owned_ptr(py, ptr) })
        }
        _ => Ok(py.None()),
    }
}

pub fn register_wclang_function(func: Py<PyAny>, name: &str) -> Result<()> {
    Python::with_gil(|py| {
        let builtins = PyModule::import(py, "builtins")
            .map_err(|e| PolyglotError::BridgeError {
                lang: "python".to_string(),
                message: format!("Failed to import builtins: {}", e),
            })?;
        builtins.setattr(name, func)
            .map_err(|e| PolyglotError::BridgeError {
                lang: "python".to_string(),
                message: format!("Failed to register function '{}': {}", name, e),
            })?;
        Ok(())
    })
}

impl crate::polyglot::bridges::LanguageBridge for PythonBridge {
    fn name(&self) -> &str { "python" }
    fn initialize(&mut self) -> Result<()> { self.initialize() }
    fn call(&mut self, func_name: &str, args: &[RuntimeValue]) -> Result<RuntimeValue> { PythonBridge::call(self, func_name, args) }
    fn load_module(&mut self, path: &str) -> Result<()> { self.load_module(path) }
    fn get_attr(&self, module: &str, name: &str) -> Result<RuntimeValue> { self.get_attr(module, name) }
    fn set_attr(&mut self, module: &str, name: &str, value: RuntimeValue) -> Result<()> {
        Python::with_gil(|py| {
            let m = self.modules.get(module)
                .ok_or_else(|| PolyglotError::ModuleNotFound {
                    lang: "python".to_string(),
                    module: module.to_string(),
                    error: "Module not loaded".to_string(),
                })?;
            let py_val = runtime_value_to_py(py, &value)
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "python".to_string(),
                    message: format!("Type conversion failed: {}", e),
                })?;
            m.as_ref(py).setattr(name, py_val.as_ref(py))
                .map_err(|e| PolyglotError::BridgeError {
                    lang: "python".to_string(),
                    message: format!("Failed to set attribute '{}': {}", name, e),
                })?;
            Ok(())
        })
    }
    fn is_module_loaded(&self, path: &str) -> bool { self.is_module_loaded(path) }
    fn shutdown(&mut self) -> Result<()> {
        self.modules.clear();
        Ok(())
    }
}
