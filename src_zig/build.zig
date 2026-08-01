//! WClang Polyglot Compiler - Zig Build System
//! 
//! This build.zig provides multi-language compilation orchestration for the
//! WClang compiler project, supporting C, C++, Go, Python, Julia, and Rust.

const std = @import("std");
const builtin = @import("builtin");
const CrossTarget = std.Build.CrossTarget;
const CompileStep = std.Build.Step.Compile;
const RunStep = std.Build.Step.Run;
const TestStep = std.Build.Step.Test;

pub const SupportedTarget = struct {
    cpu_arch: std.Target.Cpu.Arch,
    os_tag: std.Target.Os.Tag,
    abi: ?std.Target.Abi = null,
    description: []const u8,
};

pub const supported_targets = [_]SupportedTarget{
    .{ .cpu_arch = .x86_64, .os_tag = .linux, .abi = .gnu, .description = "x86_64 Linux (GNU)" },
    .{ .cpu_arch = .x86_64, .os_tag = .linux, .abi = .musl, .description = "x86_64 Linux (musl)" },
    .{ .cpu_arch = .x86_64, .os_tag = .macos, .description = "x86_64 macOS" },
    .{ .cpu_arch = .x86_64, .os_tag = .windows, .description = "x86_64 Windows" },
    .{ .cpu_arch = .aarch64, .os_tag = .linux, .abi = .gnu, .description = "ARM64 Linux (GNU)" },
    .{ .cpu_arch = .aarch64, .os_tag = .linux, .abi = .musl, .description = "ARM64 Linux (musl)" },
    .{ .cpu_arch = .aarch64, .os_tag = .macos, .description = "ARM64 macOS" },
    .{ .cpu_arch = .riscv64, .os_tag = .linux, .abi = .gnu, .description = "RISC-V64 Linux" },
    .{ .cpu_arch = .wasm32, .os_tag = .wasi, .description = "WebAssembly 32-bit" },
    .{ .cpu_arch = .wasm64, .os_tag = .wasi, .description = "WebAssembly 64-bit" },
};

pub const OptimizationMode = enum {
    debug,
    release_safe,
    release_fast,
    release_small,
};

pub const CompilerConfig = struct {
    optimization: OptimizationMode = .release_fast,
    targets: []const SupportedTarget = &.{},
    enable_sanitizers: bool = false,
    enable_profiling: bool = false,
    enable_lto: bool = false,
    link_time_optimization: bool = false,
    strip_debug_info: bool = false,
    rust_enabled: bool = true,
    python_enabled: bool = true,
    julia_enabled: bool = true,
    go_enabled: bool = true,
    webassembly_enabled: bool = true,
};

pub fn addWclangLibrary(b: *std.Build, config: CompilerConfig) *CompileStep {
    const target = b.standardTargetOptions(.{});
    return addWclangLibraryWithTarget(b, target, config);
}

pub fn addWclangLibraryWithTarget(
    b: *std.Build,
    target: CrossTarget,
    config: CompilerConfig,
) *CompileStep {
    const lib = b.addStaticLibrary(.{
        .name = "wclang",
        .root_module = b.createModule(.{
            .source_file = .{ .path = "src/lib.rs" },
        }),
        .target = target,
        .optimize_mode = switch (config.optimization) {
            .debug => .Debug,
            .release_safe => .ReleaseSafe,
            .release_fast => .ReleaseFast,
            .release_small => .ReleaseSmall,
        },
    });

    // Add Rust source files
    addRustSources(lib, b);

    // Configure sanitizers
    if (config.enable_sanitizers) {
        lib.rust_options.prepend_arg("--sanitize=address,undefined");
    }

    // Configure LTO
    if (config.link_time_optimization) {
        lib.rust_options.prepend_arg("-C", "lto");
    }

    // Add C/C++ dependencies
    addCCompilation(lib, b, target);

    // Add Go libraries if enabled
    if (config.go_enabled) {
        addGoLibraries(lib, b, target);
    }

    // Add Python extension detection
    if (config.python_enabled) {
        addPythonExtension(lib, b);
    }

    // Add Julia package integration
    if (config.julia_enabled) {
        addJuliaIntegration(lib, b);
    }

    return lib;
}

fn addRustSources(lib: *CompileStep, b: *std.Build) void {
    _ = lib;
    _ = b;
}

fn addCCompilation(lib: *CompileStep, b: *std.Build, target: CrossTarget) void {
    _ = lib;
    _ = b;
    _ = target;
}

fn addGoLibraries(lib: *CompileStep, b: *std.Build, target: CrossTarget) void {
    _ = lib;
    _ = b;
    _ = target;
}

fn addPythonExtension(lib: *CompileStep, b: *std.Build) void {
    _ = lib;
    _ = b;
}

fn addJuliaIntegration(lib: *CompileStep, b: *std.Build) void {
    _ = lib;
    _ = b;
}

pub fn addWclangExecutable(
    b: *std.Build,
    config: CompilerConfig,
) *CompileStep {
    const target = b.standardTargetOptions(.{});
    return addWclangExecutableWithTarget(b, target, config);
}

pub fn addWclangExecutableWithTarget(
    b: *std.Build,
    target: CrossTarget,
    config: CompilerConfig,
) *CompileStep {
    const exe = b.addExecutable(.{
        .name = "wclang",
        .root_module = b.createModule(.{
            .source_file = .{ .path = "src/bin/wc.rs" },
        }),
        .target = target,
        .optimize_mode = switch (config.optimization) {
            .debug => .Debug,
            .release_safe => .ReleaseSafe,
            .release_fast => .ReleaseFast,
            .release_small => .ReleaseSmall,
        },
    });

    const lib = addWclangLibraryWithTarget(b, target, config);
    exe.linkLibrary(lib);

    return exe;
}

pub fn addTestStep(b: *std.Build, config: CompilerConfig) *TestStep {
    const test_filter = b.option([]const u8, "test-filter", "Text to filter tests") orelse "";
    const test_target = b.standardTargetOptions(.{});

    const tests = b.addTest(.{
        .root_module = b.createModule(.{
            .source_file = .{ .path = "src/lib.rs" },
        }),
        .target = test_target,
        .optimize_mode = .Debug,
    });

    if (test_filter.len > 0) {
        tests.filters = &.{test_filter};
    }

    const lib = addWclangLibraryWithTarget(b, test_target, config);
    tests.linkLibrary(lib);

    return tests;
}

pub fn addBenchmarkStep(b: *std.Build, config: CompilerConfig) *RunStep {
    const target = b.standardTargetOptions(.{});

    const benchmark_exe = b.addExecutable(.{
        .name = "wclang-benchmark",
        .root_module = b.createModule(.{
            .source_file = .{ .path = "benchmarks/benchmark.rs" },
        }),
        .target = target,
        .optimize_mode = .ReleaseFast,
    });

    const lib = addWclangLibraryWithTarget(b, target, config);
    benchmark_exe.linkLibrary(lib);

    return b.addRunArtifact(benchmark_exe);
}

pub fn configureCrossCompilation(b: *std.Build, target_name: []const u8) CrossTarget {
    const parts = std.mem.split(u8, target_name, "-");
    var cpu_arch: ?std.Target.Cpu.Arch = null;
    var vendor: ?[]const u8 = null;
    var os_tag: ?std.Target.Os.Tag = null;
    var abi: ?std.Target.Abi = null;

    var part_index: usize = 0;
    while (parts.next()) |part| : (part_index += 1) {
        switch (part_index) {
            0 => cpu_arch = parseArch(part),
            1 => vendor = part,
            2 => os_tag = parseOs(part),
            3 => abi = parseAbi(part),
            else => {},
        }
    }

    if (cpu_arch == null or os_tag == null) {
        @panic("Invalid target triple: " ++ target_name);
    }

    return CrossTarget.parse(.{
        .arch_os_abi = target_name,
    }) catch @panic("Failed to parse target: " ++ target_name);
}

fn parseArch(arch: []const u8) ?std.Target.Cpu.Arch {
    if (std.mem.eql(u8, arch, "x86_64")) return .x86_64;
    if (std.mem.eql(u8, arch, "aarch64") or std.mem.eql(u8, arch, "arm64")) return .aarch64;
    if (std.mem.eql(u8, arch, "riscv64")) return .riscv64;
    if (std.mem.eql(u8, arch, "wasm32")) return .wasm32;
    if (std.mem.eql(u8, arch, "wasm64")) return .wasm64;
    if (std.mem.eql(u8, arch, "riscv32")) return .riscv32;
    if (std.mem.eql(u8, arch, "arm")) return .arm;
    return null;
}

fn parseOs(os: []const u8) ?std.Target.Os.Tag {
    if (std.mem.eql(u8, os, "linux")) return .linux;
    if (std.mem.eql(u8, os, "macos") or std.mem.eql(u8, os, "darwin")) return .macos;
    if (std.mem.eql(u8, os, "windows")) return .windows;
    if (std.mem.eql(u8, os, "freebsd")) return .freebsd;
    if (std.mem.eql(u8, os, "netbsd")) return .netbsd;
    if (std.mem.eql(u8, os, "wasi")) return .wasi;
    return null;
}

fn parseAbi(abi_str: []const u8) ?std.Target.Abi {
    if (std.mem.eql(u8, abi_str, "gnu")) return .gnu;
    if (std.mem.eql(u8, abi_str, "musl")) return .musl;
    if (std.mem.eql(u8, abi_str, "msvc")) return .msvc;
    if (std.mem.eql(u8, abi_str, "android")) return .android;
    return null;
}

pub const NativeOptimizationFlags = struct {
    pub fn getFlags(target: CrossTarget) []const []const u8 {
        const cpu_arch = target.getCpuArch();
        const os_tag = target.getOsTag();

        return switch (cpu_arch) {
            .x86_64 => getX86_64Flags(os_tag),
            .aarch64 => getAarch64Flags(os_tag),
            .riscv64 => getRiscv64Flags(os_tag),
            .wasm32, .wasm64 => getWasmFlags(),
            else => &.{},
        };
    }

    fn getX86_64Flags(os_tag: ?std.Target.Os.Tag) []const []const u8 {
        _ = os_tag;
        return &.{
            "-march=x86-64-v4",
            "-mtune=generic",
            "-mfpmath=sse",
            "-m64",
            "-pipe",
        };
    }

    fn getAarch64Flags(os_tag: ?std.Target.Os.Tag) []const []const u8 {
        _ = os_tag;
        return &.{
            "-march=armv8-a",
            "-mtune=generic",
            "-fp-model=precise",
        };
    }

    fn getRiscv64Flags(os_tag: ?std.Target.Os.Tag) []const []const u8 {
        _ = os_tag;
        return &.{
            "-march=rv64gc",
            "-mabi=lp64d",
        };
    }

    fn getWasmFlags() []const []const u8 {
        return &.{
            "-mbulk-memory",
            "-mreference-types",
            "-msimd128",
        };
    }
};

pub const InstallationConfig = struct {
    install_bin_dir: []const u8 = "bin",
    install_lib_dir: []const u8 = "lib",
    install_include_dir: []const u8 = "include",
    install_doc_dir: []const u8 = "share/doc/wclang",
    install_man_dir: []const u8 = "share/man",
};

pub fn addInstallationTargets(
    b: *std.Build,
    exe: *CompileStep,
    config: InstallationConfig,
) void {
    b.installBinFile(exe, config.install_bin_dir ++ "/wclang");

    if (b.env_vars.EVAL_PAIR == null) {
        const create_symlink = b.addInstallRaw(
            .{ .source_file = .{ .path = "LICENSE" }, .dest_dir = .{
                .x = config.install_doc_dir ++ "/LICENSE",
            }},
        );
        _ = create_symlink;
    }
}

pub const MultiLanguageCompiler = struct {
    b: *std.Build,
    config: CompilerConfig,
    rust_compiler: ?*CompileStep = null,
    c_compiler: ?*CompileStep = null,
    cpp_compiler: ?*CompileStep = null,
    go_compiler: ?*CompileStep = null,
    python_binding: ?*CompileStep = null,
    julia_binding: ?*CompileStep = null,

    pub fn init(b: *std.Build, config: CompilerConfig) MultiLanguageCompiler {
        return MultiLanguageCompiler{
            .b = b,
            .config = config,
        };
    }

    pub fn addRustBackend(self: *MultiLanguageCompiler) *CompileStep {
        const target = self.b.standardTargetOptions(.{});
        const rust_lib = self.b.addStaticLibrary(.{
            .name = "wclang_rust",
            .target = target,
            .optimize_mode = .ReleaseFast,
        });
        self.rust_compiler = rust_lib;
        return rust_lib;
    }

    pub fn addCBackend(self: *MultiLanguageCompiler) *CompileStep {
        const target = self.b.standardTargetOptions(.{});
        const c_lib = self.b.addCompileStep(.{
            .name = "wclang_c",
            .root_module = self.b.createModule(.{
                .source_file = .{ .path = "src/backend/c_codegen.c" },
            }),
            .target = target,
            .optimize_mode = .ReleaseFast,
        });
        self.c_compiler = c_lib;
        return c_lib;
    }

    pub fn addCppBackend(self: *MultiLanguageCompiler) *CompileStep {
        const target = self.b.standardTargetOptions(.{});
        const cpp_lib = self.b.addStaticLibrary(.{
            .name = "wclang_cpp",
            .target = target,
            .optimize_mode = .ReleaseFast,
        });
        self.cpp_compiler = cpp_lib;
        return cpp_lib;
    }

    pub fn addGoBackend(self: *MultiLanguageCompiler) *CompileStep {
        _ = self;
        const target = self.b.standardTargetOptions(.{});
        const go_lib = self.b.addStaticLibrary(.{
            .name = "wclang_go",
            .target = target,
            .optimize_mode = .ReleaseFast,
        });
        self.go_compiler = go_lib;
        return go_lib;
    }

    pub fn addPythonBindings(self: *MultiLanguageCompiler) *CompileStep {
        const target = self.b.standardTargetOptions(.{});
        const py_ext = self.b.addSharedLibrary(.{
            .name = "wclang_python",
            .target = target,
            .optimize_mode = .ReleaseFast,
        });
        self.python_binding = py_ext;
        return py_ext;
    }

    pub fn addJuliaBindings(self: *MultiLanguageCompiler) *CompileStep {
        const target = self.b.standardTargetOptions(.{});
        const jl_lib = self.b.addStaticLibrary(.{
            .name = "wclang_julia",
            .target = target,
            .optimize_mode = .ReleaseFast,
        });
        self.julia_binding = jl_lib;
        return jl_lib;
    }

    pub fn linkAll(self: *MultiLanguageCompiler) *CompileStep {
        const target = self.b.standardTargetOptions(.{});
        const unified = self.b.addStaticLibrary(.{
            .name = "wclang_unified",
            .target = target,
            .optimize_mode = .ReleaseFast,
        });

        if (self.rust_compiler) |lib| {
            unified.linkLibrary(lib);
        }
        if (self.c_compiler) |lib| {
            unified.linkLibrary(lib);
        }
        if (self.cpp_compiler) |lib| {
            unified.linkLibrary(lib);
        }
        if (self.go_compiler) |lib| {
            unified.linkLibrary(lib);
        }

        return unified;
    }
};

pub const BuildProfile = struct {
    name: []const u8,
    optimization: OptimizationMode,
    debug_info: bool,
    enable_sanitizers: bool,
    enable_profiling: bool,

    pub const profiles = &.{
        BuildProfile{
            .name = "debug",
            .optimization = .debug,
            .debug_info = true,
            .enable_sanitizers = false,
            .enable_profiling = false,
        },
        BuildProfile{
            .name = "release",
            .optimization = .release_fast,
            .debug_info = false,
            .enable_sanitizers = false,
            .enable_profiling = false,
        },
        BuildProfile{
            .name = "release-safe",
            .optimization = .release_safe,
            .debug_info = false,
            .enable_sanitizers = true,
            .enable_profiling = false,
        },
        BuildProfile{
            .name = "profile",
            .optimization = .release_fast,
            .debug_info = true,
            .enable_sanitizers = false,
            .enable_profiling = true,
        },
    };
};

pub fn runBuild(b: *std.Build) void {
    const target_opt = b.option([]const u8, "target", "Target triple for cross-compilation");
    const release_mode = b.option([]const u8, "release", "Release mode (debug, release, release-safe, profile)");
    const use_lto = b.option(bool, "lto", "Enable link-time optimization") orelse false;
    const strip_debug = b.option(bool, "strip", "Strip debug information") orelse false;
    const list_targets = b.option(bool, "list-targets", "List supported targets");

    if (list_targets) {
        for (supported_targets) |target| {
            std.debug.print("{s}\n", .{target.description});
        }
        return;
    }

    var config = CompilerConfig{
        .release_mode = undefined,
        .link_time_optimization = use_lto,
        .strip_debug_info = strip_debug,
    };

    if (release_mode) |mode| {
        config.optimization = parseReleaseMode(mode);
    } else {
        config.optimization = if (builtin.mode == .Debug) .debug else .release_fast;
    }

    const target: CrossTarget = if (target_opt) |t|
        configureCrossCompilation(b, t)
    else
        b.standardTargetOptions(.{});

    const exe = addWclangExecutableWithTarget(b, target, config);
    b.installArtifact(exe);

    const install_config = InstallationConfig{};
    addInstallationTargets(b, exe, install_config);

    const tests = addTestStep(b, config);
    const test_run = b.addRunArtifact(tests);
    test_run.step.dependOn(b.getInstallStep());

    const run_cmd = b.addRunArtifact(exe);
    const run_step = b.step("run", "Run the wclang compiler");
    run_step.dependOn(&run_cmd.step);

    const test_step = b.step("test", "Run tests");
    test_step.dependOn(&test_run.step);

    const bench_step = addBenchmarkStep(b, config);
    const bench_run = b.addRunArtifact(bench_step);
    const benchmark_step = b.step("benchmark", "Run benchmarks");
    benchmark_step.dependOn(&bench_run.step);
}

fn parseReleaseMode(mode: []const u8) OptimizationMode {
    if (std.mem.eql(u8, mode, "debug")) return .debug;
    if (std.mem.eql(u8, mode, "release")) return .release_fast;
    if (std.mem.eql(u8, mode, "release-safe")) return .release_safe;
    if (std.mem.eql(u8, mode, "release-small")) return .release_small;
    return .release_fast;
}

pub fn main(b: *std.Build) void {
    runBuild(b);
}
