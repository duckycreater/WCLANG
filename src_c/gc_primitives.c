/**
 * @file gc_primitives.c
 * @brief WClang Garbage Collection Primitives
 *
 * This file implements a generational garbage collector with:
 * - Nursery (young generation) with bump pointer allocation
 * - Survivor space for objects that survive minor GC
 * - Old generation with free list allocation
 * - Card-marking write barrier for inter-generational pointers
 * - Thread-safe allocation with atomic operations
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
    #define NOMINMAX
#elif defined(WCLANG_PLATFORM_LINUX)
    #include <unistd.h>
    #include <sys/mmap.h>
    #include <pthread.h>
#elif defined(WCLANG_PLATFORM_MACOS)
    #include <unistd.h>
    #include <sys/mman.h>
    #include <pthread.h>
#endif

/* =============================================================================
 * Constants and Configuration
 * ============================================================================= */

/** Default nursery size: 1MB */
#define DEFAULT_NURSERY_SIZE      (1UL << 20)

/** Default survivor space size: 256KB */
#define DEFAULT_SURVIVOR_SIZE     (256UL << 10)

/** Default old generation size: 16MB */
#define DEFAULT_OLD_GEN_SIZE      (16UL << 20)

/** Minimum allocation size */
#define MIN_ALLOC_SIZE            16

/** Alignment for allocations */
#define ALLOC_ALIGNMENT           8

/** Card table entry size (for write barrier) */
#define CARD_SIZE                 128

/** Number of cards in card table */
#define NUM_CARDS                 (DEFAULT_OLD_GEN_SIZE / CARD_SIZE)

/** Object header size */
#define OBJECT_HEADER_SIZE        sizeof(wclang_object_header_t)

/** Maximum object age before tenuring */
#define MAX_OBJECT_AGE            4

/** GC trigger threshold */
#define GC_TRIGGER_THRESHOLD      0.7

/** Memory page size */
#ifdef PAGE_SIZE
    #define GC_PAGE_SIZE PAGE_SIZE
#else
    #define GC_PAGE_SIZE          4096
#endif

/* =============================================================================
 * Heap Region Structure
 * ============================================================================= */

/**
 * Memory region in the heap.
 */
typedef struct heap_region {
    void               *start;         /** Region start address */
    void               *end;           /** Region end address */
    size_t              size;          /** Region size */
    struct heap_region *next;          /** Next region in list */
    atomic_int          refcount;      /** Reference count */
    bool                is_executable; /** Contains code */
    bool                is_mmap;       /** mmap'd memory */
} heap_region_t;

/**
 * Bump pointer state for nursery allocation.
 */
typedef struct {
    void               *start;         /** Allocation start */
    void               *end;           /** Allocation end (limit) */
    atomic_uintptr_t    bump;          /** Current bump pointer */
    size_t              size;          /** Total size */
} bump_pointer_t;

/**
 * Free list entry for old generation.
 */
typedef struct free_block {
    size_t              size;          /** Size including header */
    struct free_block  *next;          /** Next free block */
    struct free_block  *prev;          /** Previous free block */
} free_block_t;

/**
 * Heap structure containing all GC spaces.
 */
struct wclang_gc_state {
    /* Nursery (Eden space) */
    bump_pointer_t      nursery;

    /* Survivor spaces */
    bump_pointer_t      survivor_spaces[2];
    int                 current_survivor;

    /* Old generation */
    void               *old_gen_start;
    void               *old_gen_end;
    size_t              old_gen_size;
    free_block_t       *old_gen_free_list;
    size_t              old_gen_allocated;
    atomic_size_t       old_gen_used;

    /* Card table for write barrier */
    unsigned char      *card_table;
    size_t              num_cards;

    /* Heap regions */
    heap_region_t       *regions;
    size_t              num_regions;
    size_t              total_heap_size;

    /* GC state */
    atomic_uint         gc_running;           /** GC is in progress */
    atomic_uint         gc_enabled;           /** GC enabled */
    atomic_uint         minor_gc_count;       /** Minor GC count */
    atomic_uint         major_gc_count;       /** Major GC count */
    atomic_uint         total_collections;
    uint64_t            total_bytes_allocated;
    uint64_t            total_bytes_freed;
    uint64_t            gc_pause_ns;
    uint64_t            last_gc_pause_ns;

    /* Roots */
    void               **roots;
    size_t              num_roots;
    size_t              roots_capacity;
    atomic_size_t       roots_lock;

    /* Threads */
    pthread_mutex_t      gc_mutex;
    pthread_t            gc_thread;
    atomic_uint          gc_thread_active;
};

/* =============================================================================
 * Global GC State
 * ============================================================================= */

static wclang_gc_state_t *g_gc_state = NULL;
static wclang_gc_config_t g_gc_config = WCLANG_GC_CONFIG_DEFAULT;

/* =============================================================================
 * Memory Mapping Utilities
 * ============================================================================= */

/**
 * Allocate memory using mmap (POSIX) or VirtualAlloc (Windows).
 */
static void *gc_alloc_mmap(size_t size) {
    void *ptr;

#if defined(WCLANG_PLATFORM_WINDOWS)
    ptr = VirtualAlloc(NULL, size, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if (ptr == NULL) {
        return NULL;
    }
#else
    ptr = mmap(NULL, size,
               PROT_READ | PROT_WRITE,
               MAP_PRIVATE | MAP_ANONYMOUS,
               -1, 0);
    if (ptr == MAP_FAILED) {
        return NULL;
    }

    /* Advise kernel about usage pattern */
    madvise(ptr, size, MADV_DONTFORK);
#endif

    return ptr;
}

/**
 * Free memory allocated with mmap.
 */
static int gc_free_mmap(void *ptr, size_t size) {
#if defined(WCLANG_PLATFORM_WINDOWS)
    return VirtualFree(ptr, 0, MEM_RELEASE) ? 0 : -1;
#else
    return munmap(ptr, size);
#endif
}

/**
 * Allocate executable memory.
 */
static void *gc_alloc_executable(size_t size) {
    void *ptr;

#if defined(WCLANG_PLATFORM_WINDOWS)
    ptr = VirtualAlloc(NULL, size, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    if (ptr == NULL) {
        return NULL;
    }
#else
    ptr = mmap(NULL, size,
               PROT_READ | PROT_WRITE | PROT_EXEC,
               MAP_PRIVATE | MAP_ANONYMOUS,
               -1, 0);
    if (ptr == MAP_FAILED) {
        return NULL;
    }
    madvise(ptr, size, MADV_DONTFORK);
#endif

    return ptr;
}

/**
 * Allocate a heap region.
 */
static heap_region_t *gc_alloc_region(size_t size, bool executable) {
    heap_region_t *region = malloc(sizeof(heap_region_t));
    if (region == NULL) {
        return NULL;
    }

    if (executable) {
        region->start = gc_alloc_executable(size);
    } else {
        region->start = gc_alloc_mmap(size);
    }

    if (region->start == NULL) {
        free(region);
        return NULL;
    }

    region->end = (char*)region->start + size;
    region->size = size;
    region->next = NULL;
    region->refcount = ATOMIC_VAR_INIT(1);
    region->is_executable = executable;
    region->is_mmap = true;

    return region;
}

/* =============================================================================
 * Bump Pointer Allocator
 * ============================================================================= */

/**
 * Initialize a bump pointer allocator.
 */
static int bump_pointer_init(bump_pointer_t *bp, void *start, size_t size) {
    bp->start = start;
    bp->end = (char*)start + size;
    atomic_init(&bp->bump, (uintptr_t)start);
    bp->size = size;
    return 0;
}

/**
 * Allocate from bump pointer space.
 * Returns NULL if out of space.
 */
static void *bump_pointer_alloc(bump_pointer_t *bp, size_t size) {
    /* Align size */
    size = (size + ALLOC_ALIGNMENT - 1) & ~(ALLOC_ALIGNMENT - 1);

    uintptr_t old_bump = atomic_load_explicit(&bp->bump, memory_order_relaxed);
    uintptr_t new_bump;

    do {
        uintptr_t desired = old_bump + size;
        if (desired > (uintptr_t)bp->end) {
            return NULL; /* Out of space */
        }
        new_bump = desired;
    } while (!atomic_compare_exchange_weak_explicit(
        &bp->bump, &old_bump, new_bump,
        memory_order_acq_rel,
        memory_order_relaxed));

    return (void*)old_bump;
}

/**
 * Reset bump pointer to start.
 */
static void bump_pointer_reset(bump_pointer_t *bp) {
    atomic_store_explicit(&bp->bump, (uintptr_t)bp->start, memory_order_relaxed);
}

/**
 * Get current usage of bump pointer space.
 */
static size_t bump_pointer_used(bump_pointer_t *bp) {
    uintptr_t bump = atomic_load_explicit(&bp->bump, memory_order_relaxed);
    return (size_t)((uintptr_t)bump - (uintptr_t)bp->start);
}

/* =============================================================================
 * Free List Allocator
 * ============================================================================= */

/**
 * Initialize free list with a memory region.
 */
static void free_list_init(free_block_t **list, void *start, size_t size) {
    free_block_t *block = (free_block_t*)start;
    block->size = size;
    block->next = NULL;
    block->prev = NULL;
    *list = block;
}

/**
 * Allocate from free list (first-fit).
 */
static void *free_list_alloc(free_block_t **list, size_t size) {
    /* Align size */
    size = (size + ALLOC_ALIGNMENT - 1) & ~(ALLOC_ALIGNMENT - 1);

    free_block_t *block = *list;
    free_block_t *prev = NULL;

    while (block != NULL) {
        if (block->size >= size) {
            size_t remaining = block->size - size;

            /* If remaining is large enough for another block, split */
            if (remaining >= sizeof(free_block_t) + ALLOC_ALIGNMENT) {
                free_block_t *new_block = (free_block_t*)((char*)block + size);
                new_block->size = remaining;
                new_block->next = block->next;
                new_block->prev = block->prev;

                if (block->next) {
                    block->next->prev = new_block;
                }
                if (prev) {
                    prev->next = new_block;
                } else {
                    *list = new_block;
                }
                block->size = size;
            } else {
                /* Use entire block */
                if (prev) {
                    prev->next = block->next;
                } else {
                    *list = block->next;
                }
                if (block->next) {
                    block->next->prev = prev;
                }
            }

            return (char*)block + OBJECT_HEADER_SIZE;
        }
        prev = block;
        block = block->next;
    }

    return NULL;
}

/**
 * Free a block back to the free list.
 */
static void free_list_free(free_block_t **list, void *ptr, size_t size) {
    free_block_t *block = (free_block_t*)ptr;
    block->size = size;
    block->next = NULL;

    /* Insert at head */
    block->next = *list;
    if (*list) {
        (*list)->prev = block;
    }
    *list = block;
}

/* =============================================================================
 * Card Table Operations
 * ============================================================================= */

/**
 * Get card index for an address.
 */
static size_t card_index(wclang_gc_state_t *gc, void *addr) {
    uintptr_t offset = (uintptr_t)addr - (uintptr_t)gc->old_gen_start;
    if (offset >= gc->old_gen_size) {
        return SIZE_MAX; /* Address not in old gen */
    }
    return offset / CARD_SIZE;
}

/**
 * Mark card as dirty.
 */
static void card_mark_dirty(wclang_gc_state_t *gc, void *addr) {
    size_t idx = card_index(gc, addr);
    if (idx != SIZE_MAX && idx < gc->num_cards) {
        atomic_store_explicit(&gc->card_table[idx], 1, memory_order_relaxed);
    }
}

/**
 * Clear dirty flag on a card.
 */
static void card_clear_dirty(wclang_gc_state_t *gc, size_t idx) {
    if (idx < gc->num_cards) {
        atomic_store_explicit(&gc->card_table[idx], 0, memory_order_relaxed);
    }
}

/**
 * Check if a card is dirty.
 */
static bool card_is_dirty(wclang_gc_state_t *gc, size_t idx) {
    if (idx < gc->num_cards) {
        return atomic_load_explicit(&gc->card_table[idx], memory_order_relaxed) != 0;
    }
    return false;
}

/* =============================================================================
 * Object Header Operations
 * ============================================================================= */

/**
 * Get object header from object pointer.
 */
static wclang_object_header_t *object_header(void *obj) {
    return (wclang_object_header_t*)((char*)obj - OBJECT_HEADER_SIZE);
}

/**
 * Get object from header pointer.
 */
static void *object_from_header(wclang_object_header_t *hdr) {
    return (char*)hdr + OBJECT_HEADER_SIZE;
}

/**
 * Initialize object header.
 */
static void object_header_init(void *obj, size_t size, uint8_t type_tag,
                               void *meta, void *finalizer) {
    wclang_object_header_t *hdr = object_header(obj);
    hdr->magic = WCLANG_OBJECT_MAGIC;
    hdr->size = (uint16_t)size;
    hdr->type_tag = type_tag;
    hdr->flags = 0;
    hdr->age = 0;
    hdr->forwarding = 0;
    hdr->finalizer = finalizer;
    hdr->meta = meta;

    /* Memory barrier to ensure header is visible before object data */
    wclang_memory_barrier();
}

/**
 * Validate object header.
 */
static bool object_header_valid(void *obj) {
    wclang_object_header_t *hdr = object_header(obj);
    return hdr->magic == WCLANG_OBJECT_MAGIC;
}

/* =============================================================================
 * GC Roots Management
 * ============================================================================= */

/**
 * Register a root pointer.
 */
static int gc_register_root_internal(void **root, int kind) {
    if (g_gc_state == NULL) {
        return -1;
    }

    wclang_gc_state_t *gc = g_gc_state;

    /* Lock roots */
    while (atomic_flag_test_and_set_explicit(
        (volatile _Atomic(bool)*)&gc->roots_lock, memory_order_acquire)) {
        /* Spin */
    }

    /* Expand if needed */
    if (gc->num_roots >= gc->roots_capacity) {
        size_t new_capacity = gc->roots_capacity == 0 ? 64 : gc->roots_capacity * 2;
        void **new_roots = realloc(gc->roots, new_capacity * sizeof(void*));
        if (new_roots == NULL) {
            atomic_flag_clear_explicit(
                (volatile _Atomic(bool)*)&gc->roots_lock, memory_order_release);
            return -ENOMEM;
        }
        gc->roots = new_roots;
        gc->roots_capacity = new_capacity;
    }

    gc->roots[gc->num_roots++] = root;

    atomic_flag_clear_explicit(
        (volatile _Atomic(bool)*)&gc->roots_lock, memory_order_release);

    return 0;
}

/**
 * Unregister a root pointer.
 */
static int gc_unregister_root_internal(void **root) {
    if (g_gc_state == NULL) {
        return -1;
    }

    wclang_gc_state_t *gc = g_gc_state;

    while (atomic_flag_test_and_set_explicit(
        (volatile _Atomic(bool)*)&gc->roots_lock, memory_order_acquire)) {
        /* Spin */
    }

    for (size_t i = 0; i < gc->num_roots; i++) {
        if (gc->roots[i] == root) {
            /* Remove by swapping with last */
            gc->roots[i] = gc->roots[--gc->num_roots];
            atomic_flag_clear_explicit(
                (volatile _Atomic(bool)*)&gc->roots_lock, memory_order_release);
            return 0;
        }
    }

    atomic_flag_clear_explicit(
        (volatile _Atomic(bool)*)&gc->roots_lock, memory_order_release);

    return -1;
}

/* =============================================================================
 * Tracing and Marking
 * =============================================================================/

/**
 * Mark object as reachable (iterative mark).
 */
static void gc_mark_object(wclang_gc_state_t *gc, void *obj) {
    if (obj == NULL) {
        return;
    }

    wclang_object_header_t *hdr = object_header(obj);

    /* Check magic number */
    if (hdr->magic != WCLANG_OBJECT_MAGIC) {
        return; /* Not a valid object */
    }

    /* Check if already marked */
    if (hdr->flags & 0x01) {
        return; /* Already marked */
    }

    /* Mark */
    hdr->flags |= 0x01;

    /* If object has pointers, we would trace them here */
    /* For now, this is a simplified implementation */
    (void)gc;
}

/**
 * Scan dirty cards for old-to-nursery pointers.
 */
static void gc_scan_dirty_cards(wclang_gc_state_t *gc) {
    for (size_t i = 0; i < gc->num_cards; i++) {
        if (card_is_dirty(gc, i)) {
            void *card_start = (char*)gc->old_gen_start + i * CARD_SIZE;
            void *card_end = (char*)card_start + CARD_SIZE;

            /* Scan memory in card for pointers to nursery */
            /* This is a simplified version - full implementation would
               scan object fields */
            (void)card_start;
            (void)card_end;

            /* Clear card */
            card_clear_dirty(gc, i);
        }
    }
}

/* =============================================================================
 * GC Collection Algorithms
 * =============================================================================/

/**
 * Perform minor GC (nursery collection).
 */
static int64_t gc_collect_minor(wclang_gc_state_t *gc) {
    uint64_t start_time = 0;
    if (wclang_unlikely(gc->total_collections == 0)) {
        /* First collection - measure time */
    }

    atomic_fetch_add_explicit(&gc->minor_gc_count, 1, memory_order_relaxed);
    atomic_fetch_add_explicit(&gc->total_collections, 1, memory_order_relaxed);

    size_t freed = 0;
    size_t nursery_used = bump_pointer_used(&gc->nursery);

    /* In a full implementation, we would:
     * 1. Scan roots
     * 2. Mark reachable objects
     * 3. Copy survivors to survivor space
     * 4. Age objects
     * 5. Tenure old objects
     * 6. Reset nursery
     */

    freed = nursery_used; /* Simplified - actual freed would be less */

    /* Reset nursery */
    bump_pointer_reset(&gc->nursery);

    /* Swap survivor spaces */
    gc->current_survivor = 1 - gc->current_survivor;
    bump_pointer_reset(&gc->survivor_spaces[gc->current_survivor]);

    return (int64_t)freed;
}

/**
 * Perform major GC (full collection).
 */
static int64_t gc_collect_major(wclang_gc_state_t *gc) {
    uint64_t start_time = 0;

    atomic_fetch_add_explicit(&gc->major_gc_count, 1, memory_order_relaxed);
    atomic_fetch_add_explicit(&gc->total_collections, 1, memory_order_relaxed);

    /* Scan dirty cards */
    gc_scan_dirty_cards(gc);

    size_t freed = 0;

    /* In a full implementation, we would:
     * 1. Stop the world (all threads)
     * 2. Scan all roots
     * 3. Trace all reachable objects
     * 4. Sweep unreachable objects
     * 5. Compaction (optional)
     * 6. Resume threads
     */

    size_t old_gen_used = atomic_load_explicit(&gc->old_gen_used, memory_order_relaxed);
    freed = old_gen_used; /* Simplified */

    return (int64_t)freed;
}

/* =============================================================================
 * Public API Implementation
 * =============================================================================/

/**
 * Initialize the garbage collector.
 */
WCLANG_API int wclang_gc_init(const wclang_gc_config_t *config) {
    if (config != NULL) {
        memcpy(&g_gc_config, config, sizeof(wclang_gc_config_t));
    }

    wclang_gc_state_t *gc = calloc(1, sizeof(wclang_gc_state_t));
    if (gc == NULL) {
        return -ENOMEM;
    }

    /* Initialize mutex */
    if (pthread_mutex_init(&gc->gc_mutex, NULL) != 0) {
        free(gc);
        return -ENOMEM;
    }

    size_t nursery_size = g_gc_config.nursery_size;
    size_t survivor_size = g_gc_config.stack_cache_size;
    size_t old_gen_size = g_gc_config.old_gen_size;

    /* Allocate nursery */
    gc->nursery.start = gc_alloc_mmap(nursery_size);
    if (gc->nursery.start == NULL) {
        pthread_mutex_destroy(&gc->gc_mutex);
        free(gc);
        return -ENOMEM;
    }
    bump_pointer_init(&gc->nursery, gc->nursery.start, nursery_size);

    /* Allocate survivor spaces */
    for (int i = 0; i < 2; i++) {
        gc->survivor_spaces[i].start = gc_alloc_mmap(survivor_size);
        if (gc->survivor_spaces[i].start == NULL) {
            /* Cleanup */
            gc_free_mmap(gc->nursery.start, nursery_size);
            for (int j = 0; j < i; j++) {
                gc_free_mmap(gc->survivor_spaces[j].start, survivor_size);
            }
            pthread_mutex_destroy(&gc->gc_mutex);
            free(gc);
            return -ENOMEM;
        }
        bump_pointer_init(&gc->survivor_spaces[i], gc->survivor_spaces[i].start, survivor_size);
    }

    /* Allocate old generation */
    gc->old_gen_start = gc_alloc_mmap(old_gen_size);
    if (gc->old_gen_start == NULL) {
        gc_free_mmap(gc->nursery.start, nursery_size);
        for (int i = 0; i < 2; i++) {
            gc_free_mmap(gc->survivor_spaces[i].start, survivor_size);
        }
        pthread_mutex_destroy(&gc->gc_mutex);
        free(gc);
        return -ENOMEM;
    }
    gc->old_gen_end = (char*)gc->old_gen_start + old_gen_size;
    gc->old_gen_size = old_gen_size;
    free_list_init(&gc->old_gen_free_list, gc->old_gen_start, old_gen_size);
    atomic_init(&gc->old_gen_used, 0);

    /* Allocate card table */
    gc->num_cards = old_gen_size / CARD_SIZE;
    gc->card_table = calloc(gc->num_cards, 1);
    if (gc->card_table == NULL) {
        gc_free_mmap(gc->nursery.start, nursery_size);
        for (int i = 0; i < 2; i++) {
            gc_free_mmap(gc->survivor_spaces[i].start, survivor_size);
        }
        gc_free_mmap(gc->old_gen_start, old_gen_size);
        pthread_mutex_destroy(&gc->gc_mutex);
        free(gc);
        return -ENOMEM;
    }

    /* Initialize GC state */
    atomic_init(&gc->gc_running, 0);
    atomic_init(&gc->gc_enabled, 1);
    atomic_init(&gc->minor_gc_count, 0);
    atomic_init(&gc->major_gc_count, 0);
    atomic_init(&gc->total_collections, 0);
    gc->total_bytes_allocated = 0;
    gc->total_bytes_freed = 0;
    gc->gc_pause_ns = 0;
    gc->last_gc_pause_ns = 0;

    gc->roots = NULL;
    gc->num_roots = 0;
    gc->roots_capacity = 0;
    atomic_init(&gc->roots_lock, 0);

    g_gc_state = gc;

    return 0;
}

/**
 * Shutdown the garbage collector.
 */
WCLANG_API void wclang_gc_shutdown(void) {
    if (g_gc_state == NULL) {
        return;
    }

    wclang_gc_state_t *gc = g_gc_state;

    /* Final GC collection */
    if (atomic_load_explicit(&gc->gc_enabled, memory_order_acquire)) {
        wclang_gc_collect(-1);
    }

    /* Free regions */
    gc_free_mmap(gc->nursery.start, gc->nursery.size);
    for (int i = 0; i < 2; i++) {
        gc_free_mmap(gc->survivor_spaces[i].start, gc->survivor_spaces[i].size);
    }
    gc_free_mmap(gc->old_gen_start, gc->old_gen_size);
    free(gc->card_table);
    free(gc->roots);

    pthread_mutex_destroy(&gc->gc_mutex);

    free(gc);
    g_gc_state = NULL;
}

/**
 * Allocate memory with GC tracking.
 */
WCLANG_API void *wclang_alloc(
    size_t                size,
    wclang_alloc_category_t category,
    wclang_alloc_flags_t  flags
) {
    return wclang_alloc_aligned(size, ALLOC_ALIGNMENT, category, flags);
}

/**
 * Allocate aligned memory with GC tracking.
 */
WCLANG_API void *wclang_alloc_aligned(
    size_t                size,
    size_t                alignment,
    wclang_alloc_category_t category,
    wclang_alloc_flags_t  flags
) {
    (void)alignment; /* Currently ignored - using fixed alignment */

    if (g_gc_state == NULL) {
        /* Before GC init, use system malloc */
        void *ptr = malloc(size);
        if (ptr != NULL && (flags & WCLANG_ALLOC_FLAG_ZEROED)) {
            memset(ptr, 0, size);
        }
        return ptr;
    }

    wclang_gc_state_t *gc = g_gc_state;

    /* Check if GC is needed */
    if ((flags & WCLANG_ALLOC_FLAG_NOGC) == 0 &&
        atomic_load_explicit(&gc->gc_enabled, memory_order_acquire)) {

        size_t nursery_used = bump_pointer_used(&gc->nursery);
        size_t nursery_total = gc->nursery.size;
        double occupancy = (double)nursery_used / (double)nursery_total;

        if (occupancy > g_gc_config.gc_threshold) {
            /* Trigger minor GC */
            gc_collect_minor(gc);
        }
    }

    /* Calculate total allocation size including header */
    size_t total_size = OBJECT_HEADER_SIZE + size;
    total_size = (total_size + ALLOC_ALIGNMENT - 1) & ~(ALLOC_ALIGNMENT - 1);

    void *obj = NULL;

    /* Try nursery first for normal allocations */
    if ((flags & (WCLANG_ALLOC_FLAG_NOGC | WCLANG_ALLOC_FLAG_PINNED)) == 0 &&
        category != WCLANG_ALLOC_CODE) {
        obj = bump_pointer_alloc(&gc->nursery, total_size);
    }

    /* Fall back to old generation */
    if (obj == NULL) {
        obj = free_list_alloc(&gc->old_gen_free_list, total_size);
        if (obj != NULL) {
            atomic_fetch_add_explicit(&gc->old_gen_used, total_size,
                                      memory_order_relaxed);
        }
    }

    /* Fall back to system malloc */
    if (obj == NULL) {
        obj = malloc(total_size);
        if (obj != NULL && (flags & WCLANG_ALLOC_FLAG_ZEROED)) {
            memset(obj, 0, total_size);
        }
    }

    if (obj != NULL) {
        /* Initialize header */
        object_header_init(obj, size, (uint8_t)category, NULL, NULL);

        /* Update statistics */
        atomic_fetch_add_explicit(&gc->total_bytes_allocated, total_size,
                                  memory_order_relaxed);
    }

    return obj;
}

/**
 * Free memory.
 */
WCLANG_API void wclang_free(void *ptr, wclang_alloc_category_t category) {
    (void)category;

    if (ptr == NULL) {
        return;
    }

    if (g_gc_state == NULL) {
        free(ptr);
        return;
    }

    /* Check if it's a GC-managed pointer */
    wclang_gc_state_t *gc = g_gc_state;

    if (ptr >= gc->nursery.start && ptr < gc->nursery.end) {
        /* Object in nursery - no action needed, will be collected */
        return;
    }

    if (ptr >= gc->old_gen_start && ptr < gc->old_gen_end) {
        /* Object in old generation - add to free list */
        wclang_object_header_t *hdr = object_header(ptr);
        size_t size = hdr->size + OBJECT_HEADER_SIZE;

        free_list_free(&gc->old_gen_free_list, ptr, size);
        atomic_fetch_sub_explicit(&gc->old_gen_used, size, memory_order_relaxed);
        return;
    }

    /* System allocation - free directly */
    free(ptr);
}

/**
 * Reallocate memory.
 */
WCLANG_API void *wclang_realloc(
    void                 *ptr,
    size_t                new_size,
    wclang_alloc_category_t category,
    wclang_alloc_flags_t  flags
) {
    if (ptr == NULL) {
        return wclang_alloc(new_size, category, flags);
    }

    if (new_size == 0) {
        wclang_free(ptr, category);
        return NULL;
    }

    /* Get current size */
    wclang_object_header_t *hdr = object_header(ptr);
    size_t old_size = hdr->size;

    if (new_size <= old_size) {
        /* Can keep same allocation */
        return ptr;
    }

    /* Allocate new, copy, free old */
    void *new_ptr = wclang_alloc(new_size, category, flags);
    if (new_ptr != NULL) {
        memcpy(new_ptr, ptr, old_size);
        wclang_free(ptr, category);
    }

    return new_ptr;
}

/**
 * Allocate in a specific generation.
 */
WCLANG_API void *wclang_alloc_gen(
    size_t                   size,
    wclang_gc_generation_t   gen,
    wclang_alloc_category_t  category,
    wclang_alloc_flags_t     flags
) {
    if (g_gc_state == NULL) {
        void *ptr = malloc(size);
        if (ptr != NULL && (flags & WCLANG_ALLOC_FLAG_ZEROED)) {
            memset(ptr, 0, size);
        }
        return ptr;
    }

    wclang_gc_state_t *gc = g_gc_state;
    size_t total_size = OBJECT_HEADER_SIZE + size;
    total_size = (total_size + ALLOC_ALIGNMENT - 1) & ~(ALLOC_ALIGNMENT - 1);

    void *obj = NULL;

    switch (gen) {
        case WCLANG_GEN_NURSERY:
        case WCLANG_GEN_EDEN:
            obj = bump_pointer_alloc(&gc->nursery, total_size);
            break;

        case WCLANG_GEN_SURVIVOR:
            obj = bump_pointer_alloc(&gc->survivor_spaces[gc->current_survivor],
                                     total_size);
            break;

        case WCLANG_GEN_OLD:
            obj = free_list_alloc(&gc->old_gen_free_list, total_size);
            if (obj != NULL) {
                atomic_fetch_add_explicit(&gc->old_gen_used, total_size,
                                          memory_order_relaxed);
            }
            break;

        default:
            obj = NULL;
    }

    if (obj != NULL) {
        object_header_init(obj, size, (uint8_t)category, NULL, NULL);
    }

    return obj;
}

/**
 * Duplicate a string.
 */
WCLANG_API char *wclang_strdup(const char *str) {
    if (str == NULL) {
        return NULL;
    }
    size_t len = strlen(str) + 1;
    char *copy = wclang_alloc(len, WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED);
    if (copy != NULL) {
        memcpy(copy, str, len);
    }
    return copy;
}

/**
 * Allocate and zero-initialize memory.
 */
WCLANG_API void *wclang_calloc(size_t nmemb, size_t size) {
    size_t total = nmemb * size;
    void *ptr = wclang_alloc(total, WCLANG_ALLOC_DEFAULT, WCLANG_ALLOC_FLAG_ZEROED);
    return ptr;
}

/**
 * Perform garbage collection.
 */
WCLANG_API int64_t wclang_gc_collect(int generation) {
    if (g_gc_state == NULL) {
        return 0;
    }

    wclang_gc_state_t *gc = g_gc_state;

    if (!atomic_compare_exchange_strong_explicit(
            &gc->gc_running, &(int){0}, 1,
            memory_order_acquire, memory_order_acquire)) {
        return 0; /* GC already running */
    }

    int64_t freed;

    if (generation < 0 || generation == WCLANG_GEN_EDEN ||
        generation == WCLANG_GEN_NURSERY || generation == WCLANG_GEN_SURVIVOR) {
        freed = gc_collect_minor(gc);
    } else {
        freed = gc_collect_major(gc);
    }

    atomic_store_explicit(&gc->gc_running, 0, memory_order_release);

    return freed;
}

/**
 * Trigger incremental GC step.
 */
WCLANG_API bool wclang_gc_step(void) {
    if (g_gc_state == NULL) {
        return false;
    }

    wclang_gc_state_t *gc = g_gc_state;

    int expected = 0;
    if (!atomic_compare_exchange_strong_explicit(
            &gc->gc_running, &expected, 1,
            memory_order_acquire, memory_order_acquire)) {
        return false;
    }

    /* Perform one small step */
    gc_scan_dirty_cards(gc);

    atomic_store_explicit(&gc->gc_running, 0, memory_order_release);

    return false;
}

/**
 * Write barrier for GC tracking.
 */
WCLANG_API void wclang_gc_write_barrier(void *obj, size_t field, void *value) {
    (void)field;

    if (g_gc_state == NULL || obj == NULL) {
        return;
    }

    wclang_gc_state_t *gc = g_gc_state;

    /* Check if writing to old generation */
    if (obj >= gc->old_gen_start && obj < gc->old_gen_end) {
        /* Mark card as dirty */
        card_mark_dirty(gc, obj);
    }

    (void)value;
}

/**
 * Post-write barrier for generational GC.
 */
WCLANG_API void wclang_gc_post_write_barrier(void *obj) {
    if (g_gc_state == NULL || obj == NULL) {
        return;
    }

    wclang_gc_state_t *gc = g_gc_state;

    if (obj >= gc->old_gen_start && obj < gc->old_gen_end) {
        card_mark_dirty(gc, obj);
    }
}

/**
 * Read barrier for GC tracking.
 */
WCLANG_API void *wclang_gc_read_barrier(void *obj, size_t field) {
    (void)field;
    (void)obj;
    /* In a copying GC, this would return the forwarding pointer */
    return obj;
}

/**
 * Mark object as live.
 */
WCLANG_API void wclang_gc_mark(void *obj) {
    if (g_gc_state == NULL || obj == NULL) {
        return;
    }
    gc_mark_object(g_gc_state, obj);
}

/**
 * Register a root pointer.
 */
WCLANG_API void wclang_gc_register_root(void **root, int kind) {
    (void)kind;
    gc_register_root_internal(root, kind);
}

/**
 * Unregister a root pointer.
 */
WCLANG_API void wclang_gc_unregister_root(void **root) {
    gc_unregister_root_internal(root);
}

/**
 * Pin object in memory.
 */
WCLANG_API void wclang_gc_pin(void *obj) {
    if (obj == NULL || g_gc_state == NULL) {
        return;
    }

    wclang_object_header_t *hdr = object_header(obj);
    hdr->flags |= 0x02; /* Pinned flag */
}

/**
 * Unpin object.
 */
WCLANG_API void wclang_gc_unpin(void *obj) {
    if (obj == NULL || g_gc_state == NULL) {
        return;
    }

    wclang_object_header_t *hdr = object_header(obj);
    hdr->flags &= ~0x02;
}

/**
 * Get GC statistics.
 */
WCLANG_API void wclang_gc_get_stats(wclang_gc_stats_t *stats) {
    if (g_gc_state == NULL || stats == NULL) {
        return;
    }

    wclang_gc_state_t *gc = g_gc_state;

    stats->total_collections = atomic_load_explicit(&gc->total_collections,
                                                     memory_order_relaxed);
    stats->total_bytes_allocated = gc->total_bytes_allocated;
    stats->total_bytes_freed = gc->total_bytes_freed;
    stats->current_heap_size = gc->total_heap_size;
    stats->nursery_size = bump_pointer_used(&gc->nursery);
    stats->old_gen_size = atomic_load_explicit(&gc->old_gen_used,
                                               memory_order_relaxed);
    stats->gc_pause_ns = gc->gc_pause_ns;
    stats->last_gc_pause_ns = gc->last_gc_pause_ns;

    for (int i = 0; i < WCLANG_ALLOC_MAX; i++) {
        stats->num_gens_collected[i] = 0;
    }
}

/**
 * Enable/disable GC.
 */
WCLANG_API void wclang_gc_set_enabled(bool enabled) {
    if (g_gc_state == NULL) {
        return;
    }
    atomic_store_explicit(&g_gc_state->gc_enabled, enabled ? 1 : 0,
                          memory_order_release);
}

/**
 * Check if GC is enabled.
 */
WCLANG_API bool wclang_gc_is_enabled(void) {
    if (g_gc_state == NULL) {
        return true;
    }
    return atomic_load_explicit(&g_gc_state->gc_enabled,
                               memory_order_acquire) != 0;
}

/**
 * Set GC threshold callback.
 */
WCLANG_API void wclang_gc_set_threshold_callback(
    double                   threshold,
    void                   (*callback)(void*),
    void                    *arg
) {
    (void)threshold;
    (void)callback;
    (void)arg;
    /* Placeholder for threshold callback implementation */
}
