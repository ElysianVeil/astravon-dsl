use super::declarations::*;
use super::expressions::*;
use super::modules::*;
use super::patterns::*;
use super::statements::*;
use super::types::*;

pub use crate::source::{SourceLocation, SourceSpan};

// ============================================================
// 1. SPANNED NODES
// ============================================================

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

// ============================================================
// 2. SPANNED TYPE ALIASES
// ============================================================

pub type SpannedStatement = Spanned<Statement>;
pub type SpannedExpression = Spanned<Expression>;
pub type SpannedTypeAnnotation = Spanned<TypeAnnotation>;

pub type SpannedMatchPattern = Spanned<MatchPattern>;
pub type SpannedMatchArm = Spanned<MatchArm>;

pub type SpannedParameter = Spanned<Parameter>;
pub type SpannedStructField = Spanned<StructField>;
pub type SpannedStructFieldInitializer = Spanned<StructFieldInitializer>;
pub type SpannedEnumVariant = Spanned<EnumVariant>;

pub type SpannedModuleDeclaration = Spanned<ModuleDeclaration>;
pub type SpannedImportDeclaration = Spanned<ImportDeclaration>;
pub type SpannedImportItem = Spanned<ImportItem>;

pub type SpannedStringSegment = Spanned<StringSegment>;
