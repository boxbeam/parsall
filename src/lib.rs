use std::io::Write;

use crate::pretty::{ErrorInspector, MergeExpected, PrettyBuffer, PrettyOptions};

pub mod error;
pub mod macros;
pub mod output;
pub mod parser_prims;
pub mod parser_trait;
pub mod pretty;
pub mod repeating;
pub mod tuple;

pub use crate::{error::*, output::*, parser_prims::*, parser_trait::*};

pub type ParserResult<T> = Option<(usize, T)>;
pub type MatchResult<T, E> = Result<T, Option<ErrorLocation<E>>>;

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

pub trait Slice {
    fn slice_from(&self, start: usize) -> &Self;
    fn slice_to(&self, end: usize) -> &Self;
}

impl Slice for str {
    fn slice_from(&self, start: usize) -> &Self {
        &self[start.min(self.len())..]
    }

    fn slice_to(&self, end: usize) -> &Self {
        &self[..end.min(self.len())]
    }
}

impl Slice for [u8] {
    fn slice_from(&self, start: usize) -> &Self {
        &self[start.min(self.len())..]
    }

    fn slice_to(&self, end: usize) -> &Self {
        &self[..end.min(self.len())]
    }
}

pub trait Format: Sized {
    type Input: ?Sized;
    type Context;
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
