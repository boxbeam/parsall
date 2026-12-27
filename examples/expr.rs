use std::num::ParseFloatError;

use parsall::*;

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
    Digits {('0'..='9').label("digit").rep()}

    Float "number" -> f64, ParseFloatError {
        @s=(Digits, ('.', Digits).opt()).slice() => s.parse()
    }

    Op -> Operation {
        "+" => Operation::Add;
        "-" => Operation::Sub;
        "/" => Operation::Div;
        "*" => Operation::Mul;
    }

    Add -> f64 {
        Mul.delim_by( (['+', '-'].peek(), Op).label("operator").pad() ).reduce(operate)
    }

    Mul -> f64 {
        Term.delim_by( (['*', '/'].peek(), Op).label("operator").pad() ).reduce(operate)
    }

    Neg -> f64 { "-", Sep, @t=Term => -t }

    Term -> f64 { Neg; Float; Expr.pad().wrap("(", ")") }

    pub Expr -> f64 { Add }
}

fn main() {
    repl(Expr);
}
