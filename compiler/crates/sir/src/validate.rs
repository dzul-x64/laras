use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use laras_frontend::ScalarType;

use crate::ir::{BlockId, SirBlock, SirFn, SirInstr, SirModule, SirTerm, SlotId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SirValError {
    BadEntry(BlockId),
    DupBlock(BlockId),
    BadTarget(BlockId, BlockId),
    UndefSlot(BlockId, SlotId),
    UninitUse(BlockId, SlotId),
    TypeMismatch(BlockId, String),
}

impl fmt::Display for SirValError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadEntry(bb) => write!(f, "BAD_ENTRY bb{}", bb),
            Self::DupBlock(bb) => write!(f, "DUP_BLOCK bb{}", bb),
            Self::BadTarget(fr, to) => write!(f, "BAD_TARGET bb{}->bb{}", fr, to),
            Self::UndefSlot(bb, s) => write!(f, "UNDEF_SLOT bb{} %{}", bb, s),
            Self::UninitUse(bb, s) => write!(f, "UNINIT_USE bb{} %{}", bb, s),
            Self::TypeMismatch(bb, m) => write!(f, "TYPE_MISMATCH bb{}: {}", bb, m),
        }
    }
}

fn instr_uses(i: &SirInstr) -> Vec<SlotId> {
    match i {
        SirInstr::ConstInt { .. }
        | SirInstr::ConstBool { .. }
        | SirInstr::AddrOfLocal { .. }
        | SirInstr::AddrOfGlobal { .. } => Vec::new(),
        SirInstr::Copy { src, .. }
        | SirInstr::BitNot { src, .. }
        | SirInstr::LogNot { src, .. } => vec![*src],
        SirInstr::LoadMem { addr, .. } => vec![*addr],
        SirInstr::StoreMem { addr, src, .. } => vec![*addr, *src],
        SirInstr::Syscall { num, args, .. } => {
            vec![*num, args[0], args[1], args[2], args[3], args[4], args[5]]
        }
        SirInstr::WrapBin { lhs, rhs, .. } | SirInstr::PureBin { lhs, rhs, .. } => {
            vec![*lhs, *rhs]
        }
        SirInstr::Call { args, .. } => args.clone(),
    }
}

fn instr_def(i: &SirInstr) -> Option<SlotId> {
    match i {
        SirInstr::ConstInt { dst, .. }
        | SirInstr::ConstBool { dst, .. }
        | SirInstr::Copy { dst, .. }
        | SirInstr::BitNot { dst, .. }
        | SirInstr::LogNot { dst, .. }
        | SirInstr::WrapBin { dst, .. }
        | SirInstr::PureBin { dst, .. }
        | SirInstr::AddrOfLocal { dst, .. }
        | SirInstr::AddrOfGlobal { dst, .. }
        | SirInstr::LoadMem { dst, .. }
        | SirInstr::Syscall { dst, .. } => Some(*dst),
        SirInstr::StoreMem { .. } => None,
        SirInstr::Call { dst, .. } => *dst,
    }
}

fn term_uses(t: &SirTerm) -> Vec<SlotId> {
    match t {
        SirTerm::Goto { .. } | SirTerm::Trap { .. } | SirTerm::Ret { val: None, .. } => Vec::new(),
        SirTerm::Ret { val: Some(v), .. } | SirTerm::RawExit { code: v, .. } => vec![*v],
        SirTerm::Branch { cond, .. } => vec![*cond],
        SirTerm::CheckedBin { lhs, rhs, .. } => vec![*lhs, *rhs],
        SirTerm::CheckedNeg { src, .. } | SirTerm::CheckedCast { src, .. } => vec![*src],
        SirTerm::CheckedBounds { idx, len, .. } => vec![*idx, *len],
        SirTerm::CheckedSlice {
            avail_len,
            start,
            count,
            ..
        } => vec![*avail_len, *start, *count],
        SirTerm::CheckedOrigin {
            addr,
            witness_addr,
            origin,
            witness_origin,
            ..
        } => vec![*addr, *witness_addr, *origin, *witness_origin],
    }
}

fn term_def(t: &SirTerm) -> Option<SlotId> {
    match t {
        SirTerm::CheckedBin { dst, .. }
        | SirTerm::CheckedNeg { dst, .. }
        | SirTerm::CheckedCast { dst, .. } => Some(*dst),
        _ => None,
    }
}

fn intersect(a: &[SlotId], b: &[SlotId]) -> Vec<SlotId> {
    a.iter().copied().filter(|x| b.contains(x)).collect()
}

fn compute_out(b: &SirBlock, entry: &[SlotId]) -> Vec<SlotId> {
    let mut out = entry.to_vec();
    for i in &b.instrs {
        if let Some(d) = instr_def(i) {
            if !out.contains(&d) {
                out.push(d);
            }
        }
    }
    if let Some(d) = term_def(&b.term) {
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

pub fn validate_sir_fn(f: &SirFn) -> Result<(), SirValError> {
    if f.find_block(f.entry).is_none() {
        return Err(SirValError::BadEntry(f.entry));
    }
    let mut seen = Vec::with_capacity(f.blocks.len());
    for b in &f.blocks {
        if seen.contains(&b.id) {
            return Err(SirValError::DupBlock(b.id));
        }
        seen.push(b.id);
    }
    for b in &f.blocks {
        for t in b.term.succs() {
            if f.find_block(t).is_none() {
                return Err(SirValError::BadTarget(b.id, t));
            }
        }
    }

    let param_init: Vec<SlotId> = f.params.iter().map(|(s, _)| *s).collect();
    let mut in_map: Vec<(BlockId, Vec<SlotId>)> = vec![(f.entry, param_init)];
    let fuel = f.blocks.len() * 4 + 8;
    for _ in 0..fuel {
        let mut changed = false;
        for b in &f.blocks {
            let Some((_, b_in)) = in_map.iter().find(|(id, _)| *id == b.id).cloned() else {
                continue;
            };
            let out = compute_out(b, &b_in);
            let succ_pairs: Vec<(BlockId, Vec<SlotId>)> = match &b.term {
                SirTerm::CheckedBin {
                    ok_next, trap_bb, ..
                }
                | SirTerm::CheckedNeg {
                    ok_next, trap_bb, ..
                }
                | SirTerm::CheckedCast {
                    ok_next, trap_bb, ..
                } => vec![(*ok_next, out), (*trap_bb, b_in)],
                other => other.succs().into_iter().map(|s| (s, out.clone())).collect(),
            };
            for (succ, incoming) in succ_pairs {
                if let Some((_, cur)) = in_map.iter_mut().find(|(id, _)| *id == succ) {
                    let next = intersect(cur, &incoming);
                    if next.len() != cur.len() {
                        *cur = next;
                        changed = true;
                    }
                } else {
                    in_map.push((succ, incoming));
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }

    for b in &f.blocks {
        let Some((_, mut cur)) = in_map.iter().find(|(id, _)| *id == b.id).cloned() else {
            continue;
        };
        for i in &b.instrs {
            for u in instr_uses(i) {
                if f.slot_type(u).is_none() {
                    return Err(SirValError::UndefSlot(b.id, u));
                }
                if !cur.contains(&u) {
                    return Err(SirValError::UninitUse(b.id, u));
                }
            }
            if let SirInstr::LogNot { src, .. } = i {
                if f.slot_type(*src) != Some(ScalarType::Bool) {
                    return Err(SirValError::TypeMismatch(
                        b.id,
                        format!("lognot requires bool"),
                    ));
                }
            }
            if let Some(d) = instr_def(i) {
                if f.slot_type(d).is_none() {
                    return Err(SirValError::UndefSlot(b.id, d));
                }
                if !cur.contains(&d) {
                    cur.push(d);
                }
            }
        }
        for u in term_uses(&b.term) {
            if f.slot_type(u).is_none() {
                return Err(SirValError::UndefSlot(b.id, u));
            }
            if !cur.contains(&u) {
                return Err(SirValError::UninitUse(b.id, u));
            }
        }
        if let SirTerm::Branch { cond, .. } = b.term {
            if f.slot_type(cond) != Some(ScalarType::Bool) {
                return Err(SirValError::TypeMismatch(
                    b.id,
                    format!("branch condition must be bool"),
                ));
            }
        }
        if let Some(d) = term_def(&b.term) {
            if f.slot_type(d).is_none() {
                return Err(SirValError::UndefSlot(b.id, d));
            }
        }
    }
    Ok(())
}

pub fn validate_sir_module(m: &SirModule) -> Result<(), SirValError> {
    for f in &m.fns {
        validate_sir_fn(f)?;
    }
    Ok(())
}
