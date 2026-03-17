<p align="center">
  <h1 align="center">🔥 WClang</h1>
  <p align="center"><strong>The Agentic Programming Language — Unifying Systems, AI, Vision, Web & Data Science</strong></p>
  <p align="center">
    <img src="https://img.shields.io/badge/version-v4.0-blue?style=flat-square" alt="Version">
    <img src="https://img.shields.io/badge/language-Rust-orange?style=flat-square" alt="Rust">
    <img src="https://img.shields.io/badge/license-MIT-green?style=flat-square" alt="License">
    <img src="https://img.shields.io/badge/platform-Windows-lightgrey?style=flat-square" alt="Platform">
  </p>
</p>

---

## 📖 Giới thiệu

**WClang** là một ngôn ngữ lập trình đa mô hình (multi-paradigm) thế hệ mới, được xây dựng hoàn toàn bằng **Rust**. WClang kết hợp sức mạnh của Systems Programming, Artificial Intelligence, Computer Vision, Web Development, Data Science, Functional Programming và Reactive UI vào **một ngôn ngữ duy nhất** — với hơn **40+ hàm built-in** chạy native mà **không cần bất kỳ dependency bên ngoài nào** (không Python, OpenCV, NumPy hay C++).

### ✨ Điểm nổi bật

- 🧠 **Agentic Compiler** — `wclang fix` sử dụng AI Agent tự động phân tích và sửa lỗi code
- 🔒 **Memory Safety** — Hệ thống Ownership/Borrowing và EMSE (Explainable Memory Safety Engine)
- 🚀 **Zero-Dependency** — Toàn bộ 40+ built-in functions chạy native trên Rust runtime
- 🌐 **Built-in Web Server** — Khai báo HTTP routes trực tiếp trong ngôn ngữ, không cần framework
- 📷 **Native Computer Vision** — Đọc, xử lý ảnh, truy cập webcam, streaming MJPEG — tất cả built-in
- 📊 **Data Science** — CSV/DataFrame/JSON xử lý kiểu pandas, numpy-like math

---

## 🏗️ Kiến trúc Compiler

```
┌─────────────────────────────────────────────────────────────┐
│                    WClang Compiler Pipeline                  │
├──────────┬──────────┬──────────┬──────────┬─────────────────┤
│ Frontend │  Midend  │ Backend  │ Runtime  │     Tools       │
│          │          │          │          │                 │
│ • Lexer  │ • CFG    │ • Inter- │ • Memory │ • AI Agent      │
│ • Parser │ • Optim. │   preter │ • Values │ • EMSE Engine   │
│ • AST    │          │ • Codegen│ • Stdlib │ • Proof Engine  │
│          │          │          │ • CV Ops │                 │
└──────────┴──────────┴──────────┴──────────┴─────────────────┘
```

---

## ⚡ Cài đặt

### Yêu cầu

- [Rust](https://rustup.rs/) (edition 2021+)
- Windows OS (do native webcam sử dụng MSMF backend)

### Build từ source

```bash
# Clone repository
git clone https://github.com/duckycreater/WCLANG.git
cd WClang

# Build compiler
cargo build --release

# Binary sẽ nằm ở: target/release/wclang.exe
```

### VS Code Extension

WClang đi kèm extension cho VS Code hỗ trợ syntax highlighting:

```bash
# Cài đặt file .vsix đã build sẵn
code --install-extension wc-language-0.0.1.vsix
```

---

## 🚀 Sử dụng

### CLI Commands

```bash
# Kiểm tra cú pháp & types
wclang check <file.wc>

# Kiểm tra với Memory Safety Engine (EMSE)
wclang check <file.wc> --explain

# Output JSON diagnostics cho LSP
wclang check <file.wc> --lsp

# AI Agent tự động sửa lỗi
wclang fix <file.wc>

# Chạy chương trình
wclang run <file.wc>
```

---

## 📚 Bảy Trụ cột (Seven Pillars)

### 1. 🖥️ Systems Programming

Ownership, borrowing và unsafe blocks cho lập trình hệ thống:

```wc
func demonstrate_ownership() {
    var data = [1, 2, 3, 4, 5];

    let borrowed = &data;           // Immutable borrow
    let mutable_ref = &mut data;    // Mutable borrow
    let moved_data = move(data);    // Explicit move

    defer {
        print("Cleanup executed automatically");  // RAII
    }

    drop(moved_data);  // Explicit drop
}

unsafe func raw_access(ptr: *mut int, offset: int) -> int {
    return *(ptr + offset);
}
```

### 2. 🧠 Artificial Intelligence

First-class tensors và matrix operations:

```wc
func neural_network_forward(x: tensor) -> tensor {
    let W1 = tensor randn(784, 256);
    let W2 = tensor randn(256, 10);

    // Matrix multiplication + pipe operator
    let h = x @ W1 |> relu;
    let out = h @ W2 |> softmax;

    return out;
}
```

### 3. 📷 Computer Vision

Xử lý ảnh và webcam hoàn toàn native:

```wc
func main() {
    // Đọc và xử lý ảnh
    let img = img_read("photo.jpg");
    let gray = img_grayscale(img);
    let edges = conv2d(gray, [[-1,-1,-1],[-1,8,-1],[-1,-1,-1]]);
    img_write(edges, "edges.png");

    // Webcam capture
    let frame = webcam_read(0);
    img_write(frame, "snapshot.png");

    // MJPEG live streaming
    webcam_stream(0, 8080);  // Stream tại http://127.0.0.1:8080
}
```

### 4. 🌐 Web Server DSL

Khai báo HTTP routes trực tiếp — không cần framework:

```wc
server {
    route "GET" "/health" {
        return "OK";
    }

    route "POST" "/predict" {
        let input = tensor [[1.0, 2.0]];
        return "prediction_done";
    }
}
```

### 5. 📊 Data Science

Xử lý CSV/DataFrame kiểu pandas:

```wc
func main() {
    let data = csv_read("dataset.csv");

    let filtered = df_filter(data, "age", ">", 25);
    let sorted = df_sort(filtered, "salary", false);
    let stats = df_describe(data);

    print(df_head(sorted, 5));
    csv_write(sorted, "output.csv");
}
```

### 6. 🔄 Functional Data Flow

Pipe operator, closures và pattern matching:

```wc
// Pipe operator
let result = 5 |> double |> add_ten |> format_result;

// Pattern matching
func classify(score: int) -> string {
    let grade = match score {
        90 => "A — Excellent",
        80 => "B — Good",
        70 => "C — Average",
        _  => "F — Needs improvement",
    };
    return grade;
}

// Exhaustive enum matching
enum Message {
    Quit,
    Move { x: int, y: int },
    Write(string),
    ChangeColor(int, int, int)
}
```

### 7. ⚛️ Reactive UI

React-like components với signals & effects:

```wc
signal count = 0;

effect {
    print("Count changed to: " + count);
}

component Counter(initial: int) {
    signal count = initial;

    return html {
        <div className="counter">
            <h1>Count: {count}</h1>
            <Button label="+" onClick={() => count += 1} />
        </div>
    };
}
```

---

## 📦 Standard Library (40+ Built-in Functions)

Tất cả chạy native trên Rust runtime — zero external dependencies.

| Module | Hàm | Mô tả |
|--------|-----|--------|
| 📐 **Math** | `math_sum`, `math_mean`, `math_std`, `math_min`, `math_max` | Thống kê cơ bản |
| | `math_sqrt`, `math_pow`, `math_abs`, `math_log` | Toán học |
| | `math_sin`, `math_cos`, `math_tan` | Lượng giác |
| | `math_linspace`, `math_random`, `math_pi`, `math_e` | Tiện ích |
| 📋 **JSON** | `json_parse`, `json_stringify`, `json_read`, `json_write` | Xử lý JSON |
| 📊 **DataFrame** | `csv_read`, `csv_write`, `df_filter`, `df_sort` | Pandas-like |
| | `df_group`, `df_select`, `df_describe`, `df_head` | Phân tích dữ liệu |
| 🖼️ **CV** | `img_read`, `img_write`, `conv2d`, `img_resize` | Xử lý ảnh |
| | `img_grayscale`, `img_blur`, `img_threshold` | Filters |
| | `img_flip`, `img_crop`, `img_rotate`, `img_draw_rect` | Transforms |
| | `webcam_read`, `webcam_stream` | Device I/O |
| 🌐 **HTTP** | `http_get`, `http_post`, `http_download` | HTTP client |
| 🔧 **Core** | `print`, `input`, `len`, `typeof`, `range` | Cơ bản |
| | `to_int`, `to_float`, `to_string`, `push`, `pop` | Chuyển đổi |

---

## 🧪 Tính năng nâng cao

### 🔒 Memory Safety — EMSE

**Explainable Memory Safety Engine** kiểm tra ownership/borrowing và sinh chứng nhận an toàn:

```bash
$ wclang check test.wc --explain
✅ Safety Certificate GRANTED for function: main
Rules verified: ["TemporalSafety", "AliasingXOR"]
```

### 🤖 Agentic Compiler — `wclang fix`

AI Agent tự động phân tích context, xác định lỗi và đề xuất sửa:

```bash
$ wclang fix broken_code.wc
🤖 Agent: Analyzing error at line 5, column 12...
💡 Suggestion: Replace "==" with "=" for assignment
✅ Fix applied successfully!
```

### ⚡ Performance Attributes

```wc
@inline                                    // Inline hàm
func fast_add(a: int, b: int) -> int { return a + b; }

@noalloc                                   // Không phân bổ heap
func stack_only(x: int) -> int { return x * 2; }

@pure                                      // Không side effects
func formula(x: float) -> float { return x * x + 1.0; }

const SIZE = comptime { 1024 * 64 };       // Compile-time eval
```

### 🛡️ Security — Sandbox & Capabilities

```wc
capability fs, net;

func secure_operation() {
    sandbox {
        let data = fs.read_file("config.json");
        net.send("https://api.example.com", data);
    }
}
```

---

## 📂 Cấu trúc dự án

```
WClang/
├── src/
│   ├── bin/wc.rs          # CLI entry point
│   ├── frontend/          # Lexer, Parser, AST
│   ├── midend/            # Optimization passes
│   ├── backend/           # Interpreter & Codegen
│   ├── runtime/           # Memory, Values, Stdlib
│   ├── ownership/         # Borrow checker
│   ├── safety/            # EMSE Proof Engine
│   ├── explain/           # Error explanation engine
│   ├── tools/             # AI Agent assistant
│   ├── cfg/               # Control Flow Graph
│   ├── codegen/           # Code generation
│   └── ide/               # IDE/LSP support
├── examples/              # Showcase & demo files (.wc)
├── tests/                 # Test suite
├── docs/                  # Specification & architecture docs
├── ide/vscode-wc/         # VS Code extension source
├── Cargo.toml             # Rust project config
└── README.md
```

---

## 🎯 Ví dụ nhanh

### Hello World

```wc
func main() {
    print("Hello, WClang!");
}
```

### OOP — Neural Layer

```wc
class NeuralLayer {
    var weights: tensor;
    var name: string;

    func init(layer_name: string) {
        this.name = layer_name;
        this.weights = tensor [[0.5, -0.3, 0.8], [0.2, 0.7, -0.1]];
    }

    func forward(input: tensor) -> tensor {
        return (input @ this.weights);
    }
}

func main() {
    let layer = NeuralLayer("encoder");
    print(layer.forward(tensor [[1.0, 2.0]]));
}
```

### Chạy ví dụ

```bash
wclang run examples/showcase_v3.wc
wclang run examples/ultimate_showcase.wc
wclang run examples/cv_demo.wc
wclang run examples/df_demo.wc
```

---

## 📜 Changelog

Xem chi tiết tại [docs/CHANGELOG.md](docs/CHANGELOG.md).

### v4.0 — The Agentic Language
- Native Computer Vision & Webcam (MJPEG streaming)
- 40+ built-in functions (Math, JSON, CSV, CV, HTTP)
- Agentic compiler (`wclang fix`)
- EMSE — Explainable Memory Safety Engine

### v2.0
- Immutability enforcement (`let` vs `var`)
- Exhaustive `match` checking
- Dead code elimination
- Standard library expansion (`fs`, `net`, `io`)

---

## 🗺️ Roadmap

- [x] Lexer, Parser, AST — Frontend hoàn chỉnh
- [x] Interpreter — Native execution engine
- [x] Ownership/Borrowing checker
- [x] EMSE — Safety proof engine
- [x] 40+ built-in functions
- [x] AI Agentic compiler
- [x] VS Code extension
- [ ] LLVM backend — AOT compilation
- [ ] GPU acceleration (CUDA/ROCm)
- [ ] `std::nn` — Neural network layers
- [ ] Distributed training support
- [ ] Package manager

---

## 👤 Tác giả

**Nguyen Minh Duc** — *Creator & Lead Developer*

---

## 📄 License

Dự án này được phân phối dưới giấy phép **MIT**. Xem file [LICENSE](LICENSE) để biết thêm chi tiết.

---

<p align="center">
  <strong>WClang</strong> — Write once. Run everywhere. From tensors to servers.
</p>
