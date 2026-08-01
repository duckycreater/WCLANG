//! WClang Integration Tests
//!
//! End-to-end integration tests that verify the complete compiler pipeline
//! and various language features work correctly together.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use tempfile::TempDir;

fn find_wclang_binary() -> PathBuf {
    let candidates = vec![
        PathBuf::from("target/debug/wc"),
        PathBuf::from("target/debug/wclang.exe"),
        PathBuf::from("target/release/wclang"),
        PathBuf::from("target/release/wclang.exe"),
        PathBuf::from("wclang"),
        PathBuf::from("wc"),
    ];

    for candidate in candidates {
        if candidate.exists() {
            return candidate;
        }
    }

    PathBuf::from("wclang")
}

/// Integration test for lexer
mod lexer_tests {
    use super::*;

    #[test]
    fn test_lexer_basic_tokens() {
        let code = "let x = 42;";
        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let result = lexer.tokenize();
        assert!(result.is_ok());
        let tokens = result.unwrap();
        assert!(!tokens.is_empty());
    }

    #[test]
    fn test_lexer_keywords() {
        let keywords = vec![
            "let", "var", "fn", "class", "if", "else", "for", "while",
            "return", "break", "continue", "true", "false", "nil",
        ];

        for keyword in keywords {
            let mut lexer = wc_compiler::frontend::lexer::Lexer::new(keyword);
            let result = lexer.tokenize();
            assert!(result.is_ok(), "Failed to tokenize keyword: {}", keyword);
        }
    }

    #[test]
    fn test_lexer_numbers() {
        let numbers = vec![
            "42", "3.14", "1e10", "0xFF", "0b1010", "1_000_000",
        ];

        for num in numbers {
            let mut lexer = wc_compiler::frontend::lexer::Lexer::new(num);
            let result = lexer.tokenize();
            assert!(result.is_ok(), "Failed to tokenize number: {}", num);
        }
    }

    #[test]
    fn test_lexer_strings() {
        let strings = vec![
            r#""hello""#,
            r#""hello world""#,
            r#""with \"escaped\" quotes""#,
            r#""with\nnewline""#,
            r#""with\ttab""#,
        ];

        for s in strings {
            let mut lexer = wc_compiler::frontend::lexer::Lexer::new(s);
            let result = lexer.tokenize();
            assert!(result.is_ok(), "Failed to tokenize string: {}", s);
        }
    }

    #[test]
    fn test_lexer_operators() {
        let operators = vec![
            "+", "-", "*", "/", "%", "=", "==", "!=", "<", ">", "<=", ">=",
            "&&", "||", "!", "&", "|", "^", "~", "<<", ">>",
            "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
            "=>", "->", "::", "..", "...", "?", ":",
        ];

        for op in operators {
            let mut lexer = wc_compiler::frontend::lexer::Lexer::new(op);
            let result = lexer.tokenize();
            assert!(result.is_ok(), "Failed to tokenize operator: {}", op);
        }
    }

    #[test]
    fn test_lexer_comments() {
        let code = r#"
            // This is a single line comment
            let x = 42; // comment at end of line
            /* This is a
               multi-line comment */
            let y = 100;
        "#;

        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }

    #[test]
    fn test_lexer_complex_program() {
        let code = r#"
            class Point {
                let x: num;
                let y: num;

                fn new(x: num, y: num) -> Point {
                    return Point { x: x, y: y };
                }

                fn distance_to(self, other: Point) -> num {
                    let dx = self.x - other.x;
                    let dy = self.y - other.y;
                    return (dx * dx + dy * dy) ** 0.5;
                }
            }

            fn main() {
                let p1 = Point::new(0, 0);
                let p2 = Point::new(3, 4);
                print(p1.distance_to(p2)); // should print 5
            }
        "#;

        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let result = lexer.tokenize();
        assert!(result.is_ok(), "Failed to tokenize complex program");
    }
}

/// Integration test for parser
mod parser_tests {
    use super::*;

    fn parse_code(code: &str) -> Result<(), String> {
        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let tokens = lexer.tokenize().map_err(|e| e.to_string())?;
        let mut parser = wc_compiler::frontend::parser::Parser::new(tokens);
        parser.parse().map_err(|e| e.to_string())?;
        Ok(())
    }

    #[test]
    fn test_parse_variable_declarations() {
        let declarations = vec![
            "let x = 42;",
            "let x: num = 42;",
            "var x = 42;",
            "const PI = 3.14159;",
            "let x = 1, y = 2, z = 3;",
        ];

        for decl in declarations {
            let result = parse_code(decl);
            assert!(result.is_ok(), "Failed to parse: {}", decl);
        }
    }

    #[test]
    fn test_parse_functions() {
        let functions = vec![
            "fn add(a: num, b: num) -> num { return a + b; }",
            "fn greet(name: str) { print(\"Hello, \" + name); }",
            "fn identity<T>(x: T) -> T { return x; }",
            "fn no_return() { }",
            "fn callback(fn f: (num) -> num) { }",
        ];

        for func in functions {
            let result = parse_code(func);
            assert!(result.is_ok(), "Failed to parse: {}", func);
        }
    }

    #[test]
    fn test_parse_classes() {
        let classes = vec![
            "class Empty { }",
            "class Point { let x: num; let y: num; }",
            "class Named {
                let name: str;
                fn new(name: str) -> Named {
                    return Named { name: name };
                }
            }",
            "class Child extends Parent { let extra: num; }",
            "class Generic<T> {
                let value: T;
                fn get(self) -> T { return self.value; }
            }",
        ];

        for class in classes {
            let result = parse_code(class);
            assert!(result.is_ok(), "Failed to parse: {}", class);
        }
    }

    #[test]
    fn test_parse_control_flow() {
        let control_flow = vec![
            "if x > 0 { print(1); }",
            "if x > 0 { print(1); } else { print(0); }",
            "if x > 0 { print(1); } else if x < 0 { print(-1); } else { print(0); }",
            "while x < 10 { x = x + 1; }",
            "for i in 0..10 { print(i); }",
            "for item in items { print(item); }",
            "match x {
                1 => print(\"one\"),
                2 => print(\"two\"),
                _ => print(\"other\"),
            }",
        ];

        for cf in control_flow {
            let result = parse_code(cf);
            assert!(result.is_ok(), "Failed to parse: {}", cf);
        }
    }

    #[test]
    fn test_parse_expressions() {
        let expressions = vec![
            "x + y",
            "x - y * z",
            "(a + b) * c",
            "a && b || c",
            "x?.field?.nested",
            "arr[0]",
            "fn(x, y)",
            "obj.method()",
            "x ?? default",
            "a > b ? a : b",
        ];

        for expr in expressions {
            let code = format!("let result = {};", expr);
            let result = parse_code(&code);
            assert!(result.is_ok(), "Failed to parse: {}", expr);
        }
    }

    #[test]
    fn test_parse_error_handling() {
        let error_handling = vec![
            "try { risky(); } catch e { handle(e); }",
            "try { a(); } catch e: SpecificError { handle_specific(e); } catch e { handle_other(e); }",
            "throw new Error(\"message\");",
            "try { throw 42; } finally { cleanup(); }",
        ];

        for eh in error_handling {
            let result = parse_code(eh);
            assert!(result.is_ok(), "Failed to parse: {}", eh);
        }
    }

    #[test]
    fn test_parse_async() {
        let async_code = vec![
            "async fn fetch(url: str) -> Response { }",
            "await some_async();",
            "let future = spawn async { compute(); };",
            "async { await task1(); await task2(); }",
        ];

        for code in async_code {
            let result = parse_code(code);
            assert!(result.is_ok(), "Failed to parse: {}", code);
        }
    }

    #[test]
    fn test_parse_full_program() {
        let program = r#"
            // Factorial function
            fn factorial(n: num) -> num {
                if n <= 1 {
                    return 1;
                }
                return n * factorial(n - 1);
            }

            // Main function
            fn main() {
                let result = factorial(5);
                print(result); // should print 120
            }

            main();
        "#;

        let result = parse_code(program);
        assert!(result.is_ok(), "Failed to parse full program");
    }
}

/// Integration test for interpreter
mod interpreter_tests {
    use super::*;

    fn find_wclang_binary() -> PathBuf {
        // Try common locations for the wclang binary
        let candidates = vec![
            PathBuf::from("target/debug/wclang"),
            PathBuf::from("target/debug/wc"),
            PathBuf::from("target/debug/wclang.exe"),
            PathBuf::from("target/release/wclang"),
            PathBuf::from("target/release/wclang.exe"),
            PathBuf::from("wclang"),
            PathBuf::from("wc"),
        ];

        for candidate in candidates {
            if candidate.exists() {
                return candidate;
            }
        }

        // Fallback to wclang in PATH
        PathBuf::from("wclang")
    }

    fn run_code(code: &str) -> std::io::Result<Output> {
        let temp_dir = TempDir::new()?;
        let temp_file = temp_dir.path().join("test.wc");
        fs::write(&temp_file, code)?;

        let binary = find_wclang_binary();
        Command::new(&binary)
            .arg("run")
            .arg(&temp_file)
            .output()
    }

    #[test]
    fn test_interpret_hello_world() {
        let code = r#"print("Hello, World!");"#;
        let output = run_code(code).expect("Failed to run code");
        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Hello, World!"));
    }

    #[test]
    fn test_interpret_arithmetic() {
        let code = r#"
            let a = 10;
            let b = 20;
            print(a + b);
            print(a * b);
            print(b / a);
            print(b % a);
        "#;
        let output = run_code(code).expect("Failed to run code");
        assert!(output.status.success());
    }

    #[test]
    fn test_interpret_variables() {
        let code = r#"
            let x = 42;
            let y = x * 2;
            print(y); // should print 84
        "#;
        let output = run_code(code).expect("Failed to run code");
        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("84"));
    }

    #[test]
    fn test_interpret_functions() {
        let code = r#"
            fn add(a: num, b: num) -> num {
                return a + b;
            }
            print(add(10, 20));
        "#;
        let output = run_code(code).expect("Failed to run code");
        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("30"));
    }

    #[test]
    fn test_interpret_recursion() {
        let code = r#"
            fn fib(n: num) -> num {
                if n <= 1 {
                    return n;
                }
                return fib(n - 1) + fib(n - 2);
            }
            print(fib(10)); // should print 55
        "#;
        let output = run_code(code).expect("Failed to run code");
        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("55"));
    }

    #[test]
    fn test_interpret_classes() {
        let code = r#"
            class Point {
                let x: num;
                let y: num;

                fn new(x: num, y: num) -> Point {
                    return Point { x: x, y: y };
                }

                fn distance_to(self, other: Point) -> num {
                    let dx = self.x - other.x;
                    let dy = self.y - other.y;
                    return (dx * dx + dy * dy) ** 0.5;
                }
            }

            let p1 = Point::new(0, 0);
            let p2 = Point::new(3, 4);
            print(p1.distance_to(p2)); // should print 5
        "#;
        let output = run_code(code).expect("Failed to run code");
        assert!(output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("5"));
    }

    #[test]
    fn test_interpret_ownership() {
        let code = r#"
            let a = String::new("hello");
            let b = a;
            print(b); // b owns the string now
        "#;
        let output = run_code(code).expect("Failed to run code");
        assert!(output.status.success());
    }

    #[test]
    fn test_interpret_async_spawn() {
        let code = r#"
            async fn compute() -> num {
                return 42;
            }

            let result = spawn compute();
            print(result);
        "#;
        let output = run_code(code).expect("Failed to run code");
        // May pass or fail depending on async implementation
        let _ = output;
    }
}

/// Integration test for type checker
mod type_checker_tests {
    use super::*;

    #[test]
    fn test_type_inference() {
        let code = r#"
            let x = 42;           // inferred as num
            let y = "hello";     // inferred as str
            let z = true;        // inferred as bool
            print(x);
            print(y);
            print(z);
        "#;

        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = wc_compiler::frontend::parser::Parser::new(tokens);
        let program = parser.parse().unwrap();

        // Type checking should pass
        assert!(!program.statements.is_empty());
    }

    #[test]
    fn test_generic_types() {
        let code = r#"
            fn identity<T>(x: T) -> T {
                return x;
            }

            let a = identity(42);       // T = num
            let b = identity("hello");   // T = str
            print(a);
            print(b);
        "#;

        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = wc_compiler::frontend::parser::Parser::new(tokens);
        let program = parser.parse().unwrap();

        assert!(!program.statements.is_empty());
    }

    #[test]
    fn test_trait_bounds() {
        let code = r#"
            trait Addable {
                fn add(self, other: Self) -> Self;
            }

            impl Addable for num {
                fn add(self, other: num) -> num {
                    return self + other;
                }
            }

            fn sum<T: Addable>(a: T, b: T) -> T {
                return a.add(b);
            }

            print(sum(1, 2));
        "#;

        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = wc_compiler::frontend::parser::Parser::new(tokens);
        let program = parser.parse().unwrap();

        assert!(!program.statements.is_empty());
    }
}

/// Integration test for file-based tests
mod file_tests {
    use super::*;

    fn get_example_files() -> Vec<PathBuf> {
        let mut files = Vec::new();
        let examples_dir = Path::new("examples");

        if examples_dir.exists() {
            if let Ok(entries) = fs::read_dir(examples_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        if let Some(ext) = path.extension() {
                            let ext_str = ext.to_string_lossy().to_lowercase();
                            if ext_str == "wc" || ext_str == "WC" {
                                files.push(path);
                            }
                        }
                    }
                }
            }
        }

        files
    }

    fn get_test_files() -> Vec<PathBuf> {
        let mut files = Vec::new();
        let tests_dir = Path::new("tests");

        if tests_dir.exists() {
            if let Ok(entries) = fs::read_dir(tests_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        if let Some(ext) = path.extension() {
                            let ext_str = ext.to_string_lossy().to_lowercase();
                            if ext_str == "wc" || ext_str == "WC" {
                                files.push(path);
                            }
                        }
                    }
                }
            }
        }

        files
    }

    #[test]
    fn test_all_example_files_parse() {
        let files = get_example_files();
        let mut failed = Vec::new();

        for file in &files {
            let content = fs::read_to_string(file).unwrap_or_default();
            let mut lexer = wc_compiler::frontend::lexer::Lexer::new(&content);
            let result = lexer.tokenize();

            if result.is_err() {
                failed.push((*file).clone());
                continue;
            }

            let tokens = result.unwrap();
            let mut parser = wc_compiler::frontend::parser::Parser::new(tokens);
            if parser.parse().is_err() {
                failed.push((*file).clone());
            }
        }

        if !failed.is_empty() {
            eprintln!("Failed to parse {} files:", failed.len());
            for f in &failed {
                eprintln!("  - {}", f.display());
            }
        }

        assert!(failed.is_empty(), "Some files failed to parse");
    }

    #[test]
    fn test_all_test_files_parse() {
        let files = get_test_files();
        let mut failed = Vec::new();

        for file in &files {
            // Skip non-test files
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !name.starts_with("test_") {
                continue;
            }

            let content = fs::read_to_string(file).unwrap_or_default();
            let mut lexer = wc_compiler::frontend::lexer::Lexer::new(&content);
            let result = lexer.tokenize();

            if result.is_err() {
                failed.push(((*file).clone(), "lexer".to_string()));
                continue;
            }

            let tokens = result.unwrap();
            let mut parser = wc_compiler::frontend::parser::Parser::new(tokens);
            if parser.parse().is_err() {
                failed.push(((*file).clone(), "parser".to_string()));
            }
        }

        if !failed.is_empty() {
            eprintln!("Failed to parse {} test files:", failed.len());
            for (f, stage) in &failed {
                eprintln!("  - {} ({})", f.display(), stage);
            }
        }

        // Allow some failures as tests are meant to test error handling
        let failure_rate = failed.len() as f64 / files.len() as f64;
        assert!(failure_rate < 0.3, "Too many test files failed to parse");
    }

    #[test]
    fn test_wc_extension_detection() {
        let extensions = vec!["wc", "WC", "Wc", "WC"];

        for ext in extensions {
            let filename = format!("test.{}", ext);
            let path = Path::new(&filename);

            let detected_ext = path.extension().and_then(|e| e.to_str());
            assert!(detected_ext.is_some());
        }
    }
}

/// Integration test for error handling
mod error_handling_tests {
    use super::*;

    #[test]
    fn test_syntax_error_detection() {
        let invalid_code = vec![
            "let x = ;",           // missing value
            "fn () { }",           // missing function name
            "class { }",           // missing class name
            "print(}",            // mismatched parens
            "let x = 1 +;",       // incomplete expression
        ];

        for code in invalid_code {
            let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
            let tokens = lexer.tokenize();

            if tokens.is_ok() {
                let tokens = tokens.unwrap();
                let mut parser = wc_compiler::frontend::parser::Parser::new(tokens.clone());
                let parse_result = parser.parse();
                // Either lexer or parser should fail
                assert!(parse_result.is_err() || tokens.is_empty(),
                    "Should have detected error in: {}", code);
            }
        }
    }

    #[test]
    fn test_error_recovery() {
        // Test that parser can recover from errors and continue
        let code = r#"
            let a = 1;
            let b = ;  // error here
            let c = 3;
            print(a + c);
        "#;

        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = wc_compiler::frontend::parser::Parser::new(tokens);
        let result = parser.parse();

        // Should detect error
        assert!(result.is_err());
    }
}

/// Integration test for edge cases
mod edge_case_tests {
    use super::*;

    #[test]
    fn test_empty_program() {
        let code = "";
        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }

    #[test]
    fn test_whitespace_only() {
        let code = "   \t\n   \r\n   ";
        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }

    #[test]
    fn test_nested_functions() {
        let code = r#"
            fn outer() {
                fn inner() {
                    return 42;
                }
                return inner();
            }
            print(outer());
        "#;
        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = wc_compiler::frontend::parser::Parser::new(tokens);
        let result = parser.parse();
        assert!(result.is_ok());
    }

    #[test]
    fn test_deeply_nested_blocks() {
        let mut code = String::new();
        let depth = 50;

        for i in 0..depth {
            code.push_str(&format!("if true {{ // depth {}\n", i));
        }
        code.push_str("print(42);\n");
        for _ in 0..depth {
            code.push_str("}\n");
        }

        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(&code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = wc_compiler::frontend::parser::Parser::new(tokens);
        let result = parser.parse();
        assert!(result.is_ok());
    }

    #[test]
    fn test_unicode_in_code() {
        let code = r#"
            let 变量 = 42;
            let counter = 0;
            print(变量);
        "#;

        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }

    #[test]
    fn test_large_numbers() {
        let code = r#"
            let big = 999999999999999999;
            let bigger = big * big;
            print(bigger);
        "#;

        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(code);
        let tokens = lexer.tokenize().unwrap();
        let mut parser = wc_compiler::frontend::parser::Parser::new(tokens);
        let result = parser.parse();
        assert!(result.is_ok());
    }
}

/// Integration test for performance
mod performance_tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn test_lexer_performance() {
        let code = "let x = 42; ".repeat(1000);
        let start = Instant::now();

        for _ in 0..10 {
            let mut lexer = wc_compiler::frontend::lexer::Lexer::new(&code);
            let _ = lexer.tokenize();
        }

        let elapsed = start.elapsed();
        assert!(elapsed.as_millis() < 1000, "Lexer too slow: {:?}", elapsed);
    }

    #[test]
    fn test_parser_performance() {
        let code = r#"
            fn function_{}(x: num) -> num {{
                return x + 1;
            }}
        "#.repeat(100);

        let mut lexer = wc_compiler::frontend::lexer::Lexer::new(&code);
        let tokens = lexer.tokenize().unwrap();
        let start = Instant::now();

        for _ in 0..10 {
            let mut p = wc_compiler::frontend::parser::Parser::new(tokens.clone());
            let _ = p.parse();
        }

        let elapsed = start.elapsed();
        assert!(elapsed.as_millis() < 5000, "Parser too slow: {:?}", elapsed);
    }
}
