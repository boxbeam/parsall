// This example implements a *simplified* URL grammar for illustration purposes!
// It's not suited for production use.

use std::ops::{Range, RangeTo};

use parsall::{chain::Keep, pretty::*, *};

struct Url {
    str: String,
    ranges: UrlRanges,
}

struct UrlRanges {
    scheme: RangeTo<usize>,
    authority: Option<Range<usize>>,
    path: Range<usize>,
    query: Option<Range<usize>>,
    fragment: Option<Range<usize>>,
}

parsers! {
    Ranges -> UrlRanges {
        @scheme=Scheme, ':', @hier_part=HierPart, @query=('?', QueryOrFragment).opt(), @fragment=('#', QueryOrFragment).opt() =>{
            let (authority, path) = hier_part;
            UrlRanges { scheme: ..scheme.end, authority, path, query, fragment }
        }
    }

    UrlParser -> Url {
        parser_fn::<_, _, _, Keep>(|input, errs, ctx| {
            let (len, ranges) = Ranges.parse(input, errs, ctx)?;
            let url = Url {
                str: input.slice()[..len].to_string(),
                ranges
            };
            Some((len, url))
        })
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
        ).span().map(|s| s.span);
    }

    Authority -> Range<usize> {
        char_filter(|c| {
            c.is_ascii_alphanumeric()
                || "-._~!$&'()*+,;=".contains(c)
        }).rep_opt().span().map(|s| s.span);
    }

    Segment {
        char_filter(|c| {
            c.is_ascii_alphanumeric()
                || "+._~!$&'()*+,;=:@".contains(c)
        }).drop().rep();
    }

    PathAbsolute -> Range<usize> {
        ('/', Segment.opt()).rep_opt().span().map(|s| s.span);
    }

    PathRelative -> Range<usize> {
        (Segment, ('/', Segment.opt()).rep_opt()).span().map(|s| s.span);
    }

    QueryOrFragment -> Range<usize> {
        char_filter(|c| {
            c.is_ascii_alphanumeric()
                || "-._~/?=".contains(c)
        }).rep_opt().span().map(|s| s.span);
    }
}

impl std::fmt::Debug for Url {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = ColorString::from_str(&self.str);
        s.format_span(
            self.ranges.scheme.clone(),
            Formatting(Style::Bold, Color::Red),
        );
        if let Some(authority) = &self.ranges.authority {
            s.format_span(authority.clone(), Formatting(Style::Bold, Color::Green));
        }
        s.format_span(
            self.ranges.path.clone(),
            Formatting(Style::Bold, Color::Cyan),
        );
        if let Some(query) = &self.ranges.query {
            s.format_span(query.clone(), Formatting(Style::Bold, Color::Purple));
        }
        if let Some(fragment) = &self.ranges.fragment {
            s.format_span(fragment.clone(), Formatting(Style::Bold, Color::Blue));
        }
        write!(f, "{s}")
    }
}

fn main() {
    repl(UrlParser);
}
