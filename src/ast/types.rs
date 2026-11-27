use super::modules::*;
use super::spanned::*;

// ============================================================
// 11. TYPE ANNOTATIONS
// ============================================================

#[derive(Debug, Clone, PartialEq)]
pub enum TypeAnnotation {
    // Primitive types
    Int,
    Float,
    Bool,
    Char,
    String,
    Null,

    // Composite types
    Array(Box<SpannedTypeAnnotation>),
    Tuple(Vec<SpannedTypeAnnotation>),
    Map(Box<SpannedTypeAnnotation>, Box<SpannedTypeAnnotation>),
    Set(Box<SpannedTypeAnnotation>),

    // Locally named types
    Named(String),

    // Module-qualified types, e.g. geometry.Vector
    Qualified {
        module: ModulePath,
        name: String,
    },

    // Generic types
    Generic {
        name: String,
        arguments: Vec<SpannedTypeAnnotation>,
    },
}
