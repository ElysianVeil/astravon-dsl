// src/codegen/errors.rs

use crate::source::{SourceLocation, SourceSpan};
use std::fmt;

/// Represents an error produced during code generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvmCompileError {
    UndefinedFunction {
        name: String,
        span: SourceSpan,
    },

    DuplicateFunction {
        name: String,
        span: SourceSpan,
    },

    AmbiguousEnumVariant {
        variant: String,
        span: SourceSpan,
    },

    UnknownEnumVariant {
        variant: String,
        span: SourceSpan,
    },

    UnknownEnum {
        name: String,
        span: SourceSpan,
    },

    UnsupportedConstruct {
        construct: String,
        span: SourceSpan,
    },

    InvalidAssignmentTarget {
        span: SourceSpan,
    },

    InvalidFunctionArgument {
        function: String,
        argument_index: usize,
        expected: String,
        span: SourceSpan,
    },

    InvalidFunctionArguments {
        function: String,
        expected: String,
        actual: usize,
        span: SourceSpan,
    },

    InvalidControlFlow {
        statement: String,
        span: SourceSpan,
    },

    InvalidMatchPattern {
        message: String,
        span: SourceSpan,
    },

    InternalCompilerError {
        message: String,
        span: SourceSpan,
    },
}

impl AvmCompileError {
    /// Returns the source span where the error occurred.
    pub fn span(&self) -> SourceSpan {
        match self {
            Self::UndefinedFunction { span, .. }
            | Self::DuplicateFunction { span, .. }
            | Self::AmbiguousEnumVariant { span, .. }
            | Self::UnknownEnumVariant { span, .. }
            | Self::UnknownEnum { span, .. }
            | Self::UnsupportedConstruct { span, .. }
            | Self::InvalidAssignmentTarget { span }
            | Self::InvalidFunctionArgument { span, .. }
            | Self::InvalidFunctionArguments { span, .. }
            | Self::InvalidControlFlow { span, .. }
            | Self::InvalidMatchPattern { span, .. }
            | Self::InternalCompilerError { span, .. } => *span,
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
            Self::UndefinedFunction { .. } => "C001",
            Self::DuplicateFunction { .. } => "C002",
            Self::AmbiguousEnumVariant { .. } => "C003",
            Self::UnknownEnumVariant { .. } => "C004",
            Self::UnknownEnum { .. } => "C005",
            Self::UnsupportedConstruct { .. } => "C006",
            Self::InvalidAssignmentTarget { .. } => "C007",
            Self::InvalidFunctionArguments { .. } => "C008",
            Self::InvalidControlFlow { .. } => "C009",
            Self::InvalidMatchPattern { .. } => "C010",
            Self::InternalCompilerError { .. } => "C011",
            Self::InvalidFunctionArgument { .. } => "C012",
        }
    }
}

impl fmt::Display for AvmCompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let location = self.location();

        match self {
            Self::UndefinedFunction { name, .. } => write!(
                f,
                "Undefined function '{}' at line {}, column {}",
                name, location.line, location.column
            ),

            Self::DuplicateFunction { name, .. } => write!(
                f,
                "Duplicate function definition '{}' at line {}, column {}",
                name, location.line, location.column
            ),

            Self::AmbiguousEnumVariant { variant, .. } => write!(
                f,
                "Ambiguous enum variant '{}': qualify it with its enum name at line {}, column {}",
                variant, location.line, location.column
            ),

            Self::UnknownEnumVariant { variant, .. } => write!(
                f,
                "Unknown enum variant '{}' at line {}, column {}",
                variant, location.line, location.column
            ),

            Self::UnknownEnum { name, .. } => write!(
                f,
                "Unknown enum '{}' at line {}, column {}",
                name, location.line, location.column
            ),

            Self::UnsupportedConstruct { construct, .. } => write!(
                f,
                "Unsupported construct '{}' during code generation at line {}, column {}",
                construct, location.line, location.column
            ),

            Self::InvalidAssignmentTarget { .. } => write!(
                f,
                "Invalid assignment target at line {}, column {}",
                location.line, location.column
            ),

            Self::InvalidFunctionArgument {
                function,
                argument_index,
                expected,
                ..
            } => write!(
                f,
                "Invalid argument {} for function '{}': expected {} at line {}, column {}",
                argument_index + 1,
                function,
                expected,
                location.line,
                location.column
            ),

            Self::InvalidFunctionArguments {
                function,
                expected,
                actual,
                ..
            } => write!(
                f,
                "Invalid arguments for function '{}': expected {}, received {} at line {}, column {}",
                function, expected, actual, location.line, location.column
            ),

            Self::InvalidControlFlow { statement, .. } => write!(
                f,
                "Invalid control-flow statement '{}' at line {}, column {}",
                statement, location.line, location.column
            ),

            Self::InvalidMatchPattern { message, .. } => write!(
                f,
                "{} at line {}, column {}",
                message, location.line, location.column
            ),

            Self::InternalCompilerError { message, .. } => write!(
                f,
                "Internal compiler error: {} at line {}, column {}",
                message, location.line, location.column
            ),
        }
    }
}

impl std::error::Error for AvmCompileError {}

pub type CompileResult<T> = Result<T, AvmCompileError>;
