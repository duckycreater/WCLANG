//! WClang Cross-Compilation Support
//! 
//! This module provides comprehensive cross-compilation support including
//! target triple parsing, platform-specific overrides, and CPU feature detection.

const std = @import("std");
const builtin = @import("builtin");
const Target = std.Target;
const Cpu = Target.Cpu;
const Arch = Target.Cpu.Arch;
const Os = Target.Os;
const Abi = Target.Abi;

pub const TargetTriple = struct {
    arch: Arch,
    vendor: ?Vendor,
    os: Os,
    abi: ?Abi,

    const Self = @This();

    pub const Vendor = enum {
        apple,
        pc,
        unknown,
    };

    pub fn parse(triple: []const u8) !Self {
        var it = std.mem.split(u8, triple, "-");
        const arch_str = it.next() orelse return error.InvalidTriple;
        const vendor_str = it.next() orelse "";
        const os_str = it.next() orelse return error.InvalidTriple;
        const abi_str = it.next() orelse "";

        const arch = try parseArch(arch_str);
        const vendor = parseVendor(vendor_str);
        const os = try parseOs(os_str);
        const abi = if (abi_str.len > 0) parseAbi(abi_str) else null;

        return .{
            .arch = arch,
            .vendor = vendor,
            .os = os,
            .abi = abi,
        };
    }

    pub fn toString(self: Self, allocator: std.mem.Allocator) ![]u8 {
        var parts: [4][]const u8 = undefined;
        parts[0] = archToString(self.arch);
        parts[1] = vendorToString(self.vendor);
        parts[2] = osToString(self.os);
        parts[3] = abiToString(self.abi);

        return std.mem.join(allocator, "-", &parts);
    }

    pub fn isCompatible(self: Self, other: Self) bool {
        if (self.arch != other.arch) return false;
        if (self.os.tag != other.os.tag) return false;
        if (self.abi) |a| {
            if (other.abi) |oa| {
                return a == oa;
            }
        }
        return true;
    }

    pub fn isNative(self: Self) bool {
        return self.arch == builtin.cpu.arch and
            self.os.tag == builtin.os.tag;
    }

    fn parseArch(str: []const u8) !Arch {
        if (std.mem.eql(u8, str, "x86_64") or std.mem.eql(u8, str, "amd64")) return .x86_64;
        if (std.mem.eql(u8, str, "x86") or std.mem.eql(u8, str, "i386") or std.mem.eql(u8, str, "i686")) return .x86;
        if (std.mem.eql(u8, str, "aarch64") or std.mem.eql(u8, str, "arm64")) return .aarch64;
        if (std.mem.eql(u8, str, "arm") or std.mem.eql(u8, str, "armv7") or std.mem.eql(u8, str, "armv7l")) return .arm;
        if (std.mem.eql(u8, str, "riscv64")) return .riscv64;
        if (std.mem.eql(u8, str, "riscv32")) return .riscv32;
        if (std.mem.eql(u8, str, "wasm32")) return .wasm32;
        if (std.mem.eql(u8, str, "wasm64")) return .wasm64;
        if (std.mem.eql(u8, str, "mips64")) return .mips64;
        if (std.mem.eql(u8, str, "mips")) return .mips;
        if (std.mem.eql(u8, str, "s390x")) return .s390x;
        if (std.mem.eql(u8, str, "sparc64")) return .sparc64;
        return error.UnknownArchitecture;
    }

    fn parseVendor(str: []const u8) ?Vendor {
        if (str.len == 0) return null;
        if (std.mem.eql(u8, str, "apple")) return .apple;
        if (std.mem.eql(u8, str, "pc")) return .pc;
        if (std.mem.eql(u8, str, "unknown")) return .unknown;
        return .unknown;
    }

    fn parseOs(str: []const u8) !Os {
        const tag = std.meta.stringToEnum(Os.Tag, str) orelse return error.UnknownOs;
        return Os{ .tag = tag, .version_range = Os.VersionRange.default(tag) };
    }

    fn parseAbi(str: []const u8) ?Abi {
        return std.meta.stringToEnum(Abi, str);
    }

    fn archToString(arch: Arch) []const u8 {
        return switch (arch) {
            .x86_64 => "x86_64",
            .x86 => "x86",
            .aarch64 => "aarch64",
            .arm => "arm",
            .riscv64 => "riscv64",
            .riscv32 => "riscv32",
            .wasm32 => "wasm32",
            .wasm64 => "wasm64",
            .mips64 => "mips64",
            .mips => "mips",
            .s390x => "s390x",
            .sparc64 => "sparc64",
            else => "unknown",
        };
    }

    fn vendorToString(vendor: ?Vendor) []const u8 {
        if (vendor) |v| {
            return switch (v) {
                .apple => "apple",
                .pc => "pc",
                .unknown => "unknown",
            };
        }
        return "";
    }

    fn osToString(os: Os) []const u8 {
        return switch (os.tag) {
            inline else => |tag| @tagName(tag),
        };
    }

    fn abiToString(abi: ?Abi) []const u8 {
        if (abi) |a| {
            return switch (a) {
                .gnu => "gnu",
                .gnuabin32 => "gnuabin32",
                .gnuabixf => "gnuabixf",
                .gnux32 => "gnux32",
                .musl => "musl",
                .musleabi => "musleabi",
                .musleabihf => "musleabihf",
                .msvc => "msvc",
                .itanium => "itanium",
                .android => "android",
                .eabihf => "eabihf",
                .eabi => "eabi",
                .nacl => "nacl",
                .ohos => "ohos",
                .freebox => "freebox",
                . standalone => "standalone",
            };
        }
        return "";
    }
};

pub const PlatformOverrides = struct {
    pub const Override = struct {
        name: []const u8,
        triple: []const u8,
        flags: []const []const u8,
        linker: ?[]const u8,
    };

    pub const windows_overrides = &.{
        Override{
            .name = "windows-x64",
            .triple = "x86_64-pc-windows-msvc",
            .flags = &.{
                "-m64",
                "-D_WIN32_WINNT=0x0601",
                "-DWINVER=0x0601",
            },
            .linker = "link.exe",
        },
        Override{
            .name = "windows-x86",
            .triple = "i686-pc-windows-msvc",
            .flags = &.{
                "-m32",
                "-D_WIN32_WINNT=0x0601",
                "-DWINVER=0x0601",
            },
            .linker = "link.exe",
        },
    };

    pub const linux_overrides = &.{
        Override{
            .name = "linux-x64",
            .triple = "x86_64-unknown-linux-gnu",
            .flags = &.{
                "-m64",
                "-fPIC",
                "-D_GNU_SOURCE",
            },
            .linker = "ld",
        },
        Override{
            .name = "linux-musl-x64",
            .triple = "x86_64-unknown-linux-musl",
            .flags = &.{
                "-m64",
                "-fPIC",
                "-static",
            },
            .linker = "ld",
        },
        Override{
            .name = "linux-aarch64",
            .triple = "aarch64-unknown-linux-gnu",
            .flags = &.{
                "-fPIC",
                "-D_GNU_SOURCE",
            },
            .linker = "ld",
        },
        Override{
            .name = "linux-riscv64",
            .triple = "riscv64-unknown-linux-gnu",
            .flags = &.{
                "-fPIC",
                "-D_GNU_SOURCE",
                "-march=rv64gc",
                "-mabi=lp64d",
            },
            .linker = "ld",
        },
    };

    pub const macos_overrides = &.{
        Override{
            .name = "macos-x64",
            .triple = "x86_64-apple-darwin",
            .flags = &.{
                "-m64",
                "-fPIC",
            },
            .linker = null,
        },
        Override{
            .name = "macos-aarch64",
            .triple = "aarch64-apple-darwin",
            .flags = &.{
                "-fPIC",
            },
            .linker = null,
        },
    };

    pub const wasm_overrides = &.{
        Override{
            .name = "wasm32",
            .triple = "wasm32-unknown-unknown",
            .flags = &.{
                "-mbulk-memory",
                "-mreference-types",
                "-msimd128",
                "-matomics",
            },
            .linker = "wasm-ld",
        },
        Override{
            .name = "wasm64",
            .triple = "wasm64-unknown-unknown",
            .flags = &.{
                "-mbulk-memory",
                "-mreference-types",
                "-msimd128",
                "-matomics",
            },
            .linker = "wasm-ld",
        },
    };

    pub fn getOverride(name: []const u8) ?Override {
        const all_overrides = windows_overrides ++ linux_overrides ++ macos_overrides ++ wasm_overrides;
        for (all_overrides) |override| {
            if (std.mem.eql(u8, override.name, name)) {
                return override;
            }
        }
        return null;
    }
};

pub const MuslSupport = struct {
    pub const libc_names = &.{
        "libc.musl-x86_64.a",
        "libc.musl-aarch64.a",
        "libc.musl-riscv64.a",
        "libc.musl-arm.a",
    };

    pub const libc_paths = &.{
        "/usr/lib/x86_64-linux-musl",
        "/usr/lib/aarch64-linux-musl",
        "/usr/lib/riscv64-linux-musl",
        "/usr/lib/arm-linux-musleabi",
    };

    pub fn findMuslLibPath(allocator: std.mem.Allocator, arch: Arch) !?[]const u8 {
        for (libc_paths) |base_path| {
            const full_path = try std.fs.path.join(allocator, base_path, "libc.a");
            if (std.fs.cwd().accessable(full_path)) {
                return full_path;
            }
        }
        return null;
    }

    pub fn getMuslTriple(arch: Arch, version: []const u8) !TargetTriple {
        const triple_str = switch (arch) {
            .x86_64 => try std.fmt.allocPrint(allocator, "x86_64-unknown-linux-musl", .{}),
            .aarch64 => try std.fmt.allocPrint(allocator, "aarch64-unknown-linux-musl", .{}),
            .riscv64 => try std.fmt.allocPrint(allocator, "riscv64-unknown-linux-musl", .{}),
            .arm => try std.fmt.allocPrint(allocator, "arm-unknown-linux-musleabi", .{}),
            else => return error.UnsupportedArchitecture,
        };
        return try TargetTriple.parse(triple_str);
    }

    pub fn isMuslTriple(triple: TargetTriple) bool {
        return triple.abi == .musl;
    }

    pub const StaticLinkConfig = struct {
        sysroot: []const u8,
        libc_path: []const u8,
        crt_path: []const u8,
        use_group: bool,
    };

    pub fn getStaticLinkConfig(triple: TargetTriple, allocator: std.mem.Allocator) !StaticLinkConfig {
        if (!isMuslTriple(triple)) {
            return error.NotMuslTarget;
        }

        const sysroot = "/usr";
        const libc_path = try std.fs.path.join(allocator, sysroot, "lib");

        return .{
            .sysroot = sysroot,
            .libc_path = libc_path,
            .crt_path = try std.fs.path.join(allocator, sysroot, "lib"),
            .use_group = true,
        };
    }
};

pub const SimdFeatureDetection = struct {
    pub const Feature = enum {
        sse,
        sse2,
        sse3,
        ssse3,
        sse4_1,
        sse4_2,
        avx,
        avx2,
        avx512f,
        avx512bw,
        avx512dq,
        avx512vl,
        neon,
        neon_fp16,
        neon_fp18,
        neon_dot,
        sve,
        sve2,
        riscv_vector,
        wasm_simd128,
    };

    pub fn detectSimdFeatures(cpu: *const Cpu) SimdFeatures {
        var features = SimdFeatures{};
        const model = cpu.model;

        switch (cpu.arch) {
            .x86_64 => {
                features.sse = hasCpuFeature(model, .sse);
                features.sse2 = hasCpuFeature(model, .sse2);
                features.sse3 = hasCpuFeature(model, .sse3);
                features.ssse3 = hasCpuFeature(model, .ssse3);
                features.sse4_1 = hasCpuFeature(model, .sse4_1);
                features.sse4_2 = hasCpuFeature(model, .sse4_2);
                features.avx = hasCpuFeature(model, .avx);
                features.avx2 = hasCpuFeature(model, .avx2);
                features.avx512f = hasCpuFeature(model, .avx512f);
                features.avx512bw = hasCpuFeature(model, .avx512bw);
                features.avx512dq = hasCpuFeature(model, .avx512dq);
                features.avx512vl = hasCpuFeature(model, .avx512vl);
            },
            .aarch64, .arm => {
                features.neon = hasCpuFeature(model, .neon);
                features.neon_fp16 = hasCpuFeature(model, .fp16);
                features.neon_dot = hasCpuFeature(model, .neon);
            },
            .riscv64 => {
                features.riscv_vector = hasCpuFeature(model, .riscv_vector_ext);
            },
            .wasm32, .wasm64 => {
                features.wasm_simd128 = true;
            },
            else => {},
        }

        return features;
    }

    fn hasCpuFeature(model: *const Cpu.Model, feature: std.Target.Cpu.Feature) bool {
        inline for (model.features) |f| {
            if (f == @intFromEnum(feature)) return true;
        }
        return false;
    }

    pub const SimdFeatures = struct {
        sse: bool = false,
        sse2: bool = false,
        sse3: bool = false,
        ssse3: bool = false,
        sse4_1: bool = false,
        sse4_2: bool = false,
        avx: bool = false,
        avx2: bool = false,
        avx512f: bool = false,
        avx512bw: bool = false,
        avx512dq: bool = false,
        avx512vl: bool = false,
        neon: bool = false,
        neon_fp16: bool = false,
        neon_fp18: bool = false,
        neon_dot: bool = false,
        sve: bool = false,
        sve2: bool = false,
        riscv_vector: bool = false,
        wasm_simd128: bool = false,

        pub fn highestVectorWidth(self: SimdFeatures, arch: Arch) usize {
            return switch (arch) {
                .x86_64 => if (self.avx512f) 64 else if (self.avx2) 32 else if (self.sse) 16 else 0,
                .aarch64 => if (self.neon) 16 else 0,
                .wasm32, .wasm64 => if (self.wasm_simd128) 16 else 0,
                else => 0,
            };
        }

        pub fn hasNativeFloat16(self: SimdFeatures, arch: Arch) bool {
            return switch (arch) {
                .x86_64 => self.avx512f,
                .aarch64 => self.neon_fp16,
                else => false,
            };
        }
    };
};

pub const CpuFeatureDetection = struct {
    pub const CpuFeature = struct {
        name: []const u8,
        detected: bool,
        description: []const u8,
    };

    pub fn detectX86Features(cpu: *const Cpu) []CpuFeature {
        return &.{
            .{ .name = "fpu", .detected = true, .description = "Floating Point Unit" },
            .{ .name = "cx8", .detected = hasCpuFeature(cpu, .cx8), .description = "CMPXCHG8B instruction" },
            .{ .name = "clfsh", .detected = hasCpuFeature(cpu, .clflush), .description = "CLFLUSH instruction" },
            .{ .name = "mmx", .detected = hasCpuFeature(cpu, .mmx), .description = "MMX instructions" },
            .{ .name = "sse", .detected = hasCpuFeature(cpu, .sse), .description = "SSE instructions" },
            .{ .name = "sse2", .detected = hasCpuFeature(cpu, .sse2), .description = "SSE2 instructions" },
            .{ .name = "sse3", .detected = hasCpuFeature(cpu, .sse3), .description = "SSE3 instructions" },
            .{ .name = "ssse3", .detected = hasCpuFeature(cpu, .ssse3), .description = "SSSE3 instructions" },
            .{ .name = "sse4.1", .detected = hasCpuFeature(cpu, .sse4_1), .description = "SSE4.1 instructions" },
            .{ .name = "sse4.2", .detected = hasCpuFeature(cpu, .sse4_2), .description = "SSE4.2 instructions" },
            .{ .name = "popcnt", .detected = hasCpuFeature(cpu, .popcnt), .description = "POPCNT instruction" },
            .{ .name = "avx", .detected = hasCpuFeature(cpu, .avx), .description = "AVX instructions" },
            .{ .name = "avx2", .detected = hasCpuFeature(cpu, .avx2), .description = "AVX2 instructions" },
            .{ .name = "fma", .detected = hasCpuFeature(cpu, .fma), .description = "FMA instructions" },
            .{ .name = "bmi1", .detected = hasCpuFeature(cpu, .bmi1), .description = "BMI1 instructions" },
            .{ .name = "bmi2", .detected = hasCpuFeature(cpu, .bmi2), .description = "BMI2 instructions" },
            .{ .name = "lzcnt", .detected = hasCpuFeature(cpu, .lzcnt), .description = "LZCNT instruction" },
            .{ .name = "tzcnt", .detected = hasCpuFeature(cpu, .tzcnt), .description = "TZCNT instruction" },
        };
    }

    pub fn detectArmFeatures(cpu: *const Cpu) []CpuFeature {
        return &.{
            .{ .name = "fp", .detected = hasCpuFeature(cpu, .fp_armv8), .description = "Floating Point V8" },
            .{ .name = "fp16", .detected = hasCpuFeature(cpu, .fp16), .description = "Half-precision FP" },
            .{ .name = "neon", .detected = hasCpuFeature(cpu, .neon), .description = "NEON SIMD" },
            .{ .name = "crypto", .detected = hasCpuFeature(cpu, .crypto), .description = "Cryptography extensions" },
            .{ .name = "crc32", .detected = hasCpuFeature(cpu, .crc32), .description = "CRC32 instructions" },
        };
    }

    pub fn detectRiscvFeatures(cpu: *const Cpu) []CpuFeature {
        return &.{
            .{ .name = "m", .detected = hasCpuFeature(cpu, .riscv_m), .description = "Multiply/Divide" },
            .{ .name = "a", .detected = hasCpuFeature(cpu, .riscv_a), .description = "Atomic operations" },
            .{ .name = "f", .detected = hasCpuFeature(cpu, .riscv_f), .description = "Single-precision FP" },
            .{ .name = "d", .detected = hasCpuFeature(cpu, .riscv_d), .description = "Double-precision FP" },
            .{ .name = "c", .detected = hasCpuFeature(cpu, .riscv_c), .description = "Compressed instructions" },
            .{ .name = "v", .detected = hasCpuFeature(cpu, .riscv_vector_ext), .description = "Vector extension" },
        };
    }

    fn hasCpuFeature(cpu: *const Cpu, feature: std.Target.Cpu.Feature) bool {
        inline for (cpu.model.features) |f| {
            if (f == @intFromEnum(feature)) return true;
        }
        return false;
    }

    pub fn getCpuName(cpu: *const Cpu) []const u8 {
        return cpu.model.name;
    }
};

pub const CrossCompileConfig = struct {
    target: TargetTriple,
    sysroot: ?[]const u8,
    include_dirs: []const []const u8,
    library_dirs: []const []const u8,
    libraries: []const []const u8,
    linker_script: ?[]const u8,
    use_gold_linker: bool,
    use_lld: bool,
    strip_binaries: bool,

    pub fn forTarget(target: TargetTriple) CrossCompileConfig {
        return .{
            .target = target,
            .sysroot = null,
            .include_dirs = &.{},
            .library_dirs = &.{},
            .libraries = &.{},
            .linker_script = null,
            .use_gold_linker = false,
            .use_lld = false,
            .strip_binaries = false,
        };
    }

    pub fn withSysroot(self: *CrossCompileConfig, sysroot: []const u8) void {
        self.sysroot = sysroot;
    }

    pub fn addIncludeDir(self: *CrossCompileConfig, dir: []const u8) void {
        self.include_dirs = self.include_dirs ++ &.{dir};
    }

    pub fn addLibraryDir(self: *CrossCompileConfig, dir: []const u8) void {
        self.library_dirs = self.library_dirs ++ &.{dir};
    }

    pub fn addLibrary(self: *CrossCompileConfig, lib: []const u8) void {
        self.libraries = self.libraries ++ &.{lib};
    }

    pub fn withLinkerScript(self: *CrossCompileConfig, script: []const u8) void {
        self.linker_script = script;
    }

    pub fn enableGoldLinker(self: *CrossCompileConfig) void {
        self.use_gold_linker = true;
    }

    pub fn enableLld(self: *CrossCompileConfig) void {
        self.use_lld = true;
    }

    pub fn stripOutput(self: *CrossCompileConfig) void {
        self.strip_binaries = true;
    }

    pub fn getCompilerFlags(self: CrossCompileConfig) []const []const u8 {
        _ = self;
        return &.{};
    }

    pub fn getLinkerFlags(self: CrossCompileConfig) []const []const u8 {
        _ = self;
        return &.{};
    }
};

pub const DynamicLinkerConfig = struct {
    interpreter_path: ?[]const u8,
    rpath: []const []const u8,
    runpath: []const []const u8,
    soname: ?[]const u8,
    dynamic_linker: ?[]const u8,

    pub fn init() DynamicLinkerConfig {
        return .{
            .interpreter_path = null,
            .rpath = &.{},
            .runpath = &.{},
            .soname = null,
            .dynamic_linker = null,
        };
    }

    pub fn withInterpreter(self: *DynamicLinkerConfig, path: []const u8) void {
        self.interpreter_path = path;
    }

    pub fn addRpath(self: *DynamicLinkerConfig, path: []const u8) void {
        self.rpath = self.rpath ++ &.{path};
    }

    pub fn withSoname(self: *DynamicLinkerConfig, name: []const u8) void {
        self.soname = name;
    }

    pub fn withDynamicLinker(self: *DynamicLinkerConfig, linker: []const u8) void {
        self.dynamic_linker = linker;
    }
};

test "TargetTriple parse" {
    const triple = try TargetTriple.parse("x86_64-unknown-linux-gnu");
    try std.testing.expect(triple.arch == .x86_64);
    try std.testing.expect(triple.os.tag == .linux);
    try std.testing.expect(triple.abi.? == .gnu);
}

test "TargetTriple parse wasm" {
    const triple = try TargetTriple.parse("wasm32-unknown-unknown");
    try std.testing.expect(triple.arch == .wasm32);
    try std.testing.expect(triple.os.tag == .wasi);
}

test "TargetTriple isNative" {
    const native_triple = try TargetTriple.parse(
        switch (builtin.cpu.arch) {
            .x86_64 => switch (builtin.os.tag) {
                .linux => "x86_64-unknown-linux-gnu",
                .windows => "x86_64-pc-windows-msvc",
                .macos => "x86_64-apple-darwin",
                else => "x86_64-unknown-unknown",
            },
            .aarch64 => switch (builtin.os.tag) {
                .linux => "aarch64-unknown-linux-gnu",
                .macos => "aarch64-apple-darwin",
                else => "aarch64-unknown-unknown",
            },
            else => "x86_64-unknown-unknown",
        },
    );
    try std.testing.expect(native_triple.isNative());
}

test "SimdFeatureDetection" {
    const features = SimdFeatureDetection.detectSimdFeatures(builtin.cpu);
    _ = features;
}

test "CpuFeatureDetection" {
    const features = CpuFeatureDetection.detectX86Features(builtin.cpu);
    for (features) |f| {
        std.debug.print("Feature: {s} = {}\n", .{ f.name, f.detected });
    }
}
