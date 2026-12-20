#![no_std]
extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbiType {
    U8,
    U32,
    U64,
    I64,
    Bool,
    Void,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FnSig {
    pub module_name: String,
    pub fn_name: String,
    pub params: Vec<AbiType>,
    pub ret: AbiType,
    pub is_public: bool,
    pub is_foreign: bool,
    pub has_foreign_contract: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheEntry {
    pub unit_name: String,
    pub src_digest: String,
    pub dep_digests: Vec<(String, String)>,
    pub sig: FnSig,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AbiError {
    PrivateImport(String, String),
    SignatureDrift(String),
    MissingForeignContract(String),
    CacheStale(String),
    TooManyRegParams(String),
}

pub fn check_sysv_arg_count(sig: &FnSig) -> Result<(), AbiError> {
    if sig.params.len() <= 6 {
        Ok(())
    } else {
        Err(AbiError::TooManyRegParams(sig.fn_name.clone()))
    }
}

pub fn check_qualified_call(expected: &FnSig, actual: &FnSig) -> Result<(), AbiError> {
    if !actual.is_public {
        return Err(AbiError::PrivateImport(
            actual.module_name.clone(),
            actual.fn_name.clone(),
        ));
    }
    if actual.is_foreign && !actual.has_foreign_contract {
        return Err(AbiError::MissingForeignContract(actual.fn_name.clone()));
    }
    if expected.params != actual.params || expected.ret != actual.ret {
        return Err(AbiError::SignatureDrift(actual.fn_name.clone()));
    }
    check_sysv_arg_count(actual)
}

pub fn check_cache_valid(
    entry: &CacheEntry,
    cur_src_digest: &str,
    cur_deps: &[(String, String)],
) -> Result<(), AbiError> {
    if entry.src_digest != cur_src_digest || entry.dep_digests.as_slice() != cur_deps {
        Err(AbiError::CacheStale(entry.unit_name.clone()))
    } else {
        Ok(())
    }
}

/// Versioned target descriptor for R09 backend qualification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetDescriptor {
    pub id: &'static str,
    pub version: u32,
    pub arch: &'static str,
    pub os: &'static str,
    pub abi: &'static str,
    pub arg_regs: &'static [&'static str],
    pub ret_reg: &'static str,
    pub callee_saved: &'static [&'static str],
    pub caller_saved: &'static [&'static str],
    pub implicit_clobbers: &'static [&'static str],
    pub stack_align_bytes: usize,
    pub allow_spill: bool,
}

pub const X86_64_LINUX_SYSV_V1: TargetDescriptor = TargetDescriptor {
    id: "x86_64-linux-sysv-v1",
    version: 1,
    arch: "x86_64",
    os: "linux",
    abi: "SysV_AMD64",
    arg_regs: &["rdi", "rsi", "rdx", "rcx", "r8", "r9"],
    ret_reg: "rax",
    callee_saved: &["rbx", "rbp", "r12", "r13", "r14", "r15"],
    caller_saved: &["rax", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11"],
    implicit_clobbers: &["rflags", "rax", "rdx"],
    stack_align_bytes: 16,
    allow_spill: false,
};

pub fn validate_frame_alignment(desc: &TargetDescriptor, frame_bytes: usize, spills: usize) -> Result<(), AbiError> {
    if !desc.allow_spill && spills > 0 {
        return Err(AbiError::SignatureDrift(String::from("unexpected_spill_under_no_spill_policy")));
    }
    if frame_bytes % desc.stack_align_bytes != 0 {
        return Err(AbiError::SignatureDrift(String::from("unaligned_stack_frame")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn math_add() -> FnSig {
        FnSig {
            module_name: String::from("math"),
            fn_name: String::from("add"),
            params: vec![AbiType::U64, AbiType::U64],
            ret: AbiType::U64,
            is_public: true,
            is_foreign: false,
            has_foreign_contract: false,
        }
    }

    #[test]
    fn abi_visibility_drift_foreign_and_cache() {
        let sig = math_add();
        assert_eq!(check_qualified_call(&sig, &sig), Ok(()));

        let mut priv_sig = sig.clone();
        priv_sig.is_public = false;
        assert_eq!(
            check_qualified_call(&sig, &priv_sig),
            Err(AbiError::PrivateImport(String::from("math"), String::from("add")))
        );

        let mut drifted = sig.clone();
        drifted.ret = AbiType::I64;
        assert_eq!(
            check_qualified_call(&sig, &drifted),
            Err(AbiError::SignatureDrift(String::from("add")))
        );

        let foreign_bad = FnSig {
            module_name: String::from("libc"),
            fn_name: String::from("puts"),
            params: vec![AbiType::U64],
            ret: AbiType::I64,
            is_public: true,
            is_foreign: true,
            has_foreign_contract: false,
        };
        assert_eq!(
            check_qualified_call(&foreign_bad, &foreign_bad),
            Err(AbiError::MissingForeignContract(String::from("puts")))
        );

        let mut foreign_ok = foreign_bad.clone();
        foreign_ok.has_foreign_contract = true;
        assert_eq!(check_qualified_call(&foreign_ok, &foreign_ok), Ok(()));

        let cache = CacheEntry {
            unit_name: String::from("app"),
            src_digest: String::from("aaa"),
            dep_digests: vec![(String::from("math"), String::from("111"))],
            sig,
        };
        assert_eq!(
            check_cache_valid(&cache, "aaa", &[(String::from("math"), String::from("111"))]),
            Ok(())
        );
        assert_eq!(
            check_cache_valid(&cache, "aaa", &[(String::from("math"), String::from("222"))]),
            Err(AbiError::CacheStale(String::from("app")))
        );
        assert_eq!(
            check_cache_valid(&cache, "bbb", &[(String::from("math"), String::from("111"))]),
            Err(AbiError::CacheStale(String::from("app")))
        );
    }
}
