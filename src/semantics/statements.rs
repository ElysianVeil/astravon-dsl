// src/semantics/statements.rs

use crate::ast::nodes::*;
use crate::source::SourceSpan;

use super::analyzer::Analyzer;
use super::errors::{SemanticError, SemanticResult};
use super::types::Type;

use std::collections::HashMap;

impl Analyzer {
    /// Analyze a function declaration and its body.
    pub(super) fn analyze_function(
        &mut self,
        name: &str,
        parameters: &[SpannedParameter],
        return_type: &Option<SpannedTypeAnnotation>,
        body: &[SpannedStatement],
        span: SourceSpan,
    ) -> SemanticResult<()> {
        let expected_return_type = match return_type {
            Some(annotation) => self.annotation_to_type(annotation)?,
            None => Type::Void,
        };

        // Each function receives its own local scope.
        self.scopes.push(HashMap::new());

        // Preserve the previous analyzer state.
        let previous_return_type = self.current_return_type.clone();
        self.current_return_type = Some(expected_return_type.clone());

        let analysis_result = (|| {
            // Analyze function parameters.
            for parameter in parameters {
                let parameter_node = &parameter.node;

                let parameter_type = self.annotation_to_type(&parameter_node.type_annotation)?;

                self.declare_local(&parameter_node.name, parameter_type, parameter.span)?;
            }

            // Analyze the function body.
            for statement in body {
                // Nested function declarations are not supported yet.
                if matches!(&statement.node, Statement::Function { .. }) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "Nested function declarations are not supported".into(),
                        span: statement.span,
                    });
                }

                self.analyze_statement(statement)?;
            }

            // Every execution path in a non-void function must return.
            if expected_return_type != Type::Void && !Self::block_guarantees_return(body) {
                return Err(SemanticError::MissingReturn {
                    function: name.to_string(),
                    span,
                });
            }

            Ok(())
        })();

        // Always restore analyzer state, including when analysis fails.
        self.scopes.pop();
        self.current_return_type = previous_return_type;

        analysis_result
    }

    /// Determine whether a sequence of statements guarantees a return.
    ///
    /// A block guarantees a return if at least one statement in its
    /// sequence guarantees a return on every path reaching that statement.
    pub(super) fn block_guarantees_return(statements: &[SpannedStatement]) -> bool {
        statements.iter().any(Self::statement_guarantees_return)
    }

    /// Determine whether an individual statement guarantees a return.
    pub(super) fn statement_guarantees_return(statement: &SpannedStatement) -> bool {
        match &statement.node {
            // A return statement always exits the current function.
            Statement::Return(_) => true,

            // Both branches must guarantee a return.
            Statement::If {
                then_branch,
                else_branch: Some(else_branch),
                ..
            } => {
                Self::block_guarantees_return(then_branch)
                    && Self::block_guarantees_return(else_branch)
            }

            // Without an else branch, the condition could be false.
            Statement::If {
                else_branch: None, ..
            } => false,

            // Other statements do not independently guarantee a return.
            _ => false,
        }
    }

    /// Analyze an individual statement.
    pub(super) fn analyze_statement(&mut self, statement: &SpannedStatement) -> SemanticResult<()> {
        match &statement.node {
            Statement::Let {
                name,
                type_annotation,
                initializer,
            } => {
                if self.functions.contains_key(name) {
                    return Err(SemanticError::DuplicateVariable {
                        name: name.clone(),
                        span: statement.span,
                    });
                }

                let declared_type = match type_annotation {
                    Some(annotation) => Some(self.annotation_to_type(annotation)?),
                    None => None,
                };

                let inferred_type = match &initializer.node {
                    Expression::Map(entries) if entries.is_empty() => match &declared_type {
                        Some(ty @ Type::Map(_, _)) => ty.clone(),

                        Some(found) => {
                            return Err(SemanticError::UnsupportedExpression {
                                expression: format!(
                                    "An empty map requires a Map<K, V> annotation, found {:?}",
                                    found
                                ),
                                span: initializer.span,
                            });
                        }

                        None => {
                            return Err(
                                    SemanticError::UnsupportedExpression {
                                        expression:
                                            "Cannot infer an empty map's types; provide a Map<K, V> annotation"
                                                .into(),
                                        span: initializer.span,
                                    },
                                );
                        }
                    },

                    Expression::Set(elements) if elements.is_empty() => match &declared_type {
                        Some(ty @ Type::Set(_)) => ty.clone(),

                        Some(found) => {
                            return Err(SemanticError::UnsupportedExpression {
                                expression: format!(
                                    "An empty set requires a Set<T> annotation, found {:?}",
                                    found
                                ),
                                span: initializer.span,
                            });
                        }

                        None => {
                            return Err(
                                    SemanticError::UnsupportedExpression {
                                        expression:
                                            "Cannot infer an empty set's element type; provide a Set<T> annotation"
                                                .into(),
                                        span: initializer.span,
                                    },
                                );
                        }
                    },

                    _ => match &declared_type {
                        Some(expected_type) => {
                            self.analyze_expression_with_expected(initializer, expected_type)?
                        }
                        None => self.analyze_expression(initializer)?,
                    },
                };

                if inferred_type == Type::Void {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "A void function cannot initialize a variable".into(),
                        span: initializer.span,
                    });
                }

                let declared_type = declared_type.unwrap_or_else(|| inferred_type.clone());

                Self::check_type_compatibility(&declared_type, &inferred_type, initializer.span)?;

                self.declare_variable(name, declared_type, statement.span)
            }

            Statement::Assignment { name, value } => {
                let expected_type = self.lookup_variable(name).ok_or_else(|| {
                    SemanticError::UndeclaredVariable {
                        name: name.clone(),
                        span: statement.span,
                    }
                })?;

                let found_type = self.analyze_expression(value)?;

                Self::check_type_compatibility(&expected_type, &found_type, value.span)
            }

            Statement::Print(expression) => {
                let expression_type = self.analyze_expression(expression)?;

                if expression_type == Type::Void {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "Cannot print the result of a void function".into(),
                        span: expression.span,
                    });
                }

                Ok(())
            }

            Statement::If {
                condition,
                then_branch,
                else_branch,
            } => {
                // Conditions must evaluate to Bool.
                let condition_type = self.analyze_expression(condition)?;

                if condition_type != Type::Bool {
                    return Err(SemanticError::TypeMismatch {
                        expected: Type::Bool,
                        found: condition_type,
                        span: condition.span,
                    });
                }

                // Analyze the true branch in its own lexical scope.
                self.analyze_block_in_scope(then_branch)?;

                // Analyze the optional false branch in a separate scope.
                if let Some(else_branch) = else_branch {
                    self.analyze_block_in_scope(else_branch)?;
                }

                Ok(())
            }

            Statement::While { condition, body } => {
                // A while-loop condition must evaluate to Bool.
                let condition_type = self.analyze_expression(condition)?;

                if condition_type != Type::Bool {
                    return Err(SemanticError::TypeMismatch {
                        expected: Type::Bool,
                        found: condition_type,
                        span: condition.span,
                    });
                }

                // Enter loop context.
                self.loop_depth += 1;

                // Analyze the loop body in its own lexical scope.
                let analysis_result = self.analyze_block_in_scope(body);

                // Always restore loop depth.
                self.loop_depth -= 1;

                analysis_result
            }

            Statement::For {
                variable,
                iterable,
                body,
            } => {
                let iterable_type = self.analyze_expression(iterable)?;

                let element_type = match iterable_type {
                    Type::Array(element_type) | Type::Set(element_type) => *element_type,

                    found => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "A for-in loop requires an array or set, found {:?}",
                                found
                            ),
                            span: iterable.span,
                        });
                    }
                };

                // The loop variable exists only within the loop's scope.
                self.scopes.push(HashMap::new());

                let analysis_result = (|| {
                    self.declare_variable(variable, element_type, statement.span)?;

                    // Enter loop context before analyzing the body.
                    self.loop_depth += 1;

                    let body_result = self.analyze_block_in_scope(body);

                    // Restore loop depth even if the body fails.
                    self.loop_depth -= 1;

                    body_result
                })();

                // Restore lexical scope even when analysis fails.
                self.scopes.pop();

                analysis_result
            }

            Statement::Break => {
                if self.loop_depth == 0 {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "`break` is only valid inside a loop".into(),
                        span: statement.span,
                    });
                }

                Ok(())
            }

            Statement::Continue => {
                if self.loop_depth == 0 {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "`continue` is only valid inside a loop".into(),
                        span: statement.span,
                    });
                }

                Ok(())
            }

            Statement::IndexAssignment { target, value } => {
                let target_type = self.analyze_expression(target)?;

                let value_type = self.analyze_expression(value)?;

                Self::check_type_compatibility(&target_type, &value_type, value.span)
            }

            Statement::Function { .. } => {
                // Functions are handled during the function-analysis pass.
                Ok(())
            }

            Statement::Expression(expression) => {
                self.analyze_expression(expression)?;
                Ok(())
            }

            Statement::Return(expression) => {
                let expected_type = self.current_return_type.clone().ok_or_else(|| {
                    SemanticError::InvalidReturn {
                        reason: "Return statement outside a function".into(),
                        span: statement.span,
                    }
                })?;

                let (found_type, return_span) = match expression {
                    Some(expression) => (self.analyze_expression(expression)?, expression.span),

                    None => (Type::Void, statement.span),
                };

                Self::check_type_compatibility(&expected_type, &found_type, return_span)
            }

            Statement::Struct { .. } | Statement::Enum { .. } => Ok(()),

            Statement::FieldAssignment { target, value } => {
                let target_type = self.analyze_expression(target)?;

                let value_type = self.analyze_expression(value)?;

                Self::check_type_compatibility(&target_type, &value_type, value.span)
            }
        }
    }
}
