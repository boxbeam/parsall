use std::{
    cmp::Ordering,
    error::Error,
    fmt::{Debug, Display},
    ops::{Range, RangeInclusive},
};

/// When displayed, shows `"Expected "` prior to the wrapped value,
/// causing it to be included in the merged error message for expected syntax.
pub struct Expected<T>(pub T);

impl<T> Display for Expected<T>
where
    T: Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Expected {:?}", self.0)
    }
}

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
            ParseError::ExpectedToken(token) => write!(f, "Expected {token}"),
            ParseError::UnexpectedToken => write!(f, "Unexpected token or end of input"),
            ParseError::ExpectedSymbol(items) => write!(f, "Expected a character in {items:?}"),
            ParseError::ExpectedChar(c) => write!(f, "Expected '{c}'"),
            ParseError::ExpectedRange(range_inclusive) => {
                write!(f, "Expected a character in {range_inclusive:?}")
            }
        }
    }
}

struct ErrorEntry {
    offset: usize,
    vtable: VTable,
    loc: Range<usize>,
    total_pushed: usize,
}

#[derive(Clone, Copy)]
struct VTable {
    display: unsafe fn(*const ()) -> String,
    drop: unsafe fn(*mut ()),
}

#[derive(Default)]
pub struct ErrorStack {
    alloc: Vec<u8>,
    len: usize,
    total_pushed: usize,
    deepest: usize,
    entries: Vec<ErrorEntry>,
}

const fn vtable<E>() -> &'static VTable
where
    E: Display,
{
    &VTable {
        display: |p| unsafe { (p as *mut E).read_unaligned().to_string() },
        drop: |p| unsafe { drop((p as *mut E).read_unaligned()) },
    }
}

impl ErrorStack {
    pub fn new() -> Self {
        Self {
            alloc: vec![],
            len: 0,
            total_pushed: 0,
            deepest: 0,
            entries: vec![],
        }
    }

    /// Emit an error at the given input location.
    /// If the error occurred deeper into the parsing operation than existing errors, it will replace them.
    /// If the error occurred at the same depth as the existing errors, it will be added to them.
    /// If the error occurred before the existing errors, it will be discarded.
    pub fn error<E: Display + 'static>(&mut self, err: E, loc: Range<usize>) {
        match loc.end.cmp(&self.deepest) {
            Ordering::Less => (),
            Ordering::Equal => self.push(err, loc),
            Ordering::Greater => {
                self.deepest = loc.end;
                self.truncate(0);
                self.push(err, loc);
            }
        }
    }

    fn push<E: Display + 'static>(&mut self, err: E, loc: Range<usize>) {
        let min_bytes = self.len + std::mem::size_of_val(&err);
        self.alloc.reserve(min_bytes);
        let ptr: *mut E = unsafe { self.alloc.as_mut_ptr().add(self.len).cast() };
        unsafe { ptr.write_unaligned(err) };

        let entry = ErrorEntry {
            offset: self.len,
            vtable: *vtable::<E>(),
            total_pushed: self.total_pushed,
            loc,
        };

        self.entries.push(entry);

        self.len += std::mem::size_of::<E>();
        self.total_pushed += 1;
    }

    /// Fetches the display value for an error stored at a given index.
    pub fn get(&self, i: usize) -> Option<(String, Range<usize>)> {
        let entry = self.entries.get(i)?;
        let ptr = unsafe { self.alloc.as_ptr().offset(entry.offset as isize) } as *mut ();
        Some(unsafe { ((entry.vtable.display)(ptr), entry.loc.clone()) })
    }

    /// Gets the total number of errors which have ever been pushed onto the stack. Truncating does not reduce this count.
    pub fn total_pushed(&self) -> usize {
        self.total_pushed
    }

    /// Returns the cursor position of the deepest error encountered so far.
    pub fn current_deepest(&self) -> usize {
        self.deepest
    }

    /// Sets the deepest error position, allowing overriding of error prioritization behavior.
    pub fn set_deepest(&mut self, deepest: usize) {
        self.deepest = deepest;
    }

    /// Returns the number of errors currently on the stack.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Removes all errors after the given index.
    pub fn truncate(&mut self, i: usize) {
        if i >= self.len() {
            return;
        }
        self.len = self.entries[i].offset;
        for entry in self.entries.drain(i..) {
            let ptr = unsafe { self.alloc.as_mut_ptr().offset(entry.offset as isize) } as *mut ();
            unsafe { (entry.vtable.drop)(ptr) }
        }
    }

    /// Returns an iterator over the stringified error values and positions in the stack.
    pub fn iter(&self) -> impl Iterator<Item = (String, Range<usize>)> {
        let mut i = 0;
        std::iter::from_fn(move || {
            let elem = self.get(i);
            i += 1;
            elem
        })
    }

    /// Applies a label to existing errors at this position, replacing any which have been generated
    /// at the exact position parsing began.
    pub fn label(&mut self, begin_cur: usize, errs_start: usize, label: &'static str) {
        if self.deepest == begin_cur {
            let mut entries_len = self.entries.len();
            // Truncate operation starting from the back, so unsafe truncation logic is duplicated
            for entry in self.entries.iter().rev() {
                if entry.total_pushed < errs_start {
                    break;
                }
                let ptr =
                    unsafe { self.alloc.as_mut_ptr().offset(entry.offset as isize) } as *mut ();
                unsafe { (entry.vtable.drop)(ptr) }
                self.len = entry.offset;
                entries_len -= 1;
            }
            self.entries.truncate(entries_len);
        }
        self.error(ParseError::ExpectedToken(label), begin_cur..begin_cur);
    }
}

impl Drop for ErrorStack {
    fn drop(&mut self) {
        self.truncate(0);
    }
}
