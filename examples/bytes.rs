use parsall::*;

struct Bytes;

impl Format for Bytes {
    type Input = [u8];
    type Context = ();

    type Whitespace = WS;
}

parsers! {
    #![format(Bytes)]
    WS {}
}

fn main() {}
