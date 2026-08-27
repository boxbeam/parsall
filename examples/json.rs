use parsall::prelude::*;
use std::collections::HashMap;

#[derive(Debug, PartialEq)]
pub enum JSONValue {
    String(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Null,
    List(Vec<JSONValue>),
    Map(HashMap<String, JSONValue>),
}

parsers! {
    StrChars((['"', '\\'].not(), ..).rep().opt().slice()) -> &'a str;

    Hex(|c: char| c.is_digit(16)) -> char;
    EscapeSeq('\\', pmatch! {
        'r' => '\r',
        'n' => '\n',
        't' => '\t',
        'u', @c=(Hex, Hex, Hex, Hex)
            .slice()
            .try_map(|s| u32::from_str_radix(s, 16))
            .map(|u| char::from_u32(u).unwrap_or(char::REPLACEMENT_CHARACTER)) => c,
        @c=.. => c,
    }) -> char;

    Str('"', StrChars.delim_by(EscapeSeq).opt().join(), '"') -> String;

    Null("null") -> JSONValue { JSONValue::Null };

    Digits(('0'..='9').rep());

    Int(("-".opt(), Digits).slice().try_map(str::parse).map(JSONValue::Int)) -> JSONValue;
    Float(("-".opt(), Digits, ".", Digits).slice().try_map(str::parse).map(JSONValue::Float)) -> JSONValue;

    Bool(pmatch!{
        "true" => JSONValue::Bool(true),
        "false" => JSONValue::Bool(false),
    }) -> JSONValue;

    List(Value.delim_by(",".pad(sep)).opt().collect().pad(sep).wrapped("[", "]").map(JSONValue::List)) -> JSONValue;

    MapEntry((Str, ":".pad(sep), Value)) -> (String, JSONValue), JSONError;
    Map(MapEntry.delim_by(",".pad(sep)).opt().collect().pad(sep).wrapped("{", "}").map(JSONValue::Map)) -> JSONValue;

    pub Value(plookahead! { <JSONValue>
        '[' => List,
        '{' => Map,
        't' | 'f' => Bool,
        '-' | '0'..='9' => Float.or(Int),
        'n' => Null,
        '"' => Str.map(JSONValue::String),
    }) -> JSONValue;
}

fn main() {
    Parser::repl(Value)
}
