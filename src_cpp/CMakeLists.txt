# WClang C++ VM, JIT, and GC Layer
# Polyglot compiler backend infrastructure

cmake_minimum_required(VERSION 3.20)
project(WClangRuntime VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

# Compiler flags - aggressive optimization for maximum performance
if(MSVC)
    add_compile_options(/W4 /permissive- /Zc:__cplusplus)
    # LTCG = Link-Time Code Generation, /Gy = function-level linking for better LTO
    add_link_options(/LTCG /Gy)
    # Enable intrinsics, disable frame pointer, fast math
    add_compile_definitions(_CRT_SECURE_NO_WARNINGS)
else()
    # -O3: maximum optimization
    # -march=native: CPU-specific instructions (AVX2/AVX512 on modern CPUs)
    # -flto=full: full link-time optimization across translation units
    # -funroll-loops: aggressive loop unrolling
    # -ffast-math: faster floating-point (unsafe but faster)
    # -fomit-frame-pointer: faster function prologues (free register on x86_64)
    # -ftree-vectorize: auto-vectorization (redundant with -O3 but explicit)
    # -fno-exceptions -fno-rtti: smaller binaries, faster exceptions
    add_compile_options(
        -Wall -Wextra -Wpedantic -O3 -march=native
        -flto=full -funroll-loops -ffast-math
        -fomit-frame-pointer
        -fno-exceptions -fno-rtti
    )
    # LTO at link time
    add_link_options(-flto=full)
endif()

# Find required packages
find_package(LLVM REQUIRED CONFIG)
find_package(Threads REQUIRED)

# Include LLVM directories
include_directories(${LLVM_INCLUDE_DIRS})
include_directories(${CMAKE_CURRENT_SOURCE_DIR})

# Define source groups for IDE organization
source_group(TREE "${CMAKE_CURRENT_SOURCE_DIR}/vm" PREFIX "VM")
source_group(TREE "${CMAKE_CURRENT_SOURCE_DIR}/jit" PREFIX "JIT")
source_group(TREE "${CMAKE_CURRENT_SOURCE_DIR}/gc" PREFIX "GC")
source_group(TREE "${CMAKE_CURRENT_SOURCE_DIR}/codegen" PREFIX "Codegen")

# VM Core sources
set(VM_SOURCES
    vm/core.cpp
)

# JIT Compiler sources
set(JIT_SOURCES
    jit/compiler.cpp
)

# GC sources
set(GC_SOURCES
    gc/gc.cpp
)

# LLVM CodeGen sources
set(CODEGEN_SOURCES
    codegen/llvm_codegen.cpp
)

# Collect all sources
set(ALL_SOURCES
    ${VM_SOURCES}
    ${JIT_SOURCES}
    ${GC_SOURCES}
    ${CODEGEN_SOURCES}
)

# Create static library for the runtime
add_library(wclang_runtime STATIC ${ALL_SOURCES})

# Set optimization flags per target
target_compile_options(wclang_runtime PRIVATE
    $<$<CONFIG:Release>:-O3>
    $<$<CONFIG:Debug>:-O0 -g>
)

# Link dependencies
target_link_libraries(wclang_runtime PRIVATE
    LLVM::Core
    LLVM::ExecutionEngine
    LLVM::Analysis
    LLVM::TransformUtils
    LLVM::Target
    Threads::Threads
)

# Set PIC for position independent code
set_target_properties(wclang_runtime PROPERTIES
    POSITION_INDEPENDENT_CODE ON
    CXX_VISIBILITY_PRESET hidden
)

# Export compile commands for IDE integration
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

# Testing executable (optional)
option(WCLANG_BUILD_TESTS "Build runtime tests" OFF)
if(WCLANG_BUILD_TESTS)
    add_executable(wclang_test
        test/test_runtime.cpp
        ${ALL_SOURCES}
    )
    target_link_libraries(wclang_test PRIVATE
        LLVM::Core
        LLVM::ExecutionEngine
        Threads::Threads
    )
    enable_testing()
    add_test(NAME wclang_runtime_test COMMAND wclang_test)
endif()

# Install targets
install(TARGETS wclang_runtime
    ARCHIVE DESTINATION lib
    LIBRARY DESTINATION lib
    RUNTIME DESTINATION bin
)

install(DIRECTORY vm jit gc codegen
    DESTINATION include/wclang
    FILES_MATCHING PATTERN "*.hpp"
)

# Print configuration summary
message(STATUS "WClang Runtime Configuration:")
message(STATUS "  LLVM Version: ${LLVM_PACKAGE_VERSION}")
message(STATUS "  C++ Standard: ${CMAKE_CXX_STANDARD}")
message(STATUS "  Build Type: ${CMAKE_BUILD_TYPE}")
message(STATUS "  Source Files: ${CMAKE_CURRENT_SOURCE_DIR}")
