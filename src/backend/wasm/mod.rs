// WASM backend implementation
// WebAssembly binary format encoder and compiler

pub mod encoder;
pub mod instructions;
pub mod sections;
pub mod types;
pub mod compiler;

pub use encoder::{WasmEncoder, WasmModule};
pub use instructions::{WasmInstruction, BlockType, MemArg, InstructionEncoder};
pub use sections::{
    SectionId, ValType, FunctionType, TableType, Limits, GlobalType,
    Import, Export, ImportDesc, ExportDesc, Element, Data, FunctionBody,
    WasmModuleBuilder,
};
pub use types::HeapType;
pub use compiler::{WasmCompiler, CompileError, CompileResult};
