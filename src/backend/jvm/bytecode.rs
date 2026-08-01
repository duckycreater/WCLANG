//! JVM Bytecode Instructions and Code Generator
//!
//! This module provides the JVM bytecode instruction set implementation and
//! utilities for generating bytecode from WClang AST.
//!
//! # Bytecode Categories
//!
//! - **Constants**: BIPUSH, SIPUSH, LDC, ACONST_NULL, ICONST, FCONST, DCONST, etc.
//! - **Loads**: ILOAD, FLOAD, ALOAD, DLOAD, LLOAD, etc.
//! - **Stores**: ISTORE, FSTORE, ASTORE, DSTORE, LSTORE, etc.
//! - **Stack**: DUP, DUP_X1, DUP_X2, SWAP, POP, POP2
//! - **Arithmetic**: IADD, FADD, ISUB, FSUB, IMUL, FMUL, IDIV, FDIV, IREM, etc.
//! - **Logical**: IAND, IOR, IXOR, ISHL, ISHR, IUSHR
//! - **Comparison**: IFEQ, IFNE, IFLT, IFGE, IFGT, IFLE, IF_ICMPEQ, etc.
//! - **Control**: GOTO, TABLESWITCH, LOOKUPSWITCH, RET
//! - **Conversion**: I2L, I2F, I2D, F2I, D2I, etc.
//! - **References**: GETFIELD, PUTFIELD, GETSTATIC, PUTSTATIC
//! - **Methods**: INVOKEVIRTUAL, INVOKESPECIAL, INVOKESTATIC, INVOKEINTERFACE
//! - **Arrays**: NEWARRAY, ANEWARRAY, ARRAYLENGTH, IALOAD, IASTORE, etc.
//! - **Objects**: NEW, INSTANCEOF, CHECKCAST
//! - **Returns**: IRETURN, FRETURN, DRETURN, ARETURN, RETURN

use std::collections::HashMap;
use std::f32;
use std::f64;

/// JVM bytecode opcodes
#[allow(dead_code)]
pub mod opcodes {
    // Constants
    pub const NOP: u8 = 0x00;
    pub const ACONST_NULL: u8 = 0x01;
    pub const ICONST_M1: u8 = 0x02;
    pub const ICONST_0: u8 = 0x03;
    pub const ICONST_1: u8 = 0x04;
    pub const ICONST_2: u8 = 0x05;
    pub const ICONST_3: u8 = 0x06;
    pub const ICONST_4: u8 = 0x07;
    pub const ICONST_5: u8 = 0x08;
    pub const FCONST_0: u8 = 0x0B;
    pub const FCONST_1: u8 = 0x0C;
    pub const FCONST_2: u8 = 0x0D;
    pub const DCONST_0: u8 = 0x0E;
    pub const DCONST_1: u8 = 0x0F;
    pub const LCONST_0: u8 = 0x09;
    pub const LCONST_1: u8 = 0x0A;
    pub const BIPUSH: u8 = 0x10;
    pub const SIPUSH: u8 = 0x11;
    pub const LDC: u8 = 0x12;
    pub const LDC_W: u8 = 0x13;
    pub const LDC2_W: u8 = 0x14;

    // Loads
    pub const ILOAD: u8 = 0x15;
    pub const LLOAD: u8 = 0x16;
    pub const FLOAD: u8 = 0x17;
    pub const DLOAD: u8 = 0x18;
    pub const ALOAD: u8 = 0x19;
    pub const ILOAD_0: u8 = 0x1A;
    pub const ILOAD_1: u8 = 0x1B;
    pub const ILOAD_2: u8 = 0x1C;
    pub const ILOAD_3: u8 = 0x1D;
    pub const LLOAD_0: u8 = 0x1E;
    pub const LLOAD_1: u8 = 0x1F;
    pub const LLOAD_2: u8 = 0x20;
    pub const LLOAD_3: u8 = 0x21;
    pub const FLOAD_0: u8 = 0x22;
    pub const FLOAD_1: u8 = 0x23;
    pub const FLOAD_2: u8 = 0x24;
    pub const FLOAD_3: u8 = 0x25;
    pub const DLOAD_0: u8 = 0x26;
    pub const DLOAD_1: u8 = 0x27;
    pub const DLOAD_2: u8 = 0x28;
    pub const DLOAD_3: u8 = 0x29;
    pub const ALOAD_0: u8 = 0x2A;
    pub const ALOAD_1: u8 = 0x2B;
    pub const ALOAD_2: u8 = 0x2C;
    pub const ALOAD_3: u8 = 0x2D;
    pub const IALOAD: u8 = 0x2E;
    pub const LALOAD: u8 = 0x2F;
    pub const FALOAD: u8 = 0x30;
    pub const DALOAD: u8 = 0x31;
    pub const AALOAD: u8 = 0x32;
    pub const BALOAD: u8 = 0x33;
    pub const CALOAD: u8 = 0x34;
    pub const SALOAD: u8 = 0x35;

    // Stores
    pub const ISTORE: u8 = 0x36;
    pub const LSTORE: u8 = 0x37;
    pub const FSTORE: u8 = 0x38;
    pub const DSTORE: u8 = 0x39;
    pub const ASTORE: u8 = 0x3A;
    pub const ISTORE_0: u8 = 0x3B;
    pub const ISTORE_1: u8 = 0x3C;
    pub const ISTORE_2: u8 = 0x3D;
    pub const ISTORE_3: u8 = 0x3E;
    pub const LSTORE_0: u8 = 0x3F;
    pub const LSTORE_1: u8 = 0x40;
    pub const LSTORE_2: u8 = 0x41;
    pub const LSTORE_3: u8 = 0x42;
    pub const FSTORE_0: u8 = 0x43;
    pub const FSTORE_1: u8 = 0x44;
    pub const FSTORE_2: u8 = 0x45;
    pub const FSTORE_3: u8 = 0x46;
    pub const DSTORE_0: u8 = 0x47;
    pub const DSTORE_1: u8 = 0x48;
    pub const DSTORE_2: u8 = 0x49;
    pub const DSTORE_3: u8 = 0x4A;
    pub const ASTORE_0: u8 = 0x4B;
    pub const ASTORE_1: u8 = 0x4C;
    pub const ASTORE_2: u8 = 0x4D;
    pub const ASTORE_3: u8 = 0x4E;
    pub const IASTORE: u8 = 0x4F;
    pub const LASTORE: u8 = 0x50;
    pub const FASTORE: u8 = 0x51;
    pub const DASTORE: u8 = 0x52;
    pub const AASTORE: u8 = 0x53;
    pub const BASTORE: u8 = 0x54;
    pub const CASTORE: u8 = 0x55;
    pub const SASTORE: u8 = 0x56;

    // Stack
    pub const POP: u8 = 0x57;
    pub const POP2: u8 = 0x58;
    pub const DUP: u8 = 0x59;
    pub const DUP_X1: u8 = 0x5A;
    pub const DUP_X2: u8 = 0x5B;
    pub const DUP2: u8 = 0x5C;
    pub const DUP2_X1: u8 = 0x5D;
    pub const DUP2_X2: u8 = 0x5E;
    pub const SWAP: u8 = 0x5F;

    // Arithmetic
    pub const IADD: u8 = 0x60;
    pub const LADD: u8 = 0x61;
    pub const FADD: u8 = 0x62;
    pub const DADD: u8 = 0x63;
    pub const ISUB: u8 = 0x64;
    pub const LSUB: u8 = 0x65;
    pub const FSUB: u8 = 0x66;
    pub const DSUB: u8 = 0x67;
    pub const IMUL: u8 = 0x68;
    pub const LMUL: u8 = 0x69;
    pub const FMUL: u8 = 0x6A;
    pub const DMUL: u8 = 0x6B;
    pub const IDIV: u8 = 0x6C;
    pub const LDIV: u8 = 0x6D;
    pub const FDIV: u8 = 0x6E;
    pub const DDIV: u8 = 0x6F;
    pub const IREM: u8 = 0x70;
    pub const LREM: u8 = 0x71;
    pub const FREM: u8 = 0x72;
    pub const DREM: u8 = 0x73;
    pub const INEG: u8 = 0x74;
    pub const LNEG: u8 = 0x75;
    pub const FNEG: u8 = 0x76;
    pub const DNEG: u8 = 0x77;
    pub const ISHL: u8 = 0x79;
    pub const LSHL: u8 = 0x7D;
    pub const ISHR: u8 = 0x7A;
    pub const LSHR: u8 = 0x7E;
    pub const IUSHR: u8 = 0x7B;
    pub const LUSHR: u8 = 0x7F;
    pub const IAND: u8 = 0x7E;
    pub const LAND: u8 = 0x7F;
    pub const IOR: u8 = 0x80;
    pub const LOR: u8 = 0x81;
    pub const IXOR: u8 = 0x82;
    pub const LXOR: u8 = 0x83;

    // Conversion
    pub const I2L: u8 = 0x85;
    pub const I2F: u8 = 0x86;
    pub const I2D: u8 = 0x87;
    pub const L2I: u8 = 0x88;
    pub const L2F: u8 = 0x89;
    pub const L2D: u8 = 0x8A;
    pub const F2I: u8 = 0x8B;
    pub const F2L: u8 = 0x8C;
    pub const F2D: u8 = 0x8D;
    pub const D2I: u8 = 0x8E;
    pub const D2L: u8 = 0x8F;
    pub const D2F: u8 = 0x90;
    pub const I2B: u8 = 0x91;
    pub const I2C: u8 = 0x92;
    pub const I2S: u8 = 0x93;

    // Comparison
    pub const LCMP: u8 = 0x94;
    pub const FCMPL: u8 = 0x95;
    pub const FCMPG: u8 = 0x96;
    pub const DCMPL: u8 = 0x97;
    pub const DCMPG: u8 = 0x98;
    pub const IFEQ: u8 = 0x99;
    pub const IFNE: u8 = 0x9A;
    pub const IFLT: u8 = 0x9B;
    pub const IFGE: u8 = 0x9C;
    pub const IFGT: u8 = 0x9D;
    pub const IFLE: u8 = 0x9E;
    pub const IF_ICMPEQ: u8 = 0x9F;
    pub const IF_ICMPNE: u8 = 0xA0;
    pub const IF_ICMPLT: u8 = 0xA1;
    pub const IF_ICMPGE: u8 = 0xA2;
    pub const IF_ICMPGT: u8 = 0xA3;
    pub const IF_ICMPLE: u8 = 0xA4;
    pub const IF_ACMPEQ: u8 = 0xA5;
    pub const IF_ACMPNE: u8 = 0xA6;

    // Control
    pub const GOTO: u8 = 0xA7;
    pub const JSR: u8 = 0xA8;
    pub const RET: u8 = 0xA9;
    pub const TABLESWITCH: u8 = 0xAA;
    pub const LOOKUPSWITCH: u8 = 0xAB;
    pub const IRETURN: u8 = 0xAC;
    pub const LRETURN: u8 = 0xAD;
    pub const FRETURN: u8 = 0xAE;
    pub const DRETURN: u8 = 0xAF;
    pub const ARETURN: u8 = 0xB0;
    pub const RETURN: u8 = 0xB1;
    pub const GETSTATIC: u8 = 0xB2;
    pub const PUTSTATIC: u8 = 0xB3;
    pub const GETFIELD: u8 = 0xB4;
    pub const PUTFIELD: u8 = 0xB5;

    // References
    pub const NEW: u8 = 0xBB;
    pub const NEWARRAY: u8 = 0xBC;
    pub const ANEWARRAY: u8 = 0xBD;
    pub const ARRAYLENGTH: u8 = 0xBE;
    pub const ATHROW: u8 = 0xBF;
    pub const CHECKCAST: u8 = 0xC0;
    pub const INSTANCEOF: u8 = 0xC1;

    // Methods
    pub const INVOKEVIRTUAL: u8 = 0xB6;
    pub const INVOKESPECIAL: u8 = 0xB7;
    pub const INVOKESTATIC: u8 = 0xB8;
    pub const INVOKEINTERFACE: u8 = 0xB9;
    pub const INVOKEDYNAMIC: u8 = 0xBA;

    // Extended
    pub const WIDE: u8 = 0xC4;
    pub const MULTIANEWARRAY: u8 = 0xC5;
    pub const IFNULL: u8 = 0xC6;
    pub const IFNONNULL: u8 = 0xC7;
    pub const GOTO_W: u8 = 0xC8;
    pub const JSR_W: u8 = 0xC9;

    // Type-specific opcodes
    pub const IASTORE_B: u8 = 0x54; // BASTORE
    pub const IASTORE_S: u8 = 0x55; // SASTORE
}

/// Return instructions mapped by type descriptor
pub fn get_return_instruction(type_desc: &str) -> u8 {
    match type_desc {
        "I" | "Z" | "B" | "C" | "S" => opcodes::IRETURN,
        "J" => opcodes::LRETURN,
        "F" => opcodes::FRETURN,
        "D" => opcodes::DRETURN,
        _ => opcodes::RETURN,
    }
}

/// Load instructions mapped by type
pub fn get_load_instruction_opcode(type_desc: &str) -> u8 {
    match type_desc {
        "I" | "Z" | "B" | "C" | "S" => opcodes::ILOAD,
        "J" => opcodes::LLOAD,
        "F" => opcodes::FLOAD,
        "D" => opcodes::DLOAD,
        _ => opcodes::ALOAD,
    }
}

/// Store instructions mapped by type
pub fn get_store_instruction_opcode(type_desc: &str) -> u8 {
    match type_desc {
        "I" | "Z" | "B" | "C" | "S" => opcodes::ISTORE,
        "J" => opcodes::LSTORE,
        "F" => opcodes::FSTORE,
        "D" => opcodes::DSTORE,
        _ => opcodes::ASTORE,
    }
}

/// Arithmetic instructions for binary operations (add, sub, mul, div, rem)
pub fn get_arithmetic_instructions(type_desc: &str) -> (u8, u8, u8, u8, u8) {
    match type_desc {
        "I" | "Z" | "B" | "C" | "S" => (opcodes::IADD, opcodes::ISUB, opcodes::IMUL, opcodes::IDIV, opcodes::IREM),
        "J" => (opcodes::LADD, opcodes::LSUB, opcodes::LMUL, opcodes::LDIV, opcodes::LREM),
        "F" => (opcodes::FADD, opcodes::FSUB, opcodes::FMUL, opcodes::FDIV, opcodes::FREM),
        "D" => (opcodes::DADD, opcodes::DSUB, opcodes::DMUL, opcodes::DDIV, opcodes::DREM),
        _ => (opcodes::IADD, opcodes::ISUB, opcodes::IMUL, opcodes::IDIV, opcodes::IREM),
    }
}

/// Comparison opcodes for conditionals
#[allow(dead_code)]
pub mod comparisons {
    use super::opcodes::*;

    pub const EQ: u8 = IFEQ;
    pub const NE: u8 = IFNE;
    pub const LT: u8 = IFLT;
    pub const GE: u8 = IFGE;
    pub const GT: u8 = IFGT;
    pub const LE: u8 = IFLE;
    
    pub const ICMPEQ: u8 = IF_ICMPEQ;
    pub const ICMPNE: u8 = IF_ICMPNE;
    pub const ICMPLT: u8 = IF_ICMPLT;
    pub const ICMPGE: u8 = IF_ICMPGE;
    pub const ICMPGT: u8 = IF_ICMPGT;
    pub const ICMPLE: u8 = IF_ICMPLE;
    
    pub const ACMPEQ: u8 = IF_ACMPEQ;
    pub const ACMPNE: u8 = IF_ACMPNE;
}

/// Bytecode code generator
pub struct CodeGenerator {
    code: Vec<u8>,
    max_stack: usize,
    max_locals: usize,
}

impl CodeGenerator {
    pub fn new() -> Self {
        CodeGenerator {
            code: Vec::new(),
            max_stack: 0,
            max_locals: 0,
        }
    }

    pub fn add(&mut self, byte: u8) {
        self.code.push(byte);
    }

    pub fn add_2byte(&mut self, value: u16) {
        self.code.push(((value >> 8) & 0xFF) as u8);
        self.code.push((value & 0xFF) as u8);
    }

    pub fn add_4byte(&mut self, value: u32) {
        self.code.push(((value >> 24) & 0xFF) as u8);
        self.code.push(((value >> 16) & 0xFF) as u8);
        self.code.push(((value >> 8) & 0xFF) as u8);
        self.code.push((value & 0xFF) as u8);
    }

    pub fn current_pos(&self) -> usize {
        self.code.len()
    }

    pub fn patch_2byte(&mut self, offset: usize, value: u16) {
        if offset + 2 <= self.code.len() {
            self.code[offset] = ((value >> 8) & 0xFF) as u8;
            self.code[offset + 1] = (value & 0xFF) as u8;
        }
    }

    pub fn extend(&mut self, bytes: Vec<u8>) {
        self.code.extend(bytes);
    }

    pub fn update_max_stack(&mut self, stack: usize) {
        self.max_stack = self.max_stack.max(stack);
    }

    pub fn update_max_locals(&mut self, locals: usize) {
        self.max_locals = self.max_locals.max(locals);
    }

    pub fn finish(self) -> Vec<u8> {
        self.code
    }

    pub fn get_max_stack(&self) -> usize {
        self.max_stack
    }

    pub fn get_max_locals(&self) -> usize {
        self.max_locals
    }
}

impl Default for CodeGenerator {
    fn default() -> Self {
        Self::new()
    }
}

/// Generate load instruction for a local variable
pub fn iload(index: u8) -> u8 {
    match index {
        0 => opcodes::ILOAD_0,
        1 => opcodes::ILOAD_1,
        2 => opcodes::ILOAD_2,
        3 => opcodes::ILOAD_3,
        _ => {
            if index <= 0xFF {
                opcodes::ILOAD
            } else {
                opcodes::WIDE
            }
        }
    }
}

/// Generate aload instruction
pub fn aload(index: u8) -> u8 {
    match index {
        0 => opcodes::ALOAD_0,
        1 => opcodes::ALOAD_1,
        2 => opcodes::ALOAD_2,
        3 => opcodes::ALOAD_3,
        _ => opcodes::ALOAD,
    }
}

/// Generate store instruction for a local variable
pub fn istore(index: u8) -> u8 {
    match index {
        0 => opcodes::ISTORE_0,
        1 => opcodes::ISTORE_1,
        2 => opcodes::ISTORE_2,
        3 => opcodes::ISTORE_3,
        _ => opcodes::ISTORE,
    }
}

/// Generate astore instruction
pub fn astore(index: u8) -> u8 {
    match index {
        0 => opcodes::ASTORE_0,
        1 => opcodes::ASTORE_1,
        2 => opcodes::ASTORE_2,
        3 => opcodes::ASTORE_3,
        _ => opcodes::ASTORE,
    }
}

/// Get the store instruction for a given type and local index
pub fn get_store_instruction(index: u8, type_desc: &str) -> u8 {
    let base = match type_desc {
        "I" | "Z" | "B" | "C" | "S" => opcodes::ISTORE,
        "J" => opcodes::LSTORE,
        "F" => opcodes::FSTORE,
        "D" => opcodes::DSTORE,
        _ => opcodes::ASTORE,
    };

    if index <= 3 && base != opcodes::ISTORE {
        base + index
    } else if index <= 3 {
        match index {
            0 => opcodes::ISTORE_0,
            1 => opcodes::ISTORE_1,
            2 => opcodes::ISTORE_2,
            3 => opcodes::ISTORE_3,
            _ => base,
        }
    } else {
        base
    }
}

/// Get the load instruction for a given type and local index
pub fn get_load_instruction(index: u8, type_desc: &str) -> u8 {
    let base = match type_desc {
        "I" | "Z" | "B" | "C" | "S" => opcodes::ILOAD,
        "J" => opcodes::LLOAD,
        "F" => opcodes::FLOAD,
        "D" => opcodes::DLOAD,
        _ => opcodes::ALOAD,
    };

    if index <= 3 {
        base + index
    } else {
        base
    }
}

/// Get arithmetic instruction for an operator
pub fn get_arithmetic_op(operator: &str, default_type: &str) -> u8 {
    let type_key = if default_type.is_empty() { "I" } else { default_type };
    
    match operator {
        "+" => {
            match type_key {
                "I" => opcodes::IADD,
                "J" => opcodes::LADD,
                "F" => opcodes::FADD,
                "D" => opcodes::DADD,
                _ => opcodes::IADD,
            }
        }
        "-" => {
            match type_key {
                "I" => opcodes::ISUB,
                "J" => opcodes::LSUB,
                "F" => opcodes::FSUB,
                "D" => opcodes::DSUB,
                _ => opcodes::ISUB,
            }
        }
        "*" => {
            match type_key {
                "I" => opcodes::IMUL,
                "J" => opcodes::LMUL,
                "F" => opcodes::FMUL,
                "D" => opcodes::DMUL,
                _ => opcodes::IMUL,
            }
        }
        "/" => {
            match type_key {
                "I" => opcodes::IDIV,
                "J" => opcodes::LDIV,
                "F" => opcodes::FDIV,
                "D" => opcodes::DDIV,
                _ => opcodes::IDIV,
            }
        }
        "%" => {
            match type_key {
                "I" => opcodes::IREM,
                "J" => opcodes::LREM,
                "F" => opcodes::FREM,
                "D" => opcodes::DREM,
                _ => opcodes::IREM,
            }
        }
        _ => opcodes::IADD,
    }
}

/// Load an integer constant
pub fn load_integer(value: i32) -> Vec<u8> {
    let mut code = Vec::new();
    
    match value {
        -1 => code.push(opcodes::ICONST_M1),
        0 => code.push(opcodes::ICONST_0),
        1 => code.push(opcodes::ICONST_1),
        2 => code.push(opcodes::ICONST_2),
        3 => code.push(opcodes::ICONST_3),
        4 => code.push(opcodes::ICONST_4),
        5 => code.push(opcodes::ICONST_5),
        v if v >= -128 && v < 128 => {
            code.push(opcodes::BIPUSH);
            code.push(v as u8);
        }
        v if v >= -32768 && v < 32768 => {
            code.push(opcodes::SIPUSH);
            code.push(((v >> 8) & 0xFF) as u8);
            code.push((v & 0xFF) as u8);
        }
        _ => {
            // Use LDC_W for wider constants
            code.push(opcodes::LDC_W);
            code.push(0x00); // index placeholder
            code.push(0x00);
        }
    }
    
    code
}

/// Load a float constant
pub fn load_float(value: f32) -> Vec<u8> {
    let mut code = Vec::new();
    
    if value == 0.0 {
        code.push(opcodes::FCONST_0);
    } else if value == 1.0 {
        code.push(opcodes::FCONST_1);
    } else if value == 2.0 {
        code.push(opcodes::FCONST_2);
    } else {
        // Use LDC_W
        code.push(opcodes::LDC_W);
        code.push(0x00); // index placeholder
        code.push(0x00);
    }
    
    code
}

/// Load a double constant
pub fn load_double(value: f64) -> Vec<u8> {
    let mut code = Vec::new();
    
    if value == 0.0 {
        code.push(opcodes::DCONST_0);
    } else if value == 1.0 {
        code.push(opcodes::DCONST_1);
    } else {
        // Use LDC2_W
        code.push(opcodes::LDC2_W);
        code.push(0x00); // index placeholder
        code.push(0x00);
    }
    
    code
}

/// Generate comparison bytecode
pub fn generate_comparison(left: &str, op: &str, right: &str) -> Vec<u8> {
    let mut code = Vec::new();
    
    let cmp_op = match op {
        "==" => opcodes::IF_ICMPEQ,
        "!=" => opcodes::IF_ICMPNE,
        "<" => opcodes::IF_ICMPLT,
        "<=" => opcodes::IF_ICMPLE,
        ">" => opcodes::IF_ICMPGT,
        ">=" => opcodes::IF_ICMPGE,
        _ => opcodes::IF_ICMPEQ,
    };
    
    code.push(cmp_op);
    // Placeholder for jump offset
    code.push(0x00);
    code.push(0x00);
    
    code
}

/// Generate a conditional jump
pub fn generate_conditional_jump(condition: &str, target: usize) -> Vec<u8> {
    let mut code = Vec::new();
    
    let op = match condition {
        "eq" | "==" => opcodes::IFEQ,
        "ne" | "!=" => opcodes::IFNE,
        "lt" | "<" => opcodes::IFLT,
        "le" | "<=" => opcodes::IFLE,
        "gt" | ">" => opcodes::IFGT,
        "ge" | ">=" => opcodes::IFGE,
        "null" => opcodes::IFNULL,
        "nonnull" => opcodes::IFNONNULL,
        _ => opcodes::IFEQ,
    };
    
    code.push(op);
    let offset = target as i16;
    code.push(((offset >> 8) & 0xFF) as u8);
    code.push((offset & 0xFF) as u8);
    
    code
}

/// Generate an unconditional jump
pub fn generate_jump(target: usize) -> Vec<u8> {
    let mut code = Vec::new();
    code.push(opcodes::GOTO);
    let offset = target as i16;
    code.push(((offset >> 8) & 0xFF) as u8);
    code.push((offset & 0xFF) as u8);
    code
}

/// Generate getter bytecode
pub fn generate_getter(field_type: &str) -> Vec<u8> {
    let mut code = Vec::new();
    
    // ALOAD_0 (this)
    code.push(opcodes::ALOAD_0);
    
    // GETFIELD
    code.push(opcodes::GETFIELD);
    code.push(0x00); // field index placeholder
    code.push(0x00);
    
    // Return value
    match field_type {
        "I" | "Z" | "B" | "C" | "S" => code.push(opcodes::IRETURN),
        "J" => code.push(opcodes::LRETURN),
        "F" => code.push(opcodes::FRETURN),
        "D" => code.push(opcodes::DRETURN),
        _ => code.push(opcodes::ARETURN),
    }
    
    code
}

/// Generate setter bytecode
pub fn generate_setter(field_type: &str) -> Vec<u8> {
    let mut code = Vec::new();
    
    // ALOAD_0 (this)
    code.push(opcodes::ALOAD_0);
    
    // Load parameter
    match field_type {
        "I" | "Z" | "B" | "C" | "S" => code.push(opcodes::ILOAD_1),
        "J" => code.push(opcodes::LLOAD_1),
        "F" => code.push(opcodes::FLOAD_1),
        "D" => code.push(opcodes::DLOAD_1),
        _ => code.push(opcodes::ALOAD_1),
    }
    
    // PUTFIELD
    code.push(opcodes::PUTFIELD);
    code.push(0x00); // field index placeholder
    code.push(0x00);
    
    // RETURN
    code.push(opcodes::RETURN);
    
    code
}

/// Generate method invocation bytecode
pub fn generate_invoke(method_ref_index: u16, invoke_type: InvokeType) -> Vec<u8> {
    let mut code = Vec::new();
    
    match invoke_type {
        InvokeType::Virtual => {
            code.push(opcodes::INVOKEVIRTUAL);
        }
        InvokeType::Special => {
            code.push(opcodes::INVOKESPECIAL);
        }
        InvokeType::Static => {
            code.push(opcodes::INVOKESTATIC);
        }
        InvokeType::Interface => {
            code.push(opcodes::INVOKEINTERFACE);
        }
    }
    
    code.push(((method_ref_index >> 8) & 0xFF) as u8);
    code.push((method_ref_index & 0xFF) as u8);
    
    if invoke_type == InvokeType::Interface {
        code.push(0x00); // count
        code.push(0x00); // zero
    }
    
    code
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InvokeType {
    Virtual,
    Special,
    Static,
    Interface,
}

/// Generate new object creation
pub fn generate_new(class_index: u16) -> Vec<u8> {
    vec![
        opcodes::NEW,
        ((class_index >> 8) & 0xFF) as u8,
        (class_index & 0xFF) as u8,
    ]
}

/// Generate array creation
pub fn generate_newarray(element_type: u8, size: usize) -> Vec<u8> {
    let mut code = Vec::new();
    
    // Load size
    code.extend(load_integer(size as i32));
    
    // NEWARRAY
    code.push(opcodes::NEWARRAY);
    code.push(element_type);
    
    code
}

/// Generate array load
pub fn generate_arrayload(element_type: &str) -> Vec<u8> {
    vec![
        match element_type {
            "I" => opcodes::IALOAD,
            "J" => opcodes::LALOAD,
            "F" => opcodes::FALOAD,
            "D" => opcodes::DALOAD,
            "B" => opcodes::BALOAD,
            "C" => opcodes::CALOAD,
            "S" => opcodes::SALOAD,
            _ => opcodes::AALOAD,
        }
    ]
}

/// Generate array store
pub fn generate_arraystore(element_type: &str) -> Vec<u8> {
    vec![
        match element_type {
            "I" => opcodes::IASTORE,
            "J" => opcodes::LASTORE,
            "F" => opcodes::FASTORE,
            "D" => opcodes::DASTORE,
            "B" => opcodes::BASTORE,
            "C" => opcodes::CASTORE,
            "S" => opcodes::SASTORE,
            _ => opcodes::AASTORE,
        }
    ]
}

/// Calculate max stack for an expression tree (simplified)
pub fn calculate_max_stack(expr_stack: usize, branch_stack: usize) -> usize {
    expr_stack.max(branch_stack + 1) // +1 for condition on stack
}

/// Disassemble bytecode for debugging
pub fn disassemble(code: &[u8]) -> String {
    let mut output = String::new();
    let mut i = 0;
    
    while i < code.len() {
        let pos = i;
        let op = code[i];
        i += 1;
        
        let mnemonic = match op {
            0x00 => "nop",
            0x01 => "aconst_null",
            0x02 => "iconst_m1",
            0x03 => "iconst_0",
            0x04 => "iconst_1",
            0x05 => "iconst_2",
            0x06 => "iconst_3",
            0x07 => "iconst_4",
            0x08 => "iconst_5",
            0x0B => "fconst_0",
            0x0C => "fconst_1",
            0x0D => "fconst_2",
            0x0E => "dconst_0",
            0x0F => "dconst_1",
            0x10 => "bipush",
            0x11 => "sipush",
            0x12 => "ldc",
            0x13 => "ldc_w",
            0x14 => "ldc2_w",
            0x15 => "iload",
            0x1A => "iload_0",
            0x1B => "iload_1",
            0x1C => "iload_2",
            0x1D => "iload_3",
            0x2A => "aload_0",
            0x36 => "istore",
            0x3B => "istore_0",
            0x3C => "istore_1",
            0x3D => "istore_2",
            0x3E => "istore_3",
            0x4B => "astore_0",
            0x57 => "pop",
            0x59 => "dup",
            0x5F => "swap",
            0x60 => "iadd",
            0x64 => "isub",
            0x68 => "imul",
            0x6C => "idiv",
            0x74 => "ineg",
            0x85 => "i2l",
            0x86 => "i2f",
            0x87 => "i2d",
            0x94 => "lcmp",
            0x99 => "ifeq",
            0x9A => "ifne",
            0x9B => "iflt",
            0x9C => "ifge",
            0x9D => "ifgt",
            0x9E => "ifle",
            0x9F => "if_icmpeq",
            0xA0 => "if_icmpne",
            0xA1 => "if_icmplt",
            0xA2 => "if_icmpge",
            0xA3 => "if_icmpgt",
            0xA4 => "if_icmple",
            0xA7 => "goto",
            0xAC => "ireturn",
            0xAE => "freturn",
            0xAF => "dreturn",
            0xB0 => "areturn",
            0xB1 => "return",
            0xB2 => "getstatic",
            0xB4 => "getfield",
            0xB5 => "putfield",
            0xB6 => "invokevirtual",
            0xB7 => "invokespecial",
            0xB8 => "invokestatic",
            0xBB => "new",
            0xBC => "newarray",
            0xBE => "arraylength",
            0xC0 => "checkcast",
            _ => "unknown",
        };
        
        output.push_str(&format!("{:4}: {}\n", pos, mnemonic));
    }
    
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_code_generator() {
        let mut gen = CodeGenerator::new();
        gen.add(0x10);
        gen.add(42);
        gen.add(0x57);
        
        let code = gen.finish();
        assert_eq!(code.len(), 3);
        assert_eq!(code[0], 0x10);
        assert_eq!(code[1], 42);
    }

    #[test]
    fn test_load_integer() {
        let code = load_integer(5);
        assert!(!code.is_empty());
        
        let code_zero = load_integer(0);
        assert_eq!(code_zero[0], opcodes::ICONST_0);
    }

    #[test]
    fn test_iload_variants() {
        assert_eq!(iload(0), opcodes::ILOAD_0);
        assert_eq!(iload(1), opcodes::ILOAD_1);
        assert_eq!(iload(3), opcodes::ILOAD_3);
        assert_eq!(iload(10), opcodes::ILOAD);
    }

    #[test]
    fn test_arithmetic_ops() {
        assert_eq!(get_arithmetic_op("+", "I"), opcodes::IADD);
        assert_eq!(get_arithmetic_op("-", "F"), opcodes::FSUB);
        assert_eq!(get_arithmetic_op("*", "D"), opcodes::DMUL);
        assert_eq!(get_arithmetic_op("/", "J"), opcodes::LDIV);
    }
}
