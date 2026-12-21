use parsall::{parsers, prelude::*};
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
    Hex "hex digit" -> char { char_filter(|c| c.is_digit(16)) }
    HexCode "hex code" -> char, ParseIntError {
        @c=(Hex, Hex, Hex, Hex).slice() => {
            let num = u32::from_str_radix(c, 16)?;
            Ok(char::from_u32(num).unwrap_or(char::REPLACEMENT_CHARACTER))
        }
    }

    EscapeSeq -> char {
        '\\', pmatch! {
            'r' => '\r';
            'n' => '\n';
            't' => '\t';
            'u', @c=HexCode => c;
            @c=.. => c;
        }
    }

    StrChars -> &'source str {
        (['"', '\\'].not(), ..).rep_opt().slice()
    }

    Str "string" -> String { '"', StrChars.delim_by_opt(EscapeSeq).join(), '"' }

    Null -> JSONValue { "null" => JSONValue::Null }

    Digits { ('0'..='9').rep() }

    Int "int" -> JSONValue, ParseIntError {
        @s=("-".opt(), Sep, Digits).slice() => Ok(JSONValue::Int(s.parse()?))
    }

    Float "float" -> JSONValue, ParseFloatError {
        @s=("-".opt(), Digits, ".", Digits).slice() => Ok(JSONValue::Float(s.parse()?))
    }

    Bool "boolean" -> JSONValue {
        "true" => JSONValue::Bool(true);
        "false" => JSONValue::Bool(false);
    }

    Comma { ",".pad() }

    List "list" -> JSONValue {
        @l=Value.delim_by_opt(Comma).collect().pad().wrapped("[", "]") => JSONValue::List(l)
    }

    MapEntry -> (String, JSONValue) { Str, ":".pad(), Value }
    Map -> JSONValue {
        @m=MapEntry.delim_by_opt(Comma).collect().pad().wrapped("{", "}") => JSONValue::Map(m)
    }

    pub Value -> JSONValue { Map; List; Bool; Float; Int; Null; Str.map(JSONValue::String) }
}

fn main() {
    let input = "[1.]";
    let mut errs = ErrorStack::new();
    let v = Value.parse(input.into(), &mut errs, &mut ());
    for i in 0..errs.current_state() {
        println!("{:?}", errs.get(i));
    }
    println!("{v:?}");
}
