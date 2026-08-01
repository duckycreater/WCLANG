# WClang — Multi-Paradigm Language Built in Rust

**WClang** (W Compiler Language) is a general-purpose, multi-paradigm programming language built entirely in Rust. It unifies Systems Programming, Data Science, AI/ML, and Web Development into a single coherent language with world-class tooling.

---

## Key Features

### Seven Pillars Architecture

| Pillar | Description |
|--------|-------------|
| **Systems Programming** | Memory safety via ownership/borrowing, zero-cost abstractions, native performance |
| **Tensor Math & AI** | First-class tensors, neural network layers, autograd, ONNX import |
| **Computer Vision** | Built-in image processing, webcam access, MJPEG streaming — no OpenCV |
| **Web Server DSL** | Declarative HTTP and WebSocket servers with routing |
| **Data Science** | DataFrames, CSV, JSON, Signal Processing, Statistics |
| **Functional Programming** | First-class functions, closures, pattern matching, algebraic data types |
| **Reactive UI** | Signals, Effects, and HTML DSL for declarative UI |

### Auto-Fix Compiler

Errors happen. `wclang fix` automatically corrects common syntax mistakes using 18+ rule-based patterns. For complex logic errors, it falls back to an LLM API (Groq/xAI) when online — or your local rule engine when offline.

```bash
wclang fix hello.wc
```

### Explainable Memory Safety (EMSE)

A formal proof engine that verifies memory safety rules and generates safety certificates. The borrow checker tracks ownership states and borrows at compile time, producing human-readable counterexamples when violations are detected.

```bash
wclang check --explain unsafe_borrow.wc
```

### 150+ Built-in Functions

A zero-dependency standard library covering:

- **Math**: `abs`, `sqrt`, `pow`, `sin`, `cos`, `tan`, `floor`, `ceil`, `round`, `min`, `max`, `log`, `exp`, `rand`, `randn`
- **Array**: `array_map`, `array_filter`, `array_reduce`, `array_sort`, `array_reverse`, `array_zip`, `array_flat`, `array_find`
- **String**: `string_length`, `string_split`, `string_join`, `string_replace`, `string_contains`, `string_to_upper`, `string_to_lower`, `string_trim`, `string_pad_start`, `string_repeat`
- **Tensor**: `tensor_zeros`, `tensor_ones`, `tensor_rand`, `tensor_matmul`, `tensor_relu`, `tensor_sigmoid`, `tensor_conv2d`, `tensor_max_pool2d`, `tensor_softmax`
- **Computer Vision**: `img_read`, `img_write`, `img_resize`, `img_grayscale`, `img_threshold`, `img_blur`, `img_flip`, `img_crop`, `img_rotate`, `img_draw_rect`, `webcam_read`, `webcam_stream`, `mjpeg_stream`, `detect_faces`, `template_match`
- **HTTP**: `http_get`, `http_post`, `http_put`, `http_delete`, `request`
- **Redis**: `redis_connect`, `redis_set`, `redis_get`, `redis_hset`, `redis_lpush`, `redis_publish`
- **Async**: `async_sleep`, `async_timeout`, `async_race`, `async_all`
- **Testing**: `test.run`, `assert_eq`, `assert_true`, `assert_throws`, `test.bench`

---

## Quick Start

### Installation

```bash
# From source (requires Rust)
cargo build --release
./target/release/wc --version

# Or install via cargo
cargo install --path .
```

### Run a Program

```bash
wclang run hello.wc
```

### Check for Errors

```bash
wclang check hello.wc
wclang check --explain hello.wc   # with EMSE safety proof
```

### Auto-Fix

```bash
wclang fix buggy.wc
```

### Compile to JVM Bytecode or C

```bash
wclang compile-jvm main.wc
wclang compile-c main.wc
```

---

## Language Highlights

### Variables & Functions

```wc
let pi = 3.14159;
const MAX_SIZE = 1000;

fn add(a: int, b: int) -> int {
    return a + b;
}

let result = add(40, 2);
print(result);
```

### Classes & Inheritance

```wc
class Animal {
    init(name: string) {
        self.name = name;
    }

    fn speak(self) -> string {
        return "...";
    }
}

class Dog extends Animal {
    init(name: string) {
        super.init(name);
    }

    fn speak(self) -> string {
        return self.name ++ " says: Woof!";
    }
}

let d = Dog("Buddy");
print(d.speak());
```

### Enums & Pattern Matching

```wc
enum Shape {
    Circle(radius: float),
    Rectangle(width: float, height: float),
    Triangle(base: float, height: float),
}

fn area(s: Shape) -> float {
    match s {
        Shape::Circle(radius) => 3.14159 * radius * radius,
        Shape::Rectangle(w, h) => w * h,
        Shape::Triangle(b, h) => 0.5 * b * h,
    }
}
```

### Async / Await

```wc
async fn fetch_data(url: string) -> string {
    let resp = await http_get(url);
    return resp["body"];
}

async fn main() {
    let data = await fetch_data("https://api.example.com/data");
    print(data);
}
```

### Tensor & AI

```wc
let x = tensor_rand(64, 784);
let w = tensor.randn(512, 784) * 0.01;
let b = tensor_zeros(512);

let z = x @ w.T + b;
let a = relu(z);
let probs = softmax(a);

print("Neural network output shape: " ++ string_join(string_split(string(probs.shape), ","), ", "));
```

### Computer Vision

```wc
let img = img_read("photo.jpg");
let resized = img_resize(img, 224, 224);
let gray = img_grayscale(resized);
let blurred = img_blur(gray, 5);
let edges = img_edge_detect(blurred);
img_write("edges.png", edges);

// Real-time webcam streaming
let cam = webcam_stream(0);
print("Streaming at: http://localhost:8080/stream");
mjpeg_stream(8080, cam);
```

### Web Server DSL

```wc
server my_server {
    port: 8080,

    route GET /api/hello -> {
        return json({ message: "Hello, World!" });
    },

    route POST /api/echo -> |req| {
        return json({ received: req["body"] });
    },

    route GET /ws/chat -> websocket {
        on_message: |ws, msg| {
            ws.send("Echo: " ++ msg);
        },
    }
}
```

### Ownership & Borrowing

```wc
fn print_length(s: string) {
    print(string_length(s));
}

let message = "Hello, WClang!";
print_length(message);   // borrow — message is still valid

let owned = move message;
print_length(owned);      // move — message is moved, no longer usable
```

### Error Handling

```wc
fn divide(a: float, b: float) -> float {
    if b == 0.0 {
        throw "Division by zero";
    }
    return a / b;
}

try {
    let result = divide(10.0, 0.0);
    print(result);
} catch e {
    print("Error: " ++ e);
} finally {
    print("Cleanup");
}
```

### Pipe Operator

```wc
let numbers = [1, 2, 3, 4, 5];

let result = numbers
    |> array_map(|x| x * 2)
    |> array_filter(|x| x > 4)
    |> array_reduce(|acc, x| acc + x, 0);

print(result);  // 18
```

---

## Architecture

```
Source (.wc)
  │
  ▼
┌──────────┐   ┌─────────────┐   ┌──────────────┐   ┌─────────────────┐
│   Lexer  │──▶│   Parser    │──▶│ Type Checker │──▶│  IR Lowering    │
│          │   │             │   │              │   │  (AST → SSA IR) │
└──────────┘   └─────────────┘   └──────────────┘   └─────────────────┘
                                                                │
               ┌─────────────────────────────────────────────────┤
               │                                                 │
               ▼                                                 ▼
     ┌──────────────────┐                          ┌──────────────────┐
     │  Borrow Checker   │                          │  Backend         │
     │  (Ownership +     │                          │  ┌────────────┐  │
     │   Borrow Graph)   │                          │  │ Interpreter│  │
     └──────────────────┘                          │  │ JVM Bytecode│ │
                                                     │  │ C Code Gen  │ │
                                                     │  └────────────┘  │
                                                     └──────────────────┘
```

---

## Backends

| Backend | Status | Description |
|---------|--------|-------------|
| Tree-Walking Interpreter | Stable | Default execution engine |
| JVM Bytecode | Stable | `wclang compile-jvm` |
| C Code Generator | Stable | `wclang compile-c` |
| LLVM JIT | Experimental | Native compilation via LLVM |
| WASM | Experimental | WebAssembly compilation target |
| .NET CLR | Experimental | .NET bytecode target |

---

## Project Structure

```
E:/WClang/
├── Cargo.toml                 # Project manifest
├── README.md                  # Main documentation
├── CHANGELOG.md               # Version history
├── CONTRIBUTING.md            # Contribution guidelines
├── src/
│   ├── bin/wc.rs             # CLI entry point (wclang binary)
│   ├── lib.rs                 # Core library exports
│   ├── frontend/              # Lexer, Parser, AST, Type Checker
│   │   ├── lexer.rs           # Fast lexer with O(1) char lookup
│   │   ├── parser.rs          # Parser core (recursive descent)
│   │   ├── ast.rs             # Abstract Syntax Tree definitions
│   │   ├── declarations.rs    # Fn/class/enum/trait/import parsing
│   │   ├── statements.rs      # If/while/for/match/try parsing
│   │   ├── expressions.rs     # Binary/lambda/call parsing
│   │   └── type_checker.rs   # Hindley-Milner type inference
│   ├── midend/               # IR lowering (WIP)
│   │   ├── ir.rs             # SSA IR type definitions
│   │   └── lowering.rs       # AST → SSA IR (placeholder)
│   ├── backend/              # Interpreters and code generators
│   │   ├── interpreter.rs     # Tree-walking interpreter (~1296 lines)
│   │   ├── builtins.rs       # 150+ built-in functions (~1809 lines)
│   │   ├── values.rs         # Runtime value types
│   │   ├── environment.rs    # Scoped environment management
│   │   ├── ffi.rs            # Foreign Function Interface
│   │   ├── ast_nodes.rs      # Backend AST nodes
│   │   ├── bytecode_compiler.rs  # Bytecode compiler
│   │   ├── jit.rs            # JIT compilation (WIP)
│   │   ├── c_codegen.rs      # C code generation (stable)
│   │   ├── jvm_backend.rs    # JVM bytecode backend (stable)
│   │   ├── llvm_backend.rs    # LLVM backend (experimental)
│   │   ├── wasm_backend.rs    # WebAssembly backend (experimental)
│   │   ├── clr_backend.rs    # .NET CLR backend (experimental)
│   │   ├── llvm/             # LLVM infrastructure
│   │   ├── wasm/             # WebAssembly infrastructure
│   │   ├── jvm/              # JVM bytecode infrastructure
│   │   └── clr/              # .NET CLR infrastructure
│   ├── ownership/            # Memory ownership and borrow checking
│   │   ├── ownership_graph.rs  # Ownership state tracking
│   │   ├── borrow_intervals.rs # Borrow lifetime intervals
│   │   ├── borrow_checker.rs  # Compile-time borrow verification
│   │   ├── alias_analysis.rs  # Pointer alias analysis
│   │   ├── lifetimes.rs       # Lifetime inference
│   │   └── interior_mutability.rs
│   ├── safety/                # EMSE safety proof engine
│   │   ├── safety_rules.rs    # 3 axioms + derived rules
│   │   ├── proof_engine.rs   # Formal proof generation
│   │   └── counter_example.rs  # Safety violation counterexamples
│   ├── explain/               # Explanation and visualization
│   │   ├── proof.rs           # Safety certificate rendering
│   │   ├── rule_trace.rs      # Rule application traces
│   │   ├── timeline_view.rs   # Borrow timeline ASCII view
│   │   └── diagnostics.rs     # Diagnostic messages
│   ├── runtime/               # Standard library runtime
│   │   ├── tensor.rs          # 70+ tensor operations (~1068 lines)
│   │   ├── async_runtime.rs   # Tokio-based async/await (~484 lines)
│   │   ├── core.rs            # Core runtime functions
│   │   ├── io.rs              # I/O operations
│   │   ├── fs.rs              # File system operations
│   │   ├── net.rs             # Networking (TCP/UDP)
│   │   ├── http.rs            # HTTP client
│   │   ├── websocket.rs        # WebSocket support
│   │   ├── cache.rs           # Redis client
│   │   ├── logger.rs          # Structured logging
│   │   ├── memory.rs          # Memory management
│   │   ├── gc.rs              # Garbage collection
│   │   ├── database.rs        # Database operations
│   │   └── auth.rs            # Authentication
│   ├── ml/                     # Machine learning
│   │   ├── autograd.rs        # Automatic differentiation (~3500 lines)
│   │   ├── onnx.rs            # ONNX model import (~1357 lines)
│   │   ├── nn.rs              # Neural network layers
│   │   ├── optimizers.rs      # SGD, Adam, etc.
│   │   ├── tensor_ext.rs      # Tensor extensions
│   │   ├── tokenizer.rs       # Text tokenization
│   │   └── llm.rs             # LLM support
│   ├── cv/                     # Computer vision
│   │   ├── image.rs           # Image processing (~2743 lines)
│   │   ├── video.rs           # Video capture/streaming (~503 lines)
│   │   ├── feature_detection.rs # Feature extraction
│   │   └── object_detection.rs # Object/face detection
│   ├── data/                   # Data structures and analysis
│   │   ├── dataframe.rs        # DataFrame implementation (~1928 lines)
│   │   ├── statistics.rs       # Statistical functions
│   │   ├── signal.rs           # Signal processing
│   │   └── visualization.rs    # Chart/plot generation
│   ├── scientific/             # Scientific computing
│   │   ├── calculus.rs         # Integration, differentiation, ODE/PDE (~2534 lines)
│   │   ├── linear_algebra.rs   # BLAS-like operations
│   │   └── optimization.rs     # Numerical optimization
│   ├── game/                   # Game development framework
│   │   ├── ecs.rs            # Entity-Component-System (~2073 lines)
│   │   ├── physics.rs          # Physics simulation
│   │   ├── audio.rs           # Audio playback
│   │   └── networking.rs      # Multiplayer networking
│   ├── gui/                    # GUI framework
│   │   ├── window.rs          # Window management (~687 lines)
│   │   ├── widgets.rs         # UI widgets
│   │   ├── rendering.rs       # Graphics rendering
│   │   └── input.rs           # Input handling
│   ├── embedded/               # Embedded systems
│   │   ├── baremetal.rs       # GPIO, UART, I2C, SPI, ADC, PWM (~2838 lines)
│   │   ├── targets.rs         # Target platform support
│   │   ├── allocators.rs      # Custom allocators
│   │   ├── ffi.rs             # FFI for embedded
│   │   └── wasm.rs            # WASM embedded support
│   ├── polyglot/              # Multi-language interop
│   │   ├── ffi.rs             # Universal FFI layer (~759 lines)
│   │   ├── runtime_value.rs   # Runtime value interchange
│   │   ├── type_registry.rs   # Type registration
│   │   ├── marshaling.rs      # Type marshaling
│   │   ├── error_handling.rs  # Cross-language errors
│   │   ├── languages.rs       # Language registry
│   │   └── bridges/           # Language-specific bridges
│   │       ├── python.rs      # PyO3 bridge (~597 lines)
│   │       ├── rust.rs        # Rust direct bridge
│   │       ├── c_lang.rs      # C/libffi bridge
│   │       ├── java.rs        # JNI bridge
│   │       ├── wasm.rs        # WASM bridge
│   │       ├── lua.rs         # Lua bridge
│   │       ├── go_lang.rs     # Go bridge
│   │       ├── julia.rs       # Julia bridge
│   │       ├── r_lang.rs      # R bridge
│   │       ├── swift.rs       # Swift bridge
│   │       ├── dotnet.rs      # .NET bridge
│   │       ├── zig.rs         # Zig bridge
│   │       └── matlab.rs      # MATLAB bridge
│   ├── meta/                   # Metaprogramming
│   │   ├── macros.rs          # Hygienic macro system (~1141 lines)
│   │   ├── comptime.rs        # Compile-time evaluation
│   │   └── dsl.rs            # DSL construction
│   ├── optimization/           # Performance optimization
│   │   ├── ai_optimizer.rs    # AI-assisted optimization (~1556 lines)
│   │   └── auto_parallel.rs     # Auto-parallelization
│   ├── distributed/            # Distributed computing
│   │   ├── cluster.rs         # Node discovery, consensus (~1522 lines)
│   │   ├── actors.rs         # Actor model with ask/tell (~1552 lines)
│   │   └── data.rs           # Data sharding
│   ├── mobile/                 # Mobile development
│   │   ├── sensors.rs         # Accelerometer, GPS, etc. (~902 lines)
│   │   ├── ui.rs            # Mobile UI
│   │   ├── notifications.rs   # Push notifications
│   │   └── targets.rs        # Mobile targets
│   ├── formal/                 # Formal methods
│   │   ├── contracts.rs       # Design-by-contract (~1763 lines)
│   │   └── model_checker.rs   # Model checking
│   ├── testing/                # Testing infrastructure
│   │   ├── runner.rs         # Test runner (~218 lines)
│   │   ├── assertions.rs       # Test assertions
│   │   └── macros.rs         # Test macros
│   ├── tools/                  # Developer tools
│   │   ├── agent.rs           # Auto-fix engine (~359 lines)
│   │   ├── repl.rs           # Interactive REPL (~750 lines)
│   │   ├── formatter.rs       # Code formatter (~295 lines)
│   │   ├── linter.rs         # Static analysis
│   │   ├── debugger.rs        # Debugger
│   │   ├── profiler.rs        # Performance profiling
│   │   ├── build.rs          # Build system
│   │   └── package_manager.rs # Package management
│   ├── cfg/                    # Control flow graphs (placeholder)
│   ├── ide/                    # IDE integration (stubs)
│   │   ├── plugin.rs         # Editor plugins
│   │   └── git.rs            # Git integration
│   ├── bindings/               # Python bindings (stub)
│   │   └── python.rs
│   └── python_extension/        # Python extension support
│       ├── mod.rs             # PyO3 module (~343 lines)
│       └── numpy_interop.rs   # NumPy interop
├── docs/                       # Documentation
├── examples/                   # Sample programs (~95 .wc files)
├── projects/                   # Domain-specific project templates (8 domains)
└── .github/workflows/          # CI/CD pipelines
```

---

## Status

| Component | Status |
|-----------|--------|
| Lexer | Stable |
| Parser (Rust) | Stable |
| Type Checker | Stable |
| Interpreter | Stable |
| Built-in Functions (150+) | Stable |
| Async Runtime (Tokio) | Stable |
| Computer Vision | Stable |
| Tensor / AI | Stable |
| Web Server DSL | Stable |
| Ownership / Borrow Checker | Stable |
| EMSE Proof Engine | Stable |
| Auto-Fix Engine | Stable |
| JVM Backend | Stable |
| C Backend | Stable |
| REPL | Stable |
| Code Formatter | Stable |
| Auto-Fix Agent (LLM) | Stable |
| PyO3 Python Extension | Stable |
| Reactive UI | WIP |
| LLVM Backend | Experimental |
| WASM Backend | Experimental |
| .NET CLR Backend | Experimental |
| Polyglot Bridges | Partial (Python bridge stable, others alpha) |
| Distributed (Cluster, Actors) | Substantial (stubs) |
| Scientific (Calculus, ECS, etc.) | Substantial (stubs) |
| IR Optimizer | WIP (lowering.rs is placeholder) |

---

## Contributing

See [CONTRIBUTING.md](./CONTRIBUTING.md) for guidelines on how to contribute to WClang.

## License

MIT License
