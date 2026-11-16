// src/bytecode/errors.rs

use std::fmt;

/// Represents an error encountered while encoding or decoding AVM bytecode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BytecodeError {
    BytecodeTooShort {
        actual_length: usize,
    },

    InvalidMagic,

    UnsupportedVersion {
        found: u8,
        expected: u8,
    },

    UnexpectedEnd {
        offset: usize,
        expected: &'static str,
    },

    InvalidBoolean {
        offset: usize,
        value: u8,
    },

    InvalidUnicodeScalar {
        offset: usize,
        value: u32,
    },

    InvalidUtf8 {
        offset: usize,
    },

    UnknownOpcode {
        offset: usize,
        opcode: u8,
    },

    PositionOverflow {
        offset: usize,
    },

    InvalidOperand {
        offset: usize,
        operand: &'static str,
    },

    ValueTooLarge {
        instruction_index: usize,
        description: String,
    },
}

impl BytecodeError {
    /// Returns a bytecode offset, if the error occurred at a byte position.
    pub fn offset(&self) -> Option<usize> {
        match self {
            Self::UnexpectedEnd { offset, .. }
            | Self::InvalidBoolean { offset, .. }
            | Self::InvalidUnicodeScalar { offset, .. }
            | Self::InvalidUtf8 { offset }
            | Self::UnknownOpcode { offset, .. }
            | Self::PositionOverflow { offset }
            | Self::InvalidOperand { offset, .. } => Some(*offset),

            _ => None,
        }
    }

    /// Returns a stable error code.
    pub fn code(&self) -> &'static str {
        match self {
            Self::BytecodeTooShort { .. } => "B001",
            Self::InvalidMagic => "B002",
            Self::UnsupportedVersion { .. } => "B003",
            Self::UnexpectedEnd { .. } => "B004",
            Self::InvalidBoolean { .. } => "B005",
            Self::InvalidUnicodeScalar { .. } => "B006",
            Self::InvalidUtf8 { .. } => "B007",
            Self::UnknownOpcode { .. } => "B008",
            Self::PositionOverflow { .. } => "B009",
            Self::InvalidOperand { .. } => "B010",
            Self::ValueTooLarge { .. } => "B011",
        }
    }
}

impl fmt::Display for BytecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BytecodeTooShort { actual_length } => write!(
                f,
                "Bytecode is too short to contain a valid header ({} bytes)",
                actual_length
            ),

            Self::InvalidMagic => {
                write!(f, "Invalid AVM bytecode magic header")
            }

            Self::UnsupportedVersion { found, expected } => write!(
                f,
                "Unsupported AVM bytecode version: {} (expected {})",
                found, expected
            ),

            Self::UnexpectedEnd { offset, expected } => write!(
                f,
                "Unexpected end of bytecode at offset {} while reading {}",
                offset, expected
            ),

            Self::InvalidBoolean { offset, value } => write!(
                f,
                "Invalid boolean operand {} at bytecode offset {}",
                value, offset
            ),

            Self::InvalidUnicodeScalar { offset, value } => write!(
                f,
                "Invalid Unicode scalar value {} at bytecode offset {}",
                value, offset
            ),

            Self::InvalidUtf8 { offset } => {
                write!(f, "Invalid UTF-8 in string bytecode at offset {}", offset)
            }

            Self::UnknownOpcode { offset, opcode } => write!(
                f,
                "Unknown AVM opcode 0x{:02X} at bytecode offset {}",
                opcode, offset
            ),

            Self::PositionOverflow { offset } => {
                write!(f, "Bytecode position overflow at offset {}", offset)
            }

            Self::InvalidOperand { offset, operand } => write!(
                f,
                "Invalid {} operand at bytecode offset {}",
                operand, offset
            ),

            Self::ValueTooLarge {
                instruction_index,
                description,
            } => write!(
                f,
                "{} is too large to encode at instruction {}",
                description, instruction_index
            ),
        }
    }
}

impl std::error::Error for BytecodeError {}

pub type BytecodeResult<T> = Result<T, BytecodeError>;
