use astravon_dsl::ast::nodes::{
    Expression, Parameter, Program, SourceLocation, SourceSpan, Spanned, Statement, TypeAnnotation,
    Visibility,
};
use astravon_dsl::semantics::analyzer::{Analyzer, SemanticError};

fn test_span() -> SourceSpan {
    SourceSpan::point(SourceLocation::new(1, 1))
}

fn spanned<T>(node: T) -> Spanned<T> {
    Spanned::new(node, test_span())
}

fn parameter(name: &str, ty: TypeAnnotation) -> Parameter {
    Parameter {
        name: name.to_string(),
        type_annotation: spanned(ty),
    }
}

fn expression(node: Expression) -> Spanned<Expression> {
    spanned(node)
}

fn statement(node: Statement) -> Spanned<Statement> {
    spanned(node)
}

fn return_int(value: i64) -> Spanned<Statement> {
    statement(Statement::Return(Some(expression(
        Expression::IntegerLiteral(value),
    ))))
}

fn condition() -> Spanned<Expression> {
    expression(Expression::Identifier("value".to_string()))
}

fn function(body: Vec<Spanned<Statement>>) -> Spanned<Statement> {
    statement(Statement::Function {
        name: "calculate".to_string(),
        parameters: vec![spanned(parameter("value", TypeAnnotation::Bool))],
        return_type: Some(spanned(TypeAnnotation::Int)),
        body,
        visibility: Visibility::Private,
    })
}

fn analyze_function_body(body: Vec<Spanned<Statement>>) -> Result<(), SemanticError> {
    let program = Program {
        module: None,
        imports: Vec::new(),
        statements: vec![function(body)],
    };

    Analyzer::new().analyze_program(&program)
}

#[test]
fn test_direct_return_is_accepted() {
    let result = analyze_function_body(vec![return_int(10)]);

    assert!(result.is_ok());
}

#[test]
fn test_if_else_both_return_is_accepted() {
    let if_statement = statement(Statement::If {
        condition: condition(),
        then_branch: vec![return_int(10)],
        else_branch: Some(vec![return_int(20)]),
    });

    assert!(analyze_function_body(vec![if_statement]).is_ok());
}

#[test]
fn test_if_without_else_is_rejected() {
    let if_statement = statement(Statement::If {
        condition: condition(),
        then_branch: vec![return_int(10)],
        else_branch: None,
    });

    let result = analyze_function_body(vec![if_statement]);

    assert!(matches!(result, Err(SemanticError::MissingReturn { .. })));
}

#[test]
fn test_if_else_missing_return_in_one_branch_is_rejected() {
    let if_statement = statement(Statement::If {
        condition: condition(),
        then_branch: vec![return_int(10)],
        else_branch: Some(vec![statement(Statement::Print(expression(
            Expression::IntegerLiteral(20),
        )))]),
    });

    let result = analyze_function_body(vec![if_statement]);

    assert!(matches!(result, Err(SemanticError::MissingReturn { .. })));
}

#[test]
fn test_else_if_chain_with_all_returns_is_accepted() {
    let nested_if = statement(Statement::If {
        condition: condition(),
        then_branch: vec![return_int(20)],
        else_branch: Some(vec![return_int(30)]),
    });

    let outer_if = statement(Statement::If {
        condition: condition(),
        then_branch: vec![return_int(10)],
        else_branch: Some(vec![nested_if]),
    });

    assert!(analyze_function_body(vec![outer_if]).is_ok());
}

#[test]
fn test_nested_conditional_missing_return_is_rejected() {
    let nested_if = statement(Statement::If {
        condition: condition(),
        then_branch: vec![return_int(20)],
        else_branch: None,
    });

    let outer_if = statement(Statement::If {
        condition: condition(),
        then_branch: vec![nested_if],
        else_branch: Some(vec![return_int(30)]),
    });

    let result = analyze_function_body(vec![outer_if]);

    assert!(matches!(result, Err(SemanticError::MissingReturn { .. })));
}

#[test]
fn test_conditional_return_followed_by_final_return_is_accepted() {
    let if_statement = statement(Statement::If {
        condition: condition(),
        then_branch: vec![return_int(10)],
        else_branch: None,
    });

    assert!(analyze_function_body(vec![if_statement, return_int(20),]).is_ok());
}

#[test]
fn test_void_function_does_not_require_return() {
    let display_function = statement(Statement::Function {
        name: "display".to_string(),
        parameters: vec![],
        return_type: None,
        body: vec![statement(Statement::Print(expression(
            Expression::StringLiteral("Hello Astravon".to_string()),
        )))],
        visibility: Visibility::Private,
    });

    let program = Program {
        module: None,
        imports: Vec::new(),
        statements: vec![display_function],
    };

    let result = Analyzer::new().analyze_program(&program);

    assert!(result.is_ok());
}
