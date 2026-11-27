use crate::ast::nodes::*;
use crate::source::SourceSpan;

use super::analyzer::Analyzer;
use super::errors::{SemanticError, SemanticResult};
use super::types::Type;

impl Analyzer {
    /// Converts a dotted identifier/field-access expression into its
    /// fully qualified name.
    ///
    /// Examples:
    /// - Status                 -> "Status"
    /// - shared.Status          -> "shared.Status"
    /// - shared.Status.Active   -> "shared.Status.Active"
    fn dotted_expression_name(expression: &SpannedExpression) -> Option<String> {
        match &expression.node {
            Expression::Identifier(name) => Some(name.clone()),

            Expression::FieldAccess { object, field } => {
                let prefix = Self::dotted_expression_name(object)?;
                Some(format!("{}.{}", prefix, field))
            }

            _ => None,
        }
    }

    /// Determines whether a dotted call refers to an enum constructor.
    ///
    /// Examples:
    /// - Result.Ok(...)  -> enum constructor
    /// - math.add(...)   -> qualified function call
    fn is_enum_constructor_call(&self, name: &str) -> bool {
        let Some((enum_name, _)) = name.rsplit_once('.') else {
            return false;
        };

        self.get_enum_definition(enum_name).is_some()
    }

    /// Analyzes a function call using a signature registered
    /// in another module.
    ///
    /// The caller's analyzer evaluates the arguments in its own
    /// scope, while the supplied signature belongs to the
    /// original declaring module.
    pub(super) fn analyze_external_function_call(
        &mut self,
        function_name: &str,
        signature: &super::types::FunctionSignature,
        arguments: &[SpannedExpression],
        span: crate::source::SourceSpan,
    ) -> SemanticResult<Type> {
        if arguments.len() != signature.parameters.len() {
            return Err(SemanticError::ArgumentCountMismatch {
                function: function_name.to_string(),
                expected: signature.parameters.len(),
                found: arguments.len(),
                span,
            });
        }

        for (argument, expected_type) in arguments.iter().zip(&signature.parameters) {
            let found_type = self.analyze_expression_with_expected(argument, expected_type)?;

            Self::check_type_compatibility(expected_type, &found_type, argument.span)?;
        }

        Ok(signature.return_type.clone())
    }

    /// Infer and validate the type of a set literal.
    pub(super) fn analyze_set_literal(
        &mut self,
        elements: &[SpannedExpression],
        span: SourceSpan,
    ) -> SemanticResult<Type> {
        let Some(first_element) = elements.first() else {
            return Err(SemanticError::UnsupportedExpression {
                expression: "Cannot infer the element type of an empty set".into(),
                span,
            });
        };

        let element_type = self.analyze_expression(first_element)?;

        if !Self::is_valid_set_element_type(&element_type) {
            return Err(SemanticError::UnsupportedExpression {
                expression: format!("Invalid set element type: {:?}", element_type),
                span: first_element.span,
            });
        }

        for element in elements.iter().skip(1) {
            let found_type = self.analyze_expression(element)?;

            if found_type != element_type {
                return Err(SemanticError::TypeMismatch {
                    expected: element_type.clone(),
                    found: found_type,
                    span: element.span,
                });
            }
        }

        Ok(Type::Set(Box::new(element_type)))
    }

    /// Infer and validate the type of a map literal.
    pub(super) fn analyze_map_literal(
        &mut self,
        entries: &[(SpannedExpression, SpannedExpression)],
        span: SourceSpan,
    ) -> SemanticResult<Type> {
        let Some((first_key, first_value)) = entries.first() else {
            return Err(SemanticError::UnsupportedExpression {
                expression: "Cannot infer the types of an empty map".into(),
                span,
            });
        };

        let key_type = self.analyze_expression(first_key)?;
        let value_type = self.analyze_expression(first_value)?;

        if !Self::is_valid_map_key_type(&key_type) {
            return Err(SemanticError::UnsupportedExpression {
                expression: format!("Invalid map key type: {:?}", key_type),
                span: first_key.span,
            });
        }

        if matches!(value_type, Type::Void | Type::Unknown) {
            return Err(SemanticError::UnsupportedExpression {
                expression: "Invalid map value type".into(),
                span: first_value.span,
            });
        }

        for (key, value) in entries.iter().skip(1) {
            let found_key_type = self.analyze_expression(key)?;
            let found_value_type = self.analyze_expression(value)?;

            Self::check_type_compatibility(&key_type, &found_key_type, key.span)?;
            Self::check_type_compatibility(&value_type, &found_value_type, value.span)?;
        }

        Ok(Type::Map(Box::new(key_type), Box::new(value_type)))
    }

    /// Analyze an expression using an optional expected result type.
    ///
    /// The expected type is particularly important for generic enum
    /// constructors whose variants do not contain every type parameter.
    pub(super) fn analyze_expression_with_expected(
        &mut self,
        expression: &SpannedExpression,
        expected_type: &Type,
    ) -> SemanticResult<Type> {
        match &expression.node {
            Expression::Call { name, arguments } if self.is_enum_constructor_call(name) => {
                self.analyze_enum_constructor(name, arguments, Some(expected_type), expression.span)
            }

            Expression::FieldAccess { object, field } => {
                if let Some(enum_name) = Self::dotted_expression_name(object) {
                    if self.get_enum_definition(&enum_name).is_some() {
                        return self.analyze_enum_unit_constructor(
                            &enum_name,
                            field,
                            Some(expected_type),
                            expression.span,
                        );
                    }
                }

                self.analyze_expression(expression)
            }

            _ => self.analyze_expression(expression),
        }
    }

    /// Determine the semantic type of an expression.
    pub(super) fn analyze_expression(
        &mut self,
        expression: &SpannedExpression,
    ) -> SemanticResult<Type> {
        let span = expression.span;

        match &expression.node {
            Expression::StringLiteral(_) => Ok(Type::String),

            Expression::InterpolatedString(segments) => {
                for segment in segments {
                    if let StringSegment::Expression(inner_expression) = &segment.node {
                        let ty = self.analyze_expression(inner_expression)?;

                        if ty == Type::Void {
                            return Err(SemanticError::UnsupportedExpression {
                                expression: "Cannot interpolate a void expression".into(),
                                span: inner_expression.span,
                            });
                        }
                    }
                }

                Ok(Type::String)
            }

            Expression::IntegerLiteral(_) => Ok(Type::Int),

            Expression::FloatLiteral(_) => Ok(Type::Float),

            Expression::BooleanLiteral(_) => Ok(Type::Bool),

            Expression::CharacterLiteral(_) => Ok(Type::Char),

            Expression::StructLiteral { name, fields } => {
                let expected_fields =
                    self.get_struct_definition(name).cloned().ok_or_else(|| {
                        SemanticError::UnsupportedExpression {
                            expression: format!("Unknown struct type '{}'", name),
                            span,
                        }
                    })?;

                let mut supplied_fields = std::collections::HashSet::new();

                for field in fields {
                    if !supplied_fields.insert(field.node.name.clone()) {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "Field '{}' is initialized more than once in '{}'",
                                field.node.name, name
                            ),
                            span: field.span,
                        });
                    }

                    let expected_type = expected_fields.get(&field.node.name).ok_or_else(|| {
                        SemanticError::UnsupportedExpression {
                            expression: format!(
                                "Struct '{}' has no field '{}'",
                                name, field.node.name
                            ),
                            span: field.span,
                        }
                    })?;

                    let found_type = self.analyze_expression(&field.node.value)?;

                    Self::check_type_compatibility(
                        expected_type,
                        &found_type,
                        field.node.value.span,
                    )?;
                }

                for expected_name in expected_fields.keys() {
                    if !supplied_fields.contains(expected_name) {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "Missing field '{}' when constructing '{}'",
                                expected_name, name
                            ),
                            span,
                        });
                    }
                }

                Ok(Type::Struct(name.clone()))
            }

            Expression::FieldAccess { object, field } => {
                // Enum variants use the same dotted syntax as struct field access:
                // Direction.North
                // shared.Direction.North
                if let Some(enum_name) = Self::dotted_expression_name(object) {
                    if self.get_enum_definition(&enum_name).is_some() {
                        return self.analyze_enum_unit_constructor(&enum_name, field, None, span);
                    }
                }

                let object_type = self.analyze_expression(object)?;

                match object_type {
                    Type::Struct(struct_name) => self
                        .get_struct_definition(&struct_name)
                        .and_then(|layout| layout.get(field))
                        .cloned()
                        .ok_or_else(|| SemanticError::UnsupportedExpression {
                            expression: format!(
                                "Struct '{}' has no field '{}'",
                                struct_name, field
                            ),
                            span,
                        }),

                    found => Err(SemanticError::UnsupportedExpression {
                        expression: format!(
                            "Field access requires a struct or enum type, found {:?}",
                            found
                        ),
                        span,
                    }),
                }
            }

            Expression::NullLiteral => Ok(Type::Null),

            Expression::Print(inner_expression) => {
                let expression_type = self.analyze_expression(inner_expression)?;

                if expression_type == Type::Void {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "Cannot print a void expression".into(),
                        span: inner_expression.span,
                    });
                }

                Ok(Type::Void)
            }

            Expression::Array(elements) => {
                let Some(first_element) = elements.first() else {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "Cannot infer the element type of an empty array".into(),
                        span,
                    });
                };

                let element_type = self.analyze_expression(first_element)?;

                if element_type == Type::Void {
                    return Err(SemanticError::UnsupportedExpression {
                        expression: "An array cannot contain a void expression".into(),
                        span: first_element.span,
                    });
                }

                for element in elements.iter().skip(1) {
                    let found_type = self.analyze_expression(element)?;

                    if found_type != element_type {
                        return Err(SemanticError::TypeMismatch {
                            expected: element_type.clone(),
                            found: found_type,
                            span: element.span,
                        });
                    }
                }

                Ok(Type::Array(Box::new(element_type)))
            }

            Expression::Map(entries) => self.analyze_map_literal(entries, span),

            Expression::Set(elements) => self.analyze_set_literal(elements, span),

            Expression::Index { collection, index } => {
                let collection_type = self.analyze_expression(collection)?;
                let index_type = self.analyze_expression(index)?;

                match collection_type {
                    Type::Array(element_type) => {
                        if index_type != Type::Int {
                            return Err(SemanticError::TypeMismatch {
                                expected: Type::Int,
                                found: index_type,
                                span: index.span,
                            });
                        }

                        Ok(*element_type)
                    }

                    Type::Map(key_type, value_type) => {
                        Self::check_type_compatibility(&key_type, &index_type, index.span)?;

                        Ok(*value_type)
                    }

                    found => Err(SemanticError::UnsupportedExpression {
                        expression: format!("Indexing requires an array or map, found {:?}", found),
                        span: collection.span,
                    }),
                }
            }

            Expression::Tuple(elements) => {
                let mut element_types = Vec::with_capacity(elements.len());

                for element in elements {
                    let element_type = self.analyze_expression(element)?;

                    if element_type == Type::Void {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: "A tuple cannot contain a void expression".into(),
                            span: element.span,
                        });
                    }

                    element_types.push(element_type);
                }

                Ok(Type::Tuple(element_types))
            }

            Expression::TupleIndex { tuple, index } => {
                let tuple_type = self.analyze_expression(tuple)?;

                match tuple_type {
                    Type::Tuple(element_types) => {
                        element_types.get(*index).cloned().ok_or_else(|| {
                            SemanticError::UnsupportedExpression {
                                expression: format!(
                                    "Tuple index {} is out of bounds for a tuple with {} elements",
                                    index,
                                    element_types.len()
                                ),
                                span,
                            }
                        })
                    }

                    found => Err(SemanticError::UnsupportedExpression {
                        expression: format!("Tuple indexing requires a tuple, found {:?}", found),
                        span: tuple.span,
                    }),
                }
            }

            Expression::Match { value, arms } => self.analyze_match_expression(value, arms, span),

            Expression::Identifier(name) => {
                self.lookup_variable(name)
                    .ok_or_else(|| SemanticError::UndeclaredVariable {
                        name: name.clone(),
                        span,
                    })
            }

            Expression::Call { name, arguments } => {
                if self.is_enum_constructor_call(name) {
                    self.analyze_enum_constructor(name, arguments, None, span)
                } else {
                    self.analyze_function_call(name, arguments, span)
                }
            }

            Expression::Binary {
                left,
                operator,
                right,
            } => {
                let left_type = self.analyze_expression(left)?;
                let right_type = self.analyze_expression(right)?;

                self.analyze_binary_operator(operator, left_type, right_type, span)
            }

            Expression::Unary { operator, operand } => {
                let operand_type = self.analyze_expression(operand)?;

                match operator {
                    UnaryOperator::Negate => {
                        if Self::is_numeric(&operand_type) {
                            Ok(operand_type)
                        } else {
                            Err(SemanticError::UnsupportedExpression {
                                expression: format!(
                                    "Unary negation requires a numeric operand, found {:?}",
                                    operand_type
                                ),
                                span,
                            })
                        }
                    }

                    UnaryOperator::Not => {
                        if operand_type == Type::Bool {
                            Ok(Type::Bool)
                        } else {
                            Err(SemanticError::TypeMismatch {
                                expected: Type::Bool,
                                found: operand_type,
                                span: operand.span,
                            })
                        }
                    }
                }
            }
        }
    }

    /// Validate a function call and determine its return type.
    pub(super) fn analyze_function_call(
        &mut self,
        name: &str,
        arguments: &[SpannedExpression],
        call_span: SourceSpan,
    ) -> SemanticResult<Type> {
        if let Some(signature) = self.external_functions.get(name).cloned() {
            return self.analyze_external_function_call(name, &signature, arguments, call_span);
        }

        match name {
            "push" => {
                if arguments.len() != 2 {
                    return Err(SemanticError::ArgumentCountMismatch {
                        function: name.to_string(),
                        expected: 2,
                        found: arguments.len(),
                        span: call_span,
                    });
                }

                let array_name = match &arguments[0].node {
                    Expression::Identifier(name) => name,
                    _ => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: "push requires a variable as its first argument".into(),
                            span: arguments[0].span,
                        });
                    }
                };

                let array_type = self.lookup_variable(array_name).ok_or_else(|| {
                    SemanticError::UndeclaredVariable {
                        name: array_name.clone(),
                        span: arguments[0].span,
                    }
                })?;

                let element_type = match array_type {
                    Type::Array(element_type) => *element_type,
                    found => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!("push requires an array, found {:?}", found),
                            span: arguments[0].span,
                        });
                    }
                };

                let value_type = self.analyze_expression(&arguments[1])?;

                Self::check_type_compatibility(&element_type, &value_type, arguments[1].span)?;

                Ok(Type::Void)
            }

            "insert" | "remove" => {
                if arguments.len() != 2 {
                    return Err(SemanticError::ArgumentCountMismatch {
                        function: name.to_string(),
                        expected: 2,
                        found: arguments.len(),
                        span: call_span,
                    });
                }

                let set_name = match &arguments[0].node {
                    Expression::Identifier(name) => name,
                    _ => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "{} requires a set variable as its first argument",
                                name
                            ),
                            span: arguments[0].span,
                        });
                    }
                };

                let set_type = self.lookup_variable(set_name).ok_or_else(|| {
                    SemanticError::UndeclaredVariable {
                        name: set_name.clone(),
                        span: arguments[0].span,
                    }
                })?;

                let element_type = match set_type {
                    Type::Set(element_type) => *element_type,
                    found => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!("{} requires a set, found {:?}", name, found),
                            span: arguments[0].span,
                        });
                    }
                };

                let value_type = self.analyze_expression(&arguments[1])?;

                Self::check_type_compatibility(&element_type, &value_type, arguments[1].span)?;

                if name == "insert" {
                    Ok(Type::Void)
                } else {
                    Ok(Type::Bool)
                }
            }

            "union" | "intersection" | "difference" => {
                if arguments.len() != 2 {
                    return Err(SemanticError::ArgumentCountMismatch {
                        function: name.to_string(),
                        expected: 2,
                        found: arguments.len(),
                        span: call_span,
                    });
                }

                let left_type = self.analyze_expression(&arguments[0])?;
                let right_type = self.analyze_expression(&arguments[1])?;

                let left_element_type = match left_type {
                    Type::Set(element_type) => *element_type,
                    found => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "{} requires sets as arguments, found {:?}",
                                name, found
                            ),
                            span: arguments[0].span,
                        });
                    }
                };

                let right_element_type = match right_type {
                    Type::Set(element_type) => *element_type,
                    found => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "{} requires sets as arguments, found {:?}",
                                name, found
                            ),
                            span: arguments[1].span,
                        });
                    }
                };

                Self::check_type_compatibility(
                    &left_element_type,
                    &right_element_type,
                    arguments[1].span,
                )?;

                Ok(Type::Set(Box::new(left_element_type)))
            }

            "pop" => {
                if arguments.len() != 1 {
                    return Err(SemanticError::ArgumentCountMismatch {
                        function: name.to_string(),
                        expected: 1,
                        found: arguments.len(),
                        span: call_span,
                    });
                }

                let array_name = match &arguments[0].node {
                    Expression::Identifier(name) => name,
                    _ => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: "pop requires a variable as its first argument".into(),
                            span: arguments[0].span,
                        });
                    }
                };

                let array_type = self.lookup_variable(array_name).ok_or_else(|| {
                    SemanticError::UndeclaredVariable {
                        name: array_name.clone(),
                        span: arguments[0].span,
                    }
                })?;

                match array_type {
                    Type::Array(element_type) => Ok(*element_type),
                    found => Err(SemanticError::UnsupportedExpression {
                        expression: format!("pop requires an array, found {:?}", found),
                        span: arguments[0].span,
                    }),
                }
            }

            "delete" => {
                if arguments.len() != 2 {
                    return Err(SemanticError::ArgumentCountMismatch {
                        function: name.to_string(),
                        expected: 2,
                        found: arguments.len(),
                        span: call_span,
                    });
                }

                // Deletion must mutate an existing map variable.
                let map_name = match &arguments[0].node {
                    Expression::Identifier(name) => name,
                    _ => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: "delete requires a map variable as its first argument"
                                .into(),
                            span: arguments[0].span,
                        });
                    }
                };

                let map_type = self.lookup_variable(map_name).ok_or_else(|| {
                    SemanticError::UndeclaredVariable {
                        name: map_name.clone(),
                        span: arguments[0].span,
                    }
                })?;

                let key_type = match map_type {
                    Type::Map(key_type, _) => *key_type,
                    found => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!("delete requires a map, found {:?}", found),
                            span: arguments[0].span,
                        });
                    }
                };

                let found_key_type = self.analyze_expression(&arguments[1])?;

                Self::check_type_compatibility(&key_type, &found_key_type, arguments[1].span)?;

                Ok(Type::Bool)
            }

            "contains" => {
                if arguments.len() != 2 {
                    return Err(SemanticError::ArgumentCountMismatch {
                        function: name.to_string(),
                        expected: 2,
                        found: arguments.len(),
                        span: call_span,
                    });
                }

                let collection_type = self.analyze_expression(&arguments[0])?;

                let element_type = match collection_type {
                    Type::Array(element_type) | Type::Set(element_type) => *element_type,
                    found => {
                        return Err(SemanticError::UnsupportedExpression {
                            expression: format!(
                                "contains requires an array or set as its first argument, found {:?}",
                                found
                            ),
                            span: arguments[0].span,
                        });
                    }
                };

                let value_type = self.analyze_expression(&arguments[1])?;

                Self::check_type_compatibility(&element_type, &value_type, arguments[1].span)?;

                Ok(Type::Bool)
            }

            _ => {
                let signature = self.functions.get(name).cloned().ok_or_else(|| {
                    SemanticError::UndefinedFunction {
                        name: name.to_string(),
                        span: call_span,
                    }
                })?;

                if arguments.len() != signature.parameters.len() {
                    return Err(SemanticError::ArgumentCountMismatch {
                        function: name.to_string(),
                        expected: signature.parameters.len(),
                        found: arguments.len(),
                        span: call_span,
                    });
                }

                for (argument, expected_type) in arguments.iter().zip(signature.parameters.iter()) {
                    let found_type = self.analyze_expression(argument)?;

                    Self::check_type_compatibility(expected_type, &found_type, argument.span)?;
                }

                Ok(signature.return_type)
            }
        }
    }
}
