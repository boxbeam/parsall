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
    type Ticket;

    fn save_state(&self) -> Self::Ticket;
    fn reset(&mut self, state: Self::Ticket);

    fn error<E>(&mut self, err: E, loc: Range<usize>)
    where
        E: Display + 'static;

    fn label(&self) -> Option<&'static str>;
    fn set_label(&mut self, label: &'static str);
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
    type Ticket = ();

    fn error<E>(&mut self, err: E, loc: Range<usize>)
    where
        E: Display + 'static,
    {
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

    fn save_state(&self) -> Self::Ticket {}

    fn reset(&mut self, _state: Self::Ticket) {}
}

struct ErrorEntry {
    offset: u32,
    vtable: ErrorStackVTable,
    loc: Range<usize>,
}

#[derive(Clone, Copy)]
struct ErrorStackVTable {
    display: unsafe fn(*const ()) -> String,
    drop: unsafe fn(*mut ()),
    size: usize,
}

pub struct ErrorStack {
    alloc: Vec<u8>,
    len: usize,
    entries: Vec<ErrorEntry>,
}

const fn vtable<E>() -> &'static ErrorStackVTable
where
    E: Display,
{
    &ErrorStackVTable {
        display: |p| unsafe { (p as *mut E).read_unaligned().to_string() },
        drop: |p| unsafe { drop((p as *mut E).read_unaligned()) },
        size: std::mem::size_of::<E>(),
    }
}
impl ErrorStack {
    pub fn new() -> Self {
        Self {
            alloc: vec![],
            len: 0,
            entries: vec![],
        }
    }

    pub fn error<E: Display>(&mut self, err: E, loc: Range<usize>) {
        let min_bytes = self.len + std::mem::size_of_val(&err);
        self.alloc.reserve(min_bytes);
        let ptr: *mut E = unsafe { self.alloc.as_mut_ptr().offset(self.len as isize).cast() };
        unsafe { ptr.write_unaligned(err) };

        let entry = ErrorEntry {
            offset: self.len as u32,
            vtable: *vtable::<E>(),
            loc,
        };

        self.entries.push(entry);

        self.len += std::mem::size_of::<E>();
    }

    pub fn get(&self, i: usize) -> Option<(String, Range<usize>)> {
        let entry = self.entries.get(i)?;
        let ptr = unsafe { self.alloc.as_ptr().offset(entry.offset as isize) } as *mut ();
        Some(unsafe { ((entry.vtable.display)(ptr), entry.loc.clone()) })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn truncate(&mut self, i: usize) {
        if i >= self.len() {
            return;
        }
        self.len = self.entries[i].offset as usize;
        for entry in self.entries.drain(i..) {
            let ptr = unsafe { self.alloc.as_mut_ptr().offset(entry.offset as isize) } as *mut ();
            unsafe { (entry.vtable.drop)(ptr) }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (String, Range<usize>)> {
        let mut i = 0;
        std::iter::from_fn(move || {
            let elem = self.get(i);
            i += 1;
            elem
        })
    }
}

impl Drop for ErrorStack {
    fn drop(&mut self) {
        self.truncate(0);
    }
}

impl ErrorHandler for ErrorStack {
    type Ticket = usize;

    fn error<E>(&mut self, err: E, loc: Range<usize>)
    where
        E: Display + 'static,
    {
        self.error(err, loc);
    }

    fn label(&self) -> Option<&'static str> {
        None
    }

    fn set_label(&mut self, label: &'static str) {}

    fn save_state(&self) -> Self::Ticket {
        self.len()
    }

    fn reset(&mut self, state: Self::Ticket) {
        self.truncate(state)
    }
}
