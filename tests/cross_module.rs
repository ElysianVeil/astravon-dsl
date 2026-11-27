use astravon_dsl::ast::nodes::ModulePath;
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::modules::loader::LoadedModule;
use astravon_dsl::modules::registry::ModuleRegistry;
use astravon_dsl::parser::grammar::parse_program;
use astravon_dsl::semantics::module_analyzer::ModuleSemanticAnalyzer;

use std::path::PathBuf;

// ------------------------------------------------------------
// Test helpers
// ------------------------------------------------------------

fn parse_source(source: &str) -> astravon_dsl::ast::nodes::Program {
    let tokens = Lexer::tokenize(source).expect("Source should tokenize");

    parse_program(tokens).expect("Source should parse")
}

fn create_module(name: &str, source: &str) -> LoadedModule {
    LoadedModule {
        path: ModulePath::new(vec![name.to_string()]),
        file_path: PathBuf::from(format!("{name}.av")),
        program: parse_source(source),
    }
}

fn create_registry(modules: Vec<LoadedModule>) -> ModuleRegistry {
    let mut registry = ModuleRegistry::new();

    for module in modules {
        registry
            .register(module)
            .expect("Module registration should succeed");
    }

    registry
}

fn analyze_modules(registry: &ModuleRegistry) -> Result<(), String> {
    let mut analyzer = ModuleSemanticAnalyzer::new();

    analyzer
        .register_modules(registry)
        .map_err(|error| error.to_string())?;

    analyzer
        .resolve_imports(registry)
        .map_err(|error| error.to_string())?;

    analyzer
        .analyze_modules(registry)
        .map_err(|error| error.to_string())
}

// ------------------------------------------------------------
// Struct imports
// ------------------------------------------------------------

#[test]
fn resolves_selectively_imported_struct() {
    let geometry = create_module(
        "geometry",
        r#"
        module geometry;

        pub struct Vector {
            x: Float,
            y: Float
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import geometry::{Vector};

        pub fn magnitude(vector: Vector) -> Float {
            return 1.0;
        }
        "#,
    );

    let registry = create_registry(vec![geometry, app]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "A selectively imported struct should resolve in a function signature"
    );
}

#[test]
fn resolves_selectively_imported_struct_with_alias() {
    let geometry = create_module(
        "geometry",
        r#"
        module geometry;

        pub struct Vector {
            x: Float,
            y: Float
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import geometry::{Vector as Point};

        pub fn distance(point: Point) -> Float {
            return 1.0;
        }
        "#,
    );

    let registry = create_registry(vec![geometry, app]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "An aliased struct import should resolve"
    );
}

#[test]
fn resolves_module_qualified_struct() {
    let geometry = create_module(
        "geometry",
        r#"
        module geometry;

        pub struct Vector {
            x: Float,
            y: Float
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import geometry as geo;

        pub fn magnitude(vector: geo.Vector) -> Float {
            return 1.0;
        }
        "#,
    );

    let registry = create_registry(vec![geometry, app]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "A module-qualified struct should resolve"
    );
}

#[test]
fn resolves_struct_literal_using_selective_import() {
    let geometry = create_module(
        "geometry",
        r#"
        module geometry;

        pub struct Vector {
            x: Float,
            y: Float
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import geometry::{Vector};

        pub fn create_vector() -> Vector {
            let vector: Vector = Vector {
                x: 1.0,
                y: 2.0
            };

            return vector;
        }
        "#,
    );

    let registry = create_registry(vec![geometry, app]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "A struct literal should resolve using an imported struct"
    );
}

// ------------------------------------------------------------
// Structs containing imported types
// ------------------------------------------------------------

#[test]
fn resolves_struct_field_using_imported_enum() {
    let common = create_module(
        "common",
        r#"
        module common;

        pub enum Status {
            Active,
            Inactive
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import common::{Status};

        pub struct Account {
            status: Status
        }
        "#,
    );

    let registry = create_registry(vec![common, app]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "A struct field should resolve an imported enum type"
    );
}

// ------------------------------------------------------------
// Enum imports
// ------------------------------------------------------------

#[test]
fn resolves_selectively_imported_enum() {
    let common = create_module(
        "common",
        r#"
        module common;

        pub enum Status {
            Active,
            Inactive
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import common::{Status};

        pub fn get_status() -> Status {
            return Status.Active;
        }
        "#,
    );

    let registry = create_registry(vec![common, app]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "A selectively imported enum should resolve"
    );
}

#[test]
fn resolves_selectively_imported_enum_with_alias() {
    let common = create_module(
        "common",
        r#"
        module common;

        pub enum Status {
            Active,
            Inactive
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import common::{Status as AccountStatus};

        pub fn get_status() -> AccountStatus {
            return AccountStatus.Active;
        }
        "#,
    );

    let registry = create_registry(vec![common, app]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "An aliased enum should resolve in annotations and constructors"
    );
}

#[test]
fn resolves_module_qualified_enum() {
    let common = create_module(
        "common",
        r#"
        module common;

        pub enum Status {
            Active,
            Inactive
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import common as shared;

        pub fn get_status() -> shared.Status {
            return shared.Status.Active;
        }
        "#,
    );

    let registry = create_registry(vec![common, app]);
    let result = analyze_modules(&registry);

    assert!(
        result.is_ok(),
        "A module-qualified enum should resolve: {result:?}"
    );
}

// ------------------------------------------------------------
// Imported types in function signatures
// ------------------------------------------------------------

#[test]
fn resolves_imported_struct_in_function_parameter_and_return_type() {
    let geometry = create_module(
        "geometry",
        r#"
        module geometry;

        pub struct Vector {
            x: Float,
            y: Float
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import geometry::{Vector};

        pub fn copy_vector(vector: Vector) -> Vector {
            return vector;
        }
        "#,
    );

    let registry = create_registry(vec![geometry, app]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "Imported struct types should work in parameter and return annotations"
    );
}

#[test]
fn resolves_imported_enum_in_function_parameter_and_return_type() {
    let common = create_module(
        "common",
        r#"
        module common;

        pub enum Status {
            Active,
            Inactive
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import common::{Status};

        pub fn copy_status(status: Status) -> Status {
            return status;
        }
        "#,
    );

    let registry = create_registry(vec![common, app]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "Imported enum types should work in parameter and return annotations"
    );
}

// ------------------------------------------------------------
// Visibility
// ------------------------------------------------------------

#[test]
fn rejects_import_of_private_struct() {
    let geometry = create_module(
        "geometry",
        r#"
        module geometry;

        struct Vector {
            x: Float,
            y: Float
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import geometry::{Vector};

        pub fn magnitude(vector: Vector) -> Float {
            return 1.0;
        }
        "#,
    );

    let registry = create_registry(vec![geometry, app]);

    assert!(
        analyze_modules(&registry).is_err(),
        "A private struct must not be importable from another module"
    );
}

#[test]
fn rejects_import_of_private_enum() {
    let common = create_module(
        "common",
        r#"
        module common;

        enum Status {
            Active,
            Inactive
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import common::{Status};

        pub fn get_status() -> Status {
            return Status.Active;
        }
        "#,
    );

    let registry = create_registry(vec![common, app]);

    assert!(
        analyze_modules(&registry).is_err(),
        "A private enum must not be importable from another module"
    );
}
