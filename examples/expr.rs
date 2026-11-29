use parsall::prelude::*;

fn operate(l: f64, o: Operation, r: f64) -> f64 {
    match o {
        Operation::Add => l + r,
        Operation::Mul => l * r,
        Operation::Div => l / r,
        Operation::Sub => l - r,
    }
}

enum Operation {
    Add,
    Mul,
    Div,
    Sub,
}

parsers! {
    Digits(('0'..='9').rep().opt());
    Float((Digits, ('.', Digits).opt()).slice().try_map(str::parse)) -> f64;

    Op(pmatch! {
        "+" => Operation::Add,
        "-" => Operation::Sub,
        "/" => Operation::Div,
        "*" => Operation::Mul,
    }) -> Operation;

    Add(Mul.delim_by((['+', '-'].lookahead(), Op).pad()).reduce(operate)) -> f64;
    Mul(Term.delim_by((['*', '/'].lookahead(), Op).pad()).reduce(operate)) -> f64;
    Neg('-', sep, Term.map(|i| -i)) -> f64;
    Term(Neg.or(Float).or(expr.pad().wrapped("(", ")"))) -> f64;

    pub expr(Add) -> f64;
}

fn main() {
    Parser::repl(expr);
}
