//! Amoskeag Lexer
//!
//! The lexical analyzer (lexer) for the Amoskeag language. This module is responsible
//! for consuming UTF-8 source text and producing a stream of tokens.
//!
//! # Features
//!
//! - Tokenizes keywords, operators, literals, identifiers, and symbols
//! - Handles whitespace and comments
//! - Provides detailed error reporting with line and column information
//! - Supports string literals with escape sequences

pub use rust_decimal::prelude::ToPrimitive;
pub use rust_decimal::Decimal;
use std::fmt;
use thiserror::Error;

/// Token types in the Amoskeag language
#[derive(Debug, Clone, PartialEq)]
pub enum TokenType {
    // Keywords
    If,
    Then,
    Else,
    End,
    Let,
    In,
    True,
    False,
    Nil,
    And,
    Or,
    Not,

    // Literals
    Number(f64),
    /// Exact base-10 decimal literal, written with a `d` suffix: `1.50d`.
    Decimal(Decimal),
    /// Exact integer literal, e.g. `42`.
    Integer(i64),
    String(String),
    Identifier(String),
    Symbol(String), // The value after the colon, e.g., :approve -> "approve"

    // Operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Caret, // ^ (exponentiation)
    Pipe,
    Dot,
    Bang, // ! (unary not)

    // Comparison
    Equal,
    NotEqual,
    Less,
    Greater,
    LessEqual,
    GreaterEqual,

    // Logical operators (symbols)
    LogicalAnd, // &&
    LogicalOr,  // ||

    // Assignment/Binding
    Assign,

    // Punctuation
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    LeftBrace,
    RightBrace,
    Comma,
    Colon,

    // Special
    Eof,
}

impl fmt::Display for TokenType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TokenType::If => write!(f, "if"),
            TokenType::Then => write!(f, "then"),
            TokenType::Else => write!(f, "else"),
            TokenType::End => write!(f, "end"),
            TokenType::Let => write!(f, "let"),
            TokenType::In => write!(f, "in"),
            TokenType::True => write!(f, "true"),
            TokenType::False => write!(f, "false"),
            TokenType::Nil => write!(f, "nil"),
            TokenType::And => write!(f, "and"),
            TokenType::Or => write!(f, "or"),
            TokenType::Not => write!(f, "not"),
            TokenType::Number(n) => write!(f, "{}", n),
            TokenType::Decimal(d) => write!(f, "{}d", d),
            TokenType::Integer(i) => write!(f, "{}", i),
            TokenType::String(s) => write!(f, "\"{}\"", s),
            TokenType::Identifier(s) => write!(f, "{}", s),
            TokenType::Symbol(s) => write!(f, ":{}", s),
            TokenType::Plus => write!(f, "+"),
            TokenType::Minus => write!(f, "-"),
            TokenType::Star => write!(f, "*"),
            TokenType::Slash => write!(f, "/"),
            TokenType::Percent => write!(f, "%"),
            TokenType::Caret => write!(f, "^"),
            TokenType::Pipe => write!(f, "|"),
            TokenType::Dot => write!(f, "."),
            TokenType::Bang => write!(f, "!"),
            TokenType::Equal => write!(f, "=="),
            TokenType::NotEqual => write!(f, "!="),
            TokenType::Less => write!(f, "<"),
            TokenType::Greater => write!(f, ">"),
            TokenType::LessEqual => write!(f, "<="),
            TokenType::GreaterEqual => write!(f, ">="),
            TokenType::LogicalAnd => write!(f, "&&"),
            TokenType::LogicalOr => write!(f, "||"),
            TokenType::Assign => write!(f, "="),
            TokenType::LeftParen => write!(f, "("),
            TokenType::RightParen => write!(f, ")"),
            TokenType::LeftBracket => write!(f, "["),
            TokenType::RightBracket => write!(f, "]"),
            TokenType::LeftBrace => write!(f, "{{"),
            TokenType::RightBrace => write!(f, "}}"),
            TokenType::Comma => write!(f, ","),
            TokenType::Colon => write!(f, ":"),
            TokenType::Eof => write!(f, "EOF"),
        }
    }
}

/// A token with location information
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub token_type: TokenType,
    pub lexeme: String,
    pub line: usize,
    pub column: usize,
}

impl Token {
    pub fn new(token_type: TokenType, lexeme: String, line: usize, column: usize) -> Self {
        Self {
            token_type,
            lexeme,
            line,
            column,
        }
    }
}

/// Lexer errors
#[derive(Error, Debug)]
pub enum LexError {
    #[error("Unexpected character '{character}' at line {line}, column {column}")]
    UnexpectedCharacter {
        character: char,
        line: usize,
        column: usize,
    },

    #[error("Unterminated string at line {line}, column {column}")]
    UnterminatedString { line: usize, column: usize },

    #[error("Unterminated brace identifier at line {line}, column {column}")]
    UnterminatedBraceIdentifier { line: usize, column: usize },

    #[error("Invalid number format at line {line}, column {column}")]
    InvalidNumber { line: usize, column: usize },

    #[error("Invalid escape sequence '\\{sequence}' at line {line}, column {column}")]
    InvalidEscape {
        sequence: char,
        line: usize,
        column: usize,
    },
}

/// The Amoskeag lexer
pub struct Lexer {
    input: Vec<char>,
    position: usize,
    line: usize,
    column: usize,
}

impl Lexer {
    /// Create a new lexer from source code
    pub fn new(input: &str) -> Self {
        Self {
            input: input.chars().collect(),
            position: 0,
            line: 1,
            column: 1,
        }
    }

    /// Tokenize the entire input
    pub fn tokenize(&mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();

        loop {
            let token = self.next_token()?;
            if token.token_type == TokenType::Eof {
                tokens.push(token);
                break;
            }
            tokens.push(token);
        }

        Ok(tokens)
    }

    /// Get the next token
    pub fn next_token(&mut self) -> Result<Token, LexError> {
        self.skip_whitespace_and_comments();

        if self.is_at_end() {
            return Ok(Token::new(
                TokenType::Eof,
                String::new(),
                self.line,
                self.column,
            ));
        }

        let start_line = self.line;
        let start_column = self.column;
        let ch = self.advance();

        match ch {
            // Single-character tokens
            '(' => Ok(self.make_token(TokenType::LeftParen, "(", start_line, start_column)),
            ')' => Ok(self.make_token(TokenType::RightParen, ")", start_line, start_column)),
            '[' => Ok(self.make_token(TokenType::LeftBracket, "[", start_line, start_column)),
            ']' => Ok(self.make_token(TokenType::RightBracket, "]", start_line, start_column)),
            '{' => {
                // Check if this is a brace-enclosed identifier
                // We need to look ahead to determine if this is {identifier} or {key: value}
                if self.is_brace_identifier() {
                    return self.scan_brace_identifier(start_line, start_column);
                }
                Ok(self.make_token(TokenType::LeftBrace, "{", start_line, start_column))
            }
            '}' => Ok(self.make_token(TokenType::RightBrace, "}", start_line, start_column)),
            ',' => Ok(self.make_token(TokenType::Comma, ",", start_line, start_column)),
            '.' => Ok(self.make_token(TokenType::Dot, ".", start_line, start_column)),
            '+' => Ok(self.make_token(TokenType::Plus, "+", start_line, start_column)),
            '-' => Ok(self.make_token(TokenType::Minus, "-", start_line, start_column)),
            '*' => Ok(self.make_token(TokenType::Star, "*", start_line, start_column)),
            '/' => Ok(self.make_token(TokenType::Slash, "/", start_line, start_column)),
            '%' => Ok(self.make_token(TokenType::Percent, "%", start_line, start_column)),
            '^' => Ok(self.make_token(TokenType::Caret, "^", start_line, start_column)),

            // Pipe or logical OR
            '|' => {
                if self.match_char('|') {
                    Ok(self.make_token(TokenType::LogicalOr, "||", start_line, start_column))
                } else {
                    Ok(self.make_token(TokenType::Pipe, "|", start_line, start_column))
                }
            }

            // Logical AND
            '&' => {
                if self.match_char('&') {
                    Ok(self.make_token(TokenType::LogicalAnd, "&&", start_line, start_column))
                } else {
                    Err(LexError::UnexpectedCharacter {
                        character: '&',
                        line: start_line,
                        column: start_column,
                    })
                }
            }

            // Two-character tokens or single character
            '=' => {
                if self.match_char('=') {
                    Ok(self.make_token(TokenType::Equal, "==", start_line, start_column))
                } else {
                    Ok(self.make_token(TokenType::Assign, "=", start_line, start_column))
                }
            }
            '!' => {
                if self.match_char('=') {
                    Ok(self.make_token(TokenType::NotEqual, "!=", start_line, start_column))
                } else {
                    Ok(self.make_token(TokenType::Bang, "!", start_line, start_column))
                }
            }
            '<' => {
                if self.match_char('=') {
                    Ok(self.make_token(TokenType::LessEqual, "<=", start_line, start_column))
                } else {
                    Ok(self.make_token(TokenType::Less, "<", start_line, start_column))
                }
            }
            '>' => {
                if self.match_char('=') {
                    Ok(self.make_token(TokenType::GreaterEqual, ">=", start_line, start_column))
                } else {
                    Ok(self.make_token(TokenType::Greater, ">", start_line, start_column))
                }
            }

            // Symbol literals
            ':' => self.scan_symbol(start_line, start_column),

            // String literals
            '"' | '\'' => self.scan_string(ch, start_line, start_column),

            // Numbers
            '0'..='9' => self.scan_number(ch, start_line, start_column),

            // Identifiers and keywords
            'a'..='z' | 'A'..='Z' | '_' => self.scan_identifier(ch, start_line, start_column),

            _ => Err(LexError::UnexpectedCharacter {
                character: ch,
                line: start_line,
                column: start_column,
            }),
        }
    }

    // Helper methods

    fn make_token(&self, token_type: TokenType, lexeme: &str, line: usize, column: usize) -> Token {
        Token::new(token_type, lexeme.to_string(), line, column)
    }

    fn is_at_end(&self) -> bool {
        self.position >= self.input.len()
    }

    fn advance(&mut self) -> char {
        debug_assert!(
            self.position < self.input.len(),
            "advance() called at end of input"
        );
        let ch = self.input[self.position];
        self.position += 1;
        if ch == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        ch
    }

    fn peek(&self) -> Option<char> {
        if self.is_at_end() {
            None
        } else {
            Some(self.input[self.position])
        }
    }

    fn peek_next(&self) -> Option<char> {
        if self.position + 1 >= self.input.len() {
            None
        } else {
            Some(self.input[self.position + 1])
        }
    }

    fn match_char(&mut self, expected: char) -> bool {
        if self.is_at_end() {
            return false;
        }
        if self.input[self.position] != expected {
            return false;
        }
        self.advance();
        true
    }

    fn skip_whitespace_and_comments(&mut self) {
        loop {
            match self.peek() {
                Some(' ') | Some('\t') | Some('\r') | Some('\n') => {
                    self.advance();
                }
                Some('#') => {
                    // Skip comment until end of line
                    while let Some(ch) = self.peek() {
                        if ch == '\n' {
                            break;
                        }
                        self.advance();
                    }
                }
                _ => break,
            }
        }
    }

    fn scan_string(
        &mut self,
        quote: char,
        start_line: usize,
        start_column: usize,
    ) -> Result<Token, LexError> {
        let mut value = String::new();

        while let Some(ch) = self.peek() {
            if ch == quote {
                self.advance(); // Consume closing quote
                let lexeme = format!("{}{}{}", quote, value, quote);
                return Ok(Token::new(
                    TokenType::String(value),
                    lexeme,
                    start_line,
                    start_column,
                ));
            }

            if ch == '\\' {
                self.advance(); // Consume backslash
                if let Some(escaped) = self.peek() {
                    self.advance();
                    let unescaped = match escaped {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '\\' => '\\',
                        '\'' => '\'',
                        '"' => '"',
                        _ => {
                            return Err(LexError::InvalidEscape {
                                sequence: escaped,
                                line: self.line,
                                column: self.column - 1,
                            });
                        }
                    };
                    value.push(unescaped);
                } else {
                    return Err(LexError::UnterminatedString {
                        line: start_line,
                        column: start_column,
                    });
                }
            } else {
                value.push(ch);
                self.advance();
            }
        }

        Err(LexError::UnterminatedString {
            line: start_line,
            column: start_column,
        })
    }

    fn scan_number(
        &mut self,
        first: char,
        start_line: usize,
        start_column: usize,
    ) -> Result<Token, LexError> {
        debug_assert!(
            first.is_ascii_digit(),
            "scan_number() called with non-digit"
        );
        let mut lexeme = String::new();
        lexeme.push(first);

        // Scan integer part
        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                lexeme.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        let mut has_fraction = false;

        // Check for decimal part
        if let Some('.') = self.peek() {
            if let Some(next) = self.peek_next() {
                if next.is_ascii_digit() {
                    has_fraction = true;
                    lexeme.push('.');
                    self.advance();

                    while let Some(ch) = self.peek() {
                        if ch.is_ascii_digit() {
                            lexeme.push(ch);
                            self.advance();
                        } else {
                            break;
                        }
                    }
                }
            }
        }

        // A trailing `d` marks an exact base-10 decimal literal: 1.50d, 100d.
        // Only consume it when it is not the start of a longer identifier, so
        // `2 days` still lexes as a number followed by an identifier.
        if let Some('d') = self.peek() {
            let followed_by_ident = self
                .peek_next()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');

            if !followed_by_ident {
                self.advance();
                return match Decimal::from_str_exact(&lexeme) {
                    Ok(dec) => Ok(Token::new(
                        TokenType::Decimal(dec),
                        format!("{}d", lexeme),
                        start_line,
                        start_column,
                    )),
                    Err(_) => Err(LexError::InvalidNumber {
                        line: start_line,
                        column: start_column,
                    }),
                };
            }
        }

        // A literal with no fractional part is an exact Integer. This matters
        // for more than precision: Integer promotes cleanly into Decimal, so
        // `19.99d * 3` works, whereas a Number would be refused as a mixed
        // binary/decimal operation. Literals that overflow i64 fall back to
        // Number rather than failing to lex.
        if !has_fraction {
            if let Ok(i) = lexeme.parse::<i64>() {
                return Ok(Token::new(
                    TokenType::Integer(i),
                    lexeme,
                    start_line,
                    start_column,
                ));
            }
        }

        match lexeme.parse::<f64>() {
            Ok(num) if num.is_finite() => Ok(Token::new(
                TokenType::Number(num),
                lexeme,
                start_line,
                start_column,
            )),
            Ok(_) => Err(LexError::InvalidNumber {
                line: start_line,
                column: start_column,
            }),
            Err(_) => Err(LexError::InvalidNumber {
                line: start_line,
                column: start_column,
            }),
        }
    }

    fn scan_identifier(
        &mut self,
        first: char,
        start_line: usize,
        start_column: usize,
    ) -> Result<Token, LexError> {
        let mut lexeme = String::new();
        lexeme.push(first);

        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                lexeme.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        let token_type = match lexeme.as_str() {
            "if" => TokenType::If,
            "then" => TokenType::Then,
            "else" => TokenType::Else,
            "end" => TokenType::End,
            "let" => TokenType::Let,
            "in" => TokenType::In,
            "true" => TokenType::True,
            "false" => TokenType::False,
            "nil" => TokenType::Nil,
            "and" => TokenType::And,
            "or" => TokenType::Or,
            "not" => TokenType::Not,
            _ => TokenType::Identifier(lexeme.clone()),
        };

        Ok(Token::new(token_type, lexeme, start_line, start_column))
    }

    fn scan_symbol(&mut self, start_line: usize, start_column: usize) -> Result<Token, LexError> {
        // Symbol is : followed by either an identifier or a string
        match self.peek() {
            Some('"') | Some('\'') => {
                let quote = self.advance();
                let mut value = String::new();

                while let Some(ch) = self.peek() {
                    if ch == quote {
                        self.advance();
                        let lexeme = format!(":{}{}{}", quote, value, quote);
                        return Ok(Token::new(
                            TokenType::Symbol(value),
                            lexeme,
                            start_line,
                            start_column,
                        ));
                    }

                    if ch == '\\' {
                        self.advance();
                        if let Some(escaped) = self.peek() {
                            self.advance();
                            let unescaped = match escaped {
                                'n' => '\n',
                                't' => '\t',
                                'r' => '\r',
                                '\\' => '\\',
                                '\'' => '\'',
                                '"' => '"',
                                _ => {
                                    return Err(LexError::InvalidEscape {
                                        sequence: escaped,
                                        line: self.line,
                                        column: self.column - 1,
                                    });
                                }
                            };
                            value.push(unescaped);
                        } else {
                            return Err(LexError::UnterminatedString {
                                line: start_line,
                                column: start_column,
                            });
                        }
                    } else {
                        value.push(ch);
                        self.advance();
                    }
                }

                Err(LexError::UnterminatedString {
                    line: start_line,
                    column: start_column,
                })
            }
            Some(ch) if ch.is_ascii_alphabetic() || ch == '_' => {
                let mut value = String::new();
                value.push(self.advance());

                while let Some(ch) = self.peek() {
                    if ch.is_ascii_alphanumeric() || ch == '_' {
                        value.push(ch);
                        self.advance();
                    } else {
                        break;
                    }
                }

                let lexeme = format!(":{}", value);
                Ok(Token::new(
                    TokenType::Symbol(value),
                    lexeme,
                    start_line,
                    start_column,
                ))
            }
            _ => {
                // Just a colon (for dictionary literals)
                Ok(Token::new(
                    TokenType::Colon,
                    ":".to_string(),
                    start_line,
                    start_column,
                ))
            }
        }
    }

    fn is_brace_identifier(&self) -> bool {
        // Look ahead to see if this looks like {identifier} vs {key: value}
        // A brace identifier should NOT contain a colon before the closing brace
        let mut i = self.position;
        let mut has_content = false;

        while i < self.input.len() {
            let ch = self.input[i];
            match ch {
                '}' => return has_content,  // Found closing brace, it's an identifier
                ':' => return false,        // Found colon, it's a dictionary
                '"' | '\'' => return false, // String literal, likely a dictionary
                _ => {
                    if !ch.is_whitespace() {
                        has_content = true;
                    }
                    i += 1;
                }
            }
        }

        false // No closing brace found
    }

    fn scan_brace_identifier(
        &mut self,
        start_line: usize,
        start_column: usize,
    ) -> Result<Token, LexError> {
        // Brace identifier: { followed by identifier with possible spaces, then }
        let mut value = String::new();

        while let Some(ch) = self.peek() {
            if ch == '}' {
                self.advance();
                let trimmed_value = value.trim();
                if trimmed_value.is_empty() {
                    return Err(LexError::UnexpectedCharacter {
                        character: '}',
                        line: self.line,
                        column: self.column - 1,
                    });
                }
                let lexeme = format!("{{{}}}", value);
                return Ok(Token::new(
                    TokenType::Identifier(trimmed_value.to_string()),
                    lexeme,
                    start_line,
                    start_column,
                ));
            }

            value.push(ch);
            self.advance();
        }

        Err(LexError::UnterminatedBraceIdentifier {
            line: start_line,
            column: start_column,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn test_keywords() {
        let input = "if else end let in true false nil and or not";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens[0].token_type, TokenType::If);
        assert_eq!(tokens[1].token_type, TokenType::Else);
        assert_eq!(tokens[2].token_type, TokenType::End);
        assert_eq!(tokens[3].token_type, TokenType::Let);
        assert_eq!(tokens[4].token_type, TokenType::In);
        assert_eq!(tokens[5].token_type, TokenType::True);
        assert_eq!(tokens[6].token_type, TokenType::False);
        assert_eq!(tokens[7].token_type, TokenType::Nil);
        assert_eq!(tokens[8].token_type, TokenType::And);
        assert_eq!(tokens[9].token_type, TokenType::Or);
        assert_eq!(tokens[10].token_type, TokenType::Not);
    }

    #[test]
    fn test_numbers() {
        let input = "123 45.67 0.5";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens[0].token_type, TokenType::Integer(123));
        assert_eq!(tokens[1].token_type, TokenType::Number(45.67));
        assert_eq!(tokens[2].token_type, TokenType::Number(0.5));
    }

    #[test]
    fn test_strings() {
        let input = r#""hello" 'world' "hello\nworld""#;
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens[0].token_type, TokenType::String("hello".to_string()));
        assert_eq!(tokens[1].token_type, TokenType::String("world".to_string()));
        assert_eq!(
            tokens[2].token_type,
            TokenType::String("hello\nworld".to_string())
        );
    }

    #[test]
    fn test_symbols() {
        let input = r#":approve :deny :"test.something""#;
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(
            tokens[0].token_type,
            TokenType::Symbol("approve".to_string())
        );
        assert_eq!(tokens[1].token_type, TokenType::Symbol("deny".to_string()));
        assert_eq!(
            tokens[2].token_type,
            TokenType::Symbol("test.something".to_string())
        );
    }

    #[test]
    fn test_operators() {
        let input = "+ - * / % | . == != < > <= >=";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens[0].token_type, TokenType::Plus);
        assert_eq!(tokens[1].token_type, TokenType::Minus);
        assert_eq!(tokens[2].token_type, TokenType::Star);
        assert_eq!(tokens[3].token_type, TokenType::Slash);
        assert_eq!(tokens[4].token_type, TokenType::Percent);
        assert_eq!(tokens[5].token_type, TokenType::Pipe);
        assert_eq!(tokens[6].token_type, TokenType::Dot);
        assert_eq!(tokens[7].token_type, TokenType::Equal);
        assert_eq!(tokens[8].token_type, TokenType::NotEqual);
        assert_eq!(tokens[9].token_type, TokenType::Less);
        assert_eq!(tokens[10].token_type, TokenType::Greater);
        assert_eq!(tokens[11].token_type, TokenType::LessEqual);
        assert_eq!(tokens[12].token_type, TokenType::GreaterEqual);
    }

    #[test]
    fn test_comments() {
        let input = "let x = 5 # this is a comment\n# another comment\nlet y = 10";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens[0].token_type, TokenType::Let);
        assert_eq!(tokens[1].token_type, TokenType::Identifier("x".to_string()));
        assert_eq!(tokens[2].token_type, TokenType::Assign);
        assert_eq!(tokens[3].token_type, TokenType::Integer(5));
        assert_eq!(tokens[4].token_type, TokenType::Let);
        assert_eq!(tokens[5].token_type, TokenType::Identifier("y".to_string()));
    }

    #[test]
    fn test_complete_expression() {
        let input = r#"
            if driver.age > 16
              :continue
            else
              :deny
            end
        "#;
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens[0].token_type, TokenType::If);
        assert_eq!(
            tokens[1].token_type,
            TokenType::Identifier("driver".to_string())
        );
        assert_eq!(tokens[2].token_type, TokenType::Dot);
        assert_eq!(
            tokens[3].token_type,
            TokenType::Identifier("age".to_string())
        );
        assert_eq!(tokens[4].token_type, TokenType::Greater);
        assert_eq!(tokens[5].token_type, TokenType::Integer(16));
        assert_eq!(
            tokens[6].token_type,
            TokenType::Symbol("continue".to_string())
        );
        assert_eq!(tokens[7].token_type, TokenType::Else);
        assert_eq!(tokens[8].token_type, TokenType::Symbol("deny".to_string()));
        assert_eq!(tokens[9].token_type, TokenType::End);
    }

    #[test]
    fn test_pipe_expression() {
        let input = "salesperson.name | downcase";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(
            tokens[0].token_type,
            TokenType::Identifier("salesperson".to_string())
        );
        assert_eq!(tokens[1].token_type, TokenType::Dot);
        assert_eq!(
            tokens[2].token_type,
            TokenType::Identifier("name".to_string())
        );
        assert_eq!(tokens[3].token_type, TokenType::Pipe);
        assert_eq!(
            tokens[4].token_type,
            TokenType::Identifier("downcase".to_string())
        );
    }

    #[test]
    fn test_error_unterminated_string() {
        let input = r#""unterminated"#;
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_err());

        if let Err(LexError::UnterminatedString { line, column }) = result {
            assert_eq!(line, 1);
            assert_eq!(column, 1);
        } else {
            panic!("Expected UnterminatedString error");
        }
    }

    #[test]
    fn test_error_unexpected_character() {
        let input = "@";
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_err());

        if let Err(LexError::UnexpectedCharacter {
            character,
            line,
            column,
        }) = result
        {
            assert_eq!(character, '@');
            assert_eq!(line, 1);
            assert_eq!(column, 1);
        } else {
            panic!("Expected UnexpectedCharacter error");
        }
    }

    #[test]
    fn test_error_invalid_escape() {
        let input = r#""hello\x""#;
        let mut lexer = Lexer::new(input);
        let result = lexer.tokenize();
        assert!(result.is_err());

        if let Err(LexError::InvalidEscape { sequence, .. }) = result {
            assert_eq!(sequence, 'x');
        } else {
            panic!("Expected InvalidEscape error");
        }
    }

    #[test]
    fn test_line_and_column_tracking() {
        let input = "let\nx\n=\n5";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens[0].line, 1); // let
        assert_eq!(tokens[1].line, 2); // x
        assert_eq!(tokens[2].line, 3); // =
        assert_eq!(tokens[3].line, 4); // 5
    }

    #[test]
    fn test_multiline_comment() {
        let input = "# comment\nlet x = 5\n# another comment";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        // Should have: let, x, =, 5, EOF
        assert_eq!(tokens.len(), 5);
        assert_eq!(tokens[0].token_type, TokenType::Let);
    }

    #[test]
    fn test_escape_sequences() {
        let input = r#""hello\nworld\t\r\\\"\'""#;
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(
            tokens[0].token_type,
            TokenType::String("hello\nworld\t\r\\\"'".to_string())
        );
    }

    #[test]
    fn test_number_formats() {
        let input = "0 123 0.5 123.456 .0";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens[0].token_type, TokenType::Integer(0));
        assert_eq!(tokens[1].token_type, TokenType::Integer(123));
        assert_eq!(tokens[2].token_type, TokenType::Number(0.5));
        assert_eq!(tokens[3].token_type, TokenType::Number(123.456));
        // .0 should be tokenized as . and 0
        assert_eq!(tokens[4].token_type, TokenType::Dot);
        assert_eq!(tokens[5].token_type, TokenType::Integer(0));
    }

    #[test]
    fn test_whitespace_handling() {
        let input = "  let   x   =   5  ";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        // Should have: let, x, =, 5, EOF
        assert_eq!(tokens.len(), 5);
        assert_eq!(tokens[0].token_type, TokenType::Let);
    }

    #[test]
    fn test_single_and_double_quotes() {
        let input = r#""double" 'single'"#;
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(
            tokens[0].token_type,
            TokenType::String("double".to_string())
        );
        assert_eq!(
            tokens[1].token_type,
            TokenType::String("single".to_string())
        );
    }

    #[test]
    fn test_symbol_with_quotes() {
        let input = r#":simple :"with spaces" :'single quoted'"#;
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(
            tokens[0].token_type,
            TokenType::Symbol("simple".to_string())
        );
        assert_eq!(
            tokens[1].token_type,
            TokenType::Symbol("with spaces".to_string())
        );
        assert_eq!(
            tokens[2].token_type,
            TokenType::Symbol("single quoted".to_string())
        );
    }

    #[test]
    fn test_colon_in_dictionary() {
        let input = r#"{"key": "value"}"#;
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens[0].token_type, TokenType::LeftBrace);
        assert_eq!(tokens[1].token_type, TokenType::String("key".to_string()));
        assert_eq!(tokens[2].token_type, TokenType::Colon);
        assert_eq!(tokens[3].token_type, TokenType::String("value".to_string()));
        assert_eq!(tokens[4].token_type, TokenType::RightBrace);
    }

    #[test]
    fn test_exclamation_mark() {
        let input = "!";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].token_type, TokenType::Bang);
    }

    #[test]
    fn test_empty_input() {
        let input = "";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].token_type, TokenType::Eof);
    }

    #[test]
    fn test_all_operators() {
        let input = "+ - * / % | . == != < > <= >= =";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        let expected = vec![
            TokenType::Plus,
            TokenType::Minus,
            TokenType::Star,
            TokenType::Slash,
            TokenType::Percent,
            TokenType::Pipe,
            TokenType::Dot,
            TokenType::Equal,
            TokenType::NotEqual,
            TokenType::Less,
            TokenType::Greater,
            TokenType::LessEqual,
            TokenType::GreaterEqual,
            TokenType::Assign,
            TokenType::Eof,
        ];

        for (i, expected_type) in expected.iter().enumerate() {
            assert_eq!(tokens[i].token_type, *expected_type);
        }
    }

    #[test]
    fn test_identifiers_with_underscores() {
        let input = "_start middle_ _under_score_";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        assert_eq!(
            tokens[0].token_type,
            TokenType::Identifier("_start".to_string())
        );
        assert_eq!(
            tokens[1].token_type,
            TokenType::Identifier("middle_".to_string())
        );
        assert_eq!(
            tokens[2].token_type,
            TokenType::Identifier("_under_score_".to_string())
        );
    }

    #[test]
    fn test_logical_and_operator() {
        let input = "&&";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].token_type, TokenType::LogicalAnd);
    }

    #[test]
    fn test_logical_or_operator() {
        let input = "||";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].token_type, TokenType::LogicalOr);
    }

    #[test]
    fn test_pipe_vs_logical_or() {
        let input = "| ||";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].token_type, TokenType::Pipe);
        assert_eq!(tokens[1].token_type, TokenType::LogicalOr);
    }

    #[test]
    fn test_bang_operator() {
        let input = "!true";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].token_type, TokenType::Bang);
        assert_eq!(tokens[1].token_type, TokenType::True);
    }

    #[test]
    fn test_bang_vs_not_equal() {
        let input = "! !=";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].token_type, TokenType::Bang);
        assert_eq!(tokens[1].token_type, TokenType::NotEqual);
    }

    #[test]
    fn test_all_logical_operators() {
        let input = "and or && || not !";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].token_type, TokenType::And);
        assert_eq!(tokens[1].token_type, TokenType::Or);
        assert_eq!(tokens[2].token_type, TokenType::LogicalAnd);
        assert_eq!(tokens[3].token_type, TokenType::LogicalOr);
        assert_eq!(tokens[4].token_type, TokenType::Not);
        assert_eq!(tokens[5].token_type, TokenType::Bang);
    }

    #[test]
    fn test_brace_identifier() {
        let input = "{Customer Ratio}";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(
            tokens[0].token_type,
            TokenType::Identifier("Customer Ratio".to_string())
        );
    }

    #[test]
    fn test_brace_identifier_with_extra_spaces() {
        let input = "{  Customer Ratio  }";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(
            tokens[0].token_type,
            TokenType::Identifier("Customer Ratio".to_string())
        );
    }

    #[test]
    fn test_brace_identifier_in_expression() {
        let input = "{Customer Ratio} > 0.5";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(
            tokens[0].token_type,
            TokenType::Identifier("Customer Ratio".to_string())
        );
        assert_eq!(tokens[1].token_type, TokenType::Greater);
        assert_eq!(tokens[2].token_type, TokenType::Number(0.5));
    }

    #[test]
    fn test_brace_identifier_with_special_chars() {
        let input = "{Total Revenue (USD)}";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(
            tokens[0].token_type,
            TokenType::Identifier("Total Revenue (USD)".to_string())
        );
    }

    #[test]
    fn test_brace_identifier_vs_dictionary() {
        let input = r#"{name: "test"}"#;
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].token_type, TokenType::LeftBrace);
        assert_eq!(
            tokens[1].token_type,
            TokenType::Identifier("name".to_string())
        );
        assert_eq!(tokens[2].token_type, TokenType::Colon);
    }

    #[test]
    fn test_unterminated_brace_no_colon() {
        // Without a closing brace and no colon, this is treated as dictionary start
        // followed by two identifiers, which is valid lexically (parser will catch the error)
        let input = "{Customer Ratio";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].token_type, TokenType::LeftBrace);
        assert_eq!(
            tokens[1].token_type,
            TokenType::Identifier("Customer".to_string())
        );
        assert_eq!(
            tokens[2].token_type,
            TokenType::Identifier("Ratio".to_string())
        );
    }

    #[test]
    fn test_error_unterminated_brace_identifier_with_closing() {
        // If we explicitly start scanning a brace identifier but don't close it
        // This would only happen in edge cases
        let input = "{ abc";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        // This gets treated as a dictionary literal without closing brace
        assert_eq!(tokens[0].token_type, TokenType::LeftBrace);
    }

    #[test]
    fn test_empty_braces_is_dictionary() {
        let input = "{}";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens[0].token_type, TokenType::LeftBrace);
        assert_eq!(tokens[1].token_type, TokenType::RightBrace);
    }

    #[test]
    fn test_mixed_case_keywords() {
        let input = "if IF If";
        let mut lexer = Lexer::new(input);
        let tokens = lexer.tokenize().unwrap();

        // Only lowercase "if" is a keyword
        assert_eq!(tokens[0].token_type, TokenType::If);
        assert_eq!(
            tokens[1].token_type,
            TokenType::Identifier("IF".to_string())
        );
        assert_eq!(
            tokens[2].token_type,
            TokenType::Identifier("If".to_string())
        );
    }

    // ---- Helpers for the expanded suite ----

    fn types(input: &str) -> Vec<TokenType> {
        Lexer::new(input)
            .tokenize()
            .unwrap()
            .into_iter()
            .map(|t| t.token_type)
            .collect()
    }

    fn single(input: &str) -> Token {
        let tokens = Lexer::new(input).tokenize().unwrap();
        assert_eq!(
            tokens.len(),
            2,
            "expected one token plus EOF for {:?}",
            input
        );
        tokens.into_iter().next().unwrap()
    }

    fn lex_err(input: &str) -> LexError {
        match Lexer::new(input).tokenize() {
            Ok(tokens) => panic!("expected error for {:?}, got {:?}", input, tokens),
            Err(e) => e,
        }
    }

    fn dec(s: &str) -> Decimal {
        s.parse().unwrap()
    }

    // ---- Every token kind ----

    #[test]
    fn test_every_keyword_including_then() {
        assert_eq!(
            types("if then else end let in true false nil and or not"),
            vec![
                TokenType::If,
                TokenType::Then,
                TokenType::Else,
                TokenType::End,
                TokenType::Let,
                TokenType::In,
                TokenType::True,
                TokenType::False,
                TokenType::Nil,
                TokenType::And,
                TokenType::Or,
                TokenType::Not,
                TokenType::Eof,
            ]
        );
    }

    #[test]
    fn test_keyword_prefixes_are_identifiers() {
        assert_eq!(
            types("iff ending lets nil_value truthy android"),
            vec![
                TokenType::Identifier("iff".to_string()),
                TokenType::Identifier("ending".to_string()),
                TokenType::Identifier("lets".to_string()),
                TokenType::Identifier("nil_value".to_string()),
                TokenType::Identifier("truthy".to_string()),
                TokenType::Identifier("android".to_string()),
                TokenType::Eof,
            ]
        );
    }

    #[test]
    fn test_every_punctuation_and_operator() {
        assert_eq!(
            types("( ) [ ] { } , . + - * / % ^ | || && = == ! != < <= > >= :"),
            vec![
                TokenType::LeftParen,
                TokenType::RightParen,
                TokenType::LeftBracket,
                TokenType::RightBracket,
                TokenType::LeftBrace,
                TokenType::RightBrace,
                TokenType::Comma,
                TokenType::Dot,
                TokenType::Plus,
                TokenType::Minus,
                TokenType::Star,
                TokenType::Slash,
                TokenType::Percent,
                TokenType::Caret,
                TokenType::Pipe,
                TokenType::LogicalOr,
                TokenType::LogicalAnd,
                TokenType::Assign,
                TokenType::Equal,
                TokenType::Bang,
                TokenType::NotEqual,
                TokenType::Less,
                TokenType::LessEqual,
                TokenType::Greater,
                TokenType::GreaterEqual,
                TokenType::Colon,
                TokenType::Eof,
            ]
        );
    }

    #[test]
    fn test_operators_without_whitespace() {
        assert_eq!(
            types("a<=b>=c==d!=e"),
            vec![
                TokenType::Identifier("a".to_string()),
                TokenType::LessEqual,
                TokenType::Identifier("b".to_string()),
                TokenType::GreaterEqual,
                TokenType::Identifier("c".to_string()),
                TokenType::Equal,
                TokenType::Identifier("d".to_string()),
                TokenType::NotEqual,
                TokenType::Identifier("e".to_string()),
                TokenType::Eof,
            ]
        );
        // Three '=' lex as '==' then '='.
        assert_eq!(
            types("==="),
            vec![TokenType::Equal, TokenType::Assign, TokenType::Eof]
        );
        // Three '|' lex as '||' then '|'.
        assert_eq!(
            types("|||"),
            vec![TokenType::LogicalOr, TokenType::Pipe, TokenType::Eof]
        );
    }

    #[test]
    fn test_operator_lexemes() {
        for (input, lexeme) in [
            ("==", "=="),
            ("!=", "!="),
            ("<=", "<="),
            (">=", ">="),
            ("&&", "&&"),
            ("||", "||"),
            ("^", "^"),
            ("!", "!"),
        ] {
            assert_eq!(single(input).lexeme, lexeme);
        }
    }

    #[test]
    fn test_caret_operator() {
        assert_eq!(
            types("2^3"),
            vec![
                TokenType::Integer(2),
                TokenType::Caret,
                TokenType::Integer(3),
                TokenType::Eof,
            ]
        );
    }

    #[test]
    fn test_lone_ampersand_is_error() {
        match lex_err("a & b") {
            LexError::UnexpectedCharacter {
                character,
                line,
                column,
            } => {
                assert_eq!(character, '&');
                assert_eq!(line, 1);
                assert_eq!(column, 3);
            }
            other => panic!("unexpected error {:?}", other),
        }
        assert!(matches!(
            lex_err("&"),
            LexError::UnexpectedCharacter { character: '&', .. }
        ));
    }

    #[test]
    fn test_unexpected_characters() {
        for (input, expected) in [
            ("@", '@'),
            ("$", '$'),
            ("~", '~'),
            ("`", '`'),
            (";", ';'),
            ("?", '?'),
        ] {
            match lex_err(input) {
                LexError::UnexpectedCharacter { character, .. } => assert_eq!(character, expected),
                other => panic!("unexpected error {:?}", other),
            }
        }
    }

    #[test]
    fn test_non_ascii_identifier_is_error() {
        match lex_err("café") {
            LexError::UnexpectedCharacter {
                character,
                line,
                column,
            } => {
                assert_eq!(character, 'é');
                assert_eq!(line, 1);
                // Columns count characters, not bytes.
                assert_eq!(column, 4);
            }
            other => panic!("unexpected error {:?}", other),
        }
    }

    // ---- Numeric literals ----

    #[test]
    fn test_integer_literals() {
        assert_eq!(single("0").token_type, TokenType::Integer(0));
        assert_eq!(single("007").token_type, TokenType::Integer(7));
        assert_eq!(single("007").lexeme, "007");
        assert_eq!(
            single("9223372036854775807").token_type,
            TokenType::Integer(i64::MAX)
        );
    }

    #[test]
    fn test_integer_overflow_falls_back_to_number() {
        let tok = single("9223372036854775808");
        assert_eq!(tok.token_type, TokenType::Number(9223372036854775808.0));
        assert_eq!(tok.lexeme, "9223372036854775808");
    }

    #[test]
    fn test_negative_number_is_minus_then_literal() {
        assert_eq!(
            types("-5"),
            vec![TokenType::Minus, TokenType::Integer(5), TokenType::Eof]
        );
    }

    #[test]
    fn test_float_literals() {
        assert_eq!(single("0.0").token_type, TokenType::Number(0.0));
        assert_eq!(single("12.375").token_type, TokenType::Number(12.375));
        assert_eq!(single("10.50").lexeme, "10.50");
    }

    #[test]
    fn test_float_overflow_is_invalid_number() {
        let huge = format!("{}.0", "9".repeat(400));
        match lex_err(&huge) {
            LexError::InvalidNumber { line, column } => {
                assert_eq!(line, 1);
                assert_eq!(column, 1);
            }
            other => panic!("unexpected error {:?}", other),
        }
        // An integer literal too large even for f64.
        assert!(matches!(
            lex_err(&"9".repeat(400)),
            LexError::InvalidNumber { .. }
        ));
    }

    #[test]
    fn test_trailing_dot_is_not_fraction() {
        assert_eq!(
            types("1."),
            vec![TokenType::Integer(1), TokenType::Dot, TokenType::Eof]
        );
        assert_eq!(
            types("1.abs"),
            vec![
                TokenType::Integer(1),
                TokenType::Dot,
                TokenType::Identifier("abs".to_string()),
                TokenType::Eof,
            ]
        );
    }

    #[test]
    fn test_leading_dot_is_not_fraction() {
        assert_eq!(
            types(".5"),
            vec![TokenType::Dot, TokenType::Integer(5), TokenType::Eof]
        );
    }

    #[test]
    fn test_double_dot_number() {
        assert_eq!(
            types("1.2.3"),
            vec![
                TokenType::Number(1.2),
                TokenType::Dot,
                TokenType::Integer(3),
                TokenType::Eof,
            ]
        );
    }

    #[test]
    fn test_exponent_notation_not_supported() {
        assert_eq!(
            types("1e5"),
            vec![
                TokenType::Integer(1),
                TokenType::Identifier("e5".to_string()),
                TokenType::Eof,
            ]
        );
    }

    #[test]
    fn test_decimal_literals() {
        let tok = single("1.50d");
        assert_eq!(tok.token_type, TokenType::Decimal(dec("1.50")));
        assert_eq!(tok.lexeme, "1.50d");
        // Scale is preserved.
        if let TokenType::Decimal(d) = tok.token_type {
            assert_eq!(d.scale(), 2);
        }

        let tok = single("100d");
        assert_eq!(tok.token_type, TokenType::Decimal(dec("100")));
        assert_eq!(tok.lexeme, "100d");

        assert_eq!(single("0d").token_type, TokenType::Decimal(Decimal::ZERO));
        assert_eq!(single("0.1d").token_type, TokenType::Decimal(dec("0.1")));
    }

    #[test]
    fn test_decimal_suffix_followed_by_punctuation() {
        assert_eq!(
            types("1.5d+2d)"),
            vec![
                TokenType::Decimal(dec("1.5")),
                TokenType::Plus,
                TokenType::Decimal(dec("2")),
                TokenType::RightParen,
                TokenType::Eof,
            ]
        );
    }

    #[test]
    fn test_number_followed_by_identifier_starting_with_d() {
        assert_eq!(
            types("2 days"),
            vec![
                TokenType::Integer(2),
                TokenType::Identifier("days".to_string()),
                TokenType::Eof,
            ]
        );
        assert_eq!(
            types("2days"),
            vec![
                TokenType::Integer(2),
                TokenType::Identifier("days".to_string()),
                TokenType::Eof,
            ]
        );
        assert_eq!(
            types("1.5d_x"),
            vec![
                TokenType::Number(1.5),
                TokenType::Identifier("d_x".to_string()),
                TokenType::Eof,
            ]
        );
        assert_eq!(
            types("3d2"),
            vec![
                TokenType::Integer(3),
                TokenType::Identifier("d2".to_string()),
                TokenType::Eof,
            ]
        );
    }

    #[test]
    fn test_decimal_out_of_range_is_invalid_number() {
        // One more than Decimal::MAX (2^96 - 1).
        match lex_err("x + 79228162514264337593543950336d") {
            LexError::InvalidNumber { line, column } => {
                assert_eq!(line, 1);
                assert_eq!(column, 5);
            }
            other => panic!("unexpected error {:?}", other),
        }
    }

    #[test]
    fn test_number_then_identifier_without_space() {
        assert_eq!(
            types("12abc"),
            vec![
                TokenType::Integer(12),
                TokenType::Identifier("abc".to_string()),
                TokenType::Eof,
            ]
        );
    }

    // ---- Strings ----

    #[test]
    fn test_every_escape_in_both_quote_styles() {
        assert_eq!(
            single(r#""a\nb\tc\rd\\e\'f\"g""#).token_type,
            TokenType::String("a\nb\tc\rd\\e'f\"g".to_string())
        );
        assert_eq!(
            single(r#"'a\nb\tc\rd\\e\'f\"g'"#).token_type,
            TokenType::String("a\nb\tc\rd\\e'f\"g".to_string())
        );
    }

    #[test]
    fn test_other_quote_inside_string_needs_no_escape() {
        assert_eq!(
            single(r#""it's""#).token_type,
            TokenType::String("it's".to_string())
        );
        assert_eq!(
            single(r#"'say "hi"'"#).token_type,
            TokenType::String("say \"hi\"".to_string())
        );
    }

    #[test]
    fn test_empty_strings() {
        let tok = single(r#""""#);
        assert_eq!(tok.token_type, TokenType::String(String::new()));
        assert_eq!(tok.lexeme, "\"\"");
        assert_eq!(single("''").token_type, TokenType::String(String::new()));
    }

    #[test]
    fn test_string_lexeme_and_unicode_content() {
        let tok = single("'héllo ✓'");
        assert_eq!(tok.token_type, TokenType::String("héllo ✓".to_string()));
        assert_eq!(tok.lexeme, "'héllo ✓'");
    }

    #[test]
    fn test_multiline_string_literal() {
        let tokens = Lexer::new("\"a\nb\" x").tokenize().unwrap();
        assert_eq!(tokens[0].token_type, TokenType::String("a\nb".to_string()));
        assert_eq!(tokens[0].line, 1);
        assert_eq!(tokens[1].line, 2);
        assert_eq!(tokens[1].column, 4);
    }

    #[test]
    fn test_unterminated_string_reports_start_position() {
        match lex_err("x = \n  \"abc") {
            LexError::UnterminatedString { line, column } => {
                assert_eq!(line, 2);
                assert_eq!(column, 3);
            }
            other => panic!("unexpected error {:?}", other),
        }
        assert!(matches!(
            lex_err("'abc\""),
            LexError::UnterminatedString { line: 1, column: 1 }
        ));
    }

    #[test]
    fn test_unterminated_string_after_escaped_quote() {
        assert!(matches!(
            lex_err(r#""abc\""#),
            LexError::UnterminatedString { line: 1, column: 1 }
        ));
    }

    #[test]
    fn test_string_ending_in_backslash_is_unterminated() {
        assert!(matches!(
            lex_err("\"abc\\"),
            LexError::UnterminatedString { line: 1, column: 1 }
        ));
    }

    #[test]
    fn test_invalid_escape_position() {
        match lex_err(r#"  "ab\q""#) {
            LexError::InvalidEscape {
                sequence,
                line,
                column,
            } => {
                assert_eq!(sequence, 'q');
                assert_eq!(line, 1);
                assert_eq!(column, 7);
            }
            other => panic!("unexpected error {:?}", other),
        }
        assert!(matches!(
            lex_err(r#"'\0'"#),
            LexError::InvalidEscape { sequence: '0', .. }
        ));
    }

    // ---- Symbols ----

    #[test]
    fn test_symbol_lexemes_and_forms() {
        let tok = single(":approve_all2");
        assert_eq!(
            tok.token_type,
            TokenType::Symbol("approve_all2".to_string())
        );
        assert_eq!(tok.lexeme, ":approve_all2");

        let tok = single(":_private");
        assert_eq!(tok.token_type, TokenType::Symbol("_private".to_string()));

        let tok = single(":'single quoted'");
        assert_eq!(
            tok.token_type,
            TokenType::Symbol("single quoted".to_string())
        );
        assert_eq!(tok.lexeme, ":'single quoted'");

        let tok = single(r#":"""#);
        assert_eq!(tok.token_type, TokenType::Symbol(String::new()));
    }

    #[test]
    fn test_keyword_as_symbol() {
        assert_eq!(
            single(":if").token_type,
            TokenType::Symbol("if".to_string())
        );
        assert_eq!(
            single(":nil").token_type,
            TokenType::Symbol("nil".to_string())
        );
    }

    #[test]
    fn test_quoted_symbol_escapes() {
        assert_eq!(
            single(r#":"a\nb\tc\rd\\e\'f\"g""#).token_type,
            TokenType::Symbol("a\nb\tc\rd\\e'f\"g".to_string())
        );
    }

    #[test]
    fn test_quoted_symbol_invalid_escape() {
        match lex_err(r#":"a\zb""#) {
            LexError::InvalidEscape {
                sequence,
                line,
                column,
            } => {
                assert_eq!(sequence, 'z');
                assert_eq!(line, 1);
                assert_eq!(column, 5);
            }
            other => panic!("unexpected error {:?}", other),
        }
    }

    #[test]
    fn test_quoted_symbol_unterminated() {
        assert!(matches!(
            lex_err(r#"x :"abc"#),
            LexError::UnterminatedString { line: 1, column: 3 }
        ));
        assert!(matches!(
            lex_err(":'abc\\"),
            LexError::UnterminatedString { line: 1, column: 1 }
        ));
    }

    #[test]
    fn test_colon_followed_by_non_identifier() {
        assert_eq!(
            types(":1"),
            vec![TokenType::Colon, TokenType::Integer(1), TokenType::Eof]
        );
        assert_eq!(
            types(": a"),
            vec![
                TokenType::Colon,
                TokenType::Identifier("a".to_string()),
                TokenType::Eof,
            ]
        );
        assert_eq!(types(":"), vec![TokenType::Colon, TokenType::Eof]);
        assert_eq!(
            types("::a"),
            vec![
                TokenType::Colon,
                TokenType::Symbol("a".to_string()),
                TokenType::Eof,
            ]
        );
    }

    #[test]
    fn test_symbol_stops_at_dot() {
        assert_eq!(
            types(":a.b"),
            vec![
                TokenType::Symbol("a".to_string()),
                TokenType::Dot,
                TokenType::Identifier("b".to_string()),
                TokenType::Eof,
            ]
        );
    }

    // ---- Brace identifiers ----

    #[test]
    fn test_brace_identifier_lexeme_keeps_padding() {
        let tok = single("{  my var }");
        assert_eq!(tok.token_type, TokenType::Identifier("my var".to_string()));
        assert_eq!(tok.lexeme, "{  my var }");
    }

    #[test]
    fn test_whitespace_only_braces_are_dictionary() {
        assert_eq!(
            types("{   }"),
            vec![TokenType::LeftBrace, TokenType::RightBrace, TokenType::Eof]
        );
    }

    #[test]
    fn test_brace_with_quote_is_dictionary() {
        assert_eq!(
            types("{\"a\"}"),
            vec![
                TokenType::LeftBrace,
                TokenType::String("a".to_string()),
                TokenType::RightBrace,
                TokenType::Eof,
            ]
        );
    }

    #[test]
    fn test_unclosed_brace_is_left_brace() {
        assert_eq!(
            types("{ a"),
            vec![
                TokenType::LeftBrace,
                TokenType::Identifier("a".to_string()),
                TokenType::Eof,
            ]
        );
    }

    // ---- Comments and whitespace ----

    #[test]
    fn test_comment_at_end_without_newline() {
        assert_eq!(
            types("1 # trailing"),
            vec![TokenType::Integer(1), TokenType::Eof]
        );
        assert_eq!(types("# only a comment"), vec![TokenType::Eof]);
    }

    #[test]
    fn test_comment_markers_inside_strings_are_kept() {
        assert_eq!(
            single("\"# not a comment\"").token_type,
            TokenType::String("# not a comment".to_string())
        );
    }

    #[test]
    fn test_whitespace_only_input() {
        let tokens = Lexer::new(" \t\r\n \n").tokenize().unwrap();
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].token_type, TokenType::Eof);
        assert_eq!(tokens[0].line, 3);
        assert_eq!(tokens[0].column, 1);
    }

    #[test]
    fn test_crlf_line_endings() {
        let tokens = Lexer::new("a\r\nb").tokenize().unwrap();
        assert_eq!(tokens[1].token_type, TokenType::Identifier("b".to_string()));
        assert_eq!(tokens[1].line, 2);
        assert_eq!(tokens[1].column, 1);
    }

    #[test]
    fn test_positions_after_comment_and_tabs() {
        let tokens = Lexer::new("# c\n\tx  +\n  :ok").tokenize().unwrap();
        assert_eq!((tokens[0].line, tokens[0].column), (2, 2));
        assert_eq!((tokens[1].line, tokens[1].column), (2, 5));
        assert_eq!((tokens[2].line, tokens[2].column), (3, 3));
        assert_eq!((tokens[3].line, tokens[3].column), (3, 6));
        assert_eq!(tokens[3].token_type, TokenType::Eof);
    }

    #[test]
    fn test_error_position_on_later_line() {
        match lex_err("a\nb\n   @") {
            LexError::UnexpectedCharacter { line, column, .. } => {
                assert_eq!(line, 3);
                assert_eq!(column, 4);
            }
            other => panic!("unexpected error {:?}", other),
        }
    }

    // ---- next_token ----

    #[test]
    fn test_next_token_repeats_eof() {
        let mut lexer = Lexer::new("x");
        assert_eq!(
            lexer.next_token().unwrap().token_type,
            TokenType::Identifier("x".to_string())
        );
        assert_eq!(lexer.next_token().unwrap().token_type, TokenType::Eof);
        assert_eq!(lexer.next_token().unwrap().token_type, TokenType::Eof);
    }

    #[test]
    fn test_token_new() {
        let tok = Token::new(TokenType::Plus, "+".to_string(), 3, 7);
        assert_eq!(tok.token_type, TokenType::Plus);
        assert_eq!(tok.lexeme, "+");
        assert_eq!(tok.line, 3);
        assert_eq!(tok.column, 7);
    }

    // ---- Display ----

    #[test]
    fn test_token_type_display() {
        let cases: Vec<(TokenType, &str)> = vec![
            (TokenType::If, "if"),
            (TokenType::Then, "then"),
            (TokenType::Else, "else"),
            (TokenType::End, "end"),
            (TokenType::Let, "let"),
            (TokenType::In, "in"),
            (TokenType::True, "true"),
            (TokenType::False, "false"),
            (TokenType::Nil, "nil"),
            (TokenType::And, "and"),
            (TokenType::Or, "or"),
            (TokenType::Not, "not"),
            (TokenType::Number(1.5), "1.5"),
            (TokenType::Decimal(dec("1.50")), "1.50d"),
            (TokenType::Integer(42), "42"),
            (TokenType::String("s".to_string()), "\"s\""),
            (TokenType::Identifier("id".to_string()), "id"),
            (TokenType::Symbol("sym".to_string()), ":sym"),
            (TokenType::Plus, "+"),
            (TokenType::Minus, "-"),
            (TokenType::Star, "*"),
            (TokenType::Slash, "/"),
            (TokenType::Percent, "%"),
            (TokenType::Caret, "^"),
            (TokenType::Pipe, "|"),
            (TokenType::Dot, "."),
            (TokenType::Bang, "!"),
            (TokenType::Equal, "=="),
            (TokenType::NotEqual, "!="),
            (TokenType::Less, "<"),
            (TokenType::Greater, ">"),
            (TokenType::LessEqual, "<="),
            (TokenType::GreaterEqual, ">="),
            (TokenType::LogicalAnd, "&&"),
            (TokenType::LogicalOr, "||"),
            (TokenType::Assign, "="),
            (TokenType::LeftParen, "("),
            (TokenType::RightParen, ")"),
            (TokenType::LeftBracket, "["),
            (TokenType::RightBracket, "]"),
            (TokenType::LeftBrace, "{"),
            (TokenType::RightBrace, "}"),
            (TokenType::Comma, ","),
            (TokenType::Colon, ":"),
            (TokenType::Eof, "EOF"),
        ];
        for (tt, expected) in cases {
            assert_eq!(tt.to_string(), expected);
        }
    }

    #[test]
    fn test_lex_error_display() {
        assert_eq!(
            LexError::UnexpectedCharacter {
                character: '@',
                line: 1,
                column: 2
            }
            .to_string(),
            "Unexpected character '@' at line 1, column 2"
        );
        assert_eq!(
            LexError::UnterminatedString { line: 3, column: 4 }.to_string(),
            "Unterminated string at line 3, column 4"
        );
        assert_eq!(
            LexError::UnterminatedBraceIdentifier { line: 5, column: 6 }.to_string(),
            "Unterminated brace identifier at line 5, column 6"
        );
        assert_eq!(
            LexError::InvalidNumber { line: 7, column: 8 }.to_string(),
            "Invalid number format at line 7, column 8"
        );
        assert_eq!(
            LexError::InvalidEscape {
                sequence: 'q',
                line: 9,
                column: 10
            }
            .to_string(),
            "Invalid escape sequence '\\q' at line 9, column 10"
        );
    }
}
