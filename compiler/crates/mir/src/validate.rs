use core::fmt;
use laras_sir::ir::BlockId;

use crate::ir::{MirFn, MirModule};
use crate::isa::IsaFeature;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirValError {
    BadEntry(BlockId),
    BadTarget(BlockId, BlockId),
    UnsupportedFeature(BlockId, IsaFeature),
    FlagClobber(BlockId),
    StaleFlag(BlockId),
}

impl fmt::Display for MirValError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadEntry(bb) => write!(f, "BAD_ENTRY bb{}", bb),
            Self::BadTarget(fr, to) => write!(f, "BAD_TARGET bb{}->bb{}", fr, to),
            Self::UnsupportedFeature(bb, ft) => {
                write!(f, "UNSUPPORTED_FEATURE bb{} {}", bb, ft.as_str())
            }
            Self::FlagClobber(bb) => write!(f, "FLAG_CLOBBER bb{}", bb),
            Self::StaleFlag(bb) => write!(f, "STALE_FLAG bb{}", bb),
        }
    }
}

pub fn validate_mir_fn(profile: &[IsaFeature], f: &MirFn) -> Result<(), MirValError> {
    if f.find_block(f.entry).is_none() {
        return Err(MirValError::BadEntry(f.entry));
    }
    for b in &f.blocks {
        for t in b.term.succs() {
            if f.find_block(t).is_none() {
                return Err(MirValError::BadTarget(b.id, t));
            }
        }
        let mut flag_live = false;
        let mut must_consume = false;
        for i in &b.instrs {
            let feat = i.req_feature();
            if !profile.contains(&feat) {
                return Err(MirValError::UnsupportedFeature(b.id, feat));
            }
            if i.reads_flags() && !flag_live {
                return Err(MirValError::StaleFlag(b.id));
            }
            if i.writes_flags() && must_consume {
                return Err(MirValError::FlagClobber(b.id));
            }
            if i.writes_flags() {
                flag_live = true;
                must_consume = i.must_consume();
            } else if i.reads_flags() {
                flag_live = false;
                must_consume = false;
            }
        }
        if b.term.reads_flags() && !flag_live {
            return Err(MirValError::StaleFlag(b.id));
        }
    }
    Ok(())
}

pub fn validate_mir_module(profile: &[IsaFeature], m: &MirModule) -> Result<(), MirValError> {
    for f in &m.fns {
        validate_mir_fn(profile, f)?;
    }
    Ok(())
}
