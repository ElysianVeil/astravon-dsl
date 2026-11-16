use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar::parse_program;
use astravon_dsl::semantics::analyzer::Analyzer;

fn analyze(source: &str) -> Result<(), String> {
    let tokens = Lexer::tokenize(source).map_err(|e| format!("{:?}", e))?;
    let program = parse_program(tokens).map_err(|e| format!("{:?}", e))?;

    Analyzer::new()
        .analyze_program(&program)
        .map_err(|e| format!("{:?}", e))
}

#[test]
fn test_integer_set() {
    assert!(analyze("let numbers = {1, 2, 3, 3};").is_ok());
}

#[test]
fn test_string_set() {
    assert!(analyze(r#"let names = {"Ada", "Grace"};"#).is_ok());
}

#[test]
fn test_typed_empty_set() {
    assert!(analyze("let numbers: Set<Int> = {};").is_ok());
}

#[test]
fn test_untyped_empty_set_rejected() {
    assert!(analyze("let numbers = {};").is_err());
}

#[test]
fn test_mixed_set_types_rejected() {
    assert!(analyze("let numbers = {1, \"two\"};").is_err());
}

#[test]
fn test_float_set_rejected() {
    assert!(analyze("let numbers = {1.5, 2.5};").is_err());
}

#[test]
fn test_map_still_works() {
    assert!(analyze(r#"let ages = {"Ada": 36, "Grace": 85};"#).is_ok());
}

#[test]
fn test_invalid_set_annotation_rejected() {
    assert!(analyze("let values: Set<Float> = {};").is_err());
}

#[test]
fn test_set_membership() {
    assert!(analyze("let numbers: Set<Int> = {1, 2, 3}; print contains(numbers, 2);").is_ok());
}

#[test]
fn test_set_insertion() {
    assert!(analyze("let numbers: Set<Int> = {1, 2}; insert(numbers, 3);").is_ok());
}

#[test]
fn test_set_removal() {
    assert!(analyze("let numbers: Set<Int> = {1, 2}; remove(numbers, 2);").is_ok());
}

#[test]
fn test_set_union() {
    assert!(
        analyze("let a: Set<Int> = {1, 2}; let b: Set<Int> = {2, 3}; let c = union(a, b);").is_ok()
    );
}

#[test]
fn test_set_intersection() {
    assert!(
        analyze("let a: Set<Int> = {1, 2}; let b: Set<Int> = {2, 3}; let c = intersection(a, b);")
            .is_ok()
    );
}

#[test]
fn test_set_difference() {
    assert!(
        analyze("let a: Set<Int> = {1, 2}; let b: Set<Int> = {2, 3}; let c = difference(a, b);")
            .is_ok()
    );
}

#[test]
fn test_set_equality() {
    assert!(analyze("let a: Set<Int> = {1, 2}; let b: Set<Int> = {2, 1}; print a == b;").is_ok());
}

#[test]
fn test_set_membership_type_mismatch() {
    assert!(analyze("let numbers: Set<Int> = {1, 2}; print contains(numbers, \"two\");").is_err());
}

#[test]
fn test_set_insertion_type_mismatch() {
    assert!(analyze("let numbers: Set<Int> = {1, 2}; insert(numbers, \"three\");").is_err());
}

#[test]
fn test_set_operations_type_mismatch() {
    assert!(
        analyze("let a: Set<Int> = {1, 2}; let b: Set<String> = {\"one\"}; let c = union(a, b);")
            .is_err()
    );
}
