use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar::parse_program;
use astravon_dsl::semantics::analyzer::Analyzer;

fn analyze_source(source: &str) -> Result<(), String> {
    let tokens = Lexer::tokenize(source).map_err(|error| error.to_string())?;

    let program = parse_program(tokens).map_err(|error| format!("{:?}", error))?;

    let mut analyzer = Analyzer::new();

    analyzer
        .analyze_program(&program)
        .map_err(|error| format!("{:?}", error))
}

#[test]
fn test_heterogeneous_tuple_inference() {
    assert!(
        analyze_source(
            r#"
        let person = ("Ada", 36, true);
        print person.0;
        print person.1;
        print person.2;
        "#
        )
        .is_ok()
    );
}

#[test]
fn test_nested_tuple_inference() {
    assert!(
        analyze_source(
            r#"
        let employee = ("Ada", (36, "Engineer"));
        print employee.1.0;
        "#
        )
        .is_ok()
    );
}

#[test]
fn test_empty_tuple() {
    assert!(
        analyze_source(
            r#"
        let empty = ();
        "#
        )
        .is_ok()
    );
}

#[test]
fn test_tuple_annotation() {
    assert!(
        analyze_source(
            r#"
        let person: (String, Int, Bool) = ("Ada", 36, true);
        "#
        )
        .is_ok()
    );
}

#[test]
fn test_nested_tuple_annotation() {
    let result = analyze_source(
        r#"
        let employee: (String, (Int, String)) =
            ("Ada", (36, "Engineer"));
        "#,
    );

    assert!(result.is_ok(), "Semantic analysis failed: {result:?}");
}

#[test]
fn test_tuple_index_out_of_bounds() {
    assert!(
        analyze_source(
            r#"
        let person = ("Ada", 36, true);
        print person.3;
        "#
        )
        .is_err()
    );
}

#[test]
fn test_tuple_index_rejects_non_tuple() {
    assert!(
        analyze_source(
            r#"
        let age = 36;
        print age.0;
        "#
        )
        .is_err()
    );
}

#[test]
fn test_tuple_assignment_type_mismatch() {
    assert!(
        analyze_source(
            r#"
        let person: (String, Int) = ("Ada", 36);
        person = (36, "Ada");
        "#
        )
        .is_err()
    );
}

#[test]
fn test_tuple_assignment_length_mismatch() {
    assert!(
        analyze_source(
            r#"
        let person: (String, Int) = ("Ada", 36);
        person = ("Ada", 36, true);
        "#
        )
        .is_err()
    );
}

#[test]
fn test_tuple_rejects_void_element() {
    assert!(
        analyze_source(
            r#"
        fn greet() {
            print "Hello";
        }

        let person = ("Ada", greet());
        "#
        )
        .is_err()
    );
}
