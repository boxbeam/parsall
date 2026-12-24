use std::ops::{RangeFull, RangeInclusive};

use crate::{
    Format, Input, ParseError, ParserResult,
    error::ErrorStack,
    output::{Ignore, Keep, OutputMode},
    parser_trait::{FixedLengthParser, Parser, parser_fn},
};

impl<'a, C> Parser<'a, C> for RangeFull
where
    C: Format<Input = str>,
{
    type Output = char;
    type Kind = Keep;

    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        _errs: &mut ErrorStack,
        _ctx: &C::Context,
    ) -> ParserResult<Self::Output> {
        let c = input.slice().chars().next();
        c.map(|c| (c.len_utf8(), c))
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
        ctx: &C::Context,
    ) -> ParserResult<Self::Output> {
        lit::<C>(self).parse(input, errs, ctx)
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
        if input.bytes().iter().zip(str.bytes()).all(|(a, b)| *a == b) {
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

impl<'a, C> Parser<'a, C> for RangeInclusive<char>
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
            errs.error(
                ParseError::ExpectedRange(self.clone()),
                input.cur..input.cur,
            );
            None
        }
    }
}

fn lit<'a, C>(lit: &'static str) -> impl FixedLengthParser<'a, C, Output = (), Kind = Ignore>
where
    C: Format,
    C::Input: AsRef<[u8]>,
{
    struct LitParser {
        lit: &'static str,
    }

    impl<'a, C> Parser<'a, C> for LitParser
    where
        C: Format,
        C::Input: AsRef<[u8]>,
    {
        type Kind = Ignore;
        type Output = ();
        fn parse(
            &mut self,
            input: Input<C::Input>,
            errs: &mut ErrorStack,
            _ctx: &C::Context,
        ) -> ParserResult<()> {
            let num_matching = input
                .bytes()
                .iter()
                .zip(self.lit.bytes())
                .take_while(|(a, b)| *a == b)
                .count();
            if num_matching == self.lit.len() {
                Some((self.lit.len(), ()))
            } else {
                errs.error(
                    ParseError::ExpectedLiteral(self.lit),
                    input.cur..input.cur + num_matching,
                );
                None
            }
        }
    }

    impl<'a, C> FixedLengthParser<'a, C> for LitParser
    where
        C: Format,
        C::Input: AsRef<[u8]>,
    {
        fn parsed_len(&self) -> usize {
            self.lit.len()
        }
    }

    LitParser { lit }
}

pub fn char_filter<'a, C>(
    error_name: &'static str,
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
            errs.error(ParseError::ExpectedToken(error_name), input.cur..input.cur);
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
        char_filter::<C>("whitespace", |c: char| c.is_whitespace())
            .rep()
            .opt()
            .drop()
            .parse(input, errs, ctx)
    }
}
