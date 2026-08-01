//! WASM compilation target support for WClang
//! Phase 9: Embedded & Mobile
//!
//! This module provides support for compiling WClang programs to WebAssembly
//! target (WASM), including WASM memory manipulation, WASI (WebAssembly System
//! Interface) file I/O wrappers, clock functions, random functions, and panic
//! handling.

#![no_std]
#![feature(const_maybe_uninit_array_new)]

// ============================================================================
// WASM Runtime Interface
// ============================================================================

/// WASM-specific types and constants
pub mod types {
    /// WASM memory index type
    pub type MemoryIndex = u32;
    /// WASM function index type
    pub type FuncIndex = u32;
    /// WASM table index type
    pub type TableIndex = u32;
    /// WASM global index type
    pub type GlobalIndex = u32;
    /// WASM linear memory offset type
    pub type MemoryOffset = u32;
}

/// WASM value types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasmValType {
    /// 32-bit integer
    I32,
    /// 64-bit integer
    I64,
    /// 32-bit floating point
    F32,
    /// 64-bit floating point
    F64,
    /// 128-bit vector (SIMD)
    V128,
    /// Function reference
    FuncRef,
    /// External reference
    ExternRef,
}

/// WASM value representation (union - cannot derive)
pub union WasmValue {
    /// 32-bit integer value
    pub i32: i32,
    /// 64-bit integer value
    pub i64: i64,
    /// 32-bit float value
    pub f32: f32,
    /// 64-bit float value
    pub f64: f64,
    /// 128-bit vector value
    pub v128: u128,
}

impl WasmValue {
    /// Create an I32 value
    pub const fn i32(val: i32) -> Self {
        Self { i32: val }
    }

    /// Create an I64 value
    pub const fn i64(val: i64) -> Self {
        Self { i64: val }
    }

    /// Create an F32 value
    pub const fn f32(val: f32) -> Self {
        Self { f32: val }
    }

    /// Create an F64 value
    pub const fn f64(val: f64) -> Self {
        Self { f64: val }
    }

    /// Create a V128 value
    pub const fn v128(val: u128) -> Self {
        Self { v128: val }
    }
}

/// WASM function result type
pub type WasmResult<T> = Result<T, WasmTrap>;

/// WASM trap (error) types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasmTrap {
    /// Unreachable instruction executed
    Unreachable,
    /// Memory access out of bounds
    MemoryAccessOutOfBounds,
    /// Division by zero
    DivisionByZero,
    /// Integer overflow
    IntegerOverflow,
    /// Invalid conversion
    InvalidConversion,
    /// Stack overflow
    StackOverflow,
    /// User-defined error
    UserError(i32),
}

/// WASM external kinds
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasmExternKind {
    /// Function
    Func,
    /// Table
    Table,
    /// Memory
    Memory,
    /// Global
    Global,
}

/// WASM export type
#[derive(Debug, Clone)]
pub struct WasmExport {
    /// Export name
    pub name: &'static str,
    /// External kind
    pub kind: WasmExternKind,
    /// Index
    pub index: u32,
}

/// WASM import type
#[derive(Debug, Clone)]
pub struct WasmImport {
    /// Module name
    pub module: &'static str,
    /// Field name
    pub field: &'static str,
    /// External kind
    pub kind: WasmExternKind,
}

// ============================================================================
// WASM Memory Operations
// ============================================================================

/// WASM memory manipulation functions
pub mod memory {
    use super::types::MemoryOffset;
    
    /// WASM memory representation (linear memory)
    pub struct WasmMemory {
        /// Base pointer to linear memory
        base: *mut u8,
        /// Current memory size in pages (65536 bytes each)
        size: u32,
        /// Maximum memory size in pages (0 = unbounded)
        max_pages: u32,
    }

    impl WasmMemory {
        /// Create a new WASM memory with initial and maximum pages
        pub fn new(initial_pages: u32, max_pages: u32) -> Self {
            Self {
                base: core::ptr::null_mut(),
                size: initial_pages,
                max_pages,
            }
        }

        /// Get the base pointer of the memory
        pub fn base_ptr(&self) -> *const u8 {
            self.base
        }

        /// Get mutable base pointer
        pub fn base_ptr_mut(&mut self) -> *mut u8 {
            self.base
        }

        /// Get memory size in bytes
        pub fn size_bytes(&self) -> usize {
            (self.size as usize) * 65536
        }

        /// Get memory size in WASM pages
        pub fn size_pages(&self) -> u32 {
            self.size
        }

        /// Check if an offset is within bounds
        pub fn is_in_bounds(&self, offset: MemoryOffset, len: u32) -> bool {
            let offset = offset as usize;
            let len = len as usize;
            offset.saturating_add(len) <= self.size_bytes()
        }

        /// Read a byte from memory
        pub unsafe fn read_u8(&self, offset: MemoryOffset) -> u8 {
            core::ptr::read_volatile(self.base.add(offset as usize))
        }

        /// Write a byte to memory
        pub unsafe fn write_u8(&mut self, offset: MemoryOffset, value: u8) {
            core::ptr::write_volatile(self.base.add(offset as usize), value);
        }

        /// Read a 16-bit unsigned integer from memory
        pub unsafe fn read_u16(&self, offset: MemoryOffset) -> u16 {
            let lo = self.read_u8(offset) as u16;
            let hi = self.read_u8(offset + 1) as u16;
            u16::from_le_bytes([lo as u8, hi as u8])
        }

        /// Write a 16-bit unsigned integer to memory
        pub unsafe fn write_u16(&mut self, offset: MemoryOffset, value: u16) {
            let [lo, hi] = value.to_le_bytes();
            self.write_u8(offset, lo);
            self.write_u8(offset + 1, hi);
        }

        /// Read a 32-bit unsigned integer from memory
        pub unsafe fn read_u32(&self, offset: MemoryOffset) -> u32 {
            let b0 = self.read_u8(offset) as u32;
            let b1 = self.read_u8(offset + 1) as u32;
            let b2 = self.read_u8(offset + 2) as u32;
            let b3 = self.read_u8(offset + 3) as u32;
            b0 | (b1 << 8) | (b2 << 16) | (b3 << 24)
        }

        /// Write a 32-bit unsigned integer to memory
        pub unsafe fn write_u32(&mut self, offset: MemoryOffset, value: u32) {
            self.write_u8(offset, (value & 0xFF) as u8);
            self.write_u8(offset + 1, ((value >> 8) & 0xFF) as u8);
            self.write_u8(offset + 2, ((value >> 16) & 0xFF) as u8);
            self.write_u8(offset + 3, ((value >> 24) & 0xFF) as u8);
        }

        /// Read a 64-bit unsigned integer from memory
        pub unsafe fn read_u64(&self, offset: MemoryOffset) -> u64 {
            let lo = self.read_u32(offset) as u64;
            let hi = self.read_u32(offset + 4) as u64;
            lo | (hi << 32)
        }

        /// Write a 64-bit unsigned integer to memory
        pub unsafe fn write_u64(&mut self, offset: MemoryOffset, value: u64) {
            self.write_u32(offset, (value & 0xFFFF_FFFF) as u32);
            self.write_u32(offset + 4, ((value >> 32) & 0xFFFF_FFFF) as u32);
        }

        /// Read bytes from memory into a buffer
        pub unsafe fn read_bytes(&self, offset: MemoryOffset, buffer: &mut [u8]) {
            for (i, byte) in buffer.iter_mut().enumerate() {
                *byte = self.read_u8(offset + i as u32);
            }
        }

        /// Write bytes from a buffer into memory
        pub unsafe fn write_bytes(&mut self, offset: MemoryOffset, data: &[u8]) {
            for (i, &byte) in data.iter().enumerate() {
                self.write_u8(offset + i as u32, byte);
            }
        }

        /// Copy memory from one location to another
        pub unsafe fn copy(&mut self, dest: MemoryOffset, src: MemoryOffset, len: u32) {
            // Simple byte-by-byte copy (in real implementation would use efficient moves)
            for i in 0..len {
                let byte = self.read_u8(src + i);
                self.write_u8(dest + i, byte);
            }
        }

        /// Fill memory with a value
        pub unsafe fn fill(&mut self, offset: MemoryOffset, value: u8, len: u32) {
            for i in 0..len {
                self.write_u8(offset + i, value);
            }
        }

        /// Compare memory regions
        pub unsafe fn compare(&self, offset1: MemoryOffset, offset2: MemoryOffset, len: u32) -> bool {
            for i in 0..len {
                if self.read_u8(offset1 + i) != self.read_u8(offset2 + i) {
                    return false;
                }
            }
            true
        }
    }

    /// Read null-terminated string from WASM memory
    pub unsafe fn read_cstring(memory: &WasmMemory, offset: MemoryOffset) -> &'static str {
        let mut end = offset;
        while memory.read_u8(end) != 0 {
            end += 1;
        }
        
        let len = (end - offset) as usize;
        let slice = core::slice::from_raw_parts(memory.base_ptr().add(offset as usize), len);
        core::str::from_utf8_unchecked(slice)
    }
}

// ============================================================================
// WASM Table Operations
// ============================================================================

/// WASM table operations
pub mod table {
    /// WASM table element
    #[derive(Clone, Copy)]
    pub struct WasmFuncRef(pub usize);

    /// WASM table representation
    pub struct WasmTable {
        /// Function references
        funcs: Vec<WasmFuncRef>,
        /// Table minimum size
        min_size: u32,
        /// Table maximum size (0 = unbounded)
        max_size: u32,
        /// Element kind (always func for now)
        elem_kind: u8,
    }

    impl WasmTable {
        /// Create a new WASM table
        pub fn new(min_size: u32, max_size: u32) -> Self {
            Self {
                funcs: Vec::with_capacity(max_size as usize),
                min_size,
                max_size,
                elem_kind: 0x00, // funcref
            }
        }

        /// Get table size
        pub fn size(&self) -> u32 {
            self.funcs.len() as u32
        }

        /// Get function reference at index
        pub fn get(&self, index: u32) -> Option<WasmFuncRef> {
            self.funcs.get(index as usize).copied()
        }

        /// Set function reference at index
        pub fn set(&mut self, index: u32, func: WasmFuncRef) -> bool {
            if (index as usize) < self.funcs.len() {
                self.funcs[index as usize] = func;
                true
            } else {
                false
            }
        }

        /// Grow table by delta elements
        pub fn grow(&mut self, delta: u32, init: WasmFuncRef) -> bool {
            let new_size = self.funcs.len() + delta as usize;
            if new_size > self.max_size as usize {
                return false;
            }
            self.funcs.resize(new_size, init);
            true
        }

        /// Fill table with a value
        pub fn fill(&mut self, start: u32, val: WasmFuncRef, len: u32) -> bool {
            let end = start.saturating_add(len) as usize;
            if end > self.funcs.len() {
                return false;
            }
            for i in start as usize..end {
                self.funcs[i] = val;
            }
            true
        }

        /// Copy elements from one location to another
        pub fn copy(&mut self, dest: u32, src: u32, len: u32) -> bool {
            let src_end = src.saturating_add(len) as usize;
            let dest_end = dest.saturating_add(len) as usize;
            
            if src_end > self.funcs.len() || dest_end > self.funcs.len() {
                return false;
            }

            // Handle overlapping ranges
            if dest < src {
                for i in 0..len as usize {
                    self.funcs[(dest as usize) + i] = self.funcs[(src as usize) + i];
                }
            } else if dest > src {
                for i in (0..len as usize).rev() {
                    self.funcs[(dest as usize) + i] = self.funcs[(src as usize) + i];
                }
            }
            true
        }
    }

    /// Null function reference
    pub const NULL_FUNCREF: WasmFuncRef = WasmFuncRef(0);
}

// ============================================================================
// WASI (WebAssembly System Interface) Support
// ============================================================================

/// WASI exit codes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasiExitCode {
    /// Success
    Success = 0,
    /// General error
    Error = 1,
    /// Closes the file descriptor
    Eof = 2,
    /// Invalid argument
    Einval = 3,
    /// Not enough resources
    Enomem = 4,
    /// Not supported
    Enotsup = 5,
}

/// WASI file descriptor flags
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasiFdflags {
    /// No flags
    None = 0,
    /// Append mode
    Append = 1 << 0,
    /// Synchronous writes
    Dsync = 1 << 1,
    /// Non-blocking mode
    Nonblock = 1 << 2,
    /// Synchronous read operations
    Rsync = 1 << 3,
    /// Synchronous writes
    Sync = 1 << 4,
}

/// WASI file types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasiFiletype {
    /// Unknown type
    Unknown,
    /// Block device
    BlockDevice,
    /// Character device
    CharacterDevice,
    /// Directory
    Directory,
    /// File
    File,
    /// Socket (stream)
    SocketStream,
    /// Socket (datagram)
    SocketDgram,
    /// Symbolic link
    Symlink,
}

/// WASI pre-opened directory types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasiPreopentype {
    /// Pre-opened directory
    Dir,
}

/// WASI rights
#[derive(Debug, Clone, Copy)]
pub struct WasiRights {
    /// File descriptor read
    pub fd_read: u64,
    /// File descriptor write
    pub fd_write: u64,
    /// File advisory lock
    pub fd_advise: u64,
    /// Allocate space
    pub fd_allocate: u64,
    /// Create directory
    pub path_create_directory: u64,
    /// Create file
    pub path_create_file: u64,
    /// Get file metadata
    pub path_get_file_metadata: u64,
    /// Symlink operations
    pub path_symlink: u64,
    /// Remove directory
    pub path_remove_directory: u64,
    /// Unlink file
    pub path_unlink_file: u64,
    /// Rename
    pub path_rename: u64,
    /// Read symbolic link
    pub path_readlink: u64,
    /// Open file
    pub path_open: u64,
    /// Read directory
    pub fd_readdir: u64,
    /// Rewind directory
    pub fd_rewinddir: u64,
    /// Seek on file descriptor
    pub fd_seek: u64,
    /// Tell file position
    pub fd_tell: u64,
    /// Synchronize file
    pub fd_sync: u64,
    /// Truncate file
    pub fd_truncate: u64,
    /// Change file times (path)
    pub path_filestat_set_times: u64,
    /// Adjust file pointer
    pub fd_filestat_set_size: u64,
    /// Change timestamps
    pub fd_filestat_set_times: u64,
}

impl Default for WasiRights {
    fn default() -> Self {
        Self {
            fd_read: 0,
            fd_write: 0,
            fd_advise: 0,
            fd_allocate: 0,
            path_create_directory: 0,
            path_create_file: 0,
            path_get_file_metadata: 0,
            path_symlink: 0,
            path_remove_directory: 0,
            path_unlink_file: 0,
            path_rename: 0,
            path_readlink: 0,
            path_open: 0,
            fd_readdir: 0,
            fd_rewinddir: 0,
            fd_seek: 0,
            fd_tell: 0,
            fd_sync: 0,
            fd_truncate: 0,
            path_filestat_set_times: 0,
            fd_write: 0,
            fd_seek: 0,
            fd_filestat_set_size: 0,
            fd_filestat_set_times: 0,
        }
    }
}

/// WASI file descriptor stat
#[derive(Debug, Clone, Copy)]
pub struct WasiFdstat {
    /// File descriptor flags
    pub flags: WasiFdflags,
    /// File type
    pub filetype: WasiFiletype,
    /// Rights
    pub rights: WasiRights,
    /// File offset
    pub offset: u64,
}

/// WASI file stats
#[derive(Debug, Clone, Copy)]
pub struct WasiFilestat {
    /// Device ID
    pub dev: u64,
    /// Inode number
    pub ino: u64,
    /// File type
    pub filetype: WasiFiletype,
    /// Number of hard links
    pub nlink: u64,
    /// File size in bytes
    pub size: u64,
    /// Last access time
    pub atim: u64,
    /// Last modification time
    pub mtim: u64,
    /// Creation time
    pub ctim: u64,
}

/// WASI clock identifiers
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasiClockid {
    /// Realtime clock
    Realtime = 0,
    /// Monotonic clock
    Monotonic = 1,
    /// Process CPU time
    ProcessCputime = 2,
    /// Thread CPU time
    ThreadCputime = 3,
    /// Thread-specific monotonic clock
    ThreadCputimeId = 4,
}

/// WASI errno
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasiErrno {
    /// Success
    Success = 0,
    /// End of file
    Eof = 1,
    /// No more data
    Enomem = 2,
    /// Invalid argument
    Einval = 3,
    /// Invalid operation
    Einvalop = 4,
    /// Bad file descriptor
    Ebadf = 5,
    /// Resource unavailable
    Eagain = 6,
    /// Permission denied
    Eacces = 7,
    /// Address not available
    Eaddrinuse = 8,
    /// Address in use
    Eaddrnotavail = 9,
    /// Address family not supported
    Eafnosupport = 10,
    /// Resource busy
    Ebusy = 11,
    /// Connection aborted
    Econnaborted = 12,
    /// Connection refused
    Econnrefused = 13,
    /// Connection reset
    Econnreset = 14,
    /// Not a directory
    Enotdir = 15,
    /// Directory not empty
    Eexist = 16,
    /// File too large
    Efbig = 17,
    /// Operation in progress
    Einprogress = 18,
    /// Interrupted
    Eintr = 19,
    /// Invalid address
    Eisconn = 20,
    /// Is a directory
    Eisdir = 21,
    /// Too many open files
    Emfile = 22,
    /// Too many links
    Emlink = 23,
    /// Message too large
    Emsgsize = 24,
    /// Name too long
    Enamelong = 25,
    /// Network down
    Enetdown = 26,
    /// Network reset
    Enetreset = 27,
    /// Network unreachable
    Enetunreach = 28,
    /// No buffer space
    Enobufs = 29,
    /// No space left
    Enospc = 30,
    /// No such file or directory
    Enoent = 31,
    /// No such process
    Esrch = 32,
    /// Not a socket
    Enotsock = 33,
    /// Not a terminal
    Enotty = 34,
    /// Owner died
    Eownermort = 35,
    /// Protocol error
    Eproto = 36,
    /// Protocol not supported
    Eprotonosupport = 37,
    /// Wrong protocol type
    Eprototype = 38,
    /// Read-only file system
    Erofs = 39,
    /// Invalid seek
    Espipe = 40,
    /// No such device
    Enxio = 41,
    /// Operation would block
    Ewouldblock = 42,
}

/// Convert WASI errno to i32
impl WasiErrno {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

// ============================================================================
// WASI Clock Functions
// ============================================================================

/// WASI clock functions
pub mod clock {
    use super::WasiClockid;

    /// Time in nanoseconds
    pub type Timestamp = u64;

    /// Get current time for a clock
    pub fn clock_time_get(clock_id: WasiClockid) -> Timestamp {
        match clock_id {
            WasiClockid::Realtime => current_unix_time_ns(),
            WasiClockid::Monotonic => current_monotonic_time_ns(),
            WasiClockid::ProcessCputime | WasiClockid::ThreadCputime | WasiClockid::ThreadCputimeId => {
                current_cpu_time_ns()
            }
            _ => 0,
        }
    }

    /// Get clock resolution
    pub fn clock_res_get(clock_id: WasiClockid) -> Timestamp {
        match clock_id {
            WasiClockid::Realtime => 1_000_000, // 1ms
            WasiClockid::Monotonic => 1,        // 1ns (best possible)
            _ => 0,
        }
    }

    /// Get current Unix time in nanoseconds
    fn current_unix_time_ns() -> Timestamp {
        // In real WASI, this would use __wasi_clock_time_get
        // Using a simple implementation for demonstration
        1700000000000000000u64 // Approximate Unix timestamp in ns
    }

    /// Get current monotonic time in nanoseconds
    fn current_monotonic_time_ns() -> Timestamp {
        // In real WASI, this would use platform-specific timing
        0u64
    }

    /// Get current CPU time in nanoseconds
    fn current_cpu_time_ns() -> Timestamp {
        0u64
    }

    /// Convert timestamp to seconds
    #[inline]
    pub fn to_seconds(timestamp: Timestamp) -> f64 {
        (timestamp as f64) / 1_000_000_000.0
    }

    /// Convert timestamp to milliseconds
    #[inline]
    pub fn to_milliseconds(timestamp: Timestamp) -> u64 {
        timestamp / 1_000_000
    }

    /// Convert timestamp to microseconds
    #[inline]
    pub fn to_microseconds(timestamp: Timestamp) -> u64 {
        timestamp / 1_000
    }
}

// ============================================================================
// WASI Random Functions
// ============================================================================

/// WASI random functions
pub mod random {
    /// Get random bytes into a buffer
    pub fn getrandom(buffer: &mut [u8]) {
        // In real WASI, this would use __wasi_random_get
        // Simple LCG-based pseudo-random for demonstration
        let seed = 0x12345678u64;
        let mut state = seed;
        
        for byte in buffer.iter_mut() {
            // Linear congruential generator
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            *byte = (state >> 33) as u8;
        }
    }

    /// Fill buffer with insecure (non-cryptographic) random bytes
    pub fn insecure_random(buffer: &mut [u8]) {
        getrandom(buffer);
    }

    /// Get a single random 64-bit value
    pub fn random_u64() -> u64 {
        let mut buf = [0u8; 8];
        getrandom(&mut buf);
        u64::from_le_bytes(buf)
    }

    /// Get a single random 32-bit value
    pub fn random_u32() -> u32 {
        let mut buf = [0u8; 4];
        getrandom(&mut buf);
        u32::from_le_bytes(buf)
    }
}

// ============================================================================
// WASI Exit Functions
// ============================================================================

/// WASI exit handling
pub mod exit {
    use super::WasiExitCode;

    /// Exit the program with a code
    #[cfg(target_arch = "wasm32")]
    pub fn process_exit(code: i32) -> ! {
        // In WASM, we use an unreachable instruction to exit
        // The runtime will catch this and interpret the code
        unsafe {
            core::arch::wasm32::unreachable();
        }
    }

    /// Exit with success code
    #[cfg(target_arch = "wasm32")]
    pub fn exit_success() -> ! {
        process_exit(WasiExitCode::Success as i32);
    }

    /// Exit with error code
    #[cfg(target_arch = "wasm32")]
    pub fn exit_error() -> ! {
        process_exit(WasiExitCode::Error as i32);
    }

    // Non-WASM targets: implement as no-op or abort
    #[cfg(not(target_arch = "wasm32"))]
    pub fn process_exit(_code: i32) -> ! {
        loop {
            core::hint::spin_loop();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn exit_success() -> ! {
        process_exit(0);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn exit_error() -> ! {
        process_exit(1);
    }
}

// ============================================================================
// WASM Panic Handler
// ============================================================================

/// WASM panic/trap handling
pub mod trap {
    use super::WasmTrap;

    /// Trigger an unreachable trap
    #[inline]
    #[cfg(target_arch = "wasm32")]
    pub fn unreachable() -> ! {
        unsafe {
            core::arch::wasm32::unreachable();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn unreachable() -> ! {
        panic!("WASM unreachable trap");
    }

    /// Memory access out of bounds trap
    #[inline]
    pub fn memory_out_of_bounds() -> ! {
        unreachable();
    }

    /// Division by zero trap
    #[inline]
    pub fn division_by_zero() -> ! {
        unreachable();
    }

    /// Integer overflow trap
    #[inline]
    pub fn integer_overflow() -> ! {
        unreachable();
    }

    /// Invalid conversion trap
    #[inline]
    pub fn invalid_conversion() -> ! {
        unreachable();
    }

    /// Stack overflow trap
    #[inline]
    pub fn stack_overflow() -> ! {
        unreachable();
    }

    /// Check for division by zero before division
    #[inline]
    pub fn check_divisor(divisor: i32) {
        if divisor == 0 {
            division_by_zero();
        }
    }

    /// Check for unsigned division by zero
    #[inline]
    pub fn check_divisor_u(divisor: u32) {
        if divisor == 0 {
            division_by_zero();
        }
    }

    /// Check if signed addition would overflow
    #[inline]
    pub fn check_add_overflow(a: i32, b: i32) {
        let result = a.wrapping_add(b);
        if (a > 0 && b > 0 && result < 0) || (a < 0 && b < 0 && result > 0) {
            integer_overflow();
        }
    }

    /// Check if signed subtraction would overflow
    #[inline]
    pub fn check_sub_overflow(a: i32, b: i32) {
        let result = a.wrapping_sub(b);
        if (a > 0 && b < 0 && result < 0) || (a < 0 && b > 0 && result > 0) {
            integer_overflow();
        }
    }

    /// Check if signed multiplication would overflow
    #[inline]
    pub fn check_mul_overflow(a: i32, b: i32) {
        let result = a as i64 * b as i64;
        if result > i32::MAX as i64 || result < i32::MIN as i64 {
            integer_overflow();
        }
    }

    /// Convert trap type to error message
    pub fn trap_to_str(trap: WasmTrap) -> &'static str {
        match trap {
            WasmTrap::Unreachable => "unreachable",
            WasmTrap::MemoryAccessOutOfBounds => "memory access out of bounds",
            WasmTrap::DivisionByZero => "division by zero",
            WasmTrap::IntegerOverflow => "integer overflow",
            WasmTrap::InvalidConversion => "invalid conversion",
            WasmTrap::StackOverflow => "stack overflow",
            WasmTrap::UserError(code) => {
                match code {
                    1 => "user error: assertion failed",
                    2 => "user error: contract violation",
                    3 => "user error: pre-condition failed",
                    4 => "user error: post-condition failed",
                    5 => "user error: loop invariant failed",
                    _ => "user error",
                }
            }
        }
    }
}

// ============================================================================
// WASM Command-Line Arguments
// ============================================================================

/// WASM program arguments
pub mod args {
    /// Get the number of command-line arguments
    pub fn argc() -> u32 {
        0
    }

    /// Get a command-line argument at index
    pub unsafe fn argv(index: u32) -> *const u8 {
        core::ptr::null()
    }

    /// Get environment variable
    pub unsafe fn getenv(name: *const u8) -> *const u8 {
        core::ptr::null()
    }
}

// ============================================================================
// WASM Debug Support
// ============================================================================

/// Debug output for WASM
pub mod debug {
    /// Print a message to the console
    pub fn print(msg: &str) {
        // In real WASI, this would use __wasi_console_log or similar
        #[cfg(target_arch = "wasm32")]
        {
            // Use host-provided import for console output
            // This is a placeholder - actual implementation would call host
        }
        
        #[cfg(not(target_arch = "wasm32"))]
        {
            // Fallback for non-WASM targets
            let _ = msg;
        }
    }

    /// Print a message with newline
    pub fn println(msg: &str) {
        print(msg);
        print("\n");
    }

    /// Print formatted debug output
    pub fn debug(format: &str, args: &[&dyn core::fmt::Debug]) {
        // Simple debug output - in real implementation would use formatting
        let _ = (format, args);
    }
}

// ============================================================================
// WASM Stack Management
// ============================================================================

/// WASM stack operations
pub mod stack {
    /// Get current stack pointer
    #[inline]
    pub fn get_sp() -> usize {
        #[cfg(target_arch = "wasm32")]
        {
            let sp: usize;
            unsafe {
                core::arch::asm!("i64.const 0", out("stack_pointer") sp);
            }
            sp
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            0
        }
    }

    /// Check if there's enough stack space
    #[inline]
    pub fn check_stack(required: usize) -> bool {
        let sp = get_sp();
        // Assume stack grows down, check if we have enough room
        // This is architecture-specific
        true
    }

    /// Stack boundary for overflow detection
    pub const STACK_LIMIT: usize = 64 * 1024; // 64KB default stack
}

// ============================================================================
// WASM Table Import/Export
// ============================================================================

/// WASM table import/export helpers
pub mod table_extern {
    use super::table::WasmFuncRef;
    
    /// A callable WASM function
    pub type WasmNativeFunc = extern "C" fn();

    /// Create a function reference from a native function pointer
    pub fn func_ref(func: Option<WasmNativeFunc>) -> WasmFuncRef {
        WasmFuncRef(func.map(|f| f as usize).unwrap_or(0))
    }

    /// Check if a function reference is null
    pub fn is_null(func: WasmFuncRef) -> bool {
        func.0 == 0
    }

    /// Call a function reference (if not null)
    pub fn call(func: WasmFuncRef) {
        if !is_null(func) {
            let f: WasmNativeFunc = unsafe { core::mem::transmute(func.0) };
            f();
        }
    }
}
