use std::collections::HashMap;
use std::error::Error;
use std::fmt;

use crate::ast::nodes::{ModulePath, Statement, Visibility};
use crate::modules::ModuleRegistry;

/// The kind of declaration registered in a module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleDeclarationKind {
    Function,
    Struct,
    Enum,
}

/// Information about a declaration belonging to a module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDeclarationInfo {
    pub qualified_name: String,
    pub module_name: String,
    pub local_name: String,
    pub kind: ModuleDeclarationKind,
    pub visibility: Visibility,
}

/// Information about a selectively imported declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedItemInfo {
    /// Original declaration name in the target module.
    pub original_name: String,

    /// Name exposed in the importing module.
    pub local_name: String,
}

/// Information about an import declared by a module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleImportInfo {
    /// Module containing the import statement.
    pub importing_module: String,

    /// Module being imported.
    pub target_module: String,

    /// Optional module alias.
    pub alias: Option<String>,

    /// Selectively imported declarations.
    ///
    /// None means the entire module was imported.
    pub items: Option<Vec<ImportedItemInfo>>,
}

/// Information about a registered module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleInfo {
    pub name: String,
    pub declarations: Vec<String>,
    pub imports: Vec<ModuleImportInfo>,
}

/// Compilation metadata collected from a module registry.
#[derive(Debug, Default)]
pub struct ModuleCompilationContext {
    modules: Vec<ModuleInfo>,
    declarations: HashMap<String, ModuleDeclarationInfo>,
}

impl ModuleCompilationContext {
    /// Verifies that a module can access a declaration.
    ///
    /// Private declarations are accessible only from their defining module.
    fn validate_declaration_access(
        &self,
        accessing_module: &str,
        declaration: &ModuleDeclarationInfo,
    ) -> Result<(), ModuleNameResolutionError> {
        if declaration.module_name != accessing_module
            && declaration.visibility != Visibility::Public
        {
            return Err(ModuleNameResolutionError::PrivateDeclarationAccess {
                accessing_module: accessing_module.to_string(),
                declaring_module: declaration.module_name.clone(),
                declaration: declaration.local_name.clone(),
            });
        }

        Ok(())
    }

    /// Creates a compilation context from all registered modules.
    ///
    /// Modules are sorted by logical path to ensure deterministic
    /// declaration collection.
    pub fn from_registry(registry: &ModuleRegistry) -> Self {
        let mut modules: Vec<_> = registry
            .iter()
            .map(|(name, module)| (name.to_string(), module))
            .collect();

        modules.sort_by(|a, b| a.0.cmp(&b.0));

        let mut context = Self::default();

        for (module_name, module) in modules {
            let mut module_info = ModuleInfo {
                name: module_name.clone(),
                declarations: Vec::new(),
                imports: Vec::new(),
            };

            // Collect imports.
            for import in &module.program.imports {
                let items = import.node.items.as_ref().map(|items| {
                    items
                        .iter()
                        .map(|item| ImportedItemInfo {
                            original_name: item.node.name.clone(),
                            local_name: item
                                .node
                                .alias
                                .clone()
                                .unwrap_or_else(|| item.node.name.clone()),
                        })
                        .collect()
                });

                module_info.imports.push(ModuleImportInfo {
                    importing_module: module_name.clone(),
                    target_module: import.node.path.as_string(),
                    alias: import.node.alias.clone(),
                    items,
                });
            }

            // Collect declarations.
            for statement in &module.program.statements {
                let declaration = match &statement.node {
                    Statement::Function {
                        name, visibility, ..
                    } => Some((name, *visibility, ModuleDeclarationKind::Function)),

                    Statement::Struct {
                        name, visibility, ..
                    } => Some((name, *visibility, ModuleDeclarationKind::Struct)),

                    Statement::Enum {
                        name, visibility, ..
                    } => Some((name, *visibility, ModuleDeclarationKind::Enum)),

                    _ => None,
                };

                if let Some((local_name, visibility, kind)) = declaration {
                    let qualified_name = format!("{}.{}", module_name, local_name);

                    let declaration_info = ModuleDeclarationInfo {
                        qualified_name: qualified_name.clone(),
                        module_name: module_name.clone(),
                        local_name: local_name.clone(),
                        kind,
                        visibility,
                    };

                    module_info.declarations.push(qualified_name.clone());

                    context
                        .declarations
                        .insert(qualified_name, declaration_info);
                }
            }

            context.modules.push(module_info);
        }

        context
    }

    /// Validates all imports against the registered modules.
    ///
    /// Checks that:
    /// - Every imported module exists.
    /// - Every selectively imported declaration exists.
    /// - Every selectively imported declaration is public.
    pub fn validate_imports(&self, registry: &ModuleRegistry) -> Result<(), ModuleImportError> {
        for module in &self.modules {
            for import in &module.imports {
                let target_path = ModulePath::new(
                    import
                        .target_module
                        .split('.')
                        .map(str::to_string)
                        .collect(),
                );

                if registry.get(&target_path).is_none() {
                    return Err(ModuleImportError::UnknownModule {
                        importing_module: import.importing_module.clone(),
                        target_module: import.target_module.clone(),
                    });
                }

                let Some(items) = &import.items else {
                    continue;
                };

                for item in items {
                    let qualified_name = format!("{}.{}", import.target_module, item.original_name);

                    let Some(declaration) = self.get_declaration(&qualified_name) else {
                        return Err(ModuleImportError::UnknownDeclaration {
                            importing_module: import.importing_module.clone(),
                            target_module: import.target_module.clone(),
                            declaration: item.original_name.clone(),
                        });
                    };

                    if declaration.visibility != Visibility::Public {
                        return Err(ModuleImportError::PrivateDeclaration {
                            importing_module: import.importing_module.clone(),
                            target_module: import.target_module.clone(),
                            declaration: item.original_name.clone(),
                        });
                    }
                }
            }
        }

        Ok(())
    }

    /// Resolves an imported name to its canonical module-qualified name.
    ///
    /// Supports:
    /// - Module aliases: `math.add` -> `mathematics.add`
    /// - Unaliased module imports: `mathematics.add` -> `mathematics.add`
    /// - Selective imports: `sum` -> `mathematics.add`
    pub fn resolve_imported_name(
        &self,
        importing_module: &str,
        name: &str,
    ) -> Result<Option<String>, ModuleNameResolutionError> {
        let Some(module) = self
            .modules
            .iter()
            .find(|module| module.name == importing_module)
        else {
            return Ok(None);
        };

        let mut resolved_names = Vec::new();

        for import in &module.imports {
            if let Some(items) = &import.items {
                for item in items {
                    if item.local_name == name {
                        resolved_names
                            .push(format!("{}.{}", import.target_module, item.original_name));
                    }
                }

                continue;
            }

            let qualifier = import.alias.as_deref().unwrap_or_else(|| {
                import
                    .target_module
                    .rsplit('.')
                    .next()
                    .unwrap_or(&import.target_module)
            });

            if let Some(member) = name.strip_prefix(qualifier) {
                if let Some(member) = member.strip_prefix('.') {
                    if !member.is_empty() {
                        resolved_names.push(format!("{}.{}", import.target_module, member));
                    }
                }
            }
        }

        resolved_names.sort();
        resolved_names.dedup();

        match resolved_names.len() {
            0 => Ok(None),

            1 => Ok(resolved_names.pop()),

            _ => Err(ModuleNameResolutionError::AmbiguousImport {
                importing_module: importing_module.to_string(),
                name: name.to_string(),
            }),
        }
    }

    /// Resolves a declaration name in the context of an importing module.
    ///
    /// Resolution order:
    /// 1. A declaration defined in the current module.
    /// 2. A selectively imported declaration or module alias.
    /// 3. A directly qualified declaration.
    ///
    /// Every resolved declaration is checked against module visibility.
    pub fn resolve_declaration_name(
        &self,
        current_module: &str,
        name: &str,
    ) -> Result<Option<String>, ModuleNameResolutionError> {
        // 1. Resolve declarations belonging to the current module.
        let local_name = format!("{}.{}", current_module, name);

        if let Some(declaration) = self.get_declaration(&local_name) {
            self.validate_declaration_access(current_module, declaration)?;
            return Ok(Some(local_name));
        }

        // 2. Resolve imported names and module aliases.
        if let Some(imported_name) = self.resolve_imported_name(current_module, name)? {
            let Some(declaration) = self.get_declaration(&imported_name) else {
                return Ok(None);
            };

            self.validate_declaration_access(current_module, declaration)?;

            return Ok(Some(imported_name));
        }

        // 3. Resolve an already-qualified declaration name.
        if let Some(declaration) = self.get_declaration(name) {
            self.validate_declaration_access(current_module, declaration)?;
            return Ok(Some(name.to_string()));
        }

        Ok(None)
    }

    /// Resolves a declaration and returns its metadata.
    pub fn resolve_declaration(
        &self,
        current_module: &str,
        name: &str,
    ) -> Result<Option<&ModuleDeclarationInfo>, ModuleNameResolutionError> {
        let Some(qualified_name) = self.resolve_declaration_name(current_module, name)? else {
            return Ok(None);
        };

        Ok(self.get_declaration(&qualified_name))
    }

    /// Resolves a name and verifies that it identifies a function.
    ///
    /// Returns the canonical module-qualified function name.
    pub fn resolve_function_name(
        &self,
        current_module: &str,
        name: &str,
    ) -> Result<Option<String>, ModuleNameResolutionError> {
        let Some(declaration) = self.resolve_declaration(current_module, name)? else {
            return Ok(None);
        };

        if declaration.kind != ModuleDeclarationKind::Function {
            return Err(ModuleNameResolutionError::NotAFunction {
                name: name.to_string(),
            });
        }

        Ok(Some(declaration.qualified_name.clone()))
    }

    /// Resolves a name and verifies that it identifies a struct or enum.
    ///
    /// Returns the canonical module-qualified type name.
    pub fn resolve_type_name(
        &self,
        current_module: &str,
        name: &str,
    ) -> Result<Option<String>, ModuleNameResolutionError> {
        let Some(declaration) = self.resolve_declaration(current_module, name)? else {
            return Ok(None);
        };

        match declaration.kind {
            ModuleDeclarationKind::Struct | ModuleDeclarationKind::Enum => {
                Ok(Some(declaration.qualified_name.clone()))
            }

            ModuleDeclarationKind::Function => Err(ModuleNameResolutionError::NotAType {
                name: name.to_string(),
            }),
        }
    }

    /// Returns information about a fully qualified declaration.
    pub fn get_declaration(&self, qualified_name: &str) -> Option<&ModuleDeclarationInfo> {
        self.declarations.get(qualified_name)
    }

    /// Checks whether a declaration exists.
    pub fn contains_declaration(&self, qualified_name: &str) -> bool {
        self.declarations.contains_key(qualified_name)
    }

    /// Returns all registered module information.
    pub fn modules(&self) -> &[ModuleInfo] {
        &self.modules
    }

    /// Returns the number of collected declarations.
    pub fn declaration_count(&self) -> usize {
        self.declarations.len()
    }

    /// Returns the number of registered modules.
    pub fn module_count(&self) -> usize {
        self.modules.len()
    }
}

/// Errors encountered while validating module imports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModuleImportError {
    UnknownModule {
        importing_module: String,
        target_module: String,
    },

    UnknownDeclaration {
        importing_module: String,
        target_module: String,
        declaration: String,
    },

    PrivateDeclaration {
        importing_module: String,
        target_module: String,
        declaration: String,
    },
}

impl fmt::Display for ModuleImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownModule {
                importing_module,
                target_module,
            } => write!(
                f,
                "Module '{}' imports unknown module '{}'",
                importing_module, target_module
            ),

            Self::UnknownDeclaration {
                importing_module,
                target_module,
                declaration,
            } => write!(
                f,
                "Module '{}' imports unknown declaration '{}' from '{}'",
                importing_module, declaration, target_module
            ),

            Self::PrivateDeclaration {
                importing_module,
                target_module,
                declaration,
            } => write!(
                f,
                "Module '{}' cannot import private declaration '{}' from '{}'",
                importing_module, declaration, target_module
            ),
        }
    }
}

impl Error for ModuleImportError {}

/// Errors encountered while resolving imported names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModuleNameResolutionError {
    AmbiguousImport {
        importing_module: String,
        name: String,
    },

    NotAFunction {
        name: String,
    },

    NotAType {
        name: String,
    },

    PrivateDeclarationAccess {
        accessing_module: String,
        declaring_module: String,
        declaration: String,
    },
}

impl fmt::Display for ModuleNameResolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AmbiguousImport {
                importing_module,
                name,
            } => write!(
                f,
                "Name '{}' is imported ambiguously in module '{}'",
                name, importing_module
            ),

            Self::NotAFunction { name } => {
                write!(f, "'{}' does not resolve to a function", name)
            }

            Self::NotAType { name } => {
                write!(f, "'{}' does not resolve to a struct or enum", name)
            }

            Self::PrivateDeclarationAccess {
                accessing_module,
                declaring_module,
                declaration,
            } => write!(
                f,
                "Module '{}' cannot access private declaration '{}' from module '{}'",
                accessing_module, declaration, declaring_module
            ),
        }
    }
}

impl Error for ModuleNameResolutionError {}
