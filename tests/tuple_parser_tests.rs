use astravon_dsl::ast::nodes::Expression;
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar::parse_expression;

fn parse(source: &str) -> Expression {
    let tokens = Lexer::tokenize(source).expect("Tokenization failed");

    parse_expression(tokens).expect("Parsing failed")
}

#[test]
fn test_empty_tuple() {
    assert!(matches!(
        parse("()"),
        Expression::Tuple(elements) if elements.is_empty()
    ));
}

#[test]
fn test_single_element_tuple() {
    assert!(matches!(
        parse("(10,)"),
        Expression::Tuple(elements) if elements.len() == 1
    ));
}

#[test]
fn test_two_element_tuple() {
    assert!(matches!(
        parse("(10, 20)"),
        Expression::Tuple(elements) if elements.len() == 2
    ));
}

#[test]
fn test_heterogeneous_tuple() {
    assert!(matches!(
        parse(r#"("Ada", 36, true)"#),
        Expression::Tuple(elements) if elements.len() == 3
    ));
}

#[test]
fn test_parenthesized_expression_is_not_tuple() {
    assert!(matches!(parse("(10)"), Expression::IntegerLiteral(10)));
}

#[test]
fn test_tuple_indexing() {
    assert!(matches!(
        parse("person.0"),
        Expression::TupleIndex { index: 0, .. }
    ));
}

#[test]
fn test_tuple_indexing_second_element() {
    assert!(matches!(
        parse("person.1"),
        Expression::TupleIndex { index: 1, .. }
    ));
}

#[test]
fn test_nested_tuple_indexing() {
    assert!(matches!(
        parse("employee.1.0"),
        Expression::TupleIndex {
            tuple,
            index: 0
        } if matches!(
            &tuple.node,
            Expression::TupleIndex { index: 1, .. }
        )
    ));
}

#[test]
fn test_array_indexing_remains_supported() {
    assert!(matches!(parse("numbers[0]"), Expression::Index { .. }));
}

#[test]
fn test_nested_tuple_literal() {
    assert!(matches!(
        parse(r#"("Ada", (36, "Engineer"))"#),
        Expression::Tuple(elements)
            if elements.len() == 2
                && matches!(
                    &elements[1].node,
                    Expression::Tuple(inner) if inner.len() == 2
                )
    ));
}
