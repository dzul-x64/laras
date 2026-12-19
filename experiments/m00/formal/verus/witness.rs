// M00 comparative witness: the frozen u8 contract in Verus.
// This is an arithmetic witness only; Verus has no x86 machine model.
use vstd::prelude::*;

verus! {

spec fn usum(a: u8, b: u8) -> nat {
    a as nat + b as nat
}

fn checked_add(a: u8, b: u8) -> (r: Option<u8>)
    ensures
        match r {
            Some(v) => usum(a, b) < 256 && v as nat == usum(a, b),
            None => usum(a, b) >= 256,
        },
{
    let s: u16 = (a as u16) + (b as u16);
    if s < 256 {
        let v: u8 = s as u8;
        Some(v)
    } else {
        None
    }
}

fn wrapping_add(a: u8, b: u8) -> (r: u8)
    ensures
        r as nat == usum(a, b) % 256,
{
    let s: u16 = (a as u16) + (b as u16);
    let r: u8 = (s % 256) as u8;
    r
}

} // verus!

fn main() {}
