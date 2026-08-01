// src/backend/wasm/instructions.rs
//! WebAssembly instruction encoding.
//!
//! Implements encoding for all WASM instruction types.

use super::sections::ValType;

/// WASM opcode definitions organized by category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasmInstruction {
    // ===== Control Instructions =====
    Unreachable,
    Nop,
    Block(BlockType),
    Loop(BlockType),
    If(BlockType),
    Else,
    End,
    Br(u32),
    BrIf(u32),
    BrTable(Vec<u32>, u32),
    Return,
    Call(u32),
    CallIndirect(u32, u32),

    // ===== Reference Instructions =====
    RefNull,
    RefIsNull,
    RefFunc(u32),

    // ===== Parametric Instructions =====
    Drop,
    Select,

    // ===== Variable Instructions =====
    LocalGet(u32),
    LocalSet(u32),
    LocalTee(u32),
    GlobalGet(u32),
    GlobalSet(u32),

    // ===== Table Instructions =====
    TableGet(u32),
    TableSet(u32),
    TableSize(u32),
    TableGrow(u32),
    TableFill(u32),

    // ===== Memory Instructions =====
    I32Load(MemArg),
    I64Load(MemArg),
    F32Load(MemArg),
    F64Load(MemArg),
    I32Load8S(MemArg),
    I32Load8U(MemArg),
    I32Load16S(MemArg),
    I32Load16U(MemArg),
    I64Load8S(MemArg),
    I64Load8U(MemArg),
    I64Load16S(MemArg),
    I64Load16U(MemArg),
    I64Load32S(MemArg),
    I64Load32U(MemArg),
    I32Store(MemArg),
    I64Store(MemArg),
    F32Store(MemArg),
    F64Store(MemArg),
    I32Store8(MemArg),
    I32Store16(MemArg),
    I64Store8(MemArg),
    I64Store16(MemArg),
    I64Store32(MemArg),
    MemorySize,
    MemoryGrow,

    // ===== i32 Instructions =====
    I32Const(i32),
    I32Add, I32Sub, I32Mul, I32DivS, I32DivU, I32RemS, I32RemU,
    I32And, I32Or, I32Xor, I32Shl, I32ShrS, I32ShrU, I32Rotl, I32Rotr,
    I32Clz, I32Ctz, I32Popcnt,
    I32Eqz, I32Eq, I32Ne, I32LtS, I32LtU, I32GtS, I32GtU, I32LeS, I32LeU, I32GeS, I32GeU,

    // ===== i64 Instructions =====
    I64Const(i64),
    I64Add, I64Sub, I64Mul, I64DivS, I64DivU, I64RemS, I64RemU,
    I64And, I64Or, I64Xor, I64Shl, I64ShrS, I64ShrU, I64Rotl, I64Rotr,
    I64Clz, I64Ctz, I64Popcnt,
    I64Eqz, I64Eq, I64Ne, I64LtS, I64LtU, I64GtS, I64GtU, I64LeS, I64LeU, I64GeS, I64GeU,

    // ===== f32 Instructions =====
    F32Const(f32),
    F32Add, F32Sub, F32Mul, F32Div, F32Sqrt,
    F32Min, F32Max, F32Ceil, F32Floor, F32Trunc, F32Nearest,
    F32Abs, F32Neg, F32Copysign,
    F32Eq, F32Ne, F32Lt, F32Gt, F32Le, F32Ge,

    // ===== f64 Instructions =====
    F64Const(f64),
    F64Add, F64Sub, F64Mul, F64Div, F64Sqrt,
    F64Min, F64Max, F64Ceil, F64Floor, F64Trunc, F64Nearest,
    F64Abs, F64Neg, F64Copysign,
    F64Eq, F64Ne, F64Lt, F64Gt, F64Le, F64Ge,

    // ===== Conversion Instructions =====
    I32WrapI64, I64ExtendI32S, I64ExtendI32U,
    I32TruncF32S, I32TruncF32U, I32TruncF64S, I32TruncF64U,
    I64TruncF32S, I64TruncF32U, I64TruncF64S, I64TruncF64U,
    F32DemoteF64, F64PromoteF32,
    F32ConvertI32S, F32ConvertI32U, F32ConvertI64S, F32ConvertI64U,
    F64ConvertI32S, F64ConvertI32U, F64ConvertI64S, F64ConvertI64U,
    I32ReinterpretF32, I64ReinterpretF64, F32ReinterpretI32, F64ReinterpretI64,

    // ===== SIMD Instructions =====
    V128Load(MemArg), V128Store(MemArg), V128Const(i128),
    V128Bitmask, V128AnyTrue, V128AllTrue, V128Not,
    V128And, V128Andnot, V128Or, V128Xor, V128Bitselect,
    I8X16Splat, I16X8Splat, I32X4Splat, I64X2Splat, F32X4Splat, F64X2Splat,
    I8X16ExtractLaneS(u8), I8X16ExtractLaneU(u8), I8X16ReplaceLane(u8),
    I16X8ExtractLaneS(u8), I16X8ExtractLaneU(u8), I16X8ReplaceLane(u8),
    I32X4ExtractLane(u8), I32X4ReplaceLane(u8),
    I64X2ExtractLane(u8), I64X2ReplaceLane(u8),
    F32X4ExtractLane(u8), F32X4ReplaceLane(u8),
    F64X2ExtractLane(u8), F64X2ReplaceLane(u8),
    I8X16Swizzle, I8X16Shuffle(Vec<u8>),
    I8X16Add, I8X16AddSaturateS, I8X16AddSaturateU, I8X16Sub, I8X16SubSaturateS, I8X16SubSaturateU, I8X16Mul,
    I8X16Eq, I8X16Ne, I8X16LtS, I8X16LtU, I8X16GtS, I8X16GtU, I8X16LeS, I8X16LeU, I8X16GeS, I8X16GeU,
    I16X8Add, I16X8AddSaturateS, I16X8AddSaturateU, I16X8Sub, I16X8SubSaturateS, I16X8SubSaturateU, I16X8Mul,
    I16X8Eq, I16X8Ne, I16X8LtS, I16X8LtU, I16X8GtS, I16X8GtU, I16X8LeS, I16X8LeU, I16X8GeS, I16X8GeU,
    I32X4Add, I32X4Sub, I32X4Mul,
    I32X4Eq, I32X4Ne, I32X4LtS, I32X4LtU, I32X4GtS, I32X4GtU, I32X4LeS, I32X4LeU, I32X4GeS, I32X4GeU,
    I64X2Add, I64X2Sub, I64X2Mul,
    I64X2Eq, I64X2Ne, I64X2LtS, I64X2GtS, I64X2LeS, I64X2GeS,
    F32X4Add, F32X4Sub, F32X4Mul, F32X4Div, F32X4Sqrt,
    F32X4Min, F32X4Max, F32X4Pmin, F32X4Pmax,
    F32X4Eq, F32X4Ne, F32X4Lt, F32X4Gt, F32X4Le, F32X4Ge,
    F64X2Add, F64X2Sub, F64X2Mul, F64X2Div, F64X2Sqrt,
    F64X2Min, F64X2Max, F64X2Pmin, F64X2Pmax,
    F64X2Eq, F64X2Ne, F64X2Lt, F64X2Gt, F64X2Le, F64X2Ge,
    I8X16Abs, I8X16Neg, I16X8Abs, I16X8Neg, I32X4Abs, I32X4Neg, I64X2Abs, I64X2Neg,
    F32X4Abs, F32X4Neg, F64X2Abs, F64X2Neg,
    I8X16Shl, I8X16ShrS, I8X16ShrU, I16X8Shl, I16X8ShrS, I16X8ShrU,
    I32X4Shl, I32X4ShrS, I32X4ShrU, I64X2Shl, I64X2ShrS, I64X2ShrU,
    I8X16Rotl, I8X16Rotr, I16X8Rotl, I16X8Rotr, I32X4Rotl, I32X4Rotr, I64X2Rotl, I64X2Rotr,
    I8X16Popcnt, I16X8Popcnt,
    I8X16AllTrue, I16X8AllTrue, I32X4AllTrue, I64X2AllTrue,
    I8X16Bitmask, I16X8Bitmask, I32X4Bitmask,
    I8X16NarrowI16X8S, I8X16NarrowI16X8U, I16X8NarrowI32X4S, I16X8NarrowI32X4U,
    I16X8ExtendLowI8X16S, I16X8ExtendHighI8X16S, I16X8ExtendLowI8X16U, I16X8ExtendHighI8X16U,
    I32X4ExtendLowI16X8S, I32X4ExtendHighI16X8S, I32X4ExtendLowI16X8U, I32X4ExtendHighI16X8U,
    I64X2ExtendLowI32X4S, I64X2ExtendHighI32X4S, I64X2ExtendLowI32X4U, I64X2ExtendHighI32X4U,
    I16X8Q15MulRSatS,
    I16X8ExtmulLowI8X16S, I16X8ExtmulHighI8X16S, I16X8ExtmulLowI8X16U, I16X8ExtmulHighI8X16U,
    I32X4ExtmulLowI16X8S, I32X4ExtmulHighI16X8S, I32X4ExtmulLowI16X8U, I32X4ExtmulHighI16X8U,
    I64X2ExtmulLowI32X4S, I64X2ExtmulHighI32X4S, I64X2ExtmulLowI32X4U, I64X2ExtmulHighI32X4U,
}

/// Block type for block/loop/if instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockType {
    Empty,
    Single(ValType),
    TypeIndex(u32),
}

impl BlockType {
    pub fn to_i32(&self) -> i32 {
        match self {
            BlockType::Empty => -0x40,
            BlockType::Single(ValType::I32) => 0x7F,
            BlockType::Single(ValType::I64) => 0x7E,
            BlockType::Single(ValType::F32) => 0x7D,
            BlockType::Single(ValType::F64) => 0x7C,
            BlockType::Single(ValType::Void) => -0x40,
            BlockType::TypeIndex(idx) => *idx as i32,
        }
    }
}

/// Memory argument for load/store instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MemArg {
    pub align: u32,
    pub offset: u32,
}

impl MemArg {
    pub fn new(offset: u32, align: u32) -> Self {
        MemArg { align, offset }
    }
    pub fn zero() -> Self {
        Self::default()
    }
}

/// Instruction encoder that converts WASM instructions to bytes.
pub struct InstructionEncoder;

impl InstructionEncoder {
    /// Encode a single instruction to bytes.
    pub fn encode(inst: &WasmInstruction) -> Vec<u8> {
        let mut bytes = Vec::new();
        Self::encode_into(inst, &mut bytes);
        bytes
    }

    /// Encode instruction into existing buffer.
    pub fn encode_into(inst: &WasmInstruction, out: &mut Vec<u8>) {
        match inst {
            // Control
            WasmInstruction::Unreachable => out.push(0x00),
            WasmInstruction::Nop => out.push(0x01),
            WasmInstruction::Block(bt) => { out.push(0x02); Self::encode_blocktype(bt, out); }
            WasmInstruction::Loop(bt) => { out.push(0x03); Self::encode_blocktype(bt, out); }
            WasmInstruction::If(bt) => { out.push(0x04); Self::encode_blocktype(bt, out); }
            WasmInstruction::Else => out.push(0x05),
            WasmInstruction::End => out.push(0x0B),
            WasmInstruction::Br(idx) => { out.push(0x0C); Self::encode_varuint32(*idx, out); }
            WasmInstruction::BrIf(idx) => { out.push(0x0D); Self::encode_varuint32(*idx, out); }
            WasmInstruction::BrTable(targets, default) => {
                out.push(0x0E);
                Self::encode_varuint32(targets.len() as u32, out);
                for t in targets { Self::encode_varuint32(*t, out); }
                Self::encode_varuint32(*default, out);
            }
            WasmInstruction::Return => out.push(0x0F),
            WasmInstruction::Call(idx) => { out.push(0x10); Self::encode_varuint32(*idx, out); }
            WasmInstruction::CallIndirect(type_idx, table_idx) => {
                out.push(0x11);
                Self::encode_varuint32(*type_idx, out);
                Self::encode_varuint32(*table_idx, out);
            }

            // Reference
            WasmInstruction::RefNull => out.push(0xD0),
            WasmInstruction::RefIsNull => out.push(0xD1),
            WasmInstruction::RefFunc(idx) => { out.push(0xD2); Self::encode_varuint32(*idx, out); }

            // Parametric
            WasmInstruction::Drop => out.push(0x1A),
            WasmInstruction::Select => out.push(0x1B),

            // Variable
            WasmInstruction::LocalGet(idx) => { out.push(0x20); Self::encode_varuint32(*idx, out); }
            WasmInstruction::LocalSet(idx) => { out.push(0x21); Self::encode_varuint32(*idx, out); }
            WasmInstruction::LocalTee(idx) => { out.push(0x22); Self::encode_varuint32(*idx, out); }
            WasmInstruction::GlobalGet(idx) => { out.push(0x23); Self::encode_varuint32(*idx, out); }
            WasmInstruction::GlobalSet(idx) => { out.push(0x24); Self::encode_varuint32(*idx, out); }

            // Table
            WasmInstruction::TableGet(idx) => { out.push(0x25); Self::encode_varuint32(*idx, out); }
            WasmInstruction::TableSet(idx) => { out.push(0x26); Self::encode_varuint32(*idx, out); }
            WasmInstruction::TableSize(idx) => { out.extend_from_slice(&[0xFC, 0x10]); Self::encode_varuint32(*idx, out); }
            WasmInstruction::TableGrow(idx) => { out.extend_from_slice(&[0xFC, 0x11]); Self::encode_varuint32(*idx, out); }
            WasmInstruction::TableFill(idx) => { out.extend_from_slice(&[0xFC, 0x13]); Self::encode_varuint32(*idx, out); }

            // Memory
            WasmInstruction::I32Load(memarg) => { out.push(0x28); Self::encode_memarg(memarg, out); }
            WasmInstruction::I64Load(memarg) => { out.push(0x29); Self::encode_memarg(memarg, out); }
            WasmInstruction::F32Load(memarg) => { out.push(0x2A); Self::encode_memarg(memarg, out); }
            WasmInstruction::F64Load(memarg) => { out.push(0x2B); Self::encode_memarg(memarg, out); }
            WasmInstruction::I32Load8S(memarg) => { out.push(0x2C); Self::encode_memarg(memarg, out); }
            WasmInstruction::I32Load8U(memarg) => { out.push(0x2D); Self::encode_memarg(memarg, out); }
            WasmInstruction::I32Load16S(memarg) => { out.push(0x2E); Self::encode_memarg(memarg, out); }
            WasmInstruction::I32Load16U(memarg) => { out.push(0x2F); Self::encode_memarg(memarg, out); }
            WasmInstruction::I64Load8S(memarg) => { out.push(0x30); Self::encode_memarg(memarg, out); }
            WasmInstruction::I64Load8U(memarg) => { out.push(0x31); Self::encode_memarg(memarg, out); }
            WasmInstruction::I64Load16S(memarg) => { out.push(0x32); Self::encode_memarg(memarg, out); }
            WasmInstruction::I64Load16U(memarg) => { out.push(0x33); Self::encode_memarg(memarg, out); }
            WasmInstruction::I64Load32S(memarg) => { out.push(0x34); Self::encode_memarg(memarg, out); }
            WasmInstruction::I64Load32U(memarg) => { out.push(0x35); Self::encode_memarg(memarg, out); }
            WasmInstruction::I32Store(memarg) => { out.push(0x36); Self::encode_memarg(memarg, out); }
            WasmInstruction::I64Store(memarg) => { out.push(0x37); Self::encode_memarg(memarg, out); }
            WasmInstruction::F32Store(memarg) => { out.push(0x38); Self::encode_memarg(memarg, out); }
            WasmInstruction::F64Store(memarg) => { out.push(0x39); Self::encode_memarg(memarg, out); }
            WasmInstruction::I32Store8(memarg) => { out.push(0x3A); Self::encode_memarg(memarg, out); }
            WasmInstruction::I32Store16(memarg) => { out.push(0x3B); Self::encode_memarg(memarg, out); }
            WasmInstruction::I64Store8(memarg) => { out.push(0x3C); Self::encode_memarg(memarg, out); }
            WasmInstruction::I64Store16(memarg) => { out.push(0x3D); Self::encode_memarg(memarg, out); }
            WasmInstruction::I64Store32(memarg) => { out.push(0x3E); Self::encode_memarg(memarg, out); }
            WasmInstruction::MemorySize => out.extend_from_slice(&[0x3F, 0x00]),
            WasmInstruction::MemoryGrow => out.extend_from_slice(&[0x40, 0x00]),

            // i32
            WasmInstruction::I32Const(val) => { out.push(0x41); Self::encode_varint32(*val, out); }
            WasmInstruction::I32Add => out.push(0x6A),
            WasmInstruction::I32Sub => out.push(0x6B),
            WasmInstruction::I32Mul => out.push(0x6C),
            WasmInstruction::I32DivS => out.push(0x6D),
            WasmInstruction::I32DivU => out.push(0x6E),
            WasmInstruction::I32RemS => out.push(0x6F),
            WasmInstruction::I32RemU => out.push(0x70),
            WasmInstruction::I32And => out.push(0x71),
            WasmInstruction::I32Or => out.push(0x72),
            WasmInstruction::I32Xor => out.push(0x73),
            WasmInstruction::I32Shl => out.push(0x74),
            WasmInstruction::I32ShrS => out.push(0x75),
            WasmInstruction::I32ShrU => out.push(0x76),
            WasmInstruction::I32Rotl => out.push(0x77),
            WasmInstruction::I32Rotr => out.push(0x78),
            WasmInstruction::I32Clz => out.push(0x67),
            WasmInstruction::I32Ctz => out.push(0x68),
            WasmInstruction::I32Popcnt => out.push(0x69),
            WasmInstruction::I32Eqz => out.push(0x45),
            WasmInstruction::I32Eq => out.push(0x46),
            WasmInstruction::I32Ne => out.push(0x47),
            WasmInstruction::I32LtS => out.push(0x48),
            WasmInstruction::I32LtU => out.push(0x49),
            WasmInstruction::I32GtS => out.push(0x4A),
            WasmInstruction::I32GtU => out.push(0x4B),
            WasmInstruction::I32LeS => out.push(0x4C),
            WasmInstruction::I32LeU => out.push(0x4D),
            WasmInstruction::I32GeS => out.push(0x4E),
            WasmInstruction::I32GeU => out.push(0x4F),

            // i64
            WasmInstruction::I64Const(val) => { out.push(0x42); Self::encode_varint64(*val, out); }
            WasmInstruction::I64Add => out.push(0x7C),
            WasmInstruction::I64Sub => out.push(0x7D),
            WasmInstruction::I64Mul => out.push(0x7E),
            WasmInstruction::I64DivS => out.push(0x7F),
            WasmInstruction::I64DivU => out.push(0x80),
            WasmInstruction::I64RemS => out.push(0x81),
            WasmInstruction::I64RemU => out.push(0x82),
            WasmInstruction::I64And => out.push(0x83),
            WasmInstruction::I64Or => out.push(0x84),
            WasmInstruction::I64Xor => out.push(0x85),
            WasmInstruction::I64Shl => out.push(0x86),
            WasmInstruction::I64ShrS => out.push(0x87),
            WasmInstruction::I64ShrU => out.push(0x88),
            WasmInstruction::I64Rotl => out.push(0x89),
            WasmInstruction::I64Rotr => out.push(0x8A),
            WasmInstruction::I64Clz => out.push(0x91),
            WasmInstruction::I64Ctz => out.push(0x92),
            WasmInstruction::I64Popcnt => out.push(0x93),
            WasmInstruction::I64Eqz => out.push(0x50),
            WasmInstruction::I64Eq => out.push(0x51),
            WasmInstruction::I64Ne => out.push(0x52),
            WasmInstruction::I64LtS => out.push(0x53),
            WasmInstruction::I64LtU => out.push(0x54),
            WasmInstruction::I64GtS => out.push(0x55),
            WasmInstruction::I64GtU => out.push(0x56),
            WasmInstruction::I64LeS => out.push(0x57),
            WasmInstruction::I64LeU => out.push(0x58),
            WasmInstruction::I64GeS => out.push(0x59),
            WasmInstruction::I64GeU => out.push(0x5A),

            // f32
            WasmInstruction::F32Const(val) => { out.push(0x43); out.extend_from_slice(&val.to_le_bytes()); }
            WasmInstruction::F32Add => out.push(0x92),
            WasmInstruction::F32Sub => out.push(0x93),
            WasmInstruction::F32Mul => out.push(0x94),
            WasmInstruction::F32Div => out.push(0x95),
            WasmInstruction::F32Sqrt => out.push(0x91),
            WasmInstruction::F32Min => out.push(0x96),
            WasmInstruction::F32Max => out.push(0x97),
            WasmInstruction::F32Ceil => out.push(0x8F),
            WasmInstruction::F32Floor => out.push(0x8B),
            WasmInstruction::F32Trunc => out.push(0x8D),
            WasmInstruction::F32Nearest => out.push(0x8C),
            WasmInstruction::F32Abs => out.push(0x8E),
            WasmInstruction::F32Neg => out.push(0x90),
            WasmInstruction::F32Copysign => out.push(0x98),
            WasmInstruction::F32Eq => out.push(0x5B),
            WasmInstruction::F32Ne => out.push(0x5C),
            WasmInstruction::F32Lt => out.push(0x5D),
            WasmInstruction::F32Gt => out.push(0x5E),
            WasmInstruction::F32Le => out.push(0x5F),
            WasmInstruction::F32Ge => out.push(0x60),

            // f64
            WasmInstruction::F64Const(val) => { out.push(0x44); out.extend_from_slice(&val.to_le_bytes()); }
            WasmInstruction::F64Add => out.push(0xA0),
            WasmInstruction::F64Sub => out.push(0xA1),
            WasmInstruction::F64Mul => out.push(0xA2),
            WasmInstruction::F64Div => out.push(0xA3),
            WasmInstruction::F64Sqrt => out.push(0x9F),
            WasmInstruction::F64Min => out.push(0xA4),
            WasmInstruction::F64Max => out.push(0xA5),
            WasmInstruction::F64Ceil => out.push(0x9B),
            WasmInstruction::F64Floor => out.push(0x99),
            WasmInstruction::F64Trunc => out.push(0x9A),
            WasmInstruction::F64Nearest => out.push(0x9C),
            WasmInstruction::F64Abs => out.push(0x9D),
            WasmInstruction::F64Neg => out.push(0x9E),
            WasmInstruction::F64Copysign => out.push(0xA6),
            WasmInstruction::F64Eq => out.push(0x61),
            WasmInstruction::F64Ne => out.push(0x62),
            WasmInstruction::F64Lt => out.push(0x63),
            WasmInstruction::F64Gt => out.push(0x64),
            WasmInstruction::F64Le => out.push(0x65),
            WasmInstruction::F64Ge => out.push(0x66),

            // Conversion
            WasmInstruction::I32WrapI64 => out.push(0xA7),
            WasmInstruction::I64ExtendI32S => out.push(0xAC),
            WasmInstruction::I64ExtendI32U => out.push(0xAD),
            WasmInstruction::I32TruncF32S => out.push(0xA8),
            WasmInstruction::I32TruncF32U => out.push(0xA9),
            WasmInstruction::I32TruncF64S => out.push(0xAA),
            WasmInstruction::I32TruncF64U => out.push(0xAB),
            WasmInstruction::I64TruncF32S => out.push(0xAE),
            WasmInstruction::I64TruncF32U => out.push(0xAF),
            WasmInstruction::I64TruncF64S => out.push(0xB0),
            WasmInstruction::I64TruncF64U => out.push(0xB1),
            WasmInstruction::F32DemoteF64 => out.push(0xB6),
            WasmInstruction::F64PromoteF32 => out.push(0xBB),
            WasmInstruction::F32ConvertI32S => out.push(0xB2),
            WasmInstruction::F32ConvertI32U => out.push(0xB3),
            WasmInstruction::F32ConvertI64S => out.push(0xB4),
            WasmInstruction::F32ConvertI64U => out.push(0xB5),
            WasmInstruction::F64ConvertI32S => out.push(0xB7),
            WasmInstruction::F64ConvertI32U => out.push(0xB8),
            WasmInstruction::F64ConvertI64S => out.push(0xB9),
            WasmInstruction::F64ConvertI64U => out.push(0xBA),
            WasmInstruction::I32ReinterpretF32 => out.push(0xBC),
            WasmInstruction::I64ReinterpretF64 => out.push(0xBD),
            WasmInstruction::F32ReinterpretI32 => out.push(0xBE),
            WasmInstruction::F64ReinterpretI64 => out.push(0xBF),

            // SIMD - using placeholder encoding
            WasmInstruction::V128Load(memarg) => { out.extend_from_slice(&[0xFD, 0x00]); Self::encode_memarg(memarg, out); }
            WasmInstruction::V128Store(memarg) => { out.extend_from_slice(&[0xFD, 0x01]); Self::encode_memarg(memarg, out); }
            WasmInstruction::V128Const(val) => { out.extend_from_slice(&[0xFD, 0x02]); out.extend_from_slice(&val.to_le_bytes()); }
            WasmInstruction::V128Bitmask => out.extend_from_slice(&[0xFD, 0x43]),
            WasmInstruction::V128AnyTrue => out.extend_from_slice(&[0xFD, 0x48]),
            WasmInstruction::V128AllTrue => out.extend_from_slice(&[0xFD, 0x47]),
            WasmInstruction::V128Not => out.extend_from_slice(&[0xFD, 0x51]),
            WasmInstruction::V128And => out.extend_from_slice(&[0xFD, 0x52]),
            WasmInstruction::V128Andnot => out.extend_from_slice(&[0xFD, 0x53]),
            WasmInstruction::V128Or => out.extend_from_slice(&[0xFD, 0x50]),
            WasmInstruction::V128Xor => out.extend_from_slice(&[0xFD, 0x4F]),
            WasmInstruction::V128Bitselect => out.extend_from_slice(&[0xFD, 0x5E]),
            WasmInstruction::I8X16Splat => out.extend_from_slice(&[0xFD, 0x0D]),
            WasmInstruction::I16X8Splat => out.extend_from_slice(&[0xFD, 0x0E]),
            WasmInstruction::I32X4Splat => out.extend_from_slice(&[0xFD, 0x0F]),
            WasmInstruction::I64X2Splat => out.extend_from_slice(&[0xFD, 0x10]),
            WasmInstruction::F32X4Splat => out.extend_from_slice(&[0xFD, 0x11]),
            WasmInstruction::F64X2Splat => out.extend_from_slice(&[0xFD, 0x12]),
            
            // SIMD extract/replace lanes
            WasmInstruction::I8X16ExtractLaneS(idx) => { out.extend_from_slice(&[0xFD, 0x15]); out.push(*idx); }
            WasmInstruction::I8X16ExtractLaneU(idx) => { out.extend_from_slice(&[0xFD, 0x16]); out.push(*idx); }
            WasmInstruction::I8X16ReplaceLane(idx) => { out.extend_from_slice(&[0xFD, 0x17]); out.push(*idx); }
            WasmInstruction::I16X8ExtractLaneS(idx) => { out.extend_from_slice(&[0xFD, 0x18]); out.push(*idx); }
            WasmInstruction::I16X8ExtractLaneU(idx) => { out.extend_from_slice(&[0xFD, 0x19]); out.push(*idx); }
            WasmInstruction::I16X8ReplaceLane(idx) => { out.extend_from_slice(&[0xFD, 0x1A]); out.push(*idx); }
            WasmInstruction::I32X4ExtractLane(idx) => { out.extend_from_slice(&[0xFD, 0x1B]); out.push(*idx); }
            WasmInstruction::I32X4ReplaceLane(idx) => { out.extend_from_slice(&[0xFD, 0x1C]); out.push(*idx); }
            WasmInstruction::I64X2ExtractLane(idx) => { out.extend_from_slice(&[0xFD, 0x1D]); out.push(*idx); }
            WasmInstruction::I64X2ReplaceLane(idx) => { out.extend_from_slice(&[0xFD, 0x1E]); out.push(*idx); }
            WasmInstruction::F32X4ExtractLane(idx) => { out.extend_from_slice(&[0xFD, 0x1F]); out.push(*idx); }
            WasmInstruction::F32X4ReplaceLane(idx) => { out.extend_from_slice(&[0xFD, 0x20]); out.push(*idx); }
            WasmInstruction::F64X2ExtractLane(idx) => { out.extend_from_slice(&[0xFD, 0x21]); out.push(*idx); }
            WasmInstruction::F64X2ReplaceLane(idx) => { out.extend_from_slice(&[0xFD, 0x22]); out.push(*idx); },
            
            // SIMD shuffle
            WasmInstruction::I8X16Swizzle => out.extend_from_slice(&[0xFD, 0x0A]),
            WasmInstruction::I8X16Shuffle(lanes) => { out.extend_from_slice(&[0xFD, 0x0B]); out.extend_from_slice(lanes); }
            
            // SIMD binary ops
            WasmInstruction::I8X16Add => out.extend_from_slice(&[0xFD, 0x6E]),
            WasmInstruction::I8X16AddSaturateS => out.extend_from_slice(&[0xFD, 0x6F]),
            WasmInstruction::I8X16AddSaturateU => out.extend_from_slice(&[0xFD, 0x70]),
            WasmInstruction::I8X16Sub => out.extend_from_slice(&[0xFD, 0x71]),
            WasmInstruction::I8X16SubSaturateS => out.extend_from_slice(&[0xFD, 0x72]),
            WasmInstruction::I8X16SubSaturateU => out.extend_from_slice(&[0xFD, 0x73]),
            WasmInstruction::I8X16Mul => out.extend_from_slice(&[0xFD, 0x75]),
            WasmInstruction::I8X16Eq => out.extend_from_slice(&[0xFD, 0x23]),
            WasmInstruction::I8X16Ne => out.extend_from_slice(&[0xFD, 0x24]),
            WasmInstruction::I8X16LtS => out.extend_from_slice(&[0xFD, 0x25]),
            WasmInstruction::I8X16LtU => out.extend_from_slice(&[0xFD, 0x26]),
            WasmInstruction::I8X16GtS => out.extend_from_slice(&[0xFD, 0x27]),
            WasmInstruction::I8X16GtU => out.extend_from_slice(&[0xFD, 0x28]),
            WasmInstruction::I8X16LeS => out.extend_from_slice(&[0xFD, 0x29]),
            WasmInstruction::I8X16LeU => out.extend_from_slice(&[0xFD, 0x2A]),
            WasmInstruction::I8X16GeS => out.extend_from_slice(&[0xFD, 0x2B]),
            WasmInstruction::I8X16GeU => out.extend_from_slice(&[0xFD, 0x2C]),
            WasmInstruction::I16X8Add => out.extend_from_slice(&[0xFD, 0x8C]),
            WasmInstruction::I16X8AddSaturateS => out.extend_from_slice(&[0xFD, 0x8D]),
            WasmInstruction::I16X8AddSaturateU => out.extend_from_slice(&[0xFD, 0x8E]),
            WasmInstruction::I16X8Sub => out.extend_from_slice(&[0xFD, 0x8F]),
            WasmInstruction::I16X8SubSaturateS => out.extend_from_slice(&[0xFD, 0x90]),
            WasmInstruction::I16X8SubSaturateU => out.extend_from_slice(&[0xFD, 0x91]),
            WasmInstruction::I16X8Mul => out.extend_from_slice(&[0xFD, 0x93]),
            WasmInstruction::I16X8Eq => out.extend_from_slice(&[0xFD, 0x2D]),
            WasmInstruction::I16X8Ne => out.extend_from_slice(&[0xFD, 0x2E]),
            WasmInstruction::I16X8LtS => out.extend_from_slice(&[0xFD, 0x2F]),
            WasmInstruction::I16X8LtU => out.extend_from_slice(&[0xFD, 0x30]),
            WasmInstruction::I16X8GtS => out.extend_from_slice(&[0xFD, 0x31]),
            WasmInstruction::I16X8GtU => out.extend_from_slice(&[0xFD, 0x32]),
            WasmInstruction::I16X8LeS => out.extend_from_slice(&[0xFD, 0x33]),
            WasmInstruction::I16X8LeU => out.extend_from_slice(&[0xFD, 0x34]),
            WasmInstruction::I16X8GeS => out.extend_from_slice(&[0xFD, 0x35]),
            WasmInstruction::I16X8GeU => out.extend_from_slice(&[0xFD, 0x36]),
            WasmInstruction::I32X4Add => out.extend_from_slice(&[0xFD, 0xAE]),
            WasmInstruction::I32X4Sub => out.extend_from_slice(&[0xFD, 0xAF]),
            WasmInstruction::I32X4Mul => out.extend_from_slice(&[0xFD, 0xB3]),
            WasmInstruction::I32X4Eq => out.extend_from_slice(&[0xFD, 0x37]),
            WasmInstruction::I32X4Ne => out.extend_from_slice(&[0xFD, 0x38]),
            WasmInstruction::I32X4LtS => out.extend_from_slice(&[0xFD, 0x39]),
            WasmInstruction::I32X4LtU => out.extend_from_slice(&[0xFD, 0x3A]),
            WasmInstruction::I32X4GtS => out.extend_from_slice(&[0xFD, 0x3B]),
            WasmInstruction::I32X4GtU => out.extend_from_slice(&[0xFD, 0x3C]),
            WasmInstruction::I32X4LeS => out.extend_from_slice(&[0xFD, 0x3D]),
            WasmInstruction::I32X4LeU => out.extend_from_slice(&[0xFD, 0x3E]),
            WasmInstruction::I32X4GeS => out.extend_from_slice(&[0xFD, 0x3F]),
            WasmInstruction::I32X4GeU => out.extend_from_slice(&[0xFD, 0x40]),
            WasmInstruction::I64X2Add => out.extend_from_slice(&[0xFD, 0xCE]),
            WasmInstruction::I64X2Sub => out.extend_from_slice(&[0xFD, 0xCF]),
            WasmInstruction::I64X2Mul => out.extend_from_slice(&[0xFD, 0xD3]),
            WasmInstruction::I64X2Eq => out.extend_from_slice(&[0xFD, 0xD4]),
            WasmInstruction::I64X2Ne => out.extend_from_slice(&[0xFD, 0xD5]),
            WasmInstruction::I64X2LtS => out.extend_from_slice(&[0xFD, 0xD6]),
            WasmInstruction::I64X2GtS => out.extend_from_slice(&[0xFD, 0xD7]),
            WasmInstruction::I64X2LeS => out.extend_from_slice(&[0xFD, 0xD8]),
            WasmInstruction::I64X2GeS => out.extend_from_slice(&[0xFD, 0xD9]),
            WasmInstruction::F32X4Add => out.extend_from_slice(&[0xFD, 0xE0]),
            WasmInstruction::F32X4Sub => out.extend_from_slice(&[0xFD, 0xE1]),
            WasmInstruction::F32X4Mul => out.extend_from_slice(&[0xFD, 0xE2]),
            WasmInstruction::F32X4Div => out.extend_from_slice(&[0xFD, 0xE3]),
            WasmInstruction::F32X4Sqrt => out.extend_from_slice(&[0xFD, 0xE4]),
            WasmInstruction::F32X4Min => out.extend_from_slice(&[0xFD, 0xE5]),
            WasmInstruction::F32X4Max => out.extend_from_slice(&[0xFD, 0xE6]),
            WasmInstruction::F32X4Pmin => out.extend_from_slice(&[0xFD, 0xE9]),
            WasmInstruction::F32X4Pmax => out.extend_from_slice(&[0xFD, 0xEA]),
            WasmInstruction::F32X4Eq => out.extend_from_slice(&[0xFD, 0x43]),
            WasmInstruction::F32X4Ne => out.extend_from_slice(&[0xFD, 0x44]),
            WasmInstruction::F32X4Lt => out.extend_from_slice(&[0xFD, 0x45]),
            WasmInstruction::F32X4Gt => out.extend_from_slice(&[0xFD, 0x46]),
            WasmInstruction::F32X4Le => out.extend_from_slice(&[0xFD, 0x47]),
            WasmInstruction::F32X4Ge => out.extend_from_slice(&[0xFD, 0x48]),
            WasmInstruction::F64X2Add => out.extend_from_slice(&[0xFD, 0xEC]),
            WasmInstruction::F64X2Sub => out.extend_from_slice(&[0xFD, 0xED]),
            WasmInstruction::F64X2Mul => out.extend_from_slice(&[0xFD, 0xEE]),
            WasmInstruction::F64X2Div => out.extend_from_slice(&[0xFD, 0xEF]),
            WasmInstruction::F64X2Sqrt => out.extend_from_slice(&[0xFD, 0xF0]),
            WasmInstruction::F64X2Min => out.extend_from_slice(&[0xFD, 0xF1]),
            WasmInstruction::F64X2Max => out.extend_from_slice(&[0xFD, 0xF2]),
            WasmInstruction::F64X2Pmin => out.extend_from_slice(&[0xFD, 0xF3]),
            WasmInstruction::F64X2Pmax => out.extend_from_slice(&[0xFD, 0xF4]),
            WasmInstruction::F64X2Eq => out.extend_from_slice(&[0xFD, 0x49]),
            WasmInstruction::F64X2Ne => out.extend_from_slice(&[0xFD, 0x4A]),
            WasmInstruction::F64X2Lt => out.extend_from_slice(&[0xFD, 0x4B]),
            WasmInstruction::F64X2Gt => out.extend_from_slice(&[0xFD, 0x4C]),
            WasmInstruction::F64X2Le => out.extend_from_slice(&[0xFD, 0x4D]),
            WasmInstruction::F64X2Ge => out.extend_from_slice(&[0xFD, 0x4E]),
            WasmInstruction::I8X16Abs => out.extend_from_slice(&[0xFD, 0x60]),
            WasmInstruction::I8X16Neg => out.extend_from_slice(&[0xFD, 0x61]),
            WasmInstruction::I16X8Abs => out.extend_from_slice(&[0xFD, 0x80]),
            WasmInstruction::I16X8Neg => out.extend_from_slice(&[0xFD, 0x81]),
            WasmInstruction::I32X4Abs => out.extend_from_slice(&[0xFD, 0xA0]),
            WasmInstruction::I32X4Neg => out.extend_from_slice(&[0xFD, 0xA1]),
            WasmInstruction::I64X2Abs => out.extend_from_slice(&[0xFD, 0xC0]),
            WasmInstruction::I64X2Neg => out.extend_from_slice(&[0xFD, 0xC1]),
            WasmInstruction::F32X4Abs => out.extend_from_slice(&[0xFD, 0x9C]),
            WasmInstruction::F32X4Neg => out.extend_from_slice(&[0xFD, 0x9D]),
            WasmInstruction::F64X2Abs => out.extend_from_slice(&[0xFD, 0xCC]),
            WasmInstruction::F64X2Neg => out.extend_from_slice(&[0xFD, 0xCD]),
            WasmInstruction::I8X16Shl => out.extend_from_slice(&[0xFD, 0x7C]),
            WasmInstruction::I8X16ShrS => out.extend_from_slice(&[0xFD, 0x7D]),
            WasmInstruction::I8X16ShrU => out.extend_from_slice(&[0xFD, 0x7E]),
            WasmInstruction::I16X8Shl => out.extend_from_slice(&[0xFD, 0x9C]),
            WasmInstruction::I16X8ShrS => out.extend_from_slice(&[0xFD, 0x9D]),
            WasmInstruction::I16X8ShrU => out.extend_from_slice(&[0xFD, 0x9E]),
            WasmInstruction::I32X4Shl => out.extend_from_slice(&[0xFD, 0xBC]),
            WasmInstruction::I32X4ShrS => out.extend_from_slice(&[0xFD, 0xBD]),
            WasmInstruction::I32X4ShrU => out.extend_from_slice(&[0xFD, 0xBE]),
            WasmInstruction::I64X2Shl => out.extend_from_slice(&[0xFD, 0xDC]),
            WasmInstruction::I64X2ShrS => out.extend_from_slice(&[0xFD, 0xDD]),
            WasmInstruction::I64X2ShrU => out.extend_from_slice(&[0xFD, 0xDE]),
            WasmInstruction::I8X16Rotl => out.extend_from_slice(&[0xFD, 0x6B]),
            WasmInstruction::I8X16Rotr => out.extend_from_slice(&[0xFD, 0x6C]),
            WasmInstruction::I16X8Rotl => out.extend_from_slice(&[0xFD, 0x8B]),
            WasmInstruction::I16X8Rotr => out.extend_from_slice(&[0xFD, 0x8C]),
            WasmInstruction::I32X4Rotl => out.extend_from_slice(&[0xFD, 0xAB]),
            WasmInstruction::I32X4Rotr => out.extend_from_slice(&[0xFD, 0xAC]),
            WasmInstruction::I64X2Rotl => out.extend_from_slice(&[0xFD, 0xCB]),
            WasmInstruction::I64X2Rotr => out.extend_from_slice(&[0xFD, 0xCC]),
            WasmInstruction::I8X16Popcnt => out.extend_from_slice(&[0xFD, 0x60]),
            WasmInstruction::I16X8Popcnt => out.extend_from_slice(&[0xFD, 0x80]),
            WasmInstruction::I8X16AllTrue => out.extend_from_slice(&[0xFD, 0x7B]),
            WasmInstruction::I16X8AllTrue => out.extend_from_slice(&[0xFD, 0x9B]),
            WasmInstruction::I32X4AllTrue => out.extend_from_slice(&[0xFD, 0xBF]),
            WasmInstruction::I64X2AllTrue => out.extend_from_slice(&[0xFD, 0xDF]),
            WasmInstruction::I8X16Bitmask => out.extend_from_slice(&[0xFD, 0x7A]),
            WasmInstruction::I16X8Bitmask => out.extend_from_slice(&[0xFD, 0x9A]),
            WasmInstruction::I32X4Bitmask => out.extend_from_slice(&[0xFD, 0xBA]),
            WasmInstruction::I8X16NarrowI16X8S => out.extend_from_slice(&[0xFD, 0x65]),
            WasmInstruction::I8X16NarrowI16X8U => out.extend_from_slice(&[0xFD, 0x66]),
            WasmInstruction::I16X8NarrowI32X4S => out.extend_from_slice(&[0xFD, 0x85]),
            WasmInstruction::I16X8NarrowI32X4U => out.extend_from_slice(&[0xFD, 0x86]),
            WasmInstruction::I16X8ExtendLowI8X16S => out.extend_from_slice(&[0xFD, 0x67]),
            WasmInstruction::I16X8ExtendHighI8X16S => out.extend_from_slice(&[0xFD, 0x68]),
            WasmInstruction::I16X8ExtendLowI8X16U => out.extend_from_slice(&[0xFD, 0x69]),
            WasmInstruction::I16X8ExtendHighI8X16U => out.extend_from_slice(&[0xFD, 0x6A]),
            WasmInstruction::I32X4ExtendLowI16X8S => out.extend_from_slice(&[0xFD, 0x87]),
            WasmInstruction::I32X4ExtendHighI16X8S => out.extend_from_slice(&[0xFD, 0x88]),
            WasmInstruction::I32X4ExtendLowI16X8U => out.extend_from_slice(&[0xFD, 0x89]),
            WasmInstruction::I32X4ExtendHighI16X8U => out.extend_from_slice(&[0xFD, 0x8A]),
            WasmInstruction::I64X2ExtendLowI32X4S => out.extend_from_slice(&[0xFD, 0xA7]),
            WasmInstruction::I64X2ExtendHighI32X4S => out.extend_from_slice(&[0xFD, 0xA8]),
            WasmInstruction::I64X2ExtendLowI32X4U => out.extend_from_slice(&[0xFD, 0xA9]),
            WasmInstruction::I64X2ExtendHighI32X4U => out.extend_from_slice(&[0xFD, 0xAA]),
            WasmInstruction::I16X8Q15MulRSatS => out.extend_from_slice(&[0xFD, 0x82]),
            WasmInstruction::I16X8ExtmulLowI8X16S => out.extend_from_slice(&[0xFD, 0xA2]),
            WasmInstruction::I16X8ExtmulHighI8X16S => out.extend_from_slice(&[0xFD, 0xA3]),
            WasmInstruction::I16X8ExtmulLowI8X16U => out.extend_from_slice(&[0xFD, 0xA4]),
            WasmInstruction::I16X8ExtmulHighI8X16U => out.extend_from_slice(&[0xFD, 0xA5]),
            WasmInstruction::I32X4ExtmulLowI16X8S => out.extend_from_slice(&[0xFD, 0xC2]),
            WasmInstruction::I32X4ExtmulHighI16X8S => out.extend_from_slice(&[0xFD, 0xC3]),
            WasmInstruction::I32X4ExtmulLowI16X8U => out.extend_from_slice(&[0xFD, 0xC4]),
            WasmInstruction::I32X4ExtmulHighI16X8U => out.extend_from_slice(&[0xFD, 0xC5]),
            WasmInstruction::I64X2ExtmulLowI32X4S => out.extend_from_slice(&[0xFD, 0xE2]),
            WasmInstruction::I64X2ExtmulHighI32X4S => out.extend_from_slice(&[0xFD, 0xE3]),
            WasmInstruction::I64X2ExtmulLowI32X4U => out.extend_from_slice(&[0xFD, 0xE4]),
            WasmInstruction::I64X2ExtmulHighI32X4U => out.extend_from_slice(&[0xFD, 0xE5]),
        }
    }

    fn encode_blocktype(bt: &BlockType, out: &mut Vec<u8>) {
        match bt {
            BlockType::Empty => out.push(0x40),
            BlockType::Single(vt) => out.push(vt.to_byte()),
            BlockType::TypeIndex(idx) => Self::encode_varint32(*idx as i32, out),
        }
    }

    fn encode_memarg(memarg: &MemArg, out: &mut Vec<u8>) {
        Self::encode_varuint32(memarg.align, out);
        Self::encode_varuint32(memarg.offset, out);
    }

    /// Encode a LEB128 unsigned integer.
    pub fn encode_varuint32(mut val: u32, out: &mut Vec<u8>) {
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

    /// Encode a LEB128 signed integer.
    pub fn encode_varint32(mut val: i32, out: &mut Vec<u8>) {
        loop {
            let byte = (val & 0x7F) as u8;
            val >>= 7;
            if (val == 0 && byte & 0x40 == 0) || (val == -1 && byte & 0x40 != 0) {
                out.push(byte);
                break;
            } else {
                out.push(byte | 0x80);
            }
        }
    }

    /// Encode a LEB128 signed 64-bit integer.
    pub fn encode_varint64(mut val: i64, out: &mut Vec<u8>) {
        loop {
            let byte = (val & 0x7F) as u8;
            val >>= 7;
            if (val == 0 && byte & 0x40 == 0) || (val == -1 && byte & 0x40 != 0) {
                out.push(byte);
                break;
            } else {
                out.push(byte | 0x80);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_i32_const() {
        let inst = WasmInstruction::I32Const(42);
        let bytes = InstructionEncoder::encode(&inst);
        assert_eq!(bytes, vec![0x41, 0x2A]);
    }

    #[test]
    fn test_encode_i64_const() {
        let inst = WasmInstruction::I64Const(100);
        let bytes = InstructionEncoder::encode(&inst);
        assert_eq!(bytes, vec![0x42, 0x64]);
    }

    #[test]
    fn test_encode_block() {
        let inst = WasmInstruction::Block(BlockType::Empty);
        let bytes = InstructionEncoder::encode(&inst);
        assert_eq!(bytes, vec![0x02, 0x40]);
    }

    #[test]
    fn test_encode_call() {
        let inst = WasmInstruction::Call(5);
        let bytes = InstructionEncoder::encode(&inst);
        assert_eq!(bytes, vec![0x10, 0x05]);
    }

    #[test]
    fn test_encode_memory_instructions() {
        let memarg = MemArg::zero();
        
        let load = WasmInstruction::I32Load(memarg);
        let bytes = InstructionEncoder::encode(&load);
        assert_eq!(bytes[0], 0x28);
        
        let store = WasmInstruction::I32Store(memarg);
        let bytes = InstructionEncoder::encode(&store);
        assert_eq!(bytes[0], 0x36);
    }
}
