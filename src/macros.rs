pub use {
    crate::err_type, crate::map_or_try_map, crate::names_pattern, crate::not_drop, crate::or,
    crate::p, crate::plookahead, crate::pmatch, crate::ret_type,
};

/// Used to create parsing branches. Equivalent to a chain of `.or` calls on parsers.
#[macro_export]
macro_rules! or {
    () => {""};
    ($val:expr) => {
        $val
    };
    ($val:expr $(, $($rest:expr),+ )?) => { $val.or($crate::or!( $( $($rest),+ )? )) };
}

#[macro_export]
#[doc(hidden)]
macro_rules! p {
    () => {""};
    ($val:expr) => {
        $val
    };
    ($val:expr $(, $($rest:expr),+ )?) => { $val.then($crate::p!( $( $($rest),+ )? )) };
}

#[macro_export]
#[doc(hidden)]
macro_rules! not_drop {
    ($parser:expr) => {
        $parser.drop()
    };
    ($parser:expr, $name:ident) => {
        $parser.keep()
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! names_pattern {
    ($name:ident $(,)?) => {
        $name
    };
    ($a:ident , $($rest:ident),+ $(,)?) => {
        ($a, $crate::names_pattern!($($rest),+) , )
    };
    (,) => {};
    () => {
        _
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! ret_type {
    ($ty:ty) => {
        $ty
    };
    () => {
        ()
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! err_type {
    ($ty:ty) => {
        $ty
    };
    () => {
        $crate::error::ParseError
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! map_or_try_map {
    ($err_typ:ty | $parser:expr ; $names_pat:pat => $block:block) => {
        $parser.try_map::<_, _, $err_typ>(|$names_pat| $block)
    };
    (| $parser:expr ; $names_pat:pat => $block:block) => {
        $parser.map(|$names_pat| $block)
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! label_parser {
    ($p:expr,) => {
        $p
    };
    ($p:expr, $label:literal) => {
        $p.label($label)
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! parser_arm {
    ( $($err_ret:ty)? |  $($(@ $var_name:ident =)? $pat:expr),+ => $eval:expr ) => {
        $crate::map_or_try_map!(
            $($err_ret)? |
            $crate::p!($($crate::not_drop!($pat $(, $var_name)?)),*) ;
            $crate::names_pattern!($( $( $var_name, )? )+) => { $eval }
        )
    };
    ( $($err_ret:ty)? | $($pat:expr),+ ) => {
        $crate::p!($($pat),+)
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! parser2_inner {
    (<$format:ty> $vis:vis $name:ident $($label:literal)? -> $ret:ty , $err_ret:ty {
        $( $($(@ $var_name:ident =)? $pat:expr),+ $(=> $eval:expr)? );* $(;)?
    }) => {
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, Default)]
        $vis struct $name;

        impl<'source> $crate::Parser<'source, $format> for $name {
            type Output = $crate::ret_type!($ret);
            type Kind = $crate::chain::Keep;

            fn parse(
                &mut self,
                input: $crate::Input<'source, <$format as $crate::format::Format>::Input>,
                errs: &mut $crate::error::ErrorStack,
                ctx: &<$format as $crate::format::Format>::Context,
            ) -> $crate::ParserResult<Self::Output> {
                let mut __parser = $crate::or!(
                    $(
                        $crate::parser_arm!(
                            $err_ret |
                            $( $( @ $var_name = )? $pat ),+ $(=> $eval)?
                        )
                    ),*
                );
                let mut __parser = $crate::label_parser!(__parser, $($label)?);
                $crate::Parser::<$format>::parse(&mut __parser, input, errs, ctx)
            }
        }
    };
    (<$format:ty> $vis:vis $name:ident $($label:literal)? -> $ret:ty {
            $( $($(@ $var_name:ident =)? $pat:expr),+ $(=> $eval:expr)? );* $(;)?
    }) => {
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, Default)]
        $vis struct $name;

        impl<'source> $crate::Parser<'source, $format> for $name {
            type Output = $crate::ret_type!($ret);
            type Kind = $crate::chain::Keep;

            fn parse(
                &mut self,
                input: $crate::Input<'source, <$format as $crate::format::Format>::Input>,
                errs: &mut $crate::error::ErrorStack,
                ctx: &<$format as $crate::format::Format>::Context,
            ) -> $crate::ParserResult<Self::Output> {
                let mut __parser = $crate::or!(
                    $(
                        $crate::parser_arm!(
                            |
                            $( $( @ $var_name = )? $pat ),+ $(=> $eval)?
                        )
                    ),*
                );
                let mut __parser = $crate::label_parser!(__parser, $($label)?);
                $crate::Parser::<$format>::parse(&mut __parser, input, errs, ctx)
            }
        }
    };
    (<$format:ty> $vis:vis $name:ident $($label:literal)? -> #IGNORE {
        $( $($(@ $var_name:ident =)? $pat:expr),+ $(=> $eval:expr)? );* $(;)?
    }) => {
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, Default)]
        $vis struct $name;

        impl<'source> $crate::Parser<'source, $format> for $name {
            type Output = ();
            type Kind = $crate::chain::Ignore;

            fn parse(
                &mut self,
                input: $crate::Input<'source, <$format as $crate::format::Format>::Input>,
                errs: &mut $crate::error::ErrorStack,
                ctx: &<$format as $crate::format::Format>::Context,
            ) -> $crate::ParserResult<Self::Output> {
                let mut __parser = $crate::or!(
                    $(
                        $crate::parser_arm!(
                            |
                            $( $( @ $var_name = )? $pat ),+ $(=> $eval)?
                        )
                    ),*
                );
                let mut __parser = $crate::label_parser!(__parser, $($label)?);
                $crate::Parser::<$format>::parse(&mut __parser, input, errs, ctx)
            }
        }
    }
}

#[macro_export]
macro_rules! parser {
    ($(#[format( $format:ty )])? $vis:vis $name:ident $($label:literal)? -> $ret:ty $( , $err_ret:ty )? {
        $( $($(@ $var_name:ident =)? $pat:expr),+ $(=> $eval:expr)? );* $(;)?
    }) => {
        $crate::parser2_inner!(<$crate::format!($($format)?)> $vis $name $($label)? -> $ret $( , $err_ret )? {
            $( $( $(@ $var_name =)? $pat ),+ $(=> $eval)? );*
        });
    };
    ($(#[format( $format:ty )])? $vis:vis $name:ident $($label:literal)? {
        $( $($(@ $var_name:ident =)? $pat:expr),+ $(=> $eval:expr)? );* $(;)?
    }) => {
        $crate::parser2_inner!(<$crate::format!($($format)?)> $vis $name $($label)? -> #IGNORE {
            $( $( $(@ $var_name =)? $pat ),+ $(=> $eval)? );*
        });
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! format {
    () => {
        $crate::format::Text
    };
    ($t:ty) => {
        $t
    };
}

#[macro_export]
macro_rules! parsers {
    (
        $( #![format( $format:ty )] )?
        $($vis:vis $name:ident $($label:literal)? $(-> $ret:ty $(, $err_ret:ty)? )? {
            $( $($(@ $var_name:ident =)? $pat:expr),+ $(=> $eval:expr)? );* $(;)?
        } $(;)? )*
    ) => {
        type __Format = $crate::format!( $($format)? );
        $(
            $crate::parser!(#[format(__Format)] $vis $name $($label)? $(-> $ret $(, $err_ret)?)? {
                $( $( $(@ $var_name =)? $pat ),+ $(=> $eval)? );*
            });
        )*
    };
}

#[macro_export]
macro_rules! pmatch {
    ( $( $($(@ $match_name:ident =)? $parser:expr),* => $val:expr );+ $(;)?) => {
        $crate::or!(
            $( $crate::p!( $($crate::not_drop!($parser $(, $match_name)?)),* )
                .map(|$crate::names_pattern!( $($($match_name,)?)? )| { $val } ) ),*
        )
    };
}

#[macro_export]
macro_rules! plookahead {
    ( $($pat:pat => $parser:expr);* $(;)? ) => {{
        $crate::parser_trait::parser_fn::<_, _, _, $crate::chain::Keep>(move |input: Input<'_, str>, errs, ctx| {
            match input.slice().chars().next() {
                $(
                    Some($pat) => $parser.parse(input, errs, ctx),
                )*
                _ => None,
            }
        })
    }};
}
