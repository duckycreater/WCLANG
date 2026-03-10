use std::ffi::{CStr};
use std::os::raw::c_char;
use serde_json::from_str;
use crate::backend::ast_nodes::{Program, TopLevelDecl};
use crate::backend::aot::Aot;
use std::ffi::CString;

#[no_mangle]
pub extern "C" fn wc_aot_write_object_from_json(json: *const c_char, module_name: *const c_char, out_path: *const c_char) -> i32 {
    if json.is_null() || module_name.is_null() || out_path.is_null() { return -1; }
    let j = unsafe { CStr::from_ptr(json) };
    let m = unsafe { CStr::from_ptr(module_name) };
    let o = unsafe { CStr::from_ptr(out_path) };
    let js = j.to_str().unwrap_or("");
    let ms = m.to_str().unwrap_or("");
    let os = o.to_str().unwrap_or("");

    let prog: Program = match from_str(js) { Ok(p) => p, Err(_) => return -2 };
    let decls: Vec<TopLevelDecl> = match prog { Program::Program(d) => d };

    Aot::write_object(&decls, ms, os);
    0
}

#[no_mangle]
pub extern "C" fn wc_emit_c_header_from_json(json: *const c_char) -> *mut c_char {
    if json.is_null() { return std::ptr::null_mut(); }
    let j = unsafe { CStr::from_ptr(json) };
    let js = j.to_str().unwrap_or("");
    let prog: Program = match from_str(js) { Ok(p) => p, Err(_) => return std::ptr::null_mut() };
    let decls: Vec<TopLevelDecl> = match prog { Program::Program(d) => d };
    let mut out = String::new();
    out.push_str("#pragma once\nextern \"C\" {\n");
    for d in decls.iter() {
        if let TopLevelDecl::FuncDecl(fd) = d {
            let ret = fd.return_type.as_ref().map(|t| t.to_string()).unwrap_or("void".to_string());
            let rt = map_c_type(&ret);
            let mut sig = format!("{} {}(", rt, fd.name);
            let mut first = true;
            for p in fd.params.iter() {
                if !first { sig.push_str(", "); } else { first = false; }
                let typ_s = p.typ.to_string();
                let pt = map_c_type(&typ_s);
                sig.push_str(&format!("{} {}", pt, p.name));
            }
            sig.push_str(");\n");
            out.push_str(&sig);
        }
    }
    out.push_str("}\n");
    let c = CString::new(out).unwrap();
    c.into_raw()
}

fn map_c_type(wc: &str) -> &str {
    match wc {
        "int" => "long long",
        "float" => "double",
        "bool" => "bool",
        "string" => "char*",
        "void" => "void",
        _ => "void*",
    }
}
