use astravon_dsl::ast::nodes::{BinaryOperator, Expression, Statement, StringSegment};
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar;

#[test]
fn test_parse_simple_interpolation() {
    let source = r#""Hello {name}!""#;
    let tokens = Lexer::tokenize(source).unwrap();
    let expression = grammar::parse_expression(tokens).unwrap();

    match expression {
        Expression::InterpolatedString(segments) => {
            assert_eq!(segments.len(), 3);

            assert!(matches!(
                &segments[0].node,
                StringSegment::Text(text) if text == "Hello "
            ));

            assert!(matches!(
                &segments[1].node,
                StringSegment::Expression(inner)
                    if matches!(
                        &inner.node,
                        Expression::Identifier(name) if name == "name"
                    )
            ));

            assert!(matches!(
                &segments[2].node,
                StringSegment::Text(text) if text == "!"
            ));
        }
        other => panic!("Expected interpolated string, found {:?}", other),
    }
}

#[test]
fn test_parse_interpolation_with_arithmetic() {
    let source = r#""Result: {20 + 22}""#;
    let tokens = Lexer::tokenize(source).unwrap();
    let expression = grammar::parse_expression(tokens).unwrap();

    match expression {
        Expression::InterpolatedString(segments) => {
            assert_eq!(segments.len(), 2);

            assert!(matches!(
                &segments[0].node,
                StringSegment::Text(text) if text == "Result: "
            ));

            assert!(matches!(
                &segments[1].node,
                StringSegment::Expression(inner)
                    if matches!(
                        &inner.node,
                        Expression::Binary {
                            left,
                            operator: BinaryOperator::Add,
                            right,
                        } if matches!(&left.node, Expression::IntegerLiteral(20))
                            && matches!(&right.node, Expression::IntegerLiteral(22))
                    )
            ));
        }
        other => panic!("Expected interpolated string, found {:?}", other),
    }
}

#[test]
fn test_parse_multiple_interpolations() {
    let source = r#""{name} is {age} years old.""#;
    let tokens = Lexer::tokenize(source).unwrap();
    let expression = grammar::parse_expression(tokens).unwrap();

    match expression {
        Expression::InterpolatedString(segments) => {
            assert_eq!(segments.len(), 4);

            assert!(matches!(
                &segments[0].node,
                StringSegment::Expression(inner)
                    if matches!(
                        &inner.node,
                        Expression::Identifier(name) if name == "name"
                    )
            ));

            assert!(matches!(
                &segments[1].node,
                StringSegment::Text(text) if text == " is "
            ));

            assert!(matches!(
                &segments[2].node,
                StringSegment::Expression(inner)
                    if matches!(
                        &inner.node,
                        Expression::Identifier(name) if name == "age"
                    )
            ));

            assert!(matches!(
                &segments[3].node,
                StringSegment::Text(text) if text == " years old."
            ));
        }
        other => panic!("Expected interpolated string, found {:?}", other),
    }
}

#[test]
fn test_parse_interpolation_inside_print_statement() {
    let source = r#"
        let name = "Astravon";
        print "Welcome {name}!";
    "#;

    let tokens = Lexer::tokenize(source).unwrap();
    let program = grammar::parse_program(tokens).unwrap();

    assert_eq!(program.statements.len(), 2);

    match &program.statements[1].node {
        Statement::Print(expression) => {
            assert!(matches!(
                &expression.node,
                Expression::InterpolatedString(_)
            ));
        }
        other => panic!("Expected interpolated print statement, found {:?}", other),
    }
}

#[test]
fn test_parse_simple_interpolated_string() {
    let source = r#""Hello {name}!""#;

    let tokens = Lexer::tokenize(source).unwrap();
    let expression = grammar::parse_expression(tokens).unwrap();

    match expression {
        Expression::InterpolatedString(segments) => {
            assert_eq!(segments.len(), 3);

            assert!(matches!(
                &segments[0].node,
                StringSegment::Text(text) if text == "Hello "
            ));

            assert!(matches!(
                &segments[1].node,
                StringSegment::Expression(inner)
                    if matches!(
                        &inner.node,
                        Expression::Identifier(name) if name == "name"
                    )
            ));

            assert!(matches!(
                &segments[2].node,
                StringSegment::Text(text) if text == "!"
            ));
        }
        other => panic!("Expected interpolated string, got {:?}", other),
    }
}

#[test]
fn test_parse_arithmetic_interpolation() {
    let source = r#""Next year: {age + 1}""#;

    let tokens = Lexer::tokenize(source).unwrap();
    let expression = grammar::parse_expression(tokens).unwrap();

    match expression {
        Expression::InterpolatedString(segments) => {
            assert!(matches!(
                &segments[1].node,
                StringSegment::Expression(inner)
                    if matches!(
                        &inner.node,
                        Expression::Binary {
                            operator: BinaryOperator::Add,
                            ..
                        }
                    )
            ));
        }
        other => panic!("Expected interpolated string, got {:?}", other),
    }
}

#[test]
fn test_parse_interpolation_with_parentheses() {
    let source = r#""Result: {(10 + 5) * 2}""#;

    let tokens = Lexer::tokenize(source).unwrap();
    let expression = grammar::parse_expression(tokens).unwrap();

    match expression {
        Expression::InterpolatedString(segments) => {
            assert!(matches!(
                &segments[1].node,
                StringSegment::Expression(inner)
                    if matches!(
                        &inner.node,
                        Expression::Binary {
                            operator: BinaryOperator::Multiply,
                            ..
                        }
                    )
            ));
        }
        other => panic!("Expected interpolated string, got {:?}", other),
    }
}
