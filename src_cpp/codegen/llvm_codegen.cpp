/**
 * @file llvm_codegen.cpp
 * @brief LLVM Code Generation for WClang
 * 
 * Implements:
 * - AST to LLVM IR translation
 * - Type mapping (WClang types to LLVM types)
 * - Function compilation
 * - Control flow lowering
 * - Basic optimization pipeline (mem2reg, instcombine, dce, loop-opt)
 * - JIT compilation with LLVM ORC
 * - ThinLTO support
 * 
 * @author WClang Team
 * @version 0.1.0
 */

#pragma once

#include "vm/core.hpp"
#include <llvm-c/Core.h>
#include <llvm-c/Analysis.h>
#include <llvm-c/ExecutionEngine.h>
#include <llvm-c/Target.h>
#include <llvm-c/Transforms/PassManagerBuilder.h>
#include <llvm-c/Transforms/Scalar.h>
#include <llvm-c/Transforms/IPO.h>
#include <llvm-c/Transforms/Utils/CloneFunction.h>

#include <memory>
#include <string>
#include <vector>
#include <unordered_map>
#include <functional>
#include <optional>

#if LLVM_VERSION_MAJOR >= 17
    #include <llvm/ExecutionEngine/Orc/ThreadSafeModule.h>
    #include <llvm/ExecutionEngine/Orc/ExecutionUtils.h>
    #include <llvm/ExecutionEngine/JITEventListener.h>
    using namespace llvm;
    using namespace llvm::orc;
#elif LLVM_VERSION_MAJOR >= 14
    #include <llvm/ExecutionEngine/Orc/Core.h>
    #include <llvm/ExecutionEngine/Orc/ExecutionUtils.h>
    #include <llvm/ExecutionEngine/JITEventListener.h>
    using namespace llvm;
    using namespace llvm::orc;
#else
    #include <llvm/ExecutionEngine/ExecutionEngine.h>
    #include <llvm/ExecutionEngine/SectionMemoryManager.h>
#endif

namespace wclang {
namespace codegen {

// ============================================================================
// FORWARD DECLARATIONS
// ============================================================================

class LLVMContext;
class LLVMModule;
class LLVMPassManager;

// ============================================================================
// WCLANG TYPE TO LLVM TYPE MAPPING
// ============================================================================

/**
 * @brief Type mapping from WClang types to LLVM types
 */
class TypeMapper {
public:
    explicit TypeMapper(LLVMContext& context);
    
    // Map WClang type to LLVM type
    LLVMTypeRef map_type(vm::TypeTag tag);
    LLVMTypeRef map_int_type(int bits);
    LLVMTypeRef map_float_type(int bits);
    LLVMTypeRef map_struct(const std::string& name, const std::vector<std::string>& fields);
    
    // Get size and alignment
    uint64_t get_size(LLVMTypeRef type);
    unsigned get_alignment(LLVMTypeRef type);
    
    // Common types
    LLVMTypeRef void_type() const { return LLVMVoidTypeInContext(context_); }
    LLVMTypeRef int1_type() const { return LLVMInt1TypeInContext(context_); }
    LLVMTypeRef int8_type() const { return LLVMInt8TypeInContext(context_); }
    LLVMTypeRef int16_type() const { return LLVMInt16TypeInContext(context_); }
    LLVMTypeRef int32_type() const { return LLVMInt32TypeInContext(context_); }
    LLVMTypeRef int64_type() const { return LLVMInt64TypeInContext(context_); }
    LLVMTypeRef float32_type() const { return LLVMFloatTypeInContext(context_); }
    LLVMTypeRef float64_type() const { return LLVMDoubleTypeInContext(context_); }
    LLVMTypeRef ptr_type() const { return LLVMPointerType(int8_type(), 0); }
    LLVMTypeRef value_type() const;  // WClang Value type
    
private:
    LLVMContextRef context_;
    std::unordered_map<vm::TypeTag, LLVMTypeRef> type_cache_;
};

// ============================================================================
// LLVM CONTEXT WRAPPER
// ============================================================================

/**
 * @brief Wrapper for LLVM context with RAII management
 */
class LLVMContext {
public:
    LLVMContext() : context_(LLVMContextCreate()) {}
    ~LLVMContext() { LLVMContextDispose(context_); }
    
    LLVMContextRef get() { return context_; }
    const LLVMContextRef get() const { return context_; }
    
    // Disable copying
    LLVMContext(const LLVMContext&) = delete;
    LLVMContext& operator=(const LLVMContext&) = delete;
    
private:
    LLVMContextRef context_;
};

// ============================================================================
// BASIC BLOCK WRAPPER
// ============================================================================

/**
 * @brief Wrapper for LLVM basic blocks
 */
class LLVMBasicBlock {
public:
    LLVMBasicBlock(LLVMValueRef block, const std::string& name = "")
        : block_(block), builder_(nullptr) {
        if (!name.empty()) {
            LLVMBasicBlockSetName(block_, name.c_str());
        }
    }
    
    LLVMBasicBlock(LLVMBasicBlockRef block, LLVMBasicBlockRef insert_before = nullptr)
        : block_(block), builder_(nullptr) {}
    
    LLVMValueRef get() { return block_; }
    const LLVMValueRef get() const { return block_; }
    
    operator LLVMBasicBlockRef() { return block_; }
    
    void set_insert_point() {
        if (builder_) {
            LLVMPositionBuilderAtEnd(builder_, block_);
        }
    }
    
    void set_builder(LLVMBuilderRef builder) { builder_ = builder; }
    
private:
    LLVMBasicBlockRef block_;
    LLVMBuilderRef builder_;
};

// ============================================================================
// IR BUILDER WRAPPER
// ============================================================================

/**
 * @brief Wrapper for LLVM IRBuilder with convenience methods
 */
class IRBuilder {
public:
    explicit IRBuilder(LLVMContextRef context) {
        builder_ = LLVMCreateBuilderInContext(context);
    }
    
    ~IRBuilder() {
        if (builder_) LLVMDisposeBuilder(builder_);
    }
    
    LLVMBuilderRef get() { return builder_; }
    
    // Position
    void position_at_end(LLVMBasicBlockRef block) {
        LLVMPositionBuilderAtEnd(builder_, block);
    }
    
    void position_before(LLVMValueRef instr) {
        LLVMPositionBuilderBefore(builder_, instr);
    }
    
    void clear_insertion_point() {
        LLVMClearInsertionPosition(builder_);
    }
    
    // Constants
    LLVMValueRef const_int(LLVMTypeRef type, uint64_t val, bool sign_extend = false) {
        return LLVMConstInt(type, val, sign_extend ? 1 : 0);
    }
    
    LLVMValueRef const_int_nz(LLVMTypeRef type, uint64_t val) {
        return LLVMConstInt(type, val, 0);
    }
    
    LLVMValueRef const_real(LLVMTypeRef type, double val) {
        return LLVMConstReal(type, val);
    }
    
    LLVMValueRef const_null(LLVMTypeRef type) {
        return LLVMConstNull(type);
    }
    
    LLVMValueRef const_string(const std::string& str, bool null_terminate = true) {
        return LLVMConstStringInContext(LLVMGetGlobalContext(), 
            str.c_str(), static_cast<unsigned>(str.size()),
            null_terminate ? 0 : 1);
    }
    
    LLVMValueRef const_array(LLVMTypeRef elem_type, LLVMValueRef* values, unsigned count) {
        return LLVMConstArray(elem_type, values, count);
    }
    
    // Terminators
    LLVMValueRef build_ret(LLVMValueRef val) {
        return LLVMBuildRet(builder_, val);
    }
    
    LLVMValueRef build_ret_void() {
        return LLVMBuildRetVoid(builder_);
    }
    
    LLVMValueRef build_br(LLVMBasicBlockRef dest) {
        return LLVMBuildBr(builder_, dest);
    }
    
    LLVMValueRef build_cond_br(LLVMValueRef cond, LLVMBasicBlockRef then_block,
                               LLVMBasicBlockRef else_block) {
        return LLVMBuildCondBr(builder_, cond, then_block, else_block);
    }
    
    LLVMValueRef build_switch(LLVMValueRef val, LLVMBasicBlockRef default_block,
                            unsigned num_cases) {
        return LLVMBuildSwitch(builder_, val, default_block, num_cases);
    }
    
    LLVMValueRef build_indirect_br(LLVMValueRef addr, unsigned num_dests) {
        return LLVMBuildIndirectBr(builder_, addr, num_dests);
    }
    
    LLVMValueRef build_invoke(LLVMValueRef fn, LLVMBasicBlockRef then_block,
                             LLVMBasicBlockRef catch_block, unsigned num_args,
                             LLVMValueRef* args) {
        return LLVMBuildInvoke2(builder_, fn, then_block, catch_block,
                               num_args, args);
    }
    
    LLVMValueRef build_resume(LLVMValueRef exn) {
        return LLVMBuildResume(builder_, exn);
    }
    
    // Binary operators
    LLVMValueRef build_add(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildAdd(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_nsw_add(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildNSWAdd(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_sub(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildSub(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_mul(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildMul(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_sdiv(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildSDiv(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_udiv(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildUDiv(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_srem(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildSRem(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_urem(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildURem(builder_, lhs, rhs, name.c_str());
    }
    
    // Floating point
    LLVMValueRef build_fadd(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildFAdd(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_fsub(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildFSub(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_fmul(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildFMul(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_fdiv(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildFDiv(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_frem(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildFRem(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_fneg(LLVMValueRef val, const std::string& name = "") {
        return LLVMBuildFNeg(builder_, val, name.c_str());
    }
    
    LLVMValueRef build_fabs(LLVMValueRef val, const std::string& name = "") {
        return LLVMBuildFAbs(builder_, val, name.c_str());
    }
    
    LLVMValueRef build_sqrt(LLVMValueRef val, const std::string& name = "") {
        return LLVMBuildSqrt(builder_, val, name.c_str());
    }
    
    // Bitwise
    LLVMValueRef build_and(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildAnd(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_or(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildOr(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_xor(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildXor(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_not(LLVMValueRef val, const std::string& name = "") {
        return LLVMBuildNot(builder_, val, name.c_str());
    }
    
    LLVMValueRef build_shl(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildShl(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_lshr(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildLShr(builder_, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_ashr(LLVMValueRef lhs, LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildAShr(builder_, lhs, rhs, name.c_str());
    }
    
    // Comparison
    LLVMValueRef build_icmp(LLVMIntPredicate pred, LLVMValueRef lhs, 
                           LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildICmp(builder_, pred, lhs, rhs, name.c_str());
    }
    
    LLVMValueRef build_fcmp(LLVMRealPredicate pred, LLVMValueRef lhs,
                           LLVMValueRef rhs, const std::string& name = "") {
        return LLVMBuildFCmp(builder_, pred, lhs, rhs, name.c_str());
    }
    
    // Logical
    LLVMValueRef build_neg(LLVMValueRef val, const std::string& name = "") {
        LLVMTypeRef type = LLVMTypeOf(val);
        if (LLVMGetTypeKind(type) == LLVMFloatTypeKind ||
            LLVMGetTypeKind(type) == LLVMDoubleTypeKind) {
            return LLVMBuildFNeg(builder_, val, name.c_str());
        }
        return LLVMBuildNeg(builder_, val, name.c_str());
    }
    
    // Memory
    LLVMValueRef build_alloca(LLVMTypeRef type, const std::string& name = "",
                             unsigned addr_space = 0) {
        return LLVMBuildAlloca(builder_, type, name.c_str());
    }
    
    LLVMValueRef build_load(LLVMValueRef ptr, const std::string& name = "",
                            bool is_volatile = false) {
        return LLVMBuildLoad2(builder_, LLVMGetElementType(LLVMTypeOf(ptr)),
                            ptr, name.c_str());
    }
    
    LLVMValueRef build_store(LLVMValueRef val, LLVMValueRef ptr,
                            bool is_volatile = false) {
        return LLVMBuildStore(builder_, val, ptr);
    }
    
    LLVMValueRef build_gep(LLVMValueRef ptr, LLVMValueRef* indices, unsigned num_indices,
                          const std::string& name = "") {
        return LLVMBuildGEP2(builder_, LLVMGetElementType(LLVMTypeOf(ptr)),
                            ptr, indices, num_indices, name.c_str());
    }
    
    LLVMValueRef build_inbounds_gep(LLVMValueRef ptr, LLVMValueRef* indices,
                                   unsigned num_indices, const std::string& name = "") {
        return LLVMBuildInBoundsGEP2(builder_, LLVMGetElementType(LLVMTypeOf(ptr)),
                                   ptr, indices, num_indices, name.c_str());
    }
    
    LLVMValueRef build_extract_value(LLVMValueRef agg, unsigned idx,
                                   const std::string& name = "") {
        return LLVMBuildExtractValue(builder_, agg, idx, name.c_str());
    }
    
    LLVMValueRef build_insert_value(LLVMValueRef agg, LLVMValueRef val, unsigned idx,
                                   const std::string& name = "") {
        return LLVMBuildInsertValue(builder_, agg, val, idx, name.c_str());
    }
    
    // Casts
    LLVMValueRef build_trunc(LLVMValueRef val, LLVMTypeRef dest_type,
                            const std::string& name = "") {
        return LLVMBuildTrunc(builder_, val, dest_type, name.c_str());
    }
    
    LLVMValueRef build_zext(LLVMValueRef val, LLVMTypeRef dest_type,
                           const std::string& name = "") {
        return LLVMBuildZExt(builder_, val, dest_type, name.c_str());
    }
    
    LLVMValueRef build_sext(LLVMValueRef val, LLVMTypeRef dest_type,
                           const std::string& name = "") {
        return LLVMBuildSExt(builder_, val, dest_type, name.c_str());
    }
    
    LLVMValueRef build_fptoui(LLVMValueRef val, LLVMTypeRef dest_type,
                              const std::string& name = "") {
        return LLVMBuildFPToUI(builder_, val, dest_type, name.c_str());
    }
    
    LLVMValueRef build_fptosi(LLVMValueRef val, LLVMTypeRef dest_type,
                              const std::string& name = "") {
        return LLVMBuildFPToSI(builder_, val, dest_type, name.c_str());
    }
    
    LLVMValueRef build_uitofp(LLVMValueRef val, LLVMTypeRef dest_type,
                              const std::string& name = "") {
        return LLVMBuildUIToFP(builder_, val, dest_type, name.c_str());
    }
    
    LLVMValueRef build_sitofp(LLVMValueRef val, LLVMTypeRef dest_type,
                              const std::string& name = "") {
        return LLVMBuildSIToFP(builder_, val, dest_type, name.c_str());
    }
    
    LLVMValueRef build_inttoptr(LLVMValueRef val, LLVMTypeRef dest_type,
                               const std::string& name = "") {
        return LLVMBuildIntToPtr(builder_, val, dest_type, name.c_str());
    }
    
    LLVMValueRef build_ptrtoint(LLVMValueRef val, LLVMTypeRef dest_type,
                                const std::string& name = "") {
        return LLVMBuildPtrToInt(builder_, val, dest_type, name.c_str());
    }
    
    LLVMValueRef build_bitcast(LLVMValueRef val, LLVMTypeRef dest_type,
                              const std::string& name = "") {
        return LLVMBuildBitCast(builder_, val, dest_type, name.c_str());
    }
    
    LLVMValueRef build_pointer_cast(LLVMValueRef val, LLVMTypeRef dest_type,
                                   const std::string& name = "") {
        return LLVMBuildPointerCast(builder_, val, dest_type, name.c_str());
    }
    
    LLVMValueRef build_fp_cast(LLVMValueRef val, LLVMTypeRef dest_type,
                              const std::string& name = "") {
        return LLVMBuildFPCast(builder_, val, dest_type, name.c_str());
    }
    
    // Function calls
    LLVMValueRef build_call(LLVMValueRef func, LLVMValueRef* args, unsigned num_args,
                           const std::string& name = "") {
        return LLVMBuildCall2(builder_, LLVMGetFunctionType(LLVMTypeOf(func)),
                            func, args, num_args, name.c_str());
    }
    
    LLVMValueRef build_call(LLVMTypeRef fn_type, LLVMValueRef func,
                           LLVMValueRef* args, unsigned num_args,
                           const std::string& name = "") {
        return LLVMBuildCall2(builder_, fn_type, func, args, num_args, name.c_str());
    }
    
    LLVMValueRef build_invoke(LLVMValueRef func, LLVMBasicBlockRef then_block,
                             LLVMBasicBlockRef catch_block,
                             LLVMValueRef* args, unsigned num_args,
                             const std::string& name = "") {
        return LLVMBuildInvoke2(builder_, LLVMGetFunctionType(LLVMTypeOf(func)),
                               func, args, num_args, then_block, catch_block, name.c_str());
    }
    
    // PHI
    LLVMValueRef build_phi(LLVMTypeRef type, const std::string& name = "") {
        return LLVMBuildPhi(builder_, type, name.c_str());
    }
    
    void add_incoming(LLVMValueRef phi, LLVMValueRef value, LLVMBasicBlockRef block) {
        LLVMAddIncoming(phi, &value, &block, 1);
    }
    
    // Select
    LLVMValueRef build_select(LLVMValueRef cond, LLVMValueRef then_val,
                             LLVMValueRef else_val, const std::string& name = "") {
        return LLVMBuildSelect(builder_, cond, then_val, else_val, name.c_str());
    }
    
    // Vector operations
    LLVMValueRef build_extract_element(LLVMValueRef vec, LLVMValueRef idx,
                                       const std::string& name = "") {
        return LLVMBuildExtractElement(builder_, vec, idx, name.c_str());
    }
    
    LLVMValueRef build_insert_element(LLVMValueRef vec, LLVMValueRef val,
                                     LLVMValueRef idx, const std::string& name = "") {
        return LLVMBuildInsertElement(builder_, vec, val, idx, name.c_str());
    }
    
    LLVMValueRef build_shuffle_vector(LLVMValueRef v1, LLVMValueRef v2,
                                     LLVMValueRef mask, const std::string& name = "") {
        return LLVMBuildShuffleVector(builder_, v1, v2, mask, name.c_str());
    }
    
    // Aggregate
    LLVMValueRef build_insert_value(LLVMValueRef agg, LLVMValueRef val, unsigned idx) {
        return LLVMBuildInsertValue(builder_, agg, val, idx, "");
    }
    
    // Atomic
    LLVMValueRef build_atomic_rmw(LLVMAtomicRMWBinOp op, LLVMValueRef ptr,
                                 LLVMValueRef val, LLVMAtomicOrdering ordering,
                                 bool single_thread = false) {
        return LLVMBuildAtomicRMW(builder_, op, ptr, val, ordering,
                                 single_thread ? 1 : 0);
    }
    
    // fences
    LLVMValueRef build_fence(LLVMAtomicOrdering ordering, bool single_thread = false,
                            const std::string& name = "") {
        return LLVMBuildFence(builder_, ordering, single_thread ? 1 : 0, name.c_str());
    }
    
private:
    LLVMBuilderRef builder_;
};

// ============================================================================
// MODULE WRAPPER
// ============================================================================

/**
 * @brief Wrapper for LLVM modules with convenience methods
 */
class LLVMModule {
public:
    explicit LLVMModule(const std::string& name, LLVMContextRef context) {
        module_ = LLVMModuleCreateWithNameInContext(name.c_str(), context);
    }
    
    ~LLVMModule() {
        if (module_) LLVMDisposeModule(module_);
    }
    
    LLVMModuleRef get() { return module_; }
    const LLVMModuleRef get() const { return module_; }
    
    // Data layout
    void set_data_layout(const std::string& layout) {
        LLVMSetDataLayout(module_, layout.c_str());
    }
    
    void set_target(const std::string& triple) {
        LLVMSetTarget(module_, triple.c_str());
    }
    
    // Functions
    LLVMValueRef add_function(const std::string& name, LLVMTypeRef type) {
        return LLVMAddFunction(module_, name.c_str(), type);
    }
    
    LLVMValueRef get_function(const std::string& name) const {
        return LLVMGetNamedFunction(module_, name.c_str());
    }
    
    // Global variables
    LLVMValueRef add_global(LLVMTypeRef type, const std::string& name,
                          unsigned addr_space = 0) {
        return LLVMAddGlobal(module_, type, name.c_str());
    }
    
    LLVMValueRef get_global(const std::string& name) const {
        return LLVMGetNamedGlobal(module_, name.c_str());
    }
    
    // Aliases
    LLVMValueRef add_alias(LLVMTypeRef type, LLVMValueRef aliasee,
                          const std::string& name) {
        return LLVMAddAlias(module_, type, aliasee, name.c_str());
    }
    
    // Printing
    std::string print_to_string() const {
        char* str = LLVMPrintModuleToString(module_);
        std::string result(str);
        LLVMDisposeMessage(str);
        return result;
    }
    
    void print_to_file(const std::string& filename) const {
        LLVMPrintModuleToFile(module_, filename.c_str(), nullptr);
    }
    
    // Module flags
    void add_flag(LLVMModuleFlagEntryBehavior behavior, const std::string& key,
                 LLVMMetadataRef val) {
        LLVMAddModuleFlag(module_, behavior, key.c_str(), key.size(), val);
    }
    
private:
    LLVMModuleRef module_;
};

// ============================================================================
// PASS MANAGER
// ============================================================================

/**
 * @brief Pass manager configuration
 */
struct PassManagerConfig {
    bool optimize = true;
    bool inline_functions = true;
    bool mem2reg = true;
    bool dce = true;
    bool instcombine = true;
    bool loop_unroll = true;
    bool loop_vectorize = true;
    bool gvn = true;
    bool simplify_cfg = true;
    unsigned optimization_level = 3;
    unsigned vectorization_factor = 0;  // 0 = auto
};

/**
 * @brief Optimization pass manager
 */
class PassManager {
public:
    PassManager() = default;
    ~PassManager() {
        if (fpm_) LLVMDisposePassManager(fpm_);
        if (mpm_) LLVMDisposePassManager(mpm_);
    }
    
    void init(LLVMModuleRef module, const PassManagerConfig& config) {
        // Function pass manager
        fpm_ = LLVMCreateFunctionPassManagerForModule(module);
        
        // Module pass manager
        mpm_ = LLVMCreatePassManager();
        
        if (config.mem2reg) {
            LLVMAddMem2RegPass(fpm_);
        }
        
        if (config.dce) {
            LLVMAddDeadStoreEliminationPass(mpm_);
            LLVMAddDeadCodeEliminationPass(fpm_);
        }
        
        if (config.instcombine) {
            LLVMAddInstructionCombiningPass(fpm_);
        }
        
        if (config.gvn) {
            LLVMAddGVNPass(mpm_);
        }
        
        if (config.loop_unroll) {
            LLVMAddLoopUnrollPass(fpm_);
        }
        
        if (config.loop_vectorize) {
            LLVMAddLoopVectorizePass(mpm_);
        }

        if (config.simplify_cfg) {
            LLVMAddCFGSimplificationPass(fpm_);
        }

        if (config.inline_functions) {
            LLVMAddFunctionInliningPass(fpm_);
        }

        // Additional aggressive optimization passes for max performance
        if (config.optimize) {
            // Scalar optimizations
            LLVMAddSROAPass(fpm_);                      // Scalar replacement of aggregates
            LLVMAddAggressiveDCEPass(fpm_);              // Aggressive dead code elimination
            LLVMAddLoopIdiomPass(fpm_);                 // Loop idiom recognition
            LLVMAddLoopLicmPass(fpm_);                  // Loop invariant code motion
            LLVMAddSCCPPass(fpm_);                      // Sparse conditional constant propagation
            LLVMAddTailCallEliminationPass(fpm_);       // Tail call optimization
            LLVMAddPartiallyInlineLibCallsPass(fpm_);   // Partially inline library calls
            LLVMAddMergedLoadStoreMotionPass(mpm_);     // Merge loads and stores
            LLVMAddStripDeadPrototypesPass(mpm_);       // Remove dead prototypes
        }
        
        if (config.optimize) {
            // Add function pass manager runs to module pass manager
            LLVMRunPassManager(fpm_, module);
        }
    }
    
    void run_function(LLVMValueRef func) {
        if (fpm_) LLVMRunPassManager(fpm_, func);
    }
    
    void run_module(LLVMModuleRef module) {
        if (mpm_) LLVMRunPassManager(mpm_, module);
    }
    
private:
    LLVMPassManagerRef fpm_ = nullptr;
    LLVMPassManagerRef mpm_ = nullptr;
};

// ============================================================================
// VALUE REPRESENTATIONS FOR CODEGEN
// ============================================================================

/**
 * @brief WClang AST node types for code generation
 */
enum class ASTNodeType {
    MODULE,
    FUNCTION,
    PARAM,
    BLOCK,
    RETURN,
    IF,
    WHILE,
    FOR,
    BREAK,
    CONTINUE,
    DECLARE,
    ASSIGN,
    CALL,
    BINARY_OP,
    UNARY_OP,
    LITERAL,
    VARIABLE,
    FIELD_ACCESS,
    INDEX_ACCESS,
    CAST,
    TUPLE,
    ARRAY,
    STRUCT_LITERAL,
    SWITCH,
};

/**
 * @brief Expression result from code generation
 */
struct GenResult {
    LLVMValueRef value = nullptr;
    LLVMTypeRef type = nullptr;
    
    explicit operator bool() const { return value != nullptr; }
};

/**
 * @brief Code generation context
 */
class CodeGenContext {
public:
    CodeGenContext(LLVMModule& module, IRBuilder& builder, TypeMapper& types)
        : module_(module), builder_(builder), types_(types) {}
    
    LLVMModule& module() { return module_; }
    IRBuilder& builder() { return builder_; }
    TypeMapper& types() { return types_; }
    LLVMContextRef context() { return module_.get() ? 
        LLVMGetGlobalContext() : nullptr; }
    
    // Function context
    void push_function(LLVMValueRef func) {
        function_stack_.push_back(func);
    }
    
    void pop_function() {
        if (!function_stack_.empty()) {
            function_stack_.pop_back();
        }
    }
    
    LLVMValueRef current_function() const {
        return function_stack_.empty() ? nullptr : function_stack_.back();
    }
    
    // Block context
    void push_block(LLVMBasicBlockRef block) {
        block_stack_.push_back(block);
    }
    
    void pop_block() {
        if (!block_stack_.empty()) {
            block_stack_.pop_back();
        }
    }
    
    LLVMBasicBlockRef current_block() const {
        return block_stack_.empty() ? nullptr : block_stack_.back();
    }
    
    // Variables
    void add_local(const std::string& name, LLVMValueRef alloca) {
        locals_[name] = alloca;
    }
    
    LLVMValueRef get_local(const std::string& name) const {
        auto it = locals_.find(name);
        return it != locals_.end() ? it->second : nullptr;
    }
    
    // Named blocks for control flow
    void add_block(const std::string& name, LLVMBasicBlockRef block) {
        named_blocks_[name] = block;
    }
    
    LLVMBasicBlockRef get_block(const std::string& name) const {
        auto it = named_blocks_.find(name);
        return it != named_blocks_.end() ? it->second : nullptr;
    }
    
    // Break/continue targets for loops
    void push_break_target(LLVMBasicBlockRef block) {
        break_stack_.push_back(block);
    }
    
    void pop_break_target() {
        if (!break_stack_.empty()) break_stack_.pop_back();
    }
    
    LLVMBasicBlockRef break_target() const {
        return break_stack_.empty() ? nullptr : break_stack_.back();
    }
    
    void push_continue_target(LLVMBasicBlockRef block) {
        continue_stack_.push_back(block);
    }
    
    void pop_continue_target() {
        if (!continue_stack_.empty()) continue_stack_.pop_back();
    }
    
    LLVMBasicBlockRef continue_target() const {
        return continue_stack_.empty() ? nullptr : continue_stack_.back();
    }
    
private:
    LLVMModule& module_;
    IRBuilder& builder_;
    TypeMapper& types_;
    
    std::vector<LLVMValueRef> function_stack_;
    std::vector<LLVMBasicBlockRef> block_stack_;
    std::unordered_map<std::string, LLVMValueRef> locals_;
    std::unordered_map<std::string, LLVMBasicBlockRef> named_blocks_;
    std::vector<LLVMBasicBlockRef> break_stack_;
    std::vector<LLVMBasicBlockRef> continue_stack_;
};

// ============================================================================
// TYPE MAPPER IMPLEMENTATION
// ============================================================================

TypeMapper::TypeMapper(LLVMContext& context) : context_(context.get()) {
    type_cache_[vm::TypeTag::NULL_VAL] = LLVMInt8TypeInContext(context_);
    type_cache_[vm::TypeTag::UNDEFINED] = LLVMInt8TypeInContext(context_);
    type_cache_[vm::TypeTag::BOOLEAN] = LLVMInt1TypeInContext(context_);
    type_cache_[vm::TypeTag::INTEGER] = LLVMInt64TypeInContext(context_);
    type_cache_[vm::TypeTag::FLOAT] = LLVMDoubleTypeInContext(context_);
    type_cache_[vm::TypeTag::OBJECT] = LLVMPointerType(LLVMInt8TypeInContext(context_), 0);
    type_cache_[vm::TypeTag::STRING] = LLVMPointerType(LLVMInt8TypeInContext(context_), 0);
    type_cache_[vm::TypeTag::ARRAY] = LLVMPointerType(LLVMInt8TypeInContext(context_), 0);
}

LLVMTypeRef TypeMapper::map_type(vm::TypeTag tag) {
    auto it = type_cache_.find(tag);
    if (it != type_cache_.end()) return it->second;
    return LLVMInt8TypeInContext(context_);
}

LLVMTypeRef TypeMapper::map_int_type(int bits) {
    return LLVMIntTypeInContext(context_, static_cast<unsigned>(bits));
}

LLVMTypeRef TypeMapper::map_float_type(int bits) {
    if (bits == 32) return LLVMFloatTypeInContext(context_);
    if (bits == 64) return LLVMDoubleTypeInContext(context_);
    return LLVMDoubleTypeInContext(context_);
}

LLVMTypeRef TypeMapper::map_struct(const std::string& name,
                                  const std::vector<std::string>& fields) {
    // Create struct type
    LLVMTypeRef element_types[16];  // Max 16 fields
    unsigned num_fields = std::min(static_cast<unsigned>(fields.size()), 16u);
    
    for (unsigned i = 0; i < num_fields; ++i) {
        element_types[i] = map_type(vm::TypeTag::OBJECT);
    }
    
    return LLVMStructTypeInContext(context_, element_types, num_fields, false);
}

uint64_t TypeMapper::get_size(LLVMTypeRef type) {
    return LLVMSizeOfTypeInBits(LLVMGetGlobalContext(), type) / 8;
}

unsigned TypeMapper::get_alignment(LLVMTypeRef type) {
    return LLVMABIAlignmentOfType(LLVMGetGlobalContext(), type);
}

LLVMTypeRef TypeMapper::value_type() const {
    // WClang Value type is a struct with tag and union
    LLVMTypeRef element_types[4] = {
        LLVMInt8TypeInContext(context_),  // tag
        LLVMInt64TypeInContext(context_), // int/float union
        LLVMPointerType(LLVMInt8TypeInContext(context_), 0), // pointer
        LLVMInt64TypeInContext(context_), // extra
    };
    return LLVMStructTypeInContext(context_, element_types, 4, false);
}

// ============================================================================
// CODE GENERATION FUNCTIONS
// ============================================================================

/**
 * @brief AST node for code generation
 */
struct ASTNode {
    ASTNodeType type;
    std::string name;
    std::vector<ASTNode*> children;
    
    // Node data
    union {
        int64_t int_literal;
        double float_literal;
        bool bool_literal;
    } data;
    
    // For literals
    void set_int(int64_t v) { data.int_literal = v; }
    void set_float(double v) { data.float_literal = v; }
    void set_bool(bool v) { data.bool_literal = v; }
    
    int64_t get_int() const { return data.int_literal; }
    double get_float() const { return data.float_literal; }
    bool get_bool() const { return data.bool_literal; }
    
    LLVMTypeRef inferred_type;
    LLVMValueRef const_value;
};

/**
 * @brief Generate code for an expression
 */
GenResult generate_expression(CodeGenContext& ctx, ASTNode* node) {
    GenResult result;
    IRBuilder& builder = ctx.builder();
    
    switch (node->type) {
        case ASTNodeType::LITERAL: {
            if (node->const_value) {
                result.value = node->const_value;
                result.type = LLVMTypeOf(node->const_value);
            } else {
                // Create constant based on type
                result.value = builder.const_int(
                    ctx.types().int64_type(), node->get_int());
                result.type = ctx.types().int64_type();
            }
            break;
        }
        
        case ASTNodeType::VARIABLE: {
            LLVMValueRef alloca = ctx.get_local(node->name);
            if (alloca) {
                result.value = builder.build_load(alloca, node->name);
                result.type = LLVMGetElementType(LLVMTypeOf(alloca));
            }
            break;
        }
        
        case ASTNodeType::BINARY_OP: {
            if (node->children.size() >= 2) {
                auto lhs = generate_expression(ctx, node->children[0]);
                auto rhs = generate_expression(ctx, node->children[1]);
                
                if (lhs && rhs) {
                    if (node->name == "+") {
                        result.value = builder.build_add(lhs.value, rhs.value, "add");
                    } else if (node->name == "-") {
                        result.value = builder.build_sub(lhs.value, rhs.value, "sub");
                    } else if (node->name == "*") {
                        result.value = builder.build_mul(lhs.value, rhs.value, "mul");
                    } else if (node->name == "/") {
                        result.value = builder.build_sdiv(lhs.value, rhs.value, "div");
                    } else if (node->name == "%") {
                        result.value = builder.build_srem(lhs.value, rhs.value, "rem");
                    } else if (node->name == "==") {
                        result.value = builder.build_icmp(LLVMIntEQ, lhs.value, rhs.value, "eq");
                    } else if (node->name == "!=") {
                        result.value = builder.build_icmp(LLVMIntNE, lhs.value, rhs.value, "ne");
                    } else if (node->name == "<") {
                        result.value = builder.build_icmp(LLVMIntSLT, lhs.value, rhs.value, "lt");
                    } else if (node->name == "<=") {
                        result.value = builder.build_icmp(LLVMIntSLE, lhs.value, rhs.value, "le");
                    } else if (node->name == ">") {
                        result.value = builder.build_icmp(LLVMIntSGT, lhs.value, rhs.value, "gt");
                    } else if (node->name == ">=") {
                        result.value = builder.build_icmp(LLVMIntSGE, lhs.value, rhs.value, "ge");
                    }
                    result.type = ctx.types().int64_type();
                }
            }
            break;
        }
        
        case ASTNodeType::CALL: {
            std::vector<LLVMValueRef> args;
            for (auto* arg : node->children) {
                auto result = generate_expression(ctx, arg);
                if (result) args.push_back(result.value);
            }
            
            LLVMValueRef func = ctx.module().get_function(node->name);
            if (func) {
                result.value = builder.build_call(func, args.data(), 
                    static_cast<unsigned>(args.size()), "call");
                result.type = LLVMTypeOf(func);
            }
            break;
        }
        
        default:
            break;
    }
    
    return result;
}

/**
 * @brief Generate code for a statement
 */
void generate_statement(CodeGenContext& ctx, ASTNode* node) {
    IRBuilder& builder = ctx.builder();
    
    switch (node->type) {
        case ASTNodeType::DECLARE: {
            // Create alloca for variable
            LLVMTypeRef var_type = node->children[0] ? 
                node->children[0]->inferred_type : ctx.types().int64_type();
            
            LLVMValueRef alloca = builder.build_alloca(var_type, node->name);
            ctx.add_local(node->name, alloca);
            
            // Initialize if there's a value
            if (node->children.size() > 1) {
                auto init = generate_expression(ctx, node->children[1]);
                if (init) {
                    builder.build_store(init.value, alloca);
                }
            }
            break;
        }
        
        case ASTNodeType::ASSIGN: {
            LLVMValueRef alloca = ctx.get_local(node->name);
            if (alloca && node->children.size() > 0) {
                auto value = generate_expression(ctx, node->children[0]);
                if (value) {
                    builder.build_store(value.value, alloca);
                }
            }
            break;
        }
        
        case ASTNodeType::RETURN: {
            if (node->children.empty()) {
                builder.build_ret_void();
            } else {
                auto value = generate_expression(ctx, node->children[0]);
                if (value) {
                    builder.build_ret(value.value);
                }
            }
            break;
        }
        
        case ASTNodeType::IF: {
            if (node->children.size() >= 2) {
                // Condition
                auto cond = generate_expression(ctx, node->children[0]);
                
                // Create blocks
                LLVMBasicBlockRef then_block = 
                    LLVMAppendBasicBlock(ctx.current_function(), "if.then");
                LLVMBasicBlockRef else_block = 
                    LLVMAppendBasicBlock(ctx.current_function(), "if.else");
                LLVMBasicBlockRef merge_block = 
                    LLVMAppendBasicBlock(ctx.current_function(), "if.end");
                
                // Branch
                if (cond) {
                    builder.build_cond_br(cond.value, then_block, else_block);
                }
                
                // Then block
                LLVMPositionBuilderAtEnd(builder.get(), then_block);
                if (node->children[1]) {
                    generate_statement(ctx, node->children[1]);
                }
                if (!LLVMGetBasicBlockTerminator(then_block)) {
                    builder.build_br(merge_block);
                }
                
                // Else block
                LLVMPositionBuilderAtEnd(builder.get(), else_block);
                if (node->children.size() > 2 && node->children[2]) {
                    generate_statement(ctx, node->children[2]);
                }
                if (!LLVMGetBasicBlockTerminator(else_block)) {
                    builder.build_br(merge_block);
                }
                
                // Continue at merge block
                LLVMPositionBuilderAtEnd(builder.get(), merge_block);
            }
            break;
        }
        
        case ASTNodeType::WHILE: {
            if (node->children.size() >= 2) {
                LLVMBasicBlockRef cond_block = 
                    LLVMAppendBasicBlock(ctx.current_function(), "while.cond");
                LLVMBasicBlockRef body_block = 
                    LLVMAppendBasicBlock(ctx.current_function(), "while.body");
                LLVMBasicBlockRef end_block = 
                    LLVMAppendBasicBlock(ctx.current_function(), "while.end");
                
                ctx.push_break_target(end_block);
                ctx.push_continue_target(cond_block);
                
                builder.build_br(cond_block);
                
                // Condition
                LLVMPositionBuilderAtEnd(builder.get(), cond_block);
                auto cond = generate_expression(ctx, node->children[0]);
                if (cond) {
                    builder.build_cond_br(cond.value, body_block, end_block);
                }
                
                // Body
                LLVMPositionBuilderAtEnd(builder.get(), body_block);
                if (node->children[1]) {
                    generate_statement(ctx, node->children[1]);
                }
                if (!LLVMGetBasicBlockTerminator(body_block)) {
                    builder.build_br(cond_block);
                }
                
                // End
                LLVMPositionBuilderAtEnd(builder.get(), end_block);
                
                ctx.pop_break_target();
                ctx.pop_continue_target();
            }
            break;
        }
        
        case ASTNodeType::BLOCK: {
            for (auto* child : node->children) {
                generate_statement(ctx, child);
            }
            break;
        }
        
        case ASTNodeType::EXPRESSION_STMT: {
            if (!node->children.empty()) {
                generate_expression(ctx, node->children[0]);
            }
            break;
        }
        
        default:
            break;
    }
}

/**
 * @brief Generate function code
 */
LLVMValueRef generate_function(CodeGenContext& ctx, ASTNode* func_node) {
    // Get or create function type
    std::vector<LLVMTypeRef> param_types;
    for (size_t i = 1; i < func_node->children.size(); ++i) {  // Skip body
        if (func_node->children[i]->type == ASTNodeType::PARAM) {
            param_types.push_back(ctx.types().int64_type());
        }
    }
    
    LLVMTypeRef ret_type = ctx.types().int64_type();
    LLVMTypeRef func_type = LLVMFunctionType(ret_type, param_types.data(),
        static_cast<unsigned>(param_types.size()), false);
    
    // Create function
    LLVMValueRef func = ctx.module().add_function(func_node->name, func_type);
    
    ctx.push_function(func);
    
    // Create entry block
    LLVMBasicBlockRef entry = LLVMAppendBasicBlock(func, "entry");
    LLVMPositionBuilderAtEnd(ctx.builder().get(), entry);
    
    // Generate body
    if (func_node->children.size() > 0 && func_node->children[0]->type == ASTNodeType::BLOCK) {
        generate_statement(ctx, func_node->children[0]);
    }
    
    // Ensure function is terminated
    if (!LLVMGetBasicBlockTerminator(entry)) {
        ctx.builder().build_ret_void();
    }
    
    ctx.pop_function();
    
    return func;
}

// ============================================================================
// LLVM CODEGEN WRAPPER
// ============================================================================

/**
 * @brief Main LLVM code generator
 */
class LLVMCodeGen {
public:
    LLVMCodeGen() : context_(std::make_unique<LLVMContext>()) {
        module_ = std::make_unique<LLVMModule>("wclang_module", context_->get());
        builder_ = std::make_unique<IRBuilder>(context_->get());
        types_ = std::make_unique<TypeMapper>(*context_);
        ctx_ = std::make_unique<CodeGenContext>(*module_, *builder_, *types_);
        
        // Initialize target
        LLVMInitializeNativeTarget();
        LLVMInitializeNativeAsmPrinter();
        LLVMInitializeNativeAsmParser();
    }
    
    ~LLVMCodeGen() {
        if (engine_) {
            LLVMDisposeExecutionEngine(engine_);
        }
    }
    
    // Module access
    LLVMModule& module() { return *module_; }
    IRBuilder& builder() { return *builder_; }
    TypeMapper& types() { return *types_; }
    CodeGenContext& context() { return *ctx_; }
    
    // Create module
    void set_target(const std::string& triple) {
        module().set_target(triple);
    }
    
    void set_data_layout(const std::string& layout) {
        module().set_data_layout(layout);
    }
    
    // Add function
    LLVMValueRef add_function(const std::string& name, LLVMTypeRef type) {
        return module().add_function(name, type);
    }
    
    LLVMValueRef add_external_function(const std::string& name, LLVMTypeRef type) {
        LLVMValueRef fn = module().add_function(name, type);
        LLVMSetLinkage(fn, LLVMExternalLinkage);
        return fn;
    }
    
    // Get function
    LLVMValueRef get_function(const std::string& name) {
        return module().get_function(name);
    }
    
    // Generate from AST
    LLVMValueRef generate(ASTNode* node) {
        switch (node->type) {
            case ASTNodeType::FUNCTION:
                return generate_function(*ctx_, node);
            case ASTNodeType::MODULE:
                for (auto* child : node->children) {
                    generate(child);
                }
                return nullptr;
            default:
                return nullptr;
        }
    }
    
    // Build a simple function
    LLVMValueRef build_function(const std::string& name,
                               LLVMTypeRef ret_type,
                               const std::vector<std::string>& params,
                               std::function<void(IRBuilder&, const std::vector<LLVMValueRef>&)> body) {
        
        // Create function type
        std::vector<LLVMTypeRef> param_types(params.size(), types().int64_type());
        LLVMTypeRef func_type = LLVMFunctionType(ret_type, param_types.data(),
            static_cast<unsigned>(param_types.size()), false);
        
        // Create function
        LLVMValueRef func = module().add_function(name, func_type);
        
        // Set names
        for (unsigned i = 0; i < params.size(); ++i) {
            LLVMValueRef arg = LLVMGetParam(func, i);
            LLVMSetValueName2(arg, params[i].c_str(), params[i].size());
        }
        
        // Create entry block
        LLVMBasicBlockRef entry = LLVMAppendBasicBlock(func, "entry");
        LLVMPositionBuilderAtEnd(builder().get(), entry);
        
        // Create allocas for params
        std::vector<LLVMValueRef> param_values;
        for (unsigned i = 0; i < params.size(); ++i) {
            LLVMValueRef arg = LLVMGetParam(func, i);
            LLVMValueRef alloca = builder().build_alloca(LLVMTypeOf(arg), params[i]);
            builder().build_store(arg, alloca);
            param_values.push_back(alloca);
            ctx_->add_local(params[i], alloca);
        }
        
        // Generate body
        body(builder(), param_values);
        
        // Ensure terminated
        if (!LLVMGetBasicBlockTerminator(entry)) {
            builder().build_ret_void();
        }
        
        return func;
    }
    
    // Optimization
    void optimize(const PassManagerConfig& config = PassManagerConfig{}) {
        pass_manager_ = std::make_unique<PassManager>();
        pass_manager_->init(module().get(), config);
    }
    
    void optimize_function(LLVMValueRef func) {
        if (pass_manager_) {
            pass_manager_->run_function(func);
        }
    }
    
    // JIT compilation
    bool compile_jit() {
        std::string error;

#if LLVM_VERSION_MAJOR >= 14
        // Use ORC JIT API
        LLVMLinkInMCJIT();

        LLVMMCJITCompilerOptions options;
        unsigned num_options = 0;
        if (LLVMParseMCJITCompilerOptions(&options, &num_options, &error[0])) {
            return false;
        }

        options.OptLevel = 3;
        options.EnableFastISel = 1;
        // Use Large code model for better cross-address-space performance
        options.CodeModel = LLVMCodeModelLarge;
        // Enable frame pointer elimination for faster function prologues
        options.NoFramePointerElim = 0;
        
        if (LLVMCreateMCJITCompilerForModule(&engine_, module().get(), 
            &options, num_options, &error[0])) {
            return false;
        }
#else
        // Legacy JIT API
        LLVMLinkInInterpreter();
        
        if (LLVMCreateExecutionEngineForModule(&engine_, module().get(), &error)) {
            return false;
        }
#endif
        
        return true;
    }
    
    // Get compiled function pointer
    void* get_function_address(const std::string& name) {
        if (!engine_) return nullptr;
        return (void*)LLVMGetFunctionAddress(engine_, name.c_str());
    }
    
    // Template for function calls
    template<typename Ret, typename... Args>
    Ret call_function(const std::string& name, Args... args) {
        void* addr = get_function_address(name);
        if (!addr) return Ret{};
        
        using FuncPtr = Ret(*)(Args...);
        FuncPtr fn = reinterpret_cast<FuncPtr>(addr);
        return fn(args...);
    }
    
    // Output
    std::string to_string() const {
        return module().print_to_string();
    }
    
    void to_file(const std::string& filename) const {
        module().print_to_file(filename);
    }
    
private:
    std::unique_ptr<LLVMContext> context_;
    std::unique_ptr<LLVMModule> module_;
    std::unique_ptr<IRBuilder> builder_;
    std::unique_ptr<TypeMapper> types_;
    std::unique_ptr<CodeGenContext> ctx_;
    std::unique_ptr<PassManager> pass_manager_;
    LLVMExecutionEngineRef engine_ = nullptr;
};

// ============================================================================
// THINLTO SUPPORT
// ============================================================================

/**
 * @brief ThinLTO compilation unit
 */
class ThinLTOUnit {
public:
    ThinLTOUnit() {
        LLVMInitializeAllTargets();
        LLVMInitializeAllTargetMCs();
        LLVMInitializeAllAsmParsers();
        LLVMInitializeAllAsmPrinters();
        LLVMInitializeAllDisassemblers();
    }
    
    // Add module for LTO
    void add_module(const std::string& name, const std::string& bitcode) {
        // In practice, would parse bitcode and add to linker
    }
    
    // Perform LTO linking
    std::unique_ptr<LLVMModule> link_modules() {
        // Would implement actual LTO linking
        return nullptr;
    }
    
    // Get the combined module
    LLVMModule* combined_module() { return nullptr; }
};

// ============================================================================
// EXAMPLE: BUILTIN FUNCTION DECLARATIONS
// ============================================================================

/**
 * @brief Add builtin function declarations
 */
void add_builtins(LLVMCodeGen& codegen) {
    // Math functions
    LLVMTypeRef double_type = codegen.types().float64_type();
    LLVMTypeRef double_ptr_type = LLVMPointerType(double_type, 0);
    
    codegen.add_external_function("wclang_println", 
        LLVMFunctionType(LLVMVoidTypeInContext(
            codegen.context().context()), 
            codegen.types().ptr_type(), 1, false));
    
    codegen.add_external_function("wclang_add",
        LLVMFunctionType(double_type, 
            &double_type, 2, false));
    
    codegen.add_external_function("wclang_sub",
        LLVMFunctionType(double_type, 
            &double_type, 2, false));
    
    codegen.add_external_function("wclang_mul",
        LLVMFunctionType(double_type, 
            &double_type, 2, false));
    
    codegen.add_external_function("wclang_div",
        LLVMFunctionType(double_type, 
            &double_type, 2, false));
    
    codegen.add_external_function("wclang_sqrt",
        LLVMFunctionType(double_type, &double_type, 1, false));
    
    codegen.add_external_function("wclang_sin",
        LLVMFunctionType(double_type, &double_type, 1, false));
    
    codegen.add_external_function("wclang_cos",
        LLVMFunctionType(double_type, &double_type, 1, false));
    
    codegen.add_external_function("wclang_pow",
        LLVMFunctionType(double_type, &double_type, 2, false));
    
    codegen.add_external_function("wclang_abs",
        LLVMFunctionType(double_type, &double_type, 1, false));
    
    // String functions
    codegen.add_external_function("wclang_str_concat",
        LLVMFunctionType(codegen.types().ptr_type(),
            codegen.types().ptr_type(), 2, false));
    
    codegen.add_external_function("wclang_str_length",
        LLVMFunctionType(codegen.types().int64_type(),
            codegen.types().ptr_type(), 1, false));
    
    codegen.add_external_function("wclang_str_substr",
        LLVMFunctionType(codegen.types().ptr_type(),
            codegen.types().ptr_type(), 3, false));
    
    // Array functions
    codegen.add_external_function("wclang_array_create",
        LLVMFunctionType(codegen.types().ptr_type(),
            codegen.types().int64_type(), 1, false));
    
    codegen.add_external_function("wclang_array_length",
        LLVMFunctionType(codegen.types().int64_type(),
            codegen.types().ptr_type(), 1, false));
    
    codegen.add_external_function("wclang_array_get",
        LLVMFunctionType(codegen.types().value_type(),
            codegen.types().ptr_type(), 
            codegen.types().int64_type(), 2, false));
    
    codegen.add_external_function("wclang_array_set",
        LLVMFunctionType(LLVMVoidTypeInContext(
            codegen.context().context()),
            codegen.types().ptr_type(),
            codegen.types().int64_type(),
            codegen.types().value_type(), 3, false));
    
    // GC functions
    codegen.add_external_function("wclang_gc_alloc",
        LLVMFunctionType(codegen.types().ptr_type(),
            codegen.types().int64_type(), 1, false));
    
    codegen.add_external_function("wclang_gc_collect",
        LLVMFunctionType(LLVMVoidTypeInContext(
            codegen.context().context()), 0, false));
    
    // Exception handling
    codegen.add_external_function("wclang_throw",
        LLVMFunctionType(LLVMVoidTypeInContext(
            codegen.context().context()),
            codegen.types().ptr_type(), 1, false));
    
    codegen.add_external_function("wclang_rethrow",
        LLVMFunctionType(LLVMVoidTypeInContext(
            codegen.context().context()), 0, false));
    
    codegen.add_external_function("wclang_catch",
        LLVMFunctionType(codegen.types().ptr_type(),
            codegen.types().ptr_type(), 1, false));
}

// ============================================================================
// EXAMPLE USAGE
// ============================================================================

/**
 * @brief Example: Compile and run a simple function
 */
int example_usage() {
    LLVMCodeGen codegen;
    
    // Set target for current platform
    codegen.set_target(LLVMGetDefaultTargetTriple());
    
    // Add builtin functions
    add_builtins(codegen);
    
    // Build a simple function: int add(int a, int b) { return a + b; }
    codegen.build_function("add",
        codegen.types().int64_type(),
        {"a", "b"},
        [](IRBuilder& builder, const std::vector<LLVMValueRef>& params) {
            LLVMValueRef a = builder.build_load(params[0], "a.val");
            LLVMValueRef b = builder.build_load(params[1], "b.val");
            LLVMValueRef result = builder.build_add(a, b, "result");
            builder.build_ret(result);
        });
    
    // Build a function: double square(double x) { return x * x; }
    codegen.build_function("square",
        codegen.types().float64_type(),
        {"x"},
        [](IRBuilder& builder, const std::vector<LLVMValueRef>& params) {
            LLVMValueRef x = builder.build_load(params[0], "x.val");
            LLVMValueRef result = builder.build_fmul(x, x, "result");
            builder.build_ret(result);
        });
    
    // Optimize
    codegen.optimize();
    
    // Print the generated IR
    printf("Generated LLVM IR:\n%s\n", codegen.to_string().c_str());
    
    // Compile with JIT
    if (codegen.compile_jit()) {
        // Call the compiled function
        auto add_fn = codegen.call_function<int, int, int>("add", 5, 3);
        printf("add(5, 3) = %d\n", add_fn);
    }
    
    return 0;
}

// ============================================================================
// DRIVER FOR COMPILING BYTECODE
// ============================================================================

/**
 * @brief Compile bytecode function to LLVM IR
 */
class BytecodeToLLVM {
public:
    explicit BytecodeToLLVM(LLVMCodeGen& codegen) : codegen_(codegen) {}
    
    LLVMValueRef compile(const vm::BytecodeFunction& func) {
        // Create function type from bytecode signature
        std::vector<LLVMTypeRef> param_types(func.num_params, 
            codegen_.types().int64_type());
        
        LLVMTypeRef ret_type = codegen_.types().int64_type();
        LLVMTypeRef func_type = LLVMFunctionType(ret_type, 
            param_types.data(), 
            static_cast<unsigned>(param_types.size()), 
            false);
        
        // Create function
        LLVMValueRef llvm_func = codegen_.add_function(func.name, func_type);
        
        // Create entry block
        LLVMBasicBlockRef entry = LLVMAppendBasicBlock(llvm_func, "entry");
        LLVMPositionBuilderAtEnd(codegen_.builder().get(), entry);
        
        // Create local variables
        std::vector<LLVMValueRef> locals;
        for (Size i = 0; i < func.num_locals; ++i) {
            LLVMTypeRef var_type = codegen_.types().int64_type();
            LLVMValueRef alloca = codegen_.builder().build_alloca(var_type, 
                "local_" + std::to_string(i));
            locals.push_back(alloca);
        }
        
        // Create basic blocks for all jump targets
        // (Simplified - would need proper block mapping)
        
        // Compile bytecode instructions
        const UInt8* ip = func.data();
        const UInt8* end = ip + func.size();
        
        while (ip < end) {
            Opcode op = static_cast<Opcode>(*ip++);
            compile_instruction(op, ip, locals);
        }
        
        // Ensure terminated
        if (!LLVMGetBasicBlockTerminator(entry)) {
            codegen_.builder().build_ret_void();
        }
        
        return llvm_func;
    }
    
private:
    void compile_instruction(Opcode op, const UInt8*& ip,
                           const std::vector<LLVMValueRef>& locals) {
        IRBuilder& builder = codegen_.builder();
        
        switch (op) {
            case Opcode::LOAD_I32: {
                Int32 val = read_i32(ip);
                LLVMValueRef const_val = builder.const_int(
                    codegen_.types().int32_type(), val);
                LLVMValueRef ext = builder.build_zext(const_val,
                    codegen_.types().int64_type());
                builder.build_store(ext, locals[0]);
                break;
            }
            
            case Opcode::LOAD_I64: {
                Int64 val = read_i64(ip);
                LLVMValueRef const_val = builder.const_int(
                    codegen_.types().int64_type(), val);
                builder.build_store(const_val, locals[0]);
                break;
            }
            
            case Opcode::LOAD_F64: {
                Float64 val = read_f64(ip);
                LLVMValueRef const_val = builder.const_real(
                    codegen_.types().float64_type(), val);
                builder.build_store(const_val, locals[0]);
                break;
            }
            
            case Opcode::IADD: {
                LLVMValueRef a = builder.build_load(locals[0], "a");
                LLVMValueRef b = builder.build_load(locals[1], "b");
                LLVMValueRef result = builder.build_add(a, b, "add");
                builder.build_store(result, locals[0]);
                break;
            }
            
            case Opcode::ISUB: {
                LLVMValueRef a = builder.build_load(locals[0], "a");
                LLVMValueRef b = builder.build_load(locals[1], "b");
                LLVMValueRef result = builder.build_sub(a, b, "sub");
                builder.build_store(result, locals[0]);
                break;
            }
            
            case Opcode::IMUL: {
                LLVMValueRef a = builder.build_load(locals[0], "a");
                LLVMValueRef b = builder.build_load(locals[1], "b");
                LLVMValueRef result = builder.build_mul(a, b, "mul");
                builder.build_store(result, locals[0]);
                break;
            }
            
            case Opcode::FADD: {
                LLVMValueRef a = builder.build_load(locals[0], "a");
                LLVMValueRef b = builder.build_load(locals[1], "b");
                LLVMValueRef result = builder.build_fadd(a, b, "fadd");
                builder.build_store(result, locals[0]);
                break;
            }
            
            case Opcode::FMUL: {
                LLVMValueRef a = builder.build_load(locals[0], "a");
                LLVMValueRef b = builder.build_load(locals[1], "b");
                LLVMValueRef result = builder.build_fmul(a, b, "fmul");
                builder.build_store(result, locals[0]);
                break;
            }
            
            case Opcode::RET: {
                LLVMValueRef val = builder.build_load(locals[0], "ret");
                builder.build_ret(val);
                break;
            }
            
            case Opcode::RET_VOID: {
                builder.build_ret_void();
                break;
            }
            
            default:
                // Unknown bytecode - could emit trap
                break;
        }
    }
    
    LLVMCodeGen& codegen_;
};

} // namespace codegen
} // namespace wclang
