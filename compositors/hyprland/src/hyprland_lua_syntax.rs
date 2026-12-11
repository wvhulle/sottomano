use std::{fmt, iter};

use full_moon::{
    ShortString,
    ast::{
        Call, Expression, Field, FunctionArgs, FunctionCall, Index, Prefix, Suffix,
        TableConstructor,
        punctuated::{Pair, Punctuated},
        span::ContainedSpan,
    },
    tokenizer::{StringLiteralQuoteType, Token, TokenReference, TokenType},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LuaValue {
    Text(String),
    Number(String),
    True,
    False,
    Table(Vec<LuaField>),
    Call(LuaCall),
}

impl From<&str> for LuaValue {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for LuaValue {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<u64> for LuaValue {
    fn from(number: u64) -> Self {
        Self::Number(number.to_string())
    }
}

impl From<i64> for LuaValue {
    fn from(number: i64) -> Self {
        Self::Number(number.to_string())
    }
}

impl From<bool> for LuaValue {
    fn from(boolean: bool) -> Self {
        if boolean { Self::True } else { Self::False }
    }
}

impl From<LuaCall> for LuaValue {
    fn from(call: LuaCall) -> Self {
        Self::Call(call)
    }
}

impl From<Vec<LuaField>> for LuaValue {
    fn from(fields: Vec<LuaField>) -> Self {
        Self::Table(fields)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LuaField {
    pub(crate) name: &'static str,
    pub(crate) value: LuaValue,
}

impl LuaField {
    pub(crate) fn new(name: &'static str, value: impl Into<LuaValue>) -> Self {
        Self {
            name,
            value: value.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LuaCall {
    pub(crate) function_path: Vec<&'static str>,
    pub(crate) arguments: Vec<LuaValue>,
}

impl LuaCall {
    pub(crate) fn new(
        function_path: impl IntoIterator<Item = &'static str>,
        arguments: impl IntoIterator<Item = LuaValue>,
    ) -> Self {
        Self {
            function_path: function_path.into_iter().collect(),
            arguments: arguments.into_iter().collect(),
        }
    }
}

impl fmt::Display for LuaCall {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", FunctionCall::from(self))
    }
}

impl From<&LuaCall> for FunctionCall {
    fn from(call: &LuaCall) -> Self {
        let (function_name, member_names) = call
            .function_path
            .split_first()
            .expect("a Lua call names at least one function");
        let member_lookups = member_names.iter().map(|member_name| {
            Suffix::Index(Index::Dot {
                dot: fixed_symbol("."),
                name: identifier(member_name),
            })
        });
        let argument_list =
            Suffix::Call(Call::AnonymousCall(Box::new(FunctionArgs::Parentheses {
                parentheses: ContainedSpan::new(fixed_symbol("("), fixed_symbol(")")),
                arguments: comma_separated(call.arguments.iter().map(Expression::from)),
            })));
        FunctionCall::new(Prefix::Name(identifier(function_name)))
            .with_suffixes(member_lookups.chain([argument_list]).collect())
    }
}

impl From<&LuaValue> for Expression {
    fn from(value: &LuaValue) -> Self {
        match value {
            LuaValue::Text(text) => Expression::String(plain_token(TokenType::StringLiteral {
                literal: ShortString::new(escaped_lua_text(text)),
                multi_line_depth: 0,
                quote_type: StringLiteralQuoteType::Double,
            })),
            LuaValue::Number(number_text) => Expression::Number(plain_token(TokenType::Number {
                text: ShortString::new(number_text),
            })),
            LuaValue::True => Expression::Symbol(fixed_symbol("true")),
            LuaValue::False => Expression::Symbol(fixed_symbol("false")),
            LuaValue::Table(fields) => {
                Expression::TableConstructor(Box::new(TableConstructor::new().with_fields(
                    comma_separated(fields.iter().map(|field| Field::NameKey {
                        key: identifier(field.name),
                        equal: fixed_symbol(" = "),
                        value: Box::new(Expression::from(&field.value)),
                    })),
                )))
            }
            LuaValue::Call(call) => Expression::FunctionCall(FunctionCall::from(call)),
        }
    }
}

fn comma_separated<Node>(nodes: impl IntoIterator<Item = Node>) -> Punctuated<Node> {
    let mut remaining_nodes = nodes.into_iter().peekable();
    iter::from_fn(|| {
        let node = remaining_nodes.next()?;
        let separator = remaining_nodes.peek().map(|_| fixed_symbol(", "));
        Some(Pair::new(node, separator))
    })
    .collect()
}

fn fixed_symbol(symbol_with_whitespace: &str) -> TokenReference {
    TokenReference::symbol(symbol_with_whitespace)
        .expect("a fixed Lua symbol surrounded only by whitespace")
}

fn identifier(name: &str) -> TokenReference {
    plain_token(TokenType::Identifier {
        identifier: ShortString::new(name),
    })
}

fn plain_token(token_type: TokenType) -> TokenReference {
    TokenReference::new(Vec::new(), Token::new(token_type), Vec::new())
}

fn escaped_lua_text(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            '\\' => "\\\\".to_owned(),
            '"' => "\\\"".to_owned(),
            '\n' => "\\n".to_owned(),
            control if control.is_control() => format!("\\u{{{:x}}}", u32::from(control)),
            printable => printable.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{LuaCall, LuaField, LuaValue};

    #[test]
    fn a_dispatcher_call_renders_a_nested_table_with_escaped_text() {
        let call = LuaCall::new(
            ["hl", "dsp", "window", "tag"],
            [LuaValue::from(vec![
                LuaField::new("tag", "+say \"hi\"\\now"),
                LuaField::new("window", "address:0x2a"),
                LuaField::new("follow", true),
            ])],
        );
        assert_eq!(
            call.to_string(),
            "hl.dsp.window.tag({ tag = \"+say \\\"hi\\\"\\\\now\", window = \"address:0x2a\", \
             follow = true })"
        );
    }
}
