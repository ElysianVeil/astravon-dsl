use super::modules::*;
use super::spanned::*;

// ============================================================
// 5. PROGRAM
// ============================================================

/// Represents a complete AstravonDSL compilation unit.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    /// Optional module declaration.
    pub module: Option<SpannedModuleDeclaration>,

    /// Imports declared by this compilation unit.
    pub imports: Vec<SpannedImportDeclaration>,

    /// Executable and declaration statements.
    pub statements: Vec<SpannedStatement>,
}

// ============================================================
// 6. STATEMENTS
// ============================================================

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    // --------------------------------------------------------
    // Variable declarations and assignments
    // --------------------------------------------------------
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

    // --------------------------------------------------------
    // Output
    // --------------------------------------------------------
    Print(SpannedExpression),

    // --------------------------------------------------------
    // Function declarations
    // --------------------------------------------------------
    Function {
        name: String,
        visibility: Visibility,
        parameters: Vec<SpannedParameter>,
        return_type: Option<SpannedTypeAnnotation>,
        body: Vec<SpannedStatement>,
    },

    // --------------------------------------------------------
    // Struct declarations
    // --------------------------------------------------------
    Struct {
        name: String,
        visibility: Visibility,
        fields: Vec<SpannedStructField>,
    },

    // --------------------------------------------------------
    // Enum declarations
    // --------------------------------------------------------
    Enum {
        name: String,
        visibility: Visibility,
        type_parameters: Vec<String>,
        variants: Vec<SpannedEnumVariant>,
    },

    // --------------------------------------------------------
    // Function control flow
    // --------------------------------------------------------
    Return(Option<SpannedExpression>),

    // --------------------------------------------------------
    // Expression statements
    // --------------------------------------------------------
    Expression(SpannedExpression),

    // --------------------------------------------------------
    // Conditional statements
    // --------------------------------------------------------
    If {
        condition: SpannedExpression,
        then_branch: Vec<SpannedStatement>,
        else_branch: Option<Vec<SpannedStatement>>,
    },

    // --------------------------------------------------------
    // Loops
    // --------------------------------------------------------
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
