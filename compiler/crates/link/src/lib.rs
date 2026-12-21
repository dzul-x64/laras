#![no_std]
extern crate alloc;

use alloc::vec::Vec;

pub const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];
pub const ELFCLASS64: u8 = 2;
pub const ELFDATA2LSB: u8 = 1;
pub const EV_CURRENT: u8 = 1;
pub const ET_EXEC: u16 = 2;
pub const EM_X86_64: u16 = 62;
pub const PT_LOAD: u32 = 1;
pub const PT_DYNAMIC: u32 = 2;
pub const PT_INTERP: u32 = 3;
pub const PT_TLS: u32 = 7;
pub const PF_X: u32 = 1;
pub const PF_W: u32 = 2;
pub const PAGE_SIZE: u64 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Phdr {
    pub p_type: u32,
    pub p_flags: u32,
    pub p_offset: u64,
    pub p_vaddr: u64,
    pub p_filesz: u64,
    pub p_memsz: u64,
    pub p_align: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkError {
    TooShort,
    BadMagic,
    NotElf64Little,
    BadType(u16),
    BadMachine(u16),
    BadHeaderSizes,
    TruncatedPhdrTable,
    AddressOverflow(usize),
    InvalidFileMemSize(usize),
    BadAlignment(usize),
    PageCongruenceMismatch(usize),
    SegmentOutOfBounds(usize),
    WritableExecutable(usize),
    DynamicSegmentForbidden(usize),
    OverlappingLoadSegment(usize),
    WritableExecutableAlias(usize),
    ExtraExecSegment(usize),
    AmbiguousExecMapping(usize),
    EntryNotExecutable,
    TextExceedsExecSegment,
    CodeMismatch,
}

#[inline]
fn read_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}
#[inline]
fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
#[inline]
fn read_u64(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off], b[off + 1], b[off + 2], b[off + 3], b[off + 4], b[off + 5], b[off + 6], b[off + 7],
    ])
}

fn page_floor(addr: u64) -> u64 {
    addr & !(PAGE_SIZE - 1)
}

fn page_ceil(addr: u64) -> Option<u64> {
    addr.checked_add(PAGE_SIZE - 1)
        .map(|v| v & !(PAGE_SIZE - 1))
}

pub fn parse_phdrs(bytes: &[u8]) -> Result<(u64, Vec<Phdr>), LinkError> {
    if bytes.len() < 64 {
        return Err(LinkError::TooShort);
    }
    if bytes[0..4] != ELF_MAGIC {
        return Err(LinkError::BadMagic);
    }
    if bytes[4] != ELFCLASS64 || bytes[5] != ELFDATA2LSB || bytes[6] != EV_CURRENT {
        return Err(LinkError::NotElf64Little);
    }
    let e_type = read_u16(bytes, 16);
    if e_type != ET_EXEC {
        return Err(LinkError::BadType(e_type));
    }
    let e_machine = read_u16(bytes, 18);
    if e_machine != EM_X86_64 {
        return Err(LinkError::BadMachine(e_machine));
    }
    let e_entry = read_u64(bytes, 24);
    let e_phoff = read_u64(bytes, 32) as usize;
    let e_ehsize = read_u16(bytes, 52);
    let e_phentsize = read_u16(bytes, 54);
    let e_phnum = read_u16(bytes, 56) as usize;
    if e_ehsize != 64 || e_phentsize != 56 {
        return Err(LinkError::BadHeaderSizes);
    }
    let ph_end = e_phoff
        .checked_add(e_phnum.checked_mul(56).ok_or(LinkError::TruncatedPhdrTable)?)
        .ok_or(LinkError::TruncatedPhdrTable)?;
    if ph_end > bytes.len() {
        return Err(LinkError::TruncatedPhdrTable);
    }
    let mut phdrs = Vec::with_capacity(e_phnum);
    for i in 0..e_phnum {
        let base = e_phoff + i * 56;
        phdrs.push(Phdr {
            p_type: read_u32(bytes, base),
            p_flags: read_u32(bytes, base + 4),
            p_offset: read_u64(bytes, base + 8),
            p_vaddr: read_u64(bytes, base + 16),
            p_filesz: read_u64(bytes, base + 32),
            p_memsz: read_u64(bytes, base + 40),
            p_align: read_u64(bytes, base + 48),
        });
    }
    Ok((e_entry, phdrs))
}

/// Validate an ELF64 executable under the narrow static `baseline64` policy (A6):
/// - `ET_EXEC` / `EM_X86_64` / ELF64 LE
/// - Rejects `PT_DYNAMIC`, `PT_INTERP`, and `PT_TLS`
/// - Uses checked 64-bit arithmetic for all file/virtual/page endpoints
/// - Enforces `p_filesz <= p_memsz` and valid power-of-two `p_align` with
///   `p_offset % p_align == p_vaddr % p_align`
/// - Enforces strict W^X and rejects overlapping `PT_LOAD` page intervals
/// - Requires a unique executable `PT_LOAD` segment covering the ENTIRE
///   intended range `[e_entry, e_entry + expected_text.len())` with NO extra
///   executable `PT_LOAD` segments
/// - Verifies exact byte equality between mapped file slice and `expected_text`
pub fn validate_elf64_exec(bytes: &[u8], expected_text: &[u8]) -> Result<u64, LinkError> {
    let (e_entry, phdrs) = parse_phdrs(bytes)?;
    let text_len = expected_text.len() as u64;
    let entry_end = e_entry
        .checked_add(text_len)
        .ok_or(LinkError::AddressOverflow(0))?;

    let mut loads: Vec<(usize, u64, u64, u32)> = Vec::new(); // (idx, page_lo, page_hi, flags)
    let mut entry_match: Option<(usize, usize, usize)> = None; // (idx, file_off, seg_file_end)

    for (idx, p) in phdrs.iter().enumerate() {
        if p.p_type == PT_DYNAMIC || p.p_type == PT_INTERP || p.p_type == PT_TLS {
            return Err(LinkError::DynamicSegmentForbidden(idx));
        }
        if p.p_type != PT_LOAD {
            continue;
        }
        if p.p_filesz > p.p_memsz {
            return Err(LinkError::InvalidFileMemSize(idx));
        }
        if p.p_align > 1 {
            if !p.p_align.is_power_of_two()
                || (p.p_offset % p.p_align) != (p.p_vaddr % p.p_align)
            {
                return Err(LinkError::BadAlignment(idx));
            }
        }
        // A6: Checked arithmetic before slicing, rounding, or congruence checks.
        let seg_file_end = p
            .p_offset
            .checked_add(p.p_filesz)
            .ok_or(LinkError::AddressOverflow(idx))?;
        let seg_mem_end = p
            .p_vaddr
            .checked_add(p.p_memsz)
            .ok_or(LinkError::AddressOverflow(idx))?;
        let seg_vaddr_file_end = p
            .p_vaddr
            .checked_add(p.p_filesz)
            .ok_or(LinkError::AddressOverflow(idx))?;
        // A6: Enforce 4096-byte load-page congruence independently of p_align
        // (even when p_align is 0, 1, or a smaller power of two).
        if (p.p_offset % PAGE_SIZE) != (p.p_vaddr % PAGE_SIZE) {
            return Err(LinkError::PageCongruenceMismatch(idx));
        }
        if seg_file_end > bytes.len() as u64 {
            return Err(LinkError::SegmentOutOfBounds(idx));
        }
        let is_w = (p.p_flags & PF_W) != 0;
        let is_x = (p.p_flags & PF_X) != 0;
        if is_w && is_x {
            return Err(LinkError::WritableExecutable(idx));
        }

        // Check page-level overlap / W+X aliasing against previously seen PT_LOAD segments.
        let pg_lo = page_floor(p.p_vaddr);
        let pg_hi = page_ceil(seg_mem_end).ok_or(LinkError::AddressOverflow(idx))?;
        for &(_prev_idx, plo, phi, pflags) in &loads {
            let overlaps = pg_lo < phi && plo < pg_hi;
            if overlaps {
                let prev_w = (pflags & PF_W) != 0;
                let prev_x = (pflags & PF_X) != 0;
                if (is_w && prev_x) || (is_x && prev_w) {
                    return Err(LinkError::WritableExecutableAlias(idx));
                }
                if is_x && prev_x {
                    return Err(LinkError::AmbiguousExecMapping(idx));
                }
                return Err(LinkError::OverlappingLoadSegment(idx));
            }
        }
        loads.push((idx, pg_lo, pg_hi, p.p_flags));

        if is_x {
            let covers_entry = p.p_vaddr <= e_entry && e_entry < seg_vaddr_file_end;
            if covers_entry {
                if entry_match.is_some() {
                    return Err(LinkError::AmbiguousExecMapping(idx));
                }
                let off = p
                    .p_offset
                    .checked_add(e_entry - p.p_vaddr)
                    .ok_or(LinkError::AddressOverflow(idx))? as usize;
                entry_match = Some((idx, off, seg_file_end as usize));
            } else {
                // Reject unapproved extra executable ranges outside entry.
                return Err(LinkError::ExtraExecSegment(idx));
            }
        }
    }

    let (_match_idx, off, seg_file_end) = entry_match.ok_or(LinkError::EntryNotExecutable)?;
    let _ = entry_end;
    let end = off
        .checked_add(expected_text.len())
        .ok_or(LinkError::TextExceedsExecSegment)?;
    if end > seg_file_end {
        return Err(LinkError::TextExceedsExecSegment);
    }
    if end > bytes.len() || &bytes[off..end] != expected_text {
        return Err(LinkError::CodeMismatch);
    }
    Ok(e_entry)
}

/// Validate a multi-object static ELF64 `ET_EXEC` binary against all structural,
/// W^X, non-overlap, page-congruence, and executable-entry invariants.
pub fn validate_elf64_exec_multi(bytes: &[u8]) -> Result<u64, LinkError> {
    let (e_entry, phdrs) = parse_phdrs(bytes)?;
    let mut loads: Vec<(usize, u64, u64, u32)> = Vec::new();
    let mut entry_match = false;

    for (idx, p) in phdrs.iter().enumerate() {
        match p.p_type {
            PT_DYNAMIC | PT_INTERP | PT_TLS => {
                return Err(LinkError::DynamicSegmentForbidden(idx));
            }
            PT_LOAD => {}
            _ => continue,
        }
        if p.p_filesz > p.p_memsz {
            return Err(LinkError::InvalidFileMemSize(idx));
        }
        if p.p_align < PAGE_SIZE || (p.p_align & (p.p_align - 1)) != 0 {
            return Err(LinkError::BadAlignment(idx));
        }
        if (p.p_vaddr % p.p_align) != (p.p_offset % p.p_align) {
            return Err(LinkError::PageCongruenceMismatch(idx));
        }
        let seg_file_end = p
            .p_offset
            .checked_add(p.p_filesz)
            .ok_or(LinkError::AddressOverflow(idx))?;
        if seg_file_end > bytes.len() as u64 {
            return Err(LinkError::SegmentOutOfBounds(idx));
        }
        let seg_vaddr_file_end = p
            .p_vaddr
            .checked_add(p.p_filesz)
            .ok_or(LinkError::AddressOverflow(idx))?;
        let seg_vaddr_mem_end = p
            .p_vaddr
            .checked_add(p.p_memsz)
            .ok_or(LinkError::AddressOverflow(idx))?;
        let is_w = (p.p_flags & PF_W) != 0;
        let is_x = (p.p_flags & PF_X) != 0;
        if is_w && is_x {
            return Err(LinkError::WritableExecutable(idx));
        }
        let pg_lo = page_floor(p.p_vaddr);
        let pg_hi = page_ceil(seg_vaddr_mem_end).ok_or(LinkError::AddressOverflow(idx))?;
        for &(_pidx, plo, phi, pflags) in &loads {
            if pg_lo < phi && plo < pg_hi {
                let prev_w = (pflags & PF_W) != 0;
                let prev_x = (pflags & PF_X) != 0;
                if (is_w && prev_x) || (is_x && prev_w) {
                    return Err(LinkError::WritableExecutableAlias(idx));
                }
                if is_x && prev_x {
                    return Err(LinkError::AmbiguousExecMapping(idx));
                }
                return Err(LinkError::OverlappingLoadSegment(idx));
            }
        }
        loads.push((idx, pg_lo, pg_hi, p.p_flags));
        if is_x && p.p_vaddr <= e_entry && e_entry < seg_vaddr_file_end {
            entry_match = true;
        }
    }
    if !entry_match {
        return Err(LinkError::EntryNotExecutable);
    }
    Ok(e_entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn make_elf(text: &[u8], entry: u64, phdrs: &[(u32, u32, u64, u64, u64, u64, u64)]) -> Vec<u8> {
        let mut buf = vec![0u8; 64 + phdrs.len() * 56 + text.len()];
        buf[0..4].copy_from_slice(&ELF_MAGIC);
        buf[4] = ELFCLASS64;
        buf[5] = ELFDATA2LSB;
        buf[6] = EV_CURRENT;
        buf[16..18].copy_from_slice(&ET_EXEC.to_le_bytes());
        buf[18..20].copy_from_slice(&EM_X86_64.to_le_bytes());
        buf[24..32].copy_from_slice(&entry.to_le_bytes());
        buf[32..40].copy_from_slice(&64u64.to_le_bytes());
        buf[52..54].copy_from_slice(&64u16.to_le_bytes());
        buf[54..56].copy_from_slice(&56u16.to_le_bytes());
        buf[56..58].copy_from_slice(&(phdrs.len() as u16).to_le_bytes());

        for (i, &(p_type, p_flags, p_offset, p_vaddr, p_filesz, p_memsz, p_align)) in
            phdrs.iter().enumerate()
        {
            let b = 64 + i * 56;
            buf[b..b + 4].copy_from_slice(&p_type.to_le_bytes());
            buf[b + 4..b + 8].copy_from_slice(&p_flags.to_le_bytes());
            buf[b + 8..b + 16].copy_from_slice(&p_offset.to_le_bytes());
            buf[b + 16..b + 24].copy_from_slice(&p_vaddr.to_le_bytes());
            buf[b + 32..b + 40].copy_from_slice(&p_filesz.to_le_bytes());
            buf[b + 40..b + 48].copy_from_slice(&p_memsz.to_le_bytes());
            buf[b + 48..b + 56].copy_from_slice(&p_align.to_le_bytes());
        }
        let code_off = 64 + phdrs.len() * 56;
        buf[code_off..code_off + text.len()].copy_from_slice(text);
        buf
    }

    #[test]
    fn a6_all_synthetic_validator_controls() {
        let text = [0x00u8, 0xC8, 0x72, 0x01];
        let off = (64 + 56) as u64;
        let vaddr = 0x400000u64 + off;

        // 1. Valid linked output
        let ok = make_elf(&text, vaddr, &[(PT_LOAD, 5, off, vaddr, 4, 4, 4096)]);
        assert_eq!(validate_elf64_exec(&ok, &text), Ok(vaddr));

        // 2. W^X segment
        let wx = make_elf(&text, vaddr, &[(PT_LOAD, 7, off, vaddr, 4, 4, 4096)]);
        assert_eq!(validate_elf64_exec(&wx, &text), Err(LinkError::WritableExecutable(0)));

        // 3. Conflicting W/X page alias (properly aligned so it reaches alias check)
        let alias = make_elf(
            &text,
            vaddr,
            &[
                (PT_LOAD, 5, off, vaddr, 4, 4, 4096),
                (PT_LOAD, 6, off + 4, vaddr + 4, 0, 4, 4096),
            ],
        );
        assert_eq!(
            validate_elf64_exec(&alias, &text),
            Err(LinkError::WritableExecutableAlias(1))
        );

        // 4. Overlapping executable segments (ambiguous mapping)
        let off2 = (64 + 2 * 56) as u64;
        let v2 = 0x400000u64 + off2;
        let amb = make_elf(
            &text,
            v2,
            &[
                (PT_LOAD, 5, off2, v2, 4, 4, 4096),
                (PT_LOAD, 5, off2, v2, 4, 4, 4096),
            ],
        );
        assert_eq!(
            validate_elf64_exec(&amb, &text),
            Err(LinkError::AmbiguousExecMapping(1))
        );

        // 5. Extra unapproved executable range (aligned to reach ExtraExecSegment check)
        let extra = make_elf(
            &text,
            v2,
            &[
                (PT_LOAD, 5, off2, v2, 4, 4, 4096),
                (PT_LOAD, 5, off2, 0x500000 + off2, 4, 4, 4096),
            ],
        );
        assert_eq!(
            validate_elf64_exec(&extra, &text),
            Err(LinkError::ExtraExecSegment(1))
        );

        // 6. Code crossing segment end
        let short = make_elf(&text, vaddr, &[(PT_LOAD, 5, off, vaddr, 2, 4, 4096)]);
        assert_eq!(
            validate_elf64_exec(&short, &text),
            Err(LinkError::TextExceedsExecSegment)
        );

        // 7. Invalid p_filesz > p_memsz
        let bad_sz = make_elf(&text, vaddr, &[(PT_LOAD, 5, off, vaddr, 4, 2, 4096)]);
        assert_eq!(
            validate_elf64_exec(&bad_sz, &text),
            Err(LinkError::InvalidFileMemSize(0))
        );

        // 8. Overflowing virtual address (p_align=0 so it reaches AddressOverflow check)
        let ovf = make_elf(&text, vaddr, &[(PT_LOAD, 5, off, u64::MAX - 1, 4, 4, 0)]);
        assert_eq!(
            validate_elf64_exec(&ovf, &text),
            Err(LinkError::AddressOverflow(0))
        );

        // 9. Alignment mismatch (p_offset % p_align != p_vaddr % p_align)
        let misalign = make_elf(&text, vaddr, &[(PT_LOAD, 5, off, vaddr + 1, 4, 4, 4096)]);
        assert_eq!(
            validate_elf64_exec(&misalign, &text),
            Err(LinkError::BadAlignment(0))
        );

        // 10. Dynamic segment forbidden
        let dyn_elf = make_elf(
            &text,
            v2,
            &[
                (PT_LOAD, 5, off2, v2, 4, 4, 4096),
                (PT_DYNAMIC, 6, 0, 0x600000, 0, 0, 8),
            ],
        );
        assert_eq!(
            validate_elf64_exec(&dyn_elf, &text),
            Err(LinkError::DynamicSegmentForbidden(1))
        );

        // 11. Code byte mismatch
        let mut tampered = ok.clone();
        tampered[off as usize + 2] ^= 0x02;
        assert_eq!(validate_elf64_exec(&tampered, &text), Err(LinkError::CodeMismatch));

        // 12–15. A6 (Reaudit 70de17e): paired 4096-byte load-page congruence checks independent of p_align
        let make_page_elf = |p_vaddr: u64, p_align: u64| -> Vec<u8> {
            let mut buf = make_elf(&text, p_vaddr, &[(PT_LOAD, 5, 0x100, p_vaddr, 4, 4, p_align)]);
            if buf.len() < 0x200 {
                buf.resize(0x200, 0);
            }
            buf[0x100..0x104].copy_from_slice(&text);
            buf
        };
        let cong_a1 = make_page_elf(0x401100, 1);
        assert_eq!(validate_elf64_exec(&cong_a1, &text), Ok(0x401100));

        let mis_a1 = make_page_elf(0x401000, 1);
        assert_eq!(
            validate_elf64_exec(&mis_a1, &text),
            Err(LinkError::PageCongruenceMismatch(0))
        );

        let mis_a0 = make_page_elf(0x401000, 0);
        assert_eq!(
            validate_elf64_exec(&mis_a0, &text),
            Err(LinkError::PageCongruenceMismatch(0))
        );

        let mis_a256 = make_page_elf(0x401000, 256);
        assert_eq!(
            validate_elf64_exec(&mis_a256, &text),
            Err(LinkError::PageCongruenceMismatch(0))
        );

        // 12. Wrong e_machine
        let mut bad_mach = ok.clone();
        bad_mach[18] = 3;
        assert_eq!(validate_elf64_exec(&bad_mach, &text), Err(LinkError::BadMachine(3)));
    }
}
