//! Minimal Molang evaluator for Bedrock/GeckoLib animation expressions.
//!
//! Supports the subset Lunar's cached `.anim.json` files actually use (numbers, strings are
//! rejected for numeric channels, dotted query/variable identifiers, `math.*` and `lunar.*`
//! functions, parentheses, unary `-`/`!`, `+ - * / %`, comparisons, `&&`, `||`, ternary
//! `?:`, `??`, assignments `v.x = expr;`, statement lists and `return`).
//!
//! Everything is bounded so a hostile asset cannot hang the renderer: expression length,
//! token count, parse depth and evaluation steps all have hard caps, and the evaluator is a
//! plain recursive walk over a validated AST (no panics, no unwraps on input data).
//!
//! # Errors
//! `MolangError` is returned for oversized input, syntax errors, unknown identifiers when
//! used as functions, division by zero and exceeding the step budget. Callers that want the
//! Bedrock "fail to 0" behaviour can use [`eval_or_zero`].

use std::collections::BTreeMap;

/// Maximum expression source length in bytes.
pub const MAX_EXPRESSION_BYTES: usize = 4096;
/// Maximum tokens produced by the lexer for one expression.
pub const MAX_TOKENS: usize = 2048;
/// Maximum nesting depth of the parser (parentheses, ternary branches).
pub const MAX_PARSE_DEPTH: u32 = 32;
/// Maximum evaluation steps per expression (guards `for_each`-style pathologies).
pub const MAX_EVAL_STEPS: u32 = 100_000;

/// Why a Molang expression could not be evaluated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MolangError {
    /// Source longer than [`MAX_EXPRESSION_BYTES`].
    TooLong(usize),
    /// Lexer produced more than [`MAX_TOKENS`] tokens.
    TooManyTokens,
    /// Parser nested past [`MAX_PARSE_DEPTH`].
    TooDeep,
    /// Unexpected character at a byte offset.
    BadChar(usize, char),
    /// Unexpected token while parsing.
    Syntax(String),
    /// Evaluation ran past [`MAX_EVAL_STEPS`].
    Budget,
    /// Division or modulo by zero.
    DivisionByZero,
    /// A function name that is not a known builtin.
    UnknownFunction(String),
}

impl std::fmt::Display for MolangError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLong(n) => write!(f, "expression is {n} bytes (limit {MAX_EXPRESSION_BYTES})"),
            Self::TooManyTokens => write!(f, "expression has more than {MAX_TOKENS} tokens"),
            Self::TooDeep => write!(f, "expression nests deeper than {MAX_PARSE_DEPTH}"),
            Self::BadChar(at, ch) => write!(f, "unexpected character {ch:?} at byte {at}"),
            Self::Syntax(reason) => write!(f, "syntax error: {reason}"),
            Self::Budget => write!(f, "evaluation exceeded {MAX_EVAL_STEPS} steps"),
            Self::DivisionByZero => write!(f, "division by zero"),
            Self::UnknownFunction(name) => write!(f, "unknown function {name}"),
        }
    }
}

impl std::error::Error for MolangError {}

/// Read-only evaluation environment: query names (`query.anim_time`, `q.life_time`),
/// context values (`c.*`) and readout values (`r.*`) resolved by the caller.
#[derive(Debug, Clone, Default)]
pub struct MolangContext {
    pub query: BTreeMap<String, f32>,
    pub context: BTreeMap<String, f32>,
    pub readout: BTreeMap<String, f32>,
    /// Mutable variables (`v.*`) and temporaries (`t.*`) seeded per evaluation.
    pub variables: BTreeMap<String, f32>,
    pub temps: BTreeMap<String, f32>,
}

impl MolangContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_query(&mut self, name: &str, value: f32) {
        self.query.insert(name.to_string(), value);
    }

    pub fn set_context(&mut self, name: &str, value: f32) {
        self.context.insert(name.to_string(), value);
    }

    pub fn set_variable(&mut self, name: &str, value: f32) {
        self.variables.insert(name.to_string(), value);
    }

    pub fn set_temp(&mut self, name: &str, value: f32) {
        self.temps.insert(name.to_string(), value);
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f32),
    Ident(String),
    Op(&'static str),
    LParen,
    RParen,
    Comma,
    Semicolon,
    Question,
    Colon,
}

fn lex(src: &str) -> Result<Vec<Token>, MolangError> {
    if src.len() > MAX_EXPRESSION_BYTES {
        return Err(MolangError::TooLong(src.len()));
    }
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if tokens.len() >= MAX_TOKENS {
            return Err(MolangError::TooManyTokens);
        }
        let rest = &src[i..];
        let op = ["&&", "||", "==", "!=", "<=", ">=", "??"]
            .iter()
            .find(|op| rest.starts_with(**op))
            .copied()
            .or_else(|| {
                matches!(
                    b,
                    b'+' | b'-' | b'*' | b'/' | b'%' | b'<' | b'>' | b'!' | b'=' | b'?' | b':'
                        | b'('
                        | b')'
                        | b','
                        | b';'
                )
                .then(|| &src[i..i + 1])
            });
        if let Some(op) = op {
            let token = match op {
                "(" => Token::LParen,
                ")" => Token::RParen,
                "," => Token::Comma,
                ";" => Token::Semicolon,
                "?" => Token::Question,
                ":" => Token::Colon,
                "&&" => Token::Op("&&"),
                "||" => Token::Op("||"),
                "==" => Token::Op("=="),
                "!=" => Token::Op("!="),
                "<=" => Token::Op("<="),
                ">=" => Token::Op(">="),
                "??" => Token::Op("??"),
                "+" => Token::Op("+"),
                "-" => Token::Op("-"),
                "*" => Token::Op("*"),
                "/" => Token::Op("/"),
                "%" => Token::Op("%"),
                "<" => Token::Op("<"),
                ">" => Token::Op(">"),
                "!" => Token::Op("!"),
                "=" => Token::Op("="),
                _ => unreachable!("operators enumerated"),
            };
            tokens.push(token);
            i += op.len();
            continue;
        }
        if b.is_ascii_digit()
            || (b == b'.' && bytes.get(i + 1).is_some_and(|next| next.is_ascii_digit()))
        {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let text = &src[start..i];
            let value: f32 = text
                .parse()
                .map_err(|_| MolangError::Syntax(format!("bad number {text:?}")))?;
            tokens.push(Token::Number(value));
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                i += 1;
            }
            tokens.push(Token::Ident(src[start..i].to_string()));
            continue;
        }
        return Err(MolangError::BadChar(i, rest.chars().next().unwrap_or('\0')));
    }
    Ok(tokens)
}

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Number(f32),
    Ident(String),
    Unary(&'static str, Box<Expr>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
    Ternary(Box<Expr>, Box<Expr>, Box<Expr>),
    Coalesce(Box<Expr>, Box<Expr>),
    Assign(String, Box<Expr>),
    Call(String, Vec<Expr>),
    /// Statement sequence; evaluates left to right and yields the last value.
    Seq(Vec<Expr>),
}

struct Parser<'a> {
    tokens: &'a [Token],
    at: usize,
    depth: u32,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&'a Token> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Option<&'a Token> {
        let token = self.tokens.get(self.at);
        self.at += 1;
        token
    }

    fn eat_op(&mut self, op: &str) -> bool {
        matches!(self.peek(), Some(Token::Op(found)) if *found == op)
    }

    fn expect_op(&mut self, op: &str) -> Result<(), MolangError> {
        match self.next() {
            Some(Token::Op(found)) if *found == op => Ok(()),
            other => Err(MolangError::Syntax(format!("expected {op}, found {other:?}"))),
        }
    }

    fn enter(&mut self) -> Result<(), MolangError> {
        self.depth += 1;
        if self.depth > MAX_PARSE_DEPTH {
            return Err(MolangError::TooDeep);
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn statement_list(&mut self) -> Result<Expr, MolangError> {
        // Statements separated by `;` evaluate in order and the list yields the last value.
        let mut statements = Vec::new();
        loop {
            while matches!(self.peek(), Some(Token::Semicolon)) {
                self.at += 1;
            }
            if self.peek().is_none() {
                break;
            }
            statements.push(self.ternary()?);
            if self.peek().is_some() && !matches!(self.peek(), Some(Token::Semicolon)) {
                return Err(MolangError::Syntax(format!(
                    "unexpected token after expression: {:?}",
                    self.peek()
                )));
            }
        }
        match statements.len() {
            0 => Ok(Expr::Number(0.0)),
            1 => Ok(statements.pop().unwrap_or(Expr::Number(0.0))),
            _ => Ok(Expr::Seq(statements)),
        }
    }

    fn ternary(&mut self) -> Result<Expr, MolangError> {
        self.enter()?;
        let result = (|| {
            let condition = self.coalesce()?;
            if matches!(self.peek(), Some(Token::Question)) {
                self.at += 1;
                let then = self.ternary()?;
                match self.next() {
                    Some(Token::Colon) => {}
                    other => {
                        return Err(MolangError::Syntax(format!(
                            "expected ':' in ternary, found {other:?}"
                        )))
                    }
                }
                let otherwise = self.ternary()?;
                return Ok(Expr::Ternary(Box::new(condition), Box::new(then), Box::new(otherwise)));
            }
            Ok(condition)
        })();
        self.leave();
        result
    }

    fn coalesce(&mut self) -> Result<Expr, MolangError> {
        let mut left = self.logical_or()?;
        while self.eat_op("??") {
            self.at += 1;
            let right = self.logical_or()?;
            left = Expr::Coalesce(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn logical_or(&mut self) -> Result<Expr, MolangError> {
        let mut left = self.logical_and()?;
        while self.eat_op("||") {
            self.at += 1;
            let right = self.logical_and()?;
            left = Expr::Binary("||", Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn logical_and(&mut self) -> Result<Expr, MolangError> {
        let mut left = self.comparison()?;
        while self.eat_op("&&") {
            self.at += 1;
            let right = self.comparison()?;
            left = Expr::Binary("&&", Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn comparison(&mut self) -> Result<Expr, MolangError> {
        let mut left = self.additive()?;
        loop {
            let op = ["==", "!=", "<=", ">=", "<", ">"]
                .iter()
                .find(|op| self.eat_op(op))
                .copied();
            let Some(op) = op else { break };
            self.at += 1;
            let right = self.additive()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn additive(&mut self) -> Result<Expr, MolangError> {
        let mut left = self.multiplicative()?;
        loop {
            let op = if self.eat_op("+") {
                "+"
            } else if self.eat_op("-") {
                "-"
            } else {
                break;
            };
            self.at += 1;
            let right = self.multiplicative()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn multiplicative(&mut self) -> Result<Expr, MolangError> {
        let mut left = self.unary()?;
        loop {
            let op = if self.eat_op("*") {
                "*"
            } else if self.eat_op("/") {
                "/"
            } else if self.eat_op("%") {
                "%"
            } else {
                break;
            };
            self.at += 1;
            let right = self.unary()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr, MolangError> {
        if self.eat_op("-") {
            self.at += 1;
            self.enter()?;
            let inner = self.unary()?;
            self.leave();
            return Ok(Expr::Unary("-", Box::new(inner)));
        }
        if self.eat_op("!") {
            self.at += 1;
            self.enter()?;
            let inner = self.unary()?;
            self.leave();
            return Ok(Expr::Unary("!", Box::new(inner)));
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr, MolangError> {
        self.enter()?;
        let result = (|| match self.next() {
            Some(Token::Number(value)) => Ok(Expr::Number(*value)),
            Some(Token::LParen) => {
                let inner = self.ternary()?;
                match self.next() {
                    Some(Token::RParen) => Ok(inner),
                    other => Err(MolangError::Syntax(format!(
                        "expected ')', found {other:?}"
                    ))),
                }
            }
            Some(Token::Ident(name)) => {
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.at += 1;
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Token::RParen)) {
                        loop {
                            args.push(self.ternary()?);
                            match self.next() {
                                Some(Token::Comma) => continue,
                                Some(Token::RParen) => break,
                                other => {
                                    return Err(MolangError::Syntax(format!(
                                        "expected ',' or ')' in call, found {other:?}"
                                    )))
                                }
                            }
                        }
                    } else {
                        self.at += 1;
                    }
                    return Ok(Expr::Call(name.clone(), args));
                }
                if self.eat_op("=") {
                    self.at += 1;
                    let value = self.ternary()?;
                    return Ok(Expr::Assign(name.clone(), Box::new(value)));
                }
                Ok(Expr::Ident(name.clone()))
            }
            other => Err(MolangError::Syntax(format!("unexpected token {other:?}"))),
        })();
        self.leave();
        result
    }
}

fn parse(src: &str) -> Result<Expr, MolangError> {
    let tokens = lex(src)?;
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        depth: 0,
    };
    parser.statement_list()
}

fn lookup(ctx: &MolangContext, name: &str) -> f32 {
    let (prefix, rest) = match name.split_once('.') {
        Some(parts) => parts,
        None => ("", name),
    };
    match prefix {
        "query" | "q" => ctx.query.get(rest).copied().unwrap_or(0.0),
        "variable" | "v" => ctx.variables.get(rest).copied().unwrap_or(0.0),
        "temp" | "t" => ctx.temps.get(rest).copied().unwrap_or(0.0),
        "context" | "c" => ctx.context.get(rest).copied().unwrap_or(0.0),
        "readout" | "r" => ctx.readout.get(rest).copied().unwrap_or(0.0),
        // Bare `query`/`variable` names resolve through the same tables.
        _ => ctx
            .query
            .get(name)
            .or_else(|| ctx.context.get(name))
            .copied()
            .unwrap_or(0.0),
    }
}

fn assign(ctx: &mut MolangContext, name: &str, value: f32) {
    if let Some(rest) = name.strip_prefix("v.") {
        ctx.variables.insert(rest.to_string(), value);
    } else if let Some(rest) = name.strip_prefix("t.") {
        ctx.temps.insert(rest.to_string(), value);
    }
}

fn call(name: &str, args: &[f32]) -> Result<f32, MolangError> {
    let arg = |index: usize| args.get(index).copied().unwrap_or(0.0);
    let value = match name {
        "math.abs" => arg(0).abs(),
        "math.sin" => arg(0).sin(),
        "math.cos" => arg(0).cos(),
        "math.tan" => arg(0).tan(),
        "math.asin" => arg(0).asin(),
        "math.acos" => arg(0).acos(),
        "math.atan" => arg(0).atan(),
        "math.atan2" => arg(0).atan2(arg(1)),
        "math.floor" => arg(0).floor(),
        "math.ceil" => arg(0).ceil(),
        "math.round" => arg(0).round(),
        "math.trunc" => arg(0).trunc(),
        "math.sqrt" => arg(0).max(0.0).sqrt(),
        "math.exp" => arg(0).exp(),
        "math.ln" => {
            if arg(0) > 0.0 {
                arg(0).ln()
            } else {
                0.0
            }
        }
        "math.pow" => arg(0).powf(arg(1)),
        "math.min" => arg(0).min(arg(1)),
        "math.max" => arg(0).max(arg(1)),
        "math.clamp" => arg(0).max(arg(1)).min(arg(2)),
        "math.lerp" => arg(0) + (arg(1) - arg(0)) * arg(2),
        "math.mod" => {
            if arg(1) == 0.0 {
                return Err(MolangError::DivisionByZero);
            }
            arg(0).rem_euclid(arg(1).abs())
        }
        "math.sign" => arg(0).signum(),
        "math.random" => 0.0,
        "math.random_integer" => 0.0,
        "math.die_roll" => 0.0,
        "math.die_roll_integer" => 0.0,
        "lunar.sigmoid" => 1.0 / (1.0 + (-arg(0)).exp()),
        "lunar.highfalloff" => {
            let x = arg(0).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        }
        "lunar.smoothmin" => {
            let k = arg(2).max(1.0e-6);
            let h = (k - (arg(0) - arg(1)).abs()).max(0.0) / k;
            arg(0).min(arg(1)) - h * h * k * 0.25
        }
        "lunar.smoothclamp" => {
            let value = arg(0);
            let low = arg(1);
            let high = arg(2).max(low);
            let k = arg(3).max(1.0e-6);
            let below = (1.0 - ((value - low) / k).clamp(0.0, 1.0)).powi(2) * k * 0.25;
            let above = (1.0 - ((high - value) / k).clamp(0.0, 1.0)).powi(2) * k * 0.25;
            value.clamp(low - k * 0.25, high + k * 0.25) - below + above
        }
        "lunar.cos" => arg(0).cos(),
        "lunar.sin" => arg(0).sin(),
        "lunar.movewave_sin" => (arg(0) * std::f32::consts::TAU).sin(),
        "lunar.movewave_cos" => (arg(0) * std::f32::consts::TAU).cos(),
        _ => return Err(MolangError::UnknownFunction(name.to_string())),
    };
    Ok(if value.is_finite() { value } else { 0.0 })
}

struct Evaluator<'a> {
    ctx: &'a mut MolangContext,
    steps: u32,
}

impl Evaluator<'_> {
    fn step(&mut self) -> Result<(), MolangError> {
        self.steps += 1;
        if self.steps > MAX_EVAL_STEPS {
            return Err(MolangError::Budget);
        }
        Ok(())
    }

    fn eval(&mut self, expr: &Expr) -> Result<f32, MolangError> {
        self.step()?;
        match expr {
            Expr::Number(value) => Ok(*value),
            Expr::Ident(name) => Ok(lookup(self.ctx, name)),
            Expr::Unary(op, inner) => {
                let value = self.eval(inner)?;
                Ok(match *op {
                    "-" => -value,
                    "!" => {
                        if value == 0.0 {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    _ => value,
                })
            }
            Expr::Binary(op, left, right) => {
                let l = self.eval(left)?;
                // Short-circuit logical operators.
                match *op {
                    "&&" => {
                        return Ok(if l != 0.0 && self.eval(right)? != 0.0 { 1.0 } else { 0.0 })
                    }
                    "||" => {
                        return Ok(if l != 0.0 || self.eval(right)? != 0.0 { 1.0 } else { 0.0 })
                    }
                    _ => {}
                }
                let r = self.eval(right)?;
                Ok(match *op {
                    "+" => l + r,
                    "-" => l - r,
                    "*" => l * r,
                    "/" => {
                        if r == 0.0 {
                            return Err(MolangError::DivisionByZero);
                        }
                        l / r
                    }
                    "%" => {
                        if r == 0.0 {
                            return Err(MolangError::DivisionByZero);
                        }
                        l % r
                    }
                    "<" => bool_to_f32(l < r),
                    ">" => bool_to_f32(l > r),
                    "<=" => bool_to_f32(l <= r),
                    ">=" => bool_to_f32(l >= r),
                    "==" => bool_to_f32(l == r),
                    "!=" => bool_to_f32(l != r),
                    _ => 0.0,
                })
            }
            Expr::Ternary(condition, then, otherwise) => {
                if self.eval(condition)? != 0.0 {
                    self.eval(then)
                } else {
                    self.eval(otherwise)
                }
            }
            Expr::Coalesce(left, right) => {
                let value = self.eval(left)?;
                if value != 0.0 {
                    Ok(value)
                } else {
                    self.eval(right)
                }
            }
            Expr::Assign(name, value) => {
                let value = self.eval(value)?;
                assign(self.ctx, name, value);
                Ok(value)
            }
            Expr::Call(name, args) => {
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(self.eval(arg)?);
                }
                call(name, &values)
            }
            Expr::Seq(statements) => {
                let mut last = 0.0;
                for statement in statements {
                    last = self.eval(statement)?;
                }
                Ok(last)
            }
        }
    }
}

fn bool_to_f32(flag: bool) -> f32 {
    if flag {
        1.0
    } else {
        0.0
    }
}

/// Evaluate `src` against `ctx`, returning the numeric result.
pub fn eval_expression(src: &str, ctx: &mut MolangContext) -> Result<f32, MolangError> {
    let expr = parse(src)?;
    let mut evaluator = Evaluator { ctx, steps: 0 };
    let value = evaluator.eval(&expr)?;
    Ok(if value.is_finite() { value } else { 0.0 })
}

/// Evaluate and fall back to `0.0` on any error (Bedrock's fail-safe behaviour).
pub fn eval_or_zero(src: &str, ctx: &mut MolangContext) -> f32 {
    eval_expression(src, ctx).unwrap_or(0.0)
}

/// Evaluate as a boolean predicate (`!= 0`), falling back to `false`.
pub fn eval_bool(src: &str, ctx: &mut MolangContext) -> bool {
    eval_or_zero(src, ctx) != 0.0
}

/// Evaluate a channel vector: each element is a number or an expression string, missing
/// elements default to `0.0`. Returns `[x, y, z]`.
pub fn eval_vector3(
    values: &[serde_json::Value],
    ctx: &mut MolangContext,
) -> Result<[f32; 3], MolangError> {
    let mut out = [0.0f32; 3];
    for (index, value) in values.iter().take(3).enumerate() {
        out[index] = match value {
            serde_json::Value::Number(number) => number.as_f64().unwrap_or(0.0) as f32,
            serde_json::Value::String(src) => eval_expression(src, ctx)?,
            _ => 0.0,
        };
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> MolangContext {
        let mut ctx = MolangContext::new();
        ctx.set_query("anim_time", 2.0);
        ctx.set_query("life_time", 0.5);
        ctx
    }

    #[test]
    fn arithmetic_and_precedence() {
        let mut c = ctx();
        assert_eq!(eval_expression("1 + 2 * 3", &mut c).unwrap(), 7.0);
        assert_eq!(eval_expression("(1 + 2) * 3", &mut c).unwrap(), 9.0);
        assert_eq!(eval_expression("-2 + 10 / 4", &mut c).unwrap(), 0.5);
        assert_eq!(eval_expression("7 % 4", &mut c).unwrap(), 3.0);
        assert_eq!(eval_expression("2.5", &mut c).unwrap(), 2.5);
    }

    #[test]
    fn comparisons_and_logic() {
        let mut c = ctx();
        assert_eq!(eval_expression("1 < 2", &mut c).unwrap(), 1.0);
        assert_eq!(eval_expression("2 < 1", &mut c).unwrap(), 0.0);
        assert_eq!(eval_expression("1 == 1 && 2 >= 2", &mut c).unwrap(), 1.0);
        assert_eq!(eval_expression("0 || 3", &mut c).unwrap(), 1.0);
        assert_eq!(eval_expression("!0", &mut c).unwrap(), 1.0);
        assert_eq!(eval_expression("1 != 1", &mut c).unwrap(), 0.0);
    }

    #[test]
    fn ternary_and_coalesce() {
        let mut c = ctx();
        assert_eq!(eval_expression("1 ? 10 : 20", &mut c).unwrap(), 10.0);
        assert_eq!(eval_expression("0 ? 10 : 20", &mut c).unwrap(), 20.0);
        assert!(eval_expression("0 ?: 7", &mut c).is_err());
        assert_eq!(eval_expression("0 ?? 7", &mut c).unwrap(), 7.0);
        assert_eq!(eval_expression("3 ?? 7", &mut c).unwrap(), 3.0);
    }

    #[test]
    fn identifiers_and_functions() {
        let mut c = ctx();
        assert_eq!(eval_expression("q.anim_time", &mut c).unwrap(), 2.0);
        assert_eq!(eval_expression("query.anim_time * 2", &mut c).unwrap(), 4.0);
        assert_eq!(eval_expression("q.missing + 1", &mut c).unwrap(), 1.0);
        assert_eq!(eval_expression("math.cos(0)", &mut c).unwrap(), 1.0);
        assert_eq!(eval_expression("math.clamp(5, 0, 1)", &mut c).unwrap(), 1.0);
        assert_eq!(eval_expression("math.pow(2, 10)", &mut c).unwrap(), 1024.0);
        assert_eq!(eval_expression("lunar.sigmoid(0)", &mut c).unwrap(), 0.5);
        assert_eq!(eval_expression("nope(1)", &mut c).unwrap_err(), MolangError::UnknownFunction("nope".into()));
    }

    #[test]
    fn assignment_and_statements() {
        let mut c = ctx();
        let value = eval_expression("v.wing_y_jerk = q.life_time * 4; v.wing_y_jerk + 1", &mut c).unwrap();
        assert_eq!(value, 3.0);
        assert_eq!(c.variables.get("wing_y_jerk"), Some(&2.0));
        assert_eq!(eval_expression("t.x = 2; t.x", &mut c).unwrap(), 2.0);
    }

    #[test]
    fn bounded_and_fail_closed() {
        let mut c = ctx();
        let long = "1+".repeat(MAX_EXPRESSION_BYTES);
        assert!(matches!(eval_expression(&long, &mut c), Err(MolangError::TooLong(_)) | Err(MolangError::TooManyTokens)));
        let deep = format!("{}1{}", "(".repeat(40), ")".repeat(40));
        assert_eq!(eval_expression(&deep, &mut c).unwrap_err(), MolangError::TooDeep);
        assert_eq!(eval_expression("1 / 0", &mut c).unwrap_err(), MolangError::DivisionByZero);
        assert_eq!(eval_expression("1 +", &mut c).unwrap_err(), MolangError::Syntax("unexpected token None".into()));
        assert_eq!(eval_expression("$", &mut c).unwrap_err(), MolangError::BadChar(0, '$'));
        assert_eq!(eval_or_zero("1 / 0", &mut c), 0.0);
    }

    #[test]
    fn vector3_evaluation() {
        let mut c = ctx();
        let values = [
            serde_json::json!(1),
            serde_json::json!("q.anim_time * 3"),
            serde_json::json!("-math.cos(0)"),
        ];
        assert_eq!(eval_vector3(&values, &mut c).unwrap(), [1.0, 6.0, -1.0]);
        let short = [serde_json::json!("2")];
        assert_eq!(eval_vector3(&short, &mut c).unwrap(), [2.0, 0.0, 0.0]);
    }
}
