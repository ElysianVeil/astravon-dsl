use std::path::PathBuf;

use astravon_dsl::ast::nodes::ModulePath;
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::modules::loader::LoadedModule;
use astravon_dsl::modules::registry::ModuleRegistry;
use astravon_dsl::parser::grammar::parse_program;
use astravon_dsl::semantics::module_analyzer::ModuleSemanticAnalyzer;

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
        .map_err(|error| error.to_string())?;

    Ok(())
}

// ---------------------------------------------------------
// Selective imports
// ---------------------------------------------------------

#[test]
fn analyzes_selectively_imported_function() {
    let math = create_module(
        "math",
        r#"
            module math;

            pub fn add(a: Int, b: Int) -> Int {
                return a + b;
            }
        "#,
    );

    let application = create_module(
        "application",
        r#"
            module application;

            import math::{add};

            fn main() -> Int {
                return add(10, 20);
            }
        "#,
    );

    let registry = create_registry(vec![math, application]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "A selectively imported function should resolve and analyze"
    );
}

#[test]
fn analyzes_selectively_imported_function_with_alias() {
    let math = create_module(
        "math",
        r#"
            module math;

            pub fn add(a: Int, b: Int) -> Int {
                return a + b;
            }
        "#,
    );

    let application = create_module(
        "application",
        r#"
            module application;

            import math::{add as sum};

            fn main() -> Int {
                return sum(10, 20);
            }
        "#,
    );

    let registry = create_registry(vec![math, application]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "An aliased selective import should resolve and analyze"
    );
}

// ---------------------------------------------------------
// Module-qualified imports
// ---------------------------------------------------------

#[test]
fn analyzes_module_qualified_function_call() {
    let math = create_module(
        "math",
        r#"
            module math;

            pub fn add(a: Int, b: Int) -> Int {
                return a + b;
            }
        "#,
    );

    let application = create_module(
        "application",
        r#"
            module application;

            import math;

            fn main() -> Int {
                return math.add(10, 20);
            }
        "#,
    );

    let registry = create_registry(vec![math, application]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "A function accessed through its module alias should resolve"
    );
}

#[test]
fn analyzes_module_qualified_function_call_with_alias() {
    let math = create_module(
        "math",
        r#"
            module math;

            pub fn add(a: Int, b: Int) -> Int {
                return a + b;
            }
        "#,
    );

    let application = create_module(
        "application",
        r#"
            module application;

            import math as mathematics;

            fn main() -> Int {
                return mathematics.add(10, 20);
            }
        "#,
    );

    let registry = create_registry(vec![math, application]);

    assert!(
        analyze_modules(&registry).is_ok(),
        "A module-qualified call through an alias should resolve"
    );
}

// ---------------------------------------------------------
// Function argument validation
// ---------------------------------------------------------

#[test]
fn rejects_imported_function_with_wrong_argument_count() {
    let math = create_module(
        "math",
        r#"
            module math;

            pub fn add(a: Int, b: Int) -> Int {
                return a + b;
            }
        "#,
    );

    let application = create_module(
        "application",
        r#"
            module application;

            import math::{add};

            fn main() -> Int {
                return add(10);
            }
        "#,
    );

    let registry = create_registry(vec![math, application]);

    assert!(
        analyze_modules(&registry).is_err(),
        "An imported function called with the wrong number of arguments must fail"
    );
}

#[test]
fn rejects_imported_function_with_wrong_argument_type() {
    let math = create_module(
        "math",
        r#"
            module math;

            pub fn add(a: Int, b: Int) -> Int {
                return a + b;
            }
        "#,
    );

    let application = create_module(
        "application",
        r#"
            module application;

            import math::{add};

            fn main() -> Int {
                return add("hello", 20);
            }
        "#,
    );

    let registry = create_registry(vec![math, application]);

    assert!(
        analyze_modules(&registry).is_err(),
        "An imported function called with an incompatible argument type must fail"
    );
}

// ---------------------------------------------------------
// Import resolution restrictions
// ---------------------------------------------------------

#[test]
fn rejects_call_to_unimported_function() {
    let math = create_module(
        "math",
        r#"
            module math;

            pub fn add(a: Int, b: Int) -> Int {
                return a + b;
            }

            pub fn subtract(a: Int, b: Int) -> Int {
                return a - b;
            }
        "#,
    );

    let application = create_module(
        "application",
        r#"
            module application;

            import math::{add};

            fn main() -> Int {
                return subtract(20, 10);
            }
        "#,
    );

    let registry = create_registry(vec![math, application]);

    assert!(
        analyze_modules(&registry).is_err(),
        "A declaration that was not imported must not be accessible"
    );
}

#[test]
fn rejects_call_to_nonexistent_imported_function() {
    let math = create_module(
        "math",
        r#"
            module math;

            pub fn add(a: Int, b: Int) -> Int {
                return a + b;
            }
        "#,
    );

    let application = create_module(
        "application",
        r#"
            module application;

            import math::{add};

            fn main() -> Int {
                return multiply(10, 20);
            }
        "#,
    );

    let registry = create_registry(vec![math, application]);

    assert!(
        analyze_modules(&registry).is_err(),
        "An undeclared function must be rejected"
    );
}
