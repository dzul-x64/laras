use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use laras_mir::ir::{MirFn, MirInstr, MirTerm, VReg};
use laras_mir::isa::{is_legal_view, PhysReg, RegView};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loc {
    Phys(PhysReg),
    Spill(usize),
}

impl Loc {
    pub fn to_str_repr(&self) -> String {
        match self {
            Loc::Phys(r) => String::from(phys_reg_name(*r)),
            Loc::Spill(s) => format!("[rbp-{}]", (s + 1) * 8),
        }
    }
}

pub fn phys_reg_name(r: PhysReg) -> &'static str {
    match r {
        PhysReg::Rax => "rax",
        PhysReg::Rbx => "rbx",
        PhysReg::Rcx => "rcx",
        PhysReg::Rdx => "rdx",
        PhysReg::Rsi => "rsi",
        PhysReg::Rdi => "rdi",
        PhysReg::Rbp => "rbp",
        PhysReg::Rsp => "rsp",
        PhysReg::R8 => "r8",
        PhysReg::R9 => "r9",
        PhysReg::R10 => "r10",
        PhysReg::R11 => "r11",
        PhysReg::R12 => "r12",
        PhysReg::R13 => "r13",
        PhysReg::R14 => "r14",
        PhysReg::R15 => "r15",
    }
}

pub const SYSV_PARAM_REGS: &[PhysReg] = &[
    PhysReg::Rdi,
    PhysReg::Rsi,
    PhysReg::Rdx,
    PhysReg::Rcx,
    PhysReg::R8,
    PhysReg::R9,
];

pub const CALLEE_SAVED_REGS: &[PhysReg] = &[
    PhysReg::Rbx,
    PhysReg::R12,
    PhysReg::R13,
    PhysReg::R14,
    PhysReg::R15,
];

pub const CALLER_SAVED_REGS: &[PhysReg] = &[
    PhysReg::Rax,
    PhysReg::Rcx,
    PhysReg::Rdx,
    PhysReg::Rsi,
    PhysReg::Rdi,
    PhysReg::R8,
    PhysReg::R9,
    PhysReg::R10,
    PhysReg::R11,
];

pub const DEFAULT_POOL: &[PhysReg] = &[
    PhysReg::Rdi,
    PhysReg::Rsi,
    PhysReg::Rdx,
    PhysReg::Rcx,
    PhysReg::R8,
    PhysReg::R9,
    PhysReg::Rax,
];

pub fn pool_of_count(n: usize) -> Vec<PhysReg> {
    match n {
        1 => vec![PhysReg::Rdi],
        2 => vec![PhysReg::Rdi, PhysReg::Rsi],
        3 => vec![PhysReg::Rdi, PhysReg::Rsi, PhysReg::Rdx],
        4 => vec![PhysReg::Rdi, PhysReg::Rsi, PhysReg::Rdx, PhysReg::Rcx],
        5 => vec![
            PhysReg::Rdi,
            PhysReg::Rsi,
            PhysReg::Rdx,
            PhysReg::Rcx,
            PhysReg::R8,
        ],
        6 => vec![
            PhysReg::Rdi,
            PhysReg::Rsi,
            PhysReg::Rdx,
            PhysReg::Rcx,
            PhysReg::R8,
            PhysReg::R9,
        ],
        _ => DEFAULT_POOL.to_vec(),
    }
}

#[derive(Clone, Debug)]
pub struct AllocConfig {
    pub pool: Vec<PhysReg>,
    pub allow_spill: bool,
    pub require_fixed_abi: bool,
}

impl Default for AllocConfig {
    fn default() -> Self {
        Self {
            pool: DEFAULT_POOL.to_vec(),
            allow_spill: true,
            require_fixed_abi: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveRange {
    pub vreg: VReg,
    pub start: usize,
    pub finish: usize,
}

impl LiveRange {
    pub fn overlaps(&self, other: &LiveRange) -> bool {
        self.vreg != other.vreg && self.start <= other.finish && other.start <= self.finish
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllocResult {
    pub assignments: Vec<(VReg, Loc)>,
    pub live_ranges: Vec<LiveRange>,
    pub spill_slots: usize,
    pub frame_size: usize,
    pub spill_traffic: usize,
    pub abi_traffic: usize,
}

impl AllocResult {
    pub fn to_str_repr(&self) -> String {
        let mut parts = Vec::with_capacity(self.assignments.len());
        for (v, l) in &self.assignments {
            parts.push(format!("v{}->{}", v, l.to_str_repr()));
        }
        format!(
            "spills={} frame={} spill_traffic={} abi_traffic={} assign=[{}]",
            self.spill_slots,
            self.frame_size,
            self.spill_traffic,
            self.abi_traffic,
            parts.join(", ")
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegallocError {
    SpillForbidden(VReg),
    MissingAssignment(VReg),
    Conflict(VReg, VReg, PhysReg),
    BadFrameAlignment(usize),
    BadSpillSlot(VReg, usize, usize),
    IllegalHigh8(VReg, PhysReg, bool),
    BadAbiReturn(VReg, Loc),
    BadAbiParam(VReg, PhysReg, Loc),
    UnsupportedExtraParam(usize, VReg),
    CallBoundaryClobber(VReg, PhysReg),
}

impl RegallocError {
    pub fn to_str_repr(&self) -> String {
        match self {
            RegallocError::SpillForbidden(v) => format!("SPILL_FORBIDDEN v{}", v),
            RegallocError::MissingAssignment(v) => format!("MISSING_ASSIGN v{}", v),
            RegallocError::Conflict(v1, v2, r) => {
                format!("CONFLICT v{} v{} {}", v1, v2, phys_reg_name(*r))
            }
            RegallocError::BadFrameAlignment(sz) => format!("BAD_FRAME_ALIGN {}", sz),
            RegallocError::BadSpillSlot(v, s, lim) => {
                format!("BAD_SPILL_SLOT v{} {} >= {}", v, s, lim)
            }
            RegallocError::IllegalHigh8(v, r, rex) => {
                format!("ILLEGAL_HIGH8 v{} {} rex={}", v, phys_reg_name(*r), rex)
            }
            RegallocError::BadAbiReturn(v, got) => {
                format!("BAD_ABI_RET v{} {}", v, got.to_str_repr())
            }
            RegallocError::BadAbiParam(v, exp, got) => {
                format!("BAD_ABI_PARAM v{} exp={} got={}", v, phys_reg_name(*exp), got.to_str_repr())
            }
            RegallocError::UnsupportedExtraParam(idx, v) => {
                format!("UNSUPPORTED_EXTRA_PARAM idx={} v{}", idx, v)
            }
            RegallocError::CallBoundaryClobber(v, r) => {
                format!("CALL_CLOBBER v{} {}", v, phys_reg_name(*r))
            }
        }
    }
}

/// Proof-carrying wrapper around an `AllocResult` that has passed `validate_alloc`
/// (frame alignment, spill bounds, no-spill enforcement, conflict freedom, and
/// mandatory fixed SysV ABI parameter checking with no silent zip truncation).
/// Private inner field prevents unchecked construction outside `validate_alloc`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedAlloc {
    inner: AllocResult,
}

impl ValidatedAlloc {
    pub fn inner(&self) -> &AllocResult {
        &self.inner
    }
}

pub fn align_frame_16(slots: usize) -> usize {
    let raw = slots * 8;
    let rem = raw % 16;
    if rem == 0 {
        raw
    } else {
        raw + (16 - rem)
    }
}

/// Architectural zero-extension when writing a 32-bit GPR sub-register (e.g. EAX -> RAX).
pub fn write_low32(_full64: u64, val32: u64) -> u64 {
    val32 & 0xFFFF_FFFF
}

fn instr_vregs(ins: &MirInstr) -> Vec<VReg> {
    match ins {
        MirInstr::MovImm { dst, .. } => vec![*dst],
        MirInstr::Mov { dst, src, .. } => vec![*dst, *src],
        MirInstr::Add { dst, lhs, rhs, .. } => vec![*dst, *lhs, *rhs],
        MirInstr::Sub { dst, lhs, rhs, .. } => vec![*dst, *lhs, *rhs],
        MirInstr::Imul { dst, lhs, rhs, .. } => vec![*dst, *lhs, *rhs],
        MirInstr::Rem { dst, lhs, rhs, .. } => vec![*dst, *lhs, *rhs],
        MirInstr::Div { dst, lhs, rhs, .. } => vec![*dst, *lhs, *rhs],
        MirInstr::BitAnd { dst, lhs, rhs, .. } => vec![*dst, *lhs, *rhs],
        MirInstr::BitOr { dst, lhs, rhs, .. } => vec![*dst, *lhs, *rhs],
        MirInstr::BitXor { dst, lhs, rhs, .. } => vec![*dst, *lhs, *rhs],
        MirInstr::BitNot { dst, src, .. } => vec![*dst, *src],
        MirInstr::LogNot { dst, src, .. } => vec![*dst, *src],
        MirInstr::Neg { dst, src, .. } => vec![*dst, *src],
        MirInstr::Shl { dst, lhs, rhs, .. } => vec![*dst, *lhs, *rhs],
        MirInstr::Shr { dst, lhs, rhs, .. } => vec![*dst, *lhs, *rhs],
        MirInstr::Cast { dst, src, .. } => vec![*dst, *src],
        MirInstr::Call { dst, args, .. } => {
            let mut v = args.clone();
            if let Some(d) = dst {
                v.push(*d);
            }
            v
        }
        MirInstr::Cmp { lhs, rhs, .. } => vec![*lhs, *rhs],
        MirInstr::Test { src, .. } => vec![*src],
        MirInstr::Setcc { dst, .. } => vec![*dst],
        MirInstr::Avx2Vadd { dst, lhs, rhs, .. } => vec![*dst, *lhs, *rhs],
        MirInstr::AddrOfLocal { dst, .. } | MirInstr::AddrOfGlobal { dst, .. } => vec![*dst],
        MirInstr::LoadMem { dst, addr, .. } => vec![*dst, *addr],
        MirInstr::StoreMem { addr, src, .. } => vec![*addr, *src],
        MirInstr::Syscall { dst, num, args, .. } => {
            vec![*dst, *num, args[0], args[1], args[2], args[3], args[4], args[5]]
        }
    }
}

fn term_vregs(term: &MirTerm) -> Vec<VReg> {
    match term {
        MirTerm::Ret { src: Some(s), .. } | MirTerm::RawExit { code: s, .. } => vec![*s],
        _ => vec![],
    }
}

fn touch_range(ranges: &mut Vec<LiveRange>, v: VReg, pos: usize) {
    if let Some(r) = ranges.iter_mut().find(|r| r.vreg == v) {
        if pos < r.start {
            r.start = pos;
        }
        if pos > r.finish {
            r.finish = pos;
        }
    } else {
        ranges.push(LiveRange {
            vreg: v,
            start: pos,
            finish: pos,
        });
    }
}

pub fn compute_live_ranges(f: &MirFn) -> Vec<LiveRange> {
    let mut ranges = Vec::new();
    for (v, _, _) in &f.params {
        touch_range(&mut ranges, *v, 0);
    }
    let mut pos = 1usize;
    let mut bb_bounds: Vec<(usize, usize, usize, Vec<usize>)> = Vec::with_capacity(f.blocks.len());
    for b in &f.blocks {
        let start = pos;
        for ins in &b.instrs {
            for v in instr_vregs(ins) {
                touch_range(&mut ranges, v, pos);
            }
            pos += 1;
        }
        for v in term_vregs(&b.term) {
            touch_range(&mut ranges, v, pos);
        }
        let end = pos;
        pos += 1;
        bb_bounds.push((b.id, start, end, b.term.succs()));
    }
    // Extend live ranges across loop back-edges: if a vreg is defined before or at
    // a loop header and used at/after the header, keep it live through the back-edge.
    let mut changed = true;
    while changed {
        changed = false;
        for &(_bid, b_start, b_end, ref succs) in &bb_bounds {
            for &succ_id in succs {
                if let Some(&(_, s_start, _, _)) = bb_bounds.iter().find(|(id, _, _, _)| *id == succ_id) {
                    if s_start <= b_start {
                        for r in &mut ranges {
                            if r.start < s_start && r.finish >= s_start && r.finish < b_end {
                                r.finish = b_end;
                                changed = true;
                            }
                        }
                    }
                }
            }
        }
    }
    ranges
}

pub fn lookup_loc(assigns: &[(VReg, Loc)], v: VReg) -> Option<Loc> {
    assigns.iter().find(|(k, _)| *k == v).map(|(_, l)| *l)
}

fn count_spill_traffic(f: &MirFn, assigns: &[(VReg, Loc)]) -> usize {
    let is_spill = |v: VReg| matches!(lookup_loc(assigns, v), Some(Loc::Spill(_)));
    let mut total = 0usize;
    for b in &f.blocks {
        for ins in &b.instrs {
            total += instr_vregs(ins).into_iter().filter(|v| is_spill(*v)).count();
        }
        total += term_vregs(&b.term)
            .into_iter()
            .filter(|v| is_spill(*v))
            .count();
    }
    total
}

fn count_abi_traffic(f: &MirFn, assigns: &[(VReg, Loc)]) -> usize {
    let mut p_count = 0usize;
    for ((v, _, _), abi_reg) in f.params.iter().zip(SYSV_PARAM_REGS.iter()) {
        match lookup_loc(assigns, *v) {
            Some(Loc::Phys(r)) if r == *abi_reg => {}
            _ => p_count += 1,
        }
    }
    let mut r_count = 0usize;
    for b in &f.blocks {
        if let MirTerm::Ret { src: Some(v), .. } = b.term {
            if lookup_loc(assigns, v) != Some(Loc::Phys(PhysReg::Rax)) {
                r_count += 1;
            }
        }
    }
    p_count + r_count
}

fn sort_ranges(mut rs: Vec<LiveRange>) -> Vec<LiveRange> {
    rs.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.vreg.cmp(&b.vreg)));
    rs
}

fn pick_free_reg(
    pool: &[PhysReg],
    active: &[(LiveRange, PhysReg)],
    cur: &LiveRange,
) -> Option<PhysReg> {
    pool.iter().copied().find(|r| {
        !active
            .iter()
            .any(|(ar, reg)| *reg == *r && ar.overlaps(cur))
    })
}

pub fn compute_call_positions(f: &MirFn) -> Vec<usize> {
    let mut call_positions = Vec::new();
    let mut pos = 1usize;
    for b in &f.blocks {
        for ins in &b.instrs {
            if matches!(ins, MirInstr::Call { .. } | MirInstr::Syscall { .. }) {
                call_positions.push(pos);
            }
            pos += 1;
        }
        pos += 1;
    }
    call_positions
}

pub fn alloc_fn(cfg: &AllocConfig, f: &MirFn) -> Result<AllocResult, RegallocError> {
    let ranges = sort_ranges(compute_live_ranges(f));
    let call_positions = compute_call_positions(f);
    let mut active: Vec<(LiveRange, PhysReg)> = Vec::new();
    let mut assigns: Vec<(VReg, Loc)> = Vec::new();
    let mut spills = 0usize;

    for r in &ranges {
        active.retain(|(ar, _)| ar.finish >= r.start);
        let crosses_call = call_positions.iter().any(|&cp| r.start < cp && r.finish > cp);
        let chosen = if crosses_call {
            let callee_pool: Vec<PhysReg> = cfg
                .pool
                .iter()
                .copied()
                .filter(|reg| !CALLER_SAVED_REGS.contains(reg))
                .collect();
            pick_free_reg(&callee_pool, &active, r)
        } else if cfg.require_fixed_abi {
            if let Some(pidx) = f.params.iter().position(|(pv, _, _)| *pv == r.vreg) {
                if let Some(&abi_reg) = SYSV_PARAM_REGS.get(pidx) {
                    pick_free_reg(&[abi_reg], &active, r)
                        .or_else(|| pick_free_reg(&cfg.pool, &active, r))
                } else {
                    pick_free_reg(&cfg.pool, &active, r)
                }
            } else {
                pick_free_reg(&cfg.pool, &active, r)
            }
        } else {
            pick_free_reg(&cfg.pool, &active, r)
        };
        if let Some(reg) = chosen {
            active.push((*r, reg));
            assigns.push((r.vreg, Loc::Phys(reg)));
        } else if cfg.allow_spill {
            assigns.push((r.vreg, Loc::Spill(spills)));
            spills += 1;
        } else {
            return Err(RegallocError::SpillForbidden(r.vreg));
        }
    }

    let spill_traffic = count_spill_traffic(f, &assigns);
    let abi_traffic = count_abi_traffic(f, &assigns);

    Ok(AllocResult {
        assignments: assigns,
        live_ranges: ranges,
        spill_slots: spills,
        frame_size: align_frame_16(spills),
        spill_traffic,
        abi_traffic,
    })
}

pub fn validate_alloc(
    cfg: &AllocConfig,
    f: &MirFn,
    res: &AllocResult,
) -> Result<ValidatedAlloc, RegallocError> {
    if res.frame_size % 16 != 0 {
        return Err(RegallocError::BadFrameAlignment(res.frame_size));
    }
    for (v, loc) in &res.assignments {
        if let Loc::Spill(s) = *loc {
            if !cfg.allow_spill {
                return Err(RegallocError::SpillForbidden(*v));
            }
            if s >= res.spill_slots {
                return Err(RegallocError::BadSpillSlot(*v, s, res.spill_slots));
            }
        }
    }
    for (i, r1) in res.live_ranges.iter().enumerate() {
        let l1 = lookup_loc(&res.assignments, r1.vreg)
            .ok_or(RegallocError::MissingAssignment(r1.vreg))?;
        for r2 in &res.live_ranges[i + 1..] {
            if r1.overlaps(r2) {
                if let (Loc::Phys(p1), Some(Loc::Phys(p2))) =
                    (l1, lookup_loc(&res.assignments, r2.vreg))
                {
                    if p1 == p2 {
                        return Err(RegallocError::Conflict(r1.vreg, r2.vreg, p1));
                    }
                }
            }
        }
    }
    // F03 fix: mandatory fixed ABI check inside validate_alloc with no silent zip truncation.
    check_fixed_abi(cfg, f, &res.assignments)?;
    let call_positions = compute_call_positions(f);
    if !call_positions.is_empty() {
        let mut live_across = Vec::new();
        for r in &res.live_ranges {
            if call_positions.iter().any(|&cp| r.start < cp && r.finish > cp) {
                live_across.push(r.vreg);
            }
        }
        check_call_boundary(&live_across, &res.assignments)?;
    }
    Ok(ValidatedAlloc { inner: res.clone() })
}

pub fn check_high8_alloc(v: VReg, r: PhysReg, has_rex: bool) -> Result<(), RegallocError> {
    if is_legal_view(r, RegView::High8, has_rex) {
        Ok(())
    } else {
        Err(RegallocError::IllegalHigh8(v, r, has_rex))
    }
}

pub fn check_fixed_abi(
    cfg: &AllocConfig,
    f: &MirFn,
    assigns: &[(VReg, Loc)],
) -> Result<(), RegallocError> {
    if !cfg.require_fixed_abi {
        return Ok(());
    }
    let call_positions = compute_call_positions(f);
    let ranges = if call_positions.is_empty() {
        Vec::new()
    } else {
        compute_live_ranges(f)
    };
    for (idx, (v, _, _)) in f.params.iter().enumerate() {
        let abi_reg = *SYSV_PARAM_REGS
            .get(idx)
            .ok_or(RegallocError::UnsupportedExtraParam(idx, *v))?;
        let crosses_call = ranges
            .iter()
            .find(|r| r.vreg == *v)
            .map_or(false, |r| call_positions.iter().any(|&cp| r.start < cp && r.finish > cp));
        match lookup_loc(assigns, *v) {
            None => return Err(RegallocError::MissingAssignment(*v)),
            Some(Loc::Phys(r)) if r == abi_reg => {}
            Some(Loc::Spill(_)) if crosses_call => {}
            Some(Loc::Phys(r)) if crosses_call && !CALLER_SAVED_REGS.contains(&r) => {}
            Some(loc) => return Err(RegallocError::BadAbiParam(*v, abi_reg, loc)),
        }
    }
    Ok(())
}

pub fn check_call_boundary(
    live_across_call: &[VReg],
    assigns: &[(VReg, Loc)],
) -> Result<(), RegallocError> {
    for &v in live_across_call {
        match lookup_loc(assigns, v) {
            None => return Err(RegallocError::MissingAssignment(v)),
            Some(Loc::Spill(_)) => {}
            Some(Loc::Phys(r)) => {
                if CALLER_SAVED_REGS.contains(&r) {
                    return Err(RegallocError::CallBoundaryClobber(v, r));
                }
            }
        }
    }
    Ok(())
}
