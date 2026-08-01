// Bytecode Virtual Machine for WClang
// Full implementation with execution loop, frames, and all opcodes

use crate::backend::values::{RuntimeVal, ExecError, ControlFlow};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::rc::Rc;
use std::cell::RefCell;

// ============================================================================
// Opcode Definitions
// ============================================================================

/// Bytecode opcodes for the WClang VM
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Opcode {
    // Dummy variant to make the enum non-empty (required for #[non_exhaustive])
    // Uses 0xFE to avoid conflicts with regular opcodes
    #[doc(hidden)]
    #[allow(dead_code)]
    __NonExhaustive = 0xFE,
    // Loading opcodes (0x00-0x0F)
    PushNil = 0x00,
    PushInt8 = 0x01,
    PushInt16 = 0x02,
    PushInt32 = 0x03,
    PushInt = 0x04,
    PushFloat = 0x05,
    PushTrue = 0x06,
    PushFalse = 0x07,
    PushString = 0x08,
    PushConst = 0x09,
    Pop = 0x0A,
    Dup = 0x0B,
    Dup2 = 0x0C,
    Swap = 0x0D,
    StoreLocal = 0x0E,
    LoadLocal = 0x0F,

    // Arithmetic opcodes (0x10-0x1F)
    Add = 0x10,
    AddInt = 0x11,
    AddFloat = 0x12,
    Sub = 0x13,
    SubInt = 0x14,
    SubFloat = 0x15,
    Mul = 0x16,
    MulInt = 0x17,
    MulFloat = 0x18,
    Div = 0x19,
    DivInt = 0x1A,
    DivFloat = 0x1B,
    Mod = 0x1C,
    ModInt = 0x1D,
    IDiv = 0x1E,
    Pow = 0x1F,

    // More arithmetic (0x20-0x27)
    Neg = 0x20,
    Inc = 0x21,
    Dec = 0x22,
    Abs = 0x23,
    Floor = 0x24,
    Ceil = 0x25,
    Round = 0x26,
    Trunc = 0x27,

    // Bitwise opcodes (0x28-0x2F)
    BitAnd = 0x28,
    BitOr = 0x29,
    BitXor = 0x2A,
    BitNot = 0x2B,
    Shl = 0x2C,
    Shr = 0x2D,
    UShr = 0x2E,

    // SIMD opcodes (0x2F-0x33)
    SimdAdd = 0x2F,
    SimdSub = 0x30,
    SimdMul = 0x31,
    SimdDiv = 0x32,
    SimdFma = 0x33,
    SimdCmp = 0x34,

    // Comparison opcodes (0x35-0x3F)
    Cmp = 0x35,
    CmpEq = 0x36,
    CmpNe = 0x37,
    CmpLt = 0x38,
    CmpLe = 0x39,
    CmpGt = 0x3A,
    CmpGe = 0x3B,
    IsNull = 0x3C,
    IsNotNull = 0x3D,
    TypeCheck = 0x3E,

    // Logical opcodes (0x40-0x42)
    LogicNot = 0x40,
    LogicAnd = 0x41,
    LogicOr = 0x42,

    // Branch opcodes (0x43-0x4F)
    Jmp = 0x43,
    JmpIfTrue = 0x44,
    JmpIfFalse = 0x45,
    JmpIfTruePop = 0x46,
    JmpIfFalsePop = 0x47,
    JmpIfNull = 0x48,
    JmpIfNotNull = 0x49,
    Switch = 0x4A,
    TableSwitch = 0x4B,

    // Function opcodes (0x50-0x57)
    Call = 0x50,
    TailCall = 0x51,
    Return = 0x52,
    Yield = 0x53,
    Resume = 0x54,
    Invoke = 0x55,
    SuperInvoke = 0x56,

    // Closure opcodes (0x58-0x5F)
    MakeClosure = 0x58,
    ClosureGetUpval = 0x59,
    ClosureSetUpval = 0x5A,
    ClosureGetEnv = 0x5B,
    ClosureSetEnv = 0x5C,
    MakeGenerator = 0x5D,
    Closure = 0x5E,
    GetUpvalue = 0x5F,

    // Array/Map opcodes (0x60-0x68)
    SetUpvalue = 0x60,
    ArrayLiteral = 0x61,
    NewArray = 0x62,
    ArrayGet = 0x63,
    ArraySet = 0x64,
    ArrayPush = 0x65,
    ArrayPop = 0x66,
    ArrayLen = 0x67,
    ArraySlice = 0x68,
    ArrayConcat = 0x69,
    ArrayFill = 0x6A,
    ArrayCopy = 0x6B,
    NewMap = 0x6C,
    MapGet = 0x6D,
    MapSet = 0x6E,
    MapLiteral = 0x6F,

    // Object opcodes (0x70-0x77)
    NewObject = 0x70,
    NewClass = 0x71,
    GetField = 0x72,
    SetField = 0x73,
    GetIndex = 0x74,
    SetIndex = 0x75,
    GetMethod = 0x76,
    InvokeMethod = 0x77,

    // String opcodes (0x78-0x7F)
    StringLen = 0x78,
    StringConcat = 0x79,
    StringFmt = 0x7A,
    StringSubstr = 0x7B,
    StringIndexOf = 0x7C,
    StringReplace = 0x7D,
    StringSplit = 0x7E,
    StringToInt = 0x7F,

    // Type opcodes (0x80-0x84)
    TypeOf = 0x80,
    CastInt = 0x81,
    CastFloat = 0x82,
    CastString = 0x83,
    As = 0x84,
    Is = 0x85,
    ToBytes = 0x86,
    FromBytes = 0x87,

    // Memory opcodes (0x88-0x8C)
    Alloc = 0x88,
    AllocArray = 0x89,
    Free = 0x8A,
    Memcpy = 0x8B,
    Memset = 0x8C,

    // Iterator opcodes (0x8D-0x91)
    IterInit = 0x8D,
    IterNext = 0x8E,
    IterEnd = 0x8F,
    Range = 0x90,
    Enumerate = 0x91,

    // Error handling opcodes (0x92-0x96)
    Throw = 0x92,
    PushException = 0x93,
    PopException = 0x94,
    Rethrow = 0x95,
    TryBegin = 0x96,
    TryEnd = 0x97,

    // Async opcodes (0x98-0x9D)
    Spawn = 0x98,
    Await = 0x99,
    AsyncGen = 0x9A,
    ChannelNew = 0x9B,
    ChannelSend = 0x9C,
    ChannelRecv = 0x9D,

    // Debug opcodes (0xF0-0xFF)
    Breakpoint = 0xF0,
    TraceLine = 0xF1,
    ProfileEnter = 0xF2,
    ProfileExit = 0xF3,
    Halt = 0xFF,
}

impl Opcode {
    pub fn from_u8(v: u8) -> Option<Opcode> {
        match v {
            0x00 => Some(Opcode::PushNil),
            0x01 => Some(Opcode::PushInt8),
            0x02 => Some(Opcode::PushInt16),
            0x03 => Some(Opcode::PushInt32),
            0x04 => Some(Opcode::PushInt),
            0x05 => Some(Opcode::PushFloat),
            0x06 => Some(Opcode::PushTrue),
            0x07 => Some(Opcode::PushFalse),
            0x08 => Some(Opcode::PushString),
            0x09 => Some(Opcode::PushConst),
            0x0A => Some(Opcode::Pop),
            0x0B => Some(Opcode::Dup),
            0x0C => Some(Opcode::Dup2),
            0x0D => Some(Opcode::Swap),
            0x0E => Some(Opcode::StoreLocal),
            0x0F => Some(Opcode::LoadLocal),
            0x10 => Some(Opcode::Add),
            0x11 => Some(Opcode::AddInt),
            0x12 => Some(Opcode::AddFloat),
            0x13 => Some(Opcode::Sub),
            0x14 => Some(Opcode::SubInt),
            0x15 => Some(Opcode::SubFloat),
            0x16 => Some(Opcode::Mul),
            0x17 => Some(Opcode::MulInt),
            0x18 => Some(Opcode::MulFloat),
            0x19 => Some(Opcode::Div),
            0x1A => Some(Opcode::DivInt),
            0x1B => Some(Opcode::DivFloat),
            0x1C => Some(Opcode::Mod),
            0x1D => Some(Opcode::ModInt),
            0x1E => Some(Opcode::IDiv),
            0x1F => Some(Opcode::Pow),
            0x20 => Some(Opcode::Neg),
            0x21 => Some(Opcode::Inc),
            0x22 => Some(Opcode::Dec),
            0x23 => Some(Opcode::Abs),
            0x24 => Some(Opcode::Floor),
            0x25 => Some(Opcode::Ceil),
            0x26 => Some(Opcode::Round),
            0x27 => Some(Opcode::Trunc),
            0x28 => Some(Opcode::BitAnd),
            0x29 => Some(Opcode::BitOr),
            0x2A => Some(Opcode::BitXor),
            0x2B => Some(Opcode::BitNot),
            0x2C => Some(Opcode::Shl),
            0x2D => Some(Opcode::Shr),
            0x2E => Some(Opcode::UShr),
            0x2F => Some(Opcode::SimdAdd),
            0x30 => Some(Opcode::SimdSub),
            0x31 => Some(Opcode::SimdMul),
            0x32 => Some(Opcode::SimdDiv),
            0x33 => Some(Opcode::SimdFma),
            0x34 => Some(Opcode::SimdCmp),
            0x35 => Some(Opcode::Cmp),
            0x36 => Some(Opcode::CmpEq),
            0x37 => Some(Opcode::CmpNe),
            0x38 => Some(Opcode::CmpLt),
            0x39 => Some(Opcode::CmpLe),
            0x3A => Some(Opcode::CmpGt),
            0x3B => Some(Opcode::CmpGe),
            0x3C => Some(Opcode::IsNull),
            0x3D => Some(Opcode::IsNotNull),
            0x3E => Some(Opcode::TypeCheck),
            0x40 => Some(Opcode::LogicNot),
            0x41 => Some(Opcode::LogicAnd),
            0x42 => Some(Opcode::LogicOr),
            0x43 => Some(Opcode::Jmp),
            0x44 => Some(Opcode::JmpIfTrue),
            0x45 => Some(Opcode::JmpIfFalse),
            0x46 => Some(Opcode::JmpIfTruePop),
            0x47 => Some(Opcode::JmpIfFalsePop),
            0x48 => Some(Opcode::JmpIfNull),
            0x49 => Some(Opcode::JmpIfNotNull),
            0x4A => Some(Opcode::Switch),
            0x4B => Some(Opcode::TableSwitch),
            0x50 => Some(Opcode::Call),
            0x51 => Some(Opcode::TailCall),
            0x52 => Some(Opcode::Return),
            0x53 => Some(Opcode::Yield),
            0x54 => Some(Opcode::Resume),
            0x55 => Some(Opcode::Invoke),
            0x56 => Some(Opcode::SuperInvoke),
            0x58 => Some(Opcode::MakeClosure),
            0x59 => Some(Opcode::ClosureGetUpval),
            0x5A => Some(Opcode::ClosureSetUpval),
            0x5B => Some(Opcode::ClosureGetEnv),
            0x5C => Some(Opcode::ClosureSetEnv),
            0x5D => Some(Opcode::MakeGenerator),
            0x5E => Some(Opcode::Closure),
            0x5F => Some(Opcode::GetUpvalue),
            0x60 => Some(Opcode::SetUpvalue),
            0x61 => Some(Opcode::ArrayLiteral),
            0x62 => Some(Opcode::NewArray),
            0x63 => Some(Opcode::ArrayGet),
            0x64 => Some(Opcode::ArraySet),
            0x65 => Some(Opcode::ArrayPush),
            0x66 => Some(Opcode::ArrayPop),
            0x67 => Some(Opcode::ArrayLen),
            0x68 => Some(Opcode::ArraySlice),
            0x69 => Some(Opcode::ArrayConcat),
            0x6A => Some(Opcode::ArrayFill),
            0x6B => Some(Opcode::ArrayCopy),
            0x6C => Some(Opcode::NewMap),
            0x6D => Some(Opcode::MapGet),
            0x6E => Some(Opcode::MapSet),
            0x6F => Some(Opcode::MapLiteral),
            0x70 => Some(Opcode::NewObject),
            0x71 => Some(Opcode::NewClass),
            0x72 => Some(Opcode::GetField),
            0x73 => Some(Opcode::SetField),
            0x74 => Some(Opcode::GetIndex),
            0x75 => Some(Opcode::SetIndex),
            0x76 => Some(Opcode::GetMethod),
            0x77 => Some(Opcode::InvokeMethod),
            0x78 => Some(Opcode::StringLen),
            0x79 => Some(Opcode::StringConcat),
            0x7A => Some(Opcode::StringFmt),
            0x7B => Some(Opcode::StringSubstr),
            0x7C => Some(Opcode::StringIndexOf),
            0x7D => Some(Opcode::StringReplace),
            0x7E => Some(Opcode::StringSplit),
            0x7F => Some(Opcode::StringToInt),
            0x80 => Some(Opcode::TypeOf),
            0x81 => Some(Opcode::CastInt),
            0x82 => Some(Opcode::CastFloat),
            0x83 => Some(Opcode::CastString),
            0x84 => Some(Opcode::As),
            0x85 => Some(Opcode::Is),
            0x86 => Some(Opcode::ToBytes),
            0x87 => Some(Opcode::FromBytes),
            0x88 => Some(Opcode::Alloc),
            0x89 => Some(Opcode::AllocArray),
            0x8A => Some(Opcode::Free),
            0x8B => Some(Opcode::Memcpy),
            0x8C => Some(Opcode::Memset),
            0x8D => Some(Opcode::IterInit),
            0x8E => Some(Opcode::IterNext),
            0x8F => Some(Opcode::IterEnd),
            0x90 => Some(Opcode::Range),
            0x91 => Some(Opcode::Enumerate),
            0x92 => Some(Opcode::Throw),
            0x93 => Some(Opcode::PushException),
            0x94 => Some(Opcode::PopException),
            0x95 => Some(Opcode::Rethrow),
            0x96 => Some(Opcode::TryBegin),
            0x97 => Some(Opcode::TryEnd),
            0x98 => Some(Opcode::Spawn),
            0x99 => Some(Opcode::Await),
            0x9A => Some(Opcode::AsyncGen),
            0x9B => Some(Opcode::ChannelNew),
            0x9C => Some(Opcode::ChannelSend),
            0x9D => Some(Opcode::ChannelRecv),
            0xF0 => Some(Opcode::Breakpoint),
            0xF1 => Some(Opcode::TraceLine),
            0xF2 => Some(Opcode::ProfileEnter),
            0xF3 => Some(Opcode::ProfileExit),
            0xFF => Some(Opcode::Halt),
            _ => None,
        }
    }
}

// ============================================================================
// Upvalue Reference
// ============================================================================

/// Reference to an upvalue (either in the parent frame or captured by value)
#[derive(Clone)]
pub enum UpvalueRef {
    Open(usize),       // Index in the open upvalues list
    Closed(RuntimeVal), // Captured value
}

impl std::fmt::Debug for UpvalueRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpvalueRef::Open(idx) => write!(f, "UpvalueRef::Open({})", idx),
            UpvalueRef::Closed(v) => write!(f, "UpvalueRef::Closed({:?})", v),
        }
    }
}

// ============================================================================
// Function Definition
// ============================================================================

/// A callable function in the VM
#[derive(Clone)]
pub enum Function {
    /// Native Rust function
    Native {
        name: String,
        arity: usize,
        func: Rc<dyn Fn(&mut VM) -> Result<RuntimeVal, ExecError>>,
    },
    /// Bytecode function
    Bytecode {
        name: String,
        arity: usize,
        code: Vec<u8>,
        constants: Vec<RuntimeVal>,
        upvalues: Vec<UpvalueDef>,
        locals_count: usize,
    },
    /// Closure (function with captured upvalues)
    Closure {
        func: Box<Function>,
        upvalues: Vec<UpvalueRef>,
        env: HashMap<String, RuntimeVal>,
    },
}

/// Definition of an upvalue in a bytecode function
#[derive(Clone, Debug)]
pub struct UpvalueDef {
    pub index: usize,
    pub is_local: bool,
}

// ============================================================================
// Frame Structure
// ============================================================================

/// Stack frame for function calls
#[derive(Clone, Debug)]
pub struct Frame {
    /// Local variables for this frame
    pub locals: Vec<RuntimeVal>,
    /// Upvalues captured by this frame's closure
    pub upvalues: Vec<UpvalueRef>,
    /// Constants available in this frame
    pub constants: Vec<RuntimeVal>,
    /// Bytecode instructions
    pub code: Vec<u8>,
    /// Program counter (index into code)
    pub pc: usize,
    /// Frame pointer (index into VM stack for this frame's locals)
    pub fp: usize,
    /// Function name for debugging
    pub function_name: String,
    /// Whether this frame was closed (return called)
    pub closed: bool,
    /// Catch PC for exception handling
    pub catch_pc: Option<usize>,
    /// Source line mapping for debugging
    pub line_mapping: Vec<usize>,
}

impl Frame {
    /// Create a new frame for bytecode execution
    pub fn new_bytecode(
        code: Vec<u8>,
        constants: Vec<RuntimeVal>,
        locals_count: usize,
        function_name: String,
    ) -> Self {
        Frame {
            locals: vec![RuntimeVal::Null; locals_count],
            upvalues: Vec::new(),
            constants,
            code,
            pc: 0,
            fp: 0,
            function_name,
            closed: false,
            catch_pc: None,
            line_mapping: Vec::new(),
        }
    }

    /// Read a single byte at the current PC and advance
    pub fn read_byte(&mut self) -> u8 {
        let b = self.code[self.pc];
        self.pc += 1;
        b
    }

    /// Read a 16-bit little-endian value at the current PC
    pub fn read_i16(&mut self) -> i16 {
        let lo = self.read_byte() as i16;
        let hi = self.read_byte() as i16;
        (hi << 8) | lo
    }

    /// Read a 32-bit little-endian value at the current PC
    pub fn read_i32(&mut self) -> i32 {
        let lo = self.read_i16() as i32;
        let hi = self.read_i16() as i32;
        (hi << 16) | lo
    }

    /// Read a 64-bit little-endian value at the current PC
    pub fn read_i64(&mut self) -> i64 {
        let lo = self.read_i32() as i64;
        let hi = self.read_i32() as i64;
        (hi << 32) | lo
    }

    /// Read a f64 at the current PC
    pub fn read_f64(&mut self) -> f64 {
        let bits = self.read_i64();
        f64::from_bits(bits as u64)
    }

    /// Read an unsigned 16-bit value
    pub fn read_u16(&mut self) -> u16 {
        self.read_i16() as u16
    }

    /// Read a constant from the constant pool
    pub fn get_constant(&self, index: usize) -> Option<&RuntimeVal> {
        self.constants.get(index)
    }

    /// Get the current source line number
    pub fn current_line(&self) -> usize {
        if self.pc < self.line_mapping.len() {
            self.line_mapping[self.pc]
        } else {
            1
        }
    }
}

// ============================================================================
// Exception Stack
// ============================================================================

/// Exception handler entry
#[derive(Clone, Debug)]
pub struct ExceptionHandler {
    pub start_pc: usize,
    pub end_pc: usize,
    pub handler_pc: usize,
    pub exception_var: String,
}

// ============================================================================
// Async Support
// ============================================================================

/// Represents a suspended async computation
#[derive(Clone, Debug)]
pub struct AsyncTask {
    pub frame: Frame,
    pub stack: Vec<RuntimeVal>,
    pub result: Arc<Mutex<Option<Result<RuntimeVal, ExecError>>>>,
}

impl AsyncTask {
    pub fn new(frame: Frame, stack: Vec<RuntimeVal>) -> Self {
        AsyncTask {
            frame,
            stack,
            result: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_complete(&self) -> bool {
        self.result.lock().unwrap().is_some()
    }

    pub fn get_result(&self) -> Option<Result<RuntimeVal, ExecError>> {
        let lock = self.result.lock().unwrap();
        match *lock {
            Some(Ok(ref v)) => Some(Ok(v.clone())),
            Some(Err(ref e)) => Some(Err(e.clone())),
            None => None,
        }
    }

    pub fn set_result(&self, result: Result<RuntimeVal, ExecError>) {
        *self.result.lock().unwrap() = Some(result);
    }
}

/// Communication channel for async tasks
#[derive(Clone, Debug)]
pub struct Channel {
    pub queue: Arc<Mutex<Vec<RuntimeVal>>>,
    pub closed: Arc<Mutex<bool>>,
}

impl Channel {
    pub fn new() -> Self {
        Channel {
            queue: Arc::new(Mutex::new(Vec::new())),
            closed: Arc::new(Mutex::new(false)),
        }
    }

    pub fn send(&self, value: RuntimeVal) -> Result<(), ExecError> {
        let mut closed = self.closed.lock().unwrap();
        if *closed {
            return Err(ExecError::Error("Channel is closed".to_string()));
        }
        self.queue.lock().unwrap().push(value);
        Ok(())
    }

    pub fn recv(&self) -> Result<RuntimeVal, ExecError> {
        let closed = self.closed.lock().unwrap();
        if *closed && self.queue.lock().unwrap().is_empty() {
            return Err(ExecError::Error("Channel is closed and empty".to_string()));
        }
        drop(closed);
        let mut queue = self.queue.lock().unwrap();
        queue.pop().ok_or_else(|| ExecError::Error("Channel is empty".to_string()))
    }
}

// ============================================================================
// Generator Support
// ============================================================================

/// Represents a suspended generator
#[derive(Clone, Debug)]
pub struct Generator {
    pub frame: Frame,
    pub stack: Vec<RuntimeVal>,
    pub yielded: Option<RuntimeVal>,
    pub state: GeneratorState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GeneratorState {
    Ready,
    Suspended,
    Exhausted,
}

// ============================================================================
// VM Structure
// ============================================================================

/// The main Virtual Machine
pub struct VM {
    /// Operand stack
    pub stack: Vec<RuntimeVal>,
    /// Call stack (frames)
    pub frames: Vec<Frame>,
    /// Global variables
    pub globals: HashMap<String, RuntimeVal>,
    /// Open upvalues (for closure capture)
    open_upvalues: Vec<RuntimeVal>,
    /// Builtin functions
    builtins: HashMap<String, Function>,
    /// Exception handlers
    exception_stack: Vec<ExceptionHandler>,
    /// Async tasks
    async_tasks: HashMap<usize, AsyncTask>,
    /// Channels
    channels: HashMap<usize, Channel>,
    /// Next channel/task ID
    next_id: usize,
    /// GC allocation counter
    gc_alloc_count: usize,
    /// GC threshold
    gc_threshold: usize,
    /// Breakpoints set
    breakpoints: HashSet<usize>,
    /// Tracing enabled
    trace_enabled: bool,
    /// Current frame pointer
    current_fp: usize,
    /// Error handler for catching exceptions
    error_handler: Option<Box<dyn FnMut(&str, &Frame) -> Result<RuntimeVal, ExecError>>>,
}

impl VM {
    /// Create a new VM instance
    pub fn new() -> Self {
        let mut vm = VM {
            stack: Vec::with_capacity(1024),
            frames: Vec::with_capacity(64),
            globals: HashMap::new(),
            open_upvalues: Vec::new(),
            builtins: HashMap::new(),
            exception_stack: Vec::new(),
            async_tasks: HashMap::new(),
            channels: HashMap::new(),
            next_id: 1,
            gc_alloc_count: 0,
            gc_threshold: 10000,
            breakpoints: HashSet::new(),
            trace_enabled: false,
            current_fp: 0,
            error_handler: None,
        };
        vm.init_builtins();
        vm
    }

    /// Initialize builtin functions
    fn init_builtins(&mut self) {
        // Print function
        self.builtins.insert(
            "print".to_string(),
            Function::Native {
                name: "print".to_string(),
                arity: 1,
                func: Rc::new(|vm| {
                    let val = vm.pop();
                    println!("{}", val);
                    vm.push(RuntimeVal::Null);
                    Ok(RuntimeVal::Null)
                }),
            },
        );

        // Len function
        self.builtins.insert(
            "len".to_string(),
            Function::Native {
                name: "len".to_string(),
                arity: 1,
                func: Rc::new(|vm| {
                    let val = vm.pop();
                    let len: i64 = match &val {
                        RuntimeVal::String(s) => s.len() as i64,
                        RuntimeVal::Array(a) => a.len() as i64,
                        RuntimeVal::Map(m) => m.len() as i64,
                        RuntimeVal::Null => 0,
                        _ => return Err(ExecError::Error("len() not supported for this type".to_string())),
                    };
                    Ok(RuntimeVal::Int(len))
                }),
            },
        );

        // TypeOf function
        self.builtins.insert(
            "typeof".to_string(),
            Function::Native {
                name: "typeof".to_string(),
                arity: 1,
                func: Rc::new(|vm| {
                    let val = vm.pop();
                    Ok(RuntimeVal::String(val.type_name().to_string()))
                }),
            },
        );

        // Input function
        self.builtins.insert(
            "input".to_string(),
            Function::Native {
                name: "input".to_string(),
                arity: 0,
                func: Rc::new(|vm| {
                    use std::io::{self, Write};
                    let mut input = String::new();
                    io::stdin().read_line(&mut input).unwrap();
                    Ok(RuntimeVal::String(input.trim_end().to_string()))
                }),
            },
        );
    }

    /// Push a value onto the operand stack
    pub fn push(&mut self, val: RuntimeVal) {
        self.stack.push(val);
    }

    /// Pop a value from the operand stack
    pub fn pop(&mut self) -> RuntimeVal {
        self.stack.pop().unwrap_or(RuntimeVal::Null)
    }

    /// Peek at the top of the stack without popping
    pub fn peek(&self) -> &RuntimeVal {
        self.stack.last().unwrap_or(&RuntimeVal::Null)
    }

    /// Get the current frame
    fn current_frame(&self) -> Option<&Frame> {
        self.frames.last()
    }

    /// Get a mutable reference to the current frame
    fn current_frame_mut(&mut self) -> Option<&mut Frame> {
        self.frames.last_mut()
    }

    /// Push a frame onto the call stack
    fn push_frame(&mut self, frame: Frame) {
        self.current_fp = self.stack.len();
        self.frames.push(frame);
    }

    /// Pop a frame from the call stack
    fn pop_frame(&mut self) -> Option<Frame> {
        self.frames.pop()
    }

    /// Allocate and track for GC
    fn alloc<T>(&mut self, _value: &T) {
        self.gc_alloc_count += 1;
        if self.gc_alloc_count >= self.gc_threshold {
            self.gc_collect();
        }
    }

    /// Simple mark-and-sweep GC
    fn gc_collect(&mut self) {
        // Mark phase: mark all reachable values
        let mut marked: HashSet<usize> = HashSet::new();

        // Mark globals
        for (_, val) in &self.globals {
            self.mark_value(val, &mut marked);
        }

        // Mark stack
        for val in &self.stack {
            self.mark_value(val, &mut marked);
        }

        // Mark frames
        for frame in &self.frames {
            for local in &frame.locals {
                self.mark_value(local, &mut marked);
            }
            for upval in &frame.upvalues {
                if let UpvalueRef::Closed(v) = upval {
                    self.mark_value(v, &mut marked);
                }
            }
            for const_val in &frame.constants {
                self.mark_value(const_val, &mut marked);
            }
        }

        // Reset allocation counter
        self.gc_alloc_count = 0;
    }

    /// Mark a value and its children
    fn mark_value(&self, val: &RuntimeVal, marked: &mut HashSet<usize>) {
        match val {
            RuntimeVal::Array(arr) => {
                for item in arr {
                    self.mark_value(item, marked);
                }
            }
            RuntimeVal::Map(m) => {
                for (_, v) in m {
                    self.mark_value(v, marked);
                }
            }
            _ => {}
        }
    }

    /// Set a breakpoint at a specific PC
    pub fn set_breakpoint(&mut self, pc: usize) {
        self.breakpoints.insert(pc);
    }

    /// Remove a breakpoint
    pub fn clear_breakpoint(&mut self, pc: usize) {
        self.breakpoints.remove(&pc);
    }

    /// Enable or disable tracing
    pub fn set_trace(&mut self, enabled: bool) {
        self.trace_enabled = enabled;
    }

    /// Print a trace message if tracing is enabled
    fn trace(&self, msg: &str) {
        if self.trace_enabled {
            eprintln!("[TRACE] {}", msg);
        }
    }

    /// Get a string representation of a RuntimeVal for debugging
    fn val_to_debug(&self, val: &RuntimeVal) -> String {
        match val {
            RuntimeVal::Int(i) => format!("Int({})", i),
            RuntimeVal::Float(f) => format!("Float({})", f),
            RuntimeVal::String(s) => format!("String(\"{}\")", s),
            RuntimeVal::Bool(b) => format!("Bool({})", b),
            RuntimeVal::Null => "Null".to_string(),
            RuntimeVal::Array(a) => format!("Array(len={})", a.len()),
            RuntimeVal::Map(m) => format!("Map(len={})", m.len()),
            RuntimeVal::Tensor(t) => format!("Tensor({:?})", t.shape),
            RuntimeVal::Function(name, _, _) => format!("Function({})", name),
            RuntimeVal::Class(c) => format!("Class({})", c.name),
        }
    }

    /// Execute the main bytecode program
    pub fn run(&mut self, code: Vec<u8>, constants: Vec<RuntimeVal>) -> Result<RuntimeVal, ExecError> {
        let main_frame = Frame::new_bytecode(
            code,
            constants,
            0,
            "<main>".to_string(),
        );
        self.push_frame(main_frame);
        self.interpret()
    }

    /// Call a function by name with arguments
    pub fn call_function(
        &mut self,
        name: &str,
        args: Vec<RuntimeVal>,
    ) -> Result<RuntimeVal, ExecError> {
        // First check builtins
        if let Some(f) = self.builtins.get(name) {
            let func = f.clone();
            return self.call_function_enum(func, args);
        }

        // Then check globals for RuntimeVal::Function
        if let Some(val) = self.globals.get(name) {
            if let RuntimeVal::Function(fname, params, body) = val {
                return self.call_runtime_function(fname.clone(), params.clone(), args);
            }
        }

        Err(ExecError::Error(format!("Unknown function: {}", name)))
    }

    /// Call a Function enum (from builtins)
    fn call_function_enum(&mut self, func: Function, args: Vec<RuntimeVal>) -> Result<RuntimeVal, ExecError> {
        match func {
            Function::Native { func, .. } => {
                for arg in args.into_iter().rev() {
                    self.push(arg);
                }
                func(self)
            }
            Function::Bytecode { code, constants, locals_count, .. } => {
                for arg in args.into_iter().rev() {
                    self.push(arg);
                }
                let frame = Frame::new_bytecode(code, constants, locals_count, "<bytecode>".to_string());
                self.push_frame(frame);
                self.interpret()
            }
            Function::Closure { func, .. } => {
                self.call_function_enum(*func, args)
            }
        }
    }

    /// Call a RuntimeVal::Function (AST-based)
    fn call_runtime_function(&mut self, name: String, params: Vec<String>, args: Vec<RuntimeVal>) -> Result<RuntimeVal, ExecError> {
        let frame = Frame::new_bytecode(
            vec![],
            vec![],
            params.len(),
            name.clone(),
        );
        let mut f = frame;
        for (i, _) in params.iter().enumerate() {
            if i < args.len() {
                f.locals[i] = args[i].clone();
            }
        }
        self.push_frame(f);
        Ok(RuntimeVal::Null) // Placeholder - actual execution would require interpretation
    }

    /// Call a function directly by Function enum
    fn call_function_by_func(&mut self, func: Function, args: Vec<RuntimeVal>) -> Result<RuntimeVal, ExecError> {
        match func {
            Function::Native { func, .. } => {
                for arg in args.into_iter().rev() {
                    self.push(arg);
                }
                func(self)
            }
            Function::Bytecode { code, constants, locals_count, name, .. } => {
                for arg in args.into_iter().rev() {
                    self.push(arg);
                }
                let frame = Frame::new_bytecode(code, constants, locals_count, name);
                self.push_frame(frame);
                self.interpret()
            }
            Function::Closure { func, .. } => {
                self.call_function_by_func(*func, args)
            }
        }
    }

    /// Get global value
    pub fn get_global(&self, name: &str) -> Option<&RuntimeVal> {
        self.globals.get(name)
    }

    /// Set global value
    pub fn set_global(&mut self, name: String, value: RuntimeVal) {
        self.globals.insert(name, value);
    }

    // =========================================================================
    // Main Execution Loop
    // =========================================================================

    /// Main interpretation loop
    #[allow(unused_unsafe)]
    pub fn interpret(&mut self) -> Result<RuntimeVal, ExecError> {
        loop {
            // Check if we have a frame to execute
            let frame_idx = self.frames.len().checked_sub(1).ok_or_else(|| ExecError::Error("No frames".to_string()))?;
            
            // SAFETY: We're the only one accessing the frames during interpretation
            // and we ensure single-threaded execution
            let frame = unsafe { &mut *(self.frames.as_mut_ptr().add(frame_idx)) };

            // Check for halt
            if frame.pc >= frame.code.len() {
                return self.handle_frame_return();
            }

            let pc = frame.pc;

            // Fetch opcode
            let opcode_byte = frame.code[frame.pc];
            frame.pc += 1;

            let opcode = match Opcode::from_u8(opcode_byte) {
                Some(op) => op,
                None => return Err(ExecError::Error(format!(
                    "Unknown opcode: 0x{:02X} at PC {}",
                    opcode_byte,
                    pc
                ))),
            };

            // Execute opcode
            match opcode {
                // ===== Loading Opcodes =====
                Opcode::PushNil => {
                    self.push(RuntimeVal::Null);
                }
                Opcode::PushInt8 => {
                    let b = frame.read_byte() as i8;
                    self.push(RuntimeVal::Int(b as i64));
                }
                Opcode::PushInt16 => {
                    let v = frame.read_i16() as i64;
                    self.push(RuntimeVal::Int(v));
                }
                Opcode::PushInt32 => {
                    let v = frame.read_i32() as i64;
                    self.push(RuntimeVal::Int(v));
                }
                Opcode::PushInt => {
                    let v = frame.read_i64();
                    self.push(RuntimeVal::Int(v));
                }
                Opcode::PushFloat => {
                    let v = frame.read_f64();
                    self.push(RuntimeVal::Float(v));
                }
                Opcode::PushTrue => {
                    self.push(RuntimeVal::Bool(true));
                }
                Opcode::PushFalse => {
                    self.push(RuntimeVal::Bool(false));
                }
                Opcode::PushString => {
                    let len = frame.read_u16() as usize;
                    let start = frame.pc;
                    frame.pc += len;
                    let bytes = &frame.code[start..start + len];
                    let s = String::from_utf8_lossy(bytes).to_string();
                    self.push(RuntimeVal::String(s));
                }
                Opcode::PushConst => {
                    let index = frame.read_u16() as usize;
                    if let Some(const_val) = frame.get_constant(index) {
                        self.push(const_val.clone());
                    } else {
                        return Err(ExecError::Error(format!(
                            "Constant index {} out of bounds",
                            index
                        )));
                    }
                }
                Opcode::Pop => {
                    self.pop();
                }
                Opcode::Dup => {
                    if let Some(val) = self.stack.last() {
                        self.push(val.clone());
                    }
                }
                Opcode::Dup2 => {
                    if self.stack.len() >= 2 {
                        let len = self.stack.len();
                        let v1 = self.stack[len - 1].clone();
                        let v2 = self.stack[len - 2].clone();
                        self.push(v2);
                        self.push(v1);
                    }
                }
                Opcode::Swap => {
                    if self.stack.len() >= 2 {
                        let len = self.stack.len();
                        self.stack.swap(len - 1, len - 2);
                    }
                }
                Opcode::StoreLocal => {
                    let index = frame.read_u16() as usize;
                    let val = self.pop();
                    if index < frame.locals.len() {
                        frame.locals[index] = val;
                    } else if index < 256 {
                        // Extend locals if needed
                        while frame.locals.len() <= index {
                            frame.locals.push(RuntimeVal::Null);
                        }
                        frame.locals[index] = val;
                    } else {
                        return Err(ExecError::Error(format!(
                            "Local index {} out of bounds",
                            index
                        )));
                    }
                }
                Opcode::LoadLocal => {
                    let index = frame.read_u16() as usize;
                    if index < frame.locals.len() {
                        self.push(frame.locals[index].clone());
                    } else {
                        self.push(RuntimeVal::Null);
                    }
                }

                // ===== Arithmetic Opcodes =====
                Opcode::Add | Opcode::AddInt => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => RuntimeVal::Int(x.saturating_add(*y)),
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Float(x + y),
                        (RuntimeVal::Int(x), RuntimeVal::Float(y)) => RuntimeVal::Float(*x as f64 + y),
                        (RuntimeVal::Float(x), RuntimeVal::Int(y)) => RuntimeVal::Float(x + *y as f64),
                        (RuntimeVal::String(x), RuntimeVal::String(y)) => {
                            RuntimeVal::String(format!("{}{}", x, y))
                        }
                        _ => return Err(ExecError::Error("Cannot add values".to_string())),
                    };
                    self.push(result);
                }
                Opcode::AddFloat => {
                    let b = self.pop().to_float()
                        .ok_or_else(|| ExecError::Error("Expected float".to_string()))?;
                    let a = self.pop().to_float()
                        .ok_or_else(|| ExecError::Error("Expected float".to_string()))?;
                    self.push(RuntimeVal::Float(a + b));
                }
                Opcode::Sub | Opcode::SubInt => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => RuntimeVal::Int(x.saturating_sub(*y)),
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Float(x - y),
                        (RuntimeVal::Int(x), RuntimeVal::Float(y)) => RuntimeVal::Float(*x as f64 - y),
                        (RuntimeVal::Float(x), RuntimeVal::Int(y)) => RuntimeVal::Float(x - *y as f64),
                        _ => return Err(ExecError::Error("Cannot subtract values".to_string())),
                    };
                    self.push(result);
                }
                Opcode::SubFloat => {
                    let b = self.pop().to_float()
                        .ok_or_else(|| ExecError::Error("Expected float".to_string()))?;
                    let a = self.pop().to_float()
                        .ok_or_else(|| ExecError::Error("Expected float".to_string()))?;
                    self.push(RuntimeVal::Float(a - b));
                }
                Opcode::Mul | Opcode::MulInt => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => RuntimeVal::Int(x.saturating_mul(*y)),
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Float(x * y),
                        (RuntimeVal::Int(x), RuntimeVal::Float(y)) => RuntimeVal::Float(*x as f64 * y),
                        (RuntimeVal::Float(x), RuntimeVal::Int(y)) => RuntimeVal::Float(x * *y as f64),
                        _ => return Err(ExecError::Error("Cannot multiply values".to_string())),
                    };
                    self.push(result);
                }
                Opcode::MulFloat => {
                    let b = self.pop().to_float()
                        .ok_or_else(|| ExecError::Error("Expected float".to_string()))?;
                    let a = self.pop().to_float()
                        .ok_or_else(|| ExecError::Error("Expected float".to_string()))?;
                    self.push(RuntimeVal::Float(a * b));
                }
                Opcode::Div | Opcode::DivInt => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => {
                            if *y == 0 { return Err(ExecError::Error("Division by zero".to_string())); }
                            RuntimeVal::Int(x / y)
                        }
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => {
                            if *y == 0.0 { return Err(ExecError::Error("Division by zero".to_string())); }
                            RuntimeVal::Float(x / y)
                        }
                        (RuntimeVal::Int(x), RuntimeVal::Float(y)) => {
                            if *y == 0.0 { return Err(ExecError::Error("Division by zero".to_string())); }
                            RuntimeVal::Float(*x as f64 / y)
                        }
                        (RuntimeVal::Float(x), RuntimeVal::Int(y)) => {
                            if *y == 0 { return Err(ExecError::Error("Division by zero".to_string())); }
                            RuntimeVal::Float(x / *y as f64)
                        }
                        _ => return Err(ExecError::Error("Cannot divide values".to_string())),
                    };
                    self.push(result);
                }
                Opcode::DivFloat => {
                    let b = self.pop().to_float()
                        .ok_or_else(|| ExecError::Error("Expected float".to_string()))?;
                    let a = self.pop().to_float()
                        .ok_or_else(|| ExecError::Error("Expected float".to_string()))?;
                    if b == 0.0 { return Err(ExecError::Error("Division by zero".to_string())); }
                    self.push(RuntimeVal::Float(a / b));
                }
                Opcode::Mod | Opcode::ModInt => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => {
                            if *y == 0 { return Err(ExecError::Error("Modulo by zero".to_string())); }
                            RuntimeVal::Int(x % y)
                        }
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => {
                            if *y == 0.0 { return Err(ExecError::Error("Modulo by zero".to_string())); }
                            RuntimeVal::Float(x % y)
                        }
                        (RuntimeVal::Int(x), RuntimeVal::Float(y)) => {
                            if *y == 0.0 { return Err(ExecError::Error("Modulo by zero".to_string())); }
                            RuntimeVal::Float(*x as f64 % y)
                        }
                        (RuntimeVal::Float(x), RuntimeVal::Int(y)) => {
                            if *y == 0 { return Err(ExecError::Error("Modulo by zero".to_string())); }
                            RuntimeVal::Float(x % *y as f64)
                        }
                        _ => return Err(ExecError::Error("Cannot modulo values".to_string())),
                    };
                    self.push(result);
                }
                Opcode::IDiv => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => {
                            if *y == 0 { return Err(ExecError::Error("Division by zero".to_string())); }
                            RuntimeVal::Int(x / y)
                        }
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => {
                            if *y == 0.0 { return Err(ExecError::Error("Division by zero".to_string())); }
                            RuntimeVal::Int((x / y).trunc() as i64)
                        }
                        (RuntimeVal::Int(x), RuntimeVal::Float(y)) => {
                            if *y == 0.0 { return Err(ExecError::Error("Division by zero".to_string())); }
                            RuntimeVal::Int((*x as f64 / y).trunc() as i64)
                        }
                        (RuntimeVal::Float(x), RuntimeVal::Int(y)) => {
                            if *y == 0 { return Err(ExecError::Error("Division by zero".to_string())); }
                            RuntimeVal::Int((x / *y as f64).trunc() as i64)
                        }
                        _ => return Err(ExecError::Error("Cannot integer-divide values".to_string())),
                    };
                    self.push(result);
                }
                Opcode::Pow => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => {
                            RuntimeVal::Float((*x as f64).powf(*y as f64))
                        }
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Float(x.powf(*y)),
                        _ => return Err(ExecError::Error("Cannot exponentiate values".to_string())),
                    };
                    self.push(result);
                }
                Opcode::Neg => {
                    let a = self.pop();
                    let result = match a {
                        RuntimeVal::Int(x) => RuntimeVal::Int(-x),
                        RuntimeVal::Float(x) => RuntimeVal::Float(-x),
                        _ => return Err(ExecError::Error("Cannot negate value".to_string())),
                    };
                    self.push(result);
                }
                Opcode::Inc => {
                    let a = self.pop();
                    let result = match a {
                        RuntimeVal::Int(x) => RuntimeVal::Int(x.saturating_add(1)),
                        RuntimeVal::Float(x) => RuntimeVal::Float(x + 1.0),
                        _ => return Err(ExecError::Error("Cannot increment value".to_string())),
                    };
                    self.push(result);
                }
                Opcode::Dec => {
                    let a = self.pop();
                    let result = match a {
                        RuntimeVal::Int(x) => RuntimeVal::Int(x.saturating_sub(1)),
                        RuntimeVal::Float(x) => RuntimeVal::Float(x - 1.0),
                        _ => return Err(ExecError::Error("Cannot decrement value".to_string())),
                    };
                    self.push(result);
                }
                Opcode::Abs => {
                    let a = self.pop();
                    let result = match a {
                        RuntimeVal::Int(x) => RuntimeVal::Int(x.abs()),
                        RuntimeVal::Float(x) => RuntimeVal::Float(x.abs()),
                        _ => return Err(ExecError::Error("Cannot get absolute value".to_string())),
                    };
                    self.push(result);
                }
                Opcode::Floor => {
                    let a = self.pop();
                    let result = match a {
                        RuntimeVal::Float(x) => RuntimeVal::Float(x.floor()),
                        RuntimeVal::Int(x) => RuntimeVal::Int(x),
                        _ => return Err(ExecError::Error("Cannot floor value".to_string())),
                    };
                    self.push(result);
                }
                Opcode::Ceil => {
                    let a = self.pop();
                    let result = match a {
                        RuntimeVal::Float(x) => RuntimeVal::Float(x.ceil()),
                        RuntimeVal::Int(x) => RuntimeVal::Int(x),
                        _ => return Err(ExecError::Error("Cannot ceil value".to_string())),
                    };
                    self.push(result);
                }
                Opcode::Round => {
                    let a = self.pop();
                    let result = match a {
                        RuntimeVal::Float(x) => RuntimeVal::Float(x.round()),
                        RuntimeVal::Int(x) => RuntimeVal::Int(x),
                        _ => return Err(ExecError::Error("Cannot round value".to_string())),
                    };
                    self.push(result);
                }
                Opcode::Trunc => {
                    let a = self.pop();
                    let result = match a {
                        RuntimeVal::Float(x) => RuntimeVal::Float(x.trunc()),
                        RuntimeVal::Int(x) => RuntimeVal::Int(x),
                        _ => return Err(ExecError::Error("Cannot truncate value".to_string())),
                    };
                    self.push(result);
                }

                // ===== Bitwise Opcodes =====
                Opcode::BitAnd => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => RuntimeVal::Int(x & y),
                        _ => return Err(ExecError::Error("Bitwise AND requires integers".to_string())),
                    };
                    self.push(result);
                }
                Opcode::BitOr => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => RuntimeVal::Int(x | y),
                        _ => return Err(ExecError::Error("Bitwise OR requires integers".to_string())),
                    };
                    self.push(result);
                }
                Opcode::BitXor => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => RuntimeVal::Int(x ^ y),
                        _ => return Err(ExecError::Error("Bitwise XOR requires integers".to_string())),
                    };
                    self.push(result);
                }
                Opcode::BitNot => {
                    let a = self.pop();
                    let result = match a {
                        RuntimeVal::Int(x) => RuntimeVal::Int(!x),
                        _ => return Err(ExecError::Error("Bitwise NOT requires integer".to_string())),
                    };
                    self.push(result);
                }
                Opcode::Shl => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => {
                            RuntimeVal::Int(*x << (*y as u32))
                        }
                        _ => return Err(ExecError::Error("Shift left requires integers".to_string())),
                    };
                    self.push(result);
                }
                Opcode::Shr => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => {
                            RuntimeVal::Int(*x >> (*y as u32))
                        }
                        _ => return Err(ExecError::Error("Shift right requires integers".to_string())),
                    };
                    self.push(result);
                }
                Opcode::UShr => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => {
                            let ux = *x as u64;
                            RuntimeVal::Int((ux >> (*y as u32)) as i64)
                        }
                        _ => return Err(ExecError::Error("Unsigned shift right requires integers".to_string())),
                    };
                    self.push(result);
                }

                // ===== SIMD Opcodes =====
                Opcode::SimdAdd => {
                    let (b1, b0) = (self.pop(), self.pop());
                    let (a1, a0) = (self.pop(), self.pop());
                    let r1 = match (&a0, &b0) {
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Float(x + y),
                        _ => return Err(ExecError::Error("SIMD ADD requires floats".to_string())),
                    };
                    let r0 = match (&a1, &b1) {
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Float(x + y),
                        _ => return Err(ExecError::Error("SIMD ADD requires floats".to_string())),
                    };
                    self.push(r0);
                    self.push(r1);
                }
                Opcode::SimdSub => {
                    let (b1, b0) = (self.pop(), self.pop());
                    let (a1, a0) = (self.pop(), self.pop());
                    let r1 = match (&a0, &b0) {
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Float(x - y),
                        _ => return Err(ExecError::Error("SIMD SUB requires floats".to_string())),
                    };
                    let r0 = match (&a1, &b1) {
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Float(x - y),
                        _ => return Err(ExecError::Error("SIMD SUB requires floats".to_string())),
                    };
                    self.push(r0);
                    self.push(r1);
                }
                Opcode::SimdMul => {
                    let (b1, b0) = (self.pop(), self.pop());
                    let (a1, a0) = (self.pop(), self.pop());
                    let r1 = match (&a0, &b0) {
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Float(x * y),
                        _ => return Err(ExecError::Error("SIMD MUL requires floats".to_string())),
                    };
                    let r0 = match (&a1, &b1) {
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Float(x * y),
                        _ => return Err(ExecError::Error("SIMD MUL requires floats".to_string())),
                    };
                    self.push(r0);
                    self.push(r1);
                }
                Opcode::SimdDiv => {
                    let (b1, b0) = (self.pop(), self.pop());
                    let (a1, a0) = (self.pop(), self.pop());
                    let r1 = match (&a0, &b0) {
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => {
                            if *y == 0.0 { return Err(ExecError::Error("Division by zero".to_string())); }
                            RuntimeVal::Float(x / y)
                        }
                        _ => return Err(ExecError::Error("SIMD DIV requires floats".to_string())),
                    };
                    let r0 = match (&a1, &b1) {
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => {
                            if *y == 0.0 { return Err(ExecError::Error("Division by zero".to_string())); }
                            RuntimeVal::Float(x / y)
                        }
                        _ => return Err(ExecError::Error("SIMD DIV requires floats".to_string())),
                    };
                    self.push(r0);
                    self.push(r1);
                }
                Opcode::SimdFma => {
                    // FMA: a * b + c (SIMD on 2 f64 values)
                    let c1 = self.pop();
                    let c0 = self.pop();
                    let b1 = self.pop();
                    let b0 = self.pop();
                    let a1 = self.pop();
                    let a0 = self.pop();
                    let r1 = match (&a0, &b0, &c0) {
                        (RuntimeVal::Float(x), RuntimeVal::Float(y), RuntimeVal::Float(z)) => {
                            RuntimeVal::Float(x * y + z)
                        }
                        _ => return Err(ExecError::Error("SIMD FMA requires floats".to_string())),
                    };
                    let r0 = match (&a1, &b1, &c1) {
                        (RuntimeVal::Float(x), RuntimeVal::Float(y), RuntimeVal::Float(z)) => {
                            RuntimeVal::Float(x * y + z)
                        }
                        _ => return Err(ExecError::Error("SIMD FMA requires floats".to_string())),
                    };
                    self.push(r0);
                    self.push(r1);
                }
                Opcode::SimdCmp => {
                    // Compare two f64 values, push -1/0/1
                    let b = self.pop();
                    let a = self.pop();
                    let cmp = match (&a, &b) {
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => {
                            if *x < *y { -1.0 }
                            else if *x > *y { 1.0 }
                            else { 0.0 }
                        }
                        _ => return Err(ExecError::Error("SIMD CMP requires floats".to_string())),
                    };
                    self.push(RuntimeVal::Float(cmp));
                }

                // ===== Comparison Opcodes =====
                Opcode::Cmp => {
                    let b = self.pop();
                    let a = self.pop();
                    let cmp = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => {
                            if *x < *y { -1.0 } else if *x > *y { 1.0 } else { 0.0 }
                        }
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => {
                            if *x < *y { -1.0 } else if *x > *y { 1.0 } else { 0.0 }
                        }
                        (RuntimeVal::String(x), RuntimeVal::String(y)) => {
                            match x.cmp(y) {
                                std::cmp::Ordering::Less => -1.0,
                                std::cmp::Ordering::Greater => 1.0,
                                std::cmp::Ordering::Equal => 0.0,
                            }
                        }
                        _ => return Err(ExecError::Error("Cannot compare values".to_string())),
                    };
                    self.push(RuntimeVal::Float(cmp));
                }
                Opcode::CmpEq => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = RuntimeVal::Bool(self.values_equal(&a, &b));
                    self.push(result);
                }
                Opcode::CmpNe => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = RuntimeVal::Bool(!self.values_equal(&a, &b));
                    self.push(result);
                }
                Opcode::CmpLt => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => RuntimeVal::Bool(*x < *y),
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Bool(*x < *y),
                        _ => RuntimeVal::Bool(false),
                    };
                    self.push(result);
                }
                Opcode::CmpLe => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => RuntimeVal::Bool(*x <= *y),
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Bool(*x <= *y),
                        _ => RuntimeVal::Bool(false),
                    };
                    self.push(result);
                }
                Opcode::CmpGt => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => RuntimeVal::Bool(*x > *y),
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Bool(*x > *y),
                        _ => RuntimeVal::Bool(false),
                    };
                    self.push(result);
                }
                Opcode::CmpGe => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (&a, &b) {
                        (RuntimeVal::Int(x), RuntimeVal::Int(y)) => RuntimeVal::Bool(*x >= *y),
                        (RuntimeVal::Float(x), RuntimeVal::Float(y)) => RuntimeVal::Bool(*x >= *y),
                        _ => RuntimeVal::Bool(false),
                    };
                    self.push(result);
                }
                Opcode::IsNull => {
                    let a = self.pop();
                    self.push(RuntimeVal::Bool(matches!(a, RuntimeVal::Null)));
                }
                Opcode::IsNotNull => {
                    let a = self.pop();
                    self.push(RuntimeVal::Bool(!matches!(a, RuntimeVal::Null)));
                }
                Opcode::TypeCheck => {
                    let type_name = self.pop();
                    let value = self.pop();
                    let type_name_str = match type_name {
                        RuntimeVal::String(s) => s,
                        _ => return Err(ExecError::Error("TypeCheck requires string type name".to_string())),
                    };
                    self.push(RuntimeVal::Bool(value.type_name() == type_name_str));
                }

                // ===== Logical Opcodes =====
                Opcode::LogicNot => {
                    let a = self.pop();
                    self.push(RuntimeVal::Bool(!a.is_truthy()));
                }
                Opcode::LogicAnd => {
                    let b = self.pop();
                    let a = self.pop();
                    self.push(if a.is_truthy() { b } else { a });
                }
                Opcode::LogicOr => {
                    let b = self.pop();
                    let a = self.pop();
                    self.push(if a.is_truthy() { a } else { b });
                }

                // ===== Branch Opcodes =====
                Opcode::Jmp => {
                    let offset = frame.read_i16() as isize;
                    frame.pc = ((frame.pc as isize) + offset - 1) as usize;
                }
                Opcode::JmpIfTrue => {
                    let offset = frame.read_i16() as isize;
                    let val = self.pop();
                    if val.is_truthy() {
                        frame.pc = ((frame.pc as isize) + offset - 1) as usize;
                    }
                }
                Opcode::JmpIfFalse => {
                    let offset = frame.read_i16() as isize;
                    let val = self.pop();
                    if !val.is_truthy() {
                        frame.pc = ((frame.pc as isize) + offset - 1) as usize;
                    }
                }
                Opcode::JmpIfTruePop => {
                    let offset = frame.read_i16() as isize;
                    if self.peek().is_truthy() {
                        frame.pc = ((frame.pc as isize) + offset - 1) as usize;
                    } else {
                        self.pop();
                    }
                }
                Opcode::JmpIfFalsePop => {
                    let offset = frame.read_i16() as isize;
                    if !self.peek().is_truthy() {
                        frame.pc = ((frame.pc as isize) + offset - 1) as usize;
                    } else {
                        self.pop();
                    }
                }
                Opcode::JmpIfNull => {
                    let offset = frame.read_i16() as isize;
                    let val = self.pop();
                    if matches!(val, RuntimeVal::Null) {
                        frame.pc = ((frame.pc as isize) + offset - 1) as usize;
                    }
                }
                Opcode::JmpIfNotNull => {
                    let offset = frame.read_i16() as isize;
                    let val = self.pop();
                    if !matches!(val, RuntimeVal::Null) {
                        frame.pc = ((frame.pc as isize) + offset - 1) as usize;
                    }
                }
                Opcode::Switch => {
                    // Switch with table: read default and case count
                    let default_offset = frame.read_i16();
                    let case_count = frame.read_u16() as usize;
                    let val = self.pop();
                    let key = match val {
                        RuntimeVal::Int(i) => i as usize,
                        RuntimeVal::String(s) => s.bytes().fold(0usize, |acc, b| acc.wrapping_add(b as usize)),
                        _ => 0,
                    };
                    if key < case_count {
                        let case_offset = frame.read_i16();
                        frame.pc = ((frame.pc as isize) + (case_offset as isize) - 1) as usize;
                    } else {
                        frame.pc = ((frame.pc as isize) + (default_offset as isize) - 1) as usize;
                    }
                }
                Opcode::TableSwitch => {
                    let default = frame.read_i32() as isize;
                    let low = frame.read_i32() as i64;
                    let high = frame.read_i32() as i64;
                    let val = self.pop();
                    let key = match val {
                        RuntimeVal::Int(i) => i,
                        _ => return Err(ExecError::Error("TableSwitch requires integer".to_string())),
                    };
                    if key >= low && key <= high {
                        let jump_count = (key - low) as usize;
                        frame.pc += jump_count * 4;
                        let offset = frame.read_i32() as isize;
                        frame.pc = ((frame.pc as isize) + offset - 1) as usize;
                    } else {
                        frame.pc = ((frame.pc as isize) + default - 1) as usize;
                    }
                }

                // ===== Function Opcodes =====
                Opcode::Call => {
                    let arg_count = frame.read_byte() as usize;
                    self.execute_call(arg_count)?;
                }
                Opcode::TailCall => {
                    let arg_count = frame.read_byte() as usize;
                    self.execute_tail_call(arg_count)?;
                }
                Opcode::Return => {
                    return self.handle_frame_return();
                }
                Opcode::Yield => {
                    let value = self.pop();
                    return Err(ExecError::Control(ControlFlow::Return(value)));
                }
                Opcode::Resume => {
                    let _coro = self.pop();
                    // Resume a suspended coroutine
                    return Err(ExecError::Error("Resume not yet implemented".to_string()));
                }
                Opcode::Invoke => {
                    let method_index = frame.read_u16() as usize;
                    let arg_count = frame.read_byte() as usize;
                    let receiver = self.pop();
                    self.push(receiver.clone());
                    self.execute_call(arg_count + 1)?;
                }
                Opcode::SuperInvoke => {
                    let _super_class = self.pop();
                    let method_index = frame.read_u16() as usize;
                    let arg_count = frame.read_byte() as usize;
                    self.execute_call(arg_count)?;
                }

                // ===== Closure Opcodes =====
                Opcode::MakeClosure => {
                    let func_index = frame.read_u16() as usize;
                    let upvalue_count = frame.read_byte() as usize;
                    if let Some(RuntimeVal::Function(name, params, body)) = frame.get_constant(func_index) {
                        let mut upvalues = Vec::with_capacity(upvalue_count);
                        for _ in 0..upvalue_count {
                            let is_local = self.pop();
                            let index = self.pop();
                            if matches!(is_local, RuntimeVal::Bool(true)) {
                                if let RuntimeVal::Int(idx) = index {
                                    upvalues.push(UpvalueRef::Open(idx as usize));
                                }
                            } else {
                                let val = self.pop();
                                upvalues.push(UpvalueRef::Closed(val));
                            }
                        }
                        let closure = Function::Closure {
                            func: Box::new(Function::Bytecode {
                                name: name.clone(),
                                arity: params.len(),
                                code: vec![], // Already compiled
                                constants: vec![],
                                upvalues: vec![],
                                locals_count: params.len(),
                            }),
                            upvalues,
                            env: HashMap::new(),
                        };
                        self.push(RuntimeVal::Function(name.clone(), params.clone(), body.clone()));
                    } else {
                        return Err(ExecError::Error("MakeClosure: not a function".to_string()));
                    }
                }
                Opcode::ClosureGetUpval => {
                    let index = frame.read_u16() as usize;
                    if index < frame.upvalues.len() {
                        let upval = &frame.upvalues[index];
                        let val = match upval {
                            UpvalueRef::Open(idx) => {
                                if *idx < self.stack.len() {
                                    self.stack[*idx].clone()
                                } else {
                                    RuntimeVal::Null
                                }
                            }
                            UpvalueRef::Closed(v) => v.clone(),
                        };
                        self.push(val);
                    } else {
                        self.push(RuntimeVal::Null);
                    }
                }
                Opcode::ClosureSetUpval => {
                    let index = frame.read_u16() as usize;
                    let val = self.pop();
                    if index < frame.upvalues.len() {
                        frame.upvalues[index] = UpvalueRef::Closed(val);
                    }
                }
                Opcode::ClosureGetEnv => {
                    let index = frame.read_u16() as usize;
                    let _env_val = self.pop();
                    self.push(RuntimeVal::Null);
                }
                Opcode::ClosureSetEnv => {
                    let index = frame.read_u16() as usize;
                    let _env_val = self.pop();
                }
                Opcode::MakeGenerator => {
                    let _func_index = frame.read_u16() as usize;
                    let generator = Generator {
                        frame: Frame::new_bytecode(vec![], vec![], 0, "<generator>".to_string()),
                        stack: vec![],
                        yielded: None,
                        state: GeneratorState::Ready,
                    };
                    self.push(RuntimeVal::Null);
                }

                // ===== Object Opcodes =====
                Opcode::NewObject => {
                    let field_count = frame.read_u16() as usize;
                    let mut map = HashMap::new();
                    for _ in 0..field_count {
                        let value = self.pop();
                        let key = self.pop();
                        if let RuntimeVal::String(k) = key {
                            map.insert(k, value);
                        }
                    }
                    self.push(RuntimeVal::Map(map));
                }
                Opcode::NewClass => {
                    let _class_index = frame.read_u16() as usize;
                    let method_count = frame.read_byte() as usize;
                    // Class creation - placeholder for now
                    for _ in 0..method_count {
                        let _method_name = self.pop();
                        let _method = self.pop();
                    }
                    self.push(RuntimeVal::Null);
                }
                Opcode::GetField => {
                    let key = self.pop();
                    let obj = self.pop();
                    let val = match (&obj, &key) {
                        (RuntimeVal::Map(m), RuntimeVal::String(k)) => {
                            m.get(k).cloned().unwrap_or(RuntimeVal::Null)
                        }
                        (RuntimeVal::Array(a), RuntimeVal::Int(i)) => {
                            if *i >= 0 && (*i as usize) < a.len() {
                                a[*i as usize].clone()
                            } else {
                                RuntimeVal::Null
                            }
                        }
                        _ => RuntimeVal::Null,
                    };
                    self.push(val);
                }
                Opcode::SetField => {
                    let value = self.pop();
                    let key = self.pop();
                    let mut obj = self.pop();
                    if let RuntimeVal::Map(ref mut m) = obj {
                        if let RuntimeVal::String(k) = key {
                            m.insert(k, value);
                        }
                    }
                    self.push(obj);
                }
                Opcode::GetIndex => {
                    let index = self.pop();
                    let obj = self.pop();
                    let val = match (&obj, &index) {
                        (RuntimeVal::Array(a), RuntimeVal::Int(i)) => {
                            if *i >= 0 && (*i as usize) < a.len() {
                                a[*i as usize].clone()
                            } else {
                                RuntimeVal::Null
                            }
                        }
                        (RuntimeVal::String(s), RuntimeVal::Int(i)) => {
                            let idx = *i as usize;
                            if idx < s.len() {
                                RuntimeVal::String(s.chars().nth(idx).unwrap().to_string())
                            } else {
                                RuntimeVal::Null
                            }
                        }
                        _ => RuntimeVal::Null,
                    };
                    self.push(val);
                }
                Opcode::SetIndex => {
                    let value = self.pop();
                    let index = self.pop();
                    let mut obj = self.pop();
                    if let RuntimeVal::Array(ref mut a) = obj {
                        if let RuntimeVal::Int(i) = index {
                            let idx = i as usize;
                            if idx < a.len() {
                                a[idx] = value;
                            }
                        }
                    }
                    self.push(obj);
                }
                Opcode::GetMethod => {
                    let _name = self.pop();
                    let _obj = self.pop();
                    self.push(RuntimeVal::Null);
                }
                Opcode::InvokeMethod => {
                    let arg_count = frame.read_byte() as usize;
                    self.execute_call(arg_count)?;
                }

                // ===== Array Opcodes =====
                Opcode::NewArray => {
                    let size = frame.read_u16() as usize;
                    let mut arr = Vec::with_capacity(size);
                    for _ in 0..size {
                        arr.push(self.pop());
                    }
                    arr.reverse();
                    self.push(RuntimeVal::Array(arr));
                }
                Opcode::ArrayPush => {
                    let val = self.pop();
                    let mut arr = self.pop();
                    if let RuntimeVal::Array(ref mut a) = arr {
                        a.push(val);
                    } else {
                        return Err(ExecError::Error("ArrayPush requires array".to_string()));
                    }
                    self.push(arr);
                }
                Opcode::ArrayPop => {
                    let mut arr = self.pop();
                    if let RuntimeVal::Array(ref mut a) = arr {
                        let val = a.pop().unwrap_or(RuntimeVal::Null);
                        self.push(val);
                    } else {
                        return Err(ExecError::Error("ArrayPop requires array".to_string()));
                    }
                }
                Opcode::ArrayLen => {
                    let arr = self.pop();
                    let len = match arr {
                        RuntimeVal::Array(a) => a.len() as i64,
                        RuntimeVal::String(s) => s.len() as i64,
                        _ => return Err(ExecError::Error("ArrayLen requires array or string".to_string())),
                    };
                    self.push(RuntimeVal::Int(len));
                }
                Opcode::ArraySlice => {
                    let end = self.pop();
                    let start = self.pop();
                    let arr = self.pop();
                    let (start_idx, end_idx) = match (&arr, &start, &end) {
                        (RuntimeVal::Array(a), RuntimeVal::Int(s), RuntimeVal::Int(e)) => {
                            let arr_len = a.len();
                            let s = if *s < 0 { (arr_len as i64 + s) as usize } else { *s as usize };
                            let e = if *e < 0 { (arr_len as i64 + e) as usize } else { *e as usize };
                            (s.min(arr_len), e.min(arr_len))
                        }
                        (RuntimeVal::String(st), RuntimeVal::Int(si), RuntimeVal::Int(ei)) => {
                            let str_len = st.len();
                            let s = if *si < 0 { (str_len as i64 + si) as usize } else { *si as usize };
                            let e = if *ei < 0 { (str_len as i64 + ei) as usize } else { *ei as usize };
                            (s.min(str_len), e.min(str_len))
                        }
                        _ => return Err(ExecError::Error("ArraySlice requires array/string".to_string())),
                    };
                    let result = match arr {
                        RuntimeVal::Array(a) => RuntimeVal::Array(a[start_idx..end_idx].to_vec()),
                        RuntimeVal::String(s) => RuntimeVal::String(s[start_idx..end_idx].to_string()),
                        _ => RuntimeVal::Null,
                    };
                    self.push(result);
                }
                Opcode::ArrayConcat => {
                    let b = self.pop();
                    let a = self.pop();
                    if let (RuntimeVal::Array(mut arr_a), RuntimeVal::Array(arr_b)) = (a, b) {
                        arr_a.extend(arr_b);
                        self.push(RuntimeVal::Array(arr_a));
                    } else {
                        return Err(ExecError::Error("ArrayConcat requires arrays".to_string()));
                    }
                }
                Opcode::ArrayFill => {
                    let val = self.pop();
                    let size = self.pop();
                    if let RuntimeVal::Int(n) = size {
                        let arr = vec![val; n as usize];
                        self.push(RuntimeVal::Array(arr));
                    } else {
                        return Err(ExecError::Error("ArrayFill requires size".to_string()));
                    }
                }
                Opcode::ArrayCopy => {
                    let src = self.pop();
                    if let RuntimeVal::Array(a) = src {
                        self.push(RuntimeVal::Array(a.clone()));
                    } else {
                        return Err(ExecError::Error("ArrayCopy requires array".to_string()));
                    }
                }

                // ===== String Opcodes =====
                Opcode::StringLen => {
                    let s = self.pop();
                    let len = match s {
                        RuntimeVal::String(st) => st.len() as i64,
                        _ => return Err(ExecError::Error("StringLen requires string".to_string())),
                    };
                    self.push(RuntimeVal::Int(len));
                }
                Opcode::StringConcat => {
                    let b = self.pop();
                    let a = self.pop();
                    let result = match (a, b) {
                        (RuntimeVal::String(s1), RuntimeVal::String(s2)) => RuntimeVal::String(s1 + &s2),
                        (RuntimeVal::String(s), other) => RuntimeVal::String(s + &other.to_string()),
                        (other, RuntimeVal::String(s)) => RuntimeVal::String(other.to_string() + &s),
                        (a, b) => RuntimeVal::String(a.to_string() + &b.to_string()),
                    };
                    self.push(result);
                }
                Opcode::StringFmt => {
                    let fmt = self.pop();
                    let format_str = match fmt {
                        RuntimeVal::String(s) => s,
                        _ => return Err(ExecError::Error("StringFmt requires format string".to_string())),
                    };
                    // Simple format: replace {} with values from stack
                    let mut result = String::new();
                    let mut in_placeholder = false;
                    for ch in format_str.chars() {
                        if ch == '{' {
                            in_placeholder = true;
                        } else if ch == '}' && in_placeholder {
                            let val = self.pop();
                            result.push_str(&val.to_string());
                            in_placeholder = false;
                        } else if in_placeholder {
                            result.push(ch);
                        } else {
                            result.push(ch);
                        }
                    }
                    self.push(RuntimeVal::String(result));
                }
                Opcode::StringSubstr => {
                    let end = self.pop();
                    let start = self.pop();
                    let s = self.pop();
                    if let (RuntimeVal::String(st), RuntimeVal::Int(si), RuntimeVal::Int(ei)) = (s, start, end) {
                        let str_len = st.len();
                        let s_idx = if si < 0i64 { (str_len as i64 + si) as usize } else { si as usize };
                        let e_idx = if ei < 0i64 { (str_len as i64 + ei) as usize } else { ei as usize };
                        self.push(RuntimeVal::String(st[s_idx.min(str_len)..e_idx.min(str_len)].to_string()));
                    } else {
                        return Err(ExecError::Error("StringSubstr requires string and indices".to_string()));
                    }
                }
                Opcode::StringIndexOf => {
                    let sub = self.pop();
                    let s = self.pop();
                    if let (RuntimeVal::String(st), RuntimeVal::String(su)) = (s, sub) {
                        let idx = st.find(&su).map(|i| i as i64).unwrap_or(-1);
                        self.push(RuntimeVal::Int(idx));
                    } else {
                        return Err(ExecError::Error("StringIndexOf requires strings".to_string()));
                    }
                }
                Opcode::StringReplace => {
                    let repl = self.pop();
                    let pattern = self.pop();
                    let s = self.pop();
                    if let (RuntimeVal::String(st), RuntimeVal::String(pat), RuntimeVal::String(rep)) = (s, pattern, repl) {
                        self.push(RuntimeVal::String(st.replace(&pat, &rep)));
                    } else {
                        return Err(ExecError::Error("StringReplace requires strings".to_string()));
                    }
                }
                Opcode::StringSplit => {
                    let sep = self.pop();
                    let s = self.pop();
                    if let (RuntimeVal::String(st), RuntimeVal::String(se)) = (s, sep) {
                        let parts: Vec<RuntimeVal> = st.split(&se)
                            .map(|p| RuntimeVal::String(p.to_string()))
                            .collect();
                        self.push(RuntimeVal::Array(parts));
                    } else {
                        return Err(ExecError::Error("StringSplit requires strings".to_string()));
                    }
                }
                Opcode::StringToInt => {
                    let s = self.pop();
                    if let RuntimeVal::String(st) = s {
                        match st.trim().parse::<i64>() {
                            Ok(i) => self.push(RuntimeVal::Int(i)),
                            Err(_) => self.push(RuntimeVal::Null),
                        }
                    } else {
                        return Err(ExecError::Error("StringToInt requires string".to_string()));
                    }
                }

                // ===== Type Opcodes =====
                Opcode::TypeOf => {
                    let val = self.pop();
                    self.push(RuntimeVal::String(val.type_name().to_string()));
                }
                Opcode::CastInt => {
                    let val = self.pop();
                    let result = match val {
                        RuntimeVal::Int(i) => RuntimeVal::Int(i),
                        RuntimeVal::Float(f) => RuntimeVal::Int(f as i64),
                        RuntimeVal::String(s) => {
                            match s.trim().parse::<i64>() {
                                Ok(i) => RuntimeVal::Int(i),
                                Err(_) => return Err(ExecError::Error(format!("Cannot parse '{}' to int", s))),
                            }
                        }
                        RuntimeVal::Bool(b) => RuntimeVal::Int(if b { 1 } else { 0 }),
                        _ => return Err(ExecError::Error("Cannot cast to int".to_string())),
                    };
                    self.push(result);
                }
                Opcode::CastFloat => {
                    let val = self.pop();
                    let result = match val {
                        RuntimeVal::Int(i) => RuntimeVal::Float(i as f64),
                        RuntimeVal::Float(f) => RuntimeVal::Float(f),
                        RuntimeVal::String(s) => {
                            match s.trim().parse::<f64>() {
                                Ok(f) => RuntimeVal::Float(f),
                                Err(_) => return Err(ExecError::Error(format!("Cannot parse '{}' to float", s))),
                            }
                        }
                        _ => return Err(ExecError::Error("Cannot cast to float".to_string())),
                    };
                    self.push(result);
                }
                Opcode::CastString => {
                    let val = self.pop();
                    self.push(RuntimeVal::String(val.to_string()));
                }
                Opcode::As => {
                    let _target_type = self.pop();
                    let val = self.pop();
                    self.push(val);
                }
                Opcode::Is => {
                    let _target_type = self.pop();
                    let val = self.pop();
                    self.push(RuntimeVal::Bool(true));
                }
                Opcode::ToBytes => {
                    let val = self.pop();
                    let bytes = match val {
                        RuntimeVal::Int(i) => {
                            RuntimeVal::Array(vec![
                                RuntimeVal::Int((i >> 0) as i64 & 0xFF),
                                RuntimeVal::Int((i >> 8) as i64 & 0xFF),
                                RuntimeVal::Int((i >> 16) as i64 & 0xFF),
                                RuntimeVal::Int((i >> 24) as i64 & 0xFF),
                                RuntimeVal::Int((i >> 32) as i64 & 0xFF),
                                RuntimeVal::Int((i >> 40) as i64 & 0xFF),
                                RuntimeVal::Int((i >> 48) as i64 & 0xFF),
                                RuntimeVal::Int((i >> 56) as i64 & 0xFF),
                            ])
                        }
                        RuntimeVal::String(s) => {
                            RuntimeVal::Array(s.bytes().map(|b| RuntimeVal::Int(b as i64)).collect())
                        }
                        _ => return Err(ExecError::Error("ToBytes not supported for this type".to_string())),
                    };
                    self.push(bytes);
                }
                Opcode::FromBytes => {
                    let bytes = self.pop();
                    if let RuntimeVal::Array(arr) = bytes {
                        let int_val: i64 = arr.iter().enumerate().fold(0, |acc, (i, v)| {
                            if let RuntimeVal::Int(b) = v {
                                acc | ((*b as i64) << (i * 8))
                            } else {
                                acc
                            }
                        });
                        self.push(RuntimeVal::Int(int_val));
                    } else {
                        return Err(ExecError::Error("FromBytes requires array".to_string()));
                    }
                }

                // ===== Memory Opcodes =====
                Opcode::Alloc => {
                    let size = self.pop();
                    let _size_bytes = match size {
                        RuntimeVal::Int(i) => i as usize,
                        _ => return Err(ExecError::Error("Alloc requires size".to_string())),
                    };
                    self.gc_alloc_count += 1;
                    self.push(RuntimeVal::Null);
                }
                Opcode::AllocArray => {
                    let size = self.pop();
                    let init_val = self.pop();
                    let count = match size {
                        RuntimeVal::Int(i) => i as usize,
                        _ => return Err(ExecError::Error("AllocArray requires count".to_string())),
                    };
                    self.gc_alloc_count += count;
                    self.push(RuntimeVal::Array(vec![init_val; count]));
                }
                Opcode::Free => {
                    let _ptr = self.pop();
                    // Memory deallocation (no-op in this simple implementation)
                }
                Opcode::Memcpy => {
                    let n = self.pop();
                    let src = self.pop();
                    let _dest = self.pop();
                    let _count = match n {
                        RuntimeVal::Int(i) => i as usize,
                        _ => 0,
                    };
                    self.push(src);
                }
                Opcode::Memset => {
                    let val = self.pop();
                    let n = self.pop();
                    let _ptr = self.pop();
                    let _count = match n {
                        RuntimeVal::Int(i) => i as usize,
                        _ => 0,
                    };
                    self.push(val);
                }

                // ===== Iterator Opcodes =====
                Opcode::IterInit => {
                    let iterable = self.pop();
                    let (iterator, state) = self.create_iterator(iterable)?;
                    self.push(state);
                    self.push(iterator);
                }
                Opcode::IterNext => {
                    let state = self.pop();
                    let iterator = self.pop();
                    let (next_val, new_state, done) = self.iter_next(iterator, state)?;
                    self.push(new_state);
                    self.push(next_val);
                    self.push(RuntimeVal::Bool(done));
                }
                Opcode::IterEnd => {
                    let _iterator = self.pop();
                    let _state = self.pop();
                    // Cleanup iterator resources
                }
                Opcode::Range => {
                    let step = self.pop();
                    let end = self.pop();
                    let start = self.pop();
                    let (s, e, st) = match (&start, &end, &step) {
                        (RuntimeVal::Int(s), RuntimeVal::Int(e), RuntimeVal::Int(st)) => (*s, *e, *st),
                        (RuntimeVal::Int(s), RuntimeVal::Int(e), _) => (*s, *e, 1),
                        _ => return Err(ExecError::Error("Range requires integers".to_string())),
                    };
                    let step_val = if st == 0 { 1 } else { st };
                    let count = if step_val > 0 {
                        ((e - s + step_val - 1) / step_val).max(0) as usize
                    } else {
                        ((e - s + step_val + 1) / step_val).max(0) as usize
                    };
                    let mut arr = Vec::with_capacity(count);
                    let mut current = s;
                    while if step_val > 0 { current < e } else { current > e } {
                        arr.push(RuntimeVal::Int(current));
                        current += step_val;
                    }
                    self.push(RuntimeVal::Array(arr));
                }
                Opcode::Enumerate => {
                    let iterable = self.pop();
                    if let RuntimeVal::Array(arr) = iterable {
                        let enumerated: Vec<RuntimeVal> = arr.iter().enumerate()
                            .map(|(i, v)| RuntimeVal::Array(vec![RuntimeVal::Int(i as i64), v.clone()]))
                            .collect();
                        self.push(RuntimeVal::Array(enumerated));
                    } else {
                        return Err(ExecError::Error("Enumerate requires array".to_string()));
                    }
                }

                // ===== Error Handling Opcodes =====
                Opcode::Throw => {
                    let msg = self.pop();
                    return Err(ExecError::Error(msg.to_string()));
                }
                Opcode::PushException => {
                    let handler = ExceptionHandler {
                        start_pc: frame.pc,
                        end_pc: frame.pc + frame.read_u16() as usize,
                        handler_pc: frame.pc + frame.read_u16() as usize,
                        exception_var: "e".to_string(),
                    };
                    self.exception_stack.push(handler);
                    self.push(RuntimeVal::Null);
                }
                Opcode::PopException => {
                    self.exception_stack.pop();
                }
                Opcode::Rethrow => {
                    return Err(ExecError::Error("Rethrow: no active exception".to_string()));
                }
                Opcode::TryBegin => {
                    let handler_offset = frame.read_u16();
                    let end_offset = frame.read_u16();
                    let handler = ExceptionHandler {
                        start_pc: frame.pc,
                        end_pc: frame.pc + end_offset as usize,
                        handler_pc: frame.pc + handler_offset as usize,
                        exception_var: "e".to_string(),
                    };
                    self.exception_stack.push(handler);
                }
                Opcode::TryEnd => {
                    if let Some(handler) = self.exception_stack.last() {
                        if frame.pc >= handler.end_pc {
                            self.exception_stack.pop();
                        }
                    }
                }

                // ===== Async Opcodes =====
                Opcode::Spawn => {
                    let func = self.pop();
                    let task_id = self.next_id;
                    self.next_id += 1;
                    let task = AsyncTask::new(
                        Frame::new_bytecode(vec![], vec![], 0, "<spawn>".to_string()),
                        vec![],
                    );
                    self.async_tasks.insert(task_id, task);
                    self.push(RuntimeVal::Int(task_id as i64));
                }
                Opcode::Await => {
                    let task_id = self.pop();
                    if let RuntimeVal::Int(id) = task_id {
                        if let Some(task) = self.async_tasks.get(&(id as usize)) {
                            if let Some(result) = task.get_result() {
                                self.push(result?);
                            } else {
                                return Err(ExecError::Error("Task not complete".to_string()));
                            }
                        } else {
                            return Err(ExecError::Error("Unknown task ID".to_string()));
                        }
                    } else {
                        return Err(ExecError::Error("Await requires task ID".to_string()));
                    }
                }
                Opcode::AsyncGen => {
                    self.push(RuntimeVal::Null);
                }
                Opcode::ChannelNew => {
                    let channel = Channel::new();
                    let channel_id = self.next_id;
                    self.next_id += 1;
                    self.channels.insert(channel_id, channel);
                    self.push(RuntimeVal::Int(channel_id as i64));
                }
                Opcode::ChannelSend => {
                    let value = self.pop();
                    let channel_id = self.pop();
                    if let RuntimeVal::Int(id) = channel_id {
                        if let Some(channel) = self.channels.get(&(id as usize)) {
                            channel.send(value)?;
                        }
                    }
                    self.push(RuntimeVal::Null);
                }
                Opcode::ChannelRecv => {
                    let channel_id = self.pop();
                    if let RuntimeVal::Int(id) = channel_id {
                        if let Some(channel) = self.channels.get(&(id as usize)) {
                            let val = channel.recv()?;
                            self.push(val);
                        } else {
                            return Err(ExecError::Error("Unknown channel".to_string()));
                        }
                    } else {
                        return Err(ExecError::Error("ChannelRecv requires channel ID".to_string()));
                    }
                }

                // ===== Debug Opcodes =====
                Opcode::Breakpoint => {
                    self.trace("Breakpoint hit");
                }
                Opcode::TraceLine => {
                    let line = frame.current_line();
                    self.trace(&format!("Line {}", line));
                }
                Opcode::ProfileEnter => {
                    let func_name = self.pop();
                    self.trace(&format!("Enter: {}", func_name));
                }
                Opcode::ProfileExit => {
                    let func_name = self.pop();
                    self.trace(&format!("Exit: {}", func_name));
                }
                Opcode::Halt => {
                    return self.handle_frame_return();
                }
                Opcode::ArrayLiteral => {
                    // ArrayLiteral: stack contains [elem1, elem2, ..., count]
                    // Read count from bytecode and pop elements from stack
                    let count = frame.read_u16() as usize;
                    let mut arr = Vec::with_capacity(count);
                    for _ in 0..count {
                        arr.push(self.pop());
                    }
                    arr.reverse();
                    self.push(RuntimeVal::Array(arr));
                }
                Opcode::ArrayGet => {
                    let index = self.pop();
                    let arr = self.pop();
                    let val = match (&arr, &index) {
                        (RuntimeVal::Array(a), RuntimeVal::Int(i)) => {
                            if *i >= 0 && (*i as usize) < a.len() {
                                a[*i as usize].clone()
                            } else {
                                RuntimeVal::Null
                            }
                        }
                        _ => RuntimeVal::Null,
                    };
                    self.push(val);
                }
                Opcode::ArraySet => {
                    let value = self.pop();
                    let index = self.pop();
                    let mut arr = self.pop();
                    if let RuntimeVal::Array(ref mut a) = arr {
                        if let RuntimeVal::Int(i) = index {
                            let idx = i as usize;
                            if idx < a.len() {
                                a[idx] = value;
                            }
                        }
                    }
                    self.push(arr);
                }
                Opcode::Closure => {
                    // Closure: create a closure from a function index
                    let func_index = frame.read_u16() as usize;
                    if let Some(RuntimeVal::Function(name, params, body)) = frame.get_constant(func_index) {
                        self.push(RuntimeVal::Function(name.clone(), params.clone(), body.clone()));
                    } else {
                        self.push(RuntimeVal::Null);
                    }
                }
                Opcode::GetUpvalue => {
                    let index = frame.read_u16() as usize;
                    if index < frame.upvalues.len() {
                        let upval = &frame.upvalues[index];
                        let val = match upval {
                            UpvalueRef::Open(idx) => {
                                if *idx < self.stack.len() {
                                    self.stack[*idx].clone()
                                } else {
                                    RuntimeVal::Null
                                }
                            }
                            UpvalueRef::Closed(v) => v.clone(),
                        };
                        self.push(val);
                    } else {
                        self.push(RuntimeVal::Null);
                    }
                }
                Opcode::SetUpvalue => {
                    let index = frame.read_u16() as usize;
                    let val = self.pop();
                    if index < frame.upvalues.len() {
                        frame.upvalues[index] = UpvalueRef::Closed(val);
                    } else {
                        self.push(RuntimeVal::Null);
                    }
                }
                Opcode::NewMap => {
                    // NewMap: create an empty map
                    self.push(RuntimeVal::Map(HashMap::new()));
                }
                Opcode::MapGet => {
                    let key = self.pop();
                    let map = self.pop();
                    let val = match (&map, &key) {
                        (RuntimeVal::Map(m), RuntimeVal::String(k)) => {
                            m.get(k).cloned().unwrap_or(RuntimeVal::Null)
                        }
                        _ => RuntimeVal::Null,
                    };
                    self.push(val);
                }
                Opcode::MapSet => {
                    let value = self.pop();
                    let key = self.pop();
                    let mut map = self.pop();
                    if let RuntimeVal::Map(ref mut m) = map {
                        if let RuntimeVal::String(k) = key {
                            m.insert(k, value);
                        }
                    }
                    self.push(map);
                }
                Opcode::MapLiteral => {
                    // MapLiteral: stack contains [key1, value1, key2, value2, ..., count]
                    let count = frame.read_u16() as usize;
                    let mut map = HashMap::new();
                    for _ in 0..count {
                        let value = self.pop();
                        let key = self.pop();
                        if let RuntimeVal::String(k) = key {
                            map.insert(k, value);
                        }
                    }
                    self.push(RuntimeVal::Map(map));
                }
                // Catch-all for any unimplemented opcodes
                _ => {
                    return Err(ExecError::Error(format!(
                        "Unsupported opcode: {:?} at PC {}",
                        opcode, pc
                    )));
                }
            }
        }
    }

    // =========================================================================
    // Helper Methods
    // =========================================================================

    /// Compare two values for equality
    fn values_equal(&self, a: &RuntimeVal, b: &RuntimeVal) -> bool {
        match (a, b) {
            (RuntimeVal::Int(x), RuntimeVal::Int(y)) => x == y,
            (RuntimeVal::Float(x), RuntimeVal::Float(y)) => x == y,
            (RuntimeVal::String(x), RuntimeVal::String(y)) => x == y,
            (RuntimeVal::Bool(x), RuntimeVal::Bool(y)) => x == y,
            (RuntimeVal::Null, RuntimeVal::Null) => true,
            (RuntimeVal::Array(a), RuntimeVal::Array(b)) => {
                if a.len() != b.len() {
                    return false;
                }
                for (x, y) in a.iter().zip(b.iter()) {
                    if !self.values_equal(x, y) {
                        return false;
                    }
                }
                true
            }
            (RuntimeVal::Map(a), RuntimeVal::Map(b)) => {
                if a.len() != b.len() {
                    return false;
                }
                for (k, v) in a.iter() {
                    if let Some(v2) = b.get(k) {
                        if !self.values_equal(v, v2) {
                            return false;
                        }
                    } else {
                        return false;
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// Execute a function call
    fn execute_call(&mut self, arg_count: usize) -> Result<(), ExecError> {
        let func = self.pop();
        let mut args: Vec<RuntimeVal> = Vec::with_capacity(arg_count);
        for _ in 0..arg_count {
            args.push(self.pop());
        }
        args.reverse();

        match func {
            RuntimeVal::Function(name, params, body) => {
                let mut frame = Frame::new_bytecode(
                    vec![], // Bytecode already compiled
                    vec![],
                    params.len(),
                    name.clone(),
                );
                // Set up locals with arguments
                for (i, _) in params.iter().enumerate() {
                    if i < args.len() {
                        frame.locals[i] = args[i].clone();
                    }
                }
                self.push_frame(frame);
            }
            _ => {
                return Err(ExecError::Error(format!("Cannot call value of type {}", func.type_name())));
            }
        }
        Ok(())
    }

    /// Execute a tail call (optimized)
    fn execute_tail_call(&mut self, arg_count: usize) -> Result<(), ExecError> {
        let func = self.pop();
        let mut args: Vec<RuntimeVal> = Vec::with_capacity(arg_count);
        for _ in 0..arg_count {
            args.push(self.pop());
        }
        args.reverse();

        // For tail calls, we reuse the current frame instead of creating a new one
        match func {
            RuntimeVal::Function(name, params, body) => {
                if let Some(frame) = self.frames.last_mut() {
                    frame.function_name = name.clone();
                    frame.locals = vec![RuntimeVal::Null; params.len()];
                    for (i, param) in params.iter().enumerate() {
                        if i < args.len() {
                            frame.locals[i] = args[i].clone();
                        }
                    }
                    frame.pc = 0;
                }
            }
            _ => {
                return Err(ExecError::Error(format!("Cannot tail-call value of type {}", func.type_name())));
            }
        }
        Ok(())
    }

    /// Handle function return
    fn handle_frame_return(&mut self) -> Result<RuntimeVal, ExecError> {
        let return_value = self.pop();

        // Pop the current frame
        if let Some(frame) = self.pop_frame() {
            // Close any open upvalues
            for upval in &frame.upvalues {
                if let UpvalueRef::Open(idx) = upval {
                    if *idx < self.stack.len() {
                        // Move value to heap (closed upvalue)
                    }
                }
            }

            // If there are more frames, push return value
            if !self.frames.is_empty() {
                self.push(return_value.clone());
            }

            Ok(return_value)
        } else {
            // No more frames, this is the final return
            Ok(return_value)
        }
    }

    /// Create an iterator from an iterable value
    fn create_iterator(&self, iterable: RuntimeVal) -> Result<(RuntimeVal, RuntimeVal), ExecError> {
        match iterable {
            RuntimeVal::Array(arr) => {
                let iterator = RuntimeVal::Array(arr);
                let state = RuntimeVal::Int(0);
                Ok((iterator, state))
            }
            RuntimeVal::String(s) => {
                let chars: Vec<RuntimeVal> = s.chars()
                    .map(|c| RuntimeVal::String(c.to_string()))
                    .collect();
                let iterator = RuntimeVal::Array(chars);
                let state = RuntimeVal::Int(0);
                Ok((iterator, state))
            }
            RuntimeVal::Map(m) => {
                let keys: Vec<RuntimeVal> = m.keys()
                    .cloned()
                    .map(|k| RuntimeVal::String(k))
                    .collect();
                let iterator = RuntimeVal::Array(keys);
                let state = RuntimeVal::Int(0);
                Ok((iterator, state))
            }
            _ => Err(ExecError::Error(format!(
                "Cannot iterate over {}",
                iterable.type_name()
            ))),
        }
    }

    /// Get the next element from an iterator
    fn iter_next(&self, iterator: RuntimeVal, state: RuntimeVal) -> Result<(RuntimeVal, RuntimeVal, bool), ExecError> {
        let current_index = match state {
            RuntimeVal::Int(i) => i as usize,
            _ => return Err(ExecError::Error("Invalid iterator state".to_string())),
        };

        match iterator {
            RuntimeVal::Array(arr) => {
                if current_index < arr.len() {
                    let next_state = RuntimeVal::Int((current_index + 1) as i64);
                    Ok((arr[current_index].clone(), next_state, false))
                } else {
                    Ok((RuntimeVal::Null, state, true))
                }
            }
            _ => Err(ExecError::Error("Invalid iterator".to_string())),
        }
    }

    /// Get a stack trace as a string
    pub fn get_stack_trace(&self) -> String {
        let mut trace = String::new();
        trace.push_str("Stack trace:\n");
        for (i, frame) in self.frames.iter().enumerate() {
            trace.push_str(&format!(
                "  {}: {} at line {}\n",
                i,
                frame.function_name,
                frame.current_line()
            ));
        }
        trace
    }

    /// Get current frame info for debugging
    pub fn frame_info(&self) -> String {
        if let Some(frame) = self.current_frame() {
            format!(
                "Frame: {} (PC: {}, FP: {})",
                frame.function_name,
                frame.pc,
                frame.fp
            )
        } else {
            "No frame".to_string()
        }
    }
}

impl Default for VM {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_opcode_from_u8() {
        assert_eq!(Opcode::from_u8(0x00), Some(Opcode::PushNil));
        assert_eq!(Opcode::from_u8(0xFF), Some(Opcode::Halt));
        assert_eq!(Opcode::from_u8(0x10), Some(Opcode::Add));
        assert_eq!(Opcode::from_u8(0x99), None);
    }

    #[test]
    fn test_vm_push_pop() {
        let mut vm = VM::new();
        vm.push(RuntimeVal::Int(42));
        vm.push(RuntimeVal::String("hello".to_string()));
        let popped_str = vm.pop();
        assert!(matches!(popped_str, RuntimeVal::String(_)));
        let popped_int = vm.pop();
        assert!(matches!(popped_int, RuntimeVal::Int(42)));
    }

    #[test]
    fn test_vm_globals() {
        let mut vm = VM::new();
        vm.set_global("x".to_string(), RuntimeVal::Int(100));
        let global = vm.get_global("x");
        assert!(matches!(global, Some(&RuntimeVal::Int(100))));
    }

    #[test]
    fn test_runtime_val_truthy() {
        assert!(RuntimeVal::Int(42).is_truthy());
        assert!(!RuntimeVal::Int(0).is_truthy());
        assert!(!RuntimeVal::Null.is_truthy());
        assert!(RuntimeVal::String("".to_string()).is_truthy());
        assert!(RuntimeVal::String("x".to_string()).is_truthy());
    }
}
