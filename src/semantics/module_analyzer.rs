use crate::ast::nodes::ModulePath;
use crate::ast::nodes::SpannedExpression;
use crate::modules::registry::ModuleRegistry;
use crate::source::SourceSpan;

use super::analyzer::Analyzer;
use super::errors::{SemanticError, SemanticResult};
use super::types::{FunctionSignature, Type};
use super::visibility::{DeclarationKind, VisibilityError, VisibilityRegistry};

use std::collections::HashMap;
use std::fmt;

/// Coordinates semantic analysis across multiple loaded modules.
#[derive(Default)]
pub struct ModuleSemanticAnalyzer {
    /// One semantic analyzer for each registered module.
    analyzers: HashMap<String, Analyzer>,

    /// Resolved imports for each module.
    imports: HashMap<String, ImportEnvironment>,
}

/// Import information available to an individual module.
#[derive(Debug, Clone, Default)]
pub struct ImportEnvironment {
    /// Imported modules, indexed by their local aliases.
    pub modules: HashMap<String, ModuleImportBinding>,

    /// Selectively imported declarations, indexed by their local names.
    pub declarations: HashMap<String, DeclarationImportBinding>,
}

/// Identifies an imported module.
#[derive(Debug, Clone)]
pub struct ModuleImportBinding {
    /// Original logical module path.
    pub module_path: String,
}

/// Identifies an imported declaration.
#[derive(Debug, Clone)]
pub struct DeclarationImportBinding {
    /// Module containing the original declaration.
    pub module_path: String,

    /// Original declaration name.
    pub original_name: String,
}

/// Identifies a declaration resolved across module boundaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedDeclaration {
    Function { module_path: String, name: String },
    Struct { module_path: String, name: String },
    Enum { module_path: String, name: String },
}

impl ModuleSemanticAnalyzer {
    /// Creates an empty module semantic analyzer.
    pub fn new() -> Self {
        Self {
            analyzers: HashMap::new(),
            imports: HashMap::new(),
        }
    }

    /// Registers declarations from every loaded module.
    ///
    /// Each module receives its own Analyzer so declarations with
    /// identical names in different modules remain independent.
    pub fn register_modules(
        &mut self,
        registry: &ModuleRegistry,
    ) -> Result<(), ModuleSemanticError> {
        let mut analyzers = HashMap::new();

        // Stage 1: Register enum definitions and struct names
        // across every module before resolving dependent declarations.
        for (module_path, loaded_module) in registry.iter() {
            let mut analyzer = Analyzer::new();

            analyzer
                .register_type_declarations(&loaded_module.program)
                .map_err(|source| ModuleSemanticError {
                    module: module_path.to_string(),
                    source,
                })?;

            analyzers.insert(module_path.to_string(), analyzer);
        }

        // Commit only after all modules register successfully.
        self.analyzers = analyzers;
        self.imports.clear();

        Ok(())
    }

    /// Registers imported struct and enum definitions in importing modules.
    fn register_external_type_bindings(
        &mut self,
        modules: &ModuleRegistry,
        visibility: &VisibilityRegistry,
    ) {
        // Stage imported definitions separately to avoid borrowing
        // the importing and target analyzers simultaneously.
        let mut staged_structs: HashMap<String, HashMap<String, HashMap<String, Type>>> =
            HashMap::new();

        let mut staged_enums: HashMap<String, HashMap<String, super::types::EnumDefinition>> =
            HashMap::new();

        for (importing_module_path, environment) in &self.imports {
            let Some(importing_module) = modules
                .iter()
                .find_map(|(path, module)| (path == importing_module_path).then_some(module))
            else {
                continue;
            };

            // Module imports: expose declarations through the module alias.
            for (alias, binding) in &environment.modules {
                let Some(target_module) = modules
                    .iter()
                    .find_map(|(path, module)| (path == binding.module_path).then_some(module))
                else {
                    continue;
                };

                let Some(target_analyzer) = self.analyzers.get(&binding.module_path) else {
                    continue;
                };

                for (name, definition) in &target_analyzer.structs {
                    if visibility.is_accessible(
                        Some(&target_module.path),
                        Some(&importing_module.path),
                        name,
                        DeclarationKind::Struct,
                    ) {
                        staged_structs
                            .entry(importing_module_path.clone())
                            .or_default()
                            .insert(format!("{}.{}", alias, name), definition.clone());
                    }
                }

                for (name, definition) in &target_analyzer.enums {
                    if visibility.is_accessible(
                        Some(&target_module.path),
                        Some(&importing_module.path),
                        name,
                        DeclarationKind::Enum,
                    ) {
                        staged_enums
                            .entry(importing_module_path.clone())
                            .or_default()
                            .insert(format!("{}.{}", alias, name), definition.clone());
                    }
                }
            }

            // Selective imports: expose declarations under their local names.
            for (local_name, binding) in &environment.declarations {
                let Some(target_module) = modules
                    .iter()
                    .find_map(|(path, module)| (path == binding.module_path).then_some(module))
                else {
                    continue;
                };

                let Some(target_analyzer) = self.analyzers.get(&binding.module_path) else {
                    continue;
                };

                if let Some(definition) = target_analyzer.structs.get(&binding.original_name) {
                    if visibility.is_accessible(
                        Some(&target_module.path),
                        Some(&importing_module.path),
                        &binding.original_name,
                        DeclarationKind::Struct,
                    ) {
                        staged_structs
                            .entry(importing_module_path.clone())
                            .or_default()
                            .insert(local_name.clone(), definition.clone());
                    }
                }

                if let Some(definition) = target_analyzer.enums.get(&binding.original_name) {
                    if visibility.is_accessible(
                        Some(&target_module.path),
                        Some(&importing_module.path),
                        &binding.original_name,
                        DeclarationKind::Enum,
                    ) {
                        staged_enums
                            .entry(importing_module_path.clone())
                            .or_default()
                            .insert(local_name.clone(), definition.clone());
                    }
                }
            }
        }

        // Commit imported definitions to their respective analyzers.
        for (module_path, analyzer) in &mut self.analyzers {
            analyzer.external_structs = staged_structs.remove(module_path).unwrap_or_default();

            analyzer.external_enums = staged_enums.remove(module_path).unwrap_or_default();
        }
    }

    /// Registers imported function signatures in each importing module.
    ///
    /// Module imports expose public functions through their module alias.
    /// Selective imports expose functions through their selected name or alias.
    fn register_external_function_bindings(
        &mut self,
        modules: &ModuleRegistry,
        visibility: &VisibilityRegistry,
    ) {
        let mut staged: HashMap<String, HashMap<String, FunctionSignature>> = HashMap::new();

        for (importing_module_path, environment) in &self.imports {
            let Some(importing_module) = modules
                .iter()
                .find_map(|(path, module)| (path == importing_module_path).then_some(module))
            else {
                continue;
            };

            // Register functions exposed through module aliases.
            for (alias, binding) in &environment.modules {
                let Some(target_module) = modules
                    .iter()
                    .find_map(|(path, module)| (path == binding.module_path).then_some(module))
                else {
                    continue;
                };

                let Some(target_analyzer) = self.analyzers.get(&binding.module_path) else {
                    continue;
                };

                for (function_name, signature) in &target_analyzer.functions {
                    if !visibility.is_accessible(
                        Some(&target_module.path),
                        Some(&importing_module.path),
                        function_name,
                        DeclarationKind::Function,
                    ) {
                        continue;
                    }

                    let binding_name = format!("{}.{}", alias, function_name);

                    staged
                        .entry(importing_module_path.clone())
                        .or_default()
                        .insert(binding_name, signature.clone());
                }
            }

            // Register selectively imported functions.
            for (alias, binding) in &environment.declarations {
                let Some(target_module) = modules
                    .iter()
                    .find_map(|(path, module)| (path == binding.module_path).then_some(module))
                else {
                    continue;
                };

                // Ignore selective imports that refer to structs or enums.
                let Some(metadata) = visibility.get(
                    Some(&target_module.path),
                    &binding.original_name,
                    DeclarationKind::Function,
                ) else {
                    continue;
                };

                if !visibility.is_accessible(
                    Some(&target_module.path),
                    Some(&importing_module.path),
                    &binding.original_name,
                    DeclarationKind::Function,
                ) {
                    continue;
                }

                let _ = metadata;

                let Some(target_analyzer) = self.analyzers.get(&binding.module_path) else {
                    continue;
                };

                let Some(signature) = target_analyzer.functions.get(&binding.original_name) else {
                    continue;
                };

                staged
                    .entry(importing_module_path.clone())
                    .or_default()
                    .insert(alias.clone(), signature.clone());
            }
        }

        // Commit the staged bindings only after processing all imports.
        for (module_path, analyzer) in &mut self.analyzers {
            analyzer.external_functions = staged.remove(module_path).unwrap_or_default();
        }
    }

    /// Completes type and function registration after imports are resolved.
    fn register_dependent_declarations(
        &mut self,
        registry: &ModuleRegistry,
        visibility: &VisibilityRegistry,
    ) -> Result<(), ModuleSemanticError> {
        // Resolve struct fields across all modules.
        for (module_path, loaded_module) in registry.iter() {
            let analyzer = self
                .analyzers
                .get_mut(module_path)
                .expect("Module analyzer should exist after type registration");

            analyzer
                .register_struct_fields(&loaded_module.program)
                .map_err(|source| ModuleSemanticError {
                    module: module_path.to_string(),
                    source,
                })?;
        }

        // Make completed imported layouts available before function
        // signatures are resolved.
        self.refresh_external_struct_bindings(registry, visibility);

        // Register function signatures across all modules.
        for (module_path, loaded_module) in registry.iter() {
            let analyzer = self
                .analyzers
                .get_mut(module_path)
                .expect("Module analyzer should exist after type registration");

            analyzer
                .register_functions(&loaded_module.program)
                .map_err(|source| ModuleSemanticError {
                    module: module_path.to_string(),
                    source,
                })?;
        }

        Ok(())
    }

    /// Refreshes imported struct definitions after target layouts are complete.
    fn refresh_external_struct_bindings(
        &mut self,
        registry: &ModuleRegistry,
        visibility: &VisibilityRegistry,
    ) {
        let mut refreshed: HashMap<String, HashMap<String, HashMap<String, Type>>> = HashMap::new();

        for (importing_module_path, environment) in &self.imports {
            let Some(importing_module) = registry
                .iter()
                .find_map(|(path, module)| (path == importing_module_path).then_some(module))
            else {
                continue;
            };

            // Refresh module-qualified struct definitions.
            for (alias, binding) in &environment.modules {
                let Some(target_module) = registry
                    .iter()
                    .find_map(|(path, module)| (path == binding.module_path).then_some(module))
                else {
                    continue;
                };

                let Some(target_analyzer) = self.analyzers.get(&binding.module_path) else {
                    continue;
                };

                for (name, layout) in &target_analyzer.structs {
                    if !visibility.is_accessible(
                        Some(&target_module.path),
                        Some(&importing_module.path),
                        name,
                        DeclarationKind::Struct,
                    ) {
                        continue;
                    }

                    refreshed
                        .entry(importing_module_path.clone())
                        .or_default()
                        .insert(format!("{}.{}", alias, name), layout.clone());
                }
            }

            // Refresh selectively imported struct definitions.
            for (local_name, binding) in &environment.declarations {
                let Some(target_module) = registry
                    .iter()
                    .find_map(|(path, module)| (path == binding.module_path).then_some(module))
                else {
                    continue;
                };

                if !visibility.is_accessible(
                    Some(&target_module.path),
                    Some(&importing_module.path),
                    &binding.original_name,
                    DeclarationKind::Struct,
                ) {
                    continue;
                }

                let Some(target_analyzer) = self.analyzers.get(&binding.module_path) else {
                    continue;
                };

                if let Some(layout) = target_analyzer.structs.get(&binding.original_name) {
                    refreshed
                        .entry(importing_module_path.clone())
                        .or_default()
                        .insert(local_name.clone(), layout.clone());
                }
            }
        }

        for (module_path, analyzer) in &mut self.analyzers {
            analyzer.external_structs = refreshed.remove(module_path).unwrap_or_default();
        }
    }

    /// Performs semantic analysis on all modules whose declarations
    /// have already been registered.
    ///
    /// This must run after register_modules().
    pub fn analyze_modules(
        &mut self,
        registry: &ModuleRegistry,
    ) -> Result<(), ModuleSemanticError> {
        for (module_path, loaded_module) in registry.iter() {
            let analyzer = self
                .analyzers
                .get_mut(module_path)
                .expect("Module analyzer should exist after declaration registration");

            analyzer
                .analyze_registered_program(&loaded_module.program)
                .map_err(|source| ModuleSemanticError {
                    module: module_path.to_string(),
                    source,
                })?;
        }

        Ok(())
    }

    /// Analyzes a call to a function imported from another module.
    pub fn analyze_imported_function_call(
        &mut self,
        importing_module: &ModulePath,
        reference: &str,
        arguments: &[SpannedExpression],
        span: SourceSpan,
    ) -> SemanticResult<Type> {
        let declaration = self
            .resolve_reference(importing_module, reference)
            .ok_or_else(|| SemanticError::UndefinedFunction {
                name: reference.to_string(),
                span,
            })?;

        let ResolvedDeclaration::Function { module_path, name } = declaration else {
            return Err(SemanticError::UndefinedFunction {
                name: reference.to_string(),
                span,
            });
        };

        // Retrieve and clone the original function signature.
        // Cloning avoids borrowing two analyzers simultaneously.
        let signature = self
            .analyzers
            .get(&module_path)
            .and_then(|analyzer| analyzer.functions.get(&name))
            .cloned()
            .ok_or_else(|| SemanticError::UndefinedFunction {
                name: reference.to_string(),
                span,
            })?;

        // Evaluate the arguments in the importing module's context.
        let caller = self
            .analyzers
            .get_mut(&importing_module.as_string())
            .ok_or_else(|| SemanticError::UndefinedFunction {
                name: reference.to_string(),
                span,
            })?;

        caller.analyze_external_function_call(&name, &signature, arguments, span)
    }

    /// Resolves module imports and selective declaration imports.
    ///
    /// This method must run after register_modules().
    pub fn resolve_imports(
        &mut self,
        registry: &ModuleRegistry,
    ) -> Result<(), ImportResolutionError> {
        // Build the visibility registry from all loaded modules.
        let visibility = VisibilityRegistry::from_modules(registry)
            .map_err(ImportResolutionError::Visibility)?;

        // Validate every import against declaration visibility.
        visibility
            .validate_all_imports(registry)
            .map_err(ImportResolutionError::Visibility)?;

        let mut resolved_imports = HashMap::new();

        for (module_path, loaded_module) in registry.iter() {
            let mut environment = ImportEnvironment::default();

            for spanned_import in &loaded_module.program.imports {
                let import = &spanned_import.node;
                let target_path = import.path.as_string();

                // Verify that the imported module exists.
                if registry.get(&import.path).is_none() {
                    return Err(ImportResolutionError::UnknownModule {
                        importing_module: module_path.to_string(),
                        imported_module: target_path,
                    });
                }

                // Verify that declarations have been registered.
                let _target_analyzer = self.analyzers.get(&target_path).ok_or_else(|| {
                    ImportResolutionError::UnregisteredModule {
                        module: target_path.clone(),
                    }
                })?;

                match &import.items {
                    // Importing a complete module.
                    None => {
                        let alias = import.alias.clone().unwrap_or_else(|| {
                            import.path.segments.last().cloned().unwrap_or_default()
                        });

                        if environment.modules.contains_key(&alias) {
                            return Err(ImportResolutionError::DuplicateAlias {
                                importing_module: module_path.to_string(),
                                alias,
                            });
                        }

                        environment.modules.insert(
                            alias,
                            ModuleImportBinding {
                                module_path: target_path.clone(),
                            },
                        );
                    }

                    // Importing selected declarations.
                    Some(items) => {
                        for item in items {
                            let original_name = item.node.name.clone();

                            let local_name = item
                                .node
                                .alias
                                .clone()
                                .unwrap_or_else(|| original_name.clone());

                            let local_module = &loaded_module.path;

                            let conflicting_local_declaration = [
                                DeclarationKind::Function,
                                DeclarationKind::Struct,
                                DeclarationKind::Enum,
                            ]
                            .iter()
                            .find(|kind| {
                                visibility
                                    .get(Some(local_module), &local_name, **kind)
                                    .is_some()
                            });

                            if conflicting_local_declaration.is_some() {
                                return Err(ImportResolutionError::NameConflict {
                                    importing_module: module_path.to_string(),
                                    name: local_name,
                                });
                            }

                            let declaration_exists = [
                                DeclarationKind::Function,
                                DeclarationKind::Struct,
                                DeclarationKind::Enum,
                            ]
                            .iter()
                            .any(|kind| {
                                visibility
                                    .get(
                                        Some(&registry.get(&import.path).unwrap().path),
                                        &original_name,
                                        *kind,
                                    )
                                    .is_some()
                            });
                            if !declaration_exists {
                                return Err(ImportResolutionError::UnknownDeclaration {
                                    importing_module: module_path.to_string(),
                                    imported_module: target_path.clone(),
                                    declaration: original_name,
                                });
                            }

                            if environment.declarations.contains_key(&local_name) {
                                return Err(ImportResolutionError::DuplicateAlias {
                                    importing_module: module_path.to_string(),
                                    alias: local_name,
                                });
                            }

                            environment.declarations.insert(
                                local_name,
                                DeclarationImportBinding {
                                    module_path: target_path.clone(),
                                    original_name,
                                },
                            );
                        }
                    }
                }
            }

            resolved_imports.insert(module_path.to_string(), environment);
        }

        // Commit only after every module's imports resolve successfully.
        self.imports = resolved_imports;

        // Stage 1: Register imported enum definitions and struct names.
        self.register_external_type_bindings(registry, &visibility);

        // Stage 2: Resolve struct fields and function signatures.
        self.register_dependent_declarations(registry, &visibility)
            .map_err(|error| ImportResolutionError::Semantic {
                module: error.module,
                source: error.source,
            })?;

        // Stage 3: Refresh struct layouts now that every module has
        // completed its local struct-field registration.
        self.refresh_external_struct_bindings(registry, &visibility);

        // Stage 4: Register imported function signatures.
        self.register_external_function_bindings(registry, &visibility);

        Ok(())
    }

    /// Resolves a source-level reference to its original declaration.
    ///
    /// Supports:
    /// - module aliases: math.add
    /// - selective imports: sum
    ///
    /// Returns None when the reference is not an imported declaration.
    pub fn resolve_reference(
        &self,
        importing_module: &ModulePath,
        reference: &str,
    ) -> Option<ResolvedDeclaration> {
        let environment = self.import_environment(importing_module)?;

        // First check whether this is a module-qualified reference.
        if let Some((module_alias, declaration_name)) = reference.split_once('.') {
            let binding = environment.modules.get(module_alias)?;

            return self.resolve_target_declaration(&binding.module_path, declaration_name);
        }

        // Otherwise check selectively imported declarations.
        let binding = environment.declarations.get(reference)?;

        self.resolve_target_declaration(&binding.module_path, &binding.original_name)
    }

    /// Resolves a declaration in its original module.
    fn resolve_target_declaration(
        &self,
        module_path: &str,
        declaration_name: &str,
    ) -> Option<ResolvedDeclaration> {
        let analyzer = self.analyzers.get(module_path)?;

        if analyzer.functions.contains_key(declaration_name) {
            return Some(ResolvedDeclaration::Function {
                module_path: module_path.to_string(),
                name: declaration_name.to_string(),
            });
        }

        if analyzer.structs.contains_key(declaration_name) {
            return Some(ResolvedDeclaration::Struct {
                module_path: module_path.to_string(),
                name: declaration_name.to_string(),
            });
        }

        if analyzer.enums.contains_key(declaration_name) {
            return Some(ResolvedDeclaration::Enum {
                module_path: module_path.to_string(),
                name: declaration_name.to_string(),
            });
        }

        None
    }

    /// Retrieves the resolved import environment for a module.
    pub fn import_environment(&self, path: &ModulePath) -> Option<&ImportEnvironment> {
        self.imports.get(&path.as_string())
    }

    /// Retrieves the semantic analyzer for a module.
    pub fn get(&self, path: &ModulePath) -> Option<&Analyzer> {
        self.analyzers.get(&path.as_string())
    }

    /// Returns the number of modules with registered declarations.
    pub fn len(&self) -> usize {
        self.analyzers.len()
    }

    /// Checks whether no modules have been registered.
    pub fn is_empty(&self) -> bool {
        self.analyzers.is_empty()
    }
}

/// Errors encountered while resolving module imports.
#[derive(Debug)]
pub enum ImportResolutionError {
    UnknownModule {
        importing_module: String,
        imported_module: String,
    },

    Visibility(VisibilityError),

    Semantic {
        module: String,
        source: SemanticError,
    },

    NameConflict {
        importing_module: String,
        name: String,
    },

    UnregisteredModule {
        module: String,
    },

    UnknownDeclaration {
        importing_module: String,
        imported_module: String,
        declaration: String,
    },

    DuplicateAlias {
        importing_module: String,
        alias: String,
    },
}

impl fmt::Display for ImportResolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownModule {
                importing_module,
                imported_module,
            } => write!(
                f,
                "Module '{}' imports unknown module '{}'",
                importing_module, imported_module
            ),

            Self::Visibility(error) => {
                write!(f, "Import visibility validation failed: {}", error)
            }

            Self::Semantic { module, source } => write!(
                f,
                "Semantic registration failed in module '{}': {}",
                module, source
            ),

            Self::NameConflict {
                importing_module,
                name,
            } => write!(
                f,
                "Module '{}' imports '{}' but already declares a local declaration with that name",
                importing_module, name
            ),

            Self::UnregisteredModule { module } => {
                write!(f, "Module '{}' has not registered its declarations", module)
            }

            Self::UnknownDeclaration {
                importing_module,
                imported_module,
                declaration,
            } => write!(
                f,
                "Module '{}' imports unknown declaration '{}' from '{}'",
                importing_module, declaration, imported_module
            ),

            Self::DuplicateAlias {
                importing_module,
                alias,
            } => write!(
                f,
                "Module '{}' declares duplicate import alias '{}'",
                importing_module, alias
            ),
        }
    }
}

impl std::error::Error for ImportResolutionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Visibility(error) => Some(error),
            Self::Semantic { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// An error encountered while registering a module's declarations.
#[derive(Debug)]
pub struct ModuleSemanticError {
    pub module: String,
    pub source: SemanticError,
}

impl fmt::Display for ModuleSemanticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Semantic declaration registration failed in module '{}': {}",
            self.module, self.source
        )
    }
}

impl std::error::Error for ModuleSemanticError {}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::ast::nodes::ModulePath;
    use crate::lexer::tokenizer::Lexer;
    use crate::modules::loader::LoadedModule;
    use crate::modules::registry::ModuleRegistry;
    use crate::parser::grammar::parse_program;

    use std::path::PathBuf;

    /// Parses source code into a Program.
    fn parse_source(source: &str) -> crate::ast::nodes::Program {
        let tokens = Lexer::tokenize(source).expect("Test source should tokenize successfully");

        parse_program(tokens).expect("Test source should parse successfully")
    }

    /// Creates a loaded module for testing.
    fn make_module(path: &str, source: &str) -> LoadedModule {
        LoadedModule {
            path: ModulePath::new(path.split('.').map(String::from).collect()),
            file_path: PathBuf::from(format!("{}.avon", path)),
            program: parse_source(source),
        }
    }

    /// Creates a registry containing a mathematics module
    /// and a main module that imports from it.
    fn make_import_registry(main_source: &str) -> ModuleRegistry {
        let mut registry = ModuleRegistry::new();

        registry
            .register(make_module(
                "mathematics",
                r#"
                    pub fn add(a: Int, b: Int) -> Int {
                        return a + b;
                    }

                    pub struct Vector {
                        x: Int,
                        y: Int
                    }

                    pub enum Result {
                        Ok(Int),
                        Error(String)
                    }
                "#,
            ))
            .expect("Mathematics module should register");

        registry
            .register(make_module("main", main_source))
            .expect("Main module should register");

        registry
    }

    /// Creates and prepares a semantic coordinator.
    fn prepare_analyzer(registry: &ModuleRegistry) -> ModuleSemanticAnalyzer {
        let mut semantic = ModuleSemanticAnalyzer::new();

        semantic
            .register_modules(registry)
            .expect("Module declarations should register");

        semantic
            .resolve_imports(registry)
            .expect("Module imports should resolve");

        semantic
    }

    #[test]
    fn resolves_selectively_imported_declaration() {
        let registry = make_import_registry(
            r#"
                import mathematics::{add as sum};
            "#,
        );

        let semantic = prepare_analyzer(&registry);

        let main_path = ModulePath::new(vec!["main".to_string()]);

        let resolved = semantic.resolve_reference(&main_path, "sum");

        assert_eq!(
            resolved,
            Some(ResolvedDeclaration::Function {
                module_path: "mathematics".to_string(),
                name: "add".to_string(),
            })
        );
    }

    #[test]
    fn resolves_module_qualified_declaration() {
        let registry = make_import_registry(
            r#"
                import mathematics as math;
            "#,
        );

        let semantic = prepare_analyzer(&registry);

        let main_path = ModulePath::new(vec!["main".to_string()]);

        let resolved = semantic.resolve_reference(&main_path, "math.add");

        assert_eq!(
            resolved,
            Some(ResolvedDeclaration::Function {
                module_path: "mathematics".to_string(),
                name: "add".to_string(),
            })
        );
    }

    #[test]
    fn resolves_imported_struct_declaration() {
        let registry = make_import_registry(
            r#"
                import mathematics::{Vector};
            "#,
        );

        let semantic = prepare_analyzer(&registry);

        let main_path = ModulePath::new(vec!["main".to_string()]);

        let resolved = semantic.resolve_reference(&main_path, "Vector");

        assert_eq!(
            resolved,
            Some(ResolvedDeclaration::Struct {
                module_path: "mathematics".to_string(),
                name: "Vector".to_string(),
            })
        );
    }

    #[test]
    fn resolves_imported_enum_declaration() {
        let registry = make_import_registry(
            r#"
                import mathematics::{Result};
            "#,
        );

        let semantic = prepare_analyzer(&registry);

        let main_path = ModulePath::new(vec!["main".to_string()]);

        let resolved = semantic.resolve_reference(&main_path, "Result");

        assert_eq!(
            resolved,
            Some(ResolvedDeclaration::Enum {
                module_path: "mathematics".to_string(),
                name: "Result".to_string(),
            })
        );
    }

    #[test]
    fn does_not_resolve_unknown_module_alias() {
        let registry = make_import_registry(
            r#"
                import mathematics as math;
            "#,
        );

        let semantic = prepare_analyzer(&registry);

        let main_path = ModulePath::new(vec!["main".to_string()]);

        assert_eq!(semantic.resolve_reference(&main_path, "unknown.add"), None);
    }

    #[test]
    fn does_not_resolve_unknown_declaration() {
        let registry = make_import_registry(
            r#"
                import mathematics as math;
            "#,
        );

        let semantic = prepare_analyzer(&registry);

        let main_path = ModulePath::new(vec!["main".to_string()]);

        assert_eq!(
            semantic.resolve_reference(&main_path, "math.multiply"),
            None
        );
    }

    #[test]
    fn does_not_resolve_unimported_declaration() {
        let registry = make_import_registry(
            r#"
                import mathematics::{add};
            "#,
        );

        let semantic = prepare_analyzer(&registry);

        let main_path = ModulePath::new(vec!["main".to_string()]);

        assert_eq!(semantic.resolve_reference(&main_path, "Vector"), None);
    }

    #[test]
    fn resolves_original_name_when_alias_is_used() {
        let registry = make_import_registry(
            r#"
                import mathematics::{add as calculate};
            "#,
        );

        let semantic = prepare_analyzer(&registry);

        let main_path = ModulePath::new(vec!["main".to_string()]);

        assert_eq!(
            semantic.resolve_reference(&main_path, "calculate"),
            Some(ResolvedDeclaration::Function {
                module_path: "mathematics".to_string(),
                name: "add".to_string(),
            })
        );

        assert_eq!(semantic.resolve_reference(&main_path, "add"), None);
    }
}
