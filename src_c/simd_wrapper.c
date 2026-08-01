/**
 * @file simd_wrapper.c
 * @brief WClang SIMD Intrinsics Wrapper
 *
 * This file provides runtime SIMD detection and optimized implementations
 * for common vector operations using SSE2, AVX, AVX2, and AVX-512.
 *
 * Features:
 * - Runtime CPU feature detection via cpuid/getauxval
 * - Automatic selection of optimal implementation
 * - Fallback scalar implementations when SIMD unavailable
 * - SIMD-accelerated memory operations
 *
 * @author WClang Team
 * @version 1.0.0
 */

#define WCLANG_RUNTIME_IMPLEMENTATION
#include "wclang_runtime.h"

#include <assert.h>
#include <errno.h>
#include <immintrin.h>
#include <string.h>

/* =============================================================================
 * Platform Detection
 * ============================================================================= */

#if defined(__GNUC__) || defined(__clang__)
    #include <cpuid.h>
    #define WCLANG_X86_CPUID 1
#elif defined(_MSC_VER)
    #include <intrin.h>
    #define WCLANG_X86_CPUID 1
#endif

#if defined(__ARM_NEON) || defined(__ARM_NEON__)
    #include <arm_neon.h>
    #define WCLANG_ARM_NEON 1
#endif

/* =============================================================================
 * Constants
 * ============================================================================= */

/** Small matrix threshold for SIMD optimization */
#define SIMD_MATMUL_THRESHOLD  64

/** Copy threshold for SIMD optimization */
#define SIMD_MEMCPY_THRESHOLD  128

/** Number of elements processed per iteration */
#define SIMD_F32_BLOCK_SIZE    8   /** AVX: 8 floats */
#define SIMD_F64_BLOCK_SIZE    4   /** AVX: 4 doubles */
#define SIMD_I32_BLOCK_SIZE    8
#define SIMD_I64_BLOCK_SIZE    4

/** Cache line size for memory operations */
#define CACHE_LINE_SIZE         64

/* =============================================================================
 * Runtime CPU Detection
 * =============================================================================/

/**
 * x86 CPUID function results.
 */
typedef struct {
    uint32_t eax;
    uint32_t ebx;
    uint32_t ecx;
    uint32_t edx;
} cpuid_result_t;

/**
 * Execute CPUID instruction.
 */
static cpuid_result_t x86_cpuid(uint32_t func, uint32_t subfunc) {
    cpuid_result_t result = {0};

#if defined(__GNUC__) || defined(__clang__)
    __cpuid_count(func, subfunc, result.eax, result.ebx, result.ecx, result.edx);
#elif defined(_MSC_VER)
    int info[4];
    __cpuidex(info, func, subfunc);
    result.eax = info[0];
    result.ebx = info[1];
    result.ecx = info[2];
    result.edx = info[3];
#else
    (void)func;
    (void)subfunc;
#endif

    return result;
}

/**
 * Check for x86 extended feature flags.
 */
static bool x86_has_extension(uint32_t ext, uint32_t reg, uint32_t bit) {
    cpuid_result_t cpuid = x86_cpuid(ext, 0);
    uint32_t flags;

    switch (reg) {
        case 0: flags = cpuid.eax; break;
        case 1: flags = cpuid.ebx; break;
        case 2: flags = cpuid.ecx; break;
        case 3: flags = cpuid.edx; break;
        default: return false;
    }

    return (flags & (1u << bit)) != 0;
}

/**
 * Detect ARM64 features via getauxval.
 */
#if defined(WCLANG_ARCH_ARM64)
#include <sys/auxv.h>
#include <sys/prctl.h>

static bool arm64_has_feature(uint64_t feature) {
#ifndef HWCAP_ATOMICS
    #define HWCAP_ATOMICS (1ULL << 8)
#endif
#ifndef HWCAP_ASIMD
    #define HWCAP_ASIMD (1ULL << 1)
#endif
#ifndef HWCAP_ASIMDHP
    #define HWCAP_ASIMDHP (1ULL << 10)
#endif
    unsigned long hwcap = getauxval(AT_HWCAP);
    return (hwcap & feature) != 0;
}
#endif

/* =============================================================================
 * Global SIMD Capabilities
 * =============================================================================/

/** Global SIMD capabilities structure */
static wclang_simd_caps_t g_simd_caps = {
    .max_level   = WCLANG_SIMD_NONE,
    .has_sse     = false,
    .has_sse2    = false,
    .has_sse3    = false,
    .has_ssse3   = false,
    .has_sse4_1  = false,
    .has_sse4_2  = false,
    .has_avx     = false,
    .has_avx2    = false,
    .has_avx512f = false,
    .has_avx512bw = false,
    .has_fma     = false,
    .has_f16c    = false,
    .has_popcnt  = false,
};

/** Static initialization flag */
static atomic_int g_simd_initialized = ATOMIC_VAR_INIT(0);

/** Lock for lazy initialization */
static pthread_mutex_t g_simd_init_mutex = PTHREAD_MUTEX_INITIALIZER;

/* =============================================================================
 * SIMD Detection Implementation
 * =============================================================================/

/**
 * Detect x86 SIMD capabilities.
 */
static void simd_detect_x86(void) {
#if defined(WCLANG_ARCH_X86_64) || defined(WCLANG_ARCH_X86)
    /* Get vendor string */
    cpuid_result_t vendor = x86_cpuid(0, 0);
    (void)vendor;

    /* Get feature flags in EBX/ECX/EDX */
    cpuid_result_t features = x86_cpuid(1, 0);

    /* EDX features */
    g_simd_caps.has_sse  = (features.edx & (1u << 25)) != 0;
    g_simd_caps.has_sse2 = (features.edx & (1u << 26)) != 0;

    /* ECX features */
    g_simd_caps.has_sse3   = (features.ecx & (1u << 0))  != 0;
    g_simd_caps.has_ssse3  = (features.ecx & (1u << 9))  != 0;
    g_simd_caps.has_sse4_1 = (features.ecx & (1u << 19)) != 0;
    g_simd_caps.has_sse4_2 = (features.ecx & (1u << 20)) != 0;
    g_simd_caps.has_popcnt = (features.ecx & (1u << 23)) != 0;
    g_simd_caps.has_fma    = (features.ecx & (1u << 12)) != 0;
    g_simd_caps.has_f16c   = (features.ecx & (1u << 29)) != 0;
    g_simd_caps.has_avx    = (features.ecx & (1u << 28)) != 0;

    /* Extended features (EAX=7, ECX=0) */
    if (g_simd_caps.has_avx) {
        cpuid_result_t ext_features = x86_cpuid(7, 0);
        g_simd_caps.has_avx2    = (ext_features.ebx & (1u << 5))  != 0;
        g_simd_caps.has_avx512f  = (ext_features.ebx & (1u << 16)) != 0;
        g_simd_caps.has_avx512bw = (ext_features.ebx & (1u << 30)) != 0;
    }

    /* Determine max level */
    if (g_simd_caps.has_avx512f) {
        g_simd_caps.max_level = WCLANG_SIMD_AVX512F;
    } else if (g_simd_caps.has_avx2) {
        g_simd_caps.max_level = WCLANG_SIMD_AVX2;
    } else if (g_simd_caps.has_avx) {
        g_simd_caps.max_level = WCLANG_SIMD_AVX;
    } else if (g_simd_caps.has_sse4_2) {
        g_simd_caps.max_level = WCLANG_SIMD_SSE4_2;
    } else if (g_simd_caps.has_sse4_1) {
        g_simd_caps.max_level = WCLANG_SIMD_SSE4_1;
    } else if (g_simd_caps.has_ssse3) {
        g_simd_caps.max_level = WCLANG_SIMD_SSSE3;
    } else if (g_simd_caps.has_sse3) {
        g_simd_caps.max_level = WCLANG_SIMD_SSE3;
    } else if (g_simd_caps.has_sse2) {
        g_simd_caps.max_level = WCLANG_SIMD_SSE2;
    } else if (g_simd_caps.has_sse) {
        g_simd_caps.max_level = WCLANG_SIMD_SSE;
    } else {
        g_simd_caps.max_level = WCLANG_SIMD_NONE;
    }
#else
    g_simd_caps.max_level = WCLANG_SIMD_NONE;
#endif
}

/**
 * Detect ARM NEON capabilities.
 */
static void simd_detect_arm(void) {
#if defined(WCLANG_ARCH_ARM64)
    bool has_neon = arm64_has_feature(HWCAP_ASIMD);
    bool has_neonhp = arm64_has_feature(HWCAP_ASIMDHP);

    if (has_neon) {
        g_simd_caps.has_sse = true; /* NEON is ARM's equivalent */
        g_simd_caps.max_level = has_neonhp ? WCLANG_SIMD_SSE4_1 : WCLANG_SIMD_SSE;
    }
#elif defined(WCLANG_ARCH_ARM) && defined(WCLANG_ARM_NEON)
    g_simd_caps.has_sse = true;
    g_simd_caps.max_level = WCLANG_SIMD_SSE;
#endif
}

/* =============================================================================
 * Scalar Fallback Implementations
 * =============================================================================/

/**
 * Scalar float addition.
 */
static void simd_f32_add_scalar(float *restrict dest,
                                const float *restrict src1,
                                const float *restrict src2,
                                size_t count) {
    for (size_t i = 0; i < count; i++) {
        dest[i] = src1[i] + src2[i];
    }
}

/**
 * Scalar float multiplication.
 */
static void simd_f32_mul_scalar(float *restrict dest,
                                const float *restrict src1,
                                const float *restrict src2,
                                size_t count) {
    for (size_t i = 0; i < count; i++) {
        dest[i] = src1[i] * src2[i];
    }
}

/**
 * Scalar double addition.
 */
static void simd_f64_add_scalar(double *restrict dest,
                                const double *restrict src1,
                                const double *restrict src2,
                                size_t count) {
    for (size_t i = 0; i < count; i++) {
        dest[i] = src1[i] + src2[i];
    }
}

/**
 * Scalar double multiplication.
 */
static void simd_f64_mul_scalar(double *restrict dest,
                                const double *restrict src1,
                                const double *restrict src2,
                                size_t count) {
    for (size_t i = 0; i < count; i++) {
        dest[i] = src1[i] * src2[i];
    }
}

/**
 * Scalar memory copy.
 */
static void simd_memcpy_scalar(void *restrict dest,
                               const void *restrict src,
                               size_t n) {
    const char *s = (const char*)src;
    char *d = (char*)dest;
    for (size_t i = 0; i < n; i++) {
        d[i] = s[i];
    }
}

/**
 * Scalar memory set.
 */
static void simd_memset_scalar(void *dest, int c, size_t n) {
    unsigned char *d = (unsigned char*)dest;
    unsigned char value = (unsigned char)c;
    for (size_t i = 0; i < n; i++) {
        d[i] = value;
    }
}

/* =============================================================================
 * SSE2 Implementations
 * =============================================================================/

#if defined(__SSE2__) || (defined(_M_X64) && _MSC_VER)

/**
 * SSE2 float addition.
 */
static void simd_f32_add_sse2(float *restrict dest,
                              const float *restrict src1,
                              const float *restrict src2,
                              size_t count) {
    size_t i = 0;

    /* Process 4 elements at a time */
    for (; i + 3 < count; i += 4) {
        __m128 a = _mm_loadu_ps(src1 + i);
        __m128 b = _mm_loadu_ps(src2 + i);
        __m128 result = _mm_add_ps(a, b);
        _mm_storeu_ps(dest + i, result);
    }

    /* Handle remaining elements */
    for (; i < count; i++) {
        dest[i] = src1[i] + src2[i];
    }
}

/**
 * SSE2 float multiplication.
 */
static void simd_f32_mul_sse2(float *restrict dest,
                              const float *restrict src1,
                              const float *restrict src2,
                              size_t count) {
    size_t i = 0;

    for (; i + 3 < count; i += 4) {
        __m128 a = _mm_loadu_ps(src1 + i);
        __m128 b = _mm_loadu_ps(src2 + i);
        __m128 result = _mm_mul_ps(a, b);
        _mm_storeu_ps(dest + i, result);
    }

    for (; i < count; i++) {
        dest[i] = src1[i] * src2[i];
    }
}

/**
 * SSE2 double addition.
 */
static void simd_f64_add_sse2(double *restrict dest,
                              const double *restrict src1,
                              const double *restrict src2,
                              size_t count) {
    size_t i = 0;

    for (; i + 1 < count; i += 2) {
        __m128d a = _mm_loadu_pd(src1 + i);
        __m128d b = _mm_loadu_pd(src2 + i);
        __m128d result = _mm_add_pd(a, b);
        _mm_storeu_pd(dest + i, result);
    }

    for (; i < count; i++) {
        dest[i] = src1[i] + src2[i];
    }
}

/**
 * SSE2 double multiplication.
 */
static void simd_f64_mul_sse2(double *restrict dest,
                              const double *restrict src1,
                              const double *restrict src2,
                              size_t count) {
    size_t i = 0;

    for (; i + 1 < count; i += 2) {
        __m128d a = _mm_loadu_pd(src1 + i);
        __m128d b = _mm_loadu_pd(src2 + i);
        __m128d result = _mm_mul_pd(a, b);
        _mm_storeu_pd(dest + i, result);
    }

    for (; i < count; i++) {
        dest[i] = src1[i] * src2[i];
    }
}

/**
 * SSE2 memory copy (unaligned).
 */
static void simd_memcpy_sse2(void *restrict dest,
                             const void *restrict src,
                             size_t n) {
    char *d = (char*)dest;
    const char *s = (const char*)src;
    size_t i = 0;

    /* Align destination to 16 bytes */
    size_t align = (16 - ((uintptr_t)d & 15)) & 15;
    if (align > n) align = n;

    for (i = 0; i < align; i++) {
        d[i] = s[i];
    }

    /* Process 16 bytes at a time */
    for (; i + 15 < n; i += 16) {
        __m128i block1 = _mm_loadu_si128((__m128i*)(s + i));
        __m128i block2 = _mm_loadu_si128((__m128i*)(s + i + 16));
        _mm_storeu_si128((__m128i*)(d + i), block1);
        _mm_storeu_si128((__m128i*)(d + i + 16), block2);
    }

    /* Handle remaining bytes */
    for (; i < n; i++) {
        d[i] = s[i];
    }
}

/**
 * SSE2 memory set.
 */
static void simd_memset_sse2(void *dest, int c, size_t n) {
    unsigned char *d = (unsigned char*)dest;
    unsigned char value = (unsigned char)c;
    size_t i = 0;

    /* Align to 16 bytes */
    size_t align = (16 - ((uintptr_t)d & 15)) & 15;
    if (align > n) align = n;

    for (i = 0; i < align; i++) {
        d[i] = value;
    }

    /* Process 16 bytes at a time */
    __m128i val16 = _mm_set1_epi8((char)value);
    for (; i + 15 < n; i += 16) {
        _mm_storeu_si128((__m128i*)(d + i), val16);
    }

    /* Handle remaining bytes */
    for (; i < n; i++) {
        d[i] = value;
    }
}

#endif /* __SSE2__ */

/* =============================================================================
 * AVX Implementations
 * =============================================================================/

#if defined(__AVX__)

/**
 * AVX float addition (256-bit, 8 floats).
 */
static void simd_f32_add_avx(float *restrict dest,
                             const float *restrict src1,
                             const float *restrict src2,
                             size_t count) {
    size_t i = 0;

    for (; i + 7 < count; i += 8) {
        __m256 a = _mm256_loadu_ps(src1 + i);
        __m256 b = _mm256_loadu_ps(src2 + i);
        __m256 result = _mm256_add_ps(a, b);
        _mm256_storeu_ps(dest + i, result);
    }

    /* Handle remaining 4 elements with SSE */
    for (; i + 3 < count; i += 4) {
        __m128 a = _mm_loadu_ps(src1 + i);
        __m128 b = _mm_loadu_ps(src2 + i);
        __m128 result = _mm_add_ps(a, b);
        _mm_storeu_ps(dest + i, result);
    }

    for (; i < count; i++) {
        dest[i] = src1[i] + src2[i];
    }
}

/**
 * AVX float multiplication (256-bit, 8 floats).
 */
static void simd_f32_mul_avx(float *restrict dest,
                             const float *restrict src1,
                             const float *restrict src2,
                             size_t count) {
    size_t i = 0;

    for (; i + 7 < count; i += 8) {
        __m256 a = _mm256_loadu_ps(src1 + i);
        __m256 b = _mm256_loadu_ps(src2 + i);
        __m256 result = _mm256_mul_ps(a, b);
        _mm256_storeu_ps(dest + i, result);
    }

    for (; i + 3 < count; i += 4) {
        __m128 a = _mm_loadu_ps(src1 + i);
        __m128 b = _mm_loadu_ps(src2 + i);
        __m128 result = _mm_mul_ps(a, b);
        _mm_storeu_ps(dest + i, result);
    }

    for (; i < count; i++) {
        dest[i] = src1[i] * src2[i];
    }
}

/**
 * AVX double addition (256-bit, 4 doubles).
 */
static void simd_f64_add_avx(double *restrict dest,
                             const double *restrict src1,
                             const double *restrict src2,
                             size_t count) {
    size_t i = 0;

    for (; i + 3 < count; i += 4) {
        __m256d a = _mm256_loadu_pd(src1 + i);
        __m256d b = _mm256_loadu_pd(src2 + i);
        __m256d result = _mm256_add_pd(a, b);
        _mm256_storeu_pd(dest + i, result);
    }

    for (; i + 1 < count; i += 2) {
        __m128d a = _mm_loadu_pd(src1 + i);
        __m128d b = _mm_loadu_pd(src2 + i);
        __m128d result = _mm_add_pd(a, b);
        _mm_storeu_pd(dest + i, result);
    }

    for (; i < count; i++) {
        dest[i] = src1[i] + src2[i];
    }
}

/**
 * AVX double multiplication (256-bit, 4 doubles).
 */
static void simd_f64_mul_avx(double *restrict dest,
                             const double *restrict src1,
                             const double *restrict src2,
                             size_t count) {
    size_t i = 0;

    for (; i + 3 < count; i += 4) {
        __m256d a = _mm256_loadu_pd(src1 + i);
        __m256d b = _mm256_loadu_pd(src2 + i);
        __m256d result = _mm256_mul_pd(a, b);
        _mm256_storeu_pd(dest + i, result);
    }

    for (; i + 1 < count; i += 2) {
        __m128d a = _mm_loadu_pd(src1 + i);
        __m128d b = _mm_loadu_pd(src2 + i);
        __m128d result = _mm_mul_pd(a, b);
        _mm_storeu_pd(dest + i, result);
    }

    for (; i < count; i++) {
        dest[i] = src1[i] * src2[i];
    }
}

/**
 * AVX memory copy (256-bit).
 */
static void simd_memcpy_avx(void *restrict dest,
                            const void *restrict src,
                            size_t n) {
    char *d = (char*)dest;
    const char *s = (const char*)src;
    size_t i = 0;

    /* Align destination to 32 bytes */
    size_t align = (32 - ((uintptr_t)d & 31)) & 31;
    if (align > n) align = n;

    for (i = 0; i < align; i++) {
        d[i] = s[i];
    }

    /* Process 32 bytes at a time */
    for (; i + 31 < n; i += 32) {
        __m256i block1 = _mm256_loadu_si256((__m256i*)(s + i));
        __m256i block2 = _mm256_loadu_si256((__m256i*)(s + i + 32));
        _mm256_storeu_si256((__m256i*)(d + i), block1);
        _mm256_storeu_si256((__m256i*)(d + i + 32), block2);
    }

    /* Handle remaining 16 bytes */
    for (; i + 15 < n; i += 16) {
        __m128i block = _mm_loadu_si128((__m128i*)(s + i));
        _mm_storeu_si128((__m128i*)(d + i), block);
    }

    /* Handle remaining bytes */
    for (; i < n; i++) {
        d[i] = s[i];
    }
}

/**
 * AVX memory set.
 */
static void simd_memset_avx(void *dest, int c, size_t n) {
    unsigned char *d = (unsigned char*)dest;
    unsigned char value = (unsigned char)c;
    size_t i = 0;

    /* Align to 32 bytes */
    size_t align = (32 - ((uintptr_t)d & 31)) & 31;
    if (align > n) align = n;

    for (i = 0; i < align; i++) {
        d[i] = value;
    }

    /* Process 32 bytes at a time */
    __m256i val32 = _mm256_set1_epi8((char)value);
    for (; i + 31 < n; i += 32) {
        _mm256_storeu_si256((__m256i*)(d + i), val32);
    }

    /* Handle remaining 16 bytes */
    if (i + 15 < n) {
        __m128i val16 = _mm_set1_epi8((char)value);
        _mm_storeu_si128((__m128i*)(d + i), val16);
        i += 16;
    }

    /* Handle remaining bytes */
    for (; i < n; i++) {
        d[i] = value;
    }
}

#endif /* __AVX__ */

/* =============================================================================
 * FMA (Fused Multiply-Add) Implementations
 * =============================================================================/

#if defined(__FMA__)

/**
 * AVX FMA float multiply-add (dest = dest + src1 * src2).
 */
static void simd_f32_fma_avx(float *restrict dest,
                             const float *restrict src1,
                             const float *restrict src2,
                             size_t count) {
    size_t i = 0;

    for (; i + 7 < count; i += 8) {
        __m256 a = _mm256_loadu_ps(src1 + i);
        __m256 b = _mm256_loadu_ps(src2 + i);
        __m256 d = _mm256_loadu_ps(dest + i);
        __m256 result = _mm256_fmadd_ps(a, b, d);
        _mm256_storeu_ps(dest + i, result);
    }

    for (; i + 3 < count; i += 4) {
        __m128 a = _mm_loadu_ps(src1 + i);
        __m128 b = _mm_loadu_ps(src2 + i);
        __m128 d = _mm_loadu_ps(dest + i);
        __m128 result = _mm_fmadd_ps(a, b, d);
        _mm_storeu_ps(dest + i, result);
    }

    for (; i < count; i++) {
        dest[i] = dest[i] + src1[i] * src2[i];
    }
}

/**
 * AVX FMA double multiply-add.
 */
static void simd_f64_fma_avx(double *restrict dest,
                             const double *restrict src1,
                             const double *restrict src2,
                             size_t count) {
    size_t i = 0;

    for (; i + 3 < count; i += 4) {
        __m256d a = _mm256_loadu_pd(src1 + i);
        __m256d b = _mm256_loadu_pd(src2 + i);
        __m256d d = _mm256_loadu_pd(dest + i);
        __m256d result = _mm256_fmadd_pd(a, b, d);
        _mm256_storeu_pd(dest + i, result);
    }

    for (; i + 1 < count; i += 2) {
        __m128d a = _mm_loadu_pd(src1 + i);
        __m128d b = _mm_loadu_pd(src2 + i);
        __m128d d = _mm_loadu_pd(dest + i);
        __m128d result = _mm_fmadd_pd(a, b, d);
        _mm_storeu_pd(dest + i, result);
    }

    for (; i < count; i++) {
        dest[i] = dest[i] + src1[i] * src2[i];
    }
}

#else /* Scalar fallback for FMA */

/**
 * Scalar FMA fallback.
 */
static void simd_f32_fma_scalar(float *restrict dest,
                                const float *restrict src1,
                                const float *restrict src2,
                                size_t count) {
    for (size_t i = 0; i < count; i++) {
        dest[i] = dest[i] + src1[i] * src2[i];
    }
}

static void simd_f64_fma_scalar(double *restrict dest,
                                const double *restrict src1,
                                const double *restrict src2,
                                size_t count) {
    for (size_t i = 0; i < count; i++) {
        dest[i] = dest[i] + src1[i] * src2[i];
    }
}

#endif /* __FMA__ */

/* =============================================================================
 * AVX2 Implementations
 * =============================================================================/

#if defined(__AVX2__)

/**
 * AVX2 matrix multiply for float (small matrices).
 */
static void simd_matmul_f32_avx2(float *restrict dest,
                                  const float *restrict lhs,
                                  const float *restrict rhs,
                                  size_t m, size_t n, size_t k) {
    /* Simple implementation - for large matrices use optimized BLAS */
    if (m * n > SIMD_MATMUL_THRESHOLD) {
        /* For larger matrices, fall back to cache-friendly implementation */
        for (size_t i = 0; i < m; i++) {
            for (size_t j = 0; j < n; j++) {
                float sum = 0.0f;
                size_t jj = 0;

                /* Process 8 elements at a time */
                for (; jj + 7 < k; jj += 8) {
                    __m256 lhs_vec = _mm256_loadu_ps(lhs + i * k + jj);
                    __m256 rhs_vec = _mm256_loadu_ps(rhs + jj * n + j);
                    __m256 mul = _mm256_mul_ps(lhs_vec, rhs_vec);
                    sum += _mm256_cvtss_f32(_mm256_hadd_ps(mul, mul)) +
                           _mm256_cvtss_f32(_mm256_hadd_ps(_mm256_setzero_ps(), mul));
                }

                /* Handle remaining */
                for (; jj < k; jj++) {
                    sum += lhs[i * k + jj] * rhs[jj * n + j];
                }

                dest[i * n + j] = sum;
            }
        }
    } else {
        /* Small matrices - use simple loops */
        for (size_t i = 0; i < m; i++) {
            for (size_t j = 0; j < n; j++) {
                float sum = 0.0f;
                for (size_t jj = 0; jj < k; jj++) {
                    sum += lhs[i * k + jj] * rhs[jj * n + j];
                }
                dest[i * n + j] = sum;
            }
        }
    }
}

/**
 * AVX2 matrix multiply for double.
 */
static void simd_matmul_f64_avx2(double *restrict dest,
                                  const double *restrict lhs,
                                  const double *restrict rhs,
                                  size_t m, size_t n, size_t k) {
    if (m * n > SIMD_MATMUL_THRESHOLD) {
        for (size_t i = 0; i < m; i++) {
            for (size_t j = 0; j < n; j++) {
                double sum = 0.0;
                size_t jj = 0;

                for (; jj + 3 < k; jj += 4) {
                    __m256d lhs_vec = _mm256_loadu_pd(lhs + i * k + jj);
                    __m256d rhs_vec = _mm256_loadu_pd(rhs + jj * n + j);
                    __m256d mul = _mm256_mul_pd(lhs_vec, rhs_vec);
                    sum += _mm256_cvtsd_f64(_mm256_hadd_pd(mul, mul));
                }

                for (; jj < k; jj++) {
                    sum += lhs[i * k + jj] * rhs[jj * n + j];
                }

                dest[i * n + j] = sum;
            }
        }
    } else {
        for (size_t i = 0; i < m; i++) {
            for (size_t j = 0; j < n; j++) {
                double sum = 0.0;
                for (size_t jj = 0; jj < k; jj++) {
                    sum += lhs[i * k + jj] * rhs[jj * n + j];
                }
                dest[i * n + j] = sum;
            }
        }
    }
}

#else /* Scalar fallback for matmul */

static void simd_matmul_f32_scalar(float *restrict dest,
                                   const float *restrict lhs,
                                   const float *restrict rhs,
                                   size_t m, size_t n, size_t k) {
    for (size_t i = 0; i < m; i++) {
        for (size_t j = 0; j < n; j++) {
            float sum = 0.0f;
            for (size_t jj = 0; jj < k; jj++) {
                sum += lhs[i * k + jj] * rhs[jj * n + j];
            }
            dest[i * n + j] = sum;
        }
    }
}

static void simd_matmul_f64_scalar(double *restrict dest,
                                   const double *restrict lhs,
                                   const double *restrict rhs,
                                   size_t m, size_t n, size_t k) {
    for (size_t i = 0; i < m; i++) {
        for (size_t j = 0; j < n; j++) {
            double sum = 0.0;
            for (size_t jj = 0; jj < k; jj++) {
                sum += lhs[i * k + jj] * rhs[jj * n + j];
            }
            dest[i * n + j] = sum;
        }
    }
}

#endif /* __AVX2__ */

/* =============================================================================
 * AVX-512 Implementations
 * =============================================================================/

#if defined(__AVX512F__)

/**
 * AVX-512 float horizontal sum.
 */
static float simd_f32_hsum_avx512(const float *arr, size_t count) {
    __m512 sum_vec = _mm512_setzero_ps();
    size_t i = 0;

    for (; i + 15 < count; i += 16) {
        __m512 v = _mm512_loadu_ps(arr + i);
        sum_vec = _mm512_add_ps(sum_vec, v);
    }

    float sum = _mm512_reduce_add_ps(sum_vec);

    for (; i < count; i++) {
        sum += arr[i];
    }

    return sum;
}

/**
 * AVX-512 double horizontal sum.
 */
static double simd_f64_hsum_avx512(const double *arr, size_t count) {
    __m512d sum_vec = _mm512_setzero_pd();
    size_t i = 0;

    for (; i + 7 < count; i += 8) {
        __m512d v = _mm512_loadu_pd(arr + i);
        sum_vec = _mm512_add_pd(sum_vec, v);
    }

    double sum = _mm512_reduce_add_pd(sum_vec);

    for (; i < count; i++) {
        sum += arr[i];
    }

    return sum;
}

#endif /* __AVX512F__ */

/* =============================================================================
 * Public API Implementation
 * =============================================================================/

/**
 * Detect SIMD capabilities at runtime.
 */
WCLANG_API void wclang_simd_detect(wclang_simd_caps_t *caps) {
    if (caps == NULL) {
        return;
    }

    /* Check if already initialized */
    if (atomic_load_explicit(&g_simd_initialized, memory_order_acquire)) {
        memcpy(caps, &g_simd_caps, sizeof(wclang_simd_caps_t));
        return;
    }

    pthread_mutex_lock(&g_simd_init_mutex);

    /* Double-check after acquiring lock */
    if (!atomic_load_explicit(&g_simd_initialized, memory_order_acquire)) {
        /* Initialize */
        memset(&g_simd_caps, 0, sizeof(wclang_simd_caps_t));

#if defined(WCLANG_ARCH_X86_64) || defined(WCLANG_ARCH_X86)
        simd_detect_x86();
#elif defined(WCLANG_ARCH_ARM64) || defined(WCLANG_ARCH_ARM)
        simd_detect_arm();
#else
        g_simd_caps.max_level = WCLANG_SIMD_NONE;
#endif

        atomic_store_explicit(&g_simd_initialized, 1, memory_order_release);
    }

    pthread_mutex_unlock(&g_simd_init_mutex);

    memcpy(caps, &g_simd_caps, sizeof(wclang_simd_caps_t));
}

/**
 * Get current SIMD level.
 */
WCLANG_API wclang_simd_level_t wclang_simd_get_level(void) {
    /* Ensure initialization */
    if (!atomic_load_explicit(&g_simd_initialized, memory_order_acquire)) {
        wclang_simd_caps_t caps;
        wclang_simd_detect(&caps);
    }
    return g_simd_caps.max_level;
}

/**
 * Check if SIMD is available.
 */
WCLANG_API bool wclang_simd_available(void) {
    if (!atomic_load_explicit(&g_simd_initialized, memory_order_acquire)) {
        wclang_simd_caps_t caps;
        wclang_simd_detect(&caps);
    }
    return g_simd_caps.max_level != WCLANG_SIMD_NONE;
}

/**
 * Float array addition.
 */
WCLANG_API void wclang_simd_f32_add(float *restrict dest,
                                    const float *restrict src1,
                                    const float *restrict src2,
                                    size_t count) {
    if (count == 0 || dest == NULL || src1 == NULL || src2 == NULL) {
        return;
    }

#if defined(__AVX__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX) {
        simd_f32_add_avx(dest, src1, src2, count);
        return;
    }
#endif

#if defined(__SSE2__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_SSE2) {
        simd_f32_add_sse2(dest, src1, src2, count);
        return;
    }
#endif

    simd_f32_add_scalar(dest, src1, src2, count);
}

/**
 * Float array multiplication.
 */
WCLANG_API void wclang_simd_f32_mul(float *restrict dest,
                                    const float *restrict src1,
                                    const float *restrict src2,
                                    size_t count) {
    if (count == 0 || dest == NULL || src1 == NULL || src2 == NULL) {
        return;
    }

#if defined(__AVX__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX) {
        simd_f32_mul_avx(dest, src1, src2, count);
        return;
    }
#endif

#if defined(__SSE2__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_SSE2) {
        simd_f32_mul_sse2(dest, src1, src2, count);
        return;
    }
#endif

    simd_f32_mul_scalar(dest, src1, src2, count);
}

/**
 * Float FMA (fused multiply-add).
 */
WCLANG_API void wclang_simd_f32_fma(float *restrict dest,
                                     const float *restrict src1,
                                     const float *restrict src2,
                                     size_t count) {
    if (count == 0 || dest == NULL || src1 == NULL || src2 == NULL) {
        return;
    }

#if defined(__AVX__) && defined(__FMA__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX && g_simd_caps.has_fma) {
        simd_f32_fma_avx(dest, src1, src2, count);
        return;
    }
#endif

#if defined(__FMA__)
    if (g_simd_caps.has_fma) {
        /* Use scalar FMA */
        simd_f32_fma_scalar(dest, src1, src2, count);
        return;
    }
#endif

    /* Fallback: multiply-add without FMA */
    simd_f32_mul_scalar(dest, src1, src2, count);
    /* This isn't FMA but provides the same result - actually we need dest = dest + src1 * src2 */
    for (size_t i = 0; i < count; i++) {
        dest[i] = dest[i] + src1[i] * src2[i];
    }
}

/**
 * Double array addition.
 */
WCLANG_API void wclang_simd_f64_add(double *restrict dest,
                                    const double *restrict src1,
                                    const double *restrict src2,
                                    size_t count) {
    if (count == 0 || dest == NULL || src1 == NULL || src2 == NULL) {
        return;
    }

#if defined(__AVX__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX) {
        simd_f64_add_avx(dest, src1, src2, count);
        return;
    }
#endif

#if defined(__SSE2__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_SSE2) {
        simd_f64_add_sse2(dest, src1, src2, count);
        return;
    }
#endif

    simd_f64_add_scalar(dest, src1, src2, count);
}

/**
 * Double array multiplication.
 */
WCLANG_API void wclang_simd_f64_mul(double *restrict dest,
                                    const double *restrict src1,
                                    const double *restrict src2,
                                    size_t count) {
    if (count == 0 || dest == NULL || src1 == NULL || src2 == NULL) {
        return;
    }

#if defined(__AVX__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX) {
        simd_f64_mul_avx(dest, src1, src2, count);
        return;
    }
#endif

#if defined(__SSE2__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_SSE2) {
        simd_f64_mul_sse2(dest, src1, src2, count);
        return;
    }
#endif

    simd_f64_mul_scalar(dest, src1, src2, count);
}

/**
 * Double FMA.
 */
WCLANG_API void wclang_simd_f64_fma(double *restrict dest,
                                     const double *restrict src1,
                                     const double *restrict src2,
                                     size_t count) {
    if (count == 0 || dest == NULL || src1 == NULL || src2 == NULL) {
        return;
    }

#if defined(__AVX__) && defined(__FMA__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX && g_simd_caps.has_fma) {
        simd_f64_fma_avx(dest, src1, src2, count);
        return;
    }
#endif

    for (size_t i = 0; i < count; i++) {
        dest[i] = dest[i] + src1[i] * src2[i];
    }
}

/**
 * Matrix multiplication for floats.
 */
WCLANG_API void wclang_simd_matmul_f32(float *restrict dest,
                                        const float *restrict lhs,
                                        const float *restrict rhs,
                                        size_t m, size_t n, size_t k) {
    if (dest == NULL || lhs == NULL || rhs == NULL) {
        return;
    }

    if (m == 0 || n == 0 || k == 0) {
        return;
    }

#if defined(__AVX2__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX2) {
        simd_matmul_f32_avx2(dest, lhs, rhs, m, n, k);
        return;
    }
#endif

    simd_matmul_f32_scalar(dest, lhs, rhs, m, n, k);
}

/**
 * Matrix multiplication for doubles.
 */
WCLANG_API void wclang_simd_matmul_f64(double *restrict dest,
                                        const double *restrict lhs,
                                        const double *restrict rhs,
                                        size_t m, size_t n, size_t k) {
    if (dest == NULL || lhs == NULL || rhs == NULL) {
        return;
    }

    if (m == 0 || n == 0 || k == 0) {
        return;
    }

#if defined(__AVX2__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX2) {
        simd_matmul_f64_avx2(dest, lhs, rhs, m, n, k);
        return;
    }
#endif

    simd_matmul_f64_scalar(dest, lhs, rhs, m, n, k);
}

/**
 * Memory copy.
 */
WCLANG_API void wclang_simd_memcpy(void *restrict dest,
                                   const void *restrict src,
                                   size_t n) {
    if (n == 0 || dest == NULL || src == NULL) {
        return;
    }

    /* Handle overlapping regions */
    if (dest > src && dest < (const char*)src + n) {
        /* Overlapping - copy backwards */
        const char *s = (const char*)src + n - 1;
        char *d = (char*)dest + n - 1;
        for (size_t i = 0; i < n; i++) {
            d[-i] = s[-i];
        }
        return;
    }

#if defined(__AVX__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX && n >= SIMD_MEMCPY_THRESHOLD) {
        simd_memcpy_avx(dest, src, n);
        return;
    }
#endif

#if defined(__SSE2__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_SSE2 && n >= SIMD_MEMCPY_THRESHOLD) {
        simd_memcpy_sse2(dest, src, n);
        return;
    }
#endif

    /* Use standard library memcpy for larger transfers */
    if (n >= SIMD_MEMCPY_THRESHOLD) {
        memcpy(dest, src, n);
        return;
    }

    simd_memcpy_scalar(dest, src, n);
}

/**
 * Memory set.
 */
WCLANG_API void wclang_simd_memset(void *dest, int c, size_t n) {
    if (n == 0 || dest == NULL) {
        return;
    }

#if defined(__AVX__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX) {
        simd_memset_avx(dest, c, n);
        return;
    }
#endif

#if defined(__SSE2__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_SSE2) {
        simd_memset_sse2(dest, c, n);
        return;
    }
#endif

    /* Use standard library memset for larger operations */
    if (n >= SIMD_MEMCPY_THRESHOLD) {
        memset(dest, c, n);
        return;
    }

    simd_memset_scalar(dest, c, n);
}

/**
 * Horizontal sum of float array.
 */
WCLANG_API float wclang_simd_f32_hsum(const float *arr, size_t count) {
    if (count == 0 || arr == NULL) {
        return 0.0f;
    }

#if defined(__AVX512F__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX512F) {
        return simd_f32_hsum_avx512(arr, count);
    }
#endif

    float sum = 0.0f;
    for (size_t i = 0; i < count; i++) {
        sum += arr[i];
    }
    return sum;
}

/**
 * Horizontal sum of double array.
 */
WCLANG_API double wclang_simd_f64_hsum(const double *arr, size_t count) {
    if (count == 0 || arr == NULL) {
        return 0.0;
    }

#if defined(__AVX512F__)
    if (g_simd_caps.max_level >= WCLANG_SIMD_AVX512F) {
        return simd_f64_hsum_avx512(arr, count);
    }
#endif

    double sum = 0.0;
    for (size_t i = 0; i < count; i++) {
        sum += arr[i];
    }
    return sum;
}
