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
        file_path: PathBuf::from(format!("{name}.avon")),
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
// Missing imported function
// ------------------------------------------------------------

#[test]
fn rejects_import_of_missing_function() {
    let math = create_module(
        "math",
        r#"
        module math;

        pub fn add(a: Int, b: Int) -> Int {
            return a + b;
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import math::{subtract};

        let result = subtract(10, 5);
        "#,
    );

    let registry = create_registry(vec![math, app]);

    let result = analyze_modules(&registry);

    assert!(
        result.is_err(),
        "Importing a nonexistent function must be rejected"
    );

    let error = result.unwrap_err();

    println!("Missing function correctly rejected: {error}");
}

// ------------------------------------------------------------
// Missing imported struct
// ------------------------------------------------------------

#[test]
fn rejects_import_of_missing_struct() {
    let geometry = create_module(
        "geometry",
        r#"
        module geometry;

        pub struct Point {
            x: Int,
            y: Int
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import geometry::{Vector};

        pub fn create_vector() -> Vector {
            return Vector {
                x: 10,
                y: 20
            };
        }
        "#,
    );

    let registry = create_registry(vec![geometry, app]);

    let result = analyze_modules(&registry);

    assert!(
        result.is_err(),
        "Importing a nonexistent struct must be rejected"
    );

    let error = result.unwrap_err();

    println!("Missing struct correctly rejected: {error}");
}

// ------------------------------------------------------------
// Missing imported enum
// ------------------------------------------------------------

#[test]
fn rejects_import_of_missing_enum() {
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

        import common::{AccountType};

        let account_type = AccountType.Standard;
        "#,
    );

    let registry = create_registry(vec![common, app]);

    let result = analyze_modules(&registry);

    assert!(
        result.is_err(),
        "Importing a nonexistent enum must be rejected"
    );

    let error = result.unwrap_err();

    println!("Missing enum correctly rejected: {error}");
}
