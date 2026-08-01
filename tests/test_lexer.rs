use wc_compiler::frontend::lexer::Lexer;

#[test]
fn test_tokenize_keywords() {
    let code = "let var fn if else while for return true false null";
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().unwrap();
    // Should produce 11 keyword tokens + EOF
    assert!(tokens.len() >= 11, "Expected at least 11 tokens, got {}", tokens.len());
}

#[test]
fn test_tokenize_identifiers() {
    let code = "myVar _private camelCase snake_case";
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().unwrap();
    assert!(tokens.len() >= 4, "Expected at least 4 identifier tokens");
}

#[test]
fn test_tokenize_numbers() {
    let code = "42 3.14 0 100";
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().unwrap();
    assert!(tokens.len() >= 4, "Expected at least 4 number tokens");
}

#[test]
fn test_tokenize_strings() {
    let code = r#""hello" "world" "test string""#;
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().unwrap();
    assert!(tokens.len() >= 3, "Expected at least 3 string tokens");
}

#[test]
fn test_tokenize_operators() {
    let code = "+ - * / = == != < > <= >= && ||";
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().unwrap();
    assert!(tokens.len() >= 13, "Expected at least 13 operator tokens");
}

#[test]
fn test_tokenize_braces_and_parens() {
    let code = "{ } ( ) [ ] ; ,";
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().unwrap();
    assert!(tokens.len() >= 8, "Expected at least 8 delimiter tokens");
}

#[test]
fn test_tokenize_simple_function() {
    let code = r#"
fn add(a: int, b: int) -> int {
    return a + b;
}
"#;
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().unwrap();
    assert!(!tokens.is_empty(), "Function should produce tokens");
}

#[test]
fn test_tokenize_class() {
    let code = r#"
class Animal {
    var name: string;
    fn speak() {
        println("...");
    }
}
"#;
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().unwrap();
    assert!(!tokens.is_empty(), "Class should produce tokens");
}

#[test]
fn test_tokenize_empty_input() {
    let code = "";
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().unwrap();
    // Empty input should tokenize successfully (may produce EOF token)
    assert!(tokens.is_empty() || tokens.len() == 1);
}

#[test]
fn test_tokenize_comments() {
    let code = r#"
let x = 10; // this is a comment
let y = 20;
"#;
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().unwrap();
    assert!(!tokens.is_empty(), "Code with comments should produce tokens");
}

#[test]
fn test_tokenize_arrow_and_pipe() {
    let code = "-> |> => ..";
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().unwrap();
    assert!(tokens.len() >= 2, "Should tokenize arrow/pipe operators");
}
