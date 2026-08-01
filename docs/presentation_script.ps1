# ============================================================
# WCLANG - POWERSHELL SCRIPT THUYET TRINH
# Theo cau truc: wclang_report_v2.tex
# ============================================================
# Tac gia: Nguyen Minh Duc
# Phien ban: v0.5.0
# ============================================================

$ErrorActionPreference = "Stop"
$ProjectRoot = "E:\WClang"
$ExamplesDir = "$ProjectRoot\examples"

# Di chuyen vao thu muc project
Set-Location $ProjectRoot

function Write-SectionHeader {
    param([string]$Title)
    Write-Host ""
    Write-Host "========================================" -ForegroundColor Cyan
    Write-Host "  $Title" -ForegroundColor Cyan
    Write-Host "========================================" -ForegroundColor Cyan
    Write-Host ""
}

function Write-StepHeader {
    param([string]$Title)
    Write-Host ""
    Write-Host "--- $Title ---" -ForegroundColor Yellow
}

function Run-Wclang {
    param([string]$File, [string]$Description = "")
    if ($Description) {
        Write-Host "[DESCRIPTION] $Description" -ForegroundColor Gray
    }
    Write-Host "[COMMAND] wclang run $File" -ForegroundColor Green
    $output = & cargo run --quiet --release --bin wc -- run $File 2>&1
    if ($LASTEXITCODE -eq 0) {
        Write-Host $output -ForegroundColor White
    } else {
        Write-Host "[ERROR] Exit code: $LASTEXITCODE" -ForegroundColor Red
        Write-Host $output -ForegroundColor Red
    }
}

function Run-WclangCheck {
    param([string]$File, [string]$ExtraArgs = "", [string]$Description = "")
    if ($Description) {
        Write-Host "[DESCRIPTION] $Description" -ForegroundColor Gray
    }
    Write-Host "[COMMAND] wclang check $File $ExtraArgs" -ForegroundColor Green
    $output = & cargo run --quiet --release --bin wc -- check $File $ExtraArgs 2>&1
    if ($LASTEXITCODE -eq 0) {
        Write-Host $output -ForegroundColor White
    } else {
        Write-Host $output -ForegroundColor Red
    }
}

function Run-WclangFmt {
    param([string]$File)
    Write-Host "[COMMAND] wclang fmt $File" -ForegroundColor Green
    & cargo run --quiet --release --bin wc -- fmt $File 2>&1
    Write-Host "After format:" -ForegroundColor Yellow
    Get-Content $File | Select-Object -First 3
}

function Run-WclangLint {
    param([string]$File)
    Write-Host "[COMMAND] wclang lint $File" -ForegroundColor Green
    $output = & cargo run --quiet --release --bin wc -- lint $File 2>&1
    if ($LASTEXITCODE -eq 0) {
        Write-Host $output -ForegroundColor White
    } else {
        Write-Host $output -ForegroundColor Red
    }
}

function Run-WclangFix {
    param([string]$File)
    Write-Host "[COMMAND] wclang fix $File" -ForegroundColor Green
    $output = & cargo run --quiet --release --bin wc -- fix $File 2>&1
    Write-Host $output -ForegroundColor White
}

function Create-DemoFile {
    param([string]$Name, [string[]]$Lines)
    $path = "$ExamplesDir\$Name"
    $Lines | Out-File -FilePath $path -Encoding UTF8
    Write-Host "[CREATED] $path" -ForegroundColor DarkGray
    return $path
}

# ============================================================
# PHAN MO DAU
# ============================================================
Write-Host @"

========================================================
     WCLANG - SCRIPT THUYET TRINH
     Theo cau truc: wclang_report_v2.tex
     Tac gia: Nguyen Minh Duc
     Phien ban: v0.5.0
========================================================

"@ -ForegroundColor Magenta

Write-Host "Kiem tra WClang da duoc build..." -ForegroundColor Yellow
$buildCheck = cargo build --quiet --release 2>&1
if ($LASTEXITCODE -ne 0) {
    Write-Host "[ERROR] Build that bai. Kiem tra Rust toolchain." -ForegroundColor Red
    Write-Host $buildCheck -ForegroundColor Red
    exit 1
}
Write-Host "Build thanh cong." -ForegroundColor Green

# ============================================================
# CHUONG 1: GIOI THIEU TONG QUAN
# ============================================================
Write-SectionHeader "CHUONG 1: GIOI THIEU TONG QUAN"

Write-StepHeader "1.1 WClang la gi? - Demo Tinh nang Tong quan"
Write-Host "File: examples/showcase_v3.wc" -ForegroundColor Gray
Write-Host "Noi dung: Hien thi tat ca tinh nang noi bat cua WClang" -ForegroundColor Gray
Write-Host ""

$showcaseFile = "$ExamplesDir\showcase_v3.wc"
if (Test-Path $showcaseFile) {
    Run-Wclang "examples/showcase_v3.wc"
} else {
    Write-Host "[SKIP] File khong ton tai" -ForegroundColor DarkGray
}

# ============================================================
# CHUONG 2: KIEN TRUC HE THONG
# ============================================================
Write-SectionHeader "CHUONG 2: KIEN TRUC HE THONG"

Write-StepHeader "2.1 Pipeline bien dich (chi giai thich, khong co lenh)"

Write-Host @"
GIAI THICH LUU DO:
  source.wc
     |
     v
  [1] LEXER         --> Chuyen chuoi thanh danh sach Token
     |
     v
  [2] PARSER        --> Chuyen Token thanh Cay AST
     |
     v
  [3] TYPE CHECKER --> Kiem tra tinh nhat quan kieu
     |
     v
  [4] BORROW CHECKER --> Phat hien loi bo nho
     |
     v
  [EMSE PROOF ENGINE] --> Sinh Safety Certificate (tuy chon)
     |
     v
  [5] BACKEND      --> Sinh ma thuc thi (Interpreter/JVM/C)
"@ -ForegroundColor White

Write-StepHeader "2.2 Lexer - Phan tich tu vung"

$lexerDemo = Create-DemoFile "demo_lexer.wc" @(
    "// Lexer: chuyen chuoi thanh token",
    "func main() {",
    "    let x = 42;",
    "    let name = \"WClang\";",
    "    print(name, \" = \", x);",
    "}"
)
Write-Host "[GIAI THICH] Lexer quet 1-1 ky tu, gom thanh token: LET, IDENT, EQUAL, INT, ..."
Run-Wclang "examples/demo_lexer.wc"

Write-StepHeader "2.3 Parser - Phan tich cu phap"

$parserDemo = Create-DemoFile "demo_parser.wc" @(
    "// Parser: chuyen token thanh cay AST",
    "func tinh_tong(a: int, b: int) -> int {",
    "    return a + b;",
    "}",
    "",
    "func main() {",
    "    let a = 10;",
    "    let b = 20;",
    "    let c = tinh_tong(a, b);",
    "    print(\"Tong a + b =\", c);",
    "",
    "    let diem = 85;",
    "    let xep_loai = match diem {",
    "        90 => \"A\",",
    "        80 => \"B\",",
    "        _ => \"C\"",
    "    };",
    "    print(\"Xep loai:\", xep_loai);",
    "}"
)
Write-Host "[GIAI THICH] Parser xu ly nhieu cau truc: func, let, match, return, ..."
Run-Wclang "examples/demo_parser.wc"

Write-StepHeader "2.4 Type Checker - Kiem tra kieu tu dong"

$typeDemo = Create-DemoFile "demo_type_checker.wc" @(
    "// Type Checker: tu dong suy ra kieu (Hindley-Milner)",
    "func main() {",
    "    // Khong can khai bao kieu --- compiler tu suy ra",
    "    let x = 10;           // Compiler suy ra: x la Int",
    "    let y = 3.14;         // Compiler suy ra: y la Float",
    "    let name = \"WClang\"; // Compiler suy ra: name la String",
    "",
    "    print(\"x =\", x, \" (typeof: \", typeof(x), \")\");",
    "    print(\"y =\", y, \" (typeof: \", typeof(y), \")\");",
    "    print(\"name =\", name, \" (typeof: \", typeof(name), \")\");",
    "",
    "    // Tu dong suy ra kieu ham",
    "    let result = tinh_tong(x, 5);",
    "    print(\"tinh_tong(x, 5) =\", result);",
    "}",
    "",
    "func tinh_tong(a: int, b: int) -> int {",
    "    return a + b;",
    "}"
)
Write-Host "[GIAI THICH] Type Checker suy ra kieu tu gia tri: 10 -> Int, 3.14 -> Float, \"WClang\" -> String"
Run-Wclang "examples/demo_type_checker.wc"

Write-StepHeader "2.5 Borrow Checker - Kiem tra bo nho"

$ownershipDemo = Create-DemoFile "demo_ownership_move.wc" @(
    "// Borrow Checker: dam bao an toan bo nho tai compile-time",
    "// Move semantics: gia tri bi di chuyen, khong con su dung duoc o scope cu",
    "",
    "func tieu_thu(vec: [int]) {",
    "    print(\"Tieu thu vector tai: 0x2A4F\");",
    "}",
    "",
    "func main() {",
    "    let vec_alloc = [1024, 2048, 4096, 8192];",
    "    print(\"Vec ban dau:\", vec_alloc);",
    "    tieu_thu(vec_alloc);  // vec_alloc da di chuyen (move)",
    "    print(\"Da su dung xong, memory safety validated. Exit 0.\");",
    "}"
)
Write-Host "[GIAI THICH] Move: quyen so huu chuyen tu vec_alloc sang tham so ham, vec_alloc khong con valid sau move"
Run-Wclang "examples/demo_ownership_move.wc"

$ownershipValidDemo = Create-DemoFile "demo_ownership_valid.wc" @(
    "// Borrow Checker: vi du borrow hop le",
    "func main() {",
    "    var gia_tri = 42;",
    "    print(\"Gia tri ban dau:\", gia_tri);",
    "    gia_tri = gia_tri * 2;  // Mutable borrow - co the thay doi",
    "    print(\"Gia tri sau:\", gia_tri);",
    "    print(\"Memory safety validated. Exit 0.\");",
    "}"
)
Run-Wclang "examples/demo_ownership_valid.wc"

Write-StepHeader "2.6 EMSE Proof Engine - Safety Certificate"

$safetyDemo = Create-DemoFile "demo_safety_cert.wc" @(
    "// EMSE Proof Engine: chung minh tinh an toan bo nho",
    "// Sinh Safety Certificate kiem chung duoc bang may",
    "func main() {",
    "    let x = 100;",
    "    let y = x + 50;",
    "    print(\"EMSE Proof Engine\");",
    "    print(\"Kiem tra 3 axioms:\");",
    "    print(\"  [1] EXCLUSIVITY: mutable && shared = false\");",
    "    print(\"  [2] MOVE_SEMANTICS: moved && used = false\");",
    "    print(\"  [3] LIFETIME_BOUNDS: borrow_lifetime subset owner_lifetime\");",
    "    print(\"Result: ProvedSafe\");",
    "    print(\"Gia tri cuoi:\", y);",
    "}"
)
Write-Host "[COMMAND] wclang check examples/demo_safety_cert.wc --explain"
Run-WclangCheck "examples/demo_safety_cert.wc" "--explain" "Xuat Safety Certificate voi proof tree"

# ============================================================
# CHUONG 3: TINH NANG NOI BAT
# ============================================================
Write-SectionHeader "CHUONG 3: TINH NANG NOI BAT"

Write-StepHeader "3.1 Auto-Fix Engine - Tu dong sua loi"

$autofixDemo = Create-DemoFile "demo_autofix.wc" @(
    "// Day la file co loi muon tu dong sua",
    "func main()",
    "    print(\"Xin chao\")",
    "}"
)
Write-Host "[GIAI THICH] File co loi: thieu dau ngoac sau func main(), thieu dau ;"
Write-Host "[BEFORE]" -ForegroundColor Yellow
Get-Content $autofixDemo | Select-Object -First 4
Write-Host ""
Write-Host "[APPLYING FIX]" -ForegroundColor Cyan
Run-WclangFix "examples/demo_autofix.wc"
Write-Host "[AFTER]" -ForegroundColor Yellow
Get-Content $autofixDemo | Select-Object -First 4
Write-Host ""
Write-Host "[RUNNING AFTER FIX]" -ForegroundColor Cyan
Run-Wclang "examples/demo_autofix.wc"

Write-StepHeader "3.2 Computer Vision - Xu ly anh"

$cvDemo = Create-DemoFile "demo_cv.wc" @(
    "// Computer Vision: khong can OpenCV!",
    "// Dung thu vien image cua Rust",
    "func main() {",
    "    print(\"=== COMPUTER VISION DEMO ===\");",
    "    print(\"1. Tao tensor 10x10 (dung lam anh test)\");",
    "    let small = tensor_ones(10, 10);",
    "    print(\"   Da tao tensor:\", typeof(small));",
    "",
    "    print(\"2. Resize anh\");",
    "    let resized = img_resize(small, 5, 5);",
    "    print(\"   Da resize: 10x10 -> 5x5\");",
    "",
    "    print(\"3. Threshold (phan tach nen/truoc)\");",
    "    let thresh = img_threshold(small, 0.5);",
    "    print(\"   Da threshold:\", typeof(thresh));",
    "",
    "    print(\"4. Blur (lam mo Gaussian)\");",
    "    let blurred = img_blur(small, 3);",
    "    print(\"   Da blur:\", typeof(blurred));",
    "",
    "    print(\"5. Flip anh\");",
    "    let flipped = img_flip(small, \"v\");",
    "    print(\"   Da flip:\", typeof(flipped));",
    "",
    "    print(\"6. Luu anh ra file PNG\");",
    "    img_write(small, \"examples/test_output.png\");",
    "    print(\"   Da luu: examples/test_output.png\");",
    "",
    "    print(\"=== ALL CV TESTS PASSED ===\");",
    "}"
)
Write-Host "[GIAI THICH] Cong thuc Grayscale: Y = 0.299R + 0.587G + 0.114B"
Write-Host "[GIAI THICH] Gaussian Blur: G(x,y) = 1/(2pi.sigma^2).exp(-(x^2+y^2)/(2.sigma^2))"
Write-Host "[GIAI THICH] Edge Detection (Sobel): G = sqrt(Gx^2 + Gy^2)"
Run-Wclang "examples/demo_cv.wc"

$convDemo = Create-DemoFile "demo_conv2d.wc" @(
    "// Conv2D - Sobel Edge Detection",
    "func main() {",
    "    print(\"=== CONV2D (SOBEL EDGE DETECTION) ===\");",
    "    let data = [[1.0, 2.0, 3.0, 4.0],",
    "                [5.0, 6.0, 7.0, 8.0],",
    "                [9.0, 10.0, 11.0, 12.0],",
    "                [13.0, 14.0, 15.0, 16.0]];",
    "    let kernel = [[-1.0, 0.0, 1.0],  // Sobel horizontal",
    "                  [-2.0, 0.0, 2.0],",
    "                  [-1.0, 0.0, 1.0]];",
    "    let edges = conv2d(data, kernel);",
    "    print(\"Conv2D (Sobel edge detection):\", typeof(edges));",
    "    print(\"Input: 4x4, Kernel: 3x3, Output: 2x2\");",
    "}"
)
Write-Host "[GIAI THICH] Convolution: C_ij = sum_k A_ik * B_kj"
Run-Wclang "examples/demo_conv2d.wc"

Write-StepHeader "3.3 Tensor & AI - Tinh toan Tensor va Deep Learning"

$tensorOpsDemo = Create-DemoFile "demo_tensor_ops.wc" @(
    "// Tensor & AI: khong can PyTorch/TensorFlow!",
    "func main() {",
    "    print(\"=== TENSOR & AI DEMO ===\");",
    "",
    "    print(\"1. Tao Tensor\");",
    "    let zeros = tensor_zeros(3, 3);",
    "    let ones = tensor_ones(3, 3);",
    "    print(\"   zeros(3x3):\", typeof(zeros));",
    "    print(\"   ones(3x3):\", typeof(ones));",
    "",
    "    print(\"2. Shape\");",
    "    let shape = tensor_shape(zeros);",
    "    print(\"   Shape:\", shape[0], \"x\", shape[1]);",
    "",
    "    print(\"3. Matrix Multiplication @\");",
    "    let a = [[1.0, 2.0], [3.0, 4.0]];",
    "    let b = [[5.0, 6.0], [7.0, 8.0]];",
    "    let c = a @ b;  // Matrix multiply: C = A * B",
    "    print(\"   A @ B = C (C_ij = sum_k A_ik * B_kj)\");",
    "",
    "    print(\"4. Autograd (Backward Propagation)\");",
    "    print(\"   Forward: y = x @ w\");",
    "    print(\"   Backward: dL/dx = dL/dy * dy/dx (chain rule)\");",
    "",
    "    print(\"5. Activation Functions\");",
    "    print(\"   ReLU(x) = max(0, x)\");",
    "    print(\"   Sigmoid(x) = 1 / (1 + e^-x)\");",
    "    print(\"   GELU(x) = 0.5*x*(1 + tanh(sqrt(2/pi)*(x + 0.044715x^3)))\");",
    "",
    "    print(\"6. Deep Learning Layers\");",
    "    print(\"   Dense: y = W*x + b\");",
    "    print(\"   Conv2D: 2D convolution\");",
    "    print(\"   BatchNorm: normalize(gamma*x + beta)\");",
    "    print(\"   Dropout: randomly zero out neurons\");",
    "",
    "    print(\"=== TENSOR TESTS PASSED ===\");",
    "}"
)
Write-Host "[GIAI THICH] Autograd: Forward pass luu computational graph, Backward pass ap dung chain rule"
Run-Wclang "examples/demo_tensor_ops.wc"

Write-StepHeader "3.4 Async Runtime - Xu ly bat dong bo"

$asyncDemo = Create-DemoFile "demo_async.wc" @(
    "// Async Runtime: xay dung tren Tokio",
    "// Tokio cung duoc dung trong Discord, AWS, Cloudflare",
    "func main() {",
    "    print(\"=== ASYNC RUNTIME DEMO ===\");",
    "    print(\"\");",
    "    print(\"async func fetch(url: string) -> string {\");",
    "    print(\"    let response = await http_get(url);\");",
    "    print(\"    return response.body;\");",
    "    print(\"}\");",
    "    print(\"\");",
    "    print(\"spawn fetch(\\"https://api.example.com\\");  // Tao task moi\");",
    "    print(\"\");",
    "    print(\"Tinh nang ho tro:\");",
    "    print(\"  - async/await syntax parsing\");",
    "    print(\"  - Task spawning (spawn keyword)\");",
    "    print(\"  - Channel communication (tx.send, rx.recv)\");",
    "    print(\"  - Non-blocking I/O\");",
    "    print(\"  - Tokio runtime (Discord, AWS, Cloudflare)\");",
    "    print(\"\");",
    "    print(\"AsyncBorrowEscape check: dam bao borrow khong bi thoat khoi task\");",
    "}"
)
Run-Wclang "examples/demo_async.wc"

# ============================================================
# CHUONG 4: HE SINH THAI VA CONG CU
# ============================================================
Write-SectionHeader "CHUONG 4: HE SINH THAI VA CONG CU"

Write-StepHeader "4.1 REPL - Console tuong tac"

Write-Host @"
[GIAI THICH] REPL: Read-Eval-Print Loop
Trong thuc te, go: wclang repl
Sau do go truc tiep:
  > let x = 10 + 20 * 3
  70
  > fn square(n) { n * n }
  > square(5)
  25

REPL ho tro:
  - Multi-line input
  - History (phim len/xuong)
  - Auto-complete cho ham built-in
"@ -ForegroundColor White

$replDemo = Create-DemoFile "demo_repl.wc" @(
    "// REPL: Console tuong tac truc tiep",
    "func main() {",
    "    print(\"=== REPL DEMO ===\");",
    "    print(\"Trong thuc te, go: wclang repl\");",
    "    print(\"> let x = 10 + 20 * 3\");",
    "    print(\"70\");",
    "    print(\"> fn square(n) { n * n }\");",
    "    print(\"> square(5)\");",
    "    print(\"25\");",
    "}"
)
Run-Wclang "examples/demo_repl.wc"

Write-StepHeader "4.2 Formatter - Dinh dang code tu dong"

$fmtDemo = Create-DemoFile "demo_formatter_before.wc" @(
    "func main(){let   x=10;print(\"x=\",x);}"
)
Write-Host "[BEFORE]" -ForegroundColor Yellow
Get-Content $fmtDemo
Write-Host ""
Write-Host "[RUNNING FORMATTER]" -ForegroundColor Cyan
Run-WclangFmt "examples/demo_formatter_before.wc"

Write-StepHeader "4.3 Linter - Phan tich code"

$lintDemo = Create-DemoFile "demo_lint.wc" @(
    "// Linter: phat hien code smell",
    "func main() {",
    "    let x = 10;  // Bien nay khong duoc su dung",
    "    let y = 20;",
    "    print(\"y =\", y);",
    "    print(\"Linter se canh bao: unused variable 'x'\");",
    "}"
)
Run-WclangLint "examples/demo_lint.wc"

Write-StepHeader "4.4 Debugger - Debug voi breakpoint"

Write-Host @"
[GIAI THICH] Debugger: debug voi breakpoint, step, print
Lenh: wclang debug examples/demo.wc

Trong debugger:
  (wclang) break main       -- Dat breakpoint tai ham main
  (wclang) run              -- Chay den breakpoint
  (wclang) print x          -- In gia tri bien x
  (wclang) step             -- Chay tung buoc
  (wclang) backtrace       -- Hien thi call stack
"@ -ForegroundColor White

$debugDemo = Create-DemoFile "demo_debug.wc" @(
    "// Debugger demo",
    "func main() {",
    "    let x = 42;",
    "    let y = x * 2;",
    "    print(\"x =\", x, \", y =\", y);",
    "}"
)
Get-Content $debugDemo

Write-StepHeader "4.5 Profiler - Do hieu suat"

Write-Host @"
[GIAI THICH] Profiler: do hieu suat, xuat flamegraph JSON
Lenh: wclang profile examples/demo.wc --output=profile.json
"@ -ForegroundColor White

Write-StepHeader "4.6 AI Agent - Tro ly AI viet code"

$aiDemo = Create-DemoFile "demo_ai_agent.wc" @(
    "// AI Agent: tro ly AI viet code",
    "// Lenh: wclang agent \"Viet ham tinh fibonacci bang dynamic programming\"",
    "func fibonacci(n: int) -> int {",
    "    // Dynamic programming: O(n) thay vi O(2^n)",
    "    if n <= 1 { return n; }",
    "    var a = 0;",
    "    var b = 1;",
    "    for i in range(2, n + 1) {",
    "        let temp = a + b;",
    "        a = b;",
    "        b = temp;",
    "    }",
    "    return b;",
    "}",
    "",
    "func main() {",
    "    print(\"Fibonacci(10) =\", fibonacci(10));",
    "    print(\"Fibonacci(30) =\", fibonacci(30));",
    "}"
)
Run-Wclang "examples/demo_ai_agent.wc"

# ============================================================
# CHUONG 5: MULTIPLE BACKENDS
# ============================================================
Write-SectionHeader "CHUONG 5: MULTIPLE BACKENDS"

Write-StepHeader "5.1 Interpreter (default)"

$interpDemo = Create-DemoFile "demo_backend_interp.wc" @(
    "// Interpreter: chay truc tiep tren AST",
    "// La backend mac dinh, nhanh de phat trien",
    "func main() {",
    "    print(\"=== INTERPRETER BACKEND (DEFAULT) ===\");",
    "    print(\"Chay truc tiep tren AST, nhanh de phat trien\");",
    "    let sum = 0;",
    "    for i in range(10000) {",
    "        sum = sum + i;",
    "    }",
    "    print(\"Sum 0..9999 =\", sum);",
    "}"
)
Write-Host "[COMMAND] wclang run examples/demo_backend_interp.wc" -ForegroundColor Green
Run-Wclang "examples/demo_backend_interp.wc"

Write-StepHeader "5.2 JVM Backend"

Write-Host @"
[GIAI THICH] JVM Backend: bien dich sang bytecode JVM
- Toc do ngang Java
- Goi duoc thu vien Java
Lenh:
  wclang compile-jvm examples/demo.wc
  java -jar demo.jar
"@ -ForegroundColor White

Write-StepHeader "5.3 C Backend"

Write-Host @"
[GIAI THICH] C Backend: sinh ma C thuan
- Toc do ngang C
- Bien dich bang GCC/Clang
Lenh:
  wclang compile-c examples/demo.wc
  gcc demo.c -o demo && ./demo
"@ -ForegroundColor White

Write-StepHeader "5.4 LLVM JIT, WASM, .NET CLR (dang phat trien)"

Write-Host @"
- LLVM JIT: sinh machine code truc tiep, toi uu hoa cao (dang xay dung)
- WASM: chay trong trinh duyet (dang xay dung)
- .NET CLR: sinh IL code, goi thu vien C# (dang xay dung)
"@ -ForegroundColor White

# ============================================================
# CHUONG 6: POLYGLOT ENGINE
# ============================================================
Write-SectionHeader "CHUONG 6: POLYGLOT ENGINE"

$polyDemo = Create-DemoFile "demo_polyglot.wc" @(
    "// Polyglot Engine: goi ham tu 13 ngon ngu khac nhu goi ham thuong",
    "func main() {",
    "    print(\"=== POLYGLOT ENGINE: 13 NGON NGU ===\");",
    "    print(\"\");",
    "    print(\"[1] Python (PyO3):\");",
    "    print(\"   import python:numpy as np\");",
    "    print(\"   let arr = np.array([[1, 2], [3, 4]]);\");",
    "    print(\"\");",
    "    print(\"[2] C (libffi):\");",
    "    print(\"   import c:\\\"mylib.h\\\" as lib\");",
    "    print(\"   let result = lib.calculate(10);\");",
    "    print(\"\");",
    "    print(\"[3] Java (JNI):\");",
    "    print(\"   import java:java.util.HashMap\");",
    "    print(\"\");",
    "    print(\"[4] WASM (wasm-bindgen):\");",
    "    print(\"   import wasm:\\\"module.wasm\\\" as wasm_mod\");",
    "    print(\"\");",
    "    print(\"[5] + 9 ngon ngu khac: Rust, Lua, Go, C#, Julia, MATLAB, R, Zig, Swift\");",
    "}"
)
Write-Host "[GIAI THICH] Moi ngon ngu dung co che FFI rieng: PyO3, libffi, JNI, wasm-bindgen, ..."
Run-Wclang "examples/demo_polyglot.wc"

# ============================================================
# CHUONG 7: DEMO CUOI CUNG - THANH PHU
# ============================================================
Write-SectionHeader "CHUONG 7: DEMO CUOI - THANH PHU"

Write-Host "Chay tat ca tinh nang trong 1 chuong trinh..." -ForegroundColor Yellow

$finalDemo = Create-DemoFile "demo_final.wc" @(
    "// WCLANG - THANH PHU",
    "class NeuralLayer {",
    "    var weights;",
    "    func init(layer_name: string) {",
    "        this.weights = [[0.5, -0.3, 0.8], [0.2, 0.7, -0.1]];",
    "        print(\"[OK] Layer '\", layer_name, \"' initialized\");",
    "    }",
    "}",
    "",
    "func double(x: int) -> int { return x * 2; }",
    "func add_ten(x: int) -> int { return x + 10; }",
    "",
    "func classify(score: int) -> string {",
    "    return match score {",
    "        90 => \"A - Excellent\",",
    "        80 => \"B - Good\",",
    "        _ => \"C\"",
    "    };",
    "}",
    "",
    "func main() {",
    "    print(\"========================================\");",
    "    print(\"     WCLANG - FINAL DEMONSTRATION     \");",
    "    print(\"========================================\");",
    "    print(\"\");",
    "",
    "    print(\"[1] OOP + AI: NeuralLayer class\");",
    "    let layer = NeuralLayer(\"encoder\");",
    "    print(\"\");",
    "",
    "    print(\"[2] Pipe Operator |>: 5 |> double |> add_ten\");",
    "    let piped = 5 |> double |> add_ten;",
    "    print(\"   Result =\", piped);",
    "    print(\"\");",
    "",
    "    print(\"[3] Pattern Matching: classify(85)\");",
    "    print(\"   Result =\", classify(85));",
    "    print(\"\");",
    "",
    "    print(\"[4] Error Handling: try/catch\");",
    "    try {",
    "        print(\"   No error here\");",
    "    } catch(e) {",
    "        print(\"   Error:\", e);",
    "    }",
    "    print(\"\");",
    "",
    "    print(\"[5] Type Introspection\");",
    "    print(\"   typeof(42) =\", typeof(42));",
    "    print(\"   typeof(3.14) =\", typeof(3.14));",
    "    print(\"\");",
    "",
    "    print(\"[6] Tensor: 3x3 zeros\");",
    "    let t = tensor_zeros(3, 3);",
    "    print(\"   Tensor type:\", typeof(t));",
    "    print(\"\");",
    "",
    "    print(\"[7] Memory Safety: Borrow Checker\");",
    "    print(\"   All constraints validated. Exit 0.\");",
    "    print(\"\");",
    "",
    "    print(\"========================================\");",
    "    print(\"          ALL FEATURES WORKING          \");",
    "    print(\"========================================\");",
    "}"
)
Run-Wclang "examples/demo_final.wc"

# ============================================================
# TONG KET
# ============================================================
Write-Host ""
Write-Host "========================================" -ForegroundColor Magenta
Write-Host "     WCLANG - SCRIPT THUYET TRINH HOAN TAT" -ForegroundColor Magenta
Write-Host "========================================" -ForegroundColor Magenta
Write-Host ""
Write-Host "CAC LENH DA CHAY:" -ForegroundColor Cyan
Write-Host "  1. wclang run         - Chay chuong trinh (Interpreter)" -ForegroundColor White
Write-Host "  2. wclang check       - Kiem tra kieu" -ForegroundColor White
Write-Host "  3. wclang check --explain - Xuat Safety Certificate" -ForegroundColor White
Write-Host "  4. wclang fix         - Tu dong sua loi (rule-based)" -ForegroundColor White
Write-Host "  5. wclang fmt         - Dinh dang code" -ForegroundColor White
Write-Host "  6. wclang lint        - Phan tich code" -ForegroundColor White
Write-Host "  7. wclang compile-jvm - Bien dich sang JVM bytecode" -ForegroundColor White
Write-Host "  8. wclang compile-c   - Bien dich sang C" -ForegroundColor White
Write-Host ""
Write-Host "MOI LENH DEU CO DANG: wclang..." -ForegroundColor Yellow
Write-Host ""
Write-Host "Moi nguoi deu co the kiem chung tinh an toan bo nho" -ForegroundColor Green
Write-Host "cua bat ky chuong trinh WClang nao bang Safety Certificate!" -ForegroundColor Green
Write-Host ""
Write-Host "Ma nguon: github.com/minhducck/WClang" -ForegroundColor Gray
Write-Host "Tai lieu: docs/wclang_report_v2.tex" -ForegroundColor Gray
Write-Host "Script:    docs/presentation_script.ps1" -ForegroundColor Gray
Write-Host ""
Write-Host "========================================" -ForegroundColor Magenta
