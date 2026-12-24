use parsall::{format::Format, *};

struct Bytes;

impl Format for Bytes {
    type Input = [u8];
    type Context = ();

    type Whitespace = [u8; 0];
}

parsers! {
    #![format(Bytes)]

    pub TestSequence "test sequence" { [83, 84], (83u8..=84u8).drop(), 'c', "hi" }
}

fn main() {
    let input = [83, 84, 83, 'c' as u8, 'h' as u8, 'i' as u8];
    let result = TestSequence.try_match_full(&input);
    println!("{result:?}");

    let input = [83, 85];
    let result = TestSequence.try_match_full(&input);
    println!("{result:?}");

    let input = [83, 84];
    let result = TestSequence.try_match_full(&input);
    println!("{result:?}");
}
