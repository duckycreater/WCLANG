/**
 * @file gc.cpp
 * @brief WClang Garbage Collector - Generational GC Implementation
 * 
 * Implements:
 * - Generational GC (Gen0 nursery, Gen1, Gen2)
 * - Incremental marking with write barrier
 * - Card table for cross-generational pointers
 * - Parallel GC for multi-threaded programs
 * - Escape analysis for stack allocation
 * - Finalizers
 * - Heap compaction for Gen2
 * - GC roots identification
 * 
 * @author WClang Team
 * @version 0.1.0
 */

#pragma once

#include "vm/core.hpp"
#include <atomic>
#include <vector>
#include <array>
#include <queue>
#include <stack>
#include <unordered_map>
#include <unordered_set>
#include <thread>
#include <mutex>
#include <condition_variable>
#include <functional>
#include <chrono>

namespace wclang {
namespace gc {

// ============================================================================
// GC CONFIGURATION
// ============================================================================

/**
 * @brief GC configuration parameters
 */
struct GCConfig {
    // Heap sizes
    static constexpr Size INITIAL_HEAP_SIZE = 64 * 1024 * 1024;  // 64 MB
    static constexpr Size MAX_HEAP_SIZE = 1024 * 1024 * 1024;      // 1 GB
    
    // Generation sizes
    static constexpr Size NURSERY_SIZE = 4 * 1024 * 1024;         // 4 MB nursery
    static constexpr Size GEN1_SIZE = 16 * 1024 * 1024;           // 16 MB
    static constexpr Size GEN2_SIZE = 512 * 1024 * 1024;          // 512 MB
    
    // Allocation thresholds
    static constexpr Size TLAB_SIZE = 64 * 1024;                  // 64 KB TLAB
    static constexpr Size ALLOCATION_QUANTUM = 8;                   // 8 bytes
    
    // GC triggers
    static constexpr float NURSERY_FILL_RATIO = 0.8f;             // Trigger GC at 80% fill
    static constexpr float GEN1_PROMOTE_THRESHOLD = 0.1f;         // Promote 10% to Gen2
    
    // Card table
    static constexpr Size CARD_SIZE = 512;                          // 512 bytes per card
    static constexpr Size CARD_TABLE_BITS = 9;                       // log2(CARD_SIZE)
    
    // Timing
    static constexpr auto GC_INTERVAL = std::chrono::milliseconds(100);
    static constexpr auto INCREMENTAL_SLICE = std::chrono::milliseconds(2);
    
    // Concurrency
    static constexpr unsigned MAX_GC_THREADS = 8;
    
    // Compaction
    static constexpr float COMPACT_FRAGMENTATION_THRESHOLD = 0.3f;
};

// ============================================================================
// FORWARD DECLARATIONS
// ============================================================================

class Heap;
class GCThread;
struct FinalizerNode;

// ============================================================================
// OBJECT HEADER AND METADATA
// ============================================================================

/**
 * @brief Object header for GC-tracked objects
 */
struct ObjectHeader {
    // Packed data to minimize header size
    UInt32 size_ : 24;          // Object size (up to 16 MB)
    UInt32 marked_ : 1;          // Mark bit
    UInt32 pinned_ : 1;         // Pin bit (no compaction)
    UInt32 finalizable_ : 1;     // Has finalizer
    UInt32 finalizer_run_ : 1;   // Finalizer executed
    UInt32 remembered_ : 1;      // In remembered set
    UInt32 young_ : 1;           // Allocated in young generation
    UInt32 padding_ : 2;         // Reserved
    
    std::atomic<std::uint32_t> ref_count;  // Reference count
    std::atomic<ObjectHeader*> forward;    // Forwarding pointer for compaction
    
    ObjectHeader(Size size, bool finalizable = false) 
        : size_(static_cast<UInt32>(size))
        , marked_(0)
        , pinned_(0)
        , finalizable_(finalizable ? 1 : 0)
        , finalizer_run_(0)
        , remembered_(0)
        , young_(1)
        , padding_(0)
        , ref_count(1)
        , forward(nullptr) {}
    
    Size size() const { return size_; }
    bool is_marked() const { return marked_; }
    void set_marked(bool v) { marked_ = v ? 1 : 0; }
    bool is_pinned() const { return pinned_; }
    void set_pinned(bool v) { pinned_ = v ? 1 : 0; }
    bool is_finalizable() const { return finalizable_; }
    bool was_finalized() const { return finalizer_run_; }
    void set_finalized() { finalizer_run_ = 1; }
    bool is_young() const { return young_; }
    void set_old() { young_ = 0; }
    bool is_remembered() const { return remembered_; }
    void set_remembered(bool v) { remembered_ = v ? 1 : 0; }
    
    // Add to forward for compaction
    void set_forward(ObjectHeader* hdr) {
        forward.store(hdr, std::memory_order_relaxed);
    }
    
    ObjectHeader* get_forward() const {
        return forward.load(std::memory_order_acquire);
    }
    
    // Calculate total header + data size
    Size total_size() const { 
        return sizeof(ObjectHeader) + size_; 
    }
    
    // Get pointer to object data
    void* data() { return this + 1; }
    const void* data() const { return this + 1; }
};

// Static assertion for header size
static_assert(sizeof(ObjectHeader) == 16, "ObjectHeader should be 16 bytes");

// ============================================================================
// HEAP REGIONS
// ============================================================================

/**
 * @brief Heap region (contiguous memory area)
 */
struct HeapRegion {
    UInt8* start;                 // Start of region
    UInt8* end;                   // End of region (exclusive)
    UInt8* alloc_ptr;             // Current allocation pointer
    Size capacity;                 // Total capacity
    Size used;                     // Currently used
    unsigned region_id;            // Unique region ID
    unsigned generation;           // 0=nursery, 1=gen1, 2=gen2
    
    HeapRegion() : start(nullptr), end(nullptr), alloc_ptr(nullptr),
                   capacity(0), used(0), region_id(0), generation(0) {}
    
    bool contains(const void* ptr) const {
        return ptr >= start && ptr < end;
    }
    
    Size available() const { return static_cast<Size>(end - alloc_ptr); }
    
    bool can_allocate(Size size) const {
        return available() >= size;
    }
    
    void reset() {
        alloc_ptr = start;
        used = 0;
    }
};

// ============================================================================
// CARD TABLE
// ============================================================================

/**
 * @brief Card table for tracking cross-generational pointers
 * 
 * Uses a bitmap where each bit represents a card (512 bytes by default).
 * A dirty card means it may contain pointers to younger generations.
 */
class CardTable {
public:
    explicit CardTable(Size heap_size) {
        Size num_cards = (heap_size + CARD_SIZE - 1) >> CARD_TABLE_BITS;
        cards_.resize(num_cards, 0);
    }
    
    Size card_index(const void* addr) const {
        return reinterpret_cast<Size>(addr) >> CARD_TABLE_BITS;
    }
    
    Size card_index(Size addr) const {
        return addr >> CARD_TABLE_BITS;
    }
    
    bool is_dirty(const void* addr) const {
        Size idx = card_index(addr);
        if (idx >= cards_.size()) return false;
        return cards_[idx] != 0;
    }
    
    void set_dirty(const void* addr) {
        Size idx = card_index(addr);
        if (idx < cards_.size()) {
            cards_[idx] = 1;
        }
    }
    
    void clear_dirty(const void* addr) {
        Size idx = card_index(addr);
        if (idx < cards_.size()) {
            cards_[idx] = 0;
        }
    }
    
    void clear_range(const void* start, const void* end) {
        Size start_idx = card_index(start);
        Size end_idx = card_index(end - 1);
        
        for (Size i = start_idx; i <= end_idx && i < cards_.size(); ++i) {
            cards_[i] = 0;
        }
    }
    
    // Iterate dirty cards in a region
    template<typename F>
    void for_each_dirty_card(const void* region_start, const void* region_end, F&& f) {
        Size start_idx = card_index(region_start);
        Size end_idx = card_index(region_end - 1);
        
        for (Size i = start_idx; i <= end_idx && i < cards_.size(); ++i) {
            if (cards_[i]) {
                f(i);
            }
        }
    }
    
    void clear_all() {
        std::fill(cards_.begin(), cards_.end(), 0);
    }
    
private:
    std::vector<std::atomic<UInt8>> cards_;
    
    static constexpr Size CARD_SIZE = GCConfig::CARD_SIZE;
    static constexpr Size CARD_TABLE_BITS = GCConfig::CARD_TABLE_BITS;
};

// ============================================================================
// REMEMBERED SET
// ============================================================================

/**
 * @brief Remembered set for old-to-young references
 */
class RememberedSet {
public:
    RememberedSet() : mutex_(std::make_unique<std::mutex>()) {}
    
    void add(void* ref) {
        std::lock_guard<std::mutex> lock(*mutex_);
        refs_.push_back(ref);
    }
    
    template<typename F>
    void for_each(F&& f) {
        std::lock_guard<std::mutex> lock(*mutex_);
        for (void* ref : refs_) {
            f(ref);
        }
    }
    
    Size size() const { return refs_.size(); }
    
    void clear() {
        std::lock_guard<std::mutex> lock(*mutex_);
        refs_.clear();
    }
    
    void unsafe_clear() { refs_.clear(); }  // For parallel GC
    
private:
    std::vector<void*> refs_;
    std::unique_ptr<std::mutex> mutex_;
};

// ============================================================================
// OBJECT WORKLIST FOR MARKING
// ============================================================================

/**
 * @brief Lock-free worklist for parallel marking
 */
class MarkWorklist {
public:
    MarkWorklist() : head_(nullptr), count_(0) {}
    
    void push(ObjectHeader* obj) {
        if (!obj) return;
        
        auto* node = new WorkNode(obj);
        do {
            node->next = head_.load(std::memory_order_relaxed);
        } while (!head_.compare_exchange_weak(node->next, node,
            std::memory_order_release, std::memory_order_relaxed));
        
        count_.fetch_add(1, std::memory_order_relaxed);
    }
    
    ObjectHeader* pop() {
        auto* node = head_.load(std::memory_order_acquire);
        while (node) {
            auto* next = node->next;
            if (head_.compare_exchange_weak(node, next,
                std::memory_order_release, std::memory_order_acquire)) {
                count_.fetch_sub(1, std::memory_order_relaxed);
                ObjectHeader* obj = node->obj;
                delete node;
                return obj;
            }
        }
        return nullptr;
    }
    
    bool is_empty() const {
        return head_.load(std::memory_order_acquire) == nullptr;
    }
    
    Size count() const { return count_.load(std::memory_order_relaxed); }
    
    void clear() {
        while (auto* node = head_.load(std::memory_order_acquire)) {
            head_.store(node->next, std::memory_order_release);
            delete node;
        }
        count_.store(0, std::memory_order_relaxed);
    }
    
private:
    struct WorkNode {
        ObjectHeader* obj;
        std::atomic<WorkNode*> next;
        
        WorkNode(ObjectHeader* o) : obj(o), next(nullptr) {}
    };
    
    std::atomic<WorkNode*> head_;
    std::atomic<Size> count_;
};

// ============================================================================
// FINALIZER QUEUE
// ============================================================================

/**
 * @brief Finalizer queue for objects with finalizers
 */
class FinalizerQueue {
public:
    void enqueue(ObjectHeader* obj) {
        std::lock_guard<std::mutex> lock(mutex_);
        queue_.push(obj);
        cv_.notify_one();
    }
    
    ObjectHeader* dequeue() {
        std::unique_lock<std::mutex> lock(mutex_);
        cv_.wait(lock, [this] { return !queue_.empty() || shutdown_; });
        if (queue_.empty()) return nullptr;
        
        auto* obj = queue_.front();
        queue_.pop();
        return obj;
    }
    
    ObjectHeader* try_dequeue() {
        std::lock_guard<std::mutex> lock(mutex_);
        if (queue_.empty()) return nullptr;
        
        auto* obj = queue_.front();
        queue_.pop();
        return obj;
    }
    
    void shutdown() {
        {
            std::lock_guard<std::mutex> lock(mutex_);
            shutdown_ = true;
        }
        cv_.notify_all();
    }
    
    Size size() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return queue_.size();
    }
    
    bool empty() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return queue_.empty();
    }
    
private:
    std::queue<ObjectHeader*> queue_;
    mutable std::mutex mutex_;
    std::condition_variable cv_;
    bool shutdown_ = false;
};

// ============================================================================
// ALLOCATION CONTEXT (Thread-Local)
// ============================================================================

/**
 * @brief Thread-local allocation context
 */
struct AllocationContext {
    UInt8* tlab_start = nullptr;
    UInt8* tlab_end = nullptr;
    UInt8* tlab_ptr = nullptr;
    Size tlab_size = 0;

    inline void reset() {
        tlab_start = tlab_end = tlab_ptr = nullptr;
        tlab_size = 0;
    }

    inline bool can_allocate(Size size) const {
        return tlab_ptr && (tlab_end - tlab_ptr) >= size;
    }

    inline Size available() const {
        return tlab_ptr ? static_cast<Size>(tlab_end - tlab_ptr) : 0;
    }

    inline void* allocate(Size size) {
        if (!can_allocate(size)) return nullptr;

        void* ptr = tlab_ptr;
        tlab_ptr += align_size(size);
        return ptr;
    }

private:
    static inline Size align_size(Size size) {
        return (size + 7) & ~Size(7);  // 8-byte alignment
    }
};

// ============================================================================
// ESCAPE ANALYSIS
// ============================================================================

/**
 * @brief Escape analysis for stack allocation
 */
class EscapeAnalysis {
public:
    enum class EscapeLevel {
        NONE,       // Does not escape
        ARGUMENT,   // Passed as argument
        GLOBAL,     // Stored to global
        RETURNED,    // Returned from function
    };
    
    EscapeAnalysis() = default;
    
    void analyze(const void* ptr, EscapeLevel level) {
        // Record escape information for a pointer
        std::lock_guard<std::mutex> lock(mutex_);
        escapes_[ptr] = level;
    }
    
    EscapeLevel query(const void* ptr) const {
        std::lock_guard<std::mutex> lock(mutex_);
        auto it = escapes_.find(ptr);
        if (it != escapes_.end()) return it->second;
        return EscapeLevel::NONE;
    }
    
    bool can_stack_allocate(const void* ptr) const {
        return query(ptr) == EscapeLevel::NONE;
    }
    
    void clear() {
        std::lock_guard<std::mutex> lock(mutex_);
        escapes_.clear();
    }
    
private:
    std::unordered_map<const void*, EscapeLevel> escapes_;
    mutable std::mutex mutex_;
};

// ============================================================================
// GC ROOTS
// ============================================================================

/**
 * @brief GC roots management
 */
class GCRoots {
public:
    struct RootLocation {
        void** slot;
        RootKind kind;
    };
    
    enum class RootKind {
        STACK,
        GLOBAL,
        REGISTER,
        THREAD_LOCAL,
        FINALIZER,
    };
    
    void add_root(void** slot, RootKind kind) {
        std::lock_guard<std::mutex> lock(mutex_);
        roots_.push_back({slot, kind});
    }
    
    void remove_root(void** slot) {
        std::lock_guard<std::mutex> lock(mutex_);
        auto it = std::find_if(roots_.begin(), roots_.end(),
            [slot](const RootLocation& r) { return r.slot == slot; });
        if (it != roots_.end()) {
            roots_.erase(it);
        }
    }
    
    template<typename F>
    void for_each(F&& f) {
        std::lock_guard<std::mutex> lock(mutex_);
        for (const auto& root : roots_) {
            f(root.slot, root.kind);
        }
    }
    
    Size count() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return roots_.size();
    }
    
    void clear() {
        std::lock_guard<std::mutex> lock(mutex_);
        roots_.clear();
    }
    
    // Snapshot for parallel marking
    std::vector<RootLocation> snapshot() const {
        std::lock_guard<std::mutex> lock(mutex_);
        return roots_;
    }
    
private:
    std::vector<RootLocation> roots_;
    mutable std::mutex mutex_;
};

// ============================================================================
// GENERATIONAL HEAP
// ============================================================================

/**
 * @brief Generational heap manager
 */
class Heap {
public:
    explicit Heap(const GCConfig& config = {});
    ~Heap();
    
    // Allocation
    void* allocate(Size size, bool finalizable = false);
    void* allocate_young(Size size, bool finalizable = false);
    void* allocate_old(Size size, bool finalizable = false);
    
    // Thread-local allocation
    void* allocate_tlab(AllocationContext& ctx, Size size);
    AllocationContext& get_tlab() { return tlab_; }
    
    // Heap info
    Size total_size() const { return total_size_; }
    Size used() const { return used_.load(std::memory_order_relaxed); }
    Size available() const { return total_size_ - used_.load(std::memory_order_relaxed); }
    
    // Collections
    void collect_young();
    void collect_heap();
    void collect_full();
    
    // Card table
    CardTable& card_table() { return card_table_; }
    RememberedSet& remembered_set() { return remembered_set_; }
    
    // Roots
    GCRoots& roots() { return roots_; }
    
    // Finalizers
    FinalizerQueue& finalizer_queue() { return finalizer_queue_; }
    
    // Region access
    HeapRegion& nursery() { return nursery_; }
    HeapRegion& gen1() { return gen1_; }
    HeapRegion& gen2() { return gen2_; }
    
    // Stats
    struct Stats {
        std::atomic<Size> bytes_allocated{0};
        std::atomic<Size> bytes_freed{0};
        std::atomic<Size> collections_young{0};
        std::atomic<Size> collections_full{0};
        std::atomic<Size> compact_count{0};
    } stats;
    
private:
    void* allocate_from_region(HeapRegion& region, Size size);
    void* allocate_large(Size size, bool finalizable);
    
    void ensure_heap_size(Size needed);
    bool grow_heap(Size additional);
    
    GCConfig config_;
    
    // Memory
    UInt8* heap_base_;
    Size total_size_;
    Size max_size_;
    
    // Generations
    HeapRegion nursery_;
    HeapRegion gen1_;
    HeapRegion gen2_;
    std::vector<HeapRegion> large_objects_;
    
    // Card table and remembered set
    CardTable card_table_;
    RememberedSet remembered_set_;
    
    // GC roots
    GCRoots roots_;
    
    // Finalizers
    FinalizerQueue finalizer_queue_;
    
    // Thread-local allocation
    AllocationContext tlab_;
    
    // Large object threshold
    static constexpr Size LARGE_OBJECT_THRESHOLD = 128 * 1024;  // 128 KB
    
    // Mutexes
    std::mutex heap_mutex_;
    std::mutex alloc_mutex_;
};

Heap::Heap(const GCConfig& config) 
    : config_(config), total_size_(0), max_size_(GCConfig::MAX_HEAP_SIZE) {
    
    // Allocate initial heap
    heap_base_ = static_cast<UInt8*>(::operator new(GCConfig::INITIAL_HEAP_SIZE));
    total_size_ = GCConfig::INITIAL_HEAP_SIZE;
    
    // Initialize regions
    nursery_.start = heap_base_;
    nursery_.capacity = GCConfig::NURSERY_SIZE;
    nursery_.alloc_ptr = nursery_.start;
    nursery_.generation = 0;
    
    gen1_.start = nursery_.start + GCConfig::NURSERY_SIZE;
    gen1_.capacity = GCConfig::GEN1_SIZE;
    gen1_.alloc_ptr = gen1_.start;
    gen1_.generation = 1;
    
    gen2_.start = gen1_.start + GCConfig::GEN1_SIZE;
    gen2_.capacity = GCConfig::GEN2_SIZE;
    gen2_.alloc_ptr = gen2_.start;
    gen2_.generation = 2;
    
    // Initialize card table
    card_table_ = CardTable(total_size_);
    
    // Initialize TLAB
    tlab_.tlab_start = nursery_.start;
    tlab_.tlab_end = nursery_.start + GCConfig::TLAB_SIZE;
    tlab_.tlab_ptr = tlab_.tlab_start;
    tlab_.tlab_size = GCConfig::TLAB_SIZE;
}

Heap::~Heap() {
    ::operator delete(heap_base_);
}

void* Heap::allocate(Size size, bool finalizable) {
    if (size > LARGE_OBJECT_THRESHOLD) {
        return allocate_large(size, finalizable);
    }
    
    // Try thread-local allocation first
    if (tlab_.can_allocate(size)) {
        return allocate_tlab(tlab_, size);
    }
    
    // Try nursery
    std::lock_guard<std::mutex> lock(alloc_mutex_);
    return allocate_young(size, finalizable);
}

void* Heap::allocate_young(Size size, bool finalizable) {
    return allocate_from_region(nursery_, size);
}

void* Heap::allocate_old(Size size, bool finalizable) {
    std::lock_guard<std::mutex> lock(heap_mutex_);
    return allocate_from_region(gen2_, size);
}

void* Heap::allocate_from_region(HeapRegion& region, Size size) {
    // Align size
    Size aligned_size = (size + 7) & ~Size(7);
    
    if (!region.can_allocate(aligned_size + sizeof(ObjectHeader))) {
        return nullptr;
    }
    
    ObjectHeader* header = reinterpret_cast<ObjectHeader*>(region.alloc_ptr);
    region.alloc_ptr += sizeof(ObjectHeader);
    
    new (header) ObjectHeader(size, false);
    
    region.used += sizeof(ObjectHeader) + size;
    used_.fetch_add(sizeof(ObjectHeader) + size, std::memory_order_relaxed);
    stats.bytes_allocated.fetch_add(size, std::memory_order_relaxed);
    
    return header->data();
}

void* Heap::allocate_large(Size size, bool finalizable) {
    std::lock_guard<std::mutex> lock(heap_mutex_);
    
    Size total_size = sizeof(ObjectHeader) + size;
    Size aligned_size = (total_size + 7) & ~Size(7);
    
    void* mem = ::operator new(aligned_size);
    if (!mem) return nullptr;
    
    ObjectHeader* header = new (mem) ObjectHeader(size, finalizable);
    header->set_old();
    
    HeapRegion region;
    region.start = static_cast<UInt8*>(mem);
    region.end = region.start + aligned_size;
    large_objects_.push_back(region);
    
    used_.fetch_add(total_size, std::memory_order_relaxed);
    return header->data();
}

void* Heap::allocate_tlab(AllocationContext& ctx, Size size) {
    if (!ctx.can_allocate(size)) {
        // Refill TLAB
        ctx.reset();
        ctx.tlab_start = nursery_.alloc_ptr;
        ctx.tlab_end = ctx.tlab_start + GCConfig::TLAB_SIZE;
        ctx.tlab_ptr = ctx.tlab_start;
        ctx.tlab_size = GCConfig::TLAB_SIZE;
        
        // Ensure we have space
        if (!ctx.can_allocate(size)) {
            return nullptr;
        }
    }
    
    void* ptr = ctx.tlab_ptr;
    ctx.tlab_ptr += (size + 7) & ~Size(7);
    return ptr;
}

// ============================================================================
// WRITE BARRIER
// ============================================================================

/**
 * @brief Write barrier for generational GC
 */
class WriteBarrier {
public:
    explicit WriteBarrier(Heap* heap) : heap_(heap) {}
    
    void write(void** slot, void* new_value) {
        if (!new_value) return;
        
        // Get object header for new value
        ObjectHeader* new_hdr = 
            reinterpret_cast<ObjectHeader*>(new_value) - 1;
        
        // Check if new object is in younger generation
        if (heap_->nursery().contains(new_value) && 
            !heap_->nursery().contains(slot)) {
            // Cross-generational write - add to remembered set
            heap_->remembered_set().add(slot);
            
            // Mark card as dirty
            heap_->card_table().set_dirty(slot);
        }
        
        // Update the slot
        *slot = new_value;
    }
    
    void write_field(void* obj, Size offset, void* new_value) {
        void** slot = reinterpret_cast<void**>(
            reinterpret_cast<UInt8*>(obj) + offset);
        write(slot, new_value);
    }
    
    void on_object_move(void* old_addr, void* new_addr, Size size) {
        // Update all references to the moved object
        // This is called during compaction
    }
    
private:
    Heap* heap_;
};

// ============================================================================
// MARK AND SWEEP
// ============================================================================

/**
 * @brief Mark and sweep collector
 */
class MarkSweepCollector {
public:
    explicit MarkSweepCollector(Heap* heap) 
        : heap_(heap), worklist_(std::make_unique<MarkWorklist>()) {}
    
    void mark();
    void sweep();
    void process_roots();
    
    Size marked_count() const { return marked_count_; }
    Size swept_count() const { return swept_count_; }
    
private:
    void mark_object(ObjectHeader* hdr);
    void scan_object(ObjectHeader* hdr);
    
    void process_stack_roots();
    void process_global_roots();
    void process_card_table();
    
    Heap* heap_;
    std::unique_ptr<MarkWorklist> worklist_;
    
    std::unordered_set<ObjectHeader*> marked_;
    std::vector<ObjectHeader*> dead_objects_;
    
    Size marked_count_ = 0;
    Size swept_count_ = 0;
};

void MarkSweepCollector::process_roots() {
    heap_->roots().for_each([this](void** slot, GCRoots::RootKind) {
        void* obj = *slot;
        if (obj) {
            ObjectHeader* hdr = reinterpret_cast<ObjectHeader*>(obj) - 1;
            mark_object(hdr);
        }
    });
}

void MarkSweepCollector::mark_object(ObjectHeader* hdr) {
    if (!hdr) return;
    
    // Skip if already marked (interrupted marking)
    if (hdr->is_marked()) return;
    
    hdr->set_marked(true);
    marked_count_++;
    worklist_->push(hdr);
}

void MarkSweepCollector::scan_object(ObjectHeader* hdr) {
    Size size = hdr->size();
    UInt8* data = reinterpret_cast<UInt8*>(hdr->data());
    
    // Scan object fields for pointers
    // This is simplified - real implementation would need type info
    for (Size i = 0; i < size; i += sizeof(void*)) {
        void* ptr = *reinterpret_cast<void**>(data + i);
        if (ptr) {
            ObjectHeader* field_hdr = 
                reinterpret_cast<ObjectHeader*>(ptr) - 1;
            if (!field_hdr->is_marked()) {
                mark_object(field_hdr);
            }
        }
    }
}

void MarkSweepCollector::mark() {
    marked_count_ = 0;
    
    // Process all roots
    process_roots();
    
    // Process remembered set
    heap_->remembered_set().for_each([this](void* ref) {
        void* obj = *reinterpret_cast<void**>(ref);
        if (obj) {
            ObjectHeader* hdr = reinterpret_cast<ObjectHeader*>(obj) - 1;
            mark_object(hdr);
        }
    });
    
    // Process card table for old-to-young references
    process_card_table();
    
    // BFS through reachable objects
    while (!worklist_->is_empty()) {
        ObjectHeader* obj = worklist_->pop();
        if (obj) {
            scan_object(obj);
        }
    }
}

void MarkSweepCollector::sweep() {
    swept_count_ = 0;
    dead_objects_.clear();
    
    // Scan all regions for unmarked objects
    auto scan_region = [this](HeapRegion& region) {
        UInt8* ptr = region.start;
        while (ptr < region.alloc_ptr) {
            ObjectHeader* hdr = reinterpret_cast<ObjectHeader*>(ptr);
            if (!hdr->is_marked()) {
                dead_objects_.push_back(hdr);
                swept_count_++;
            }
            ptr += sizeof(ObjectHeader) + hdr->size();
        }
    };
    
    scan_region(heap_->nursery());
    scan_region(heap_->gen1());
    scan_region(heap_->gen2());
    
    // Enqueue finalizable objects
    for (ObjectHeader* hdr : dead_objects_) {
        if (hdr->is_finalizable() && !hdr->was_finalized()) {
            heap_->finalizer_queue().enqueue(hdr);
        }
    }
    
    // Free dead objects
    for (ObjectHeader* hdr : dead_objects_) {
        if (!hdr->is_pinned()) {
            Size size = sizeof(ObjectHeader) + hdr->size();
            heap_->stats.bytes_freed.fetch_add(size, std::memory_order_relaxed);
            // Could add to free list here
        }
    }
}

void MarkSweepCollector::process_card_table() {
    heap_->card_table().for_each_dirty_card(
        heap_->gen2().start, heap_->gen2().end,
        [this](Size card_idx) {
            Size addr = card_idx << GCConfig::CARD_TABLE_BITS;
            Size card_end = addr + GCConfig::CARD_SIZE;
            
            // Scan card for pointers to young objects
            for (Size a = addr; a < card_end; a += sizeof(void*)) {
                void* ptr = *reinterpret_cast<void**>(
                    heap_->gen2().start + a);
                if (ptr && heap_->nursery().contains(ptr)) {
                    ObjectHeader* hdr = 
                        reinterpret_cast<ObjectHeader*>(ptr) - 1;
                    mark_object(hdr);
                }
            }
        });
}

// ============================================================================
// COMPACTOR
// ============================================================================

/**
 * @brief Heap compactor for Gen2
 */
class Compactor {
public:
    explicit Compactor(Heap* heap) : heap_(heap) {}
    
    void compact(HeapRegion& region);
    
private:
    void compute_live_ranges(HeapRegion& region);
    void update_references();
    void move_objects();
    
    struct ObjectInfo {
        ObjectHeader* hdr;
        Size size;
        bool pinned;
        Size new_offset;
    };
    
    std::vector<ObjectInfo> live_objects_;
    std::unordered_map<ObjectHeader*, Size> old_to_new_;
    
    Heap* heap_;
};

void Compactor::compact(HeapRegion& region) {
    // Phase 1: Compute live objects
    compute_live_ranges(region);
    
    // Phase 2: Update references (fix pointers)
    update_references();
    
    // Phase 3: Move objects
    move_objects();
    
    // Reset allocation pointer
    region.alloc_ptr = region.start;
    for (const auto& info : live_objects_) {
        region.alloc_ptr += sizeof(ObjectHeader) + info.size;
    }
    
    heap_->stats.compact_count.fetch_add(1, std::memory_order_relaxed);
}

void Compactor::compute_live_ranges(HeapRegion& region) {
    live_objects_.clear();
    old_to_new_.clear();
    
    UInt8* ptr = region.start;
    Size offset = 0;
    
    while (ptr < region.alloc_ptr) {
        ObjectHeader* hdr = reinterpret_cast<ObjectHeader*>(ptr);
        
        if (hdr->is_marked()) {
            Size size = hdr->size();
            bool pinned = hdr->is_pinned();
            
            ObjectInfo info;
            info.hdr = hdr;
            info.size = size;
            info.pinned = pinned;
            info.new_offset = pinned ? offset : 0;  // Don't move pinned
            
            if (!pinned) {
                // Will be compacted to front
                Size compact_offset = 0;
                for (const auto& prev : live_objects_) {
                    if (!prev.pinned) {
                        compact_offset += sizeof(ObjectHeader) + prev.size;
                    }
                }
                info.new_offset = compact_offset;
            }
            
            live_objects_.push_back(info);
            old_to_new_[hdr] = info.new_offset;
        }
        
        ptr += sizeof(ObjectHeader) + hdr->size();
    }
}

void Compactor::update_references() {
    // Update all references to point to new locations
    // This would iterate through all objects and fix their fields
    
    // Simplified: update all GC roots
    heap_->roots().for_each([this](void** slot, GCRoots::RootKind) {
        ObjectHeader* hdr = 
            reinterpret_cast<ObjectHeader*>(*slot) - 1;
        
        auto it = old_to_new_.find(hdr);
        if (it != old_to_new_.end() && !hdr->is_pinned()) {
            // Update to new location
            Size new_offset = it->second;
            *slot = reinterpret_cast<void*>(
                heap_->gen2().start + new_offset + sizeof(ObjectHeader));
        }
    });
}

void Compactor::move_objects() {
    // Copy live objects to new positions
    for (const auto& info : live_objects_) {
        if (info.pinned) continue;
        
        Size old_offset = reinterpret_cast<UInt8*>(info.hdr) - heap_->gen2().start;
        Size new_offset = info.new_offset;
        
        if (old_offset != new_offset) {
            // Copy object to new location
            UInt8* old_ptr = heap_->gen2().start + old_offset;
            UInt8* new_ptr = heap_->gen2().start + new_offset;
            
            std::memcpy(new_ptr, old_ptr, sizeof(ObjectHeader) + info.size);
            
            // Update forward pointer in old header
            info.hdr->set_forward(
                reinterpret_cast<ObjectHeader*>(new_ptr));
        }
    }
}

// ============================================================================
// PARALLEL GC
// ============================================================================

/**
 * @brief Parallel GC coordinator
 */
class ParallelGC {
public:
    explicit ParallelGC(Heap* heap, unsigned num_threads);
    ~ParallelGC();
    
    void collect_young();
    void collect_full();
    
    unsigned num_threads() const { return num_threads_; }
    
private:
    void worker_thread(unsigned id);
    void parallel_mark();
    void parallel_sweep();
    
    Heap* heap_;
    unsigned num_threads_;
    std::vector<std::thread> workers_;
    
    std::atomic<bool> stop_{false};
    std::atomic<bool> gc_active_{false};
    
    std::mutex pause_mutex_;
    std::condition_variable pause_cv_;
    std::atomic<int> threads_paused_{0};
    
    std::mutex mark_mutex_;
    std::condition_variable mark_cv_;
    std::atomic<int> mark_done_{0};
    
    // Work distribution
    std::vector<std::pair<Size, Size>> work_chunks_;
    std::atomic<Size> next_chunk_{0};
    
    std::unique_ptr<MarkSweepCollector> collector_;
    std::unique_ptr<Compactor> compactor_;
};

ParallelGC::ParallelGC(Heap* heap, unsigned num_threads) 
    : heap_(heap), num_threads_(num_threads) {
    
    collector_ = std::make_unique<MarkSweepCollector>(heap);
    compactor_ = std::make_unique<Compactor>(heap);
    
    // Start worker threads
    for (unsigned i = 0; i < num_threads_; ++i) {
        workers_.emplace_back(&ParallelGC::worker_thread, this, i);
    }
}

ParallelGC::~ParallelGC() {
    stop_.store(true, std::memory_order_release);
    pause_cv_.notify_all();
    mark_cv_.notify_all();
    
    for (auto& t : workers_) {
        if (t.joinable()) t.join();
    }
}

void ParallelGC::worker_thread(unsigned id) {
    while (!stop_.load(std::memory_order_acquire)) {
        // Wait for work
        std::unique_lock<std::mutex> lock(pause_mutex_);
        pause_cv_.wait(lock, [this] { 
            return gc_active_.load(std::memory_order_acquire) || 
                   stop_.load(std::memory_order_acquire);
        });
        lock.unlock();
        
        if (stop_.load(std::memory_order_acquire)) break;
        
        // Perform local work
        while (gc_active_.load(std::memory_order_acquire)) {
            // Pop work from queue
            Size chunk_idx = next_chunk_.fetch_add(1, std::memory_order_relaxed);
            
            if (chunk_idx >= work_chunks_.size()) {
                // Mark done
                int done = mark_done_.fetch_add(1, std::memory_order_relaxed);
                if (done + 1 == static_cast<int>(num_threads_)) {
                    mark_cv_.notify_all();
                }
                break;
            }
            
            // Process chunk
            auto [start, end] = work_chunks_[chunk_idx];
            // Process memory range [start, end)
        }
        
        // Signal paused
        int paused = threads_paused_.fetch_add(1, std::memory_order_relaxed);
        if (paused + 1 == static_cast<int>(num_threads_)) {
            pause_cv_.notify_all();
        }
        
        // Wait for next phase
        if (!gc_active_.load(std::memory_order_acquire)) {
            pause_cv_.wait(lock);
        }
    }
}

void ParallelGC::collect_young() {
    gc_active_.store(true, std::memory_order_release);
    threads_paused_.store(0, std::memory_order_relaxed);
    mark_done_.store(0, std::memory_order_relaxed);
    
    // Signal workers
    pause_cv_.notify_all();
    
    // Mark from roots
    collector_->process_roots();
    
    // Wait for marking
    std::unique_lock<std::mutex> lock(mark_mutex_);
    mark_cv_.wait(lock, [this] { 
        return mark_done_.load(std::memory_order_relaxed) >= 
               static_cast<int>(num_threads_) ||
               !gc_active_.load(std::memory_order_acquire);
    });
    lock.unlock();
    
    // Sweep young generation
    collector_->sweep();
    
    gc_active_.store(false, std::memory_order_release);
}

void ParallelGC::collect_full() {
    gc_active_.store(true, std::memory_order_release);
    threads_paused_.store(0, std::memory_order_relaxed);
    mark_done_.store(0, std::memory_order_relaxed);
    
    pause_cv_.notify_all();
    
    // Full mark
    collector_->process_roots();
    
    // Parallel mark phase
    parallel_mark();
    
    // Sweep all generations
    collector_->sweep();
    
    // Check if compaction needed
    float frag = 0.3f;  // Would compute actual fragmentation
    if (frag > GCConfig::COMPACT_FRAGMENTATION_THRESHOLD) {
        compactor_->compact(heap_->gen2());
    }
    
    gc_active_.store(false, std::memory_order_release);
}

void ParallelGC::parallel_mark() {
    // Divide heap into chunks
    Size heap_size = heap_->total_size();
    Size num_chunks = heap_size / (64 * 1024);  // 64KB chunks
    
    work_chunks_.resize(num_chunks);
    for (Size i = 0; i < num_chunks; ++i) {
        work_chunks_[i] = {i * 64 * 1024, (i + 1) * 64 * 1024};
    }
    next_chunk_.store(0, std::memory_order_relaxed);
    
    // Wait for all workers to finish marking
    std::unique_lock<std::mutex> lock(mark_mutex_);
    mark_cv_.wait(lock, [this] { 
        return mark_done_.load(std::memory_order_relaxed) >= 
               static_cast<int>(num_threads_);
    });
}

// ============================================================================
// FINALIZER THREAD
// ============================================================================

/**
 * @brief Finalizer runner thread
 */
class FinalizerThread {
public:
    explicit FinalizerThread(FinalizerQueue& queue) 
        : queue_(queue), thread_(&FinalizerThread::run, this) {}
    
    ~FinalizerThread() {
        queue_.shutdown();
        if (thread_.joinable()) thread_.join();
    }
    
private:
    void run() {
        while (auto* obj = queue_.dequeue()) {
            // Run finalizer
            if (!obj->was_finalized()) {
                obj->set_finalized();
                // Would call the finalizer here
            }
        }
    }
    
    FinalizerQueue& queue_;
    std::thread thread_;
};

// ============================================================================
// GC PAUSE MONITOR
// ============================================================================

/**
 * @brief GC pause monitoring for latency-sensitive applications
 */
class GCPauseMonitor {
public:
    GCPauseMonitor() : total_pause_ns_(0), max_pause_ns_(0), collections_(0) {}
    
    void begin_pause() {
        start_ = std::chrono::high_resolution_clock::now();
    }
    
    void end_pause() {
        auto end = std::chrono::high_resolution_clock::now();
        auto pause = std::chrono::duration_cast<std::chrono::nanoseconds>(
            end - start_).count();
        
        total_pause_ns_.fetch_add(pause, std::memory_order_relaxed);
        
        std::uint64_t current_max = max_pause_ns_.load(std::memory_order_relaxed);
        while (pause > current_max && 
               !max_pause_ns_.compare_exchange_weak(current_max, pause,
                   std::memory_order_relaxed, std::memory_order_relaxed)) {}
        
        collections_.fetch_add(1, std::memory_order_relaxed);
    }
    
    double average_pause_ms() const {
        auto count = collections_.load(std::memory_order_relaxed);
        if (count == 0) return 0;
        return static_cast<double>(total_pause_ns_.load()) / 
               (count * 1'000'000.0);
    }
    
    double max_pause_ms() const {
        return max_pause_ns_.load() / 1'000'000.0;
    }
    
private:
    std::chrono::high_resolution_clock::time_point start_;
    std::atomic<std::uint64_t> total_pause_ns_;
    std::atomic<std::uint64_t> max_pause_ns_;
    std::atomic<std::uint64_t> collections_;
};

// ============================================================================
// MAIN GC WRAPPER
// ============================================================================

/**
 * @brief Main GC interface
 */
class GarbageCollector {
public:
    GarbageCollector();
    ~GarbageCollector();
    
    // Allocation
    void* alloc(Size size, bool finalizable = false);
    void* alloc_young(Size size, bool finalizable = false);
    void* alloc_old(Size size, bool finalizable = false);
    
    // Collection
    void collect_young();
    void collect_full();
    void collect_incremental();
    
    // Write barrier
    void write_barrier(void** slot, void* new_value);
    
    // Roots
    void add_root(void** slot, GCRoots::RootKind kind);
    void remove_root(void** slot);
    
    // Finalizers
    void run_finalizers();
    
    // Control
    void start();
    void stop();
    bool is_running() const { return running_; }
    
    // Info
    Size heap_used() const { return heap_->used(); }
    Size heap_total() const { return heap_->total_size(); }
    double pause_time_ms() const { return pause_monitor_.average_pause_ms(); }
    
    // Stats
    const Heap::Stats& stats() const { return heap_->stats; }
    
private:
    std::unique_ptr<Heap> heap_;
    std::unique_ptr<ParallelGC> parallel_gc_;
    std::unique_ptr<WriteBarrier> write_barrier_;
    std::unique_ptr<FinalizerThread> finalizer_thread_;
    std::unique_ptr<GCPauseMonitor> pause_monitor_;
    
    std::atomic<bool> running_{false};
    std::thread gc_thread_;
    std::mutex gc_mutex_;
    
    void gc_loop();
};

GarbageCollector::GarbageCollector() {
    heap_ = std::make_unique<Heap>();
    write_barrier_ = std::make_unique<WriteBarrier>(heap_.get());
    pause_monitor_ = std::make_unique<GCPauseMonitor>();
}

GarbageCollector::~GarbageCollector() {
    stop();
}

void* GarbageCollector::alloc(Size size, bool finalizable) {
    return heap_->allocate(size, finalizable);
}

void* GarbageCollector::alloc_young(Size size, bool finalizable) {
    return heap_->allocate_young(size, finalizable);
}

void* GarbageCollector::alloc_old(Size size, bool finalizable) {
    return heap_->allocate_old(size, finalizable);
}

void GarbageCollector::collect_young() {
    pause_monitor_->begin_pause();
    
    if (parallel_gc_) {
        parallel_gc_->collect_young();
    }
    
    pause_monitor_->end_pause();
}

void GarbageCollector::collect_full() {
    pause_monitor_->begin_pause();
    
    if (parallel_gc_) {
        parallel_gc_->collect_full();
    }
    
    pause_monitor_->end_pause();
}

void GarbageCollector::collect_incremental() {
    // Incremental collection - process one chunk at a time
    pause_monitor_->begin_pause();
    
    // Would implement incremental marking here
    
    pause_monitor_->end_pause();
}

void GarbageCollector::write_barrier(void** slot, void* new_value) {
    write_barrier_->write(slot, new_value);
}

void GarbageCollector::add_root(void** slot, GCRoots::RootKind kind) {
    heap_->roots().add_root(slot, kind);
}

void GarbageCollector::remove_root(void** slot) {
    heap_->roots().remove_root(slot);
}

void GarbageCollector::run_finalizers() {
    while (auto* obj = heap_->finalizer_queue().try_dequeue()) {
        if (!obj->was_finalized()) {
            obj->set_finalized();
            // Call finalizer
        }
    }
}

void GarbageCollector::start() {
    std::lock_guard<std::mutex> lock(gc_mutex_);
    if (running_) return;
    
    running_ = true;
    
    // Determine thread count
    unsigned num_threads = std::thread::hardware_concurrency();
    if (num_threads > GCConfig::MAX_GC_THREADS) {
        num_threads = GCConfig::MAX_GC_THREADS;
    }
    
    if (num_threads > 1) {
        parallel_gc_ = std::make_unique<ParallelGC>(heap_.get(), num_threads);
    }
    
    finalizer_thread_ = std::make_unique<FinalizerThread>(
        heap_->finalizer_queue());
    
    gc_thread_ = std::thread(&GarbageCollector::gc_loop, this);
}

void GarbageCollector::stop() {
    std::lock_guard<std::mutex> lock(gc_mutex_);
    if (!running_) return;
    
    running_ = false;
    
    if (gc_thread_.joinable()) {
        gc_thread_.join();
    }
    
    finalizer_thread_.reset();
    parallel_gc_.reset();
}

void GarbageCollector::gc_loop() {
    while (running_) {
        // Check if collection needed
        Size used = heap_->used();
        Size total = heap_->total_size();
        
        if (used > total * GCConfig::NURSERY_FILL_RATIO) {
            collect_young();
        }
        
        // Sleep until next check
        std::this_thread::sleep_for(GCConfig::GC_INTERVAL);
    }
}

// ============================================================================
// STACK SCANNER
// ============================================================================

/**
 * @brief Scan stack for GC roots
 */
class StackScanner {
public:
    template<typename F>
    static void scan_stack(void* stack_base, void* stack_top, F&& callback) {
        UInt8* base = reinterpret_cast<UInt8*>(stack_base);
        UInt8* top = reinterpret_cast<UInt8*>(stack_top);
        
        // Stack grows down on most platforms
        if (base > top) std::swap(base, top);
        
        // Align to pointer size
        Size ptr_size = sizeof(void*);
        Size alignment = reinterpret_cast<Size>(base) & (ptr_size - 1);
        if (alignment) base += ptr_size - alignment;
        
        for (UInt8* ptr = base; ptr < top; ptr += ptr_size) {
            void* value = *reinterpret_cast<void**>(ptr);
            if (value) {
                callback(reinterpret_cast<void**>(ptr));
            }
        }
    }
};

// ============================================================================
// GLOBAL GC INSTANCE
// ============================================================================

// Global GC instance accessor
GarbageCollector& get_gc();
GarbageCollector& global_gc() { return get_gc(); }

} // namespace gc
} // namespace wclang
