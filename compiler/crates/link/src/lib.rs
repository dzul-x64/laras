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
pub const PF_X: u32 = 1;
pub const PF_W: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Phdr {
    pub p_type: u32,
    pub p_flags: u32,
    pub p_offset: u64,
    pub p_vaddr: u64,
    pub p_filesz: u64,
    pub p_memsz: u64,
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
    SegmentOutOfBounds(usize),
    WritableExecutable(usize),
    EntryNotExecutable,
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
        });
    }
    Ok((e_entry, phdrs))
}

/// Validate an ELF64 executable produced by a pinned linker:
/// - `ET_EXEC` / `EM_X86_64` / ELF64 LE
/// - Every `PT_LOAD` segment fits in file and satisfies `p_filesz <= p_memsz`
/// - Strict W^X: no `PT_LOAD` segment is simultaneously writable and executable
/// - `e_entry` lies inside an executable `PT_LOAD` segment
/// - Bytes at `entry_file_offset` match `expected_text` byte-for-byte
pub fn validate_elf64_exec(bytes: &[u8], expected_text: &[u8]) -> Result<u64, LinkError> {
    let (e_entry, phdrs) = parse_phdrs(bytes)?;
    let mut entry_off: Option<usize> = None;

    for (idx, p) in phdrs.iter().enumerate() {
        if p.p_type != PT_LOAD {
            continue;
        }
        let end = p
            .p_offset
            .checked_add(p.p_filesz)
            .ok_or(LinkError::SegmentOutOfBounds(idx))?;
        if end > bytes.len() as u64 || p.p_filesz > p.p_memsz {
            return Err(LinkError::SegmentOutOfBounds(idx));
        }
        if (p.p_flags & PF_W) != 0 && (p.p_flags & PF_X) != 0 {
            return Err(LinkError::WritableExecutable(idx));
        }
        if entry_off.is_none()
            && (p.p_flags & PF_X) != 0
            && p.p_vaddr <= e_entry
            && e_entry < p.p_vaddr.saturating_add(p.p_filesz)
        {
            entry_off = Some((p.p_offset + (e_entry - p.p_vaddr)) as usize);
        }
    }

    let off = entry_off.ok_or(LinkError::EntryNotExecutable)?;
    let end = off
        .checked_add(expected_text.len())
        .ok_or(LinkError::CodeMismatch)?;
    if end > bytes.len() || &bytes[off..end] != expected_text {
        return Err(LinkError::CodeMismatch);
    }
    Ok(e_entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn synthetic_exec(text: &[u8], p_flags: u32, entry: u64) -> Vec<u8> {
        let mut b = vec![0u8; 64 + 56 + text.len()];
        b[0..4].copy_from_slice(&ELF_MAGIC);
        b[4] = ELFCLASS64;
        b[5] = ELFDATA2LSB;
        b[6] = EV_CURRENT;
        b[16..18].copy_from_slice(&ET_EXEC.to_le_bytes());
        b[18..20].copy_from_slice(&EM_X86_64.to_le_bytes());
        b[24..32].copy_from_slice(&entry.to_le_bytes());
        b[32..40].copy_from_slice(&64u64.to_le_bytes());
        b[52..54].copy_from_slice(&64u16.to_le_bytes());
        b[54..56].copy_from_slice(&56u16.to_le_bytes());
        b[56..58].copy_from_slice(&1u16.to_le_bytes());
        // Single PT_LOAD segment covering file offset 0..total at vaddr 0x400000
        let total = b.len() as u64;
        let ph = 64;
        b[ph..ph + 4].copy_from_slice(&PT_LOAD.to_le_bytes());
        b[ph + 4..ph + 8].copy_from_slice(&p_flags.to_le_bytes());
        b[ph + 8..ph + 16].copy_from_slice(&0u64.to_le_bytes()); // p_offset
        b[ph + 16..ph + 24].copy_from_slice(&0x400000u64.to_le_bytes()); // p_vaddr
        b[ph + 32..ph + 40].copy_from_slice(&total.to_le_bytes()); // p_filesz
        b[ph + 40..ph + 48].copy_from_slice(&total.to_le_bytes()); // p_memsz
        b[120..].copy_from_slice(text);
        b
    }

    #[test]
    fn valid_exec_and_tamper_controls() {
        let text = [0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B];
        let exec = synthetic_exec(&text, 5, 0x400000 + 120); // PF_R | PF_X
        assert_eq!(validate_elf64_exec(&exec, &text), Ok(0x400000 + 120));

        // Flip 1 byte in code
        let mut flipped = exec.clone();
        flipped[122] ^= 0x02;
        assert_eq!(validate_elf64_exec(&flipped, &text), Err(LinkError::CodeMismatch));

        // RWX segment
        let rwx = synthetic_exec(&text, 7, 0x400000 + 120);
        assert_eq!(
            validate_elf64_exec(&rwx, &text),
            Err(LinkError::WritableExecutable(0))
        );

        // Bad entry point
        let bad_entry = synthetic_exec(&text, 5, 0x500000);
        assert_eq!(
            validate_elf64_exec(&bad_entry, &text),
            Err(LinkError::EntryNotExecutable)
        );
    }
}
