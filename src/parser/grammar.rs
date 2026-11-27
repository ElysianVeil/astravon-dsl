// src/parser/grammar.rs

use crate::ast::nodes::{
    BinaryOperator, EnumVariant, Expression, ImportDeclaration, ImportItem, MatchArm, MatchPattern,
    ModuleDeclaration, ModulePath, Parameter, Program, Spanned, SpannedEnumVariant,
    SpannedExpression, SpannedImportDeclaration, SpannedMatchArm, SpannedMatchPattern,
    SpannedModuleDeclaration, SpannedParameter, SpannedStatement, SpannedStructField,
    SpannedStructFieldInitializer, SpannedTypeAnnotation, Statement, StringSegment, StructField,
    StructFieldInitializer, TypeAnnotation, UnaryOperator, Visibility,
};

use crate::lexer::tokenizer::{Lexer, StringPart, Token, TokenKind};
use crate::parser::{ParseResult, ParserError};
use crate::source::{SourceLocation, SourceSpan};

#[derive(Clone)]
struct TokenStream {
    inner: std::iter::Peekable<std::vec::IntoIter<Token>>,
    last_span: Option<SourceSpan>,
}

impl TokenStream {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            inner: tokens.into_iter().peekable(),
            last_span: None,
        }
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.inner.next();

        if let Some(token) = &token {
            self.last_span = Some(token.span);
        }

        token
    }

    fn peek(&mut self) -> Option<&Token> {
        self.inner.peek()
    }

    fn last_span(&self) -> Option<SourceSpan> {
        self.last_span
    }
}

fn combine_spans(start: SourceSpan, end: SourceSpan) -> SourceSpan {
    SourceSpan::new(start.start, end.end)
}

/// Parse an entire Astravon program.
///
/// Grammar:
///
/// module path;
/// import path;
/// import path as alias;
/// import path::{item1, item2};
///
/// statements...
pub fn parse_program(tokens: Vec<Token>) -> ParseResult<Program> {
    let mut tokens = TokenStream::new(tokens);

    let mut module: Option<SpannedModuleDeclaration> = None;
    let mut imports: Vec<SpannedImportDeclaration> = Vec::new();
    let mut statements = Vec::new();

    skip_statement_separators(&mut tokens);

    // Optional module declaration.
    if matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Module)
    ) {
        let module_token = tokens.next().unwrap();

        module = Some(parse_module_declaration(&mut tokens, module_token.span)?);

        skip_statement_separators(&mut tokens);
    }

    // Import declarations must precede executable statements.
    while matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Import)
    ) {
        let import_token = tokens.next().unwrap();

        imports.push(parse_import_declaration(&mut tokens, import_token.span)?);

        skip_statement_separators(&mut tokens);
    }

    // Ordinary statements.
    while !matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Eof) | None
    ) {
        let statement = parse_statement(&mut tokens)?;
        statements.push(statement);

        skip_statement_separators(&mut tokens);
    }

    Ok(Program {
        module,
        imports,
        statements,
    })
}

/// Parse a module declaration.
///
/// Examples:
///
/// module mathematics;
/// module astravon.mathematics;
fn parse_module_declaration(
    tokens: &mut TokenStream,
    start: SourceSpan,
) -> ParseResult<SpannedModuleDeclaration> {
    let path = parse_module_path(tokens)?;

    let end = tokens.last_span().unwrap_or(start);

    Ok(Spanned::new(
        ModuleDeclaration { path },
        combine_spans(start, end),
    ))
}

/// Parse a dotted module path.
///
/// Examples:
///
/// mathematics
/// astravon.mathematics
/// astravon.core.collections
fn parse_module_path(tokens: &mut TokenStream) -> ParseResult<ModulePath> {
    let mut segments = Vec::new();

    match tokens.next() {
        Some(Token {
            kind: TokenKind::Identifier(name),
            ..
        }) => segments.push(name),

        other => {
            return Err(unexpected_token(
                other,
                Some("module path identifier".into()),
                Some("module path".into()),
            ));
        }
    }

    while matches!(tokens.peek().map(|token| &token.kind), Some(TokenKind::Dot)) {
        tokens.next();

        match tokens.next() {
            Some(Token {
                kind: TokenKind::Identifier(name),
                ..
            }) => segments.push(name),

            other => {
                return Err(unexpected_token(
                    other,
                    Some("module path segment after '.'".into()),
                    Some("module path".into()),
                ));
            }
        }
    }

    Ok(ModulePath::new(segments))
}

/// Parse an import declaration.
///
/// Examples:
///
/// import mathematics;
/// import astravon.mathematics;
/// import mathematics as math;
/// import mathematics::{add, subtract};
fn parse_import_declaration(
    tokens: &mut TokenStream,
    start: SourceSpan,
) -> ParseResult<SpannedImportDeclaration> {
    let path = parse_module_path(tokens)?;

    let mut alias = None;
    let mut items = None;

    // Optional selective import:
    // import mathematics::{add, subtract};
    if consume_double_colon(tokens) {
        expect_symbol_in_context(tokens, '{', "selective import")?;

        let mut imported_items = Vec::new();

        skip_newlines(tokens);

        if matches!(
            tokens.peek().map(|token| &token.kind),
            Some(TokenKind::Symbol('}'))
        ) {
            return Err(unexpected_peek(
                tokens,
                Some("at least one imported item".into()),
                Some("selective import".into()),
            ));
        }

        loop {
            let (name, item_start) = match tokens.next() {
                Some(Token {
                    kind: TokenKind::Identifier(name),
                    span,
                    ..
                }) => (name, span),

                other => {
                    return Err(unexpected_token(
                        other,
                        Some("imported identifier".into()),
                        Some("selective import".into()),
                    ));
                }
            };

            let item_alias =
                if matches!(tokens.peek().map(|token| &token.kind), Some(TokenKind::As)) {
                    tokens.next();

                    match tokens.next() {
                        Some(Token {
                            kind: TokenKind::Identifier(name),
                            ..
                        }) => Some(name),

                        other => {
                            return Err(unexpected_token(
                                other,
                                Some("alias identifier after 'as'".into()),
                                Some("selective import".into()),
                            ));
                        }
                    }
                } else {
                    None
                };

            let item_end = tokens.last_span().unwrap_or(item_start);

            imported_items.push(Spanned::new(
                ImportItem {
                    name,
                    alias: item_alias,
                },
                combine_spans(item_start, item_end),
            ));

            skip_newlines(tokens);

            match tokens.peek().map(|token| &token.kind) {
                Some(TokenKind::Symbol(',')) => {
                    tokens.next();
                    skip_newlines(tokens);
                }

                Some(TokenKind::Symbol('}')) => break,

                _ => {
                    return Err(unexpected_peek(
                        tokens,
                        Some("',' or '}' after imported item".into()),
                        Some("selective import".into()),
                    ));
                }
            }
        }

        expect_symbol(tokens, '}')?;

        items = Some(imported_items);
    }
    // Optional module alias:
    // import mathematics as math;
    else if matches!(tokens.peek().map(|token| &token.kind), Some(TokenKind::As)) {
        tokens.next();

        match tokens.next() {
            Some(Token {
                kind: TokenKind::Identifier(name),
                ..
            }) => alias = Some(name),

            other => {
                return Err(unexpected_token(
                    other,
                    Some("module alias after 'as'".into()),
                    Some("import declaration".into()),
                ));
            }
        }
    }

    let end = tokens.last_span().unwrap_or(start);

    Ok(Spanned::new(
        ImportDeclaration { path, alias, items },
        combine_spans(start, end),
    ))
}

/// Consume the selective-import separator `::`.
///
/// Supports either a dedicated `Operator("::")` token
/// or two consecutive colon symbols.
fn consume_double_colon(tokens: &mut TokenStream) -> bool {
    match tokens.peek().map(|token| &token.kind) {
        Some(TokenKind::Operator(operator)) if operator == "::" => {
            tokens.next();
            true
        }

        Some(TokenKind::Symbol(':')) => {
            tokens.next();

            if matches!(
                tokens.peek().map(|token| &token.kind),
                Some(TokenKind::Symbol(':'))
            ) {
                tokens.next();
                true
            } else {
                false
            }
        }

        _ => false,
    }
}

pub fn parse_expression(tokens: Vec<Token>) -> ParseResult<Expression> {
    Ok(parse_expression_spanned(tokens)?.node)
}

/// Parse a standalone expression.
fn parse_expression_spanned(tokens: Vec<Token>) -> ParseResult<SpannedExpression> {
    let mut tokens = TokenStream::new(tokens);

    skip_statement_separators(&mut tokens);

    let expression = parse_expression_bp(&mut tokens, 0)?;

    skip_statement_separators(&mut tokens);

    if !matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Eof) | None
    ) {
        return Err(unexpected_peek(
            &mut tokens,
            Some("end of expression".into()),
            Some("standalone expression".into()),
        ));
    }

    Ok(expression)
}

/// Parse one statement.
fn parse_statement(tokens: &mut TokenStream) -> ParseResult<SpannedStatement> {
    let token = match tokens.next() {
        Some(token) => token,
        None => {
            return Err(unexpected_peek(
                tokens,
                Some("statement".into()),
                Some("statement declaration".into()),
            ));
        }
    };

    let statement_span = token.span;

    let statement = match token.kind {
        TokenKind::Let => parse_let_statement(tokens)?,

        TokenKind::Print => {
            let expression = parse_expression_bp(tokens, 0)?;

            Statement::Print(expression)
        }

        TokenKind::Fn => parse_function_statement(tokens, Visibility::Private)?,

        TokenKind::Struct => parse_struct_statement(tokens, Visibility::Private)?,

        TokenKind::Enum => parse_enum_statement(tokens, Visibility::Private)?,

        TokenKind::Pub => {
            let declaration = match tokens.next() {
                Some(declaration) => declaration,

                None => {
                    return Err(unexpected_peek(
                        tokens,
                        Some("function, struct, or enum after 'pub'".into()),
                        Some("public declaration".into()),
                    ));
                }
            };

            match declaration.kind {
                TokenKind::Fn => parse_function_statement(tokens, Visibility::Public)?,

                TokenKind::Struct => parse_struct_statement(tokens, Visibility::Public)?,

                TokenKind::Enum => parse_enum_statement(tokens, Visibility::Public)?,

                other => {
                    return Err(unexpected_kind(
                        &other,
                        Some("function, struct, or enum after 'pub'".into()),
                        Some("public declaration".into()),
                        declaration.span,
                    ));
                }
            }
        }

        TokenKind::Return => parse_return_statement(tokens)?,

        TokenKind::If => parse_if_statement(tokens)?,

        TokenKind::While => parse_while_statement(tokens)?,

        TokenKind::For => parse_for_statement(tokens)?,

        TokenKind::Break => Statement::Break,

        TokenKind::Continue => Statement::Continue,

        // Allow standalone match expressions.
        TokenKind::Match => {
            let expression = parse_match_expression(tokens)?;

            let expression_end = tokens.last_span().unwrap_or(statement_span);

            Statement::Expression(Spanned::new(
                expression,
                combine_spans(statement_span, expression_end),
            ))
        }

        TokenKind::Identifier(name) => {
            let expression = parse_expression_bp_from_left(
                Spanned::new(Expression::Identifier(name), statement_span),
                tokens,
                0,
            )?;

            match tokens.peek().map(|token| &token.kind) {
                Some(TokenKind::Operator(operator)) if operator == "=" => {
                    tokens.next();

                    skip_newlines(tokens);

                    let value = parse_expression_bp(tokens, 0)?;

                    match &expression.node {
                        Expression::Identifier(name) => Statement::Assignment {
                            name: name.clone(),
                            value,
                        },

                        Expression::Index { .. } => Statement::IndexAssignment {
                            target: expression,
                            value,
                        },

                        Expression::FieldAccess { .. } => Statement::FieldAssignment {
                            target: expression,
                            value,
                        },

                        _ => {
                            return Err(ParserError::InvalidAssignmentTarget {
                                span: expression.span,
                            });
                        }
                    }
                }

                _ => match &expression.node {
                    Expression::Call { .. } => Statement::Expression(expression),

                    _ => {
                        return Err(ParserError::InvalidStandaloneExpression {
                            span: expression.span,
                        });
                    }
                },
            }
        }

        other => {
            return Err(unexpected_kind(
                &other,
                Some("statement".into()),
                Some("statement declaration".into()),
                statement_span,
            ));
        }
    };

    let statement_end = tokens.last_span().unwrap_or(statement_span);

    Ok(Spanned::new(
        statement,
        combine_spans(statement_span, statement_end),
    ))
}

/// Parse a function declaration:
///
/// fn add(a: Int, b: Int) -> Int {
///     return a + b;
/// }
fn parse_function_statement(
    tokens: &mut TokenStream,
    visibility: Visibility,
) -> ParseResult<Statement> {
    let name = match tokens.next() {
        Some(Token {
            kind: TokenKind::Identifier(name),
            ..
        }) => name,

        other => {
            return Err(unexpected_token(
                other,
                Some("function name".into()),
                Some("function declaration".into()),
            ));
        }
    };

    expect_symbol(tokens, '(')?;

    let mut parameters: Vec<SpannedParameter> = Vec::new();

    skip_newlines(tokens);

    if !matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Symbol(')'))
    ) {
        loop {
            let (parameter_name, parameter_span) = match tokens.next() {
                Some(Token {
                    kind: TokenKind::Identifier(name),
                    span,
                    ..
                }) => (name, span),

                other => {
                    return Err(unexpected_token(
                        other,
                        Some("parameter name".into()),
                        Some("function declaration".into()),
                    ));
                }
            };

            expect_symbol(tokens, ':')?;

            let annotation = parse_type_annotation(tokens)?;

            let parameter_span = combine_spans(parameter_span, annotation.span);

            parameters.push(Spanned::new(
                Parameter {
                    name: parameter_name,
                    type_annotation: annotation,
                },
                parameter_span,
            ));

            skip_newlines(tokens);

            match tokens.peek().map(|token| &token.kind) {
                Some(TokenKind::Symbol(',')) => {
                    tokens.next();
                    skip_newlines(tokens);
                }

                Some(TokenKind::Symbol(')')) => break,

                _ => {
                    return Err(unexpected_peek(
                        tokens,
                        Some("',' or ')' after function parameter".into()),
                        Some("function declaration".into()),
                    ));
                }
            }
        }
    }

    expect_symbol(tokens, ')')?;

    // Optional return type: -> Type
    let return_type = match tokens.peek().map(|token| &token.kind) {
        Some(TokenKind::Operator(operator)) if operator == "-" => {
            tokens.next();

            match tokens.next() {
                Some(Token {
                    kind: TokenKind::Operator(operator),
                    ..
                }) if operator == ">" => {}

                other => {
                    return Err(unexpected_token(
                        other,
                        Some("'>' after '-'".into()),
                        Some("function return type".into()),
                    ));
                }
            }

            Some(parse_type_annotation(tokens)?)
        }

        _ => None,
    };

    let body = parse_block(tokens)?;

    Ok(Statement::Function {
        name,
        parameters,
        return_type,
        body,
        visibility,
    })
}

/// Parse a struct declaration.
///
/// Example:
///
/// struct Person {
///     name: String,
///     age: Int,
///     active: Bool
/// }
fn parse_struct_statement(
    tokens: &mut TokenStream,
    visibility: Visibility,
) -> ParseResult<Statement> {
    let name = match tokens.next() {
        Some(Token {
            kind: TokenKind::Identifier(name),
            ..
        }) => name,

        other => {
            return Err(unexpected_token(
                other,
                Some("struct name".into()),
                Some("struct declaration".into()),
            ));
        }
    };

    skip_newlines(tokens);
    expect_symbol(tokens, '{')?;

    let mut fields: Vec<SpannedStructField> = Vec::new();

    skip_newlines(tokens);

    while !matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Symbol('}'))
    ) {
        let (field_name, field_span) = match tokens.next() {
            Some(Token {
                kind: TokenKind::Identifier(name),
                span,
                ..
            }) => (name, span),

            other => {
                return Err(unexpected_token(
                    other,
                    Some("field name".into()),
                    Some("struct declaration".into()),
                ));
            }
        };

        expect_symbol(tokens, ':')?;

        let annotation = parse_type_annotation(tokens)?;

        let field_end = annotation.span;

        fields.push(Spanned::new(
            StructField {
                name: field_name,
                type_annotation: annotation,
            },
            combine_spans(field_span, field_end),
        ));

        skip_newlines(tokens);

        match tokens.peek().map(|token| &token.kind) {
            Some(TokenKind::Symbol(',')) => {
                tokens.next();
                skip_newlines(tokens);
            }

            Some(TokenKind::Symbol('}')) => break,

            _ => {
                return Err(unexpected_peek(
                    tokens,
                    Some("',' or '}' after struct field".into()),
                    Some("struct declaration".into()),
                ));
            }
        }
    }

    expect_symbol(tokens, '}')?;

    Ok(Statement::Struct {
        name,
        fields,
        visibility,
    })
}

/// Parse an enum declaration.
///
/// Examples:
///
/// enum Direction {
///     North,
///     South
/// }
///
/// enum Option<T> {
///     Some(T),
///     None
/// }
///
/// enum Result<T, E> {
///     Ok(T),
///     Err(E)
/// }
fn parse_enum_statement(
    tokens: &mut TokenStream,
    visibility: Visibility,
) -> ParseResult<Statement> {
    let name = match tokens.next() {
        Some(Token {
            kind: TokenKind::Identifier(name),
            ..
        }) => name,

        other => {
            return Err(unexpected_token(
                other,
                Some("enum name".into()),
                Some("enum declaration".into()),
            ));
        }
    };

    // Parse optional generic type parameters.
    let mut type_parameters = Vec::new();

    if matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Operator(operator)) if operator == "<"
    ) {
        tokens.next();

        if let Some(token) = tokens.peek() {
            if matches!(
                &token.kind,
                TokenKind::Operator(operator) if operator == ">"
            ) {
                let span = token.span;
                tokens.next();

                return Err(ParserError::EmptyGenericParameterList { span });
            }
        }

        loop {
            let (parameter, parameter_span) = match tokens.next() {
                Some(Token {
                    kind: TokenKind::Identifier(name),
                    span,
                    ..
                }) => (name, span),

                other => {
                    return Err(unexpected_token(
                        other,
                        Some("generic type parameter".into()),
                        Some("enum declaration".into()),
                    ));
                }
            };

            if type_parameters.contains(&parameter) {
                return Err(ParserError::DuplicateGenericTypeParameter {
                    name: parameter,
                    span: parameter_span,
                });
            }

            type_parameters.push(parameter);

            match tokens.peek().map(|token| &token.kind) {
                Some(TokenKind::Symbol(',')) => {
                    tokens.next();
                }

                Some(TokenKind::Operator(operator)) if operator == ">" => {
                    tokens.next();
                    break;
                }

                _ => {
                    return Err(unexpected_peek(
                        tokens,
                        Some("',' or '>' in generic enum declaration".into()),
                        Some("enum declaration".into()),
                    ));
                }
            }
        }
    }

    skip_newlines(tokens);
    expect_symbol(tokens, '{')?;

    let mut variants: Vec<SpannedEnumVariant> = Vec::new();

    skip_newlines(tokens);

    while !matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Symbol('}'))
    ) {
        let (variant_name, variant_span) = match tokens.next() {
            Some(Token {
                kind: TokenKind::Identifier(name),
                span,
                ..
            }) => (name, span),

            other => {
                return Err(unexpected_token(
                    other,
                    Some("enum variant".into()),
                    Some("enum declaration".into()),
                ));
            }
        };

        let mut payload: Vec<SpannedTypeAnnotation> = Vec::new();

        // Parse optional variant payload types.
        if matches!(
            tokens.peek().map(|token| &token.kind),
            Some(TokenKind::Symbol('('))
        ) {
            tokens.next();

            skip_newlines(tokens);

            if !matches!(
                tokens.peek().map(|token| &token.kind),
                Some(TokenKind::Symbol(')'))
            ) {
                loop {
                    let annotation = parse_type_annotation(tokens)?;

                    payload.push(annotation);

                    skip_newlines(tokens);

                    match tokens.peek().map(|token| &token.kind) {
                        Some(TokenKind::Symbol(',')) => {
                            tokens.next();
                            skip_newlines(tokens);
                        }

                        Some(TokenKind::Symbol(')')) => break,

                        _ => {
                            return Err(unexpected_peek(
                                tokens,
                                Some("',' or ')' in enum variant payload".into()),
                                Some("enum variant declaration".into()),
                            ));
                        }
                    }
                }
            }

            expect_symbol(tokens, ')')?;
        }

        let variant_end = if payload.is_empty() {
            variant_span
        } else {
            tokens.last_span().unwrap_or(variant_span)
        };

        variants.push(Spanned::new(
            EnumVariant {
                name: variant_name,
                payload,
            },
            combine_spans(variant_span, variant_end),
        ));

        skip_newlines(tokens);

        match tokens.peek().map(|token| &token.kind) {
            Some(TokenKind::Symbol(',')) => {
                tokens.next();
                skip_newlines(tokens);
            }

            Some(TokenKind::Symbol('}')) => break,

            _ => {
                return Err(unexpected_peek(
                    tokens,
                    Some("',' or '}' after enum variant".into()),
                    Some("enum declaration".into()),
                ));
            }
        }
    }

    let closing_span = match tokens.peek() {
        Some(token) if token.kind == TokenKind::Symbol('}') => token.span,

        _ => {
            return Err(unexpected_peek(
                tokens,
                Some("'}'".into()),
                Some("enum declaration".into()),
            ));
        }
    };

    tokens.next();

    if variants.is_empty() {
        return Err(ParserError::EmptyEnumDeclaration { span: closing_span });
    }

    Ok(Statement::Enum {
        name,
        type_parameters,
        variants,
        visibility,
    })
}

/// Parse a function or other block body.
fn parse_block(tokens: &mut TokenStream) -> ParseResult<Vec<SpannedStatement>> {
    expect_symbol(tokens, '{')?;

    let mut statements = Vec::new();

    skip_statement_separators(tokens);

    loop {
        match tokens.peek().map(|token| &token.kind) {
            Some(TokenKind::Symbol('}')) => {
                tokens.next();
                break;
            }

            Some(TokenKind::Eof) | None => {
                return Err(unexpected_peek(
                    tokens,
                    Some("'}'".into()),
                    Some("block".into()),
                ));
            }

            _ => {
                let statement = parse_statement(tokens)?;
                statements.push(statement);

                skip_statement_separators(tokens);
            }
        }
    }

    Ok(statements)
}

/// Parse:
///
/// return;
/// return expression;
fn parse_return_statement(tokens: &mut TokenStream) -> ParseResult<Statement> {
    let has_expression = !matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Newline)
            | Some(TokenKind::Symbol(';'))
            | Some(TokenKind::Symbol('}'))
            | Some(TokenKind::Eof)
            | None
    );

    if has_expression {
        let expression = parse_expression_bp(tokens, 0)?;

        Ok(Statement::Return(Some(expression)))
    } else {
        Ok(Statement::Return(None))
    }
}

/// Parse conditional statements:
///
/// if condition {
///     statements
/// } else {
///     statements
/// }
///
/// Also supports:
///
/// if condition {
///     ...
/// } else if another_condition {
///     ...
/// }
fn parse_if_statement(tokens: &mut TokenStream) -> ParseResult<Statement> {
    // Parse the condition.
    let condition = parse_expression_bp(tokens, 0)?;

    // Permit a newline between the condition and opening brace.
    skip_newlines(tokens);

    // Parse the true branch.
    let then_branch = parse_block(tokens)?;

    // Permit an else on the next line.
    skip_newlines(tokens);

    // Check for an optional else branch.
    let else_branch = match tokens.peek().map(|token| &token.kind) {
        Some(TokenKind::Else) => {
            tokens.next();

            skip_newlines(tokens);

            match tokens.peek().map(|token| &token.kind) {
                // Handle: else if condition { ... }
                Some(TokenKind::If) => {
                    let if_token = tokens.next().unwrap();

                    let nested_if = parse_if_statement(tokens)?;

                    let nested_end = tokens.last_span().unwrap_or(if_token.span);

                    Some(vec![Spanned::new(
                        nested_if,
                        combine_spans(if_token.span, nested_end),
                    )])
                }

                // Handle: else { ... }
                Some(TokenKind::Symbol('{')) => Some(parse_block(tokens)?),

                _ => {
                    return Err(unexpected_peek(
                        tokens,
                        Some("'if' or '{' after 'else'".into()),
                        Some("conditional statement".into()),
                    ));
                }
            }
        }

        _ => None,
    };

    Ok(Statement::If {
        condition,
        then_branch,
        else_branch,
    })
}

/// Parse a while-loop statement:
///
/// while condition {
///     statements
/// }
fn parse_while_statement(tokens: &mut TokenStream) -> ParseResult<Statement> {
    // Parse the loop condition.
    let condition = parse_expression_bp(tokens, 0)?;

    // Permit a newline between the condition and opening brace.
    skip_newlines(tokens);

    let body = parse_block(tokens)?;

    Ok(Statement::While { condition, body })
}

/// Parse a for-in loop.
///
/// for item in collection {
///     statements
/// }
fn parse_for_statement(tokens: &mut TokenStream) -> ParseResult<Statement> {
    let variable = match tokens.next() {
        Some(Token {
            kind: TokenKind::Identifier(name),
            ..
        }) => name,

        Some(token) => {
            return Err(unexpected_token(
                Some(token),
                Some("loop variable".into()),
                Some("for-in statement".into()),
            ));
        }

        None => {
            return Err(unexpected_peek(
                tokens,
                Some("loop variable".into()),
                Some("for-in statement".into()),
            ));
        }
    };

    match tokens.next() {
        Some(token) if token.kind == TokenKind::In => {}

        Some(token) => {
            return Err(unexpected_token(
                Some(token),
                Some("'in'".into()),
                Some("for-in statement".into()),
            ));
        }

        None => {
            return Err(unexpected_peek(
                tokens,
                Some("'in'".into()),
                Some("for-in statement".into()),
            ));
        }
    }

    let iterable = parse_expression_bp(tokens, 0)?;

    skip_newlines(tokens);

    let body = parse_block(tokens)?;

    Ok(Statement::For {
        variable,
        iterable,
        body,
    })
}

/// Parse the result of a match arm.
///
/// Match arms can return ordinary expressions or use print directly:
///
/// Some(value) => value
/// None => print "No value"
fn parse_match_arm_expression(tokens: &mut TokenStream) -> ParseResult<SpannedExpression> {
    if matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Print)
    ) {
        let print_token = tokens.next().unwrap();

        let expression = parse_expression_bp(tokens, 0)?;

        let span = combine_spans(print_token.span, expression.span);

        return Ok(Spanned::new(Expression::Print(Box::new(expression)), span));
    }

    parse_expression_bp(tokens, 0)
}

/// Parse a match expression.
///
/// Examples:
///
/// match score {
///     90 => "A",
///     80 => "B",
///     _ => "F"
/// }
///
/// match value {
///     1 | 2 | 3 => "Small",
///     4..10 => "Medium",
///     10..=20 if value >= 15 => "Large",
///     _ => "Other"
/// }
fn parse_match_expression(tokens: &mut TokenStream) -> ParseResult<Expression> {
    let value = parse_expression_bp(tokens, 0)?;

    skip_newlines(tokens);
    expect_symbol(tokens, '{')?;

    let mut arms: Vec<SpannedMatchArm> = Vec::new();
    let closing_span;

    loop {
        skip_newlines(tokens);

        match tokens.peek().map(|token| &token.kind) {
            Some(TokenKind::Symbol('}')) => {
                closing_span = tokens.next().unwrap().span;
                break;
            }

            Some(TokenKind::Eof) | None => {
                return Err(unexpected_peek(
                    tokens,
                    Some("'}'".into()),
                    Some("match expression".into()),
                ));
            }

            _ => {}
        }

        let arm_start = tokens.peek().unwrap().span;

        let pattern = parse_match_pattern(tokens)?;

        let guard = if matches!(tokens.peek().map(|token| &token.kind), Some(TokenKind::If)) {
            tokens.next();

            Some(parse_expression_bp(tokens, 0)?)
        } else {
            None
        };

        match tokens.peek() {
            Some(token) if token.kind == TokenKind::FatArrow => {
                tokens.next();
            }

            _ => {
                return Err(unexpected_peek(
                    tokens,
                    Some("'=>' after match pattern and optional guard".into()),
                    Some("match arm".into()),
                ));
            }
        }

        let expression = parse_match_arm_expression(tokens)?;

        let arm_span = combine_spans(arm_start, expression.span);

        arms.push(Spanned::new(
            MatchArm {
                pattern,
                guard,
                expression,
            },
            arm_span,
        ));

        if matches!(
            tokens.peek().map(|token| &token.kind),
            Some(TokenKind::Symbol(','))
        ) {
            tokens.next();
        } else if !matches!(
            tokens.peek().map(|token| &token.kind),
            Some(TokenKind::Newline) | Some(TokenKind::Symbol('}'))
        ) {
            return Err(unexpected_peek(
                tokens,
                Some("',', newline, or '}' after match arm".into()),
                Some("match expression".into()),
            ));
        }
    }

    if arms.is_empty() {
        return Err(ParserError::EmptyMatchExpression { span: closing_span });
    }

    Ok(Expression::Match {
        value: Box::new(value),
        arms,
    })
}

/// Parse a complete match pattern.
///
/// Supports:
/// - Literal patterns
/// - Wildcard patterns
/// - Numeric ranges
/// - OR patterns

fn parse_match_pattern(tokens: &mut TokenStream) -> ParseResult<SpannedMatchPattern> {
    let first = parse_match_pattern_atom(tokens)?;
    let start = first.span;

    let mut alternatives = vec![first];

    while matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Pipe)
    ) {
        tokens.next();

        alternatives.push(parse_match_pattern_atom(tokens)?);
    }

    if alternatives.len() == 1 {
        Ok(alternatives.remove(0))
    } else {
        let end = alternatives.last().unwrap().span;

        Ok(Spanned::new(
            MatchPattern::Or(alternatives),
            combine_spans(start, end),
        ))
    }
}

/// Parse optional payload patterns for an enum variant.
fn parse_optional_match_payload(tokens: &mut TokenStream) -> ParseResult<Vec<SpannedMatchPattern>> {
    let mut payload = Vec::new();

    if !matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Symbol('('))
    ) {
        return Ok(payload);
    }

    tokens.next();
    skip_newlines(tokens);

    if matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Symbol(')'))
    ) {
        tokens.next();
        return Ok(payload);
    }

    loop {
        payload.push(parse_match_pattern(tokens)?);

        skip_newlines(tokens);

        match tokens.peek().map(|token| &token.kind) {
            Some(TokenKind::Symbol(',')) => {
                tokens.next();
                skip_newlines(tokens);
            }
            Some(TokenKind::Symbol(')')) => break,
            _ => {
                return Err(unexpected_peek(
                    tokens,
                    Some("',' or ')' in enum match payload".into()),
                    Some("enum match payload".into()),
                ));
            }
        }
    }

    expect_symbol(tokens, ')')?;

    Ok(payload)
}

/// Parse an individual match pattern or range.
fn parse_match_pattern_atom(tokens: &mut TokenStream) -> ParseResult<SpannedMatchPattern> {
    if matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Eof) | None
    ) {
        return Err(unexpected_peek(
            tokens,
            Some("match pattern".into()),
            Some("match arm".into()),
        ));
    }

    let token = tokens
        .next()
        .expect("non-EOF token was checked before consumption");

    let pattern_start = token.span;
    let pattern = match token.kind {
        TokenKind::Integer(value) => MatchPattern::Int(value),

        TokenKind::Float(value) => MatchPattern::Float(value),

        TokenKind::StringLiteral(value) => MatchPattern::String(value),

        TokenKind::CharacterLiteral(value) => MatchPattern::Char(value),

        TokenKind::True => MatchPattern::Bool(true),

        TokenKind::False => MatchPattern::Bool(false),

        TokenKind::Identifier(name) if name == "_" => MatchPattern::Wildcard,

        TokenKind::Identifier(name) => {
            match tokens.peek().map(|token| &token.kind) {
                // Qualified enum patterns:
                //
                // Direction.North
                // Result.Ok(value)
                // math.Result.Ok(value)
                // astravon.math.Result.Ok(value)
                Some(TokenKind::Dot) => {
                    let mut segments = vec![name];

                    while matches!(tokens.peek().map(|token| &token.kind), Some(TokenKind::Dot)) {
                        tokens.next();

                        match tokens.next() {
                            Some(Token {
                                kind: TokenKind::Identifier(segment),
                                ..
                            }) => segments.push(segment),

                            other => {
                                return Err(unexpected_token(
                                    other,
                                    Some("identifier after '.'".into()),
                                    Some("qualified enum match pattern".into()),
                                ));
                            }
                        }
                    }

                    if segments.len() < 2 {
                        unreachable!("qualified enum pattern must contain at least two segments");
                    }

                    let variant = segments.pop().unwrap();
                    let enum_name = segments.join(".");

                    let payload = parse_optional_match_payload(tokens)?;

                    MatchPattern::EnumVariant {
                        enum_name: Some(enum_name),
                        variant,
                        payload,
                    }
                }

                // Unqualified payload variant: Some(number)
                Some(TokenKind::Symbol('(')) => {
                    let payload = parse_optional_match_payload(tokens)?;

                    MatchPattern::EnumVariant {
                        enum_name: None,
                        variant: name,
                        payload,
                    }
                }

                // Ordinary identifier binding
                _ => MatchPattern::Binding(name),
            }
        }

        other => {
            return Err(ParserError::InvalidMatchPattern {
                found: format!("{:?}", other),
                span: pattern_start,
            });
        }
    };

    let inclusive = match tokens.peek().map(|token| &token.kind) {
        Some(TokenKind::Range) => {
            tokens.next();
            Some(false)
        }
        Some(TokenKind::RangeInclusive) => {
            tokens.next();
            Some(true)
        }
        _ => None,
    };

    let Some(inclusive) = inclusive else {
        let pattern_end = tokens.last_span().unwrap_or(pattern_start);

        return Ok(Spanned::new(
            pattern,
            combine_spans(pattern_start, pattern_end),
        ));
    };

    // Only numeric literals can define range boundaries.
    if !matches!(&pattern, MatchPattern::Int(_) | MatchPattern::Float(_)) {
        return Err(ParserError::InvalidRangePattern {
            reason: "Range patterns require numeric boundaries".into(),
            span: pattern_start,
        });
    }

    let end_token = match tokens.peek() {
        Some(token) => {
            if !matches!(&token.kind, TokenKind::Integer(_) | TokenKind::Float(_)) {
                return Err(ParserError::InvalidRangePattern {
                    reason: format!("Expected numeric range endpoint, found {:?}", token.kind),
                    span: token.span,
                });
            }

            tokens.next().expect("peeked token must be available")
        }
        None => {
            return Err(unexpected_peek(
                tokens,
                Some("numeric range endpoint".into()),
                Some("range pattern".into()),
            ));
        }
    };

    let range_end_span = end_token.span;

    let end = match end_token.kind {
        TokenKind::Integer(value) => MatchPattern::Int(value),
        TokenKind::Float(value) => MatchPattern::Float(value),
        _ => unreachable!("range endpoint was validated before consumption"),
    };

    let range_span = combine_spans(pattern_start, range_end_span);

    Ok(Spanned::new(
        MatchPattern::Range {
            start: Box::new(Spanned::new(pattern, pattern_start)),
            end: Box::new(Spanned::new(end, range_end_span)),
            inclusive,
        },
        range_span,
    ))
}

/// Parse a brace collection.
///
/// Examples:
/// {}
/// {"Ada": 36}
/// {"Ada": 36, "Grace": 85}
/// {1, 2, 3}
/// {1, 2, 3,}
/// {1}
/// {true, false}
fn parse_brace_expression(tokens: &mut TokenStream) -> ParseResult<Expression> {
    skip_newlines(tokens);

    if matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Symbol('}'))
    ) {
        tokens.next();
        return Ok(Expression::Map(Vec::new()));
    }

    let first = parse_expression_bp(tokens, 0)?;

    skip_newlines(tokens);

    if matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Symbol(':'))
    ) {
        let mut entries = Vec::new();

        expect_symbol(tokens, ':')?;
        skip_newlines(tokens);

        let first_value = parse_expression_bp(tokens, 0)?;
        entries.push((first, first_value));

        loop {
            skip_newlines(tokens);

            match tokens.peek().map(|token| &token.kind) {
                Some(TokenKind::Symbol(',')) => {
                    tokens.next();
                    skip_newlines(tokens);

                    if matches!(
                        tokens.peek().map(|token| &token.kind),
                        Some(TokenKind::Symbol('}'))
                    ) {
                        tokens.next();
                        break;
                    }
                }
                Some(TokenKind::Symbol('}')) => {
                    tokens.next();
                    break;
                }
                _ => {
                    return Err(unexpected_peek(
                        tokens,
                        Some("',' or '}' after map entry".into()),
                        Some("map literal".into()),
                    ));
                }
            }

            let key = parse_expression_bp(tokens, 0)?;
            expect_symbol(tokens, ':')?;
            skip_newlines(tokens);

            let value = parse_expression_bp(tokens, 0)?;
            entries.push((key, value));
        }

        return Ok(Expression::Map(entries));
    }

    let mut elements = vec![first];

    loop {
        skip_newlines(tokens);

        match tokens.peek().map(|token| &token.kind) {
            Some(TokenKind::Symbol(',')) => {
                tokens.next();
                skip_newlines(tokens);

                if matches!(
                    tokens.peek().map(|token| &token.kind),
                    Some(TokenKind::Symbol('}'))
                ) {
                    tokens.next();
                    break;
                }

                elements.push(parse_expression_bp(tokens, 0)?);
            }
            Some(TokenKind::Symbol('}')) => {
                tokens.next();
                break;
            }
            _ => {
                return Err(unexpected_peek(
                    tokens,
                    Some("',' or '}' after set element".into()),
                    Some("set literal".into()),
                ));
            }
        }
    }

    Ok(Expression::Set(elements))
}

/// Parse an array literal.
///
/// Examples:
/// [1, 2, 3]
/// ["Ada", "Grace", "Alan"]
/// [true, false]
fn parse_array_expression(tokens: &mut TokenStream) -> ParseResult<Expression> {
    let mut elements: Vec<SpannedExpression> = Vec::new();

    skip_newlines(tokens);

    if matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::RightBracket)
    ) {
        tokens.next();
        return Ok(Expression::Array(elements));
    }

    loop {
        elements.push(parse_expression_bp(tokens, 0)?);

        skip_newlines(tokens);

        match tokens.peek().map(|token| &token.kind) {
            Some(TokenKind::Symbol(',')) => {
                tokens.next();
                skip_newlines(tokens);

                if matches!(
                    tokens.peek().map(|token| &token.kind),
                    Some(TokenKind::RightBracket)
                ) {
                    tokens.next();
                    break;
                }
            }
            Some(TokenKind::RightBracket) => {
                tokens.next();
                break;
            }
            _ => {
                return Err(unexpected_peek(
                    tokens,
                    Some("',' or ']' after array element".into()),
                    Some("array literal".into()),
                ));
            }
        }
    }

    Ok(Expression::Array(elements))
}

/// Parse a tuple literal.
///
/// Examples:
/// ()
/// (10,)
/// (10, 20)
/// ("Ada", 36, true)
/// ("Ada", (36, "Engineer"))

fn parse_tuple_or_parenthesized_expression(tokens: &mut TokenStream) -> ParseResult<Expression> {
    skip_newlines(tokens);

    if matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Symbol(')'))
    ) {
        tokens.next();
        return Ok(Expression::Tuple(Vec::new()));
    }

    let first = parse_expression_bp(tokens, 0)?;

    skip_newlines(tokens);

    if !matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Symbol(','))
    ) {
        expect_symbol(tokens, ')')?;
        return Ok(first.node);
    }

    let mut elements = vec![first];

    loop {
        expect_symbol(tokens, ',')?;
        skip_newlines(tokens);

        if matches!(
            tokens.peek().map(|token| &token.kind),
            Some(TokenKind::Symbol(')'))
        ) {
            tokens.next();
            break;
        }

        elements.push(parse_expression_bp(tokens, 0)?);

        skip_newlines(tokens);

        match tokens.peek().map(|token| &token.kind) {
            Some(TokenKind::Symbol(',')) => {}
            Some(TokenKind::Symbol(')')) => {
                tokens.next();
                break;
            }
            _ => {
                return Err(unexpected_peek(
                    tokens,
                    Some("',' or ')' after tuple element".into()),
                    Some("tuple literal".into()),
                ));
            }
        }
    }

    Ok(Expression::Tuple(elements))
}

/// Parse:
/// let name = expression
/// let name: Type = expression
fn parse_let_statement(tokens: &mut TokenStream) -> ParseResult<Statement> {
    let name = match tokens.peek() {
        Some(Token {
            kind: TokenKind::Identifier(_),
            ..
        }) => match tokens.next() {
            Some(Token {
                kind: TokenKind::Identifier(name),
                ..
            }) => name,

            _ => unreachable!("identifier was validated before consumption"),
        },

        _ => {
            return Err(unexpected_peek(
                tokens,
                Some("identifier after 'let'".into()),
                Some("variable declaration".into()),
            ));
        }
    };

    let type_annotation = match tokens.peek().map(|token| &token.kind) {
        Some(TokenKind::Symbol(':')) => {
            tokens.next();

            Some(parse_type_annotation(tokens)?)
        }

        _ => None,
    };

    match tokens.peek() {
        Some(Token {
            kind: TokenKind::Operator(operator),
            ..
        }) if operator == "=" => {
            tokens.next();
        }

        _ => {
            return Err(unexpected_peek(
                tokens,
                Some("'=' in variable declaration".into()),
                Some("variable declaration".into()),
            ));
        }
    }

    // Allow the initializer to begin on the next line.
    skip_newlines(tokens);

    let mut initializer = parse_expression_bp(tokens, 0)?;

    // Resolve the empty brace collection using its declared type.
    if matches!(
        type_annotation.as_ref().map(|annotation| &annotation.node),
        Some(TypeAnnotation::Set(_))
    ) {
        if matches!(
            &initializer.node,
            Expression::Map(entries) if entries.is_empty()
        ) {
            initializer.node = Expression::Set(Vec::new());
        }
    }

    Ok(Statement::Let {
        name,
        type_annotation,
        initializer,
    })
}

/// Parse a type annotation.
///
/// Supported types:
/// Int
/// Float
/// Bool
/// Char
/// String
/// Null
/// [Int]
/// [[Float]]
/// ()
/// (Int, String)
/// (Int, [Float], Bool)
fn parse_type_annotation(tokens: &mut TokenStream) -> ParseResult<SpannedTypeAnnotation> {
    let start = match tokens.peek() {
        Some(token) => token.span,
        None => {
            return Err(unexpected_peek(
                tokens,
                Some("type annotation".into()),
                Some("type annotation".into()),
            ));
        }
    };

    let annotation = match tokens.peek().map(|token| &token.kind) {
        // Tuple type: (), (Int, String), (Int, [Float])
        Some(TokenKind::Symbol('(')) => {
            tokens.next();

            let mut element_types = Vec::new();

            skip_newlines(tokens);

            // Empty tuple
            if matches!(
                tokens.peek().map(|token| &token.kind),
                Some(TokenKind::Symbol(')'))
            ) {
                tokens.next();
                TypeAnnotation::Tuple(element_types)
            } else {
                loop {
                    element_types.push(parse_type_annotation(tokens)?);

                    skip_newlines(tokens);

                    match tokens.peek().map(|token| &token.kind) {
                        Some(TokenKind::Symbol(',')) => {
                            tokens.next();
                            skip_newlines(tokens);

                            // Allow a trailing comma.
                            if matches!(
                                tokens.peek().map(|token| &token.kind),
                                Some(TokenKind::Symbol(')'))
                            ) {
                                tokens.next();
                                break;
                            }
                        }

                        Some(TokenKind::Symbol(')')) => {
                            tokens.next();
                            break;
                        }

                        _ => {
                            return Err(unexpected_peek(
                                tokens,
                                Some("',' or ')' in tuple type".into()),
                                Some("tuple type".into()),
                            ));
                        }
                    }
                }

                TypeAnnotation::Tuple(element_types)
            }
        }

        // Array type: [Int], [[Float]]
        Some(TokenKind::LeftBracket) => {
            tokens.next();

            if matches!(
                tokens.peek().map(|token| &token.kind),
                Some(TokenKind::RightBracket)
            ) {
                return Err(unexpected_peek(
                    tokens,
                    Some("array element type".into()),
                    Some("array type".into()),
                ));
            }

            let element_type = parse_type_annotation(tokens)?;

            match tokens.peek().map(|token| &token.kind) {
                Some(TokenKind::RightBracket) => {
                    tokens.next();
                }

                _ => {
                    return Err(unexpected_peek(
                        tokens,
                        Some("']' after array element type".into()),
                        Some("array type".into()),
                    ));
                }
            }

            TypeAnnotation::Array(Box::new(element_type))
        }

        // Primitive and named types
        Some(TokenKind::Identifier(_)) => {
            let name = match tokens.next() {
                Some(Token {
                    kind: TokenKind::Identifier(name),
                    ..
                }) => name,

                _ => unreachable!(),
            };

            match name.as_str() {
                "Int" => TypeAnnotation::Int,
                "Float" => TypeAnnotation::Float,
                "Bool" => TypeAnnotation::Bool,
                "Char" => TypeAnnotation::Char,
                "String" => TypeAnnotation::String,
                "Null" => TypeAnnotation::Null,

                // Map<K, V>
                "Map" => {
                    expect_operator_in_context(tokens, "<", "Map type")?;

                    if matches!(
                        tokens.peek().map(|token| &token.kind),
                        Some(TokenKind::Operator(operator)) if operator == ">"
                    ) {
                        return Err(unexpected_peek(
                            tokens,
                            Some("Map key type".into()),
                            Some("Map type".into()),
                        ));
                    }

                    let key_type = parse_type_annotation(tokens)?;

                    expect_symbol_in_context(tokens, ',', "Map type")?;

                    if matches!(
                        tokens.peek().map(|token| &token.kind),
                        Some(TokenKind::Operator(operator)) if operator == ">"
                    ) {
                        return Err(unexpected_peek(
                            tokens,
                            Some("Map value type".into()),
                            Some("Map type".into()),
                        ));
                    }

                    let value_type = parse_type_annotation(tokens)?;

                    expect_operator_in_context(tokens, ">", "Map type")?;

                    TypeAnnotation::Map(Box::new(key_type), Box::new(value_type))
                }

                // Set<T>
                "Set" => {
                    expect_operator_in_context(tokens, "<", "Set type")?;

                    if matches!(
                        tokens.peek().map(|token| &token.kind),
                        Some(TokenKind::Operator(operator)) if operator == ">"
                    ) {
                        return Err(unexpected_peek(
                            tokens,
                            Some("Set element type".into()),
                            Some("Set type".into()),
                        ));
                    }

                    let element_type = parse_type_annotation(tokens)?;

                    expect_operator_in_context(tokens, ">", "Set type")?;

                    TypeAnnotation::Set(Box::new(element_type))
                }

                _ => {
                    // Collect a possibly qualified type name.
                    //
                    // Examples:
                    // Vector
                    // geo.Vector
                    // astravon.geometry.Vector

                    let mut segments = vec![name];

                    while matches!(tokens.peek().map(|token| &token.kind), Some(TokenKind::Dot)) {
                        tokens.next();

                        match tokens.next() {
                            Some(Token {
                                kind: TokenKind::Identifier(segment),
                                ..
                            }) => segments.push(segment),

                            other => {
                                return Err(unexpected_token(
                                    other,
                                    Some("type name after '.'".into()),
                                    Some("qualified type annotation".into()),
                                ));
                            }
                        }
                    }

                    let qualified = segments.len() > 1;

                    let type_name = segments.join(".");

                    if matches!(
                        tokens.peek().map(|token| &token.kind),
                        Some(TokenKind::Operator(operator)) if operator == "<"
                    ) {
                        tokens.next();

                        if matches!(
                            tokens.peek().map(|token| &token.kind),
                            Some(TokenKind::Operator(operator)) if operator == ">"
                        ) {
                            return Err(unexpected_peek(
                                tokens,
                                Some("generic type argument".into()),
                                Some("generic type".into()),
                            ));
                        }

                        let mut arguments = Vec::new();

                        loop {
                            arguments.push(parse_type_annotation(tokens)?);

                            match tokens.peek().map(|token| &token.kind) {
                                Some(TokenKind::Symbol(',')) => {
                                    tokens.next();
                                }

                                Some(TokenKind::Operator(operator)) if operator == ">" => {
                                    tokens.next();
                                    break;
                                }

                                _ => {
                                    return Err(unexpected_peek(
                                        tokens,
                                        Some("',' or '>' in generic type".into()),
                                        Some("generic type".into()),
                                    ));
                                }
                            }
                        }

                        // Generic names can also be qualified:
                        // geo.Option<Int>
                        TypeAnnotation::Generic {
                            name: type_name,
                            arguments,
                        }
                    } else if qualified {
                        let name = segments.last().unwrap().clone();
                        let module = ModulePath::new(segments[..segments.len() - 1].to_vec());

                        TypeAnnotation::Qualified { module, name }
                    } else {
                        TypeAnnotation::Named(type_name)
                    }
                }
            }
        }

        _ => {
            let Some(token) = tokens.peek() else {
                return Err(unexpected_peek(
                    tokens,
                    Some("type annotation".into()),
                    Some("type annotation".into()),
                ));
            };

            if matches!(&token.kind, TokenKind::Eof) {
                return Err(unexpected_peek(
                    tokens,
                    Some("type annotation".into()),
                    Some("type annotation".into()),
                ));
            }

            return Err(ParserError::InvalidTypeAnnotation {
                found: format!("{:?}", token.kind),
                span: token.span,
            });
        }
    };

    let end = tokens.last_span().unwrap_or(start);

    Ok(Spanned::new(annotation, combine_spans(start, end)))
}

/// Pratt-style expression parser.
fn parse_expression_bp(
    tokens: &mut TokenStream,
    min_precedence: u8,
) -> ParseResult<SpannedExpression> {
    let left = parse_prefix(tokens)?;

    parse_expression_bp_from_left(left, tokens, min_precedence)
}

/// Continue parsing an expression from an existing left-hand expression.
fn parse_expression_bp_from_left(
    mut left: SpannedExpression,
    tokens: &mut TokenStream,
    min_precedence: u8,
) -> ParseResult<SpannedExpression> {
    loop {
        // Tuple indexing and record field access.
        if matches!(tokens.peek().map(|token| &token.kind), Some(TokenKind::Dot)) {
            tokens.next();

            match tokens.peek() {
                Some(Token {
                    kind: TokenKind::Integer(value),
                    span,
                    ..
                }) => {
                    let value = *value;
                    let index_span = *span;

                    tokens.next();

                    let index = usize::try_from(value)
                        .map_err(|_| ParserError::InvalidTupleIndex { span: index_span })?;

                    let expression_span = combine_spans(left.span, index_span);

                    left = Spanned::new(
                        Expression::TupleIndex {
                            tuple: Box::new(left),
                            index,
                        },
                        expression_span,
                    );
                }

                Some(Token {
                    kind: TokenKind::Identifier(_),
                    ..
                }) => {
                    let (field, field_span) = match tokens.next() {
                        Some(Token {
                            kind: TokenKind::Identifier(field),
                            span,
                            ..
                        }) => (field, span),

                        _ => unreachable!("field identifier was validated before consumption"),
                    };

                    let expression_span = combine_spans(left.span, field_span);

                    left = Spanned::new(
                        Expression::FieldAccess {
                            object: Box::new(left),
                            field,
                        },
                        expression_span,
                    );
                }

                _ => {
                    return Err(unexpected_peek(
                        tokens,
                        Some("tuple index or field name after '.'".into()),
                        Some("tuple field access".into()),
                    ));
                }
            }

            continue;
        }

        // Qualified struct construction:
        //
        // Vector { x: 1.0 }
        // geo.Vector { x: 1.0 }
        // astravon.geometry.Vector { x: 1.0 }
        if matches!(
            tokens.peek().map(|token| &token.kind),
            Some(TokenKind::Symbol('{'))
        ) {
            if let Some(name) = expression_to_call_name(&left.node) {
                if matches!(left.node, Expression::FieldAccess { .. }) && is_struct_literal(tokens)
                {
                    let construction_start = left.span;

                    let expression = parse_struct_literal(name, tokens)?;

                    let construction_end = tokens.last_span().unwrap_or(construction_start);

                    left = Spanned::new(
                        expression,
                        combine_spans(construction_start, construction_end),
                    );

                    continue;
                }
            }
        }

        // Collection indexing has higher precedence than binary operators.
        if matches!(
            tokens.peek().map(|token| &token.kind),
            Some(TokenKind::LeftBracket)
        ) {
            tokens.next();

            let index = parse_expression_bp(tokens, 0)?;

            let closing_span = match tokens.next() {
                Some(Token {
                    kind: TokenKind::RightBracket,
                    span,
                    ..
                }) => span,

                Some(token) => {
                    return Err(unexpected_token(
                        Some(token),
                        Some("']' after array index".into()),
                        Some("array indexing".into()),
                    ));
                }

                None => {
                    return Err(unexpected_peek(
                        tokens,
                        Some("']' after array index".into()),
                        Some("array indexing".into()),
                    ));
                }
            };

            let expression_span = combine_spans(left.span, closing_span);

            left = Spanned::new(
                Expression::Index {
                    collection: Box::new(left),
                    index: Box::new(index),
                },
                expression_span,
            );

            continue;
        }

        // Function calls have higher precedence than binary operators.
        if matches!(
            tokens.peek().map(|token| &token.kind),
            Some(TokenKind::Symbol('('))
        ) {
            if let Some(name) = expression_to_call_name(&left.node) {
                let call_start = left.span;

                let call = parse_function_call(name, tokens)?;

                let call_end = tokens.last_span().unwrap_or(call_start);

                left = Spanned::new(call, combine_spans(call_start, call_end));

                continue;
            } else {
                let token = tokens
                    .peek()
                    .expect("call target check requires the opening parenthesis");

                return Err(ParserError::InvalidCallTarget { span: token.span });
            }
        }

        let operator = match tokens.peek() {
            Some(Token {
                kind: TokenKind::Operator(operator),
                ..
            }) => operator.clone(),

            _ => break,
        };

        let Some((binary_operator, precedence)) = get_binary_operator(&operator) else {
            break;
        };

        if precedence < min_precedence {
            break;
        }

        tokens.next();

        let right = parse_expression_bp(tokens, precedence + 1)?;

        let expression_span = combine_spans(left.span, right.span);

        left = Spanned::new(
            Expression::Binary {
                left: Box::new(left),
                operator: binary_operator,
                right: Box::new(right),
            },
            expression_span,
        );
    }

    Ok(left)
}

/// Resolve an identifier or qualified identifier into a callable name.
///
/// Examples:
/// add             -> "add"
/// Option.Some     -> "Option.Some"
/// Result.Ok       -> "Result.Ok"

fn expression_to_call_name(expression: &Expression) -> Option<String> {
    match expression {
        Expression::Identifier(name) => Some(name.clone()),

        Expression::FieldAccess { object, field } => {
            let object_name = expression_to_call_name(&object.node)?;
            Some(format!("{}.{}", object_name, field))
        }

        _ => None,
    }
}

/// Parse a function call:
///
/// add(10, 20)

fn parse_function_call(name: String, tokens: &mut TokenStream) -> ParseResult<Expression> {
    expect_symbol_in_context(tokens, '(', "function call")?;

    let mut arguments: Vec<SpannedExpression> = Vec::new();

    skip_newlines(tokens);

    if !matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Symbol(')'))
    ) {
        loop {
            arguments.push(parse_expression_bp(tokens, 0)?);

            skip_newlines(tokens);

            match tokens.peek().map(|token| &token.kind) {
                Some(TokenKind::Symbol(',')) => {
                    tokens.next();
                    skip_newlines(tokens);
                }
                Some(TokenKind::Symbol(')')) => break,
                _ => {
                    return Err(unexpected_peek(
                        tokens,
                        Some("',' or ')' after function argument".into()),
                        Some("function call".into()),
                    ));
                }
            }
        }
    }

    expect_symbol_in_context(tokens, ')', "function call")?;

    Ok(Expression::Call { name, arguments })
}

/// Convert lexer interpolation segments into AST string segments.

fn parse_interpolated_string(parts: Vec<StringPart>) -> ParseResult<Expression> {
    let mut segments = Vec::with_capacity(parts.len());

    for part in parts {
        match part {
            StringPart::Text(text) => {
                segments.push(Spanned::new(
                    StringSegment::Text(text),
                    SourceSpan::point(SourceLocation::new(1, 1)),
                ));
            }

            StringPart::Expression(source) => {
                let tokens = Lexer::tokenize(&source).map_err(|error| {
                    ParserError::InvalidInterpolationExpression {
                        source: source.clone(),
                        message: error.to_string(),
                        span: error.span(),
                    }
                })?;

                let expression = parse_expression_spanned(tokens).map_err(|error| {
                    ParserError::InvalidInterpolationExpression {
                        source: source.clone(),
                        message: error.to_string(),
                        span: error
                            .span()
                            .unwrap_or_else(|| SourceSpan::point(SourceLocation::new(1, 1))),
                    }
                })?;

                let span = expression.span;

                segments.push(Spanned::new(StringSegment::Expression(expression), span));
            }
        }
    }

    Ok(Expression::InterpolatedString(segments))
}

/// Determine whether an identifier followed by '{' begins a struct literal.
///
/// A non-empty struct literal must begin with a named field followed by ':'.
/// This prevents match-expression bodies from being mistaken for struct literals.
fn is_struct_literal(tokens: &mut TokenStream) -> bool {
    let mut lookahead = tokens.clone();

    // The next token must be '{'.
    if !matches!(
        lookahead.next().map(|token| token.kind),
        Some(TokenKind::Symbol('{'))
    ) {
        return false;
    }

    // Ignore newlines inside the opening brace.
    while matches!(
        lookahead.peek().map(|token| &token.kind),
        Some(TokenKind::Newline)
    ) {
        lookahead.next();
    }

    // A named field must begin with Identifier followed by ':'.
    matches!(
        (lookahead.next(), lookahead.next()),
        (
            Some(Token {
                kind: TokenKind::Identifier(_),
                ..
            }),
            Some(Token {
                kind: TokenKind::Symbol(':'),
                ..
            })
        )
    )
}

/// Parse a named record construction.
///
/// Example:
///
/// Person {
///     name: "Ada",
///     age: 36
/// }

fn parse_struct_literal(name: String, tokens: &mut TokenStream) -> ParseResult<Expression> {
    expect_symbol(tokens, '{')?;

    let mut fields: Vec<SpannedStructFieldInitializer> = Vec::new();

    skip_newlines(tokens);

    if matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Symbol('}'))
    ) {
        tokens.next();
        return Ok(Expression::StructLiteral { name, fields });
    }

    loop {
        let field_token = tokens.peek().cloned();

        let field_name = match tokens.next() {
            Some(Token {
                kind: TokenKind::Identifier(name),
                ..
            }) => name,
            other => {
                return Err(unexpected_token(
                    other,
                    Some("field name".into()),
                    Some("record construction".into()),
                ));
            }
        };

        let field_start = field_token
            .map(|token| token.span)
            .unwrap_or_else(|| tokens.last_span().unwrap());

        expect_symbol(tokens, ':')?;
        skip_newlines(tokens);

        let value = parse_expression_bp(tokens, 0)?;
        let field_span = combine_spans(field_start, value.span);

        fields.push(Spanned::new(
            StructFieldInitializer {
                name: field_name,
                value,
            },
            field_span,
        ));

        skip_newlines(tokens);

        match tokens.peek().map(|token| &token.kind) {
            Some(TokenKind::Symbol(',')) => {
                tokens.next();
                skip_newlines(tokens);
            }
            Some(TokenKind::Symbol('}')) => break,
            _ => {
                return Err(unexpected_peek(
                    tokens,
                    Some("',' or '}' after record field".into()),
                    Some("record construction".into()),
                ));
            }
        }
    }

    expect_symbol(tokens, '}')?;

    Ok(Expression::StructLiteral { name, fields })
}

/// Parse unary expressions and primary expressions.
fn parse_prefix(tokens: &mut TokenStream) -> ParseResult<SpannedExpression> {
    if matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Eof) | None
    ) {
        return Err(unexpected_peek(
            tokens,
            Some("expression".into()),
            Some("expression".into()),
        ));
    }

    let token = tokens
        .next()
        .expect("non-EOF token was checked before consumption");

    let start = token.span;

    let expression = match token.kind {
        TokenKind::Integer(value) => Expression::IntegerLiteral(value),

        TokenKind::Float(value) => Expression::FloatLiteral(value),

        TokenKind::StringLiteral(value) => Expression::StringLiteral(value),

        TokenKind::CharacterLiteral(value) => Expression::CharacterLiteral(value),

        TokenKind::InterpolatedString(parts) => parse_interpolated_string(parts)?,

        TokenKind::True => Expression::BooleanLiteral(true),

        TokenKind::False => Expression::BooleanLiteral(false),

        TokenKind::Null => Expression::NullLiteral,

        TokenKind::Identifier(name) => {
            if is_struct_literal(tokens) {
                parse_struct_literal(name, tokens)?
            } else {
                Expression::Identifier(name)
            }
        }

        TokenKind::Operator(operator) if operator == "-" => {
            let operand = parse_expression_bp(tokens, 7)?;

            Expression::Unary {
                operator: UnaryOperator::Negate,
                operand: Box::new(operand),
            }
        }

        TokenKind::Operator(operator) if operator == "!" => {
            let operand = parse_expression_bp(tokens, 7)?;

            Expression::Unary {
                operator: UnaryOperator::Not,
                operand: Box::new(operand),
            }
        }

        TokenKind::Symbol('(') => parse_tuple_or_parenthesized_expression(tokens)?,

        TokenKind::LeftBracket => parse_array_expression(tokens)?,

        TokenKind::Symbol('{') => parse_brace_expression(tokens)?,

        TokenKind::Match => parse_match_expression(tokens)?,

        other => {
            return Err(unexpected_kind(
                &other,
                Some("expression".into()),
                Some("expression".into()),
                start,
            ));
        }
    };

    let end = tokens.last_span().unwrap_or(start);

    Ok(Spanned::new(expression, combine_spans(start, end)))
}

/// Convert an operator into its AST representation and precedence.
fn get_binary_operator(operator: &str) -> Option<(BinaryOperator, u8)> {
    match operator {
        "||" => Some((BinaryOperator::Or, 1)),
        "&&" => Some((BinaryOperator::And, 2)),

        "==" => Some((BinaryOperator::Equal, 3)),
        "!=" => Some((BinaryOperator::NotEqual, 3)),

        "<" => Some((BinaryOperator::LessThan, 4)),
        ">" => Some((BinaryOperator::GreaterThan, 4)),
        "<=" => Some((BinaryOperator::LessThanOrEqual, 4)),
        ">=" => Some((BinaryOperator::GreaterThanOrEqual, 4)),

        "+" => Some((BinaryOperator::Add, 5)),
        "-" => Some((BinaryOperator::Subtract, 5)),

        "*" => Some((BinaryOperator::Multiply, 6)),
        "/" => Some((BinaryOperator::Divide, 6)),
        "%" => Some((BinaryOperator::Modulo, 6)),

        _ => None,
    }
}

/// Construct a parser error using the span of the unexpected token.
fn unexpected_token(
    token: Option<Token>,
    expected: Option<String>,
    context: Option<String>,
) -> ParserError {
    match token {
        Some(token) => {
            if matches!(&token.kind, TokenKind::Eof) {
                ParserError::UnexpectedEof {
                    expected,
                    context,
                    span: token.span,
                }
            } else {
                ParserError::UnexpectedTokenAt {
                    found: format!("{:?}", token.kind),
                    expected,
                    context,
                    span: token.span,
                }
            }
        }

        // Retain compatibility for streams that end without an EOF token.
        None => ParserError::EndOfInput,
    }
}

/// Construct an error for an unexpected token kind at a known span.
fn unexpected_kind(
    kind: &TokenKind,
    expected: Option<String>,
    context: Option<String>,
    span: SourceSpan,
) -> ParserError {
    ParserError::UnexpectedTokenAt {
        found: format!("{:?}", kind),
        expected,
        context,
        span,
    }
}

/// Construct an error from the next token without consuming it.
fn unexpected_peek(
    tokens: &mut TokenStream,
    expected: Option<String>,
    context: Option<String>,
) -> ParserError {
    unexpected_token(tokens.peek().cloned(), expected, context)
}

/// Require a punctuation symbol while preserving the unexpected token.
fn expect_symbol_in_context(
    tokens: &mut TokenStream,
    expected: char,
    context: &str,
) -> ParseResult<()> {
    match tokens.peek().map(|token| &token.kind) {
        Some(TokenKind::Symbol(actual)) if *actual == expected => {
            tokens.next();
            Ok(())
        }

        _ => Err(unexpected_peek(
            tokens,
            Some(format!("'{}'", expected)),
            Some(context.into()),
        )),
    }
}

/// Require an operator while preserving the unexpected token.
fn expect_operator_in_context(
    tokens: &mut TokenStream,
    expected: &str,
    context: &str,
) -> ParseResult<()> {
    match tokens.peek().map(|token| &token.kind) {
        Some(TokenKind::Operator(actual)) if actual == expected => {
            tokens.next();
            Ok(())
        }

        _ => Err(unexpected_peek(
            tokens,
            Some(format!("operator '{}'", expected)),
            Some(context.into()),
        )),
    }
}

/// Require a specific punctuation symbol.
fn expect_symbol(tokens: &mut TokenStream, expected: char) -> ParseResult<()> {
    match tokens.next() {
        Some(Token {
            kind: TokenKind::Symbol(actual),
            ..
        }) if actual == expected => Ok(()),

        other => Err(unexpected_token(
            other,
            Some(format!("'{}'", expected)),
            None,
        )),
    }
}

/// Consume newlines only.
fn skip_newlines(tokens: &mut TokenStream) {
    while matches!(
        tokens.peek().map(|token| &token.kind),
        Some(TokenKind::Newline)
    ) {
        tokens.next();
    }
}

/// Consume statement separators.
fn skip_statement_separators(tokens: &mut TokenStream) {
    loop {
        match tokens.peek().map(|token| &token.kind) {
            Some(TokenKind::Newline) | Some(TokenKind::Symbol(';')) => {
                tokens.next();
            }

            _ => break,
        }
    }
}
