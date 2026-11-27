use super::spanned::*;
// ============================================================
// 7. DECLARATION SUPPORT STRUCTURES
// ============================================================

/// A function parameter.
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

/// A named field supplied during struct construction.
#[derive(Debug, Clone, PartialEq)]
pub struct StructFieldInitializer {
    pub name: String,
    pub value: SpannedExpression,
}

/// A variant declared inside an enum.
#[derive(Debug, Clone, PartialEq)]
pub struct EnumVariant {
    pub name: String,
    pub payload: Vec<SpannedTypeAnnotation>,
}
