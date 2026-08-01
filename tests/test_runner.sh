#!/usr/bin/env bash
# =============================================================================
# WClang Test Runner Script
#
# A cross-platform bash script wrapper for running WClang tests.
# Supports multiple backends and provides colored output.
#
# Usage:
#   ./test_runner.sh [OPTIONS]
#
# Options:
#   --suite SUITE        Test suite to run (all, quick, full, or category name)
#   --backend BACKEND    Backend to use (interpreter, jvm, native)
#   --parallel           Run tests in parallel
#   --verbose            Verbose output
#   --list               List available tests
#   --coverage           Generate coverage report
#   --report             Generate HTML report
#   --timeout SECONDS    Timeout per test (default: 60)
#   --filter PATTERN     Filter tests by name pattern
#   --help               Show this help message
#
# =============================================================================

set -euo pipefail

# =============================================================================
# Configuration
# =============================================================================

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
TESTS_DIR="$PROJECT_ROOT/tests"
EXAMPLES_DIR="$PROJECT_ROOT/examples"
BINARY_PATH="${WCLANG_BINARY:-}"

# Default configuration
SUITE="all"
BACKEND="interpreter"
PARALLEL=true
VERBOSE=false
LIST_TESTS=false
COVERAGE=false
REPORT=false
TIMEOUT=60
FILTER=""
FAIL_FAST=false

# Colors (if terminal supports it)
if [[ -t 1 ]]; then
    RED='\033[0;31m'
    GREEN='\033[0;32m'
    YELLOW='\033[0;33m'
    BLUE='\033[0;34m'
    CYAN='\033[0;36m'
    BOLD='\033[1m'
    NC='\033[0m' # No Color
else
    RED=''
    GREEN=''
    YELLOW=''
    BLUE=''
    CYAN=''
    BOLD=''
    NC=''
fi

# =============================================================================
# Helper Functions
# =============================================================================

log_info() {
    echo -e "${BLUE}[INFO]${NC} $*"
}

log_success() {
    echo -e "${GREEN}[SUCCESS]${NC} $*"
}

log_warn() {
    echo -e "${YELLOW}[WARN]${NC} $*"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $*" >&2
}

log_header() {
    echo -e "\n${BOLD}${CYAN}=== $* ===${NC}\n"
}

show_help() {
    cat << 'EOF'
WClang Test Runner

A cross-platform script for running WClang tests.

Usage:
    ./test_runner.sh [OPTIONS]

Options:
    --suite SUITE        Test suite to run (all, quick, full, or category name)
    --backend BACKEND   Backend to use (interpreter, jvm, native, wasm)
    --parallel          Run tests in parallel (default: true)
    --sequential        Run tests sequentially
    --verbose           Verbose output
    --list              List available tests only
    --coverage          Generate coverage report
    --report            Generate HTML report
    --timeout SECONDS   Timeout per test in seconds (default: 60)
    --filter PATTERN    Filter tests by name pattern
    --fail-fast         Stop on first failure
    --binary PATH       Path to wclang binary
    --help              Show this help message

Test Suites:
    all           - Run all tests (default)
    quick         - Run quick smoke tests
    full          - Run full test suite including slow tests
    syntax        - Syntax and parsing tests
    control_flow  - Control flow tests
    collections   - Collections tests
    oop           - Object-oriented tests
    enums         - Enum tests
    error_handling - Error handling tests
    builtins      - Builtin function tests
    advanced      - Advanced feature tests
    special_features - Special language feature tests
    polyglot      - Polyglot interoperability tests

Examples:
    ./test_runner.sh                      # Run all tests
    ./test_runner.sh --suite quick        # Run quick tests
    ./test_runner.sh --backend jvm        # Run with JVM backend
    ./test_runner.sh --list              # List available tests
    ./test_runner.sh --coverage --report  # Generate coverage and HTML report

Report bugs to: https://github.com/wclang/wclang/issues
EOF
}

# Detect OS
detect_os() {
    case "$(uname -s)" in
        Linux*)     echo "linux" ;;
        Darwin*)    echo "macos" ;;
        CYGWIN*)    echo "windows" ;;
        MINGW*)     echo "windows" ;;
        MSYS*)      echo "windows" ;;
        *)          echo "unknown" ;;
    esac
}

# Find wclang binary
find_binary() {
    local os="$(detect_os)"
    local search_paths=()

    # Check WCLANG_BINARY environment variable
    if [[ -n "$WCLANG_BINARY" ]]; then
        if [[ -x "$WCLANG_BINARY" ]]; then
            echo "$WCLANG_BINARY"
            return 0
        fi
    fi

    # Check common locations
    case "$os" in
        linux|macos)
            search_paths=(
                "./target/release/wclang"
                "./target/debug/wclang"
                "$PROJECT_ROOT/target/release/wclang"
                "$PROJECT_ROOT/target/debug/wclang"
                "/usr/local/bin/wclang"
                "/usr/bin/wclang"
            )
            ;;
        windows)
            search_paths=(
                "./target/release/wclang.exe"
                "./target/debug/wclang.exe"
                "$PROJECT_ROOT/target/release/wclang.exe"
                "$PROJECT_ROOT/target/debug/wclang.exe"
            )
            ;;
    esac

    for path in "${search_paths[@]}"; do
        if [[ -x "$path" ]]; then
            echo "$path"
            return 0
        fi
    done

    # Try using 'which' as fallback
    if command -v wclang &> /dev/null; then
        echo "wclang"
        return 0
    fi

    return 1
}

# Build wclang if needed
build_if_needed() {
    local binary="$1"
    local mode="${2:-release}"

    if [[ ! -x "$binary" ]]; then
        log_info "Binary not found at $binary, building..."

        cd "$PROJECT_ROOT"

        if [[ "$mode" == "release" ]]; then
            cargo build --release --all-features
        else
            cargo build --all-features
        fi

        local new_binary
        case "$(detect_os)" in
            windows) new_binary="$PROJECT_ROOT/target/$mode/wclang.exe" ;;
            *)      new_binary="$PROJECT_ROOT/target/$mode/wclang" ;;
        esac

        if [[ -x "$new_binary" ]]; then
            echo "$new_binary"
        else
            log_error "Build failed"
            return 1
        fi
    fi
}

# Count test files
count_tests() {
    local count=0
    local extensions=("wc" "WC")

    for ext in "${extensions[@]}"; do
        count=$((count + $(find "$TESTS_DIR" -maxdepth 1 -name "*.${ext}" -type f 2>/dev/null | wc -l)))
        count=$((count + $(find "$EXAMPLES_DIR" -maxdepth 1 -name "test_*.${ext}" -type f 2>/dev/null | wc -l)))
    done

    echo "$count"
}

# List available tests
list_tests() {
    log_header "Available Tests"

    local categories=(
        "syntax:Syntax Tests"
        "control_flow:Control Flow Tests"
        "collections:Collections Tests"
        "oop:Object-Oriented Tests"
        "enums:Enum Tests"
        "error_handling:Error Handling Tests"
        "builtins:Builtin Function Tests"
        "advanced:Advanced Feature Tests"
        "special_features:Special Features Tests"
        "polyglot:Polyglot Tests"
    )

    echo -e "${BOLD}Test Categories:${NC}\n"

    for cat in "${categories[@]}"; do
        IFS=':' read -r name desc <<< "$cat"
        local count=$(find "$TESTS_DIR" "$EXAMPLES_DIR" -name "test_*.wc" -type f 2>/dev/null | wc -l)
        echo -e "  ${CYAN}${name}${NC}: ${desc}"
    done

    echo ""
    log_info "Total test files: $(count_tests)"
}

# =============================================================================
# Test Execution
# =============================================================================

run_rust_tests() {
    log_header "Running Rust Unit Tests"

    cd "$PROJECT_ROOT"

    if [[ "$VERBOSE" == "true" ]]; then
        cargo test --all --all-features -- --nocapture
    else
        cargo test --all --all-features
    fi
}

run_wclang_tests() {
    log_header "Running WClang Integration Tests"

    cd "$PROJECT_ROOT"

    local binary="$BINARY_PATH"
    if [[ -z "$binary" ]]; then
        binary=$(find_binary) || {
            binary=$(build_if_needed "./target/release/wclang" "release")
        }
    fi

    export WCLANG_BINARY="$binary"

    # Build command arguments
    local cmd_args=()
    cmd_args+=("--suite" "$SUITE")
    cmd_args+=("--backend" "$BACKEND")
    cmd_args+=("--timeout" "$TIMEOUT")

    if [[ "$PARALLEL" == "true" ]]; then
        cmd_args+=("--parallel")
    else
        cmd_args+=("--sequential")
    fi

    if [[ "$VERBOSE" == "true" ]]; then
        cmd_args+=("--verbose")
    fi

    if [[ "$REPORT" == "true" ]]; then
        cmd_args+=("--report")
        cmd_args+=("--report-path" "test_report.html")
    fi

    if [[ "$COVERAGE" == "true" ]]; then
        cmd_args+=("--coverage")
    fi

    if [[ -n "$FILTER" ]]; then
        cmd_args+=("--filter" "$FILTER")
    fi

    if [[ "$FAIL_FAST" == "true" ]]; then
        cmd_args+=("--fail-fast")
    fi

    # Run tests
    if [[ -f "$TESTS_DIR/run_tests" ]]; then
        "$TESTS_DIR/run_tests" "${cmd_args[@]}"
    elif [[ -f "$TESTS_DIR/run_tests.exe" ]]; then
        "$TESTS_DIR/run_tests.exe" "${cmd_args[@]}"
    else
        # Try running with cargo
        log_info "Running tests via cargo test"

        local test_features=()
        case "$BACKEND" in
            jvm)    test_features+=("--features" "jvm") ;;
            wasm)   test_features+=("--features" "wasm") ;;
            polyglot) test_features+=("--features" "polyglot") ;;
        esac

        cargo test --test test_integration "${test_features[@]}" -- "${cmd_args[@]}"
    fi
}

run_benchmarks() {
    log_header "Running Benchmarks"

    cd "$PROJECT_ROOT"

    if [[ "$VERBOSE" == "true" ]]; then
        cargo bench --all-features -- --nocapture
    else
        cargo bench --all-features
    fi
}

run_coverage() {
    log_header "Generating Coverage Report"

    cd "$PROJECT_ROOT"

    # Check for coverage tools
    if ! command -v cargo-llvm-cov &> /dev/null; then
        log_info "Installing cargo-llvm-cov..."
        cargo install cargo-llvm-cov
    fi

    # Generate coverage
    cargo llvm-cov --all --all-features --html --open

    log_success "Coverage report generated"
}

run_clippy() {
    log_header "Running Clippy Lints"

    cd "$PROJECT_ROOT"

    cargo clippy --all-targets --all-features -- -D warnings
}

run_fmt_check() {
    log_header "Checking Code Formatting"

    cd "$PROJECT_ROOT"

    if ! cargo fmt --all -- --check; then
        log_error "Code formatting issues found"
        log_info "Run 'cargo fmt --all' to fix"
        return 1
    fi

    log_success "Code is properly formatted"
}

# =============================================================================
# Main Entry Point
# =============================================================================

main() {
    # Parse arguments
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --suite)
                SUITE="$2"
                shift 2
                ;;
            --backend)
                BACKEND="$2"
                shift 2
                ;;
            --parallel)
                PARALLEL=true
                shift
                ;;
            --sequential)
                PARALLEL=false
                shift
                ;;
            --verbose)
                VERBOSE=true
                shift
                ;;
            --list)
                LIST_TESTS=true
                shift
                ;;
            --coverage)
                COVERAGE=true
                shift
                ;;
            --report)
                REPORT=true
                shift
                ;;
            --timeout)
                TIMEOUT="$2"
                shift 2
                ;;
            --filter)
                FILTER="$2"
                shift 2
                ;;
            --fail-fast)
                FAIL_FAST=true
                shift
                ;;
            --binary)
                BINARY_PATH="$2"
                shift 2
                ;;
            --help|-h)
                show_help
                exit 0
                ;;
            *)
                log_error "Unknown option: $1"
                show_help
                exit 1
                ;;
        esac
    done

    # Validate suite
    local valid_suites=("all" "quick" "full" "syntax" "control_flow" "collections" "oop" "enums" "error_handling" "builtins" "advanced" "special_features" "polyglot")
    if [[ ! " ${valid_suites[*]} " =~ " ${SUITE} " ]]; then
        log_error "Invalid suite: $SUITE"
        log_info "Valid suites: ${valid_suites[*]}"
        exit 1
    fi

    # Validate backend
    local valid_backends=("interpreter" "jvm" "native" "wasm")
    if [[ ! " ${valid_backends[*]} " =~ " ${BACKEND} " ]]; then
        log_error "Invalid backend: $BACKEND"
        log_info "Valid backends: ${valid_backends[*]}"
        exit 1
    fi

    # List tests if requested
    if [[ "$LIST_TESTS" == "true" ]]; then
        list_tests
        exit 0
    fi

    # Print configuration
    log_header "WClang Test Runner"
    log_info "Suite:     $SUITE"
    log_info "Backend:   $BACKEND"
    log_info "Parallel:  $PARALLEL"
    log_info "Timeout:   ${TIMEOUT}s"
    log_info "Tests:     $(count_tests)"

    local start_time=$(date +%s)

    # Run tests
    run_fmt_check
    run_clippy
    run_rust_tests
    run_wclang_tests

    local end_time=$(date +%s)
    local duration=$((end_time - start_time))

    # Print summary
    log_header "Test Run Complete"
    log_success "Duration: ${duration}s"

    if [[ "$COVERAGE" == "true" ]]; then
        run_coverage
    fi
}

# Run main function
main "$@"
