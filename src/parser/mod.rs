// src/parser/mod.rs

pub mod errors;
pub mod grammar;

pub use crate::source::SourceLocation;
pub use errors::ParserError;

use crate::lexer::tokenizer::Token;

pub type ParseResult<T> = Result<T, ParserError>;

/// Parse a complete AstravonDSL program.
pub fn parse(tokens: Vec<Token>) -> ParseResult<crate::ast::nodes::Program> {
    grammar::parse_program(tokens)
}
