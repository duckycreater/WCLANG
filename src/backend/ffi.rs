// WCLANG FFI - C Header Generation
// AOT compilation removed (requires LLVM/inkwell)

use std::ffi::CStr;
use std::os::raw::c_char;
use serde_json::from_str;
use crate::backend::ast_nodes::{Program, TopLevelDecl, WCType};
use std::ffi::CString;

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
