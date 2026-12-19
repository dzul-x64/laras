#![no_std]
extern crate alloc;

use alloc::boxed::Box;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    ConstU8(u16),
    Copy(Box<Expr>),
    CheckedAddU8 {
        a: Box<Expr>,
        b: Box<Expr>,
        exact: bool,
    },
    WrapAddU8 {
        a: Box<Expr>,
        b: Box<Expr>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptResult {
    Ok(u16),
    TrapOverflow,
}

pub fn eval(e: &Expr) -> OptResult {
    match e {
        Expr::ConstU8(v) => OptResult::Ok(v % 256),
        Expr::Copy(inner) => eval(inner),
        Expr::CheckedAddU8 { a, b, .. } => match (eval(a), eval(b)) {
            (OptResult::Ok(x), OptResult::Ok(y)) => {
                if x + y < 256 {
                    OptResult::Ok(x + y)
                } else {
                    OptResult::TrapOverflow
                }
            }
            _ => OptResult::TrapOverflow,
        },
        Expr::WrapAddU8 { a, b } => match (eval(a), eval(b)) {
            (OptResult::Ok(x), OptResult::Ok(y)) => OptResult::Ok((x + y) % 256),
            _ => OptResult::TrapOverflow,
        },
    }
}

pub fn fold_const(e: Expr) -> Expr {
    match e {
        Expr::CheckedAddU8 {
            a,
            b,
            exact: false,
        } => match (*a, *b) {
            (Expr::ConstU8(x), Expr::ConstU8(y)) => {
                let rx = x % 256;
                let ry = y % 256;
                if rx + ry < 256 {
                    Expr::ConstU8(rx + ry)
                } else {
                    Expr::CheckedAddU8 {
                        a: Box::new(Expr::ConstU8(rx)),
                        b: Box::new(Expr::ConstU8(ry)),
                        exact: false,
                    }
                }
            }
            (a, b) => Expr::CheckedAddU8 {
                a: Box::new(a),
                b: Box::new(b),
                exact: false,
            },
        },
        Expr::WrapAddU8 { a, b } => match (*a, *b) {
            (Expr::ConstU8(x), Expr::ConstU8(y)) => Expr::ConstU8(((x % 256) + (y % 256)) % 256),
            (a, b) => Expr::WrapAddU8 {
                a: Box::new(a),
                b: Box::new(b),
            },
        },
        other => other,
    }
}

pub fn prop_copy(e: Expr) -> Expr {
    match e {
        Expr::ConstU8(v) => Expr::ConstU8(v),
        Expr::Copy(inner) => prop_copy(*inner),
        Expr::CheckedAddU8 { a, b, exact } => Expr::CheckedAddU8 {
            a: Box::new(prop_copy(*a)),
            b: Box::new(prop_copy(*b)),
            exact,
        },
        Expr::WrapAddU8 { a, b } => Expr::WrapAddU8 {
            a: Box::new(prop_copy(*a)),
            b: Box::new(prop_copy(*b)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trap_and_exact_preserving_const_fold() {
        let ok = Expr::CheckedAddU8 {
            a: Box::new(Expr::ConstU8(100)),
            b: Box::new(Expr::ConstU8(25)),
            exact: false,
        };
        assert_eq!(fold_const(ok.clone()), Expr::ConstU8(125));
        assert_eq!(eval(&fold_const(ok.clone())), eval(&ok));

        let ov = Expr::CheckedAddU8 {
            a: Box::new(Expr::ConstU8(200)),
            b: Box::new(Expr::ConstU8(100)),
            exact: false,
        };
        assert_eq!(eval(&fold_const(ov.clone())), OptResult::TrapOverflow);
        assert_eq!(eval(&fold_const(ov.clone())), eval(&ov));

        let exact = Expr::CheckedAddU8 {
            a: Box::new(Expr::ConstU8(1)),
            b: Box::new(Expr::ConstU8(2)),
            exact: true,
        };
        assert_eq!(fold_const(exact.clone()), exact);

        let wrap = Expr::WrapAddU8 {
            a: Box::new(Expr::ConstU8(255)),
            b: Box::new(Expr::ConstU8(5)),
        };
        assert_eq!(fold_const(wrap.clone()), Expr::ConstU8(4));
        assert_eq!(eval(&fold_const(wrap.clone())), eval(&wrap));

        let copied = Expr::CheckedAddU8 {
            a: Box::new(Expr::Copy(Box::new(Expr::ConstU8(200)))),
            b: Box::new(Expr::Copy(Box::new(Expr::Copy(Box::new(Expr::ConstU8(100)))))),
            exact: false,
        };
        let propagated = prop_copy(copied.clone());
        assert_eq!(eval(&propagated), OptResult::TrapOverflow);
        assert_eq!(eval(&propagated), eval(&copied));
    }
}
