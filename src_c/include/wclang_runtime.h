/**
 * @file wclang_runtime.h
 * @brief WClang Polyglot Compiler Runtime - Public C API Header
 *
 * This header defines the public C API for the WClang runtime system,
 * providing memory management, garbage collection, FFI, async runtime,
 * signal handling, and SIMD intrinsics support.
 *
 * @author WClang Team
 * @version 1.0.0
 * @date 2026
 *
 * @section license License
 * This is free and unencumbered software released into the public domain.
 * Anyone is free to copy, modify, publish, use, compile, sell, or distribute
 * this software, either in source code form or as a compiled binary, for any
 * purpose, commercial or non-commercial, and by any means.
 *
 * @section standards Standards Compliance
 * - C11 (ISO/IEC 9899:2011) compliant
 * - Uses C11 threads, atomics, _Generic features
 * - POSIX-compliant for non-Windows platforms
 *
 * @section usage Usage Example
 * @code
 * #include <wclang_runtime.h>
 *
 * int main(void) {
 *     if (wclang_runtime_init(NULL) != 0) {
 *         return 1;
 *     }
 *
 *     void *ptr = wclang_alloc(1024, WCLANG_ALLOC_DEFAULT);
 *     if (ptr == NULL) {
 *         wclang_runtime_shutdown();
 *         return 1;
 *     }
 *
 *     wclang_free(ptr, WCLANG_ALLOC_DEFAULT);
 *     wclang_runtime_shutdown();
 *     return 0;
 * }
 * @endcode
 */

#ifndef WCLANG_RUNTIME_H
#define WCLANG_RUNTIME_H 1

#include <stdalign.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdnoreteturn.h>

/* =============================================================================
 * Version Information
 * ============================================================================= */

/** Runtime version major number */
#define WCLANG_VERSION_MAJOR 1
/** Runtime version minor number */
#define WCLANG_VERSION_MINOR 0
/** Runtime version patch level */
#define WCLANG_VERSION_PATCH 0

/** Runtime version as a single integer for comparison */
#define WCLANG_VERSION                                                            \
    (WCLANG_VERSION_MAJOR * 10000 + WCLANG_VERSION_MINOR * 100 + WCLANG_VERSION_PATCH)

/** Runtime version string */
#define WCLANG_VERSION_STRING "1.0.0"

/* =============================================================================
 * Platform Detection Macros
 * ============================================================================= */

#ifdef __linux__
    #define WCLANG_PLATFORM_LINUX 1
#elif defined(_WIN32) || defined(_WIN64)
    #define WCLANG_PLATFORM_WINDOWS 1
#elif defined(__APPLE__) && defined(__MACH__)
    #define WCLANG_PLATFORM_MACOS 1
#elif defined(__FreeBSD__)
    #define WCLANG_PLATFORM_FREEBSD 1
#else
    #define WCLANG_PLATFORM_UNKNOWN 1
#endif

#ifdef __x86_64__
    #define WCLANG_ARCH_X86_64 1
#elif defined(_M_X64)
    #define WCLANG_ARCH_X86_64 1
#elif defined(__i386__)
    #define WCLANG_ARCH_X86 1
#elif defined(_M_IX86)
    #define WCLANG_ARCH_X86 1
#elif defined(__aarch64__)
    #define WCLANG_ARCH_ARM64 1
#elif defined(__arm__)
    #define WCLANG_ARCH_ARM 1
#elif defined(__riscv) || defined(__riscv__)
    #define WCLANG_ARCH_RISCV 1
#else
    #define WCLANG_ARCH_UNKNOWN 1
#endif

#if INTPTR_MAX == INT64_MAX
    #define WCLANG_64BIT 1
#else
    #define WCLANG_32BIT 1
#endif

/* =============================================================================
 * Compiler Feature Detection
 * ============================================================================= */

#define WCLANG_GNUC_PRAGMA_(x) _Pragma(#x)
#define WCLANG_GNUC(x) __attribute__((x))

/** Branch prediction hints - execute likely true */
#define wclang_likely(x) __builtin_expect(!!(x), 1)

/** Branch prediction hints - execute likely false */
#define wclang_unlikely(x) __builtin_expect(!!(x), 0)

/** Force inline even at -O0 */
#define wclang_inline inline __attribute__((always_inline))

/** Mark function as noreturn */
#define wclang_noreturn noreturn

/** Mark function as not returning to caller */
#define wclang_noreturn_void __attribute__((noreturn))

/** Hint to compiler that pointer does not alias */
#define wclang_restrict restrict

/** Export symbol for shared library */
#ifdef WCLANG_EXPORTS
    #define WCLANG_API __attribute__((visibility("default")))
#else
    #define WCLANG_API
#endif

/** Deprecation attribute */
#define WCLANG_DEPRECATED(msg) __attribute__((deprecated(msg)))

/** Packed structure attribute */
#define WCLANG_PACKED __attribute__((packed))

/** Aligned structure attribute */
#define WCLANG_ALIGNED(x) __attribute__((aligned(x)))

/** Memory barrier */
#ifdef __STDC_VERSION__ && __STDC_VERSION__ >= 201112L
    #include <stdatomic.h>
    #define wclang_memory_barrier() atomic_thread_fence(memory_order_seq_cst)
#else
    #if defined(__GNUC__) || defined(__clang__)
        #define wclang_memory_barrier() __asm__ __volatile__("" ::: "memory")
    #elif defined(_MSC_VER)
        #define wclang_memory_barrier() _ReadWriteBarrier()
    #else
        #define wclang_memory_barrier()
    #endif
#endif

/** Portable thread-local storage */
#if defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L
    #define WCLANG_THREAD_LOCAL _Thread_local
#elif defined(__GNUC__) || defined(__clang__)
    #define WCLANG_THREAD_LOCAL __thread
#elif defined(_MSC_VER)
    #define WCLANG_THREAD_LOCAL __declspec(thread)
#else
    #define WCLANG_THREAD_LOCAL
    #warning "Thread-local storage not supported on this platform"
#endif

/* =============================================================================
 * Allocation Categories and Flags
 * ============================================================================= */

/**
 * Allocation category enumeration.
 * Controls GC behavior and memory placement for allocated objects.
 */
typedef enum {
    WCLANG_ALLOC_DEFAULT  = 0,  /** Default allocation, GC managed */
    WCLANG_ALLOC_ATOMIC   = 1,  /** Atomic/reference-counted allocation */
    WCLANG_ALLOC_CODE     = 2,  /** JIT compiled code allocation */
    WCLANG_ALLOC_BUFFER   = 3,  /** Large buffer allocation (bypasses nursery) */
    WCLANG_ALLOC_RO       = 4,  /** Read-only data allocation */
    WCLANG_ALLOC_STACK    = 5,  /** Stack-like allocation (auto-freed) */
    WCLANG_ALLOC_FINALIZE = 6,  /** Object with finalizer */
    WCLANG_ALLOC_WEAK     = 7,  /** Weak reference allocation */
    WCLANG_ALLOC_MAX      = 8,  /** Maximum allocation type marker */
} wclang_alloc_category_t;

/**
 * Allocation flags for fine-grained control.
 */
typedef enum {
    WCLANG_ALLOC_FLAG_NONE       = 0,
    WCLANG_ALLOC_FLAG_ZEROED     = (1 << 0),  /** Zero-initialize memory */
    WCLANG_ALLOC_FLAG_EXTERNAL   = (1 << 1),  /** External memory (no free) */
    WCLANG_ALLOC_FLAG_ALIGNED    = (1 << 2),  /** Requested specific alignment */
    WCLANG_ALLOC_FLAG_NOGC       = (1 << 3),  /** Excluded from GC */
    WCLANG_ALLOC_FLAG_PINNED     = (1 << 4),  /** Cannot be moved by GC */
    WCLANG_ALLOC_FLAG_IMMORTAL   = (1 << 5),  /** Never collected */
    WCLANG_ALLOC_FLAG_TRACEABLE  = (1 << 6),  /** Contains pointers to trace */
} wclang_alloc_flags_t;

/* =============================================================================
 * Garbage Collection Types and Structures
 * ============================================================================= */

/**
 * Garbage collector state structure.
 * Contains all runtime state for the garbage collector.
 */
typedef struct wclang_gc_state wclang_gc_state_t;

/**
 * GC statistics for monitoring and debugging.
 */
typedef struct {
    uint64_t total_collections;        /** Total GC cycles performed */
    uint64_t total_bytes_allocated;   /** Total bytes ever allocated */
    uint64_t total_bytes_freed;       /** Total bytes freed */
    uint64_t current_heap_size;       /** Current heap size in bytes */
    uint64_t nursery_size;            /** Current nursery size */
    uint64_t old_gen_size;           /** Current old generation size */
    uint64_t peak_heap_size;         /** Peak heap usage */
    uint64_t gc_pause_ns;            /** Total GC pause time in nanoseconds */
    uint64_t last_gc_pause_ns;       /** Last GC pause duration */
    atomic_uint_fast64_t num_gens_collected[WCLANG_ALLOC_MAX]; /** Collections per generation */
} wclang_gc_stats_t;

/**
 * GC configuration options.
 */
typedef struct {
    size_t nursery_size;             /** Initial nursery size (default: 1MB) */
    size_t old_gen_size;            /** Initial old generation size (default: 16MB) */
    size_t heap_growth_factor;     /** Heap growth factor (default: 2.0) */
    double gc_threshold;           /** Trigger GC at this occupancy ratio */
    size_t stack_cache_size;        /** Stack cache entries */
    bool incremental_gc;           /** Enable incremental GC */
    bool parallel_gc;              /** Enable parallel GC */
    bool aggressive_gc;            /** Run GC more frequently */
} wclang_gc_config_t;

/** Default GC configuration */
#define WCLANG_GC_CONFIG_DEFAULT {                                              \
    .nursery_size = (1 << 20),          /* 1 MB */                               \
    .old_gen_size = (16 << 20),        /* 16 MB */                              \
    .heap_growth_factor = 2.0,                                                  \
    .gc_threshold = 0.7,                                                       \
    .stack_cache_size = 1024,                                                    \
    .incremental_gc = true,                                                     \
    .parallel_gc = true,                                                       \
    .aggressive_gc = false                                                     \
}

/**
 * GC generation identifiers.
 */
typedef enum {
    WCLANG_GEN_NURSERY   = 0,  /** Young generation - short-lived objects */
    WCLANG_GEN_EDEN      = 1,  /** Eden space - new allocations */
    WCLANG_GEN_SURVIVOR  = 2,  /** Survivor space - objects that survived minor GC */
    WCLANG_GEN_OLD       = 3,  /** Old generation - long-lived objects */
    WCLANG_GEN_MAX       = 4,  /** Maximum generation marker */
} wclang_gc_generation_t;

/**
 * Object header structure.
 * Every managed object starts with this header.
 */
typedef struct WCLANG_ALIGNED(16) {
    uint32_t magic;                 /** Magic number for validation (0xWC0BEEF) */
    uint16_t size;                  /** Object size in bytes */
    uint8_t  type_tag;              /** Type tag for quick identification */
    uint8_t  flags;                 /** Object flags */
    uint32_t age;                   /** Object age (minor GC count) */
    uintptr_t forwarding;          /** Object forwarding pointer (during GC) */
    void    *finalizer;             /** Finalizer function pointer */
    void    *meta;                 /** Type metadata pointer */
} wclang_object_header_t;

#define WCLANG_OBJECT_MAGIC 0xWC0BEEF

/* =============================================================================
 * Stack Management Types
 * ============================================================================= */

/**
 * Stack frame information for safe stack scanning.
 */
typedef struct {
    void **sp;          /** Stack pointer at frame entry */
    void **bp;          /** Base pointer / frame pointer */
    void *pc;           /** Program counter at frame entry */
    const char *fn;    /** Function name (if known) */
} wclang_stack_frame_t;

/**
 * Stack context for coroutine/async support.
 */
typedef struct wclang_stack_context wclang_stack_context_t;

/**
 * Stack configuration.
 */
typedef struct {
    size_t default_size;        /** Default stack size */
    size_t min_size;           /** Minimum allowed stack size */
    size_t max_size;           /** Maximum allowed stack size */
    size_t guard_size;         /** Guard page size */
    bool   guard_pages;        /** Enable guard pages */
} wclang_stack_config_t;

#define WCLANG_STACK_CONFIG_DEFAULT {                                           \
    .default_size = (2 << 20),         /* 2 MB */                               \
    .min_size = (64 << 10),            /* 64 KB */                              \
    .max_size = (16 << 20),            /* 16 MB */                              \
    .guard_size = (4 << 10),           /* 4 KB */                               \
    .guard_pages = true                                                          \
}

/* =============================================================================
 * FFI (Foreign Function Interface) Types
 * ============================================================================= */

/**
 * FFI function handle for registered functions.
 */
typedef uint64_t wclang_ffi_handle_t;

/** Invalid FFI handle sentinel */
#define WCLANG_FFI_INVALID_HANDLE ((wclang_ffi_handle_t)0)

/**
 * FFI type enumeration for type marshaling.
 */
typedef enum {
    WCLANG_FFI_TYPE_VOID     = 0,
    WCLANG_FFI_TYPE_SINT8    = 1,
    WCLANG_FFI_TYPE_UINT8    = 2,
    WCLANG_FFI_TYPE_SINT16   = 3,
    WCLANG_FFI_TYPE_UINT16   = 4,
    WCLANG_FFI_TYPE_SINT32   = 5,
    WCLANG_FFI_TYPE_UINT32   = 6,
    WCLANG_FFI_TYPE_SINT64   = 7,
    WCLANG_FFI_TYPE_UINT64   = 8,
    WCLANG_FFI_TYPE_FLOAT32  = 9,
    WCLANG_FFI_TYPE_FLOAT64  = 10,
    WCLANG_FFI_TYPE_POINTER  = 11,
    WCLANG_FFI_TYPE_STRING   = 12,
    WCLANG_FFI_TYPE_ARRAY    = 13,
    WCLANG_FFI_TYPE_STRUCT   = 14,
    WCLANG_FFI_TYPE_ENUM     = 15,
    WCLANG_FFI_TYPE_BOOL     = 16,
    WCLANG_FFI_TYPE_OPAQUE   = 17,
    WCLANG_FFI_TYPE_VARARG   = 18,
    WCLANG_FFI_TYPE_MAX      = 19,
} wclang_ffi_type_t;

/**
 * FFI calling convention.
 */
typedef enum {
    WCLANG_FFI_CCONV_DEFAULT    = 0,  /** Platform default */
    WCLANG_FFI_CCONV_C          = 0,  /** C calling convention */
    WCLANG_FFI_CCONV_STDCALL    = 1,  /** stdcall (Windows x64) */
    WCLANG_FFI_CCONV_FASTCALL   = 2,  /** Fastcall */
    WCLANG_FFI_CCONV_THISCALL   = 3,  /** Thiscall */
    WCLANG_FFI_CCONV_VECTORCALL = 4,  /** Vectorcall */
    WCLANG_FFI_CCONV_MAX        = 5,
} wclang_ffi_cconv_t;

/**
 * FFI function signature for registration.
 */
typedef struct {
    wclang_ffi_type_t ret_type;      /** Return type */
    int                nargs;         /** Number of arguments */
    wclang_ffi_type_t arg_types[];   /** Argument types (flexible array) */
} wclang_ffi_signature_t;

/**
 * FFI closure for callback support.
 */
typedef struct wclang_ffi_closure wclang_ffi_closure_t;

/**
 * FFI function value for calling.
 */
typedef struct wclang_ffi_value wclang_ffi_value_t;

/**
 * FFI function table entry.
 */
typedef struct {
    wclang_ffi_handle_t  handle;            /** Unique handle */
    char                 *name;              /** Function name */
    void                 *func_ptr;         /** Function pointer */
    wclang_ffi_signature_t *signature;     /** Function signature */
    wclang_ffi_cconv_t   cconv;             /** Calling convention */
    atomic_int            refcount;          /** Reference count */
    void                 *user_data;         /** User context data */
    void                 (*dtor)(void*);     /** User data destructor */
} wclang_ffi_entry_t;

/**
 * FFI value union for type-safe value passing.
 */
typedef union {
    int8_t   s8;
    uint8_t  u8;
    int16_t  s16;
    uint16_t u16;
    int32_t  s32;
    uint32_t u32;
    int64_t  s64;
    uint64_t u64;
    float    f32;
    double   f64;
    void    *ptr;
    bool     boolean;
    struct {
        void *data;
        size_t len;
    } array;
    struct {
        const char *str;
        size_t len;
    } string;
} wclang_ffi_value_union_t;

/**
 * FFI value with type tag.
 */
struct wclang_ffi_value {
    wclang_ffi_type_t type;
    wclang_ffi_value_union_t value;
};

/* =============================================================================
 * Async Runtime Types
 * ============================================================================= */

/**
 * Async task handle.
 */
typedef uint64_t wclang_async_handle_t;

/** Invalid async handle sentinel */
#define WCLANG_ASYNC_INVALID_HANDLE ((wclang_async_handle_t)0)

/**
 * Async task status.
 */
typedef enum {
    WCLANG_ASYNC_PENDING   = 0,  /** Task created but not started */
    WCLANG_ASYNC_RUNNING   = 1,  /** Currently executing */
    WCLANG_ASYNC_SUSPENDED = 2,  /** Suspended (awaiting something) */
    WCLANG_ASYNC_COMPLETED = 3,  /** Successfully completed */
    WCLANG_ASYNC_FAILED    = 4,  /** Failed with error */
    WCLANG_ASYNC_CANCELLED = 5,  /** Cancelled */
} wclang_async_status_t;

/**
 * Async future/promise for result passing.
 */
typedef struct wclang_async_future wclang_async_future_t;

/**
 * Async executor handle.
 */
typedef struct wclang_async_executor wclang_async_executor_t;

/**
 * Async task structure.
 */
typedef struct wclang_async_task {
    wclang_async_handle_t handle;        /** Task handle */
    atomic_int           status;        /** Task status */
    void                *coro;         /** Coroutine context */
    void                *stack;        /** Task stack */
    size_t               stack_size;    /** Stack size */
    void                *result;       /** Task result */
    void                (*entry)(void*); /** Task entry point */
    void                *arg;          /** Task argument */
    struct wclang_async_task *parent;  /** Parent task */
    atomic_int          refcount;      /** Reference count */
    void                *ctx;          /** Task-local context */
} wclang_async_task_t;

/**
 * Async channel for message passing.
 */
typedef struct wclang_async_channel wclang_async_channel_t;

/**
 * Async mutex for synchronization.
 */
typedef struct wclang_async_mutex wclang_async_mutex_t;

/* =============================================================================
 * Signal Handling Types
 * ============================================================================= */

/**
 * Signal types that can be handled.
 */
typedef enum {
    WCLANG_SIGNAL_NONE          = 0,
    WCLANG_SIGNAL_SEGFAULT      = 1,  /** Segmentation fault */
    WCLANG_SIGNAL_STACKOVERFLOW = 2,  /** Stack overflow */
    WCLANG_SIGNAL_DIVBYZERO     = 3,  /** Division by zero */
    WCLANG_SIGNAL_ILLEGAL_INST   = 4,  /** Illegal instruction */
    WCLANG_SIGNAL_BUSERROR       = 5,  /** Bus error */
    WCLANG_SIGNAL_USER           = 6,  /** User-defined signal */
    WCLANG_SIGNAL_MAX            = 7,
} wclang_signal_type_t;

/**
 * Signal handler context.
 * Contains information about the signal that was raised.
 */
typedef struct {
    wclang_signal_type_t type;       /** Signal type */
    void               *address;    /** Faulting address (if applicable) */
    uintptr_t           pc;          /** Program counter at signal */
    uintptr_t           sp;          /** Stack pointer at signal */
    uintptr_t           bp;          /** Base pointer at signal */
    uint32_t            siginfo;     /** Additional signal info */
} wclang_signal_context_t;

/**
 * Signal handler callback function type.
 */
typedef void (*wclang_signal_handler_t)(wclang_signal_context_t *ctx);

/* =============================================================================
 * Panic/Error Handling Types
 * ============================================================================= */

/**
 * Panic reason enumeration.
 */
typedef enum {
    WCLANG_PANIC_NONE             = 0,
    WCLANG_PANIC_OUT_OF_MEMORY    = 1,
    WCLANG_PANIC_STACK_OVERFLOW   = 2,
    WCLANG_PANIC_NULL_POINTER     = 3,
    WCLANG_PANIC_DIVISION_BY_ZERO  = 4,
    WCLANG_PANIC_ASSERTION_FAILED  = 5,
    WCLANG_PANIC_FFI_ERROR         = 6,
    WCLANG_PANIC_RUNTIME_ERROR     = 7,
    WCLANG_PANIC_USER_PANIC        = 8,
    WCLANG_PANIC_MAX               = 9,
} wclang_panic_reason_t;

/**
 * Panic information structure.
 */
typedef struct {
    wclang_panic_reason_t reason;      /** Panic reason */
    const char           *message;      /** Panic message */
    const char           *file;         /** Source file */
    int                  line;          /** Source line */
    const char           *function;     /** Function name */
    void                 *stack_trace[32]; /** Stack trace (up to 32 frames) */
    int                  num_frames;   /** Actual frames in stack trace */
} wclang_panic_info_t;

/** Jump buffer for panic recovery (alias to platform-specific) */
typedef struct wclang_jmp_buf {
#if defined(_WIN32)
    uintptr_t registers[16];
#else
    jmp_buf registers;
#endif
    wclang_panic_info_t panic_info;
    bool initialized;
} wclang_jmp_buf_t;

/** Panic handler function type */
typedef _Noreturn void (*wclang_panic_handler_t)(wclang_panic_info_t *info);

/* =============================================================================
 * SIMD Types and Configuration
 * ============================================================================= */

/**
 * SIMD instruction set levels.
 * Ordered from least to most capable.
 */
typedef enum {
    WCLANG_SIMD_NONE     = 0,   /** No SIMD available */
    WCLANG_SIMD_SSE      = 1,   /** SSE (128-bit) */
    WCLANG_SIMD_SSE2     = 2,   /** SSE2 */
    WCLANG_SIMD_SSE3     = 3,   /** SSE3 */
    WCLANG_SIMD_SSSE3    = 4,   /** SSSE3 */
    WCLANG_SIMD_SSE4_1   = 5,   /** SSE4.1 */
    WCLANG_SIMD_SSE4_2   = 6,   /** SSE4.2 */
    WCLANG_SIMD_AVX      = 7,   /** AVX (256-bit) */
    WCLANG_SIMD_AVX2     = 8,   /** AVX2 (integer) */
    WCLANG_SIMD_AVX512F  = 9,   /** AVX-512 Foundation */
    WCLANG_SIMD_AVX512BW = 10,  /** AVX-512 Byte/Word */
    WCLANG_SIMD_MAX      = 11,
} wclang_simd_level_t;

/**
 * SIMD capability structure.
 */
typedef struct {
    wclang_simd_level_t max_level;     /** Maximum supported level */
    bool has_sse;
    bool has_sse2;
    bool has_sse3;
    bool has_ssse3;
    bool has_sse4_1;
    bool has_sse4_2;
    bool has_avx;
    bool has_avx2;
    bool has_avx512f;
    bool has_avx512bw;
    bool has_fma;
    bool has_f16c;
    bool has_popcnt;
} wclang_simd_caps_t;

/**
 * SIMD vector types for abstracting over different SIMD widths.
 */
#define WCLANG_SIMD_FLOAT32_SIZE  4   /** Number of f32 in SIMD vector */
#define WCLANG_SIMD_FLOAT64_SIZE  2   /** Number of f64 in SIMD vector */
#define WCLANG_SIMD_INT32_SIZE    4   /** Number of i32 in SIMD vector */
#define WCLANG_SIMD_INT64_SIZE    2   /** Number of i64 in SIMD vector */

#if defined(__AVX512F__)
    typedef __m512  wclang_simd_f32x16_t;
    typedef __m512d wclang_simd_f64x8_t;
    typedef __m512i wclang_simd_i32x16_t;
    typedef __m512i wclang_simd_i64x8_t;
#elif defined(__AVX__)
    typedef __m256  wclang_simd_f32x8_t;
    typedef __m256d wclang_simd_f64x4_t;
    typedef __m256i wclang_simd_i32x8_t;
    typedef __m256i wclang_simd_i64x4_t;
#elif defined(__SSE__) || defined(_M_X64) || defined(_M_IX86_FP)
    typedef __m128  wclang_simd_f32x4_t;
    typedef __m128d wclang_simd_f64x2_t;
    typedef __m128i wclang_simd_i32x4_t;
    typedef __m128i wclang_simd_i64x2_t;
#endif

/* =============================================================================
 * Memory Management API
 * ============================================================================= */

/**
 * @defgroup memory Memory Management
 * @{
 */

/**
 * Allocate memory with specified category and flags.
 *
 * @param size       Number of bytes to allocate
 * @param category   Allocation category (affects GC behavior)
 * @param flags      Allocation flags
 * @return           Pointer to allocated memory, or NULL on failure
 *
 * @note The returned pointer is guaranteed to be at least 8-byte aligned.
 *       For allocations >= 16 bytes, alignment is at least 16 bytes.
 */
WCLANG_API
void *wclang_alloc(
    size_t                size,
    wclang_alloc_category_t category,
    wclang_alloc_flags_t  flags
);

/**
 * Allocate aligned memory.
 *
 * @param size       Number of bytes to allocate
 * @param alignment  Required alignment (must be power of 2)
 * @param category   Allocation category
 * @param flags      Allocation flags
 * @return           Pointer to aligned memory, or NULL on failure
 */
WCLANG_API
void *wclang_alloc_aligned(
    size_t                size,
    size_t                alignment,
    wclang_alloc_category_t category,
    wclang_alloc_flags_t  flags
);

/**
 * Free memory allocated with wclang_alloc.
 *
 * @param ptr       Pointer returned by wclang_alloc
 * @param category  Category used during allocation
 */
WCLANG_API
void wclang_free(void *ptr, wclang_alloc_category_t category);

/**
 * Reallocate memory.
 *
 * @param ptr       Current pointer (may be NULL)
 * @param new_size  New size in bytes
 * @param category  Allocation category
 * @param flags     Allocation flags
 * @return          New pointer, or NULL on failure
 *
 * @note If reallocation fails, the original pointer remains valid.
 * @note If ptr is NULL, behaves like wclang_alloc.
 */
WCLANG_API
void *wclang_realloc(
    void                 *ptr,
    size_t                new_size,
    wclang_alloc_category_t category,
    wclang_alloc_flags_t  flags
);

/**
 * Allocate memory in a specific GC generation.
 *
 * @param size      Number of bytes to allocate
 * @param gen      Target generation
 * @param category Allocation category
 * @param flags    Allocation flags
 * @return         Pointer to allocated memory, or NULL on failure
 */
WCLANG_API
void *wclang_alloc_gen(
    size_t                   size,
    wclang_gc_generation_t   gen,
    wclang_alloc_category_t  category,
    wclang_alloc_flags_t     flags
);

/**
 * Duplicate a string.
 *
 * @param str   Null-terminated string to duplicate
 * @return      Newly allocated string copy, or NULL on failure
 */
WCLANG_API
char *wclang_strdup(const char *str);

/**
 * Allocate and zero-initialize memory.
 *
 * @param nmemb  Number of elements
 * @param size   Size of each element
 * @return       Zeroed memory, or NULL on failure
 */
WCLANG_API
void *wclang_calloc(size_t nmemb, size_t size);

/**
 * Get allocation stats.
 *
 * @param stats  Output structure for statistics
 */
WCLANG_API
void wclang_get_alloc_stats(uint64_t *allocated, uint64_t *freed, uint64_t *peak);

/** @} */ /* end of memory group */

/* =============================================================================
 * Garbage Collection API
 * ============================================================================= */

/**
 * @defgroup gc Garbage Collection
 * @{
 */

/**
 * Initialize the garbage collector.
 *
 * @param config  GC configuration (NULL for defaults)
 * @return        0 on success, negative error code on failure
 */
WCLANG_API
int wclang_gc_init(const wclang_gc_config_t *config);

/**
 * Shutdown the garbage collector.
 * Performs a final GC collection and releases resources.
 */
WCLANG_API
void wclang_gc_shutdown(void);

/**
 * Perform a garbage collection cycle.
 *
 * @param generation  Target generation to collect (or -1 for full GC)
 * @return           Number of bytes freed
 */
WCLANG_API
int64_t wclang_gc_collect(int generation);

/**
 * Trigger incremental GC step.
 *
 * @return  True if more work remains, false if GC is idle
 */
WCLANG_API
bool wclang_gc_step(void);

/**
 * Write barrier for GC tracking.
 * Must be called when storing a pointer into a heap object.
 *
 * @param obj    Object being modified
 * @param field  Field offset within object
 * @param value  New value being stored
 */
WCLANG_API
void wclang_gc_write_barrier(void *obj, size_t field, void *value);

/**
 * Post-write barrier for generational GC.
 *
 * @param obj  Object being modified
 */
WCLANG_API
void wclang_gc_post_write_barrier(void *obj);

/**
 * Read barrier for GC tracking.
 *
 * @param obj   Object being read from
 * @param field Field offset within object
 * @return      The actual pointer value (may differ if object moved)
 */
WCLANG_API
void *wclang_gc_read_barrier(void *obj, size_t field);

/**
 * Mark object as live (prevent collection).
 *
 * @param obj  Object to mark
 */
WCLANG_API
void wclang_gc_mark(void *obj);

/**
 * Register a root pointer for GC scanning.
 *
 * @param root  Pointer to the root variable
 * @param kind  Root kind identifier
 */
WCLANG_API
void wclang_gc_register_root(void **root, int kind);

/**
 * Unregister a root pointer.
 *
 * @param root  Previously registered root
 */
WCLANG_API
void wclang_gc_unregister_root(void **root);

/**
 * Pin object in memory (prevent moving).
 *
 * @param obj  Object to pin
 */
WCLANG_API
void wclang_gc_pin(void *obj);

/**
 * Unpin object (allow moving).
 *
 * @param obj  Object to unpin
 */
WCLANG_API
void wclang_gc_unpin(void *obj);

/**
 * Get current GC statistics.
 *
 * @param stats  Output structure for statistics
 */
WCLANG_API
void wclang_gc_get_stats(wclang_gc_stats_t *stats);

/**
 * Enable/disable GC.
 *
 * @param enabled  True to enable, false to disable
 */
WCLANG_API
void wclang_gc_set_enabled(bool enabled);

/**
 * Check if GC is currently enabled.
 *
 * @return  True if GC is enabled
 */
WCLANG_API
bool wclang_gc_is_enabled(void);

/**
 * Request GC notification when threshold reached.
 *
 * @param threshold  Threshold ratio (0.0 to 1.0)
 * @param callback   Callback function
 * @param arg        User argument for callback
 */
WCLANG_API
void wclang_gc_set_threshold_callback(
    double                   threshold,
    void                   (*callback)(void*),
    void                    *arg
);

/** @} */ /* end of gc group */

/* =============================================================================
 * Stack Management API
 * ============================================================================= */

/**
 * @defgroup stack Stack Management
 * @{
 */

/**
 * Push a value onto the execution stack.
 *
 * @param value  Value to push
 * @return       0 on success, negative on stack overflow
 */
WCLANG_API
int wclang_stack_push(uintptr_t value);

/**
 * Pop a value from the execution stack.
 *
 * @return  Value on top of stack
 *
 * @note Behavior is undefined if stack is empty.
 */
WCLANG_API
uintptr_t wclang_stack_pop(void);

/**
 * Get current stack pointer.
 *
 * @return  Current stack pointer value
 */
WCLANG_API
void *wclang_stack_get_sp(void);

/**
 * Get current frame pointer.
 *
 * @return  Current frame pointer value
 */
WCLANG_API
void *wclang_stack_get_fp(void);

/**
 * Get stack usage for current thread.
 *
 * @return  Number of bytes used on stack
 */
WCLANG_API
size_t wclang_stack_usage(void);

/**
 * Check if stack needs growth.
 *
 * @param required  Required additional stack space
 * @return          True if stack needs to grow
 */
WCLANG_API
bool wclang_stack_needs_growth(size_t required);

/**
 * Capture current stack frames.
 *
 * @param frames    Output array for frame pointers
 * @param max_frames Maximum frames to capture
 * @return          Number of frames captured
 */
WCLANG_API
int wclang_stack_capture(void **frames, int max_frames);

/** @} */ /* end of stack group */

/* =============================================================================
 * FFI API
 * ============================================================================= */

/**
 * @defgroup ffi Foreign Function Interface
 * @{
 */

/**
 * Register a function for FFI calling.
 *
 * @param name      Function name (for lookup)
 * @param func      Function pointer
 * @param signature Function signature
 * @param cconv     Calling convention
 * @param user_data User context data
 * @param dtor      User data destructor (may be NULL)
 * @return          Function handle, or WCLANG_FFI_INVALID_HANDLE on failure
 */
WCLANG_API
wclang_ffi_handle_t wclang_ffi_register(
    const char            *name,
    void                  *func,
    wclang_ffi_signature_t *signature,
    wclang_ffi_cconv_t    cconv,
    void                  *user_data,
    void                  (*dtor)(void*)
);

/**
 * Unregister a function.
 *
 * @param handle  Function handle from wclang_ffi_register
 * @return        0 on success, negative on error
 */
WCLANG_API
int wclang_ffi_unregister(wclang_ffi_handle_t handle);

/**
 * Look up a function by name.
 *
 * @param name  Function name
 * @return      Function handle, or WCLANG_FFI_INVALID_HANDLE if not found
 */
WCLANG_API
wclang_ffi_handle_t wclang_ffi_lookup(const char *name);

/**
 * Call a registered FFI function.
 *
 * @param handle  Function handle
 * @param args    Array of argument values
 * @param nargs   Number of arguments
 * @param result  Output for return value (may be NULL)
 * @return        0 on success, negative error code on failure
 */
WCLANG_API
int wclang_ffi_call(
    wclang_ffi_handle_t  handle,
    const wclang_ffi_value_t *args,
    int                  nargs,
    wclang_ffi_value_t  *result
);

/**
 * Call a raw function pointer with type information.
 *
 * @param func      Function pointer
 * @param sig       Function signature
 * @param cconv     Calling convention
 * @param args      Argument values
 * @param nargs     Number of arguments
 * @param result    Output for return value
 * @return          0 on success, negative on failure
 */
WCLANG_API
int wclang_ffi_call_raw(
    void                 *func,
    wclang_ffi_signature_t *sig,
    wclang_ffi_cconv_t   cconv,
    const wclang_ffi_value_t *args,
    int                  nargs,
    wclang_ffi_value_t  *result
);

/**
 * Create an FFI closure (callback).
 *
 * @param code      Code to execute
 * @param context   Context pointer passed to code
 * @param sig       Closure signature
 * @return          Closure handle, or NULL on failure
 */
WCLANG_API
wclang_ffi_closure_t *wclang_ffi_closure_create(
    void                  (*code)(void*, void*, void*),
    void                  *context,
    wclang_ffi_signature_t *sig
);

/**
 * Free an FFI closure.
 *
 * @param closure  Closure to free
 */
WCLANG_API
void wclang_ffi_closure_free(wclang_ffi_closure_t *closure);

/**
 * Convert a C value to an FFI value.
 *
 * @param type   Target FFI type
 * @param cval   C value pointer
 * @param result Output FFI value
 * @return       0 on success, negative on error
 */
WCLANG_API
int wclang_ffi_marshal_in(
    wclang_ffi_type_t    type,
    const void           *cval,
    wclang_ffi_value_t   *result
);

/**
 * Convert an FFI value to a C value.
 *
 * @param type   Source FFI type
 * @param fval   FFI value
 * @param cval   Output C value pointer
 * @return       0 on success, negative on error
 */
WCLANG_API
int wclang_ffi_marshal_out(
    wclang_ffi_type_t    type,
    const wclang_ffi_value_t *fval,
    void                 *cval
);

/** @} */ /* end of ffi group */

/* =============================================================================
 * Async Runtime API
 * ============================================================================= */

/**
 * @defgroup async Async Runtime
 * @{
 */

/**
 * Initialize the async runtime.
 *
 * @param num_workers  Number of worker threads (0 for auto)
 * @return              0 on success, negative on failure
 */
WCLANG_API
int wclang_async_init(int num_workers);

/**
 * Shutdown the async runtime.
 *
 * @param wait  Wait for pending tasks if true
 */
WCLANG_API
void wclang_async_shutdown(bool wait);

/**
 * Spawn a new async task.
 *
 * @param entry   Task entry point
 * @param arg     Argument to pass to entry
 * @param stack_size  Stack size (0 for default)
 * @return         Task handle, or WCLANG_ASYNC_INVALID_HANDLE on failure
 */
WCLANG_API
wclang_async_handle_t wclang_async_spawn(
    void (*entry)(void*),
    void *arg,
    size_t stack_size
);

/**
 * Await a task to complete.
 *
 * @param handle  Task handle
 * @return        0 on success, negative on failure
 */
WCLANG_API
int wclang_async_await(wclang_async_handle_t handle);

/**
 * Yield execution to the async runtime.
 *
 * @param timeout_ns  Maximum time to yield (0 = indefinite)
 * @return            0 on success, negative on timeout/cancel
 */
WCLANG_API
int wclang_async_yield(uint64_t timeout_ns);

/**
 * Sleep asynchronously.
 *
 * @param duration_ns  Sleep duration in nanoseconds
 */
WCLANG_API
void wclang_async_sleep(uint64_t duration_ns);

/**
 * Create an async future.
 *
 * @return  Future handle, or NULL on failure
 */
WCLANG_API
wclang_async_future_t *wclang_async_future_create(void);

/**
 * Resolve a future with a value.
 *
 * @param future  Future to resolve
 * @param value   Value (may be NULL)
 * @return        0 on success, negative on error
 */
WCLANG_API
int wclang_async_future_resolve(wclang_async_future_t *future, void *value);

/**
 * Get future value (blocking).
 *
 * @param future    Future to poll
 * @param timeout   Timeout in nanoseconds (0 = indefinite)
 * @param value     Output for value
 * @return          0 on success, ETIMEDOUT on timeout, negative on error
 */
WCLANG_API
int wclang_async_future_await(
    wclang_async_future_t *future,
    uint64_t             timeout,
    void                **value
);

/**
 * Create an async channel.
 *
 * @param capacity  Channel capacity (0 for rendezvous)
 * @return          Channel handle, or NULL on failure
 */
WCLANG_API
wclang_async_channel_t *wclang_async_channel_create(size_t capacity);

/**
 * Send to an async channel.
 *
 * @param channel  Channel
 * @param value    Value to send
 * @return         0 on success, negative on error
 */
WCLANG_API
int wclang_async_channel_send(wclang_async_channel_t *channel, void *value);

/**
 * Receive from an async channel.
 *
 * @param channel  Channel
 * @param value    Output for received value
 * @param timeout  Timeout in nanoseconds
 * @return         0 on success, ETIMEDOUT on timeout
 */
WCLANG_API
int wclang_async_channel_recv(
    wclang_async_channel_t *channel,
    void                  **value,
    uint64_t               timeout
);

/**
 * Create an async mutex.
 *
 * @return  Mutex handle, or NULL on failure
 */
WCLANG_API
wclang_async_mutex_t *wclang_async_mutex_create(void);

/**
 * Lock an async mutex.
 *
 * @param mutex  Mutex to lock
 */
WCLANG_API
void wclang_async_mutex_lock(wclang_async_mutex_t *mutex);

/**
 * Unlock an async mutex.
 *
 * @param mutex  Mutex to unlock
 */
WCLANG_API
void wclang_async_mutex_unlock(wclang_async_mutex_t *mutex);

/** @} */ /* end of async group */

/* =============================================================================
 * Signal Handling API
 * ============================================================================= */

/**
 * @defgroup signals Signal Handling
 * @{
 */

/**
 * Install a custom signal handler.
 *
 * @param sig      Signal type
 * @param handler  Handler function
 * @param old_handler  Output for previous handler (may be NULL)
 * @return          0 on success, negative on error
 */
WCLANG_API
int wclang_signal_handler_install(
    wclang_signal_type_t       sig,
    wclang_signal_handler_t    handler,
    wclang_signal_handler_t   *old_handler
);

/**
 * Get current signal context.
 *
 * @return  Current signal context, or NULL if not in signal handler
 */
WCLANG_API
wclang_signal_context_t *wclang_signal_get_context(void);

/**
 * Reset signal handlers to default.
 */
WCLANG_API
void wclang_signal_reset_handlers(void);

/** @} */ /* end of signals group */

/* =============================================================================
 * SIMD Intrinsics API
 * ============================================================================= */

/**
 * @defgroup simd SIMD Intrinsics
 * @{
 */

/**
 * Detect SIMD capabilities at runtime.
 *
 * @param caps  Output structure for capabilities
 */
WCLANG_API
void wclang_simd_detect(wclang_simd_caps_t *caps);

/**
 * Get current SIMD level.
 *
 * @return  Maximum SIMD level available
 */
WCLANG_API
wclang_simd_level_t wclang_simd_get_level(void);

/**
 * Check if SIMD is available.
 *
 * @return  True if any SIMD is available
 */
WCLANG_API
bool wclang_simd_available(void);

/**
 * Add arrays of floats (SIMD accelerated).
 *
 * @param dest   Output array
 * @param src1   First input array
 * @param src2   Second input array
 * @param count  Number of elements
 */
WCLANG_API
void wclang_simd_f32_add(float *restrict dest,
                         const float *restrict src1,
                         const float *restrict src2,
                         size_t count);

/**
 * Multiply arrays of floats (SIMD accelerated).
 *
 * @param dest   Output array
 * @param src1   First input array
 * @param src2   Second input array
 * @param count  Number of elements
 */
WCLANG_API
void wclang_simd_f32_mul(float *restrict dest,
                         const float *restrict src1,
                         const float *restrict src2,
                         size_t count);

/**
 * Fused multiply-add for float arrays.
 *
 * @param dest   Output array (dest = dest + src1 * src2)
 * @param src1   First input array
 * @param src2   Second input array
 * @param count  Number of elements
 */
WCLANG_API
void wclang_simd_f32_fma(float *restrict dest,
                          const float *restrict src1,
                          const float *restrict src2,
                          size_t count);

/**
 * Add arrays of doubles (SIMD accelerated).
 *
 * @param dest   Output array
 * @param src1   First input array
 * @param src2   Second input array
 * @param count  Number of elements
 */
WCLANG_API
void wclang_simd_f64_add(double *restrict dest,
                         const double *restrict src1,
                         const double *restrict src2,
                         size_t count);

/**
 * Multiply arrays of doubles (SIMD accelerated).
 *
 * @param dest   Output array
 * @param src1   First input array
 * @param src2   Second input array
 * @param count  Number of elements
 */
WCLANG_API
void wclang_simd_f64_mul(double *restrict dest,
                         const double *restrict src1,
                         const double *restrict src2,
                         size_t count);

/**
 * Fused multiply-add for double arrays.
 *
 * @param dest   Output array (dest = dest + src1 * src2)
 * @param src1   First input array
 * @param src2   Second input array
 * @param count  Number of elements
 */
WCLANG_API
void wclang_simd_f64_fma(double *restrict dest,
                          const double *restrict src1,
                          const double *restrict src2,
                          size_t count);

/**
 * Matrix multiplication (small matrices, SIMD accelerated).
 *
 * @param dest   Output matrix (row-major, size m x n)
 * @param lhs    Left matrix (row-major, size m x k)
 * @param rhs    Right matrix (row-major, size k x n)
 * @param m      Rows in dest/lhs
 * @param n      Cols in dest/rhs
 * @param k      Cols in lhs/rows in rhs
 */
WCLANG_API
void wclang_simd_matmul_f32(float *restrict dest,
                              const float *restrict lhs,
                              const float *restrict rhs,
                              size_t m, size_t n, size_t k);

/**
 * Matrix multiplication for doubles.
 *
 * @param dest   Output matrix (row-major, size m x n)
 * @param lhs    Left matrix (row-major, size m x k)
 * @param rhs    Right matrix (row-major, size k x n)
 * @param m      Rows in dest/lhs
 * @param n      Cols in dest/rhs
 * @param k      Cols in lhs/rows in rhs
 */
WCLANG_API
void wclang_simd_matmul_f64(double *restrict dest,
                              const double *restrict lhs,
                              const double *restrict rhs,
                              size_t m, size_t n, size_t k);

/**
 * SIMD-accelerated memory copy.
 *
 * @param dest   Destination buffer
 * @param src    Source buffer
 * @param n      Number of bytes to copy
 */
WCLANG_API
void wclang_simd_memcpy(void *restrict dest,
                         const void *restrict src,
                         size_t n);

/**
 * SIMD-accelerated memory set.
 *
 * @param dest   Destination buffer
 * @param c      Byte value to set
 * @param n      Number of bytes to set
 */
WCLANG_API
void wclang_simd_memset(void *dest, int c, size_t n);

/**
 * Compute horizontal sum of float array.
 *
 * @param arr    Input array
 * @param count  Number of elements
 * @return       Sum of all elements
 */
WCLANG_API
float wclang_simd_f32_hsum(const float *arr, size_t count);

/**
 * Compute horizontal sum of double array.
 *
 * @param arr    Input array
 * @param count  Number of elements
 * @return       Sum of all elements
 */
WCLANG_API
double wclang_simd_f64_hsum(const double *arr, size_t count);

/** @} */ /* end of simd group */

/* =============================================================================
 * Runtime Initialization API
 * ============================================================================= */

/**
 * @defgroup runtime Runtime Initialization
 * @{
 */

/**
 * Initialize the entire WClang runtime system.
 *
 * @param config  Runtime configuration (NULL for defaults)
 * @return        0 on success, negative error code on failure
 *
 * This function initializes all runtime subsystems including:
 * - Memory management and GC
 * - Signal handlers
 * - Async runtime
 * - FFI subsystem
 * - SIMD detection
 */
WCLANG_API
int wclang_runtime_init(const void *config);

/**
 * Shutdown the entire WClang runtime system.
 *
 * This function cleanly shuts down all runtime subsystems and
 * performs necessary cleanup. After this call, no runtime functions
 * should be called except wclang_runtime_init() to reinitialize.
 */
WCLANG_API
void wclang_runtime_shutdown(void);

/**
 * Check if runtime is initialized.
 *
 * @return  True if runtime is initialized
 */
WCLANG_API
bool wclang_runtime_initialized(void);

/**
 * Get runtime version string.
 *
 * @return  Version string
 */
WCLANG_API
const char *wclang_runtime_version(void);

/**
 * Get runtime build information.
 *
 * @return  Build info string
 */
WCLANG_API
const char *wclang_runtime_build_info(void);

/** @} */ /* end of runtime group */

/* =============================================================================
 * Panic/Error Handling API
 * ============================================================================= */

/**
 * @defgroup panic Panic Handling
 * @{
 */

/**
 * Trigger a panic with formatted message.
 *
 * @param reason  Panic reason
 * @param file    Source file
 * @param line    Source line
 * @param func    Function name
 * @param fmt     Printf-style format string
 * @param ...     Format arguments
 */
WCLANG_API
wclang_noreturn_void wclang_panic(
    wclang_panic_reason_t reason,
    const char           *file,
    int                  line,
    const char           *func,
    const char           *fmt,
    ...
) __attribute__((format(printf, 5, 6)));

/**
 * Set custom panic handler.
 *
 * @param handler  Panic handler function
 * @return          Previous panic handler
 */
WCLANG_API
wclang_panic_handler_t wclang_set_panic_handler(wclang_panic_handler_t handler);

/**
 * Save panic jump buffer.
 *
 * @param env   Jump buffer to save
 * @return      0 on initial save, non-zero if longjmp returns
 */
WCLANG_API
int wclang_setjmp(wclang_jmp_buf_t *env);

/**
 * Jump to saved panic point.
 *
 * @param env   Jump buffer from wclang_setjmp
 * @param val   Value to pass to setjmp return
 */
WCLANG_API
wclang_noreturn_void wclang_longjmp(wclang_jmp_buf_t *env, int val);

/**
 * Get last panic information.
 *
 * @return  Last panic info, or NULL if no panic
 */
WCLANG_API
const wclang_panic_info_t *wclang_get_panic_info(void);

/**
 * Check if currently unwinding due to panic.
 *
 * @return  True if panicking
 */
WCLANG_API
bool wclang_is_panicking(void);

/**
 * Attempt to recover from panic.
 *
 * @return  True if recovery was attempted
 */
WCLANG_API
bool wclang_try_recover(void);

/** @} */ /* end of panic group */

/* =============================================================================
 * Utility Functions
 * ============================================================================= */

/**
 * @defgroup utils Utilities
 * @{
 */

/**
 * Abort with formatted message.
 *
 * @param file  Source file
 * @param line  Source line
 * @param fmt   Format string
 * @param ...   Format arguments
 */
WCLANG_API
wclang_noreturn_void wclang_abort(
    const char *file,
    int        line,
    const char *fmt,
    ...
) __attribute__((format(printf, 3, 4)));

/**
 * Assert with message.
 *
 * @param cond   Assertion condition
 * @param file   Source file
 * @param line   Source line
 * @param fmt    Message format
 * @param ...    Format arguments
 */
WCLANG_API
void wclang_assert(
    bool       cond,
    const char *file,
    int        line,
    const char *fmt,
    ...
) __attribute__((format(printf, 4, 5)));

/**
 * Memory fence for acquire semantics.
 */
WCLANG_API
void wclang_acquire_fence(void);

/**
 * Memory fence for release semantics.
 */
WCLANG_API
void wclang_release_fence(void);

/**
 * Compiler memory barrier.
 */
WCLANG_API
void wclang_compiler_barrier(void);

/** @} */ /* end of utils group */

/* =============================================================================
 * Compile-time Type-Safe Macros
 * ============================================================================= */

/**
 * @defgroup generic Generic Selection Utilities
 * @{
 */

#ifdef __STDC_VERSION__ && __STDC_VERSION__ >= 201112L

/**
 * Type-safe allocation macro using _Generic.
 * Allocates memory appropriate for the type.
 *
 * @param type   Type to allocate
 * @param count  Number of elements
 * @return       Pointer to allocated memory
 *
 * @code
 * int *arr = WCLANG_NEW(int, 100);
 * MyStruct *obj = WCLANG_NEW(MyStruct, 1);
 * @endcode
 */
#define WCLANG_NEW(type, count)                                                  \
    _Generic((type)0,                                                            \
        char:           (type*)wclang_alloc((count) * sizeof(char), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        unsigned char:  (type*)wclang_alloc((count) * sizeof(unsigned char), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        short:          (type*)wclang_alloc((count) * sizeof(short), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        unsigned short: (type*)wclang_alloc((count) * sizeof(unsigned short), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        int:            (type*)wclang_alloc((count) * sizeof(int), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        unsigned int:   (type*)wclang_alloc((count) * sizeof(unsigned int), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        long:           (type*)wclang_alloc((count) * sizeof(long), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        unsigned long:  (type*)wclang_alloc((count) * sizeof(unsigned long), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        long long:      (type*)wclang_alloc((count) * sizeof(long long), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        unsigned long long: (type*)wclang_alloc((count) * sizeof(unsigned long long), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        float:          (type*)wclang_alloc((count) * sizeof(float), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        double:         (type*)wclang_alloc((count) * sizeof(double), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED), \
        default:        (type*)wclang_alloc((count) * sizeof(type), WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED) \
    )

/**
 * Type-safe free macro.
 *
 * @param ptr  Pointer to free
 */
#define WCLANG_FREE(ptr)                                                         \
    do {                                                                         \
        typeof(ptr) _ptr = (ptr);                                                \
        if (_ptr != NULL) {                                                      \
            wclang_free(_ptr, WCLANG_ALLOC_DEFAULT);                             \
        }                                                                        \
    } while (0)

/**
 * Type-safe reallocation macro.
 *
 * @param ptr    Current pointer
 * @param type   Target type
 * @param count  New element count
 * @return       Reallocated pointer
 */
#define WCLANG_REALLOC(ptr, type, count)                                         \
    _Generic((type)0,                                                            \
        default: (type*)wclang_realloc((ptr), (count) * sizeof(type),           \
                                        WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_NONE) \
    )

#endif /* __STDC_VERSION__ >= 201112L */

/** @} */ /* end of generic group */

/* =============================================================================
 * Assertion Macros
 * ============================================================================= */

/**
 * Unconditionally abort with file and line info.
 */
#define WCLANG_UNREACHABLE()                                                     \
    wclang_abort(__FILE__, __LINE__, "unreachable code reached")

/**
 * Assert expression is true.
 */
#define WCLANG_ASSERT(expr, ...)                                                 \
    wclang_assert((bool)(expr), __FILE__, __LINE__, "" __VA_ARGS__)

/**
 * Assert expression is true with message.
 */
#define WCLANG_ASSERT_MSG(expr, msg, ...)                                        \
    wclang_assert((bool)(expr), __FILE__, __LINE__, msg, ##__VA_ARGS__)

/**
 * Assert with runtime check even in release.
 */
#define WCLANG_DASSERT(expr, ...)                                                \
    wclang_assert((bool)(expr), __FILE__, __LINE__, "" __VA_ARGS__)

/* =============================================================================
 * Inline Implementation Header
 * ============================================================================= */

/* Include inline implementations if requested */
#ifdef WCLANG_IMPLEMENTATION
#include "wclang_runtime_impl.h"
#endif

#endif /* WCLANG_RUNTIME_H */
