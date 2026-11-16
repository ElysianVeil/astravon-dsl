use std::error::Error;
use std::fmt;

pub type RuntimeResult<T> = Result<T, RuntimeError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuntimeErrorKind {
    InstructionLimitExceeded,
    StackUnderflow,
    InvalidEnumValue,
    TypeMismatch,
    InvalidOperand,
    ArithmeticOverflow,
    DivisionByZero,
    ModuloByZero,
    NonFiniteFloat,
    UndefinedVariable,
    DuplicateVariable,
    ScopeError,
    InvalidJumpTarget,
    InvalidCallTarget,
    CallDepthExceeded,
    ReturnOutsideFunction,
    MissingReturnValue,
    InvalidIndex,
    IndexOutOfBounds,
    MissingMapKey,
    InvalidMapKey,
    InvalidCollectionOperation,
    DuplicateStructField,
    MissingStructField,
    InvalidControlFlow,
    IncompatibleValues,
    InvalidRuntimeState,
}

impl RuntimeErrorKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::InstructionLimitExceeded => "R001",
            Self::StackUnderflow => "R002",
            Self::InvalidEnumValue => "R003",
            Self::TypeMismatch => "R004",
            Self::InvalidOperand => "R005",
            Self::ArithmeticOverflow => "R006",
            Self::DivisionByZero => "R007",
            Self::ModuloByZero => "R008",
            Self::NonFiniteFloat => "R009",
            Self::UndefinedVariable => "R010",
            Self::DuplicateVariable => "R011",
            Self::ScopeError => "R012",
            Self::InvalidJumpTarget => "R013",
            Self::InvalidCallTarget => "R014",
            Self::CallDepthExceeded => "R015",
            Self::ReturnOutsideFunction => "R016",
            Self::MissingReturnValue => "R017",
            Self::InvalidIndex => "R018",
            Self::IndexOutOfBounds => "R019",
            Self::MissingMapKey => "R020",
            Self::InvalidMapKey => "R021",
            Self::InvalidCollectionOperation => "R022",
            Self::DuplicateStructField => "R023",
            Self::MissingStructField => "R024",
            Self::InvalidControlFlow => "R025",
            Self::IncompatibleValues => "R026",
            Self::InvalidRuntimeState => "R027",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeError {
    pub kind: RuntimeErrorKind,
    pub ip: Option<usize>,
    pub message: String,
}

impl RuntimeError {
    pub fn new(kind: RuntimeErrorKind, ip: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            kind,
            ip,
            message: message.into(),
        }
    }

    pub fn at(kind: RuntimeErrorKind, ip: usize, message: impl Into<String>) -> Self {
        Self::new(kind, Some(ip), message)
    }

    pub fn code(&self) -> &'static str {
        self.kind.code()
    }

    pub fn instruction_pointer(&self) -> Option<usize> {
        self.ip
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.ip {
            Some(ip) => write!(f, "[{}] {} at ip={}", self.code(), self.message, ip),
            None => write!(f, "[{}] {}", self.code(), self.message),
        }
    }
}

impl Error for RuntimeError {}
