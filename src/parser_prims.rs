use std::{
    fmt::Debug,
    ops::{RangeFull, RangeInclusive},
};

use crate::{
    Format, Input, ParseError, ParserResult,
    chain::{Ignore, Keep, OutputMode},
    error::{ErrorStack, Expected},
    format::Slice,
    parser_trait::{FixedLengthParser, Parser, parser_fn},
};

#[derive(Default)]
pub struct Silent<P>(pub P);

impl<'a, P, C> Parser<'a, C> for Silent<P>
where
    P: Parser<'a, C>,
    C: Format,
{
    type Output = P::Output;
    type Kind = P::Kind;

    fn parse(
        &mut self,
        input: Input<'a, <C as Format>::Input>,
        errs: &mut ErrorStack,
        ctx: &<C as Format>::Context,
    ) -> ParserResult<Self::Output> {
        let deepest = errs.current_deepest();
        errs.set_deepest(usize::MAX);
        let result = self.0.parse(input, errs, ctx);
        errs.set_deepest(deepest);
        result
    }
}

impl<'a, C> Parser<'a, C> for RangeFull
where
    C: Format,
    C::Input: Slice,
{
    type Output = <C::Input as Slice>::Token;
    type Kind = Keep;

    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        _errs: &mut ErrorStack,
        _ctx: &C::Context,
    ) -> ParserResult<Self::Output> {
        let c = input.slice().next();
        c.map(|c| (C::Input::len(&c), c))
    }
}

impl<'a, C> Parser<'a, C> for &'static [char]
where
    C: Format<Input = str>,
{
    type Output = char;
    type Kind = Keep;

    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        errs: &mut ErrorStack,
        _ctx: &C::Context,
    ) -> ParserResult<Self::Output> {
        let c = input.slice().chars().next();
        if let Some(c) = c
            && self.contains(&c)
        {
            Some((c.len_utf8(), c))
        } else {
            errs.error(ParseError::ExpectedSymbol(self), input.cur..input.cur);
            None
        }
    }
}

impl<'a, C> Parser<'a, C> for &'static str
where
    C: Format,
    C::Input: AsRef<[u8]>,
{
    type Output = ();
    type Kind = Ignore;

    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        errs: &mut ErrorStack,
        _ctx: &C::Context,
    ) -> ParserResult<Self::Output> {
        let num_matching = input
            .bytes()
            .iter()
            .zip(self.bytes())
            .take_while(|(a, b)| *a == b)
            .count();
        if num_matching == self.len() {
            Some((self.len(), ()))
        } else {
            errs.error(
                ParseError::ExpectedLiteral(self),
                input.cur..input.cur + num_matching,
            );
            None
        }
    }
}

impl<'a, C> Parser<'a, C> for u8
where
    C: Format,
    C::Input: AsRef<[u8]>,
{
    type Output = ();
    type Kind = Ignore;

    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        errs: &mut ErrorStack,
        _ctx: &C::Context,
    ) -> ParserResult<Self::Output> {
        if input.bytes().next() == Some(*self) {
            Some((1, ()))
        } else {
            errs.error(Expected(*self), input.cur..input.cur);
            None
        }
    }
}

impl<'a, C> FixedLengthParser<'a, C> for u8
where
    C: Format,
    C::Input: AsRef<[u8]>,
{
    fn parsed_len(&self) -> usize {
        1
    }
}

impl<'a, C, const N: usize> Parser<'a, C> for [u8; N]
where
    C: Format,
    C::Input: AsRef<[u8]>,
{
    type Output = ();
    type Kind = Ignore;

    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        errs: &mut ErrorStack,
        _ctx: &C::Context,
    ) -> ParserResult<Self::Output> {
        let lit = self.as_ref();
        let num_matching = input
            .bytes()
            .iter()
            .zip(lit)
            .take_while(|(a, b)| a == b)
            .count();
        if num_matching == lit.len() {
            Some((lit.len(), ()))
        } else {
            errs.error(Expected(*self), input.cur..input.cur + num_matching);
            None
        }
    }
}

impl<'a, C, const N: usize> FixedLengthParser<'a, C> for [u8; N]
where
    C: Format,
    C::Input: AsRef<[u8]>,
{
    fn parsed_len(&self) -> usize {
        N
    }
}

impl<'a, C> FixedLengthParser<'a, C> for &'static str
where
    C: Format<Input = str>,
{
    fn parsed_len(&self) -> usize {
        str::len(self)
    }
}

impl<'a, C> Parser<'a, C> for char
where
    C: Format,
    C::Input: AsRef<[u8]>,
{
    type Output = ();
    type Kind = Ignore;

    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        errs: &mut ErrorStack,
        _ctx: &C::Context,
    ) -> ParserResult<Self::Output> {
        let mut buf = [0; 4];
        let str = self.encode_utf8(&mut buf);
        if input
            .bytes()
            .iter()
            .zip(str.bytes())
            .take_while(|(a, b)| *a == b)
            .count()
            == self.len_utf8()
        {
            Some((self.len_utf8(), ()))
        } else {
            errs.error(ParseError::ExpectedChar(*self), input.cur..input.cur);
            None
        }
    }
}

impl<'a, C> FixedLengthParser<'a, C> for char
where
    C: Format<Input = str>,
{
    fn parsed_len(&self) -> usize {
        self.len_utf8()
    }
}

impl<'a, C, T> Parser<'a, C> for RangeInclusive<T>
where
    C: Format,
    C::Input: Slice<Token = T>,
    T: PartialOrd + Clone + Debug + 'static,
{
    type Output = T;
    type Kind = Keep;

    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        errs: &mut ErrorStack,
        _ctx: &C::Context,
    ) -> ParserResult<Self::Output> {
        let c = input.slice().next();
        if let Some(c) = c
            && self.contains(&c)
        {
            Some((C::Input::len(&c), c))
        } else {
            errs.error(Expected(self.clone()), input.cur..input.cur);
            None
        }
    }
}

pub fn char_filter<'a, C>(
    filter: impl Fn(char) -> bool,
) -> impl Parser<'a, C, Output = char, Kind = Keep>
where
    C: Format<Input = str>,
{
    parser_fn(move |input: Input<C::Input>, errs, _ctx| {
        let next_char = input.slice().chars().next();
        if let Some(c) = next_char
            && filter(c)
        {
            Some((c.len_utf8(), c))
        } else {
            errs.error(ParseError::UnexpectedToken, input.cur..input.cur);
            None
        }
    })
}

pub struct Then<P1, P2> {
    pub l: P1,
    pub r: P2,
}

impl<'a, P1, P2, C> Parser<'a, C> for Then<P1, P2>
where
    P1: Parser<'a, C>,
    P2: Parser<'a, C>,
    C: Format,
{
    type Kind = <P1::Kind as OutputMode>::NextMode<P2::Kind>;
    type Output = <P1::Kind as OutputMode>::Output<P2::Kind, P1::Output, P2::Output>;
    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        errs: &mut ErrorStack,
        ctx: &C::Context,
    ) -> ParserResult<Self::Output> {
        let (l_len, l_val) = self.l.parse(input, errs, ctx)?;
        let (r_len, r_val) = self.r.parse(input.skip(l_len), errs, ctx)?;
        let output = P1::Kind::chain(l_val, r_val);
        Some((l_len + r_len, output))
    }
}

impl<'a, P1, P2, C> FixedLengthParser<'a, C> for Then<P1, P2>
where
    P1: FixedLengthParser<'a, C>,
    P2: FixedLengthParser<'a, C>,
    C: Format,
{
    fn parsed_len(&self) -> usize {
        self.l.parsed_len() + self.r.parsed_len()
    }
}

#[derive(Clone, Copy, Default)]
pub struct Sep;

impl<'a, C> Parser<'a, C> for Sep
where
    C: Format<Input = str>,
{
    type Output = ();
    type Kind = Ignore;

    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        errs: &mut ErrorStack,
        ctx: &<C as Format>::Context,
    ) -> ParserResult<Self::Output> {
        char_filter::<C>(|c: char| c.is_whitespace())
            .rep()
            .opt()
            .drop()
            .silent()
            .parse(input, errs, ctx)
    }
}

impl Sep {
    #[inline(always)]
    pub fn require<'a, C>(
        self,
    ) -> impl Parser<'a, C, Output = <Self as Parser<'a, C>>::Output, Kind = <Self as Parser<'a, C>>::Kind>
    where
        Self: Parser<'a, C>,
        C: Format,
    {
        parser_fn(move |input, errs, ctx| {
            self.label("whitespace")
                .parse(input, errs, ctx)
                .filter(|(len, _)| *len != 0)
        })
    }
}
