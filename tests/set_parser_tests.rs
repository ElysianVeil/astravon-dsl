use astravon_dsl::ast::nodes::{Expression, SpannedStatement, Statement, TypeAnnotation};
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar::parse_program;

fn parse(source: &str) -> Vec<SpannedStatement> {
    let tokens = Lexer::tokenize(source).expect("Lexing failed");

    parse_program(tokens).expect("Parsing failed").statements
}

#[test]
fn test_integer_set_literal() {
    let statements = parse("let numbers = {1, 2, 3, 3};");

    match &statements[0].node {
        Statement::Let { initializer, .. } => match &initializer.node {
            Expression::Set(elements) => {
                assert_eq!(elements.len(), 4);
            }
            other => panic!("Expected Set, found {:?}", other),
        },
        other => panic!("Expected Let, found {:?}", other),
    }
}

#[test]
fn test_single_element_set() {
    let statements = parse("let numbers = {1};");

    match &statements[0].node {
        Statement::Let { initializer, .. } => {
            assert!(matches!(&initializer.node, Expression::Set(elements) if elements.len() == 1));
        }
        other => panic!("Expected Let, found {:?}", other),
    }
}

#[test]
fn test_empty_typed_set() {
    let statements = parse("let numbers: Set<Int> = {};");

    match &statements[0].node {
        Statement::Let {
            type_annotation,
            initializer,
            ..
        } => {
            assert!(matches!(
                type_annotation.as_ref(),
                Some(annotation)
                    if matches!(
                        &annotation.node,
                        TypeAnnotation::Set(element_type)
                            if matches!(&element_type.node, TypeAnnotation::Int)
                    )
            ));

            assert!(matches!(
                &initializer.node,
                Expression::Set(elements) if elements.is_empty()
            ));
        }
        other => panic!("Expected Let, found {:?}", other),
    }
}

#[test]
fn test_map_still_parses_correctly() {
    let statements = parse(r#"let ages = {"Ada": 36, "Grace": 85};"#);

    match &statements[0].node {
        Statement::Let { initializer, .. } => {
            assert!(matches!(
                &initializer.node,
                Expression::Map(entries) if entries.len() == 2
            ));
        }
        other => panic!("Expected Let, found {:?}", other),
    }
}

#[test]
fn test_empty_map_still_parses_correctly() {
    let statements = parse("let ages = {};");

    match &statements[0].node {
        Statement::Let { initializer, .. } => {
            assert!(matches!(
                &initializer.node,
                Expression::Map(entries) if entries.is_empty()
            ));
        }
        other => panic!("Expected Let, found {:?}", other),
    }
}
