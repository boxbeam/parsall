use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
    fmt::{Display, Write},
    hash::Hash,
    ops::{Range, RangeBounds},
    slice::SliceIndex,
};

use unicode_width::UnicodeWidthStr;

pub trait ErrorInspector {
    fn inspect(&mut self, errors: &mut Vec<(String, Range<usize>)>);
}

pub struct MergeExpected;

fn dedup<T>(v: &mut Vec<T>)
where
    T: Hash + Eq,
{
    let mut seen = HashSet::new();
    let mut to_remove = vec![];

    for (i, elem) in v.iter().enumerate() {
        if !seen.insert(elem) {
            to_remove.push(i);
        }
    }

    for i in to_remove.into_iter().rev() {
        v.remove(i);
    }
}

impl ErrorInspector for MergeExpected {
    fn inspect(&mut self, errors: &mut Vec<(String, Range<usize>)>) {
        dedup(errors);
        let mut expected = vec![];
        let mut last_loc = 0..0;
        let prefix = "Expected ";
        for (error, loc) in errors.iter() {
            last_loc = loc.clone();
            if let Some(msg) = error.strip_prefix(prefix) {
                expected.push(msg);
                expected.push(", ");
            }
        }

        expected.pop();
        expected.reverse();

        if expected.len() <= 1 {
            return;
        }

        let or_ind = expected.len().saturating_sub(2);
        if let Some(s) = expected.get_mut(or_ind)
            && *s == ", "
        {
            if or_ind == 1 {
                *s = " or ";
            } else {
                *s = ", or ";
            }
        }
        let line = format!("Expected one of {}", expected.join(""));
        errors.retain(|(e, _)| !e.starts_with(prefix));
        errors.push((line, last_loc));
    }
}

#[derive(Copy, Clone)]
pub struct ColorChar {
    pub format: Option<Formatting>,
    pub c: char,
}

impl Display for ColorChar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(format) = self.format {
            write!(f, "{format}")?;
        }
        write!(f, "{}\x1b[0m", self.c)
    }
}

impl Default for ColorChar {
    fn default() -> Self {
        Self {
            format: Default::default(),
            c: ' ',
        }
    }
}

pub struct ColorString {
    chars: Vec<ColorChar>,
}

impl Display for ColorString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for c in &self.chars {
            write!(f, "{c}")?;
        }
        Ok(())
    }
}

impl ColorString {
    pub fn new() -> Self {
        Self { chars: vec![] }
    }

    pub fn from_str(s: &str) -> Self {
        Self {
            chars: s.chars().map(|c| ColorChar { c, format: None }).collect(),
        }
    }

    pub fn formatted(s: &str, format: Formatting) -> Self {
        Self {
            chars: s
                .chars()
                .map(|c| ColorChar {
                    c,
                    format: Some(format),
                })
                .collect(),
        }
    }

    pub fn format_span(&mut self, range: impl RangeBounds<usize>, format: Formatting) {
        let start = match range.start_bound() {
            std::ops::Bound::Included(s) => *s,
            std::ops::Bound::Excluded(s) => s + 1,
            std::ops::Bound::Unbounded => 0,
        };
        let end = match range.end_bound() {
            std::ops::Bound::Included(s) => s + 1,
            std::ops::Bound::Excluded(s) => *s,
            std::ops::Bound::Unbounded => self.len(),
        };
        for c in &mut self.chars[start..end] {
            c.format = Some(format);
        }
    }

    pub fn push(&mut self, s: &str) {
        self.chars
            .extend(s.chars().map(|c| ColorChar { c, format: None }))
    }

    pub fn push_formatted(&mut self, s: &str, format: Formatting) {
        self.chars.extend(s.chars().map(|c| ColorChar {
            c,
            format: Some(format),
        }))
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }
}

#[derive(Default, Clone, Copy)]
pub enum Style {
    #[default]
    Regular,
    Bold,
    Underline,
}

impl Style {
    pub fn code(&self) -> &'static str {
        match self {
            Style::Regular => "0",
            Style::Bold => "1",
            Style::Underline => "4",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Color {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Purple,
    Cyan,
    White,
    Gray,
}

#[derive(Clone, Copy)]
pub struct Formatting(pub Style, pub Color);

impl Display for Formatting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\x1b[{};{}", self.0.code(), self.1.code())
    }
}

#[derive(Clone)]
pub struct PrettyOptions {
    pub error_format: Formatting,
    pub column_format: Formatting,
    pub line_format: Formatting,
    pub divider: ColorChar,
    pub underline: char,
    pub caret: char,
}

impl Default for PrettyOptions {
    fn default() -> Self {
        Self {
            error_format: Formatting(Style::Bold, Color::Red),
            column_format: Formatting(Style::Regular, Color::Gray),
            line_format: Formatting(Style::Bold, Color::Cyan),
            divider: ColorChar {
                format: Some(Formatting(Style::Bold, Color::Blue)),
                c: '|',
            },
            underline: '_',
            caret: '^',
        }
    }
}

impl Color {
    pub fn code(&self) -> &'static str {
        match self {
            Color::Black => "30m",
            Color::Red => "31m",
            Color::Green => "32m",
            Color::Yellow => "33m",
            Color::Blue => "34m",
            Color::Purple => "35m",
            Color::Cyan => "36m",
            Color::White => "37m",
            Color::Gray => "90m",
        }
    }
}

pub struct Line {
    prefix: Option<ColorString>,
    line: ColorString,
    divider: Option<ColorChar>,
}

#[derive(Default)]
pub struct PrettyBuffer {
    pub lines: Vec<Line>,
}

impl PrettyBuffer {
    fn last(&self) -> usize {
        self.lines.len() - 1
    }

    pub fn push(&mut self, line: ColorString, divider: Option<ColorChar>) {
        self.lines.push(Line {
            line,
            prefix: None,
            divider,
        });
    }

    pub fn underline(
        &mut self,
        span: Range<usize>,
        format: Formatting,
        fill: char,
        pointer: char,
        divider: ColorChar,
    ) {
        let mut line = ColorString::new();
        line.push(&" ".repeat(span.start));
        line.push_formatted(&fill.to_string().repeat(span.end - span.start), format);
        line.chars.push(ColorChar {
            format: Some(format),
            c: pointer,
        });
        self.push(line, Some(divider));
    }

    pub fn prefix(&mut self, pfx: ColorString) {
        let i = self.last();
        self.lines[i].prefix = Some(pfx);
    }

    pub fn build(self) -> Result<String, std::fmt::Error> {
        let mut buffer = String::new();
        let longest_prefix = self
            .lines
            .iter()
            .filter_map(|l| Some(l.prefix.as_ref()?.len()))
            .max()
            .unwrap_or(0);
        let mut lines = vec![];
        for line in self.lines {
            if longest_prefix > 0 {
                let mut pad_len = longest_prefix + 1;
                if let Some(prefix) = line.prefix {
                    pad_len -= prefix.len();
                    write!(buffer, "{prefix}")?;
                }
                for _ in 0..pad_len {
                    write!(buffer, " ")?;
                }

                if let Some(divider) = line.divider {
                    write!(buffer, "{} ", divider)?;
                } else {
                    write!(buffer, "  ")?;
                }
            }
            write!(buffer, "{}", line.line)?;
            lines.push(buffer);
            buffer = String::new();
        }
        Ok(lines.join("\n"))
    }
}

pub fn location(s: &str, byte: usize) -> CodeLocation {
    let line = s[..byte].chars().filter(|c| *c == '\n').count() + 1;

    let mut col = 1;
    let mut col_byte = 0;

    for c in s[..byte].chars().rev().take_while(|c| *c != '\n') {
        col += 1;
        col_byte += c.len_utf8();
    }
    CodeLocation {
        col,
        line,
        byte,
        col_byte,
    }
}

fn grab_line(s: &str, byte: usize) -> &str {
    let before: usize = s[..byte]
        .chars()
        .rev()
        .take_while(|c| *c != '\n')
        .map(|c| c.len_utf8())
        .sum();

    let after: usize = s[byte..]
        .chars()
        .take_while(|c| *c != '\n')
        .map(|c| c.len_utf8())
        .sum();

    let range = byte - before..byte + after;
    &s[range]
}

pub fn pretty(mut errs: Vec<(String, Range<usize>)>, source: &'_ str) -> RichErrors<'_> {
    MergeExpected.inspect(&mut errs);
    let mut rich = vec![];
    for (error, loc) in errs {
        let start = location(source, loc.start);
        let end = location(source, loc.end);
        let snippet = CodeSnippet {
            source,
            loc: start..end,
            file_name: None,
        };
        let err = RichError { snippet, error };
        rich.push(err);
    }
    RichErrors { errors: rich }
}

pub struct RichErrors<'a> {
    pub errors: Vec<RichError<'a>>,
}

impl Display for RichErrors<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, error) in self.errors.iter().enumerate() {
            let mut buffer = PrettyBuffer::default();
            error.display(&mut buffer, &PrettyOptions::default());
            write!(f, "{}", buffer.build()?)?;
            if i + 1 != self.errors.len() {
                write!(f, "\n\n")?;
            }
        }
        Ok(())
    }
}

pub struct RichError<'a> {
    pub snippet: CodeSnippet<'a>,
    pub error: String,
}

pub struct CodeLocation {
    col: usize,
    col_byte: usize,
    line: usize,
    byte: usize,
}

pub struct CodeSnippet<'a> {
    source: &'a str,
    loc: Range<CodeLocation>,
    file_name: Option<&'a OsStr>,
}

fn line_prefix(line: usize, col: usize, options: &PrettyOptions) -> ColorString {
    let mut prefix = ColorString::new();
    prefix.push_formatted(&line.to_string(), options.line_format);
    prefix.push_formatted(":", options.column_format);
    prefix.push_formatted(&col.to_string(), options.column_format);
    prefix
}

/// Rebuild a line to convert tabs into four spaces, and adjust character indices within the line accordingly
fn replace_tabs(line: &str, start_col: &mut usize, end_col: &mut usize) -> String {
    let mut rebuilt_line = String::new();
    let mut byte = 0;
    for c in line.chars() {
        if c == '\t' {
            rebuilt_line.push_str("    ");
            if *start_col >= byte {
                *start_col += 3;
            }
            if *end_col >= byte {
                *end_col += 3;
            }
            byte += 3;
        } else {
            rebuilt_line.push(c);
        }
        byte += c.len_utf8();
    }
    rebuilt_line
}

impl<'a> CodeSnippet<'a> {
    pub fn display(&self, buffer: &mut PrettyBuffer, options: &PrettyOptions) {
        if self.loc.start.line == self.loc.end.line {
            let mut start_col = self.loc.start.col_byte;
            let mut end_col = self.loc.end.col_byte;

            let line = grab_line(self.source, self.loc.start.byte);
            let rebuilt_line = replace_tabs(line, &mut start_col, &mut end_col);
            // Adjust for nonstandard character widths
            let start_col = rebuilt_line[0..start_col].width();
            let end_col = rebuilt_line[0..end_col].width();

            buffer.push(ColorString::from_str(&rebuilt_line), Some(options.divider));
            let prefix = line_prefix(self.loc.end.line, self.loc.end.col, options);
            buffer.prefix(prefix);
            let range = start_col..end_col;
            buffer.underline(
                range,
                options.error_format,
                options.underline,
                options.caret,
                options.divider,
            );
        } else if self.loc.end.line > 0 && self.loc.start.line == self.loc.end.line - 1 {
            todo!("Multiline snippets")
        } else {
            todo!("Multiline snippets")
        }
    }
}

impl<'a> RichError<'a> {
    pub fn display(&self, buffer: &mut PrettyBuffer, options: &PrettyOptions) {
        self.snippet.display(buffer, options);
        let line = ColorString::formatted(&self.error, options.error_format);
        buffer.push(line, Some(options.divider));
    }
}
