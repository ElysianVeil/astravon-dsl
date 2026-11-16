// src/lexer/errors.rs

use crate::source::{SourceLocation, SourceSpan};
use std::fmt;

/// Represents a lexical analysis error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexerError {
    UnexpectedCharacter { character: char, span: SourceSpan },

    InvalidIntegerLiteral { literal: String, span: SourceSpan },

    InvalidFloatLiteral { literal: String, span: SourceSpan },

    FloatOutOfRange { literal: String, span: SourceSpan },

    UnterminatedString { span: SourceSpan },

    InvalidStringEscape { escape: char, span: SourceSpan },

    UnterminatedEscapeSequence { span: SourceSpan },

    InvalidCharacterLiteral { span: SourceSpan },

    InvalidCharacterEscape { escape: char, span: SourceSpan },

    InvalidCharacterLength { span: SourceSpan },

    UnterminatedInterpolation { span: SourceSpan },

    EmptyInterpolation { span: SourceSpan },

    InvalidOperator { operator: String, span: SourceSpan },
}

impl LexerError {
    /// Returns the source span where the error occurred.
    pub fn span(&self) -> SourceSpan {
        match self {
            Self::UnexpectedCharacter { span, .. }
            | Self::InvalidIntegerLiteral { span, .. }
            | Self::InvalidFloatLiteral { span, .. }
            | Self::FloatOutOfRange { span, .. }
            | Self::UnterminatedString { span }
            | Self::InvalidStringEscape { span, .. }
            | Self::UnterminatedEscapeSequence { span }
            | Self::InvalidCharacterLiteral { span }
            | Self::InvalidCharacterEscape { span, .. }
            | Self::InvalidCharacterLength { span }
            | Self::UnterminatedInterpolation { span }
            | Self::EmptyInterpolation { span }
            | Self::InvalidOperator { span, .. } => *span,
        }
    }

    /// Returns the starting source location.
    pub fn location(&self) -> SourceLocation {
        self.span().start
    }

    pub fn line(&self) -> usize {
        self.location().line
    }

    pub fn column(&self) -> usize {
        self.location().column
    }

    /// Returns a stable error code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnexpectedCharacter { .. } => "L001",
            Self::InvalidIntegerLiteral { .. } => "L002",
            Self::InvalidFloatLiteral { .. } => "L003",
            Self::FloatOutOfRange { .. } => "L004",
            Self::UnterminatedString { .. } => "L005",
            Self::InvalidStringEscape { .. } => "L006",
            Self::UnterminatedEscapeSequence { .. } => "L007",
            Self::InvalidCharacterLiteral { .. } => "L008",
            Self::InvalidCharacterEscape { .. } => "L009",
            Self::InvalidCharacterLength { .. } => "L010",
            Self::UnterminatedInterpolation { .. } => "L011",
            Self::EmptyInterpolation { .. } => "L012",
            Self::InvalidOperator { .. } => "L013",
        }
    }
}

impl fmt::Display for LexerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let location = self.location();

        match self {
            Self::UnexpectedCharacter { character, .. } => write!(
                f,
                "Unexpected character '{}' at line {}, column {}",
                character, location.line, location.column
            ),

            Self::InvalidIntegerLiteral { literal, .. } => write!(
                f,
                "Integer literal out of range '{}' at line {}, column {}",
                literal, location.line, location.column
            ),

            Self::InvalidFloatLiteral { literal, .. } => write!(
                f,
                "Invalid floating-point literal '{}' at line {}, column {}",
                literal, location.line, location.column
            ),

            Self::FloatOutOfRange { literal, .. } => write!(
                f,
                "Floating-point literal out of range '{}' at line {}, column {}",
                literal, location.line, location.column
            ),

            Self::UnterminatedString { .. } => write!(
                f,
                "Unterminated string literal at line {}, column {}",
                location.line, location.column
            ),

            Self::InvalidStringEscape { escape, .. } => write!(
                f,
                "Invalid string escape '\\{}' at line {}, column {}",
                escape, location.line, location.column
            ),

            Self::UnterminatedEscapeSequence { .. } => write!(
                f,
                "Unterminated escape sequence at line {}, column {}",
                location.line, location.column
            ),

            Self::InvalidCharacterLiteral { .. } => write!(
                f,
                "Invalid character literal at line {}, column {}",
                location.line, location.column
            ),

            Self::InvalidCharacterEscape { escape, .. } => write!(
                f,
                "Invalid character escape '\\{}' at line {}, column {}",
                escape, location.line, location.column
            ),

            Self::InvalidCharacterLength { .. } => write!(
                f,
                "Character literal must contain exactly one Unicode scalar value at line {}, column {}",
                location.line, location.column
            ),

            Self::UnterminatedInterpolation { .. } => write!(
                f,
                "Unterminated interpolation at line {}, column {}",
                location.line, location.column
            ),

            Self::EmptyInterpolation { .. } => write!(
                f,
                "Empty interpolation at line {}, column {}",
                location.line, location.column
            ),

            Self::InvalidOperator { operator, .. } => write!(
                f,
                "Invalid operator '{}' at line {}, column {}",
                operator, location.line, location.column
            ),
        }
    }
}

impl std::error::Error for LexerError {}
