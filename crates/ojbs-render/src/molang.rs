//! Minimal Molang evaluator for Bedrock/GeckoLib animation expressions.
//!
//! Supports the subset Lunar's cached `.anim.json` files actually use (numbers, strings are
//! rejected for numeric channels, dotted query/variable identifiers, `math.*` and `lunar.*`
//! functions, parentheses, unary `-`/`!`, `+ - * / %`, comparisons, `&&`, `||`, ternary
//! `?:`, `??`, assignments `v.x = expr;`, statement lists and `return`).
//!
//! Everything is bounded so a hostile asset cannot hang the renderer: parse depth and
//! evaluation steps have hard guards, and the evaluator is a plain recursive walk over a
//! validated AST (no panics, no unwraps on input data). Expression length and token count
//! have no roof; the lexer's token buffer grows via overflow-checked allocation.
//!
//! Trigonometry follows Bedrock/Lunar semantics (`research/38` §4.3, `math.sin`/`math.cos`
//! in the decompiled `bfaobiyqryfuli` registry): angles are in **degrees**, and the inverse
//! functions return degrees. `math.mod` is the Java remainder and yields 0 for a zero
//! modulus. The `lunar.*` helpers mirror `textures/assets/lunar/cosmetics/functions.molang`;
//! context-dependent ones read `c.*` values from [`MolangContext`]. `math.random` draws from
//! the context's seeded [`Rng`] so renders are deterministic.
//!
//! # Errors
//! `MolangError` is returned for oversized input, syntax errors, unknown identifiers when
//! used as functions, division by zero and exceeding the step budget. Callers that want the
//! Bedrock "fail to 0" behaviour can use [`eval_or_zero`].

use std::collections::BTreeMap;

/// Maximum nesting depth of the parser (parentheses, ternary branches). This is a
/// stack-overflow guard for the recursive descent parser, not a ceiling on how
/// complex an expression may be; operator chains of any length are handled
/// iteratively.
pub const MAX_PARSE_DEPTH: u32 = 128;
/// Maximum evaluation steps per expression: a hang guard against pathological
/// expression trees, not a limit on legitimate content.
pub const MAX_EVAL_STEPS: u32 = 1_000_000;

/// Why a Molang expression could not be evaluated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MolangError {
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

/// Deterministic xorshift RNG backing `math.random`/`lunar.random_integer`.
///
/// Lunar uses `java.util.Random`/`ThreadLocalRandom` (`research/38` §4.3); the exact stream
/// is not part of the animation contract, so any seeded generator reproduces a frame
/// deterministically while keeping the distribution uniform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Default for Rng {
    fn default() -> Self {
        Self {
            state: 0x9E37_79B9_7F4A_7C15,
        }
    }
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform value in `[0, 1)`.
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / (1u32 << 24) as f32
    }

    /// Uniform value between `min` and `max` (order-insensitive).
    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        let (low, high) = if min <= max { (min, max) } else { (max, min) };
        low + self.next_f32() * (high - low)
    }
}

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
    /// Seeded source for `math.random` and friends (`research/38` §4.3 open item).
    pub rng: Rng,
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
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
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

impl Drop for Expr {
    fn drop(&mut self) {
        // Operator chains have no length cap, so a left-deep tree can be millions
        // of nodes deep. Recursive box destruction would overflow the stack;
        // dismantle the tree iteratively instead.
        let mut pending: Vec<Expr> = Vec::new();
        take_children(self, &mut pending);
        while let Some(mut expr) = pending.pop() {
            take_children(&mut expr, &mut pending);
            // `expr` now holds only placeholder children, so this drop is shallow.
        }
    }
}

/// Move `expr`'s children into `pending`, leaving cheap placeholders behind so
/// dropping `expr` itself cannot recurse.
fn take_children(expr: &mut Expr, pending: &mut Vec<Expr>) {
    let placeholder = || Expr::Number(0.0);
    match expr {
        Expr::Number(_) | Expr::Ident(_) => {}
        Expr::Unary(_, inner) => pending.push(std::mem::replace(inner.as_mut(), placeholder())),
        Expr::Binary(_, left, right) => {
            pending.push(std::mem::replace(left.as_mut(), placeholder()));
            pending.push(std::mem::replace(right.as_mut(), placeholder()));
        }
        Expr::Ternary(condition, then, otherwise) => {
            pending.push(std::mem::replace(condition.as_mut(), placeholder()));
            pending.push(std::mem::replace(then.as_mut(), placeholder()));
            pending.push(std::mem::replace(otherwise.as_mut(), placeholder()));
        }
        Expr::Coalesce(left, right) => {
            pending.push(std::mem::replace(left.as_mut(), placeholder()));
            pending.push(std::mem::replace(right.as_mut(), placeholder()));
        }
        Expr::Assign(_, value) => pending.push(std::mem::replace(value.as_mut(), placeholder())),
        Expr::Call(_, args) => pending.append(args),
        Expr::Seq(statements) => pending.append(statements),
    }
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

/// Sine whose argument is in degrees (Bedrock Molang semantics).
fn sin_deg(degrees: f32) -> f32 {
    degrees.to_radians().sin()
}

/// Cosine whose argument is in degrees.
fn cos_deg(degrees: f32) -> f32 {
    degrees.to_radians().cos()
}

fn context_value(ctx: &MolangContext, name: &str) -> f32 {
    ctx.context.get(name).copied().unwrap_or(0.0)
}

fn call(name: &str, args: &[f32], ctx: &mut MolangContext) -> Result<f32, MolangError> {
    let arg = |index: usize| args.get(index).copied().unwrap_or(0.0);
    let value = match name {
        "math.abs" => arg(0).abs(),
        // Trig takes and returns degrees (research/38 §4.3; Lunar math.sin/math.cos).
        "math.sin" => sin_deg(arg(0)),
        "math.cos" => cos_deg(arg(0)),
        "math.tan" => arg(0).to_radians().tan(),
        "math.asin" => arg(0).clamp(-1.0, 1.0).asin().to_degrees(),
        "math.acos" => arg(0).clamp(-1.0, 1.0).acos().to_degrees(),
        "math.atan" => arg(0).atan().to_degrees(),
        "math.atan2" => arg(0).atan2(arg(1)).to_degrees(),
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
        // Java remainder: sign follows the dividend, and a zero modulus is 0 (siwffrwsxlhltp).
        "math.mod" => {
            if arg(1) == 0.0 {
                0.0
            } else {
                arg(0) % arg(1)
            }
        }
        "math.sign" => arg(0).signum(),
        "math.pi" => std::f32::consts::PI,
        "math.to_deg" => arg(0).to_degrees(),
        "math.to_rad" => arg(0).to_radians(),
        "math.hermite_blend" => {
            let t = arg(0);
            t * t * (3.0 - 2.0 * t)
        }
        "math.lerprotate" => {
            let delta = (arg(1) - arg(0) + 180.0).rem_euclid(360.0) - 180.0;
            arg(0) + delta * arg(2)
        }
        "math.min_angle" => {
            let delta = (arg(0) - arg(1) + 180.0).rem_euclid(360.0) - 180.0;
            arg(1) + delta
        }
        "math.random" => {
            let roll = ctx.rng.next_f32();
            if args.is_empty() {
                roll
            } else if args.len() >= 2 {
                let low = arg(0).min(arg(1));
                let high = arg(0).max(arg(1));
                low + roll * (high - low)
            } else {
                roll * arg(0)
            }
        }
        "math.random_integer" => {
            let roll = ctx.rng.next_f32();
            let (low, high) = if args.len() >= 2 {
                (arg(0).min(arg(1)), arg(0).max(arg(1)))
            } else {
                (0.0, arg(0).max(0.0))
            };
            (low + roll * (high - low)).round()
        }
        "math.die_roll" => {
            let count = arg(0).max(0.0).min(1024.0) as u32;
            let low = if args.len() >= 2 { arg(1) } else { 1.0 };
            let high = if args.len() >= 3 { arg(2) } else { low };
            let mut total = 0.0;
            for _ in 0..count {
                total += ctx.rng.range(low, high);
            }
            total
        }
        "math.die_roll_integer" => {
            let count = arg(0).max(0.0).min(1024.0) as u32;
            let low = if args.len() >= 2 { arg(1) } else { 1.0 };
            let high = if args.len() >= 3 { arg(2) } else { low };
            let mut total = 0.0;
            for _ in 0..count {
                total += ctx.rng.range(low, high).round();
            }
            total
        }
        // ---- lunar.* helpers: exact formulas from cosmetics/functions.molang ----
        "lunar.cos" => cos_deg(arg(2) + context_value(ctx, "life_time") * arg(0)) * arg(1),
        "lunar.sin" => sin_deg(arg(2) + context_value(ctx, "life_time") * arg(0)) * arg(1),
        "lunar.sinw" => sin_deg(context_value(ctx, "life_time") * arg(0)) * arg(1),
        "lunar.cosw" => cos_deg(context_value(ctx, "life_time") * arg(0)) * arg(1),
        "lunar.movewave_sin" => {
            sin_deg(context_value(ctx, "distance_moved") * arg(0) + arg(2))
                * context_value(ctx, "normalized_ground_speed")
                * arg(1)
        }
        "lunar.movewave_cos" => {
            cos_deg(context_value(ctx, "distance_moved") * arg(0) + arg(2))
                * context_value(ctx, "normalized_ground_speed")
                * arg(1)
        }
        "lunar.movewave" => {
            cos_deg(context_value(ctx, "distance_moved") * arg(0) + arg(2))
                * 20.0
                * context_value(ctx, "normalized_ground_speed")
                * arg(1)
        }
        "lunar.sigmoid" => (arg(1) * 2.0) / (1.0 + arg(2).powf(-arg(0))) - arg(1),
        "lunar.highfalloff" => ((arg(0) - arg(1)) * -arg(2)).exp().clamp(0.0, 1.0),
        "lunar.smoothmin" => {
            if arg(2) == 0.0 {
                arg(0).min(arg(1))
            } else {
                let h = (0.5 + 0.5 * (arg(0) - arg(1)) / arg(2)).clamp(0.0, 1.0);
                arg(0) + (arg(1) - arg(0)) * h - arg(2) * h * (1.0 - h)
            }
        }
        "lunar.smoothclamp" => {
            let smoothmin = |a: f32, b: f32, k: f32| {
                if k == 0.0 {
                    a.min(b)
                } else {
                    let h = (0.5 + 0.5 * (a - b) / k).clamp(0.0, 1.0);
                    a + (b - a) * h - k * h * (1.0 - h)
                }
            };
            smoothmin(smoothmin(arg(0), arg(1), -arg(3)), arg(2), arg(3))
        }
        "lunar.interval" => {
            if arg(0) == 0.0 {
                0.0
            } else {
                let life = context_value(ctx, "life_time");
                (life / arg(0)).floor() - ((life - arg(1)) / arg(0)).floor()
            }
        }
        "lunar.lopsided_wave" => sin_deg(arg(0) + cos_deg(arg(0)) * arg(1)),
        "lunar.linear_wave" => {
            ctx.context.insert("pi".to_string(), std::f32::consts::PI);
            let progress = arg(0) * (std::f32::consts::PI / 180.0) + std::f32::consts::PI * 600.0;
            let hang = arg(1) * (std::f32::consts::PI / 180.0);
            let period = 2.0 * std::f32::consts::PI + hang * 2.0;
            let folded = progress.abs() % period;
            if folded > std::f32::consts::PI + hang {
                (-(progress.abs() % (std::f32::consts::PI + hang)) / std::f32::consts::PI + 1.0)
                    .clamp(0.0, 1.0)
            } else {
                ((progress.abs() % (std::f32::consts::PI + hang)) / std::f32::consts::PI).clamp(0.0, 1.0)
            }
        }
        "lunar.random_integer" => {
            let roll = ctx.rng.range(arg(0), arg(1));
            roll.round()
        }
        "lunar.speed_vibration" => {
            let speed = context_value(ctx, "movement_speed_smoothed");
            ctx.rng.range(speed * -arg(0), speed * arg(0))
        }
        "lunar.swim_x_stabilize" => {
            if context_value(ctx, "is_swimming") != 0.0 {
                -90.0
            } else {
                0.0
            }
        }
        "lunar.is_jumping" => {
            if context_value(ctx, "y_velocity") > 3.0 {
                1.0
            } else {
                0.0
            }
        }
        "lunar.check_for_groundspeed" => {
            if context_value(ctx, "ground_speed_smoothed") >= arg(0) {
                1.0
            } else {
                0.0
            }
        }
        "lunar.adapt_freq" => {
            sin_deg(arg(0) + arg(1) * context_value(ctx, "life_time")
                - sin_deg(context_value(ctx, "ground_speed_smoothed")))
        }
        "lunar.adapt_ampl" => {
            context_value(ctx, "ground_speed_smoothed").min(arg(0)) * arg(1)
        }
        "lunar.speed_adapt_sin" => {
            let freq = sin_deg(arg(0) + arg(1) * context_value(ctx, "life_time")
                - sin_deg(context_value(ctx, "ground_speed_smoothed")));
            let ampl = context_value(ctx, "ground_speed_smoothed").min(arg(2)) * arg(3);
            freq * ampl
        }
        "lunar.set_tick_step_value" => {
            ctx.context.insert("tick_step_value".to_string(), arg(0));
            arg(0)
        }
        _ => {
            if let Some(easing) = name.strip_prefix("lunar.ease") {
                ease(&format!("ease{easing}"), arg(0), &[])
            } else {
                return Err(MolangError::UnknownFunction(name.to_string()));
            }
        }
    };
    Ok(if value.is_finite() { value } else { 0.0 })
}

/// Easing functions shared by Molang (`lunar.ease*`) and GeckoLib keyframes.
///
/// Names are case-insensitive and match `meixzlmxnidcvr` (`research/38` §4.2): `linear`,
/// `none`, `custom`, `step`, the `easein|easeout|easeinout` x `sine, quad, cubic, quart,
/// quint, expo, circ, back, elastic, bounce` families, and `catmullrom` (evaluated here as
/// the plain 0..1 Hermite curve; GeckoLib keyframes with neighbour arguments use
/// [`hermite`] instead). `args` are the Bedrock easing arguments (`easingArgs`).
pub fn ease(name: &str, t: f32, args: &[f32]) -> f32 {
    let key = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    let t = t.clamp(0.0, 1.0);
    let arg = args.first().copied().unwrap_or(f32::NAN);
    let quadratic = |x: f32| x * x;
    let cubic = |x: f32| x * x * x;
    let sine = |x: f32| 1.0 - (x * std::f32::consts::FRAC_PI_2).cos();
    let circle = |x: f32| 1.0 - (1.0 - x * x).max(0.0).sqrt();
    let exp = |x: f32| 2f32.powf(10.0 * (x - 1.0));
    let elastic = |x: f32, period: f32| {
        if x == 0.0 {
            0.0
        } else if x == 1.0 {
            1.0
        } else {
            let period = if period.is_nan() { 1.0 } else { period };
            2f32.powf(10.0 * x - 10.0) * ((x - 1.0) * period * 20.0 * std::f32::consts::PI / 3.0).cos()
        }
    };
    let bounce_out = |x: f32| {
        let n = 7.5625;
        let d = 2.75;
        if x < 1.0 / d {
            n * x * x
        } else if x < 2.0 / d {
            n * (x - 1.5 / d) * (x - 1.5 / d) + 0.75
        } else if x < 2.5 / d {
            n * (x - 2.25 / d) * (x - 2.25 / d) + 0.9375
        } else {
            n * (x - 2.625 / d) * (x - 2.625 / d) + 0.984375
        }
    };
    let back_in = |x: f32, overshoot: f32| {
        let s = if overshoot.is_nan() { 1.70158 } else { overshoot * 1.70158 };
        x * x * ((s + 1.0) * x - s)
    };
    match key.as_str() {
        "" | "linear" | "none" | "custom" | "catmullrom" => t,
        "step" => {
            let n = if arg.is_nan() { 2.0 } else { arg.max(2.0) };
            let n = n as usize;
            if t < 0.0 {
                0.0
            } else {
                let inv = 1.0 / n as f32;
                let last = (n - 1) as f32 * inv;
                if t > last {
                    last
                } else {
                    let mut low = 0usize;
                    let mut high = n - 1;
                    while high - low != 1 {
                        let mid = low + (high - low) / 2;
                        if t >= mid as f32 * inv {
                            low = mid;
                        } else {
                            high = mid;
                        }
                    }
                    low as f32 * inv
                }
            }
        }
        "easeinsine" => sine(t),
        "easeoutsine" => 1.0 - sine(1.0 - t),
        "easeinoutsine" => {
            if t < 0.5 {
                sine(t * 2.0) / 2.0
            } else {
                1.0 - sine((1.0 - t) * 2.0) / 2.0
            }
        }
        "easeinquad" => quadratic(t),
        "easeoutquad" => 1.0 - quadratic(1.0 - t),
        "easeinoutquad" => {
            if t < 0.5 {
                quadratic(t * 2.0) / 2.0
            } else {
                1.0 - quadratic((1.0 - t) * 2.0) / 2.0
            }
        }
        "easeincubic" => cubic(t),
        "easeoutcubic" => 1.0 - cubic(1.0 - t),
        "easeinoutcubic" => {
            if t < 0.5 {
                cubic(t * 2.0) / 2.0
            } else {
                1.0 - cubic((1.0 - t) * 2.0) / 2.0
            }
        }
        "easeinquart" => t.powi(4),
        "easeoutquart" => 1.0 - (1.0 - t).powi(4),
        "easeinoutquart" => {
            if t < 0.5 {
                (t * 2.0).powi(4) / 2.0
            } else {
                1.0 - ((1.0 - t) * 2.0).powi(4) / 2.0
            }
        }
        "easeinquint" => t.powi(5),
        "easeoutquint" => 1.0 - (1.0 - t).powi(5),
        "easeinoutquint" => {
            if t < 0.5 {
                (t * 2.0).powi(5) / 2.0
            } else {
                1.0 - ((1.0 - t) * 2.0).powi(5) / 2.0
            }
        }
        "easeinexpo" => {
            if t == 0.0 {
                0.0
            } else {
                exp(t)
            }
        }
        "easeoutexpo" => {
            if t == 1.0 {
                1.0
            } else {
                1.0 - exp(1.0 - t)
            }
        }
        "easeinoutexpo" => {
            if t == 0.0 {
                0.0
            } else if t == 1.0 {
                1.0
            } else if t < 0.5 {
                exp(t * 2.0) / 2.0
            } else {
                1.0 - exp((1.0 - t) * 2.0) / 2.0
            }
        }
        "easeincirc" => circle(t),
        "easeoutcirc" => 1.0 - circle(1.0 - t),
        "easeinoutcirc" => {
            if t < 0.5 {
                circle(t * 2.0) / 2.0
            } else {
                1.0 - circle((1.0 - t) * 2.0) / 2.0
            }
        }
        "easeinback" => back_in(t, f32::NAN),
        "easeoutback" => {
            let s = if arg.is_nan() { 1.70158 } else { arg * 1.70158 };
            1.0 + (s + 1.0) * (t - 1.0).powi(3) + s * (t - 1.0).powi(2)
        }
        "easeinoutback" => {
            let s = if arg.is_nan() { 1.525 } else { arg * 1.525 };
            if t < 0.5 {
                back_in(t * 2.0, s / 1.70158) / 2.0
            } else {
                1.0 - back_in((1.0 - t) * 2.0, s / 1.70158) / 2.0
            }
        }
        "easeinelastic" => elastic(t, arg),
        "easeoutelastic" => 1.0 - elastic(1.0 - t, arg),
        "easeinoutelastic" => {
            let period = if arg.is_nan() { 1.0 } else { arg } / 1.5;
            if t < 0.5 {
                elastic(t * 2.0, period) / 2.0
            } else {
                1.0 - elastic((1.0 - t) * 2.0, period) / 2.0
            }
        }
        "easeinbounce" => 1.0 - bounce_out(1.0 - t),
        "easeoutbounce" => bounce_out(t),
        "easeinoutbounce" => {
            if t < 0.5 {
                (1.0 - bounce_out(1.0 - 2.0 * t)) / 2.0
            } else {
                (1.0 + bounce_out(2.0 * t - 1.0)) / 2.0
            }
        }
        // Unknown easing names fall back to linear, like meixzlmxnidcvr.fromString.
        _ => t,
    }
}

/// Cubic Hermite used by `catmullrom` keyframes: `p0`/`p3` are the neighbouring values,
/// `p1`/`p2` the segment endpoints (`meixzlmxnidcvr.imqemruczavcwb.jdqtfiadfzcykm`).
pub fn hermite(t: f32, p0: f32, p1: f32, p2: f32, p3: f32) -> f32 {
    0.5 * (2.0 * p1
        + (p2 - p0) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t * t * t)
}

/// Evaluate a JSON animation value: numbers are literals, strings are Molang expressions,
/// booleans are 0/1 and anything else is 0.
pub fn eval_value(
    value: &serde_json::Value,
    ctx: &mut MolangContext,
) -> Result<f32, MolangError> {
    match value {
        serde_json::Value::Number(number) => Ok(number.as_f64().unwrap_or(0.0) as f32),
        serde_json::Value::String(src) => eval_expression(src, ctx),
        serde_json::Value::Bool(flag) => Ok(if *flag { 1.0 } else { 0.0 }),
        _ => Ok(0.0),
    }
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
                // Left-deep operator chains are walked iteratively: a long
                // `1+1+1+...` must not recurse once per operator.
                let mut spine: Vec<(&str, &Expr)> = vec![(*op, right)];
                let mut node: &Expr = left;
                let mut value = loop {
                    match node {
                        Expr::Binary(inner_op, inner_left, inner_right) => {
                            spine.push((*inner_op, inner_right));
                            node = inner_left;
                        }
                        other => break self.eval(other)?,
                    }
                };
                for (op, right) in spine.into_iter().rev() {
                    self.step()?;
                    value = match op {
                        "&&" => {
                            if value != 0.0 && self.eval(right)? != 0.0 {
                                1.0
                            } else {
                                0.0
                            }
                        }
                        "||" => {
                            if value != 0.0 || self.eval(right)? != 0.0 {
                                1.0
                            } else {
                                0.0
                            }
                        }
                        _ => {
                            let r = self.eval(right)?;
                            apply_binary(op, value, r)?
                        }
                    };
                }
                Ok(value)
            }
            Expr::Ternary(condition, then, otherwise) => {
                if self.eval(condition)? != 0.0 {
                    self.eval(then)
                } else {
                    self.eval(otherwise)
                }
            }
            Expr::Coalesce(left, right) => {
                // Same iterative spine walk for `a ?? b ?? c`.
                let mut spine: Vec<&Expr> = vec![right];
                let mut node: &Expr = left;
                let mut value = loop {
                    match node {
                        Expr::Coalesce(inner_left, inner_right) => {
                            spine.push(inner_right);
                            node = inner_left;
                        }
                        other => break self.eval(other)?,
                    }
                };
                for right in spine.into_iter().rev() {
                    self.step()?;
                    if value == 0.0 {
                        value = self.eval(right)?;
                    }
                }
                Ok(value)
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
                call(name, &values, self.ctx)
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

/// One binary operator on two evaluated operands (the non-short-circuit cases).
fn apply_binary(op: &str, l: f32, r: f32) -> Result<f32, MolangError> {
    Ok(match op {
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
        // Bedrock trigonometry is in degrees (research/38 §4.3).
        assert!((eval_expression("math.sin(90)", &mut c).unwrap() - 1.0).abs() < 1e-6);
        assert!((eval_expression("math.asin(1)", &mut c).unwrap() - 90.0).abs() < 1e-5);
        assert_eq!(eval_expression("math.clamp(5, 0, 1)", &mut c).unwrap(), 1.0);
        assert_eq!(eval_expression("math.pow(2, 10)", &mut c).unwrap(), 1024.0);
        // math.mod follows Java: sign of the dividend, zero modulus is 0.
        assert_eq!(eval_expression("math.mod(-1, 4)", &mut c).unwrap(), -1.0);
        assert_eq!(eval_expression("math.mod(1, 0)", &mut c).unwrap(), 0.0);
        assert_eq!(eval_expression("math.hermite_blend(0.5)", &mut c).unwrap(), 0.5);
        // lunar.sigmoid(val, range, coef) = (range*2)/(1+coef^-val) - range.
        assert!((eval_expression("lunar.sigmoid(0, 1, 2)", &mut c).unwrap() - 0.0).abs() < 1e-6);
        assert!(eval_expression("lunar.sigmoid(2, 1, 2)", &mut c).unwrap() > 0.0);
        assert_eq!(eval_expression("nope(1)", &mut c).unwrap_err(), MolangError::UnknownFunction("nope".into()));
    }

    #[test]
    fn seeded_random_is_deterministic() {
        let mut a = MolangContext::new();
        let mut b = MolangContext::new();
        let first = eval_expression("math.random(0, 1)", &mut a).unwrap();
        assert!((0.0..1.0).contains(&first));
        assert_eq!(first, eval_expression("math.random(0, 1)", &mut b).unwrap());
        assert_ne!(first, eval_expression("math.random(0, 1)", &mut a).unwrap());
        let seeded = MolangContext { rng: Rng::new(7), ..MolangContext::new() };
        let mut c = seeded.clone();
        let mut d = seeded;
        assert_eq!(
            eval_expression("lunar.random_integer(0, 100)", &mut c).unwrap(),
            eval_expression("lunar.random_integer(0, 100)", &mut d).unwrap()
        );
    }

    #[test]
    fn easing_families() {
        assert_eq!(ease("linear", 0.25, &[]), 0.25);
        assert_eq!(ease("easeInSine", 0.0, &[]), 0.0);
        assert!((ease("easeInSine", 1.0, &[]) - 1.0).abs() < 1e-6);
        assert!((ease("easeInOutQuad", 0.5, &[]) - 0.5).abs() < 1e-6);
        // step(arg = 4) quantizes to quarters.
        assert_eq!(ease("step", 0.3, &[4.0]), 0.25);
        assert_eq!(ease("step", 0.9, &[4.0]), 0.75);
        assert_eq!(ease("nonesuch", 0.3, &[]), 0.3);
        assert!((hermite(0.5, 0.0, 0.0, 1.0, 1.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn json_values_evaluate() {
        let mut c = ctx();
        assert_eq!(eval_value(&serde_json::json!(1.5), &mut c).unwrap(), 1.5);
        assert_eq!(eval_value(&serde_json::json!("q.anim_time + 1"), &mut c).unwrap(), 3.0);
        assert_eq!(eval_value(&serde_json::json!(true), &mut c).unwrap(), 1.0);
        assert_eq!(eval_value(&serde_json::json!(null), &mut c).unwrap(), 0.0);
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
        // No expression-length or token-count roof: a long expression parses fine.
        let long = "1+".repeat(4096);
        assert!(eval_expression(&long, &mut c).is_err(), "trailing '+' is a syntax error");
        let long_valid = "1+".repeat(4096) + "1";
        assert_eq!(eval_expression(&long_valid, &mut c).unwrap(), 4097.0);
        // Past the parse-depth guard fails closed rather than overflowing the stack.
        let deep = format!("{}1{}", "(".repeat(600), ")".repeat(600));
        assert_eq!(eval_expression(&deep, &mut c).unwrap_err(), MolangError::TooDeep);
        assert_eq!(eval_expression("1 / 0", &mut c).unwrap_err(), MolangError::DivisionByZero);
        assert_eq!(eval_expression("1 +", &mut c).unwrap_err(), MolangError::Syntax("unexpected token None".into()));
        assert_eq!(eval_expression("$", &mut c).unwrap_err(), MolangError::BadChar(0, '$'));
        assert_eq!(eval_or_zero("1 / 0", &mut c), 0.0);
    }

    #[test]
    fn long_operator_chain_drops_without_recursing() {
        // No expression-length cap: 250k operators build a 250k-deep left-leaning
        // AST. Evaluation walks it iteratively and so must destruction, or the
        // drop overflows the stack.
        let mut c = ctx();
        let src = "1+".repeat(250_000) + "1";
        assert_eq!(eval_expression(&src, &mut c).unwrap(), 250_001.0);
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
