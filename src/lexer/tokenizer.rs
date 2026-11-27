// src/lexer/tokenizer.rs
use super::errors::LexerError;
use crate::source::{SourceLocation, SourceSpan};

fn point_span(line: usize, column: usize) -> SourceSpan {
    SourceSpan::point(SourceLocation::new(line, column))
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Keywords
    Let,
    Print,
    Fn,
    If,
    Else,
    While,
    For,
    In,
    Return,
    Struct,
    Enum,

    // Module system keywords
    Module,
    Import,
    Pub,
    As,

    // Identifiers
    Identifier(String),

    // Literals
    Integer(i64),
    Float(f64),
    StringLiteral(String),
    InterpolatedString(Vec<StringPart>),
    CharacterLiteral(char),
    True,
    False,
    Null,

    // Operators: +, -, *, /, %, =, ==, !=, <, >, <=, >=, &&, ||, !
    Operator(String),

    // Punctuation: ; : ( ) { } ,
    Symbol(char),
    Dot,

    LeftBracket,
    RightBracket,
    Break,
    Continue,
    Match,
    FatArrow,
    Pipe,
    Range,
    RangeInclusive,

    // Statement boundaries
    Newline,

    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StringPart {
    Text(String),
    Expression(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,

    // Retained for compatibility with the existing parser.
    pub line: usize,
    pub column: usize,

    // Complete token source range.
    pub span: SourceSpan,
}

pub struct Lexer<'a> {
    chars: std::str::Chars<'a>,
    current: Option<char>,
    line: usize,
    column: usize,
    previous_token_was_dot: bool,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        let mut chars = src.chars();
        let first = chars.next();

        Self {
            chars,
            current: first,
            line: 1,
            column: 1,
            previous_token_was_dot: false,
        }
    }

    fn advance(&mut self) {
        if let Some(ch) = self.current {
            if ch == '\n' {
                self.line += 1;
                self.column = 1;
            } else {
                self.column += 1;
            }
        }

        self.current = self.chars.next();
    }

    fn make_token(&self, kind: TokenKind, line: usize, column: usize) -> Token {
        let start = SourceLocation::new(line, column);
        let end = SourceLocation::new(self.line, self.column);

        Token {
            kind,
            line,
            column,
            span: SourceSpan::new(start, end),
        }
    }

    fn skip_horizontal_whitespace(&mut self) {
        while matches!(self.current, Some(' ' | '\t' | '\r')) {
            self.advance();
        }
    }

    fn skip_comment(&mut self) {
        while let Some(ch) = self.current {
            if ch == '\n' {
                break;
            }

            self.advance();
        }
    }

    fn identifier_or_keyword(&mut self, line: usize, column: usize) -> Token {
        let mut identifier = String::new();

        while let Some(ch) = self.current {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                identifier.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        let kind = match identifier.as_str() {
            "let" => TokenKind::Let,
            "print" => TokenKind::Print,
            "fn" => TokenKind::Fn,
            "if" => TokenKind::If,
            "else" => TokenKind::Else,
            "while" => TokenKind::While,
            "for" => TokenKind::For,
            "in" => TokenKind::In,
            "return" => TokenKind::Return,
            "struct" => TokenKind::Struct,
            "enum" => TokenKind::Enum,

            // Module system
            "module" => TokenKind::Module,
            "import" => TokenKind::Import,
            "pub" => TokenKind::Pub,
            "as" => TokenKind::As,

            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "null" => TokenKind::Null,
            "break" => TokenKind::Break,
            "continue" => TokenKind::Continue,
            "match" => TokenKind::Match,

            _ => TokenKind::Identifier(identifier),
        };

        self.make_token(kind, line, column)
    }

    fn number(&mut self, line: usize, column: usize) -> Result<Token, LexerError> {
        let mut number = String::new();
        let mut has_decimal = false;

        // Consume the integer portion.
        while let Some(ch) = self.current {
            if ch.is_ascii_digit() {
                number.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        // Consume a decimal point only if it is followed by a digit
        // and is not the beginning of a range operator.
        if !self.previous_token_was_dot
            && self.current == Some('.')
            && self
                .chars
                .clone()
                .next()
                .is_some_and(|ch| ch.is_ascii_digit())
        {
            has_decimal = true;
            number.push('.');
            self.advance();

            while let Some(ch) = self.current {
                if ch.is_ascii_digit() {
                    number.push(ch);
                    self.advance();
                } else {
                    break;
                }
            }
        }

        if has_decimal {
            let value = number
                .parse::<f64>()
                .map_err(|_| LexerError::InvalidFloatLiteral {
                    literal: number.clone(),
                    span: point_span(line, column),
                })?;

            if !value.is_finite() {
                return Err(LexerError::FloatOutOfRange {
                    literal: number,
                    span: point_span(line, column),
                });
            }

            Ok(self.make_token(TokenKind::Float(value), line, column))
        } else {
            let value = number
                .parse::<i64>()
                .map_err(|_| LexerError::InvalidIntegerLiteral {
                    literal: number.clone(),
                    span: point_span(line, column),
                })?;

            Ok(self.make_token(TokenKind::Integer(value), line, column))
        }
    }

    fn read_interpolation(&mut self) -> Result<String, LexerError> {
        // Consume opening {
        self.advance();

        let mut expression = String::new();
        let mut brace_depth = 1usize;

        let mut in_string = false;
        let mut in_character = false;
        let mut escaped = false;

        while let Some(ch) = self.current {
            if escaped {
                expression.push(ch);
                escaped = false;
                self.advance();
                continue;
            }

            if (in_string || in_character) && ch == '\\' {
                expression.push(ch);
                escaped = true;
                self.advance();
                continue;
            }

            if in_string {
                expression.push(ch);

                if ch == '"' {
                    in_string = false;
                }

                self.advance();
                continue;
            }

            if in_character {
                expression.push(ch);

                if ch == '\'' {
                    in_character = false;
                }

                self.advance();
                continue;
            }

            match ch {
                '"' => {
                    in_string = true;
                    expression.push(ch);
                }

                '\'' => {
                    in_character = true;
                    expression.push(ch);
                }

                '{' => {
                    brace_depth += 1;
                    expression.push(ch);
                }

                '}' => {
                    brace_depth -= 1;

                    if brace_depth == 0 {
                        self.advance();

                        if expression.trim().is_empty() {
                            return Err(LexerError::EmptyInterpolation {
                                span: point_span(self.line, self.column),
                            });
                        }

                        return Ok(expression);
                    }

                    expression.push(ch);
                }

                _ => {
                    // Includes newlines, which are valid inside
                    // multiline interpolation expressions.
                    expression.push(ch);
                }
            }

            self.advance();
        }

        Err(LexerError::UnterminatedInterpolation {
            span: point_span(self.line, self.column),
        })
    }

    fn string(&mut self, line: usize, column: usize) -> Result<Token, LexerError> {
        self.advance(); // Opening double quote

        let mut text = String::new();
        let mut parts = Vec::new();
        let mut has_interpolation = false;

        loop {
            match self.current {
                Some('"') => {
                    self.advance();
                    break;
                }

                Some('\\') => {
                    self.advance();

                    let escaped = match self.current {
                        Some('n') => '\n',
                        Some('t') => '\t',
                        Some('r') => '\r',
                        Some('0') => '\0',
                        Some('"') => '"',
                        Some('\\') => '\\',
                        Some('{') => '{',
                        Some('}') => '}',

                        Some(other) => {
                            return Err(LexerError::InvalidStringEscape {
                                escape: other,
                                span: point_span(self.line, self.column),
                            });
                        }

                        None => {
                            return Err(LexerError::UnterminatedEscapeSequence {
                                span: point_span(self.line, self.column),
                            });
                        }
                    };

                    text.push(escaped);
                    self.advance();
                }

                Some('{') => {
                    has_interpolation = true;

                    if !text.is_empty() {
                        parts.push(StringPart::Text(std::mem::take(&mut text)));
                    }

                    let expression = self.read_interpolation()?;

                    parts.push(StringPart::Expression(expression));
                }

                Some('\n') | None => {
                    return Err(LexerError::UnterminatedString {
                        span: point_span(line, column),
                    });
                }

                Some(ch) => {
                    text.push(ch);
                    self.advance();
                }
            }
        }

        if has_interpolation {
            if !text.is_empty() {
                parts.push(StringPart::Text(text));
            }

            Ok(self.make_token(TokenKind::InterpolatedString(parts), line, column))
        } else {
            Ok(self.make_token(TokenKind::StringLiteral(text), line, column))
        }
    }

    fn character(&mut self, line: usize, column: usize) -> Result<Token, LexerError> {
        self.advance(); // Opening single quote

        let value = match self.current {
            Some('\\') => {
                self.advance();

                let escaped = match self.current {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some('r') => '\r',
                    Some('0') => '\0',
                    Some('\'') => '\'',
                    Some('\\') => '\\',

                    Some(other) => {
                        return Err(LexerError::InvalidCharacterEscape {
                            escape: other,
                            span: point_span(line, column),
                        });
                    }

                    None => {
                        return Err(LexerError::InvalidCharacterLiteral {
                            span: point_span(line, column),
                        });
                    }
                };

                self.advance();
                escaped
            }

            Some(ch) if ch != '\'' && ch != '\n' => {
                self.advance();
                ch
            }

            _ => {
                return Err(LexerError::InvalidCharacterLiteral {
                    span: point_span(line, column),
                });
            }
        };

        if self.current != Some('\'') {
            return Err(LexerError::InvalidCharacterLength {
                span: point_span(line, column),
            });
        }

        self.advance(); // Closing single quote

        Ok(self.make_token(TokenKind::CharacterLiteral(value), line, column))
    }

    fn range_operator(&mut self, line: usize, column: usize) -> Result<Token, LexerError> {
        self.advance(); // First dot

        if self.current != Some('.') {
            return Ok(self.make_token(TokenKind::Dot, line, column));
        }

        self.advance(); // Second dot

        if self.current == Some('=') {
            self.advance();

            Ok(self.make_token(TokenKind::RangeInclusive, line, column))
        } else {
            Ok(self.make_token(TokenKind::Range, line, column))
        }
    }

    fn operator(&mut self, line: usize, column: usize) -> Result<Token, LexerError> {
        let first = self.current.unwrap();
        self.advance();

        // Match-arm operator: =>
        if first == '=' && self.current == Some('>') {
            self.advance();

            return Ok(self.make_token(TokenKind::FatArrow, line, column));
        }

        // A single | separates OR-pattern alternatives.
        // A double || remains logical OR.
        if first == '|' && self.current != Some('|') {
            return Ok(self.make_token(TokenKind::Pipe, line, column));
        }

        let mut operator = String::from(first);

        let supports_equals = matches!(first, '=' | '!' | '<' | '>');
        let supports_double = matches!(first, '&' | '|');

        if supports_equals && self.current == Some('=') {
            operator.push('=');
            self.advance();
        } else if supports_double && self.current == Some(first) {
            operator.push(first);
            self.advance();
        } else if supports_double {
            return Err(LexerError::InvalidOperator {
                operator,
                span: point_span(line, column),
            });
        }

        Ok(self.make_token(TokenKind::Operator(operator), line, column))
    }

    pub fn next_token(&mut self) -> Result<Token, LexerError> {
        let token = self.next_token_inner()?;

        self.previous_token_was_dot = matches!(&token.kind, TokenKind::Dot);

        Ok(token)
    }

    pub fn next_token_inner(&mut self) -> Result<Token, LexerError> {
        loop {
            self.skip_horizontal_whitespace();

            // Comments preserve the following newline token.
            if self.current == Some('#') {
                self.skip_comment();
                continue;
            }

            break;
        }

        let start_line = self.line;
        let start_column = self.column;

        match self.current {
            None => Ok(self.make_token(TokenKind::Eof, start_line, start_column)),

            Some('\n') => {
                self.advance();

                Ok(self.make_token(TokenKind::Newline, start_line, start_column))
            }

            Some('"') => self.string(start_line, start_column),

            Some('\'') => self.character(start_line, start_column),

            Some(ch) if ch.is_ascii_alphabetic() || ch == '_' => {
                Ok(self.identifier_or_keyword(start_line, start_column))
            }

            Some(ch) if ch.is_ascii_digit() => self.number(start_line, start_column),

            Some(ch)
                if matches!(
                    ch,
                    '+' | '-' | '*' | '/' | '%' | '=' | '!' | '<' | '>' | '&' | '|'
                ) =>
            {
                self.operator(start_line, start_column)
            }

            Some('[') => {
                self.advance();

                Ok(self.make_token(TokenKind::LeftBracket, start_line, start_column))
            }

            Some(']') => {
                self.advance();

                Ok(self.make_token(TokenKind::RightBracket, start_line, start_column))
            }

            Some(ch) if matches!(ch, ';' | ':' | '(' | ')' | '{' | '}' | ',') => {
                self.advance();

                Ok(self.make_token(TokenKind::Symbol(ch), start_line, start_column))
            }

            Some('.') => self.range_operator(start_line, start_column),

            Some(ch) => Err(LexerError::UnexpectedCharacter {
                character: ch,
                span: point_span(start_line, start_column),
            }),
        }
    }

    pub fn tokenize(src: &'a str) -> Result<Vec<Token>, LexerError> {
        let mut lexer = Lexer::new(src);
        let mut tokens = Vec::new();

        loop {
            let token = lexer.next_token()?;
            let is_eof = matches!(token.kind, TokenKind::Eof);

            tokens.push(token);

            if is_eof {
                break;
            }
        }

        Ok(tokens)
    }
}
