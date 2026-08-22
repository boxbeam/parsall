#![allow(unused)]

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

parser_fns! {
    StrChar((['"', '\\'].not(), ..)) -> char;

    EscapeSeq('\\', ..) -> char;

    Str('"', EscapeSeq.or(StrChar).rep(Ignore).slice().map(str::to_string), '"') -> String;

    Null("null") -> JSONValue { JSONValue::Null };

    Digits(('0'..='9').rep(Ignore));

    Int(("-".opt(), Digits).slice().try_map(str::parse).map(JSONValue::Int)) -> JSONValue;
    Float(("-".opt(), Digits, ".", Digits).slice().try_map(str::parse).map(JSONValue::Float)) -> JSONValue;

    Bool(pmatch!{
        "true" => JSONValue::Bool(true),
        "false" => JSONValue::Bool(false),
    }) -> JSONValue;

    List(Value.delim_by(",".pad(sep), ToVec).opt_default().pad(sep).wrapped("[", "]").map(JSONValue::List)) -> JSONValue;

    MapEntry((Str, ":".pad(sep), Value)) -> (String, JSONValue), JSONError;
    Map(MapEntry.delim_by(",".pad(sep), collect()).opt_default().map(JSONValue::Map).pad(sep).wrapped("{", "}")) -> JSONValue;

    pub Value(List.or(Map).or(Bool).or(Float).or(Int).or(Null).or(Str.map(JSONValue::String))) -> JSONValue;
}

fn main() {
    let input = include_str!("/home/vivian/Downloads/big.json");
    Value.try_match(input).unwrap();
}
