// SPDX-License-Identifier: GPL-3.0-only
//! Template compiler and renderer for the contract v0.2 grammar.
//!
//! Templates compile once per scenario into segments. A segment is either a
//! literal byte string or an expression slot. The compiler folds every part
//! that renders the same bytes in every session into the literal segments, so
//! a template without session dependent parts renders with one copy.
//! [`Template::fold_vars`] repeats the folding once the run fixes the scenario
//! variables.
//!
//! Rendering appends bytes to a caller supplied buffer, so a session reuses
//! one allocation. Module calls go through the [`TemplateFn`] seam.

mod check;
mod dist;
mod dump;
mod parse;
mod profile;

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;

use rand::{Rng, RngCore};
use rand_pcg::Pcg64Mcg;
use serde_yaml::Value as Yaml;

use crate::clock::{self, Clock};
use crate::function::{ArgValue, CallArgs, FnCall, FnErrorKind, NamedArg, TemplateFn, ValueType};
use crate::manifest::{ModuleContext, Param};

use dist::Dist;

pub use check::{CheckError, CheckScope, CheckWarning};
pub use dist::DEFAULT_CAP;
pub use parse::MAX_CALL_DEPTH;
pub use profile::Profiles;

/// Errors that template compilation or rendering reports.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TemplateError {
    /// A `{{` has no matching `}}`, or a `}}` has no matching `{{`.
    #[error("unbalanced '{0}' in template")]
    Unbalanced(&'static str),
    /// A placeholder holds no expression.
    #[error("empty placeholder")]
    EmptyPlaceholder,
    /// An expression does not follow the grammar.
    #[error("cannot parse expression '{expr}': {reason}")]
    Syntax {
        /// The expression text.
        expr: String,
        /// What the parser expected.
        reason: String,
    },
    /// Calls nest deeper than [`MAX_CALL_DEPTH`].
    #[error("calls nest deeper than {max} levels")]
    TooDeep {
        /// The limit.
        max: usize,
    },
    /// A reference names an unknown root or session field.
    #[error("unknown reference '{0}'")]
    UnknownReference(String),
    /// A call without module prefix names a function outside the core grammar.
    #[error("unknown function '{0}'")]
    UnknownFunction(String),
    /// A call uses a reserved root as its module name.
    #[error("'{0}' is reserved and cannot name a module")]
    ReservedModule(String),
    /// A call has more positional arguments than the function has parameters.
    #[error("function '{name}' takes at most {max} positional argument(s), got {got}")]
    Arity {
        /// Function name.
        name: String,
        /// Number of parameters.
        max: usize,
        /// Number of positional arguments given.
        got: usize,
    },
    /// A keyword names no parameter of the function.
    #[error("function '{function}' has no parameter '{param}'")]
    UnknownParameter {
        /// Function name.
        function: String,
        /// The keyword.
        param: String,
    },
    /// A call names one parameter twice.
    #[error("function '{function}' got parameter '{param}' twice")]
    DuplicateParameter {
        /// Function name, with the module prefix for module calls.
        function: String,
        /// The repeated parameter.
        param: String,
    },
    /// A call omits a required parameter.
    #[error("function '{function}' misses required parameter '{param}'")]
    MissingParameter {
        /// Function name.
        function: String,
        /// The missing parameter.
        param: String,
    },
    /// An argument has a type that cannot bind the parameter.
    #[error("parameter '{param}' of '{function}' takes {expected}, got {got}")]
    ArgumentType {
        /// Function name.
        function: String,
        /// Parameter name.
        param: String,
        /// Declared parameter type.
        expected: ValueType,
        /// Type of the argument.
        got: ValueType,
    },
    /// A `hex()` literal is malformed.
    #[error("bad hex literal: {0}")]
    Hex(String),
    /// A rendered variable is not defined in the scenario or the session.
    #[error("undefined variable '{0}'")]
    UndefinedVariable(String),
    /// A value that must be an integer is not one.
    #[error("'{0}' is not an integer")]
    NotInteger(String),
    /// `fill()` received a negative size.
    #[error("fill() needs a non negative size, got {0}")]
    NegativeFill(i64),
    /// `rand_int()` received a lower bound above its upper bound.
    #[error("rand_int({lo}, {hi}) has an empty range")]
    EmptyRange {
        /// Lower bound.
        lo: i64,
        /// Upper bound.
        hi: i64,
    },
    /// `int_bytes()` received a width outside 1 to 8.
    #[error("int_bytes() takes a width from 1 to 8 bytes, got {0}")]
    IntBytesWidth(i64),
    /// `int_bytes()` received an endianness other than `'big'` or `'little'`.
    #[error("int_bytes() takes the endianness 'big' or 'little', got '{0}'")]
    IntBytesEndianness(String),
    /// `int_bytes()` received a negative value or one that does not fit.
    #[error("int_bytes() value {value} does not fit {width} byte(s) as an unsigned integer")]
    IntBytesRange {
        /// The value.
        value: i64,
        /// The width in bytes.
        width: i64,
    },
    /// `now()` received a format other than `'http_date'`, `'epoch_s'`, or
    /// `'epoch_ms'`.
    #[error("unknown format '{0}' of now(), expected one of http_date, epoch_s, epoch_ms")]
    NowFormat(String),
    /// The list of `pick()` has an entry that is empty or whose range is not
    /// `[a-b]` with `a` up to `b`.
    #[error("pick() takes names with commas between them, each with at most one range such as [1-20], got '{0}'")]
    PickList(String),
    /// A template reads `session.server_ip` on a transport that knows no
    /// address, or before the connection is open.
    #[error("session.server_ip is not known on this connection")]
    NoServerAddress,
    /// The clock is at an instant that `now('http_date')` cannot write with a
    /// four digit year.
    #[error("the clock reads {0} ms since the epoch, which has no four digit year")]
    NowRange(i64),
    /// A reference names a profile that the scenario does not declare, or the
    /// template renders without the profiles of its scenario.
    #[error("undefined profile '{0}'")]
    UndefinedProfile(String),
    /// A value that must be a number is not one.
    #[error("'{0}' is not a number")]
    NotNumber(String),
    /// An argument of a `dist` function is outside its range.
    #[error("parameter '{param}' of '{function}' {rule}")]
    DistParameter {
        /// Qualified function name.
        function: String,
        /// Parameter name.
        param: String,
        /// The rule that the value breaks.
        rule: &'static str,
    },
    /// `dist.uniform` received a lower bound above its upper bound.
    #[error("uniform() has low greater than high")]
    UniformRange,
    /// A YAML value has a type that a variable or count cannot take.
    #[error("unsupported value {0}")]
    UnsupportedValue(String),
    /// A module function failed.
    #[error("{module}.{function}: {kind}: {message}")]
    Function {
        /// Module name.
        module: String,
        /// Function name.
        function: String,
        /// Failure class, which names the failure label.
        kind: FnErrorKind,
        /// Message of the module.
        message: String,
    },
}

/// A scenario variable value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// An integer.
    Int(i64),
    /// A floating point number.
    Float(f64),
    /// A boolean.
    Bool(bool),
    /// A string.
    Str(String),
    /// Bytes that are not UTF-8, which only a `set` action binds.
    Bytes(Vec<u8>),
}

impl Value {
    /// Converts a YAML scalar into a value.
    pub fn from_yaml(v: &Yaml) -> Result<Self, TemplateError> {
        Ok(match v {
            Yaml::Bool(b) => Value::Bool(*b),
            Yaml::Number(n) => match (n.as_i64(), n.as_f64()) {
                (Some(i), _) => Value::Int(i),
                (None, Some(f)) => Value::Float(f),
                (None, None) => return Err(TemplateError::UnsupportedValue(n.to_string())),
            },
            Yaml::String(s) => Value::Str(s.clone()),
            other => return Err(TemplateError::UnsupportedValue(format!("{other:?}"))),
        })
    }

    /// Parses a command line override or a test parameter. Integers stay
    /// integers, then floats, then booleans, and anything else is a string.
    pub fn parse_override(text: &str) -> Self {
        if let Ok(i) = text.parse::<i64>() {
            Value::Int(i)
        } else if let Ok(f) = text.parse::<f64>() {
            Value::Float(f)
        } else if text == "true" || text == "false" {
            Value::Bool(text == "true")
        } else {
            Value::Str(text.to_string())
        }
    }

    /// Converts the bytes that a `set` action rendered.
    ///
    /// The result is an integer, float, or boolean only when that value
    /// renders back to exactly `bytes`, so a later `send` of the variable
    /// gives the same bytes. Other UTF-8 text stays a string, and other bytes
    /// stay bytes. A number or boolean costs no allocation.
    pub fn from_rendered(bytes: &[u8]) -> Self {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return Value::Bytes(bytes.to_vec());
        };
        let typed = if let Ok(i) = text.parse::<i64>() {
            Some(Value::Int(i))
        } else if let Ok(f) = text.parse::<f64>() {
            Some(Value::Float(f))
        } else {
            text.parse::<bool>().ok().map(Value::Bool)
        };
        match typed {
            Some(value) if value.renders_as(text) => value,
            _ => Value::Str(text.to_string()),
        }
    }

    /// Returns true when the value renders to `text`, without an allocation.
    fn renders_as(&self, text: &str) -> bool {
        /// Matches what is written against the rest of the expected text.
        struct Rest<'a>(&'a str);
        impl fmt::Write for Rest<'_> {
            fn write_str(&mut self, part: &str) -> fmt::Result {
                self.0 = self.0.strip_prefix(part).ok_or(fmt::Error)?;
                Ok(())
            }
        }
        let mut rest = Rest(text);
        fmt::Write::write_fmt(&mut rest, format_args!("{self}")).is_ok() && rest.0.is_empty()
    }

    /// Returns the value as an integer when it has an exact integer form.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Str(s) => text_as_i64(s),
            Value::Float(f) => float_as_i64(*f),
            Value::Bool(_) | Value::Bytes(_) => None,
        }
    }
}

/// Reads text where an integer is asked for, such as `03`, `+5`, ` 7`, or
/// `1e3`.
fn text_as_i64(text: &str) -> Option<i64> {
    let exact = text.trim().parse().ok();
    // Float forms take no white space, as a command line override takes none.
    exact.or_else(|| text.parse().ok().and_then(float_as_i64))
}

/// Converts a float with an exact integer form.
fn float_as_i64(f: f64) -> Option<i64> {
    // The range check keeps the cast exact.
    (f.fract() == 0.0 && f.abs() < 9.0e15).then_some(f as i64)
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(i) => write!(f, "{i}"),
            Value::Float(x) => write!(f, "{x}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Str(s) => f.write_str(s),
            // A template renders the bytes themselves, not this text.
            Value::Bytes(b) => write!(f, "{}", String::from_utf8_lossy(b)),
        }
    }
}

/// Variables by name.
pub type Vars = HashMap<String, Value>;

/// Deterministic printable filler for `fill()`.
///
/// The filler holds [`Filler::SIZE`] bytes generated from a seed, and
/// [`Filler::fill`] copies from a random offset, so payloads differ between
/// sessions without a random number per byte.
pub struct Filler {
    buf: Vec<u8>,
}

impl Filler {
    /// Size of the filler buffer in bytes.
    pub const SIZE: usize = 1 << 20;

    /// Builds the filler from a seed. The same seed always gives the same bytes.
    pub fn new(seed: u64) -> Self {
        const ALPHABET: &[u8] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 .,;:-_<>/=\"'\n";
        let mut rng = Pcg64Mcg::new(u128::from(seed));
        let buf = (0..Self::SIZE)
            .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())])
            .collect();
        Filler { buf }
    }

    /// Appends `n` filler bytes to `out`, starting at an offset drawn from `rng`.
    pub fn fill<R: Rng + ?Sized>(&self, out: &mut Vec<u8>, n: usize, rng: &mut R) {
        out.reserve(n);
        self.spans(n, rng, |start, end| {
            out.extend_from_slice(&self.buf[start..end])
        });
    }

    /// Returns the filler bytes, which [`Part::Filler`] ranges index.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf
    }

    /// Calls `f` with the ranges of the filler that `fill` would copy for
    /// `n` bytes, in order, after the same single draw from `rng`.
    fn spans<R: Rng + ?Sized>(&self, mut n: usize, rng: &mut R, mut f: impl FnMut(usize, usize)) {
        let mut off = rng.gen_range(0..self.buf.len());
        while n > 0 {
            let take = n.min(self.buf.len() - off);
            f(off, off + take);
            n -= take;
            off = 0;
        }
    }
}

/// One piece of the output of [`Template::render_parts`].
///
/// The pieces in order give the bytes that [`Template::render_into`] renders
/// for the same context, so a writer can send them as one vectored write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The bytes `start..end` of the output buffer of the render.
    Out {
        /// First byte.
        start: usize,
        /// One past the last byte.
        end: usize,
    },
    /// The bytes `start..end` of [`Filler::as_bytes`].
    Filler {
        /// First byte.
        start: usize,
        /// One past the last byte.
        end: usize,
    },
}

/// Everything a render needs besides the template itself.
pub struct RenderCtx<'a, R: RngCore> {
    /// Scenario variables.
    pub vars: &'a Vars,
    /// Variables bound by `set` during this session. They shadow `vars`.
    pub overlay: &'a Vars,
    /// Session id that `{{ session.id }}` renders.
    pub session_id: u64,
    /// Flow id that `{{ session.flow }}` renders.
    pub flow: &'a str,
    /// The bytes that the previous `expect` of this side consumed.
    pub last: &'a [u8],
    /// Session random number generator.
    pub rng: &'a mut R,
    /// Shared filler for `fill()`.
    pub filler: &'a Filler,
    /// Module functions of the session.
    pub functions: &'a mut dyn TemplateFn,
    /// The clock that `now()` reads, [`SystemClock`](crate::SystemClock) in a
    /// production run and a pinned clock in a test or a golden.
    pub clock: &'a dyn Clock,
}

impl<'a, R: RngCore> RenderCtx<'a, R> {
    fn lookup(&self, name: &str) -> Result<&'a Value, TemplateError> {
        let (overlay, vars): (&'a Vars, &'a Vars) = (self.overlay, self.vars);
        overlay
            .get(name)
            .or_else(|| vars.get(name))
            .ok_or_else(|| TemplateError::UndefinedVariable(name.to_string()))
    }
}

/// A value that the compiler knows without a session.
#[derive(Clone, Debug, PartialEq)]
enum Const {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(String),
    Bytes(Vec<u8>),
}

impl Const {
    fn from_value(v: &Value) -> Self {
        match v {
            Value::Int(i) => Const::Int(*i),
            Value::Float(f) => Const::Float(*f),
            Value::Bool(b) => Const::Bool(*b),
            Value::Str(s) => Const::Text(s.clone()),
            Value::Bytes(b) => Const::Bytes(b.clone()),
        }
    }

    fn value_type(&self) -> ValueType {
        match self {
            Const::Int(_) => ValueType::Int,
            Const::Float(_) => ValueType::Float,
            Const::Bool(_) => ValueType::Boolean,
            Const::Text(_) => ValueType::Text,
            Const::Bytes(_) => ValueType::Bytes,
        }
    }

    fn val(&self) -> Val<'_> {
        match self {
            Const::Int(i) => Val::Int(*i),
            Const::Float(f) => Val::Float(*f),
            Const::Bool(b) => Val::Bool(*b),
            Const::Text(s) => Val::Text(Cow::Borrowed(s)),
            Const::Bytes(b) => Val::Bytes(Cow::Borrowed(b)),
        }
    }
}

/// A module function call slot.
#[derive(Clone, Debug, PartialEq)]
struct ModuleCall {
    module: String,
    function: String,
    positional: Vec<Expr>,
    named: Vec<(String, Expr)>,
}

/// A checked expression. Core function arguments are bound to their
/// parameters in declaration order.
#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Const(Const),
    Var(String),
    SessionId,
    SessionFlow,
    /// `session.server_ip`, which the session keeps in its overlay under
    /// [`SERVER_IP`].
    ServerIp,
    Last,
    Fill(Box<Expr>),
    Hex(Box<Expr>),
    RandInt(Box<Expr>, Box<Expr>),
    /// `int_bytes(value, width, endianness)` with the default bound.
    IntBytes(Box<Expr>, Box<Expr>, Box<Expr>),
    /// `now(format)`.
    Now(Box<Expr>),
    /// `pick(list)`.
    Pick(Box<Expr>),
    /// A profile of the scenario. The loader folds it into text.
    Profile(String),
    /// A `dist` call with every parameter bound in declaration order,
    /// `cap` included.
    Dist(Dist, Vec<Expr>),
    Call(Box<ModuleCall>),
    /// A variable that binds an `int` or `float` parameter of a module
    /// function, so text that spells a number reaches it as a number.
    Number(Box<Expr>, ValueType),
}

/// What [`Expr::fold`] may substitute.
#[derive(Clone, Copy, Default)]
struct Fold<'a> {
    vars: Option<&'a Vars>,
    profiles: Option<&'a Profiles>,
}

impl Expr {
    /// The static type, with [`ValueType::Any`] for variables.
    fn value_type(&self) -> ValueType {
        match self {
            Expr::Const(c) => c.value_type(),
            Expr::Var(_) => ValueType::Any,
            Expr::SessionId | Expr::RandInt(..) | Expr::Dist(..) => ValueType::Int,
            Expr::SessionFlow
            | Expr::ServerIp
            | Expr::Fill(_)
            | Expr::Pick(_)
            | Expr::Profile(_) => ValueType::Text,
            Expr::Last | Expr::Hex(_) | Expr::IntBytes(..) | Expr::Call(_) => ValueType::Bytes,
            Expr::Now(format) => now_type(format),
            Expr::Number(e, _) => e.value_type(),
        }
    }

    /// Folds the parts that need no session. `with` holds the variables and
    /// profiles that may be substituted.
    fn fold(self, with: Fold<'_>) -> Result<Expr, TemplateError> {
        let constants = with.vars;
        let fold_box = |e: Box<Expr>| e.fold(with).map(Box::new);
        Ok(match self {
            Expr::Var(name) => match constants.and_then(|c| c.get(&name)) {
                Some(v) => Expr::Const(Const::from_value(v)),
                None => Expr::Var(name),
            },
            Expr::Profile(name) => match with.profiles.and_then(|p| p.render(&name)) {
                Some(text) => Expr::Const(Const::Text(text)),
                None => Expr::Profile(name),
            },
            Expr::Dist(d, args) => Expr::Dist(
                d,
                args.into_iter()
                    .map(|e| e.fold(with))
                    .collect::<Result<_, _>>()?,
            ),
            Expr::Hex(s) => match *fold_box(s)? {
                Expr::Const(Const::Text(s)) => Expr::Const(Const::Bytes(decode_hex(&s)?)),
                other => Expr::Hex(Box::new(other)),
            },
            Expr::Fill(n) => Expr::Fill(fold_box(n)?),
            Expr::RandInt(a, b) => Expr::RandInt(fold_box(a)?, fold_box(b)?),
            Expr::IntBytes(value, width, order) => {
                let (value, width, order) = (fold_box(value)?, fold_box(width)?, fold_box(order)?);
                // A call whose arguments are all known and valid renders the
                // same bytes in every session. An invalid one stays, so that
                // it fails when rendered.
                if let (Expr::Const(v), Expr::Const(w), Expr::Const(o)) =
                    (&*value, &*width, &*order)
                {
                    if let Some(bytes) = fold_int_bytes(v, w, o) {
                        return Ok(Expr::Const(Const::Bytes(bytes)));
                    }
                }
                Expr::IntBytes(value, width, order)
            }
            // The clock differs between sessions, so `now()` never folds.
            Expr::Now(format) => Expr::Now(fold_box(format)?),
            // A list of one name is that name in every session.
            Expr::Pick(list) => {
                let list = fold_box(list)?;
                if let Expr::Const(Const::Text(t)) = &*list {
                    // A list that a parameter of the test broke ends the run
                    // here and not in every session.
                    if let [name] = names(t)?.as_slice() {
                        if name.count() == 1 {
                            return Ok(Expr::Const(Const::Text(name.at(0))));
                        }
                    }
                }
                Expr::Pick(list)
            }
            Expr::Call(call) => {
                let ModuleCall {
                    module,
                    function,
                    positional,
                    named,
                } = *call;
                Expr::Call(Box::new(ModuleCall {
                    module,
                    function,
                    positional: positional
                        .into_iter()
                        .map(|e| e.fold(with))
                        .collect::<Result<_, _>>()?,
                    named: named
                        .into_iter()
                        .map(|(k, e)| e.fold(with).map(|e| (k, e)))
                        .collect::<Result<_, _>>()?,
                }))
            }
            // A constant has the type that the check of the scenario saw.
            Expr::Number(e, ty) => match e.fold(with)? {
                folded @ Expr::Const(_) => folded,
                other => Expr::Number(Box::new(other), ty),
            },
            other @ (Expr::Const(_)
            | Expr::SessionId
            | Expr::SessionFlow
            | Expr::ServerIp
            | Expr::Last) => other,
        })
    }

    fn visit<'e>(&'e self, f: &mut dyn FnMut(&'e Expr)) {
        f(self);
        match self {
            Expr::Fill(e) | Expr::Hex(e) | Expr::Now(e) | Expr::Pick(e) | Expr::Number(e, _) => {
                e.visit(f)
            }
            Expr::IntBytes(a, b, c) => {
                a.visit(f);
                b.visit(f);
                c.visit(f);
            }
            Expr::RandInt(a, b) => {
                a.visit(f);
                b.visit(f);
            }
            Expr::Dist(_, args) => {
                for e in args {
                    e.visit(f);
                }
            }
            Expr::Call(c) => {
                for e in c.positional.iter().chain(c.named.iter().map(|(_, e)| e)) {
                    e.visit(f);
                }
            }
            Expr::Const(_)
            | Expr::Var(_)
            | Expr::Profile(_)
            | Expr::SessionId
            | Expr::SessionFlow
            | Expr::ServerIp
            | Expr::Last => {}
        }
    }

    /// See [`Template::texts`].
    fn texts(&self, var: &mut dyn FnMut(&str) -> Option<Vec<Names>>) -> Option<Vec<Names>> {
        match self {
            Expr::Var(name) => var(name),
            Expr::Pick(list) => {
                // The list is one text, so a range in it is still unread.
                let mut out = Vec::new();
                for text in list.texts(var)? {
                    if text.around().is_some() {
                        return None;
                    }
                    out.extend(names(&text.at(0)).ok()?);
                }
                Some(out)
            }
            Expr::Const(c) => {
                let mut out = Vec::new();
                c.val().write_to(&mut out);
                Some(vec![Names::one(String::from_utf8(out).ok()?)])
            }
            _ => None,
        }
    }

    fn mark_numbers(&mut self, ctx: &ModuleContext) {
        match self {
            Expr::Call(call) => {
                let ModuleCall {
                    module,
                    function,
                    positional,
                    named,
                } = &mut **call;
                let params = ctx
                    .callable
                    .get(module.as_str())
                    .and_then(Option::as_ref)
                    .and_then(|catalog| catalog.get(function.as_str()))
                    .map_or(&[][..], |sig| &sig.params);
                for (i, arg) in positional.iter_mut().enumerate() {
                    arg.mark_argument(params.get(i), ctx);
                }
                for (name, arg) in named {
                    arg.mark_argument(params.iter().find(|p| p.name == *name), ctx);
                }
            }
            Expr::Fill(e) | Expr::Hex(e) | Expr::Now(e) | Expr::Pick(e) | Expr::Number(e, _) => {
                e.mark_numbers(ctx)
            }
            Expr::IntBytes(a, b, c) => {
                for e in [a, b, c] {
                    e.mark_numbers(ctx);
                }
            }
            Expr::RandInt(a, b) => {
                a.mark_numbers(ctx);
                b.mark_numbers(ctx);
            }
            Expr::Dist(_, args) => {
                for e in args {
                    e.mark_numbers(ctx);
                }
            }
            Expr::Const(_)
            | Expr::Var(_)
            | Expr::Profile(_)
            | Expr::SessionId
            | Expr::SessionFlow
            | Expr::ServerIp
            | Expr::Last => {}
        }
    }

    fn mark_argument(&mut self, param: Option<&Param>, ctx: &ModuleContext) {
        match param.map(|p| p.ty) {
            Some(ty @ (ValueType::Int | ValueType::Float)) if matches!(self, Expr::Var(_)) => {
                let var = std::mem::replace(self, Expr::Last);
                *self = Expr::Number(Box::new(var), ty);
            }
            _ => self.mark_numbers(ctx),
        }
    }

    /// Names the expression in error messages.
    fn label(&self) -> String {
        match self {
            Expr::Var(n) => format!("vars.{n}"),
            Expr::SessionId => "session.id".into(),
            Expr::SessionFlow => "session.flow".into(),
            Expr::ServerIp => SERVER_IP.into(),
            Expr::Last => "last".into(),
            Expr::Fill(_) => "fill()".into(),
            Expr::Hex(_) => "hex()".into(),
            Expr::RandInt(..) => "rand_int()".into(),
            Expr::IntBytes(..) => "int_bytes()".into(),
            Expr::Now(_) => "now()".into(),
            Expr::Pick(_) => "pick()".into(),
            Expr::Profile(n) => format!("profiles.{n}"),
            Expr::Dist(d, _) => format!("{}()", d.qualified()),
            Expr::Call(c) => format!("{}.{}()", c.module, c.function),
            Expr::Number(e, _) => e.label(),
            Expr::Const(c) => {
                let mut out = Vec::new();
                c.val().write_to(&mut out);
                String::from_utf8_lossy(&out).into_owned()
            }
        }
    }
}

/// A value during rendering, borrowed where possible.
#[derive(Debug)]
enum Val<'v> {
    Int(i64),
    Float(f64),
    Bool(bool),
    Text(Cow<'v, str>),
    Bytes(Cow<'v, [u8]>),
}

impl Val<'_> {
    fn from_value(v: &Value) -> Val<'_> {
        match v {
            Value::Int(i) => Val::Int(*i),
            Value::Float(f) => Val::Float(*f),
            Value::Bool(b) => Val::Bool(*b),
            Value::Str(s) => Val::Text(Cow::Borrowed(s)),
            Value::Bytes(b) => Val::Bytes(Cow::Borrowed(b)),
        }
    }

    fn arg(&self) -> ArgValue<'_> {
        match self {
            Val::Int(i) => ArgValue::Int(*i),
            Val::Float(f) => ArgValue::Float(*f),
            Val::Bool(b) => ArgValue::Boolean(*b),
            Val::Text(s) => ArgValue::Text(s),
            Val::Bytes(b) => ArgValue::Bytes(b),
        }
    }

    fn write_to(&self, out: &mut Vec<u8>) {
        use std::io::Write;
        // Writing into a Vec cannot fail.
        let _ = match self {
            Val::Int(i) => write!(out, "{i}"),
            Val::Float(f) => write!(out, "{f}"),
            Val::Bool(b) => write!(out, "{b}"),
            Val::Text(s) => out.write_all(s.as_bytes()),
            Val::Bytes(b) => out.write_all(b),
        };
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Seg {
    Lit(Vec<u8>),
    Expr(Expr),
}

/// A compiled template.
#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    segs: Vec<Seg>,
}

/// One module call that a template makes, for checks against the function
/// catalog before a run starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallSite<'t> {
    /// Module name.
    pub module: &'t str,
    /// Function name without the module prefix.
    pub function: &'t str,
    /// Number of positional arguments.
    pub positional: usize,
    /// Keyword names in call order.
    pub keywords: Vec<&'t str>,
}

impl Template {
    /// Returns a template that renders `bytes` unchanged.
    pub fn literal(bytes: impl Into<Vec<u8>>) -> Self {
        Template {
            segs: vec![Seg::Lit(bytes.into())],
        }
    }

    /// Compiles template source text and folds every part that needs no
    /// session.
    pub fn compile(src: &str) -> Result<Self, TemplateError> {
        let mut t = Template { segs: Vec::new() };
        let mut rest = src;
        while let Some(open) = rest.find("{{") {
            let (text, after) = rest.split_at(open);
            t.push_lit(text.as_bytes());
            let after = after.get(2..).unwrap_or_default();
            let close = after.find("}}").ok_or(TemplateError::Unbalanced("{{"))?;
            let (expr, tail) = after.split_at(close);
            let expr = expr.trim();
            if expr.is_empty() {
                return Err(TemplateError::EmptyPlaceholder);
            }
            t.push_expr(parse::parse_expression(expr)?.fold(Fold::default())?);
            rest = tail.get(2..).unwrap_or_default();
        }
        if rest.contains("}}") {
            return Err(TemplateError::Unbalanced("}}"));
        }
        t.push_lit(rest.as_bytes());
        Ok(t)
    }

    /// Compiles a YAML scalar that is either an integer or a template.
    pub fn from_yaml_count(v: &Yaml) -> Result<Self, TemplateError> {
        match v {
            Yaml::Number(n) => n
                .as_i64()
                .map(|i| Template::literal(i.to_string()))
                .ok_or_else(|| TemplateError::NotInteger(n.to_string())),
            Yaml::String(s) => Template::compile(s),
            other => Err(TemplateError::UnsupportedValue(format!("{other:?}"))),
        }
    }

    /// Returns a copy in which every reference to a variable in `constants`
    /// is replaced by its value, folded again.
    ///
    /// The caller passes the scenario variables after test parameter
    /// overrides, without the variables that any `set` action binds, because
    /// those differ between sessions. The result renders the same bytes as
    /// the original for every session and draws the same random numbers.
    pub fn fold_vars(&self, constants: &Vars) -> Result<Self, TemplateError> {
        self.folded(Fold {
            vars: Some(constants),
            profiles: None,
        })
    }

    /// Returns a copy in which every reference to a profile that `profiles`
    /// declares is replaced by its rendered text. References to other
    /// profiles stay and fail when rendered.
    ///
    /// The loader calls this once per scenario, so a compiled scenario needs
    /// no profile lookup while it runs.
    pub fn fold_profiles(&self, profiles: &Profiles) -> Result<Self, TemplateError> {
        self.folded(Fold {
            vars: None,
            profiles: Some(profiles),
        })
    }

    fn folded(&self, with: Fold<'_>) -> Result<Self, TemplateError> {
        let mut t = Template { segs: Vec::new() };
        for seg in &self.segs {
            match seg {
                Seg::Lit(b) => t.push_lit(b),
                Seg::Expr(e) => t.push_expr(e.clone().fold(with)?),
            }
        }
        Ok(t)
    }

    fn push_lit(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        if let Some(Seg::Lit(prev)) = self.segs.last_mut() {
            prev.extend_from_slice(bytes);
        } else {
            self.segs.push(Seg::Lit(bytes.to_vec()));
        }
    }

    fn push_expr(&mut self, expr: Expr) {
        if let Expr::Const(c) = &expr {
            let mut bytes = Vec::new();
            c.val().write_to(&mut bytes);
            self.push_lit(&bytes);
        } else {
            self.segs.push(Seg::Expr(expr));
        }
    }

    /// Returns true when the template renders the same bytes in every session.
    pub fn is_static(&self) -> bool {
        self.segs.iter().all(|s| matches!(s, Seg::Lit(_)))
    }

    /// Returns the bytes of a static template, and `None` otherwise.
    pub fn as_static(&self) -> Option<&[u8]> {
        match self.segs.as_slice() {
            [] => Some(&[]),
            [Seg::Lit(b)] => Some(b),
            _ => None,
        }
    }

    /// Returns true when the template refers to `last`.
    pub fn uses_last(&self) -> bool {
        let mut found = false;
        self.visit(&mut |e| found |= matches!(e, Expr::Last));
        found
    }

    /// Returns true when the template reads `session.server_ip`.
    pub fn uses_server_ip(&self) -> bool {
        let mut found = false;
        self.visit(&mut |e| found |= matches!(e, Expr::ServerIp));
        found
    }

    /// Marks every variable that binds an `int` or `float` parameter of a
    /// module function, by the catalogs of `ctx`.
    ///
    /// A `set` keeps text such as `03` as text. The mark reads it as a number
    /// for such a parameter, so it binds as it does for `fill()`.
    pub(crate) fn mark_numbers(&mut self, ctx: &ModuleContext) {
        for seg in &mut self.segs {
            if let Seg::Expr(e) = seg {
                e.mark_numbers(ctx);
            }
        }
    }

    fn visit<'e>(&'e self, f: &mut dyn FnMut(&'e Expr)) {
        for seg in &self.segs {
            if let Seg::Expr(e) = seg {
                e.visit(f);
            }
        }
    }

    /// Returns the scenario variables that the template reads, in order.
    pub fn variables(&self) -> Vec<&str> {
        let mut out = Vec::new();
        self.visit(&mut |e| {
            if let Expr::Var(n) = e {
                out.push(n.as_str());
            }
        });
        out
    }

    /// Returns every text that the template can render to, when it consists of
    /// fixed text around at most one variable or `pick()`. `var` answers for
    /// a variable. `None` means that only a run can tell.
    pub(crate) fn texts(
        &self,
        var: &mut dyn FnMut(&str) -> Option<Vec<Names>>,
    ) -> Option<Vec<Names>> {
        let (mut before, mut after) = (String::new(), String::new());
        let mut middle = None;
        for seg in &self.segs {
            let fixed = match seg {
                Seg::Lit(b) => std::str::from_utf8(b).ok()?.to_owned(),
                Seg::Expr(Expr::Const(c)) => {
                    let mut out = Vec::new();
                    c.val().write_to(&mut out);
                    String::from_utf8(out).ok()?
                }
                Seg::Expr(e) => {
                    if middle.is_some() {
                        return None;
                    }
                    middle = Some(e.texts(var)?);
                    continue;
                }
            };
            if middle.is_some() {
                after.push_str(&fixed);
            } else {
                before.push_str(&fixed);
            }
        }
        Some(match middle {
            None => vec![Names::one(before)],
            Some(names) => names
                .into_iter()
                .map(|n| n.wrapped(&before, &after))
                .collect(),
        })
    }

    /// Returns the module calls of the template, outer calls before the
    /// calls in their arguments.
    pub fn module_calls(&self) -> Vec<CallSite<'_>> {
        let mut out = Vec::new();
        self.visit(&mut |e| {
            if let Expr::Call(c) = e {
                out.push(CallSite {
                    module: &c.module,
                    function: &c.function,
                    positional: c.positional.len(),
                    keywords: c.named.iter().map(|(k, _)| k.as_str()).collect(),
                });
            }
        });
        out
    }

    /// Renders the template and appends the bytes to `out`.
    ///
    /// On error the bytes already appended are unspecified.
    pub fn render_into<R: RngCore>(
        &self,
        ctx: &mut RenderCtx<'_, R>,
        out: &mut Vec<u8>,
    ) -> Result<(), TemplateError> {
        for seg in &self.segs {
            match seg {
                Seg::Lit(b) => out.extend_from_slice(b),
                Seg::Expr(e) => render_expr(e, ctx, out)?,
            }
        }
        Ok(())
    }

    /// Renders the template as parts, so that large `fill()` bodies point
    /// into the shared filler instead of being copied.
    ///
    /// Every `fill()` at the top level of the template that renders at least
    /// `min_ref` bytes becomes [`Part::Filler`] ranges, and every other byte
    /// is appended to `out` and covered by [`Part::Out`] ranges. The parts
    /// are appended to `parts` in output order. Joined, they equal the bytes
    /// that [`Template::render_into`] renders, and the render draws the same
    /// random numbers, so the session generator stays in step. A `fill()`
    /// inside a module call argument is copied, because the module function
    /// needs its bytes.
    ///
    /// On error the bytes and parts already appended are unspecified.
    pub fn render_parts<R: RngCore>(
        &self,
        ctx: &mut RenderCtx<'_, R>,
        out: &mut Vec<u8>,
        parts: &mut Vec<Part>,
        min_ref: usize,
    ) -> Result<(), TemplateError> {
        let mut mark = out.len();
        for seg in &self.segs {
            match seg {
                Seg::Lit(b) => out.extend_from_slice(b),
                Seg::Expr(Expr::Fill(n)) => {
                    let n = eval_int(n, ctx)?;
                    let n = usize::try_from(n).map_err(|_| TemplateError::NegativeFill(n))?;
                    let filler = ctx.filler;
                    if n < min_ref {
                        filler.fill(out, n, ctx.rng);
                        continue;
                    }
                    if out.len() > mark {
                        parts.push(Part::Out {
                            start: mark,
                            end: out.len(),
                        });
                    }
                    filler.spans(n, ctx.rng, |start, end| {
                        parts.push(Part::Filler { start, end });
                    });
                    mark = out.len();
                }
                Seg::Expr(e) => render_expr(e, ctx, out)?,
            }
        }
        if out.len() > mark {
            parts.push(Part::Out {
                start: mark,
                end: out.len(),
            });
        }
        Ok(())
    }

    /// Renders the template into a new vector.
    pub fn render_to_vec<R: RngCore>(
        &self,
        ctx: &mut RenderCtx<'_, R>,
    ) -> Result<Vec<u8>, TemplateError> {
        let mut out = Vec::new();
        self.render_into(ctx, &mut out)?;
        Ok(out)
    }

    /// Returns the variable of a template that holds one variable and white
    /// space only.
    fn sole_variable(&self) -> Option<&Expr> {
        let mut found = None;
        for seg in &self.segs {
            match seg {
                Seg::Lit(b) if b.iter().all(u8::is_ascii_whitespace) => {}
                Seg::Expr(e @ Expr::Var(_)) if found.is_none() => found = Some(e),
                _ => return None,
            }
        }
        found
    }

    /// Renders the template and parses the result as an integer.
    pub fn render_int<R: RngCore>(&self, ctx: &mut RenderCtx<'_, R>) -> Result<i64, TemplateError> {
        let bytes = self.render_to_vec(ctx)?;
        let text = String::from_utf8_lossy(&bytes);
        let text = text.trim();
        if let Ok(n) = text.parse::<i64>() {
            return Ok(n);
        }
        // A variable alone may hold a float form of an integer, such as `2.`.
        self.sole_variable()
            .and_then(|var| eval_int(var, ctx).ok())
            .ok_or_else(|| TemplateError::NotInteger(text.to_string()))
    }
}

/// Renders a top level expression straight into `out`.
fn render_expr<R: RngCore>(
    e: &Expr,
    ctx: &mut RenderCtx<'_, R>,
    out: &mut Vec<u8>,
) -> Result<(), TemplateError> {
    match e {
        Expr::SessionId => Val::Text(Cow::Owned(ctx.session_id.to_string())).write_to(out),
        Expr::Fill(n) => fill(n, ctx, out)?,
        Expr::Call(c) => call_module(c, ctx, out)?,
        other => eval(other, ctx)?.write_to(out),
    }
    Ok(())
}

fn fill<R: RngCore>(
    n: &Expr,
    ctx: &mut RenderCtx<'_, R>,
    out: &mut Vec<u8>,
) -> Result<(), TemplateError> {
    let n = eval_int(n, ctx)?;
    let n = usize::try_from(n).map_err(|_| TemplateError::NegativeFill(n))?;
    let filler = ctx.filler;
    filler.fill(out, n, ctx.rng);
    Ok(())
}

/// Evaluates an argument expression.
fn eval<'v, 'a: 'v, R: RngCore>(
    e: &'v Expr,
    ctx: &mut RenderCtx<'a, R>,
) -> Result<Val<'v>, TemplateError> {
    Ok(match e {
        Expr::Const(c) => c.val(),
        Expr::Var(name) => Val::from_value(ctx.lookup(name)?),
        Expr::SessionId => Val::Int(
            i64::try_from(ctx.session_id)
                .map_err(|_| TemplateError::NotInteger("session.id".into()))?,
        ),
        Expr::SessionFlow => Val::Text(Cow::Borrowed(ctx.flow)),
        Expr::ServerIp => match ctx.overlay.get(SERVER_IP) {
            Some(v) => Val::from_value(v),
            None => return Err(TemplateError::NoServerAddress),
        },
        Expr::Last => Val::Bytes(Cow::Borrowed(ctx.last)),
        Expr::Fill(n) => {
            let mut buf = Vec::new();
            fill(n, ctx, &mut buf)?;
            // The filler alphabet is ASCII, so the conversion never fails.
            Val::Text(Cow::Owned(String::from_utf8(buf).unwrap_or_default()))
        }
        Expr::Hex(s) => {
            let v = eval(s, ctx)?;
            match v {
                Val::Text(s) => Val::Bytes(Cow::Owned(decode_hex(&s)?)),
                other => {
                    return Err(TemplateError::ArgumentType {
                        function: "hex".into(),
                        param: "s".into(),
                        expected: ValueType::Text,
                        got: other.arg().value_type(),
                    })
                }
            }
        }
        Expr::RandInt(a, b) => {
            let (lo, hi) = (eval_int(a, ctx)?, eval_int(b, ctx)?);
            if lo > hi {
                return Err(TemplateError::EmptyRange { lo, hi });
            }
            Val::Int(ctx.rng.gen_range(lo..=hi))
        }
        Expr::IntBytes(value, width, order) => {
            let value = eval_int(value, ctx)?;
            let width = eval_int(width, ctx)?;
            let order = eval_text(order, "int_bytes", "endianness", ctx)?;
            Val::Bytes(Cow::Owned(int_bytes(value, width, &order)?))
        }
        Expr::Pick(list) => {
            let list = eval_text(list, "pick", "list", ctx)?;
            Val::Text(Cow::Owned(pick(&list, ctx.rng)?))
        }
        Expr::Now(format) => {
            let format = eval_text(format, "now", "format", ctx)?;
            now(&format, ctx.clock)?
        }
        Expr::Profile(name) => return Err(TemplateError::UndefinedProfile(name.clone())),
        Expr::Number(e, ty) => number(eval(e, ctx)?, *ty),
        Expr::Dist(d, args) => Val::Int(draw_dist(*d, args, ctx)?),
        Expr::Call(c) => {
            let mut buf = Vec::new();
            call_module(c, ctx, &mut buf)?;
            Val::Bytes(Cow::Owned(buf))
        }
    })
}

/// Reads text as the number that an `int` or `float` parameter asks for, and
/// leaves any other value for the module to judge.
fn number(value: Val<'_>, ty: ValueType) -> Val<'_> {
    let Val::Text(text) = &value else {
        return value;
    };
    if let Ok(i) = text.parse::<i64>() {
        return Val::Int(i);
    }
    match text.parse::<f64>() {
        Ok(f) if ty == ValueType::Float => Val::Float(f),
        _ => value,
    }
}

/// Evaluates a text argument of a core function.
fn eval_text<R: RngCore>(
    e: &Expr,
    function: &str,
    param: &str,
    ctx: &mut RenderCtx<'_, R>,
) -> Result<String, TemplateError> {
    match eval(e, ctx)? {
        Val::Text(s) => Ok(s.into_owned()),
        other => Err(TemplateError::ArgumentType {
            function: function.into(),
            param: param.into(),
            expected: ValueType::Text,
            got: other.arg().value_type(),
        }),
    }
}

/// The name under which a session keeps the address of its server in its
/// overlay. No variable can have it, because an identifier holds no dot.
pub const SERVER_IP: &str = "session.server_ip";

/// One entry of the list of `pick()`: one name, or the names of one range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names {
    before: String,
    after: String,
    /// The first number of the range and the width that pads each number.
    first: Option<(u64, usize)>,
    count: u64,
}

impl Names {
    fn one(name: impl Into<String>) -> Self {
        Self {
            before: name.into(),
            after: String::new(),
            first: None,
            count: 1,
        }
    }

    /// Returns how many names the entry stands for, at least one.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Returns name `i`, which counts from zero.
    pub fn at(&self, i: u64) -> String {
        match self.first {
            Some((a, width)) => format!("{}{:0width$}{}", self.before, a + i, self.after),
            None => self.before.clone(),
        }
    }

    /// Returns the text before and after the number of a range, and `None`
    /// for one name.
    pub fn around(&self) -> Option<(&str, &str)> {
        self.first?;
        Some((&self.before, &self.after))
    }

    fn wrapped(mut self, before: &str, after: &str) -> Self {
        self.before.insert_str(0, before);
        let end = if self.first.is_some() {
            &mut self.after
        } else {
            &mut self.before
        };
        end.push_str(after);
        self
    }
}

/// Reads the list of `pick()`: entries with commas between them, each with at
/// most one range `[a-b]`, which stands for the numbers from `a` to `b`.
fn names(list: &str) -> Result<Vec<Names>, TemplateError> {
    let bad = || TemplateError::PickList(list.to_owned());
    let number = |s: &str| -> Option<u64> {
        let plain = (1..=9).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
        plain.then(|| s.parse().ok()).flatten()
    };
    list.split(',')
        .map(|entry| {
            let entry = entry.trim();
            let Some((before, rest)) = entry.split_once('[') else {
                let plain = !entry.is_empty() && !entry.contains(']');
                return plain.then(|| Names::one(entry)).ok_or_else(bad);
            };
            let (range, after) = rest.split_once(']').ok_or_else(bad)?;
            let (a, b) = range.split_once('-').ok_or_else(bad)?;
            let width = a.len();
            let (a, b) = (number(a).ok_or_else(bad)?, number(b).ok_or_else(bad)?);
            if a > b || after.contains(['[', ']']) {
                return Err(bad());
            }
            Ok(Names {
                before: before.to_owned(),
                after: after.to_owned(),
                first: Some((a, width)),
                count: b - a + 1,
            })
        })
        .collect()
}

/// Draws one name of `list`, each with the same chance. A list of one name
/// draws nothing from the generator, so it leaves the other values of the
/// session as they are.
fn pick(list: &str, rng: &mut dyn RngCore) -> Result<String, TemplateError> {
    let names = names(list)?;
    let total: u64 = names.iter().map(|n| n.count).sum();
    let mut i = if total > 1 {
        rng.gen_range(0..total)
    } else {
        0
    };
    for name in &names {
        if i < name.count {
            return Ok(name.at(i));
        }
        i -= name.count;
    }
    Err(TemplateError::PickList(list.to_owned()))
}

/// The static type of `now(format)`, which a literal format fixes.
fn now_type(format: &Expr) -> ValueType {
    match format {
        Expr::Const(Const::Text(f)) if f == "http_date" => ValueType::Text,
        Expr::Const(Const::Text(f)) if f == "epoch_s" || f == "epoch_ms" => ValueType::Int,
        _ => ValueType::Any,
    }
}

/// Writes `value` as exactly `width` bytes, for `int_bytes()`.
///
/// The value must be unsigned and fit the width. The function never
/// truncates, wraps, or encodes a negative value.
pub fn int_bytes(value: i64, width: i64, endianness: &str) -> Result<Vec<u8>, TemplateError> {
    let w = usize::try_from(width)
        .ok()
        .filter(|w| (1..=8).contains(w))
        .ok_or(TemplateError::IntBytesWidth(width))?;
    let big = match endianness {
        "big" => true,
        "little" => false,
        other => return Err(TemplateError::IntBytesEndianness(other.to_string())),
    };
    let range = || TemplateError::IntBytesRange { value, width };
    let v = u64::try_from(value).map_err(|_| range())?;
    // A width of 8 holds every non negative `i64`.
    if w < 8 && v >> (8 * w) != 0 {
        return Err(range());
    }
    Ok(if big {
        v.to_be_bytes()[8 - w..].to_vec()
    } else {
        v.to_le_bytes()[..w].to_vec()
    })
}

/// Folds `int_bytes()` for constant arguments, and returns `None` when the
/// arguments are not valid constants of the right type.
fn fold_int_bytes(value: &Const, width: &Const, order: &Const) -> Option<Vec<u8>> {
    match (value, width, order) {
        (Const::Int(v), Const::Int(w), Const::Text(o)) => int_bytes(*v, *w, o).ok(),
        _ => None,
    }
}

/// Reads the clock for `now()` and renders `format`.
fn now(format: &str, clock: &dyn Clock) -> Result<Val<'static>, TemplateError> {
    if !matches!(format, "http_date" | "epoch_s" | "epoch_ms") {
        return Err(TemplateError::NowFormat(format.to_string()));
    }
    let ms = clock.now_ms();
    Ok(match format {
        "epoch_s" => Val::Int(ms / 1000),
        "epoch_ms" => Val::Int(ms),
        _ => Val::Text(Cow::Owned(
            clock::http_date(ms).ok_or(TemplateError::NowRange(ms))?,
        )),
    })
}

/// Evaluates the arguments of a `dist` call in order, checks their ranges,
/// and draws from the session generator.
fn draw_dist<R: RngCore>(
    d: Dist,
    args: &[Expr],
    ctx: &mut RenderCtx<'_, R>,
) -> Result<i64, TemplateError> {
    let mut nums = Vec::with_capacity(args.len());
    let mut cap = DEFAULT_CAP;
    for (e, param) in args.iter().zip(d.params()) {
        if param.name == "cap" {
            cap = eval_int(e, ctx)?;
            d.check_param("cap", cap as f64)?;
        } else {
            let v = eval_float(e, ctx)?;
            d.check_param(param.name, v)?;
            nums.push(v);
        }
    }
    d.draw(&nums, cap, &mut *ctx.rng)
}

fn eval_float<R: RngCore>(e: &Expr, ctx: &mut RenderCtx<'_, R>) -> Result<f64, TemplateError> {
    let v = eval(e, ctx)?;
    match v {
        // Integers below 2^53 convert exactly, and larger ones only lose
        // precision, which a distribution parameter tolerates.
        Val::Int(i) => Some(i as f64),
        Val::Float(f) => Some(f),
        Val::Text(s) => s.trim().parse().ok(),
        Val::Bool(_) | Val::Bytes(_) => None,
    }
    .ok_or_else(|| TemplateError::NotNumber(e.label()))
}

fn eval_int<R: RngCore>(e: &Expr, ctx: &mut RenderCtx<'_, R>) -> Result<i64, TemplateError> {
    let v = eval(e, ctx)?;
    match v {
        Val::Int(i) => Some(i),
        Val::Text(s) => text_as_i64(&s),
        Val::Float(f) => float_as_i64(f),
        Val::Bool(_) | Val::Bytes(_) => None,
    }
    .ok_or_else(|| TemplateError::NotInteger(e.label()))
}

/// Evaluates the arguments of a module call in call order and dispatches it.
fn call_module<R: RngCore>(
    c: &ModuleCall,
    ctx: &mut RenderCtx<'_, R>,
    out: &mut Vec<u8>,
) -> Result<(), TemplateError> {
    let mut pos_vals = Vec::with_capacity(c.positional.len());
    for e in &c.positional {
        pos_vals.push(eval(e, ctx)?);
    }
    let mut named_vals = Vec::with_capacity(c.named.len());
    for (k, e) in &c.named {
        named_vals.push((k.as_str(), eval(e, ctx)?));
    }
    let positional: Vec<ArgValue<'_>> = pos_vals.iter().map(Val::arg).collect();
    let named: Vec<NamedArg<'_>> = named_vals
        .iter()
        .map(|(name, v)| NamedArg {
            name,
            value: v.arg(),
        })
        .collect();
    let call = FnCall {
        module: &c.module,
        function: &c.function,
        args: CallArgs {
            positional: &positional,
            named: &named,
        },
    };
    ctx.functions
        .render(&call, &mut *ctx.rng, out)
        .map_err(|e| TemplateError::Function {
            module: c.module.clone(),
            function: c.function.clone(),
            kind: e.kind,
            message: e.message,
        })
}

/// Decodes a hexadecimal string and ignores white space between digits.
pub fn decode_hex(s: &str) -> Result<Vec<u8>, TemplateError> {
    let digits: Vec<u8> = s
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| {
            c.to_digit(16)
                .and_then(|d| u8::try_from(d).ok())
                .ok_or_else(|| TemplateError::Hex(format!("'{c}' is not a hex digit")))
        })
        .collect::<Result<_, _>>()?;
    if !digits.len().is_multiple_of(2) {
        return Err(TemplateError::Hex("odd number of digits".into()));
    }
    let (pairs, _) = digits.as_chunks::<2>();
    Ok(pairs.iter().map(|[hi, lo]| (hi << 4) | lo).collect())
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_core;
#[cfg(test)]
mod tests_dist;

#[cfg(test)]
mod pick_tests {
    use super::*;

    fn picks(list: &str, seed: u64, n: usize) -> Vec<String> {
        let mut rng = <rand_pcg::Pcg64Mcg as rand::SeedableRng>::seed_from_u64(seed);
        (0..n).map(|_| pick(list, &mut rng).unwrap()).collect()
    }

    #[test]
    fn pick_draws_every_name_with_the_same_chance() {
        let list = " a.test ,www[08-11].b.test,c[7-7]";
        let all: std::collections::BTreeSet<String> = picks(list, 1, 400).into_iter().collect();
        let want = [
            "a.test",
            "c7",
            "www08.b.test",
            "www09.b.test",
            "www10.b.test",
            "www11.b.test",
        ];
        assert!(all.iter().eq(want), "{all:?}");
        let n = picks("a,b[1-3]", 2, 40_000)
            .iter()
            .filter(|s| *s == "a")
            .count();
        assert!((9_500..10_500).contains(&n), "{n}");
        assert_eq!(picks(list, 5, 20), picks(list, 5, 20));
    }

    #[test]
    fn pick_of_one_name_draws_nothing() {
        let mut rng = <rand_pcg::Pcg64Mcg as rand::SeedableRng>::seed_from_u64(3);
        let mut same = rng.clone();
        assert_eq!(pick("only.test", &mut rng).unwrap(), "only.test");
        assert_eq!(pick("n[4-4]", &mut rng).unwrap(), "n4");
        assert_eq!(rng.next_u64(), same.next_u64());
    }

    #[test]
    fn pick_refuses_a_broken_list() {
        for list in [
            "",
            "a,",
            "a,,b",
            "a[1-]",
            "a[2-1]",
            "a[1-2",
            "a]",
            "a[1-2][3-4]",
            "a[x-y]",
            "a[+1-2]",
            "a[1-1234567890]",
        ] {
            assert!(names(list).is_err(), "{list:?}");
            let src = format!("{{{{ pick('{list}') }}}}");
            assert!(Template::compile(&src).is_err(), "{src}");
            // A parameter of the test sets the same list.
            let t = Template::compile("{{ pick(vars.l) }}").unwrap();
            let vars = [("l".to_owned(), Value::Str(list.to_owned()))].into();
            assert!(t.fold_vars(&vars).is_err(), "{list:?}");
        }
    }
}
