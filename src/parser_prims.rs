use std::ops::{RangeFull, RangeInclusive};

use crate::{
    Context, Input, ParseError, ParserResult,
    error::ErrorStack,
    output::{Ignore, Keep, OutputMode},
    parser,
    parser_trait::{FixedLengthParser, Parser},
};

impl Parser<()> for RangeFull {
    type Output<'a> = char;
    type Kind = Keep;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        _errs: &mut ErrorStack,
        _ctx: Context<()>,
    ) -> ParserResult<Self::Output<'a>> {
        let c = input.slice().chars().next();
        if let Some(c) = c {
            Some((c.len_utf8(), c))
        } else {
            None
        }
    }
}

impl Parser<()> for &'static [char] {
    type Output<'a> = char;
    type Kind = Keep;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        _ctx: Context<()>,
    ) -> ParserResult<Self::Output<'a>> {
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

impl<C> Parser<C> for &'static str {
    type Output<'b> = ();
    type Kind = Ignore;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        ctx: Context<C>,
    ) -> ParserResult<Self::Output<'a>> {
        lit(self).parse(input, errs, ctx)
    }
}

impl<C> FixedLengthParser<C> for &'static str {
    fn parsed_len(&self) -> usize {
        str::len(self)
    }
}

impl<C> Parser<C> for char {
    type Output<'a> = ();
    type Kind = Ignore;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        _ctx: Context<C>,
    ) -> ParserResult<Self::Output<'a>> {
        if input.slice().starts_with(*self) {
            Some((self.len_utf8(), ()))
        } else {
            errs.error(ParseError::ExpectedChar(*self), input.cur..input.cur);
            None
        }
    }
}

impl<C> FixedLengthParser<C> for char {
    fn parsed_len(&self) -> usize {
        self.len_utf8()
    }
}

impl Parser<()> for RangeInclusive<char> {
    type Output<'a> = char;
    type Kind = Keep;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        _ctx: Context<()>,
    ) -> ParserResult<Self::Output<'a>> {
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

fn lit<C>(lit: &'static str) -> impl for<'a> FixedLengthParser<C, Output<'a> = (), Kind = Ignore> {
    struct LitParser {
        lit: &'static str,
    }

    impl<C> Parser<C> for LitParser {
        type Kind = Ignore;
        type Output<'a> = ();
        fn parse(
            &mut self,
            input: Input,
            errs: &mut ErrorStack,
            _ctx: Context<C>,
        ) -> ParserResult<()> {
            let num_matching = input
                .slice()
                .bytes()
                .zip(self.lit.bytes())
                .take_while(|(a, b)| a == b)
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

    impl<C> FixedLengthParser<C> for LitParser {
        fn parsed_len(&self) -> usize {
            self.lit.len()
        }
    }

    LitParser { lit }
}

pub fn char_filter(
    error_name: &'static str,
    filter: impl Fn(char) -> bool,
) -> impl for<'a> Parser<Output<'a> = char, Kind = Keep> {
    struct Filter<F> {
        f: F,
        error_name: &'static str,
    }
    impl<F, C> Parser<C> for Filter<F>
    where
        F: Fn(char) -> bool,
    {
        type Output<'a> = char;
        type Kind = Keep;

        fn parse(
            &mut self,
            input: Input,
            errs: &mut ErrorStack,
            _ctx: Context<C>,
        ) -> ParserResult<Self::Output<'_>> {
            let next_char = input.slice().chars().next();
            if let Some(c) = next_char
                && (self.f)(c)
            {
                Some((c.len_utf8(), c))
            } else {
                errs.error(
                    ParseError::ExpectedToken(self.error_name),
                    input.cur..input.cur,
                );
                None
            }
        }
    }
    Filter {
        f: filter,
        error_name,
    }
}

pub struct Then<P1, P2> {
    pub l: P1,
    pub r: P2,
}

impl<P1, P2, C> Parser<C> for Then<P1, P2>
where
    P1: Parser<C>,
    P2: Parser<C>,
{
    type Kind = <P1::Kind as OutputMode>::NextMode<P2::Kind>;
    type Output<'a> = <P1::Kind as OutputMode>::Output<P2::Kind, P1::Output<'a>, P2::Output<'a>>;
    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        ctx: Context<C>,
    ) -> ParserResult<Self::Output<'a>> {
        let (l_len, l_val) = self.l.parse(input, errs, ctx)?;
        let (r_len, r_val) = self.r.parse(input.skip(l_len), errs, ctx)?;
        let output = P1::Kind::chain(l_val, r_val);
        Some((l_len + r_len, output))
    }
}

impl<P1, P2, C> FixedLengthParser<C> for Then<P1, P2>
where
    P1: FixedLengthParser<C>,
    P2: FixedLengthParser<C>,
{
    fn parsed_len(&self) -> usize {
        self.l.parsed_len() + self.r.parsed_len()
    }
}

parser!(pub Sep { char_filter("whitespace", |c: char| c.is_whitespace()).rep().opt().drop() });
