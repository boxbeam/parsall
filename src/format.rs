use crate::{Parser, Sep};

pub trait Whitespace: Format {
    type Whitespace: for<'a> Parser<'a, Self> + Default;
}

impl Whitespace for Text {
    type Whitespace = Sep;
}

pub trait Format: Sized {
    type Input: ?Sized;
    type Context;
}

pub struct Text;

impl Format for Text {
    type Input = str;
    type Context = ();
}

pub trait Slice {
    type Token: 'static;

    fn len(t: &Self::Token) -> usize;
    fn next(&self) -> Option<Self::Token>;
    fn slice_from(&self, start: usize) -> &Self;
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
