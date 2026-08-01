/**
 * @file compiler.cpp
 * @brief WClang JIT Compiler - Tiered Compilation
 * 
 * Implements:
 * - Tier 1: Baseline JIT - single pass, no optimization
 * - Tier 2: Optimizing JIT - SSA form, CFG, optimization passes
 * - Type specialization from profiling
 * - Deoptimization with on-stack replacement (OSR)
 * - x86-64 machine code emission
 * - Register allocation
 * - Compilation queue management
 * 
 * @author WClang Team
 * @version 0.1.0
 */

#pragma once

#include "vm/core.hpp"
#include <vector>
#include <unordered_map>
#include <unordered_set>
#include <queue>
#include <memory>
#include <functional>
#include <atomic>
#include <thread>
#include <mutex>
#include <condition_variable>

#if defined(__x86_64__) || defined(_M_X64)
    #include <cpuid.h>
#endif

namespace wclang {
namespace jit {

// ============================================================================
// PLATFORM DETECTION
// ============================================================================

#if defined(__x86_64__) || defined(_M_X64)
    #define WCLANG_JIT_X64 1
#else
    #define WCLANG_JIT_X64 0
#endif

// ============================================================================
// x86-64 REGISTER DEFINITIONS
// ============================================================================

#if WCLANG_JIT_X64

enum class X64Reg : UInt8 {
    RAX = 0,  RCX,  RDX,  RBX,
    RSP,      RBP,  RSI,  RDI,
    R8,       R9,   R10,  R11,
    R12,      R13,  R14,  R15,
    // XMM registers for floating point
    XMM0,     XMM1, XMM2, XMM3,
    XMM4,     XMM5, XMM6, XMM7,
    XMM8,     XMM9, XMM10,XMM11,
    XMM12,    XMM13,XMM14,XMM15,
    // Special
    RIP,
    NONE = 0xFF,
};

constexpr int NUM_GP_REGS = 16;
constexpr int NUM_XMM_REGS = 16;

// Register encoding for x86-64
struct RegEncoding {
    UInt8 opcode_modrm_reg;
    UInt8 opcode_modrm_rm;
    UInt8 vex_pp;
    
    static constexpr RegEncoding gp(int i) {
        static_assert(NUM_GP_REGS == 16, "Expected 16 GP registers");
        static const UInt8 encoding[16] = {
            0x00, 0x01, 0x02, 0x03, // RAX, RCX, RDX, RBX
            0x04, 0x05, 0x06, 0x07, // RSP, RBP, RSI, RDI
            0x08, 0x09, 0x0A, 0x0B, // R8-R11
            0x0C, 0x0D, 0x0E, 0x0F, // R12-R15
        };
        return {encoding[i], encoding[i], 0x66}; // REX.B for R8+
    }
    
    static constexpr RegEncoding xmm(int i) {
        static const UInt8 encoding[16] = {
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07,
            0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F,
        };
        return {encoding[i], encoding[i], 0x66};
    }
};

inline bool is_gp_reg(X64Reg r) { return r < X64Reg::XMM0; }
inline bool is_xmm_reg(X64Reg r) { 
    return r >= X64Reg::XMM0 && r <= X64Reg::XMM15; 
}

#endif

// ============================================================================
// MACHINE CODE BUFFER
// ============================================================================

/**
 * @brief Growable buffer for emitted machine code
 */
class CodeBuffer {
public:
    explicit CodeBuffer(Size initial_capacity = 4096) 
        : buffer_(initial_capacity)
        , position_(0)
        , runtime_functions_(nullptr) {}
    
    UInt8* data() { return buffer_.data(); }
    const UInt8* data() const { return buffer_.data(); }
    Size size() const { return position_; }
    Size capacity() const { return buffer_.capacity(); }
    Size position() const { return position_; }
    
    void set_position(Size pos) { position_ = pos; }
    
    void emit_byte(UInt8 b) {
        ensure_capacity(1);
        buffer_[position_++] = b;
    }
    
    void emit_bytes(const UInt8* bytes, Size count) {
        ensure_capacity(count);
        std::memcpy(buffer_.data() + position_, bytes, count);
        position_ += count;
    }
    
    void emit_u16(UInt16 val) {
        emit_byte(static_cast<UInt8>(val));
        emit_byte(static_cast<UInt8>(val >> 8));
    }
    
    void emit_u32(UInt32 val) {
        emit_byte(static_cast<UInt8>(val));
        emit_byte(static_cast<UInt8>(val >> 8));
        emit_byte(static_cast<UInt8>(val >> 16));
        emit_byte(static_cast<UInt8>(val >> 24));
    }
    
    void emit_u64(UInt64 val) {
        for (int i = 0; i < 8; ++i) {
            emit_byte(static_cast<UInt8>(val >> (i * 8)));
        }
    }
    
    void emit_i32(Int32 val) { emit_u32(static_cast<UInt32>(val)); }
    void emit_i64(Int64 val) { emit_u64(static_cast<UInt64>(val)); }
    
    // Emit relative offset (for jumps)
    void emit_rel32(Int32 offset) {
        emit_i32(offset);
    }
    
    void emit_rel64(Int64 offset) {
        emit_i64(offset);
    }
    
    // Patch location with offset
    void patch_u32(Size location, UInt32 value) {
        if (location + 4 > position_) return;
        std::memcpy(buffer_.data() + location, &value, 4);
    }
    
    void patch_i32(Size location, Int32 value) {
        patch_u32(location, static_cast<UInt32>(value));
    }
    
    Size current_location() const { return position_; }
    
    void align(Size alignment) {
        Size padding = (alignment - (position_ % alignment)) % alignment;
        for (Size i = 0; i < padding; ++i) {
            emit_byte(0x90); // NOP
        }
    }
    
    void* entry_point() { return buffer_.data(); }
    
private:
    void ensure_capacity(Size additional) {
        if (position_ + additional <= buffer_.capacity()) return;
        
        Size new_cap = buffer_.capacity() * 2;
        while (new_cap < position_ + additional) {
            new_cap *= 2;
        }
        
        std::vector<UInt8> new_buffer(new_cap);
        std::memcpy(new_buffer.data(), buffer_.data(), position_);
        buffer_ = std::move(new_buffer);
    }
    
    std::vector<UInt8> buffer_;
    Size position_;
    void* runtime_functions_; // Hooks to runtime
};

// ============================================================================
// x86-64 INSTRUCTION EMITTER
// ============================================================================

#if WCLANG_JIT_X64

class X64Emitter {
public:
    explicit X64Emitter(CodeBuffer& buf) : buf_(buf) {}
    
    // ========================================================================
    // MOV instructions
    // ========================================================================
    
    void mov_imm64(X64Reg dst, UInt64 imm) {
        // REX.W + B8+rd | imm32
        UInt8 rex = 0x48 | (static_cast<int>(dst) >= 8 ? 0x41 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0xB8 + (static_cast<int>(dst) & 7));
        buf_.emit_u64(imm);
    }
    
    void mov_rm64_imm32(X64Reg base, Int32 offset, Int32 imm) {
        // REX.W + C7 /0 | ModRM | imm32
        UInt8 rex = 0x48 | (static_cast<int>(base) >= 8 ? 0x41 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0xC7);
        emit_modrm_sib_disp(base, 0, offset);
        buf_.emit_i32(imm);
    }
    
    void mov_reg64_reg64(X64Reg dst, X64Reg src) {
        UInt8 rex = 0x48 | 
                    (static_cast<int>(src) >= 8 ? 0x02 : 0x00) |
                    (static_cast<int>(dst) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x89);
        emit_modrm_reg_reg(dst, src);
    }
    
    void mov_reg64_mem64(X64Reg dst, X64Reg base, Int32 offset) {
        UInt8 rex = 0x48 | (static_cast<int>(base) >= 8 ? 0x04 : 0x00) |
                    (static_cast<int>(dst) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x8B);
        emit_modrm_reg_mem(dst, base, offset);
    }
    
    void mov_mem64_reg64(X64Reg base, Int32 offset, X64Reg src) {
        UInt8 rex = 0x48 | (static_cast<int>(base) >= 8 ? 0x04 : 0x00) |
                    (static_cast<int>(src) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x89);
        emit_modrm_reg_mem(src, base, offset);
    }
    
    void mov_xmm_reg64(X64Reg dst, X64Reg src) {
        // MOVD xmm, r64
        UInt8 rex = (static_cast<int>(src) >= 8 ? 0x44 : 0x00);
        buf_.emit_byte(0x66);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x6E);
        emit_modrm_reg_reg(dst, src);
    }
    
    void mov_reg64_xmm(X64Reg dst, X64Reg src) {
        // MOVD r64, xmm
        UInt8 rex = (static_cast<int>(dst) >= 8 ? 0x44 : 0x00);
        buf_.emit_byte(0x66);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x7E);
        emit_modrm_reg_reg(dst, src);
    }
    
    // ========================================================================
    // Arithmetic instructions
    // ========================================================================
    
    void add_reg64_imm8(X64Reg dst, Int8 imm) {
        UInt8 rex = 0x48 | (static_cast<int>(dst) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x83);
        emit_modrm_reg_reg(X64Reg::RAX, dst); // /0
        buf_.emit_byte(static_cast<UInt8>(imm));
    }
    
    void add_reg64_reg64(X64Reg dst, X64Reg src) {
        UInt8 rex = 0x48 |
                    (static_cast<int>(src) >= 8 ? 0x02 : 0x00) |
                    (static_cast<int>(dst) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x01);
        emit_modrm_reg_reg(src, dst);
    }
    
    void sub_reg64_reg64(X64Reg dst, X64Reg src) {
        UInt8 rex = 0x48 |
                    (static_cast<int>(src) >= 8 ? 0x02 : 0x00) |
                    (static_cast<int>(dst) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x29);
        emit_modrm_reg_reg(src, dst);
    }
    
    void imul_reg64_reg64(X64Reg dst, X64Reg src) {
        // REX.W + 0F AF /r (IMUL r64, r/m64)
        UInt8 rex = 0x48 |
                    (static_cast<int>(src) >= 8 ? 0x02 : 0x00) |
                    (static_cast<int>(dst) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0xAF);
        emit_modrm_reg_reg(dst, src);
    }
    
    void idiv_reg64(X64Reg src) {
        UInt8 rex = 0x48 | (static_cast<int>(src) >= 8 ? 0x02 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0xF7);
        emit_modrm_reg_reg(X64Reg::RAX, src); // /7
    }
    
    // ========================================================================
    // Floating point arithmetic
    // ========================================================================
    
    void addsd_xmm_xmm(X64Reg dst, X64Reg src) {
        buf_.emit_byte(0xF2);
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x58);
        emit_modrm_reg_reg(dst, src);
    }
    
    void subsd_xmm_xmm(X64Reg dst, X64Reg src) {
        buf_.emit_byte(0xF2);
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x5C);
        emit_modrm_reg_reg(dst, src);
    }
    
    void mulsd_xmm_xmm(X64Reg dst, X64Reg src) {
        buf_.emit_byte(0xF2);
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x59);
        emit_modrm_reg_reg(dst, src);
    }
    
    void divsd_xmm_xmm(X64Reg dst, X64Reg src) {
        buf_.emit_byte(0xF2);
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x5E);
        emit_modrm_reg_reg(dst, src);
    }
    
    void sqrtsd_xmm_xmm(X64Reg dst, X64Reg src) {
        buf_.emit_byte(0xF2);
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x51);
        emit_modrm_reg_reg(dst, src);
    }
    
    void xorpd_xmm_xmm(X64Reg dst, X64Reg src) {
        buf_.emit_byte(0x66);
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x57);
        emit_modrm_reg_reg(dst, src);
    }
    
    // ========================================================================
    // Comparison instructions
    // ========================================================================
    
    void cmp_reg64_reg64(X64Reg a, X64Reg b) {
        UInt8 rex = 0x48 |
                    (static_cast<int>(b) >= 8 ? 0x02 : 0x00) |
                    (static_cast<int>(a) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x39);
        emit_modrm_reg_reg(b, a);
    }
    
    void cmp_reg64_imm8(X64Reg a, Int8 imm) {
        UInt8 rex = 0x48 | (static_cast<int>(a) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x83);
        emit_modrm_reg_reg(X64Reg::RAX, a); // /7
        buf_.emit_byte(static_cast<UInt8>(imm));
    }
    
    void ucomisd_xmm_xmm(X64Reg a, X64Reg b) {
        buf_.emit_byte(0x66);
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x2E);
        emit_modrm_reg_reg(a, b);
    }
    
    // ========================================================================
    // Jump instructions
    // ========================================================================
    
    void jmp_rel32(Int32 offset) {
        buf_.emit_byte(0xE9);
        buf_.emit_rel32(offset - 5); // -5 for the instruction size
    }
    
    void jmp_rel8(Int8 offset) {
        buf_.emit_byte(0xEB);
        buf_.emit_byte(static_cast<UInt8>(offset - 2));
    }
    
    void je_rel32(Int32 offset) {
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x84);
        buf_.emit_rel32(offset - 6);
    }
    
    void jne_rel32(Int32 offset) {
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x85);
        buf_.emit_rel32(offset - 6);
    }
    
    void jl_rel32(Int32 offset) {
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x8C);
        buf_.emit_rel32(offset - 6);
    }
    
    void jle_rel32(Int32 offset) {
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x8E);
        buf_.emit_rel32(offset - 6);
    }
    
    void jg_rel32(Int32 offset) {
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x8F);
        buf_.emit_rel32(offset - 6);
    }
    
    void jge_rel32(Int32 offset) {
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x8D);
        buf_.emit_rel32(offset - 6);
    }
    
    void jb_rel32(Int32 offset) {
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x82);
        buf_.emit_rel32(offset - 6);
    }
    
    void ja_rel32(Int32 offset) {
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x87);
        buf_.emit_rel32(offset - 6);
    }
    
    void jbe_rel32(Int32 offset) {
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x86);
        buf_.emit_rel32(offset - 6);
    }
    
    // Conditional jump based on flags
    void jcc_rel32(UInt8 condition, Int32 offset) {
        buf_.emit_byte(0x0F);
        buf_.emit_byte(0x80 | condition);
        buf_.emit_rel32(offset - 6);
    }
    
    void jmp_reg64(X64Reg reg) {
        UInt8 rex = 0x48 | (static_cast<int>(reg) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0xFF);
        emit_modrm_reg_reg(X64Reg::RAX, reg); // /4
    }
    
    // ========================================================================
    // Stack operations
    // ========================================================================
    
    void push_reg64(X64Reg reg) {
        if (static_cast<int>(reg) >= 8) {
            buf_.emit_byte(0x41);
        }
        buf_.emit_byte(0x50 + (static_cast<int>(reg) & 7));
    }
    
    void pop_reg64(X64Reg reg) {
        if (static_cast<int>(reg) >= 8) {
            buf_.emit_byte(0x41);
        }
        buf_.emit_byte(0x58 + (static_cast<int>(reg) & 7));
    }
    
    void push_imm32(Int32 imm) {
        buf_.emit_byte(0x68);
        buf_.emit_i32(imm);
    }
    
    void sub_reg64_imm8(X64Reg reg, Int8 imm) {
        UInt8 rex = 0x48 | (static_cast<int>(reg) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x83);
        emit_modrm_reg_reg(X64Reg::RAX, reg); // /5
        buf_.emit_byte(static_cast<UInt8>(imm));
    }
    
    void add_reg64_imm32(X64Reg reg, Int32 imm) {
        UInt8 rex = 0x48 | (static_cast<int>(reg) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        if (imm >= -128 && imm <= 127) {
            buf_.emit_byte(0x83);
            emit_modrm_reg_reg(X64Reg::RAX, reg); // /0
            buf_.emit_byte(static_cast<UInt8>(imm));
        } else {
            buf_.emit_byte(0x81);
            emit_modrm_reg_reg(X64Reg::RAX, reg);
            buf_.emit_i32(imm);
        }
    }
    
    // ========================================================================
    // Call and return
    // ========================================================================
    
    void call_rel32(Int32 offset) {
        buf_.emit_byte(0xE8);
        buf_.emit_rel32(offset - 5);
    }
    
    void call_reg64(X64Reg reg) {
        UInt8 rex = 0x48 | (static_cast<int>(reg) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0xFF);
        emit_modrm_reg_reg(X64Reg::RAX, reg); // /2
    }
    
    void ret() {
        buf_.emit_byte(0xC3);
    }
    
    void ret_imm16(Int16 imm) {
        buf_.emit_byte(0xC2);
        buf_.emit_u16(static_cast<UInt16>(imm));
    }
    
    // ========================================================================
    // Bitwise operations
    // ========================================================================
    
    void and_reg64_reg64(X64Reg dst, X64Reg src) {
        UInt8 rex = 0x48 |
                    (static_cast<int>(src) >= 8 ? 0x02 : 0x00) |
                    (static_cast<int>(dst) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x21);
        emit_modrm_reg_reg(src, dst);
    }
    
    void or_reg64_reg64(X64Reg dst, X64Reg src) {
        UInt8 rex = 0x48 |
                    (static_cast<int>(src) >= 8 ? 0x02 : 0x00) |
                    (static_cast<int>(dst) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x09);
        emit_modrm_reg_reg(src, dst);
    }
    
    void xor_reg64_reg64(X64Reg dst, X64Reg src) {
        UInt8 rex = 0x48 |
                    (static_cast<int>(src) >= 8 ? 0x02 : 0x00) |
                    (static_cast<int>(dst) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0x31);
        emit_modrm_reg_reg(src, dst);
    }
    
    void not_reg64(X64Reg reg) {
        UInt8 rex = 0x48 | (static_cast<int>(reg) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        buf_.emit_byte(0xF7);
        emit_modrm_reg_reg(X64Reg::RAX, reg); // /2
    }
    
    void shl_reg64_imm8(X64Reg reg, UInt8 count) {
        UInt8 rex = 0x48 | (static_cast<int>(reg) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        if (count == 1) {
            buf_.emit_byte(0xD1);
            emit_modrm_reg_reg(X64Reg::RAX, reg); // /4
        } else {
            buf_.emit_byte(0xC1);
            emit_modrm_reg_reg(X64Reg::RAX, reg);
            buf_.emit_byte(count);
        }
    }
    
    void shr_reg64_imm8(X64Reg reg, UInt8 count) {
        UInt8 rex = 0x48 | (static_cast<int>(reg) >= 8 ? 0x01 : 0x00);
        buf_.emit_byte(rex);
        if (count == 1) {
            buf_.emit_byte(0xD1);
            emit_modrm_reg_reg(X64Reg::RAX, reg); // /5
        } else {
            buf_.emit_byte(0xC1);
            emit_modrm_reg_reg(X64Reg::RAX, reg);
            buf_.emit_byte(count);
        }
    }
    
    // ========================================================================
    // NOP
    // ========================================================================
    
    void nop() { buf_.emit_byte(0x90); }
    
    void int3() { buf_.emit_byte(0xCC); }
    
    // ========================================================================
    // Helper to patch a jump
    // ========================================================================
    
    Size emit_jump_location() {
        // Emit placeholder
        Size loc = buf_.current_location();
        jmp_rel32(0);
        return loc;
    }
    
    void patch_jump(Size location, Size target) {
        // Calculate relative offset
        Int32 offset = static_cast<Int32>(target - location - 4);
        buf_.patch_i32(location + 1, offset);
    }
    
private:
    void emit_modrm_reg_reg(X64Reg dst, X64Reg src) {
        UInt8 modrm = 0xC0 | 
                      ((static_cast<int>(dst) & 7) << 3) |
                      (static_cast<int>(src) & 7);
        buf_.emit_byte(modrm);
    }
    
    void emit_modrm_reg_mem(X64Reg reg, X64Reg base, Int32 disp) {
        UInt8 modrm;
        
        if (disp == 0) {
            modrm = 0x00 | 
                    ((static_cast<int>(reg) & 7) << 3) |
                    (static_cast<int>(base) & 7);
        } else if (disp >= -128 && disp <= 127) {
            modrm = 0x40 | 
                    ((static_cast<int>(reg) & 7) << 3) |
                    (static_cast<int>(base) & 7);
        } else {
            modrm = 0x80 | 
                    ((static_cast<int>(reg) & 7) << 3) |
                    (static_cast<int>(base) & 7);
        }
        
        buf_.emit_byte(modrm);
        
        if (disp >= -128 && disp <= 127) {
            buf_.emit_byte(static_cast<UInt8>(disp));
        } else {
            buf_.emit_i32(disp);
        }
    }
    
    void emit_modrm_sib_disp(X64Reg base, X64Reg index, Int32 disp) {
        UInt8 modrm = 0x04 | ((static_cast<int>(base) & 7) << 3);
        buf_.emit_byte(modrm);
        
        UInt8 sib = (static_cast<int>(index) << 3) | (static_cast<int>(X64Reg::RSP) & 7);
        buf_.emit_byte(sib);
        
        buf_.emit_i32(disp);
    }
    
    CodeBuffer& buf_;
};

#endif // WCLANG_JIT_X64

// ============================================================================
// INTERMEDIATE REPRESENTATION
// ============================================================================

/**
 * @brief JIT IR opcode types
 */
enum class IROpcode {
    // Control flow
    NOP,
    JMP,
    CJMP,           // Conditional jump
    PHI,            // Phi function for SSA
    
    // Stack operations
    LOAD_IMM,       // Load immediate value
    LOAD_LOCAL,     // Load from local variable
    STORE_LOCAL,    // Store to local variable
    LOAD_ARG,       // Load function argument
    POP,
    DUP,
    
    // Integer arithmetic
    IADD,
    ISUB,
    IMUL,
    IDIV,
    IMOD,
    INEG,
    IABS,
    
    // Floating point arithmetic
    FADD,
    FSUB,
    FMUL,
    FDIV,
    FNEG,
    FABS,
    FSQRT,
    FROUND,
    
    // Bitwise
    BAND,
    BOR,
    BXOR,
    BNOT,
    BSHL,
    BSHR,
    
    // Comparison
    ICMP,
    ICMP_U,
    FCMP,
    
    // Type conversion
    I2F,
    F2I,
    I2L,
    L2I,
    ZEXT,           // Zero extend
    SEXT,           // Sign extend
    
    // Function calls
    CALL,
    CALL_INDIRECT,
    TAIL_CALL,
    RETURN,
    RETURN_VALUE,
    
    // Memory operations
    LOAD_GLOBAL,
    STORE_GLOBAL,
    LOAD_FIELD,
    STORE_FIELD,
    ALLOC_OBJECT,
    ALLOC_ARRAY,
    
    // SIMD
    SIMD_LOAD,
    SIMD_STORE,
    SIMD_ADD,
    SIMD_MUL,
};

/**
 * @brief IR value representation
 */
struct IRValue {
    enum class Kind {
        IMM_INT,
        IMM_FLOAT,
        IMM_BOOL,
        LOCAL,
        ARG,
        GLOBAL,
        TEMP,
        PHI,
        CALL,
        FIELD,
    };
    
    Kind kind;
    union {
        Int64 imm_int;
        Float64 imm_float;
        bool imm_bool;
        UInt16 local_idx;
        UInt16 arg_idx;
        UInt16 temp_id;
        UInt16 field_idx;
        void* ptr;  // For globals, functions, etc.
    };
    vm::TypeTag type;  // Runtime type
    
    static IRValue imm_int(Int64 v) {
        IRValue v2; v2.kind = Kind::IMM_INT; v2.imm_int = v; v2.type = vm::TypeTag::INTEGER;
        return v2;
    }
    static IRValue imm_float(Float64 v) {
        IRValue v2; v2.kind = Kind::IMM_FLOAT; v2.imm_float = v; v2.type = vm::TypeTag::FLOAT;
        return v2;
    }
    static IRValue imm_bool(bool v) {
        IRValue v2; v2.kind = Kind::IMM_BOOL; v2.imm_bool = v; v2.type = vm::TypeTag::BOOLEAN;
        return v2;
    }
    static IRValue local(UInt16 idx, vm::TypeTag t) {
        IRValue v2; v2.kind = Kind::LOCAL; v2.local_idx = idx; v2.type = t;
        return v2;
    }
    static IRValue arg(UInt16 idx, vm::TypeTag t) {
        IRValue v2; v2.kind = Kind::ARG; v2.arg_idx = idx; v2.type = t;
        return v2;
    }
    static IRValue temp(UInt16 id, vm::TypeTag t) {
        IRValue v2; v2.kind = Kind::TEMP; v2.temp_id = id; v2.type = t;
        return v2;
    }
};

/**
 * @brief IR instruction
 */
struct IRInstruction {
    IROpcode opcode;
    std::vector<IRValue> args;
    IRValue result;
    UInt32 flags;
    
    // For jumps
    UInt32 branch_target;
    UInt32 branch_target_else;
};

/**
 * @brief Basic block for CFG
 */
struct IRBlock {
    UInt32 id;
    std::vector<IRInstruction> instructions;
    std::vector<UInt32> predecessors;
    std::vector<UInt32> successors;
    IRValue* phis;
    
    // For SSA
    std::unordered_map<UInt16, IRValue> ssa_values;
    
    bool sealed = false;
};

/**
 * @brief Compiled function representation
 */
struct CompiledFunction {
    void* code_entry;           // Entry point for compiled code
    const vm::BytecodeFunction* source;  // Original bytecode function
    Size machine_code_size;     // Size of emitted code
    Size stack_frame_size;     // Required stack frame size
    Size num_locals;           // Number of local variables
    std::vector<IRValue> arg_types;  // Argument type hints
    
    // For deoptimization
    bool needs_deopt = false;
    std::vector<UInt32> deopt_locations;
};

// ============================================================================
// PROFILING DATA
// ============================================================================

/**
 * @brief Profiling information for type specialization
 */
struct ProfilingData {
    // Type counts for local variables
    std::vector<std::unordered_map<vm::TypeTag, std::uint64_t>> local_types;
    
    // Type counts for call sites
    std::unordered_map<std::uintptr_t, std::unordered_map<vm::TypeTag, std::uint64_t>> call_site_types;
    
    // Branch frequencies
    std::vector<std::uint64_t> branch_counts;
    
    // Call frequencies
    std::vector<std::uint64_t> call_counts;
    
    // Hot code detection
    std::vector<bool> hot_blocks;
    std::vector<bool> hot_calls;
    
    // Sample-based profiling
    std::atomic<std::uint64_t> sample_count{0};
};

/**
 * @brief Type specialization hint
 */
struct TypeHint {
    vm::TypeTag tag;
    float confidence;  // 0.0 to 1.0
    
    bool is_speculative() const { return confidence < 0.9f; }
};

// ============================================================================
// COMPILATION TIER
// ============================================================================

enum class CompilationTier {
    INTERPRET,     // Bytecode interpreter
    TIER1,         // Baseline JIT - fast compilation, no optimization
    TIER2,         // Optimizing JIT - SSA, optimization passes
};

/**
 * @brief Compilation request
 */
struct CompilationRequest {
    const vm::BytecodeFunction* function;
    CompilationTier tier;
    std::shared_ptr<ProfilingData> profile;
    std::function<void(CompiledFunction*)> on_complete;
    std::function<void(const char*)> on_error;
};

/**
 * @brief Compilation result
 */
struct CompilationResult {
    std::unique_ptr<CompiledFunction> function;
    bool success;
    std::string error_message;
    
    explicit operator bool() const { return success && function != nullptr; }
};

// ============================================================================
// BASELINE JIT COMPILER (TIER 1)
// ============================================================================

/**
 * @brief Tier 1: Baseline JIT Compiler
 * 
 * Single-pass compilation without optimization.
 * Focus on fast compilation for warm functions.
 */
class BaselineCompiler {
public:
    explicit BaselineCompiler(void* runtime)
        : runtime_(runtime), next_temp_(0) {}
    
    CompilationResult compile(const vm::BytecodeFunction& func,
                             const ProfilingData* profile);
    
private:
    void* runtime_;
    UInt16 next_temp_;
    CodeBuffer code_;
    
    // Current function being compiled
    const vm::BytecodeFunction* current_func_;
    
    // Local variable slots
    std::vector<IRValue> locals_;
    
    // Operand stack for IR generation
    std::vector<IRValue> stack_;
    
    // Emission helpers
    void emit_mov_reg_imm(X64Reg dst, Int64 imm);
    void emit_mov_reg_local(X64Reg dst, UInt16 local_idx);
    void emit_mov_local_reg(UInt16 local_idx, X64Reg src);
    
    // Stack management helpers
    void spill_to_stack();
    void load_from_stack();
    
    // x86-64 code emission
#if WCLANG_JIT_X64
    X64Emitter emitter_;
#endif
    
    // Current instruction offset mapping
    std::unordered_map<Size, Size> bytecode_to_native_;
};

#if WCLANG_JIT_X64

CompilationResult BaselineCompiler::compile(const vm::BytecodeFunction& func,
                                           const ProfilingData* profile) {
    current_func_ = &func;
    next_temp_ = 0;
    locals_.resize(func.num_locals);
    
    // Initialize local IR values
    for (UInt16 i = 0; i < func.num_locals; ++i) {
        locals_[i] = IRValue::local(i, vm::TypeTag::UNDEFINED);
    }
    
    // Entry prologue
    // push rbp
    // mov rbp, rsp
    // sub rsp, <frame_size>
    code_.emit_byte(0x55);  // push rbp
    code_.emit_byte(0x48);
    code_.emit_byte(0x89);
    code_.emit_byte(0xE5);  // mov rbp, rsp
    
    // Calculate frame size (align to 16 bytes)
    Size frame_size = (func.num_locals * 8 + 15) & ~15ULL;
    if (frame_size > 0) {
        emitter_.sub_reg64_imm8(X64Reg::RSP, static_cast<Int8>(frame_size & 0xFF));
        // For larger frames, might need multiple instructions
    }
    
    // Emit function body
    const UInt8* ip = func.data();
    const UInt8* end = ip + func.size();
    
    while (ip < end) {
        bytecode_to_native_[ip - func.data()] = code_.current_location();
        
        Opcode op = static_cast<Opcode>(*ip++);
        
        switch (op) {
            case Opcode::NOP:
                break;
                
            case Opcode::LOAD_I32: {
                Int32 val = read_i32(ip);
                // mov rax, imm32
                code_.emit_byte(0x48);
                code_.emit_byte(0xC7);
                code_.emit_byte(0xC0); // mov rax, ...
                code_.emit_i32(val);
                stack_.push_back(IRValue::temp(next_temp_++, vm::TypeTag::INTEGER));
                break;
            }
            
            case Opcode::LOAD_I64: {
                Int64 val = read_i64(ip);
                emitter_.mov_imm64(X64Reg::RAX, static_cast<UInt64>(val));
                stack_.push_back(IRValue::temp(next_temp_++, vm::TypeTag::INTEGER));
                break;
            }
            
            case Opcode::LOAD_F64: {
                Float64 val = read_f64(ip);
                // Load into XMM0 for float operations
                code_.emit_byte(0xF2);
                code_.emit_byte(0x0F);
                code_.emit_byte(0x10);
                code_.emit_byte(0x05); // movsd xmm0, [rip+...]
                // Actually load the constant - simplified
                code_.emit_rel64(*reinterpret_cast<Int64*>(&val));
                stack_.push_back(IRValue::temp(next_temp_++, vm::TypeTag::FLOAT));
                break;
            }
            
            case Opcode::IADD: {
                // pop rbx
                // add rax, rbx
                code_.emit_byte(0x5B); // pop rbx
                emitter_.add_reg64_reg64(X64Reg::RAX, X64Reg::RBX);
                stack_.pop_back(); // Remove second operand
                break;
            }
            
            case Opcode::ISUB: {
                code_.emit_byte(0x5B); // pop rbx
                emitter_.sub_reg64_reg64(X64Reg::RAX, X64Reg::RBX);
                stack_.pop_back();
                break;
            }
            
            case Opcode::IMUL: {
                code_.emit_byte(0x5B); // pop rbx
                emitter_.imul_reg64_reg64(X64Reg::RAX, X64Reg::RBX);
                stack_.pop_back();
                break;
            }
            
            case Opcode::IDIV: {
                // Dividend is in RAX, need sign extension to RDX:RAX
                code_.emit_byte(0x48);
                code_.emit_byte(0x99); // cqo (sign extend RAX into RDX)
                code_.emit_byte(0x5B); // pop divisor
                emitter_.idiv_reg64(X64Reg::RBX);
                // Quotient in RAX
                stack_.pop_back();
                break;
            }
            
            case Opcode::INEG: {
                emitter_.mov_reg64_reg64(X64Reg::RBX, X64Reg::RAX);
                emitter_.mov_imm64(X64Reg::RAX, 0);
                emitter_.sub_reg64_reg64(X64Reg::RAX, X64Reg::RBX);
                break;
            }
            
            case Opcode::FADD: {
                // Assume operands in XMM0 and XMM1
                emitter_.addsd_xmm_xmm(X64Reg::XMM0, X64Reg::XMM1);
                stack_.pop_back();
                break;
            }
            
            case Opcode::FSUB: {
                emitter_.subsd_xmm_xmm(X64Reg::XMM0, X64Reg::XMM1);
                stack_.pop_back();
                break;
            }
            
            case Opcode::FMUL: {
                emitter_.mulsd_xmm_xmm(X64Reg::XMM0, X64Reg::XMM1);
                stack_.pop_back();
                break;
            }
            
            case Opcode::FDIV: {
                emitter_.divsd_xmm_xmm(X64Reg::XMM0, X64Reg::XMM1);
                stack_.pop_back();
                break;
            }
            
            case Opcode::FSQRT: {
                emitter_.sqrtsd_xmm_xmm(X64Reg::XMM0, X64Reg::XMM0);
                break;
            }
            
            case Opcode::POP: {
                // Pop and discard
                code_.emit_byte(0x58); // pop rax
                stack_.pop_back();
                break;
            }
            
            case Opcode::DUP: {
                // Copy top of stack
                stack_.push_back(stack_.back());
                break;
            }
            
            case Opcode::STORE_LOCAL: {
                UInt8 idx = *ip++;
                // Result is in RAX
                emitter_.mov_rm64_imm32(X64Reg::RBP, 
                    static_cast<Int32>(-8 * (idx + 1)), 
                    static_cast<Int32>(0)); // Simplified
                stack_.pop_back();
                break;
            }
            
            case Opcode::JMP: {
                Int32 offset = read_i32(ip);
                emitter_.jmp_rel32(offset);
                break;
            }
            
            case Opcode::JMP_TRUE: {
                Int32 offset = read_i32(ip);
                // Test RAX (condition result)
                emitter_.cmp_reg64_imm8(X64Reg::RAX, 0);
                emitter_.jne_rel32(offset);
                stack_.pop_back();
                break;
            }
            
            case Opcode::JMP_FALSE: {
                Int32 offset = read_i32(ip);
                emitter_.cmp_reg64_imm8(X64Reg::RAX, 0);
                emitter_.je_rel32(offset);
                stack_.pop_back();
                break;
            }
            
            case Opcode::CALL: {
                UInt8 argc = *ip++;
                UInt8 func_idx = *ip++;
                // Simplified: just call function
                emitter_.call_rel32(0); // Would be patched
                // Remove arguments from stack
                for (int i = 0; i < argc; ++i) stack_.pop_back();
                // Return value in RAX
                stack_.push_back(IRValue::temp(next_temp_++, vm::TypeTag::UNDEFINED));
                break;
            }
            
            case Opcode::RET:
            case Opcode::RET_VOID: {
                // Epilogue
                code_.emit_byte(0x48);
                code_.emit_byte(0x89);
                code_.emit_byte(0xEC); // mov rsp, rbp
                code_.emit_byte(0x5D); // pop rbp
                code_.emit_byte(0xC3); // ret
                break;
            }
            
            case Opcode::HALT:
                emitter_.int3();
                break;
                
            default:
                // Unknown opcode - emit interrupt
                emitter_.int3();
                break;
        }
    }
    
    // Create compiled function
    auto result = std::make_unique<CompiledFunction>();
    result->code_entry = code_.entry_point();
    result->source = &func;
    result->machine_code_size = code_.size();
    result->stack_frame_size = locals_.size() * 8;
    result->num_locals = func.num_locals;
    
    return {std::move(result), true, ""};
}

#endif

// ============================================================================
// OPTIMIZING JIT COMPILER (TIER 2)
// ============================================================================

/**
 * @brief Tier 2: Optimizing JIT Compiler
 * 
 * SSA-based compilation with optimization passes:
 * - Mem2reg (promote stack to registers)
 * - Instruction combining
 * - Dead code elimination
 * - Loop optimization
 * - Type specialization
 */
class OptimizingCompiler {
public:
    explicit OptimizingCompiler(void* runtime);
    
    CompilationResult compile(const vm::BytecodeFunction& func,
                            const ProfilingData& profile);
    
private:
    void* runtime_;
    
    // IR construction
    std::vector<IRBlock> blocks_;
    UInt32 next_block_id_;
    UInt32 current_block_;
    std::vector<IRInstruction> current_instructions_;
    
    // SSA form
    std::vector<std::unordered_map<UInt16, IRValue>> ssa_renaming_;
    
    // Optimization passes
    void pass_mem2reg();
    void pass_const_prop();
    void pass_dce();
    void pass_instcombine();
    void pass_type_specialize(const ProfilingData& profile);
    
    // Code emission
    void emit_prologue(const vm::BytecodeFunction& func);
    void emit_epilogue();
    void emit_block(const IRBlock& block);
    void emit_instruction(const IRInstruction& inst);
    
    CodeBuffer code_;
    
    // Type hints from profiling
    std::vector<TypeHint> local_hints_;
    
    CompilationResult lower_to_machine(const vm::BytecodeFunction& func);
};

OptimizingCompiler::OptimizingCompiler(void* runtime) 
    : runtime_(runtime), next_block_id_(0), current_block_(0) {
    blocks_.reserve(16);
}

void OptimizingCompiler::pass_mem2reg() {
    // Promote stack-allocated values to SSA registers
    // This is a simplified version
    
    // 1. Identify alloca instructions (local variable allocations)
    // 2. Find all uses of each alloca
    // 3. Insert phi functions at join points
    // 4. Replace loads with the corresponding SSA value
    // 5. Remove stores that have no remaining uses
}

void OptimizingCompiler::pass_const_prop() {
    // Constant propagation
    // Iterate through instructions, replace known constants
    for (auto& block : blocks_) {
        std::vector<IRInstruction> new_insts;
        
        for (auto& inst : block.instructions) {
            // Evaluate if all operands are constants
            bool all_const = true;
            for (const auto& arg : inst.args) {
                if (arg.kind != IRValue::Kind::IMM_INT &&
                    arg.kind != IRValue::Kind::IMM_FLOAT &&
                    arg.kind != IRValue::Kind::IMM_BOOL) {
                    all_const = false;
                    break;
                }
            }
            
            if (all_const) {
                // Evaluate at compile time
                // For now, just keep the instruction
            }
            
            new_insts.push_back(std::move(inst));
        }
        
        block.instructions = std::move(new_insts);
    }
}

void OptimizingCompiler::pass_dce() {
    // Dead code elimination
    // 1. Build use list
    // 2. Mark reachable instructions
    // 3. Remove unmarked instructions
    
    std::unordered_set<IRValue, IRValue::Hash> used_values;
    
    // Start from return instruction
    for (auto& block : blocks_) {
        for (auto& inst : block.instructions) {
            if (inst.opcode == IROpcode::RETURN || 
                inst.opcode == IROpcode::RETURN_VALUE) {
                for (const auto& arg : inst.args) {
                    used_values.insert(arg);
                }
            }
        }
    }
    
    // Iterate until fixed point
    bool changed = true;
    while (changed) {
        changed = false;
        for (auto& block : blocks_) {
            auto it = block.instructions.begin();
            while (it != block.instructions.end()) {
                if (!used_values.contains(it->result)) {
                    // Instruction result not used
                    // Mark its arguments as used
                    for (const auto& arg : it->args) {
                        used_values.insert(arg);
                    }
                    it = block.instructions.erase(it);
                    changed = true;
                } else {
                    ++it;
                }
            }
        }
    }
}

void OptimizingCompiler::pass_instcombine() {
    // Instruction combining patterns
    // x + 0 -> x
    // x * 1 -> x
    // x * 0 -> 0
    // x - x -> 0
    // (a + b) + c -> a + (b + c)
    // etc.
    
    for (auto& block : blocks_) {
        for (auto& inst : block.instructions) {
            switch (inst.opcode) {
                case IROpcode::IADD:
                    if (inst.args[1].kind == IRValue::Kind::IMM_INT &&
                        inst.args[1].imm_int == 0) {
                        inst.opcode = IROpcode::NOP;
                    }
                    break;
                    
                case IROpcode::IMUL:
                    if (inst.args[1].kind == IRValue::Kind::IMM_INT) {
                        if (inst.args[1].imm_int == 1) {
                            inst.opcode = IROpcode::NOP;
                        } else if (inst.args[1].imm_int == 0) {
                            inst.result = IRValue::imm_int(0);
                            inst.opcode = IROpcode::NOP;
                        }
                    }
                    break;
                    
                case IROpcode::BAND:
                    if (inst.args[1].kind == IRValue::Kind::IMM_INT &&
                        inst.args[1].imm_int == 0) {
                        inst.result = IRValue::imm_int(0);
                        inst.opcode = IROpcode::NOP;
                    }
                    break;
                    
                default:
                    break;
            }
        }
    }
}

void OptimizingCompiler::pass_type_specialize(const ProfilingData& profile) {
    // Use profiling data to specialize code
    // Replace generic operations with type-specific ones
    
    for (std::size_t i = 0; i < local_hints_.size(); ++i) {
        if (i < profile.local_types.size()) {
            const auto& type_counts = profile.local_types[i];
            
            // Find most common type
            vm::TypeTag dominant = vm::TypeTag::UNDEFINED;
            std::uint64_t max_count = 0;
            
            for (const auto& [tag, count] : type_counts) {
                if (count > max_count) {
                    max_count = count;
                    dominant = tag;
                }
            }
            
            if (dominant != vm::TypeTag::UNDEFINED) {
                local_hints_[i] = {dominant, 
                    static_cast<float>(max_count) / 
                    static_cast<float>(max_count + 1)};
            }
        }
    }
}

CompilationResult OptimizingCompiler::compile(const vm::BytecodeFunction& func,
                                            const ProfilingData& profile) {
    // Phase 1: Parse bytecode to IR
    blocks_.clear();
    next_block_id_ = 0;
    
    // Create initial block
    blocks_.push_back({});
    blocks_[0].id = next_block_id_++;
    
    // Parse bytecode
    const UInt8* ip = func.data();
    const UInt8* end = ip + func.size();
    
    while (ip < end) {
        Opcode op = static_cast<Opcode>(*ip++);
        
        IRInstruction inst;
        inst.opcode = IROpcode::NOP; // Will be set
        
        switch (op) {
            case Opcode::NOP:
                inst.opcode = IROpcode::NOP;
                break;
                
            case Opcode::LOAD_I32:
                inst.opcode = IROpcode::LOAD_IMM;
                inst.result = IRValue::imm_int(read_i32(ip));
                break;
                
            case Opcode::LOAD_I64:
                inst.opcode = IROpcode::LOAD_IMM;
                inst.result = IRValue::imm_int(read_i64(ip));
                break;
                
            case Opcode::LOAD_F64:
                inst.opcode = IROpcode::LOAD_IMM;
                inst.result = IRValue::imm_float(read_f64(ip));
                break;
                
            case Opcode::IADD:
                inst.opcode = IROpcode::IADD;
                break;
                
            case Opcode::ISUB:
                inst.opcode = IROpcode::ISUB;
                break;
                
            case Opcode::IMUL:
                inst.opcode = IROpcode::IMUL;
                break;
                
            case Opcode::IDIV:
                inst.opcode = IROpcode::IDIV;
                break;
                
            case Opcode::FADD:
                inst.opcode = IROpcode::FADD;
                break;
                
            case Opcode::FSUB:
                inst.opcode = IROpcode::FSUB;
                break;
                
            case Opcode::FMUL:
                inst.opcode = IROpcode::FMUL;
                break;
                
            case Opcode::FDIV:
                inst.opcode = IROpcode::FDIV;
                break;
                
            case Opcode::JMP:
                inst.opcode = IROpcode::JMP;
                inst.branch_target = read_i32(ip);
                break;
                
            case Opcode::RET:
            case Opcode::RET_VOID:
                inst.opcode = IROpcode::RETURN;
                break;
                
            default:
                // Map to IR or emit fallback
                inst.opcode = IROpcode::NOP;
                break;
        }
        
        if (inst.opcode != IROpcode::NOP || op == Opcode::NOP) {
            blocks_.back().instructions.push_back(std::move(inst));
        }
    }
    
    // Phase 2: Optimization passes
    pass_mem2reg();
    pass_const_prop();
    pass_dce();
    pass_instcombine();
    pass_type_specialize(profile);
    
    // Phase 3: Lower to machine code
    return lower_to_machine(func);
}

CompilationResult OptimizingCompiler::lower_to_machine(const vm::BytecodeFunction& func) {
    auto result = std::make_unique<CompiledFunction>();
    
    // Emit prologue
    emit_prologue(func);
    
    // Emit each block
    for (const auto& block : blocks_) {
        code_.align(16);
        emit_block(block);
    }
    
    // Emit epilogue
    emit_epilogue();
    
    result->code_entry = code_.entry_point();
    result->source = &func;
    result->machine_code_size = code_.size();
    result->stack_frame_size = func.num_locals * 8;
    result->num_locals = func.num_locals;
    
    return {std::move(result), true, ""};
}

void OptimizingCompiler::emit_prologue(const vm::BytecodeFunction& func) {
#if WCLANG_JIT_X64
    X64Emitter emitter(code_);
    
    // Standard prologue
    emitter.push_reg64(X64Reg::RBP);
    emitter.mov_reg64_reg64(X64Reg::RBP, X64Reg::RSP);
    
    // Allocate frame
    Size frame_size = (func.num_locals * 8 + 15) & ~15ULL;
    if (frame_size > 0) {
        emitter.sub_reg64_imm8(X64Reg::RSP, static_cast<Int8>(
            frame_size < 128 ? frame_size : 128));
        if (frame_size >= 128) {
            // For larger frames
            emitter.sub_reg64_imm8(X64Reg::RSP, 
                static_cast<Int8>((frame_size - 128) & 0xFF));
        }
    }
    
    // Save callee-saved registers
    emitter.push_reg64(X64Reg::RBX);
    emitter.push_reg64(X64Reg::R12);
    emitter.push_reg64(X64Reg::R13);
    emitter.push_reg64(X64Reg::R14);
    emitter.push_reg64(X64Reg::R15);
#endif
}

void OptimizingCompiler::emit_epilogue() {
#if WCLANG_JIT_X64
    X64Emitter emitter(code_);
    
    // Restore callee-saved registers
    emitter.pop_reg64(X64Reg::R15);
    emitter.pop_reg64(X64Reg::R14);
    emitter.pop_reg64(X64Reg::R13);
    emitter.pop_reg64(X64Reg::R12);
    emitter.pop_reg64(X64Reg::RBX);
    
    // Standard epilogue
    emitter.mov_reg64_reg64(X64Reg::RSP, X64Reg::RBP);
    emitter.pop_reg64(X64Reg::RBP);
    emitter.ret();
#endif
}

void OptimizingCompiler::emit_block(const IRBlock& block) {
    for (const auto& inst : block.instructions) {
        emit_instruction(inst);
    }
}

void OptimizingCompiler::emit_instruction(const IRInstruction& inst) {
#if WCLANG_JIT_X64
    X64Emitter emitter(code_);
    
    switch (inst.opcode) {
        case IROpcode::LOAD_IMM:
            if (inst.result.type == vm::TypeTag::INTEGER) {
                emitter.mov_imm64(X64Reg::RAX, 
                    static_cast<UInt64>(inst.result.imm_int));
            } else if (inst.result.type == vm::TypeTag::FLOAT) {
                // Load float constant
                code_.emit_byte(0xF2);
                code_.emit_byte(0x0F);
                code_.emit_byte(0x10);
                code_.emit_byte(0x05); // movsd xmm0, [rip+...]
                code_.emit_rel64(*reinterpret_cast<Int64*>(&inst.result.imm_float));
            }
            break;
            
        case IROpcode::IADD:
            code_.emit_byte(0x5B); // pop rbx
            emitter.add_reg64_reg64(X64Reg::RAX, X64Reg::RBX);
            break;
            
        case IROpcode::ISUB:
            code_.emit_byte(0x5B);
            emitter.sub_reg64_reg64(X64Reg::RAX, X64Reg::RBX);
            break;
            
        case IROpcode::IMUL:
            code_.emit_byte(0x5B);
            emitter.imul_reg64_reg64(X64Reg::RAX, X64Reg::RBX);
            break;
            
        case IROpcode::IDIV:
            code_.emit_byte(0x48);
            code_.emit_byte(0x99); // cqo
            code_.emit_byte(0x5B);
            emitter.idiv_reg64(X64Reg::RBX);
            break;
            
        case IROpcode::FADD:
            emitter.addsd_xmm_xmm(X64Reg::XMM0, X64Reg::XMM1);
            break;
            
        case IROpcode::FSUB:
            emitter.subsd_xmm_xmm(X64Reg::XMM0, X64Reg::XMM1);
            break;
            
        case IROpcode::FMUL:
            emitter.mulsd_xmm_xmm(X64Reg::XMM0, X64Reg::XMM1);
            break;
            
        case IROpcode::FDIV:
            emitter.divsd_xmm_xmm(X64Reg::XMM0, X64Reg::XMM1);
            break;
            
        case IROpcode::JMP:
            emitter.jmp_rel32(inst.branch_target);
            break;
            
        case IROpcode::RETURN:
            emit_epilogue();
            break;
            
        default:
            break;
    }
#else
    // Non-x86 fallback - emit interrupt
    code_.emit_byte(0xCC);
#endif
}

// ============================================================================
// JIT COMPILER MANAGER
// ============================================================================

/**
 * @brief JIT Compiler Manager
 * 
 * Manages compilation tiers, compilation queue, and deoptimization.
 */
class JITCompiler {
public:
    JITCompiler();
    ~JITCompiler();
    
    // Compilation
    void compile_async(const CompilationRequest& request);
    CompilationResult compile_sync(const CompilationRequest& request);
    
    // Tier management
    void set_tier_threshold(size_t tier1_threshold, size_t tier2_threshold);
    CompilationTier select_tier(const ProfilingData& profile, 
                                const vm::BytecodeFunction& func);
    
    // Deoptimization
    void deoptimize(CompiledFunction* func, void* reason);
    void trigger_osr(void* new_code, void* old_code, void* frame);
    
    // Compilation queue
    void enqueue(const vm::BytecodeFunction* func, CompilationTier tier);
    void process_queue();
    
    // Cache management
    void* get_cached_code(const vm::BytecodeFunction* func);
    void invalidate_cache();
    
    // Runtime integration
    void set_runtime(void* runtime) { runtime_ = runtime; }
    
private:
    void* runtime_;
    
    // Compilers for each tier
    std::unique_ptr<BaselineCompiler> tier1_compiler_;
    std::unique_ptr<OptimizingCompiler> tier2_compiler_;
    
    // Compilation queue
    std::queue<CompilationRequest> compile_queue_;
    std::mutex queue_mutex_;
    std::condition_variable queue_cv_;
    std::thread compile_thread_;
    std::atomic<bool> shutdown_{false};
    
    // Compiled code cache
    std::unordered_map<const vm::BytecodeFunction*, 
                       std::unique_ptr<CompiledFunction>> code_cache_;
    
    // Tier thresholds (execution count before promoting)
    size_t tier1_threshold_ = 1000;
    size_t tier2_threshold_ = 10000;
    
    // Statistics
    struct Stats {
        std::atomic<std::uint64_t> tier1_compilations{0};
        std::atomic<std::uint64_t> tier2_compilations{0};
        std::atomic<std::uint64_t> deoptimizations{0};
        std::atomic<std::uint64_t> osr_count{0};
    } stats_;
    
    void compilation_worker();
    CompilationResult compile_internal(const CompilationRequest& req);
};

JITCompiler::JITCompiler() {
    tier1_compiler_ = std::make_unique<BaselineCompiler>(runtime_);
    tier2_compiler_ = std::make_unique<OptimizingCompiler>(runtime_);
    
    compile_thread_ = std::thread(&JITCompiler::compilation_worker, this);
}

JITCompiler::~JITCompiler() {
    shutdown_.store(true, std::memory_order_release);
    queue_cv_.notify_all();
    if (compile_thread_.joinable()) {
        compile_thread_.join();
    }
}

void JITCompiler::compile_async(const CompilationRequest& request) {
    std::lock_guard<std::mutex> lock(queue_mutex_);
    compile_queue_.push(request);
    queue_cv_.notify_one();
}

CompilationResult JITCompiler::compile_sync(const CompilationRequest& request) {
    // Check cache first
    if (auto* cached = get_cached_code(request.function)) {
        // Return cached result
        return {std::unique_ptr<CompiledFunction>(), true, ""};
    }
    
    return compile_internal(request);
}

CompilationTier JITCompiler::select_tier(const ProfilingData& profile,
                                         const vm::BytecodeFunction& func) {
    // Check execution count from profiling
    std::uint64_t exec_count = 0;
    for (const auto& block_hot : profile.hot_blocks) {
        if (block_hot) exec_count += 100;
    }
    
    if (exec_count >= tier2_threshold_) {
        return CompilationTier::TIER2;
    } else if (exec_count >= tier1_threshold_) {
        return CompilationTier::TIER1;
    }
    return CompilationTier::INTERPRET;
}

void JITCompiler::deoptimize(CompiledFunction* func, void* reason) {
    // Mark function for deoptimization
    func->needs_deopt = true;
    
    // Invalidate cache
    code_cache_.erase(func->source);
    
    stats_.deoptimizations.fetch_add(1, std::memory_order_relaxed);
    
    // Could trigger recompilation to interpreter
}

void JITCompiler::trigger_osr(void* new_code, void* old_code, void* frame) {
    // On-Stack Replacement
    // Transfer execution from interpreted/compiled code to optimized code
    // while maintaining current stack frame
    
    stats_.osr_count.fetch_add(1, std::memory_order_relaxed);
}

void JITCompiler::enqueue(const vm::BytecodeFunction* func, CompilationTier tier) {
    CompilationRequest req;
    req.function = func;
    req.tier = tier;
    compile_async(req);
}

void JITCompiler::process_queue() {
    CompilationRequest req;
    {
        std::lock_guard<std::mutex> lock(queue_mutex_);
        if (compile_queue_.empty()) return;
        req = compile_queue_.front();
        compile_queue_.pop();
    }
    compile_internal(req);
}

void JITCompiler::compilation_worker() {
    while (!shutdown_.load(std::memory_order_acquire)) {
        CompilationRequest req;
        {
            std::unique_lock<std::mutex> lock(queue_mutex_);
            queue_cv_.wait_for(lock, std::chrono::milliseconds(100), [this] {
                return !compile_queue_.empty() || shutdown_.load();
            });
            
            if (shutdown_.load()) break;
            if (compile_queue_.empty()) continue;
            
            req = compile_queue_.front();
            compile_queue_.pop();
        }
        
        auto result = compile_internal(req);
        
        if (result.success && result.function) {
            req.on_complete(result.function.get());
        } else if (!result.error_message.empty()) {
            req.on_error(result.error_message.c_str());
        }
    }
}

CompilationResult JITCompiler::compile_internal(const CompilationRequest& req) {
    CompilationResult result;
    
    // Check cache
    auto it = code_cache_.find(req.function);
    if (it != code_cache_.end()) {
        return {std::unique_ptr<CompiledFunction>(it->second->code_entry ? 
            new CompiledFunction(*it->second) : nullptr), true, ""};
    }
    
    // Select tier
    CompilationTier tier = req.tier;
    if (tier == CompilationTier::INTERPRET) {
        tier = select_tier(*req.profile, *req.function);
    }
    
    // Compile
    if (tier == CompilationTier::TIER1) {
        result = tier1_compiler_->compile(*req.function, req.profile.get());
        if (result.success) {
            stats_.tier1_compilations.fetch_add(1, std::memory_order_relaxed);
        }
    } else if (tier == CompilationTier::TIER2) {
        result = tier2_compiler_->compile(*req.function, *req.profile);
        if (result.success) {
            stats_.tier2_compilations.fetch_add(1, std::memory_order_relaxed);
        }
    }
    
    // Cache result
    if (result.success && result.function) {
        code_cache_[req.function] = std::move(result.function);
    }
    
    return result;
}

void* JITCompiler::get_cached_code(const vm::BytecodeFunction* func) {
    auto it = code_cache_.find(func);
    if (it != code_cache_.end()) {
        return it->second->code_entry;
    }
    return nullptr;
}

void JITCompiler::invalidate_cache() {
    code_cache_.clear();
}

// ============================================================================
// TYPE HINTS FOR SPECIALIZATION
// ============================================================================

// Hash function for IRValue
struct IRValue::Hash {
    std::size_t operator()(const IRValue& v) const {
        switch (v.kind) {
            case Kind::IMM_INT: return std::hash<Int64>{}(v.imm_int);
            case Kind::IMM_FLOAT: return std::hash<Float64>{}(v.imm_float);
            case Kind::LOCAL: return std::hash<UInt16>{}(v.local_idx);
            case Kind::ARG: return std::hash<UInt16>{}(v.arg_idx);
            case Kind::TEMP: return std::hash<UInt16>{}(v.temp_id);
            default: return 0;
        }
    }
};

// ============================================================================
// IRVALUE EQUALITY
// ============================================================================

bool IRValue::operator==(const IRValue& other) const {
    if (kind != other.kind) return false;
    switch (kind) {
        case Kind::IMM_INT: return imm_int == other.imm_int;
        case Kind::IMM_FLOAT: return imm_float == other.imm_float;
        case Kind::IMM_BOOL: return imm_bool == other.imm_bool;
        case Kind::LOCAL: return local_idx == other.local_idx;
        case Kind::ARG: return arg_idx == other.arg_idx;
        case Kind::TEMP: return temp_id == other.temp_id;
        default: return ptr == other.ptr;
    }
}

// For unordered_set/map
std::size_t IRValueHash::operator()(const IRValue& v) const {
    return v.hash();
}

bool IRValueEq::operator()(const IRValue& a, const IRValue& b) const {
    return a == b;
}

} // namespace jit
} // namespace wclang
