use std::io::Write;

use crate::{
    error::{ErrorLocation, ParseError},
    parser_prims::Sep,
    parser_trait::Parser,
    pretty::{ErrorInspector, MergeExpected, PrettyBuffer, PrettyOptions},
};

pub mod error;
pub mod macros;
pub mod output;
pub mod parser_prims;
pub mod parser_trait;
pub mod pretty;
pub mod repeating;
pub mod tuple;

pub mod prelude {
    pub use crate::{
        MatchResult, ParserResult, error::*, macros::*, output::*, parser_prims::*,
        parser_trait::*, repl,
    };
}

pub type ParserResult<T> = Option<(usize, T)>;
pub type MatchResult<T, E> = Result<T, Option<ErrorLocation<E>>>;

#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub src: &'a str,
    pub cur: usize,
}

impl<'a> Input<'a> {
    pub fn slice(&'a self) -> &'a str {
        &self.src[self.cur..]
    }
}

impl<'a> From<&'a str> for Input<'a> {
    fn from(value: &'a str) -> Self {
        Input { src: value, cur: 0 }
    }
}

impl<'a> Input<'a> {
    #[must_use]
    pub fn skip(&self, len: usize) -> Self {
        Input {
            cur: self.cur + len,
            ..*self
        }
    }
}

pub trait Format: Sized {
    type Input: ?Sized;
    type Context: Clone;
    type Whitespace: for<'a> Parser<'a, Self> + Default;
}

pub struct Text;

impl Format for Text {
    type Input = str;
    type Context = ();
    type Whitespace = Sep;
}

pub fn repl<O, C, P>(mut p: P) -> !
where
    P: Sized + for<'a> Parser<'a, C, Output = O>,
    C: Format,
    O: std::fmt::Debug,
    C: Format,
    C::Context: Default,
{
    print!("> ");
    std::io::stdout().flush().unwrap();
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let result = p.try_match_full(&line);
        match result {
            Ok(v) => println!("{v:?}"),
            Err(mut errs) => {
                MergeExpected.inspect(&mut errs);
                let options = PrettyOptions::default();
                for (err, loc) in errs {
                    let mut pretty = PrettyBuffer::default();
                    pretty.push(&line);
                    pretty.highlight(loc, options.error_format);
                    pretty.push(&err);
                    pretty.format_span(0..err.len(), options.error_format);
                    println!("\n{}", pretty.build());
                }
            }
        }

        print!("\n> ");
        std::io::stdout().flush().unwrap();
    }
    std::process::exit(0);
}
