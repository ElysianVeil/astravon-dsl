// src/parser/errors.rs

use crate::source::{SourceLocation, SourceSpan};
use std::fmt;

// Re-export the shared location type for compatibility with existing imports.
pub use crate::source::SourceLocation as ParserSourceLocation;

/// Represents an error encountered while parsing AstravonDSL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParserError {
    // Transitional variants retained for compatibility.
    UnexpectedToken(String),
    EndOfInput,

    // General syntax errors.
    UnexpectedTokenAt {
        found: String,
        expected: Option<String>,
        context: Option<String>,
        span: SourceSpan,
    },

    UnexpectedEof {
        expected: Option<String>,
        context: Option<String>,
        span: SourceSpan,
    },

    // Declaration errors.
    DuplicateGenericTypeParameter {
        name: String,
        span: SourceSpan,
    },
    EmptyGenericParameterList {
        span: SourceSpan,
    },
    EmptyEnumDeclaration {
        span: SourceSpan,
    },

    // Expression and assignment errors.
    InvalidAssignmentTarget {
        span: SourceSpan,
    },
    InvalidStandaloneExpression {
        span: SourceSpan,
    },
    InvalidCallTarget {
        span: SourceSpan,
    },
    InvalidTupleIndex {
        span: SourceSpan,
    },

    // Type annotation errors.
    InvalidTypeAnnotation {
        found: String,
        span: SourceSpan,
    },

    // Match expression errors.
    InvalidMatchPattern {
        found: String,
        span: SourceSpan,
    },
    InvalidRangePattern {
        reason: String,
        span: SourceSpan,
    },
    EmptyMatchExpression {
        span: SourceSpan,
    },

    // Interpolation errors.
    InvalidInterpolationExpression {
        source: String,
        message: String,
        span: SourceSpan,
    },
}

impl ParserError {
    /// Returns the stable parser error code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnexpectedToken(_) | Self::UnexpectedTokenAt { .. } => "P001",
            Self::EndOfInput | Self::UnexpectedEof { .. } => "P002",
            Self::DuplicateGenericTypeParameter { .. } => "P003",
            Self::EmptyGenericParameterList { .. } => "P004",
            Self::EmptyEnumDeclaration { .. } => "P005",
            Self::InvalidAssignmentTarget { .. } => "P006",
            Self::InvalidStandaloneExpression { .. } => "P007",
            Self::InvalidCallTarget { .. } => "P008",
            Self::InvalidTupleIndex { .. } => "P009",
            Self::InvalidTypeAnnotation { .. } => "P010",
            Self::InvalidMatchPattern { .. } => "P011",
            Self::InvalidRangePattern { .. } => "P012",
            Self::EmptyMatchExpression { .. } => "P013",
            Self::InvalidInterpolationExpression { .. } => "P014",
        }
    }

    /// Returns the complete source span when available.
    pub fn span(&self) -> Option<SourceSpan> {
        match self {
            Self::UnexpectedToken(_) | Self::EndOfInput => None,

            Self::UnexpectedTokenAt { span, .. }
            | Self::UnexpectedEof { span, .. }
            | Self::DuplicateGenericTypeParameter { span, .. }
            | Self::EmptyGenericParameterList { span }
            | Self::EmptyEnumDeclaration { span }
            | Self::InvalidAssignmentTarget { span }
            | Self::InvalidStandaloneExpression { span }
            | Self::InvalidCallTarget { span }
            | Self::InvalidTupleIndex { span }
            | Self::InvalidTypeAnnotation { span, .. }
            | Self::InvalidMatchPattern { span, .. }
            | Self::InvalidRangePattern { span, .. }
            | Self::EmptyMatchExpression { span }
            | Self::InvalidInterpolationExpression { span, .. } => Some(*span),
        }
    }

    /// Returns the start location when available.
    ///
    /// Retained for callers that only need a line and column.
    pub fn location(&self) -> Option<SourceLocation> {
        self.span().map(|span| span.start)
    }
}

impl fmt::Display for ParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedToken(message) => {
                write!(f, "Unexpected token: {}", message)
            }
            Self::EndOfInput => {
                write!(f, "Unexpected end of input")
            }
            Self::UnexpectedTokenAt {
                found,
                expected,
                context,
                span,
            } => {
                write!(
                    f,
                    "Unexpected token '{}' at {}:{}",
                    found, span.start.line, span.start.column
                )?;

                if let Some(expected) = expected {
                    write!(f, ". Expected {}", expected)?;
                }

                if let Some(context) = context {
                    write!(f, " ({})", context)?;
                }

                Ok(())
            }
            Self::UnexpectedEof {
                expected,
                context,
                span,
            } => {
                write!(
                    f,
                    "Unexpected end of input at {}:{}",
                    span.start.line, span.start.column
                )?;

                if let Some(expected) = expected {
                    write!(f, ". Expected {}", expected)?;
                }

                if let Some(context) = context {
                    write!(f, " ({})", context)?;
                }

                Ok(())
            }
            Self::DuplicateGenericTypeParameter { name, span } => {
                write!(
                    f,
                    "Duplicate generic type parameter '{}' at {}:{}",
                    name, span.start.line, span.start.column
                )
            }
            Self::EmptyGenericParameterList { span } => {
                write!(
                    f,
                    "Generic declaration requires at least one type parameter at {}:{}",
                    span.start.line, span.start.column
                )
            }
            Self::EmptyEnumDeclaration { span } => {
                write!(
                    f,
                    "Enum declaration requires at least one variant at {}:{}",
                    span.start.line, span.start.column
                )
            }
            Self::InvalidAssignmentTarget { span } => {
                write!(
                    f,
                    "Invalid assignment target at {}:{}",
                    span.start.line, span.start.column
                )
            }
            Self::InvalidStandaloneExpression { span } => {
                write!(
                    f,
                    "Only function calls are allowed as standalone expressions at {}:{}",
                    span.start.line, span.start.column
                )
            }
            Self::InvalidCallTarget { span } => {
                write!(
                    f,
                    "Only named functions and qualified constructors can be called at {}:{}",
                    span.start.line, span.start.column
                )
            }
            Self::InvalidTupleIndex { span } => {
                write!(
                    f,
                    "Tuple index must be a non-negative integer at {}:{}",
                    span.start.line, span.start.column
                )
            }
            Self::InvalidTypeAnnotation { found, span } => {
                write!(
                    f,
                    "Invalid type annotation '{}': {}:{}",
                    found, span.start.line, span.start.column
                )
            }
            Self::InvalidMatchPattern { found, span } => {
                write!(
                    f,
                    "Invalid match pattern '{}': {}:{}",
                    found, span.start.line, span.start.column
                )
            }
            Self::InvalidRangePattern { reason, span } => {
                write!(
                    f,
                    "Invalid range pattern: {} at {}:{}",
                    reason, span.start.line, span.start.column
                )
            }
            Self::EmptyMatchExpression { span } => {
                write!(
                    f,
                    "Match expression requires at least one arm at {}:{}",
                    span.start.line, span.start.column
                )
            }
            Self::InvalidInterpolationExpression {
                source,
                message,
                span,
            } => {
                write!(
                    f,
                    "Invalid interpolation expression '{}' at {}:{}: {}",
                    source, span.start.line, span.start.column, message
                )
            }
        }
    }
}

impl std::error::Error for ParserError {}
