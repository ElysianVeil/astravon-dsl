use astravon_dsl::lexer::tokenizer;
use astravon_dsl::parser::parse;
use astravon_dsl::semantics::analyzer;

fn assert_semantic_error(source: &str) {
    let tokens = tokenizer::Lexer::tokenize(source).expect("Tokenization should succeed");
    let program = parse(tokens).expect("Parsing should succeed");
    let mut analyzer = analyzer::Analyzer::new();

    let result = analyzer.analyze_program(&program);

    assert!(
        result.is_err(),
        "Expected semantic analysis to fail, but it succeeded:\n{}",
        source
    );
}

#[test]
fn test_push_rejects_wrong_element_type() {
    assert_semantic_error(
        r#"
        let numbers: [Int] = [1, 2, 3];
        push(numbers, "hello");
        "#,
    );
}

#[test]
fn test_push_rejects_wrong_argument_count() {
    assert_semantic_error(
        r#"
        let numbers: [Int] = [1, 2, 3];
        push(numbers);
        "#,
    );
}

#[test]
fn test_push_rejects_extra_arguments() {
    assert_semantic_error(
        r#"
        let numbers: [Int] = [1, 2, 3];
        push(numbers, 4, 5);
        "#,
    );
}

#[test]
fn test_push_rejects_non_array() {
    assert_semantic_error(
        r#"
        let number: Int = 10;
        push(number, 20);
        "#,
    );
}

#[test]
fn test_push_rejects_array_literal_as_target() {
    assert_semantic_error(
        r#"
        push([1, 2, 3], 4);
        "#,
    );
}

#[test]
fn test_push_rejects_undeclared_variable() {
    assert_semantic_error(
        r#"
        push(numbers, 4);
        "#,
    );
}

#[test]
fn test_pop_rejects_wrong_argument_count() {
    assert_semantic_error(
        r#"
        let numbers: [Int] = [1, 2, 3];
        pop(numbers, 10);
        "#,
    );
}

#[test]
fn test_pop_rejects_missing_argument() {
    assert_semantic_error(
        r#"
        pop();
        "#,
    );
}

#[test]
fn test_pop_rejects_non_array() {
    assert_semantic_error(
        r#"
        let number: Int = 10;
        pop(number);
        "#,
    );
}

#[test]
fn test_pop_rejects_array_literal_as_target() {
    assert_semantic_error(
        r#"
        pop([1, 2, 3]);
        "#,
    );
}

#[test]
fn test_pop_rejects_undeclared_variable() {
    assert_semantic_error(
        r#"
        pop(numbers);
        "#,
    );
}

#[test]
fn test_contains_rejects_wrong_element_type() {
    assert_semantic_error(
        r#"
        let numbers: [Int] = [1, 2, 3];
        contains(numbers, "hello");
        "#,
    );
}

#[test]
fn test_contains_rejects_wrong_argument_count() {
    assert_semantic_error(
        r#"
        let numbers: [Int] = [1, 2, 3];
        contains(numbers);
        "#,
    );
}

#[test]
fn test_contains_rejects_extra_arguments() {
    assert_semantic_error(
        r#"
        let numbers: [Int] = [1, 2, 3];
        contains(numbers, 2, 3);
        "#,
    );
}

#[test]
fn test_contains_rejects_non_array() {
    assert_semantic_error(
        r#"
        let number: Int = 10;
        contains(number, 10);
        "#,
    );
}

#[test]
fn test_contains_rejects_undeclared_variable() {
    assert_semantic_error(
        r#"
        contains(numbers, 10);
        "#,
    );
}
