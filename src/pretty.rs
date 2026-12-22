use std::{
    collections::HashSet,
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
    format: Option<Format>,
    c: char,
}

impl Display for ColorChar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(format) = self.format {
            write!(f, "{format}")?;
        }
        write!(f, "{}", self.c)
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
pub struct Format(Style, Color);

impl Display for Format {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "\x1b[{};{}", self.0.code(), self.1.code())
    }
}

pub struct PrettyOptions {
    pub error_format: Format,
    pub underline: char,
    pub caret: char,
}

impl Default for PrettyOptions {
    fn default() -> Self {
        Self {
            error_format: Format(Style::Bold, Color::Red),
            underline: Default::default(),
            caret: Default::default(),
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

#[derive(Default)]
pub struct PrettyBuffer {
    pub lines: Vec<Vec<ColorChar>>,
    width: usize,
}

impl PrettyBuffer {
    fn ensure_width(&mut self, min_width: usize) {
        if self.width >= min_width {
            return;
        }
        self.width = min_width;
        for line in &mut self.lines {
            while line.len() < min_width {
                line.push(ColorChar::default());
            }
        }
    }

    pub fn insert_line(&mut self, i: usize, line: &str) {
        self.ensure_width(line.len());
        let mut buffer = vec![ColorChar::default(); self.width];
        for (src, dst) in line.chars().zip(buffer.iter_mut()) {
            dst.c = src;
        }
        self.lines.insert(i, buffer);
    }

    pub fn push(&mut self, line: &str) {
        self.insert_line(self.lines.len(), line)
    }

    pub fn format_span(&mut self, i: usize, span: Range<usize>, format: Format) {
        let line = &mut self.lines[i];
        for i in span {
            line[i].format.replace(format);
        }
    }

    pub fn highlight(&mut self, i: usize, span: Range<usize>, format: Format) {
        self.ensure_width(span.end + 1);
        self.insert_line(i, "");
        self.lines[i][span.end] = ColorChar {
            format: Some(format),
            c: '^',
        };
    }

    pub fn fill_span(&mut self, i: usize, span: Range<usize>, c: ColorChar) {
        let line = &mut self.lines[i];
        for i in span {
            line[i] = c;
        }
    }

    pub fn build(self) -> String {
        let mut buffer = String::new();
        let mut lines = vec![];
        for line in self.lines {
            for c in line {
                write!(buffer, "{c}\x1b[0m").unwrap();
            }
            lines.push(buffer);
            buffer = String::new();
        }
        lines.join("\n")
    }
}
