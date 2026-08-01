@*
    WClang Zig Build Configuration

    This build.zig orchestrates compilation of all WClang components:
    - C runtime (src_c/)
    - C++ VM/JIT/GC (src_cpp/)
    - Go networking (src_go/)
    - Zig stdlib (src_zig/std/)
*@

const std = @import("std");
const builtin = @import("builtin");
const CrossTarget = std.Build.CrossTarget;

pub fn build(b: *std.Build) void {
    // =========================================================================
    // Parse Command Line Options
    // =========================================================================
    const optimize = b.option(std.builtin.Mode, "mode", "Build mode") orelse .ReleaseFast;
    const target_str = b.option([]const u8, "target", "Target triple") orelse null;
    const enable_sanitize = b.option(bool, "sanitize", "Enable address sanitizer") orelse false;
    const enable_lto = b.option(bool, "lto", "Enable link-time optimization") orelse true;

    // Standard target options
    const target = if (target_str) |t|
        CrossTarget.parse(.{
            .arch_os_abi = t,
        }) catch {
            std.debug.print("ERROR: Invalid target triple '{s}'\n", .{t});
            std.process.exit(1);
        }
    else
        b.standardTargetOptions(.{});

    // =========================================================================
    // Create WClang Static Library
    // =========================================================================
    const lib = b.addStaticLibrary(.{
        .name = "wclang",
        .root_module = b.createModule(.{
            .source_file = .{ .path = "src_zig/std/wclang.zig" },
        }),
        .target = target,
        .optimize = optimize,
    });

    // Link libc
    lib.linkLibC();

    // =========================================================================
    // Add C Runtime Sources
    // =========================================================================
    const c_sources = &[_]std.Build.Source{
        .{ .path = "src_c/runtime_entry.c" },
        .{ .path = "src_c/gc_primitives.c" },
        .{ .path = "src_c/ffi_bridge.c" },
        .{ .path = "src_c/simd_wrapper.c" },
        .{ .path = "src_c/thread_local.c" },
    };

    for (c_sources) |src| {
        lib.addCSourceFile(src, &.{
            "-O3",
            "-march=native",
            "-ffast-math",
            if (enable_lto) "-flto" else "",
            "-Wall",
            "-Wextra",
            "-pedantic",
            "-std=c11",
        });
    }

    // =========================================================================
    // Add C++ VM/JIT/GC Sources
    // =========================================================================
    const cpp_sources = &[_]std.Build.Source{
        .{ .path = "src_cpp/vm/core.cpp" },
        .{ .path = "src_cpp/jit/compiler.cpp" },
        .{ .path = "src_cpp/gc/gc.cpp" },
        .{ .path = "src_cpp/codegen/llvm_codegen.cpp" },
    };

    for (cpp_sources) |src| {
        lib.addCSourceFile(src, &.{
            "-O3",
            "-std=c++20",
            "-march=native",
            "-ffast-math",
            if (enable_lto) "-flto" else "",
            "-fno-exceptions",
            "-fno-rtti",
            "-Wall",
            "-Wextra",
        });
    }

    lib.linkLibCpp();

    // =========================================================================
    // Add Header Search Paths
    // =========================================================================
    lib.addIncludePath(.{ .path = "src_c/include" });
    lib.addIncludePath(.{ .path = "src_cpp" });

    // =========================================================================
    // Add System Libraries
    // =========================================================================
    lib.linkSystemLibrary("pthread");
    lib.linkSystemLibrary("dl");
    lib.linkSystemLibrary("m");
    lib.linkSystemLibrary("rt");

    // =========================================================================
    // Install Targets
    // =========================================================================
    const install_lib = b.addInstallFile(.{ .artifact = lib }, "lib/libwclang.a");

    const install_step = b.addInstall(.{
        .dest_dir = .prefix,
    });

    install_step.appendAction(install_lib);

    // =========================================================================
    // Build WClang Standard Library in Zig
    // =========================================================================
    const stdlib = b.addStaticLibrary(.{
        .name = "wclang_std",
        .root_module = b.createModule(.{
            .source_file = .{ .path = "src_zig/std/wclang.zig" },
        }),
        .target = target,
        .optimize = optimize,
    });

    stdlib.linkLibC();
    stdlib.addIncludePath(.{ .path = "src_zig/std" });

    // Install stdlib
    const install_stdlib = b.addInstallFile(
        .{ .artifact = stdlib },
        "lib/libwclang_std.a",
    );

    install_step.appendAction(install_stdlib);

    // =========================================================================
    // Cross-Compilation Support
    // =========================================================================
    if (target_str != null) {
        std.debug.print(
            "Building WClang for target: {s}\n",
            .{target_str.?},
        );
    }

    // =========================================================================
    // Build Options Summary
    // =========================================================================
    std.debug.print(
        \\n=== WClang Build Configuration ===
        \\n  Mode: {s}
        \\n  Target: {s}
        \\n  LTO: {s}
        \\n  Sanitize: {s}
        \\n===================================
        \\n,
        .{
            @tagName(optimize),
            if (target_str) |t| t else @tagName(target.getOsTag()),
            if (enable_lto) "enabled" else "disabled",
            if (enable_sanitize) "enabled" else "disabled",
        },
    );
}

// =========================================================================
// Available Build Targets
// =========================================================================

pub const targets = struct {
    pub const x86_64_linux_gnu = "x86_64-unknown-linux-gnu";
    pub const x86_64_linux_musl = "x86_64-unknown-linux-musl";
    pub const x86_64_windows = "x86_64-pc-windows-gnu";
    pub const x86_64_macos = "x86_64-apple-darwin";
    pub const aarch64_linux_gnu = "aarch64-unknown-linux-gnu";
    pub const aarch64_macos = "aarch64-apple-darwin";
    pub const riscv64_linux_gnu = "riscv64-unknown-linux-gnu";
    pub const wasm32_wasi = "wasm32-wasi";
    pub const wasm64_wasi = "wasm64-wasi";
};
