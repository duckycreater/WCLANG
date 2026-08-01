/**
 * @file runtime_entry.c
 * @brief WClang Runtime Entry Point and Signal Handlers
 *
 * This file provides the main runtime initialization, shutdown,
 * signal handling, and panic mechanisms for the WClang runtime.
 *
 * @author WClang Team
 * @version 1.0.0
 */

#define WCLANG_RUNTIME_IMPLEMENTATION
#include "wclang_runtime.h"

#include <assert.h>
#include <errno.h>
#include <setjmp.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Platform-specific includes */
#if defined(WCLANG_PLATFORM_WINDOWS)
    #include <windows.h>
    #include <excpt.h>
    #define NOMINMAX
#elif defined(WCLANG_PLATFORM_LINUX)
    #include <unistd.h>
    #include <sys/mman.h>
    #include <sys/resource.h>
    #include <pthread.h>
    #include <ucontext.h>
    #include <execinfo.h>
#elif defined(WCLANG_PLATFORM_MACOS)
    #include <unistd.h>
    #include <sys/mman.h>
    #include <pthread.h>
    #include <ucontext.h>
    #include <execinfo.h>
#endif

/* =============================================================================
 * Forward Declarations
 * ============================================================================= */

static int runtime_init_gc(void);
static void runtime_shutdown_gc(void);
static int runtime_init_signals(void);
static void runtime_shutdown_signals(void);
static int runtime_init_async(void);
static void runtime_shutdown_async(void);
static int runtime_init_ffi(void);
static void runtime_shutdown_ffi(void);
static void runtime_init_simd(void);

/* =============================================================================
 * Global Runtime State
 * ============================================================================= */

/**
 * Runtime state structure containing all subsystem states.
 */
typedef struct {
    atomic_int          initialized;       /** Initialization flag */
    atomic_int          shutting_down;     /** Shutdown in progress */
    wclang_gc_state_t  *gc_state;         /** GC state */
    void               *async_rt;         /** Async runtime */
    void               *ffi_table;        /** FFI function table */
    wclang_simd_caps_t  simd_caps;         /** SIMD capabilities */
    atomic_int          gc_enabled;        /** GC enabled flag */
    size_t              heap_allocated;     /** Total heap allocated */
    size_t              heap_freed;        /** Total heap freed */
    size_t              heap_peak;         /** Peak heap usage */
    uint64_t            alloc_count;       /** Total allocation count */
    uint64_t            free_count;        /** Total free count */
} runtime_state_t;

/** Global runtime state - initialized on startup */
static runtime_state_t g_runtime = {
    .initialized   = ATOMIC_VAR_INIT(0),
    .shutting_down = ATOMIC_VAR_INIT(0),
    .gc_state      = NULL,
    .async_rt      = NULL,
    .ffi_table     = NULL,
    .simd_caps     = { .max_level = WCLANG_SIMD_NONE },
    .gc_enabled    = ATOMIC_VAR_INIT(1),
    .heap_allocated = 0,
    .heap_freed    = 0,
    .heap_peak     = 0,
    .alloc_count   = 0,
    .free_count    = 0,
};

/** Thread-local storage for panic handling */
static WCLANG_THREAD_LOCAL wclang_jmp_buf_t *g_panic_jmp_buf = NULL;

/** Current panic handler */
static atomic_ptr_t g_panic_handler = ATOMIC_VAR_INIT(NULL);

/** Last panic information */
static wclang_panic_info_t g_last_panic;

/** Current signal context for handler access */
static WCLANG_THREAD_LOCAL wclang_signal_context_t *g_current_signal_ctx = NULL;

/** Stored old signal handlers */
static struct {
    void (*sigsegv)(int, siginfo_t*, void*);
    void (*sigstkflt)(int, siginfo_t*, void*);
    void (*sigfpe)(int, siginfo_t*, void*);
    void (*sigill)(int, siginfo_t*, void*);
    void (*sigbus)(int, siginfo_t*, void*);
    void (*sigabrt)(int, siginfo_t*, void*);
} g_old_handlers;

/** Panic jump buffer for emergency recovery */
static wclang_jmp_buf_t g_emergency_jmp_buf;
static atomic_int g_has_emergency_jmp = ATOMIC_VAR_INIT(0);

/* =============================================================================
 * Panic Handling Implementation
 * ============================================================================= */

/**
 * Default panic handler that prints message and aborts.
 */
static void default_panic_handler(wclang_panic_info_t *info) {
    fprintf(stderr, "\n=== WClang Panic ===\n");
    fprintf(stderr, "Reason: %d\n", info->reason);
    if (info->message) {
        fprintf(stderr, "Message: %s\n", info->message);
    }
    if (info->file) {
        fprintf(stderr, "Location: %s:%d\n", info->file, info->line);
    }
    if (info->function) {
        fprintf(stderr, "Function: %s\n", info->function);
    }
    if (info->num_frames > 0) {
        fprintf(stderr, "Stack trace:\n");
        for (int i = 0; i < info->num_frames && i < 16; i++) {
            fprintf(stderr, "  #%d %p\n", i, info->stack_trace[i]);
        }
    }
    fprintf(stderr, "====================\n");
    fflush(stderr);
    abort();
}

/**
 * Capture current stack trace into buffer.
 */
static void capture_stack_trace(void **frames, int max_frames) {
#if defined(WCLANG_PLATFORM_LINUX) || defined(WCLANG_PLATFORM_MACOS)
    int count = backtrace(frames, max_frames);
    (void)count; /* Silence unused warning */
#elif defined(WCLANG_PLATFORM_WINDOWS)
    /* Windows stack walking - simplified */
    CONTEXT context;
    memset(&context, 0, sizeof(context));
    context.ContextFlags = CONTEXT_FULL;
    RtlCaptureContext(&context);

#if defined(_WIN64)
    STACKFRAME64 frame;
    memset(&frame, 0, sizeof(frame));
    frame.AddrPC.Offset = context.Rip;
    frame.AddrStack.Offset = context.Rsp;
    frame.AddrFrame.Offset = context.Rbp;
    frame.AddrPC.Mode = AddrModeFlat;
    frame.AddrStack.Mode = AddrModeFlat;
    frame.AddrFrame.Mode = AddrModeFlat;

    int idx = 0;
    while (idx < max_frames && WalkStackFrame64(&frame, GetCurrentThread(),
        NULL, NULL, NULL, &context, NULL)) {
        frames[idx++] = (void*)frame.AddrPC.Offset;
    }
#else
    STACKFRAME32 frame;
    memset(&frame, 0, sizeof(frame));
    frame.AddrPC.Offset = context.Eip;
    frame.AddrStack.Offset = context.Esp;
    frame.AddrFrame.Offset = context.Ebp;
    frame.AddrPC.Mode = AddrModeFlat;
    frame.AddrStack.Mode = AddrModeFlat;
    frame.AddrFrame.Mode = AddrModeFlat;

    int idx = 0;
    while (idx < max_frames && WalkStackFrame32(&frame, GetCurrentThread(),
        NULL, NULL, NULL, &context, NULL)) {
        frames[idx++] = (void*)frame.AddrPC.Offset;
    }
#endif

#else
    /* Unsupported platform - no stack trace */
    (void)frames;
    (void)max_frames;
#endif
}

/**
 * Implementation of wclang_panic.
 */
WCLANG_API wclang_noreturn_void wclang_panic(
    wclang_panic_reason_t reason,
    const char           *file,
    int                  line,
    const char           *func,
    const char           *fmt,
    ...
) {
    /* Build panic info */
    wclang_panic_info_t info = {
        .reason = reason,
        .message = NULL,
        .file = file,
        .line = line,
        .function = func,
        .num_frames = 0,
    };

    /* Format message if provided */
    if (fmt != NULL && fmt[0] != '\0') {
        char buffer[1024];
        va_list args;
        va_start(args, fmt);
        vsnprintf(buffer, sizeof(buffer), fmt, args);
        va_end(args);
        buffer[sizeof(buffer) - 1] = '\0';
        /* Store pointer to static buffer (will be overwritten on next panic) */
        static char panic_message_buffer[1024];
        strncpy(panic_message_buffer, buffer, sizeof(panic_message_buffer) - 1);
        panic_message_buffer[sizeof(panic_message_buffer) - 1] = '\0';
        info.message = panic_message_buffer;
    }

    /* Capture stack trace */
    capture_stack_trace(info.stack_trace, 32);
    info.num_frames = 32;

    /* Store last panic */
    memcpy(&g_last_panic, &info, sizeof(info));

    /* Check for panic handler first */
    wclang_panic_handler_t handler =
        atomic_load_explicit(&g_panic_handler, memory_order_acquire);
    if (handler != NULL) {
        handler(&info);
        /* Handler should not return */
    }

    /* Try thread-local jump buffer */
    wclang_jmp_buf_t *jmp = g_panic_jmp_buf;
    if (jmp != NULL && jmp->initialized) {
        g_runtime.shutting_down = 1;
        memcpy(&jmp->panic_info, &info, sizeof(info));
        longjmp((void*)jmp, 1);
        /* Never returns */
    }

    /* Try emergency jump buffer */
    if (atomic_load_explicit(&g_has_emergency_jmp, memory_order_acquire)) {
        g_runtime.shutting_down = 1;
        memcpy(&g_emergency_jmp_buf.panic_info, &info, sizeof(info));
        longjmp((void*)&g_emergency_jmp_buf, 1);
        /* Never returns */
    }

    /* No recovery possible - use default handler */
    default_panic_handler(&info);

    /* Ensure we don't continue */
    for (;;) {
#if defined(__GNUC__) || defined(__clang__)
        __builtin_unreachable();
#endif
        abort();
    }
}

/**
 * Implementation of wclang_setjmp.
 */
WCLANG_API int wclang_setjmp(wclang_jmp_buf_t *env) {
    if (env == NULL) {
        return -1;
    }

    env->initialized = true;
    memset(&env->panic_info, 0, sizeof(env->panic_info));

#if defined(WCLANG_PLATFORM_WINDOWS)
    /* Windows x64 structured exception handling */
    __try {
        __asm {
            mov [env.registers + 0], rax
            mov [env.registers + 8], rbx
            mov [env.registers + 16], rcx
            mov [env.registers + 24], rdx
            mov [env.registers + 32], rsi
            mov [env.registers + 40], rdi
            mov [env.registers + 48], rbp
            mov [env.registers + 56], rsp
            mov [env.registers + 64], r8
            mov [env.registers + 72], r9
            mov [env.registers + 80], r10
            mov [env.registers + 88], r11
            mov [env.registers + 96], r12
            mov [env.registers + 104], r13
            mov [env.registers + 112], r14
            mov [env.registers + 120], r15
        }
        env->registers[16] = (uintptr_t)_ReturnAddress();
    }
    __except(EXCEPTION_EXECUTE_HANDLER) {
        return -1;
    }
#else
    /* POSIX setjmp */
    int result = setjmp(env->registers);
    if (result == 0) {
        /* First call - capture registers */
        env->registers[0] = 0; /* Mark as initialized */
    }
#endif

    return result;
}

/**
 * Implementation of wclang_longjmp.
 */
WCLANG_API wclang_noreturn_void wclang_longjmp(wclang_jmp_buf_t *env, int val) {
    if (env == NULL || !env->initialized) {
        /* Invalid buffer - trigger panic */
        wclang_panic(WCLANG_PANIC_RUNTIME_ERROR, __FILE__, __LINE__,
                     __func__, "longjmp to uninitialized buffer");
    }

#if defined(WCLANG_PLATFORM_WINDOWS)
    __asm {
        mov rax, [env.registers + 0]
        mov rbx, [env.registers + 8]
        mov rcx, [env.registers + 16]
        mov rdx, [env.registers + 24]
        mov rsi, [env.registers + 32]
        mov rdi, [env.registers + 40]
        mov rbp, [env.registers + 48]
        mov rsp, [env.registers + 56]
        mov r8,  [env.registers + 64]
        mov r9,  [env.registers + 72]
        mov r10, [env.registers + 80]
        mov r11, [env.registers + 88]
        mov r12, [env.registers + 96]
        mov r13, [env.registers + 104]
        mov r14, [env.registers + 112]
        mov r15, [env.registers + 120]
        mov rcx, [env.registers + 128]  /* return address */
    }
#else
    longjmp(env->registers, val ? val : 1);
#endif

    /* Never reached */
    for (;;);
}

/* =============================================================================
 * Signal Handler Implementation
 * ============================================================================= */

/**
 * Map signal number to WClang signal type.
 */
static wclang_signal_type_t map_signal_type(int sig) {
    switch (sig) {
        case SIGSEGV: return WCLANG_SIGNAL_SEGFAULT;
        case SIGSTKFLT: return WCLANG_SIGNAL_STACKOVERFLOW;
        case SIGFPE: return WCLANG_SIGNAL_DIVBYZERO;
        case SIGILL: return WCLANG_SIGNAL_ILLEGAL_INST;
        case SIGBUS: return WCLANG_SIGNAL_BUSERROR;
        default: return WCLANG_SIGNAL_USER;
    }
}

/**
 * Fill signal context from platform-specific info.
 */
static void fill_signal_context(wclang_signal_context_t *ctx,
                                int sig, siginfo_t *info, void *ucontext) {
    ctx->type = map_signal_type(sig);
    ctx->address = NULL;
    ctx->pc = 0;
    ctx->sp = 0;
    ctx->bp = 0;
    ctx->siginfo = 0;

    if (info != NULL) {
        if (info->si_addr != NULL) {
            ctx->address = info->si_addr;
        }
        ctx->siginfo = info->si_code;
    }

#if defined(WCLANG_PLATFORM_LINUX)
    if (ucontext != NULL) {
        ucontext_t *uc = (ucontext_t*)ucontext;
        ctx->pc = (uintptr_t)uc->uc_mcontext.gregs[REG_RIP];
        ctx->sp = (uintptr_t)uc->uc_mcontext.gregs[REG_RSP];
        ctx->bp = (uintptr_t)uc->uc_mcontext.gregs[REG_RBP];
    }
#elif defined(WCLANG_PLATFORM_MACOS)
    if (ucontext != NULL) {
        ucontext_t *uc = (ucontext_t*)ucontext;
#if defined(__x86_64__)
        ctx->pc = (uintptr_t)uc->uc_mcontext->__ss.__rip;
        ctx->sp = (uintptr_t)uc->uc_mcontext->__ss.__rsp;
        ctx->bp = (uintptr_t)uc->uc_mcontext->__ss.__rbp;
#elif defined(__aarch64__)
        ctx->pc = (uintptr_t)uc->uc_mcontext->__ss.__pc;
        ctx->sp = (uintptr_t)uc->uc_mcontext->__ss.__sp;
        ctx->bp = (uintptr_t)uc->uc_mcontext->__ss.__x29;
#endif
    }
#elif defined(WCLANG_PLATFORM_WINDOWS)
    if (ucontext != NULL) {
        CONTEXT *ctx_win = (CONTEXT*)ucontext;
#if defined(_WIN64)
        ctx->pc = ctx_win->Rip;
        ctx->sp = ctx_win->Rsp;
        ctx->bp = ctx_win->Rbp;
#else
        ctx->pc = ctx_win->Eip;
        ctx->sp = ctx_win->Esp;
        ctx->bp = ctx_win->Ebp;
#endif
    }
#endif
}

/**
 * Handle segmentation fault.
 */
static void handle_sigsegv(int sig, siginfo_t *info, void *ucontext) {
    (void)sig;
    wclang_signal_context_t ctx;
    fill_signal_context(&ctx, sig, info, ucontext);

    /* Store for wclang_signal_get_context() */
    g_current_signal_ctx = &ctx;

    /* Try to handle gracefully */
    if (ctx.address == NULL) {
        wclang_panic(WCLANG_PANIC_NULL_POINTER, __FILE__, __LINE__,
                     __func__, "NULL pointer access");
    } else {
        char buf[128];
        snprintf(buf, sizeof(buf), "Segmentation fault at address %p", ctx.address);
        wclang_panic(WCLANG_PANIC_NULL_POINTER, __FILE__, __LINE__,
                     __func__, "%s", buf);
    }

    /* If panic returns, chain to old handler */
    if (g_old_handlers.sigsegv != NULL && g_old_handlers.sigsegv != (void(*)(int, siginfo_t*, void*))SIG_DFL) {
        g_old_handlers.sigsegv(sig, info, ucontext);
    } else {
        abort();
    }
}

/**
 * Handle stack overflow.
 */
static void handle_sigstkflt(int sig, siginfo_t *info, void *ucontext) {
    (void)sig;
    wclang_signal_context_t ctx;
    fill_signal_context(&ctx, sig, info, ucontext);

    g_current_signal_ctx = &ctx;

    wclang_panic(WCLANG_PANIC_STACK_OVERFLOW, __FILE__, __LINE__,
                 __func__, "Stack overflow detected");

    if (g_old_handlers.sigstkflt != NULL) {
        g_old_handlers.sigstkflt(sig, info, ucontext);
    }
    abort();
}

/**
 * Handle floating point exceptions.
 */
static void handle_sigfpe(int sig, siginfo_t *info, void *ucontext) {
    (void)sig;
    wclang_signal_context_t ctx;
    fill_signal_context(&ctx, sig, info, ucontext);

    g_current_signal_ctx = &ctx;

    const char *msg = "Unknown floating point exception";
    if (info != NULL) {
        switch (info->si_code) {
            case FPE_INTDIV: msg = "Integer division by zero"; break;
            case FPE_INTOVF: msg = "Integer overflow"; break;
            case FPE_FLTDIV: msg = "Floating point division by zero"; break;
            case FPE_FLTOVF: msg = "Floating point overflow"; break;
            case FPE_FLTUND: msg = "Floating point underflow"; break;
            case FPE_FLTRES: msg = "Floating point inexact result"; break;
            case FPE_FLTINV: msg = "Invalid floating point operation"; break;
            case FPE_FLTSUB: msg = "Subscript out of range"; break;
        }
    }

    wclang_panic(WCLANG_PANIC_DIVISION_BY_ZERO, __FILE__, __LINE__,
                 __func__, "%s", msg);

    if (g_old_handlers.sigfpe != NULL) {
        g_old_handlers.sigfpe(sig, info, ucontext);
    }
    abort();
}

/**
 * Handle illegal instruction.
 */
static void handle_sigill(int sig, siginfo_t *info, void *ucontext) {
    (void)sig;
    wclang_signal_context_t ctx;
    fill_signal_context(&ctx, sig, info, ucontext);

    g_current_signal_ctx = &ctx;

    wclang_panic(WCLANG_PANIC_RUNTIME_ERROR, __FILE__, __LINE__,
                 __func__, "Illegal instruction executed at %p", (void*)ctx.pc);

    if (g_old_handlers.sigill != NULL) {
        g_old_handlers.sigill(sig, info, ucontext);
    }
    abort();
}

/**
 * Handle bus error.
 */
static void handle_sigbus(int sig, siginfo_t *info, void *ucontext) {
    (void)sig;
    wclang_signal_context_t ctx;
    fill_signal_context(&ctx, sig, info, ucontext);

    g_current_signal_ctx = &ctx;

    wclang_panic(WCLANG_PANIC_RUNTIME_ERROR, __FILE__, __LINE__,
                 __func__, "Bus error at address %p", ctx.address);

    if (g_old_handlers.sigbus != NULL) {
        g_old_handlers.sigbus(sig, info, ucontext);
    }
    abort();
}

/**
 * Handle abort signal.
 */
static void handle_sigabrt(int sig, siginfo_t *info, void *ucontext) {
    (void)sig;
    (void)info;
    (void)ucontext;

    /* Don't recurse on abort */
    if (g_old_handlers.sigabrt != NULL) {
        g_old_handlers.sigabrt(sig, info, ucontext);
    }
    abort();
}

/* =============================================================================
 * Runtime Initialization and Shutdown
 * ============================================================================= */

/**
 * Initialize signal handlers.
 */
static int runtime_init_signals(void) {
    struct sigaction sa;
    int result;

    /* Setup stack for signal handlers */
    stack_t sigstk;
    sigstk.ss_size = SIGSTKSZ;
    sigstk.ss_flags = 0;
#if defined(WCLANG_PLATFORM_LINUX)
    sigstk.ss_sp = mmap(NULL, SIGSTKSZ, PROT_READ | PROT_WRITE,
                         MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (sigstk.ss_sp == MAP_FAILED) {
        sigstk.ss_sp = NULL;
        sigstk.ss_flags = SS_DISABLE;
    }
#endif
    if (sigaltstack(&sigstk, NULL) != 0) {
        /* Non-fatal - continue without alternate stack */
    }

    /* SIGSEGV handler */
    memset(&sa, 0, sizeof(sa));
    sa.sa_sigaction = handle_sigsegv;
    sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigemptyset(&sa.sa_mask);

    result = sigaction(SIGSEGV, &sa, &g_old_handlers.sigsegv);
    if (result != 0) {
        return -1;
    }

    /* SIGFPE handler */
    memset(&sa, 0, sizeof(sa));
    sa.sa_sigaction = handle_sigfpe;
    sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigemptyset(&sa.sa_mask);

    result = sigaction(SIGFPE, &sa, &g_old_handlers.sigfpe);
    if (result != 0) {
        return -2;
    }

    /* SIGSTKFLT handler (Linux-specific) */
#ifdef SIGSTKFLT
    memset(&sa, 0, sizeof(sa));
    sa.sa_sigaction = handle_sigstkflt;
    sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigemptyset(&sa.sa_mask);

    result = sigaction(SIGSTKFLT, &sa, &g_old_handlers.sigstkflt);
    if (result != 0) {
        /* Non-fatal - some platforms don't have SIGSTKFLT */
    }
#endif

    /* SIGILL handler */
    memset(&sa, 0, sizeof(sa));
    sa.sa_sigaction = handle_sigill;
    sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigemptyset(&sa.sa_mask);

    result = sigaction(SIGILL, &sa, &g_old_handlers.sigill);
    if (result != 0) {
        return -3;
    }

    /* SIGBUS handler */
    memset(&sa, 0, sizeof(sa));
    sa.sa_sigaction = handle_sigbus;
    sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigemptyset(&sa.sa_mask);

    result = sigaction(SIGBUS, &sa, &g_old_handlers.sigbus);
    if (result != 0) {
        return -4;
    }

    /* SIGABRT handler */
    memset(&sa, 0, sizeof(sa));
    sa.sa_handler = handle_sigabrt;
    sa.sa_flags = 0;
    sigemptyset(&sa.sa_mask);

    sigaction(SIGABRT, &sa, &g_old_handlers.sigabrt);

    return 0;
}

/**
 * Reset signal handlers to defaults.
 */
static void runtime_shutdown_signals(void) {
    struct sigaction sa;
    memset(&sa, 0, sizeof(sa));
    sa.sa_handler = SIG_DFL;
    sa.sa_flags = 0;
    sigemptyset(&sa.sa_mask);

    sigaction(SIGSEGV, &sa, NULL);
    sigaction(SIGFPE, &sa, NULL);
    sigaction(SIGILL, &sa, NULL);
    sigaction(SIGBUS, &sa, NULL);
    sigaction(SIGABRT, &sa, NULL);
#ifdef SIGSTKFLT
    sigaction(SIGSTKFLT, &sa, NULL);
#endif

    /* Disable alternate signal stack */
    stack_t sigstk;
    sigstk.ss_flags = SS_DISABLE;
    sigaltstack(&sigstk, NULL);
}

/**
 * Initialize GC subsystem.
 */
static int runtime_init_gc(void) {
    wclang_gc_config_t config = WCLANG_GC_CONFIG_DEFAULT;
    int result = wclang_gc_init(&config);
    return result;
}

/**
 * Shutdown GC subsystem.
 */
static void runtime_shutdown_gc(void) {
    wclang_gc_shutdown();
}

/**
 * Initialize async runtime.
 */
static int runtime_init_async(void) {
    return wclang_async_init(0);
}

/**
 * Shutdown async runtime.
 */
static void runtime_shutdown_async(void) {
    wclang_async_shutdown(true);
}

/**
 * Initialize FFI subsystem.
 */
static int runtime_init_ffi(void) {
    (void)wclang_ffi_lookup; /* Mark as used */
    return 0;
}

/**
 * Shutdown FFI subsystem.
 */
static void runtime_shutdown_ffi(void) {
    /* FFI cleanup is handled by individual unregister calls */
}

/**
 * Initialize SIMD detection.
 */
static void runtime_init_simd(void) {
    wclang_simd_detect(&g_runtime.simd_caps);
}

/* =============================================================================
 * Public API Implementation
 * ============================================================================= */

/**
 * Initialize the WClang runtime system.
 */
WCLANG_API int wclang_runtime_init(const void *config) {
    (void)config;

    /* Check if already initialized */
    int expected = 0;
    if (!atomic_compare_exchange_strong_explicit(&g_runtime.initialized,
                                                  &expected, 1,
                                                  memory_order_acquire,
                                                  memory_order_relaxed)) {
        return 0; /* Already initialized */
    }

    /* Initialize subsystems in order */
    int result;

    /* Initialize signal handlers first (for safety) */
    result = runtime_init_signals();
    if (result != 0) {
        atomic_store_explicit(&g_runtime.initialized, 0, memory_order_release);
        return result;
    }

    /* Initialize GC */
    result = runtime_init_gc();
    if (result != 0) {
        runtime_shutdown_signals();
        atomic_store_explicit(&g_runtime.initialized, 0, memory_order_release);
        return result;
    }

    /* Initialize async runtime */
    result = runtime_init_async();
    if (result != 0) {
        runtime_shutdown_gc();
        runtime_shutdown_signals();
        atomic_store_explicit(&g_runtime.initialized, 0, memory_order_release);
        return result;
    }

    /* Initialize FFI */
    result = runtime_init_ffi();
    if (result != 0) {
        runtime_shutdown_async();
        runtime_shutdown_gc();
        runtime_shutdown_signals();
        atomic_store_explicit(&g_runtime.initialized, 0, memory_order_release);
        return result;
    }

    /* Initialize SIMD detection */
    runtime_init_simd();

    /* Set default panic handler */
    atomic_store_explicit(&g_panic_handler, (void*)default_panic_handler,
                          memory_order_release);

    /* Memory barrier to ensure all initialization is visible */
    wclang_memory_barrier();

    return 0;
}

/**
 * Shutdown the WClang runtime system.
 */
WCLANG_API void wclang_runtime_shutdown(void) {
    /* Check if initialized */
    int expected = 1;
    if (!atomic_compare_exchange_strong_explicit(&g_runtime.initialized,
                                                  &expected, 0,
                                                  memory_order_acq_rel,
                                                  memory_order_acquire)) {
        return; /* Not initialized or already shutting down */
    }

    /* Mark shutdown in progress */
    atomic_store_explicit(&g_runtime.shutting_down, 1, memory_order_release);

    /* Shutdown subsystems in reverse order */
    runtime_shutdown_ffi();
    runtime_shutdown_async();
    runtime_shutdown_gc();
    runtime_shutdown_signals();

    /* Memory barrier */
    wclang_memory_barrier();
}

/**
 * Check if runtime is initialized.
 */
WCLANG_API bool wclang_runtime_initialized(void) {
    return atomic_load_explicit(&g_runtime.initialized, memory_order_acquire) == 1;
}

/**
 * Get runtime version string.
 */
WCLANG_API const char *wclang_runtime_version(void) {
    return WCLANG_VERSION_STRING;
}

/**
 * Get runtime build information.
 */
WCLANG_API const char *wclang_runtime_build_info(void) {
    static char buffer[512];
    const char *platform =
#if defined(WCLANG_PLATFORM_WINDOWS)
        "Windows";
#elif defined(WCLANG_PLATFORM_LINUX)
        "Linux";
#elif defined(WCLANG_PLATFORM_MACOS)
        "macOS";
#else
        "Unknown";
#endif

    const char *arch =
#if defined(WCLANG_ARCH_X86_64)
        "x86_64";
#elif defined(WCLANG_ARCH_X86)
        "x86";
#elif defined(WCLANG_ARCH_ARM64)
        "ARM64";
#elif defined(WCLANG_ARCH_ARM)
        "ARM";
#else
        "Unknown";
#endif

    snprintf(buffer, sizeof(buffer),
             "WClang Runtime v%s (%s, %s)",
             WCLANG_VERSION_STRING, platform, arch);

    return buffer;
}

/**
 * Get current signal context.
 */
WCLANG_API wclang_signal_context_t *wclang_signal_get_context(void) {
    return g_current_signal_ctx;
}

/**
 * Install a custom signal handler.
 */
WCLANG_API int wclang_signal_handler_install(
    wclang_signal_type_t       sig,
    wclang_signal_handler_t    handler,
    wclang_signal_handler_t   *old_handler
) {
    int sig_num;
    switch (sig) {
        case WCLANG_SIGNAL_SEGFAULT:      sig_num = SIGSEGV; break;
        case WCLANG_SIGNAL_STACKOVERFLOW: sig_num = SIGSTKFLT; break;
        case WCLANG_SIGNAL_DIVBYZERO:     sig_num = SIGFPE; break;
        case WCLANG_SIGNAL_ILLEGAL_INST:   sig_num = SIGILL; break;
        case WCLANG_SIGNAL_BUSERROR:      sig_num = SIGBUS; break;
        default: return -1;
    }

    struct sigaction sa;
    memset(&sa, 0, sizeof(sa));
    sa.sa_sigaction = (void(*)(int, siginfo_t*, void*))handler;
    sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigemptyset(&sa.sa_mask);

    struct sigaction old_sa;
    int result = sigaction(sig_num, &sa, &old_sa);
    if (result != 0) {
        return result;
    }

    if (old_handler != NULL) {
        *old_handler = (wclang_signal_handler_t)old_sa.sa_sigaction;
    }

    return 0;
}

/**
 * Reset signal handlers to default.
 */
WCLANG_API void wclang_signal_reset_handlers(void) {
    runtime_shutdown_signals();
    runtime_init_signals();
}

/**
 * Set custom panic handler.
 */
WCLANG_API wclang_panic_handler_t wclang_set_panic_handler(
    wclang_panic_handler_t handler
) {
    wclang_panic_handler_t old =
        atomic_exchange_explicit(&g_panic_handler, (void*)handler,
                                 memory_order_acq_rel);
    return old;
}

/**
 * Get last panic information.
 */
WCLANG_API const wclang_panic_info_t *wclang_get_panic_info(void) {
    return &g_last_panic;
}

/**
 * Check if currently panicking.
 */
WCLANG_API bool wclang_is_panicking(void) {
    return atomic_load_explicit(&g_runtime.shutting_down, memory_order_acquire) == 1;
}

/**
 * Attempt to recover from panic.
 */
WCLANG_API bool wclang_try_recover(void) {
    /* Check if there's a valid panic context */
    return g_panic_jmp_buf != NULL && g_panic_jmp_buf->initialized;
}

/**
 * Abort with formatted message.
 */
WCLANG_API wclang_noreturn_void wclang_abort(
    const char *file,
    int        line,
    const char *fmt,
    ...
) {
    fprintf(stderr, "WClang assertion failure at %s:%d\n", file, line);
    if (fmt != NULL && fmt[0] != '\0') {
        fprintf(stderr, "Message: ");
        va_list args;
        va_start(args, fmt);
        vfprintf(stderr, fmt, args);
        va_end(args);
        fprintf(stderr, "\n");
    }
    fflush(stderr);
    abort();
}

/**
 * Assert with message.
 */
WCLANG_API void wclang_assert(
    bool       cond,
    const char *file,
    int        line,
    const char *fmt,
    ...
) {
    if (wclang_unlikely(!cond)) {
        fprintf(stderr, "Assertion failed at %s:%d\n", file, line);
        if (fmt != NULL && fmt[0] != '\0') {
            fprintf(stderr, "Message: ");
            va_list args;
            va_start(args, fmt);
            vfprintf(stderr, fmt, args);
            va_end(args);
            fprintf(stderr, "\n");
        }
        fflush(stderr);
        abort();
    }
}

/**
 * Memory fence for acquire semantics.
 */
WCLANG_API void wclang_acquire_fence(void) {
#if defined(__GNUC__) || defined(__clang__)
    __atomic_thread_fence(__ATOMIC_ACQUIRE);
#else
    wclang_memory_barrier();
#endif
}

/**
 * Memory fence for release semantics.
 */
WCLANG_API void wclang_release_fence(void) {
#if defined(__GNUC__) || defined(__clang__)
    __atomic_thread_fence(__ATOMIC_RELEASE);
#else
    wclang_memory_barrier();
#endif
}

/**
 * Compiler memory barrier.
 */
WCLANG_API void wclang_compiler_barrier(void) {
#if defined(__GNUC__) || defined(__clang__)
    __asm__ __volatile__("" ::: "memory");
#elif defined(_MSC_VER)
    _ReadWriteBarrier();
#endif
}

/**
 * Get allocation statistics.
 */
WCLANG_API void wclang_get_alloc_stats(uint64_t *allocated, uint64_t *freed, uint64_t *peak) {
    if (allocated) {
        *allocated = g_runtime.heap_allocated;
    }
    if (freed) {
        *freed = g_runtime.heap_freed;
    }
    if (peak) {
        *peak = g_runtime.heap_peak;
    }
}

/* =============================================================================
 * Module Initialization
 * ============================================================================= */

/**
 * Constructor attribute for automatic initialization.
 * This runs before main() on supported platforms.
 */
static void __attribute__((constructor)) runtime_module_init(void) {
    /* Attempt auto-initialization, but don't fail if it doesn't work */
    wclang_runtime_init(NULL);
}

/**
 * Destructor attribute for automatic cleanup.
 * This runs after main() exits on supported platforms.
 */
static void __attribute__((destructor)) runtime_module_fini(void) {
    wclang_runtime_shutdown();
}
