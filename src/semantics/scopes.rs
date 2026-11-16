// src/semantics/scopes.rs

use crate::ast::nodes::{SourceSpan, SpannedStatement};

use super::analyzer::Analyzer;
use super::errors::{SemanticError, SemanticResult};
use super::types::{Symbol, Type};

use std::collections::HashMap;

impl Analyzer {
    /// Declare a variable in the current scope or global scope.
    pub(super) fn declare_variable(
        &mut self,
        name: &str,
        ty: Type,
        span: SourceSpan,
    ) -> SemanticResult<()> {
        if let Some(scope) = self.scopes.last_mut() {
            if scope.contains_key(name) {
                return Err(SemanticError::DuplicateVariable {
                    name: name.to_string(),
                    span,
                });
            }

            scope.insert(
                name.to_string(),
                Symbol {
                    name: name.to_string(),
                    ty,
                },
            );
        } else {
            if self.symbols.contains_key(name) {
                return Err(SemanticError::DuplicateVariable {
                    name: name.to_string(),
                    span,
                });
            }

            self.symbols.insert(
                name.to_string(),
                Symbol {
                    name: name.to_string(),
                    ty,
                },
            );
        }

        Ok(())
    }

    /// Declare a function parameter or another local variable
    /// in the current lexical scope.
    pub(super) fn declare_local(
        &mut self,
        name: &str,
        ty: Type,
        span: SourceSpan,
    ) -> SemanticResult<()> {
        let scope = self
            .scopes
            .last_mut()
            .ok_or_else(|| SemanticError::UnsupportedExpression {
                expression: "Cannot declare a local variable without an active scope".into(),
                span,
            })?;

        if scope.contains_key(name) {
            return Err(SemanticError::DuplicateVariable {
                name: name.to_string(),
                span,
            });
        }

        scope.insert(
            name.to_string(),
            Symbol {
                name: name.to_string(),
                ty,
            },
        );

        Ok(())
    }

    /// Look up a variable, searching local scopes before global variables.
    pub(super) fn lookup_variable(&self, name: &str) -> Option<Type> {
        for scope in self.scopes.iter().rev() {
            if let Some(symbol) = scope.get(name) {
                return Some(symbol.ty.clone());
            }
        }

        self.symbols.get(name).map(|symbol| symbol.ty.clone())
    }

    /// Analyze a block of statements inside a new lexical scope.
    ///
    /// Variables declared inside this block are not visible outside it.
    /// The scope is removed even when semantic analysis fails.
    pub(super) fn analyze_block_in_scope(
        &mut self,
        statements: &[SpannedStatement],
    ) -> SemanticResult<()> {
        self.scopes.push(HashMap::new());

        let result = (|| {
            for statement in statements {
                self.analyze_statement(statement)?;
            }

            Ok(())
        })();

        self.scopes.pop();

        result
    }
}
