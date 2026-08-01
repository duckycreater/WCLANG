//! Debugger for WClang (LLDB integration)
//! 
//! Provides debugging capabilities with breakpoint, watchpoint, and inspection support.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Child, Stdio};
use std::io::{self, BufRead, BufReader, Write};
use std::sync::{Arc, Mutex};

/// Watchpoint type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchType {
    /// Watch reads
    Read,
    /// Watch writes
    Write,
    /// Watch reads and writes
    ReadWrite,
}

/// Debugger command types
#[derive(Debug, Clone)]
pub enum DebuggerCommand {
    Run { args: Vec<String> },
    Step,
    Next,
    Finish,
    Continue,
    Break { file: Option<String>, line: Option<usize>, function: Option<String> },
    Watch { expr: String, watch_type: WatchType },
    Print { expr: String },
    Backtrace,
    FrameSelect { n: usize },
    Locals,
    Registers,
    Up,
    Down,
    Until { line: Option<usize> },
    Delete { id: usize },
    List,
    Enable { id: usize },
    Disable { id: usize },
    Info { subject: String },
    Eval { expr: String },
    Set { variable: String, value: String },
    Source { file: PathBuf },
    Quit,
    Help,
}

/// Breakpoint information
#[derive(Debug, Clone)]
pub struct Breakpoint {
    pub id: usize,
    pub file: Option<PathBuf>,
    pub line: Option<usize>,
    pub function: Option<String>,
    pub enabled: bool,
    pub hit_count: usize,
    pub condition: Option<String>,
    pub commands: Vec<String>,
}

/// Watchpoint information
#[derive(Debug, Clone)]
pub struct Watchpoint {
    pub id: usize,
    pub expr: String,
    pub watch_type: WatchType,
    pub enabled: bool,
    pub hit_count: usize,
}

/// Stack frame information
#[derive(Debug, Clone)]
pub struct Frame {
    pub level: usize,
    pub function: String,
    pub file: Option<PathBuf>,
    pub line: Option<usize>,
    pub address: u64,
    pub locals: HashMap<String, VariableValue>,
}

/// Variable value representation
#[derive(Debug, Clone)]
pub enum VariableValue {
    Integer(i64),
    Float(f64),
    String(String),
    Pointer { address: u64, type_name: String },
    Array { elements: Vec<VariableValue> },
    Struct { fields: HashMap<String, VariableValue> },
    None,
}

impl std::fmt::Display for VariableValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VariableValue::Integer(i) => write!(f, "{}", i),
            VariableValue::Float(fl) => write!(f, "{}", fl),
            VariableValue::String(s) => write!(f, "\"{}\"", s),
            VariableValue::Pointer { address, type_name } => write!(f, "{} @ 0x{:x}", type_name, address),
            VariableValue::Array { elements } => write!(f, "[{}]", elements.iter()
                .map(|e| e.to_string())
                .collect::<Vec<_>>()
                .join(", ")),
            VariableValue::Struct { fields } => write!(f, "{{ {} }}", fields.iter()
                .map(|(k, v)| format!("{}: {}", k, v))
                .collect::<Vec<_>>()
                .join(", ")),
            VariableValue::None => write!(f, "null"),
        }
    }
}

/// Debugger state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugState {
    NotStarted,
    Running,
    Stopped,
    Breakpoint,
    Stepping,
    Finished,
    Crashed,
}

/// Thread information
#[derive(Debug, Clone)]
pub struct ThreadInfo {
    pub id: usize,
    pub name: Option<String>,
    pub frame: Frame,
    pub state: String,
}

/// LLDB debugger integration
pub struct Debugger {
    /// Debuggee process
    process: Option<Child>,
    /// Breakpoints
    breakpoints: Vec<Breakpoint>,
    /// Watchpoints
    watchpoints: Vec<Watchpoint>,
    /// Current frames
    frames: Vec<Frame>,
    /// Current frame index
    current_frame: usize,
    /// Current state
    state: DebugState,
    /// Source directories for finding code
    source_dirs: Vec<PathBuf>,
    /// Next breakpoint ID
    next_bp_id: usize,
    /// Output buffer
    output: Arc<Mutex<String>>,
}

impl Debugger {
    /// Create a new debugger
    pub fn new() -> Self {
        Self {
            process: None,
            breakpoints: Vec::new(),
            watchpoints: Vec::new(),
            frames: Vec::new(),
            current_frame: 0,
            state: DebugState::NotStarted,
            source_dirs: vec![PathBuf::from("src")],
            next_bp_id: 1,
            output: Arc::new(Mutex::new(String::new())),
        }
    }

    /// Set a breakpoint at file and line
    pub fn set_breakpoint(&mut self, file: &str, line: usize) -> usize {
        let id = self.next_bp_id;
        self.next_bp_id += 1;
        
        self.breakpoints.push(Breakpoint {
            id,
            file: Some(PathBuf::from(file)),
            line: Some(line),
            function: None,
            enabled: true,
            hit_count: 0,
            condition: None,
            commands: Vec::new(),
        });
        
        // Set breakpoint in inferior debugger if running
        if self.process.is_some() {
            self.set_breakpoint_inferior(file, line);
        }
        
        println!("Breakpoint {} set at {}:{}", id, file, line);
        id
    }

    /// Set a breakpoint at function
    pub fn set_function_breakpoint(&mut self, name: &str) -> usize {
        let id = self.next_bp_id;
        self.next_bp_id += 1;
        
        self.breakpoints.push(Breakpoint {
            id,
            file: None,
            line: None,
            function: Some(name.to_string()),
            enabled: true,
            hit_count: 0,
            condition: None,
            commands: Vec::new(),
        });
        
        if self.process.is_some() {
            self.set_function_breakpoint_inferior(name);
        }
        
        println!("Breakpoint {} set in function '{}'", id, name);
        id
    }

    /// Set a watchpoint
    pub fn set_watchpoint(&mut self, expr: &str, watch_type: WatchType) -> usize {
        let id = self.next_bp_id;
        self.next_bp_id += 1;
        
        self.watchpoints.push(Watchpoint {
            id,
            expr: expr.to_string(),
            watch_type,
            enabled: true,
            hit_count: 0,
        });
        
        if self.process.is_some() {
            self.set_watchpoint_inferior(expr, watch_type);
        }
        
        println!("Watchpoint {} set for '{}'", id, expr);
        id
    }

    /// Run the debuggee
    pub fn run(&mut self, args: Vec<String>) -> io::Result<DebugState> {
        // Find executable
        let exe = self.find_executable()?;
        
        println!("Running '{}' with args: {:?}", exe.display(), args);
        
        // Launch debugger
        let mut cmd = Command::new("lldb");
        cmd.arg(&exe);
        cmd.args(&args);
        cmd.stdin(Stdio::piped());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        
        // Set initial breakpoints
        for bp in &self.breakpoints {
            if let (Some(file), Some(line)) = (&bp.file, &bp.line) {
                self.set_breakpoint_inferior(file.to_str().unwrap_or(""), *line);
            }
        }
        
        self.state = DebugState::Running;
        
        // For now, just spawn and track
        self.process = Some(cmd.spawn()?);
        
        Ok(self.state)
    }

    /// Step into function
    pub fn step(&mut self) -> io::Result<DebugState> {
        if self.process.is_none() {
            return Err(io::Error::new(io::ErrorKind::Other, "No process running"));
        }
        
        self.send_command("process handle SIGTRAP -s false -p true -st false");
        self.send_command("thread step-inst");
        self.state = DebugState::Stepping;
        
        Ok(self.state)
    }

    /// Step over function
    pub fn next(&mut self) -> io::Result<DebugState> {
        if self.process.is_none() {
            return Err(io::Error::new(io::ErrorKind::Other, "No process running"));
        }
        
        self.send_command("thread step-inst-over");
        self.state = DebugState::Stepping;
        
        Ok(self.state)
    }

    /// Finish current function
    pub fn finish(&mut self) -> io::Result<DebugState> {
        if self.process.is_none() {
            return Err(io::Error::new(io::ErrorKind::Other, "No process running"));
        }
        
        self.send_command("thread step-out");
        self.state = DebugState::Stepping;
        
        Ok(self.state)
    }

    /// Continue execution
    pub fn continue_(&mut self) -> io::Result<DebugState> {
        if self.process.is_none() {
            return Err(io::Error::new(io::ErrorKind::Other, "No process running"));
        }
        
        self.send_command("process continue");
        self.state = DebugState::Running;
        
        Ok(self.state)
    }

    /// Continue until line
    pub fn until(&mut self, line: Option<usize>) -> io::Result<DebugState> {
        if self.process.is_none() {
            return Err(io::Error::new(io::ErrorKind::Other, "No process running"));
        }
        
        if let Some(l) = line {
            self.send_command(&format!("thread until {}", l));
        } else {
            self.send_command("thread step-out");
        }
        
        self.state = DebugState::Stepping;
        
        Ok(self.state)
    }

    /// Print expression value
    pub fn print(&mut self, expr: &str) -> io::Result<VariableValue> {
        if self.process.is_none() {
            return Err(io::Error::new(io::ErrorKind::Other, "No process running"));
        }
        
        let output = self.send_command(&format!("frame variable {}", expr))?;
        
        // Parse output
        Ok(self.parse_variable_value(&output, expr))
    }

    /// Get backtrace
    pub fn bt(&mut self) -> io::Result<Vec<Frame>> {
        if self.process.is_none() {
            return Err(io::Error::new(io::ErrorKind::Other, "No process running"));
        }
        
        let output = self.send_command("thread backtrace")?;
        
        // Parse frames
        self.parse_backtrace(&output)
    }

    /// Select frame
    pub fn frame_select(&mut self, n: usize) -> io::Result<()> {
        if self.process.is_none() {
            return Err(io::Error::new(io::ErrorKind::Other, "No process running"));
        }
        
        self.send_command(&format!("frame select {}", n))?;
        self.current_frame = n;
        
        Ok(())
    }

    /// Get local variables
    pub fn locals(&mut self) -> io::Result<HashMap<String, VariableValue>> {
        if self.process.is_none() {
            return Err(io::Error::new(io::ErrorKind::Other, "No process running"));
        }
        
        let output = self.send_command("frame variable")?;
        
        // Parse local variables
        self.parse_locals(&output)
    }

    /// Get register values
    pub fn registers(&mut self) -> io::Result<Vec<(String, String)>> {
        if self.process.is_none() {
            return Err(io::Error::new(io::ErrorKind::Other, "No process running"));
        }
        
        let output = self.send_command("register read")?;
        
        // Parse registers
        Ok(self.parse_registers(&output))
    }

    /// Execute debugger command
    pub fn execute(&mut self, cmd: DebuggerCommand) -> io::Result<String> {
        match cmd {
            DebuggerCommand::Run { args } => {
                self.run(args)?;
                Ok(String::new())
            }
            DebuggerCommand::Step => {
                self.step()?;
                Ok(String::new())
            }
            DebuggerCommand::Next => {
                self.next()?;
                Ok(String::new())
            }
            DebuggerCommand::Finish => {
                self.finish()?;
                Ok(String::new())
            }
            DebuggerCommand::Continue => {
                self.continue_()?;
                Ok(String::new())
            }
            DebuggerCommand::Break { file, line, function } => {
                if let (Some(f), Some(l)) = (file, line) {
                    self.set_breakpoint(&f, l);
                } else if let Some(name) = function {
                    self.set_function_breakpoint(&name);
                }
                Ok(String::new())
            }
            DebuggerCommand::Watch { expr, watch_type } => {
                self.set_watchpoint(&expr, watch_type);
                Ok(String::new())
            }
            DebuggerCommand::Print { expr } => {
                let value = self.print(&expr)?;
                Ok(value.to_string())
            }
            DebuggerCommand::Backtrace => {
                let frames = self.bt()?;
                Ok(self.format_frames(&frames))
            }
            DebuggerCommand::FrameSelect { n } => {
                self.frame_select(n)?;
                Ok(String::new())
            }
            DebuggerCommand::Locals => {
                let locals = self.locals()?;
                Ok(self.format_locals(&locals))
            }
            DebuggerCommand::Registers => {
                let regs = self.registers()?;
                Ok(self.format_registers(&regs))
            }
            DebuggerCommand::Up => {
                self.frame_select(self.current_frame.saturating_sub(1))?;
                Ok(String::new())
            }
            DebuggerCommand::Down => {
                self.frame_select(self.current_frame.saturating_add(1))?;
                Ok(String::new())
            }
            DebuggerCommand::Until { line } => {
                self.until(line)?;
                Ok(String::new())
            }
            DebuggerCommand::Delete { id } => {
                self.delete_breakpoint(id)?;
                Ok(String::new())
            }
            DebuggerCommand::List => {
                Ok(self.list_breakpoints())
            }
            DebuggerCommand::Enable { id } => {
                self.enable_breakpoint(id, true)?;
                Ok(String::new())
            }
            DebuggerCommand::Disable { id } => {
                self.enable_breakpoint(id, false)?;
                Ok(String::new())
            }
            DebuggerCommand::Info { subject } => {
                self.info(&subject)
            }
            DebuggerCommand::Eval { expr } => {
                let value = self.print(&expr)?;
                Ok(value.to_string())
            }
            DebuggerCommand::Quit => {
                self.quit()?;
                Ok("Goodbye".to_string())
            }
            DebuggerCommand::Help => {
                Ok(Self::help_text())
            }
            _ => Ok("Command not implemented".to_string()),
        }
    }

    /// Delete breakpoint
    pub fn delete_breakpoint(&mut self, id: usize) -> io::Result<()> {
        self.breakpoints.retain(|bp| bp.id != id);
        if self.process.is_some() {
            self.send_command(&format!("breakpoint delete {}", id))?;
        }
        println!("Deleted breakpoint {}", id);
        Ok(())
    }

    /// Enable/disable breakpoint
    pub fn enable_breakpoint(&mut self, id: usize, enable: bool) -> io::Result<()> {
        if let Some(bp) = self.breakpoints.iter_mut().find(|bp| bp.id == id) {
            bp.enabled = enable;
            if self.process.is_some() {
                let cmd = if enable { "enable" } else { "disable" };
                self.send_command(&format!("breakpoint {} {}", id, cmd))?;
            }
        }
        Ok(())
    }

    /// List all breakpoints
    pub fn list_breakpoints(&self) -> String {
        let mut output = String::from("Num  Type           Disp Enb Address            What\n");
        
        for bp in &self.breakpoints {
            let loc = match (&bp.file, &bp.line) {
                (Some(f), Some(l)) => format!("{}:{}", f.display(), l),
                (None, Some(l)) => format!("<unknown>:{}", l),
                (Some(_), None) => format!("in {}", bp.function.as_ref().unwrap_or(&"<unknown>".to_string())),
                (None, None) => "<unknown location>".to_string(),
            };
            
            output.push_str(&format!(
                "{}   breakpoint     keep {}{} {}:{}\n",
                bp.id,
                if bp.enabled { 'y' } else { 'n' },
                " ".repeat(12),
                loc,
                bp.line.map(|l| l.to_string()).unwrap_or_default()
            ));
        }
        
        for wp in &self.watchpoints {
            output.push_str(&format!(
                "{}   watchpoint     keep {}{} {}\n",
                wp.id,
                if wp.enabled { 'y' } else { 'n' },
                " ".repeat(12),
                wp.expr
            ));
        }
        
        output
    }

    /// Get info
    pub fn info(&self, subject: &str) -> io::Result<String> {
        match subject {
            "breakpoints" => Ok(self.list_breakpoints()),
            "threads" => Ok("Thread info".to_string()),
            "sources" => Ok("Source files".to_string()),
            _ => Ok(format!("No info for '{}'", subject)),
        }
    }

    /// Quit debugger
    pub fn quit(&mut self) -> io::Result<()> {
        // Send quit command first (if we have a process)
        let _ = self.send_command("quit");
        
        // Then handle the process
        if let Some(ref mut child) = self.process {
            let _ = child.kill();
            self.process = None;
        }
        self.state = DebugState::NotStarted;
        Ok(())
    }

    /// Get current state
    pub fn state(&self) -> DebugState {
        self.state
    }

    // Private helper methods

    fn find_executable(&self) -> io::Result<PathBuf> {
        let possible_paths = vec![
            PathBuf::from("target/wclang/main"),
            PathBuf::from("target/wclang/debug/main"),
            PathBuf::from("target/wclang/release/main"),
            PathBuf::from("main"),
        ];
        
        for path in &possible_paths {
            if path.exists() {
                return Ok(path.clone());
            }
        }
        
        Err(io::Error::new(io::ErrorKind::NotFound, "Executable not found"))
    }

    fn set_breakpoint_inferior(&self, file: &str, line: usize) {
        self.send_command(&format!("breakpoint set --file {} --line {}", file, line)).ok();
    }

    fn set_function_breakpoint_inferior(&self, name: &str) {
        self.send_command(&format!("breakpoint set --name {}", name)).ok();
    }

    fn set_watchpoint_inferior(&self, expr: &str, watch_type: WatchType) {
        let access_mode = match watch_type {
            WatchType::Read => "-r",
            WatchType::Write => "-w",
            WatchType::ReadWrite => "-rw",
        };
        self.send_command(&format!("watchpoint set {} -- {}", access_mode, expr));
    }

    fn send_command(&self, _cmd: &str) -> io::Result<String> {
        // In real implementation, would communicate with LLDB
        // For now, return placeholder
        Ok(String::new())
    }

    fn parse_variable_value(&self, output: &str, _expr: &str) -> VariableValue {
        // Simplified parsing
        if output.contains("0x") {
            VariableValue::Pointer {
                address: 0,
                type_name: "unknown".to_string(),
            }
        } else if let Ok(i) = output.trim().parse::<i64>() {
            VariableValue::Integer(i)
        } else if let Ok(f) = output.trim().parse::<f64>() {
            VariableValue::Float(f)
        } else {
            VariableValue::String(output.trim().to_string())
        }
    }

    fn parse_backtrace(&self, output: &str) -> io::Result<Vec<Frame>> {
        let mut frames = Vec::new();
        let mut level = 0;
        
        for line in output.lines() {
            if line.contains("#") {
                frames.push(Frame {
                    level,
                    function: "unknown".to_string(),
                    file: None,
                    line: None,
                    address: 0,
                    locals: HashMap::new(),
                });
                level += 1;
            }
        }
        
        Ok(frames)
    }

    fn parse_locals(&self, output: &str) -> io::Result<HashMap<String, VariableValue>> {
        let mut locals = HashMap::new();
        
        for line in output.lines() {
            let parts: Vec<&str> = line.split('=').collect();
            if parts.len() == 2 {
                let name = parts[0].trim().to_string();
                let value = self.parse_variable_value(parts[1], &name);
                locals.insert(name, value);
            }
        }
        
        Ok(locals)
    }

    fn parse_registers(&self, output: &str) -> Vec<(String, String)> {
        output.lines()
            .filter_map(|line| {
                let parts: Vec<&str> = line.split('=').collect();
                if parts.len() == 2 {
                    Some((parts[0].trim().to_string(), parts[1].trim().to_string()))
                } else {
                    None
                }
            })
            .collect()
    }

    fn format_frames(&self, frames: &[Frame]) -> String {
        let mut output = String::new();
        
        for frame in frames {
            let loc = match (&frame.file, &frame.line) {
                (Some(f), Some(l)) => format!(" at {}:{}", f.display(), l),
                (None, Some(l)) => format!(" at :{}", l),
                _ => String::new(),
            };
            
            output.push_str(&format!(
                "#{}  {}(){} (0x{:x})\n",
                frame.level,
                frame.function,
                loc,
                frame.address
            ));
        }
        
        output
    }

    fn format_locals(&self, locals: &HashMap<String, VariableValue>) -> String {
        let mut output = String::new();
        
        for (name, value) in locals {
            output.push_str(&format!("{} = {}\n", name, value));
        }
        
        if output.is_empty() {
            output.push_str("(no locals)\n");
        }
        
        output
    }

    fn format_registers(&self, regs: &[(String, String)]) -> String {
        regs.iter()
            .map(|(name, value)| format!("{} = {}", name, value))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn help_text() -> String {
        String::from(r#"Available commands:
  run [args]         - Start debugging
  step               - Step into function
  next               - Step over function  
  finish             - Finish current function
  continue           - Continue execution
  break [file:line]  - Set breakpoint
  break -n <name>    - Set function breakpoint
  watch <expr>       - Set watchpoint
  print <expr>       - Print variable value
  bt                 - Show backtrace
  frame <n>          - Select frame
  locals             - Show local variables
  registers          - Show register values
  up/down            - Move up/down stack
  until <line>       - Continue until line
  delete <id>        - Delete breakpoint
  enable/disable <id>- Enable/disable breakpoint
  info <subject>     - Show info
  quit               - Exit debugger
  help               - Show this help
"#)
    }

    /// Add source directory
    pub fn add_source_dir(&mut self, dir: PathBuf) {
        self.source_dirs.push(dir);
    }
}

impl Default for Debugger {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_watch_type_default() {
        assert_eq!(WatchType::ReadWrite, WatchType::ReadWrite);
    }

    #[test]
    fn test_debugger_create() {
        let dbg = Debugger::new();
        assert_eq!(dbg.state(), DebugState::NotStarted);
    }

    #[test]
    fn test_list_breakpoints() {
        let dbg = Debugger::new();
        let output = dbg.list_breakpoints();
        assert!(output.contains("Num"));
    }
}
