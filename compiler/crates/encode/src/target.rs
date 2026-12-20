//! Target profile boundary isolating architecture-specific layout, register
//! classes, flags, instruction widths, relocations, and ABI contracts.
//!
//! Only `baseline64` (`x86_64-unknown-linux-gnu`) is active.
//! `aarch64Target`, `riscv64Target`, `avx512`, and `relaxedWeakMemory` are
//! explicitly rejected and must never be activated without specification ratification
//! and proof gates.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetId {
    Baseline64,
    Aarch64,
    Riscv64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagModel {
    /// x86-64 EFLAGS/RFLAGS with independent CF, OF, ZF, SF.
    X86Flags,
    /// Placeholder descriptor for future AArch64 NZCV (deferred, unused).
    NzcvDeferred,
    /// Placeholder descriptor for future RISC-V direct comparison branches (deferred, unused).
    DirectBranchDeferred,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelocationKind {
    /// ELF64 x86-64 PC-relative 32-bit signed displacement (`R_X86_64_PC32`).
    X86Pc32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetProfile {
    pub id: TargetId,
    pub name: &'static str,
    pub elf_machine: u16,
    pub pointer_bytes: u8,
    pub stack_align_bytes: usize,
    pub max_reg_params: usize,
    pub flag_model: FlagModel,
    pub reloc_kind: RelocationKind,
    pub variable_instr_width: bool,
    pub authorized: bool,
}

pub const TARGET_BASELINE64: TargetProfile = TargetProfile {
    id: TargetId::Baseline64,
    name: "baseline64",
    elf_machine: 62, // EM_X86_64
    pointer_bytes: 8,
    stack_align_bytes: 16,
    max_reg_params: 6, // SysV AMD64: rdi, rsi, rdx, rcx, r8, r9
    flag_model: FlagModel::X86Flags,
    reloc_kind: RelocationKind::X86Pc32,
    variable_instr_width: true,
    authorized: true,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetError {
    DeferredTarget(&'static str),
    UnknownTarget,
}

pub fn resolve_target(name: &str) -> Result<TargetProfile, TargetError> {
    match name {
        "baseline64" | "x86_64" | "x86_64-linux" => Ok(TARGET_BASELINE64),
        "aarch64" | "aarch64Target" | "arm64" => Err(TargetError::DeferredTarget("aarch64Target")),
        "riscv64" | "riscv64Target" | "rv64" => Err(TargetError::DeferredTarget("riscv64Target")),
        _ => Err(TargetError::UnknownTarget),
    }
}
