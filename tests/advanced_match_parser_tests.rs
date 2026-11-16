use astravon_dsl::ast::nodes::{Expression, MatchPattern};
use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar::parse_expression;

fn parse(source: &str) -> Expression {
    let tokens = Lexer::tokenize(source).expect("Tokenization failed");
    parse_expression(tokens).expect("Parsing failed")
}

#[test]
fn test_or_pattern() {
    let expression = parse(
        r#"
        match value {
            1 | 2 | 3 => "Small",
            _ => "Other"
        }
        "#,
    );

    let Expression::Match { arms, .. } = expression else {
        panic!("Expected match expression");
    };

    assert_eq!(arms.len(), 2);

    assert!(matches!(
        &arms[0].node.pattern.node,
        MatchPattern::Or(patterns)
            if patterns.len() == 3
                && matches!(&patterns[0].node, MatchPattern::Int(1))
                && matches!(&patterns[1].node, MatchPattern::Int(2))
                && matches!(&patterns[2].node, MatchPattern::Int(3))
    ));

    assert!(arms[0].node.guard.is_none());
}

#[test]
fn test_exclusive_range_pattern() {
    let expression = parse(
        r#"
        match value {
            1..10 => "Range",
            _ => "Other"
        }
        "#,
    );

    let Expression::Match { arms, .. } = expression else {
        panic!("Expected match expression");
    };

    assert!(matches!(
        &arms[0].node.pattern.node,
        MatchPattern::Range { start, end, .. }
            if matches!(&start.node, MatchPattern::Int(1))
                && matches!(&end.node, MatchPattern::Int(10))
    ));
}

#[test]
fn test_inclusive_range_pattern() {
    let expression = parse(
        r#"
        match value {
            1..=10 => "Range",
            _ => "Other"
        }
        "#,
    );

    let Expression::Match { arms, .. } = expression else {
        panic!("Expected match expression");
    };

    assert!(matches!(
        &arms[0].node.pattern.node,
        MatchPattern::Range { start, end, .. }
            if matches!(&start.node, MatchPattern::Int(1))
                && matches!(&end.node, MatchPattern::Int(10))
    ));
}

#[test]
fn test_match_guard() {
    let expression = parse(
        r#"
        match score {
            1..=100 if score >= 50 => "Pass",
            _ => "Fail"
        }
        "#,
    );

    let Expression::Match { arms, .. } = expression else {
        panic!("Expected match expression");
    };

    assert_eq!(arms.len(), 2);
    assert!(arms[0].node.guard.is_some());
    assert!(arms[1].node.guard.is_none());
}

#[test]
fn test_or_pattern_with_guard() {
    let expression = parse(
        r#"
        match value {
            1 | 2 | 3 if value > 1 => "Selected",
            _ => "Other"
        }
        "#,
    );

    let Expression::Match { arms, .. } = expression else {
        panic!("Expected match expression");
    };

    assert!(matches!(&arms[0].node.pattern.node, MatchPattern::Or(_)));

    assert!(arms[0].node.guard.is_some());
}

#[test]
fn test_float_range_pattern() {
    let expression = parse(
        r#"
        match value {
            1.5..=5.5 => "Range",
            _ => "Other"
        }
        "#,
    );

    let Expression::Match { arms, .. } = expression else {
        panic!("Expected match expression");
    };

    assert!(matches!(
        &arms[0].node.pattern.node,
        MatchPattern::Range { start, end, .. }
            if matches!(&start.node, MatchPattern::Float(value) if (*value - 1.5).abs() < f64::EPSILON)
                && matches!(&end.node, MatchPattern::Float(value) if (*value - 5.5).abs() < f64::EPSILON)
    ));
}

#[test]
fn test_logical_or_is_not_pattern_or() {
    let expression = parse(
        r#"
        match value {
            1 | 2 if value == 1 || value == 2 => "Selected",
            _ => "Other"
        }
        "#,
    );

    let Expression::Match { arms, .. } = expression else {
        panic!("Expected match expression");
    };

    assert!(arms[0].node.guard.is_some());
}
