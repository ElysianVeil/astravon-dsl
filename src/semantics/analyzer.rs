// src/semantics/analyzer.rs

use crate::ast::nodes::{Program, Statement};

pub use super::errors::SemanticError;
pub use super::types::{Symbol, Type};

use super::errors::SemanticResult;
use super::types::{EnumDefinition, FunctionSignature};

use std::collections::HashMap;

/// Semantic analyzer state.
pub struct Analyzer {
    /// Global variables.
    pub symbols: HashMap<String, Symbol>,

    /// Registered function signatures.
    pub(super) functions: HashMap<String, FunctionSignature>,
    pub(super) external_functions: HashMap<String, FunctionSignature>,

    /// Local variable scopes.
    pub(super) scopes: Vec<HashMap<String, Symbol>>,

    /// Return type of the function currently being analyzed.
    pub(super) current_return_type: Option<Type>,

    pub(super) loop_depth: usize,

    pub(super) structs: HashMap<String, HashMap<String, Type>>,

    pub(super) enums: HashMap<String, EnumDefinition>,

    pub(super) external_structs: HashMap<String, HashMap<String, Type>>,
    pub(super) external_enums: HashMap<String, EnumDefinition>,
}

impl Analyzer {
    /// Create a new semantic analyzer.
    pub fn new() -> Self {
        Self {
            symbols: HashMap::new(),
            functions: HashMap::new(),
            external_functions: HashMap::new(),
            scopes: Vec::new(),
            current_return_type: None,
            loop_depth: 0,
            structs: HashMap::new(),
            enums: HashMap::new(),
            external_structs: HashMap::new(),
            external_enums: HashMap::new(),
        }
    }

    /// Register declarations that establish the available types.
    pub(super) fn register_type_declarations(&mut self, program: &Program) -> SemanticResult<()> {
        self.register_enums(program)?;
        self.register_struct_names(program)?;

        Ok(())
    }

    /// Register declarations that depend on the available types.
    pub(super) fn register_dependent_declarations(
        &mut self,
        program: &Program,
    ) -> SemanticResult<()> {
        self.register_struct_fields(program)?;
        self.register_functions(program)?;

        Ok(())
    }

    /// Register all declarations for a single-module program.
    pub(super) fn register_program_declarations(
        &mut self,
        program: &Program,
    ) -> SemanticResult<()> {
        self.register_type_declarations(program)?;
        self.register_dependent_declarations(program)?;

        Ok(())
    }

    /// Performs semantic analysis on a complete single-module program.
    pub fn analyze_program(&mut self, program: &Program) -> SemanticResult<()> {
        self.register_program_declarations(program)?;
        self.analyze_registered_program(program)?;

        Ok(())
    }

    /// Analyzes a program whose declarations have already been registered.
    pub(super) fn analyze_registered_program(&mut self, program: &Program) -> SemanticResult<()> {
        // Analyze non-function statements first.
        for statement in &program.statements {
            if !matches!(&statement.node, Statement::Function { .. }) {
                self.analyze_statement(statement)?;
            }
        }

        // Analyze function bodies after declarations have been registered.
        for statement in &program.statements {
            if let Statement::Function {
                name,
                parameters,
                return_type,
                body,
                ..
            } = &statement.node
            {
                self.analyze_function(name, parameters, return_type, body, statement.span)?;
            }
        }

        Ok(())
    }

    /// Retrieve a struct definition from local or imported declarations.
    pub(super) fn get_struct_definition(&self, name: &str) -> Option<&HashMap<String, Type>> {
        self.structs
            .get(name)
            .or_else(|| self.external_structs.get(name))
    }

    /// Retrieve an enum definition from local or imported declarations.
    pub(super) fn get_enum_definition(&self, name: &str) -> Option<&EnumDefinition> {
        self.enums
            .get(name)
            .or_else(|| self.external_enums.get(name))
    }
}

impl Default for Analyzer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{Analyzer, SemanticError, Type};

    use crate::ast::nodes::BinaryOperator;
    use crate::source::{SourceLocation, SourceSpan};

    // ---------------------------------------------------------
    // Primitive type compatibility
    // ---------------------------------------------------------

    #[test]
    fn test_identical_primitive_types_are_compatible() {
        assert!(Analyzer::are_compatible(&Type::Int, &Type::Int));
        assert!(Analyzer::are_compatible(&Type::Float, &Type::Float));
        assert!(Analyzer::are_compatible(&Type::Bool, &Type::Bool));
        assert!(Analyzer::are_compatible(&Type::String, &Type::String));
        assert!(Analyzer::are_compatible(&Type::Char, &Type::Char));
        assert!(Analyzer::are_compatible(&Type::Null, &Type::Null));
        assert!(Analyzer::are_compatible(&Type::Void, &Type::Void));
    }

    #[test]
    fn test_different_primitive_types_are_incompatible() {
        assert!(!Analyzer::are_compatible(&Type::Int, &Type::Float));
        assert!(!Analyzer::are_compatible(&Type::Int, &Type::Bool));
        assert!(!Analyzer::are_compatible(&Type::String, &Type::Char));
        assert!(!Analyzer::are_compatible(&Type::Bool, &Type::Null));
    }

    // ---------------------------------------------------------
    // Unknown type rejection
    // ---------------------------------------------------------

    #[test]
    fn test_unknown_is_never_compatible() {
        assert!(!Analyzer::are_compatible(&Type::Unknown, &Type::Unknown));

        assert!(!Analyzer::are_compatible(&Type::Unknown, &Type::Int));

        assert!(!Analyzer::are_compatible(&Type::Float, &Type::Unknown));
    }

    // ---------------------------------------------------------
    // Array compatibility
    // ---------------------------------------------------------

    #[test]
    fn test_identical_array_types_are_compatible() {
        let left = Type::Array(Box::new(Type::Int));
        let right = Type::Array(Box::new(Type::Int));

        assert!(Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_different_array_element_types_are_incompatible() {
        let left = Type::Array(Box::new(Type::Int));
        let right = Type::Array(Box::new(Type::Float));

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_nested_array_types_are_checked_recursively() {
        let left = Type::Array(Box::new(Type::Array(Box::new(Type::Int))));

        let right = Type::Array(Box::new(Type::Array(Box::new(Type::Int))));

        let incompatible = Type::Array(Box::new(Type::Array(Box::new(Type::Float))));

        assert!(Analyzer::are_compatible(&left, &right));
        assert!(!Analyzer::are_compatible(&left, &incompatible));
    }

    #[test]
    fn test_array_with_unknown_element_is_incompatible() {
        let left = Type::Array(Box::new(Type::Unknown));
        let right = Type::Array(Box::new(Type::Unknown));

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    // ---------------------------------------------------------
    // Tuple compatibility
    // ---------------------------------------------------------

    #[test]
    fn test_identical_tuple_types_are_compatible() {
        let left = Type::Tuple(vec![Type::Int, Type::String, Type::Bool]);

        let right = Type::Tuple(vec![Type::Int, Type::String, Type::Bool]);

        assert!(Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_different_tuple_lengths_are_incompatible() {
        let left = Type::Tuple(vec![Type::Int, Type::String]);

        let right = Type::Tuple(vec![Type::Int]);

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_different_tuple_element_types_are_incompatible() {
        let left = Type::Tuple(vec![Type::Int, Type::String]);

        let right = Type::Tuple(vec![Type::Int, Type::Float]);

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_tuple_with_nested_unknown_is_incompatible() {
        let left = Type::Tuple(vec![Type::Int, Type::Array(Box::new(Type::Unknown))]);

        let right = Type::Tuple(vec![Type::Int, Type::Array(Box::new(Type::Unknown))]);

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    // ---------------------------------------------------------
    // Map compatibility
    // ---------------------------------------------------------

    #[test]
    fn test_identical_map_types_are_compatible() {
        let left = Type::Map(Box::new(Type::String), Box::new(Type::Int));

        let right = Type::Map(Box::new(Type::String), Box::new(Type::Int));

        assert!(Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_different_map_key_types_are_incompatible() {
        let left = Type::Map(Box::new(Type::String), Box::new(Type::Int));

        let right = Type::Map(Box::new(Type::Int), Box::new(Type::Int));

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_different_map_value_types_are_incompatible() {
        let left = Type::Map(Box::new(Type::String), Box::new(Type::Int));

        let right = Type::Map(Box::new(Type::String), Box::new(Type::Float));

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_map_with_unknown_component_is_incompatible() {
        let left = Type::Map(Box::new(Type::String), Box::new(Type::Unknown));

        let right = Type::Map(Box::new(Type::String), Box::new(Type::Unknown));

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    // ---------------------------------------------------------
    // Set compatibility
    // ---------------------------------------------------------

    #[test]
    fn test_identical_set_types_are_compatible() {
        let left = Type::Set(Box::new(Type::Int));
        let right = Type::Set(Box::new(Type::Int));

        assert!(Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_different_set_element_types_are_incompatible() {
        let left = Type::Set(Box::new(Type::Int));
        let right = Type::Set(Box::new(Type::String));

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    // ---------------------------------------------------------
    // Struct and enum compatibility
    // ---------------------------------------------------------

    #[test]
    fn test_struct_types_require_identical_names() {
        let left = Type::Struct("Person".into());
        let right = Type::Struct("Person".into());
        let different = Type::Struct("Employee".into());

        assert!(Analyzer::are_compatible(&left, &right));
        assert!(!Analyzer::are_compatible(&left, &different));
    }

    #[test]
    fn test_enum_types_require_identical_names() {
        let left = Type::Enum("Status".into());
        let right = Type::Enum("Status".into());
        let different = Type::Enum("Direction".into());

        assert!(Analyzer::are_compatible(&left, &right));
        assert!(!Analyzer::are_compatible(&left, &different));
    }

    // ---------------------------------------------------------
    // Generic enum compatibility
    // ---------------------------------------------------------

    #[test]
    fn test_identical_generic_enum_types_are_compatible() {
        let left = Type::GenericEnum {
            name: "Option".into(),
            arguments: vec![Type::Int],
        };

        let right = Type::GenericEnum {
            name: "Option".into(),
            arguments: vec![Type::Int],
        };

        assert!(Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_generic_enum_names_must_match() {
        let left = Type::GenericEnum {
            name: "Option".into(),
            arguments: vec![Type::Int],
        };

        let right = Type::GenericEnum {
            name: "Result".into(),
            arguments: vec![Type::Int],
        };

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_generic_enum_arguments_must_match() {
        let left = Type::GenericEnum {
            name: "Option".into(),
            arguments: vec![Type::Int],
        };

        let right = Type::GenericEnum {
            name: "Option".into(),
            arguments: vec![Type::Float],
        };

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_generic_enum_argument_count_must_match() {
        let left = Type::GenericEnum {
            name: "Container".into(),
            arguments: vec![Type::Int],
        };

        let right = Type::GenericEnum {
            name: "Container".into(),
            arguments: vec![Type::Int, Type::String],
        };

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    #[test]
    fn test_generic_enum_with_nested_unknown_is_incompatible() {
        let left = Type::GenericEnum {
            name: "Option".into(),
            arguments: vec![Type::Array(Box::new(Type::Unknown))],
        };

        let right = Type::GenericEnum {
            name: "Option".into(),
            arguments: vec![Type::Array(Box::new(Type::Unknown))],
        };

        assert!(!Analyzer::are_compatible(&left, &right));
    }

    fn test_span() -> SourceSpan {
        SourceSpan::new(SourceLocation::new(1, 1), SourceLocation::new(1, 10))
    }

    // ---------------------------------------------------------
    // Arithmetic operators
    // ---------------------------------------------------------

    #[test]
    fn test_integer_arithmetic_returns_int() {
        let analyzer = Analyzer::new();

        let operators = [
            BinaryOperator::Add,
            BinaryOperator::Subtract,
            BinaryOperator::Multiply,
            BinaryOperator::Divide,
            BinaryOperator::Modulo,
        ];

        for operator in operators {
            let result =
                analyzer.analyze_binary_operator(&operator, Type::Int, Type::Int, test_span());

            assert_eq!(result.unwrap(), Type::Int);
        }
    }

    #[test]
    fn test_float_arithmetic_returns_float() {
        let analyzer = Analyzer::new();

        let operators = [
            BinaryOperator::Add,
            BinaryOperator::Subtract,
            BinaryOperator::Multiply,
            BinaryOperator::Divide,
            BinaryOperator::Modulo,
        ];

        for operator in operators {
            let result =
                analyzer.analyze_binary_operator(&operator, Type::Float, Type::Float, test_span());

            assert_eq!(result.unwrap(), Type::Float);
        }
    }

    #[test]
    fn test_integer_and_float_arithmetic_returns_float() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::Add,
            Type::Int,
            Type::Float,
            test_span(),
        );

        assert_eq!(result.unwrap(), Type::Float);
    }

    #[test]
    fn test_non_numeric_arithmetic_is_rejected() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::Multiply,
            Type::String,
            Type::String,
            test_span(),
        );

        assert!(matches!(
            result,
            Err(SemanticError::UnsupportedExpression { .. })
        ));
    }

    // ---------------------------------------------------------
    // Ordering comparisons
    // ---------------------------------------------------------

    #[test]
    fn test_integer_ordering_comparison_returns_bool() {
        let analyzer = Analyzer::new();

        let operators = [
            BinaryOperator::LessThan,
            BinaryOperator::GreaterThan,
            BinaryOperator::LessThanOrEqual,
            BinaryOperator::GreaterThanOrEqual,
        ];

        for operator in operators {
            let result =
                analyzer.analyze_binary_operator(&operator, Type::Int, Type::Int, test_span());

            assert_eq!(result.unwrap(), Type::Bool);
        }
    }

    #[test]
    fn test_float_ordering_comparison_returns_bool() {
        let analyzer = Analyzer::new();

        let operators = [
            BinaryOperator::LessThan,
            BinaryOperator::GreaterThan,
            BinaryOperator::LessThanOrEqual,
            BinaryOperator::GreaterThanOrEqual,
        ];

        for operator in operators {
            let result =
                analyzer.analyze_binary_operator(&operator, Type::Float, Type::Float, test_span());

            assert_eq!(result.unwrap(), Type::Bool);
        }
    }

    #[test]
    fn test_mixed_numeric_ordering_comparison_returns_bool() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::LessThan,
            Type::Int,
            Type::Float,
            test_span(),
        );

        assert_eq!(result.unwrap(), Type::Bool);
    }

    #[test]
    fn test_non_numeric_ordering_comparison_is_rejected() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::GreaterThan,
            Type::String,
            Type::String,
            test_span(),
        );

        assert!(matches!(
            result,
            Err(SemanticError::UnsupportedExpression { .. })
        ));
    }

    // ---------------------------------------------------------
    // Equality operators
    // ---------------------------------------------------------

    #[test]
    fn test_equal_operator_returns_bool_for_matching_types() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::Equal,
            Type::Int,
            Type::Int,
            test_span(),
        );

        assert_eq!(result.unwrap(), Type::Bool);
    }

    #[test]
    fn test_not_equal_operator_returns_bool_for_matching_types() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::NotEqual,
            Type::String,
            Type::String,
            test_span(),
        );

        assert_eq!(result.unwrap(), Type::Bool);
    }

    #[test]
    fn test_equality_between_different_types_is_rejected() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::Equal,
            Type::Int,
            Type::Bool,
            test_span(),
        );

        assert!(matches!(result, Err(SemanticError::TypeMismatch { .. })));
    }

    #[test]
    fn test_equality_between_matching_array_types_is_allowed() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::Equal,
            Type::Array(Box::new(Type::Int)),
            Type::Array(Box::new(Type::Int)),
            test_span(),
        );

        assert_eq!(result.unwrap(), Type::Bool);
    }

    #[test]
    fn test_equality_between_incompatible_array_types_is_rejected() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::Equal,
            Type::Array(Box::new(Type::Int)),
            Type::Array(Box::new(Type::Float)),
            test_span(),
        );

        assert!(matches!(result, Err(SemanticError::TypeMismatch { .. })));
    }

    // ---------------------------------------------------------
    // Logical operators
    // ---------------------------------------------------------

    #[test]
    fn test_logical_and_returns_bool() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::And,
            Type::Bool,
            Type::Bool,
            test_span(),
        );

        assert_eq!(result.unwrap(), Type::Bool);
    }

    #[test]
    fn test_logical_or_returns_bool() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::Or,
            Type::Bool,
            Type::Bool,
            test_span(),
        );

        assert_eq!(result.unwrap(), Type::Bool);
    }

    #[test]
    fn test_logical_operator_rejects_non_boolean_left_operand() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::And,
            Type::Int,
            Type::Bool,
            test_span(),
        );

        assert!(matches!(result, Err(SemanticError::TypeMismatch { .. })));
    }

    #[test]
    fn test_logical_operator_rejects_non_boolean_right_operand() {
        let analyzer = Analyzer::new();

        let result = analyzer.analyze_binary_operator(
            &BinaryOperator::Or,
            Type::Bool,
            Type::String,
            test_span(),
        );

        assert!(matches!(result, Err(SemanticError::TypeMismatch { .. })));
    }
}
