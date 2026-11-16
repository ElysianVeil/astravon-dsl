use astravon_dsl::lexer::{Lexer, LexerError};

#[test]
fn test_unexpected_character() {
    let error = Lexer::tokenize("@").unwrap_err();

    match error {
        LexerError::UnexpectedCharacter { character, span } => {
            assert_eq!(character, '@');
            assert_eq!(span.start.line, 1);
            assert_eq!(span.start.column, 1);
        }
        other => panic!("Expected UnexpectedCharacter, found {:?}", other),
    }
}

#[test]
fn test_invalid_integer_literal() {
    let error = Lexer::tokenize("999999999999999999999999999999").unwrap_err();

    assert!(matches!(error, LexerError::InvalidIntegerLiteral { .. }));
}

#[test]
fn test_unterminated_string() {
    let error = Lexer::tokenize("\"Hello").unwrap_err();

    assert!(matches!(error, LexerError::UnterminatedString { .. }));
}

#[test]
fn test_invalid_string_escape() {
    let error = Lexer::tokenize("\"Hello\\q\"").unwrap_err();

    assert!(matches!(error, LexerError::InvalidStringEscape { .. }));
}

#[test]
fn test_unterminated_interpolation() {
    let error = Lexer::tokenize("\"Hello {name\"").unwrap_err();

    assert!(matches!(
        error,
        LexerError::UnterminatedInterpolation { .. }
    ));
}

#[test]
fn test_empty_interpolation() {
    let error = Lexer::tokenize("\"Hello {}\"").unwrap_err();

    assert!(matches!(error, LexerError::EmptyInterpolation { .. }));
}

#[test]
fn test_invalid_character_escape() {
    let error = Lexer::tokenize("'\\q'").unwrap_err();

    assert!(matches!(error, LexerError::InvalidCharacterEscape { .. }));
}

#[test]
fn test_invalid_character_length() {
    let error = Lexer::tokenize("'ab'").unwrap_err();

    assert!(matches!(error, LexerError::InvalidCharacterLength { .. }));
}

#[test]
fn test_invalid_operator() {
    let error = Lexer::tokenize("&").unwrap_err();

    assert!(matches!(error, LexerError::InvalidOperator { .. }));
}

#[test]
fn test_error_code_and_location() {
    let error = Lexer::tokenize("@").unwrap_err();

    assert_eq!(error.code(), "L001");
    assert_eq!(error.line(), 1);
    assert_eq!(error.column(), 1);
}
