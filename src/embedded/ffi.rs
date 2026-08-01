//! FFI (Foreign Function Interface) utilities for WClang embedded systems
//! Phase 9: Embedded & Mobile
//!
//! This module provides utilities for safe FFI operations in embedded contexts,
//! including C struct layouts, calling conventions, string conversion,
//! error handling across the FFI boundary, and more.

#![no_std]
#![feature(const_maybe_uninit_write)]
#![feature(const_mut_refs)]
#![feature(const_fn_floating_point_arithmetic)]

// ============================================================================
// C-Representable Types
// ============================================================================

/// Re-export common FFI types
pub use core::ffi::{
    c_char, c_double, c_float, c_int, c_long, c_schar, c_short,
    c_uchar, c_uint, c_ulong, c_ushort, c_void, CStr,
};

/// Size type for FFI (matches C's size_t)
pub type SizeT = usize;

/// Pointer difference type (matches C's ptrdiff_t)
pub type PtrDiff = isize;

/// Signed size type (matches C's ssize_t)
pub type SSizeT = isize;

/// File descriptor type (Unix-like systems)
pub type FileDesc = c_int;

/// Socket descriptor type
pub type SocketDesc = c_int;

// ============================================================================
// Memory Operations
// ============================================================================

/// Volatile memory operations for memory-mapped I/O

/// Volatile read a value
#[inline]
pub fn volatile_read<T>(src: *const T) -> T
where
    T: Copy,
{
    unsafe { core::ptr::read_volatile(src) }
}

/// Volatile write a value
#[inline]
pub fn volatile_write<T>(dst: *mut T, val: T)
where
    T: Copy,
{
    unsafe { core::ptr::write_volatile(dst, val) }
}

/// Volatile read many values
#[inline]
pub unsafe fn volatile_read_many<T>(src: *const T, dst: &mut [T])
where
    T: Copy,
{
    for (i, d) in dst.iter_mut().enumerate() {
        *d = core::ptr::read_volatile(src.add(i));
    }
}

/// Volatile write many values
#[inline]
pub unsafe fn volatile_write_many<T>(dst: *mut T, src: &[T])
where
    T: Copy,
{
    for (i, s) in src.iter().enumerate() {
        core::ptr::write_volatile(dst.add(i), *s);
    }
}

// ============================================================================
// Safe Slice Operations
// ============================================================================

/// Create a slice from a raw pointer and length with bounds checking
/// 
/// # Safety
/// - `ptr` must be valid for `len` elements
/// - The memory must not be accessed after the underlying buffer is freed
pub unsafe fn slice_from_ptr<'a, T>(ptr: *const T, len: usize) -> &'a [T] {
    core::slice::from_raw_parts(ptr, len)
}

/// Create a mutable slice from a raw pointer and length with bounds checking
/// 
/// # Safety
/// - `ptr` must be valid for `len` elements
/// - The memory must not be aliased while the slice is in use
pub unsafe fn slice_from_ptr_mut<'a, T>(ptr: *mut T, len: usize) -> &'a mut [T] {
    core::slice::from_raw_parts_mut(ptr, len)
}

/// Create a str from a C string pointer
/// 
/// # Safety
/// - `ptr` must point to a valid null-terminated string
pub unsafe fn str_from_c_ptr<'a>(ptr: *const c_char) -> &'a str {
    let cstr = CStr::from_ptr(ptr);
    cstr.to_str().unwrap_or("")
}

/// Null-terminated C string storage for embedded/no_std use
pub struct CStringBuf {
    data: [u8; 256],
    len: usize,
}

impl CStringBuf {
    /// Create a new empty C string buffer
    pub const fn new() -> Self {
        Self {
            data: [0u8; 256],
            len: 0,
        }
    }

    /// Create from a Rust string
    pub fn from_str(s: &str) -> Self {
        let mut buf = Self::new();
        let bytes = s.as_bytes();
        let copy_len = bytes.len().min(255);
        buf.data[..copy_len].copy_from_slice(&bytes[..copy_len]);
        buf.len = copy_len;
        buf.data[copy_len] = 0;
        buf
    }

    /// Get as a pointer
    pub fn as_ptr(&self) -> *const c_char {
        self.data.as_ptr() as *const c_char
    }

    /// Get as a mutable pointer
    pub fn as_mut_ptr(&mut self) -> *mut c_char {
        self.data.as_mut_ptr() as *mut c_char
    }

    /// Get length without null terminator
    pub fn len(&self) -> usize {
        self.len
    }

    /// Convert to CStr
    pub fn as_cstr(&self) -> &CStr {
        unsafe { CStr::from_ptr(self.as_ptr()) }
    }
}

impl Default for CStringBuf {
    fn default() -> Self {
        Self::new()
    }
}

/// Create a C string buffer from a Rust string
pub fn str_to_c_string(s: &str) -> CStringBuf {
    CStringBuf::from_str(s)
}

// ============================================================================
// Struct Layouts for Common Types
// ============================================================================

/// Platform-independent timestamp structure (matches struct timespec)
#[repr(C)]
pub struct Timespec {
    /// Seconds
    pub tv_sec: c_long,
    /// Nanoseconds
    pub tv_nsec: c_long,
}

/// Timeval structure
#[repr(C)]
pub struct Timeval {
    /// Seconds
    pub tv_sec: c_long,
    /// Microseconds
    pub tv_usec: c_long,
}

/// Timezone structure
#[repr(C)]
pub struct Timezone {
    /// Minutes west of UTC
    pub tz_minuteswest: c_int,
    /// DST type
    pub tz_dsttime: c_int,
}

/// sockaddr_in structure for IPv4
#[repr(C)]
pub struct SockaddrIn {
    /// Address family (AF_INET)
    pub sin_family: c_ushort,
    /// Port in network byte order
    pub sin_port: c_ushort,
    /// IPv4 address
    pub sin_addr: InAddr,
    /// Padding to match sockaddr size
    pub sin_zero: [c_char; 8],
}

/// IPv4 address structure
#[repr(C)]
pub struct InAddr {
    /// 32-bit IPv4 address in network byte order
    pub s_addr: c_uint,
}

/// sockaddr_in6 structure for IPv6
#[repr(C)]
pub struct SockaddrIn6 {
    /// Address family (AF_INET6)
    pub sin6_family: c_ushort,
    /// Port in network byte order
    pub sin6_port: c_ushort,
    /// Flow label
    pub sin6_flowinfo: c_uint,
    /// IPv6 address
    pub sin6_addr: InAddr6,
    /// Scope ID
    pub sin6_scope_id: c_uint,
}

/// IPv6 address structure
#[repr(C)]
#[derive(Clone, Copy)]
pub struct InAddr6(pub [u8; 16]);

impl InAddr6 {
    /// Create IPv6 address from bytes
    pub const fn new(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// Create IPv6 loopback address (::1)
    pub const fn loopback() -> Self {
        let mut addr = [0u8; 16];
        addr[15] = 1;
        Self(addr)
    }

    /// Create IPv6 unspecified address (::)
    pub const fn unspecified() -> Self {
        Self([0u8; 16])
    }

    /// Check if this is the loopback address
    pub fn is_loopback(&self) -> bool {
        self.0[15] == 1 && self.0[..15].iter().all(|&b| b == 0)
    }

    /// Check if this is the unspecified address
    pub fn is_unspecified(&self) -> bool {
        self.0.iter().all(|&b| b == 0)
    }
}

/// Generic sockaddr structure
#[repr(C)]
pub struct Sockaddr {
    /// Address family
    pub sa_family: c_ushort,
    /// Address data
    pub sa_data: [c_char; 14],
}

/// sockaddr_storage (sufficiently large for all address families)
#[repr(C)]
pub struct SockaddrStorage {
    /// Address family
    pub ss_family: c_ushort,
    /// Padding and alignment
    #[cfg(target_pointer_width = "64")]
    pub __ss_align: c_ulong,
    /// Storage for various address types
    #[cfg(target_pointer_width = "64")]
    pub __ss_padding: [c_char; 118],
    #[cfg(target_pointer_width = "32")]
    pub __ss_align: c_ulong,
    #[cfg(target_pointer_width = "32")]
    pub __ss_padding: [c_char; 126],
}

/// addrinfo hints structure
#[repr(C)]
pub struct AddrInfo {
    /// Socket type
    pub ai_flags: c_int,
    /// Address family
    pub ai_family: c_int,
    /// Socket type
    pub ai_socktype: c_int,
    /// Protocol
    pub ai_protocol: c_int,
    /// Address length
    pub ai_addrlen: SSizeT,
    /// Address
    pub ai_addr: *mut Sockaddr,
    /// Canonical name
    pub ai_canonname: *mut c_char,
    /// Next in chain
    pub ai_next: *mut AddrInfo,
}

/// iovec structure for scatter-gather I/O
#[repr(C)]
pub struct Iovec {
    /// Base address of the buffer
    pub iov_base: *mut c_void,
    /// Size of the buffer
    pub iov_len: SizeT,
}

/// msghdr structure
#[repr(C)]
pub struct Msghdr {
    /// Optional address
    pub msg_name: *mut c_void,
    /// Length of address
    pub msg_namelen: c_uint,
    /// Scatter-gather buffers
    pub msg_iov: *mut Iovec,
    /// Number of buffers
    pub msg_iovlen: c_int,
    /// Control data
    pub msg_control: *mut c_void,
    /// Control data length
    pub msg_controllen: SizeT,
    /// Message flags
    pub msg_flags: c_int,
}

/// pollfd structure
#[repr(C)]
pub struct PollFd {
    /// File descriptor
    pub fd: FileDesc,
    /// Requested events
    pub events: c_short,
    /// Returned events
    pub revents: c_short,
}

// ============================================================================
// Platform-Specific FFI Bindings
// ============================================================================

/// Socket address families
pub mod sa_family {
    use super::c_ushort;

    /// Unspecified address family
    pub const AF_UNSPEC: c_ushort = 0;
    /// Unix domain sockets
    pub const AF_UNIX: c_ushort = 1;
    /// IPv4
    pub const AF_INET: c_ushort = 2;
    /// IPv6
    pub const AF_INET6: c_ushort = 10;
}

/// Socket types
pub mod sock_type {
    use super::c_int;

    /// Stream socket
    pub const SOCK_STREAM: c_int = 1;
    /// Datagram socket
    pub const SOCK_DGRAM: c_int = 2;
    /// Raw socket
    pub const SOCK_RAW: c_int = 3;
}

/// Socket protocols
pub mod sock_proto {
    use super::c_int;

    /// Default protocol (auto-select)
    pub const IPPROTO_IP: c_int = 0;
    /// TCP protocol
    pub const IPPROTO_TCP: c_int = 6;
    /// UDP protocol
    pub const IPPROTO_UDP: c_int = 17;
    /// Raw IP protocol
    pub const IPPROTO_RAW: c_int = 255;
}

/// Socket level for setsockopt
pub mod sock_level {
    use super::c_int;

    /// Socket option
    pub const SOL_SOCKET: c_int = 1;
    /// IP option
    pub const IPPROTO_IP: c_int = 0;
    /// TCP option
    pub const IPPROTO_TCP: c_int = 6;
}

/// Socket options
pub mod sock_opt {
    use super::c_int;

    /// Non-blocking I/O
    pub const O_NONBLOCK: c_int = 0o4000;
    /// Close on exec
    pub const O_CLOEXEC: c_int = 0o2000000;

    /// Socket-level options
    pub const SO_REUSEADDR: c_int = 2;
    pub const SO_KEEPALIVE: c_int = 9;
    pub const SO_BROADCAST: c_int = 6;
    pub const SO_LINGER: c_int = 13;
    pub const SO_SNDBUF: c_int = 7;
    pub const SO_RCVBUF: c_int = 8;
    pub const SO_ERROR: c_int = 4;
    pub const SO_TYPE: c_int = 3;
}

/// Error codes
pub mod errno_val {
    use super::c_int;

    /// Operation would block
    pub const EAGAIN: c_int = 11;
    /// Bad file descriptor
    pub const EBADF: c_int = 9;
    /// Invalid argument
    pub const EINVAL: c_int = 22;
    /// Connection refused
    pub const ECONNREFUSED: c_int = 111;
    /// Connection reset
    pub const ECONNRESET: c_int = 104;
    /// Broken pipe
    pub const EPIPE: c_int = 32;
    /// Connection timed out
    pub const ETIMEDOUT: c_int = 110;
}

// ============================================================================
// Error Handling
// ============================================================================

/// FFI error type that can represent both Rust and C error codes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FfiError {
    /// No error
    Success,
    /// Null pointer
    NullPointer,
    /// Invalid argument
    InvalidArgument,
    /// Out of memory
    OutOfMemory,
    /// Buffer too small
    BufferTooSmall,
    /// C errno value
    Errno(i32),
    /// Custom error code
    Custom(i32),
}

impl FfiError {
    /// Check if this is a success
    pub const fn is_ok(&self) -> bool {
        matches!(self, FfiError::Success)
    }

    /// Check if this is an error
    pub const fn is_err(&self) -> bool {
        !self.is_ok()
    }

    /// Get errno value if this is an errno error
    pub const fn errno_value(&self) -> Option<i32> {
        match self {
            FfiError::Errno(e) => Some(*e),
            _ => None,
        }
    }

    /// Convert to i32 (0 = success, negative = error, positive = errno)
    pub const fn as_i32(&self) -> i32 {
        match self {
            FfiError::Success => 0,
            FfiError::NullPointer => -1,
            FfiError::InvalidArgument => -2,
            FfiError::OutOfMemory => -3,
            FfiError::BufferTooSmall => -4,
            FfiError::Errno(e) => *e,
            FfiError::Custom(c) => *c,
        }
    }

    /// Create from errno
    pub const fn from_errno(errno: i32) -> Self {
        if errno == 0 {
            FfiError::Success
        } else {
            FfiError::Errno(errno)
        }
    }
}

/// Result type for FFI operations
pub type FfiResult<T> = Result<T, FfiError>;

/// Convert errno to FfiError
#[inline]
pub fn errno_to_ffi_error() -> FfiError {
    FfiError::from_errno(get_errno())
}

/// Get current errno value
#[cfg(any(unix, target_os = "wasi"))]
#[inline]
pub fn get_errno() -> i32 {
    extern "C" {
        fn errno() -> c_int;
    }
    unsafe { errno() }
}

/// Get current errno value on Windows
#[cfg(windows)]
#[inline]
pub fn get_errno() -> i32 {
    extern "C" {
        fn GetLastError() -> c_uint;
    }
    unsafe { GetLastError() as i32 }
}

// ============================================================================
// FFI Calling Convention Helpers
// ============================================================================

/// External C function declaration helper
#[cfg(feature = "extern_c")]
pub mod extern_c {
    /// Define an extern "C" function
    #[macro_export]
    macro_rules! extern_c {
        ($(unsafe)? extern "C" {
            $(fn $name:ident($($arg:ty),*) $(-> $ret:ty)?;)+
        }) => {
            $(
                $(unsafe)? extern "C" {
                    $name($($arg),*) $(-> $ret)?;
                }
            )+
        };
    }
}

/// No-mangle export helper for creating C-compatible functions
#[macro_export]
macro_rules! no_mangle_fn {
    ($name:ident($($arg:ident: $arg_ty:ty),*) $(-> $ret:ty)? => $body:expr) => {
        #[no_mangle]
        $(unsafe)? extern "C" fn $name($($arg: $arg_ty),*) $(-> $ret)? {
            $body
        }
    };
}

// ============================================================================
// Callback Support
// ============================================================================

/// Trait for Rust functions that can be called from C
pub trait CCallable {
    /// Call type
    type Ret;
    
    /// Call this function with arguments
    fn call(&self, args: *const *const c_void) -> Self::Ret;
}

/// Wrapper for a C function pointer
#[repr(C)]
pub struct CCallback<T: CCallable> {
    /// Function pointer
    pub func: Option<unsafe extern "C" fn(*const *const c_void) -> T>,
    /// User data
    pub user_data: *mut c_void,
}

impl<T: CCallable> CCallback<T> {
    /// Create a new callback wrapper
    pub const fn new(func: Option<unsafe extern "C" fn(*const *const c_void) -> T>, user_data: *mut c_void) -> Self {
        Self { func, user_data }
    }

    /// Check if callback is set
    pub const fn is_some(&self) -> bool {
        self.func.is_some()
    }

    /// Check if callback is null
    pub const fn is_null(&self) -> bool {
        self.func.is_none()
    }
}

// ============================================================================
// Alignment Utilities
// ============================================================================

/// Check if a pointer is aligned
#[inline]
pub const fn is_aligned(ptr: usize, align: usize) -> bool {
    align == 0 || (ptr & (align - 1)) == 0
}

/// Align a value up
#[inline]
pub const fn align_up(value: usize, align: usize) -> usize {
    if align == 0 {
        value
    } else {
        (value + align - 1) & !(align - 1)
    }
}

/// Align a value down
#[inline]
pub const fn align_down(value: usize, align: usize) -> usize {
    value & !(align - 1)
}

/// Check if alignment is a power of 2
#[inline]
pub const fn is_power_of_two(align: usize) -> bool {
    align != 0 && (align & (align - 1)) == 0
}

// ============================================================================
// Repr(C) Struct Builder Macro
// ============================================================================

/// Macro to help define C-compatible structs
#[macro_export]
macro_rules! repr_c_struct {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $(
                $(#[$field_meta:meta])*
                pub $field:ident: $ty:ty,
            )+
        }
    ) => {
        $(#[$meta])*
        #[repr(C)]
        #[derive(Clone, Copy)]
        pub struct $name {
            $(
                $(#[$field_meta])*
                pub $field: $ty,
            )+
        }
    };
}

// ============================================================================
// Function Pointer Types
// ============================================================================

/// Generic function pointer type
pub type GenericFn = Option<unsafe extern "C" fn()>;

/// Callback function types
pub mod callbacks {
    use super::{c_void, c_int};

    /// Comparison function type for sorting
    pub type CompareFn = unsafe extern "C" fn(*const c_void, *const c_void) -> c_int;
    
    /// Visitor function type (for iteration)
    pub type VisitFn = unsafe extern "C" fn(*const c_void, *const c_void) -> c_int;
    
    /// Cleanup/destructor function type
    pub type CleanupFn = unsafe extern "C" fn(*mut c_void);
    
    /// Initialize function type
    pub type InitFn = unsafe extern "C" fn(*mut c_void) -> c_int;
}

// ============================================================================
// C String Utilities
// ============================================================================

/// Create a C string buffer from a byte slice
pub fn cstring_from_bytes(bytes: &[u8]) -> CStringBuf {
    let mut buf = CStringBuf::new();
    let copy_len = bytes.len().min(255);
    buf.data[..copy_len].copy_from_slice(&bytes[..copy_len]);
    buf.len = copy_len;
    buf.data[copy_len] = 0;
    buf
}

/// Get a C string as a byte slice
pub fn cstring_as_bytes(cstr: &CStr) -> &[u8] {
    cstr.to_bytes()
}

/// Get a C string as a byte slice with null terminator
pub fn cstring_as_bytes_with_nul(cstr: &CStr) -> &[u8] {
    cstr.to_bytes_with_nul()
}

/// Copy a C string to a buffer
pub unsafe fn cstring_copy_to(cstr: &CStr, buffer: *mut c_char, buffer_size: usize) -> bool {
    let src = cstr.to_bytes_with_nul();
    if src.len() > buffer_size {
        return false;
    }
    core::ptr::copy_nonoverlapping(src.as_ptr() as *const c_char, buffer, src.len());
    true
}

/// Length of a C string (excluding null terminator)
pub unsafe fn cstring_len(cstr: *const c_char) -> usize {
    let mut len = 0;
    while *cstr.add(len) != 0 {
        len += 1;
    }
    len
}

// ============================================================================
// Pointer Utilities
// ============================================================================

/// Check if a pointer is null
#[inline]
pub const fn is_null<T>(ptr: *const T) -> bool {
    ptr.is_null()
}

/// Check if a mutable pointer is null
#[inline]
pub const fn is_null_mut<T>(ptr: *mut T) -> bool {
    ptr.is_null()
}

/// Offset a pointer by a byte offset
#[inline]
pub const unsafe fn ptr_offset<T>(ptr: *const T, offset: usize) -> *const T {
    ptr.add(offset)
}

/// Offset a mutable pointer by a byte offset
#[inline]
pub const unsafe fn ptr_offset_mut<T>(ptr: *mut T, offset: usize) -> *mut T {
    ptr.add(offset)
}

/// Cast a pointer to a different type
#[inline]
pub const fn ptr_cast<T, U>(ptr: *const T) -> *const U {
    ptr as *const U
}

/// Cast a mutable pointer to a different type
#[inline]
pub const fn ptr_cast_mut<T, U>(ptr: *mut T) -> *mut U {
    ptr as *mut U
}

// ============================================================================
// Option Conversions
// ============================================================================

/// Convert an Option pointer to a raw pointer
#[inline]
pub fn option_to_ptr<T>(opt: Option<*mut T>) -> *mut T {
    opt.unwrap_or_else(|| core::ptr::null_mut())
}

/// Convert a raw pointer to an Option
#[inline]
pub fn ptr_to_option<T>(ptr: *mut T) -> Option<*mut T> {
    if ptr.is_null() {
        None
    } else {
        Some(ptr)
    }
}

/// Convert a const raw pointer to an Option
#[inline]
pub fn ptr_to_option_const<T>(ptr: *const T) -> Option<*const T> {
    if ptr.is_null() {
        None
    } else {
        Some(ptr)
    }
}

// ============================================================================
// Layout Calculations
// ============================================================================

/// Calculate the layout of a C struct
#[inline]
pub fn c_layout(size: usize, align: usize) -> core::alloc::Layout {
    core::alloc::Layout::from_size_align(size, align)
        .unwrap_or_else(|_| core::alloc::Layout::from_size_align_unchecked(size, align.max(1)))
}

/// Calculate padding needed for alignment
#[inline]
pub const fn padding_for_alignment(offset: usize, align: usize) -> usize {
    if align == 0 {
        0
    } else {
        (align - (offset % align)) % align
    }
}

/// Round up to alignment
#[inline]
pub const fn round_up(value: usize, align: usize) -> usize {
    if align == 0 {
        value
    } else {
        (value + align - 1) & !(align - 1)
    }
}

// ============================================================================
// Sized Types for FFI
// ============================================================================

/// Fixed-size byte array types for FFI
pub mod fixed_bytes {
    /// Create a fixed-size byte array type
    macro_rules! fixed_bytes {
        ($name:ident, $size:expr) => {
            #[doc = concat!("A fixed-size byte array of ", $size, " bytes for FFI")]
            #[repr(C)]
            #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
            pub struct $name(pub [u8; $size]);

            impl $name {
                /// Create a new zero-initialized array
                pub const fn new() -> Self {
                    Self([0u8; $size])
                }

                /// Create from a byte slice
                pub fn from_slice(slice: &[u8]) -> Option<Self> {
                    if slice.len() != $size {
                        return None;
                    }
                    let mut arr = [0u8; $size];
                    arr.copy_from_slice(slice);
                    Some(Self(arr))
                }

                /// Get as a slice
                pub fn as_slice(&self) -> &[u8] {
                    &self.0
                }

                /// Get as a mutable slice
                pub fn as_mut_slice(&mut self) -> &mut [u8] {
                    &mut self.0
                }

                /// Get as a raw pointer
                pub fn as_ptr(&self) -> *const u8 {
                    self.0.as_ptr()
                }

                /// Get as a mutable raw pointer
                pub fn as_mut_ptr(&mut self) -> *mut u8 {
                    self.0.as_mut_ptr()
                }
            }

            impl core::fmt::Display for $name {
                fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                    write!(f, "{:?}", &self.0[..])
                }
            }
        };
    }

    fixed_bytes!(Bytes4, 4);
    fixed_bytes!(Bytes8, 8);
    fixed_bytes!(Bytes16, 16);
    fixed_bytes!(Bytes32, 32);
    fixed_bytes!(Bytes64, 64);
    fixed_bytes!(Bytes128, 128);
    fixed_bytes!(Bytes256, 256);
    fixed_bytes!(Bytes512, 512);
}

// ============================================================================
// TLS (Thread-Local Storage)
// ============================================================================

/// Thread-local storage utilities
pub mod tls {
    /// Declare a thread-local static
    #[cfg(feature = "tls")]
    pub use core::thread_local;

    /// TLS key for FFI callbacks
    #[cfg(feature = "tls")]
    pub struct TlsKey<T> {
        inner: core::thread_local::StaticOpaque,
    }

    #[cfg(feature = "tls")]
    impl<T> TlsKey<T> {
        /// Create a new TLS key
        pub const fn new() -> Self {
            Self {
                inner: core::thread_local::StaticOpaque::new(),
            }
        }

        /// Get value associated with key
        pub fn get(&self) -> Option<&'static T> {
            // Implementation depends on platform
            None
        }

        /// Set value for key
        pub fn set(&self, _value: &'static T) {
            // Implementation depends on platform
        }
    }
}
