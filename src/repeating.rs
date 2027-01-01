use std::{
    fmt::{Display, Write},
    marker::PhantomData,
    ops::RangeInclusive,
};

use crate::{
    Format, Input, ParserResult,
    chain::{Ignore, Keep},
    error::ErrorStack,
    parser_trait::{Parser, parser_fn},
};

pub trait RepeatBound {
    fn required(&self) -> bool;
    fn min(&self) -> usize;
    fn max(&self) -> usize;
}

impl RepeatBound for usize {
    fn min(&self) -> usize {
        *self
    }

    fn max(&self) -> usize {
        *self
    }

    fn required(&self) -> bool {
        *self > 0
    }
}

pub struct RequireOne;

impl RepeatBound for RequireOne {
    fn min(&self) -> usize {
        1
    }

    fn max(&self) -> usize {
        usize::MAX
    }

    fn required(&self) -> bool {
        true
    }
}

pub struct Optional;

impl RepeatBound for Optional {
    fn min(&self) -> usize {
        0
    }

    fn max(&self) -> usize {
        usize::MAX
    }

    fn required(&self) -> bool {
        false
    }
}

impl RepeatBound for RangeInclusive<usize> {
    fn required(&self) -> bool {
        *self.start() > 0
    }

    fn min(&self) -> usize {
        *self.start()
    }

    fn max(&self) -> usize {
        *self.end()
    }
}

pub struct Repeat<P, Format, Bound: RepeatBound> {
    pub(crate) parser: P,
    pub(crate) phantom: PhantomData<(Format, Bound)>,
    pub(crate) bound: Bound,
}

impl<'a, P, C, Bound> Parser<'a, C> for Repeat<P, C, Bound>
where
    P: Parser<'a, C>,
    C: Format,
    Bound: RepeatBound,
{
    type Output = ();
    type Kind = Ignore;

    fn parse(
        &mut self,
        input: Input<'a, C::Input>,
        errs: &mut ErrorStack,
        ctx: &C::Context,
    ) -> ParserResult<Self::Output> {
        let mut offset = 0;
        if self.bound.required() {
            let (len, _) = self.parser.parse(input, errs, ctx)?;
            offset += len;
        }
        while let Some((len, _)) = self.parser.parse(input.skip(offset), errs, ctx) {
            offset += len;
        }
        Some((offset, ()))
    }
}

impl<'a, P, C, Bound> Repeat<P, C, Bound>
where
    P: Parser<'a, C>,
    C: Format,
    Bound: RepeatBound,
{
    fn fold<Coll, F>(
        mut self,
        init: Coll,
        mut combine: F,
    ) -> impl Parser<'a, C, Output = Coll, Kind = Keep>
    where
        F: FnMut(Coll, P::Output) -> Coll,
        Coll: Clone + 'a,
    {
        parser_fn(move |input, errs, ctx| {
            let mut init = init.clone();
            let mut offset = 0;
            let mut count = 0;

            if self.bound.required() {
                let (len, val) = self.parser.parse(input, errs, ctx)?;
                count += 1;
                offset += len;
                init = combine(init, val);
            }
            while let Some((len, val)) = self.parser.parse(input.skip(offset), errs, ctx)
                && count < self.bound.max()
            {
                count += 1;
                offset += len;
                init = combine(init, val);
            }
            if count < self.bound.min() {
                None
            } else {
                Some((offset, init))
            }
        })
    }

    pub fn fold_mut<Coll, F>(
        self,
        init: Coll,
        mut combine: F,
    ) -> impl Parser<'a, C, Output = Coll, Kind = Keep>
    where
        F: FnMut(&mut Coll, P::Output),
        Coll: Clone + 'a,
    {
        self.fold(init, move |mut l, r| {
            combine(&mut l, r);
            l
        })
    }

    pub fn collect<Coll>(mut self) -> impl Parser<'a, C, Output = Coll, Kind = Keep>
    where
        Coll: FromIterator<P::Output> + 'a,
    {
        struct ParserIter<'src, 'p, P, C, Bound>
        where
            C: Format,
        {
            offset: &'p mut usize,
            ctx: &'p C::Context,
            input: Input<'src, C::Input>,
            errs: &'p mut ErrorStack,
            parser: &'p mut P,
            count: &'p mut usize,
            bound: &'p Bound,
        }

        impl<'src, 'p, P, C, Bound> Iterator for ParserIter<'src, 'p, P, C, Bound>
        where
            P: Parser<'src, C>,
            C: Format,
            Bound: RepeatBound,
        {
            type Item = P::Output;

            fn next(&mut self) -> Option<Self::Item> {
                if *self.count >= self.bound.max() {
                    return None;
                }
                let (len, elem) =
                    self.parser
                        .parse(self.input.skip(*self.offset), self.errs, self.ctx)?;
                *self.count += 1;
                *self.offset += len;
                Some(elem)
            }
        }

        parser_fn(move |input, errs, ctx| {
            if self.bound.required() {
                let (mut offset, first) = self.parser.parse(input, errs, ctx)?;
                let mut count = 1;
                let iter = ParserIter {
                    offset: &mut offset,
                    input,
                    errs,
                    parser: &mut self.parser,
                    ctx,
                    count: &mut count,
                    bound: &self.bound,
                };
                let collected = std::iter::once(first).chain(iter).collect();

                if count < self.bound.min() {
                    return None;
                } else {
                    Some((offset, collected))
                }
            } else {
                let mut offset = 0;
                let mut count = 0;
                let iter = ParserIter {
                    offset: &mut offset,
                    input,
                    errs,
                    parser: &mut self.parser,
                    ctx,
                    count: &mut count,
                    bound: &self.bound,
                };
                let collected = iter.collect();

                if count < self.bound.min() {
                    return None;
                } else {
                    Some((offset, collected))
                }
            }
        })
    }

    pub fn drop(self) -> impl Parser<'a, C, Output = (), Kind = Ignore> {
        self.fold((), |_, _| {}).drop()
    }
}

impl<'a, P, C> Repeat<P, C, RequireOne>
where
    P: Parser<'a, C>,
    C: Format,
{
    pub fn opt(self) -> Repeat<P, C, Optional> {
        Repeat {
            parser: self.parser,
            phantom: PhantomData,
            bound: Optional,
        }
    }

    pub fn reduce<F>(mut self, mut f: F) -> impl Parser<'a, C, Output = P::Output, Kind = Keep>
    where
        F: FnMut(P::Output, P::Output) -> P::Output,
    {
        parser_fn(move |input, errs, ctx| {
            let (mut offset, mut l) = self.parser.parse(input, errs, ctx)?;
            while let Some((len, r)) = self.parser.parse(input.skip(offset), errs, ctx) {
                offset += len;
                l = f(l, r);
            }
            Some((offset, l))
        })
    }
}

pub struct Delimited<Elem, Delim, C, const REQUIRED: bool> {
    pub(crate) elem: Elem,
    pub(crate) delim: Delim,
    pub(crate) format: PhantomData<C>,
}

impl<'a, Elem, Delim, C, const REQUIRED: bool> Parser<'a, C> for Delimited<Elem, Delim, C, REQUIRED>
where
    Elem: Parser<'a, C>,
    Delim: Parser<'a, C>,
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
        let mut offset = 0;
        match self.elem.parse(input, errs, ctx) {
            Some((len, _)) => offset += len,
            None if REQUIRED => return None,
            _ => return Some((0, ())),
        }
        while let Some((delim_len, _)) = self.delim.parse(input.skip(offset), errs, ctx) {
            let Some((elem_len, _)) = self.elem.parse(input, errs, ctx) else {
                break;
            };
            offset += delim_len + elem_len;
        }
        Some((offset, ()))
    }
}

impl<'a, Elem, Delim, C, const REQUIRED: bool> Delimited<Elem, Delim, C, REQUIRED>
where
    Elem: Parser<'a, C>,
    Delim: Parser<'a, C>,
    C: Format,
{
    pub fn collect<Coll>(mut self) -> impl Parser<'a, C, Output = Coll, Kind = Keep>
    where
        Coll: FromIterator<Elem::Output> + 'a,
    {
        struct DelimParserIter<'src, 'p, Elem, Delim, C>
        where
            C: Format,
        {
            input: Input<'src, C::Input>,
            errs: &'p mut ErrorStack,
            offset: &'p mut usize,
            elem: &'p mut Elem,
            delim: &'p mut Delim,
            ctx: &'p C::Context,
        }

        impl<'src, 'p, Elem, Delim, C> Iterator for DelimParserIter<'src, 'p, Elem, Delim, C>
        where
            Elem: Parser<'src, C>,
            Delim: Parser<'src, C>,
            C: Format,
        {
            type Item = Elem::Output;

            fn next(&mut self) -> Option<Self::Item> {
                let input = self.input.skip(*self.offset);
                let (delim_len, _) = self.delim.parse(input, self.errs, self.ctx)?;
                let (elem_len, elem) =
                    self.elem
                        .parse(input.skip(delim_len), self.errs, self.ctx)?;
                *self.offset += delim_len + elem_len;
                Some(elem)
            }
        }

        parser_fn(move |input, errs, ctx| {
            let (mut offset, elem) = match self.elem.parse(input, errs, ctx) {
                Some(elem) => elem,
                None if REQUIRED => return None,
                None => return Some((0, Coll::from_iter(std::iter::empty()))),
            };

            let iter = DelimParserIter {
                input,
                errs,
                offset: &mut offset,
                elem: &mut self.elem,
                delim: &mut self.delim,
                ctx,
            };

            let val = std::iter::once(elem).chain(iter).collect();
            Some((offset, val))
        })
    }

    pub fn join(mut self) -> impl Parser<'a, C, Output = String, Kind = Keep>
    where
        Elem::Output: Display,
        Delim::Output: Display,
    {
        parser_fn(move |input, errs, ctx| {
            let mut buf = String::new();
            let mut offset = 0;
            match self.elem.parse(input, errs, ctx) {
                Some((len, elem)) => {
                    offset += len;
                    if let Err(e) = write!(buf, "{elem}") {
                        errs.error(e, input.cur..input.cur);
                    };
                }
                None if REQUIRED => return None,
                _ => return Some((0, buf)),
            }
            while let Some((delim_len, delim)) = self.delim.parse(input.skip(offset), errs, ctx) {
                let Some((elem_len, elem)) = self.elem.parse(input, errs, ctx) else {
                    break;
                };
                offset += delim_len + elem_len;
                if let Err(e) = write!(buf, "{delim}{elem}") {
                    errs.error(e, input.cur..input.cur);
                };
            }
            Some((offset, buf))
        })
    }
}

impl<'a, Elem, Delim, C> Delimited<Elem, Delim, C, true>
where
    Elem: Parser<'a, C>,
    Delim: Parser<'a, C>,
    C: Format,
{
    pub fn opt(self) -> Delimited<Elem, Delim, C, false> {
        Delimited {
            elem: self.elem,
            delim: self.delim,
            format: PhantomData,
        }
    }

    pub fn reduce<F>(mut self, mut f: F) -> impl Parser<'a, C, Output = Elem::Output, Kind = Keep>
    where
        F: FnMut(Elem::Output, Delim::Output, Elem::Output) -> Elem::Output,
    {
        parser_fn(move |input, errs, ctx| {
            let (mut offset, mut val) = self.elem.parse(input, errs, ctx)?;
            while let Some((delim_len, delim)) = self.delim.parse(input.skip(offset), errs, ctx) {
                let Some((elem_len, elem)) =
                    self.elem.parse(input.skip(offset + delim_len), errs, ctx)
                else {
                    break;
                };
                offset += delim_len + elem_len;
                val = f(val, delim, elem);
            }
            Some((offset, val))
        })
    }

    pub fn fold<T, I, F>(
        mut self,
        init: I,
        mut func: F,
    ) -> impl Parser<'a, C, Output = T, Kind = Keep>
    where
        I: Fn(Elem::Output) -> T,
        F: FnMut(T, Delim::Output, Elem::Output) -> T,
        T: 'a,
    {
        parser_fn(move |input, errs, ctx| {
            let (mut offset, val) = self.elem.parse(input, errs, ctx)?;
            let mut val = init(val);

            while let Some((delim_len, delim)) = self.delim.parse(input.skip(offset), errs, ctx) {
                let Some((elem_len, elem)) =
                    self.elem.parse(input.skip(offset + delim_len), errs, ctx)
                else {
                    break;
                };
                offset += delim_len + elem_len;
                val = func(val, delim, elem);
            }
            Some((offset, val))
        })
    }
}
