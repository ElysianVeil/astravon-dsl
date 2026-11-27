//! Astravon DSL Core Library
//!
//! This crate exposes the building blocks of the Astravon DSL
//! so it can be embedded in other Rust applications or compiled
//! into the Astravon Virtual Machine (AVM).

// Make your internal modules visible here
pub mod ast;
pub mod bytecode;
pub mod codegen;
pub mod lexer;
pub mod modules;
pub mod parser;
pub mod runtime;
pub mod semantics;
pub mod source;
pub mod stdlib;

// Re-exports for easy use
pub use lexer::{Lexer, LexerError, Token, TokenKind};
pub use parser::{ParseResult, ParserError, SourceLocation, parse};
pub use runtime::*;

use std::path::Path;

use crate::ast::nodes::ModulePath;
use crate::modules::dependency::DependencyGraph;
use crate::modules::loader::ModuleLoader;
use crate::modules::registry::ModuleRegistry;

// Example usage in lib.rs after parsing
use crate::semantics::analyzer::Analyzer;
use crate::semantics::errors::SemanticError;
// use runtime::OpCode;

impl From<ParserError> for String {
    fn from(e: ParserError) -> Self {
        e.to_string()
    }
}

impl From<SemanticError> for String {
    fn from(e: SemanticError) -> Self {
        e.to_string()
    }
}

/// Version info for the DSL
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Compile an Astravon DSL source string to bytecode with stage logging.
pub fn compile_source(source: &str) -> Result<Vec<u8>, String> {
    println!("🚀 Starting compilation...");

    // 1️⃣ Tokenization
    println!("1️⃣ Tokenizing source...");
    let mut tokens = match lexer::tokenizer::Lexer::tokenize(source) {
        Ok(t) => {
            println!("✅ Tokenization successful: {} tokens", t.len());
            t
        }
        Err(e) => {
            eprintln!("❌ Tokenization error: {}", e);
            return Err(format!("Tokenization failed: {}", e));
        }
    };

    // 1b. strip comments
    tokens = strip_comments(tokens);

    // 2️⃣ Parsing
    println!("2️⃣ Parsing tokens into AST...");
    let ast = match parser::grammar::parse_program(tokens) {
        Ok(ast) => {
            println!("✅ Parsing successful: {} statements", ast.statements.len());
            ast
        }
        Err(e) => {
            eprintln!("❌ Parsing error: {:?}", e);
            return Err(format!("Parsing failed: {:?}", e));
        }
    };

    // 3️⃣ Semantic Analysis
    println!("3️⃣ Performing semantic analysis...");

    let mut analyzer = Analyzer::new();

    if let Err(e) = analyzer.analyze_program(&ast) {
        return Err(e.to_string());
    }

    println!("✅ Semantic analysis passed");

    // 4. AVM Code Generation
    println!("4️⃣ Generating AVM instructions...");

    let instructions =
        codegen::avm_backend::compile_program(&ast).map_err(|error| error.to_string())?;

    println!("✅ Generated {} AVM instructions", instructions.len());

    // 5. Bytecode Encoding
    println!("5️⃣ Encoding AVM bytecode...");

    let bytecode = bytecode::encode(&instructions).map_err(|error| error.to_string())?;

    println!("✅ AVM bytecode generated: {} bytes", bytecode.len());

    println!("🎉 Compilation finished successfully!");

    Ok(bytecode)
}

/// Compile and execute AstravonDSL source using the AVM.
pub fn run_source(source: &str) -> Result<(), String> {
    println!("🚀 Starting AstravonDSL execution...");

    // 1. Compile source into AVM bytecode.
    let bytecode = compile_source(source)?;

    // 2. Decode bytecode into AVM instructions.
    println!("6️⃣ Decoding AVM bytecode...");

    let opcodes = bytecode::decoder::decode(&bytecode).map_err(|error| error.to_string())?;

    println!("✅ Successfully decoded {} instructions", opcodes.len());

    // 3. Initialize AVM.
    println!("7️⃣ Initializing AVM...");

    let mut vm = runtime::AVM::new(opcodes);

    // 4. Execute.
    println!("8️⃣ Executing AVM instructions...");

    runtime::executor::execute(&mut vm, bytecode).map_err(|error| error.to_string())?;

    println!("🎉 Execution completed successfully!");

    Ok(())
}

/// Recursively loads an entry module and all of its dependencies.
///
/// Modules are registered before their dependencies are traversed.
/// This prevents circular imports from causing infinite recursion.
fn load_module_dependencies(
    loader: &ModuleLoader,
    registry: &mut ModuleRegistry,
    dependency_graph: &mut DependencyGraph,
    module_path: &ModulePath,
) -> Result<(), String> {
    if registry.contains(module_path) {
        return Ok(());
    }

    let module = loader
        .load_module(module_path)
        .map_err(|error| error.to_string())?;

    dependency_graph.add_module(module_path);

    let dependencies: Vec<ModulePath> = module
        .program
        .imports
        .iter()
        .map(|import| import.node.path.clone())
        .collect();

    registry
        .register(module)
        .map_err(|error| error.to_string())?;

    for dependency in dependencies {
        // Record the edge before attempting recursive loading.
        dependency_graph.add_dependency(module_path, &dependency);

        load_module_dependencies(loader, registry, dependency_graph, &dependency)?;
    }

    Ok(())
}

/// Compiles an entry module file and all transitively imported modules.
///
/// Dependencies are resolved relative to the entry file's directory.
pub fn compile_module_file<P: AsRef<Path>>(entry_file: P) -> Result<Vec<u8>, String> {
    let entry_file = std::fs::canonicalize(entry_file.as_ref())
        .map_err(|error| format!("Could not resolve entry file: {}", error))?;

    let project_root = entry_file
        .parent()
        .ok_or_else(|| "Entry file has no parent directory".to_string())?;

    let entry_name = entry_file
        .file_stem()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "Entry filename is not valid UTF-8".to_string())?;

    let entry_module = ModulePath::new(vec![entry_name.to_string()]);

    println!("🚀 Starting multi-module compilation...");
    println!("📁 Project root: {}", project_root.display());
    println!("📦 Entry module: {}", entry_module.as_string());

    // 1. Initialize the loader and registry.
    let loader = ModuleLoader::new(project_root).map_err(|error| error.to_string())?;

    let mut registry = ModuleRegistry::new();
    let mut dependency_graph = DependencyGraph::new();

    println!("1️⃣ Loading entry module and dependencies...");

    load_module_dependencies(&loader, &mut registry, &mut dependency_graph, &entry_module)?;

    println!("✅ Loaded {} module(s)", registry.len());

    println!("2️⃣ Validating module dependency graph...");

    if let Some(cycle) = dependency_graph.detect_cycle() {
        return Err(format!(
            "Circular module dependency detected: {}",
            cycle.join(" -> ")
        ));
    }

    println!("✅ No circular dependencies detected");

    println!("✅ Loaded {} module(s)", registry.len());

    // 3. Compile the registered modules.
    println!("2️⃣ Compiling modules into AVM instructions...");

    let instructions =
        codegen::compile_modules(&registry, &entry_module).map_err(|error| error.to_string())?;

    println!("✅ Generated {} AVM instructions", instructions.len());

    // 4. Encode bytecode.
    println!("3️⃣ Encoding AVM bytecode...");

    let bytecode = bytecode::encode(&instructions).map_err(|error| error.to_string())?;

    println!("✅ Generated {} bytes of bytecode", bytecode.len());

    println!("🎉 Multi-module compilation completed!");

    Ok(bytecode)
}

/// Compiles and executes an entry module file and its dependencies.
pub fn run_module_file<P: AsRef<Path>>(entry_file: P) -> Result<(), String> {
    println!("🚀 Starting AstravonDSL multi-module execution...");

    // 1. Compile the module project.
    let bytecode = compile_module_file(entry_file)?;

    // 2. Decode the bytecode.
    println!("4️⃣ Decoding AVM bytecode...");

    let opcodes = bytecode::decoder::decode(&bytecode).map_err(|error| error.to_string())?;

    println!("✅ Decoded {} AVM instructions", opcodes.len());

    // 3. Initialize the AVM.
    println!("5️⃣ Initializing AVM...");

    let mut vm = runtime::AVM::new(opcodes);

    // 4. Execute.
    println!("6️⃣ Executing module program...");

    runtime::executor::execute(&mut vm, bytecode).map_err(|error| error.to_string())?;

    println!("🎉 Multi-module execution completed!");

    Ok(())
}

pub fn strip_comments(tokens: Vec<Token>) -> Vec<Token> {
    let mut filtered = Vec::new();
    let mut skip_line = false;
    let mut current_line = 0;

    for token in tokens {
        // detect start of a comment
        if let TokenKind::Symbol('#') = token.kind {
            skip_line = true;
            current_line = token.line;
            continue;
        }

        // reset skip_line when new line reached
        if skip_line && token.line != current_line {
            skip_line = false;
        }

        // push only non-comment tokens
        if !skip_line {
            filtered.push(token);
        }
    }

    filtered
}
