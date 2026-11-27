use std::collections::{HashSet, VecDeque};
use std::error::Error;
use std::fmt;

use crate::ast::nodes::{
    Expression, MatchPattern, ModulePath, SpannedExpression, SpannedMatchPattern, SpannedStatement,
    Statement, StringSegment,
};
use crate::modules::ModuleRegistry;
use crate::runtime::OpCode;

use super::avm_backend::compile_program;
use super::module_context::{
    ModuleCompilationContext, ModuleImportError, ModuleNameResolutionError,
};

/// Errors produced during multi-module AVM compilation.
#[derive(Debug)]
pub enum ModuleCompileError {
    EntryModuleNotFound { module: String },

    Import(ModuleImportError),

    NameResolution(ModuleNameResolutionError),

    Avm(super::errors::AvmCompileError),
}

impl fmt::Display for ModuleCompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EntryModuleNotFound { module } => {
                write!(f, "Entry module '{}' was not found", module)
            }

            Self::Import(error) => write!(f, "Module import error: {}", error),

            Self::NameResolution(error) => {
                write!(f, "Module name resolution error: {}", error)
            }

            Self::Avm(error) => write!(f, "AVM compilation error: {}", error),
        }
    }
}

impl Error for ModuleCompileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::EntryModuleNotFound { .. } => None,
            Self::Import(error) => Some(error),
            Self::NameResolution(error) => Some(error),
            Self::Avm(error) => Some(error),
        }
    }
}

impl From<ModuleImportError> for ModuleCompileError {
    fn from(error: ModuleImportError) -> Self {
        Self::Import(error)
    }
}

impl From<ModuleNameResolutionError> for ModuleCompileError {
    fn from(error: ModuleNameResolutionError) -> Self {
        Self::NameResolution(error)
    }
}

impl From<super::errors::AvmCompileError> for ModuleCompileError {
    fn from(error: super::errors::AvmCompileError) -> Self {
        Self::Avm(error)
    }
}

pub type ModuleCompileResult<T> = Result<T, ModuleCompileError>;

/// Compiles a registered module and its imported declarations into AVM.
///
/// Only executable statements from the entry module are included.
/// Declarations from imported modules are included so their functions,
/// structs, and enums can participate in compilation.
pub fn compile_modules(
    registry: &ModuleRegistry,
    entry_module: &ModulePath,
) -> ModuleCompileResult<Vec<OpCode>> {
    let entry_name = entry_module.as_string();

    let entry =
        registry
            .get(entry_module)
            .ok_or_else(|| ModuleCompileError::EntryModuleNotFound {
                module: entry_name.clone(),
            })?;

    let context = ModuleCompilationContext::from_registry(registry);

    // Validate module imports before attempting code generation.
    context.validate_imports(registry)?;

    // Determine which modules are reachable from the entry module.
    let reachable_modules = collect_reachable_modules(&context, &entry_name);

    // Start with the entry program's metadata, but construct its
    // statement list explicitly.
    let mut combined_program = entry.program.clone();
    combined_program.statements.clear();

    // Only the entry module contributes executable top-level statements.
    for statement in &entry.program.statements {
        if is_declaration(&statement.node) {
            continue;
        }

        let mut statement = statement.clone();

        normalize_statement(&mut statement, &entry_name, &context)?;

        combined_program.statements.push(statement);
    }

    // Include declarations from every reachable module.
    for module_name in &reachable_modules {
        let module_path = ModulePath::new(module_name.split('.').map(str::to_string).collect());

        let module =
            registry
                .get(&module_path)
                .ok_or_else(|| ModuleCompileError::EntryModuleNotFound {
                    module: module_name.clone(),
                })?;

        for statement in &module.program.statements {
            if !is_declaration(&statement.node) {
                continue;
            }

            let mut statement = statement.clone();

            normalize_statement(&mut statement, module_name, &context)?;

            qualify_declaration(&mut statement, module_name);

            combined_program.statements.push(statement);
        }
    }

    // The existing compiler performs bytecode generation and function
    // address linking across the combined compilation unit.
    compile_program(&combined_program).map_err(ModuleCompileError::Avm)
}

/// Returns whether a statement is a top-level declaration.
fn is_declaration(statement: &Statement) -> bool {
    matches!(
        statement,
        Statement::Function { .. } | Statement::Struct { .. } | Statement::Enum { .. }
    )
}

/// Collects the entry module and all transitively imported modules.
fn collect_reachable_modules(
    context: &ModuleCompilationContext,
    entry_module: &str,
) -> Vec<String> {
    let mut visited = HashSet::new();
    let mut pending = VecDeque::new();

    pending.push_back(entry_module.to_string());

    while let Some(current) = pending.pop_front() {
        if !visited.insert(current.clone()) {
            continue;
        }

        let Some(module) = context
            .modules()
            .iter()
            .find(|module| module.name == current)
        else {
            continue;
        };

        for import in &module.imports {
            pending.push_back(import.target_module.clone());
        }
    }

    let mut modules: Vec<String> = visited.into_iter().collect();
    modules.sort();
    modules
}

/// Replaces declaration names with canonical module-qualified names.
fn qualify_declaration(statement: &mut SpannedStatement, module_name: &str) {
    match &mut statement.node {
        Statement::Function { name, .. }
        | Statement::Struct { name, .. }
        | Statement::Enum { name, .. } => {
            *name = format!("{}.{}", module_name, name);
        }

        _ => {}
    }
}

/// Resolves a name as a type in the current module.
fn resolve_type(
    name: &str,
    current_module: &str,
    context: &ModuleCompilationContext,
) -> ModuleCompileResult<Option<String>> {
    context
        .resolve_type_name(current_module, name)
        .map_err(ModuleCompileError::NameResolution)
}

/// Resolves a name as a function in the current module.
fn resolve_function(
    name: &str,
    current_module: &str,
    context: &ModuleCompilationContext,
) -> ModuleCompileResult<Option<String>> {
    context
        .resolve_function_name(current_module, name)
        .map_err(ModuleCompileError::NameResolution)
}

/// Recursively normalizes a statement's expressions and nested statements.
fn normalize_statement(
    statement: &mut SpannedStatement,
    current_module: &str,
    context: &ModuleCompilationContext,
) -> ModuleCompileResult<()> {
    match &mut statement.node {
        Statement::Let { initializer, .. } => {
            normalize_expression(initializer, current_module, context)?;
        }

        Statement::Assignment { value, .. }
        | Statement::Print(value)
        | Statement::Expression(value) => {
            normalize_expression(value, current_module, context)?;
        }

        Statement::IndexAssignment { target, value }
        | Statement::FieldAssignment { target, value } => {
            normalize_expression(target, current_module, context)?;
            normalize_expression(value, current_module, context)?;
        }

        Statement::Return(expression) => {
            if let Some(expression) = expression {
                normalize_expression(expression, current_module, context)?;
            }
        }

        Statement::Function { body, .. } => {
            for child in body {
                normalize_statement(child, current_module, context)?;
            }
        }

        Statement::If {
            condition,
            then_branch,
            else_branch,
        } => {
            normalize_expression(condition, current_module, context)?;

            for child in then_branch {
                normalize_statement(child, current_module, context)?;
            }

            if let Some(else_branch) = else_branch {
                for child in else_branch {
                    normalize_statement(child, current_module, context)?;
                }
            }
        }

        Statement::While { condition, body } => {
            normalize_expression(condition, current_module, context)?;

            for child in body {
                normalize_statement(child, current_module, context)?;
            }
        }

        Statement::For { iterable, body, .. } => {
            normalize_expression(iterable, current_module, context)?;

            for child in body {
                normalize_statement(child, current_module, context)?;
            }
        }

        Statement::Struct { .. }
        | Statement::Enum { .. }
        | Statement::Break
        | Statement::Continue => {}
    }

    Ok(())
}

/// Converts dotted identifier expressions into their complete names.
fn dotted_name(expression: &SpannedExpression) -> Option<String> {
    match &expression.node {
        Expression::Identifier(name) => Some(name.clone()),

        Expression::FieldAccess { object, field } => {
            Some(format!("{}.{}", dotted_name(object)?, field))
        }

        _ => None,
    }
}

/// Recursively normalizes expression references.
fn normalize_expression(
    expression: &mut SpannedExpression,
    current_module: &str,
    context: &ModuleCompilationContext,
) -> ModuleCompileResult<()> {
    let original_dotted_name = dotted_name(expression);

    match &mut expression.node {
        Expression::StringLiteral(_)
        | Expression::IntegerLiteral(_)
        | Expression::FloatLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::CharacterLiteral(_)
        | Expression::NullLiteral
        | Expression::Identifier(_) => {}

        Expression::InterpolatedString(segments) => {
            for segment in segments {
                if let StringSegment::Expression(value) = &mut segment.node {
                    normalize_expression(value, current_module, context)?;
                }
            }
        }

        Expression::Print(value) => {
            normalize_expression(value, current_module, context)?;
        }

        Expression::StructLiteral { name, fields } => {
            if let Some(canonical) = resolve_type(name, current_module, context)? {
                *name = canonical;
            }

            for field in fields {
                normalize_expression(&mut field.node.value, current_module, context)?;
            }
        }

        Expression::FieldAccess { object, .. } => {
            normalize_expression(object, current_module, context)?;

            // Resolve enum unit variants, including variants referenced
            // through a module alias.
            if let Some(full_name) = original_dotted_name.as_deref() {
                if let Some((enum_name, variant)) = full_name.rsplit_once('.') {
                    if let Some(canonical_enum) = resolve_type(enum_name, current_module, context)?
                    {
                        if canonical_enum != enum_name {
                            let span = object.span;

                            **object = SpannedExpression {
                                node: Expression::Identifier(canonical_enum),
                                span,
                            };

                            // The field name remains the enum variant.
                            let _ = variant;
                        }
                    }
                }
            }
        }

        Expression::Index { collection, index } => {
            normalize_expression(collection, current_module, context)?;
            normalize_expression(index, current_module, context)?;
        }

        Expression::Call { name, arguments } => {
            for argument in arguments.iter_mut() {
                normalize_expression(argument, current_module, context)?;
            }

            // Resolve enum constructors before ordinary function calls.
            if let Some((type_name, variant)) = name.rsplit_once('.') {
                if let Some(canonical_enum) = resolve_type(type_name, current_module, context)? {
                    *name = format!("{}.{}", canonical_enum, variant);
                    return Ok(());
                }
            }

            // Built-in functions are handled specially by the AVM backend.
            let is_builtin = matches!(
                name.as_str(),
                "push"
                    | "pop"
                    | "contains"
                    | "delete"
                    | "insert"
                    | "remove"
                    | "union"
                    | "intersection"
                    | "difference"
            );

            if !is_builtin {
                if let Some(canonical) = resolve_function(name, current_module, context)? {
                    *name = canonical;
                }
            }
        }

        Expression::Binary { left, right, .. } => {
            normalize_expression(left, current_module, context)?;
            normalize_expression(right, current_module, context)?;
        }

        Expression::Unary { operand, .. } => {
            normalize_expression(operand, current_module, context)?;
        }

        Expression::Match { value, arms } => {
            normalize_expression(value, current_module, context)?;

            for arm in arms {
                normalize_pattern(&mut arm.node.pattern, current_module, context)?;

                if let Some(guard) = &mut arm.node.guard {
                    normalize_expression(guard, current_module, context)?;
                }

                normalize_expression(&mut arm.node.expression, current_module, context)?;
            }
        }

        Expression::Array(elements) | Expression::Set(elements) | Expression::Tuple(elements) => {
            for element in elements {
                normalize_expression(element, current_module, context)?;
            }
        }

        Expression::Map(entries) => {
            for (key, value) in entries {
                normalize_expression(key, current_module, context)?;
                normalize_expression(value, current_module, context)?;
            }
        }

        Expression::TupleIndex { tuple, .. } => {
            normalize_expression(tuple, current_module, context)?;
        }
    }

    Ok(())
}

/// Normalizes enum type names in match patterns.
fn normalize_pattern(
    pattern: &mut SpannedMatchPattern,
    current_module: &str,
    context: &ModuleCompilationContext,
) -> ModuleCompileResult<()> {
    match &mut pattern.node {
        MatchPattern::EnumVariant {
            enum_name, payload, ..
        } => {
            if let Some(name) = enum_name {
                if let Some(canonical) = resolve_type(name, current_module, context)? {
                    *name = canonical;
                }
            }

            for child in payload {
                normalize_pattern(child, current_module, context)?;
            }
        }

        MatchPattern::Or(patterns) => {
            for child in patterns {
                normalize_pattern(child, current_module, context)?;
            }
        }

        _ => {}
    }

    Ok(())
}
