#![cfg(feature = "python")]
use pyo3::prelude::*;
use crate::backend::ast_nodes::{Program, TopLevelDecl};
use crate::backend::aot::Aot;

#[pyfunction]
fn write_object_from_json(json: &str, module_name: &str, out_path: &str) -> PyResult<()> {
    let prog: Program = serde_json::from_str(json).map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?;
    let decls: Vec<TopLevelDecl> = match prog { Program::Program(d) => d };
    Aot::write_object(&decls, module_name, out_path);
    Ok(())
}

#[pymodule]
fn wc_compiler_py(_py: Python, m: &PyModule) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(write_object_from_json, m)?)?;
    Ok(())
}
