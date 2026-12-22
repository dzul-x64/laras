use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use laras_frontend::{BinOp, ScalarType};
use laras_semantic::TrapReason;

pub type BlockId = usize;
pub type SlotId = usize;
pub type OriginId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StackObjSpec {
    pub id: usize,
    pub size: u32,
    pub align: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SirInstr {
    ConstInt {
        dst: SlotId,
        ty: ScalarType,
        val: i128,
        orig: OriginId,
    },
    ConstBool {
        dst: SlotId,
        val: bool,
        orig: OriginId,
    },
    Copy {
        dst: SlotId,
        src: SlotId,
        orig: OriginId,
    },
    BitNot {
        dst: SlotId,
        src: SlotId,
        ty: ScalarType,
        orig: OriginId,
    },
    LogNot {
        dst: SlotId,
        src: SlotId,
        orig: OriginId,
    },
    WrapBin {
        dst: SlotId,
        op_name: String,
        lhs: SlotId,
        rhs: SlotId,
        ty: ScalarType,
        orig: OriginId,
    },
    PureBin {
        dst: SlotId,
        op: BinOp,
        lhs: SlotId,
        rhs: SlotId,
        op_ty: ScalarType,
        orig: OriginId,
    },
    Call {
        dst: Option<SlotId>,
        callee: String,
        args: Vec<SlotId>,
        orig: OriginId,
    },
    AddrOfLocal {
        dst: SlotId,
        obj_id: usize,
        orig: OriginId,
    },
    AddrOfGlobal {
        dst: SlotId,
        sym: String,
        orig: OriginId,
    },
    LoadMem {
        dst: SlotId,
        addr: SlotId,
        offset: u32,
        ty: ScalarType,
        orig: OriginId,
    },
    StoreMem {
        addr: SlotId,
        offset: u32,
        src: SlotId,
        ty: ScalarType,
        orig: OriginId,
    },
    Syscall {
        dst: SlotId,
        num: SlotId,
        args: [SlotId; 6],
        orig: OriginId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SirTerm {
    Goto {
        target: BlockId,
        orig: OriginId,
    },
    Branch {
        cond: SlotId,
        then_bb: BlockId,
        else_bb: BlockId,
        orig: OriginId,
    },
    CheckedBin {
        dst: SlotId,
        op: BinOp,
        lhs: SlotId,
        rhs: SlotId,
        op_ty: ScalarType,
        ok_next: BlockId,
        trap_bb: BlockId,
        orig: OriginId,
    },
    CheckedNeg {
        dst: SlotId,
        src: SlotId,
        ty: ScalarType,
        ok_next: BlockId,
        trap_bb: BlockId,
        orig: OriginId,
    },
    CheckedCast {
        dst: SlotId,
        src: SlotId,
        dst_ty: ScalarType,
        ok_next: BlockId,
        trap_bb: BlockId,
        orig: OriginId,
    },
    CheckedBounds {
        idx: SlotId,
        len: SlotId,
        ok_next: BlockId,
        trap_bb: BlockId,
        orig: OriginId,
    },
    CheckedSlice {
        avail_len: SlotId,
        start: SlotId,
        count: SlotId,
        ok_next: BlockId,
        trap_bb: BlockId,
        orig: OriginId,
    },
    CheckedOrigin {
        addr: SlotId,
        witness_addr: SlotId,
        origin: SlotId,
        witness_origin: SlotId,
        ok_next: BlockId,
        trap_bb: BlockId,
        orig: OriginId,
    },
    Ret {
        val: Option<SlotId>,
        orig: OriginId,
    },
    Trap {
        reason: TrapReason,
        orig: OriginId,
    },
    RawExit {
        code: SlotId,
        orig: OriginId,
    },
}

impl SirTerm {
    pub fn succs(&self) -> Vec<BlockId> {
        match self {
            Self::Goto { target, .. } => vec![*target],
            Self::Branch {
                then_bb, else_bb, ..
            } => vec![*then_bb, *else_bb],
            Self::CheckedBin {
                ok_next, trap_bb, ..
            }
            | Self::CheckedNeg {
                ok_next, trap_bb, ..
            }
            | Self::CheckedCast {
                ok_next, trap_bb, ..
            }
            | Self::CheckedBounds {
                ok_next, trap_bb, ..
            }
            | Self::CheckedSlice {
                ok_next, trap_bb, ..
            }
            | Self::CheckedOrigin {
                ok_next, trap_bb, ..
            } => vec![*ok_next, *trap_bb],
            Self::Ret { .. } | Self::Trap { .. } | Self::RawExit { .. } => Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SirBlock {
    pub id: BlockId,
    pub instrs: Vec<SirInstr>,
    pub term: SirTerm,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SirFn {
    pub name: String,
    pub params: Vec<(SlotId, ScalarType)>,
    pub ret_ty: ScalarType,
    pub slot_types: Vec<(SlotId, ScalarType)>,
    pub stack_objs: Vec<StackObjSpec>,
    pub entry: BlockId,
    pub blocks: Vec<SirBlock>,
}

impl SirFn {
    pub fn find_block(&self, id: BlockId) -> Option<&SirBlock> {
        self.blocks.iter().find(|b| b.id == id)
    }

    pub fn slot_type(&self, id: SlotId) -> Option<ScalarType> {
        self.slot_types
            .iter()
            .find(|(s, _)| *s == id)
            .map(|(_, t)| *t)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SirModule {
    pub fns: Vec<SirFn>,
}

pub fn format_sir_fn(f: &SirFn) -> String {
    let ps: Vec<String> = f
        .params
        .iter()
        .map(|(s, t)| format!("%{}: {}", s, t.as_str()))
        .collect();
    let mut out = format!(
        "fn {}({}) -> {} entry=bb{}:\n",
        f.name,
        ps.join(", "),
        f.ret_ty.as_str(),
        f.entry
    );
    for b in &f.blocks {
        out.push_str(&format!("bb{}:\n", b.id));
        for i in &b.instrs {
            match i {
                SirInstr::ConstInt { dst, ty, val, orig } => {
                    out.push_str(&format!("  %{} = const.{} {} @{}\n", dst, ty.as_str(), val, orig));
                }
                SirInstr::ConstBool { dst, val, orig } => {
                    out.push_str(&format!("  %{} = const.bool {} @{}\n", dst, val, orig));
                }
                SirInstr::Copy { dst, src, orig } => {
                    out.push_str(&format!("  %{} = copy %{} @{}\n", dst, src, orig));
                }
                SirInstr::BitNot { dst, src, ty, orig } => {
                    out.push_str(&format!("  %{} = bitnot.{} %{} @{}\n", dst, ty.as_str(), src, orig));
                }
                SirInstr::LogNot { dst, src, orig } => {
                    out.push_str(&format!("  %{} = lognot %{} @{}\n", dst, src, orig));
                }
                SirInstr::WrapBin {
                    dst,
                    op_name,
                    lhs,
                    rhs,
                    ty,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  %{} = wrap.{}.{} %{}, %{} @{}\n",
                        dst,
                        op_name,
                        ty.as_str(),
                        lhs,
                        rhs,
                        orig
                    ));
                }
                SirInstr::PureBin {
                    dst,
                    op,
                    lhs,
                    rhs,
                    op_ty,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  %{} = {}.{} %{}, %{} @{}\n",
                        dst,
                        op.as_str(),
                        op_ty.as_str(),
                        lhs,
                        rhs,
                        orig
                    ));
                }
                SirInstr::Call {
                    dst,
                    callee,
                    args,
                    orig,
                } => {
                    let as_: Vec<String> = args.iter().map(|a| format!("%{}", a)).collect();
                    match dst {
                        None => out.push_str(&format!("  call {}({}) @{}\n", callee, as_.join(", "), orig)),
                        Some(d) => out.push_str(&format!(
                            "  %{} = call {}({}) @{}\n",
                            d,
                            callee,
                            as_.join(", "),
                            orig
                        )),
                    }
                }
                SirInstr::AddrOfLocal { dst, obj_id, orig } => {
                    out.push_str(&format!("  %{} = addr_of.local #{} @{}\n", dst, obj_id, orig));
                }
                SirInstr::AddrOfGlobal { dst, sym, orig } => {
                    out.push_str(&format!("  %{} = addr_of.global @{} @{}\n", dst, sym, orig));
                }
                SirInstr::LoadMem {
                    dst,
                    addr,
                    offset,
                    ty,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  %{} = load.{} [%{} + {}] @{}\n",
                        dst,
                        ty.as_str(),
                        addr,
                        offset,
                        orig
                    ));
                }
                SirInstr::StoreMem {
                    addr,
                    offset,
                    src,
                    ty,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  store.{} [%{} + {}], %{} @{}\n",
                        ty.as_str(),
                        addr,
                        offset,
                        src,
                        orig
                    ));
                }
                SirInstr::Syscall {
                    dst,
                    num,
                    args,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  %{} = syscall(%{}, %{}, %{}, %{}, %{}, %{}, %{}) @{}\n",
                        dst, num, args[0], args[1], args[2], args[3], args[4], args[5], orig
                    ));
                }
            }
        }
        match &b.term {
            SirTerm::Goto { target, orig } => {
                out.push_str(&format!("  goto bb{} @{}\n", target, orig));
            }
            SirTerm::Branch {
                cond,
                then_bb,
                else_bb,
                orig,
            } => {
                out.push_str(&format!(
                    "  branch %{}, bb{}, bb{} @{}\n",
                    cond, then_bb, else_bb, orig
                ));
            }
            SirTerm::CheckedBin {
                dst,
                op,
                lhs,
                rhs,
                op_ty,
                ok_next,
                trap_bb,
                orig,
            } => {
                out.push_str(&format!(
                    "  %{} = checked.{}.{} %{}, %{} -> ok bb{}, trap bb{} @{}\n",
                    dst,
                    op.as_str(),
                    op_ty.as_str(),
                    lhs,
                    rhs,
                    ok_next,
                    trap_bb,
                    orig
                ));
            }
            SirTerm::CheckedNeg {
                dst,
                src,
                ty,
                ok_next,
                trap_bb,
                orig,
            } => {
                out.push_str(&format!(
                    "  %{} = checked.neg.{} %{} -> ok bb{}, trap bb{} @{}\n",
                    dst,
                    ty.as_str(),
                    src,
                    ok_next,
                    trap_bb,
                    orig
                ));
            }
            SirTerm::CheckedCast {
                dst,
                src,
                dst_ty,
                ok_next,
                trap_bb,
                orig,
            } => {
                out.push_str(&format!(
                    "  %{} = checked.cast.{} %{} -> ok bb{}, trap bb{} @{}\n",
                    dst,
                    dst_ty.as_str(),
                    src,
                    ok_next,
                    trap_bb,
                    orig
                ));
            }
            SirTerm::CheckedBounds {
                idx,
                len,
                ok_next,
                trap_bb,
                orig,
            } => {
                out.push_str(&format!(
                    "  checked.bounds %{}, %{} -> ok bb{}, trap bb{} @{}\n",
                    idx, len, ok_next, trap_bb, orig
                ));
            }
            SirTerm::CheckedSlice {
                avail_len,
                start,
                count,
                ok_next,
                trap_bb,
                orig,
            } => {
                out.push_str(&format!(
                    "  checked.slice avail=%{}, start=%{}, count=%{} -> ok bb{}, trap bb{} @{}\n",
                    avail_len, start, count, ok_next, trap_bb, orig
                ));
            }
            SirTerm::CheckedOrigin {
                addr,
                witness_addr,
                origin,
                witness_origin,
                ok_next,
                trap_bb,
                orig,
            } => {
                out.push_str(&format!(
                    "  checked.origin (%{}, #{}) == (%{}, #{}) -> ok bb{}, trap bb{} @{}\n",
                    addr, origin, witness_addr, witness_origin, ok_next, trap_bb, orig
                ));
            }
            SirTerm::Ret { val: None, orig } => {
                out.push_str(&format!("  ret @{}\n", orig));
            }
            SirTerm::Ret { val: Some(v), orig } => {
                out.push_str(&format!("  ret %{} @{}\n", v, orig));
            }
            SirTerm::Trap { reason, orig } => {
                out.push_str(&format!("  trap {} @{}\n", reason.as_str(), orig));
            }
            SirTerm::RawExit { code, orig } => {
                out.push_str(&format!("  raw_exit %{} @{}\n", code, orig));
            }
        }
    }
    out
}

pub fn format_sir_module(m: &SirModule) -> String {
    let parts: Vec<String> = m.fns.iter().map(format_sir_fn).collect();
    parts.join("\n")
}
