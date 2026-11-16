// src/semantics/enums.rs

use crate::ast::nodes::*;
use crate::source::SourceSpan;

use super::analyzer::Analyzer;
use super::errors::{SemanticError, SemanticResult};
use super::types::Type;

use std::collections::HashMap;

impl Analyzer {
    /// Analyze a qualified enum constructor such as Option.Some(42).
    pub(super) fn analyze_enum_constructor(
        &mut self,
        name: &str,
        arguments: &[SpannedExpression],
        expected_type: Option<&Type>,
        span: SourceSpan,
    ) -> SemanticResult<Type> {
        let (enum_name, variant_name) =
            name.split_once('.')
                .ok_or_else(|| SemanticError::UndefinedFunction {
                    name: name.to_string(),
                    span,
                })?;

        let definition =
            self.enums
                .get(enum_name)
                .cloned()
                .ok_or_else(|| SemanticError::UndefinedFunction {
                    name: name.to_string(),
                    span,
                })?;

        let payload_types = definition
            .variants
            .get(variant_name)
            .cloned()
            .ok_or_else(|| SemanticError::UnsupportedExpression {
                expression: format!("Enum '{}' has no variant '{}'", enum_name, variant_name),
                span,
            })?;

        if arguments.len() != payload_types.len() {
            return Err(SemanticError::ArgumentCountMismatch {
                function: name.to_string(),
                expected: payload_types.len(),
                found: arguments.len(),
                span,
            });
        }

        let expected_arguments = match expected_type {
            Some(Type::GenericEnum {
                name: expected_name,
                arguments: concrete_arguments,
            }) if expected_name == enum_name => {
                if concrete_arguments.len() != definition.type_parameters.len() {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Generic enum '{}' expects {} type argument(s), found {}",
                            enum_name,
                            definition.type_parameters.len(),
                            concrete_arguments.len()
                        ),
                        span,
                    });
                }

                Some(concrete_arguments.clone())
            }

            Some(Type::Enum(expected_name)) if expected_name == enum_name => {
                if !definition.type_parameters.is_empty() {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Generic enum '{}' requires concrete type arguments",
                            enum_name
                        ),
                        span,
                    });
                }

                Some(Vec::new())
            }

            Some(expected) => {
                return Err(SemanticError::TypeMismatch {
                    expected: expected.clone(),
                    found: if definition.type_parameters.is_empty() {
                        Type::Enum(enum_name.to_string())
                    } else {
                        Type::GenericEnum {
                            name: enum_name.to_string(),
                            arguments: Vec::new(),
                        }
                    },
                    span,
                });
            }

            None => None,
        };

        let mut substitutions: HashMap<String, Type> = HashMap::new();

        // First, use the expected result type when one is available.
        if let Some(concrete_arguments) = &expected_arguments {
            for (parameter, argument) in definition
                .type_parameters
                .iter()
                .zip(concrete_arguments.iter())
            {
                substitutions.insert(parameter.clone(), argument.clone());
            }
        }

        // Analyze each constructor argument and infer generic parameters
        // that were not already supplied by the expected result type.
        for (argument, annotation) in arguments.iter().zip(payload_types.iter()) {
            let expected_payload = self.try_resolve_constructor_payload(
                annotation,
                &substitutions,
                &definition.type_parameters,
            )?;

            let found_type = match expected_payload {
                Some(expected_payload) => {
                    self.analyze_expression_with_expected(argument, &expected_payload)?
                }

                None => self.analyze_expression(argument)?,
            };

            Self::infer_constructor_type_parameters(
                annotation,
                &found_type,
                &definition.type_parameters,
                &mut substitutions,
            )?;

            if let Some(expected_payload) = self.try_resolve_constructor_payload(
                annotation,
                &substitutions,
                &definition.type_parameters,
            )? {
                Self::check_type_compatibility(&expected_payload, &found_type, argument.span)?;
            }
        }

        // Every generic parameter must have a concrete type.
        let mut concrete_arguments = Vec::with_capacity(definition.type_parameters.len());

        for parameter in &definition.type_parameters {
            let argument = substitutions.get(parameter).cloned().ok_or_else(|| {
                SemanticError::UnsupportedExpression {
                    expression: format!(
                        "Cannot infer generic parameter '{}' for enum constructor '{}'. \
                        Provide an explicit type annotation.",
                        parameter, name
                    ),
                    span,
                }
            })?;

            if matches!(argument, Type::Void | Type::Unknown) {
                return Err(SemanticError::UnsupportedExpression {
                    expression: format!(
                        "Invalid inferred type for generic parameter '{}' in '{}'",
                        parameter, name
                    ),
                    span,
                });
            }

            concrete_arguments.push(argument);
        }

        if definition.type_parameters.is_empty() {
            Ok(Type::Enum(enum_name.to_string()))
        } else {
            Ok(Type::GenericEnum {
                name: enum_name.to_string(),
                arguments: concrete_arguments,
            })
        }
    }

    /// Analyze a unit enum constructor such as Direction.North or Option.None.
    pub(super) fn analyze_enum_unit_constructor(
        &self,
        enum_name: &str,
        variant_name: &str,
        expected_type: Option<&Type>,
        span: SourceSpan,
    ) -> SemanticResult<Type> {
        let definition =
            self.enums
                .get(enum_name)
                .ok_or_else(|| SemanticError::UnsupportedExpression {
                    expression: format!("Unknown enum '{}'", enum_name),
                    span,
                })?;

        let payload = definition.variants.get(variant_name).ok_or_else(|| {
            SemanticError::UnsupportedExpression {
                expression: format!("Enum '{}' has no variant '{}'", enum_name, variant_name),
                span,
            }
        })?;

        if !payload.is_empty() {
            return Err(SemanticError::UnsupportedExpression {
                expression: format!(
                    "Variant '{}.{}' requires {} payload value(s)",
                    enum_name,
                    variant_name,
                    payload.len()
                ),
                span,
            });
        }

        if definition.type_parameters.is_empty() {
            let result = Type::Enum(enum_name.to_string());

            if let Some(expected) = expected_type {
                Self::check_type_compatibility(expected, &result, span)?;
            }

            return Ok(result);
        }

        match expected_type {
            Some(Type::GenericEnum { name, arguments })
                if name == enum_name && arguments.len() == definition.type_parameters.len() =>
            {
                Ok(Type::GenericEnum {
                    name: name.clone(),
                    arguments: arguments.clone(),
                })
            }

            _ => Err(SemanticError::UnsupportedExpression {
                expression: format!(
                    "Generic enum constructor '{}.{}' requires an expected concrete type",
                    enum_name, variant_name
                ),
                span,
            }),
        }
    }

    /// Resolve a payload annotation when all referenced generic parameters
    /// have concrete substitutions.
    pub(super) fn try_resolve_constructor_payload(
        &self,
        annotation: &SpannedTypeAnnotation,
        parameters: &HashMap<String, Type>,
        type_parameters: &[String],
    ) -> SemanticResult<Option<Type>> {
        let span = annotation.span;

        match &annotation.node {
            TypeAnnotation::Named(name) => {
                if let Some(ty) = parameters.get(name) {
                    Ok(Some(ty.clone()))
                } else if type_parameters.contains(name) {
                    Ok(None)
                } else {
                    Ok(Some(self.annotation_to_type(annotation)?))
                }
            }

            TypeAnnotation::Array(element) => {
                let Some(element_type) =
                    self.try_resolve_constructor_payload(element, parameters, type_parameters)?
                else {
                    return Ok(None);
                };

                Ok(Some(Type::Array(Box::new(element_type))))
            }

            TypeAnnotation::Tuple(elements) => {
                let mut resolved = Vec::with_capacity(elements.len());

                for element in elements {
                    let Some(element_type) =
                        self.try_resolve_constructor_payload(element, parameters, type_parameters)?
                    else {
                        return Ok(None);
                    };

                    resolved.push(element_type);
                }

                Ok(Some(Type::Tuple(resolved)))
            }

            TypeAnnotation::Map(key, value) => {
                let Some(key_type) =
                    self.try_resolve_constructor_payload(key, parameters, type_parameters)?
                else {
                    return Ok(None);
                };

                let Some(value_type) =
                    self.try_resolve_constructor_payload(value, parameters, type_parameters)?
                else {
                    return Ok(None);
                };

                Ok(Some(Type::Map(Box::new(key_type), Box::new(value_type))))
            }

            TypeAnnotation::Set(element) => {
                let Some(element_type) =
                    self.try_resolve_constructor_payload(element, parameters, type_parameters)?
                else {
                    return Ok(None);
                };

                Ok(Some(Type::Set(Box::new(element_type))))
            }

            TypeAnnotation::Generic { name, arguments } => {
                let definition =
                    self.enums
                        .get(name)
                        .ok_or_else(|| SemanticError::UnsupportedExpression {
                            expression: format!("Unknown generic enum '{}'", name),
                            span,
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

                let mut resolved = Vec::with_capacity(arguments.len());

                for argument in arguments {
                    let Some(argument_type) = self.try_resolve_constructor_payload(
                        argument,
                        parameters,
                        type_parameters,
                    )?
                    else {
                        return Ok(None);
                    };

                    resolved.push(argument_type);
                }

                Ok(Some(Type::GenericEnum {
                    name: name.clone(),
                    arguments: resolved,
                }))
            }

            _ => Ok(Some(self.annotation_to_type(annotation)?)),
        }
    }

    /// Infer generic enum parameters by matching a payload annotation
    /// against the actual type of its constructor argument.
    pub(super) fn infer_constructor_type_parameters(
        annotation: &SpannedTypeAnnotation,
        actual: &Type,
        type_parameters: &[String],
        inferred: &mut HashMap<String, Type>,
    ) -> SemanticResult<()> {
        let span = annotation.span;

        match &annotation.node {
            TypeAnnotation::Named(name) if type_parameters.contains(name) => {
                if let Some(previous) = inferred.get(name) {
                    Self::check_type_compatibility(previous, actual, span)?;
                } else {
                    if matches!(actual, Type::Void | Type::Unknown) {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "Cannot infer generic parameter '{}' from {:?}",
                                name, actual
                            ),
                            span,
                        });
                    }

                    inferred.insert(name.clone(), actual.clone());
                }

                Ok(())
            }

            TypeAnnotation::Array(element) => match actual {
                Type::Array(actual_element) => Self::infer_constructor_type_parameters(
                    element,
                    actual_element,
                    type_parameters,
                    inferred,
                ),

                found => Err(SemanticError::TypeMismatch {
                    expected: Type::Array(Box::new(Type::Unknown)),
                    found: found.clone(),
                    span,
                }),
            },

            TypeAnnotation::Tuple(elements) => match actual {
                Type::Tuple(actual_elements) if elements.len() == actual_elements.len() => {
                    for (expected, found) in elements.iter().zip(actual_elements.iter()) {
                        Self::infer_constructor_type_parameters(
                            expected,
                            found,
                            type_parameters,
                            inferred,
                        )?;
                    }

                    Ok(())
                }

                found => Err(SemanticError::TypeMismatch {
                    expected: Type::Tuple(vec![Type::Unknown; elements.len()]),
                    found: found.clone(),
                    span,
                }),
            },

            TypeAnnotation::Map(key, value) => match actual {
                Type::Map(actual_key, actual_value) => {
                    Self::infer_constructor_type_parameters(
                        key,
                        actual_key,
                        type_parameters,
                        inferred,
                    )?;

                    Self::infer_constructor_type_parameters(
                        value,
                        actual_value,
                        type_parameters,
                        inferred,
                    )
                }

                found => Err(SemanticError::TypeMismatch {
                    expected: Type::Map(Box::new(Type::Unknown), Box::new(Type::Unknown)),
                    found: found.clone(),
                    span,
                }),
            },

            TypeAnnotation::Set(element) => match actual {
                Type::Set(actual_element) => Self::infer_constructor_type_parameters(
                    element,
                    actual_element,
                    type_parameters,
                    inferred,
                ),

                found => Err(SemanticError::TypeMismatch {
                    expected: Type::Set(Box::new(Type::Unknown)),
                    found: found.clone(),
                    span,
                }),
            },

            TypeAnnotation::Generic { name, arguments } => match actual {
                Type::GenericEnum {
                    name: actual_name,
                    arguments: actual_arguments,
                } if name == actual_name && arguments.len() == actual_arguments.len() => {
                    for (expected, found) in arguments.iter().zip(actual_arguments.iter()) {
                        Self::infer_constructor_type_parameters(
                            expected,
                            found,
                            type_parameters,
                            inferred,
                        )?;
                    }

                    Ok(())
                }

                found => Err(SemanticError::UnsupportedExpression {
                    expression: format!(
                        "Expected payload of generic enum '{}', found {:?}",
                        name, found
                    ),
                    span,
                }),
            },

            _ => {
                // This annotation contains no generic parameter to infer.
                // Its concrete type is checked by the caller.
                Ok(())
            }
        }
    }
}
