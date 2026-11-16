use astravon_dsl::ast::nodes::{Expression, Statement};
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar::parse_program;

fn parse(source: &str) -> astravon_dsl::ast::nodes::Program {
    let tokens = Lexer::tokenize(source).expect("Lexing failed");
    parse_program(tokens).expect("Parsing failed")
}

#[test]
fn test_map_literal() {
    let program = parse(
        r#"
        let ages = {
            "Ada": 36,
            "Grace": 85
        };
        "#,
    );

    match &program.statements[0].node {
        Statement::Let { initializer, .. } => match &initializer.node {
            Expression::Map(entries) => {
                assert_eq!(entries.len(), 2);
            }
            other => panic!("Expected map literal, found {:?}", other),
        },
        other => panic!("Expected let statement, found {:?}", other),
    }
}

#[test]
fn test_empty_map_literal() {
    let program = parse("let ages = {};");

    match &program.statements[0].node {
        Statement::Let { initializer, .. } => {
            assert!(matches!(
                &initializer.node,
                Expression::Map(entries) if entries.is_empty()
            ));
        }
        other => panic!("Expected let statement, found {:?}", other),
    }
}

#[test]
fn test_map_indexing() {
    let program = parse(
        r#"
        let ages = {"Ada": 36};
        print ages["Ada"];
        "#,
    );

    match &program.statements[1].node {
        Statement::Print(expression) => match &expression.node {
            Expression::Index { collection, index } => {
                assert!(matches!(
                    &collection.node,
                    Expression::Identifier(name) if name == "ages"
                ));

                assert!(matches!(
                    &index.node,
                    Expression::StringLiteral(value) if value == "Ada"
                ));
            }
            other => panic!("Expected map indexing, found {:?}", other),
        },
        other => panic!("Expected print statement, found {:?}", other),
    }
}

#[test]
fn test_typed_map_annotation() {
    let program = parse(
        r#"
        let ages: Map<String, Int> = {
            "Ada": 36
        };
        "#,
    );

    match &program.statements[0].node {
        Statement::Let {
            type_annotation, ..
        } => {
            assert!(type_annotation.is_some());
        }
        other => panic!("Expected let statement, found {:?}", other),
    }
}
