---
name: WClang Full Implementation Roadmap
overview: Implement all 18 phases (~550 tasks) of WClang roadmap from Phase 0 (Foundation) to Phase 18 (Formal Methods), covering Performance (JIT/VM), ML/AI, Data Science, Web/Networking, Embedded, Mobile, GUI/Games, Scientific Computing, Ecosystem, Blockchain, CV, NLP, Audio, Cloud/DevOps, Security, Tooling, Distributed, and Formal Methods.
todos:
  - id: phase1
    content: "Phase 1: Bytecode VM + JIT Compiler + SIMD (src/backend/vm.rs, src/backend/jit.rs, src/runtime/gc.rs)"
    status: completed
  - id: phase2
    content: "Phase 2: ML/AI - Tensors, GPU, ONNX, NN Layers, Autograd, LLM (src/ml/)"
    status: completed
  - id: phase3
    content: "Phase 3: Data Science - DataFrame, Statistics, Visualization, Signal Processing (src/data/)"
    status: completed
  - id: phase4
    content: "Phase 4: Web & Networking - HTTP Server/Client, Database ORM, Auth, API Framework (src/runtime/net.rs)"
    status: completed
  - id: phase5
    content: "Phase 5: Embedded - WASM Target, Bare Metal, FFI, Memory allocators (src/backend/wasm.rs)"
    status: completed
  - id: phase6
    content: "Phase 6: Mobile - iOS/Android LLVM backend, UI Framework (src/mobile/)"
    status: completed
  - id: phase7
    content: "Phase 7: GUI & Games - Window system, ECS, Physics, Rendering (src/gui/, src/game/)"
    status: completed
  - id: phase8
    content: "Phase 8: Scientific Computing - Linear Algebra, Calculus, Optimization (src/scientific/)"
    status: completed
  - id: phase9
    content: "Phase 9: Ecosystem - Package Manager wcp, Docs, IDE Support (src/tools/)"
    status: in_progress
  - id: phase10
    content: "Phase 10: Blockchain & Crypto - Hashing, Encryption, Smart Contracts (src/crypto/)"
    status: pending
  - id: phase11
    content: "Phase 11: Computer Vision - Image Processing, Feature Detection, Object Detection, Video (src/cv/)"
    status: pending
  - id: phase12
    content: "Phase 12: NLP - Text Processing, Vietnamese NLP, Language Models (src/nlp/)"
    status: pending
  - id: phase13
    content: "Phase 13: Audio & Speech - Audio I/O, Processing, ASR, TTS (src/audio/)"
    status: pending
  - id: phase14
    content: "Phase 14: Cloud & DevOps - Docker/K8s, CI/CD, Observability (src/cloud/)"
    status: pending
  - id: phase15
    content: "Phase 15: Security - Cryptography, TLS, Secure Protocols (src/security/)"
    status: pending
  - id: phase16
    content: "Phase 16: Tooling & DX - Build System, REPL, Debugger, Formatter (src/tools/)"
    status: pending
  - id: phase17
    content: "Phase 17: Distributed - Actor Model, Message Queues, Distributed Protocols (src/distributed/)"
    status: pending
  - id: phase18
    content: "Phase 18: Formal Methods - Dependent Types, Effect System, Verification (src/formal/)"
    status: pending
isProject: false
---

# WClang: Complete Roadmap Implementation Plan

This is a **massive multi-year project** (~550 tasks across 18 phases). The plan is structured in dependency order — each phase builds on previous ones.

---

## Current State (Already Done)
- ✅ Phase 0.1: Parser v1, Lexer v1, AST (basic)
- ✅ Phase 0.2: Type system basics, dynamic typing
- ✅ Phase 0.3: Try/Catch/Throw
- ✅ Runtime: Async runtime, Tensor system (basic), Image I/O (basic), CSV/JSON (basic), Logger (basic)
- ✅ Build system: `cargo build --release` working

---

## Phase 1: Performance (Bytecode VM + JIT)
**Why first**: Everything else runs faster once we have a VM/JIT.

### 1.1 Bytecode VM
- Design stack-based instruction set (opcodes for load/store, arithmetic, jumps, calls)
- Implement `src/backend/vm.rs` — interpreter loop with instruction dispatch
- Add constant pool, value encoding (tagged unions)
- Implement call stack, stack frames, register allocator for bytecode
- Add GC (mark-sweep, incremental) — `src/runtime/gc.rs`
- Builtin functions: `print`, `panic`, `catch`, `type_of`, `size_of`, `memcpy`

### 1.2 JIT Compiler
- Baseline JIT with trace compilation
- Hot path detection
- x86-64 code generation backend — `src/backend/jit.rs`
- ARM64 backend
- Optimizations: constant folding, DCE, CSE, loop unrolling, inline caching, type specialization
- Tiered compilation: Tier 1 (interpreter) → Tier 2 (baseline JIT) → Tier 3 (optimizing JIT)

### 1.3 SIMD Vectorization
- CPU detection with `std::arch::is_x86_feature_detected`
- SIMD intrinsics: SSE2, SSE4.2, AVX2, AVX-512, NEON, WASM SIMD
- Vectorized stdlib: `vec_add`, `vec_mul`, `mat_mul`, `str_find`

---

## Phase 2: ML/AI
**Why**: Tensor system exists, needs full ONNX + GPU + NN layers + Autograd + LLM.

### 2.1 Tensor System (Full)
- Storage backends: CPU contiguous, CPU sparse, CUDA, ROCm, Metal, Vulkan Compute
- Operations: element-wise, reduction, linear algebra, convolution, pooling, activation, normalization
- Broadcasting, views, slices, reshaping

### 2.2 GPU Support
- CUDA integration via `cudalink`-style crate
- ROCm via HIP runtime
- Metal via MPS backend + Apple Silicon ANE

### 2.3 ONNX Runtime
- `.onnx` file format support
- Operator registry, graph optimization
- Execution providers: CPU, CUDA, TensorRT
- Model formats: safetensors, ggml/gguf

### 2.4 Neural Network Layers
- Dense/Linear with backward pass
- Convolutional (conv1d/2d/3d, transposed, dilated, depthwise separable)
- Recurrent (RNN, LSTM, GRU, bidirectional)
- Attention (scaled dot-product, multi-head, flash attention)
- Transformer blocks, full stack, positional encoding

### 2.5 Autograd Engine
- Dynamic graph construction, tape-based backprop
- Gradients: `.backward()`, `.grad`, `grad_of(fn)`, Hessian
- Optimizers: SGD, Momentum, Adam, AdamW, RAdam, Adagrad, RMSprop, LR schedulers

### 2.6 LLM Support
- Tokenizer: BPE, WordPiece, SentencePiece
- Inference: text generation, KV-cache, flash attention, quantization
- Examples: Llama2/3, Phi-3, Gemma, Whisper, CLIP

---

## Phase 3: Data Science
### 3.1 DataFrame
- Column-oriented storage, schema inference, null handling
- Operations: `select`, `filter`, `mutate`, `group_by`, `summarize`, `join`, `union`, `concat`, `pivot`, `melt`
- I/O: CSV, JSON, Parquet, Arrow

### 3.2 Statistics
- Descriptive: mean, median, mode, std, var, cov, corr, quantiles, IQR, skewness, kurtosis
- Distributions: Uniform, Normal, Exponential, Binomial, Poisson, Chi-square, t, F, sampling
- Hypothesis testing: t-test, z-test, ANOVA, chi-square, p-value

### 3.3 Visualization
- 2D: `plot`, `scatter`, `bar`, `hist`, `boxplot`, `pie`
- 3D: `plot3`, `surf`, `mesh`, `scatter3`
- `imshow`, `imagesc`, `subplot`, `xlabel`, `ylabel`, `title`, `legend`, `grid`
- Export: PNG, JPEG, SVG, PDF, HTML (plotly), GIF animation

### 3.4 Signal Processing
- FFT: DFT, IDFT, FFT, STFT, spectral density
- Filters: FIR/IIR design, lowpass/highpass/bandpass, convolution, correlation
- Audio: WAV read/write, MP3/FLAC decode, spectrogram, MFCC

---

## Phase 4: Web & Networking
### 4.1 HTTP Server
- Async HTTP/1.1 parser, request routing
- Middleware system, static file serving
- Template engine (Jinja-like)
- Async runtime: `async`/`await`, task spawning, channels, mutex, `select`

### 4.2 HTTP Client
- Full request/response: GET, POST, PUT, DELETE, headers, query params
- JSON body, multipart, file uploads
- Stream response, auto decompression, connection pooling
- HTTP/2, HTTP/3 (QUIC), retry with backoff, rate limiting

### 4.3 Database
- SQL: SQLite, PostgreSQL, MySQL/MariaDB with connection pooling
- NoSQL: Redis client (full), MongoDB, Cassandra, DynamoDB
- ORM: schema migration, query builder, CRUD, relationships, migrations

### 4.4 Authentication
- JWT: HS256, RS256 signing, validation, refresh tokens, claims
- OAuth2: auth code flow, client credentials, PKCE
- Session: cookie-based, server-side store, Redis backend

### 4.5 API Framework
- REST: route attributes, request/response types, OpenAPI/Swagger, versioning
- GraphQL: schema, resolvers, mutations, subscriptions
- gRPC: protobuf compilation, RPC generation, streaming RPC, health checks

---

## Phase 5: Embedded & Systems
### 5.1 WASM Target
- Compiler backend: WASM text format, binary encoder, WASI support
- `wc build --target wasm`, `wc run --wasmtime`, optimizer, DWARF debug

### 5.2 Bare Metal
- `no_std` support, custom allocator, panic handler
- Platforms: ARM Cortex-M, RISC-V, x86 real mode, AVR
- Peripherals: GPIO, UART, I2C, SPI, ADC, DAC, PWM, Timer

### 5.3 FFI
- `@extern("C")`, `#[link]`, C header generation, cbindgen
- Rust interop: `#[no_mangle]`, calling both directions
- Python interop: CPython extension, PyO3, NumPy conversion

### 5.4 Memory
- Allocators: bump, slab, buddy, TLSF
- Smart pointers: `Box<T>`, `Rc<T>`, `Arc<T>`, `Pin<T>`

---

## Phase 6: Mobile
### 6.1 iOS/Android Targets
- LLVM backend: ARM64, Thumb-2, Objective-C interop, JNI
- Platform SDK: UI primitives, camera, sensors, notifications, file system

### 6.2 UI Framework
- Declarative UI: `@widget`, state management, flexbox layout, events
- Components: Button, TextField, Label, List, Grid, Image, Video, Navigation
- Platform widgets: SwiftUI wrapper, Compose wrapper

---

## Phase 7: GUI & Games
### 7.1 Desktop GUI
- Window system: creation, event loop, input handling, clipboard
- 2D/3D rendering (OpenGL/Vulkan)
- Widget toolkit: declarative widgets, layout, styling, animation

### 7.2 Game Engine
- ECS: entity creation, component storage, system scheduling
- Physics: rigid body, collision detection, constraints
- Rendering: sprite batching, 3D mesh, PBR materials, particles
- Audio: playback, spatial audio, music streaming
- Networking: TCP/UDP, state sync, client-side prediction

---

## Phase 8: Scientific Computing
### 8.1 Linear Algebra
- Matrix decomposition: LU, QR, SVD
- Eigenvalues/eigenvectors, solving linear systems, sparse matrices

### 8.2 Calculus
- Numerical integration, ODE solvers (Euler, RK4), PDE support, auto-differentiation

### 8.3 Optimization
- Gradient descent, Newton-Raphson, simulated annealing, genetic algorithms

---

## Phase 9: Ecosystem
### 9.1 Package Manager (`wcp`)
- `wcp install`, `wcp publish`, `wcp search`, version resolution, lock files
- Registry at `wclang.io/packages`, manifest `wc.toml`, semantic versioning

### 9.2 Documentation
- Book: getting started, language tour, stdlib reference, tutorials
- API docs auto-generated from source with search and cross-references
- Examples gallery: ML, web, games, embedded, data science

### 9.3 IDE Support
- VS Code extension: syntax highlighting, IntelliSense, LLDB debugger, hover docs
- Language Server: goto definition, find references, rename, format, diagnostics
- Other IDEs: JetBrains plugin, Neovim (LSP), Emacs, Sublime

---

## Phase 10: Blockchain & Crypto
### 10.1 Cryptography
- Hashing: SHA-256, SHA-3, Blake2/3, MD5, Keccak
- Encryption: AES-128/256, ChaCha20-Poly1305, X25519, ECIES
- Signatures: ECDSA, Ed25519, Schnorr, BLS12-381

### 10.2 Blockchain
- Smart contracts: VM, gas metering, storage, event logs
- Consensus: proof of stake, validator duties, slashing
- EVM compatibility: Solidity compilation, bytecode generation, ABI encoding

---

## Phase 11: Computer Vision
### 11.1 Image Processing
- I/O: JPEG, PNG, BMP, TIFF, WebP
- Operations: resize, crop, rotate, flip, color space conversion, brightness/contrast
- Filters: Gaussian, Sobel, Laplacian, Canny, morphological, median, sharpen

### 11.2 Feature Detection
- Corners: Harris, Shi-Tomasi, FAST
- Keypoints: SIFT, ORB, AKAZE, descriptor matching
- Lines/Circles: Hough, probabilistic Hough, contour detection

### 11.3 Object Detection
- YOLO integration, SSD/Faster-RCNN support
- Semantic/instance/panoptic segmentation, U-Net
- Face detection: Haar, MTCNN, RetinaFace, landmarks

### 11.4 Video Processing
- VideoCapture/VideoWriter, FFmpeg integration, RTSP/HTTP streams
- Frame differencing, optical flow, background subtraction
- MJPEG/RTSP/WebRTC/HLS/DASH streaming

---

## Phase 12: NLP
### 12.1 Text Processing
- Tokenization: word, subword, char
- Lemmatization, stemming, POS tagging, NER, sentence splitting
- Features: bag of words, TF-IDF, Word2Vec, GloVe, FastText

### 12.2 Vietnamese NLP
- Vietnamese tokenizer, accent handling, traditional/simplified conversion
- PhoBERT, viphc models, Vietnamese embeddings, Vietnamese NER

### 12.3 Language Models
- Text generation, prompt engineering, chat templates, streaming
- Translation: MarianMT, NLLB, custom fine-tuning
- Summarization, QA, RAG pipeline

---

## Phase 13: Audio & Speech
### 13.1 Audio I/O
- Formats: WAV, MP3, FLAC, AAC, OGG
- Capture: microphone, system audio, multi-channel, sample rate conversion

### 13.2 Audio Processing
- FFT spectrum, mel spectrogram, MFCC, chroma, beat detection
- Effects: gain, normalize, fade, crossfade, pitch shift, time stretch
- Synthesis: oscillators, ADSR, filters, simple synth engine

### 13.3 Speech Recognition
- Whisper, Vosk, Coqui STT, streaming recognition
- Speaker diarization, punctuation, timestamps

### 13.4 Text-to-Speech
- Coqui TTS, Piper, Edge TTS, custom voice training
- Multiple voices, prosody control, SSML, streaming

---

## Phase 14: Cloud & DevOps
### 14.1 Cloud Native
- Docker image generation, multi-stage builds, OCI compliance
- Kubernetes client, Helm chart generation, Kustomize, deployment manifests
- AWS SDK, Azure SDK, GCP SDK, cloud-agnostic abstractions

### 14.2 CI/CD
- Pipeline DSL: `wc ci`, build stages, artifact upload, deployment gates
- GitHub Actions: `wc-action`, matrix builds, caching
- GitLab CI: templates, auto DevOps

### 14.3 Observability
- Logging: structured, levels, aggregation, sampling
- Metrics: Prometheus, StatsD, custom metrics, dashboards
- Tracing: OpenTelemetry, distributed tracing, span propagation
- Health checks: liveness, readiness, startup probes

---

## Phase 15: Security
### 15.1 Cryptography
- Random: CSPRNG, secure bytes, UUID
- Key derivation: PBKDF2, Argon2, Scrypt, HKDF
- Zero-knowledge: proof systems, Merkle proof, commitment schemes

### 15.2 Secure Protocols
- TLS 1.3, certificate validation, mTLS, certificate pinning
- Secure storage: key vault, secrets management, encrypted config

### 15.3 Security Tools
- Static analysis, security linting, dependency scanning
- Hardening: ASan, MSan, stack canaries, RELRO, PIE

---

## Phase 16: Tooling & DX
### 16.1 Build System
- `wc build`: incremental, parallel, caching, cross-compilation
- Package management: resolution, lockfile, workspace, monorepo

### 16.2 REPL
- Multi-line input, history (readline), tab completion, error highlighting
- Jupyter kernel, Colab compatibility, rich output, widget support

### 16.3 Debugger
- LLDB integration: breakpoints, watchpoints, step execution, variable inspection
- Profiler: CPU, memory, allocation tracking, flamegraph

### 16.4 Formatter & Linter
- `wc fmt`: configurable style, language-aware
- `wc lint`: rules, auto-fix, security rules

---

## Phase 17: Distributed & Replication
### 17.1 Distributed Computing
- Actor model: creation, message passing, supervision, dead letter
- Message queues: Kafka, RabbitMQ, NATS, Pulsar
- Protocols: Raft consensus, two-phase commit, vector clocks, CRDT

### 17.2 Data Processing
- Batch: MapReduce, pipeline, shuffle
- Stream: window operations, state management, exactly-once
- Parallel: thread pools, SIMD, multi-process, NUMA awareness

---

## Phase 18: Formal Methods
### 18.1 Type System Extensions
- Dependent types: value-level types, type-level computation, proof terms
- Effect system: handlers, inference, polymorphism
- Refinement types: preconditions, postconditions, invariants

### 18.2 Verification
- Contract checking: pre/post, class invariants, loop invariants
- Model checking: CBMC, bounded model checking, counterexamples
- Property-based testing: random generators, shrinking, coverage-guided fuzzing

---

## Implementation Strategy

```mermaid
flowchart TD
    subgraph Phase0["Phase 0: Foundation ✅"]
        F0[Parser, Lexer, AST, Type System, Error Handling]
    end
    
    subgraph Phase1["Phase 1: Performance 🔴"]
        P1[Bytecode VM, JIT Compiler, SIMD]
    end
    
    subgraph Phase2["Phase 2: ML/AI"]
        P2[Tensors, GPU, ONNX, NN Layers, Autograd, LLM]
    end
    
    subgraph Phase3["Phase 3: Data Science"]
        P3[DataFrame, Statistics, Visualization, Signal Processing]
    end
    
    subgraph Phase4["Phase 4: Web & Networking"]
        P4[HTTP Server, HTTP Client, Database, Auth, API Framework]
    end
    
    subgraph Phase5["Phase 5: Embedded & Systems"]
        P5[WASM, Bare Metal, FFI, Memory]
    end
    
    subgraph Phase6to18["Phases 6-18"]
        P6[Mobile]
        P7[GUI & Games]
        P8[Scientific Computing]
        P9[Ecosystem]
        P10[Blockchain & Crypto]
        P11[Computer Vision]
        P12[NLP]
        P13[Audio & Speech]
        P14[Cloud & DevOps]
        P15[Security]
        P16[Tooling & DX]
        P17[Distributed]
        P18[Formal Methods]
    end
    
    F0 --> P1
    P1 --> P2
    P2 --> P3
    P3 --> P4
    P4 --> P5
    P5 --> P6
    P6 --> P7
    P7 --> P8
    P8 --> P9
    P9 --> P10
    P10 --> P11
    P11 --> P12
    P12 --> P13
    P13 --> P14
    P14 --> P15
    P15 --> P16
    P16 --> P17
    P17 --> P18
```

### Key Dependencies
1. **Phase 1 (JIT/VM)** must come before everything else for performance
2. **Phase 2 (ML/AI)** depends on Phase 1 for GPU-accelerated tensors
3. **Phase 3 (Data Science)** builds on existing CSV/JSON + new DataFrame
4. **Phase 4 (Web)** depends on existing async runtime
5. **Phase 5 (WASM)** needs the JIT compiler targeting WASM
6. **Phase 11 (CV)** builds on existing image I/O

### Execution Approach
This plan requires systematic implementation phase-by-phase. Each phase should be validated with tests before moving to the next. The estimated total effort is **multi-year** for a small team.