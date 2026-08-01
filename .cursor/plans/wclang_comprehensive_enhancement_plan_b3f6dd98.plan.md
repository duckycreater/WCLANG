---
name: WClang Comprehensive Enhancement Plan
overview: Tạo WClang thành ngôn ngữ lập trình vạn năng, đỉnh cao, tự tạo công nghệ mới, vượt trội Matlab + Julia + mọi ngôn ngữ hiện đại.覆盖所有编译目标(JVM/.NET/LLVM/WASM/C/PyO3), 实现所有创新功能(Proof Engine/Auto-Parallelization/AI Compiler/Distributed Computing/Meta-programming), và xây dựng đầy đủ standard library cho mọi lĩnh vực(AI/ML, Scientific, GUI, Embedded, Mobile, Game, Web).
todos:
  - id: phase0
    content: "GIAI ĐOẠN 0: Stabilize codebase - clean build, audit all modules"
    status: completed
  - id: phase1
    content: "GIAI ĐOẠN 1: Type System - type checker (HM inference), borrow checker, proof engine"
    status: completed
  - id: phase2
    content: "GIAI ĐOẠN 2: Compiler Backends - LLVM (inkwell), WASM, JVM, .NET, C codegen, PyO3, tiered compilation, GC"
    status: completed
  - id: phase3
    content: "GIAI ĐOẠN 3: AI/ML Module - Tensor, Autograd, NN, Optimizers, ONNX, LLM, Tokenizer"
    status: completed
  - id: phase4
    content: "GIAI ĐOẠN 4: Data Science - DataFrame (polars), Statistics, Visualization (plotters), Signal Processing"
    status: completed
  - id: phase5
    content: "GIAI ĐOẠN 5: Computer Vision - Image I/O, Video, Feature Detection, Object Detection"
    status: completed
  - id: phase6
    content: "GIAI ĐOẠN 6: Web & Networking - HTTP Server, Database ORM, Auth, WebSocket, Redis"
    status: completed
  - id: phase7
    content: "GIAI ĐOẠN 7: Game Engine - ECS, Physics, Audio, Networking"
    status: completed
  - id: phase8
    content: "GIAI ĐOẠN 8: GUI Framework - Window, Rendering, Widgets"
    status: completed
  - id: phase9
    content: "GIAI ĐOẠN 9: Embedded & Mobile - HAL, Platform targets, Android/iOS"
    status: completed
  - id: phase10
    content: "GIAI ĐOẠN 10: Tooling - Debugger (DAP), Profiler, LSP, Formatter, Linter, REPL, Package Manager"
    status: completed
  - id: phase11
    content: "GIAI ĐOẠN 11: Innovative Features - Auto-Parallelization, AI Optimizer, Distributed Computing, Meta-programming, Formal Verification"
    status: completed
  - id: phase12
    content: "GIAI ĐOẠN 12: Documentation & Examples - Tutorial, Reference, Cookbooks, Example Programs"
    status: completed
isProject: false
---

# WCLANG COMPREHENSIVE ENHANCEMENT PLAN
## "The Ultimate Universal Programming Language"

---

## GIAI ĐOẠN 0: STABILIZE & SURVEY (Tuần 1-2)

### 0.1. Audit Existing Code
- Check all Rust files in `src/` for actual implementation vs stubs
- Verify `cargo build --release` still works after cleanup
- Document all TODOs and unimplemented functions
- Check which stdlib modules actually work vs skeleton

### 0.2. Clean Build Verification
- Run `cargo build --release` to verify clean build
- Fix any compilation errors from deleted/moved files
- Ensure `wclang run` still works for basic examples

---

## GIAI ĐOẠN 1: TYPE SYSTEM & BORROW CHECKER (Tuần 3-6)

### 1.1. Complete Type Checker (`src/frontend/type_checker.rs`)
- Create `src/frontend/type_checker.rs` with full Hindley-Milner inference
- Implement bidirectional type checking (check/infer/wrap modes)
- Handle generic type parameters with trait bounds
- Support `where` clauses for complex constraints
- Implement type unification with coercion rules
- Handle subtype relationships (Int → Float, etc.)
- Support trait bounds: `T: Clone + Add + Display`
- Implement associated type resolution from traits
- Add higher-ranked types (`for<'a> fn(&'a T) -> &'a T`)

### 1.2. Complete Borrow Checker (`src/ownership/borrow_checker.rs`)
- Create full borrow checker from scratch using existing `src/ownership/mod.rs` skeleton
- Implement ownership tracking (each value has exactly one owner)
- Track move semantics (ownership transfer)
- Implement borrow intervals with start/end points
- Detect use-after-move at compile time
- Detect conflicting borrows (shared + mutable simultaneously)
- Implement lifetime analysis with `'static`, `'scope`, `'region`
- Generate detailed error messages with suggestions
- Support `Rc<T>`, `Arc<T>`, `Cell<T>`, `RefCell<T>` interior mutability

### 1.3. Safety Proof Engine (`src/safety/proof_engine.rs`)
- Create `src/safety/` directory with proof engine
- Implement memory safety rules:
  - No-Dangling-Pointer proof
  - No-Double-Free proof
  - Borrow-Alias-Exclusive proof
  - No-Use-After-Move proof
- Implement type safety rules:
  - Type soundness (progress + preservation)
  - Subtype refinement
  - Trait implementation verification
- Implement concurrency rules:
  - No-Data-Race proof
  - Send-Sync consistency
  - Arc/Mutex safety proofs
- Create timeline view generator showing ownership/borrow evolution
- Create rule trace generator for step-by-step proof output
- Add `wclang check --proof` flag to output proof trees

---

## GIAI ĐOẠN 2: COMPILER BACKENDS (Tuần 7-14)

### 2.1. Complete Bytecode VM (`src/backend/vm.rs`)
- Implement full execution loop (currently stub)
- Implement all 140+ opcodes from spec:
  - Loading: PUSH_NIL, PUSH_INT8/16/32/64, PUSH_FLOAT, PUSH_CONST, PUSH_STRING
  - Arithmetic: ADD, SUB, MUL, DIV, MOD, IDIV, POW, NEG, INC, DEC
  - Bitwise: BIT_AND/OR/XOR/NOT, SHL, SHR
  - SIMD: SIMD_ADD/MUL/FMA/CMP for f64 pairs
  - Comparison: CMP, CMP_EQ/NE/LT/LE/GT/GE, IS_NULL
  - Logical: LOGIC_NOT/AND/OR
  - Branch: JMP, JUMP_IF_TRUE/FALSE, SWITCH
  - Function: CALL, TAIL_CALL, RETURN, YIELD, RESUME
  - Closure: MAKE_CLOSURE, CLOSURE_GET/SET_UPVAL
  - Object: NEW_OBJECT, GET/SET_FIELD, GET/SET_INDEX
  - Array: ARRAY_PUSH/POP/LEN, SLICE
  - String: STRING_LEN/CONCAT/FMT
  - Type: TYPEOF, CAST_INT/FLOAT/STRING
  - Memory: ALLOC, ALLOC_ARRAY, FREE
  - Iteration: ITER_INIT/NEXT/END
  - Error: THROW, PUSH/POP_EXCEPTION, RETHROW
  - Async: SPAWN, AWAIT, CHANNEL_SEND/RECV
  - Debug: BREAKPOINT, TRACE_LINE
- Implement stack frame layout with local variables
- Implement call stack with saved PC/FP
- Add GC write barrier for incremental GC
- Add SIMD instruction support for vector operations

### 2.2. Bytecode Compiler (`src/backend/bytecode_compiler.rs`)
- Create `src/backend/bytecode_compiler.rs`
- Compile AST → bytecode instruction sequence
- Implement expression-to-bytecode lowering
- Generate function prologues/epilogues
- Implement closure capture and environment setup
- Generate jump tables for switch/match statements
- Implement exception handler table generation
- Optimize bytecode: constant folding, peephole optimization

### 2.3. LLVM Backend with inkwell (`src/backend/llvm_backend.rs`)
- Add `inkwell` crate to Cargo.toml (LLVM wrapper)
- Create `src/backend/llvm_backend.rs`
- Implement LLVM module builder from AST
- Implement function compilation to LLVM IR
- Implement type mapping (WClang types → LLVM types)
- Add AOT compilation: `wclang build --target native`
- Implement JIT compilation using inkwell
- Add optimization passes:
  - Constant folding, CSE, DCE
  - Loop unrolling and vectorization
  - Function inlining and devirtualization
  - Register allocation (linear scan)
- Target x86-64, ARM64 for native code
- Output executable binary

### 2.4. WASM Backend (`src/backend/wasm_backend.rs`)
- Create `src/backend/wasm_backend.rs`
- Implement WASM binary encoder (all sections)
- Encode Type section (function signatures)
- Encode Import section (WASI imports)
- Encode Function section (function declarations)
- Encode Table section (function references)
- Encode Memory section (linear memory)
- Encode Global section (global variables)
- Encode Export section (exported functions)
- Encode Code section (function bodies)
- Encode Data section (static data)
- Implement WASM instruction encoder:
  - Control: block/loop/if/br/br_if/call/return
  - Memory: i32.load/store, memory.size/grow
  - i32/i64/f32/f64: all operations
  - SIMD: v128 operations from SIMD proposal
  - GC: struct/array operations from GC proposal
- Implement WASI support (filesystem, clock, random)
- Output `.wasm` binary file
- Add `wclang build --target wasm` command

### 2.5. JVM Backend (`src/backend/jvm_backend.rs`)
- Create `src/backend/jvm_backend.rs`
- Create `src/backend/jvm/`, `src/backend/jvm/class_file.rs`, `src/backend/jvm/bytecode.rs`
- Implement JVM class file format encoder:
  - Magic (0xCAFEBABE), version
  - Constant pool (UTF8, Methodref, Fieldref, Class, NameAndType, etc.)
  - Interfaces, Fields, Methods
  - Attributes (Code, LineNumberTable, StackMapTable)
- Implement WClang type → JVM type mapping:
  - `i32` → `int`, `f64` → `double`, `String` → `Ljava/lang/String;`
  - Arrays → `[`, Objects → `LClassName;`
- Implement method compilation to JVM bytecode:
  - ALOAD/ASTORE for locals
  - IADD/FADD/ISUB/etc. for arithmetic
  - IFEQ/IF_ICMPEQ for branching
  - INVOKEVIRTUAL/INVOKESTATIC for calls
  - NEW/GETFIELD/PUTFIELD for objects
- Implement class inheritance (extends/implements)
- Implement vtable for method dispatch
- Output `.class` files
- Integrate with Java class library (java.lang.*)
- Add `wclang build --target jvm` command

### 2.6. .NET (CLR) Backend (`src/backend/clr_backend.rs`)
- Create `src/backend/clr_backend.rs`
- Create `src/backend/clr/` directory
- Implement CIL (Common Intermediate Language) emission
- Implement WClang type → CIL type mapping
- Implement method compilation to CIL bytecode
- Implement .NET assembly (.dll/.exe) generation
- Output CIL assembly with proper metadata
- Integrate with .NET base class library
- Add `wclang build --target dotnet` command

### 2.7. C Code Generation (`src/backend/c_codegen.rs`)
- Create `src/backend/c_codegen.rs`
- Translate WClang AST → readable C code
- Handle type mapping (WClang → C types)
- Implement struct/class → C struct translation
- Handle enum → C enum with tagged union
- Implement generics → C macros or void*/function pointers
- Handle async → C with manual state machine
- Output `.c` and `.h` files
- Add `wclang build --target c` command

### 2.8. PyO3 Python Extension (`src/python_extension/`)
- Create `src/python_extension/` directory
- Create `src/python_extension/lib.rs` with PyO3 bindings
- Implement `#[pymodule]` for WClang interpreter
- Expose `wclang.eval()`, `wclang.run()`, `wclang.compile()`
- Create `wclang/builtins.py` Python module wrappers
- Add NumPy/PyTorch interop:
  - `tensor.from_numpy(py_array)` → WClang tensor
  - `tensor.to_numpy()` → Python ndarray
  - Call PyTorch models from WClang
- Build Python extension: `pip install .` from source
- Add `wclang build --target python` command

### 2.9. Tiered Compilation (`src/backend/tiered_compilation.rs`)
- Create `src/backend/tiered_compilation.rs`
- Tier 0: Interpreter (existing, optimize)
- Tier 1: Baseline JIT (bytecode → native via LLVM)
- Tier 2: Optimizing JIT (hot function re-compilation)
- Implement hot path detection (>1000 executions)
- Implement type specialization (Julia-style)
- Implement deoptimization with on-stack replacement
- Connect interpreter → JIT transition

### 2.10. Garbage Collector (`src/runtime/gc.rs`)
- Create `src/runtime/gc.rs` (currently empty)
- Implement generational GC:
  - Gen 0 (Nursery): bump pointer allocation
  - Gen 1 (Young): free list with size classes
  - Gen 2 (Old): free list + compaction
- Implement mark-sweep algorithm with incremental marking
- Implement write barrier for remembered sets
- Implement precise GC roots (no conservative scanning)
- Support finalizers (Rust Drop equivalent)
- Add escape analysis for stack allocation
- Integrate with bytecode VM and LLVM backend

---

## GIAI ĐOẠN 3: AI/ML MODULE (Tuần 15-22)

### 3.1. Complete Tensor System (`src/runtime/tensor.rs`)
- Extend existing `src/runtime/tensor.rs` (currently partial)
- Implement `Tensor<T, const N: usize>` with compile-time dimensions
- Implement `DynamicTensor<T>` for runtime dimensions
- Storage backends:
  - CPU: default, pure Rust implementation
  - CUDA: via `rusty_cuda` or direct CUDA bindings
  - Metal: via `metal` crate (macOS)
  - ROCm: via `rocwmma` crate
- Tensor creation:
  - `Tensor::zeros/shapes`, `ones`, `full`, `arange`
  - `Tensor::linspace`, `logspace`, `eye`, `diag`
  - `Tensor::rand`, `randn`, `randint` (uniform, normal, integer)
  - `Tensor::from(data: Vec<T>)`, `from_nested`
- Shape & indexing:
  - `.shape`, `.ndim`, `.len()`, `.is_empty()`
  - `.element_size()`, `.nbytes()`
  - Full slicing: `tensor[i..j]`, `tensor[&[0,1,2]]` (fancy indexing)
  - Boolean mask indexing
- Broadcasting (NumPy-style)
- Element-wise operations: `+`, `-`, `*`, `/`, `**`, `%`, `abs`, `neg`, etc.
- Activation functions: `relu`, `sigmoid`, `tanh`, `gelu`, `silu`, `mish`, `softmax`, etc.
- Comparison: `eq`, `ne`, `lt`, `le`, `gt`, `ge`, `isnan`, `isinf`, `isfinite`
- Reductions: `sum`, `prod`, `mean`, `var`, `std`, `max`, `min`, `argmax`, `argmin`
- Linear algebra: `matmul` (`@`), `dot`, `cross`, `outer`, `t`, `transpose`, `reshape`, `view`
- Convolution: `conv1d/2d/3d`, `conv_transpose1d/2d/3d`, `max_pool`, `avg_pool`
- Normalization: `batch_norm`, `layer_norm`, `group_norm`, `instance_norm`
- Sparse tensors: COO/CSR/CSC formats

### 3.2. Autograd Engine (`src/ml/autograd.rs`)
- Create `src/ml/autograd.rs`
- Implement tape-based automatic differentiation
- Track operations during forward pass
- Implement backward pass with chain rule
- Support for `tensor.backward()` on scalar results
- Implement gradient accumulation (`+=`)
- Implement `retain_graph` for higher-order derivatives
- Implement `create_graph` for computing higher-order gradients
- Implement gradient checkpointing for memory efficiency
- Support custom autograd functions with `forward`/`backward`
- Handle in-place operations safely with view tracking

### 3.3. Neural Network Module (`src/ml/nn.rs`)
- Create `src/ml/nn.rs`
- Implement `Module` trait with `forward`, `parameters`, `train`/`eval`
- Activation functions: `nn.relu()`, `nn.gelu()`, `nn.sigmoid()`, `nn.tanh()`, `nn.softmax()`
- Container modules: `nn.Sequential`, `nn.ModuleList`, `nn.ModuleDict`
- Linear layers: `nn.Linear`, `nn.Bilinear`
- Convolution: `nn.Conv1d/2d/3d`, `nn.ConvTranspose1d/2d/3d`
- Pooling: `nn.MaxPool1d/2d/3d`, `nn.AvgPool1d/2d/3d`, `nn.AdaptiveAvgPool`
- Normalization: `nn.BatchNorm1d/2d/3d`, `nn.LayerNorm`, `nn.GroupNorm`, `nn.InstanceNorm`
- Recurrent: `nn.RNN`, `nn.LSTM`, `nn.GRU`
- Transformer: `nn.Transformer`, `nn.TransformerEncoder`, `nn.TransformerDecoder`
- Attention: `nn.MultiheadAttention`, `nn.ScaledDotProductAttention`
- Dropout: `nn.Dropout`, `nn.Dropout2d`, `nn.AlphaDropout`
- Padding: `nn.ReflectionPad`, `nn.ConstantPad`, `nn.ZeroPad2d`
- Loss functions: `nn.MSELoss`, `nn.CrossEntropyLoss`, `nn.BCELoss`, `nn.L1Loss`, `nn.HuberLoss`, `nn.TripletMarginLoss`

### 3.4. Optimizers (`src/ml/optimizers.rs`)
- Create `src/ml/optimizers.rs`
- Implement `Optimizer` trait with `step()`, `zero_grad()`
- SGD with momentum and Nesterov acceleration
- Adam, AdamW, RAdam, NAdam
- RMSprop, Adagrad, Adadelta, Adamax
- ASGD (Average SGD)
- LBFGS (quasi-Newton)
- Learning rate schedulers:
  - StepLR, MultiStepLR, ExponentialLR
  - CosineAnnealingLR, CosineAnnealingWarmRestarts
  - ReduceLROnPlateau, CyclicLR, OneCycleLR
  - PolynomialLR, SequentialLR

### 3.5. ONNX Runtime Integration (`src/ml/onnx.rs`)
- Create `src/ml/onnx.rs`
- Integrate `ort` (ONNX Runtime) crate
- `onnx.load(path)` → ONNXModel
- `onnx.run(model, inputs)` → outputs
- Support for ResNet, YOLO, BERT, GPT-2 models
- Input/output tensor mapping

### 3.6. LLM Inference (`src/ml/llm.rs`)
- Create `src/ml/llm.rs`
- Integrate `llama.cpp` bindings (via `llama-rs` or direct FFI)
- `LLMModel.load(path)` → model
- `llm.generate(prompt, max_tokens)` → text
- `llm.chat(messages)` → response
- `llm.get_embedding(text)` → embedding vector
- Support GGUF format
- Support quantization: 4-bit, 8-bit
- Support batch inference

### 3.7. Tokenizer (`src/ml/tokenizer.rs`)
- Create `src/ml/tokenizer.rs`
- `Tokenizer` trait with `encode`, `decode`
- BPE tokenizer implementation
- HuggingFace tokenizer loading (JSON config)
- `AutoTokenizer.from_pretrained(name)`

---

## GIAI ĐOẠN 4: DATA SCIENCE MODULE (Tuần 23-28)

### 4.1. Complete DataFrame (`src/data/dataframe.rs`)
- Create full DataFrame implementation
- Creation: `df.read_csv()`, `read_parquet()`, `read_json()`, `read_ndjson()`, `read_sql()`
- `df.from_dict()`, `df.from_rows()`
- Lazy evaluation: `df.lazy()` → LazyFrame
- Selection: `df["col"]`, `df.select()`, `df.filter()`
- Transformations: `df.with_columns()`, `df.rename()`, `df.drop()`, `df.sort()`
- Aggregation: `df.group_by().agg()`, `df.describe()`
- Join: `df.join()`, `df.concat()`
- Pivot & melt: `df.pivot()`, `df.melt()`
- Window functions: `col().cum_sum()`, `rolling_mean()`, `ewm_mean()`
- SQL interface: `df.sql("SELECT ...")`
- Expression system: `col()`, `lit()`, `when().then().otherwise()`
- Output: `write_csv()`, `write_parquet()`, `to_numpy()`, `to_arrow()`
- Use `polars` crate internally or pure Rust implementation

### 4.2. Statistics Module (`src/data/statistics.rs`)
- Create `src/data/statistics.rs`
- Descriptive: `.mean()`, `.median()`, `.mode()`, `.std()`, `.var()`, `.min()`, `.max()`, `.range()`, quartiles, IQR, skewness, kurtosis
- Hypothesis testing: t-test, chi-square, KS-test, Mann-Whitney U, Pearson/Spearman correlation
- Distributions: Normal, Uniform, Exponential, Gamma, Beta, Chi2, t, F, Poisson, Binomial, Bernoulli
- Resampling: Bootstrap, jackknife, permutation test
- Regression: linear, logistic, multiple regression
- Implement `stat.norm()`, `.uniform()`, `.gamma()`, etc.

### 4.3. Visualization (`src/data/visualization.rs`)
- Create `src/data/visualization.rs`
- Use `plotters` crate for rendering
- 2D plots: `plot.line()`, `.scatter()`, `.bar()`, `.hist()`, `.boxplot()`, `.pie()`, `.fill_between()`, `.errorbar()`
- 3D plots: `plot3d.surf()`, `.mesh()`, `.scatter3d()`, `.contour()`, `.voxels()`
- Subplots: `subplots(nrows, ncols)`
- Save formats: PNG, SVG, PDF, HTML (interactive)
- Animation: `FuncAnimation` for GIF/MP4
- Color maps: viridis, plasma, inferno, magma, jet
- Support `plot.imshow()` for image display

### 4.4. Signal Processing (`src/scientific/calculus.rs`)
- Create `src/scientific/` module
- FFT: `fft.fft()`, `fft.ifft()`, `fft.rfft()`, `fft.irfft()`, `fft.fft2()`
- STFT: `signal.stft()`, `signal.istft()`
- Spectral density: `signal.welch()`, `signal.periodogram()`, `signal.spectrogram()`
- Filter design: `signal.firwin()`, `signal.butter()`, `signal.cheby1()`, `signal.ellip()`
- Filter application: `signal.lfilter()`, `signal.filtfilt()`, `signal.sosfiltfilt()`
- Convolution: `signal.convolve()`, `signal.correlate()`, `signal.fftconvolve()`
- Wavelets: `signal.cwt()`, Morlet, Daubechies, Ricker
- Use `rustfft` crate internally

---

## GIAI ĐOẠN 5: COMPUTER VISION (Tuần 29-32)

### 5.1. Complete Image Module (`src/cv/image.rs`)
- Create full image processing implementation
- I/O: `img_read()`, `img_write()` with format detection (JPEG, PNG, BMP, TIFF, WebP, AVIF, GIF)
- Basic ops: `img_resize()`, `img_crop()`, `img_flip()`, `img_rotate()`, `img_transpose()`
- Color conversion: RGB↔Grayscale, RGB↔HSV, RGB↔Lab
- Filtering: Gaussian blur, median blur, bilateral filter, box filter
- Morphology: dilate, erode, open, close, gradient
- Edge detection: Sobel, Scharr, Laplacian, Canny
- Feature detection: Harris corner, ORB, FAST
- Drawing: `img_draw_rect()`, `img_draw_circle()`, `img_draw_line()`, `img_draw_text()`
- Histogram: `calcHist()`, `equalizeHist()`, `createCLAHE()`
- Use `image` crate and custom implementations

### 5.2. Video Module
- Create `src/cv/video.rs`
- `VideoCapture` for reading from file/camera
- `VideoWriter` for writing to file
- Frame-by-frame access with `.read()`, `.write()`
- Format support: MP4, AVI, MJPEG via `image` and `nokhwa`

### 5.3. Object Detection
- Create `src/cv/detection.rs`
- DNN module loading (YOLO, SSD, Faster-RCNN)
- Integrate OpenCV DNN via `opencv` crate or native implementation
- `DetectionResult` with bounding boxes, classes, confidence

---

## GIAI ĐOẠN 6: WEB & NETWORKING (Tuần 33-36)

### 6.1. Complete HTTP Server (`src/runtime/net/http.rs`)
- Create full HTTP server DSL
- `server.get(path, handler)`, `server.post()`, etc.
- Middleware system (auth, logging, CORS)
- Request parsing: headers, query params, body
- Response building: JSON, HTML, file
- Routing with path parameters and wildcards
- WebSocket upgrade support
- Static file serving
- Template engine (HTML with `{{}}` interpolation)
- Sessions and cookies

### 6.2. Database ORM (`src/runtime/database.rs`)
- Create `src/runtime/database.rs`
- Integrate `sqlx` crate (or pure Rust implementation)
- Connection pooling
- Query builder: `.select()`, `.insert()`, `.update()`, `.delete()`
- Raw SQL execution
- Transaction support: `db.transaction()`
- Migration system
- Support SQLite (file-based), PostgreSQL, MySQL

### 6.3. Authentication (`src/runtime/auth.rs`)
- Create `src/runtime/auth.rs`
- JWT token generation and verification
- Password hashing (Argon2, bcrypt)
- Session management
- OAuth2 client (Google, GitHub providers)
- Middleware for protected routes

### 6.4. WebSocket Server (`src/runtime/websocket.rs`)
- Enhance existing `src/runtime/websocket.rs` (currently skeleton)
- Room management
- Broadcast and multicast
- Message serialization
- Ping/pong heartbeat

### 6.5. Redis Client (`src/runtime/cache.rs`)
- Enhance existing `src/runtime/cache.rs` (currently working)
- Full Redis protocol support
- Connection pooling
- Pub/Sub channels
- Lua scripting
- Cluster mode

---

## GIAI ĐOẠN 7: GAME ENGINE (Tuần 37-42)

### 7.1. ECS Architecture (`src/game/ecs.rs`)
- Create `src/game/ecs.rs`
- Entity-Component-System architecture
- Entity manager with ID generation
- Component storage (dense and sparse)
- System scheduling with stage graph
- archetypes for cache-friendly iteration

### 7.2. Physics Engine (`src/game/physics.rs`)
- Create `src/game/physics.rs`
- Rigid body dynamics
- Collision detection (AABB, circle, polygon)
- Collision response with impulses
- Joints and constraints
- Spatial partitioning (quadtree, BVH)
- Broad phase / narrow phase
- 2D physics (suitable for platformers)

### 7.3. Audio Module (`src/game/audio.rs`)
- Create `src/game/audio.rs`
- Audio buffer playback
- Spatial audio with 3D positioning
- Audio streaming for large files
- Audio effect chain (reverb, delay, EQ)
- Procedural synthesis (oscillators, envelopes)
- Use `kira` or `rodio` crate

### 7.4. Networking (`src/game/networking.rs`)
- Create `src/game/networking.rs`
- UDP for fast-paced game state
- TCP for reliable game events
- Client-server and P2P architectures
- State synchronization
- Input prediction and reconciliation
- Snapshot interpolation

---

## GIAI ĐOẠN 8: GUI FRAMEWORK (Tuần 43-48)

### 8.1. Window Management (`src/gui/window.rs`)
- Create `src/gui/window.rs`
- Window creation with OpenGL/Vulkan/DirectX backend
- Event loop: keyboard, mouse, gamepad, touch
- Fullscreen and windowed modes
- DPI-aware rendering
- Use `winit` crate

### 8.2. Rendering (`src/gui/rendering.rs`)
- Create `src/gui/rendering.rs`
- 2D renderer with immediate mode
- Sprite batching for efficient rendering
- Text rendering with signed distance fields
- Basic shapes (rectangles, circles, lines, polygons)
- Camera with pan/zoom
- Simple UI widgets (buttons, sliders, text inputs)
- Debug renderer for physics/collision shapes

### 8.3. Widgets (`src/gui/widgets.rs`)
- Create `src/gui/widgets.rs`
- Button, Checkbox, RadioButton
- Slider (horizontal and vertical)
- TextInput with cursor and selection
- Dropdown/Select
- ScrollView with scrollbars
- Modal dialog
- Progress bar
- Tree view
- Table/Grid

---

## GIAI ĐOẠN 9: EMBEDDED & MOBILE (Tuần 49-54)

### 9.1. Embedded HAL (`src/embedded/baremetal.rs`)
- Create `src/embedded/baremetal.rs`
- `#![no_std]` and `#![no_main]` support
- Custom entry point
- Panic handler
- GPIO: input, output, pull-up/down, interrupts
- UART/USART: read, write, DMA
- I2C: master mode, scan, mem read/write
- SPI: full-duplex transfer
- ADC: single and continuous conversion
- PWM: duty cycle and frequency control
- Timer: periodic interrupts
- RTC: real-time clock with alarms
- DMA: memory-peripheral transfer

### 9.2. Platform Support (`src/embedded/targets.rs`)
- Create `src/embedded/targets.rs`
- ARM Cortex-M support (STM32, nRF52, ESP32-C3)
- RISC-V support (ESP32-C3, GD32VF103, Kendryte K210)
- Tier 1 targets: STM32F4, nRF52840, ESP32
- Tier 2 targets: Raspberry Pi Pico (RP2040), ESP32-C6

### 9.3. Mobile Module (`src/mobile/`)
- Create `src/mobile/` directory
- Android NDK integration via JNI
- iOS via LLVM (aarch64-apple-ios)
- Camera access on both platforms
- Sensors (accelerometer, gyroscope, GPS)
- Notifications
- Secure storage
- Network/HTTP
- UI rendering with platform widgets

---

## GIAI ĐOẠN 10: TOOLING (Tuần 55-60)

### 10.1. Debugger (`src/tools/debugger.rs`)
- Create `src/tools/debugger.rs`
- Debug Adapter Protocol (DAP) implementation
- VS Code integration
- Breakpoints (line, function, conditional)
- Watchpoints (read, write, read-write)
- Step in/out/over
- Variable inspection with type display
- Call stack navigation
- Thread selection
- Memory inspection and modification
- Register display

### 10.2. Profiler (`src/tools/profiler.rs`)
- Create `src/tools/profiler.rs`
- CPU profiler with time-based sampling
- Memory profiler (allocation tracking)
- GPU profiler (CUDA events)
- Output: pprof format, flamegraph
- Cachegrind format
- `#[profile]` attribute for function profiling
- `#[track_caller]` for accurate call stacks

### 10.3. Language Server (LSP) (`src/tools/lsp.rs`)
- Create `src/tools/lsp.rs`
- Full LSP 3.18 implementation:
  - textDocument/completion (with snippet support)
  - textDocument/hover (type info, docs)
  - textDocument/definition, typeDefinition, declaration
  - textDocument/references
  - textDocument/rename, prepareRename
  - textDocument/codeAction (auto-fix, refactor)
  - textDocument/formatting, rangeFormatting
  - textDocument/signatureHelp
  - textDocument/inlayHint
  - textDocument/semanticTokens
  - textDocument/publishDiagnostics
  - workspace/symbol
- Semantic token types: all WClang constructs
- Code actions: organize imports, add missing imports, implement trait
- Hover: type signatures, documentation

### 10.4. Formatter (`src/tools/formatter.rs`)
- Create `src/tools/formatter.rs`
- `wclang fmt` command
- Consistent indentation (configurable 2/4 spaces)
- Operator spacing
- Keyword spacing
- Import sorting (alphabetical, grouped)
- Alignment for struct fields and function params
- Line width limit (100 chars, configurable)
- Block comment → line comment conversion
- Max 2 consecutive blank lines

### 10.5. Linter (`src/tools/linter.rs`)
- Create `src/tools/linter.rs`
- `wclang lint` command
- Lint rules:
  - unused-variable, unused-function, unused-import
  - unreachable-code, dead-code
  - shadow-variable
  - type-mismatch (error)
  - borrow-after-move (error)
  - borrow-conflict (error)
  - inefficient-operation
  - clone-on-copy
  - deprecated feature warning
- Severity levels: error, warning, info, hint
- `#[allow(lint_name)]` and `#[deny(lint_name)]` attributes
- `wclang.toml` configuration

### 10.6. REPL (`src/tools/repl.rs`)
- Enhance existing `src/tools/repl.rs`
- Interactive evaluation
- Tab completion for builtins and user-defined
- Multi-line input for functions/classes
- `.help`, `.quit`, `.clear`, `.load`, `.save`
- `:type` to inspect expression types
- `:ast` to see parsed AST
- `:ir` to see lowered IR
- History with arrow keys
- Color syntax highlighting

### 10.7. Package Manager (`src/tools/package_manager.rs`)
- Create `src/tools/package_manager.rs`
- `wclang.toml` manifest format
- `wcp` CLI:
  - `wcp new <name>` - create project
  - `wcp add <package>` - add dependency
  - `wcp remove <package>` - remove dependency
  - `wcp update` - update lock file
  - `wcp build` - compile project
  - `wcp run` - run project
  - `wcp test` - run tests
  - `wcp publish` - publish to registry
  - `wcp search` - search registry
  - `wcp install` - install from registry
- Local registry (filesystem-based)
- Remote registry (future: wclang.io)
- Lock file for reproducible builds
- Semver version resolution

---

## GIAI ĐOẠN 11: INNOVATIVE FEATURES (Tuần 61-70)

### 11.1. Auto-Parallelization (`src/optimization/auto_parallel.rs`)
- Create `src/optimization/` directory
- Create `src/optimization/auto_parallel.rs`
- Analyze loops for parallelization opportunities
- Detect loop-carried dependencies
- Automatic SIMD vectorization via LLVM
- Thread-level parallelism with Rayon
- Task parallelism for independent computations
- GPU offloading for compute kernels
- Parallel collection operations: `par_map`, `par_reduce`, `par_filter`
- Dataflow analysis for parallel regions
- Dependency graph construction and scheduling

### 11.2. AI Compiler Optimization (`src/optimization/ai_optimizer.rs`)
- Create `src/optimization/ai_optimizer.rs`
- Integrate with Azure OpenAI for code optimization
- Use LLM to suggest algorithmic improvements
- Pattern-based optimization rules
- Heuristic search for optimal code structure
- Profile-guided optimization (PGO) feedback
- Auto-tuning for numerical kernels (gemm, convolution)
- Code generation with learned cost models

### 11.3. Distributed Computing (`src/distributed/`)
- Create `src/distributed/` directory
- Create `src/distributed/mod.rs`
- Create `src/distributed/cluster.rs`, `src/distributed/actors.rs`, `src/distributed/data.rs`
- Cluster management: node discovery, fault tolerance
- Distributed actors with message passing
- Distributed data: sharded data structures, CRDT
- MapReduce abstraction
- Distributed tensor operations (all-reduce, all-gather)
- Fault-tolerant execution with retries
- gRPC or custom binary protocol for communication
- Integration with Rayon for local parallelism

### 11.4. Meta-programming (`src/meta/`)
- Create `src/meta/` directory
- Create `src/meta/mod.rs`
- Create `src/meta/macros.rs`, `src/meta/comptime.rs`, `src/meta/dsl.rs`
- Compile-time code execution (`comptime {}`)
- Hygienic macros with `macro_rules!` syntax
- Procedural macros: `#[derive(...)]`
- Quasiquotation for AST manipulation
- Type-level programming with const generics
- DSL embedding: HTML, SQL, JSON as WClang DSLs
- AST introspection and transformation
- Interpret WClang code at compile time

### 11.5. Formal Verification (`src/formal/`)
- Create `src/formal/` directory
- Create `src/formal/mod.rs`
- Create `src/formal/model_checker.rs`, `src/formal/contracts.rs`
- Design-by-contract: preconditions, postconditions, invariants
- `#[requires(expr)]`, `#[ensures(expr)]`, `#[invariant(expr)]`
- Runtime contract checking
- SMT solver integration for static verification (Z3 via FFI)
- Model checking for concurrent programs
- Refinement types (subset of values satisfying predicate)
- Total functional programming (no divergence)

---

## GIAI ĐOẠN 12: DOCUMENTATION & EXAMPLES (Tuần 71-74)

### 12.1. Comprehensive Documentation
- Create `docs/` with:
  - Language tutorial (beginner → advanced)
  - Standard library reference (auto-generated from doc comments)
  - Compiler internals guide
  - Contribution guidelines
  - Performance tuning guide
  - Embedded development guide
  - ML/NN cookbook with examples
  - Data science with DataFrame examples

### 12.2. Example Programs
- Create comprehensive examples in `examples/`:
  - ML: MNIST classifier, sentiment analysis, image classification
  - CV: Object detection, face detection, OCR
  - Scientific: FFT analysis, PDE solver, ODE integrator
  - Web: REST API, WebSocket chat, static site generator
  - Game: 2D platformer, breakout clone, Roguelike
  - Embedded: LED blink, sensor reading, motor control
  - Data: CSV analysis, data visualization, statistical tests

---

## PRIORITY ORDER

```
1. Type Checker → Borrow Checker → Proof Engine (foundation for everything)
2. LLVM Backend + GC (runtime performance)
3. Bytecode VM + Bytecode Compiler (interpreter performance)
4. Tensor + Autograd + NN (AI/ML core)
5. DataFrame + Statistics + Visualization (data science)
6. WASM + JVM + .NET + C + PyO3 (multi-platform)
7. All other stdlib modules
8. Tooling (debugger, profiler, LSP, formatter, linter, REPL, package manager)
9. Innovative features
```

---

## KEY FILES TO CREATE/MODIFY

### New Files (Major)
- `src/frontend/type_checker.rs` - Full HM type inference
- `src/ownership/borrow_checker.rs` - Full borrow checker
- `src/safety/proof_engine.rs` - Safety proof engine
- `src/backend/bytecode_compiler.rs` - AST → bytecode
- `src/backend/llvm_backend.rs` - LLVM via inkwell
- `src/backend/wasm_backend.rs` - WASM binary encoder
- `src/backend/jvm_backend.rs` - JVM class file generation
- `src/backend/clr_backend.rs` - .NET CIL generation
- `src/backend/c_codegen.rs` - C code generation
- `src/runtime/gc.rs` - Generational GC
- `src/ml/autograd.rs` - Autograd engine
- `src/ml/nn.rs` - Neural network layers
- `src/data/dataframe.rs` - Full DataFrame
- `src/tools/lsp.rs` - Language Server Protocol
- `src/tools/debugger.rs` - Debugger with DAP
- `src/tools/profiler.rs` - CPU/Memory profiler
- `src/optimization/auto_parallel.rs` - Auto-parallelization
- `src/distributed/mod.rs` - Distributed computing

### Files to Extend
- `src/backend/vm.rs` - Complete VM execution loop
- `src/backend/jit.rs` - Implement actual JIT
- `src/runtime/tensor.rs` - Complete tensor ops
- `src/cv/image.rs` - Complete CV functions
- `src/runtime/async_runtime.rs` - Complete async impl
- `src/runtime/net/http.rs` - Complete HTTP server
- `src/frontend/parser.rs` - Add missing constructs

### Crates to Add to Cargo.toml
```toml
inkwell = "0.2"          # LLVM wrapper
polars = "0.35"           # DataFrame
plotters = "0.3"          # Visualization
rustfft = "6.1"           # FFT
llama-rs = "0.2"          # LLM inference (or direct llama.cpp FFI)
ort = "1.15"             # ONNX Runtime
rayon = "1.8"             # Already present, use more
winit = "0.29"            # GUI window
kira = "0.8"              # Audio
```