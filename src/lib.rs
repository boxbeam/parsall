use std::io::Write;

use crate::format::{Format, Slice};

pub mod chain;
pub mod error;
pub mod format;
pub mod macros;
pub mod parser_prims;
pub mod parser_trait;
#[cfg(feature = "pretty")]
pub mod pretty;
pub mod repeating;
pub mod tuple;

pub use crate::{error::ParseError, parser_prims::*, parser_trait::*};

pub type ParserResult<T> = Option<(usize, T)>;

/// A parsing input.
pub struct Input<'a, T: ?Sized> {
    /// A slice of the entire input.
    pub src: &'a T,
    /// A cursor to the current index in the input. For `str` and `[u8]`, represents a byte index.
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

/// Runs a basic REPL for parsers.
/// Enable `miniline` feature for a more featureful REPL.
pub fn repl<O, C, P>(mut p: P) -> !
where
    P: Sized + for<'a> Parser<'a, C, Output = O>,
    C: Format,
    O: std::fmt::Debug,
    C: Format<Input = str>,
    C::Context: Default,
{
    #[cfg(feature = "miniline")]
    {
        use miniline::{config::Configurer, error::ReadlineError};

        let mut editor = miniline::DefaultEditor::new().expect("Could not construct REPL");
        editor.config_mut().set_auto_add_history(true);
        loop {
            let line = match editor.readline("> ") {
                Ok(l) => l,
                Err(ReadlineError::Interrupted | ReadlineError::Eof) => std::process::exit(0),
                Err(e) => panic!("{e}"),
            };
            let result = p.try_match_full(&line);
            match result {
                Ok(v) => println!("\n{v:?}\n"),
                Err(errs) => println!("\n{}\n", pretty::pretty(errs, &line)),
            }
        }
    }
    #[cfg(not(feature = "miniline"))]
    {
        print!("> ");
        std::io::stdout().flush().unwrap();
        for line in std::io::stdin().lines() {
            let line = line.unwrap();
            let result = p.try_match_full(&line);
            match result {
                Ok(v) => println!("\n{v:?}\n"),
                Err(errs) => println!("\n{}\n", pretty::pretty(errs, &line)),
            }

            print!("\n> ");
            std::io::stdout().flush().unwrap();
        }
        std::process::exit(0);
    }
}
