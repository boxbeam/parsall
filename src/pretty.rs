use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
    fmt::{Display, Write},
    hash::Hash,
    ops::Range,
};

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
}

#[derive(Clone, Copy)]
pub struct Formatting(Style, Color);

impl Display for Formatting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\x1b[{};{}", self.0.code(), self.1.code())
    }
}

#[derive(Clone)]
pub struct PrettyOptions {
    pub error_format: Formatting,
    pub line_number_format: Formatting,
    pub underline: char,
    pub caret: char,
}

impl Default for PrettyOptions {
    fn default() -> Self {
        Self {
            error_format: Formatting(Style::Bold, Color::Red),
            underline: '_',
            caret: '^',
            line_number_format: Formatting(Style::Bold, Color::Blue),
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
        }
    }
}

pub struct Line {
    prefix: Option<Vec<ColorChar>>,
    line: Vec<ColorChar>,
    separator: bool,
}

#[derive(Default)]
pub struct PrettyBuffer {
    pub divider: ColorChar,
    pub lines: Vec<Line>,
    width: usize,
}

impl PrettyBuffer {
    fn ensure_width(&mut self, min_width: usize) {
        if self.width >= min_width {
            return;
        }
        self.width = min_width;
        for line in &mut self.lines {
            while line.line.len() < min_width {
                line.line.push(ColorChar::default());
            }
        }
    }

    fn last(&self) -> usize {
        self.lines.len() - 1
    }

    pub fn push(&mut self, line: &str, separator: bool) {
        self.ensure_width(line.len());
        let mut buffer = vec![ColorChar::default(); self.width];
        for (src, dst) in line.chars().zip(buffer.iter_mut()) {
            dst.c = src;
        }
        self.lines.push(Line {
            line: buffer,
            prefix: None,
            separator,
        });
    }

    pub fn format_span(&mut self, span: Range<usize>, format: Formatting) {
        let i = self.last();
        let line = &mut self.lines[i];
        for i in span {
            line.line[i].format.replace(format);
        }
    }

    pub fn highlight(&mut self, span: Range<usize>, format: Formatting, fill: char, pointer: char) {
        self.ensure_width(span.end + 1);
        self.push("", false);
        let last = self.last();
        for i in span.start..span.end {
            self.lines[last].line[i] = ColorChar {
                format: Some(format),
                c: fill,
            };
        }
        self.lines[last].line[span.end] = ColorChar {
            format: Some(format),
            c: pointer,
        };
    }

    pub fn fill_span(&mut self, span: Range<usize>, c: ColorChar) {
        let i = self.last();
        let line = &mut self.lines[i];
        for i in span {
            line.line[i] = c;
        }
    }

    pub fn prefix(&mut self, pfx: &str, format: Formatting) {
        let i = self.last();
        let mut prefix = vec![];
        for c in pfx.chars() {
            prefix.push(ColorChar {
                format: Some(format),
                c,
            })
        }
        self.lines[i].prefix = Some(prefix);
    }

    pub fn build(self) -> String {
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
                    for c in prefix {
                        write!(buffer, "{c}").unwrap();
                    }
                }
                for _ in 0..pad_len {
                    write!(buffer, " ").unwrap();
                }

                if line.separator {
                    write!(buffer, "{} ", self.divider).unwrap();
                } else {
                    write!(buffer, "  ").unwrap();
                }
            }
            for c in line.line {
                write!(buffer, "{c}").unwrap();
            }
            lines.push(buffer);
            buffer = String::new();
        }
        lines.join("\n")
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

impl<'a> CodeSnippet<'a> {
    pub fn display(&self, buffer: &mut PrettyBuffer, options: &PrettyOptions) {
        if self.loc.start.line == self.loc.end.line {
            buffer.push(grab_line(self.source, self.loc.start.byte), true);
            buffer.prefix(&self.loc.start.line.to_string(), options.line_number_format);
            let range = self.loc.start.col_byte..self.loc.end.col_byte;
            buffer.highlight(
                range,
                options.error_format,
                options.underline,
                options.caret,
            );
        } else if self.loc.end.line > 0 && self.loc.start.line == self.loc.end.line - 1 {
            todo!("Multiline snippets")
        } else {
            todo!("Multiline snippets")
        }
    }
}
