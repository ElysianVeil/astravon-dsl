use super::errors::{AvmCompileError, CompileResult};
use std::collections::{HashMap, HashSet};

use crate::ast::nodes::{
    BinaryOperator, Expression, MatchPattern, Program, SpannedExpression, SpannedMatchArm,
    SpannedMatchPattern, SpannedStatement, Statement, StringSegment, UnaryOperator,
};

use crate::source::SourceSpan;

use crate::runtime::OpCode;

struct UnresolvedCall {
    instruction_index: usize,
    function_name: String,
    argument_count: usize,
    span: SourceSpan,
}

struct LoopContext {
    break_jumps: Vec<usize>,
    continue_jumps: Vec<usize>,
    continue_target: Option<usize>,
    scope_depth: usize,
}

/// Compile-time information used to resolve enum variant patterns.
struct EnumRegistry {
    names: HashSet<String>,
    variants: HashMap<String, Option<String>>,
}

impl EnumRegistry {
    fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    fn resolve_variant(&self, variant: &str, span: SourceSpan) -> CompileResult<String> {
        match self.variants.get(variant) {
            Some(Some(enum_name)) => Ok(enum_name.clone()),

            Some(None) => Err(AvmCompileError::AmbiguousEnumVariant {
                variant: variant.to_string(),
                span,
            }),

            None => Err(AvmCompileError::UnknownEnumVariant {
                variant: variant.to_string(),
                span,
            }),
        }
    }
}

/// Converts a dotted field-access expression into its full name.
///
/// Examples:
/// Status.Active       -> Some("Status.Active")
/// shared.Status       -> Some("shared.Status")
/// shared.Status.Active -> Some("shared.Status.Active")
///
/// Returns None when the expression is not a dotted identifier path.
fn dotted_expression_name(expression: &SpannedExpression) -> Option<String> {
    match &expression.node {
        Expression::Identifier(name) => Some(name.clone()),

        Expression::FieldAccess { object, field } => {
            let prefix = dotted_expression_name(object)?;
            Some(format!("{}.{}", prefix, field))
        }

        _ => None,
    }
}

/// Generate AVM instructions from an Astravon AST.
pub fn compile_program(program: &Program) -> CompileResult<Vec<OpCode>> {
    let mut instructions = Vec::new();
    let mut function_entries = HashMap::new();
    let mut unresolved_calls: Vec<UnresolvedCall> = Vec::new();
    let mut loop_stack = Vec::new();
    let mut scope_depth = 0;

    let mut enum_registry = EnumRegistry {
        names: HashSet::new(),
        variants: HashMap::new(),
    };

    for statement in &program.statements {
        if let Statement::Enum { name, variants, .. } = &statement.node {
            enum_registry.names.insert(name.clone());

            for variant in variants {
                enum_registry
                    .variants
                    .entry(variant.node.name.clone())
                    .and_modify(|existing| *existing = None)
                    .or_insert_with(|| Some(name.clone()));
            }
        }
    }

    // Compile top-level executable statements first.
    for statement in &program.statements {
        if !matches!(&statement.node, Statement::Function { .. }) {
            compile_statement(
                statement,
                &mut instructions,
                &mut unresolved_calls,
                &mut loop_stack,
                &mut scope_depth,
                &enum_registry,
            )?;
        }
    }

    // Skip function bodies during normal program execution.
    let skip_functions_index = instructions.len();
    instructions.push(OpCode::Jump(usize::MAX));

    // Compile function bodies and record their entry points.
    for statement in &program.statements {
        if let Statement::Function {
            name,
            parameters,
            body,
            ..
        } = &statement.node
        {
            if function_entries.contains_key(name) {
                return Err(AvmCompileError::DuplicateFunction {
                    name: name.clone(),
                    span: statement.span,
                });
            }

            let entry = instructions.len();
            function_entries.insert(name.clone(), entry);

            // Arguments are pushed left-to-right.
            // Bind them in reverse order because the operand stack is LIFO.
            for parameter in parameters.iter().rev() {
                instructions.push(OpCode::DefineVar(parameter.node.name.clone()));
            }

            let mut function_loop_stack = Vec::new();
            let mut function_scope_depth = 0;

            for body_statement in body {
                compile_statement(
                    body_statement,
                    &mut instructions,
                    &mut unresolved_calls,
                    &mut function_loop_stack,
                    &mut function_scope_depth,
                    &enum_registry,
                )?;
            }

            // Safe fallback for a function that reaches its end.
            instructions.push(OpCode::PushNull);
            instructions.push(OpCode::Return);
        }
    }

    // Patch the jump that skips all function bodies.
    let program_end = instructions.len();
    instructions[skip_functions_index] = OpCode::Jump(program_end);

    // Resolve function calls, including forward and recursive calls.
    for unresolved in unresolved_calls {
        let target = function_entries
            .get(&unresolved.function_name)
            .copied()
            .ok_or_else(|| AvmCompileError::UndefinedFunction {
                name: unresolved.function_name.clone(),
                span: unresolved.span,
            })?;

        instructions[unresolved.instruction_index] = OpCode::Call {
            target,
            argument_count: unresolved.argument_count,
        };
    }

    Ok(instructions)
}

fn compile_statement(
    statement: &SpannedStatement,
    instructions: &mut Vec<OpCode>,
    unresolved_calls: &mut Vec<UnresolvedCall>,
    loop_stack: &mut Vec<LoopContext>,
    scope_depth: &mut usize,
    enum_names: &EnumRegistry,
) -> CompileResult<()> {
    match &statement.node {
        Statement::Let {
            name, initializer, ..
        } => {
            compile_expression(initializer, instructions, unresolved_calls, enum_names)?;
            instructions.push(OpCode::DefineVar(name.clone()));
        }

        Statement::Assignment { name, value } => {
            compile_expression(value, instructions, unresolved_calls, enum_names)?;
            instructions.push(OpCode::StoreVar(name.clone()));
        }

        Statement::IndexAssignment { target, value } => {
            compile_index_assignment(target, value, instructions, unresolved_calls, enum_names)?;
        }

        Statement::Print(expression) => {
            compile_expression(expression, instructions, unresolved_calls, enum_names)?;
            instructions.push(OpCode::Print);
        }

        Statement::Expression(expression) => {
            compile_expression(expression, instructions, unresolved_calls, enum_names)?;
            instructions.push(OpCode::Pop);
        }

        Statement::Return(expression) => {
            if let Some(expression) = expression {
                compile_expression(expression, instructions, unresolved_calls, enum_names)?;
            } else {
                instructions.push(OpCode::PushNull);
            }

            instructions.push(OpCode::Return);
        }

        Statement::If {
            condition,
            then_branch,
            else_branch,
        } => {
            // Evaluate the condition.
            compile_expression(condition, instructions, unresolved_calls, enum_names)?;

            // Jump to the else branch (or end) when the condition is false.
            let false_jump_index = instructions.len();
            instructions.push(OpCode::JumpIfFalse(usize::MAX));

            // True branch: create an independent lexical scope.
            instructions.push(OpCode::EnterScope);
            *scope_depth += 1;
            for branch_statement in then_branch {
                compile_statement(
                    branch_statement,
                    instructions,
                    unresolved_calls,
                    loop_stack,
                    scope_depth,
                    enum_names,
                )?;
            }

            instructions.push(OpCode::ExitScope);
            *scope_depth -= 1;

            if let Some(else_branch) = else_branch {
                // Skip the else branch after executing the true branch.
                let end_jump_index = instructions.len();
                instructions.push(OpCode::Jump(usize::MAX));

                // False condition enters the else branch here.
                let else_start = instructions.len();
                instructions[false_jump_index] = OpCode::JumpIfFalse(else_start);

                // Else branch gets its own independent lexical scope.
                instructions.push(OpCode::EnterScope);
                *scope_depth += 1;

                for branch_statement in else_branch {
                    compile_statement(
                        branch_statement,
                        instructions,
                        unresolved_calls,
                        loop_stack,
                        scope_depth,
                        enum_names,
                    )?;
                }

                instructions.push(OpCode::ExitScope);
                *scope_depth -= 1;

                // Both branches converge here.
                let end = instructions.len();
                instructions[end_jump_index] = OpCode::Jump(end);
            } else {
                // No else branch: false conditions skip the entire true branch.
                let end = instructions.len();
                instructions[false_jump_index] = OpCode::JumpIfFalse(end);
            }
        }

        Statement::While { condition, body } => {
            let loop_start = instructions.len();

            compile_expression(condition, instructions, unresolved_calls, enum_names)?;

            let exit_jump_index = instructions.len();

            instructions.push(OpCode::JumpIfFalse(usize::MAX));

            // Record loop context before entering the body scope.
            loop_stack.push(LoopContext {
                break_jumps: Vec::new(),
                continue_jumps: Vec::new(),
                continue_target: Some(loop_start),
                scope_depth: *scope_depth,
            });

            instructions.push(OpCode::EnterScope);
            *scope_depth += 1;

            for body_statement in body {
                compile_statement(
                    body_statement,
                    instructions,
                    unresolved_calls,
                    loop_stack,
                    scope_depth,
                    enum_names,
                )?;
            }

            instructions.push(OpCode::ExitScope);
            *scope_depth -= 1;

            instructions.push(OpCode::Jump(loop_start));

            let loop_end = instructions.len();

            instructions[exit_jump_index] = OpCode::JumpIfFalse(loop_end);

            // Patch all breaks belonging to this loop.
            let context = loop_stack.pop().unwrap();

            for jump_index in context.break_jumps {
                instructions[jump_index] = OpCode::Jump(loop_end);
            }
        }

        Statement::For {
            variable,
            iterable,
            body,
        } => {
            compile_for_statement(
                variable,
                iterable,
                body,
                instructions,
                unresolved_calls,
                loop_stack,
                scope_depth,
                enum_names,
            )?;
        }

        Statement::Break => {
            let context =
                loop_stack
                    .last_mut()
                    .ok_or_else(|| AvmCompileError::InvalidControlFlow {
                        statement: "break outside loop".to_string(),
                        span: statement.span,
                    })?;

            for _ in context.scope_depth..*scope_depth {
                instructions.push(OpCode::ExitScope);
            }

            let jump_index = instructions.len();
            instructions.push(OpCode::Jump(usize::MAX));

            context.break_jumps.push(jump_index);
        }

        Statement::Continue => {
            let context =
                loop_stack
                    .last_mut()
                    .ok_or_else(|| AvmCompileError::InvalidControlFlow {
                        statement: "continue outside loop".to_string(),
                        span: statement.span,
                    })?;

            for _ in context.scope_depth..*scope_depth {
                instructions.push(OpCode::ExitScope);
            }

            if let Some(target) = context.continue_target {
                instructions.push(OpCode::Jump(target));
            } else {
                let jump_index = instructions.len();
                instructions.push(OpCode::Jump(usize::MAX));

                context.continue_jumps.push(jump_index);
            }
        }

        Statement::Struct { .. } => {
            // Struct declarations are compile-time type definitions.
            // They do not execute at runtime.
        }

        Statement::Enum { .. } => {
            // Enum declarations are compile-time definitions.
        }

        Statement::FieldAssignment { target, value } => {
            let assignment_id = instructions.len();
            let value_name = format!("\0astravon::field_assignment::{assignment_id}::value");

            instructions.push(OpCode::EnterScope);

            compile_expression(value, instructions, unresolved_calls, enum_names)?;
            instructions.push(OpCode::DefineVar(value_name.clone()));

            compile_field_assignment_target(
                target,
                &value_name,
                instructions,
                unresolved_calls,
                enum_names,
            )?;

            instructions.push(OpCode::ExitScope);
        }

        Statement::Function { name, .. } => {
            return Err(AvmCompileError::UnsupportedConstruct {
                construct: format!("nested function declaration '{}'", name),
                span: statement.span,
            });
        }
    }

    Ok(())
}

/// Compile a for-in loop into AVM instructions.
fn compile_for_statement(
    variable: &str,
    iterable: &SpannedExpression,
    body: &[SpannedStatement],
    instructions: &mut Vec<OpCode>,
    unresolved_calls: &mut Vec<UnresolvedCall>,
    loop_stack: &mut Vec<LoopContext>,
    scope_depth: &mut usize,
    enum_names: &EnumRegistry,
) -> CompileResult<()> {
    // Generate internal names that cannot collide with source identifiers.
    // The NUL character cannot occur in a normal Astravon identifier.
    let loop_id = instructions.len();

    let collection_name = format!("\0astravon::for::{loop_id}::collection");

    let index_name = format!("\0astravon::for::{loop_id}::index");

    // Create a scope for compiler-generated loop variables.
    instructions.push(OpCode::EnterScope);
    *scope_depth += 1;

    // Remember the scope depth before entering this loop.
    let loop_scope_depth = *scope_depth;

    // Evaluate and store the iterable exactly once.
    compile_expression(iterable, instructions, unresolved_calls, enum_names)?;

    instructions.push(OpCode::DefineVar(collection_name.clone()));

    // Initialize the loop index.
    instructions.push(OpCode::PushInt(0));

    instructions.push(OpCode::DefineVar(index_name.clone()));

    // Beginning of the loop condition.
    let loop_start = instructions.len();

    // Check: index < collection.length
    instructions.push(OpCode::LoadVar(index_name.clone()));

    instructions.push(OpCode::LoadVar(collection_name.clone()));

    instructions.push(OpCode::ArrayLength);

    instructions.push(OpCode::LessThan);

    // Placeholder for the loop exit destination.
    let exit_jump = instructions.len();

    instructions.push(OpCode::JumpIfFalse(usize::MAX));

    // Register this loop so break and continue can target it.
    loop_stack.push(LoopContext {
        break_jumps: Vec::new(),
        continue_jumps: Vec::new(),
        continue_target: None,
        scope_depth: loop_scope_depth,
    });

    // Create a fresh scope for the current iteration.
    instructions.push(OpCode::EnterScope);
    *scope_depth += 1;

    // Retrieve collection[index].
    instructions.push(OpCode::LoadVar(collection_name.clone()));

    instructions.push(OpCode::LoadVar(index_name.clone()));

    instructions.push(OpCode::ArrayGet);

    // Declare the loop variable.
    instructions.push(OpCode::DefineVar(variable.to_string()));

    // Give the loop body its own lexical scope.
    instructions.push(OpCode::EnterScope);
    *scope_depth += 1;

    for statement in body {
        compile_statement(
            statement,
            instructions,
            unresolved_calls,
            loop_stack,
            scope_depth,
            enum_names,
        )?;
    }

    // End the body scope.
    instructions.push(OpCode::ExitScope);
    *scope_depth -= 1;

    // End the current iteration's variable scope.
    instructions.push(OpCode::ExitScope);
    *scope_depth -= 1;

    // Continue jumps here, before the index increment.
    let continue_target = instructions.len();

    let context = loop_stack.last_mut().unwrap();

    context.continue_target = Some(continue_target);

    // Patch all continue statements belonging to this loop.
    for jump_index in &context.continue_jumps {
        instructions[*jump_index] = OpCode::Jump(continue_target);
    }

    // Increment the index.
    instructions.push(OpCode::LoadVar(index_name.clone()));

    instructions.push(OpCode::PushInt(1));

    instructions.push(OpCode::Add);

    instructions.push(OpCode::StoreVar(index_name));

    // Return to the loop condition.
    instructions.push(OpCode::Jump(loop_start));

    // Patch the conditional jump to the instruction after the loop.
    let loop_exit = instructions.len();

    instructions[exit_jump] = OpCode::JumpIfFalse(loop_exit);

    // Resolve break statements belonging to this loop.
    let context = loop_stack.pop().unwrap();

    for jump_index in context.break_jumps {
        instructions[jump_index] = OpCode::Jump(loop_exit);
    }

    // Remove compiler-generated variables.
    instructions.push(OpCode::ExitScope);
    *scope_depth -= 1;

    Ok(())
}

/// Compile a match expression into AVM instructions.
///
/// The scrutinee is evaluated exactly once and stored in a
/// compiler-generated lexical variable. Each arm tests its pattern
/// against that value. A successful arm leaves exactly one result
/// on the operand stack.
fn compile_match_expression(
    value: &SpannedExpression,
    arms: &[SpannedMatchArm],
    instructions: &mut Vec<OpCode>,
    unresolved_calls: &mut Vec<UnresolvedCall>,
    enum_names: &EnumRegistry,
) -> CompileResult<()> {
    if arms.is_empty() {
        return Err(AvmCompileError::InternalCompilerError {
            message: "match expression has no arms".to_string(),
            span: value.span,
        });
    }

    let match_id = instructions.len();
    let value_name = format!("\0astravon::match::{match_id}::value");

    // Create an isolated scope for the temporary match variable.
    instructions.push(OpCode::EnterScope);

    // Evaluate the match value exactly once.
    compile_expression(value, instructions, unresolved_calls, enum_names)?;

    instructions.push(OpCode::DefineVar(value_name.clone()));

    let mut end_jumps = Vec::new();

    for arm in arms {
        // Give each arm an independent scope for pattern bindings.
        instructions.push(OpCode::EnterScope);

        // Compile the pattern into a Boolean result.
        compile_match_pattern(&arm.node.pattern, &value_name, instructions, enum_names)?;

        // If the pattern does not match, clean up this arm's scope.
        let pattern_failure_jump = instructions.len();
        instructions.push(OpCode::JumpIfFalse(usize::MAX));

        // Evaluate an optional guard after pattern bindings exist.
        let guard_failure_jump = if let Some(guard) = &arm.node.guard {
            compile_expression(guard, instructions, unresolved_calls, enum_names)?;

            let jump_index = instructions.len();
            instructions.push(OpCode::JumpIfFalse(usize::MAX));

            Some(jump_index)
        } else {
            None
        };

        // Pattern and guard succeeded.
        compile_expression(
            &arm.node.expression,
            instructions,
            unresolved_calls,
            enum_names,
        )?;

        // Remove the arm scope while preserving its expression result.
        instructions.push(OpCode::ExitScope);

        // Skip the remaining arms.
        let end_jump_index = instructions.len();
        instructions.push(OpCode::Jump(usize::MAX));
        end_jumps.push(end_jump_index);

        // Failed pattern or guard: clean up the arm scope.
        let next_arm = instructions.len();
        instructions.push(OpCode::ExitScope);

        instructions[pattern_failure_jump] = OpCode::JumpIfFalse(next_arm);

        if let Some(jump_index) = guard_failure_jump {
            instructions[jump_index] = OpCode::JumpIfFalse(next_arm);
        }
    }

    // Semantic analysis should guarantee exhaustiveness.
    // Retain a safe fallback if compilation is invoked independently.
    instructions.push(OpCode::PushNull);

    // All successful arms converge here.
    let match_end = instructions.len();

    for jump_index in end_jumps {
        instructions[jump_index] = OpCode::Jump(match_end);
    }

    // Remove the temporary match-value scope.
    // The selected result remains on the operand stack.
    instructions.push(OpCode::ExitScope);

    Ok(())
}

/// Compile a match pattern into a Boolean value.
///
/// Supports:
/// - Literal patterns
/// - Enum variant patterns
/// - Payload-bearing enum patterns
/// - Nested enum payload patterns
/// - Binding patterns
/// - Wildcard patterns
/// - OR patterns
/// - Inclusive and exclusive numeric ranges
fn compile_match_pattern(
    pattern: &SpannedMatchPattern,
    value_name: &str,
    instructions: &mut Vec<OpCode>,
    enum_names: &EnumRegistry,
) -> CompileResult<()> {
    match &pattern.node {
        MatchPattern::Int(value) => {
            instructions.push(OpCode::LoadVar(value_name.to_string()));
            instructions.push(OpCode::PushInt(*value));
            instructions.push(OpCode::Equal);
        }

        MatchPattern::Float(value) => {
            instructions.push(OpCode::LoadVar(value_name.to_string()));
            instructions.push(OpCode::PushFloat(*value));
            instructions.push(OpCode::Equal);
        }

        MatchPattern::Bool(value) => {
            instructions.push(OpCode::LoadVar(value_name.to_string()));
            instructions.push(OpCode::PushBool(*value));
            instructions.push(OpCode::Equal);
        }

        MatchPattern::Char(value) => {
            instructions.push(OpCode::LoadVar(value_name.to_string()));
            instructions.push(OpCode::PushChar(*value));
            instructions.push(OpCode::Equal);
        }

        MatchPattern::String(value) => {
            instructions.push(OpCode::LoadVar(value_name.to_string()));
            instructions.push(OpCode::PushString(value.clone()));
            instructions.push(OpCode::Equal);
        }

        MatchPattern::EnumVariant {
            enum_name,
            variant,
            payload,
        } => {
            let resolved_enum_name = match enum_name {
                Some(name) => {
                    if !enum_names.contains(name) {
                        return Err(AvmCompileError::UnknownEnum {
                            name: name.clone(),
                            span: pattern.span,
                        });
                    }

                    name.clone()
                }

                None => enum_names.resolve_variant(variant, pattern.span)?,
            };

            // First verify the enum identity and variant.
            instructions.push(OpCode::LoadVar(value_name.to_string()));

            instructions.push(OpCode::EnumIsVariant {
                enum_name: resolved_enum_name,
                variant: variant.clone(),
            });

            // If the variant does not match, skip payload extraction.
            let mut failure_jumps = Vec::new();

            let variant_failure = instructions.len();

            instructions.push(OpCode::JumpIfFalse(usize::MAX));

            failure_jumps.push(variant_failure);

            // Extract and recursively match each payload element.
            for (index, payload_pattern) in payload.iter().enumerate() {
                let temporary_id = instructions.len();

                let payload_name = format!("\0astravon::match::payload::{temporary_id}::{index}");

                // EnumGetPayload consumes the enum value and pushes
                // the requested payload element.
                instructions.push(OpCode::LoadVar(value_name.to_string()));

                instructions.push(OpCode::EnumGetPayload(index));

                instructions.push(OpCode::DefineVar(payload_name.clone()));

                // Recursively compile the nested payload pattern.
                compile_match_pattern(payload_pattern, &payload_name, instructions, enum_names)?;

                // A failed payload pattern means the entire enum
                // pattern failed.
                let payload_failure = instructions.len();

                instructions.push(OpCode::JumpIfFalse(usize::MAX));

                failure_jumps.push(payload_failure);
            }

            // All checks succeeded.
            instructions.push(OpCode::PushBool(true));

            let success_jump = instructions.len();

            instructions.push(OpCode::Jump(usize::MAX));

            // All failures converge here.
            let failure_target = instructions.len();

            instructions.push(OpCode::PushBool(false));

            let pattern_end = instructions.len();

            for jump_index in failure_jumps {
                instructions[jump_index] = OpCode::JumpIfFalse(failure_target);
            }

            instructions[success_jump] = OpCode::Jump(pattern_end);
        }

        MatchPattern::Binding(name) => {
            // Bind the complete matched value to the pattern variable.
            instructions.push(OpCode::LoadVar(value_name.to_string()));

            instructions.push(OpCode::DefineVar(name.clone()));

            // A binding pattern always matches.
            instructions.push(OpCode::PushBool(true));
        }

        MatchPattern::Wildcard => {
            instructions.push(OpCode::PushBool(true));
        }

        MatchPattern::Or(patterns) => {
            if patterns.is_empty() {
                return Err(AvmCompileError::InvalidMatchPattern {
                    message: "Empty OR pattern".to_string(),
                    span: pattern.span,
                });
            }

            let mut success_jumps = Vec::new();

            for alternative in patterns {
                compile_match_pattern(alternative, value_name, instructions, enum_names)?;

                // Try the next alternative if this one fails.
                let failure_jump = instructions.len();

                instructions.push(OpCode::JumpIfFalse(usize::MAX));

                // An alternative matched.
                instructions.push(OpCode::PushBool(true));

                // Skip the remaining alternatives.
                let success_jump = instructions.len();

                instructions.push(OpCode::Jump(usize::MAX));

                success_jumps.push(success_jump);

                let next_alternative = instructions.len();

                instructions[failure_jump] = OpCode::JumpIfFalse(next_alternative);
            }

            // No alternative matched.
            instructions.push(OpCode::PushBool(false));

            let or_end = instructions.len();

            for jump_index in success_jumps {
                instructions[jump_index] = OpCode::Jump(or_end);
            }
        }

        MatchPattern::Range {
            start,
            end,
            inclusive,
        } => {
            // Lower-bound check: value >= start.
            instructions.push(OpCode::LoadVar(value_name.to_string()));

            compile_match_range_boundary(start, instructions)?;

            instructions.push(OpCode::GreaterThanOrEqual);

            // Upper-bound check.
            instructions.push(OpCode::LoadVar(value_name.to_string()));

            compile_match_range_boundary(end, instructions)?;

            if *inclusive {
                instructions.push(OpCode::LessThanOrEqual);
            } else {
                instructions.push(OpCode::LessThan);
            }

            instructions.push(OpCode::And);
        }
    }

    Ok(())
}

/// Compile a numeric range boundary.
fn compile_match_range_boundary(
    boundary: &SpannedMatchPattern,
    instructions: &mut Vec<OpCode>,
) -> CompileResult<()> {
    match &boundary.node {
        MatchPattern::Int(value) => {
            instructions.push(OpCode::PushInt(*value));
        }

        MatchPattern::Float(value) => {
            instructions.push(OpCode::PushFloat(*value));
        }

        _ => {
            return Err(AvmCompileError::InvalidMatchPattern {
                message: "Invalid numeric range boundary".to_string(),
                span: boundary.span,
            });
        }
    }

    Ok(())
}

/// Compile an indexed read.
fn compile_index_expression(
    collection: &SpannedExpression,
    index: &SpannedExpression,
    instructions: &mut Vec<OpCode>,
    unresolved_calls: &mut Vec<UnresolvedCall>,
    enum_names: &EnumRegistry,
) -> CompileResult<()> {
    compile_expression(collection, instructions, unresolved_calls, enum_names)?;
    compile_expression(index, instructions, unresolved_calls, enum_names)?;
    instructions.push(OpCode::ArrayGet);

    Ok(())
}

/// Update a field and rebuild containing records for nested field paths.
///
/// Supports:
/// person.age = 37
/// person.address.city = "Nairobi"
fn compile_field_assignment_target(
    target: &SpannedExpression,
    value_name: &str,
    instructions: &mut Vec<OpCode>,
    unresolved_calls: &mut Vec<UnresolvedCall>,
    enum_names: &EnumRegistry,
) -> CompileResult<()> {
    match &target.node {
        Expression::FieldAccess { object, field } => {
            match &object.node {
                Expression::Identifier(root_name) => {
                    instructions.push(OpCode::LoadVar(root_name.clone()));
                    instructions.push(OpCode::LoadVar(value_name.to_string()));
                    instructions.push(OpCode::SetField(field.clone()));
                    instructions.push(OpCode::StoreVar(root_name.clone()));

                    Ok(())
                }

                Expression::FieldAccess { .. } => {
                    let nested_id = instructions.len();
                    let nested_name = format!("\0astravon::field_assignment::{nested_id}::nested");

                    instructions.push(OpCode::EnterScope);

                    // Read the current nested record.
                    compile_expression(object, instructions, unresolved_calls, enum_names)?;

                    instructions.push(OpCode::LoadVar(value_name.to_string()));

                    // Update its field and retain the rebuilt record.
                    instructions.push(OpCode::SetField(field.clone()));
                    instructions.push(OpCode::DefineVar(nested_name.clone()));

                    // Propagate the updated child record back to its parent.
                    compile_field_assignment_target(
                        object,
                        &nested_name,
                        instructions,
                        unresolved_calls,
                        enum_names,
                    )?;

                    instructions.push(OpCode::ExitScope);

                    Ok(())
                }

                _ => Err(AvmCompileError::InvalidAssignmentTarget { span: target.span }),
            }
        }

        _ => Err(AvmCompileError::InvalidAssignmentTarget { span: target.span }),
    }
}

/// Compile an indexed assignment.
///
/// The target must ultimately originate from a variable:
/// numbers[0] = value
/// matrix[0][1] = value
///
/// Nested arrays are rebuilt from the innermost modified array
/// outward, preserving independent-copy array semantics.
fn compile_index_assignment(
    target: &SpannedExpression,
    value: &SpannedExpression,
    instructions: &mut Vec<OpCode>,
    unresolved_calls: &mut Vec<UnresolvedCall>,
    enum_names: &EnumRegistry,
) -> CompileResult<()> {
    let assignment_id = instructions.len();
    let value_name = format!("\0astravon::index_assignment::{assignment_id}::value");

    instructions.push(OpCode::EnterScope);

    compile_expression(value, instructions, unresolved_calls, enum_names)?;
    instructions.push(OpCode::DefineVar(value_name.clone()));

    compile_index_assignment_target(
        target,
        &value_name,
        instructions,
        unresolved_calls,
        enum_names,
    )?;

    instructions.push(OpCode::ExitScope);

    Ok(())
}

/// Reconstruct an indexed target and store the resulting array
/// into its root variable.
fn compile_index_assignment_target(
    target: &SpannedExpression,
    value_name: &str,
    instructions: &mut Vec<OpCode>,
    unresolved_calls: &mut Vec<UnresolvedCall>,
    enum_names: &EnumRegistry,
) -> CompileResult<()> {
    match &target.node {
        Expression::Index { collection, index } => compile_index_assignment_root(
            collection,
            index,
            value_name,
            instructions,
            unresolved_calls,
            enum_names,
        ),

        _ => Err(AvmCompileError::InvalidAssignmentTarget { span: target.span }),
    }
}

/// Rebuild one array level.
fn compile_index_assignment_root(
    collection: &SpannedExpression,
    index: &SpannedExpression,
    value_name: &str,
    instructions: &mut Vec<OpCode>,
    unresolved_calls: &mut Vec<UnresolvedCall>,
    enum_names: &EnumRegistry,
) -> CompileResult<()> {
    match &collection.node {
        // We have reached the root variable.
        Expression::Identifier(root_name) => {
            // Stack: array, index, assigned value.
            instructions.push(OpCode::LoadVar(root_name.clone()));

            compile_expression(index, instructions, unresolved_calls, enum_names)?;

            instructions.push(OpCode::LoadVar(value_name.to_string()));
            instructions.push(OpCode::ArraySet);

            // Store the updated root array.
            instructions.push(OpCode::StoreVar(root_name.clone()));

            Ok(())
        }

        // Nested indexed collection.
        Expression::Index {
            collection: parent_collection,
            index: parent_index,
        } => {
            let nested_id = instructions.len();
            let nested_name = format!("\0astravon::index_assignment::{nested_id}::nested");

            instructions.push(OpCode::EnterScope);

            // Read the existing child array.
            compile_expression(
                parent_collection,
                instructions,
                unresolved_calls,
                enum_names,
            )?;

            compile_expression(parent_index, instructions, unresolved_calls, enum_names)?;

            instructions.push(OpCode::ArrayGet);
            instructions.push(OpCode::DefineVar(nested_name.clone()));

            // Update the child array.
            instructions.push(OpCode::LoadVar(nested_name.clone()));

            compile_expression(index, instructions, unresolved_calls, enum_names)?;

            instructions.push(OpCode::LoadVar(value_name.to_string()));
            instructions.push(OpCode::ArraySet);
            instructions.push(OpCode::StoreVar(nested_name.clone()));

            // Reconstruct the parent array using the updated child.
            compile_index_assignment_root(
                parent_collection,
                parent_index,
                &nested_name,
                instructions,
                unresolved_calls,
                enum_names,
            )?;

            instructions.push(OpCode::ExitScope);

            Ok(())
        }

        _ => Err(AvmCompileError::InvalidAssignmentTarget {
            span: collection.span,
        }),
    }
}

fn compile_expression(
    expression: &SpannedExpression,
    instructions: &mut Vec<OpCode>,
    unresolved_calls: &mut Vec<UnresolvedCall>,
    enum_names: &EnumRegistry,
) -> CompileResult<()> {
    match &expression.node {
        Expression::StringLiteral(value) => {
            instructions.push(OpCode::PushString(value.clone()));
        }

        Expression::InterpolatedString(segments) => {
            if segments.is_empty() {
                instructions.push(OpCode::PushString(String::new()));
                return Ok(());
            }

            for segment in segments {
                match &segment.node {
                    StringSegment::Text(value) => {
                        instructions.push(OpCode::PushString(value.clone()));
                    }

                    StringSegment::Expression(expression) => {
                        compile_expression(expression, instructions, unresolved_calls, enum_names)?;
                    }
                }
            }

            instructions.push(OpCode::BuildString(segments.len()));
        }

        Expression::IntegerLiteral(value) => {
            instructions.push(OpCode::PushInt(*value));
        }

        Expression::FloatLiteral(value) => {
            instructions.push(OpCode::PushFloat(*value));
        }

        Expression::BooleanLiteral(value) => {
            instructions.push(OpCode::PushBool(*value));
        }

        Expression::CharacterLiteral(value) => {
            instructions.push(OpCode::PushChar(*value));
        }

        Expression::NullLiteral => {
            instructions.push(OpCode::PushNull);
        }

        Expression::Print(expression) => {
            compile_expression(expression, instructions, unresolved_calls, enum_names)?;

            instructions.push(OpCode::Print);

            // Preserve the expression compilation contract:
            // every compiled expression leaves one value on the stack.
            instructions.push(OpCode::PushNull);
        }

        Expression::StructLiteral { name, fields } => {
            let mut field_names = Vec::with_capacity(fields.len());

            for field in fields {
                field_names.push(field.node.name.clone());
                compile_expression(
                    &field.node.value,
                    instructions,
                    unresolved_calls,
                    enum_names,
                )?;
            }

            instructions.push(OpCode::CreateStruct {
                name: name.clone(),
                fields: field_names,
            });
        }

        Expression::FieldAccess { object, field } => {
            if let Some(full_name) = dotted_expression_name(expression) {
                if let Some((enum_name, variant)) = full_name.rsplit_once('.') {
                    if enum_names.contains(enum_name) {
                        instructions.push(OpCode::CreateEnum {
                            enum_name: enum_name.to_string(),
                            variant: variant.to_string(),
                            payload_count: 0,
                        });

                        return Ok(());
                    }
                }
            }

            compile_expression(object, instructions, unresolved_calls, enum_names)?;
            instructions.push(OpCode::GetField(field.clone()));
        }

        Expression::Identifier(name) => {
            instructions.push(OpCode::LoadVar(name.clone()));
        }

        Expression::Index { collection, index } => {
            compile_index_expression(
                collection,
                index,
                instructions,
                unresolved_calls,
                enum_names,
            )?;
        }

        Expression::Call { name, arguments } => {
            // Qualified enum constructors, e.g. Option.Some(42).
            if let Some((enum_name, variant)) = name.rsplit_once('.') {
                if enum_names.contains(enum_name) {
                    for argument in arguments {
                        compile_expression(argument, instructions, unresolved_calls, enum_names)?;
                    }

                    instructions.push(OpCode::CreateEnum {
                        enum_name: enum_name.to_string(),
                        variant: variant.to_string(),
                        payload_count: arguments.len(),
                    });

                    return Ok(());
                }
            }

            match name.as_str() {
                "push" => {
                    if arguments.len() != 2 {
                        return Err(AvmCompileError::InvalidFunctionArguments {
                            function: "push".to_string(),
                            expected: "2".to_string(),
                            actual: arguments.len(),
                            span: expression.span,
                        });
                    }

                    let array_name = match &arguments[0].node {
                        Expression::Identifier(name) => name,
                        _ => {
                            return Err(AvmCompileError::InvalidFunctionArgument {
                                function: "push".to_string(),
                                argument_index: 0,
                                expected: "a variable".to_string(),
                                span: arguments[0].span,
                            });
                        }
                    };

                    // Evaluate the current array and the new element.
                    instructions.push(OpCode::LoadVar(array_name.clone()));
                    compile_expression(&arguments[1], instructions, unresolved_calls, enum_names)?;

                    // Produce the updated array.
                    instructions.push(OpCode::ArrayPush);

                    // Store the updated array back into its variable.
                    instructions.push(OpCode::StoreVar(array_name.clone()));

                    // push is a void operation, but every compiled expression
                    // must leave one value on the stack.
                    instructions.push(OpCode::PushNull);
                }

                "pop" => {
                    if arguments.len() != 1 {
                        return Err(AvmCompileError::InvalidFunctionArguments {
                            function: "pop".to_string(),
                            expected: "1".to_string(),
                            actual: arguments.len(),
                            span: expression.span,
                        });
                    }

                    let array_name = match &arguments[0].node {
                        Expression::Identifier(name) => name,
                        _ => {
                            return Err(AvmCompileError::InvalidFunctionArgument {
                                function: "pop".to_string(),
                                argument_index: 0,
                                expected: "a variable".to_string(),
                                span: arguments[0].span,
                            });
                        }
                    };

                    let temporary_id = instructions.len();
                    let result_name = format!("\0astravon::array_pop::{temporary_id}::result");

                    instructions.push(OpCode::EnterScope);

                    // ArrayPop produces: updated array, removed element.
                    instructions.push(OpCode::LoadVar(array_name.clone()));
                    instructions.push(OpCode::ArrayPop);

                    // Save the removed element.
                    instructions.push(OpCode::DefineVar(result_name.clone()));

                    // Store the updated array.
                    instructions.push(OpCode::StoreVar(array_name.clone()));

                    // Leave the removed element as the expression result.
                    instructions.push(OpCode::LoadVar(result_name));

                    instructions.push(OpCode::ExitScope);
                }

                "contains" => {
                    if arguments.len() != 2 {
                        return Err(AvmCompileError::InvalidFunctionArguments {
                            function: "contains".to_string(),
                            expected: "2".to_string(),
                            actual: arguments.len(),
                            span: expression.span,
                        });
                    }

                    compile_expression(&arguments[0], instructions, unresolved_calls, enum_names)?;

                    compile_expression(&arguments[1], instructions, unresolved_calls, enum_names)?;

                    instructions.push(OpCode::ArrayContains);
                }

                "delete" => {
                    if arguments.len() != 2 {
                        return Err(AvmCompileError::InvalidFunctionArguments {
                            function: "delete".to_string(),
                            expected: "2".to_string(),
                            actual: arguments.len(),
                            span: expression.span,
                        });
                    }

                    let map_name = match &arguments[0].node {
                        Expression::Identifier(name) => name,
                        _ => {
                            return Err(AvmCompileError::InvalidFunctionArgument {
                                function: "delete".to_string(),
                                argument_index: 0,
                                expected: "a map variable".to_string(),
                                span: arguments[0].span,
                            });
                        }
                    };

                    let temporary_id = instructions.len();

                    let result_name = format!("\0astravon::map_delete::{temporary_id}::result");

                    instructions.push(OpCode::EnterScope);

                    // Load the existing map.
                    instructions.push(OpCode::LoadVar(map_name.clone()));

                    // Evaluate the key.
                    compile_expression(&arguments[1], instructions, unresolved_calls, enum_names)?;

                    // MapDelete produces:
                    // [updated_map, removed]
                    instructions.push(OpCode::MapDelete);

                    // Save the Boolean result.
                    instructions.push(OpCode::DefineVar(result_name.clone()));

                    // Store the updated map back into its original variable.
                    instructions.push(OpCode::StoreVar(map_name.clone()));

                    // Return the Boolean result of the deletion.
                    instructions.push(OpCode::LoadVar(result_name));

                    instructions.push(OpCode::ExitScope);
                }

                "insert" => {
                    if arguments.len() != 2 {
                        return Err(AvmCompileError::InvalidFunctionArguments {
                            function: "insert".to_string(),
                            expected: "2".to_string(),
                            actual: arguments.len(),
                            span: expression.span,
                        });
                    }

                    let set_name = match &arguments[0].node {
                        Expression::Identifier(name) => name,
                        _ => {
                            return Err(AvmCompileError::InvalidFunctionArgument {
                                function: "insert".to_string(),
                                argument_index: 0,
                                expected: "a set variable".to_string(),
                                span: arguments[0].span,
                            });
                        }
                    };

                    // Load the existing set and evaluate the new element.
                    instructions.push(OpCode::LoadVar(set_name.clone()));
                    compile_expression(&arguments[1], instructions, unresolved_calls, enum_names)?;

                    // Produce the updated set.
                    instructions.push(OpCode::SetInsert);

                    // Store the updated set back into its original variable.
                    instructions.push(OpCode::StoreVar(set_name.clone()));

                    // insert returns Void.
                    instructions.push(OpCode::PushNull);
                }

                "remove" => {
                    if arguments.len() != 2 {
                        return Err(AvmCompileError::InvalidFunctionArguments {
                            function: "remove".to_string(),
                            expected: "2".to_string(),
                            actual: arguments.len(),
                            span: expression.span,
                        });
                    }

                    let set_name = match &arguments[0].node {
                        Expression::Identifier(name) => name,
                        _ => {
                            return Err(AvmCompileError::InvalidFunctionArgument {
                                function: "remove".to_string(),
                                argument_index: 0,
                                expected: "a set variable".to_string(),
                                span: arguments[0].span,
                            });
                        }
                    };

                    let temporary_id = instructions.len();
                    let result_name = format!("\0astravon::set_remove::{temporary_id}::result");

                    instructions.push(OpCode::EnterScope);

                    // SetRemove produces [updated_set, removed].
                    instructions.push(OpCode::LoadVar(set_name.clone()));
                    compile_expression(&arguments[1], instructions, unresolved_calls, enum_names)?;
                    instructions.push(OpCode::SetRemove);

                    // Save the Boolean result.
                    instructions.push(OpCode::DefineVar(result_name.clone()));

                    // Store the updated set.
                    instructions.push(OpCode::StoreVar(set_name.clone()));

                    // Return whether an element was removed.
                    instructions.push(OpCode::LoadVar(result_name));

                    instructions.push(OpCode::ExitScope);
                }

                "union" | "intersection" | "difference" => {
                    if arguments.len() != 2 {
                        return Err(AvmCompileError::InvalidFunctionArguments {
                            function: name.to_string(),
                            expected: "2".to_string(),
                            actual: arguments.len(),
                            span: expression.span,
                        });
                    }

                    compile_expression(&arguments[0], instructions, unresolved_calls, enum_names)?;
                    compile_expression(&arguments[1], instructions, unresolved_calls, enum_names)?;

                    let opcode = match name.as_str() {
                        "union" => OpCode::SetUnion,
                        "intersection" => OpCode::SetIntersection,
                        "difference" => OpCode::SetDifference,
                        _ => unreachable!(),
                    };

                    instructions.push(opcode);
                }

                _ => {
                    for argument in arguments {
                        compile_expression(argument, instructions, unresolved_calls, enum_names)?;
                    }

                    let instruction_index = instructions.len();

                    instructions.push(OpCode::Call {
                        target: usize::MAX,
                        argument_count: arguments.len(),
                    });

                    unresolved_calls.push(UnresolvedCall {
                        instruction_index,
                        function_name: name.clone(),
                        argument_count: arguments.len(),
                        span: expression.span,
                    });
                }
            }
        }

        Expression::Binary {
            left,
            operator,
            right,
        } => {
            compile_expression(left, instructions, unresolved_calls, enum_names)?;
            compile_expression(right, instructions, unresolved_calls, enum_names)?;

            instructions.push(match operator {
                BinaryOperator::Add => OpCode::Add,
                BinaryOperator::Subtract => OpCode::Subtract,
                BinaryOperator::Multiply => OpCode::Multiply,
                BinaryOperator::Divide => OpCode::Divide,
                BinaryOperator::Modulo => OpCode::Modulo,

                BinaryOperator::Equal => OpCode::Equal,
                BinaryOperator::NotEqual => OpCode::NotEqual,
                BinaryOperator::LessThan => OpCode::LessThan,
                BinaryOperator::GreaterThan => OpCode::GreaterThan,
                BinaryOperator::LessThanOrEqual => OpCode::LessThanOrEqual,
                BinaryOperator::GreaterThanOrEqual => OpCode::GreaterThanOrEqual,

                BinaryOperator::And => OpCode::And,
                BinaryOperator::Or => OpCode::Or,
            });
        }

        Expression::Unary { operator, operand } => {
            compile_expression(operand, instructions, unresolved_calls, enum_names)?;

            instructions.push(match operator {
                UnaryOperator::Negate => OpCode::Negate,
                UnaryOperator::Not => OpCode::Not,
            });
        }

        Expression::Match { value, arms } => {
            compile_match_expression(value, arms, instructions, unresolved_calls, enum_names)?;
        }

        Expression::Array(elements) => {
            for element in elements {
                compile_expression(element, instructions, unresolved_calls, enum_names)?;
            }

            instructions.push(OpCode::CreateArray(elements.len()));
        }

        Expression::Map(entries) => {
            for (key, value) in entries {
                compile_expression(key, instructions, unresolved_calls, enum_names)?;
                compile_expression(value, instructions, unresolved_calls, enum_names)?;
            }

            instructions.push(OpCode::CreateMap(entries.len()));
        }

        Expression::Set(elements) => {
            for element in elements {
                compile_expression(element, instructions, unresolved_calls, enum_names)?;
            }

            instructions.push(OpCode::CreateSet(elements.len()));
        }

        Expression::Tuple(elements) => {
            // Compile each tuple element from left to right.
            for element in elements {
                compile_expression(element, instructions, unresolved_calls, enum_names)?;
            }

            instructions.push(OpCode::CreateTuple(elements.len()));
        }

        Expression::TupleIndex { tuple, index } => {
            // Evaluate the tuple.
            compile_expression(tuple, instructions, unresolved_calls, enum_names)?;

            // Retrieve the element at the statically known index.
            instructions.push(OpCode::TupleGet(*index));
        }
    }

    Ok(())
}
