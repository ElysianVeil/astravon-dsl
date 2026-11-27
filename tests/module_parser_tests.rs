use astravon_dsl::ast::nodes::{Statement, Visibility};
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar::parse_program;

#[test]
fn test_module_declaration() {
    let source = "module mathematics;";

    let tokens = Lexer::tokenize(source).unwrap();
    let program = parse_program(tokens).unwrap();

    let module = program.module.unwrap();

    assert_eq!(module.node.path.as_string(), "mathematics");

    assert!(program.imports.is_empty());
    assert!(program.statements.is_empty());
}

#[test]
fn test_dotted_module_declaration() {
    let source = "module astravon.mathematics;";

    let tokens = Lexer::tokenize(source).unwrap();
    let program = parse_program(tokens).unwrap();

    assert_eq!(
        program.module.unwrap().node.path.as_string(),
        "astravon.mathematics"
    );
}

#[test]
fn test_module_import() {
    let source = r#"
        module application;
        import mathematics;
    "#;

    let tokens = Lexer::tokenize(source).unwrap();
    let program = parse_program(tokens).unwrap();

    assert_eq!(program.imports.len(), 1);

    assert_eq!(program.imports[0].node.path.as_string(), "mathematics");

    assert!(program.imports[0].node.alias.is_none());
    assert!(program.imports[0].node.items.is_none());
}

#[test]
fn test_module_import_alias() {
    let source = "import mathematics as math;";

    let tokens = Lexer::tokenize(source).unwrap();
    let program = parse_program(tokens).unwrap();

    assert_eq!(program.imports[0].node.alias.as_deref(), Some("math"));
}

#[test]
fn test_selective_import() {
    let source = "import mathematics::{add, subtract};";

    let tokens = Lexer::tokenize(source).unwrap();
    let program = parse_program(tokens).unwrap();

    let items = program.imports[0].node.items.as_ref().unwrap();

    assert_eq!(items.len(), 2);
    assert_eq!(items[0].node.name, "add");
    assert_eq!(items[1].node.name, "subtract");
}

#[test]
fn test_selective_import_aliases() {
    let source = "import mathematics::{add as sum, subtract as difference};";

    let tokens = Lexer::tokenize(source).unwrap();
    let program = parse_program(tokens).unwrap();

    let items = program.imports[0].node.items.as_ref().unwrap();

    assert_eq!(items[0].node.alias.as_deref(), Some("sum"));
    assert_eq!(items[1].node.alias.as_deref(), Some("difference"));
}

#[test]
fn test_private_function_is_default() {
    let source = r#"
        fn calculate(value: Int) -> Int {
            return value;
        }
    "#;

    let tokens = Lexer::tokenize(source).unwrap();
    let program = parse_program(tokens).unwrap();

    match &program.statements[0].node {
        Statement::Function { visibility, .. } => {
            assert_eq!(*visibility, Visibility::Private);
        }
        other => panic!("Expected function, found {:?}", other),
    }
}

#[test]
fn test_public_function() {
    let source = r#"
        pub fn calculate(value: Int) -> Int {
            return value;
        }
    "#;

    let tokens = Lexer::tokenize(source).unwrap();
    let program = parse_program(tokens).unwrap();

    match &program.statements[0].node {
        Statement::Function { visibility, .. } => {
            assert_eq!(*visibility, Visibility::Public);
        }
        other => panic!("Expected function, found {:?}", other),
    }
}
