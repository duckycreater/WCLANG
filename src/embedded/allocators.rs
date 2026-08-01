//! Custom allocators for embedded no_std environments
//! Phase 9: Embedded & Mobile
//!
//! This module provides various memory allocation strategies optimized for
//! embedded systems, including bump allocators, slab allocators, linked-list
//! allocators, fixed-size block allocators, and TLSF (Two-Level Segregate Fit).

#![no_std]

// Re-export commonly used items
pub use self::{bump::BumpAllocator, slab::SlabAllocator, linked_list::LinkedListAllocator, 
               fixed_size_block::FixedSizeBlockAllocator, tlsf::TLSFAllocator};

// ============================================================================
// Error Types
// ============================================================================

/// Allocation error types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocError {
    /// Out of memory
    OutOfMemory,
    /// Invalid alignment
    InvalidAlignment,
    /// Invalid size
    InvalidSize,
    /// Fragmentation (for specific allocators)
    Fragmentation,
    /// Not implemented
    NotImplemented,
}

impl AllocError {
    /// Convert to error code
    pub const fn as_usize(self) -> usize {
        match self {
            AllocError::OutOfMemory => 0,
            AllocError::InvalidAlignment => 1,
            AllocError::InvalidSize => 2,
            AllocError::Fragmentation => 3,
            AllocError::NotImplemented => 4,
        }
    }
}

// ============================================================================
// Allocator Trait
// ============================================================================

use core::alloc::{GlobalAlloc, Layout};

/// Core allocator trait for embedded systems
pub unsafe trait Allocator {
    /// Allocate memory with the given layout
    fn alloc(&mut self, layout: Layout) -> Result<*mut u8, AllocError>;
    
    /// Deallocate memory at the given pointer with the given layout
    fn dealloc(&mut self, ptr: *mut u8, layout: Layout);
    
    /// Try to allocate memory, returning None on failure instead of panicking
    fn try_alloc(&mut self, layout: Layout) -> Option<*mut u8> {
        self.alloc(layout).ok()
    }
    
    /// Get the total allocated size
    fn allocated_size(&self) -> usize;
    
    /// Get the total free size
    fn free_size(&self) -> usize;
    
    /// Get the largest free block size
    fn largest_free_block(&self) -> usize;
}

/// Alignment helpers
pub mod align {
    /// Check if a value is aligned to a power of 2
    #[inline]
    pub const fn is_aligned(value: usize, alignment: usize) -> bool {
        alignment == 0 || (value & (alignment - 1)) == 0
    }

    /// Align a value up to the given alignment
    #[inline]
    pub const fn align_up(value: usize, alignment: usize) -> usize {
        if alignment == 0 {
            value
        } else {
            (value + alignment - 1) & !(alignment - 1)
        }
    }

    /// Align a value down to the given alignment
    #[inline]
    pub const fn align_down(value: usize, alignment: usize) -> usize {
        value & !(alignment - 1)
    }

    /// Check if alignment is a power of 2
    #[inline]
    pub const fn is_power_of_two(alignment: usize) -> bool {
        alignment != 0 && (alignment & (alignment - 1)) == 0
    }

    /// Next power of 2
    #[inline]
    pub const fn next_power_of_two(mut value: usize) -> usize {
        if value == 0 {
            return 1;
        }
        value -= 1;
        value |= value >> 1;
        value |= value >> 2;
        value |= value >> 4;
        value |= value >> 8;
        value |= value >> 16;
        value |= value >> 32;
        value + 1
    }

    /// Log2 of a power of 2
    #[inline]
    pub const fn log2(value: usize) -> u8 {
        let mut v = value;
        let mut log = 0;
        while v > 1 {
            v >>= 1;
            log += 1;
        }
        log
    }
}

// ============================================================================
// Bump Allocator
// ============================================================================

/// A fast, simple allocator that allocates memory sequentially
/// 
/// This allocator is very fast but cannot free individual allocations.
/// All memory is reclaimed when the allocator is reset.
/// 
/// Best for: Temporary allocations, single-phase programs, stack-like usage
pub mod bump {
    use super::{align, AllocError, Allocator};
    use core::alloc::Layout;

    /// Bump allocator structure
    pub struct BumpAllocator {
        /// Start of the heap
        heap_start: usize,
        /// Current allocation pointer
        bump: usize,
        /// End of the heap
        heap_end: usize,
        /// Total allocated bytes
        allocated: usize,
    }

    impl BumpAllocator {
        /// Create a new bump allocator with the given memory region
        pub const fn new(heap_start: usize, heap_size: usize) -> Self {
            Self {
                heap_start,
                bump: heap_start,
                heap_end: heap_start + heap_size,
                allocated: 0,
            }
        }

        /// Create a new bump allocator from a static slice
        pub fn new_from_slice(slice: &'static mut [u8]) -> Self {
            let start = slice.as_mut_ptr() as usize;
            Self::new(start, slice.len())
        }

        /// Reset the allocator, freeing all memory
        pub fn reset(&mut self) {
            self.bump = self.heap_start;
            self.allocated = 0;
        }

        /// Get the current position of the bump pointer
        pub fn current_position(&self) -> usize {
            self.bump
        }

        /// Get the number of bytes allocated
        pub fn allocated(&self) -> usize {
            self.allocated
        }

        /// Get the number of bytes remaining
        pub fn remaining(&self) -> usize {
            self.heap_end - self.bump
        }
    }

    unsafe impl Allocator for BumpAllocator {
        fn alloc(&mut self, layout: Layout) -> Result<*mut u8, AllocError> {
            // Validate alignment
            if !align::is_power_of_two(layout.align()) {
                return Err(AllocError::InvalidAlignment);
            }

            // Align the bump pointer
            let aligned_ptr = align::align_up(self.bump, layout.align());
            
            // Calculate new bump position
            let new_bump = aligned_ptr + layout.size();
            
            // Check if we have enough space
            if new_bump > self.heap_end {
                return Err(AllocError::OutOfMemory);
            }

            // Update state
            let result = aligned_ptr as *mut u8;
            self.bump = new_bump;
            self.allocated += layout.size();

            Ok(result)
        }

        fn dealloc(&mut self, _ptr: *mut u8, layout: Layout) {
            // Bump allocator doesn't support individual deallocation
            // We just track the total allocated (decrement for correctness if needed)
            self.allocated = self.allocated.saturating_sub(layout.size());
        }

        fn allocated_size(&self) -> usize {
            self.allocated
        }

        fn free_size(&self) -> usize {
            self.heap_end - self.bump
        }

        fn largest_free_block(&self) -> usize {
            self.free_size()
        }
    }
}

// ============================================================================
// Slab Allocator
// ============================================================================

/// Slab allocator for fixed-size objects
/// 
/// This allocator maintains pools of fixed-size blocks and is very efficient
/// for allocating and deallocating objects of the same size.
/// 
/// Best for: Object pools, homogeneous allocations, cache-line aligned data
pub mod slab {
    use super::{align, AllocError, Allocator};
    use core::alloc::Layout;
    use core::cell::Cell;

    /// A single slab containing blocks of a fixed size
    struct Slab {
        /// Pointer to memory region
        memory: *mut u8,
        /// Number of blocks in this slab
        block_count: usize,
        /// Size of each block
        block_size: usize,
        /// Free list head (-1 if empty)
        free_head: isize,
        /// Number of free blocks
        free_count: Cell<usize>,
    }

    impl Slab {
        /// Create a new slab
        unsafe fn new(base: usize, block_size: usize, block_count: usize) -> Self {
            let free_head = 0isize;
            Self {
                memory: base as *mut u8,
                block_count,
                block_size,
                free_head,
                free_count: Cell::new(block_count),
            }
        }

        /// Initialize the free list
        unsafe fn init(&mut self) {
            // Build linked list of free blocks
            // Each block stores the index of the next free block
            for i in 0..self.block_count {
                let ptr = self.memory.add(i * self.block_size);
                let next = if i == self.block_count - 1 {
                    -1isize
                } else {
                    (i + 1) as isize
                };
                // Store next pointer at the start of each block
                core::ptr::write(ptr as *mut isize, next);
            }
        }

        /// Allocate a block from this slab
        unsafe fn alloc(&mut self) -> Option<*mut u8> {
            if self.free_head < 0 {
                return None;
            }

            let head = self.free_head as usize;
            let ptr = self.memory.add(head * self.block_size);
            self.free_head = core::ptr::read(ptr as *mut isize);
            self.free_count.set(self.free_count.get() - 1);

            Some(ptr)
        }

        /// Free a block back to this slab
        unsafe fn free(&mut self, ptr: *mut u8) -> bool {
            let offset = (ptr as usize - self.memory as usize) / self.block_size;
            
            // Verify the pointer belongs to this slab
            if offset >= self.block_count {
                return false;
            }

            // Add to free list
            core::ptr::write(ptr as *mut isize, self.free_head);
            self.free_head = offset as isize;
            self.free_count.set(self.free_count.get() + 1);

            true
        }
    }

    /// Slab allocator for fixed-size allocations
    pub struct SlabAllocator {
        /// Slabs for different size classes
        slabs: [*mut Slab; 16],
        /// Number of active slabs
        slab_count: usize,
        /// Base address of memory
        base: usize,
        /// Total size
        size: usize,
    }

    impl SlabAllocator {
        /// Create a new slab allocator
        pub const fn new(base: usize, size: usize) -> Self {
            Self {
                slabs: [core::ptr::null_mut(); 16],
                slab_count: 0,
                base,
                size,
            }
        }

        /// Initialize the allocator with a specific block size
        pub unsafe fn init(&mut self, block_size: usize) {
            if self.slab_count >= 16 {
                return;
            }

            // Align block size to minimum alignment
            let aligned_size = align::align_up(block_size, core::mem::align_of::<usize>());
            let block_count = self.size / aligned_size;

            if block_count == 0 {
                return;
            }

            let slab_ptr = self.base as *mut Slab;
            core::ptr::write(slab_ptr, Slab::new(self.base + core::mem::size_of::<Slab>(), aligned_size, block_count));
            (*slab_ptr).init();
            
            self.slabs[self.slab_count] = slab_ptr;
            self.slab_count += 1;
            self.base += core::mem::size_of::<Slab>() + block_count * aligned_size;
            self.size -= core::mem::size_of::<Slab>() + block_count * aligned_size;
        }
    }

    unsafe impl Allocator for SlabAllocator {
        fn alloc(&mut self, layout: Layout) -> Result<*mut u8, AllocError> {
            for i in 0..self.slab_count {
                if let Some(ptr) = unsafe { (*self.slabs[i]).alloc() } {
                    return Ok(ptr);
                }
            }
            Err(AllocError::OutOfMemory)
        }

        fn dealloc(&mut self, ptr: *mut u8, _layout: Layout) {
            for i in 0..self.slab_count {
                if unsafe { (*self.slabs[i]).free(ptr) } {
                    return;
                }
            }
        }

        fn allocated_size(&self) -> usize {
            let mut allocated = 0usize;
            for i in 0..self.slab_count {
                let slab = unsafe { &*self.slabs[i] };
                allocated += (slab.block_count - slab.free_count.get()) * slab.block_size;
            }
            allocated
        }

        fn free_size(&self) -> usize {
            let mut free = 0usize;
            for i in 0..self.slab_count {
                let slab = unsafe { &*self.slabs[i] };
                free += slab.free_count.get() * slab.block_size;
            }
            free
        }

        fn largest_free_block(&self) -> usize {
            let mut largest = 0usize;
            for i in 0..self.slab_count {
                let slab = unsafe { &*self.slabs[i] };
                if slab.free_count.get() > 0 && slab.block_size > largest {
                    largest = slab.block_size;
                }
            }
            largest
        }
    }
}

// ============================================================================
// Linked List Allocator
// ============================================================================

/// Linked-list allocator with first-fit strategy
/// 
/// This allocator maintains a linked list of free blocks and uses first-fit
/// to find a suitable block. It supports arbitrary allocation sizes and
/// coalescing of adjacent free blocks.
/// 
/// Best for: Variable-size allocations, general-purpose use
pub mod linked_list {
    use super::{align, AllocError, Allocator};
    use core::alloc::Layout;

    /// A node in the free list
    #[repr(C)]
    struct FreeBlock {
        /// Size of this block (including header)
        size: usize,
        /// Pointer to next free block
        next: *mut FreeBlock,
    }

    /// Linked list allocator
    pub struct LinkedListAllocator {
        /// Head of the free list
        free_list: *mut FreeBlock,
        /// Total heap size
        heap_size: usize,
        /// Base address
        heap_start: usize,
    }

    impl LinkedListAllocator {
        /// Create a new linked list allocator
        pub const fn new(heap_start: usize, heap_size: usize) -> Self {
            Self {
                free_list: core::ptr::null_mut(),
                heap_size,
                heap_start,
            }
        }

        /// Initialize the allocator with a single free block
        pub unsafe fn init(&mut self) {
            let block = self.heap_start as *mut FreeBlock;
            core::ptr::write(&mut (*block).size, self.heap_size);
            core::ptr::write(&mut (*block).next, core::ptr::null_mut());
            self.free_list = block;
        }

        /// Coalesce adjacent free blocks
        unsafe fn coalesce(&mut self, block: *mut FreeBlock) {
            let mut current = self.free_list;
            
            while !current.is_null() {
                let next = (*current).next;
                
                // Check if current and next are adjacent
                if !next.is_null() {
                    let current_end = current as usize + (*current).size;
                    if current_end == next as usize {
                        // Merge blocks
                        (*current).size += (*next).size;
                        (*current).next = (*next).next;
                        // Don't advance current - check again
                        continue;
                    }
                }
                
                current = (*current).next;
            }
        }
    }

    unsafe impl Allocator for LinkedListAllocator {
        fn alloc(&mut self, layout: Layout) -> Result<*mut u8, AllocError> {
            if !align::is_power_of_two(layout.align()) {
                return Err(AllocError::InvalidAlignment);
            }

            let aligned_size = align::align_up(layout.size() + core::mem::size_of::<FreeBlock>(), layout.align());
            let mut current = self.free_list;
            let mut prev = core::ptr::null_mut::<FreeBlock>();

            while !current.is_null() {
                let block_size = (*current).size;
                
                if block_size >= aligned_size {
                    // Found a suitable block
                    let remaining = block_size - aligned_size;
                    
                    if remaining >= core::mem::size_of::<FreeBlock>() + layout.align() {
                        // Split the block
                        let new_block = (current as usize + aligned_size) as *mut FreeBlock;
                        core::ptr::write(&mut (*new_block).size, remaining);
                        core::ptr::write(&mut (*new_block).next, (*current).next);
                        
                        if prev.is_null() {
                            self.free_list = new_block;
                        } else {
                            (*prev).next = new_block;
                        }
                    } else {
                        // Use entire block
                        if prev.is_null() {
                            self.free_list = (*current).next;
                        } else {
                            (*prev).next = (*current).next;
                        }
                    }

                    let result = (current as usize + core::mem::size_of::<FreeBlock>()) as *mut u8;
                    return Ok(result);
                }

                prev = current;
                current = (*current).next;
            }

            Err(AllocError::OutOfMemory)
        }

        fn dealloc(&mut self, ptr: *mut u8, _layout: Layout) {
            let block = (ptr as usize - core::mem::size_of::<FreeBlock>()) as *mut FreeBlock;
            
            // Add to free list (simple insertion at head)
            (*block).next = self.free_list;
            self.free_list = block;
            
            // Try to coalesce
            unsafe { self.coalesce(block); }
        }

        fn allocated_size(&self) -> usize {
            self.heap_size - self.free_size()
        }

        fn free_size(&self) -> usize {
            let mut total = 0usize;
            let mut current = self.free_list;
            while !current.is_null() {
                total += unsafe { (*current).size };
                current = unsafe { (*current).next };
            }
            total
        }

        fn largest_free_block(&self) -> usize {
            let mut largest = 0usize;
            let mut current = self.free_list;
            while !current.is_null() {
                let size = unsafe { (*current).size - core::mem::size_of::<FreeBlock>() };
                if size > largest {
                    largest = size;
                }
                current = unsafe { (*current).next };
            }
            largest
        }
    }
}

// ============================================================================
// Fixed-Size Block Allocator
// ============================================================================

/// Fixed-size block allocator with multiple size classes
/// 
/// This allocator manages memory in multiple pools, each optimized for
/// a specific block size. It's efficient and has minimal fragmentation.
/// 
/// Best for: Real-time systems, deterministic allocation time
pub mod fixed_size_block {
    use super::{align, AllocError, Allocator};
    use core::alloc::Layout;
    use core::cell::Cell;

    /// A block header (linked list node)
    struct BlockHeader {
        next: *mut BlockHeader,
        used: Cell<bool>,
    }

    /// A memory pool for a specific block size
    struct Pool {
        base: usize,
        block_size: usize,
        block_count: usize,
        free_head: *mut BlockHeader,
        free_count: Cell<usize>,
    }

    impl Pool {
        /// Create and initialize a new pool
        unsafe fn new(base: usize, block_size: usize, block_count: usize) -> Self {
            let mut pool = Self {
                base,
                block_size,
                block_count,
                free_head: core::ptr::null_mut(),
                free_count: Cell::new(0),
            };
            pool.init();
            pool
        }

        /// Initialize the free list
        unsafe fn init(&mut self) {
            let mut head: *mut BlockHeader = core::ptr::null_mut();
            
            for i in 0..self.block_count {
                let block = (self.base + i * self.block_size) as *mut BlockHeader;
                (*block).used = Cell::new(false);
                (*block).next = head;
                head = block;
            }
            
            self.free_head = head;
            self.free_count.set(self.block_count);
        }

        /// Allocate a block
        unsafe fn alloc(&mut self) -> Option<*mut u8> {
            if self.free_head.is_null() {
                return None;
            }

            let block = self.free_head;
            self.free_head = (*block).next;
            (*block).used.set(true);
            self.free_count.set(self.free_count.get() - 1);

            Some((block as usize + core::mem::size_of::<BlockHeader>()) as *mut u8)
        }

        /// Free a block
        unsafe fn free(&mut self, ptr: *mut u8) -> bool {
            let block = (ptr as usize - core::mem::size_of::<BlockHeader>()) as *mut BlockHeader;
            
            // Verify the block belongs to this pool
            let offset = (block as usize - self.base) % self.block_size;
            if offset != 0 || (block as usize) < self.base || (block as usize) >= self.base + self.block_size * self.block_count {
                return false;
            }

            (*block).used.set(false);
            (*block).next = self.free_head;
            self.free_head = block;
            self.free_count.set(self.free_count.get() + 1);

            true
        }
    }

    /// Fixed-size block allocator with multiple pools
    pub struct FixedSizeBlockAllocator {
        pools: [Option<Pool>; 8],
        heap_start: usize,
        heap_size: usize,
        pool_count: usize,
    }

    impl FixedSizeBlockAllocator {
        /// Create a new fixed-size block allocator
        pub const fn new(heap_start: usize, heap_size: usize) -> Self {
            Self {
                pools: [None, None, None, None, None, None, None, None],
                heap_start,
                heap_size,
                pool_count: 0,
            }
        }

        /// Add a pool for a specific block size
        pub unsafe fn add_pool(&mut self, block_size: usize, block_count: usize) {
            if self.pool_count >= 8 {
                return;
            }

            let size_needed = block_size.saturating_mul(block_count);
            if size_needed > self.heap_size {
                return;
            }

            let base = self.heap_start;
            self.heap_start += size_needed;
            self.heap_size -= size_needed;

            self.pools[self.pool_count] = Some(Pool::new(base, block_size, block_count));
            self.pool_count += 1;
        }
    }

    unsafe impl Allocator for FixedSizeBlockAllocator {
        fn alloc(&mut self, layout: Layout) -> Result<*mut u8, AllocError> {
            // Find the smallest pool that can fit this allocation
            for pool in &mut self.pools[..self.pool_count] {
                if let Some(ref mut p) = pool {
                    if p.block_size >= layout.size() + core::mem::size_of::<BlockHeader>() {
                        if let Some(ptr) = unsafe { p.alloc() } {
                            return Ok(ptr);
                        }
                    }
                }
            }
            Err(AllocError::OutOfMemory)
        }

        fn dealloc(&mut self, ptr: *mut u8, _layout: Layout) {
            for pool in &mut self.pools[..self.pool_count] {
                if let Some(ref mut p) = pool {
                    if unsafe { p.free(ptr) } {
                        return;
                    }
                }
            }
        }

        fn allocated_size(&self) -> usize {
            let mut allocated = 0usize;
            for pool in &self.pools[..self.pool_count] {
                if let Some(ref p) = pool {
                    allocated += (p.block_count - p.free_count.get()) * p.block_size;
                }
            }
            allocated
        }

        fn free_size(&self) -> usize {
            let mut free = 0usize;
            for pool in &self.pools[..self.pool_count] {
                if let Some(ref p) = pool {
                    free += p.free_count.get() * p.block_size;
                }
            }
            free
        }

        fn largest_free_block(&self) -> usize {
            let mut largest = 0usize;
            for pool in &self.pools[..self.pool_count] {
                if let Some(ref p) = pool {
                    if p.free_count.get() > 0 && p.block_size > largest {
                        largest = p.block_size;
                    }
                }
            }
            largest
        }
    }
}

// ============================================================================
// TLSF Allocator (Two-Level Segregate Fit)
// ============================================================================

/// TLSF (Two-Level Segregate Fit) allocator
/// 
/// TLSF is a real-time allocator with O(1) allocation and deallocation.
/// It uses a two-level bitmap structure to quickly find suitable blocks.
/// 
/// Best for: Real-time systems requiring deterministic allocation time
pub mod tlsf {
    use super::{align, AllocError, Allocator};
    use core::alloc::Layout;
    use core::sync::atomic::{AtomicPtr, Ordering};

    // TLSF configuration
    const FL_BITS: usize = 5;          // First level bits
    const SL_BITS: usize = 4;          // Second level bits
    const FL_COUNT: usize = 32;        // First level count (max size class)
    const SL_COUNT: usize = 1 << SL_BITS; // Second level count per FL

    /// A free block header
    #[repr(C)]
    struct FreeBlock {
        /// Block size (includes header)
        size: usize,
        /// Pointers for linked list
        prev: *mut FreeBlock,
        next: *mut FreeBlock,
        /// Guard against false sharing
        _guard: [u64; 0],
    }

    /// TLSF allocator
    pub struct TLSFAllocator {
        /// Free lists: [first_level][second_level]
        fl: [*mut AtomicPtr<FreeBlock>; FL_COUNT],
        /// Bitmaps
        fl_bitmap: u32,
        sl_bitmap: [u32; FL_COUNT],
        /// Heap boundaries
        heap_start: usize,
        heap_end: usize,
        /// Allocated size tracking
        allocated: usize,
    }

    impl TLSFAllocator {
        /// Create a new TLSF allocator
        pub const fn new(heap_start: usize, heap_size: usize) -> Self {
            // Initialize all free list heads to null
            let fl = [const { core::ptr::null_mut() as *mut AtomicPtr<FreeBlock> }; FL_COUNT];
            
            Self {
                fl,
                fl_bitmap: 0,
                sl_bitmap: [0u32; FL_COUNT],
                heap_start,
                heap_end: heap_start + heap_size,
                allocated: 0,
            }
        }

        /// Initialize the allocator with the first free block
        pub unsafe fn init(&mut self) {
            let block = self.heap_start as *mut FreeBlock;
            (*block).size = self.heap_end - self.heap_start;
            (*block).prev = core::ptr::null_mut();
            (*block).next = core::ptr::null_mut();
            
            self.insert_free_block(block);
        }

        /// Calculate first level index from size
        #[inline]
        fn fl_index(size: usize) -> usize {
            let size_bits = (size.max(1)).leading_zeros() as usize;
            (size_bits as usize).saturating_sub(FL_COUNT - 1).min(FL_COUNT - 1)
        }

        /// Calculate second level index from size and FL
        #[inline]
        fn sl_index(size: usize, fl: usize) -> usize {
            if fl == 0 {
                return 0;
            }
            let sl = (size >> (fl - 1)) & (SL_COUNT - 1);
            sl as usize
        }

        /// Insert a free block into the appropriate list
        unsafe fn insert_free_block(&mut self, block: *mut FreeBlock) {
            let size = (*block).size;
            let fl = Self::fl_index(size);
            let sl = Self::sl_index(size, fl);

            // Create atomic wrapper if needed
            if self.fl[fl].is_null() {
                self.fl[fl] = Box::into_raw(Box::new(AtomicPtr::new(core::ptr::null_mut()))) 
                    as *mut AtomicPtr<FreeBlock>;
            }
            
            // Add to linked list (at head for simplicity)
            (*block).next = (*self.fl[fl]).load(Ordering::Relaxed);
            if !(*block).next.is_null() {
                (*(*block).next).prev = block;
            }
            (*self.fl[fl]).store(block, Ordering::Relaxed);
            
            // Update bitmaps
            self.fl_bitmap |= 1 << fl;
            self.sl_bitmap[fl] |= 1 << sl;
        }

        /// Remove a free block from its list
        unsafe fn remove_free_block(&mut self, block: *mut FreeBlock) {
            let size = (*block).size;
            let fl = Self::fl_index(size);
            let sl = Self::sl_index(size, fl);

            // Update linked list
            if !(*block).prev.is_null() {
                (*(*block).prev).next = (*block).next;
            }
            if !(*block).next.is_null() {
                (*(*block).next).prev = (*block).prev;
            }

            // Update bitmaps if list becomes empty
            if (*block).prev.is_null() && (*block).next.is_null() {
                self.sl_bitmap[fl] &= !(1 << sl);
                if self.sl_bitmap[fl] == 0 {
                    self.fl_bitmap &= !(1 << fl);
                }
            }
        }

        /// Search for a suitable free block
        unsafe fn search_suitable(&self, size: usize) -> Option<(*mut FreeBlock, usize, usize)> {
            let fl = Self::fl_index(size);
            
            // Find first level with available blocks
            if self.fl_bitmap >> fl == 0 {
                return None;
            }
            
            let actual_fl = (self.fl_bitmap >> fl).trailing_zeros() as usize + fl;
            let sl = Self::sl_index(size, actual_fl);
            
            // Find second level with available blocks
            if self.sl_bitmap[actual_fl] >> sl == 0 {
                // Need to search higher SL levels
                let remaining = self.sl_bitmap[actual_fl] >> sl;
                if remaining == 0 {
                    return None;
                }
                let actual_sl = remaining.trailing_zeros() as usize + sl;
                return Some((self.get_block(actual_fl, actual_sl)?, actual_fl, actual_sl));
            }
            
            let actual_sl = sl;
            Some((self.get_block(actual_fl, actual_sl)?, actual_fl, actual_sl))
        }

        /// Get first free block from a specific FL/SL
        unsafe fn get_block(&self, fl: usize, sl: usize) -> Option<*mut FreeBlock> {
            if self.fl[fl].is_null() {
                return None;
            }
            let head = (*self.fl[fl]).load(Ordering::Relaxed);
            if head.is_null() {
                None
            } else {
                Some(head)
            }
        }
    }

    unsafe impl Allocator for TLSFAllocator {
        fn alloc(&mut self, layout: Layout) -> Result<*mut u8, AllocError> {
            if !align::is_power_of_two(layout.align()) {
                return Err(AllocError::InvalidAlignment);
            }

            let size = align::align_up(layout.size() + core::mem::size_of::<FreeBlock>(), layout.align());

            // Search for suitable block
            let (mut block, mut fl, mut sl) = match unsafe { self.search_suitable(size) } {
                Some(b) => b,
                None => return Err(AllocError::OutOfMemory),
            };

            // Allocate from the found block
            loop {
                if block.is_null() {
                    return Err(AllocError::OutOfMemory);
                }

                let block_size = unsafe { (*block).size };

                if block_size >= size {
                    // Found a block
                    unsafe { self.remove_free_block(block); }
                    
                    let remaining = block_size - size;
                    
                    if remaining >= core::mem::size_of::<FreeBlock>() + layout.align() {
                        // Split block
                        let new_block = (block as usize + size) as *mut FreeBlock;
                        unsafe {
                            (*new_block).size = remaining;
                            (*new_block).prev = core::ptr::null_mut();
                            (*new_block).next = core::ptr::null_mut();
                            self.insert_free_block(new_block);
                            (*block).size = size;
                        }
                    }

                    self.allocated += layout.size();
                    return Ok((block as usize + core::mem::size_of::<FreeBlock>()) as *mut u8);
                }

                // Move to next block
                unsafe { block = (*block).next; }
                
                if block.is_null() {
                    // Try next size class
                    sl += 1;
                    if sl >= SL_COUNT {
                        fl += 1;
                        sl = 0;
                        if fl >= FL_COUNT {
                            return Err(AllocError::OutOfMemory);
                        }
                    }
                    
                    block = match unsafe { self.get_block(fl, sl) } {
                        Some(b) => b,
                        None => continue,
                    };
                }
            }
        }

        fn dealloc(&mut self, ptr: *mut u8, layout: Layout) {
            let block = (ptr as usize - core::mem::size_of::<FreeBlock>()) as *mut FreeBlock;
            
            unsafe {
                self.insert_free_block(block);
                
                // Try to coalesce with next block
                let next = (block as usize + (*block).size) as *mut FreeBlock;
                if (next as usize) < self.heap_end && (*next).prev.is_null() && (*next).next.is_null() {
                    // Next block is free, merge
                    self.remove_free_block(next);
                    (*block).size += (*next).size;
                }
            }
            
            self.allocated = self.allocated.saturating_sub(layout.size());
        }

        fn allocated_size(&self) -> usize {
            self.allocated
        }

        fn free_size(&self) -> usize {
            self.heap_end - self.heap_start - self.allocated
        }

        fn largest_free_block(&self) -> usize {
            let mut largest = 0usize;
            
            for fl in 0..FL_COUNT {
                if self.fl_bitmap & (1 << fl) != 0 {
                    for sl in 0..SL_COUNT {
                        if self.sl_bitmap[fl] & (1 << sl) != 0 {
                            if let Some(block) = unsafe { self.get_block(fl, sl) } {
                                let size = unsafe { (*block).size - core::mem::size_of::<FreeBlock>() };
                                if size > largest {
                                    largest = size;
                                }
                            }
                        }
                    }
                }
            }
            
            largest
        }
    }
}

// ============================================================================
// Global Allocator Wrapper
// ============================================================================

/// Global allocator wrapper for use with #[global_allocator]
pub struct GlobalAllocator<A: Allocator> {
    inner: A,
}

impl<A: Allocator> GlobalAllocator<A> {
    pub const fn new(inner: A) -> Self {
        Self { inner }
    }
}

unsafe impl<A: Allocator> GlobalAlloc for GlobalAllocator<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        self.inner.alloc(layout).unwrap_or(core::ptr::null_mut())
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        self.inner.dealloc(ptr, layout);
    }
}

// ============================================================================
// Lock-Free Queue for Embedded
// ============================================================================

/// A lock-free MPSC queue for embedded use
pub mod queue {
    use core::sync::atomic::{AtomicPtr, Ordering};

    /// A node in the queue
    struct Node<T> {
        data: core::mem::MaybeUninit<T>,
        next: AtomicPtr<Node<T>>,
    }

    /// A lock-free MPSC (Multi-Producer Single-Consumer) queue
    pub struct Queue<T> {
        head: AtomicPtr<Node<T>>,
        tail: *mut Node<T>,
    }

    impl<T> Queue<T> {
        /// Create a new queue
        pub fn new() -> Self {
            let sentinel = Box::into_raw(Box::new(Node {
                data: core::mem::MaybeUninit::uninit(),
                next: AtomicPtr::new(core::ptr::null_mut()),
            }));
            
            Self {
                head: AtomicPtr::new(sentinel),
                tail: sentinel,
            }
        }

        /// Push an item onto the queue
        pub fn push(&self, value: T) {
            let node = Box::into_raw(Box::new(Node {
                data: core::mem::MaybeUninit::new(value),
                next: AtomicPtr::new(core::ptr::null_mut()),
            }));

            let prev = self.head.swap(node, Ordering::AcqRel);
            unsafe {
                (*prev).next.store(node, Ordering::Release);
            }
        }

        /// Pop an item from the queue (returns None if empty)
        pub fn pop(&mut self) -> Option<T> {
            let tail = self.tail;
            let next = unsafe { (*tail).next.load(Ordering::Acquire) };

            if next.is_null() {
                return None;
            }

            self.tail = next;
            Some(unsafe { core::ptr::read(&mut (*next).data).assume_init() })
        }

        /// Check if the queue is empty
        pub fn is_empty(&self) -> bool {
            let tail = self.tail;
            let next = unsafe { (*tail).next.load(Ordering::Acquire) };
            next.is_null()
        }
    }

    impl<T> Drop for Queue<T> {
        fn drop(&mut self) {
            while self.pop().is_some() {}
            // Free sentinel node
            unsafe { Box::from_raw(self.tail); }
        }
    }
}

// ============================================================================
// Ring Buffer
// ============================================================================

/// A lock-free ring buffer for single-producer single-consumer use
pub mod ring_buffer {
    use core::sync::atomic::{AtomicUsize, Ordering};

    /// A lock-free ring buffer
    pub struct RingBuffer<T> {
        buffer: Box<[core::mem::MaybeUninit<T>]>,
        head: AtomicUsize,
        tail: AtomicUsize,
        capacity: usize,
    }

    impl<T> RingBuffer<T> {
        /// Create a new ring buffer with the given capacity
        pub fn new(capacity: usize) -> Self {
            let mut buffer = Vec::with_capacity(capacity);
            for _ in 0..capacity {
                buffer.push(core::mem::MaybeUninit::uninit());
            }

            Self {
                buffer: buffer.into_boxed_slice(),
                head: AtomicUsize::new(0),
                tail: AtomicUsize::new(0),
                capacity,
            }
        }

        /// Push an item to the buffer (returns false if full)
        pub fn push(&self, value: T) -> bool {
            let head = self.head.load(Ordering::Acquire);
            let next_head = (head + 1) % self.capacity;
            
            if next_head == self.tail.load(Ordering::Acquire) {
                return false; // Buffer full
            }

            self.buffer[head].write(value);
            self.head.store(next_head, Ordering::Release);
            true
        }

        /// Pop an item from the buffer (returns None if empty)
        pub fn pop(&mut self) -> Option<T> {
            let tail = self.tail.load(Ordering::Acquire);
            
            if tail == self.head.load(Ordering::Acquire) {
                return None; // Buffer empty
            }

            let value = self.buffer[tail].read();
            self.tail.store((tail + 1) % self.capacity, Ordering::Release);
            Some(value)
        }

        /// Check if the buffer is empty
        pub fn is_empty(&self) -> bool {
            self.head.load(Ordering::Acquire) == self.tail.load(Ordering::Acquire)
        }

        /// Check if the buffer is full
        pub fn is_full(&self) -> bool {
            let head = self.head.load(Ordering::Acquire);
            let next = (head + 1) % self.capacity;
            next == self.tail.load(Ordering::Acquire)
        }

        /// Get the number of items in the buffer
        pub fn len(&self) -> usize {
            let head = self.head.load(Ordering::Acquire);
            let tail = self.tail.load(Ordering::Acquire);
            
            if head >= tail {
                head - tail
            } else {
                self.capacity - tail + head
            }
        }
    }

    impl<T> Drop for RingBuffer<T> {
        fn drop(&mut self) {
            while self.pop().is_some() {}
        }
    }
}



















