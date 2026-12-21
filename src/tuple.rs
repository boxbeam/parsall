use crate::{
    output::OutputMode,
    prelude::{FixedLengthParser, Parser},
};

struct MutRefParser<'a, P>(&'a mut P);

impl<'a, P, C> Parser<C> for MutRefParser<'a, P>
where
    P: Parser<C>,
{
    type Output<'b> = P::Output<'b>;

    type Kind = P::Kind;

    fn parse<'b>(
        &mut self,
        input: crate::Input<'b>,
        errs: &mut crate::error::ErrorStack,
        ctx: crate::Context<C>,
    ) -> crate::ParserResult<Self::Output<'b>> {
        self.0.parse(input, errs, ctx)
    }
}

macro_rules! chain_type {
    ($lt:lifetime, $ty:ty) => { <$ty>::Output<$lt> };
    ($lt:lifetime, $l:ty, $($rest:ty),+) => { <<$l>::Kind as OutputMode>::Output<chain_kind!($($rest),+), <$l>::Output<$lt>, chain_type!($lt, $($rest),+)> };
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
        impl<Ctx, $($p),+> Parser<Ctx> for ($($p),+)
        where
            $($p: Parser<Ctx>),+
        {
            type Output<'a> = chain_type!('a, $($p),+);
            type Kind = chain_kind!($($p),+);

            fn parse<'a>(
                &mut self,
                input: crate::Input<'a>,
                errs: &mut $crate::error::ErrorStack,
                ctx: crate::Context<Ctx>,
            ) -> crate::ParserResult<Self::Output<'a>> {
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
        impl<$($a),+, Ctx> FixedLengthParser<Ctx> for ( $($a),+ ) where $( $a: FixedLengthParser<Ctx> ),+ {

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
