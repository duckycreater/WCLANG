//! Build System for WClang
//! 
//! Provides incremental compilation, parallel builds, and project management.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, ExitStatus};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(feature = "rayon")]
use rayon::prelude::*;

#[cfg(windows)]
use std::os::windows::process::ExitStatusExt;

#[cfg(windows)]
fn exit_failure() -> ExitStatus {
    ExitStatus::from_raw(1)
}

#[cfg(not(windows))]
fn exit_failure() -> ExitStatus {
    ExitStatus::from_raw(1)
}

/// Build command types
#[derive(Debug, Clone)]
pub enum BuildCommand {
    Build { target: Option<String>, release: bool },
    Run { args: Vec<String> },
    Test { test_filter: Option<String> },
    Clean,
    Check,
    Doc,
    Bench,
}

/// Build target configuration
#[derive(Debug, Clone)]
pub struct BuildTarget {
    /// Target name
    pub name: String,
    /// Source files
    pub sources: Vec<PathBuf>,
    /// Dependencies
    pub dependencies: Vec<String>,
    /// Output type
    pub output_type: OutputType,
    /// Compiler flags
    pub flags: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum OutputType {
    Binary,
    Library,
    WebAssembly,
    #[cfg(target_os = "windows")]
    Windows,
}

/// Build artifact
#[derive(Debug, Clone)]
pub struct BuildArtifact {
    pub path: PathBuf,
    pub hash: String,
    pub timestamp: u64,
    pub size: u64,
}

/// Build configuration
#[derive(Debug, Clone)]
pub struct BuildConfig {
    pub project_root: PathBuf,
    pub out_dir: PathBuf,
    pub target_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub optimization_level: OptimizationLevel,
    pub incremental: bool,
    pub parallel_jobs: Option<usize>,
    pub features: Vec<String>,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            project_root: PathBuf::from("."),
            out_dir: PathBuf::from("target/wclang"),
            target_dir: PathBuf::from("target"),
            cache_dir: PathBuf::from("target/.cache"),
            optimization_level: OptimizationLevel::Default,
            incremental: true,
            parallel_jobs: None,
            features: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptimizationLevel {
    None,
    Less,
    Default,
    Aggressive,
}

/// Build result
#[derive(Debug)]
pub struct BuildResult {
    pub success: bool,
    pub artifacts: Vec<BuildArtifact>,
    pub compilation_time_ms: u64,
    pub errors: Vec<BuildError>,
    pub warnings: Vec<BuildWarning>,
}

#[derive(Debug, Clone)]
pub struct BuildError {
    pub file: PathBuf,
    pub line: usize,
    pub column: usize,
    pub message: String,
    pub code: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BuildWarning {
    pub file: PathBuf,
    pub line: usize,
    pub message: String,
}

/// WClang build system
pub struct BuildSystem {
    config: BuildConfig,
    /// File change tracking
    file_states: Arc<RwLock<HashMap<PathBuf, FileState>>>,
    /// Build cache
    cache: Arc<RwLock<BuildCache>>,
    /// Compilation units
    units: Arc<RwLock<Vec<CompilationUnit>>>,
}

#[derive(Debug, Clone)]
struct FileState {
    path: PathBuf,
    hash: String,
    modified: u64,
}

#[derive(Debug, Clone, Default)]
struct BuildCache {
    artifacts: HashMap<String, BuildArtifact>,
    dependencies: HashMap<PathBuf, Vec<PathBuf>>,
}

#[derive(Debug, Clone)]
struct CompilationUnit {
    source_file: PathBuf,
    object_file: PathBuf,
    dependencies: Vec<PathBuf>,
    compiled: bool,
    last_hash: Option<String>,
}

impl BuildSystem {
    /// Create a new build system for the project
    pub fn new(project_root: PathBuf) -> Self {
        let mut config = BuildConfig::default();
        config.project_root = project_root.clone();
        
        Self {
            config,
            file_states: Arc::new(RwLock::new(HashMap::new())),
            cache: Arc::new(RwLock::new(BuildCache::default())),
            units: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Build the project
    pub fn build(&mut self, target: Option<&str>) -> BuildResult {
        let start = std::time::Instant::now();
        
        // Discover source files
        let sources = self.discover_sources();
        
        // Create compilation units
        self.setup_compilation_units(&sources);
        
        // Perform incremental build
        let dirty_units = self.find_dirty_units();
        
        let errors = Vec::new();
        let warnings = Vec::new();
        
        // Compile dirty units
        #[cfg(feature = "rayon")]
        if let Some(jobs) = self.config.parallel_jobs {
            self.compile_parallel(&dirty_units, jobs);
        } else {
            self.compile_sequential(&dirty_units);
        }
        
        #[cfg(not(feature = "rayon"))]
        self.compile_sequential(&dirty_units);
        
        // Link artifacts
        let artifacts = self.link_artifacts(target);
        
        let elapsed = start.elapsed().as_millis() as u64;
        
        BuildResult {
            success: errors.is_empty(),
            artifacts,
            compilation_time_ms: elapsed,
            errors,
            warnings,
        }
    }

    /// Run the built executable
    pub fn run(&mut self, args: &[String]) -> std::process::ExitStatus {
        // Build first
        let result = self.build(None);
        
        if !result.success {
            eprintln!("Build failed, cannot run");
            return exit_failure();
        }
        
        // Find executable
        let exe_path = self.find_executable();
        
        if let Some(path) = exe_path {
            let mut cmd = Command::new(&path);
            cmd.args(args);
            cmd.stdout(Stdio::inherit());
            cmd.stderr(Stdio::inherit());
            cmd.stdin(Stdio::inherit());
            
            cmd.status().unwrap_or_else(|_| {
                eprintln!("Failed to run executable");
                exit_failure()
            })
        } else {
            eprintln!("No executable found");
            exit_failure()
        }
    }

    /// Run tests
    pub fn test(&mut self, filter: Option<&str>) -> BuildResult {
        // Build with test configuration
        self.config.features.push("test".to_string());
        let result = self.build(None);
        self.config.features.pop();
        
        // Run test harness
        if result.success {
            self.run_test_harness(filter);
        }
        
        result
    }

    /// Clean build artifacts
    pub fn clean(&self) -> std::io::Result<()> {
        // Remove target directory
        if self.config.target_dir.exists() {
            remove_dir_recursive(&self.config.target_dir)?;
        }
        
        // Clear cache
        let mut cache = self.cache.write().unwrap();
        cache.artifacts.clear();
        
        Ok(())
    }

    /// Type check without building
    pub fn check(&self) -> BuildResult {
        let start = std::time::Instant::now();
        
        let sources = self.discover_sources();
        let mut errors = Vec::new();
        
        for source in &sources {
            // Run type checker
            match self.type_check_file(source) {
                Ok(msgs) => errors.extend(msgs),
                Err(e) => errors.push(BuildError {
                    file: source.clone(),
                    line: 0,
                    column: 0,
                    message: e,
                    code: None,
                }),
            }
        }
        
        let elapsed = start.elapsed().as_millis() as u64;
        
        BuildResult {
            success: errors.is_empty(),
            artifacts: Vec::new(),
            compilation_time_ms: elapsed,
            errors,
            warnings: Vec::new(),
        }
    }

    /// Generate documentation
    pub fn doc(&self) -> std::io::Result<PathBuf> {
        let doc_dir = self.config.project_root.join("target/doc");
        std::fs::create_dir_all(&doc_dir)?;
        
        // Run doc generator
        let sources = self.discover_sources();
        for source in &sources {
            self.generate_doc_for_file(source, &doc_dir)?;
        }
        
        Ok(doc_dir)
    }

    // Private helper methods

    fn discover_sources(&self) -> Vec<PathBuf> {
        let mut sources = Vec::new();
        let src_dir = self.config.project_root.join("src");
        
        if src_dir.exists() {
            self.collect_sources_recursive(&src_dir, &mut sources);
        }
        
        sources
    }

    fn collect_sources_recursive(&self, dir: &Path, sources: &mut Vec<PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    self.collect_sources_recursive(&path, sources);
                } else if let Some(ext) = path.extension() {
                    if ext == "wc" || ext == "wclang" {
                        sources.push(path);
                    }
                }
            }
        }
    }

    fn setup_compilation_units(&self, sources: &[PathBuf]) {
        let mut units = self.units.write().unwrap();
        units.clear();
        
        for source in sources {
            let object_file = self.source_to_object(source);
            units.push(CompilationUnit {
                source_file: source.clone(),
                object_file,
                dependencies: self.find_dependencies(source),
                compiled: false,
                last_hash: None,
            });
        }
    }

    fn source_to_object(&self, source: &Path) -> PathBuf {
        let relative = source.strip_prefix(&self.config.project_root)
            .unwrap_or(source);
        self.config.out_dir.join(relative)
            .with_extension("o")
    }

    fn find_dependencies(&self, source: &Path) -> Vec<PathBuf> {
        // Parse imports/uses from source file
        let content = std::fs::read_to_string(source).unwrap_or_default();
        let mut deps = Vec::new();
        
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("use ") || trimmed.starts_with("import ") {
                // Extract module path
                let path = trimmed[4..].trim_end_matches(';').trim();
                let module_path = self.config.project_root.join("src")
                    .join(path.replace("::", "/"))
                    .with_extension("wc");
                if module_path.exists() {
                    deps.push(module_path);
                }
            }
        }
        
        deps
    }

    fn find_dirty_units(&self) -> Vec<PathBuf> {
        let mut dirty = Vec::new();
        let units = self.units.read().unwrap();
        let file_states = self.file_states.read().unwrap();
        
        for unit in units.iter() {
            let current_hash = self.compute_file_hash(&unit.source_file);
            let last_hash = unit.last_hash.clone();
            
            if current_hash.is_err() {
                continue;
            }
            
            let current_hash = current_hash.unwrap();
            
            // Check if source changed
            let source_dirty = last_hash.as_ref() != Some(&current_hash);
            
            // Check if dependencies changed
            let deps_dirty = unit.dependencies.iter().any(|dep| {
                if let Ok(dep_hash) = self.compute_file_hash(dep) {
                    if let Some(state) = file_states.get(dep) {
                        return state.hash != dep_hash;
                    }
                    return true;
                }
                false
            });
            
            if source_dirty || deps_dirty {
                dirty.push(unit.source_file.clone());
            }
        }
        
        dirty
    }

    fn compute_file_hash(&self, path: &Path) -> std::io::Result<String> {
        let content = std::fs::read(path)?;
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        
        Ok(format!("{:x}", hasher.finish()))
    }

    fn compile_sequential(&self, sources: &[PathBuf]) {
        for source in sources {
            if let Err(e) = self.compile_single(source) {
                eprintln!("Error compiling {}: {}", source.display(), e);
            }
        }
    }

    #[cfg(feature = "rayon")]
    fn compile_parallel(&self, sources: &[PathBuf], jobs: usize) {
        use rayon::ThreadPoolBuilder;
        
        let pool = ThreadPoolBuilder::new()
            .num_threads(jobs)
            .build()
            .unwrap();
        
        pool.install(|| {
            sources.par_iter().for_each(|source| {
                if let Err(e) = self.compile_single(source) {
                    eprintln!("Error compiling {}: {}", source.display(), e);
                }
            });
        });
    }

    fn compile_single(&self, source: &Path) -> std::io::Result<()> {
        // Create output directory
        if let Some(parent) = self.source_to_object(source).parent() {
            std::fs::create_dir_all(parent)?;
        }
        
        // In real implementation, this would invoke the compiler
        // For now, we just mark the file as compiled
        let mut units = self.units.write().unwrap();
        if let Some(unit) = units.iter_mut().find(|u| u.source_file == *source) {
            unit.compiled = true;
            unit.last_hash = Some(self.compute_file_hash(source)?);
        }
        
        Ok(())
    }

    fn link_artifacts(&self, _target: Option<&str>) -> Vec<BuildArtifact> {
        let mut artifacts = Vec::new();
        let units = self.units.read().unwrap();
        
        for unit in units.iter() {
            if unit.compiled {
                artifacts.push(BuildArtifact {
                    path: unit.object_file.clone(),
                    hash: unit.last_hash.clone().unwrap_or_default(),
                    timestamp: SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0),
                    size: std::fs::metadata(&unit.object_file)
                        .map(|m| m.len())
                        .unwrap_or(0),
                });
            }
        }
        
        artifacts
    }

    fn find_executable(&self) -> Option<PathBuf> {
        // Look for main.wc or entry point
        let possible_main = self.config.out_dir.join("main");
        
        #[cfg(windows)]
        let possible_exe = possible_main.with_extension("exe");
        #[cfg(not(windows))]
        let possible_exe = possible_main;
        
        if possible_exe.exists() {
            Some(possible_exe)
        } else {
            None
        }
    }

    fn run_test_harness(&self, _filter: Option<&str>) {
        // Run test runner
        println!("Running tests...");
    }

    fn type_check_file(&self, source: &Path) -> Result<Vec<BuildError>, String> {
        // Placeholder for type checking
        Ok(Vec::new())
    }

    fn generate_doc_for_file(&self, source: &Path, _doc_dir: &Path) -> std::io::Result<()> {
        // Placeholder for documentation generation
        println!("Generating docs for {}", source.display());
        Ok(())
    }

    /// Get build configuration
    pub fn config(&self) -> &BuildConfig {
        &self.config
    }

    /// Update build configuration
    pub fn set_config(&mut self, config: BuildConfig) {
        self.config = config;
    }

    /// Enable/disable incremental builds
    pub fn set_incremental(&mut self, enabled: bool) {
        self.config.incremental = enabled;
    }

    /// Set optimization level
    pub fn set_optimization(&mut self, level: OptimizationLevel) {
        self.config.optimization_level = level;
    }

    /// Get compilation statistics
    pub fn stats(&self) -> BuildStats {
        let units = self.units.read().unwrap();
        BuildStats {
            total_units: units.len(),
            compiled_units: units.iter().filter(|u| u.compiled).count(),
            cached_units: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BuildStats {
    pub total_units: usize,
    pub compiled_units: usize,
    pub cached_units: usize,
}

fn remove_dir_recursive(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let entry_path = entry.path();
            if entry_path.is_dir() {
                remove_dir_recursive(&entry_path)?;
            } else {
                std::fs::remove_file(entry_path)?;
            }
        }
        std::fs::remove_dir(path)?;
    } else {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_source_discovery() {
        let system = BuildSystem::new(PathBuf::from("."));
        let sources = system.discover_sources();
        // May be empty if no .wc files exist
        assert!(sources.iter().all(|p| {
            p.extension().map(|e| e == "wc" || e == "wclang").unwrap_or(false)
        }));
    }

    #[test]
    fn test_build_config_default() {
        let config = BuildConfig::default();
        assert!(config.incremental);
        assert_eq!(config.optimization_level, OptimizationLevel::Default);
    }
}
