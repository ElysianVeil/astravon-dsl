use astravon_dsl::ast::nodes::Program;
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar::parse_program;

fn parse_source(source: &str) -> Result<Program, String> {
    let tokens = Lexer::tokenize(source).map_err(|error| error.to_string())?;

    parse_program(tokens).map_err(|error| error.to_string())
}

#[test]
fn parses_simple_module_import() {
    let source = r#"
        import math;

        fn main() {
            print 10;
        }
    "#;

    let program = parse_source(source).expect("Import should parse");

    assert_eq!(program.imports.len(), 1);

    let import = &program.imports[0].node;

    assert_eq!(import.path.as_string(), "math");
    assert!(import.alias.is_none());
    assert!(import.items.is_none());
}

#[test]
fn parses_nested_module_import() {
    let source = r#"
        import astravon.math;
    "#;

    let program = parse_source(source).expect("Nested import should parse");

    let import = &program.imports[0].node;

    assert_eq!(import.path.as_string(), "astravon.math");
}

#[test]
fn parses_module_import_with_alias() {
    let source = r#"
        import mathematics as math;
    "#;

    let program = parse_source(source).expect("Aliased import should parse");

    let import = &program.imports[0].node;

    assert_eq!(import.path.as_string(), "mathematics");
    assert_eq!(import.alias.as_deref(), Some("math"));
    assert!(import.items.is_none());
}

#[test]
fn parses_single_selective_import() {
    let source = r#"
        import math::{add};
    "#;

    let program = parse_source(source).expect("Selective import should parse");

    let import = &program.imports[0].node;

    assert_eq!(import.path.as_string(), "math");

    let items = import.items.as_ref().expect("Expected imported items");

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].node.name, "add");
    assert!(items[0].node.alias.is_none());
}

#[test]
fn parses_multiple_selective_imports() {
    let source = r#"
        import math::{add, subtract, multiply};
    "#;

    let program = parse_source(source).expect("Multiple imports should parse");

    let items = program.imports[0]
        .node
        .items
        .as_ref()
        .expect("Expected imported items");

    assert_eq!(items.len(), 3);

    assert_eq!(items[0].node.name, "add");
    assert_eq!(items[1].node.name, "subtract");
    assert_eq!(items[2].node.name, "multiply");
}

#[test]
fn parses_selective_import_with_alias() {
    let source = r#"
        import math::{add as sum};
    "#;

    let program = parse_source(source).expect("Aliased selective import should parse");

    let items = program.imports[0]
        .node
        .items
        .as_ref()
        .expect("Expected imported items");

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].node.name, "add");
    assert_eq!(items[0].node.alias.as_deref(), Some("sum"));
}

#[test]
fn parses_multiple_selective_imports_with_aliases() {
    let source = r#"
        import math::{
            add as sum,
            subtract as difference,
            multiply
        };
    "#;

    let program = parse_source(source).expect("Multiple aliased selective imports should parse");

    let items = program.imports[0]
        .node
        .items
        .as_ref()
        .expect("Expected imported items");

    assert_eq!(items.len(), 3);

    assert_eq!(items[0].node.name, "add");
    assert_eq!(items[0].node.alias.as_deref(), Some("sum"));

    assert_eq!(items[1].node.name, "subtract");
    assert_eq!(items[1].node.alias.as_deref(), Some("difference"));

    assert_eq!(items[2].node.name, "multiply");
    assert!(items[2].node.alias.is_none());
}

#[test]
fn rejects_empty_selective_import() {
    let source = r#"
        import math::{};
    "#;

    assert!(
        parse_source(source).is_err(),
        "An empty selective import should be rejected"
    );
}

#[test]
fn parses_multiple_module_imports() {
    let source = r#"
        import mathematics as math;
        import astravon.collections;
        import io::{read, write};
    "#;

    let program = parse_source(source).expect("Multiple module imports should parse");

    assert_eq!(program.imports.len(), 3);

    assert_eq!(program.imports[0].node.path.as_string(), "mathematics");

    assert_eq!(
        program.imports[1].node.path.as_string(),
        "astravon.collections"
    );

    assert_eq!(program.imports[2].node.path.as_string(), "io");
}
