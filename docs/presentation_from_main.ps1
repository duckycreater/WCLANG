# ============================================================
# WCLANG - SCRIPT THUYET TRINH
# Theo cau truc: docs/main.tex
# ============================================================
# Tac gia: Nguyen Minh Duc
# Phien ban: v0.5.0
# ============================================================

$ErrorActionPreference = "SilentlyContinue"
$ProjectRoot = "E:\WClang"
$ExamplesDir = "$ProjectRoot\examples"

Set-Location $ProjectRoot

# Màu cho console
function Write-SectionHeader {
    param([string]$Title)
    Write-Host ""
    Write-Host "========================================================" -ForegroundColor Cyan
    Write-Host "  $Title" -ForegroundColor Cyan
    Write-Host "========================================================" -ForegroundColor Cyan
    Write-Host ""
}

function Write-StepHeader {
    param([string]$Title)
    Write-Host ""
    Write-Host "--- $Title ---" -ForegroundColor Yellow
}

function Run-Wclang {
    param([string]$File, [string]$Desc = "")
    if ($Desc) { Write-Host "[MO TA] $Desc" -ForegroundColor Gray }
    Write-Host "[LENH] wclang run $File" -ForegroundColor Green
    $out = & cargo run --quiet --release --bin wc -- run $File 2>&1
    if ($LASTEXITCODE -eq 0 -or $out -match "Hello") {
        Write-Host $out -ForegroundColor White
    } else {
        Write-Host "[LOI hoac khong co output] $out" -ForegroundColor DarkYellow
    }
}

function Run-WclangCheck {
    param([string]$File, [string]$Extra = "", [string]$Desc = "")
    if ($Desc) { Write-Host "[MO TA] $Desc" -ForegroundColor Gray }
    Write-Host "[LENH] wclang check $File $Extra" -ForegroundColor Green
    $out = & cargo run --quiet --release --bin wc -- check $File $Extra 2>&1
    Write-Host $out -ForegroundColor White
}

function Create-Demo {
    param([string]$Name, [string[]]$Lines)
    $path = "$ExamplesDir\$Name"
    $Lines | Out-File -FilePath $path -Encoding UTF8
    return $path
}

# ============================================================
# MO DAU
# ============================================================
Clear-Host
Write-Host @"

========================================================
     WCLANG - SCRIPT THUYET TRINH
     Theo cau truc: docs/main.tex
     Tac gia: Nguyen Minh Duc
     Phien ban: v0.5.0
========================================================

"@ -ForegroundColor Magenta

Write-Host "Kiem tra build..." -ForegroundColor Yellow
$build = cargo build --quiet --release 2>&1
if ($LASTEXITCODE -ne 0) {
    Write-Host "[LOI] Build that bai. Kiem tra Rust toolchain." -ForegroundColor Red
    Write-Host $build -ForegroundColor Red
    exit 1
}
Write-Host "[OK] Build thanh cong." -ForegroundColor Green
Start-Sleep 1

# ============================================================
# CHUONG 1: TONG QUAN HE THONG
# ============================================================
Write-SectionHeader "CHUONG 1: TONG QUAN HE THONG"

Write-StepHeader "1.1 Dinh nghia WClang"

Write-Host @"
WClang la ngon ngu lap trinh da he hinh (multi-paradigm).
Phat trien tren nen tang Rust.
Dac diem dot pha: Hoi tu 7 mien tinh toan chuyen biet
vao mot he sinh thai ngon ngu dong nhat.

7 Mien tinh toan:
  1. Lap trinh he thong     - Memory safety tai compile-time
  2. Tensor & AI           - Autograd, mang noron
  3. Thi giac may tinh     - Xu ly anh, nhan dien doi tuong
  4. Web Server DSL        - HTTP, WebSocket, REST
  5. Khoa hoc du lieu      - Dataframe, signal processing
  6. Lap trinh ham         - First-class functions, lambda, pattern matching
  7. Giao dien phan ung   - Reactive UI, data-flow

"@ -ForegroundColor White

Write-StepHeader "1.2 Bai toan thuc tien"

Write-Host @"
Bai toan: Phan mang cong nghe trong du an hien dai.
Moi ngon ngu di kem he sinh thai rieng:

  AI/ML          -> Python, C++    -> Phu thuoc framework, FFI overhead
  He thong       -> C, C++        -> Ruy ro buffer overflow, use-after-free
  Web Frontend    -> JavaScript    -> Thieu dinh kieu tinh, kho bao tri
  Backend        -> Java, C#       -> Ngon tai nguyen do VM
  Phan tich DL   -> R, MATLAB     -> He sinh thai dong, gia tri ban quyen

Giai phap: Mot ngon ngu nguyen khoi (monolithic language design)
dat duoc memory safety tuyet doi nhung van giu
hieu suat can kim loai (close-to-metal).
"@ -ForegroundColor White

Write-StepHeader "1.3 5 Nguyen ly thiet ke"

Write-Host @"
  1. An toan bo nho Tinh dinh nghia
     Borrow Checker phat hien 100% cac vi pham bo nho
     ngay tai thoi diem bien dich (compile-time).

  2. Da he hinh Hoi tu
     Hoa hop tu nhien giua OOP, Ham, Generic, Thuc tuc.

  3. Truu tuong phi chi phi (Zero-cost)
     async, generics sau bien dich khong sinh ma may du thua.

  4. Tuong thich Ngoai vi Xuyen suot (Polyglot)
     Giao tiep truc tiep voi C/Rust va 11 ngon ngu khac
     ma khong qua lop trung gian nang ne.

  5. He sinh thai Cong cu Tich hop
     REPL, Linter, Profiler, LLM Agent, Debugger.

"@ -ForegroundColor White

Write-StepHeader "1.4 Demo: Tong quan tinh nang"
Run-Wclang "examples/demo_ch1_overview.wc"

# ============================================================
# CHUONG 2: KIEN TRUC TRINH BIEN DICH
# ============================================================
Write-SectionHeader "CHUONG 2: KIEN TRUC TRINH BIEN DICH"

Write-StepHeader "2.1 Tong quan Pipeline"

Write-Host @"
Pipeline gom 5 giai doan phan tich tuan tu:

  File nguon (.wc)
       |
       v
  [1] Lexer           -> Chuyen chuoi thanh Token
       |
       v
  [2] Parser          -> Chuyen Token thanh Cay AST
       |
       v
  [3] Type Checker    -> Kiem tra tinh nhat quan kieu
       |
       v
  [4] Borrow Checker  -> Phat hien loi bo nho
       |
       v
  [EMSE Engine]        -> Chung minh dinh ly (tuy chon)
       |
       v
  [5] Backend         -> Sinh ma thuc thi

Cac Backend:
  - Interpreter (mac dinh)
  - JVM Bytecode
  - C Code Generator
  - LLVM JIT (dang phat trien)
  - WebAssembly (dang phat trien)
"@ -ForegroundColor White

# ============================================================
# PHA 1: LEXER
# ============================================================
Write-SectionHeader "PHA 1: LEXER - Phan tich tu vung"

Write-StepHeader "1.1 Vai tro cua Lexer"

Write-Host @"
Lexer la giao dien vat ly tuong tac voi ma nguon.
Nhiem vu: Thanh loc khoang trang, chu thich,
bien doi luong ky tu UTF-8 thanh day Token co cau truc.

Dinh nghia Token:
  Token la vi don vi ngon ngu hop le.
  Dong goi thong tin ve:
    - Chum loai (TokenType)
    - Toa do van ban (line/column)
    - Chuoi ky hieu goc (lexeme)
    - Du lieu nguyen thuy (literal) neu can
"@ -ForegroundColor White

Write-StepHeader "1.2 Cau truc Token"

Write-Host @"
struct Token {
    token_type: TokenType,  // Ma dinh danh phan lop
    lexeme: String,        // Chuoi ky hieu trich xuat
    line: usize,           // Toa do truc tung
    column: usize,         // Toa do truc hoanh
    literal: Literal       // Gia tri dinh luong tai trong
}

58 bien the Token:
  - Tu khoa       : let, var, func, class, async, ...
  - Toan tu        : +, -, *, /, ==, !=, &&, ||, @
  - Ky hieu phan gioi: (, ), {, }, [, ], ;, ,
  - Hang so        : so nguyen, so thuc, chuoi, Boolean
  - Dac biet       : @, |>, ->, =>, ::, ...
"@ -ForegroundColor White

Write-StepHeader "1.3 Thuat toan toi uu"

Write-Host @"
3 ki thuat toi uu phan cung:

  [Ki thuat 1] Branchless LUT O(1)
    byte [0-255] -> Phan lop ky tu
    Khong can if/else chain
    Tranh CPU Branch Misprediction

  [Ki thuat 2] Word-size dispatch
    u16::from_bytes(c1, c2)
    Doc 2 byte cung luc thanh u16
    So sanh nguyen khoi toan tu kep

  [Ki thuat 3] Perfect Hashing (FNV)
    FNV(lexeme) -> Keyword
    Tranh chu ky duyet lap
"@ -ForegroundColor White

Write-StepHeader "1.4 Vi du: let x = 42;"

Write-Host @"
Lexeme              Loai        Gia tri
----------------------------------------
"let"               Keyword     -
"x"                 Identifier  -
"="                 Operator    -
"42"                Literal     42
";"                 Delimiter   -
"@ -ForegroundColor White

Run-Wclang "examples/demo_ch2_lexer.wc"

# ============================================================
# PHA 2: PARSER
# ============================================================
Write-SectionHeader "PHA 2: PARSER - Cau truc hoa cu phap"

Write-StepHeader "2.1 Vai tro cua Parser"

Write-Host @"
Parser nhan danh sach Token, chuyen thanh AST.
Phat hien loi cu phap neu thu tu vi pham Van pham.

Dinh nghia AST:
  Cay cu phap tru tuong (Abstract Syntax Tree)
  La cau truc do thi huu huong, phi chu trinh.
  Nut trong: toan tu hoac lenh diieu khien
  Nut la: toan hang hoac bien
"@ -ForegroundColor White

Write-StepHeader "2.2 Recursive Descent Parser"

Write-Host @"
Thuat toan: Top-Down Recursive Descent Parsing
  - Doc 1 quy tac Van pham -> 1 ham de quy
  - Truc quan, thong bao loi sinh dong
  - Phuc hoi loi tot (Error Recovery)

Cac ham API:
  peek()       : Soi truoc (lookahead k=1)
  advance()    : Thu nap token, tinh tien con tro
  check(T)     : Kiem tra token co khop voi T
  match_token(T): Kiem tra va advance() neu khop
  consume(T)   : Bat buoc phai co T, neu khong bao loi
"@ -ForegroundColor White

Write-StepHeader "2.3 Vi du: func tinh_tong"

Write-Host @"
Giai doan 1: Khop tien hieu FUNC
Giai doan 2: Trich xuat dinh danh (ten ham)
Giai doan 3: Rang buoc Tham so (trong ())
Giai doan 4: Xac thuc Chu ky kieu (sau ->)
Giai doan 5: De quy Phan tich Khoi (trong {})
Giai doan 6: Hoan thien Nut (FnDecl)
"@ -ForegroundColor White

Run-Wclang "examples/demo_ch2_parser.wc"

Write-StepHeader "2.4 Precedence Climbing"

Write-Host @"
Xu ly do uu tien toan tu:

Muc   | Nhom            | Ky hieu
--------------------------------------
0     | Logic Or         | ||
1     | Logic And        | &&
2     | So sanh bang      | == !=
3     | So sanh quan he   | < > <= >=
4     | Cong tru (Term)   | + -
5     | Nhan chia (Factor)| * / %
6     | Don to (Unary)    | - !
7     | Truy xuat/goi ham  | () []
8     | Gia tri Nguyen tu  | literals

Vi du: 10 + 20 * 3 -> Cay dung: 10 + (20 * 3)
Khong phai: (10 + 20) * 3
"@ -ForegroundColor White

# ============================================================
# PHA 3: TYPE CHECKER
# ============================================================
Write-SectionHeader "PHA 3: TYPE CHECKER - Kiem duyet nghia ngữ và định kiểu"

Write-StepHeader "3.1 Co che hoat dong"

Write-Host @"
Type Checker dam bao moi phep toan dung kieu.
Kiem tra tinh tuong thich bo nho,
gan nhan (annotate) kieu cho tung nut AST,
dong thoi thiet lap Bang Ky Hieu (Symbol Table).

He thong Kiem tra kieu Song huong (Bidirectional):
  - Infer (Bottom-up) : Suy ra kieu tu gia tri
  - Check (Top-down)  : Kiem tra doi so voi tham so
"@ -ForegroundColor White

Write-StepHeader "3.2 Thuật toan Hindley-Milner"

Write-Host @"
Cho phep tu dong suy ra kieu ma khong can
khai bao tuong minh:

  let x = 10;         -> x: Int
  let y = 3.14;       -> y: Float
  let mang = [1,2,3]; -> mang: Array<Int, 3>

  fn identity(x) { x }
  -> Compiler suy ra: forall alpha: alpha -> alpha
  Khi goi identity(42) -> identity<Int>(42): Int

4 buoc:
  1. Cap phat Tham so kieu (Type Variables)
  2. Khoi tao Rang buoc (Constraint Generation)
  3. Thuat toan Hop nhat (Unification)
  4. Kiem dinh De quy (Occurs-check)
"@ -ForegroundColor White

Run-Wclang "examples/demo_ch2_type_checker.wc"

Write-StepHeader "3.3 24 bien the WCType"

Write-Host @"
[Kieu co ban]
  Int, Float, Bool, Char, String, Unit, Never, Unknown

[Kieu tham chieu]
  Ref(&T)       - Borrow bat bien
  MutRef(&mut) - Borrow co the thay doi

[Kieu generic]
  App(Vec<T>), Option<T>, Result<T,E>
  Var(TypeVarId) - Bien kieu cho inference

[Kieu phuc hop]
  Tuple, Fn, Array, Slice, Ptr

[Kieu dac biet]
  Tensor(Vec<usize>), Async, WithLifetime, DynTrait
"@ -ForegroundColor White

# ============================================================
# PHA 4: BORROW CHECKER
# ============================================================
Write-SectionHeader "PHA 4: BORROW CHECKER - Quan ly vung nho tuyet doi"

Write-StepHeader "4.1 Co so ly luan"

Write-Host @"
Borrow Checker la co che phan tich tinh cốt loi
thiet lap nen su an toan ve cua ngon ngu.
He thong nay chung minh tinh hop le toan hoc
cua moi truy xuat bo nho, loai bo 100%
loi vong doi bien tu truoc khi khoi chay.

Diem khac biet voi Garbage Collector:
  - GC: Phat hien loi LUC CHAY (runtime), ton CPU
  - Borrow Checker: Phat hien loi TRUOC KHI CHAY (compile-time)

3 Nguyen ly (Tien de):
  [1] Vong doi doc bang (Ownership)
      Moi gia tri chi co mot Owner duy nhat.
  [2] Tinh doc lap cua Borrow
      Tai bat ky thoi diem: 1 mutable borrow
      HOAC nhieu immutable borrows.
  [3] Gioi han Vong doi (Lifetime)
      lifetime(borrow) phai nam trong lifetime(owner).
"@ -ForegroundColor White

Write-StepHeader "4.2 Cau truc du lieu"

Write-Host @"
struct OwnershipGraph {
    nodes: HashMap<String, OwnerNode>,
    borrows: Vec<Borrow>,
    current_scope: ScopeId
}

struct Borrow {
    borrower: String,   // Tu di vay (vd: r1)
    owner: String,       // Tu cho vay (vd: x)
    kind: BorrowKind,   // Shared | Exclusive
    start_step: usize,   // Buoc bat dau
    end_step: usize,     // Buoc ket thuc
    mutable: bool        // true = mutable
}
"@ -ForegroundColor White

Write-StepHeader "4.3 Luong phan tich 4 buoc"

Write-Host @"
  Buoc 1: So hoa Xung nhịp
    Chia ma nguon thanh tap lenh vi mo roi rac step_i

  Buoc 2: Quet Tinh hieu
    Ghi nhan su kien Tao moi (Alive),
    Phan tach (Moved) vao do thi

  Buoc 3: Kiem soat Vong doi
    Tham dinh thoi gian song tinh cua tham chieu

  Buoc 4: Kiem tra Doc quyen
    Xac thuc tien de loai tru luan giua Doc/Ghi
"@ -ForegroundColor White

Write-StepHeader "4.4 4 lop loi"

Write-Host @"
  UseAfterMove
    Tai di chuyen gia tri, con tro cu van con

  ConflictingBorrow
    Mutable + Immutable cung ton tai cung luc

  MoveWhileBorrowed
    Di chuyen khi con borrow active

  DoubleMutable
    2 kenh ghi dong thoi tren cung dia chi
"@ -ForegroundColor White

Run-Wclang "examples/demo_ch2_borrow_checker.wc"

Write-StepHeader "4.5 Cong thuc toan hoc"

Write-Host @"
Cong thuc chung minh Doc quyen (Exclusivity Axiom):

  forall p, v: ExclusiveBorrow(p,v)
    -> not exists q != p: SharedBorrow(q,v)

  Nghia: Mut borrow va shared borrow khong the
  cung ton tai tai bat ky thoi diem nao.

Day la co so cho EMSE Proof Engine.
"@ -ForegroundColor White

# ============================================================
# BACKEND: SINH MA
# ============================================================
Write-SectionHeader "BACKEND: HE THONG SINH MA NEN TANG"

Write-StepHeader "5.1 Cac Backend ho tro"

Write-Host @"
  Interpreter     -> Doc truc tiep AST, nhanh de phat trien
  JVM Bytecode    -> Bien dich sang bytecode JVM, toc do = Java
  C Generator     -> Sinh ma C thuan, toc do = C
  LLVM JIT       -> Sinh machine code truc tiep (dang phat trien)
  WebAssembly    -> Chay trong trinh duyet (dang phat trien)
"@ -ForegroundColor White

Write-StepHeader "5.2 Lenh tuy chon Backend"

Write-Host @"
  wclang run examples/demo.wc           -- Interpreter (mac dinh)
  wclang compile-jvm examples/demo.wc    -- JVM Bytecode
  wclang compile-c examples/demo.wc      -- C Code Gen
  wclang compile-wasm examples/demo.wc   -- WebAssembly (future)
"@ -ForegroundColor White

Run-Wclang "examples/demo_ch5_backends.wc"

# ============================================================
# AUTO-FIX ENGINE
# ============================================================
Write-SectionHeader "DONG CO TU DONG HOA SUA LOI (LLM Auto-Fix)"

Write-Host @"
WClang di kem module va loi tu dong
thong qua ket noi API voi cac mo hinh
ngon ngu lon (Groq/xAI).

Thay vi chi in ra loi, trinh bien dich
co kha nang noi suy ngon cu cua AST loi,
tu dong dieu chinh logic vay muon
va gui de xuat va loi hoan chinh.

Lenh:
  wclang fix file.wc        -- Rule-based (18+ quy tac)
  wclang fix --ai file.wc   -- LLM-powered
"@ -ForegroundColor White

Run-Wclang "examples/demo_ch3_autofix.wc"

# ============================================================
# POLYGLOT FFI
# ============================================================
Write-SectionHeader "GIAO TIEP DA NGON NGU (Polyglot FFI)"

Write-Host @"
WClang giai quyet van nan phan mang ngon ngu
bang bo phan Giao dien Ham Ngoai (FFI)
ho tro truy xuat den 13 he sinh thai khac nhau
ma khong qua lop truyen thong trung gian nang ne.

13 Ngon ngu:
  Python (PyO3), C (libffi), Java (JNI),
  WASM (wasm-bindgen), Rust, Lua (luaffi),
  Go (cgo), C# (.NET interop), Julia,
  MATLAB, R, Zig, Swift

Cu phap: import <ngon-ngu>:<module> as <alias>

Vi du:
  import python:numpy as np
  import c:\"mylib.h\" as lib
  import java:java.util.HashMap
"@ -ForegroundColor White

Run-Wclang "examples/demo_ch6_polyglot.wc"

# ============================================================
# SO SANH VOI CAC NGON NGU KHAC
# ============================================================
Write-SectionHeader "CHUONG 7: SO SANH VOI CAC NGON NGU KHAC"

Write-Host @"
               | WClang    | Rust     | Python | JS
----------------------------------------------------
Memory Safety | Compile-t | Compile-t | GC     | GC
Performance   | Medium    | High     | Low    | Medium
Type Inference| Co        | Co       | Co     | Co
Generic       | Co        | Co       | Khong  | Co
CV tich hop   | Co        | Khong    | Khong  | Khong
Tensor tich hop| Co        | Ngoai   | Co     | Ngoai
Web DSL       | Co        | Khong    | Khong  | Co
Multi-Backend | Co        | Khong    | Khong  | Khong
Polyglot      | 13 lang  | Han che  | Co     | Khong
EMSE Proof    | Co        | Khong    | Khong  | Khong

WClang vs Rust:
  Giong   : Borrow semantics, ownership, zero-cost
  Khac    : WClang co CV, Tensor, Web DSL, nhieu backend

WClang vs Python:
  Giong   : Type inference, REPL, de viet
  Khac    : WClang compile-time safe, nhanh hon, khong GC
"@ -ForegroundColor White

Run-Wclang "examples/demo_ch7_comparison.wc"

# ============================================================
# TONG KET
# ============================================================
Write-SectionHeader "KET LUAN"

Write-Host @"
WClang mang lai huong tien that toan dien,
giai quyet triet de bai toan phan mang mien
va an toan bo nho trong linh vuc kien truc
phan mem may tinh.

Nho su dung hoa thanh cong co che quan ly
vong doi tinh (Static Borrow Checking) va cac
chung minh toan hoc (Formal Proofs), he thong
khong chi dat chuan bao mat tuyet doi
ma con cung cap moi truong tinh toan nguyen ban
cho Tri tue Nhan tao va Thi giac May tinh.

Trong hanh voi do, WClang van dang tiep tuc
nghien cuu, khac phuc do tre sinh ma so voi
C goc thong qua du an nhung sau LLVM JIT Optimizer.
"@ -ForegroundColor White

Write-Host @"

========================================================
              TAT CA LENH DEU BAT DAU BANG: wclang...
========================================================

  wclang run <file.wc>              -- Chay chuong trinh
  wclang check <file.wc>             -- Kiem tra kieu
  wclang check <file.wc> --explain    -- Xuat Safety Certificate
  wclang fix <file.wc>               -- Sua loi tu dong
  wclang fmt <file.wc>                -- Dinh dang code
  wclang lint <file.wc>               -- Phan tich code
  wclang debug <file.wc>              -- Debug voi breakpoint
  wclang profile <file.wc>            -- Do hieu suat
  wclang repl                          -- Console tuong tac
  wclang compile-jvm <file.wc>        -- JVM Bytecode
  wclang compile-c <file.wc>          -- C Code Gen

========================================================
"@ -ForegroundColor Magenta

Write-Host ""
Write-Host "[HOAN TAT] Script thuyet trinh WClang." -ForegroundColor Green
Write-Host ""
