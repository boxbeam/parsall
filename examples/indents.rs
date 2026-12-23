use parsall::*;

struct Indents;

impl Format for Indents {
    type Input = str;
    type Context = usize;
    type Whitespace = Sep;
}

fn main() {}
