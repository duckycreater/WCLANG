/**
 * @file core.cpp
 * @brief WClang Virtual Machine Core - Implementation
 * 
 * Implements the VM execution engine with:
 * - Inline dispatch optimization
 * - 60+ instruction implementations
 * - Specialization cache management
 * - Method lookup with inline cache
 * - Exception handling
 * - Coroutine support
 * - SIMD batch processing
 * 
 * @author WClang Team
 * @version 0.1.0
 */

#include "vm/core.hpp"
#include <iostream>
#include <sstream>
#include <bitset>
#include <cstring>
#include <chrono>
#include <algorithm>

namespace wclang {
namespace vm {

// ============================================================================
// STATIC INITIALIZATION
// ============================================================================

// Ensure alignment for SIMD types
#if WCLANG_AVX2
static_assert(alignof(SimdVec256) == 32, "SimdVec256 must be 32-byte aligned");
static_assert(sizeof(SimdVec256) == 32, "SimdVec256 must be 32 bytes");
#elif WCLANG_SSE41
static_assert(alignof(SimdVec128) == 16, "SimdVec128 must be 16-byte aligned");
static_assert(sizeof(SimdVec128) == 16, "SimdVec128 must be 16 bytes");
#endif

// ============================================================================
// VALUE IMPLEMENTATION
// ============================================================================

std::string Value::to_string() const {
    switch (tag_) {
        case Tag::NULL_VAL:    return "null";
        case Tag::UNDEFINED:   return "undefined";
        case Tag::BOOLEAN:     return bool_val ? "true" : "false";
        case Tag::INTEGER:     return std::to_string(int_val);
        case Tag::FLOAT:       return std::to_string(float_val);
        case Tag::OBJECT:
            if (!heap_val.is_null()) {
                return "<object@" + std::to_string(
                    reinterpret_cast<std::uintptr_t>(heap_val.object()));
            }
            return "null";
        case Tag::STRING: {
            auto* str = heap_val.as<StringObject>();
            if (str) return std::string(str->data, str->length);
            return "";
        }
        case Tag::ARRAY: {
            auto* arr = heap_val.as<ArrayObject>();
            if (!arr) return "[]";
            std::ostringstream oss;
            oss << '[';
            for (Size i = 0; i < arr->length; ++i) {
                if (i > 0) oss << ", ";
                oss << arr->data[i].to_string();
            }
            oss << ']';
            return oss.str();
        }
        case Tag::FUNCTION:    return "<function>";
        case Tag::CLOSURE:     return "<closure>";
        case Tag::TYPE:        return "<type>";
        case Tag::COROUTINE:   return "<coroutine>";
        case Tag::SIMD_VEC:    return "<simd>";
        default:               return "<unknown>";
    }
}

bool Value::equals(const Value& other) const {
    if (tag_ != other.tag_) {
        // Allow int/float comparison
        if (is_number() && other.is_number()) {
            return to_float() == other.to_float();
        }
        return false;
    }
    
    switch (tag_) {
        case Tag::NULL_VAL:
        case Tag::UNDEFINED:
            return true;
        case Tag::BOOLEAN:
            return bool_val == other.bool_val;
        case Tag::INTEGER:
            return int_val == other.int_val;
        case Tag::FLOAT:
            return float_val == other.float_val;
        case Tag::OBJECT:
            return heap_val.object() == other.heap_val.object();
        case Tag::STRING: {
            auto* s1 = heap_val.as<StringObject>();
            auto* s2 = other.heap_val.as<StringObject>();
            if (!s1 || !s2) return false;
            return s1->view() == s2->view();
        }
        case Tag::ARRAY: {
            auto* a1 = heap_val.as<ArrayObject>();
            auto* a2 = other.heap_val.as<ArrayObject>();
            if (!a1 || !a2 || a1->length != a2->length) return false;
            for (Size i = 0; i < a1->length; ++i) {
                if (!a1->data[i].equals(a2->data[i])) return false;
            }
            return true;
        }
        default:
            return heap_val.object() == other.heap_val.object();
    }
}

std::size_t Value::hash() const {
    switch (tag_) {
        case Tag::NULL_VAL:
        case Tag::UNDEFINED:
            return 0;
        case Tag::BOOLEAN:
            return bool_val ? 1 : 0;
        case Tag::INTEGER:
            return std::hash<Int64>{}(int_val);
        case Tag::FLOAT: {
            // Hash floats by bit pattern
            UInt64 bits;
            std::memcpy(&bits, &float_val, sizeof(float_val));
            return std::hash<UInt64>{}(bits);
        }
        case Tag::STRING: {
            auto* s = heap_val.as<StringObject>();
            if (!s) return 0;
            return std::hash<std::string_view>{}(s->view());
        }
        case Tag::OBJECT:
            return std::hash<void*>{}(heap_val.object());
        default:
            return std::hash<void*>{}(heap_val.object());
    }
}

// ============================================================================
// OBJECT FACTORY METHODS
// ============================================================================

StringObject* StringObject::create(const char* str, Size len) {
    auto* obj = static_cast<StringObject*>(
        ::operator new(sizeof(StringObject) + len + 1));
    new (obj) StringObject(len);
    std::memcpy(obj->data, str, len);
    obj->data[len] = '\0';
    return obj;
}

StringObject* StringObject::create(std::string_view sv) {
    return create(sv.data(), sv.size());
}

ArrayObject* ArrayObject::create(Size initial_capacity) {
    if (initial_capacity < 4) initial_capacity = 4;
    auto* obj = static_cast<ArrayObject*>(
        ::operator new(sizeof(ArrayObject) + initial_capacity * sizeof(Value)));
    new (obj) ArrayObject(initial_capacity, 0);
    return obj;
}

ArrayObject* ArrayObject::create(Size count, const Value* values) {
    auto* obj = create(count);
    for (Size i = 0; i < count; ++i) {
        obj->data[i] = values[i];
    }
    obj->length = count;
    return obj;
}

void ArrayObject::ensure_capacity(Size new_cap) {
    if (new_cap <= capacity) return;
    
    auto* new_obj = static_cast<ArrayObject*>(
        ::operator new(sizeof(ArrayObject) + new_cap * sizeof(Value)));
    new (new_obj) ArrayObject(new_cap, length);
    
    for (Size i = 0; i < length; ++i) {
        new_obj->data[i] = data[i];
    }
    
    this->~ArrayObject();
    ::operator delete(this);
    
    // Copy back (hack: just use placement)
    std::memcpy(this, new_obj, sizeof(ArrayObject) + new_cap * sizeof(Value));
}

void ArrayObject::push(Value v) {
    if (length >= capacity) {
        ensure_capacity(capacity * 2);
    }
    data[length++] = v;
}

Value ArrayObject::pop() {
    if (length == 0) return kUndefined;
    return data[--length];
}

Value& ArrayObject::get(Size idx) {
    if (idx >= length) {
        throw std::out_of_range("Array index out of bounds");
    }
    return data[idx];
}

const Value& ArrayObject::get(Size idx) const {
    if (idx >= length) {
        throw std::out_of_range("Array index out of bounds");
    }
    return data[idx];
}

ClosureObject* ClosureObject::create(FunctionObject* func, Size env_count) {
    auto* obj = static_cast<ClosureObject*>(
        ::operator new(sizeof(ClosureObject) + env_count * sizeof(Value)));
    new (obj) ClosureObject(func, env_count);
    return obj;
}

GenericObject* GenericObject::create(Size num_fields) {
    auto* obj = static_cast<GenericObject*>(
        ::operator new(sizeof(GenericObject) + num_fields * sizeof(Value)));
    new (obj) GenericObject(num_fields);
    return obj;
}

// ============================================================================
// FRAME IMPLEMENTATION
// ============================================================================

void Frame::dump(std::ostream& os) const {
    os << "Frame {\n";
    os << "  ip: " << (void*)ip_ << "\n";
    os << "  function: " << (function ? function->name : "null") << "\n";
    os << "  stack_height: " << stack_height << "\n";
    os << "  line: " << line_number << "\n";
    if (source_file) {
        os << "  file: " << source_file << "\n";
    }
    os << "}\n";
}

// ============================================================================
// INLINE CACHE IMPLEMENTATION
// ============================================================================

void* InlineCache::lookup(std::uintptr_t type_id) {
    for (const auto& entry : entries_) {
        if (entry.matches(type_id)) {
            return entry.method_ptr;
        }
    }
    return nullptr;
}

void InlineCache::update(std::uintptr_t type_id, void* method_ptr) {
    // Find empty slot or LRU replacement
    std::size_t slot = next_slot_++ % CACHE_SIZE;
    entries_[slot] = CacheEntry(type_id, method_ptr, 0);
}

void InlineCache::clear() {
    entries_.fill(CacheEntry{});
    next_slot_ = 0;
}

InlineCache::LookupResult InlineCache::find_or_compute(
    std::uintptr_t type_id,
    std::function<void*()> computer) {
    
    // Check cache first
    for (std::size_t i = 0; i < CACHE_SIZE; ++i) {
        if (entries_[i].matches(type_id)) {
            return {entries_[i].method_ptr, true, i};
        }
    }
    
    // Cache miss - compute and update
    void* method = computer();
    update(type_id, method);
    return {method, false, next_slot_ % CACHE_SIZE};
}

// ============================================================================
// VM IMPLEMENTATION
// ============================================================================

VM::VM() : VM(VMConfig{}) {}

VM::VM(const VMConfig& config) 
    : config_(config)
    , current_frame_(nullptr)
    , ip_(nullptr)
    , current_coroutine_(nullptr)
{
    operand_stack_.reserve(1024);
    frames_.reserve(64);
    init_dispatch();
}

VM::~VM() {
    // Clean up coroutines
    for (auto* coro : coroutines_) {
        coro->release();
    }
}

void VM::init_dispatch() {
    dispatch_table_.fill(nullptr);
    
    // Control flow
    dispatch_table_[static_cast<std::size_t>(Opcode::HALT)]       = &VM::op_HALT;
    dispatch_table_[static_cast<std::size_t>(Opcode::NOP)]         = &VM::op_NOP;
    dispatch_table_[static_cast<std::size_t>(Opcode::YIELD)]       = &VM::op_YIELD;
    dispatch_table_[static_cast<std::size_t>(Opcode::RESUME)]      = &VM::op_RESUME;
    dispatch_table_[static_cast<std::size_t>(Opcode::SUSPEND)]    = &VM::op_SUSPEND;
    dispatch_table_[static_cast<std::size_t>(Opcode::TRY_ENTER)]  = &VM::op_TRY_ENTER;
    dispatch_table_[static_cast<std::size_t>(Opcode::TRY_EXIT)]    = &VM::op_TRY_EXIT;
    dispatch_table_[static_cast<std::size_t>(Opcode::THROW)]      = &VM::op_THROW;
    
    // Stack operations
    dispatch_table_[static_cast<std::size_t>(Opcode::POP)]         = &VM::op_POP;
    dispatch_table_[static_cast<std::size_t>(Opcode::DUP)]        = &VM::op_DUP;
    dispatch_table_[static_cast<std::size_t>(Opcode::SWAP)]       = &VM::op_SWAP;
    dispatch_table_[static_cast<std::size_t>(Opcode::ROT)]        = &VM::op_ROT;
    dispatch_table_[static_cast<std::size_t>(Opcode::DEPTH)]       = &VM::op_DEPTH;
    
    // Load instructions
    dispatch_table_[static_cast<std::size_t>(Opcode::LOAD_I32)]    = &VM::op_LOAD_I32;
    dispatch_table_[static_cast<std::size_t>(Opcode::LOAD_I64)]   = &VM::op_LOAD_I64;
    dispatch_table_[static_cast<std::size_t>(Opcode::LOAD_F32)]   = &VM::op_LOAD_F32;
    dispatch_table_[static_cast<std::size_t>(Opcode::LOAD_F64)]   = &VM::op_LOAD_F64;
    dispatch_table_[static_cast<std::size_t>(Opcode::LOAD_SMALL)]  = &VM::op_LOAD_SMALL;
    dispatch_table_[static_cast<std::size_t>(Opcode::LOAD_LARGE)]  = &VM::op_LOAD_LARGE;
    
    // Store instructions
    dispatch_table_[static_cast<std::size_t>(Opcode::STORE_LOCAL)]  = &VM::op_STORE_LOCAL;
    dispatch_table_[static_cast<std::size_t>(Opcode::STORE_GLOBAL)] = &VM::op_STORE_GLOBAL;
    
    // Integer arithmetic
    dispatch_table_[static_cast<std::size_t>(Opcode::IADD)]        = &VM::op_IADD;
    dispatch_table_[static_cast<std::size_t>(Opcode::ISUB)]       = &VM::op_ISUB;
    dispatch_table_[static_cast<std::size_t>(Opcode::IMUL)]       = &VM::op_IMUL;
    dispatch_table_[static_cast<std::size_t>(Opcode::IDIV)]       = &VM::op_IDIV;
    dispatch_table_[static_cast<std::size_t>(Opcode::IMOD)]       = &VM::op_IMOD;
    dispatch_table_[static_cast<std::size_t>(Opcode::INEG)]       = &VM::op_INEG;
    
    // Float arithmetic
    dispatch_table_[static_cast<std::size_t>(Opcode::FADD)]        = &VM::op_FADD;
    dispatch_table_[static_cast<std::size_t>(Opcode::FSUB)]       = &VM::op_FSUB;
    dispatch_table_[static_cast<std::size_t>(Opcode::FMUL)]       = &VM::op_FMUL;
    dispatch_table_[static_cast<std::size_t>(Opcode::FDIV)]       = &VM::op_FDIV;
    dispatch_table_[static_cast<std::size_t>(Opcode::FNEG)]       = &VM::op_FNEG;
    dispatch_table_[static_cast<std::size_t>(Opcode::FSQRT)]     = &VM::op_FSQRT;
    
    // Bitwise operations
    dispatch_table_[static_cast<std::size_t>(Opcode::BAND)]       = &VM::op_BAND;
    dispatch_table_[static_cast<std::size_t>(Opcode::BOR)]        = &VM::op_BOR;
    dispatch_table_[static_cast<std::size_t>(Opcode::BXOR)]       = &VM::op_BXOR;
    dispatch_table_[static_cast<std::size_t>(Opcode::BNOT)]       = &VM::op_BNOT;
    dispatch_table_[static_cast<std::size_t>(Opcode::BSHL)]       = &VM::op_BSHL;
    dispatch_table_[static_cast<std::size_t>(Opcode::BSHR)]       = &VM::op_BSHR;
    
    // Comparison
    dispatch_table_[static_cast<std::size_t>(Opcode::IEQ)]        = &VM::op_IEQ;
    dispatch_table_[static_cast<std::size_t>(Opcode::INE)]        = &VM::op_INE;
    dispatch_table_[static_cast<std::size_t>(Opcode::ILT)]        = &VM::op_ILT;
    dispatch_table_[static_cast<std::size_t>(Opcode::ILE)]        = &VM::op_ILE;
    dispatch_table_[static_cast<std::size_t>(Opcode::IGT)]        = &VM::op_IGT;
    dispatch_table_[static_cast<std::size_t>(Opcode::IGE)]       = &VM::op_IGE;
    dispatch_table_[static_cast<std::size_t>(Opcode::FEQ)]       = &VM::op_FEQ;
    dispatch_table_[static_cast<std::size_t>(Opcode::FLT)]        = &VM::op_FLT;
    
    // Jump instructions
    dispatch_table_[static_cast<std::size_t>(Opcode::JMP)]        = &VM::op_JMP;
    dispatch_table_[static_cast<std::size_t>(Opcode::JMP_TRUE)]   = &VM::op_JMP_TRUE;
    dispatch_table_[static_cast<std::size_t>(Opcode::JMP_FALSE)]  = &VM::op_JMP_FALSE;
    dispatch_table_[static_cast<std::size_t>(Opcode::JMP_NULL)]  = &VM::op_JMP_NULL;
    dispatch_table_[static_cast<std::size_t>(Opcode::JMP_EQ)]     = &VM::op_JMP_EQ;
    dispatch_table_[static_cast<std::size_t>(Opcode::JMP_NE)]     = &VM::op_JMP_NE;
    
    // Function operations
    dispatch_table_[static_cast<std::size_t>(Opcode::CALL)]       = &VM::op_CALL;
    dispatch_table_[static_cast<std::size_t>(Opcode::RET)]        = &VM::op_RET;
    dispatch_table_[static_cast<std::size_t>(Opcode::CLOSURE)]    = &VM::op_CLOSURE;
    
    // Object operations
    dispatch_table_[static_cast<std::size_t>(Opcode::NEWOBJ)]     = &VM::op_NEWOBJ;
    dispatch_table_[static_cast<std::size_t>(Opcode::GETFIELD)]  = &VM::op_GETFIELD;
    dispatch_table_[static_cast<std::size_t>(Opcode::SETFIELD)]  = &VM::op_SETFIELD;
    
    // Array operations
    dispatch_table_[static_cast<std::size_t>(Opcode::NEWARRAY)]  = &VM::op_NEWARRAY;
    dispatch_table_[static_cast<std::size_t>(Opcode::GETELEM)]   = &VM::op_GETELEM;
    dispatch_table_[static_cast<std::size_t>(Opcode::SETELEM)]   = &VM::op_SETELEM;
    dispatch_table_[static_cast<std::size_t>(Opcode::ARRAY_LEN)]  = &VM::op_ARRAY_LEN;
    
    // Type operations
    dispatch_table_[static_cast<std::size_t>(Opcode::IS_NULL)]   = &VM::op_IS_NULL;
    dispatch_table_[static_cast<std::size_t>(Opcode::IS_TYPE)]   = &VM::op_IS_TYPE;
    dispatch_table_[static_cast<std::size_t>(Opcode::AS_INT)]    = &VM::op_AS_INT;
    dispatch_table_[static_cast<std::size_t>(Opcode::AS_FLOAT)]  = &VM::op_AS_FLOAT;
    dispatch_table_[static_cast<std::size_t>(Opcode::TYPEOF)]    = &VM::op_TYPEOF;
    
    // SIMD operations
    dispatch_table_[static_cast<std::size_t>(Opcode::SIMD_ADD_F)] = &VM::op_SIMD_ADD_F;
    dispatch_table_[static_cast<std::size_t>(Opcode::SIMD_MUL_F)] = &VM::op_SIMD_MUL_F;
    
    // GC operations
    dispatch_table_[static_cast<std::size_t>(Opcode::GC_ALLOC)]  = &VM::op_GC_ALLOC;
    dispatch_table_[static_cast<std::size_t>(Opcode::GC_WRITE_BARRIER)] = &VM::op_GC_WRITE_BARRIER;
    
    // Debug operations
    dispatch_table_[static_cast<std::size_t>(Opcode::BREAKPOINT)]  = &VM::op_BREAKPOINT;
    dispatch_table_[static_cast<std::size_t>(Opcode::PROFILE_ENTER)] = &VM::op_PROFILE_ENTER;
    dispatch_table_[static_cast<std::size_t>(Opcode::PROFILE_EXIT)] = &VM::op_PROFILE_EXIT;
}

// ============================================================================
// EXECUTION ENGINE
// ============================================================================

Result<Value> VM::execute(const BytecodeFunction& func) {
    return execute(func.data(), func.size());
}

Result<Value> VM::execute(const UInt8* bytecode, std::size_t len) {
    // Set up initial frame
    Frame frame;
    frame.ip_ = bytecode;
    frame.function = nullptr;
    frame.stack_base = operand_stack_.data() + operand_stack_.size();
    frame.closure = nullptr;
    frame.parent = current_frame_;
    
    ip_ = bytecode;
    current_frame_ = &frame;
    
    // Run until HALT
    try {
        run();
        if (operand_stack_.empty()) {
            return kUndefined;
        }
        return stack_pop();
    } catch (const std::exception& e) {
        return make_error_code(1); // Generic error
    }
}

void VM::execute_one() {
    Opcode op = static_cast<Opcode>(*ip_++);
    auto handler = dispatch_table_[static_cast<std::size_t>(op)];
    
    if (handler) {
        (this->*handler)();
    } else {
        // Unimplemented opcode - could trigger error
        std::cerr << "Unimplemented opcode: " << static_cast<int>(op) << std::endl;
        op_HALT();
    }
}

void VM::run() {
    while (true) {
        Opcode op = static_cast<Opcode>(*ip_++);
        
        switch (op) {
            // These are hot cases - inline them
            case Opcode::HALT:
                return;
                
            case Opcode::NOP:
                break;
                
            case Opcode::POP: {
                stack_pop();
                break;
            }
            
            case Opcode::DUP: {
                Value v = stack_top();
                stack_push(v);
                break;
            }
                
            case Opcode::IADD: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a + b));
                break;
            }
                
            case Opcode::ISUB: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a - b));
                break;
            }
                
            case Opcode::IMUL: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a * b));
                break;
            }
                
            case Opcode::IDIV: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                if (b == 0) throw_exception(Value{0}); // Division by zero
                stack_push(Value(a / b));
                break;
            }
                
            case Opcode::FADD: {
                auto b = stack_pop().as_float();
                auto a = stack_pop().as_float();
                stack_push(Value(a + b));
                break;
            }
                
            case Opcode::FSUB: {
                auto b = stack_pop().as_float();
                auto a = stack_pop().as_float();
                stack_push(Value(a - b));
                break;
            }
                
            case Opcode::FMUL: {
                auto b = stack_pop().as_float();
                auto a = stack_pop().as_float();
                stack_push(Value(a * b));
                break;
            }
                
            case Opcode::FDIV: {
                auto b = stack_pop().as_float();
                auto a = stack_pop().as_float();
                stack_push(Value(a / b));
                break;
            }
                
            case Opcode::IEQ: {
                auto b = stack_pop();
                auto a = stack_pop();
                stack_push(Value(a.equals(b)));
                break;
            }
                
            case Opcode::INE: {
                auto b = stack_pop();
                auto a = stack_pop();
                stack_push(Value(!a.equals(b)));
                break;
            }
                
            case Opcode::ILT: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a < b));
                break;
            }
                
            case Opcode::ILE: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a <= b));
                break;
            }
                
            case Opcode::IGT: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a > b));
                break;
            }
                
            case Opcode::IGE: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a >= b));
                break;
            }
                
            case Opcode::FEQ: {
                auto b = stack_pop().as_float();
                auto a = stack_pop().as_float();
                stack_push(Value(a == b));
                break;
            }
                
            case Opcode::FLT: {
                auto b = stack_pop().as_float();
                auto a = stack_pop().as_float();
                stack_push(Value(a < b));
                break;
            }
                
            case Opcode::JMP: {
                Int32 offset = read_i32(ip_);
                ip_ += offset;
                break;
            }
                
            case Opcode::JMP_TRUE: {
                Int32 offset = read_i32(ip_);
                if (stack_pop().to_bool()) {
                    ip_ += offset;
                }
                break;
            }
                
            case Opcode::JMP_FALSE: {
                Int32 offset = read_i32(ip_);
                if (!stack_pop().to_bool()) {
                    ip_ += offset;
                }
                break;
            }
                
            case Opcode::LOAD_I32: {
                Int32 val = read_i32(ip_);
                stack_push(Value(val));
                break;
            }
                
            case Opcode::LOAD_I64: {
                Int64 val = read_i64(ip_);
                stack_push(Value(val));
                break;
            }
                
            case Opcode::LOAD_F32: {
                Float32 val = read_f32(ip_);
                stack_push(Value(val));
                break;
            }
                
            case Opcode::LOAD_F64: {
                Float64 val = read_f64(ip_);
                stack_push(Value(val));
                break;
            }
                
            case Opcode::LOAD_SMALL: {
                UInt8 idx = *ip_++;
                stack_push(constant(idx).value);
                break;
            }
                
            case Opcode::SWAP: {
                auto a = stack_pop();
                auto b = stack_pop();
                stack_push(a);
                stack_push(b);
                break;
            }
                
            case Opcode::ROT: {
                auto c = stack_pop();
                auto b = stack_pop();
                auto a = stack_pop();
                stack_push(c);
                stack_push(a);
                stack_push(b);
                break;
            }
                
            case Opcode::DEPTH: {
                stack_push(Value(static_cast<Int64>(stack_depth())));
                break;
            }
                
            case Opcode::STORE_LOCAL: {
                UInt8 idx = *ip_++;
                Value v = stack_pop();
                current_frame_->locals[idx] = v;
                break;
            }
                
            case Opcode::INEG: {
                auto a = stack_pop().as_int();
                stack_push(Value(-a));
                break;
            }
                
            case Opcode::FNEG: {
                auto a = stack_pop().as_float();
                stack_push(Value(-a));
                break;
            }
                
            case Opcode::FSQRT: {
                auto a = stack_pop().as_float();
                stack_push(Value(std::sqrt(a)));
                break;
            }
                
            case Opcode::BAND: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a & b));
                break;
            }
                
            case Opcode::BOR: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a | b));
                break;
            }
                
            case Opcode::BXOR: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a ^ b));
                break;
            }
                
            case Opcode::BNOT: {
                auto a = stack_pop().as_int();
                stack_push(Value(~a));
                break;
            }
                
            case Opcode::BSHL: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a << b));
                break;
            }
                
            case Opcode::BSHR: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a >> b));
                break;
            }
                
            case Opcode::IMOD: {
                auto b = stack_pop().as_int();
                auto a = stack_pop().as_int();
                stack_push(Value(a % b));
                break;
            }
                
            case Opcode::NEWARRAY: {
                auto size = stack_pop().as_int();
                auto* arr = ArrayObject::create(static_cast<Size>(size));
                stack_push(Value{HeapPtr{arr}});
                break;
            }
                
            case Opcode::GETELEM: {
                auto idx = stack_pop().as_int();
                auto arr_val = stack_pop();
                if (!arr_val.is_array()) {
                    throw_exception(Value{0});
                    break;
                }
                auto* arr = arr_val.heap_val.as<ArrayObject>();
                stack_push(arr->get(static_cast<Size>(idx)));
                break;
            }
                
            case Opcode::SETELEM: {
                auto val = stack_pop();
                auto idx = stack_pop().as_int();
                auto arr_val = stack_pop();
                if (!arr_val.is_array()) {
                    throw_exception(Value{0});
                    break;
                }
                auto* arr = arr_val.heap_val.as<ArrayObject>();
                arr->get(static_cast<Size>(idx)) = val;
                break;
            }
                
            case Opcode::ARRAY_LEN: {
                auto arr_val = stack_pop();
                if (arr_val.is_array()) {
                    auto* arr = arr_val.heap_val.as<ArrayObject>();
                    stack_push(Value{static_cast<Int64>(arr->length)});
                } else if (arr_val.is_string()) {
                    auto* str = arr_val.heap_val.as<StringObject>();
                    stack_push(Value{static_cast<Int64>(str->length)});
                } else {
                    stack_push(kUndefined);
                }
                break;
            }
                
            case Opcode::NEWOBJ: {
                UInt8 num_fields = *ip_++;
                auto* obj = GenericObject::create(num_fields);
                stack_push(Value{HeapPtr{obj}});
                break;
            }
                
            case Opcode::GETFIELD: {
                UInt8 field_idx = *ip_++;
                auto obj_val = stack_pop();
                if (!obj_val.is_object()) {
                    throw_exception(Value{0});
                    break;
                }
                auto* obj = obj_val.heap_val.as<GenericObject>();
                stack_push(obj->get_field(field_idx));
                break;
            }
                
            case Opcode::SETFIELD: {
                auto val = stack_pop();
                UInt8 field_idx = *ip_++;
                auto obj_val = stack_pop();
                if (!obj_val.is_object()) {
                    throw_exception(Value{0});
                    break;
                }
                auto* obj = obj_val.heap_val.as<GenericObject>();
                obj->get_field(field_idx) = val;
                break;
            }
                
            case Opcode::IS_NULL: {
                auto v = stack_pop();
                stack_push(Value(v.is_null()));
                break;
            }
                
            case Opcode::TYPEOF: {
                auto v = stack_pop();
                stack_push(Value{static_cast<Int64>(static_cast<int>(v.tag()))});
                break;
            }
                
            case Opcode::AS_INT: {
                auto v = stack_pop();
                stack_push(Value{v.to_int()});
                break;
            }
                
            case Opcode::AS_FLOAT: {
                auto v = stack_pop();
                stack_push(Value{v.to_float()});
                break;
            }
                
            case Opcode::THROW: {
                op_THROW();
                break;
            }
                
            case Opcode::CALL: {
                op_CALL();
                break;
            }
                
            case Opcode::RET: {
                op_RET();
                break;
            }
                
            case Opcode::CLOSURE: {
                op_CLOSURE();
                break;
            }
                
            case Opcode::YIELD: {
                op_YIELD();
                break;
            }
                
            case Opcode::RESUME: {
                op_RESUME();
                break;
            }
                
            case Opcode::BREAKPOINT: {
                op_BREAKPOINT();
                break;
            }
                
            case Opcode::PROFILE_ENTER: {
                op_PROFILE_ENTER();
                break;
            }
                
            case Opcode::PROFILE_EXIT: {
                op_PROFILE_EXIT();
                break;
            }
                
            default:
                // Fall through to handler dispatch
                {
                    auto handler = dispatch_table_[static_cast<std::size_t>(op)];
                    if (handler) {
                        (this->*handler)();
                    } else {
                        std::cerr << "Unknown opcode: " << static_cast<int>(op) << std::endl;
                        return;
                    }
                }
                break;
        }
    }
}

void VM::halt() {
    // Will be caught by run() loop
}

// ============================================================================
// STACK OPERATIONS
// ============================================================================

void VM::stack_push(Value v) {
    if (operand_stack_.size() >= config_.MAX_STACK_DEPTH) {
        throw_exception(Value{0}); // Stack overflow
        return;
    }
    operand_stack_.push_back(v);
}

Value VM::stack_pop() {
    if (operand_stack_.empty()) {
        return kUndefined;
    }
    Value v = operand_stack_.back();
    operand_stack_.pop_back();
    return v;
}

Value& VM::stack_top() {
    static Value dummy;
    if (operand_stack_.empty()) return dummy;
    return operand_stack_.back();
}

Value& VM::stack_peek(Index idx) {
    static Value dummy;
    if (idx >= operand_stack_.size()) return dummy;
    return operand_stack_[operand_stack_.size() - 1 - idx];
}

void VM::stack_clear() {
    operand_stack_.clear();
}

// ============================================================================
// FRAME OPERATIONS
// ============================================================================

void VM::push_frame(const Frame& frame) {
    frames_.push_back(frame);
    current_frame_ = &frames_.back();
}

Value VM::pop_frame() {
    if (frames_.empty()) return kUndefined;
    
    Value result = kUndefined;
    if (!operand_stack_.empty()) {
        result = operand_stack_.back();
        operand_stack_.pop_back();
    }
    
    frames_.pop_back();
    current_frame_ = frames_.empty() ? nullptr : &frames_.back();
    
    return result;
}

// ============================================================================
// GLOBAL VARIABLES
// ============================================================================

Value VM::get_global(const std::string& name) const {
    auto it = globals_.find(name);
    if (it != globals_.end()) return it->second;
    return kUndefined;
}

void VM::set_global(const std::string& name, Value v) {
    globals_[name] = v;
}

bool VM::has_global(const std::string& name) const {
    return globals_.contains(name);
}

// ============================================================================
// INLINE CACHE
// ============================================================================

void VM::ensure_caches(Size count) {
    if (inline_caches_.size() < count) {
        inline_caches_.resize(count);
    }
}

void* VM::lookup_method(std::uintptr_t type_id, Size cache_id,
                       std::function<void*()> slow_path) {
    if (cache_id >= inline_caches_.size()) {
        ensure_caches(cache_id + 1);
    }
    
    auto& cache = inline_caches_[cache_id];
    void* result = cache.lookup(type_id);
    
    if (result) return result;
    
    result = slow_path();
    cache.update(type_id, result);
    return result;
}

// ============================================================================
// EXCEPTION HANDLING
// ============================================================================

void VM::throw_exception(Value exc) {
    ExceptionRecord rec;
    rec.exception = exc;
    rec.stack_height = stack_depth();
    exception_stack_.push(rec);
    
    // Find handler
    if (!handle_exception()) {
        // No handler found - propagate
        std::rethrow_exception(std::current_exception());
    }
}

void VM::rethrow() {
    if (exception_stack_.empty()) return;
    auto rec = exception_stack_.pop();
    throw_exception(rec.exception);
}

bool VM::handle_exception() {
    // Pop frames until we find a handler
    // Simplified - just restore stack
    if (exception_stack_.empty()) return false;
    
    auto rec = exception_stack_.pop();
    
    // Truncate stack
    while (operand_stack_.size() > rec.stack_height) {
        operand_stack_.pop_back();
    }
    
    // Push exception and jump to handler
    operand_stack_.push_back(rec.exception);
    if (rec.handler_ip) {
        ip_ = rec.handler_ip;
        return true;
    }
    
    return false;
}

void VM::push_handler(const UInt8* handler_ip) {
    ExceptionRecord rec;
    rec.handler_ip = handler_ip;
    rec.stack_height = stack_depth();
    exception_stack_.push(rec);
}

void VM::pop_handler() {
    if (!exception_stack_.empty()) {
        exception_stack_.pop();
    }
}

// ============================================================================
// COROUTINE SUPPORT
// ============================================================================

CoroutineObject* VM::create_coroutine(const BytecodeFunction& func) {
    auto* coro = new CoroutineObject();
    coro->function = nullptr; // Would be set from func
    coroutines_.push_back(coro);
    return coro;
}

Result<Value> VM::resume_coroutine(CoroutineObject* coro) {
    if (coro->state != CoroutineState::SUSPENDED &&
        coro->state != CoroutineState::CREATED) {
        return make_error_code(1);
    }
    
    coro->state = CoroutineState::RUNNING;
    current_coroutine_ = coro;
    
    // Simplified - just run the coroutine function
    // In practice, would need to save/restore full state
    return Result<Value>(kUndefined);
}

void VM::yield(Value result) {
    if (!current_coroutine_) return;
    
    current_coroutine_->state = CoroutineState::SUSPENDED;
    current_coroutine_->result.push_back(result);
    current_coroutine_ = nullptr;
    
    // Jump back to resume point
    // Simplified - in practice, would save full frame state
}

// ============================================================================
// GC INTEGRATION
// ============================================================================

void VM::register_root(Value* ptr) {
    root_stack_.push_back(*ptr);
}

void VM::unregister_root(Value* ptr) {
    // Find and remove from root stack
    for (auto it = root_stack_.begin(); it != root_stack_.end(); ++it) {
        if (&(*it) == ptr) {
            root_stack_.erase(it);
            break;
        }
    }
}

void VM::write_barrier(Value* slot, Value new_val) {
    // In generational GC, we need to track cross-generational pointers
    // This is a simplified version
    *slot = new_val;
}

// ============================================================================
// PROFILING
// ============================================================================

void VM::record_execution(std::uint64_t cycles) {
    profile_.execution_count.fetch_add(1, std::memory_order_relaxed);
    profile_.total_cycles.fetch_add(cycles, std::memory_order_relaxed);
}

// ============================================================================
// SIMD BATCH PROCESSING
// ============================================================================

void VM::simd_process_batch(SimdVec256* dest, const SimdVec256* src,
                          std::size_t count, Opcode op) {
#if WCLANG_AVX2
    switch (op) {
        case Opcode::SIMD_ADD_F:
            for (std::size_t i = 0; i < count; ++i) {
                dest[i] = _mm256_add_pd(src[0 + i], src[count + i]);
            }
            break;
        case Opcode::SIMD_MUL_F:
            for (std::size_t i = 0; i < count; ++i) {
                dest[i] = _mm256_mul_pd(src[0 + i], src[count + i]);
            }
            break;
        default:
            break;
    }
#elif WCLANG_SSE41
    for (std::size_t i = 0; i < count; ++i) {
        dest[i] = _mm_add_pd(src[0 + i], src[count + i]);
    }
#endif
}

// ============================================================================
// MEMORY ALLOCATION
// ============================================================================

void* VM::allocate(std::size_t size) {
    // In practice, this would integrate with the GC
    return ::operator new(size);
}

void* VM::allocate_typed(TypeTag tag, std::size_t size) {
    void* ptr = allocate(size);
    // Would set up object header with type
    return ptr;
}

// ============================================================================
// DEBUG SUPPORT
// ============================================================================

void VM::dump_state(std::ostream& os) const {
    os << "=== VM State ===\n";
    os << "Stack depth: " << operand_stack_.size() << "\n";
    os << "Frames: " << frames_.size() << "\n";
    
    if (current_frame_) {
        os << "Current IP: " << (void*)current_frame_->ip_ << "\n";
    }
    
    os << "\n=== Stack ===\n";
    for (std::size_t i = 0; i < operand_stack_.size(); ++i) {
        os << "[" << i << "] " << operand_stack_[i].to_string() << "\n";
    }
}

void VM::dump_stack(std::ostream& os) const {
    dump_state(os);
}

void VM::dump_frames(std::ostream& os) const {
    os << "=== Call Frames ===\n";
    for (std::size_t i = 0; i < frames_.size(); ++i) {
        os << "Frame " << i << ":\n";
        frames_[i].dump(os);
    }
}

// ============================================================================
// INSTRUCTION HANDLERS
// ============================================================================

#define DEFINE_OP(op) void VM::op_##op()

// Control flow
DEFINE_OP(HALT) {
    halt();
}

DEFINE_OP(NOP) {
    // No operation
}

DEFINE_OP(YIELD) {
    yield();
}

DEFINE_OP(RESUME) {
    auto coro_val = stack_pop();
    if (coro_val.is_object()) {
        auto* coro = coro_val.heap_val.as<CoroutineObject>();
        auto result = resume_coroutine(coro);
        if (result) {
            stack_push(*result);
        }
    }
}

DEFINE_OP(SUSPEND) {
    yield();
}

DEFINE_OP(TRY_ENTER) {
    UInt32 handler_pc = read_u32(ip_);
    push_handler(ip_ + handler_pc);
}

DEFINE_OP(TRY_EXIT) {
    pop_handler();
}

DEFINE_OP(THROW) {
    throw_exception(stack_pop());
}

// Stack operations
DEFINE_OP(POP) {
    stack_pop();
}

DEFINE_OP(DUP) {
    Value v = stack_top();
    stack_push(v);
}

DEFINE_OP(SWAP) {
    auto a = stack_pop();
    auto b = stack_pop();
    stack_push(a);
    stack_push(b);
}

DEFINE_OP(ROT) {
    auto c = stack_pop();
    auto b = stack_pop();
    auto a = stack_pop();
    stack_push(c);
    stack_push(a);
    stack_push(b);
}

DEFINE_OP(DEPTH) {
    stack_push(Value(static_cast<Int64>(stack_depth())));
}

// Load instructions
DEFINE_OP(LOAD_I32) {
    Int32 val = read_i32(ip_);
    stack_push(Value(val));
}

DEFINE_OP(LOAD_I64) {
    Int64 val = read_i64(ip_);
    stack_push(Value(val));
}

DEFINE_OP(LOAD_F32) {
    Float32 val = read_f32(ip_);
    stack_push(Value(val));
}

DEFINE_OP(LOAD_F64) {
    Float64 val = read_f64(ip_);
    stack_push(Value(val));
}

DEFINE_OP(LOAD_SMALL) {
    UInt8 idx = *ip_++;
    stack_push(constant(idx).value);
}

DEFINE_OP(LOAD_LARGE) {
    UInt32 idx = read_u32(ip_);
    stack_push(constant(idx).value);
}

// Store instructions
DEFINE_OP(STORE_LOCAL) {
    UInt8 idx = *ip_++;
    Value v = stack_pop();
    current_frame_->locals[idx] = v;
}

DEFINE_OP(STORE_GLOBAL) {
    auto name_val = stack_pop();
    auto v = stack_pop();
    if (name_val.is_string()) {
        auto* name = name_val.heap_val.as<StringObject>();
        set_global(std::string(name->data, name->length), v);
    }
}

// Integer arithmetic
DEFINE_OP(IADD) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a + b));
}

DEFINE_OP(ISUB) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a - b));
}

DEFINE_OP(IMUL) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a * b));
}

DEFINE_OP(IDIV) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    if (b == 0) {
        throw_exception(Value{0});
        return;
    }
    stack_push(Value(a / b));
}

DEFINE_OP(IMOD) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    if (b == 0) {
        throw_exception(Value{0});
        return;
    }
    stack_push(Value(a % b));
}

DEFINE_OP(INEG) {
    auto a = stack_pop().as_int();
    stack_push(Value(-a));
}

// Float arithmetic
DEFINE_OP(FADD) {
    auto b = stack_pop().as_float();
    auto a = stack_pop().as_float();
    stack_push(Value(a + b));
}

DEFINE_OP(FSUB) {
    auto b = stack_pop().as_float();
    auto a = stack_pop().as_float();
    stack_push(Value(a - b));
}

DEFINE_OP(FMUL) {
    auto b = stack_pop().as_float();
    auto a = stack_pop().as_float();
    stack_push(Value(a * b));
}

DEFINE_OP(FDIV) {
    auto b = stack_pop().as_float();
    auto a = stack_pop().as_float();
    stack_push(Value(a / b));
}

DEFINE_OP(FNEG) {
    auto a = stack_pop().as_float();
    stack_push(Value(-a));
}

DEFINE_OP(FSQRT) {
    auto a = stack_pop().as_float();
    stack_push(Value(std::sqrt(a)));
}

// Bitwise operations
DEFINE_OP(BAND) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a & b));
}

DEFINE_OP(BOR) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a | b));
}

DEFINE_OP(BXOR) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a ^ b));
}

DEFINE_OP(BNOT) {
    auto a = stack_pop().as_int();
    stack_push(Value(~a));
}

DEFINE_OP(BSHL) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a << b));
}

DEFINE_OP(BSHR) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a >> b));
}

// Comparison operations
DEFINE_OP(IEQ) {
    auto b = stack_pop();
    auto a = stack_pop();
    stack_push(Value(a.equals(b)));
}

DEFINE_OP(INE) {
    auto b = stack_pop();
    auto a = stack_pop();
    stack_push(Value(!a.equals(b)));
}

DEFINE_OP(ILT) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a < b));
}

DEFINE_OP(ILE) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a <= b));
}

DEFINE_OP(IGT) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a > b));
}

DEFINE_OP(IGE) {
    auto b = stack_pop().as_int();
    auto a = stack_pop().as_int();
    stack_push(Value(a >= b));
}

DEFINE_OP(FEQ) {
    auto b = stack_pop().as_float();
    auto a = stack_pop().as_float();
    stack_push(Value(a == b));
}

DEFINE_OP(FLT) {
    auto b = stack_pop().as_float();
    auto a = stack_pop().as_float();
    stack_push(Value(a < b));
}

// Jump instructions
DEFINE_OP(JMP) {
    Int32 offset = read_i32(ip_);
    ip_ += offset;
}

DEFINE_OP(JMP_TRUE) {
    Int32 offset = read_i32(ip_);
    if (stack_pop().to_bool()) {
        ip_ += offset;
    }
}

DEFINE_OP(JMP_FALSE) {
    Int32 offset = read_i32(ip_);
    if (!stack_pop().to_bool()) {
        ip_ += offset;
    }
}

DEFINE_OP(JMP_NULL) {
    Int32 offset = read_i32(ip_);
    if (stack_pop().is_null()) {
        ip_ += offset;
    }
}

DEFINE_OP(JMP_EQ) {
    Int32 offset = read_i32(ip_);
    auto b = stack_pop();
    auto a = stack_pop();
    if (a.equals(b)) {
        ip_ += offset;
    }
}

DEFINE_OP(JMP_NE) {
    Int32 offset = read_i32(ip_);
    auto b = stack_pop();
    auto a = stack_pop();
    if (!a.equals(b)) {
        ip_ += offset;
    }
}

// Function operations
DEFINE_OP(CALL) {
    UInt8 argc = *ip_++;
    UInt8 func_idx = *ip_++;
    
    // Get function from constant pool
    const auto& c = constant(func_idx);
    if (c.kind != Constant::Kind::FUNCTION) {
        throw_exception(Value{0});
        return;
    }
    
    // Create new frame
    Frame frame;
    frame.ip_ = ip_;
    frame.stack_base = operand_stack_.data() + operand_stack_.size() - argc;
    frame.closure = nullptr;
    frame.parent = current_frame_;
    
    // Push return address and new frame
    push_frame(frame);
}

DEFINE_OP(RET) {
    if (frames_.empty()) {
        halt();
        return;
    }
    
    Value result = kUndefined;
    if (!operand_stack_.empty()) {
        result = operand_stack_.back();
    }
    
    pop_frame();
    
    // Result is already on stack if we used RET_VOID
    if (!operand_stack_.empty() && 
        current_frame_ && current_frame_->ip_) {
        // Continue execution at return address
    }
}

DEFINE_OP(CLOSURE) {
    UInt8 func_idx = *ip_++;
    UInt8 env_count = *ip_++;
    
    const auto& c = constant(func_idx);
    if (c.kind != Constant::Kind::FUNCTION) {
        throw_exception(Value{0});
        return;
    }
    
    // Capture values from stack for environment
    std::vector<Value> env(env_count);
    for (UInt8 i = 0; i < env_count; ++i) {
        env[env_count - 1 - i] = stack_pop();
    }
    
    // Create closure
    // Simplified - actual implementation would need function pointer
    auto* clo = new ClosureObject(nullptr, env_count);
    for (UInt8 i = 0; i < env_count; ++i) {
        clo->environment[i] = env[i];
    }
    
    stack_push(Value{HeapPtr{clo}});
}

// Object operations
DEFINE_OP(NEWOBJ) {
    UInt8 num_fields = *ip_++;
    auto* obj = GenericObject::create(num_fields);
    stack_push(Value{HeapPtr{obj}});
}

DEFINE_OP(GETFIELD) {
    UInt8 field_idx = *ip_++;
    auto obj_val = stack_pop();
    
    if (!obj_val.is_object()) {
        throw_exception(Value{0});
        return;
    }
    
    auto* obj = obj_val.heap_val.as<GenericObject>();
    stack_push(obj->get_field(field_idx));
}

DEFINE_OP(SETFIELD) {
    auto val = stack_pop();
    UInt8 field_idx = *ip_++;
    auto obj_val = stack_pop();
    
    if (!obj_val.is_object()) {
        throw_exception(Value{0});
        return;
    }
    
    auto* obj = obj_val.heap_val.as<GenericObject>();
    obj->get_field(field_idx) = val;
}

// Array operations
DEFINE_OP(NEWARRAY) {
    auto size_val = stack_pop();
    Size size = static_cast<Size>(size_val.to_int());
    auto* arr = ArrayObject::create(size);
    stack_push(Value{HeapPtr{arr}});
}

DEFINE_OP(GETELEM) {
    auto idx_val = stack_pop();
    auto arr_val = stack_pop();
    
    if (!arr_val.is_array()) {
        throw_exception(Value{0});
        return;
    }
    
    auto* arr = arr_val.heap_val.as<ArrayObject>();
    Size idx = static_cast<Size>(idx_val.to_int());
    
    if (idx >= arr->length) {
        throw_exception(Value{0});
        return;
    }
    
    stack_push(arr->get(idx));
}

DEFINE_OP(SETELEM) {
    auto val = stack_pop();
    auto idx_val = stack_pop();
    auto arr_val = stack_pop();
    
    if (!arr_val.is_array()) {
        throw_exception(Value{0});
        return;
    }
    
    auto* arr = arr_val.heap_val.as<ArrayObject>();
    Size idx = static_cast<Size>(idx_val.to_int());
    
    if (idx >= arr->length) {
        throw_exception(Value{0});
        return;
    }
    
    arr->get(idx) = val;
}

DEFINE_OP(ARRAY_LEN) {
    auto arr_val = stack_pop();
    
    if (arr_val.is_array()) {
        auto* arr = arr_val.heap_val.as<ArrayObject>();
        stack_push(Value{static_cast<Int64>(arr->length)});
    } else if (arr_val.is_string()) {
        auto* str = arr_val.heap_val.as<StringObject>();
        stack_push(Value{static_cast<Int64>(str->length)});
    } else {
        stack_push(kUndefined);
    }
}

// Type operations
DEFINE_OP(IS_NULL) {
    auto v = stack_pop();
    stack_push(Value(v.is_null()));
}

DEFINE_OP(IS_TYPE) {
    auto type_val = stack_pop();
    auto v = stack_pop();
    // Simplified type check
    stack_push(Value(static_cast<Int64>(v.tag()) == type_val.to_int()));
}

DEFINE_OP(AS_INT) {
    auto v = stack_pop();
    stack_push(Value(v.to_int()));
}

DEFINE_OP(AS_FLOAT) {
    auto v = stack_pop();
    stack_push(Value(v.to_float()));
}

DEFINE_OP(TYPEOF) {
    auto v = stack_pop();
    stack_push(Value{static_cast<Int64>(static_cast<int>(v.tag()))});
}

// SIMD operations
DEFINE_OP(SIMD_ADD_F) {
    UInt32 count = read_u32(ip_);
    // SIMD batch add - simplified
    auto* b_ptr = stack_pop().as_object<SimdVec256>();
    auto* a_ptr = stack_pop().as_object<SimdVec256>();
    auto* dest_ptr = stack_pop().as_object<SimdVec256>();
    
    if (a_ptr && b_ptr && dest_ptr) {
#if WCLANG_AVX2
        for (UInt32 i = 0; i < count; ++i) {
            dest_ptr[i] = _mm256_add_pd(a_ptr[i], b_ptr[i]);
        }
#endif
    }
}

DEFINE_OP(SIMD_MUL_F) {
    UInt32 count = read_u32(ip_);
    auto* b_ptr = stack_pop().as_object<SimdVec256>();
    auto* a_ptr = stack_pop().as_object<SimdVec256>();
    auto* dest_ptr = stack_pop().as_object<SimdVec256>();
    
    if (a_ptr && b_ptr && dest_ptr) {
#if WCLANG_AVX2
        for (UInt32 i = 0; i < count; ++i) {
            dest_ptr[i] = _mm256_mul_pd(a_ptr[i], b_ptr[i]);
        }
#endif
    }
}

// GC operations
DEFINE_OP(GC_ALLOC) {
    UInt32 size = read_u32(ip_);
    auto* ptr = allocate(size);
    stack_push(Value{HeapPtr{ptr}});
}

DEFINE_OP(GC_WRITE_BARRIER) {
    auto new_val = stack_pop();
    auto slot_ptr = stack_pop().as_ptr();
    write_barrier(static_cast<Value*>(slot_ptr), new_val);
}

// Debug operations
DEFINE_OP(BREAKPOINT) {
    // In debug mode, this would trigger a debugger
    // For now, just continue
}

DEFINE_OP(PROFILE_ENTER) {
    if (config_.enable_profiling) {
        // Record function entry
        auto start = std::chrono::high_resolution_clock::now();
        // Would store start time in frame
    }
}

DEFINE_OP(PROFILE_EXIT) {
    if (config_.enable_profiling) {
        // Record function exit and calculate time
    }
}

#undef DEFINE_OP

} // namespace vm
} // namespace wclang
