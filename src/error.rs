use std::{
    cell::UnsafeCell,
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
}

#[derive(Clone)]
pub struct DisplayErrorHandler;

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
    vtable: UnsafeCell<&'static VTable>,
}

struct ErrorCellAlloc(UnsafeCell<Vec<u128>>);

impl ErrorCellAlloc {
    fn new() -> Self {
        Self(Vec::with_capacity(50).into())
    }

    fn ensure_capacity<T>(&self) {
        let vec = unsafe { &mut *self.0.get() };
        vec.reserve(std::mem::size_of::<T>() / std::mem::size_of::<u128>());
    }

    fn ptr_mut(&self) -> *mut () {
        let vec = unsafe { &mut *self.0.get() };
        vec.as_mut_ptr() as *mut ()
    }

    fn ptr(&self) -> *const () {
        let vec = unsafe { &mut *self.0.get() };
        vec.as_ptr() as *const ()
    }
}

impl ErrorCell {
    pub fn new() -> ErrorCell {
        ErrorCell {
            alloc: ErrorCellAlloc::new(),
            vtable: UnsafeCell::new(&VTable {
                display: |_| "".into(),
                drop: |_| {},
                empty: true,
            }),
        }
    }

    pub fn replace<E: Display + 'static>(&self, err: E) {
        let vtable = unsafe { &mut *self.vtable.get() };
        unsafe { (vtable.drop)(self.alloc.ptr_mut()) };
        self.alloc.ensure_capacity::<E>();
        *vtable = &VTable {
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
        let vtable = unsafe { &*self.vtable.get() };
        if vtable.empty {
            None
        } else {
            Some(unsafe { (vtable.display)(self.alloc.ptr()) })
        }
    }
}

impl Drop for ErrorCell {
    fn drop(&mut self) {
        let vtable = unsafe { &*self.vtable.get() };
        if vtable.empty {
            return;
        }
        unsafe { (vtable.drop)(self.alloc.ptr_mut()) };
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
