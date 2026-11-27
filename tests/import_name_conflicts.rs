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

fn create_nested_module(path: &[&str], source: &str) -> LoadedModule {
    let segments: Vec<String> = path.iter().map(|segment| segment.to_string()).collect();

    let file_path = path.iter().collect::<PathBuf>().with_extension("avon");

    LoadedModule {
        path: ModulePath::new(segments),
        file_path,
        program: parse_source(source),
    }
}

// ------------------------------------------------------------
// Duplicate imports
// ------------------------------------------------------------

#[test]
fn rejects_duplicate_selective_imports() {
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
        import math::{add};

        let result = add(10, 20);
        "#,
    );

    let registry = create_registry(vec![math, app]);

    assert!(
        analyze_modules(&registry).is_err(),
        "Duplicate selective imports should be rejected"
    );
}

// ------------------------------------------------------------
// Conflicting aliases
// ------------------------------------------------------------

#[test]
fn rejects_different_imports_using_the_same_alias() {
    let math = create_module(
        "math",
        r#"
        module math;

        pub fn add(a: Int, b: Int) -> Int {
            return a + b;
        }
        "#,
    );

    let geometry = create_module(
        "geometry",
        r#"
        module geometry;

        pub fn distance(a: Int, b: Int) -> Int {
            return a - b;
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import math::{add as calculate};
        import geometry::{distance as calculate};

        let result = calculate(10, 5);
        "#,
    );

    let registry = create_registry(vec![math, geometry, app]);

    assert!(
        analyze_modules(&registry).is_err(),
        "Different imported symbols must not silently share the same alias"
    );
}

// ------------------------------------------------------------
// Local declaration conflicts
// ------------------------------------------------------------

#[test]
fn rejects_local_function_conflicting_with_imported_function() {
    let math = create_module(
        "math",
        r#"
        module math;

        pub fn calculate(value: Int) -> Int {
            return value + 10;
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import math::{calculate};

        pub fn calculate(value: Int) -> Int {
            return value * 2;
        }

        let result = calculate(5);
        "#,
    );

    let registry = create_registry(vec![math, app]);

    assert!(
        analyze_modules(&registry).is_err(),
        "A local function must not silently shadow an imported function"
    );
}

// ------------------------------------------------------------
// Conflicting symbols from different modules
// ------------------------------------------------------------

#[test]
fn rejects_same_symbol_imported_from_different_modules() {
    let first = create_module(
        "first",
        r#"
        module first;

        pub struct Config {
            value: Int
        }
        "#,
    );

    let second = create_module(
        "second",
        r#"
        module second;

        pub struct Config {
            enabled: Bool
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import first::{Config};
        import second::{Config};

        "#,
    );

    let registry = create_registry(vec![first, second, app]);

    assert!(
        analyze_modules(&registry).is_err(),
        "Two imported types must not occupy the same local name"
    );
}

// ------------------------------------------------------------
// Ambiguous whole-module imports
// ------------------------------------------------------------

#[test]
fn rejects_conflicting_unaliased_module_import_aliases() {
    let geometry_vector = create_nested_module(
        &["geometry", "vector"],
        r#"
        module geometry.vector;

        pub fn calculate(value: Int) -> Int {
            return value + 10;
        }
        "#,
    );

    let physics_vector = create_nested_module(
        &["physics", "vector"],
        r#"
        module physics.vector;

        pub fn calculate(value: Int) -> Int {
            return value * 2;
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import geometry.vector;
        import physics.vector;

        let result = vector.calculate(10);
        "#,
    );

    let registry = create_registry(vec![geometry_vector, physics_vector, app]);

    let result = analyze_modules(&registry);

    assert!(
        result.is_err(),
        "Ambiguous unaliased module imports must be rejected"
    );

    let error = result.unwrap_err();

    assert!(
        error.contains("duplicate import alias") && error.contains("vector"),
        "Expected a duplicate module alias diagnostic, received: {error}"
    );
}

// ------------------------------------------------------------
// Mixed whole-module and selective imports
// ------------------------------------------------------------

#[test]
fn supports_whole_module_and_selective_imports_from_same_module() {
    let math = create_module(
        "math",
        r#"
        module math;

        pub fn add(a: Int, b: Int) -> Int {
            return a + b;
        }

        pub fn multiply(a: Int, b: Int) -> Int {
            return a * b;
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import math;
        import math::{add as sum};

        let first = math.add(10, 20);
        let second = sum(10, 20);
        let third = math.multiply(5, 4);
        "#,
    );

    let registry = create_registry(vec![math, app]);

    let result = analyze_modules(&registry);

    assert!(
        result.is_ok(),
        "Whole-module and selective imports from the same module should coexist: {:?}",
        result.err()
    );
}

// ------------------------------------------------------------
// Multiple aliases for the same declaration
// ------------------------------------------------------------

#[test]
fn supports_multiple_aliases_for_the_same_imported_function() {
    let math = create_module(
        "math",
        r#"
        module math;

        pub fn calculate(value: Int) -> Int {
            return value * 2;
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import math::{calculate as double};
        import math::{calculate as twice};

        let first = double(10);
        let second = twice(20);
        "#,
    );

    let registry = create_registry(vec![math, app]);

    let result = analyze_modules(&registry);

    assert!(
        result.is_ok(),
        "Different aliases for the same declaration should be permitted: {:?}",
        result.err()
    );
}

#[test]
fn supports_selective_import_with_whole_module_import_from_another_module() {
    let geometry = create_module(
        "geometry",
        r#"
        module geometry;

        pub fn calculate(value: Int) -> Int {
            return value * 2;
        }
        "#,
    );

    let physics = create_module(
        "physics",
        r#"
        module physics;

        pub fn calculate(value: Int) -> Int {
            return value * 3;
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import geometry::{calculate};
        import physics;

        let first = calculate(10);
        let second = physics.calculate(10);
        "#,
    );

    let registry = create_registry(vec![geometry, physics, app]);

    let result = analyze_modules(&registry);

    assert!(
        result.is_ok(),
        "Selective and whole-module imports from different modules should coexist: {:?}",
        result.err()
    );
}
