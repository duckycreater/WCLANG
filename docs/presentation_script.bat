@echo off
REM ============================================================
REM WCLANG - BATCH SCRIPT THUYET TRINH
REM Theo cau truc: wclang_report_v2.tex
REM Tac gia: Nguyen Minh Duc
REM Phien ban: v0.5.0
REM ============================================================

setlocal enabledelayedexpansion

echo.
echo ========================================================
echo      WCLANG - SCRIPT THUYET TRINH
echo      Theo cau truc: wclang_report_v2.tex
echo      Tac gia: Nguyen Minh Duc
echo      Phien ban: v0.5.0
echo ========================================================
echo.

REM Kiem tra WClang da duoc build
echo [BUILD] Kiem tra WClang...
cargo build --release --quiet 2>nul
if errorlevel 1 (
    echo [ERROR] Build that bai. Kiem tra Rust toolchain.
    exit /b 1
)
echo [OK] Build thanh cong.
echo.

REM ============================================================
REM CHUONG 1: GIOI THIEU TONG QUAN
REM ============================================================
echo ========================================================
echo CHUONG 1: GIOI THIEU TONG QUAN
echo ========================================================
echo.

echo --- 1.1 WClang la gi? - Demo Tinh nang Tong quan ---
echo [GIAI THICH] Chay examples/showcase_v3.wc
echo [COMMAND] wclang run examples/showcase_v3.wc
cargo run --quiet --release --bin wc -- run examples/showcase_v3.wc 2>nul || echo [SKIP] File khong ton tai
echo.

REM ============================================================
REM CHUONG 2: KIEN TRUC HE THONG
REM ============================================================
echo ========================================================
echo CHUONG 2: KIEN TRUC HE THONG
echo ========================================================
echo.

echo --- 2.1 Pipeline bien dich (chi giai thich) ---
echo.
echo GIAI THICH LUU DO:
echo   source.wc
echo      ^- v
echo   [1] LEXER         --^ Chuyen chuoi thanh danh sach Token
echo      ^- v
echo   [2] PARSER        --^ Chuyen Token thanh Cay AST
echo      ^- v
echo   [3] TYPE CHECKER   --^ Kiem tra tinh nhat quan kieu
echo      ^- v
echo   [4] BORROW CHECKER --^ Phat hien loi bo nho
echo      ^- v
echo   [EMSE PROOF ENGINE] --^ Sinh Safety Certificate (tuy chon)
echo      ^- v
echo   [5] BACKEND       --^ Sinh ma thuc thi (Interpreter/JVM/C)
echo.

echo --- 2.2 Lexer - Phan tich tu vung ---
echo [GIAI THICH] Lexer quet 1-1 ky tu, gom thanh token
echo [COMMAND] wclang run examples/add.wc
cargo run --quiet --release --bin wc -- run examples/add.wc 2>nul || echo [SKIP]
echo.

echo --- 2.3 Parser - Phan tich cu phap ---
echo [GIAI THICH] Parser xu ly nhieu cau truc: func, let, match
echo [COMMAND] wclang run examples/showcase_v3.wc
cargo run --quiet --release --bin wc -- run examples/showcase_v3.wc 2>nul || echo [SKIP]
echo.

echo --- 2.4 Type Checker - Kiem tra kieu tu dong ---
echo [GIAI THICH] Type Checker tu dong suy ra kieu (Hindley-Milner)
echo [COMMAND] wclang check examples/showcase_v3.wc
cargo run --quiet --release --bin wc -- check examples/showcase_v3.wc 2>nul || echo [SKIP]
echo.

echo --- 2.5 Borrow Checker - Kiem tra bo nho ---
echo [GIAI THICH] Borrow Checker dam bao an toan bo nho tai compile-time
echo [COMMAND] wclang run examples/demo_borrow.wc
cargo run --quiet --release --bin wc -- run examples/demo_borrow.wc 2>nul || echo [SKIP]
echo.

echo --- 2.6 EMSE Proof Engine - Safety Certificate ---
echo [GIAI THICH] Sinh Safety Certificate co the kiem chung bang may
echo [COMMAND] wclang check examples/showcase_v3.wc --explain
cargo run --quiet --release --bin wc -- check examples/showcase_v3.wc --explain 2>nul || echo [SKIP]
echo.

REM ============================================================
REM CHUONG 3: TINH NANG NOI BAT
REM ============================================================
echo ========================================================
echo CHUONG 3: TINH NANG NOI BAT
echo ========================================================
echo.

echo --- 3.1 Computer Vision ---
echo [GIAI THICH] Xu ly anh: resize, grayscale, blur, edge_detection, threshold
echo [GIAI THICH] Khong can OpenCV! Dung thu vien image cua Rust
echo [COMMAND] wclang run examples/test_cv.wc
cargo run --quiet --release --bin wc -- run examples/test_cv.wc 2>nul || echo [SKIP]
echo.

echo --- 3.2 Tensor & AI ---
echo [GIAI THICH] Tinh toan tensor + autograd + deep learning layers
echo [GIAI THICH] Khong can PyTorch/TensorFlow!
echo [COMMAND] wclang run examples/test_cv.wc
cargo run --quiet --release --bin wc -- run examples/test_cv.wc 2>nul || echo [SKIP]
echo.

echo --- 3.3 Async Runtime ---
echo [GIAI THICH] Async/await xay dung tren Tokio
echo [COMMAND] wclang run examples/async_demo.wc
cargo run --quiet --release --bin wc -- run examples/async_demo.wc 2>nul || echo [SKIP]
echo.

REM ============================================================
REM CHUONG 4: HE SINH THAI VA CONG CU
REM ============================================================
echo ========================================================
echo CHUONG 4: HE SINH THAI VA CONG CU
echo ========================================================
echo.

echo --- 4.1 REPL ---
echo [GIAI THICH] REPL: Console tuong tac truc tiep
echo [COMMAND] wclang repl
echo [GHI CHU] Trong thuc te, chay 'wclang repl' roi go lenh truc tiep
echo    moi lenh deu bat dau bang 'wclang'
echo.

echo --- 4.2 Formatter ---
echo [GIAI THICH] Formatter: dinh dang code tu dong
echo [COMMAND] wclang fmt file.wc
echo.

echo --- 4.3 Linter ---
echo [GIAI THICH] Linter: phat hien code smell
echo [COMMAND] wclang lint file.wc
echo.

echo --- 4.4 Debugger ---
echo [GIAI THICH] Debugger: debug voi breakpoint, step, print
echo [COMMAND] wclang debug file.wc
echo.

echo --- 4.5 Profiler ---
echo [GIAI THICH] Profiler: do hieu suat, xuat flamegraph
echo [COMMAND] wclang profile file.wc --output=profile.json
echo.

echo --- 4.6 AI Agent ---
echo [GIAI THICH] AI Agent: tro ly AI viet code
echo [COMMAND] wclang agent "Viet ham tinh fibonacci"
echo.

REM ============================================================
REM CHUONG 5: MULTIPLE BACKENDS
REM ============================================================
echo ========================================================
echo CHUONG 5: MULTIPLE BACKENDS
echo ========================================================
echo.

echo --- 5.1 Interpreter (default) ---
echo [COMMAND] wclang run examples/showcase_v3.wc
cargo run --quiet --release --bin wc -- run examples/showcase_v3.wc 2>nul || echo [SKIP]
echo.

echo --- 5.2 JVM Backend ---
echo [GIAI THICH] Bien dich sang bytecode JVM, toc do ngang Java
echo [COMMAND] wclang compile-jvm file.wc
echo.

echo --- 5.3 C Backend ---
echo [GIAI THICH] Sinh ma C thuan, toc do ngang C
echo [COMMAND] wclang compile-c file.wc
echo.

REM ============================================================
REM CHUONG 6: POLYGLOT ENGINE
REM ============================================================
echo ========================================================
echo CHUONG 6: POLYGLOT ENGINE
echo ========================================================
echo.

echo --- 6.1 Polyglot - Goi ham tu 13 ngon ngu ---
echo [GIAI THICH] Polyglot Engine: goi ham tu 13 ngon ngu
echo    Python (PyO3), C (libffi), Java (JNI), WASM (wasm-bindgen)
echo    Rust, Lua, Go, C#, Julia, MATLAB, R, Zig, Swift
echo.
echo Vi du:
echo   import python:numpy as np
echo   import c:"mylib.h" as lib
echo   import java:java.util.HashMap
echo   import wasm:"module.wasm" as wasm_mod
echo.

REM ============================================================
REM TONG KET
REM ============================================================
echo.
echo ========================================================
echo TONG KET - CAC LENH wclang...
echo ========================================================
echo.
echo Tat ca cac lệnh deu bat dau bang: wclang
echo.
echo   wclang run           - Chay chuong trinh (Interpreter)
echo   wclang check         - Kiem tra kieu
echo   wclang check --explain - Xuat Safety Certificate
echo   wclang fix           - Tu dong sua loi (rule-based)
echo   wclang fix --ai      - Tu dong sua loi (LLM)
echo   wclang fmt           - Dinh dang code
echo   wclang lint          - Phan tich code
echo   wclang debug         - Debug voi breakpoint
echo   wclang profile       - Do hieu suat
echo   wclang compile-jvm   - Bien dich sang JVM
echo   wclang compile-c     - Bien dich sang C
echo   wclang repl          - Console tuong tac
echo   wclang lower         - Xuat IR
echo   wclang test          - Chay bo test
echo.
echo Moi nguoi deu co the kiem chung tinh an toan bo nho
echo cua bat ky chuong trinh WClang nao bang Safety Certificate!
echo.
echo Ma nguon: github.com/minhducck/WClang
echo Tai lieu: docs/wclang_report_v2.tex
echo Script:    docs/presentation_script.ps1
echo.
echo ========================================================
echo [HOAN TAT] Script thuyet trinh WClang
echo ========================================================
