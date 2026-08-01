//! Package Manager for WClang (`wpm`)
//!
//! Provides the `wpm` (WClang Package Manager) command line interface for
//! managing WClang projects and their dependencies. The package manager
//! maintains a `wpm.toml` manifest and produces a deterministic
//! `wpm.lock` lockfile after dependency resolution.
//!
//! ## Manifest format (`wpm.toml`)
//!
//! ```toml
//! [package]
//! name = "my_app"
//! version = "0.1.0"
//! description = "My application"
//! authors = ["WClang Team <team@wclang.org>"]
//! license = "MIT"
//! wclang = ">=0.5.0"
//! source = "."
//!
//! [dependencies]
//! serde = "1.0"
//! tokio = { version = "1.35", features = ["full"] }
//!
//! [dev-dependencies]
//! criterion = "0.5"
//! ```
//!
//! Both flat strings (`serde = "1.0"`) and inline tables
//! (`tokio = { version = "1.35", features = ["full"] }`) are accepted
//! for dependency entries; only the `version` field is used for
//! resolution.
//!
//! ## Version constraints
//!
//! - `1.2.3`  — exact match
//! - `^1.2.3` — caret (compatible release, `>=1.2.3, <2.0.0`)
//! - `~1.2.3` — tilde (patch-level changes, `>=1.2.3, <1.3.0`)
//! - `>=1.2.3` — comparison operators (also `<=`, `>`, `<`, `=`)

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::de::Error as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Default registry URL used when one is not supplied.
pub const DEFAULT_REGISTRY_URL: &str = "https://registry.wclang.org";
/// Default package version used for fresh manifests.
pub const DEFAULT_PACKAGE_VERSION: &str = "0.1.0";
/// Manifest file name.
pub const MANIFEST_FILE: &str = "wpm.toml";
/// Lockfile file name.
pub const LOCKFILE_FILE: &str = "wpm.lock";

/// A WClang package manifest parsed from `wpm.toml`.
///
/// Dependencies are stored as a flat `name → version-constraint` map.
/// When reading, both `"1.0"` and `{ version = "1.35", features = [...] }`
/// are accepted and only the `version` field is retained.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    /// Package name (crate-style identifier).
    pub name: String,
    /// Semantic version string.
    pub version: String,
    /// One-line description shown by registries and `wpm list`.
    pub description: String,
    /// List of author strings.
    pub authors: Vec<String>,
    /// SPDX-style license identifier.
    pub license: String,
    /// Runtime dependencies, mapping name → version requirement.
    pub dependencies: HashMap<String, String>,
    /// Development-only dependencies.
    pub dev_dependencies: HashMap<String, String>,
    /// Required WClang toolchain version (e.g. ">=0.5.0").
    pub wclang_version: String,
    /// Where the source lives (path, git URL, or registry slug).
    pub source: String,
}

impl Default for Package {
    fn default() -> Self {
        Self {
            name: "unnamed".to_string(),
            version: DEFAULT_PACKAGE_VERSION.to_string(),
            description: String::new(),
            authors: Vec::new(),
            license: "MIT".to_string(),
            dependencies: HashMap::new(),
            dev_dependencies: HashMap::new(),
            wclang_version: ">=0.5.0".to_string(),
            source: ".".to_string(),
        }
    }
}

impl Serialize for Package {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("name", &self.name)?;
        map.serialize_entry("version", &self.version)?;
        if !self.description.is_empty() {
            map.serialize_entry("description", &self.description)?;
        }
        if !self.authors.is_empty() {
            map.serialize_entry("authors", &self.authors)?;
        }
        if !self.license.is_empty() {
            map.serialize_entry("license", &self.license)?;
        }
        if !self.wclang_version.is_empty() {
            map.serialize_entry("wclang", &self.wclang_version)?;
        }
        if !self.source.is_empty() {
            map.serialize_entry("source", &self.source)?;
        }
        if !self.dependencies.is_empty() {
            map.serialize_entry("dependencies", &self.dependencies)?;
        }
        if !self.dev_dependencies.is_empty() {
            map.serialize_entry("dev-dependencies", &self.dev_dependencies)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Package {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = toml::Value::deserialize(deserializer)?;
        deserialize_package(raw).map_err(D::Error::custom)
    }
}

fn deserialize_package(value: toml::Value) -> Result<Package, String> {
    let table = value
        .as_table()
        .ok_or_else(|| "manifest root must be a TOML table".to_string())?;

    let name = table
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "manifest is missing `name`".to_string())?
        .to_string();
    let version = table
        .get("version")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "manifest is missing `version`".to_string())?
        .to_string();
    let description = table
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let authors = table
        .get("authors")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let license = table
        .get("license")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let wclang_version = table
        .get("wclang")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let source = table
        .get("source")
        .and_then(|v| v.as_str())
        .unwrap_or(".")
        .to_string();

    let dependencies = table
        .get("dependencies")
        .map(parse_dep_map)
        .transpose()?
        .unwrap_or_default();
    let dev_dependencies = table
        .get("dev-dependencies")
        .map(parse_dep_map)
        .transpose()?
        .unwrap_or_default();

    Ok(Package {
        name,
        version,
        description,
        authors,
        license,
        dependencies,
        dev_dependencies,
        wclang_version,
        source,
    })
}

fn parse_dep_map(value: &toml::Value) -> Result<HashMap<String, String>, String> {
    let table = value
        .as_table()
        .ok_or_else(|| "dependency table must be a TOML table".to_string())?;
    let mut out = HashMap::new();
    for (name, dep) in table.iter() {
        let constraint = match dep {
            toml::Value::String(s) => s.clone(),
            toml::Value::Table(t) => t
                .get("version")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    format!("dependency `{}` table entry is missing `version`", name)
                })?
                .to_string(),
            other => {
                return Err(format!(
                    "dependency `{}` has unsupported value: {:?}",
                    name, other
                ))
            }
        };
        out.insert(name.clone(), constraint);
    }
    Ok(out)
}

/// Serialize a [`Package`] manifest to a pretty TOML string.
pub fn package_to_toml(pkg: &Package) -> Result<String, String> {
    let mut root = toml::map::Map::new();
    root.insert("name".to_string(), toml::Value::String(pkg.name.clone()));
    root.insert(
        "version".to_string(),
        toml::Value::String(pkg.version.clone()),
    );
    if !pkg.description.is_empty() {
        root.insert(
            "description".to_string(),
            toml::Value::String(pkg.description.clone()),
        );
    }
    if !pkg.authors.is_empty() {
        root.insert(
            "authors".to_string(),
            toml::Value::Array(
                pkg.authors
                    .iter()
                    .cloned()
                    .map(toml::Value::String)
                    .collect(),
            ),
        );
    }
    if !pkg.license.is_empty() {
        root.insert(
            "license".to_string(),
            toml::Value::String(pkg.license.clone()),
        );
    }
    if !pkg.wclang_version.is_empty() {
        root.insert(
            "wclang".to_string(),
            toml::Value::String(pkg.wclang_version.clone()),
        );
    }
    if !pkg.source.is_empty() {
        root.insert(
            "source".to_string(),
            toml::Value::String(pkg.source.clone()),
        );
    }
    if !pkg.dependencies.is_empty() {
        root.insert(
            "dependencies".to_string(),
            toml::Value::Table(serialize_dep_map(&pkg.dependencies)),
        );
    }
    if !pkg.dev_dependencies.is_empty() {
        root.insert(
            "dev-dependencies".to_string(),
            toml::Value::Table(serialize_dep_map(&pkg.dev_dependencies)),
        );
    }
    toml::to_string_pretty(&toml::Value::Table(root))
        .map_err(|e| format!("failed to serialize manifest: {}", e))
}

fn serialize_dep_map(
    map: &HashMap<String, String>,
) -> toml::map::Map<String, toml::Value> {
    let mut out = toml::map::Map::new();
    for (k, v) in map {
        out.insert(k.clone(), toml::Value::String(v.clone()));
    }
    out
}

/// A locked dependency entry.
///
/// The lockfile stores the exact version that was resolved together
/// with the URL the tarball was fetched from and its SHA-256 digest.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LockedPackage {
    /// Package name.
    pub name: String,
    /// Resolved semantic version.
    pub version: String,
    /// URL the package was fetched from (may be a registry URL, git URL, or local path).
    pub source_url: String,
    /// SHA-256 checksum of the downloaded artifact.
    pub sha256: String,
    /// Names of transitive dependencies that this package pulled in.
    #[serde(default)]
    pub dependencies: Vec<String>,
}

/// Lockfile (`wpm.lock`) written after `wpm install`.
///
/// The lockfile is deterministic and contains a checksum of the
/// resolved dependency list so that tampering can be detected.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Lockfile {
    /// Resolved packages in a stable order.
    pub packages: Vec<LockedPackage>,
    /// Timestamp at which the lockfile was generated.
    pub generated_at: DateTime<Utc>,
    /// SHA-256 of the canonical (sorted) package list.
    pub checksum: String,
}

impl Lockfile {
    /// Recompute the canonical checksum of the package list.
    pub fn recompute_checksum(&mut self) {
        self.checksum = compute_lockfile_checksum(&self.packages);
    }
}

/// Subcommands supported by the `wpm` driver.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Create a fresh `wpm.toml` in the current directory.
    Init,
    /// Add a dependency: `Add(name, version_constraint)`.
    Add(String, String),
    /// Remove a dependency: `Remove(name)`.
    Remove(String),
    /// Resolve and download all dependencies declared in `wpm.toml`.
    Install,
    /// Re-resolve all dependencies (re-pin to latest allowed versions).
    Update,
    /// Publish the current package to the registry.
    Publish,
    /// Search the registry for a package by name.
    Search(String),
    /// List declared dependencies.
    List,
    /// Generate `wpm.lock` without downloading anything.
    Lock,
    /// Verify checksums of cached artifacts against `wpm.lock`.
    Verify,
}

impl Command {
    /// Parse a textual command (`add serde 1.0`) into a [`Command`].
    ///
    /// Returns `None` if `name` is not a recognized verb.
    pub fn parse(name: &str, args: &[String]) -> Option<Self> {
        match name {
            "init" => Some(Command::Init),
            "add" => {
                let pkg = args.first().cloned().unwrap_or_default();
                let ver = args.get(1).cloned().unwrap_or_else(|| "*".to_string());
                Some(Command::Add(pkg, ver))
            }
            "remove" | "rm" => {
                let pkg = args.first().cloned().unwrap_or_default();
                Some(Command::Remove(pkg))
            }
            "install" | "i" => Some(Command::Install),
            "update" | "up" => Some(Command::Update),
            "publish" | "pub" => Some(Command::Publish),
            "search" => {
                let q = args.first().cloned().unwrap_or_default();
                Some(Command::Search(q))
            }
            "list" | "ls" => Some(Command::List),
            "lock" => Some(Command::Lock),
            "verify" | "check" => Some(Command::Verify),
            _ => None,
        }
    }
}

/// Load and parse a manifest file from disk.
pub fn load_manifest(path: &Path) -> Result<Package, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("failed to read manifest {}: {}", path.display(), e))?;
    let pkg: Package = toml::from_str(&raw)
        .map_err(|e| format!("failed to parse manifest {}: {}", path.display(), e))?;
    if pkg.name.trim().is_empty() {
        return Err("manifest is missing `name`".to_string());
    }
    if pkg.version.trim().is_empty() {
        return Err("manifest is missing `version`".to_string());
    }
    Ok(pkg)
}

/// Serialize and persist a manifest to disk.
pub fn save_manifest(pkg: &Package, path: &Path) -> Result<(), String> {
    let body = package_to_toml(pkg)?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {}", parent.display(), e))?;
        }
    }
    fs::write(path, body)
        .map_err(|e| format!("failed to write manifest {}: {}", path.display(), e))?;
    Ok(())
}

/// Resolve all dependencies declared in `root` against a registry.
///
/// Resolution is a best-effort single-pass algorithm: each declared
/// dependency is looked up in the (mock) registry, pinned to the
/// newest published version that satisfies its constraint, and then
/// recursively resolved for transitive dependencies.
pub fn resolve_deps(root: &Package, registry_url: &str) -> Result<Vec<LockedPackage>, String> {
    let mut registry = MockRegistry::new(registry_url);
    let mut resolved: Vec<LockedPackage> = Vec::new();
    let mut seen: HashMap<String, String> = HashMap::new();

    // Process runtime dependencies first.
    for (name, constraint) in &root.dependencies {
        resolve_into(&mut registry, name, constraint, &mut resolved, &mut seen)?;
    }
    // Then dev-dependencies.
    for (name, constraint) in &root.dev_dependencies {
        resolve_into(&mut registry, name, constraint, &mut resolved, &mut seen)?;
    }
    Ok(resolved)
}

fn resolve_into(
    registry: &mut MockRegistry,
    name: &str,
    constraint: &str,
    resolved: &mut Vec<LockedPackage>,
    seen: &mut HashMap<String, String>,
) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("dependency name cannot be empty".to_string());
    }
    if let Some(prev) = seen.get(name) {
        if !parse_constraint(constraint).satisfies(prev) {
            return Err(format!(
                "conflicting version constraints for `{}`: already pinned to {} but `{}` was requested",
                name, prev, constraint
            ));
        }
        return Ok(());
    }

    let parsed = parse_constraint(constraint);
    let version = registry.latest_compatible(name, &parsed).ok_or_else(|| {
        format!(
            "no compatible version found for `{}` (constraint `{}`)",
            name, constraint
        )
    })?;

    let source_url = registry.package_url(name, &version);
    let sha = registry.checksum(name, &version);

    let transitive = registry.transitive_deps(name, &version);
    for (tname, tconstraint) in transitive {
        resolve_into(registry, &tname, &tconstraint, resolved, seen)?;
    }

    seen.insert(name.to_string(), version.clone());
    resolved.push(LockedPackage {
        name: name.to_string(),
        version,
        source_url,
        sha256: sha,
        dependencies: seen_keys_to_vec(seen),
    });
    Ok(())
}

fn seen_keys_to_vec(seen: &HashMap<String, String>) -> Vec<String> {
    let mut keys: Vec<String> = seen.keys().cloned().collect();
    keys.sort();
    keys
}

/// Verify SHA-256 checksums of cached packages against `wpm.lock`.
pub fn verify_checksums(locks: &[LockedPackage], cache_dir: &Path) -> Result<(), String> {
    if !cache_dir.exists() {
        return Err(format!(
            "cache directory {} does not exist; run `wpm install` first",
            cache_dir.display()
        ));
    }

    let mut problems: Vec<String> = Vec::new();
    for locked in locks {
        let artifact = cache_dir.join(format!("{}-{}.tar.gz", locked.name, locked.version));
        if !artifact.exists() {
            problems.push(format!("  - missing artifact: {}", artifact.display()));
            continue;
        }
        let actual = sha256_of_file(&artifact)
            .map_err(|e| format!("failed to hash {}: {}", artifact.display(), e))?;
        if !actual.eq_ignore_ascii_case(&locked.sha256) {
            problems.push(format!(
                "  - checksum mismatch for {}: expected {} got {}",
                artifact.display(),
                locked.sha256,
                actual
            ));
        }
    }

    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("verification failed:\n{}", problems.join("\n")))
    }
}

/// Execute a [`Command`] inside `cwd`, reading & writing manifests and lockfiles as needed.
pub fn run_command(cmd: Command, cwd: &Path) -> Result<(), String> {
    let manifest_path = cwd.join(MANIFEST_FILE);
    let lockfile_path = cwd.join(LOCKFILE_FILE);
    let cache_dir = default_cache_dir();

    match cmd {
        Command::Init => {
            if manifest_path.exists() {
                return Err(format!(
                    "{} already exists; refusing to overwrite",
                    manifest_path.display()
                ));
            }
            let dir_name = cwd
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("unnamed")
                .to_string();
            let pkg = Package {
                name: dir_name,
                ..Package::default()
            };
            save_manifest(&pkg, &manifest_path)?;
            println!("Created manifest at {}", manifest_path.display());
            Ok(())
        }
        Command::Add(name, version) => {
            if name.is_empty() {
                return Err("`wpm add` requires a package name".to_string());
            }
            let mut pkg = if manifest_path.exists() {
                load_manifest(&manifest_path)?
            } else {
                Package::default()
            };
            pkg.dependencies.insert(name.clone(), version.clone());
            save_manifest(&pkg, &manifest_path)?;
            println!("Added `{} = \"{}\"` to {}", name, version, manifest_path.display());
            Ok(())
        }
        Command::Remove(name) => {
            if name.is_empty() {
                return Err("`wpm remove` requires a package name".to_string());
            }
            let mut pkg = load_manifest(&manifest_path)?;
            let removed = pkg.dependencies.remove(&name).is_some()
                || pkg.dev_dependencies.remove(&name).is_some();
            if !removed {
                return Err(format!("`{}` is not a declared dependency", name));
            }
            save_manifest(&pkg, &manifest_path)?;
            println!("Removed `{}` from {}", name, manifest_path.display());
            Ok(())
        }
        _ => run_install_or_other(cmd, cwd, &manifest_path, &lockfile_path, &cache_dir),
    }
}

fn run_install_or_other(
    cmd: Command,
    _cwd: &Path,
    manifest_path: &Path,
    lockfile_path: &Path,
    cache_dir: &Path,
) -> Result<(), String> {
    match cmd {
        Command::Install | Command::Update | Command::Lock => {
            let pkg = load_manifest(manifest_path)?;
            let registry = DEFAULT_REGISTRY_URL;
            let locked = resolve_deps(&pkg, registry)?;

            if matches!(cmd, Command::Install | Command::Update) {
                materialize_artifacts(&locked, cache_dir)?;
            }

            let mut lockfile = Lockfile {
                packages: locked,
                generated_at: Utc::now(),
                checksum: String::new(),
            };
            lockfile.recompute_checksum();

            let body = toml::to_string_pretty(&lockfile)
                .map_err(|e| format!("failed to serialize lockfile: {}", e))?;
            fs::write(lockfile_path, body)
                .map_err(|e| format!("failed to write lockfile {}: {}", lockfile_path.display(), e))?;

            println!(
                "Wrote lockfile {} ({} packages, checksum {})",
                lockfile_path.display(),
                lockfile.packages.len(),
                short_checksum(&lockfile.checksum)
            );
            Ok(())
        }
        Command::Publish => {
            let pkg = load_manifest(manifest_path)?;
            let license = if pkg.license.is_empty() { "unspecified" } else { &pkg.license };
            println!(
                "Publishing `{} v{}` to {} (license: {})",
                pkg.name,
                pkg.version,
                DEFAULT_REGISTRY_URL,
                license
            );
            println!("(stub) upload skipped");
            Ok(())
        }
        Command::Search(query) => {
            if query.is_empty() {
                return Err("`wpm search` requires a query".to_string());
            }
            let registry = MockRegistry::new(DEFAULT_REGISTRY_URL);
            let hits = registry.search(&query);
            if hits.is_empty() {
                println!("No packages matched `{}`", query);
            } else {
                println!("Packages matching `{}`:", query);
                for info in hits {
                    println!(
                        "  {:<20} {:<10} {}",
                        info.name,
                        format!("v{}", info.version),
                        info.description.unwrap_or_default()
                    );
                }
            }
            Ok(())
        }
        Command::List => {
            let pkg = load_manifest(manifest_path)?;
            println!("Package: {} v{}", pkg.name, pkg.version);
            if !pkg.description.is_empty() {
                println!("Description: {}", pkg.description);
            }
            if !pkg.license.is_empty() {
                println!("License: {}", pkg.license);
            }
            if !pkg.wclang_version.is_empty() {
                println!("WClang: {}", pkg.wclang_version);
            }
            if !pkg.authors.is_empty() {
                println!("Authors: {}", pkg.authors.join(", "));
            }
            println!("\nDependencies ({}):", pkg.dependencies.len());
            print_dep_map(&pkg.dependencies);
            println!("\nDev-dependencies ({}):", pkg.dev_dependencies.len());
            print_dep_map(&pkg.dev_dependencies);
            Ok(())
        }
        Command::Verify => {
            if !lockfile_path.exists() {
                return Err(format!(
                    "no lockfile at {}; run `wpm install` first",
                    lockfile_path.display()
                ));
            }
            let raw = fs::read_to_string(lockfile_path)
                .map_err(|e| format!("failed to read lockfile: {}", e))?;
            let lockfile: Lockfile = toml::from_str(&raw)
                .map_err(|e| format!("failed to parse lockfile: {}", e))?;
            verify_checksums(&lockfile.packages, cache_dir)?;
            println!(
                "Verified {} packages from {}",
                lockfile.packages.len(),
                lockfile_path.display()
            );
            Ok(())
        }
        // Init / Add / Remove are handled inline in `run_command`.
        Command::Init | Command::Add(_, _) | Command::Remove(_) => {
            Err("internal error: command should have been handled above".to_string())
        }
    }
}

fn print_dep_map(deps: &HashMap<String, String>) {
    if deps.is_empty() {
        println!("  (none)");
        return;
    }
    let entries: BTreeMap<&String, &String> = deps.iter().collect();
    for (name, ver) in entries.iter() {
        println!("  {:<24} {}", name, ver);
    }
}

fn materialize_artifacts(locks: &[LockedPackage], cache_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(cache_dir)
        .map_err(|e| format!("failed to create cache {}: {}", cache_dir.display(), e))?;
    for locked in locks {
        let artifact = cache_dir.join(format!("{}-{}.tar.gz", locked.name, locked.version));
        if artifact.exists() {
            continue;
        }
        let mut file = fs::File::create(&artifact)
            .map_err(|e| format!("failed to create artifact {}: {}", artifact.display(), e))?;
        let payload = format!("wpm-stub\n{}\n{}\n", locked.name, locked.version);
        file.write_all(payload.as_bytes())
            .map_err(|e| format!("failed to write artifact {}: {}", artifact.display(), e))?;
    }
    Ok(())
}

fn default_cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("wclang")
        .join("wpm")
}

// ---------------------------------------------------------------------------
// Version constraint parsing
// ---------------------------------------------------------------------------

/// A parsed version constraint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Constraint {
    /// Exact version, e.g. `=1.2.3`.
    Exact(String),
    /// Caret, e.g. `^1.2.3` ⇒ `>=1.2.3, <next-major`.
    Caret(String),
    /// Tilde, e.g. `~1.2.3` ⇒ `>=1.2.3, <next-minor`.
    Tilde(String),
    /// `>=` lower bound.
    GreaterEqual(String),
    /// `>` lower bound (exclusive).
    Greater(String),
    /// `<=` upper bound.
    LessEqual(String),
    /// `<` upper bound (exclusive).
    Less(String),
    /// Any version (`*`).
    Any,
}

impl Constraint {
    /// Decide whether the supplied `version` satisfies the constraint.
    pub fn satisfies(&self, version: &str) -> bool {
        match self {
            Constraint::Exact(v) => compare_versions(version, v) == 0,
            Constraint::Caret(base) => {
                if compare_versions(version, base) < 0 {
                    return false;
                }
                let base_major = major(base);
                let ver_major = major(version);
                ver_major == base_major
            }
            Constraint::Tilde(base) => {
                if compare_versions(version, base) < 0 {
                    return false;
                }
                let (bm, bn) = (major(base), minor(base));
                let (vm, vn) = (major(version), minor(version));
                vm == bm && vn == bn
            }
            Constraint::GreaterEqual(v) => compare_versions(version, v) >= 0,
            Constraint::Greater(v) => compare_versions(version, v) > 0,
            Constraint::LessEqual(v) => compare_versions(version, v) <= 0,
            Constraint::Less(v) => compare_versions(version, v) < 0,
            Constraint::Any => true,
        }
    }

    /// Render the constraint back to a human-readable string.
    pub fn as_str(&self) -> String {
        match self {
            Constraint::Exact(v) => format!("={}", v),
            Constraint::Caret(v) => format!("^{}", v),
            Constraint::Tilde(v) => format!("~{}", v),
            Constraint::GreaterEqual(v) => format!(">={}", v),
            Constraint::Greater(v) => format!(">{}", v),
            Constraint::LessEqual(v) => format!("<={}", v),
            Constraint::Less(v) => format!("<{}", v),
            Constraint::Any => "*".to_string(),
        }
    }
}

/// Parse a textual version constraint (`^1.0`, `~2.3`, `>=0.5`, etc.).
pub fn parse_constraint(input: &str) -> Constraint {
    let s = input.trim();
    if s.is_empty() || s == "*" {
        return Constraint::Any;
    }
    if let Some(rest) = s.strip_prefix("^") {
        return Constraint::Caret(rest.trim().to_string());
    }
    if let Some(rest) = s.strip_prefix("~") {
        return Constraint::Tilde(rest.trim().to_string());
    }
    if let Some(rest) = s.strip_prefix(">=") {
        return Constraint::GreaterEqual(rest.trim().to_string());
    }
    if let Some(rest) = s.strip_prefix("<=") {
        return Constraint::LessEqual(rest.trim().to_string());
    }
    if let Some(rest) = s.strip_prefix('>') {
        return Constraint::Greater(rest.trim().to_string());
    }
    if let Some(rest) = s.strip_prefix('<') {
        return Constraint::Less(rest.trim().to_string());
    }
    if let Some(rest) = s.strip_prefix('=') {
        return Constraint::Exact(rest.trim().to_string());
    }
    Constraint::Exact(s.to_string())
}

fn major(v: &str) -> u64 {
    v.split('.').next().and_then(|p| p.parse().ok()).unwrap_or(0)
}

fn minor(v: &str) -> u64 {
    v.split('.').nth(1).and_then(|p| p.parse().ok()).unwrap_or(0)
}

fn compare_versions(a: &str, b: &str) -> i32 {
    let av: Vec<u64> = a.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    let bv: Vec<u64> = b.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    let len = av.len().max(bv.len());
    for i in 0..len {
        let ai = *av.get(i).unwrap_or(&0);
        let bi = *bv.get(i).unwrap_or(&0);
        if ai > bi {
            return 1;
        }
        if ai < bi {
            return -1;
        }
    }
    0
}

// ---------------------------------------------------------------------------
// Mock registry
// ---------------------------------------------------------------------------

/// A small in-memory registry used for testing and offline development.
struct MockRegistry {
    url: String,
    catalog: HashMap<String, Vec<MockPackage>>,
}

struct MockPackage {
    version: String,
    sha256: String,
    deps: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
struct RegistryEntry {
    name: String,
    version: String,
    description: Option<String>,
}

impl MockRegistry {
    fn new(url: &str) -> Self {
        let mut catalog: HashMap<String, Vec<MockPackage>> = HashMap::new();
        catalog.insert(
            "serde".to_string(),
            vec![MockPackage {
                version: "1.0.0".to_string(),
                sha256: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
                deps: vec![],
            }],
        );
        catalog.insert(
            "serde_json".to_string(),
            vec![MockPackage {
                version: "1.0.0".to_string(),
                sha256: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_string(),
                deps: vec![("serde".to_string(), "^1.0".to_string())],
            }],
        );
        catalog.insert(
            "tokio".to_string(),
            vec![MockPackage {
                version: "1.35.0".to_string(),
                sha256: "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc".to_string(),
                deps: vec![],
            }],
        );
        catalog.insert(
            "criterion".to_string(),
            vec![MockPackage {
                version: "0.5.0".to_string(),
                sha256: "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd".to_string(),
                deps: vec![],
            }],
        );
        catalog.insert(
            "wclang_core".to_string(),
            vec![MockPackage {
                version: "0.5.0".to_string(),
                sha256: "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee".to_string(),
                deps: vec![
                    ("serde".to_string(), "^1.0".to_string()),
                    ("serde_json".to_string(), "^1.0".to_string()),
                ],
            }],
        );

        Self {
            url: url.to_string(),
            catalog,
        }
    }

    fn latest_compatible(&self, name: &str, constraint: &Constraint) -> Option<String> {
        let versions = self.catalog.get(name)?;
        let mut candidates: Vec<&MockPackage> = versions
            .iter()
            .filter(|p| constraint.satisfies(&p.version))
            .collect();
        candidates.sort_by(|a, b| compare_versions(&b.version, &a.version).cmp(&0));
        candidates.first().map(|p| p.version.clone())
    }

    fn package_url(&self, name: &str, version: &str) -> String {
        format!("{}/api/v1/packages/{}/{}/download", self.url, name, version)
    }

    fn checksum(&self, name: &str, version: &str) -> String {
        self.catalog
            .get(name)
            .and_then(|v| v.iter().find(|p| p.version == version))
            .map(|p| p.sha256.clone())
            .unwrap_or_else(|| compute_string_sha256(&format!("{}@{}", name, version)))
    }

    fn transitive_deps(&self, name: &str, version: &str) -> Vec<(String, String)> {
        self.catalog
            .get(name)
            .and_then(|v| v.iter().find(|p| p.version == version))
            .map(|p| p.deps.clone())
            .unwrap_or_default()
    }

    fn search(&self, query: &str) -> Vec<RegistryEntry> {
        self.catalog
            .iter()
            .filter(|(name, _)| name.contains(query))
            .flat_map(|(name, pkgs)| {
                pkgs.iter().map(move |p| RegistryEntry {
                    name: name.clone(),
                    version: p.version.clone(),
                    description: Some(format!("Mock package `{}`", name)),
                })
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Hashing helpers
// ---------------------------------------------------------------------------

fn compute_string_sha256(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

fn sha256_of_file(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn compute_lockfile_checksum(packages: &[LockedPackage]) -> String {
    let mut sorted: Vec<&LockedPackage> = packages.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    let canonical = sorted
        .iter()
        .map(|p| format!("{}@{}@{}", p.name, p.version, p.sha256))
        .collect::<Vec<_>>()
        .join("\n");
    compute_string_sha256(&canonical)
}

fn short_checksum(checksum: &str) -> String {
    if checksum.len() <= 12 {
        checksum.to_string()
    } else {
        format!("{}…", &checksum[..12])
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_caret_constraint() {
        let c = parse_constraint("^1.0");
        assert_eq!(c, Constraint::Caret("1.0".to_string()));
        assert!(c.satisfies("1.0.0"));
        assert!(c.satisfies("1.9.9"));
        assert!(!c.satisfies("2.0.0"));
        assert!(!c.satisfies("0.9.0"));
    }

    #[test]
    fn parses_tilde_constraint() {
        let c = parse_constraint("~2.3");
        assert_eq!(c, Constraint::Tilde("2.3".to_string()));
        assert!(c.satisfies("2.3.0"));
        assert!(c.satisfies("2.3.99"));
        assert!(!c.satisfies("2.4.0"));
        assert!(!c.satisfies("3.0.0"));
    }

    #[test]
    fn parses_greater_equal_constraint() {
        let c = parse_constraint(">=0.5");
        assert_eq!(c, Constraint::GreaterEqual("0.5".to_string()));
        assert!(c.satisfies("0.5.0"));
        assert!(c.satisfies("1.0.0"));
        assert!(c.satisfies("10.2.1"));
        assert!(!c.satisfies("0.4.9"));
    }

    #[test]
    fn parses_exact_and_any() {
        let exact = parse_constraint("1.2.3");
        assert_eq!(exact, Constraint::Exact("1.2.3".to_string()));
        assert!(exact.satisfies("1.2.3"));
        assert!(!exact.satisfies("1.2.4"));

        let any = parse_constraint("*");
        assert_eq!(any, Constraint::Any);
        assert!(any.satisfies("99.99.99"));
    }

    #[test]
    fn parses_comparison_operators() {
        assert_eq!(parse_constraint(">1.0"), Constraint::Greater("1.0".to_string()));
        assert_eq!(parse_constraint("<=2.0"), Constraint::LessEqual("2.0".to_string()));
        assert_eq!(parse_constraint("<3.0"), Constraint::Less("3.0".to_string()));
        assert_eq!(parse_constraint("=1.2"), Constraint::Exact("1.2".to_string()));
    }

    #[test]
    fn constraint_renders_back() {
        assert_eq!(parse_constraint("^1.0").as_str(), "^1.0");
        assert_eq!(parse_constraint("~2.3").as_str(), "~2.3");
        assert_eq!(parse_constraint(">=0.5").as_str(), ">=0.5");
    }

    #[test]
    fn manifest_roundtrip() {
        let mut pkg = Package::default();
        pkg.dependencies.insert("serde".to_string(), "^1.0".to_string());
        pkg.dev_dependencies
            .insert("criterion".to_string(), "0.5".to_string());

        let tmp = std::env::temp_dir().join(format!("wpm_test_{}", uuid::Uuid::new_v4()));
        save_manifest(&pkg, &tmp).unwrap();
        let restored = load_manifest(&tmp).unwrap();
        assert_eq!(pkg, restored);
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn manifest_handles_inline_dep_tables() {
        let raw = r#"
            name = "demo"
            version = "0.1.0"
            wclang = ">=0.5.0"

            [dependencies]
            serde = "1.0"
            tokio = { version = "1.35", features = ["full"] }

            [dev-dependencies]
            criterion = "0.5"
        "#;
        let pkg: Package = toml::from_str(raw).expect("parse inline dep tables");
        assert_eq!(pkg.dependencies.get("serde"), Some(&"1.0".to_string()));
        assert_eq!(pkg.dependencies.get("tokio"), Some(&"1.35".to_string()));
        assert_eq!(
            pkg.dev_dependencies.get("criterion"),
            Some(&"0.5".to_string())
        );
    }

    #[test]
    fn resolve_deps_handles_transitives() {
        let mut pkg = Package::default();
        pkg.dependencies
            .insert("serde_json".to_string(), "^1.0".to_string());

        let resolved = resolve_deps(&pkg, DEFAULT_REGISTRY_URL).unwrap();
        let names: Vec<&str> = resolved.iter().map(|p| p.name.as_str()).collect();
        assert!(names.contains(&"serde_json"));
        assert!(names.contains(&"serde"));
    }

    #[test]
    fn verify_checksums_round_trip() {
        let pkg = Package {
            name: "demo".to_string(),
            ..Package::default()
        };
        let resolved = resolve_deps(&pkg, DEFAULT_REGISTRY_URL).unwrap();
        let cache_dir =
            std::env::temp_dir().join(format!("wpm_cache_{}", uuid::Uuid::new_v4()));
        materialize_artifacts(&resolved, &cache_dir).unwrap();

        let mut lockfile = Lockfile {
            packages: resolved,
            generated_at: Utc::now(),
            checksum: String::new(),
        };
        for locked in lockfile.packages.iter_mut() {
            let artifact =
                cache_dir.join(format!("{}-{}.tar.gz", locked.name, locked.version));
            locked.sha256 = sha256_of_file(&artifact).unwrap();
        }
        lockfile.recompute_checksum();

        verify_checksums(&lockfile.packages, &cache_dir).unwrap();

        let victim = cache_dir.join(format!(
            "{}-{}.tar.gz",
            lockfile.packages[0].name, lockfile.packages[0].version
        ));
        fs::write(&victim, b"corrupted").unwrap();
        assert!(verify_checksums(&lockfile.packages, &cache_dir).is_err());

        let _ = fs::remove_dir_all(&cache_dir);
    }

    #[test]
    fn command_parser_handles_aliases() {
        assert_eq!(Command::parse("i", &[]), Some(Command::Install));
        assert_eq!(
            Command::parse("add", &[s("serde"), s("1.0")]),
            Some(Command::Add("serde".to_string(), "1.0".to_string()))
        );
        assert_eq!(
            Command::parse("rm", &[s("foo")]),
            Some(Command::Remove("foo".to_string()))
        );
        assert_eq!(Command::parse("nope", &[]), None);
    }

    fn s(v: &str) -> String {
        v.to_string()
    }
}