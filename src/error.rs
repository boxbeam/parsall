use std::{
    error::Error,
    fmt::{Debug, Display},
    ops::{Range, RangeInclusive},
};

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    /// Thrown when a literal substring is expected.
    ExpectedLiteral(&'static str),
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
            ParseError::ExpectedLiteral(lit) => write!(
                f,
                "Expected '{lit}'",
                lit = lit.replace('\n', "<newline>").replace('\t', "<tab>"),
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

    fn label(&self) -> Option<&'static str>;
    fn set_label(&mut self, label: &'static str);

    fn filtered<'a>(&'a mut self, f: impl Fn(Range<usize>) -> bool + 'a) -> impl ErrorHandler + 'a
    where
        Self: Sized,
    {
        FilteredErrorHandler {
            inner: self,
            filter: f,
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

    fn label(&self) -> Option<&'static str> {
        self.inner.label()
    }

    fn set_label(&mut self, label: &'static str) {
        self.inner.set_label(label)
    }
}

impl ErrorHandler for DisplayErrorHandler {
    fn error<E>(&mut self, err: E, loc: Range<usize>)
    where
        E: Display + 'static,
    {
        eprintln!("Error at {loc:?}: {err}");
    }

    fn label(&self) -> Option<&'static str> {
        None
    }

    fn set_label(&mut self, _label: &'static str) {}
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
    label: Option<&'static str>,
    start: usize,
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
            label: None,
            start: 0,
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
            let str = unsafe { (self.vtable.display)(self.alloc.ptr()) };
            let str = match self.label {
                Some(label) => format!("{str} ({label})"),
                None => str,
            };
            Some(str)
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
        println!("{err}: {loc:?} ({})", self.label.unwrap_or_default());
        if loc.end <= self.start {
            return;
        }
        self.start = loc.end;
        self.replace(err);
        self.label = None;
    }

    fn label(&self) -> Option<&'static str> {
        self.label.clone()
    }

    fn set_label(&mut self, label: &'static str) {
        if self.label.is_none() {
            self.label.replace(label);
        }
    }
}
