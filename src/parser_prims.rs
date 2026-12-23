use std::ops::{RangeFull, RangeInclusive};

use crate::{
    Context, Input, ParseError, ParserResult,
    error::ErrorStack,
    output::{Ignore, Keep, OutputMode},
    parser,
    parser_trait::{FixedLengthParser, Parser},
};

impl<'a> Parser<'a, ()> for RangeFull {
    type Output = char;
    type Kind = Keep;

    fn parse(
        &mut self,
        input: Input<'a>,
        _errs: &mut ErrorStack,
        _ctx: Context<()>,
    ) -> ParserResult<Self::Output> {
        let c = input.slice().chars().next();
        if let Some(c) = c {
            Some((c.len_utf8(), c))
        } else {
            None
        }
    }
}

impl<'a> Parser<'a, ()> for &'static [char] {
    type Output = char;
    type Kind = Keep;

    fn parse(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        _ctx: Context<()>,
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

impl<'a, C> Parser<'a, C> for &'static str {
    type Output = ();
    type Kind = Ignore;

    fn parse(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        ctx: Context<C>,
    ) -> ParserResult<Self::Output> {
        lit(self).parse(input, errs, ctx)
    }
}

impl<'a, C> FixedLengthParser<'a, C> for &'static str {
    fn parsed_len(&self) -> usize {
        str::len(self)
    }
}

impl<'a, C> Parser<'a, C> for char {
    type Output = ();
    type Kind = Ignore;

    fn parse(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        _ctx: Context<C>,
    ) -> ParserResult<Self::Output> {
        if input.slice().starts_with(*self) {
            Some((self.len_utf8(), ()))
        } else {
            errs.error(ParseError::ExpectedChar(*self), input.cur..input.cur);
            None
        }
    }
}

impl<'a, C> FixedLengthParser<'a, C> for char {
    fn parsed_len(&self) -> usize {
        self.len_utf8()
    }
}

impl<'a> Parser<'a, ()> for RangeInclusive<char> {
    type Output = char;
    type Kind = Keep;

    fn parse(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        _ctx: Context<()>,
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

fn lit<'a, C>(lit: &'static str) -> impl FixedLengthParser<'a, C, Output = (), Kind = Ignore> {
    struct LitParser {
        lit: &'static str,
    }

    impl<'a, C> Parser<'a, C> for LitParser {
        type Kind = Ignore;
        type Output = ();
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

    impl<'a, C> FixedLengthParser<'a, C> for LitParser {
        fn parsed_len(&self) -> usize {
            self.lit.len()
        }
    }

    LitParser { lit }
}

pub fn char_filter<'a>(
    error_name: &'static str,
    filter: impl Fn(char) -> bool,
) -> impl Parser<'a, Output = char, Kind = Keep> {
    struct Filter<F> {
        f: F,
        error_name: &'static str,
    }
    impl<'a, F, C> Parser<'a, C> for Filter<F>
    where
        F: Fn(char) -> bool,
    {
        type Output = char;
        type Kind = Keep;

        fn parse(
            &mut self,
            input: Input,
            errs: &mut ErrorStack,
            _ctx: Context<C>,
        ) -> ParserResult<Self::Output> {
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

impl<'a, P1, P2, C> Parser<'a, C> for Then<P1, P2>
where
    P1: Parser<'a, C>,
    P2: Parser<'a, C>,
{
    type Kind = <P1::Kind as OutputMode>::NextMode<P2::Kind>;
    type Output = <P1::Kind as OutputMode>::Output<P2::Kind, P1::Output, P2::Output>;
    fn parse(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        ctx: Context<C>,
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
{
    fn parsed_len(&self) -> usize {
        self.l.parsed_len() + self.r.parsed_len()
    }
}

parser!(pub Sep { char_filter("whitespace", |c: char| c.is_whitespace()).rep().opt().drop() });
