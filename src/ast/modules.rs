use super::spanned::*;
// ============================================================
// 3. MODULE SYSTEM
// ============================================================

/// Represents a hierarchical module path.
///
/// Examples:
/// mathematics
/// astravon.mathematics
/// astravon.core.collections
#[derive(Debug, Clone, PartialEq)]
pub struct ModulePath {
    pub segments: Vec<String>,
}

impl ModulePath {
    pub fn new(segments: Vec<String>) -> Self {
        Self { segments }
    }

    /// Converts the module path into its dotted representation.
    pub fn as_string(&self) -> String {
        self.segments.join(".")
    }
}

/// Declares the module to which a source file belongs.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDeclaration {
    pub path: ModulePath,
}

/// Represents an imported module or selected declarations.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportDeclaration {
    pub path: ModulePath,

    /// Optional alias for the imported module.
    ///
    /// Example:
    /// import mathematics as math;
    pub alias: Option<String>,

    /// Optional list of selectively imported declarations.
    ///
    /// None means the module itself is imported.
    /// Some(items) means specific declarations are imported.
    pub items: Option<Vec<SpannedImportItem>>,
}

/// Represents an individual imported declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportItem {
    pub name: String,
    pub alias: Option<String>,
}

// ============================================================
// 4. DECLARATION VISIBILITY
// ============================================================

/// Controls whether a declaration can be accessed outside its module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Private,
    Public,
}

impl Default for Visibility {
    fn default() -> Self {
        Self::Private
    }
}
