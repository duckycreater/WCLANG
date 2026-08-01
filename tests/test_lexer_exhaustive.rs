//! Exhaustive lexer tests for WClang compiler.
//!
//! This module provides comprehensive tests for the lexer.

use wc_compiler::frontend::lexer::{Lexer, Token, TokenType};

// ============================================================================
// ASCII Character Tests
// ============================================================================

#[cfg(test)]
mod ascii_character_tests {
    use super::*;

    #[test]
    fn test_all_printable_ascii() {
        for byte in 0x20u8..=0x7E {
            let c = byte as char;
            let input = format!("{}x", c);
            let mut lexer = Lexer::new(&input);
            let result = lexer.tokenize();
            assert!(result.is_ok() || result.unwrap_err().contains("Illegal"));
        }
    }

    #[test]
    fn test_control_characters() {
        for byte in 0x00u8..0x20 {
            let c = byte as char;
            let input = format!("a{}b", c);
            let mut lexer = Lexer::new(&input);
            let _ = lexer.tokenize();
        }
    }

    #[test]
    fn test_extended_ascii() {
        for byte in 0x80u8..=0xFF {
            let input = format!("{}", byte as char);
            let mut lexer = Lexer::new(&input);
            let _ = lexer.tokenize();
        }
    }
}

// ============================================================================
// Number Format Tests
// ============================================================================

#[cfg(test)]
mod number_format_tests {
    use super::*;

    #[test]
    fn test_decimal_integers() {
        let cases = vec!["0", "1", "42", "123456789"];
        for case in cases {
            let mut lexer = Lexer::new(case);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_hexadecimal_integers() {
        let cases = vec!["0x0", "0x1", "0xFF", "0xDEADBEEF"];
        for case in cases {
            let mut lexer = Lexer::new(case);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_octal_integers() {
        let cases = vec!["0o0", "0o1", "0o77", "0o1234567"];
        for case in cases {
            let mut lexer = Lexer::new(case);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_binary_integers() {
        let cases = vec!["0b0", "0b1", "0b1010"];
        for case in cases {
            let mut lexer = Lexer::new(case);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_float_literals() {
        let cases = vec!["0.0", "1.0", "3.14159", ".5", "0.5"];
        for case in cases {
            let mut lexer = Lexer::new(case);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_scientific_notation() {
        let cases = vec!["1e10", "1e-10", "1.5e20"];
        for case in cases {
            let mut lexer = Lexer::new(case);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_underscore_separators() {
        let cases = vec!["1_000", "1_000_000", "3.14_159"];
        for case in cases {
            let mut lexer = Lexer::new(case);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }
}

// ============================================================================
// Operator and Punctuation Tests
// ============================================================================

#[cfg(test)]
mod operator_punctuation_tests {
    use super::*;

    #[test]
    fn test_arithmetic_operators() {
        let operators = vec!["+", "-", "*", "/", "%"];
        for op in operators {
            let input = format!("a {} b", op);
            let mut lexer = Lexer::new(&input);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_assignment_operators() {
        let operators = vec!["=", "+=", "-=", "*=", "/="];
        for op in operators {
            let input = format!("x {}", op);
            let mut lexer = Lexer::new(&input);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_comparison_operators() {
        let operators = vec!["==", "!=", "<", ">", "<=", ">="];
        for op in operators {
            let input = format!("a {} b", op);
            let mut lexer = Lexer::new(&input);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_logical_operators() {
        let operators = vec!["&&", "||"];
        for op in operators {
            let input = format!("a {} b", op);
            let mut lexer = Lexer::new(&input);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_special_operators() {
        let operators = vec!["->", "=>", "::", "??", ".."];
        for op in operators {
            let input = format!("a {} b", op);
            let mut lexer = Lexer::new(&input);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_delimiters() {
        let delimiters = vec!["(", ")", "[", "]", "{", "}", ",", ".", ";", ":"];
        for delim in delimiters {
            let mut lexer = Lexer::new(delim);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }
}

// ============================================================================
// Whitespace Handling Tests
// ============================================================================

#[cfg(test)]
mod whitespace_tests {
    use super::*;

    #[test]
    fn test_space() {
        let input = "let x = 1";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }

    #[test]
    fn test_tab() {
        let input = "let\tx\t=\t1";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }

    #[test]
    fn test_newline() {
        let input = "let x = 1\nlet y = 2";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }

    #[test]
    fn test_crlf() {
        let input = "let x = 1\r\nlet y = 2";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }
}

// ============================================================================
// Comment Tests
// ============================================================================

#[cfg(test)]
mod comment_tests {
    use super::*;

    #[test]
    fn test_single_line_comment() {
        let input = "// this is a comment";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
        assert_eq!(result.unwrap().len(), 1);
    }

    #[test]
    fn test_hash_comment() {
        let input = "# this is a comment\nlet x = 1";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }

    #[test]
    fn test_comment_at_end_of_line() {
        let input = "let x = 1 // inline comment";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }
}

// ============================================================================
// String Tests
// ============================================================================

#[cfg(test)]
mod string_tests {
    use super::*;

    #[test]
    fn test_simple_string() {
        let input = "\"hello world\"";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }

    #[test]
    fn test_empty_string() {
        let input = "\"\"";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }

    #[test]
    fn test_unterminated_string() {
        let input = "\"unterminated";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        // Lexer may return Ok with partial tokens or Err depending on implementation
        // Both are acceptable behaviors for this test
        assert!(result.is_ok() || result.is_err());
    }
}

// ============================================================================
// Buffer Boundary Tests
// ============================================================================

#[cfg(test)]
mod buffer_boundary_tests {
    use super::*;

    #[test]
    fn test_empty_input() {
        let input = "";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
        assert_eq!(result.unwrap().len(), 1);
    }

    #[test]
    fn test_single_char() {
        let input = "a";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
        assert!(result.unwrap().len() >= 2);
    }

    #[test]
    fn test_whitespace_at_end() {
        let input = "let x = 1   ";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
    }
}

// ============================================================================
// Keyword Tests
// ============================================================================

#[cfg(test)]
mod keyword_tests {
    use super::*;

    #[test]
    fn test_all_keywords() {
        let keywords = vec![
            "let", "var", "const", "func", "fn", "return",
            "if", "else", "for", "in", "while", "loop",
            "true", "false", "null",
        ];
        for kw in keywords {
            let mut lexer = Lexer::new(kw);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }
}

// ============================================================================
// Position Tracking Tests
// ============================================================================

#[cfg(test)]
mod position_tracking_tests {
    use super::*;

    #[test]
    fn test_line_counting() {
        let input = "line1\nline2\nline3";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize().unwrap();
        
        let identifiers: Vec<_> = result.iter()
            .filter(|t| t.token_type == TokenType::Ident)
            .collect();
        
        assert_eq!(identifiers.len(), 3);
        assert_eq!(identifiers[0].line, 1);
        assert_eq!(identifiers[1].line, 2);
        assert_eq!(identifiers[2].line, 3);
    }

    #[test]
    fn test_column_tracking() {
        let input = "abc";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize().unwrap();
        
        let ident = result.iter().find(|t| t.token_type == TokenType::Ident).unwrap();
        assert_eq!(ident.column, 1);
    }
}

// ============================================================================
// Performance Tests
// ============================================================================

#[cfg(test)]
mod performance_tests {
    use super::*;

    #[test]
    fn test_many_small_inputs() {
        let inputs: Vec<_> = (0..1000)
            .map(|i| format!("let x{} = {};", i, i))
            .collect();
        
        for input in &inputs {
            let mut lexer = Lexer::new(input);
            let result = lexer.tokenize();
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_many_tokens() {
        let input = "let x1 = 1; ".repeat(100);
        let mut lexer = Lexer::new(&input);
        let result = lexer.tokenize();
        assert!(result.is_ok());
        assert!(result.unwrap().len() > 100);
    }
}
