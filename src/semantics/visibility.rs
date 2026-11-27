use crate::ast::nodes::{ModulePath, Statement, Visibility};
use crate::modules::{LoadedModule, ModuleRegistry};
use crate::source::SourceSpan;

use std::collections::HashMap;
use std::error::Error;
use std::fmt;

/// Identifies the kind of declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeclarationKind {
    Function,
    Struct,
    Enum,
}

/// Metadata describing a declaration's accessibility.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclarationMetadata {
    pub name: String,
    pub kind: DeclarationKind,
    pub module: Option<ModulePath>,
    pub visibility: Visibility,
    pub span: SourceSpan,
}

/// Uniquely identifies a declaration.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct DeclarationKey {
    module: Option<String>,
    name: String,
    kind: DeclarationKind,
}

/// Stores visibility metadata for declarations.
#[derive(Debug, Default, Clone)]
pub struct VisibilityRegistry {
    declarations: HashMap<DeclarationKey, DeclarationMetadata>,
}

impl VisibilityRegistry {
    /// Creates an empty visibility registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a visibility registry from all loaded modules.
    pub fn from_modules(modules: &ModuleRegistry) -> Result<Self, VisibilityError> {
        let mut registry = Self::new();

        for (_, module) in modules.iter() {
            registry.register_module(module)?;
        }

        Ok(registry)
    }

    /// Builds the visibility registry and validates imports
    /// across all currently loaded modules.
    ///
    /// This should be called after module loading is complete.
    pub fn build_and_validate(modules: &ModuleRegistry) -> Result<Self, VisibilityError> {
        let registry = Self::from_modules(modules)?;

        registry.validate_all_imports(modules)?;

        Ok(registry)
    }

    /// Registers all visible declarations found in a loaded module.
    ///
    /// The logical path from LoadedModule is used as the module identity.
    /// Registration is transactional: if a duplicate is encountered,
    /// the existing registry remains unchanged.
    pub fn register_module(&mut self, module: &LoadedModule) -> Result<(), VisibilityError> {
        let mut staged = self.clone();
        let module_path = Some(module.path.clone());

        for statement in &module.program.statements {
            let metadata = match &statement.node {
                Statement::Function {
                    name, visibility, ..
                } => Some(DeclarationMetadata {
                    name: name.clone(),
                    kind: DeclarationKind::Function,
                    module: module_path.clone(),
                    visibility: *visibility,
                    span: statement.span.clone(),
                }),

                Statement::Struct {
                    name, visibility, ..
                } => Some(DeclarationMetadata {
                    name: name.clone(),
                    kind: DeclarationKind::Struct,
                    module: module_path.clone(),
                    visibility: *visibility,
                    span: statement.span.clone(),
                }),

                Statement::Enum {
                    name, visibility, ..
                } => Some(DeclarationMetadata {
                    name: name.clone(),
                    kind: DeclarationKind::Enum,
                    module: module_path.clone(),
                    visibility: *visibility,
                    span: statement.span.clone(),
                }),

                _ => None,
            };

            if let Some(metadata) = metadata {
                staged.register(metadata)?;
            }
        }

        *self = staged;

        Ok(())
    }

    /// Validates selective imports declared by a loaded module.
    ///
    /// Module-level imports (`items: None`) are deferred to
    /// cross-module namespace resolution.
    pub fn validate_module_imports(
        &self,
        importing_module: &LoadedModule,
        modules: &ModuleRegistry,
    ) -> Result<(), VisibilityError> {
        let importing_path = &importing_module.path;

        for import in &importing_module.program.imports {
            let target_path = &import.node.path;

            // Verify that the target module has been loaded.
            if !modules.contains(target_path) {
                return Err(VisibilityError::UnknownModule {
                    importing_module: importing_path.as_string(),
                    target_module: target_path.as_string(),
                    span: import.span,
                });
            }

            let Some(items) = &import.node.items else {
                continue;
            };

            for item in items {
                let name = &item.node.name;

                let declaration = [
                    DeclarationKind::Function,
                    DeclarationKind::Struct,
                    DeclarationKind::Enum,
                ]
                .into_iter()
                .find_map(|kind| self.get(Some(target_path), name, kind));

                let Some(declaration) = declaration else {
                    return Err(VisibilityError::UnknownImport {
                        importing_module: importing_path.as_string(),
                        target_module: target_path.as_string(),
                        name: name.clone(),
                        span: item.span,
                    });
                };

                if !self.is_accessible(
                    Some(target_path),
                    Some(importing_path),
                    name,
                    declaration.kind,
                ) {
                    return Err(VisibilityError::PrivateImport {
                        importing_module: importing_path.as_string(),
                        target_module: target_path.as_string(),
                        name: name.clone(),
                        kind: declaration.kind,
                        span: item.span,
                        declaration_span: declaration.span,
                    });
                }
            }
        }

        Ok(())
    }

    /// Validates selective imports for every loaded module.
    pub fn validate_all_imports(&self, modules: &ModuleRegistry) -> Result<(), VisibilityError> {
        for (_, module) in modules.iter() {
            self.validate_module_imports(module, modules)?;
        }

        Ok(())
    }

    /// Register declaration metadata.
    ///
    /// Duplicate declarations with the same module, name, and kind
    /// are rejected instead of silently overwriting existing metadata.
    pub fn register(&mut self, metadata: DeclarationMetadata) -> Result<(), VisibilityError> {
        let key = Self::make_key(metadata.module.as_ref(), &metadata.name, metadata.kind);

        if self.declarations.contains_key(&key) {
            return Err(VisibilityError::DuplicateDeclaration {
                module: key.module.clone(),
                name: key.name,
                kind: key.kind,
                span: metadata.span,
            });
        }

        self.declarations.insert(key, metadata);

        Ok(())
    }

    /// Retrieve declaration metadata.
    pub fn get(
        &self,
        module: Option<&ModulePath>,
        name: &str,
        kind: DeclarationKind,
    ) -> Option<&DeclarationMetadata> {
        let key = Self::make_key(module, name, kind);

        self.declarations.get(&key)
    }

    /// Check whether a declaration is accessible from another module.
    ///
    /// Declarations are accessible within their defining module.
    /// Across modules, only public declarations are accessible.
    pub fn is_accessible(
        &self,
        defining_module: Option<&ModulePath>,
        accessing_module: Option<&ModulePath>,
        name: &str,
        kind: DeclarationKind,
    ) -> bool {
        let Some(metadata) = self.get(defining_module, name, kind) else {
            return false;
        };

        if defining_module == accessing_module {
            return true;
        }

        metadata.visibility == Visibility::Public
    }

    /// Construct a typed declaration key.
    fn make_key(module: Option<&ModulePath>, name: &str, kind: DeclarationKind) -> DeclarationKey {
        DeclarationKey {
            module: module.map(ModulePath::as_string),
            name: name.to_string(),
            kind,
        }
    }

    /// Returns the number of registered declarations.
    pub fn len(&self) -> usize {
        self.declarations.len()
    }

    /// Checks whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.declarations.is_empty()
    }
}

/// Errors produced by the visibility registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VisibilityError {
    DuplicateDeclaration {
        module: Option<String>,
        name: String,
        kind: DeclarationKind,
        span: SourceSpan,
    },

    UnknownImport {
        importing_module: String,
        target_module: String,
        name: String,
        span: SourceSpan,
    },

    UnknownModule {
        importing_module: String,
        target_module: String,
        span: SourceSpan,
    },

    PrivateImport {
        importing_module: String,
        target_module: String,
        name: String,
        kind: DeclarationKind,
        span: SourceSpan,
        declaration_span: SourceSpan,
    },
}

impl fmt::Display for VisibilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateDeclaration {
                module, name, kind, ..
            } => {
                let module_name = module.as_deref().unwrap_or("<root>");

                write!(
                    f,
                    "Duplicate {:?} declaration '{}' in module '{}'",
                    kind, name, module_name
                )
            }

            Self::UnknownModule {
                importing_module,
                target_module,
                ..
            } => {
                write!(
                    f,
                    "Module '{}' imports unknown module '{}'",
                    importing_module, target_module
                )
            }

            Self::UnknownImport {
                importing_module,
                target_module,
                name,
                ..
            } => {
                write!(
                    f,
                    "Module '{}' imports unknown declaration '{}' from module '{}'",
                    importing_module, name, target_module
                )
            }

            Self::PrivateImport {
                importing_module,
                target_module,
                name,
                kind,
                ..
            } => {
                write!(
                    f,
                    "Module '{}' cannot import private {:?} '{}' from module '{}'",
                    importing_module, kind, name, target_module
                )
            }
        }
    }
}

impl Error for VisibilityError {}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::ast::nodes::{ImportDeclaration, ImportItem, Program, Statement};
    use crate::ast::spanned::Spanned;
    use crate::source::SourceLocation;

    use std::path::PathBuf;

    fn test_span() -> SourceSpan {
        SourceSpan::point(SourceLocation::new(1, 1))
    }

    fn test_path(name: &str) -> ModulePath {
        ModulePath::new(vec![name.to_string()])
    }

    fn test_function(name: &str, visibility: Visibility) -> Spanned<Statement> {
        Spanned::new(
            Statement::Function {
                name: name.to_string(),
                visibility,
                parameters: Vec::new(),
                return_type: None,
                body: Vec::new(),
            },
            test_span(),
        )
    }

    fn test_struct(name: &str, visibility: Visibility) -> Spanned<Statement> {
        Spanned::new(
            Statement::Struct {
                name: name.to_string(),
                visibility,
                fields: Vec::new(),
            },
            test_span(),
        )
    }

    fn test_enum(name: &str, visibility: Visibility) -> Spanned<Statement> {
        Spanned::new(
            Statement::Enum {
                name: name.to_string(),
                visibility,
                type_parameters: Vec::new(),
                variants: Vec::new(),
            },
            test_span(),
        )
    }

    fn test_import(
        target: &str,
        name: Option<&str>,
        alias: Option<&str>,
    ) -> Spanned<ImportDeclaration> {
        let items = name.map(|name| {
            vec![Spanned::new(
                ImportItem {
                    name: name.to_string(),
                    alias: alias.map(str::to_string),
                },
                test_span(),
            )]
        });

        Spanned::new(
            ImportDeclaration {
                path: test_path(target),
                alias: None,
                items,
            },
            test_span(),
        )
    }

    fn test_module(
        name: &str,
        statements: Vec<Spanned<Statement>>,
        imports: Vec<Spanned<ImportDeclaration>>,
    ) -> LoadedModule {
        LoadedModule {
            path: test_path(name),
            file_path: PathBuf::new(),
            program: Program {
                module: None,
                imports,
                statements,
            },
        }
    }

    #[test]
    fn public_function_import_is_allowed() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module(
                "math",
                vec![test_function("add", Visibility::Public)],
                Vec::new(),
            ))
            .unwrap();

        modules
            .register(test_module(
                "app",
                Vec::new(),
                vec![test_import("math", Some("add"), None)],
            ))
            .unwrap();

        let visibility = VisibilityRegistry::from_modules(&modules).unwrap();

        assert!(visibility.validate_all_imports(&modules).is_ok());
    }

    #[test]
    fn private_function_import_is_rejected() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module(
                "math",
                vec![test_function("internal_add", Visibility::Private)],
                Vec::new(),
            ))
            .unwrap();

        modules
            .register(test_module(
                "app",
                Vec::new(),
                vec![test_import("math", Some("internal_add"), None)],
            ))
            .unwrap();

        let visibility = VisibilityRegistry::from_modules(&modules).unwrap();

        let result = visibility.validate_all_imports(&modules);

        assert!(matches!(
            result,
            Err(VisibilityError::PrivateImport {
                name,
                kind: DeclarationKind::Function,
                ..
            }) if name == "internal_add"
        ));
    }

    #[test]
    fn unknown_declaration_import_is_rejected() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module(
                "math",
                vec![test_function("add", Visibility::Public)],
                Vec::new(),
            ))
            .unwrap();

        modules
            .register(test_module(
                "app",
                Vec::new(),
                vec![test_import("math", Some("subtract"), None)],
            ))
            .unwrap();

        let visibility = VisibilityRegistry::from_modules(&modules).unwrap();

        let result = visibility.validate_all_imports(&modules);

        assert!(matches!(
            result,
            Err(VisibilityError::UnknownImport { name, .. })
                if name == "subtract"
        ));
    }

    #[test]
    fn unknown_module_import_is_rejected() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module(
                "app",
                Vec::new(),
                vec![test_import("missing", Some("calculate"), None)],
            ))
            .unwrap();

        let visibility = VisibilityRegistry::from_modules(&modules).unwrap();

        let result = visibility.validate_all_imports(&modules);

        assert!(matches!(
            result,
            Err(VisibilityError::UnknownModule {
                target_module,
                ..
            }) if target_module == "missing"
        ));
    }

    #[test]
    fn private_declaration_is_accessible_within_same_module() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module(
                "math",
                vec![test_function("internal_add", Visibility::Private)],
                vec![test_import("math", Some("internal_add"), None)],
            ))
            .unwrap();

        let visibility = VisibilityRegistry::from_modules(&modules).unwrap();

        assert!(visibility.validate_all_imports(&modules).is_ok());
    }

    #[test]
    fn public_struct_and_enum_imports_are_allowed() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module(
                "models",
                vec![
                    test_struct("User", Visibility::Public),
                    test_enum("AccountStatus", Visibility::Public),
                ],
                Vec::new(),
            ))
            .unwrap();

        modules
            .register(test_module(
                "app",
                Vec::new(),
                vec![
                    test_import("models", Some("User"), None),
                    test_import("models", Some("AccountStatus"), None),
                ],
            ))
            .unwrap();

        let visibility = VisibilityRegistry::from_modules(&modules).unwrap();

        assert!(visibility.validate_all_imports(&modules).is_ok());
    }

    #[test]
    fn import_alias_does_not_change_declaration_visibility() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module(
                "math",
                vec![test_function("add", Visibility::Public)],
                Vec::new(),
            ))
            .unwrap();

        modules
            .register(test_module(
                "app",
                Vec::new(),
                vec![test_import("math", Some("add"), Some("sum"))],
            ))
            .unwrap();

        let visibility = VisibilityRegistry::from_modules(&modules).unwrap();

        assert!(visibility.validate_all_imports(&modules).is_ok());
    }

    #[test]
    fn build_and_validate_accepts_valid_module_imports() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module(
                "math",
                vec![test_function("add", Visibility::Public)],
                Vec::new(),
            ))
            .unwrap();

        modules
            .register(test_module(
                "app",
                Vec::new(),
                vec![test_import("math", Some("add"), None)],
            ))
            .unwrap();

        let registry = VisibilityRegistry::build_and_validate(&modules).unwrap();

        assert_eq!(registry.len(), 1);
        assert!(registry.is_accessible(
            Some(&test_path("math")),
            Some(&test_path("app")),
            "add",
            DeclarationKind::Function,
        ));
    }

    #[test]
    fn build_and_validate_rejects_private_imports() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module(
                "math",
                vec![test_function("internal_add", Visibility::Private)],
                Vec::new(),
            ))
            .unwrap();

        modules
            .register(test_module(
                "app",
                Vec::new(),
                vec![test_import("math", Some("internal_add"), None)],
            ))
            .unwrap();

        let result = VisibilityRegistry::build_and_validate(&modules);

        assert!(matches!(result, Err(VisibilityError::PrivateImport { .. })));
    }

    #[test]
    fn unknown_module_error_preserves_import_span() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module(
                "app",
                Vec::new(),
                vec![test_import("missing", Some("calculate"), None)],
            ))
            .unwrap();

        let visibility = VisibilityRegistry::from_modules(&modules).unwrap();

        let result = visibility.validate_all_imports(&modules);

        match result {
            Err(VisibilityError::UnknownModule { span, .. }) => {
                assert_eq!(span, test_span());
            }
            other => panic!("Expected UnknownModule, got {:?}", other),
        }
    }

    #[test]
    fn unknown_import_error_preserves_item_span() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module("math", Vec::new(), Vec::new()))
            .unwrap();

        modules
            .register(test_module(
                "app",
                Vec::new(),
                vec![test_import("math", Some("subtract"), None)],
            ))
            .unwrap();

        let visibility = VisibilityRegistry::from_modules(&modules).unwrap();

        let result = visibility.validate_all_imports(&modules);

        match result {
            Err(VisibilityError::UnknownImport { span, .. }) => {
                assert_eq!(span, test_span());
            }
            other => panic!("Expected UnknownImport, got {:?}", other),
        }
    }

    #[test]
    fn private_import_error_preserves_both_source_spans() {
        let mut modules = ModuleRegistry::new();

        modules
            .register(test_module(
                "math",
                vec![test_function("internal_add", Visibility::Private)],
                Vec::new(),
            ))
            .unwrap();

        modules
            .register(test_module(
                "app",
                Vec::new(),
                vec![test_import("math", Some("internal_add"), None)],
            ))
            .unwrap();

        let visibility = VisibilityRegistry::from_modules(&modules).unwrap();

        let result = visibility.validate_all_imports(&modules);

        match result {
            Err(VisibilityError::PrivateImport {
                span,
                declaration_span,
                ..
            }) => {
                assert_eq!(span, test_span());
                assert_eq!(declaration_span, test_span());
            }
            other => panic!("Expected PrivateImport, got {:?}", other),
        }
    }
}
