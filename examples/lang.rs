use parsall::{self, Parser, char_filter, parsers};

fn main() {
    println!(
        "{:#?}",
        Program
            .try_match_full("abcdef; g; hijkl; mn")
            .expect("failed to parse"),
    );
}

parsers! {
    pub Program -> Vec<String> { VarName.delim_by(";".pad()).collect().dbg() }
    pub VarName -> String { VarChar.slice().map(|s| s.to_string()).dbg() }
    VarChar { char_filter("", |c| !c.is_ascii_whitespace()).dbg().rep().dbg() }
}
