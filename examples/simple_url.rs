// This example implements a *simplified* URL grammar for illustration purposes!
// It's not suited for production use.

use std::{
    io::Write,
    ops::{Range, RangeTo},
};

use parsall::{Parser, char_filter, parsers, pretty};

struct Url {
    str: String,
    ranges: UrlRanges,
}

impl Url {
    fn from_str(s: &str) -> Result<Self, Vec<(String, Range<usize>)>> {
        let ranges = UrlParser.try_match_full(s)?;
        Ok(Self {
            str: s.to_owned(),
            ranges,
        })
    }

    fn scheme(&self) -> &str {
        unsafe { str::from_utf8_unchecked(&self.str.as_bytes()[self.ranges.scheme]) }
    }

    fn authority(&self) -> Option<&str> {
        let range = self.ranges.authority.clone()?;
        Some(unsafe { str::from_utf8_unchecked(&self.str.as_bytes()[range]) })
    }

    fn path(&self) -> &str {
        unsafe { str::from_utf8_unchecked(&self.str.as_bytes()[self.ranges.path.clone()]) }
    }

    fn query(&self) -> Option<&str> {
        let range = self.ranges.query.clone()?;
        Some(unsafe { str::from_utf8_unchecked(&self.str.as_bytes()[range]) })
    }

    fn fragment(&self) -> Option<&str> {
        let range = self.ranges.fragment.clone()?;
        Some(unsafe { str::from_utf8_unchecked(&self.str.as_bytes()[range]) })
    }
}

struct UrlRanges {
    scheme: RangeTo<usize>,
    authority: Option<Range<usize>>,
    path: Range<usize>,
    query: Option<Range<usize>>,
    fragment: Option<Range<usize>>,
}

parsers! {
    pub(crate) UrlParser -> UrlRanges {
        @scheme=Scheme, ':', @hier_part=HierPart, @query=('?', QueryOrFragment).opt(), @fragment=('#', QueryOrFragment).opt() =>{
            let (authority, path) = hier_part;
            UrlRanges { scheme: ..scheme.end, authority, path, query, fragment }
        }
    }

    HierPart -> (Option<Range<usize>>, Range<usize>) {
        "//", @authority=Authority, @path=PathAbsolute => (Some(authority), path);
        @path=PathRelative => (None, path);
        @path=PathAbsolute => (None, path);
    }

    Scheme -> Range<usize> {
        (
            char_filter(|c| c.is_ascii_alphabetic()),
            char_filter(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)).rep_opt()
        ).spanned().map(|s| s.span);
    }

    Authority -> Range<usize> {
        char_filter(|c| {
            c.is_ascii_alphanumeric()
                || "-._~!$&'()*+,;=".contains(c)
        }).rep_opt().spanned().map(|s| s.span);
    }

    Segment {
        char_filter(|c| {
            c.is_ascii_alphanumeric()
                || "+._~!$&'()*+,;=:@".contains(c)
        }).drop().rep();
    }

    PathAbsolute -> Range<usize> {
        ('/', Segment.opt()).rep_opt().spanned().map(|s| s.span);
    }

    PathRelative -> Range<usize> {
        (Segment, ('/', Segment.opt()).rep_opt()).spanned().map(|s| s.span);
    }

    QueryOrFragment -> Range<usize> {
        char_filter(|c| {
            c.is_ascii_alphanumeric()
                || "-._~/?=".contains(c)
        }).rep_opt().spanned().map(|s| s.span);
    }
}

fn main() {
    print!("> ");
    std::io::stdout().flush().unwrap();
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        println!();

        let result = Url::from_str(&line);

        match result {
            Err(errs) => println!("{}", pretty::pretty(errs, &line)),
            Ok(url) => {
                print!("\x1b[1;31m{}", url.scheme());
                print!("\x1b[0;37m:");
                if let Some(authority) = url.authority() {
                    print!("//\x1b[1;32m{authority}");
                }
                print!("\x1b[1;36m{}", url.path());
                if let Some(query) = url.query() {
                    print!("\x1b[0;37m?\x1b[1;35m{query}");
                }
                if let Some(fragment) = url.fragment() {
                    print!("\x1b[0;37m?\x1b[1;34m{fragment}");
                }

                print!("\x1b[0m");
            }
        }

        print!("\n> ");
        std::io::stdout().flush().unwrap();
    }
    std::process::exit(0);
}
