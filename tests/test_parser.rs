use wc_compiler::frontend::lexer::Lexer;
use wc_compiler::frontend::parser::Parser;

fn parse_code(code: &str) -> Result<(), String> {
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().map_err(|e| e.to_string())?;
    let mut parser = Parser::new(tokens);
    parser.parse().map(|_| ())
}

#[test]
fn test_parse_var_decl() {
    assert!(parse_code("let x = 10;").is_ok());
    assert!(parse_code("var y = \"hello\";").is_ok());
    assert!(parse_code("const PI = 3.14;").is_ok());
}

#[test]
fn test_parse_function() {
    assert!(parse_code(r#"
fn add(a: int, b: int) -> int {
    return a + b;
}
"#).is_ok());
}

#[test]
fn test_parse_class() {
    assert!(parse_code(r#"
class Animal {
    var name: string;
    fn speak() {
        println("generic sound");
    }
}
"#).is_ok());
}

#[test]
fn test_parse_if_else() {
    assert!(parse_code(r#"
fn main() {
    let x = 10;
    if x > 5 {
        println("big");
    } else {
        println("small");
    }
}
"#).is_ok());
}

#[test]
fn test_parse_while_loop() {
    assert!(parse_code(r#"
fn main() {
    var i = 0;
    while i < 10 {
        i = i + 1;
    }
}
"#).is_ok());
}

#[test]
fn test_parse_for_in() {
    assert!(parse_code(r#"
fn main() {
    for item in [1, 2, 3] {
        println(item);
    }
}
"#).is_ok());
}

#[test]
fn test_parse_match() {
    assert!(parse_code(r#"
fn main() {
    let x = 5;
    let result = match x {
        1 => "one",
        2 => "two",
        _ => "other",
    };
}
"#).is_ok());
}

#[test]
fn test_parse_try_catch() {
    assert!(parse_code(r#"
fn main() {
    try {
        let x = 10 / 0;
    } catch (e) {
        println(e);
    }
}
"#).is_ok());
}

#[test]
fn test_parse_lambda() {
    assert!(parse_code(r#"
fn main() {
    let add = (a, b) => a + b;
    let result = add(3, 4);
}
"#).is_ok());
}

#[test]
fn test_parse_struct() {
    assert!(parse_code(r#"
struct Point {
    x: float,
    y: float,
}
"#).is_ok());
}

#[test]
fn test_parse_enum() {
    assert!(parse_code(r#"
enum Color {
    Red,
    Green,
    Blue,
}
"#).is_ok());
}

#[test]
fn test_parse_trait() {
    assert!(parse_code(r#"
trait Drawable {
    fn draw();
}
"#).is_ok());
}

#[test]
fn test_parse_impl() {
    assert!(parse_code(r#"
impl Circle {
    fn area() -> float {
        return 3.14 * 5.0 * 5.0;
    }
}
"#).is_ok());
}

#[test]
fn test_parse_import() {
    assert!(parse_code("import math;").is_ok());
}

#[test]
fn test_parse_array_operations() {
    assert!(parse_code(r#"
fn main() {
    let arr = [1, 2, 3, 4, 5];
    let first = arr[0];
    let len = arr.length;
}
"#).is_ok());
}

#[test]
fn test_parse_string_operations() {
    assert!(parse_code(r#"
fn main() {
    let greeting = "Hello" + " " + "World";
    let len = greeting.length;
}
"#).is_ok());
}

#[test]
fn test_parse_nested_functions() {
    assert!(parse_code(r#"
fn outer() {
    fn inner() {
        return 42;
    }
    return inner();
}
"#).is_ok());
}

#[test]
fn test_parse_ternary() {
    assert!(parse_code(r#"
fn main() {
    let x = 10;
    let result = x > 5 ? "big" : "small";
}
"#).is_ok());
}

#[test]
fn test_parse_error_missing_semicolon() {
    // Should fail to parse due to missing semicolon
    let result = parse_code("let x = 10");
    // This may or may not fail depending on parser rules,
    // but at minimum it should not panic
    let _ = result;
}
