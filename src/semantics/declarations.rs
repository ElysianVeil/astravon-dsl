// src/semantics/declarations.rs

use crate::ast::nodes::*;

use super::analyzer::Analyzer;
use super::errors::{SemanticError, SemanticResult};
use super::types::{EnumDefinition, FunctionSignature, Type};

use std::collections::{HashMap, HashSet};

impl Analyzer {
    /// Register enum declarations before analyzing expressions.
    pub(super) fn register_enums(&mut self, program: &Program) -> SemanticResult<()> {
        for statement in &program.statements {
            let Statement::Enum {
                name,
                type_parameters,
                variants,
                ..
            } = &statement.node
            else {
                continue;
            };

            if self.enums.contains_key(name)
                || self.structs.contains_key(name)
                || self.symbols.contains_key(name)
            {
                return Err(SemanticError::DuplicateVariable {
                    name: name.clone(),
                    span: statement.span,
                });
            }

            if variants.is_empty() {
                return Err(SemanticError::UnsupportedExpression {
                    expression: format!("Enum '{}' must contain at least one variant", name),
                    span: statement.span,
                });
            }

            let mut unique_parameters = HashSet::new();

            for parameter in type_parameters {
                if !unique_parameters.insert(parameter) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Duplicate generic parameter '{}' in enum '{}'",
                            parameter, name
                        ),
                        span: statement.span,
                    });
                }
            }

            let mut registered_variants = HashMap::new();

            for variant in variants {
                let variant = &variant.node;

                if registered_variants.contains_key(&variant.name) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Duplicate variant '{}' in enum '{}'",
                            variant.name, name
                        ),
                        span: statement.span,
                    });
                }

                registered_variants.insert(variant.name.clone(), variant.payload.clone());
            }

            self.enums.insert(
                name.clone(),
                EnumDefinition {
                    type_parameters: type_parameters.clone(),
                    variants: registered_variants,
                },
            );
        }

        Ok(())
    }

    /// Register struct names before resolving their fields.
    ///
    /// This allows struct declarations to refer to types declared later
    /// and provides a separate registration stage for multi-module analysis.
    pub(super) fn register_struct_names(&mut self, program: &Program) -> SemanticResult<()> {
        for statement in &program.statements {
            let Statement::Struct { name, .. } = &statement.node else {
                continue;
            };

            if self.structs.contains_key(name)
                || self.enums.contains_key(name)
                || self.symbols.contains_key(name)
            {
                return Err(SemanticError::DuplicateVariable {
                    name: name.clone(),
                    span: statement.span,
                });
            }

            self.structs.insert(name.clone(), HashMap::new());
        }

        Ok(())
    }

    /// Resolve struct field types after all relevant type names are registered.
    pub(super) fn register_struct_fields(&mut self, program: &Program) -> SemanticResult<()> {
        for statement in &program.statements {
            let Statement::Struct { name, fields, .. } = &statement.node else {
                continue;
            };

            let mut layout = HashMap::new();

            for field in fields {
                let field = &field.node;

                if layout.contains_key(&field.name) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Duplicate field '{}' in struct '{}'",
                            field.name, name
                        ),
                        span: statement.span,
                    });
                }

                let field_type = self.annotation_to_type(&field.type_annotation)?;

                if matches!(field_type, Type::Void | Type::Unknown) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!("Invalid type for field '{}.{}'", name, field.name),
                        span: statement.span,
                    });
                }

                layout.insert(field.name.clone(), field_type);
            }

            self.structs.insert(name.clone(), layout);
        }

        Ok(())
    }

    /// Register function signatures before analyzing function bodies.
    ///
    /// This permits forward function calls and recursion.
    pub(super) fn register_functions(&mut self, program: &Program) -> SemanticResult<()> {
        for statement in &program.statements {
            let Statement::Function {
                name,
                parameters,
                return_type,
                ..
            } = &statement.node
            else {
                continue;
            };

            if self.functions.contains_key(name)
                || self.structs.contains_key(name)
                || self.enums.contains_key(name)
                || self.symbols.contains_key(name)
            {
                return Err(SemanticError::DuplicateFunction {
                    name: name.clone(),
                    span: statement.span,
                });
            }

            let mut parameter_types = Vec::with_capacity(parameters.len());
            let mut parameter_names = HashSet::new();

            for parameter in parameters {
                let parameter_node = &parameter.node;

                if !parameter_names.insert(parameter_node.name.clone()) {
                    return Err(SemanticError::DuplicateVariable {
                        name: parameter_node.name.clone(),
                        span: parameter.span,
                    });
                }

                let parameter_type = self.annotation_to_type(&parameter_node.type_annotation)?;

                parameter_types.push(parameter_type);
            }

            let function_return_type = match return_type {
                Some(annotation) => self.annotation_to_type(annotation)?,
                None => Type::Void,
            };

            self.functions.insert(
                name.clone(),
                FunctionSignature {
                    parameters: parameter_types,
                    return_type: function_return_type,
                },
            );
        }

        Ok(())
    }
}
