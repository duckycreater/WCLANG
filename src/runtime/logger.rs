// src/runtime/logger.rs
//! Structured Logging for WClang - Built on tracing
//! Provides log levels, file rotation, JSON output, and structured fields.

use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use once_cell::sync::Lazy;
use tracing_subscriber::{
    layer::SubscriberExt,
    util::SubscriberInitExt,
    EnvFilter,
    fmt,
    fmt::writer::MakeWriterExt,
};
use tracing::{Level, Event, Dispatch, dispatcher, Span, field};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use serde::Serialize;
use std::collections::HashMap;
use chrono::Local;

/// Log levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

impl LogLevel {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "trace" => LogLevel::Trace,
            "debug" => LogLevel::Debug,
            "info" => LogLevel::Info,
            "warn" | "warning" => LogLevel::Warn,
            "error" => LogLevel::Error,
            _ => LogLevel::Info,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Trace => "TRACE",
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }

    pub fn to_tracing(&self) -> Level {
        match self {
            LogLevel::Trace => Level::TRACE,
            LogLevel::Debug => Level::DEBUG,
            LogLevel::Info => Level::INFO,
            LogLevel::Warn => Level::WARN,
            LogLevel::Error => Level::ERROR,
        }
    }
}

/// Log output format
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LogFormat {
    Plain,
    Json,
    Colored,
}

/// Logger configuration
#[derive(Debug, Clone)]
pub struct LoggerConfig {
    pub level: LogLevel,
    pub format: LogFormat,
    pub include_file: bool,
    pub include_line: bool,
    pub include_target: bool,
    pub include_thread_id: bool,
    pub include_timestamp: bool,
    pub log_dir: Option<PathBuf>,
    pub file_rotation: FileRotation,
    pub max_file_size: usize,
    pub max_files: usize,
}

impl Default for LoggerConfig {
    fn default() -> Self {
        Self {
            level: LogLevel::Info,
            format: LogFormat::Colored,
            include_file: true,
            include_line: true,
            include_target: false,
            include_thread_id: false,
            include_timestamp: true,
            log_dir: None,
            file_rotation: FileRotation::Daily,
            max_file_size: 10 * 1024 * 1024, // 10MB
            max_files: 7,
        }
    }
}

impl LoggerConfig {
    pub fn new(level: LogLevel) -> Self {
        Self {
            level,
            ..Default::default()
        }
    }

    pub fn with_format(mut self, format: LogFormat) -> Self {
        self.format = format;
        self
    }

    pub fn with_file_logging(mut self, dir: PathBuf) -> Self {
        self.log_dir = Some(dir);
        self
    }

    pub fn with_rotation(mut self, rotation: FileRotation) -> Self {
        self.file_rotation = rotation;
        self
    }

    pub fn with_max_size(mut self, size: usize) -> Self {
        self.max_file_size = size;
        self
    }

    pub fn with_max_files(mut self, count: usize) -> Self {
        self.max_files = count;
        self
    }
}

/// File rotation strategy
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FileRotation {
    Minutely,
    Hourly,
    Daily,
    Never,
}

impl FileRotation {
    pub fn to_tracing(&self) -> Rotation {
        match self {
            FileRotation::Minutely => Rotation::MINUTELY,
            FileRotation::Hourly => Rotation::HOURLY,
            FileRotation::Daily => Rotation::DAILY,
            FileRotation::Never => Rotation::NEVER,
        }
    }
}

/// Log entry for structured logging
#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: String,
    pub message: String,
    pub target: Option<String>,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub fields: HashMap<String, serde_json::Value>,
}

impl LogEntry {
    pub fn new(level: &str, message: &str) -> Self {
        Self {
            timestamp: Local::now().format("%Y-%m-%dT%H:%M:%S%.3f").to_string(),
            level: level.to_string(),
            message: message.to_string(),
            target: None,
            file: None,
            line: None,
            fields: HashMap::new(),
        }
    }

    pub fn with_target(mut self, target: &str) -> Self {
        self.target = Some(target.to_string());
        self
    }

    pub fn with_location(mut self, file: &str, line: u32) -> Self {
        self.file = Some(file.to_string());
        self.line = Some(line);
        self
    }

    pub fn with_field<T: Serialize>(mut self, key: &str, value: T) -> Self {
        if let Ok(v) = serde_json::to_value(value) {
            self.fields.insert(key.to_string(), v);
        }
        self
    }
}

/// Global logger state
struct LoggerState {
    config: LoggerConfig,
    file_appender: Option<tracing_appender::non_blocking::WorkerGuard>,
}

static LOGGER_STATE: Lazy<RwLock<LoggerState>> = Lazy::new(|| {
    RwLock::new(LoggerState {
        config: LoggerConfig::default(),
        file_appender: None,
    })
});

/// Initialize the logger with configuration
pub fn init(config: LoggerConfig) -> Result<(), String> {
    let mut state = LOGGER_STATE.blocking_write();
    state.config = config.clone();

    // Build the subscriber
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(config.level.as_str()));

    let fmt_layer = match config.format {
        LogFormat::Json => {
            let layer = fmt::layer()
                .with_target(config.include_target)
                .with_thread_ids(config.include_thread_id)
                .with_thread_names(false)
                .with_file(config.include_file)
                .with_line_number(config.include_line)
                .with_target(false)
                .with_timer(std::time::SystemTime::now())
                .json();
            Some(layer)
        }
        LogFormat::Colored => {
            let layer = fmt::layer()
                .with_target(config.include_target)
                .with_thread_ids(config.include_thread_id)
                .with_thread_names(false)
                .with_file(config.include_file)
                .with_line_number(config.include_line)
                .with_target(false)
                .with_timer(std::time::SystemTime::now())
                .with_ansi(true);
            Some(layer)
        }
        LogFormat::Plain => {
            let layer = fmt::layer()
                .with_target(config.include_target)
                .with_thread_ids(config.include_thread_id)
                .with_thread_names(false)
                .with_file(config.include_file)
                .with_line_number(config.include_line)
                .with_target(false)
                .with_timer(std::time::SystemTime::now())
                .with_ansi(false);
            Some(layer)
        }
    };

    // Setup file logging if configured
    if let Some(log_dir) = &config.log_dir {
        let rotation = config.file_rotation.to_tracing();
        let file_appender = RollingFileAppender::new(
            rotation,
            log_dir,
            "wclang.log",
        );

        let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
        state.file_appender = Some(guard);

        let file_layer = fmt::layer()
            .with_target(config.include_target)
            .with_thread_ids(config.include_thread_id)
            .with_file(config.include_file)
            .with_line_number(config.include_line)
            .with_ansi(false)
            .with_timer(std::time::SystemTime::now())
            .with_writer(non_blocking);

        if let Some(fmt) = fmt_layer {
            tracing_subscriber::registry()
                .with(env_filter)
                .with(fmt)
                .with(file_layer)
                .init();
        } else {
            tracing_subscriber::registry()
                .with(env_filter)
                .with(file_layer)
                .init();
        }
    } else if let Some(fmt) = fmt_layer {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(fmt)
            .init();
    }

    Ok(())
}

/// Initialize with default config
pub fn init_default() {
    init(LoggerConfig::default()).expect("Failed to initialize logger");
}

/// Shutdown the logger
pub fn shutdown() {
    // Flush all pending logs
    tracing::dispatcher::get_default(|d| d.downcast::<tracing_subscriber::fmt::Subscriber>().ok());
}

/// Set log level at runtime
pub fn set_level(level: LogLevel) {
    if let Ok(mut state) = LOGGER_STATE.try_write() {
        state.config.level = level;
        // Note: This won't change the filter on existing subscriber
        // For dynamic filtering, use a different approach
    }
}

/// Get current log level
pub fn get_level() -> LogLevel {
    LOGGER_STATE.read().map(|s| s.config.level).unwrap_or(LogLevel::Info)
}

// ============================================================================
// Logging Macros
// ============================================================================

/// Log at trace level with optional fields
#[macro_export]
macro_rules! log_trace {
    ($($arg:tt)*) => {
        tracing::trace!($($arg)*)
    };
}

/// Log at debug level with optional fields
#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        tracing::debug!($($arg)*)
    };
}

/// Log at info level with optional fields
#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        tracing::info!($($arg)*)
    };
}

/// Log at warn level with optional fields
#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        tracing::warn!($($arg)*)
    };
}

/// Log at error level with optional fields
#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        tracing::error!($($arg)*)
    };
}

// ============================================================================
// Structured Logging Functions
// ============================================================================

/// Log a structured message
pub fn log(level: LogLevel, message: &str) {
    match level {
        LogLevel::Trace => tracing::trace!("{}", message),
        LogLevel::Debug => tracing::debug!("{}", message),
        LogLevel::Info => tracing::info!("{}", message),
        LogLevel::Warn => tracing::warn!("{}", message),
        LogLevel::Error => tracing::error!("{}", message),
    }
}

/// Log with structured fields
pub fn log_with_fields(level: LogLevel, message: &str, fields: &[(&str, &str)]) {
    match level {
        LogLevel::Trace => {
            let span = tracing::trace_span!("log");
            let _guard = span.enter();
            tracing::info!(message = message; 
                {} = fields.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>()
            );
        }
        LogLevel::Debug => {
            tracing::debug!(message = message; 
                {} = fields.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>()
            );
        }
        LogLevel::Info => {
            tracing::info!(message = message; 
                {} = fields.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>()
            );
        }
        LogLevel::Warn => {
            tracing::warn!(message = message; 
                {} = fields.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>()
            );
        }
        LogLevel::Error => {
            tracing::error!(message = message; 
                {} = fields.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>()
            );
        }
    }
}

/// Create a log entry and return as JSON string
pub fn create_log_entry(level: LogLevel, message: &str) -> LogEntry {
    LogEntry::new(level.as_str(), message)
}

/// Log and return entry as JSON
pub fn log_json(level: LogLevel, message: &str, fields: HashMap<String, serde_json::Value>) -> String {
    let mut entry = LogEntry::new(level.as_str(), message);
    entry.fields = fields;
    let json = serde_json::to_string(&entry).unwrap_or_default();
    
    log(level, &format!("{} | {}", message, json));
    
    json
}

// ============================================================================
// Performance Logging
// ============================================================================

/// Measure execution time of a block
pub struct Timer {
    name: String,
    start: std::time::Instant,
}

impl Timer {
    pub fn new(name: &str) -> Self {
        tracing::debug!("Timer started: {}", name);
        Self {
            name: name.to_string(),
            start: std::time::Instant::now(),
        }
    }

    pub fn elapsed_ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.0
    }

    pub fn elapsed_secs(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        let elapsed = self.start.elapsed();
        tracing::info!(
            target: "perf",
            timer = %self.name,
            duration_ms = elapsed.as_millis(),
            "Timer completed: {} took {:?}", 
            self.name, 
            elapsed
        );
    }
}

/// Macro to measure execution time
#[macro_export]
macro_rules! measure_time {
    ($name:expr, $block:expr) => {{
        let _timer = $crate::runtime::logger::Timer::new($name);
        $block
    }};
}

// ============================================================================
// WClang Built-in Logging Functions
// ============================================================================

use crate::backend::values::{RuntimeVal, ExecError};

/// Built-in logging functions for WClang
pub fn call_log_builtin(name: &str, args: &[RuntimeVal]) -> Result<RuntimeVal, ExecError> {
    match name {
        "log" | "log_info" => {
            let msg = args.iter()
                .map(|v| format!("{}", v))
                .collect::<Vec<_>>()
                .join(" ");
            log(LogLevel::Info, &msg);
            Ok(RuntimeVal::Null)
        }
        "log_debug" => {
            let msg = args.iter()
                .map(|v| format!("{}", v))
                .collect::<Vec<_>>()
                .join(" ");
            log(LogLevel::Debug, &msg);
            Ok(RuntimeVal::Null)
        }
        "log_warn" => {
            let msg = args.iter()
                .map(|v| format!("{}", v))
                .collect::<Vec<_>>()
                .join(" ");
            log(LogLevel::Warn, &msg);
            Ok(RuntimeVal::Null)
        }
        "log_error" => {
            let msg = args.iter()
                .map(|v| format!("{}", v))
                .collect::<Vec<_>>()
                .join(" ");
            log(LogLevel::Error, &msg);
            Ok(RuntimeVal::Null)
        }
        "log_trace" => {
            let msg = args.iter()
                .map(|v| format!("{}", v))
                .collect::<Vec<_>>()
                .join(" ");
            log(LogLevel::Trace, &msg);
            Ok(RuntimeVal::Null)
        }
        _ => Err(ExecError::Error(format!("Unknown log function: {}", name))),
    }
}

// ============================================================================
// Global Logger Instance
// ============================================================================

/// Initialize logging with JSON format
pub fn init_json_logging(log_dir: Option<PathBuf>) -> Result<(), String> {
    let config = LoggerConfig::default()
        .with_format(LogFormat::Json)
        .with_file_logging(log_dir.unwrap_or_else(|| PathBuf::from(".")));
    init(config)
}

/// Initialize logging for production
pub fn init_production() -> Result<(), String> {
    let config = LoggerConfig::default()
        .with_format(LogFormat::Json)
        .with_file_logging(PathBuf::from("logs"))
        .with_rotation(FileRotation::Daily)
        .with_max_files(30);
    init(config)
}
