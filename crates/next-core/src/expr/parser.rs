//! Recursive-descent parser of the expression language.
//!
//! Grammar, from the loosest to the tightest binding:
//!
//! ```text
//! or        :  ||  or
//! and       :  &&  and
//! equality  :  ==  =  !=
//! order     :  <  <=  >  >=
//! sum       :  +  -
//! product   :  *  /  %
//! unary     :  !  not  -
//! primary   :  12  3.5  "texte"  'texte'  true  false  $VAR  ${VAR}  fonction(a, b)  ( ... )
//! ```

use std::collections::BTreeSet;
use std::fmt;

use rust_decimal::prelude::FromStr;
use rust_decimal::Decimal;

use super::value::Value;

/// A syntax error, with its position (0-based) in the expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionSyntaxError {
    pub message: String,
    pub position: usize,
}

impl fmt::Display for ExpressionSyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (position {})", self.message, self.position + 1)
    }
}

impl std::error::Error for ExpressionSyntaxError {}

impl ExpressionSyntaxError {
    fn new(message: impl Into<String>, position: usize) -> Self {
        Self {
            message: message.into(),
            position,
        }
    }
}

/// The syntax tree of an expression.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Lit(Value),
    Var(String),
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call {
        name: String,
        args: Vec<Expr>,
        position: usize,
    },
}

impl Expr {
    /// Shorthand for a unary node.
    pub fn unary(op: UnaryOp, operand: Expr) -> Self {
        Expr::Unary {
            op,
            operand: Box::new(operand),
        }
    }

    /// Shorthand for a binary node.
    pub fn binary(op: BinaryOp, left: Expr, right: Expr) -> Self {
        Expr::Binary {
            op,
            left: Box::new(left),
            right: Box::new(right),
        }
    }

    /// Shorthand for a function call at position 0 (built by code, not parsed).
    pub fn call(name: impl Into<String>, args: Vec<Expr>) -> Self {
        Expr::Call {
            name: name.into(),
            args,
            position: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    Negate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Or,
    And,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

impl BinaryOp {
    /// The symbol, as written in an expression and in error messages.
    pub fn symbol(self) -> &'static str {
        match self {
            BinaryOp::Or => "||",
            BinaryOp::And => "&&",
            BinaryOp::Equal => "==",
            BinaryOp::NotEqual => "!=",
            BinaryOp::Less => "<",
            BinaryOp::LessOrEqual => "<=",
            BinaryOp::Greater => ">",
            BinaryOp::GreaterOrEqual => ">=",
            BinaryOp::Add => "+",
            BinaryOp::Subtract => "-",
            BinaryOp::Multiply => "*",
            BinaryOp::Divide => "/",
            BinaryOp::Remainder => "%",
        }
    }

    /// The comparison operator written as `symbol`, if there is one.
    pub fn comparison(symbol: &str) -> Option<BinaryOp> {
        match symbol {
            "==" => Some(BinaryOp::Equal),
            "!=" => Some(BinaryOp::NotEqual),
            "<" => Some(BinaryOp::Less),
            "<=" => Some(BinaryOp::LessOrEqual),
            ">" => Some(BinaryOp::Greater),
            ">=" => Some(BinaryOp::GreaterOrEqual),
            _ => None,
        }
    }
}

/// Parses expressions and reports the variables they mention.
pub struct ExpressionParser;

impl ExpressionParser {
    /// Parses one expression.
    pub fn parse(text: &str) -> Result<Expr, ExpressionSyntaxError> {
        if text.trim().is_empty() {
            return Err(ExpressionSyntaxError::new("Expression vide", 0));
        }
        Parser::new(tokenize(text)?).parse_all()
    }

    /// A list of *one or more expressions separated by commas*: `5`, `1, 10`, `"a", "b"`, `$X + 1, $Y`.
    /// Commas inside parentheses (`max(1, 2), 3`) or inside text (`"a,b"`) separate nothing.
    pub fn parse_list(text: &str) -> Result<Vec<Expr>, ExpressionSyntaxError> {
        if text.trim().is_empty() {
            return Err(ExpressionSyntaxError::new("Expression vide", 0));
        }
        Parser::new(tokenize(text)?).parse_all_list()
    }

    /// The syntax error message, or `None` if `text` is a valid expression.
    pub fn check(text: &str) -> Option<String> {
        Self::parse(text).err().map(|e| e.to_string())
    }

    /// Like [`ExpressionParser::check`], for a comma-separated list.
    pub fn check_list(text: &str) -> Option<String> {
        Self::parse_list(text).err().map(|e| e.to_string())
    }

    /// Names of the variables an expression mentions (text literals excluded: `"$X"` is not a variable).
    pub fn variables(expr: &Expr) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        collect_variables(expr, &mut out);
        out
    }
}

fn collect_variables(expr: &Expr, out: &mut BTreeSet<String>) {
    match expr {
        Expr::Lit(_) => {}
        Expr::Var(name) => {
            out.insert(name.clone());
        }
        Expr::Unary { operand, .. } => collect_variables(operand, out),
        Expr::Binary { left, right, .. } => {
            collect_variables(left, out);
            collect_variables(right, out);
        }
        Expr::Call { args, .. } => args.iter().for_each(|arg| collect_variables(arg, out)),
    }
}

// ------------------------------------------------------------------------------------------- lexer

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenType {
    Num,
    Str,
    Var,
    Ident,
    Op,
    LParen,
    RParen,
    Comma,
    Eof,
}

#[derive(Debug, Clone)]
struct Token {
    token_type: TokenType,
    text: String,
    pos: usize,
}

fn is_id_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_id_part(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn tokenize(src: &str) -> Result<Vec<Token>, ExpressionSyntaxError> {
    // Character positions, so an error points at the right place even with accented text.
    let chars: Vec<char> = src.chars().collect();
    let mut out: Vec<Token> = Vec::new();
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                i += 1;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            out.push(Token {
                token_type: TokenType::Num,
                text: chars[start..i].iter().collect(),
                pos: start,
            });
        } else if c == '"' || c == '\'' {
            let start = i;
            let mut text = String::new();
            i += 1;
            let mut closed = false;
            while i < chars.len() {
                let ch = chars[i];
                if ch == '\\' && i + 1 < chars.len() {
                    text.push(match chars[i + 1] {
                        'n' => '\n',
                        't' => '\t',
                        // \" \' \\ and any other escaped character stand for themselves.
                        other => other,
                    });
                    i += 2;
                } else if ch == c {
                    i += 1;
                    closed = true;
                    break;
                } else {
                    text.push(ch);
                    i += 1;
                }
            }
            if !closed {
                return Err(ExpressionSyntaxError::new(
                    "Texte non terminé : guillemet fermant manquant",
                    start,
                ));
            }
            out.push(Token {
                token_type: TokenType::Str,
                text,
                pos: start,
            });
        } else if c == '$' {
            let start = i;
            i += 1;
            let braced = i < chars.len() && chars[i] == '{';
            if braced {
                i += 1;
            }
            let name_start = i;
            if i < chars.len() && is_id_start(chars[i]) {
                while i < chars.len() && is_id_part(chars[i]) {
                    i += 1;
                }
            } else {
                return Err(ExpressionSyntaxError::new("Nom de variable attendu après $", start));
            }
            let name: String = chars[name_start..i].iter().collect();
            if braced {
                if i < chars.len() && chars[i] == '}' {
                    i += 1;
                } else {
                    return Err(ExpressionSyntaxError::new(
                        format!("« }} » manquant après ${{{name}"),
                        start,
                    ));
                }
            }
            out.push(Token {
                token_type: TokenType::Var,
                text: name,
                pos: start,
            });
        } else if is_id_start(c) {
            let start = i;
            while i < chars.len() && is_id_part(chars[i]) {
                i += 1;
            }
            out.push(Token {
                token_type: TokenType::Ident,
                text: chars[start..i].iter().collect(),
                pos: start,
            });
        } else if c == '(' {
            out.push(Token {
                token_type: TokenType::LParen,
                text: "(".into(),
                pos: i,
            });
            i += 1;
        } else if c == ')' {
            out.push(Token {
                token_type: TokenType::RParen,
                text: ")".into(),
                pos: i,
            });
            i += 1;
        } else if c == ',' {
            out.push(Token {
                token_type: TokenType::Comma,
                text: ",".into(),
                pos: i,
            });
            i += 1;
        } else {
            let two: String = chars[i..chars.len().min(i + 2)].iter().collect();
            if matches!(two.as_str(), "&&" | "||" | "==" | "!=" | "<=" | ">=") {
                out.push(Token {
                    token_type: TokenType::Op,
                    text: two,
                    pos: i,
                });
                i += 2;
            } else if "<>+-*/%!=".contains(c) {
                out.push(Token {
                    token_type: TokenType::Op,
                    // A lone `=` is read as `==`, so `$A = 1` works like `$A == 1`.
                    text: if c == '=' { "==".into() } else { c.to_string() },
                    pos: i,
                });
                i += 1;
            } else {
                return Err(ExpressionSyntaxError::new(format!("Caractère inattendu « {c} »"), i));
            }
        }
    }

    out.push(Token {
        token_type: TokenType::Eof,
        text: String::new(),
        pos: chars.len(),
    });
    Ok(out)
}

// ------------------------------------------------------------------------------------------ parser

struct Parser {
    tokens: Vec<Token>,
    p: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, p: 0 }
    }

    fn cur(&self) -> &Token {
        &self.tokens[self.p]
    }

    fn parse_all(mut self) -> Result<Expr, ExpressionSyntaxError> {
        let expr = self.or()?;
        if self.cur().token_type != TokenType::Eof {
            return Err(self.unexpected());
        }
        Ok(expr)
    }

    fn parse_all_list(mut self) -> Result<Vec<Expr>, ExpressionSyntaxError> {
        let mut out = vec![self.or()?];
        while self.cur().token_type == TokenType::Comma {
            self.p += 1;
            out.push(self.or()?);
        }
        if self.cur().token_type != TokenType::Eof {
            return Err(self.unexpected());
        }
        Ok(out)
    }

    fn unexpected(&self) -> ExpressionSyntaxError {
        ExpressionSyntaxError::new(format!("Élément inattendu « {} »", self.cur().text), self.cur().pos)
    }

    fn is_op(&self, ops: &[&str]) -> bool {
        self.cur().token_type == TokenType::Op && ops.contains(&self.cur().text.as_str())
    }

    fn is_word(&self, words: &[&str]) -> bool {
        self.cur().token_type == TokenType::Ident && words.iter().any(|w| self.cur().text.eq_ignore_ascii_case(w))
    }

    fn or(&mut self) -> Result<Expr, ExpressionSyntaxError> {
        let mut left = self.and()?;
        while self.is_op(&["||"]) || self.is_word(&["or"]) {
            self.p += 1;
            left = Expr::binary(BinaryOp::Or, left, self.and()?);
        }
        Ok(left)
    }

    fn and(&mut self) -> Result<Expr, ExpressionSyntaxError> {
        let mut left = self.equality()?;
        while self.is_op(&["&&"]) || self.is_word(&["and"]) {
            self.p += 1;
            left = Expr::binary(BinaryOp::And, left, self.equality()?);
        }
        Ok(left)
    }

    fn equality(&mut self) -> Result<Expr, ExpressionSyntaxError> {
        let mut left = self.relational()?;
        while self.is_op(&["==", "!="]) {
            let op = BinaryOp::comparison(&self.cur().text).expect("checked above");
            self.p += 1;
            left = Expr::binary(op, left, self.relational()?);
        }
        Ok(left)
    }

    fn relational(&mut self) -> Result<Expr, ExpressionSyntaxError> {
        let mut left = self.additive()?;
        while self.is_op(&["<", "<=", ">", ">="]) {
            let op = BinaryOp::comparison(&self.cur().text).expect("checked above");
            self.p += 1;
            left = Expr::binary(op, left, self.additive()?);
        }
        Ok(left)
    }

    fn additive(&mut self) -> Result<Expr, ExpressionSyntaxError> {
        let mut left = self.term()?;
        while self.is_op(&["+", "-"]) {
            let op = if self.cur().text == "+" {
                BinaryOp::Add
            } else {
                BinaryOp::Subtract
            };
            self.p += 1;
            left = Expr::binary(op, left, self.term()?);
        }
        Ok(left)
    }

    fn term(&mut self) -> Result<Expr, ExpressionSyntaxError> {
        let mut left = self.unary()?;
        while self.is_op(&["*", "/", "%"]) {
            let op = match self.cur().text.as_str() {
                "*" => BinaryOp::Multiply,
                "/" => BinaryOp::Divide,
                _ => BinaryOp::Remainder,
            };
            self.p += 1;
            left = Expr::binary(op, left, self.unary()?);
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, ExpressionSyntaxError> {
        if self.is_op(&["!"]) || self.is_word(&["not"]) {
            self.p += 1;
            return Ok(Expr::unary(UnaryOp::Not, self.unary()?));
        }
        if self.is_op(&["-"]) {
            self.p += 1;
            return Ok(Expr::unary(UnaryOp::Negate, self.unary()?));
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr, ExpressionSyntaxError> {
        let token = self.cur().clone();
        match token.token_type {
            TokenType::Num => {
                self.p += 1;
                let number = Decimal::from_str(&token.text).map_err(|_| {
                    ExpressionSyntaxError::new(format!("Nombre invalide « {} »", token.text), token.pos)
                })?;
                Ok(Expr::Lit(Value::Num(number)))
            }
            TokenType::Str => {
                self.p += 1;
                Ok(Expr::Lit(Value::Text(token.text)))
            }
            TokenType::Var => {
                self.p += 1;
                Ok(Expr::Var(token.text))
            }
            TokenType::LParen => {
                self.p += 1;
                let expr = self.or()?;
                self.expect(TokenType::RParen, "« ) » attendue")?;
                Ok(expr)
            }
            TokenType::Ident => {
                self.p += 1;
                if token.text.eq_ignore_ascii_case("true") {
                    return Ok(Expr::Lit(Value::Bool(true)));
                }
                if token.text.eq_ignore_ascii_case("false") {
                    return Ok(Expr::Lit(Value::Bool(false)));
                }
                if self.cur().token_type == TokenType::LParen {
                    self.p += 1;
                    let mut args = Vec::new();
                    if self.cur().token_type != TokenType::RParen {
                        args.push(self.or()?);
                        while self.cur().token_type == TokenType::Comma {
                            self.p += 1;
                            args.push(self.or()?);
                        }
                    }
                    self.expect(
                        TokenType::RParen,
                        format!("« ) » attendue après les arguments de {}", token.text),
                    )?;
                    return Ok(Expr::Call {
                        name: token.text,
                        args,
                        position: token.pos,
                    });
                }
                Err(ExpressionSyntaxError::new(
                    format!(
                        "« {} » : mot inconnu (texte entre guillemets, variable avec $, ou fonction avec parenthèses)",
                        token.text
                    ),
                    token.pos,
                ))
            }
            TokenType::Eof => Err(ExpressionSyntaxError::new(
                "Expression incomplète : une valeur est attendue",
                token.pos,
            )),
            _ => Err(ExpressionSyntaxError::new(
                format!("Élément inattendu « {} »", token.text),
                token.pos,
            )),
        }
    }

    fn expect(&mut self, token_type: TokenType, message: impl Into<String>) -> Result<(), ExpressionSyntaxError> {
        if self.cur().token_type != token_type {
            return Err(ExpressionSyntaxError::new(message, self.cur().pos));
        }
        self.p += 1;
        Ok(())
    }
}
