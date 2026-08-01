/**
 * @file core.hpp
 * @brief WClang Virtual Machine Core - Header
 * 
 * This header defines the core VM infrastructure including:
 * - 256 bytecode opcodes (all categories)
 * - Value type system using std::variant
 * - Call frame and stack management
 * - SIMD batch operations
 * - Polomorphic inline cache (PIC)
 * 
 * @author WClang Team
 * @version 0.1.0
 */

#pragma once

#include <variant>
#include <vector>
#include <array>
#include <stack>
#include <unordered_map>
#include <unordered_set>
#include <optional>
#include <functional>
#include <memory>
#include <string>
#include <cstdint>
#include <cstddef>
#include <type_traits>
#include <concepts>
#include <span>
#include <expected>

#if defined(__x86_64__) || defined(_M_X64)
    #include <immintrin.h>
    #define WCLANG_SSE41 (__SSE4_1__)
    #define WCLANG_AVX2 (__AVX2__)
#else
    #define WCLANG_SSE41 0
    #define WCLANG_AVX2 0
#endif

namespace wclang {
namespace vm {

// ============================================================================
// FORWARD DECLARATIONS
// ============================================================================

struct Value;
struct Object;
struct Array;
struct Function;
struct Closure;
struct String;
struct Tuple;
struct Coroutine;
struct Type;

// ============================================================================
// TYPE DEFINITIONS
// ============================================================================

using Int8   = std::int8_t;
using Int16  = std::int16_t;
using Int32  = std::int32_t;
using Int64  = std::int64_t;
using UInt8  = std::uint8_t;
using UInt16 = std::uint16_t;
using UInt32 = std::uint32_t;
using UInt64 = std::uint64_t;
using Float32 = float;
using Float64 = double;
using Size   = std::size_t;
using Index  = std::size_t;

// ============================================================================
// OPCODE ENUMERATION (256 opcodes organized by category)
// ============================================================================

/**
 * @brief Complete opcode enumeration for WClang VM
 * 
 * Organized into categories:
 * - 0x00-0x0F: Control flow (HALT, NOP, JMP, CALL, RET)
 * - 0x10-0x1F: Stack operations (POP, DUP, SWAP, ROT)
 * - 0x20-0x2F: Local variable access (LOAD, STORE)
 * - 0x30-0x3F: Constant loading (LDC, LDNULL, LDFALSE, LDTRUE)
 * - 0x40-0x4F: Integer arithmetic (ADD, SUB, MUL, DIV, MOD, NEG)
 * - 0x50-0x5F: Float arithmetic (FADD, FSUB, FMUL, FDIV, FNEG)
 * - 0x60-0x6F: Bitwise operations (AND, OR, XOR, NOT, SHL, SHR)
 * - 0x70-0x7F: Comparison operations (CMP, EQ, NE, LT, GT, LE, GE)
 * - 0x80-0x8F: Jump instructions (JE, JNE, JLT, JGT, JLE, JGE)
 * - 0x90-0x9F: Object operations (NEWOBJ, GETFIELD, SETFIELD)
 * - 0xA0-0xAF: Array operations (NEWARRAY, GETELEM, SETELEM, LEN)
 * - 0xB0-0xBF: String operations (CONCAT, SUBSTR, INDEXOF)
 * - 0xC0-0xCF: Function/closure operations (CLOSURE, CALL, TAILCALL)
 * - 0xD0-0xDF: Type operations (IS, AS, TYPEOF, CHECKCAST)
 * - 0xE0-0xEF: SIMD operations (SIMD_ADD, SIMD_MUL, etc.)
 * - 0xF0-0xFF: GC, async, and debug operations
 */
enum class Opcode : UInt8 {
    // ========================================================================
    // CONTROL FLOW (0x00-0x0F)
    // ========================================================================
    HALT        = 0x00,  ///< Terminate execution normally
    NOP         = 0x01,  ///< No operation
    YIELD       = 0x02,  ///< Yield coroutine execution
    RESUME      = 0x03,  ///< Resume coroutine
    SUSPEND     = 0x04,  ///< Suspend current coroutine
    AWAIT       = 0x05,  ///< Await async operation
    SPAWN       = 0x06,  ///< Spawn new coroutine
    JOIN        = 0x07,  ///< Join with coroutine
    TRY_ENTER   = 0x08,  ///< Enter try block
    TRY_EXIT    = 0x09,  ///< Exit try block
    THROW       = 0x0A,  ///< Throw exception
    Rethrow     = 0x0B,  ///< Rethrow current exception
    UNREACHABLE = 0x0C,  ///< Unreachable code marker
    BREAKPOINT  = 0x0D,  ///< Debug breakpoint
    TRACE       = 0x0E,  ///< Debug trace point
    STEP        = 0x0F,  ///< Debug single step

    // ========================================================================
    // STACK OPERATIONS (0x10-0x1F)
    // ========================================================================
    POP         = 0x10,  ///< Pop top of stack
    DUP         = 0x11,  ///< Duplicate top of stack
    DUP_X1      = 0x12,  ///< Duplicate and swap
    DUP_X2      = 0x13,  ///< Duplicate two values deep
    SWAP        = 0x14,  ///< Swap top two values
    ROT         = 0x15,  ///< Rotate top three values
    ROT_R       = 0x16,  ///< Rotate right
    OVER        = 0x17,  ///< Copy second stack item to top
    PICK         = 0x18,  ///< Pick nth stack item to top
    DROP         = 0x19,  ///< Drop n items from stack
    TUCK         = 0x1A,  ///< Copy top below n items
    DEPTH        = 0x1B,  ///< Push stack depth
    CLEAR        = 0x1C,  ///< Clear stack
    RESERVED_1D  = 0x1D,  ///< Reserved for future
    RESERVED_1E  = 0x1E,  ///< Reserved for future
    RESERVED_1F  = 0x1F,  ///< Reserved for future

    // ========================================================================
    // LOCAL VARIABLE ACCESS (0x20-0x2F)
    // ========================================================================
    LOAD_NULL   = 0x20,  ///< Load null/undefined
    LOAD_UNDEF  = 0x21,  ///< Load undefined
    LOAD_FALSE  = 0x22,  ///< Load boolean false
    LOAD_TRUE   = 0x23,  ///< Load boolean true
    LOAD_I8     = 0x24,  ///< Load immediate int8
    LOAD_I16    = 0x25,  ///< Load immediate int16
    LOAD_I32    = 0x26,  ///< Load immediate int32
    LOAD_I64    = 0x27,  ///< Load immediate int64
    LOAD_U8     = 0x28,  ///< Load immediate uint8
    LOAD_U16    = 0x29,  ///< Load immediate uint16
    LOAD_U32    = 0x2A,  ///< Load immediate uint32
    LOAD_F32    = 0x2B,  ///< Load immediate float32
    LOAD_F64    = 0x2C,  ///< Load immediate float64
    LOAD_SMALL  = 0x2D,  ///< Load small constant from pool
    LOAD_LARGE  = 0x2E,  ///< Load large constant from pool
    LOAD_NAME   = 0x2F,  ///< Load named variable

    // ========================================================================
    // VARIABLE STORE (0x30-0x3F)
    // ========================================================================
    STORE_LOCAL = 0x30,  ///< Store to local variable
    STORE_GLOBAL = 0x31, ///< Store to global variable
    STORE_FIELD = 0x32, ///< Store to object field
    STORE_INDEX = 0x33, ///< Store to array index
    DECLARE_LOCAL = 0x34,///< Declare local variable
    DECLARE_GLOBAL = 0x35,///< Declare global variable
    DELETE_LOCAL = 0x36,  ///< Delete local variable
    DELETE_GLOBAL = 0x37,///< Delete global variable
    STORE_ENV    = 0x38, ///< Store to closure environment
    INCREMENT    = 0x39, ///< Increment value
    DECREMENT    = 0x3A, ///< Decrement value
    INCREMENT_I  = 0x3B, ///< Increment by immediate
    DECREMENT_I  = 0x3C, ///< Decrement by immediate
    RESERVED_3D  = 0x3D, ///< Reserved
    RESERVED_3E  = 0x3E, ///< Reserved
    RESERVED_3F  = 0x3F, ///< Reserved

    // ========================================================================
    // INTEGER ARITHMETIC (0x40-0x4F)
    // ========================================================================
    IADD        = 0x40,  ///< Integer add
    ISUB        = 0x41,  ///< Integer subtract
    IMUL        = 0x42,  ///< Integer multiply
    IDIV        = 0x43,  ///< Integer divide (truncated)
    IDIV_U      = 0x44,  ///< Unsigned integer divide
    IMOD        = 0x45,  ///< Integer modulo
    IMOD_U      = 0x46,  ///< Unsigned integer modulo
    INEG        = 0x47,  ///< Integer negate
    IABS        = 0x48,  ///< Integer absolute value
    IMIN        = 0x49,  ///< Integer minimum
    IMAX        = 0x4A,  ///< Integer maximum
    IPOW        = 0x4B,  ///< Integer power
    ISQRT       = 0x4C,  ///< Integer square root
    ICLZ        = 0x4D,  ///< Count leading zeros
    ICTZ        = 0x4E,  ///< Count trailing zeros
    IPOPCNT     = 0x4F,  ///< Population count

    // ========================================================================
    // FLOATING POINT ARITHMETIC (0x50-0x5F)
    // ========================================================================
    FADD        = 0x50,  ///< Float add
    FSUB        = 0x51,  ///< Float subtract
    FMUL        = 0x52,  ///< Float multiply
    FDIV        = 0x53,  ///< Float divide
    FMOD        = 0x54,  ///< Float modulo
    FNEG        = 0x55,  ///< Float negate
    FABS        = 0x56,  ///< Float absolute value
    FMIN        = 0x57,  ///< Float minimum
    FMAX        = 0x58,  ///< Float maximum
    FSQRT       = 0x59,  ///< Float square root
    FCBRT       = 0x5A,  ///< Cube root
    FPOW        = 0x5B,  ///< Float power
    FEXP        = 0x5C,  ///< Exponential
    FLOG        = 0x5D,  ///< Natural logarithm
    FLOGE       = 0x5E,  ///< Base-10 logarithm
    FROUND      = 0x5F,  ///< Round to nearest

    // ========================================================================
    // BITWISE OPERATIONS (0x60-0x6F)
    // ========================================================================
    BAND        = 0x60,  ///< Bitwise AND
    BOR         = 0x61,  ///< Bitwise OR
    BXOR        = 0x62,  ///< Bitwise XOR
    BNOT        = 0x63,  ///< Bitwise NOT
    BSHL        = 0x64,  ///< Shift left
    BSHR        = 0x65,  ///< Arithmetic shift right
    BSHR_U      = 0x66,  ///< Logical shift right
    BROTL       = 0x67,  ///< Rotate left
    BROTR       = 0x68,  ///< Rotate right
    BAND_NOT    = 0x69,  ///< AND with NOT
    BOR_NOT     = 0x6A,  ///< OR with NOT
    BXOR_NOT    = 0x6B,  ///< XOR with NOT
    BTEST       = 0x6C,  ///< Test bit
    BBIT        = 0x6D,  ///< Extract bit
    BBSET       = 0x6E,  ///< Set bit
    BBCLR       = 0x6F,  ///< Clear bit

    // ========================================================================
    // COMPARISON OPERATIONS (0x70-0x7F)
    // ========================================================================
    ICMP        = 0x70,  ///< Integer compare, push -1/0/1
    ICMP_U      = 0x71,  ///< Unsigned integer compare
    FCMP        = 0x72,  ///< Float compare
    IEQ         = 0x73,  ///< Integer equality
    INE         = 0x74,  ///< Integer inequality
    ILT         = 0x75,  ///< Integer less than
    ILE         = 0x76,  ///< Integer less or equal
    IGT         = 0x77,  ///< Integer greater than
    IGE         = 0x78,  ///< Integer greater or equal
    ILT_U       = 0x79,  ///< Unsigned less than
    ILE_U       = 0x7A,  ///< Unsigned less or equal
    FEQ         = 0x7B,  ///< Float equality
    FNE         = 0x7C,  ///< Float inequality
    FLT         = 0x7D,  ///< Float less than
    FLE         = 0x7E,  ///< Float less or equal
    FGT         = 0x7F,  ///< Float greater than

    // ========================================================================
    // JUMP INSTRUCTIONS (0x80-0x8F)
    // ========================================================================
    JMP         = 0x80,  ///< Unconditional jump
    JMP_TRUE    = 0x81,  ///< Jump if true
    JMP_FALSE   = 0x82,  ///< Jump if false
    JMP_NULL    = 0x83,  ///< Jump if null
    JMP_NNULL   = 0x84,  ///< Jump if not null
    JMP_EQ      = 0x85,  ///< Jump if equal
    JMP_NE      = 0x86,  ///< Jump if not equal
    JMP_LT      = 0x87,  ///< Jump if less than
    JMP_LE      = 0x88,  ///< Jump if less or equal
    JMP_GT      = 0x89,  ///< Jump if greater than
    JMP_GE      = 0x8A,  ///< Jump if greater or equal
    JMP_LOOP    = 0x8B,  ///< Jump to loop start
    JMP_TABLE   = 0x8C,  ///< Jump table dispatch
    CALL        = 0x8D,  ///< Function call
    CALL_IND    = 0x8E,  ///< Indirect call
    TAIL_CALL   = 0x8F,  ///< Tail call optimization

    // ========================================================================
    // OBJECT OPERATIONS (0x90-0x9F)
    // ========================================================================
    NEWOBJ      = 0x90,  ///< Allocate new object
    NEWOBJ_INIT = 0x91,  ///< Allocate and initialize object
    GETFIELD    = 0x92,  ///< Get object field
    GETFIELD_D  = 0x93,  ///< Get field with direct offset
    SETFIELD    = 0x94,  ///< Set object field
    SETFIELD_D  = 0x95,  ///< Set field with direct offset
    GETTHIS     = 0x96,  ///< Get 'this' pointer
    GETBASE     = 0x97,  ///< Get base class pointer
    INITOBJ     = 0x98,  ///< Initialize object fields
    IS_KIND     = 0x99,  ///< Check object kind
    IS_INSTANCE = 0x9A,  ///< Check instanceof
    DUPLICATE_OBJ = 0x9B,///< Duplicate object reference
    FREE_OBJ    = 0x9C,  ///< Explicitly free object
    WEAK_REF    = 0x9D,  ///< Create weak reference
    RESERVED_9E = 0x9E,  ///< Reserved
    RESERVED_9F = 0x9F,  ///< Reserved

    // ========================================================================
    // ARRAY OPERATIONS (0xA0-0xAF)
    // ========================================================================
    NEWARRAY    = 0xA0,  ///< Allocate new array
    NEWARRAY_D  = 0xA1,  ///< Allocate with dimensions
    GETELEM     = 0xA2,  ///< Get array element
    GETELEM_D   = 0xA3,  ///< Get element with direct index
    SETELEM     = 0xA4,  ///< Set array element
    SETELEM_D   = 0xA5,  ///< Set element with direct index
    ARRAY_LEN   = 0xA6,  ///< Get array length
    ARRAY_COPY  = 0xA7,  ///< Copy array slice
    ARRAY_SLICE  = 0xA8,  ///< Create array slice
    ARRAY_CONCAT = 0xA9, ///< Concatenate arrays
    ARRAY_FILL  = 0xAA,  ///< Fill array
    ARRAY_SORT  = 0xAB,  ///< Sort array
    ARRAY_MAP   = 0xAC,  ///< Map array elements
    ARRAY_FILTER = 0xAD, ///< Filter array elements
    ARRAY_REDUCE = 0xAE, ///< Reduce array
    RESERVED_AF = 0xAF,  ///< Reserved

    // ========================================================================
    // STRING OPERATIONS (0xB0-0xBF)
    // ========================================================================
    NEWSTR      = 0xB0,  ///< Create string
    STRCONCAT   = 0xB1,  ///< Concatenate strings
    STRSUB      = 0xB2,  ///< Substring
    STRINDEX    = 0xB3,  ///< Index of substring
    STRLEN      = 0xB4,  ///< String length
    STRcmp      = 0xB5,  ///< Compare strings
    STRcmp_I    = 0xB6,  ///< Case-insensitive compare
    STRTOUPPER  = 0xB7,  ///< Convert to uppercase
    STRTOLOWER  = 0xB8,  ///< Convert to lowercase
    STRTRIM     = 0xB9,  ///< Trim whitespace
    STRSPLIT    = 0xBA,  ///< Split string
    STRREPLACE  = 0xBB,  ///< Replace substring
    STRFMT      = 0xBC,  ///< Format string
    STRENCODE   = 0xBD,  ///< Encode string
    STRDECODE   = 0xBE,  ///< Decode string
    RESERVED_BF = 0xBF,  ///< Reserved

    // ========================================================================
    // FUNCTION/CLOSURE OPERATIONS (0xC0-0xCF)
    // ========================================================================
    CLOSURE     = 0xC0,  ///< Create closure
    CLOSURE_FAST = 0xC1, ///< Create fast closure
    MKFUNC      = 0xC2,  ///< Make function object
    MKMETHOD    = 0xC3,  ///< Make method object
    RET         = 0xC4,  ///< Return from function
    RET_VOID    = 0xC5,  ///< Return void
    CALL_N      = 0xC6,  ///< Call with N arguments
    CALL_N_IND  = 0xC7,  ///< Indirect call with N args
    CALL_BUILTIN = 0xC8, ///< Call builtin function
    GET_CFUNC   = 0xC9,  ///< Get C function pointer
    BIND_METHOD = 0xCA,  ///< Bind method to object
    PARTIAL_APP = 0xCB,  ///< Partial application
    RESERVED_CC = 0xCC,  ///< Reserved
    RESERVED_CD = 0xCD,  ///< Reserved
    RESERVED_CE = 0xCE,  ///< Reserved
    RESERVED_CF = 0xCF,  ///< Reserved

    // ========================================================================
    // TYPE OPERATIONS (0xD0-0xDF)
    // ========================================================================
    IS_NULL     = 0xD0,  ///< Check if null
    IS_UNDEF    = 0xD1,  ///< Check if undefined
    IS_TYPE     = 0xD2,  ///< Check type
    AS_INT      = 0xD3,  ///< Convert to int
    AS_FLOAT    = 0xD4,  ///< Convert to float
    AS_STRING   = 0xD5,  ///< Convert to string
    AS_BOOL     = 0xD6,  ///< Convert to bool
    AS_ARRAY    = 0xD7,  ///< Convert to array
    CHECKCAST   = 0xD8,  ///< Type check and cast
    UNBOX       = 0xD9,  ///< Unbox value type
    BOX         = 0xDA,  ///< Box value type
    TYPEOF      = 0xDB,  ///< Get type of value
    SIZEOF      = 0xDC,  ///< Get size of type
    ALIGNOF     = 0xDD,  ///< Get alignment of type
    RESERVED_DE = 0xDE,  ///< Reserved
    RESERVED_DF = 0xDF,  ///< Reserved

    // ========================================================================
    // SIMD OPERATIONS (0xE0-0xEF)
    // ========================================================================
    SIMD_LOAD   = 0xE0,  ///< Load SIMD vector
    SIMD_STORE  = 0xE1,  ///< Store SIMD vector
    SIMD_ADD_I  = 0xE2,  ///< SIMD integer add
    SIMD_ADD_F  = 0xE3,  ///< SIMD float add
    SIMD_SUB_I  = 0xE4,  ///< SIMD integer subtract
    SIMD_SUB_F  = 0xE5,  ///< SIMD float subtract
    SIMD_MUL_I  = 0xE6,  ///< SIMD integer multiply
    SIMD_MUL_F  = 0xE7,  ///< SIMD float multiply
    SIMD_DIV_F  = 0xE8,  ///< SIMD float divide
    SIMD_AND    = 0xE9,  ///< SIMD bitwise AND
    SIMD_OR     = 0xEA,  ///< SIMD bitwise OR
    SIMD_XOR    = 0xEB,  ///< SIMD bitwise XOR
    SIMD_SHL    = 0xEC,  ///< SIMD shift left
    SIMD_SHR    = 0xED,  ///< SIMD shift right
    SIMD_CMP_EQ = 0xEE,  ///< SIMD compare equal
    SIMD_CMP_GT = 0xEF,  ///< SIMD compare greater

    // ========================================================================
    // GC, ASYNC, AND DEBUG OPERATIONS (0xF0-0xFF)
    // ========================================================================
    GC_ALLOC    = 0xF0,  ///< Allocate with GC
    GC_ALLOC_T  = 0xF1,  ///< Allocate typed object
    GC_ROOT     = 0xF2,  ///< Register GC root
    GC_UNROOT   = 0xF3,  ///< Unregister GC root
    GC_WRITE_BARRIER = 0xF4, ///< Write barrier
    GC_PIN      = 0xF5,  ///< Pin object
    GC_UNPIN    = 0xF6,  ///< Unpin object
    GC_COLLECT  = 0xF7,  ///< Trigger GC collection
    GC_HEAP_INFO = 0xF8, ///< Get heap information
    ALLOC_TLAB  = 0xF9,  ///< Allocate in thread-local buffer
    PROFILE_ENTER = 0xFA,///< Profile function enter
    PROFILE_EXIT  = 0xFB,///< Profile function exit
    METER_READ   = 0xFC, ///< Read metering counter
    METER_WRITE  = 0xFD, ///< Write metering counter
    RESERVED_FE  = 0xFE, ///< Reserved
    RESERVED_FF  = 0xFF, ///< Reserved
};

// ============================================================================
// VALUE TYPE DEFINITIONS
// ============================================================================

/**
 * @brief WClang type enumeration for runtime type checking
 */
enum class TypeTag : UInt8 {
    NULL_VAL    = 0,     ///< null value
    UNDEFINED   = 1,     ///< undefined value
    BOOLEAN     = 2,     ///< boolean
    INTEGER     = 3,     ///< 64-bit signed integer
    FLOAT       = 4,     ///< 64-bit float
    POINTER     = 5,     ///< Raw pointer
    OBJECT      = 6,     ///< Heap-allocated object
    ARRAY       = 7,     ///< Array object
    STRING      = 8,     ///< String object
    FUNCTION    = 9,     ///< Function object
    CLOSURE     = 10,    ///< Closure with environment
    TYPE        = 11,    ///< Type object
    TUPLE       = 12,    ///< Fixed-size tuple
    COROUTINE   = 13,    ///< Coroutine handle
    WEAK_REF    = 14,    ///< Weak reference
    NATIVE_FUNC = 15,    ///< Native function pointer
    SIMD_VEC    = 16,    ///< SIMD vector (128/256-bit)
};

/**
 * @brief SIMD vector types for batch operations
 */
#if WCLANG_AVX2
using SimdVec256 = __m256;  ///< 256-bit AVX2 vector
using SimdVec128 = __m128;  ///< 128-bit SSE vector
#elif WCLANG_SSE41
using SimdVec256 = __m128;  ///< Use 128-bit on SSE systems
using SimdVec128 = __m128;
#else
struct SimdVec256 { alignas(32) Float64 data[4]; };
struct SimdVec128 { alignas(16) Float64 data[2]; };
#endif

/**
 * @brief Tagged pointer for heap-allocated objects
 * 
 * Uses low bits for tag on 64-bit systems (objects are 8-byte aligned)
 */
struct HeapPtr {
    void* ptr;
    
    static constexpr UInt64 TAG_MASK = 0x07ULL;
    static constexpr UInt64 ALIGNMENT = 0x08ULL;
    
    HeapPtr() : ptr(nullptr) {}
    explicit HeapPtr(void* p) : ptr(p) {}
    
    void* get() const { return ptr; }
    void* object() const { return reinterpret_cast<void*>(
        reinterpret_cast<UInt64>(ptr) & ~TAG_MASK); }
    
    template<typename T>
    T* as() const { return static_cast<T*>(object()); }
    
    bool is_null() const { return ptr == nullptr; }
    explicit operator bool() const { return !is_null(); }
    
    UInt8 tag() const { 
        return static_cast<UInt8>(
            reinterpret_cast<UInt64>(ptr) & TAG_MASK); }
};

/**
 * @brief Core Value type using std::variant
 * 
 * This is the tagged union representing all runtime values in WClang.
 * Uses small buffer optimization for common cases.
 */
struct Value {
    using Tag = TypeTag;
    
private:
    Tag tag_;
    union {
        bool bool_val;
        Int64 int_val;
        Float64 float_val;
        HeapPtr heap_val;
        SimdVec128 simd128_val;
    };
    
public:
    // Constructors for each type
    Value() : tag_(Tag::NULL_VAL), int_val(0) {}
    
    explicit Value(std::nullptr_t) : tag_(Tag::NULL_VAL), int_val(0) {}
    explicit Value(bool b) : tag_(Tag::BOOLEAN), bool_val(b) {}
    explicit Value(Int8 v) : tag_(Tag::INTEGER), int_val(v) {}
    explicit Value(Int16 v) : tag_(Tag::INTEGER), int_val(v) {}
    explicit Value(Int32 v) : tag_(Tag::INTEGER), int_val(v) {}
    explicit Value(Int64 v) : tag_(Tag::INTEGER), int_val(v) {}
    explicit Value(UInt8 v) : tag_(Tag::INTEGER), int_val(v) {}
    explicit Value(UInt16 v) : tag_(Tag::INTEGER), int_val(v) {}
    explicit Value(UInt32 v) : tag_(Tag::INTEGER), int_val(v) {}
    explicit Value(Float32 v) : tag_(Tag::FLOAT), float_val(v) {}
    explicit Value(Float64 v) : tag_(Tag::FLOAT), float_val(v) {}
    explicit Value(HeapPtr p) : tag_(Tag::OBJECT), heap_val(p) {}
    
    // Type queries
    Tag tag() const { return tag_; }
    bool is_null() const { return tag_ == Tag::NULL_VAL; }
    bool is_undefined() const { return tag_ == Tag::UNDEFINED; }
    bool is_boolean() const { return tag_ == Tag::BOOLEAN; }
    bool is_integer() const { return tag_ == Tag::INTEGER; }
    bool is_float() const { return tag_ == Tag::FLOAT; }
    bool is_number() const { return is_integer() || is_float(); }
    bool is_object() const { return tag_ == Tag::OBJECT; }
    bool is_array() const { return tag_ == Tag::ARRAY; }
    bool is_string() const { return tag_ == Tag::STRING; }
    bool is_function() const { return tag_ == Tag::FUNCTION; }
    bool is_closure() const { return tag_ == Tag::CLOSURE; }
    bool is_simd() const { return tag_ == Tag::SIMD_VEC; }
    bool is_heap() const { return tag_ >= Tag::OBJECT; }
    
    // Value accessors with type checking
    bool as_bool() const { 
        if (tag_ != Tag::BOOLEAN) throw std::bad_variant_access();
        return bool_val;
    }
    
    Int64 as_int() const {
        if (tag_ == Tag::FLOAT) return static_cast<Int64>(float_val);
        if (tag_ != Tag::INTEGER) throw std::bad_variant_access();
        return int_val;
    }
    
    Float64 as_float() const {
        if (tag_ == Tag::INTEGER) return static_cast<Float64>(int_val);
        if (tag_ != Tag::FLOAT) throw std::bad_variant_access();
        return float_val;
    }
    
    HeapPtr as_heap() const {
        if (!is_heap()) throw std::bad_variant_access();
        return heap_val;
    }
    
    void* as_ptr() const {
        if (tag_ != Tag::OBJECT) throw std::bad_variant_access();
        return heap_val.object();
    }
    
    template<typename T>
    T* as_object() const {
        return static_cast<T*>(as_ptr());
    }
    
    // Conversion helpers
    bool to_bool() const {
        switch (tag_) {
            case Tag::NULL_VAL: return false;
            case Tag::UNDEFINED: return false;
            case Tag::BOOLEAN: return bool_val;
            case Tag::INTEGER: return int_val != 0;
            case Tag::FLOAT: return float_val != 0.0;
            case Tag::OBJECT: return !heap_val.is_null();
            default: return true;
        }
    }
    
    Int64 to_int() const {
        if (tag_ == Tag::INTEGER) return int_val;
        if (tag_ == Tag::FLOAT) return static_cast<Int64>(float_val);
        return 0;
    }
    
    Float64 to_float() const {
        if (tag_ == Tag::FLOAT) return float_val;
        if (tag_ == Tag::INTEGER) return static_cast<Float64>(int_val);
        return 0.0;
    }
    
    std::string to_string() const;
    
    // Equality comparison
    bool equals(const Value& other) const;
    
    // Hash for dictionaries
    std::size_t hash() const;
};

// Static null/undefined instances
inline Value kNull{nullptr};
inline Value kUndefined{};
inline Value kTrue{true};
inline Value kFalse{false};

// ============================================================================
// OBJECT LAYOUTS
// ============================================================================

/**
 * @brief Base object header for GC
 */
struct ObjectHeader {
    std::atomic<std::size_t> ref_count;
    UInt32 size;           // Total object size
    TypeTag type;          // Object type tag
    bool marked : 1;       // GC mark bit
    bool pinned : 1;       // Pin bit (no move)
    bool finalizable : 1; // Has finalizer
    
    ObjectHeader(TypeTag t, std::size_t sz)
        : ref_count(1), size(static_cast<UInt32>(sz)), type(t),
          marked(false), pinned(false), finalizable(false) {}
    
    void add_ref() { ref_count.fetch_add(1, std::memory_order_relaxed); }
    bool release() { return ref_count.fetch_sub(1, std::memory_order_acq_rel) == 1; }
};

/**
 * @brief String object layout
 */
struct StringObject : ObjectHeader {
    Size length;
    char data[1];  // Flexible array member, actual size = length
    
    static StringObject* create(const char* str, Size len);
    static StringObject* create(std::string_view sv);
    
    std::string_view view() const { return {data, length}; }
    
    StringObject(Size len) : ObjectHeader(TypeTag::STRING, sizeof(StringObject) + len), length(len) {
        data[len] = '\0';
    }
};

/**
 * @brief Array object layout
 */
struct ArrayObject : ObjectHeader {
    Size capacity;
    Size length;
    Value data[1];  // Flexible array
    
    static ArrayObject* create(Size initial_capacity = 0);
    static ArrayObject* create(Size count, const Value* values);
    
    void ensure_capacity(Size new_cap);
    void push(Value v);
    Value pop();
    Value& get(Size idx);
    const Value& get(Size idx) const;
    
    ArrayObject(Size cap, Size len)
        : ObjectHeader(TypeTag::ARRAY, sizeof(ArrayObject) + cap * sizeof(Value)),
          capacity(cap), length(len) {}
};

/**
 * @brief Function object layout
 */
struct FunctionObject : ObjectHeader {
    void* code_ptr;      // Native code pointer or bytecode address
    Size num_params;
    Size num_locals;
    Size max_stack;
    bool is_variadic;
    bool is_native;
    
    // For bytecode functions
    const UInt8* bytecode;
    Size bytecode_len;
    
    FunctionObject()
        : ObjectHeader(TypeTag::FUNCTION, sizeof(FunctionObject)),
          code_ptr(nullptr), num_params(0), num_locals(0),
          max_stack(0), is_variadic(false), is_native(false),
          bytecode(nullptr), bytecode_len(0) {}
};

/**
 * @brief Closure object with captured environment
 */
struct ClosureObject : ObjectHeader {
    FunctionObject* function;
    Size env_size;
    Value environment[1];  // Flexible array
    
    static ClosureObject* create(FunctionObject* func, Size env_count);
    
    Value& get_capture(Size i) { return environment[i]; }
    
    ClosureObject(FunctionObject* f, Size env)
        : ObjectHeader(TypeTag::CLOSURE, sizeof(ClosureObject) + env * sizeof(Value)),
          function(f), env_size(env) {}
};

/**
 * @brief Generic object (for structs/classes)
 */
struct GenericObject : ObjectHeader {
    Size num_fields;
    Value fields[1];
    
    static GenericObject* create(Size num_fields);
    Value& get_field(Size idx) { return fields[idx]; }
    const Value& get_field(Size idx) const { return fields[idx]; }
    
    GenericObject(Size nfields)
        : ObjectHeader(TypeTag::OBJECT, sizeof(GenericObject) + nfields * sizeof(Value)),
          num_fields(nfields) {}
};

// ============================================================================
// CALL FRAME
// ============================================================================

/**
 * @brief Call frame for the VM stack
 */
struct Frame {
    const UInt8* ip;          // Instruction pointer
    Value* locals;            // Local variables
    Value* stack_base;        // Base of operand stack for this frame
    ClosureObject* closure;   // Current closure (or nullptr)
    FunctionObject* function; // Current function
    Frame* parent;            // Parent frame
    Size stack_height;        // Current stack height relative to stack_base
    
    // Debug info
    Size line_number;
    const char* source_file;
    
    Frame() : ip(nullptr), locals(nullptr), stack_base(nullptr),
              closure(nullptr), function(nullptr), parent(nullptr),
              stack_height(0), line_number(0), source_file(nullptr) {}
    
    // Stack access helpers
    Value& stack_pop() { return *--stack_base; }
    void stack_push(Value v) { *stack_base++ = v; }
    Value& stack_top() { return stack_base[-1]; }
    Value& stack_get(Index idx) { return stack_base[idx]; }
    
    void dump(std::ostream& os) const;
};

// ============================================================================
// EXCEPTION HANDLING
// ============================================================================

/**
 * @brief Exception info for try-catch
 */
struct ExceptionRecord {
    Value exception;          // The thrown value
    Frame* handler_frame;     // Frame containing handler
    const UInt8* handler_ip;   // Handler code address
    Size stack_height;         // Stack height at throw point
    
    ExceptionRecord() : handler_ip(nullptr), stack_height(0) {}
};

/**
 * @brief Exception stack for nested try-catch
 */
class ExceptionStack {
    std::vector<ExceptionRecord> stack_;
public:
    void push(const ExceptionRecord& rec) { stack_.push_back(rec); }
    ExceptionRecord pop() { auto r = stack_.back(); stack_.pop_back(); return r; }
    bool empty() const { return stack_.empty(); }
    ExceptionRecord& top() { return stack_.back(); }
    const ExceptionRecord& top() const { return stack_.back(); }
    Size size() const { return stack_.size(); }
};

// ============================================================================
// POLYMORPHIC INLINE CACHE (PIC)
// ============================================================================

/**
 * @brief Cached method lookup result
 */
struct CacheEntry {
    std::uintptr_t type_id;      // Cached receiver type
    void* method_ptr;            // Resolved method
    std::uint16_t call_site_id;  // Call site identifier
    
    CacheEntry() : type_id(0), method_ptr(nullptr), call_site_id(0) {}
    CacheEntry(std::uintptr_t tid, void* ptr, std::uint16_t id)
        : type_id(tid), method_ptr(ptr), call_site_id(id) {}
    
    bool matches(std::uintptr_t tid) const { return type_id == tid; }
    void clear() { type_id = 0; method_ptr = nullptr; }
};

/**
 * @brief Inline cache for method lookups
 */
class InlineCache {
    static constexpr std::size_t CACHE_SIZE = 4;
    std::array<CacheEntry, CACHE_SIZE> entries_;
    std::atomic<std::size_t> next_slot_;
    
public:
    InlineCache() : next_slot_(0) {}
    
    void* lookup(std::uintptr_t type_id);
    void update(std::uintptr_t type_id, void* method_ptr);
    void clear();
    
    struct LookupResult {
        void* method;
        bool found;
        std::size_t slot;
    };
    LookupResult find_or_compute(std::uintptr_t type_id, 
                                std::function<void*()> compler);
};

// ============================================================================
// CONSTANT POOL
// ============================================================================

/**
 * @brief Constant pool entry types
 */
struct Constant {
    enum class Kind {
        INT,
        FLOAT,
        STRING,
        FUNCTION,
        TYPE,
    };
    
    Kind kind;
    Value value;
    
    Constant(Int64 i) : kind(Kind::INT), value(i) {}
    Constant(Float64 f) : kind(Kind::FLOAT), value(f) {}
    Constant(StringObject* s) : kind(Kind::STRING), value(HeapPtr(s)) {}
    
    template<typename T>
    T get() const;
};

template<>
inline Int64 Constant::get<Int64>() const {
    if (kind == Kind::INT) return value.as_int();
    if (kind == Kind::FLOAT) return static_cast<Int64>(value.as_float());
    throw std::bad_variant_access();
}

template<>
inline Float64 Constant::get<Float64>() const {
    if (kind == Kind::FLOAT) return value.as_float();
    if (kind == Kind::INT) return static_cast<Float64>(value.as_int());
    throw std::bad_variant_access();
}

// ============================================================================
// BYTECODE FUNCTION
// ============================================================================

/**
 * @brief Compiled bytecode function
 */
struct BytecodeFunction {
    std::string name;
    std::vector<UInt8> code;
    std::vector<Constant> constants;
    std::vector<Size> local_names;
    std::vector<Size> line_numbers;
    
    Size num_params = 0;
    Size num_locals = 0;
    Size max_stack = 0;
    Size num_exceptions = 0;
    
    // Exception handling table
    struct ExceptionEntry {
        Size start_pc;
        Size end_pc;
        Size handler_pc;
        Size catch_type;  // Type index in constant pool
    };
    std::vector<ExceptionEntry> exception_table;
    
    const UInt8* data() const { return code.data(); }
    Size size() const { return code.size(); }
};

// ============================================================================
// COROUTINE
// ============================================================================

/**
 * @brief Coroutine state
 */
enum class CoroutineState {
    CREATED,
    RUNNING,
    SUSPENDED,
    COMPLETED,
    FAILED,
};

/**
 * @brief Coroutine handle
 */
struct CoroutineObject : ObjectHeader {
    CoroutineState state;
    Frame* stack_frame;
    std::vector<Value> result;
    std::vector<Value> arguments;
    
    CoroutineObject()
        : ObjectHeader(TypeTag::COROUTINE, sizeof(CoroutineObject)),
          state(CoroutineState::CREATED), stack_frame(nullptr) {}
    
    bool is_suspended() const { return state == CoroutineState::SUSPENDED; }
    bool is_completed() const { return state == CoroutineState::COMPLETED; }
    bool is_failed() const { return state == CoroutineState::FAILED; }
};

// ============================================================================
// SIMD UTILITIES
// ============================================================================

#if WCLANG_AVX2
inline void simd_batch_add_i(SimdVec256* dest, const SimdVec256* a, const SimdVec256* b, std::size_t count) {
    for (std::size_t i = 0; i < count; ++i) {
        dest[i] = _mm256_add_epi64(a[i], b[i]);
    }
}

inline void simd_batch_add_f(SimdVec256* dest, const SimdVec256* a, const SimdVec256* b, std::size_t count) {
    for (std::size_t i = 0; i < count; ++i) {
        dest[i] = _mm256_add_pd(a[i], b[i]);
    }
}

inline void simd_batch_mul_f(SimdVec256* dest, const SimdVec256* a, const SimdVec256* b, std::size_t count) {
    for (std::size_t i = 0; i < count; ++i) {
        dest[i] = _mm256_mul_pd(a[i], b[i]);
    }
}
#elif WCLANG_SSE41
inline void simd_batch_add_i(SimdVec128* dest, const SimdVec128* a, const SimdVec128* b, std::size_t count) {
    for (std::size_t i = 0; i < count; ++i) {
        dest[i] = _mm_add_epi64(a[i], b[i]);
    }
}

inline void simd_batch_add_f(SimdVec128* dest, const SimdVec128* a, const SimdVec128* b, std::size_t count) {
    for (std::size_t i = 0; i < count; ++i) {
        dest[i] = _mm_add_pd(a[i], b[i]);
    }
}
#endif

// ============================================================================
// VM CONFIGURATION
// ============================================================================

/**
 * @brief VM configuration and limits
 */
struct VMConfig {
    static constexpr std::size_t DEFAULT_STACK_SIZE = 64 * 1024;
    static constexpr std::size_t MAX_STACK_DEPTH = 4096;
    static constexpr std::size_t TLAB_SIZE = 64 * 1024;
    static constexpr std::size_t MAX_LOCAL_VARS = 256;
    static constexpr std::size_t MAX_CONSTANTS = 65536;
    static constexpr std::size_t PIC_ENTRIES = 4;
    
    bool enable_gc = true;
    bool enable_jit = true;
    bool enable_profiling = false;
    bool enable_debug = false;
    
    std::size_t max_heap_size = 1024 * 1024 * 1024;  // 1GB
    std::size_t initial_heap_size = 64 * 1024 * 1024; // 64MB
};

// ============================================================================
// RESULT TYPE FOR ERROR HANDLING
// ============================================================================

template<typename T>
using Result = std::expected<T, std::error_code>;

constexpr inline std::error_code make_error_code(int err) {
    return std::error_code(err, std::system_category());
}

// ============================================================================
// VM CLASS
// ============================================================================

/**
 * @brief WClang Virtual Machine
 * 
 * This is the core execution engine for WClang bytecode.
 * Features:
 * - Register-based operand stack
 * - Polymorphic inline cache for method calls
 * - Integrated JIT compilation
 * - Generational garbage collection
 * - SIMD batch operations
 * - Async/await coroutine support
 */
class VM {
public:
    // Type aliases for clarity
    using InstructionHandler = void(VM::*)();
    
private:
    // VM State
    VMConfig config_;
    std::vector<Frame> frames_;
    std::vector<Value> operand_stack_;
    std::vector<Value> root_stack_;  // GC roots
    
    // Current execution state
    Frame* current_frame_;
    const UInt8* ip_;
    ExceptionStack exception_stack_;
    
    // Constant pool
    std::vector<Constant> constants_;
    
    // Inline caches
    std::vector<InlineCache> inline_caches_;
    
    // Globals
    std::unordered_map<std::string, Value> globals_;
    
    // Coroutines
    std::vector<CoroutineObject*> coroutines_;
    CoroutineObject* current_coroutine_;
    
    // Profiling
    struct ProfileData {
        std::atomic<std::uint64_t> execution_count{0};
        std::atomic<std::uint64_t> total_cycles{0};
        std::unordered_map<const void*, std::uint64_t> function_counts;
    } profile_;
    
    // JIT integration
    void* jit_compiler_;  // Placeholder for JIT
    
    // Dispatch table
    static constexpr std::size_t NUM_OPCODES = 256;
    std::array<InstructionHandler, NUM_OPCODES> dispatch_table_;
    
    // Initialize dispatch table
    void init_dispatch();
    
public:
    VM();
    explicit VM(const VMConfig& config);
    ~VM();
    
    // Disable copying
    VM(const VM&) = delete;
    VM& operator=(const VM&) = delete;
    
    // Execution control
    Result<Value> execute(const BytecodeFunction& func);
    Result<Value> execute(const UInt8* bytecode, std::size_t len);
    void step();
    void run();
    void halt();
    
    // Instruction dispatch (can be inlined in hot paths)
    inline void execute_one();
    
    // Frame operations
    Frame& current_frame() { return *current_frame_; }
    const Frame& current_frame() const { return *current_frame_; }
    void push_frame(const Frame& frame);
    Value pop_frame();
    
    // Stack operations
    void stack_push(Value v);
    Value stack_pop();
    Value& stack_top();
    Value& stack_peek(Index idx);
    std::size_t stack_depth() const { return operand_stack_.size(); }
    void stack_clear();
    
    // Operand stack (for current frame)
    Value* stack_base() { return current_frame_->stack_base; }
    
    // Constant access
    const Constant& constant(Size idx) const { return constants_[idx]; }
    void add_constant(const Constant& c) { constants_.push_back(c); }
    
    // Global variables
    Value get_global(const std::string& name) const;
    void set_global(const std::string& name, Value v);
    bool has_global(const std::string& name) const;
    
    // Inline cache operations
    InlineCache& get_cache(Size idx) { return inline_caches_[idx]; }
    void ensure_caches(Size count);
    
    // Exception handling
    void throw_exception(Value exc);
    void rethrow();
    bool handle_exception();
    void push_handler(const UInt8* handler_ip);
    void pop_handler();
    
    // Coroutine operations
    CoroutineObject* create_coroutine(const BytecodeFunction& func);
    Result<Value> resume_coroutine(CoroutineObject* coro);
    void yield(Value result = kUndefined);
    
    // GC integration
    void register_root(Value* ptr);
    void unregister_root(Value* ptr);
    void write_barrier(Value* slot, Value new_val);
    
    // Profiling
    void record_execution(std::uint64_t cycles);
    ProfileData& profile() { return profile_; }
    
    // SIMD batch operations
    void simd_process_batch(SimdVec256* dest, const SimdVec256* src,
                           std::size_t count, Opcode op);
    
    // Method lookup with inline cache
    void* lookup_method(std::uintptr_t type_id, Size cache_id,
                       std::function<void*()> slow_path);
    
    // Memory allocation
    void* allocate(std::size_t size);
    void* allocate_typed(TypeTag tag, std::size_t size);
    
    // Debug support
    void dump_state(std::ostream& os) const;
    void dump_stack(std::ostream& os) const;
    void dump_frames(std::ostream& os) const;
    
    // Configuration
    const VMConfig& config() const { return config_; }
    VMConfig& config() { return config_; }
};

// ============================================================================
// INSTRUCTION HANDLERS DECLARATIONS
// ============================================================================

#define DECLARE_OP(op) void op_##op();

class VMInternal {
public:
    // Control flow
    DECLARE_OP(HALT)
    DECLARE_OP(NOP)
    DECLARE_OP(YIELD)
    DECLARE_OP(RESUME)
    DECLARE_OP(SUSPEND)
    DECLARE_OP(TRY_ENTER)
    DECLARE_OP(TRY_EXIT)
    DECLARE_OP(THROW)
    
    // Stack
    DECLARE_OP(POP)
    DECLARE_OP(DUP)
    DECLARE_OP(SWAP)
    DECLARE_OP(ROT)
    DECLARE_OP(DEPTH)
    
    // Load
    DECLARE_OP(LOAD_I32)
    DECLARE_OP(LOAD_I64)
    DECLARE_OP(LOAD_F32)
    DECLARE_OP(LOAD_F64)
    DECLARE_OP(LOAD_SMALL)
    DECLARE_OP(LOAD_LARGE)
    
    // Store
    DECLARE_OP(STORE_LOCAL)
    DECLARE_OP(STORE_GLOBAL)
    
    // Integer arithmetic
    DECLARE_OP(IADD)
    DECLARE_OP(ISUB)
    DECLARE_OP(IMUL)
    DECLARE_OP(IDIV)
    DECLARE_OP(IMOD)
    DECLARE_OP(INEG)
    
    // Float arithmetic
    DECLARE_OP(FADD)
    DECLARE_OP(FSUB)
    DECLARE_OP(FMUL)
    DECLARE_OP(FDIV)
    DECLARE_OP(FNEG)
    DECLARE_OP(FSQRT)
    
    // Bitwise
    DECLARE_OP(BAND)
    DECLARE_OP(BOR)
    DECLARE_OP(BXOR)
    DECLARE_OP(BNOT)
    DECLARE_OP(BSHL)
    DECLARE_OP(BSHR)
    
    // Comparison
    DECLARE_OP(IEQ)
    DECLARE_OP(INE)
    DECLARE_OP(ILT)
    DECLARE_OP(ILE)
    DECLARE_OP(IGT)
    DECLARE_OP(IGE)
    DECLARE_OP(FEQ)
    DECLARE_OP(FLT)
    
    // Jump
    DECLARE_OP(JMP)
    DECLARE_OP(JMP_TRUE)
    DECLARE_OP(JMP_FALSE)
    DECLARE_OP(JMP_NULL)
    DECLARE_OP(JMP_EQ)
    DECLARE_OP(JMP_NE)
    
    // Function
    DECLARE_OP(CALL)
    DECLARE_OP(RET)
    DECLARE_OP(CLOSURE)
    
    // Object
    DECLARE_OP(NEWOBJ)
    DECLARE_OP(GETFIELD)
    DECLARE_OP(SETFIELD)
    
    // Array
    DECLARE_OP(NEWARRAY)
    DECLARE_OP(GETELEM)
    DECLARE_OP(SETELEM)
    DECLARE_OP(ARRAY_LEN)
    
    // Type
    DECLARE_OP(IS_NULL)
    DECLARE_OP(IS_TYPE)
    DECLARE_OP(AS_INT)
    DECLARE_OP(AS_FLOAT)
    DECLARE_OP(TYPEOF)
    
    // SIMD
    DECLARE_OP(SIMD_ADD_F)
    DECLARE_OP(SIMD_MUL_F)
    
    // GC
    DECLARE_OP(GC_ALLOC)
    DECLARE_OP(GC_WRITE_BARRIER)
    
    // Debug
    DECLARE_OP(BREAKPOINT)
    DECLARE_OP(PROFILE_ENTER)
    DECLARE_OP(PROFILE_EXIT)
};

#undef DECLARE_OP

// ============================================================================
// FREE FUNCTIONS
// ============================================================================

/**
 * @brief Read a 16-bit big-endian value from bytecode
 */
inline UInt16 read_u16(const UInt8*& ip) {
    UInt16 val = static_cast<UInt16>(ip[0]) << 8 | ip[1];
    ip += 2;
    return val;
}

/**
 * @brief Read a 32-bit big-endian value from bytecode
 */
inline UInt32 read_u32(const UInt8*& ip) {
    UInt32 val = static_cast<UInt32>(ip[0]) << 24 |
                 static_cast<UInt32>(ip[1]) << 16 |
                 static_cast<UInt32>(ip[2]) << 8 |
                 ip[3];
    ip += 4;
    return val;
}

/**
 * @brief Read a 64-bit big-endian value from bytecode
 */
inline UInt64 read_u64(const UInt8*& ip) {
    UInt64 val = static_cast<UInt64>(ip[0]) << 56 |
                 static_cast<UInt64>(ip[1]) << 48 |
                 static_cast<UInt64>(ip[2]) << 40 |
                 static_cast<UInt64>(ip[3]) << 32 |
                 static_cast<UInt64>(ip[4]) << 24 |
                 static_cast<UInt64>(ip[5]) << 16 |
                 static_cast<UInt64>(ip[6]) << 8 |
                 ip[7];
    ip += 8;
    return val;
}

/**
 * @brief Read a signed 16-bit value from bytecode
 */
inline Int16 read_i16(const UInt8*& ip) {
    return static_cast<Int16>(read_u16(ip));
}

/**
 * @brief Read a signed 32-bit value from bytecode
 */
inline Int32 read_i32(const UInt8*& ip) {
    return static_cast<Int32>(read_u32(ip));
}

/**
 * @brief Read a signed 64-bit value from bytecode
 */
inline Int64 read_i64(const UInt8*& ip) {
    return static_cast<Int64>(read_u64(ip));
}

/**
 * @brief Read a float32 from bytecode
 */
inline Float32 read_f32(const UInt8*& ip) {
    UInt32 bits = read_u32(ip);
    Float32 f;
    std::memcpy(&f, &bits, sizeof(f));
    return f;
}

/**
 * @brief Read a float64 from bytecode
 */
inline Float64 read_f64(const UInt8*& ip) {
    UInt64 bits = read_u64(ip);
    Float64 f;
    std::memcpy(&f, &bits, sizeof(f));
    return f;
}

// ============================================================================
// TYPE TRAITS FOR VALUES
// ============================================================================

template<typename T>
struct IsWClangValue : std::false_type {};

template<>
struct IsWClangValue<Value> : std::true_type {};

template<>
struct IsWClangValue<Int64> : std::true_type {};

template<>
struct IsWClangValue<Float64> : std::true_type {};

template<>
struct IsWClangValue<bool> : std::true_type {};

template<typename T>
inline constexpr bool is_wclang_value_v = IsWClangValue<T>::value;

// ============================================================================
// CONCEPTS FOR TYPE CONSTRAINTS
// ============================================================================

template<typename T>
concept WClangArithmetic = std::integral<T> || std::floating_point<T>;

template<typename T>
concept WClangIndexable = requires(T a, std::size_t i) {
    { a[i] } -> std::convertible_to<Value>;
};

} // namespace vm
} // namespace wclang

// Stream output for debugging
namespace std {
    inline ostream& operator<<(ostream& os, wclang::vm::Opcode op) {
        os << static_cast<int>(op);
        return os;
    }
    
    inline ostream& operator<<(ostream& os, wclang::vm::Value::Tag tag) {
        os << static_cast<int>(tag);
        return os;
    }
}
