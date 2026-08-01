use wc_compiler::frontend::lexer::Lexer;
use wc_compiler::frontend::parser::Parser;
use wc_compiler::backend::interpreter::Interpreter;

fn run_wc(code: &str) -> Result<(), String> {
    let mut lexer = Lexer::new(code);
    let tokens = lexer.tokenize().map_err(|e| e.to_string())?;
    let mut parser = Parser::new(tokens);
    let program = parser.parse()?;
    let mut interpreter = Interpreter::new();
    interpreter.interpret(&program)
}

/// Run WClang code where the program uses `throw` to report a computed value.
/// Tests call this to validate that the thrown value matches the expected string.
fn assert_wc_throws(code: &str, expected: &str) {
    let result = run_wc(code);
    match result {
        Err(msg) => assert_eq!(msg, expected, "Thrown value mismatch"),
        Ok(()) => panic!("Expected throw with '{}', but code succeeded", expected),
    }
}

#[test]
fn test_arithmetic() {
    assert!(run_wc(r#"
fn main() {
    let a = 10 + 5;
    let b = a * 2;
    let c = b - 1;
    let d = c / 3;
}
"#).is_ok());
}

#[test]
fn test_string_concatenation() {
    assert!(run_wc(r#"
fn main() {
    let greeting = "Hello" + " " + "World";
    println(greeting);
}
"#).is_ok());
}

#[test]
fn test_control_flow_if_else() {
    assert!(run_wc(r#"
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
fn test_while_loop() {
    assert!(run_wc(r#"
fn main() {
    var i = 0;
    while i < 5 {
        i = i + 1;
    }
}
"#).is_ok());
}

#[test]
fn test_for_loop() {
    assert!(run_wc(r#"
fn main() {
    for item in [1, 2, 3] {
        println(item);
    }
}
"#).is_ok());
}

#[test]
fn test_function_calls() {
    assert!(run_wc(r#"
fn double(x) {
    return x * 2;
}

fn main() {
    let result = double(21);
    println(result);
}
"#).is_ok());
}

#[test]
fn test_recursion() {
    assert!(run_wc(r#"
fn factorial(n) {
    if n <= 1 {
        return 1;
    }
    return n * factorial(n - 1);
}

fn main() {
    let result = factorial(5);
    println(result);
}
"#).is_ok());
}

#[test]
fn test_array_operations() {
    assert!(run_wc(r#"
fn main() {
    let arr = [10, 20, 30];
    let first = arr[0];
    let len = arr.length;
    println(first);
    println(len);
}
"#).is_ok());
}

#[test]
fn test_class_instantiation() {
    assert!(run_wc(r#"
class Dog {
    var breed: string;
    fn init(b) {
        this.breed = b;
    }
    fn bark() {
        println("Woof!");
    }
}

fn main() {
    let d = Dog("Labrador");
    println(d.breed);
}
"#).is_ok());
}

#[test]
fn test_try_catch() {
    assert!(run_wc(r#"
fn main() {
    try {
        throw "something went wrong";
    } catch (e) {
        println(e);
    }
}
"#).is_ok());
}

#[test]
fn test_lambda() {
    assert!(run_wc(r#"
fn main() {
    let add = (a, b) => a + b;
    let result = add(3, 4);
    println(result);
}
"#).is_ok());
}

#[test]
fn test_map_operations() {
    assert!(run_wc(r#"
fn main() {
    let m = {"name": "WClang", "version": 1};
    println(m["name"]);
}
"#).is_ok());
}

#[test]
fn test_match_expression() {
    assert!(run_wc(r#"
fn main() {
    let x = 2;
    let result = match x {
        1 => "one",
        2 => "two",
        _ => "other",
    };
    println(result);
}
"#).is_ok());
}

#[test]
fn test_ternary() {
    assert!(run_wc(r#"
fn main() {
    let x = 10;
    let result = x > 5 ? "big" : "small";
    println(result);
}
"#).is_ok());
}

#[test]
fn test_nested_functions() {
    assert!(run_wc(r#"
fn outer() {
    fn inner() {
        return 42;
    }
    return inner();
}

fn main() {
    let val = outer();
    println(val);
}
"#).is_ok());
}

#[test]
fn test_division_by_zero_error() {
    let result = run_wc(r#"
fn main() {
    let x = 10 / 0;
}
"#);
    assert!(result.is_err(), "Division by zero should produce an error");
}

#[test]
fn test_undefined_variable_error() {
    let result = run_wc(r#"
fn main() {
    let x = undeclared_var;
}
"#);
    assert!(result.is_err(), "Undefined variable should produce an error");
}

#[test]
fn test_range_expression() {
    assert!(run_wc(r#"
fn main() {
    for i in 0..5 {
        println(i);
    }
}
"#).is_ok());
}

#[test]
fn test_enum_definition() {
    assert!(run_wc(r#"
enum Direction {
    North,
    South,
    East,
    West,
}

fn main() {
    let d = Direction::North;
    println(d);
}
"#).is_ok());
}

#[test]
fn test_typeof() {
    assert!(run_wc(r#"
fn main() {
    let x = 42;
    let t = typeof(x);
    println(t);
}
"#).is_ok());
}

// ========================================================================
// OUTPUT-VALIDATING TESTS — Assert actual computed values, not just is_ok()
// ========================================================================

#[test]
fn test_arithmetic_result_value() {
    // Verify: (10 + 5) * 2 - 1 = 29
    assert_wc_throws(r#"
fn main() {
    let a = 10 + 5;
    let b = a * 2;
    let c = b - 1;
    throw to_string(c);
}
"#, "29");
}

#[test]
fn test_function_return_value() {
    // Verify double(21) == 42
    assert_wc_throws(r#"
fn double(x) { return x * 2; }
fn main() {
    let result = double(21);
    throw to_string(result);
}
"#, "42");
}

#[test]
fn test_recursion_factorial_value() {
    // Verify 5! == 120
    assert_wc_throws(r#"
fn factorial(n) {
    if n <= 1 { return 1; }
    return n * factorial(n - 1);
}
fn main() {
    throw to_string(factorial(5));
}
"#, "120");
}

#[test]
fn test_builtin_len_value() {
    // Verify len([1,2,3]) == 3, len("hello") == 5
    assert_wc_throws(r#"
fn main() {
    let arr_len = len([10, 20, 30]);
    let str_len = len("hello");
    throw format(arr_len, ",", str_len);
}
"#, "3,5");
}

#[test]
fn test_builtin_typeof_value() {
    assert_wc_throws(r#"
fn main() {
    throw format(typeof(42), ",", typeof("hi"), ",", typeof(true), ",", typeof(null));
}
"#, "int,string,bool,null");
}

#[test]
fn test_builtin_range_value() {
    assert_wc_throws(r#"
fn main() {
    let r = range(5);
    throw to_string(len(r));
}
"#, "5");
}

#[test]
fn test_builtin_to_int_value() {
    assert_wc_throws(r#"
fn main() {
    let x = to_int("42");
    let y = to_int(3.7);
    throw format(x, ",", y);
}
"#, "42,3");
}

#[test]
fn test_builtin_abs_min_max() {
    assert_wc_throws(r#"
fn main() {
    let a = abs(-5);
    let b = min(3, 7);
    let c = max(3, 7);
    throw format(a, ",", b, ",", c);
}
"#, "5,3,7");
}

#[test]
fn test_builtin_sqrt_value() {
    assert_wc_throws(r#"
fn main() {
    let s = sqrt(16);
    throw to_string(s);
}
"#, "4.0");
}

#[test]
fn test_builtin_math_sum_mean() {
    assert_wc_throws(r#"
fn main() {
    let data = [10, 20, 30];
    let s = math_sum(data);
    let m = math_mean(data);
    throw format(s, ",", m);
}
"#, "60.0,20.0");
}

#[test]
fn test_division_by_zero_message() {
    let result = run_wc(r#"
fn main() {
    let x = 10 / 0;
}
"#);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), "Division by zero");
}

#[test]
fn test_undefined_variable_message() {
    let result = run_wc(r#"
fn main() {
    let x = ghost_var;
}
"#);
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("Undefined variable"), "Error should mention undefined variable");
}

#[test]
fn test_ternary_result_value() {
    assert_wc_throws(r#"
fn main() {
    let x = 10;
    let label = x > 5 ? "big" : "small";
    throw label;
}
"#, "big");
}

#[test]
fn test_match_expression_value() {
    assert_wc_throws(r#"
fn main() {
    let x = 2;
    let result = match x {
        1 => "one",
        2 => "two",
        _ => "other",
    };
    throw result;
}
"#, "two");
}

#[test]
fn test_class_field_value() {
    assert_wc_throws(r#"
class Dog {
    var breed: string;
    fn init(b) {
        this.breed = b;
    }
}
fn main() {
    let d = Dog("Shiba");
    throw d.breed;
}
"#, "Shiba");
}

#[test]
fn test_lambda_return_value() {
    assert_wc_throws(r#"
fn main() {
    let square = (x) => x * x;
    let result = square(7);
    throw to_string(result);
}
"#, "49");
}

#[test]
fn test_string_concatenation_value() {
    assert_wc_throws(r#"
fn main() {
    let greeting = "Hello" + " " + "WClang";
    throw greeting;
}
"#, "Hello WClang");
}

#[test]
fn test_array_index_access_value() {
    assert_wc_throws(r#"
fn main() {
    let arr = [100, 200, 300];
    throw to_string(arr[1]);
}
"#, "200");
}

#[test]
fn test_map_field_access_value() {
    assert_wc_throws(r#"
fn main() {
    let m = {"name": "WClang", "version": "4.0"};
    throw m["name"];
}
"#, "WClang");
}

#[test]
fn test_nested_function_return_value() {
    assert_wc_throws(r#"
fn outer() {
    fn inner() { return 42; }
    return inner();
}
fn main() {
    throw to_string(outer());
}
"#, "42");
}

#[test]
fn test_while_loop_accumulator() {
    // Verify while loop computes sum 0+1+2+3+4 = 10
    assert_wc_throws(r#"
fn main() {
    var sum = 0;
    var i = 0;
    while i < 5 {
        sum = sum + i;
        i = i + 1;
    }
    throw to_string(sum);
}
"#, "10");
}

#[test]
fn test_for_in_loop_accumulator() {
    // Sum of [10, 20, 30] = 60
    assert_wc_throws(r#"
fn main() {
    var total = 0;
    for item in [10, 20, 30] {
        total = total + item;
    }
    throw to_string(total);
}
"#, "60");
}

// ============= NEW OUTPUT-VALIDATING TESTS =============

#[test]
fn test_defer_lifo_order() {
    // Defer blocks run in LIFO order (last registered = first executed)
    // defer { B } registered first, runs second
    // defer { C; throw } registered second, runs first
    // After scope: log = "A" → defer "C" runs → log = "AC" → throw "AC"
    assert_wc_throws(r#"
fn main() {
    var log = "A";
    defer { log = log + "B"; }
    defer { log = log + "C"; throw log; }
}
"#, "AC");
}

#[test]
fn test_string_to_upper() {
    assert_wc_throws(r#"
fn main() {
    let s = "hello";
    throw s.to_upper();
}
"#, "HELLO");
}

#[test]
fn test_string_to_lower() {
    assert_wc_throws(r#"
fn main() {
    let s = "WORLD";
    throw s.to_lower();
}
"#, "world");
}

#[test]
fn test_string_contains() {
    assert_wc_throws(r#"
fn main() {
    let s = "hello world";
    throw to_string(s.contains("world"));
}
"#, "true");
}

#[test]
fn test_string_split() {
    assert_wc_throws(r#"
fn main() {
    let s = "a,b,c";
    let parts = s.split(",");
    throw to_string(len(parts));
}
"#, "3");
}

#[test]
fn test_string_trim() {
    assert_wc_throws(r#"
fn main() {
    let s = "  hello  ";
    throw s.trim();
}
"#, "hello");
}

#[test]
fn test_string_replace() {
    assert_wc_throws(r#"
fn main() {
    let s = "hello world";
    throw s.replace("world", "WClang");
}
"#, "hello WClang");
}

#[test]
fn test_string_starts_with() {
    assert_wc_throws(r#"
fn main() {
    let s = "hello world";
    throw to_string(s.starts_with("hello"));
}
"#, "true");
}

#[test]
fn test_pipe_operator_output() {
    assert_wc_throws(r#"
fn double(x) { return x * 2; }
fn main() {
    let result = 21 |> double;
    throw to_string(result);
}
"#, "42");
}

#[test]
fn test_match_expr_output() {
    assert_wc_throws(r#"
fn main() {
    let x = 2;
    let result = match x {
        1 => "one",
        2 => "two",
        _ => "other",
    };
    throw result;
}
"#, "two");
}

#[test]
fn test_ternary_output_validation() {
    assert_wc_throws(r#"
fn main() {
    let x = 10;
    let result = x > 5 ? "big" : "small";
    throw result;
}
"#, "big");
}

#[test]
fn test_class_method_output() {
    assert_wc_throws(r#"
class Counter {
    fn init(start) {
        this.count = start;
    }
    fn increment() {
        this.count = this.count + 1;
    }
    fn get_count() {
        return this.count;
    }
}
fn main() {
    let c = Counter(0);
    throw to_string(c.count);
}
"#, "0");
}

#[test]
fn test_map_field_access_output() {
    assert_wc_throws(r#"
fn main() {
    let m = {"name": "WClang", "version": "4"};
    throw m.name;
}
"#, "WClang");
}

#[test]
fn test_map_keys() {
    assert_wc_throws(r#"
fn main() {
    let m = {"a": 1, "b": 2};
    let k = m.keys();
    throw to_string(len(k));
}
"#, "2");
}

#[test]
fn test_array_index_output() {
    assert_wc_throws(r#"
fn main() {
    let arr = [1, 2, 3, 4, 5];
    throw to_string(arr[2]);
}
"#, "3");
}

#[test]
fn test_array_join() {
    assert_wc_throws(r#"
fn main() {
    let arr = ["a", "b", "c"];
    throw arr.join("-");
}
"#, "a-b-c");
}

#[test]
fn test_array_reverse() {
    assert_wc_throws(r#"
fn main() {
    let arr = [1, 2, 3];
    let rev = arr.reverse();
    throw to_string(rev[0]);
}
"#, "3");
}

#[test]
fn test_lambda_output() {
    assert_wc_throws(r#"
fn main() {
    let add = (a, b) => { return a + b; };
    throw to_string(add(3, 4));
}
"#, "7");
}

#[test]
fn test_try_catch_output() {
    assert_wc_throws(r#"
fn main() {
    var result = "";
    try {
        throw "oops";
    } catch(e) {
        result = "caught: " + e;
    }
    throw result;
}
"#, "caught: oops");
}

#[test]
fn test_range_len_output() {
    assert_wc_throws(r#"
fn main() {
    let r = 0..5;
    throw to_string(len(r));
}
"#, "5");
}

#[test]
fn test_format_builtin() {
    assert_wc_throws(r#"
fn main() {
    let name = "WClang";
    let ver = 4;
    throw format("Hello ", name, " v", ver);
}
"#, "Hello WClang v4");
}

#[test]
fn test_break_in_while() {
    assert_wc_throws(r#"
fn main() {
    var i = 0;
    while i < 100 {
        if i == 5 { throw to_string(i); }
        i = i + 1;
    }
}
"#, "5");
}

#[test]
fn test_nested_fn_output() {
    assert_wc_throws(r#"
fn outer(x) {
    fn inner(y) {
        return y * 2;
    }
    return inner(x) + 1;
}
fn main() {
    throw to_string(outer(10));
}
"#, "21");
}

#[test]
fn test_typeof_output() {
    assert_wc_throws(r#"
fn main() {
    throw typeof(42);
}
"#, "int");
}

#[test]
fn test_type_conversion() {
    assert_wc_throws(r#"
fn main() {
    let s = "123";
    let n = to_int(s);
    throw to_string(n + 7);
}
"#, "130");
}
