// src/codegen/mod.rs

pub mod avm_backend;
pub mod errors;
pub mod llvm_backend;
pub mod wasm_backend;

pub use errors::{AvmCompileError, CompileResult};
