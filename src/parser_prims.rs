use std::ops::{RangeFull, RangeInclusive};

use crate::{
    Context, Input, ParseError, ParserResult,
    error::ErrorHandler,
    output::{Ignore, Keep},
    parser_fn,
    parser_trait::{FixedLengthParser, Parser},
};

impl Parser<()> for RangeFull {
    type Output<'a> = char;
    type Kind = Keep;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        _errs: &mut impl ErrorHandler,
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
        errs: &mut impl ErrorHandler,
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
        errs: &mut impl ErrorHandler,
        ctx: Context<C>,
    ) -> ParserResult<Self::Output<'a>> {
        lit(self, self).parse(input, errs, ctx)
    }
}

impl<C> FixedLengthParser<C> for &'static str {
    fn parsed_len(&self) -> usize {
        str::len(self)
    }
}

impl<F> Parser<()> for F
where
    F: Fn(char) -> bool,
{
    type Output<'a> = char;
    type Kind = Keep;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        _errs: &mut impl ErrorHandler,
        _ctx: Context<()>,
    ) -> ParserResult<Self::Output<'a>> {
        let c = input.slice().chars().next().filter(|c| self(*c))?;
        Some((c.len_utf8(), c))
    }
}

impl<C> Parser<C> for char {
    type Output<'a> = ();
    type Kind = Ignore;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        errs: &mut impl ErrorHandler,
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
        errs: &mut impl ErrorHandler,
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

fn lit<C>(
    lit: &'static str,
    parser_name: &'static str,
) -> impl for<'a> FixedLengthParser<C, Output<'a> = (), Kind = Ignore> {
    struct LitParser {
        lit: &'static str,
        parser_name: &'static str,
    }

    impl<C> Parser<C> for LitParser {
        type Kind = Ignore;
        type Output<'a> = ();
        fn parse(
            &mut self,
            input: Input,
            errs: &mut impl ErrorHandler,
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
                    ParseError::ExpectedLiteral(self.lit, self.parser_name),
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

    LitParser { lit, parser_name }
}

pub fn char_filter(
    filter: impl Fn(char) -> bool,
    parser_name: &'static str,
) -> impl for<'a> Parser<Output<'a> = char, Kind = Keep> {
    struct Filter<F> {
        f: F,
        parser_name: &'static str,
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
            errs: &mut impl ErrorHandler,
            _ctx: Context<C>,
        ) -> ParserResult<Self::Output<'_>> {
            let next_char = input.slice().chars().next();
            if let Some(c) = next_char
                && (self.f)(c)
            {
                Some((c.len_utf8(), c))
            } else {
                errs.error(
                    ParseError::ExpectedToken(self.parser_name),
                    input.cur..input.cur,
                );
                None
            }
        }
    }
    Filter {
        f: filter,
        parser_name,
    }
}

parser_fn!(pub sep((|c: char| c.is_whitespace()).rep(Ignore).opt()));
