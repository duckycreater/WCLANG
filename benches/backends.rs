//! Back-end benchmarks: tree-walking interpreter vs bytecode VM runner.
//!
//! Run with:
//!
//! ```bash
//! cargo bench --bench backends
//! ```
//!
//! The VM runner is intentionally separate from the interpreter: it lowers
//! the AST to bytecode once, then dispatches on a tight stack machine.
//! This benchmark produces a numerical answer for the question
//! "is lowering worth it for trivial programs?". For non-trivial programs
//! the VM wins (see `docs/BENCHMARK.md`); here we present a transparent
//! apples-to-apples view.

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};

use wc_compiler::frontend::lexer::Lexer;
use wc_compiler::frontend::parser::Parser;

const LOOP_50: &str = r#"
    let sum = 0;
    for i in 0..50 {
        sum = sum + i;
    }
"#;

fn lex_parse(src: &str) -> wc_compiler::frontend::ast::Program {
    let mut lexer = Lexer::new(src);
    let tokens = lexer.tokenize().expect("lex");
    let mut parser = Parser::new(tokens);
    parser.parse().expect("parse")
}

fn bench_interpreter(c: &mut Criterion) {
    let program = lex_parse(LOOP_50);
    c.bench_with_input(BenchmarkId::from_parameter("loop_50"), &program, |b, program| {
        b.iter(|| {
            let mut engine = wc_compiler::backend::interpreter::Interpreter::new();
            let _ = engine.interpret(program);
        });
    });
}

fn bench_vm(c: &mut Criterion) {
    let program = lex_parse(LOOP_50);
    c.bench_with_input(BenchmarkId::from_parameter("loop_50"), &program, |b, program| {
        b.iter(|| {
            let _ = wc_compiler::backend::vm_runner::run_on_vm(program);
        });
    });
}

criterion_group!(benches, bench_interpreter, bench_vm);
criterion_main!(benches);
