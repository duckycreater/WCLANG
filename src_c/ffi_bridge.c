/**
 * @file ffi_bridge.c
 * @brief WClang FFI Bridge Implementation
 *
 * This file implements the Foreign Function Interface (FFI) bridge,
 * providing function registration, lookup, type marshaling, and
 * calling convention adapters for calling native code from WClang.
 *
 * @author WClang Team
 * @version 1.0.0
 */

#define WCLANG_RUNTIME_IMPLEMENTATION
#include "wclang_runtime.h"

#include <assert.h>
#include <ctype.h>
#include <errno.h>
#include <setjmp.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Platform-specific includes */
#if defined(WCLANG_PLATFORM_WINDOWS)
    #include <windows.h>
    #define NOMINMAX
#elif defined(WCLANG_PLATFORM_LINUX)
    #include <unistd.h>
    #include <pthread.h>
    #include <dlfcn.h>
#elif defined(WCLANG_PLATFORM_MACOS)
    #include <unistd.h>
    #include <pthread.h>
    #include <dlfcn.h>
#endif

/* =============================================================================
 * Constants and Limits
 * ============================================================================= */

/** Maximum number of registered FFI functions */
#define FFI_MAX_FUNCTIONS       65536

/** Initial FFI table capacity */
#define FFI_TABLE_INITIAL_CAP   256

/** Maximum argument count for FFI calls */
#define FFI_MAX_ARGS            32

/** Default closure pool size */
#define FFI_CLOSURE_POOL_SIZE   64

/** String buffer size for error messages */
#define FFI_ERROR_BUFFER_SIZE   512

/* =============================================================================
 * FFI Function Table
 * ============================================================================= */

/**
 * FFI function table entry.
 */
typedef struct ffi_table_entry {
    wclang_ffi_handle_t      handle;            /** Unique handle */
    char                    *name;              /** Function name */
    void                    *func_ptr;          /** Function pointer */
    wclang_ffi_signature_t   *signature;         /** Function signature */
    wclang_ffi_cconv_t       cconv;             /** Calling convention */
    atomic_int               refcount;           /** Reference count */
    void                    *user_data;         /** User context data */
    void                    (*dtor)(void*);     /** User data destructor */
    struct ffi_table_entry   *next;             /** Next entry in hash chain */
    bool                     in_use;            /** Entry in use */
} ffi_table_entry_t;

/**
 * FFI closure structure.
 */
struct wclang_ffi_closure {
    void                    (*code)(void*, void*, void*); /** Trampoline code */
    void                    *context;           /** User context */
    wclang_ffi_signature_t *signature;         /** Closure signature */
    void                    *trampoline;        /** Executable trampoline */
    size_t                  trampoline_size;   /** Trampoline code size */
    atomic_int               refcount;          /** Reference count */
    void                    *next_free;        /** Next free closure in pool */
};

/**
 * FFI function table.
 */
typedef struct {
    ffi_table_entry_t      **buckets;           /** Hash table buckets */
    size_t                   num_buckets;       /** Number of buckets */
    size_t                   num_entries;       /** Current entries */
    size_t                   capacity;          /** Maximum entries */
    wclang_ffi_handle_t      next_handle;       /** Next available handle */
    pthread_mutex_t          mutex;              /** Table mutex */
    void                    *closure_pool;      /** Closure memory pool */
    size_t                   closure_pool_size; /** Closure pool size */
    void                    *closure_free_list; /** Free closures */
    ffi_table_entry_t       *entries;           /** Flat entry array */
    size_t                   entry_capacity;    /** Entry array capacity */
    char                    *string_table;      /** Name string storage */
    size_t                   string_capacity;   /** String table capacity */
    size_t                   string_used;       /** Strings used */
    jmp_buf                  panic_jmp;         /** Panic recovery buffer */
    volatile bool            in_panic;          /** Currently recovering */
} ffi_table_t;

/* =============================================================================
 * Global FFI Table
 * ============================================================================= */

static ffi_table_t *g_ffi_table = NULL;
static wclang_jmp_buf_t g_ffi_recovery_buf;

/* =============================================================================
 * Hash Function
 * ============================================================================= */

/**
 * Hash function for string keys (djb2).
 */
static size_t ffi_hash(const char *str) {
    size_t hash = 5381;
    int c;
    while ((c = *str++) != '\0') {
        hash = ((hash << 5) + hash) + c; /* hash * 33 + c */
    }
    return hash;
}

/* =============================================================================
 * FFI Table Management
 * =============================================================================/

/**
 * Initialize the FFI function table.
 */
static int ffi_table_init(size_t capacity) {
    ffi_table_t *table = calloc(1, sizeof(ffi_table_t));
    if (table == NULL) {
        return -ENOMEM;
    }

    /* Initialize mutex */
    if (pthread_mutex_init(&table->mutex, NULL) != 0) {
        free(table);
        return -ENOMEM;
    }

    /* Calculate bucket count (power of 2) */
    size_t num_buckets = 1;
    while (num_buckets < capacity / 2) {
        num_buckets <<= 1;
    }
    if (num_buckets < 16) {
        num_buckets = 16;
    }

    table->buckets = calloc(num_buckets, sizeof(ffi_table_entry_t*));
    if (table->buckets == NULL) {
        pthread_mutex_destroy(&table->mutex);
        free(table);
        return -ENOMEM;
    }
    table->num_buckets = num_buckets;

    /* Allocate entry array */
    table->entry_capacity = capacity;
    table->entries = calloc(capacity, sizeof(ffi_table_entry_t));
    if (table->entries == NULL) {
        free(table->buckets);
        pthread_mutex_destroy(&table->mutex);
        free(table);
        return -ENOMEM;
    }

    /* Allocate string table */
    table->string_capacity = capacity * 64; /* Average 64 chars per name */
    table->string_table = malloc(table->string_capacity);
    if (table->string_table == NULL) {
        free(table->entries);
        free(table->buckets);
        pthread_mutex_destroy(&table->mutex);
        free(table);
        return -ENOMEM;
    }

    table->num_entries = 0;
    table->capacity = capacity;
    table->next_handle = 1;
    table->in_panic = false;

    /* Link all entries into free list */
    for (size_t i = 0; i < capacity - 1; i++) {
        table->entries[i].next = &table->entries[i + 1];
    }
    table->entries[capacity - 1].next = NULL;

    g_ffi_table = table;
    return 0;
}

/**
 * Shutdown the FFI table.
 */
static void ffi_table_shutdown(void) {
    if (g_ffi_table == NULL) {
        return;
    }

    ffi_table_t *table = g_ffi_table;

    /* Destroy all entries */
    for (size_t i = 0; i < table->num_buckets; i++) {
        ffi_table_entry_t *entry = table->buckets[i];
        while (entry != NULL) {
            ffi_table_entry_t *next = entry->next;

            /* Call destructor if present */
            if (entry->dtor != NULL && entry->user_data != NULL) {
                entry->dtor(entry->user_data);
            }

            /* Free name (from string table - no-op since we don't copy) */
            free(entry->name);

            entry = next;
        }
    }

    /* Free closure pool */
    if (table->closure_pool != NULL) {
        free(table->closure_pool);
    }

    /* Free hash table */
    free(table->buckets);
    free(table->entries);
    free(table->string_table);

    pthread_mutex_destroy(&table->mutex);

    free(table);
    g_ffi_table = NULL;
}

/**
 * Allocate a new FFI entry.
 */
static ffi_table_entry_t *ffi_alloc_entry(void) {
    if (g_ffi_table == NULL) {
        return NULL;
    }

    ffi_table_t *table = g_ffi_table;

    if (table->entries == NULL) {
        return NULL;
    }

    /* Find first free entry */
    ffi_table_entry_t *entry = table->entries;
    while (entry != NULL && entry->in_use) {
        entry = entry->next;
    }

    if (entry == NULL) {
        return NULL; /* No free entries */
    }

    entry->in_use = true;
    atomic_init(&entry->refcount, 1);

    return entry;
}

/**
 * Free an FFI entry.
 */
static void ffi_free_entry(ffi_table_entry_t *entry) {
    if (entry == NULL) {
        return;
    }

    /* Call destructor if present */
    if (entry->dtor != NULL && entry->user_data != NULL) {
        entry->dtor(entry->user_data);
        entry->user_data = NULL;
    }

    /* Free signature if allocated */
    if (entry->signature != NULL) {
        free(entry->signature);
        entry->signature = NULL;
    }

    entry->in_use = false;
}

/* =============================================================================
 * Type Marshaling
 * =============================================================================/

/**
 * Get size of an FFI type.
 */
static size_t ffi_type_size(wclang_ffi_type_t type) {
    switch (type) {
        case WCLANG_FFI_TYPE_VOID:     return 0;
        case WCLANG_FFI_TYPE_SINT8:    return 1;
        case WCLANG_FFI_TYPE_UINT8:    return 1;
        case WCLANG_FFI_TYPE_SINT16:   return 2;
        case WCLANG_FFI_TYPE_UINT16:   return 2;
        case WCLANG_FFI_TYPE_SINT32:   return 4;
        case WCLANG_FFI_TYPE_UINT32:   return 4;
        case WCLANG_FFI_TYPE_SINT64:   return 8;
        case WCLANG_FFI_TYPE_UINT64:   return 8;
        case WCLANG_FFI_TYPE_FLOAT32:  return 4;
        case WCLANG_FFI_TYPE_FLOAT64:  return 8;
        case WCLANG_FFI_TYPE_POINTER:  return sizeof(void*);
        case WCLANG_FFI_TYPE_BOOL:     return sizeof(bool);
        case WCLANG_FFI_TYPE_STRING:   return sizeof(char*);
        case WCLANG_FFI_TYPE_ENUM:      return 4;
        default:                        return sizeof(void*);
    }
}

/**
 * Marshal C value to FFI value.
 */
static int marshal_c_to_ffi(wclang_ffi_type_t type, const void *cval,
                           wclang_ffi_value_t *result) {
    if (result == NULL) {
        return -1;
    }

    result->type = type;

    switch (type) {
        case WCLANG_FFI_TYPE_SINT8:
            result->value.s8 = *(const int8_t*)cval;
            break;
        case WCLANG_FFI_TYPE_UINT8:
            result->value.u8 = *(const uint8_t*)cval;
            break;
        case WCLANG_FFI_TYPE_SINT16:
            result->value.s16 = *(const int16_t*)cval;
            break;
        case WCLANG_FFI_TYPE_UINT16:
            result->value.u16 = *(const uint16_t*)cval;
            break;
        case WCLANG_FFI_TYPE_SINT32:
            result->value.s32 = *(const int32_t*)cval;
            break;
        case WCLANG_FFI_TYPE_UINT32:
            result->value.u32 = *(const uint32_t*)cval;
            break;
        case WCLANG_FFI_TYPE_SINT64:
            result->value.s64 = *(const int64_t*)cval;
            break;
        case WCLANG_FFI_TYPE_UINT64:
            result->value.u64 = *(const uint64_t*)cval;
            break;
        case WCLANG_FFI_TYPE_FLOAT32:
            result->value.f32 = *(const float*)cval;
            break;
        case WCLANG_FFI_TYPE_FLOAT64:
            result->value.f64 = *(const double*)cval;
            break;
        case WCLANG_FFI_TYPE_POINTER:
        case WCLANG_FFI_TYPE_STRING:
            result->value.ptr = *(void*const*)cval;
            break;
        case WCLANG_FFI_TYPE_BOOL:
            result->value.boolean = *(const bool*)cval;
            break;
        case WCLANG_FFI_TYPE_ARRAY:
            result->value.array.data = ((void**)cval)[0];
            result->value.array.len = ((size_t*)cval)[1];
            break;
        default:
            result->value.ptr = *(void*const*)cval;
            break;
    }

    return 0;
}

/**
 * Marshal FFI value to C value.
 */
static int marshal_ffi_to_c(wclang_ffi_type_t type, const wclang_ffi_value_t *fval,
                           void *cval) {
    if (fval == NULL || cval == NULL) {
        return -1;
    }

    switch (type) {
        case WCLANG_FFI_TYPE_SINT8:
            *(int8_t*)cval = fval->value.s8;
            break;
        case WCLANG_FFI_TYPE_UINT8:
            *(uint8_t*)cval = fval->value.u8;
            break;
        case WCLANG_FFI_TYPE_SINT16:
            *(int16_t*)cval = fval->value.s16;
            break;
        case WCLANG_FFI_TYPE_UINT16:
            *(uint16_t*)cval = fval->value.u16;
            break;
        case WCLANG_FFI_TYPE_SINT32:
            *(int32_t*)cval = fval->value.s32;
            break;
        case WCLANG_FFI_TYPE_UINT32:
            *(uint32_t*)cval = fval->value.u32;
            break;
        case WCLANG_FFI_TYPE_SINT64:
            *(int64_t*)cval = fval->value.s64;
            break;
        case WCLANG_FFI_TYPE_UINT64:
            *(uint64_t*)cval = fval->value.u64;
            break;
        case WCLANG_FFI_TYPE_FLOAT32:
            *(float*)cval = fval->value.f32;
            break;
        case WCLANG_FFI_TYPE_FLOAT64:
            *(double*)cval = fval->value.f64;
            break;
        case WCLANG_FFI_TYPE_POINTER:
        case WCLANG_FFI_TYPE_STRING:
            *(void**)cval = fval->value.ptr;
            break;
        case WCLANG_FFI_TYPE_BOOL:
            *(bool*)cval = fval->value.boolean;
            break;
        default:
            *(void**)cval = fval->value.ptr;
            break;
    }

    return 0;
}

/* =============================================================================
 * Calling Convention Adapters
 * =============================================================================/

/**
 * Call a function with cdecl calling convention (standard C).
 */
static int ffi_call_cdecl(void *func, wclang_ffi_signature_t *sig,
                         const wclang_ffi_value_t *args, int nargs,
                         wclang_ffi_value_t *result) {
    if (nargs > FFI_MAX_ARGS) {
        return -EINVAL;
    }

    /* Align arguments and setup stack */
    void *arg_values[FFI_MAX_ARGS];
    for (int i = 0; i < nargs; i++) {
        arg_values[i] = (void*)&args[i].value;
    }

    /* Variable to hold result */
    long long result_store = 0;
    double result_double = 0.0;
    void *result_ptr = NULL;

    /* Call based on return type */
    switch (sig->ret_type) {
        case WCLANG_FFI_TYPE_VOID:
            switch (nargs) {
                case 0:  ((void (*)(void))func)(); break;
                case 1:  ((void (*)(void*))func)(arg_values[0]); break;
                case 2:  ((void (*)(void*,void*))func)(arg_values[0], arg_values[1]); break;
                case 3:  ((void (*)(void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2]); break;
                case 4:  ((void (*)(void*,void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2], arg_values[3]); break;
                default:
                    wclang_panic(WCLANG_PANIC_FFI_ERROR, __FILE__, __LINE__,
                                 __func__, "Too many arguments for cdecl");
            }
            break;

        case WCLANG_FFI_TYPE_SINT64:
            switch (nargs) {
                case 0:  result_store = ((int64_t (*)(void))func)(); break;
                case 1:  result_store = ((int64_t (*)(void*))func)(arg_values[0]); break;
                case 2:  result_store = ((int64_t (*)(void*,void*))func)(arg_values[0], arg_values[1]); break;
                case 3:  result_store = ((int64_t (*)(void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2]); break;
                case 4:  result_store = ((int64_t (*)(void*,void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2], arg_values[3]); break;
                default:
                    wclang_panic(WCLANG_PANIC_FFI_ERROR, __FILE__, __LINE__,
                                 __func__, "Too many arguments for cdecl");
            }
            if (result) {
                result->value.s64 = result_store;
            }
            break;

        case WCLANG_FFI_TYPE_UINT64:
            switch (nargs) {
                case 0:  result_store = ((uint64_t (*)(void))func)(); break;
                case 1:  result_store = ((uint64_t (*)(void*))func)(arg_values[0]); break;
                case 2:  result_store = ((uint64_t (*)(void*,void*))func)(arg_values[0], arg_values[1]); break;
                case 3:  result_store = ((uint64_t (*)(void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2]); break;
                case 4:  result_store = ((uint64_t (*)(void*,void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2], arg_values[3]); break;
                default:
                    wclang_panic(WCLANG_PANIC_FFI_ERROR, __FILE__, __LINE__,
                                 __func__, "Too many arguments for cdecl");
            }
            if (result) {
                result->value.u64 = (uint64_t)result_store;
            }
            break;

        case WCLANG_FFI_TYPE_FLOAT64:
            switch (nargs) {
                case 0:  result_double = ((double (*)(void))func)(); break;
                case 1:  result_double = ((double (*)(void*))func)(arg_values[0]); break;
                case 2:  result_double = ((double (*)(void*,void*))func)(arg_values[0], arg_values[1]); break;
                case 3:  result_double = ((double (*)(void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2]); break;
                case 4:  result_double = ((double (*)(void*,void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2], arg_values[3]); break;
                default:
                    wclang_panic(WCLANG_PANIC_FFI_ERROR, __FILE__, __LINE__,
                                 __func__, "Too many arguments for cdecl");
            }
            if (result) {
                result->value.f64 = result_double;
            }
            break;

        case WCLANG_FFI_TYPE_FLOAT32:
            switch (nargs) {
                case 0:  result_store = ((float (*)(void))func)(); break;
                case 1:  result_store = ((float (*)(void*))func)(arg_values[0]); break;
                case 2:  result_store = ((float (*)(void*,void*))func)(arg_values[0], arg_values[1]); break;
                case 3:  result_store = ((float (*)(void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2]); break;
                case 4:  result_store = ((float (*)(void*,void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2], arg_values[3]); break;
                default:
                    wclang_panic(WCLANG_PANIC_FFI_ERROR, __FILE__, __LINE__,
                                 __func__, "Too many arguments for cdecl");
            }
            if (result) {
                result->value.f32 = (float)result_store;
            }
            break;

        case WCLANG_FFI_TYPE_POINTER:
        case WCLANG_FFI_TYPE_STRING:
            switch (nargs) {
                case 0:  result_ptr = ((void* (*)(void))func)(); break;
                case 1:  result_ptr = ((void* (*)(void*))func)(arg_values[0]); break;
                case 2:  result_ptr = ((void* (*)(void*,void*))func)(arg_values[0], arg_values[1]); break;
                case 3:  result_ptr = ((void* (*)(void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2]); break;
                case 4:  result_ptr = ((void* (*)(void*,void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2], arg_values[3]); break;
                default:
                    wclang_panic(WCLANG_PANIC_FFI_ERROR, __FILE__, __LINE__,
                                 __func__, "Too many arguments for cdecl");
            }
            if (result) {
                result->value.ptr = result_ptr;
            }
            break;

        default:
            /* Treat as pointer-sized integer */
            switch (nargs) {
                case 0:  result_store = ((intptr_t (*)(void))func)(); break;
                case 1:  result_store = ((intptr_t (*)(void*))func)(arg_values[0]); break;
                case 2:  result_store = ((intptr_t (*)(void*,void*))func)(arg_values[0], arg_values[1]); break;
                case 3:  result_store = ((intptr_t (*)(void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2]); break;
                case 4:  result_store = ((intptr_t (*)(void*,void*,void*,void*))func)(arg_values[0], arg_values[1], arg_values[2], arg_values[3]); break;
                default:
                    wclang_panic(WCLANG_PANIC_FFI_ERROR, __FILE__, __LINE__,
                                 __func__, "Too many arguments for cdecl");
            }
            if (result) {
                result->value.u64 = (uint64_t)result_store;
            }
            break;
    }

    return 0;
}

/* =============================================================================
 * Dynamic Library Loading
 * =============================================================================/

/**
 * Dynamic library handle type.
 */
typedef struct {
#if defined(WCLANG_PLATFORM_WINDOWS)
    HMODULE handle;
#else
    void *handle;
#endif
    char *path;
} dynamic_lib_t;

/**
 * Open a dynamic library.
 */
static dynamic_lib_t *dlopen_safe(const char *path) {
    dynamic_lib_t *lib = malloc(sizeof(dynamic_lib_t));
    if (lib == NULL) {
        return NULL;
    }

    lib->path = path ? strdup(path) : NULL;

#if defined(WCLANG_PLATFORM_WINDOWS)
    lib->handle = LoadLibraryA(path);
    if (lib->handle == NULL) {
        free(lib->path);
        free(lib);
        return NULL;
    }
#else
    int flags = RTLD_NOW | RTLD_LOCAL;
    lib->handle = dlopen(path, flags);
    if (lib->handle == NULL) {
        free(lib->path);
        free(lib);
        return NULL;
    }
#endif

    return lib;
}

/**
 * Get symbol from dynamic library.
 */
static void *dlsym_safe(dynamic_lib_t *lib, const char *name) {
    if (lib == NULL || name == NULL) {
        return NULL;
    }

#if defined(WCLANG_PLATFORM_WINDOWS)
    return (void*)GetProcAddress(lib->handle, name);
#else
    return dlsym(lib->handle, name);
#endif
}

/**
 * Close a dynamic library.
 */
static void dlclose_safe(dynamic_lib_t *lib) {
    if (lib == NULL) {
        return;
    }

#if defined(WCLANG_PLATFORM_WINDOWS)
    if (lib->handle != NULL) {
        FreeLibrary(lib->handle);
    }
#else
    if (lib->handle != NULL) {
        dlclose(lib->handle);
    }
#endif

    free(lib->path);
    free(lib);
}

/* =============================================================================
 * Closure Support
 * =============================================================================/

/**
 * Create a closure trampoline.
 * This is a simplified version - full implementation would use
 * libffi or platform-specific trampoline generation.
 */
static void *create_trampoline(void (*code)(void*, void*, void*),
                               void *context) {
    (void)code;
    (void)context;
    /* In a full implementation, this would generate executable code */
    /* For now, return NULL to indicate unsupported */
    return NULL;
}

/* =============================================================================
 * Public API Implementation
 * =============================================================================/

/**
 * Register a function for FFI calling.
 */
WCLANG_API wclang_ffi_handle_t wclang_ffi_register(
    const char            *name,
    void                  *func,
    wclang_ffi_signature_t *signature,
    wclang_ffi_cconv_t    cconv,
    void                  *user_data,
    void                  (*dtor)(void*)
) {
    if (name == NULL || func == NULL || signature == NULL) {
        return WCLANG_FFI_INVALID_HANDLE;
    }

    if (g_ffi_table == NULL) {
        int result = ffi_table_init(FFI_TABLE_INITIAL_CAP);
        if (result != 0) {
            return WCLANG_FFI_INVALID_HANDLE;
        }
    }

    ffi_table_t *table = g_ffi_table;

    pthread_mutex_lock(&table->mutex);

    /* Check for existing entry with same name */
    size_t hash = ffi_hash(name);
    size_t bucket = hash & (table->num_buckets - 1);

    for (ffi_table_entry_t *entry = table->buckets[bucket];
         entry != NULL;
         entry = entry->next) {
        if (entry->in_use && strcmp(entry->name, name) == 0) {
            /* Update existing entry */
            entry->func_ptr = func;
            entry->cconv = cconv;
            if (entry->dtor != NULL && entry->user_data != NULL) {
                entry->dtor(entry->user_data);
            }
            entry->user_data = user_data;
            entry->dtor = dtor;

            pthread_mutex_unlock(&table->mutex);
            return entry->handle;
        }
    }

    /* Allocate new entry */
    ffi_table_entry_t *entry = ffi_alloc_entry();
    if (entry == NULL) {
        pthread_mutex_unlock(&table->mutex);
        return WCLANG_FFI_INVALID_HANDLE;
    }

    /* Copy name */
    size_t name_len = strlen(name) + 1;
    if (table->string_used + name_len > table->string_capacity) {
        ffi_free_entry(entry);
        pthread_mutex_unlock(&table->mutex);
        return WCLANG_FFI_INVALID_HANDLE;
    }

    char *name_copy = &table->string_table[table->string_used];
    memcpy(name_copy, name, name_len);
    table->string_used += name_len;

    /* Allocate signature copy */
    size_t sig_size = sizeof(wclang_ffi_signature_t) +
                      signature->nargs * sizeof(wclang_ffi_type_t);
    wclang_ffi_signature_t *sig_copy = malloc(sig_size);
    if (sig_copy == NULL) {
        ffi_free_entry(entry);
        pthread_mutex_unlock(&table->mutex);
        return WCLANG_FFI_INVALID_HANDLE;
    }
    memcpy(sig_copy, signature, sig_size);

    /* Fill entry */
    entry->handle = table->next_handle++;
    entry->name = name_copy;
    entry->func_ptr = func;
    entry->signature = sig_copy;
    entry->cconv = cconv;
    entry->user_data = user_data;
    entry->dtor = dtor;

    /* Add to hash chain */
    entry->next = table->buckets[bucket];
    table->buckets[bucket] = entry;
    table->num_entries++;

    pthread_mutex_unlock(&table->mutex);

    return entry->handle;
}

/**
 * Unregister a function.
 */
WCLANG_API int wclang_ffi_unregister(wclang_ffi_handle_t handle) {
    if (handle == WCLANG_FFI_INVALID_HANDLE || g_ffi_table == NULL) {
        return -1;
    }

    ffi_table_t *table = g_ffi_table;
    pthread_mutex_lock(&table->mutex);

    /* Search for entry */
    for (size_t i = 0; i < table->num_buckets; i++) {
        ffi_table_entry_t *entry = table->buckets[i];
        ffi_table_entry_t *prev = NULL;

        while (entry != NULL) {
            if (entry->in_use && entry->handle == handle) {
                /* Remove from chain */
                if (prev != NULL) {
                    prev->next = entry->next;
                } else {
                    table->buckets[i] = entry->next;
                }

                ffi_free_entry(entry);
                table->num_entries--;

                pthread_mutex_unlock(&table->mutex);
                return 0;
            }
            prev = entry;
            entry = entry->next;
        }
    }

    pthread_mutex_unlock(&table->mutex);
    return -1;
}

/**
 * Look up a function by name.
 */
WCLANG_API wclang_ffi_handle_t wclang_ffi_lookup(const char *name) {
    if (name == NULL || g_ffi_table == NULL) {
        return WCLANG_FFI_INVALID_HANDLE;
    }

    ffi_table_t *table = g_ffi_table;
    pthread_mutex_lock(&table->mutex);

    size_t hash = ffi_hash(name);
    size_t bucket = hash & (table->num_buckets - 1);

    for (ffi_table_entry_t *entry = table->buckets[bucket];
         entry != NULL;
         entry = entry->next) {
        if (entry->in_use && strcmp(entry->name, name) == 0) {
            wclang_ffi_handle_t handle = entry->handle;
            atomic_fetch_add_explicit(&entry->refcount, 1, memory_order_relaxed);
            pthread_mutex_unlock(&table->mutex);
            return handle;
        }
    }

    pthread_mutex_unlock(&table->mutex);
    return WCLANG_FFI_INVALID_HANDLE;
}

/**
 * Get entry by handle.
 */
static ffi_table_entry_t *ffi_get_entry(wclang_ffi_handle_t handle) {
    if (handle == WCLANG_FFI_INVALID_HANDLE || g_ffi_table == NULL) {
        return NULL;
    }

    ffi_table_t *table = g_ffi_table;
    pthread_mutex_lock(&table->mutex);

    for (size_t i = 0; i < table->num_buckets; i++) {
        for (ffi_table_entry_t *entry = table->buckets[i];
             entry != NULL;
             entry = entry->next) {
            if (entry->in_use && entry->handle == handle) {
                pthread_mutex_unlock(&table->mutex);
                return entry;
            }
        }
    }

    pthread_mutex_unlock(&table->mutex);
    return NULL;
}

/**
 * Call a registered FFI function.
 */
WCLANG_API int wclang_ffi_call(
    wclang_ffi_handle_t  handle,
    const wclang_ffi_value_t *args,
    int                  nargs,
    wclang_ffi_value_t  *result
) {
    ffi_table_entry_t *entry = ffi_get_entry(handle);
    if (entry == NULL) {
        return -1;
    }

    /* Verify argument count */
    if (entry->signature->nargs != nargs) {
        return -EINVAL;
    }

    /* Set up panic recovery */
    if (setjmp(g_ffi_recovery_buf.registers) != 0) {
        /* Panic recovery - function threw an error */
        return -ECANCELED;
    }

    /* Call the function */
    int ret = ffi_call_cdecl(entry->func_ptr, entry->signature,
                            args, nargs, result);

    /* Release reference */
    atomic_fetch_sub_explicit(&entry->refcount, 1, memory_order_release);

    return ret;
}

/**
 * Call a raw function pointer.
 */
WCLANG_API int wclang_ffi_call_raw(
    void                 *func,
    wclang_ffi_signature_t *sig,
    wclang_ffi_cconv_t   cconv,
    const wclang_ffi_value_t *args,
    int                  nargs,
    wclang_ffi_value_t  *result
) {
    (void)cconv; /* Currently only support cdecl */

    if (func == NULL || sig == NULL) {
        return -1;
    }

    if (sig->nargs != nargs) {
        return -EINVAL;
    }

    return ffi_call_cdecl(func, sig, args, nargs, result);
}

/**
 * Create an FFI closure.
 */
WCLANG_API wclang_ffi_closure_t *wclang_ffi_closure_create(
    void                  (*code)(void*, void*, void*),
    void                  *context,
    wclang_ffi_signature_t *sig
) {
    if (code == NULL || sig == NULL) {
        return NULL;
    }

    wclang_ffi_closure_t *closure = calloc(1, sizeof(wclang_ffi_closure_t));
    if (closure == NULL) {
        return NULL;
    }

    closure->code = code;
    closure->context = context;
    closure->signature = sig;
    atomic_init(&closure->refcount, 1);

    /* Create trampoline code */
    closure->trampoline = create_trampoline(code, context);
    if (closure->trampoline == NULL) {
        free(closure);
        return NULL;
    }

    return closure;
}

/**
 * Free an FFI closure.
 */
WCLANG_API void wclang_ffi_closure_free(wclang_ffi_closure_t *closure) {
    if (closure == NULL) {
        return;
    }

    int refs = atomic_fetch_sub_explicit(&closure->refcount, 1,
                                         memory_order_release);
    if (refs > 1) {
        return;
    }

    if (closure->trampoline != NULL) {
        free(closure->trampoline);
    }

    free(closure);
}

/**
 * Marshal C value to FFI value.
 */
WCLANG_API int wclang_ffi_marshal_in(
    wclang_ffi_type_t    type,
    const void           *cval,
    wclang_ffi_value_t   *result
) {
    return marshal_c_to_ffi(type, cval, result);
}

/**
 * Marshal FFI value to C value.
 */
WCLANG_API int wclang_ffi_marshal_out(
    wclang_ffi_type_t           type,
    const wclang_ffi_value_t   *fval,
    void                       *cval
) {
    return marshal_ffi_to_c(type, fval, cval);
}

/* =============================================================================
 * Module Initialization Hooks
 * =============================================================================/

/**
 * Initialize FFI subsystem (called from runtime_entry.c).
 */
int wclang_ffi_init_module(void) {
    return ffi_table_init(FFI_TABLE_INITIAL_CAP);
}

/**
 * Shutdown FFI subsystem (called from runtime_entry.c).
 */
void wclang_ffi_shutdown_module(void) {
    ffi_table_shutdown();
}
