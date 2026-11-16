// src/semantics/types.rs

use crate::ast::nodes::SpannedTypeAnnotation;
use std::collections::HashMap;

/// Represents the type of a value in Astravon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    String,
    Int,
    Float,
    Bool,
    Char,
    Null,
    Array(Box<Type>),
    Tuple(Vec<Type>),
    Struct(String),
    Enum(String),

    // A generic enum instantiated with concrete type arguments.
    GenericEnum { name: String, arguments: Vec<Type> },

    Map(Box<Type>, Box<Type>),
    Set(Box<Type>),
    Void,
    Unknown,
}

/// Represents a variable in a symbol table.
#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub ty: Type,
}

/// Registered enum definition.
#[derive(Debug, Clone)]
pub(super) struct EnumDefinition {
    pub(super) type_parameters: Vec<String>,
    pub(super) variants: HashMap<String, Vec<SpannedTypeAnnotation>>,
}

/// Registered function signature.
#[derive(Debug, Clone)]
pub(super) struct FunctionSignature {
    pub(super) parameters: Vec<Type>,
    pub(super) return_type: Type,
}
