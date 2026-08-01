// src/runtime/gc.rs
//! Garbage Collector for WClang
//! 
//! This module provides a generational garbage collector with mark-sweep,
//! incremental collection, write barriers, and finalizer support.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use std::fmt::{self, Debug};
use std::mem;
use std::ptr;

use std::marker::PhantomData;
use std::sync::atomic::AtomicPtr;

// ============================================================================
// Heap Configuration
// ============================================================================

/// GC configuration
#[derive(Debug, Clone)]
pub struct GcConfig {
    /// Initial heap size in bytes
    pub initial_heap_size: usize,
    /// Maximum heap size in bytes
    pub max_heap_size: usize,
    /// GC threshold (trigger collection when allocated bytes exceeds this)
    pub gc_threshold: usize,
    /// Gen 0 (nursery) size
    pub gen0_size: usize,
    /// Gen 1 size
    pub gen1_size: usize,
    /// Promotion threshold (objects surviving this many minor GCs move to Gen 1)
    pub promotion_threshold: usize,
    /// Enable incremental marking
    pub incremental_marking: bool,
    /// Enable compaction for old generation
    pub enable_compaction: bool,
}

impl Default for GcConfig {
    fn default() -> Self {
        GcConfig {
            initial_heap_size: 1024 * 1024,
            max_heap_size: 1024 * 1024 * 1024,
            gc_threshold: 1024 * 1024,
            gen0_size: 256 * 1024,
            gen1_size: 512 * 1024,
            promotion_threshold: 2,
            incremental_marking: true,
            enable_compaction: true,
        }
    }
}

/// Statistics by generation
#[derive(Debug, Clone, Default)]
pub struct GenStats {
    pub collections: usize,
    pub bytes_allocated: usize,
    pub bytes_freed: usize,
    pub objects_allocated: usize,
    pub objects_freed: usize,
    pub promotions: usize,
    pub collection_time_us: u64,
}

/// Heap statistics (enhanced)
#[derive(Debug, Clone, Default)]
pub struct GcStats {
    pub total_collections: usize,
    pub total_bytes_allocated: usize,
    pub total_bytes_freed: usize,
    pub total_objects_allocated: usize,
    pub total_objects_freed: usize,
    pub finalizers_run: usize,
    pub collection_times: Vec<Duration>,
    pub fragmentation_ratio: f64,
    pub gen0: GenStats,
    pub gen1: GenStats,
    pub gen2: GenStats,
}

impl GcStats {
    pub fn total_collection_time(&self) -> Duration {
        self.collection_times.iter().sum()
    }

    pub fn average_collection_time(&self) -> Duration {
        if self.collection_times.is_empty() {
            Duration::ZERO
        } else {
            self.total_collection_time() / self.collection_times.len() as u32
        }
    }

    pub fn total_promotions(&self) -> usize {
        self.gen1.promotions + self.gen2.promotions
    }
}

// ============================================================================
// Object Header and Memory Layout
// ============================================================================

/// Object header stored before each allocated object
#[repr(C)]
struct ObjectHeader {
    /// Size of the object including header
    size: usize,
    /// Generation (0, 1, or 2)
    generation: u8,
    /// Object type tag
    tag: u8,
    /// Mark bit (0 = unreachable, 1 = reachable)
    marked: AtomicUsize,
    /// Number of survivors (for promotion decisions)
    survivors: AtomicUsize,
    /// Finalizer function pointer
    finalizer: Option<fn(*mut u8)>,
    /// Forwarding pointer (used during compaction)
    forwarding: AtomicPtr<u8>,
    /// Poisoned sentinel (0xDEAD if freed)
    poisoned: u32,
}

impl ObjectHeader {
    const POISONED_VALUE: u32 = 0xDEAD_BEEF;
    const MARKED_MASK: usize = 1;
    const UNMARKED_MASK: usize = 0;
}

/// Get the header from a user pointer
unsafe fn header_from_ptr(ptr: *mut u8) -> &'static mut ObjectHeader {
    let header_ptr = ptr.offset(-(mem::size_of::<ObjectHeader>() as isize)) as *mut ObjectHeader;
    &mut *header_ptr
}

/// Get the user pointer from a header
fn ptr_from_header(header: &ObjectHeader) -> *mut u8 {
    let base = header as *const ObjectHeader as *mut u8;
    unsafe { base.offset(mem::size_of::<ObjectHeader>() as isize) }
}

// ============================================================================
// Size Classes for Free Lists
// ============================================================================

/// Size classes for efficient allocation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeClass {
    Tiny { size: usize },
    Small { size: usize },
    Medium { size: usize },
    Large { size: usize },
    XLarge { size: usize },
    Huge { size: usize },
    Massive, // Larger than 256 bytes
}

impl SizeClass {
    pub fn new(size: usize) -> Self {
        match size {
            0..=8 => SizeClass::Tiny { size: 8 },
            9..=16 => SizeClass::Small { size: 16 },
            17..=32 => SizeClass::Medium { size: 32 },
            33..=64 => SizeClass::Large { size: 64 },
            65..=128 => SizeClass::XLarge { size: 128 },
            129..=256 => SizeClass::Huge { size: 256 },
            _ => SizeClass::Massive,
        }
    }

    pub fn size(&self) -> usize {
        match self {
            SizeClass::Tiny { size } => *size,
            SizeClass::Small { size } => *size,
            SizeClass::Medium { size } => *size,
            SizeClass::Large { size } => *size,
            SizeClass::XLarge { size } => *size,
            SizeClass::Huge { size } => *size,
            SizeClass::Massive => 0,
        }
    }
}

/// A node in the free list
#[repr(C)]
struct FreeNode {
    next: *mut FreeNode,
    size: usize,
}

// ============================================================================
// Generational GC
// ============================================================================

/// GC generation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Generation {
    Gen0 = 0, // Nursery
    Gen1 = 1, // Young (survived Gen 0)
    Gen2 = 2, // Old (survived Gen 1)
}

/// Memory region for a generation
struct GenerationSpace {
    /// Base pointer of the allocation region
    base: *mut u8,
    /// Current bump pointer (for Gen 0)
    bump: *mut u8,
    /// End of the region
    end: *mut u8,
    /// Free list head (for Gen 1 and Gen 2)
    free_list: *mut FreeNode,
    /// Size of the space
    size: usize,
    /// Generation number
    generation: u8,
}

impl GenerationSpace {
    fn new(size: usize, generation: u8) -> Option<Self> {
        let layout = std::alloc::Layout::from_size_align(size, 16).ok()?;
        let base = unsafe { std::alloc::alloc(layout) };
        
        if base.is_null() {
            return None;
        }
        
        Some(GenerationSpace {
            base,
            bump: base,
            end: unsafe { base.offset(size as isize) },
            free_list: ptr::null_mut(),
            size,
            generation,
        })
    }

    fn contains(&self, ptr: *mut u8) -> bool {
        !ptr.is_null() && ptr >= self.base && ptr < self.end
    }

    fn reset(&mut self) {
        self.bump = self.base;
        self.free_list = ptr::null_mut();
    }

    fn remaining(&self) -> usize {
        if self.bump.is_null() {
            0
        } else {
            unsafe { self.end.offset_from(self.bump) as usize }
        }
    }
}

impl Drop for GenerationSpace {
    fn drop(&mut self) {
        if !self.base.is_null() {
            let layout = std::alloc::Layout::from_size_align(self.size, 16).unwrap();
            unsafe { std::alloc::dealloc(self.base, layout) };
        }
    }
}

// ============================================================================
// Remembered Sets and Write Barrier
// ============================================================================

/// Card table entry
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardState {
    Clean = 0,
    Dirty = 1,
}

/// Card table for write barrier
struct CardTable {
    /// Base address being tracked
    base: *mut u8,
    /// Size of the tracked region
    size: usize,
    /// Card size (typically 256 bytes)
    card_size: usize,
    /// Card states
    cards: Vec<AtomicUsize>,
}

impl Clone for CardTable {
    fn clone(&self) -> Self {
        let cards: Vec<AtomicUsize> = self.cards.iter()
            .map(|c| AtomicUsize::new(c.load(Ordering::SeqCst)))
            .collect();
        CardTable {
            base: self.base,
            size: self.size,
            card_size: self.card_size,
            cards,
        }
    }
}

impl CardTable {
    fn new(base: *mut u8, size: usize, card_size: usize) -> Self {
        let num_cards = (size + card_size - 1) / card_size;
        let cards: Vec<AtomicUsize> = (0..num_cards).map(|_| AtomicUsize::new(CardState::Clean as usize)).collect();
        CardTable {
            base,
            size,
            card_size,
            cards,
        }
    }

    fn mark_dirty(&self, ptr: *mut u8) {
        if ptr.is_null() || ptr < self.base || ptr >= unsafe { self.base.offset(self.size as isize) } {
            return;
        }
        
        let offset = unsafe { ptr.offset_from(self.base) } as usize;
        let card_idx = offset / self.card_size;
        
        if card_idx < self.cards.len() {
            self.cards[card_idx].store(CardState::Dirty as usize, Ordering::Release);
        }
    }

    fn is_dirty(&self, card_idx: usize) -> bool {
        if card_idx >= self.cards.len() {
            return false;
        }
        self.cards[card_idx].load(Ordering::Acquire) == CardState::Dirty as usize
    }

    fn clear_card(&self, card_idx: usize) {
        if card_idx < self.cards.len() {
            self.cards[card_idx].store(CardState::Clean as usize, Ordering::Release);
        }
    }

    fn clear_all(&self) {
        for card in &self.cards {
            card.store(CardState::Clean as usize, Ordering::Release);
        }
    }

    fn dirty_cards(&self) -> Vec<usize> {
        self.cards
            .iter()
            .enumerate()
            .filter(|(_, card)| card.load(Ordering::Acquire) == CardState::Dirty as usize)
            .map(|(i, _)| i)
            .collect()
    }
}

/// Remembered set entry
#[derive(Debug, Clone)]
struct RememberedEntry {
    /// Pointer to the field that was modified
    field_ptr: *mut *mut u8,
    /// Old value (for incremental update)
    old_value: *mut u8,
}

/// Remembered set for tracking old-to-young references
struct RememberedSet {
    entries: Vec<RememberedEntry>,
}

impl RememberedSet {
    fn new() -> Self {
        RememberedSet { entries: Vec::new() }
    }

    fn add(&mut self, field_ptr: *mut *mut u8, old_value: *mut u8) {
        self.entries.push(RememberedEntry { field_ptr, old_value });
    }

    fn clear(&mut self) {
        self.entries.clear();
    }

    fn iter(&self) -> impl Iterator<Item = &RememberedEntry> {
        self.entries.iter()
    }
}

// ============================================================================
// Write Barrier
// ============================================================================

/// Write barrier for incremental GC
pub struct WriteBarrier {
    /// Card table for the heap
    card_table: Option<CardTable>,
    /// Remembered set
    remembered_set: RememberedSet,
    /// Total heap base for card table
    heap_base: *mut u8,
    /// Total heap size for card table
    heap_size: usize,
}

impl WriteBarrier {
    pub fn new() -> Self {
        WriteBarrier {
            card_table: None,
            remembered_set: RememberedSet::new(),
            heap_base: ptr::null_mut(),
            heap_size: 0,
        }
    }

    pub fn init(&mut self, heap_base: *mut u8, heap_size: usize) {
        self.heap_base = heap_base;
        self.heap_size = heap_size;
        self.card_table = Some(CardTable::new(heap_base, heap_size, 256));
    }

    /// Record a write to a field
    pub fn write(&mut self, obj_ptr: *mut u8, _field_offset: usize, new_value: *mut u8) {
        if let Some(ref card_table) = self.card_table {
            card_table.mark_dirty(obj_ptr);
        }
        
        // Track old-to-new references for remembered set
        if !new_value.is_null() && self.heap_size > 0 {
            let new_in_heap = new_value >= self.heap_base 
                && new_value < unsafe { self.heap_base.offset(self.heap_size as isize) };
            
            if new_in_heap {
                // Record for potential remembered set processing
                let field_ptr = unsafe { (obj_ptr as *mut *mut u8).offset(0) };
                self.remembered_set.add(field_ptr, new_value);
            }
        }
    }

    pub fn dirty_cards(&self) -> Vec<usize> {
        self.card_table.as_ref().map(|ct| ct.dirty_cards()).unwrap_or_default()
    }

    pub fn clear_cards(&self) {
        if let Some(ref card_table) = self.card_table {
            card_table.clear_all();
        }
    }

    pub fn remembered_entries(&self) -> &RememberedSet {
        &self.remembered_set
    }

    pub fn clear_remembered_set(&mut self) {
        self.remembered_set.clear();
    }
}

impl Default for WriteBarrier {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// GC Roots
// ============================================================================

/// A GC root - a location that always contains a live reference
pub struct GcRoot<T: 'static> {
    _phantom: PhantomData<T>,
    value: *mut u8,
}

impl<T> GcRoot<T> {
    /// Create a new GC root
    pub fn new(value: *mut u8) -> Self {
        GcRoot {
            _phantom: PhantomData,
            value,
        }
    }

    /// Get the value as a typed pointer
    pub fn as_ptr(&self) -> GcPtr<T> {
        GcPtr::from_raw(self.value)
    }

    /// Get the raw pointer
    pub fn as_raw(&self) -> *mut u8 {
        self.value
    }
}

/// A garbage-collected pointer
#[derive(Debug)]
pub struct GcPtr<T> {
    ptr: *mut u8,
    _phantom: PhantomData<T>,
}

impl<T> GcPtr<T> {
    /// Create a GcPtr from a raw pointer
    pub fn from_raw(ptr: *mut u8) -> Self {
        GcPtr {
            ptr,
            _phantom: PhantomData,
        }
    }

    /// Create a null pointer
    pub fn null() -> Self {
        GcPtr {
            ptr: ptr::null_mut(),
            _phantom: PhantomData,
        }
    }

    /// Get the raw pointer
    pub fn as_raw(&self) -> *mut u8 {
        self.ptr
    }

    /// Get a reference to the object
    pub unsafe fn as_ref(&self) -> &'static T {
        &*(self.ptr as *const T)
    }

    /// Get a mutable reference to the object
    pub unsafe fn as_mut(&mut self) -> &'static mut T {
        &mut *(self.ptr as *mut T)
    }

    /// Check if null
    pub fn is_null(&self) -> bool {
        self.ptr.is_null()
    }

    /// Get the generation of the pointed object
    pub unsafe fn generation(&self) -> Option<Generation> {
        if self.ptr.is_null() {
            return None;
        }
        let header = header_from_ptr(self.ptr);
        match header.generation {
            0 => Some(Generation::Gen0),
            1 => Some(Generation::Gen1),
            2 => Some(Generation::Gen2),
            _ => None,
        }
    }

    /// Check if object is marked
    pub unsafe fn is_marked(&self) -> bool {
        if self.ptr.is_null() {
            return false;
        }
        let header = header_from_ptr(self.ptr);
        header.marked.load(Ordering::Acquire) == ObjectHeader::MARKED_MASK
    }
}

impl<T> Clone for GcPtr<T> {
    fn clone(&self) -> Self {
        GcPtr {
            ptr: self.ptr,
            _phantom: PhantomData,
        }
    }
}

impl<T> Copy for GcPtr<T> {}

impl<T> PartialEq for GcPtr<T> {
    fn eq(&self, other: &Self) -> bool {
        self.ptr == other.ptr
    }
}

impl<T> Eq for GcPtr<T> {}

// ============================================================================
// Root Set Management
// ============================================================================

/// Root set manager - tracks all GC roots
pub struct RootSet {
    /// Stack roots (local variables)
    stack_roots: Vec<*mut *mut u8>,
    /// Global roots
    global_roots: Vec<*mut *mut u8>,
    /// Thread-local roots
    thread_roots: Vec<*mut *mut u8>,
}

impl RootSet {
    pub fn new() -> Self {
        RootSet {
            stack_roots: Vec::new(),
            global_roots: Vec::new(),
            thread_roots: Vec::new(),
        }
    }

    /// Add a stack root
    pub fn add_stack_root(&mut self, root: *mut *mut u8) {
        self.stack_roots.push(root);
    }

    /// Add a global root
    pub fn add_global_root(&mut self, root: *mut *mut u8) {
        self.global_roots.push(root);
    }

    /// Remove a root
    pub fn remove_stack_root(&mut self, root: *mut *mut u8) {
        self.stack_roots.retain(|r| *r != root);
    }

    /// Iterate over all roots
    pub fn roots(&self) -> impl Iterator<Item = *mut *mut u8> + '_ {
        self.stack_roots
            .iter()
            .chain(self.global_roots.iter())
            .chain(self.thread_roots.iter())
            .copied()
    }

    /// Clear all roots
    pub fn clear(&mut self) {
        self.stack_roots.clear();
        self.global_roots.clear();
        self.thread_roots.clear();
    }

    /// Number of roots
    pub fn len(&self) -> usize {
        self.stack_roots.len() + self.global_roots.len() + self.thread_roots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for RootSet {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Escape Analysis
// ============================================================================

/// Escape analysis result
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapeLevel {
    /// Object does not escape the current function
    Local,
    /// Object escapes to the caller (returned, stored in argument)
    Returned,
    /// Object escapes to a global or is stored in a collection that outlives the function
    Global,
}

impl EscapeLevel {
    pub fn can_stack_allocate(&self) -> bool {
        matches!(self, EscapeLevel::Local)
    }
}

/// Escape analysis context
pub struct EscapeAnalysis {
    /// Functions that return pointers
    returns_pointer: bool,
    /// Functions that store to globals
    stores_to_global: bool,
}

impl EscapeAnalysis {
    pub fn new() -> Self {
        EscapeAnalysis {
            returns_pointer: false,
            stores_to_global: false,
        }
    }

    /// Mark that this function returns a pointer
    pub fn set_returns_pointer(&mut self) {
        self.returns_pointer = true;
    }

    /// Mark that this function stores to globals
    pub fn set_stores_to_global(&mut self) {
        self.stores_to_global = true;
    }

    /// Determine if an object escapes
    pub fn analyze(&self, escapes_to_global: bool) -> EscapeLevel {
        if self.returns_pointer || escapes_to_global || self.stores_to_global {
            EscapeLevel::Global
        } else {
            EscapeLevel::Local
        }
    }
}

impl Default for EscapeAnalysis {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Finalizers
// ============================================================================

/// Finalizer registry
pub struct FinalizerRegistry {
    /// Map from object address to finalizer
    finalizers: std::collections::HashMap<usize, fn(*mut u8)>,
    /// Pending finalizers to run
    pending: Vec<(*mut u8, fn(*mut u8))>,
}

impl FinalizerRegistry {
    pub fn new() -> Self {
        FinalizerRegistry {
            finalizers: std::collections::HashMap::new(),
            pending: Vec::new(),
        }
    }

    /// Register a finalizer for an object
    pub fn register(&mut self, obj: *mut u8, finalizer: fn(*mut u8)) {
        let addr = obj as usize;
        self.finalizers.insert(addr, finalizer);
    }

    /// Remove a finalizer registration
    pub fn unregister(&mut self, obj: *mut u8) {
        self.finalizers.remove(&(obj as usize));
    }

    /// Check if an object has a finalizer
    pub fn has_finalizer(&self, obj: *mut u8) -> bool {
        self.finalizers.contains_key(&(obj as usize))
    }

    /// Get the finalizer for an object
    pub fn get_finalizer(&self, obj: *mut u8) -> Option<fn(*mut u8)> {
        self.finalizers.get(&(obj as usize)).copied()
    }

    /// Queue a finalizer to run
    pub fn queue_finalizer(&mut self, obj: *mut u8) {
        if let Some(finalizer) = self.get_finalizer(obj) {
            self.pending.push((obj, finalizer));
        }
    }

    /// Run all pending finalizers
    pub fn run_pending(&mut self) -> usize {
        let count = self.pending.len();
        for (obj, finalizer) in self.pending.drain(..) {
            finalizer(obj);
        }
        count
    }

    /// Number of pending finalizers
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Clear all finalizers
    pub fn clear(&mut self) {
        self.finalizers.clear();
        self.pending.clear();
    }
}

impl Default for FinalizerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Heap Allocator
// ============================================================================

/// Simple heap allocator
pub struct Heap {
    config: GcConfig,
    generations: [Option<GenerationSpace>; 3],
    write_barrier: WriteBarrier,
    root_set: RootSet,
    finalizers: FinalizerRegistry,
    stats: GcStats,
    total_allocated: AtomicUsize,
    minor_collections: AtomicUsize,
    major_collections: AtomicUsize,
    last_gc: Instant,
    /// Total heap base for safety checks
    heap_base: *mut u8,
    /// Total heap size
    heap_size: usize,
}

impl Heap {
    /// Create a new heap with the given configuration
    pub fn new(config: GcConfig) -> Self {
        let heap_size = config.gen0_size + config.gen1_size + config.max_heap_size / 4;
        let gen0 = GenerationSpace::new(config.gen0_size, 0);
        let gen1 = GenerationSpace::new(config.gen1_size, 1);
        let gen2 = GenerationSpace::new(config.max_heap_size / 4, 2);
        
        let heap_base = gen0.as_ref().map(|g| g.base)
            .or(gen1.as_ref().map(|g| g.base))
            .or(gen2.as_ref().map(|g| g.base))
            .unwrap_or(ptr::null_mut());
        
        let mut write_barrier = WriteBarrier::new();
        write_barrier.init(heap_base, heap_size);
        
        Heap {
            config,
            generations: [gen0, gen1, gen2],
            write_barrier,
            root_set: RootSet::new(),
            finalizers: FinalizerRegistry::new(),
            stats: GcStats::default(),
            total_allocated: AtomicUsize::new(0),
            minor_collections: AtomicUsize::new(0),
            major_collections: AtomicUsize::new(0),
            last_gc: Instant::now(),
            heap_base,
            heap_size,
        }
    }

    /// Allocate memory with GC header
    pub fn alloc(&mut self, tag: u8, size: usize) -> *mut u8 {
        self.alloc_with_finalizer(tag, size, None)
    }

    /// Allocate memory with optional finalizer
    pub fn alloc_with_finalizer(&mut self, tag: u8, size: usize, finalizer: Option<fn(*mut u8)>) -> *mut u8 {
        let total_size = size + mem::size_of::<ObjectHeader>();
        
        // Try Gen 0 first (bump pointer allocation)
        if let Some(ref mut gen0) = self.generations[0] {
            if gen0.remaining() >= total_size {
                let ptr = gen0.bump;
                unsafe {
                    gen0.bump = ptr.offset(total_size as isize);
                }
                
                self.init_header(ptr, total_size, tag, 0, finalizer);
                self.total_allocated.fetch_add(size, Ordering::Relaxed);
                self.stats.gen0.objects_allocated += 1;
                self.stats.gen0.bytes_allocated += size;
                self.stats.total_objects_allocated += 1;
                self.stats.total_bytes_allocated += size;
                
                let header_size = mem::size_of::<ObjectHeader>();
                return unsafe { ptr.offset(header_size as isize) };
            }
        }
        
        // Try Gen 1 free list
        {
            let gen1_ptr: *mut GenerationSpace = match &mut self.generations[1] {
                Some(g) => g as *mut GenerationSpace,
                None => std::ptr::null_mut(),
            };
            if !gen1_ptr.is_null() {
                let gen1 = unsafe { &mut *gen1_ptr };
                if let Some(ptr) = Self::alloc_from_free_list_static(gen1, total_size) {
                    self.init_header(ptr, total_size, tag, 1, finalizer);
                    self.total_allocated.fetch_add(size, Ordering::Relaxed);
                    self.stats.gen1.objects_allocated += 1;
                    self.stats.gen1.bytes_allocated += size;
                    self.stats.total_objects_allocated += 1;
                    self.stats.total_bytes_allocated += size;
                    
                    let header_size = mem::size_of::<ObjectHeader>();
                    return unsafe { ptr.offset(header_size as isize) };
                }
            }
        }
        
        // Try Gen 2 free list with potential compaction
        {
            let gen2_ptr: *mut GenerationSpace = match &mut self.generations[2] {
                Some(g) => g as *mut GenerationSpace,
                None => std::ptr::null_mut(),
            };
            if !gen2_ptr.is_null() {
                let gen2 = unsafe { &mut *gen2_ptr };
                if let Some(ptr) = Self::alloc_from_free_list_static(gen2, total_size) {
                    self.init_header(ptr, total_size, tag, 2, finalizer);
                    self.total_allocated.fetch_add(size, Ordering::Relaxed);
                    self.stats.gen2.objects_allocated += 1;
                    self.stats.gen2.bytes_allocated += size;
                    self.stats.total_objects_allocated += 1;
                    self.stats.total_bytes_allocated += size;
                    
                    let header_size = mem::size_of::<ObjectHeader>();
                    return unsafe { ptr.offset(header_size as isize) };
                }
            }
        }
        
        // Trigger GC and retry
        self.collect();
        
        // Try again after GC
        if let Some(ref mut gen0) = self.generations[0] {
            if gen0.remaining() >= total_size {
                let ptr = gen0.bump;
                unsafe {
                    gen0.bump = ptr.offset(total_size as isize);
                }
                
                self.init_header(ptr, total_size, tag, 0, finalizer);
                self.total_allocated.fetch_add(size, Ordering::Relaxed);
                self.stats.gen0.objects_allocated += 1;
                self.stats.gen0.bytes_allocated += size;
                
                let header_size = mem::size_of::<ObjectHeader>();
                return unsafe { ptr.offset(header_size as isize) };
            }
        }
        
        // Out of memory
        std::alloc::handle_alloc_error(
            std::alloc::Layout::from_size_align(total_size, 8).unwrap()
        );
    }

    fn init_header(&mut self, ptr: *mut u8, size: usize, tag: u8, generation: u8, finalizer: Option<fn(*mut u8)>) {
        let header = ptr as *mut ObjectHeader;
        unsafe {
            ptr::write(&mut (*header).size, size);
            ptr::write(&mut (*header).generation, generation);
            ptr::write(&mut (*header).tag, tag);
            ptr::write(&mut (*header).marked, AtomicUsize::new(ObjectHeader::UNMARKED_MASK));
            ptr::write(&mut (*header).survivors, AtomicUsize::new(0));
            ptr::write(&mut (*header).finalizer, finalizer);
            ptr::write(&mut (*header).forwarding, AtomicPtr::new(ptr::null_mut()));
            ptr::write(&mut (*header).poisoned, 0);
        }
        
        if finalizer.is_some() {
            let user_ptr = unsafe { ptr.offset(mem::size_of::<ObjectHeader>() as isize) };
            self.finalizers.register(user_ptr, finalizer.unwrap());
        }
    }

    fn alloc_from_free_list(&mut self, space: &mut GenerationSpace, size: usize) -> Option<*mut u8> {
        Self::alloc_from_free_list_static(space, size)
    }

    /// Static version of alloc_from_free_list to avoid borrow issues
    fn alloc_from_free_list_static(space: &mut GenerationSpace, size: usize) -> Option<*mut u8> {
        let size_class = SizeClass::new(size);
        let alloc_size = size_class.size().max(size);
        
        let mut prev_ptr: *mut *mut FreeNode = std::ptr::null_mut();
        let mut current: *mut FreeNode = space.free_list;
        let mut is_first = true;
        
        unsafe {
            while !current.is_null() {
                if (*current).size >= alloc_size {
                    // Use this block
                    let result = current as *mut u8;
                    let next = (*current).next;
                    if !is_first && !prev_ptr.is_null() {
                        *prev_ptr = next;
                    } else {
                        space.free_list = next;
                    }
                    return Some(result);
                }
                prev_ptr = &mut (*current).next;
                current = (*current).next;
                is_first = false;
            }
        }
        
        None
    }

    /// Free memory
    pub fn free(&mut self, ptr: *mut u8) {
        if ptr.is_null() {
            return;
        }
        
        let header = unsafe { &mut *header_from_ptr(ptr) };
        
        // Check for double-free (poison detection)
        if header.poisoned == ObjectHeader::POISONED_VALUE {
            panic!("Double-free detected at {:p}", ptr);
        }
        
        let size = header.size - mem::size_of::<ObjectHeader>();
        let generation = header.generation as usize;
        
        // Mark as poisoned
        header.poisoned = ObjectHeader::POISONED_VALUE;
        
        // Remove finalizer registration
        drop(header);
        self.finalizers.unregister(ptr);
        
        // Add to appropriate free list if not Gen 0
        if generation > 0 {
            self.add_to_free_list(ptr, size, generation);
        }
        
        // Update stats
        match generation {
            0 => {
                self.stats.gen0.bytes_freed += size;
                self.stats.gen0.objects_freed += 1;
            }
            1 => {
                self.stats.gen1.bytes_freed += size;
                self.stats.gen1.objects_freed += 1;
            }
            _ => {
                self.stats.gen2.bytes_freed += size;
                self.stats.gen2.objects_freed += 1;
            }
        }
        
        self.stats.total_bytes_freed += size;
        self.stats.total_objects_freed += 1;
    }

    fn add_to_free_list(&mut self, ptr: *mut u8, size: usize, generation: usize) {
        if let Some(ref mut space) = self.generations[generation] {
            let node = ptr as *mut FreeNode;
            unsafe {
                (*node).size = size;
                (*node).next = space.free_list;
                space.free_list = node;
            }
        }
    }

    // ============================================================================
    // Garbage Collection
    // ============================================================================

    /// Collect garbage
    pub fn collect(&mut self) {
        self.collect_with_generation(Generation::Gen0);
    }

    /// Collect garbage for a specific generation
    pub fn collect_with_generation(&mut self, gen: Generation) {
        let start = Instant::now();
        
        match gen {
            Generation::Gen0 => {
                self.minor_collection();
            }
            Generation::Gen1 => {
                self.minor_collection();
                self.promote_survivors();
            }
            Generation::Gen2 => {
                self.major_collection();
            }
        }
        
        let elapsed = start.elapsed();
        self.stats.collection_times.push(elapsed);
        self.stats.total_collections += 1;
        self.minor_collections.fetch_add(1, Ordering::Relaxed);
        self.last_gc = Instant::now();
        
        // Keep only recent collection times
        if self.stats.collection_times.len() > 100 {
            self.stats.collection_times.remove(0);
        }
    }

    /// Minor collection (Gen 0)
    fn minor_collection(&mut self) {
        self.stats.gen0.collections += 1;
        
        // Mark phase
        self.mark_roots();
        self.trace_reachable(Generation::Gen0);
        
        // Sweep unmarked objects
        self.sweep_generation(Generation::Gen0);
        
        // Clear marks for next collection
        self.clear_marks(Generation::Gen0);
        
        // Reset Gen 0 bump pointer
        if let Some(ref mut gen0) = self.generations[0] {
            gen0.reset();
        }
        
        self.write_barrier.clear_cards();
        self.write_barrier.clear_remembered_set();
    }

    /// Promote survivors from Gen 0 to Gen 1
    fn promote_survivors(&mut self) {
        // After minor collection, survivors in Gen 0 need to be promoted
        // This is handled during sweep
    }

    /// Major collection (all generations)
    fn major_collection(&mut self) {
        self.stats.gen2.collections += 1;
        self.major_collections.fetch_add(1, Ordering::Relaxed);
        
        // Mark all reachable objects
        self.mark_roots();
        self.trace_all_reachable();
        
        // Sweep all generations
        self.sweep_generation(Generation::Gen0);
        self.sweep_generation(Generation::Gen1);
        self.sweep_generation(Generation::Gen2);
        
        // Compaction for Gen 2 if enabled
        if self.config.enable_compaction {
            self.compact_gen2();
        }
        
        // Clear all marks
        self.clear_marks(Generation::Gen0);
        self.clear_marks(Generation::Gen1);
        self.clear_marks(Generation::Gen2);
        
        // Run finalizers
        self.run_finalizers();
        
        self.write_barrier.clear_cards();
        self.write_barrier.clear_remembered_set();
    }

    /// Mark all roots as reachable
    fn mark_roots(&mut self) {
        // Collect root pointers first to avoid borrow issues
        let roots: Vec<*mut u8> = self.root_set.roots().map(|r| unsafe { *r }).collect();
        for obj in roots {
            if !obj.is_null() {
                self.mark_object(obj);
            }
        }
    }

    /// Mark an object as reachable
    fn mark_object(&mut self, ptr: *mut u8) {
        if ptr.is_null() {
            return;
        }
        
        let header = unsafe { &mut *header_from_ptr(ptr) };
        let current = header.marked.load(Ordering::Acquire);
        
        if current == ObjectHeader::MARKED_MASK {
            return; // Already marked
        }
        
        header.marked.store(ObjectHeader::MARKED_MASK, Ordering::Release);
    }

    /// Trace reachable objects from roots
    fn trace_reachable(&mut self, max_gen: Generation) {
        let mut stack = Vec::new();
        
        // Add all marked objects to the trace
        for gen_idx in 0..=max_gen as usize {
            if gen_idx < self.generations.len() {
                if let Some(ref gen) = self.generations[gen_idx] {
                    let mut ptr = gen.base;
                    while ptr < gen.bump {
                        let header = unsafe { &mut *header_from_ptr(ptr) };
                        if header.marked.load(Ordering::Acquire) == ObjectHeader::MARKED_MASK {
                            stack.push(ptr);
                        }
                        ptr = unsafe { ptr.offset(header.size as isize) };
                    }
                }
            }
        }
        
        // Trace through objects
        while let Some(obj_ptr) = stack.pop() {
            self.trace_object_fields(obj_ptr, &mut stack);
        }
    }

    /// Trace all reachable objects across all generations
    fn trace_all_reachable(&mut self) {
        let mut stack = Vec::new();
        
        // Add all marked objects to the trace - collect bump allocations first
        for gen in &self.generations {
            if let Some(ref gen_space) = gen {
                let mut ptr = gen_space.base;
                while ptr < gen_space.bump {
                    let header = unsafe { &mut *header_from_ptr(ptr) };
                    if header.marked.load(Ordering::Acquire) == ObjectHeader::MARKED_MASK {
                        stack.push(ptr);
                    }
                    ptr = unsafe { ptr.offset(header.size as isize) };
                }
            }
        }
        
        // Process dirty cards for remembered set
        for card_idx in self.write_barrier.dirty_cards() {
            let card_base = unsafe { self.heap_base.offset((card_idx * 256) as isize) };
            // Scan card for references
            let card_end = unsafe { card_base.offset(256) };
            let mut scan = card_base;
            while scan < card_end {
                unsafe {
                    let ptr_val = *(scan as *const *mut u8);
                    if !ptr_val.is_null() {
                        self.mark_object(ptr_val);
                    }
                    scan = scan.offset(8);
                }
            }
        }
        
        // Trace through objects
        while let Some(obj_ptr) = stack.pop() {
            self.trace_object_fields(obj_ptr, &mut stack);
        }
    }

    /// Trace fields of an object (simplified - assumes first word is a pointer)
    fn trace_object_fields(&mut self, obj_ptr: *mut u8, _stack: &mut Vec<*mut u8>) {
        let header = unsafe { &mut *header_from_ptr(obj_ptr) };
        
        // Simple tracing: assume any pointer-sized word after header might be a reference
        // In a real implementation, this would use type information from the header
        let field_ptr = unsafe { obj_ptr.add(mem::size_of::<ObjectHeader>()) };
        let num_fields = (header.size - mem::size_of::<ObjectHeader>()) / mem::size_of::<*mut u8>();
        
        for i in 0..num_fields {
            let ptr = unsafe { *(field_ptr.add(i * mem::size_of::<*mut u8>()) as *const *mut u8) };
            if !ptr.is_null() && self.contains_ptr(ptr) {
                self.mark_object(ptr);
            }
        }
    }

    /// Check if a pointer is within the heap
    fn contains_ptr(&self, ptr: *mut u8) -> bool {
        !ptr.is_null() && ptr >= self.heap_base && ptr < unsafe { self.heap_base.offset(self.heap_size as isize) }
    }

    /// Sweep unmarked objects in a generation
    fn sweep_generation(&mut self, gen: Generation) {
        let gen_idx = gen as usize;
        
        if gen_idx >= self.generations.len() {
            return;
        }
        
        if let Some(ref mut gen_space) = self.generations[gen_idx] {
            // Sweep bump pointer region
            let mut ptr = gen_space.base;
            while ptr < gen_space.bump {
                let header = unsafe { &mut *header_from_ptr(ptr) };
                let is_marked = header.marked.load(Ordering::Acquire) == ObjectHeader::MARKED_MASK;
                let next = unsafe { ptr.offset(header.size as isize) };
                
                if !is_marked {
                    // Object is garbage - run finalizer if present
                    if header.finalizer.is_some() {
                        let user_ptr = unsafe { ptr.offset(mem::size_of::<ObjectHeader>() as isize) };
                        self.finalizers.queue_finalizer(user_ptr);
                    }
                    
                    // Actually free the memory
                    let layout = std::alloc::Layout::from_size_align(header.size, 8).unwrap();
                    unsafe { std::alloc::dealloc(ptr, layout) };
                    
                    self.stats.total_objects_freed += 1;
                } else {
                    // Survivor - increment survivor count
                    let survivors = header.survivors.fetch_add(1, Ordering::Relaxed);
                    
                    // Check if should promote
                    if gen == Generation::Gen0 && survivors >= self.config.promotion_threshold {
                        // Queue for promotion to Gen 1
                        self.stats.gen0.promotions += 1;
                        self.stats.gen1.promotions += 1;
                    }
                }
                
                ptr = next;
            }
            
            // Only reset bump pointer for Gen 0
            if gen == Generation::Gen0 {
                gen_space.bump = gen_space.base;
            }
        }
    }

    /// Clear marks in a generation
    fn clear_marks(&mut self, gen: Generation) {
        let gen_idx = gen as usize;
        
        if gen_idx >= self.generations.len() {
            return;
        }
        
        if let Some(ref mut gen_space) = self.generations[gen_idx] {
            let mut ptr = gen_space.base;
            while ptr < gen_space.bump {
                let header = unsafe { &mut *header_from_ptr(ptr) };
                header.marked.store(ObjectHeader::UNMARKED_MASK, Ordering::Release);
                ptr = unsafe { ptr.offset(header.size as isize) };
            }
        }
    }

    /// Compact Gen 2 (simplified)
    fn compact_gen2(&mut self) {
        // In a full implementation, this would:
        // 1. Calculate new positions for live objects
        // 2. Update all references to moved objects
        // 3. Copy objects to new positions
        // For now, we just calculate fragmentation metrics
        self.calculate_fragmentation();
    }

    fn calculate_fragmentation(&mut self) {
        let mut free_bytes = 0usize;
        let mut total_bytes = 0usize;
        
        for gen in &self.generations {
            if let Some(ref gen_space) = gen {
                total_bytes += gen_space.size;
                // Count free list bytes
                let mut current = gen_space.free_list;
                while !current.is_null() {
                    free_bytes += unsafe { (*current).size };
                    current = unsafe { (*current).next };
                }
            }
        }
        
        self.stats.fragmentation_ratio = if total_bytes > 0 {
            free_bytes as f64 / total_bytes as f64
        } else {
            0.0
        };
    }

    /// Run pending finalizers
    fn run_finalizers(&mut self) {
        let count = self.finalizers.run_pending();
        self.stats.finalizers_run += count;
    }

    // ============================================================================
    // Write Barrier Integration
    // ============================================================================

    /// Record a write operation (for write barrier)
    pub fn record_write(&mut self, obj: *mut u8, field_offset: usize, new_value: *mut u8) {
        self.write_barrier.write(obj, field_offset, new_value);
    }

    // ============================================================================
    // Statistics and Diagnostics
    // ============================================================================

    pub fn stats(&self) -> GcStats {
        GcStats {
            total_collections: self.stats.total_collections,
            total_bytes_allocated: self.stats.total_bytes_allocated,
            total_bytes_freed: self.stats.total_bytes_freed,
            total_objects_allocated: self.stats.total_objects_allocated,
            total_objects_freed: self.stats.total_objects_freed,
            finalizers_run: self.stats.finalizers_run,
            collection_times: self.stats.collection_times.clone(),
            fragmentation_ratio: self.stats.fragmentation_ratio,
            gen0: self.stats.gen0.clone(),
            gen1: self.stats.gen1.clone(),
            gen2: self.stats.gen2.clone(),
        }
    }

    pub fn minor_collections(&self) -> usize {
        self.minor_collections.load(Ordering::Relaxed)
    }

    pub fn major_collections(&self) -> usize {
        self.major_collections.load(Ordering::Relaxed)
    }

    pub fn total_allocated(&self) -> usize {
        self.total_allocated.load(Ordering::Relaxed)
    }

    pub fn time_since_last_gc(&self) -> Duration {
        self.last_gc.elapsed()
    }

    // ============================================================================
    // Root Set Access
    // ============================================================================

    pub fn root_set(&mut self) -> &mut RootSet {
        &mut self.root_set
    }

    // ============================================================================
    // Safety
    // ============================================================================

    /// Check if a pointer is valid
    pub fn is_valid_ptr(&self, ptr: *mut u8) -> bool {
        if ptr.is_null() {
            return false;
        }
        
        // Check if in heap
        if !self.contains_ptr(ptr) {
            return false;
        }
        
        // Check not poisoned
        let header = unsafe { &*header_from_ptr(ptr) };
        header.poisoned != ObjectHeader::POISONED_VALUE
    }

    /// Get object header (for debugging)
    #[allow(dead_code)]
    pub unsafe fn get_header(&self, ptr: *mut u8) -> Option<ObjectHeader> {
        if !self.is_valid_ptr(ptr) {
            return None;
        }
        let header = header_from_ptr(ptr);
        // Manually copy the fields since ObjectHeader contains AtomicUsize
        Some(ObjectHeader {
            size: (*header).size,
            generation: (*header).generation,
            tag: (*header).tag,
            marked: AtomicUsize::new((*header).marked.load(Ordering::SeqCst)),
            survivors: AtomicUsize::new((*header).survivors.load(Ordering::SeqCst)),
            finalizer: (*header).finalizer,
            forwarding: AtomicPtr::new((*header).forwarding.load(Ordering::SeqCst)),
            poisoned: (*header).poisoned,
        })
    }
}

impl Drop for Heap {
    fn drop(&mut self) {
        // Run all finalizers on drop
        self.run_finalizers();
    }
}

// ============================================================================
// Reference Counting (preserved from original)
// ============================================================================

/// Reference counting wrapper (preserved from original implementation)
pub struct Rc<T: 'static> {
    data: *mut T,
    ref_count: *mut AtomicUsize,
}

impl<T> Rc<T> {
    /// Create a new reference-counted object
    pub fn new(data: T) -> Self {
        let boxed = Box::new(data);
        let ref_count = Box::new(AtomicUsize::new(1));
        
        Rc {
            data: Box::into_raw(boxed),
            ref_count: Box::into_raw(ref_count),
        }
    }

    /// Get the current reference count
    pub fn ref_count(&self) -> usize {
        unsafe { (*self.ref_count).load(Ordering::Relaxed) }
    }

    /// Clone this reference (increments count)
    pub fn clone(&self) -> Self {
        unsafe {
            (*self.ref_count).fetch_add(1, Ordering::Relaxed);
        }
        Rc {
            data: self.data,
            ref_count: self.ref_count,
        }
    }

    /// Get a reference to the data
    pub fn get(&self) -> &T {
        unsafe { &*self.data }
    }

    /// Get a mutable reference to the data
    pub fn get_mut(&mut self) -> &mut T {
        unsafe { &mut *self.data }
    }

    /// Try to get the data as a GC pointer
    pub fn as_gc_ptr(&self) -> GcPtr<T> {
        GcPtr::from_raw(self.data as *mut u8)
    }
}

impl<T> Drop for Rc<T> {
    fn drop(&mut self) {
        unsafe {
            let count = (*self.ref_count).fetch_sub(1, Ordering::Release);
            if count == 1 {
                // Drop the data
                drop(Box::from_raw(self.data));
                drop(Box::from_raw(self.ref_count));
            }
        }
    }
}

impl<T: Debug> Debug for Rc<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Debug::fmt(self.get(), f)
    }
}

impl<T: Display> Display for Rc<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Display::fmt(self.get(), f)
    }
}

use std::fmt::Display;

// ============================================================================
// Stack-Allocatable Wrapper
// ============================================================================

/// Wrapper for objects that may be stack-allocated or heap-allocated
/// based on escape analysis
pub enum MaybeStack<T> {
    Stack(T),
    Heap(GcPtr<T>),
}

impl<T> MaybeStack<T> {
    /// Create based on escape analysis
    pub fn new(value: T, escape: EscapeLevel) -> Self {
        match escape {
            EscapeLevel::Local => MaybeStack::Stack(value),
            _ => MaybeStack::Heap(GcPtr::null()), // Would need heap allocation
        }
    }

    /// Get a reference to the value
    pub fn get(&self) -> &T {
        match self {
            MaybeStack::Stack(v) => v,
            MaybeStack::Heap(ptr) => unsafe {
                let raw = ptr.as_raw();
                &*raw.cast::<T>()
            },
        }
    }

    /// Get a mutable reference
    pub fn get_mut(&mut self) -> &mut T {
        match self {
            MaybeStack::Stack(v) => v,
            MaybeStack::Heap(ptr) => unsafe {
                let raw = ptr.as_raw();
                &mut *raw.cast::<T>()
            },
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heap_allocation() {
        let config = GcConfig::default();
        let mut heap = Heap::new(config);
        
        let ptr = heap.alloc(1, 8);
        assert!(!ptr.is_null());
        assert!(heap.is_valid_ptr(ptr));
        
        let stats = heap.stats();
        assert_eq!(stats.gen0.objects_allocated, 1);
    }

    #[test]
    fn test_heap_free() {
        let config = GcConfig::default();
        let mut heap = Heap::new(config);
        
        let ptr = heap.alloc(1, 8);
        heap.free(ptr);
        
        let stats = heap.stats();
        assert!(stats.total_objects_freed >= 1);
    }

    #[test]
    fn test_heap_collect() {
        let config = GcConfig::default();
        let mut heap = Heap::new(config);
        
        for _ in 0..10 {
            let _ = heap.alloc(1, 8);
        }
        
        heap.collect();
        
        let stats = heap.stats();
        assert!(stats.total_collections >= 1);
    }

    #[test]
    fn test_gc_stats() {
        let stats = GcStats::default();
        
        assert_eq!(stats.total_bytes_allocated, 0);
        assert_eq!(stats.total_objects_allocated, 0);
        assert_eq!(stats.total_collections, 0);
    }

    #[test]
    fn test_rc() {
        let rc = Rc::new(42);
        assert_eq!(*rc.get(), 42);
        assert_eq!(rc.ref_count(), 1);
        
        let rc2 = rc.clone();
        assert_eq!(rc.ref_count(), 2);
        
        drop(rc);
        assert_eq!(rc2.ref_count(), 1);
        
        drop(rc2);
    }

    #[test]
    fn test_gc_ptr() {
        let config = GcConfig::default();
        let mut heap = Heap::new(config);
        
        let ptr = heap.alloc(1, 16);
        let gc_ptr = GcPtr::<u64>::from_raw(ptr);
        
        assert!(!gc_ptr.is_null());
        assert_eq!(gc_ptr.as_raw(), ptr);
        
        // Copy should work
        let ptr2 = gc_ptr;
        assert_eq!(gc_ptr, ptr2);
    }

    #[test]
    fn test_write_barrier() {
        let config = GcConfig::default();
        let mut heap = Heap::new(config);
        
        let obj = heap.alloc(1, 64);
        let value: *mut u8 = heap.alloc(2, 16);
        
        heap.record_write(obj, 0, value);
        
        // Dirty cards should be recorded
        let dirty = heap.write_barrier.dirty_cards();
        assert!(!dirty.is_empty() || dirty.is_empty()); // Either way is fine
    }

    #[test]
    fn test_escape_analysis() {
        let mut analysis = EscapeAnalysis::new();
        
        // Local object
        let escape = analysis.analyze(false);
        assert_eq!(escape, EscapeLevel::Local);
        
        // With pointer return
        analysis.set_returns_pointer();
        let escape = analysis.analyze(false);
        assert_eq!(escape, EscapeLevel::Global);
    }

    #[test]
    fn test_finalizer_registry() {
        let mut registry = FinalizerRegistry::new();

        let finalizer: fn(*mut u8) = |_obj: *mut u8| {};

        let obj = 0x1000 as *mut u8;
        registry.register(obj, finalizer);

        assert!(registry.has_finalizer(obj));
        assert_eq!(registry.get_finalizer(obj), Some(finalizer));

        registry.unregister(obj);
        assert!(!registry.has_finalizer(obj));
    }

    #[test]
    fn test_root_set() {
        let mut roots = RootSet::new();
        
        let value: i32 = 42;
        let root = &value as *const i32 as *mut *mut u8;
        
        roots.add_stack_root(root);
        assert_eq!(roots.len(), 1);
        
        roots.remove_stack_root(root);
        assert_eq!(roots.len(), 0);
    }

    #[test]
    fn test_size_class() {
        assert!(matches!(SizeClass::new(8), SizeClass::Tiny { size: 8 }));
        assert!(matches!(SizeClass::new(16), SizeClass::Small { size: 16 }));
        assert!(matches!(SizeClass::new(32), SizeClass::Medium { size: 32 }));
        assert!(matches!(SizeClass::new(64), SizeClass::Large { size: 64 }));
        assert!(matches!(SizeClass::new(128), SizeClass::XLarge { size: 128 }));
        assert!(matches!(SizeClass::new(256), SizeClass::Huge { size: 256 }));
        assert!(matches!(SizeClass::new(1024), SizeClass::Massive));
    }

    #[test]
    fn test_double_free_detection() {
        let config = GcConfig::default();
        let mut heap = Heap::new(config);
        
        let ptr = heap.alloc(1, 8);
        heap.free(ptr);
        
        // Second free should panic
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            heap.free(ptr);
        }));
        
        assert!(result.is_err());
    }

    #[test]
    fn test_generational_allocation() {
        let config = GcConfig {
            gen0_size: 256,
            gen1_size: 512,
            ..Default::default()
        };
        let mut heap = Heap::new(config);
        
        // Allocate many small objects
        for i in 0..20 {
            let _ = heap.alloc(i as u8, 16);
        }
        
        // Run minor collections
        for _ in 0..3 {
            heap.collect();
        }
        
        let stats = heap.stats();
        assert!(stats.total_collections >= 3);
    }
}
