use std::path::PathBuf;

use astravon_dsl::ast::nodes::ModulePath;
use astravon_dsl::codegen::compile_modules;
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::modules::loader::LoadedModule;
use astravon_dsl::modules::registry::ModuleRegistry;
use astravon_dsl::parser::grammar::parse_program;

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

fn compile_entry(
    registry: &ModuleRegistry,
    entry: &str,
) -> Result<Vec<astravon_dsl::runtime::OpCode>, String> {
    let path = ModulePath::new(vec![entry.to_string()]);

    compile_modules(registry, &path).map_err(|error| error.to_string())
}

// ------------------------------------------------------------
// Cross-module function compilation
// ------------------------------------------------------------

#[test]
fn compiles_module_qualified_function_call() {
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

        import math as m;

        let result = m.add(10, 20);
        "#,
    );

    let registry = create_registry(vec![math, app]);

    let result = compile_entry(&registry, "app");

    assert!(
        result.is_ok(),
        "A module-qualified function call should compile: {result:?}"
    );

    assert!(!result.unwrap().is_empty());
}

#[test]
fn compiles_selectively_imported_function() {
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

        import math::{add};

        let result = add(10, 20);
        "#,
    );

    let registry = create_registry(vec![math, app]);

    let result = compile_entry(&registry, "app");

    assert!(
        result.is_ok(),
        "A selectively imported function should compile: {result:?}"
    );
}

#[test]
fn compiles_aliased_function_import() {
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

        import math::{add as sum};

        let result = sum(10, 20);
        "#,
    );

    let registry = create_registry(vec![math, app]);

    let result = compile_entry(&registry, "app");

    assert!(
        result.is_ok(),
        "An aliased function import should compile: {result:?}"
    );
}

// ------------------------------------------------------------
// Transitive module compilation
// ------------------------------------------------------------

#[test]
fn compiles_transitive_module_function_references() {
    let math = create_module(
        "math",
        r#"
        module math;

        pub fn add(a: Int, b: Int) -> Int {
            return a + b;
        }
        "#,
    );

    let utilities = create_module(
        "utilities",
        r#"
        module utilities;

        import math as m;

        pub fn calculate() -> Int {
            return m.add(5, 10);
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import utilities as utils;

        let result = utils.calculate();
        "#,
    );

    let registry = create_registry(vec![math, utilities, app]);

    let result = compile_entry(&registry, "app");

    assert!(
        result.is_ok(),
        "Transitive module function references should compile: {result:?}"
    );
}

// ------------------------------------------------------------
// Struct compilation
// ------------------------------------------------------------

#[test]
fn compiles_selectively_imported_struct_literal() {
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

        let result = create_vector();
        "#,
    );

    let registry = create_registry(vec![geometry, app]);

    let result = compile_entry(&registry, "app");

    assert!(
        result.is_ok(),
        "An imported struct literal should compile: {result:?}"
    );
}

#[test]
fn compiles_module_qualified_struct_literal() {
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

        pub fn create_vector() -> geo.Vector {
            let vector: geo.Vector = geo.Vector {
                x: 1.0,
                y: 2.0
            };

            return vector;
        }

        let result = create_vector();
        "#,
    );

    let registry = create_registry(vec![geometry, app]);

    let result = compile_entry(&registry, "app");

    assert!(
        result.is_ok(),
        "A module-qualified struct literal should compile: {result:?}"
    );
}

// ------------------------------------------------------------
// Enum compilation
// ------------------------------------------------------------

#[test]
fn compiles_selectively_imported_enum_constructor() {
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

        let status = get_status();
        "#,
    );

    let registry = create_registry(vec![common, app]);

    let result = compile_entry(&registry, "app");

    assert!(
        result.is_ok(),
        "A selectively imported enum constructor should compile: {result:?}"
    );
}

#[test]
fn compiles_aliased_enum_constructor() {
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

    let result = compile_entry(&registry, "app");

    assert!(
        result.is_ok(),
        "An aliased enum constructor should compile: {result:?}"
    );
}

#[test]
fn compiles_module_qualified_enum_constructor() {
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

    let result = compile_entry(&registry, "app");

    assert!(
        result.is_ok(),
        "A module-qualified enum constructor should compile: {result:?}"
    );
}

// ------------------------------------------------------------
// Visibility enforcement
// ------------------------------------------------------------

#[test]
fn rejects_import_of_private_function() {
    let math = create_module(
        "math",
        r#"
        module math;

        fn add(a: Int, b: Int) -> Int {
            return a + b;
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import math::{add};

        let result = add(10, 20);
        "#,
    );

    let registry = create_registry(vec![math, app]);

    let result = compile_entry(&registry, "app");

    assert!(result.is_err(), "A private function must not be imported");
}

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

        let vector = Vector {
            x: 1.0,
            y: 2.0
        };
        "#,
    );

    let registry = create_registry(vec![geometry, app]);

    let result = compile_entry(&registry, "app");

    assert!(result.is_err(), "A private struct must not be imported");
}

// ------------------------------------------------------------
// Entry module behavior
// ------------------------------------------------------------

#[test]
fn excludes_dependency_top_level_executable_statements() {
    let dependency = create_module(
        "dependency",
        r#"
        module dependency;

        pub fn calculate() -> Int {
            return 42;
        }

        missing_dependency_function();
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import dependency as dep;

        let result = dep.calculate();
        "#,
    );

    let registry = create_registry(vec![dependency, app]);

    let result = compile_entry(&registry, "app");

    assert!(
        result.is_ok(),
        "Dependency top-level executable statements must not be compiled: {result:?}"
    );
}

#[test]
fn rejects_missing_entry_module() {
    let registry = create_registry(vec![]);

    let result = compile_entry(&registry, "app");

    assert!(
        result.is_err(),
        "Compilation must reject a missing entry module"
    );
}
