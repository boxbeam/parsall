pub use {
    crate::err_type, crate::keep_type, crate::map_or_try_map, crate::names_pattern,
    crate::not_drop, crate::or, crate::p, crate::plookahead, crate::pmatch, crate::ret_type,
};

#[macro_export]
macro_rules! or {
    () => {""};
    ($val:expr) => {
        $val
    };
    ($val:expr $(, $($rest:expr),+ )?) => { $val.or($crate::or!( $( $($rest),+ )? )) };
}

#[macro_export]
macro_rules! p {
    () => {""};
    ($val:expr) => {
        $val
    };
    ($val:expr $(, $($rest:expr),+ )?) => { $val.then($crate::p!( $( $($rest),+ )? )) };
}

#[macro_export]
macro_rules! not_drop {
    ($parser:expr) => {
        $parser.drop()
    };
    ($parser:expr, $name:ident) => {
        $parser.keep()
    };
}

#[macro_export]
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
macro_rules! ret_type {
    ($ty:ty) => {
        $ty
    };
    () => {
        ()
    };
}

#[macro_export]
macro_rules! err_type {
    ($ty:ty) => {
        $ty
    };
    () => {
        $crate::error::ParseError
    };
}

#[macro_export]
macro_rules! keep_type {
    (()) => {
        $crate::output::Ignore
    };
    () => {
        $crate::output::Ignore
    };
    ($ty:ty) => {
        $crate::output::Keep
    };
}

#[macro_export]
macro_rules! map_or_try_map {
    ($err_typ:ty | $parser:expr ; $names_pat:pat => $block:block) => {
        $parser.try_map::<_, _, $err_typ>(|$names_pat| $block)
    };
    (| $parser:expr ; $names_pat:pat => $block:block) => {
        $parser.map(|$names_pat| $block)
    };
}

#[macro_export]
macro_rules! label_parser {
    ($p:expr,) => {
        $p
    };
    ($p:expr, $label:literal) => {
        // TODO: reimplement labels
        $p
    };
}

#[macro_export]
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
macro_rules! parser2_inner {
    ($vis:vis $name:ident $($label:literal)? -> $ret:ty , $err_ret:ty {
        $( $($(@ $var_name:ident =)? $pat:expr),+ $(=> $eval:expr)? );* $(;)?
    }) => {
        #[allow(non_camel_case_types)]
        $vis struct $name;

        impl $crate::prelude::Parser<()> for $name {
            type Output<'source> = $crate::ret_type!($ret);
            type Kind = $crate::keep_type!($ret);

            fn parse<'source>(
                &mut self,
                input: $crate::Input<'source>,
                errs: &mut $crate::error::ErrorStack,
                ctx: &mut (),
            ) -> $crate::prelude::ParserResult<Self::Output<'source>> {
                let mut __parser = $crate::or!(
                    $(
                        $crate::parser_arm!(
                            $err_ret |
                            $( $( @ $var_name = )? $pat ),+ $(=> $eval)?
                        )
                    ),*
                );
                let mut __parser = $crate::label_parser!(__parser, $($label)?);
                $crate::prelude::Parser::parse(&mut __parser, input, errs, ctx)
            }
        }
    };
    ($vis:vis $name:ident $($label:literal)? -> $ret:ty {
            $( $($(@ $var_name:ident =)? $pat:expr),+ $(=> $eval:expr)? );* $(;)?
        }) => {
            #[allow(non_camel_case_types)]
            $vis struct $name;

            impl $crate::prelude::Parser<()> for $name {
                type Output<'source> = $crate::ret_type!($ret);
                type Kind = $crate::keep_type!($ret);

                fn parse<'source>(
                    &mut self,
                    input: $crate::Input<'source>,
                    errs: &mut $crate::error::ErrorStack,
                    ctx: &mut (),
                ) -> $crate::prelude::ParserResult<Self::Output<'source>> {
                    let mut __parser = $crate::or!(
                        $(
                            $crate::parser_arm!(
                                |
                                $( $( @ $var_name = )? $pat ),+ $(=> $eval)?
                            )
                        ),*
                    );
                    let mut __parser = $crate::label_parser!(__parser, $($label)?);
                    $crate::prelude::Parser::parse(&mut __parser, input, errs, ctx)
                }
            }
        }
}

#[macro_export]
macro_rules! parser {
    ($vis:vis $name:ident $($label:literal)? -> $ret:ty $( , $err_ret:ty )? {
        $( $($(@ $var_name:ident =)? $pat:expr),+ $(=> $eval:expr)? );* $(;)?
    }) => {
        $crate::parser2_inner!($vis $name $($label)? -> $ret $( , $err_ret )? {
            $( $( $(@ $var_name =)? $pat ),+ $(=> $eval)? );*
        });
    };
    ($vis:vis $name:ident $($label:literal)? {
        $( $($(@ $var_name:ident =)? $pat:expr),+ $(=> $eval:expr)? );* $(;)?
    }) => {
        $crate::parser2_inner!($vis $name $($label)? -> () {
            $( $( $(@ $var_name =)? $pat ),+ $(=> $eval)? );*
        });
    };
}

#[macro_export]
macro_rules! parsers {
    ($($vis:vis $name:ident $($label:literal)? $(-> $ret:ty $(, $err_ret:ty)? )? {
        $( $($(@ $var_name:ident =)? $pat:expr),+ $(=> $eval:expr)? );* $(;)?
    } $(;)?)*) => {
        $(
            $crate::parser!($vis $name $($label)? $(-> $ret $(, $err_ret)?)? {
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
    ( <$ty:ty> $($pat:pat => $parser:expr),* $(,)? ) => {{
        struct _Lookahead;
        impl Parser for _Lookahead {
            type Output<'a> = $ty;
            type Kind = $crate::output::Keep;

            fn parse<'a>(
                &mut self,
                input: $crate::Input<'a>,
                errs: &mut impl $crate::error::ErrorHandler,
                ctx: &mut (),
            ) -> ParserResult<$ty> {
                match input.slice().chars().next() {
                    $(
                        Some($pat) => $parser.parse(input, errs, ctx)
                    ),*,
                    _ => None,
                }
            }
        }
        _Lookahead
    }};
}
