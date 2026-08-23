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
    StrChar((['"', '\\'].not(), ..).rep());

    EscapeSeq('\\', (..).drop());

    Str('"', EscapeSeq.or(StrChar).rep().opt().slice().map(str::to_string), '"') -> String;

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
    // Parser::repl(Value)
    Value
        .try_match(include_str!("/home/vivian/Downloads/big.json"))
        .unwrap();
}
