use std::path::PathBuf;

use astravon_dsl::ast::nodes::ModulePath;
use astravon_dsl::codegen::compile_modules;
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::modules::loader::LoadedModule;
use astravon_dsl::modules::registry::ModuleRegistry;
use astravon_dsl::parser::grammar::parse_program;
use astravon_dsl::runtime::executor::execute_with_output;
use astravon_dsl::runtime::{AVM, Value};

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

fn compile_entry(registry: &ModuleRegistry, entry: &str) -> Vec<astravon_dsl::runtime::OpCode> {
    let path = ModulePath::new(vec![entry.to_string()]);

    compile_modules(registry, &path).expect("Module compilation should succeed")
}

// ------------------------------------------------------------
// Cross-module runtime execution
// ------------------------------------------------------------

#[test]
fn executes_module_qualified_function_call() {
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

    // Compile the application and its imported module.
    let opcodes = compile_entry(&registry, "app");

    // Initialize the AVM with the compiled instructions.
    let mut vm = AVM::new(opcodes);

    // Execute the compiled program.
    let output =
        execute_with_output(&mut vm).expect("Compiled module program should execute successfully");

    // The program does not explicitly print anything.
    assert!(output.is_empty());

    // Verify that the imported function actually executed.
    assert_eq!(
        vm.variables.get("result"),
        Some(&Value::Int(30)),
        "The imported math.add function should return 30"
    );
}

#[test]
fn executes_transitive_module_function_calls() {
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

        pub fn add_three(a: Int, b: Int, c: Int) -> Int {
            let partial = m.add(a, b);
            return m.add(partial, c);
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import utilities as u;

        let result = u.add_three(10, 20, 12);
        "#,
    );

    let registry = create_registry(vec![math, utilities, app]);

    let opcodes = compile_entry(&registry, "app");

    let mut vm = AVM::new(opcodes);

    let output =
        execute_with_output(&mut vm).expect("Transitive module calls should execute successfully");

    assert!(output.is_empty());

    assert_eq!(
        vm.variables.get("result"),
        Some(&Value::Int(42)),
        "The application should receive the result of the transitive module calls"
    );
}

#[test]
fn executes_imported_struct_construction_and_field_access() {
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

        import geometry as geo;

        let point = geo.Point {
            x: 10,
            y: 20
        };

        let result = point.x;
        "#,
    );

    let registry = create_registry(vec![geometry, app]);

    let opcodes = compile_entry(&registry, "app");

    let mut vm = AVM::new(opcodes);

    execute_with_output(&mut vm)
        .expect("Imported struct construction and field access should execute");

    assert_eq!(
        vm.variables.get("point"),
        Some(&Value::Struct {
            name: "geometry.Point".to_string(),
            fields: vec![
                ("x".to_string(), Value::Int(10)),
                ("y".to_string(), Value::Int(20)),
            ],
        }),
        "The constructed struct should retain its fully qualified identity"
    );

    assert_eq!(
        vm.variables.get("result"),
        Some(&Value::Int(10)),
        "The application should be able to access the imported struct's field"
    );
}

#[test]
fn executes_imported_enum_construction() {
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

        let status = shared.Status.Active;
        "#,
    );

    let registry = create_registry(vec![common, app]);

    let opcodes = compile_entry(&registry, "app");

    let mut vm = AVM::new(opcodes);

    execute_with_output(&mut vm).expect("Imported enum construction should execute successfully");

    assert_eq!(
        vm.variables.get("status"),
        Some(&Value::Enum {
            enum_name: "common.Status".to_string(),
            variant: "Active".to_string(),
            payload: vec![],
        }),
        "The enum should retain its canonical module-qualified identity"
    );
}

#[test]
fn executes_match_on_imported_enum_variant() {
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

        let status = shared.Status.Active;

        let result = match status {
            shared.Status.Active => 1,
            shared.Status.Inactive => 0
        };
        "#,
    );

    let registry = create_registry(vec![common, app]);

    let opcodes = compile_entry(&registry, "app");

    let mut vm = AVM::new(opcodes);

    execute_with_output(&mut vm)
        .expect("Matching an imported enum variant should execute successfully");

    assert_eq!(
        vm.variables.get("result"),
        Some(&Value::Int(1)),
        "The Active branch should execute for Status.Active"
    );
}

#[test]
fn executes_selectively_imported_function() {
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

        let result = add(15, 27);
        "#,
    );

    let registry = create_registry(vec![math, app]);
    let opcodes = compile_entry(&registry, "app");
    let mut vm = AVM::new(opcodes);

    execute_with_output(&mut vm)
        .expect("A selectively imported function should execute successfully");

    assert_eq!(
        vm.variables.get("result"),
        Some(&Value::Int(42)),
        "The selectively imported function should return 42"
    );
}

#[test]
fn executes_aliased_selectively_imported_function() {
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

        let result = sum(19, 23);
        "#,
    );

    let registry = create_registry(vec![math, app]);
    let opcodes = compile_entry(&registry, "app");
    let mut vm = AVM::new(opcodes);

    execute_with_output(&mut vm)
        .expect("An aliased selectively imported function should execute successfully");

    assert_eq!(
        vm.variables.get("result"),
        Some(&Value::Int(42)),
        "The aliased function should resolve to math.add and return 42"
    );
}

#[test]
fn dependency_top_level_statements_are_not_executed() {
    let dependency = create_module(
        "dependency",
        r#"
        module dependency;

        let dependency_marker = 99;

        pub fn get_value() -> Int {
            return 42;
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import dependency::{get_value};

        let app_marker = 10;
        let result = get_value();
        "#,
    );

    let registry = create_registry(vec![dependency, app]);
    let opcodes = compile_entry(&registry, "app");
    let mut vm = AVM::new(opcodes);

    execute_with_output(&mut vm)
        .expect("The entry module should execute with its dependency available");

    assert_eq!(
        vm.variables.get("result"),
        Some(&Value::Int(42)),
        "The dependency's function declaration should be available"
    );

    assert_eq!(
        vm.variables.get("app_marker"),
        Some(&Value::Int(10)),
        "The entry module's top-level statements should execute"
    );

    assert!(
        !vm.variables.contains_key("dependency_marker"),
        "A dependency's top-level executable statements should not execute"
    );
}

#[test]
fn executes_shared_dependency_through_multiple_importing_branches() {
    let shared = create_module(
        "utilities",
        r#"
        module utilities;

        pub fn double(value: Int) -> Int {
            return value * 2;
        }

        pub fn triple(value: Int) -> Int {
            return value * 3;
        }
        "#,
    );

    let left = create_module(
        "left",
        r#"
        module left;

        import utilities as utilities;

        pub fn calculate() -> Int {
            return utilities.double(10);
        }
        "#,
    );

    let right = create_module(
        "right",
        r#"
        module right;

        import utilities as utilities;

        pub fn calculate() -> Int {
            return utilities.triple(10);
        }
        "#,
    );

    let app = create_module(
        "app",
        r#"
        module app;

        import left as left;
        import right as right;

        let first = left.calculate();
        let second = right.calculate();
        let total = first + second;
        "#,
    );

    let registry = create_registry(vec![shared, left, right, app]);

    let opcodes = compile_entry(&registry, "app");
    let mut vm = AVM::new(opcodes);

    let output = execute_with_output(&mut vm)
        .expect("Both branches should execute functions from their shared dependency");

    assert!(output.is_empty(), "The program should not produce output");

    assert_eq!(
        vm.variables.get("first"),
        Some(&Value::Int(20)),
        "The left branch should obtain its result from utilities.double"
    );

    assert_eq!(
        vm.variables.get("second"),
        Some(&Value::Int(30)),
        "The right branch should obtain its result from utilities.triple"
    );

    assert_eq!(
        vm.variables.get("total"),
        Some(&Value::Int(50)),
        "Both branches should successfully use the shared dependency"
    );
}
