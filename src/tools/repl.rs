//! REPL (Read-Eval-Print Loop) for WClang
//! 
//! Interactive interpreter with history, completion, and multi-line support.

use std::path::{Path, PathBuf};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::sync::{Arc, Mutex};

#[cfg(feature = "readline")]
use std::ffi::OsString;

/// REPL configuration options
#[derive(Debug, Clone)]
pub struct ReplOptions {
    /// Prompt string
    pub prompt: String,
    /// Continuation prompt for multi-line input
    pub continuation_prompt: String,
    /// Enable syntax highlighting
    pub syntax_highlighting: bool,
    /// Auto-indent in multi-line mode
    pub auto_indent: bool,
    /// Maximum history size
    pub max_history_size: usize,
    /// History file path
    pub history_file: Option<PathBuf>,
}

impl Default for ReplOptions {
    fn default() -> Self {
        Self {
            prompt: ">>> ".to_string(),
            continuation_prompt: "... ".to_string(),
            syntax_highlighting: false,
            auto_indent: true,
            max_history_size: 1000,
            history_file: None,
        }
    }
}

/// Value type returned by evaluated expressions
#[derive(Debug, Clone)]
pub enum Value {
    Unit,
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
    Function { name: String, params: Vec<String>, body: String },
    Closure { params: Vec<String>, body: String, env: Env },
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Unit => write!(f, "()"),
            Value::Bool(b) => write!(f, "{}", b),
            Value::Integer(i) => write!(f, "{}", i),
            Value::Float(fl) => write!(f, "{}", fl),
            Value::String(s) => write!(f, "\"{}\"", s),
            Value::Array(arr) => {
                let items: Vec<String> = arr.iter().map(|v| v.to_string()).collect();
                write!(f, "[{}]", items.join(", "))
            }
            Value::Object(props) => {
                let items: Vec<String> = props.iter()
                    .map(|(k, v)| format!("{}: {}", k, v))
                    .collect();
                write!(f, "{{ {} }}", items.join(", "))
            }
            Value::Function { name, .. } => write!(f, "<function {}>", name),
            Value::Closure { params, .. } => write!(f, "<closure({})>", params.join(", ")),
        }
    }
}

/// Environment for variable bindings
#[derive(Debug, Clone)]
pub struct Env {
    bindings: Vec<(String, Value)>,
}

impl Env {
    fn new() -> Self {
        Self { bindings: Vec::new() }
    }

    fn get(&self, name: &str) -> Option<&Value> {
        self.bindings.iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v)
    }

    fn set(&mut self, name: String, value: Value) {
        if let Some(existing) = self.bindings.iter_mut().find(|(n, _)| n == &name) {
            *existing = (name, value);
        } else {
            self.bindings.push((name, value));
        }
    }
}

/// Error type for REPL operations
#[derive(Debug)]
pub enum ReplError {
    Parse(String),
    Type(String),
    Runtime(String),
    Io(String),
    UnknownCommand(String),
}

impl std::fmt::Display for ReplError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReplError::Parse(msg) => write!(f, "Parse error: {}", msg),
            ReplError::Type(msg) => write!(f, "Type error: {}", msg),
            ReplError::Runtime(msg) => write!(f, "Runtime error: {}", msg),
            ReplError::Io(msg) => write!(f, "IO error: {}", msg),
            ReplError::UnknownCommand(cmd) => write!(f, "Unknown command: {}", cmd),
        }
    }
}

impl std::error::Error for ReplError {}

/// REPL instance for interactive evaluation
pub struct Repl {
    options: ReplOptions,
    history: Vec<String>,
    completions: Vec<String>,
    environment: Env,
    multi_line_buffer: Vec<String>,
    in_multiline: bool,
    input_state: Arc<Mutex<ReplInputState>>,
}

#[derive(Debug, Clone)]
struct ReplInputState {
    line_count: usize,
    pending_indent: String,
}

impl Repl {
    /// Create a new REPL with default options
    pub fn new() -> Self {
        Self::with_options(ReplOptions::default())
    }

    /// Create a REPL with custom options
    pub fn with_options(options: ReplOptions) -> Self {
        let mut completions = vec![
            "fn".to_string(),
            "let".to_string(),
            "mut".to_string(),
            "if".to_string(),
            "else".to_string(),
            "while".to_string(),
            "for".to_string(),
            "return".to_string(),
            "break".to_string(),
            "continue".to_string(),
            "match".to_string(),
            "struct".to_string(),
            "enum".to_string(),
            "type".to_string(),
            "impl".to_string(),
            "trait".to_string(),
            "pub".to_string(),
            "use".to_string(),
            "mod".to_string(),
            "true".to_string(),
            "false".to_string(),
            "self".to_string(),
            "super".to_string(),
            "print".to_string(),
            "println".to_string(),
            "assert".to_string(),
            "expect".to_string(),
            "None".to_string(),
            "Some".to_string(),
            "Ok".to_string(),
            "Err".to_string(),
        ];

        // Add builtin types
        completions.extend(vec![
            "i8", "i16", "i32", "i64", "i128",
            "u8", "u16", "u32", "u64", "u128",
            "f32", "f64",
            "bool", "char", "str", "String",
            "Vec", "HashMap", "HashSet", "Option", "Result",
        ].into_iter().map(String::from).collect::<Vec<_>>());

        Self {
            options,
            history: Vec::new(),
            completions,
            environment: Env::new(),
            multi_line_buffer: Vec::new(),
            in_multiline: false,
            input_state: Arc::new(Mutex::new(ReplInputState {
                line_count: 0,
                pending_indent: String::new(),
            })),
        }
    }

    /// Read a line of input
    pub fn read_line(&mut self) -> io::Result<String> {
        let prompt = if self.in_multiline {
            &self.options.continuation_prompt
        } else {
            &self.options.prompt
        };

        print!("{}", prompt);
        io::stdout().flush()?;

        let mut input = String::new();
        let stdin = io::stdin();
        stdin.read_line(&mut input)?;

        let line = input.trim_end().to_string();
        
        // Add to history (non-empty lines only)
        if !line.is_empty() {
            self.add_to_history(line.clone());
        }

        Ok(line)
    }

    /// Evaluate code and return result
    pub fn evaluate(&mut self, code: &str) -> Result<Value, ReplError> {
        let code = code.trim();
        
        if code.is_empty() {
            return Ok(Value::Unit);
        }

        // Handle REPL commands
        if code.starts_with(':') {
            return self.handle_command(code);
        }

        // Handle multi-line input
        if self.in_multiline {
            self.multi_line_buffer.push(code.to_string());
            
            // Check if block is complete
            if self.is_block_complete(&self.multi_line_buffer) {
                let full_code = self.multi_line_buffer.join("\n");
                self.multi_line_buffer.clear();
                self.in_multiline = false;
                return self.evaluate_single(&full_code);
            }
            return Ok(Value::Unit);
        }

        // Check if we need multi-line input
        if self.needs_more_lines(code) {
            self.in_multiline = true;
            self.multi_line_buffer.push(code.to_string());
            return Ok(Value::Unit);
        }

        self.evaluate_single(code)
    }

    fn evaluate_single(&mut self, code: &str) -> Result<Value, ReplError> {
        // Parse and evaluate
        match self.parse_and_eval(code) {
            Ok(value) => {
                // Auto-bind last expression to 'it' if it's a statement
                self.environment.set("it".to_string(), value.clone());
                Ok(value)
            }
            Err(e) => Err(ReplError::Runtime(e)),
        }
    }

    fn parse_and_eval(&self, code: &str) -> Result<Value, String> {
        let code = code.trim();

        // Handle variable declarations
        if code.starts_with("let ") {
            return self.eval_let_statement(code);
        }

        // Handle print statements
        if code.starts_with("print(") || code.starts_with("println!(") {
            let inner = if code.starts_with("print(") {
                &code[6..code.len()-2]
            } else {
                &code[8..code.len()-2]
            };
            let value = self.eval_expression(inner)?;
            return Ok(value);
        }

        // Handle function definitions
        if code.starts_with("fn ") {
            return self.eval_fn_statement(code);
        }

        // Default: evaluate as expression
        self.eval_expression(code)
    }

    fn eval_let_statement(&self, code: &str) -> Result<Value, String> {
        let rest = &code[4..];
        let parts: Vec<&str> = rest.splitn(2, '=').collect();
        
        if parts.len() != 2 {
            return Err("Expected 'let name = value'".to_string());
        }

        let name = parts[0].trim().trim_end_matches(':').trim();
        let value_str = parts[1].trim().trim_end_matches(';').trim();
        
        let value = self.eval_expression(value_str)?;
        Ok(value)
    }

    fn eval_fn_statement(&self, code: &str) -> Result<Value, String> {
        // Extract function name and body
        // Simplified: fn name(params) { body }
        let fn_re = regex::Regex::new(r"fn\s+(\w+)\s*\(([^)]*)\)\s*(?:->\s*\w+)?\s*\{(.*)\}").unwrap();
        
        if let Some(caps) = fn_re.captures(code) {
            let name = caps.get(1).map(|m| m.as_str()).unwrap_or("anonymous");
            let params = caps.get(2).map(|m| m.as_str()).unwrap_or("");
            let body = caps.get(4).map(|m| m.as_str()).unwrap_or("");

            let param_list: Vec<String> = params
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().split(':').next().unwrap_or(s.trim()).to_string())
                .collect();

            return Ok(Value::Function {
                name: name.to_string(),
                params: param_list,
                body: body.to_string(),
            });
        }

        Err("Invalid function definition".to_string())
    }

    fn eval_expression(&self, expr: &str) -> Result<Value, String> {
        let expr = expr.trim();

        // String literal
        if expr.starts_with('"') && expr.ends_with('"') {
            return Ok(Value::String(expr[1..expr.len()-1].to_string()));
        }

        // Boolean literal
        if expr == "true" {
            return Ok(Value::Bool(true));
        }
        if expr == "false" {
            return Ok(Value::Bool(false));
        }

        // Integer literal
        if let Ok(i) = expr.parse::<i64>() {
            return Ok(Value::Integer(i));
        }

        // Float literal
        if let Ok(f) = expr.parse::<f64>() {
            return Ok(Value::Float(f));
        }

        // Array literal
        if expr.starts_with('[') && expr.ends_with(']') {
            let inner = &expr[1..expr.len()-1];
            let items: Vec<Value> = if inner.is_empty() {
                Vec::new()
            } else {
                inner.split(',')
                    .map(|s| self.eval_expression(s.trim()))
                    .collect::<Result<Vec<_>, _>>()?
            };
            return Ok(Value::Array(items));
        }

        // Check environment for variable
        if let Some(value) = self.environment.get(expr) {
            return Ok(value.clone());
        }

        // Binary operations
        if let Some(result) = self.eval_binary_op(expr) {
            return result;
        }

        Err(format!("Unknown expression: {}", expr))
    }

    fn eval_binary_op(&self, expr: &str) -> Option<Result<Value, String>> {
        // Simple arithmetic
        let ops = ["+", "-", "*", "/", "%", "==", "!=", "<", ">", "<=", ">="];
        
        for op in ops {
            if let Some(pos) = expr.find(op) {
                if pos > 0 && pos < expr.len() - op.len() {
                    let left = expr[..pos].trim();
                    let right = expr[pos + op.len()..].trim();
                    
                    let left_val = match self.eval_expression(left) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    let right_val = match self.eval_expression(right) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    
                    let result = match self.apply_op(op, &left_val, &right_val) {
                        Some(v) => v,
                        None => continue,
                    };
                    return Some(Ok(result));
                }
            }
        }
        
        None
    }

    fn apply_op(&self, op: &str, left: &Value, right: &Value) -> Option<Value> {
        match (left, right, op) {
            (Value::Integer(a), Value::Integer(b), "+") => Some(Value::Integer(a + b)),
            (Value::Integer(a), Value::Integer(b), "-") => Some(Value::Integer(a - b)),
            (Value::Integer(a), Value::Integer(b), "*") => Some(Value::Integer(a * b)),
            (Value::Integer(a), Value::Integer(b), "/") => a.checked_div(*b).map(Value::Integer),
            (Value::Integer(a), Value::Integer(b), "%") => a.checked_rem(*b).map(Value::Integer),
            (Value::Integer(a), Value::Integer(b), "==") => Some(Value::Bool(a == b)),
            (Value::Integer(a), Value::Integer(b), "!=") => Some(Value::Bool(a != b)),
            (Value::Integer(a), Value::Integer(b), "<") => Some(Value::Bool(a < b)),
            (Value::Integer(a), Value::Integer(b), ">") => Some(Value::Bool(a > b)),
            (Value::Integer(a), Value::Integer(b), "<=") => Some(Value::Bool(a <= b)),
            (Value::Integer(a), Value::Integer(b), ">=") => Some(Value::Bool(a >= b)),
            (Value::Float(a), Value::Float(b), "+") => Some(Value::Float(a + b)),
            (Value::Float(a), Value::Float(b), "-") => Some(Value::Float(a - b)),
            (Value::Float(a), Value::Float(b), "*") => Some(Value::Float(a * b)),
            (Value::Float(a), Value::Float(b), "/") => Some(Value::Float(a / b)),
            _ => None,
        }
    }

    fn needs_more_lines(&self, code: &str) -> bool {
        let trimmed = code.trim();
        
        // Function body
        if trimmed.ends_with('{') && !trimmed.starts_with('{') {
            return true;
        }
        
        // After opening brace
        if trimmed.starts_with('{') || trimmed.ends_with('{') {
            return true;
        }

        false
    }

    fn is_block_complete(&self, buffer: &[String]) -> bool {
        if buffer.is_empty() {
            return false;
        }
        
        let mut brace_count = 0i32;
        
        for line in buffer {
            for c in line.chars() {
                if c == '{' {
                    brace_count += 1;
                } else if c == '}' {
                    brace_count -= 1;
                }
            }
        }
        
        brace_count == 0
    }

    fn handle_command(&mut self, code: &str) -> Result<Value, ReplError> {
        let parts: Vec<&str> = code[1..].splitn(2, ' ').collect();
        let cmd = parts.get(0).map(|s| *s).unwrap_or("");
        
        match cmd {
            "help" => {
                self.print_help();
                Ok(Value::Unit)
            }
            "quit" | "exit" => {
                Err(ReplError::Runtime("Goodbye!".to_string()))
            }
            "clear" => {
                self.clear_screen();
                Ok(Value::Unit)
            }
            "history" => {
                self.show_history();
                Ok(Value::Unit)
            }
            "env" | "vars" => {
                self.show_environment();
                Ok(Value::Unit)
            }
            "load" => {
                if let Some(path) = parts.get(1) {
                    self.load_file(Path::new(path))?;
                    Ok(Value::Unit)
                } else {
                    Err(ReplError::UnknownCommand("Usage: :load <file>".to_string()))
                }
            }
            "save" => {
                if let Some(path) = parts.get(1) {
                    self.save_session(Path::new(path))?;
                    Ok(Value::Unit)
                } else {
                    Err(ReplError::UnknownCommand("Usage: :save <file>".to_string()))
                }
            }
            "reset" => {
                self.environment = Env::new();
                self.multi_line_buffer.clear();
                self.in_multiline = false;
                println!("Environment reset.");
                Ok(Value::Unit)
            }
            "type" => {
                if let Some(expr) = parts.get(1) {
                    let ty = self.infer_type(expr);
                    println!("{}", ty);
                }
                Ok(Value::Unit)
            }
            "ast" => {
                if let Some(expr) = parts.get(1) {
                    println!("(placeholder AST for: {})", expr);
                }
                Ok(Value::Unit)
            }
            _ => Err(ReplError::UnknownCommand(cmd.to_string())),
        }
    }

    fn print_help(&self) {
        println!("WClang REPL Commands:");
        println!("  :help          Show this help message");
        println!("  :quit/:exit    Exit the REPL");
        println!("  :clear        Clear the screen");
        println!("  :history      Show command history");
        println!("  :env/:vars    Show current environment");
        println!("  :load <file>  Load and evaluate a file");
        println!("  :save <file>  Save current session");
        println!("  :reset        Reset the environment");
        println!("  :type <expr>  Show type of expression");
        println!("  :ast <expr>   Show AST of expression");
    }

    fn clear_screen(&self) {
        print!("\x1B[2J\x1B[H");
        io::stdout().flush().ok();
    }

    fn show_history(&self) {
        for (i, cmd) in self.history.iter().enumerate() {
            println!("{:4}  {}", i + 1, cmd);
        }
    }

    fn show_environment(&self) {
        if self.environment.bindings.is_empty() {
            println!("(empty environment)");
        } else {
            for (name, value) in &self.environment.bindings {
                println!("{} = {}", name, value);
            }
        }
    }

    fn infer_type(&self, _expr: &str) -> String {
        // Simplified type inference
        "unknown".to_string()
    }

    /// Add a completion candidate
    pub fn add_completion(&mut self, cmd: &str) {
        if !self.completions.contains(&cmd.to_string()) {
            self.completions.push(cmd.to_string());
        }
    }

    /// Get completion candidates for partial input
    pub fn get_completions(&self, partial: &str) -> Vec<String> {
        self.completions.iter()
            .filter(|c| c.starts_with(partial))
            .cloned()
            .collect()
    }

    /// Save history to file
    pub fn save_history(&self, path: &Path) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(true)
            .open(path)?;

        for cmd in &self.history {
            writeln!(file, "{}", cmd)?;
        }

        Ok(())
    }

    /// Load history from file
    pub fn load_history(&mut self, path: &Path) -> io::Result<()> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        
        self.history.clear();
        
        for line in reader.lines() {
            if let Ok(line) = line {
                if !line.is_empty() {
                    self.history.push(line);
                }
            }
        }

        // Keep only max_history_size entries
        if self.history.len() > self.options.max_history_size {
            self.history = self.history.split_off(self.history.len() - self.options.max_history_size);
        }

        Ok(())
    }

    fn add_to_history(&mut self, cmd: String) {
        // Don't add duplicate consecutive commands
        if self.history.last().map(|s| s.as_str()) != Some(&cmd) {
            self.history.push(cmd);
            
            // Trim history if too large
            if self.history.len() > self.options.max_history_size {
                self.history.remove(0);
            }
        }
    }

    fn load_file(&mut self, path: &Path) -> Result<(), ReplError> {
        let content = fs::read_to_string(path)
            .map_err(|e| ReplError::Io(e.to_string()))?;
        
        for line in content.lines() {
            if let Err(e) = self.evaluate(line) {
                eprintln!("Error: {}", e);
            }
        }
        
        Ok(())
    }

    fn save_session(&self, path: &Path) -> Result<(), ReplError> {
        let mut file = File::create(path)
            .map_err(|e| ReplError::Io(e.to_string()))?;
        
        for cmd in &self.history {
            writeln!(file, "{}", cmd)
                .map_err(|e| ReplError::Io(e.to_string()))?;
        }
        
        Ok(())
    }

    /// Run the REPL interactively
    pub fn run(&mut self) -> io::Result<()> {
        println!("Welcome to WClang REPL");
        println!("Type :help for available commands");
        println!();

        loop {
            match self.read_line() {
                Ok(line) => {
                    match self.evaluate(&line) {
                        Ok(Value::Unit) => {}
                        Ok(value) => println!("{}", value),
                        Err(ReplError::Runtime(msg)) => {
                            if msg == "Goodbye!" {
                                println!("{}", msg);
                                break;
                            }
                            eprintln!("Error: {}", msg);
                        }
                        Err(e) => eprintln!("Error: {}", e),
                    }
                }
                Err(e) => {
                    eprintln!("Error reading input: {}", e);
                    break;
                }
            }
        }

        // Save history on exit
        if let Some(ref path) = self.options.history_file {
            if let Err(e) = self.save_history(path) {
                eprintln!("Warning: Could not save history: {}", e);
            }
        }

        Ok(())
    }

    /// Set a variable in the environment
    pub fn set_var(&mut self, name: String, value: Value) {
        self.environment.set(name, value);
    }

    /// Get current environment
    pub fn get_environment(&self) -> &Env {
        &self.environment
    }
}

impl Default for Repl {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_integer_evaluation() {
        let mut repl = Repl::new();
        let result = repl.evaluate("42");
        assert!(matches!(result, Ok(Value::Integer(42))));
    }

    #[test]
    fn test_arithmetic() {
        let mut repl = Repl::new();
        let result = repl.evaluate("2 + 3");
        assert!(matches!(result, Ok(Value::Integer(5))));
    }

    #[test]
    fn test_completions() {
        let mut repl = Repl::new();
        let completions = repl.get_completions("le");
        assert!(completions.contains(&"let".to_string()));
    }

    #[test]
    fn test_history() {
        let mut repl = Repl::new();
        repl.add_to_history("let x = 1".to_string());
        repl.add_to_history("let y = 2".to_string());
        assert_eq!(repl.history.len(), 2);
    }
}
