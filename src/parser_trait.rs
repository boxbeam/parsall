use std::{
    fmt::{Debug, Display},
    marker::PhantomData,
    ops::Range,
    panic::Location,
};

use crate::{
    Format, Input, ParseError, ParserResult, Slice,
    chain::{Ignore, Keep, OptionalOutput, OutputMode},
    error::ErrorStack,
    format::{Text, Whitespace},
    parser_prims::Then,
    repeating::{Delimited, Optional, Repeat, RequireOne},
};

pub fn parser_fn<'a, F, C, T, K>(f: F) -> impl Parser<'a, C, Output = T, Kind = K>
where
    F: FnMut(Input<'a, C::Input>, &mut ErrorStack, &C::Context) -> ParserResult<T>,
    T: 'a,
    K: OutputMode,
    C: Format,
{
    struct FnParser<F, K> {
        f: F,
        phantom: PhantomData<K>,
    }

    impl<'a, F, C, T, K> Parser<'a, C> for FnParser<F, K>
    where
        F: FnMut(Input<'a, C::Input>, &mut ErrorStack, &C::Context) -> ParserResult<T>,
        T: 'a,
        K: OutputMode,
        C: Format,
    {
        type Output = T;
        type Kind = K;

        fn parse(
            &mut self,
            input: Input<'a, C::Input>,
            errs: &mut ErrorStack,
            ctx: &C::Context,
        ) -> ParserResult<Self::Output> {
            (self.f)(input, errs, ctx)
        }
    }

    FnParser {
        f,
        phantom: PhantomData,
    }
}

pub trait Parser<'a, C = Text>
where
    C: Format,
{
    type Output: 'a;
    type Kind: OutputMode;

    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        errs: &mut ErrorStack,
        ctx: &C::Context,
    ) -> ParserResult<Self::Output>;

    fn try_match(
        &mut self,
        input: &'a C::Input,
    ) -> Result<Self::Output, Vec<(String, Range<usize>)>>
    where
        C::Context: Default,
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
        input: &'a C::Input,
    ) -> Result<Self::Output, Vec<(String, Range<usize>)>>
    where
        C::Context: Default,
        C::Input: AsRef<[u8]>,
    {
        let input = Input { src: input, cur: 0 };
        let mut ctx = Default::default();
        let mut errs = ErrorStack::new();
        match self.parse(input, &mut errs, &mut ctx) {
            Some((len, e)) if len == input.bytes().len() => Ok(e),
            _ => Err(errs.iter().collect()),
        }
    }

    #[inline(always)]
    fn silent(self) -> impl Parser<'a, C, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
    {
        crate::Silent(self)
    }

    #[inline(always)]
    fn label(
        mut self,
        label: &'static str,
    ) -> impl Parser<'a, C, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
    {
        parser_fn(move |input, errs, ctx| {
            let begin_cur = input.cur;
            let errs_start = errs.total_pushed();
            let result = self.parse(input, errs, ctx);
            errs.label(begin_cur, errs_start, label);
            result
        })
    }

    #[inline(always)]
    fn with_context(
        mut self,
        f: impl Fn(&C::Context) -> C::Context,
    ) -> impl Parser<'a, C, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
    {
        parser_fn(move |input, errs, ctx| {
            let ctx = f(ctx);
            self.parse(input, errs, &ctx)
        })
    }

    #[track_caller]
    fn dbg(mut self) -> impl Parser<'a, C, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
        Self::Output: Debug,
    {
        let location = Location::caller();
        parser_fn(move |input, errs, ctx| {
            let location = format!(
                "[{}:{}:{}]",
                location.file(),
                location.line(),
                location.column()
            );
            let err_count = errs.len();
            let val = self.parse(input, errs, ctx);
            if let Some((len, val)) = val {
                let range = input.cur..input.cur + len;
                println!("{location} ({range:?}): {val:?}",);
                Some((len, val))
            } else {
                let range = input.cur..errs.current_deepest().max(input.cur);
                let errs = (err_count..errs.len())
                    .flat_map(|i| errs.get(i))
                    .map(|(e, _)| e)
                    .reduce(|a, b| format!("{a}\n  {b}"));
                if let Some(errs) = errs {
                    println!("{location} ({range:?}) encountered errors:\n  {errs}",);
                } else {
                    println!("{location} ({range:?}): failed to parse");
                };
                None
            }
        })
    }

    #[inline(always)]
    /// Repeats a pattern a certain number of times. This is greedy, in other
    /// words, it repeats the pattern as many times as it can until it finds
    /// something that can't match the pattern. It requires at least one match,
    /// use `rep_opt()` for something that can have no matches. Use `rep_n(usize)`
    /// if you need it to repeat a specific number of times. Collect the output
    /// of this with `collect()` to turn it into a `Vec<>`.
    fn rep(self) -> Repeat<Self, C, RequireOne>
    where
        Self: Sized,
    {
        Repeat {
            parser: self,
            phantom: PhantomData,
            bound: RequireOne,
        }
    }

    #[inline(always)]
    /// Repeats a pattern, allowing no matches. Similar to `rep()`, except
    /// no matches are allowed.
    fn rep_opt(self) -> Repeat<Self, C, Optional>
    where
        Self: Sized,
    {
        Repeat {
            parser: self,
            phantom: PhantomData,
            bound: Optional,
        }
    }

    #[inline(always)]
    /// Repeats a pattern a specified number of times. Similar to
    /// `rep()`, but you can specify the number of times it repeats.
    fn rep_n(self, n: usize) -> Repeat<Self, C, usize>
    where
        Self: Sized,
    {
        Repeat {
            parser: self,
            phantom: PhantomData,
            bound: n,
        }
    }

    #[inline(always)]
    /// Allows matching a different parser. Take, for example,
    /// ```
    /// Rule { RandomParser.or(OtherParser) }
    /// ```
    /// This would match either `RandomRule` or `OtherRule`. I think
    /// it's pretty self-descriptive.
    fn or<P>(mut self, mut other: P) -> impl Parser<'a, C, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
        P: Parser<'a, C, Output = Self::Output>,
    {
        parser_fn(move |input, errs, ctx| {
            self.parse(input, errs, ctx)
                .or_else(|| other.parse(input, errs, ctx))
        })
    }

    #[inline(always)]
    /// Applies a function to the output of a parser. Useful for converting
    /// between types.
    fn map<F, V>(mut self, f: F) -> impl Parser<'a, C, Output = V, Kind = Keep>
    where
        Self: Sized,
        F: Fn(Self::Output) -> V,
        V: 'a,
    {
        parser_fn(move |input, errs, ctx| {
            self.parse(input, errs, ctx).map(|(len, val)| (len, f(val)))
        })
    }

    #[inline(always)]
    fn try_map<F, V, E>(mut self, f: F) -> impl Parser<'a, C, Output = V, Kind = Self::Kind>
    where
        Self: Sized,
        F: Fn(Self::Output) -> Result<V, E>,
        E: Display + 'static,
        V: 'a,
    {
        parser_fn(move |input, errs, ctx| {
            let (len, val) = self.parse(input, errs, ctx)?;
            match f(val) {
                Ok(v) => Some((len, v)),
                Err(e) => {
                    errs.error(e, input.cur..input.cur + len);
                    None
                }
            }
        })
    }

    #[inline(always)]
    /// Marks a rule as optional. It's not required to be there,
    /// and it returns an `Option<RuleReturnType>`.
    fn opt(
        mut self,
    ) -> impl Parser<
        'a,
        C,
        Output = <Self::Kind as OptionalOutput>::Output<Option<Self::Output>>,
        Kind = Self::Kind,
    >
    where
        Self: Sized,
        Self::Kind: OptionalOutput,
    {
        parser_fn(move |input, errs, ctx| match self.parse(input, errs, ctx) {
            Some((len, elem)) => Some((len, Self::Kind::convert(Some(elem)))),
            None => Some((0, Self::Kind::convert(None))),
        })
    }

    #[inline(always)]
    fn opt_default<O>(mut self) -> impl Parser<'a, C, Output = O, Kind = Self::Kind>
    where
        Self: Sized + Parser<'a, C, Output = O>,
        O: Default + 'a,
    {
        parser_fn(move |input, errs, ctx| match self.parse(input, errs, ctx) {
            Some((len, val)) => Some((len, val)),
            None => Some((0, O::default())),
        })
    }

    #[inline(always)]
    /// Silences the output of a parser. Useful for situations like
    /// ```
    /// @var = (SomeParser, Sep.drop())
    /// ```
    /// `.drop()` is required on Sep, otherwise it'll return a tuple.
    fn drop(mut self) -> impl Parser<'a, C, Output = (), Kind = Ignore>
    where
        Self: Sized,
    {
        parser_fn(move |input, errs, ctx| {
            let (len, _) = self.parse(input, errs, ctx)?;
            Some((len, ()))
        })
    }

    #[inline(always)]
    fn keep(mut self) -> impl Parser<'a, C, Output = Self::Output, Kind = Keep>
    where
        Self: Sized,
    {
        parser_fn(move |input, errs, ctx| self.parse(input, errs, ctx))
    }

    #[inline(always)]
    /// Discards the output of a parser and instead returns the text the parser
    /// parsed as a `&str`.
    fn slice(self) -> impl Parser<'a, C, Output = &'a C::Input, Kind = Keep>
    where
        Self: Sized,
        C::Input: Slice + 'a,
    {
        let mut dropped = self.drop();
        parser_fn(move |input, errs, ctx| {
            let (len, _) = dropped.parse(input, errs, ctx)?;
            let slice = input.src.slice_from(input.cur).slice_to(len);
            Some((len, slice))
        })
    }

    #[inline(always)]
    /// Matches a list of items, deliminated by a deliminator. If you're unfamiliar,
    /// a deliminator is something that seperates items of a list, such as a comma.
    fn delim_by<Delim>(self, delim: Delim) -> Delimited<Self, Delim, C, true>
    where
        Self: Sized,
    {
        Delimited {
            elem: self,
            delim,
            format: PhantomData,
        }
    }

    #[inline(always)]
    /// Similar to `delim_by(...)`, but allows no matches.
    fn delim_by_opt<Delim>(self, delim: Delim) -> Delimited<Self, Delim, C, false>
    where
        Self: Sized,
    {
        Delimited {
            elem: self,
            delim,
            format: PhantomData,
        }
    }

    #[inline(always)]
    fn then<P>(
        self,
        other: P,
    ) -> impl Parser<
        'a,
        C,
        Output = <Self::Kind as OutputMode>::Output<P::Kind, Self::Output, P::Output>,
        Kind = <Self::Kind as OutputMode>::NextMode<P::Kind>,
    >
    where
        Self: Sized,
        P: Parser<'a, C>,
    {
        Then { l: self, r: other }
    }

    #[inline(always)]
    /// Wraps a statement between two strings. Lemme explain
    /// ```
    /// Rule { "(", MyParser, ")" }
    /// ```
    /// would be equivelent to
    /// ```
    /// Rule { MyParser.wrap("(", ")") }
    /// ```
    fn wrap(
        mut self,
        mut before: &'static str,
        mut after: &'static str,
    ) -> impl Parser<'a, C, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
        C: Format<Input = str>,
    {
        parser_fn(move |input, errs, ctx| {
            Parser::<C>::parse(&mut before, input, errs, ctx)?;
            let (len, val) = self.parse(input.skip(before.len()), errs, ctx)?;
            Parser::<C>::parse(&mut after, input.skip(before.len() + len), errs, ctx)?;
            Some((before.len() + after.len() + len, val))
        })
    }

    #[inline(always)]
    fn peek(mut self) -> impl Parser<'a, C, Output = (), Kind = Ignore>
    where
        Self: Sized,
    {
        parser_fn(move |input, errs, ctx| {
            let _ = self.parse(input, errs, ctx)?;
            Some((0, ()))
        })
    }

    #[inline(always)]
    /// Asserts that a pattern is not present. Useful to end a pattern
    /// when something is hit. This is a lookahead function. In other
    /// words, it doesn't advance the parser forward.
    fn not(mut self) -> impl Parser<'a, C, Output = (), Kind = Ignore>
    where
        Self: Sized,
    {
        parser_fn(move |input, errs, ctx| {
            let deepest = errs.current_deepest();

            // Filter out all errors
            errs.set_deepest(usize::MAX);
            let result = self.parse(input, errs, ctx);
            errs.set_deepest(deepest);

            if result.is_some() {
                errs.error(ParseError::UnexpectedToken, input.cur..input.cur);
                None
            } else {
                Some((0, ()))
            }
        })
    }

    #[inline(always)]
    /// Allows any number of `Sep` (tabs, spaces, etc.) in front of and behind the
    /// pattern.
    fn pad(mut self) -> impl Parser<'a, C, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
        C: Whitespace,
    {
        parser_fn(move |input, errs, ctx| {
            let mut pad = C::Whitespace::default();

            let (mut offset, _) = pad.parse(input, errs, ctx)?;
            let (len, val) = self.parse(input.skip(offset), errs, ctx)?;
            offset += len;
            let (len, _) = pad.parse(input.skip(offset), errs, ctx)?;
            offset += len;
            Some((offset, val))
        })
    }

    #[inline(always)]
    fn surround(
        mut self,
        mut other: impl Parser<'a, C>,
    ) -> impl Parser<'a, C, Output = Self::Output, Kind = Self::Kind>
    where
        Self: Sized,
    {
        parser_fn(move |input, errs, ctx| {
            let (mut offset, _) = other.parse(input, errs, ctx)?;
            let (len, val) = self.parse(input.skip(offset), errs, ctx)?;
            offset += len;
            let (len, _) = other.parse(input.skip(offset), errs, ctx)?;
            offset += len;
            Some((offset, val))
        })
    }
}

pub trait FixedLengthParser<'a, C>: Parser<'a, C>
where
    C: Format,
{
    fn parsed_len(&self) -> usize;

    #[inline(always)]
    fn peek_behind(self) -> impl Parser<'a, C, Output = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct Lookbehind<P> {
            p: P,
        }
        impl<'a, P, C> Parser<'a, C> for Lookbehind<P>
        where
            P: FixedLengthParser<'a, C>,
            C: Format,
        {
            type Output = ();
            type Kind = Ignore;

            fn parse(
                &mut self,
                input: Input<'a, C::Input>,
                errs: &mut ErrorStack,
                ctx: &C::Context,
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
    fn not_behind(self) -> impl Parser<'a, C, Output = (), Kind = Ignore>
    where
        Self: Sized,
    {
        struct NegativeLookbehind<P> {
            p: P,
        }
        impl<'a, P, C> Parser<'a, C> for NegativeLookbehind<P>
        where
            P: FixedLengthParser<'a, C>,
            C: Format,
        {
            type Output = ();
            type Kind = Ignore;

            fn parse(
                &mut self,
                input: Input<'a, C::Input>,
                errs: &mut ErrorStack,
                ctx: &C::Context,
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
