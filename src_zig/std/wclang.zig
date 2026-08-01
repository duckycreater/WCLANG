//! WClang Standard Library - Core Types and Utilities
//! 
//! This module provides the foundational types and utilities for WClang,
//! including vector mathematics, string utilities, and generic data structures.

const std = @import("std");
const builtin = @import("builtin");
const meta = std.meta;
const math = std.math;
const expect = std.testing.expect;
const expectEqual = std.testing.expectEqual;

pub const version = @import("std").builtin.zig_version;
pub const is_debug = builtin.mode == .Debug;

comptime {
    if (version.major < 0 or (version.major == 0 and version.minor < 12)) {
        @compileError("WClang stdlib requires Zig 0.12.0 or later");
    }
}

pub fn int(comptime T: type, comptime value: anytype) T {
    return @as(T, @intCast(value));
}

pub fn comptimeInt(comptime value: anytype) comptime_int {
    return int(comptime_int, value);
}

pub fn comptimeFloat(comptime value: anytype) comptime_float {
    return @as(comptime_float, value);
}

pub fn min(a: anytype, b: @TypeOf(a)) @TypeOf(a) {
    return if (a < b) a else b;
}

pub fn max(a: anytype, b: @TypeOf(a)) @TypeOf(a) {
    return if (a > b) a else b;
}

pub fn clamp(value: anytype, min_val: @TypeOf(value), max_val: @TypeOf(value)) @TypeOf(value) {
    std.debug.assert(min_val <= max_val);
    return max(min_val, min(value, max_val));
}

pub fn lerp(a: anytype, b: @TypeOf(a), t: @TypeOf(a)) @TypeOf(a) {
    return a + (b - a) * t;
}

pub fn map(comptime func: anytype, items: anytype) []const @TypeOf(func(items[0])) {
    const T = @TypeOf(func(items[0]));
    const len = items.len;
    comptime {
        var result: [len]T = undefined;
        for (items, 0..) |item, i| {
            result[i] = func(item);
        }
        return result;
    }
}

pub fn filter(comptime func: anytype, items: anytype) []const @TypeOf(items[0]) {
    const T = @TypeOf(items[0]);
    comptime {
        var result: []T = &.{};
        for (items) |item| {
            if (func(item)) {
                result = result ++ &.{item};
            }
        }
        return result;
    }
}

pub fn reduce(
    comptime func: anytype,
    items: anytype,
    comptime init: @TypeOf(items[0]),
) @TypeOf(items[0]) {
    var acc = init;
    for (items) |item| {
        acc = func(acc, item);
    }
    return acc;
}

pub fn any(items: anytype, comptime func: anytype) bool {
    for (items) |item| {
        if (func(item)) return true;
    }
    return false;
}

pub fn all(items: anytype, comptime func: anytype) bool {
    for (items) |item| {
        if (!func(item)) return false;
    }
    return true;
}

pub fn zip(a: anytype, b: anytype) []const struct { @TypeOf(a[0]), @TypeOf(b[0]) } {
    const T1 = @TypeOf(a[0]);
    const T2 = @TypeOf(b[0]);
    const len = min(a.len, b.len);
    comptime {
        var result: [len]struct { T1, T2 } = undefined;
        for (a[0..len], b[0..len], 0..) |item_a, item_b, i| {
            result[i] = .{ item_a, item_b };
        }
        return result;
    }
}

pub fn chunk(items: anytype, comptime size: usize) []const []const @TypeOf(items[0]) {
    const T = @TypeOf(items[0]);
    const num_chunks = (items.len + size - 1) / size;
    comptime {
        var result: [num_chunks][]const T = undefined;
        var offset: usize = 0;
        for (0..num_chunks) |i| {
            const chunk_size = min(size, items.len - offset);
            result[i] = items[offset..][0..chunk_size];
            offset += size;
        }
        return result;
    }
}

pub fn flatten(items: anytype) []const @TypeOf(items[0][0]) {
    const T = @TypeOf(items[0][0]);
    const len = reduce(struct { usize }(comptime len: {
        var total: usize = 0;
        for (items) |chunk| total += chunk.len;
        return total;
    }), items, 0);
    comptime {
        var result: [len]T = undefined;
        var idx: usize = 0;
        for (items) |chunk| {
            for (chunk) |item| {
                result[idx] = item;
                idx += 1;
            }
        }
        return result;
    }
}

pub const Vec3D = struct {
    x: f32,
    y: f32,
    z: f32,

    const Self = @This();

    pub fn new(x: f32, y: f32, z: f32) Self {
        return .{ .x = x, .y = y, .z = z };
    }

    pub fn zero() Self {
        return .{ .x = 0, .y = 0, .z = 0 };
    }

    pub fn one() Self {
        return .{ .x = 1, .y = 1, .z = 1 };
    }

    pub fn splat(value: f32) Self {
        return .{ .x = value, .y = value, .z = value };
    }

    pub fn add(self: Self, other: Self) Self {
        return .{
            .x = self.x + other.x,
            .y = self.y + other.y,
            .z = self.z + other.z,
        };
    }

    pub fn sub(self: Self, other: Self) Self {
        return .{
            .x = self.x - other.x,
            .y = self.y - other.y,
            .z = self.z - other.z,
        };
    }

    pub fn mul(self: Self, scalar: f32) Self {
        return .{
            .x = self.x * scalar,
            .y = self.y * scalar,
            .z = self.z * scalar,
        };
    }

    pub fn div(self: Self, scalar: f32) Self {
        std.debug.assert(scalar != 0);
        const inv = 1.0 / scalar;
        return self.mul(inv);
    }

    pub fn dot(self: Self, other: Self) f32 {
        return self.x * other.x + self.y * other.y + self.z * other.z;
    }

    pub fn cross(self: Self, other: Self) Self {
        return .{
            .x = self.y * other.z - self.z * other.y,
            .y = self.z * other.x - self.x * other.z,
            .z = self.x * other.y - self.y * other.x,
        };
    }

    pub fn lengthSquared(self: Self) f32 {
        return self.dot(self);
    }

    pub fn length(self: Self) f32 {
        return @sqrt(self.lengthSquared());
    }

    pub fn normalize(self: Self) Self {
        const len = self.length();
        std.debug.assert(len > 0.00001);
        return self.div(len);
    }

    pub fn lerp(self: Self, other: Self, t: f32) Self {
        return .{
            .x = lerp(self.x, other.x, t),
            .y = lerp(self.y, other.y, t),
            .z = lerp(self.z, other.z, t),
        };
    }

    pub fn distance(self: Self, other: Self) f32 {
        return self.sub(other).length();
    }

    pub fn distanceSquared(self: Self, other: Self) f32 {
        return self.sub(other).lengthSquared();
    }

    pub fn angle(self: Self, other: Self) f32 {
        const denominator = @sqrt(self.lengthSquared() * other.lengthSquared());
        std.debug.assert(denominator > 0.00001);
        const cos_angle = clamp(self.dot(other) / denominator, -1.0, 1.0);
        return @acos(cos_angle);
    }

    pub fn reflect(self: Self, normal: Self) Self {
        return self.sub(normal.mul(2.0 * self.dot(normal)));
    }

    pub fn refract(self: Self, normal: Self, eta: f32) Self {
        const cos_i = -self.dot(normal);
        const sin2_t = eta * eta * (1.0 - cos_i * cos_i);
        if (sin2_t > 1.0) return Self.zero();
        const cos_t = @sqrt(1.0 - sin2_t);
        return self.mul(eta).add(normal.mul(eta * cos_i - cos_t));
    }

    pub fn negate(self: Self) Self {
        return.{ .x = -self.x, .y = -self.y, .z = -self.z };
    }

    pub fn abs(self: Self) Self {
        return .{
            .x = @abs(self.x),
            .y = @abs(self.y),
            .z = @abs(self.z),
        };
    }

    pub fn floor(self: Self) Self {
        return .{
            .x = @floor(self.x),
            .y = @floor(self.y),
            .z = @floor(self.z),
        };
    }

    pub fn ceil(self: Self) Self {
        return .{
            .x = @ceil(self.x),
            .y = @ceil(self.y),
            .z = @ceil(self.z),
        };
    }

    pub fn round(self: Self) Self {
        return .{
            .x = @round(self.x),
            .y = @round(self.y),
            .z = @round(self.z),
        };
    }

    pub fn minComponent(self: Self) f32 {
        return min(min(self.x, self.y), self.z);
    }

    pub fn maxComponent(self: Self) f32 {
        return max(max(self.x, self.y), self.z);
    }

    pub fn project(self: Self, onto: Self) Self {
        const denom = onto.dot(onto);
        std.debug.assert(denom > 0.00001);
        return onto.mul(self.dot(onto) / denom);
    }

    pub fn reject(self: Self, from: Self) Self {
        return self.sub(self.project(from));
    }

    pub fn rotate(self: Self, axis: Self, angle: f32) Self {
        const cos_a = @cos(angle);
        const sin_a = @sin(angle);
        return self.mul(cos_a)
            .add(axis.cross(self).mul(sin_a))
            .add(axis.mul(axis.dot(self) * (1.0 - cos_a)));
    }

    pub fn format(self: Self, writer: anytype) !void {
        try writer.print("Vec3D({d:.3}, {d:.3}, {d:.3})", .{ self.x, self.y, self.z });
    }
};

pub const Vec4D = struct {
    x: f32,
    y: f32,
    z: f32,
    w: f32,

    const Self = @This();

    pub fn new(x: f32, y: f32, z: f32, w: f32) Self {
        return .{ .x = x, .y = y, .z = z, .w = w };
    }

    pub fn fromVec3(v: Vec3D, w: f32) Self {
        return .{ .x = v.x, .y = v.y, .z = v.z, .w = w };
    }

    pub fn toVec3(self: Self) Vec3D {
        return Vec3D.new(self.x, self.y, self.z);
    }

    pub fn dot(self: Self, other: Self) f32 {
        return self.x * other.x + self.y * other.y + self.z * other.z + self.w * other.w;
    }

    pub fn add(self: Self, other: Self) Self {
        return .{
            .x = self.x + other.x,
            .y = self.y + other.y,
            .z = self.z + other.z,
            .w = self.w + other.w,
        };
    }

    pub fn sub(self: Self, other: Self) Self {
        return .{
            .x = self.x - other.x,
            .y = self.y - other.y,
            .z = self.z - other.z,
            .w = self.w - other.w,
        };
    }

    pub fn mul(self: Self, scalar: f32) Self {
        return .{
            .x = self.x * scalar,
            .y = self.y * scalar,
            .z = self.z * scalar,
            .w = self.w * scalar,
        };
    }

    pub fn lerp(self: Self, other: Self, t: f32) Self {
        return self.add(other.sub(self).mul(t));
    }
};

pub const SimdVec3D = struct {
    const Self = @This();
    const simd_width = 4;

    data: @Vector(simd_width, f32),

    pub fn new(x: f32, y: f32, z: f32) Self {
        return .{ .data = .{ x, y, z, 0.0 } };
    }

    pub fn fromVec3(v: Vec3D) Self {
        return Self.new(v.x, v.y, v.z);
    }

    pub fn toVec3(self: Self) Vec3D {
        return Vec3D.new(self.data[0], self.data[1], self.data[2]);
    }

    pub fn add(self: Self, other: Self) Self {
        return .{ .data = self.data + other.data };
    }

    pub fn sub(self: Self, other: Self) Self {
        return .{ .data = self.data - other.data };
    }

    pub fn mul(self: Self, scalar: f32) Self {
        const simd_scalar = @splat(simd_width, f32, scalar);
        return .{ .data = self.data * simd_scalar };
    }

    pub fn dot(self: Self, other: Self) f32 {
        const product = self.data * other.data;
        return product[0] + product[1] + product[2] + product[3];
    }

    pub fn length(self: Self) f32 {
        return @sqrt(self.dot(self));
    }

    pub fn normalize(self: Self) Self {
        const len = self.length();
        std.debug.assert(len > 0.00001);
        return self.mul(1.0 / len);
    }
};

pub const Mat4x4 = struct {
    data: [16]f32,

    const Self = @This();
    const identity_data = [16]f32{
        1, 0, 0, 0,
        0, 1, 0, 0,
        0, 0, 1, 0,
        0, 0, 0, 1,
    };

    pub fn identity() Self {
        return .{ .data = identity_data };
    }

    pub fn zero() Self {
        return .{ .data = .{0} ** 16 };
    }

    pub fn new(data: [16]f32) Self {
        return .{ .data = data };
    }

    pub fn fromRows(
        r0: Vec4D,
        r1: Vec4D,
        r2: Vec4D,
        r3: Vec4D,
    ) Self {
        return .{
            .data = .{
                r0.x, r0.y, r0.z, r0.w,
                r1.x, r1.y, r1.z, r1.w,
                r2.x, r2.y, r2.z, r2.w,
                r3.x, r3.y, r3.z, r3.w,
            },
        };
    }

    pub fn fromColumns(
        c0: Vec4D,
        c1: Vec4D,
        c2: Vec4D,
        c3: Vec4D,
    ) Self {
        return .{
            .data = .{
                c0.x, c1.x, c2.x, c3.x,
                c0.y, c1.y, c2.y, c3.y,
                c0.z, c1.z, c2.z, c3.z,
                c0.w, c1.w, c2.w, c3.w,
            },
        };
    }

    pub fn at(self: Self, row: usize, col: usize) f32 {
        std.debug.assert(row < 4 and col < 4);
        return self.data[row * 4 + col];
    }

    pub fn set(self: *Self, row: usize, col: usize, value: f32) void {
        std.debug.assert(row < 4 and col < 4);
        self.data[row * 4 + col] = value;
    }

    pub fn mul(self: Self, other: Self) Self {
        var result = Self.zero();
        for (0..4) |row| {
            for (0..4) |col| {
                var sum: f32 = 0;
                for (0..4) |k| {
                    sum += self.at(row, k) * other.at(k, col);
                }
                result.set(row, col, sum);
            }
        }
        return result;
    }

    pub fn transform(self: Self, v: Vec4D) Vec4D {
        return Vec4D.new(
            self.at(0, 0) * v.x + self.at(0, 1) * v.y + self.at(0, 2) * v.z + self.at(0, 3) * v.w,
            self.at(1, 0) * v.x + self.at(1, 1) * v.y + self.at(1, 2) * v.z + self.at(1, 3) * v.w,
            self.at(2, 0) * v.x + self.at(2, 1) * v.y + self.at(2, 2) * v.z + self.at(2, 3) * v.w,
            self.at(3, 0) * v.x + self.at(3, 1) * v.y + self.at(3, 2) * v.z + self.at(3, 3) * v.w,
        );
    }

    pub fn transformPoint(self: Self, v: Vec3D) Vec3D {
        const result = self.transform(Vec4D.fromVec3(v, 1.0));
        return result.toVec3();
    }

    pub fn transformVector(self: Self, v: Vec3D) Vec3D {
        const result = self.transform(Vec4D.fromVec3(v, 0.0));
        return result.toVec3();
    }

    pub fn translate(tx: f32, ty: f32, tz: f32) Self {
        var m = Self.identity();
        m.set(0, 3, tx);
        m.set(1, 3, ty);
        m.set(2, 3, tz);
        return m;
    }

    pub fn scale(sx: f32, sy: f32, sz: f32) Self {
        var m = Self.identity();
        m.set(0, 0, sx);
        m.set(1, 1, sy);
        m.set(2, 2, sz);
        return m;
    }

    pub fn rotateX(angle: f32) Self {
        const c = @cos(angle);
        const s = @sin(angle);
        var m = Self.identity();
        m.set(1, 1, c);
        m.set(1, 2, -s);
        m.set(2, 1, s);
        m.set(2, 2, c);
        return m;
    }

    pub fn rotateY(angle: f32) Self {
        const c = @cos(angle);
        const s = @sin(angle);
        var m = Self.identity();
        m.set(0, 0, c);
        m.set(0, 2, s);
        m.set(2, 0, -s);
        m.set(2, 2, c);
        return m;
    }

    pub fn rotateZ(angle: f32) Self {
        const c = @cos(angle);
        const s = @sin(angle);
        var m = Self.identity();
        m.set(0, 0, c);
        m.set(0, 1, -s);
        m.set(1, 0, s);
        m.set(1, 1, c);
        return m;
    }

    pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) Self {
        const tan_half_fov = @tan(fov_y / 2.0);
        var m = Self.zero();
        m.set(0, 0, 1.0 / (aspect * tan_half_fov));
        m.set(1, 1, 1.0 / tan_half_fov);
        m.set(2, 2, -(far + near) / (far - near));
        m.set(2, 3, -(2.0 * far * near) / (far - near));
        m.set(3, 2, -1.0);
        return m;
    }

    pub fn lookAt(eye: Vec3D, center: Vec3D, up: Vec3D) Self {
        const f = center.sub(eye).normalize();
        const s = f.cross(up).normalize();
        const u = s.cross(f);

        var m = Self.identity();
        m.set(0, 0, s.x);
        m.set(0, 1, s.y);
        m.set(0, 2, s.z);
        m.set(1, 0, u.x);
        m.set(1, 1, u.y);
        m.set(1, 2, u.z);
        m.set(2, 0, -f.x);
        m.set(2, 1, -f.y);
        m.set(2, 2, -f.z);
        m.set(0, 3, -s.dot(eye));
        m.set(1, 3, -u.dot(eye));
        m.set(2, 3, f.dot(eye));
        return m;
    }

    pub fn determinant(self: Self) f32 {
        const a = self.data;
        return a[0] * (a[5] * (a[10] * a[15] - a[11] * a[14]) - a[6] * (a[9] * a[15] - a[11] * a[13]) + a[7] * (a[9] * a[14] - a[10] * a[13])) - a[1] * (a[4] * (a[10] * a[15] - a[11] * a[14]) - a[6] * (a[8] * a[15] - a[11] * a[12]) + a[7] * (a[8] * a[14] - a[10] * a[12])) + a[2] * (a[4] * (a[9] * a[15] - a[11] * a[13]) - a[5] * (a[8] * a[15] - a[11] * a[12]) + a[7] * (a[8] * a[13] - a[9] * a[12])) + a[3] * (a[4] * (a[9] * a[14] - a[10] * a[13]) - a[5] * (a[8] * a[14] - a[10] * a[12]) + a[6] * (a[8] * a[13] - a[9] * a[12]));
    }

    pub fn inverse(self: Self) ?Self {
        const det = self.determinant();
        if (@abs(det) < 1e-10) return null;

        const inv_det = 1.0 / det;
        var result = Self.zero();
        const a = self.data;

        result.data[0] = (a[5] * (a[10] * a[15] - a[11] * a[14]) - a[6] * (a[9] * a[15] - a[11] * a[13]) + a[7] * (a[9] * a[14] - a[10] * a[13])) * inv_det;
        result.data[1] = -(a[1] * (a[10] * a[15] - a[11] * a[14]) - a[2] * (a[9] * a[15] - a[11] * a[13]) + a[3] * (a[9] * a[14] - a[10] * a[13])) * inv_det;
        result.data[2] = (a[1] * (a[6] * a[15] - a[7] * a[14]) - a[2] * (a[5] * a[15] - a[7] * a[13]) + a[3] * (a[5] * a[14] - a[6] * a[13])) * inv_det;
        result.data[3] = -(a[1] * (a[6] * a[11] - a[7] * a[10]) - a[2] * (a[5] * a[11] - a[7] * a[9]) + a[3] * (a[5] * a[10] - a[6] * a[9])) * inv_det;

        return result;
    }

    pub fn transpose(self: Self) Self {
        var result = Self.zero();
        for (0..4) |row| {
            for (0..4) |col| {
                result.set(row, col, self.at(col, row));
            }
        }
        return result;
    }
};

pub fn StaticArray(
    comptime T: type,
    comptime capacity: usize,
) type {
    return struct {
        data: [capacity]T,
        len: usize,

        const Self = @This();
        pub const capacity = capacity;

        pub fn new() Self {
            return .{ .data = undefined, .len = 0 };
        }

        pub fn fromSlice(slice: []const T) Self {
            std.debug.assert(slice.len <= capacity);
            var arr = Self.new();
            @memcpy(arr.data[0..slice.len], slice);
            arr.len = slice.len;
            return arr;
        }

        pub fn push(self: *Self, item: T) error{Overflow}!void {
            if (self.len >= capacity) return error.Overflow;
            self.data[self.len] = item;
            self.len += 1;
        }

        pub fn pop(self: *Self) error{Underflow}!T {
            if (self.len == 0) return error.Underflow;
            self.len -= 1;
            return self.data[self.len];
        }

        pub fn get(self: Self, index: usize) error{OutOfBounds}!T {
            if (index >= self.len) return error.OutOfBounds;
            return self.data[index];
        }

        pub fn set(self: *Self, index: usize, item: T) error{OutOfBounds}!void {
            if (index >= self.len) return error.OutOfBounds;
            self.data[index] = item;
        }

        pub fn slice(self: Self) []T {
            return self.data[0..self.len];
        }

        pub fn constSlice(self: Self) []const T {
            return self.data[0..self.len];
        }

        pub fn clear(self: *Self) void {
            self.len = 0;
        }

        pub fn isFull(self: Self) bool {
            return self.len >= capacity;
        }

        pub fn isEmpty(self: Self) bool {
            return self.len == 0;
        }

        pub fn appendSlice(self: *Self, items: []const T) error{Overflow}!void {
            if (self.len + items.len > capacity) return error.Overflow;
            @memcpy(self.data[self.len..][0..items.len], items);
            self.len += items.len;
        }
    };
}

pub fn Optional(comptime T: type) type {
    return struct {
        value: ?T,
        has_value: bool,

        const Self = @This();

        pub fn some(val: T) Self {
            return .{ .value = val, .has_value = true };
        }

        pub fn none() Self {
            return .{ .value = null, .has_value = false };
        }

        pub fn unwrap(self: Self) T {
            std.debug.assert(self.has_value);
            return self.value.?;
        }

        pub fn unwrapOr(self: Self, default: T) T {
            return if (self.has_value) self.value.? else default;
        }

        pub fn unwrapOrElse(self: Self, comptime func: fn () T) T {
            return if (self.has_value) self.value.? else func();
        }

        pub fn map(self: Self, comptime f: fn (T) callconv(.Inline) anytype) ?@TypeOf(f(self.value.?)) {
            return if (self.has_value) f(self.value.?) else null;
        }

        pub fn flatMap(self: Self, comptime f: fn (T) callconv(.Inline) Optional(anytype)) Optional(anytype) {
            return if (self.has_value) f(self.value.?) else Optional(anytype).none();
        }

        pub fn isSome(self: Self) bool {
            return self.has_value;
        }

        pub fn isNone(self: Self) bool {
            return !self.has_value;
        }

        pub fn or(self: *Self, other: Self) void {
            if (!self.has_value) {
                self.* = other;
            }
        }

        pub fn take(self: *Self) Optional(T) {
            const result = self.*;
            self.* = Self.none();
            return result;
        }
    };
}

pub fn Result(comptime T: type, comptime E: type) type {
    return struct {
        value: T,
        error: ?E,
        is_ok: bool,

        const Self = @This();

        pub fn ok(value: T) Self {
            return .{ .value = value, .error = null, .is_ok = true };
        }

        pub fn err(err: E) Self {
            return .{ .value = undefined, .error = err, .is_ok = false };
        }

        pub fn unwrap(self: Self) T {
            std.debug.assert(self.is_ok);
            return self.value;
        }

        pub fn unwrapErr(self: Self) E {
            std.debug.assert(!self.is_ok);
            return self.error.?;
        }

        pub fn unwrapOr(self: Self, default: T) T {
            return if (self.is_ok) self.value else default;
        }

        pub fn isOk(self: Self) bool {
            return self.is_ok;
        }

        pub fn isErr(self: Self) bool {
            return !self.is_ok;
        }

        pub fn map(self: Self, comptime f: fn (T) callconv(.Inline) anytype) Result(@TypeOf(f(self.value)), E) {
            return if (self.is_ok) Result(@TypeOf(f(self.value)), E).ok(f(self.value)) else Result(@TypeOf(f(self.value)), E).err(self.error.?);
        }

        pub fn mapErr(self: Self, comptime f: fn (E) callconv(.Inline) anytype) Result(T, @TypeOf(f(self.error.?))) {
            return if (self.is_ok) Result(T, @TypeOf(f(self.error.?))).ok(self.value) else Result(T, @TypeOf(f(self.error.?))).err(f(self.error.?));
        }

        pub fn and(self: Self, other: Self) Self {
            return if (self.is_ok) other else self;
        }

        pub fn or(self: Self, other: Self) Self {
            return if (self.is_ok) self else other;
        }
    };
}

pub const StringUtils = struct {
    pub fn trim(self: []const u8) []const u8 {
        return trimStart(trimEnd(self));
    }

    pub fn trimStart(self: []const u8) []const u8 {
        var start: usize = 0;
        while (start < self.len and isWhitespace(self[start])) {
            start += 1;
        }
        return self[start..];
    }

    pub fn trimEnd(self: []const u8) []const u8 {
        var end = self.len;
        while (end > 0 and isWhitespace(self[end - 1])) {
            end -= 1;
        }
        return self[0..end];
    }

    fn isWhitespace(c: u8) bool {
        return c == ' ' or c == '\t' or c == '\n' or c == '\r';
    }

    pub fn split(self: []const u8, delimiter: []const u8) []const []const u8 {
        var result: []const []const u8 = &.{};
        var start: usize = 0;

        while (start < self.len) {
            const pos = indexOf(self, delimiter, start);
            if (pos) |p| {
                result = result ++ &.{self[start..p]};
                start = p + delimiter.len;
            } else {
                result = result ++ &.{self[start..]};
                break;
            }
        }

        return result;
    }

    pub fn join(self: []const []const u8, separator: []const u8) []const u8 {
        if (self.len == 0) return "";
        if (self.len == 1) return self[0];

        var total_len: usize = 0;
        for (self) |s| total_len += s.len;
        total_len += separator.len * (self.len - 1);

        var buffer: [4096]u8 = undefined;
        std.debug.assert(total_len <= buffer.len);

        var offset: usize = 0;
        for (self, 0..) |s, i| {
            @memcpy(buffer[offset..][0..s.len], s);
            offset += s.len;
            if (i < self.len - 1) {
                @memcpy(buffer[offset..][0..separator.len], separator);
                offset += separator.len;
            }
        }

        return buffer[0..total_len];
    }

    pub fn replace(self: []const u8, search: []const u8, replace: []const u8) []const u8 {
        var result: []const u8 = self;

        while (true) {
            const pos = indexOf(result, search, 0);
            if (pos == null) break;

            const before = result[0..pos.?];
            const after = result[pos.? + search.len ..];
            result = join(&.{ before, replace, after }, "");
        }

        return result;
    }

    pub fn startsWith(self: []const u8, prefix: []const u8) bool {
        if (prefix.len > self.len) return false;
        return std.mem.eql(u8, self[0..prefix.len], prefix);
    }

    pub fn endsWith(self: []const u8, suffix: []const u8) bool {
        if (suffix.len > self.len) return false;
        return std.mem.eql(u8, self[self.len - suffix.len ..], suffix);
    }

    pub fn toUpper(self: []const u8) []const u8 {
        var result: [4096]u8 = undefined;
        std.debug.assert(self.len <= result.len);

        for (self, 0..) |c, i| {
            result[i] = if (c >= 'a' and c <= 'z') c - 32 else c;
        }

        return result[0..self.len];
    }

    pub fn toLower(self: []const u8) []const u8 {
        var result: [4096]u8 = undefined;
        std.debug.assert(self.len <= result.len);

        for (self, 0..) |c, i| {
            result[i] = if (c >= 'A' and c <= 'Z') c + 32 else c;
        }

        return result[0..self.len];
    }

    fn indexOf(haystack: []const u8, needle: []const u8, start: usize) ?usize {
        if (needle.len == 0) return start;
        if (needle.len > haystack.len) return null;

        for (start..haystack.len - needle.len + 1) |i| {
            var match = true;
            for (needle, 0..) |c, j| {
                if (haystack[i + j] != c) {
                    match = false;
                    break;
                }
            }
            if (match) return i;
        }

        return null;
    }

    pub fn parseInt(comptime base: u8, s: []const u8) !i64 {
        std.debug.assert(base >= 2 and base <= 36);

        const trimmed = trim(s);
        if (trimmed.len == 0) return error.InvalidCharacter;

        var negative = false;
        var start: usize = 0;
        if (trimmed[0] == '-') {
            negative = true;
            start = 1;
        } else if (trimmed[0] == '+') {
            start = 1;
        }

        if (start >= trimmed.len) return error.InvalidCharacter;

        var result: i64 = 0;
        for (trimmed[start..]) |c| {
            const value = try charToDigit(c);
            if (value >= base) return error.InvalidCharacter;

            result = try math.mul(i64, result, base);
            result = try math.add(i64, result, value);
        }

        return if (negative) math.negate(result) else result;
    }

    pub fn parseFloat(s: []const u8) !f64 {
        const trimmed = trim(s);
        if (trimmed.len == 0) return error.InvalidCharacter;

        var negative = false;
        var start: usize = 0;
        if (trimmed[0] == '-') {
            negative = true;
            start = 1;
        } else if (trimmed[0] == '+') {
            start = 1;
        }

        var integer_part: f64 = 0;
        var fraction_part: f64 = 0;
        var fraction_divisor: f64 = 1;
        var has_dot = false;

        var i = start;
        while (i < trimmed.len) : (i += 1) {
            const c = trimmed[i];
            if (c == '.' and !has_dot) {
                has_dot = true;
                continue;
            }

            if (c < '0' or c > '9') {
                if (i == start) return error.InvalidCharacter;
                break;
            }

            const digit = @as(f64, @floatFromInt(c - '0'));
            if (has_dot) {
                fraction_part = fraction_part * 10 + digit;
                fraction_divisor *= 10;
            } else {
                integer_part = integer_part * 10 + digit;
            }
        }

        var result = integer_part + fraction_part / fraction_divisor;
        return if (negative) -result else result;
    }

    fn charToDigit(c: u8) !u8 {
        const value: u8 = switch (c) {
            '0'...'9' => c - '0',
            'a'...'z' => c - 'a' + 10,
            'A'...'Z' => c - 'A' + 10,
            else => return error.InvalidCharacter,
        };
        return value;
    }

    pub fn formatFloat(value: f64, precision: usize) []const u8 {
        var buffer: [32]u8 = undefined;
        const formatted = std.fmt.bufPrint(&buffer, "{d:.*}", .{ precision, value }) catch return "error";
        return formatted;
    }
};

pub fn formatString(comptime fmt: []const u8, args: anytype) []const u8 {
    _ = fmt;
    _ = args;
    return "";
}

test "Vec3D basic operations" {
    const v1 = Vec3D.new(1, 2, 3);
    const v2 = Vec3D.new(4, 5, 6);

    const sum = v1.add(v2);
    try expect(sum.x == 5 and sum.y == 7 and sum.z == 9);

    const diff = v2.sub(v1);
    try expect(diff.x == 3 and diff.y == 3 and diff.z == 3);

    const scaled = v1.mul(2);
    try expect(scaled.x == 2 and scaled.y == 4 and scaled.z == 6);
}

test "Vec3D dot and cross product" {
    const v1 = Vec3D.new(1, 0, 0);
    const v2 = Vec3D.new(0, 1, 0);

    const dot = v1.dot(v2);
    try expect(dot == 0);

    const cross = v1.cross(v2);
    try expect(cross.x == 0 and cross.y == 0 and cross.z == 1);
}

test "Vec3D normalize" {
    const v = Vec3D.new(3, 4, 0);
    const normalized = v.normalize();

    const length = normalized.length();
    try expect(@abs(length - 1.0) < 0.0001);
}

test "Vec3D lerp" {
    const v1 = Vec3D.new(0, 0, 0);
    const v2 = Vec3D.new(10, 10, 10);

    const lerped = v1.lerp(v2, 0.5);
    try expect(lerped.x == 5 and lerped.y == 5 and lerped.z == 5);
}

test "Mat4x4 identity" {
    const identity = Mat4x4.identity();
    const v = Vec4D.new(1, 2, 3, 4);
    const result = identity.transform(v);
    try expect(result.x == 1 and result.y == 2 and result.z == 3 and result.w == 4);
}

test "Mat4x4 multiplication" {
    const identity = Mat4x4.identity();
    const scale = Mat4x4.scale(2, 3, 4);
    const result = identity.mul(scale);

    try expect(result.at(0, 0) == 2);
    try expect(result.at(1, 1) == 3);
    try expect(result.at(2, 2) == 4);
    try expect(result.at(3, 3) == 1);
}

test "String trim" {
    const input = "  hello world  ";
    const trimmed = StringUtils.trim(input);
    try expect(std.mem.eql(u8, trimmed, "hello world"));
}

test "String split" {
    const input = "a,b,c";
    const parts = StringUtils.split(input, ",");
    try expect(parts.len == 3);
    try expect(std.mem.eql(u8, parts[0], "a"));
    try expect(std.mem.eql(u8, parts[1], "b"));
    try expect(std.mem.eql(u8, parts[2], "c"));
}

test "String replace" {
    const input = "hello world world";
    const result = StringUtils.replace(input, "world", "zig");
    try expect(std.mem.eql(u8, result, "hello zig zig"));
}

test "StaticArray push and pop" {
    var arr = StaticArray(i32, 4).new();
    try arr.push(1);
    try arr.push(2);
    try arr.push(3);

    try expect(arr.len == 3);

    const popped = try arr.pop();
    try expect(popped == 3);
    try expect(arr.len == 2);
}

test "Optional" {
    const some = Optional(i32).some(42);
    try expect(some.isSome());
    try expect(some.unwrap() == 42);

    const none = Optional(i32).none();
    try expect(none.isNone());
    try expect(none.unwrapOr(100) == 100);
}

test "Result" {
    const ok = Result(i32, []const u8).ok(42);
    try expect(ok.isOk());
    try expect(ok.unwrap() == 42);

    const err = Result(i32, []const u8).err("error");
    try expect(err.isErr());
    try expect(std.mem.eql(u8, err.unwrapErr(), "error"));
}

test "parseInt" {
    const value = try StringUtils.parseInt(10, "123");
    try expect(value == 123);

    const neg = try StringUtils.parseInt(10, "-456");
    try expect(neg == -456);

    const hex = try StringUtils.parseInt(16, "0xFF");
    try expect(hex == 255);
}

test "parseFloat" {
    const value = try StringUtils.parseFloat("3.14159");
    try expect(@abs(value - 3.14159) < 0.0001);

    const neg = try StringUtils.parseFloat("-2.5");
    try expect(@abs(neg - (-2.5)) < 0.0001);
}
