//! Pipeline benchmarks: lexer, parser, IR lowering, SSA, optimization.
//!
//! Run with:
//!
//! ```bash
//! cargo bench --bench pipeline
//! ```

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};

use wc_compiler::frontend::lexer::Lexer;
use wc_compiler::frontend::parser::Parser;
use wc_compiler::midend;

const SIMPLE_FN: &str = r#"
    fn add(a: int, b: int) -> int {
        return a + b;
    }
"#;

const MEDIUM_FN: &str = r#"
    fn classify(x: int) -> int {
        if x > 0 {
            return 1;
        } else if x < 0 {
            return -1;
        }
        return 0;
    }

    fn sum_squares(n: int) -> int {
        let mut s = 0;
        for i in 0..n {
            s = s + i * i;
        }
        return s;
    }
"#;

const COMPLEX_FN: &str = r#"
    fn quicksort(arr: Vec<int>, lo: int, hi: int) -> Vec<int> {
        if lo < hi {
            let p = partition(arr, lo, hi);
            arr = quicksort(arr, lo, p - 1);
            arr = quicksort(arr, p + 1, hi);
        }
        return arr;
    }

    fn partition(arr: Vec<int>, lo: int, hi: int) -> int {
        let pivot = arr[hi];
        let mut i = lo - 1;
        for j in lo..hi {
            if arr[j] < pivot {
                i = i + 1;
                let tmp = arr[i];
                arr[i] = arr[j];
                arr[j] = tmp;
            }
        }
        let tmp = arr[i + 1];
        arr[i + 1] = arr[hi];
        arr[hi] = tmp;
        return i + 1;
    }
"#;

fn lex_only(src: &str) {
    let mut lexer = Lexer::new(src);
    let _ = lexer.tokenize();
}

fn lex_parse(src: &str) -> wc_compiler::frontend::ast::Program {
    let mut lexer = Lexer::new(src);
    let tokens = lexer.tokenize().expect("lex");
    let mut parser = Parser::new(tokens);
    parser.parse().expect("parse")
}

fn bench_lex(c: &mut Criterion) {
    let mut group = c.benchmark_group("lexer");
    group.bench_with_input(BenchmarkId::from_parameter("simple"), SIMPLE_FN, |b, src| {
        b.iter(|| lex_only(src));
    });
    group.bench_with_input(BenchmarkId::from_parameter("medium"), MEDIUM_FN, |b, src| {
        b.iter(|| lex_only(src));
    });
    group.bench_with_input(BenchmarkId::from_parameter("complex"), COMPLEX_FN, |b, src| {
        b.iter(|| lex_only(src));
    });
}

fn bench_parse(c: &mut Criterion) {
    let mut group = c.benchmark_group("parser");
    group.bench_with_input(BenchmarkId::from_parameter("simple"), SIMPLE_FN, |b, src| {
        b.iter(|| {
            let _ = lex_parse(src);
        });
    });
    group.bench_with_input(BenchmarkId::from_parameter("medium"), MEDIUM_FN, |b, src| {
        b.iter(|| {
            let _ = lex_parse(src);
        });
    });
}

fn bench_lowering(c: &mut Criterion) {
    let mut group = c.benchmark_group("ir_lowering");
    group.bench_with_input(BenchmarkId::from_parameter("simple"), SIMPLE_FN, |b, src| {
        b.iter(|| {
            let p = lex_parse(src);
            let _ = midend::lowering::lower_program(&p);
        });
    });
    group.bench_with_input(BenchmarkId::from_parameter("medium"), MEDIUM_FN, |b, src| {
        b.iter(|| {
            let p = lex_parse(src);
            let _ = midend::lowering::lower_program(&p);
        });
    });
}

fn bench_ssa(c: &mut Criterion) {
    let mut group = c.benchmark_group("ssa_construction");
    group.bench_with_input(BenchmarkId::from_parameter("medium"), MEDIUM_FN, |b, src| {
        b.iter(|| {
            let p = lex_parse(src);
            let ir = midend::lowering::lower_program(&p);
            for func in &ir.functions {
                let _ = midend::ssa::build_ssa(func);
            }
        });
    });
}

fn bench_optimize(c: &mut Criterion) {
    let mut group = c.benchmark_group("ir_optimize");
    group.bench_with_input(BenchmarkId::from_parameter("medium"), MEDIUM_FN, |b, src| {
        b.iter(|| {
            let p = lex_parse(src);
            let ir = midend::lowering::lower_program(&p);
            for func in ir.functions {
                let _ = midend::optimize::optimize_function(&func);
            }
        });
    });
}

criterion_group!(
    benches,
    bench_lex,
    bench_parse,
    bench_lowering,
    bench_ssa,
    bench_optimize,
);
criterion_main!(benches);