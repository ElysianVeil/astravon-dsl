use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar;
use astravon_dsl::semantics::analyzer::Analyzer;

fn analyze_source(source: &str) -> Result<(), String> {
    let tokens = match Lexer::tokenize(source) {
        Ok(tokens) => tokens,
        Err(error) => {
            let message = format!("Lexer error: {:?}", error);
            eprintln!("\n{message}\nSOURCE:\n{source}");
            return Err(message);
        }
    };

    let program = match grammar::parse_program(tokens) {
        Ok(program) => program,
        Err(error) => {
            let message = format!("Parser error: {:?}", error);
            eprintln!("\n{message}\nSOURCE:\n{source}");
            return Err(message);
        }
    };

    match Analyzer::new().analyze_program(&program) {
        Ok(_) => Ok(()),
        Err(error) => {
            let message = format!("Semantic error: {:?}", error);
            eprintln!("\n{message}\nSOURCE:\n{source}");
            Err(message)
        }
    }
}

// --------------------------------------------------
// Generic enum payloads
// --------------------------------------------------

#[test]
fn test_generic_option_enum_with_integer_payload() {
    let source = r#"
        enum Option<T> {
            Some(T),
            None
        }

        let value: Option<Int> = Option.Some(42);

        match value {
            Some(number) => print number,
            None => print 0
        }
    "#;

    assert!(
        analyze_source(source).is_ok(),
        "Option<Int> with an integer payload should be valid"
    );
}

#[test]
fn test_generic_option_enum_rejects_wrong_payload_type() {
    let source = r#"
        enum Option<T> {
            Some(T),
            None
        }

        let value: Option<Int> = Option.Some("hello");
    "#;

    assert!(
        analyze_source(source).is_err(),
        "Option<Int> should reject a string payload"
    );
}

// --------------------------------------------------
// Nested generic type substitution
// --------------------------------------------------

#[test]
fn test_nested_generic_enum_types() {
    let source = r#"
        enum Option<T> {
            Some(T),
            None
        }

        enum Result<T, E> {
            Ok(T),
            Err(E)
        }

        let value: Result<Option<Int>, String> =
            Result.Ok(Option.Some(42));

        match value {
            Ok(Some(number)) => print number,
            Ok(None) => print 0,
            Err(message) => print message
        }
    "#;

    assert!(
        analyze_source(source).is_ok(),
        "Nested generic enum types should be valid"
    );
}

// --------------------------------------------------
// Match binding variables
// --------------------------------------------------

#[test]
fn test_match_binding_variable_is_available_in_arm() {
    let source = r#"
        enum Option<T> {
            Some(T),
            None
        }

        let value: Option<Int> = Option.Some(42);

        match value {
            Some(number) => print number,
            None => print 0
        }
    "#;

    assert!(
        analyze_source(source).is_ok(),
        "The binding variable should be available inside its match arm"
    );
}

#[test]
fn test_match_binding_variable_is_not_available_outside_arm() {
    let source = r#"
        enum Option<T> {
            Some(T),
            None
        }

        let value: Option<Int> = Option.Some(42);

        match value {
            Some(number) => print number,
            None => print 0
        }

        print number;
    "#;

    assert!(
        analyze_source(source).is_err(),
        "A match binding variable must not escape its arm scope"
    );
}

// --------------------------------------------------
// Match exhaustiveness
// --------------------------------------------------

#[test]
fn test_payload_binding_counts_as_full_variant_coverage() {
    let source = r#"
        enum Option<T> {
            Some(T),
            None
        }

        let value: Option<Int> = Option.Some(42);

        match value {
            Some(number) => print number,
            None => print 0
        }
    "#;

    assert!(
        analyze_source(source).is_ok(),
        "Some(number) and None should cover all Option variants"
    );
}

#[test]
fn test_partial_payload_pattern_is_not_exhaustive() {
    let source = r#"
        enum Option<T> {
            Some(T),
            None
        }

        let value: Option<Int> = Option.Some(42);

        match value {
            Some(10) => print 10,
            None => print 0
        }
    "#;

    assert!(
        analyze_source(source).is_err(),
        "Some(10) should not count as covering every Some payload"
    );
}

// --------------------------------------------------
// Nested payload bindings
// --------------------------------------------------

#[test]
fn test_nested_payload_binding_variables() {
    let source = r#"
        enum Option<T> {
            Some(T),
            None
        }

        enum Result<T, E> {
            Ok(T),
            Err(E)
        }

        let value: Result<Option<Int>, String> =
            Result.Ok(Option.Some(100));

        match value {
            Ok(Some(number)) => print number,
            Ok(None) => print 0,
            Err(message) => print message
        }
    "#;

    assert!(
        analyze_source(source).is_ok(),
        "Nested payload patterns should support binding variables"
    );
}
