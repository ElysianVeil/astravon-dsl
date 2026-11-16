// src/semantics/errors.rs

use super::types::Type;
use crate::source::{SourceLocation, SourceSpan};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum SemanticError {
    UndeclaredVariable {
        name: String,
        span: SourceSpan,
    },

    DuplicateVariable {
        name: String,
        span: SourceSpan,
    },

    DuplicateFunction {
        name: String,
        span: SourceSpan,
    },

    TypeMismatch {
        expected: Type,
        found: Type,
        span: SourceSpan,
    },

    UnsupportedExpression {
        expression: String,
        span: SourceSpan,
    },

    UndefinedFunction {
        name: String,
        span: SourceSpan,
    },

    ArgumentCountMismatch {
        function: String,
        expected: usize,
        found: usize,
        span: SourceSpan,
    },

    InvalidReturn {
        reason: String,
        span: SourceSpan,
    },

    MissingReturn {
        function: String,
        span: SourceSpan,
    },
}

pub type SemanticResult<T> = Result<T, SemanticError>;

impl SemanticError {
    /// Returns the stable semantic error code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UndeclaredVariable { .. } => "S001",
            Self::DuplicateVariable { .. } => "S002",
            Self::DuplicateFunction { .. } => "S003",
            Self::TypeMismatch { .. } => "S004",
            Self::UnsupportedExpression { .. } => "S005",
            Self::UndefinedFunction { .. } => "S006",
            Self::ArgumentCountMismatch { .. } => "S007",
            Self::InvalidReturn { .. } => "S008",
            Self::MissingReturn { .. } => "S009",
        }
    }

    /// Returns the source span associated with this error.
    pub fn span(&self) -> SourceSpan {
        match self {
            Self::UndeclaredVariable { span, .. }
            | Self::DuplicateVariable { span, .. }
            | Self::DuplicateFunction { span, .. }
            | Self::TypeMismatch { span, .. }
            | Self::UnsupportedExpression { span, .. }
            | Self::UndefinedFunction { span, .. }
            | Self::ArgumentCountMismatch { span, .. }
            | Self::InvalidReturn { span, .. }
            | Self::MissingReturn { span, .. } => *span,
        }
    }

    /// Returns the starting source location.
    pub fn location(&self) -> SourceLocation {
        self.span().start
    }
}

impl fmt::Display for SemanticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let span = self.span();
        let location = span.start;

        match self {
            Self::UndeclaredVariable { name, .. } => {
                write!(f, "[{}] Undeclared variable '{}'", self.code(), name)?;
            }

            Self::DuplicateVariable { name, .. } => {
                write!(
                    f,
                    "[{}] Duplicate variable declaration '{}'",
                    self.code(),
                    name
                )?;
            }

            Self::DuplicateFunction { name, .. } => {
                write!(
                    f,
                    "[{}] Duplicate function declaration '{}'",
                    self.code(),
                    name
                )?;
            }

            Self::TypeMismatch {
                expected, found, ..
            } => {
                write!(
                    f,
                    "[{}] Type mismatch: expected {:?}, found {:?}",
                    self.code(),
                    expected,
                    found
                )?;
            }

            Self::UnsupportedExpression { expression, .. } => {
                write!(
                    f,
                    "[{}] Unsupported expression: {}",
                    self.code(),
                    expression
                )?;
            }

            Self::UndefinedFunction { name, .. } => {
                write!(f, "[{}] Undefined function '{}'", self.code(), name)?;
            }

            Self::ArgumentCountMismatch {
                function,
                expected,
                found,
                ..
            } => {
                write!(
                    f,
                    "[{}] Function '{}' expects {} argument(s), but received {}",
                    self.code(),
                    function,
                    expected,
                    found
                )?;
            }

            Self::InvalidReturn { reason, .. } => {
                write!(f, "[{}] Invalid return: {}", self.code(), reason)?;
            }

            Self::MissingReturn { function, .. } => {
                write!(
                    f,
                    "[{}] Function '{}' is missing a required return",
                    self.code(),
                    function
                )?;
            }
        }

        write!(f, " at {}:{}", location.line, location.column)
    }
}

impl std::error::Error for SemanticError {}
