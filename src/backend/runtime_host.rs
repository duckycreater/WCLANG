use std::ffi::CStr;
use std::os::raw::{c_char};
use std::thread;
use std::sync::mpsc::{channel, Sender, Receiver};
use std::ffi::CString;

#[no_mangle]
pub extern "C" fn wc_print(s: *const c_char) {
    if s.is_null() { return; }
    let c = unsafe { CStr::from_ptr(s) };
    let str_slice = c.to_str().unwrap_or("");
    println!("{}", str_slice);
}

#[no_mangle]
pub extern "C" fn wc_strdup(s: *const c_char) -> *mut c_char {
    if s.is_null() { return std::ptr::null_mut(); }
    let c = unsafe { CStr::from_ptr(s) };
    let bytes = c.to_bytes_with_nul().to_vec();
    let mut boxed = bytes.into_boxed_slice();
    let ptr = boxed.as_mut_ptr();
    std::mem::forget(boxed);
    ptr as *mut c_char
}

#[no_mangle]
pub extern "C" fn wc_i64_to_string(x: i64) -> *mut c_char {
    let s = x.to_string();
    let c = CString::new(s).unwrap();
    let mut bytes = c.into_bytes_with_nul().into_boxed_slice();
    let ptr = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    ptr as *mut c_char
}

#[no_mangle]
pub extern "C" fn wc_f64_to_string(x: f64) -> *mut c_char {
    let s = x.to_string();
    let c = CString::new(s).unwrap();
    let mut bytes = c.into_bytes_with_nul().into_boxed_slice();
    let ptr = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    ptr as *mut c_char
}

#[no_mangle]
pub extern "C" fn wc_bool_to_string(x: bool) -> *mut c_char {
    let s = if x { "true" } else { "false" }.to_string();
    let c = CString::new(s).unwrap();
    let mut bytes = c.into_bytes_with_nul().into_boxed_slice();
    let ptr = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    ptr as *mut c_char
}

#[no_mangle]
pub extern "C" fn wc_spawn_thread() {
    thread::spawn(|| {});
}

pub struct Channel<T> { pub tx: Sender<T>, pub rx: Receiver<T> }

impl<T> Channel<T> {
    pub fn new() -> Self { let (tx, rx) = channel(); Self { tx, rx } }
}
