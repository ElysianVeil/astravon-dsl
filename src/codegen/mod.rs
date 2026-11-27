// src/codegen/mod.rs

pub mod avm_backend;
pub mod errors;
pub mod llvm_backend;
pub mod wasm_backend;

pub mod module_backend;
pub mod module_context;

pub use errors::{AvmCompileError, CompileResult};

pub use module_context::{
    ImportedItemInfo, ModuleCompilationContext, ModuleDeclarationInfo, ModuleDeclarationKind,
    ModuleImportError, ModuleImportInfo, ModuleInfo, ModuleNameResolutionError,
};

pub use module_backend::{ModuleCompileError, ModuleCompileResult, compile_modules};
