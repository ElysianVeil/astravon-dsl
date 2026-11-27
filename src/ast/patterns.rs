use super::spanned::*;
// ============================================================
// 12. MATCH EXPRESSIONS
// ============================================================

#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pattern: SpannedMatchPattern,
    pub guard: Option<SpannedExpression>,
    pub expression: SpannedExpression,
}

// ============================================================
// 13. MATCH PATTERNS
// ============================================================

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
