use astravon_dsl::ast::nodes::{Expression, SpannedStatement, Statement, TypeAnnotation};
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar::parse_program;

fn parse(source: &str) -> Vec<SpannedStatement> {
    let tokens = Lexer::tokenize(source).expect("Tokenization failed");

    parse_program(tokens).expect("Parsing failed").statements
}

#[test]
fn test_integer_array_annotation() {
    let statements = parse("let numbers: [Int] = [1, 2, 3];");

    assert!(matches!(
        &statements[0].node,
        Statement::Let {
            type_annotation: Some(annotation),
            ..
        } if matches!(
            &annotation.node,
            TypeAnnotation::Array(inner)
                if matches!(&inner.node, TypeAnnotation::Int)
        )
    ));
}

#[test]
fn test_nested_array_annotation() {
    let statements = parse("let matrix: [[Float]] = [[1.0, 2.0], [3.0, 4.0]];");

    assert!(matches!(
        &statements[0].node,
        Statement::Let {
            type_annotation: Some(annotation),
            ..
        } if matches!(
            &annotation.node,
            TypeAnnotation::Array(inner)
                if matches!(
                    &inner.node,
                    TypeAnnotation::Array(element)
                        if matches!(&element.node, TypeAnnotation::Float)
                )
        )
    ));
}

#[test]
fn test_empty_typed_array() {
    let statements = parse("let numbers: [Int] = [];");

    assert!(matches!(
        &statements[0].node,
        Statement::Let {
            type_annotation: Some(annotation),
            initializer,
            ..
        } if matches!(
            &annotation.node,
            TypeAnnotation::Array(inner)
                if matches!(&inner.node, TypeAnnotation::Int)
        ) && matches!(
            &initializer.node,
            Expression::Array(elements) if elements.is_empty()
        )
    ));
}

#[test]
fn test_array_index_assignment() {
    let statements = parse("numbers[0] = 50;");

    assert!(matches!(
        &statements[0].node,
        Statement::IndexAssignment {
            target,
            value,
        } if matches!(
            &target.node,
            Expression::Index { .. }
        ) && matches!(
            &value.node,
            Expression::IntegerLiteral(50)
        )
    ));
}

#[test]
fn test_nested_array_index_assignment() {
    let statements = parse("matrix[0][1] = 20;");

    assert!(matches!(
        &statements[0].node,
        Statement::IndexAssignment {
            target,
            value,
        } if matches!(
            &target.node,
            Expression::Index { collection, .. }
                if matches!(
                    &collection.node,
                    Expression::Index { .. }
                )
        ) && matches!(
            &value.node,
            Expression::IntegerLiteral(20)
        )
    ));
}

#[test]
fn test_array_index_expression() {
    let statements = parse("print numbers[2];");

    assert!(matches!(
        &statements[0].node,
        Statement::Print(expression)
            if matches!(
                &expression.node,
                Expression::Index { .. }
            )
    ));
}
