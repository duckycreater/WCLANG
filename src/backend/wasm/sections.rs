// src/backend/wasm/sections.rs
//! WebAssembly section encoding.
//!
//! Implements encoding for all WASM sections:
//! - Type section (section ID 1)
//! - Import section (section ID 2)
//! - Function section (section ID 3)
//! - Table section (section ID 4)
//! - Memory section (section ID 5)
//! - Global section (section 6)
//! - Export section (section 7)
//! - Start section (section 8)
//! - Element section (section 9)
//! - Code section (section 10)
//! - Data section (section 11)
//! - DataCount section (section 12)

/// WASM section IDs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionId {
    Custom = 0,
    Type = 1,
    Import = 2,
    Function = 3,
    Table = 4,
    Memory = 5,
    Global = 6,
    Export = 7,
    Start = 8,
    Element = 9,
    Code = 10,
    Data = 11,
    DataCount = 12,
}

impl SectionId {
    /// Convert section ID to byte.
    pub fn to_byte(&self) -> u8 {
        *self as u8
    }

    /// Get section name for debugging.
    pub fn name(&self) -> &'static str {
        match self {
            SectionId::Custom => "custom",
            SectionId::Type => "type",
            SectionId::Import => "import",
            SectionId::Function => "function",
            SectionId::Table => "table",
            SectionId::Memory => "memory",
            SectionId::Global => "global",
            SectionId::Export => "export",
            SectionId::Start => "start",
            SectionId::Element => "element",
            SectionId::Code => "code",
            SectionId::Data => "data",
            SectionId::DataCount => "data_count",
        }
    }
}

/// Value types in WASM
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValType {
    I32 = 0x7F,
    I64 = 0x7E,
    F32 = 0x7D,
    F64 = 0x7C,
    V128 = 0x7B,
    Funcref = 0x70,
    Externref = 0x6F,
    Void = 0x40,
}

impl ValType {
    /// Convert to byte representation.
    pub fn to_byte(&self) -> u8 {
        *self as u8
    }

    /// Parse from string representation.
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "i32" => Some(ValType::I32),
            "i64" => Some(ValType::I64),
            "f32" => Some(ValType::F32),
            "f64" => Some(ValType::F64),
            "v128" => Some(ValType::V128),
            "funcref" => Some(ValType::Funcref),
            "externref" => Some(ValType::Externref),
            _ => None,
        }
    }

    /// Check if this is a numeric type (i32, i64, f32, f64).
    pub fn is_numeric(&self) -> bool {
        matches!(self, ValType::I32 | ValType::I64 | ValType::F32 | ValType::F64)
    }

    /// Check if this is a reference type.
    pub fn is_reference(&self) -> bool {
        matches!(self, ValType::Funcref | ValType::Externref)
    }

    /// Get the byte size of this type.
    pub fn byte_size(&self) -> u32 {
        match self {
            ValType::I32 | ValType::F32 => 4,
            ValType::I64 | ValType::F64 => 8,
            ValType::V128 => 16,
            ValType::Funcref | ValType::Externref => 8,
            ValType::Void => 0,
        }
    }
}

/// Function type signature
#[derive(Debug, Clone)]
pub struct FunctionType {
    pub params: Vec<ValType>,
    pub results: Vec<ValType>,
}

impl FunctionType {
    /// Create a new function type.
    pub fn new(params: Vec<ValType>, results: Vec<ValType>) -> Self {
        FunctionType { params, results }
    }

    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(0x60); // Function type marker
        encode_varuint32(self.params.len() as u32, out);
        for p in &self.params {
            out.push(p.to_byte());
        }
        encode_varuint32(self.results.len() as u32, out);
        for r in &self.results {
            out.push(r.to_byte());
        }
    }

    /// Get the total parameter count.
    pub fn param_count(&self) -> u32 {
        self.params.len() as u32
    }

    /// Get the total result count.
    pub fn result_count(&self) -> u32 {
        self.results.len() as u32
    }
}

/// Table type
#[derive(Debug, Clone)]
pub struct TableType {
    pub elem_type: ValType,
    pub limits: Limits,
}

impl TableType {
    /// Create a new table type.
    pub fn new(elem_type: ValType, limits: Limits) -> Self {
        TableType { elem_type, limits }
    }

    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.elem_type.to_byte());
        self.limits.encode(out);
    }
}

/// Memory limits
#[derive(Debug, Clone)]
pub struct Limits {
    pub min: u32,
    pub max: Option<u32>,
}

impl Limits {
    /// Create limits with just minimum.
    pub fn new(min: u32) -> Self {
        Limits { min, max: None }
    }

    /// Create limits with both min and max.
    pub fn with_max(min: u32, max: u32) -> Self {
        Limits { min, max: Some(max) }
    }

    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        match self.max {
            Some(max) => {
                out.push(0x01); // Has max flag
                encode_varuint32(self.min, out);
                encode_varuint32(max, out);
            }
            None => {
                out.push(0x00); // No max flag
                encode_varuint32(self.min, out);
            }
        }
    }

    /// Get the minimum in pages (64KB each).
    pub fn min_pages(&self) -> u32 {
        self.min
    }

    /// Get the maximum in pages.
    pub fn max_pages(&self) -> Option<u32> {
        self.max
    }
}

/// Global type
#[derive(Debug, Clone)]
pub struct GlobalType {
    pub val_type: ValType,
    pub mutable: bool,
}

impl GlobalType {
    /// Create a new global type.
    pub fn new(val_type: ValType, mutable: bool) -> Self {
        GlobalType { val_type, mutable }
    }

    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.val_type.to_byte());
        out.push(if self.mutable { 0x01 } else { 0x00 });
    }
}

/// Import descriptor
#[derive(Debug, Clone)]
pub enum ImportDesc {
    Function(u32),
    Table(TableType),
    Memory(Limits),
    Global(GlobalType),
}

impl ImportDesc {
    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        match self {
            ImportDesc::Function(idx) => {
                out.push(0x00);
                encode_varuint32(*idx, out);
            }
            ImportDesc::Table(tt) => {
                out.push(0x01);
                tt.encode(out);
            }
            ImportDesc::Memory(limits) => {
                out.push(0x02);
                limits.encode(out);
            }
            ImportDesc::Global(gt) => {
                out.push(0x03);
                gt.encode(out);
            }
        }
    }
}

/// Import entry
#[derive(Debug, Clone)]
pub struct Import {
    pub module: String,
    pub name: String,
    pub desc: ImportDesc,
}

impl Import {
    /// Create a new import.
    pub fn new(module: &str, name: &str, desc: ImportDesc) -> Self {
        Import {
            module: module.to_string(),
            name: name.to_string(),
            desc,
        }
    }

    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        Self::encode_str(&self.module, out);
        Self::encode_str(&self.name, out);
        self.desc.encode(out);
    }

    fn encode_str(s: &str, out: &mut Vec<u8>) {
        encode_varuint32(s.len() as u32, out);
        out.extend_from_slice(s.as_bytes());
    }
}

/// Export descriptor
#[derive(Debug, Clone)]
pub enum ExportDesc {
    Function(u32),
    Table(u32),
    Memory(u32),
    Global(u32),
}

impl ExportDesc {
    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        match self {
            ExportDesc::Function(idx) => {
                out.push(0x00);
                encode_varuint32(*idx, out);
            }
            ExportDesc::Table(idx) => {
                out.push(0x01);
                encode_varuint32(*idx, out);
            }
            ExportDesc::Memory(idx) => {
                out.push(0x02);
                encode_varuint32(*idx, out);
            }
            ExportDesc::Global(idx) => {
                out.push(0x03);
                encode_varuint32(*idx, out);
            }
        }
    }

    /// Get the export kind byte.
    pub fn kind_byte(&self) -> u8 {
        match self {
            ExportDesc::Function(_) => 0x00,
            ExportDesc::Table(_) => 0x01,
            ExportDesc::Memory(_) => 0x02,
            ExportDesc::Global(_) => 0x03,
        }
    }
}

/// Export entry
#[derive(Debug, Clone)]
pub struct Export {
    pub name: String,
    pub desc: ExportDesc,
}

impl Export {
    /// Create a new export.
    pub fn new(name: &str, desc: ExportDesc) -> Self {
        Export {
            name: name.to_string(),
            desc,
        }
    }

    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        encode_varuint32(self.name.len() as u32, out);
        out.extend_from_slice(self.name.as_bytes());
        self.desc.encode(out);
    }
}

/// Element segment
#[derive(Debug, Clone)]
pub struct Element {
    pub table_idx: u32,
    pub offset_expr: Vec<u8>,
    pub init: Vec<u32>,
}

impl Element {
    /// Create a new element segment.
    pub fn new(table_idx: u32, init: Vec<u32>) -> Self {
        Element {
            table_idx,
            offset_expr: vec![],
            init,
        }
    }

    /// Create a passive element segment.
    pub fn passive(table_idx: u32, init: Vec<u32>) -> Self {
        Element {
            table_idx,
            offset_expr: vec![],
            init,
        }
    }

    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        // Table index
        encode_varuint32(self.table_idx, out);
        
        // Offset expression (i32.const 0, end) if present
        if self.offset_expr.is_empty() {
            out.push(0x41); // i32.const
            out.push(0x00); // 0
            out.push(0x0B); // end
        } else {
            out.extend_from_slice(&self.offset_expr);
        }
        
        // Number of elements
        encode_varuint32(self.init.len() as u32, out);
        
        // Element indices
        for idx in &self.init {
            encode_varuint32(*idx, out);
        }
    }
}

/// Data segment
#[derive(Debug, Clone)]
pub struct Data {
    pub memory_idx: u32,
    pub init: Vec<u8>,
}

impl Data {
    /// Create a new data segment.
    pub fn new(memory_idx: u32, init: Vec<u8>) -> Self {
        Data { memory_idx, init }
    }

    /// Create an active data segment at offset 0.
    pub fn active(memory_idx: u32, init: Vec<u8>) -> Self {
        Data { memory_idx, init }
    }

    /// Create a passive data segment.
    pub fn passive(init: Vec<u8>) -> Self {
        Data { memory_idx: 0, init }
    }

    /// Encode to bytes.
    pub fn encode(&self, out: &mut Vec<u8>) {
        // Memory index
        encode_varuint32(self.memory_idx, out);
        
        // Offset expression (i32.const 0, end)
        out.push(0x41); // i32.const
        out.push(0x00); // 0
        out.push(0x0B); // end
        
        // Data bytes
        encode_varuint32(self.init.len() as u32, out);
        out.extend_from_slice(&self.init);
    }
}

/// Function body (local variables + code)
#[derive(Debug, Clone)]
pub struct FunctionBody {
    pub locals: Vec<(u32, ValType)>,
    pub code: Vec<u8>,
}

impl FunctionBody {
    /// Create a new function body.
    pub fn new(locals: Vec<(u32, ValType)>, code: Vec<u8>) -> Self {
        FunctionBody { locals, code }
    }

    /// Encode to bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        
        // Encode locals
        encode_varuint32(self.locals.len() as u32, &mut out);
        for (count, ty) in &self.locals {
            encode_varuint32(*count, &mut out);
            out.push(ty.to_byte());
        }
        
        // Encode code
        out.extend_from_slice(&self.code);
        
        out
    }

    /// Get the total local variable count.
    pub fn local_count(&self) -> u32 {
        self.locals.iter().map(|(c, _)| c).sum()
    }
}

/// WASM module builder for constructing complete modules
#[derive(Debug, Clone)]
pub struct WasmModuleBuilder {
    pub types: Vec<FunctionType>,
    pub imports: Vec<Import>,
    pub functions: Vec<u32>,
    pub tables: Vec<TableType>,
    pub memories: Vec<Limits>,
    pub globals: Vec<(GlobalType, Vec<u8>)>,
    pub exports: Vec<Export>,
    pub start: Option<u32>,
    pub elements: Vec<Element>,
    pub codes: Vec<FunctionBody>,
    pub datas: Vec<Data>,
}

impl WasmModuleBuilder {
    /// Create a new module builder.
    pub fn new() -> Self {
        WasmModuleBuilder {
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

    /// Add a function signature (returns function index).
    pub fn add_function(&mut self, type_idx: u32) -> u32 {
        let idx = self.functions.len() as u32;
        self.functions.push(type_idx);
        idx
    }

    /// Add an import.
    pub fn add_import(&mut self, module: &str, name: &str, desc: ImportDesc) {
        self.imports.push(Import::new(module, name, desc));
    }

    /// Add a table.
    pub fn add_table(&mut self, elem_type: ValType, limits: Limits) {
        self.tables.push(TableType::new(elem_type, limits));
    }

    /// Add memory.
    pub fn add_memory(&mut self, limits: Limits) {
        self.memories.push(limits);
    }

    /// Add a global.
    pub fn add_global(&mut self, val_type: ValType, mutable: bool, init_code: Vec<u8>) {
        self.globals.push((GlobalType::new(val_type, mutable), init_code));
    }

    /// Add an export.
    pub fn add_export(&mut self, name: &str, desc: ExportDesc) {
        self.exports.push(Export::new(name, desc));
    }

    /// Set the start function.
    pub fn set_start(&mut self, func_idx: u32) {
        self.start = Some(func_idx);
    }

    /// Add element segment.
    pub fn add_element(&mut self, table_idx: u32, init: Vec<u32>) {
        self.elements.push(Element::new(table_idx, init));
    }

    /// Add function body.
    pub fn add_code(&mut self, locals: Vec<(u32, ValType)>, code: Vec<u8>) {
        self.codes.push(FunctionBody::new(locals, code));
    }

    /// Add data segment.
    pub fn add_data(&mut self, memory_idx: u32, init: Vec<u8>) {
        self.datas.push(Data::new(memory_idx, init));
    }

    /// Encode the entire module to bytes.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        
        // Magic number
        out.extend_from_slice(b"\0asm");
        
        // Version
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]);
        
        // Encode sections (skip empty sections except custom)
        self.encode_section(SectionId::Type, &self.encode_types(), &mut out);
        self.encode_section(SectionId::Import, &self.encode_imports(), &mut out);
        self.encode_section(SectionId::Function, &self.encode_functions(), &mut out);
        self.encode_section(SectionId::Table, &self.encode_tables(), &mut out);
        self.encode_section(SectionId::Memory, &self.encode_memories(), &mut out);
        self.encode_section(SectionId::Global, &self.encode_globals(), &mut out);
        self.encode_section(SectionId::Export, &self.encode_exports(), &mut out);
        self.encode_section(SectionId::Start, &self.encode_start(), &mut out);
        self.encode_section(SectionId::Element, &self.encode_elements(), &mut out);
        self.encode_section(SectionId::Code, &self.encode_codes(), &mut out);
        self.encode_section(SectionId::Data, &self.encode_datas(), &mut out);
        
        out
    }

    fn encode_section(&self, id: SectionId, payload: &[u8], out: &mut Vec<u8>) {
        if !payload.is_empty() || id == SectionId::Custom {
            out.push(id.to_byte());
            encode_varuint32(payload.len() as u32, out);
            out.extend_from_slice(payload);
        }
    }

    fn encode_types(&self) -> Vec<u8> {
        if self.types.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        encode_varuint32(self.types.len() as u32, &mut out);
        for t in &self.types {
            t.encode(&mut out);
        }
        out
    }

    fn encode_imports(&self) -> Vec<u8> {
        if self.imports.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        encode_varuint32(self.imports.len() as u32, &mut out);
        for imp in &self.imports {
            imp.encode(&mut out);
        }
        out
    }

    fn encode_functions(&self) -> Vec<u8> {
        if self.functions.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        encode_varuint32(self.functions.len() as u32, &mut out);
        for &idx in &self.functions {
            encode_varuint32(idx, &mut out);
        }
        out
    }

    fn encode_tables(&self) -> Vec<u8> {
        if self.tables.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        encode_varuint32(self.tables.len() as u32, &mut out);
        for t in &self.tables {
            t.encode(&mut out);
        }
        out
    }

    fn encode_memories(&self) -> Vec<u8> {
        if self.memories.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        encode_varuint32(self.memories.len() as u32, &mut out);
        for limits in &self.memories {
            limits.encode(&mut out);
        }
        out
    }

    fn encode_globals(&self) -> Vec<u8> {
        if self.globals.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        encode_varuint32(self.globals.len() as u32, &mut out);
        for (gt, code) in &self.globals {
            gt.encode(&mut out);
            out.extend_from_slice(code);
            out.push(0x0B); // end
        }
        out
    }

    fn encode_exports(&self) -> Vec<u8> {
        if self.exports.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        encode_varuint32(self.exports.len() as u32, &mut out);
        for e in &self.exports {
            e.encode(&mut out);
        }
        out
    }

    fn encode_start(&self) -> Vec<u8> {
        match self.start {
            Some(idx) => {
                let mut out = Vec::new();
                encode_varuint32(idx, &mut out);
                out
            }
            None => Vec::new(),
        }
    }

    fn encode_elements(&self) -> Vec<u8> {
        if self.elements.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        encode_varuint32(self.elements.len() as u32, &mut out);
        for e in &self.elements {
            e.encode(&mut out);
        }
        out
    }

    fn encode_codes(&self) -> Vec<u8> {
        if self.codes.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        encode_varuint32(self.codes.len() as u32, &mut out);
        for c in &self.codes {
            let body = c.encode();
            encode_varuint32(body.len() as u32, &mut out);
            out.extend_from_slice(&body);
        }
        out
    }

    fn encode_datas(&self) -> Vec<u8> {
        if self.datas.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        encode_varuint32(self.datas.len() as u32, &mut out);
        for d in &self.datas {
            d.encode(&mut out);
        }
        out
    }

    /// Get the count of function types.
    pub fn type_count(&self) -> u32 {
        self.types.len() as u32
    }

    /// Get the count of imports.
    pub fn import_count(&self) -> u32 {
        self.imports.len() as u32
    }

    /// Get the count of defined functions (not imported).
    pub fn defined_function_count(&self) -> u32 {
        self.functions.len() as u32
    }

    /// Get the total function count (imports + defined).
    pub fn total_function_count(&self) -> u32 {
        self.import_count() + self.defined_function_count()
    }
}

impl Default for WasmModuleBuilder {
    fn default() -> Self {
        Self::new()
    }
}

// Helper function for encoding varuint32
fn encode_varuint32(mut val: u32, out: &mut Vec<u8>) {
    loop {
        let byte = (val & 0x7F) as u8;
        val >>= 7;
        if val != 0 {
            out.push(byte | 0x80);
        } else {
            out.push(byte);
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_function_type_encoding() {
        let ft = FunctionType::new(vec![ValType::I32, ValType::I32], vec![ValType::I64]);
        let mut bytes = Vec::new();
        ft.encode(&mut bytes);
        assert_eq!(bytes, vec![0x60, 0x02, 0x7F, 0x7F, 0x01, 0x7E]);
    }

    #[test]
    fn test_limits_encoding() {
        let limits = Limits::new(256);
        let mut bytes = Vec::new();
        limits.encode(&mut bytes);
        assert_eq!(bytes[0], 0x00);
        
        let limits_max = Limits::with_max(256, 512);
        let mut bytes = Vec::new();
        limits_max.encode(&mut bytes);
        assert_eq!(bytes[0], 0x01);
    }

    #[test]
    fn test_module_builder() {
        let mut builder = WasmModuleBuilder::new();
        
        // Add a simple function type
        let type_idx = builder.add_type(vec![ValType::I32], vec![ValType::I32]);
        assert_eq!(type_idx, 0);
        
        // Add a function
        let func_idx = builder.add_function(type_idx);
        assert_eq!(func_idx, 0);
        
        // Add export
        builder.add_export("add", ExportDesc::Function(func_idx));
        
        // Encode module
        let bytes = builder.encode();
        
        // Check magic and version
        assert_eq!(&bytes[0..4], b"\0asm");
        assert_eq!(&bytes[4..8], &[0x01, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn test_wasm_module_basic() {
        let mut builder = WasmModuleBuilder::new();
        
        // Type: () -> ()
        builder.add_type(vec![], vec![]);
        
        // Function body: just return
        builder.add_code(vec![], vec![0x0B]);
        
        let bytes = builder.encode();
        assert!(!bytes.is_empty());
        assert_eq!(&bytes[0..4], b"\0asm");
    }

    #[test]
    fn test_data_segment() {
        let data = Data::new(0, b"Hello, World!".to_vec());
        let mut bytes = Vec::new();
        data.encode(&mut bytes);
        assert!(!bytes.is_empty());
    }

    #[test]
    fn test_element_segment() {
        let elem = Element::new(0, vec![0, 1, 2]);
        let mut bytes = Vec::new();
        elem.encode(&mut bytes);
        assert!(!bytes.is_empty());
    }

    #[test]
    fn test_function_body() {
        let body = FunctionBody::new(
            vec![(1, ValType::I32), (2, ValType::F64)],
            vec![0x41, 0x00, 0x0B],
        );
        let bytes = body.encode();
        assert!(!bytes.is_empty());
    }
}
