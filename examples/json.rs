use parsall::{
    format::{Format, Whitespace},
    *,
};
use std::{
    collections::HashMap,
    num::{ParseFloatError, ParseIntError},
};

#[derive(Debug, PartialEq)]
pub enum JSONValue {
    String(String),
    Float(f64),
    Bool(bool),
    Null,
    List(Vec<JSONValue>),
    Map(HashMap<String, JSONValue>),
}

struct JSON;

impl Format for JSON {
    type Input = str;
    type Context = ();
}

impl Whitespace for JSON {
    type Whitespace = Silent<Sep>;
}

parsers! {
    #![format(JSON)]

    Hex -> char { char_filter("hex digit", |c| c.is_digit(16)) }
    HexCode "hex code" -> char, ParseIntError {
        @c=Hex.rep_n(4).slice() => {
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
        (['"', '\\'].peek_not(), ..).label("string contents").rep_opt().slice();
    }

    Str "string" -> String { '"', StrChars.delim_by_opt(EscapeSeq).join(), '"' }

    Null -> JSONValue { "null" => JSONValue::Null }

    Digits { ('0'..='9').label("digit").rep() }

    Float "float" -> JSONValue, ParseFloatError {
        @s=("-".opt(), Digits, (".", Digits).opt()).slice() => Ok(JSONValue::Float(s.parse()?))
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

    pub Value "value" -> JSONValue {
        plookahead! {
            '[' => List;
            '{' => Map;
            't' | 'f' => Bool;
            'n' => Null;
            '-' | '.' | '0'..='9' => Float;
            '"' => Str.map(JSONValue::String);
        }
    }
}

fn main() {
    repl(Value);
}
