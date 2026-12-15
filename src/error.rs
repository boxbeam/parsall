use std::{
    error::Error,
    fmt::{Debug, Display},
    ops::{Range, RangeInclusive},
};

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    /// Thrown when a literal substring is expected.
    ExpectedLiteral(&'static str, &'static str),
    /// Thrown when a literal character is expected.
    ExpectedChar(char),
    /// Thrown when an unspecified parsing operation associated with a named parser fails.
    ExpectedToken(&'static str),
    /// Thrown when one of a set of symbols is expected
    ExpectedSymbol(&'static [char]),
    /// Thrown when one of a set of symbols is expected
    ExpectedRange(RangeInclusive<char>),
    /// Thrown when parsing succeeds, but there are more tokens left in the input which were not consumed.
    UnexpectedToken,
}

impl Error for ParseError {}

impl Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::ExpectedLiteral(lit, parser_name) => write!(
                f,
                "Expected '{lit}' while parsing {parser_name}",
                lit = lit.replace('\n', "<newline>").replace('\t', "<tab>"),
                parser_name = parser_name.replace('_', " ")
            ),
            ParseError::ExpectedToken(token) => write!(f, "Expected {}", token.replace('_', " ")),
            ParseError::UnexpectedToken => write!(f, "Unexpected token"),
            ParseError::ExpectedSymbol(items) => write!(f, "Expected one of {items:?}"),
            ParseError::ExpectedChar(c) => write!(f, "Expected '{c}'"),
            ParseError::ExpectedRange(range_inclusive) => {
                write!(f, "Expected symbol in {range_inclusive:?}")
            }
        }
    }
}

pub trait ErrorHandler {
    fn error<E>(&mut self, err: E, loc: Range<usize>)
    where
        E: Display + 'static;

    fn filtered<'a>(&'a mut self, f: impl Fn(Range<usize>) -> bool + 'a) -> impl ErrorHandler + 'a
    where
        Self: Sized,
    {
        FilteredErrorHandler {
            inner: self,
            filter: f,
        }
    }

    fn deepest<'a>(&'a mut self) -> impl ErrorHandler + 'a
    where
        Self: Sized,
    {
        DeepestErrorHandler {
            inner: self,
            deepest: None,
        }
    }
}

#[derive(Clone, Default)]
pub struct DisplayErrorHandler;

pub struct FilteredErrorHandler<'a, E, F> {
    inner: &'a mut E,
    filter: F,
}

impl<'a, EH, F> ErrorHandler for FilteredErrorHandler<'a, EH, F>
where
    EH: ErrorHandler,
    F: Fn(Range<usize>) -> bool,
{
    fn error<E>(&mut self, err: E, loc: Range<usize>)
    where
        E: Display + 'static,
    {
        if (self.filter)(loc.clone()) {
            self.inner.error(err, loc);
        }
    }
}

pub struct DeepestErrorHandler<'a, E> {
    inner: &'a mut E,
    deepest: Option<usize>,
}

impl<'a, EH> ErrorHandler for DeepestErrorHandler<'a, EH>
where
    EH: ErrorHandler,
{
    fn error<E>(&mut self, err: E, loc: Range<usize>)
    where
        E: Display + 'static,
    {
        if self.deepest.is_none_or(|deepest| loc.end > deepest) {
            self.deepest.replace(loc.end);
            self.inner.error(err, loc);
        }
    }
}

impl ErrorHandler for DisplayErrorHandler {
    fn error<E>(&mut self, err: E, loc: Range<usize>)
    where
        E: Display + 'static,
    {
        eprintln!("Error at {loc:?}: {err}");
    }
}

#[derive(Debug)]
pub struct ErrorLocation<E>(pub E, pub Range<usize>);

struct VTable {
    display: unsafe fn(*const ()) -> String,
    drop: unsafe fn(*mut ()),
    empty: bool,
}

pub struct ErrorCell {
    alloc: ErrorCellAlloc,
    vtable: &'static VTable,
}

struct ErrorCellAlloc(Vec<u128>);

impl ErrorCellAlloc {
    fn new() -> Self {
        Self(Vec::with_capacity(50).into())
    }

    fn ensure_capacity<T>(&mut self) {
        self.0
            .reserve(std::mem::size_of::<T>() / std::mem::size_of::<u128>());
    }

    fn ptr_mut(&mut self) -> *mut () {
        self.0.as_mut_ptr() as *mut ()
    }

    fn ptr(&self) -> *const () {
        self.0.as_ptr() as *const ()
    }
}

impl ErrorCell {
    pub fn new() -> ErrorCell {
        ErrorCell {
            alloc: ErrorCellAlloc::new(),
            vtable: &VTable {
                display: |_| "".into(),
                drop: |_| {},
                empty: true,
            },
        }
    }

    pub fn replace<E: Display + 'static>(&mut self, err: E) {
        unsafe { (self.vtable.drop)(self.alloc.ptr_mut()) };
        self.alloc.ensure_capacity::<E>();
        self.vtable = &VTable {
            display: |data| unsafe {
                let data = (data as *mut E).as_mut_unchecked();
                let str = data.to_string();
                str
            },
            drop: |data| unsafe {
                let data = data as *mut E;
                std::ptr::drop_in_place(data);
            },
            empty: false,
        };
        unsafe { (self.alloc.ptr_mut() as *mut E).write(err) };
    }

    pub fn display(&self) -> Option<String> {
        if self.vtable.empty {
            None
        } else {
            Some(unsafe { (self.vtable.display)(self.alloc.ptr()) })
        }
    }
}

impl Drop for ErrorCell {
    fn drop(&mut self) {
        if self.vtable.empty {
            return;
        }
        unsafe { (self.vtable.drop)(self.alloc.ptr_mut()) };
    }
}

impl ErrorHandler for ErrorCell {
    fn error<E>(&mut self, err: E, loc: Range<usize>)
    where
        E: Display + 'static,
    {
        self.replace(err);
    }
}
