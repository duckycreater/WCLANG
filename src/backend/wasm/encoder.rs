// src/backend/wasm/encoder.rs
//! WebAssembly binary encoder.
//!
//! Provides the core binary encoding utilities for WebAssembly format.

use super::instructions::{WasmInstruction, BlockType, MemArg, InstructionEncoder};
use super::sections::{
    SectionId, ValType, FunctionType, TableType, Limits, GlobalType,
    Import, Export, ImportDesc, ExportDesc, Element, Data, FunctionBody,
    WasmModuleBuilder,
};

/// WASM module encoder that builds complete binary modules.
#[derive(Debug, Clone)]
pub struct WasmModule {
    types: Vec<FunctionType>,
    imports: Vec<(String, String, ImportDesc)>,
    functions: Vec<u32>,
    tables: Vec<TableType>,
    memories: Vec<Limits>,
    globals: Vec<(GlobalType, Vec<u8>)>,
    exports: Vec<(String, ExportDesc)>,
    start: Option<u32>,
    elements: Vec<Element>,
    codes: Vec<FunctionBody>,
    datas: Vec<Data>,
}

impl WasmModule {
    /// Create a new empty WASM module.
    pub fn new() -> Self {
        WasmModule {
            types: Vec::new(),
            imports: Vec::new(),
            functions: Vec::new(),
            tables: Vec::new(),
            memories: Vec::new(),
            globals: Vec::new(),
            exports: Vec::new(),
            start: None,
            elements: Vec::new(),
            codes: Vec::new(),
            datas: Vec::new(),
        }
    }

    /// Add a function type and return its index.
    pub fn add_type(&mut self, params: Vec<ValType>, results: Vec<ValType>) -> u32 {
        let idx = self.types.len() as u32;
        self.types.push(FunctionType::new(params, results));
        idx
    }

    /// Add a function signature and return its index.
    pub fn add_function(&mut self, type_idx: u32) -> u32 {
        let idx = self.functions.len() as u32;
        self.functions.push(type_idx);
        idx
    }

    /// Add an import.
    pub fn add_import(&mut self, module: &str, name: &str, desc: ImportDesc) {
        self.imports.push((module.to_string(), name.to_string(), desc));
    }

    /// Add a table.
    pub fn add_table(&mut self, elem_type: ValType, limits: Limits) {
        self.tables.push(TableType::new(elem_type, limits));
    }

    /// Add memory limits.
    pub fn add_memory(&mut self, limits: Limits) {
        self.memories.push(limits);
    }

    /// Add a global variable.
    pub fn add_global(&mut self, val_type: ValType, mutable: bool, init_code: Vec<u8>) {
        self.globals.push((GlobalType::new(val_type, mutable), init_code));
    }

    /// Add an export.
    pub fn add_export(&mut self, name: &str, desc: ExportDesc) {
        self.exports.push((name.to_string(), desc));
    }

    /// Set the start function.
    pub fn set_start(&mut self, func_idx: u32) {
        self.start = Some(func_idx);
    }

    /// Add an element segment.
    pub fn add_element(&mut self, table_idx: u32, init: Vec<u32>) {
        self.elements.push(Element::new(table_idx, init));
    }

    /// Add a function body.
    pub fn add_code(&mut self, locals: Vec<(u32, ValType)>, code: Vec<u8>) {
        self.codes.push(FunctionBody::new(locals, code));
    }

    /// Add a data segment.
    pub fn add_data(&mut self, memory_idx: u32, init: Vec<u8>) {
        self.datas.push(Data::new(memory_idx, init));
    }

    /// Encode the entire module to bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut builder = WasmModuleBuilder::new();
        
        // Transfer all data to builder
        for t in &self.types {
            builder.types.push(t.clone());
        }
        for (module, name, desc) in &self.imports {
            builder.imports.push(Import::new(module, name, desc.clone()));
        }
        for &idx in &self.functions {
            builder.functions.push(idx);
        }
        for t in &self.tables {
            builder.tables.push(t.clone());
        }
        for m in &self.memories {
            builder.memories.push(m.clone());
        }
        for (gt, code) in &self.globals {
            builder.globals.push((gt.clone(), code.clone()));
        }
        for (name, desc) in &self.exports {
            builder.exports.push(Export::new(name, desc.clone()));
        }
        builder.start = self.start;
        for e in &self.elements {
            builder.elements.push(e.clone());
        }
        for c in &self.codes {
            builder.codes.push(c.clone());
        }
        for d in &self.datas {
            builder.datas.push(d.clone());
        }
        
        builder.encode()
    }
}

impl Default for WasmModule {
    fn default() -> Self {
        Self::new()
    }
}

/// Main WASM binary encoder for low-level byte operations.
#[derive(Debug, Clone)]
pub struct WasmEncoder {
    buffer: Vec<u8>,
}

impl WasmEncoder {
    /// Create a new encoder.
    pub fn new() -> Self {
        WasmEncoder { buffer: Vec::new() }
    }

    /// Get the encoded bytes.
    pub fn into_bytes(self) -> Vec<u8> {
        self.buffer
    }

    /// Get a reference to the encoded bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buffer
    }

    /// Write the WASM magic number and version.
    pub fn write_header(&mut self) {
        self.buffer.extend_from_slice(b"\x00asm");
        self.buffer.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]);
    }

    /// Write a section with ID and payload.
    pub fn write_section(&mut self, section_id: u8, payload: &[u8]) {
        self.buffer.push(section_id);
        self.write_varuint32(payload.len() as u32);
        self.buffer.extend_from_slice(payload);
    }

    /// Write bytes directly.
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// Write a single byte.
    pub fn write_byte(&mut self, byte: u8) {
        self.buffer.push(byte);
    }

    /// Write a 32-bit unsigned integer in little-endian format.
    pub fn write_uint32(&mut self, val: u32) {
        self.buffer.extend_from_slice(&val.to_le_bytes());
    }

    /// Write a 64-bit unsigned integer in little-endian format.
    pub fn write_uint64(&mut self, val: u64) {
        self.buffer.extend_from_slice(&val.to_le_bytes());
    }

    /// Write a 32-bit float in little-endian format.
    pub fn write_float32(&mut self, val: f32) {
        self.buffer.extend_from_slice(&val.to_le_bytes());
    }

    /// Write a 64-bit float in little-endian format.
    pub fn write_float64(&mut self, val: f64) {
        self.buffer.extend_from_slice(&val.to_le_bytes());
    }

    /// Write a UTF-8 string.
    pub fn write_string(&mut self, s: &str) {
        self.write_varuint32(s.len() as u32);
        self.buffer.extend_from_slice(s.as_bytes());
    }

    /// Write a LEB128 unsigned 32-bit integer.
    pub fn write_varuint32(&mut self, mut val: u32) {
        loop {
            let byte = (val & 0x7F) as u8;
            val >>= 7;
            if val != 0 {
                self.buffer.push(byte | 0x80);
            } else {
                self.buffer.push(byte);
                break;
            }
        }
    }

    /// Write a LEB128 signed 32-bit integer.
    pub fn write_varint32(&mut self, mut val: i32) {
        loop {
            let byte = (val & 0x7F) as u8;
            val >>= 7;
            if (val == 0 && byte & 0x40 == 0) || (val == -1 && byte & 0x40 != 0) {
                self.buffer.push(byte);
                break;
            } else {
                self.buffer.push(byte | 0x80);
            }
        }
    }

    /// Write a value type.
    pub fn write_valtype(&mut self, ty: ValType) {
        self.buffer.push(ty.to_byte());
    }

    /// Write a block type.
    pub fn write_blocktype(&mut self, bt: BlockType) {
        match bt {
            BlockType::Empty => self.buffer.push(0x40),
            BlockType::Single(vt) => self.buffer.push(vt.to_byte()),
            BlockType::TypeIndex(idx) => self.write_varint32(idx as i32),
        }
    }

    /// Write a memory argument.
    pub fn write_memarg(&mut self, memarg: MemArg) {
        self.write_varuint32(memarg.align);
        self.write_varuint32(memarg.offset);
    }

    /// Write a WASM instruction.
    pub fn write_instruction(&mut self, inst: &WasmInstruction) {
        let bytes = InstructionEncoder::encode(inst);
        self.buffer.extend_from_slice(&bytes);
    }
}

impl Default for WasmEncoder {
    fn default() -> Self {
        Self::new()
    }
}

/// Encode a simple WASM module with a single function.
pub fn encode_simple_module(
    param_types: Vec<ValType>,
    result_types: Vec<ValType>,
    instructions: Vec<WasmInstruction>,
) -> Vec<u8> {
    let mut encoder = WasmEncoder::new();
    encoder.write_header();

    // Type section (ID = 1)
    let mut type_payload = Vec::new();
    encoder.write_varuint32(1);
    type_payload.push(0x60);
    encoder.write_varuint32(param_types.len() as u32);
    for p in &param_types {
        type_payload.push(p.to_byte());
    }
    encoder.write_varuint32(result_types.len() as u32);
    for r in &result_types {
        type_payload.push(r.to_byte());
    }
    encoder.write_section(1, &type_payload);

    // Function section (ID = 3)
    let mut func_payload = Vec::new();
    encoder.write_varuint32(1);
    encoder.write_varuint32(0);
    encoder.write_section(3, &func_payload);

    // Export section (ID = 7)
    let mut export_payload = Vec::new();
    encoder.write_varuint32(1);
    encoder.write_string("run");
    encoder.write_byte(0x00);
    encoder.write_varuint32(0);
    encoder.write_section(7, &export_payload);

    // Code section (ID = 10)
    let mut code_payload = Vec::new();
    encoder.write_varuint32(1);
    encoder.write_varuint32(0); // 0 locals
    for inst in &instructions {
        encoder.write_instruction(inst);
    }
    encoder.write_byte(0x0B); // end
    encoder.write_section(10, &code_payload);

    encoder.into_bytes()
}

/// Encode WASI import types.
pub fn encode_wasi_types() -> Vec<FunctionType> {
    vec![
        FunctionType::new(
            vec![ValType::I32, ValType::I32, ValType::I32, ValType::I32],
            vec![ValType::I32],
        ),
        FunctionType::new(vec![ValType::I32], vec![ValType::I32]),
        FunctionType::new(vec![ValType::I32], vec![]),
    ]
}

/// Encode an empty module.
pub fn encode_empty_module() -> Vec<u8> {
    let mut encoder = WasmEncoder::new();
    encoder.write_header();
    encoder.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_header() {
        let mut encoder = WasmEncoder::new();
        encoder.write_header();
        let bytes = encoder.into_bytes();
        assert_eq!(&bytes[0..4], b"\0asm");
        assert_eq!(&bytes[4..8], &[0x01, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn test_string_encoding() {
        let mut encoder = WasmEncoder::new();
        encoder.write_string("hello");
        let bytes = encoder.into_bytes();
        assert_eq!(bytes, vec![0x05, 0x68, 0x65, 0x6C, 0x6C, 0x6F]);
    }

    #[test]
    fn test_varuint32() {
        let mut encoder = WasmEncoder::new();
        encoder.write_varuint32(42);
        let bytes = encoder.into_bytes();
        assert_eq!(bytes, vec![42]);

        let mut encoder = WasmEncoder::new();
        encoder.write_varuint32(300);
        let bytes = encoder.into_bytes();
        assert_eq!(bytes, vec![0xAC, 0x02]);
    }

    #[test]
    fn test_simple_module() {
        let instructions = vec![
            WasmInstruction::I32Const(1),
            WasmInstruction::I32Const(2),
            WasmInstruction::I32Add,
            WasmInstruction::End,
        ];
        let bytes = encode_simple_module(
            vec![],
            vec![ValType::I32],
            instructions,
        );
        assert!(!bytes.is_empty());
        assert_eq!(&bytes[0..4], b"\0asm");
    }

    #[test]
    fn test_empty_module() {
        let bytes = encode_empty_module();
        assert!(!bytes.is_empty());
        assert_eq!(&bytes[0..4], b"\0asm");
    }

    #[test]
    fn test_wasm_module_basic() {
        let mut module = WasmModule::new();
        
        let type_idx = module.add_type(vec![ValType::I32], vec![ValType::I32]);
        assert_eq!(type_idx, 0);
        
        let func_idx = module.add_function(type_idx);
        assert_eq!(func_idx, 0);
        
        module.add_export("add", ExportDesc::Function(func_idx));
        
        let code = vec![
            WasmInstruction::LocalGet(0),
            WasmInstruction::LocalGet(1),
            WasmInstruction::I32Add,
            WasmInstruction::End,
        ];
        module.add_code(vec![], code);
        
        let bytes = module.encode();
        
        assert_eq!(&bytes[0..4], b"\0asm");
        assert_eq!(&bytes[4..8], &[0x01, 0x00, 0x00, 0x00]);
    }
}
