use super::operators::*;
use super::spanned::*;

// ============================================================
// 8. EXPRESSIONS
// ============================================================

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    // --------------------------------------------------------
    // Literals
    // --------------------------------------------------------
    StringLiteral(String),
    InterpolatedString(Vec<SpannedStringSegment>),

    IntegerLiteral(i64),
    FloatLiteral(f64),
    BooleanLiteral(bool),
    CharacterLiteral(char),
    NullLiteral,

    // --------------------------------------------------------
    // Output expression
    // --------------------------------------------------------
    Print(Box<SpannedExpression>),

    // --------------------------------------------------------
    // Identifiers and function calls
    // --------------------------------------------------------
    Identifier(String),

    Call {
        name: String,
        arguments: Vec<SpannedExpression>,
    },

    // --------------------------------------------------------
    // Collection access
    // --------------------------------------------------------
    Index {
        collection: Box<SpannedExpression>,
        index: Box<SpannedExpression>,
    },

    FieldAccess {
        object: Box<SpannedExpression>,
        field: String,
    },

    TupleIndex {
        tuple: Box<SpannedExpression>,
        index: usize,
    },

    // --------------------------------------------------------
    // Operators
    // --------------------------------------------------------
    Binary {
        left: Box<SpannedExpression>,
        operator: BinaryOperator,
        right: Box<SpannedExpression>,
    },

    Unary {
        operator: UnaryOperator,
        operand: Box<SpannedExpression>,
    },

    // --------------------------------------------------------
    // Collections
    // --------------------------------------------------------
    Array(Vec<SpannedExpression>),

    Tuple(Vec<SpannedExpression>),

    Map(Vec<(SpannedExpression, SpannedExpression)>),

    Set(Vec<SpannedExpression>),

    // --------------------------------------------------------
    // Struct construction
    // --------------------------------------------------------
    StructLiteral {
        name: String,
        fields: Vec<SpannedStructFieldInitializer>,
    },

    // --------------------------------------------------------
    // Pattern matching
    // --------------------------------------------------------
    Match {
        value: Box<SpannedExpression>,
        arms: Vec<SpannedMatchArm>,
    },
}

// ============================================================
// 9. STRING INTERPOLATION
// ============================================================

#[derive(Debug, Clone, PartialEq)]
pub enum StringSegment {
    Text(String),
    Expression(SpannedExpression),
}
