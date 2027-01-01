// SPDX-License-Identifier: GPL-3.0-only
//! The template function catalog of the `telnet` module.
//!
//! The entries mirror the `functions` list of `modules/telnet/manifest.yaml`
//! name for name, parameter for parameter, in the same order and with the same
//! types and defaults, as the contract section "Template function catalog"
//! requires.

use fps_flow::ValueType;

/// The default of an optional parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DefaultValue {
    /// A text default.
    Text(&'static str),
    /// An integer default.
    Int(i64),
}

/// One parameter of a template function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamSpec {
    /// Parameter name.
    pub name: &'static str,
    /// Declared type.
    pub ty: ValueType,
    /// The default, or `None` for a required parameter.
    pub default: Option<DefaultValue>,
}

/// One template function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FunctionSpec {
    /// Function name without the module prefix.
    pub name: &'static str,
    /// Parameters in positional order.
    pub params: &'static [ParamSpec],
}

const fn req(name: &'static str, ty: ValueType) -> ParamSpec {
    ParamSpec {
        name,
        ty,
        default: None,
    }
}

const fn opt(name: &'static str, ty: ValueType, default: DefaultValue) -> ParamSpec {
    ParamSpec {
        name,
        ty,
        default: Some(default),
    }
}

/// `telnet.credential`, a synthetic user name or password of an exact length.
pub const CREDENTIAL: FunctionSpec = FunctionSpec {
    name: "credential",
    params: &[
        req("field", ValueType::Text),
        req("length", ValueType::Int),
        opt("seed", ValueType::Int, DefaultValue::Int(-1)),
    ],
};

/// `telnet.host`, the name of the system that the server plays.
pub const HOST: FunctionSpec = FunctionSpec {
    name: "host",
    params: &[req("system", ValueType::Text)],
};

/// `telnet.item`, one number of a comma separated list.
pub const ITEM: FunctionSpec = FunctionSpec {
    name: "item",
    params: &[req("list", ValueType::Text), req("index", ValueType::Int)],
};

/// `telnet.next`, the number after its argument.
pub const NEXT: FunctionSpec = FunctionSpec {
    name: "next",
    params: &[req("value", ValueType::Int)],
};

/// `telnet.length`, the number of bytes of its argument.
pub const LENGTH: FunctionSpec = FunctionSpec {
    name: "length",
    params: &[req("data", ValueType::Bytes)],
};

/// `telnet.key`, one byte of a line, as one keystroke.
pub const KEY: FunctionSpec = FunctionSpec {
    name: "key",
    params: &[req("line", ValueType::Bytes), req("index", ValueType::Int)],
};

/// `telnet.command`, a shell or router command of an exact length.
pub const COMMAND: FunctionSpec = FunctionSpec {
    name: "command",
    params: &[
        req("system", ValueType::Text),
        req("length", ValueType::Int),
    ],
};

/// `telnet.output`, what the system prints for a command.
pub const OUTPUT: FunctionSpec = FunctionSpec {
    name: "output",
    params: &[
        req("system", ValueType::Text),
        req("command", ValueType::Bytes),
        opt("lines", ValueType::Int, DefaultValue::Int(8)),
    ],
};

/// Every template function of the module, in the order of the manifest.
pub const FUNCTIONS: &[FunctionSpec] =
    &[CREDENTIAL, HOST, ITEM, NEXT, LENGTH, KEY, COMMAND, OUTPUT];
