use astravon_dsl::ast::nodes::ModulePath;
use astravon_dsl::modules::{ModuleLoadError, ModuleLoader, ModuleResolutionError, ModuleResolver};

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Creates an isolated temporary project directory for each test.
struct TestProject {
    root: PathBuf,
}

impl TestProject {
    fn new() -> Self {
        let counter = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);

        let root = std::env::temp_dir().join(format!(
            "astravon_module_test_{}_{}",
            std::process::id(),
            counter
        ));

        fs::create_dir_all(&root).expect("Failed to create temporary project directory");

        Self { root }
    }

    fn root(&self) -> &Path {
        &self.root
    }

    fn create_source(&self, relative_path: &str, source: &str) {
        let file_path = self.root.join(relative_path);

        if let Some(parent) = file_path.parent() {
            fs::create_dir_all(parent).expect("Failed to create source directory");
        }

        fs::write(file_path, source).expect("Failed to write test source file");
    }
}

impl Drop for TestProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn module_path(segments: &[&str]) -> ModulePath {
    ModulePath::new(
        segments
            .iter()
            .map(|segment| (*segment).to_string())
            .collect(),
    )
}

#[test]
fn test_resolve_nested_module_path() {
    let project = TestProject::new();

    project.create_source("mathematics/arithmetic.avon", "print 42;");

    let resolver = ModuleResolver::new(project.root()).unwrap();

    let path = module_path(&["mathematics", "arithmetic"]);

    let resolved = resolver.resolve(&path).unwrap();

    assert_eq!(
        resolved,
        project
            .root()
            .canonicalize()
            .unwrap()
            .join("mathematics/arithmetic.avon")
    );

    assert!(resolved.is_file());
}

#[test]
fn test_load_module_from_nested_directory() {
    let project = TestProject::new();

    project.create_source("mathematics/arithmetic.avon", "print 42;");

    let loader = ModuleLoader::new(project.root()).unwrap();

    let path = module_path(&["mathematics", "arithmetic"]);

    let loaded = loader.load_module(&path).unwrap();

    assert_eq!(loaded.path.as_string(), "mathematics.arithmetic");

    assert!(loaded.file_path.is_file());

    assert_eq!(loaded.program.statements.len(), 1);
}

#[test]
fn test_missing_module_returns_resolution_error() {
    let project = TestProject::new();

    let loader = ModuleLoader::new(project.root()).unwrap();

    let path = module_path(&["mathematics", "missing"]);

    let result = loader.load_module(&path);

    assert!(matches!(
        result,
        Err(ModuleLoadError::Resolution(
            ModuleResolutionError::ModuleNotFound { .. }
        ))
    ));
}

#[test]
fn test_invalid_module_path_is_rejected() {
    let project = TestProject::new();

    let resolver = ModuleResolver::new(project.root()).unwrap();

    let path = module_path(&["mathematics", "..", "outside"]);

    let result = resolver.resolve(&path);

    assert!(matches!(
        result,
        Err(ModuleResolutionError::InvalidModulePath { .. })
    ));
}

#[test]
fn test_module_file_is_loaded_from_project_root() {
    let project = TestProject::new();

    project.create_source("mathematics/arithmetic.avon", "print 10;");

    project.create_source("physics/mechanics.avon", "print 20;");

    let loader = ModuleLoader::new(project.root()).unwrap();

    let arithmetic = loader
        .load_module(&module_path(&["mathematics", "arithmetic"]))
        .unwrap();

    let mechanics = loader
        .load_module(&module_path(&["physics", "mechanics"]))
        .unwrap();

    assert_eq!(arithmetic.path.as_string(), "mathematics.arithmetic");

    assert_eq!(mechanics.path.as_string(), "physics.mechanics");

    assert_ne!(arithmetic.file_path, mechanics.file_path);
}
