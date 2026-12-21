use std::{fmt::Display, io::Write, marker::PhantomData};

use crate::{
    Context, Input, ParseError, ParserResult,
    error::{ErrorCell, ErrorHandler, ErrorStack},
    output::{Ignore, Keep, OptionalOutput, OutputMode},
    repeating::{Delimited, Repeat},
};

fn parser<Kind, F, T, C>(f: F) -> impl for<'a> Parser<C, Output<'a> = T, Kind = Kind>
where
    Kind: OutputMode,
    F: for<'a> FnMut(Input<'a>, &'a mut ErrorStack, &mut C) -> ParserResult<T>,
{
    struct FunctionParser<F, T, K> {
        f: F,
        phantom: PhantomData<(T, K)>,
    }

    impl<F, T, K, C> Parser<C> for FunctionParser<F, T, K>
    where
        F: for<'a> FnMut(Input<'a>, &'a mut ErrorStack, &mut C) -> ParserResult<T>,
        K: OutputMode,
    {
        type Output<'a> = T;
        type Kind = K;

        fn parse<'a>(
            &mut self,
            input: Input<'a>,
            errs: &mut ErrorStack,
            ctx: Context<C>,
        ) -> ParserResult<Self::Output<'a>> {
            (self.f)(input, errs, ctx)
        }
    }

    FunctionParser {
        f,
        phantom: PhantomData,
    }
}

pub trait Parser<Ctx = ()> {
    type Output<'a>;
    type Kind: OutputMode;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        ctx: Context<Ctx>,
    ) -> ParserResult<Self::Output<'a>>;

    fn try_match<'a>(&mut self, input: &'a str) -> Result<Self::Output<'a>, Vec<String>>
    where
        Ctx: Default,
    {
        let input = Input { src: input, cur: 0 };
        let mut ctx = Default::default();
        let mut errs = ErrorStack::new();
        match self.parse(input, &mut errs, &mut ctx) {
            Some((_, e)) => Ok(e),
            None => Err(errs.iter().map(|(s, _)| s).collect()),
        }
    }

    fn try_match_full<'a>(&mut self, input: &'a str) -> Result<Self::Output<'a>, Vec<String>>
    where
        Ctx: Default,
    {
        let input = Input { src: input, cur: 0 };
        let mut ctx = Default::default();
        let mut errs = ErrorStack::new();
        match self.parse(input, &mut errs, &mut ctx) {
            Some((len, e)) if len == input.src.len() => Ok(e),
            _ => Err(errs.iter().map(|(s, _)| s).collect()),
        }
    }

    fn repl<O>(mut self) -> !
    where
        Self: Sized + for<'a> Parser<Ctx, Output<'a> = O>,
        Ctx: Default,
        O: std::fmt::Debug,
    {
        print!("> ");
        std::io::stdout().flush().unwrap();
        for line in std::io::stdin().lines() {
            let line = line.unwrap();
            let result = self.try_match_full(&line);
            println!("\n{result:?}");
            print!("\n> ");
            std::io::stdout().flush().unwrap();
        }
        std::process::exit(0);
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
    fn or<P>(
        self,
        other: P,
    ) -> impl for<'a> Parser<Ctx, Output<'a> = Self::Output<'a>, Kind = Self::Kind>
    where
        Self: Sized,
        P: for<'a> Parser<Ctx, Output<'a> = Self::Output<'a>>,
    {
        struct Or<P1, P2> {
            l: P1,
            r: P2,
        }

        impl<P1, P2, C> Parser<C> for Or<P1, P2>
        where
            P1: for<'a> Parser<C, Output<'a> = P2::Output<'a>>,
            P2: Parser<C>,
        {
            type Kind = P1::Kind;
            type Output<'a> = P1::Output<'a>;
            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<P1::Output<'a>> {
                let parsed = self.l.parse(input, errs, ctx);
                if parsed.is_some() {
                    return parsed;
                }
                self.r.parse(input, errs, ctx)
            }
        }

        Or { l: self, r: other }
    }

    fn labeled(
        self,
        label: &'static str,
    ) -> impl for<'a> Parser<Ctx, Output<'a> = Self::Output<'a>, Kind = Self::Kind>
    where
        Self: Sized,
    {
        struct Labeled<P> {
            p: P,
            label: &'static str,
        }

        impl<C, P> Parser<C> for Labeled<P>
        where
            P: Parser<C>,
        {
            type Output<'a> = P::Output<'a>;
            type Kind = P::Kind;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let result = self.p.parse(input, errs, ctx);
                if result.is_none() {
                    errs.set_label(self.label);
                }
                result
            }
        }

        Labeled { p: self, label }
    }

    #[inline(always)]
    fn reset_errs_on_success(
        self,
    ) -> impl for<'a> Parser<Ctx, Output<'a> = Self::Output<'a>, Kind = Self::Kind>
    where
        Self: Sized,
    {
        struct ResetOnSuccess<P> {
            p: P,
        }

        impl<P, C> Parser<C> for ResetOnSuccess<P>
        where
            P: Parser<C>,
        {
            type Output<'a> = P::Output<'a>;
            type Kind = P::Kind;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let state = errs.save_state();
                let result = self.p.parse(input, errs, ctx);
                if result.is_some() {
                    errs.reset(state);
                }
                result
            }
        }

        ResetOnSuccess { p: self }
    }

    #[inline(always)]
    fn map<F, V>(mut self, f: F) -> impl for<'a> Parser<Ctx, Output<'a> = V, Kind = Keep>
    where
        Self: Sized,
        F: for<'a> Fn(Self::Output<'a>) -> V,
    {
        // struct Map<P, F> {
        //     p: P,
        //     f: F,
        // }

        // impl<P, F, V, C> Parser<C> for Map<P, F>
        // where
        //     P: Parser<C>,
        //     F: for<'a> Fn(P::Output<'a>) -> V,
        // {
        //     type Kind = Keep;
        //     type Output<'a> = V;
        //     fn parse(
        //         &mut self,
        //         input: Input,
        //         errs: &mut ErrorStack,
        //         ctx: Context<C>,
        //     ) -> ParserResult<V> {
        //         self.p
        //             .parse(input, errs, ctx)
        //             .map(|(len, val)| (len, (self.f)(val)))
        //     }
        // }

        // Map { p: self, f }
        parser(move |input, errs, ctx| {
            self.parse(input, errs, ctx)
                .map(|(len, val)| (len, (f)(val)))
        })
    }

    #[inline(always)]
    fn try_map<F, V, E>(self, f: F) -> impl for<'a> Parser<Ctx, Output<'a> = V, Kind = Self::Kind>
    where
        Self: Sized,
        F: for<'a> Fn(Self::Output<'a>) -> Result<V, E>,
        E: Display + 'static,
    {
        struct TryMap<P, F> {
            p: P,
            f: F,
        }

        impl<P, F, V, E, C> Parser<C> for TryMap<P, F>
        where
            P: Parser<C>,
            F: for<'a> Fn(P::Output<'a>) -> Result<V, E>,
            E: Display + 'static,
        {
            type Kind = P::Kind;
            type Output<'a> = V;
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
    ) -> impl for<'a> Parser<
        Ctx,
        Output<'a> = <Self::Kind as OptionalOutput>::Output<Option<Self::Output<'a>>>,
        Kind = Self::Kind,
    >
    where
        Self: Sized,
        Self::Kind: OptionalOutput,
    {
        struct Optional<P> {
            p: P,
        }
        impl<P, Ctx> Parser<Ctx> for Optional<P>
        where
            P: Parser<Ctx>,
            P::Kind: OptionalOutput,
        {
            type Output<'a> = <P::Kind as OptionalOutput>::Output<Option<P::Output<'a>>>;
            type Kind = P::Kind;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<Ctx>,
            ) -> ParserResult<Self::Output<'a>> {
                match self.p.parse(input, errs, ctx) {
                    Some((len, elem)) => Some((len, P::Kind::convert(Some(elem)))),
                    None => Some((0, P::Kind::convert(None))),
                }
            }
        }

        Optional { p: self }
    }

    #[inline(always)]
    fn opt_default<O>(self) -> impl for<'a> Parser<Ctx, Output<'a> = O, Kind = Self::Kind>
    where
        Self: Sized + for<'a> Parser<Ctx, Output<'a> = O>,
        O: Default,
    {
        struct OptDefault<P, O> {
            p: P,
            phantom: PhantomData<O>,
        }
        impl<P, Ctx, O> Parser<Ctx> for OptDefault<P, O>
        where
            P: for<'a> Parser<Ctx, Output<'a> = O>,
            O: Default,
        {
            type Output<'a> = O;
            type Kind = P::Kind;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<Ctx>,
            ) -> ParserResult<Self::Output<'a>> {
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
    fn drop(self) -> impl for<'a> Parser<Ctx, Output<'a> = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct Drop<P> {
            p: P,
        }
        impl<P, C> Parser<C> for Drop<P>
        where
            P: Parser<C>,
        {
            type Output<'a> = ();
            type Kind = Ignore;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let (len, _) = self.p.parse(input, errs, ctx)?;
                Some((len, ()))
            }
        }
        Drop { p: self }
    }

    #[inline(always)]
    fn keep(self) -> impl for<'a> Parser<Ctx, Output<'a> = Self::Output<'a>, Kind = Keep>
    where
        Self: Sized,
    {
        struct Drop<P> {
            p: P,
        }
        impl<P, C> Parser<C> for Drop<P>
        where
            P: Parser<C>,
        {
            type Output<'a> = P::Output<'a>;
            type Kind = Keep;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                self.p.parse(input, errs, ctx)
            }
        }
        Drop { p: self }
    }

    #[inline(always)]
    fn slice(self) -> impl for<'a> Parser<Ctx, Output<'a> = &'a str, Kind = Keep>
    where
        Self: Sized,
    {
        struct Slice<P> {
            p: P,
        }
        impl<P, C> Parser<C> for Slice<P>
        where
            P: Parser<C>,
        {
            type Output<'a> = &'a str;
            type Kind = Keep;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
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
    ) -> impl for<'a> Parser<
        Ctx,
        Output<'a> = <Self::Kind as OutputMode>::Output<P::Kind, Self::Output<'a>, P::Output<'a>>,
        Kind = <Self::Kind as OutputMode>::NextMode<P::Kind>,
    >
    where
        Self: Sized,
        P: Parser<Ctx>,
    {
        struct Then<P1, P2> {
            l: P1,
            r: P2,
        }

        impl<P1, P2, C> Parser<C> for Then<P1, P2>
        where
            P1: Parser<C>,
            P2: Parser<C>,
        {
            type Kind = <P1::Kind as OutputMode>::NextMode<P2::Kind>;
            type Output<'a> =
                <P1::Kind as OutputMode>::Output<P2::Kind, P1::Output<'a>, P2::Output<'a>>;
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

        Then { l: self, r: other }
    }

    #[inline(always)]
    fn with_context<'a, C>(
        self,
        ctx: Ctx,
    ) -> impl Parser<(), Output<'a> = Self::Output<'a>, Kind = Self::Kind>
    where
        Self: Sized,
    {
        struct WithContext<P, C> {
            p: P,
            c: C,
        }

        impl<P, C> Parser<()> for WithContext<P, C>
        where
            P: Parser<C>,
        {
            type Output<'a> = P::Output<'a>;
            type Kind = P::Kind;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                _ctx: Context<()>,
            ) -> ParserResult<Self::Output<'a>> {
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
    ) -> impl for<'a> Parser<Ctx, Output<'a> = Self::Output<'a>, Kind = Self::Kind>
    where
        Self: Sized,
    {
        struct Wrapped<P> {
            p: P,
            before: &'static str,
            after: &'static str,
        }

        impl<P, C> Parser<C> for Wrapped<P>
        where
            P: Parser<C>,
        {
            type Output<'a> = P::Output<'a>;
            type Kind = P::Kind;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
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
    fn lookahead(self) -> impl for<'a> Parser<Ctx, Output<'a> = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct Lookahead<P> {
            p: P,
        }
        impl<P, C> Parser<C> for Lookahead<P>
        where
            P: Parser<C>,
        {
            type Output<'a> = ();
            type Kind = Ignore;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let _ = self.p.parse(input, errs, ctx)?;
                Some((0, ()))
            }
        }

        Lookahead { p: self }
    }

    #[inline(always)]
    fn not(self) -> impl for<'a> Parser<Ctx, Output<'a> = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct Not<P> {
            p: P,
        }
        impl<P, C> Parser<C> for Not<P>
        where
            P: Parser<C>,
        {
            type Output<'a> = ();
            type Kind = Ignore;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let result = self.p.parse(input, errs, ctx);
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
    fn pad(self) -> impl for<'a> Parser<Ctx, Output<'a> = Self::Output<'a>, Kind = Self::Kind>
    where
        Self: Sized,
    {
        struct Pad<P> {
            elem: P,
        }

        impl<P, C> Parser<C> for Pad<P>
        where
            P: Parser<C>,
        {
            type Output<'a> = P::Output<'a>;

            type Kind = P::Kind;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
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

pub trait FixedLengthParser<C>: Parser<C> {
    fn parsed_len(&self) -> usize;

    #[inline(always)]
    fn lookbehind(self) -> impl for<'a> Parser<C, Output<'a> = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct Lookbehind<P> {
            p: P,
        }
        impl<P, C> Parser<C> for Lookbehind<P>
        where
            P: FixedLengthParser<C>,
        {
            type Output<'a> = ();
            type Kind = Ignore;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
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
    fn negative_lookbehind(self) -> impl for<'a> Parser<C, Output<'a> = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct NegativeLookbehind<P> {
            p: P,
        }
        impl<P, C> Parser<C> for NegativeLookbehind<P>
        where
            P: FixedLengthParser<C>,
        {
            type Output<'a> = ();
            type Kind = Ignore;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut ErrorStack,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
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
