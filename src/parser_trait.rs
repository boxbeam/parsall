use std::{fmt::Display, io::Write, marker::PhantomData, ops::Range};

use crate::{
    Context, Input, ParseError, ParserResult,
    error::ErrorStack,
    output::{Ignore, Keep, OptionalOutput, OutputMode},
    parser_prims::Then,
    pretty::{ErrorInspector, MergeExpected, PrettyBuffer, PrettyOptions},
    repeating::{Delimited, Repeat},
};

pub trait Parser<'a, Ctx = ()> {
    type Output;
    type Kind: OutputMode;

    fn parse(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        ctx: Context<Ctx>,
    ) -> ParserResult<Self::Output>;

    fn try_match(&mut self, input: &'a str) -> Result<Self::Output, Vec<(String, Range<usize>)>>
    where
        Ctx: Default,
    {
        let input = Input { src: input, cur: 0 };
        let mut ctx = Default::default();
        let mut errs = ErrorStack::new();
        match self.parse(input, &mut errs, &mut ctx) {
            Some((_, e)) => Ok(e),
            None => Err(errs.iter().collect()),
        }
    }

    fn try_match_full(
        &mut self,
        input: &'a str,
    ) -> Result<Self::Output, Vec<(String, Range<usize>)>>
    where
        Ctx: Default,
    {
        let input = Input { src: input, cur: 0 };
        let mut ctx = Default::default();
        let mut errs = ErrorStack::new();
        match self.parse(input, &mut errs, &mut ctx) {
            Some((len, e)) if len == input.src.len() => Ok(e),
            _ => Err(errs.iter().collect()),
        }
    }

    fn repl<O>(mut self) -> !
    where
        Self: Sized + Parser<'a, Ctx, Output = O>,
        Ctx: Default,
        O: std::fmt::Debug,
    {
        print!("> ");
        std::io::stdout().flush().unwrap();
        for line in std::io::stdin().lines() {
            let line = line.unwrap();
            let result = self.try_match_full(&line);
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

    fn label(
        self,
        label: &'static str,
    ) -> impl Parser<'a, Ctx, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
    {
        struct Labeled<P> {
            p: P,
            label: &'static str,
        }

        impl<'a, P, C> Parser<'a, C> for Labeled<P>
        where
            P: Parser<'a, C>,
        {
            type Output = P::Output;
            type Kind = P::Kind;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output> {
                let start = input.cur;
                let errs_start = errs.len();
                let result = self.p.parse(input, errs, ctx);
                if result.is_none() {
                    errs.label(start, errs_start, self.label);
                }
                result
            }
        }

        Labeled { p: self, label }
    }

    #[inline(always)]
    fn rep(self) -> Repeat<Self, true>
    where
        Self: Sized,
    {
        Repeat { parser: self }
    }

    #[inline(always)]
    fn rep_opt(self) -> Repeat<Self, false>
    where
        Self: Sized,
    {
        Repeat { parser: self }
    }

    #[inline(always)]
    fn or<P>(self, other: P) -> impl Parser<'a, Ctx, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
        P: Parser<'a, Ctx, Output = Self::Output>,
    {
        struct Or<P1, P2> {
            l: P1,
            r: P2,
        }

        impl<'a, P1, P2, C> Parser<'a, C> for Or<P1, P2>
        where
            P1: Parser<'a, C, Output = P2::Output>,
            P2: Parser<'a, C>,
        {
            type Kind = P1::Kind;
            type Output = P1::Output;
            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<P1::Output> {
                let parsed = self.l.parse(input, errs, ctx);
                if parsed.is_some() {
                    return parsed;
                }
                self.r.parse(input, errs, ctx)
            }
        }

        Or { l: self, r: other }
    }

    #[inline(always)]
    fn map<F, V>(self, f: F) -> impl Parser<'a, Ctx, Output = V, Kind = Keep>
    where
        Self: Sized,
        F: Fn(Self::Output) -> V,
    {
        struct Map<P, F> {
            p: P,
            f: F,
        }

        impl<'a, P, F, V, C> Parser<'a, C> for Map<P, F>
        where
            P: Parser<'a, C>,
            F: Fn(P::Output) -> V,
        {
            type Kind = Keep;
            type Output = V;
            fn parse(
                &mut self,
                input: Input,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<V> {
                self.p
                    .parse(input, errs, ctx)
                    .map(|(len, val)| (len, (self.f)(val)))
            }
        }

        Map { p: self, f }
    }

    #[inline(always)]
    fn try_map<F, V, E>(self, f: F) -> impl Parser<'a, Ctx, Output = V, Kind = Self::Kind>
    where
        Self: Sized,
        F: Fn(Self::Output) -> Result<V, E>,
        E: Display + 'static,
    {
        struct TryMap<P, F> {
            p: P,
            f: F,
        }

        impl<'a, P, F, V, E, C> Parser<'a, C> for TryMap<P, F>
        where
            P: Parser<'a, C>,
            F: Fn(P::Output) -> Result<V, E>,
            E: Display + 'static,
        {
            type Kind = P::Kind;
            type Output = V;
            fn parse(
                &mut self,
                input: Input,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<V> {
                let (len, result) = self.p.parse(input, errs, ctx)?;
                let result = (self.f)(result);
                match result {
                    Ok(v) => Some((len, v)),
                    Err(e) => {
                        errs.error(e, input.cur..input.cur + len);
                        None
                    }
                }
            }
        }

        TryMap { p: self, f }
    }

    #[inline(always)]
    fn opt(
        self,
    ) -> impl Parser<
        'a,
        Ctx,
        Output = <Self::Kind as OptionalOutput>::Output<Option<Self::Output>>,
        Kind = Self::Kind,
    >
    where
        Self: Sized,
        Self::Kind: OptionalOutput,
    {
        struct Optional<P> {
            p: P,
        }
        impl<'a, P, Ctx> Parser<'a, Ctx> for Optional<P>
        where
            P: Parser<'a, Ctx>,
            P::Kind: OptionalOutput,
        {
            type Output = <P::Kind as OptionalOutput>::Output<Option<P::Output>>;
            type Kind = P::Kind;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<Ctx>,
            ) -> ParserResult<Self::Output> {
                match self.p.parse(input, errs, ctx) {
                    Some((len, elem)) => Some((len, P::Kind::convert(Some(elem)))),
                    None => Some((0, P::Kind::convert(None))),
                }
            }
        }

        Optional { p: self }
    }

    #[inline(always)]
    fn opt_default<O>(self) -> impl Parser<'a, Ctx, Output = O, Kind = Self::Kind>
    where
        Self: Sized + Parser<'a, Ctx, Output = O>,
        O: Default,
    {
        struct OptDefault<P, O> {
            p: P,
            phantom: PhantomData<O>,
        }
        impl<'a, P, Ctx, O> Parser<'a, Ctx> for OptDefault<P, O>
        where
            P: Parser<'a, Ctx, Output = O>,
            O: Default,
        {
            type Output = O;
            type Kind = P::Kind;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<Ctx>,
            ) -> ParserResult<Self::Output> {
                match self.p.parse(input, errs, ctx) {
                    Some((len, elem)) => Some((len, elem)),
                    None => Some((0, O::default())),
                }
            }
        }

        OptDefault {
            p: self,
            phantom: PhantomData,
        }
    }

    #[inline(always)]
    fn drop(self) -> impl Parser<'a, Ctx, Output = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct Drop<P> {
            p: P,
        }
        impl<'a, P, C> Parser<'a, C> for Drop<P>
        where
            P: Parser<'a, C>,
        {
            type Output = ();
            type Kind = Ignore;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output> {
                let (len, _) = self.p.parse(input, errs, ctx)?;
                Some((len, ()))
            }
        }
        Drop { p: self }
    }

    #[inline(always)]
    fn keep(self) -> impl Parser<'a, Ctx, Output = Self::Output, Kind = Keep>
    where
        Self: Sized,
    {
        struct Drop<P> {
            p: P,
        }
        impl<'a, P, C> Parser<'a, C> for Drop<P>
        where
            P: Parser<'a, C>,
        {
            type Output = P::Output;
            type Kind = Keep;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output> {
                self.p.parse(input, errs, ctx)
            }
        }
        Drop { p: self }
    }

    #[inline(always)]
    fn slice(self) -> impl Parser<'a, Ctx, Output = &'a str, Kind = Keep>
    where
        Self: Sized,
    {
        struct Slice<P> {
            p: P,
        }
        impl<'a, P, C> Parser<'a, C> for Slice<P>
        where
            P: Parser<'a, C>,
        {
            type Output = &'a str;
            type Kind = Keep;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output> {
                let (len, _) = self.p.parse(input, errs, ctx)?;
                let slice = &input.src[input.cur..input.cur + len];
                Some((len, slice))
            }
        }
        Slice { p: self }
    }

    #[inline(always)]
    fn delim_by<Delim>(self, delim: Delim) -> Delimited<Self, Delim, true>
    where
        Self: Sized,
    {
        Delimited {
            elem: self,
            delim: delim,
        }
    }

    #[inline(always)]
    fn delim_by_opt<Delim>(self, delim: Delim) -> Delimited<Self, Delim, false>
    where
        Self: Sized,
    {
        Delimited {
            elem: self,
            delim: delim,
        }
    }

    #[inline(always)]
    fn then<P>(
        self,
        other: P,
    ) -> impl Parser<
        'a,
        Ctx,
        Output = <Self::Kind as OutputMode>::Output<P::Kind, Self::Output, P::Output>,
        Kind = <Self::Kind as OutputMode>::NextMode<P::Kind>,
    >
    where
        Self: Sized,
        P: Parser<'a, Ctx>,
    {
        Then { l: self, r: other }
    }

    #[inline(always)]
    fn with_context<C>(
        self,
        ctx: Ctx,
    ) -> impl Parser<'a, (), Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
    {
        struct WithContext<P, C> {
            p: P,
            c: C,
        }

        impl<'a, P, C> Parser<'a, ()> for WithContext<P, C>
        where
            P: Parser<'a, C>,
        {
            type Output = P::Output;
            type Kind = P::Kind;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                _ctx: Context<()>,
            ) -> ParserResult<Self::Output> {
                self.p.parse(input, errs, &mut self.c)
            }
        }

        WithContext { p: self, c: ctx }
    }

    #[inline(always)]
    fn wrapped(
        self,
        before: &'static str,
        after: &'static str,
    ) -> impl Parser<'a, Ctx, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
    {
        struct Wrapped<P> {
            p: P,
            before: &'static str,
            after: &'static str,
        }

        impl<'a, P, C> Parser<'a, C> for Wrapped<P>
        where
            P: Parser<'a, C>,
        {
            type Output = P::Output;
            type Kind = P::Kind;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output> {
                Parser::parse(&mut self.before, input, errs, &mut ())?;
                let (len, val) = self.p.parse(input.skip(self.before.len()), errs, ctx)?;
                Parser::parse(
                    &mut self.after,
                    input.skip(self.before.len() + len),
                    errs,
                    &mut (),
                )?;
                Some((self.before.len() + self.after.len() + len, val))
            }
        }
        Wrapped {
            p: self,
            before,
            after,
        }
    }

    #[inline(always)]
    fn lookahead(self) -> impl Parser<'a, Ctx, Output = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct Lookahead<P> {
            p: P,
        }
        impl<'a, P, C> Parser<'a, C> for Lookahead<P>
        where
            P: Parser<'a, C>,
        {
            type Output = ();
            type Kind = Ignore;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output> {
                let _ = self.p.parse(input, errs, ctx)?;
                Some((0, ()))
            }
        }

        Lookahead { p: self }
    }

    #[inline(always)]
    fn not(self) -> impl Parser<'a, Ctx, Output = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct Not<P> {
            p: P,
        }
        impl<'a, P, C> Parser<'a, C> for Not<P>
        where
            P: Parser<'a, C>,
        {
            type Output = ();
            type Kind = Ignore;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output> {
                let deepest = errs.current_deepest();

                // Filter out all errors
                errs.set_deepest(usize::MAX);
                let result = self.p.parse(input, errs, ctx);
                errs.set_deepest(deepest);

                if result.is_some() {
                    errs.error(ParseError::UnexpectedToken, input.cur..input.cur);
                    None
                } else {
                    Some((0, ()))
                }
            }
        }

        Not { p: self }
    }

    #[inline(always)]
    fn pad(self) -> impl Parser<'a, Ctx, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
    {
        struct Pad<P> {
            elem: P,
        }

        impl<'a, P, C> Parser<'a, C> for Pad<P>
        where
            P: Parser<'a, C>,
        {
            type Output = P::Output;

            type Kind = P::Kind;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output> {
                let mut pad = crate::parser_prims::Sep;

                let (len, _) = pad.parse(input, errs, &mut ())?;
                let mut offset = len;
                let (len, val) = self.elem.parse(input.skip(offset), errs, ctx)?;
                offset += len;
                let (len, _) = pad.parse(input.skip(offset), errs, &mut ())?;
                offset += len;
                Some((offset, val))
            }
        }

        Pad { elem: self }
    }
}

pub trait FixedLengthParser<'a, C>: Parser<'a, C> {
    fn parsed_len(&self) -> usize;

    #[inline(always)]
    fn lookbehind(self) -> impl Parser<'a, C, Output = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct Lookbehind<P> {
            p: P,
        }
        impl<'a, P, C> Parser<'a, C> for Lookbehind<P>
        where
            P: FixedLengthParser<'a, C>,
        {
            type Output = ();
            type Kind = Ignore;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output> {
                let new_input = Input {
                    src: input.src,
                    cur: input.cur - self.p.parsed_len(),
                };
                let _ = self.p.parse(new_input, errs, ctx)?;
                Some((0, ()))
            }
        }

        Lookbehind { p: self }
    }

    #[inline(always)]
    fn not_lookbehind(self) -> impl Parser<'a, C, Output = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct NegativeLookbehind<P> {
            p: P,
        }
        impl<'a, P, C> Parser<'a, C> for NegativeLookbehind<P>
        where
            P: FixedLengthParser<'a, C>,
        {
            type Output = ();
            type Kind = Ignore;

            fn parse(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output> {
                let new_input = Input {
                    src: input.src,
                    cur: input.cur - self.p.parsed_len(),
                };
                let result = self.p.parse(new_input, errs, ctx);
                if result.is_some() {
                    errs.error(ParseError::UnexpectedToken, input.cur..input.cur);
                    None
                } else {
                    Some((0, ()))
                }
            }
        }

        NegativeLookbehind { p: self }
    }
}
