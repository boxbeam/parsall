use std::marker::PhantomData;

use crate::{
    Input,
    error::ErrorHandler,
    output::{Ignore, Keep},
    parser_trait::Parser,
};

pub struct Repeat<P, const REQUIRED: bool> {
    pub(crate) parser: P,
}

impl<P, const REQUIRED: bool> Parser for Repeat<P, REQUIRED>
where
    P: Parser,
{
    type Output<'a> = ();
    type Kind = Ignore;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        errs: &mut impl ErrorHandler,
        ctx: crate::prelude::Context<()>,
    ) -> crate::prelude::ParserResult<Self::Output<'a>> {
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

impl<P, const REQUIRED: bool> Repeat<P, REQUIRED>
where
    P: Parser,
{
    fn fold<C, F>(self, init: C, combine: F) -> impl for<'a> Parser<Output<'a> = C>
    where
        F: for<'a> FnMut(C, P::Output<'a>) -> C,
        C: Clone,
    {
        struct Fold<P, C, F, const REQUIRED: bool> {
            parser: P,
            init: C,
            func: F,
        }

        impl<P, C, F, const REQUIRED: bool> Parser for Fold<P, C, F, REQUIRED>
        where
            P: Parser,
            C: Clone,
            F: for<'a> FnMut(C, P::Output<'a>) -> C,
        {
            type Output<'a> = C;
            type Kind = Keep;

            fn parse<'a>(
                &mut self,
                input: crate::Input<'a>,
                errs: &mut impl crate::prelude::ErrorHandler,
                ctx: crate::prelude::Context<()>,
            ) -> crate::prelude::ParserResult<Self::Output<'a>> {
                let mut init = self.init.clone();
                let mut offset = 0;
                if REQUIRED {
                    let (len, val) = self.parser.parse(input, errs, ctx)?;
                    offset += len;
                    init = (self.func)(init, val);
                }
                while let Some((len, val)) = self.parser.parse(input.skip(offset), errs, ctx) {
                    offset += len;
                    init = (self.func)(init, val);
                }
                Some((offset, init))
            }
        }

        Fold::<_, _, _, REQUIRED> {
            parser: self.parser,
            init,
            func: combine,
        }
    }

    pub fn fold_mut<C, F>(self, init: C, mut combine: F) -> impl for<'a> Parser<Output<'a> = C>
    where
        F: for<'a> FnMut(&mut C, P::Output<'a>),
        C: Clone,
    {
        self.fold(init, move |mut l, r| {
            combine(&mut l, r);
            l
        })
    }

    pub fn collect<C>(self) -> impl for<'a> Parser<Output<'a> = C>
    where
        for<'a> C: FromIterator<P::Output<'a>>,
    {
        struct ParserIter<'a, P, E> {
            offset: &'a mut usize,
            input: Input<'a>,
            errs: &'a mut E,
            parser: &'a mut P,
            phantom: PhantomData<&'a ()>,
        }

        impl<'a, P, E> Iterator for ParserIter<'a, P, E>
        where
            P: Parser,
            E: ErrorHandler,
        {
            type Item = P::Output<'a>;

            fn next(&mut self) -> Option<Self::Item> {
                let (len, elem) = self.parser.parse(self.input, self.errs, &mut ())?;
                self.input = self.input.skip(len);
                *self.offset += len;
                Some(elem)
            }
        }

        struct Collect<P, C, const REQUIRED: bool> {
            parser: P,
            phantom: PhantomData<C>,
        }

        impl<P, C, const REQUIRED: bool> Parser for Collect<P, C, REQUIRED>
        where
            P: Parser,
            for<'a> C: FromIterator<P::Output<'a>>,
        {
            type Output<'a> = C;
            type Kind = Keep;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut impl ErrorHandler,
                ctx: crate::prelude::Context<()>,
            ) -> crate::prelude::ParserResult<Self::Output<'a>> {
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
            }
        }

        Collect::<_, _, REQUIRED> {
            parser: self.parser,
            phantom: PhantomData,
        }
    }

    pub fn drop(self) -> impl for<'a> Parser<Output<'a> = ()> {
        self.fold((), |_, _| {})
    }
}

// Required because E0582 (lifetime in associated type in Fn trait output which is not used in input) is incorrectly
// triggered on the type bound `for<'a> FnMut(P::Output<'a>, P::Output<'a>) -> P::Output<'a>`
pub trait Reducer<T> {
    fn apply(&mut self, l: T, r: T) -> T;
}

impl<T, F> Reducer<T> for F
where
    F: FnMut(T, T) -> T,
{
    fn apply(&mut self, l: T, r: T) -> T {
        self(l, r)
    }
}

impl<P> Repeat<P, true>
where
    P: Parser,
{
    pub fn opt(self) -> Repeat<P, false> {
        Repeat {
            parser: self.parser,
        }
    }

    pub fn reduce<F>(self, f: F) -> impl for<'a> Parser<Output<'a> = P::Output<'a>>
    where
        F: for<'a> Reducer<P::Output<'a>>,
    {
        struct Reduce<P, F> {
            parser: P,
            func: F,
        }

        impl<P, F> Parser for Reduce<P, F>
        where
            P: Parser,
            F: for<'a> Reducer<P::Output<'a>>,
        {
            type Output<'a> = P::Output<'a>;
            type Kind = Keep;

            fn parse<'a>(
                &mut self,
                input: crate::Input<'a>,
                errs: &mut impl crate::prelude::ErrorHandler,
                ctx: crate::prelude::Context<()>,
            ) -> crate::prelude::ParserResult<Self::Output<'a>> {
                let (mut offset, mut l) = self.parser.parse(input, errs, ctx)?;
                while let Some((len, r)) = self.parser.parse(input.skip(offset), errs, ctx) {
                    offset += len;
                    l = self.func.apply(l, r);
                }
                Some((offset, l))
            }
        }

        Reduce {
            parser: self.parser,
            func: f,
        }
    }
}

pub struct Delimited<Elem, Delim, const REQUIRED: bool> {
    pub elem: Elem,
    pub delim: Delim,
}

impl<Elem, Delim, const REQUIRED: bool> Parser for Delimited<Elem, Delim, REQUIRED>
where
    Elem: Parser,
    Delim: Parser,
{
    type Output<'a> = ();
    type Kind = Ignore;

    fn parse<'a>(
        &mut self,
        input: Input<'a>,
        errs: &mut impl ErrorHandler,
        ctx: crate::prelude::Context<()>,
    ) -> crate::prelude::ParserResult<Self::Output<'a>> {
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

pub trait DelimitedReducer<Elem, Delim> {
    fn apply(&mut self, l: Elem, mid: Delim, r: Elem) -> Elem;
}

impl<Elem, Delim, F> DelimitedReducer<Elem, Delim> for F
where
    F: FnMut(Elem, Delim, Elem) -> Elem,
{
    fn apply(&mut self, l: Elem, mid: Delim, r: Elem) -> Elem {
        self(l, mid, r)
    }
}

impl<Elem, Delim, const REQUIRED: bool> Delimited<Elem, Delim, REQUIRED>
where
    Elem: Parser,
    Delim: Parser,
{
    pub fn collect<C>(self) -> impl for<'a> Parser<Output<'a> = C>
    where
        for<'a> C: FromIterator<Elem::Output<'a>>,
    {
        struct DelimParserIter<'a, E, Elem, Delim> {
            input: Input<'a>,
            errs: &'a mut E,
            offset: &'a mut usize,
            elem: &'a mut Elem,
            delim: &'a mut Delim,
        }

        impl<'a, E, Elem, Delim> Iterator for DelimParserIter<'a, E, Elem, Delim>
        where
            Elem: Parser,
            Delim: Parser,
            E: ErrorHandler,
        {
            type Item = Elem::Output<'a>;

            fn next(&mut self) -> Option<Self::Item> {
                let input = self.input.skip(*self.offset);
                let (delim_len, _) = self.delim.parse(input, self.errs, &mut ())?;
                let (elem_len, elem) =
                    self.elem.parse(input.skip(delim_len), self.errs, &mut ())?;
                *self.offset += delim_len + elem_len;
                Some(elem)
            }
        }

        struct Collect<Elem, Delim, C, const REQUIRED: bool> {
            elem: Elem,
            delim: Delim,
            phantom: PhantomData<C>,
        }

        impl<Elem, Delim, C, const REQUIRED: bool> Parser for Collect<Elem, Delim, C, REQUIRED>
        where
            Elem: Parser,
            Delim: Parser,
            for<'a> C: FromIterator<Elem::Output<'a>>,
        {
            type Output<'a> = C;
            type Kind = Keep;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut impl ErrorHandler,
                ctx: crate::prelude::Context<()>,
            ) -> crate::prelude::ParserResult<Self::Output<'a>> {
                let (mut offset, elem) = match self.elem.parse(input, errs, ctx) {
                    Some(elem) => elem,
                    None if REQUIRED => return None,
                    None => return Some((0, C::from_iter(std::iter::empty()))),
                };

                let iter = DelimParserIter {
                    input: input,
                    errs,
                    offset: &mut offset,
                    elem: &mut self.elem,
                    delim: &mut self.delim,
                };

                let val = std::iter::once(elem).chain(iter).collect();
                Some((offset, val))
            }
        }

        Collect::<_, _, _, REQUIRED> {
            elem: self.elem,
            delim: self.delim,
            phantom: PhantomData,
        }
    }
}

impl<Elem, Delim> Delimited<Elem, Delim, true>
where
    Elem: Parser,
    Delim: Parser,
{
    pub fn opt(self) -> Delimited<Elem, Delim, false> {
        Delimited {
            elem: self.elem,
            delim: self.delim,
        }
    }

    pub fn reduce<F>(self, f: F) -> impl for<'a> Parser<Output<'a> = Elem::Output<'a>>
    where
        F: for<'a> DelimitedReducer<Elem::Output<'a>, Delim::Output<'a>>,
    {
        struct Reduce<Elem, Delim, F> {
            elem: Elem,
            delim: Delim,
            func: F,
        }

        impl<Elem, Delim, F> Parser for Reduce<Elem, Delim, F>
        where
            Elem: Parser,
            Delim: Parser,
            F: for<'a> DelimitedReducer<Elem::Output<'a>, Delim::Output<'a>>,
        {
            type Output<'a> = Elem::Output<'a>;
            type Kind = Keep;

            fn parse<'a>(
                &mut self,
                input: Input<'a>,
                errs: &mut impl ErrorHandler,
                ctx: crate::prelude::Context<()>,
            ) -> crate::prelude::ParserResult<Self::Output<'a>> {
                let (mut offset, mut val) = self.elem.parse(input, errs, ctx)?;
                while let Some((delim_len, delim)) = self.delim.parse(input.skip(offset), errs, ctx)
                {
                    let Some((elem_len, elem)) =
                        self.elem.parse(input.skip(offset + delim_len), errs, ctx)
                    else {
                        break;
                    };
                    offset += delim_len + elem_len;
                    val = self.func.apply(val, delim, elem);
                }
                Some((offset, val))
            }
        }
        Reduce {
            elem: self.elem,
            delim: self.delim,
            func: f,
        }
    }
}
