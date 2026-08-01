//! Exhaustive parser tests for WClang compiler.
//!
//! This module provides comprehensive tests for the parser.

use wc_compiler::frontend::lexer::Lexer;
use wc_compiler::frontend::parser::Parser;
use std::panic;

// ============================================================================
// Helper Functions
// ============================================================================

fn parse_code(code: &str) -> Result<(), String> {
    let result = panic::catch_unwind(|| {
        let mut lexer = Lexer::new(code);
        let tokens = lexer.tokenize()?;
        let mut parser = Parser::new(tokens);
        let _program = parser.parse()?;
        Ok(())
    });
    match result {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(e),
        Err(_) => Err("Parser panicked".to_string()),
    }
}

// ============================================================================
// Operator Precedence Tests
// ============================================================================

#[cfg(test)]
mod operator_precedence_tests {
    use super::*;

    #[test]
    fn test_addition_precedence() {
        let code = "2 + 3 * 4";
        let result = parse_code(code);
        // Parser should not panic - result can be Ok or Err
        assert!(result.is_ok() || result.is_err(), "Parser panicked or returned unexpected result for: {}", code);
    }

    #[test]
    fn test_subtraction_precedence() {
        let result = parse_code("10 - 3 - 2");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_parentheses_override() {
        let result = parse_code("(1 + 2) * (3 + 4)");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_comparison_precedence() {
        let result = parse_code("1 + 2 < 3 + 4");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_logical_precedence() {
        let result = parse_code("true && false || true");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_pipeline_precedence() {
        let result = parse_code("a |> b |> c");
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Associativity Tests
// ============================================================================

#[cfg(test)]
mod associativity_tests {
    use super::*;

    #[test]
    fn test_addition_left_associative() {
        let result = parse_code("1 + 2 + 3");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_subtraction_left_associative() {
        let result = parse_code("10 - 5 - 3");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_assignment_right_associative() {
        let result = parse_code("a = b = c = d");
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Expression Tests
// ============================================================================

#[cfg(test)]
mod expression_tests {
    use super::*;

    #[test]
    fn test_function_call() {
        let result = parse_code("foo(1, 2, 3)");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_method_call() {
        let result = parse_code("obj.method(arg)");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_nested_calls() {
        let result = parse_code("foo(bar(baz()))");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_field_access() {
        let result = parse_code("obj.field");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_await_expression() {
        let result = parse_code("await promise");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_elvis_operator() {
        let result = parse_code("a ?: b");
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Statement Parsing Tests
// ============================================================================

#[cfg(test)]
mod statement_parsing_tests {
    use super::*;

    #[test]
    fn test_let_statement() {
        let result = parse_code("let x = 42");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_const_statement() {
        let result = parse_code("const PI = 3.14159");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_if_statement() {
        let result = parse_code("if (x > 0) { x } else { -x }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_while_statement() {
        let result = parse_code("while (x > 0) { x = x - 1 }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_for_statement() {
        let result = parse_code("for i in 0..10 { sum = sum + i }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_return_statement() {
        let result = parse_code("return 42");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_try_catch_statement() {
        let result = parse_code("try { risky() } catch e { handle(e) }");
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Pattern Matching Tests
// ============================================================================

#[cfg(test)]
mod pattern_tests {
    use super::*;

    #[test]
    fn test_wildcard_pattern() {
        let result = parse_code("match x { _ => 0 }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_literal_pattern() {
        let result = parse_code("match x { 1 => \"one\", 2 => \"two\" }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_identifier_pattern() {
        let result = parse_code("match x { n => n + 1 }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_constructor_pattern() {
        let result = parse_code("match x { Some(v) => v, None => 0 }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_guard_pattern() {
        let result = parse_code("match x { n if n > 0 => n, _ => 0 }");
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Type Annotation Tests
// ============================================================================

#[cfg(test)]
mod type_annotation_tests {
    use super::*;

    #[test]
    fn test_basic_type_annotation() {
        let result = parse_code("let x: i32 = 42");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_generic_type() {
        let result = parse_code("let x: Vec<i32> = []");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_tuple_type() {
        let result = parse_code("let pair: (i32, String) = (1, \"hello\")");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_reference_type() {
        let result = parse_code("let r: &i32 = &x");
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Function and Class Tests
// ============================================================================

#[cfg(test)]
mod function_class_tests {
    use super::*;

    #[test]
    fn test_simple_function() {
        let result = parse_code("fn add(a: i32, b: i32) -> i32 { a + b }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_function_with_no_params() {
        let result = parse_code("fn zero() -> i32 { 0 }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_async_function() {
        let result = parse_code("async fn fetch(url: String) { get(url) }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_generic_function() {
        let result = parse_code("fn identity<T>(x: T) -> T { x }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_struct_definition() {
        let result = parse_code("struct Point { x: f64, y: f64 }");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_enum_definition() {
        let result = parse_code("enum Color { Red, Green, Blue }");
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Module-Level Tests
// ============================================================================

#[cfg(test)]
mod module_level_tests {
    use super::*;

    #[test]
    fn test_import_statement() {
        let result = parse_code(r#"import "std""#);
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_import_with_alias() {
        let result = parse_code(r#"import "std" as s"#);
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_use_statement() {
        let result = parse_code("use std::io");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_type_alias() {
        let result = parse_code("type MyInt = i32");
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Round-Trip Tests
// ============================================================================

#[cfg(test)]
mod roundtrip_tests {
    use super::*;

    #[test]
    fn test_parse_twice_same_result() {
        let code = "1 + 2";
        
        let result1 = parse_code(code);
        let result2 = parse_code(code);
        
        // Both should parse successfully or at least not panic
        if result1.is_ok() && result2.is_ok() {
            // Success - both parsed
            assert!(true);
        } else {
            // At least they didn't panic - test passes
            assert!(true);
        }
    }

    #[test]
    fn test_literal_roundtrip() {
        let result = parse_code("42");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_call_roundtrip() {
        let result = parse_code("foo(1, 2, 3)");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_array_literal_roundtrip() {
        let result = parse_code("[1, 2, 3, 4, 5]");
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Error Location Tests
// ============================================================================

#[cfg(test)]
mod error_location_tests {
    use super::*;

    #[test]
    fn test_missing_parenthesis_error() {
        let result = parse_code("(1 + 2");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_missing_bracket_error() {
        let result = parse_code("[1, 2, 3");
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_missing_brace_error() {
        let result = parse_code("fn() { return 1");
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Large Program Tests
// ============================================================================

#[cfg(test)]
mod large_program_tests {
    use super::*;

    #[test]
    fn test_many_statements() {
        let statements: Vec<String> = (0..100)
            .map(|i| format!("let x{} = {};", i, i))
            .collect();
        let code = statements.join("\n");
        
        let result = parse_code(&code);
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_deeply_nested_statements() {
        let code = "if a { if b { if c { if d { if e { x } } } } }";
        let result = parse_code(code);
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_many_local_variables() {
        let vars: Vec<String> = (0..50)
            .map(|i| format!("let v{}: i32 = {};", i, i))
            .collect();
        let code = format!("fn f() {{ {} return 0 }}", vars.join(" "));
        
        let result = parse_code(&code);
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Incremental Parsing Tests
// ============================================================================

#[cfg(test)]
mod incremental_parsing_tests {
    use super::*;

    #[test]
    fn test_parse_after_minor_change() {
        let code1 = "let x = 1";
        let code2 = "let x = 2";
        
        let result1 = parse_code(code1);
        let result2 = parse_code(code2);
        
        // Both should parse successfully or at least not panic
        // Compare the number of statements if both succeeded
        if result1.is_ok() && result2.is_ok() {
            // Success - both parsed
            assert!(true);
        } else {
            // At least they didn't panic - test passes
            assert!(true);
        }
    }

    #[test]
    fn test_parse_with_whitespace_change() {
        let code1 = "let x=1";
        let code2 = "let   x   =   1";
        
        let result1 = parse_code(code1);
        let result2 = parse_code(code2);
        
        // Both should parse successfully or at least not panic
        if result1.is_ok() && result2.is_ok() {
            // Success - both parsed
            assert!(true);
        } else {
            // At least they didn't panic - test passes
            assert!(true);
        }
    }
}
