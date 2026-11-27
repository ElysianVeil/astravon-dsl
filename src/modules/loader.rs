// src/modules/loader.rs

use crate::ast::nodes::{ModulePath, Program};
use crate::lexer::tokenizer::Lexer;
use crate::parser::grammar::parse_program;

use super::resolver::{ModuleResolutionError, ModuleResolver};

use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Represents a successfully loaded and parsed module.
pub struct LoadedModule {
    /// The logical module path.
    pub path: ModulePath,

    /// The canonical filesystem path of the source file.
    pub file_path: PathBuf,

    /// The parsed abstract syntax tree.
    pub program: Program,
}

/// Loads module source files and converts them into AST programs.
pub struct ModuleLoader {
    resolver: ModuleResolver,
}

impl ModuleLoader {
    /// Creates a module loader for a project directory.
    pub fn new<P: AsRef<Path>>(project_root: P) -> Result<Self, ModuleResolutionError> {
        let resolver = ModuleResolver::new(project_root)?;

        Ok(Self { resolver })
    }

    /// Returns the underlying module resolver.
    pub fn resolver(&self) -> &ModuleResolver {
        &self.resolver
    }

    /// Loads a module by resolving, reading, tokenizing,
    /// and parsing its source file.
    pub fn load_module(&self, module_path: &ModulePath) -> Result<LoadedModule, ModuleLoadError> {
        // 1. Resolve the module path.
        let file_path = self
            .resolver
            .resolve(module_path)
            .map_err(ModuleLoadError::Resolution)?;

        // 2. Read the source file.
        let source = fs::read_to_string(&file_path).map_err(|source| ModuleLoadError::Read {
            module: module_path.as_string(),
            path: file_path.clone(),
            source,
        })?;

        // 3. Tokenize the source.
        let tokens = Lexer::tokenize(&source).map_err(|error| ModuleLoadError::Lexical {
            module: module_path.as_string(),
            path: file_path.clone(),
            message: error.to_string(),
        })?;

        // 4. Remove supported comments before parsing.
        let tokens = crate::strip_comments(tokens);

        // 5. Parse the tokens into an AST.
        let program = parse_program(tokens).map_err(|error| ModuleLoadError::Parse {
            module: module_path.as_string(),
            path: file_path.clone(),
            message: error.to_string(),
        })?;

        // 6. Return the loaded module.
        Ok(LoadedModule {
            path: module_path.clone(),
            file_path,
            program,
        })
    }
}

/// Errors produced while loading modules.
#[derive(Debug)]
pub enum ModuleLoadError {
    Resolution(ModuleResolutionError),

    Read {
        module: String,
        path: PathBuf,
        source: io::Error,
    },

    Lexical {
        module: String,
        path: PathBuf,
        message: String,
    },

    Parse {
        module: String,
        path: PathBuf,
        message: String,
    },
}

impl fmt::Display for ModuleLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Resolution(error) => {
                write!(f, "Module resolution failed: {}", error)
            }

            Self::Read {
                module,
                path,
                source,
            } => {
                write!(
                    f,
                    "Failed to read module '{}' from '{}': {}",
                    module,
                    path.display(),
                    source
                )
            }

            Self::Lexical {
                module,
                path,
                message,
            } => {
                write!(
                    f,
                    "Lexical analysis failed in module '{}' at '{}': {}",
                    module,
                    path.display(),
                    message
                )
            }

            Self::Parse {
                module,
                path,
                message,
            } => {
                write!(
                    f,
                    "Parsing failed in module '{}' at '{}': {}",
                    module,
                    path.display(),
                    message
                )
            }
        }
    }
}

impl Error for ModuleLoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Resolution(error) => Some(error),
            Self::Read { source, .. } => Some(source),
            Self::Lexical { .. } | Self::Parse { .. } => None,
        }
    }
}
