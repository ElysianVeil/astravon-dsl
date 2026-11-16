pub use crate::source::{SourceLocation, SourceSpan};

#[derive(Debug, Clone, PartialEq)]
pub struct Spanned<T> {
    pub node: T,
    pub span: SourceSpan,
}

impl<T> Spanned<T> {
    pub fn new(node: T, span: SourceSpan) -> Self {
        Self { node, span }
    }
}

pub type SpannedStatement = Spanned<Statement>;
pub type SpannedExpression = Spanned<Expression>;
pub type SpannedTypeAnnotation = Spanned<TypeAnnotation>;
pub type SpannedMatchPattern = Spanned<MatchPattern>;
pub type SpannedMatchArm = Spanned<MatchArm>;
pub type SpannedParameter = Spanned<Parameter>;
pub type SpannedStructField = Spanned<StructField>;
pub type SpannedStructFieldInitializer = Spanned<StructFieldInitializer>;
pub type SpannedEnumVariant = Spanned<EnumVariant>;

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub statements: Vec<SpannedStatement>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Let {
        name: String,
        type_annotation: Option<SpannedTypeAnnotation>,
        initializer: SpannedExpression,
    },

    Assignment {
        name: String,
        value: SpannedExpression,
    },

    IndexAssignment {
        target: SpannedExpression,
        value: SpannedExpression,
    },

    FieldAssignment {
        target: SpannedExpression,
        value: SpannedExpression,
    },

    Print(SpannedExpression),

    Function {
        name: String,
        parameters: Vec<SpannedParameter>,
        return_type: Option<SpannedTypeAnnotation>,
        body: Vec<SpannedStatement>,
    },

    Struct {
        name: String,
        fields: Vec<SpannedStructField>,
    },

    Enum {
        name: String,
        type_parameters: Vec<String>,
        variants: Vec<SpannedEnumVariant>,
    },

    Return(Option<SpannedExpression>),

    Expression(SpannedExpression),

    If {
        condition: SpannedExpression,
        then_branch: Vec<SpannedStatement>,
        else_branch: Option<Vec<SpannedStatement>>,
    },

    While {
        condition: SpannedExpression,
        body: Vec<SpannedStatement>,
    },

    For {
        variable: String,
        iterable: SpannedExpression,
        body: Vec<SpannedStatement>,
    },

    Break,
    Continue,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    pub name: String,
    pub type_annotation: SpannedTypeAnnotation,
}

/// A field declared inside a struct.
#[derive(Debug, Clone, PartialEq)]
pub struct StructField {
    pub name: String,
    pub type_annotation: SpannedTypeAnnotation,
}

/// A named field supplied during record construction.
#[derive(Debug, Clone, PartialEq)]
pub struct StructFieldInitializer {
    pub name: String,
    pub value: SpannedExpression,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    StringLiteral(String),
    InterpolatedString(Vec<SpannedStringSegment>),
    IntegerLiteral(i64),
    FloatLiteral(f64),
    BooleanLiteral(bool),
    CharacterLiteral(char),
    NullLiteral,

    Print(Box<SpannedExpression>),

    Identifier(String),

    Call {
        name: String,
        arguments: Vec<SpannedExpression>,
    },

    Index {
        collection: Box<SpannedExpression>,
        index: Box<SpannedExpression>,
    },

    Binary {
        left: Box<SpannedExpression>,
        operator: BinaryOperator,
        right: Box<SpannedExpression>,
    },

    Unary {
        operator: UnaryOperator,
        operand: Box<SpannedExpression>,
    },

    Array(Vec<SpannedExpression>),

    Match {
        value: Box<SpannedExpression>,
        arms: Vec<SpannedMatchArm>,
    },

    Tuple(Vec<SpannedExpression>),

    TupleIndex {
        tuple: Box<SpannedExpression>,
        index: usize,
    },

    StructLiteral {
        name: String,
        fields: Vec<SpannedStructFieldInitializer>,
    },

    FieldAccess {
        object: Box<SpannedExpression>,
        field: String,
    },

    Map(Vec<(SpannedExpression, SpannedExpression)>),

    Set(Vec<SpannedExpression>),
}

pub type SpannedStringSegment = Spanned<StringSegment>;

#[derive(Debug, Clone, PartialEq)]
pub enum StringSegment {
    Text(String),
    Expression(SpannedExpression),
}

#[derive(Debug, Clone, PartialEq)]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,

    Equal,
    NotEqual,
    LessThan,
    GreaterThan,
    LessThanOrEqual,
    GreaterThanOrEqual,

    And,
    Or,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnaryOperator {
    Negate,
    Not,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeAnnotation {
    Int,
    Float,
    Bool,
    Char,
    String,
    Null,

    Array(Box<SpannedTypeAnnotation>),
    Tuple(Vec<SpannedTypeAnnotation>),

    Map(Box<SpannedTypeAnnotation>, Box<SpannedTypeAnnotation>),

    Set(Box<SpannedTypeAnnotation>),

    Named(String),

    Generic {
        name: String,
        arguments: Vec<SpannedTypeAnnotation>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pattern: SpannedMatchPattern,
    pub guard: Option<SpannedExpression>,
    pub expression: SpannedExpression,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumVariant {
    pub name: String,
    pub payload: Vec<SpannedTypeAnnotation>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MatchPattern {
    Int(i64),
    Float(f64),
    Bool(bool),
    Char(char),
    String(String),

    Wildcard,

    Or(Vec<SpannedMatchPattern>),

    Range {
        start: Box<SpannedMatchPattern>,
        end: Box<SpannedMatchPattern>,
        inclusive: bool,
    },

    Binding(String),

    EnumVariant {
        enum_name: Option<String>,
        variant: String,
        payload: Vec<SpannedMatchPattern>,
    },
}
