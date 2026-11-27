use crate::ast::nodes::ModulePath;

use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Resolves module paths into source-file paths.
///
/// All module paths are resolved relative to the project root.
#[derive(Debug, Clone)]
pub struct ModuleResolver {
    project_root: PathBuf,
}

impl ModuleResolver {
    /// Creates a resolver using an existing project directory.
    pub fn new<P: AsRef<Path>>(project_root: P) -> Result<Self, ModuleResolutionError> {
        let project_root = fs::canonicalize(project_root.as_ref()).map_err(|error| {
            ModuleResolutionError::ProjectRootError {
                path: project_root.as_ref().to_path_buf(),
                source: error,
            }
        })?;

        if !project_root.is_dir() {
            return Err(ModuleResolutionError::InvalidProjectRoot { path: project_root });
        }

        Ok(Self { project_root })
    }

    /// Returns the canonical project root.
    pub fn project_root(&self) -> &Path {
        &self.project_root
    }

    /// Resolves a dotted module path to an existing `.avon` source file.
    ///
    /// Example:
    /// `mathematics.arithmetic`
    /// becomes:
    /// `<project-root>/mathematics/arithmetic.avon`
    pub fn resolve(&self, module_path: &ModulePath) -> Result<PathBuf, ModuleResolutionError> {
        if module_path.segments.is_empty() {
            return Err(ModuleResolutionError::InvalidModulePath {
                module: module_path.as_string(),
            });
        }

        let mut candidate = self.project_root.clone();

        for segment in &module_path.segments {
            if segment.is_empty()
                || segment == "."
                || segment == ".."
                || segment.contains('/')
                || segment.contains('\\')
                || segment.contains('\0')
            {
                return Err(ModuleResolutionError::InvalidModulePath {
                    module: module_path.as_string(),
                });
            }

            candidate.push(segment);
        }

        candidate.set_extension("avon");

        let resolved_path = match fs::canonicalize(&candidate) {
            Ok(path) => path,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(ModuleResolutionError::ModuleNotFound {
                    module: module_path.as_string(),
                    path: candidate,
                });
            }
            Err(source) => {
                return Err(ModuleResolutionError::ResolutionIoError {
                    path: candidate,
                    source,
                });
            }
        };

        // Prevent symlinks from allowing modules outside the project root.
        if !resolved_path.starts_with(&self.project_root) {
            return Err(ModuleResolutionError::ModuleOutsideProjectRoot {
                module: module_path.as_string(),
                path: resolved_path,
            });
        }

        if !resolved_path.is_file() {
            return Err(ModuleResolutionError::NotAFile {
                module: module_path.as_string(),
                path: resolved_path,
            });
        }

        Ok(resolved_path)
    }
}

/// Errors produced while resolving module paths.
#[derive(Debug)]
pub enum ModuleResolutionError {
    ProjectRootError { path: PathBuf, source: io::Error },
    InvalidProjectRoot { path: PathBuf },
    InvalidModulePath { module: String },
    ModuleNotFound { module: String, path: PathBuf },
    ModuleOutsideProjectRoot { module: String, path: PathBuf },
    NotAFile { module: String, path: PathBuf },
    ResolutionIoError { path: PathBuf, source: io::Error },
}

impl fmt::Display for ModuleResolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProjectRootError { path, source } => {
                write!(
                    f,
                    "Failed to access project root '{}': {}",
                    path.display(),
                    source
                )
            }
            Self::InvalidProjectRoot { path } => {
                write!(f, "Project root '{}' is not a directory", path.display())
            }
            Self::InvalidModulePath { module } => {
                write!(f, "Invalid module path '{}'", module)
            }
            Self::ModuleNotFound { module, path } => {
                write!(
                    f,
                    "Module '{}' was not found at '{}'",
                    module,
                    path.display()
                )
            }
            Self::ModuleOutsideProjectRoot { module, path } => {
                write!(
                    f,
                    "Module '{}' resolves outside the project root: '{}'",
                    module,
                    path.display()
                )
            }
            Self::NotAFile { module, path } => {
                write!(
                    f,
                    "Module '{}' does not resolve to a file: '{}'",
                    module,
                    path.display()
                )
            }
            Self::ResolutionIoError { path, source } => {
                write!(f, "Failed to resolve '{}': {}", path.display(), source)
            }
        }
    }
}

impl Error for ModuleResolutionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::ProjectRootError { source, .. } | Self::ResolutionIoError { source, .. } => {
                Some(source)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod security_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn create_project() -> PathBuf {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);

        let root = std::env::temp_dir().join(format!(
            "astravon_resolver_security_{}_{}",
            std::process::id(),
            id
        ));

        fs::create_dir_all(&root).expect("Project directory should be created");

        root
    }

    #[test]
    fn rejects_parent_directory_traversal() {
        let root = create_project();
        let resolver = ModuleResolver::new(&root).unwrap();

        let path = ModulePath::new(vec!["..".to_string(), "outside".to_string()]);

        assert!(
            matches!(
                resolver.resolve(&path),
                Err(ModuleResolutionError::InvalidModulePath { .. })
            ),
            "Parent-directory traversal must be rejected"
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_absolute_path_segments() {
        let root = create_project();
        let resolver = ModuleResolver::new(&root).unwrap();

        let path = ModulePath::new(vec!["/etc/passwd".to_string()]);

        assert!(
            matches!(
                resolver.resolve(&path),
                Err(ModuleResolutionError::InvalidModulePath { .. })
            ),
            "Absolute paths must not be accepted as module segments"
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_dot_and_empty_segments() {
        let root = create_project();
        let resolver = ModuleResolver::new(&root).unwrap();

        let invalid_paths = vec![
            vec![".".to_string()],
            vec!["".to_string()],
            vec!["services".to_string(), ".".to_string()],
            vec!["services".to_string(), "".to_string()],
        ];

        for segments in invalid_paths {
            let path = ModulePath::new(segments);

            assert!(
                matches!(
                    resolver.resolve(&path),
                    Err(ModuleResolutionError::InvalidModulePath { .. })
                ),
                "Invalid module segments must be rejected"
            );
        }

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_embedded_path_separators() {
        let root = create_project();
        let resolver = ModuleResolver::new(&root).unwrap();

        let invalid_paths = vec![
            vec!["services/math".to_string()],
            vec!["services\\math".to_string()],
        ];

        for segments in invalid_paths {
            let path = ModulePath::new(segments);

            assert!(
                matches!(
                    resolver.resolve(&path),
                    Err(ModuleResolutionError::InvalidModulePath { .. })
                ),
                "Embedded path separators must be rejected"
            );
        }

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_null_bytes_in_module_segments() {
        let root = create_project();
        let resolver = ModuleResolver::new(&root).unwrap();

        let path = ModulePath::new(vec!["services\0math".to_string()]);

        assert!(
            matches!(
                resolver.resolve(&path),
                Err(ModuleResolutionError::InvalidModulePath { .. })
            ),
            "Null bytes must be rejected"
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn accepts_valid_nested_module_paths() {
        let root = create_project();

        let module_directory = root.join("services");
        fs::create_dir_all(&module_directory).unwrap();

        fs::write(module_directory.join("math.avon"), "module services.math;").unwrap();

        let resolver = ModuleResolver::new(&root).unwrap();

        let path = ModulePath::new(vec!["services".to_string(), "math".to_string()]);

        let resolved = resolver.resolve(&path).unwrap();

        assert_eq!(
            resolved,
            fs::canonicalize(module_directory.join("math.avon")).unwrap()
        );

        fs::remove_dir_all(root).unwrap();
    }
}
