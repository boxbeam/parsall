pub use {
    crate::err_type, crate::keep_type, crate::map_or_try_map, crate::names_pattern,
    crate::not_drop, crate::p, crate::parser, crate::parsers, crate::parsers_choice,
    crate::plookahead, crate::pmatch, crate::ret_type,
};

#[macro_export]
macro_rules! parsers_choice {
    ($val:expr) => {
        $val
    };
    ($val:expr $(, $($rest:expr),+ )?) => { $val.or($crate::parsers_choice!( $( $($rest),+ )? )) };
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
        $parser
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
    ($ty:ty) => {
        $crate::output::Keep
    };
    () => {
        $crate::output::Ignore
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
macro_rules! parser {
    ($vis:vis $name:ident ($( $(@ $match_name:ident =)? $parser:expr),*) -> $ret:ty $(, $err_ret:ty)? $block:block) => {
        #[allow(non_camel_case_types)]
        struct $name;

        impl $crate::prelude::Parser<()> for $name {
            type Output<'source> = $ret;
            type Kind = Keep;

            fn parse<'source>(
                &mut self,
                input: $crate::Input<'source>,
                errs: &mut impl $crate::error::ErrorHandler,
                ctx: &mut (),
            ) -> $crate::prelude::ParserResult<$ret> {
                let (__len, val) = $crate::prelude::Parser::parse(&mut $crate::map_or_try_map!(
                    $($err_ret)? |
                    $crate::p!($($crate::not_drop!($parser $(, $match_name)?)),*) ;
                    $crate::names_pattern!($($($match_name ,)?)*) => $block
                ), input, errs, ctx)?;
                Some((__len, val))
            }
        }
    };
    ($vis:vis $name:ident ($( $parser:expr),*) $(-> $ret:ty $(, $err_ret:ty)?)?) => {
        #[allow(non_camel_case_types)]
        $vis struct $name;

        impl $crate::prelude::Parser<()> for $name {
            type Output<'source> = $crate::ret_type!($($ret)?);
            type Kind = $crate::keep_type!($($ret)?);

            fn parse<'source>(
                &mut self,
                input: $crate::Input<'source>,
                errs: &mut impl $crate::error::ErrorHandler,
                ctx: &mut (),
            ) -> $crate::prelude::ParserResult<$crate::ret_type!($($ret)?)> {
                let (__len, val) = $crate::prelude::Parser::parse(&mut $crate::p!($($parser),*), input, errs, ctx)?;
                Some((__len, val))
            }
        }
    }
}

#[macro_export]
macro_rules! parsers {
    ($($vis:vis $name:ident ($($tt:tt)*) $(-> $ret:ty $(, $err_ret:ty)?)? $($block:block)? ;)* ) => {
        $( $crate::parser!( $vis $name ( $($tt)* ) $(-> $ret $(, $err_ret)?)? $($block)? ); )+
    };
}

#[macro_export]
macro_rules! pmatch {
    ( $( $($(@ $match_name:ident =)? $parser:expr),* => $val:expr ),+ $(,)?) => {
        $crate::parsers_choice!(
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
