use crate::ast::nodes::{BinaryOperator, SpannedTypeAnnotation, TypeAnnotation};
use crate::source::SourceSpan;

use super::analyzer::Analyzer;
use super::errors::{SemanticError, SemanticResult};
use super::types::Type;

use std::collections::HashMap;

impl Analyzer {
    /// Type-check a binary operation and determine its result type.
    pub(super) fn analyze_binary_operator(
        &self,
        operator: &BinaryOperator,
        left: Type,
        right: Type,
        span: SourceSpan,
    ) -> SemanticResult<Type> {
        match operator {
            BinaryOperator::Add
            | BinaryOperator::Subtract
            | BinaryOperator::Multiply
            | BinaryOperator::Divide
            | BinaryOperator::Modulo => {
                if !Self::are_numeric_compatible(&left, &right) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Arithmetic requires numeric operands, found {:?} and {:?}",
                            left, right
                        ),
                        span,
                    });
                }

                // Numeric promotion: Int + Float produces Float.
                if left == Type::Float || right == Type::Float {
                    Ok(Type::Float)
                } else {
                    Ok(Type::Int)
                }
            }

            BinaryOperator::LessThan
            | BinaryOperator::GreaterThan
            | BinaryOperator::LessThanOrEqual
            | BinaryOperator::GreaterThanOrEqual => {
                if !Self::are_numeric_compatible(&left, &right) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Ordering comparisons require numeric operands, found {:?} and {:?}",
                            left, right
                        ),
                        span,
                    });
                }

                Ok(Type::Bool)
            }

            BinaryOperator::Equal | BinaryOperator::NotEqual => {
                let compatible = Self::are_compatible(&left, &right)
                    || Self::are_numeric_compatible(&left, &right);

                if !compatible {
                    return Err(SemanticError::TypeMismatch {
                        expected: left,
                        found: right,
                        span,
                    });
                }

                Ok(Type::Bool)
            }

            BinaryOperator::And | BinaryOperator::Or => {
                Self::check_type_compatibility(&Type::Bool, &left, span)?;
                Self::check_type_compatibility(&Type::Bool, &right, span)?;

                Ok(Type::Bool)
            }
        }
    }

    /// Convert a spanned AST type annotation into a semantic type.
    pub(super) fn annotation_to_type(
        &self,
        annotation: &SpannedTypeAnnotation,
    ) -> SemanticResult<Type> {
        let span = annotation.span;

        match &annotation.node {
            TypeAnnotation::Int => Ok(Type::Int),
            TypeAnnotation::Float => Ok(Type::Float),
            TypeAnnotation::Bool => Ok(Type::Bool),
            TypeAnnotation::Char => Ok(Type::Char),
            TypeAnnotation::String => Ok(Type::String),
            TypeAnnotation::Null => Ok(Type::Null),

            TypeAnnotation::Array(element_type) => Ok(Type::Array(Box::new(
                self.annotation_to_type(element_type)?,
            ))),

            TypeAnnotation::Tuple(element_types) => Ok(Type::Tuple(
                element_types
                    .iter()
                    .map(|element| self.annotation_to_type(element))
                    .collect::<SemanticResult<Vec<_>>>()?,
            )),

            TypeAnnotation::Map(key_type, value_type) => {
                let key_type = self.annotation_to_type(key_type)?;
                let value_type = self.annotation_to_type(value_type)?;

                if !Self::is_valid_map_key_type(&key_type) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!("Invalid map key type: {:?}", key_type),
                        span,
                    });
                }

                if matches!(value_type, Type::Void | Type::Unknown) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "Invalid map value type".into(),
                        span,
                    });
                }

                Ok(Type::Map(Box::new(key_type), Box::new(value_type)))
            }

            TypeAnnotation::Set(element_type) => {
                let element_type = self.annotation_to_type(element_type)?;

                if !Self::is_valid_set_element_type(&element_type) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!("Invalid set element type: {:?}", element_type),
                        span,
                    });
                }

                Ok(Type::Set(Box::new(element_type)))
            }

            TypeAnnotation::Generic { name, arguments } => {
                let definition = self.get_enum_definition(name).ok_or_else(|| {
                    SemanticError::UnsupportedExpression {
                        expression: format!("Unknown generic enum '{}'", name),
                        span,
                    }
                })?;

                if arguments.len() != definition.type_parameters.len() {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Generic enum '{}' expects {} type argument(s), found {}",
                            name,
                            definition.type_parameters.len(),
                            arguments.len()
                        ),
                        span,
                    });
                }

                let resolved_arguments = arguments
                    .iter()
                    .map(|argument| self.annotation_to_type(argument))
                    .collect::<SemanticResult<Vec<_>>>()?;

                if resolved_arguments
                    .iter()
                    .any(|ty| matches!(ty, Type::Void | Type::Unknown))
                {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!("Invalid generic type argument for '{}'", name),
                        span,
                    });
                }

                Ok(Type::GenericEnum {
                    name: name.clone(),
                    arguments: resolved_arguments,
                })
            }

            TypeAnnotation::Qualified { module, name } => {
                let qualified_name = format!("{}.{}", module.as_string(), name);

                if self.get_struct_definition(&qualified_name).is_some() {
                    Ok(Type::Struct(qualified_name))
                } else if self.get_enum_definition(&qualified_name).is_some() {
                    Ok(Type::Enum(qualified_name))
                } else {
                    // Use the same unknown-type error handling as TypeAnnotation::Named.
                    Err(SemanticError::UnsupportedExpression {
                        expression: format!("Unknown type annotation '{}'", name),
                        span,
                    })
                }
            }

            TypeAnnotation::Named(name) => {
                if self.get_struct_definition(name).is_some() {
                    Ok(Type::Struct(name.clone()))
                } else if let Some(definition) = self.get_enum_definition(name) {
                    if !definition.type_parameters.is_empty() {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "Generic enum '{}' requires {} type argument(s)",
                                name,
                                definition.type_parameters.len()
                            ),
                            span,
                        });
                    }

                    Ok(Type::Enum(name.clone()))
                } else {
                    Err(SemanticError::UnsupportedExpression {
                        expression: format!("Unknown type annotation '{}'", name),
                        span,
                    })
                }
            }
        }
    }

    /// Resolve an enum payload annotation using concrete generic arguments.
    pub(super) fn annotation_to_type_with_parameters(
        &self,
        annotation: &SpannedTypeAnnotation,
        parameters: &HashMap<String, Type>,
    ) -> SemanticResult<Type> {
        let span = annotation.span;

        match &annotation.node {
            TypeAnnotation::Named(name) => {
                if let Some(ty) = parameters.get(name) {
                    return Ok(ty.clone());
                }

                self.annotation_to_type(annotation)
            }

            TypeAnnotation::Array(element) => Ok(Type::Array(Box::new(
                self.annotation_to_type_with_parameters(element, parameters)?,
            ))),

            TypeAnnotation::Tuple(elements) => Ok(Type::Tuple(
                elements
                    .iter()
                    .map(|element| self.annotation_to_type_with_parameters(element, parameters))
                    .collect::<SemanticResult<Vec<_>>>()?,
            )),

            TypeAnnotation::Map(key, value) => {
                let key_type = self.annotation_to_type_with_parameters(key, parameters)?;

                let value_type = self.annotation_to_type_with_parameters(value, parameters)?;

                if !Self::is_valid_map_key_type(&key_type) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!("Invalid map key type: {:?}", key_type),
                        span,
                    });
                }

                if matches!(value_type, Type::Void | Type::Unknown) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "Invalid map value type".into(),
                        span,
                    });
                }

                Ok(Type::Map(Box::new(key_type), Box::new(value_type)))
            }

            TypeAnnotation::Set(element) => {
                let element_type = self.annotation_to_type_with_parameters(element, parameters)?;

                if !Self::is_valid_set_element_type(&element_type) {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!("Invalid set element type: {:?}", element_type),
                        span,
                    });
                }

                Ok(Type::Set(Box::new(element_type)))
            }

            TypeAnnotation::Generic { name, arguments } => {
                let definition = self.get_enum_definition(name).ok_or_else(|| {
                    SemanticError::UnsupportedExpression {
                        expression: format!("Unknown generic enum '{}'", name),
                        span,
                    }
                })?;

                if arguments.len() != definition.type_parameters.len() {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Generic enum '{}' expects {} type argument(s), found {}",
                            name,
                            definition.type_parameters.len(),
                            arguments.len()
                        ),
                        span,
                    });
                }

                let resolved_arguments = arguments
                    .iter()
                    .map(|argument| self.annotation_to_type_with_parameters(argument, parameters))
                    .collect::<SemanticResult<Vec<_>>>()?;

                if resolved_arguments
                    .iter()
                    .any(|ty| matches!(ty, Type::Void | Type::Unknown))
                {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!("Invalid generic type argument for '{}'", name),
                        span,
                    });
                }

                Ok(Type::GenericEnum {
                    name: name.clone(),
                    arguments: resolved_arguments,
                })
            }

            // Primitive annotations do not contain generic parameters.
            _ => self.annotation_to_type(annotation),
        }
    }

    /// Check whether an expression type can be assigned to a declared type.
    pub(super) fn check_type_compatibility(
        expected: &Type,
        found: &Type,
        span: SourceSpan,
    ) -> SemanticResult<()> {
        if Self::are_compatible(expected, found) {
            Ok(())
        } else {
            Err(SemanticError::TypeMismatch {
                expected: expected.clone(),
                found: found.clone(),
                span,
            })
        }
    }

    /// Determine whether two types are strictly compatible.
    ///
    /// Strict compatibility means:
    /// - Primitive types must match exactly.
    /// - Numeric types are not interchangeable.
    /// - Collection types must have compatible component types.
    /// - Tuple lengths and element types must match.
    /// - Generic enum names and arguments must match.
    /// - Unknown types are never considered compatible.
    pub(super) fn are_compatible(left: &Type, right: &Type) -> bool {
        // Unknown represents unresolved type information.
        // It must not silently bypass strict type checking.
        if Self::contains_unknown(left) || Self::contains_unknown(right) {
            return false;
        }

        match (left, right) {
            (Type::Array(left_element), Type::Array(right_element)) => {
                Self::are_compatible(left_element, right_element)
            }

            (Type::Tuple(left_types), Type::Tuple(right_types)) => {
                left_types.len() == right_types.len()
                    && left_types
                        .iter()
                        .zip(right_types.iter())
                        .all(|(left, right)| Self::are_compatible(left, right))
            }

            (Type::Map(left_key, left_value), Type::Map(right_key, right_value)) => {
                Self::are_compatible(left_key, right_key)
                    && Self::are_compatible(left_value, right_value)
            }

            (Type::Set(left_element), Type::Set(right_element)) => {
                Self::are_compatible(left_element, right_element)
            }

            (
                Type::GenericEnum {
                    name: left_name,
                    arguments: left_arguments,
                },
                Type::GenericEnum {
                    name: right_name,
                    arguments: right_arguments,
                },
            ) => {
                left_name == right_name
                    && left_arguments.len() == right_arguments.len()
                    && left_arguments
                        .iter()
                        .zip(right_arguments.iter())
                        .all(|(left, right)| Self::are_compatible(left, right))
            }

            // All remaining types must match exactly.
            _ => left == right,
        }
    }

    /// Determine whether a type contains unresolved type information.
    fn contains_unknown(ty: &Type) -> bool {
        match ty {
            Type::Unknown => true,

            Type::Array(element) | Type::Set(element) => Self::contains_unknown(element),

            Type::Map(key, value) => Self::contains_unknown(key) || Self::contains_unknown(value),

            Type::Tuple(elements) => elements.iter().any(Self::contains_unknown),

            Type::GenericEnum { arguments, .. } => arguments.iter().any(Self::contains_unknown),

            _ => false,
        }
    }

    /// Determine whether a type can be stored in a set.
    pub(super) fn is_valid_set_element_type(ty: &Type) -> bool {
        matches!(ty, Type::String | Type::Int | Type::Bool | Type::Char)
    }

    /// Determine whether a type can be used as a map key.
    pub(super) fn is_valid_map_key_type(ty: &Type) -> bool {
        matches!(ty, Type::String | Type::Int | Type::Bool | Type::Char)
    }

    pub(super) fn are_numeric_compatible(left: &Type, right: &Type) -> bool {
        Self::is_numeric(left) && Self::is_numeric(right)
    }

    /// Determine whether a type is numeric.
    pub(super) fn is_numeric(ty: &Type) -> bool {
        matches!(ty, Type::Int | Type::Float)
    }
}
