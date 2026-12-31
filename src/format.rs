use crate::{Parser, Sep};

/// Defines the whitespace parser for a given format.
pub trait Whitespace: Format {
    type Whitespace: for<'a> Parser<'a, Self> + Default;
}

impl Whitespace for Text {
    type Whitespace = Sep;
}

/// Defines the input and context type for a parser format.
pub trait Format: Sized {
    /// The raw input type, generally `str` or `[u8]`.
    type Input: ?Sized;
    /// The context type for the parser. `()` represents a context-free grammar,
    /// while any other type allows you to provide additional context that can change
    /// throughout the parsing process, enabling patterns such as indentation-based languages.
    type Context;
}

/// The default format for parsers which do not have a format specified.
/// Context-free over UTF-8 strings, where whitespace is defined by [char::is_whitespace].
pub struct Text;

impl Format for Text {
    type Input = str;
    type Context = ();
}

/// Trait for basic slice operations for string and byte input types. Certain combinators require this trait to
/// be implemented for the input type.
pub trait Slice {
    /// The token type for an input.
    type Token: 'static;

    /// Returns the length of a given token.
    fn len(t: &Self::Token) -> usize;
    /// Retrieves the token at the beginning of the slice.
    fn next(&self) -> Option<Self::Token>;
    /// Creates a new slice starting at the given offset.
    fn slice_from(&self, start: usize) -> &Self;
    /// Creates a new slice ending at the given offset.
    fn slice_to(&self, end: usize) -> &Self;
}

impl Slice for str {
    type Token = char;

    fn len(t: &char) -> usize {
        t.len_utf8()
    }

    fn slice_from(&self, start: usize) -> &Self {
        &self[start.min(self.len())..]
    }

    fn slice_to(&self, end: usize) -> &Self {
        &self[..end.min(self.len())]
    }

    fn next(&self) -> Option<Self::Token> {
        self.chars().next()
    }
}

impl Slice for [u8] {
    type Token = u8;

    fn len(_: &u8) -> usize {
        1
    }

    fn slice_from(&self, start: usize) -> &Self {
        &self[start.min(self.len())..]
    }

    fn slice_to(&self, end: usize) -> &Self {
        &self[..end.min(self.len())]
    }

    fn next(&self) -> Option<Self::Token> {
        self.iter().copied().next()
    }
}
