//! WClang Memory Utilities
//! 
//! This module provides various memory allocation strategies including bump allocators,
//! fixed buffer allocators, slab allocators, and memory mapping support.

const std = @import("std");
const builtin = @import("builtin");
const math = std.math;
const assert = std.debug.assert;
const expect = std.testing.expect;
const expectEqual = std.testing.expectEqual;

pub const Allocator = std.mem.Allocator;
pub const ArenaAllocator = std.heap.ArenaAllocator;
pub const FixedBufferAllocator = std.heap.FixedBufferAllocator;

pub const PageSize = switch (builtin.os.tag) {
    .windows => 4096,
    .linux, .macos, .freebsd, .netbsd, .openbsd => 4096,
    else => 4096,
};

pub const CacheLineSize = 64;

pub fn alignForward(addr: usize, alignment: usize) usize {
    assert(math.isPowerOfTwo(alignment));
    const mask = alignment - 1;
    return (addr + mask) & ~mask;
}

pub fn alignBackward(addr: usize, alignment: usize) usize {
    assert(math.isPowerOfTwo(alignment));
    const mask = alignment - 1;
    return addr & ~mask;
}

pub fn isAligned(addr: usize, alignment: usize) bool {
    assert(math.isPowerOfTwo(alignment));
    return (addr & (alignment - 1)) == 0;
}

pub const BumpAllocator = struct {
    memory: []u8,
    offset: usize,
    peak_offset: usize,

    const Self = @This();

    pub fn init(memory: []u8) Self {
        return .{
            .memory = memory,
            .offset = 0,
            .peak_offset = 0,
        };
    }

    pub fn allocator(self: *Self) Allocator {
        return .{
            .ptr = self,
            .vtable = &.{
                .alloc = allocFn,
                .resize = resizeFn,
                .free = freeFn,
            },
        };
    }

    fn allocFn(
        self: *Allocator,
        len: usize,
        log2_align: u8,
        ret_addr: usize,
    ) ?[*]u8 {
        _ = ret_addr;
        const self_ptr = @fieldParentPtr(Self, "allocator", self);
        return self_ptr.alloc(len, log2_align);
    }

    fn resizeFn(
        self: *Allocator,
        buf: []u8,
        log2_align: u8,
        new_len: usize,
        ret_addr: usize,
    ) bool {
        _ = self;
        _ = buf;
        _ = log2_align;
        _ = new_len;
        _ = ret_addr;
        return false;
    }

    fn freeFn(
        self: *Allocator,
        buf: []u8,
        log2_align: u8,
        ret_addr: usize,
    ) void {
        _ = self;
        _ = buf;
        _ = log2_align;
        _ = ret_addr;
    }

    pub fn alloc(self: *Self, len: usize, log2_align: u8) ?[*]u8 {
        const alignment: usize = 1 << log2_align;
        const aligned_offset = alignForward(self.offset, alignment);

        if (aligned_offset + len > self.memory.len) {
            return null;
        }

        self.offset = aligned_offset + len;
        if (self.offset > self.peak_offset) {
            self.peak_offset = self.offset;
        }

        return self.memory[aligned_offset..].ptr;
    }

    pub fn reset(self: *Self) void {
        self.offset = 0;
    }

    pub fn remaining(self: Self) usize {
        return self.memory.len - self.offset;
    }

    pub fn used(self: Self) usize {
        return self.offset;
    }
};

pub const SlabAllocator = struct {
    slab_size: usize,
    alignment: usize,
    slabs: std.ArrayListUnmanaged([]u8),
    free_lists: std.AutoHashMapUnmanaged(usize, std.ArrayListUnmanaged(usize)),
    current_slab_offset: usize,
    current_slab_index: usize,

    const Self = @This();

    pub fn init(slab_size: usize, alignment: usize) Self {
        return .{
            .slab_size = slab_size,
            .alignment = alignment,
            .slabs = .{},
            .free_lists = .{},
            .current_slab_offset = 0,
            .current_slab_index = 0,
        };
    }

    pub fn deinit(self: *Self, allocator: Allocator) void {
        for (self.slabs.items) |slab| {
            allocator.free(slab);
        }
        self.slabs.deinit(allocator);
        self.free_lists.deinit(allocator);
    }

    pub fn allocator(self: *Self) Allocator {
        return .{
            .ptr = self,
            .vtable = &.{
                .alloc = allocFn,
                .resize = resizeFn,
                .free = freeFn,
            },
        };
    }

    fn allocFn(
        self: *Allocator,
        len: usize,
        log2_align: u8,
        ret_addr: usize,
    ) ?[*]u8 {
        _ = log2_align;
        _ = ret_addr;
        const self_ptr = @fieldParentPtr(Self, "allocator", self);
        return self_ptr.alloc(len);
    }

    fn resizeFn(
        self: *Allocator,
        buf: []u8,
        log2_align: u8,
        new_len: usize,
        ret_addr: usize,
    ) bool {
        _ = self;
        _ = buf;
        _ = log2_align;
        _ = new_len;
        _ = ret_addr;
        return false;
    }

    fn freeFn(
        self: *Allocator,
        buf: []u8,
        log2_align: u8,
        ret_addr: usize,
    ) void {
        _ = self;
        _ = buf;
        _ = log2_align;
        _ = ret_addr;
    }

    pub fn alloc(self: *Self, size: usize) ?[*]u8 {
        assert(size <= self.slab_size);

        const aligned_size = alignForward(size, self.alignment);

        const free_list = self.free_lists.get(aligned_size);
        if (free_list) |fl| {
            if (fl.items.len > 0) {
                const offset = fl.pop();
                return self.slabs.items[self.current_slab_index][offset..].ptr;
            }
        }

        if (self.current_slab_offset + aligned_size > self.slabs.items[self.current_slab_index].len) {
            try self.allocateSlab();
        }

        const offset = self.current_slab_offset;
        self.current_slab_offset += aligned_size;
        return self.slabs.items[self.current_slab_index][offset..].ptr;
    }

    fn allocateSlab(self: *Self) !void {
        const slab = try std.heap.page_allocator.alloc(u8, self.slab_size);
        errdefer std.heap.page_allocator.free(slab);

        try self.slabs.append(std.heap.page_allocator, slab);
        self.current_slab_index = self.slabs.items.len - 1;
        self.current_slab_offset = 0;
    }

    pub fn getStats(self: Self) SlabStats {
        var total_size: usize = 0;
        var used_size: usize = 0;
        var free_count: usize = 0;

        for (self.slabs.items, 0..) |slab, i| {
            total_size += slab.len;
            if (i == self.current_slab_index) {
                used_size += self.current_slab_offset;
            } else {
                used_size += slab.len;
            }
        }

        var it = self.free_lists.iterator();
        while (it.next()) |entry| {
            free_count += entry.value_ptr.items.len;
        }

        return .{
            .total_size = total_size,
            .used_size = used_size,
            .free_count = free_count,
            .slab_count = self.slabs.items.len,
        };
    }

    const SlabStats = struct {
        total_size: usize,
        used_size: usize,
        free_count: usize,
        slab_count: usize,

        pub fn utilization(self: SlabStats) f64 {
            if (self.total_size == 0) return 0;
            return @as(f64, @floatFromInt(self.used_size)) / @as(f64, @floatFromInt(self.total_size));
        }
    };
};

pub const LeakDetectorAllocator = struct {
    child_allocator: Allocator,
    allocations: std.AutoHashMapUnmanaged(usize, AllocationInfo),
    leak_count: usize,
    peak_usage: usize,
    current_usage: usize,

    const Self = @This();

    const AllocationInfo = struct {
        size: usize,
        ret_addr: usize,
        alignment: usize,
    };

    pub fn init(child_allocator: Allocator) Self {
        return .{
            .child_allocator = child_allocator,
            .allocations = .{},
            .leak_count = 0,
            .peak_usage = 0,
            .current_usage = 0,
        };
    }

    pub fn deinit(self: *Self, allocator: Allocator) void {
        self.reportLeaks(allocator);
        self.allocations.deinit(allocator);
    }

    pub fn allocator(self: *Self) Allocator {
        return .{
            .ptr = self,
            .vtable = &.{
                .alloc = allocFn,
                .resize = resizeFn,
                .free = freeFn,
            },
        };
    }

    fn allocFn(
        self: *Allocator,
        len: usize,
        log2_align: u8,
        ret_addr: usize,
    ) ?[*]u8 {
        const self_ptr = @fieldParentPtr(Self, "allocator", self);
        const ptr = self_ptr.child_allocator.rawAlloc(len, log2_align, ret_addr);

        if (ptr) |p| {
            const addr = @intFromPtr(p);
            self_ptr.allocations.put(
                std.heap.page_allocator,
                addr,
                .{ .size = len, .ret_addr = ret_addr, .alignment = 1 << log2_align },
            ) catch return null;

            self_ptr.current_usage += len;
            if (self_ptr.current_usage > self_ptr.peak_usage) {
                self_ptr.peak_usage = self_ptr.current_usage;
            }
        }

        return ptr;
    }

    fn resizeFn(
        self: *Allocator,
        buf: []u8,
        log2_align: u8,
        new_len: usize,
        ret_addr: usize,
    ) bool {
        const self_ptr = @fieldParentPtr(Self, "allocator", self);
        const old_addr = @intFromPtr(buf.ptr);

        if (self_ptr.child_allocator.rawResize(buf, log2_align, new_len, ret_addr)) {
            if (new_len < buf.len) {
                const freed = buf.len - new_len;
                self_ptr.current_usage -= freed;
            }
            if (self_ptr.allocations.getPtr(old_addr)) |info| {
                info.size = new_len;
            }
            return true;
        }
        return false;
    }

    fn freeFn(
        self: *Allocator,
        buf: []u8,
        log2_align: u8,
        ret_addr: usize,
    ) void {
        const self_ptr = @fieldParentPtr(Self, "allocator", self);
        const addr = @intFromPtr(buf.ptr);

        self_ptr.current_usage -= buf.len;
        _ = self_ptr.allocations.remove(addr);
        self_ptr.child_allocator.rawFree(buf, log2_align, ret_addr);
    }

    pub fn reportLeaks(self: Self, allocator: Allocator) void {
        if (self.allocations.count() == 0) {
            std.debug.print("No memory leaks detected!\n", .{});
            return;
        }

        std.debug.print("Memory leak report:\n", .{});
        std.debug.print("  Peak usage: {d} bytes\n", .{self.peak_usage});
        std.debug.print("  Current usage: {d} bytes\n", .{self.current_usage});
        std.debug.print("  Leaked allocations: {d}\n", .{self.allocations.count()});

        var it = self.allocations.iterator();
        while (it.next()) |entry| {
            const info = entry.value_ptr;
            std.debug.print("  - {d} bytes at 0x{x}, alignment={d}\n", .{
                info.size,
                entry.key_ptr.*,
                info.alignment,
            });
        }
    }

    pub fn getStats(self: Self) LeakStats {
        return .{
            .peak_usage = self.peak_usage,
            .current_usage = self.current_usage,
            .leaked_allocations = self.allocations.count(),
        };
    }

    const LeakStats = struct {
        peak_usage: usize,
        current_usage: usize,
        leaked_allocations: usize,
    };
};

pub fn alignedAlloc(
    allocator: Allocator,
    alignment: usize,
    size: usize,
) ![]u8 {
    assert(math.isPowerOfTwo(alignment));
    assert(alignment >= @alignOf(usize));

    const full_size = size + alignment;
    const unaligned = try allocator.alignedAlloc(u8, @alignOf(usize), full_size);

    const aligned_ptr = alignForward(@intFromPtr(unaligned.ptr), alignment);
    const adjustment = aligned_ptr - @intFromPtr(unaligned.ptr);

    if (adjustment > 0) {
        const adjusted_slice = unaligned[adjustment..][0..size];
        @memcpy(adjusted_slice.ptr - adjustment, &[_]u8{0} ** adjustment);
        return adjusted_slice;
    }

    return unaligned[0..size];
}

pub fn alignedFree(allocator: Allocator, aligned_ptr: [*]u8, alignment: usize, size: usize) void {
    assert(math.isPowerOfTwo(alignment));

    const addr = @intFromPtr(aligned_ptr);
    const original_ptr = @ptrFromInt(addr - alignment);
    const full_size = size + alignment;

    allocator.free(original_ptr[0..full_size]);
}

pub const MemoryMapping = struct {
    data: []u8,
    size: usize,
    fd: isize,

    const Self = @This();

    pub fn map(size: usize) !Self {
        assert(size > 0);
        assert(size % PageSize == 0);

        switch (builtin.os.tag) {
            .linux, .freebsd, .netbsd, .openbsd => return mapPosix(size),
            .windows => return mapWindows(size),
            .macos => return mapPosix(size),
            else => @compileError("Memory mapping not supported on this platform"),
        }
    }

    fn mapPosix(size: usize) !Self {
        const fd = std.c.syscall3(
            std.c.linux.SYS_mmap,
            0,
            size,
            @intFromEnum(std.c.PROT.READ | std.c.PROT.WRITE),
            @intFromEnum(std.c.MAP.ANONYMOUS | std.c.MAP.PRIVATE),
            -1,
            0,
        );

        if (@as(isize, @intCast(fd)) == -1) {
            return error.MappingFailed;
        }

        return .{
            .data = @as([*]u8, @ptrFromInt(@as(usize, @intCast(fd))))[0..size],
            .size = size,
            .fd = -1,
        };
    }

    fn mapWindows(size: usize) !Self {
        const handle = std.c.windows.VirtualAlloc(
            null,
            size,
            @intFromEnum(std.c.windows.MEM_COMMIT | std.c.windows.MEM_RESERVE),
            @intFromEnum(std.c.windows.PAGE_READWRITE),
        );

        if (handle == null) {
            return error.MappingFailed;
        }

        return .{
            .data = @as([*]u8, @ptrFromInt(@as(usize, @intFromPtr(handle))))[0..size],
            .size = size,
            .fd = -1,
        };
    }

    pub fn unmap(self: *Self) void {
        switch (builtin.os.tag) {
            .linux, .freebsd, .netbsd, .openbsd => {
                _ = std.c.syscall3(
                    std.c.linux.SYS_munmap,
                    @intFromPtr(self.data.ptr),
                    self.size,
                );
            },
            .windows => {
                _ = std.c.windows.VirtualFree(
                    @ptrFromInt(@intFromPtr(self.data.ptr)),
                    0,
                    @intFromEnum(std.c.windows.MEM_RELEASE),
                );
            },
            .macos => {
                _ = std.c.syscall3(
                    std.c.linux.SYS_munmap,
                    @intFromPtr(self.data.ptr),
                    self.size,
                );
            },
            else => {},
        }
        self.data = &.{};
        self.size = 0;
    }

    pub fn protect(self: []u8, readable: bool, writable: bool, executable: bool) !void {
        const prot = (@intFromBool(readable) * @intFromEnum(std.c.PROT.READ)) |
            (@intFromBool(writable) * @intFromEnum(std.c.PROT.WRITE)) |
            (@intFromBool(executable) * @intFromEnum(std.c.PROT.EXEC));

        switch (builtin.os.tag) {
            .linux, .freebsd, .netbsd, .openbsd => {
                const result = std.c.syscall3(
                    std.c.linux.SYS_mprotect,
                    @intFromPtr(self.ptr),
                    self.len,
                    prot,
                );
                if (result != 0) return error.ProtectionFailed;
            },
            .windows => {
                var old_protect: std.c.windows.DWORD = 0;
                const success = std.c.windows.VirtualProtect(
                    @ptrFromInt(@intFromPtr(self.ptr)),
                    self.len,
                    prot,
                    &old_protect,
                );
                if (success == 0) return error.ProtectionFailed;
            },
            .macos => {
                const result = std.c.syscall3(
                    std.c.linux.SYS_mprotect,
                    @intFromPtr(self.ptr),
                    self.len,
                    prot,
                );
                if (result != 0) return error.ProtectionFailed;
            },
            else => return error.ProtectionFailed,
        }
    }

    pub fn sync(self: []u8) !void {
        switch (builtin.os.tag) {
            .linux, .freebsd, .netbsd, .openbsd => {
                const result = std.c.syscall3(
                    std.c.linux.SYS_msync,
                    @intFromPtr(self.ptr),
                    self.len,
                    @intFromEnum(std.c.MS_SYNC),
                );
                if (result != 0) return error.SyncFailed;
            },
            .windows => {},
            .macos => {
                const result = std.c.syscall3(
                    std.c.linux.SYS_msync,
                    @intFromPtr(self.ptr),
                    self.len,
                    @intFromEnum(std.c.MS_SYNC),
                );
                if (result != 0) return error.SyncFailed;
            },
            else => return error.SyncFailed,
        }
    }
};

pub const ObjectPool = struct {
    const Node = struct {
        next: ?*Node,
        data: []u8,
    };

    allocator: Allocator,
    object_size: usize,
    alignment: usize,
    free_list: ?*Node,
    total_allocated: usize,
    pool: []u8,
    pool_offset: usize,

    const Self = @This();

    pub fn init(allocator: Allocator, object_size: usize, alignment: usize, pool_size: usize) !Self {
        const aligned_object_size = alignForward(object_size, alignment);
        const node_size = aligned_object_size + @sizeOf(usize);

        assert(pool_size >= node_size);

        const pool = try allocator.alignedAlloc(u8, @alignOf(Node), pool_size);
        errdefer allocator.free(pool);

        return .{
            .allocator = allocator,
            .object_size = aligned_object_size,
            .alignment = alignment,
            .free_list = null,
            .total_allocated = 0,
            .pool = pool,
            .pool_offset = 0,
        };
    }

    pub fn deinit(self: *Self) void {
        self.allocator.free(self.pool);
    }

    pub fn acquire(self: *Self) ![*]u8 {
        if (self.free_list) |node| {
            self.free_list = node.next;
            self.total_allocated += 1;
            return node.data.ptr;
        }

        const node_size = self.object_size + @sizeOf(usize);
        if (self.pool_offset + node_size > self.pool.len) {
            return error.OutOfMemory;
        }

        const offset = self.pool_offset;
        self.pool_offset += node_size;

        const ptr = self.pool[offset..][0..self.object_size].ptr;
        self.total_allocated += 1;
        return ptr;
    }

    pub fn release(self: *Self, ptr: [*]u8) void {
        const offset = @intFromPtr(ptr) - @intFromPtr(self.pool.ptr);
        assert(offset >= 0 and offset < self.pool_offset);

        const node_ptr = @as([*]Node, @ptrFromInt(@intFromPtr(ptr) - @sizeOf(usize)));
        node_ptr.next = self.free_list;
        self.free_list = node_ptr;
        self.total_allocated -= 1;
    }

    pub fn getStats(self: Self) PoolStats {
        var in_use: usize = 0;
        var free: usize = 0;

        var node = self.free_list;
        while (node) |n| : (node = n.next) {
            free += 1;
        }

        in_use = self.total_allocated - free;

        return .{
            .total_pool_size = self.pool.len,
            .used_size = self.pool_offset,
            .object_size = self.object_size,
            .in_use = in_use,
            .available = free,
        };
    }

    const PoolStats = struct {
        total_pool_size: usize,
        used_size: usize,
        object_size: usize,
        in_use: usize,
        available: usize,

        pub fn utilization(self: PoolStats) f64 {
            if (self.total_pool_size == 0) return 0;
            return @as(f64, @floatFromInt(self.used_size)) / @as(f64, @floatFromInt(self.total_pool_size));
        }
    };
};

pub const StackBuffer = struct {
    data: []u8,
    len: usize,

    const Self = @This();

    pub fn init(buffer: []u8) Self {
        return .{ .data = buffer, .len = 0 };
    }

    pub fn write(self: *Self, bytes: []const u8) !void {
        if (self.len + bytes.len > self.data.len) {
            return error.BufferOverflow;
        }
        @memcpy(self.data[self.len..][0..bytes.len], bytes);
        self.len += bytes.len;
    }

    pub fn clear(self: *Self) void {
        self.len = 0;
    }

    pub fn slice(self: Self) []u8 {
        return self.data[0..self.len];
    }

    pub fn remaining(self: Self) usize {
        return self.data.len - self.len;
    }

    pub fn isFull(self: Self) bool {
        return self.len == self.data.len;
    }

    pub fn isEmpty(self: Self) bool {
        return self.len == 0;
    }
};

test "BumpAllocator basic allocation" {
    var buffer: [1024]u8 = undefined;
    var bump = BumpAllocator.init(&buffer);

    const a = bump.alloc(16, 0);
    try expect(a != null);

    const b = bump.alloc(32, 0);
    try expect(b != null);

    try expect(bump.offset == 48);
}

test "BumpAllocator reset" {
    var buffer: [1024]u8 = undefined;
    var bump = BumpAllocator.init(&buffer);

    _ = bump.alloc(100, 0);
    try expect(bump.offset == 100);

    bump.reset();
    try expect(bump.offset == 0);

    _ = bump.alloc(50, 0);
    try expect(bump.offset == 50);
}

test "BumpAllocator alignment" {
    var buffer: [1024]u8 = undefined;
    var bump = BumpAllocator.init(&buffer);

    _ = bump.alloc(1, 3);
    const addr1 = @intFromPtr(bump.alloc(1, 4));
    const addr2 = @intFromPtr(bump.alloc(1, 3));

    try expect(isAligned(addr1, 16));
    try expect(isAligned(addr2, 8));
}

test "StackBuffer" {
    var buffer: [64]u8 = undefined;
    var stack = StackBuffer.init(&buffer);

    try stack.write("hello");
    try expect(stack.len == 5);
    try expect(std.mem.eql(u8, stack.slice(), "hello"));

    try stack.write(" world");
    try expect(stack.len == 11);

    stack.clear();
    try expect(stack.isEmpty());
}

test "alignedForward and alignBackward" {
    try expect(alignForward(0, 8) == 0);
    try expect(alignForward(1, 8) == 8);
    try expect(alignForward(8, 8) == 8);
    try expect(alignForward(15, 8) == 16);

    try expect(alignBackward(0, 8) == 0);
    try expect(alignBackward(1, 8) == 0);
    try expect(alignBackward(8, 8) == 8);
    try expect(alignBackward(15, 8) == 8);
}

test "isAligned" {
    try expect(isAligned(0, 8));
    try expect(isAligned(8, 8));
    try expect(isAligned(16, 8));
    try expect(!isAligned(1, 8));
    try expect(!isAligned(7, 8));
    try expect(!isAligned(15, 8));
}
