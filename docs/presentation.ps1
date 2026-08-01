# ============================================================================
# SCRIPT THUYẾT TRÌNH WCLANG
# Ngôn ngữ lập trình đa mô hình thế hệ mới
# ============================================================================

# Cấu hình
$project_name = "WClang"
$version = "v4.0"
$author = "Nguyễn Minh Đức"

# Màu sắc cho console
function Write-SlideHeader {
    param([string]$title)
    Clear-Host
    Write-Host ""
    Write-Host "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━" -ForegroundColor Cyan
    Write-Host "  $title" -ForegroundColor White -NoNewline
    Write-Host ""
    Write-Host "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━" -ForegroundColor Cyan
    Write-Host ""
}

function Write-SlideFooter {
    Write-Host ""
    Write-Host "────────────────────────────────────────────────────────────────────────" -ForegroundColor DarkGray
    Write-Host "  $project_name $version | Tác giả: $author" -ForegroundColor DarkGray
}

# ============================================================================
# SLIDE 1: TIÊU ĐỀ
# ============================================================================
function Show-Slide1-Title {
    Write-SlideHeader ""
    Write-Host ""
    Write-Host "       ██╗   ██╗ ██████╗ ██╗  ██╗███████╗██╗     ██╗      █████╗ ███████╗████████╗" -ForegroundColor Red
    Write-Host "       ██║   ██║██╔═══██╗╚██╗██╔╝██╔════╝██║     ██║     ██╔══██╗██╔════╝╚══██╔══╝" -ForegroundColor Yellow
    Write-Host "       ██║   ██║██║   ██║ ╚███╔╝ █████╗  ██║     ██║     ███████║███████╗   ██║   " -ForegroundColor Green
    Write-Host "       ╚██╗ ██╔╝██║   ██║ ██╔██╗ ██╔══╝  ██║     ██║     ██╔══██║╚════██║   ██║   " -ForegroundColor Blue
    Write-Host "        ╚████╔╝ ╚██████╔╝██╔╝ ██╗███████╗███████╗███████╗██║  ██║███████║   ██║   " -ForegroundColor Magenta
    Write-Host "         ╚═══╝   ╚═════╝ ╚═╝  ╚═╝╚══════╝╚══════╝╚══════╝╚═╝  ╚═╝╚══════╝   ╚═╝   " -ForegroundColor Cyan
    Write-Host ""
    Write-Host "                         A Multi-Paradigm Programming Language" -ForegroundColor White
    Write-Host ""
    Write-Host "              Unifying Systems, Vision, Web & Data Science" -ForegroundColor Gray
    Write-Host ""
    Write-Host ""
    Write-Host "                         ███████╗██╗  ██╗ █████╗ ██████╗  ██████╗ ██╗    ██╗" -ForegroundColor White
    Write-Host "                         ██╔════╝██║  ██║██╔══██╗██╔══██╗██╔═══██╗██║    ██║" -ForegroundColor White
    Write-Host "                         ███████╗███████║███████║██║  ██║██║   ██║██║ █╗ ██║" -ForegroundColor White
    Write-Host "                         ╚════██║██╔══██║██╔══██║██║  ██║██║   ██║██║███╗██║" -ForegroundColor White
    Write-Host "                         ███████║██║  ██║██║  ██║██████╔╝╚██████╔╝╚███╔███╔╝" -ForegroundColor White
    Write-Host "                         ╚══════╝╚═╝  ╚═╝╚═╝  ╚═╝╚═════╝  ╚═════╝  ╚══╝╚══╝ " -ForegroundColor White
    Write-Host ""
    Write-Host ""
    Write-Host "                              100% Rust • 40+ Built-in Functions" -ForegroundColor Yellow
    Write-Host "                         Memory Safety • Auto-Fix Compiler • Native CV" -ForegroundColor Yellow
    Write-Host ""
    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 2: GIỚI THIỆU
# ============================================================================
function Show-Slide2-Introduction {
    Write-SlideHeader "SLIDE 2: GIỚI THIỆU WCLANG"

    Write-Host "  📌 WClang là gì?" -ForegroundColor Green
    Write-Host ""
    Write-Host "  WClang là một ngôn ngữ lập trình ĐA MÔ HÌNH (multi-paradigm)" -ForegroundColor White
    Write-Host "  thế hệ mới, được xây dựng hoàn toàn bằng ngôn ngữ RUST." -ForegroundColor White
    Write-Host ""
    Write-Host "  ┌─────────────────────────────────────────────────────────────────┐" -ForegroundColor Cyan
    Write-Host "  │  WClang kết hợp 7 lĩnh vực trong MỘT NGÔN NGỮ DUY NHẤT:       │" -ForegroundColor Cyan
    Write-Host "  │                                                                 │" -ForegroundColor Cyan
    Write-Host "  │    🖥️ Systems Programming    🧠 Tensor Math & AI               │" -ForegroundColor Cyan
    Write-Host "  │    📷 Computer Vision        🌐 Web Server DSL                 │" -ForegroundColor Cyan
    Write-Host "  │    📊 Data Science           🔄 Functional Programming         │" -ForegroundColor Cyan
    Write-Host "  │    ⚛️ Reactive UI                                              │" -ForegroundColor Cyan
    Write-Host "  └─────────────────────────────────────────────────────────────────┘" -ForegroundColor Cyan
    Write-Host ""
    Write-Host "  🎯 Bài toán WClang giải quyết:" -ForegroundColor Yellow
    Write-Host ""
    Write-Host "  'Làm sao để một nhà phát triển có thể xử lý Systems Programming," -ForegroundColor Gray
    Write-Host "   Computer Vision, Web Server và Data Science trong cùng một" -ForegroundColor Gray
    Write-Host "   ngôn ngữ, với an toàn bộ nhớ được đảm bảo ở mức compiler?'" -ForegroundColor Gray
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 3: KIẾN TRÚC COMPILER
# ============================================================================
function Show-Slide3-Architecture {
    Write-SlideHeader "SLIDE 3: KIẾN TRÚC COMPILER PIPELINE"

    Write-Host "  WClang triển khai compiler pipeline đầy đủ gồm 5 giai đoạn:" -ForegroundColor White
    Write-Host ""

    Write-Host "  ┌──────────────────────────────────────────────────────────────────────┐" -ForegroundColor Cyan
    Write-Host "  │                     WCLANG COMPILER PIPELINE                            │" -ForegroundColor Cyan
    Write-Host "  ├────────────┬───────────┬────────────┬────────────┬─────────────────────┤" -ForegroundColor Cyan
    Write-Host "  │  FRONTEND  │  MIDEND   │  BACKEND   │  RUNTIME   │       TOOLS         │" -ForegroundColor Cyan
    Write-Host "  ├────────────┼───────────┼────────────┼────────────┼─────────────────────┤" -ForegroundColor Cyan
    Write-Host "  │            │           │            │            │                     │" -ForegroundColor White
    Write-Host "  │  Lexer     │  IR       │  Tree-     │  Memory    │  Rule-based         │" -ForegroundColor White
    Write-Host "  │  (580 dòng)│  Lowering │  walking   │  Manager   │  Fix Engine         │" -ForegroundColor White
    Write-Host "  │            │  (723 dòng)│  Interp.  │            │  (18 patterns)      │" -ForegroundColor White
    Write-Host "  │  Parser    │           │  (1131 dòng)│  Values   │                     │" -ForegroundColor White
    Write-Host "  │  (1245 dòng)│  Borrow  │            │            │  EMSE Engine        │" -ForegroundColor White
    Write-Host "  │            │  Checker  │            │  40+       │  (Safety Proof)     │" -ForegroundColor White
    Write-Host "  │  AST       │  (711 dòng)│           │  Built-ins │                     │" -ForegroundColor White
    Write-Host "  │  (200 dòng)│           │            │  (406 dòng)│                     │" -ForegroundColor White
    Write-Host "  │            │  CFG      │            │            │                     │" -ForegroundColor White
    Write-Host "  │            │  (137 dòng)│            │            │                     │" -ForegroundColor White
    Write-Host "  └────────────┴───────────┴────────────┴────────────┴─────────────────────┘" -ForegroundColor Cyan
    Write-Host ""

    Write-Host "  📊 Thống kê Codebase:" -ForegroundColor Yellow
    Write-Host "     • Tổng: 7,783 dòng Rust (48 files)" -ForegroundColor Gray
    Write-Host "     • Tests: 127 automated tests" -ForegroundColor Gray
    Write-Host "     • 100% hand-written (không dùng LLVM/ANTLR)" -ForegroundColor Gray
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 4: 5 GIAI ĐOẠN CHI TIẾT
# ============================================================================
function Show-Slide4-Stages {
    Write-SlideHeader "SLIDE 4: 5 GIAI ĐOẠN COMPILER"

    Write-Host "  GIAI ĐOẠN 1: LEXICAL ANALYSIS (Lexer)" -ForegroundColor Green
    Write-Host "  └── Chuyển đổi mã nguồn → tokens" -ForegroundColor Gray
    Write-Host "  └── Hỗ trợ: 60+ keywords, operators, string literals, số, comments" -ForegroundColor Gray
    Write-Host ""

    Write-Host "  GIAI ĐOẠN 2: SYNTACTIC ANALYSIS (Parser)" -ForegroundColor Green
    Write-Host "  └── Recursive descent parser + Precedence climbing" -ForegroundColor Gray
    Write-Host "  └── 10 mức ưu tiên toán tử" -ForegroundColor Gray
    Write-Host "  └── Modules: declarations.rs (420 dòng), statements.rs (150 dòng), expressions.rs (492 dòng)" -ForegroundColor Gray
    Write-Host ""

    Write-Host "  GIAI ĐOẠN 3: SEMANTIC ANALYSIS (Borrow Checker)" -ForegroundColor Green
    Write-Host "  └── Phát hiện 4 loại lỗi bộ nhớ:" -ForegroundColor Gray
    Write-Host "      • Use-After-Move" -ForegroundColor Red
    Write-Host "      • Conflicting Borrow" -ForegroundColor Red
    Write-Host "      • Move-While-Borrowed" -ForegroundColor Red
    Write-Host "      • Double Mutable Borrow" -ForegroundColor Red
    Write-Host ""

    Write-Host "  GIAI ĐOẠN 4: IR LOWERING" -ForegroundColor Green
    Write-Host "  └── AST → WC-IR (SSA-style Intermediate Representation)" -ForegroundColor Gray
    Write-Host "  └── Control flow → CFG basic blocks" -ForegroundColor Gray
    Write-Host ""

    Write-Host "  GIAI ĐOẠN 5: EXECUTION (Tree-walking Interpreter)" -ForegroundColor Green
    Write-Host "  └── Thực thi trực tiếp trên AST" -ForegroundColor Gray
    Write-Host "  └── 40+ built-in functions native Rust" -ForegroundColor Gray
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 5: TÍNH NĂNG NỔI BẬT - BẢY TRỤ CỘT
# ============================================================================
function Show-Slide5-SevenPillars {
    Write-SlideHeader "SLIDE 5: BẢY TRỤ CỘT CỦA WCLANG"

    Write-Host "  ┌────────────────────────────────────────────────────────────────────┐" -ForegroundColor Cyan
    Write-Host "  │              7 PILLARS - SIGNATURE FEATURES                       │" -ForegroundColor Cyan
    Write-Host "  ├────────────────────────────────────────────────────────────────────┤" -ForegroundColor Cyan
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │  1. 🖥️  SYSTEMS PROGRAMMING                                      │" -ForegroundColor White
    Write-Host "  │     Ownership, Borrowing, Unsafe blocks, RAII                     │" -ForegroundColor Gray
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │  2. 🧠  TENSOR MATH & AI                                         │" -ForegroundColor White
    Write-Host "  │     First-class tensors, matrix multiply (@), neural networks    │" -ForegroundColor Gray
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │  3. 📷  COMPUTER VISION                                          │" -ForegroundColor White
    Write-Host "  │     Native image processing, webcam, MJPEG streaming            │" -ForegroundColor Gray
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │  4. 🌐  WEB SERVER DSL                                          │" -ForegroundColor White
    Write-Host "  │     Declare HTTP routes directly in language                      │" -ForegroundColor Gray
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │  5. 📊  DATA SCIENCE                                            │" -ForegroundColor White
    Write-Host "  │     CSV/DataFrame kiểu pandas, JSON, statistics                 │" -ForegroundColor Gray
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │  6. 🔄  FUNCTIONAL PROGRAMMING                                  │" -ForegroundColor White
    Write-Host "  │     Pipe operator (|>), closures, pattern matching               │" -ForegroundColor Gray
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │  7. ⚛️  REACTIVE UI [WIP]                                       │" -ForegroundColor White
    Write-Host "  │     Signals, Effects, Components với HTML DSL                    │" -ForegroundColor Gray
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  └────────────────────────────────────────────────────────────────────┘" -ForegroundColor Cyan
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 6: DEMO CODE - HELLO WORLD & OOP
# ============================================================================
function Show-Slide6-DemoCode1 {
    Write-SlideHeader "SLIDE 6: DEMO CODE - OOP & NEURAL NETWORK"

    Write-Host "  📝 Ví dụ 1: Neural Network Layer (OOP)" -ForegroundColor Yellow
    Write-Host ""
    Write-Host '  ┌─────────────────────────────────────────────────────────────────┐' -ForegroundColor Cyan
    Write-Host '  │ class NeuralLayer {                                              │' -ForegroundColor White
    Write-Host '  │     var weights: tensor;                                        │' -ForegroundColor White
    Write-Host '  │     var name: string;                                           │' -ForegroundColor White
    Write-Host '  │                                                                 │' -ForegroundColor White
    Write-Host '  │     fn init(layer_name: string) {                               │' -ForegroundColor White
    Write-Host '  │         this.name = layer_name;                                 │' -ForegroundColor White
    Write-Host '  │         this.weights = tensor [[0.5, -0.3, 0.8],                │' -ForegroundColor White
    Write-Host '  │                              [0.2, 0.7, -0.1]];                 │' -ForegroundColor White
    Write-Host '  │     }                                                            │' -ForegroundColor White
    Write-Host '  │                                                                 │' -ForegroundColor White
    Write-Host '  │     fn forward(input: tensor) -> tensor {                      │' -ForegroundColor White
    Write-Host '  │         return (input @ this.weights);  // Matrix multiply     │' -ForegroundColor White
    Write-Host '  │     }                                                            │' -ForegroundColor White
    Write-Host '  │ }                                                                │' -ForegroundColor White
    Write-Host '  │                                                                 │' -ForegroundColor White
    Write-Host '  │ fn main() {                                                     │' -ForegroundColor White
    Write-Host '  │     let layer = NeuralLayer("encoder");                        │' -ForegroundColor White
    Write-Host '  │     println(layer.forward(tensor [[1.0, 2.0]]));                │' -ForegroundColor White
    Write-Host '  │ }                                                                │' -ForegroundColor White
    Write-Host '  └─────────────────────────────────────────────────────────────────┘' -ForegroundColor Cyan
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 7: DEMO CODE - COMPUTER VISION
# ============================================================================
function Show-Slide7-DemoCode2 {
    Write-SlideHeader "SLIDE 7: DEMO CODE - COMPUTER VISION"

    Write-Host "  📷 Ví dụ: Xử lý ảnh và Webcam" -ForegroundColor Yellow
    Write-Host ""
    Write-Host '  ┌─────────────────────────────────────────────────────────────────┐' -ForegroundColor Cyan
    Write-Host '  │ fn main() {                                                     │' -ForegroundColor White
    Write-Host '  │     // Đọc và xử lý ảnh                                        │' -ForegroundColor Gray
    Write-Host '  │     let img = img_read("photo.jpg");                           │' -ForegroundColor White
    Write-Host '  │     let gray = img_grayscale(img);                             │' -ForegroundColor White
    Write-Host '  │     let edges = conv2d(gray, [[-1,-1,-1],                      │' -ForegroundColor White
    Write-Host '  │                                   [-1,8,-1],                   │' -ForegroundColor White
    Write-Host '  │                                   [-1,-1,-1]]);                 │' -ForegroundColor White
    Write-Host '  │     img_write(edges, "edges.png");                              │' -ForegroundColor White
    Write-Host '  │                                                                 │' -ForegroundColor White
    Write-Host '  │     // Webcam capture & streaming                              │' -ForegroundColor Gray
    Write-Host '  │     let frame = webcam_read(0);                                │' -ForegroundColor White
    Write-Host '  │     img_write(frame, "snapshot.png");                          │' -ForegroundColor White
    Write-Host '  │     webcam_stream(0, 8080);  // MJPEG HTTP stream @30 FPS      │' -ForegroundColor White
    Write-Host '  │ }                                                                │' -ForegroundColor White
    Write-Host '  └─────────────────────────────────────────────────────────────────┘' -ForegroundColor Cyan
    Write-Host ""
    Write-Host "  🎯 CV Functions: img_read, img_write, conv2d, img_resize," -ForegroundColor Green
    Write-Host "     img_grayscale, img_threshold, img_blur, img_flip, webcam_read, webcam_stream" -ForegroundColor Green
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 8: DEMO CODE - DATA SCIENCE & FUNCTIONAL
# ============================================================================
function Show-Slide8-DemoCode3 {
    Write-SlideHeader "SLIDE 8: DEMO CODE - DATA SCIENCE & FUNCTIONAL"

    Write-Host "  📊 Ví dụ: Xử lý Data với Pipe Operator" -ForegroundColor Yellow
    Write-Host ""
    Write-Host '  ┌─────────────────────────────────────────────────────────────────┐' -ForegroundColor Cyan
    Write-Host '  │ // Pipe operator - Functional data flow                         │' -ForegroundColor Gray
    Write-Host '  │ let result = 5 |> double |> add_ten |> format_result;        │' -ForegroundColor White
    Write-Host '  │                                                                 │' -ForegroundColor White
    Write-Host '  │ // Lambda expressions                                          │' -ForegroundColor Gray
    Write-Host '  │ let add = (a, b) => a + b;                                    │' -ForegroundColor White
    Write-Host '  │ let square = (x) => x * x;                                    │' -ForegroundColor White
    Write-Host '  │                                                                 │' -ForegroundColor White
    Write-Host '  │ // Pattern matching - Exhaustive enum match                  │' -ForegroundColor Gray
    Write-Host '  │ let grade = match score {                                     │' -ForegroundColor White
    Write-Host '  │     90 => "A — Excellent",                                    │' -ForegroundColor White
    Write-Host '  │     80 => "B — Good",                                        │' -ForegroundColor White
    Write-Host '  │     70 => "C — Average",                                      │' -ForegroundColor White
    Write-Host '  │     _  => "F — Needs improvement",                            │' -ForegroundColor White
    Write-Host '  │ };                                                             │' -ForegroundColor White
    Write-Host '  │                                                                 │' -ForegroundColor White
    Write-Host '  │ // CSV/DataFrame - Pandas-like                               │' -ForegroundColor Gray
    Write-Host '  │ let data = csv_read("dataset.csv");                           │' -ForegroundColor White
    Write-Host '  │ let filtered = df_filter(data, "age", ">", 25);              │' -ForegroundColor White
    Write-Host '  │ let sorted = df_sort(filtered, "salary", false);             │' -ForegroundColor White
    Write-Host '  └─────────────────────────────────────────────────────────────────┘' -ForegroundColor Cyan
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 9: AUTO-FIX COMPILER
# ============================================================================
function Show-Slide9-AutoFix {
    Write-SlideHeader "SLIDE 9: AUTO-FIX COMPILER - ĐIỂM ĐỘC ĐÁO"

    Write-Host "  🔧 WClang Fix: Rule-based + LLM Hybrid Auto-Fixer" -ForegroundColor Yellow
    Write-Host ""
    Write-Host "  ┌────────────────────────────────────────────────────────────────────┐" -ForegroundColor Cyan
    Write-Host "  │                     AUTO-FIX ENGINE                                  │" -ForegroundColor Cyan
    Write-Host "  ├────────────────────────────────────────────────────────────────────┤" -ForegroundColor Cyan
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │   ┌─────────────────┐      ┌─────────────────┐                    │" -ForegroundColor White
    Write-Host "  │   │   OFFLINE       │      │    ONLINE       │                    │" -ForegroundColor White
    Write-Host "  │   │   (Rule-based)  │ ───► │    (LLM API)    │                    │" -ForegroundColor White
    Write-Host "  │   │   18 patterns   │      │   Groq/Llama-3  │                    │" -ForegroundColor White
    Write-Host "  │   └─────────────────┘      └─────────────────┘                    │" -ForegroundColor White
    Write-Host "  │          │                         │                              │" -ForegroundColor White
    Write-Host "  │          └──────────┬────────────────┘                              │" -ForegroundColor White
    Write-Host "  │                       │                                             │" -ForegroundColor White
    Write-Host "  │              ┌───────▼───────┐                                    │" -ForegroundColor White
    Write-Host "  │              │  Auto-Fallback │                                    │" -ForegroundColor White
    Write-Host "  │              │  (khi mất mạng)│                                    │" -ForegroundColor White
    Write-Host "  │              └───────────────┘                                    │" -ForegroundColor White
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │   ✅ Không cần internet vẫn sửa được lỗi cú pháp phổ biến        │" -ForegroundColor Green
    Write-Host "  │   ✅ Khi có mạng: LLM phân tích lỗi logic phức tạp                │" -ForegroundColor Green
    Write-Host "  │   ✅ Độ ổn định tuyệt đối - Network Fault Tolerance              │" -ForegroundColor Green
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  └────────────────────────────────────────────────────────────────────┘" -ForegroundColor Cyan
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 10: MEMORY SAFETY - EMSE
# ============================================================================
function Show-Slide10-MemorySafety {
    Write-SlideHeader "SLIDE 10: MEMORY SAFETY - EMSE ENGINE"

    Write-Host "  🔒 EMSE: Explainable Memory Safety Engine" -ForegroundColor Yellow
    Write-Host ""
    Write-Host "  WClang kiểm tra ownership/borrowing và sinh Safety Certificate:" -ForegroundColor White
    Write-Host ""

    Write-Host "  ┌────────────────────────────────────────────────────────────────────┐" -ForegroundColor Cyan
    Write-Host "  │                      SAFETY PROOF ENGINE                            │" -ForegroundColor Cyan
    Write-Host "  ├────────────────────────────────────────────────────────────────────┤" -ForegroundColor Cyan
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │  AXIOM-1: EXCLUSIVITY                                             │" -ForegroundColor Yellow
    Write-Host "  │  └── Không đồng thời shared + mutable borrow                      │" -ForegroundColor Gray
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │  AXIOM-2: MOVE SEMANTICS                                         │" -ForegroundColor Yellow
    Write-Host "  │  └── Không dùng sau khi move                                     │" -ForegroundColor Gray
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │  AXIOM-3: LIFETIME BOUNDS                                        │" -ForegroundColor Yellow
    Write-Host "  │  └── Borrow không sống lâu hơn owner                              │" -ForegroundColor Gray
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │  ┌──────────────────────────────────────────────────────────────┐ │" -ForegroundColor White
    Write-Host "  │  │  $ wclang check test.wc --explain                            │ │" -ForegroundColor White
    Write-Host "  │  │  ✅ Safety Certificate GRANTED for function: main            │ │" -ForegroundColor Green
    Write-Host "  │  │  Rules verified: [\"TemporalSafety\", \"AliasingXOR\"]         │ │" -ForegroundColor Green
    Write-Host "  │  └──────────────────────────────────────────────────────────────┘ │" -ForegroundColor White
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  └────────────────────────────────────────────────────────────────────┘" -ForegroundColor Cyan
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 11: SO SÁNH VỚI CÁC NGÔN NGỮ KHÁC
# ============================================================================
function Show-Slide11-Comparison {
    Write-SlideHeader "SLIDE 11: SO SÁNH WCLANG VỚI CÁC SẢN PHẨM TƯƠNG TỰ"

    Write-Host "  ┌─────────────────────────────────────────────────────────────────────────────┐" -ForegroundColor Cyan
    Write-Host "  │ Đặc điểm              │ WClang     │ Lox          │ Monkey Lang         │" -ForegroundColor Cyan
    Write-Host "  ├─────────────────────────────────────────────────────────────────────────────┤" -ForegroundColor Cyan
    Write-Host "  │ Ngôn ngữ viết compiler│ Rust ⚡    │ Java/C       │ Go                  │" -ForegroundColor White
    Write-Host "  │ Borrow checker        │ ✅ 4 lỗi   │ ❌           │ ❌                  │" -ForegroundColor White
    Write-Host "  │ IR pipeline          │ ✅ AST→IR  │ ❌           │ ❌ Bytecode only    │" -ForegroundColor White
    Write-Host "  │ Auto-fix engine       │ ✅ 18+LLM  │ ❌           │ ❌                  │" -ForegroundColor White
    Write-Host "  │ Built-in functions    │ 40+ (CV)   │ ~10 cơ bản   │ ~5 cơ bản          │" -ForegroundColor White
    Write-Host "  │ Computer Vision       │ ✅ Native  │ ❌           │ ❌                  │" -ForegroundColor White
    Write-Host "  │ Pattern matching      │ ✅ Exhaus. │ ❌           │ ❌                  │" -ForegroundColor White
    Write-Host "  │ Safety certificates   │ ✅ EMSE    │ ❌           │ ❌                  │" -ForegroundColor White
    Write-Host "  │ IDE extension         │ ✅ VS Code │ ❌           │ ❌                  │" -ForegroundColor White
    Write-Host "  │ Số lượng tests        │ Automated  │ ~30 tests    │ ~20 tests          │" -ForegroundColor White
    Write-Host "  └─────────────────────────────────────────────────────────────────────────────┘" -ForegroundColor Cyan
    Write-Host ""

    Write-Host "  💡 WClang vượt trội ở Memory Safety, IR Pipeline và AI Auto-Fix!" -ForegroundColor Yellow
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 12: CLI COMMANDS
# ============================================================================
function Show-Slide12-CLI {
    Write-SlideHeader "SLIDE 12: WCLANG CLI COMMANDS"

    Write-Host "  Các lệnh CLI của WClang:" -ForegroundColor Yellow
    Write-Host ""

    Write-Host "  ┌────────────────────────────────────────────────────────────────────┐" -ForegroundColor Cyan
    Write-Host "  │  wclang check <file.wc>                                            │" -ForegroundColor White
    Write-Host "  │  └── Kiểm tra cú pháp & types, báo lỗi nếu có                    │" -ForegroundColor Gray
    Write-Host "  ├────────────────────────────────────────────────────────────────────┤" -ForegroundColor Cyan
    Write-Host "  │  wclang check <file.wc> --explain                                 │" -ForegroundColor White
    Write-Host "  │  └── Chạy Borrow Checker + EMSE, sinh Safety Certificate          │" -ForegroundColor Gray
    Write-Host "  ├────────────────────────────────────────────────────────────────────┤" -ForegroundColor Cyan
    Write-Host "  │  wclang check <file.wc> --lsp (WIP)                                │" -ForegroundColor White
    Write-Host "  │  └── Output JSON diagnostics cho LSP/IDE integration (experimental)   │" -ForegroundColor Gray
    Write-Host "  ├────────────────────────────────────────────────────────────────────┤" -ForegroundColor Cyan
    Write-Host "  │  wclang fix <file.wc>                                             │" -ForegroundColor White
    Write-Host "  │  └── Rule-based auto-fix engine + LLM fallback                    │" -ForegroundColor Gray
    Write-Host "  ├────────────────────────────────────────────────────────────────────┤" -ForegroundColor Cyan
    Write-Host "  │  wclang run <file.wc>                                             │" -ForegroundColor White
    Write-Host "  │  └── Thực thi chương trình WClang                                │" -ForegroundColor Gray
    Write-Host "  ├────────────────────────────────────────────────────────────────────┤" -ForegroundColor Cyan
    Write-Host "  │  wclang lower <file.wc>                                           │" -ForegroundColor White
    Write-Host "  │  └── Xuất IR dạng JSON (AST → IR → CFG)                          │" -ForegroundColor Gray
    Write-Host "  └────────────────────────────────────────────────────────────────────┘" -ForegroundColor Cyan
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 13: STANDARD LIBRARY
# ============================================================================
function Show-Slide13-StandardLibrary {
    Write-SlideHeader "SLIDE 13: STANDARD LIBRARY - 40+ BUILT-IN FUNCTIONS"

    Write-Host "  Tất cả chạy native trên Rust runtime (không cần Python/OpenCV/NumPy):"
    Write-Host ""

    Write-Host "  📐 Math Module (numpy-like):" -ForegroundColor Yellow
    Write-Host "     math_sum, math_mean, math_std, math_min, math_max, math_sqrt," -ForegroundColor Gray
    Write-Host "     math_pow, math_abs, math_log, math_sin, math_cos, math_tan," -ForegroundColor Gray
    Write-Host "     math_linspace, math_random, math_pi, math_e, math_floor, math_ceil" -ForegroundColor Gray
    Write-Host ""

    Write-Host "  📋 JSON Module:" -ForegroundColor Yellow
    Write-Host "     json_parse, json_stringify, json_read, json_write" -ForegroundColor Gray
    Write-Host ""

    Write-Host "  📊 DataFrame/CSV Module (pandas-like):" -ForegroundColor Yellow
    Write-Host "     csv_read, csv_write, df_filter, df_sort, df_group," -ForegroundColor Gray
    Write-Host "     df_select, df_describe, df_head" -ForegroundColor Gray
    Write-Host ""

    Write-Host "  🖼️ CV Module (OpenCV-like):" -ForegroundColor Yellow
    Write-Host "     img_read, img_write, conv2d, img_resize, img_grayscale," -ForegroundColor Gray
    Write-Host "     img_threshold, img_blur, img_flip, img_crop, img_rotate," -ForegroundColor Gray
    Write-Host "     img_draw_rect, webcam_read, webcam_stream" -ForegroundColor Gray
    Write-Host ""

    Write-Host "  🌐 HTTP Client Module (requests-like):" -ForegroundColor Yellow
    Write-Host "     http_get, http_post, http_download" -ForegroundColor Gray
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 14: RUNTIME FEATURES
# ============================================================================
function Show-Slide14-RuntimeFeatures {
    Write-SlideHeader "SLIDE 14: RUNTIME FEATURES - ADVANCED"

    Write-Host "  🚀 Async Runtime & Concurrency (Tokio integration)" -ForegroundColor Yellow
    Write-Host ""
    Write-Host '  ┌─────────────────────────────────────────────────────────────────┐' -ForegroundColor Cyan
    Write-Host '  │ async func fetchData(url: string) -> string {                   │' -ForegroundColor White
    Write-Host '  │     let response = await http_get(url);                        │' -ForegroundColor White
    Write-Host '  │     return response.body;                                     │' -ForegroundColor White
    Write-Host '  │ }                                                             │' -ForegroundColor White
    Write-Host '  │                                                               │' -ForegroundColor White
    Write-Host '  │ spawn fetchData("https://api.example.com");                    │' -ForegroundColor White
    Write-Host '  │                                                               │' -ForegroundColor White
    Write-Host '  │ let channel = async.create_channel("data", 10);                 │' -ForegroundColor White
    Write-Host '  │ async.send(channel, "message");                               │' -ForegroundColor White
    Write-Host '  └─────────────────────────────────────────────────────────────────┘' -ForegroundColor Cyan
    Write-Host ""

    Write-Host "  📝 Structured Logging (tracing integration)" -ForegroundColor Yellow
    Write-Host "     log.trace, log.debug, log.info, log.warn, log.error + structured fields" -ForegroundColor Gray
    Write-Host ""

    Write-Host "  🔌 WebSocket Support (tokio-tungstenite)" -ForegroundColor Yellow
    Write-Host "     websocket.connect, ws.send, ws.on, websocket.broadcast" -ForegroundColor Gray
    Write-Host ""

    Write-Host "  💾 Redis Cache Client" -ForegroundColor Yellow
    Write-Host "     cache.connect, cache.set, cache.get, cache.delete, cache.lpush, cache.rpop" -ForegroundColor Gray
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 15: ROADMAP
# ============================================================================
function Show-Slide15-Roadmap {
    Write-SlideHeader "SLIDE 15: ROADMAP - HƯỚNG PHÁT TRIỂN TƯƠNG LAI"

    Write-Host "  ✅ Đã hoàn thành:" -ForegroundColor Green
    Write-Host "     • Lexer, Parser, AST - Frontend hoàn chỉnh" -ForegroundColor Gray
    Write-Host "     • Tree-walking Interpreter" -ForegroundColor Gray
    Write-Host "     • Ownership/Borrowing checker" -ForegroundColor Gray
    Write-Host "     • EMSE Safety proof engine" -ForegroundColor Gray
    Write-Host "     • 40+ built-in functions" -ForegroundColor Gray
    Write-Host "     • Rule-based auto-fix compiler" -ForegroundColor Gray
    Write-Host "     • VS Code extension" -ForegroundColor Gray
    Write-Host "     • IR lowering với CFG blocks" -ForegroundColor Gray
    Write-Host "     • Async Runtime (Tokio), Structured Logging" -ForegroundColor Gray
    Write-Host "     • WebSocket, Redis Client, Testing Framework" -ForegroundColor Gray
    Write-Host ""

    Write-Host "  🔄 Đang phát triển (WIP):" -ForegroundColor Yellow
    Write-Host "     • Reactive UI runtime (Signal/Effect)" -ForegroundColor Gray
    Write-Host "     • IR optimization pipeline (constant folding, DCE)" -ForegroundColor Gray
    Write-Host ""

    Write-Host "  📋 Roadmap tương lai:" -ForegroundColor Cyan
    Write-Host "     • Bytecode VM (tăng tốc 10-50x)" -ForegroundColor Gray
    Write-Host "     • LLVM Backend - AOT compilation" -ForegroundColor Gray
    Write-Host "     • Type inference (Hindley-Milner)" -ForegroundColor Gray
    Write-Host "     • GPU acceleration (CUDA/ROCm)" -ForegroundColor Gray
    Write-Host "     • Package manager" -ForegroundColor Gray
    Write-Host "     • LSP (Language Server Protocol)" -ForegroundColor Gray
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để tiếp tục..."
}

# ============================================================================
# SLIDE 16: KẾT LUẬN
# ============================================================================
function Show-Slide16-Conclusion {
    Write-SlideHeader "SLIDE 16: KẾT LUẬN"

    Write-Host "  ┌────────────────────────────────────────────────────────────────────┐" -ForegroundColor Cyan
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │     WCLANG = Compiler Engineering + AI Integration                │" -ForegroundColor Yellow
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  │     Write once. Run everywhere.                                   │" -ForegroundColor Yellow
    Write-Host "  │     From tensors to servers.                                      │" -ForegroundColor Yellow
    Write-Host "  │                                                                    │" -ForegroundColor White
    Write-Host "  └────────────────────────────────────────────────────────────────────┘" -ForegroundColor Cyan
    Write-Host ""

    Write-Host "  🎯 Điểm nổi bật của WClang:" -ForegroundColor Yellow
    Write-Host ""
    Write-Host "  ✅ Compiler pipeline đầy đủ, 100% hand-written (7,783 dòng Rust)" -ForegroundColor Green
    Write-Host "  ✅ Borrow checker phát hiện 4 loại lỗi bộ nhớ tại compile-time" -ForegroundColor Green
    Write-Host "  ✅ Auto-Fix Engine kết hợp Rule-based + LLM - hybrid model độc đáo" -ForegroundColor Green
    Write-Host "  ✅ 40+ built-in functions native Rust - hiệu suất cao, zero dependency" -ForegroundColor Green
    Write-Host "  ✅ IR pipeline với CFG blocks - nền tảng cho future optimizer" -ForegroundColor Green
    Write-Host "  ✅ 127 automated tests - đảm bảo chất lượng" -ForegroundColor Green
    Write-Host ""

    Write-Host "  🌟 WClang là sự giao thoa hoàn hảo giữa:" -ForegroundColor White
    Write-Host "     Trình biên dịch cổ điển + Trí tuệ Nhân tạo hiện đại" -ForegroundColor White
    Write-Host ""

    Write-Host "  📦 GitHub: https://github.com/duckycreater/WCLANG" -ForegroundColor Cyan
    Write-Host ""

    Write-SlideFooter
    Write-Host ""
    Read-Host "  Nhấn Enter để kết thúc..."
}

# ============================================================================
# CHẠY THUYẾT TRÌNH
# ============================================================================
function Start-Presentation {
    $host.UI.RawUI.WindowTitle = "WClang Presentation - $author"

    Write-Host ""
    Write-Host "  ╔═══════════════════════════════════════════════════════════════╗" -ForegroundColor Cyan
    Write-Host "  ║                    WCLANG PRESENTATION                         ║" -ForegroundColor Cyan
    Write-Host "  ║              Multi-Paradigm Programming Language               ║" -ForegroundColor Cyan
    Write-Host "  ╠═══════════════════════════════════════════════════════════════╣" -ForegroundColor Cyan
    Write-Host "  ║  Tác giả: $author                                        ║" -ForegroundColor White
    Write-Host "  ║  Phiên bản: $version                                          ║" -ForegroundColor White
    Write-Host "  ║  GitHub: github.com/duckycreater/WCLANG                      ║" -ForegroundColor White
    Write-Host "  ╚═══════════════════════════════════════════════════════════════╝" -ForegroundColor Cyan
    Write-Host ""
    Read-Host "  Nhấn Enter để bắt đầu thuyết trình..."

    Show-Slide1-Title
    Show-Slide2-Introduction
    Show-Slide3-Architecture
    Show-Slide4-Stages
    Show-Slide5-SevenPillars
    Show-Slide6-DemoCode1
    Show-Slide7-DemoCode2
    Show-Slide8-DemoCode3
    Show-Slide9-AutoFix
    Show-Slide10-MemorySafety
    Show-Slide11-Comparison
    Show-Slide12-CLI
    Show-Slide13-StandardLibrary
    Show-Slide14-RuntimeFeatures
    Show-Slide15-Roadmap
    Show-Slide16-Conclusion

    Clear-Host
    Write-Host ""
    Write-Host "  ╔═══════════════════════════════════════════════════════════════╗" -ForegroundColor Green
    Write-Host "  ║              CẢM ƠN CÁC BẠN ĐÃ LẮNG NGHE!                      ║" -ForegroundColor Green
    Write-Host "  ╚═══════════════════════════════════════════════════════════════╝" -ForegroundColor Green
    Write-Host ""
    Write-Host "  📦 Demo: wclang run examples/showcase_v3.wc" -ForegroundColor Yellow
    Write-Host "  📦 GitHub: https://github.com/duckycreater/WCLANG" -ForegroundColor Yellow
    Write-Host ""
}

# Chạy thuyết trình
Start-Presentation
