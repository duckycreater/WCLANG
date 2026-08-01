# WClang Presentation Script

**Tác giả:** Nguyễn Minh Đức
**Phiên bản:** v4.0 (May 2026)
**GitHub:** https://github.com/duckycreater/WCLANG

---

## Slide 1: Tiêu đề

```
       ██╗   ██╗ ██████╗ ██╗  ██╗███████╗██╗     ██╗      █████╗ ███████╗████████╗
       ██║   ██║██╔═══██╗╚██╗██╔╝██╔════╝██║     ██║     ██╔══██╗██╔════╝╚══██╔══╝
       ██║   ██║██║   ██║ ╚███╔╝ █████╗  ██║     ██║     ███████║███████╗   ██║
       ╚██╗ ██╔╝██║   ██║ ██╔██╗ ██╔══╝  ██║     ██║     ██╔══██║╚════██║   ██║
        ╚████╔╝ ╚██████╔╝██╔╝ ██╗███████╗███████╗███████╗██║  ██║███████║   ██║
         ╚═══╝   ╚═════╝ ╚═╝  ╚═╝╚══════╝╚══════╝╚══════╝╚═╝  ╚═╝╚══════╝   ╚═╝

                     A Multi-Paradigm Programming Language

          Unifying Systems, Vision, Web & Data Science


                      100% Rust • 150+ Built-in Functions
                 Memory Safety • Auto-Fix Compiler • Native CV
```

---

## Slide 2: Giới thiệu WClang

**WClang là gì?**

WClang là một ngôn ngữ lập trình **ĐA MÔ HÌNH (multi-paradigm)** thế hệ mới, được xây dựng hoàn toàn bằng ngôn ngữ **RUST**.

```
┌─────────────────────────────────────────────────────────────────┐
│  WClang kết hợp 7 lĩnh vực trong MỘT NGÔN NGỮ DUY NHẤT:       │
│                                                                 │
│    🖥️ Systems Programming    🧠 Tensor Math & AI               │
│    📷 Computer Vision        🌐 Web Server DSL                 │
│    📊 Data Science           🔄 Functional Programming         │
│    ⚛️ Reactive UI                                              │
└─────────────────────────────────────────────────────────────────┘
```

**Bài toán WClang giải quyết:**

> "Làm sao để một nhà phát triển có thể xử lý Systems Programming, Computer Vision, Web Server và Data Science trong cùng một ngôn ngữ, với an toàn bộ nhớ được đảm bảo ở mức compiler?"

---

## Slide 3: Kiến trúc Compiler Pipeline

```
┌──────────────────────────────────────────────────────────────────────┐
│                     WCLANG COMPILER PIPELINE                            │
├────────────┬───────────┬────────────┬────────────┬─────────────────────┤
│  FRONTEND  │  MIDEND   │  BACKEND   │  RUNTIME   │       TOOLS         │
├────────────┼───────────┼────────────┼────────────┼─────────────────────┤
│            │           │            │            │                     │
│  Lexer     │  IR       │  Tree-     │  Memory    │  Rule-based         │
│  (58+ Tok) │  Lowering │  walking   │  Manager   │  Fix Engine         │
│            │  + CFG     │  Interp.   │            │  (18 patterns)      │
│  Parser    │           │            │  Values    │                     │
│  (4 mods)  │  Borrow   │  JVM       │            │  EMSE Engine        │
│            │  Checker   │  Bytecode  │  150+      │  (Safety Proof)     │
│  AST       │  (4 errs) │            │  Built-ins │                     │
│  (35+ Stmt │           │  C         │            │  Proof Engine       │
│   40+ Expr)│  Type     │  Code Gen  │  Async     │                     │
│            │  Checker   │            │  Runtime   │  Auto-Fix (LLM)    │
│  Type      │  (25+     │  LLVM      │            │                     │
│  Checker   │  WCType)  │  JIT (WIP) │  Tokio     │  Testing           │
│            │           │            │  Runtime   │  Framework         │
└────────────┴───────────┴────────────┴────────────┴─────────────────────┘
```

**Thống kê Codebase:**
- Tổng: **7000+ dòng Rust** (48+ files)
- Tests: **127+ automated tests**
- 100% hand-written (không dùng LLVM/ANTLR)

---

## Slide 4: 7 Giai đoạn Compiler

### GIAI ĐOẠN 1: LEXICAL ANALYSIS (Lexer)
- Chuyển đổi mã nguồn → tokens
- Hỗ trợ: 58+ token types, keywords, operators, string literals, số, comments

### GIAI ĐOẠN 2: SYNTACTIC ANALYSIS (Parser)
- Recursive descent parser + Precedence climbing (9 mức)
- Modules: declarations.rs, statements.rs, expressions.rs

### GIAI ĐOẠN 3: TYPE CHECKER (Hindley-Milner)
- Bidirectional type inference với 25+ WCType variants
- Generic instantiation, trait constraints

### GIAI ĐOẠN 4: SEMANTIC ANALYSIS (Borrow Checker)
- Phát hiện 4 loại lỗi bộ nhớ:
  - ❌ Use-After-Move
  - ❌ Conflicting Borrow
  - ❌ Move-While-Borrowed
  - ❌ Double Mutable Borrow

### GIAI ĐOẠN 5: EMSE PROOF ENGINE
- Chứng minh 3 tiên đề an toàn: Exclusivity, Move Semantics, Lifetime Bounds
- Sinh SafetyCertificate hoặc CounterExample

### GIAI ĐOẠN 6: IR LOWERING
- AST → SSA-style IR với CFG basic blocks
- if/else, while, for-in, match → CFG

### GIAI ĐOẠN 7: BACKENDS & RUNTIME
- Tree-walking Interpreter + JVM Bytecode + C Code Gen
- 150+ built-in functions, Tokio async runtime

---

## Slide 5: Bảy Trụ cột của WClang

```
┌────────────────────────────────────────────────────────────────────┐
│              7 PILLARS - SIGNATURE FEATURES                       │
├────────────────────────────────────────────────────────────────────┤
│                                                                    │
│  1. 🖥️  SYSTEMS PROGRAMMING                                      │
│     Ownership, Borrowing, Unsafe blocks, RAII                     │
│                                                                    │
│  2. 🧠  TENSOR MATH & AI                                         │
│     First-class tensors, matrix multiply (@), neural networks    │
│     autograd, optimizers (SGD, Adam)                           │
│                                                                    │
│  3. 📷  COMPUTER VISION                                          │
│     Native image processing, webcam, MJPEG streaming            │
│                                                                    │
│  4. 🌐  WEB SERVER DSL                                          │
│     Declare HTTP/WebSocket routes directly in language              │
│                                                                    │
│  5. 📊  DATA SCIENCE                                            │
│     CSV/DataFrame kiểu pandas, JSON, statistics, signal proc   │
│                                                                    │
│  6. 🔄  FUNCTIONAL PROGRAMMING                                  │
│     Pipe operator (|>), closures, pattern matching, traits      │
│                                                                    │
│  7. ⚛️  REACTIVE UI [WIP]                                       │
│     Signals, Effects, Components với HTML DSL                    │
│                                                                    │
└────────────────────────────────────────────────────────────────────┘
```

---

## Slide 6: Demo Code - Classes & Pattern Matching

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

enum Shape {
    Circle(radius: float),
    Rectangle(width: float, height: float),
}

fn area(s: Shape) -> float {
    match s {
        Shape::Circle(r) => 3.14159 * r * r,
        Shape::Rectangle(w, h) => w * h,
    }
}

fn main() {
    let d = Dog("Buddy");
    println(d.speak());
    let c = Shape::Circle(5.0);
    println(area(c));
}
```

---

## Slide 7: Demo Code - Computer Vision

```wc
fn main() {
    // Đọc và xử lý ảnh
    let img = img_read("photo.jpg");
    let resized = img_resize(img, 224, 224);
    let gray = img_grayscale(resized);
    let blurred = img_blur(gray, 5);
    let edges = img_edge_detect(blurred);
    img_write("edges.png", edges);

    // Webcam capture & MJPEG streaming @30 FPS
    let frame = webcam_read(0);
    img_write("snapshot.png", frame);
    let cam = webcam_stream(0);
    mjpeg_stream(8080, cam);

    // Face detection
    let faces = detect_faces("photo.jpg");
}
```

**CV Functions:** img_read, img_write, conv2d, img_resize, img_grayscale, img_threshold, img_blur, img_flip, img_crop, img_rotate, img_draw_rect, img_edge_detect, webcam_read, webcam_stream, mjpeg_stream, detect_faces, template_match

---

## Slide 8: Demo Code - Tensor & AI

```wc
fn main() {
    // Tensor creation
    let x = tensor([[1.0, 2.0], [3.0, 4.0]]);
    let zeros = tensor_zeros(3, 4);
    let rand_mat = tensor_rand(64, 784);

    // Matrix multiplication
    let z = x @ y.T;

    // Activation functions
    let a = relu(z);
    let b = sigmoid(z);
    let probs = softmax(a);

    // Convolution
    let kernel = tensor([[-1.0, -1.0, -1.0], [-1.0, 8.0, -1.0], [-1.0, -1.0, -1.0]]);
    let edges = conv2d(image, kernel);
    let pooled = max_pool2d(edges, 2, 2);
}
```

---

## Slide 9: Demo Code - Data Science & Functional

```wc
fn main() {
    // Pipe operator - Functional data flow
    let result = [1, 2, 3, 4, 5]
        |> array_map(|x| x * 2)
        |> array_filter(|x| x > 4)
        |> array_reduce(|acc, x| acc + x, 0);
    // result == 18

    // Pattern matching
    let grade = match score {
        90 => "A — Excellent",
        80 => "B — Good",
        70 => "C — Average",
        _  => "F — Needs improvement",
    };

    // CSV/DataFrame - Pandas-like
    let data = csv_read("dataset.csv");
    let filtered = df_filter(data, "age", ">", 25);
    let sorted = df_sort(filtered, "salary", false);
}
```

---

## Slide 10: Auto-Fix Compiler - Điểm độc đáo

```
┌────────────────────────────────────────────────────────────────────┐
│                     AUTO-FIX ENGINE                                  │
├────────────────────────────────────────────────────────────────────┤
│                                                                    │
│   ┌─────────────────┐      ┌─────────────────┐                    │
│   │   OFFLINE       │      │    ONLINE       │                    │
│   │   (Rule-based)  │ ───► │    (LLM API)    │                    │
│   │   18 patterns   │      │   Groq/Llama-3  │                    │
│   └─────────────────┘      └─────────────────┘                    │
│          │                         │                              │
│          └──────────┬────────────────┘                              │
│                       │                                             │
│              ┌───────▼───────┐                                    │
│              │  Auto-Fallback │                                    │
│              │  (khi mất mạng)│                                    │
│              └───────────────┘                                    │
│                                                                    │
│   ✅ Không cần internet vẫn sửa được lỗi cú pháp phổ biến        │
│   ✅ Khi có mạng: LLM phân tích lỗi logic phức tạp                │
│   ✅ Độ ổn định tuyệt đối - Network Fault Tolerance              │
│                                                                    │
└────────────────────────────────────────────────────────────────────┘
```

---

## Slide 11: Memory Safety - EMSE Engine

**EMSE: Explainable Memory Safety Engine**

```
┌────────────────────────────────────────────────────────────────────┐
│                      SAFETY PROOF ENGINE                            │
├────────────────────────────────────────────────────────────────────┤
│                                                                    │
│  AXIOM-1: EXCLUSIVITY                                             │
│  └── Không đồng thời shared + mutable borrow                      │
│                                                                    │
│  AXIOM-2: MOVE SEMANTICS                                         │
│  └── Không dùng sau khi move                                     │
│                                                                    │
│  AXIOM-3: LIFETIME BOUNDS                                        │
│  └── Borrow không sống lâu hơn owner                              │
│                                                                    │
│  ┌──────────────────────────────────────────────────────────────┐ │
│  │  $ wclang check test.wc --explain                            │ │
│  │  ✅ Safety Certificate GRANTED for function: main            │ │
│  │  Rules verified: ["TemporalSafety", "AliasingXOR"]         │ │
│  └──────────────────────────────────────────────────────────────┘ │
│                                                                    │
└────────────────────────────────────────────────────────────────────┘
```

---

## Slide 12: So sánh với các sản phẩm tương tự

| Đặc điểm              | WClang     | Lox          | Monkey Lang         |
|------------------------|-------------|---------------|---------------------|
| Ngôn ngữ viết compiler | Rust ⚡     | Java/C        | Go                  |
| Type checker | Hindley-Milner (25+ types) | ❌ | ❌ |
| Borrow checker        | ✅ 4 lỗi   | ❌           | ❌                  |
| IR pipeline            | ✅ AST→IR+CFG | ❌           | ❌ Bytecode only    |
| Auto-fix engine        | ✅ 18+LLM  | ❌           | ❌                  |
| Built-in functions     | 150+ (AI/CV) | ~10 cơ bản    | ~5 cơ bản          |
| Computer Vision        | ✅ Native  | ❌           | ❌                  |
| Pattern matching       | ✅ Exhaus. | ❌           | ❌                  |
| EMSE Safety proof      | ✅ 3 axioms | ❌           | ❌                  |
| Multiple backends      | ✅ 3 (Int+JVM+C) | ❌           | ❌                  |
| IDE extension          | ✅ VS Code | ❌           | ❌                  |
| Số lượng tests         | Automated | ~30 tests     | ~20 tests          |

---

## Slide 13: WClang CLI Commands

| Lệnh | Chức năng |
|------|-----------|
| `wclang run <file.wc>` | Thực thi chương trình WClang |
| `wclang check <file.wc>` | Kiểm tra cú pháp & types |
| `wclang check <file.wc> --explain` | Chạy Borrow Checker + EMSE, sinh Safety Certificate |
| `wclang check <file.wc> --lsp` | Output JSON diagnostics cho LSP/IDE (WIP) |
| `wclang fix <file.wc>` | Rule-based auto-fix engine |
| `wclang fix --ai <file.wc>` | Auto-fix với LLM (Groq API) |
| `wclang lower <file.wc>` | Xuất IR dạng JSON (AST → IR → CFG) |
| `wclang compile-jvm <file.wc>` | Compile sang JVM bytecode |
| `wclang compile-c <file.wc>` | Compile sang C source code |
| `wclang list-backends` | Liệt kê các backend khả dụng |

---

## Slide 14: Standard Library - 150+ Built-in Functions

**📐 Tensor & AI Module:**
- tensor, tensor_zeros, tensor_ones, tensor_rand, tensor_randn, tensor_eye
- tensor_matmul, tensor_reshape, tensor_transpose, tensor_slice
- relu, sigmoid, tanh, softmax, gelu, silu, mish, leaky_relu, elu
- conv2d, max_pool2d, avg_pool2d, batch_norm2d, dropout
- Dense layers, SGD, Adam optimizers, autograd

**📷 CV Module (OpenCV-like):**
- img_read, img_write, img_resize, img_grayscale, img_threshold
- img_blur, img_flip, img_crop, img_rotate, img_draw_rect
- img_edge_detect, img_invert, img_brightness, img_contrast
- webcam_read, webcam_stream, webcam_list, webcam_save
- mjpeg_stream, detect_faces, template_match

**📊 Data Science Module:**
- csv_read, csv_write, df_filter, df_sort, df_group, df_describe
- json_parse, json_stringify, json_read, json_write
- math_sum, math_mean, math_std, math_min, math_max, math_sqrt
- fft, low_pass_filter, statistics functions

**🌐 Web & Networking Module:**
- http_get, http_post, http_put, http_delete, request
- websocket_accept, ws_recv, ws_send, ws_broadcast
- redis_connect, redis_set, redis_get, redis_hset, redis_lpush
- log_trace, log_debug, log_info, log_warn, log_error

**🚀 Async Runtime (Tokio):**
- async_sleep, async_timeout, async_race, async_all
- channel, async_create_channel, async_send, async_recv

**📐 Math Module:**
- abs, sqrt, pow, sin, cos, tan, floor, ceil, round
- log, exp, min, max, rand, randn, pi, e

---

## Slide 15: Roadmap - Hướng phát triển tương lai

**✅ Đã hoàn thành:**
- Lexer, Parser, AST - Frontend hoàn chỉnh
- Type Checker - Hindley-Milner inference
- Tree-walking Interpreter
- JVM Bytecode + C Code Generator
- Ownership/Borrowing checker
- EMSE Safety proof engine
- Auto-Fix Compiler (18 patterns + LLM)
- VS Code extension
- IR lowering với CFG blocks
- 150+ built-in functions
- Async Runtime (Tokio), Structured Logging
- WebSocket, Redis Client, Testing Framework
- CI/CD với GitHub Actions

**🔄 Đang phát triển (WIP):**
- LLVM JIT backend
- WASM backend
- Reactive UI runtime (Signal/Effect)

**📋 Roadmap tương lai:**
- IR optimization pipeline (constant folding, DCE)
- GPU acceleration (CUDA/ROCm)
- Package manager
- Full LSP (Language Server Protocol)

---

## Slide 16: Kết luận

```
┌────────────────────────────────────────────────────────────────────┐
│                                                                    │
│     WCLANG = Compiler Engineering + AI Integration                │
│                                                                    │
│     Write once. Run everywhere.                                   │
│     From tensors to servers.                                      │
│                                                                    │
└────────────────────────────────────────────────────────────────────┘
```

**Điểm nổi bật của WClang:**

✅ Compiler pipeline đầy đủ, 100% hand-written (7000+ dòng Rust)
✅ Hindley-Milner Type Checker (25+ WCType variants)
✅ Borrow checker phát hiện 4 loại lỗi bộ nhớ tại compile-time
✅ EMSE Proof Engine với 3 axioms và Safety Certificates
✅ Auto-Fix Engine kết hợp Rule-based + LLM - hybrid model độc đáo
✅ 150+ built-in functions native Rust - hiệu suất cao, zero dependency
✅ Multiple backends (Interpreter + JVM + C) - flexible compilation
✅ IR pipeline với CFG blocks - nền tảng cho future optimizer
✅ 127+ automated tests - đảm bảo chất lượng

**WClang là sự giao thoa hoàn hảo giữa:**
Trình biên dịch cổ điển + Trí tuệ Nhân tạo hiện đại

---

## Hướng dẫn chạy thuyết trình

### Chạy PowerPoint-style presentation:
```powershell
cd docs
.\presentation.ps1
```

### Chạy demo WClang:
```bash
wclang run examples/showcase_v3.wc
```

### GitHub Repository:
https://github.com/duckycreater/WCLANG
