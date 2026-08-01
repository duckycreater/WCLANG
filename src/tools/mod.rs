//! Tooling Module for WClang
//!
//! Provides package manager, formatter, linter, REPL, build system tools,
//! and an optional Language Server (gated behind the `lsp` cargo feature).

pub mod agent;
pub mod formatter;
pub mod linter;
pub mod repl;
pub mod build;
pub mod package_manager;
pub mod debugger;
pub mod profiler;
pub mod secrets;
pub mod ai_explainer;
pub mod auto_fix;

#[cfg(feature = "lsp")]
pub mod lsp;

pub use agent::AgenticAssistant;
pub use formatter::Formatter;
pub use linter::Linter;
pub use repl::Repl;
pub use build::BuildSystem;
pub use package_manager::{
    run_command, load_manifest, save_manifest, resolve_deps, verify_checksums, parse_constraint,
    Command, Constraint, Lockfile, LockedPackage, Package,
    DEFAULT_REGISTRY_URL, LOCKFILE_FILE, MANIFEST_FILE,
};
pub use debugger::Debugger;
pub use profiler::Profiler;
pub use ai_explainer::{AiExplainer, Diagnostic, Explanation, Severity};
pub use auto_fix::{AutoFixEngine, FixResult, FixPattern};
