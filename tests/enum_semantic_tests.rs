use astravon_dsl::lexer::tokenizer::Lexer;
use astravon_dsl::parser::grammar::parse_program;
use astravon_dsl::semantics::analyzer::Analyzer;

fn analyze(source: &str) -> Result<(), String> {
    let tokens = Lexer::tokenize(source).map_err(|error| format!("{:?}", error))?;

    let program = parse_program(tokens).map_err(|error| format!("{:?}", error))?;

    Analyzer::new()
        .analyze_program(&program)
        .map_err(|error| format!("{:?}", error))
}

#[test]
fn test_enum_declaration() {
    let source = r#"
        enum Direction {
            North,
            South,
            East,
            West
        }
    "#;

    assert!(analyze(source).is_ok());
}

#[test]
fn test_enum_variable() {
    let source = r#"
        enum Direction {
            North,
            South
        }

        let direction: Direction = Direction.North;
    "#;

    assert!(analyze(source).is_ok());
}

#[test]
fn test_invalid_enum_variant() {
    let source = r#"
        enum Direction {
            North,
            South
        }

        let direction: Direction = Direction.Up;
    "#;

    assert!(analyze(source).is_err());
}

#[test]
fn test_enum_match_exhaustive() {
    let source = r#"
        enum Status {
            Pending,
            Active,
            Completed
        }

        let status: Status = Status.Active;

        let message = match status {
            Status.Pending => "Pending",
            Status.Active => "Active",
            Status.Completed => "Completed"
        };
    "#;

    assert!(analyze(source).is_ok());
}

#[test]
fn test_enum_match_non_exhaustive() {
    let source = r#"
        enum Status {
            Pending,
            Active,
            Completed
        }

        let status: Status = Status.Active;

        let message = match status {
            Status.Pending => "Pending",
            Status.Active => "Active"
        };
    "#;

    assert!(analyze(source).is_err());
}

#[test]
fn test_enum_match_wildcard() {
    let source = r#"
        enum Status {
            Pending,
            Active,
            Completed
        }

        let status: Status = Status.Active;

        let message = match status {
            Status.Pending => "Pending",
            _ => "Other"
        };
    "#;

    assert!(analyze(source).is_ok());
}

#[test]
fn test_duplicate_enum_variant() {
    let source = r#"
        enum Direction {
            North,
            South,
            North
        }
    "#;

    assert!(analyze(source).is_err());
}
