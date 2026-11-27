use astravon_dsl::lexer::tokenizer::{Lexer, TokenKind};

#[test]
fn test_module_keywords() {
    let tokens = Lexer::tokenize("module import pub as").unwrap();

    assert_eq!(tokens[0].kind, TokenKind::Module);
    assert_eq!(tokens[1].kind, TokenKind::Import);
    assert_eq!(tokens[2].kind, TokenKind::Pub);
    assert_eq!(tokens[3].kind, TokenKind::As);
}

#[test]
fn test_module_identifiers_remain_identifiers() {
    let tokens = Lexer::tokenize("mathematics calculate add").unwrap();

    assert_eq!(
        tokens[0].kind,
        TokenKind::Identifier("mathematics".to_string())
    );

    assert_eq!(
        tokens[1].kind,
        TokenKind::Identifier("calculate".to_string())
    );

    assert_eq!(tokens[2].kind, TokenKind::Identifier("add".to_string()));
}

#[test]
fn test_module_declaration_tokenization() {
    let tokens = Lexer::tokenize("module mathematics;").unwrap();

    assert_eq!(tokens[0].kind, TokenKind::Module);

    assert_eq!(
        tokens[1].kind,
        TokenKind::Identifier("mathematics".to_string())
    );

    assert_eq!(tokens[2].kind, TokenKind::Symbol(';'));
}
