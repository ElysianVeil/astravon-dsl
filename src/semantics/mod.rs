// src/semantics/mod.rs

// src/semantics/
// ├── mod.rs
// ├── analyzer.rs          # Analyzer struct, new(), analyze_program()
// ├── types.rs             # Type, Symbol, EnumDefinition, FunctionSignature
// ├── errors.rs            # SemanticError, SemanticResult
// ├── declarations.rs       # Enum/struct/function registration
// ├── scopes.rs            # Scope and variable management
// ├── statements.rs         # Statement/function/block analysis
// ├── expressions.rs        # Expression and function-call analysis
// ├── type_checker.rs       # Type conversion, compatibility, validation
// ├── enums.rs             # Enum constructors and generic resolution
// └── patterns.rs           # Pattern validation, usefulness, exhaustiveness

// src/semantics/mod.rs

pub mod analyzer;
pub mod declarations;
pub mod enums;
pub mod errors;
pub mod expressions;
pub mod patterns;
pub mod scopes;
pub mod statements;
pub mod type_checker;
pub mod types;

pub use analyzer::Analyzer;
pub use errors::{SemanticError, SemanticResult};
pub use types::{Symbol, Type};
