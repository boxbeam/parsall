use crate::{
    output::OutputMode,
    parser_trait::Format,
    prelude::{FixedLengthParser, Parser},
};

struct MutRefParser<'a, P>(&'a mut P);

impl<'p, 'borrow, P, C> Parser<'p, C> for MutRefParser<'borrow, P>
where
    P: Parser<'p, C>,
    C: Format,
    'p: 'borrow,
{
    type Output = P::Output;
    type Kind = P::Kind;

    fn parse(
        &mut self,
        input: crate::Input<'p>,
        errs: &mut crate::error::ErrorStack,
        ctx: &mut C::Context,
    ) -> crate::ParserResult<Self::Output> {
        self.0.parse(input, errs, ctx)
    }
}

macro_rules! chain_type {
    ($ty:ty) => { <$ty>::Output };
    ($l:ty, $($rest:ty),+) => { <<$l>::Kind as OutputMode>::Output<chain_kind!($($rest),+), <$l>::Output, chain_type!($($rest),+)> };
}

macro_rules! chain_kind {
    ($ty:ty) => { <$ty>::Kind };
    ($ty:ty, $($rest:ty),+) => { <<$ty>::Kind as OutputMode>::NextMode<chain_kind!($($rest),+)> }
}

macro_rules! chain_parser {
    ($first:expr) => {
        MutRefParser(&mut $first)
    };
    ($first:expr, $($rest:expr),+) => { MutRefParser(&mut $first).then(chain_parser!($($rest),+)) };
}

macro_rules! impl_parser_tuple {
    ($($p:ident),+ ; $name:ident = $($expr:expr),+) => {
        impl<'a, Ctx, $($p),+> Parser<'a, Ctx> for ($($p),+)
        where
            $($p: Parser<'a, Ctx>),+,
            Ctx: Format,
        {
            type Output = chain_type!($($p),+);
            type Kind = chain_kind!($($p),+);

            fn parse(
                &mut self,
                input: crate::Input<'a>,
                errs: &mut $crate::error::ErrorStack,
                ctx: &mut Ctx::Context,
            ) -> crate::ParserResult<Self::Output> {
                let $name = self;
                chain_parser!($($expr),+).parse(input, errs, ctx)
            }
        }
    }
}

impl_parser_tuple!(A, B; x = x.0, x.1);
impl_parser_tuple!(A, B, C; x = x.0, x.1, x.2);
impl_parser_tuple!(A, B, C, D; x = x.0, x.1, x.2, x.3);
impl_parser_tuple!(A, B, C, D, E; x = x.0, x.1, x.2, x.3, x.4);
impl_parser_tuple!(A, B, C, D, E, F; x = x.0, x.1, x.2, x.3, x.4, x.5);
impl_parser_tuple!(A, B, C, D, E, F, G; x = x.0, x.1, x.2, x.3, x.4, x.5, x.6);
impl_parser_tuple!(A, B, C, D, E, F, G, H; x = x.0, x.1, x.2, x.3, x.4, x.5, x.6, x.7);
impl_parser_tuple!(A, B, C, D, E, F, G, H, I; x = x.0, x.1, x.2, x.3, x.4, x.5, x.6, x.7, x.8);
impl_parser_tuple!(A, B, C, D, E, F, G, H, I, J; x = x.0, x.1, x.2, x.3, x.4, x.5, x.6, x.7, x.8, x.9);
impl_parser_tuple!(A, B, C, D, E, F, G, H, I, J, K; x = x.0, x.1, x.2, x.3, x.4, x.5, x.6, x.7, x.8, x.9, x.10);
impl_parser_tuple!(A, B, C, D, E, F, G, H, I, J, K, L; x = x.0, x.1, x.2, x.3, x.4, x.5, x.6, x.7, x.8, x.9, x.10, x.11);

macro_rules! impl_fixed_length_parser_tuple {
    ($($a:ident),+) => {
        impl<'a, $($a),+, Ctx> FixedLengthParser<'a, Ctx> for ( $($a),+ ) where $( $a: FixedLengthParser<'a, Ctx> ),+, Ctx: Format {

            fn parsed_len(&self) -> usize {
                #[allow(non_snake_case)]
                let ($($a),+) = &self;
                $( $a.parsed_len() + )+ 0
            }

        }
    }
}

impl_fixed_length_parser_tuple!(A, B);
impl_fixed_length_parser_tuple!(A, B, C);
impl_fixed_length_parser_tuple!(A, B, C, D);
impl_fixed_length_parser_tuple!(A, B, C, D, E);
impl_fixed_length_parser_tuple!(A, B, C, D, E, F);
impl_fixed_length_parser_tuple!(A, B, C, D, E, F, G);
impl_fixed_length_parser_tuple!(A, B, C, D, E, F, G, H);
impl_fixed_length_parser_tuple!(A, B, C, D, E, F, G, H, I);
impl_fixed_length_parser_tuple!(A, B, C, D, E, F, G, H, I, J);
impl_fixed_length_parser_tuple!(A, B, C, D, E, F, G, H, I, J, K);
impl_fixed_length_parser_tuple!(A, B, C, D, E, F, G, H, I, J, K, L);
