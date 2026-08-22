use std::{fmt::Display, io::Write, marker::PhantomData, ops::Range};

use crate::{
    Context, ErrorLocation, Input, ParseError, ParserResult,
    error::{ErrorCell, ErrorHandler},
    output::{Collector, DelimitedCollector, Ignore, Keep, OptionalOutput, OutputMode},
};

pub trait Parser<Ctx = ()> {
    type Output<'a>;
    type Kind: OutputMode;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        errs: impl ErrorHandler,
        ctx: Context<Ctx>,
    ) -> ParserResult<Self::Output<'a>>;

    #[inline(always)]
    fn try_match<'a>(&mut self, input: &'a str) -> Result<Self::Output<'a>, Option<String>>
    where
        Ctx: Default,
    {
        let input = Input { src: input, cur: 0 };
        let mut ctx = Default::default();
        let errs = ErrorCell::new();
        match self.parse(input, &errs, &mut ctx) {
            Some((_, e)) => Ok(e),
            None => Err(errs.display()),
        }
    }

    #[inline(always)]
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
            let result = self.try_match(&line);
            println!("\n{result:?}");
            print!("\n> ");
            std::io::stdout().flush().unwrap();
        }
        std::process::exit(0);
    }

    #[inline(always)]
    fn rep<Coll, K>(
        self,
        coll: Coll,
    ) -> impl for<'a> Parser<Ctx, Output<'a> = <Coll as Collector<Self::Output<'a>>>::Container, Kind = K>
    where
        Self: Sized,
        Coll: for<'a> Collector<Self::Output<'a>, Kind = K>,
        K: OutputMode,
    {
        struct Repeat<P, Coll, K> {
            p: P,
            coll: Coll,
            phantom: PhantomData<K>,
        }

        impl<P, C, Coll, K> Parser<C> for Repeat<P, Coll, K>
        where
            P: Parser<C>,
            Coll: for<'a> Collector<P::Output<'a>, Kind = K>,
            K: OutputMode,
        {
            type Kind = K;
            type Output<'a> = <Coll as Collector<P::Output<'a>>>::Container;
            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: impl ErrorHandler,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let (mut offset, _first) = self.p.parse(input, errs.clone(), ctx)?;
                let mut elems = Coll::Container::default();
                while let Some((len, elem)) = self.p.parse(input.skip(offset), errs.clone(), ctx) {
                    offset += len;
                    self.coll.consume(&mut elems, elem);
                }
                Some((offset, elems))
            }
        }

        Repeat {
            p: self,
            coll,
            phantom: PhantomData,
        }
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
                errs: impl ErrorHandler,
                ctx: Context<C>,
            ) -> ParserResult<P1::Output<'a>> {
                let parsed = self.l.parse(input, errs.clone(), ctx);
                if parsed.is_some() {
                    return parsed;
                }
                self.r.parse(input, errs, ctx)
            }
        }

        Or { l: self, r: other }
    }

    #[inline(always)]
    fn map<F, V>(self, f: F) -> impl for<'a> Parser<Ctx, Output<'a> = V, Kind = Keep>
    where
        Self: Sized,
        F: for<'a> Fn(Self::Output<'a>) -> V,
    {
        struct Map<P, F> {
            p: P,
            f: F,
        }

        impl<P, F, V, C> Parser<C> for Map<P, F>
        where
            P: Parser<C>,
            F: for<'a> Fn(P::Output<'a>) -> V,
        {
            type Kind = Keep;
            type Output<'a> = V;
            fn parse(
                &mut self,
                input: Input,
                errs: impl ErrorHandler,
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
                errs: impl ErrorHandler,
                ctx: Context<C>,
            ) -> ParserResult<V> {
                let (len, result) = self.p.parse(input, errs.clone(), ctx)?;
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
                errs: impl ErrorHandler,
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
                errs: impl ErrorHandler,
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
                errs: impl ErrorHandler,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let (len, _) = self.p.parse(input, errs, ctx)?;
                Some((len, ()))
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
                errs: impl ErrorHandler,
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
    fn delim_by<P, Coll, K>(
        self,
        delim: P,
        collect: Coll,
    ) -> impl for<'a> Parser<
        Ctx,
        Output<'a> = <Coll as DelimitedCollector<Self::Output<'a>, P::Output<'a>>>::Container,
        Kind = K,
    >
    where
        P: Parser<Ctx>,
        Self: Sized,
        Coll: for<'a> DelimitedCollector<Self::Output<'a>, P::Output<'a>, Kind = K>,
        K: OutputMode,
    {
        struct DelimBy<P1, P2, Coll, K> {
            elem: P1,
            delim: P2,
            coll: Coll,
            phantom: PhantomData<K>,
        }

        impl<P1, P2, Coll, C, K> Parser<C> for DelimBy<P1, P2, Coll, K>
        where
            P1: Parser<C>,
            P2: Parser<C>,
            Coll: for<'a> DelimitedCollector<P1::Output<'a>, P2::Output<'a>, Kind = K>,
            K: OutputMode,
        {
            type Output<'a> =
                <Coll as DelimitedCollector<P1::Output<'a>, P2::Output<'a>>>::Container;
            type Kind = K;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: impl ErrorHandler,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let (mut offset, first) = self.elem.parse(input, errs.clone(), ctx)?;
                let mut container = self.coll.from(first);
                while let Some((delim_len, delim)) =
                    self.delim.parse(input.skip(offset), errs.clone(), ctx)
                {
                    match self
                        .elem
                        .parse(input.skip(offset + delim_len), errs.clone(), ctx)
                    {
                        Some((elem_len, next)) => {
                            offset += delim_len + elem_len;
                            container = self.coll.consume(container, delim, next);
                        }
                        None => break,
                    }
                }
                Some((offset, container))
            }
        }

        DelimBy {
            elem: self,
            delim,
            coll: collect,
            phantom: PhantomData,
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
                errs: impl ErrorHandler,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let (l_len, l_val) = self.l.parse(input, errs.clone(), ctx)?;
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
                errs: impl ErrorHandler,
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
                errs: impl ErrorHandler,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                Parser::parse(&mut self.before, input, errs.clone(), &mut ())?;
                let (len, val) = self
                    .p
                    .parse(input.skip(self.before.len()), errs.clone(), ctx)?;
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
                errs: impl ErrorHandler,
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
                errs: impl ErrorHandler,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let result = self.p.parse(input, errs.clone(), ctx);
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
    fn pad<P>(
        self,
        pad: P,
    ) -> impl for<'a> Parser<Ctx, Output<'a> = Self::Output<'a>, Kind = Self::Kind>
    where
        P: Parser<Ctx>,
        Self: Sized,
    {
        struct Pad<P1, P2> {
            elem: P1,
            pad: P2,
        }
        impl<P1, P2, C> Parser<C> for Pad<P1, P2>
        where
            P1: Parser<C>,
            P2: Parser<C>,
        {
            type Output<'a> = P1::Output<'a>;

            type Kind = P1::Kind;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: impl ErrorHandler,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let (len, _) = self.pad.parse(input, errs.clone(), ctx)?;
                let mut offset = len;
                let (len, val) = self.elem.parse(input.skip(offset), errs.clone(), ctx)?;
                offset += len;
                let (len, _) = self.pad.parse(input.skip(offset), errs, ctx)?;
                offset += len;
                Some((offset, val))
            }
        }

        Pad { elem: self, pad }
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
                errs: impl ErrorHandler,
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
                errs: impl ErrorHandler,
                ctx: Context<C>,
            ) -> ParserResult<Self::Output<'a>> {
                let new_input = Input {
                    src: input.src,
                    cur: input.cur - self.p.parsed_len(),
                };
                let result = self.p.parse(new_input, errs.clone(), ctx);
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
