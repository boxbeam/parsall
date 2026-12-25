use std::io::Write;

use crate::{
    format::{Format, Slice},
    pretty::{ColorChar, PrettyBuffer, PrettyOptions},
};

pub mod chain;
pub mod error;
pub mod format;
pub mod macros;
pub mod parser_prims;
pub mod parser_trait;
pub mod pretty;
pub mod repeating;
pub mod tuple;

pub use crate::{error::ParseError, parser_prims::*, parser_trait::*};

pub type ParserResult<T> = Option<(usize, T)>;

pub struct Input<'a, T: ?Sized> {
    pub src: &'a T,
    pub cur: usize,
}

impl<'a, T: ?Sized> Clone for Input<'a, T> {
    fn clone(&self) -> Self {
        Self {
            src: self.src,
            cur: self.cur,
        }
    }
}
impl<'a, T: ?Sized> Copy for Input<'a, T> {}

impl<'a, T> Input<'a, T>
where
    &'a T: AsRef<[u8]>,
    T: ?Sized,
{
    pub fn bytes(&'a self) -> &'a [u8] {
        let src = self.src.as_ref();
        &src[self.cur.min(src.len())..]
    }
}

impl<'a, T> Input<'a, T>
where
    T: ?Sized + Slice,
{
    pub fn slice(&'a self) -> &'a T {
        self.src.slice_from(self.cur)
    }
}

impl<'a> From<&'a str> for Input<'a, str> {
    fn from(value: &'a str) -> Self {
        Input { src: value, cur: 0 }
    }
}

impl<'a, T> Input<'a, T>
where
    T: ?Sized,
{
    #[must_use]
    pub fn skip(&self, len: usize) -> Self {
        Input {
            cur: self.cur + len,
            ..*self
        }
    }
}

pub fn repl<O, C, P>(mut p: P) -> !
where
    P: Sized + for<'a> Parser<'a, C, Output = O>,
    C: Format,
    O: std::fmt::Debug,
    C: Format<Input = str>,
    C::Context: Default,
{
    print!("> ");
    std::io::stdout().flush().unwrap();
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let result = p.try_match_full(&line);
        match result {
            Ok(v) => println!("{v:?}"),
            Err(errs) => {
                println!();
                let errs = pretty::pretty(errs, &line);
                for err in errs.errors {
                    let mut buffer = PrettyBuffer::default();
                    let options = PrettyOptions::default();
                    err.snippet.display(&mut buffer, &options);
                    buffer.push(&err.error, false);
                    buffer.format_span(0..err.error.len(), options.error_format);
                    buffer.divider = ColorChar {
                        format: Some(options.line_number_format),
                        c: '|',
                    };
                    println!("{}", buffer.build());
                }
            }
        }

        print!("\n> ");
        std::io::stdout().flush().unwrap();
    }
    std::process::exit(0);
}
