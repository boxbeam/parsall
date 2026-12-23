use std::{
    fmt::{Display, Write},
    marker::PhantomData,
};

use crate::{
    Input,
    error::ErrorStack,
    output::{Ignore, Keep},
    parser_trait::{Parser, parser_fn},
    prelude::ParserResult,
};

pub struct Repeat<P, const REQUIRED: bool> {
    pub(crate) parser: P,
}

impl<'a, P, const REQUIRED: bool> Parser<'a> for Repeat<P, REQUIRED>
where
    P: Parser<'a>,
{
    type Output = ();
    type Kind = Ignore;

    fn parse(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        ctx: crate::prelude::Context<()>,
    ) -> ParserResult<Self::Output> {
        let mut offset = 0;
        if REQUIRED {
            let (len, _) = self.parser.parse(input, errs, ctx)?;
            offset += len;
        }
        while let Some((len, _)) = self.parser.parse(input.skip(offset), errs, ctx) {
            offset += len;
        }
        Some((offset, ()))
    }
}

impl<'a, P, const REQUIRED: bool> Repeat<P, REQUIRED>
where
    P: Parser<'a>,
{
    fn fold<C, F>(mut self, init: C, mut combine: F) -> impl Parser<'a, Output = C, Kind = Keep>
    where
        F: FnMut(C, P::Output) -> C,
        C: Clone + 'a,
    {
        parser_fn(move |input, errs, ctx| {
            let mut init = init.clone();
            let mut offset = 0;

            if REQUIRED {
                let (len, val) = self.parser.parse(input, errs, ctx)?;
                offset += len;
                init = combine(init, val);
            }
            while let Some((len, val)) = self.parser.parse(input.skip(offset), errs, ctx) {
                offset += len;
                init = combine(init, val);
            }
            Some((offset, init))
        })
    }

    pub fn fold_mut<C, F>(self, init: C, mut combine: F) -> impl Parser<'a, Output = C, Kind = Keep>
    where
        F: FnMut(&mut C, P::Output),
        C: Clone + 'a,
    {
        self.fold(init, move |mut l, r| {
            combine(&mut l, r);
            l
        })
    }

    pub fn collect<C>(mut self) -> impl Parser<'a, Output = C, Kind = Keep>
    where
        C: FromIterator<P::Output> + 'a,
    {
        struct ParserIter<'src, 'p, P> {
            offset: &'p mut usize,
            input: Input<'src>,
            errs: &'p mut ErrorStack,
            parser: &'p mut P,
            phantom: PhantomData<&'src ()>,
        }

        impl<'src, 'p, P> Iterator for ParserIter<'src, 'p, P>
        where
            P: Parser<'src>,
        {
            type Item = P::Output;

            fn next(&mut self) -> Option<Self::Item> {
                let (len, elem) = self.parser.parse(self.input, self.errs, &mut ())?;
                self.input = self.input.skip(len);
                *self.offset += len;
                Some(elem)
            }
        }

        parser_fn(move |input, errs, ctx| {
            if REQUIRED {
                let (mut offset, first) = self.parser.parse(input, errs, ctx)?;
                let iter = ParserIter {
                    offset: &mut offset,
                    input,
                    errs,
                    parser: &mut self.parser,
                    phantom: PhantomData,
                };
                let collected = std::iter::once(first).chain(iter).collect();
                Some((offset, collected))
            } else {
                let mut offset = 0;
                let iter = ParserIter {
                    offset: &mut offset,
                    input,
                    errs,
                    parser: &mut self.parser,
                    phantom: PhantomData,
                };
                let collected = iter.collect();
                Some((offset, collected))
            }
        })
    }

    pub fn drop(self) -> impl Parser<'a, Output = (), Kind = Ignore> {
        self.fold((), |_, _| {}).drop()
    }
}

impl<'a, P> Repeat<P, true>
where
    P: Parser<'a>,
{
    pub fn opt(self) -> Repeat<P, false> {
        Repeat {
            parser: self.parser,
        }
    }

    pub fn reduce<F>(mut self, mut f: F) -> impl Parser<'a, Output = P::Output, Kind = Keep>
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

pub struct Delimited<Elem, Delim, const REQUIRED: bool> {
    pub elem: Elem,
    pub delim: Delim,
}

impl<'a, Elem, Delim, const REQUIRED: bool> Parser<'a> for Delimited<Elem, Delim, REQUIRED>
where
    Elem: Parser<'a>,
    Delim: Parser<'a>,
{
    type Output = ();
    type Kind = Ignore;

    fn parse(
        &mut self,
        input: Input<'a>,
        errs: &mut ErrorStack,
        ctx: crate::prelude::Context<()>,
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

impl<'a, Elem, Delim, const REQUIRED: bool> Delimited<Elem, Delim, REQUIRED>
where
    Elem: Parser<'a>,
    Delim: Parser<'a>,
{
    pub fn collect<C>(mut self) -> impl Parser<'a, Output = C, Kind = Keep>
    where
        C: FromIterator<Elem::Output> + 'a,
    {
        struct DelimParserIter<'src, 'p, Elem, Delim> {
            input: Input<'src>,
            errs: &'p mut ErrorStack,
            offset: &'p mut usize,
            elem: &'p mut Elem,
            delim: &'p mut Delim,
        }

        impl<'src, 'p, Elem, Delim> Iterator for DelimParserIter<'src, 'p, Elem, Delim>
        where
            Elem: Parser<'src>,
            Delim: Parser<'src>,
        {
            type Item = Elem::Output;

            fn next(&mut self) -> Option<Self::Item> {
                let input = self.input.skip(*self.offset);
                let (delim_len, _) = self.delim.parse(input, self.errs, &mut ())?;
                let (elem_len, elem) =
                    self.elem.parse(input.skip(delim_len), self.errs, &mut ())?;
                *self.offset += delim_len + elem_len;
                Some(elem)
            }
        }

        parser_fn(move |input, errs, ctx| {
            let (mut offset, elem) = match self.elem.parse(input, errs, ctx) {
                Some(elem) => elem,
                None if REQUIRED => return None,
                None => return Some((0, C::from_iter(std::iter::empty()))),
            };

            let iter = DelimParserIter {
                input,
                errs,
                offset: &mut offset,
                elem: &mut self.elem,
                delim: &mut self.delim,
            };

            let val = std::iter::once(elem).chain(iter).collect();
            Some((offset, val))
        })
    }

    pub fn join(mut self) -> impl Parser<'a, Output = String, Kind = Keep>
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

impl<'a, Elem, Delim> Delimited<Elem, Delim, true>
where
    Elem: Parser<'a>,
    Delim: Parser<'a>,
{
    pub fn opt(self) -> Delimited<Elem, Delim, false> {
        Delimited {
            elem: self.elem,
            delim: self.delim,
        }
    }

    pub fn reduce<F>(mut self, mut f: F) -> impl Parser<'a, Output = Elem::Output, Kind = Keep>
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

    pub fn fold<T, I, F>(mut self, init: I, mut func: F) -> impl Parser<'a, Output = T, Kind = Keep>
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
