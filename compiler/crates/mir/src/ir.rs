use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use laras_semantic::TrapReason;
use laras_sir::ir::{BlockId, OriginId};

use crate::isa::{CondCode, IsaFeature, RegWidth};

pub type VReg = usize;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MirInstr {
    MovImm {
        dst: VReg,
        w: RegWidth,
        val: i128,
        orig: OriginId,
    },
    Mov {
        dst: VReg,
        src: VReg,
        w: RegWidth,
        orig: OriginId,
    },
    Add {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        w: RegWidth,
        is_signed: bool,
        must_consume_flags: bool,
        orig: OriginId,
    },
    Sub {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        w: RegWidth,
        is_signed: bool,
        must_consume_flags: bool,
        orig: OriginId,
    },
    Imul {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        w: RegWidth,
        is_signed: bool,
        must_consume_flags: bool,
        orig: OriginId,
    },
    Rem {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        w: RegWidth,
        is_signed: bool,
        must_consume_flags: bool,
        orig: OriginId,
    },
    Div {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        w: RegWidth,
        is_signed: bool,
        must_consume_flags: bool,
        orig: OriginId,
    },
    BitAnd {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        w: RegWidth,
        is_signed: bool,
        orig: OriginId,
    },
    BitOr {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        w: RegWidth,
        is_signed: bool,
        orig: OriginId,
    },
    BitXor {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        w: RegWidth,
        is_signed: bool,
        orig: OriginId,
    },
    BitNot {
        dst: VReg,
        src: VReg,
        w: RegWidth,
        is_signed: bool,
        orig: OriginId,
    },
    LogNot {
        dst: VReg,
        src: VReg,
        orig: OriginId,
    },
    Neg {
        dst: VReg,
        src: VReg,
        w: RegWidth,
        is_signed: bool,
        must_consume_flags: bool,
        orig: OriginId,
    },
    Shl {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        w: RegWidth,
        is_signed: bool,
        rhs_w: RegWidth,
        rhs_signed: bool,
        must_consume_flags: bool,
        orig: OriginId,
    },
    Shr {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        w: RegWidth,
        is_signed: bool,
        rhs_w: RegWidth,
        rhs_signed: bool,
        must_consume_flags: bool,
        orig: OriginId,
    },
    Cast {
        dst: VReg,
        src: VReg,
        src_w: RegWidth,
        src_signed: bool,
        dst_w: RegWidth,
        dst_signed: bool,
        must_consume_flags: bool,
        orig: OriginId,
    },
    Call {
        dst: Option<VReg>,
        callee: String,
        args: Vec<VReg>,
        orig: OriginId,
    },
    Cmp {
        lhs: VReg,
        rhs: VReg,
        w: RegWidth,
        orig: OriginId,
    },
    Test {
        src: VReg,
        w: RegWidth,
        orig: OriginId,
    },
    Setcc {
        dst: VReg,
        cc: CondCode,
        orig: OriginId,
    },
    Avx2Vadd {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        orig: OriginId,
    },
    AddrOfLocal {
        dst: VReg,
        obj_id: usize,
        orig: OriginId,
    },
    AddrOfGlobal {
        dst: VReg,
        sym: String,
        orig: OriginId,
    },
    LoadMem {
        dst: VReg,
        addr: VReg,
        offset: u32,
        w: RegWidth,
        is_signed: bool,
        orig: OriginId,
    },
    StoreMem {
        addr: VReg,
        offset: u32,
        src: VReg,
        w: RegWidth,
        orig: OriginId,
    },
    Syscall {
        dst: VReg,
        num: VReg,
        args: [VReg; 6],
        orig: OriginId,
    },
}

impl MirInstr {
    pub fn req_feature(&self) -> IsaFeature {
        match self {
            Self::Avx2Vadd { .. } => IsaFeature::Avx2,
            _ => IsaFeature::Base64,
        }
    }

    pub fn writes_flags(&self) -> bool {
        matches!(
            self,
            Self::Add { .. }
                | Self::Sub { .. }
                | Self::Imul { .. }
                | Self::Rem { .. }
                | Self::Div { .. }
                | Self::BitAnd { .. }
                | Self::BitOr { .. }
                | Self::BitXor { .. }
                | Self::LogNot { .. }
                | Self::Neg { .. }
                | Self::Shl { .. }
                | Self::Shr { .. }
                | Self::Cast { .. }
                | Self::Call { .. }
                | Self::Syscall { .. }
                | Self::Cmp { .. }
                | Self::Test { .. }
        )
    }

    pub fn reads_flags(&self) -> bool {
        matches!(self, Self::Setcc { .. })
    }

    pub fn must_consume(&self) -> bool {
        match self {
            Self::Add {
                must_consume_flags, ..
            }
            | Self::Sub {
                must_consume_flags, ..
            }
            | Self::Imul {
                must_consume_flags, ..
            }
            | Self::Rem {
                must_consume_flags, ..
            }
            | Self::Div {
                must_consume_flags, ..
            }
            | Self::Neg {
                must_consume_flags, ..
            }
            | Self::Shl {
                must_consume_flags, ..
            }
            | Self::Shr {
                must_consume_flags, ..
            }
            | Self::Cast {
                must_consume_flags, ..
            } => *must_consume_flags,
            Self::Cmp { .. } | Self::Test { .. } => true,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MirTerm {
    Jmp {
        target: BlockId,
        orig: OriginId,
    },
    Jcc {
        cc: CondCode,
        then_bb: BlockId,
        else_bb: BlockId,
        orig: OriginId,
    },
    Ret {
        src: Option<VReg>,
        w: RegWidth,
        orig: OriginId,
    },
    Trap {
        reason: TrapReason,
        orig: OriginId,
    },
    RawExit {
        code: VReg,
        orig: OriginId,
    },
}

impl MirTerm {
    pub fn succs(&self) -> Vec<BlockId> {
        match self {
            Self::Jmp { target, .. } => vec![*target],
            Self::Jcc {
                then_bb, else_bb, ..
            } => vec![*then_bb, *else_bb],
            Self::Ret { .. } | Self::Trap { .. } | Self::RawExit { .. } => Vec::new(),
        }
    }

    pub fn reads_flags(&self) -> bool {
        matches!(self, Self::Jcc { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirBlock {
    pub id: BlockId,
    pub instrs: Vec<MirInstr>,
    pub term: MirTerm,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirFn {
    pub name: String,
    pub params: Vec<(VReg, RegWidth, bool)>,
    pub ret_width: RegWidth,
    pub ret_is_bool: bool,
    pub ret_signed: bool,
    pub stack_objs: Vec<laras_sir::ir::StackObjSpec>,
    pub entry: BlockId,
    pub blocks: Vec<MirBlock>,
}

impl MirFn {
    pub fn find_block(&self, id: BlockId) -> Option<&MirBlock> {
        self.blocks.iter().find(|b| b.id == id)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirModule {
    pub fns: Vec<MirFn>,
}

pub fn format_mir_fn(f: &MirFn) -> String {
    let ps: Vec<String> = f
        .params
        .iter()
        .map(|(v, w, _)| format!("v{}:{}", v, w.as_str()))
        .collect();
    let mut out = format!(
        "mir_fn {}({}) -> {} entry=bb{}:\n",
        f.name,
        ps.join(", "),
        f.ret_width.as_str(),
        f.entry
    );
    for b in &f.blocks {
        out.push_str(&format!("bb{}:\n", b.id));
        for i in &b.instrs {
            match i {
                MirInstr::MovImm { dst, w, val, orig } => {
                    out.push_str(&format!("  mov.{} v{}, {} @{}\n", w.as_str(), dst, val, orig));
                }
                MirInstr::Mov { dst, src, w, orig } => {
                    out.push_str(&format!("  mov.{} v{}, v{} @{}\n", w.as_str(), dst, src, orig));
                }
                MirInstr::Add {
                    dst,
                    lhs,
                    rhs,
                    w,
                    is_signed,
                    must_consume_flags,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  add.{}{} v{}, v{}, v{}{} @{}\n",
                        w.as_str(),
                        if *is_signed { "s" } else { "u" },
                        dst,
                        lhs,
                        rhs,
                        if *must_consume_flags { " [fl]" } else { "" },
                        orig
                    ));
                }
                MirInstr::Sub {
                    dst,
                    lhs,
                    rhs,
                    w,
                    is_signed,
                    must_consume_flags,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  sub.{}{} v{}, v{}, v{}{} @{}\n",
                        w.as_str(),
                        if *is_signed { "s" } else { "u" },
                        dst,
                        lhs,
                        rhs,
                        if *must_consume_flags { " [fl]" } else { "" },
                        orig
                    ));
                }
                MirInstr::Imul {
                    dst,
                    lhs,
                    rhs,
                    w,
                    is_signed,
                    must_consume_flags,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  imul.{}.{} v{}, v{}, v{}{} @{}\n",
                        w.as_str(),
                        if *is_signed { "s" } else { "u" },
                        dst,
                        lhs,
                        rhs,
                        if *must_consume_flags { " [fl]" } else { "" },
                        orig
                    ));
                }
                MirInstr::Rem {
                    dst,
                    lhs,
                    rhs,
                    w,
                    is_signed,
                    must_consume_flags,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  rem.{}.{} v{}, v{}, v{}{} @{}\n",
                        w.as_str(),
                        if *is_signed { "s" } else { "u" },
                        dst,
                        lhs,
                        rhs,
                        if *must_consume_flags { " [fl]" } else { "" },
                        orig
                    ));
                }
                MirInstr::Div {
                    dst,
                    lhs,
                    rhs,
                    w,
                    is_signed,
                    must_consume_flags,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  div.{}.{} v{}, v{}, v{}{} @{}\n",
                        w.as_str(),
                        if *is_signed { "s" } else { "u" },
                        dst,
                        lhs,
                        rhs,
                        if *must_consume_flags { " [fl]" } else { "" },
                        orig
                    ));
                }
                MirInstr::BitAnd { dst, lhs, rhs, w, is_signed, orig } => {
                    out.push_str(&format!("  and.{}.{} v{}, v{}, v{} @{}\n", w.as_str(), if *is_signed { "s" } else { "u" }, dst, lhs, rhs, orig));
                }
                MirInstr::BitOr { dst, lhs, rhs, w, is_signed, orig } => {
                    out.push_str(&format!("  or.{}.{} v{}, v{}, v{} @{}\n", w.as_str(), if *is_signed { "s" } else { "u" }, dst, lhs, rhs, orig));
                }
                MirInstr::BitXor { dst, lhs, rhs, w, is_signed, orig } => {
                    out.push_str(&format!("  xor.{}.{} v{}, v{}, v{} @{}\n", w.as_str(), if *is_signed { "s" } else { "u" }, dst, lhs, rhs, orig));
                }
                MirInstr::BitNot { dst, src, w, is_signed, orig } => {
                    out.push_str(&format!("  bnot.{}.{} v{}, v{} @{}\n", w.as_str(), if *is_signed { "s" } else { "u" }, dst, src, orig));
                }
                MirInstr::LogNot { dst, src, orig } => {
                    out.push_str(&format!("  lnot v{}, v{} @{}\n", dst, src, orig));
                }
                MirInstr::Neg { dst, src, w, is_signed, must_consume_flags, orig } => {
                    out.push_str(&format!("  neg.{}.{} v{}, v{}{} @{}\n", w.as_str(), if *is_signed { "s" } else { "u" }, dst, src, if *must_consume_flags { " [fl]" } else { "" }, orig));
                }
                MirInstr::Shl { dst, lhs, rhs, w, is_signed, must_consume_flags, orig, .. } => {
                    out.push_str(&format!("  shl.{}.{} v{}, v{}, v{}{} @{}\n", w.as_str(), if *is_signed { "s" } else { "u" }, dst, lhs, rhs, if *must_consume_flags { " [fl]" } else { "" }, orig));
                }
                MirInstr::Shr { dst, lhs, rhs, w, is_signed, must_consume_flags, orig, .. } => {
                    out.push_str(&format!("  shr.{}.{} v{}, v{}, v{}{} @{}\n", w.as_str(), if *is_signed { "s" } else { "u" }, dst, lhs, rhs, if *must_consume_flags { " [fl]" } else { "" }, orig));
                }
                MirInstr::Cast { dst, src, src_w, src_signed, dst_w, dst_signed, must_consume_flags, orig } => {
                    out.push_str(&format!("  cast.{}.{}_to_{}.{} v{}, v{}{} @{}\n", src_w.as_str(), if *src_signed { "s" } else { "u" }, dst_w.as_str(), if *dst_signed { "s" } else { "u" }, dst, src, if *must_consume_flags { " [fl]" } else { "" }, orig));
                }
                MirInstr::Call {
                    dst,
                    callee,
                    args,
                    orig,
                } => {
                    let arg_s: Vec<String> = args.iter().map(|a| format!("v{}", a)).collect();
                    match dst {
                        Some(d) => out.push_str(&format!(
                            "  v{} = call {}({}) @{}\n",
                            d,
                            callee,
                            arg_s.join(", "),
                            orig
                        )),
                        None => out.push_str(&format!(
                            "  call {}({}) @{}\n",
                            callee,
                            arg_s.join(", "),
                            orig
                        )),
                    }
                }
                MirInstr::Cmp { lhs, rhs, w, orig } => {
                    out.push_str(&format!("  cmp.{} v{}, v{} @{}\n", w.as_str(), lhs, rhs, orig));
                }
                MirInstr::Test { src, w, orig } => {
                    out.push_str(&format!("  test.{} v{}, v{} @{}\n", w.as_str(), src, src, orig));
                }
                MirInstr::Setcc { dst, cc, orig } => {
                    out.push_str(&format!("  set{} v{} @{}\n", cc.as_str(), dst, orig));
                }
                MirInstr::Avx2Vadd { dst, lhs, rhs, orig } => {
                    out.push_str(&format!("  vpaddd v{}, v{}, v{} [avx2] @{}\n", dst, lhs, rhs, orig));
                }
                MirInstr::AddrOfLocal { dst, obj_id, orig } => {
                    out.push_str(&format!("  lea.obj v{}, #{} @{}\n", dst, obj_id, orig));
                }
                MirInstr::AddrOfGlobal { dst, sym, orig } => {
                    out.push_str(&format!("  lea.glb v{}, @{} @{}\n", dst, sym, orig));
                }
                MirInstr::LoadMem {
                    dst,
                    addr,
                    offset,
                    w,
                    is_signed,
                    orig,
                } => {
                    let s = if *is_signed { "s" } else { "u" };
                    out.push_str(&format!(
                        "  ld.{}{} v{}, [v{} + {}] @{}\n",
                        s,
                        w.as_str(),
                        dst,
                        addr,
                        offset,
                        orig
                    ));
                }
                MirInstr::StoreMem {
                    addr,
                    offset,
                    src,
                    w,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  st.{} [v{} + {}], v{} @{}\n",
                        w.as_str(),
                        addr,
                        offset,
                        src,
                        orig
                    ));
                }
                MirInstr::Syscall {
                    dst,
                    num,
                    args,
                    orig,
                } => {
                    out.push_str(&format!(
                        "  v{} = syscall(v{}, v{}, v{}, v{}, v{}, v{}, v{}) @{}\n",
                        dst, num, args[0], args[1], args[2], args[3], args[4], args[5], orig
                    ));
                }
            }
        }
        match &b.term {
            MirTerm::Jmp { target, orig } => {
                out.push_str(&format!("  jmp bb{} @{}\n", target, orig));
            }
            MirTerm::Jcc {
                cc,
                then_bb,
                else_bb,
                orig,
            } => {
                out.push_str(&format!(
                    "  j{} bb{}, bb{} @{}\n",
                    cc.as_str(),
                    then_bb,
                    else_bb,
                    orig
                ));
            }
            MirTerm::Ret { src: None, orig, .. } => {
                out.push_str(&format!("  ret @{}\n", orig));
            }
            MirTerm::Ret {
                src: Some(s),
                w,
                orig,
            } => {
                out.push_str(&format!("  ret.{} v{} @{}\n", w.as_str(), s, orig));
            }
            MirTerm::Trap { reason, orig } => {
                out.push_str(&format!("  trap {} @{}\n", reason.as_str(), orig));
            }
            MirTerm::RawExit { code, orig } => {
                out.push_str(&format!("  raw_exit v{} @{}\n", code, orig));
            }
        }
    }
    out
}

pub fn format_mir_module(m: &MirModule) -> String {
    let parts: Vec<String> = m.fns.iter().map(format_mir_fn).collect();
    parts.join("\n")
}
