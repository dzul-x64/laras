//! Real x86-64 instruction selection, two-pass layout, and standalone ELF64
//! harness emission from validated allocated MIR.
//!
//! No fixed checked-add templates and no interpreter precomputation are used:
//! every instruction in a compiled function body is derived from the actual
//! `MirFn` and its `AllocResult` (physical register or spill slot).

use std::collections::BTreeMap;

use laras_encode::elf::{
    ObjectSpec, RelocSpec, SymDef, SymSection, R_X86_64_PC32, R_X86_64_PLT32,
};
use laras_encode::target::{TargetError, TargetProfile};
use laras_encode::x64::{encode_one, EncodeError, X64Instr};
use laras_mir::ir::{MirBlock, MirFn, MirInstr, MirTerm, VReg};
use laras_mir::isa::{CondCode, PhysReg, RegWidth};
use laras_regalloc::linear::{lookup_loc, AllocResult, Loc, ValidatedAlloc, SYSV_PARAM_REGS};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodegenError {
    Target(TargetError),
    UnsupportedInstr(&'static str),
    MissingVReg(VReg),
    UnresolvedLabel(String),
    DispOutOfRange(String, i64),
    Encode(EncodeError),
    TooManyArgs(usize),
    MissingEntryFn(String),
}

impl core::fmt::Display for CodegenError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Target(e) => write!(f, "target error: {:?}", e),
            Self::UnsupportedInstr(s) => write!(f, "unsupported MIR instruction: {}", s),
            Self::MissingVReg(v) => write!(f, "missing allocation for vreg v{}", v),
            Self::UnresolvedLabel(l) => write!(f, "unresolved label: {}", l),
            Self::DispOutOfRange(l, d) => {
                write!(f, "rel32 displacement out of range for {}: {}", l, d)
            }
            Self::Encode(e) => write!(f, "encode error: {:?}", e),
            Self::TooManyArgs(n) => {
                write!(f, "too many arguments ({}); max SysV register args is 6", n)
            }
            Self::MissingEntryFn(n) => write!(f, "entry function not found: {}", n),
        }
    }
}

/// Map a `PhysReg` to its x86-64 hardware encoding number (0..15).
pub fn phys_reg_num(r: PhysReg) -> u8 {
    match r {
        PhysReg::Rax => 0,
        PhysReg::Rcx => 1,
        PhysReg::Rdx => 2,
        PhysReg::Rbx => 3,
        PhysReg::Rsp => 4,
        PhysReg::Rbp => 5,
        PhysReg::Rsi => 6,
        PhysReg::Rdi => 7,
        PhysReg::R8 => 8,
        PhysReg::R9 => 9,
        PhysReg::R10 => 10,
        PhysReg::R11 => 11,
        PhysReg::R12 => 12,
        PhysReg::R13 => 13,
        PhysReg::R14 => 14,
        PhysReg::R15 => 15,
    }
}

/// Map a `CondCode` to its x86-64 condition code nibble (0..15).
pub fn cond_code_num(cc: CondCode) -> u8 {
    match cc {
        CondCode::Overflow => 0x0,
        CondCode::Carry | CondCode::LtU => 0x2,
        CondCode::GeU => 0x3,
        CondCode::Eq => 0x4,
        CondCode::Ne => 0x5,
        CondCode::LeU => 0x6,
        CondCode::GtU => 0x7,
        CondCode::LtS => 0xC,
        CondCode::GeS => 0xD,
        CondCode::LeS => 0xE,
        CondCode::GtS => 0xF,
    }
}

/// Dedicated scratch registers (outside DEFAULT_POOL and SYSV_PARAM_REGS).
const SCRATCH_A: u8 = 10; // r10
const SCRATCH_B: u8 = 11; // r11

/// Symbolic machine item for two-pass layout and label resolution.
#[derive(Clone, Debug)]
enum Item {
    Instr(X64Instr),
    Label(String),
    Jmp(String),
    Jcc(u8, String),
    Call(String),
    CallExt(String),
    LeaGlobal(u8, String),
    RawBytes(Vec<u8>),
}

impl Item {
    fn byte_len(&self) -> Result<usize, CodegenError> {
        match self {
            Item::Instr(ins) => Ok(encode_one(*ins).map_err(CodegenError::Encode)?.len()),
            Item::Label(_) => Ok(0),
            Item::Jmp(_) | Item::Call(_) | Item::CallExt(_) => Ok(5),
            Item::Jcc(_, _) => Ok(6),
            Item::LeaGlobal(_, _) => Ok(7),
            Item::RawBytes(b) => Ok(b.len()),
        }
    }
}

fn spill_disp(slot: usize) -> i64 {
    -(((slot + 1) * 8) as i64)
}

fn emit_load_loc(out: &mut Vec<Item>, dst_hw: u8, loc: Loc) {
    match loc {
        Loc::Phys(r) => {
            let src_hw = phys_reg_num(r);
            if src_hw != dst_hw {
                out.push(Item::Instr(X64Instr::Mov64RR {
                    dst: dst_hw,
                    src: src_hw,
                }));
            }
        }
        Loc::Spill(slot) => {
            out.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: dst_hw,
                disp: spill_disp(slot),
            }));
        }
    }
}

fn emit_store_loc(out: &mut Vec<Item>, loc: Loc, src_hw: u8) {
    match loc {
        Loc::Phys(r) => {
            let dst_hw = phys_reg_num(r);
            if dst_hw != src_hw {
                out.push(Item::Instr(X64Instr::Mov64RR {
                    dst: dst_hw,
                    src: src_hw,
                }));
            }
        }
        Loc::Spill(slot) => {
            out.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: src_hw,
                disp: spill_disp(slot),
            }));
        }
    }
}

fn emit_load_vreg(
    out: &mut Vec<Item>,
    assigns: &[(VReg, Loc)],
    v: VReg,
    dst_hw: u8,
) -> Result<(), CodegenError> {
    let loc = lookup_loc(assigns, v).ok_or(CodegenError::MissingVReg(v))?;
    emit_load_loc(out, dst_hw, loc);
    Ok(())
}

fn emit_store_vreg(
    out: &mut Vec<Item>,
    assigns: &[(VReg, Loc)],
    v: VReg,
    src_hw: u8,
) -> Result<(), CodegenError> {
    let loc = lookup_loc(assigns, v).ok_or(CodegenError::MissingVReg(v))?;
    emit_store_loc(out, loc, src_hw);
    Ok(())
}

fn emit_load_imm(out: &mut Vec<Item>, dst_hw: u8, imm: i128) {
    if (-2147483648..=2147483647).contains(&imm) {
        out.push(Item::Instr(X64Instr::Mov64Imm32 {
            dst: dst_hw,
            imm: imm as i64,
        }));
    } else {
        out.push(Item::Instr(X64Instr::Mov64Imm64 {
            dst: dst_hw,
            imm: imm as i64,
        }));
    }
}

/// Emit a single compiled `MirFn` body from its actual allocated locations.
/// Preserves RFLAGS whenever an instruction produces flags consumed by a
/// subsequent `Setcc` or `Jcc`.
fn emit_mir_fn(
    items: &mut Vec<Item>,
    f: &MirFn,
    alloc: &AllocResult,
    trap_label: &str,
) -> Result<(), CodegenError> {
    let fn_label = format!("fn_{}", f.name);
    let epilogue_label = format!("fn_{}_epilogue", f.name);

    // Reserve three extra stack slots for saving rax/rcx/rdx around width/flag ops,
    // plus seven staging slots if this function makes any Call or Syscall instructions.
    let has_call = f.blocks.iter().any(|b| {
        b.instrs
            .iter()
            .any(|i| matches!(i, MirInstr::Call { .. } | MirInstr::Syscall { .. }))
    });
    let call_arg_base_slot = alloc.spill_slots + 3;
    let base_bytes = (call_arg_base_slot + if has_call { 7 } else { 0 }) * 8;
    let mut cur_off = base_bytes;
    let mut obj_disps: Vec<(usize, i64)> = Vec::with_capacity(f.stack_objs.len());
    for obj in &f.stack_objs {
        let align = (obj.align as usize).max(1);
        cur_off = cur_off.checked_add(obj.size as usize).ok_or(CodegenError::DispOutOfRange(
            format!("stack_obj#{}", obj.id),
            i64::MAX,
        ))?;
        let rem = cur_off % align;
        if rem != 0 {
            cur_off = cur_off
                .checked_add(align - rem)
                .ok_or(CodegenError::DispOutOfRange(format!("stack_obj#{}", obj.id), i64::MAX))?;
        }
        let disp = -(cur_off as i64);
        if disp < i32::MIN as i64 {
            return Err(CodegenError::DispOutOfRange(format!("stack_obj#{}", obj.id), disp));
        }
        obj_disps.push((obj.id, disp));
    }
    let frame_bytes = {
        let raw = cur_off;
        let rem = raw % 16;
        if rem == 0 {
            raw
        } else {
            raw + (16 - rem)
        }
    };
    let save_rax_disp = -(((alloc.spill_slots + 1) * 8) as i64);
    let save_rcx_disp = -(((alloc.spill_slots + 2) * 8) as i64);
    let save_rdx_disp = -(((alloc.spill_slots + 3) * 8) as i64);
    let mut label_seq = 0usize;

    items.push(Item::Label(fn_label));
    // Standard SysV prologue
    items.push(Item::Instr(X64Instr::PushRbp));
    items.push(Item::Instr(X64Instr::MovRbpRsp));
    if frame_bytes > 0 {
        items.push(Item::Instr(X64Instr::SubRspImm32(frame_bytes as i64)));
    }

    // Move incoming SysV parameters into their allocated locations and normalize
    // narrow widths according to explicit signedness.
    if f.params.len() > SYSV_PARAM_REGS.len() {
        return Err(CodegenError::TooManyArgs(f.params.len()));
    }
    for (idx, (v, w, signed)) in f.params.iter().enumerate() {
        let abi_reg = SYSV_PARAM_REGS[idx];
        let loc = lookup_loc(&alloc.assignments, *v).ok_or(CodegenError::MissingVReg(*v))?;
        let abi_hw = phys_reg_num(abi_reg);
        if *w != RegWidth::W64 {
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 0,
                disp: save_rax_disp,
            }));
            items.push(Item::Instr(X64Instr::Mov64RR { dst: 0, src: abi_hw }));
            emit_extend_rax(items, *w, *signed);
            items.push(Item::Instr(X64Instr::Mov64RR {
                dst: SCRATCH_A,
                src: 0,
            }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            emit_store_loc(items, loc, SCRATCH_A);
        } else if loc != Loc::Phys(abi_reg) {
            emit_store_loc(items, loc, abi_hw);
        }
    }

    // Emit each basic block in deterministic order, starting with entry block.
    let mut ordered_blocks: Vec<&MirBlock> = Vec::with_capacity(f.blocks.len());
    if let Some(entry_bb) = f.blocks.iter().find(|b| b.id == f.entry) {
        ordered_blocks.push(entry_bb);
    }
    for b in &f.blocks {
        if b.id != f.entry {
            ordered_blocks.push(b);
        }
    }

    for bb in ordered_blocks {
        items.push(Item::Label(format!("fn_{}_bb{}", f.name, bb.id)));
        for ins in &bb.instrs {
            emit_mir_instr(
                items,
                &f.name,
                ins,
                &alloc.assignments,
                save_rax_disp,
                save_rcx_disp,
                save_rdx_disp,
                call_arg_base_slot,
                &obj_disps,
                &mut label_seq,
            )?;
        }
        emit_mir_term(
            items,
            &f.name,
            &bb.term,
            &alloc.assignments,
            &epilogue_label,
            trap_label,
        )?;
    }

    items.push(Item::Label(epilogue_label));
    if frame_bytes > 0 {
        items.push(Item::Instr(X64Instr::MovRspRbp));
    }
    items.push(Item::Instr(X64Instr::PopRbp));
    items.push(Item::Instr(X64Instr::Ret));
    Ok(())
}

fn emit_extend_rax(items: &mut Vec<Item>, w: RegWidth, is_signed: bool) {
    match (w, is_signed) {
        (RegWidth::W8, false) => items.push(Item::Instr(X64Instr::Movzx64Al)),
        (RegWidth::W8, true) => items.push(Item::Instr(X64Instr::Movsx64Al)),
        (RegWidth::W16, false) => items.push(Item::Instr(X64Instr::Movzx64Ax)),
        (RegWidth::W16, true) => items.push(Item::Instr(X64Instr::Movsx64Ax)),
        (RegWidth::W32, false) => items.push(Item::Instr(X64Instr::Mov32Eax)),
        (RegWidth::W32, true) => items.push(Item::Instr(X64Instr::Movsxd64Eax)),
        (RegWidth::W64, _) => {}
    }
}

fn emit_mir_instr(
    items: &mut Vec<Item>,
    fn_name: &str,
    ins: &MirInstr,
    assigns: &[(VReg, Loc)],
    save_rax_disp: i64,
    save_rcx_disp: i64,
    save_rdx_disp: i64,
    call_arg_base_slot: usize,
    obj_disps: &[(usize, i64)],
    label_seq: &mut usize,
) -> Result<(), CodegenError> {
    match ins {
        MirInstr::MovImm { dst, val, .. } => {
            emit_load_imm(items, SCRATCH_A, *val);
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
        }
        MirInstr::Mov { dst, src, .. } => {
            emit_load_vreg(items, assigns, *src, SCRATCH_A)?;
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
        }
        MirInstr::Add {
            dst,
            lhs,
            rhs,
            w,
            is_signed,
            ..
        } => {
            if *w == RegWidth::W64 {
                emit_load_vreg(items, assigns, *lhs, SCRATCH_A)?;
                emit_load_vreg(items, assigns, *rhs, SCRATCH_B)?;
                items.push(Item::Instr(X64Instr::Add64RR {
                    dst: SCRATCH_A,
                    src: SCRATCH_B,
                }));
                emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
            } else {
                // Save rax/rcx, execute exact-width add on rax/rcx, zero/sign-extend
                // without modifying RFLAGS (movzx/movsx/mov/load/store preserve RFLAGS).
                items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                    src: 0,
                    disp: save_rax_disp,
                }));
                items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                    src: 1,
                    disp: save_rcx_disp,
                }));
                emit_load_vreg(items, assigns, *lhs, SCRATCH_A)?;
                emit_load_vreg(items, assigns, *rhs, SCRATCH_B)?;
                items.push(Item::Instr(X64Instr::Mov64RR { dst: 0, src: SCRATCH_A }));
                items.push(Item::Instr(X64Instr::Mov64RR { dst: 1, src: SCRATCH_B }));
                let op = match *w {
                    RegWidth::W8 => X64Instr::Add8RR { dst: 0, src: 1 },
                    RegWidth::W16 => X64Instr::Add16AxCx,
                    RegWidth::W32 => X64Instr::Add32EaxEcx,
                    RegWidth::W64 => unreachable!(),
                };
                items.push(Item::Instr(op));
                emit_extend_rax(items, *w, *is_signed);
                items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));
                items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                    dst: 1,
                    disp: save_rcx_disp,
                }));
                items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                    dst: 0,
                    disp: save_rax_disp,
                }));
                emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
            }
        }
        MirInstr::Sub {
            dst,
            lhs,
            rhs,
            w,
            is_signed,
            ..
        } => {
            if *w == RegWidth::W64 {
                emit_load_vreg(items, assigns, *lhs, SCRATCH_A)?;
                emit_load_vreg(items, assigns, *rhs, SCRATCH_B)?;
                items.push(Item::Instr(X64Instr::Sub64RR {
                    dst: SCRATCH_A,
                    src: SCRATCH_B,
                }));
                emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
            } else {
                items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                    src: 0,
                    disp: save_rax_disp,
                }));
                items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                    src: 1,
                    disp: save_rcx_disp,
                }));
                emit_load_vreg(items, assigns, *lhs, SCRATCH_A)?;
                emit_load_vreg(items, assigns, *rhs, SCRATCH_B)?;
                items.push(Item::Instr(X64Instr::Mov64RR { dst: 0, src: SCRATCH_A }));
                items.push(Item::Instr(X64Instr::Mov64RR { dst: 1, src: SCRATCH_B }));
                let op = match *w {
                    RegWidth::W8 => X64Instr::Sub8RR { dst: 0, src: 1 },
                    RegWidth::W16 => X64Instr::Sub16AxCx,
                    RegWidth::W32 => X64Instr::Sub32EaxEcx,
                    RegWidth::W64 => unreachable!(),
                };
                items.push(Item::Instr(op));
                emit_extend_rax(items, *w, *is_signed);
                items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));
                items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                    dst: 1,
                    disp: save_rcx_disp,
                }));
                items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                    dst: 0,
                    disp: save_rax_disp,
                }));
                emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
            }
        }
        MirInstr::Imul {
            dst,
            lhs,
            rhs,
            w,
            is_signed,
            ..
        } => {
            // Use exact-width one-operand MUL (unsigned, checks high part != 0) or
            // IMUL (signed, checks result != sign-extension of low part).
            // Save/restore rax, rcx, rdx via stack so implicit clobbers cannot corrupt
            // live registers and RFLAGS (CF/OF) is preserved until Jcc/Setcc.
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 0,
                disp: save_rax_disp,
            }));
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 1,
                disp: save_rcx_disp,
            }));
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 2,
                disp: save_rdx_disp,
            }));
            emit_load_vreg(items, assigns, *lhs, SCRATCH_A)?;
            emit_load_vreg(items, assigns, *rhs, SCRATCH_B)?;
            items.push(Item::Instr(X64Instr::Mov64RR { dst: 0, src: SCRATCH_A }));
            items.push(Item::Instr(X64Instr::Mov64RR { dst: 1, src: SCRATCH_B }));
            let op = match (*w, *is_signed) {
                (RegWidth::W8, false) => X64Instr::Mul8Cl,
                (RegWidth::W8, true) => X64Instr::Imul8Cl,
                (RegWidth::W16, false) => X64Instr::Mul16Cx,
                (RegWidth::W16, true) => X64Instr::Imul16Cx,
                (RegWidth::W32, false) => X64Instr::Mul32Ecx,
                (RegWidth::W32, true) => X64Instr::Imul32Ecx,
                (RegWidth::W64, false) => X64Instr::Mul64Rcx,
                (RegWidth::W64, true) => X64Instr::Imul64Rcx,
            };
            items.push(Item::Instr(op));
            emit_extend_rax(items, *w, *is_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 2,
                disp: save_rdx_disp,
            }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 1,
                disp: save_rcx_disp,
            }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
        }
        MirInstr::Rem {
            dst,
            lhs,
            rhs,
            w,
            is_signed,
            ..
        }
        | MirInstr::Div {
            dst,
            lhs,
            rhs,
            w,
            is_signed,
            ..
        } => {
            let is_rem = matches!(ins, MirInstr::Rem { .. });
            let tag = if is_rem { "rem" } else { "div" };
            let seq = *label_seq;
            *label_seq += 1;
            let div_lbl = format!("fn_{}_{}_div_{}", fn_name, tag, seq);
            let trap_lbl = format!("fn_{}_{}_trap_{}", fn_name, tag, seq);
            let done_lbl = format!("fn_{}_{}_done_{}", fn_name, tag, seq);

            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 0,
                disp: save_rax_disp,
            }));
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 1,
                disp: save_rcx_disp,
            }));
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 2,
                disp: save_rdx_disp,
            }));
            // Both operands go to scratch first: the rhs may itself be
            // allocated to rax, and writing the dividend into rax before
            // reading the rhs would silently replace the divisor.
            emit_load_vreg(items, assigns, *lhs, SCRATCH_A)?;
            emit_load_vreg(items, assigns, *rhs, SCRATCH_B)?;
            items.push(Item::Instr(X64Instr::Mov64RR { dst: 0, src: SCRATCH_A }));
            emit_extend_rax(items, *w, *is_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));
            items.push(Item::Instr(X64Instr::Mov64RR { dst: 0, src: SCRATCH_B }));
            emit_extend_rax(items, *w, *is_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_B, src: 0 }));

            // Check rhs == 0
            items.push(Item::Instr(X64Instr::Test64RR {
                a: SCRATCH_B,
                b: SCRATCH_B,
            }));
            items.push(Item::Jcc(cond_code_num(CondCode::Eq), trap_lbl.clone()));

            // Check signed MIN / -1 (or MIN % -1) overflow
            if *is_signed {
                emit_load_imm(items, 0, -1);
                items.push(Item::Instr(X64Instr::Cmp64RR {
                    lhs: SCRATCH_B,
                    rhs: 0,
                }));
                items.push(Item::Jcc(cond_code_num(CondCode::Ne), div_lbl.clone()));
                let min_val: i128 = match w {
                    RegWidth::W8 => -128,
                    RegWidth::W16 => -32768,
                    RegWidth::W32 => -2147483648,
                    RegWidth::W64 => i64::MIN as i128,
                };
                emit_load_imm(items, 0, min_val);
                items.push(Item::Instr(X64Instr::Cmp64RR {
                    lhs: SCRATCH_A,
                    rhs: 0,
                }));
                items.push(Item::Jcc(cond_code_num(CondCode::Eq), trap_lbl.clone()));
                items.push(Item::Label(div_lbl));
            }

            items.push(Item::Instr(X64Instr::Mov64RR { dst: 0, src: SCRATCH_A }));
            items.push(Item::Instr(X64Instr::Mov64RR { dst: 1, src: SCRATCH_B }));
            if *is_signed {
                items.push(Item::Instr(X64Instr::Cqo));
                items.push(Item::Instr(X64Instr::Idiv64Rcx));
            } else {
                items.push(Item::Instr(X64Instr::Xor64RR { dst: 2, src: 2 }));
                items.push(Item::Instr(X64Instr::Div64Rcx));
            }
            if is_rem {
                items.push(Item::Instr(X64Instr::Mov64RR { dst: 0, src: 2 }));
            }
            emit_extend_rax(items, *w, *is_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 2,
                disp: save_rdx_disp,
            }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 1,
                disp: save_rcx_disp,
            }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
            items.push(Item::Instr(X64Instr::Clc));
            items.push(Item::Jmp(done_lbl.clone()));

            items.push(Item::Label(trap_lbl));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 2,
                disp: save_rdx_disp,
            }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 1,
                disp: save_rcx_disp,
            }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            items.push(Item::Instr(X64Instr::Stc));
            items.push(Item::Label(done_lbl));
        }
        MirInstr::BitAnd { dst, lhs, rhs, w, is_signed, .. }
        | MirInstr::BitOr { dst, lhs, rhs, w, is_signed, .. }
        | MirInstr::BitXor { dst, lhs, rhs, w, is_signed, .. } => {
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 0,
                disp: save_rax_disp,
            }));
            emit_load_vreg(items, assigns, *lhs, SCRATCH_A)?;
            emit_load_vreg(items, assigns, *rhs, SCRATCH_B)?;
            let op = match ins {
                MirInstr::BitAnd { .. } => X64Instr::And64RR { dst: SCRATCH_A, src: SCRATCH_B },
                MirInstr::BitOr { .. } => X64Instr::Or64RR { dst: SCRATCH_A, src: SCRATCH_B },
                MirInstr::BitXor { .. } => X64Instr::Xor64RR { dst: SCRATCH_A, src: SCRATCH_B },
                _ => unreachable!(),
            };
            items.push(Item::Instr(op));
            items.push(Item::Instr(X64Instr::Mov64RR { dst: 0, src: SCRATCH_A }));
            emit_extend_rax(items, *w, *is_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
        }
        MirInstr::BitNot { dst, src, w, is_signed, .. } => {
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 0,
                disp: save_rax_disp,
            }));
            emit_load_vreg(items, assigns, *src, SCRATCH_A)?;
            items.push(Item::Instr(X64Instr::Not64R { dst: SCRATCH_A }));
            items.push(Item::Instr(X64Instr::Mov64RR { dst: 0, src: SCRATCH_A }));
            emit_extend_rax(items, *w, *is_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
        }
        MirInstr::LogNot { dst, src, .. } => {
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 0,
                disp: save_rax_disp,
            }));
            emit_load_vreg(items, assigns, *src, SCRATCH_A)?;
            items.push(Item::Instr(X64Instr::Test64RR {
                a: SCRATCH_A,
                b: SCRATCH_A,
            }));
            items.push(Item::Instr(X64Instr::SetccAl(cond_code_num(CondCode::Eq))));
            items.push(Item::Instr(X64Instr::Movzx64Al));
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
        }
        MirInstr::Neg { dst, src, w, is_signed, .. } => {
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 0,
                disp: save_rax_disp,
            }));
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 1,
                disp: save_rcx_disp,
            }));
            emit_load_vreg(items, assigns, *src, SCRATCH_B)?;
            items.push(Item::Instr(X64Instr::Xor64RR { dst: 0, src: 0 }));
            items.push(Item::Instr(X64Instr::Mov64RR { dst: 1, src: SCRATCH_B }));
            let op = match *w {
                RegWidth::W8 => X64Instr::Sub8RR { dst: 0, src: 1 },
                RegWidth::W16 => X64Instr::Sub16AxCx,
                RegWidth::W32 => X64Instr::Sub32EaxEcx,
                RegWidth::W64 => X64Instr::Sub64RR { dst: 0, src: 1 },
            };
            items.push(Item::Instr(op));
            emit_extend_rax(items, *w, *is_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 1,
                disp: save_rcx_disp,
            }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
        }
        MirInstr::Shl { dst, lhs, rhs, w, is_signed, rhs_w, rhs_signed, .. }
        | MirInstr::Shr { dst, lhs, rhs, w, is_signed, rhs_w, rhs_signed, .. } => {
            let is_shl = matches!(ins, MirInstr::Shl { .. });
            let tag = if is_shl { "shl" } else { "shr" };
            let seq = *label_seq;
            *label_seq += 1;
            let trap_lbl = format!("fn_{}_{}_trap_{}", fn_name, tag, seq);
            let done_lbl = format!("fn_{}_{}_done_{}", fn_name, tag, seq);

            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 0,
                disp: save_rax_disp,
            }));
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 1,
                disp: save_rcx_disp,
            }));
            emit_load_vreg(items, assigns, *rhs, 0)?;
            emit_extend_rax(items, *rhs_w, *rhs_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_B, src: 0 }));
            emit_load_imm(items, 0, w.bits() as i128);
            items.push(Item::Instr(X64Instr::Cmp64RR {
                lhs: SCRATCH_B,
                rhs: 0,
            }));
            items.push(Item::Jcc(cond_code_num(CondCode::GeU), trap_lbl.clone()));

            emit_load_vreg(items, assigns, *lhs, 0)?;
            emit_extend_rax(items, *w, *is_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: 1, src: SCRATCH_B }));
            let shift_op = if is_shl {
                X64Instr::Shl64RaxCl
            } else if *is_signed {
                X64Instr::Sar64RaxCl
            } else {
                X64Instr::Shr64RaxCl
            };
            items.push(Item::Instr(shift_op));
            emit_extend_rax(items, *w, *is_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 1,
                disp: save_rcx_disp,
            }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
            items.push(Item::Instr(X64Instr::Clc));
            items.push(Item::Jmp(done_lbl.clone()));

            items.push(Item::Label(trap_lbl));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 1,
                disp: save_rcx_disp,
            }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            items.push(Item::Instr(X64Instr::Stc));
            items.push(Item::Label(done_lbl));
        }
        MirInstr::Cast { dst, src, src_w, src_signed, dst_w, dst_signed, .. } => {
            let seq = *label_seq;
            *label_seq += 1;
            let trap_lbl = format!("fn_{}_cast_trap_{}", fn_name, seq);
            let done_lbl = format!("fn_{}_cast_done_{}", fn_name, seq);

            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 0,
                disp: save_rax_disp,
            }));
            emit_load_vreg(items, assigns, *src, 0)?;
            emit_extend_rax(items, *src_w, *src_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));

            let src_bits = src_w.bits();
            let dst_bits = dst_w.bits();
            match (*src_signed, *dst_signed) {
                (true, true) if dst_bits < src_bits => {
                    let lo: i128 = -(1i128 << (dst_bits - 1));
                    let hi: i128 = (1i128 << (dst_bits - 1)) - 1;
                    emit_load_imm(items, 0, lo);
                    items.push(Item::Instr(X64Instr::Cmp64RR { lhs: SCRATCH_A, rhs: 0 }));
                    items.push(Item::Jcc(cond_code_num(CondCode::LtS), trap_lbl.clone()));
                    emit_load_imm(items, 0, hi);
                    items.push(Item::Instr(X64Instr::Cmp64RR { lhs: SCRATCH_A, rhs: 0 }));
                    items.push(Item::Jcc(cond_code_num(CondCode::GtS), trap_lbl.clone()));
                }
                (false, false) if dst_bits < src_bits => {
                    let hi: i128 = (1i128 << dst_bits) - 1;
                    emit_load_imm(items, 0, hi);
                    items.push(Item::Instr(X64Instr::Cmp64RR { lhs: SCRATCH_A, rhs: 0 }));
                    items.push(Item::Jcc(cond_code_num(CondCode::GtU), trap_lbl.clone()));
                }
                (true, false) => {
                    emit_load_imm(items, 0, 0);
                    items.push(Item::Instr(X64Instr::Cmp64RR { lhs: SCRATCH_A, rhs: 0 }));
                    items.push(Item::Jcc(cond_code_num(CondCode::LtS), trap_lbl.clone()));
                    if dst_bits < src_bits {
                        let hi: i128 = (1i128 << dst_bits) - 1;
                        emit_load_imm(items, 0, hi);
                        items.push(Item::Instr(X64Instr::Cmp64RR { lhs: SCRATCH_A, rhs: 0 }));
                        items.push(Item::Jcc(cond_code_num(CondCode::GtU), trap_lbl.clone()));
                    }
                }
                (false, true) if dst_bits <= src_bits => {
                    let hi: i128 = (1i128 << (dst_bits - 1)) - 1;
                    emit_load_imm(items, 0, hi);
                    items.push(Item::Instr(X64Instr::Cmp64RR { lhs: SCRATCH_A, rhs: 0 }));
                    items.push(Item::Jcc(cond_code_num(CondCode::GtU), trap_lbl.clone()));
                }
                _ => {}
            }

            items.push(Item::Instr(X64Instr::Mov64RR { dst: 0, src: SCRATCH_A }));
            emit_extend_rax(items, *dst_w, *dst_signed);
            items.push(Item::Instr(X64Instr::Mov64RR { dst: SCRATCH_A, src: 0 }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
            items.push(Item::Instr(X64Instr::Clc));
            items.push(Item::Jmp(done_lbl.clone()));

            items.push(Item::Label(trap_lbl));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            items.push(Item::Instr(X64Instr::Stc));
            items.push(Item::Label(done_lbl));
        }
        MirInstr::Call {
            dst,
            callee,
            args,
            ..
        } => {
            if args.len() > SYSV_PARAM_REGS.len() {
                return Err(CodegenError::TooManyArgs(args.len()));
            }
            for (i, arg_v) in args.iter().enumerate() {
                emit_load_vreg(items, assigns, *arg_v, SCRATCH_A)?;
                let disp = -(((call_arg_base_slot + 1 + i) * 8) as i64);
                items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                    src: SCRATCH_A,
                    disp,
                }));
            }
            for (i, abi_reg) in SYSV_PARAM_REGS.iter().enumerate().take(args.len()) {
                let disp = -(((call_arg_base_slot + 1 + i) * 8) as i64);
                items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                    dst: phys_reg_num(*abi_reg),
                    disp,
                }));
            }
            items.push(Item::Call(format!("fn_{}", callee)));
            if let Some(d) = dst {
                emit_store_vreg(items, assigns, *d, 0)?;
            }
        }
        MirInstr::Cmp { lhs, rhs, .. } => {
            emit_load_vreg(items, assigns, *lhs, SCRATCH_A)?;
            emit_load_vreg(items, assigns, *rhs, SCRATCH_B)?;
            items.push(Item::Instr(X64Instr::Cmp64RR {
                lhs: SCRATCH_A,
                rhs: SCRATCH_B,
            }));
        }
        MirInstr::Test { src, .. } => {
            emit_load_vreg(items, assigns, *src, SCRATCH_A)?;
            items.push(Item::Instr(X64Instr::Test64RR {
                a: SCRATCH_A,
                b: SCRATCH_A,
            }));
        }
        MirInstr::Setcc { dst, cc, .. } => {
            items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                src: 0,
                disp: save_rax_disp,
            }));
            items.push(Item::Instr(X64Instr::SetccAl(cond_code_num(*cc))));
            items.push(Item::Instr(X64Instr::Movzx64Al));
            items.push(Item::Instr(X64Instr::Mov64RR {
                dst: SCRATCH_A,
                src: 0,
            }));
            items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                dst: 0,
                disp: save_rax_disp,
            }));
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
        }
        MirInstr::Avx2Vadd { .. } => {
            return Err(CodegenError::UnsupportedInstr(
                "avx2_vadd rejected on baseline64",
            ));
        }
        MirInstr::AddrOfLocal { dst, obj_id, .. } => {
            let disp = obj_disps
                .iter()
                .find(|(id, _)| *id == *obj_id)
                .map(|(_, d)| *d)
                .ok_or_else(|| CodegenError::UnresolvedLabel(format!("stack_obj#{}", obj_id)))?;
            items.push(Item::Instr(X64Instr::LeaRbpDisp32 {
                dst: SCRATCH_A,
                disp,
            }));
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
        }
        MirInstr::AddrOfGlobal { dst, sym, .. } => {
            items.push(Item::LeaGlobal(SCRATCH_A, sym.clone()));
            emit_store_vreg(items, assigns, *dst, SCRATCH_A)?;
        }
        MirInstr::LoadMem {
            dst,
            addr,
            offset,
            w,
            is_signed,
            ..
        } => {
            emit_load_vreg(items, assigns, *addr, SCRATCH_A)?;
            let disp = *offset as i64;
            let ins = match (w, is_signed) {
                (RegWidth::W8, false) => X64Instr::LoadMem8 {
                    dst: SCRATCH_B,
                    base: SCRATCH_A,
                    disp,
                },
                (RegWidth::W8, true) => X64Instr::LoadMem8S {
                    dst: SCRATCH_B,
                    base: SCRATCH_A,
                    disp,
                },
                (RegWidth::W16, false) => X64Instr::LoadMem16 {
                    dst: SCRATCH_B,
                    base: SCRATCH_A,
                    disp,
                },
                (RegWidth::W16, true) => X64Instr::LoadMem16S {
                    dst: SCRATCH_B,
                    base: SCRATCH_A,
                    disp,
                },
                (RegWidth::W32, false) => X64Instr::LoadMem32 {
                    dst: SCRATCH_B,
                    base: SCRATCH_A,
                    disp,
                },
                (RegWidth::W32, true) => X64Instr::LoadMem32S {
                    dst: SCRATCH_B,
                    base: SCRATCH_A,
                    disp,
                },
                (RegWidth::W64, _) => X64Instr::LoadMem64 {
                    dst: SCRATCH_B,
                    base: SCRATCH_A,
                    disp,
                },
            };
            items.push(Item::Instr(ins));
            emit_store_vreg(items, assigns, *dst, SCRATCH_B)?;
        }
        MirInstr::StoreMem {
            addr,
            offset,
            src,
            w,
            ..
        } => {
            emit_load_vreg(items, assigns, *addr, SCRATCH_A)?;
            emit_load_vreg(items, assigns, *src, SCRATCH_B)?;
            let disp = *offset as i64;
            let ins = match w {
                RegWidth::W8 => X64Instr::StoreMem8 {
                    base: SCRATCH_A,
                    disp,
                    src: SCRATCH_B,
                },
                RegWidth::W16 => X64Instr::StoreMem16 {
                    base: SCRATCH_A,
                    disp,
                    src: SCRATCH_B,
                },
                RegWidth::W32 => X64Instr::StoreMem32 {
                    base: SCRATCH_A,
                    disp,
                    src: SCRATCH_B,
                },
                RegWidth::W64 => X64Instr::StoreMem64 {
                    base: SCRATCH_A,
                    disp,
                    src: SCRATCH_B,
                },
            };
            items.push(Item::Instr(ins));
        }
        MirInstr::Syscall {
            dst,
            num,
            args,
            ..
        } => {
            // Stage num + 6 args into stack slots first to prevent any register-clobber cycles.
            let operands = [
                *num, args[0], args[1], args[2], args[3], args[4], args[5],
            ];
            for (idx, v) in operands.iter().enumerate() {
                emit_load_vreg(items, assigns, *v, SCRATCH_A)?;
                items.push(Item::Instr(X64Instr::StoreRbpDisp32 {
                    src: SCRATCH_A,
                    disp: spill_disp(call_arg_base_slot + idx),
                }));
            }
            // Linux x86-64 syscall ABI: rax=num, rdi=a0, rsi=a1, rdx=a2, r10=a3, r8=a4, r9=a5.
            const SYSCALL_REGS: [u8; 7] = [0, 7, 6, 2, 10, 8, 9];
            for (idx, &hw) in SYSCALL_REGS.iter().enumerate() {
                items.push(Item::Instr(X64Instr::LoadRbpDisp32 {
                    dst: hw,
                    disp: spill_disp(call_arg_base_slot + idx),
                }));
            }
            items.push(Item::Instr(X64Instr::Syscall));
            emit_store_vreg(items, assigns, *dst, 0)?;
        }
    }
    Ok(())
}

fn emit_mir_term(
    items: &mut Vec<Item>,
    fn_name: &str,
    term: &MirTerm,
    assigns: &[(VReg, Loc)],
    epilogue_label: &str,
    trap_label: &str,
) -> Result<(), CodegenError> {
    match term {
        MirTerm::Jmp { target, .. } => {
            items.push(Item::Jmp(format!("fn_{}_bb{}", fn_name, target)));
        }
        MirTerm::Jcc {
            cc,
            then_bb,
            else_bb,
            ..
        } => {
            items.push(Item::Jcc(
                cond_code_num(*cc),
                format!("fn_{}_bb{}", fn_name, then_bb),
            ));
            items.push(Item::Jmp(format!("fn_{}_bb{}", fn_name, else_bb)));
        }
        MirTerm::Ret { src, .. } => {
            if let Some(v) = src {
                emit_load_vreg(items, assigns, *v, 0)?; // return value in RAX
            } else {
                items.push(Item::Instr(X64Instr::Xor64RR { dst: 0, src: 0 }));
            }
            items.push(Item::Jmp(String::from(epilogue_label)));
        }
        MirTerm::Trap { .. } => {
            items.push(Item::Jmp(String::from(trap_label)));
        }
        MirTerm::RawExit { code, .. } => {
            emit_load_vreg(items, assigns, *code, 7)?; // rdi = code
            items.push(Item::Instr(X64Instr::Mov64Imm32 { dst: 0, imm: 60 })); // rax = 60 (SYS_exit)
            items.push(Item::Instr(X64Instr::Syscall));
        }
    }
    Ok(())
}

/// Emit the explicit, separate `_start` harness stub that loads CLI arguments
/// into SysV registers, calls `fn_<entry_name>`, prints the full-width 64-bit
/// result in decimal + `\n` to stdout (fd=1), and exits with code 0.
///
/// Trap paths jump to a separate `trap_stub` containing `ud2` (`0F 0B`),
/// cleanly distinguishing a source trap (`SIGILL`) from any normal return value
/// (including 132).
fn emit_start_stub(
    items: &mut Vec<Item>,
    entry_fn: &MirFn,
    cli_args: &[i128],
    print_result: bool,
) -> Result<(), CodegenError> {
    if cli_args.len() > SYSV_PARAM_REGS.len() {
        return Err(CodegenError::TooManyArgs(cli_args.len()));
    }
    items.push(Item::Label(String::from("_start")));
    // Align stack to 16 bytes for SysV entry.
    for (idx, &val) in cli_args.iter().enumerate() {
        let reg_hw = phys_reg_num(SYSV_PARAM_REGS[idx]);
        emit_load_imm(items, reg_hw, val);
    }
    items.push(Item::Call(format!("fn_{}", entry_fn.name)));

    if print_result {
        // Print RAX as unsigned/signed decimal + '\n' to stdout (fd=1) using a small
        // self-contained stack buffer (32 bytes), zero libc dependencies.
        // We emit raw, verified x86-64 bytes for the compact decimal formatter stub:
        //   r12 = rax (value), r13 = sign flag (0 or 1), rsp -= 32, rsi = rsp + 31
        //   *rsi = '\n' (0x0A)
        //   loop: divide r12 by 10, store ('0' + rem) at [--rsi], repeat while r12 != 0
        //   if sign: store '-' at [--rsi]
        //   write(fd=1, buf=rsi, len=(rsp+32)-rsi)
        //   exit(0)
        // Using RawBytes here keeps the harness stub explicit and separate from fn bodies.
        let mut stub: Vec<u8> = Vec::new();
        // sub rsp, 32
        stub.extend_from_slice(&[0x48, 0x83, 0xEC, 0x20]);
        // mov r12, rax
        stub.extend_from_slice(&[0x49, 0x89, 0xC4]);
        // xor r13d, r13d (is_neg = 0)
        stub.extend_from_slice(&[0x45, 0x31, 0xED]);
        if entry_fn.ret_signed {
            // test r12, r12
            stub.extend_from_slice(&[0x4D, 0x85, 0xE4]);
            // jns +6 (skip neg & set flag)
            stub.extend_from_slice(&[0x79, 0x06]);
            // neg r12 (49 F7 DC)
            stub.extend_from_slice(&[0x49, 0xF7, 0xDC]);
            // mov r13b, 1 (41 B5 01)
            stub.extend_from_slice(&[0x41, 0xB5, 0x01]);
        }
        // lea rsi, [rsp + 31]
        stub.extend_from_slice(&[0x48, 0x8D, 0x74, 0x24, 0x1F]);
        // mov byte ptr [rsi], 0x0A ('\n')
        stub.extend_from_slice(&[0xC6, 0x06, 0x0A]);
        // mov rax, r12
        stub.extend_from_slice(&[0x4C, 0x89, 0xE0]);
        // mov rcx, 10
        stub.extend_from_slice(&[0x48, 0xC7, 0xC1, 0x0A, 0x00, 0x00, 0x00]);
        // loop_start: (offset recorded locally)
        let loop_start = stub.len();
        // xor rdx, rdx
        stub.extend_from_slice(&[0x48, 0x31, 0xD2]);
        // div rcx
        stub.extend_from_slice(&[0x48, 0xF7, 0xF1]);
        // add dl, '0'
        stub.extend_from_slice(&[0x80, 0xC2, 0x30]);
        // dec rsi
        stub.extend_from_slice(&[0x48, 0xFF, 0xCE]);
        // mov [rsi], dl
        stub.extend_from_slice(&[0x88, 0x16]);
        // test rax, rax
        stub.extend_from_slice(&[0x48, 0x85, 0xC0]);
        // jnz loop_start
        let rel = (loop_start as i64) - ((stub.len() + 2) as i64);
        stub.extend_from_slice(&[0x75, rel as i8 as u8]);
        // if is_neg: store '-'
        // test r13b, r13b
        stub.extend_from_slice(&[0x45, 0x84, 0xED]);
        // jz +6
        stub.extend_from_slice(&[0x74, 0x06]);
        // dec rsi
        stub.extend_from_slice(&[0x48, 0xFF, 0xCE]);
        // mov byte ptr [rsi], '-' (0x2D)
        stub.extend_from_slice(&[0xC6, 0x06, 0x2D]);
        // compute len = (rsp + 32) - rsi -> rdx
        // lea rdx, [rsp + 32]
        stub.extend_from_slice(&[0x48, 0x8D, 0x54, 0x24, 0x20]);
        // sub rdx, rsi
        stub.extend_from_slice(&[0x48, 0x29, 0xF2]);
        // mov rdi, 1 (stdout)
        stub.extend_from_slice(&[0x48, 0xC7, 0xC7, 0x01, 0x00, 0x00, 0x00]);
        // mov rax, 1 (sys_write)
        stub.extend_from_slice(&[0x48, 0xC7, 0xC0, 0x01, 0x00, 0x00, 0x00]);
        // syscall
        stub.extend_from_slice(&[0x0F, 0x05]);
        // add rsp, 32
        stub.extend_from_slice(&[0x48, 0x83, 0xC4, 0x20]);
        // exit(0): mov rdi, 0; mov rax, 60; syscall
        stub.extend_from_slice(&[0x48, 0x31, 0xFF]);
        stub.extend_from_slice(&[0x48, 0xC7, 0xC0, 0x3C, 0x00, 0x00, 0x00]);
        stub.extend_from_slice(&[0x0F, 0x05]);

        items.push(Item::RawBytes(stub));
    } else {
        // exit(rax as u8)
        items.push(Item::Instr(X64Instr::Mov64RR { dst: 7, src: 0 })); // mov rdi, rax
        items.push(Item::Instr(X64Instr::Mov64Imm32 { dst: 0, imm: 60 })); // mov rax, 60
        items.push(Item::Instr(X64Instr::Syscall));
    }
    Ok(())
}

/// Resolve symbolic labels and encode all items into flat x86-64 machine bytes.
fn resolve_and_encode(items: &[Item]) -> Result<(Vec<u8>, usize, usize), CodegenError> {
    let mut offsets: BTreeMap<String, usize> = BTreeMap::new();
    let mut cur = 0usize;
    for it in items {
        if let Item::Label(name) = it {
            offsets.insert(name.clone(), cur);
        } else {
            cur += it.byte_len()?;
        }
    }

    let mut out = Vec::with_capacity(cur);
    let mut pos = 0usize;
    let mut trap_off = 0usize;
    for it in items {
        match it {
            Item::Label(name) => {
                if name == "trap_stub" {
                    trap_off = pos;
                }
            }
            Item::Instr(ins) => {
                let bytes = encode_one(*ins).map_err(CodegenError::Encode)?;
                pos += bytes.len();
                out.extend_from_slice(&bytes);
            }
            Item::RawBytes(b) => {
                pos += b.len();
                out.extend_from_slice(b);
            }
            Item::Jmp(target) => {
                let t = *offsets
                    .get(target)
                    .ok_or_else(|| CodegenError::UnresolvedLabel(target.clone()))?;
                let disp = (t as i64) - ((pos + 5) as i64);
                if !(-2147483648..=2147483647).contains(&disp) {
                    return Err(CodegenError::DispOutOfRange(target.clone(), disp));
                }
                let bytes = encode_one(X64Instr::JmpRel32(disp)).map_err(CodegenError::Encode)?;
                pos += bytes.len();
                out.extend_from_slice(&bytes);
            }
            Item::Jcc(cc, target) => {
                let t = *offsets
                    .get(target)
                    .ok_or_else(|| CodegenError::UnresolvedLabel(target.clone()))?;
                let disp = (t as i64) - ((pos + 6) as i64);
                if !(-2147483648..=2147483647).contains(&disp) {
                    return Err(CodegenError::DispOutOfRange(target.clone(), disp));
                }
                let bytes =
                    encode_one(X64Instr::JccRel32 { cc: *cc, disp }).map_err(CodegenError::Encode)?;
                pos += bytes.len();
                out.extend_from_slice(&bytes);
            }
            Item::Call(target) => {
                let t = *offsets
                    .get(target)
                    .ok_or_else(|| CodegenError::UnresolvedLabel(target.clone()))?;
                let disp = (t as i64) - ((pos + 5) as i64);
                if !(-2147483648..=2147483647).contains(&disp) {
                    return Err(CodegenError::DispOutOfRange(target.clone(), disp));
                }
                let bytes = encode_one(X64Instr::CallRel32(disp)).map_err(CodegenError::Encode)?;
                pos += bytes.len();
                out.extend_from_slice(&bytes);
            }
            Item::CallExt(_) | Item::LeaGlobal(_, _) => {
                return Err(CodegenError::UnsupportedInstr(
                    "external relocation requires compile_module_object",
                ));
            }
        }
    }
    let start_off = *offsets.get("_start").unwrap_or(&0);
    Ok((out, start_off, trap_off))
}

pub struct CompiledCode {
    pub text: Vec<u8>,
    pub trap_off: usize,
    pub fn_count: usize,
}

/// Compile a full `MirFn` slice with their validated `AllocResult`s into
/// standalone `.text` bytes starting at `_start`, keeping function bodies and
/// the `ud2` trap stub explicitly separated.
pub fn compile_to_text(
    target: &TargetProfile,
    fns: &[(&MirFn, &ValidatedAlloc)],
    entry_name: &str,
    cli_args: &[i128],
    print_result: bool,
) -> Result<CompiledCode, CodegenError> {
    if !target.authorized {
        return Err(CodegenError::Target(TargetError::DeferredTarget(
            target.name,
        )));
    }
    let (entry_fn, _) = fns
        .iter()
        .find(|(f, _)| f.name == entry_name)
        .ok_or_else(|| CodegenError::MissingEntryFn(String::from(entry_name)))?;

    let mut items: Vec<Item> = Vec::new();
    let trap_label = "trap_stub";

    // 1. Explicit `_start` harness stub at offset 0 (so ELF e_entry points to _start).
    emit_start_stub(&mut items, entry_fn, cli_args, print_result)?;

    // 2. Compiled function bodies (derived directly from actual MirFn + ValidatedAlloc).
    for (f, alloc) in fns {
        emit_mir_fn(&mut items, f, alloc.inner(), trap_label)?;
    }

    // 3. Explicit separate trap stub (`ud2`, 0x0F 0x0B).
    items.push(Item::Label(String::from(trap_label)));
    items.push(Item::Instr(X64Instr::Ud2));

    let (text, _start_off, trap_off) = resolve_and_encode(&items)?;
    Ok(CompiledCode {
        text,
        trap_off,
        fn_count: fns.len(),
    })
}

/// Metadata linking a MIR function to its ELF symbol name and visibility.
#[derive(Clone, Debug)]
pub struct ModuleFnMeta {
    pub mir_fn_name: String,
    pub elf_sym: String,
    pub global: bool,
}

/// Initialized static storage entry emitted into `.rodata` (immutable) or `.data` (mut).
#[derive(Clone, Debug)]
pub struct StaticDataSpec {
    pub elf_sym: String,
    pub is_mut: bool,
    pub global: bool,
    pub bytes: Vec<u8>,
}

fn resolve_and_encode_with_relocs(
    items: &[Item],
) -> Result<(Vec<u8>, BTreeMap<String, usize>, Vec<RelocSpec>), CodegenError> {
    let mut offsets: BTreeMap<String, usize> = BTreeMap::new();
    let mut cur = 0usize;
    for it in items {
        if let Item::Label(name) = it {
            offsets.insert(name.clone(), cur);
        }
        cur += it.byte_len()?;
    }

    let mut out = Vec::with_capacity(cur);
    let mut relocs = Vec::new();
    let mut pos = 0usize;
    for it in items {
        match it {
            Item::Label(_) => {}
            Item::Instr(ins) => {
                let bytes = encode_one(*ins).map_err(CodegenError::Encode)?;
                pos += bytes.len();
                out.extend_from_slice(&bytes);
            }
            Item::RawBytes(b) => {
                pos += b.len();
                out.extend_from_slice(b);
            }
            Item::Jmp(target) => {
                let t = *offsets
                    .get(target)
                    .ok_or_else(|| CodegenError::UnresolvedLabel(target.clone()))?;
                let disp = (t as i64) - ((pos + 5) as i64);
                if !(-2147483648..=2147483647).contains(&disp) {
                    return Err(CodegenError::DispOutOfRange(target.clone(), disp));
                }
                let bytes = encode_one(X64Instr::JmpRel32(disp)).map_err(CodegenError::Encode)?;
                pos += bytes.len();
                out.extend_from_slice(&bytes);
            }
            Item::Jcc(cc, target) => {
                let t = *offsets
                    .get(target)
                    .ok_or_else(|| CodegenError::UnresolvedLabel(target.clone()))?;
                let disp = (t as i64) - ((pos + 6) as i64);
                if !(-2147483648..=2147483647).contains(&disp) {
                    return Err(CodegenError::DispOutOfRange(target.clone(), disp));
                }
                let bytes =
                    encode_one(X64Instr::JccRel32 { cc: *cc, disp }).map_err(CodegenError::Encode)?;
                pos += bytes.len();
                out.extend_from_slice(&bytes);
            }
            Item::Call(target) => {
                let t = *offsets
                    .get(target)
                    .ok_or_else(|| CodegenError::UnresolvedLabel(target.clone()))?;
                let disp = (t as i64) - ((pos + 5) as i64);
                if !(-2147483648..=2147483647).contains(&disp) {
                    return Err(CodegenError::DispOutOfRange(target.clone(), disp));
                }
                let bytes = encode_one(X64Instr::CallRel32(disp)).map_err(CodegenError::Encode)?;
                pos += bytes.len();
                out.extend_from_slice(&bytes);
            }
            Item::CallExt(sym) => {
                relocs.push(RelocSpec {
                    offset: (pos + 1) as u64,
                    sym_name: sym.clone(),
                    r_type: R_X86_64_PLT32,
                    addend: -4,
                });
                let bytes = encode_one(X64Instr::CallRel32(0)).map_err(CodegenError::Encode)?;
                pos += bytes.len();
                out.extend_from_slice(&bytes);
            }
            Item::LeaGlobal(dst, sym) => {
                relocs.push(RelocSpec {
                    offset: (pos + 3) as u64,
                    sym_name: sym.clone(),
                    r_type: R_X86_64_PC32,
                    addend: -4,
                });
                let bytes = encode_one(X64Instr::LeaRipRel32 { dst: *dst, disp: 0 })
                    .map_err(CodegenError::Encode)?;
                pos += bytes.len();
                out.extend_from_slice(&bytes);
            }
        }
    }
    Ok((out, offsets, relocs))
}

/// Compile one LARAS module into a standalone relocatable `ObjectSpec` with real
/// ELF relocations for cross-module calls, extern SysV64 calls, and static data.
pub fn compile_module_object(
    target: &TargetProfile,
    fns: &[(&MirFn, &ValidatedAlloc, &ModuleFnMeta)],
    statics: &[StaticDataSpec],
    undef_syms: &[String],
) -> Result<ObjectSpec, CodegenError> {
    if !target.authorized {
        return Err(CodegenError::Target(TargetError::DeferredTarget(
            target.name,
        )));
    }
    let local_fn_names: BTreeMap<String, String> = fns
        .iter()
        .map(|(_, _, m)| (m.mir_fn_name.clone(), m.elf_sym.clone()))
        .collect();

    let mut items: Vec<Item> = Vec::new();
    let trap_label = "trap_stub";
    let mut fn_markers: Vec<(String, String, bool)> = Vec::new();

    for (f, alloc, meta) in fns {
        let start_lbl = format!("fn_{}", f.name);
        let end_lbl = format!("fn_{}_end", f.name);
        emit_mir_fn(&mut items, f, alloc.inner(), trap_label)?;
        items.push(Item::Label(end_lbl.clone()));
        fn_markers.push((start_lbl, end_lbl, meta.global));
    }

    // Rewrite `Item::Call("fn_<callee>")` into `Item::CallExt("<sym>")` for external targets.
    for it in items.iter_mut() {
        if let Item::Call(target_lbl) = it {
            if let Some(callee) = target_lbl.strip_prefix("fn_") {
                if !local_fn_names.contains_key(callee) {
                    *it = Item::CallExt(String::from(callee));
                }
            }
        }
    }

    items.push(Item::Label(String::from(trap_label)));
    items.push(Item::Instr(X64Instr::Ud2));

    let (text, offsets, relocs) = resolve_and_encode_with_relocs(&items)?;

    let mut symbols: Vec<SymDef> = Vec::new();
    for ((_, _, meta), (start_lbl, end_lbl, global)) in fns.iter().zip(fn_markers.iter()) {
        let start = *offsets.get(start_lbl).unwrap_or(&0) as u64;
        let end = *offsets.get(end_lbl).unwrap_or(&0) as u64;
        symbols.push(SymDef {
            name: meta.elf_sym.clone(),
            section: SymSection::Text,
            offset: start,
            size: end.saturating_sub(start),
            global: *global,
            is_func: true,
        });
    }

    let mut rodata: Vec<u8> = Vec::new();
    let mut data: Vec<u8> = Vec::new();
    for st in statics {
        let (sec, buf) = if st.is_mut {
            (SymSection::Data, &mut data)
        } else {
            (SymSection::Rodata, &mut rodata)
        };
        while buf.len() % 8 != 0 {
            buf.push(0);
        }
        let off = buf.len() as u64;
        buf.extend_from_slice(&st.bytes);
        symbols.push(SymDef {
            name: st.elf_sym.clone(),
            section: sec,
            offset: off,
            size: st.bytes.len() as u64,
            global: st.global,
            is_func: false,
        });
    }

    let mut seen_undef: BTreeMap<String, ()> = BTreeMap::new();
    for sym in undef_syms {
        if !symbols.iter().any(|s| s.name == *sym) && seen_undef.insert(sym.clone(), ()).is_none() {
            symbols.push(SymDef {
                name: sym.clone(),
                section: SymSection::Undef,
                offset: 0,
                size: 0,
                global: true,
                is_func: false,
            });
        }
    }
    for r in &relocs {
        if !symbols.iter().any(|s| s.name == r.sym_name)
            && seen_undef.insert(r.sym_name.clone(), ()).is_none()
        {
            symbols.push(SymDef {
                name: r.sym_name.clone(),
                section: SymSection::Undef,
                offset: 0,
                size: 0,
                global: true,
                is_func: false,
            });
        }
    }

    Ok(ObjectSpec {
        text,
        rodata,
        data,
        symbols,
        relocs,
    })
}

/// Emit the separate `_start` entry stub object for `kind=exe` normal entries.
/// Captures `argc`/`argv` from the initial kernel stack into `__laras_rt_argc` and
/// `__laras_rt_argv` before calling `entry_sym` via `R_X86_64_PLT32`, then exits
/// with the low 8 bits of `rax` via Linux x86-64 `SYS_exit` (60).
pub fn emit_project_start_stub_obj(entry_sym: &str) -> ObjectSpec {
    // mov rax, [rsp]                    (48 8B 04 24)
    // lea r11, [rip + __laras_rt_argc]   (4C 8D 1D 00 00 00 00) -> PC32 @ 7, addend -4
    // mov [r11], rax                    (49 89 03)
    // lea rax, [rsp + 8]                (48 8D 44 24 08)
    // lea r11, [rip + __laras_rt_argv]   (4C 8D 1D 00 00 00 00) -> PC32 @ 22, addend -4
    // mov [r11], rax                    (49 89 03)
    // call entry_sym                    (E8 00 00 00 00)       -> PLT32 @ 30, addend -4
    // mov rdi, rax                      (48 89 C7)
    // mov eax, 60                       (B8 3C 00 00 00)
    // syscall                           (0F 05)
    let text = vec![
        0x48, 0x8B, 0x04, 0x24,
        0x4C, 0x8D, 0x1D, 0x00, 0x00, 0x00, 0x00,
        0x49, 0x89, 0x03,
        0x48, 0x8D, 0x44, 0x24, 0x08,
        0x4C, 0x8D, 0x1D, 0x00, 0x00, 0x00, 0x00,
        0x49, 0x89, 0x03,
        0xE8, 0x00, 0x00, 0x00, 0x00,
        0x48, 0x89, 0xC7,
        0xB8, 0x3C, 0x00, 0x00, 0x00,
        0x0F, 0x05,
    ];
    let text_len = text.len() as u64;
    ObjectSpec {
        text,
        rodata: Vec::new(),
        data: vec![0u8; 16],
        symbols: vec![
            SymDef {
                name: String::from("_start"),
                section: SymSection::Text,
                offset: 0,
                size: text_len,
                global: true,
                is_func: true,
            },
            SymDef {
                name: String::from("__laras_rt_argc"),
                section: SymSection::Data,
                offset: 0,
                size: 8,
                global: true,
                is_func: false,
            },
            SymDef {
                name: String::from("__laras_rt_argv"),
                section: SymSection::Data,
                offset: 8,
                size: 8,
                global: true,
                is_func: false,
            },
            SymDef {
                name: String::from(entry_sym),
                section: SymSection::Undef,
                offset: 0,
                size: 0,
                global: true,
                is_func: true,
            },
        ],
        relocs: vec![
            RelocSpec {
                offset: 7,
                sym_name: String::from("__laras_rt_argc"),
                r_type: R_X86_64_PC32,
                addend: -4,
            },
            RelocSpec {
                offset: 22,
                sym_name: String::from("__laras_rt_argv"),
                r_type: R_X86_64_PC32,
                addend: -4,
            },
            RelocSpec {
                offset: 30,
                sym_name: String::from(entry_sym),
                r_type: R_X86_64_PLT32,
                addend: -4,
            },
        ],
    }
}
