#![no_std]
extern crate alloc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivilegeLevel {
    Ring3User,
    Ring0Kernel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Pure,
    MemRaw,
    Syscall,
    PrivHw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsafeError<'a> {
    UndeclaredEffect(&'a str),
    MissingUnsafeBlock(&'a str),
    UnprovedPrecondition(&'a str),
    PrivilegeDenied(&'a str),
}

pub fn validate_op<'a>(
    name: &'a str,
    effect: Effect,
    in_unsafe_block: bool,
    precondition_proved: bool,
    declared_effects: &[Effect],
    profile: PrivilegeLevel,
) -> Result<(), UnsafeError<'a>> {
    if !declared_effects.contains(&effect) {
        return Err(UnsafeError::UndeclaredEffect(name));
    }
    if effect != Effect::Pure && !in_unsafe_block {
        return Err(UnsafeError::MissingUnsafeBlock(name));
    }
    if effect != Effect::Pure && !precondition_proved {
        return Err(UnsafeError::UnprovedPrecondition(name));
    }
    if effect == Effect::PrivHw && profile != PrivilegeLevel::Ring0Kernel {
        return Err(UnsafeError::PrivilegeDenied(name));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsafe_and_privilege_gates() {
        assert_eq!(validate_op("add", Effect::Pure, false, false, &[Effect::Pure], PrivilegeLevel::Ring3User), Ok(()));
        assert_eq!(validate_op("load_raw", Effect::MemRaw, false, true, &[Effect::MemRaw], PrivilegeLevel::Ring3User), Err(UnsafeError::MissingUnsafeBlock("load_raw")));
        assert_eq!(validate_op("load_raw", Effect::MemRaw, true, false, &[Effect::MemRaw], PrivilegeLevel::Ring3User), Err(UnsafeError::UnprovedPrecondition("load_raw")));
        assert_eq!(validate_op("cli", Effect::PrivHw, true, true, &[Effect::PrivHw], PrivilegeLevel::Ring3User), Err(UnsafeError::PrivilegeDenied("cli")));
        assert_eq!(validate_op("cli", Effect::PrivHw, true, true, &[Effect::PrivHw], PrivilegeLevel::Ring0Kernel), Ok(()));
        assert_eq!(validate_op("write_raw", Effect::MemRaw, true, true, &[Effect::Pure], PrivilegeLevel::Ring3User), Err(UnsafeError::UndeclaredEffect("write_raw")));
    }
}
