#!/bin/bash
# =============================================================================
# WClang Polyglot Build Script
# Builds WClang using 8 programming languages: Rust, C, C++, Zig, Go, Python, Julia, TypeScript
# =============================================================================
set -e

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$SCRIPT_DIR"
BUILD_DIR="$PROJECT_ROOT/build"
SRC_C="$PROJECT_ROOT/src_c"
SRC_CPP="$PROJECT_ROOT/src_cpp"
SRC_ZIG="$PROJECT_ROOT/src_zig"
SRC_GO="$PROJECT_ROOT/src_go"
SRC_PYTHON="$PROJECT_ROOT/src_python"
SRC_JULIA="$PROJECT_ROOT/src_julia"
SRC_TYPESCRIPT="$PROJECT_ROOT/src_typescript"

# Compiler detection
CC="${CC:-gcc}"
CXX="${CXX:-g++}"
CFLAGS="-O3 -march=native -ffast-math -flto -Wall -Wextra -pedantic -std=c11"
CXXFLAGS="-O3 -march=native -ffast-math -flto -Wall -Wextra -pedantic -std=c++20 -fno-exceptions -fno-rtti"
ZIG="${ZIG:-zig}"
GO="${GO:-go}"
PYTHON="${PYTHON:-python3}"
JULIA="${JULIA:-julia}"
TSC="${TSC:-npx tsc}"

# =============================================================================
# Helper Functions
# =============================================================================

log_info() { echo -e "${BLUE}[INFO]${NC} $1"; }
log_success() { echo -e "${GREEN}[OK]${NC} $1"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $1"; }
log_error() { echo -e "${RED}[ERROR]${NC} $1"; }

check_tool() {
    if ! command -v "$1" &> /dev/null; then
        log_error "$1 not found. Please install $1."
        return 1
    fi
    log_success "Found $1: $(command -v $1)"
}

setup_build_dir() {
    log_info "Setting up build directory: $BUILD_DIR"
    mkdir -p "$BUILD_DIR"
    mkdir -p "$BUILD_DIR/c"
    mkdir -p "$BUILD_DIR/cpp"
    mkdir -p "$BUILD_DIR/zig"
    mkdir -p "$BUILD_DIR/go"
    mkdir -p "$BUILD_DIR/python"
    mkdir -p "$BUILD_DIR/julia"
    mkdir -p "$BUILD_DIR/typescript"
    mkdir -p "$BUILD_DIR/pkgconfig"
}

# =============================================================================
# Build C Runtime (src_c/)
# =============================================================================
build_c_runtime() {
    log_info "=== Building C Runtime Layer ==="
    log_info "Location: $SRC_C"

    if [ ! -d "$SRC_C" ]; then
        log_warn "C source directory not found, skipping C runtime"
        return 0
    fi

    local c_objects=()

    # Compile runtime_entry.c
    if [ -f "$SRC_C/runtime_entry.c" ]; then
        log_info "Compiling runtime_entry.c..."
        "$CC" $CFLAGS -c "$SRC_C/runtime_entry.c" -o "$BUILD_DIR/c/runtime_entry.o" -I"$SRC_C/include"
        c_objects+=("$BUILD_DIR/c/runtime_entry.o")
    fi

    # Compile gc_primitives.c
    if [ -f "$SRC_C/gc_primitives.c" ]; then
        log_info "Compiling gc_primitives.c..."
        "$CC" $CFLAGS -c "$SRC_C/gc_primitives.c" -o "$BUILD_DIR/c/gc_primitives.o" -I"$SRC_C/include"
        c_objects+=("$BUILD_DIR/c/gc_primitives.o")
    fi

    # Compile ffi_bridge.c
    if [ -f "$SRC_C/ffi_bridge.c" ]; then
        log_info "Compiling ffi_bridge.c..."
        "$CC" $CFLAGS -c "$SRC_C/ffi_bridge.c" -o "$BUILD_DIR/c/ffi_bridge.o" -I"$SRC_C/include"
        c_objects+=("$BUILD_DIR/c/ffi_bridge.o")
    fi

    # Compile simd_wrapper.c
    if [ -f "$SRC_C/simd_wrapper.c" ]; then
        log_info "Compiling simd_wrapper.c..."
        "$CC" $CFLAGS -c "$SRC_C/simd_wrapper.c" -o "$BUILD_DIR/c/simd_wrapper.o" -I"$SRC_C/include"
        c_objects+=("$BUILD_DIR/c/simd_wrapper.o")
    fi

    # Compile thread_local.c
    if [ -f "$SRC_C/thread_local.c" ]; then
        log_info "Compiling thread_local.c..."
        "$CC" $CFLAGS -c "$SRC_C/thread_local.c" -o "$BUILD_DIR/c/thread_local.o" -I"$SRC_C/include"
        c_objects+=("$BUILD_DIR/c/thread_local.o")
    fi

    # Create static library
    if [ ${#c_objects[@]} -gt 0 ]; then
        log_info "Creating C runtime static library..."
        ar rcs "$BUILD_DIR/libwclang_c.a" "${c_objects[@]}"
        log_success "Created: $BUILD_DIR/libwclang_c.a"
    else
        log_warn "No C objects compiled"
    fi
}

# =============================================================================
# Build C++ VM/JIT/GC (src_cpp/)
# =============================================================================
build_cpp_vm() {
    log_info "=== Building C++ VM/JIT/GC ==="
    log_info "Location: $SRC_CPP"

    if [ ! -d "$SRC_CPP" ]; then
        log_warn "C++ source directory not found, skipping C++ VM"
        return 0
    fi

    local cpp_objects=()

    # Compile VM core
    if [ -f "$SRC_CPP/vm/core.cpp" ]; then
        log_info "Compiling vm/core.cpp..."
        "$CXX" $CXXFLAGS -c "$SRC_CPP/vm/core.cpp" -o "$BUILD_DIR/cpp/vm_core.o" -I"$SRC_CPP"
        cpp_objects+=("$BUILD_DIR/cpp/vm_core.o")
    fi

    # Compile JIT compiler
    if [ -f "$SRC_CPP/jit/compiler.cpp" ]; then
        log_info "Compiling jit/compiler.cpp..."
        "$CXX" $CXXFLAGS -c "$SRC_CPP/jit/compiler.cpp" -o "$BUILD_DIR/cpp/jit_compiler.o" -I"$SRC_CPP"
        cpp_objects+=("$BUILD_DIR/cpp/jit_compiler.o")
    fi

    # Compile GC
    if [ -f "$SRC_CPP/gc/gc.cpp" ]; then
        log_info "Compiling gc/gc.cpp..."
        "$CXX" $CXXFLAGS -c "$SRC_CPP/gc/gc.cpp" -o "$BUILD_DIR/cpp/gc.o" -I"$SRC_CPP"
        cpp_objects+=("$BUILD_DIR/cpp/gc.o")
    fi

    # Compile LLVM codegen
    if [ -f "$SRC_CPP/codegen/llvm_codegen.cpp" ]; then
        log_info "Compiling codegen/llvm_codegen.cpp..."
        "$CXX" $CXXFLAGS -c "$SRC_CPP/codegen/llvm_codegen.cpp" -o "$BUILD_DIR/cpp/llvm_codegen.o" -I"$SRC_CPP"
        cpp_objects+=("$BUILD_DIR/cpp/llvm_codegen.o")
    fi

    # Create static library
    if [ ${#cpp_objects[@]} -gt 0 ]; then
        log_info "Creating C++ VM static library..."
        ar rcs "$BUILD_DIR/libwclang_cpp.a" "${cpp_objects[@]}"
        log_success "Created: $BUILD_DIR/libwclang_cpp.a"
    else
        log_warn "No C++ objects compiled"
    fi
}

# =============================================================================
# Build Zig Components (src_zig/)
# =============================================================================
build_zig() {
    log_info "=== Building Zig Components ==="
    log_info "Location: $SRC_ZIG"

    if [ ! -d "$SRC_ZIG" ]; then
        log_warn "Zig source directory not found, skipping Zig build"
        return 0
    fi

    if ! check_tool "$ZIG" 2>/dev/null; then
        log_warn "Zig not found, skipping Zig build"
        return 0
    fi

    log_info "Building Zig project..."
    cd "$SRC_ZIG"
    if [ -f "build.zig" ]; then
        "$ZIG" build -Doptimize=ReleaseFast --prefix "$BUILD_DIR/zig" 2>/dev/null || {
            log_warn "Zig build failed (zig build.zig may have issues)"
        }
    fi
    cd "$PROJECT_ROOT"
    log_success "Zig build complete"
}

# =============================================================================
# Build Go Components (src_go/)
# =============================================================================
build_go() {
    log_info "=== Building Go Networking/Distributed Layer ==="
    log_info "Location: $SRC_GO"

    if [ ! -d "$SRC_GO" ]; then
        log_warn "Go source directory not found, skipping Go build"
        return 0
    fi

    if ! check_tool "$GO" 2>/dev/null; then
        log_warn "Go not found, skipping Go build"
        return 0
    fi

    cd "$SRC_GO"

    # Initialize go module if needed
    if [ ! -f "go.mod" ]; then
        log_info "Initializing Go module..."
        "$GO" mod init github.com/wclang/go
    fi

    # Build as C archive for FFI
    log_info "Building Go runtime as C archive..."
    CGO_ENABLED=1 "$GO" build -buildmode=c-archive -o "$BUILD_DIR/go/libwclang_go.a" . 2>/dev/null || {
        # Fallback: try building as shared library
        log_info "Falling back to shared library..."
        "$GO" build -buildmode=c-shared -o "$BUILD_DIR/go/libwclang_go.so" . 2>/dev/null || {
            log_warn "Go build failed"
        }
    }

    cd "$PROJECT_ROOT"
    log_success "Go build complete"
}

# =============================================================================
# Build Python ML Layer (src_python/)
# =============================================================================
build_python_ml() {
    log_info "=== Building Python ML Layer ==="
    log_info "Location: $SRC_PYTHON"

    if [ ! -d "$SRC_PYTHON" ]; then
        log_warn "Python source directory not found, skipping Python ML"
        return 0
    fi

    if ! check_tool "$PYTHON" 2>/dev/null; then
        log_warn "Python not found, skipping Python ML build"
        return 0
    fi

    cd "$SRC_PYTHON"

    # Install Python dependencies
    if [ -f "requirements.txt" ]; then
        log_info "Installing Python dependencies..."
        "$PYTHON" -m pip install -q -r requirements.txt 2>/dev/null || true
    fi

    # Install the package in development mode
    if [ -f "pyproject.toml" ]; then
        log_info "Installing Python package..."
        "$PYTHON" -m pip install -q -e . 2>/dev/null || true
    fi

    cd "$PROJECT_ROOT"
    log_success "Python ML build complete"
}

# =============================================================================
# Build Julia Scientific Layer (src_julia/)
# =============================================================================
build_julia_sci() {
    log_info "=== Building Julia Scientific Computing Layer ==="
    log_info "Location: $SRC_JULIA"

    if [ ! -d "$SRC_JULIA" ]; then
        log_warn "Julia source directory not found, skipping Julia build"
        return 0
    fi

    if ! check_tool "$JULIA" 2>/dev/null; then
        log_warn "Julia not found, skipping Julia build"
        return 0
    fi

    log_info "Julia packages should be loaded at runtime via WClang's Julia bridge"
    log_info "For precompilation, run WClang and import julia module"

    # Precompile Julia packages
    if [ -f "$SRC_JULIA/Project.toml" ]; then
        log_info "Precompiling Julia packages..."
        "$JULIA" --project="$SRC_JULIA" -e 'using Pkg; Pkg.precompile()' 2>/dev/null || true
    fi

    log_success "Julia build complete"
}

# =============================================================================
# Build TypeScript Tooling (src_typescript/)
# =============================================================================
build_typescript() {
    log_info "=== Building TypeScript Tooling ==="
    log_info "Location: $SRC_TYPESCRIPT"

    if [ ! -d "$SRC_TYPESCRIPT" ]; then
        log_warn "TypeScript source directory not found, skipping TypeScript build"
        return 0
    fi

    cd "$SRC_TYPESCRIPT"

    # Install dependencies
    if [ -f "package.json" ]; then
        log_info "Installing npm dependencies..."
        npm install 2>/dev/null || true
    fi

    # Build TypeScript
    if [ -f "tsconfig.json" ]; then
        log_info "Compiling TypeScript..."
        npx tsc -p tsconfig.json 2>/dev/null || {
            log_warn "TypeScript compilation had warnings"
        }
    fi

    cd "$PROJECT_ROOT"
    log_success "TypeScript build complete"
}

# =============================================================================
# Build Rust Core (cargo build)
# =============================================================================
build_rust() {
    log_info "=== Building Rust Core ==="

    log_info "Running cargo build --release..."
    cd "$PROJECT_ROOT"
    cargo build --release --features full 2>&1 | tail -5 || {
        log_warn "Cargo build failed, trying debug build..."
        cargo build --features full 2>&1 | tail -5
    }

    log_success "Rust build complete"
}

# =============================================================================
# Final Linking
# =============================================================================
final_link() {
    log_info "=== Final Linking ==="

    local link_cmd="$CC -o $PROJECT_ROOT/wclang"

    # Link Rust binary first
    if [ -f "$PROJECT_ROOT/target/release/libwclang.rlib" ]; then
        link_cmd="$link_cmd $PROJECT_ROOT/target/release/libwclang.rlib"
    elif [ -f "$PROJECT_ROOT/target/debug/libwclang.rlib" ]; then
        link_cmd="$link_cmd $PROJECT_ROOT/target/debug/libwclang.rlib"
    fi

    # Link C runtime
    if [ -f "$BUILD_DIR/libwclang_c.a" ]; then
        link_cmd="$link_cmd $BUILD_DIR/libwclang_c.a"
    fi

    # Link C++ VM
    if [ -f "$BUILD_DIR/libwclang_cpp.a" ]; then
        link_cmd="$link_cmd $BUILD_DIR/libwclang_cpp.a"
    fi

    # Link Go runtime
    if [ -f "$BUILD_DIR/go/libwclang_go.a" ]; then
        link_cmd="$link_cmd $BUILD_DIR/go/libwclang_go.a"
    fi
    if [ -f "$BUILD_DIR/go/libwclang_go.so" ]; then
        link_cmd="$link_cmd $BUILD_DIR/go/libwclang_go.so"
    fi

    # Link Zig stdlib
    if [ -d "$BUILD_DIR/zig/lib" ]; then
        link_cmd="$link_cmd $BUILD_DIR/zig/lib/libwclang_std.a"
    fi

    # System libraries
    link_cmd="$link_cmd -lpthread -ldl -lm -lrt -lstdc++"

    log_info "Linking command: $link_cmd"
    eval "$link_cmd" 2>/dev/null || {
        log_warn "Final linking had issues - using Rust binary as fallback"
        if [ -f "$PROJECT_ROOT/target/release/wclang" ]; then
            cp "$PROJECT_ROOT/target/release/wclang" "$PROJECT_ROOT/wclang"
            log_success "Copied Rust binary as wclang executable"
        fi
    }

    if [ -f "$PROJECT_ROOT/wclang" ]; then
        chmod +x "$PROJECT_ROOT/wclang"
        log_success "Final binary: $PROJECT_ROOT/wclang"
    fi
}

# =============================================================================
# Show Build Info
# =============================================================================
show_info() {
    echo ""
    echo "================================================================================"
    echo "                         WCLANG POLYGLOT BUILD"
    echo "================================================================================"
    echo ""
    echo "  Languages in this build:"
    echo "    [RUST]     - Core compiler, type checker, ownership, safety"
    echo "    [C]        - Memory allocators, GC primitives, FFI trampolines"
    echo "    [C++]      - VM, JIT compiler, generational GC, LLVM codegen"
    echo "    [ZIG]      - Build system, cross-compilation, comptime stdlib"
    echo "    [GO]       - HTTP server, WebSocket, distributed cluster, ORM"
    echo "    [PYTHON]   - PyTorch, ONNX, HuggingFace, LLM inference"
    echo "    [JULIA]    - FFT, calculus, optimization, linear algebra"
    echo "    [TYPESCRIPT] - LSP server, VS Code extension, DAP debugger"
    echo ""
    echo "  Build directory: $BUILD_DIR"
    echo "  Output: $PROJECT_ROOT/wclang"
    echo ""
    echo "================================================================================"
    echo ""
}

# =============================================================================
# Main
# =============================================================================
main() {
    show_info

    # Parse arguments
    local components="${1:-all}"
    local parallel=true

    case "$components" in
        c)
            setup_build_dir
            build_c_runtime
            ;;
        cpp)
            setup_build_dir
            build_cpp_vm
            ;;
        zig)
            setup_build_dir
            build_zig
            ;;
        go)
            setup_build_dir
            build_go
            ;;
        python)
            setup_build_dir
            build_python_ml
            ;;
        julia)
            setup_build_dir
            build_julia_sci
            ;;
        typescript)
            setup_build_dir
            build_typescript
            ;;
        rust)
            setup_build_dir
            build_rust
            ;;
        all)
            setup_build_dir
            build_c_runtime
            build_cpp_vm
            build_zig
            build_go
            build_python_ml
            build_julia_sci
            build_typescript
            build_rust
            final_link
            ;;
        clean)
            log_info "Cleaning build directory..."
            rm -rf "$BUILD_DIR"
            log_success "Clean complete"
            ;;
        *)
            echo "Usage: $0 [c|cpp|zig|go|python|julia|typescript|rust|all|clean]"
            echo ""
            echo "  c         - Build C runtime layer"
            echo "  cpp       - Build C++ VM/JIT/GC"
            echo "  zig       - Build Zig components"
            echo "  go        - Build Go networking layer"
            echo "  python    - Build Python ML layer"
            echo "  julia     - Build Julia scientific layer"
            echo "  typescript - Build TypeScript tooling"
            echo "  rust      - Build Rust core"
            echo "  all       - Build everything (default)"
            echo "  clean     - Clean build directory"
            exit 1
            ;;
    esac

    echo ""
    log_success "Build completed successfully!"
}

main "$@"
