# WCLANG Specification v2.0 (Industrial Standard)

## I. Language Laws (The Non-Negotiables)
1.  **Determinism**: Same source + same version = same binary. No environment dependencies.
2.  **Explicitness over Magic**: No hidden control flow, no implicit coercions (except safe widening). Compiler demands clarity.
3.  **Server Longevity First**: Designed for months of uptime. Predictable memory usage. No "GC pauses".
4.  **Tooling is the Language**: The compiler, linter, formatter, and LSP are a single unified system.

## II. Language Core
### 2.1 Type System
-   **Static, Sound, Decidable**.
-   **Algebraic Data Types**: Structs (Product) and Enums (Sum).
-   **Traits**: Explicit implementation only. No "duck typing".
-   **Generics**: Monomorphized at compile time.
-   **Inference**: Local only. Top-level API requires types.

### 2.2 Memory & Ownership
-   **Region-based Allocation** + **Ownership** features.
-   **Borrowing**: Compile-time enforcement (Rust-style check).
-   **No GC**: Manual management via RAII/Ownership or Arena.

### 2.3 Error Model
-   Errors are Data. No exceptions/throw.
-   **Core Types**:
    -   `enum Option<T> { Some(T), None }`
    -   `enum Result<T, E> { Ok(T), Err(E) }`
-   **Exhaustive Handling**: `match` must cover all cases.

## III. Standard Library (OS API Style)
Modules are strictly organized:
-   `std::core`: Primitives, Math, basic Iterators.
-   `std::alloc`: Helpers for manual allocation / Arena.
-   `std::io`: Streams, zero-copy buffers.
-   `std::fs`: Filesystem operations.
-   `std::net`: Socket, TCP/UDP.
-   `std::http`: Production-grade HTTP/1.1, H2, H3.
-   `std::crypto`: Hashing, TLS.
-   `std::sync`: Channels, Locks.
-   `std::time`: Monotonic clocks.

## IV. AI Integration (Deep)
-   **AST/IR Exposure**: The compiler exposes its internal representation for AI analysis.
-   **Semantic Hints**: AI tools can query type/lifetime information.

## V. Concurrency
-   **Immutable by Default**. Shared mutable state is explicit (`Mut<T>` or `Arc<Mutex<T>>`).
-   **Async/Await**: Compiles to state machines.
-   **Scheduler**: Work-stealing, priority-aware.
