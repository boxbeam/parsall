use parsall::prelude::*;
use std::{
    collections::HashMap,
    num::{ParseFloatError, ParseIntError},
};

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
    Hex(|c: char| c.is_digit(16)) -> char;
    HexCode(@c=(Hex, Hex, Hex, Hex).slice()) -> char, ParseIntError {
        let num = u32::from_str_radix(c, 16)?;
        Ok(char::from_u32(num).unwrap_or(char::REPLACEMENT_CHARACTER))
    };

    EscapeSeq('\\', pmatch! {
        'r' => '\r',
        'n' => '\n',
        't' => '\t',
        'u', @c=HexCode => c,
        @c=.. => c,
    }) -> char;

    StrChars((['"', '\\'].not(), ..).rep_opt().slice()) -> &'source str;
    Str('"', StrChars.delim_by_opt(EscapeSeq).join(), '"') -> String;

    Null("null") -> JSONValue { JSONValue::Null };

    Digits "digit" (('0'..='9').rep());

    Int(@s=("-".opt(), Digits).slice()) -> JSONValue, ParseIntError {
        Ok(JSONValue::Int(s.parse()?))
    };

    Float "float" (@s=("-".opt(), Digits, ".", Digits).slice()) -> JSONValue, ParseFloatError {
        Ok(JSONValue::Float(s.parse()?))
    };

    Bool(pmatch!{
        "true" => JSONValue::Bool(true),
        "false" => JSONValue::Bool(false),
    }) -> JSONValue;

    Comma(",".pad());
    List "list" (@l=Value.delim_by_opt(Comma).collect().pad().wrapped("[", "]")) -> JSONValue { JSONValue::List(l) };

    MapEntry((Str, ":".pad(), Value)) -> (String, JSONValue);
    Map(@m=MapEntry.delim_by_opt(Comma).collect().pad().wrapped("{", "}")) -> JSONValue { JSONValue::Map(m) };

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
