# WClang C Runtime Library
# Polyglot Compiler Runtime Support Layer
#
# Build Configuration
cmake_minimum_required(VERSION 3.16)
project(WClangRuntime C)

# C11 standard required for threads, atomics, _Generic
set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

# Export compile commands for IDE integration
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

# Output directories
set(LIBRARY_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/lib)
set(RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)

# Source files
set(RUNTIME_SOURCES
    runtime_entry.c
    gc_primitives.c
    ffi_bridge.c
    simd_wrapper.c
)

# Include directories
set(INCLUDE_DIRS
    ${CMAKE_CURRENT_SOURCE_DIR}/include
    ${CMAKE_CURRENT_SOURCE_DIR}/include/internal
)

# =============================================================================
# Compiler Flags
# =============================================================================

# Base warning flags
add_compile_options(
    -Wall
    -Wextra
    -Wpedantic
    -Wstrict-prototypes
    -Wshadow
    -Wwrite-strings
    -Wpointer-arith
    -Wformat=2
    -Werror=implicit-function-declaration
)

# Optimization flags (can be overridden)
if(NOT DEFINED WCLANG_OPTIMIZE)
    if(CMAKE_BUILD_TYPE STREQUAL "Release")
        set(WCLANG_OPTIMIZE TRUE)
    else()
        set(WCLANG_OPTIMIZE FALSE)
    endif()
endif()

if(WCLANG_OPTIMIZE)
    add_compile_options(-O3 -march=native -mtune=native)
    add_compile_definitions(WCLANG_OPTIMIZED=1)
else()
    add_compile_options(-O0 -g)
    add_compile_definitions(WCLANG_DEBUG=1)
endif()

# Position independent code for shared library usage
add_compile_options(-fPIC)

# Stack protector for security
add_compile_options(-fstack-protector-strong)

# Link-time optimization preparation
if(WCLANG_OPTIMIZE)
    add_compile_options(-flto)
endif()

# =============================================================================
# Platform Detection and Configuration
# =============================================================================

# Detect operating system
if(WIN32)
    add_compile_definitions(WCLANG_PLATFORM_WINDOWS=1)
    set(PLATFORM_LIBS ws2_32)
elseif(UNIX AND NOT APPLE)
    add_compile_definitions(WCLANG_PLATFORM_LINUX=1)
    set(PLATFORM_LIBS m pthread dl)
elseif(APPLE)
    add_compile_definitions(WCLANG_PLATFORM_MACOS=1)
    set(PLATFORM_LIBS m pthread)
endif()

# Detect architecture
if(CMAKE_SIZEOF_VOID_P EQUAL 8)
    add_compile_definitions(WCLANG_ARCH_64BIT=1)
else()
    add_compile_definitions(WCLANG_ARCH_32BIT=1)
endif()

# =============================================================================
# Static Library Target
# =============================================================================

add_library(wclang_runtime STATIC ${RUNTIME_SOURCES})

# Include directories for the library
target_include_directories(wclang_runtime
    PUBLIC
        $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
        $<INSTALL_INTERFACE:include>
    PRIVATE
        ${INCLUDE_DIRS}
)

# Compile definitions
target_compile_definitions(wclang_runtime
    PRIVATE
        WCLANG_RUNTIME_VERSION_MAJOR=1
        WCLANG_RUNTIME_VERSION_MINOR=0
        WCLANG_RUNTIME_VERSION_PATCH=0
)

# Link libraries
target_link_libraries(wclang_runtime PUBLIC ${PLATFORM_LIBS})

# Set optimal library placement
set_target_properties(wclang_runtime PROPERTIES
    OUTPUT_NAME "wclang_runtime"
    POSITION_INDEPENDENT_CODE ON
    COMPILE_PDB_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/pdb
)

# =============================================================================
# Shared Library Target (Optional)
# =============================================================================

option(WCLANG_BUILD_SHARED "Build shared library instead of static" OFF)

if(WCLANG_BUILD_SHARED)
    add_library(wclang_runtime_shared SHARED ${RUNTIME_SOURCES})

    target_include_directories(wclang_runtime_shared
        PUBLIC
            $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
    )

    target_compile_definitions(wclang_runtime_shared
        PRIVATE
            WCLANG_RUNTIME_EXPORTS
            WCLANG_RUNTIME_VERSION_MAJOR=1
            WCLANG_RUNTIME_VERSION_MINOR=0
            WCLANG_RUNTIME_VERSION_PATCH=0
    )

    target_link_libraries(wclang_runtime_shared PUBLIC ${PLATFORM_LIBS})

    set_target_properties(wclang_runtime_shared PROPERTIES
        OUTPUT_NAME "wclang_runtime"
        VERSION ${PROJECT_VERSION}
        SOVERSION 1
    )

    add_dependencies(wclang_runtime wclang_runtime_shared)
endif()

# =============================================================================
# Installation Rules
# =============================================================================

install(TARGETS wclang_runtime
    ARCHIVE DESTINATION lib
    LIBRARY DESTINATION lib
    RUNTIME DESTINATION bin
)

install(DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}/include/
    DESTINATION include
    FILES_MATCHING PATTERN "*.h"
)

# Export targets for external use
include(GNUInstallDirs)
install(EXPORT wclang-runtime-targets
    FILE wclang-runtime-targets.cmake
    NAMESPACE WClang::
    DESTINATION ${CMAKE_INSTALL_LIBDIR}/cmake/wclang-runtime
)

# =============================================================================
# Testing Configuration
# =============================================================================

option(WCLANG_BUILD_TESTS "Build runtime tests" OFF)

if(WCLANG_BUILD_TESTS)
    enable_testing()
    add_subdirectory(tests)
endif()

# =============================================================================
# Documentation Generation (Optional)
# =============================================================================

option(WCLANG_BUILD_DOCS "Build documentation" OFF)

if(WCLANG_BUILD_DOCS)
    find_package(Doxygen)
    if(Doxygen_FOUND)
        configure_file(${CMAKE_CURRENT_SOURCE_DIR}/docs/Doxyfile.in
            ${CMAKE_BINARY_DIR}/docs/Doxyfile @ONLY)
        add_custom_target(doc
            COMMAND ${DOXYGEN_EXECUTABLE} ${CMAKE_BINARY_DIR}/docs/Doxyfile
            WORKING_DIRECTORY ${CMAKE_BINARY_DIR}/docs
            COMMENT "Generating API documentation"
            VERBATIM)
    endif()
endif()

# =============================================================================
# Summary
# =============================================================================

message(STATUS "WClang Runtime Configuration:")
message(STATUS "  Version: ${PROJECT_VERSION}")
message(STATUS "  Build Type: ${CMAKE_BUILD_TYPE}")
message(STATUS "  Optimized: ${WCLANG_OPTIMIZE}")
message(STATUS "  Shared Library: ${WCLANG_BUILD_SHARED}")
message(STATUS "  Platform: ${CMAKE_SYSTEM_NAME}")
message(STATUS "  C Compiler: ${CMAKE_C_COMPILER_ID} ${CMAKE_C_COMPILER_VERSION}")
message(STATUS "  Install prefix: ${CMAKE_INSTALL_PREFIX}")
